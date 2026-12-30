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
use std::time::{Duration, Instant};

use base64::Engine as _;
use serde_json::Value;
use tokio::sync::watch;

use crate::mcp::{Hub, Own};
use crate::voice::screenagent::{AgentView, Call, Fail, Patience, Reply};
use run::{Control, End, Fut, Hands, Limits, Model, ModelError};

/// Phrases of before that go with a request.
const PHRASES: usize = 3;
/// The mouse must have rested this long after a reading: the plans are quick and frequent.
const QUIET: Duration = Duration::from_millis(300);
/// T80.2: a connection that was opened ahead is closed after this long without a task.
const CLOSE_AFTER: Duration = Duration::from_secs(300);

pub fn on() -> bool {
    std::env::var("AISANA_SMART").is_ok_and(|v| v.trim() == "1")
}

/// The wall clock `seconds` from now, as said to the person: "14:05", or with the date for another day.
fn clock_in(seconds: u64) -> String {
    let now = crate::assistant::Local::now();
    let then = crate::assistant::Local::from_minutes(now.minutes() + (seconds.min(400 * 86_400) as i64 + 59) / 60);
    let time = format!("{:02}:{:02}", then.hour, then.minute);
    if (then.month, then.day) == (now.month, now.day) {
        time
    } else {
        format!("{:02}.{:02} {time}", then.day, then.month)
    }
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

/// T80.4: a word about the task that runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Word {
    Pause,
    Resume,
    Stop,
    Change,
}

