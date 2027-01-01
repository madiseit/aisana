//! T80.0, T80.1, T80.4: the loop of one request. The model writes a plan, its steps are done one by one as they arrive,
//! then the window is read again and only the changes are told. Every step goes through the tools of `mcp`, so the gates of
//! the screen helper hold here too. The person may say "wait", "go on" or change the task while it runs, and a hand on the
//! mouse makes it wait.

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::Value;
use tokio::sync::mpsc;

use super::plan::{holds, Listing, PlanStream, Step, Verdict};
use crate::voice::screenagent::{Call, Fail};

pub type Fut<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    pub user: bool,
    pub text: String,
    /// A picture of the window that goes with it: a PNG in base64.
    pub picture: Option<Arc<str>>,
}

/// T80.2: why the big model gave no answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelError {
    /// The server does not give this answer to this user: its exact words.
    Refused(String),
    Failed(String),
    /// Nothing reaches the server.
    Offline,
    /// The plan of the user is used up, until the time when it is known.
    Limit(Option<Reset>),
    /// The sign-in is over.
    SignIn,
}

/// When the plan of the user works again: in words, and in seconds from 1970 when the server told it in numbers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reset {
    pub said: String,
    pub at: Option<u64>,
}

/// The big model of one task. `turns` is the whole conversation; the answer goes to `out` as it comes.
pub trait Model: Send + Sync {
    fn name(&self) -> &'static str;
    fn ask(self: Arc<Self>, turns: Vec<Turn>, out: mpsc::UnboundedSender<String>) -> Fut<'static, Result<(), ModelError>>;
}

/// What works with the screen.
pub trait Hands: Send + Sync {
    fn act<'a>(&'a mut self, call: Call) -> Fut<'a, Result<Value, Fail>>;
    /// The person stopped it.
    fn stopped(&self) -> bool;
    /// The picture the last step took, once.
    fn picture(&mut self) -> Option<Arc<str>> {
        None
    }
    /// The person said more about the task: what they ask for counts from now on.
    fn asked_more(&mut self, _words: &str) {}
    /// T80.8 p.10: what the plan says of the button of the step that comes; empty when it says nothing.
    fn points(&mut self, _what: &str) {}
    /// The person took the mouse: the task waits for "go on", and they are told so.
    fn waits_for_the_mouse(&mut self) {}
}

/// T80.4: what the person says while the task runs.
#[derive(Default)]
pub struct Control {
    said: Mutex<Said>,
    stop: tokio::sync::watch::Sender<bool>,
}

#[derive(Default)]
struct Said {
    paused: bool,
    changes: Vec<String>,
}

impl Control {
    pub(super) fn stop(&self) {
        self.stop.send_replace(true);
    }

    pub(super) fn stopped(&self) -> bool {
        *self.stop.borrow()
    }

    pub(super) async fn cancelled(&self) {
        let mut stop = self.stop.subscribe();
        let _ = stop.wait_for(|stopped| *stopped).await;
    }

    pub fn pause(&self) {
        self.said.lock().unwrap().paused = true;
    }

    pub fn resume(&self) {
        self.said.lock().unwrap().paused = false;
    }

    /// New words about the task. They also end a pause: the person went on.
    pub fn change(&self, words: &str) {
        let mut said = self.said.lock().unwrap();
        said.changes.push(words.chars().take(300).collect());
        said.paused = false;
    }

    pub fn paused(&self) -> bool {
        self.said.lock().unwrap().paused
    }

    /// Whether the plan on its way is out of date.
    fn news(&self) -> bool {
        let said = self.said.lock().unwrap();
        said.paused || !said.changes.is_empty()
    }

