//! T67.1: where the time of a voice command goes. Every WAV of the list is fed in real time into what the microphone
//! feeds (`mic::Capture` with its end-of-phrase detector), and the request goes through the agent's own `Driver`,
//! recognition, phrase table and model, with the models and settings installed on this PC.
//!
//! Nothing of the PC is touched: a command is not executed (its action time is not measured here); only a question for
//! the model is answered for real. The reply is read by the installed Piper voice, silently, up to its first sound.
//!
//!   cargo run --release -p aisana-core --example voice_stages -- <list.json> <copy of voice.json> [passes]
//!
//! list.json: [{ "lang": "ru", "kind": "simple" | "window" | "question", "wav": "...", "say": "..." }]
//!
//! With AISANA_STAGES_COLD=1 the model is out of the memory before every phrase and starts loading at the first sound of
//! speech, as in the agent (T67.3a); with AISANA_STAGES_LAZY=1 it waits until a phrase needs it (T78.3). With AISANA_STAGES_IDLE=<seconds> the servers are left alone for that long after the
//! last phrase, so their memory can be read from outside.
//!
//! T70.10: with AISANA_STAGES_WAKE=1 every WAV begins with the name. The sound goes through the real spotter of the wake
//! word as in its worker; from the detection on it is read as the agent reads the stream (`host::read_wake_stream`), and
//! the name is cut from the text. A phrase the spotter misses ends as `heard: ""`, `wake: false`. With
//! AISANA_STAGES_COLD=all the recognition is out of the memory too and starts loading at the detection.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use aisana_core::ai::download::{parse_manifest, Downloader};
use aisana_core::ai::service::{default_root, DetectProbe, NoLayerMemory, VoiceDeps, VoiceService};
use aisana_core::voice::host::{build_context, is_command, pick_language, read_wake_stream, table_text, translit};
use aisana_core::voice::wake::{self, Gate, Gated, Keyword, PreRoll, Sensitivity};
use aisana_core::voice::wake_engine::Spotter;
use aisana_core::voice::wake_host::Woken;
use aisana_core::voice::namecheck;
use aisana_core::voice::matcher::{joined_prompt, Table};
use aisana_core::voice::mic::{Capture, Listen};
use aisana_core::voice::piper_host::{Dirs, Piper, ReplySettings};
use aisana_core::voice::pipeline::{BoxFut, Driver, Event, Ports, Source, VoiceInfo};
use aisana_core::voice::tools::{Context, RawCall, ToolCall};
use aisana_core::voice::transcript::collapse_command;
use aisana_core::voice::{ask, assist, calc, endpoint::Verdict, llm, safety};
use serde_json::{json, Value};

/// A 16-bit WAV of any rate as 16 kHz mono samples.
fn samples16k(path: &Path) -> Vec<i16> {
    let buf = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let (mut at, mut rate, mut channels, mut data) = (12usize, 16_000u32, 1u16, &buf[0..0]);
    while at + 8 <= buf.len() {
        let size = u32::from_le_bytes(buf[at + 4..at + 8].try_into().unwrap()) as usize;
        let body = &buf[at + 8..(at + 8 + size).min(buf.len())];
        match &buf[at..at + 4] {
            b"fmt " => {
                channels = u16::from_le_bytes([body[2], body[3]]);
                rate = u32::from_le_bytes(body[4..8].try_into().unwrap());
                assert_eq!(u16::from_le_bytes([body[14], body[15]]), 16, "16-bit wav");
            }
            b"data" => data = body,
            _ => {}
        }
        at += 8 + size + (size & 1);
    }
    let raw: Vec<f64> = data.as_chunks::<2>().0.iter().map(|b| f64::from(i16::from_le_bytes(*b))).collect();
    let mono: Vec<f64> = raw.chunks_exact(channels as usize).map(|f| f.iter().sum::<f64>() / f64::from(channels)).collect();
    let n = mono.len() * 16_000 / rate as usize;
    (0..n)
        .map(|i| {
            let x = i as f64 * f64::from(rate) / 16_000.0;
            let k = x as usize;
            (mono[k] + (mono[(k + 1).min(mono.len() - 1)] - mono[k]) * (x - k as f64)).round() as i16
        })
        .collect()
}

