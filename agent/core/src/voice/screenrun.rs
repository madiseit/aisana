//! Running the screen help (T27.3-T27.6): the search, the press, the guide and the recording of a recipe. The world (the windows,
//! the clock, the mouse) and the model are traits, so every rule here is tested with fakes; `WinScreen` is the real world.

use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value;
use tokio::sync::mpsc;

use super::chatmark::{Chat, Mark};
use super::guides::{Guides, Recipe, RecipeStep};
use super::highlight::{Highlight, Highlighter};
use super::permit::{Aim, Files, LookFor, Looked, Permit, Scene, WindowId};
use super::screenagent::{Seen, Shot};
use super::screenhelp::{self, ActPlan, Finder, Guide, Step, StepError, UiAction};
use super::screentask::{self, Focused, Pending};
use super::tools::GuideCtl;
use super::ui_snapshot::{Element, Rect, Snapshot};

pub type BoxFut<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// The windows, the mouse and the clock as the screen help sees them.
pub trait Screen: Send + Sync {
    fn snapshot(&self) -> Option<Snapshot>;
    /// T73.24: what a scroll reads for its place: a window that says little is not waited for and read once more.
    fn scroll_snapshot(&self) -> Option<Snapshot> {
        self.snapshot()
    }
    /// T73.4: everything that can be pressed in the active window, however deep in its tree (for a press by name).
    fn send_buttons(&self) -> Option<Snapshot> {
        self.targets()
    }
    fn targets(&self) -> Option<Snapshot> {
        self.snapshot()
    }
    /// T75.6: the Send button that was asked about, looked at where it stands.
    fn send_button_at(&self, _at: Rect) -> Option<Snapshot> {
        self.send_buttons()
    }
    /// Lower-case exe name of the active program; empty when it cannot be told.
    fn process(&self) -> String;
    /// T73.13: `shell:AppsFolder\<AUMID>` of the app of Store inside the frame in front; else empty.
    fn app_id(&self) -> String {
        String::new()
    }
    fn foreground(&self) -> u64;
    /// T73.18: everything that types, presses or opens takes a permit and calls `permit.check(self)` as its last step.
    fn perform(&self, permit: &Permit, rect: Rect, action: UiAction) -> Result<String, String>;
    /// T80.8: chooses `option` in the drop-down list at `rect`; what the list shows then. `open` is the permit for the list,
    /// `pick` for its options, which may lie over the place of the list.
    fn choose(&self, _open: &Permit, _pick: &Permit, _rect: Rect, _option: &str) -> Result<String, String> {
        Err("unsupported".into())
    }
    /// A click in the middle of a block of text (T30.6): there is no element to invoke.
    fn click_text(&self, permit: &Permit, rect: Rect) -> Result<String, String> {
        self.perform(permit, rect, UiAction::Click)
    }
    /// T73.18: a window told apart from a later one with the same handle; the default when there is none.
    fn identity(&self, handle: u64) -> WindowId {
        WindowId { handle, pid: 0, born: 0 }
    }
    /// T73.18: the window a menu or a dropped-down list belongs to; the window itself when it is nobody else's.
    fn owner_of(&self, handle: u64) -> u64 {
        handle
    }
    /// T73.18: what the last check before an action compares. What can change fastest is read last.
    fn look(&self, of: &LookFor) -> Looked {
        let windows = of.windows.iter().map(|w| self.identity(*w)).collect();
        let at = of.point.map(|(x, y)| {
            let top = self.window_at(x, y);
            (self.identity(top), self.identity(self.owner_of(top)))
        });
        let front = self.identity(self.foreground());
        let hooked = self.tells_own_input();
        let mark = self.input_mark();
        Looked { front, at, windows, mark, hooked, esc: self.esc_down() }
    }
    fn now_ms(&self) -> u64;
    /// A new left click since the last call, where it was.
    fn click(&self) -> Option<(i32, i32)>;
    /// T78.10: whether this window is one of Aisana's own.
    fn own_window(&self, _window: u64) -> bool {
        false
    }
    /// T78.10: whether what is at this point of the screen belongs to Aisana (the island, a window of hers).
    fn own_at(&self, _at: (i32, i32)) -> bool {
        false
    }
    /// Title of the active window.
    fn title(&self) -> String {
        String::new()
    }
    /// T73.5: the recipient and the text of the message field of the active window; `None`: cannot be read.
    fn chat(&self) -> Option<Chat> {
        None
    }
    /// What has the keyboard focus.
    fn focused(&self) -> Focused {
        Focused::default()
    }
    /// T80.18: whether the focused field of this id is inside a page; `None`: it cannot be told.
    fn in_page(&self, _field: &str) -> Option<bool> {
        None
    }
    /// T80.18: the same for what lies at a point of the screen.
    fn page_at(&self, _x: i32, _y: i32) -> Option<bool> {
        None
    }
    fn type_text(&self, _permit: &Permit, _text: &str) -> Result<(), String> {
        Err("unsupported".into())
    }
    /// A key or a chord by its name ("enter", "ctrl+l").
    fn key(&self, _permit: &Permit, _key: &str) -> Result<(), String> {
        Err("unsupported".into())
    }
    fn open_app(&self, _permit: &Permit, _name: &str) -> Result<(), String> {
        Err("unsupported".into())
    }
    /// T72.10: a known folder (one of `screentask::FOLDERS`) as a window of File Explorer.
    fn open_folder(&self, _permit: &Permit, _folder: &str) -> Result<(), String> {
        Err("unsupported".into())
    }
    /// T72.10: File Explorer on a known folder with its newest file selected.
    fn show_latest(&self, _permit: &Permit, _folder: &str) -> Result<(), String> {
        Err("unsupported".into())
    }
    /// T72.12: the window with this handle (the one in front when the phrase began) brought to the front.
    fn focus_window(&self, _permit: &Permit, _handle: u64) -> Result<(), String> {
        Err("unsupported".into())
    }
    /// T72.13: the number of items of a File Explorer window and their names.
    fn search_results(&self, _handle: u64) -> Option<(usize, Vec<String>)> {
        None
    }
    /// T73.5: the names of the files of the folder a File Explorer window shows, read from the folder itself.
    fn folder_names(&self, _handle: u64) -> Option<Vec<String>> {
        None
    }
    /// T72.13: the search filter of Windows for a sort of file.
    fn kind_filter(&self, _kind: super::screensearch::Kind) -> Option<String> {
        None
    }
    /// T73.7: the known folders of the user, and opening a folder or a file by its full path.
    fn known_folders(&self) -> Vec<super::openitem::Known> {
        Vec::new()
    }
    fn open_path(&self, _permit: &Permit, _path: &std::path::Path) -> Result<bool, String> {
        Err("unsupported".into())
    }
    /// T73.6: the window class of the active window ("#32770", "ConsoleWindowClass").
    fn window_class(&self) -> String {
        String::new()
    }
    /// T73.6: the active window is the "Run" dialog of Windows.
    fn has_run_box(&self) -> bool {
        false
    }
    /// T73.6: what a File Explorer window (or the desktop) shows and what is selected in it.
    fn shell_view(&self, _handle: u64) -> Option<super::shellguard::ShellView> {
        None
    }
    /// T80.15: a reading of what the window itself tells; `None`: it tells nothing.
    fn read_tree(&self) -> Option<Vec<Seen>> {
        self.read()
    }
    /// T80.15: the words of the picture of a window that tells nothing.
    fn read_picture(&self) -> Option<Vec<Seen>> {
        None
    }
    /// T80.15: the exe that opens a web page on this PC.
    fn default_browser(&self) -> Option<String> {
        None
    }
    /// T80.7: whether the active window has a field for a password or the button that shows one; `None`: it cannot be
    /// told. A picture of such a window goes to no model.
    fn secret_field(&self) -> Option<bool> {
        let all = self.read()?;
        if all.len() > super::screenagent::MAX_READ {
            return None;
        }
        Some(all.iter().any(|s| s.password || super::ui_snapshot::is_secret(&s.element.role, &s.element.name, &s.element.automation_id)))
    }
    /// T73.6: the active window holds a password field, or it cannot be told.
    fn has_password(&self) -> bool {
        self.read().is_none_or(|s| s.iter().any(|e| e.password))
    }
    /// T73.20: called just before a command of a phrase starts a program or a page: what Windows does by itself then is
    /// not the person's (T73.19).
    fn opening(&self) {}
    /// T73.20: whether this window is what was opened. `by_title`: the name of a program in its title counts (only for a
    /// window that was not in front before the command, T73.21).
    fn shows(&self, _handle: u64, _opened: &super::play::Opened, _by_title: bool) -> bool {
        false
    }
    /// T73.22: the program of a window: the name of its exe and its app of Store; both empty when it cannot be told.
    fn program_of(&self, _handle: u64) -> (String, String) {
        (String::new(), String::new())
    }
    /// Changes when the person (or a program) touched the mouse or the keyboard.
    fn input_mark(&self) -> u64 {
        0
    }
    /// T73.13: while a task runs and this is held, `input_mark` passes over our own input and a shaking mouse.
    fn watch_input(&self) -> Option<Box<dyn Send>> {
        None
    }
    /// Whether our own input leaves `input_mark` as it is (the watch of the person's input is in place).
    fn tells_own_input(&self) -> bool {
        false
    }
    fn cursor(&self) -> (i32, i32) {
        (0, 0)
    }
    fn esc_down(&self) -> bool {
        false
    }
    /// How `open_app` starts a program by its name; the application gives it.
    fn set_opener(&self, _opener: Opener) {}
    /// T73.1: what an agent is told of the active window: also texts, values and what is switched off.
    fn read(&self) -> Option<Vec<Seen>> {
        Some(self.targets()?.elements.into_iter().map(|element| Seen { element, value: None, enabled: true, password: false }).collect())
    }
    /// T73.1: a picture of the active window; protected windows (the always protected ones and "blocked") are painted over.
    fn shot(&self, _blocked: &[String]) -> Option<Shot> {
        None
    }
    /// T73.1: the top window at a point of the screen.
    fn window_at(&self, _x: i32, _y: i32) -> u64 {
        self.foreground()
    }
    /// T73.16: the chats of the list of the messenger in front, its search box and its message field.
    fn chat_rows(&self) -> Vec<super::chats::Row> {
        Vec::new()
    }
    /// T75.8: the same three readings, left as soon as `halt` says so (Esc, the mouse, the end of the wait).
    fn chat_until(&self, _halt: &dyn Fn() -> bool) -> Option<Chat> {
        self.chat()
    }
    fn chat_rows_until(&self, _halt: &dyn Fn() -> bool) -> Vec<super::chats::Row> {
        self.chat_rows()
    }
    fn send_button_at_until(&self, at: Rect, _halt: &dyn Fn() -> bool) -> Option<Snapshot> {
        self.send_button_at(at)
    }
    fn chat_search_box(&self) -> Option<Rect> {
        None
    }
    fn chat_message_box(&self) -> Option<Rect> {
        None
    }
    /// T73.15: the other windows that show the content of the window `handle` (WebView2).
    fn content(&self, _handle: u64) -> Vec<u64> {
        Vec::new()
    }
    /// T73.1: what can be pressed at a point, else what is there.
    fn element_at(&self, x: i32, y: i32) -> Option<Element> {
        let inside = |r: &Rect| x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height;
        self.targets()?.elements.into_iter().filter(|e| inside(&e.rect)).min_by_key(|e| i64::from(e.rect.width) * i64::from(e.rect.height))
    }
    /// T80.8 p.12: selects or empties the field with the focus through UI Automation.
    fn select_all(&self, _permit: &Permit) -> Result<super::ui_snapshot::Cleared, String> {
        Ok(super::ui_snapshot::Cleared::No)
    }
    /// T80.8 p.10: where the window or panel of the browser itself lies that holds the element at this point; `None` for
    /// what belongs to a page.
    fn own_window_at(&self, _x: i32, _y: i32) -> Option<Rect> {
        None
    }
    /// A picture of the active window and its place, for a window with no elements (only with the Screen help package).
    fn picture(&self) -> Option<(String, Rect)> {
        None
    }
    /// Asks to be told on `events` that the window in front, the focus or the set of windows changed; the subscription
    /// lasts as long as what is returned. `None`: no such news here, the guide looks by itself.
    fn watch(&self, _events: mpsc::UnboundedSender<()>) -> Option<Box<dyn Send>> {
        None
    }
}

