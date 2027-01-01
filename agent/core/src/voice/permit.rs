//! T73.18: one gate before every action. A method of `Screen` that types, presses or opens something takes a [`Permit`]
//! and calls [`Permit::check`] as its last step, after every reading and every wait. A permit is made only here, from what
//! was so when the decision was made:
//! - what the person had done when the request began (a new request, a "yes" or "continue"; it is never taken again
//!   because time passed or a program opened);
//! - the window in front: its handle, its process and when that process began, and the windows that show its content;
//! - for a press: the window the element was read from;
//! - for an opening: the files it opens.
//!
//! When one of them is not so any more, nothing is done. One action that is already with Windows cannot be taken back.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use super::play::Opened;
use super::screenrun::{Screen, ScreenRun};
use super::ui_snapshot::Rect;

/// "Stop" or Esc.
pub const STOPPED: &str = "Stopped";
/// The person used the mouse or the keyboard, or it cannot be told any more whether they did.
pub const PERSON: &str = super::screensearch::PERSON_CAME;
/// Another window, another content window, another file, or something lies over the place.
pub const CHANGED: &str = "The window changed, nothing was pressed";

/// One window, told apart from a later one with the same handle. The default is "no such window".
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WindowId {
    pub handle: u64,
    pub pid: u32,
    /// When its process began.
    pub born: u64,
}

/// What [`Screen::look`] is asked for.
pub struct LookFor<'a> {
    /// Windows that must still be the ones they were.
    pub windows: &'a [u64],
    /// Where a press goes.
    pub point: Option<(i32, i32)>,
}

/// What the last check compares, read together.
pub struct Looked {
    pub front: WindowId,
    /// The top window at the point, and the window it belongs to (a menu, a list that dropped down).
    pub at: Option<(WindowId, WindowId)>,
    pub windows: Vec<WindowId>,
    pub mark: u64,
    pub hooked: bool,
    pub esc: bool,
}

/// What the person had done when the request began.
#[derive(Debug, Clone, Copy)]
pub struct Grant {
    stops: u64,
    mark: u64,
    hooked: bool,
    /// T73.21: of a command: how many times "cancel" had come when it began; a later one takes the consent away. A task
    /// has none: it is ended by "stop" and by the watch of Esc.
    cancels: Option<u64>,
}

impl Grant {
    /// Whether the person's input can be told from ours. Without that a task of several steps does not start.
    pub(super) fn hooked(&self) -> bool {
        self.hooked
    }
}

/// T73.20: what a phrase of several commands holds between them.
pub(super) struct Held {
    /// T73.21: which consent this is; the commands of the phrase carry the number.
    id: u64,
    grant: Grant,
    front: WindowId,
    /// T73.22: the program of that window (exe and app of Store): after "press" another window of it counts too.
    program: (String, String),
    /// T73.21: a command opened something that cannot be named: nothing is typed or pressed after it.
    lost: bool,
    watch: Option<Box<dyn Send>>,
}

/// T73.21: what the pipeline tells a command at the moment it decides on it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Ticket {
    /// How many times "cancel" (Esc) had come.
    pub cancels: u64,
    /// The command is one of a phrase of several.
    pub phrase: bool,
}

/// T73.21: the consent one command runs on, taken once when it starts and carried with it to the typing, to the press
/// and to the wait after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Consent {
    cancels: u64,
    /// The number of the consent of its phrase; `None`: the command is not one of a phrase.
    phrase: Option<u64>,
}

impl Consent {
    pub fn in_phrase(&self) -> bool {
        self.phrase.is_some()
    }

    /// How many "cancel"s had come when the command began.
    pub fn cancels(&self) -> u64 {
        self.cancels
    }
}

/// The same program: the same app of Store, or for a plain program the same exe. Nothing known is never the same.
fn same_program(a: &(String, String), b: &(String, String)) -> bool {
    if !a.1.is_empty() || !b.1.is_empty() {
        a.1.eq_ignore_ascii_case(&b.1)
    } else {
        !a.0.is_empty() && a.0.eq_ignore_ascii_case(&b.0)
    }
}

/// The window in front and its content windows, as they were when something was decided on them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scene {
    pub(super) front: WindowId,
    pub(super) content: Vec<WindowId>,
}

