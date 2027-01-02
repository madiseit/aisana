//! T56.3: recognition by a sherpa-onnx offline model on the processor, in a worker process of the agent
//! (`aisana-agent --stt-worker ...`). It loads the C API of the pinned release (the runtime of the wake word), then
//! answers on a loopback port as the whisper server does: `GET /` once the model is loaded, `POST /inference` with a
//! WAV as the body, `{"text": "..."}` back. The supervisor starts, unloads and restarts it like the other servers; a
//! fault of the native library ends this process only.

use std::path::{Path, PathBuf};

/// The first argument that turns the executable into the worker.
pub const FLAG: &str = "--stt-worker";

/// A longer recording (a meeting note) is recognised in pieces of at most this many seconds: the memory of a
/// recognition grows with the length of the sound.
const PIECE_SEC: usize = 20;
/// The largest request taken: five minutes of 16 kHz PCM16.
const MAX_BODY: usize = 10 * 1024 * 1024;

/// The metadata sherpa-onnx needs and the published ONNX of `stt-kkru` lacks.
pub const KKRU_METADATA: [(&str, &str); 4] =
    [("vocab_size", "1025"), ("normalize_type", "per_feature"), ("subsampling_factor", "8"), ("model_type", "EncDecCTCModelBPE")];

/// `metadata_props` entries of an ONNX `ModelProto` (field 14: key, value). Repeated fields of protobuf may simply be
/// appended to the file. Every string here is shorter than 128 bytes, so a length is one byte.
pub fn metadata_suffix(pairs: &[(&str, &str)]) -> Vec<u8> {
    let mut out = Vec::new();
    for (key, value) in pairs {
        out.extend_from_slice(&[0x72, (key.len() + value.len() + 4) as u8, 0x0a, key.len() as u8]);
        out.extend_from_slice(key.as_bytes());
        out.extend_from_slice(&[0x12, value.len() as u8]);
        out.extend_from_slice(value.as_bytes());
    }
    out
}

/// Appends the missing metadata to a model whose `published` bytes were checked against their SHA-256. A file that
/// has it already is left as it is; an append that was cut off is redone.
pub fn complete_model(path: &Path, published: u64) -> std::io::Result<()> {
    let suffix = metadata_suffix(&KKRU_METADATA);
    let length = std::fs::metadata(path)?.len();
    if length == published + suffix.len() as u64 {
        return Ok(());
    }
    if length < published {
        return Err(std::io::Error::other("the model is incomplete"));
    }
    let mut file = std::fs::OpenOptions::new().write(true).open(path)?;
    file.set_len(published)?;
    std::io::Seek::seek(&mut file, std::io::SeekFrom::End(0))?;
    std::io::Write::write_all(&mut file, &suffix)
}

/// By the letters only Kazakh has.
pub fn kazakh(text: &str) -> bool {
    text.to_lowercase().chars().any(|c| "әіңғүұқөһ".contains(c))
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorkerArgs {
    pub library: PathBuf,
    pub model: PathBuf,
    pub tokens: PathBuf,
    pub port: u16,
    pub threads: i32,
    /// T80.19: the folder of GigaAM v4 (MIT), which hears Russian. T80.20: at `/gigaam`, when the agent asks for it;
    /// `/inference` is `stt-kkru`.
    pub gigaam: Option<PathBuf>,
}

impl WorkerArgs {
    pub fn to_args(&self) -> Vec<String> {
        let path = |p: &Path| p.to_string_lossy().into_owned();
        let mut args = vec![
            FLAG.into(), "--library".into(), path(&self.library), "--model".into(), path(&self.model),
            "--tokens".into(), path(&self.tokens), "--port".into(), self.port.to_string(), "--threads".into(), self.threads.to_string(),
        ];
        if let Some(dir) = &self.gigaam {
            args.extend(["--gigaam".into(), path(dir)]);
        }
        args
    }

    pub fn parse(args: &[String]) -> Option<WorkerArgs> {
        if args.first().map(String::as_str) != Some(FLAG) {
            return None;
        }
        let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned());
        Some(WorkerArgs {
            library: value("--library")?.into(),
            model: value("--model")?.into(),
            tokens: value("--tokens")?.into(),
            port: value("--port")?.parse().ok()?,
            threads: value("--threads")?.parse().ok()?,
            gigaam: value("--gigaam").map(Into::into),
        })
    }
}

