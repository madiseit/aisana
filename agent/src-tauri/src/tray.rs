//! System tray icon and its menu.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use aisana_core::tray_text::{agent_language, tray_text, update_available_text, TrayKey};
use aisana_core::voice::face::FaceState;
use aisana_core::voice::host::Host;
use aisana_core::Agent;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

/// The items of the tray menu, kept so that their texts can change when the language does.
struct TrayItems {
    menu: Menu<tauri::Wry>,
    open: MenuItem<tauri::Wry>,
    pair: MenuItem<tauri::Wry>,
    quit: MenuItem<tauri::Wry>,
    /// `Update available (X.Y.Z)`: in the menu only while a newer release is known.
    update: MenuItem<tauri::Wry>,
    /// The version the update item names now, `None` while the item is not in the menu.
    update_version: Mutex<Option<String>>,
    /// T32.1: the icon carries the dot of the microphone now.
    wake_dot: Mutex<bool>,
    /// M48: latest face state reported by `Host::on_face`.
    face_state: Mutex<FaceState>,
    /// M48: last 24 px tray ring frame pushed to the OS tray icon.
    ring_state: Mutex<TrayRingState>,
}

/// T31.5: when the settings window was asked for, until the new window reports its first frame.
#[derive(Default)]
pub struct WindowOpening(pub Mutex<Option<Instant>>);

/// Shows the settings window. It is destroyed when closed (DATA_MODEL.md 10.1: no WebView2 processes while it is shut),
/// so it is created again here from the same config entry.
pub fn show_settings(app: &AppHandle) {
    open_settings(app, None);
}

/// T29.6: shows the settings window at a target of the window (`keys:catalog:<id>`): a window that is open hears the event, a
/// new one finds the target in its address.
pub fn show_settings_at(app: &AppHandle, target: &str) {
    open_settings(app, Some(target));
}

fn open_settings(app: &AppHandle, target: Option<&str>) {
    let window = match app.get_webview_window("settings") {
        Some(w) => {
            if let Some(target) = target {
                let _ = app.emit("aisana://navigate", target);
            }
            w
        }
        None => {
            if let Some(opening) = app.try_state::<WindowOpening>() {
                *opening.0.lock().unwrap() = Some(Instant::now());
            }
            let Some(mut cfg) = app.config().app.windows.iter().find(|w| w.label == "settings").cloned() else { return };
            // Only the characters of a catalog id: the target goes into the address as it is.
            if let Some(target) = target.filter(|t| t.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, ':' | '.' | '_' | '-'))) {
                cfg.url = tauri::WebviewUrl::App(format!("index.html?go={target}").into());
            }
            let started = Instant::now();
            match tauri::WebviewWindowBuilder::from_config(app, &cfg).and_then(|b| b.build()) {
                Ok(w) => {
                    // The part of the opening that is WebView2 itself; the rest is the page.
                    tracing::info!("settings window: created in {} ms", started.elapsed().as_millis());
                    w
                }
                Err(e) => {
                    tracing::error!("cannot create the settings window: {e}");
                    return;
                }
            }
        }
    };
    let _ = window.show();
    let _ = window.unminimize();
    let _ = window.set_focus();
}

/// How long the helpers and the agent, stopped side by side, may take to end politely (T37.5).
const POLITE: Duration = Duration::from_secs(5);
/// Whatever still hangs after this long, the process leaves: the job objects take the helpers with it (T32.H.4).
const LEAVE_AFTER: Duration = Duration::from_secs(6);

/// The only way to leave the app: stop the helpers and the agent cleanly, then exit - in a bounded time.
pub fn quit(app: &AppHandle) {
    std::thread::spawn(|| {
        std::thread::sleep(LEAVE_AFTER);
        tracing::warn!("quit did not finish in time, leaving now");
        std::process::exit(0);
    });
    stop_all(app);
    app.exit(0);
}

/// A copy that has already recovered does it again only after this long: a browser that keeps dying must not make the app
/// start over and over.
const RECOVER_AGAIN: Duration = Duration::from_secs(300);
const RECOVERED: &str = "AISANA_RECOVERED";
/// T78.16: set by a press on the notification: the new run shows its window even when started minimized.
pub const OPEN_WINDOW: &str = "AISANA_OPEN_WINDOW";
/// When the tray appeared, which is when the app was ready.
static STARTED: OnceLock<Instant> = OnceLock::new();