/// Where a press goes: the point, and the window the element was read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Aim {
    point: (i32, i32),
    source: WindowId,
}

impl Aim {
    /// The window the press goes into.
    pub(super) fn source(&self) -> WindowId {
        self.source
    }
}

/// The files an opening was decided on: the path and what told the file apart then.
pub type Files = Vec<(PathBuf, String)>;

pub struct Permit {
    grant: Grant,
    scene: Scene,
    aim: Option<Aim>,
    files: Files,
    /// T80.7: the field a text was decided on; `None`: nothing here changes a text.
    field: Option<super::screentask::Focused>,
    stops: Arc<AtomicU64>,
    cancels: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
}

impl Permit {
    pub(super) fn on(mut self, aim: Aim) -> Permit {
        self.aim = Some(aim);
        self
    }

    pub(super) fn keeping(mut self, files: Files) -> Permit {
        self.files = files;
        self
    }

    /// T80.7: a text goes only into the field it was decided on and never into a password field. Looked at with every
    /// full check: before each part of a typing and before a key that changes a text.
    pub(super) fn into_field(mut self, field: super::screentask::Focused) -> Permit {
        self.field = Some(field);
        self
    }

    /// The last step before typing, pressing or opening.
    pub fn check<S: Screen + ?Sized>(&self, screen: &S) -> Result<(), String> {
        self.compare(screen, true)?;
        match &self.field {
            Some(was) => {
                let now = screen.focused();
                // A key outside a text (Delete on a chosen file) has no field to stay in.
                if now.password || was.editable && !now.same_field(was) {
                    return Err(CHANGED.into());
                }
                Ok(())
            }
            None => Ok(()),
        }
    }

    /// Between two characters of one text. Without the hooks our own characters move the mark, so it says nothing there.
    pub fn check_again<S: Screen + ?Sized>(&self, screen: &S) -> Result<(), String> {
        self.compare(screen, self.grant.hooked)
    }

    /// Before a window of ours is brought to the front, which types and presses nothing. The mark is not looked at: the
    /// keys and clicks of the person are counted by `front` itself, a move of their mouse is no reason to stay behind
    /// (T73.14), and Windows moves the time of the last input by itself when Explorer opens a window of a folder.
    pub fn check_switch<S: Screen + ?Sized>(&self, screen: &S) -> Result<(), String> {
        self.compare(screen, false)
    }

    fn compare<S: Screen + ?Sized>(&self, screen: &S, marked: bool) -> Result<(), String> {
        // The files first: this reads the disk, and nothing that can be looked at quickly should be older than it.
        let other_file = self.files.iter().any(|(path, was)| super::shellguard::identity_of(path) != *was);
        let handles: Vec<u64> = self.scene.content.iter().map(|w| w.handle).collect();
        let now = screen.look(&LookFor { windows: &handles, point: self.aim.map(|a| a.point) });
        let cancelled = self.grant.cancels.is_some_and(|was| self.cancels.load(Ordering::SeqCst) != was);
        if cancelled || self.stops.load(Ordering::SeqCst) != self.grant.stops || now.esc || self.running.load(Ordering::SeqCst) && self.stop.load(Ordering::SeqCst) {
            return Err(STOPPED.into());
        }
        if marked && (now.mark != self.grant.mark || self.grant.hooked && !now.hooked) {
            return Err(PERSON.into());
        }
        let covered = self.aim.is_some_and(|aim| !now.at.is_some_and(|(top, of)| top == aim.source || of == aim.source));
        if other_file || now.front.handle == 0 || now.front != self.scene.front || now.windows != self.scene.content || covered {
            return Err(CHANGED.into());
        }
        Ok(())
    }
}

impl ScreenRun {
    /// The request begins here: a new one, a "yes" or "continue".
    pub(super) fn grant(&self) -> Grant {
        let stops = self.stops.load(Ordering::SeqCst);
        let mark = self.screen.input_mark();
        Grant { stops, mark, hooked: self.screen.tells_own_input(), cancels: None }
    }

    /// The same for one command: a "cancel" after it takes it away (T73.21).
    pub(super) fn command_grant(&self, consent: Consent) -> Grant {
        Grant { cancels: Some(consent.cancels), ..self.grant() }
    }

