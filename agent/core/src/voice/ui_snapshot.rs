//! A snapshot of the interactive elements of the active window (T27.1). It is the only thing the screen guide may point at: the
//! model never names an element, it picks an `id` from this list (the `enum` of its JSON schema). Read through UI Automation on a
//! thread of its own with a short deadline; nothing is written to disk.

use std::time::{Duration, Instant};

use serde::Serialize;

/// Most elements in a snapshot.
pub const MAX_ELEMENTS: usize = 200;
/// Deepest level of the tree that is looked at (the window itself is level 0).
pub const MAX_DEPTH: usize = 12;
/// The whole snapshot is given up after this long.
pub const TIMEOUT: Duration = Duration::from_millis(300);
/// A name longer than this is cut (it only has to be recognised).
const MAX_NAME: usize = 100;

/// A rectangle on the screen in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// One node as the system reports it, before the rules below are applied.
#[derive(Debug, Clone, Default)]
pub struct RawNode {
    pub role: String,
    pub name: String,
    pub automation_id: String,
    pub rect: Rect,
    /// Not hidden and on the screen.
    pub visible: bool,
    pub enabled: bool,
    /// Something a person can press, type into or choose (a button, a field, a tab, a menu item...).
    pub interactive: bool,
    pub children: Vec<RawNode>,
}

/// An element of the snapshot; `id` is its number in this snapshot (from 1) and means nothing in another one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Element {
    pub id: u32,
    pub role: String,
    pub name: String,
    pub automation_id: String,
    pub rect: Rect,
    pub parent_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Default)]
pub struct Snapshot {
    pub elements: Vec<Element>,
    /// The list was cut by a limit or by the deadline.
    pub truncated: bool,
    /// Some elements are blocks of text seen in a picture of the window (T30.6), not parts UI Automation knows.
    pub text: bool,
}

impl Snapshot {
    /// The ids, for the `enum` of a schema.
    pub fn ids(&self) -> Vec<u32> {
        self.elements.iter().map(|e| e.id).collect()
    }

    pub fn get(&self, id: u32) -> Option<&Element> {
        self.elements.iter().find(|e| e.id == id)
    }
}

fn keeps(n: &RawNode) -> bool {
    n.interactive && n.visible && n.enabled && n.rect.width > 0 && n.rect.height > 0
}

fn cut(s: &str) -> String {
    s.trim().chars().take(MAX_NAME).collect()
}

/// Walks the tree depth first: hidden, disabled and empty elements are dropped, at most `MAX_ELEMENTS` are kept, nothing deeper than
/// `MAX_DEPTH` is looked at, and `expired` (the deadline) ends the walk. A hidden node hides its whole branch.
pub fn build(root: &RawNode, expired: &dyn Fn() -> bool) -> Snapshot {
    let mut out = Snapshot::default();
    walk(root, 0, "", expired, &mut out);
    out
}

fn walk(n: &RawNode, depth: usize, parent: &str, expired: &dyn Fn() -> bool, out: &mut Snapshot) {
    if out.truncated {
        return;
    }
    if expired() {
        out.truncated = true;
        return;
    }
    if !n.visible {
        return;
    }
    if keeps(n) {
        if out.elements.len() >= MAX_ELEMENTS {
            out.truncated = true;
            return;
        }
        out.elements.push(Element {
            id: out.elements.len() as u32 + 1,
            role: n.role.clone(),
            name: cut(&n.name),
            automation_id: cut(&n.automation_id),
            rect: n.rect,
            parent_name: cut(parent),
        });
    }
    if depth >= MAX_DEPTH {
        if !n.children.is_empty() {
            out.truncated = true;
        }
        return;
    }
    let own = if n.name.trim().is_empty() { parent } else { n.name.as_str() };
    for c in &n.children {
        walk(c, depth + 1, own, expired, out);
    }
}

/// The snapshot of the window that has the focus, or `None` (no window, not Windows, an error or the deadline before anything was read).
pub fn active_window() -> Option<Snapshot> {
    window(None)
}

/// The same, not repeated when it says little: for a caller that has already waited for the window.
pub(super) fn active_window_once() -> Option<Snapshot> {
    window_once(None)
}

/// T73.15: how long a window that says nothing yet is waited for before it is read once more.
const AGAIN: Duration = Duration::from_millis(800);

/// T73.15: the buttons of a title bar are there before anything of the window is.
fn title_bar_button(e: &Element) -> bool {
    const NAMES: &[&str] = &["minimize", "maximize", "restore", "close", "system", "свернуть", "развернуть", "восстановить", "свернуть в окно", "закрыть", "система", "жию", "жаю"];
    const IDS: &[&str] = &["minimize", "maximize", "restore", "close", "minimize-restore", "maximize-restore"];
    matches!(e.role.as_str(), "button" | "menuitem" | "splitbutton") && (NAMES.contains(&e.name.to_lowercase().as_str()) || IDS.contains(&e.automation_id.to_lowercase().as_str()))
}

/// Fewer than three elements besides the title bar: the window is not read yet.
fn says_enough<'a>(elements: impl Iterator<Item = &'a Element>) -> bool {
    elements.filter(|e| !title_bar_button(e)).take(super::ocr::FEW).count() == super::ocr::FEW
}

fn twice<T>(read: impl Fn() -> Option<T>, enough: impl Fn(&T) -> bool, wait: Duration) -> Option<T> {
    let first = read();
    if first.as_ref().is_some_and(&enough) {
        return first;
    }
    std::thread::sleep(wait);
    read().or(first)
}

/// T73.15: what two windows both tell of is told once.
fn once_each<T>(items: Vec<T>, element: impl Fn(&mut T) -> &mut Element) -> Vec<T> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for mut item in items {
        let e = element(&mut item);
        if seen.insert((e.role.clone(), e.name.clone(), e.automation_id.clone(), e.rect.x, e.rect.y, e.rect.width, e.rect.height)) {
            e.id = out.len() as u32 + 1;
            out.push(item);
        }
    }
    out
}

/// The snapshot of the window with this handle; `None` = the one that has the focus.
pub fn window(handle: Option<isize>) -> Option<Snapshot> {
    twice(|| window_once(handle), |s: &Snapshot| says_enough(s.elements.iter()), AGAIN)
}

fn window_once(handle: Option<isize>) -> Option<Snapshot> {
    let started = std::time::Instant::now();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(read_window(handle));
    });
    let out = rx.recv_timeout(TIMEOUT + Duration::from_millis(200)).ok().flatten();
    log_read("window", handle, out.as_ref().map(|s| s.elements.len()), started.elapsed());
    out
}

/// T73.24: how one reading of a window went: what was read for, the class of the window, how many elements and how long.
/// Never a name or a text.
fn log_read(what: &str, handle: Option<isize>, elements: Option<usize>, took: Duration) {
    if cfg!(test) {
        return;
    }
    let window = handle.unwrap_or_else(|| super::winops::foreground_handle() as isize);
    let elements = elements.map_or_else(|| "no answer".into(), |n| n.to_string());
    super::mic::log_line(&format!("read {what}: class={} elements={elements} in {} ms", super::target::window_class(window), took.as_millis()));
}

/// The name of a control type and whether a person can press it, type into it or choose it.
#[cfg(windows)]
fn role(control_type: i32) -> (&'static str, bool) {
    // UIA_*ControlTypeId: Button 50000, CheckBox 50002, ComboBox 50003, Edit 50004, Hyperlink 50005, ListItem 50007, MenuItem 50011,
    // RadioButton 50013, Slider 50015, Spinner 50016, SplitButton 50031, Tab 50018, TabItem 50019, TreeItem 50024, Document 50030.
    match control_type {
        50000 => ("button", true),
        50002 => ("checkbox", true),
        50003 => ("combobox", true),
        50004 => ("edit", true),
        50005 => ("link", true),
        50007 => ("listitem", true),
        50011 => ("menuitem", true),
        50013 => ("radiobutton", true),
        50015 => ("slider", true),
        50016 => ("spinner", true),
        50019 => ("tab", true),
        50024 => ("treeitem", true),
        50031 => ("splitbutton", true),
        50030 => ("document", false),
        _ => ("other", false),
    }
}

/// The name of a control type alone.
#[cfg(windows)]
pub(super) fn role_of(control_type: i32) -> &'static str {
    role(control_type).0
}

/// The control types `role` calls interactive.
#[cfg(windows)]
const PRESSABLE: &[i32] = &[50000, 50002, 50003, 50004, 50005, 50007, 50011, 50013, 50015, 50016, 50019, 50024, 50031];

/// How long one request for everything that can be pressed may take.
const PRESSABLE_TIMEOUT: Duration = Duration::from_millis(1500);

/// A provider-side filter avoids the depth and time limits of a full tree walk.
pub fn pressable() -> Option<Snapshot> {
    twice(|| filtered(false, PRESSABLE_TIMEOUT), |s: &Snapshot| says_enough(s.elements.iter()), AGAIN)
}

pub(super) fn send_buttons() -> Option<Snapshot> {
    send_buttons_until(&|| false)
}

fn send_buttons_until(halt: &dyn Fn() -> bool) -> Option<Snapshot> {
    send_read(front_is_web(), |wait| filtered_until(true, wait, halt))
}

/// T75.6: how long the one read of a window a web engine draws is waited for before a send.
const SLOW_WINDOW: Duration = Duration::from_secs(8);

