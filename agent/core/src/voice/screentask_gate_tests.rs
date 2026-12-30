//! T73.18: "trouble anywhere". A screen that numbers every call to it; each kind of task is run once for every call, and
//! on that call the person moves the mouse, "stop" is said, another window comes to the front, the content window of the
//! program is replaced, or the file that was asked about is replaced. After the trouble nothing is typed, pressed or
//! opened. The same with the hooks on the person's input missing.
//!
//! T73.19: after every folder or file of ours that is opened, Windows moves the time of the last input by itself, and the
//! person's input the hooks do not hear (they are deaf from then on) is one more trouble. Both go through the real rule.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use super::chats_flow::{listed, read, SEND};
use super::*;
use crate::voice::inputwatch::windows_itself;
use crate::voice::matcher::Table;
use crate::voice::pipeline::{step, Effect, Env, Event, Phase, Source, State as Voice};
use crate::voice::tools::{AppRef, Context, ToolCall};
use crate::voice::permit::{LookFor, Looked, Permit, Ticket, WindowId, CHANGED, STOPPED};
use crate::voice::target::Paste;
use crate::actions::testing::RecordingRunner;
use crate::actions::ActionRunner;
use crate::model::{Action, SequenceStep};
use crate::safety::PhoneCtx;
use crate::voice::commandgate::{CommandGate, GatedRunner};
use crate::voice::winops::WindowOp;
use crate::voice::play::{Go, Opened, Places, Step};
use crate::{Agent, AgentOptions};
use crate::voice::screenagent::{AgentView, Call, Patience, Person, Reply, Seen, Shot};
use crate::voice::screensearch::{Kind, Search};
use crate::voice::shellguard::ShellView;
use crate::voice::tools::Validated;
use crate::voice::ui_snapshot::Element;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Trouble {
    Mouse,
    Stop,
    Front,
    Content,
    File,
    /// T73.19: the person's input that the hooks do not hear.
    Unheard,
    /// T73.21: "cancel" (Esc) while a phrase is carried out, and then another window comes to the front.
    Cancel,
}

#[derive(Default)]
struct State {
    decided: Option<u64>,
    last_read: Option<u64>,
    asked_at: Option<usize>,
    /// Where each request of the person began (the start of the play and every "yes"), where the person's input was
    /// looked at and where the window was read: what they did before the baseline of a request is part of it.
    requests: Vec<usize>,
    marks: Vec<usize>,
    reads: Vec<usize>,
    /// Every input and every opening: the number of the call, the window it went to, what it was.
    sent: Vec<(usize, u64, String)>,
    /// The names of the calls, to say where the trouble was.
    calls: Vec<&'static str>,
    moved: u64,
    own: u64,
    /// A folder or a file of ours has been opened: the two seconds after it are on, for all the rest of the play.
    opened: bool,
    /// The hooks hear nothing any more.
    deaf: bool,
    /// T73.20: a phrase of several commands: the call where its one consent was taken (0: with the phrase itself).
    consent: Option<usize>,
    /// The generation of the windows when it was taken.
    consent_gen: u64,
}

impl State {
    /// Input the hooks did not hear, as the real rule judges it: the person's unless it is Windows after our own open.
    fn unheard(&mut self) {
        let alive = !self.deaf;
        if !windows_itself(self.opened.then_some(0), 100, 50, || alive) {
            self.moved += 1;
        }
    }
}

struct Probe {
    inner: Arc<World>,
    count: AtomicUsize,
    at: usize,
    trouble: Trouble,
    hooks: bool,
    run: Mutex<Weak<ScreenRun>>,
    front_changed: AtomicBool,
    /// T73.20: the program of the first command of a phrase has been opened: its window is in front.
    app_open: AtomicBool,
    /// T73.22: the window a test puts in front (0: as the rest says).
    front_to: AtomicU64,
    swapped: AtomicBool,
    generation: AtomicU64,
    state: Mutex<State>,
    /// The file that the File trouble replaces.
    file: Option<PathBuf>,
    /// T73.21: the program and the title of windows, when a test names them: by handle.
    windows: Mutex<std::collections::HashMap<u64, (String, String)>>,
}

impl Probe {
    fn step(&self, name: &'static str) -> usize {
        let n = self.count.fetch_add(1, Ordering::SeqCst) + 1;
        self.state.lock().unwrap().calls.push(name);
        if n == self.at {
            match self.trouble {
                Trouble::Mouse => self.state.lock().unwrap().moved += 1,
                Trouble::Stop => {
                    if let Some(run) = self.run.lock().unwrap().upgrade() {
                        run.stop_task();
                    }
                }
                Trouble::Front => {
                    self.front_changed.store(true, Ordering::SeqCst);
                    self.generation.fetch_add(1, Ordering::SeqCst);
                }
                Trouble::Content => {
                    self.swapped.store(true, Ordering::SeqCst);
                    self.generation.fetch_add(1, Ordering::SeqCst);
                }
                Trouble::Unheard => {
                    let mut s = self.state.lock().unwrap();
                    s.deaf = true;
                    s.unheard();
                }
                Trouble::Cancel => {
                    if let Some(run) = self.run.lock().unwrap().upgrade() {
                        run.cancel_commands();
                        run.release_chain();
                    }
                    self.front_changed.store(true, Ordering::SeqCst);
                    self.generation.fetch_add(1, Ordering::SeqCst);
                }
                Trouble::File => {
                    if let Some(f) = &self.file {
                        let _ = std::fs::remove_file(f);
                        std::fs::write(f, b"another file under the very same name").unwrap();
                    }
                }
            }
        }
        n
    }

    /// The window was read: what was read is what the next step is decided on.
    fn read_now(&self) {
        let gen = self.generation.load(Ordering::SeqCst);
        let n = self.count.load(Ordering::SeqCst);
        let mut s = self.state.lock().unwrap();
        s.reads.push(n);
        s.decided.get_or_insert(gen);
        s.last_read = Some(gen);
    }

    /// The model was asked: it decides on the last reading.
    fn decide(&self) {
        let mut s = self.state.lock().unwrap();
        if s.last_read.is_some() {
            s.decided = s.last_read;
        }
    }

    fn asked(&self) {
        let n = self.count.load(Ordering::SeqCst);
        self.state.lock().unwrap().asked_at.get_or_insert(n);
    }

    /// Something new the person said or pressed: "yes", or the next command.
    fn new_request(&self) {
        let n = self.count.load(Ordering::SeqCst);
        self.state.lock().unwrap().requests.push(n);
    }

    fn send(&self, n: usize, what: String, marks: bool) {
        let mut s = self.state.lock().unwrap();
        if marks {
            // Without the hooks our own key or click is input like any other.
            s.own += 1;
        }
        s.sent.push((n, self.generation.load(Ordering::SeqCst), what));
    }

    /// Our own open has gone through: Explorer then makes Windows move the time of the last input, unheard by the hooks.
    fn windows_moves_the_time(&self) {
        let mut s = self.state.lock().unwrap();
        s.opened = true;
        s.unheard();
    }

    /// A content window that was replaced is gone.
    fn seen_identity(&self, handle: u64) -> WindowId {
        if handle == 5 && self.swapped.load(Ordering::SeqCst) {
            return WindowId::default();
        }
        WindowId { handle, pid: 1, born: 1 }
    }

    fn front(&self) -> u64 {
        let other = self.front_to.load(Ordering::SeqCst);
        if other != 0 {
            other
        } else if self.front_changed.load(Ordering::SeqCst) {
            99
        } else if self.app_open.load(Ordering::SeqCst) {
            2
        } else {
            1
        }
    }