/// What is fed for one phrase, and the sample at which the speech is over: the file, then its own quietest 100 ms over
/// and over as the silence after it.
fn take(path: &Path) -> (Vec<i16>, usize) {
    let file = samples16k(path);
    let frame = 320;
    let rms: Vec<f64> = file.chunks(frame).map(|f| (f.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>() / f.len() as f64).sqrt()).collect();
    let peak = rms.iter().fold(0.0f64, |m, v| m.max(*v));
    // Three loud frames in a row: a click after the phrase is not the end of the speech.
    // The whole file is fed: the soft end of a word ("громкость") is quieter than this and was cut off before T70.11.
    let loud = rms.windows(3).rposition(|w| w.iter().all(|v| *v > peak * 0.04));
    let last = loud.map_or(file.len(), |i| ((i + 3) * frame).min(file.len()));
    let quiet = file.chunks_exact(1600).min_by_key(|c| c.iter().map(|s| i64::from(*s).pow(2)).sum::<i64>());
    let quiet: Vec<i16> = quiet.filter(|c| c.iter().all(|s| s.unsigned_abs() < 600)).map_or_else(|| vec![0; 1600], <[i16]>::to_vec);
    let mut out: Vec<i16> = quiet.iter().copied().cycle().take(8000).collect();
    let speech_end = out.len() + last;
    out.extend_from_slice(&file);
    out.extend(quiet.iter().copied().cycle().take(25 * 16_000));
    (out, speech_end)
}

#[derive(Default, Clone)]
struct Marks {
    speech_end: Option<Instant>,
    endpoint: Option<Instant>,
    recognized: Option<Instant>,
    model: bool,
    execute: Option<Instant>,
    executed: Option<Instant>,
    heard: String,
    call: String,
    reply: String,
    over: bool,
    woke: bool,
}

struct Bench {
    service: VoiceService,
    tables: Vec<(String, Arc<Table>)>,
    contexts: Vec<(String, Context)>,
    spoken: Arc<Mutex<String>>,
    marks: Arc<Mutex<Marks>>,
    wav: Mutex<PathBuf>,
    driver: OnceLock<Driver>,
    listening: Mutex<Arc<AtomicBool>>,
    /// The library and the model of the wake word; `None` without AISANA_STAGES_WAKE.
    wake: Option<(PathBuf, PathBuf)>,
}

/// The names that are cut from the text of a request of the wake word.
fn without_name(wake: bool, heard: String, tables: &[(String, Arc<Table>)]) -> String {
    if !wake {
        return heard;
    }
    let forms: Vec<String> = tables.iter().flat_map(|t| t.1.wake_forms()).cloned().collect();
    namecheck::strip(&heard, &forms).unwrap_or(heard)
}

impl Ports for Bench {
    fn env(&self) -> (Arc<Table>, Context) {
        let lang = self.spoken.lock().unwrap().clone();
        let at = self.tables.iter().position(|t| t.0 == lang).unwrap_or(0);
        (self.tables[at].1.clone(), self.contexts[at].1.clone())
    }

