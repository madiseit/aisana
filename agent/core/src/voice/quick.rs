//! M50 (DATA_MODEL.md 12.5a): the frequent commands of a PC that work without the model in every language. Every
//! argument is a value of a fixed list; which keys are pressed and what is opened is decided by the tables of this file,
//! never by the speaker or the model. The decisions are pure functions with tests; `win` is the thin layer over Win32.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

/// An enum whose values are named in the phrase tables and the schema of the model.
macro_rules! named {
    ($(#[$m:meta])* $name:ident { $($v:ident = $s:literal),* $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name { $($v),* }
        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$v),*];
            pub const NAMES: &'static [&'static str] = &[$($s),*];
            pub fn name(self) -> &'static str { match self { $($name::$v => $s),* } }
            pub fn parse(s: &str) -> Option<Self> { match s { $($s => Some($name::$v),)* _ => None } }
        }
    };
}

named!(
    /// `edit_keys`: fixed shortcuts sent to the window in focus.
    EditKey {
        Copy = "copy", Paste = "paste", Cut = "cut", SelectAll = "select_all", Undo = "undo", Redo = "redo", Save = "save",
        SaveAs = "save_as", Find = "find", Print = "print", New = "new", Enter = "enter", Escape = "escape",
        DeleteWord = "delete_word", SwitchInputLang = "switch_input_lang",
        // M52 (12.5b).
        Bold = "bold", Italic = "italic", Underline = "underline", Home = "home", End = "end", DocStart = "doc_start",
        DocEnd = "doc_end", SelectWordLeft = "select_word_left", SelectLine = "select_line", Tab = "tab",
        ShiftTab = "shift_tab", CloseWindowTab = "close_window_tab", ZoomIn = "zoom_in", ZoomOut = "zoom_out",
        ZoomReset = "zoom_reset", NewFolder = "new_folder",
    }
);

named!(
    /// `browser`: shortcuts of a browser, only when one is in focus.
    BrowserOp {
        NewTab = "new_tab", CloseTab = "close_tab", ReopenTab = "reopen_tab", NextTab = "next_tab", PrevTab = "prev_tab",
        Refresh = "refresh", Back = "back", Forward = "forward", NewWindow = "new_window", PrivateWindow = "private_window",
        History = "history", Downloads = "downloads", Bookmark = "bookmark", AddressBar = "address_bar", ZoomIn = "zoom_in",
        ZoomOut = "zoom_out", ZoomReset = "zoom_reset",
    }
);

named!(
    /// The `ui_act` actions that are keys of the window in focus, not a press on an element.
    PageKey { PageUp = "page_up", PageDown = "page_down", ScrollTop = "scroll_top", ScrollBottom = "scroll_bottom" }
);

named!(
    /// `discord` (D-54): the two shortcuts the user assigns once in Discord. Both are toggles, the state is not known.
    DiscordKey { Mute = "mute", Deafen = "deafen" }
);

named!(
    /// `smalltalk`: ready answers; `what_can_you_do` is `help` and is not here.
    Talk { Hello = "hello", HowAreYou = "how_are_you", Thanks = "thanks", WhoAreYou = "who_are_you" }
);

named!(
    /// `open_system`: settings pages, programs of Windows and known folders.
    SysTarget {
        Settings = "settings", Sound = "sound", Display = "display", NightLight = "night_light", Focus = "focus",
        Bluetooth = "bluetooth", Wifi = "wifi", Apps = "apps", StartupApps = "startup_apps", Storage = "storage",
        WindowsUpdate = "windows_update", About = "about",
        Explorer = "explorer", Calculator = "calculator", TaskManager = "task_manager", Notepad = "notepad", Paint = "paint",
        Terminal = "terminal", Snipping = "snipping", Magnifier = "magnifier", Clock = "clock", Calendar = "calendar",
        Photos = "photos", Camera = "camera", RunDialog = "run_dialog", EmojiPanel = "emoji_panel",
        ClipboardHistory = "clipboard_history", Browser = "browser",
        Downloads = "downloads", Documents = "documents", Desktop = "desktop", Pictures = "pictures",
        Screenshots = "screenshots", RecycleBin = "recycle_bin",
        // M52 (12.5b).
        ControlPanel = "control_panel", DeviceManager = "device_manager", Printers = "printers", Network = "network",
        Power = "power", Mouse = "mouse", Keyboard = "keyboard", Language = "language", DateTime = "date_time",
        Accounts = "accounts", Privacy = "privacy",
    }
);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Brightness {
    Up,
    Down,
    Set(u8),
}