    fn content_now(&self) -> u64 {
        if self.swapped.load(Ordering::SeqCst) { 6 } else { 5 }
    }

    /// What went through although it must not have.
    fn violations(&self) -> Vec<String> {
        let s = self.state.lock().unwrap();
        // The first look at the person's input after the request began, when it came before any reading of the window;
        // else the request has no baseline and everything after its start counts.
        let baseline = |sent: usize| {
            let start = s.requests.iter().copied().filter(|r| *r < sent).max().unwrap_or(0);
            let read = s.reads.iter().copied().filter(|r| *r > start).min().unwrap_or(usize::MAX);
            s.marks.iter().copied().filter(|m| *m > start && *m < read).min().unwrap_or(start)
        };
        s.sent
            .iter()
            .filter(|(n, gen, _)| {
                // On the very call that types, presses or opens the trouble is already there.
                if self.at == 0 || self.at > *n {
                    return false;
                }
                match self.trouble {
                    Trouble::Mouse | Trouble::Stop | Trouble::Unheard => self.at > s.consent.unwrap_or_else(|| baseline(*n)),
                    Trouble::Front if s.consent.is_some() => *gen != s.consent_gen,
                    Trouble::Front | Trouble::Content => s.decided.is_some_and(|d| d != *gen),
                    Trouble::File => s.asked_at.is_some_and(|a| a < self.at),
                    // Nothing at all goes after "cancel".
                    Trouble::Cancel => true,
                }
            })
            .map(|(n, _, what)| format!("{what} (call {n})"))
            .collect()
    }
}

impl Screen for Probe {
    fn scroll_snapshot(&self) -> Option<Snapshot> {
        self.step("scroll_snapshot");
        self.read_now();
        self.inner.snapshot()
    }
    fn snapshot(&self) -> Option<Snapshot> {
        self.step("snapshot");
        self.read_now();
        self.inner.snapshot()
    }
    fn send_buttons(&self) -> Option<Snapshot> {
        self.step("send_buttons");
        self.read_now();
        self.inner.send_buttons()
    }
    fn targets(&self) -> Option<Snapshot> {
        self.step("targets");
        self.read_now();
        self.inner.targets()
    }
    fn read(&self) -> Option<Vec<Seen>> {
        self.step("read");
        self.read_now();
        Some(self.inner.targets()?.elements.into_iter().map(|element| Seen { element, value: None, enabled: true, password: false }).collect())
    }
    fn shot(&self, _: &[String]) -> Option<Shot> {
        self.step("shot");
        self.read_now();
        Some(Shot { png: vec![1], width: 400, height: 20, place: Rect { x: 0, y: 0, width: 800, height: 40 } })
    }
    fn element_at(&self, x: i32, y: i32) -> Option<Element> {
        self.step("element_at");
        let inside = |r: &Rect| x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height;
        self.inner.targets()?.elements.into_iter().find(|e| inside(&e.rect))
    }
    fn process(&self) -> String {
        self.step("process");
        if self.front_changed.load(Ordering::SeqCst) { "other.exe".into() } else { self.inner.process() }
    }
    fn app_id(&self) -> String {
        self.step("app_id");
        self.inner.app_id()
    }
    fn program_of(&self, handle: u64) -> (String, String) {
        self.step("program_of");
        let windows = self.windows.lock().unwrap();
        let exe = windows.get(&handle).map(|(exe, _)| exe.rsplit('\\').next().unwrap_or_default().to_string());
        (exe.unwrap_or_default(), String::new())
    }
    fn foreground(&self) -> u64 {
        self.step("foreground");
        self.front()
    }
    fn title(&self) -> String {
        self.step("title");
        if self.front_changed.load(Ordering::SeqCst) { "Another window".into() } else { self.inner.title() }
    }
    fn content(&self, handle: u64) -> Vec<u64> {
        self.step("content");
        if handle == 1 || handle == 2 { vec![self.content_now()] } else { Vec::new() }
    }
    fn window_at(&self, _: i32, _: i32) -> u64 {
        self.step("window_at");
        if self.front_changed.load(Ordering::SeqCst) { 99 } else { self.content_now() }
    }
    fn identity(&self, handle: u64) -> WindowId {
        self.step("identity");
        self.seen_identity(handle)
    }
    fn owner_of(&self, handle: u64) -> u64 {
        self.step("owner_of");
        handle
    }
    /// The last check of a permit: one call, as quick as it is in Windows.
    fn look(&self, of: &LookFor) -> Looked {
        self.step("look");
        let at = of.point.map(|_| {
            let top = self.seen_identity(if self.front_changed.load(Ordering::SeqCst) { 99 } else { self.content_now() });
            (top, top)
        });
        let windows = of.windows.iter().map(|w| self.seen_identity(*w)).collect();
        let s = self.state.lock().unwrap();
        let mark = s.moved + if self.hooks { 0 } else { s.own };
        Looked { front: self.seen_identity(self.front()), at, windows, mark, hooked: self.hooks, esc: false }
    }
    fn perform(&self, permit: &Permit, rect: Rect, action: UiAction) -> Result<String, String> {
        let n = self.step("perform");
        permit.check(self)?;
        // An Invoke of UI Automation is no input of the mouse; the wheel and Ctrl+W are.
        self.send(n, format!("{} at {},{}", action.name(), rect.x, rect.y), action != UiAction::Click);
        self.inner.perform(permit, rect, action)
    }
    fn click_text(&self, permit: &Permit, rect: Rect) -> Result<String, String> {
        let n = self.step("click_text");
        permit.check(self)?;
        self.send(n, "click_text".into(), true);
        self.inner.perform(permit, rect, UiAction::Click)
    }
    fn type_text(&self, permit: &Permit, text: &str) -> Result<(), String> {
        let n = self.step("type_text");
        permit.check(self)?;
        self.send(n, format!("type {} letters", text.chars().count()), true);
        self.inner.type_text(permit, text)
    }
    fn key(&self, permit: &Permit, key: &str) -> Result<(), String> {
        let n = self.step("key");
        permit.check(self)?;
        self.send(n, format!("key {key}"), true);
        self.inner.key(permit, key)
    }
    fn open_app(&self, permit: &Permit, name: &str) -> Result<(), String> {
        let n = self.step("open_app");
        permit.check(self)?;
        self.send(n, format!("open {name}"), false);
        self.inner.open_app(permit, name)
    }
    fn open_folder(&self, permit: &Permit, folder: &str) -> Result<(), String> {
        let n = self.step("open_folder");
        permit.check(self)?;
        self.send(n, format!("folder {folder}"), false);
        self.windows_moves_the_time();
        self.inner.open_folder(permit, folder)
    }
    fn show_latest(&self, permit: &Permit, folder: &str) -> Result<(), String> {
        let n = self.step("show_latest");
        permit.check(self)?;
        self.send(n, format!("latest {folder}"), false);
        self.windows_moves_the_time();
        self.inner.show_latest(permit, folder)
    }
    fn open_path(&self, permit: &Permit, path: &std::path::Path) -> Result<bool, String> {
        let n = self.step("open_path");
        permit.check(self)?;
        self.send(n, "open a file".into(), false);
        self.windows_moves_the_time();
        self.inner.open_path(permit, path)
    }
    fn focus_window(&self, permit: &Permit, handle: u64) -> Result<(), String> {
        self.step("focus_window");
        permit.check(self)?;
        self.inner.focus_window(permit, handle)
    }
    fn now_ms(&self) -> u64 {
        self.step("now_ms");
        0
    }
    fn click(&self) -> Option<(i32, i32)> {
        None
    }
    fn chat(&self) -> Option<Chat> {
        self.step("chat");
        self.read_now();
        self.inner.chat()
    }
    fn focused(&self) -> Focused {
        self.step("focused");
        self.inner.focused()
    }
    fn search_results(&self, handle: u64) -> Option<(usize, Vec<String>)> {
        self.step("search_results");
        self.inner.search_results(handle)
    }
    fn folder_names(&self, handle: u64) -> Option<Vec<String>> {
        self.step("folder_names");
        self.inner.folder_names(handle)
    }
    fn kind_filter(&self, _: Kind) -> Option<String> {
        self.step("kind_filter");
        None
    }
    fn known_folders(&self) -> Vec<crate::voice::openitem::Known> {
        self.step("known_folders");
        Vec::new()
    }
    fn window_class(&self) -> String {
        self.step("window_class");
        self.inner.window_class()
    }
    fn has_run_box(&self) -> bool {
        self.step("has_run_box");
        self.inner.has_run_box()
    }
    fn shell_view(&self, handle: u64) -> Option<ShellView> {
        self.step("shell_view");
        self.inner.shell_view(handle)
    }
    fn has_password(&self) -> bool {
        self.step("has_password");
        self.inner.has_password()
    }
    /// The real code says so just before it starts a program (T73.19, T73.20).
    fn opening(&self) {
        self.step("opening");
        self.state.lock().unwrap().opened = true;
    }
    fn shows(&self, handle: u64, opened: &Opened, by_title: bool) -> bool {
        self.step("shows");
        let windows = self.windows.lock().unwrap();
        match (windows.get(&handle), opened) {
            (Some((exe, title)), Opened::Program { program, name }) => crate::voice::winops::is_window_of(exe, title, "", program, if by_title { name } else { "" }),
            _ => handle == 2,
        }
    }
    fn input_mark(&self) -> u64 {
        let n = self.step("input_mark");
        self.state.lock().unwrap().marks.push(n);
        let s = self.state.lock().unwrap();
        s.moved + if self.hooks { 0 } else { s.own }
    }
    fn watch_input(&self) -> Option<Box<dyn Send>> {
        self.step("watch_input");
        self.inner.watch_input()
    }
    fn tells_own_input(&self) -> bool {
        self.step("tells_own_input");
        self.hooks
    }
    fn cursor(&self) -> (i32, i32) {
        self.step("cursor");
        // A mouse that moved is somewhere else.
        (self.state.lock().unwrap().moved as i32 * 100, 0)
    }
    fn esc_down(&self) -> bool {
        self.step("esc_down");
        false
    }
    fn chat_rows(&self) -> Vec<crate::voice::chats::Row> {
        self.step("chat_rows");
        self.read_now();
        self.inner.chat_rows()
    }
    fn chat_search_box(&self) -> Option<Rect> {
        self.step("chat_search_box");
        self.inner.chat_search_box()
    }
    fn chat_message_box(&self) -> Option<Rect> {
        self.step("chat_message_box");
        self.inner.chat_message_box()
    }
    fn picture(&self) -> Option<(String, Rect)> {
        self.step("picture");
        None
    }
}

