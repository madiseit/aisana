//! The window of the island (T26.4): one transparent, always-on-top window at the top centre of the main monitor, in place of
//! the pill of the voice and the strip of the lyrics. What it shows is decided by `aisana_core::island` (tested there); this file
//! samples the sources (the voice host, the sections of the agent), polls the cursor, lets clicks through everywhere except on
//! the visible panel, and sends the event `island_state` to the page.
//!
//! The page draws the panel's own dense surface (DESIGN 11.2, 2026-12-14): no system backdrop (`set_effects`) on the window,
//! which would fill its whole rectangle and bring back the Windows frame.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aisana_core::island::{add_speaking_part, add_stop_hint, question_payload, voice_view, Align, Inputs, Keep, Machine, Mode, Reopen, Settings, TimerWatch, VoiceInput};
use aisana_core::lyrics_overlay::{foreground_is_fullscreen, island_lyrics, ms_until_first_line, previous_line, song_stays, synced_lines, two_lines, visible, Inputs as LyricsInputs, Words};
use aisana_core::model::MediaInfo;
use aisana_core::overlay;
use aisana_core::voice::host::Host;
use aisana_core::voice::orb;
use aisana_core::Agent;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder};

use serde::Serialize;


#[derive(Serialize, Clone, PartialEq)]
struct Lines {
    prev: Option<String>,
    current: Option<String>,
    next: Option<String>,
    /// Milliseconds until the first line of the song, in whole seconds; `None` once it has started.
    first_in_ms: Option<u64>,
    /// Milliseconds until the next line begins: the song is looked at again then (T32.F). Not for the page.
    #[serde(skip)]
    next_change_ms: Option<u64>,
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// The two lines for the moment `now`: the song position (plus the time since it was reported, while it plays) and the shift.
fn lines_now(media: &MediaInfo, lyrics: &Value, now: u64) -> Option<Lines> {
    let lines = synced_lines(lyrics)?;
    let offset = lyrics.get("offsetMs").and_then(Value::as_i64).unwrap_or(0);
    let base = media.position_sec.unwrap_or(0) as i64 * 1000;
    let moved = if media.playing { now.saturating_sub(media.position_at) as i64 } else { 0 };
    let position = base + moved + offset;
    let (current, next) = two_lines(&lines, position);
    let next_change_ms = lines.iter().find(|(t, _)| (*t as i64) > position).filter(|_| media.playing).map(|(t, _)| (*t as i64 - position) as u64);
    // The countdown changes once a second, not at every look.
    let first_in_ms = ms_until_first_line(&lines, position).map(|ms| ms.div_ceil(1000) * 1000);
    Some(Lines { prev: previous_line(&lines, position), current, next, first_in_ms, next_change_ms })
}


pub const LABEL: &str = "island";
/// A paused song keeps the bar this long.
const PAUSE_LINGER_MS: u64 = 5_000;
/// The size of the bar, logical pixels wide (`island.css`).
const BAR_WIDTH: f64 = 140.0;
/// The least height of the bar while a note is recorded (`island.css`).
const RECORDING_BAR: u32 = 18;
/// The window starts at this size and then follows the visible panel (`island_rect`) plus its margin, logical pixels.
const WIDTH: f64 = 480.0;
const HEIGHT: f64 = 460.0;
/// The margin around the panel for its soft shadow (matches `IslandApp` padding; compact notch has no top margin).
/// Transparent margin pixels let clicks pass through to the window behind (`cursor_on_panel` uses reported panel rect).
pub const PAD: f64 = 24.0;
/// The free space a bar or a notch that stands at a side keeps to the edge of the screen.
const SIDE_INSET: f64 = 24.0;
/// From the top edge of the main monitor.
const TOP_GAP: f64 = 12.0;
/// The page needs a moment to start listening: the event is repeated for this long after the window appears.
const FRESH: Duration = Duration::from_millis(2_000);

/// The visible panel, in CSS pixels from the top-left corner of the window (IPC `island_rect`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// What the loop shares with the commands and the voice hook.
pub struct Shared {
    rect: Mutex<Option<Rect>>,
    /// The size the window was last given, logical pixels.
    size: Mutex<(f64, f64)>,
    /// The last payload of the voice host for the PC window (`None`: idle).
    voice: Mutex<Option<Value>>,
    /// A guide is running: the window stays up to show its card even when the island itself has nothing to say (T27.5).
    guide: std::sync::atomic::AtomicBool,
    /// T78.11: the page was loaded again after its process died: it is told the state once more.
    reloaded: std::sync::atomic::AtomicBool,
    /// A setting of the song changed: it is looked at again at the next step, not at the next turn (T35.8).
    resample: std::sync::atomic::AtomicBool,
    /// Where the window stands now.
    spot: Mutex<Spot>,
    /// M54: a request that began: the loop looks at once, not at its next step.
    wake: tokio::sync::Notify,
    /// T53.7: the panel by the clock asked for the last answer.
    answer_asked: std::sync::atomic::AtomicBool,
}

/// The places of the window on the screen.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
enum Spot {
    /// The panel of a request: top centre, a little below the edge.
    #[default]
    Panel,
    /// T29.5: the words of a song: the panel touches the top edge.
    Words(Align),
    /// T29.5: the resting bar: a window of exactly the bar at the very top.
    Bar(Align, u32),
    /// T29.4: the orb of a dictation, at this caret.
    Orb((i32, i32)),
}

impl Default for Shared {
    fn default() -> Shared {
        Shared { rect: Mutex::default(), size: Mutex::new((WIDTH, HEIGHT)), voice: Mutex::default(), guide: Default::default(), reloaded: Default::default(), resample: Default::default(), spot: Mutex::default(), wake: Default::default(), answer_asked: Default::default() }
    }
}

/// The window size for a floating panel of this size: the panel plus its shadow margin on every side.
pub fn window_size(panel_width: f64, panel_height: f64) -> (f64, f64) {
    (panel_width + 2.0 * PAD, panel_height + 2.0 * PAD)
}

/// The window size for the current spot (`Spot::Words` notch sits flush at top edge, so no top margin).
fn window_size_for(spot: Spot, panel_width: f64, panel_height: f64) -> (f64, f64) {
    match spot {
        Spot::Words(_) => (panel_width + 2.0 * PAD, panel_height + PAD),
        _ => window_size(panel_width, panel_height),
    }
}

impl Shared {
    pub fn set_rect(&self, rect: Rect) {
        *self.rect.lock().unwrap() = Some(rect);
    }

