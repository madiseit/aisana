//! The Windows side of the voice tools that have no action of their own (DATA_MODEL.md 12.5): switching to and closing
//! a program, moving the active window to the other monitor, telling which monitor it is on, typing text.
//! The decisions (which monitor is next, where the window goes, which windows belong to a program, the text of a timer)
//! are pure functions with tests; the `win` module is the thin layer over the Win32 calls.

/// T38.2: what is done to the window in focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowOp {
    Maximize,
    Minimize,
    Close,
    /// M50: back to its size before maximizing or minimizing.
    Restore,
}

impl WindowOp {
    pub fn name(self) -> &'static str {
        match self {
            WindowOp::Maximize => "maximize",
            WindowOp::Minimize => "minimize",
            WindowOp::Close => "close",
            WindowOp::Restore => "restore",
        }
    }
}

pub const NO_WINDOW: &str = "There is no active window";
/// T38.2: why a track was not wound.
pub const NO_SEEK: &str = "The player cannot wind the track";
pub const NO_PLAYER: &str = "No player to wind";

/// The frame Windows draws around an app of Microsoft Store: never a program of its own (DATA_MODEL.md 4).
pub const FRAME_HOST: &str = "applicationframehost.exe";

/// T73.13: who a window belongs to, for "Do not touch". `exe`: the lower-case file name, empty when it cannot be told
/// (such a window counts as protected). `app`: `shell:AppsFolder\<AUMID>` of the app inside a frame, else empty.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Program {
    pub exe: String,
    pub app: String,
}

/// The program of a window whose process is `owner`. For the frame of Store it is the app inside: by the AUMID of the
/// window, else by the process of its `CoreWindow` (`child`: exe and AUMID). `manifest`: the exe the package of an
/// AUMID names, when there is no child to ask.
pub fn program_behind(owner: &str, window_aumid: Option<String>, child: Option<(String, Option<String>)>, manifest: impl Fn(&str) -> Option<String>) -> Program {
    let file = |path: &str| path.rsplit(['\\', '/']).next().unwrap_or_default().to_lowercase();
    let owner = file(owner);
    if owner != FRAME_HOST {
        return Program { exe: owner, app: String::new() };
    }
    let (child_exe, child_aumid) = child.unwrap_or_default();
    let aumid = window_aumid.or(child_aumid).filter(|a| crate::show::valid_aumid(a));
    let app = aumid.map(|a| format!("{}{a}", crate::installed::STORE_PREFIX)).unwrap_or_default();
    let mut exe = file(&child_exe);
    if exe.is_empty() && !app.is_empty() {
        exe = manifest(&app).map(|e| file(&e)).unwrap_or_default();
    }
    Program { exe: if exe == FRAME_HOST { String::new() } else { exe }, app }
}

#[cfg(not(windows))]
pub fn program_of(_: u64) -> Program {
    Program::default()
}

/// A window of a program on the desktop, as it is now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopWindow {
    pub handle: isize,
    /// The full path of its program.
    pub exe: String,
    pub rect: Rect,
    pub maximized: bool,
    pub minimized: bool,
    /// T62.F: the title of the window (only for the line "could not remember" and the log).
    pub title: String,
    /// T62.F: `PKEY_AppUserModel_ID` of the window; read for the windows of apps of Microsoft Store only.
    pub aumid: Option<String>,
}

impl DesktopWindow {
    /// The app this window belongs to: `shell:AppsFolder\<AUMID>` for an app of Store, else the path of its exe.
    pub fn program(&self) -> String {
        match &self.aumid {
            Some(a) => format!("{}{a}", crate::installed::STORE_PREFIX),
            None => self.exe.clone(),
        }
    }

    /// Whether the window is of an app of Microsoft Store whose AUMID could not be told: the shell frame hosts it.
    pub fn is_unknown_store_window(&self) -> bool {
        self.aumid.is_none() && (self.exe.is_empty() || self.exe.rsplit(['\\', '/']).next().is_some_and(|f| f.eq_ignore_ascii_case("ApplicationFrameHost.exe")))
    }

    /// Whether this window is the one of `spec`: the AUMID for an app of Store, else the file of the exe.
    pub fn matches(&self, spec: &crate::model::WindowSpec) -> bool {
        match &spec.aumid {
            Some(a) => self.aumid.as_deref().is_some_and(|mine| mine.eq_ignore_ascii_case(a)),
            None => !self.exe.is_empty() && crate::show::file_of(&self.exe) == spec.exe.to_lowercase(),
        }
    }
}

/// M63: how long a layout waits for the windows of the programs that were just started.
pub const LAYOUT_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