    /// T73.21: "cancel" or Esc: what the commands in flight would still type or press is not theirs any more.
    pub fn cancel_commands(&self) {
        self.cancels.fetch_add(1, Ordering::SeqCst);
    }

    pub fn cancels(&self) -> u64 {
        self.cancels.load(Ordering::SeqCst)
    }

    /// The ticket of a command that is decided on now.
    pub fn ticket(&self, phrase: bool) -> Ticket {
        Ticket { cancels: self.cancels(), phrase }
    }

    /// Taken once, when the command starts.
    pub fn consent(&self, ticket: Ticket) -> Consent {
        // No consent of a phrase has the number 0: a command whose phrase holds none is stopped.
        let phrase = ticket.phrase.then(|| self.chain.lock().unwrap().as_ref().map_or(0, |held| held.id));
        Consent { cancels: ticket.cancels, phrase }
    }

    /// T73.20: one consent for all the commands of a phrase, taken before the first one (and again at a "yes" inside it);
    /// the watch of the person's input stays until [`ScreenRun::release_chain`].
    pub fn hold_chain(&self) {
        self.hold_chain_for(self.cancels());
    }

    /// The same for a phrase that was decided on when `cancels` "cancel"s had come. A phrase that goes on (a "yes"
    /// inside it) keeps its window and whether that window is known at all: the "yes" is a new consent of the person, it
    /// says nothing about the window in front (T73.22).
    pub fn hold_chain_for(&self, cancels: u64) {
        let (kept, watch) = match self.chain.lock().unwrap().take() {
            Some(held) => ((held.grant.cancels == Some(cancels)).then_some((held.front, held.program, held.lost)), held.watch),
            None => (None, None),
        };
        let watch = watch.or_else(|| self.screen.watch_input());
        let grant = Grant { cancels: Some(cancels), ..self.grant() };
        let (front, program, lost) = kept.unwrap_or_else(|| {
            let handle = self.screen.foreground();
            (self.screen.identity(handle), self.screen.program_of(handle), false)
        });
        let id = self.consents.fetch_add(1, Ordering::SeqCst) + 1;
        let mut chain = self.chain.lock().unwrap();
        // Cancelled while it was being taken: there is no phrase to hold it for.
        if self.cancels() == cancels {
            *chain = Some(Held { id, grant, front, program, lost, watch });
        }
    }

    /// The phrase is over.
    pub fn release_chain(&self) {
        *self.chain.lock().unwrap() = None;
    }

    /// Whether a phrase of several commands is being carried out.
    pub fn in_chain(&self) -> bool {
        self.chain.lock().unwrap().is_some()
    }

    /// What the command runs on: its own consent, the window it is meant for and whether that window can be told at all;
    /// `None` outside a phrase. A consent that is gone or replaced by another is "stopped", never a permission.
    pub(super) fn held_by(&self, consent: Consent) -> Result<Option<(Grant, WindowId, bool)>, String> {
        if self.cancels() != consent.cancels {
            return Err(STOPPED.into());
        }
        let Some(id) = consent.phrase else { return Ok(None) };
        let chain = self.chain.lock().unwrap();
        match chain.as_ref().filter(|held| held.id == id) {
            Some(held) => Ok(Some((held.grant, held.front, held.lost))),
            None => Err(STOPPED.into()),
        }
    }

    fn with_held(&self, consent: Consent, change: impl FnOnce(&mut Held)) {
        if let Some(held) = self.chain.lock().unwrap().as_mut().filter(|held| Some(held.id) == consent.phrase) {
            change(held);
        }
    }

    /// The window the next command of the phrase is meant for; 0 outside a phrase.
    pub fn front_of(&self, consent: Consent) -> u64 {
        self.held_by(consent).ok().flatten().map_or(0, |(_, front, _)| front.handle)
    }

    /// When a command starts. `into_front`: it types, presses or sends keys into the window in front.
    pub fn check_start(&self, consent: Consent, into_front: bool) -> Result<(), String> {
        match self.held_by(consent)? {
            None => Ok(()),
            Some((grant, _, true)) => {
                self.untouched(&grant)?;
                if into_front { Err(CHANGED.into()) } else { Ok(()) }
            }
            Some(_) => self.check_command(consent, true),
        }
    }

