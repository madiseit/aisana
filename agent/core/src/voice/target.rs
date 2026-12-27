//! Where the user was when a voice request began (T29.1): the window and the element with the focus. The selection is read
//! from there and a dictation is typed there; when the focus has moved by the end of the recognition, the text goes into the
//! new place only if that is a field, else to the clipboard. The decisions are pure; `FocusMemory` is the thin Windows layer,
//! a thread of its own that holds the UI Automation element.
//!
//! Nothing read here is logged or written to disk.

use std::time::Duration;

use super::clipboard::{self, Clipboard, Grabbed, Keys};
use super::textops;

/// Whether text can be typed into an element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    Yes,
    /// Surely not: the desktop, a button, a web page without a field.
    No,
    /// The program does not tell (games, custom editors).
    Unknown,
}

/// A place of the focus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spot {
    pub window: isize,
    /// The runtime id of the focused element; empty when the program gives none.
    pub element: Vec<i32>,
    pub edit: Edit,
}

impl Spot {
    /// The same window, and the same element as far as both are known.
    pub fn same(&self, other: &Spot) -> bool {
        self.window == other.window && (self.element.is_empty() || other.element.is_empty() || self.element == other.element)
    }
}

/// Where a recognised text goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// Into the focused field.
    Field,
    /// To the clipboard, with "Copied: paste with Ctrl+V".
    Clipboard,
}

/// The route of a dictated or inserted text. `before`: the focus when the request began; `now`: the focus at its end
/// (`None`: no window has it).
pub fn route(before: Option<&Spot>, now: Option<&Spot>) -> Route {
    let Some(now) = now else { return Route::Clipboard };
    match (now.edit, before) {
        (Edit::No, _) => Route::Clipboard,
        (Edit::Yes, _) | (Edit::Unknown, None) => Route::Field,
        // A program that does not tell is trusted only where the user already was.
        (Edit::Unknown, Some(before)) => {
            if before.same(now) {
                Route::Field
            } else {
                Route::Clipboard
            }
        }
    }
}

/// What the screen helper tells of the focused element before a text goes (T73.24).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    /// Text is edited there, or nothing was asked.
    Text,
    /// A button, an item of a list: letters are commands there.
    Item,
    /// No text field is told of (a game, an editor of its own).
    NotTold,
}

/// How a text goes into the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paste {
    /// Letter by letter.
    No,
    /// Through the clipboard; its old content comes back.
    Yes,
    /// T73.25: through the clipboard, and it stays there: nothing tells whether the text landed.
    Kept,
}

/// T73.24: the route of the text of a single command or a dictation, and how it goes: where the program does not tell
/// what is focused, letters typed one by one could be its commands.
pub fn route_single(before: Option<&Spot>, now: Option<&Spot>, field: Field, text: &str) -> (Route, Paste) {
    let untold = now.is_some_and(|n| n.edit == Edit::Unknown);
    let lost = untold && field == Field::NotTold;
    // Not told and nothing remembered: it cannot be said that the user was there. T73.25: and a new line pasted into
    // such a place could run what is before it.
    if field == Field::Item || lost && (before.is_none() || text.contains(['\n', '\r'])) {
        return (Route::Clipboard, Paste::No);
    }
    let paste = match (lost, untold) {
        (true, _) => Paste::Kept,
        (false, true) => Paste::Yes,
        (false, false) => Paste::No,
    };
    (route(before, now), paste)
}

/// The route of a rewritten selection: it replaces the selection only where that selection still has the focus.
pub fn route_replace(before: Option<&Spot>, now: Option<&Spot>) -> Route {
    match (before, now) {
        (_, None) => Route::Clipboard,
        // T32.H.1: text that cannot be typed into (a page of a browser) cannot be replaced.
        (_, Some(now)) if now.edit == Edit::No => Route::Clipboard,
        (None, Some(_)) => Route::Field,
        (Some(before), Some(now)) => {
            if before.same(now) {
                Route::Field
            } else {
                Route::Clipboard
            }
        }
    }
}

/// Windows whose program loses typed Unicode characters (it reads the input late and repeats the last one): text goes into
/// them through the clipboard. The Notepad of Windows 11.
pub fn typing_is_lossy(window_class: &str) -> bool {
    window_class == "Notepad"
}