/// M63: puts the windows of a `windows_layout` in place, waiting up to 5 s for them. The number of windows not found.
pub fn apply_layout(wanted: &[crate::model::WindowSpec]) -> usize {
    let areas = work_areas();
    let began = std::time::Instant::now();
    let mut left: Vec<&crate::model::WindowSpec> = wanted.iter().collect();
    loop {
        let windows = desktop_windows();
        left.retain(|spec| {
            let size = |w: &&DesktopWindow| i64::from(w.rect.width()) * i64::from(w.rect.height());
            let Some(window) = windows.iter().filter(|w| w.matches(spec)).max_by_key(size) else { return true };
            if let Some(target) = crate::show::to_pixels(spec.monitor, spec.rect, &areas) {
                place_window(window.handle, target, spec.state == crate::model::WindowState::Maximized);
            }
            false
        });
        if left.is_empty() || began.elapsed() >= LAYOUT_WAIT {
            return left.len();
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
}

/// The windows of the desktop and of the taskbar: they are never maximized, minimized or asked to close by voice
/// (closing the desktop opens the "shut down" dialog of Windows).
pub fn is_shell_window(class: &str) -> bool {
    matches!(class, "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
}

/// T80.13: the inner window of an app of Store that Windows still hides is none to bring forward: the Calculator has one
/// for a moment while it starts, and brought forward it left no window in front at all.
pub fn is_unready_app_window(class: &str, cloaked: bool) -> bool {
    cloaked && class == "Windows.UI.Core.CoreWindow"
}

/// A rectangle in screen coordinates (`right` and `bottom` are exclusive, as in Win32).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }
    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

/// Where the monitors are, in a stable order: left to right, then top to bottom. "Monitor 1" is the left-most one.
pub fn order_monitors(mut areas: Vec<Rect>) -> Vec<Rect> {
    areas.sort_by_key(|r| (r.left, r.top));
    areas
}

/// The monitor after `current`, wrapping around; with one monitor there is nowhere to go.
pub fn next_monitor(current: usize, count: usize) -> Option<usize> {
    (count > 1).then(|| (current + 1) % count)
}

/// The answer to "which monitor": 1-based.
pub fn monitor_text(index: usize, count: usize) -> String {
    let (number, count) = ((index + 1).to_string(), count.to_string());
    super::status::encode(&super::status::Answer { key: "voice.reply.monitor", text: format!("Monitor {number} of {count}"), args: [("number".to_string(), number), ("count".to_string(), count)].into() })
}

/// `win` moved from the work area `from` to the work area `to`: the same relative position and the same size, shrunk when
/// the new area is smaller, and always fully inside it.
pub fn move_window(win: Rect, from: Rect, to: Rect) -> Rect {
    let (w, h) = (win.width().min(to.width()).max(1), win.height().min(to.height()).max(1));
    // Relative offset of the window inside its monitor, scaled to the size of the target.
    let scale = |off: i64, from_len: i32, to_len: i32| -> i32 { if from_len <= 0 { 0 } else { (off * to_len as i64 / from_len as i64) as i32 } };
    let x = to.left + scale((win.left - from.left) as i64, from.width(), to.width());
    let y = to.top + scale((win.top - from.top) as i64, from.height(), to.height());
    let x = x.clamp(to.left, (to.right - w).max(to.left));
    let y = y.clamp(to.top, (to.bottom - h).max(to.top));
    Rect { left: x, top: y, right: x + w, bottom: y + h }
}

/// The index of the monitor that holds most of `win` (the one holding its centre).
pub fn monitor_of(win: Rect, areas: &[Rect]) -> usize {
    let (cx, cy) = ((win.left + win.right) / 2, (win.top + win.bottom) / 2);
    areas
        .iter()
        .position(|a| cx >= a.left && cx < a.right && cy >= a.top && cy < a.bottom)
        .unwrap_or_else(|| {
            // Off every screen: the nearest by the distance of the centres.
            areas
                .iter()
                .enumerate()
                .min_by_key(|(_, a)| {
                    let (ax, ay) = ((a.left + a.right) / 2, (a.top + a.bottom) / 2);
                    ((cx - ax) as i64).pow(2) + ((cy - ay) as i64).pow(2)
                })
                .map_or(0, |(i, _)| i)
        })
}

/// Whether the exe of a window is the program of the installed-programs list: the same file name, any case; for a Store
/// app, an exe from the folder of its package (`WindowsApps\<name>_<version>_<arch>__<publisher>`).
pub fn same_program(window_exe: &str, program: &str) -> bool {
    if let Some((package, publisher)) = crate::installed::store_family(program).and_then(|f| f.rsplit_once('_')) {
        let exe = window_exe.to_ascii_lowercase();
        let folder = exe.split_once(r"\windowsapps\").and_then(|(_, rest)| rest.split('\\').next());
        return folder.is_some_and(|f| f.starts_with(&format!("{}_", package.to_ascii_lowercase())) && f.ends_with(&format!("_{}", publisher.to_ascii_lowercase())));
    }
    let name = |p: &str| p.rsplit(['\\', '/']).next().unwrap_or(p).to_ascii_lowercase();
    let (a, b) = (name(window_exe), name(program));
    !a.is_empty() && a == b
}

/// T73.21: what names the Settings of Windows where a program is asked for.
pub const SETTINGS: &str = "ms-settings:";

/// T73.20: whether a window with this exe, title (lower case) and app of Store inside is one of `program`.
pub fn is_window_of(exe: &str, title: &str, app_id: &str, program: &str, name: &str) -> bool {
    let store = crate::installed::store_family(program);
    let file = |p: &str| p.rsplit(['\\', '/']).next().unwrap_or(p).to_ascii_lowercase();
    if program == SETTINGS {
        return file(exe) == "systemsettings.exe" || app_id.to_ascii_lowercase().contains("immersivecontrolpanel");
    }
    // `calc.exe` of Windows only starts the Calculator of the Store.
    let calculator = file(program) == "calc.exe" && (file(exe) == "calculatorapp.exe" || app_id.to_ascii_lowercase().contains("windowscalculator"));
    // An app of the Store inside the frame of Windows is told by its id, not by the exe of the frame.
    let framed = store.is_some_and(|family| app_id.to_ascii_lowercase().contains(&family.to_ascii_lowercase()));
    let name = name.to_lowercase();
    same_program(exe, program) || calculator || framed || !name.is_empty() && title.contains(&name)
}

/// The reply of a finished volume change, translated by the island (`voice.reply.volume`).
pub fn volume_text(percent: u8) -> String {
    super::status::encode(&super::status::Answer { key: "voice.reply.volume", args: [("value".to_string(), percent.to_string())].into(), text: format!("Volume {percent}%") })
}

/// T61.2: the step of "louder" / "quieter" by voice for the output device, percent. Buttons and the keys keep the step
/// of Windows.
pub const VOICE_STEP: u8 = 10;

/// The volume after one voice step from `now`, within 0..=100.
pub fn voice_step(now: u8, up: bool) -> u8 {
    if up { now.saturating_add(VOICE_STEP).min(100) } else { now.min(100).saturating_sub(VOICE_STEP) }
}

/// T72.12: the window in front when a phrase began, and whether it is a folder window of File Explorer. Taken before the
/// island or the window of Aisana can take the focus; "here" in a task means this window.
static FRONT: std::sync::Mutex<Option<(u64, bool)>> = std::sync::Mutex::new(None);

/// Remembers the window in front now (the start of a spoken or typed phrase).
pub fn remember_front() {
    let handle = foreground_handle();
    let explorer = handle != 0 && is_explorer_folder(handle);
    *FRONT.lock().unwrap() = Some((handle, explorer));
}

/// The window remembered by `remember_front`: its handle and whether it is a File Explorer folder.
pub fn remembered_front() -> Option<(u64, bool)> {
    *FRONT.lock().unwrap()
}

#[cfg(windows)]
pub use win::{focus_window, is_explorer_folder, owner_window, program_of, window_identity, window_of, window_title, windows_over};
#[cfg(not(windows))]
pub fn window_of(_: u64, _: &str, _: &str, _: &str) -> bool {
    false
}
#[cfg(not(windows))]
pub fn window_title(_: u64) -> String {
    String::new()
}
#[cfg(not(windows))]
pub fn is_explorer_folder(_: u64) -> bool {
    false
}
#[cfg(not(windows))]
pub fn focus_window(_: u64, _: &dyn Fn() -> Result<(), String>) -> Result<(), String> {
    Err("unsupported platform".into())
}
#[cfg(not(windows))]
pub fn window_identity(handle: u64) -> crate::voice::permit::WindowId {
    crate::voice::permit::WindowId { handle, pid: 0, born: 0 }
}
#[cfg(not(windows))]
pub fn owner_window(handle: u64) -> u64 {
    handle
}

#[cfg(windows)]
pub use win::{allow_foreground, bring_forward, close_app, default_browser, move_to_other_monitor, program_windows, switch_app, titled_windows, which_monitor, window_op, Forward};
#[cfg(windows)]
pub use win::{desktop_windows, place_window, work_areas};

/// The pause between two typed characters when the field cannot be watched.
#[cfg(windows)]
const TYPE_GAP: std::time::Duration = std::time::Duration::from_millis(20);

/// How long a character may take to appear before the caret. After that the field is not watched any more.
#[cfg(windows)]
const TAKEN_WITHIN: std::time::Duration = std::time::Duration::from_millis(1000);

/// Whether `before` (the text before the caret) ends with the last typed characters. A page may show a space as a no-break one.
fn ends_with_typed(before: &str, typed: &[char]) -> bool {
    let before: Vec<char> = before.chars().collect();
    let same = |a: &char, b: &char| a == b || a.is_whitespace() && b.is_whitespace();
    before.len() >= typed.len() && before[before.len() - typed.len()..].iter().zip(typed).all(|(a, b)| same(a, b))
}

/// What became of the last typed character.
#[cfg(windows)]
#[derive(PartialEq)]
enum Taken {
    Yes,
    /// The field stands as it was before this character.
    Lost,
    /// The field rewrites what is typed, or cannot be read.
    Unknown,
}

/// The field with the focus, asked for the text before its caret.
#[cfg(windows)]
struct Caret(windows::Win32::UI::Accessibility::IUIAutomationTextPattern);

#[cfg(windows)]
impl Caret {
    /// The most characters compared.
    const TAIL: usize = 8;

    fn of_focus() -> Option<Caret> {
        use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
        use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, UIA_TextPatternId};
        // SAFETY: plain queries; COM is initialised by the caller for as long as this value lives.
        unsafe {
            let automation: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
            automation.GetFocusedElement().ok()?.GetCurrentPatternAs(UIA_TextPatternId).ok().map(Caret)
        }
    }

    /// Up to `TAIL` characters before the caret; before the selection when the program completed the word itself.
    fn before(&self) -> Option<String> {
        use windows::Win32::UI::Accessibility::{TextPatternRangeEndpoint_End, TextPatternRangeEndpoint_Start, TextUnit_Character};
        // SAFETY: plain queries of the range this call gets.
        unsafe {
            let ranges = self.0.GetSelection().ok()?;
            if ranges.Length().ok()? == 0 {
                return None;
            }
            let range = ranges.GetElement(0).ok()?;
            range.MoveEndpointByRange(TextPatternRangeEndpoint_End, &range, TextPatternRangeEndpoint_Start).ok()?;
            range.MoveEndpointByUnit(TextPatternRangeEndpoint_Start, TextUnit_Character, -(Self::TAIL as i32)).ok()?;
            range.GetText(64).ok().map(|t| t.to_string())
        }
    }

    /// Waits until the last typed characters stand before the caret.
    fn has_taken(&self, typed: &[char]) -> Taken {
        let tail = |n: usize| &typed[n.saturating_sub(Self::TAIL)..n];
        let began = std::time::Instant::now();
        loop {
            let Some(before) = self.before() else { return Taken::Unknown };
            if ends_with_typed(&before, tail(typed.len())) {
                return Taken::Yes;
            }
            if began.elapsed() >= TAKEN_WITHIN {
                // The first character has nothing before it to be known by.
                return if typed.len() > 1 && ends_with_typed(&before, tail(typed.len() - 1)) { Taken::Lost } else { Taken::Unknown };
            }
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
    }
}

/// Types `text` into the field that has the focus, as Unicode characters (not key chords), one at a time: a program that reads
/// the input late (the Notepad of Windows 11) gives the last character instead of the earlier ones. No pause is long enough
/// for a window that has just opened, so the next character goes when the last one is seen in the field (T73.1).
#[cfg(windows)]
pub fn type_text(text: &str) -> Result<(), String> {
    type_text_checked(text, &|_| Ok(()))
}

/// T73.18: the same with a gate: it is asked right before every character goes, `true` for the first one.
#[cfg(windows)]
pub fn type_text_checked(text: &str, gate: &dyn Fn(bool) -> Result<(), String>) -> Result<(), String> {
    use enigo::{Enigo, Keyboard, Settings};
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
    // T73.13: marked as ours, so that the watch of a running task does not take it for the person's.
    let settings = Settings { windows_dw_extra_info: Some(super::inputwatch::OWN), ..Settings::default() };
    let mut enigo = Enigo::new(&settings).map_err(|e| format!("keyboard unavailable: {e}"))?;
    // SAFETY: paired with `CoUninitialize` below; the COM objects are dropped before it.
    let initialised = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
    let mut caret = Caret::of_focus();
    let mut typed: Vec<char> = Vec::new();
    let mut one = [0u8; 4];
    let mut out = Ok(());
    // T73.7: in a chat or a browser a new line is Shift+Enter, in a terminal a space: dictation sends and runs nothing.
    let new_line = if text.contains(['\n', '\r']) { crate::voice::shellguard::new_line() } else { crate::voice::shellguard::NewLine::Enter };
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut first = true;
    for mut c in text.chars() {
        if c == '\n' {
            match new_line {
                crate::voice::shellguard::NewLine::Space => c = ' ',
                crate::voice::shellguard::NewLine::ShiftEnter => {
                    use enigo::{Direction, Key};
                    crate::voice::inputwatch::before_ours();
                    if let Err(e) = gate(std::mem::replace(&mut first, false)) {
                        out = Err(e);
                        break;
                    }
                    let sent = enigo.key(Key::Shift, Direction::Press).and_then(|()| enigo.key(Key::Return, Direction::Click));
                    // Shift is let go whatever happened.
                    let up = enigo.key(Key::Shift, Direction::Release);
                    if let Err(e) = sent.and(up) {
                        out = Err(e.to_string());
                        break;
                    }
                    caret = None;
                    std::thread::sleep(TYPE_GAP);
                    continue;
                }
                crate::voice::shellguard::NewLine::Enter => {}
            }
        }
        typed.push(c);
        crate::voice::inputwatch::before_ours();
        // The Notepad of Windows 11 sometimes drops a character altogether: it is sent once more.
        for again in [false, true] {
            if let Err(e) = gate(std::mem::replace(&mut first, false)) {
                out = Err(e);
                break;
            }
            if let Err(e) = enigo.text(c.encode_utf8(&mut one)) {
                out = Err(e.to_string());
                break;
            }
            match caret.as_ref().map_or(Taken::Unknown, |field| field.has_taken(&typed)) {
                Taken::Yes => break,
                Taken::Lost if !again => {}
                _ => {
                    // A field that rewrites what is typed (a mask, corrections) or tells nothing is not watched.
                    caret = None;
                    std::thread::sleep(TYPE_GAP);
                    break;
                }
            }
        }
        if out.is_err() {
            break;
        }
    }
    drop(caret);
    if initialised {
        // SAFETY: see above.
        unsafe { CoUninitialize() };
    }
    out
}

#[cfg(not(windows))]
mod other {
    pub fn default_browser() -> Option<String> {
        None
    }

    const NO: &str = "unsupported platform";
    pub fn switch_app(_: &str, _: &str) -> Result<(), String> {
        Err(NO.into())
    }
    pub fn close_app(_: &str, _: &str) -> Result<(), String> {
        Err(NO.into())
    }
    pub fn move_to_other_monitor() -> Result<String, String> {
        Err(NO.into())
    }
    pub fn which_monitor() -> Result<String, String> {
        Err(NO.into())
    }
    pub fn window_op(_: super::WindowOp) -> Result<(), String> {
        Err(NO.into())
    }
    pub fn type_text(_: &str) -> Result<(), String> {
        Err(NO.into())
    }
    pub fn type_text_checked(_: &str, _: &dyn Fn(bool) -> Result<(), String>) -> Result<(), String> {
        Err(NO.into())
    }
}
#[cfg(not(windows))]
pub use other::{close_app, default_browser, move_to_other_monitor, switch_app, type_text, type_text_checked, which_monitor, window_op};

#[cfg(not(windows))]
pub fn desktop_windows() -> Vec<DesktopWindow> {
    Vec::new()
}
#[cfg(not(windows))]
pub fn work_areas() -> Vec<Rect> {
    Vec::new()
}
#[cfg(not(windows))]
pub fn place_window(_: isize, _: Rect, _: bool) {}

#[cfg(windows)]
mod win {
    use windows::core::{BOOL, PWSTR};
    use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, MonitorFromWindow, HDC, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::Shell::{AssocQueryStringW, ASSOCF_NONE, ASSOCSTR_EXECUTABLE};
    use windows::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, ASFW_ANY, GetClassNameW, GetWindowLongW, GWL_EXSTYLE, WS_EX_TOOLWINDOW, GetForegroundWindow, GetWindowRect, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, IsZoomed, PostMessageW,
        SetWindowPos, ShowWindow, SWP_NOACTIVATE, SWP_NOZORDER, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, WM_CLOSE,
    };

    use super::{monitor_of, monitor_text, move_window, next_monitor, order_monitors, same_program, Rect};

    fn rect(r: RECT) -> Rect {
        Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
    }

    /// Full path of the exe of a process.
    fn exe_path(pid: u32) -> Option<String> {
        if pid == 0 {
            return None;
        }
        // SAFETY: the buffer outlives the call and `len` holds its size in characters.
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buffer = [0u16; 1024];
            let mut len = buffer.len() as u32;
            let queried = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buffer.as_mut_ptr()), &mut len);
            let _ = CloseHandle(process);
            queried.ok()?;
            Some(String::from_utf16_lossy(&buffer[..len as usize]))
        }
    }

    /// The `CoreWindow` child of a frame of Store that another process owns: that process is the app.
    fn core_window_pid(frame: HWND, frame_pid: u32) -> Option<u32> {
        use windows::Win32::UI::WindowsAndMessaging::FindWindowExW;
        let mut child: Option<HWND> = None;
        for _ in 0..16 {
            // SAFETY: a plain query of the children of a window; the class name is a constant.
            let next = unsafe { FindWindowExW(Some(frame), child, windows::core::w!("Windows.UI.Core.CoreWindow"), None) }.ok()?;
            let mut pid = 0u32;
            // SAFETY: plain query of a window handle.
            unsafe { GetWindowThreadProcessId(next, Some(&mut pid)) };
            if pid != 0 && pid != frame_pid {
                return Some(pid);
            }
            child = Some(next);
        }
        None
    }

    /// T73.13: the program of the window `handle`, looking inside the frame of Store.
    pub fn program_of(handle: u64) -> super::Program {
        use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
        let hwnd = HWND(handle as usize as *mut core::ffi::c_void);
        let mut pid = 0u32;
        // SAFETY: a plain query; a stale handle leaves the pid at 0.
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        let owner = exe_path(pid).unwrap_or_default();
        if !owner.to_ascii_lowercase().ends_with(super::FRAME_HOST) {
            return super::program_behind(&owner, None, None, |_| None);
        }
        // The property store of a window needs COM; an error means this thread is set up otherwise already.
        // SAFETY: balanced below, only when this call initialized it.
        let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        let aumid = window_aumid(hwnd);
        if com {
            // SAFETY: pairs the successful `CoInitializeEx` above.
            unsafe { CoUninitialize() };
        }
        let child = core_window_pid(hwnd, pid).map(|p| (exe_path(p).unwrap_or_default(), process_aumid(p)));
        super::program_behind(&owner, aumid, child, crate::installed::exe_of)
    }

    /// T73.1: the windows that lie over this one: program, title and place.
    pub fn windows_over(handle: u64) -> Vec<(super::Program, String, Rect)> {
        use windows::Win32::UI::WindowsAndMessaging::{GetWindow, GW_HWNDPREV};
        let mut out = Vec::new();
        let mut at = HWND(handle as usize as *mut core::ffi::c_void);
        // SAFETY: plain queries of window handles; the buffers live for the calls. The count ends a list that changes meanwhile.
        unsafe {
            for _ in 0..2000 {
                let Ok(above) = GetWindow(at, GW_HWNDPREV) else { break };
                at = above;
                let mut r = RECT::default();
                if !IsWindowVisible(at).as_bool() || GetWindowRect(at, &mut r).is_err() || r.right <= r.left || r.bottom <= r.top {
                    continue;
                }
                let handle = at.0 as usize as u64;
                out.push((program_of(handle), super::window_title(handle), rect(r)));
            }
        }
        out
    }

    /// Visible top-level windows with a title: the windows of the taskbar, more or less.
    fn app_windows() -> Vec<HWND> {
        unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> BOOL {
            // SAFETY: `lparam` is the address of the Vec in `app_windows`, which lives until EnumWindows returns.
            let list = unsafe { &mut *(lparam.0 as *mut Vec<HWND>) };
            if unsafe { IsWindowVisible(hwnd) }.as_bool() && unsafe { GetWindowTextLengthW(hwnd) } > 0 {
                list.push(hwnd);
            }
            BOOL(1)
        }
        let mut list: Vec<HWND> = Vec::new();
        // SAFETY: see `visit`.
        let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::EnumWindows(Some(visit), LPARAM(&mut list as *mut Vec<HWND> as isize)) };
        list
    }

    fn can_come_forward(h: &HWND) -> bool {
        let (mut class, mut cloaked) = ([0u16; 64], 0u32);
        // SAFETY: the buffers live for the calls and the size is theirs; a stale handle leaves them empty.
        let n = unsafe {
            let _ = windows::Win32::Graphics::Dwm::DwmGetWindowAttribute(*h, windows::Win32::Graphics::Dwm::DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut _, 4);
            GetClassNameW(*h, &mut class)
        };
        !super::is_unready_app_window(&String::from_utf16_lossy(&class[..n.max(0) as usize]), cloaked != 0)
    }

    fn windows_of(program: &str) -> Vec<HWND> {
        app_windows()
            .into_iter()
            .filter(|h| {
                let mut pid = 0u32;
                // SAFETY: plain query of a window handle.
                unsafe { GetWindowThreadProcessId(*h, Some(&mut pid)) };
                exe_path(pid).is_some_and(|p| same_program(&p, program))
            })
            .collect()
    }

    /// T73.20: whether the window in front is one of `program`; `app_id` is that of the app inside its frame.
    pub fn window_of(handle: u64, program: &str, name: &str, app_id: &str) -> bool {
        let mut pid = 0u32;
        // SAFETY: plain query of a window handle.
        unsafe { GetWindowThreadProcessId(HWND(handle as usize as *mut core::ffi::c_void), Some(&mut pid)) };
        let title = window_title(handle).to_lowercase();
        super::is_window_of(&exe_path(pid).unwrap_or_default(), &title, app_id, program, name)
    }

    /// An app of the Store (the Calculator) lives in the frame of Windows: the exe of its window is the frame's, so it is
    /// told by its id or by its title.
    fn framed_window(program: &str, name: &str) -> Option<isize> {
        super::desktop_windows()
            .into_iter()
            .find(|w| {
                let frame = w.exe.is_empty() || w.exe.to_ascii_lowercase().ends_with("applicationframehost.exe");
                super::is_window_of(&w.exe, &w.title.to_lowercase(), w.aumid.as_deref().unwrap_or(""), program, if frame { name } else { "" })
            })
            .map(|w| w.handle)
    }

    /// Brings the first window of `program` to the front (restoring it when minimised).
    pub fn switch_app(program: &str, name: &str) -> Result<(), String> {
        let Some(handle) = windows_of(program).into_iter().find(can_come_forward).map(|h| h.0 as isize).or_else(|| framed_window(program, name)) else {
            return Err(format!("{name} is not running"));
        };
        // T73.15: the one way to the front (`front`): it comes forward just after a request, else its button blinks.
        if crate::voice::front::bring(handle, &|| true) { Ok(()) } else { Err(format!("Windows did not let Aisana switch to {name}")) }
    }

    /// The title of the window with this handle; empty when it is gone.
    pub fn window_title(handle: u64) -> String {
        let mut title = [0u16; 256];
        // SAFETY: the buffer lives for the call; a stale handle only gives an empty title.
        let n = unsafe { GetWindowTextW(HWND(handle as usize as *mut core::ffi::c_void), &mut title) };
        String::from_utf16_lossy(&title[..n.max(0) as usize])
    }

    /// T72.12: whether the window is a folder window of File Explorer (not the desktop, not the taskbar).
    pub fn is_explorer_folder(handle: u64) -> bool {
        let hwnd = HWND(handle as usize as *mut core::ffi::c_void);
        let mut class = [0u16; 64];
        // SAFETY: the buffer lives for the call; a stale handle only gives an empty name.
        let n = unsafe { GetClassNameW(hwnd, &mut class) };
        String::from_utf16_lossy(&class[..n.max(0) as usize]) == "CabinetWClass"
    }

    /// T72.12: brings the window with this handle to the front (restoring it when minimised); an error when it is gone
    /// or stayed behind.
    pub fn focus_window(handle: u64, gate: &dyn Fn() -> Result<(), String>) -> Result<(), String> {
        // SAFETY: a plain query of a handle.
        if !unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindow(Some(HWND(handle as usize as *mut core::ffi::c_void))) }.as_bool() {
            return Err("The window is gone".into());
        }
        gate()?;
        if crate::voice::front::bring(handle as isize, &|| gate().is_ok()) {
            return Ok(());
        }
        Err(gate().err().unwrap_or_else(|| "Windows did not let Aisana switch to the window".into()))
    }

    /// T73.18: the window, its process and when that process began; the default when it is gone or hidden.
    pub fn window_identity(handle: u64) -> crate::voice::permit::WindowId {
        use windows::Win32::Foundation::{CloseHandle, FILETIME};
        use windows::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
        let hwnd = HWND(handle as usize as *mut core::ffi::c_void);
        let mut pid = 0u32;
        // SAFETY: plain queries of a window handle and of a process handle that is closed here; the structs are our own.
        unsafe {
            if handle == 0 || !IsWindowVisible(hwnd).as_bool() {
                return Default::default();
            }
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let mut born = FILETIME::default();
            // A process that may not be asked (of an administrator) is told by its number alone.
            if let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                let (mut end, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
                if GetProcessTimes(process, &mut born, &mut end, &mut kernel, &mut user).is_err() {
                    born = FILETIME::default();
                }
                let _ = CloseHandle(process);
            }
            crate::voice::permit::WindowId { handle, pid, born: u64::from(born.dwHighDateTime) << 32 | u64::from(born.dwLowDateTime) }
        }
    }

    /// T73.18: the window that owns this popup (a menu, a dropped-down list); the window itself when nobody does.
    pub fn owner_window(handle: u64) -> u64 {
        use windows::Win32::UI::WindowsAndMessaging::{GetAncestor, GA_ROOTOWNER};
        let hwnd = HWND(handle as usize as *mut core::ffi::c_void);
        // SAFETY: plain queries of a window handle; the buffers live for the calls.
        unsafe {
            let owner = GetAncestor(hwnd, GA_ROOTOWNER).0 as usize as u64;
            if owner != 0 && owner != handle {
                return owner;
            }
            // A classic menu has no owner to ask for: it is the menu of the program in front when it is of its process.
            let mut class = [0u16; 16];
            let n = GetClassNameW(hwnd, &mut class);
            if String::from_utf16_lossy(&class[..n.max(0) as usize]) == "#32768" {
                let front = GetForegroundWindow();
                let (mut of_menu, mut of_front) = (0u32, 0u32);
                GetWindowThreadProcessId(hwnd, Some(&mut of_menu));
                GetWindowThreadProcessId(front, Some(&mut of_front));
                if of_menu == of_front {
                    return front.0 as usize as u64;
                }
            }
        }
        handle
    }
    /// 0.81.0: what became of an attempt to show a program.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Forward {
        Shown,
        /// Windows keeps the focus where it is (the request came without a key press of the user).
        Refused,
        NoWindow,
    }

    /// 0.81.0: hands the right to take the foreground on to the program that is started next. Windows honours it only
    /// while this process has that right itself, as just after its hotkey was pressed.
    pub fn allow_foreground() {
        // SAFETY: no pointers; a refusal is expected when the right is not ours.
        let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    }

    /// 0.81.0: the window of `program` that is highest, brought to the front (T73.15: by `front`, as every window is).
    pub fn bring_forward(program: &str) -> Forward {
        let shell = |h: &HWND| {
            let mut class = [0u16; 64];
            // SAFETY: the buffer lives for the call.
            let n = unsafe { GetClassNameW(*h, &mut class) };
            super::is_shell_window(&String::from_utf16_lossy(&class[..n.max(0) as usize]))
        };
        let Some(hwnd) = windows_of(program).into_iter().find(|h| !shell(h) && can_come_forward(h)) else { return Forward::NoWindow };
        if crate::voice::front::bring(hwnd.0 as isize, &|| true) { Forward::Shown } else { Forward::Refused }
    }

    /// 0.81.0: the exe that opens a web page on this PC.
    pub fn default_browser() -> Option<String> {
        let mut buffer = [0u16; 1024];
        let mut len = buffer.len() as u32;
        // SAFETY: the buffer lives for the call and `len` holds its size in characters.
        let found = unsafe { AssocQueryStringW(ASSOCF_NONE, ASSOCSTR_EXECUTABLE, windows::core::w!("https"), windows::core::w!("open"), Some(PWSTR(buffer.as_mut_ptr())), &mut len) };
        found.is_ok().then(|| String::from_utf16_lossy(&buffer[..(len as usize).saturating_sub(1)])).filter(|p| !p.is_empty())
    }

    /// T43.1: the windows of `program`, as numbers.
    pub fn program_windows(program: &str) -> Vec<isize> {
        windows_of(program).into_iter().map(|h| h.0 as isize).collect()
    }

    /// T43.1: every window of the taskbar with its title and the exe of its process, the one in front first.
    pub fn titled_windows() -> Vec<(isize, String, String)> {
        // SAFETY: a plain query.
        let front = unsafe { GetForegroundWindow() };
        let mut list = app_windows();
        list.sort_by_key(|h| *h != front);
        list.into_iter()
            .map(|h| {
                let mut title = [0u16; 512];
                let mut pid = 0u32;
                // SAFETY: the buffer lives for the call; plain queries of a window handle.
                let n = unsafe {
                    GetWindowThreadProcessId(h, Some(&mut pid));
                    GetWindowTextW(h, &mut title)
                };
                (h.0 as isize, String::from_utf16_lossy(&title[..n.max(0) as usize]), exe_path(pid).unwrap_or_default())
            })
            .collect()
    }

    /// Asks every window of `program` to close (`WM_CLOSE`): the program itself asks about unsaved work.
    pub fn close_app(program: &str, name: &str) -> Result<(), String> {
        let windows = windows_of(program);
        if windows.is_empty() {
            return Err(format!("{name} is not running"));
        }
        for hwnd in windows {
            // SAFETY: posting a message to a window handle just listed.
            let _ = unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        }
        Ok(())
    }

    /// Work areas of all monitors in the stable order of `order_monitors`, each with its handle.
    fn monitors() -> Vec<(HMONITOR, Rect)> {
        unsafe extern "system" fn visit(monitor: HMONITOR, _: HDC, _: *mut RECT, lparam: LPARAM) -> BOOL {
            // SAFETY: `lparam` is the address of the Vec in `monitors`, which lives until EnumDisplayMonitors returns.
            let list = unsafe { &mut *(lparam.0 as *mut Vec<(HMONITOR, RECT)>) };
            let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            if unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
                list.push((monitor, info.rcWork));
            }
            BOOL(1)
        }
        let mut list: Vec<(HMONITOR, RECT)> = Vec::new();
        // SAFETY: see `visit`.
        let _ = unsafe { EnumDisplayMonitors(None, None, Some(visit), LPARAM(&mut list as *mut Vec<(HMONITOR, RECT)> as isize)) };
        let areas = order_monitors(list.iter().map(|(_, r)| rect(*r)).collect());
        // The same order for the handles: look each area up.
        areas.into_iter().filter_map(|a| list.iter().find(|(_, r)| rect(*r) == a).map(|(h, _)| (*h, a))).collect()
    }

    // ---- desktop windows ----

    /// M63: the work areas of the monitors, in the stable order.
    pub fn work_areas() -> Vec<Rect> {
        monitors().into_iter().map(|m| m.1).collect()
    }

    /// M63: the windows of programs: visible, with a title, not a tool window and not one of the shell.
    pub fn desktop_windows() -> Vec<super::DesktopWindow> {
        use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
        // The property store of a window needs COM on this thread; an error means it is set up otherwise already.
        // SAFETY: balanced below, only when this call initialized it.
        let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        let found = app_windows()
            .into_iter()
            .filter_map(|h| {
                let mut class = [0u16; 64];
                let (mut pid, mut r) = (0u32, RECT::default());
                // SAFETY: plain queries of a window handle; the buffers live for the calls.
                let (n, style, minimized, maximized) = unsafe {
                    GetWindowThreadProcessId(h, Some(&mut pid));
                    GetWindowRect(h, &mut r).ok()?;
                    (GetClassNameW(h, &mut class), GetWindowLongW(h, GWL_EXSTYLE), IsIconic(h).as_bool(), IsZoomed(h).as_bool())
                };
                let shell = super::is_shell_window(&String::from_utf16_lossy(&class[..n.max(0) as usize]));
                if shell || style as u32 & WS_EX_TOOLWINDOW.0 != 0 || r.right <= r.left || r.bottom <= r.top {
                    return None;
                }
                // A suspended app of Store keeps a hidden ("cloaked") window that Windows still calls visible.
                let mut cloaked = 0u32;
                // SAFETY: `cloaked` outlives the call and is the size the attribute needs.
                let _ = unsafe { windows::Win32::Graphics::Dwm::DwmGetWindowAttribute(h, windows::Win32::Graphics::Dwm::DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut _, 4) };
                if cloaked != 0 {
                    return None;
                }
                let exe = exe_path(pid).unwrap_or_default();
                let lower = exe.to_ascii_lowercase();
                // Only the windows of packaged apps carry the AUMID that matters: a classic program is found by its exe.
                let packaged = exe.is_empty() || lower.ends_with("\\applicationframehost.exe") || lower.contains("\\windowsapps\\");
                // The window says it; a packaged process (the Notepad of Windows 11 owns its window) says it too.
                let aumid = if packaged { window_aumid(h).or_else(|| process_aumid(pid)) } else { None };
                let mut title = [0u16; 256];
                // SAFETY: the buffer lives for the call.
                let len = unsafe { GetWindowTextW(h, &mut title) };
                let title = String::from_utf16_lossy(&title[..len.max(0) as usize]);
                Some(super::DesktopWindow { handle: h.0 as isize, exe, rect: rect(r), maximized, minimized, title, aumid })
            })
            .collect();
        if com {
            // SAFETY: pairs the successful `CoInitializeEx` above.
            unsafe { CoUninitialize() };
        }
        found
    }

    /// T62.F: the AUMID of a packaged process (`GetApplicationUserModelId`); `None` for a classic program.
    fn process_aumid(pid: u32) -> Option<String> {
        use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
        if pid == 0 {
            return None;
        }
        // SAFETY: the buffer outlives the call and `len` holds its size in characters; the handle is closed here.
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buffer = [0u16; 256];
            let mut len = buffer.len() as u32;
            let status = GetApplicationUserModelId(process, &mut len, Some(PWSTR(buffer.as_mut_ptr())));
            let _ = CloseHandle(process);
            // `len` counts the terminating zero.
            (status.0 == 0 && len > 1).then(|| String::from_utf16_lossy(&buffer[..(len - 1) as usize])).filter(|s| !s.is_empty())
        }
    }

    /// T62.F: `PKEY_AppUserModel_ID` of a window (how the taskbar groups the windows of an app of Store), if it has one.
    fn window_aumid(h: HWND) -> Option<String> {
        use windows::Win32::Foundation::PROPERTYKEY;
        use windows::Win32::System::Com::CoTaskMemFree;
        use windows::Win32::System::Com::StructuredStorage::{PropVariantClear, PropVariantToStringAlloc};
        use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
        const PKEY_APP_USER_MODEL_ID: PROPERTYKEY = PROPERTYKEY { fmtid: windows::core::GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 5 };
        // SAFETY: COM calls on a window handle just listed; the string and the variant are freed here.
        unsafe {
            let store: IPropertyStore = SHGetPropertyStoreForWindow(h).ok()?;
            let mut value = store.GetValue(&PKEY_APP_USER_MODEL_ID).ok()?;
            let text = PropVariantToStringAlloc(&value).ok().and_then(|p| {
                let s = p.to_string().ok();
                CoTaskMemFree(Some(p.0 as *const _));
                s
            });
            let _ = PropVariantClear(&mut value);
            text.filter(|s| !s.is_empty())
        }
    }

    /// M63: moves a window to `target`; a maximized one is restored first and maximized again on its monitor.
    pub fn place_window(handle: isize, target: Rect, maximized: bool) {
        let hwnd = HWND(handle as *mut _);
        // SAFETY: a window listed a moment ago; the calls only move and size it.
        unsafe {
            if IsIconic(hwnd).as_bool() || IsZoomed(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            let _ = SetWindowPos(hwnd, None, target.left, target.top, target.width(), target.height(), SWP_NOZORDER | SWP_NOACTIVATE);
            if maximized {
                let _ = ShowWindow(hwnd, SW_MAXIMIZE);
            }
        }
    }

    // ---- end of desktop windows ----

    /// T38.2: maximizes, minimizes or asks to close (`WM_CLOSE`) the window in focus.
    pub fn window_op(op: super::WindowOp) -> Result<(), String> {
        // SAFETY: plain calls on the foreground window handle; `class` outlives the call that fills it.
        unsafe {
            let hwnd = GetForegroundWindow();
            let mut class = [0u16; 64];
            let len = if hwnd.0.is_null() { 0 } else { GetClassNameW(hwnd, &mut class).max(0) as usize };
            if hwnd.0.is_null() || super::is_shell_window(&String::from_utf16_lossy(&class[..len])) {
                return Err(super::NO_WINDOW.into());
            }
            match op {
                super::WindowOp::Maximize => {
                    let _ = ShowWindow(hwnd, SW_MAXIMIZE);
                }
                super::WindowOp::Minimize => {
                    let _ = ShowWindow(hwnd, SW_MINIMIZE);
                }
                super::WindowOp::Close => PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)).map_err(|e| e.message())?,
                super::WindowOp::Restore => {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                }
            }
        }
        Ok(())
    }

    /// The active window, its rectangle and the index of its monitor.
    fn active() -> Result<(HWND, Rect, Vec<Rect>, usize), String> {
        // SAFETY: plain queries of the foreground window.
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.0.is_null() {
                return Err("There is no active window".into());
            }
            let mut r = RECT::default();
            GetWindowRect(hwnd, &mut r).map_err(|e| e.message())?;
            let areas: Vec<Rect> = monitors().into_iter().map(|m| m.1).collect();
            // The monitor Windows says the window is on; the centre test is the fallback for windows halfway between.
            let on = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let index = monitors().iter().position(|(h, _)| *h == on).unwrap_or_else(|| monitor_of(rect(r), &areas));
            Ok((hwnd, rect(r), areas, index))
        }
    }

    pub fn which_monitor() -> Result<String, String> {
        let (_, _, areas, index) = active()?;
        Ok(monitor_text(index, areas.len()))
    }

    /// Moves the active window to the next monitor, keeping its relative position and whether it is maximised.
    pub fn move_to_other_monitor() -> Result<String, String> {
        let (hwnd, win, areas, index) = active()?;
        let Some(next) = next_monitor(index, areas.len()) else {
            return Err("There is only one monitor".into());
        };
        // SAFETY: Win32 calls on the foreground window handle.
        unsafe {
            let maximised = IsZoomed(hwnd).as_bool();
            if maximised {
                // A maximised window cannot be moved: restore it, move it, maximise it on the other screen.
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            let from = areas[index];
            let current = if maximised {
                let mut r = RECT::default();
                GetWindowRect(hwnd, &mut r).map_err(|e| e.message())?;
                rect(r)
            } else {
                win
            };
            let target = move_window(current, from, areas[next]);
            SetWindowPos(hwnd, None, target.left, target.top, target.width(), target.height(), SWP_NOZORDER | SWP_NOACTIVATE).map_err(|e| e.message())?;
            if maximised {
                let _ = ShowWindow(hwnd, SW_MAXIMIZE);
            }
        }
        Ok(monitor_text(next, areas.len()))
    }
}

