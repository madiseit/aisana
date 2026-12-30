//! T56.1: recognition by a sherpa-onnx offline model on the processor, for the measurement (the agent uses the same
//! `voice::stt_engine` for `stt-kkru`). Reads a list of WAV files, writes one JSON line per file: what was heard and
//! how long it took. The commands and the word errors are scored from these lines (`stt_commands --heard`,
//! `tools/voice-eval/wer.mjs`).
//!
//!   cargo run --release -p aisana-core --example stt_sherpa -- <sherpa-onnx-c-api.dll> --kind parakeet|nemo-ctc|omnilingual
//!       --model <folder> --list <list.json> --out <heard.jsonl> [--threads 4] [--hotwords <file, one phrase a line>]

#[cfg(not(windows))]
fn main() {
    eprintln!("stt_sherpa runs on Windows only");
}

#[cfg(windows)]
fn main() {
    use std::io::Write;
    use std::path::PathBuf;
    use std::time::Instant;

    use aisana_core::voice::stt_engine::{wav_samples, Kind, Recognizer};

    let args: Vec<String> = std::env::args().skip(1).collect();
    let get = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let library = PathBuf::from(args.first().expect("<sherpa-onnx-c-api.dll>"));
    let dir = PathBuf::from(get("--model").expect("--model <folder>"));
    let kind = get("--kind").expect("--kind parakeet|nemo-ctc|omnilingual");
    let list: Vec<serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(get("--list").expect("--list <list.json>")).expect("list")).expect("list parses");
    let mut out = std::io::BufWriter::new(std::fs::File::create(get("--out").expect("--out <heard.jsonl>")).expect("out"));

    let tokens = dir.join("tokens.txt");
    // GigaAM v4 publishes its decoder and joiner unquantised.
    let either = |name: &str| Some(dir.join(format!("{name}.int8.onnx"))).filter(|p| p.is_file()).unwrap_or_else(|| dir.join(format!("{name}.onnx")));
    let (model, encoder, decoder, joiner) = (dir.join("model.int8.onnx"), dir.join("encoder.int8.onnx"), either("decoder"), either("joiner"));
    let words = get("--hotwords").map(PathBuf::from);
    let vocab = dir.join("bpe.vocab");
    let score = get("--score").and_then(|t| t.parse().ok()).unwrap_or(1.5);
    let kind = match kind.as_str() {
        "parakeet" => Kind::Parakeet { encoder: &encoder, decoder: &decoder, joiner: &joiner, hotwords: words.as_deref().map(|w| (w, vocab.as_path(), score)) },
        "nemo-ctc" => Kind::NemoCtc { model: &model },
        "omnilingual" => Kind::Omnilingual { model: &model },
        other => panic!("unknown kind {other}"),
    };
    let began = Instant::now();
    let recognizer = Recognizer::open(&library, &kind, &tokens, get("--threads").and_then(|t| t.parse().ok()).unwrap_or(4)).expect("the recognizer loads");
    eprintln!("loaded in {:.2} s", began.elapsed().as_secs_f64());

    for item in &list {
        let path = item["wav"].as_str().expect("wav");
        let (samples, rate) = wav_samples(&std::fs::read(path).expect("wav")).expect("a PCM16 or float WAV");
        let t = Instant::now();
        let text = recognizer.hear(&samples, rate);
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        let line = serde_json::json!({ "lang": item["lang"], "wav": path, "heard": text, "ms": ms, "seconds": samples.len() as f64 / f64::from(rate) });
        writeln!(out, "{line}").expect("write");
    }
    out.flush().expect("write");
    println!("{} files", list.len());
}