/// The desktop of the screen, seen from here.
pub trait Desk {
    /// The window in front.
    fn window(&self) -> Option<isize>;
    /// The selection of the element that was remembered before the island was shown.
    fn remembered_selection(&self) -> Option<String>;
    /// The selection of the element that has the focus now.
    fn focused_selection(&self) -> Option<String>;
    /// Brings a window to the front; `false` when Windows refuses.
    fn activate(&self, window: isize) -> bool;
}

/// The selection for an operation: from the remembered element; else `Ctrl+C` in the remembered window (brought back to the
/// front when the user has moved on). Without a remembered place, the focused element as before.
pub fn take_selection(desk: &dyn Desk, before: Option<&Spot>, cb: &dyn Clipboard, keys: &dyn Keys, sleep: &dyn Fn(Duration)) -> Result<Grabbed, String> {
    if let Some(before) = before {
        if let Some(text) = desk.remembered_selection().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()) {
            if text.chars().count() > textops::MAX_SELECTION {
                return Err(textops::TOO_LONG.to_string());
            }
            return Ok(Grabbed { text, previous: None });
        }
        if desk.window() != Some(before.window) && !desk.activate(before.window) {
            return Err(textops::SELECT_FIRST.to_string());
        }
    }
    textops::take_selection_uia_first(&|| desk.focused_selection(), cb, keys, sleep)
}

/// Consoles take `Ctrl+C` with nothing selected as "stop the program": it is not sent to them just to read.
pub fn copy_stops_programs(window_class: &str) -> bool {
    matches!(window_class, "ConsoleWindowClass" | "CASCADIA_HOSTING_WINDOW_CLASS" | "mintty")
}

/// T38.F: the text to read aloud, with how it was found: the selection of the remembered element, then of the focused
/// one, then what `Ctrl+C` gives in the remembered window (programs without a text pattern; the clipboard is given
/// back), and only then the text under the mouse.
pub fn text_to_read(desk: &dyn Desk, before: Option<&Spot>, no_copy: &dyn Fn(isize) -> bool, cb: &dyn Clipboard, keys: &dyn Keys, sleep: &dyn Fn(Duration), at_cursor: &dyn Fn() -> Option<String>) -> Option<(String, &'static str)> {
    let said = |t: Option<String>| t.map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    if let Some(text) = before.and_then(|_| said(desk.remembered_selection())) {
        return Some((text, "uia"));
    }
    // The user's window comes to the front first; when Windows refuses, nothing is copied from another one.
    let there = before.is_none_or(|b| desk.window() == Some(b.window) || desk.activate(b.window));
    if there {
        if let Some(text) = said(desk.focused_selection()) {
            return Some((text, "uia"));
        }
        if !desk.window().is_some_and(no_copy) {
            if let Ok(Some(grabbed)) = clipboard::grab_selection(cb, keys, clipboard::COPY_WAIT, sleep) {
                clipboard::give_back(cb, &grabbed);
                if let Some(text) = said(Some(grabbed.text)) {
                    return Some((text, "copy"));
                }
            }
        }
    }
    said(at_cursor()).map(|t| (t, "cursor"))
}