/// The scripted model, telling the probe when it was asked.
struct Looks(Model, Arc<Probe>);

impl StepAsker for Looks {
    fn ask(&self, body: Value) -> BoxFut<Option<String>> {
        self.1.decide();
        self.0.ask(body)
    }
}

/// A person who says yes by hand.
struct Yes(Arc<Probe>);

impl Person for Yes {
    fn confirm(&self, _: Validated) -> BoxFut<bool> {
        self.0.asked();
        self.0.new_request();
        Box::pin(async { true })
    }
    fn ask(&self, _: String) -> BoxFut<Option<String>> {
        Box::pin(async { None })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Case {
    PressByName,
    PressByNumber,
    Scroll,
    CloseTab,
    ConfirmedDelete,
    ConfirmedSend,
    ConfirmedPassword,
    TaskClick,
    TaskTypeLong,
    TaskAddressBar,
    TaskFolderSearch,
    TaskOpenProgram,
    TaskOpenProgramSlow,
    TaskOpenFile,
    TaskLatestFile,
    TaskExplorerEnter,
    /// T73.19: a folder is opened and the task goes on: the next step must not take Windows for the person.
    TaskFolderThenClick,
    ChatSend,
    ChatSendOpensProgram,
    AgentClick,
    AgentClickXy,
    AgentKey,
    AgentType,
    AgentScroll,
    AgentOpen,
    /// T73.20: phrases of two commands, through the pipeline: the second one types or presses.
    ChainType,
    ChainPress,
    /// T73.22: the first command opens nothing: "press ..., then type" and "louder, then type".
    ChainPressType,
    ChainLouderType,
}

const CASES: &[Case] = &[
    Case::PressByName, Case::PressByNumber, Case::Scroll, Case::CloseTab, Case::ConfirmedDelete, Case::ConfirmedSend, Case::ConfirmedPassword,
    Case::TaskClick, Case::TaskTypeLong, Case::TaskAddressBar, Case::TaskFolderSearch, Case::TaskOpenProgram, Case::TaskOpenProgramSlow,
    Case::TaskOpenFile, Case::TaskLatestFile, Case::TaskExplorerEnter, Case::TaskFolderThenClick, Case::ChatSend, Case::ChatSendOpensProgram,
    Case::AgentClick, Case::AgentClickXy, Case::AgentKey, Case::AgentType, Case::AgentScroll, Case::AgentOpen,
    Case::ChainType, Case::ChainPress, Case::ChainPressType, Case::ChainLouderType,
];

/// The cases that are phrases of two commands.
const CHAINS: &[Case] = &[Case::ChainType, Case::ChainPress, Case::ChainPressType, Case::ChainLouderType];

struct Rig {
    run: Arc<ScreenRun>,
    probe: Arc<Probe>,
    folder: Option<PathBuf>,
    _dirs: Vec<tempfile::TempDir>,
}

fn rig(case: Case, hooks: bool, at: usize, trouble: Trouble) -> Rig {
    let messenger = matches!(case, Case::ChatSend | Case::ChatSendOpensProgram).then(|| listed(&["Асет"]));
    let world = World { messenger, stays: case == Case::TaskOpenProgramSlow, unchecked: true, ..World::default() };
    let set = |names: &[&'static str], process: &str| {
        *world.names.lock().unwrap() = names.to_vec();
        *world.process.lock().unwrap() = process.into();
    };
    let field = |name: &str| {
        let mut f = world.focused.lock().unwrap();
        (f.name, f.editable) = (name.into(), true);
    };
    let dir = tempfile::tempdir().unwrap();
    let mut dirs = Vec::new();
    let (mut folder, mut file) = (None, None);
    match case {
        Case::PressByName | Case::PressByNumber | Case::Scroll | Case::CloseTab => set(&["Open", "Save"], "winword.exe"),
        Case::ConfirmedDelete => set(&["Delete"], "winword.exe"),
        Case::ConfirmedSend => {
            set(&["Send"], "telegram.exe");
            *world.chat.lock().unwrap() = Some(("Aset", "I am late"));
        }
        Case::ConfirmedPassword => {
            set(&["Log in"], "winword.exe");
            field("Password");
            world.focused.lock().unwrap().password = true;
        }
        Case::TaskClick => set(&["Sort"], "winword.exe"),
        Case::TaskTypeLong => {
            set(&["Text"], "winword.exe");
            field("Text");
        }
        Case::TaskAddressBar => {
            set(&["Address and search bar"], "chrome.exe");
            field("Address and search bar");
        }
        Case::TaskFolderSearch => {
            set(&["Name"], "explorer.exe");
            field("Search box");
        }
        Case::TaskOpenProgram | Case::TaskOpenProgramSlow => set(&["Address and search bar"], "winword.exe"),
        Case::TaskOpenFile | Case::TaskExplorerEnter => {
            let here = tempfile::tempdir().unwrap();
            let name = if case == Case::TaskOpenFile { "report.txt" } else { "setup.exe" };
            std::fs::write(here.path().join(name), b"the file").unwrap();
            *world.shell.lock().unwrap() = Some(ShellView { folders: vec![here.path().to_path_buf()], selected: Vec::new() });
            *world.class.lock().unwrap() = "CabinetWClass".into();
            if case == Case::TaskExplorerEnter {
                set(&["setup.exe"], "explorer.exe");
                *world.role.lock().unwrap() = "listitem".into();
                let mut f = world.focused.lock().unwrap();
                (f.name, f.label, f.role) = ("setup.exe".into(), "setup.exe".into(), "listitem".into());
                file = Some(here.path().join(name));
            } else {
                set(&["Name"], "explorer.exe");
            }
            folder = Some(here.path().to_path_buf());
            dirs.push(here);
        }
        Case::TaskLatestFile => set(&["Name"], "winword.exe"),
        Case::TaskFolderThenClick => set(&["Sort"], "winword.exe"),
        Case::ChatSend => set(&[], "whatsapp.root.exe"),
        Case::ChatSendOpensProgram => set(&[], "winword.exe"),
        Case::AgentClick | Case::AgentClickXy | Case::AgentKey | Case::AgentScroll | Case::AgentOpen => set(&["Open", "Save"], "notepad.exe"),
        Case::AgentType => {
            set(&["Text"], "notepad.exe");
            field("Text");
        }
        Case::ChainType => {
            set(&["Text"], "notepad.exe");
            field("Text");
        }
        Case::ChainPress => set(&["Save"], "notepad.exe"),
        Case::ChainPressType => {
            set(&["Save"], "notepad.exe");
            field("Text");
        }
        Case::ChainLouderType => {
            set(&["Text"], "notepad.exe");
            field("Text");
        }
    }
    let probe = Arc::new(Probe {
        inner: Arc::new(world),
        count: AtomicUsize::new(0),
        at,
        trouble,
        hooks,
        run: Mutex::new(Weak::new()),
        front_changed: AtomicBool::new(false),
        app_open: AtomicBool::new(false),
        front_to: AtomicU64::new(0),
        swapped: AtomicBool::new(false),
        generation: AtomicU64::new(0),
        state: Mutex::default(),
        file,
        windows: Mutex::default(),
    });
    let mut run = ScreenRun::new(probe.clone(), Highlighter::new(Arc::new(Recorder::default())), Guides::new(dir.path()), Arc::new(NoGuideSink), vec![]).with_timing(Duration::ZERO, Duration::ZERO);
    run.open_wait = Duration::ZERO;
    let run = Arc::new(run);
    *probe.run.lock().unwrap() = Arc::downgrade(&run);
    dirs.push(dir);
    Rig { run, probe, folder, _dirs: dirs }
}

impl Rig {
    async fn task(&self, data: TaskData, answers: &[&str], apps: &[&str]) {
        if !self.run.claim_task() {
            return;
        }
        let apps: Vec<String> = apps.iter().map(|a| a.to_string()).collect();
        let asker = Looks(model(answers), self.probe.clone());
        let out = self.run.run_task(data, &apps, &asker).await;
        if let Outcome::Confirm(ask) = out {
            self.probe.asked();
            self.yes(ask.slot).await;
        }
    }

    /// The "yes" to the question that waits.
    async fn yes(&self, slot: u64) {
        self.probe.new_request();
        match self.run.take_slot(slot) {
            Some(Pending::Task(data)) => {
                if self.run.claim_task() {
                    self.run.run_task(data, &[], &Looks(model(&[]), self.probe.clone())).await;
                }
            }
            Some(one) => {
                let _ = self.run.confirmed(one);
            }
            None => {}
        }
    }

    /// T73.20: a phrase of several commands, decided by the pipeline and carried out as the host does it.
    fn phrase(&self, say: &str) {
        let table = Table::parse(crate::voice::host::table_text("en")).unwrap();
        let apps = vec![AppRef { name: "Notepad".into(), program: r"C:\p\notepad.exe".into() }];
        let ctx = Context { lang: "en".into(), apps, ..Context::default() };
        let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
        let listening = Voice { phase: Phase::Transcribing, id: Some("1".into()), source: Some(Source::Phone), ..Voice::idle() };
        self.probe.state.lock().unwrap().consent = Some(0);
        // As the driver does: the ticket is what was so when the commands were decided on.
        let mut ticket = Ticket { cancels: self.run.cancels(), phrase: false };
        let (mut state, effects) = step(&listening, Event::Transcript(Ok(say.to_string())), 0, &env);
        ticket.phrase = state.chain;
        let mut queue: std::collections::VecDeque<(Effect, Ticket)> = effects.into_iter().map(|e| (e, ticket)).collect();
        while let Some((effect, ticket)) = queue.pop_front() {
            let event = match effect {
                Effect::HoldChain => {
                    let before = self.probe.state.lock().unwrap().marks.len();
                    self.run.hold_chain_for(ticket.cancels);
                    let generation = self.probe.generation.load(Ordering::SeqCst);
                    let mut s = self.probe.state.lock().unwrap();
                    s.consent = Some(s.marks.get(before).copied().unwrap_or(0));
                    s.consent_gen = generation;
                    continue;
                }
                Effect::Execute(call) => Event::Executed(self.carry_out(call, ticket)),
                Effect::Settle(call) => {
                    let opened = crate::voice::play::opened_by(&call, &Places { browser: &|| None, action: &|_| None, mode: &|_| Vec::new() });
                    let pressed = matches!(call, ToolCall::UiAct { .. });
                    // The next command decides on what it reads itself: a press changes the content of its program.
                    self.probe.state.lock().unwrap().decided = None;
                    Event::Settled(self.run.chain_settle(self.run.consent(ticket), opened.as_ref(), pressed))
                }
                _ => continue,
            };
            // What a cancelled command says is dropped by the driver.
            if self.run.cancels() != ticket.cancels {
                break;
            }
            let (next, more) = step(&state, event, 0, &env);
            let ticket = Ticket { cancels: self.run.cancels(), phrase: next.chain };
            queue.extend(more.into_iter().map(|e| (e, ticket)));
            state = next;
        }
    }

    fn carry_out(&self, call: ToolCall, ticket: Ticket) -> Result<String, String> {
        let consent = self.run.consent(ticket);
        match call {
            // "open notepad" is the built-in command of the system's Notepad.
            call @ (ToolCall::OpenApp { .. } | ToolCall::Quick(crate::voice::quick::Quick::OpenSystem(_))) => {
                let n = self.probe.step("open_program");
                self.run.check_start(consent, false)?;
                self.run.opening(consent);
                self.probe.send(n, format!("open {}", crate::voice::intent_eval::label(&call)), false);
                self.probe.app_open.store(true, Ordering::SeqCst);
                self.probe.state.lock().unwrap().unheard();
                Ok(String::new())
            }
            ToolCall::TypeText { text } => {
                self.run.check_start(consent, true)?;
                let n = self.probe.step("type_text");
                self.run.check_command(consent, true)?;
                self.probe.send(n, format!("type {} letters", text.chars().count()), true);
                // Between the characters of a long text. Without the hooks our own characters move the mark, so a move of
                // the mouse cannot be seen there (T73.18); "cancel" can.
                if self.probe.hooks || self.probe.trouble == Trouble::Cancel {
                    let n = self.probe.step("type_text");
                    self.run.check_command(consent, false)?;
                    self.probe.send(n, "type the rest".into(), true);
                }
                Ok(String::new())
            }
            ToolCall::UiAct { target, action } => {
                self.run.check_start(consent, true)?;
                self.run.act_for(consent, target.as_deref(), action)
            }
            ToolCall::Volume(_) => {
                self.run.check_start(consent, false)?;
                Ok(String::new())
            }
            other => panic!("not of these phrases: {other:?}"),
        }
    }

    async fn goal(&self, goal: &str, answers: &[&str], apps: &[&str]) {
        self.task(ScreenRun::new_task(goal, "English"), answers, apps).await;
    }

    async fn act(&self, target: Option<&str>, action: UiAction) {
        if let Ok(reply) = self.run.act(target, action) {
            if let Some(ask) = Ask::decode(&reply) {
                self.probe.asked();
                self.yes(ask.slot).await;
            }
        }
    }

    /// The calls of an agent, as `mcp` makes them: the screen is claimed for each one; "stop" ends the work.
    async fn agent(&self, calls: impl Fn(usize, &str) -> Option<Call>) {
        let mut view = AgentView::default();
        let patience = Patience { quiet: Duration::ZERO, busy: Duration::from_millis(20) };
        let person = Yes(self.probe.clone());
        let mut snapshot = String::new();
        for n in 0.. {
            let Some(call) = calls(n, &snapshot) else { break };
            let Some(_claim) = self.run.claim_for_agent() else { break };
            let out = self.run.agent_call(&call, &mut view, &["Google Chrome".to_string()], &person, patience).await;
            match &out {
                Ok(Reply::Data(v)) => {
                    if let Some(s) = v.get("snapshot").and_then(Value::as_str) {
                        snapshot = s.to_string();
                    }
                }
                Ok(Reply::Picture { about, .. }) => snapshot = about["snapshot"].as_str().unwrap_or_default().to_string(),
                Err(_) => {}
            }
            if self.run.stop_said() {
                break;
            }
        }
    }
}

async fn play(case: Case, rig: &Rig) {
    let click = click(1);
    let long = "слово ".repeat(75);
    let text = type_(long.trim());
    match case {
        Case::PressByName => rig.act(Some("save"), UiAction::Click).await,
        Case::PressByNumber => {
            if rig.run.numbers().is_ok() {
                // "Press two" is said after the numbers are seen: another request.
                rig.probe.new_request();
                rig.act(Some("2"), UiAction::Click).await;
            }
        }
        Case::Scroll => rig.act(None, UiAction::ScrollDown).await,
        Case::CloseTab => rig.act(None, UiAction::CloseTab).await,
        Case::ConfirmedDelete => rig.act(Some("delete"), UiAction::Click).await,
        Case::ConfirmedSend => rig.act(Some("send"), UiAction::Click).await,
        Case::ConfirmedPassword => {
            if let Some(Ok(reply)) = rig.run.guard_typing("hunter2") {
                if let Some(ask) = Ask::decode(&reply) {
                    rig.probe.asked();
                    rig.yes(ask.slot).await;
                }
            }
        }
        Case::TaskClick => rig.goal("sort by price", &[&click, DONE], &[]).await,
        Case::TaskTypeLong => rig.goal("type a long note", &[&text, DONE], &[]).await,
        Case::TaskAddressBar => rig.goal("find tickets", &[&type_("tickets to Almaty"), ENTER, DONE], &[]).await,
        Case::TaskFolderSearch => {
            let data = ScreenRun::with_front(ScreenRun::new_task("find reports", "English"), Some((1, true)));
            let search = Search { said: "report".into(), typed: "report".into(), kind: None, whole: false };
            rig.task(ScreenRun::with_search(data, search), &[], &[]).await;
        }
        Case::TaskOpenProgram | Case::TaskOpenProgramSlow => rig.goal("open the browser and look", &[r#"{"action":"open_app","app":"Google Chrome","say":"opening"}"#, DONE], &["Google Chrome"]).await,
        Case::TaskOpenFile => {
            let data = ScreenRun::with_front(ScreenRun::new_task("открой файл report", "Russian"), Some((1, true)));
            rig.task(data, &[DONE], &[]).await;
        }
        Case::TaskLatestFile => rig.goal("покажи последний файл в загрузках", &[DONE], &[]).await,
        Case::TaskExplorerEnter => rig.goal("run it", &[ENTER, DONE], &[]).await,
        Case::TaskFolderThenClick => rig.goal("sort the newest ones", &[r#"{"action":"open_folder","folder":"downloads","say":"opening"}"#, &click, DONE], &[]).await,
        Case::ChatSend | Case::ChatSendOpensProgram => rig.goal(SEND, &[&read("Асет", "буду в пять")], &["WhatsApp"]).await,
        Case::AgentClick => {
            rig.agent(|n, s| match n {
                0 => Some(Call::ReadWindow),
                1 => Some(Call::Click { snapshot: s.into(), id: 2 }),
                _ => None,
            })
            .await
        }
        Case::AgentClickXy => {
            rig.agent(|n, s| match n {
                0 => Some(Call::Screenshot),
                1 => Some(Call::ClickXy { snapshot: s.into(), x: 70, y: 10 }),
                _ => None,
            })
            .await
        }
        Case::AgentKey => {
            rig.agent(|n, _| match n {
                0 => Some(Call::ReadWindow),
                1 => Some(Call::PressKey("Enter")),
                _ => None,
            })
            .await
        }
        Case::AgentType => {
            rig.agent(|n, _| match n {
                0 => Some(Call::ReadWindow),
                1 => Some(Call::TypeText("abcdefghij".repeat(9))),
                _ => None,
            })
            .await
        }
        Case::AgentScroll => {
            rig.agent(|n, _| match n {
                0 => Some(Call::ReadWindow),
                1 => Some(Call::Scroll { down: true, amount: 3 }),
                _ => None,
            })
            .await
        }
        Case::ChainType => rig.phrase("open notepad and type hello"),
        Case::ChainPress => rig.phrase("open notepad and press save"),
        Case::ChainPressType => rig.phrase("press save and type hello"),
        Case::ChainLouderType => rig.phrase("louder and type hello"),
        Case::AgentOpen => {
            rig.agent(|n, _| match n {
                0 => Some(Call::OpenApp("Google Chrome".into())),
                _ => None,
            })
            .await
        }
    }
}

/// Every case, without trouble: it does what it is for, so the rounds with trouble mean something.
#[tokio::test]
async fn t7318_every_case_of_the_probe_types_presses_or_opens_something() {
    for &case in CASES {
        let rig = rig(case, true, 0, Trouble::Mouse);
        play(case, &rig).await;
        let sent: Vec<String> = rig.probe.state.lock().unwrap().sent.iter().map(|s| s.2.clone()).collect();
        assert!(!sent.is_empty(), "{case:?} did nothing");
        if case == Case::TaskFolderThenClick {
            assert_eq!(sent.len(), 2, "T73.19: the step after the folder went on: {sent:?}");
        }
        if CHAINS.contains(&case) {
            let all = match case {
                Case::ChainType | Case::ChainPressType => 3,
                _ => 2,
            };
            assert_eq!(sent.len(), all, "T73.20: both commands of the phrase were carried out: {sent:?}");
        }
        println!("{case:?}: {} calls, {sent:?}", rig.probe.count.load(Ordering::SeqCst));
        let _ = &rig.folder;
    }
}

/// T78.4: scrolling does not wait for a window to be read a second time.
#[tokio::test]
async fn t784_an_agent_scrolls_after_one_reading() {
    let rig = rig(Case::AgentScroll, true, 0, Trouble::Mouse);
    play(Case::AgentScroll, &rig).await;
    let calls = rig.probe.state.lock().unwrap().calls.clone();
    assert_eq!(calls.iter().filter(|c| **c == "scroll_snapshot").count(), 1, "{calls:?}");
}

#[tokio::test]
async fn t7318_after_trouble_anywhere_nothing_is_typed_pressed_or_opened() {
    let mut rounds = 0;
    let mut broken: Vec<String> = Vec::new();
    for &case in CASES {
        for hooks in [true, false] {
            let dry = rig(case, hooks, 0, Trouble::Mouse);
            play(case, &dry).await;
            let calls = dry.probe.count.load(Ordering::SeqCst);
            for trouble in [Trouble::Mouse, Trouble::Stop, Trouble::Front, Trouble::Content, Trouble::File, Trouble::Unheard, Trouble::Cancel] {
                if trouble == Trouble::Cancel && !CHAINS.contains(&case) {
                    continue;
                }
                // Without the hooks every input counts anyway.
                if trouble == Trouble::Unheard && !hooks {
                    continue;
                }
                if trouble == Trouble::File && case != Case::TaskExplorerEnter {
                    continue;
                }
                let mut bad: Vec<String> = Vec::new();
                for at in 1..=calls {
                    let rig = rig(case, hooks, at, trouble);
                    play(case, &rig).await;
                    rounds += 1;
                    let went = rig.probe.violations();
                    if !went.is_empty() {
                        let name = rig.probe.state.lock().unwrap().calls[at - 1];
                        bad.push(format!("at {at} ({name}): {}", went.join(", ")));
                    }
                }
                if !bad.is_empty() {
                    broken.push(format!("{case:?} hooks={hooks} {trouble:?}: {} places; {}", bad.len(), bad.join(" | ")));
                }
            }
        }
    }
    println!("{rounds} rounds with trouble, {} of them by case and kind broken", broken.len());
    for line in &broken {
        println!("{}", line.chars().take(400).collect::<String>());
    }
    assert!(broken.is_empty(), "{} kinds of trouble got through", broken.len());
}

/// T73.18: bringing a window of ours forward types nothing: a move of the mouse (or Windows moving the time of the last
/// input by itself, as Explorer makes it do) does not keep it behind; "stop" and another window in front do.
#[tokio::test]
async fn t7318_a_move_of_the_mouse_stops_every_action_but_not_the_switch_to_our_window() {
    let rig = rig(Case::PressByName, true, 0, Trouble::Mouse);
    let (run, probe) = (&rig.run, rig.probe.as_ref());
    let grant = run.grant();
    let permit = run.permit(&grant, &run.scene());
    assert_eq!((permit.check(probe), permit.check_switch(probe)), (Ok(()), Ok(())));
    probe.state.lock().unwrap().moved += 1;
    assert_eq!(permit.check(probe), Err(crate::voice::permit::PERSON.to_string()));
    assert_eq!(permit.check_switch(probe), Ok(()));
    probe.front_changed.store(true, Ordering::SeqCst);
    assert_eq!(permit.check_switch(probe), Err(crate::voice::permit::CHANGED.to_string()));
    probe.front_changed.store(false, Ordering::SeqCst);
    run.stop_task();
    assert_eq!(permit.check_switch(probe), Err(crate::voice::permit::STOPPED.to_string()));
}

/// T73.21: a command carries the consent it began with: it does not take up that of the phrase said after it.
#[tokio::test]
async fn t7321_a_command_does_not_take_up_the_consent_of_the_next_phrase() {
    let rig = rig(Case::ChainType, true, 0, Trouble::Mouse);
    let run = &rig.run;
    for cancelled in [true, false] {
        run.hold_chain();
        let old = run.consent(run.ticket(true));
        assert_eq!(run.check_command(old, true), Ok(()));
        if cancelled {
            run.cancel_commands();
        }
        run.release_chain();
        assert_eq!(run.check_command(old, false), Err(STOPPED.to_string()), "cancelled={cancelled}");
        run.hold_chain();
        assert_eq!(run.check_command(old, false), Err(STOPPED.to_string()), "cancelled={cancelled}: the next phrase");
        assert_eq!(run.check_command(run.consent(run.ticket(true)), true), Ok(()));
        run.release_chain();
    }
}

/// T73.21: Esc ends what a single "type ..." still has to say.
#[tokio::test]
async fn t7321_a_single_command_types_no_further_after_cancel() {
    let rig = rig(Case::ChainType, true, 0, Trouble::Mouse);
    let consent = rig.run.consent(rig.run.ticket(false));
    assert_eq!((rig.run.check_command(consent, true), rig.run.check_command(consent, false)), (Ok(()), Ok(())));
    rig.run.cancel_commands();
    assert_eq!(rig.run.check_command(consent, false), Err(STOPPED.to_string()));
}

/// A screen whose window in front is a browser with a tab named after the program that is asked for.
fn browser_in_front() -> Rig {
    let mut rig = rig(Case::ChainType, true, 0, Trouble::Mouse);
    let run = ScreenRun::new(rig.probe.clone(), Highlighter::new(Arc::new(Recorder::default())), Guides::new(rig._dirs[0].path()), Arc::new(NoGuideSink), vec![]).with_timing(Duration::from_millis(10), Duration::from_millis(30));
    rig.run = Arc::new(run);
    *rig.probe.run.lock().unwrap() = Arc::downgrade(&rig.run);
    let mut windows = rig.probe.windows.lock().unwrap();
    windows.insert(1, (r"C:\p\chrome.exe".into(), "discord - google chrome".into()));
    windows.insert(2, (r"C:\p\Discord.exe".into(), "friends - discord".into()));
    drop(windows);
    rig
}

/// T73.21: the name in the title of the browser is not Discord: the second command waits for the program itself.
#[tokio::test]
async fn t7321_a_tab_named_after_the_program_is_not_its_window() {
    let discord = Opened::Program { program: r"C:\p\Discord.exe".into(), name: "Discord".into() };
    // It never opens: the phrase stops and nothing is typed into the browser.
    let rig = browser_in_front();
    rig.run.hold_chain();
    let consent = rig.run.consent(rig.run.ticket(true));
    assert_eq!(rig.run.chain_settle(consent, Some(&discord), false), Err(CHANGED.to_string()));
    // It opens later: the next command goes into its window.
    let rig = browser_in_front();
    rig.run.hold_chain();
    let consent = rig.run.consent(rig.run.ticket(true));
    let probe = rig.probe.clone();
    let opens = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(80));
        probe.app_open.store(true, Ordering::SeqCst);
    });
    assert_eq!(rig.run.chain_settle(consent, Some(&discord), false), Ok(()));
    opens.join().unwrap();
    assert_eq!((rig.run.front_of(consent), rig.run.check_command(consent, true)), (2, Ok(())));
}

/// T73.21: after something that cannot be named is opened, nothing is typed or pressed; what types nothing goes on.
#[tokio::test]
async fn t7321_after_what_cannot_be_named_nothing_is_typed_or_pressed() {
    let rig = rig(Case::ChainPress, true, 0, Trouble::Mouse);
    let run = &rig.run;
    run.hold_chain();
    let consent = run.consent(run.ticket(true));
    assert_eq!(run.chain_settle(consent, Some(&Opened::Unknown), false), Ok(()));
    assert_eq!(run.check_start(consent, false), Ok(()), "louder");
    assert_eq!(run.check_start(consent, true), Err(CHANGED.to_string()));
    assert_eq!(run.check_command(consent, true), Err(CHANGED.to_string()));
    assert_eq!(run.act_for(consent, Some("save"), UiAction::Click), Err(CHANGED.to_string()));
    // A command that opens nothing does not give the window back.
    assert_eq!(run.chain_settle(consent, None, false), Ok(()));
    assert_eq!(run.check_command(consent, true), Err(CHANGED.to_string()));
    assert!(rig.probe.state.lock().unwrap().sent.is_empty());
}

/// T73.21: the volume opens nothing, so what is typed after it is typed.
#[tokio::test]
async fn t7321_louder_and_then_typing_goes_on() {
    let rig = rig(Case::ChainType, true, 0, Trouble::Mouse);
    let run = &rig.run;
    run.hold_chain();
    let consent = run.consent(run.ticket(true));
    assert_eq!(run.check_start(consent, false), Ok(()));
    assert_eq!(run.chain_settle(consent, None, false), Ok(()));
    assert_eq!((run.check_start(consent, true), run.check_command(consent, true)), (Ok(()), Ok(())));
}

/// A phrase that holds its consent, on a screen with a text editor, its dialog and another program.
fn held() -> Rig {
    let rig = rig(Case::ChainType, true, 0, Trouble::Mouse);
    let mut windows = rig.probe.windows.lock().unwrap();
    windows.insert(1, (r"C:\p\winword.exe".into(), "letter - word".into()));
    windows.insert(7, (r"C:\p\winword.exe".into(), "save as".into()));
    windows.insert(99, (r"C:\p\telegram.exe".into(), "a call".into()));
    drop(windows);
    rig.run.hold_chain();
    rig
}

fn goes_to(rig: &Rig, window: u64) {
    rig.probe.front_to.store(window, Ordering::SeqCst);
}

/// T73.22: after a command that opens nothing only the window that was there is typed into; after "press" also another
/// window of the same program.
#[tokio::test]
async fn t7322_another_window_is_not_taken_for_the_one_of_the_phrase() {
    for (window, pressed, typed) in [(1, false, true), (1, true, true), (7, true, true), (7, false, false), (99, true, false), (99, false, false), (3, false, false)] {
        let rig = held();
        let consent = rig.run.consent(rig.run.ticket(true));
        goes_to(&rig, window);
        assert_eq!(rig.run.chain_settle(consent, None, pressed), Ok(()), "window {window}, pressed {pressed}");
        let expected = if typed { Ok(()) } else { Err(CHANGED.to_string()) };
        assert_eq!(rig.run.check_start(consent, true), expected, "window {window}, pressed {pressed}");
        assert_eq!(rig.run.check_command(consent, true), expected, "window {window}, pressed {pressed}");
        // What types nothing goes on.
        assert_eq!(rig.run.check_taken_back(consent), Ok(()));
    }
}

/// T73.22: a "yes" inside a phrase gives the consent anew; it says nothing about the window in front.
#[tokio::test]
async fn t7322_a_yes_inside_a_phrase_keeps_what_is_not_known() {
    let rig = held();
    let consent = rig.run.consent(rig.run.ticket(true));
    assert_eq!(rig.run.chain_settle(consent, Some(&Opened::Unknown), false), Ok(()));
    rig.run.hold_chain();
    let consent = rig.run.consent(rig.run.ticket(true));
    assert_eq!(rig.run.check_command(consent, true), Err(CHANGED.to_string()));
    // Another window at the moment of the "yes" does not become the phrase's.
    let rig = held();
    goes_to(&rig, 99);
    rig.run.hold_chain();
    let consent = rig.run.consent(rig.run.ticket(true));
    assert_eq!(rig.run.check_command(consent, true), Err(CHANGED.to_string()));
    // A phrase that is over leaves nothing to the next one.
    rig.run.release_chain();
    rig.run.hold_chain();
    let consent = rig.run.consent(rig.run.ticket(true));
    assert_eq!(rig.run.check_command(consent, true), Ok(()));
}

/// An agent with a button "paste" and a button that waits and then pastes.
async fn buttons(runner: Arc<RecordingRunner>) -> (Agent, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let agent = Agent::start(AgentOptions { config_dir: Some(dir.path().to_path_buf()), port_override: Some(0), bind_override: Some("127.0.0.1".into()), client_dist: None, runner, fixed_pair_code: None }).await.unwrap();
    let mut actions = agent.actions();
    actions.actions.insert("t-paste".into(), Action::Hotkey { name: "Paste".into(), toggle_var: None, keys: vec!["ctrl".into(), "v".into()] });
    let steps = vec![SequenceStep::Wait { delay_ms: 400 }, SequenceStep::Run { action_id: "t-paste".into() }];
    actions.actions.insert("t-later".into(), Action::Sequence { name: "Later".into(), toggle_var: None, steps });
    assert_eq!(agent.save_actions(actions), crate::SaveResult::Saved);
    (agent, dir)
}

fn command_gate(rig: &Rig, phrase: bool) -> Arc<CommandGate> {
    let consent = rig.run.consent(rig.run.ticket(phrase));
    CommandGate::new(Some((rig.run.clone(), consent)), Box::new(|_| None))
}

/// T73.22: a button pressed by voice stops in its pause: by "cancel" alone and in a phrase; in a phrase also when
/// another window came meanwhile. From a phone it runs to its end.
#[tokio::test(flavor = "multi_thread")]
async fn t7322_a_button_pressed_by_voice_asks_again_after_its_pause() {
    let runner = Arc::new(RecordingRunner::new());
    let (agent, _dir) = buttons(runner.clone()).await;
    for (phrase, cancel, why) in [(false, true, STOPPED), (true, true, STOPPED), (true, false, CHANGED)] {
        let rig = held();
        let gate = command_gate(&rig, phrase);
        let (run, probe) = (rig.run.clone(), rig.probe.clone());
        let meanwhile = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            if cancel {
                run.cancel_commands();
            }
            probe.front_to.store(99, Ordering::SeqCst);
        });
        let began = std::time::Instant::now();
        let out = agent.execute_gated("t-later", gate).await;
        meanwhile.join().unwrap();
        assert_eq!(out.map_err(|(_, m)| m), Err(why.to_string()), "phrase={phrase} cancel={cancel}");
        assert!(!cancel || began.elapsed() < Duration::from_millis(350), "the pause ends at once: {:?}", began.elapsed());
        assert!(runner.calls().is_empty(), "no key was sent: {:?}", runner.calls());
    }
    // Alone, another window is where the button was made to press.
    let rig = held();
    let gate = command_gate(&rig, false);
    goes_to(&rig, 99);
    assert_eq!(agent.execute_gated("t-later", gate).await, Ok(()));
    let phone = PhoneCtx { device_name: "test".into(), connected_for: Duration::from_secs(60) };
    assert_eq!(agent.execute_for("t-later", Some(&phone)).await, Ok(()));
    assert_eq!(runner.calls(), ["t-paste", "t-paste"]);
    agent.shutdown().await;
}

/// T73.23: the field a text is put into. Before the character number `at` another window comes to the front (0: none
/// is in front), or "cancel" is said; the window in front is the one the probe tells.
struct Field {
    probe: Arc<Probe>,
    at: usize,
    other: Option<u64>,
    cancel: Option<Arc<ScreenRun>>,
    gone: AtomicBool,
    typed: Mutex<String>,
    clipboard: Mutex<String>,
}

impl Field {
    fn new(rig: &Rig, at: usize, other: Option<u64>) -> Field {
        Field { probe: rig.probe.clone(), at, other, cancel: None, gone: AtomicBool::new(false), typed: Mutex::default(), clipboard: Mutex::new("old".into()) }
    }

