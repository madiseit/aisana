//! T80 (D-67): a big model from the user's own plan writes a plan of steps and Aisana does them with its own tools and
//! gates. Only when the user switched the mode on and gave the consent (`config.assist.smart`). What the model cannot do: run anything, read a file, press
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
use serde::Serialize;
use serde_json::Value;
use tokio::sync::watch;

use crate::mcp::{Hub, Own};
use crate::voice::tasks::Step;
use crate::model::{SmartConfig, SmartEffort, SmartUse};
use crate::voice::screenagent::{AgentView, Call, Fail, Patience, Reply};
use run::{Control, End, Fut, Hands, Limits, Model, ModelError, Reset};

/// Phrases of before that go with a request.
const PHRASES: usize = 3;
/// The mouse must have rested this long after a reading: the plans are quick and frequent.
const QUIET: Duration = Duration::from_millis(300);
/// T80.2: a connection that was opened ahead is closed after this long without a task.
const CLOSE_AFTER: Duration = Duration::from_secs(300);
/// The model Claude Code is asked for when the settings name none of its own.
const CLAUDE_MODEL: &str = "sonnet";

fn unix_seconds() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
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

/// The moment `at` (seconds from 1970) a used up plan works again.
fn reset_at(at: u64) -> Reset {
    Reset { said: clock_in(at.saturating_sub(unix_seconds())), at: Some(at) }
}

/// The model of the settings when it is one of this provider, else the provider's own.
fn model_of(provider: SmartUse, config: &SmartConfig) -> String {
    let claude = |m: &str| m.starts_with("claude") || ["sonnet", "opus", "haiku", "fable"].contains(&m);
    let own = config.model.as_deref().filter(|m| claude(m) == (provider == SmartUse::Claude));
    own.map_or_else(|| if provider == SmartUse::Claude { CLAUDE_MODEL } else { chatgpt::DEFAULT_MODEL }.into(), str::to_string)
}

/// A name of a model: it goes to a request and to the arguments of a program.
pub fn model_name_ok(name: &str) -> bool {
    !name.is_empty() && name.len() <= 64 && !name.starts_with('-') && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

/// `smart_get` and the event `aisana://smart` (PROTOCOL.md 11): no token, name or address of the account.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SmartMode {
    #[serde(rename = "use")]
    pub provider: SmartUse,
    pub consent: bool,
    /// `signed_out`, `signing_in`, `ready`, `sign_again` or `refused`.
    pub chatgpt: &'static str,
    /// `missing`, `sign_in` or `ready`.
    pub claude: &'static str,
    /// Milliseconds from 1970, while the plan is used up and the server told until when.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit_until: Option<u64>,
    pub model: String,
    pub effort: SmartEffort,
}

/// What the last answers and checks said about the providers.
#[derive(Debug, Default)]
struct Health {
    refused: bool,
    sign_again: bool,
    /// What `claude auth status` said last; `None`: not asked yet.
    claude_signed: Option<bool>,
    limit_until: Option<u64>,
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

/// T80.9: how one task ended: the words that are said, the state of the card, and what the line of the island shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ended {
    pub said: Said,
    pub state: &'static str,
    /// The card: a short reason when it did not finish, else the words that are said.
    pub line: Said,
    /// What was done before it stopped.
    pub done: Option<String>,
    /// Asking again is safe and may help.
    pub retry: bool,
}

impl Ended {
    /// A task that never began.
    fn not_begun(said: Said) -> Ended {
        Ended { line: said.clone(), said, state: "failed", done: None, retry: false }
    }
}