#[cfg(windows)]
mod win {
    use std::sync::mpsc::{self, Sender};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::System::Ole::{SafeArrayDestroy, SafeArrayGetElement, SafeArrayGetLBound, SafeArrayGetUBound};
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationTextPattern, IUIAutomationValuePattern, UIA_ButtonControlTypeId,
        UIA_DocumentControlTypeId, UIA_EditControlTypeId, UIA_HyperlinkControlTypeId, UIA_ImageControlTypeId, UIA_ListControlTypeId,
        UIA_ListItemControlTypeId, UIA_MenuItemControlTypeId, UIA_TabItemControlTypeId, UIA_TextPatternId, UIA_TreeItemControlTypeId, UIA_ValuePatternId,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow};

    use super::{Desk, Edit, Spot};
    use crate::voice::uia::UIA_TIMEOUT;

    /// More than this is never read (the callers refuse a longer selection anyway).
    const MAX_CHARS: i32 = 7_000;

    /// What the worker thread keeps between jobs.
    struct Ctx {
        automation: Option<IUIAutomation>,
        remembered: Option<IUIAutomationElement>,
    }

    type Job = Box<dyn FnOnce(&mut Ctx) + Send>;

    fn worker() -> Sender<Job> {
        let (tx, rx) = mpsc::channel::<Job>();
        let spawned = std::thread::Builder::new().name("aisana-focus".into()).spawn(move || {
            // SAFETY: this thread stays in the multithreaded apartment for its whole life.
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            // SAFETY: creates the UI Automation client of this thread.
            let automation = unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.ok();
            let mut ctx = Ctx { automation, remembered: None };
            while let Ok(job) = rx.recv() {
                job(&mut ctx);
            }
        });
        if let Err(e) = spawned {
            tracing::warn!("focus thread: {e}");
        }
        tx
    }

    fn foreground() -> Option<isize> {
        // SAFETY: a plain query.
        let h = unsafe { GetForegroundWindow() };
        (!h.0.is_null()).then_some(h.0 as isize)
    }

    pub fn window_class(window: isize) -> String {
        let mut buf = [0u16; 64];
        // SAFETY: `buf` lives for the call.
        let n = unsafe { GetClassNameW(HWND(window as *mut _), &mut buf) };
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }

    /// The desktop and the taskbar take no text.
    fn is_shell(window: isize) -> bool {
        matches!(window_class(window).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
    }

    pub fn runtime_id(element: &IUIAutomationElement) -> Vec<i32> {
        // SAFETY: the array belongs to us: read within its bounds and destroyed here.
        unsafe {
            let Ok(array) = element.GetRuntimeId() else { return Vec::new() };
            if array.is_null() {
                return Vec::new();
            }
            let mut out = Vec::new();
            if let (Ok(low), Ok(high)) = (SafeArrayGetLBound(array, 1), SafeArrayGetUBound(array, 1)) {
                for i in low..=high.min(low + 63) {
                    let mut value = 0i32;
                    if SafeArrayGetElement(array, &i, (&mut value as *mut i32).cast()).is_ok() {
                        out.push(value);
                    }
                }
            }
            let _ = SafeArrayDestroy(array);
            out
        }
    }

    pub fn editable(element: &IUIAutomationElement) -> Edit {
        // SAFETY: plain queries of an element; a program that does not answer gives an error.
        unsafe {
            let Ok(kind) = element.CurrentControlType() else { return Edit::Unknown };
            let read_only = element.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId).ok().and_then(|p| p.CurrentIsReadOnly().ok()).map(|b| b.as_bool());
            if kind == UIA_EditControlTypeId {
                return if read_only == Some(true) { Edit::No } else { Edit::Yes };
            }
            match read_only {
                Some(false) => return Edit::Yes,
                // A web page without a field is a read-only document.
                Some(true) if kind == UIA_DocumentControlTypeId => return Edit::No,
                _ => {}
            }
            let not_a_field = [
                UIA_ButtonControlTypeId,
                UIA_HyperlinkControlTypeId,
                UIA_ImageControlTypeId,
                UIA_ListControlTypeId,
                UIA_ListItemControlTypeId,
                UIA_MenuItemControlTypeId,
                UIA_TabItemControlTypeId,
                UIA_TreeItemControlTypeId,
            ];
            if not_a_field.contains(&kind) {
                return Edit::No;
            }
        }
        Edit::Unknown
    }

    fn look(ctx: &Ctx) -> (Option<Spot>, Option<IUIAutomationElement>) {
        let Some(window) = foreground() else { return (None, None) };
        // SAFETY: a query of the client of this thread.
        let element = ctx.automation.as_ref().and_then(|a| unsafe { a.GetFocusedElement() }.ok());
        let (id, edit) = element.as_ref().map_or((Vec::new(), Edit::Unknown), |e| (runtime_id(e), editable(e)));
        let edit = if is_shell(window) { Edit::No } else { edit };
        (Some(Spot { window, element: id, edit }), element)
    }

    fn selection_of(element: &IUIAutomationElement) -> Option<String> {
        // SAFETY: plain queries of an element and of the ranges it returns.
        unsafe {
            let pattern: IUIAutomationTextPattern = element.GetCurrentPatternAs(UIA_TextPatternId).ok()?;
            let ranges = pattern.GetSelection().ok()?;
            let mut text = String::new();
            for i in 0..ranges.Length().ok()? {
                text.push_str(&ranges.GetElement(i).ok()?.GetText(MAX_CHARS).ok()?.to_string());
                if text.chars().count() > MAX_CHARS as usize {
                    break;
                }
            }
            Some(text)
        }
    }

    /// The remembered focus of the running request.
    #[derive(Clone)]
    pub struct FocusMemory {
        jobs: Arc<Mutex<Sender<Job>>>,
        spot: Arc<Mutex<Option<Spot>>>,
    }

    impl Default for FocusMemory {
        fn default() -> Self {
            FocusMemory { jobs: Arc::new(Mutex::new(worker())), spot: Arc::default() }
        }
    }

    impl FocusMemory {
        /// Runs a job on the focus thread and waits for it. A thread stuck in a program that hangs is left behind.
        fn ask<T: Send + 'static>(&self, job: impl FnOnce(&mut Ctx) -> T + Send + 'static, wait: Duration) -> Option<T> {
            let (tx, rx) = mpsc::channel();
            let boxed: Job = Box::new(move |ctx| {
                let _ = tx.send(job(ctx));
            });
            if self.jobs.lock().unwrap().send(boxed).is_err() {
                *self.jobs.lock().unwrap() = worker();
                return None;
            }
            match rx.recv_timeout(wait) {
                Ok(v) => Some(v),
                Err(_) => {
                    *self.jobs.lock().unwrap() = worker();
                    None
                }
            }
        }

        /// Remembers where the focus is now. Does not wait.
        pub fn remember(&self) {
            // The window is known at once; the element follows from the focus thread.
            *self.spot.lock().unwrap() = foreground().map(|window| Spot { window, element: Vec::new(), edit: Edit::Unknown });
            let spot = self.spot.clone();
            let job: Job = Box::new(move |ctx| {
                let (found, element) = look(ctx);
                ctx.remembered = element;
                *spot.lock().unwrap() = found;
            });
            let _ = self.jobs.lock().unwrap().send(job);
        }

        /// The place that was remembered. Waits for a look that is still running.
        pub fn remembered(&self) -> Option<Spot> {
            let _ = self.ask(|_| (), UIA_TIMEOUT);
            self.spot.lock().unwrap().clone()
        }

        /// Where the focus is now.
        pub fn current(&self) -> Option<Spot> {
            self.ask(|ctx| look(ctx).0, UIA_TIMEOUT).unwrap_or_else(|| foreground().map(|window| Spot { window, element: Vec::new(), edit: Edit::Unknown }))
        }
    }

    impl Desk for FocusMemory {
        fn window(&self) -> Option<isize> {
            foreground()
        }

        fn remembered_selection(&self) -> Option<String> {
            self.ask(|ctx| ctx.remembered.as_ref().and_then(selection_of), UIA_TIMEOUT).flatten()
        }

        fn focused_selection(&self) -> Option<String> {
            crate::voice::uia::selected_text()
        }

        fn activate(&self, window: isize) -> bool {
            // T73.14: the one place; a window that is gone or stays behind gives `false`.
            crate::voice::front::bring(window, &|| true)
        }
    }
}

