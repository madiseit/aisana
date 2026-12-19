//! T33.1: the neural voices outside the agent, in a folder of their own (nothing of an installed Aisana is touched).
//!
//!   piper_say <folder> install <voice id>...                the real download (voice, runtime, espeak-ng)
//!   piper_say <folder> wav <voice id> <out.wav> <text> [speed]  synthesis to a file; prints its speed
//!   piper_say <folder> read <voice id> <text>               a reading through the worker; prints first sound and memory
//!   piper_say <folder> fixture <espeak voice> <phrases.txt> <reference.jsonl> <out.json>
//!                                                           phonemes of espeak-ng against those of piper-phonemize
//!
//! `AISANA_TTS_SILENT=1` makes a reading silent.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Instant;

use aisana_core::ai::download::{parse_manifest, Downloader};
use aisana_core::voice::piper::{assemble, parse_config, sentences};
use aisana_core::voice::piper_engine::{run_worker, Model, Tts, VoiceFiles};
use aisana_core::voice::piper_host::{phonemize, Dirs, Piper, ReplySettings};

fn wav(path: &Path, samples: &[f32], rate: u32) -> std::io::Result<()> {
    let data: Vec<u8> = samples.iter().flat_map(|s| ((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()).collect();
    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    for v in [16u32, 0x0001_0001, rate, rate * 2, 0x0010_0002] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&data);
    std::fs::write(path, out)
}

fn files(piper: &Piper, dirs: &Dirs, id: &str) -> (VoiceFiles, String) {
    let dir = dirs.voice(id);
    let config = parse_config(&std::fs::read_to_string(dir.join("voice.json")).expect("install the voice first")).expect("config");
    let manifest = piper.voices();
    assert!(manifest.iter().any(|v| v.id == id), "no such voice");
    let runtime = std::fs::read_dir(dirs.ai.join("tts")).expect("tts").flatten().find(|e| e.file_name().to_string_lossy().starts_with("tts-runtime-")).expect("the runtime").path();
    let library = aisana_core::ai::service::find_file(&runtime, "sherpa-onnx-c-api.dll").expect("the library");
    (VoiceFiles { library, model: Model::Piper { model: dir.join("model.onnx"), tokens: dir.join("tokens.txt"), noise: [config.noise_scale, config.noise_w, config.length_scale], speaker: 0 } }, config.espeak_voice)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(worker) = VoiceFiles::parse(&args) {
        std::process::exit(run_worker(&worker));
    }
    let root = PathBuf::from(args.first().expect("<folder>"));
    let dirs = Dirs::of(&std::path::absolute(&root).expect("folder").join("ai"));
    let manifest = parse_manifest(&std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shared/ai/manifest.json")).expect("manifest")).expect("manifest parses");
    let piper = Piper::new(dirs.clone(), manifest, Downloader::default(), Box::new(ReplySettings::default));
    match args.get(1).map(String::as_str) {
        Some("install") => {
            let runtime = tokio::runtime::Runtime::new().expect("runtime");
            for id in &args[2..] {
                let began = Instant::now();
                runtime.block_on(piper.download(id)).unwrap_or_else(|e| panic!("{id}: {e}"));
                println!("{id}: installed in {:.0} s, espeak-ng {:?}", began.elapsed().as_secs_f64(), piper.espeak_exe().is_some());
            }
        }
        Some("wav") => {
            let (id, out, text) = (&args[2], PathBuf::from(&args[3]), &args[4]);
            // The speed of the speech (T45.1: the same phrase said slower and faster).
            let speed: f32 = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(1.05);
            let (voice, espeak_voice) = files(&piper, &dirs, id);
            let espeak = piper.espeak_exe().expect("espeak-ng");
            let began = Instant::now();
            let tts = Tts::open(&voice, 4).expect("the voice");
            let load = began.elapsed();
            let config = parse_config(&std::fs::read_to_string(dirs.voice(id).join("voice.json")).expect("config")).expect("config");
            let said = aisana_core::voice::spoken::for_speech(text, &id[..2]);
            let (mut all, mut rate, mut phonemes_ms, mut synth_ms) = (Vec::new(), 22_050, 0.0, 0.0);
            for sentence in sentences(&said) {
                let t = Instant::now();
                let ipa: Vec<String> = sentence.iter().map(|c| phonemize(&espeak, &espeak_voice, &c.text).expect("phonemes")).collect();
                let phonemes = assemble(&sentence, &ipa);
                let unknown: String = phonemes.iter().filter(|c| !config.symbols.keys().any(|k| k.contains(**c))).collect();
                if !unknown.is_empty() {
                    println!("  not in the voice: {:?}", unknown);
                }
                let codes = config.encode(&phonemes);
                phonemes_ms += t.elapsed().as_secs_f64() * 1000.0;
                let t = Instant::now();
                let (samples, r) = tts.say(&codes, speed).expect("sound");
                synth_ms += t.elapsed().as_secs_f64() * 1000.0;
                rate = r;
                all.extend(samples);
                all.extend(std::iter::repeat_n(0.0, r as usize / 8));
            }
            wav(&out, &all, rate).expect("write");
            let seconds = all.len() as f64 / f64::from(rate);
            let peak = all.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            println!("{id}: load {} ms, phonemes {phonemes_ms:.0} ms, synthesis {synth_ms:.0} ms, sound {seconds:.2} s, {:.1}x faster than speech, peak {peak:.2}", load.as_millis(), seconds * 1000.0 / synth_ms);
        }
        Some("read") => {
            let (id, text) = (&args[2], &args[3]);
            let said = aisana_core::voice::spoken::for_speech(text, &id[..2]);
            let peak = AtomicU64::new(0);
            let over = AtomicBool::new(false);
            std::thread::scope(|scope| {
                // The memory of the worker, a few times a second.
                scope.spawn(|| {
                    let me = std::process::id();
                    let mut system = sysinfo::System::new().expect("processes");
                    while !over.load(Ordering::SeqCst) {
                        system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
                        for p in system.processes().values().filter(|p| p.parent().is_some_and(|x| x.as_u32() == me) && p.name().to_string_lossy().starts_with("piper_say")) {
                            peak.fetch_max(p.memory(), Ordering::SeqCst);
                        }
                        std::thread::sleep(std::time::Duration::from_millis(100));
                    }
                });
                for round in ["cold", "warm", "warm"] {
                    let began = Instant::now();
                    let mut first = None;
                    let mut sentences_heard = 0;
                    piper.read(id, &said, 1.05, &|| true, &mut |_| {
                        first.get_or_insert(began.elapsed());
                        sentences_heard += 1;
                    })
                    .expect("reading");
                    println!("{id} {round}: first sound {} ms, whole reading {} ms, sentences {sentences_heard}", first.map_or(0, |f| f.as_millis()), began.elapsed().as_millis());
                }
                over.store(true, Ordering::SeqCst);
            });
            println!("{id}: peak memory of the worker {:.0} MB", peak.load(Ordering::SeqCst) as f64 / 1_048_576.0);
            piper.unload();
        }
        Some("fixture") => {
            let (voice, phrases, reference, out) = (&args[2], &args[3], &args[4], &args[5]);
            let espeak = piper.espeak_exe().expect("espeak-ng");
            let phrases: Vec<String> = std::fs::read_to_string(phrases).expect("phrases").lines().filter(|l| !l.trim().is_empty()).map(str::to_string).collect();
            let reference: Vec<String> = std::fs::read_to_string(reference)
                .expect("reference")
                .lines()
                .map(|l| {
                    let v: serde_json::Value = serde_json::from_str(l).expect("json");
                    v["phonemes"].as_array().expect("phonemes").iter().filter_map(|p| p.as_str()).collect()
                })
                .collect();
            let mut items = Vec::new();
            let mut same = 0;
            for (text, wanted) in phrases.iter().zip(&reference) {
                let mut ipa = Vec::new();
                let mut got = String::new();
                for sentence in sentences(text) {
                    let said: Vec<String> = sentence.iter().map(|c| phonemize(&espeak, voice, &c.text).expect("phonemes").trim().to_string()).collect();
                    got.extend(assemble(&sentence, &said));
                    ipa.push(said);
                }
                if got == *wanted {
                    same += 1;
                } else {
                    println!("differs: {text}\n  aisana     {got}\n  reference {wanted}");
                }
                items.push(serde_json::json!({ "text": text, "espeak": ipa, "reference": wanted, "same": got == *wanted }));
            }
            println!("{voice}: {same} of {} phrases give the phonemes of piper-phonemize", items.len());
            std::fs::write(out, serde_json::to_string_pretty(&items).expect("json") + "\n").expect("write");
        }
        _ => panic!("install | wav | read | fixture"),
    }
}
