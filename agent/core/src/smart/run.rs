//! T80.0: the loop of one request. The model writes a plan, its steps are done one by one as they arrive, then the window
//! is read again and only the changes are told. Every step goes through the tools of `mcp`, so the gates of the screen
//! helper hold here too.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::Value;
use tokio::sync::mpsc;

use super::plan::{Listing, PlanStream, Step};
use crate::voice::screenagent::{Call, Fail};

pub type Fut<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    pub user: bool,
    pub text: String,
    /// A picture of the window that goes with it: a PNG in base64.
    pub picture: Option<Arc<str>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelError {
    /// The server does not give this answer to this user: its exact words.
    Refused(String),
    Failed(String),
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
}

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub steps: usize,
    pub time: Duration,
    /// Plans in a row after which the window looks the same.
    pub idle: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { steps: 20, time: Duration::from_secs(180), idle: 3 }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    /// The model says it is done, or answers a question.
    Done(String),
    /// The limits of T80.1.
    GaveUp,
    Cancelled,
    /// The person said no, took the mouse, or the program is protected.
    Blocked(&'static str),
    Model(ModelError),
}

#[derive(Debug)]
pub struct Report {
    pub end: End,
    pub steps: usize,
    pub plans: usize,
    /// From the request to the first step that was done.
    pub first_action: Option<Duration>,
}

/// Most pictures of the window one task takes.
const MAX_PICTURES: usize = 3;

/// A failure the loop does not try to get around.
fn final_word(word: &str) -> bool {
    matches!(word, "stopped" | "denied" | "show_only" | "locked" | "paused")
}

/// `before`: the last phrases and the result of the task before.
pub async fn run(model: Arc<dyn Model>, hands: &mut dyn Hands, request: &str, before: &str, limits: Limits) -> Report {
    let began = Instant::now();
    let mut report = Report { end: End::GaveUp, steps: 0, plans: 0, first_action: None };
    let mut listing = Listing::default();
    let window = match hands.act(Call::ReadWindow).await {
        Ok(read) => listing.take(&read).0,
        Err(Fail(word, _)) if final_word(word) => {
            report.end = if word == "stopped" { End::Cancelled } else { End::Blocked(word) };
            return report;
        }
        Err(Fail(word, why)) => format!("The window cannot be read ({word}: {why})."),
    };
    let mut first = String::new();
    if !before.is_empty() {
        first.push_str(before);
        first.push('\n');
    }
    first.push_str(&format!("Request: {request}\n{window}"));
    let mut turns = vec![Turn { user: true, text: first, picture: None }];
    let mut idle = 0;
    // The snapshot id of the last picture: points are on it.
    let (mut shot, mut pictures) = (String::new(), 0);
    loop {
        if hands.stopped() {
            report.end = End::Cancelled;
            break;
        }
        if report.steps >= limits.steps || began.elapsed() >= limits.time || idle >= limits.idle {
            break;
        }
        report.plans += 1;
        let (out, mut coming) = mpsc::unbounded_channel();
        let answer = tokio::spawn(model.clone().ask(turns.clone(), out));
        let mut plan = PlanStream::default();
        let mut notes: Vec<String> = Vec::new();
        let mut done_now = 0;
        let mut broken = false;
        let mut picture: Option<Arc<str>> = None;
        'stream: loop {
            let more = tokio::select! {
                more = coming.recv() => more,
                () = stop_of(hands) => {
                    report.end = End::Cancelled;
                    answer.abort();
                    return report;
                }
            };
            let Some(more) = more else { break };
            let steps = match plan.push(&more) {
                Ok(steps) => steps,
                Err(why) => {
                    notes.push(format!("Your answer was not a plan: {why}"));
                    broken = true;
                    break;
                }
            };
            for step in steps {
                if report.steps >= limits.steps {
                    broken = true;
                    break 'stream;
                }
                report.steps += 1;
                let call = match step {
                    Step::Click(id) => match listing.element(id) {
                        Some(element) => Call::Click { snapshot: listing.snapshot().to_string(), id: element },
                        None => {
                            notes.push(format!("There is no element {id} now."));
                            broken = true;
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
                    Step::Point { x, y } => Call::ClickXy { snapshot: shot.clone(), x, y },
                };
                let looks = call == Call::Screenshot;
                match hands.act(call).await {
                    Ok(reply) => {
                        done_now += 1;
                        report.first_action.get_or_insert_with(|| began.elapsed());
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
                    Err(Fail(word, why)) => {
                        if final_word(word) {
                            report.end = if word == "stopped" { End::Cancelled } else { End::Blocked(word) };
                            answer.abort();
                            return report;
                        }
                        notes.push(format!("Step {} of this plan was not done ({word}: {why}); the steps after it were dropped.", done_now + 1));
                        broken = true;
                        break 'stream;
                    }
                }
            }
        }
        let said = if broken {
            answer.abort();
            None
        } else {
            match answer.await {
                Ok(Ok(())) => plan.finish().map_err(|why| notes.push(format!("Your answer was not a plan: {why}"))).ok(),
                Ok(Err(e)) => {
                    report.end = End::Model(e);
                    return report;
                }
                Err(e) => {
                    report.end = End::Model(ModelError::Failed(e.to_string()));
                    return report;
                }
            }
        };
        turns.push(Turn { user: false, text: plan.text().to_string(), picture: None });
        // Done: nothing was left to check.
        if let Some((true, say)) = &said {
            if done_now == 0 {
                report.end = End::Done(say.clone());
                break;
            }
        }
        // Reading the window would end the picture, and no point of it could be pressed: the picture goes alone.
        if picture.is_some() {
            idle = 0;
            turns.push(Turn { user: true, text: notes.join("\n"), picture });
            continue;
        }
        let (window, changed) = match hands.act(Call::ReadWindow).await {
            Ok(read) => listing.take(&read),
            Err(Fail(word, _)) if final_word(word) => {
                report.end = if word == "stopped" { End::Cancelled } else { End::Blocked(word) };
                return report;
            }
            Err(Fail(word, why)) => (format!("The window cannot be read ({word}: {why})."), false),
        };
        idle = if changed { 0 } else { idle + 1 };
        notes.push(window);
        turns.push(Turn { user: true, text: notes.join("\n"), picture: None });
    }
    report
}

/// Ends when the person stops the task, also while the model is still thinking.
async fn stop_of(hands: &dyn Hands) {
    while !hands.stopped() {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}
