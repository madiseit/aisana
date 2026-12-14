//! T59.2 (D-53, DESIGN 12): `Aisana-Setup`, the frameless window around the NSIS installer of the build. The page
//! (`installer/ui`, until then `stub/`) talks to it only through the bridge of TASKS M59.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod logic;
mod setup;
mod sys;

use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

struct Shell {
    lang: &'static str,
    /// An installation is running: the window cannot be closed.
    running: Arc<AtomicBool>,
    /// Aisana has been started (by the button or the countdown): the countdown stops.
    launched: Arc<AtomicBool>,
}

#[derive(Clone, Serialize)]
struct Countdown {
    left: u32,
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
    let (lang, running, launched) = (shell.lang, shell.running.clone(), shell.launched.clone());
    let mode = logic::mode(&sys::WinRegistry);
    std::thread::spawn(move || {
        let result = setup::install(lang, mode, |pct| {
            let _ = app.emit("setup_progress", Progress { pct });
        });
        running.store(false, Ordering::SeqCst);
        let ok = result.is_ok();
        let done = match result {
            Ok(()) => Done { ok: true, error: None },
            Err(error) => Done { ok: false, error: Some(error) },
        };
        let _ = app.emit("setup_done", done);
        if let Some(hwnd) = app.get_webview_window("setup").and_then(|w| w.hwnd().ok()) {
            sys::flash_taskbar(hwnd.0 as *mut std::ffi::c_void);
        }
        if ok {
            auto_launch(&app, &launched);
        }
    });
    Ok(())
}

struct RealClock(Instant);

impl logic::Clock for RealClock {
    fn now(&self) -> Duration {
        self.0.elapsed()
    }
    fn sleep(&self, d: Duration) {
        std::thread::sleep(d);
    }
}

/// T60.F: the countdown after «Done» runs here, not in the page, so that it goes on while the window is hidden or
/// minimized; the page only shows `setup_countdown`.
fn auto_launch(app: &tauri::AppHandle, launched: &AtomicBool) {
    let up = logic::count_down(&RealClock(Instant::now()), logic::LAUNCH_AFTER, &|| launched.load(Ordering::SeqCst), &mut |left| {
        let _ = app.emit("setup_countdown", Countdown { left });
    });
    if up {
        setup::log("launching Aisana after the countdown");
        let _ = launch(app, launched);
    }
}

/// Starts the installed Aisana once (the button and the countdown may both ask) and ends the shell.
fn launch(app: &tauri::AppHandle, launched: &AtomicBool) -> Result<(), String> {
    if launched.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    let exe = setup::install_dir().join(setup::PROGRAM);
    if let Err(e) = std::process::Command::new(&exe).spawn() {
        setup::log(&format!("{} did not start: {e}", exe.display()));
        launched.store(false, Ordering::SeqCst);
        return Err(e.to_string());
    }
    app.exit(0);
    Ok(())
}

#[tauri::command]
fn setup_launch(app: tauri::AppHandle, shell: tauri::State<Shell>) -> Result<(), String> {
    if shell.running.load(Ordering::SeqCst) {
        return Ok(());
    }
    launch(&app, &shell.launched)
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
        .manage(Shell { lang, running, launched: Arc::new(AtomicBool::new(false)) })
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
