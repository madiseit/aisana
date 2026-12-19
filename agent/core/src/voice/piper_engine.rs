//! T33.1: the worker process of the neural voice (`aisana-agent --tts-worker ...`). A Piper voice runs through the
//! sherpa-onnx C API of the downloaded runtime (version pinned by the hash of the manifest, so the layout of its structs
//! is fixed), Supertonic and Kokoro (T68.2) through the onnxruntime.dll of the same runtime (`tts_ort`). It synthesizes
//! the codes it is given (phonemes; for Supertonic the characters of the sentence) and plays them, sentence after
//! sentence. A fault
//! inside the native library ends this process only. It ends after two minutes of silence, which frees its memory, and
//! when its standard input closes.
//!
//! Lines on standard input: `start <id> <speed> [<lang> <timbre>]`, `add <id> <code,code,...>`, `finish <id>`, `stop`.
//! Lines on standard output: `ready`, `playing <id> <index>`, `first <id> <ms>`, `done <id>`, `error <text>`.

use std::path::PathBuf;
use std::time::Duration;

/// The first argument that turns the executable into the worker.
pub const FLAG: &str = "--tts-worker";
/// Quiet time after which the worker ends and the memory of the voice is free (T33.1).
pub const IDLE_EXIT: Duration = Duration::from_secs(120);

/// What the worker speaks with.
#[derive(Debug, Clone, PartialEq)]
pub enum Model {
    /// A Piper voice through the C API of sherpa-onnx: phonemes in.
    Piper {
        model: PathBuf,
        tokens: PathBuf,
        /// `noise_scale`, `noise_w`, `length_scale` of the configuration of the voice.
        noise: [f32; 3],
        /// Which speaker of a model that holds several.
        speaker: i32,
    },
    /// T68.2: Supertonic 3 in the folder `dir`: text in, the language and the timbre come with every reading.
    Supertonic { dir: PathBuf },
    /// T68.2: Kokoro-82M in the folder `dir`: phoneme ids in.
    Kokoro { dir: PathBuf },
}

#[derive(Debug, Clone, PartialEq)]
pub struct VoiceFiles {
    /// `sherpa-onnx-c-api.dll` for Piper, `onnxruntime.dll` for the others.
    pub library: PathBuf,
    pub model: Model,
}

impl VoiceFiles {
    pub fn to_args(&self) -> Vec<std::ffi::OsString> {
        let mut out: Vec<std::ffi::OsString> = vec![FLAG.into(), "--library".into(), self.library.clone().into()];
        match &self.model {
            Model::Piper { model, tokens, noise, speaker } => {
                out.extend(["--model".into(), model.clone().into(), "--tokens".into(), tokens.clone().into(), "--noise".into(), noise.map(|n| n.to_string()).join(",").into(), "--speaker".into(), speaker.to_string().into()]);
            }
            Model::Supertonic { dir } => out.extend(["--supertonic".into(), dir.clone().into()]),
            Model::Kokoro { dir } => out.extend(["--kokoro".into(), dir.clone().into()]),
        }
        out
    }

    pub fn parse(args: &[String]) -> Option<VoiceFiles> {
        if args.first().map(String::as_str) != Some(FLAG) {
            return None;
        }
        let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned());
        let model = if let Some(dir) = value("--supertonic") {
            Model::Supertonic { dir: dir.into() }
        } else if let Some(dir) = value("--kokoro") {
            Model::Kokoro { dir: dir.into() }
        } else {
            let noise: Vec<f32> = value("--noise")?.split(',').filter_map(|n| n.parse().ok()).collect();
            let speaker = match value("--speaker") {
                Some(n) => n.parse().ok()?,
                None => 0,
            };
            Model::Piper { model: value("--model")?.into(), tokens: value("--tokens")?.into(), noise: noise.try_into().ok()?, speaker }
        };
        Some(VoiceFiles { library: value("--library")?.into(), model })
    }
}

/// A line of the agent to the worker.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// `lang` and `timbre` are empty for a voice that needs neither.
    Start { id: u64, speed: f32, lang: String, timbre: String },
    Add { id: u64, codes: Vec<i32> },
    Finish { id: u64 },
    Stop,
}