#[cfg(windows)]
pub(super) use win::{editable, runtime_id};
#[cfg(windows)]
pub use win::{window_class, FocusMemory};

#[cfg(not(windows))]
pub fn window_class(_: isize) -> String {
    String::new()
}

/// Elsewhere there is no focus to remember.
#[cfg(not(windows))]
#[derive(Clone, Default)]
pub struct FocusMemory;

#[cfg(not(windows))]
impl FocusMemory {
    pub fn remember(&self) {}
    pub fn remembered(&self) -> Option<Spot> {
        None
    }
    pub fn current(&self) -> Option<Spot> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice::clipboard::fakes::Fake;
    use std::cell::Cell;

    fn spot(window: isize, element: &[i32], edit: Edit) -> Spot {
        Spot { window, element: element.to_vec(), edit }
    }

    /// T73.24: a single command where the program does not tell of a field: `Ctrl+V` where the user was, else the clipboard;
    /// never letters where they are commands.
    #[test]
    fn t7324_a_single_text_goes_by_ctrl_v_where_no_field_is_told_of() {
        let game = spot(1, &[7], Edit::Unknown);
        for field in [Field::NotTold, Field::Text] {
            assert_eq!(route_single(Some(&game), Some(&game), field, "hi"), (Route::Field, if field == Field::Text { Paste::Yes } else { Paste::Kept }), "{field:?}");
            assert_eq!(route_single(Some(&game), Some(&spot(1, &[8], Edit::Unknown)), field, "hi").0, Route::Clipboard, "another element");
            assert_eq!(route_single(Some(&game), Some(&spot(2, &[7], Edit::Unknown)), field, "hi").0, Route::Clipboard, "another window");
            assert_eq!(route_single(Some(&game), Some(&spot(1, &[7], Edit::No)), field, "hi").0, Route::Clipboard);
            assert_eq!(route_single(Some(&game), None, field, "hi").0, Route::Clipboard, "no focus");
        }
        let box_ = spot(1, &[7], Edit::Yes);
        assert_eq!(route_single(Some(&box_), Some(&box_), Field::Text, "hi"), (Route::Field, Paste::No), "a field: as before");
        // An item of a list says that its value may be changed: letters there are commands.
        assert_eq!(route_single(Some(&box_), Some(&box_), Field::Item, "hi"), (Route::Clipboard, Paste::No));
        assert_eq!(route_single(None, Some(&game), Field::NotTold, "hi").0, Route::Clipboard, "nothing remembered");
        assert_eq!(route_single(None, Some(&game), Field::Text, "hi"), (Route::Field, Paste::Yes), "nothing remembered: as before");
    }