/// Whether a dead browser process restarts the app: always the first time, then only after a long healthy run.
fn may_recover(recovered_before: bool, up: Duration) -> bool {
    !recovered_before || up >= RECOVER_AGAIN
}

/// T35.S: the browser process of WebView2 died, the app starts itself anew (once, see `may_recover`).
pub fn recover(app: &AppHandle) {
    let up = STARTED.get().map_or(Duration::ZERO, Instant::elapsed);
    if !may_recover(std::env::var_os(RECOVERED).is_some(), up) {
        tracing::error!("webview: the browser process died again; Aisana is not started anew by itself");
        tell_windows_closed(app);
        return;
    }
    tracing::warn!("webview: the browser process died, Aisana starts anew");
    start_anew(app);
}

/// T78.16: once for a run, a notification of Windows says the windows are gone; a press starts Aisana anew and opens them.
fn tell_windows_closed(app: &AppHandle) {
    static TOLD: AtomicBool = AtomicBool::new(false);
    if TOLD.swap(true, Ordering::SeqCst) {
        return;
    }
    let (lang, app) = (current_language(app), app.clone());
    // Not on the thread of the event: looking through the programs takes a moment.
    std::thread::spawn(move || {
        let line = aisana_core::toast::rivatuner_running().then(|| tray_text(lang, TrayKey::WindowsRivaTuner));
        let pressed = app.clone();
        let shown = aisana_core::toast::show(&app.config().identifier, tray_text(lang, TrayKey::WindowsClosed), line, move || {
            std::env::set_var(OPEN_WINDOW, "1");
            start_anew(&pressed);
        });
        if let Err(e) = shown {
            tracing::warn!("webview: the notification was not shown: {e}");
        }
    });
}

fn start_anew(app: &AppHandle) {
    static RUNNING: AtomicBool = AtomicBool::new(false);
    if RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    // The new process inherits it.
    std::env::set_var(RECOVERED, "1");
    let app = app.clone();
    // Not on the thread of the event: stopping waits for work that may need it.
    std::thread::spawn(move || {
        stop_all(&app);
        app.restart();
    });
}

fn stop_all(app: &AppHandle) {
    let host = app.try_state::<Host>().map(|h| h.inner().clone());
    let agent = app.try_state::<Agent>().map(|a| a.inner().clone());
    let began = Instant::now();
    // T73.7: which of the two did not stop is said in the log.
    let (helpers_done, agent_done) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let (helpers_flag, agent_flag) = (helpers_done.clone(), agent_done.clone());
    tauri::async_runtime::block_on(async {
        let helpers = tauri::async_runtime::spawn(async move {
            if let Some(host) = host {
                host.stop_helpers().await;
            }
            helpers_flag.store(true, Ordering::SeqCst);
        });
        let agent = tauri::async_runtime::spawn(async move {
            if let Some(agent) = agent {
                agent.shutdown().await;
            }
            agent_flag.store(true, Ordering::SeqCst);
        });
        let both = async {
            let _ = helpers.await;
            let _ = agent.await;
        };
        match tokio::time::timeout(POLITE, both).await {
            Ok(()) => tracing::info!("stopped in {} ms", began.elapsed().as_millis()),
            Err(_) => tracing::warn!("stopping did not finish in time: helpers stopped = {}, agent stopped = {}", helpers_done.load(Ordering::SeqCst), agent_done.load(Ordering::SeqCst)),
        }
    });
}

/// The language of the tray now: `display.language` of the layout, `auto` following Windows.
fn current_language(app: &AppHandle) -> &'static str {
    let setting = app.try_state::<Agent>().and_then(|agent| agent.layout().display.language);
    agent_language(setting.as_deref())
}