    fn transcribe(&self, pcm: Vec<u8>) -> BoxFut<Result<String, String>> {
        let sup = self.service.supervisor().clone();
        let (tables, contexts) = (self.tables.clone(), self.contexts.clone());
        let (chosen, marks, wake) = (self.spoken.clone(), self.marks.clone(), self.wake.is_some());
        Box::pin(async move {
            let langs: Vec<String> = tables.iter().map(|t| t.0.clone()).collect();
            let words = tables.iter().skip(1).fold(tables[0].1.stt_prompt(), |w, t| joined_prompt(&w, &t.1.stt_prompt()));
            let command = |text: &str, language: &str| {
                let heard = without_name(wake, collapse_command(text), &tables);
                let (heard, language) = translit(&heard, &tables, true).unwrap_or_else(|| (heard, language.to_string()));
                tables.iter().find(|t| t.0 == language).zip(contexts.iter().find(|c| c.0 == language)).is_some_and(|(t, c)| is_command(&t.1, &c.1, &heard))
            };
            let said = sup.transcribe_command_among(&pcm, &langs[0], &langs[1..], Some(&words), &command).await?;
            let heard = without_name(wake, collapse_command(&said.text), &tables);
            let (heard, found) = translit(&heard, &tables, true).unwrap_or((heard, said.language));
            let spoken = pick_language(&heard, &found, &langs, |l| tables.iter().find(|t| t.0 == l).map(|t| t.1.clone()));
            *chosen.lock().unwrap() = spoken;
            let mut m = marks.lock().unwrap();
            m.recognized = Some(Instant::now());
            m.heard = heard.clone();
            Ok(heard)
        })
    }

    fn speech_began(&self) {
        // T78.3: "lazy" measures a model that starts only when a phrase needs it.
        if std::env::var_os("AISANA_STAGES_LAZY").is_none() {
            self.service.supervisor().preload_llm();
        }
    }

    fn quick_command(&self, pcm: Vec<u8>) -> BoxFut<bool> {
        let sup = self.service.supervisor().clone();
        let (tables, contexts, wake) = (self.tables.clone(), self.contexts.clone(), self.wake.is_some());
        Box::pin(async move {
            let langs: Vec<String> = tables.iter().map(|t| t.0.clone()).collect();
            let Some((text, language)) = sup.hear_first(&pcm, &langs[0], &langs[1..]).await else { return false };
            let heard = without_name(wake, collapse_command(&text), &tables);
            let (heard, language) = translit(&heard, &tables, true).unwrap_or((heard, language));
            eprintln!("probe: '{heard}' ({language})");
            let ends = |heard: &str, language: &str| tables.iter().find(|t| t.0 == language).zip(contexts.iter().find(|c| c.0 == language)).is_some_and(|(t, c)| safety::ends_early(heard, &t.1, &c.1));
            let mut whole = ends(&heard, &language);
            if !whole && wake && sup.second_is_up() && langs.len() > 1 {
                let strip = |text: &str| without_name(true, collapse_command(text), &tables);
                let command = |text: &str, language: &str| ends(&strip(text), language);
                if let Ok(said) = sup.transcribe_command_among(&pcm, &langs[0], &langs[1..], None, &command).await {
                    eprintln!("probe, all languages: '{}' ({})", said.text, said.language);
                    whole = command(&said.text, &said.language);
                }
            }
            whole
        })
    }

    fn after_name(&self, pcm: Vec<u8>, again: bool) -> BoxFut<Option<bool>> {
        let sup = self.service.supervisor().clone();
        let (tables, contexts) = (self.tables.clone(), self.contexts.clone());
        Box::pin(async move {
            let _ = sup.ensure_stt().await;
            let langs: Vec<String> = tables.iter().map(|t| t.0.clone()).collect();
            let (text, language) = sup.hear_first(&pcm, &langs[0], &langs[1..]).await?;
            let heard = collapse_command(&text);
            let forms: Vec<String> = tables.iter().flat_map(|t| t.1.wake_forms()).cloned().collect();
            eprintln!("probe after name: '{heard}' ({language})");
            let read = |heard: &str, language: &str| -> Option<bool> {
                let command = match namecheck::strip(heard, &forms) {
                    Some(command) => command,
                    None if heard.split_whitespace().count() < 2 => return None,
                    None => heard.to_string(),
                };
                if command.is_empty() {
                    return None;
                }
                let (command, language) = translit(&command, &tables, true).unwrap_or_else(|| (command, language.to_string()));
                Some(tables.iter().find(|t| t.0 == language).zip(contexts.iter().find(|c| c.0 == language)).is_some_and(|(t, c)| safety::ends_early(&command, &t.1, &c.1)))
            };
            let found = read(&heard, &language);
            eprintln!("after name: {found:?} again={again}");
            if (again || sup.second_is_up()) && found != Some(true) && langs.len() > 1 {
                let command = |text: &str, language: &str| read(&collapse_command(text), language) == Some(true);
                if let Ok(said) = sup.transcribe_command_among(&pcm, &langs[0], &langs[1..], None, &command).await {
                    eprintln!("all languages: '{}' ({})", said.text, said.language);
                    if read(&collapse_command(&said.text), &said.language) == Some(true) {
                        return Some(true);
                    }
                }
            }
            found
        })
    }