/// The step of "brighter" / "dimmer", percent.
pub const BRIGHTNESS_STEP: u8 = 10;
/// `shutdown_in`, minutes.
pub const MAX_SHUTDOWN_MINUTES: u32 = 240;

/// One M50 command after its checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quick {
    Edit(EditKey),
    Browser(BrowserOp),
    Page(PageKey),
    /// `window {op: "switch"}`: Alt+Tab.
    WindowSwitch,
    /// M52: `window` `snap_left` / `snap_right`.
    Snap { left: bool },
    MediaStop,
    Brightness(Brightness),
    ScreenRecord { start: bool },
    Discord(DiscordKey),
    OpenSystem(SysTarget),
    TimerList,
    TimerCancel,
    ShutdownIn(u32),
    CancelShutdown,
    Talk(Talk),
}

impl Quick {
    /// The tool and the arguments a set of phrases names it with.
    pub fn raw(&self) -> (&'static str, Value) {
        match self {
            Quick::Edit(k) => ("edit_keys", json!({ "op": k.name() })),
            Quick::Browser(op) => ("browser", json!({ "op": op.name() })),
            Quick::Page(k) => ("ui_act", json!({ "action": k.name() })),
            Quick::WindowSwitch => ("window", json!({ "op": "switch" })),
            Quick::Snap { left } => ("window", json!({ "op": if *left { "snap_left" } else { "snap_right" } })),
            Quick::MediaStop => ("media", json!({ "op": "stop" })),
            Quick::Brightness(Brightness::Up) => ("brightness", json!({ "op": "up" })),
            Quick::Brightness(Brightness::Down) => ("brightness", json!({ "op": "down" })),
            Quick::Brightness(Brightness::Set(v)) => ("brightness", json!({ "op": "set", "value": v })),
            Quick::ScreenRecord { start } => ("screen_record", json!({ "op": if *start { "start" } else { "stop" } })),
            Quick::Discord(k) => ("discord", json!({ "op": k.name() })),
            Quick::OpenSystem(t) => ("open_system", json!({ "target": t.name() })),
            Quick::TimerList => ("timer", json!({ "op": "list" })),
            Quick::TimerCancel => ("timer", json!({ "op": "cancel" })),
            Quick::ShutdownIn(m) => ("system", json!({ "op": "shutdown_in", "minutes": m })),
            Quick::CancelShutdown => ("system", json!({ "op": "cancel_shutdown" })),
            Quick::Talk(t) => ("smalltalk", json!({ "op": t.name() })),
        }
    }

    /// The name of the command in the phrase sets: the tool and its value.
    pub fn label(&self) -> String {
        let (tool, args) = self.raw();
        let value = args.get("op").or_else(|| args.get("action")).or_else(|| args.get("target")).and_then(Value::as_str).unwrap_or_default();
        match self {
            Quick::Brightness(Brightness::Set(v)) => format!("brightness:set:{v}"),
            Quick::ShutdownIn(m) => format!("system:shutdown_in:{m}"),
            _ => format!("{tool}:{value}"),
        }
    }

    /// Switches the PC off: never on a guess.
    pub fn is_power(&self) -> bool {
        matches!(self, Quick::ShutdownIn(_))
    }

    /// Plain keys for the window in focus, where the command is only that.
    pub fn keys(&self) -> Option<&'static [&'static str]> {
        Some(match self {
            Quick::Edit(k) => edit_keys(*k),
            Quick::Page(k) => page_keys(*k),
            Quick::WindowSwitch => &["alt", "tab"],
            Quick::Snap { left: true } => &["win", "left"],
            Quick::Snap { left: false } => &["win", "right"],
            Quick::ScreenRecord { .. } => &["win", "alt", "r"],
            Quick::Discord(k) => discord_keys(*k),
            _ => return None,
        })
    }
}