/// `marked`: the task may have sent, deleted, made or written something, so a repeat would do it twice.
fn ended(end: &End, model: &str, marked: bool) -> Ended {
    let (words, state) = ending(end, model);
    let state = if state == "error" { "failed" } else { state };
    let (line, done) = match end {
        End::Failed(say) | End::GaveUp(say) => (said("voice.reply.smart_short_failed", "It did not work"), (!say.is_empty()).then(|| say.clone())),
        End::Model(ModelError::Offline) => (said("voice.reply.smart_short_offline", "No internet"), None),
        End::Model(ModelError::SignIn) => (said("voice.reply.smart_short_sign_in", "Sign in again"), None),
        End::Model(ModelError::Limit(_)) => (words.clone(), None),
        End::Model(_) => (said("voice.reply.smart_short_model", "The model did not answer"), None),
        End::Blocked(_) if state == "failed" => (said("voice.reply.smart_short_blocked", "I need your help"), None),
        _ => (words.clone(), None),
    };
    // Neither a used up plan nor a sign-in that is over changes by asking again.
    let retry = state == "failed" && !marked && !matches!(end, End::Model(ModelError::Limit(_) | ModelError::SignIn));
    Ended { said: words, state, line, done, retry }
}

/// Whether this step may have sent, deleted, made or written something. `role`: of the element that was pressed.
fn leaves_mark(call: &Call, role: &str) -> bool {
    match call {
        Call::TypeText(_) | Call::ClickXy { .. } | Call::Select { .. } => true,
        Call::PressKey(key) => matches!(*key, "Enter" | "Delete" | "Backspace" | "Ctrl+Z"),
        // Going to another page, tab or item changes nothing.
        Call::Click { .. } => !matches!(role, "link" | "tab" | "listitem" | "treeitem" | "combobox" | "edit" | "document"),
        _ => false,
    }
}

/// The name of an element as the line of the island says it: whole and on one line. The view cuts what does not fit
/// (T80.15); the bound only keeps a whole paragraph of a page out of the card.
fn short_name(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    words.join(" ").chars().take(120).collect()
}

/// A step of the card: what is done and to what.
fn step_line(call: &Call, name: &str) -> Step {
    let target = short_name(name);
    let (key, arg, label): (_, Option<(&str, String)>, String) = match call {
        Call::Click { .. } | Call::ClickXy { .. } if target.is_empty() => ("voice.step.smart_press", None, "Pressing".into()),
        Call::Click { .. } | Call::ClickXy { .. } => ("voice.step.smart_click", Some(("target", target.clone())), format!("Pressing {target}")),
        Call::TypeText(_) => ("voice.step.smart_type", None, "Typing".into()),
        Call::Select { option, .. } => ("voice.step.smart_select", Some(("option", short_name(option))), format!("Choosing {}", short_name(option))),
        Call::PressKey(key) => ("voice.step.smart_key", Some(("key", key.to_string())), format!("Pressing {key}")),
        Call::Scroll { .. } => ("voice.step.smart_scroll", None, "Scrolling".into()),
        Call::OpenApp(app) => ("voice.step.smart_open", Some(("name", short_name(app))), format!("Opening {}", short_name(app))),
        Call::Wait(_) => ("voice.step.smart_wait", None, "Waiting".into()),
        Call::AskUser(_) => ("voice.step.smart_ask", None, "Asking you".into()),
        Call::ReadWindow | Call::Screenshot => ("voice.step.smart_look", None, "Looking".into()),
    };
    Step { label: Some(label), key: Some(key), args: arg.map(|(k, v)| (k.to_string(), v)).into_iter().collect(), state: "running" }
}

