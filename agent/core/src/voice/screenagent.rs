//! T73.1: the tools an agent of the user works with the screen by (PROTOCOL.md 11). The rules are the ones of the screen helper
//! (`screentask`): what is protected, what is asked about, what must be the same when the "yes" comes. This file only puts them
//! around single steps; who may call at all is decided in `crate::mcp`.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::guides::RecipeStep;
use super::highlight::Highlight;
use super::pipeline::screen_question;
use super::tools::Validated;
use super::screenhelp::UiAction;
use super::screenrun::{BoxFut, ScreenRun};
use super::screentask::{is_protected, same_title, Planned};
use super::ui_snapshot::{Element, Rect, Snapshot};

/// Most elements `read_window` gives.
pub const MAX_READ: usize = 400;
/// Characters typed between two looks at the window and the field.
const CHUNK: usize = 40;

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

/// How long the mouse and the keyboard must rest before a step, and how long that is waited for.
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
}

/// What the agent has seen in one consent. The ids and the coordinates mean something only for the last reading.
#[derive(Default)]
pub struct AgentView {
    read: Option<(View, Vec<Seen>)>,
    shot: Option<(View, (u32, u32), Rect)>,
    /// The mark of the last input that was ours (or that the person had made before resting).
    own: Option<u64>,
    typed: String,
}

impl AgentView {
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

const STALE: &str = "the window or the element changed, read the window again";
const PERSON: &str = "the user is using the mouse or the keyboard";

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