pub fn edit_keys(k: EditKey) -> &'static [&'static str] {
    match k {
        EditKey::Copy => &["ctrl", "c"],
        EditKey::Paste => &["ctrl", "v"],
        EditKey::Cut => &["ctrl", "x"],
        EditKey::SelectAll => &["ctrl", "a"],
        EditKey::Undo => &["ctrl", "z"],
        EditKey::Redo => &["ctrl", "y"],
        EditKey::Save => &["ctrl", "s"],
        EditKey::SaveAs => &["ctrl", "shift", "s"],
        EditKey::Find => &["ctrl", "f"],
        EditKey::Print => &["ctrl", "p"],
        EditKey::New => &["ctrl", "n"],
        EditKey::Enter => &["enter"],
        EditKey::Escape => &["esc"],
        EditKey::DeleteWord => &["ctrl", "backspace"],
        EditKey::SwitchInputLang => &["win", "space"],
        EditKey::Bold => &["ctrl", "b"],
        EditKey::Italic => &["ctrl", "i"],
        EditKey::Underline => &["ctrl", "u"],
        EditKey::Home => &["home"],
        EditKey::End => &["end"],
        EditKey::DocStart => &["ctrl", "home"],
        EditKey::DocEnd => &["ctrl", "end"],
        EditKey::SelectWordLeft => &["ctrl", "shift", "left"],
        // Two presses: the start of the line, then a selection to its end (`run_quick`).
        EditKey::SelectLine => &["shift", "end"],
        EditKey::Tab => &["tab"],
        EditKey::ShiftTab => &["shift", "tab"],
        EditKey::CloseWindowTab => &["ctrl", "w"],
        EditKey::ZoomIn => &["ctrl", "equal"],
        EditKey::ZoomOut => &["ctrl", "minus"],
        EditKey::ZoomReset => &["ctrl", "0"],
        // Only in Explorer (`run_quick`).
        EditKey::NewFolder => &["ctrl", "shift", "n"],
    }
}

/// The same as the catalog keys `discord.mute` and `discord.deafen` (a test compares them).
pub fn discord_keys(k: DiscordKey) -> &'static [&'static str] {
    match k {
        DiscordKey::Mute => &["ctrl", "shift", "alt", "f9"],
        DiscordKey::Deafen => &["ctrl", "shift", "alt", "f10"],
    }
}

pub fn page_keys(k: PageKey) -> &'static [&'static str] {
    match k {
        PageKey::PageUp => &["pageup"],
        PageKey::PageDown => &["pagedown"],
        PageKey::ScrollTop => &["ctrl", "home"],
        PageKey::ScrollBottom => &["ctrl", "end"],
    }
}

/// The browsers a `browser` command works in, by the file of their program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Browser {
    Chromium,
    Firefox,
}

/// Chrome, Edge, Firefox, Opera, Brave, Yandex (its file is `browser.exe`).
pub fn browser_of(exe: &str) -> Option<Browser> {
    match exe.to_ascii_lowercase().rsplit(['\\', '/']).next().unwrap_or_default() {
        "firefox.exe" => Some(Browser::Firefox),
        "chrome.exe" | "msedge.exe" | "opera.exe" | "brave.exe" | "browser.exe" => Some(Browser::Chromium),
        _ => None,
    }
}

pub fn browser_keys(op: BrowserOp, b: Browser) -> &'static [&'static str] {
    match op {
        BrowserOp::NewTab => &["ctrl", "t"],
        BrowserOp::CloseTab => &["ctrl", "w"],
        BrowserOp::ReopenTab => &["ctrl", "shift", "t"],
        BrowserOp::NextTab => &["ctrl", "tab"],
        BrowserOp::PrevTab => &["ctrl", "shift", "tab"],
        BrowserOp::Refresh => &["f5"],
        BrowserOp::Back => &["alt", "left"],
        BrowserOp::Forward => &["alt", "right"],
        BrowserOp::NewWindow => &["ctrl", "n"],
        BrowserOp::PrivateWindow if b == Browser::Firefox => &["ctrl", "shift", "p"],
        BrowserOp::PrivateWindow => &["ctrl", "shift", "n"],
        BrowserOp::History => &["ctrl", "h"],
        BrowserOp::Downloads if b == Browser::Firefox => &["ctrl", "shift", "y"],
        BrowserOp::Downloads => &["ctrl", "j"],
        BrowserOp::Bookmark => &["ctrl", "d"],
        BrowserOp::AddressBar => &["ctrl", "l"],
        BrowserOp::ZoomIn => &["ctrl", "equal"],
        BrowserOp::ZoomOut => &["ctrl", "minus"],
        BrowserOp::ZoomReset => &["ctrl", "0"],
    }
}

/// A known folder of the user (`SHGetKnownFolderPath`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Folder {
    Downloads,
    Documents,
    Desktop,
    Pictures,
    Screenshots,
}