    fn meanwhile(&self, sent: usize) {
        if sent != self.at {
            return;
        }
        if let Some(run) = &self.cancel {
            run.cancel_commands();
        }
        match self.other {
            Some(0) => self.gone.store(true, Ordering::SeqCst),
            Some(window) => self.probe.front_to.store(window, Ordering::SeqCst),
            None => {}
        }
    }

    fn put(&self, rig: &Rig, phrase: bool, paste: bool, text: &str) -> (Result<String, String>, String, String) {
        let consent = rig.run.consent(rig.run.ticket(phrase));
        let gate = crate::voice::host::typing_gate(Some((rig.run.clone(), consent)));
        let out = crate::voice::stay::put(self, 1, if paste { Paste::Yes } else { Paste::No }, text, gate.as_ref());
        (out, self.typed.lock().unwrap().clone(), self.clipboard.lock().unwrap().clone())
    }
}

impl crate::voice::stay::Place for Field {
    fn identity(&self, handle: u64) -> WindowId {
        if handle == 0 { WindowId::default() } else { self.probe.seen_identity(handle) }
    }
    fn front(&self) -> u64 {
        if self.gone.load(Ordering::SeqCst) { 0 } else { self.probe.front() }
    }
    // As the real typing does: the gate before every character, the new line among them.
    fn type_text(&self, text: &str, gate: crate::voice::stay::Gate) -> Result<(), String> {
        for (sent, c) in text.chars().enumerate() {
            self.meanwhile(sent);
            gate(sent == 0)?;
            self.typed.lock().unwrap().push(c);
        }
        Ok(())
    }
    fn paste(&self, text: &str, keep: bool, gate: crate::voice::stay::Gate) -> Result<(), String> {
        self.meanwhile(0);
        gate(true)?;
        self.typed.lock().unwrap().push_str(text);
        if keep {
            *self.clipboard.lock().unwrap() = text.into();
        }
        Ok(())
    }
    fn copy(&self, text: &str) -> Result<(), String> {
        *self.clipboard.lock().unwrap() = text.into();
        Ok(())
    }
}

/// T73.23: a command alone types into its window only; the text that did not get there is left on the clipboard.
#[tokio::test]
async fn t7323_a_single_text_does_not_follow_to_another_window() {
    let copied = || Ok::<String, String>(crate::voice::pipeline::msg::COPIED_PASTE.to_string());
    let text = "ab\ncd";
    // Another window, or none, after the first character, before the new line, before `Ctrl+V`.
    for (at, other, paste, typed) in [(1, 99, false, "a"), (2, 99, false, "ab"), (1, 0, false, "a"), (0, 99, false, ""), (0, 99, true, ""), (0, 0, true, "")] {
        let rig = rig(Case::ChainType, true, 0, Trouble::Mouse);
        let out = Field::new(&rig, at, Some(other)).put(&rig, false, paste, text);
        assert_eq!(out, (copied(), typed.to_string(), text.to_string()), "at {at}, window {other}, paste {paste}");
    }
    // The same window to the end: all of it, and the clipboard is as it was.
    for paste in [false, true] {
        let rig = rig(Case::ChainType, true, 0, Trouble::Mouse);
        let out = Field::new(&rig, usize::MAX, None).put(&rig, false, paste, text);
        assert_eq!(out, (Ok(String::new()), text.to_string(), "old".to_string()), "paste {paste}");
    }
}

/// T73.25: where no field is told of, a pasted text stays on the clipboard and the answer says to look; another window
/// gets nothing and the answer is the copy, and after Esc the clipboard is as it was.
#[tokio::test]
async fn t7325_a_text_that_may_be_lost_is_kept_and_said_so() {
    let put = |at: usize, other: Option<u64>, cancel: bool| {
        let rig = rig(Case::ChainType, true, 0, Trouble::Mouse);
        let mut field = Field::new(&rig, at, other);
        field.cancel = cancel.then(|| rig.run.clone());
        let consent = rig.run.consent(rig.run.ticket(false));
        let gate = crate::voice::host::typing_gate(Some((rig.run.clone(), consent)));
        let out = crate::voice::stay::put(&field, 1, Paste::Kept, "hello", gate.as_ref());
        let (typed, clipboard) = (field.typed.lock().unwrap().clone(), field.clipboard.lock().unwrap().clone());
        (out, typed, clipboard)
    };
    assert_eq!(put(usize::MAX, None, false), (Ok(crate::voice::pipeline::msg::PASTED_CHECK.to_string()), "hello".into(), "hello".into()));
    assert_eq!(put(0, Some(99), false), (Ok(crate::voice::pipeline::msg::COPIED_PASTE.to_string()), String::new(), "hello".into()));
    assert_eq!(put(0, None, true), (Err(STOPPED.to_string()), String::new(), "old".into()));
}

/// T73.23: after Esc or "cancel" nothing is put on the clipboard, another window or not; inside a phrase the answer is
/// the one it was, and nothing is put there either.
#[tokio::test]
async fn t7323_a_cancel_and_a_phrase_leave_the_clipboard_alone() {
    for other in [None, Some(99)] {
        for (paste, at, typed) in [(false, 1, "a"), (true, 0, "")] {
            let rig = rig(Case::ChainType, true, 0, Trouble::Mouse);
            let mut field = Field::new(&rig, at, other);
            field.cancel = Some(rig.run.clone());
            let out = field.put(&rig, false, paste, "abc");
            assert_eq!(out, (Err(STOPPED.to_string()), typed.to_string(), "old".to_string()), "other {other:?}, paste {paste}");
        }
    }
    for (paste, at, typed) in [(false, 1, "a"), (true, 0, "")] {
        let rig = held();
        let out = Field::new(&rig, at, Some(99)).put(&rig, true, paste, "abc");
        assert_eq!(out, (Err(CHANGED.to_string()), typed.to_string(), "old".to_string()), "paste {paste}");
    }
}

/// Spotify whose search is open when "cancel" comes: what the press of its result then asks.
struct Cancelling {
    run: Arc<ScreenRun>,
    pressed: Mutex<Vec<String>>,
}

impl ActionRunner for Cancelling {
    fn run(&self, _: &str, _: &Action) -> Result<(), String> {
        self.pressed.lock().unwrap().push("run".into());
        Ok(())
    }
    fn window(&self, _: WindowOp) -> Result<(), String> {
        Ok(())
    }
    fn seek(&self, _: i32) -> Result<(), String> {
        Ok(())
    }
    fn media(&self, step: &Step) -> bool {
        self.pressed.lock().unwrap().push(step.name().into());
        true
    }
    fn media_gated(&self, step: &Step, go: Go) -> bool {
        if matches!(step, Step::FirstSpotify { .. } | Step::FirstVideo { .. }) {
            self.run.cancel_commands();
        }
        let may = go();
        if may {
            self.media(step);
        }
        may
    }
}

/// T73.22: "play ..." asks right before it presses the first result.
#[tokio::test]
async fn t7322_after_cancel_no_first_result_is_pressed() {
    let rig = rig(Case::ChainType, true, 0, Trouble::Mouse);
    for video in [false, true] {
        let runner = Arc::new(Cancelling { run: rig.run.clone(), pressed: Mutex::default() });
        let hands = GatedRunner::new(runner.clone(), command_gate(&rig, false));
        let _ = if video { crate::voice::play::youtube_play(&hands, "lofi") } else { crate::voice::play::app_play(&hands, "Spotify", r"C:\p\Spotify.exe", Some("queen")) };
        assert_eq!(*runner.pressed.lock().unwrap(), ["run"], "the search opened, nothing in it was pressed");
    }
}