    /// T73.25: where nothing is told of, a text with a new line goes to the clipboard only; one line is kept there.
    #[test]
    fn t7325_two_lines_are_not_pasted_where_no_field_is_told_of() {
        let game = spot(1, &[7], Edit::Unknown);
        for text in ["one\ntwo", "one\r\ntwo", "one\rtwo", "one\n"] {
            assert_eq!(route_single(Some(&game), Some(&game), Field::NotTold, text), (Route::Clipboard, Paste::No), "{text:?}");
        }
        assert_eq!(route_single(Some(&game), Some(&game), Field::NotTold, "one two"), (Route::Field, Paste::Kept));
        // A field that is one, and a place the program calls a text (Word), take the lines as before.
        assert_eq!(route_single(Some(&game), Some(&game), Field::Text, "one\ntwo"), (Route::Field, Paste::Yes));
        let box_ = spot(1, &[7], Edit::Yes);
        assert_eq!(route_single(Some(&box_), Some(&box_), Field::NotTold, "one\ntwo"), (Route::Field, Paste::No));
    }

    #[test]
    fn an_unchanged_focus_takes_the_text_unless_it_is_surely_no_field() {
        let before = spot(1, &[7], Edit::Yes);
        assert_eq!(route(Some(&before), Some(&before)), Route::Field);
        let silent = spot(1, &[], Edit::Unknown);
        assert_eq!(route(Some(&silent), Some(&silent)), Route::Field, "a program that tells nothing");
        let desktop = spot(2, &[], Edit::No);
        assert_eq!(route(Some(&desktop), Some(&desktop)), Route::Clipboard, "nowhere to type");
        assert_eq!(route(Some(&before), None), Route::Clipboard);
    }

    #[test]
    fn a_moved_focus_takes_the_text_only_into_a_field() {
        let before = spot(1, &[7], Edit::Yes);
        assert_eq!(route(Some(&before), Some(&spot(2, &[1], Edit::Yes))), Route::Field);
        assert_eq!(route(Some(&before), Some(&spot(2, &[1], Edit::Unknown))), Route::Clipboard);
        assert_eq!(route(Some(&before), Some(&spot(1, &[8], Edit::Unknown))), Route::Clipboard, "another element of the window");
        assert_eq!(route(Some(&before), Some(&spot(2, &[], Edit::No))), Route::Clipboard);
        assert_eq!(route(None, Some(&spot(2, &[], Edit::Unknown))), Route::Field, "nothing remembered: as before");
    }

    #[test]
    fn a_selection_is_replaced_only_where_it_still_has_the_focus() {
        let before = spot(1, &[7], Edit::Yes);
        assert_eq!(route_replace(Some(&before), Some(&before)), Route::Field);
        assert_eq!(route_replace(Some(&before), Some(&spot(2, &[1], Edit::Yes))), Route::Clipboard);
        let page = spot(1, &[7], Edit::No);
        assert_eq!(route_replace(Some(&page), Some(&page)), Route::Clipboard, "a page of a browser is not a field");
        assert_eq!(route_replace(Some(&before), None), Route::Clipboard);
        assert_eq!(route_replace(None, Some(&before)), Route::Field);
    }

    struct FakeDesk {
        front: Cell<isize>,
        remembered: Option<&'static str>,
        focused: Option<&'static str>,
        may_activate: bool,
        activated: Cell<isize>,
    }

    impl Desk for FakeDesk {
        fn window(&self) -> Option<isize> {
            Some(self.front.get())
        }
        fn remembered_selection(&self) -> Option<String> {
            self.remembered.map(String::from)
        }
        fn focused_selection(&self) -> Option<String> {
            self.focused.map(String::from)
        }
        fn activate(&self, window: isize) -> bool {
            self.activated.set(window);
            if self.may_activate {
                self.front.set(window);
            }
            self.may_activate
        }
    }