/// The words of the end and the state of its card. `model`: the name of the one that was asked.
fn ending(end: &End, model: &str) -> (Said, &'static str) {
    let name = if model == "Claude" { "Claude Code" } else { model };
    match end {
        End::Done(say) if say.is_empty() => (said("voice.reply.smart_done", "Done"), "done"),
        End::Done(say) => (said_with("voice.reply.smart_say", "text", say, say.clone()), "done"),
        End::Seen => (said("voice.reply.smart_check", "Done, but the result could not be read."), "done"),
        End::Failed(say) | End::GaveUp(say) if !say.is_empty() => (said_with("voice.reply.smart_partial", "text", say, format!("Not finished. {say}")), "error"),
        End::Failed(_) | End::GaveUp(_) => (said("voice.reply.smart_gave_up", "I could not finish it. I stopped."), "error"),
        End::Cancelled => (said("voice.reply.cancelled", "Cancelled"), "cancelled"),
        End::Blocked("paused") => (said("voice.reply.smart_paused", "I waited too long, so I stopped."), "cancelled"),
        End::Blocked("denied") => (said("voice.reply.cancelled", "Cancelled"), "cancelled"),
        End::Blocked(_) => (said("voice.reply.smart_blocked", "I cannot go on here without you."), "error"),
        End::Model(ModelError::Offline) => (said("voice.reply.smart_offline", "No internet: the smart mode cannot answer."), "error"),
        End::Model(ModelError::Limit(None)) => (said("voice.reply.smart_limit", "The limit of your plan is used up."), "error"),
        End::Model(ModelError::Limit(Some(Reset { said: time, .. }))) => (said_with("voice.reply.smart_limit_until", "time", time, format!("The limit of your plan is used up until {time}.")), "error"),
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

/// Codes of errors of the providers that may be written down.
const CODES: &[&str] = &[
    "subscription_sharing_user_not_eligible", "unsupported_country_region_territory", "invalid_grant", "invalid_api_key", "access_denied",
    "insufficient_quota", "usage_limit_reached", "rate_limit_error", "authentication_error", "permission_error", "not_found_error",
    "model_not_found", "context_length_exceeded", "invalid_request_error", "overloaded_error", "server_error", "api_error",
];

/// T80.7 p.7: what the log says of a server's words: the status and a code from the list, never the words themselves.
fn code_of(words: &str) -> String {
    let head = words.trim_start_matches("Refused(\"").trim_start_matches("Failed(\"");
    let status = head.split(|c: char| !c.is_ascii_digit()).next().filter(|s| s.len() == 3);
    let code = CODES.iter().find(|code| words.contains(*code)).copied();
    let said: Vec<&str> = [status, code].into_iter().flatten().collect();
    if said.is_empty() {
        "no code".into()
    } else {
        said.join(" ")
    }
}

/// A failure of the provider as the log names it.
fn failure_code(why: &ModelError) -> String {
    match why {
        ModelError::Refused(words) => format!("refused, {}", code_of(words)),
        ModelError::Failed(words) => format!("failed, {}", code_of(words)),
        ModelError::Offline => "offline".into(),
        ModelError::Limit(_) => "limit".into(),
        ModelError::SignIn => "sign-in".into(),
    }
}

/// The task that runs, as the voice reaches it.
#[derive(Default)]
pub struct Running {
    control: Arc<Control>,
    /// The card of the task, once it has one.
    card: Mutex<String>,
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

/// Reads `config.assist.smart` as it is now.
pub type Settings = Box<dyn Fn() -> SmartConfig + Send + Sync>;
type Notify = Arc<dyn Fn(SmartMode) + Send + Sync>;

/// A grant belongs to one generation. Re-enabling the mode cannot revive old work.
#[derive(Clone)]
struct Permission {
    settings: Arc<Settings>,
    provider: SmartUse,
    changed: watch::Receiver<()>,
}

impl Permission {
    fn check(&self) -> Result<(), ModelError> {
        if matches!(self.changed.has_changed(), Ok(false)) && self.provider != SmartUse::Off && (self.settings)().active() == self.provider {
            Ok(())
        } else {
            Err(ModelError::SignIn)
        }
    }

    async fn until_revoked<T>(&self, request: impl std::future::Future<Output = T>) -> Option<T> {
        self.check().ok()?;
        let mut changed = self.changed.clone();
        tokio::select! {
            biased;
            _ = changed.changed() => None,
            value = request => self.check().ok().map(|_| value),
        }
    }
}

enum Provider {
    Chatgpt(Arc<chatgpt::ChatGpt>),
    Claude(Arc<claude::ClaudeCode>),
}

struct Session {
    permission: Permission,
    provider: Provider,
}

impl Model for Session {
    fn name(&self) -> &'static str {
        match &self.provider {
            Provider::Chatgpt(model) => model.name(),
            Provider::Claude(model) => model.name(),
        }
    }

    fn ask(self: Arc<Self>, turns: Vec<run::Turn>, out: tokio::sync::mpsc::UnboundedSender<String>) -> Fut<'static, Result<(), ModelError>> {
        Box::pin(async move {
            self.permission.until_revoked(async {
                match &self.provider {
                    Provider::Chatgpt(model) => model.stream(turns, None, out, Some(&self.permission)).await,
                    Provider::Claude(model) => model.clone().ask(turns, out).await,
                }
            }).await.ok_or(ModelError::SignIn)?
        })
    }
}

pub struct Smart {
    settings: Arc<Settings>,
    generation: watch::Sender<()>,
    /// The record of the Credential Manager with the sign-in of ChatGPT.
    record: String,
    chatgpt: Arc<chatgpt::ChatGpt>,
    claude: Option<PathBuf>,
    health: Mutex<Health>,
    /// The sign-in that waits for the browser.
    signing: Mutex<Option<tokio::task::JoinHandle<()>>>,
    notify: Mutex<Option<Notify>>,
    memory: Mutex<Memory>,
    log: PathBuf,
    /// The offer to switch the mode on was said once; the mark is a file of its own.
    offered: AtomicBool,
    offer_mark: PathBuf,
    running: Mutex<Option<Arc<Running>>>,
    /// A Claude Code started ahead, and when it was last wanted.
    spare: Mutex<Option<(Arc<claude::ClaudeCode>, Instant)>>,
}

impl Smart {
    pub fn new(config_dir: &Path, settings: Settings) -> Arc<Smart> {
        Smart::with(claude::find(), config_dir, chatgpt::RECORD, settings)
    }

    fn with(claude: Option<PathBuf>, config_dir: &Path, record: &str, settings: Settings) -> Arc<Smart> {
        Arc::new(Smart {
            settings: Arc::new(settings),
            generation: watch::channel(()).0,
            record: record.into(),
            chatgpt: chatgpt::ChatGpt::new(record),
            claude,
            health: Default::default(),
            signing: Default::default(),
            notify: Default::default(),
            memory: Default::default(),
            log: config_dir.join("logs").join("smart.log"),
            offered: AtomicBool::new(config_dir.join("smart-offered").is_file()),
            offer_mark: config_dir.join("smart-offered"),
            running: Default::default(),
            spare: Default::default(),
        })
    }

    /// The event `aisana://smart`.
    pub fn on_change(&self, notify: Arc<dyn Fn(SmartMode) + Send + Sync>) {
        *self.notify.lock().unwrap() = Some(notify);
    }

    pub fn changed(&self) {
        let notify = self.notify.lock().unwrap().clone();
        if let Some(notify) = notify {
            notify(self.mode());
        }
    }

    /// Switched on with the consent: a task on the screen goes to the big model.
    pub fn on(&self) -> bool {
        (self.settings)().active() != SmartUse::Off
    }

    fn chatgpt_state(&self) -> &'static str {
        let health = self.health.lock().unwrap();
        if self.signing.lock().unwrap().is_some() {
            "signing_in"
        } else if chatgpt::stored(&self.record).is_none() {
            "signed_out"
        } else if health.refused {
            "refused"
        } else if health.sign_again {
            "sign_again"
        } else {
            "ready"
        }
    }

    fn claude_state(&self) -> &'static str {
        match (&self.claude, self.health.lock().unwrap().claude_signed) {
            (None, _) => "missing",
            (Some(_), Some(false)) => "sign_in",
            _ => "ready",
        }
    }

    /// Whether this provider can be chosen now.
    pub fn provider_ready(&self, provider: SmartUse) -> bool {
        match provider {
            SmartUse::Off => true,
            SmartUse::Chatgpt => self.chatgpt_state() == "ready",
            SmartUse::Claude => self.claude_state() == "ready",
        }
    }

    pub fn mode(&self) -> SmartMode {
        let config = (self.settings)();
        let now = unix_seconds() * 1000;
        SmartMode {
            provider: config.active(),
            consent: config.consented(),
            chatgpt: self.chatgpt_state(),
            claude: self.claude_state(),
            limit_until: self.health.lock().unwrap().limit_until.filter(|until| *until > now),
            model: model_of(config.provider, &config),
            effort: config.effort.unwrap_or(SmartEffort::Medium),
        }
    }

    /// Asks Claude Code whether the user is signed in to it. No request of the plan is made.
    pub async fn check_claude(&self) {
        let Some(exe) = self.claude.clone() else { return };
        if let Some(signed) = claude::signed_in(&exe).await {
            self.health.lock().unwrap().claude_signed = Some(signed);
        }
    }

    /// Opens the browser for "Sign in with ChatGPT"; one at a time, it gives up after ten minutes.
    pub fn sign_in(self: &Arc<Self>, handle: &tokio::runtime::Handle, open: Box<dyn Fn(&str) -> Result<(), String> + Send + Sync>) {
        {
            let mut signing = self.signing.lock().unwrap();
            if signing.is_some() {
                return;
            }
            let me = self.clone();
            let task = handle.spawn(async move {
                match chatgpt::sign_in(&me.record, open).await {
                    Ok(()) => {
                        me.chatgpt.forget().await;
                        let mut health = me.health.lock().unwrap();
                        (health.refused, health.sign_again, health.limit_until) = (false, false, None);
                    }
                    Err(why) => me.note(&format!("ChatGPT sign-in did not work: {}", code_of(&why))),
                }
                *me.signing.lock().unwrap() = None;
                me.changed();
            });
            *signing = Some(task);
        }
        self.changed();
    }

    pub fn sign_in_cancel(&self) {
        if let Some(task) = self.signing.lock().unwrap().take() {
            task.abort();
        }
        self.changed();
    }

    /// Deletes the sign-in of ChatGPT on this PC.
    pub async fn sign_out(&self) {
        self.revoke();
        let signing = self.signing.lock().unwrap().take();
        if let Some(task) = signing {
            task.abort();
            let _ = task.await;
        }
        self.chatgpt.sign_out().await;
        let mut health = self.health.lock().unwrap();
        (health.refused, health.sign_again, health.limit_until) = (false, false, None);
    }

    fn revoke(&self) {
        // The task is stopped first: a request that ends by the revocation is then a stop, not a lost sign-in.
        self.steer(Word::Stop, "");
        self.generation.send_replace(());
        *self.spare.lock().unwrap() = None;
    }

    fn permission(&self, provider: SmartUse) -> Permission {
        Permission { settings: self.settings.clone(), provider, changed: self.generation.subscribe() }
    }

    /// The settings changed: a process started for the old ones is ended.
    pub fn settings_changed(&self) {
        self.revoke();
        self.changed();
    }

    /// T80.3: the offer was never said, and the mode was never switched on.
    pub fn offer_due(&self) -> bool {
        !self.offered.load(Ordering::SeqCst) && !(self.settings)().consented()
    }

    pub fn offered(&self) {
        self.offered.store(true, Ordering::SeqCst);
        if let Err(e) = std::fs::write(&self.offer_mark, []) {
            tracing::warn!("smart: the offer cannot be marked as said: {e}");
        }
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
            Word::Stop => running.control.stop(),
            Word::Change => running.control.change(said),
        }
    }

    /// `task_refine`: the words of the field on the card, taken like words said about the task.
    pub fn refine(&self, card: &str, text: &str, word: impl FnOnce(bool) -> Word) -> Result<(), String> {
        let running = self.running.lock().unwrap().clone().filter(|r| *r.card.lock().unwrap() == card).ok_or("not_running")?;
        let word = word(running.control.paused());
        self.steer(word, text);
        Ok(())
    }

    /// T80.2: the name was heard or a conversation is open: the connection is made before the request is known.
    pub fn warm_ahead(self: &Arc<Self>, handle: &tokio::runtime::Handle) {
        let config = (self.settings)();
        let permission = self.permission(config.active());
        match config.active() {
            SmartUse::Off => return,
            SmartUse::Chatgpt => {
                let model = self.chatgpt_for(&config);
                handle.spawn(async move { permission.until_revoked(model.warm(Some(&permission))).await });
                return;
            }
            SmartUse::Claude => {}
        }
        let Some(model) = self.claude_for(&config) else { return };
        let mut spare = self.spare.lock().unwrap();
        if let Some(kept) = spare.as_mut() {
            kept.1 = Instant::now();
            return;
        }
        *spare = Some((model.clone(), Instant::now()));
        drop(spare);
        handle.spawn(async move { permission.until_revoked(model.warm()).await });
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

    fn chatgpt_for(&self, config: &SmartConfig) -> Arc<chatgpt::ChatGpt> {
        self.chatgpt.choose(&model_of(SmartUse::Chatgpt, config), config.effort.unwrap_or(SmartEffort::Medium));
        self.chatgpt.clone()
    }

    fn claude_for(&self, config: &SmartConfig) -> Option<Arc<claude::ClaudeCode>> {
        let effort = config.effort.unwrap_or(SmartEffort::Medium).word();
        Some(claude::ClaudeCode::new(self.claude.clone()?, model_of(SmartUse::Claude, config), effort))
    }

    /// One question with instructions of its own to the chosen provider, for the "Text" window; the words of a failure
    /// are a key of `voice.reply.*`.
    pub async fn answer(&self, system: &str, text: &str) -> Result<String, &'static str> {
        let config = (self.settings)();
        let provider = config.active();
        if provider == SmartUse::Claude && self.claude.is_none() {
            return Err("voice.reply.smart_no_claude");
        }
        let permission = self.permission(provider);
        let (out, mut coming) = tokio::sync::mpsc::unbounded_channel();
        let turns = vec![run::Turn { user: true, text: text.into(), picture: None }];
        let asked = async {
            match provider {
                SmartUse::Off => Err(ModelError::SignIn),
                SmartUse::Chatgpt => self.chatgpt_for(&config).stream(turns, Some(system), out, Some(&permission)).await,
                SmartUse::Claude => {
                    let effort = config.effort.unwrap_or(SmartEffort::Medium).word();
                    let exe = self.claude.clone().ok_or(ModelError::SignIn)?;
                    claude::ClaudeCode::with_system(exe, model_of(provider, &config), effort, system).ask(turns, out).await
                }
            }
        };
        let gathered = async {
            let mut all = String::new();
            while let Some(piece) = coming.recv().await {
                all.push_str(&piece);
            }
            all
        };
        let both = async { tokio::join!(asked, gathered) };
        let (done, all) = permission.until_revoked(tokio::time::timeout(Duration::from_secs(90), both)).await
            .ok_or("voice.reply.cancelled")?.map_err(|_| "voice.reply.smart_failed")?;
        let end = match done {
            Ok(()) => End::Done(String::new()),
            Err(why) => End::Model(why),
        };
        self.learn(provider, &end);
        match &end {
            End::Model(why) => {
                self.note(&format!("{} text: {}", if provider == SmartUse::Claude { "Claude" } else { "ChatGPT" }, failure_code(why)));
                // The window has a key and no arguments to it.
                Err(match ending(&end, "").0.key {
                    "voice.reply.smart_limit_until" => "voice.reply.smart_limit",
                    "voice.reply.smart_sign_again" if provider == SmartUse::Chatgpt => "voice.reply.smart_sign_in",
                    "voice.reply.smart_sign_again" => "voice.reply.smart_failed",
                    key => key,
                })
            }
            _ => Ok(all),
        }
    }

    /// The model of one task, its connection or process already on the way. Only the chosen provider: another one is
    /// never taken instead of it.
    fn model(&self, config: &SmartConfig) -> Option<Arc<dyn Model>> {
        let permission = self.permission(config.active());
        let provider = match config.active() {
            SmartUse::Off => return None,
            SmartUse::Chatgpt => {
                let model = self.chatgpt_for(config);
                let warm = model.clone();
                let grant = permission.clone();
                tokio::spawn(async move { grant.until_revoked(warm.warm(Some(&grant))).await });
                Provider::Chatgpt(model)
            }
            SmartUse::Claude => {
                let kept = self.spare.lock().unwrap().take();
                let model = match kept {
                    Some((model, _)) => model,
                    None => self.claude_for(config)?,
                };
                let warm = model.clone();
                let grant = permission.clone();
                tokio::spawn(async move { grant.until_revoked(warm.warm()).await });
                Provider::Claude(model)
            }
        };
        Some(Arc::new(Session { permission, provider }))
    }

    fn note(&self, line: &str) {
        use std::io::Write;
        let line = redact(line);
        tracing::info!("smart: {line}");
        let _ = std::fs::create_dir_all(self.log.parent().unwrap_or(Path::new(".")));
        if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(&self.log) {
            let _ = writeln!(file, "{} {line}", unix_seconds());
        }
    }

    /// What an answer of the provider says about it from now on.
    fn learn(&self, provider: SmartUse, end: &End) {
        {
            let mut health = self.health.lock().unwrap();
            match end {
                End::Model(ModelError::SignIn) if provider == SmartUse::Chatgpt => health.sign_again = true,
                End::Model(ModelError::SignIn) => health.claude_signed = Some(false),
                End::Model(ModelError::Refused(_)) if provider == SmartUse::Chatgpt => health.refused = true,
                End::Model(ModelError::Limit(reset)) => health.limit_until = reset.as_ref().and_then(|r| r.at).map(|at| at * 1000),
                End::Model(_) => {}
                // An answer came: whatever stood in the way is gone.
                _ => (health.sign_again, health.refused, health.limit_until) = (false, false, None),
            }
        }
        self.changed();
    }

    /// One request from its first reading to its end, on the card `card`: its words and its state (`done`, `failed` or
    /// `cancelled`). `front`: the window that was in front when the phrase began. `tell`: words for the island while the
    /// task goes on.
    pub async fn task(&self, ticket: Ticket, card: &str, request: &str, hub: Arc<Hub>, front: Option<u64>, tell: Box<dyn Fn(Said) + Send + Sync>) -> Ended {
        let config = (self.settings)();
        let provider = config.active();
        if ticket.running.control.stopped() {
            return ended(&End::Cancelled, "", false);
        }
        let Some(model) = self.model(&config) else {
            let words = if provider == SmartUse::Claude {
                // The program itself is not on this PC: signing in would not help.
                said("voice.reply.smart_no_claude", "Claude Code was not found.")
            } else {
                said("voice.reply.smart_sign_in", "Sign in to ChatGPT first.")
            };
            return Ended::not_begun(words);
        };
        // The screen is held for the whole task: "stop" reaches it, and nothing else works with it meanwhile.
        let busy = || Ended::not_begun(said("voice.reply.task_busy", "A task is already running"));
        let Some(desk) = hub.desk() else { return Ended::not_begun(said("voice.reply.task_not_ready", "The screen help is not ready")) };
        let Some(_claim) = desk.screen.claim_for_agent() else { return busy() };
        let Some(own) = hub.own_begin(card, request) else { return busy() };
        *ticket.running.card.lock().unwrap() = own.card.clone();
        if let Some(front) = front {
            tokio::select! {
                biased;
                () = ticket.running.control.cancelled() => {}
                () = over(own.over.clone()) => {}
                () = desk.screen.back_to(front) => {}
            }
        }
        let before = self.memory.lock().unwrap().before();
        let mut screen = Screen { own, view: AgentView::for_request(request), picture: None, running: ticket.running.clone(), tell, marked: false };
        let report = run::run(model.clone(), &mut screen, ticket.running.control.clone(), request, &before, Limits::default()).await;
        let timing = report.timing.line();
        let first = report.first_action.map_or_else(|| "-".to_string(), |d| format!("{}", d.as_millis()));
        self.note(&format!("{}: {} steps, {} plans, first action {first} ms, {timing}, end {}", model.name(), report.steps, report.plans, match &report.end {
            End::Done(_) => "done",
            End::Seen => "done, seen on a picture",
            End::Failed(_) => "cannot",
            End::GaveUp(_) => "gave up",
            End::Cancelled => "cancelled",
            End::Blocked(word) => word,
            End::Model(_) => "model failed",
        }));
        if let End::Model(why) = &report.end {
            self.note(&format!("{} failed: {}", model.name(), failure_code(why)));
        }
        self.learn(provider, &report.end);
        let ended = ended(&report.end, model.name(), screen.marked);
        hub.own_end(&screen.own.card, ended.state);
        self.memory.lock().unwrap().add(request, &ended.said.text);
        ended
    }
}