/// What `open_system` opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Open {
    /// A URI given to Explorer (`ms-settings:`, an app protocol, a shell folder).
    Uri(&'static str),
    /// A program of `System32`, by its file.
    System32(&'static str),
    Folder(Folder),
    Keys(&'static [&'static str]),
    /// Windows Terminal when it is there, else PowerShell of `System32`.
    Terminal,
    /// The program of the web association, started without an address.
    DefaultBrowser,
}

pub fn open_of(t: SysTarget) -> Open {
    use SysTarget as T;
    match t {
        T::Settings => Open::Uri("ms-settings:"),
        T::Sound => Open::Uri("ms-settings:sound"),
        T::Display => Open::Uri("ms-settings:display"),
        T::NightLight => Open::Uri("ms-settings:nightlight"),
        T::Focus => Open::Uri("ms-settings:quiethours"),
        T::Bluetooth => Open::Uri("ms-settings:bluetooth"),
        T::Wifi => Open::Uri("ms-settings:network-wifi"),
        T::Apps => Open::Uri("ms-settings:appsfeatures"),
        T::StartupApps => Open::Uri("ms-settings:startupapps"),
        T::Storage => Open::Uri("ms-settings:storagesense"),
        T::WindowsUpdate => Open::Uri("ms-settings:windowsupdate"),
        T::About => Open::Uri("ms-settings:about"),
        T::Explorer => Open::Keys(&["win", "e"]),
        T::Calculator => Open::System32("calc.exe"),
        T::TaskManager => Open::System32("taskmgr.exe"),
        T::Notepad => Open::System32("notepad.exe"),
        T::Paint => Open::System32("mspaint.exe"),
        T::Terminal => Open::Terminal,
        T::Snipping => Open::Keys(&["win", "shift", "s"]),
        T::Magnifier => Open::System32("magnify.exe"),
        T::Clock => Open::Uri("ms-clock:"),
        T::Calendar => Open::Uri("outlookcal:"),
        T::Photos => Open::Uri("ms-photos:"),
        T::Camera => Open::Uri("microsoft.windows.camera:"),
        T::RunDialog => Open::Keys(&["win", "r"]),
        T::EmojiPanel => Open::Keys(&["win", "period"]),
        T::ClipboardHistory => Open::Keys(&["win", "v"]),
        T::Browser => Open::DefaultBrowser,
        T::Downloads => Open::Folder(Folder::Downloads),
        T::Documents => Open::Folder(Folder::Documents),
        T::Desktop => Open::Folder(Folder::Desktop),
        T::Pictures => Open::Folder(Folder::Pictures),
        T::Screenshots => Open::Folder(Folder::Screenshots),
        T::RecycleBin => Open::Uri("shell:RecycleBinFolder"),
        T::ControlPanel => Open::System32("control.exe"),
        T::DeviceManager => Open::Uri("shell:::{74246bfc-4c96-11d0-abef-0020af6b0b7a}"),
        T::Printers => Open::Uri("ms-settings:printers"),
        T::Network => Open::Uri("ms-settings:network"),
        T::Power => Open::Uri("ms-settings:powersleep"),
        T::Mouse => Open::Uri("ms-settings:mousetouchpad"),
        T::Keyboard => Open::Uri("ms-settings:typing"),
        T::Language => Open::Uri("ms-settings:regionlanguage"),
        T::DateTime => Open::Uri("ms-settings:dateandtime"),
        T::Accounts => Open::Uri("ms-settings:yourinfo"),
        T::Privacy => Open::Uri("ms-settings:privacy"),
    }
}

/// The new level of the brightness, 0..100.
pub fn next_brightness(now: u8, op: Brightness) -> u8 {
    match op {
        Brightness::Up => now.saturating_add(BRIGHTNESS_STEP).min(100),
        Brightness::Down => now.saturating_sub(BRIGHTNESS_STEP),
        Brightness::Set(v) => v.min(100),
    }
}

// ---- Answers ----------------------------------------------------------------------------------------------------

pub const OPEN_BROWSER: &str = "Open a browser first";
pub const NO_BRIGHTNESS: &str = "This screen doesn't support brightness control";
pub const NO_GAME_BAR: &str = "Turn on the Xbox Game Bar in the Windows settings to record the screen";

/// A fixed answer with its i18n key (the island shows the key, the English text is the fallback).
pub fn answer(key: &'static str, text: &str, args: &[(&str, String)]) -> String {
    super::status::encode(&super::status::Answer { key, args: args.iter().map(|(k, v)| (k.to_string(), v.clone())).collect(), text: text.into() })
}