    pub(super) fn take(&self) -> Vec<String> {
        std::mem::take(&mut self.said.lock().unwrap().changes)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub steps: usize,
    /// Time of work: a pause does not count.
    pub time: Duration,
    /// Plans in a row after which the window looks the same.
    pub idle: usize,
    /// How long one pause may last.
    pub pause: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { steps: 20, time: Duration::from_secs(180), idle: 3, pause: Duration::from_secs(600) }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    /// The window shows the request fulfilled, or a question is answered.
    Done(String),
    /// Done, as the model saw on a picture of the window: no words of it can prove that.
    Seen,
    /// The model says it cannot be done, and why.
    Failed(String),
    /// The limits of T80.1; the words say what was done and what was not.
    GaveUp(String),
    Cancelled,
    /// The person said no or waited too long, or the program is protected.
    Blocked(&'static str),
    Model(ModelError),
}

/// Wall time, without counting streamed output twice while a step is running.
#[derive(Debug, Default)]
pub struct Timing {
    pub total: Duration,
    pub model: Duration,
    pub window: Duration,
    pub actions: Duration,
    pub waits: Duration,
}

impl Timing {
    pub fn line(&self) -> String {
        format!("total={} model={} window={} actions={} waits={} ms",
            self.total.as_millis(), self.model.as_millis(), self.window.as_millis(),
            self.actions.as_millis(), self.waits.as_millis())
    }
}

#[derive(Debug)]
pub struct Report {
    pub timing: Timing,
    pub end: End,
    pub steps: usize,
    pub plans: usize,
    /// From the request to the first step that was done.
    pub first_action: Option<Duration>,
}

/// Most pictures of the window one task takes.
const MAX_PICTURES: usize = 3;
/// How long the words about a task that did not finish may take.
const SUMMARY: Duration = Duration::from_secs(30);
const STOP_NOW: &str = "Stop now: the limit of this task is reached, do no more steps. Answer {\"steps\":[],\"done\":true,\"failed\":true,\"say\":\"...\"} where say tells the user honestly, in their language, what is done and what is not.";
const EMPTY_PLAN: &str = "{\"steps\":[]}";

/// A failure the loop does not try to get around.
fn final_word(word: &str) -> bool {
    matches!(word, "stopped" | "denied" | "show_only" | "locked")
}

fn end_of(word: &'static str) -> End {
    if word == "stopped" {
        End::Cancelled
    } else {
        End::Blocked(word)
    }
}

/// Waits while the person has the task on pause.
async fn wait_pause(hands: &dyn Hands, control: &Control, most: Duration) -> Result<(), End> {
    let began = Instant::now();
    while control.paused() {
        if control.stopped() || hands.stopped() {
            return Err(End::Cancelled);
        }
        if began.elapsed() >= most {
            return Err(End::Blocked("paused"));
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    Ok(())
}

async fn act(hands: &mut dyn Hands, control: &Control, call: Call) -> Result<Value, Fail> {
    if hands.stopped() {
        return Err(Fail("stopped", String::new()));
    }
    tokio::select! {
        biased;
        () = control.cancelled() => Err(Fail("stopped", String::new())),
        result = hands.act(call) => result,
    }
}

/// The window in words, and whether it differs from the reading before. `Err`: the task ends here.
async fn look_at(hands: &mut dyn Hands, listing: &mut Listing, control: &Control, timing: &mut Timing) -> Result<(String, bool), End> {
    let start = Instant::now();
    let result = act(hands, control, Call::ReadWindow).await;
    timing.window += start.elapsed();
    match result {
        Ok(read) => Ok(listing.take(&read)),
        Err(Fail("paused", _)) => {
            control.pause();
            hands.waits_for_the_mouse();
            Ok(("The window was not read: the user took the mouse.".into(), false))
        }
        Err(Fail(word, _)) if final_word(word) => Err(end_of(word)),
        Err(Fail(word, why)) => Ok((format!("The window cannot be read ({word}: {why})."), false)),
    }
}

/// `before`: the last phrases and the result of the task before.
pub async fn run(model: Arc<dyn Model>, hands: &mut dyn Hands, control: Arc<Control>, request: &str, before: &str, limits: Limits) -> Report {
    let began = Instant::now();
    let mut report = Report { end: End::GaveUp(String::new()), steps: 0, plans: 0, first_action: None, timing: Timing::default() };
    run_task(model, hands, control, request, before, limits, began, &mut report).await;
    report.timing.total = began.elapsed();
    report
}

async fn run_task(model: Arc<dyn Model>, hands: &mut dyn Hands, control: Arc<Control>, request: &str, before: &str, limits: Limits, began: Instant, report: &mut Report) {
    let mut waited = Duration::ZERO;
    let mut listing = Listing::default();
    let window = match look_at(hands, &mut listing, &control, &mut report.timing).await {
        Ok((words, _)) => words,
        Err(end) => {
            report.end = end;
            return;
        }
    };
    let mut first = String::new();
    if !before.is_empty() {
        first.push_str(before);
        first.push('\n');
    }
    first.push_str(&format!("Request: {request}\n{window}"));
    // T80.7: what the window said before the task, and right before its latest change in it, with the program.
    let before_task = listing.texts();
    let mut before_change: Option<(Vec<String>, String)> = None;
    // The last turn is always one of the user that the model has not heard yet.
    let mut turns = vec![Turn { user: true, text: first, picture: None }];
    let mut idle = 0;
    // The snapshot id of the last picture: points are on it.
    let (mut shot, mut pictures) = (String::new(), 0);
    // T80.8: the PC itself saw that the last change of the task took.
    let mut checked = false;
    // A step that may have changed something was tried.
    let mut touched = false;
    loop {
        if control.stopped() || hands.stopped() {
            report.end = End::Cancelled;
            return;
        }
        if control.news() {
            let paused_at = Instant::now();
            let paused = wait_pause(hands, &control, limits.pause).await;
            let elapsed = paused_at.elapsed();
            report.timing.waits += elapsed;
            if let Err(end) = paused {
                report.end = end;
                return;
            }
            waited += elapsed;
            // T80.15: what was checked before new words proves nothing of them.
            checked = false;
            let changes = control.take();
            changes.iter().for_each(|c| hands.asked_more(c));
            let words = if changes.is_empty() {
                "The user made you wait and now says to go on.".to_string()
            } else {
                format!("The user changes the task now, follow this: {}", changes.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", then "))
            };
            // The window may be another one by now.
            let window = match look_at(hands, &mut listing, &control, &mut report.timing).await {
                Ok((window, _)) => window,
                Err(end) => {
                    report.end = end;
                    return;
                }
            };
            if let Some(last) = turns.last_mut() {
                last.text = format!("{}\n{words}\n{window}", last.text);
                last.picture = None;
            }
            idle = 0;
            continue;
        }
        if report.steps >= limits.steps || began.elapsed().saturating_sub(waited) >= limits.time || idle >= limits.idle {
            break;
        }
        report.plans += 1;
        let saw_picture = turns.last().is_some_and(|t| t.picture.is_some());
        let (out, mut coming) = mpsc::unbounded_channel();
        let answer = tokio::spawn(model.clone().ask(turns.clone(), out));
        let mut plan = PlanStream::default();
        let mut notes: Vec<String> = Vec::new();
        let mut done_now = 0;
        let mut broken = false;
        let mut picture: Option<Arc<str>> = None;
        // T80.15: a step of this plan was not done.
        let mut undone = false;
        'stream: loop {
            let start = Instant::now();
            let more = tokio::select! {
                biased;
                () = stop_of(hands, &control) => {
                    report.timing.model += start.elapsed();
                    report.end = End::Cancelled;
                    answer.abort();
                    return;
                }
                more = coming.recv() => more,
                () = news_of(&control) => {
                    report.timing.model += start.elapsed();
                    broken = true;
                    break;
                }
            };
            report.timing.model += start.elapsed();
            let Some(more) = more else { break };
            let steps = match plan.push(&more) {
                Ok(steps) => steps,
                Err(why) => {
                    notes.push(format!("Your answer was not a plan: {why}"));
                    (broken, undone) = (true, true);
                    break;
                }
            };
            for step in steps {
                if control.news() || report.steps >= limits.steps {
                    broken = true;
                    break 'stream;
                }
                report.steps += 1;
                hands.points(match &step {
                    Step::Click(_, what) | Step::Point { what, .. } => what,
                    _ => "",
                });
                let call = match step {
                    Step::Click(id, _) => match listing.element(id) {
                        Some(element) => Call::Click { snapshot: listing.snapshot().to_string(), id: element },
                        None => {
                            notes.push(format!("There is no element {id} now."));
                            (broken, undone) = (true, true);
                            break 'stream;
                        }
                    },
                    Step::Select(id, option) => match listing.element(id) {
                        Some(element) => Call::Select { snapshot: listing.snapshot().to_string(), id: element, option },
                        None => {
                            notes.push(format!("There is no element {id} now."));
                            (broken, undone) = (true, true);
                            break 'stream;
                        }
                    },
                    Step::Type(text) => Call::TypeText(text),
                    Step::Key(key) => Call::PressKey(key),
                    Step::Scroll { down, amount } => Call::Scroll { down, amount },
                    Step::Open(name) => Call::OpenApp(name),
                    Step::Wait(ms) => Call::Wait(ms),
                    Step::Ask(question) => Call::AskUser(question),
                    Step::Look if pictures < MAX_PICTURES => Call::Screenshot,
                    Step::Look => {
                        notes.push("No more pictures in this task.".into());
                        broken = true;
                        break 'stream;
                    }
                    Step::Point { x, y, .. } => Call::ClickXy { snapshot: shot.clone(), x, y },
                };
                let looks = call == Call::Screenshot;
                // These change nothing in the window: what was checked before them stays so.
                let reads = looks || matches!(call, Call::Wait(_) | Call::Scroll { .. } | Call::AskUser(_) | Call::PressKey("F5"));
                let waiting = matches!(call, Call::Wait(_) | Call::AskUser(_));
                // What these write or press may change what the window holds; opening and moving around show what was there.
                let changes = matches!(call, Call::Click { .. } | Call::ClickXy { .. } | Call::Select { .. } | Call::TypeText(_) | Call::PressKey("Enter" | "Backspace" | "Delete" | "Ctrl+Z"));
                let held = changes.then(|| (listing.texts(), listing.program().to_string()));
                touched |= !reads;
                let start = Instant::now();
                let result = act(hands, &control, call).await;
                let elapsed = start.elapsed();
                if waiting {
                    report.timing.waits += elapsed;
                } else if looks {
                    report.timing.window += elapsed;
                } else {
                    report.timing.actions += elapsed;
                }
                match result {
                    Ok(reply) => {
                        done_now += 1;
                        before_change = held.or(before_change);
                        if let Some(seen) = reply.get("checked").and_then(Value::as_str) {
                            notes.push(format!("The PC checked: {seen}."));
                            checked = true;
                        } else if !reads {
                            checked = false;
                        }
                        if !waiting && !looks {
                            report.first_action.get_or_insert_with(|| began.elapsed());
                        }
                        if let Some(said) = reply.get("answer").and_then(Value::as_str) {
                            notes.push(format!("The user answered: {said}"));
                        }
                        // The model has not seen the picture yet: the steps after it are not done.
                        if looks {
                            pictures += 1;
                            shot = reply.get("snapshot").and_then(Value::as_str).unwrap_or_default().to_string();
                            picture = hands.picture();
                            let size = |side| reply.get(side).and_then(Value::as_u64).unwrap_or_default();
                            notes.push(format!("The picture of the window is attached, {}x{}.", size("width"), size("height")));
                            broken = true;
                            break 'stream;
                        }
                    }
                    Err(Fail("paused", _)) => {
                        control.pause();
                        hands.waits_for_the_mouse();
                        notes.push(format!("Step {} of this plan was not done: the user took the mouse.", done_now + 1));
                        (broken, undone) = (true, true);
                        break 'stream;
                    }
                    Err(Fail(word, why)) => {
                        // T80.8: a "no" that came with new words closes the question, not the task.
                        if final_word(word) && !(word == "denied" && control.news()) {
                            report.end = end_of(word);
                            answer.abort();
                            return;
                        }
                        notes.push(format!("Step {} of this plan was not done ({word}: {why}); the steps after it were dropped.", done_now + 1));
                        (broken, undone) = (true, true);
                        break 'stream;
                    }
                }
            }
        }
        // T80.15: a step that failed takes the earlier check away: a check is of its own step.
        checked &= !undone;
        let said = if broken {
            answer.abort();
            None
        } else {
            let start = Instant::now();
            let mut answer = answer;
            let result = tokio::select! {
                biased;
                () = stop_of(hands, &control) => {
                    answer.abort();
                    report.end = End::Cancelled;
                    report.timing.model += start.elapsed();
                    return;
                }
                result = &mut answer => result,
            };
            report.timing.model += start.elapsed();
            match result {
                Ok(Ok(())) => plan.finish().map_err(|why| notes.push(format!("Your answer was not a plan: {why}"))).ok(),
                Ok(Err(e)) => {
                    report.end = End::Model(e);
                    return;
                }
                Err(e) => {
                    report.end = End::Model(ModelError::Failed(e.to_string()));
                    return;
                }
            }
        };
        let text = if plan.text().is_empty() { EMPTY_PLAN } else { plan.text() };
        turns.push(Turn { user: false, text: text.to_string(), picture: None });
        // What was said meanwhile comes first: the top of the loop takes it, waits and reads the window anew.
        if control.news() {
            turns.push(Turn { user: true, text: notes.join("\n"), picture: None });
            continue;
        }
        // Done: nothing was left to check.
        let mut recheck = None;
        if let Some(Verdict { done: true, say, seen, work, failed }) = &said {
            if done_now == 0 {
                if *failed {
                    report.end = End::Failed(say.clone());
                    return;
                }
                // T80.1: "done" counts only when the window shows it. A question needs no work, also one the model had to
                // look or scroll for (T80.13); a picture cannot be checked by words.
                let answered = !*work && !touched;
                let proven = !seen.is_empty() && seen.iter().all(|quote| listing.shows(quote));
                if answered || proven || checked {
                    report.end = End::Done(say.clone());
                    return;
                }
                if saw_picture {
                    report.end = End::Seen;
                    return;
                }
                if !seen.is_empty() {
                    recheck = Some((seen, say));
                }
                notes.push(match seen.iter().find(|quote| !listing.shows(quote)) {
                    Some(quote) => format!("Not accepted: \"{quote}\" is not in the window now."),
                    None => "Not accepted: done=true needs \"seen\", texts of the window that prove it.".into(),
                });
                notes.push("Look again: do what is missing, or set failed and say what is not done.".into());
            }
        }
        // Reading the window would end the picture, and no point of it could be pressed: the picture goes alone.
        if picture.is_some() {
            idle = 0;
            turns.push(Turn { user: true, text: notes.join("\n"), picture });
            continue;
        }
        let (window, changed) = match look_at(hands, &mut listing, &control, &mut report.timing).await {
            Ok(read) => read,
            Err(end) => {
                report.end = end;
                return;
            }
        };
        // A delayed change can supply the missing proof on the reading we already make.
        if let Some((seen, say)) = recheck {
            // T80.7: only words that the task's own change put there: not ones the window said before.
            let own = before_change.as_ref().is_some_and(|(then, program)| {
                // T80.15: the model has not read these yet, so a part of a text is not enough.
                listing.program() == program && seen.iter().all(|quote| listing.shows_whole(quote) && !holds(then, quote) && !holds(&before_task, quote))
            });
            if own && !hands.stopped() && !control.news() {
                report.end = End::Done(say.clone());
                return;
            }
        }
        idle = if changed { 0 } else { idle + 1 };
        notes.push(window);
        turns.push(Turn { user: true, text: notes.join("\n"), picture: None });
    }
    let start = Instant::now();
    report.end = tokio::select! {
        biased;
        () = stop_of(hands, &control) => End::Cancelled,
        words = summary(model, turns) => End::GaveUp(words),
    };
    report.timing.model += start.elapsed();
}

/// T80.1: what a task that reached a limit has done and what it has not, in the words of the model; empty when it gives
/// none.
async fn summary(model: Arc<dyn Model>, mut turns: Vec<Turn>) -> String {
    if let Some(last) = turns.last_mut() {
        last.text = format!("{}\n{STOP_NOW}", last.text);
    }
    let (out, mut coming) = mpsc::unbounded_channel();
    let answer = model.ask(turns, out);
    let mut plan = PlanStream::default();
    let read = async {
        while let Some(more) = coming.recv().await {
            // Steps it still gives are not done.
            let _ = plan.push(&more);
        }
    };
    let result = tokio::time::timeout(SUMMARY, async { tokio::join!(answer, read) }).await;
    result.ok().and_then(|_| plan.finish().ok()).map(|v| v.say).unwrap_or_default()
}

/// Ends when the person stops the task, also while the model is still thinking.
async fn stop_of(hands: &dyn Hands, control: &Control) {
    tokio::select! {
        () = control.cancelled() => {}
        () = async {
            while !hands.stopped() {
                tokio::time::sleep(Duration::from_millis(30)).await;
            }
        } => {}
    }
}

/// Ends when the person has said something about the task.
async fn news_of(control: &Control) {
    while !control.news() {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}