/// The model of the guide: a chat body in, the text of the answer out (`None`: no answer).
pub trait StepAsker: Send + Sync {
    fn ask(&self, body: Value) -> BoxFut<Option<String>>;
    /// How long a step is expected to take, in seconds: the island shows "~N s" while the model thinks (the slow path).
    fn eta_sec(&self) -> Option<u32> {
        None
    }
}

/// What the island shows of a guide (`GuideStepEvent`): the goal, the number of the step, the text, whether it goes on.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct GuideEvent {
    pub goal: String,
    pub step: u32,
    pub text: String,
    pub active: bool,
    /// The model is thinking about this step: the estimate in seconds (`~N s` in the island).
    #[serde(rename = "etaSec", skip_serializing_if = "Option::is_none")]
    pub eta_sec: Option<u32>,
    /// T78.10: the clicks of the person are being remembered ("remember how to ..."): there is no step to go back to.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub recording: bool,
    /// Of a guide or of a recording, not of a task that presses by itself. Not for the page.
    #[serde(skip)]
    pub guide: bool,
}

pub trait GuideSink: Send + Sync {
    fn event(&self, e: GuideEvent);
}

pub struct NoGuideSink;

impl GuideSink for NoGuideSink {
    fn event(&self, _: GuideEvent) {}
}

pub struct ScreenRun {
    pub(super) screen: Arc<dyn Screen>,
    pub(super) highlighter: Highlighter,
    guides: Guides,
    pub(super) events: Arc<dyn GuideSink>,
    danger: Vec<String>,
    finder: Mutex<Option<Finder>>,
    snapshot: Mutex<Snapshot>,
    last: Mutex<Option<Element>>,
    ctl: Mutex<Option<GuideLine>>,
    pub(super) running: AtomicBool,
    pub(super) recording: AtomicBool,
    /// T78.10: another request is on show: the guide waits on its step, with its card and highlight taken away. `turns`
    /// counts these times, so that one that began and ended between two looks is seen.
    aside: AtomicBool,
    turns: std::sync::atomic::AtomicU64,
    /// The card of the guide or of the recording is on the island.
    card_on: AtomicBool,
    /// M72: a task runs, "stop" was said, "only show", what waits for the person, the numbers on the screen.
    pub(super) task_running: Arc<AtomicBool>,
    /// T78.4: the card of the task that runs.
    pub(super) running_card: Mutex<Option<String>>,
    /// T80.7: windows (with their titles) that were seen with a password field.
    pub(super) secrets: Mutex<Vec<(u64, String)>>,
    /// T80.15: fields that were password fields: the window, its title, and what tells the field.
    pub(super) secret_fields: Mutex<Vec<(u64, String, String)>>,
    pub(super) input_watch: Mutex<Option<Box<dyn Send>>>,
    /// T73.20: the consent of a phrase of several commands, while it is carried out.
    pub(super) chain: Mutex<Option<super::permit::Held>>,
    /// T73.21: goes up with every "cancel"; and the number of the last consent of a phrase.
    pub(super) cancels: Arc<std::sync::atomic::AtomicU64>,
    pub(super) consents: std::sync::atomic::AtomicU64,
    /// T73.16: the question of a chat that waits for its answer.
    pub(super) asked: Mutex<Option<(std::time::Instant, super::chats::Talk)>>,
    /// T76.6: the files a question "which one?" was about, for the name that is chosen.
    pub(super) picks: Mutex<Option<(std::time::Instant, Vec<std::path::PathBuf>)>>,
    pub(super) stop: Arc<AtomicBool>,
    /// T73.18: goes up with every "stop": also a single action that claims nothing sees it.
    pub(super) stops: Arc<std::sync::atomic::AtomicU64>,
    pub(super) show_only: AtomicBool,
    pub(super) blocked_apps: Mutex<Vec<String>>,
    pub(super) assist_notify: Mutex<Option<Arc<dyn Fn(screentask::AssistInfo) + Send + Sync>>>,
    pub(super) pending: Mutex<Vec<(std::time::Instant, u64, Pending)>>,
    /// T73.18: with the window they were read in, and where a press of each goes (`None`: something covered it).
    pub(super) numbers: Mutex<Option<(Scene, Vec<(Element, Option<Aim>)>)>>,
    pub(super) settle: Duration,
    pub(super) tick: Duration,
    pub(super) before_click: Duration,
    /// T72.11: how long a browser that was just opened is waited for (window in front, address bar in the tree).
    pub(super) open_wait: Duration,
    /// T75.8: how long the field is looked at after a send, and how long the chat that was asked for is waited for.
    pub(super) sent_wait: Duration,
    pub(super) chat_total: Duration,
    poll: Duration,
    quiet_look: Duration,
    safety_look: Duration,
}

/// T78.10: how a running guide or recording is spoken to.
struct GuideLine {
    tx: mpsc::UnboundedSender<GuideCtl>,
    /// Ends a guide at once, whatever it waits for (the model may think for a minute): with these words. Gone: it is
    /// ending already.
    halt: Option<tokio::sync::oneshot::Sender<&'static str>>,
    /// Ended by Esc or by a new guide: nothing is said about it.
    quiet: bool,
}

/// The right to run a guide or a recording (`ScreenRun::claim_guide`, `claim_record`).
pub struct GuideClaim {
    rx: mpsc::UnboundedReceiver<GuideCtl>,
    halt: tokio::sync::oneshot::Receiver<&'static str>,
}

/// How a guide or a recording ended; `quiet`: nobody is told.
pub struct GuideEnd {
    pub result: Result<String, String>,
    pub quiet: bool,
}

/// Frees the screen when a guide or a recording is over, also when it is cut off or panics.
struct GuideOver<'a>(&'a ScreenRun);

impl Drop for GuideOver<'_> {
    fn drop(&mut self) {
        self.0.take_card_away();
        self.0.free_guide();
    }
}

/// The step of a guide after another request was over.
struct Resumed {
    snap: Snapshot,
    /// Its element was found again and is highlighted.
    lit: bool,
    turn: u64,
}

/// T30.5: the guide wakes this often while it waits for the person (cheap: the highlight and the news of UI Automation);
/// it is also the least time between two readings of the window.
const POLL: Duration = Duration::from_millis(400);
/// T78.10: how soon a guide notices that the request it made room for is over.
const ASIDE_POLL: Duration = Duration::from_millis(100);
/// How long a click is let settle.
const SETTLE: Duration = Duration::from_millis(250);
/// Without news from UI Automation the window is read this often.
const QUIET_LOOK: Duration = Duration::from_secs(1);
/// With news arriving it is read when there is some, and this often anyway (a change nobody announced).
const SAFETY_LOOK: Duration = Duration::from_secs(5);

impl ScreenRun {
    pub fn new(screen: Arc<dyn Screen>, highlighter: Highlighter, guides: Guides, events: Arc<dyn GuideSink>, danger: Vec<String>) -> ScreenRun {
        ScreenRun {
            screen,
            highlighter,
            guides,
            events,
            danger,
            finder: Mutex::new(None),
            snapshot: Mutex::new(Snapshot::default()),
            last: Mutex::new(None),
            ctl: Mutex::new(None),
            running: AtomicBool::new(false),
            recording: AtomicBool::new(false),
            aside: AtomicBool::new(false),
            turns: Default::default(),
            card_on: AtomicBool::new(false),
            task_running: Arc::default(),
            running_card: Mutex::new(None),
            secrets: Mutex::default(),
            secret_fields: Mutex::default(),
            input_watch: Mutex::new(None),
            chain: Mutex::new(None),
            cancels: Arc::default(),
            consents: Default::default(),
            asked: Mutex::new(None),
            picks: Mutex::new(None),
            stop: Arc::default(),
            stops: Arc::default(),
            show_only: AtomicBool::new(false),
            blocked_apps: Mutex::new(Vec::new()),
            assist_notify: Mutex::new(None),
            pending: Mutex::new(Vec::new()),
            numbers: Mutex::new(None),
            tick: screentask::TICK,
            before_click: screentask::STILL,
            open_wait: Duration::from_secs(3),
            sent_wait: Duration::from_secs(8),
            chat_total: Duration::from_secs(20),
            poll: POLL,
            settle: SETTLE,
            quiet_look: QUIET_LOOK,
            safety_look: SAFETY_LOOK,
        }
    }

    /// Other timing (tests).
    pub fn with_timing(mut self, poll: Duration, settle: Duration) -> ScreenRun {
        (self.poll, self.settle, self.quiet_look, self.safety_look) = (poll, settle, poll, poll);
        (self.tick, self.before_click) = (poll, settle);
        self.open_wait = settle * 12;
        self.sent_wait = settle * 20;
        self
    }

    /// T75.8: other limits of the waits of a chat (tests).
    pub fn with_chat_waits(mut self, sent: Duration, total: Duration) -> ScreenRun {
        (self.sent_wait, self.chat_total) = (sent, total);
        self
    }

    /// Other intervals of the readings (tests).
    pub fn with_looks(mut self, quiet: Duration, safety: Duration) -> ScreenRun {
        (self.quiet_look, self.safety_look) = (quiet, safety);
        self
    }

    pub(super) fn danger_words(&self) -> Vec<&str> {
        screenhelp::all_danger_words().iter().map(String::as_str).chain(self.danger.iter().map(String::as_str)).collect()
    }

    pub fn set_opener(&self, opener: Opener) {
        self.screen.set_opener(opener);
    }

    pub fn guides(&self) -> &Guides {
        &self.guides
    }

    fn show(&self, e: &Element, text: &str, step: Option<u32>) {
        *self.last.lock().unwrap() = Some(e.clone());
        self.highlighter.show(Highlight { rect: e.rect, text: text.to_string(), step, total: None, badges: Vec::new() }, self.screen.now_ms(), self.screen.foreground());
    }

    // ---- T27.3 --------------------------------------------------------------------------------------------------

    /// "Where is ...?": highlights the best element; `None` is "not that one": the next candidate of the same search.
    pub fn find(&self, query: Option<&str>) -> Result<String, String> {
        let id = match query {
            Some(q) => {
                let snap = self.guarded_read(|| self.screen.targets())?.ok_or("Cannot read this window")?;
                let finder = Finder::new(&snap, q);
                let id = finder.current();
                *self.snapshot.lock().unwrap() = snap;
                *self.finder.lock().unwrap() = Some(finder);
                id.ok_or("Did not find it on the screen")?
            }
            None => self.finder.lock().unwrap().as_mut().and_then(Finder::advance).ok_or("No other candidates")?,
        };
        let e = self.snapshot.lock().unwrap().get(id).cloned().ok_or("Did not find it on the screen")?;
        self.show(&e, &e.name, None);
        Ok(format!("Here: {}", e.name))
    }