/// What a phrase says to a task that runs: "wait", "go on", "stop", or new words about it ("no, another one", "now by
/// price"). `None`: it is not about the task.
pub fn control(said: &str, paused: bool) -> Option<Word> {
    const STOP: [&str; 12] = ["стоп", "стой", "хватит", "остановись", "отмена", "отмени", "отменить", "stop", "cancel", "abort", "тоқта", "тоқтат"];
    const PAUSE: [&str; 12] = ["подожди", "подожди ка", "подожди секунду", "погоди", "постой", "минутку", "секунду", "wait", "wait a moment", "hold on", "one moment", "күте тұр"];
    const RESUME: [&str; 22] = [
        "продолжай", "продолжи", "продолжить", "дальше", "давай дальше", "давай", "поехали", "continue", "go on", "carry on", "resume", "жалғастыр", "әрі қарай",
        // The word each language of the interface is told to say.
        "weiter", "mach weiter", "continúa", "continua", "استمر", "जारी रखो", "続けて", "继续", "continuer",
    ];
    // With more words after them, these change the task.
    const BEGINS: [&str; 11] = ["нет", "не", "а теперь", "теперь", "лучше", "вместо", "no", "not", "now", "instead", "енді"];
    // These do so alone too.
    const ALONE: [&str; 5] = ["другое", "другой", "другую", "другие", "another"];
    let low = said.to_lowercase();
    let phrase = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    let begins = |word: &str| phrase.strip_prefix(word).is_some_and(|rest| rest.starts_with(' '));
    if STOP.contains(&phrase.as_str()) {
        Some(Word::Stop)
    } else if PAUSE.contains(&phrase.as_str()) {
        Some(Word::Pause)
    } else if paused && RESUME.contains(&phrase.as_str()) {
        Some(Word::Resume)
    } else if BEGINS.iter().any(|w| begins(w)) || ALONE.iter().any(|w| phrase == *w || begins(w)) {
        Some(Word::Change)
    } else {
        None
    }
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

fn said_with(key: &'static str, name: &str, value: &str, text: String) -> Said {
    Said { key, args: [(name.to_string(), value.to_string())].into(), text }
}

/// The words of the end and the state of its card. `model`: the name of the one that was asked.
fn ending(end: &End, model: &str) -> (Said, &'static str) {
    let name = if model == "Claude" { "Claude Code" } else { model };
    match end {
        End::Done(say) if say.is_empty() => (said("voice.reply.smart_done", "Done"), "done"),
        End::Done(say) => (said_with("voice.reply.smart_say", "text", say, say.clone()), "done"),
        End::Failed(say) | End::GaveUp(say) if !say.is_empty() => (said_with("voice.reply.smart_partial", "text", say, format!("Not finished. {say}")), "error"),
        End::Failed(_) | End::GaveUp(_) => (said("voice.reply.smart_gave_up", "I could not finish it. I stopped."), "error"),
        End::Cancelled => (said("voice.reply.cancelled", "Cancelled"), "cancelled"),
        End::Blocked("paused") => (said("voice.reply.smart_paused", "I waited too long, so I stopped."), "cancelled"),
        End::Blocked("denied") => (said("voice.reply.cancelled", "Cancelled"), "cancelled"),
        End::Blocked(_) => (said("voice.reply.smart_blocked", "I cannot go on here without you."), "error"),
        End::Model(ModelError::Offline) => (said("voice.reply.smart_offline", "No internet: the smart mode cannot answer."), "error"),
        End::Model(ModelError::Limit(None)) => (said("voice.reply.smart_limit", "The limit of your plan is used up."), "error"),
        End::Model(ModelError::Limit(Some(time))) => (said_with("voice.reply.smart_limit_until", "time", time, format!("The limit of your plan is used up until {time}.")), "error"),
        End::Model(ModelError::SignIn) => (said_with("voice.reply.smart_sign_again", "name", name, format!("Sign in to {name} again.")), "error"),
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

/// What a log may hold of a server's words: nothing that could be a key or a token.
fn redact(words: &str) -> String {
    let part = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
    let mut out = String::new();
    let mut run = String::new();
    for c in words.chars().chain([' ']) {
        if part(c) {
            run.push(c);
            continue;
        }
        // Names of errors have no digits; keys and tokens do.
        if run.len() >= 24 && run.chars().any(|c| c.is_ascii_digit()) {
            out.push('…');
        } else {
            out.push_str(&run);
        }
        run.clear();
        out.push(c);
    }
    out.pop();
    out
}

/// The task that runs, as the voice reaches it.
#[derive(Default)]
pub struct Running {
    control: Arc<Control>,
    stop: AtomicBool,
}

/// Frees the place of the running task when it is over, however it ends.
pub struct Ticket {
    smart: Arc<Smart>,
    running: Arc<Running>,
}

impl Drop for Ticket {
    fn drop(&mut self) {
        let mut now = self.smart.running.lock().unwrap();
        if now.as_ref().is_some_and(|r| Arc::ptr_eq(r, &self.running)) {
            *now = None;
        }
    }
}

pub struct Smart {
    chatgpt: Arc<chatgpt::ChatGpt>,
    claude: Option<PathBuf>,
    /// ChatGPT refused this account: the second way is taken until a restart.
    refused: AtomicBool,
    memory: Mutex<Memory>,
    log: PathBuf,
    running: Mutex<Option<Arc<Running>>>,
    /// A Claude Code started ahead, and when it was last wanted.
    spare: Mutex<Option<(Arc<claude::ClaudeCode>, Instant)>>,
}

impl Smart {
    /// `None` unless the sample is switched on.
    pub fn from_env(config_dir: &Path) -> Option<Arc<Smart>> {
        on().then(|| Smart::with(claude::find(), config_dir))
    }

    fn with(claude: Option<PathBuf>, config_dir: &Path) -> Arc<Smart> {
        Arc::new(Smart {
            chatgpt: chatgpt::ChatGpt::new(),
            claude,
            refused: AtomicBool::new(false),
            memory: Default::default(),
            log: config_dir.join("logs").join("smart.log"),
            running: Default::default(),
            spare: Default::default(),
        })
    }

    fn use_chatgpt(&self) -> bool {
        !self.refused.load(Ordering::SeqCst) && chatgpt::stored().is_some()
    }

    /// There is a model to ask.
    pub fn ready(&self) -> bool {
        self.use_chatgpt() || self.claude.is_some()
    }

    /// The place of a task; `None` while one runs.
    pub fn begin(self: &Arc<Self>) -> Option<Ticket> {
        let mut now = self.running.lock().unwrap();
        if now.is_some() {
            return None;
        }
        let running = Arc::new(Running::default());
        *now = Some(running.clone());
        Some(Ticket { smart: self.clone(), running })
    }

    /// Whether a task runs, and if so whether it is on pause.
    pub fn running(&self) -> Option<bool> {
        self.running.lock().unwrap().as_ref().map(|r| r.control.paused())
    }

    /// T80.4: a word about the task that runs.
    pub fn steer(&self, word: Word, said: &str) {
        let Some(running) = self.running.lock().unwrap().clone() else { return };
        match word {
            Word::Pause => running.control.pause(),
            Word::Resume => running.control.resume(),
            Word::Stop => running.stop.store(true, Ordering::SeqCst),
            Word::Change => running.control.change(said),
        }
    }

    /// T80.2: the name was heard or a conversation is open: the connection is made before the request is known.
    pub fn warm_ahead(self: &Arc<Self>, handle: &tokio::runtime::Handle) {
        if self.use_chatgpt() {
            let model = self.chatgpt.clone();
            handle.spawn(async move { model.warm().await });
            return;
        }
        let Some(exe) = self.claude.clone() else { return };
        let mut spare = self.spare.lock().unwrap();
        if let Some(kept) = spare.as_mut() {
            kept.1 = Instant::now();
            return;
        }
        let model = claude::ClaudeCode::new(exe);
        *spare = Some((model.clone(), Instant::now()));
        drop(spare);
        handle.spawn(async move { model.warm().await });
        let me = Arc::downgrade(self);
        handle.spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(10)).await;
                let Some(smart) = me.upgrade() else { return };
                let mut spare = smart.spare.lock().unwrap();
                match spare.as_ref() {
                    // Dropping it ends its process.
                    Some((_, wanted)) if wanted.elapsed() >= CLOSE_AFTER => *spare = None,
                    Some(_) => continue,
                    None => {}
                }
                return;
            }
        });
    }

    /// The model of one task, its connection or process already on the way.
    fn model(&self) -> Option<Arc<dyn Model>> {
        if self.use_chatgpt() {
            let model = self.chatgpt.clone();
            let warm = model.clone();
            tokio::spawn(async move { warm.warm().await });
            return Some(model);
        }
        let kept = self.spare.lock().unwrap().take();
        let model = match kept {
            Some((model, _)) => model,
            None => claude::ClaudeCode::new(self.claude.clone()?),
        };
        let warm = model.clone();
        tokio::spawn(async move { warm.warm().await });
        Some(model)
    }

    fn note(&self, line: &str) {
        use std::io::Write;
        let line = redact(line);
        tracing::info!("smart: {line}");
        let _ = std::fs::create_dir_all(self.log.parent().unwrap_or(Path::new(".")));
        if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(&self.log) {
            let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            let _ = writeln!(file, "{secs} {line}");
        }
    }

    /// One request from its first reading to its end. `front`: the window that was in front when the phrase began.
    /// `tell`: words for the island while the task goes on.
    pub async fn task(&self, ticket: Ticket, request: &str, hub: Arc<Hub>, front: Option<u64>, tell: Box<dyn Fn(Said) + Send + Sync>) -> Said {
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
        let mut screen = Screen { hub: hub.clone(), own, view: AgentView::default(), picture: None, running: ticket.running.clone(), tell };
        let report = loop {
            let report = run::run(model.clone(), &mut screen, ticket.running.control.clone(), request, &before, Limits::default()).await;
            let first = report.first_action.map_or_else(|| "-".to_string(), |d| format!("{}", d.as_millis()));
            self.note(&format!("{}: {} steps, {} plans, first action {first} ms, end {}", model.name(), report.steps, report.plans, match &report.end {
                End::Done(_) => "done",
                End::Failed(_) => "cannot",
                End::GaveUp(_) => "gave up",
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
                End::Model(why) => {
                    self.note(&format!("{} failed: {why:?}", model.name()));
                    break report;
                }
                _ => break report,
            }
        };
        let (words, state) = ending(&report.end, model.name());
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
    running: Arc<Running>,
    tell: Box<dyn Fn(Said) + Send + Sync>,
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
        *self.own.over.borrow() || self.own.desk.screen.stop_said() || self.running.stop.load(Ordering::SeqCst)
    }

    fn picture(&mut self) -> Option<Arc<str>> {
        self.picture.take()
    }

    fn waits_for_the_mouse(&mut self) {
        (self.tell)(said("voice.reply.smart_mouse", "You took the mouse, I am waiting. Say “continue”."));
    }
}

#[cfg(test)]
mod bench;
#[cfg(test)]
mod tests;
