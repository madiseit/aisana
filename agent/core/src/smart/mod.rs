//! T80.0 (D-67), a working sample: a big model from the user's own plan writes a plan of steps and Aisana does them with
//! its own tools and gates. Only with `AISANA_SMART=1`. What the model cannot do: run anything, read a file, press
//! without the gates. What leaves the PC: the request, the elements of the active window, and its picture when the model asks for one (no password values, nothing of a
//! protected program), the last phrases and how the task before ended. None of it is written to a log.

pub mod chatgpt;
pub mod claude;
pub mod plan;
pub mod run;
mod vault;

use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine as _;
use serde_json::Value;
use tokio::sync::watch;

use crate::mcp::{Hub, Own};
use crate::voice::screenagent::{AgentView, Call, Fail, Patience, Reply};
use run::{End, Fut, Hands, Limits, Model, ModelError};

/// Phrases of before that go with a request.
const PHRASES: usize = 3;
/// The mouse must have rested this long after a reading: the plans are quick and frequent.
const QUIET: Duration = Duration::from_millis(300);

pub fn on() -> bool {
    std::env::var("AISANA_SMART").is_ok_and(|v| v.trim() == "1")
}

/// A phrase a simple rule takes that is in truth a task on the screen: "write bread into the field and press Add"
/// would else be typed word for word, "add bread to this list" would make a list called "this".
pub fn screen_task(heard: &str) -> bool {
    const SIGNS: [&str; 16] = [
        " и нажми", " и кликни", " и щёлкни", " и щелкни", " в поле ", " в открытом окне", " в этом окне", " в этот список",
        " в этом списке", " and click ", " and press ", " into the field", " into the box", " in this window", " to this list", " in this list",
    ];
    let said = format!(" {} ", heard.to_lowercase());
    SIGNS.iter().any(|sign| said.contains(sign))
}

/// How a task ended, for the island: a key of `voice.reply.*`, its arguments and the English words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    pub key: &'static str,
    pub args: BTreeMap<String, String>,
    pub text: String,
}

fn said(key: &'static str, text: &str) -> Said {
    Said { key, args: BTreeMap::new(), text: text.to_string() }
}

/// The words of the end and the state of its card.
fn ending(end: &End) -> (Said, &'static str) {
    match end {
        End::Done(say) if say.is_empty() => (said("voice.reply.smart_done", "Done"), "done"),
        End::Done(say) => (Said { key: "voice.reply.smart_say", args: [("text".to_string(), say.clone())].into(), text: say.clone() }, "done"),
        End::GaveUp => (said("voice.reply.smart_gave_up", "I could not finish it. I stopped."), "error"),
        End::Cancelled => (said("voice.reply.cancelled", "Cancelled"), "cancelled"),
        End::Blocked("paused") => (said("voice.reply.smart_paused", "You took the mouse, so I stopped."), "cancelled"),
        End::Blocked("denied") => (said("voice.reply.cancelled", "Cancelled"), "cancelled"),
        End::Blocked(_) => (said("voice.reply.smart_blocked", "I cannot go on here without you."), "error"),
        End::Model(_) => (said("voice.reply.smart_failed", "The smart mode did not answer."), "error"),
    }
}

#[derive(Default)]
struct Memory {
    phrases: VecDeque<String>,
    last: Option<String>,
}

impl Memory {
    fn before(&self) -> String {
        let mut out = Vec::new();
        if !self.phrases.is_empty() {
            out.push(format!("Said before: {}", self.phrases.iter().map(|p| format!("\"{p}\"")).collect::<Vec<_>>().join("; ")));
        }
        if let Some(last) = &self.last {
            out.push(format!("The task before ended: {last}"));
        }
        out.join("\n")
    }

    fn add(&mut self, phrase: &str, end: &str) {
        self.phrases.push_back(phrase.chars().take(200).collect());
        while self.phrases.len() > PHRASES {
            self.phrases.pop_front();
        }
        self.last = Some(end.chars().take(200).collect());
    }
}

pub struct Smart {
    chatgpt: Arc<chatgpt::ChatGpt>,
    claude: Option<PathBuf>,
    /// ChatGPT refused this account: the second way is taken until a restart.
    refused: AtomicBool,
    memory: Mutex<Memory>,
    log: PathBuf,
}

impl Smart {
    /// `None` unless the sample is switched on.
    pub fn from_env(config_dir: &Path) -> Option<Arc<Smart>> {
        on().then(|| {
            Arc::new(Smart { chatgpt: chatgpt::ChatGpt::new(), claude: claude::find(), refused: AtomicBool::new(false), memory: Default::default(), log: config_dir.join("logs").join("smart.log") })
        })
    }

    fn use_chatgpt(&self) -> bool {
        !self.refused.load(Ordering::SeqCst) && chatgpt::stored().is_some()
    }

    /// There is a model to ask.
    pub fn ready(&self) -> bool {
        self.use_chatgpt() || self.claude.is_some()
    }