    // ---- T27.4 --------------------------------------------------------------------------------------------------

    /// Presses, scrolls or closes a tab. "This" is the element highlighted last. What is dangerous is found first and then asked about
    /// (`ask_press`); the press comes from `confirmed` after the "yes".
    pub fn act(&self, target: Option<&str>, action: UiAction) -> Result<String, String> {
        self.act_for(self.consent(self.ticket(false)), target, action)
    }

    /// The same as a command that carries its consent (T73.21).
    pub fn act_for(&self, consent: super::permit::Consent, target: Option<&str>, action: UiAction) -> Result<String, String> {
        // T73.18: the request begins here; what the person does from now on stops the press.
        let _watching = self.watch_one();
        // T73.20: inside a phrase of several commands its one consent holds, and the window it was given for.
        let held = self.held_by(consent)?;
        let grant = held.map_or_else(|| self.command_grant(consent), |(grant, _, _)| grant);
        let scene = self.scene();
        if held.is_some_and(|(_, front, lost)| lost || front != scene.front) {
            return Err(super::permit::CHANGED.into());
        }
        if action == UiAction::CloseTab {
            return self.screen.perform(&self.permit(&grant, &scene), Rect::default(), action);
        }
        let scrolls = matches!(action, UiAction::ScrollDown | UiAction::ScrollUp);
        let window = self.screen.foreground();
        // T73.6: a protected window, a console and the Run dialog are not pressed in.
        if self.shielded(&self.screen.process(), &self.screen.title()).is_some() {
            return Err(super::shellguard::NO_COMMAND_LINE.into());
        }
        let snap = self
            .guarded_read(|| {
                if scrolls {
                    self.screen.scroll_snapshot()
                } else if target.is_some_and(screenhelp::is_send) {
                    self.screen.send_buttons()
                } else {
                    self.screen.targets()
                }
            })?
            .ok_or(if target.is_some_and(screenhelp::is_send) { screentask::UNSENT } else { "Cannot read this window" })?;
        if self.screen.foreground() != window {
            return Err("The window changed, nothing was pressed".into());
        }
        let last_id = self.last.lock().unwrap().as_ref().and_then(|l| RecipeStep::of(l).find(&snap).map(|e| e.id));
        if scrolls && target.is_none() {
            // Scrolling needs a place: the last highlight, or the middle of what the window shows.
            let at = last_id.and_then(|i| snap.get(i)).map(|e| e.rect).or_else(|| snap.elements.first().map(|e| e.rect)).ok_or("Nothing to scroll")?;
            let aim = self.aim_at(&scene, at)?;
            return self.screen.perform(&self.permit(&grant, &scene).on(aim), at, action);
        }
        // T72.2: "press 7" while the numbers are shown.
        if let Some(e) = target.and_then(screentask::said_number).and_then(|n| self.numbered(n)) {
            let (e, read_in, aim) = e?;
            if self.show_only() {
                self.show(&e, &e.name, None);
                return Ok(format!("Here: {}", e.name));
            }
            if action.presses() {
                if let Some(asked) = self.guard_press(&e, action, false, &read_in)? {
                    return Ok(asked);
                }
            }
            self.highlighter.clear();
            // As the numbers were read: the same window, the same content of it, the same window at the place.
            let aim = aim.ok_or(super::permit::CHANGED)?;
            return self.screen.perform(&self.permit(&grant, &read_in).on(aim), e.rect, action);
        }
        // Scrolling presses nothing.
        let danger = if scrolls { Vec::new() } else { self.danger_words() };
        let plan = screenhelp::plan_act(&snap, target, last_id, &danger);
        if !cfg!(test) {
            // The role and the program only: a name may be the name of a chat.
            let role = match &plan {
                ActPlan::Do(id) | ActPlan::NeedsConfirm { id, .. } => snap.get(*id).map_or("nothing", |e| e.role.as_str()),
                ActPlan::NotFound => "nothing",
            };
            super::mic::log_line(&format!("ui_act: found {role} among {} in {}, asks={}", snap.elements.len(), self.screen.process(), matches!(plan, ActPlan::NeedsConfirm { .. })));
        }
        if let ActPlan::Do(id) | ActPlan::NeedsConfirm { id, .. } = &plan {
            if action.presses() && !self.show_only() {
                if let Some(e) = snap.get(*id) {
                    if let Some(asked) = self.guard_press(e, action, target.is_some_and(screentask::pays), &scene)? {
                        return Ok(asked);
                    }
                }
            }
        }
        match plan {
            // T72.4: only shown, never pressed.
            ActPlan::Do(id) | ActPlan::NeedsConfirm { id, .. } if self.show_only() => {
                let e = snap.get(id).cloned().ok_or("Not found on the screen")?;
                self.show(&e, &e.name, None);
                Ok(format!("Here: {}", e.name))
            }
            ActPlan::Do(id) => {
                let e = snap.get(id).cloned().ok_or("Not found on the screen")?;
                self.highlighter.clear();
                let permit = self.permit(&grant, &scene).on(self.aim_at(&scene, e.rect)?);
                let done = if e.role == "text" && action == UiAction::Click { self.screen.click_text(&permit, e.rect) } else { self.screen.perform(&permit, e.rect, action) };
                *self.last.lock().unwrap() = None;
                done
            }
            ActPlan::NeedsConfirm { id, .. } => {
                let e = snap.get(id).cloned().ok_or("Not found on the screen")?;
                let chat = screenhelp::is_send(&e.name).then(|| self.screen.chat()).flatten();
                if self.screen.foreground() != window {
                    return Err("The window changed, nothing was pressed".into());
                }
                self.show(&e, &e.name, None);
                Ok(self.ask_press(&e, action, target.is_some_and(screentask::pays), chat, &scene))
            }
            ActPlan::NotFound => Err("Did not find it on the screen".into()),
        }
    }

    /// T73.10: the one admission to a press by name or by number, with the same questions as a step of a task.
    /// T73.6: a press that would give a command line is refused; one that starts something waits for a press by hand.
    /// `scene`: the window the element was read in; T73.18: the press after the "yes" must find that very window.
    pub(super) fn guard_press(&self, e: &Element, action: UiAction, pays_said: bool, scene: &Scene) -> Result<Option<String>, String> {
        let planned = screentask::Planned::Click { step: RecipeStep::of(e), id: 0 };
        if let Some(why) = self.refusal(&planned) {
            return Err(why.into());
        }
        let Some(what) = self.opens(&planned) else {
            // Sending, deleting, submitting, paying.
            if self.must_ask(&planned, "", false, None).is_none() {
                return Ok(None);
            }
            let (window, chat) = (self.screen.foreground(), screenhelp::is_send(&e.name).then(|| self.screen.chat()).flatten());
            if self.screen.foreground() != window {
                return Err("The window changed, nothing was pressed".into());
            }
            self.show(e, &e.name, None);
            return Ok(Some(self.ask_press(e, action, pays_said, chat, scene)));
        };
        let (process, title, window) = (self.screen.process(), self.screen.title(), self.screen.foreground());
        let place = screentask::place_line(&title, &process);
        let files = self.files_of(&planned);
        let mark = Some(self.target_mark(window, &what, &planned));
        self.show(e, &e.name, None);
        let slot = self.keep(Pending::Act { step: RecipeStep::of(e), at: e.rect, action, process, window, title, mark, scene: scene.clone(), files });
        Ok(Some(screentask::Ask { kind: "open", what, place, press_only: true, slot }.encode()))
    }

    /// Nothing is pressed yet: the press is kept and the question goes back. `pays`: the words of the user speak of paying.
    /// `chat`: where a message goes, when the press sends one (T73.5).
    pub(super) fn ask_press(&self, e: &Element, action: UiAction, pays: bool, chat: Option<Chat>, scene: &Scene) -> String {
        let (process, title, window) = (self.screen.process(), self.screen.title(), self.screen.foreground());
        let place = match &chat {
            Some(c) => screentask::place_of(&c.to, &process),
            None if screenhelp::is_send(&e.name) => screentask::place_line(&title, &process),
            None if title.trim().is_empty() => process.clone(),
            None => title.chars().take(60).collect(),
        };
        // T73.20: before the send button the question shows the text that will go, from the reading its mark is taken from.
        let (kind, what) = if screenhelp::is_send(&e.name) && e.role == "button" {
            match chat.as_ref().map(|c| c.draft.trim()).filter(|d| !d.is_empty()) {
                Some(draft) => ("send", screentask::message_shown(draft)),
                None => ("unread", String::new()),
            }
        } else {
            ("press", e.name.clone())
        };
        let mark = chat.map(|c| Mark::of_chat(window, &c, ""));
        let files: Files = self.files_of(&screentask::Planned::Click { step: RecipeStep::of(e), id: 0 });
        let slot = self.keep(Pending::Act { step: RecipeStep::of(e), at: e.rect, action, process, window, title, mark, scene: scene.clone(), files });
        screentask::Ask { kind, what, place, press_only: pays || screentask::pays(&e.name), slot }.encode()
    }

    // ---- T27.5 --------------------------------------------------------------------------------------------------

    /// "Next", "back", "stop", "done" for the guide or the recording that is running.
    pub fn control(&self, kind: GuideCtl) -> Result<String, String> {
        self.steer(kind, false)
    }

    /// T78.10: ends the guide or the recording at once and without a word (Esc, a new guide); `false`: there is none.
    pub fn stop_guide(&self) -> bool {
        self.steer(GuideCtl::Stop, true).is_ok()
    }

    fn steer(&self, kind: GuideCtl, quiet: bool) -> Result<String, String> {
        let none = || "No guide is running".to_string();
        let mut line = self.ctl.lock().unwrap();
        let line = line.as_mut().filter(|l| l.halt.is_some()).ok_or_else(none)?;
        if matches!(kind, GuideCtl::Stop | GuideCtl::Done) {
            line.quiet = quiet;
            let halt = line.halt.take().ok_or_else(none)?;
            if self.running.load(Ordering::SeqCst) {
                return halt.send(if kind == GuideCtl::Done { "Done" } else { "Stopped" }).map(|_| "OK".into()).map_err(|_| none());
            }
        }
        line.tx.send(kind).map(|_| "OK".into()).map_err(|_| none())
    }

    /// A guide or a recording of one that is not ending.
    pub fn is_guiding(&self) -> bool {
        self.ctl.lock().unwrap().as_ref().is_some_and(|l| l.halt.is_some())
    }

    /// T78.10: the clicks of the person are being remembered.
    pub fn is_recording(&self) -> bool {
        self.recording.load(Ordering::SeqCst) && self.is_guiding()
    }

    pub fn task_running(&self) -> bool {
        self.task_running.load(Ordering::SeqCst)
    }

    pub fn is_running(&self) -> bool {
        self.is_guiding() || self.task_running.load(Ordering::Relaxed) || self.has_paused_task()
    }

    // ---- T78.10: a guide beside the other requests ----------------------------------------------------------------