/// Puts the texts of the menu in the language of the layout; called after the layout was saved.
pub fn refresh_language(app: &AppHandle) {
    let Some(items) = app.try_state::<TrayItems>() else { return };
    let lang = current_language(app);
    let _ = items.open.set_text(tray_text(lang, TrayKey::OpenSettings));
    let _ = items.pair.set_text(tray_text(lang, TrayKey::PairDevice));
    let _ = items.quit.set_text(tray_text(lang, TrayKey::Quit));
    if *items.wake_dot.lock().unwrap() {
        if let Some(tray) = app.tray_by_id("main") {
            if let Err(e) = tray.set_tooltip(Some(tray_text(lang, TrayKey::WakeListening))) {
                tracing::warn!("tray tooltip: {e}");
            }
        }
    }
    let shown = items.update_version.lock().unwrap().clone();
    if let Some(version) = shown {
        let _ = items.update.set_text(update_available_text(lang, &version));
    }
}

/// Shows `Update available (X.Y.Z)` in the menu while a newer release is known (`Some`), removes it otherwise.
pub fn show_update(app: &AppHandle, version: Option<&str>) {
    let Some(items) = app.try_state::<TrayItems>() else { return };
    let mut shown = items.update_version.lock().unwrap();
    match (version, shown.is_some()) {
        (Some(v), was_shown) => {
            let _ = items.update.set_text(update_available_text(current_language(app), v));
            if !was_shown {
                // After `Open settings` and `Pair a device`, before the separator.
                let _ = items.menu.insert(&items.update, 2);
            }
            *shown = Some(v.to_string());
        }
        (None, true) => {
            let _ = items.menu.remove(&items.update);
            *shown = None;
        }
        (None, false) => {}
    }
}

/// T48.5: static 24 px tray icon frames generated from `@aisana/ui` `RingFace` ("Кольцо").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayRingState {
    Idle,
    Listen,
    Think,
    Error,
    Muted,
}

pub fn ring_icon(state: TrayRingState) -> tauri::image::Image<'static> {
    let rgba: &'static [u8] = match state {
        TrayRingState::Idle => include_bytes!("../icons/tray/idle.rgba"),
        TrayRingState::Listen => include_bytes!("../icons/tray/listen.rgba"),
        TrayRingState::Think => include_bytes!("../icons/tray/think.rgba"),
        TrayRingState::Error => include_bytes!("../icons/tray/error.rgba"),
        TrayRingState::Muted => include_bytes!("../icons/tray/muted.rgba"),
    };
    tauri::image::Image::new(rgba, 24, 24)
}

/// Maps the 10-state `FaceState` + wake-word activity into one of the 5 static 24 px tray frames.
pub fn tray_ring_for_face(face: FaceState, wake_on: bool) -> TrayRingState {
    match face {
        FaceState::Muted => TrayRingState::Muted,
        FaceState::Error => TrayRingState::Error,
        FaceState::Think | FaceState::Work | FaceState::Ask => TrayRingState::Think,
        FaceState::Listen | FaceState::Speak | FaceState::Happy => TrayRingState::Listen,
        FaceState::Idle | FaceState::Sleep => {
            if wake_on {
                TrayRingState::Listen
            } else {
                TrayRingState::Idle
            }
        }
    }
}

fn sync_ring_icon(app: &AppHandle) {
    let (Some(items), Some(tray)) = (app.try_state::<TrayItems>(), app.tray_by_id("main")) else { return };
    let face = *items.face_state.lock().unwrap();
    let wake_on = *items.wake_dot.lock().unwrap();
    let next = tray_ring_for_face(face, wake_on);
    let mut current = items.ring_state.lock().unwrap();
    if *current == next {
        return;
    }
    match tray.set_icon(Some(ring_icon(next))) {
        Ok(()) => *current = next,
        Err(e) => tracing::warn!("tray ring icon: {e}"),
    }
}

/// Switches the tray icon to follow the system-wide M48 `face` event.
pub fn show_face(app: &AppHandle, face: FaceState) {
    let Some(items) = app.try_state::<TrayItems>() else { return };
    *items.face_state.lock().unwrap() = face;
    sync_ring_icon(app);
}