    /// The model of one task, its connection or process already on the way.
    fn model(&self) -> Option<Arc<dyn Model>> {
        if self.use_chatgpt() {
            let model = self.chatgpt.clone();
            let warm = model.clone();
            tokio::spawn(async move { warm.warm().await });
            return Some(model);
        }
        let model = claude::ClaudeCode::new(self.claude.clone()?);
        let warm = model.clone();
        tokio::spawn(async move { warm.warm().await });
        Some(model)
    }

    fn note(&self, line: &str) {
        use std::io::Write;
        tracing::info!("smart: {line}");
        let _ = std::fs::create_dir_all(self.log.parent().unwrap_or(Path::new(".")));
        if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(&self.log) {
            let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            let _ = writeln!(file, "{secs} {line}");
        }
    }

    /// One request from its first reading to its end. `front`: the window that was in front when the phrase began.
    pub async fn task(&self, request: &str, hub: Arc<Hub>, front: Option<u64>) -> Said {
        let Some(mut model) = self.model() else {
            return said("voice.reply.smart_sign_in", "Sign in to ChatGPT first.");
        };
        // The screen is held for the whole task: "stop" reaches it, and nothing else works with it meanwhile.
        let Some(desk) = hub.desk() else { return said("voice.reply.task_not_ready", "The screen help is not ready") };
        let Some(_claim) = desk.screen.claim_for_agent() else { return said("voice.reply.task_busy", "A task is already running") };
        let Some(own) = hub.own_begin(model.name()) else { return said("voice.reply.task_busy", "A task is already running") };
        if let Some(front) = front {
            desk.screen.back_to(front).await;
        }
        let before = self.memory.lock().unwrap().before();
        let mut screen = Screen { hub: hub.clone(), own, view: AgentView::default(), picture: None };
        let report = loop {
            let report = run::run(model.clone(), &mut screen, request, &before, Limits::default()).await;
            let first = report.first_action.map_or_else(|| "-".to_string(), |d| format!("{}", d.as_millis()));
            self.note(&format!("{}: {} steps, {} plans, first action {first} ms, end {}", model.name(), report.steps, report.plans, match &report.end {
                End::Done(_) => "done",
                End::GaveUp => "gave up",
                End::Cancelled => "cancelled",
                End::Blocked(word) => word,
                End::Model(_) => "model failed",
            }));
            match &report.end {
                End::Model(ModelError::Refused(words)) if model.name() == "ChatGPT" => {
                    // The exact words, for the report (D-67).
                    self.note(&format!("ChatGPT refused: {words}"));
                    self.refused.store(true, Ordering::SeqCst);
                    match self.model().filter(|_| report.steps == 0) {
                        Some(second) => model = second,
                        None => break report,
                    }
                }
                End::Model(ModelError::Refused(words) | ModelError::Failed(words)) => {
                    self.note(&format!("{} failed: {words}", model.name()));
                    break report;
                }
                _ => break report,
            }
        };
        let (words, state) = ending(&report.end);
        hub.own_end(&screen.own.card, state);
        self.memory.lock().unwrap().add(request, &words.text);
        words
    }
}

/// The screen for the loop: the tools of an agent, on a card of its own.
struct Screen {
    hub: Arc<Hub>,
    own: Own,
    view: AgentView,
    /// The picture of the last `look`, until the loop takes it.
    picture: Option<Arc<str>>,
}

async fn over(mut over: watch::Receiver<bool>) {
    // A closed channel means the consent is gone.
    let _ = over.wait_for(|o| *o).await;
}

impl Hands for Screen {
    fn act<'a>(&'a mut self, call: Call) -> Fut<'a, Result<Value, Fail>> {
        Box::pin(async move {
            let stopped = || Fail("stopped", "the user stopped it".into());
            if self.stopped() {
                return Err(stopped());
            }
            let desk = self.own.desk.clone();
            let names = match &call {
                Call::OpenApp(_) => {
                    let (names, opener) = (desk.programs)();
                    desk.screen.set_agent_opener(opener);
                    names
                }
                _ => Vec::new(),
            };
            // The readings are no news on the card.
            let shown = !matches!(call, Call::ReadWindow);
            if shown {
                self.hub.own_step(&self.own, &call);
            }
            let patience = Patience { quiet: QUIET, busy: Duration::from_secs(60) };
            let done = tokio::select! {
                biased;
                () = over(self.own.over.clone()) => Err(stopped()),
                done = desk.screen.agent_call(&call, &mut self.view, &names, self.own.person.as_ref(), patience) => done,
            };
            let done = if desk.screen.stop_said() { Err(stopped()) } else { done };
            if shown {
                desk.tasks.agent_step_done(&self.own.card, done.is_ok());
            }
            done.map(|reply| match reply {
                Reply::Data(data) => data,
                Reply::Picture { png, about } => {
                    self.picture = Some(base64::engine::general_purpose::STANDARD.encode(png).into());
                    about
                }
            })
        })
    }

    fn stopped(&self) -> bool {
        *self.own.over.borrow() || self.own.desk.screen.stop_said()
    }

    fn picture(&mut self) -> Option<Arc<str>> {
        self.picture.take()
    }
}

#[cfg(test)]
mod tests;