/// Whether a web engine draws the window (WhatsApp for Windows, a browser): it builds its tree when it is asked and can
/// answer after several seconds.
#[cfg(windows)]
pub(super) fn front_is_web() -> bool {
    let front = super::winops::foreground_handle();
    let class = super::target::window_class(front as isize);
    class.starts_with("Chrome_WidgetWin") || class == "WinUIDesktopWin32WindowClass" || !super::webview::content_windows(front).is_empty()
}

#[cfg(not(windows))]
pub(super) fn front_is_web() -> bool {
    false
}

/// The reading a send depends on. A web window is asked once and waited for: a second request beside the first one only
/// makes both slower. Another window keeps the limits it had (T73.24); a quick answer is taken at once either way.
fn send_read<T>(web: bool, read: impl Fn(Duration) -> Option<T>) -> Option<T> {
    if web { read(SLOW_WINDOW) } else { patient(read) }
}

/// The limit of the reading of the chat: the same as that of the Send button.
pub(super) fn chat_wait(web: bool) -> Duration {
    if web { SLOW_WINDOW } else { EVERYTHING_TIMEOUT }
}

/// The answer of `job`, run on a thread of its own, or `None` when it takes longer than `limit`.
pub(super) fn within<T: Send + 'static>(limit: Duration, job: impl FnOnce() -> Option<T> + Send + 'static) -> Option<T> {
    within_unless(limit, &|| false, job)
}

/// How often a reading that is waited for asks whether it is still wanted.
const LOOK_UP: Duration = Duration::from_millis(50);

/// T75.8: the same, given up as soon as `halt` says so. The reading ends by itself on its own thread and is dropped.
pub(super) fn within_unless<T: Send + 'static>(limit: Duration, halt: &dyn Fn() -> bool, job: impl FnOnce() -> Option<T> + Send + 'static) -> Option<T> {
    if halt() {
        return None;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(job());
    });
    let until = std::time::Instant::now() + limit;
    loop {
        let left = until.saturating_duration_since(std::time::Instant::now());
        match rx.recv_timeout(left.min(LOOK_UP)) {
            Ok(out) => return out,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) if !left.is_zero() && !halt() => {}
            Err(_) => return None,
        }
    }
}

/// T75.6: after the "yes" the button that was found is looked at where it stands, not searched for in the whole window.
/// Something else at that place: the window is searched as before. No answer in time: nothing more is asked of it.
pub(super) fn send_button_at(at: Rect) -> Option<Snapshot> {
    send_button_at_until(at, &|| false)
}

pub(super) fn send_button_at_until(at: Rect, halt: &dyn Fn() -> bool) -> Option<Snapshot> {
    let started = std::time::Instant::now();
    let there = within_unless(chat_wait(front_is_web()), halt, move || button_at(at));
    log_read("send at place", None, there.as_ref().map(|s| s.elements.len()), started.elapsed());
    match there? {
        found if !found.elements.is_empty() => Some(found),
        _ => send_buttons_until(halt),
    }
}

#[cfg(not(windows))]
fn button_at(_: Rect) -> Option<Snapshot> {
    None
}

/// The Send button that stands exactly at `at`: an empty snapshot when something else is there.
#[cfg(windows)]
fn button_at(at: Rect) -> Option<Snapshot> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation};

    // SAFETY: COM on a thread of its own; every COM object is dropped inside `look` before `CoUninitialize`.
    unsafe {
        let initialised = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let look = || -> Option<Snapshot> {
            let automation: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
            let walker = automation.ControlViewWalker().ok()?;
            let mut next = automation.ElementFromPoint(POINT { x: at.x + at.width / 2, y: at.y + at.height / 2 }).ok();
            let mut out = Snapshot::default();
            // The point may hit the picture or the text inside the button.
            for _ in 0..5 {
                let Some(e) = next else { break };
                let name = cut(&e.CurrentName().map(|s| s.to_string()).unwrap_or_default());
                let here = e.CurrentBoundingRectangle().is_ok_and(|r| Rect { x: r.left, y: r.top, width: r.right - r.left, height: r.bottom - r.top } == at);
                if here && e.CurrentControlType().is_ok_and(|t| t.0 == 50000) && e.CurrentIsEnabled().is_ok_and(|b| b.as_bool()) && super::screenhelp::is_send(&name) {
                    out.elements.push(Element { id: 1, role: role(50000).0.to_string(), name, automation_id: e.CurrentAutomationId().map(|s| s.to_string()).unwrap_or_default(), rect: at, parent_name: String::new() });
                    break;
                }
                next = walker.GetParentElement(&e).ok();
            }
            Some(out)
        };
        let out = look();
        if initialised {
            CoUninitialize();
        }
        out
    }
}

/// T73.24: a window of Chromium (WhatsApp) builds its tree when it is first asked for it and may answer too late: it is
/// asked once more, with more time. "No Send button here" is an answer and is not asked again.
fn patient<T>(read: impl Fn(Duration) -> Option<T>) -> Option<T> {
    read(PRESSABLE_TIMEOUT).or_else(|| read(EVERYTHING_TIMEOUT))
}

fn filtered(send_only: bool, wait: Duration) -> Option<Snapshot> {
    filtered_until(send_only, wait, &|| false)
}

fn filtered_until(send_only: bool, wait: Duration, halt: &dyn Fn() -> bool) -> Option<Snapshot> {
    let started = std::time::Instant::now();
    let out = within_unless(wait, halt, move || read_pressable(send_only));
    log_read(if send_only { "send" } else { "press" }, None, out.as_ref().map(|s| s.elements.len()), started.elapsed());
    out
}

#[cfg(not(windows))]
fn read_pressable(_: bool) -> Option<Snapshot> {
    None
}

#[cfg(windows)]
fn read_pressable(send_only: bool) -> Option<Snapshot> {
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationCondition, TreeScope_Descendants, UIA_AutomationIdPropertyId, UIA_BoundingRectanglePropertyId,
        UIA_ControlTypePropertyId, UIA_IsEnabledPropertyId, UIA_IsOffscreenPropertyId, UIA_NamePropertyId,
    };
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

    // SAFETY: COM on a thread of its own; every COM object is dropped inside `read` before `CoUninitialize`.
    unsafe {
        let initialised = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let read = || -> Option<Snapshot> {
            let hwnd = GetForegroundWindow();
            if hwnd.is_invalid() {
                return None;
            }
            let automation: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
            let mut kinds: Option<IUIAutomationCondition> = None;
            for kind in if send_only { &[50000][..] } else { PRESSABLE } {
                let one = automation.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(*kind)).ok()?;
                kinds = Some(match kinds {
                    None => one,
                    Some(others) => automation.CreateOrCondition(&others, &one).ok()?,
                });
            }
            let seen = automation.CreatePropertyCondition(UIA_IsOffscreenPropertyId, &VARIANT::from(false)).ok()?;
            let enabled = automation.CreatePropertyCondition(UIA_IsEnabledPropertyId, &VARIANT::from(true)).ok()?;
            let wanted = automation.CreateAndCondition(&automation.CreateAndCondition(&kinds?, &seen).ok()?, &enabled).ok()?;
            // Filter before retrieving properties. Chat text and unrelated button labels stay in the provider.
            let wanted = if send_only {
                let mut labels: Option<IUIAutomationCondition> = None;
                for label in super::screenhelp::SEND_LABELS {
                    let value = VARIANT::from(windows::core::BSTR::from(*label));
                    let name = automation.CreatePropertyCondition(UIA_NamePropertyId, &value).ok()?;
                    labels = Some(match labels {
                        None => name,
                        Some(other) => automation.CreateOrCondition(&other, &name).ok()?,
                    });
                }
                automation.CreateAndCondition(&wanted, &labels?).ok()?
            } else {
                wanted
            };
            let cache = automation.CreateCacheRequest().ok()?;
            for property in [UIA_NamePropertyId, UIA_AutomationIdPropertyId, UIA_ControlTypePropertyId, UIA_BoundingRectanglePropertyId] {
                cache.AddProperty(property).ok()?;
            }
            let mut found_in = Vec::new();
            // T75.6: which of the windows is the slow one is in the log: only numbers, no name and no text.
            let mut took = Vec::new();
            for root in roots(&automation, hwnd)? {
                let began = std::time::Instant::now();
                found_in.push(root.FindAllBuildCache(TreeScope_Descendants, &wanted, &cache).ok()?);
                took.push(began.elapsed().as_millis().to_string());
            }
            if send_only && !cfg!(test) {
                super::mic::log_line(&format!("read send: window by window {} ms", took.join(" + ")));
            }
            let mut out = Snapshot::default();
            for (found, i) in found_in.iter().flat_map(|f| (0..f.Length().unwrap_or(0)).map(move |i| (f, i))) {
                let Ok(e) = found.GetElement(i) else { continue };
                let r = e.CachedBoundingRectangle().unwrap_or_default();
                let rect = Rect { x: r.left, y: r.top, width: r.right - r.left, height: r.bottom - r.top };
                if rect.width <= 0 || rect.height <= 0 {
                    continue;
                }
                out.elements.push(Element {
                    id: out.elements.len() as u32 + 1,
                    role: role(e.CachedControlType().map(|t| t.0).unwrap_or(0)).0.to_string(),
                    name: cut(&e.CachedName().map(|s| s.to_string()).unwrap_or_default()),
                    // Not cut: the ids of Telegram are long paths that differ only at the end.
                    automation_id: e.CachedAutomationId().map(|s| s.to_string()).unwrap_or_default(),
                    rect,
                    parent_name: String::new(),
                });
            }
            out.elements = once_each(out.elements, |e| e);
            Some(out)
        };
        let out = read();
        if initialised {
            CoUninitialize();
        }
        out
    }
}