/// The answers of `smalltalk`: each kind has a few, said in turn.
pub fn talk_variants(t: Talk) -> &'static [(&'static str, &'static str)] {
    match t {
        Talk::Hello => &[("voice.reply.talk_hello_1", "Hi! What shall I do?"), ("voice.reply.talk_hello_2", "Hello! I'm listening"), ("voice.reply.talk_hello_3", "Hi there!")],
        Talk::HowAreYou => &[("voice.reply.talk_how_1", "All good, ready to work"), ("voice.reply.talk_how_2", "Fine, thanks! What shall I do?"), ("voice.reply.talk_how_3", "Great, the PC is calm")],
        Talk::Thanks => &[("voice.reply.talk_thanks_1", "You're welcome"), ("voice.reply.talk_thanks_2", "Glad to help"), ("voice.reply.talk_thanks_3", "Any time")],
        Talk::WhoAreYou => &[("voice.reply.talk_who_1", "I'm Aisana, the voice of your desk panel"), ("voice.reply.talk_who_2", "Aisana: I open programs, control sound and windows, and answer questions")],
    }
}

static TALK_TURN: AtomicUsize = AtomicUsize::new(0);

pub fn talk_answer(t: Talk) -> String {
    let variants = talk_variants(t);
    let (key, text) = variants[TALK_TURN.fetch_add(1, Ordering::Relaxed) % variants.len()];
    answer(key, text, &[])
}

// ---- Timers -----------------------------------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct TimerEntry {
    id: u64,
    ends: Instant,
}

/// The timers of the voice that are running: "what timers", "cancel the timer".
#[derive(Default)]
pub struct TimerBook {
    entries: Mutex<Vec<TimerEntry>>,
    next: AtomicUsize,
}

impl TimerBook {
    /// A new timer, unless `max` are running.
    pub fn add(&self, minutes: u32, max: usize, now: Instant) -> Option<u64> {
        let mut e = self.entries.lock().unwrap();
        if e.len() >= max {
            return None;
        }
        let id = self.next.fetch_add(1, Ordering::SeqCst) as u64;
        e.push(TimerEntry { id, ends: now + Duration::from_secs(u64::from(minutes) * 60) });
        Some(id)
    }

    /// The timer is over: `true` when it was still running (not cancelled), so its notice is shown.
    pub fn finish(&self, id: u64) -> bool {
        let mut e = self.entries.lock().unwrap();
        let before = e.len();
        e.retain(|t| t.id != id);
        e.len() != before
    }

    /// Cancels the timer set last; `false` when none runs.
    pub fn cancel_last(&self) -> bool {
        self.entries.lock().unwrap().pop().is_some()
    }

    /// How many run, and the whole minutes left of the nearest one (at least 1).
    pub fn summary(&self, now: Instant) -> Option<(usize, u64)> {
        let e = self.entries.lock().unwrap();
        let nearest = e.iter().map(|t| t.ends.saturating_duration_since(now)).min()?;
        Some((e.len(), nearest.as_secs().div_ceil(60).max(1)))
    }
}

pub fn timers_answer(book: &TimerBook, now: Instant) -> String {
    match book.summary(now) {
        None => answer("voice.reply.timers_none", "No timers are running", &[]),
        Some((count, minutes)) => answer("voice.reply.timers", &format!("Timers: {count}. The nearest ends in {minutes} min"), &[("count", count.to_string()), ("minutes", minutes.to_string())]),
    }
}

// ---- Windows ----------------------------------------------------------------------------------------------------

/// The arguments of `shutdown.exe` for a shutdown in `minutes`, and for cancelling it.
pub fn shutdown_args(minutes: Option<u32>) -> Vec<String> {
    match minutes {
        Some(m) => vec!["/s".into(), "/t".into(), (u64::from(m.min(MAX_SHUTDOWN_MINUTES)) * 60).to_string()],
        None => vec!["/a".into()],
    }
}

pub use win::{brightness, folder_path, game_bar_off, media_stop, system32, terminal_alias};

#[cfg(windows)]
mod win {
    use super::{next_brightness, Brightness, Folder};
    use windows::core::{BSTR, PCWSTR};
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::System::Wmi::{IWbemClassObject, IWbemLocator, WbemLocator, WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY, WBEM_INFINITE};