/// The screen for the loop: the tools of an agent, on a card of its own.
struct Screen {
    own: Own,
    view: AgentView,
    /// The picture of the last `look`, until the loop takes it.
    picture: Option<Arc<str>>,
    running: Arc<Running>,
    tell: Box<dyn Fn(Said) + Send + Sync>,
    /// Something may have been sent, deleted, made or written.
    marked: bool,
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
            // T80.8: "calc.exe" is the Calculator of the list, on the card too.
            let call = match call {
                Call::OpenApp(name) => Call::OpenApp(crate::voice::screenagent::program_named(&names, &name).cloned().unwrap_or(name)),
                other => other,
            };
            // The readings are no news on the card.
            let shown = !matches!(call, Call::ReadWindow);
            let (role, name) = match &call {
                Call::Click { id, .. } => self.view.element(*id).map(|(r, n)| (r.to_string(), n.to_string())).unwrap_or_default(),
                _ => Default::default(),
            };
            if shown {
                desk.tasks.agent_step(&self.own.card, step_line(&call, &name));
            }
            let patience = Patience { quiet: QUIET, busy: Duration::from_secs(60) };
            let done = tokio::select! {
                biased;
                () = over(self.own.over.clone()) => Err(stopped()),
                done = desk.screen.agent_call(&call, &mut self.view, &names, self.own.person.as_ref(), patience) => done,
            };
            // A typing that broke off has written a part.
            let partly = matches!((&call, &done), (Call::TypeText(_), Err(Fail("stale" | "paused" | "stopped", _))));
            self.marked |= (done.is_ok() || partly) && leaves_mark(&call, &role);
            let done = if desk.screen.stop_said() { Err(stopped()) } else { done };
            if shown {
                desk.tasks.agent_step_done(&self.own.card, done.is_ok());
            }
            if let (Call::AskUser(_), Ok(Reply::Data(data))) = (&call, &done) {
                // T80.7 p.2: the person's own words, never the model's question: a "yes" allows nothing by itself, what
                // is dangerous is asked about by the gates.
                self.view.asked_more(data.get("answer").and_then(Value::as_str).unwrap_or_default());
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
        *self.own.over.borrow() || self.own.desk.screen.stop_said() || self.running.control.stopped()
    }

    fn picture(&mut self) -> Option<Arc<str>> {
        self.picture.take()
    }

    fn asked_more(&mut self, words: &str) {
        self.view.asked_more(words);
    }

    fn points(&mut self, what: &str) {
        self.view.points(what);
    }

    fn waits_for_the_mouse(&mut self) {
        (self.tell)(said("voice.reply.smart_mouse", "You took the mouse, I am waiting. Say “continue”."));
    }
}

#[cfg(test)]
mod bench;
#[cfg(test)]
mod tests;