/// T73.15: what is read of the window in front: itself, and the windows that hold its content.
#[cfg(windows)]
pub(super) fn roots(
    automation: &windows::Win32::UI::Accessibility::IUIAutomation,
    front: windows::Win32::Foundation::HWND,
) -> Option<Vec<windows::Win32::UI::Accessibility::IUIAutomationElement>> {
    use windows::Win32::Foundation::HWND;
    // SAFETY: COM calls on the thread that initialised COM.
    let mut out = vec![unsafe { automation.ElementFromHandle(front) }.ok()?];
    for handle in super::webview::content_windows(front.0 as usize as u64) {
        // A window that closed meanwhile is left out.
        out.extend(unsafe { automation.ElementFromHandle(HWND(handle as usize as *mut core::ffi::c_void)) }.ok());
    }
    Some(out)
}

/// T73.16: the chats of the list of the messenger in front: the name of each alone, and where to press it. WhatsApp: a
/// data item of the grid, whose first text is the name; Telegram: an item of the list of dialogs with a part "name".
pub fn chat_rows() -> Vec<super::chats::Row> {
    chats_read(None).0
}

/// T73.16: the search box of the list of chats (`search`), else the message field: the lowest field that searches nothing.
pub fn chat_field(search: bool) -> Option<Rect> {
    chats_read(Some(search)).1
}

fn chats_read(field: Option<bool>) -> (Vec<super::chats::Row>, Option<Rect>) {
    within(EVERYTHING_TIMEOUT, move || Some(read_chats(field))).unwrap_or_default()
}

pub(super) fn chat_rows_until(halt: &dyn Fn() -> bool) -> Vec<super::chats::Row> {
    within_unless(EVERYTHING_TIMEOUT, halt, || Some(read_chats(None).0)).unwrap_or_default()
}

#[cfg(not(windows))]
fn read_chats(_: Option<bool>) -> (Vec<super::chats::Row>, Option<Rect>) {
    (Vec::new(), None)
}

#[cfg(windows)]
fn read_chats(field: Option<bool>) -> (Vec<super::chats::Row>, Option<Rect>) {
    use super::chats::Row;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, IUIAutomationElement, TreeScope_Descendants, UIA_ControlTypePropertyId, UIA_IsOffscreenPropertyId};
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    const EDIT: i32 = 50004;
    const LIST_ITEM: i32 = 50007;
    const TEXT: i32 = 50020;
    const DATA_GRID: i32 = 50028;
    const DATA_ITEM: i32 = 50029;

    fn rect_of(e: &IUIAutomationElement) -> Rect {
        // SAFETY: a COM call on the thread that initialised COM.
        let r = unsafe { e.CurrentBoundingRectangle() }.unwrap_or_default();
        Rect { x: r.left, y: r.top, width: r.right - r.left, height: r.bottom - r.top }
    }

    // SAFETY: COM on a thread of its own; every COM object is dropped inside `read` before `CoUninitialize`.
    unsafe {
        let initialised = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let read = || -> Option<(Vec<Row>, Option<Rect>)> {
            let automation: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
            let roots = roots(&automation, GetForegroundWindow())?;
            let shown = automation.CreatePropertyCondition(UIA_IsOffscreenPropertyId, &VARIANT::from(false)).ok()?;
            let all = |root: &IUIAutomationElement, kind: i32| -> Vec<IUIAutomationElement> {
                let Ok(of_kind) = automation.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(kind)) else { return Vec::new() };
                let Ok(wanted) = automation.CreateAndCondition(&of_kind, &shown) else { return Vec::new() };
                let Ok(found) = root.FindAll(TreeScope_Descendants, &wanted) else { return Vec::new() };
                (0..found.Length().unwrap_or(0)).filter_map(|i| found.GetElement(i).ok()).filter(|e| rect_of(e).width > 0 && rect_of(e).height > 0).collect()
            };
            let name = |e: &IUIAutomationElement| e.CurrentName().map(|s| s.to_string()).unwrap_or_default().trim().to_string();
            if let Some(search) = field {
                let edits: Vec<(String, Rect)> = roots.iter().flat_map(|r| all(r, EDIT)).map(|e| (name(&e).to_lowercase(), rect_of(&e))).collect();
                let searches = |n: &str| ["search", "поиск", "іздеу"].iter().any(|w| n.contains(w));
                let found = if search {
                    edits.iter().filter(|e| searches(&e.0)).min_by_key(|e| (e.1.y, e.1.x))
                } else {
                    edits.iter().filter(|e| !searches(&e.0)).max_by_key(|e| e.1.y)
                };
                return Some((Vec::new(), found.map(|e| e.1)));
            }
            let mut rows: Vec<Row> = Vec::new();
            let mut add = |title: String, rect: Rect| {
                if !title.is_empty() && !rows.iter().any(|r| r.rect.y == rect.y) {
                    rows.push(Row { title, rect });
                }
            };
            for root in &roots {
                // Telegram.
                for item in all(root, LIST_ITEM) {
                    let dialog = item.CurrentClassName().is_ok_and(|c| c.to_string().contains("Dialogs")) || item.CurrentAutomationId().is_ok_and(|c| c.to_string().contains("Dialogs"));
                    if dialog {
                        let title = all(&item, DATA_ITEM).into_iter().find(|d| d.CurrentAutomationId().is_ok_and(|i| i.to_string() == "name")).map(|d| name(&d));
                        add(title.unwrap_or_default(), rect_of(&item));
                    }
                }
                // WhatsApp: the rows of the grid; what lies inside a row has the same place or is lower than a row.
                for grid in all(root, DATA_GRID) {
                    for row in all(&grid, DATA_ITEM) {
                        let at = rect_of(&row);
                        if at.height >= 60 {
                            let title = all(&row, TEXT).first().map(&name).unwrap_or_default();
                            add(title, at);
                        }
                    }
                }
            }
            Some((rows, None))
        };
        let out = read().unwrap_or_default();
        if initialised {
            CoUninitialize();
        }
        out
    }
}

/// Words of a field that takes a password, in the languages of Aisana and a few near ones.
const PASSWORD_WORDS: &[&str] = &[
    "password", "passwd", "passcode", "passphrase", "pwd", "pin code", "pin-code", "пароль", "пин-код", "пин код", "құпия сөз", "құпиясөз", "passwort", "kennwort",
    "mot de passe", "contraseña", "senha", "palavra-passe", "密码", "密碼", "パスワード", "暗証番号", "كلمة المرور", "كلمة السر", "पासवर्ड", "şifre", "parola", "hasło",
    "wachtwoord", "비밀번호",
];
/// Words of the button or box that shows and hides it.
const SHOW_WORDS: &[&str] = &[
    "show", "hide", "reveal", "toggle", "visib", "показ", "скры", "отобра", "көрсет", "жасыр", "anzeigen", "einblenden", "verbergen", "afficher", "masquer", "mostrar",
    "ocultar", "exibir", "göster", "gizle", "显示", "顯示", "隐藏", "隱藏", "表示", "إظهار", "إخفاء", "عرض", "दिखा", "छिपा", "보기", "숨기",
];

/// T80.7: a field that takes a password, or what shows one. Windows says which field is a password only while it is
/// hidden, so its words count too.
pub fn is_secret(role: &str, name: &str, automation_id: &str) -> bool {
    let text = format!("{name} {automation_id}").to_lowercase();
    let says = |words: &[&str]| words.iter().any(|w| text.contains(w));
    match role {
        "edit" | "combobox" => says(PASSWORD_WORDS),
        // A "Forgot password?" or "Change password" button is on pages without such a field.
        "button" | "splitbutton" | "checkbox" => says(PASSWORD_WORDS) && says(SHOW_WORDS),
        _ => false,
    }
}

/// T80.15: what the fields and buttons of a window say of a password; `None`: it cannot be told, as for a browser whose
/// page told nothing (`page`: a document was among what was found).
pub fn password_verdict(browser: bool, told: usize, page: bool, secret: bool) -> Option<bool> {
    (secret || !browser || told > 0 && page).then_some(secret)
}

/// T80.7: every field and button of the active window is asked whether it is a password, without the limit of
/// `everything`; `None`: it cannot be told.
pub fn secret_field() -> Option<bool> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(read_secret_field());
    });
    rx.recv_timeout(EVERYTHING_TIMEOUT).ok().flatten()
}

#[cfg(not(windows))]
fn read_secret_field() -> Option<bool> {
    None
}