    /// Right before a command types or presses (`first`), and between the characters of its text.
    pub fn check_command(&self, consent: Consent, first: bool) -> Result<(), String> {
        let Some((grant, front, lost)) = self.held_by(consent)? else {
            return if self.screen.esc_down() { Err(STOPPED.into()) } else { Ok(()) };
        };
        if lost {
            self.untouched(&grant)?;
            return Err(CHANGED.into());
        }
        let permit = self.permit(&grant, &Scene { front, content: Vec::new() });
        if first {
            permit.check(self.screen.as_ref())
        } else {
            permit.check_again(self.screen.as_ref())
        }
    }

    /// T73.22: for what types and presses nothing in the window in front (a program that starts, the sound, a result in
    /// a window that was found): the command was not taken back, and in a phrase the person has done nothing.
    pub fn check_taken_back(&self, consent: Consent) -> Result<(), String> {
        match self.held_by(consent)? {
            None => {
                if self.screen.esc_down() { Err(STOPPED.into()) } else { Ok(()) }
            }
            Some((grant, _, _)) => self.untouched(&grant),
        }
    }

    /// Whether the person has done nothing since the consent; the window in front is not looked at.
    fn untouched(&self, grant: &Grant) -> Result<(), String> {
        let cancelled = grant.cancels.is_some_and(|was| self.cancels() != was);
        if cancelled || self.stops.load(Ordering::SeqCst) != grant.stops || self.screen.esc_down() {
            return Err(STOPPED.into());
        }
        if self.screen.input_mark() != grant.mark || grant.hooked && !self.screen.tells_own_input() {
            return Err(PERSON.into());
        }
        Ok(())
    }

    /// Between two commands of a phrase: waits until what the last one opened is in front (else the window in front has
    /// stopped changing), and takes it as the window of the next one. The consent is not taken again.
    ///
    /// The next command types or presses only into a window that is known to be the right one (T73.22): the window of
    /// what was opened; after a command that opens nothing, the window that was there before; after "press" (`pressed`)
    /// also another window of the same program. Anything else, and what cannot be named (T73.21), leaves the phrase
    /// without a window.
    pub fn chain_settle(&self, consent: Consent, opened: Option<&Opened>, pressed: bool) -> Result<(), String> {
        let Some((grant, before, _)) = self.held_by(consent)? else { return Ok(()) };
        if opened == Some(&Opened::Unknown) {
            self.with_held(consent, |held| held.lost = true);
            return self.untouched(&grant);
        }
        let limit = if opened.is_some() { self.open_wait * 2 } else { self.open_wait / 2 };
        let began = std::time::Instant::now();
        let mut last: Option<(u64, std::time::Instant)> = None;
        let front = loop {
            self.held_by(consent)?;
            self.untouched(&grant)?;
            let front = self.screen.foreground();
            let since = match last {
                Some((was, since)) if was == front => since,
                _ => std::time::Instant::now(),
            };
            last = Some((front, since));
            // A name in a title says nothing about the window that was in front before the command.
            let there = opened.is_none_or(|what| front != 0 && self.screen.shows(front, what, front != before.handle));
            if there && since.elapsed() >= self.settle {
                break front;
            }
            if began.elapsed() >= limit {
                if opened.is_some() {
                    return Err(CHANGED.into());
                }
                break front;
            }
            std::thread::sleep(self.tick.min(std::time::Duration::from_millis(50)));
        };
        let (handle, front) = (front, self.screen.identity(front));
        if opened.is_some() {
            let program = self.screen.program_of(handle);
            self.with_held(consent, |held| (held.front, held.program, held.lost) = (front, program, false));
        } else if front != before {
            // Only "press" may have brought up another window of its own program: a dialog, a new window.
            let program = pressed.then(|| self.screen.program_of(handle));
            self.with_held(consent, |held| match program {
                Some(program) if front.handle != 0 && same_program(&held.program, &program) => held.front = front,
                _ => held.lost = true,
            });
        }
        self.held_by(consent)?;
        self.untouched(&grant)
    }