impl Command {
    pub fn line(&self) -> String {
        match self {
            Command::Start { id, speed, lang, timbre } if lang.is_empty() || timbre.is_empty() => format!("start {id} {speed}"),
            Command::Start { id, speed, lang, timbre } => format!("start {id} {speed} {lang} {timbre}"),
            Command::Add { id, codes } => format!("add {id} {}", codes.iter().map(i32::to_string).collect::<Vec<_>>().join(",")),
            Command::Finish { id } => format!("finish {id}"),
            Command::Stop => "stop".into(),
        }
    }

    pub fn parse(line: &str) -> Option<Command> {
        let mut words = line.split_whitespace();
        let command = words.next()?;
        if command == "stop" {
            return Some(Command::Stop);
        }
        let id = words.next()?.parse().ok()?;
        Some(match command {
            "start" => Command::Start {
                id,
                speed: words.next()?.parse::<f32>().ok().filter(|s| (0.5..=2.0).contains(s))?,
                lang: words.next().unwrap_or_default().to_string(),
                timbre: words.next().unwrap_or_default().to_string(),
            },
            "add" => {
                let codes: Vec<i32> = words.next()?.split(',').map(str::parse).collect::<Result<_, _>>().ok()?;
                Command::Add { id, codes }
            }
            "finish" => Command::Finish { id },
            _ => return None,
        })
    }
}

/// The loudness every neural sentence is brought to: the mean level of its sounding parts, -18 dBFS.
pub const SPEECH_RMS: f32 = 0.126;
/// Peaks above this are pressed together below [`SPEECH_CEILING`] instead of being cut.
const SPEECH_KNEE: f32 = 0.7;
const SPEECH_CEILING: f32 = 0.95;
/// Windows of 20 ms quieter than this (-40 dBFS) are pauses and do not count.
const PAUSE_RMS: f32 = 0.01;

/// The mean level of the parts of `samples` that sound (`rate` in Hz); `None` for silence.
pub fn voiced_rms(samples: &[f32], rate: u32) -> Option<f32> {
    let window = (rate as usize / 50).max(1);
    let (mut energy, mut count) = (0.0f64, 0usize);
    for part in samples.chunks(window) {
        let sum: f64 = part.iter().map(|s| f64::from(*s) * f64::from(*s)).sum();
        if sum / part.len() as f64 > f64::from(PAUSE_RMS * PAUSE_RMS) {
            energy += sum;
            count += part.len();
        }
    }
    (count > 0).then(|| (energy / count as f64).sqrt() as f32)
}

/// 0.81.0: the voices differ by 6 dB and all came out quiet (Dmitri -23 dBFS, the Kazakh ones -26 dBFS): every
/// sentence is brought to [`SPEECH_RMS`], at most eight times up.
pub fn lift(samples: &mut [f32], rate: u32) {
    let Some(level) = voiced_rms(samples, rate) else { return };
    let gain = (SPEECH_RMS / level).min(8.0);
    for s in samples.iter_mut() {
        let loud = *s * gain;
        let size = loud.abs();
        *s = if size <= SPEECH_KNEE {
            loud
        } else {
            let room = SPEECH_CEILING - SPEECH_KNEE;
            (SPEECH_KNEE + room * ((size - SPEECH_KNEE) / room).tanh()).copysign(loud)
        };
    }
}
/// Mono samples at `from` Hz as samples at `to` Hz (linear, which is enough for a voice).
pub fn resample(samples: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || samples.is_empty() {
        return samples.to_vec();
    }
    let n = (samples.len() as u64 * u64::from(to) / u64::from(from)) as usize;
    (0..n)
        .map(|i| {
            let x = i as f64 * f64::from(from) / f64::from(to);
            let k = x as usize;
            let a = samples[k.min(samples.len() - 1)];
            let b = samples[(k + 1).min(samples.len() - 1)];
            a + (b - a) * (x - k as f64) as f32
        })
        .collect()
}

#[cfg(windows)]
pub use engine::{run_worker, Speaker, Tts};

