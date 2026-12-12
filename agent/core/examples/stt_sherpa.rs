//! T56.1: recognition by a sherpa-onnx offline model on the processor, for the measurement only (the agent does not use
//! it). Reads a list of WAV files, writes one JSON line per file: what was heard and how long it took. The commands and
//! the word errors are scored from these lines (`stt_commands --heard`, `tools/voice-eval/wer.mjs`).
//!
//!   cargo run --release -p decka-core --example stt_sherpa -- <sherpa-onnx-c-api.dll> --kind parakeet|nemo-ctc|omnilingual
//!       --model <folder> --list <list.json> --out <heard.jsonl> [--threads 4] [--hotwords <file, one phrase a line>]
//!
//! The structs are those of `c-api.h` of sherpa-onnx v2.0.3 (the pinned release), field by field.

#[cfg(not(windows))]
fn main() {
    eprintln!("stt_sherpa runs on Windows only");
}

#[cfg(windows)]
fn main() {
    win::run();
}

#[cfg(windows)]
mod win {
    use std::ffi::{c_char, c_void, CStr, CString};
    use std::io::Write;
    use std::path::{Path, PathBuf};
    use std::time::Instant;

    use windows::core::{HSTRING, PCSTR};
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_WITH_ALTERED_SEARCH_PATH};

    type P = *const c_char;

    // Unused model families stay zero; arrays stand for structs made of pointers only.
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

    /// The samples and the rate of a PCM16 or float32 WAV, channels averaged (the library resamples).
    fn wav(path: &Path) -> (Vec<f32>, i32) {
        let buf = std::fs::read(path).expect("wav");
        let (mut at, mut rate, mut channels, mut bits, mut data) = (12usize, 16_000u32, 1u16, 16u16, &buf[0..0]);
        while at + 8 <= buf.len() {
            let size = u32::from_le_bytes(buf[at + 4..at + 8].try_into().unwrap()) as usize;
            let body = &buf[at + 8..(at + 8 + size).min(buf.len())];
            match &buf[at..at + 4] {
                b"fmt " => {
                    channels = u16::from_le_bytes([body[2], body[3]]);
                    rate = u32::from_le_bytes(body[4..8].try_into().unwrap());
                    bits = u16::from_le_bytes([body[14], body[15]]);
                }
                b"data" => data = body,
                _ => {}
            }
            at += 8 + size + (size & 1);
        }
        let all: Vec<f32> = match bits {
            16 => data.as_chunks::<2>().0.iter().map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0).collect(),
            32 => data.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect(),
            other => panic!("{other}-bit wav"),
        };
        let mono = all.chunks_exact(channels as usize).map(|f| f.iter().sum::<f32>() / f32::from(channels)).collect();
        (mono, rate as i32)
    }

    pub fn run() {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let get = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
        let library = PathBuf::from(args.first().expect("<sherpa-onnx-c-api.dll>"));
        let dir = PathBuf::from(get("--model").expect("--model <folder>"));
        let kind = get("--kind").expect("--kind parakeet|nemo-ctc|omnilingual");
        let list: Vec<serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(get("--list").expect("--list <list.json>")).expect("list")).expect("list parses");
        let mut out = std::io::BufWriter::new(std::fs::File::create(get("--out").expect("--out <heard.jsonl>")).expect("out"));

        let module = unsafe { LoadLibraryExW(&HSTRING::from(library.as_os_str()), None, LOAD_WITH_ALTERED_SEARCH_PATH) }.expect("the library loads");
        macro_rules! symbol {
            ($name:literal, $t:ty) => {{
                let address = unsafe { GetProcAddress(module, PCSTR(concat!($name, "\0").as_ptr())) }.expect($name);
                // SAFETY: the signature is the one of `c-api.h` of the pinned release.
                unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, $t>(address) }
            }};
        }
        let create: Create = symbol!("SherpaOnnxCreateOfflineRecognizer", Create);
        let destroy: Destroy = symbol!("SherpaOnnxDestroyOfflineRecognizer", Destroy);
        let new_stream: CreateStream = symbol!("SherpaOnnxCreateOfflineStream", CreateStream);
        let accept: Accept = symbol!("SherpaOnnxAcceptWaveformOffline", Accept);
        let decode: Decode = symbol!("SherpaOnnxDecodeOfflineStream", Decode);
        let result: GetResult = symbol!("SherpaOnnxGetOfflineStreamResult", GetResult);
        let destroy_stream: Destroy = symbol!("SherpaOnnxDestroyOfflineStream", Destroy);
        let destroy_result: DestroyResult = symbol!("SherpaOnnxDestroyOfflineRecognizerResult", DestroyResult);

        let file = |name: &str| {
            let path = dir.join(name);
            assert!(path.is_file(), "{} is missing", path.display());
            CString::new(path.to_string_lossy().into_owned()).expect("path")
        };
        let tokens = file("tokens.txt");
        // SAFETY: a struct of pointers and numbers; zero means "not set" for every one of them.
        let mut config: Config = unsafe { std::mem::zeroed() };
        config.sample_rate = 16_000;
        config.feature_dim = 80;
        config.model.tokens = tokens.as_ptr();
        config.model.num_threads = get("--threads").and_then(|t| t.parse().ok()).unwrap_or(4);
        config.model.provider = c"cpu".as_ptr();
        config.decoding_method = c"greedy_search".as_ptr();
        config.max_active_paths = 4;
        let models: Vec<CString> = match kind.as_str() {
            "parakeet" => vec![file("encoder.int8.onnx"), file("decoder.int8.onnx"), file("joiner.int8.onnx")],
            _ => vec![file("model.int8.onnx")],
        };
        match kind.as_str() {
            "parakeet" => {
                config.model.transducer = [models[0].as_ptr(), models[1].as_ptr(), models[2].as_ptr()];
                config.model.model_type = c"nemo_transducer".as_ptr();
            }
            "nemo-ctc" => config.model.nemo_ctc = models[0].as_ptr(),
            "omnilingual" => config.model.omnilingual = models[0].as_ptr(),
            other => panic!("unknown kind {other}"),
        }
        let hotwords = get("--hotwords").map(|p| CString::new(p).expect("path"));
        let vocab = hotwords.as_ref().map(|_| file("bpe.vocab"));
        if let (Some(hotwords), Some(vocab)) = (&hotwords, &vocab) {
            config.decoding_method = c"modified_beam_search".as_ptr();
            config.hotwords_file = hotwords.as_ptr();
            config.hotwords_score = get("--score").and_then(|t| t.parse().ok()).unwrap_or(1.5);
            config.model.modeling_unit = c"bpe".as_ptr();
            config.model.bpe_vocab = vocab.as_ptr();
        }
        let began = Instant::now();
        // SAFETY: every pointer of the config lives until the call returns (the library copies what it keeps).
        let recognizer = unsafe { create(&config) };
        assert!(!recognizer.is_null(), "the recognizer did not load (see the message of the library above)");
        eprintln!("loaded in {:.2} s", began.elapsed().as_secs_f64());

        for item in &list {
            let path = item["wav"].as_str().expect("wav");
            let (samples, rate) = wav(Path::new(path));
            let t = Instant::now();
            // SAFETY: the recognizer and the stream are alive; the samples are valid for their length; the text is
            // copied before the result is destroyed.
            let text = unsafe {
                let stream = new_stream(recognizer);
                accept(stream, rate, samples.as_ptr(), samples.len() as i32);
                decode(recognizer, stream);
                let heard = result(stream);
                let text = if heard.is_null() || (*heard).text.is_null() { String::new() } else { CStr::from_ptr((*heard).text as *const c_char).to_string_lossy().into_owned() };
                if !heard.is_null() {
                    destroy_result(heard);
                }
                destroy_stream(stream);
                text
            };
            let ms = t.elapsed().as_secs_f64() * 1000.0;
            let line = serde_json::json!({ "lang": item["lang"], "wav": path, "heard": text.trim(), "ms": ms, "seconds": samples.len() as f64 / f64::from(rate) });
            writeln!(out, "{line}").expect("write");
        }
        out.flush().expect("write");
        // SAFETY: created by this library, destroyed once.
        unsafe { destroy(recognizer) };
        println!("{} files", list.len());
    }
}