    fn desk(front: isize, remembered: Option<&'static str>, focused: Option<&'static str>, may_activate: bool) -> FakeDesk {
        FakeDesk { front: Cell::new(front), remembered, focused, may_activate, activated: Cell::new(0) }
    }

    fn no_sleep(_: Duration) {}

    /// By hand: `cargo test -p aisana-core --lib what_has_the_focus -- --ignored --nocapture`, then click into a field within 3 s.
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn what_has_the_focus() {
        let memory = FocusMemory::default();
        std::thread::sleep(Duration::from_secs(3));
        memory.remember();
        let (before, now) = (memory.remembered(), memory.current());
        println!("before {before:?}\nnow {now:?}\nroute {:?}", route(before.as_ref(), now.as_ref()));
    }

    /// T38.F: "read the selected text" takes the selection also where only `Ctrl+C` gives it, never what lies under the
    /// mouse instead of it.
    #[test]
    fn reading_takes_the_selection_before_the_text_under_the_mouse() {
        let before = spot(1, &[7], Edit::No);
        let under = || Some("under the mouse".to_string());
        let read = |d: &FakeDesk, keys: &Fake, console: bool| text_to_read(d, Some(&before), &|_| console, keys, keys, &no_sleep, &under);
        // A program without a text pattern (a browser page, a messenger): Ctrl+C, and the old clipboard comes back.
        let keys = Fake::new(Some("mine"), Some("selected words"));
        assert_eq!(read(&desk(9, None, None, true), &keys, false), Some(("selected words".into(), "copy")));
        assert_eq!((keys.copies(), crate::voice::clipboard::Clipboard::get(&keys)), (1, Some("mine".to_string())));
        let keys = Fake::new(Some("mine"), Some("selected words"));
        assert_eq!(read(&desk(1, Some("from the pattern"), None, true), &keys, false), Some(("from the pattern".into(), "uia")));
        assert_eq!(keys.copies(), 0);
        // Nothing selected, a console, or a window Windows will not bring back: the text under the mouse.
        for (d, selected, console, copies) in [(desk(1, None, None, true), None, false, 1), (desk(1, None, None, true), Some("x"), true, 0), (desk(9, None, Some("another window"), false), Some("x"), false, 0)] {
            let keys = Fake::new(Some("mine"), selected);
            assert_eq!(read(&d, &keys, console), Some(("under the mouse".into(), "cursor")));
            assert_eq!(keys.copies(), copies);
        }
        assert!(copy_stops_programs("ConsoleWindowClass") && !copy_stops_programs("Chrome_WidgetWin_1"));
    }

    /// T29.1: the selection comes from the window remembered before the island was shown, not from what is in front now.
    #[test]
    fn the_selection_comes_from_the_remembered_window() {
        let before = spot(1, &[7], Edit::Yes);
        let keys = Fake::new(Some("mine"), Some("this text"));
        let d = desk(9, Some("words of the document"), Some("this text"), true);
        let got = take_selection(&d, Some(&before), &keys, &keys, &no_sleep).unwrap();
        assert_eq!(got.text, "words of the document");
        assert_eq!((keys.copies(), d.activated.get()), (0, 0), "no keys, no window moved");
    }

    #[test]
    fn without_a_text_pattern_ctrl_c_goes_to_the_remembered_window() {
        let before = spot(1, &[7], Edit::Yes);
        let keys = Fake::new(Some("mine"), Some("copied words"));
        let d = desk(9, None, None, true);
        assert_eq!(take_selection(&d, Some(&before), &keys, &keys, &no_sleep).unwrap().text, "copied words");
        assert_eq!((d.activated.get(), keys.copies()), (1, 1), "brought back first");

        // Windows refuses to bring it back: no keys go to a foreign window.
        let keys = Fake::new(Some("mine"), Some("foreign words"));
        let d = desk(9, None, Some("foreign words"), false);
        assert_eq!(take_selection(&d, Some(&before), &keys, &keys, &no_sleep).unwrap_err(), textops::SELECT_FIRST);
        assert_eq!(keys.copies(), 0);
    }

    #[test]
    fn a_remembered_selection_that_is_too_long_is_refused() {
        let before = spot(1, &[], Edit::Yes);
        let long: &'static str = Box::leak("a".repeat(textops::MAX_SELECTION + 1).into_boxed_str());
        let keys = Fake::new(None, None);
        let d = desk(1, Some(long), None, true);
        assert_eq!(take_selection(&d, Some(&before), &keys, &keys, &no_sleep).unwrap_err(), textops::TOO_LONG);
    }
}