    /// The full path of a program of `System32`.
    pub fn system32(file: &str) -> Option<String> {
        use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
        let mut buf = [0u16; 260];
        // SAFETY: the buffer outlives the call; the length it returns is within it.
        let len = unsafe { GetSystemDirectoryW(Some(&mut buf)) } as usize;
        (len > 0 && len < buf.len()).then(|| format!("{}\\{file}", String::from_utf16_lossy(&buf[..len])))
    }

    pub fn folder_path(f: Folder) -> Option<String> {
        use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Pictures, FOLDERID_Screenshots, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
        let id = match f {
            Folder::Downloads => &FOLDERID_Downloads,
            Folder::Documents => &FOLDERID_Documents,
            Folder::Desktop => &FOLDERID_Desktop,
            Folder::Pictures => &FOLDERID_Pictures,
            Folder::Screenshots => &FOLDERID_Screenshots,
        };
        // SAFETY: the returned string is read once and freed with `CoTaskMemFree`.
        unsafe {
            let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
            let s = p.to_string().ok();
            CoTaskMemFree(Some(p.0 as *const _));
            s.filter(|s| std::path::Path::new(s).is_dir())
        }
    }

    /// The alias of Windows Terminal (`wt.exe` in the WindowsApps folder of the user), when it is installed.
    pub fn terminal_alias() -> Option<String> {
        let base = std::env::var_os("LOCALAPPDATA")?;
        let p = std::path::Path::new(&base).join("Microsoft").join("WindowsApps").join("wt.exe");
        p.exists().then(|| p.to_string_lossy().into_owned())
    }

    /// The media key "stop".
    pub fn media_stop() {
        use windows::Win32::UI::Input::KeyboardAndMouse::{keybd_event, KEYEVENTF_KEYUP, VK_MEDIA_STOP};
        // SAFETY: plain input calls of this process.
        unsafe {
            // T73.13: ours, a running task does not take it for the person's.
            crate::voice::inputwatch::before_ours();
            keybd_event(VK_MEDIA_STOP.0 as u8, 0, Default::default(), crate::voice::inputwatch::OWN);
            keybd_event(VK_MEDIA_STOP.0 as u8, 0, KEYEVENTF_KEYUP, crate::voice::inputwatch::OWN);
        }
    }

    /// The Game Bar or its recording is switched off for this user.
    pub fn game_bar_off() -> bool {
        use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
        let read = |key: &str, value: &str| -> Option<u32> {
            let (k, v): (Vec<u16>, Vec<u16>) = (key.encode_utf16().chain([0]).collect(), value.encode_utf16().chain([0]).collect());
            let mut data = 0u32;
            let mut size = 4u32;
            // SAFETY: the strings end with 0 and outlive the call; `data` holds a DWORD.
            let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(v.as_ptr()), RRF_RT_REG_DWORD, None, Some(&mut data as *mut u32 as *mut _), Some(&mut size)) };
            r.is_ok().then_some(data)
        };
        read("System\\GameConfigStore", "GameDVR_Enabled") == Some(0) || read("Software\\Microsoft\\Windows\\CurrentVersion\\GameDVR", "AppCaptureEnabled") == Some(0)
    }

    /// Changes the brightness of the built-in screen through WMI (`WmiMonitorBrightnessMethods`) and returns the new
    /// level. `Err(NO_BRIGHTNESS)` when no screen of this PC takes it (a desktop monitor).
    pub fn brightness(op: Brightness) -> Result<u8, String> {
        // SAFETY: COM is initialised and released on this thread; every interface is dropped before `CoUninitialize`.
        unsafe {
            let initialised = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let r = wmi_brightness(op);
            if initialised {
                CoUninitialize();
            }
            r.ok_or_else(|| super::NO_BRIGHTNESS.to_string())
        }
    }

    unsafe fn wmi_brightness(op: Brightness) -> Option<u8> {
        let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER).ok()?;
        let services = locator.ConnectServer(&BSTR::from("ROOT\\WMI"), &BSTR::new(), &BSTR::new(), &BSTR::new(), 0, &BSTR::new(), None).ok()?;
        let flags = WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY;
        let first = |query: &str| -> Option<IWbemClassObject> {
            let found = services.ExecQuery(&BSTR::from("WQL"), &BSTR::from(query), flags, None).ok()?;
            let mut row = [None];
            let mut got = 0u32;
            let _ = found.Next(WBEM_INFINITE, &mut row, &mut got);
            row[0].take().filter(|_| got == 1)
        };
        let get = |obj: &IWbemClassObject, name: &str| -> Option<VARIANT> {
            let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
            let mut v = VARIANT::default();
            obj.Get(PCWSTR(wide.as_ptr()), 0, &mut v, None, None).ok()?;
            Some(v)
        };
        let now = first("SELECT CurrentBrightness FROM WmiMonitorBrightness WHERE Active=TRUE").and_then(|o| get(&o, "CurrentBrightness")).and_then(|v| i32::try_from(&v).ok()).map(|n| n.clamp(0, 100) as u8)?;
        let target = next_brightness(now, op);
        let methods = first("SELECT * FROM WmiMonitorBrightnessMethods WHERE Active=TRUE")?;
        let path = get(&methods, "__PATH").and_then(|v| BSTR::try_from(&v).ok())?;
        let mut class = None;
        services.GetObject(&BSTR::from("WmiMonitorBrightnessMethods"), Default::default(), None, Some(&mut class), None).ok()?;
        let mut input = None;
        class?.GetMethod(PCWSTR(wide("WmiSetBrightness").as_ptr()), 0, &mut input, std::ptr::null_mut()).ok()?;
        let input = input?.SpawnInstance(0).ok()?;
        input.Put(PCWSTR(wide("Timeout").as_ptr()), 0, &VARIANT::from(0i32), 0).ok()?;
        input.Put(PCWSTR(wide("Brightness").as_ptr()), 0, &VARIANT::from(i32::from(target)), 0).ok()?;
        services.ExecMethod(&path, &BSTR::from("WmiSetBrightness"), Default::default(), None, &input, None, None).ok()?;
        Some(target)
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }
}

