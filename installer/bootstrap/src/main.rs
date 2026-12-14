//! T59.2 (D-53, DESIGN 12): `Aisana-Setup`, the frameless window around the NSIS installer of the build. The page
//! (`installer/ui`, until then `stub/`) talks to it only through the bridge of TASKS M59.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod logic;
mod setup;
mod sys;

use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{Emitter, WebviewUrl, WebviewWindowBuilder, WindowEvent};

struct Shell {
    lang: &'static str,
    /// An installation is running: the window cannot be closed.
    running: Arc<AtomicBool>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SetupInfo {
    version: &'static str,
    mode: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    installed_version: Option<String>,
    lang: &'static str,
}

#[derive(Clone, Serialize)]
struct Progress {
    pct: u8,
}

#[derive(Clone, Serialize)]
struct Done {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[tauri::command]
fn setup_info(shell: tauri::State<Shell>) -> SetupInfo {
    let reg = sys::WinRegistry;
    SetupInfo {
        version: setup::VERSION,
        mode: logic::mode(&reg),
        installed_version: logic::installed(&reg).and_then(|i| i.version),
        lang: shell.lang,
    }
}

#[tauri::command]
fn setup_start(app: tauri::AppHandle, shell: tauri::State<Shell>) -> Result<(), String> {
    if shell.running.swap(true, Ordering::SeqCst) {
        return Err("The installation is already running".into());
    }
    let (lang, running) = (shell.lang, shell.running.clone());
    let mode = logic::mode(&sys::WinRegistry);
    std::thread::spawn(move || {
        let result = setup::install(lang, mode, |pct| {
            let _ = app.emit("setup_progress", Progress { pct });
        });
        running.store(false, Ordering::SeqCst);
        let done = match result {
            Ok(()) => Done { ok: true, error: None },
            Err(error) => Done { ok: false, error: Some(error) },
        };
        let _ = app.emit("setup_done", done);
    });
    Ok(())
}

#[tauri::command]
fn setup_launch(app: tauri::AppHandle, shell: tauri::State<Shell>) -> Result<(), String> {
    if shell.running.load(Ordering::SeqCst) {
        return Ok(());
    }
    let exe = setup::install_dir().join(setup::PROGRAM);
    std::process::Command::new(&exe).spawn().map_err(|e| {
        setup::log(&format!("{} did not start: {e}", exe.display()));
        e.to_string()
    })?;
    app.exit(0);
    Ok(())
}

#[tauri::command]
fn setup_open_log() {
    let _ = std::process::Command::new("explorer.exe").arg(setup::log_path()).spawn();
}

#[tauri::command]
fn setup_close(app: tauri::AppHandle, shell: tauri::State<Shell>) {
    if !shell.running.load(Ordering::SeqCst) {
        app.exit(0);
    }
}

fn main() {
    let lang = logic::lang_of(sys::ui_language());
    setup::log(&format!("Aisana-Setup {} (lang {lang})", setup::VERSION));
    if !logic::has_webview2(&sys::WinRegistry) {
        setup::install_plain();
        return;
    }
    let running = Arc::new(AtomicBool::new(false));
    let guard = running.clone();
    tauri::Builder::default()
        .manage(Shell { lang, running })
        .invoke_handler(tauri::generate_handler![setup_info, setup_start, setup_launch, setup_open_log, setup_close])
        .setup(|app| {
            // DESIGN 12: 600 x 400, no frame of Windows (Windows 11 rounds the corners of a window with a shadow).
            WebviewWindowBuilder::new(app, "setup", WebviewUrl::App("index.html".into()))
                .title("Aisana")
                .inner_size(600.0, 400.0)
                .resizable(false)
                .maximizable(false)
                .decorations(false)
                .shadow(true)
                .center()
                .build()?;
            Ok(())
        })
        .on_window_event(move |_, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if guard.load(Ordering::SeqCst) {
                    api.prevent_close();
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("the installer window failed");
}