    /// The person comes first: a step waits until the mouse and the keyboard rest.
    async fn wait_for_person(&self, view: &mut AgentView, patience: Patience) -> Result<(), Fail> {
        let began = Instant::now();
        loop {
            let mark = self.screen.input_mark();
            if view.own == Some(mark) {
                return Ok(());
            }
            if began.elapsed() >= patience.busy {
                return fail("paused", "the user is using the mouse or the keyboard");
            }
            tokio::time::sleep(patience.quiet).await;
            if self.screen.input_mark() == mark {
                view.own = Some(mark);
            }
        }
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

    /// Asks when the step needs it. After the "yes" the window comes back to the front and the place must be the one asked about.
    async fn permit(&self, planned: &Planned, under: Option<&Element>, front: &Front, view: &mut AgentView, person: &dyn Person, patience: Patience) -> Result<(), Fail> {
        // T73.6: what would give a command line is never done, with or without a "yes".
        let beneath = under.map(|e| Planned::Click { step: RecipeStep::of(e), id: 0 });
        if let Some(why) = self.refusal(planned).or_else(|| beneath.as_ref().filter(|_| !matches!(planned, Planned::Key { .. })).and_then(|p| self.refusal(p))) {
            return fail("protected", why);
        }
        if self.question(planned, under, view, None).is_none() {
            return Ok(());
        }
        let (mark, chat) = self.mark_of(planned);
        if mark.is_none() {
            return fail("stale", "it cannot be read where the message goes, so it is not sent; ask the user to send it");
        }
        let Some(ask) = self.question(planned, under, view, chat.as_ref()) else { return fail("stale", STALE) };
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
        if self.screen.foreground() != front.window {
            // The "yes" was pressed in the window of Aisana.
            if self.screen.focus_window(front.window).is_err() {
                return fail("stale", STALE);
            }
            tokio::time::sleep(self.settle).await;
        }
        self.wait_for_person(view, patience).await?;
        if self.show_only() {
            return fail("show_only", "the user switched pressing off");
        }
        if self.screen.foreground() != front.window || self.mark_of(planned).0 != mark {
            return fail("stale", STALE);
        }
        if let Some(why) = self.refusal(planned) {
            return fail("protected", why);
        }
        Ok(())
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
    fn again(&self, was: &Element) -> Result<Element, Fail> {
        let now = self.screen.read().unwrap_or_default();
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

    /// What a press at the middle of `rect` lands on; an error when another window lies over it.
    fn under(&self, rect: Rect, window: u64) -> Result<Option<Element>, Fail> {
        let (x, y) = (rect.x + rect.width / 2, rect.y + rect.height / 2);
        let top = self.screen.window_at(x, y);
        if top != window && !self.screen.content(window).contains(&top) {
            return fail("stale", "another window covers that place");
        }
        Ok(self.screen.element_at(x, y))
    }

    async fn after_step(&self, view: &mut AgentView, wait: Duration) -> Reply {
        // T73.10: marked before the wait: what the person does meanwhile is not taken for ours.
        view.own = Some(self.after_own(view.own.unwrap_or_default()));
        tokio::time::sleep(wait).await;
        Reply::Data(json!({ "ok": true }))
    }

    /// One call of an agent that has the consent. `apps`: the names of the installed programs.
    pub async fn agent_call(&self, call: &Call, view: &mut AgentView, apps: &[String], person: &dyn Person, patience: Patience) -> Result<Reply, Fail> {
        match call {
            Call::ReadWindow => {
                let front = self.front()?;
                let content = self.screen.content(front.window);
                let screen = self.screen.clone();
                let mut seen = tokio::task::spawn_blocking(move || screen.read()).await.ok().flatten().ok_or(Fail("not_found", "this window cannot be read, take a screenshot".into()))?;
                let now = self.front()?;
                if now.window != front.window || now.process != front.process || same_title(&now.title) != same_title(&front.title) || self.screen.content(now.window) != content {
                    return fail("stale", STALE);
                }
                let truncated = seen.len() > MAX_READ;
                seen.truncate(MAX_READ);
                let elements: Vec<Value> = seen
                    .iter()
                    .map(|s| {
                        let mut e = json!({ "id": s.element.id, "role": s.element.role, "name": s.element.name, "enabled": s.enabled });
                        if let (Some(v), false) = (&s.value, s.password) {
                            e["value"] = json!(v);
                        }
                        e
                    })
                    .collect();
                let id = new_id();
                let answer = json!({ "snapshot": id, "program": front.process, "title": front.title, "elements": elements, "truncated": truncated });
                view.read = Some((View { id, window: front.window, process: front.process, title: front.title }, seen));
                view.shot = None;
                Ok(Reply::Data(answer))
            }
            Call::Screenshot => {
                let front = self.front()?;
                let (screen, list) = (self.screen.clone(), self.blocked_apps());
                let shot = tokio::task::spawn_blocking(move || screen.shot(&list)).await.ok().flatten().ok_or(Fail("not_found", "no picture of this window".into()))?;
                // Taken only if the same allowed window was in front before and after it.
                let now = self.front()?;
                if now.window != front.window || same_title(&now.title) != same_title(&front.title) {
                    return fail("stale", STALE);
                }
                let id = new_id();
                let about = json!({ "snapshot": id, "program": front.process, "title": front.title, "width": shot.width, "height": shot.height });
                view.shot = Some((View { id, window: front.window, process: front.process, title: front.title }, (shot.width, shot.height), shot.place));
                Ok(Reply::Picture { png: shot.png, about })
            }
            Call::Click { snapshot, id } => {
                let Some((seen_in, list)) = view.read.as_ref() else { return fail("stale", "read the window first") };
                let front = self.same_view(seen_in, Some(snapshot))?;
                let was = list.iter().find(|s| s.element.id == *id).map(|s| s.element.clone()).ok_or(Fail("not_found", "there is no such id in this snapshot".into()))?;
                let e = self.again(&was)?;
                if self.show_only() {
                    return self.only_shown(Some((e.rect, &e.name)));
                }
                self.wait_for_person(view, patience).await?;
                let under = self.under(e.rect, front.window)?;
                let named = !e.name.trim().is_empty();
                let planned = if named { Planned::Click { step: RecipeStep::of(&e), id: e.id } } else { Planned::ClickAt { rect: e.rect, name: e.role.clone() } };
                self.permit(&planned, under.as_ref().or(Some(&e)), &front, view, person, patience).await?;
                if let Some((seen_in, _)) = view.read.as_ref() {
                    self.same_view(seen_in, None)?;
                }
                let e = self.again(&was)?;
                if self.under(e.rect, front.window)?.map(|u| (u.role, u.name)) != under.map(|u| (u.role, u.name)) {
                    return fail("stale", STALE);
                }
                self.unstopped()?;
                self.untouched(view)?;
                self.screen.perform(e.rect, UiAction::Click).map_err(|why| Fail("not_found", why))?;
                Ok(self.after_step(view, self.settle).await)
            }
            Call::ClickXy { snapshot, x, y } => {
                let Some((seen_in, (w, h), place)) = view.shot.as_ref() else { return fail("stale", "take a screenshot first") };
                let front = self.same_view(seen_in, Some(snapshot))?;
                let (w, h, place) = (*w as i32, *h as i32, *place);
                if !(0..w).contains(x) || !(0..h).contains(y) {
                    return fail("invalid_args", "the point is outside the picture");
                }
                let at = |v: i32, len: i32, of: i32| (i64::from(v) * i64::from(len) / i64::from(of.max(1))) as i32;
                let point = Rect { x: place.x + at(*x, place.width, w) - 1, y: place.y + at(*y, place.height, h) - 1, width: 2, height: 2 };
                if self.show_only() {
                    return self.only_shown(Some((point, "")));
                }
                self.wait_for_person(view, patience).await?;
                let under = self.under(point, front.window)?;
                // The name of a whole page or a pane says nothing about the point: that is asked about like no name.
                let known = under.clone().filter(|e| !e.name.trim().is_empty() && !matches!(e.role.as_str(), "other" | "document"));
                let planned = match &known {
                    Some(e) => Planned::Click { step: RecipeStep::of(e), id: 0 },
                    None => Planned::ClickAt { rect: point, name: format!("{x}, {y}") },
                };
                self.permit(&planned, known.as_ref(), &front, view, person, patience).await?;
                if let Some((seen_in, ..)) = view.shot.as_ref() {
                    self.same_view(seen_in, None)?;
                }
                if self.under(point, front.window)?.map(|u| (u.role, u.name)) != under.map(|u| (u.role, u.name)) {
                    return fail("stale", STALE);
                }
                self.unstopped()?;
                self.untouched(view)?;
                self.screen.perform(point, UiAction::Click).map_err(|why| Fail("not_found", why))?;
                Ok(self.after_step(view, self.settle).await)
            }
            Call::TypeText(text) => {
                let front = self.meant_for(view)?;
                if self.show_only() {
                    return self.only_shown(None);
                }
                self.wait_for_person(view, patience).await?;
                let field = self.screen.focused();
                if field.password {
                    return fail("protected", "the focus is in a password field, or it cannot be told; the user types passwords");
                }
                if let Some(why) = self.refusal(&Planned::Type { text: String::new() }) {
                    return fail("protected", why);
                }
                // Letters are commands outside a text, and a space presses the focused button: no question would be asked.
                if !field.editable {
                    return fail("not_found", "no text field has the focus; click one first");
                }
                // T73.7: a name alone never goes into an address bar: the full path of that folder does.
                let words = self.address_words(text).map_err(|why| Fail("not_found", why))?.unwrap_or_else(|| text.clone());
                let chars: Vec<char> = words.chars().collect();
                for (n, part) in chars.chunks(CHUNK).enumerate() {
                    // The words go only where they were meant to: another window or another field ends the typing.
                    if self.screen.foreground() != front.window || !self.screen.focused().same_field(&field) && n > 0 || self.screen.focused().password {
                        return fail("stale", &format!("the field changed after {} characters", n * CHUNK));
                    }
                    self.unstopped()?;
                    // T73.13: the person's own input between two portions pauses, as with the local helper.
                    self.untouched(view)?;
                    let (screen, part) = (self.screen.clone(), part.iter().collect::<String>());
                    tokio::task::spawn_blocking(move || screen.type_text(&part)).await.map_err(|e| Fail("not_found", e.to_string()))?.map_err(|why| Fail("not_found", why))?;
                    view.own = Some(self.after_own(view.own.unwrap_or_default()));
                    // A gap in which what the person does shows.
                    tokio::time::sleep(self.tick).await;
                }
                self.untouched(view)?;
                let mark = self.typed_into_address_bar(view.own.unwrap_or_default()).await.map_err(|why| Fail("not_found", why))?;
                let Some(mark) = mark else { return fail("paused", PERSON) };
                view.typed = text.clone();
                view.own = Some(mark);
                tokio::time::sleep(self.settle).await;
                let done = Reply::Data(json!({ "ok": true }));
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
                self.wait_for_person(view, patience).await?;
                let code = KEYS.iter().find(|(name, _)| name == key).map(|(_, code)| *code).ok_or(Fail("invalid_args", "this key is not allowed".into()))?;
                let planned = Planned::Key { key: code.into() };
                self.permit(&planned, None, &front, view, person, patience).await?;
                self.meant_for(view)?;
                self.unstopped()?;
                self.untouched(view)?;
                self.screen.key(code).map_err(|why| Fail("not_found", why))?;
                Ok(self.after_step(view, if code == "enter" { self.settle * 8 } else { self.settle }).await)
            }
            Call::Scroll { down, amount } => {
                let front = self.meant_for(view)?;
                if self.show_only() {
                    return self.only_shown(None);
                }
                self.wait_for_person(view, patience).await?;
                let at = self.screen.snapshot().and_then(|s: Snapshot| s.elements.get(s.elements.len() / 2).map(|e| e.rect)).ok_or(Fail("not_found", "nothing to scroll".into()))?;
                for _ in 0..*amount {
                    if self.screen.foreground() != front.window {
                        return fail("stale", STALE);
                    }
                    self.under(at, front.window)?;
                    self.unstopped()?;
                    self.untouched(view)?;
                    self.screen.perform(at, if *down { UiAction::ScrollDown } else { UiAction::ScrollUp }).map_err(|why| Fail("not_found", why))?;
                    view.own = Some(self.after_own(view.own.unwrap_or_default()));
                    tokio::time::sleep(self.settle / 4).await;
                }
                Ok(self.after_step(view, self.settle).await)
            }
            Call::OpenApp(name) => {
                // A protected window may be in front: opening another program is the way out of it.
                if let Err(e) = self.front() {
                    if e.0 != "protected" {
                        return Err(e);
                    }
                }
                let Some(app) = apps.iter().find(|a| a.eq_ignore_ascii_case(name) || a.to_lowercase() == name.to_lowercase()) else {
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
                self.wait_for_person(view, patience).await?;
                self.screen.open_app(app).map_err(|why| Fail(if why == super::screentask::PROTECTED_PROGRAM { "protected" } else { "not_found" }, why))?;
                self.browser_ready(app).await;
                (view.read, view.shot) = (None, None);
                Ok(self.after_step(view, self.settle * 10).await)
            }
            Call::Wait(ms) => {
                tokio::time::sleep(Duration::from_millis(*ms)).await;
                Ok(Reply::Data(json!({ "ok": true })))
            }
            Call::AskUser(question) => match person.ask(question.clone()).await {
                Some(answer) => Ok(Reply::Data(json!({ "answer": answer }))),
                None => fail("denied", "the user did not answer"),
            },
        }
    }

    /// T73.10: "stop" and Esc, right before anything is pressed or typed.
    fn unstopped(&self) -> Result<(), Fail> {
        if self.stop.load(Ordering::SeqCst) || self.screen.esc_down() {
            return fail("stopped", "the user stopped it");
        }
        Ok(())
    }

    /// T73.13: nothing but our own input since the person rested.
    fn untouched(&self, view: &AgentView) -> Result<(), Fail> {
        if view.own != Some(self.screen.input_mark()) {
            return fail("paused", PERSON);
        }
        Ok(())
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
        self.claim_task().then(|| Claim(self.clone()))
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

    pub async fn back_to(&self, window: u64) {
        if self.screen.foreground() != window && self.screen.focus_window(window).is_ok() {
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
