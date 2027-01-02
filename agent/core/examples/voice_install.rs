//! Installs the AI package of voice control (the same code as the button `Turn on voice control`) without the window:
//! the files go to `%LOCALAPPDATA%\Aisana\ai`, the settings of this run to the folder given by `--settings`.
//!
//!   cargo run --release -p aisana-core --example voice_install -- --model standard|light --settings <dir>
//!
//! Used once at a release to run `voice_eval` against the real models.
//!
//! T80.19: `--root <dir>` puts the files in a folder of its own (a check of a clean download leaves the installed
//! models alone), `--speech ru,kk` chooses the languages of speech and `--commands` leaves the AI out.

use std::sync::Arc;
use std::time::Duration;

use aisana_core::ai::download::{parse_manifest, Downloader};
use aisana_core::ai::service::{default_root, DetectProbe, ModelChoice, VoiceDeps, VoiceMode, VoiceService, VoiceSetArgs, VoiceState};

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let get = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let model = match get("--model").as_deref() {
        Some("light") => ModelChoice::Light,
        _ => ModelChoice::Standard,
    };
    let settings = std::path::PathBuf::from(get("--settings").expect("--settings <dir>"));
    std::fs::create_dir_all(&settings).expect("settings dir");
    let manifest = parse_manifest(&std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shared/ai/manifest.json")).expect("manifest")).expect("manifest parses");
    let service = VoiceService::new(
        tokio::runtime::Handle::current(),
        VoiceDeps {
            root: get("--root").map(Into::into).unwrap_or_else(default_root),
            settings_path: settings.join("voice.json"),
            manifest,
            hardware: Arc::new(DetectProbe),
            mics: Arc::new(Vec::new),
            downloader: Downloader::default(),
            layers: Arc::new(aisana_core::ai::service::NoLayerMemory),
            emit: Arc::new(|_| {}),
            screen_help: Arc::new(|| false),
            language: Arc::new(|| "en".into()),
        },
    )
    .expect("service");
    let mode = args.iter().any(|a| a == "--commands").then_some(VoiceMode::Commands);
    let speech_langs = get("--speech").map(|l| l.split(',').map(String::from).collect());
    let chosen = service.set(VoiceSetArgs { model: Some(model), mode, speech_langs, ..Default::default() }).expect("the choice");
    println!("the button: {:.3} GB, offered apart: {:?}", chosen.download_gb, chosen.recognition_upgrade_bytes);
    let mut status = service.enable();
    let mut shown = 0u64;
    while matches!(status.state, VoiceState::Downloading) {
        tokio::time::sleep(Duration::from_secs(5)).await;
        status = service.status();
        if let Some(p) = &status.progress {
            let pct = p.done * 100 / p.total.max(1);
            if pct >= shown + 5 {
                shown = pct;
                println!("{pct}% ({:.2} of {:.2} GB)", p.done as f64 / 1e9, p.total as f64 / 1e9);
            }
        }
    }
    println!("state: {:?}, model: {:?}, error: {:?}", status.state, status.model, status.error);
    std::process::exit(if matches!(status.state, VoiceState::Ready) { 0 } else { 1 });
}