    /// Told with every change of the voice requests: `true` while one is on show.
    pub fn set_aside(&self, on: bool) {
        if !self.aside.swap(on, Ordering::SeqCst) && on {
            self.turns.fetch_add(1, Ordering::SeqCst);
        }
    }

    /// Whether something else has the island now: a request, a task that presses by itself or one on pause.
    fn is_aside(&self) -> bool {
        self.aside.load(Ordering::SeqCst) || self.task_running() || self.has_paused_task()
    }

    fn turn(&self) -> u64 {
        self.turns.load(Ordering::SeqCst)
    }

    /// The card and the highlight of the guide make room for what is asked now; the guide itself waits. May be called at
    /// any time and by anyone who takes the island.
    pub fn take_card_away(&self) {
        if self.card_on.swap(false, Ordering::SeqCst) {
            self.highlighter.clear();
            self.events.event(GuideEvent { guide: true, ..Default::default() });
        }
    }

    fn put_card(&self, e: GuideEvent) {
        self.card_on.store(true, Ordering::SeqCst);
        self.events.event(GuideEvent { active: true, guide: true, ..e });
        // Something took the island in this very moment.
        if self.is_aside() {
            self.take_card_away();
        }
    }

    /// The current step on the island, and highlighted when `at` says where it is; whether it is highlighted.
    fn put_step(&self, guide: &Guide, at: Option<&Element>) -> bool {
        let Some((_, say)) = guide.current() else { return false };
        let step = guide.step_number() as u32;
        self.put_card(GuideEvent { goal: guide.goal.clone(), step, text: say.clone(), ..Default::default() });
        let Some(e) = at.filter(|_| !self.is_aside()) else { return false };
        self.show(e, say, Some(step));
        if self.is_aside() {
            self.highlighter.clear();
            return false;
        }
        true
    }

    /// The person is in a window of Aisana (writes to her, presses a button), not in the one the guide is about.
    fn own_in_front(&self, home: u64) -> bool {
        let front = self.screen.foreground();
        front != home && self.screen.own_window(front)
    }

    /// Between two steps: the window is read only when nothing else is going on. `home` is 0 before the first step.
    async fn wait_for_turn(&self, home: u64) {
        while self.is_aside() || home != 0 && self.own_in_front(home) {
            tokio::time::sleep(self.poll.min(ASIDE_POLL)).await;
        }
    }

    /// Another request came between: the guide stays on this step until that one is over and the window of the step is in
    /// front again, whatever was opened meanwhile. `None`: "next" was said.
    async fn hold_step(&self, guide: &mut Guide, home: u64, rx: &mut mpsc::UnboundedReceiver<GuideCtl>) -> Option<Resumed> {
        self.take_card_away();
        loop {
            tokio::select! {
                c = rx.recv() => match c {
                    Some(GuideCtl::Back) => {
                        guide.back();
                        self.take_card_away();
                    }
                    _ => return None,
                },
                _ = tokio::time::sleep(self.poll.min(ASIDE_POLL)) => {}
            }
            if self.is_aside() {
                continue;
            }
            let turn = self.turn();
            if self.screen.foreground() == home {
                if let Some(snap) = self.guarded_read(|| self.screen.snapshot()).ok().flatten() {
                    let at = guide.current().and_then(|(e, _)| RecipeStep::of(e).find(&snap)).cloned();
                    let lit = self.put_step(guide, at.as_ref());
                    return Some(Resumed { snap, lit, turn });
                }
                tokio::time::sleep(self.poll).await;
            }
            // The card is there also while the person is elsewhere: "next", "back" and "stop" are at hand.
            if !self.card_on.load(Ordering::SeqCst) {
                self.put_step(guide, None);
            }
        }
    }

    /// The right to guide; an error while a guide, a recording or a task runs.
    pub fn claim_guide(&self) -> Result<GuideClaim, String> {
        self.claim_line(&self.running)
    }

    pub fn claim_record(&self) -> Result<GuideClaim, String> {
        self.claim_line(&self.recording)
    }

    fn claim_line(&self, what: &AtomicBool) -> Result<GuideClaim, String> {
        let mut line = self.ctl.lock().unwrap();
        if self.running.load(Ordering::SeqCst) || self.recording.load(Ordering::SeqCst) || self.task_running() {
            return Err("A guide is already running".into());
        }
        what.store(true, Ordering::SeqCst);
        let ((tx, rx), (halt, halted)) = (mpsc::unbounded_channel(), tokio::sync::oneshot::channel());
        *line = Some(GuideLine { tx, halt: Some(halt), quiet: false });
        Ok(GuideClaim { rx, halt: halted })
    }

    /// Gives a claim back.
    pub fn free_guide(&self) {
        let mut line = self.ctl.lock().unwrap();
        *line = None;
        self.running.store(false, Ordering::SeqCst);
        self.recording.store(false, Ordering::SeqCst);
    }

