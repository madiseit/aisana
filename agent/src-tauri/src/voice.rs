//! Wiring of the voice package (M21): builds the `VoiceService` and the `Host` (pipeline, microphone, hotkey) from aisana-core,
//! forwards every change of the status to the settings window as the event `voice-status`, and owns the window of the pill
//! (created when a request of the PC starts, destroyed when it is idle again; DATA_MODEL.md 12.6). The IPC commands live in
//! `commands.rs`.

use std::path::Path;
use std::sync::{Arc, OnceLock};

use aisana_core::ai::download::{parse_manifest, Downloader, ManifestEntry};
use aisana_core::ai::service::{default_root, DetectProbe, VoiceDeps, VoiceService};
use aisana_core::voice::host::{Host, PillCmd};
use aisana_core::Agent;
use tauri::{AppHandle, Emitter, Manager};

/// `shared/ai/manifest.json`: the bundled resource, or the repository copy when running from a checkout.
fn load_manifest(app: &AppHandle) -> Vec<ManifestEntry> {
    let bundled = app.path().resolve("ai/manifest.json", tauri::path::BaseDirectory::Resource).ok();
    let dev = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("shared").join("ai").join("manifest.json");
    for path in bundled.into_iter().chain(std::iter::once(dev)) {
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        match parse_manifest(&text) {
            Ok(entries) => return entries,
            Err(e) => tracing::error!("voice manifest {} is invalid: {e}", path.display()),
        }
    }
    // Without the list `Turn on voice control` answers "The voice package list is incomplete".
    Vec::new()
}

/// The voice host shows a request of the PC: the island draws it (T26.4); `idle` takes it away.
fn pill(app: &AppHandle, cmd: PillCmd) {
    match cmd {
        PillCmd::Show(payload) => crate::island::on_voice(app, Some(payload)),
        PillCmd::Destroy => crate::island::on_voice(app, None),
    }
}
/// Where the model files are kept, their list and what may be downloaded from. A debug build of a test copy can take a
/// stand-in list served by this PC (`AISANA_AI_MANIFEST`) and keep the files in its own folder: a live check then
/// touches no installed model and fetches no gigabytes. A release build has none of it.
fn sources(app: &AppHandle, _agent: &Agent) -> (std::path::PathBuf, Vec<ManifestEntry>, Downloader) {
    #[cfg(debug_assertions)]
    if let (Some(_), Some(list)) = (std::env::var_os("AISANA_CONFIG_DIR"), std::env::var_os("AISANA_AI_MANIFEST")) {
        let entries = std::fs::read_to_string(list).ok().and_then(|t| serde_json::from_str::<Vec<ManifestEntry>>(&t).ok()).unwrap_or_default();
        return (_agent.config_dir().join("ai"), entries, Downloader::with_hosts(&["127.0.0.1"]));
    }
    (default_root(), load_manifest(app), Downloader::default())
}

pub fn setup(app: &AppHandle, agent: &Agent) {
    let tauri::async_runtime::RuntimeHandle::Tokio(handle) = tauri::async_runtime::handle();
    let window = app.clone();
    let host_cell: Arc<OnceLock<Host>> = Arc::new(OnceLock::new());
    let cell = host_cell.clone();
    let screen_help = agent.clone();
    let language = agent.clone();
    // T32.H.4: helpers an earlier run left behind (a killed or hung agent) are ended before new ones start.
    aisana_core::children::sweep(&default_root());
    let (root, manifest, downloader) = sources(app, agent);
    let deps = VoiceDeps {
        screen_help: Arc::new(move || screen_help.voice_context_enabled()),
        language: Arc::new(move || aisana_core::tray_text::agent_language(language.layout().display.language.as_deref()).to_string()),
        root,
        settings_path: agent.config_dir().join("voice.json"),
        manifest,
        hardware: Arc::new(DetectProbe),
        mics: Arc::new(aisana_core::voice::mic::list_mics),
        downloader,
        layers: Arc::new(agent.clone()),
        emit: Arc::new(move |status| {
            let _ = window.emit("voice-status", status.clone());
            if let Some(host) = cell.get() {
                host.on_status(&status);
            }
        }),
    };
    let service = match VoiceService::new(handle.clone(), deps) {
        Ok(service) => service,
        Err(e) => {
            tracing::error!("voice control did not start: {e}");
            return;
        }
    };
    let pill_app = app.clone();
    let host = Host::new(handle, agent.clone(), service.clone(), Arc::new(move |cmd| pill(&pill_app, cmd)));
    let _ = host_cell.set(host.clone());
    // Voice control may be on already (installed earlier): the hotkey and the phones need it from the start.
    host.on_status(&service.status());
    // T32.1: the settings window and the dot in the tray follow the wake word.
    let window = app.clone();
    host.wake().listen(Arc::new(move |status| {
        let _ = window.emit("wake-status", status.clone());
        crate::tray::show_wake(&window, status.enabled && status.installed);
    }));
    // M48 (T48.4): the island, the mini panel and the tray icon follow the event `face`.
    let window = app.clone();
    host.on_face(Arc::new(move |face| {
        crate::tray::show_face(&window, face.state);
        let _ = window.emit("face", face);
    }));
    crate::tray::show_face(app, host.face().state);
    app.manage(service);
    // T48.3f: the home page reads the list again.
    let (mut recent, window) = (host.recent_changes(), app.clone());
    tauri::async_runtime::spawn(async move {
        while recent.changed().await.is_ok() {
            let _ = tauri::Emitter::emit(&window, "voice_recent_changed", ());
        }
    });
    // T71.3s: one card of the Talk screen changed.
    let window = app.clone();
    host.on_task_changed(std::sync::Arc::new(move |card| {
        let _ = tauri::Emitter::emit(&window, "task_changed", card);
    }));
    // T72.7: the words of a `draft` listening of the orb.
    let window = app.clone();
    host.on_voice_draft(std::sync::Arc::new(move |draft| {
        let _ = tauri::Emitter::emit(&window, "voice_draft", draft);
    }));
    // T80: the settings row of the smart mode follows it.
    let window = app.clone();
    host.on_smart_changed(std::sync::Arc::new(move |mode| {
        let _ = tauri::Emitter::emit(&window, "aisana://smart", mode);
    }));
    // T79.3: the "Text" window of the island.
    let window = app.clone();
    host.on_text_tool(std::sync::Arc::new(move |tool| {
        let _ = tauri::Emitter::emit(&window, "aisana://text_tool", tool);
    }));
    // T78.1: the windows are told the timers when they change.
    let window = app.clone();
    host.on_timers(move |list| {
        let _ = tauri::Emitter::emit(&window, "aisana://voice_timers", list);
    });
    app.manage(host);
}