    fn ask_llm(&self, text: String, ctx: Context) -> BoxFut<Option<(RawCall, Option<String>)>> {
        let (sup, lang) = (self.service.supervisor().clone(), self.spoken.lock().unwrap().clone());
        self.marks.lock().unwrap().model = true;
        Box::pin(async move { llm::ask(&sup, &lang, &text, &ctx).await })
    }

    fn execute(&self, call: ToolCall) -> BoxFut<Result<String, String>> {
        {
            let mut m = self.marks.lock().unwrap();
            m.execute.get_or_insert_with(Instant::now);
            m.call = format!("{call:?}");
        }
        let (sup, lang, marks) = (self.service.supervisor().clone(), self.spoken.lock().unwrap().clone(), self.marks.clone());
        Box::pin(async move {
            let result = match &call {
                ToolCall::Ask { question } => {
                    let body = ask::request_body(question, &lang);
                    match assist::chat_text(&sup, &body, ask::ASK_TIMEOUT).await.as_deref().and_then(ask::accept) {
                        Some(ask::Answer::Text(t)) => Ok(t),
                        Some(ask::Answer::Unknown) => Ok(ask::web_reply(question)),
                        None => Err("no answer".to_string()),
                    }
                }
                ToolCall::Calc { expr } => calc::answer(expr).map_err(|e| calc::error_text(&e).to_string()),
                _ => Ok(String::new()),
            };
            let mut m = marks.lock().unwrap();
            m.executed = Some(Instant::now());
            if let Ok(t) = &result {
                m.reply = t.clone();
            }
            result
        })
    }

    fn capture(&self, on: bool) {
        let mut slot = self.listening.lock().unwrap();
        slot.store(false, Ordering::SeqCst);
        if !on {
            return;
        }
        let alive = Arc::new(AtomicBool::new(true));
        *slot = alive.clone();
        let (driver, marks, path) = (self.driver.get().unwrap().clone(), self.marks.clone(), self.wav.lock().unwrap().clone());
        if let Some((library, model)) = self.wake.clone() {
            let sup = self.service.supervisor().clone();
            let handle = tokio::runtime::Handle::current();
            std::thread::spawn(move || wake_capture(&library, &model, &path, driver, marks, &alive, move || {
                let _runtime = handle.enter();
                sup.preload_second(&["ru".to_string(), "en".to_string()]);
                handle.spawn(async move { sup.ensure_stt().await });
            }));
            return;
        }
        std::thread::spawn(move || {
            let (samples, speech_end) = take(&path);
            let mut capture = Capture::listening(16_000, 1, Listen::default());
            let began = Instant::now();
            marks.lock().unwrap().speech_end = Some(began + Duration::from_secs_f64(speech_end as f64 / 16_000.0));
            for (i, frame) in samples.chunks(160).enumerate() {
                // A frame is handed over when its last sample has been "said".
                let due = began + Duration::from_millis(10 * (i as u64 + 1));
                std::thread::sleep(due.saturating_duration_since(Instant::now()));
                if !alive.load(Ordering::SeqCst) {
                    return;
                }
                for fed in capture.feed(frame) {
                    driver.note_speech(fed.decision.speech_ms);
                    driver.push_audio(&fed.pcm);
                    let event = match driver.smart_end(fed.verdict, &fed.decision) {
                        Verdict::Continue => continue,
                        Verdict::End => Event::AudioEnd,
                        Verdict::NoSpeech => Event::NoSpeech,
                    };
                    marks.lock().unwrap().endpoint = Some(Instant::now());
                    driver.handle_event(event);
                    return;
                }
            }
        });
    }

