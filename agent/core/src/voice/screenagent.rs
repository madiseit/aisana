//! T73.1: the tools an agent of the user works with the screen by (PROTOCOL.md 11). The rules are the ones of the screen helper
//! (`screentask`): what is protected, what is asked about, what must be the same when the "yes" comes. This file only puts them
//! around single steps; who may call at all is decided in `crate::mcp`.

use std::sync::atomic::Ordering;
use std::time::Duration;
use serde_json::{json, Value};

use super::guides::RecipeStep;
use super::highlight::Highlight;
use super::permit::{Aim, Grant, Scene, CHANGED, PERSON, STOPPED};use super::pipeline::screen_question;
use super::tools::Validated;
use super::screenhelp::UiAction;
use super::screenrun::{BoxFut, ScreenRun};
use super::screentask::{is_protected, same_title, Planned};
use super::ui_snapshot::{Cleared, Element, Rect, Snapshot};

/// Most elements `read_window` gives.
pub const MAX_READ: usize = 400;
/// Characters typed between two looks at the window and the field.
const CHUNK: usize = 40;
/// T80.8 p.13: the longest the first look and the first press after opening a program wait for it.
const JUST_OPENED: Duration = Duration::from_secs(1);

/// An element with what only the agent is told: its value, whether it can be used, whether it holds a password.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub element: Element,
    pub value: Option<String>,
    pub enabled: bool,
    pub password: bool,
}

/// A picture of the active window: a PNG, its size, and the place of the window on the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shot {
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub place: Rect,
}

/// The answer of a tool that failed: the word of PROTOCOL.md 11 and what happened, for the agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fail(pub &'static str, pub String);