/// The samples (-1..1) and the rate of a PCM16 or float32 WAV, channels averaged (the library resamples).
pub fn wav_samples(buf: &[u8]) -> Option<(Vec<f32>, i32)> {
    let (mut at, mut rate, mut channels, mut bits, mut data) = (12usize, 16_000u32, 1u16, 16u16, &buf[0..0]);
    while at + 8 <= buf.len() {
        let size = u32::from_le_bytes(buf.get(at + 4..at + 8)?.try_into().ok()?) as usize;
        let body = &buf[at + 8..at.saturating_add(8).saturating_add(size).min(buf.len())];
        match &buf[at..at + 4] {
            b"fmt " if body.len() >= 16 => {
                channels = u16::from_le_bytes([body[2], body[3]]);
                rate = u32::from_le_bytes(body[4..8].try_into().ok()?);
                bits = u16::from_le_bytes([body[14], body[15]]);
            }
            b"data" => data = body,
            _ => {}
        }
        at = at.saturating_add(8 + size + (size & 1));
    }
    let all: Vec<f32> = match bits {
        16 => data.as_chunks::<2>().0.iter().map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0).collect(),
        32 => data.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect(),
        _ => return None,
    };
    let mono = all.chunks_exact(channels.max(1) as usize).map(|f| f.iter().sum::<f32>() / f32::from(channels.max(1))).collect();
    Some((mono, rate as i32))
}

/// A long recording cut where it is quietest, in pieces of at most `PIECE_SEC` seconds.
pub fn pieces(samples: &[f32], rate: usize) -> Vec<&[f32]> {
    let (longest, window) = (rate * PIECE_SEC, (rate / 10).max(1));
    let mut out = Vec::new();
    let mut rest = samples;
    while rest.len() > longest {
        let energy = |at: &usize| rest[*at..*at + window].iter().map(|s| s * s).sum::<f32>();
        let cut = (longest - longest / 4..longest - window).step_by(window).min_by(|a, b| energy(a).total_cmp(&energy(b))).unwrap_or(longest);
        let (piece, more) = rest.split_at(cut + window / 2);
        out.push(piece);
        rest = more;
    }
    out.push(rest);
    out
}

#[cfg(windows)]
pub use engine::{run_worker, Kind, Recognizer};

#[cfg(not(windows))]
pub fn run_worker(_: &WorkerArgs) -> i32 {
    1
}

#[cfg(windows)]
mod engine {
    use std::ffi::{c_char, c_void, CStr, CString};
    use std::io::{BufRead, Read, Write};
    use std::path::Path;