/// The window that has the focus, as a number (0 when there is none or not on Windows).
pub fn foreground_handle() -> u64 {
    #[cfg(windows)]
    {
        // SAFETY: a plain query of the window manager.
        unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow().0 as usize as u64 }
    }
    #[cfg(not(windows))]
    {
        0
    }
}

/// T73.1: the top-level window at a point of the screen (0 when there is none or not on Windows).
pub fn window_at(x: i32, y: i32) -> u64 {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::POINT;
        use windows::Win32::UI::WindowsAndMessaging::{GetAncestor, WindowFromPoint, GA_ROOT};
        // SAFETY: plain queries of the window manager.
        unsafe { GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT).0 as usize as u64 }
    }
    #[cfg(not(windows))]
    {
        let _ = (x, y);
        0
    }
}

/// Whether the left mouse button is down, and where the cursor is (physical pixels).
pub fn left_button_and_cursor() -> (bool, (i32, i32)) {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::POINT;
        use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
        use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
        let mut p = POINT::default();
        // SAFETY: plain queries of the input state; `p` lives for the call.
        unsafe {
            let _ = GetCursorPos(&mut p);
            ((GetAsyncKeyState(i32::from(VK_LBUTTON.0)) as u16 & 0x8000) != 0, (p.x, p.y))
        }
    }
    #[cfg(not(windows))]
    {
        (false, (0, 0))
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t8013_a_hidden_inner_window_of_a_starting_app_is_not_brought_forward() {
        assert!(is_unready_app_window("Windows.UI.Core.CoreWindow", true));
        // The frame around it, a window on another virtual desktop (hidden too) and a shown inner window stay as they were.
        assert!(!is_unready_app_window("ApplicationFrameWindow", true));
        assert!(!is_unready_app_window("CabinetWClass", true));
        assert!(!is_unready_app_window("Windows.UI.Core.CoreWindow", false));
    }

    #[test]
    fn t7313_the_frame_of_store_is_the_app_inside() {
        let frame = r"C:\Windows\System32\ApplicationFrameHost.exe";
        let id = "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App";
        let app = format!(r"shell:AppsFolder\{id}");
        let none = |_: &str| None;
        let child = |exe: &str, aumid: Option<&str>| Some((exe.to_string(), aumid.map(str::to_string)));
        // The AUMID of the window, else that of the CoreWindow's process; the exe of that process, else of the package.
        for found in [
            program_behind(frame, Some(id.into()), child(r"C:\x\CalculatorApp.exe", None), none),
            program_behind(frame, None, child(r"C:\x\CalculatorApp.exe", Some(id)), none),
            program_behind(frame, Some(id.into()), None, |_| Some(r"bin\CalculatorApp.exe".into())),
        ] {
            assert_eq!(found, Program { exe: "calculatorapp.exe".into(), app: app.clone() });
        }
        // Nothing to tell it by: an unknown program, which counts as protected. Never the frame.
        assert_eq!(program_behind(frame, None, None, none), Program::default());
        assert_eq!(program_behind(frame, Some(id.into()), None, none).exe, "");
        assert_eq!(program_behind(r"C:\Windows\notepad.exe", None, None, none), Program { exe: "notepad.exe".into(), app: String::new() });
    }

    #[test]
    fn t731_a_typed_character_counts_only_when_it_stands_before_the_caret() {
        let typed: Vec<char> = "a MC".chars().collect();
        assert!(ends_with_typed("text a MC", &typed));
        assert!(ends_with_typed("text a\u{a0}MC", &typed), "a no-break space of a page");
        for late in ["text a M", "text a CC", "MC", ""] {
            assert!(!ends_with_typed(late, &typed), "{late}");
        }
    }

    /// 0.81.0: a program without a window is started, not "shown".
    #[cfg(windows)]
    #[test]
    fn a_program_that_does_not_run_has_nothing_to_bring_forward() {
        assert_eq!(bring_forward("C:\\none\\aisana-no-such-program.exe"), Forward::NoWindow);
    }

    fn r(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect { left, top, right, bottom }
    }

    #[test]
    fn monitors_are_numbered_left_to_right() {
        let sorted = order_monitors(vec![r(1920, 0, 3840, 1040), r(0, 0, 1920, 1040), r(-1280, 100, 0, 1000)]);
        assert_eq!(sorted.iter().map(|a| a.left).collect::<Vec<_>>(), [-1280, 0, 1920]);
    }

    #[test]
    fn the_next_monitor_wraps_and_a_single_screen_has_none() {
        assert_eq!(next_monitor(0, 2), Some(1));
        assert_eq!(next_monitor(1, 2), Some(0));
        assert_eq!(next_monitor(2, 3), Some(0));
        assert_eq!(next_monitor(0, 1), None);
        assert_eq!(next_monitor(0, 0), None);
    }

    #[test]
    fn the_monitor_text_is_one_based() {
        let said = |index, count| super::super::status::decode(&monitor_text(index, count)).map(|(key, _, text)| (key, text)).unwrap();
        assert_eq!(said(1, 2), ("voice.reply.monitor", "Monitor 2 of 2".to_string()));
        assert_eq!(said(0, 3), ("voice.reply.monitor", "Monitor 1 of 3".to_string()));
    }

    #[test]
    fn a_window_keeps_its_relative_place_on_the_other_monitor() {
        let (a, b) = (r(0, 0, 1920, 1080), r(1920, 0, 3840, 1080));
        // A quarter of the way across, a tenth down.
        let moved = move_window(r(480, 108, 1080, 708), a, b);
        assert_eq!(moved, r(2400, 108, 3000, 708));
        // And back.
        assert_eq!(move_window(moved, b, a), r(480, 108, 1080, 708));
    }

    #[test]
    fn a_window_is_scaled_to_a_smaller_monitor_and_stays_inside() {
        let (big, small) = (r(0, 0, 3840, 2160), r(3840, 0, 5120, 720));
        let moved = move_window(r(100, 100, 3700, 2000), big, small);
        assert!(moved.left >= small.left && moved.right <= small.right && moved.top >= small.top && moved.bottom <= small.bottom, "{moved:?}");
        assert_eq!((moved.width(), moved.height()), (1280, 720), "shrunk to the new area");
    }

    #[test]
    fn a_window_off_screen_is_pulled_in() {
        let (a, b) = (r(0, 0, 1000, 1000), r(1000, 0, 2000, 1000));
        let moved = move_window(r(900, 900, 1500, 1500), a, b);
        assert!(moved.right <= b.right && moved.bottom <= b.bottom, "{moved:?}");
    }

    #[test]
    fn the_monitor_of_a_window_is_the_one_with_its_centre() {
        let areas = [r(0, 0, 1920, 1080), r(1920, 0, 3840, 1080)];
        assert_eq!(monitor_of(r(100, 100, 700, 600), &areas), 0);
        assert_eq!(monitor_of(r(1800, 100, 2600, 600), &areas), 1, "most of it is on the second");
        assert_eq!(monitor_of(r(5000, 100, 5600, 600), &areas), 1, "off every screen: the nearest");
    }

    #[test]
    fn a_window_belongs_to_a_program_by_file_name() {
        assert!(same_program("C:\\Windows\\System32\\calc.exe", "C:\\Windows\\calc.exe"));
        assert!(same_program("C:\\A\\Chrome.EXE", "d:\\b\\chrome.exe"));
        assert!(!same_program("C:\\A\\chrome.exe", "C:\\A\\chromium.exe"));
        assert!(!same_program("", ""));
        // T38.F: a Store app is known by the folder of its package, not by a file name.
        let spotify = r"shell:AppsFolder\SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify";
        assert!(same_program(r"C:\Program Files\WindowsApps\SpotifyAB.SpotifyMusic_1.2.3.0_x64__zpdnekdrzrea0\Spotify.exe", spotify));
        assert!(!same_program(r"C:\Program Files\WindowsApps\Other.App_1.0.0.0_x64__zpdnekdrzrea0\Spotify.exe", spotify));
        assert!(!same_program(r"C:\Windows\explorer.exe", spotify));
    }

    #[test]
    fn a_voice_step_is_ten_within_the_bounds() {
        assert_eq!((voice_step(95, true), voice_step(5, false), voice_step(42, true), voice_step(50, false)), (100, 0, 52, 40));
        assert_eq!((voice_step(100, true), voice_step(0, false)), (100, 0));
    }
}