    pub fn size(&self) -> (f64, f64) {
        *self.size.lock().unwrap()
    }

    pub fn set_size(&self, size: (f64, f64)) {
        *self.size.lock().unwrap() = size;
    }

    pub fn set_guide(&self, on: bool) {
        self.guide.store(on, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn guide_on(&self) -> bool {
        self.guide.load(std::sync::atomic::Ordering::Relaxed)
    }

    fn spot(&self) -> Spot {
        *self.spot.lock().unwrap()
    }

    pub fn open_answer(&self) {
        self.answer_asked.store(true, std::sync::atomic::Ordering::Relaxed);
        self.wake.notify_one();
    }

    pub fn look_again(&self) {
        self.resample.store(true, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn set_voice(&self, payload: Option<Value>) {
        let mut voice = self.voice.lock().unwrap();
        let began = voice.is_none() && payload.is_some();
        *voice = payload;
        drop(voice);
        if began {
            self.wake.notify_one();
        }
    }

}

/// The sections of the agent the lyrics part reads, sampled four times a second.
struct Sample {
    visible: bool,
    mode: aisana_core::lyrics_overlay::PcOverlay,
    fullscreen: bool,
    lyrics: Option<Value>,
    /// A song plays (or did a moment ago) and the island may say so.
    music: bool,
    settings: Settings,
    /// A song is playing (the media section), with or without a lyrics line.
    playing: bool,
    /// The output of the PC is muted (`audio.muted`).
    muted: bool,
    /// The track of the media section, for the lines before the first lyric line.
    track_info: Option<Value>,
    /// When the next line of the song begins.
    next_line: Option<Instant>,
}

impl Default for Sample {
    fn default() -> Sample {
        Sample { visible: false, mode: aisana_core::lyrics_overlay::PcOverlay::Auto, fullscreen: false, lyrics: None, music: false, settings: Settings::default(), playing: false, muted: false, track_info: None, next_line: None }
    }
}

/// The track of the island: its names, its place in time (T35.7; the page counts the running seconds itself, so these
/// change only with what the media section publishes) and, when the player gives one, its cover (a data URL; T35.1b).
fn track_info(m: &MediaInfo, seekable: bool) -> Value {
    let duration = m.duration_sec.filter(|d| *d > 0);
    let mut track = json!({
        "title": m.title,
        "artist": m.artist,
        "durationSec": duration,
        "positionSec": m.position_sec,
        "positionAt": m.position_at,
        "canSeek": seekable && duration.is_some(),
    });
    if let Some(art) = &m.art {
        track["art"] = Value::from(art.as_str());
    }
    track
}

fn sample(agent: &Agent, paused_since: &mut Option<Instant>) -> Sample {
    let mode = agent.lyrics_overlay_mode();
    let store = agent.store();
    let media: Option<MediaInfo> = serde_json::from_value(store.get("media")).ok();
    let lyrics = store.get("lyrics");
    let playing = media.as_ref().is_some_and(|m| m.playing);
    if playing {
        *paused_since = None;
    } else if paused_since.is_none() {
        *paused_since = Some(Instant::now());
    }
    let lines = media.as_ref().and_then(|m| lines_now(m, &lyrics, now_ms()));
    let wanted = mode != aisana_core::lyrics_overlay::PcOverlay::Off && agent.lyrics_enabled() && lines.is_some();
    let paused_ms = paused_since.map_or(0, |t| t.elapsed().as_millis() as u64);
    // T35.8: `off` hides the words, the player stays.
    let music = media.as_ref().is_some_and(|m| !m.title.is_empty() && song_stays(mode, m.playing, paused_ms, PAUSE_LINGER_MS));
    let fullscreen = (wanted || music) && foreground_is_fullscreen();
    let inputs = LyricsInputs {
        mode,
        lyrics_enabled: agent.lyrics_enabled(),
        synced: lines.is_some(),
        playing,
        paused_for_ms: paused_ms,
        fullscreen,
    };
    let shown = wanted && visible(&inputs);
    // A song without lines still reports its lyrics state: three dots while the search runs, then just the track (T26.F.13).
    let status = aisana_core::island::lyrics_status(lines.is_some(), agent.lyrics_enabled() && agent.lyrics_loading());
    let words = lines.as_ref().map(|l| Words { prev: l.prev.clone(), current: l.current.clone(), next: l.next.clone(), first_in_ms: l.first_in_ms });
    let current = (media.is_some() || words.is_some()).then(|| island_lyrics(mode, playing, status, words.as_ref()));
    let muted = store.get("vars").get("audio.muted").and_then(Value::as_bool).unwrap_or(false);
    let song = media.as_ref().filter(|m| !m.title.is_empty()).map(|m| track_info(m, aisana_core::collectors::media::can_seek()));
    let next_line = lines.and_then(|l| l.next_change_ms).map(|ms| Instant::now() + Duration::from_millis(ms));
    Sample { visible: shown, mode, fullscreen, lyrics: current, music, settings: agent.island_settings(), playing, muted, track_info: song, next_line }
}

fn create(app: &AppHandle) -> Option<tauri::WebviewWindow> {
    let mut url = String::from("index.html?island=1");
    // For snapshots only: `AISANA_ISLAND_THEME=light|dark` overrides the colour scheme of the system.
    if let Ok(theme) = std::env::var("AISANA_ISLAND_THEME") {
        if theme == "light" || theme == "dark" {
            url.push_str(&format!("&theme={theme}"));
        }
    }
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App(url.into()))
        .title("Aisana")
        .inner_size(WIDTH, HEIGHT)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .focusable(false)
        .focused(false)
        .visible(false)
        .build()
        .map_err(|e| tracing::error!("cannot create the island: {e}"))
        .ok()?;
    // T29.1: never the active window. Clicks go through until the cursor is on the panel.
    on_hwnd(&window, |hwnd| {
        overlay::guard(hwnd);
        overlay::set_click_through(hwnd, true);
    });
    keep_frameless(&window);
    watch_browser(app, &window);
    Some(window)
}

/// The island and the tray panel never carry the Windows frame (title «Aisana», minimise / maximise / close), whatever
/// was done to the window since it was made: they are built with `decorations(false)`, and each time they are shown a frame
/// that came back is taken off again. 0.90.0 showed one on the tray panel after the acrylic of `set_effects` extended the
/// DWM frame into the window and a later `SWP_FRAMECHANGED` (click-through, placing) let DWM paint its caption.
pub fn keep_frameless(window: &tauri::WebviewWindow) {
    if window.is_decorated().unwrap_or(false) {
        tracing::warn!("{}: the window had a frame, taken off", window.label());
        let _ = window.set_decorations(false);
    }
}

/// T35.S: all windows share one browser process of WebView2. When it dies (an overlay of another program that is injected
/// into it can crash it) every window stays empty for good, so the app starts itself anew. The island is the window that
/// always exists.
fn watch_browser(app: &AppHandle, window: &tauri::WebviewWindow) {
    #[cfg(windows)]
    {
        use webview2_com::Microsoft::Web::WebView2::Win32::{COREWEBVIEW2_PROCESS_FAILED_KIND, COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED};
        use webview2_com::ProcessFailedEventHandler;
        let app = app.clone();
        let done = window.with_webview(move |webview| {
            let handler = ProcessFailedEventHandler::create(Box::new(move |_, args| {
                let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                if let Some(args) = args {
                    // SAFETY: the arguments of the event, read while it is handled.
                    unsafe { args.ProcessFailedKind(&mut kind)? };
                    tracing::warn!("webview process failed: kind={}", kind.0);
                    if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED {
                        crate::tray::recover(&app);
                    }
                }
                Ok(())
            }));
            let mut token = 0;
            // SAFETY: calls on the COM objects of this window, on the thread that owns them.
            let added = unsafe { webview.controller().CoreWebView2().and_then(|core| core.add_ProcessFailed(&handler, &mut token)) };
            if let Err(e) = added {
                tracing::warn!("webview process watch: {e}");
            }
        });
        if let Err(e) = done {
            tracing::warn!("webview: {e}");
        }
    }
    #[cfg(not(windows))]
    let _ = (app, window);
}

/// T29.1: an overlay window is shown, hidden and made click-through by `aisana_core::overlay` on its own thread; the calls of
/// the window library for these (`show`, `set_ignore_cursor_events`) would activate it and take the focus from the user.
pub fn on_hwnd(window: &tauri::WebviewWindow, f: impl FnOnce(isize) + Send + 'static) {
    let target = window.clone();
    let _ = window.run_on_main_thread(move || {
        if let Ok(hwnd) = target.hwnd() {
            f(hwnd.0 as isize);
        }
    });
}

/// T29.P: a hidden overlay gives memory back: its page is not drawn and WebView2 aims at a low working set until the
/// window is used again.
pub fn set_resting(window: &tauri::WebviewWindow, resting: bool) {
    #[cfg(windows)]
    {
        use webview2_com::Microsoft::Web::WebView2::Win32::{ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL};
        use windows_core::Interface;
        let done = window.with_webview(move |webview| {
            // SAFETY: calls on the COM objects of this window, on the thread that owns them.
            unsafe {
                let controller = webview.controller();
                if let Err(e) = controller.SetIsVisible(!resting) {
                    tracing::warn!("webview visibility: {e}");
                }
                // An older WebView2 runtime has no memory level: the window then only stops drawing.
                if let Ok(core) = controller.CoreWebView2().and_then(|c| c.cast::<ICoreWebView2_19>()) {
                    let level = if resting { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL };
                    if let Err(e) = core.SetMemoryUsageTargetLevel(level) {
                        tracing::warn!("webview memory level: {e}");
                    }
                }
            }
        });
        if let Err(e) = done {
            tracing::warn!("webview: {e}");
        }
    }
    #[cfg(not(windows))]
    let _ = (window, resting);
}

/// T29.4: the window of the orb, logical pixels: the orb and room for a bubble to its right. The page pads it by `ORB_PAD`.
const ORB_SIZE: (f64, f64) = (360.0, 48.0);
const ORB_PAD: f64 = 4.0;

/// The left edge of a window of `width` on a screen from `left` that is `screen` wide, all in one unit; `inset`: the free
/// space it keeps to the side.
fn aligned(align: Align, left: f64, screen: f64, width: f64, inset: f64) -> f64 {
    match align {
        Align::Left => left + inset,
        Align::Center => left + (screen - width) / 2.0,
        Align::Right => left + screen - width - inset,
    }
}

/// Puts the window in its place; `size` is the size the page asked for (used by the panel and the words).
fn place(app: &AppHandle, window: &tauri::WebviewWindow, spot: Spot, size: (f64, f64)) {
    let monitor = match spot {
        Spot::Orb(at) => app.monitor_from_point(f64::from(at.0), f64::from(at.1)).ok().flatten(),
        _ => None,
    };
    let Some(m) = monitor.or_else(|| app.primary_monitor().ok().flatten()) else { return };
    let scale = m.scale_factor();
    let (left, top) = (f64::from(m.position().x), f64::from(m.position().y));
    let screen = (f64::from(m.size().width), f64::from(m.size().height));
    let (size, at) = match spot {
        Spot::Panel | Spot::Words(_) => {
            let width = size.0.min(screen.0 / scale);
            let (align, gap, y_pad) = match spot {
                Spot::Words(align) => (align, 0.0, 0.0),
                _ => (Align::Center, TOP_GAP, PAD),
            };
            ((width, size.1), (aligned(align, left, screen.0, width * scale, (SIDE_INSET - PAD) * scale), top + (gap - y_pad) * scale))
        }
        Spot::Bar(align, height) => ((BAR_WIDTH, f64::from(height)), (aligned(align, left, screen.0, BAR_WIDTH * scale, SIDE_INSET * scale), top)),
        Spot::Orb(anchor) => {
            let px = ((ORB_SIZE.0 * scale).round() as i32, (ORB_SIZE.1 * scale).round() as i32);
            let rect = (left as i32, top as i32, (left + screen.0) as i32, (top + screen.1) as i32);
            let (x, y) = orb::origin(anchor, px, ((orb::GAP - ORB_PAD) * scale).round() as i32, rect);
            (ORB_SIZE, (f64::from(x), f64::from(y)))
        }
    };
    let position = PhysicalPosition::new(at.0.round() as i32, at.1.round() as i32);
    // Position, size, position: a move to a monitor with another scale changes the size in logical pixels.
    let _ = window.set_position(position);
    let _ = window.set_size(LogicalSize::new(size.0, size.1));
    let _ = window.set_position(position);
}

/// The page reported a new panel: the window takes its size (T26.F). An empty or unchanged panel changes nothing, and the
/// bar and the orb have sizes of their own.
pub fn fit(app: &AppHandle, rect: Rect) {
    if rect.width < 1.0 || rect.height < 1.0 {
        return;
    }
    let Some(shared) = app.try_state::<Arc<Shared>>() else { return };
    let spot = shared.spot();
    if matches!(spot, Spot::Bar(..) | Spot::Orb(_)) {
        return;
    }
    let size = window_size_for(spot, rect.width.ceil(), rect.height.ceil());
    let old = shared.size();
    if (size.0 - old.0).abs() < 1.0 && (size.1 - old.1).abs() < 1.0 {
        return;
    }
    shared.set_size(size);
    if let Some(window) = app.get_webview_window(LABEL) {
        if window.is_visible().unwrap_or(false) {
            place(app, &window, spot, size);
        }
    }
}

/// Whether the cursor is on the visible panel; `None`: on the whole window.
fn cursor_on_panel(app: &AppHandle, window: &tauri::WebviewWindow, rect: Option<Rect>) -> bool {
    let (Ok(cursor), Ok(origin)) = (app.cursor_position(), window.outer_position()) else { return false };
    let scale = window.scale_factor().unwrap_or(1.0);
    let (left, top, width, height) = match rect {
        Some(r) => (origin.x as f64 + r.x * scale, origin.y as f64 + r.y * scale, r.width * scale, r.height * scale),
        None => {
            let Ok(size) = window.outer_size() else { return false };
            (origin.x as f64, origin.y as f64, f64::from(size.width), f64::from(size.height))
        }
    };
    cursor.x >= left && cursor.x < left + width && cursor.y >= top && cursor.y < top + height
}
/// For measurements of a test copy only (`AISANA_CONFIG_DIR` and `AISANA_FAKE_MUSIC=tab|compact|expanded`): a song that
/// "plays" with a line every three seconds, so that the load of every state of the island can be measured without sound.
struct Fake(Mode);

impl Fake {
    fn from_env() -> Option<Fake> {
        std::env::var_os("AISANA_CONFIG_DIR")?;
        match std::env::var("AISANA_FAKE_MUSIC").ok()?.as_str() {
            "tab" => Some(Fake(Mode::Tab)),
            "compact" => Some(Fake(Mode::Compact)),
            "expanded" => Some(Fake(Mode::Expanded)),
            _ => None,
        }
    }

    fn sample(&self, at: Duration) -> Sample {
        let line = at.as_secs() / 3;
        Sample {
            visible: true,
            playing: true,
            music: true,
            lyrics: Some(json!({ "playing": true, "status": "ready", "prev": format!("Line {line} of the test song"), "current": format!("Line {} of the test song", line + 1), "next": format!("Line {} of the test song", line + 2), "firstLineInMs": Value::Null })),
            // A track of an hour that began with the island, so that the track bar runs too.
            track_info: Some(json!({ "title": "Test song", "artist": "Aisana", "durationSec": 3600, "positionSec": 0, "positionAt": now_ms().saturating_sub(at.as_millis() as u64) / 1000 * 1000, "canSeek": true })),
            next_line: Some(Instant::now() + Duration::from_millis(3000 - (at.as_millis() % 3000) as u64)),
            ..Sample::default()
        }
    }

    /// A level that moves like music.
    fn level(at: Duration) -> f32 {
        let t = at.as_secs_f32();
        (0.45 + 0.35 * (t * 7.3).sin() * (t * 1.7).cos() + 0.15 * (t * 17.0).sin()).clamp(0.0, 1.0)
    }
}

/// A step of the loop: the levels go out at every step (20 times a second), the state at every second one (T32.F).
const LEVEL_MS: u64 = 50;
/// T34.4: the bar shows its level every second step only (10 times a second), because each change draws the whole window;
/// the compact island takes it every fourth step, as often as its orb is drawn (5 times a second).
fn level_due(mode: Mode, tick: u64) -> bool {
    match mode {
        Mode::Tab => tick.is_multiple_of(2),
        Mode::Compact => tick.is_multiple_of(4),
        _ => true,
    }
}
/// The song is looked at this often (in steps), and at once when its next line begins.
const SAMPLE_EVERY: u64 = 10;
/// M54: how often (in steps) the loop looks whether a window should be made ahead.
const AHEAD_EVERY: u64 = 40;

/// A level in steps, so that an unchanged picture sends nothing: tenths for the thin meter of the bar.
fn stepped(level: f64, mode: Mode) -> f64 {
    let steps = if mode == Mode::Tab { 10.0 } else { 20.0 };
    (level.clamp(0.0, 1.0) * steps).round() / steps
}

/// The loop of the island. Called once the page of the island exists (T26.R).
#[allow(dead_code)]
pub fn setup(app: &AppHandle, agent: &Agent) -> Arc<Shared> {
    let shared = Arc::new(Shared::default());
    app.manage(shared.clone());
    agent.set_island_present();
    let (app, agent, loop_shared) = (app.clone(), agent.clone(), shared.clone());
    tauri::async_runtime::spawn(async move {
        let mut machine = Machine::default();
        let mut reopen = Reopen::default();
        let mut keep = Keep::default();
        let mut timers = TimerWatch::default();
        // T73.25: conversations ended by the user so far.
        let mut dismissals = 0;
        let meter = aisana_core::audio::PeakMeter::start();
        let (mut shown, mut ignoring, mut paused_since) = (false, true, None);
        let (mut last_event, mut fresh_until): (Option<Value>, Option<Instant>) = (None, None);
        let (mut tick, mut sampled) = (0u64, Sample::default());
        // Where the window was put last.
        let mut placed: Option<Spot> = None;
        let started = Instant::now();
        let fake = Fake::from_env();
        // T32.F: what the levels go to now (the mode of the last look, and whether the music is read), and what was sent.
        let (mut live_mode, mut live_music, mut sent_levels) = (Mode::Hidden, false, None::<(f64, f64)>);
        // A window that could not be made is tried again later, not at every step.
        let mut create_after = Instant::now();
        // The page was told to draw nothing; the window is hidden a step later, so that it does not keep the old answer.
        let mut blanked = false;
        // M54: the window made ahead rests once its page has loaded.
        let mut rest_at: Option<Instant> = None;
        loop {
            let woken = tokio::select! {
                () = tokio::time::sleep(Duration::from_millis(LEVEL_MS)) => false,
                () = loop_shared.wake.notified() => true,
            };
            tick += 1;
            if loop_shared.resample.swap(false, std::sync::atomic::Ordering::Relaxed) || tick % SAMPLE_EVERY == 1 || sampled.next_line.is_some_and(|t| Instant::now() >= t) {
                sampled = match &fake {
                    Some(f) => f.sample(started.elapsed()),
                    None => sample(&agent, &mut paused_since),
                };
            }
            if matches!(fake, Some(Fake(Mode::Expanded))) {
                let level = Fake::level(started.elapsed());
                loop_shared.set_voice(Some(json!({ "state": "listening", "level": (level * 100.0).round() / 100.0, "id": "test", "source": "pc" })));
            }
            if shown && level_due(live_mode, tick) {
                if let Some(window) = app.get_webview_window(LABEL) {
                    let music = match (&fake, live_music) {
                        (_, false) => 0.0,
                        (Some(_), true) => f64::from(Fake::level(started.elapsed())),
                        (None, true) => f64::from(aisana_core::audio::music_level(meter.level())),
                    };
                    let voice = loop_shared.voice.lock().unwrap().as_ref().and_then(|p| p.get("level").and_then(Value::as_f64)).unwrap_or(0.0);
                    let now = (stepped(music, live_mode), stepped(voice, Mode::Compact));
                    if sent_levels != Some(now) {
                        let _ = window.emit("island_level", json!({ "music": now.0, "voice": now.1 }));
                        sent_levels = Some(now);
                    }
                }
            }
            // The orb of a dictation follows the caret at every step; everything else ten times a second.
            if !woken && tick % 2 != 0 && live_mode != Mode::Orb {
                continue;
            }
            let rect = *loop_shared.rect.lock().unwrap();
            let window = app.get_webview_window(LABEL);
            // The bar is the whole of its window; everything else is the panel the page reported.
            let on_panel = match (&window, loop_shared.spot(), rect) {
                (Some(w), Spot::Bar(..), _) if shown => cursor_on_panel(&app, w, None),
                (Some(w), _, Some(r)) if shown => cursor_on_panel(&app, w, Some(r)),
                _ => false,
            };

            let host = app.try_state::<Host>();
            let slow = host.as_ref().and_then(|h| h.slow_progress());
            // T29.4: a dictation is the orb at the caret, not the panel.
            let orb = host.as_ref().and_then(|h| h.orb());
            let level = loop_shared.voice.lock().unwrap().as_ref().and_then(|p| p.get("level").and_then(Value::as_f64)).unwrap_or(0.0);
            // T80.9: a question of a smart task is shown by the panel of questions, unless a request is being said.
            let mut smart = host.as_ref().and_then(|h| h.smart_card());
            let (voice, mut voice_json, request) = {
                let mut payload = loop_shared.voice.lock().unwrap().clone().filter(|_| orb.is_none());
                let busy = payload.as_ref().and_then(|p| p.get("state").and_then(Value::as_str)).is_some_and(|s| matches!(s, "listening" | "loading" | "recognizing" | "thinking" | "confirm"));
                if let Some(question) = smart.as_ref().filter(|_| orb.is_none() && !busy).and_then(question_payload) {
                    payload = Some(question);
                }
                let chips = host.as_ref().map(|h| h.context_chips()).unwrap_or_default();
                let request = payload.as_ref().and_then(|p| p.get("id").and_then(Value::as_str)).map(str::to_string);
                let (voice, json) = voice_view(payload.as_ref(), slow, host.as_ref().and_then(|h| h.download_progress()), host.as_ref().and_then(|h| h.loading_eta_sec()), &chips);
                (voice, json, request)
            };
            // T73.25: asked after the payload, so that an end of the conversation is seen no later than its idle.
            let ended = host.as_ref().map_or(0, |h| h.dismissals());
            if std::mem::replace(&mut dismissals, ended) != ended {
                keep.forget();
                // Esc, "cancel" and "thanks" close the line of a task that is over too.
                if let Some((host, card)) = host.as_ref().zip(smart.as_ref()).filter(|(_, c)| matches!(c.state, "done" | "failed")) {
                    host.smart_done(&card.id);
                    smart = None;
                }
            }
            // T73.17: a task on pause and an answer under the pointer stay on show after the host has taken them away.
            let (voice, kept_json) = keep.step(voice, voice_json, request.as_deref(), on_panel, live_mode == Mode::Expanded && !timers.open(), |card| host.as_ref().is_some_and(|h| h.card_waits(card)));
            // T53.7: the answer opened from the panel by the clock is shown whole, also while it is read aloud.
            let asked = loop_shared.answer_asked.swap(false, std::sync::atomic::Ordering::Relaxed);
            let (voice, shown_voice, opened) = reopen.step(voice, kept_json, asked);
            voice_json = shown_voice;
            let speaking = aisana_core::voice::speak::is_speaking();
            // It is held from the click, and from the end of the reading.
            if asked || (opened && speaking) {
                machine.restart_answer();
            }
            if speaking {
                if !opened {
                    add_speaking_part(voice_json.as_mut(), aisana_core::voice::caption::current());
                }
                add_stop_hint(voice_json.as_mut(), host.as_ref().is_some_and(|h| h.wake().hears_stop()));
            }
            // T30.2: the list of "what uses the memory" holds the panel like an answer with buttons.
            let memory = host.as_ref().and_then(|h| h.memory_shown()).filter(|_| orb.is_none());
            let voice = if memory.is_some() && voice != VoiceInput::Active { VoiceInput::Answer { actions: true } } else { voice };
            // T30.1: a meeting note is always shown.
            let note = agent.notes().status();
            let island = machine.step(&Inputs {
                hold: agent.lyrics_hold(),
                recording: note.active,
                now_ms: started.elapsed().as_millis() as u64,
                voice,
                // The pointer on the panel of a timer holds that panel, not an answer or the words of a song.
                hovered: on_panel && !timers.open(),
                lyrics_visible: sampled.visible,
                lyrics_mode: sampled.mode,
                music: sampled.music,
                rest: sampled.settings.resting_mode,
                fullscreen: sampled.fullscreen,
            });
            if island != Mode::Expanded {
                reopen.close();
            }
            // T80.5, T79.3: the card of a smart task and the "Text" window keep the island open; while words are being
            // said, or a question waits, the island shows those instead.
            let quiet = orb.is_none() && voice != VoiceInput::Active;
            // The answer of a smart task that is over is said by the page and shown by the line, not by a panel of its own.
            let over = smart.as_ref().filter(|c| matches!(c.state, "done" | "failed"));
            let smart_said = over.is_some_and(|c| request.as_deref() == Some(c.id.as_str()));
            let line_of_over = over.is_some();
            let smart_card = smart.take().filter(|c| quiet && c.state != "confirm");
            let text_tool = quiet && host.as_ref().is_some_and(|h| h.text_tool_shown());
            let panel = smart_card.is_some() || text_tool;
            let island = if panel { Mode::Expanded } else { island };
            // T78.6a: a timer opens the island only while nothing else has it: a request, a dictation or the card of a guide.
            let timer = host.as_ref().and_then(|h| {
                let busy = island == Mode::Expanded || orb.is_some() || loop_shared.guide_on();
                timers.step(&h.timers(), now_ms(), started.elapsed().as_millis() as u64, busy, on_panel && timers.open())
            });
            let island = if timer.is_some() { Mode::Expanded } else { island };
            // T43.4: voice is told whether the words are on screen; the end of a song ends what voice did to them.
            if voice == VoiceInput::Idle {
                agent.set_lyrics_open(machine.words_open());
            }
            if machine.take_song_ended() {
                agent.set_lyrics_hold(Default::default());
            }
            let anchor = orb.as_ref().and_then(|o| o.anchor);
            let mode = match &orb {
                // Until the caret is found nothing is shown.
                Some(_) if anchor.is_none() => Mode::Hidden,
                Some(_) => Mode::Orb,
                None => fake.as_ref().map_or(island, |f| f.0),
            };
            // The orb and the bar never take a click: they only look.
            let clickable = !matches!(mode, Mode::Orb | Mode::Tab);
            let on_panel = on_panel && clickable;

            if mode == Mode::Hidden && !loop_shared.guide_on() {
                // M54: with voice on the window exists before the first request.
                if window.is_none() && tick % AHEAD_EVERY == 0 && Instant::now() >= create_after && host.as_ref().is_some_and(|h| h.island_ahead()) {
                    match create(&app) {
                        Some(_) => rest_at = Some(Instant::now() + FRESH),
                        None => create_after = Instant::now() + Duration::from_secs(5),
                    }
                }
                if let Some(w) = window.as_ref().filter(|_| !shown && rest_at.is_some_and(|t| Instant::now() >= t)) {
                    set_resting(w, true);
                    rest_at = None;
                }
                // T27.F.2: a hidden island reads no WASAPI peak (the meter used to stay on after compact -> hidden).
                meter.set_active(false);
                (live_mode, live_music, sent_levels) = (mode, false, None);
                if shown {
                    // M54: a window that is shown again first puts up the picture it was hidden with.
                    if let Some(w) = window.as_ref().filter(|_| !blanked) {
                        let _ = w.emit("island_state", json!({ "mode": Mode::Hidden }));
                        blanked = true;
                        continue;
                    }
                    if let Some(w) = &window {
                        on_hwnd(w, overlay::hide);
                        set_resting(w, true);
                    }
                    shown = false;
                    last_event = None;
                }
                continue;
            }
            let window = match window {
                Some(w) => w,
                None if Instant::now() < create_after => continue,
                None => match create(&app) {
                    Some(w) => w,
                    None => {
                        create_after = Instant::now() + Duration::from_secs(5);
                        continue;
                    }
                },
            };
            if std::mem::take(&mut blanked) {
                last_event = None;
            }
            if loop_shared.reloaded.swap(false, std::sync::atomic::Ordering::Relaxed) {
                *loop_shared.rect.lock().unwrap() = None;
                (last_event, sent_levels, fresh_until) = (None, None, Some(Instant::now() + FRESH));
            }
            let spot = match mode {
                Mode::Orb => Spot::Orb(anchor.unwrap_or_default()),
                // The red dot and the timer need a taller bar.
                Mode::Tab => Spot::Bar(sampled.settings.bar_position, if note.active { sampled.settings.bar_height.max(RECORDING_BAR) } else { sampled.settings.bar_height }),
                Mode::Compact => Spot::Words(sampled.settings.bar_position),
                Mode::Expanded | Mode::Hidden => Spot::Panel,
            };
            if placed != Some(spot) || !shown {
                *loop_shared.spot.lock().unwrap() = spot;
                // The panel reported last belongs to the old place.
                if placed.as_ref().map(std::mem::discriminant) != Some(std::mem::discriminant(&spot)) {
                    *loop_shared.rect.lock().unwrap() = None;
                }
                place(&app, &window, spot, loop_shared.size());
                placed = Some(spot);
            }
            if !shown {
                keep_frameless(&window);
                set_resting(&window, false);
                on_hwnd(&window, |hwnd| {
                    overlay::set_click_through(hwnd, true);
                    overlay::show(hwnd);
                });
                shown = true;
                ignoring = true;
                sent_levels = None;
                fresh_until = Some(Instant::now() + FRESH);
            }
            // Clicks reach the panel only while the cursor is on it.
            if ignoring == on_panel {
                ignoring = !on_panel;
                let through = ignoring;
                on_hwnd(&window, move |hwnd| overlay::set_click_through(hwnd, through));
            }
            // The level of the music is read only while a song plays and something shows it (T26.F.10, T29.5).
            let music = sampled.playing && matches!(mode, Mode::Tab | Mode::Compact | Mode::Expanded);
            meter.set_active(music);
            (live_mode, live_music) = (mode, music);
            // The level of the microphone travels with the levels: with it the whole state would be new 20 times a second.
            let voice_json = voice_json.map(|mut v| {
                if let Some(o) = v.as_object_mut() {
                    o.remove("level");
                }
                v
            });
            let mut event = json!({
                "mode": mode,
                "lyrics": if voice == VoiceInput::Idle || sampled.visible { sampled.lyrics.clone() } else { None },
                "voice": voice_json.filter(|_| timer.is_none() && (!panel || line_of_over)),
                "playing": sampled.playing,
                "lyricsMode": sampled.mode.as_str(),
                "muted": sampled.muted,
                "track": sampled.track_info,
                "recording": note.active.then(|| json!({ "active": true, "elapsedSec": note.elapsed_sec })),
                "memory": memory,
                "barHeight": sampled.settings.bar_height,
                "barPosition": sampled.settings.bar_position,
                "orb": orb.as_ref().map(|o| json!({ "phase": o.phase.name(), "level": level, "text": o.bubble.as_ref().map(|b| &b.text), "key": o.bubble.as_ref().and_then(|b| b.key), "label": o.label })),
            });
            if let Some(timer) = timer {
                event["timer"] = json!(timer);
            }
            if let Some(host) = &host {
                host.smart_under_pointer(on_panel && line_of_over && smart_card.is_some());
            }
            if let Some(card) = smart_card {
                event["smartTask"] = json!(card);
                // Where the window lets clicks through the page hears nothing of the mouse: this says where it is.
                event["pointer"] = json!(on_panel);
            }
            if smart_said {
                event["smartSaid"] = json!(true);
            }
            if text_tool {
                event["textTool"] = json!(true);
            }
            // A new page may not listen yet: the state is repeated for a while.
            let repeat = fresh_until.is_some_and(|t| Instant::now() < t) && tick % 5 == 0;
            if repeat {
                // The new page may have missed the first levels too.
                sent_levels = None;
            }
            if last_event.as_ref() != Some(&event) || repeat {
                let _ = window.emit("island_state", event.clone());
                last_event = Some(event);
            }
        }
    });
    shared
}

/// T78.11: the page of the island was loaded again.
pub fn page_reloaded(app: &AppHandle) {
    if let Some(shared) = app.try_state::<Arc<Shared>>() {
        shared.reloaded.store(true, std::sync::atomic::Ordering::Relaxed);
        shared.wake.notify_one();
    }
}

/// T79.3: the island takes the keyboard while a person types into it, or gives it back to the window that had it.
pub fn keyboard(app: &AppHandle, on: bool) {
    let Some(window) = app.get_webview_window(LABEL) else { return };
    on_hwnd(&window, move |hwnd| overlay::set_keyboard(hwnd, on));
    if on {
        // The page itself gets the keys; the window is already the active one.
        let _ = window.set_focus();
    }
}

/// The voice host shows a request on the PC window: the island takes it in place of the pill. `None`: the request is over.
#[allow(dead_code)]
pub fn on_voice(app: &AppHandle, payload: Option<Value>) {
    if let Some(shared) = app.try_state::<Arc<Shared>>() {
        shared.set_voice(payload);
    }
}

/// T63.1: says `payload` on the island for a few seconds, unless a request of voice took the place meanwhile.
pub fn on_notice(app: &AppHandle, payload: Value) {
    let Some(shared) = app.try_state::<Arc<Shared>>() else { return };
    // A request that is on the island now is not pushed away.
    if shared.voice.lock().unwrap().is_some() {
        return;
    }
    shared.set_voice(Some(payload.clone()));
    let shared = shared.inner().clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(4000));
        let mut voice = shared.voice.lock().unwrap();
        if voice.as_ref() == Some(&payload) {
            *voice = None;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn island_and_tray_windows_are_built_frameless_and_get_no_system_backdrop() {
        for (name, src) in [("island.rs", include_str!("island.rs")), ("mini.rs", include_str!("mini.rs"))] {
            let src = src.split("#[cfg(test)]").next().unwrap_or_default();
            assert!(src.contains(".decorations(false)"), "{name}: built without decorations");
            assert!(src.contains(".focusable(false)") || name != "island.rs", "{name}: opening it (for a timer too) never takes the focus");
            assert!(src.contains(".shadow(false)"), "{name}: no frame shadow");
            assert!(src.contains("keep_frameless(&window)"), "{name}: the frame is checked when shown");
            for banned in [concat!("set_", "effects("), concat!(".effects", "("), concat!("set_decorations(", "true"), concat!("DwmExtendFrame", "IntoClientArea"), concat!("set_", "shadow(true")] {
                assert!(!src.contains(banned), "{name}: {banned}");
            }
        }
    }

    #[test]
    fn window_is_the_panel_plus_its_margin() {
        assert_eq!(window_size(520.0, 230.0), (568.0, 278.0), "24 px shadow margin on all 4 sides");
        assert_eq!(window_size_for(Spot::Words(Align::Center), 440.0, 116.0), (488.0, 140.0), "notch flush at top, 24 px side/bottom margin");
        assert_eq!(window_size_for(Spot::Panel, 520.0, 230.0), (568.0, 278.0));
    }

    /// T35.1b: the cover of the track reaches the page; a player without one sends no field.
    #[test]
    fn the_track_carries_its_cover_when_there_is_one() {
        let media = |art: Option<&str>| -> MediaInfo { serde_json::from_value(json!({ "title": "Song", "artist": "Band", "playing": true, "source": "test", "positionAt": 0, "art": art })).expect("media") };
        assert_eq!(track_info(&media(Some("data:image/png;base64,AAAA")), false)["art"], "data:image/png;base64,AAAA");
        assert!(track_info(&media(None), false).get("art").is_none());
    }

    /// T35.7: the track bar gets the length, the position and whether it may be moved.
    #[test]
    fn the_track_says_its_time_and_whether_it_can_be_moved() {
        let media = |duration: Option<u64>| -> MediaInfo { serde_json::from_value(json!({ "source": "test", "title": "Song", "playing": true, "positionSec": 12, "durationSec": duration, "positionAt": 1000 })).expect("media") };
        let known = track_info(&media(Some(200)), true);
        assert_eq!((&known["durationSec"], &known["positionSec"], &known["positionAt"], &known["canSeek"]), (&json!(200), &json!(12), &json!(1000), &json!(true)));
        assert_eq!(track_info(&media(Some(200)), false)["canSeek"], false, "the session takes no position commands");
        for unknown in [None, Some(0)] {
            let track = track_info(&media(unknown), true);
            assert_eq!((&track["durationSec"], &track["canSeek"]), (&Value::Null, &json!(false)), "{unknown:?}");
        }
    }

    /// T34.4: in a second (20 steps) ten levels go to the bar, five to the compact island, twenty to the open one.
    #[test]
    fn the_small_states_get_fewer_levels() {
        let sent = |mode| (1..=20u64).filter(|t| level_due(mode, *t)).count();
        assert_eq!((sent(Mode::Tab), sent(Mode::Compact), sent(Mode::Expanded), sent(Mode::Orb)), (10, 5, 20, 20));
    }
}