    use windows::core::{HSTRING, PCSTR};
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_WITH_ALTERED_SEARCH_PATH};

    use super::{pieces, wav_samples, WorkerArgs, MAX_BODY};

    type P = *const c_char;

    // The structs of `c-api.h`, sherpa-onnx v2.0.3, field by field. Unused model families stay zero; arrays stand for
    // structs made of pointers only.
    #[repr(C)]
    struct Whisper {
        paths: [P; 4],
        numbers: [i32; 3],
    }
    #[repr(C)]
    struct Canary {
        paths: [P; 4],
        use_pnc: i32,
    }
    #[repr(C)]
    struct Cohere {
        paths: [P; 3],
        numbers: [i32; 2],
    }
    #[repr(C)]
    struct SenseVoice {
        paths: [P; 2],
        use_itn: i32,
    }
    #[repr(C)]
    struct FunAsr {
        paths: [P; 6],
        max_new_tokens: i32,
        temperature: f32,
        top_p: f32,
        seed: i32,
        language: P,
        itn: i32,
        hotwords: P,
    }
    #[repr(C)]
    struct Qwen {
        paths: [P; 4],
        max_total_len: i32,
        max_new_tokens: i32,
        temperature: f32,
        top_p: f32,
        seed: i32,
        hotwords: P,
    }

    #[repr(C)]
    struct Model {
        transducer: [P; 3],
        paraformer: P,
        nemo_ctc: P,
        whisper: Whisper,
        tdnn: P,
        tokens: P,
        num_threads: i32,
        debug: i32,
        provider: P,
        model_type: P,
        modeling_unit: P,
        bpe_vocab: P,
        telespeech_ctc: P,
        sense_voice: SenseVoice,
        moonshine: [P; 5],
        fire_red_asr: [P; 2],
        dolphin: P,
        zipformer_ctc: P,
        canary: Canary,
        wenet_ctc: P,
        omnilingual: P,
        medasr: P,
        funasr_nano: FunAsr,
        fire_red_asr_ctc: P,
        qwen3_asr: Qwen,
        cohere_transcribe: Cohere,
    }

    #[repr(C)]
    struct Config {
        sample_rate: i32,
        feature_dim: i32,
        model: Model,
        lm_model: P,
        lm_scale: f32,
        decoding_method: P,
        max_active_paths: i32,
        hotwords_file: P,
        hotwords_score: f32,
        rule_fsts: P,
        rule_fars: P,
        blank_penalty: f32,
        hr: [P; 3],
        ctc_fst_graph: P,
        ctc_fst_max_active: i32,
    }

    #[repr(C)]
    struct Heard {
        text: P,
    }

    type Create = unsafe extern "C" fn(*const Config) -> *const c_void;
    type CreateStream = unsafe extern "C" fn(*const c_void) -> *const c_void;
    type Accept = unsafe extern "C" fn(*const c_void, i32, *const f32, i32);
    type Decode = unsafe extern "C" fn(*const c_void, *const c_void);
    type GetResult = unsafe extern "C" fn(*const c_void) -> *const Heard;
    type Destroy = unsafe extern "C" fn(*const c_void);
    type DestroyResult = unsafe extern "C" fn(*const Heard);

    /// The model to load; the files are in one folder under the names of the published exports.
    pub enum Kind<'a> {
        NemoCtc { model: &'a Path },
        Omnilingual { model: &'a Path },
        /// A transducer, with the words to expect: (file, `bpe.vocab`, score).
        Parakeet { encoder: &'a Path, decoder: &'a Path, joiner: &'a Path, hotwords: Option<(&'a Path, &'a Path, f32)> },
    }

    /// A loaded model.
    pub struct Recognizer {
        recognizer: *const c_void,
        destroy: Destroy,
        new_stream: CreateStream,
        accept: Accept,
        decode: Decode,
        result: GetResult,
        destroy_stream: Destroy,
        destroy_result: DestroyResult,
    }

    impl Recognizer {
        pub fn open(library: &Path, kind: &Kind, tokens: &Path, threads: i32) -> Result<Recognizer, String> {
            if !library.is_absolute() || !library.is_file() {
                return Err("the recognition library is missing".into());
            }
            // The altered search path takes onnxruntime.dll from the folder of the library, not the older one of Windows.
            let module = unsafe { LoadLibraryExW(&HSTRING::from(library.as_os_str()), None, LOAD_WITH_ALTERED_SEARCH_PATH) }.map_err(|e| format!("the recognition library did not load: {e}"))?;
            macro_rules! symbol {
                ($name:literal, $t:ty) => {{
                    let address = unsafe { GetProcAddress(module, PCSTR(concat!($name, "\0").as_ptr())) }.ok_or_else(|| format!("the recognition library has no {}", $name))?;
                    // SAFETY: the signature is the one of `c-api.h` of the pinned release.
                    unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, $t>(address) }
                }};
            }
            let create: Create = symbol!("SherpaOnnxCreateOfflineRecognizer", Create);
            let path = |p: &Path| {
                if !p.is_file() {
                    return Err(format!("a file of the recognition model is missing: {}", p.display()));
                }
                CString::new(p.to_string_lossy().into_owned()).map_err(|e| e.to_string())
            };
            let tokens = path(tokens)?;
            // SAFETY: a struct of pointers and numbers; zero means "not set" for every one of them.
            let mut config: Config = unsafe { std::mem::zeroed() };
            config.sample_rate = 16_000;
            config.feature_dim = 80;
            config.model.tokens = tokens.as_ptr();
            config.model.num_threads = threads;
            config.model.provider = c"cpu".as_ptr();
            config.decoding_method = c"greedy_search".as_ptr();
            config.max_active_paths = 4;
            // The strings live until `create` returns.
            let mut kept: Vec<CString> = Vec::new();
            let mut keep = |p: &Path| -> Result<P, String> {
                kept.push(path(p)?);
                Ok(kept.last().expect("just pushed").as_ptr())
            };
            match kind {
                Kind::NemoCtc { model } => config.model.nemo_ctc = keep(model)?,
                Kind::Omnilingual { model } => config.model.omnilingual = keep(model)?,
                Kind::Parakeet { encoder, decoder, joiner, hotwords } => {
                    config.model.transducer = [keep(encoder)?, keep(decoder)?, keep(joiner)?];
                    config.model.model_type = c"nemo_transducer".as_ptr();
                    if let Some((words, vocab, score)) = hotwords {
                        config.decoding_method = c"modified_beam_search".as_ptr();
                        config.hotwords_file = keep(words)?;
                        config.hotwords_score = *score;
                        config.model.modeling_unit = c"bpe".as_ptr();
                        config.model.bpe_vocab = keep(vocab)?;
                    }
                }
            }
            // SAFETY: every pointer of the config lives until the call returns (the library copies what it keeps).
            let recognizer = unsafe { create(&config) };
            if recognizer.is_null() {
                return Err("the recognition model did not load".into());
            }
            Ok(Recognizer {
                recognizer,
                destroy: symbol!("SherpaOnnxDestroyOfflineRecognizer", Destroy),
                new_stream: symbol!("SherpaOnnxCreateOfflineStream", CreateStream),
                accept: symbol!("SherpaOnnxAcceptWaveformOffline", Accept),
                decode: symbol!("SherpaOnnxDecodeOfflineStream", Decode),
                result: symbol!("SherpaOnnxGetOfflineStreamResult", GetResult),
                destroy_stream: symbol!("SherpaOnnxDestroyOfflineStream", Destroy),
                destroy_result: symbol!("SherpaOnnxDestroyOfflineRecognizerResult", DestroyResult),
            })
        }

        /// The text of mono samples at `rate` Hz.
        pub fn hear(&self, samples: &[f32], rate: i32) -> String {
            // SAFETY: the recognizer and the stream are alive; the samples are valid for their length; the text is
            // copied before the result is destroyed.
            unsafe {
                let stream = (self.new_stream)(self.recognizer);
                (self.accept)(stream, rate, samples.as_ptr(), samples.len() as i32);
                (self.decode)(self.recognizer, stream);
                let heard = (self.result)(stream);
                let text = if heard.is_null() || (*heard).text.is_null() { String::new() } else { CStr::from_ptr((*heard).text).to_string_lossy().trim().to_string() };
                if !heard.is_null() {
                    (self.destroy_result)(heard);
                }
                (self.destroy_stream)(stream);
                text
            }
        }
    }

    impl Drop for Recognizer {
        fn drop(&mut self) {
            // SAFETY: created by this library, destroyed once.
            unsafe { (self.destroy)(self.recognizer) }
        }
    }

    type Hear<'a> = &'a dyn Fn(&[f32], i32) -> String;

    /// One request of the agent: `GET /`, or `POST /inference` or `POST /gigaam` with a WAV as the body. T80.20:
    /// `/gigaam` is not there when the worker holds one recognition only; the words of `/inference` then count.
    fn serve(stream: std::net::TcpStream, hear: Hear, gigaam: Option<Hear>, health: &str) -> std::io::Result<()> {
        let limit = Some(std::time::Duration::from_secs(10));
        stream.set_read_timeout(limit)?;
        stream.set_write_timeout(limit)?;
        let mut reader = std::io::BufReader::new(stream);
        let (mut request, mut length) = (String::new(), 0usize);
        (&mut reader).take(1024).read_line(&mut request)?;
        loop {
            let mut line = String::new();
            if (&mut reader).take(1024).read_line(&mut line)? == 0 || line.trim().is_empty() {
                break;
            }
            if let Some((name, value)) = line.split_once(':') {
                if name.eq_ignore_ascii_case("content-length") {
                    length = value.trim().parse().unwrap_or(MAX_BODY + 1);
                }
            }
        }
        let asked = if request.starts_with("POST /inference ") { Some(hear) } else if request.starts_with("POST /gigaam ") { gigaam } else { None };
        let (status, answer) = if request.starts_with("GET / ") {
            ("200 OK", health.to_string())
        } else if let Some(hear) = asked.filter(|_| length <= MAX_BODY) {
            let mut body = vec![0u8; length];
            reader.read_exact(&mut body)?;
            match wav_samples(&body) {
                Some((samples, rate)) => {
                    let text = pieces(&samples, rate.max(1) as usize).into_iter().map(|p| hear(p, rate)).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
                    ("200 OK", serde_json::json!({ "text": text }).to_string())
                }
                None => ("400 Bad Request", "{}".to_string()),
            }
        } else {
            ("404 Not Found", "{}".to_string())
        };
        let mut stream = reader.into_inner();
        write!(stream, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}", answer.len())
    }

    /// The body of the worker; the return value is the exit code.
    pub fn run_worker(args: &WorkerArgs) -> i32 {
        // Listening before the model is loaded: the question whether it is ready waits in the queue. A refused
        // connection costs about 2 s on Windows, longer than the load itself.
        let listener = match std::net::TcpListener::bind(("127.0.0.1", args.port)) {
            Ok(l) => l,
            Err(e) => {
                eprintln!("error: {e}");
                return 3;
            }
        };
        // T80.19: GigaAM hears Russian. One that does not open leaves `stt-kkru` to hear alone, as before.
        let gigaam = args.gigaam.as_ref().and_then(|dir| {
            let (encoder, decoder, joiner) = (dir.join("encoder.int8.onnx"), dir.join("decoder.onnx"), dir.join("joiner.onnx"));
            let kind = Kind::Parakeet { encoder: &encoder, decoder: &decoder, joiner: &joiner, hotwords: None };
            Recognizer::open(&args.library, &kind, &dir.join("tokens.txt"), args.threads).map_err(|e| eprintln!("error: GigaAM: {e}")).ok()
        });
        // T80.20: `stt-kkru` hears the commands.
        let kkru = match Recognizer::open(&args.library, &Kind::NemoCtc { model: &args.model }, &args.tokens, args.threads) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("error: {e}");
                return 2;
            }
        };
        let hear = |samples: &[f32], rate: i32| kkru.hear(samples, rate);
        let accurate = gigaam.as_ref().map(|gigaam| move |samples: &[f32], rate: i32| gigaam.hear(samples, rate));
        // T80.20: the agent offers a lost GigaAM for download again.
        let health = if args.gigaam.is_some() && gigaam.is_none() { r#"{"gigaam":false}"# } else { "{}" };
        println!("recognition model loaded");
        for stream in listener.incoming().flatten() {
            if let Err(e) = serve(stream, &hear, accurate.as_ref().map(|a| a as Hear), health) {
                eprintln!("request: {e}");
            }
        }
        0
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// The offsets of the fields used here; a field in the wrong place would crash the library.
        #[test]
        fn the_structs_have_the_layout_of_the_header() {
            assert_eq!(std::mem::offset_of!(Model, nemo_ctc), 32);
            assert_eq!(std::mem::offset_of!(Model, tokens), 96);
            assert_eq!(std::mem::offset_of!(Config, model), 8);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The four entries `stt-kkru` lacks: 109 bytes, appended once, also after an append that was cut off.
    #[test]
    fn the_metadata_is_appended_once_to_a_checked_model() {
        let suffix = metadata_suffix(&KKRU_METADATA);
        assert_eq!(suffix.len(), 109);
        assert_eq!(&suffix[..16], b"\x72\x12\x0a\x0avocab_size\x12\x04");
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("model.onnx");
        std::fs::write(&file, b"published").unwrap();
        for _ in 0..2 {
            complete_model(&file, 9).unwrap();
            assert_eq!(std::fs::metadata(&file).unwrap().len(), 9 + 109);
        }
        std::fs::write(&file, [&b"published"[..], &suffix[..7]].concat()).unwrap();
        complete_model(&file, 9).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), [&b"published"[..], &suffix[..]].concat());
        assert!(complete_model(&file, 9999).is_err());
    }

    #[test]
    fn a_long_recording_is_cut_into_short_pieces_and_loses_nothing() {
        let sound: Vec<f32> = (0..16_000 * 65).map(|i| if (i / 16_000) % 7 == 0 { 0.0 } else { 0.5 }).collect();
        let parts = pieces(&sound, 16_000);
        assert!(parts.iter().all(|p| p.len() <= 16_000 * PIECE_SEC) && parts.len() >= 4);
        assert_eq!(parts.iter().map(|p| p.len()).sum::<usize>(), sound.len());
        assert_eq!(pieces(&sound[..100], 16_000).len(), 1);
    }

    #[test]
    fn the_arguments_come_back_as_they_were_sent() {
        let a = WorkerArgs { library: "C:\\a b\\x.dll".into(), model: "C:\\m.onnx".into(), tokens: "C:\\t.txt".into(), port: 1234, threads: 4, gigaam: None };
        assert_eq!(WorkerArgs::parse(&a.to_args()), Some(a.clone()));
        let with = WorkerArgs { gigaam: Some("C:\\a b\\gigaam-v4".into()), ..a };
        assert_eq!(WorkerArgs::parse(&with.to_args()), Some(with));
    }
}