#[cfg(windows)]
fn read_secret_field() -> Option<bool> {
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationCondition, TreeScope_Descendants, UIA_AutomationIdPropertyId, UIA_ControlTypePropertyId,
        UIA_IsOffscreenPropertyId, UIA_IsPasswordPropertyId, UIA_NamePropertyId,
    };
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    // Button, CheckBox, ComboBox, Edit, SplitButton; and a Document, which only says that a page was told.
    const KINDS: [i32; 6] = [50000, 50002, 50003, 50004, 50031, 50030];

    // SAFETY: COM on this thread; every object is dropped inside `look` before `CoUninitialize`.
    unsafe {
        let initialised = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let look = || -> Option<bool> {
            let hwnd = GetForegroundWindow();
            if hwnd.is_invalid() {
                return None;
            }
            let automation: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
            let mut wanted: IUIAutomationCondition = automation.CreatePropertyCondition(UIA_IsPasswordPropertyId, &VARIANT::from(true)).ok()?;
            for kind in KINDS {
                let one = automation.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(kind)).ok()?;
                wanted = automation.CreateOrCondition(&wanted, &one).ok()?;
            }
            let seen = automation.CreatePropertyCondition(UIA_IsOffscreenPropertyId, &VARIANT::from(false)).ok()?;
            let wanted = automation.CreateAndCondition(&wanted, &seen).ok()?;
            let cache = automation.CreateCacheRequest().ok()?;
            for property in [UIA_NamePropertyId, UIA_AutomationIdPropertyId, UIA_ControlTypePropertyId, UIA_IsPasswordPropertyId] {
                cache.AddProperty(property).ok()?;
            }
            let browser = super::shellguard::BROWSERS.contains(&crate::collectors::focus::foreground_app().unwrap_or_default().to_lowercase().as_str());
            let (mut told, mut page) = (0usize, false);
            for root in roots(&automation, hwnd)? {
                let found = root.FindAllBuildCache(TreeScope_Descendants, &wanted, &cache).ok()?;
                for i in 0..found.Length().ok()? {
                    let e = found.GetElement(i).ok()?;
                    let text = |s: windows::core::Result<windows::core::BSTR>| s.map(|s| s.to_string()).unwrap_or_default();
                    let kind = e.CachedControlType().map_or(0, |t| t.0);
                    if kind == 50030 {
                        page = true;
                        continue;
                    }
                    told += 1;
                    // Not told: it counts as a password.
                    if e.CachedIsPassword().map_or(true, |p| p.as_bool()) || is_secret(role_of(kind), &text(e.CachedName()), &text(e.CachedAutomationId())) {
                        return password_verdict(browser, told, page, true);
                    }
                }
            }
            password_verdict(browser, told, page, false)
        };
        let out = look();
        if initialised {
            CoUninitialize();
        }
        out
    }
}

/// How long the reading for an agent may take (T73.1): it also asks for texts and values.
const EVERYTHING_TIMEOUT: Duration = Duration::from_millis(3000);
/// A value longer than this is cut.
#[cfg(windows)]
const MAX_VALUE: usize = 1000;

/// T73.1: what an agent is told of the active window: what can be pressed, texts and documents, in the order of the window, with the
/// values of the fields. The value of a password field is never asked for. One more than `MAX_READ` says that there was more.
pub fn everything() -> Option<Vec<super::screenagent::Seen>> {
    twice(everything_once, |s: &Vec<super::screenagent::Seen>| says_enough(s.iter().map(|s| &s.element)), AGAIN)
}

fn everything_once() -> Option<Vec<super::screenagent::Seen>> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(read_everything());
    });
    rx.recv_timeout(EVERYTHING_TIMEOUT).ok().flatten().filter(|s| !s.is_empty())
}

#[cfg(not(windows))]
fn read_everything() -> Option<Vec<super::screenagent::Seen>> {
    None
}

#[cfg(windows)]
fn read_everything() -> Option<Vec<super::screenagent::Seen>> {
    use super::screenagent::{Seen, MAX_READ};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationCondition, IUIAutomationElement, IUIAutomationTextPattern, IUIAutomationValuePattern, TreeScope_Descendants,
        UIA_AutomationIdPropertyId, UIA_BoundingRectanglePropertyId, UIA_ControlTypePropertyId, UIA_IsEnabledPropertyId, UIA_IsOffscreenPropertyId,
        UIA_IsPasswordPropertyId, UIA_NamePropertyId, UIA_TextPatternId, UIA_ValuePatternId, IUIAutomationSelectionItemPattern, IUIAutomationTogglePattern,
        UIA_SelectionItemPatternId, UIA_TogglePatternId,
    };
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    const TEXT: i32 = 50020;
    const DOCUMENT: i32 = 50030;

    /// The text of a field or a document that holds no password.
    fn value(e: &IUIAutomationElement) -> Option<String> {
        // SAFETY: COM calls on the thread that initialised COM; the objects are local.
        unsafe {
            let of_value = || e.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId).ok()?.CurrentValue().ok().map(|v| v.to_string());
            let of_text = || e.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId).ok()?.DocumentRange().ok()?.GetText(MAX_VALUE as i32).ok().map(|v| v.to_string());
            Some(of_value().filter(|v| !v.is_empty()).or_else(of_text)?.chars().take(MAX_VALUE).collect())
        }
    }

    /// Whether a check box or a radio button is set: "on" or "off".
    fn state(e: &IUIAutomationElement) -> Option<String> {
        // SAFETY: as above.
        unsafe {
            let toggled = || Some(e.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId).ok()?.CurrentToggleState().ok()?.0 == 1);
            let chosen = || Some(e.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId).ok()?.CurrentIsSelected().ok()?.as_bool());
            toggled().or_else(chosen).map(|on| if on { "on" } else { "off" }.to_string())
        }
    }

    // SAFETY: COM on a thread of its own; every COM object is dropped inside `read` before `CoUninitialize`.
    unsafe {
        let initialised = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let read = || -> Option<Vec<Seen>> {
            let hwnd = GetForegroundWindow();
            if hwnd.is_invalid() {
                return None;
            }
            let automation: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
            let mut kinds: Option<IUIAutomationCondition> = None;
            for kind in PRESSABLE.iter().chain(&[TEXT, DOCUMENT]) {
                let one = automation.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(*kind)).ok()?;
                kinds = Some(match kinds {
                    None => one,
                    Some(others) => automation.CreateOrCondition(&others, &one).ok()?,
                });
            }
            let seen = automation.CreatePropertyCondition(UIA_IsOffscreenPropertyId, &VARIANT::from(false)).ok()?;
            let wanted = automation.CreateAndCondition(&kinds?, &seen).ok()?;
            let cache = automation.CreateCacheRequest().ok()?;
            for property in [UIA_NamePropertyId, UIA_AutomationIdPropertyId, UIA_ControlTypePropertyId, UIA_BoundingRectanglePropertyId, UIA_IsEnabledPropertyId, UIA_IsPasswordPropertyId] {
                cache.AddProperty(property).ok()?;
            }
            let mut all: Vec<IUIAutomationElement> = Vec::new();
            for root in roots(&automation, hwnd)? {
                let found = root.FindAllBuildCache(TreeScope_Descendants, &wanted, &cache).ok()?;
                all.extend((0..found.Length().ok()?).filter_map(|i| found.GetElement(i).ok()));
            }
            // What can be used goes first when there is too much; the texts fill what is left.
            let usable = all.iter().filter(|e| e.CachedControlType().map_or(0, |t| t.0) != TEXT).count();
            let mut texts = (MAX_READ + 1).saturating_sub(usable);
            let mut out: Vec<Seen> = Vec::new();
            for e in all {
                if out.len() > MAX_READ {
                    break;
                }
                let kind = e.CachedControlType().map_or(0, |t| t.0);
                let name = cut(&e.CachedName().map(|s| s.to_string()).unwrap_or_default());
                let r = e.CachedBoundingRectangle().unwrap_or_default();
                let rect = Rect { x: r.left, y: r.top, width: r.right - r.left, height: r.bottom - r.top };
                if rect.width <= 0 || rect.height <= 0 {
                    continue;
                }
                if kind == TEXT {
                    if name.is_empty() || texts == 0 {
                        continue;
                    }
                    texts -= 1;
                }
                // Not told: it counts as a password.
                let password = e.CachedIsPassword().map_or(true, |p| p.as_bool());
                out.push(Seen {
                    element: Element {
                        id: out.len() as u32 + 1,
                        role: if kind == TEXT { "text" } else { role(kind).0 }.to_string(),
                        name,
                        automation_id: e.CachedAutomationId().map(|s| s.to_string()).unwrap_or_default(),
                        rect,
                        parent_name: String::new(),
                    },
                    // An edit, a combo box or a document; a check box and a radio button say whether they are set.
                    value: match kind {
                        50004 | 50003 | DOCUMENT if !password => value(&e),
                        50002 | 50013 => state(&e),
                        _ => None,
                    },
                    enabled: e.CachedIsEnabled().is_ok_and(|b| b.as_bool()),
                    password,
                });
            }
            Some(once_each(out, |s| &mut s.element))
        };
        let out = read();
        if initialised {
            CoUninitialize();
        }
        out
    }
}

/// T80.8 p.10: `None` when the element at this point belongs to a page (a document is above it); else where the window or
/// panel of the browser that holds it lies. When that cannot be told in time, the point itself: nothing is closed blind.
pub fn own_window_at(x: i32, y: i32) -> Option<Rect> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(read_own_window_at(x, y));
    });
    rx.recv_timeout(Duration::from_millis(1000)).unwrap_or(Some(Rect { x, y, width: 1, height: 1 }))
}

#[cfg(not(windows))]
fn read_own_window_at(_: i32, _: i32) -> Option<Rect> {
    None
}

