//! T64.5 (D-57): Kazakh commands heard by Vosk (`vosk-model-small-kz`) with a grammar made of the phrase table, in a
//! worker process of the agent (`aisana-agent --vosk-worker ...`). It loads `libvosk.dll` of the pinned release, then
//! answers on a loopback port as the other recognition workers do: `GET /` once the model is loaded, `POST /inference`
//! with a WAV as the body, `{"text": "...", "conf": 0.93}` back. The library is loaded only here, only when Kazakh is
//! among the languages of speech, so a fault of it ends this process and nothing else.

use std::path::{Path, PathBuf};

/// The first argument that turns the executable into the worker.
pub const FLAG: &str = "--vosk-worker";

/// A phrase is a command only when the mean confidence of its words is at least this much (measured in T64.1: 94 %
/// of the owner's phrases, no wrong command); below it the phrase is asked for again.
pub const MIN_CONFIDENCE: f32 = 0.7;

/// The largest request taken: one minute of 16 kHz PCM16 (commands are short).
const MAX_BODY: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq)]
pub struct WorkerArgs {
    pub library: PathBuf,
    pub model: PathBuf,
    /// The JSON array of phrases (and `[unk]`) the recognition is limited to.
    pub grammar: PathBuf,
    pub port: u16,
}

impl WorkerArgs {
    pub fn to_args(&self) -> Vec<String> {
        let path = |p: &Path| p.to_string_lossy().into_owned();
        vec![FLAG.into(), "--library".into(), path(&self.library), "--model".into(), path(&self.model), "--grammar".into(), path(&self.grammar), "--port".into(), self.port.to_string()]
    }

    pub fn parse(args: &[String]) -> Option<WorkerArgs> {
        if args.first().map(String::as_str) != Some(FLAG) {
            return None;
        }
        let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned());
        Some(WorkerArgs { library: value("--library")?.into(), model: value("--model")?.into(), grammar: value("--grammar")?.into(), port: value("--port")?.parse().ok()? })
    }
}

/// The grammar text of Vosk: the phrases, sorted, and `[unk]` for what is none of them.
pub fn grammar_json(phrases: &[String]) -> String {
    let mut all: Vec<&str> = phrases.iter().map(String::as_str).collect();
    all.sort_unstable();
    all.dedup();
    all.push("[unk]");
    serde_json::to_string(&all).unwrap_or_else(|_| "[\"[unk]\"]".into())
}

/// The text and the mean confidence of the words of a `FinalResult` with words switched on; no words, no confidence.
pub fn parse_result(json: &str) -> (String, f32) {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(json) else { return (String::new(), 0.0) };
    let text = value.get("text").and_then(|t| t.as_str()).unwrap_or_default().trim().to_string();
    let confidences: Vec<f64> = value.get("result").and_then(|r| r.as_array()).map(|words| words.iter().filter_map(|w| w.get("conf").and_then(|c| c.as_f64())).collect()).unwrap_or_default();
    let mean = if confidences.is_empty() { 0.0 } else { (confidences.iter().sum::<f64>() / confidences.len() as f64) as f32 };
    (text, mean)
}

/// The phrase to act on: the grammar phrase Vosk heard when it is sure enough, else nothing (the phrase is asked for again).
pub fn confident(text: &str, confidence: f32) -> Option<String> {
    let text = text.trim();
    (!text.is_empty() && !text.contains("[unk]") && confidence >= MIN_CONFIDENCE).then(|| text.to_string())
}

/// The PCM16 samples of a 16 kHz mono WAV (the agent writes exactly that).
pub fn wav_pcm16(buf: &[u8]) -> Option<(Vec<i16>, i32)> {
    let (samples, rate) = super::stt_engine::wav_samples(buf)?;
    Some((samples.iter().map(|s| (s * 32767.0).round().clamp(-32768.0, 32767.0) as i16).collect(), rate))
}

#[cfg(windows)]
pub use engine::run_worker;

#[cfg(not(windows))]
pub fn run_worker(_: &WorkerArgs) -> i32 {
    1
}

#[cfg(windows)]
mod engine {
    use std::ffi::{c_char, c_void, CStr, CString};
    use std::io::{BufRead, Read, Write};