    /// A new guide takes the place of the one that runs: that one ends without a word. It is waited for: reading a big
    /// window cannot be cut off.
    pub async fn replace_guide(&self) {
        if self.recording.load(Ordering::SeqCst) {
            return;
        }
        self.stop_guide();
        for _ in 0..500 {
            if !self.running.load(Ordering::SeqCst) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    fn ended(&self, result: Result<String, String>) -> GuideEnd {
        GuideEnd { result, quiet: self.ctl.lock().unwrap().as_ref().is_some_and(|l| l.quiet) }
    }

    /// The guide: at most 15 steps. A saved recipe of this goal in this program goes first and without the model; a step that is not in
    /// the window hands over to the model. Returns the closing words.
    pub async fn guide(&self, goal: &str, lang_name: &str, asker: &dyn StepAsker) -> Result<String, String> {
        let claim = self.claim_guide()?;
        self.run_guide(claim, goal, lang_name, asker).await.result
    }

    /// The same for a claim that is held already.
    pub async fn run_guide(&self, claim: GuideClaim, goal: &str, lang_name: &str, asker: &dyn StepAsker) -> GuideEnd {
        let over = GuideOver(self);
        let GuideClaim { mut rx, halt } = claim;
        let result = tokio::select! {
            biased;
            Ok(how) = halt => Ok(how.to_string()),
            out = self.guide_loop(goal, lang_name, asker, &mut rx) => out,
        };
        let end = self.ended(result);
        drop(over);
        end
    }

    /// The answer of the model for the next step; its card says that it thinks, and comes back when it had to make room.
    async fn ask_step(&self, asker: &dyn StepAsker, body: Value, goal: &str, step: u32) -> Option<String> {
        let mut answer = asker.ask(body);
        loop {
            if !self.is_aside() && !self.card_on.load(Ordering::SeqCst) {
                self.put_card(GuideEvent { goal: goal.into(), step, eta_sec: asker.eta_sec(), ..Default::default() });
            }
            tokio::select! {
                biased;
                content = &mut answer => return content,
                _ = tokio::time::sleep(ASIDE_POLL) => {}
            }
        }
    }

    async fn guide_loop(&self, goal: &str, lang_name: &str, asker: &dyn StepAsker, rx: &mut mpsc::UnboundedReceiver<GuideCtl>) -> Result<String, String> {
        let mut guide = Guide::new(goal);
        // T78.10: the window of the step.
        let mut home = 0;
        self.wait_for_turn(home).await;
        let process = self.screen.process();
        let recipe: Option<Recipe> = self.guides.find(goal, &process);
        let mut from_recipe = recipe.as_ref().map(|r| (r.id.clone(), r.steps.clone(), 0usize));
        while !guide.finished() {
            self.wait_for_turn(home).await;
            let mut turn = self.turn();
            home = self.screen.foreground();
            let mut snap = self.guarded_read(|| self.screen.snapshot())?.ok_or("Cannot read this window")?;
            if snap.elements.is_empty() {
                return Err("Cannot see any buttons in this window".into());
            }
            // 1. The recipe, step by step, each checked in the live window.
            let mut next: Option<(Element, String)> = None;
            if let Some((id, steps, at)) = from_recipe.as_mut() {
                match steps.get(*at).and_then(|s| s.find(&snap)) {
                    Some(e) => {
                        next = Some((e.clone(), e.name.clone()));
                        *at += 1;
                        if *at == steps.len() {
                            self.guides.used(id);
                        }
                    }
                    None if *at < steps.len() => from_recipe = None,
                    None => {}
                }
            }
            // 2. The model: only an id of this snapshot.
            if next.is_none() {
                let body = screenhelp::step_request_body(goal, &snap, lang_name, &guide.done_names());
                // The model takes seconds: the card shows "~N s" for as long as it thinks.
                self.card_on.store(false, Ordering::SeqCst);
                let mut tries = 0;
                loop {
                    let Some(content) = self.ask_step(asker, body.clone(), goal, guide.step_number() as u32 + 1).await else { return Err("The assistant did not answer".into()) };
                    match screenhelp::parse_step(&content, &snap) {
                        Ok(Step::Element { id, say }) => {
                            let e = snap.get(id).cloned().ok_or("Bad step")?;
                            next = Some((e, say));
                            break;
                        }
                        Ok(Step::Done { say }) => return Ok(if say.is_empty() { "Done".into() } else { say }),
                        Ok(Step::NotHere { say }) => return Err(if say.is_empty() { "Open the program you need".into() } else { say }),
                        Err(StepError::OutsideSnapshot | StepError::Unreadable) => {
                            tries += 1;
                            if tries >= 2 {
                                return Err("The assistant could not choose a step".into());
                            }
                        }
                    }
                }
            }
            let (e, say) = next.ok_or("No step")?;
            if !guide.push(e.clone(), say) {
                break;
            }
            // T78.10: another request, or a window of Aisana: the step waits for its own window.
            let mut away = self.is_aside() || self.turn() != turn || self.own_in_front(home);
            let mut lit = !away && self.put_step(&guide, Some(&e));
            // 3. Wait for the person: the highlight ends (a click on it, another window), the window changes, "next", "back", "stop".
            let mut last_action = self.screen.now_ms();
            let (news, mut changes) = mpsc::unbounded_channel();
            let _watch = self.screen.watch(news);
            // `heard`: this program announces its changes. `pending`: an announced one has not been looked at.
            let (mut heard, mut pending, mut looked) = (false, false, tokio::time::Instant::now());
            // The tick runs on however much news arrives.
            let mut tick = tokio::time::interval_at(tokio::time::Instant::now() + self.poll, self.poll);
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                if away || self.is_aside() || self.turn() != turn {
                    let Some(back) = self.hold_step(&mut guide, home, rx).await else { break };
                    // What changed meanwhile is not a step the person did.
                    (snap, lit, turn, away) = (back.snap, back.lit, back.turn, false);
                    (pending, looked, last_action) = (false, tokio::time::Instant::now(), self.screen.now_ms());
                    continue;
                }
                tokio::select! {
                    c = rx.recv() => match c {
                        Some(GuideCtl::Stop) | None => { guide.stop(); break; }
                        Some(GuideCtl::Done) => return Ok("Done".into()),
                        Some(GuideCtl::Next) => break,
                        Some(GuideCtl::Back) => {
                            let previous = guide.back().map(|(e, _)| e.clone());
                            lit = self.put_step(&guide, previous.as_ref());
                            last_action = self.screen.now_ms();
                        }
                    },
                    Some(()) = changes.recv() => {
                        // A burst of events is one piece of news.
                        while changes.try_recv().is_ok() {}
                        (heard, pending) = (true, true);
                    }
                    _ = tick.tick() => {
                        let now = self.screen.now_ms();
                        let gone = lit && self.highlighter.current().is_none();
                        away = self.is_aside() || self.turn() != turn || self.own_in_front(home);
                        if away {
                            continue;
                        }
                        if gone {
                            break;
                        }
                        let every = if heard { self.safety_look } else { self.quiet_look };
                        // A window read from its picture (T30.6) is not read again while waiting: the text of a game or
                        // a video differs every time. The click on the highlight or "next" ends the step.
                        if !snap.text && (pending || looked.elapsed() >= every) {
                            (pending, looked) = (false, tokio::time::Instant::now());
                            let differs = self.guarded_read(|| self.screen.snapshot()).ok().flatten().is_some_and(|s| changed(&snap, &s));
                            // A request that began while the window was read may be what changed it.
                            if differs && !self.is_aside() && self.turn() == turn {
                                break;
                            }
                        }
                        if lit && screenhelp::needs_repeat(last_action, now) {
                            let at = guide.current().map(|(e, _)| e.clone());
                            lit = self.put_step(&guide, at.as_ref());
                            last_action = now;
                        }
                    }
                }
            }
            if guide.is_stopped() {
                return Ok("Stopped".into());
            }
            // The window needs a moment to show what the click opened.
            tokio::time::sleep(self.settle).await;
        }
        Ok(if guide.is_stopped() { "Stopped".into() } else { "That is as far as I can guide".into() })
    }

    // ---- T27.6: recording ---------------------------------------------------------------------------------------

    /// "Remember how to <goal>": the clicks of the person become the steps until "done"; then the recipe is saved.
    pub async fn record(&self, goal: &str) -> Result<String, String> {
        let claim = self.claim_record()?;
        self.run_record(claim, goal, "").await.result
    }

    /// The same for a claim that is held already. `note` is what the card says while it records.
    pub async fn run_record(&self, claim: GuideClaim, goal: &str, note: &str) -> GuideEnd {
        let over = GuideOver(self);
        let mut rx = claim.rx;
        let mut process = self.screen.process();
        // T78.10: asked for in a window of Aisana: the recipe is about the program of the first click.
        let mut asked_here = self.screen.own_window(self.screen.foreground());
        let mut steps: Vec<RecipeStep> = Vec::new();
        let result = loop {
            tokio::select! {
                c = rx.recv() => match c {
                    Some(GuideCtl::Done) => break self.guides.save(goal, &process, steps.clone(), "now").map(|_| super::worded::recipe_saved(goal)),
                    Some(GuideCtl::Stop) | None => break Err("Recording cancelled".to_string()),
                    _ => {}
                },
                _ = tokio::time::sleep(Duration::from_millis(100)) => {
                    if !self.is_aside() && !self.card_on.load(Ordering::SeqCst) {
                        self.put_card(GuideEvent { goal: goal.into(), step: 1, text: note.into(), recording: true, ..Default::default() });
                    }
                    // T78.10: a click on Aisana (the island is over the program, the window in front stays) is no step.
                    if let Some((x, y)) = self.screen.click().filter(|at| !self.screen.own_at(*at)) {
                        // The names of a protected window never get into a recipe.
                        if let Ok(Some(snap)) = self.guarded_read(|| self.screen.snapshot()) {
                            // The smallest element under the click.
                            let hit = snap.elements.iter().filter(|e| x >= e.rect.x && x < e.rect.x + e.rect.width && y >= e.rect.y && y < e.rect.y + e.rect.height).min_by_key(|e| e.rect.width * e.rect.height);
                            if let Some(e) = hit {
                                if std::mem::take(&mut asked_here) {
                                    process = self.screen.process();
                                }
                                if steps.len() < super::guides::MAX_RECIPE_STEPS {
                                    steps.push(RecipeStep::of(e));
                                }
                            }
                        }
                    }
                }
            }
        };
        let end = self.ended(result);
        drop(over);
        end
    }
}

/// Whether the window changed: the elements and their names, not their places. A reading that was cut (a big window and
/// the deadline) ends at another element every time: only what both readings reached is compared.
fn changed(before: &Snapshot, after: &Snapshot) -> bool {
    let same = |a: &Element, b: &Element| (&a.role, &a.name, &a.automation_id) == (&b.role, &b.name, &b.automation_id);
    let whole = !before.truncated && !after.truncated;
    (whole && before.elements.len() != after.elements.len()) || after.elements.is_empty() || before.elements.iter().zip(&after.elements).any(|(a, b)| !same(a, b))
}
/// The real windows.
/// The names of the programs that can be opened, and the start of one of them; the application gives it.
/// `gate` is the permit's check: it is called right before the program is started.
pub type Opener = Arc<dyn Fn(&str, &dyn Fn() -> Result<(), String>) -> Result<(), String> + Send + Sync>;

pub struct WinScreen {
    started: std::time::Instant,
    was_down: AtomicBool,
    opener: Mutex<Option<Opener>>,
}

impl WinScreen {
    pub fn new() -> WinScreen {
        WinScreen { started: std::time::Instant::now(), was_down: AtomicBool::new(false), opener: Mutex::new(None) }
    }
}

impl Default for WinScreen {
    fn default() -> Self {
        WinScreen::new()
    }
}

/// T30.6: a window that says almost nothing about itself is read from its picture.
fn or_picture(found: Option<Snapshot>) -> Option<Snapshot> {
    if found.as_ref().is_none_or(|s| s.elements.len() < super::ocr::FEW) {
        if let Some(read) = super::ocr::active_window(found.clone().unwrap_or_default()) {
            return Some(read);
        }
    }
    found
}

/// Elements with no values of their own.
fn as_seen(elements: Vec<Element>) -> Vec<Seen> {
    elements.into_iter().map(|element| Seen { element, value: None, enabled: true, password: false }).collect()
}

impl Screen for WinScreen {
    fn send_buttons(&self) -> Option<Snapshot> {
        super::ui_snapshot::send_buttons()
    }
    fn send_button_at(&self, at: Rect) -> Option<Snapshot> {
        super::ui_snapshot::send_button_at(at)
    }
    fn snapshot(&self) -> Option<Snapshot> {
        or_picture(super::ui_snapshot::active_window())
    }
    fn scroll_snapshot(&self) -> Option<Snapshot> {
        or_picture(super::ui_snapshot::active_window_once())
    }
    fn targets(&self) -> Option<Snapshot> {
        // A window that says almost nothing about itself is read as before (from its picture).
        super::ui_snapshot::pressable().filter(|s| s.elements.len() >= super::ocr::FEW).or_else(|| or_picture(super::ui_snapshot::active_window_once()))
    }
    fn click_text(&self, permit: &Permit, rect: Rect) -> Result<String, String> {
        super::ui_snapshot::click_centre(rect, &|| permit.check(self))
    }
    fn process(&self) -> String {
        super::winops::program_of(super::winops::foreground_handle()).exe
    }
    fn app_id(&self) -> String {
        super::winops::program_of(super::winops::foreground_handle()).app
    }
    fn foreground(&self) -> u64 {
        super::winops::foreground_handle()
    }
    fn perform(&self, permit: &Permit, rect: Rect, action: UiAction) -> Result<String, String> {
        super::ui_snapshot::perform(rect, action, &|| permit.check(self))
    }
    fn choose(&self, open: &Permit, pick: &Permit, rect: Rect, option: &str) -> Result<String, String> {
        super::ui_snapshot::choose(rect, option, &|| open.check(self), &|| pick.check(self))
    }
    fn identity(&self, handle: u64) -> WindowId {
        super::winops::window_identity(handle)
    }
    fn owner_of(&self, handle: u64) -> u64 {
        super::winops::owner_window(handle)
    }
    fn now_ms(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }
    fn click(&self) -> Option<(i32, i32)> {
        let (down, at) = super::winops::left_button_and_cursor();
        let was = self.was_down.swap(down, Ordering::Relaxed);
        (down && !was).then_some(at)
    }
    fn own_window(&self, window: u64) -> bool {
        window != 0 && super::winops::window_identity(window).pid == std::process::id()
    }
    fn own_at(&self, (x, y): (i32, i32)) -> bool {
        self.own_window(super::winops::window_at(x, y))
    }
    fn watch(&self, events: mpsc::UnboundedSender<()>) -> Option<Box<dyn Send>> {
        super::uia_events::watch(None, events).map(|w| Box::new(w) as Box<dyn Send>)
    }
    fn title(&self) -> String {
        super::screenkeys::title()
    }
    fn known_folders(&self) -> Vec<super::openitem::Known> {
        super::openitem::known_folders()
    }
    fn open_path(&self, permit: &Permit, path: &std::path::Path) -> Result<bool, String> {
        super::openitem::open_path(path, &|| permit.check(self), &|| permit.check_switch(self))
    }
    fn window_class(&self) -> String {
        super::shellguard::window_class()
    }
    fn has_run_box(&self) -> bool {
        super::shellguard::has_run_box()
    }
    fn shell_view(&self, handle: u64) -> Option<super::shellguard::ShellView> {
        super::shellguard::shell_view(handle)
    }
    fn chat(&self) -> Option<Chat> {
        super::chatmark::read()
    }
    fn chat_rows(&self) -> Vec<super::chats::Row> {
        super::ui_snapshot::chat_rows()
    }
    fn chat_until(&self, halt: &dyn Fn() -> bool) -> Option<Chat> {
        super::chatmark::read_until(halt)
    }
    fn chat_rows_until(&self, halt: &dyn Fn() -> bool) -> Vec<super::chats::Row> {
        super::ui_snapshot::chat_rows_until(halt)
    }
    fn send_button_at_until(&self, at: Rect, halt: &dyn Fn() -> bool) -> Option<Snapshot> {
        super::ui_snapshot::send_button_at_until(at, halt)
    }
    fn chat_search_box(&self) -> Option<Rect> {
        super::ui_snapshot::chat_field(true)
    }
    fn chat_message_box(&self) -> Option<Rect> {
        super::ui_snapshot::chat_field(false)
    }
    fn read(&self) -> Option<Vec<Seen>> {
        // T80.15: words are recognised in a picture only where it is certain that no field takes a password.
        self.read_tree().or_else(|| self.secret_field().filter(|secret| !secret).and_then(|_| self.read_picture()))
    }
    fn read_tree(&self) -> Option<Vec<Seen>> {
        super::ui_snapshot::everything().or_else(|| super::ui_snapshot::pressable().filter(|s| s.elements.len() >= super::ocr::FEW).map(|s| as_seen(s.elements)))
    }
    fn read_picture(&self) -> Option<Vec<Seen>> {
        or_picture(super::ui_snapshot::active_window_once()).map(|s| as_seen(s.elements))
    }
    fn shot(&self, blocked: &[String]) -> Option<Shot> {
        super::screen::shot(blocked)
    }
    fn secret_field(&self) -> Option<bool> {
        super::ui_snapshot::secret_field()
    }
    fn window_at(&self, x: i32, y: i32) -> u64 {
        super::winops::window_at(x, y)
    }
    fn content(&self, handle: u64) -> Vec<u64> {
        super::webview::content_windows(handle)
    }
    fn element_at(&self, x: i32, y: i32) -> Option<Element> {
        super::ui_snapshot::element_at(x, y)
    }
    fn own_window_at(&self, x: i32, y: i32) -> Option<Rect> {
        super::ui_snapshot::own_window_at(x, y)
    }
    fn default_browser(&self) -> Option<String> {
        super::winops::default_browser()
    }
    fn select_all(&self, permit: &Permit) -> Result<super::ui_snapshot::Cleared, String> {
        super::ui_snapshot::select_all(&|| permit.check(self))
    }
    fn folder_names(&self, handle: u64) -> Option<Vec<String>> {
        super::screensearch::folder_names(handle)
    }
    fn focused(&self) -> Focused {
        super::screenkeys::focused()
    }
    fn in_page(&self, field: &str) -> Option<bool> {
        super::screenkeys::in_page(super::screenkeys::Spot::Focus(field))
    }
    fn page_at(&self, x: i32, y: i32) -> Option<bool> {
        super::screenkeys::in_page(super::screenkeys::Spot::Point(x, y))
    }
    fn type_text(&self, permit: &Permit, text: &str) -> Result<(), String> {
        super::winops::type_text_checked(text, &|first| if first { permit.check(self) } else { permit.check_again(self) })
    }
    fn key(&self, permit: &Permit, key: &str) -> Result<(), String> {
        super::screenkeys::press(key, &|| permit.check(self))
    }
    fn set_opener(&self, opener: Opener) {
        *self.opener.lock().unwrap() = Some(opener);
    }
    fn open_app(&self, permit: &Permit, name: &str) -> Result<(), String> {
        let opener = self.opener.lock().unwrap().clone().ok_or("Cannot open programs")?;
        opener(name, &|| permit.check(self))
    }
    fn open_folder(&self, permit: &Permit, folder: &str) -> Result<(), String> {
        super::screenkeys::open_folder(folder, &|| permit.check(self))
    }
    fn show_latest(&self, permit: &Permit, folder: &str) -> Result<(), String> {
        super::screenkeys::show_latest(folder, &|| permit.check(self))
    }
    fn focus_window(&self, permit: &Permit, handle: u64) -> Result<(), String> {
        super::winops::focus_window(handle, &|| permit.check(self))
    }
    fn search_results(&self, handle: u64) -> Option<(usize, Vec<String>)> {
        super::screensearch::results(handle)
    }
    fn kind_filter(&self, kind: super::screensearch::Kind) -> Option<String> {
        super::screensearch::kind_filter(kind)
    }
    fn opening(&self) {
        #[cfg(windows)]
        super::inputwatch::opened();
    }
    fn program_of(&self, handle: u64) -> (String, String) {
        let program = super::winops::program_of(handle);
        (program.exe, program.app)
    }
    fn shows(&self, handle: u64, opened: &super::play::Opened, by_title: bool) -> bool {
        use super::play::Opened;
        match opened {
            Opened::Program { program, name } => super::winops::window_of(handle, program, if by_title { name } else { "" }, &self.app_id()),
            Opened::Settings => super::winops::window_of(handle, super::winops::SETTINGS, "", &self.app_id()),
            Opened::Folder(folder) => super::screensearch::shows_folder(handle, folder),
            Opened::Unknown => false,
        }
    }
    fn input_mark(&self) -> u64 {
        #[cfg(windows)]
        return super::inputwatch::mark();
        #[cfg(not(windows))]
        0
    }
    fn watch_input(&self) -> Option<Box<dyn Send>> {
        #[cfg(windows)]
        return Some(Box::new(super::inputwatch::watch()));
        #[cfg(not(windows))]
        None
    }
    fn tells_own_input(&self) -> bool {
        #[cfg(windows)]
        return super::inputwatch::live();
        #[cfg(not(windows))]
        false
    }
    fn cursor(&self) -> (i32, i32) {
        super::winops::left_button_and_cursor().1
    }
    fn esc_down(&self) -> bool {
        super::screenkeys::esc_down()
    }
    fn picture(&self) -> Option<(String, Rect)> {
        super::screenkeys::picture()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice::highlight::Recorder;
    use std::sync::atomic::AtomicUsize;

    fn el(id: u32, role: &str, name: &str, x: i32) -> Element {
        Element { id, role: role.into(), name: name.into(), automation_id: String::new(), rect: Rect { x, y: 0, width: 10, height: 10 }, parent_name: String::new() }
    }

    struct Fake {
        shots: Vec<Snapshot>,
        at: AtomicUsize,
        performed: Mutex<Vec<(Rect, UiAction)>>,
        clicks: Mutex<Vec<(i32, i32)>>,
        clock: AtomicUsize,
        fore: AtomicUsize,
        /// Whether the window announces its changes, whom it tells, and how often it was read.
        announces: AtomicBool,
        news: Mutex<Option<mpsc::UnboundedSender<()>>>,
        looks: AtomicUsize,
        scroll_looks: AtomicUsize,
        /// T78.10: the window of Aisana, and a point where the island is.
        own: AtomicUsize,
        island: Mutex<Option<(i32, i32)>>,
    }

    impl Fake {
        /// The person did something: the window shows the next snapshot.
        fn advance(&self) {
            self.at.fetch_add(1, Ordering::Relaxed);
            if let Some(tx) = self.news.lock().unwrap().as_ref() {
                let _ = tx.send(());
            }
        }

        fn new(shots: Vec<Snapshot>) -> Arc<Fake> {
            Arc::new(Fake { shots, at: AtomicUsize::new(0), performed: Mutex::new(vec![]), clicks: Mutex::new(vec![]), clock: AtomicUsize::new(0), fore: AtomicUsize::new(1), announces: AtomicBool::new(false), news: Mutex::new(None), looks: AtomicUsize::new(0), scroll_looks: AtomicUsize::new(0), own: AtomicUsize::new(0), island: Mutex::new(None) })
        }
    }

    impl Screen for Fake {
        fn watch(&self, events: mpsc::UnboundedSender<()>) -> Option<Box<dyn Send>> {
            if !self.announces.load(Ordering::Relaxed) {
                return None;
            }
            *self.news.lock().unwrap() = Some(events);
            Some(Box::new(()))
        }
        fn snapshot(&self) -> Option<Snapshot> {
            self.looks.fetch_add(1, Ordering::Relaxed);
            let i = self.at.load(Ordering::Relaxed).min(self.shots.len() - 1);
            self.shots.get(i).cloned()
        }
        fn scroll_snapshot(&self) -> Option<Snapshot> {
            self.scroll_looks.fetch_add(1, Ordering::Relaxed);
            let i = self.at.load(Ordering::Relaxed).min(self.shots.len() - 1);
            self.shots.get(i).cloned()
        }
        fn process(&self) -> String {
            if self.own_window(self.foreground()) { "aisana.exe".into() } else { "winword.exe".into() }
        }
        fn own_window(&self, window: u64) -> bool {
            let own = self.own.load(Ordering::Relaxed) as u64;
            own != 0 && own == window
        }
        fn own_at(&self, at: (i32, i32)) -> bool {
            *self.island.lock().unwrap() == Some(at)
        }
        fn foreground(&self) -> u64 {
            self.fore.load(Ordering::Relaxed) as u64
        }
        fn perform(&self, permit: &Permit, rect: Rect, action: UiAction) -> Result<String, String> {
            permit.check(self)?;
            self.performed.lock().unwrap().push((rect, action));
            Ok("Pressed".into())
        }
        fn now_ms(&self) -> u64 {
            self.clock.fetch_add(1, Ordering::Relaxed) as u64
        }
        fn click(&self) -> Option<(i32, i32)> {
            let mut c = self.clicks.lock().unwrap();
            if c.is_empty() { None } else { Some(c.remove(0)) }
        }
    }

    struct Script(Mutex<Vec<&'static str>>, AtomicUsize);

    impl StepAsker for Script {
        fn eta_sec(&self) -> Option<u32> {
            Some(7)
        }

        fn ask(&self, _body: Value) -> BoxFut<Option<String>> {
            self.1.fetch_add(1, Ordering::Relaxed);
            let next = { let mut s = self.0.lock().unwrap(); if s.is_empty() { None } else { Some(s.remove(0).to_string()) } };
            Box::pin(async move { next })
        }
    }

    fn run(shots: Vec<Snapshot>) -> (ScreenRun, Arc<Fake>, Arc<Recorder>, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let fake = Fake::new(shots);
        let rec = Arc::new(Recorder::default());
        let sr = ScreenRun::new(fake.clone(), Highlighter::new(rec.clone()), Guides::new(dir.path()), Arc::new(NoGuideSink), vec![]).with_timing(Duration::from_millis(5), Duration::from_millis(5));
        (sr, fake, rec, dir)
    }

    fn snap(names: &[&str]) -> Snapshot {
        Snapshot { elements: names.iter().enumerate().map(|(i, n)| el(i as u32 + 1, "button", n, i as i32 * 20)).collect(), truncated: false, text: false }
    }

    #[test]
    fn where_is_highlights_the_best_and_not_that_one_goes_to_the_next() {
        let (sr, _, rec, _d) = run(vec![snap(&["Save", "Save as PDF", "Help"])]);
        assert_eq!(sr.find(Some("save")).unwrap(), "Here: Save");
        assert_eq!(sr.find(None).unwrap(), "Here: Save as PDF");
        assert!(sr.find(None).is_err(), "no third candidate");
        assert_eq!(rec.shown.lock().unwrap().len(), 2);
        assert_eq!(sr.find(Some("zebra")).unwrap_err(), "Did not find it on the screen");
    }

    /// T73.24: a scroll does not wait for a window that says little; a press by name still does.
    #[test]
    fn t7324_a_scroll_reads_the_window_without_the_second_wait() {
        let (sr, fake, _, _d) = run(vec![snap(&["Help"])]);
        sr.act(None, UiAction::ScrollDown).unwrap();
        assert_eq!((fake.scroll_looks.load(Ordering::Relaxed), fake.looks.load(Ordering::Relaxed)), (1, 0));
        sr.act(Some("help"), UiAction::Click).unwrap();
        assert_eq!((fake.scroll_looks.load(Ordering::Relaxed), fake.looks.load(Ordering::Relaxed)), (1, 1));
    }

    #[test]
    fn a_dangerous_element_is_never_pressed_without_the_yes() {
        let (sr, fake, rec, _d) = run(vec![snap(&["Cancel", "Delete all"])]);
        let asked = sr.act(Some("delete all"), UiAction::Click).unwrap();
        assert!(super::super::screentask::Ask::decode(&asked).is_some_and(|a| a.what == "Delete all" && !a.press_only), "{asked}");
        assert!(fake.performed.lock().unwrap().is_empty(), "nothing was pressed");
        assert_eq!(rec.shown.lock().unwrap().len(), 1, "but it is shown");
        assert!(sr.confirmed(sr.take_pending().unwrap()).is_ok());
        assert_eq!(fake.performed.lock().unwrap().len(), 1);
    }

    #[test]
    fn t734_a_send_button_that_is_not_there_is_said_at_once_and_a_chat_is_not_taken_for_it() {
        let mut shot = snap(&["Voice message", "Attach"]);
        shot.elements.push(el(3, "listitem", "I will send it tomorrow", 60));
        let (sr, fake, _, _d) = run(vec![shot]);
        assert_eq!(sr.act(Some("the send button"), UiAction::Click).unwrap_err(), "Did not find it on the screen");
        assert!(sr.take_pending().is_none(), "no question waits");
        assert!(fake.performed.lock().unwrap().is_empty());
    }

    #[test]
    fn send_needs_one_exact_button_and_the_same_window() {
        let (sr, f, _, _d) = run(vec![snap(&["Send", "Send message"]), snap(&["Send"]), snap(&["Send later"])]);
        assert!(sr.act(Some("Отправить"), UiAction::Click).is_err());
        assert!(sr.take_pending().is_none());
        f.advance();
        let ask = sr.act(Some("кнопку отправить"), UiAction::Click).unwrap();
        // (This window has no chat to read: the question says that the text could not be read, T73.20.)
        assert!(screentask::Ask::decode(&ask).is_some_and(|a| a.kind == "unread" && a.what.is_empty()));
        f.advance();
        assert!(sr.confirmed(sr.take_pending().unwrap()).is_err());
        assert!(f.performed.lock().unwrap().is_empty());
    }

    #[test]
    fn t734_the_target_is_looked_for_again_before_the_press() {
        let gone = |change: &dyn Fn(&Fake)| {
            let (sr, fake, _, _d) = run(vec![snap(&["Attach", "Send"]), snap(&["Attach", "Voice message"])]);
            sr.act(Some("send"), UiAction::Click).unwrap();
            change(&fake);
            let end = sr.confirmed(sr.take_pending().unwrap());
            assert!(fake.performed.lock().unwrap().is_empty(), "{end:?}");
            end.unwrap_err()
        };
        assert_eq!(gone(&|f| f.advance()), "It is not on the screen any more");
        // Another window is in front and the one of the question does not come back.
        assert_eq!(gone(&|f| f.fore.store(9, Ordering::Relaxed)), "The window changed, nothing was pressed");
    }

    #[test]
    fn this_presses_what_was_highlighted_last_and_a_safe_name_needs_no_yes() {
        let (sr, fake, _, _d) = run(vec![snap(&["Cancel", "Save"])]);
        assert!(sr.act(None, UiAction::Click).is_err(), "nothing highlighted yet");
        sr.find(Some("save")).unwrap();
        assert!(sr.act(None, UiAction::Click).is_ok());
        assert_eq!(fake.performed.lock().unwrap()[0].1, UiAction::Click);
        assert!(sr.act(Some("cancel"), UiAction::Click).is_ok());
    }

    #[test]
    fn closing_a_tab_and_scrolling_need_no_element() {
        let (sr, fake, _, _d) = run(vec![snap(&["Save"])]);
        assert!(sr.act(None, UiAction::CloseTab).is_ok());
        assert!(sr.act(None, UiAction::ScrollDown).is_ok());
        assert_eq!(fake.performed.lock().unwrap().iter().map(|p| p.1).collect::<Vec<_>>(), vec![UiAction::CloseTab, UiAction::ScrollDown]);
    }

    #[tokio::test]
    async fn a_guide_goes_three_steps_and_ends_on_done() {
        let shots = vec![snap(&["File", "Home"]), snap(&["Save As", "Open"]), snap(&["PDF", "DOCX"]), snap(&["Finished"])];
        let (sr, fake, rec, _d) = run(shots);
        let asker = Script(Mutex::new(vec![r#"{"next":1,"say":"Open File"}"#, r#"{"next":1,"say":"Choose Save As"}"#, r#"{"next":1,"say":"Pick PDF"}"#, r#"{"next":"done","say":"Saved"}"#]), AtomicUsize::new(0));
        let sr = Arc::new(sr);
        let runner = sr.clone();
        let handle = tokio::spawn(async move { runner.guide("save as pdf", "English", &asker).await });
        // The person does each step: "next" three times.
        for _ in 0..3 {
            tokio::time::sleep(Duration::from_millis(80)).await;
            fake.advance();
        }
        assert_eq!(handle.await.unwrap().unwrap(), "Saved");
        let texts: Vec<String> = rec.shown.lock().unwrap().iter().map(|h| h.text.clone()).collect();
        assert_eq!(texts, vec!["Open File", "Choose Save As", "Pick PDF"]);
        assert_eq!(rec.shown.lock().unwrap().iter().map(|h| h.step).collect::<Vec<_>>(), vec![Some(1), Some(2), Some(3)]);
        assert!(!sr.is_running());
    }

    #[tokio::test]
    async fn not_here_asks_to_open_the_program_and_stop_ends_the_guide() {
        let (sr, _, _, _d) = run(vec![snap(&["Start"])]);
        let asker = Script(Mutex::new(vec![r#"{"next":"not_here","say":"Open Word"}"#]), AtomicUsize::new(0));
        assert_eq!(sr.guide("save as pdf", "English", &asker).await.unwrap_err(), "Open Word");
        let (sr, _, _, _d) = run(vec![snap(&["File"])]);
        let sr = Arc::new(sr);
        let runner = sr.clone();
        let asker = Script(Mutex::new(vec![r#"{"next":1,"say":"Open File"}"#]), AtomicUsize::new(0));
        let handle = tokio::spawn(async move { runner.guide("x", "English", &asker).await });
        tokio::time::sleep(Duration::from_millis(80)).await;
        sr.control(GuideCtl::Stop).unwrap();
        assert_eq!(handle.await.unwrap().unwrap(), "Stopped");
        assert!(sr.control(GuideCtl::Next).is_err(), "no guide any more");
    }

    #[tokio::test]
    async fn an_id_the_model_invents_is_refused_twice_then_the_guide_gives_up() {
        let (sr, _, rec, _d) = run(vec![snap(&["File"])]);
        let asker = Script(Mutex::new(vec![r#"{"next":42,"say":"Press 42"}"#, r#"{"next":7,"say":"Press 7"}"#]), AtomicUsize::new(0));
        let err = sr.guide("x", "English", &asker).await.unwrap_err();
        assert_eq!(err, "The assistant could not choose a step");
        assert!(rec.shown.lock().unwrap().is_empty(), "nothing was highlighted for an invented element");
    }

    #[tokio::test]
    async fn a_saved_recipe_is_followed_without_the_model() {
        let (sr, fake, rec, _d) = run(vec![snap(&["File"]), snap(&["Save As"]), snap(&["Save As"])]);
        sr.guides().save("save as pdf", "winword.exe", vec![RecipeStep { role: "button".into(), name: "File".into(), automation_id: String::new() }, RecipeStep { role: "button".into(), name: "Save As".into(), automation_id: String::new() }], "1").unwrap();
        let asker = Script(Mutex::new(vec![r#"{"next":"done","say":"Done"}"#]), AtomicUsize::new(0));
        let sr = Arc::new(sr);
        let runner = sr.clone();
        let asker = Arc::new(asker);
        let a2 = asker.clone();
        let handle = tokio::spawn(async move { runner.guide("save as PDF", "English", &*a2).await });
        for _ in 0..2 {
            tokio::time::sleep(Duration::from_millis(80)).await;
            fake.advance();
        }
        tokio::time::sleep(Duration::from_millis(80)).await;
        sr.control(GuideCtl::Stop).unwrap();
        let _ = handle.await;
        assert_eq!(rec.shown.lock().unwrap().iter().map(|h| h.text.clone()).collect::<Vec<_>>(), vec!["File", "Save As"]);
        assert_eq!(sr.guides().list()[0].uses, 1);
    }

    /// T30.5: with news of the window the next step comes at once and the window is not read while nothing happens;
    /// without news it is read at the quiet interval.
    #[tokio::test]
    async fn the_guide_looks_when_the_window_says_it_changed_and_rarely_otherwise() {
        let asker = || Script(Mutex::new(vec![r#"{"next":1,"say":"Open File"}"#, r#"{"next":"done","say":"Saved"}"#]), AtomicUsize::new(0));
        let make = |announces: bool, quiet: u64| {
            let (sr, fake, _, dir) = run(vec![snap(&["File"]), snap(&["Finished"])]);
            fake.announces.store(announces, Ordering::Relaxed);
            let sr = Arc::new(sr.with_looks(Duration::from_millis(quiet), Duration::from_secs(60)));
            (sr, fake, dir)
        };
        // Announced: the quiet interval is a minute and the step still follows at once.
        let (sr, fake, _d) = make(true, 60_000);
        let (runner, script) = (sr.clone(), asker());
        let handle = tokio::spawn(async move { runner.guide("x", "English", &script).await });
        tokio::time::sleep(Duration::from_millis(120)).await;
        assert_eq!(fake.looks.load(Ordering::Relaxed), 1, "nothing happened: the window was read once, for the step");
        fake.advance();
        assert_eq!(tokio::time::timeout(Duration::from_secs(3), handle).await.expect("at once").unwrap().unwrap(), "Saved");
        // Silent: the change is found by the quiet look.
        let (sr, fake, _d) = make(false, 150);
        let (runner, script) = (sr.clone(), asker());
        let handle = tokio::spawn(async move { runner.guide("x", "English", &script).await });
        tokio::time::sleep(Duration::from_millis(60)).await;
        assert_eq!(fake.looks.load(Ordering::Relaxed), 1);
        fake.advance();
        assert_eq!(tokio::time::timeout(Duration::from_secs(3), handle).await.expect("by the quiet look").unwrap().unwrap(), "Saved");
    }

    #[test]
    fn a_cut_reading_is_compared_only_as_far_as_both_reached() {
        let cut = |names: &[&str]| Snapshot { truncated: true, ..snap(names) };
        assert!(!changed(&cut(&["A", "B", "C"]), &cut(&["A", "B"])), "the same window, read less far");
        assert!(changed(&cut(&["A", "B"]), &cut(&["A", "X"])));
        assert!(changed(&snap(&["A", "B"]), &snap(&["A"])));
        assert!(changed(&cut(&["A"]), &cut(&[])), "nothing left");
        assert!(!changed(&snap(&["A"]), &snap(&["A"])));
    }

    #[derive(Default)]
    struct Events(Mutex<Vec<GuideEvent>>);

    impl GuideSink for Events {
        fn event(&self, e: GuideEvent) {
            self.0.lock().unwrap().push(e);
        }
    }

    #[tokio::test]
    async fn while_the_model_thinks_the_card_carries_the_estimate() {
        let dir = tempfile::tempdir().unwrap();
        let events = Arc::new(Events::default());
        let sr = ScreenRun::new(Fake::new(vec![snap(&["Start"])]), Highlighter::new(Arc::new(Recorder::default())), Guides::new(dir.path()), events.clone(), vec![]).with_timing(Duration::from_millis(5), Duration::from_millis(5));
        let asker = Script(Mutex::new(vec![r#"{"next":"not_here","say":"Open Word"}"#]), AtomicUsize::new(0));
        let _ = sr.guide("x", "English", &asker).await;
        let seen = events.0.lock().unwrap();
        assert_eq!(seen[0].eta_sec, Some(7), "the first event is the wait for the model");
        assert!(seen[0].active && seen.last().is_some_and(|e| !e.active), "and the card is closed at the end");
    }

    /// A guide of the steps `says` over `shots`, running; what the model is asked is counted.
    struct Going {
        sr: Arc<ScreenRun>,
        fake: Arc<Fake>,
        rec: Arc<Recorder>,
        events: Arc<Events>,
        asked: Arc<Script>,
        handle: tokio::task::JoinHandle<GuideEnd>,
        _dir: tempfile::TempDir,
    }

    async fn going(shots: Vec<Snapshot>, says: Vec<&'static str>) -> Going {
        let dir = tempfile::tempdir().unwrap();
        let (fake, rec, events) = (Fake::new(shots), Arc::new(Recorder::default()), Arc::new(Events::default()));
        let sr = Arc::new(ScreenRun::new(fake.clone(), Highlighter::new(rec.clone()), Guides::new(dir.path()), events.clone(), vec![]).with_timing(Duration::from_millis(5), Duration::from_millis(5)));
        let asked = Arc::new(Script(Mutex::new(says), AtomicUsize::new(0)));
        let handle = start(&sr, &asked);
        beat().await;
        Going { sr, fake, rec, events, asked, handle, _dir: dir }
    }

    fn start(sr: &Arc<ScreenRun>, asked: &Arc<Script>) -> tokio::task::JoinHandle<GuideEnd> {
        let (runner, asker, claim) = (sr.clone(), asked.clone(), sr.claim_guide().unwrap());
        tokio::spawn(async move { runner.run_guide(claim, "save as pdf", "English", &*asker).await })
    }

    async fn beat() {
        tokio::time::sleep(Duration::from_millis(80)).await;
    }

    impl Going {
        fn shown(&self) -> Vec<String> {
            self.rec.shown.lock().unwrap().iter().map(|h| h.text.clone()).collect()
        }
        /// Whether the card is on the island, and its words.
        fn card(&self) -> (bool, String) {
            self.events.0.lock().unwrap().last().map(|e| (e.active, e.text.clone())).unwrap_or_default()
        }
        async fn end(self) -> (Result<String, String>, bool) {
            let end = tokio::time::timeout(Duration::from_secs(3), self.handle).await.expect("it ends at once").unwrap();
            (end.result, end.quiet)
        }
    }

    const FILE: &str = r#"{"next":1,"say":"Open File"}"#;
    const SAVE_AS: &str = r#"{"next":1,"say":"Choose Save As"}"#;

    /// T78.10 p. 2: whatever another request opens or changes, the guide waits on the same step and its card comes back.
    #[tokio::test]
    async fn t7810_another_request_leaves_the_guide_on_its_step() {
        let g = going(vec![snap(&["File"]), snap(&["Calculator"]), snap(&["File", "News"]), snap(&["Save As"])], vec![FILE, SAVE_AS]).await;
        assert_eq!((g.card(), g.shown()), ((true, "Open File".into()), vec!["Open File".to_string()]));
        g.sr.set_aside(true);
        g.sr.take_card_away();
        assert_eq!(g.card(), (false, String::new()), "the island is for the request");
        assert!(g.sr.highlighter.current().is_none());
        // The request opens a program: its window is in front, also after the request is over.
        g.fake.advance();
        g.fake.fore.store(2, Ordering::Relaxed);
        beat().await;
        assert!(!g.card().0);
        g.sr.set_aside(false);
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!((g.card(), g.shown().len()), ((true, "Open File".into()), 1), "the card is back, nothing of the other window is highlighted");
        assert_eq!(g.asked.1.load(Ordering::Relaxed), 1, "and the model was not asked for a next step");
        // Back in its window, which has changed meanwhile: the same step.
        g.fake.advance();
        g.fake.fore.store(1, Ordering::Relaxed);
        beat().await;
        assert_eq!(g.shown(), ["Open File", "Open File"]);
        assert_eq!(g.asked.1.load(Ordering::Relaxed), 1);
        // The person does the step: the guide goes on.
        g.fake.advance();
        beat().await;
        assert_eq!(g.shown().last().unwrap(), "Choose Save As");
        g.sr.control(GuideCtl::Stop).unwrap();
        assert_eq!(g.end().await, (Ok("Stopped".into()), false));
    }

    /// T78.10 p. 1: the words of the guide come with a request of their own, which is on show for a moment.
    #[tokio::test]
    async fn t7810_next_back_and_done_said_in_a_request_reach_the_guide() {
        let g = going(vec![snap(&["File"]), snap(&["Save As", "File"])], vec![FILE, SAVE_AS]).await;
        let say = |kind: GuideCtl| {
            g.sr.set_aside(true);
            g.sr.take_card_away();
            g.sr.control(kind).unwrap();
            g.sr.set_aside(false);
        };
        g.fake.at.store(1, Ordering::Relaxed);
        say(GuideCtl::Next);
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(g.card(), (true, "Choose Save As".into()));
        say(GuideCtl::Back);
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!((g.card(), g.shown().last().cloned()), ((true, "Open File".into()), Some("Open File".into())));
        say(GuideCtl::Done);
        assert!(!g.sr.is_guiding(), "at once");
        assert_eq!(g.end().await, (Ok("Done".into()), false));
    }

    /// The model that never answers.
    struct Mute;

    impl StepAsker for Mute {
        fn ask(&self, _body: Value) -> BoxFut<Option<String>> {
            Box::pin(std::future::pending())
        }
    }

    /// T78.10 p. 3: Esc ends the guide also while the model thinks; nothing is left behind and a new one starts at once.
    #[tokio::test]
    async fn t7810_esc_ends_the_guide_and_nothing_hangs() {
        let g = going(vec![snap(&["File"])], vec![FILE]).await;
        assert!(g.sr.stop_guide());
        assert!(!g.sr.is_guiding() && !g.sr.is_running(), "a new request is taken at once");
        assert!(!g.sr.stop_guide() && g.sr.control(GuideCtl::Next).is_err());
        let (sr, events, rec) = (g.sr.clone(), g.events.clone(), g.rec.clone());
        assert_eq!(g.end().await, (Ok("Stopped".into()), true), "nobody is told");
        assert!(!events.0.lock().unwrap().last().unwrap().active && *rec.cleared.lock().unwrap() == 1, "the card and the highlight are gone");
        // While the model thinks.
        let (runner, claim) = (sr.clone(), sr.claim_guide().unwrap());
        let handle = tokio::spawn(async move { runner.run_guide(claim, "x", "English", &Mute).await });
        beat().await;
        assert!(sr.is_guiding() && events.0.lock().unwrap().last().unwrap().active);
        assert!(sr.stop_guide());
        assert!(tokio::time::timeout(Duration::from_secs(1), handle).await.expect("the model is not waited for").unwrap().quiet);
        assert!(sr.claim_task(), "the screen is free");
        sr.release_task();
        assert!(sr.claim_guide().is_ok());
        assert!(sr.claim_guide().is_err() && sr.claim_record().is_err(), "one at a time");
        sr.free_guide();
        assert!(!sr.is_running());
    }

    /// T78.10 p. 2: "show me how ..." while a guide runs takes its place.
    #[tokio::test]
    async fn t7810_a_new_guide_takes_the_place_of_the_old_one() {
        let g = going(vec![snap(&["File"])], vec![FILE, SAVE_AS]).await;
        g.sr.replace_guide().await;
        let second = start(&g.sr, &g.asked);
        beat().await;
        assert_eq!(g.card(), (true, "Choose Save As".into()));
        g.sr.control(GuideCtl::Stop).unwrap();
        assert!(!second.await.unwrap().quiet);
        assert!(g.end().await.1, "the first one ended without a word");
    }

    /// T78.10 p. 2: a task that presses by itself is an ordinary request to a guide that waits; a recording refuses it.
    #[tokio::test]
    async fn t7810_a_task_runs_beside_a_waiting_guide() {
        let g = going(vec![snap(&["File"])], vec![FILE]).await;
        assert!(g.sr.claim_task());
        g.sr.take_card_away();
        g.fake.advance();
        beat().await;
        assert!(!g.card().0, "the island is the task's");
        g.sr.release_task();
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(g.card(), (true, "Open File".into()));
        g.sr.stop_guide();
        g.sr.replace_guide().await;
        let _claim = g.sr.claim_record().unwrap();
        assert!(g.sr.is_recording() && !g.sr.claim_task());
    }

    /// T78.10: writing to Aisana in her window is no step of the guide.
    #[tokio::test]
    async fn t7810_a_window_of_aisana_in_front_is_no_step() {
        let g = going(vec![snap(&["File"]), snap(&["Talk"]), snap(&["File"])], vec![FILE, SAVE_AS]).await;
        g.fake.own.store(9, Ordering::Relaxed);
        g.fake.fore.store(9, Ordering::Relaxed);
        g.fake.advance();
        // The watcher of the application ends the highlight when another window is in front.
        g.sr.highlighter.clear();
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!((g.asked.1.load(Ordering::Relaxed), g.card()), (1, (true, "Open File".into())));
        g.fake.advance();
        g.fake.fore.store(1, Ordering::Relaxed);
        beat().await;
        beat().await;
        assert_eq!((g.asked.1.load(Ordering::Relaxed), g.shown()), (1, vec!["Open File".to_string(), "Open File".into()]));
        g.sr.stop_guide();
    }

    /// T78.10 p. 4: a click on the island or in a window of Aisana is no step of the recipe.
    #[tokio::test]
    async fn t7810_clicks_on_aisana_are_not_remembered() {
        let dir = tempfile::tempdir().unwrap();
        let (fake, events) = (Fake::new(vec![snap(&["File", "Save As"])]), Arc::new(Events::default()));
        let sr = Arc::new(ScreenRun::new(fake.clone(), Highlighter::new(Arc::new(Recorder::default())), Guides::new(dir.path()), events.clone(), vec![]));
        // Asked for in the window of Aisana, then the person goes to the program.
        fake.own.store(9, Ordering::Relaxed);
        fake.fore.store(9, Ordering::Relaxed);
        *fake.island.lock().unwrap() = Some((5, 5));
        let (runner, claim) = (sr.clone(), sr.claim_record().unwrap());
        let handle = tokio::spawn(async move { runner.run_record(claim, "save as pdf", "Say done").await });
        tokio::time::sleep(Duration::from_millis(150)).await;
        fake.fore.store(1, Ordering::Relaxed);
        fake.clicks.lock().unwrap().extend([(5, 5), (25, 5)]);
        tokio::time::sleep(Duration::from_millis(350)).await;
        let card = events.0.lock().unwrap().first().cloned().unwrap();
        assert!(card.active && card.recording && card.text == "Say done", "{card:?}");
        sr.control(GuideCtl::Done).unwrap();
        assert!(!sr.is_recording(), "what is said now is an ordinary request");
        assert!(handle.await.unwrap().result.is_ok());
        let r = sr.guides().find("save as pdf", "winword.exe").expect("the recipe is about the program, not about Aisana");
        assert_eq!(r.steps.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Save As"]);
        assert!(!events.0.lock().unwrap().last().unwrap().active);
    }

    #[tokio::test]
    async fn recording_turns_clicks_into_a_recipe_on_done() {
        let (sr, fake, _, _d) = run(vec![snap(&["File", "Save As"])]);
        fake.clicks.lock().unwrap().extend([(5, 5), (25, 5)]);
        let sr = Arc::new(sr);
        let runner = sr.clone();
        let handle = tokio::spawn(async move { runner.record("save as pdf").await });
        tokio::time::sleep(Duration::from_millis(400)).await;
        sr.control(GuideCtl::Done).unwrap();
        let said = crate::voice::status::decode(&handle.await.unwrap().unwrap()).map(|(key, _, text)| (key, text));
        assert_eq!(said, Some(("voice.reply.recipe_saved", "Remembered: save as pdf".to_string())));
        let r = sr.guides().find("save as pdf", "winword.exe").unwrap();
        assert_eq!(r.steps.iter().map(|s| s.name.clone()).collect::<Vec<_>>(), vec!["File", "Save As"]);
    }
}