    fn publish(&self, info: VoiceInfo) {
        if matches!(info.state, "done" | "error" | "confirm") {
            let mut m = self.marks.lock().unwrap();
            if m.reply.is_empty() && info.state != "done" {
                m.call = format!("{}{}{}", m.call, if m.call.is_empty() { "" } else { " " }, info.reply_key.unwrap_or(info.state));
            }
            m.over = true;
        }
    }
}

/// The worker of the wake word on a file, in real time, and then the agent's reading of its stream.
fn wake_capture(library: &Path, model: &Path, path: &Path, driver: Driver, marks: Arc<Mutex<Marks>>, alive: &Arc<AtomicBool>, detected: impl FnOnce()) {
    let (samples, speech_end) = take(path);
    let sensitivity = if std::env::var_os("AISANA_STAGES_HIGH").is_some() { Sensitivity::High } else { Sensitivity::Medium };
    let mut spotter = Spotter::open(library, model, &wake::keywords(sensitivity), sensitivity.active_paths()).expect("the spotter");
    let (mut gate, mut roll) = (Gate::default(), PreRoll::default());
    let began = Instant::now();
    marks.lock().unwrap().speech_end = Some(began + Duration::from_secs_f64(speech_end as f64 / 16_000.0));
    let all: Vec<Vec<i16>> = samples.chunks(1600).map(<[i16]>::to_vec).collect();
    let mut chunks = all.into_iter().enumerate();
    let due = |i: usize| std::thread::sleep((began + Duration::from_millis(100 * (i as u64 + 1))).saturating_duration_since(Instant::now()));
    let mut hit = false;
    for (i, chunk) in chunks.by_ref() {
        due(i);
        if !alive.load(Ordering::SeqCst) {
            return;
        }
        roll.push(&chunk);
        let rms = (chunk.iter().map(|s| (f32::from(*s) / 32768.0).powi(2)).sum::<f32>() / chunk.len() as f32).sqrt();
        match gate.feed(chunk, rms) {
            Gated::Skip => {}
            Gated::Close => spotter.reset(),
            Gated::Feed(part) => hit = part.iter().filter_map(|c| spotter.feed(c)).any(Keyword::is_name),
        }
        if hit {
            break;
        }
        // The name is over long ago: the spotter did not hear it.
        if (i + 1) * 1600 > speech_end + 2 * 16_000 {
            break;
        }
    }
    if !hit {
        marks.lock().unwrap().over = true;
        return;
    }
    marks.lock().unwrap().woke = true;
    detected();
    let Some(wake::Line::Wake(before)) = wake::parse_line(&roll.line(Keyword::Name)) else { return };
    driver.prepend(&before);
    let (to, after) = std::sync::mpsc::channel();
    let feeder = alive.clone();
    std::thread::spawn(move || {
        for (i, chunk) in chunks {
            std::thread::sleep((began + Duration::from_millis(100 * (i as u64 + 1))).saturating_duration_since(Instant::now()));
            if !feeder.load(Ordering::SeqCst) || to.send(chunk.iter().flat_map(|s| s.to_le_bytes()).collect()).is_err() {
                return;
            }
        }
    });
    let stop = AtomicBool::new(false);
    let mut over = false;
    read_wake_stream(Woken { before, after, weak: false }, Listen::default(), &stop, |fed| {
        if over || !alive.load(Ordering::SeqCst) {
            stop.store(true, Ordering::SeqCst);
            return;
        }
        driver.note_speech(fed.decision.speech_ms);
        driver.push_audio(&fed.pcm);
        let event = match driver.smart_end(fed.verdict, &fed.decision) {
            Verdict::Continue => return,
            Verdict::End => Event::AudioEnd,
            Verdict::NoSpeech => Event::NoSpeech,
        };
        over = true;
        stop.store(true, Ordering::SeqCst);
        marks.lock().unwrap().endpoint = Some(Instant::now());
        driver.handle_event(event);
    }, |_| {}, |_| {});
}