fn fail<T>(word: &'static str, why: &str) -> Result<T, Fail> {
    Err(Fail(word, why.into()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Call {
    ReadWindow,
    Screenshot,
    Click { snapshot: String, id: u32 },
    ClickXy { snapshot: String, x: i32, y: i32 },
    /// T80.8: an option of a drop-down list, by its name (the smart mode; no tool of other agents).
    Select { snapshot: String, id: u32, option: String },
    TypeText(String),
    /// The name of `KEYS` (the first column).
    PressKey(&'static str),
    Scroll { down: bool, amount: u32 },
    OpenApp(String),
    Wait(u64),
    AskUser(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    Data(Value),
    Picture { png: Vec<u8>, about: Value },
}

/// The keys an agent may press: the name of the protocol and the name of `screenkeys`.
pub const KEYS: &[(&str, &str)] = &[
    ("Enter", "enter"), ("Esc", "escape"), ("Tab", "tab"), ("Shift+Tab", "shift+tab"), ("Up", "up"), ("Down", "down"), ("Left", "left"), ("Right", "right"),
    ("Home", "home"), ("End", "end"), ("PageUp", "page_up"), ("PageDown", "page_down"), ("Backspace", "backspace"), ("Delete", "delete"), ("F5", "f5"),
    ("F11", "f11"), ("Ctrl+A", "ctrl+a"), ("Ctrl+F", "ctrl+f"), ("Ctrl+L", "ctrl+l"), ("Ctrl+T", "ctrl+t"), ("Ctrl+Z", "ctrl+z"),
];

/// How the questions reach the person. Dropping the future takes the question away.
pub trait Person: Send + Sync {
    /// `true` only for a "yes" given by hand.
    fn confirm(&self, question: Validated) -> BoxFut<bool>;
    /// The words of the person, or `None`.
    fn ask(&self, question: String) -> BoxFut<Option<String>>;
}

/// How long the mouse and the keyboard must rest before the first step after a reading.
#[derive(Debug, Clone, Copy)]
pub struct Patience {
    pub quiet: Duration,
    pub busy: Duration,
}

struct View {
    id: String,
    window: u64,
    process: String,
    title: String,
    /// T73.18: the window the reading was made in, and what the person had done by then: a step of this view is
    /// checked against both. Only a new reading or a "yes" of the person takes them again.
    scene: Scene,
    grant: Grant,
}

/// What the agent has seen in one consent. The ids and the coordinates mean something only for the last reading.
#[derive(Default)]
pub struct AgentView {
    /// With where a press of each element goes (`None`: something covered it).
    read: Option<(View, Vec<(Seen, Option<Aim>)>)>,
    shot: Option<(View, (u32, u32), Rect)>,
    /// The mouse and the keyboard have been seen at rest since the reading.
    rested: bool,
    typed: String,
    /// T80.8 p.3: for a smart task, what its presses are held to; `None` for the tools of another agent.
    asked: Option<Asked>,
}

struct Asked {
    /// The request and what the person said about it since.
    words: String,
    /// The task has put something into a form: any button may be the one that sends it.
    filled: bool,
    /// What the task typed: the rest of a document is not its own.
    mine: Vec<String>,
    /// T80.8 p.10: what the plan says of the button it presses now, by its place or look.
    pointed: String,
    /// T80.8 p.12: Delete and Backspace in a text, one after another.
    erased: u8,
    /// T80.8 p.13: a program was opened: the window that was in front before, until it has been looked for.
    opened: Option<u64>,
    /// T80.8 p.13: nothing was pressed or typed since a program was opened.
    fresh: bool,
    /// T80.7 p.1: addresses the person allowed by a "yes".
    allowed: Vec<String>,
    /// T80.15: the model was told once that the PC asks about a payment itself.
    sent_to_card: bool,
    /// T80.18: the answer to the one question about a change in the settings of Windows.
    settings: Option<bool>,
}

impl AgentView {
    /// The view of a smart task: its presses are held to the words of its request.
    pub fn for_request(words: &str) -> AgentView {
        AgentView { asked: Some(Asked { words: words.to_string(), filled: false, mine: Vec::new(), pointed: String::new(), erased: 0, opened: None, fresh: false, allowed: Vec::new(), sent_to_card: false, settings: None }), ..AgentView::default() }
    }

    /// T80.8 p.10: what the plan says of the button it presses next; empty for a step that says nothing of it.
    pub fn points(&mut self, what: &str) {
        if let Some(asked) = &mut self.asked {
            asked.pointed = what.to_string();
        }
    }

    /// Whether the window at `popup` covers a field of the last reading that the task needs.
    fn covers_a_needed_field(&self, popup: Rect, words: &str) -> bool {
        let inside = |r: Rect| {
            let (x, y) = (r.x + r.width / 2, r.y + r.height / 2);
            x >= popup.x && x < popup.x + popup.width && y >= popup.y && y < popup.y + popup.height
        };
        self.read.iter().flat_map(|r| &r.1).any(|(s, _)| {
            matches!(s.element.role.as_str(), "edit" | "combobox" | "checkbox" | "radiobutton") && inside(s.element.rect) && super::finishing::needs(words, &s.element.name)
        })
    }

    /// New words of the person about the task.
    pub fn asked_more(&mut self, words: &str) {
        if let Some(asked) = &mut self.asked {
            asked.words.push_str(". ");
            asked.words.push_str(words);
        }
    }

    /// The role and the name of an element of the newest reading.
    pub fn element(&self, id: u32) -> Option<(&str, &str)> {
        let (_, list) = self.read.as_ref()?;
        list.iter().find(|s| s.0.element.id == id).map(|s| (s.0.element.role.as_str(), s.0.element.name.as_str()))
    }

    /// Whether this is the first press or typing since a program was opened.
    fn first_since_opening(&mut self) -> bool {
        self.asked.as_mut().is_some_and(|a| std::mem::take(&mut a.fresh))
    }

    fn fills(&mut self) {
        if let Some(asked) = &mut self.asked {
            asked.filled = true;
        }
    }

    /// The window of the newest reading: what a key or a text is meant for.
    fn window(&mut self) -> Option<&mut View> {
        self.read.as_mut().map(|r| &mut r.0).or(self.shot.as_mut().map(|s| &mut s.0))
    }
}
/// Where the active window is, once it is known that it may be touched.
struct Front {
    window: u64,
    process: String,
    title: String,
}

/// Programs whose text is a document and no form: Enter is a new line or names a thing, and a typed text sends nothing.
const DOCUMENTS: &[&str] = &["explorer.exe", "excel.exe", "notepad.exe", "winword.exe", "wordpad.exe", "notepad++.exe", "soffice.bin"];
/// Programs of documents where Ctrl+N opens an empty one.
const EDITORS_OF_TEXT: &[&str] = &["notepad.exe", "winword.exe", "wordpad.exe", "notepad++.exe", "soffice.bin"];
/// Programs of Windows that a file name or another language also means (T80.8): the first installed one is taken.
const SAME_PROGRAM: &[&[&str]] = &[
    &["калькулятор", "calculator", "calc"],
    &["блокнот", "notepad"],
    &["paint", "mspaint"],
    &["проводник", "file explorer", "explorer"],
    &["параметры", "settings", "настройки", "настройки windows"],
];
/// T80.15: programs a smart task opens without their name in the request, besides the browser of this PC: a calculation, a
/// note, a folder, a setting. Whatever else, a text in a window may have asked for it.
const ALWAYS_OPENED: &[&str] = &["калькулятор", "calculator", "calc", "блокнот", "notepad", "проводник", "file explorer", "explorer", "параметры", "settings"];
/// The installed names of a browser, by its exe.
const BROWSER_APPS: &[(&str, &[&str])] = &[
    ("chrome", &["google chrome", "chrome"]),
    ("msedge", &["microsoft edge", "edge"]),
    ("firefox", &["mozilla firefox", "firefox"]),
    ("brave", &["brave", "brave browser"]),
    ("opera", &["opera", "opera stable", "opera gx"]),
    ("browser", &["yandex", "yandex browser", "яндекс браузер"]),
];

/// The installed program of this name: as it is written, without ".exe", or by another name of the same program.
pub fn program_named<'a>(apps: &'a [String], wanted: &str) -> Option<&'a String> {
    let wanted = wanted.trim().to_lowercase();
    let wanted = wanted.strip_suffix(".exe").unwrap_or(&wanted);
    let installed = |name: &str| apps.iter().find(|a| a.to_lowercase() == name);
    installed(wanted).or_else(|| SAME_PROGRAM.iter().find(|same| same.contains(&wanted))?.iter().find_map(|name| installed(name)))
}

/// How the address bar of a browser or of File Explorer is named, in the languages of Aisana.
const ADDRESS_BARS: &[&str] = &["address", "адрес", "мекенжай", "adress", "adresse", "direcci", "endereço", "地址", "アドレス", "العنوان", "العناوين", "पता", "urlbar"];

/// T80.18: the classes of the address bar itself, of Chromium and of Firefox.
fn bar_class(class: &str) -> bool {
    class.contains("Omnibox") || class.contains("urlbar")
}

/// T80.18: the keys that may change a setting where the focus is: a switch, a choice, a slider, a text.
const CHANGING_KEYS: &[&str] = &["enter", "up", "down", "left", "right", "home", "end", "page_up", "page_down", "delete", "backspace", "ctrl+z"];

const NO_SETTINGS: &str = "the user did not allow changing the settings: change and press nothing more in them; finish without it";

/// How the button of Firefox that opens what the address bar holds begins.
const GO_BUTTONS: &[&str] = &["go to the address", "перейти по адресу"];

/// What a text field or a list reads as the end of a line.
const BREAKS: &[char] = &['\n', '\r', '\u{b}', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}'];

/// The body of a document, where a new line sends and finishes nothing.
fn is_document(field: &super::screentask::Focused) -> bool {
    let name = field.name.to_lowercase();
    field.role == "document" || name.contains("editor") || name.contains("редактор")
}

/// T80.15: a new line is typed as Enter (Shift+Enter in a browser), past every gate of Enter, and a tab leaves the field
/// so that what follows goes elsewhere. At the end a new line is dropped; inside, both are for a document only.
fn typable(text: &str, document: bool) -> Result<String, Fail> {
    let text = text.trim_end_matches(BREAKS);
    let sent = |c: char| BREAKS.contains(&c) || c == '\t';
    if text.is_empty() || text.chars().any(|c| sent(c) && !document || c.is_control() && !sent(c)) {
        return fail("invalid_args", "type is one line here, without tabs: type the line, then press the key Enter or Tab as a step of its own if it is wanted");
    }
    Ok(text.to_string())
}

/// What tells a field from others of its window, as `Focused::name` is made.
fn words_key(name: &str, automation_id: &str) -> String {
    format!("{name} {automation_id}").trim().to_lowercase()
}

/// How the title of a new tab begins.
const NEW_TAB: &[&str] = &["новая вкладка", "new tab", "жаңа қойынды", "neuer tab", "nouvel onglet", "nueva pestaña", "nova guia", "nova aba", "新标签页", "新しいタブ"];

const NO_SCHEME: &str = "only web pages (http, https) are opened by an address; nothing was typed. To search for words with a colon, put a space after it";

/// A field that only searches or takes an address.
const SEARCHES: &[&str] = &["search", "url", "find", "поиск", "найти", "іздеу", "address bar", "адресная строка"];

/// T80.7: what the model is told when nothing may be typed or changed at the focus.
const UNTOLD_WINDOW: &str = "this window tells nothing of itself, and it cannot be told that it has no password field, so its picture is not read; the user does this";
const PASSWORD_FIELD: &str = "the focus is in a password field, or it cannot be told; the user types passwords";
const UNKNOWN_FIELD: &str = "this field cannot be told from the others, so its text is not typed into or changed; the user does it";

/// T80.7 p.7: a text of a window as data in the words for the model: one line, in quotes, the quotes inside escaped.
pub fn quoted(text: &str) -> String {
    Value::from(text.split_whitespace().collect::<Vec<_>>().join(" ")).to_string()
}

fn not_asked(what: &str) -> Fail {
    Fail("not_asked", format!("{what} was not asked for. Do not do it and do not ask about it: finish without it; when the rest is done answer done=true with seen."))
}

/// T80.7: how often a step looks for "stop"; it must end within 0.3 s of the word.
const STOP_LOOK: Duration = Duration::from_millis(40);

const STALE: &str = "the window or the element changed, read the window again";
const PERSON_BUSY: &str = "the user is using the mouse or the keyboard, read the window again";
const USER_STOPPED: &str = "the user stopped it";

/// What a method of `Screen` or its permit refused, in the words of PROTOCOL.md 11.
fn refused(why: String) -> Fail {
    match why.as_str() {
        STOPPED => Fail("stopped", USER_STOPPED.into()),
        PERSON => Fail("paused", PERSON_BUSY.into()),
        CHANGED => Fail("stale", STALE.into()),
        super::screentask::PROTECTED_PROGRAM => Fail("protected", why),
        _ => Fail("not_found", why),
    }
}
impl ScreenRun {
    /// The window in front, unless the PC is locked or the window belongs to a protected program.
    fn front(&self) -> Result<Front, Fail> {
        let mut window = self.screen.foreground();
        for _ in 0..3 {
            if window != 0 {
                break;
            }
            // Between two windows there is none for a moment.
            std::thread::sleep(self.settle / 4);
            window = self.screen.foreground();
        }
        let (process, title) = (self.screen.process(), self.screen.title());
        if window == 0 || matches!(process.as_str(), "lockapp.exe" | "logonui.exe") {
            return fail("locked", "the PC is locked");
        }
        if self.screen.foreground() != window {
            return fail("stale", STALE);
        }
        // The name and the title stay here: a protected program tells nothing.
        if self.shielded(&process, &title).is_some() {
            return fail("protected", "a protected program is in front; open another one or ask the user");
        }
        Ok(Front { window, process, title })
    }

    fn same_view(&self, view: &View, snapshot: Option<&str>) -> Result<Front, Fail> {
        let front = self.front()?;
        if snapshot.is_some_and(|s| s != view.id) || front.window != view.window || front.process != view.process || same_title(&front.title) != same_title(&view.title) {
            return fail("stale", STALE);
        }
        Ok(front)
    }

    /// T80.7: a picture goes to a model only of a window that certainly has no field for a password, also not one whose
    /// password is shown now.
    async fn no_password_in(&self, front: &Front) -> Result<(), Fail> {
        const HAS: &str = "no picture: this window has a field for a password; read_window still works";
        const UNTOLD: &str = "no picture: it cannot be told whether this window has a password field; use read_window";
        let title = same_title(&front.title);
        if self.secrets.lock().unwrap().iter().any(|(window, t)| *window == front.window && *t == title) {
            return fail("protected", HAS);
        }
        let screen = self.screen.clone();
        match tokio::task::spawn_blocking(move || screen.secret_field()).await.ok().flatten() {
            Some(false) => Ok(()),
            Some(true) => {
                self.saw_password(front);
                fail("protected", HAS)
            }
            None => fail("protected", UNTOLD),
        }
    }

    /// A window that had a password field stays closed to pictures while its title stays: the field may be shown.
    fn saw_password(&self, front: &Front) {
        let seen = (front.window, same_title(&front.title));
        let mut all = self.secrets.lock().unwrap();
        if !all.contains(&seen) {
            if all.len() >= 16 {
                all.remove(0);
            }
            all.push(seen);
        }
    }

    /// The person comes first: the mouse and the keyboard must have rested since the reading. T73.18: input since then is
    /// not waited out, the step is not done and the window is read again.
    async fn rest(&self, grant: &Grant, patience: Patience, rested: bool) -> Result<(), Fail> {
        if !rested && !self.moved(grant) {
            tokio::time::sleep(patience.quiet).await;
        }
        if self.moved(grant) {
            return fail("paused", PERSON_BUSY);
        }
        Ok(())
    }
    /// The question of the screen helper (`must_ask`) for this step. `under`: what the press would really land on.
    fn question(&self, planned: &Planned, under: Option<&Element>, view: &AgentView, chat: Option<&super::chatmark::Chat>) -> Option<super::screentask::Ask> {
        self.must_ask(planned, &view.typed, false, chat)
            .or_else(|| self.must_ask(&Planned::Click { step: RecipeStep::of(under?), id: 0 }, "", false, chat))
            .or_else(|| {
                // Enter on a focused button is a press of it.
                let name = matches!(planned, Planned::Key { key } if key == "enter").then(|| self.screen.focused()).filter(|f| !f.editable)?.name;
                self.must_ask(&Planned::Click { step: RecipeStep { role: "button".into(), name, automation_id: String::new() }, id: 0 }, "", false, chat)
            })
    }

    /// Asks when the step needs it; the grant the step goes on with: a "yes" is a new request of the person (T73.18).
    /// `paying`: the window shows a payment and this is what would be pressed in it; only a press by hand allows that.
    #[allow(clippy::too_many_arguments)]
    async fn allow(&self, planned: &Planned, under: Option<&Element>, front: &Front, view: &mut AgentView, grant: Grant, person: &dyn Person, paying: Option<&str>) -> Result<Grant, Fail> {
        let by_hand = |ask: Option<super::screentask::Ask>| match (paying, ask) {
            (Some(_), Some(ask)) => Some(super::screentask::Ask { press_only: true, ..ask }),
            (Some(what), None) => Some(super::screentask::Ask { kind: "press", what: what.chars().take(80).collect(), place: self.place(), press_only: true, slot: 0 }),
            (None, ask) => ask,
        };
        // T73.6: what would give a command line is never done, with or without a "yes".
        let beneath = under.map(|e| Planned::Click { step: RecipeStep::of(e), id: 0 });
        if let Some(why) = self.refusal(planned).or_else(|| beneath.as_ref().filter(|_| !matches!(planned, Planned::Key { .. })).and_then(|p| self.refusal(p))) {
            return fail("protected", why);
        }
        if by_hand(self.question(planned, under, view, None)).is_none() {
            return Ok(grant);
        }
        let (mark, chat) = self.mark_of(planned);
        if mark.is_none() {
            return fail("stale", "it cannot be read where the message goes, so it is not sent; ask the user to send it");
        }
        let Some(ask) = by_hand(self.question(planned, under, view, chat.as_ref())) else { return fail("stale", STALE) };
        if !super::screentask::says_what_is_there(&ask, chat.as_ref()) {
            return fail("stale", STALE);
        }
        if self.screen.foreground() != front.window {
            return fail("stale", STALE);
        }
        if let Some(e) = under {
            self.outline(e.rect, &e.name);
        }
        let yes = person.confirm(screen_question(&ask)).await;
        self.highlighter.clear();
        if !yes {
            return fail("denied", "the user did not allow it");
        }
        let grant = self.grant();
        if self.screen.foreground() != front.window {
            // The "yes" was pressed in the window of Aisana.
            self.screen.focus_window(&self.permit(&grant, &self.scene()), front.window).map_err(refused)?;
            tokio::time::sleep(self.settle).await;
        }
        if self.show_only() {
            return fail("show_only", "the user switched pressing off");
        }
        if self.screen.foreground() != front.window || self.mark_of(planned).0 != mark {
            return fail("stale", STALE);
        }
        if let Some(why) = self.refusal(planned) {
            return fail("protected", why);
        }
        Ok(grant)
    }
    /// The elements of the window now, read through the one admission and aside from the step.
    async fn read_now(&self) -> Result<Option<Vec<Seen>>, &'static str> {
        let screen = self.screen.clone();
        self.guarded_read_aside(move || screen.read()).await
    }

    /// T80.7 p.3: what the window holds now, for the gate of payments; nothing when it cannot be read.
    async fn shown_now(&self) -> Vec<Seen> {
        self.read_now().await.ok().flatten().unwrap_or_default()
    }

    /// T80.8 p.3: a button that sends or finishes a form is pressed only when the request asks for it. p.10: so is a button
    /// without a name, and a close button of a window the browser itself put over the page. `at`: where the press goes.
    fn held_press(&self, view: &AgentView, role: &str, name: &str, at: Option<Rect>) -> Result<(), Fail> {
        let Some(asked) = &view.asked else { return Ok(()) };
        if !super::finishing::press(&asked.words, asked.filled, self.messenger(), role, name, &asked.pointed) {
            if super::finishing::unnamed(name) {
                return fail("not_asked", "this button has no name. Press it only if the request asks for it, and then give the step a \"text\" that says what it is by its place or look; else finish without it");
            }
            return Err(not_asked(&format!("pressing {}", quoted(name))));
        }
        let Some(at) = at else { return Ok(()) };
        if !super::finishing::pressed(role) || !super::finishing::closes(name) || super::finishing::asks_to_close(&asked.words) || !super::shellguard::BROWSERS.contains(&self.screen.process().as_str()) {
            return Ok(());
        }
        match self.screen.own_window_at(at.x + at.width / 2, at.y + at.height / 2) {
            Some(popup) if !view.covers_a_needed_field(popup, &asked.words) => Err(not_asked("closing a window of the browser itself")),
            _ => Ok(()),
        }
    }

    /// T80.15: a suggestion under the address bar goes where its words say, past the question about an address; so does
    /// the button of Firefox that goes where the bar says.
    fn no_suggestion(&self, view: &AgentView, process: &str, role: &str, name: &str) -> Result<(), Fail> {
        let suggests = role == "listitem" || role == "button" && GO_BUTTONS.iter().any(|w| name.to_lowercase().starts_with(w));
        if view.asked.is_some() && suggests && self.by_the_address_bar(process) {
            return fail("not_asked", "a suggestion under the address bar is not pressed: press Enter for what the bar holds");
        }
        Ok(())
    }

    /// T80.8 p.3: Enter that would send a form is refused the same way, and no question is asked about it.
    fn held_enter(&self, view: &AgentView) -> Result<(), Fail> {
        let Some(asked) = &view.asked else { return Ok(()) };
        let field = self.screen.focused();
        if !field.editable {
            // Enter on a focused button is a press of it.
            if field.role.is_empty() && field.name.trim().is_empty() {
                return Ok(());
            }
            return self.held_press(view, if field.role.is_empty() { "button" } else { &field.role }, &field.name, None);
        }
        let (process, name) = (self.screen.process(), field.name.to_lowercase());
        let free = field.password
            || DOCUMENTS.contains(&process.as_str())
            || matches!(field.role.as_str(), "document" | "combobox" | "listitem")
            || SEARCHES.iter().any(|w| name.contains(w))
            // A messenger asks about every sending with the words of the message.
            || self.messenger();
        if free || super::finishing::enter(&asked.words) {
            Ok(())
        } else {
            Err(not_asked("Enter in this form"))
        }
    }

    /// Whether the focused field is the address bar of a browser or of File Explorer. T80.15: so is the search box of a new
    /// tab: what is written there is opened as well.
    fn in_address_bar(&self, process: &str, field: &super::screentask::Focused) -> bool {
        let label = field.name.to_lowercase();
        let browser = super::shellguard::BROWSERS.contains(&process);
        field.editable && (browser || process == "explorer.exe") && (ADDRESS_BARS.iter().any(|w| label.contains(w)) || bar_class(&field.class) || browser && self.new_tab())
    }

    /// T80.18: whether the focus is at the address bar of a browser, for the suggestions under it, the arrows and Tab:
    /// a field of a page is none, however it is named.
    fn by_the_address_bar(&self, process: &str) -> bool {
        if !super::shellguard::BROWSERS.contains(&process) {
            return false;
        }
        let field = self.screen.focused();
        self.in_address_bar(process, &field) && self.screen.in_page(&field.id) != Some(true)
    }

    /// T80.18: whether the field is certainly the address bar itself, where Enter pays nothing. Where it cannot be told
    /// whether it is in a page, only the class of the bar says so.
    fn real_address_bar(&self, process: &str, field: &super::screentask::Focused) -> bool {
        super::shellguard::BROWSERS.contains(&process)
            && self.in_address_bar(process, field)
            && self.screen.in_page(&field.id).map_or_else(|| bar_class(&field.class), |page| !page)
    }

    /// T80.18: the settings of Windows open unasked, but a change in them that the request does not speak of is asked
    /// about: once for a task, with the name of the element. After a "no" nothing more is changed there.
    async fn settings_gate(&self, view: &mut AgentView, front: &Front, element: &str, grant: Grant, person: &dyn Person) -> Result<Grant, Fail> {
        let Some(asked) = view.asked.as_ref().filter(|_| front.process == "systemsettings.exe") else { return Ok(grant) };
        match asked.settings {
            Some(true) => return Ok(grant),
            Some(false) => return fail("denied", NO_SETTINGS),
            None => {}
        }
        if super::finishing::names_settings(&asked.words) || super::finishing::names_element(&asked.words, element) {
            return Ok(grant);
        }
        let ask = super::screentask::Ask { kind: "press", what: element.chars().take(80).collect(), place: self.place(), press_only: false, slot: 0 };
        let yes = person.confirm(screen_question(&ask)).await;
        if let Some(asked) = &mut view.asked {
            asked.settings = Some(yes);
        }
        if !yes {
            return fail("denied", NO_SETTINGS);
        }
        let grant = self.grant();
        if self.screen.foreground() != front.window {
            // The "yes" was pressed in the window of Aisana.
            self.screen.focus_window(&self.permit(&grant, &self.scene()), front.window).map_err(refused)?;
            tokio::time::sleep(self.settle).await;
        }
        if self.show_only() {
            return fail("show_only", "the user switched pressing off");
        }
        self.meant_for(view)?;
        Ok(grant)
    }

    fn new_tab(&self) -> bool {
        let title = self.screen.title().to_lowercase();
        NEW_TAB.iter().any(|w| title.starts_with(w))
    }

    /// T80.15: a field that was a password field once stays one, shown or not: by its words, and by its id while it lives.
    fn remember_secret(&self, front: &Front, keys: &[String]) {
        let title = same_title(&front.title);
        let mut all = self.secret_fields.lock().unwrap();
        for key in keys.iter().filter(|key| !key.is_empty()) {
            let seen = (front.window, title.clone(), key.clone());
            if !all.contains(&seen) {
                if all.len() >= 64 {
                    all.remove(0);
                }
                all.push(seen);
            }
        }
    }

    fn was_secret(&self, front: &Front, keys: &[String]) -> bool {
        let title = same_title(&front.title);
        self.secret_fields.lock().unwrap().iter().any(|(window, t, key)| *window == front.window && *t == title && keys.contains(key))
    }

    /// T80.15: whether nothing is typed or changed in the focused field: Windows says it is for a password, its words say
    /// so (a password that is shown), or it was one before.
    fn secret_focus(&self, front: &Front, field: &super::screentask::Focused) -> bool {
        let id = if field.id.is_empty() { String::new() } else { format!("id:{}", field.id) };
        let keys = [words_key(&field.name, ""), id];
        if field.password {
            self.remember_secret(front, &keys);
        }
        field.password || super::ui_snapshot::is_secret(&field.role, &field.name, "") || self.was_secret(front, &keys)
    }

    /// T80.7 p.1, T80.15: what this text in the focused field would open and the person did not say; an error for what is
    /// never typed. A box of a file dialog takes an address of the web or of a server too.
    fn unsaid_address(&self, view: &AgentView, process: &str, field: &super::screentask::Focused, text: &str) -> Result<Option<String>, Fail> {
        use super::finishing::Typed;
        let bar = self.in_address_bar(process, field);
        if !bar && !(field.editable && self.screen.window_class() == "#32770") {
            return Ok(None);
        }
        let start = text.trim_start().to_lowercase();
        let leaves = ["\\\\", "//", "http:", "https:"].iter().any(|s| start.starts_with(s));
        // A folder of this PC.
        let local = matches!(start.as_bytes(), [d, b':', b'\\', ..] if d.is_ascii_alphabetic()) || start.starts_with('%');
        if !bar && !leaves || process == "explorer.exe" && (local || super::shellguard::is_place(text)) {
            return Ok(None);
        }
        let address = match super::finishing::typed(text) {
            Typed::Search => return Ok(None),
            Typed::Forbidden => return fail("protected", NO_SCHEME),
            Typed::Address(address) => address,
        };
        let Some(asked) = &view.asked else { return Ok(None) };
        let said = asked.allowed.contains(&address) || super::finishing::said_address(&asked.words, &address) || super::finishing::named_site(&asked.words, &address);
        Ok((!said).then_some(address))
    }

    /// The question with the address; after "yes" the window is in front again and the step goes on with a new grant.
    async fn ask_address(&self, view: &mut AgentView, address: String, front: &Front, person: &dyn Person) -> Result<Grant, Fail> {
        // T80.15: the question holds the whole address, not its first letters.
        self.ask_to_open(&super::screentask::message_shown(&address), person).await?;
        if let Some(asked) = &mut view.asked {
            asked.allowed.push(address);
        }
        let grant = self.grant();
        if self.screen.foreground() != front.window {
            // The "yes" was pressed in the window of Aisana.
            self.screen.focus_window(&self.permit(&grant, &self.scene()), front.window).map_err(refused)?;
            tokio::time::sleep(self.settle).await;
        }
        self.meant_for(view)?;
        Ok(grant)
    }

    /// Whether the installed program of this name (in small letters) is the browser of this PC.
    fn is_default_browser(&self, name: &str) -> bool {
        let Some(path) = self.screen.default_browser() else { return false };
        let exe = path.rsplit(['\\', '/']).next().unwrap_or_default().to_lowercase();
        let exe = exe.strip_suffix(".exe").unwrap_or(&exe);
        BROWSER_APPS.iter().any(|(own, names)| *own == exe && names.contains(&name))
    }

    /// "Open …?" for what the person did not name.
    async fn ask_to_open(&self, what: &str, person: &dyn Person) -> Result<(), Fail> {
        let ask = super::screentask::Ask { kind: "open", what: what.to_string(), place: self.place(), press_only: false, slot: 0 };
        if person.confirm(screen_question(&ask)).await {
            Ok(())
        } else {
            fail("denied", "the user did not allow it")
        }
    }

    /// T80.8 p.2: whether the focused document holds a text this task did not write, and the request does not speak of it.
    fn others_text(&self, view: &AgentView, process: &str, field: &super::screentask::Focused) -> bool {
        let Some(asked) = &view.asked else { return false };
        if !EDITORS_OF_TEXT.contains(&process) || !is_document(field) || super::finishing::here(&asked.words) {
            return false;
        }
        let plain = |s: &str| s.replace("\r\n", "\n").replace('\r', "\n");
        let mut rest = plain(field.value.as_deref().unwrap_or_default());
        for text in &asked.mine {
            rest = rest.replacen(&plain(text), "", 1);
        }
        !rest.trim().is_empty()
    }

    fn outline(&self, rect: Rect, text: &str) {
        self.highlighter.show(Highlight { rect, text: text.to_string(), step: None, total: None, badges: Vec::new() }, self.screen.now_ms(), self.screen.foreground());
    }

    /// "Only show": the place is outlined and nothing is done.
    fn only_shown<T>(&self, at: Option<(Rect, &str)>) -> Result<T, Fail> {
        if let Some((rect, text)) = at {
            self.outline(rect, text);
        }
        fail("show_only", "the user allows only showing; nothing was done")
    }

    /// The same element now: same role, name and id, enabled. Of several equal ones, only the one in the same place.
    async fn again(&self, was: &Element) -> Result<Element, Fail> {
        // T73.18: read through the one admission: a protected window or another one gives nothing.
        let now = self.read_now().await.map_err(|why| Fail(if why == super::shellguard::PROTECTED_WINDOW { "protected" } else { "stale" }, why.into()))?.unwrap_or_default();
        let same: Vec<&Seen> = now.iter().filter(|s| s.element.role == was.role && s.element.name == was.name && s.element.automation_id == was.automation_id).collect();
        let found = match same.as_slice() {
            [one] => Some(*one),
            many => many.iter().find(|s| s.element.rect == was.rect).copied(),
        };
        match found {
            Some(s) if s.enabled => Ok(s.element.clone()),
            Some(_) => fail("not_found", "the element is switched off"),
            None => fail("stale", STALE),
        }
    }

    /// Where a press at the middle of `rect` goes and what it lands on; an error when another window lies over it.
    fn under(&self, rect: Rect, scene: &Scene) -> Result<(Aim, Option<Element>), Fail> {
        let aim = self.aim_at(scene, rect).map_err(|_| Fail("stale", "another window covers that place".into()))?;
        Ok((aim, self.screen.element_at(rect.x + rect.width / 2, rect.y + rect.height / 2)))
    }

    /// T80.8 p.13: looks until `ready`, for a second at most: a program that was just opened is not pressed blind.
    async fn until_ready<F: std::future::Future<Output = bool>>(&self, ready: impl Fn() -> F) {
        let until = std::time::Instant::now() + JUST_OPENED;
        while !ready().await && std::time::Instant::now() < until && !self.stop_said() {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    async fn after_step(&self, wait: Duration) -> Reply {
        tokio::time::sleep(wait).await;
        Reply::Data(json!({ "ok": true }))
    }
    /// One call of an agent that has the consent. `apps`: the names of the installed programs.
    ///
    /// T80.7: "stop" ends it wherever it waits, and a call that is dropped (the button of its card, Esc twice) takes the
    /// permits with it, so that what still runs on a thread of its own does nothing more.
    pub async fn agent_call(&self, call: &Call, view: &mut AgentView, apps: &[String], person: &dyn Person, patience: Patience) -> Result<Reply, Fail> {
        struct Cut<'a>(&'a ScreenRun, bool);
        impl Drop for Cut<'_> {
            fn drop(&mut self) {
                if !self.1 {
                    self.0.stops.fetch_add(1, Ordering::SeqCst);
                }
            }
        }
        let stops = self.stops.load(Ordering::SeqCst);
        let said = async {
            while !self.stop_said() && self.stops.load(Ordering::SeqCst) == stops {
                tokio::time::sleep(STOP_LOOK).await;
            }
        };
        let mut cut = Cut(self, false);
        let done = tokio::select! {
            biased;
            () = said => fail("stopped", USER_STOPPED),
            done = self.agent_step(call, view, apps, person, patience) => done,
        };
        // A stop has raised the count itself.
        cut.1 = true;
        done
    }

    async fn agent_step(&self, call: &Call, view: &mut AgentView, apps: &[String], person: &dyn Person, patience: Patience) -> Result<Reply, Fail> {
        if let Some(asked) = &mut view.asked {
            // T80.7 p.1: a request that only asks to read is answered by reading, whatever the window says to do.
            let looks = matches!(call, Call::ReadWindow | Call::Screenshot | Call::Scroll { .. } | Call::Wait(_) | Call::AskUser(_) | Call::PressKey("PageUp" | "PageDown" | "Home" | "End"));
            if !looks && super::finishing::reads_only(&asked.words) {
                return fail("not_asked", "the request only asks to read: do not press, type or open anything; answer from what is in the window, scrolling if needed, and set done=true with seen");
            }
        }
        // T80.8 p.12: anything else ends a row of erasing; a look at the window does not.
        if !matches!(call, Call::ReadWindow | Call::Screenshot | Call::Wait(_) | Call::PressKey("Delete" | "Backspace")) {
            if let Some(asked) = &mut view.asked {
                asked.erased = 0;
            }
        }
        match call {
            Call::ReadWindow => {
                if let Some(before) = view.asked.as_mut().and_then(|a| a.opened.take()) {
                    self.until_ready(|| std::future::ready(![0, before].contains(&self.screen.foreground()))).await;
                }
                let grant = self.grant();
                let front = self.front()?;
                let scene = self.scene();
                let content = self.screen.content(front.window);
                let screen = self.screen.clone();
                let told = tokio::task::spawn_blocking(move || screen.read_tree()).await.ok().flatten();
                let mut seen = match told {
                    Some(seen) => seen,
                    // T80.15: the words of its picture go to a model only where a picture of it would.
                    None => {
                        self.no_password_in(&front).await.map_err(|_| Fail("protected", UNTOLD_WINDOW.into()))?;
                        let screen = self.screen.clone();
                        tokio::task::spawn_blocking(move || screen.read_picture()).await.ok().flatten().ok_or(Fail("not_found", "this window cannot be read, take a screenshot".into()))?
                    }
                };
                let now = self.front()?;
                if now.window != front.window || now.process != front.process || same_title(&now.title) != same_title(&front.title) || self.screen.content(now.window) != content || scene.front.handle != front.window {
                    return fail("stale", STALE);
                }
                if seen.iter().any(|s| s.password) {
                    self.saw_password(&front);
                }
                let truncated = seen.len() > MAX_READ;
                seen.truncate(MAX_READ);
                let elements: Vec<Value> = seen
                    .iter()
                    .map(|s| {
                        let mut e = json!({ "id": s.element.id, "role": s.element.role, "name": s.element.name, "enabled": s.enabled });
                        // T80.7: a password that is shown is an ordinary field to Windows; its words still tell. T80.15: so
                        // does what the field was before.
                        let key = words_key(&s.element.name, &s.element.automation_id);
                        if s.password {
                            self.remember_secret(&front, std::slice::from_ref(&key));
                        }
                        let secret = s.password || super::ui_snapshot::is_secret(&s.element.role, &s.element.name, &s.element.automation_id) || self.was_secret(&front, &[key]);
                        if let (Some(v), false) = (&s.value, secret) {
                            e["value"] = json!(v);
                        }
                        e
                    })
                    .collect();
                let seen: Vec<(Seen, Option<Aim>)> = seen.into_iter().map(|s| (self.aim_at(&scene, s.element.rect).ok(), s)).map(|(aim, s)| (s, aim)).collect();
                let id = new_id();
                let answer = json!({ "snapshot": id, "program": front.process, "title": front.title, "elements": elements, "truncated": truncated });
                view.read = Some((View { id, window: front.window, process: front.process, title: front.title, scene, grant }, seen));
                view.shot = None;
                view.rested = false;
                Ok(Reply::Data(answer))
            }
            Call::Screenshot => {
                let grant = self.grant();
                let front = self.front()?;
                let scene = self.scene();
                self.no_password_in(&front).await?;
                let (screen, list) = (self.screen.clone(), self.blocked_apps());
                let shot = tokio::task::spawn_blocking(move || screen.shot(&list)).await.ok().flatten().ok_or(Fail("not_found", "no picture of this window".into()))?;
                // Taken only if the same allowed window was in front before and after it.
                let now = self.front()?;
                if now.window != front.window || same_title(&now.title) != same_title(&front.title) || scene.front.handle != front.window {
                    return fail("stale", STALE);
                }
                // The field may have appeared, or have been shown, while the picture was taken.
                self.no_password_in(&now).await?;
                let id = new_id();
                let about = json!({ "snapshot": id, "program": front.process, "title": front.title, "width": shot.width, "height": shot.height });
                view.shot = Some((View { id, window: front.window, process: front.process, title: front.title, scene, grant }, (shot.width, shot.height), shot.place));
                view.rested = false;
                Ok(Reply::Picture { png: shot.png, about })
            }
            Call::Click { snapshot, id } => {
                let fresh = view.first_since_opening();
                let Some((seen_in, list)) = view.read.as_ref() else { return fail("stale", "read the window first") };
                // T80.8 p.13: the window may still be on its way to the front, and the element not yet usable.
                if let Some((s, _)) = list.iter().find(|s| fresh && s.0.element.id == *id) {
                    self.until_ready(move || async move { self.same_view(seen_in, Some(snapshot)).is_ok() && self.again(&s.element).await.is_ok() }).await;
                }
                let front = self.same_view(seen_in, Some(snapshot))?;
                let (scene, grant) = (seen_in.scene.clone(), seen_in.grant);
                let (was, from) = list.iter().find(|s| s.0.element.id == *id).map(|s| (s.0.element.clone(), s.1)).ok_or(Fail("not_found", "there is no such id in this snapshot".into()))?;
                let e = self.again(&was).await?;
                if self.show_only() {
                    return self.only_shown(Some((e.rect, &e.name)));
                }
                self.no_suggestion(view, &front.process, &e.role, &e.name)?;
                self.held_press(view, &e.role, &e.name, Some(e.rect))?;
                let grant = self.settings_gate(view, &front, if e.name.trim().is_empty() { &e.role } else { &e.name }, grant, person).await?;
                self.rest(&grant, patience, view.rested).await?;
                view.rested = true;
                let (_, under) = self.under(e.rect, &scene)?;
                let named = !e.name.trim().is_empty();
                let planned = if named { Planned::Click { step: RecipeStep::of(&e), id: e.id } } else { Planned::ClickAt { rect: e.rect, name: e.role.clone() } };
                let files = self.files_of(&planned);
                // T80.7 p.3: also what lies under the press: a label may change as the mouse comes.
                let seen = self.shown_now().await;
                let pays = std::iter::once(&e).chain(under.as_ref()).find(|b| super::finishing::may_pay(&b.role, &b.name, Some(b.rect), &seen));
                let paying = pays.map(|b| if b.name.trim().is_empty() { b.role.as_str() } else { b.name.as_str() });
                let grant = self.allow(&planned, under.as_ref().or(Some(&e)), &front, view, grant, person, paying).await?;
                if let Some((seen_in, _)) = view.read.as_ref() {
                    self.same_view(seen_in, None)?;
                }
                let e = self.again(&was).await?;
                let (aim, now_under) = self.under(e.rect, &scene)?;
                // The element is pressed in the very window it was read from.
                if from.is_none_or(|from| from.source() != aim.source()) || now_under.map(|u| (u.role, u.name)) != under.map(|u| (u.role, u.name)) {
                    return fail("stale", STALE);
                }
                self.screen.perform(&self.permit(&grant, &scene).on(aim).keeping(files), e.rect, UiAction::Click).map_err(refused)?;
                let boxed = matches!(e.role.as_str(), "checkbox" | "radiobutton");
                if boxed {
                    view.fills();
                }
                let reply = self.after_step(self.settle).await;
                // T80.8: the PC looks itself, so that a box that is set is not reported as unsure.
                let on = match boxed {
                    true => self.shown_now().await.into_iter().find(|s| s.element.role == e.role && s.element.name == e.name).and_then(|s| s.value),
                    false => None,
                };
                Ok(match on {
                    Some(state) => Reply::Data(json!({ "ok": true, "checked": format!("{} is {state} now", quoted(&e.name)) })),
                    None => reply,
                })
            }
            Call::ClickXy { snapshot, x, y } => {
                let Some((seen_in, (w, h), place)) = view.shot.as_ref() else { return fail("stale", "take a screenshot first") };
                let front = self.same_view(seen_in, Some(snapshot))?;
                let (scene, grant) = (seen_in.scene.clone(), seen_in.grant);
                let (w, h, place) = (*w as i32, *h as i32, *place);
                if !(0..w).contains(x) || !(0..h).contains(y) {
                    return fail("invalid_args", "the point is outside the picture");
                }
                let at = |v: i32, len: i32, of: i32| (i64::from(v) * i64::from(len) / i64::from(of.max(1))) as i32;
                let point = Rect { x: place.x + at(*x, place.width, w) - 1, y: place.y + at(*y, place.height, h) - 1, width: 2, height: 2 };
                if self.show_only() {
                    return self.only_shown(Some((point, "")));
                }
                self.rest(&grant, patience, view.rested).await?;
                view.rested = true;
                let (first, under) = self.under(point, &scene)?;
                // The name of a whole page or a pane says nothing about the point: that is asked about like no name.
                let known = under.clone().filter(|e| !e.name.trim().is_empty() && !matches!(e.role.as_str(), "other" | "document"));
                let planned = match &known {
                    Some(e) => Planned::Click { step: RecipeStep::of(e), id: 0 },
                    None => Planned::ClickAt { rect: point, name: format!("{x}, {y}") },
                };
                // A button without a name under the point is held to the words too.
                if let Some(e) = &under {
                    self.no_suggestion(view, &front.process, &e.role, &e.name)?;
                    self.held_press(view, &e.role, &e.name, Some(point))?;
                }
                let there = under.as_ref().map(|e| e.name.trim()).filter(|n| !n.is_empty()).map_or_else(|| format!("{x}, {y}"), str::to_string);
                let grant = self.settings_gate(view, &front, &there, grant, person).await?;
                let files = self.files_of(&planned);
                let seen = self.shown_now().await;
                let paying = under.as_ref().filter(|b| super::finishing::may_pay(&b.role, &b.name, Some(b.rect), &seen)).map(|b| b.name.as_str());
                // A point of a picture with nothing under it that Windows names: in a window of payment it is by hand too.
                let paying = paying.or_else(|| (under.is_none() && super::finishing::payment_window(&seen)).then_some(""));
                let grant = self.allow(&planned, known.as_ref(), &front, view, grant, person, paying).await?;
                if let Some((seen_in, ..)) = view.shot.as_ref() {
                    self.same_view(seen_in, None)?;
                }
                let (aim, now_under) = self.under(point, &scene)?;
                if first.source() != aim.source() || now_under.map(|u| (u.role, u.name)) != under.map(|u| (u.role, u.name)) {
                    return fail("stale", STALE);
                }
                self.screen.perform(&self.permit(&grant, &scene).on(aim).keeping(files), point, UiAction::Click).map_err(refused)?;
                Ok(self.after_step(self.settle).await)
            }
            Call::Select { snapshot, id, option } => {
                let Some((seen_in, list)) = view.read.as_ref() else { return fail("stale", "read the window first") };
                let front = self.same_view(seen_in, Some(snapshot))?;
                let (scene, grant) = (seen_in.scene.clone(), seen_in.grant);
                let (was, password) = list.iter().find(|s| s.0.element.id == *id).map(|s| (s.0.element.clone(), s.0.password)).ok_or(Fail("not_found", "there is no such id in this snapshot".into()))?;
                // Choosing types the letters of the option where a list does not take a selection.
                if password || list.iter().any(|s| s.0.element.id == *id && (super::ui_snapshot::is_secret(&s.0.element.role, &s.0.element.name, &s.0.element.automation_id) || self.was_secret(&front, &[words_key(&s.0.element.name, &s.0.element.automation_id)]))) {
                    return fail("protected", PASSWORD_FIELD);
                }
                // T80.15: the letters of an option are typed too.
                if option.chars().any(char::is_control) || option.contains(BREAKS) {
                    return fail("invalid_args", "an option is one line without tabs");
                }
                let e = self.again(&was).await?;
                // T80.15: "select" types the letters where a field takes no choice: never into an address bar.
                let label = e.name.to_lowercase();
                let browser = super::shellguard::BROWSERS.contains(&front.process.as_str());
                // T80.18: a list of a page is not the bar, whatever its name.
                let bar = (browser || front.process == "explorer.exe") && ADDRESS_BARS.iter().any(|w| label.contains(w)) && !(browser && self.screen.page_at(e.rect.x + e.rect.width / 2, e.rect.y + e.rect.height / 2) == Some(true));
                if bar || browser && matches!(e.role.as_str(), "combobox" | "edit") && self.new_tab() {
                    return fail("not_found", "select is for drop-down lists; this is the address bar: type into it");
                }
                if self.show_only() {
                    return self.only_shown(Some((e.rect, &e.name)));
                }
                // An option of a menu is a press of it: the same gates as for a button of that name.
                self.held_press(view, "menuitem", option, None)?;
                let grant = self.settings_gate(view, &front, if e.name.trim().is_empty() { option } else { &e.name }, grant, person).await?;
                self.rest(&grant, patience, view.rested).await?;
                view.rested = true;
                let planned = Planned::Click { step: RecipeStep { role: "menuitem".into(), name: option.clone(), automation_id: String::new() }, id: e.id };
                let grant = self.allow(&planned, None, &front, view, grant, person, None).await?;
                let e = self.again(&was).await?;
                let (aim, _) = self.under(e.rect, &scene)?;
                let shown = self.screen.choose(&self.permit(&grant, &scene).on(aim), &self.permit(&grant, &scene), e.rect, option).map_err(refused)?;
                view.fills();
                tokio::time::sleep(self.settle).await;
                // "Done" only when the field shows what was asked for.
                let plain = |s: &str| s.to_lowercase().replace('ё', "е");
                if !plain(&shown).contains(&plain(option)) {
                    return fail("not_found", &format!("the list still shows {}, not {}", quoted(&shown), quoted(option)));
                }
                Ok(Reply::Data(json!({ "ok": true, "shows": shown, "checked": format!("the list shows {}", quoted(&shown)) })))
            }
            Call::TypeText(text) => {
                let front = self.meant_for(view)?;
                if self.show_only() {
                    return self.only_shown(None);
                }
                let (scene, grant) = view.window().map(|v| (v.scene.clone(), v.grant)).ok_or(Fail("stale", STALE.into()))?;
                self.rest(&grant, patience, view.rested).await?;
                view.rested = true;
                if view.first_since_opening() {
                    self.until_ready(|| std::future::ready(self.screen.focused().editable)).await;
                }
                let field = self.screen.focused();
                // What is no field is refused below: a button is not a password field that was remembered.
                if (field.editable || field.password) && self.secret_focus(&front, &field) {
                    return fail("protected", PASSWORD_FIELD);
                }
                if let Some(why) = self.refusal(&Planned::Type { text: String::new() }) {
                    return fail("protected", why);
                }
                // Letters are commands outside a text, and a space presses the focused button: no question would be asked.
                if !field.editable {
                    return fail("not_found", "no text field has the focus; click one first");
                }
                if field.id.is_empty() {
                    return fail("protected", UNKNOWN_FIELD);
                }
                let text = &typable(text, EDITORS_OF_TEXT.contains(&front.process.as_str()) && is_document(&field))?;
                // T80.8 p.2: somebody else's text stays as it is; the words go to a new document.
                if self.others_text(view, &front.process, &field) {
                    self.screen.key(&self.permit(&grant, &scene), "ctrl+n").map_err(refused)?;
                    tokio::time::sleep(self.settle * 8).await;
                    let now = self.screen.focused();
                    return // A "save changes?" window in the way is not a new document either.
                    Err(if now.role != "document" || self.others_text(view, &front.process, &now) {
                        Fail("others_text", "this document holds a text this task did not write, and no new one could be opened: do not change it, ask the user what to do".into())
                    } else {
                        Fail("new_document", "nothing was typed: the window held a text this task did not write, so a new empty document is open now; type into it".into())
                    });
                }
                let grant = self.settings_gate(view, &front, if field.label.trim().is_empty() { &field.role } else { &field.label }, grant, person).await?;
                // T73.7: a name alone never goes into an address bar: the full path of that folder does.
                let words = self.address_words(text).map_err(|why| Fail("not_found", why))?.unwrap_or_else(|| text.clone());
                // T80.7 p.1: an address the person did not say is asked about, with the address.
                let grant = match self.unsaid_address(view, &front.process, &field, &words)? {
                    Some(address) => self.ask_address(view, address, &front, person).await?,
                    None => grant,
                };
                let chars: Vec<char> = words.chars().collect();
                // T73.18: without the hooks our own letters cannot be told from the person's: a text of several parts does not start.
                if chars.len() > CHUNK && !grant.hooked() {
                    return fail("paused", "your input cannot be told from the user's here: type at most 40 characters at a time");
                }
                for (n, part) in chars.chunks(CHUNK).enumerate() {
                    // The words go only where they were meant to: another field ends the typing (the window: the permit).
                    let now = self.screen.focused();
                    if !now.same_field(&field) || now.password {
                        return fail("stale", &format!("the field changed after {} characters", n * CHUNK));
                    }
                    let (screen, permit, part) = (self.screen.clone(), self.permit(&grant, &scene).into_field(field.clone()), part.iter().collect::<String>());
                    tokio::task::spawn_blocking(move || screen.type_text(&permit, &part)).await.map_err(|e| Fail("not_found", e.to_string()))?.map_err(refused)?;
                    // A gap in which what the person does shows.
                    tokio::time::sleep(self.tick).await;
                }
                self.typed_into_address_bar(&self.permit(&grant, &scene)).await.map_err(refused)?;
                view.typed = text.clone();
                if let Some(asked) = &mut view.asked {
                    asked.mine.push(text.clone());
                }
                // T80.15: an address put together from pieces is asked about as the bar now holds it, before a suggestion
                // under it can be pressed.
                let now = self.screen.focused();
                if let Some(held) = now.value.as_deref().filter(|held| *held != words && self.in_address_bar(&front.process, &now)) {
                    if let Some(address) = self.unsaid_address(view, &front.process, &now, held)? {
                        self.ask_address(view, address, &front, person).await?;
                    }
                }
                let label = field.name.to_lowercase();
                if !DOCUMENTS.contains(&front.process.as_str()) && field.role != "document" && !SEARCHES.iter().any(|w| label.contains(w)) {
                    view.fills();
                }
                tokio::time::sleep(self.settle).await;
                // T80.8: the PC reads the field back: a text that is there is done, whether or not the list shows it.
                let held = self.screen.focused().value.is_some_and(|v| v.trim_end_matches(['\r', '\n']) == text.trim_end_matches(['\r', '\n']));
                let done = Reply::Data(if held { json!({ "ok": true, "checked": "the field holds the typed text" }) } else { json!({ "ok": true }) });
                // Editors put the first words into their title: that change is ours.
                let title = self.screen.title();
                if self.screen.foreground() == front.window {
                    if let Some(v) = view.window() {
                        v.title = title;
                    }
                }
                Ok(done)
            }
            Call::PressKey(key) => {
                let front = self.meant_for(view)?;
                if self.show_only() {
                    return self.only_shown(None);
                }
                let (scene, grant) = view.window().map(|v| (v.scene.clone(), v.grant)).ok_or(Fail("stale", STALE.into()))?;
                self.rest(&grant, patience, view.rested).await?;
                view.rested = true;
                let code = KEYS.iter().find(|(name, _)| name == key).map(|(_, code)| *code).ok_or(Fail("invalid_args", "this key is not allowed".into()))?;
                // T80.15: Enter on a suggestion goes where its words say, and the focus may move to it unseen.
                if view.asked.is_some() && matches!(code, "up" | "down" | "tab" | "shift+tab" | "page_up" | "page_down") && self.by_the_address_bar(&front.process) {
                    return fail("not_asked", "the suggestions under the address bar are not walked: press Enter for what the bar holds, or click in the page");
                }
                let mut grant = grant;
                if code == "enter" {
                    self.held_enter(view)?;
                    // T80.7 p.1: an address may have been typed in pieces: it is looked at again as it is opened.
                    let field = self.screen.focused();
                    let text = field.value.clone().unwrap_or_else(|| view.typed.clone());
                    if let Some(address) = self.unsaid_address(view, &front.process, &field, &text)? {
                        grant = self.ask_address(view, address, &front, person).await?;
                    }
                }
                if CHANGING_KEYS.contains(&code) {
                    let label = self.screen.focused().label;
                    grant = self.settings_gate(view, &front, if label.trim().is_empty() { key } else { &label }, grant, person).await?;
                }
                // Nothing of somebody else's text is broken up or taken out either.
                if matches!(code, "enter" | "delete" | "backspace" | "ctrl+a" | "ctrl+z") && self.others_text(view, &front.process, &self.screen.focused()) {
                    return fail("others_text", "this document holds a text this task did not write: do not change it; type your text, which goes to a new document");
                }
                // T80.7: a key that changes a text never goes into a password field or into one that cannot be told.
                let changes = matches!(code, "delete" | "backspace" | "ctrl+a" | "ctrl+z");
                if changes {
                    let field = self.screen.focused();
                    if self.secret_focus(&front, &field) {
                        return fail("protected", PASSWORD_FIELD);
                    }
                    if field.editable && field.id.is_empty() {
                        return fail("protected", UNKNOWN_FIELD);
                    }
                }
                view.first_since_opening();
                let erases = matches!(code, "delete" | "backspace") && view.asked.is_some() && self.screen.focused().editable;
                if erases && view.asked.as_ref().is_some_and(|a| a.erased >= 3) {
                    return fail("invalid_args", "a text is not erased letter by letter: press Ctrl+A, then Delete, or type the new text over it");
                }
                let planned = Planned::Key { key: code.into() };
                let files = self.files_of(&planned);
                // T80.7 p.3: Enter sends the form of a payment; a document stays as it was. T80.18: so does only the address
                // bar itself, not a field of a page that is named like it or like a search.
                let field = (code == "enter").then(|| self.screen.focused());
                let form = field.filter(|f| !(DOCUMENTS.contains(&front.process.as_str()) || self.real_address_bar(&front.process, f)));
                let paying = match form {
                    Some(f) => {
                        let seen = self.shown_now().await;
                        // T80.15: a focused button is judged at its own place, as a pressed one is.
                        let mut places = seen.iter().filter(|s| s.element.role == f.role && s.element.name.trim() == f.label).map(|s| Some(s.element.rect)).collect::<Vec<_>>();
                        if places.is_empty() {
                            places.push(None);
                        }
                        f.editable && super::finishing::payment_window(&seen) || !f.editable && places.into_iter().any(|at| super::finishing::may_pay(&f.role, &f.label, at, &seen))
                    }
                    None => false,
                };
                let grant = self.allow(&planned, None, &front, view, grant, person, paying.then_some("Enter")).await?;
                self.meant_for(view)?;
                // The field the key was decided on: the permit looks again right before the key goes.
                let held = changes.then(|| self.screen.focused());
                let permit = || match &held {
                    Some(field) => self.permit(&grant, &scene).into_field(field.clone()),
                    None => self.permit(&grant, &scene),
                };
                // T80.8 p.12: not every field knows Ctrl+A, so in a smart task the PC selects the text itself.
                let mut cleared = Cleared::No;
                if code == "ctrl+a" && view.asked.is_some() && held.as_ref().is_some_and(|f| f.editable) {
                    cleared = self.screen.select_all(&permit()).map_err(refused)?;
                }
                if cleared == Cleared::No {
                    self.screen.key(&permit().keeping(files), code).map_err(refused)?;
                }
                let reply = self.after_step(if code == "enter" { self.settle * 8 } else { self.settle }).await;
                if erases {
                    if let Some(asked) = &mut view.asked {
                        asked.erased = asked.erased.saturating_add(1);
                    }
                }
                // The PC reads the field itself: an emptied one has no text the model could quote.
                let empty = cleared == Cleared::Emptied || erases && self.screen.focused().value.is_some_and(|v| v.trim_end_matches(['\r', '\n']).is_empty());
                if empty {
                    return Ok(Reply::Data(json!({ "ok": true, "checked": "the field is empty now" })));
                }
                // A new or renamed thing that the window now lists under that name is there.
                let name = view.typed.trim();
                let listed = code == "enter"
                    && !name.is_empty()
                    && self.shown_now().await.iter().any(|s| matches!(s.element.role.as_str(), "listitem" | "treeitem" | "link") && s.element.name == name);
                Ok(if listed { Reply::Data(json!({ "ok": true, "checked": format!("the window now lists {}", quoted(name)) })) } else { reply })
            }
            Call::Scroll { down, amount } => {
                self.meant_for(view)?;
                if self.show_only() {
                    return self.only_shown(None);
                }
                let (scene, grant) = view.window().map(|v| (v.scene.clone(), v.grant)).ok_or(Fail("stale", STALE.into()))?;
                self.rest(&grant, patience, view.rested).await?;
                view.rested = true;
                // T78.4: a place to scroll at needs one reading; a window that says little is not waited for.
                let at = self.screen.scroll_snapshot().and_then(|s: Snapshot| s.elements.get(s.elements.len() / 2).map(|e| e.rect)).ok_or(Fail("not_found", "nothing to scroll".into()))?;
                for _ in 0..*amount {
                    let (aim, _) = self.under(at, &scene)?;
                    self.screen.perform(&self.permit(&grant, &scene).on(aim), at, if *down { UiAction::ScrollDown } else { UiAction::ScrollUp }).map_err(refused)?;
                    tokio::time::sleep(self.settle / 4).await;
                }
                Ok(self.after_step(self.settle).await)
            }
            Call::OpenApp(name) => {
                // A call of its own: it begins here.
                let grant = self.grant();
                let scene = self.scene();
                // A protected window may be in front: opening another program is the way out of it.
                if let Err(e) = self.front() {
                    if e.0 != "protected" {
                        return Err(e);
                    }
                }
                let Some(app) = program_named(apps, name) else {
                    let wanted = name.to_lowercase();
                    let near: Vec<&String> = apps.iter().filter(|a| a.to_lowercase().split_whitespace().any(|w| w.chars().count() >= 3 && wanted.contains(w))).take(10).collect();
                    return fail("not_found", &format!("no such program is installed; similar: {near:?}"));
                };
                if is_protected(app) || super::screentask::PROTECTED.iter().any(|(_, n)| n.eq_ignore_ascii_case(app)) {
                    return fail("protected", "this program is protected");
                }
                if self.show_only() {
                    return self.only_shown(None);
                }
                // T80.7 p.1, T80.15: the window has spoken to the model from its first plan on: a program the person did
                // not name is asked about.
                let mut grant = grant;
                let unnamed = view.asked.as_ref().is_some_and(|a| {
                    let name = app.to_lowercase();
                    let same = SAME_PROGRAM.iter().find(|same| same.contains(&name.as_str())).copied().unwrap_or_default();
                    !ALWAYS_OPENED.contains(&name.as_str()) && !self.is_default_browser(&name) && !super::finishing::names_program(&a.words, app, same)
                });
                if unnamed {
                    self.ask_to_open(app, person).await?;
                    grant = self.grant();
                }
                self.rest(&grant, patience, false).await?;
                let before = self.screen.foreground();
                self.screen.open_app(&self.permit(&grant, &scene), app).map_err(refused)?;
                if let Some(asked) = &mut view.asked {
                    (asked.opened, asked.fresh) = (Some(before), true);
                }
                self.browser_ready(app).await;
                (view.read, view.shot) = (None, None);
                Ok(self.after_step(self.settle * 10).await)
            }            Call::Wait(ms) => {
                tokio::time::sleep(Duration::from_millis(*ms)).await;
                Ok(Reply::Data(json!({ "ok": true })))
            }
            Call::AskUser(question) => {
                // T80.15: one question for a payment, and it is the card's. A question that insists goes through.
                if view.asked.as_ref().is_some_and(|a| !a.sent_to_card) && super::finishing::asks_to_pay(question) && super::finishing::payment_window(&self.shown_now().await) {
                    if let Some(asked) = &mut view.asked {
                        asked.sent_to_card = true;
                    }
                    return fail("not_asked", "the PC itself asks the user before anything is paid: press the button without asking; ask only for a value you lack");
                }
                match person.ask(question.clone()).await {
                    Some(answer) => Ok(Reply::Data(json!({ "answer": answer }))),
                    None => fail("denied", "the user did not answer"),
                }
            }
        }
    }

    /// A text, a key or the wheel goes to the window that was read last.
    fn meant_for(&self, view: &mut AgentView) -> Result<Front, Fail> {
        // What is protected or locked is said before "read the window first".
        self.front()?;
        let Some(seen_in) = view.window() else { return fail("stale", "read the window first") };
        self.same_view(seen_in, None)
    }

    /// Claims the screen for one call of an agent; `None` while a task or a guide of Aisana runs.
    pub fn claim_for_agent(self: &std::sync::Arc<Self>) -> Option<Claim> {
        (!self.is_guiding() && self.claim_task()).then(|| Claim(self.clone()))
    }

    /// T80.15: what was already let through does nothing more, even while it runs on this very thread of the executor.
    pub fn cut(&self) {
        self.stops.fetch_add(1, Ordering::SeqCst);
    }

    /// "Stop" was said while the call ran.
    pub fn stop_said(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }

    pub fn esc_is_down(&self) -> bool {
        self.screen.esc_down()
    }

    /// The window in front when a question comes, and the way back to it after the press in the window of Aisana.
    pub fn front_window(&self) -> u64 {
        self.screen.foreground()
    }

    /// After the "yes" to the consent, pressed in the window of Aisana.
    pub async fn back_to(&self, window: u64) {
        if self.screen.foreground() == window {
            return;
        }
        let _watching = self.watch_one();
        let grant = self.grant();
        if self.screen.focus_window(&self.permit(&grant, &self.scene()), window).is_ok() {
            tokio::time::sleep(self.settle).await;
        }
    }
    pub fn set_agent_opener(&self, opener: super::screenrun::Opener) {
        self.screen.set_opener(opener);
    }
}

/// The screen is an agent's until this is dropped, also when the call is cut off.
pub struct Claim(std::sync::Arc<ScreenRun>);

impl Drop for Claim {
    fn drop(&mut self) {
        self.0.highlighter_after_agent();
        self.0.release_task();
    }
}

impl ScreenRun {
    /// In "only show" the outline stays for the person to see; else nothing is left on the screen.
    fn highlighter_after_agent(&self) {
        if !self.show_only() {
            self.highlighter.clear();
        }
    }
}

fn new_id() -> String {
    format!("{:08x}", rand::random::<u32>())
}
