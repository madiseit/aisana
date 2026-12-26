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
}

impl Grant {
    /// Whether the person's input can be told from ours. Without that a task of several steps does not start.
    pub(super) fn hooked(&self) -> bool {
        self.hooked
    }
}

/// T73.20: what a phrase of several commands holds between them.
pub(super) struct Held {
    grant: Grant,
    front: WindowId,
    watch: Option<Box<dyn Send>>,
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
    stops: Arc<AtomicU64>,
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

    /// The last step before typing, pressing or opening.
    pub fn check<S: Screen + ?Sized>(&self, screen: &S) -> Result<(), String> {
        self.compare(screen, true)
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
        if self.stops.load(Ordering::SeqCst) != self.grant.stops || now.esc || self.running.load(Ordering::SeqCst) && self.stop.load(Ordering::SeqCst) {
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
        Grant { stops, mark, hooked: self.screen.tells_own_input() }
    }

    /// T73.20: one consent for all the commands of a phrase, taken before the first one (and again at a "yes" inside it);
    /// the watch of the person's input stays until [`ScreenRun::release_chain`].
    pub fn hold_chain(&self) {
        let before = self.chain.lock().unwrap().take();
        let watch = before.and_then(|held| held.watch).or_else(|| self.screen.watch_input());
        let grant = self.grant();
        let front = self.screen.identity(self.screen.foreground());
        *self.chain.lock().unwrap() = Some(Held { grant, front, watch });
    }

    /// The phrase is over.
    pub fn release_chain(&self) {
        *self.chain.lock().unwrap() = None;
    }

    /// The consent of the phrase that is being carried out and the window its next command is meant for.
    pub(super) fn held(&self) -> Option<(Grant, WindowId)> {
        self.chain.lock().unwrap().as_ref().map(|held| (held.grant, held.front))
    }

    /// Whether a phrase of several commands is being carried out.
    pub fn in_chain(&self) -> bool {
        self.held().is_some()
    }

    /// Before a command of a phrase, and right before it types or presses; nothing to say outside a phrase.
    pub fn chain_check(&self) -> Result<(), String> {
        self.chain_typing(true)
    }

    /// The same between the characters of a text (`first` is `false` after the first one).
    pub fn chain_typing(&self, first: bool) -> Result<(), String> {
        let Some((grant, front)) = self.held() else { return Ok(()) };
        let permit = self.permit(&grant, &Scene { front, content: Vec::new() });
        if first {
            permit.check(self.screen.as_ref())
        } else {
            permit.check_again(self.screen.as_ref())
        }
    }

    /// Whether the person has done nothing since the consent; the window in front is not looked at.
    fn untouched(&self, grant: &Grant) -> Result<(), String> {
        if self.stops.load(Ordering::SeqCst) != grant.stops || self.screen.esc_down() {
            return Err(STOPPED.into());
        }
        if self.screen.input_mark() != grant.mark || grant.hooked && !self.screen.tells_own_input() {
            return Err(PERSON.into());
        }
        Ok(())
    }

    /// Between two commands of a phrase: waits until what the last one opened is in front (else the window in front has
    /// stopped changing), and takes it as the window of the next one. The consent is not taken again.
    pub fn chain_settle(&self, opened: Option<&Opened>) -> Result<(), String> {
        let Some((grant, before)) = self.held() else { return Ok(()) };
        let limit = if opened.is_some() { self.open_wait * 2 } else { self.open_wait / 2 };
        let began = std::time::Instant::now();
        let mut last: Option<(u64, std::time::Instant)> = None;
        let front = loop {
            self.untouched(&grant)?;
            let front = self.screen.foreground();
            let since = match last {
                Some((was, since)) if was == front => since,
                _ => std::time::Instant::now(),
            };
            last = Some((front, since));
            let there = match opened {
                Some(Opened::Program { program, name }) => front != 0 && self.screen.shows(front, program, name),
                Some(Opened::Window) => front != 0 && front != before.handle,
                None => true,
            };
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
        let front = self.screen.identity(front);
        if let Some(held) = self.chain.lock().unwrap().as_mut() {
            held.front = front;
        }
        self.untouched(&grant)
    }

    /// Just before a command of a phrase starts a program or a page: what Windows does by itself then is not the
    /// person's (T73.19). Nothing to say outside a phrase.
    pub fn opening(&self) {
        if self.in_chain() {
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
        Permit { grant: *grant, scene: scene.clone(), aim: None, files: Vec::new(), stops: self.stops.clone(), stop: self.stop.clone(), running: self.task_running.clone() }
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