/// T32.1 / T48.5: while the wake word is on, the tray icon shows the active `Listen` ring frame when idle.
pub fn show_wake(app: &AppHandle, on: bool) {
    let (Some(items), Some(tray)) = (app.try_state::<TrayItems>(), app.tray_by_id("main")) else { return };
    let changed = {
        let mut shown = items.wake_dot.lock().unwrap();
        let diff = *shown != on;
        *shown = on;
        diff
    };
    if changed {
        let tooltip = if on { tray_text(current_language(app), TrayKey::WakeListening) } else { "Aisana" };
        if let Err(e) = tray.set_tooltip(Some(tooltip)) {
            tracing::warn!("tray tooltip of the wake word: {e}");
        }
    }
    sync_ring_icon(app);
}

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let _ = STARTED.set(Instant::now());
    let lang = current_language(app);
    let open = MenuItem::with_id(app, "open", tray_text(lang, TrayKey::OpenSettings), true, None::<&str>)?;
    let pair = MenuItem::with_id(app, "pair", tray_text(lang, TrayKey::PairDevice), true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "quit", tray_text(lang, TrayKey::Quit), true, None::<&str>)?;
    let update = MenuItem::with_id(app, "update", update_available_text(lang, ""), true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &pair, &separator, &quit_item])?;
    app.manage(TrayItems {
        menu: menu.clone(),
        open,
        pair,
        quit: quit_item,
        update,
        update_version: Mutex::new(None),
        wake_dot: Mutex::new(false),
        face_state: Mutex::new(FaceState::Idle),
        ring_state: Mutex::new(TrayRingState::Idle),
    });

    let builder = TrayIconBuilder::with_id("main")
        .tooltip("Aisana")
        .icon(ring_icon(TrayRingState::Idle))
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_settings(app),
            "pair" => {
                show_settings(app);
                let _ = app.emit("aisana://navigate", "pairing");
            }
            "update" => {
                show_settings(app);
                let _ = app.emit("aisana://navigate", "about");
            }
            "quit" => quit(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            // T32.3: the left click opens the mini panel; the menu with "Open settings" stays on the right one.
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, position, .. } = event {
                crate::mini::toggle(tray.app_handle(), position);
            }
        });
    builder.build(app)?;
    // A check may have finished before the tray existed.
    if let Some(agent) = app.try_state::<Agent>() {
        show_update(app, agent.update_status().available.as_ref().map(|a| a.version.as_str()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dead_browser_restarts_the_app_once_and_again_only_after_a_long_run() {
        assert!(may_recover(false, Duration::ZERO));
        assert!(!may_recover(true, Duration::from_secs(10)));
        assert!(may_recover(true, RECOVER_AGAIN));
    }

    #[test]
    fn tray_ring_frames_are_24x24_rgba() {
        for state in [
            TrayRingState::Idle,
            TrayRingState::Listen,
            TrayRingState::Think,
            TrayRingState::Error,
            TrayRingState::Muted,
        ] {
            let icon = ring_icon(state);
            assert_eq!(icon.width(), 24);
            assert_eq!(icon.height(), 24);
            assert_eq!(icon.rgba().len(), 24 * 24 * 4);
            assert!(icon.rgba().iter().any(|&b| b > 0));
        }
    }

    #[test]
    fn tray_ring_maps_all_10_face_states() {
        assert_eq!(tray_ring_for_face(FaceState::Idle, false), TrayRingState::Idle);
        assert_eq!(tray_ring_for_face(FaceState::Sleep, false), TrayRingState::Idle);
        assert_eq!(tray_ring_for_face(FaceState::Idle, true), TrayRingState::Listen);
        assert_eq!(tray_ring_for_face(FaceState::Sleep, true), TrayRingState::Listen);
        assert_eq!(tray_ring_for_face(FaceState::Listen, false), TrayRingState::Listen);
        assert_eq!(tray_ring_for_face(FaceState::Speak, false), TrayRingState::Listen);
        assert_eq!(tray_ring_for_face(FaceState::Happy, false), TrayRingState::Listen);
        assert_eq!(tray_ring_for_face(FaceState::Think, false), TrayRingState::Think);
        assert_eq!(tray_ring_for_face(FaceState::Work, false), TrayRingState::Think);
        assert_eq!(tray_ring_for_face(FaceState::Ask, false), TrayRingState::Think);
        assert_eq!(tray_ring_for_face(FaceState::Error, false), TrayRingState::Error);
        assert_eq!(tray_ring_for_face(FaceState::Muted, true), TrayRingState::Muted);
    }
}