#[cfg(windows)]
mod engine {
    use std::collections::VecDeque;
    use std::ffi::{c_char, c_void, CString};
    use std::io::{BufRead, Write};
    use std::path::Path;
    use std::ptr::null;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::mpsc;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use windows::core::{HSTRING, PCSTR};
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_WITH_ALTERED_SEARCH_PATH};

    use super::super::tts_ort::{Kokoro as KokoroModel, Supertonic};
    use super::{lift, resample, Command, VoiceFiles, IDLE_EXIT};

    // The structs of `c-api.h`, sherpa-onnx v2.0.3, field by field. Unused model families stay zero.
    #[repr(C)]
    struct Vits {
        model: *const c_char,
        lexicon: *const c_char,
        tokens: *const c_char,
        data_dir: *const c_char,
        noise_scale: f32,
        noise_scale_w: f32,
        length_scale: f32,
        dict_dir: *const c_char,
    }

    #[repr(C)]
    struct Matcha {
        paths: [*const c_char; 5],
        noise_scale: f32,
        length_scale: f32,
        dict_dir: *const c_char,
    }

    #[repr(C)]
    struct Kokoro {
        paths: [*const c_char; 4],
        length_scale: f32,
        more: [*const c_char; 3],
    }

    #[repr(C)]
    struct Kitten {
        paths: [*const c_char; 4],
        length_scale: f32,
        lexicon: *const c_char,
    }

    #[repr(C)]
    struct Zipvoice {
        paths: [*const c_char; 6],
        numbers: [f32; 4],
    }

    #[repr(C)]
    struct Pocket {
        paths: [*const c_char; 7],
        cache: i32,
    }

    #[repr(C)]
    struct Model {
        vits: Vits,
        num_threads: i32,
        debug: i32,
        provider: *const c_char,
        matcha: Matcha,
        kokoro: Kokoro,
        kitten: Kitten,
        zipvoice: Zipvoice,
        pocket: Pocket,
        supertonic: [*const c_char; 7],
    }

    #[repr(C)]
    struct Config {
        model: Model,
        rule_fsts: *const c_char,
        max_num_sentences: i32,
        rule_fars: *const c_char,
        silence_scale: f32,
    }

    #[repr(C)]
    struct Generation {
        silence_scale: f32,
        speed: f32,
        sid: i32,
        reference_audio: *const f32,
        reference_audio_len: i32,
        reference_sample_rate: i32,
        reference_text: *const c_char,
        num_steps: i32,
        extra: *const c_char,
        phoneme_codepoints: *const i32,
        phoneme_codepoints_lens: *const i32,
        phoneme_codepoints_num_sentences: i32,
        tokens: *const *const c_char,
        tokens_lens: *const i32,
        tokens_num_sentences: i32,
    }

    #[repr(C)]
    struct Audio {
        samples: *const f32,
        n: i32,
        sample_rate: i32,
    }

    type Create = unsafe extern "C" fn(*const Config) -> *const c_void;
    type Destroy = unsafe extern "C" fn(*const c_void);
    type Generate = unsafe extern "C" fn(*const c_void, *const c_char, *const Generation, *const c_void, *const c_void) -> *const Audio;
    type DestroyAudio = unsafe extern "C" fn(*const Audio);

    /// A loaded voice.
    pub struct Tts {
        tts: *const c_void,
        speaker: i32,
        destroy: Destroy,
        generate: Generate,
        destroy_audio: DestroyAudio,
    }

    impl Tts {
        pub fn open(files: &VoiceFiles, threads: i32) -> Result<Tts, String> {
            let library: &Path = &files.library;
            let super::Model::Piper { model, tokens, noise, speaker } = &files.model else { return Err("this is not a Piper voice".into()) };
            if !library.is_absolute() || !library.is_file() {
                return Err("the speech library is missing".into());
            }
            // The altered search path takes onnxruntime.dll from the folder of the library, not the older one of Windows.
            let module = unsafe { LoadLibraryExW(&HSTRING::from(library.as_os_str()), None, LOAD_WITH_ALTERED_SEARCH_PATH) }.map_err(|e| format!("the speech library did not load: {e}"))?;
            macro_rules! symbol {
                ($name:literal, $t:ty) => {{
                    let address = unsafe { GetProcAddress(module, PCSTR(concat!($name, "\0").as_ptr())) }.ok_or_else(|| format!("the speech library has no {}", $name))?;
                    // SAFETY: the signature is the one of `c-api.h` of the pinned release.
                    unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, $t>(address) }
                }};
            }
            let create: Create = symbol!("SherpaOnnxCreateOfflineTts", Create);
            let destroy: Destroy = symbol!("SherpaOnnxDestroyOfflineTts", Destroy);
            let generate: Generate = symbol!("SherpaOnnxOfflineTtsGenerateWithConfig", Generate);
            let destroy_audio: DestroyAudio = symbol!("SherpaOnnxDestroyOfflineTtsGeneratedAudio", DestroyAudio);
            let path = |p: &Path| {
                if !p.is_file() {
                    return Err("a file of the voice is missing".to_string());
                }
                CString::new(p.to_string_lossy().into_owned()).map_err(|e| e.to_string())
            };
            let (model, tokens) = (path(model)?, path(tokens)?);
            // SAFETY: a struct of pointers and numbers; zero means "not set" for every one of them.
            let mut config: Config = unsafe { std::mem::zeroed() };
            config.model.vits.model = model.as_ptr();
            config.model.vits.tokens = tokens.as_ptr();
            [config.model.vits.noise_scale, config.model.vits.noise_scale_w, config.model.vits.length_scale] = *noise;
            config.model.num_threads = threads;
            config.model.provider = c"cpu".as_ptr();
            config.max_num_sentences = 1;
            config.silence_scale = 0.2;
            // SAFETY: every pointer of the config lives until the call returns (the library copies what it keeps).
            let tts = unsafe { create(&config) };
            if tts.is_null() {
                return Err("the voice did not load".into());
            }
            Ok(Tts { tts, speaker: *speaker, destroy, generate, destroy_audio })
        }

        /// The sound of one sentence of code points: mono samples and their rate.
        pub fn say(&self, codes: &[i32], speed: f32) -> Result<(Vec<f32>, u32), String> {
            if codes.is_empty() {
                return Err("nothing to say".into());
            }
            let lens = [codes.len() as i32];
            // SAFETY: as above, zero means "not set".
            let mut config: Generation = unsafe { std::mem::zeroed() };
            config.silence_scale = 0.2;
            config.speed = speed;
            config.sid = self.speaker;
            config.phoneme_codepoints = codes.as_ptr();
            config.phoneme_codepoints_lens = lens.as_ptr();
            config.phoneme_codepoints_num_sentences = 1;
            // SAFETY: `tts` is alive as long as `self`; the arrays are valid for the lengths given; the audio is copied
            // before it is destroyed.
            unsafe {
                let audio = (self.generate)(self.tts, c"".as_ptr(), &config, null(), null());
                if audio.is_null() {
                    return Err("the voice gave no sound".into());
                }
                let a = &*audio;
                let samples = if a.samples.is_null() || a.n <= 0 { Vec::new() } else { std::slice::from_raw_parts(a.samples, a.n as usize).to_vec() };
                let rate = a.sample_rate.max(1) as u32;
                (self.destroy_audio)(audio);
                if samples.is_empty() {
                    return Err("the voice gave no sound".into());
                }
                Ok((samples, rate))
            }
        }
    }

    impl Drop for Tts {
        fn drop(&mut self) {
            // SAFETY: created by this library, destroyed once.
            unsafe { (self.destroy)(self.tts) }
        }
    }

    /// The loaded model of the worker, whichever it is.
    pub enum Speaker {
        Piper(Tts),
        Supertonic(Box<Supertonic>),
        Kokoro(Box<KokoroModel>),
    }

    impl Speaker {
        pub fn open(files: &VoiceFiles) -> Result<Speaker, String> {
            let cores = crate::ai::supervisor::physical_cores();
            Ok(match &files.model {
                // Two threads speak as fast as four here, and leave the processor to the rest.
                super::Model::Piper { .. } => Speaker::Piper(Tts::open(files, (cores / 2).clamp(1, 2) as i32)?),
                super::Model::Supertonic { dir } => Speaker::Supertonic(Box::new(Supertonic::open(&files.library, dir, cores.clamp(1, 6))?)),
                super::Model::Kokoro { dir } => Speaker::Kokoro(Box::new(KokoroModel::open(&files.library, dir, cores.clamp(1, 6))?)),
            })
        }

        pub fn say(&mut self, codes: &[i32], speed: f32, lang: &str, timbre: &str) -> Result<(Vec<f32>, u32), String> {
            match self {
                Speaker::Piper(t) => t.say(codes, speed),
                Speaker::Kokoro(k) => k.say(codes, speed),
                Speaker::Supertonic(s) => {
                    let text: String = codes.iter().filter_map(|c| char::from_u32(*c as u32)).collect();
                    s.say(&text, lang, timbre, speed)
                }
            }
        }
    }

    fn say_line(line: &str) {
        let mut out = std::io::stdout().lock();
        let _ = writeln!(out, "{line}").and_then(|()| out.flush());
    }

    /// A sentence of a reading: its id, its number and when the reading was asked for.
    /// The reading, the sentence, how long it sounds (ms) and when it was asked for.
    type Mark = (u64, usize, u64, Instant);

    /// What waits to be heard.
    #[derive(Default)]
    struct Queue {
        /// Samples at the rate of the device, with the sentence that begins at a piece.
        pieces: VecDeque<(Vec<f32>, Option<Mark>)>,
        at: usize,
        /// When the output last took a sample of speech.
        busy_until: Option<Instant>,
    }

    fn open_output(queue: Arc<Mutex<Queue>>, started: mpsc::Sender<Mark>) -> Result<(cpal::Stream, u32), String> {
        use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
        use cpal::{FromSample, SampleFormat, SizedSample};

        fn build<T: SizedSample + FromSample<f32>>(device: &cpal::Device, config: cpal::StreamConfig, queue: Arc<Mutex<Queue>>, started: mpsc::Sender<Mark>) -> Result<cpal::Stream, cpal::Error> {
            let channels = config.channels as usize;
            let silent = std::env::var_os("AISANA_TTS_SILENT").is_some();
            device.build_output_stream(
                config,
                move |out: &mut [T], _: &_| {
                    let mut guard = queue.lock().unwrap_or_else(|e| e.into_inner());
                    let q = &mut *guard;
                    for frame in out.chunks_mut(channels.max(1)) {
                        let mut sample = 0.0f32;
                        while let Some((piece, mark)) = q.pieces.front_mut() {
                            if let Some(mark) = mark.take() {
                                let _ = started.send(mark);
                            }
                            if let Some(next) = piece.get(q.at) {
                                sample = *next;
                                q.at += 1;
                                break;
                            }
                            q.pieces.pop_front();
                            q.at = 0;
                        }
                        for s in frame {
                            *s = T::from_sample(sample);
                        }
                    }
                    // A measurement run is silent (`AISANA_TTS_SILENT`): the timing is the same, nothing is heard.
                    if silent {
                        out.iter_mut().for_each(|s| *s = T::from_sample(0.0));
                    }
                    if !q.pieces.is_empty() {
                        q.busy_until = Some(Instant::now());
                    }
                },
                |e| say_line(&format!("error the output stopped: {e}")),
                None,
            )
        }

        let device = cpal::default_host().default_output_device().ok_or("no audio output")?;
        let supported = device.default_output_config().map_err(|e| format!("no audio output: {e}"))?;
        let (rate, format) = (supported.sample_rate(), supported.sample_format());
        let config: cpal::StreamConfig = supported.into();
        let stream = match format {
            SampleFormat::F32 => build::<f32>(&device, config, queue, started),
            SampleFormat::I16 => build::<i16>(&device, config, queue, started),
            SampleFormat::U16 => build::<u16>(&device, config, queue, started),
            SampleFormat::I32 => build::<i32>(&device, config, queue, started),
            other => return Err(format!("the audio output format {other:?} is not supported")),
        }
        .map_err(|e| format!("no audio output: {e}"))?;
        stream.play().map_err(|e| format!("no audio output: {e}"))?;
        Ok((stream, rate))
    }

    /// The body of the worker; the return value is the exit code.
    pub fn run_worker(files: &VoiceFiles) -> i32 {
        let mut tts = match Speaker::open(files) {
            Ok(t) => t,
            Err(e) => {
                say_line(&format!("error {e}"));
                return 2;
            }
        };
        let queue = Arc::new(Mutex::new(Queue::default()));
        let (started_tx, started) = mpsc::channel();
        let (stream, rate) = match open_output(queue.clone(), started_tx) {
            Ok(s) => s,
            Err(e) => {
                say_line(&format!("error {e}"));
                return 3;
            }
        };
        let _stream = stream;
        // What is heard is reported at once, also while the next sentence is being synthesized.
        std::thread::spawn(move || {
            for (id, index, ms, asked) in started {
                say_line(&format!("playing {id} {index} {ms}"));
                if index == 0 {
                    say_line(&format!("first {id} {}", asked.elapsed().as_millis()));
                }
            }
        });
        // "stop" must not wait behind a sentence that is being synthesized: the reader silences the queue itself.
        let (tx, commands) = mpsc::channel::<(u64, Command)>();
        let stops = Arc::new(AtomicU64::new(0));
        {
            let (queue, stops) = (queue.clone(), stops.clone());
            std::thread::spawn(move || {
                for line in std::io::stdin().lock().lines() {
                    let Ok(line) = line else { break };
                    let Some(command) = Command::parse(&line) else { continue };
                    if matches!(command, Command::Stop | Command::Start { .. }) {
                        stops.fetch_add(1, Ordering::SeqCst);
                        let mut q = queue.lock().unwrap_or_else(|e| e.into_inner());
                        q.pieces.clear();
                        q.at = 0;
                    }
                    if tx.send((stops.load(Ordering::SeqCst), command)).is_err() {
                        break;
                    }
                }
                // The agent holds the other end: it is gone.
                std::process::exit(0);
            });
        }
        say_line("ready");
        // The reading that is going on: id, speed, sentences taken, whether the last one has come, when it started.
        let mut reading: Option<(u64, u64, f32, usize, bool, Instant)> = None;
        // The language and the timbre of that reading.
        let mut manner = (String::new(), String::new());
        let mut quiet_since = Instant::now();
        loop {
            match commands.recv_timeout(Duration::from_millis(20)) {
                Ok((turn, command)) => {
                    quiet_since = Instant::now();
                    // Whatever was sent before the latest stop is over.
                    if turn != stops.load(Ordering::SeqCst) {
                        continue;
                    }
                    match command {
                        Command::Start { id, speed, lang, timbre } => {
                            manner = (lang, timbre);
                            reading = Some((id, turn, speed, 0, false, Instant::now()));
                        }
                        Command::Add { id, codes } => {
                            let Some(r) = reading.as_mut().filter(|r| r.0 == id && r.1 == turn) else { continue };
                            match tts.say(&codes, r.2, &manner.0, &manner.1) {
                                Ok((mut samples, from)) => {
                                    lift(&mut samples, from);
                                    if turn == stops.load(Ordering::SeqCst) {
                                        let mut sound = resample(&samples, from, rate);
                                        let ms = sound.len() as u64 * 1000 / u64::from(rate.max(1));
                                        // A short pause between sentences.
                                        sound.extend(std::iter::repeat_n(0.0, rate as usize / 8));
                                        queue.lock().unwrap_or_else(|e| e.into_inner()).pieces.push_back((sound, Some((id, r.3, ms, r.5))));
                                    }
                                }
                                Err(e) => say_line(&format!("error {e}")),
                            }
                            r.3 += 1;
                        }
                        Command::Finish { id } => {
                            if let Some(r) = reading.as_mut().filter(|r| r.0 == id) {
                                r.4 = true;
                            }
                        }
                        Command::Stop => reading = None,
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => return 0,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
            let (empty, last) = {
                let q = queue.lock().unwrap_or_else(|e| e.into_inner());
                (q.pieces.is_empty(), q.busy_until)
            };
            if !empty || reading.is_some() {
                quiet_since = Instant::now();
            }
            // The device still holds a little of the last piece when the queue is empty.
            if empty && reading.is_some_and(|r| r.4) && last.is_none_or(|t| t.elapsed() >= Duration::from_millis(120)) {
                if let Some(r) = reading.take() {
                    say_line(&format!("done {}", r.0));
                }
            }
            if reading.is_none() && quiet_since.elapsed() >= IDLE_EXIT {
                return 0;
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// The sizes of the C structs on x64; a field in the wrong place would crash the library.
        #[test]
        fn the_structs_have_the_layout_of_the_header() {
            assert_eq!(std::mem::size_of::<Vits>(), 56);
            assert_eq!(std::mem::size_of::<Matcha>(), 56);
            assert_eq!(std::mem::size_of::<Kokoro>(), 64);
            assert_eq!(std::mem::size_of::<Kitten>(), 48);
            assert_eq!(std::mem::size_of::<Zipvoice>(), 64);
            assert_eq!(std::mem::size_of::<Pocket>(), 64);
            assert_eq!(std::mem::offset_of!(Model, num_threads), 56);
            assert_eq!(std::mem::offset_of!(Model, matcha), 72);
            assert_eq!(std::mem::size_of::<Model>(), 424);
            assert_eq!(std::mem::size_of::<Config>(), 456);
            assert_eq!(std::mem::offset_of!(Generation, phoneme_codepoints), 56);
            assert_eq!(std::mem::size_of::<Generation>(), 104);
        }

        #[test]
        fn a_missing_library_is_an_error_not_a_crash() {
            let dir = tempfile::tempdir().unwrap();
            let files = VoiceFiles { library: dir.path().join("sherpa-onnx-c-api.dll"), model: super::super::Model::Piper { model: dir.path().join("m"), tokens: dir.path().join("t"), noise: [0.5, 0.3, 1.0], speaker: 0 } };
            let e = Tts::open(&files, 1).err().unwrap();
            assert!(e.contains("missing"), "{e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arguments_and_the_commands_come_back_as_they_were_sent() {
        let models = [Model::Piper { model: "C:\\m.onnx".into(), tokens: "C:\\t.txt".into(), noise: [0.5, 0.333, 1.0], speaker: 3 }, Model::Supertonic { dir: "C:\\s".into() }, Model::Kokoro { dir: "C:\\k".into() }];
        for model in models {
            let a = VoiceFiles { library: "C:\\a b\\x.dll".into(), model };
            let text: Vec<String> = a.to_args().iter().map(|s| s.to_string_lossy().into_owned()).collect();
            assert_eq!(VoiceFiles::parse(&text), Some(a));
        }
        assert_eq!(VoiceFiles::parse(&["--minimized".to_string()]), None);
        let plain = Command::Start { id: 7, speed: 1.05, lang: String::new(), timbre: String::new() };
        for c in [plain, Command::Start { id: 7, speed: 1.05, lang: "ru".into(), timbre: "F5".into() }, Command::Add { id: 7, codes: vec![97, 0xE000, 46] }, Command::Finish { id: 7 }, Command::Stop] {
            assert_eq!(Command::parse(&c.line()), Some(c));
        }
        for bad in ["", "start 1 9", "add 1 a,b", "add 1", "run calc.exe"] {
            assert_eq!(Command::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn every_sentence_comes_out_at_one_level() {
        let tone = |size: f32| (0..16_000).map(|i| size * (i as f32 * 0.17).sin()).collect::<Vec<f32>>();
        let db = |x: f32| 20.0 * x.log10();
        // As quiet as the Kazakh voices, as Dmitri, and louder than wanted: all end up between -19 and -17 dBFS.
        for size in [0.07, 0.1, 0.35, 0.8] {
            let mut sound = tone(size);
            sound.extend(std::iter::repeat_n(0.0, 8_000));
            lift(&mut sound, 16_000);
            let level = db(voiced_rms(&sound, 16_000).unwrap());
            assert!((-19.0..=-17.0).contains(&level), "{size}: {level}");
            assert!(sound.iter().all(|s| s.abs() <= 0.95), "{size}");
        }
        // One sharp peak is pressed down, not cut into the rest.
        let mut spiky = tone(0.05);
        spiky[100] = 0.9;
        lift(&mut spiky, 16_000);
        assert!(spiky[100] > 0.7 && spiky[100] <= 0.95);
        let mut silent = [0.0f32; 400];
        lift(&mut silent, 16_000);
        assert_eq!(silent, [0.0; 400]);
        lift(&mut [], 16_000);
    }
    #[test]
    fn sound_is_brought_to_the_rate_of_the_device() {
        assert_eq!(resample(&[0.0, 1.0], 1, 1), [0.0, 1.0]);
        let up = resample(&[0.0, 1.0, 0.0], 16_000, 48_000);
        assert_eq!(up.len(), 9);
        assert!((up[1] - 1.0 / 3.0).abs() < 1e-6 && up[3] == 1.0);
        assert_eq!(resample(&vec![0.5; 22_050], 22_050, 44_100).len(), 44_100);
        assert!(resample(&[], 1, 2).is_empty());
    }
}