#[cfg(windows)]
fn read_own_window_at(x: i32, y: i32) -> Option<Rect> {
    use windows::Win32::Foundation::{POINT, RECT};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation};
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowRect};
    const DOCUMENT: i32 = 50030;
    const WINDOW: i32 = 50032;
    const PANE: i32 = 50033;
    // SAFETY: COM on a thread of its own; every COM object is dropped inside `read` before `CoUninitialize`.
    unsafe {
        let initialised = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let read = || -> Option<Option<Rect>> {
            let automation: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
            let walker = automation.ControlViewWalker().ok()?;
            let mut at = automation.ElementFromPoint(POINT { x, y }).ok()?;
            let mut front = RECT::default();
            GetWindowRect(GetForegroundWindow(), &mut front).ok()?;
            let mut holder = None;
            for _ in 0..40 {
                let kind = at.CurrentControlType().ok()?.0;
                if kind == DOCUMENT {
                    return Some(None);
                }
                if holder.is_none() && (kind == WINDOW || kind == PANE) {
                    let r = at.CurrentBoundingRectangle().ok()?;
                    // The whole browser is no popup: it would "cover" every field of the page.
                    let whole = (r.right - r.left) * 10 >= (front.right - front.left) * 9 && (r.bottom - r.top) * 10 >= (front.bottom - front.top) * 9;
                    if !whole {
                        holder = Some(Rect { x: r.left, y: r.top, width: r.right - r.left, height: r.bottom - r.top });
                    }
                }
                let Ok(parent) = walker.GetParentElement(&at) else { break };
                at = parent;
            }
            Some(Some(holder.unwrap_or(Rect { x, y, width: 1, height: 1 })))
        };
        let out = read().unwrap_or(Some(Rect { x, y, width: 1, height: 1 }));
        if initialised {
            CoUninitialize();
        }
        out
    }
}

/// T73.1: what a press at this point of the screen lands on: the nearest thing around it that can be pressed, else what is there.
pub fn element_at(x: i32, y: i32) -> Option<Element> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(read_element_at(x, y));
    });
    rx.recv_timeout(Duration::from_millis(1000)).ok().flatten()
}

#[cfg(not(windows))]
fn read_element_at(_: i32, _: i32) -> Option<Element> {
    None
}

#[cfg(windows)]
fn read_element_at(x: i32, y: i32) -> Option<Element> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, IUIAutomationElement};
    // SAFETY: COM on a thread of its own; every COM object is dropped inside `read` before `CoUninitialize`.
    unsafe {
        let initialised = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let read = || -> Option<Element> {
            let automation: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
            let walker = automation.ControlViewWalker().ok()?;
            let there = automation.ElementFromPoint(POINT { x, y }).ok()?;
            let kind = |e: &IUIAutomationElement| role(e.CurrentControlType().map_or(0, |t| t.0));
            let mut at = there.clone();
            for _ in 0..6 {
                if kind(&at).1 {
                    break;
                }
                let Ok(parent) = walker.GetParentElement(&at) else { break };
                at = parent;
            }
            let e = if kind(&at).1 { at } else { there };
            let r = e.CurrentBoundingRectangle().unwrap_or_default();
            Some(Element {
                id: 0,
                role: kind(&e).0.to_string(),
                name: cut(&e.CurrentName().map(|s| s.to_string()).unwrap_or_default()),
                automation_id: e.CurrentAutomationId().map(|s| s.to_string()).unwrap_or_default(),
                rect: Rect { x: r.left, y: r.top, width: r.right - r.left, height: r.bottom - r.top },
                parent_name: String::new(),
            })
        };
        let out = read();
        if initialised {
            CoUninitialize();
        }
        out
    }
}
#[cfg(windows)]
fn read_window(handle: Option<isize>) -> Option<Snapshot> {
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationTreeWalker};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

    fn node(walker: &IUIAutomationTreeWalker, el: &IUIAutomationElement, depth: usize, started: Instant, budget: &mut usize) -> RawNode {
        // SAFETY: COM calls on the thread that initialised COM; the objects are local to this walk.
        unsafe {
            let (role, interactive) = role(el.CurrentControlType().map(|t| t.0).unwrap_or(0));
            let r = el.CurrentBoundingRectangle().unwrap_or_default();
            let mut n = RawNode {
                role: role.to_string(),
                name: el.CurrentName().map(|s| s.to_string()).unwrap_or_default(),
                automation_id: el.CurrentAutomationId().map(|s| s.to_string()).unwrap_or_default(),
                rect: Rect { x: r.left, y: r.top, width: r.right - r.left, height: r.bottom - r.top },
                visible: !el.CurrentIsOffscreen().map(|b| b.as_bool()).unwrap_or(false),
                enabled: el.CurrentIsEnabled().map(|b| b.as_bool()).unwrap_or(true),
                interactive,
                children: Vec::new(),
            };
            if depth >= MAX_DEPTH || !n.visible || started.elapsed() > TIMEOUT || *budget == 0 {
                return n;
            }
            let mut child = walker.GetFirstChildElement(el).ok();
            while let Some(c) = child {
                if started.elapsed() > TIMEOUT || *budget == 0 {
                    break;
                }
                *budget -= 1;
                n.children.push(node(walker, &c, depth + 1, started, budget));
                child = walker.GetNextSiblingElement(&c).ok();
            }
            n
        }
    }

    // SAFETY: COM on a thread of its own; every COM object is dropped inside `read` before `CoUninitialize`.
    unsafe {
        let initialised = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let read = || -> Option<Snapshot> {
            let hwnd = handle.map_or_else(|| GetForegroundWindow(), |h| HWND(h as *mut core::ffi::c_void));
            if hwnd.is_invalid() {
                return None;
            }
            let automation: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
            let root = automation.ElementFromHandle(hwnd).ok()?;
            let walker = automation.ControlViewWalker().ok()?;
            let started = Instant::now();
            let mut budget = MAX_ELEMENTS * 8;
            let mut tree = node(&walker, &root, 0, started, &mut budget);
            // T73.15: the content that lies over the frame in a window of its own.
            for other in roots(&automation, hwnd)?.iter().skip(1) {
                tree.children.push(node(&walker, other, 1, started, &mut budget));
            }
            // The walk stops at the deadline by itself; what it read is kept (it used to be thrown away whole).
            let late = started.elapsed() > TIMEOUT || budget == 0;
            let mut snapshot = build(&tree, &|| false);
            snapshot.truncated |= late;
            Some(snapshot)
        };
        let out = read();
        if initialised {
            CoUninitialize();
        }
        out
    }
}

#[cfg(not(windows))]
fn read_window(_: Option<isize>) -> Option<Snapshot> {
    None
}

/// What became of the text of the field with the focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cleared {
    /// All of it is selected: what is typed or deleted next takes its place.
    Selected,
    /// It could not be selected, so it was set to nothing.
    Emptied,
    /// Neither: the keys are left to do it.
    No,
}

/// T80.8 p.12: for a field where Ctrl+A does nothing: all of its text is selected through UI Automation, or, where that
/// cannot be seen to work, the field is given an empty value.
#[cfg(not(windows))]
pub fn select_all(_: &dyn Fn() -> Result<(), String>) -> Result<Cleared, String> {
    Ok(Cleared::No)
}

#[cfg(windows)]
pub fn select_all(gate: &dyn Fn() -> Result<(), String>) -> Result<Cleared, String> {
    use windows::core::BSTR;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, IUIAutomationTextPattern, IUIAutomationValuePattern, UIA_TextPatternId, UIA_ValuePatternId};
    // SAFETY: COM on this thread; every COM object is dropped inside `run` before `CoUninitialize`.
    unsafe {
        let initialised = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let run = || -> Result<Cleared, String> {
            let found = || {
                let automation: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
                let field = automation.GetFocusedElement().ok()?;
                (!field.CurrentIsPassword().ok()?.as_bool()).then_some(field)
            };
            let Some(field) = found() else { return Ok(Cleared::No) };
            if let Ok(text) = field.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId) {
                if let Ok(all) = text.DocumentRange() {
                    gate()?;
                    if all.Select().is_ok() {
                        std::thread::sleep(Duration::from_millis(50));
                        let whole = all.GetText(-1).ok().map(|t| t.to_string());
                        let chosen = text.GetSelection().ok().and_then(|s| s.GetElement(0).ok()).and_then(|r| r.GetText(-1).ok()).map(|t| t.to_string());
                        if chosen.is_some() && chosen == whole {
                            return Ok(Cleared::Selected);
                        }
                    }
                }
            }
            if let Ok(value) = field.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) {
                if value.CurrentIsReadOnly().is_ok_and(|only| !only.as_bool()) {
                    gate()?;
                    if value.SetValue(&BSTR::new()).is_ok() {
                        std::thread::sleep(Duration::from_millis(50));
                        if value.CurrentValue().is_ok_and(|now| now.is_empty()) {
                            return Ok(Cleared::Emptied);
                        }
                    }
                }
            }
            Ok(Cleared::No)
        };
        let out = run();
        if initialised {
            CoUninitialize();
        }
        out
    }
}

/// A mouse click in the middle of `rect`; the cursor goes back to where it was.
pub fn click_centre(rect: Rect, gate: &dyn Fn() -> Result<(), String>) -> Result<String, String> {
    #[cfg(windows)]
    {
        press(Press::Left, (rect.x + rect.width / 2, rect.y + rect.height / 2), gate)?;
        Ok("Pressed".into())
    }
    #[cfg(not(windows))]
    {
        let _ = (rect, gate);
        Err("unsupported platform".into())
    }
}