/// From the request for a reading to its first sound, milliseconds.
fn first_sound(piper: &Piper, voice: &str, lang: &str, text: &str) -> Option<f64> {
    let said = aisana_core::voice::spoken::for_speech(text, lang);
    let began = Instant::now();
    let first = Mutex::new(None);
    let alive = || first.lock().unwrap().is_none();
    let _ = piper.read(voice, &said, 1.1, &alive, &mut |_| {
        first.lock().unwrap().get_or_insert(began.elapsed());
    });
    let got = *first.lock().unwrap();
    got.map(|d| d.as_secs_f64() * 1000.0)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(worker) = aisana_core::voice::stt_engine::WorkerArgs::parse(&args) {
        std::process::exit(aisana_core::voice::stt_engine::run_worker(&worker));
    }
    if let Some(worker) = aisana_core::voice::vosk_engine::WorkerArgs::parse(&args) {
        std::process::exit(aisana_core::voice::vosk_engine::run_worker(&worker));
    }
    if let Some(worker) = aisana_core::voice::piper_engine::VoiceFiles::parse(&args) {
        std::process::exit(aisana_core::voice::piper_engine::run_worker(&worker));
    }
    std::env::set_var("AISANA_TTS_SILENT", "1");
    let list: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(&args[0]).expect("list.json")).expect("list parses");
    let passes: usize = args.get(2).and_then(|p| p.parse().ok()).unwrap_or(3);
    let settings_path = PathBuf::from(&args[1]);
    let settings: Value = serde_json::from_str(&std::fs::read_to_string(&settings_path).expect("voice.json")).expect("voice.json parses");
    let langs: Vec<String> = serde_json::from_value(settings["speechLangs"].clone()).expect("speechLangs");
    let manifest = parse_manifest(&std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shared/ai/manifest.json")).expect("manifest")).expect("manifest parses");

    let runtime = tokio::runtime::Runtime::new().expect("runtime");
    let _guard = runtime.enter();
    let service = VoiceService::new(
        runtime.handle().clone(),
        VoiceDeps {
            screen_help: Arc::new(|| false),
            language: Arc::new(|| "ru".to_string()),
            root: default_root(),
            settings_path,
            manifest: manifest.clone(),
            hardware: Arc::new(DetectProbe),
            mics: Arc::new(Vec::new),
            downloader: Downloader::default(),
            layers: Arc::new(NoLayerMemory),
            emit: Arc::new(|_| {}),
        },
    )
    .expect("voice service");
    let sup = service.supervisor().clone();
    let wake_manifest = manifest.clone();

    // The buttons, pages and programs of this PC, read only.
    let config = dirs_config();
    let read = |name: &str| std::fs::read_to_string(config.join(name)).unwrap_or_default();
    let actions = serde_json::from_str(&read("actions.json")).expect("actions.json");
    let layout = serde_json::from_str(&read("layout.json")).expect("layout.json");
    let apps = aisana_core::installed::list_installed_apps();
    let tables: Vec<(String, Arc<Table>)> = langs.iter().map(|l| (l.clone(), Arc::new(Table::parse(table_text(l)).expect("table")))).collect();
    let contexts: Vec<(String, Context)> = langs.iter().map(|l| (l.clone(), build_context(l, &actions, &layout, &apps))).collect();

    let t = Instant::now();
    runtime.block_on(async {
        sup.ensure_stt().await.expect("the recognition starts");
        eprintln!("recognition up in {:.1} s", t.elapsed().as_secs_f64());
        sup.ensure_llm().await.expect("the model starts");
        eprintln!("model up in {:.1} s", t.elapsed().as_secs_f64());
        let _ = sup.transcribe_among(&vec![0u8; 32_000], &langs[0], &langs[1..], None, &|_, _| false).await;
    });
    tokio_sleep(&runtime, 8);

    let piper = Arc::new(Piper::new(Dirs::of(&default_root()), manifest, Downloader::default(), Box::new(ReplySettings::default)));
    let bench = Arc::new(Bench {
        service,
        tables,
        contexts,
        spoken: Arc::new(Mutex::new(langs[0].clone())),
        marks: Arc::default(),
        wav: Mutex::default(),
        driver: OnceLock::new(),
        listening: Mutex::default(),
        wake: std::env::var_os("AISANA_STAGES_WAKE").map(|_| {
            let files = wake::Files::of(&default_root(), &wake_manifest).expect("the wake word in the manifest");
            (files.library().expect("the wake word is installed"), files.model)
        }),
    });
    let driver = Driver::new(runtime.handle().clone(), bench.clone());
    let _ = bench.driver.set(driver.clone());

    // Pass 0 warms everything up (the first answer of the model, every voice) and is not printed.
    for pass in 0..=passes {
        for item in &list {
            let lang = item["lang"].as_str().unwrap();
            *bench.wav.lock().unwrap() = PathBuf::from(item["wav"].as_str().unwrap());
            *bench.marks.lock().unwrap() = Marks::default();
            *bench.spoken.lock().unwrap() = lang.to_string();
            if let Some(cold) = std::env::var_os("AISANA_STAGES_COLD") {
                runtime.block_on(async {
                    sup.stop().await;
                    if cold != "all" {
                        sup.ensure_stt().await.expect("the recognition starts again");
                    }
                });
                tokio_sleep(&runtime, 3);
            }
            driver.handle_event(Event::Start { id: "bench".into(), source: Source::Pc });
            let began = Instant::now();
            while !bench.marks.lock().unwrap().over && began.elapsed() < Duration::from_secs(90) {
                std::thread::sleep(Duration::from_millis(5));
            }
            let m = bench.marks.lock().unwrap().clone();
            let answer_lang = bench.spoken.lock().unwrap().clone();
            driver.handle_event(Event::Cancel);
            let reply = if m.reply.is_empty() {
                match answer_lang.as_str() {
                    "ru" => "Готово",
                    "kk" => "Дайын",
                    _ => "Done",
                }
                .to_string()
            } else {
                m.reply.clone()
            };
            let voice = settings["replyVoices"][answer_lang.as_str()].as_str().unwrap_or_default();
            let sound = first_sound(&piper, voice, &answer_lang, &reply);
            let ms = |a: Option<Instant>, b: Option<Instant>| a.zip(b).map(|(a, b)| (b.saturating_duration_since(a).as_secs_f64() * 1000.0).round());
            let line = json!({
                "pass": pass, "lang": lang, "kind": item["kind"], "say": item["say"], "heard": m.heard, "told": answer_lang,
                "path": if m.model { "model" } else { "table" }, "call": m.call, "reply": reply,
                "wait": ms(m.speech_end, m.endpoint),
                "stt": ms(m.endpoint, m.recognized),
                "understand": ms(m.recognized, m.execute),
                "action": if m.call.starts_with("Ask") { ms(m.execute, m.executed) } else { None },
                "tts": sound.map(f64::round),
                "timeout": !m.over,
                "wake": m.woke,
                "total": ms(m.speech_end, m.execute),
            });
            if pass > 0 {
                println!("{line}");
            } else {
                eprintln!("warm: {line}");
            }
            std::thread::sleep(Duration::from_millis(400));
        }
    }
    piper.unload();
    if let Some(seconds) = std::env::var("AISANA_STAGES_IDLE").ok().and_then(|s| s.parse().ok()) {
        eprintln!("idle for {seconds} s");
        tokio_sleep(&runtime, seconds);
    }
    runtime.block_on(sup.stop());
}

fn dirs_config() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").expect("APPDATA")).join("Aisana")
}

fn tokio_sleep(runtime: &tokio::runtime::Runtime, seconds: u64) {
    runtime.block_on(tokio::time::sleep(Duration::from_secs(seconds)));
}