    /// Just before a command of a phrase starts a program or a page: what Windows does by itself then is not the
    /// person's (T73.19). Nothing to say outside a phrase.
    pub fn opening(&self, consent: Consent) {
        if matches!(self.held_by(consent), Ok(Some(_))) {
            self.screen.opening();
        }
    }
    /// The watch of the person's input for a single action; a task, a call of an agent and a phrase hold their own.
    pub(super) fn watch_one(&self) -> Option<Box<dyn Send>> {
        if self.task_running.load(Ordering::SeqCst) || self.in_chain() {
            return None;
        }
        self.screen.watch_input()
    }

    /// Whether "stop" or Esc was said, or the person used the mouse or the keyboard, since the request began: for a quick
    /// end after a long wait. What is typed, pressed or opened is checked by the permit itself.
    pub(super) fn moved(&self, grant: &Grant) -> bool {
        self.screen.input_mark() != grant.mark
    }

    /// Taken before the window is read.
    pub(super) fn scene(&self) -> Scene {
        let handle = self.screen.foreground();
        let front = self.screen.identity(handle);
        let content = self.screen.content(handle).into_iter().map(|w| self.screen.identity(w)).collect();
        Scene { front, content }
    }

    pub(super) fn permit(&self, grant: &Grant, scene: &Scene) -> Permit {
        Permit { grant: *grant, scene: scene.clone(), aim: None, files: Vec::new(), field: None, stops: self.stops.clone(), cancels: self.cancels.clone(), stop: self.stop.clone(), running: self.task_running.clone() }
    }

    /// Right after an element is read: the window it was read from, when that is the window in front, its content or
    /// something that belongs to them. Else another window covers the place.
    pub(super) fn aim_at(&self, scene: &Scene, rect: Rect) -> Result<Aim, String> {
        let point = (rect.x + rect.width / 2, rect.y + rect.height / 2);
        let top = self.screen.window_at(point.0, point.1);
        let source = self.screen.identity(top);
        let of = self.screen.identity(self.screen.owner_of(top));
        if [source, of].iter().any(|w| w.handle != 0 && (*w == scene.front || scene.content.contains(w))) {
            Ok(Aim { point, source })
        } else {
            Err(CHANGED.into())
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::voice::guides::Guides;
    use crate::voice::highlight::{Highlighter, Recorder};
    use crate::voice::screenrun::{NoGuideSink, WinScreen};
    use std::time::Instant;

    /// What the gate costs on the real windows. Nothing is typed or pressed.
    #[test]
    #[ignore = "reads the real desktop: run by hand with -- --ignored --nocapture"]
    fn t7318_live_the_last_check_takes_a_few_milliseconds() {
        let dir = tempfile::tempdir().unwrap();
        let run = ScreenRun::new(Arc::new(WinScreen::new()), Highlighter::new(Arc::new(Recorder::default())), Guides::new(dir.path()), Arc::new(NoGuideSink), vec![]);
        let file = dir.path().join("a.txt");
        std::fs::write(&file, b"x").unwrap();
        let _watching = run.watch_one();
        let began = Instant::now();
        let mut scene = run.scene();
        let read = began.elapsed();
        // As a program with two content windows would have them.
        scene.content.extend([scene.front, scene.front]);
        let grant = run.grant();
        let top = run.screen.window_at(900, 500);
        let aim = Aim { point: (900, 500), source: run.screen.identity(top) };
        let permit = run.permit(&grant, &scene).on(aim).keeping(vec![(file.clone(), crate::voice::shellguard::identity_of(&file))]);
        let mut times = Vec::new();
        let mut answers = std::collections::BTreeMap::new();
        for _ in 0..500 {
            let at = Instant::now();
            let answer = permit.check(run.screen.as_ref());
            times.push(at.elapsed().as_micros());
            *answers.entry(answer.err().unwrap_or_else(|| "ok".into())).or_insert(0) += 1;
        }
        times.sort_unstable();
        println!("scene {} us, hooked {}, content {}; check: median {} us, p99 {} us, max {} us; {answers:?}", read.as_micros(), grant.hooked(), scene.content.len(), times[250], times[495], times[499]);
        assert!(times[495] <= 5_000, "{} us", times[495]);
    }
}