#[cfg(not(windows))]
mod win {
    use super::{Brightness, Folder};
    pub fn system32(_: &str) -> Option<String> {
        None
    }
    pub fn folder_path(_: Folder) -> Option<String> {
        None
    }
    pub fn terminal_alias() -> Option<String> {
        None
    }
    pub fn media_stop() {}
    pub fn game_bar_off() -> bool {
        false
    }
    pub fn brightness(_: Brightness) -> Result<u8, String> {
        Err(super::NO_BRIGHTNESS.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    fn valid(n: &str) -> bool {
        crate::actions::keys::map_key(n).is_some()
    }

    #[cfg(not(windows))]
    fn valid(_: &str) -> bool {
        true
    }

    #[test]
    fn every_value_has_its_name_and_back() {
        for k in EditKey::ALL {
            assert_eq!(EditKey::parse(k.name()), Some(*k));
        }
        for op in BrowserOp::ALL {
            assert_eq!(BrowserOp::parse(op.name()), Some(*op));
        }
        for t in SysTarget::ALL {
            assert_eq!(SysTarget::parse(t.name()), Some(*t));
        }
        assert_eq!((EditKey::ALL.len(), BrowserOp::ALL.len(), SysTarget::ALL.len(), PageKey::ALL.len(), Talk::ALL.len()), (31, 17, 45, 4, 4));
        assert_eq!(EditKey::parse("format_disk"), None);
    }

    #[test]
    fn each_op_has_its_own_valid_shortcut() {
        let mut seen = std::collections::HashSet::new();
        for k in EditKey::ALL {
            let keys = edit_keys(*k);
            assert!(keys.iter().all(|n| valid(n)), "{k:?}");
            assert!(seen.insert(keys), "{k:?} repeats a shortcut");
        }
        assert_eq!(edit_keys(EditKey::Copy), ["ctrl", "c"]);
        assert_eq!(edit_keys(EditKey::DeleteWord), ["ctrl", "backspace"]);
        assert_eq!(edit_keys(EditKey::SwitchInputLang), ["win", "space"]);
        for b in [Browser::Chromium, Browser::Firefox] {
            let mut seen = std::collections::HashSet::new();
            for op in BrowserOp::ALL {
                let keys = browser_keys(*op, b);
                assert!(keys.iter().all(|n| valid(n)), "{op:?}");
                assert!(seen.insert(keys), "{op:?} repeats a shortcut");
            }
        }
        assert_eq!(browser_keys(BrowserOp::PrivateWindow, Browser::Chromium), ["ctrl", "shift", "n"]);
        assert_eq!(browser_keys(BrowserOp::PrivateWindow, Browser::Firefox), ["ctrl", "shift", "p"]);
        for k in PageKey::ALL {
            assert!(page_keys(*k).iter().all(|n| valid(n)));
        }
    }

    #[test]
    fn discord_keys_are_those_of_the_catalog() {
        let catalog: Value = serde_json::from_str(include_str!("../../../../shared/catalog/catalog.json")).unwrap();
        for (k, id) in [(DiscordKey::Mute, "discord.mute"), (DiscordKey::Deafen, "discord.deafen")] {
            assert!(discord_keys(k).iter().all(|n| valid(n)));
            let item = catalog["items"].as_array().unwrap().iter().find(|i| i["id"] == id).expect(id);
            assert_eq!(item["action"], json!({ "type": "hotkey", "keys": discord_keys(k) }), "{id}");
            assert_eq!(Quick::Discord(k).keys(), Some(discord_keys(k)));
        }
        assert_eq!(discord_keys(DiscordKey::Mute), ["ctrl", "shift", "alt", "f9"]);
        assert_eq!(discord_keys(DiscordKey::Deafen), ["ctrl", "shift", "alt", "f10"]);
    }

    #[test]
    fn each_target_opens_from_the_table() {
        assert_eq!(open_of(SysTarget::Sound), Open::Uri("ms-settings:sound"));
        assert_eq!(open_of(SysTarget::Calculator), Open::System32("calc.exe"));
        assert_eq!(open_of(SysTarget::Browser), Open::DefaultBrowser);
        assert_eq!(open_of(SysTarget::Downloads), Open::Folder(Folder::Downloads));
        assert_eq!(open_of(SysTarget::EmojiPanel), Open::Keys(&["win", "period"]));
        for t in SysTarget::ALL {
            match open_of(*t) {
                Open::Uri(u) => assert!(u.starts_with("ms-") || u.ends_with(':') || u.starts_with("shell:"), "{t:?}: {u}"),
                Open::System32(f) => assert!(f.ends_with(".exe") && !f.contains(['\\', '/']), "{t:?}"),
                Open::Keys(k) => assert!(k.iter().all(|n| valid(n)), "{t:?}"),
                Open::Folder(_) | Open::Terminal | Open::DefaultBrowser => {}
            }
        }
    }

    #[test]
    fn browsers_are_known_by_their_program() {
        assert_eq!(browser_of("C:\\Program Files\\Mozilla Firefox\\firefox.exe"), Some(Browser::Firefox));
        for exe in ["chrome.exe", "MSEDGE.EXE", "opera.exe", "brave.exe", "browser.exe"] {
            assert_eq!(browser_of(exe), Some(Browser::Chromium), "{exe}");
        }
        assert_eq!(browser_of("notepad.exe"), None);
        assert_eq!(browser_of(""), None);
    }

    #[test]
    fn brightness_steps_stay_within_bounds() {
        assert_eq!(next_brightness(95, Brightness::Up), 100);
        assert_eq!(next_brightness(5, Brightness::Down), 0);
        assert_eq!(next_brightness(50, Brightness::Set(30)), 30);
    }

    #[test]
    fn timers_are_listed_and_cancelled() {
        let book = TimerBook::default();
        let t0 = Instant::now();
        assert!(book.summary(t0).is_none());
        let a = book.add(5, 2, t0).unwrap();
        let _b = book.add(10, 2, t0).unwrap();
        assert!(book.add(1, 2, t0).is_none(), "at most two here");
        assert_eq!(book.summary(t0), Some((2, 5)));
        assert!(book.cancel_last());
        assert_eq!(book.summary(t0), Some((1, 5)));
        assert!(book.finish(a), "ran to its end");
        assert!(!book.cancel_last());
        let c = book.add(3, 2, t0).unwrap();
        assert!(book.cancel_last());
        assert!(!book.finish(c), "a cancelled timer shows no notice");
    }

    #[test]
    fn shutdown_later_and_its_cancel() {
        assert_eq!(shutdown_args(Some(30)), ["/s", "/t", "1800"]);
        assert_eq!(shutdown_args(Some(999)), ["/s", "/t", "14400"]);
        assert_eq!(shutdown_args(None), ["/a"]);
    }

    #[test]
    fn small_talk_answers_go_in_turn() {
        let a = talk_answer(Talk::Thanks);
        let b = talk_answer(Talk::Thanks);
        assert_ne!(a, b);
        assert!(Talk::ALL.iter().all(|t| talk_variants(*t).len() >= 2));
    }
}