/// One press of the mouse; the wheel with its turn.
#[cfg(windows)]
#[derive(Debug, Clone, Copy)]
enum Press {
    Left,
    Double,
    /// M50: the menu opens there, so the cursor stays.
    Right,
    Wheel(i32),
}

/// T73.19: a press is one call of Windows: the cursor goes to the place, the button or the wheel, and the cursor goes back
/// (after a right click it stays). Everything is read and made ready before `gate`, so that nothing is read and nothing
/// moves on its own between the last check and the press. A move with our mark is known to the watch of the person's input
/// in the order of the events (T73.13).
#[cfg(windows)]
fn press(what: Press, (x, y): (i32, i32), gate: &dyn Fn() -> Result<(), String>) -> Result<(), String> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::Input::KeyboardAndMouse::{MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL};
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

    super::inputwatch::before_ours();
    let mut before = POINT::default();
    // SAFETY: a plain query.
    let back = unsafe { GetCursorPos(&mut before) }.is_ok().then_some((before.x, before.y));
    let mut inputs = vec![move_to(x, y)];
    match what {
        Press::Left => inputs.extend([mouse(MOUSEEVENTF_LEFTDOWN, 0), mouse(MOUSEEVENTF_LEFTUP, 0)]),
        Press::Double => {
            for _ in 0..2 {
                inputs.extend([mouse(MOUSEEVENTF_LEFTDOWN, 0), mouse(MOUSEEVENTF_LEFTUP, 0)]);
            }
        }
        Press::Right => inputs.extend([mouse(MOUSEEVENTF_RIGHTDOWN, 0), mouse(MOUSEEVENTF_RIGHTUP, 0)]),
        Press::Wheel(turn) => inputs.push(mouse(MOUSEEVENTF_WHEEL, turn)),
    }
    if !matches!(what, Press::Right) {
        inputs.extend(back.map(|(x, y)| move_to(x, y)));
    }
    gate()?;
    // Not all taken: a window of an administrator came in front.
    if send(&inputs) {
        Ok(())
    } else {
        Err(super::permit::CHANGED.into())
    }
}

/// One event of the mouse with our mark, where the cursor is.
#[cfg(windows)]
fn mouse(flags: windows::Win32::UI::Input::KeyboardAndMouse::MOUSE_EVENT_FLAGS, data: i32) -> windows::Win32::UI::Input::KeyboardAndMouse::INPUT {
    use windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_0, INPUT_MOUSE, MOUSEINPUT};
    INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: data as u32, dwFlags: flags, time: 0, dwExtraInfo: OWN } } }
}

/// An absolute move of the mouse with our mark.
#[cfg(windows)]
fn move_to(x: i32, y: i32) -> windows::Win32::UI::Input::KeyboardAndMouse::INPUT {
    use windows::Win32::UI::Input::KeyboardAndMouse::{MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_MOVE, MOUSEEVENTF_VIRTUALDESK};
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN};
    let mut input = mouse(MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK, 0);
    // SAFETY: plain queries; the union holds the mouse member that was just written.
    unsafe {
        input.Anonymous.mi.dx = normalized(x, GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN));
        input.Anonymous.mi.dy = normalized(y, GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
    }
    input
}

/// All of `inputs` with one call; `false` when Windows did not take them all.
#[cfg(windows)]
fn send(inputs: &[windows::Win32::UI::Input::KeyboardAndMouse::INPUT]) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{SendInput, INPUT};
    #[cfg(test)]
    if tests::recorded(inputs) {
        return true;
    }
    // SAFETY: fully set INPUT structs and the size of one.
    unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) as usize == inputs.len() }
}

/// The place of pixel `v` of a desktop of `len` pixels from `from` on the scale of 0 to 65535 of an absolute move.
/// Windows cuts the fraction on the way back, so it is rounded up here.
#[cfg(windows)]
fn normalized(v: i32, from: i32, len: i32) -> i32 {
    let len = i64::from(len.max(1));
    ((i64::from(v - from).clamp(0, len - 1) * 65536 + len - 1) / len) as i32
}

#[cfg(windows)]
use super::inputwatch::OWN;

/// T76.4: what is said when a press that must not be made twice may or may not have been made.
pub(crate) const UNSURE_PRESS: &str = "I am not sure the button was pressed. Check the window";

/// T76.4: what finishes a click. `invoked`: `None` - the element cannot be invoked; `Some(false)` - the window answered
/// the `Invoke` with an error, which does not say that nothing was pressed. For a send, a payment or a delete the mouse
/// does not press then: it could be the second time.
#[cfg(windows)]
fn finish_click(invoked: Option<bool>, name: &str, mouse: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    match invoked {
        Some(true) => Ok(()),
        Some(false) if never_twice(name) => Err(UNSURE_PRESS.into()),
        _ => mouse(),
    }
}

#[cfg(windows)]
fn never_twice(name: &str) -> bool {
    let danger: Vec<&str> = super::screenhelp::all_danger_words().iter().map(String::as_str).collect();
    super::screenhelp::is_send(name) || super::screentask::pays(name) || super::screenhelp::is_dangerous(name, &danger)
}

/// Acts on the element at `rect` (T27.4): a click is the `Invoke` of the element when it has one, else a mouse click in the centre
/// of the rectangle; a scroll is the mouse wheel over it; closing a tab is Ctrl+W of the active program. Blocking, short.
/// T73.18: `gate` is asked right before the input, after everything that takes time.
pub fn perform(rect: Rect, action: super::screenhelp::UiAction, gate: &dyn Fn() -> Result<(), String>) -> Result<String, String> {
    #[cfg(windows)]
    {
        win_perform(rect, action, gate)
    }
    #[cfg(not(windows))]
    {
        let _ = (rect, action, gate);
        Err("unsupported platform".into())
    }
}

/// Names as they are compared: lower case, "ё" as "е", one space between words.
fn as_named(name: &str) -> String {
    name.to_lowercase().replace('ё', "е").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The option that is meant: the one of that name, else the only one that begins with it, else the only one that has it.
fn option_of(names: &[String], option: &str) -> Option<usize> {
    let wanted = as_named(option);
    let names: Vec<String> = names.iter().map(|n| as_named(n)).collect();
    let only = |fits: &dyn Fn(&str) -> bool| {
        let mut found = names.iter().enumerate().filter(|(_, n)| fits(n)).map(|(i, _)| i);
        found.next().filter(|_| found.next().is_none())
    };
    names.iter().position(|n| *n == wanted).or_else(|| only(&|n| n.starts_with(&wanted))).or_else(|| only(&|n| n.contains(&wanted))).filter(|_| !wanted.is_empty())
}

/// T80.8 p.4: chooses `option` in the drop-down list at `rect`: opens it, selects by name, closes it, and tells what the
/// list shows then. Through UI Automation (the list of a browser, of a program and of a script), by the keyboard when the
/// list did not take it. `open` is asked before it is opened, `pick` before each thing after that.
pub fn choose(rect: Rect, option: &str, open: &dyn Fn() -> Result<(), String>, pick: &dyn Fn() -> Result<(), String>) -> Result<String, String> {
    #[cfg(windows)]
    {
        win_choose(rect, option, open, pick)
    }
    #[cfg(not(windows))]
    {
        let _ = (rect, option, open, pick);
        Err("unsupported platform".into())
    }
}

#[cfg(windows)]
fn win_choose(rect: Rect, option: &str, open: &dyn Fn() -> Result<(), String>, pick: &dyn Fn() -> Result<(), String>) -> Result<String, String> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationExpandCollapsePattern, IUIAutomationInvokePattern, IUIAutomationScrollItemPattern,
        IUIAutomationSelectionItemPattern, IUIAutomationSelectionPattern, IUIAutomationValuePattern, TreeScope_Descendants, UIA_ControlTypePropertyId,
        UIA_ExpandCollapsePatternId, UIA_InvokePatternId, UIA_ScrollItemPatternId, UIA_SelectionItemPatternId, UIA_SelectionPatternId, UIA_ValuePatternId,
    };
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    const COMBOBOX: i32 = 50003;
    const LIST_ITEM: i32 = 50007;
    const MENU_ITEM: i32 = 50011;
    let pause = |ms| std::thread::sleep(Duration::from_millis(ms));
    let name_of = |e: &IUIAutomationElement| unsafe { e.CurrentName() }.map(|n| n.to_string()).unwrap_or_default().trim().to_string();

    // SAFETY: COM on this thread; every object is dropped inside `run` before `CoUninitialize`.
    unsafe {
        let initialised = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let run = || -> Result<String, String> {
            let automation: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).map_err(|e| e.to_string())?;
            let walker = automation.ControlViewWalker().map_err(|e| e.to_string())?;
            let at = automation.ElementFromPoint(POINT { x: rect.x + rect.width / 2, y: rect.y + rect.height / 2 }).map_err(|_| "there is no list at that place".to_string())?;
            let opens = |e: &IUIAutomationElement| e.CurrentControlType().is_ok_and(|t| t.0 == COMBOBOX) || e.GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId).is_ok();
            // The point may be on a text inside the field.
            let mut list = at.clone();
            for _ in 0..4 {
                if opens(&list) {
                    break;
                }
                let Ok(parent) = walker.GetParentElement(&list) else { break };
                list = parent;
            }
            if !opens(&list) {
                list = at;
            }
            // What the list says is chosen: its value, its selection, or, for a button that shows it, its name.
            let shown = || -> String {
                let value = list.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId).ok().and_then(|p| p.CurrentValue().ok()).map(|v| v.to_string()).filter(|v| !v.is_empty());
                let selected = || {
                    let all = list.GetCurrentPatternAs::<IUIAutomationSelectionPattern>(UIA_SelectionPatternId).ok()?.GetCurrentSelection().ok()?;
                    (all.Length().ok()? > 0).then(|| all.GetElement(0).ok()).flatten().map(|e| name_of(&e))
                };
                value.or_else(selected).unwrap_or_else(|| name_of(&list))
            };
            if as_named(&shown()) == as_named(option) {
                return Ok(shown());
            }
            let expand = list.GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId).ok();
            open()?;
            if expand.as_ref().is_none_or(|e| e.Expand().is_err()) {
                if let Ok(invoke) = list.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) {
                    let _ = invoke.Invoke();
                } else {
                    press(Press::Left, (rect.x + rect.width / 2, rect.y + rect.height / 2), open)?;
                }
            }
            pause(300);
            let items = |root: &IUIAutomationElement| -> Vec<IUIAutomationElement> {
                let kind = |id: i32| automation.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(id)).ok();
                let (Some(list), Some(menu)) = (kind(LIST_ITEM), kind(MENU_ITEM)) else { return Vec::new() };
                let Ok(either) = automation.CreateOrCondition(&list, &menu) else { return Vec::new() };
                let Ok(found) = root.FindAll(TreeScope_Descendants, &either) else { return Vec::new() };
                (0..found.Length().unwrap_or(0).min(500)).filter_map(|i| found.GetElement(i).ok()).collect()
            };
            // The options of a list of a program or a page are inside it; those of a script may lie beside it.
            let mut options = items(&list);
            let mut names: Vec<String> = options.iter().map(name_of).collect();
            if option_of(&names, option).is_none() {
                for root in roots(&automation, GetForegroundWindow()).unwrap_or_default() {
                    options.extend(items(&root));
                }
                names = options.iter().map(name_of).collect();
            }
            let chosen = option_of(&names, option).map(|i| options[i].clone());
            if let Some(item) = &chosen {
                if let Ok(scroll) = item.GetCurrentPatternAs::<IUIAutomationScrollItemPattern>(UIA_ScrollItemPatternId) {
                    let _ = scroll.ScrollIntoView();
                }
                pick()?;
                let selected = item.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId).ok().is_some_and(|p| p.Select().is_ok());
                let invoked = item.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).ok().is_some_and(|p| p.Invoke().is_ok());
                if !selected && !invoked {
                    let r = item.CurrentBoundingRectangle().unwrap_or_default();
                    press(Press::Left, ((r.left + r.right) / 2, (r.top + r.bottom) / 2), pick)?;
                }
                pause(150);
            }
            if let Some(expand) = &expand {
                let _ = expand.Collapse();
            }
            pause(150);
            let mut now = shown();
            if chosen.is_some() && as_named(&now) != as_named(option) {
                // A list that does not take a selection takes the letters of the name while it has the focus.
                if list.SetFocus().is_ok() && automation.GetFocusedElement().ok().is_some_and(|f| automation.CompareElements(&f, &list).is_ok_and(|b| b.as_bool())) {
                    super::winops::type_text_checked(option, &|_| pick())?;
                    pause(300);
                    now = shown();
                }
            }
            if chosen.is_none() && as_named(&now) != as_named(option) {
                let mut have: Vec<&str> = names.iter().map(String::as_str).filter(|n| !n.is_empty()).collect();
                have.dedup();
                have.truncate(30);
                return Err(format!("no such option; the list has: {}", have.join(", ")));
            }
            Ok(now)
        };
        let out = run();
        if initialised {
            CoUninitialize();
        }
        out
    }
}