    use windows::core::{HSTRING, PCSTR};
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_WITH_ALTERED_SEARCH_PATH};

    use super::{parse_result, wav_pcm16, WorkerArgs, MAX_BODY};

    // The functions of `vosk_api.h` (0.3.45) used here.
    type ModelNew = unsafe extern "C" fn(*const c_char) -> *mut c_void;
    type Free = unsafe extern "C" fn(*mut c_void);
    type RecognizerNew = unsafe extern "C" fn(*mut c_void, f32, *const c_char) -> *mut c_void;
    type SetWords = unsafe extern "C" fn(*mut c_void, i32);
    type Accept = unsafe extern "C" fn(*mut c_void, *const i16, i32) -> i32;
    type Final = unsafe extern "C" fn(*mut c_void) -> *const c_char;
    type Reset = unsafe extern "C" fn(*mut c_void);
    type LogLevel = unsafe extern "C" fn(i32);

    struct Vosk {
        recognizer: *mut c_void,
        model: *mut c_void,
        free_recognizer: Free,
        free_model: Free,
        accept: Accept,
        finish: Final,
        reset: Reset,
    }

    impl Vosk {
        fn open(args: &WorkerArgs) -> Result<Vosk, String> {
            if !args.library.is_absolute() || !args.library.is_file() {
                return Err("the recognition library is missing".into());
            }
            if !args.model.is_dir() {
                return Err("the recognition model is missing".into());
            }
            let grammar = std::fs::read_to_string(&args.grammar).map_err(|e| format!("the grammar is missing: {e}"))?;
            // The altered search path takes the three libraries beside `libvosk.dll`, not those of Windows.
            let module = unsafe { LoadLibraryExW(&HSTRING::from(args.library.as_os_str()), None, LOAD_WITH_ALTERED_SEARCH_PATH) }.map_err(|e| format!("the recognition library did not load: {e}"))?;
            macro_rules! symbol {
                ($name:literal, $t:ty) => {{
                    let address = unsafe { GetProcAddress(module, PCSTR(concat!($name, "\0").as_ptr())) }.ok_or_else(|| format!("the recognition library has no {}", $name))?;
                    // SAFETY: the signature is the one of `vosk_api.h` of the pinned release.
                    unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, $t>(address) }
                }};
            }
            let log_level: LogLevel = symbol!("vosk_set_log_level", LogLevel);
            let model_new: ModelNew = symbol!("vosk_model_new", ModelNew);
            let recognizer_new: RecognizerNew = symbol!("vosk_recognizer_new_grm", RecognizerNew);
            let set_words: SetWords = symbol!("vosk_recognizer_set_words", SetWords);
            // SAFETY: a plain call; -1 keeps the library quiet.
            unsafe { log_level(-1) };
            let path = CString::new(args.model.to_string_lossy().into_owned()).map_err(|e| e.to_string())?;
            // SAFETY: the path lives until the call returns.
            let model = unsafe { model_new(path.as_ptr()) };
            if model.is_null() {
                return Err("the recognition model did not load".into());
            }
            let grammar = CString::new(grammar).map_err(|e| e.to_string())?;
            // SAFETY: the model is alive; the grammar lives until the call returns (the library copies it).
            let recognizer = unsafe { recognizer_new(model, 16_000.0, grammar.as_ptr()) };
            if recognizer.is_null() {
                return Err("the grammar did not load".into());
            }
            // SAFETY: the recognizer is alive.
            unsafe { set_words(recognizer, 1) };
            Ok(Vosk {
                recognizer,
                model,
                free_recognizer: symbol!("vosk_recognizer_free", Free),
                free_model: symbol!("vosk_model_free", Free),
                accept: symbol!("vosk_recognizer_accept_waveform_s", Accept),
                finish: symbol!("vosk_recognizer_final_result", Final),
                reset: symbol!("vosk_recognizer_reset", Reset),
            })
        }

        /// The text and the mean confidence of one phrase of 16 kHz samples.
        fn hear(&self, samples: &[i16]) -> (String, f32) {
            // SAFETY: the recognizer is alive; the samples are valid for their length; the result is copied before the
            // next call; `reset` clears the state and keeps the grammar.
            unsafe {
                (self.reset)(self.recognizer);
                (self.accept)(self.recognizer, samples.as_ptr(), samples.len() as i32);
                let json = (self.finish)(self.recognizer);
                let heard = if json.is_null() { (String::new(), 0.0) } else { parse_result(&CStr::from_ptr(json).to_string_lossy()) };
                (self.reset)(self.recognizer);
                heard
            }
        }
    }

    impl Drop for Vosk {
        fn drop(&mut self) {
            // SAFETY: created by this library, freed once, the recognizer before its model.
            unsafe {
                (self.free_recognizer)(self.recognizer);
                (self.free_model)(self.model);
            }
        }
    }

    /// One request of the agent: `GET /`, or `POST /inference` with a WAV as the body.
    fn serve(stream: std::net::TcpStream, vosk: &Vosk) -> std::io::Result<()> {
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
        let (status, answer) = if request.starts_with("GET / ") {
            ("200 OK", "{}".to_string())
        } else if request.starts_with("POST /inference ") && length <= MAX_BODY {
            let mut body = vec![0u8; length];
            reader.read_exact(&mut body)?;
            match wav_pcm16(&body) {
                Some((samples, 16_000)) => {
                    let (text, conf) = vosk.hear(&samples);
                    ("200 OK", serde_json::json!({ "text": text, "conf": conf }).to_string())
                }
                _ => ("400 Bad Request", "{}".to_string()),
            }
        } else {
            ("404 Not Found", "{}".to_string())
        };
        let mut stream = reader.into_inner();
        write!(stream, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}", answer.len())
    }

    /// The body of the worker; the return value is the exit code.
    pub fn run_worker(args: &WorkerArgs) -> i32 {
        // Listening before the model is loaded, as the other workers do.
        let listener = match std::net::TcpListener::bind(("127.0.0.1", args.port)) {
            Ok(l) => l,
            Err(e) => {
                eprintln!("error: {e}");
                return 3;
            }
        };
        let vosk = match Vosk::open(args) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("error: {e}");
                return 2;
            }
        };
        println!("recognition model loaded");
        for stream in listener.incoming().flatten() {
            if let Err(e) = serve(stream, &vosk) {
                eprintln!("request: {e}");
            }
        }
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_worker_arguments_survive_the_command_line() {
        let args = WorkerArgs { library: "C:\\v\\libvosk.dll".into(), model: "C:\\v\\model".into(), grammar: "C:\\v\\grammar.json".into(), port: 4242 };
        assert_eq!(WorkerArgs::parse(&args.to_args()), Some(args));
        assert_eq!(WorkerArgs::parse(&["--stt-worker".to_string()]), None);
    }

    #[test]
    fn the_grammar_is_sorted_once_and_ends_with_unknown() {
        let phrases = vec!["б".to_string(), "а".to_string(), "б".to_string()];
        assert_eq!(grammar_json(&phrases), r#"["а","б","[unk]"]"#);
    }

    #[test]
    fn the_confidence_is_the_mean_of_the_words() {
        let json = r#"{"result":[{"conf":1.0,"word":"музыканы"},{"conf":0.6,"word":"қос"}],"text":"музыканы қос"}"#;
        let (text, conf) = parse_result(json);
        assert_eq!(text, "музыканы қос");
        assert!((conf - 0.8).abs() < 1e-6);
        assert_eq!(parse_result("not json"), (String::new(), 0.0));
        assert_eq!(parse_result(r#"{"text":""}"#), (String::new(), 0.0));
    }

    #[test]
    fn only_a_sure_phrase_of_the_list_is_a_command() {
        assert_eq!(confident("музыканы қос", 0.7).as_deref(), Some("музыканы қос"));
        assert_eq!(confident("музыканы қос", 0.69), None, "below the threshold the phrase is asked for again");
        assert_eq!(confident("[unk]", 1.0), None);
        assert_eq!(confident("қос [unk]", 1.0), None);
        assert_eq!(confident("  ", 1.0), None);
    }
}