#[cfg(windows)]
fn win_perform(rect: Rect, action: super::screenhelp::UiAction, gate: &dyn Fn() -> Result<(), String>) -> Result<String, String> {
    use super::screenhelp::UiAction;
    use windows::Win32::Foundation::POINT;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern, UIA_InvokePatternId};
    use windows::Win32::UI::Input::KeyboardAndMouse::{keybd_event, KEYEVENTF_KEYUP, VK_CONTROL};

    let (cx, cy) = (rect.x + rect.width / 2, rect.y + rect.height / 2);
    super::inputwatch::before_ours();
    // SAFETY: plain input calls of this process; COM is initialised and released on this thread.
    unsafe {
        match action {
            UiAction::CloseTab => {
                gate()?;
                keybd_event(VK_CONTROL.0 as u8, 0, Default::default(), OWN);
                keybd_event(b'W', 0, Default::default(), OWN);
                keybd_event(b'W', 0, KEYEVENTF_KEYUP, OWN);
                keybd_event(VK_CONTROL.0 as u8, 0, KEYEVENTF_KEYUP, OWN);
                Ok("Tab closed".into())
            }
            UiAction::ScrollDown | UiAction::ScrollUp => {
                press(Press::Wheel(if action == UiAction::ScrollDown { -360 } else { 360 }), (cx, cy), gate)?;
                Ok("Scrolled".into())
            }
            UiAction::RightClick | UiAction::DoubleClick => {
                press(if action == UiAction::RightClick { Press::Right } else { Press::Double }, (cx, cy), gate)?;
                Ok("Pressed".into())
            }
            UiAction::Click => {
                let initialised = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
                // The element is found first: that takes time, and the gate comes after it.
                let done = (|| {
                    let pattern = (|| -> Option<(IUIAutomationInvokePattern, IUIAutomationElement)> {
                        let automation: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
                        let element = automation.ElementFromPoint(POINT { x: cx, y: cy }).ok()?;
                        Some((element.GetCurrentPatternAs(UIA_InvokePatternId).ok()?, element))
                    })();
                    // The name is read before the press: a window that is closed by it has none to give afterwards.
                    let name = pattern.as_ref().and_then(|(_, element)| element.CurrentName().ok()).map(|n| n.to_string()).unwrap_or_default();
                    gate()?;
                    let invoked = pattern.map(|(p, _)| p.Invoke().is_ok());
                    finish_click(invoked, &name, || press(Press::Left, (cx, cy), gate))?;
                    Ok::<_, String>("Pressed".to_string())
                })();
                if initialised {
                    CoUninitialize();
                }
                done
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t808_an_option_is_found_by_its_name() {
        let names: Vec<String> = ["Выберите город", "Караганда", "Алматы", "Астана", "Артём", "Алматинская область"].iter().map(|s| s.to_string()).collect();
        assert_eq!(option_of(&names, "алматы"), Some(2));
        assert_eq!(option_of(&names, "Караг"), Some(1));
        assert_eq!(option_of(&names, "артем"), Some(4));
        // Two begin with it: none is taken for it.
        assert_eq!(option_of(&names, "Алма"), None);
        assert_eq!(option_of(&names, "Шымкент"), None);
        assert_eq!(option_of(&names, ""), None);
    }

    /// T76.4: an error from a press is no proof that nothing was pressed.
    #[cfg(windows)]
    #[test]
    fn t764_a_press_that_may_have_been_made_is_not_made_again_for_send_pay_and_delete() {
        let click = |invoked: Option<bool>, name: &str| {
            let mouse = std::cell::Cell::new(0);
            let out = finish_click(invoked, name, || {
                mouse.set(mouse.get() + 1);
                Ok(())
            });
            (out.err(), mouse.get())
        };
        for name in ["Send", "Отправить", "Отправить сообщение", "Pay now", "Оплатить", "Купить", "Delete", "Удалить чат"] {
            assert_eq!(click(Some(false), name), (Some(UNSURE_PRESS.to_string()), 0), "{name}");
            assert_eq!(click(Some(true), name), (None, 0), "{name}");
            // Nothing was invoked: the mouse press is the first one.
            assert_eq!(click(None, name), (None, 1), "{name}");
        }
        for name in ["Attach", "Далее", ""] {
            assert_eq!(click(Some(false), name), (None, 1), "{name}");
        }
        assert_eq!(crate::voice::pipeline::executor_key(UNSURE_PRESS), Some("voice.reply.press_unsure"));
    }

    /// T73.24: the Send button of a window that answered too late is asked for once more, with more time.
    #[test]
    fn t7324_a_reading_that_did_not_answer_is_made_again() {
        let asked = std::cell::RefCell::new(Vec::new());
        let read = |answers_at: usize| {
            asked.borrow_mut().clear();
            patient(|wait| {
                asked.borrow_mut().push(wait);
                (asked.borrow().len() == answers_at).then_some("read")
            })
        };
        assert_eq!((read(1), asked.borrow().len()), (Some("read"), 1));
        assert_eq!((read(2), asked.borrow().clone()), (Some("read"), vec![PRESSABLE_TIMEOUT, EVERYTHING_TIMEOUT]));
        assert_eq!((read(3), asked.borrow().len()), (None, 2));
    }

    /// T75.6: a window a web engine draws (WhatsApp) is asked once and waited for up to 8 s; no second request is made
    /// beside it. Another window keeps its limits.
    #[test]
    fn t756_a_slow_window_is_read_once_and_waited_for() {
        let asked = std::cell::RefCell::new(Vec::new());
        let s = Duration::from_secs;
        let read = |web: bool, answers_after: Duration| {
            asked.borrow_mut().clear();
            let got = send_read(web, |wait| {
                asked.borrow_mut().push(wait);
                (wait >= answers_after).then_some("read")
            });
            (got.is_some(), asked.borrow().clone())
        };
        assert_eq!(read(true, s(5)), (true, vec![SLOW_WINDOW]), "the answer after 5 s is taken");
        assert_eq!(read(true, s(60)), (false, vec![SLOW_WINDOW]), "no answer: given up, not asked twice");
        assert_eq!(read(false, s(0)), (true, vec![PRESSABLE_TIMEOUT]));
        assert_eq!(read(false, s(60)), (false, vec![PRESSABLE_TIMEOUT, EVERYTHING_TIMEOUT]));
        // The chat is read with the same limit.
        assert_eq!((chat_wait(true), chat_wait(false)), (SLOW_WINDOW, EVERYTHING_TIMEOUT));
        assert_eq!(within(chat_wait(true), move || { std::thread::sleep(s(3)); Some("chat") }), Some("chat"), "the chat after 3 s");
        assert_eq!(within(Duration::from_millis(20), move || { std::thread::sleep(s(1)); Some(()) }), None);
    }

    /// T73.13: Windows cuts the fraction of an absolute move; every pixel of a desktop, wherever it starts, comes back.
    #[cfg(windows)]
    #[test]
    fn t7313_an_absolute_move_names_every_pixel() {
        for (from, len) in [(0, 1920), (0, 2560), (-1920, 3840), (-2560, 6400), (0, 2048)] {
            for v in from..from + len {
                let back = (i64::from(normalized(v, from, len)) * i64::from(len) / 65536) as i32 + from;
                assert_eq!(back, v, "from {from} len {len}");
            }
        }
    }

    /// Moves the real cursor: every column and every row of the desktop, without `SetCursorPos`.
    #[cfg(windows)]
    #[test]
    #[ignore = "moves the real mouse: run by hand on an idle desktop with -- --ignored --test-threads=1"]
    fn t7313_live_the_marked_move_lands_on_the_very_pixel() {
        use windows::Win32::Foundation::POINT;
        #[link(name = "user32")]
        extern "system" {
            fn SetProcessDpiAwarenessContext(context: isize) -> i32;
        }
        use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetSystemMetrics, SetCursorPos, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN};
        // SAFETY: plain queries and calls of the test process.
        unsafe {
            // As the agent: coordinates are physical pixels, whatever the scale.
            // -4: per monitor, version 2.
            SetProcessDpiAwarenessContext(-4);
            let mut before = POINT::default();
            GetCursorPos(&mut before).unwrap();
            let (left, top) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
            let (width, height) = (GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
            let points: Vec<(i32, i32)> = (left..left + width).map(|x| (x, top + height / 2)).chain((top..top + height).map(|y| (left + width / 2, y))).collect();
            let lands = |x: i32, y: i32| {
                let mut at = POINT::default();
                send(&[move_to(x, y)]) && GetCursorPos(&mut at).is_ok() && (at.x, at.y) == (x, y)
            };
            let missed: Vec<(i32, i32)> = points.iter().copied().filter(|&(x, y)| !lands(x, y)).collect();
            let _ = SetCursorPos(before.x, before.y);
            println!("desktop {left},{top} {width}x{height}: {} points, {} missed {:?}", points.len(), missed.len(), &missed[..missed.len().min(5)]);
            assert!(missed.is_empty());
        }
    }

    /// What one test records instead of sending it: the flags of every event, call by call, and "gate" as an empty call.
    #[cfg(windows)]
    type Calls = Vec<Vec<u32>>;

    #[cfg(windows)]
    thread_local!(static CALLS: std::cell::RefCell<Option<Calls>> = const { std::cell::RefCell::new(None) });

    #[cfg(windows)]
    pub(super) fn recorded(inputs: &[windows::Win32::UI::Input::KeyboardAndMouse::INPUT]) -> bool {
        CALLS.with_borrow_mut(|calls| {
            // SAFETY: every INPUT made here is a mouse input.
            calls.as_mut().map(|c| c.push(inputs.iter().map(|i| unsafe { i.Anonymous.mi.dwFlags.0 }).collect())).is_some()
        })
    }

    #[cfg(windows)]
    #[test]
    fn t7319_after_the_last_check_a_press_is_one_call() {
        use super::super::screenhelp::UiAction;
        let rect = Rect { x: 100, y: 100, width: 20, height: 10 };
        // MOVE|ABSOLUTE|VIRTUALDESK, then the buttons (left 2, 4; right 8, 16; wheel 2048), then the way back.
        let to = 0xC001;
        let cases: [(Option<UiAction>, Vec<u32>); 5] = [
            (None, vec![to, 2, 4, to]),
            (Some(UiAction::DoubleClick), vec![to, 2, 4, 2, 4, to]),
            (Some(UiAction::RightClick), vec![to, 8, 16]),
            (Some(UiAction::ScrollDown), vec![to, 2048, to]),
            (Some(UiAction::ScrollUp), vec![to, 2048, to]),
        ];
        for (action, events) in cases {
            for refuses in [false, true] {
                CALLS.set(Some(Vec::new()));
                let gate = || {
                    CALLS.with_borrow_mut(|c| c.as_mut().unwrap().push(Vec::new()));
                    if refuses { Err("no".to_string()) } else { Ok(()) }
                };
                let done = match action {
                    None => click_centre(rect, &gate),
                    Some(a) => perform(rect, a, &gate),
                };
                let calls = CALLS.take().unwrap();
                assert_eq!(done.is_err(), refuses, "{action:?}");
                let expected = if refuses { vec![vec![]] } else { vec![vec![], events.clone()] };
                assert_eq!(calls, expected, "{action:?}: the check, then exactly one call");
            }
        }
    }

    fn button(name: &str) -> RawNode {
        RawNode { role: "button".into(), name: name.into(), rect: Rect { x: 10, y: 10, width: 80, height: 24 }, visible: true, enabled: true, interactive: true, ..Default::default() }
    }

    fn group(name: &str, children: Vec<RawNode>) -> RawNode {
        RawNode { role: "other".into(), name: name.into(), rect: Rect { x: 0, y: 0, width: 500, height: 500 }, visible: true, enabled: true, interactive: false, children, ..Default::default() }
    }

    fn never() -> bool {
        false
    }

    #[test]
    fn only_visible_enabled_sized_interactive_elements_are_kept_and_numbered_from_one() {
        let hidden = RawNode { visible: false, ..button("hidden") };
        let off = RawNode { enabled: false, ..button("off") };
        let flat = RawNode { rect: Rect::default(), ..button("flat") };
        let label = RawNode { interactive: false, ..button("label") };
        let tree = group("Window", vec![button("Save"), hidden, off, flat, label, button("Cancel")]);
        let s = build(&tree, &never);
        assert_eq!(s.elements.iter().map(|e| (e.id, e.name.as_str())).collect::<Vec<_>>(), vec![(1, "Save"), (2, "Cancel")]);
        assert_eq!(s.ids(), vec![1, 2]);
        assert!(!s.truncated);
        assert_eq!(s.get(2).unwrap().parent_name, "Window");
        assert!(s.get(3).is_none(), "an id outside the snapshot is nothing");
    }

    #[test]
    fn a_hidden_branch_hides_its_children() {
        let tree = group("W", vec![RawNode { visible: false, children: vec![button("inside")], ..group("Hidden pane", vec![]) }]);
        assert!(build(&tree, &never).elements.is_empty());
    }

    #[test]
    fn at_most_two_hundred_elements_are_kept() {
        let tree = group("W", (0..250).map(|i| button(&format!("b{i}"))).collect());
        let s = build(&tree, &never);
        assert_eq!(s.elements.len(), MAX_ELEMENTS);
        assert!(s.truncated);
        assert_eq!(s.elements.last().unwrap().id, 200);
    }

    #[test]
    fn nothing_deeper_than_twelve_levels_is_looked_at() {
        let mut deep = button("too deep");
        for i in 0..MAX_DEPTH {
            deep = group(&format!("g{i}"), vec![deep]);
        }
        // `deep` now sits at level 12 inside 12 groups: the groups are levels 0..11, the button is level 12 - still read.
        assert_eq!(build(&deep, &never).elements.len(), 1);
        let deeper = group("one more", vec![deep]);
        let s = build(&deeper, &never);
        assert!(s.elements.is_empty(), "level 13 is not read");
        assert!(s.truncated);
    }

    #[test]
    fn the_deadline_ends_the_walk_and_marks_the_list_cut() {
        let tree = group("W", vec![button("a"), button("b"), button("c")]);
        let calls = std::cell::Cell::new(0);
        let s = build(&tree, &|| {
            calls.set(calls.get() + 1);
            calls.get() > 2
        });
        assert_eq!(s.elements.len(), 1, "the root and the first child were read, then time ran out");
        assert!(s.truncated);
    }

    #[test]
    fn names_are_trimmed_and_cut() {
        let long = "x".repeat(300);
        let s = build(&group("W", vec![button(&format!("  {long}  "))]), &never);
        assert_eq!(s.elements[0].name.chars().count(), 100);
    }

    #[test]
    fn reading_the_active_window_never_hangs() {
        let started = Instant::now();
        let _ = active_window();
        // The reading gives up after TIMEOUT + 200 ms; the rest of the bound is for a machine that runs the whole set at
        // once. A walk that hangs takes far longer.
        assert!(started.elapsed() < Duration::from_secs(5), "{:?}", started.elapsed());
    }
}
