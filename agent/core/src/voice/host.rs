//! Voice control inside the running agent (M21 C2): connects the pipeline (`pipeline::Driver`) to the things that exist
//! only there — the microphone, the hotkey, whisper, the action runners, the `voice` section of the state and the pill.
//! The decisions (`press_event`, `pill_cmds`, `tool_action`, `build_context`, `pill_payload`) are pure functions with tests;
//! `Host` is the glue. The window of the pill is created by the application through the `PillHook`.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::check::{CheckPorts, CheckStep, Recording, StepError};
use super::commandgate::{CommandGate, GatedRunner};
use super::dictation::{self, DictationSettings, Mode, Trigger};
use super::target::{self, FocusMemory, Route};
use super::endpoint::Verdict;
use super::wake_host::{Surroundings, Wake, WakeDeps, Woken};
use super::hotkey::{self, Pressed, Plan, Tracker};
use super::matcher::Table;
use super::mic;
use super::pipeline::{follow_up_after, key, msg, BoxFut, Driver, Ear, Event, Phase, Ports, ReplyKey, Source, State, VoiceInfo};
use super::face::{self, Face, FaceInfo};
use super::training::{self, TrainEvent, TrainPhrase, TrainResult, TrainStatus};
use super::winops;
use super::said::{said, Said};
use super::tools::{ActionRef, AppRef, ButtonRef, Context, MicOp, PageRef, RawCall, ToolCall, VolumeOp};
use crate::actions::ActionRunner;
use crate::agent::Agent;
use crate::ai::failure::{Reason, Server};
use crate::ai::service::{Correction, VoiceProfile, VoiceService, VoiceSetArgs, VoiceState, VoiceStatus, WAKE_NAME};
use crate::ai::supervisor::SupState;
use crate::installed::InstalledApp;
use crate::model::{Action, ActionsFile, LayoutFile, LayoutItem, MediaOp, VarValue};

mod schedule_talk;
mod schedules;

/// A finished request stays on the screen this long, then the pipeline returns to idle and the pill goes away.
pub const RESULT_SHOWN_MS: u64 = 4_000;
/// T34.3: a result that is to be read and pasted by hand stays longer.
pub const CARD_SHOWN_MS: u64 = 20_000;
/// T43.2: so many continuations in a row at most: a television in the room does not talk to the PC for ever.
pub const MAX_FOLLOW_TURNS: u32 = 8;
/// T43.2: the microphone opens again this long after an answer; longer when it is going to be read, for the window of the
/// island asks for the reading after it shows the answer.
const FOLLOW_AFTER_MS: u64 = 300;
const FOLLOW_AFTER_SPOKEN_MS: u64 = 1_200;
/// T43.3: whether the start signal sounds as `state` begins to listen: for every request that was asked for (by the
/// name, the key or a phone), not for the continuation of a conversation.
pub fn signals(state: &State, on: bool) -> bool {
    on && state.phase == Phase::Listening && state.follow.is_none()
}

/// T43.2: whether the answer is over: it was on show for `wait` and nothing is being read. Until then the microphone
/// stays closed, so what Aisana says is never taken for a command.
pub fn answer_is_over(shown: Duration, wait: Duration, speaking: bool) -> bool {
    shown >= wait && !speaking
}

/// A request that does not change its state for this long is cancelled (DATA_MODEL.md 12.6a).
pub const WATCHDOG_MS: u64 = 30_000;

/// How long one stage may stay unchanged before the watchdog gives up on it; the clock restarts at every change of stage.
pub fn watchdog_ms(phase: &Phase) -> u64 {
    match phase {
        Phase::Listening => 30_000,
        // T36.3: the recognition, then two starts of the model (on the card, then on the processor, T28.1), each up to
        // `START_LIMIT`; the supervisor ends a silent one much sooner.
        Phase::Loading => 3 * crate::ai::supervisor::START_LIMIT.as_millis() as u64 + 60_000,
        // The request has its own limit (15 s on a GPU, up to 60 s on a CPU, `supervisor::stt_timeout`): this is the backstop.
        Phase::Transcribing => 61_000,
        Phase::Thinking => 20_000,
        _ => WATCHDOG_MS,
    }
}

/// `watchdog_ms`, with the longer wait for the first answer of a started model (T37.1).
pub fn stage_limit_ms(phase: &Phase, model_answered: bool) -> u64 {
    match phase {
        Phase::Thinking if !model_answered => super::llm::FIRST_ASK_TIMEOUT.as_millis() as u64 + 5_000,
        _ => watchdog_ms(phase),
    }
}
/// The decisions of this many requests after the start are written to `voice.log`.
const LOGGED_FIRST: usize = 5;
/// A press or a click that arrives sooner than this after the start of a PC recording cannot end it.
const MIN_RECORDING_MS: u128 = 400;
static PC_STARTED: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);

/// The window of the pill belongs to the main thread and takes seconds to appear: the pipeline (and the microphone) must
/// not wait for it. One worker keeps ALL commands of the pill (states and waves) in order.
fn pill_worker(job: Box<dyn FnOnce() + Send>) {
    static WORKER: std::sync::OnceLock<std::sync::Mutex<std::sync::mpsc::Sender<Box<dyn FnOnce() + Send>>>> = std::sync::OnceLock::new();
    let tx = WORKER.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<Box<dyn FnOnce() + Send>>();
        std::thread::spawn(move || {
            while let Ok(job) = rx.recv() {
                job();
            }
        });
        std::sync::Mutex::new(tx)
    });
    let _ = tx.lock().unwrap().send(job);
}

/// A wave update waits in the queue of the pill while the window is created; one waiting update is enough.
static WAVE_PENDING: AtomicBool = AtomicBool::new(false);

/// Wave of the microphone for the pill. It goes through the same queue as the states and is checked when it RUNS: a wave
/// that overtook the `Destroy` of its request used to bring the pill back, stuck in `Listening…` (0.22.0).
fn send_wave(current: impl FnOnce() -> State + Send + 'static, pill: PillHook, cmd: PillCmd, id: Option<String>) {
    if WAVE_PENDING.swap(true, Ordering::SeqCst) {
        return;
    }
    pill_worker(Box::new(move || {
        WAVE_PENDING.store(false, Ordering::SeqCst);
        let s = current();
        if s.phase == Phase::Listening && s.id == id {
            pill(cmd);
        }
    }));
}

fn too_early() -> bool {
    PC_STARTED.lock().unwrap().is_some_and(|t| t.elapsed().as_millis() < MIN_RECORDING_MS)
}
static LOGGED_REQUESTS: AtomicUsize = AtomicUsize::new(0);

// ---- Pure decisions ---------------------------------------------------------------------------------------------

/// T72.7: the event `voice_draft { id, text }`: the words of a `draft` listening (empty when nothing was said).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct VoiceDraft {
    pub id: String,
    pub text: String,
}

pub type DraftHook = Arc<dyn Fn(VoiceDraft) + Send + Sync>;

/// Where `voice_confirm` of a card goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmRoute {
    /// The question of the pipeline (a risky command, a step that asks).
    Pipeline,
    /// The paused task goes on (after the check of its target again).
    ResumeTask,
    /// The paused task is given up, as with "stop".
    StopTask,
}

/// `voice_confirm(id, yes)`: a card on pause is answered here (`waits`: its task is still kept, for 2 minutes); any other
/// id is a question of the pipeline.
pub fn confirm_route(card_paused: bool, waits: bool, yes: bool) -> ConfirmRoute {
    match (card_paused, yes) {
        (false, _) => ConfirmRoute::Pipeline,
        (true, false) => ConfirmRoute::StopTask,
        (true, true) if waits => ConfirmRoute::ResumeTask,
        (true, true) => ConfirmRoute::Pipeline,
    }
}

/// T73.16: how long the answer to a question of a chat is listened for, at least.
const CHAT_ANSWER_MS: u32 = 8_000;

/// What the application does with the pill window.
#[derive(Debug, Clone, PartialEq)]
pub enum PillCmd {
    /// Create the window if it is not there, then send the payload (event `voice-pill`).
    Show(Value),
    Destroy,
}

/// The payload of the event `voice-pill`: the `voice` section plus the level of the microphone and the chord.
pub fn pill_payload(info: &VoiceInfo, hotkey: &[String], level: f32) -> Value {
    let mut v = serde_json::to_value(info).unwrap_or(Value::Null);
    if let Some(o) = v.as_object_mut() {
        o.insert("level".into(), json!((level as f64 * 100.0).round() / 100.0));
        o.insert("hotkey".into(), json!(hotkey::format_chord(hotkey)));
        // T26.3: the actions under a shown answer (the window of the PC only).
        o.insert("actions".into(), json!(info.actions));
        // T43.2: how long a continuation is waited for (the window of the PC only).
        if let Some(ms) = info.follow_ms {
            o.insert("followMs".into(), json!(ms));
        }
        // T76.6: the buttons of a question (the windows of the PC only).
        if let Some(choices) = &info.choices {
            o.insert("choices".into(), json!(choices));
        }
        // T28.3: the stages of a command, "Heard" -> "Understood" -> "Doing it" (the window of the PC only).
        if let Some(u) = &info.understood {
            o.insert("understood".into(), json!(u));
        }
        if info.executing {
            o.insert("executing".into(), json!(true));
        }
        // T34.3: the card of a result that was not pasted: the whole text, not the short one of the protocol.
        if let Some((hint, text)) = &info.card {
            o.insert("reply".into(), json!(text));
            o.insert("pasteHint".into(), json!(hint));
        }
    }
    v
}

/// 0.81.0: the program that is opened for "play music" when Windows has no media session at all.
fn player_to_open(outcome: crate::media_control::SessionOutcome, installed: &Option<(String, String)>) -> Option<(&str, &str)> {
    installed.as_ref().filter(|_| outcome == crate::media_control::SessionOutcome::NoSession).map(|(name, program)| (name.as_str(), program.as_str()))
}

/// T65.7, T68.3: the language the answer of a request is given in: the one the phrase was said in; without a phrase (a
/// chip, a notice) the language of the interface.
/// The `voice` section a phone gets: the request's own language goes with what was heard, so that the answer is not
/// translated into the language of the phone's screen (T70.5).
fn phone_info(info: &VoiceInfo, speech: &str) -> VoiceInfo {
    VoiceInfo { lang: info.heard.is_some().then(|| speech.to_string()), ..info.clone() }
}

fn answer_language<'a>(heard: Option<&str>, speech: &'a str, interface: &'a str) -> &'a str {
    match heard {
        Some(_) => speech,
        None => interface,
    }
}

/// T68.3: one reading of an answer: every request is spoken once, in one language.
#[derive(Debug, Clone, PartialEq)]
pub struct Speech {
    pub text: String,
    pub lang: String,
}

/// The reading the answer of `state` calls for, if any; `spoken` remembers the request it was given out for. `interface`
/// and `speech` are the two languages of `answer_language`.
fn speech_for(state: &State, spoken: &mut Option<String>, on: bool, text: &str, speech: &str, interface: &str) -> Option<Speech> {
    if !on || state.source != Some(Source::Pc) || !matches!(state.phase, Phase::Done(_) | Phase::Failed(_)) {
        return None;
    }
    let text = text.trim();
    // T72.13: "working on it" is not the answer of the request: the one reading is kept for how the task ended.
    let started = state.reply_key.as_ref().is_some_and(|k| k.key == "voice.reply.task_started");
    if text.is_empty() || started || *spoken == state.id {
        return None;
    }
    spoken.clone_from(&state.id);
    Some(Speech { text: text.to_string(), lang: answer_language(state.heard.as_deref(), speech, interface).to_string() })
}

/// The pill belongs to requests of the PC; a phone shows its own sheet. `idle` takes the window away.
pub fn pill_cmd(info: &VoiceInfo, hotkey: &[String], level: f32) -> Option<PillCmd> {
    match (info.state, info.source) {
        ("idle", _) => Some(PillCmd::Destroy),
        (_, Some(Source::Pc)) => Some(PillCmd::Show(pill_payload(info, hotkey, level))),
        _ => None,
    }
}

fn is_active(p: &Phase) -> bool {
    matches!(p, Phase::Listening | Phase::Transcribing | Phase::Loading | Phase::Thinking | Phase::Executing)
}

/// T48.3b: a detection of the wake word whose text does not start with the name: it only goes to the journal.
fn rejected(phrases: &super::phrases::Session, lang: &str, heard: String, journal: Option<&std::path::Path>) -> String {
    let at = super::training::trained_at(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64));
    phrases.heard(super::phrases::Pending { at, lang: lang.to_string(), heard, fixed: None, began: Instant::now(), ai: false, pcm: None });
    phrases.finish(super::phrases::Outcome::WakeRejected, None, journal);
    mic::log_line("wake rejected: the text does not start with the name");
    super::pipeline::WAKE_REJECTED.to_string()
}

/// T70.10: the recording of a request of the wake word: the chunks of its stream go through the same end-of-phrase rules
/// as those of the microphone. It ends when `stop` is set; a stream that ends or stalls before that is a capture error.
pub fn read_wake_stream(woken: Woken, listen: mic::Listen, stop: &AtomicBool, mut on_chunk: impl FnMut(mic::Fed), mut on_level: impl FnMut(f32), on_error: impl FnOnce(String)) {
    let mut capture = mic::Capture::listening(16_000, 1, listen);
    capture.seed(&woken.before);
    let mut last = Instant::now();
    while !stop.load(Ordering::SeqCst) {
        match woken.after.recv_timeout(Duration::from_millis(100)) {
            Ok(pcm) => {
                last = Instant::now();
                let samples: Vec<i16> = pcm.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)).collect();
                let chunks = capture.feed(&samples);
                capture.take_levels().into_iter().for_each(&mut on_level);
                for fed in chunks {
                    // Stopped while the chunks were handled: the rest is not part of the request.
                    if stop.load(Ordering::SeqCst) {
                        return;
                    }
                    on_chunk(fed);
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) if last.elapsed() <= mic::STALLED => {}
            Err(_) => {
                if !stop.load(Ordering::SeqCst) {
                    on_error(mic::STALLED_ERROR.to_string());
                }
                return;
            }
        }
    }
}

/// The hotkey: start, or end the recording, or cancel what is thinking. `id` is used for a new request.
pub fn press_event(state: &State, id: String) -> Option<Event> {
    // T43.2: the key while a continuation is waited for starts a request of its own.
    let waiting = state.follow.as_ref().is_some_and(|f| !f.speaking);
    match (&state.phase, state.source) {
        (Phase::Idle | Phase::Done(_) | Phase::Failed(_), _) => Some(Event::Start { id, source: Source::Pc }),
        (Phase::Listening, _) if waiting => Some(Event::Start { id, source: Source::Pc }),
        (Phase::Listening | Phase::Confirming { ear: Ear::Open, .. }, Some(Source::Pc)) => Some(Event::AudioEnd),
        (Phase::Transcribing | Phase::Loading | Phase::Thinking, _) => Some(Event::Cancel),
        _ => None,
    }
}

/// Esc: `No` while a confirmation is open, else cancel.
pub fn esc_event(state: &State) -> Option<Event> {
    match (&state.phase, &state.id) {
        (Phase::Idle, _) => None,
        (Phase::Confirming { .. }, Some(id)) => Some(Event::Confirm { id: id.clone(), yes: false }),
        _ => Some(Event::Cancel),
    }
}

/// T78.10: whether Esc is for the guide (or the recording) too: nothing else is on show, or the request that begins it is
/// just being done. Over an answer, a question or a listening Esc ends that one first; a task has its own Esc (twice).
pub fn esc_stops_guide(state: &State, guiding: bool, task: bool) -> bool {
    let begins = state.phase == Phase::Executing && matches!(state.doing, Some(ToolCall::Guide { .. } | ToolCall::GuideRecord { .. }));
    guiding && !task && (state.phase == Phase::Idle || begins)
}

/// Enter: `Yes` while a confirmation is open.
pub fn enter_event(state: &State) -> Option<Event> {
    match (&state.phase, &state.id) {
        (Phase::Confirming { .. }, Some(id)) => Some(Event::Confirm { id: id.clone(), yes: true }),
        _ => None,
    }
}

/// `(esc, enter)` to catch globally now: only for a request of the PC (a phone has its own buttons).
pub fn aux_for(state: &State) -> (bool, bool) {
    if state.source != Some(Source::Pc) {
        return (false, false);
    }
    hotkey::aux_keys(is_active(&state.phase), matches!(state.phase, Phase::Confirming { .. }))
}

/// A validated call as an `Action` of the existing executors, with the text for the user. `RunAction` is not here: it goes
/// through `Agent::execute`. Tools without an executor yet are an error.
pub fn tool_action(call: &ToolCall) -> Result<(Action, String), String> {
    let media = |op: MediaOp, text: &str| Ok((Action::Media { name: "voice".into(), toggle_var: None, op }, text.to_string()));
    match call {
        ToolCall::OpenApp { name, program } => {
            // T38.F: an app of Microsoft Store is started by Explorer with its id.
            let (program, args) = match crate::installed::store_family(program) {
                Some(_) => (crate::installed::explorer(), Some(vec![program.clone()])),
                None => (program.clone(), None),
            };
            Ok((Action::Launch { name: name.clone(), toggle_var: None, program, args, cwd: None, hidden: None, aumid: None }, format!("Opened {name}")))
        }
        ToolCall::OpenUrl { url } => Ok((Action::OpenUrl { name: "voice".into(), toggle_var: None, url: url.clone() }, String::new())),
        ToolCall::System(op) => Ok((Action::System { name: "voice".into(), toggle_var: None, op: *op }, String::new())),
        ToolCall::Media(op) => media(*op, ""),
        ToolCall::ShowDesktop => Ok((Action::Hotkey { name: "voice".into(), toggle_var: None, keys: vec!["win".into(), "d".into()] }, String::new())),
        // T61.2: "louder" / "quieter" step by 10 through Core Audio in `Ports::execute`, not by the key (a step of 2).
        ToolCall::Volume(VolumeOp::Mute) => media(MediaOp::Mute, ""),
        ToolCall::Screenshot(area) => {
            let (key, text) = match area {
                crate::model::ShotArea::Region => ("voice.reply.shot_area", "Select the area with the mouse"),
                _ => ("voice.reply.screenshot", "Screenshot copied and saved"),
            };
            Ok((Action::Screenshot { name: "voice".into(), toggle_var: None, area: *area }, super::status::encode(&super::status::Answer { key, args: Default::default(), text: text.into() })))
        }
        // The rest has no action of its own: `Ports::execute` runs it through `winops`, the timer and the host.
        _ => Err("not an action of its own".into()),
    }
}

/// The focus of a work mode: after `minutes` a note says that it is over, unless a newer one has begun.
fn start_focus(handle: &tokio::runtime::Handle, agent: &Agent, timer: &Arc<super::modes::FocusTimer>, lang: &'static str, minutes: u32) {
    let generation = timer.arm();
    let (agent, timer) = (agent.clone(), timer.clone());
    handle.spawn(async move {
        tokio::time::sleep(Duration::from_secs(u64::from(minutes) * 60)).await;
        if timer.finish(generation, Instant::now()) {
            let title = super::modes::focus_over(lang).to_string();
            agent.push_notification(crate::proto::NotifyReq { title, body: None, level: Some(crate::model::NotifLevel::Info), source: Some("focus".into()) });
        }
    });
}

/// The new files of a button made by voice, through the checked saves: a file that is not right is refused as a whole.
/// The actions go first, the button needs them.
async fn save_button(agent: Agent, actions: crate::model::ActionsFile, layout: crate::model::LayoutFile, name: String) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        let refused = |r: crate::agent::SaveResult| match r {
            crate::agent::SaveResult::Saved => Ok(()),
            crate::agent::SaveResult::Rejected(issues) => Err(format!("Not saved: {}", issues.first().map_or_else(String::new, |i| i.message.clone()))),
        };
        refused(agent.save_actions(actions))?;
        refused(agent.save_layout(layout))?;
        Ok(super::status::encode(&super::status::Answer { key: "voice.reply.button_added", args: [("name".to_string(), name.clone())].into(), text: format!("Added the button {name}") }))
    })
    .await
    .map_err(|e| format!("The action did not finish: {e}"))?
}

/// T38.2: whether the microphone is switched to reach `op`: it is, unless it is that way already.
pub fn mic_toggles(op: MicOp, muted: Option<bool>) -> bool {
    !matches!((op, muted), (MicOp::Mute, Some(true)) | (MicOp::Unmute, Some(false)))
}

/// T62.5: what is said after a dictation whose translation did not come in time. `said`: what the insertion itself has to
/// say ("Copied: paste with Ctrl+V"), which the user needs more.
fn not_translated(said: String, missed: bool) -> String {
    if missed && said.is_empty() {
        super::quick::answer(super::pipeline::key::NOT_TRANSLATED, "The translation did not come in time", &[])
    } else {
        said
    }
}

/// T38.2: the window, the microphone and the winding of a track. Everything that changes something goes through the
/// runner, so a copy started with `--dry-run` only prints it. `muted`: how the microphone is now (`None`: not known).
pub fn run_control(runner: &dyn ActionRunner, call: &ToolCall, muted: impl FnOnce() -> Option<bool>) -> Option<Result<String, String>> {
    Some(match call {
        ToolCall::Window(op) => runner.window(*op).map(|_| String::new()),
        ToolCall::MediaSeek { seconds } => runner.seek(*seconds).map(|_| String::new()),
        ToolCall::Mic(op) => {
            let before = muted();
            // Without a known state "off" and "on" cannot be told from each other: nothing is switched blind.
            if before.is_none() && *op != MicOp::Toggle {
                return Some(Err(msg::NO_MIC.to_string()));
            }
            if mic_toggles(*op, before) {
                let action = Action::Audio { name: "voice".into(), toggle_var: None, op: crate::model::AudioOp::MicToggle };
                if let Err(e) = runner.run("voice", &action) {
                    return Some(Err(if e == "No microphone" { msg::NO_MIC.to_string() } else { e }));
                }
            }
            let off = match op {
                MicOp::Mute => true,
                MicOp::Unmute => false,
                MicOp::Toggle => !before.unwrap_or(false),
            };
            let (key, text) = if off { ("voice.reply.mic_off", "Microphone off") } else { ("voice.reply.mic_on", "Microphone on") };
            Ok(super::status::encode(&super::status::Answer { key, args: Default::default(), text: text.into() }))
        }
        _ => return None,
    })
}

/// M50 (DATA_MODEL.md 12.5a): keys, the browser, settings, folders and programs of Windows, the brightness, the timers and
/// small talk. Every key and place comes from `quick.rs`; whatever changes something goes through the runner. `front`: the
/// file of the program in focus (asked only for a browser command).
pub fn run_quick(runner: &dyn ActionRunner, q: super::quick::Quick, front: Option<&str>) -> Result<String, String> {
    use super::quick::{self as qk, answer, Open, Quick};
    let hotkey = |keys: &[&str]| runner.run("voice", &Action::Hotkey { name: "voice".into(), toggle_var: None, keys: keys.iter().map(|k| k.to_string()).collect() });
    let launch = |program: String, args: Option<Vec<String>>, hidden: bool| {
        runner.run("voice", &Action::Launch { name: "voice".into(), toggle_var: None, program, args, cwd: None, hidden: hidden.then_some(true), aumid: None })
    };
    let system32 = |file: &str| qk::system32(file).ok_or_else(|| "The system folder of Windows was not found".to_string());
    if let Quick::ScreenRecord { start } = q {
        if qk::game_bar_off() {
            return Ok(answer("voice.reply.no_game_bar", qk::NO_GAME_BAR, &[]));
        }
        hotkey(&["win", "alt", "r"])?;
        return Ok(if start { answer("voice.reply.record_start", "Recording the screen", &[]) } else { answer("voice.reply.record_stop", "Recording stopped", &[]) });
    }
    // M52: a new folder only where Explorer is in front; a line is selected from its start to its end.
    if q == Quick::Edit(qk::EditKey::NewFolder) && !front.is_some_and(|f| f.to_ascii_lowercase().ends_with("explorer.exe")) {
        return Ok(answer("voice.reply.open_explorer", "Open a folder in Explorer first", &[]));
    }
    if q == Quick::Edit(qk::EditKey::SelectLine) {
        hotkey(&["home"])?;
    }
    if let Some(keys) = q.keys() {
        hotkey(keys)?;
        // D-54: the state of Discord is not known, so the answer says "toggled", never "off" or "on".
        return Ok(match q {
            Quick::Discord(qk::DiscordKey::Mute) => answer("voice.reply.discord_mute", "Toggled the microphone in Discord", &[]),
            Quick::Discord(qk::DiscordKey::Deafen) => answer("voice.reply.discord_deafen", "Toggled the sound in Discord", &[]),
            _ => String::new(),
        });
    }
    match q {
        Quick::Browser(op) => match front.and_then(qk::browser_of) {
            Some(b) => hotkey(qk::browser_keys(op, b)).map(|_| String::new()),
            None => Ok(answer("voice.reply.open_browser", qk::OPEN_BROWSER, &[])),
        },
        Quick::MediaStop => {
            qk::media_stop();
            Ok(String::new())
        }
        Quick::Brightness(op) => Ok(match qk::brightness(op) {
            Ok(v) => answer("voice.reply.brightness", &format!("Brightness {v}%"), &[("value", v.to_string())]),
            Err(_) => answer("voice.reply.no_brightness", qk::NO_BRIGHTNESS, &[]),
        }),
        Quick::OpenSystem(t) => match qk::open_of(t) {
            Open::Uri(uri) => launch(crate::installed::explorer(), Some(vec![uri.to_string()]), false),
            Open::System32(file) => launch(system32(file)?, None, false),
            // The exe of the http association, without an address: nothing of the phrase goes to it.
            Open::DefaultBrowser => launch(winops::default_browser().ok_or("No web browser is set on this PC")?, None, false),
            Open::Folder(f) => launch(crate::installed::explorer(), Some(vec![qk::folder_path(f).ok_or("That folder is not on this PC")?]), false),
            Open::Keys(keys) => hotkey(keys),
            Open::Terminal => match qk::terminal_alias() {
                Some(wt) => launch(wt, None, false),
                None => launch(system32("WindowsPowerShell\\v1.0\\powershell.exe")?, None, false),
            },
        }
        .map(|_| String::new()),
        Quick::ShutdownIn(m) => {
            launch(system32("shutdown.exe")?, Some(qk::shutdown_args(Some(m))), true)?;
            Ok(answer("voice.reply.shutdown_in", &format!("The computer will shut down in {m} min"), &[("minutes", m.to_string())]))
        }
        Quick::CancelShutdown => {
            launch(system32("shutdown.exe")?, Some(qk::shutdown_args(None)), true)?;
            Ok(answer("voice.reply.shutdown_cancelled", "Shutdown cancelled", &[]))
        }
        Quick::Talk(t) => Ok(qk::talk_answer(t)),
        Quick::Edit(_) | Quick::Page(_) | Quick::WindowSwitch | Quick::Snap { .. } | Quick::ScreenRecord { .. } | Quick::Discord(_) => Err("not an action of its own".into()),
    }
}

/// M52 (DATA_MODEL.md 12.5b): what the third wave of commands does on this PC.
/// T78.1: what was asked of the timers, and the answer.
pub fn run_timers(book: &super::timers::Timers, op: &super::timers::TimerOp, now_ms: u64) -> Result<String, String> {
    use super::quick::answer;
    use super::timers::{named, TimerOp};
    let running = book.running();
    let none = |label: &Option<String>| match label {
        Some(name) if !running.is_empty() => answer("voice.reply.timer_none_named", &format!("There is no timer \"{name}\""), &[("name", name.clone())]),
        _ => answer("voice.reply.timers_none", "No timers are running", &[]),
    };
    Ok(match op {
        TimerOp::Set { seconds, label } => {
            let timer = book.add(label.clone(), u64::from(*seconds), now_ms).ok_or("Too many timers are running")?;
            super::worded::timer_set(*seconds, timer.label.as_deref())
        }
        TimerOp::List { label } => {
            let meant = named(&running, label.as_deref());
            if meant.is_empty() { none(label) } else { super::worded::timers_left(&meant, now_ms, false) }
        }
        TimerOp::Add { seconds, id, label } => {
            let id = id.clone().or_else(|| named(&running, label.as_deref()).first().map(|t| t.id.clone()));
            match id.filter(|id| book.extend(id, u64::from(*seconds), now_ms)) {
                Some(id) => super::worded::timers_left(&book.running().iter().filter(|t| t.id == id).collect::<Vec<_>>(), now_ms, true),
                None => none(label),
            }
        }
        TimerOp::Cancel { id, label } => {
            let id = id.clone().or_else(|| named(&running, label.as_deref()).first().map(|t| t.id.clone()));
            match id.and_then(|id| book.cancel(&id)) {
                Some(_) => answer("voice.reply.timer_cancelled", "Timer cancelled", &[]),
                None => none(label),
            }
        }
        TimerOp::CancelAll => match book.cancel_all() {
            0 => answer("voice.reply.timers_none", "No timers are running", &[]),
            _ => answer("voice.reply.timers_cancelled", "All timers cancelled", &[]),
        },
    })
}

pub fn run_extra(runner: &dyn ActionRunner, call: &super::extra::Extra, alarms: &super::extra::Alarms, watch: &super::extra::Stopwatch) -> Result<String, String> {
    use super::extra::{self, AlarmOp, Extra};
    use super::quick::answer;
    let hotkey = |keys: &[&str]| runner.run("voice", &Action::Hotkey { name: "voice".into(), toggle_var: None, keys: keys.iter().map(|s| (*s).to_string()).collect() });
    let explorer = |what: String| runner.run("voice", &Action::Launch { name: "voice".into(), toggle_var: None, program: crate::installed::explorer(), args: Some(vec![what]), cwd: None, hidden: None, aumid: None });
    match call {
        Extra::Desktop(op) => hotkey(op.keys()).map(|_| String::new()),
        Extra::Info(what) => Ok(extra::info(*what)),
        Extra::AudioList => {
            let names = extra::output_names().join(", ");
            Ok(if names.is_empty() { extra::unavailable() } else { answer("voice.reply.audio_list", &format!("Sound outputs: {names}"), &[("names", names.clone())]) })
        }
        Extra::AudioOutput => {
            explorer("ms-settings:sound".into())?;
            Ok(answer("voice.reply.audio_settings", "Choose the sound output in the settings that opened", &[]))
        }
        Extra::AppVolume { name, program, op } => Ok(match extra::app_volume(name, program, *op)? {
            Some(v) => answer("voice.reply.app_volume", &format!("{name}: {v}%"), &[("name", name.clone()), ("value", v.to_string())]),
            None => answer("voice.reply.app_silent", &format!("{name} is not playing any sound"), &[("name", name.clone())]),
        }),
        Extra::Radio(op) => {
            if extra::set_radio(op.wifi(), op.on()) {
                return Ok(String::new());
            }
            explorer(if op.wifi() { "ms-settings:network-wifi" } else { "ms-settings:bluetooth" }.into()).map(|_| String::new())
        }
        Extra::Alarm(AlarmOp::At { hour, minute, label }) => {
            let now_ms = unix_ms();
            let alarm = extra::Alarm { at: extra::alarm_at(&crate::assistant::Local::now(), now_ms, *hour, *minute), hour: *hour, minute: *minute, label: label.clone() };
            let time = alarm.clock();
            Ok(if alarms.add(alarm) { answer("voice.reply.alarm_set", &format!("Alarm set for {time}"), &[("time", time.clone())]) } else { answer("voice.reply.alarms_full", "Too many alarms are set", &[]) })
        }
        Extra::Alarm(AlarmOp::List) => {
            let times = alarms.list().iter().map(extra::Alarm::clock).collect::<Vec<_>>().join(", ");
            Ok(if times.is_empty() { answer("voice.reply.alarms_none", "No alarms are set", &[]) } else { answer("voice.reply.alarms", &format!("Alarms: {times}"), &[("times", times.clone())]) })
        }
        Extra::Alarm(AlarmOp::Cancel) => Ok(match alarms.cancel_next() {
            Some(a) => answer("voice.reply.alarm_cancelled", &format!("Alarm for {} cancelled", a.clock()), &[("time", a.clock())]),
            None => answer("voice.reply.alarms_none", "No alarms are set", &[]),
        }),
        Extra::Stopwatch(op) => Ok(watch.run(*op, Instant::now())),
        Extra::Convert { value, from, to } => Ok(extra::converted(*value, from, to)),
        Extra::Chance(c) => Ok(extra::chance(*c, rand::random())),
        Extra::Drive(letter) => explorer(format!("{letter}:\\")).map(|_| String::new()),
    }
}

fn unix_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// How long "dictate" waits for the phrase to type; later the next phrase is an ordinary command again.
pub const DICTATE_WINDOW: Duration = Duration::from_secs(60);

/// Whether a dictation armed until `until` is still waiting at `now`.
pub fn dictation_waiting(until: Option<Instant>, now: Instant) -> bool {
    until.is_some_and(|u| now < u)
}

/// A long dictation goes in through the clipboard; the old text of the clipboard comes back after a second (13.1).
#[cfg(windows)]
fn paste_system(text: &str, gate: Gate) -> Result<String, String> {
    use super::clipboard::{paste_text, SystemClipboard};
    paste_text(&SystemClipboard, &GatedKeys(gate), text, None, dictation::CLIPBOARD_RESTORE, &std::thread::sleep).map(|_| String::new())
}

/// T73.25: `Ctrl+V` after which the text stays on the clipboard.
#[cfg(windows)]
fn paste_kept(text: &str, gate: Gate) -> Result<(), String> {
    super::clipboard::paste_and_keep(&super::clipboard::SystemClipboard, &GatedKeys(gate), text)
}

#[cfg(not(windows))]
fn paste_kept(_: &str, _: Gate) -> Result<(), String> {
    Err("unsupported platform".into())
}

/// `Ctrl+C` and `Ctrl+V` behind the gate of the text.
#[cfg(windows)]
struct GatedKeys<'a>(Gate<'a>);

#[cfg(windows)]
impl super::clipboard::Keys for GatedKeys<'_> {
    fn copy(&self) -> Result<(), String> {
        (self.0)(true)?;
        super::clipboard::SystemKeys.copy()
    }
    fn paste(&self) -> Result<(), String> {
        (self.0)(true)?;
        super::clipboard::SystemKeys.paste()
    }
}

/// T73.20: the gate of a text (`stay::Gate`).
use super::stay::Gate;
type TypingGate = Arc<dyn Fn(bool) -> Result<(), String> + Send + Sync>;

/// T73.7: a new line pasted into a terminal would run what is before it.
fn for_paste(text: &str) -> std::borrow::Cow<'_, str> {
    #[cfg(windows)]
    if text.contains(['\n', '\r']) && super::shellguard::new_line() == super::shellguard::NewLine::Space {
        return text.replace("\r\n", " ").replace(['\n', '\r'], " ").into();
    }
    text.into()
}

#[cfg(not(windows))]
fn paste_system(_: &str, _: Gate) -> Result<String, String> {
    Err("unsupported platform".into())
}

/// The exe that opens a web page on this PC.
fn browser() -> Option<String> {
    #[cfg(windows)]
    return winops::default_browser();
    #[cfg(not(windows))]
    None
}

/// T29.1: a dictated or inserted text goes where the user was; into the new place only when that is a field; else to the
/// clipboard, and the answer says so. `single`: what the focus is for a single command or a dictation (T73.24); `None`
/// for a phrase of several commands and an inserted answer.
fn deliver(focus: &FocusMemory, text: &str, paste: bool, single: Option<target::Field>, gate: Gate) -> Result<String, String> {
    let before = focus.remembered();
    let now = focus.current();
    let (route, mut how) = match single {
        Some(field) => target::route_single(before.as_ref(), now.as_ref(), field, text),
        None => (target::route(before.as_ref(), now.as_ref()), target::Paste::No),
    };
    let lossy = || now.as_ref().is_some_and(|n| target::typing_is_lossy(&target::window_class(n.window)));
    if how == target::Paste::No && route == Route::Field && (paste || lossy()) {
        how = target::Paste::Yes;
    }
    // The kind of the place only, never what is in it.
    mic::log_line(&format!(
        "deliver {route:?}: field={:?} same={} paste={} keep={} single={single:?} class={}",
        now.as_ref().map(|n| n.edit),
        before.as_ref().zip(now.as_ref()).is_some_and(|(b, n)| b.same(n)),
        how != target::Paste::No,
        how == target::Paste::Kept,
        now.as_ref().map(|n| target::window_class(n.window)).unwrap_or_default(),
    ));
    match route {
        Route::Clipboard => {
            gate(true)?;
            copy_to_clipboard(text).map(|_| super::pipeline::msg::COPIED_PASTE.to_string())
        }
        // T73.23: into that window only, for as long as the text goes.
        Route::Field => super::stay::put(&SystemPlace, now.map_or(0, |n| n.window as u64), how, text, gate),
    }
}

/// The windows, the keyboard and the clipboard of this PC.
struct SystemPlace;

impl super::stay::Place for SystemPlace {
    fn identity(&self, handle: u64) -> super::permit::WindowId {
        winops::window_identity(handle)
    }
    fn front(&self) -> u64 {
        winops::foreground_handle()
    }
    fn type_text(&self, text: &str, gate: Gate) -> Result<(), String> {
        winops::type_text_checked(text, gate)
    }
    fn paste(&self, text: &str, keep: bool, gate: Gate) -> Result<(), String> {
        if keep {
            paste_kept(&for_paste(text), gate)
        } else {
            paste_system(&for_paste(text), gate).map(|_| ())
        }
    }
    fn copy(&self, text: &str) -> Result<(), String> {
        copy_to_clipboard(text)
    }
}

/// The gate of a text that is typed: the consent of the command that types it (T73.21).
pub(crate) fn typing_gate(command: Option<(Arc<super::screenrun::ScreenRun>, super::permit::Consent)>) -> TypingGate {
    Arc::new(move |first| command.as_ref().map_or(Ok(()), |(screen, consent)| screen.check_command(*consent, first)))
}

/// T73.21: what the names in a call stand for on this PC.
fn with_places<T>(agent: &Agent, look: impl FnOnce(&super::play::Places) -> T) -> T {
    let actions = agent.actions();
    let modes = agent.config_dir().to_path_buf();
    let action = |id: &str| actions.actions.get(id).cloned();
    let mode = |name: &str| {
        let all = super::modes::load(&modes);
        super::modes::find(&all, name).map_or_else(Vec::new, |mode| mode.apps.iter().map(|app| app.exe.clone()).collect())
    };
    look(&super::play::Places { browser: &browser, action: &action, mode: &mode })
}

/// T30.2: the list the island shows, and when it was made.
struct HeavyList {
    at: Instant,
    list: Vec<super::heavy::Heavy>,
    /// The island still shows it (a button of it was not pressed).
    shown: bool,
}

/// The island shows the list this long; "close <name>" means one of its programs for longer.
const HEAVY_SHOWN: Duration = Duration::from_secs(20);
const HEAVY_FRESH: Duration = Duration::from_secs(120);

fn fresh_heavy(list: &Mutex<Option<HeavyList>>) -> Vec<super::heavy::Heavy> {
    list.lock().unwrap().as_ref().filter(|l| l.at.elapsed() < HEAVY_FRESH).map(|l| l.list.clone()).unwrap_or_default()
}

/// 0.81.0: whenever the microphone opens, by the key or by itself for a continuation, the list of programs leaves the
/// island. The list itself is kept: "close <name>" still knows its programs.
fn clear_shown_list(list: &Mutex<Option<HeavyList>>, info: &VoiceInfo) {
    if info.state != "listening" {
        return;
    }
    if let Some(l) = list.lock().unwrap().as_mut() {
        l.shown = false;
    }
}

/// M30 (T30.1): what the meeting notes run on.
struct NoteModels {
    agent: Agent,
    service: VoiceService,
}

/// A summary of a piece of a meeting may take long on a processor.
const NOTE_TIMEOUT: Duration = Duration::from_secs(180);

impl crate::notes::Backend for NoteModels {
    fn available(&self) -> Result<(), String> {
        if is_on(&self.service.status()) { Ok(()) } else { Err(crate::notes::NOT_READY.into()) }
    }

    fn live(&self) -> bool {
        self.service.recognition_on_gpu()
    }

    fn language(&self) -> String {
        crate::tray_text::agent_language(self.agent.layout().display.language.as_deref()).to_string()
    }

    fn microphone(&self) -> Option<String> {
        self.service.microphone()
    }

    fn transcribe(&self, pcm: Vec<u8>, language: String) -> crate::notes::BoxFut<Result<String, String>> {
        let sup = self.service.supervisor().clone();
        Box::pin(async move { sup.transcribe_long(&pcm, &language).await })
    }

    fn model(&self, body: Value) -> crate::notes::BoxFut<Option<String>> {
        let sup = self.service.supervisor().clone();
        Box::pin(async move { super::assist::chat_text(&sup, &body, NOTE_TIMEOUT).await })
    }
}

fn answer(key: &'static str, name: Option<&str>, text: &str) -> super::status::Answer {
    super::status::Answer { key, args: name.map(|n| ("name".to_string(), n.to_string())).into_iter().collect(), text: text.into() }
}

const WARN_OTHERS: &str = "Recording. Tell the others that the meeting is being recorded";

/// What the island says about a note; a start by voice has its own answer (the island is busy then and shows nothing here).
fn note_notice(event: &crate::notes::Event, warned: bool) -> Option<super::status::Answer> {
    use crate::notes::{Event, StopReason};
    Some(match event {
        Event::Started if !warned => answer("voice.reply.note_first", None, WARN_OTHERS),
        Event::Started | Event::Stopped(StopReason::User) => return None,
        Event::Stopped(StopReason::TimeLimit) => answer("voice.reply.note_limit", None, "3 hours: the note stopped and is being saved"),
        Event::Stopped(StopReason::DiskFull) => answer("voice.reply.note_disk", None, "The disk is almost full: the note stopped and is being saved"),
        Event::Saved { title, summarized: true, .. } => answer("voice.reply.note_saved", Some(title), &format!("Note saved: {title}")),
        Event::Saved { title, .. } => answer("voice.reply.note_saved_plain", Some(title), &format!("Note saved without a summary: {title}")),
        Event::Empty => answer("voice.reply.note_empty", None, "Nothing was said: no note"),
        Event::Failed(_) => answer("voice.reply.note_failed", None, "The note could not be saved"),
    })
}

/// `day_brief` (13.5): the facts the agent already has, put into words by the model; the plain facts when the model fails the check.
async fn day_brief(agent: &Agent, sup: &crate::ai::supervisor::Supervisor, lang: &str) -> Result<String, String> {
    use super::brief;
    let store = agent.store();
    let (assistant, now) = (agent.assistant(), crate::assistant::Local::now());
    let lists = assistant.lists();
    let facts = brief::facts(&store.get("weather"), &store.get("mail"), &store.get("ai"), &assistant.upcoming(50), &lists, &now);
    let facts = brief::with_events(facts, &store.get("calendar"), &now, crate::auth::now_ms() as i64);
    let Some(facts) = facts else { return Ok(super::worded::brief_none()) };
    let body = brief::request_body(&facts, lang);
    let answer = super::assist::chat_text(sup, &body, brief::BRIEF_TIMEOUT).await;
    Ok(answer.and_then(|a| brief::check_brief(&facts, &a)).unwrap_or_else(|| brief::facts_in(lang, &facts, &lists)))
}

/// The Screen help package, downloaded once with the consent given in the confirmation; `download` holds the percent while
/// it comes, for the island (T29.2). The same "yes" switches Screen help on: without it the model runs without the
/// projector (T29.P2).
async fn screen_pack(agent: &Agent, service: &VoiceService, download: &Mutex<Option<u8>>) -> Result<(), String> {
    if !agent.voice_context_enabled() {
        agent.set_voice_context_enabled(true)?;
    }
    if !service.vision_installed() {
        let result = service.install_vision_with(&mut |p| *download.lock().unwrap() = Some(p)).await;
        *download.lock().unwrap() = None;
        result?;
    }
    service.apply_screen_help().await;
    Ok(())
}

/// `screen_ask` (13.3): a picture of the active window in memory, one question to the model on this PC.
async fn screen_ask(sup: &crate::ai::supervisor::Supervisor, lang: &str, question: &str) -> Result<String, String> {
    // The picture is taken after the download and the restart of the server, so that it is the window the user is looking at now.
    let data_url = tokio::task::spawn_blocking(super::screen::capture_data_url).await.map_err(|e| format!("The action did not finish: {e}"))??;
    let body = super::screen::request_body(question, lang, &data_url);
    drop(data_url);
    let answer = super::assist::chat_text(sup, &body, super::screen::ASK_TIMEOUT).await;
    answer.as_deref().and_then(super::screen::accept_answer).ok_or_else(|| super::textops::NO_ANSWER.to_string())
}

/// What a text operation made: the text to show (empty when the result replaced the selection) and the text it worked on.
struct Transformed {
    reply: String,
    source: String,
    /// The language translated into, also when none was named (T79.1).
    target: Option<String>,
}

/// How long the name of a timer waits for Aisana to be free; after that the notification alone says it.
const TIMER_WAITS: Duration = Duration::from_secs(120);
/// T80.8: a dictation may go on much longer than that, and nothing of a timer is let into it.
const DICTATION_WAITS: Duration = Duration::from_secs(3600);

/// Shows that a timer ended, and then says it (`say`) when nothing is being said, heard or done. While something is
/// dictated (`held`) it is not even shown: the dictation is not disturbed (T80.8).
fn tell_timer(held: bool, busy: impl Fn() -> bool, show: impl Fn(), say: Option<impl FnOnce()>) {
    if !held {
        show();
    }
    if !held && say.is_none() {
        return;
    }
    let free = wait_while(busy, if held { DICTATION_WAITS } else { TIMER_WAITS });
    if held {
        show();
    }
    if let Some(say) = say.filter(|_| free) {
        say();
    }
}

/// Waits until `busy` is over; `false` when it did not end within `most`.
fn wait_while(busy: impl Fn() -> bool, most: Duration) -> bool {
    let began = Instant::now();
    while busy() {
        if began.elapsed() >= most {
            return false;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    true
}

/// Where the text of an operation comes from.
enum TextSource<'a> {
    /// The selection of the focused program (UI Automation first, then `Ctrl+C`).
    Selection,
    /// A text that was said or carried over from the last answer: nothing is captured, the answer is only shown.
    Given(&'a str),
}

/// The rewritten text: of the model of this PC; where there is none ("only commands") and the smart mode is on, of
/// its big model, as the consent says.
async fn rewritten(sup: &crate::ai::supervisor::Supervisor, smart: &crate::smart::Smart, op: super::textops::Op, target: Option<&str>, lang: &str, text: &str, temperature: f64) -> Option<String> {
    if smart.on() && sup.commands_only() {
        return smart.answer(&super::textops::instruction(op, target, lang), text).await.ok();
    }
    let body = super::textops::request_body_at(op, target, lang, text, temperature);
    super::assist::chat_text(sup, &body, super::textops::TRANSFORM_TIMEOUT).await
}

/// `text_transform` (13.2): the text is taken, rewritten by the model and pasted back (or shown).
#[cfg(windows)]
async fn transform_text(sup: &crate::ai::supervisor::Supervisor, smart: &crate::smart::Smart, focus: &FocusMemory, lang: &str, op: super::textops::Op, target_lang: Option<&str>, last: Option<&str>, source: TextSource<'_>, temperature: f64, gate: TypingGate) -> Result<Transformed, String> {
    use super::clipboard::SystemClipboard;
    use super::textops;
    // T79.1: a translation with no language named is decided by the text itself; `last` was chosen before.
    let chosen = |text: &str| match (op, target_lang) {
        (textops::Op::Translate, None) => Some(textops::unnamed_target(text, lang, last)),
        _ => target_lang.map(str::to_string),
    };
    // A text that was said (T26.2) or continued (T26.3): no capture, the answer is only shown.
    if let TextSource::Given(text) = source {
        let grabbed = textops::source_text(text).ok_or_else(|| textops::SELECT_FIRST.to_string())?;
        let target = chosen(&grabbed.text);
        if let Some(codes) = textops::ask_instead(op, &grabbed.text, target.as_deref(), None, lang, last) {
            return Err(which_language(&codes));
        }
        let answer = rewritten(sup, smart, op, target.as_deref(), lang, &grabbed.text, temperature).await;
        if let Some(codes) = textops::ask_instead(op, &grabbed.text, target.as_deref(), answer.as_deref(), lang, last) {
            return Err(which_language(&codes));
        }
        return Ok(Transformed { reply: textops::finish_shown(answer.as_deref())?, source: grabbed.text, target });
    }
    // T29.1: from where the user was when the request began. UI Automation first: the clipboard stays untouched when the
    // program gives its selection that way.
    let memory = focus.clone();
    let keys_gate = gate.clone();
    let taken = tokio::task::spawn_blocking(move || {
        let before = memory.remembered();
        target::take_selection(&memory, before.as_ref(), &SystemClipboard, &GatedKeys(keys_gate.as_ref()), &std::thread::sleep).map(|g| (g, before))
    })
    .await
    .map_err(|e| format!("The action did not finish: {e}"))?;
    // T32.H.1: every step says what it did, never the text.
    let (grabbed, before) = match taken {
        Ok(taken) => taken,
        Err(e) => {
            mic::log_line(&format!("transform {}: selection failed: {e}", op.name()));
            return Err(e);
        }
    };
    mic::log_line(&format!("transform {}: selection chars={} by={}", op.name(), grabbed.text.chars().count(), if grabbed.previous.is_some() { "copy" } else { "uia" }));
    let target = chosen(&grabbed.text);
    // T79.1 p. 4: asked before the model is called, and again after it: a text that came back as it was is not pasted.
    let asked = |answer: Option<&str>| {
        textops::ask_instead(op, &grabbed.text, target.as_deref(), answer, lang, last).map(|codes| {
            super::clipboard::give_back(&SystemClipboard, &grabbed);
            which_language(&codes)
        })
    };
    if let Some(why) = asked(None) {
        return Err(why);
    }
    let answer = rewritten(sup, smart, op, target.as_deref(), lang, &grabbed.text, temperature).await;
    mic::log_line(&format!("transform {}: model answer chars={:?}", op.name(), answer.as_ref().map(|a| a.chars().count())));
    if let Some(why) = asked(answer.as_deref()) {
        return Err(why);
    }
    let source = grabbed.text.clone();
    let memory = focus.clone();
    let reply = tokio::task::spawn_blocking(move || {
        let keys = GatedKeys(gate.as_ref());
        if !op.replaces() {
            return textops::finish(&SystemClipboard, &keys, op, &grabbed, answer.as_deref(), &std::thread::sleep);
        }
        let now = memory.current();
        let route = target::route_replace(before.as_ref(), now.as_ref());
        // The kind of the places only, never what is in them: enough to see why a program was not typed into (T34.3).
        mic::log_line(&format!(
            "transform {}: route={route:?} field={:?} was={:?} same={} class={}",
            op.name(),
            now.as_ref().map(|n| n.edit),
            before.as_ref().map(|b| b.edit),
            before.as_ref().zip(now.as_ref()).is_some_and(|(b, n)| b.same(n)),
            now.as_ref().map(|n| target::window_class(n.window)).unwrap_or_default(),
        ));
        if route == Route::Clipboard {
            return textops::leave_on_clipboard(&SystemClipboard, op, &grabbed, answer.as_deref()).map(|text| textops::card(textops::HINT_COPIED, &text));
        }
        let Some(new) = answer.as_deref().and_then(|a| textops::accept_transform(op, &grabbed.text, a)) else {
            mic::log_line(&format!("transform {}: the answer of the model cannot be used", op.name()));
            super::clipboard::give_back(&SystemClipboard, &grabbed);
            return Err(textops::NO_ANSWER.to_string());
        };
        let done = textops::replace_selection(&SystemClipboard, &keys, &new, grabbed.previous.clone(), &super::uia::focused_text, &std::thread::sleep);
        mic::log_line(&format!("transform {}: paste {done:?}", op.name()));
        Ok(match done? {
            textops::Replaced::Yes => String::new(),
            textops::Replaced::No => textops::card(textops::HINT_COPIED, &new),
            textops::Replaced::Unknown => textops::card(textops::HINT_CHECK, &new),
        })
    })
    .await
    .map_err(|e| format!("The action did not finish: {e}"))??;
    Ok(Transformed { reply, source, target })
}

#[cfg(not(windows))]
async fn transform_text(_: &crate::ai::supervisor::Supervisor, _: &crate::smart::Smart, _: &FocusMemory, _: &str, _: super::textops::Op, _: Option<&str>, _: Option<&str>, _: TextSource<'_>, _: f64, _: TypingGate) -> Result<Transformed, String> {
    Err("unsupported platform".into())
}

/// T79.1 p. 4: the question "into which language?" with the languages of its buttons.
fn which_language(codes: &[&str]) -> String {
    format!("{}|{}", super::pipeline::msg::TRANSLATE_WHICH, codes.join(","))
}

/// T79.3: who answers the "Text" window: the big model when the smart mode is on, else the model of this PC.
struct TextEngine {
    smart: Arc<crate::smart::Smart>,
    sup: crate::ai::supervisor::Supervisor,
    ui_lang: String,
}

impl super::texttool::Engine for TextEngine {
    fn ask(&self, op: super::textops::Op, target: Option<String>, text: String, temperature: f64) -> super::pipeline::BoxFut<Result<String, super::texttool::Why>> {
        use super::texttool::Why;
        let (smart, sup, ui_lang) = (self.smart.clone(), self.sup.clone(), self.ui_lang.clone());
        Box::pin(async move {
            if smart.on() {
                let system = super::textops::instruction(op, target.as_deref(), &ui_lang);
                return smart.answer(&system, &text).await.map_err(Why::Failed);
            }
            if sup.commands_only() {
                return Err(Why::NoSmart);
            }
            let body = super::textops::request_body_at(op, target.as_deref(), &ui_lang, &text, temperature);
            super::assist::chat_text(&sup, &body, super::textops::TRANSFORM_TIMEOUT).await.ok_or(Why::Failed("voice.reply.didnt_get"))
        })
    }
}

/// The selection to open the "Text" window over, and where it is.
#[cfg(windows)]
fn selection_under(focus: &FocusMemory, gate: TypingGate) -> (Result<String, &'static str>, super::texttool::From) {
    use super::clipboard::SystemClipboard;
    let before = focus.remembered();
    let taken = target::take_selection(focus, before.as_ref(), &SystemClipboard, &GatedKeys(gate.as_ref()), &std::thread::sleep);
    let editable = before.as_ref().is_some_and(|spot| spot.edit != target::Edit::No);
    (super::texttool::selection(taken, &SystemClipboard), super::texttool::From { spot: before, editable })
}

/// The window of Aisana took the keyboard for the text: the one it came from is brought back.
#[cfg(windows)]
fn back_from_own(focus: &FocusMemory, spot: &target::Spot) {
    let front = target::Desk::window(focus);
    if front.is_some_and(|w| super::winops::window_identity(w as u64).pid == std::process::id()) {
        target::Desk::activate(focus, spot.window);
    }
}

#[cfg(windows)]
fn replace_text(focus: &FocusMemory, text: &str, from: &super::texttool::From, can_replace: bool) -> Result<&'static str, String> {
    use super::clipboard::SystemClipboard;
    if let Some(spot) = from.spot.as_ref().filter(|_| can_replace) {
        back_from_own(focus, spot);
        if target::route_replace(Some(spot), focus.current().as_ref()) == Route::Field {
            let gate = typing_gate(None);
            if super::textops::replace_selection(&SystemClipboard, &GatedKeys(gate.as_ref()), text, None, &super::uia::focused_text, &std::thread::sleep)? == super::textops::Replaced::Yes {
                return Ok("replaced");
            }
            return Ok("copied");
        }
    }
    copy_to_clipboard(text).map(|()| "copied")
}

#[cfg(not(windows))]
fn selection_under(_: &FocusMemory, _: TypingGate) -> (Result<String, &'static str>, super::texttool::From) {
    (Err("voice.reply.select_text"), Default::default())
}
#[cfg(not(windows))]
fn back_from_own(_: &FocusMemory, _: &target::Spot) {}
#[cfg(not(windows))]
fn replace_text(_: &FocusMemory, text: &str, _: &super::texttool::From, _: bool) -> Result<&'static str, String> {
    copy_to_clipboard(text).map(|()| "copied")
}

/// Opens the "Text" window over the selection of the program in front, which is left as it was.
async fn open_text_panel(texts: &super::texttool::Panel, focus: FocusMemory, gate: TypingGate) -> super::texttool::TextTool {
    let (taken, from) = tokio::task::spawn_blocking(move || selection_under(&focus, gate)).await.unwrap_or_else(|_| (Err("voice.reply.select_text"), Default::default()));
    texts.open(taken, from)
}

/// The temperature of "another variant": different words, same meaning.
const VARIANT_TEMPERATURE: f64 = 0.8;

type Answers = Arc<Mutex<super::followup::Memory>>;

/// A shown answer becomes the context of the next phrase; an answer that replaced the selection ends it.
fn remember(answers: &Answers, op: super::textops::Op, target: Option<&str>, ui_lang: &str, done: &Transformed) {
    let mut memory = answers.lock().unwrap();
    if let Some(named) = target.filter(|_| op == super::textops::Op::Translate) {
        memory.translated_into(named);
    }
    if done.reply.is_empty() || done.reply == super::pipeline::msg::COPIED_PASTE || super::textops::decode_card(&done.reply).is_some() {
        memory.clear();
    } else {
        let answer = super::followup::Answer {
            tool: "text_transform",
            op,
            lang: done.target.clone(),
            source_text: done.source.clone(),
            result: done.reply.clone(),
            ui_lang: ui_lang.to_string(),
        };
        memory.set(answer, Instant::now());
    }
}

/// `text_transform` of a call: a rewrite right after an answer continues that answer (T26.3).
async fn run_transform(
    sup: &crate::ai::supervisor::Supervisor,
    smart: &crate::smart::Smart,
    focus: &FocusMemory,
    answers: &Answers,
    lang: &str,
    op: super::textops::Op,
    target: Option<&str>,
    said: Option<&str>,
    chosen_before: Option<String>,
    gate: TypingGate,
) -> Result<String, String> {
    // "Translate the selected text" names no language: it means the selection, not the answer shown.
    let unnamed = op == super::textops::Op::Translate && target.is_none();
    let carried = if said.is_none() && !unnamed { answers.lock().unwrap().fresh(Instant::now()).and_then(|a| super::followup::continued_text(a, op)) } else { None };
    let given = said.map(str::to_string).or(carried);
    let source = given.as_deref().map_or(TextSource::Selection, TextSource::Given);
    let last = answers.lock().unwrap().last_translation().map(str::to_string).or(chosen_before);
    let done = transform_text(sup, smart, focus, lang, op, target, last.as_deref(), source, 0.2, gate).await.inspect_err(|why| {
        // The answer to "into which language?" is about the selection: an answer shown before must not be taken for it.
        if given.is_none() && why.starts_with(super::pipeline::msg::TRANSLATE_WHICH) {
            answers.lock().unwrap().clear();
        }
    })?;
    remember(answers, op, target, lang, &done);
    Ok(done.reply)
}

/// T33.1b: "speak faster / slower" and "change the voice": the setting, and what to say about it.
fn change_reply_voice(service: &VoiceService, lang: &str, change: super::tools::VoiceChange) -> Result<String, String> {
    use super::speak::{MAX_SPEED, MIN_SPEED, SPEED_STEP};
    use super::tools::VoiceChange;
    let reply = |key: &'static str, args: &[(&str, String)], text: String| {
        super::status::encode(&super::status::Answer { key, args: args.iter().map(|(k, v)| (k.to_string(), v.clone())).collect(), text })
    };
    if change == VoiceChange::Another {
        // T33.1: a neural voice reads this language: the next downloaded one of it.
        if let Some((piper, now)) = super::piper_host::current().and_then(|p| p.voice_for(lang).map(|id| (p, id))) {
            // T68.2: the voice of Aisana has five timbres: the next one.
            if let Some((_, timbre)) = now.strip_prefix("aisana:").and_then(|rest| rest.split_once(':')) {
                let all = super::tts_ort::TIMBRES;
                let next = all[(all.iter().position(|t| *t == timbre).unwrap_or(0) + 1) % all.len()];
                service.set_reply_timbre(next)?;
                return Ok(reply("voice.reply.voice_changed", &[], "I will speak with another voice".into()));
            }
            let there: Vec<String> = piper.voices().into_iter().filter(|v| v.lang == lang && piper.installed(&v.id)).map(|v| v.id).collect();
            let next = there.iter().position(|id| *id == now).map(|i| there[(i + 1) % there.len()].clone()).filter(|id| *id != now);
            return Ok(match next {
                Some(id) => {
                    service.set_reply_voice(lang, &id);
                    reply("voice.reply.voice_changed", &[], "I will speak with another voice".into())
                }
                None => reply("voice.reply.one_voice_neural", &[], "Only one voice of this language is downloaded. Add one: Settings → Voice".into()),
            });
        }
        if super::speak::voices_of(lang) < 2 {
            return Ok(reply("voice.reply.one_voice", &[], "Windows has one voice for this language. Add one: Settings → Time & language → Speech".into()));
        }
        service.next_speech_voice();
        return Ok(reply("voice.reply.voice_changed", &[], "I will speak with another voice".into()));
    }
    let now = service.speech_style().speed;
    let wanted = if change == VoiceChange::Faster { (now + SPEED_STEP).min(MAX_SPEED) } else { now.saturating_sub(SPEED_STEP).max(MIN_SPEED) };
    if wanted == now {
        let (key, text) = if change == VoiceChange::Faster { ("voice.reply.speed_max", "This is as fast as I speak") } else { ("voice.reply.speed_min", "This is as slow as I speak") };
        return Ok(reply(key, &[], text.into()));
    }
    service.set(crate::ai::service::VoiceSetArgs { speech_percent: Some(wanted), ..Default::default() })?;
    Ok(reply("voice.reply.speed", &[("percent", wanted.to_string())], format!("Speech speed {wanted}%")))
}

/// What to do with the answer that was just shown (T26.3), for a phrase ("insert it") and for the buttons of the PC window.
/// T54.6: the double Ctrl on or off, and the held chords (which one, modifiers, key).
#[cfg(windows)]
type HookWatch = (bool, bool, Vec<(super::winkeys::Held, (u32, u32))>);

/// T54.1: the commands that only the model can answer: a free question, a question about the screen, a rewrite of a
/// text and its continuations "another variant" and "in another language". Copy, insert and read aloud need no model.
pub fn needs_model(call: &ToolCall) -> bool {
    use super::followup::Kind;
    matches!(call, ToolCall::Ask { .. } | ToolCall::ScreenAsk { .. } | ToolCall::TextTransform { .. } | ToolCall::ReplyAction { kind: Kind::Again | Kind::Lang(_) } | ToolCall::DictationTranslate { to: Some(_) } | ToolCall::ScreenTask { goal: Some(_), .. })
}

async fn reply_action(sup: &crate::ai::supervisor::Supervisor, smart: &crate::smart::Smart, focus: &FocusMemory, answers: &Answers, kind: &super::followup::Kind, style: super::speak::Style, gate: TypingGate) -> Result<String, String> {
    use super::followup::Kind;
    use super::textops;
    let Some(answer) = answers.lock().unwrap().fresh(Instant::now()).cloned() else {
        return Err(textops::NO_CONTEXT.to_string());
    };
    let blocking = |e: tokio::task::JoinError| format!("The action did not finish: {e}");
    match kind {
        Kind::Copy => {
            let text = answer.result;
            tokio::task::spawn_blocking(move || copy_to_clipboard(&text)).await.map_err(blocking)??;
            Ok(String::new())
        }
        Kind::Insert => {
            let (text, focus) = (answer.result, focus.clone());
            tokio::task::spawn_blocking(move || deliver(&focus, &text, true, None, gate.as_ref())).await.map_err(blocking)?
        }
        Kind::Speak => {
            let (text, hint) = (answer.result, answer.ui_lang);
            tokio::task::spawn_blocking(move || super::speak::speak(&text, &hint, style)).await.map_err(blocking)??;
            Ok(String::new())
        }
        Kind::Again => {
            let done = transform_text(sup, smart, focus, &answer.ui_lang, answer.op, answer.lang.as_deref(), None, TextSource::Given(&answer.source_text), VARIANT_TEMPERATURE, gate).await?;
            remember(answers, answer.op, answer.lang.as_deref(), &answer.ui_lang, &done);
            Ok(done.reply)
        }
        Kind::Lang(code) => {
            let from = super::followup::continued_text(&answer, textops::Op::Translate).unwrap_or_else(|| answer.result.clone());
            let done = transform_text(sup, smart, focus, &answer.ui_lang, textops::Op::Translate, Some(code), None, TextSource::Given(&from), 0.2, gate).await?;
            remember(answers, textops::Op::Translate, Some(code), &answer.ui_lang, &done);
            Ok(done.reply)
        }
    }
}

#[cfg(windows)]
fn copy_to_clipboard(text: &str) -> Result<(), String> {
    use super::clipboard::{Clipboard, SystemClipboard};
    SystemClipboard.set(text)
}

#[cfg(not(windows))]
fn copy_to_clipboard(_: &str) -> Result<(), String> {
    Err("unsupported platform".into())
}
/// The value of the variable `voice.goto`: the page and a counter, so going to the same page twice is a new value.
/// The phones watch the variable and navigate (they never send the page back).
pub fn goto_value(page_id: &str, seq: u64) -> String {
    format!("{page_id}#{seq}")
}

/// True when a spoken word alone must not run this action: it ends the session or throws files away (itself or one of the
/// steps of a sequence). A misheard phrase must not switch the PC off.
fn ends_work(id: &str, actions: &ActionsFile, depth: u8) -> bool {
    use crate::model::{Action, SequenceStep, SystemOp};
    match actions.actions.get(id) {
        Some(Action::System { op, .. }) => matches!(op, SystemOp::Shutdown | SystemOp::Restart | SystemOp::Signout | SystemOp::Hibernate | SystemOp::Sleep | SystemOp::EmptyRecycleBin),
        Some(Action::Sequence { steps, .. }) if depth < 4 => steps.iter().any(|s| matches!(s, SequenceStep::Run { action_id } if ends_work(action_id, actions, depth + 1))),
        _ => false,
    }
}

/// T35.10: what is dangerous in an action (itself or one of the steps of a sequence).
fn dangers_of(id: &str, actions: &ActionsFile, depth: u8) -> Vec<super::guard::Danger> {
    use super::guard::Danger;
    use crate::model::{Action, SequenceStep, SystemOp};
    match actions.actions.get(id) {
        Some(Action::System { op, .. }) => match op {
            SystemOp::Lock => vec![Danger::Lock],
            SystemOp::Sleep | SystemOp::Hibernate => vec![Danger::Sleep],
            SystemOp::Shutdown => vec![Danger::Shutdown],
            SystemOp::Restart => vec![Danger::Restart],
            SystemOp::Signout => vec![Danger::SignOut],
            _ => Vec::new(),
        },
        Some(Action::NotesRecord { .. }) => vec![Danger::Note],
        Some(Action::Sequence { steps, .. }) if depth < 4 => steps.iter().filter_map(|s| match s { SequenceStep::Run { action_id } => Some(dangers_of(action_id, actions, depth + 1)), _ => None }).flatten().collect(),
        _ => Vec::new(),
    }
}

/// T35.10: the action whose keys show the desktop (Win+D, else Win+M).
fn show_desktop(actions: &ActionsFile) -> Option<String> {
    use crate::model::Action;
    ["d", "m"].iter().find_map(|key| actions.actions.iter().find(|(_, a)| matches!(a, Action::Hotkey { keys, .. } if keys.len() == 2 && keys[0].eq_ignore_ascii_case("win") && keys[1].eq_ignore_ascii_case(key))).map(|(id, _)| id.clone()))
}

/// What exists on this PC now (DATA_MODEL.md 12.5): the lists the tools check names against.
pub fn build_context(lang: &str, actions: &ActionsFile, layout: &LayoutFile, installed: &[InstalledApp]) -> Context {
    let mut buttons = Vec::new();
    let mut confirm_actions = Vec::new();
    for page in &layout.pages {
        for item in &page.items {
            if let LayoutItem::Button(b) = item {
                let Some(action_id) = &b.action_id else { continue };
                if let Some(label) = b.label.as_ref().filter(|l| !l.trim().is_empty()) {
                    buttons.push(ButtonRef { label: label.clone(), action_id: action_id.clone() });
                }
                if b.confirm == Some(true) && !confirm_actions.contains(action_id) {
                    confirm_actions.push(action_id.clone());
                }
            }
        }
    }
    // T29.A: shutting down and the like ask "yes" by voice also when the key itself is not marked.
    for id in actions.actions.keys() {
        if !confirm_actions.contains(id) && ends_work(id, actions, 0) {
            confirm_actions.push(id.clone());
        }
    }
    Context {
        vision_ready: false,
        vision_off: false,
        ha: vec![],
        no_reply: false,
        heavy: vec![],
        memory: Vec::new(),
        weather_place: None,
        guide_running: false,
        guide_recording: false,
        chat_waits: false, pick_waits: false, timers: Vec::new(),
        smart_coming: false,
        smart_left: 0,
        smart: false,
        smart_task: None,
        smart_question: None,
        smart_offer: false,
        schedule_waits: false,
        reminder_asks: false,
        folder_front: false,
        show_recording: false,
        speech_interrupted: false,
        lyrics_open: false,
        full_pages: layout.pages.iter().filter(|p| super::addbutton::free_cell(p, i32::from(layout.grid.cols), i32::from(layout.grid.rows)).is_none()).map(|p| p.id.clone()).collect(),
        current_page: None,
        guarded: actions.actions.keys().flat_map(|id| dangers_of(id, actions, 0).into_iter().map(move |d| (id.clone(), d))).collect(),
        show_desktop: show_desktop(actions),
        without: None,
        lists: Vec::new(),
        last_done: None,
        lang: lang.to_string(),
        ui_lang: lang.to_string(),
        actions: actions.actions.iter().map(|(id, a)| ActionRef { id: id.clone(), name: a.name().to_string() }).collect(),
        buttons,
        apps: crate::installed::one_per_name(installed).into_iter().take(crate::installed::MAX_APPS).map(|a| AppRef { name: a.name.clone(), program: a.voice_target().to_string() }).collect(),
        pages: layout.pages.iter().filter(|p| p.popup != Some(true)).map(|p| PageRef { id: p.id.clone(), name: p.name.clone() }).collect(),
        confirm_actions,
    }
}

/// The phrase table of a language (embedded; English when the language has none).
/// One line of `voice_commands` (PROTOCOL §9). `group` is the name of the tool: the window sorts the tools into the
/// groups of "What I can do".
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct CommandSample {
    pub text: String,
    pub group: String,
    /// `fast`: without the model; `ai`: the model does the work (DESIGN §10.5).
    pub path: &'static str,
}

/// The tools that carry the `ai` badge in "What I can do" (`voiceCommandsData.ts`).
const AI_TOOLS: [&str; 11] = ["ask", "day_brief", "find_on_screen", "guide", "guide_record", "memory_add", "memory_remove", "reply_action", "screen_ask", "text_transform", "ui_act"];

/// A program name that every table's `{app}` slot takes, for checking a phrase with the slot.
const APP_PROBE: &str = "notepad";

fn command_samples(table: &Table, query: Option<&str>) -> Vec<CommandSample> {
    let query = query.unwrap_or_default().trim().to_lowercase();
    table
        .examples()
        // A phrase with `{app}` is checked with a program in its place; the window shows the slot, not a name (T60.F).
        .filter(|(tool, text)| text.to_lowercase().contains(&query) && matches!(table.matches(&text.replace(super::matcher::APP_SLOT, APP_PROBE)), super::matcher::Match::Hit(ref i) if i.tool == *tool))
        .map(|(tool, text)| CommandSample { text: text.to_string(), group: tool.to_string(), path: if AI_TOOLS.contains(&tool) { "ai" } else { "fast" } })
        .collect()
}

#[cfg(test)]
mod command_sample_tests {
    use super::*;

    #[test]
    fn every_command_has_a_phrase_that_the_table_understands_and_a_path() {
        let table = Table::parse(table_text("ru")).unwrap();
        let all = command_samples(&table, None);
        assert!(all.len() > 50, "{}", all.len());
        assert!(all.iter().any(|c| c.path == "ai") && all.iter().any(|c| c.path == "fast"));
        let found = command_samples(&table, Some(" БЛЮТУЗ "));
        assert!(!found.is_empty() && found.iter().all(|c| c.text.to_lowercase().contains("блютуз")), "{found:?}");
    }

    #[test]
    fn a_command_with_a_program_keeps_the_app_slot_and_no_sample_name() {
        for lang in ["ru", "en"] {
            let table = Table::parse(table_text(lang)).unwrap();
            let all = command_samples(&table, None);
            let volume: Vec<_> = all.iter().filter(|c| c.group == "app_volume").collect();
            assert!(!volume.is_empty() && volume.iter().all(|c| c.text.contains("{app}")), "{lang}: {volume:?}");
            assert!(all.iter().all(|c| !c.text.to_lowercase().contains("калькулятор") || c.group == "open_system"), "{lang}");
        }
        let ru = Table::parse(table_text("ru")).unwrap();
        let found = command_samples(&ru, Some("громче в"));
        assert!(found.iter().any(|c| c.text == "громче в {app}"), "{found:?}");
    }
}

pub fn table_text(lang: &str) -> &'static str {
    match lang {
        "ru" => include_str!("../../../../shared/voice/ru.json"),
        "zh" => include_str!("../../../../shared/voice/zh.json"),
        "hi" => include_str!("../../../../shared/voice/hi.json"),
        "es" => include_str!("../../../../shared/voice/es.json"),
        "ar" => include_str!("../../../../shared/voice/ar.json"),
        "fr" => include_str!("../../../../shared/voice/fr.json"),
        "pt" => include_str!("../../../../shared/voice/pt.json"),
        "de" => include_str!("../../../../shared/voice/de.json"),
        "ja" => include_str!("../../../../shared/voice/ja.json"),
        "kk" => include_str!("../../../../shared/voice/kk.json"),
        _ => include_str!("../../../../shared/voice/en.json"),
    }
}

/// Whether voice control is on for this PC: the models are there (the servers start with the first request). A server
/// that failed does not turn it off (T28.2): the hotkey still answers, the island says why, and the recognition and the
/// phrase tables work without the model.
pub fn is_on(status: &VoiceStatus) -> bool {
    matches!(status.state, VoiceState::Ready | VoiceState::Loading) || status.reason.is_some()
}

// ---- The glue ---------------------------------------------------------------------------------------------------

pub type PillHook = Arc<dyn Fn(PillCmd) + Send + Sync>;
/// Opens the settings window at a target (`keys:catalog:<id>`).
pub type SettingsHook = Arc<dyn Fn(&str) + Send + Sync>;

struct Inner {
    handle: tokio::runtime::Handle,
    /// "Dictate" waits for the next phrase until this moment.
    dictate_until: Arc<Mutex<Option<Instant>>>,
    /// T26.3: the answer that can be continued for 30 s (memory only).
    answers: Answers,
    /// T44.2: the last request that was done, for "save this as a button" (memory only).
    last_done: Mutex<Option<super::savebutton::Saved>>,
    /// T26.7: hint chips of the island that opened by voice (empty when the setting is off).
    chips: Arc<Mutex<Vec<Value>>>,
    /// The slow path: durations of the last calls, and when the running one started.
    slow: Arc<Mutex<super::slowpath::Tracker>>,
    slow_since: Arc<Mutex<Option<Instant>>>,
    /// T78.1: the timers, kept on the disk.
    timers: Arc<super::timers::Timers>,
    /// M52: alarms (kept on the disk) and the stopwatch.
    alarms: Arc<super::extra::Alarms>,
    stopwatch: Arc<super::extra::Stopwatch>,
    goto_seq: Arc<AtomicU64>,
    agent: Agent,
    service: VoiceService,
    pill: PillHook,
    driver: OnceLock<Driver>,
    tables: Mutex<HashMap<String, Arc<Table>>>,
    /// T47.1: the prompt of the recognition, until what it is made of changes.
    stt_prompt: Mutex<super::sttprompt::Cache>,
    installed: Mutex<Vec<InstalledApp>>,
    sink_on: AtomicBool,
    /// The voice package was being downloaded at the last change of status (T37.1).
    downloading: AtomicBool,
    tracker: Mutex<Tracker>,
    /// Dictation (DATA_MODEL.md 13.1): the settings and whether the running request is a dictation.
    dictation: Mutex<DictationSettings>,
    /// T62.5: the translation of the running dictation did not come: said once, after the text is in.
    translate_missed: Arc<AtomicBool>,
    dictation_request: AtomicBool,
    /// T62.F: the running dictation was started by the trigger with translation (a double Shift or its chord).
    dictation_translate: AtomicBool,
    /// The chord of the dictation with translation that is registered now.
    translate_chord: Mutex<Option<hotkey::Chord>>,
    /// T48.3b: the request that began with the wake word, and how many bytes of its sound are from before the recording.
    /// The third value: the name has to be found in the text, else the request is dropped (the setting `name_check`).
    named: Mutex<Option<(String, usize, bool)>>,
    /// T70.10: the detection whose sound the recording that opens next takes over.
    woken: Mutex<Option<Woken>>,
    /// T70.12: the request of a weak form of the name that runs: nothing shows or sounds until it is a command.
    hush: Arc<Mutex<Option<String>>>,
    /// T70.10: stops the recording that reads the stream of the wake word.
    wake_rec: Mutex<Option<Arc<AtomicBool>>>,
    /// The chord of dictation that is registered now.
    dictation_chord: Mutex<Option<hotkey::Chord>>,
    #[cfg(windows)]
    ctrl_hook: Mutex<Option<super::winkeys::CtrlHook>>,
    /// T54.6: what the hook watches now: the double Ctrl, and the held chords with their modifiers and key.
    #[cfg(windows)]
    hook_watch: Mutex<Option<HookWatch>>,
    #[cfg(windows)]
    hotkeys: Mutex<Option<hotkey::Hotkeys>>,
    #[cfg(windows)]
    mic: Mutex<Option<mic::Mic>>,
    /// The last info of a request, to repeat it with a new level.
    last: Arc<Mutex<Option<VoiceInfo>>>,
    /// T43.2: continuations in a row so far.
    follow_turns: std::sync::atomic::AtomicU32,
    /// Counts the changes of the state; the watchdog fires if the count did not move.
    changes: Arc<AtomicU64>,
    /// T73.25: how many conversations the user has ended; the island forgets its answer when this moves.
    dismissals: AtomicU64,
    /// T80.9: the card whose line the island has closed.
    smart_over: Mutex<String>,
    /// T80.9: the mouse is over the card of a smart task that ended: Esc is for it.
    smart_under_pointer: AtomicBool,
    /// T78.10: the request that did its work without an answer: it is done as it goes, not given up.
    quiet_done: Arc<Mutex<Option<String>>>,
    /// M27: the screen help (find, press, guide), once the application has given it a window to highlight in.
    screen: OnceLock<Arc<super::screenrun::ScreenRun>>,
    /// T73.13: the card whose "continue" was pressed, until its task is taken.
    /// "Check voice" is running (T28.3).
    checking: AtomicBool,
    /// M47 (T47.2): the voice training that is running.
    training: Arc<Mutex<Option<Training>>>,
    /// M48 (T48.4): the face "Ring", what was sent of it and where the window hears of it.
    face: Mutex<FaceRun>,
    face_hook: Mutex<Option<FaceHook>>,
    /// The level of the microphone of the request that listens (bits of an `f32`).
    mic_level: Arc<AtomicU32>,
    /// A new level of the microphone: the face does not wait for its clock.
    level_ready: Arc<tokio::sync::Notify>,
    /// The level of the speech of Aisana (the output of the PC), only read while it speaks.
    speech_meter: OnceLock<crate::audio::PeakMeter>,
    /// T29.1: the window and the element that had the focus when the request began.
    focus: FocusMemory,
    /// T29.2: the percent of the Screen help package while it is downloaded for a question.
    download: Arc<Mutex<Option<u8>>>,
    /// T29.3: turns other sounds down while the PC records.
    ducker: super::duck::Ducker,
    /// T29.4: the orb of a dictation.
    orb: Arc<Mutex<super::orb::Orb>>,
    /// T29.8: the request whose answer was spoken, and whether this request cut a spoken answer short.
    spoken: Mutex<Option<String>>,
    interrupted: AtomicBool,
    /// M51 (DATA_MODEL.md 12.4b): the language the phrase of this request was understood in (one of the languages of
    /// speech); `None` before the first one.
    speech_lang: Arc<Mutex<Option<String>>>,
    /// T70.11a: the request whose sound, heard in passing, was already a whole command: its language and its words.
    fired: Arc<Mutex<Option<(String, String, String)>>>,
    /// M51: the request on its way for the phrase journal, and the last phrases that nothing understood.
    phrases: Arc<super::phrases::Session>,
    /// T71.3s: the cards of the Talk screen.
    tasks: super::tasks::Tasks,
    /// T72.7: where the words of a `draft` listening go (the event `voice_draft`).
    draft_notify: Mutex<Option<DraftHook>>,
    /// T29.6: the page the voice went to last, for when no phone has said which page it shows.
    current_page: Arc<Mutex<Option<String>>>,
    /// T30.2: the last answer to "what uses the memory".
    heavy: Arc<Mutex<Option<HeavyList>>>,
    /// T75.3: the question about a schedule that waits for its answer.
    schedule_asked: schedule_talk::Waiting,
    /// T80: the smart mode; off until the user switches it on.
    smart: Arc<crate::smart::Smart>,
    /// T79.3: the "Text" window of the island.
    texts: Arc<super::texttool::Panel>,
    /// T30.4: the focus timer of a work mode.
    focus_timer: Arc<super::modes::FocusTimer>,
    /// T29.6: shows the settings window on a catalog key; the application gives it.
    settings: OnceLock<SettingsHook>,
    /// T32.1: the wake word.
    wake: Wake,
    /// T33.1: the neural voices of the answers.
    piper: Arc<super::piper_host::Piper>,
}

#[derive(Clone)]
pub struct Host {
    inner: Arc<Inner>,
}

impl Host {
    /// T38.4: what the main hotkey does, for the checks of a test copy: a script never presses keys on the desktop.
    pub fn press(&self) {
        self.inner.pressed(Pressed::Main);
    }

    /// While the model or the recognition is being loaded: the seconds that are probably left.
    pub fn loading_eta_sec(&self) -> Option<u32> {
        self.inner.service.supervisor().loading_eta_sec()
    }

    pub fn new(handle: tokio::runtime::Handle, agent: Agent, service: VoiceService, pill: PillHook) -> Host {
        if !cfg!(test) {
            mic::scrub_old_log();
        }
        let dictation = DictationSettings::load(agent.config_dir());
        let config_dir = agent.config_dir().to_path_buf();
        let (root, manifest, downloader) = service.package();
        let exe = std::env::current_exe().unwrap_or_else(|_| "aisana-agent.exe".into());
        // T33.1: the neural voice of the answers, with the same files list and downloader.
        let settings = service.clone();
        let piper = Arc::new(super::piper_host::Piper::new(super::piper_host::Dirs::of(&root), manifest.clone(), downloader.clone(), Box::new(move || settings.reply_settings())));
        if !cfg!(test) {
            super::piper_host::set_current(Some(piper.clone()));
        }
        let smart = {
            let agent = agent.clone();
            crate::smart::Smart::new(&config_dir, Box::new(move || agent.smart_config()))
        };
        let wake = Wake::new(handle.clone(), WakeDeps { config_dir: config_dir.clone(), root, manifest, downloader, exe, only_one: Some(super::wake_host::ONE_LISTENER) });
        let inner = Arc::new(Inner {
            handle: handle.clone(),
            dictate_until: Arc::new(Mutex::new(None)),
            answers: Arc::new(Mutex::new(Default::default())),
            last_done: Mutex::new(None),
            chips:Arc::new(Mutex::new(Vec::new())),
            slow: Arc::new(Mutex::new(super::slowpath::Tracker::load(&config_dir))),
            slow_since: Arc::new(Mutex::new(None)),
            timers: Arc::new(super::timers::Timers::load(&config_dir)),
            alarms: Arc::new(super::extra::Alarms::load(&config_dir)),
            stopwatch: Arc::default(),
            goto_seq: Arc::new(AtomicU64::new(0)),
            agent,
            service,
            pill,
            driver: OnceLock::new(),
            tables: Mutex::new(HashMap::new()),
            stt_prompt: Mutex::new(Default::default()),
            installed: Mutex::new(Vec::new()),
            sink_on: AtomicBool::new(false),
            downloading: AtomicBool::new(false),
            tracker: Mutex::new(Tracker::default()),
            dictation: Mutex::new(dictation),
            translate_missed: Arc::default(),
            dictation_request: AtomicBool::new(false),
            dictation_translate: AtomicBool::new(false),
            translate_chord: Mutex::new(None),
            named: Mutex::new(None),
            woken: Mutex::new(None),
            hush: Arc::default(),
            wake_rec: Mutex::new(None),
            dictation_chord: Mutex::new(None),
            #[cfg(windows)]
            ctrl_hook: Mutex::new(None),
            #[cfg(windows)]
            hook_watch: Mutex::new(None),
            #[cfg(windows)]
            hotkeys: Mutex::new(None),
            #[cfg(windows)]
            mic: Mutex::new(None),
            last: Arc::new(Mutex::new(None)),
            follow_turns: Default::default(),
            changes: Arc::new(AtomicU64::new(0)),
            dismissals: AtomicU64::new(0),
            smart_over: Default::default(),
            smart_under_pointer: AtomicBool::new(false),
            quiet_done: Arc::default(),
            screen: OnceLock::new(),
            checking: AtomicBool::new(false),
            training: Arc::default(),
            face: Mutex::new(FaceRun::new(Instant::now())),
            face_hook: Mutex::new(None),
            mic_level: Arc::default(),
            level_ready: Arc::default(),
            speech_meter: OnceLock::new(),
            focus: FocusMemory::default(),
            download: Arc::default(),
            ducker: super::duck::Ducker::start(&config_dir),
            orb: Arc::default(),
            spoken: Mutex::new(None),
            interrupted: AtomicBool::new(false),
            speech_lang: Arc::new(Mutex::new(None)),
            fired: Arc::default(),
            phrases: Arc::default(),
            tasks: Default::default(),
            draft_notify: Mutex::new(None),
            current_page: Arc::default(),
            heavy: Arc::default(),
            schedule_asked: Arc::default(),
            smart,
            texts: Default::default(),
            focus_timer: Arc::default(),
            settings: OnceLock::new(),
            wake,
            piper,
        });
        let driver = Driver::new(handle.clone(), inner.clone());
        let _ = inner.driver.set(driver);
        let host = Host { inner };
        host.start_wake();
        // M56: a speaker of languages of both recognitions has `stt-kkru` in the memory from the start.
        host.inner.service.supervisor().keep_first_recognition();
        // T70.4: the neural voice leaves the memory by the same setting as the model.
        let weak = Arc::downgrade(&host.inner);
        host.inner.handle.spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(5)).await;
                let Some(inner) = weak.upgrade() else { return };
                let after = inner.service.settings().unload_after_ms().min(crate::ai::supervisor::IDLE_MS);
                inner.piper.unload_if_idle(Duration::from_millis(after));
            }
        });
        // M48 (T48.4): the face follows the request 20 times a second (and at once with every change of it, and with every
        // level of the microphone).
        let weak = Arc::downgrade(&host.inner);
        let level_ready = host.inner.level_ready.clone();
        handle.spawn(async move {
            loop {
                tokio::select! {
                    () = tokio::time::sleep(face::WINDOW_EVERY) => {}
                    () = level_ready.notified() => {}
                }
                let Some(inner) = weak.upgrade() else { break };
                inner.face_step(None);
            }
        });
        // M30 (T30.1): the meeting notes use the same recognition and model; what happens to them is said on the island.
        let notes = host.inner.agent.notes();
        notes.set_backend(Arc::new(NoteModels { agent: host.inner.agent.clone(), service: host.inner.service.clone() }));
        let weak = Arc::downgrade(&host.inner);
        notes.listen(Arc::new(move |event| {
            let Some(inner) = weak.upgrade() else { return };
            let warned = inner.agent.config().notes.is_some_and(|n| n.warned);
            if let Some(answer) = note_notice(&event, warned) {
                inner.plate(&super::status::encode(&answer), false, if warned { 6 } else { 12 });
            }
        }));
        // The list of programs takes a moment to read: not on the first request.
        let weak = Arc::downgrade(&host.inner);
        handle.spawn_blocking(move || {
            let mut apps = crate::installed::list_installed_apps();
            for (name, path) in [("Calculator", r"C:\Windows\System32\calc.exe"), ("Notepad", r"C:\Windows\System32\notepad.exe")] {
                if std::path::Path::new(path).is_file() && !apps.iter().any(|a| a.name.eq_ignore_ascii_case(name)) {
                    apps.push(InstalledApp { name: name.into(), program: path.into(), args: vec![], cwd: None, icon: None });
                }
            }
            if let Some(inner) = weak.upgrade() {
                *inner.installed.lock().unwrap() = apps;
            }
        });
        // M75: schedules and events.
        schedules::start(&host.inner);
        // Reminders (13.4): what is due is announced every 20 s; what was missed while the PC was off, once at the start.
        let weak = Arc::downgrade(&host.inner);
        handle.spawn(async move {
            let mut on_start = true;
            loop {
                let Some(inner) = weak.upgrade() else { break };
                let due = inner.agent.assistant().take_due(&crate::assistant::Local::now());
                if let Some((title, body)) = crate::assistant::due_notice(&due, on_start) {
                    inner.remind_plate(&body);
                    inner.agent.push_notification(crate::proto::NotifyReq { title, body: Some(body), level: Some(crate::model::NotifLevel::Info), source: Some("reminder".into()) });
                }
                on_start = false;
                drop(inner);
                tokio::time::sleep(Duration::from_secs(20)).await;
            }
        });
        // "The model is loading" reaches the pipeline from the supervisor.
        let weak = Arc::downgrade(&host.inner);
        let mut rx = host.inner.service.supervisor().subscribe();
        handle.spawn(async move {
            while rx.changed().await.is_ok() {
                let loading = *rx.borrow_and_update() == SupState::Loading;
                let Some(inner) = weak.upgrade() else { break };
                if loading {
                    inner.driver().handle_event(Event::ModelLoading);
                }
            }
        });
        // T78.10: a typed request and a guide need Esc also while voice control is off and no chord of its own is registered.
        #[cfg(all(windows, not(test)))]
        if let Err(e) = host.hotkeys() {
            tracing::warn!("the thread of the hotkeys: {e}");
        }
        host
    }

    /// T37.1: right after a download the helpers start once and the model answers once, in the background. The first
    /// start of a new package takes up to a minute (the video card compiles its programs); it should not be the first
    /// phrase of the user. The helpers leave the memory by the usual setting.
    fn prepare(&self) {
        let inner = self.inner.clone();
        self.inner.handle.spawn(async move {
            let (lang, (_, ctx)) = (inner.language(), Ports::env(&*inner));
            let sup = inner.service.supervisor().clone();
            if sup.ensure_started().await.is_ok() {
                super::llm::ask(&sup, lang, "what time is it", &ctx).await;
            }
        });
    }

    /// Every change of the status of voice control: connects or disconnects the phones and the hotkey, sets `voice.ready`.
    pub fn on_status(&self, status: &VoiceStatus) {
        let inner = &self.inner;
        let on = is_on(status);
        if status.state == VoiceState::Downloading {
            inner.downloading.store(true, Ordering::SeqCst);
        } else if inner.downloading.swap(false, Ordering::SeqCst) && status.state == VoiceState::Ready {
            self.prepare();
        }
        if inner.sink_on.swap(on, Ordering::SeqCst) != on {
            let sink: Option<Arc<dyn super::PhoneSink>> = on.then(|| Arc::new(inner.driver().clone()) as Arc<dyn super::PhoneSink>);
            inner.agent.voice().set_sink(sink);
            inner.agent.store().update_vars(|vars| {
                vars.insert("voice.ready".to_string(), VarValue::Bool(on));
            });
            if !on {
                inner.driver().handle_event(Event::Cancel);
            }
        }
        self.register_hotkey(on.then_some(status.hotkey.as_slice()));
        self.register_dictation(on);
    }

    /// The settings of dictation as they are now.
    pub fn dictation_settings(&self) -> DictationSettings {
        self.inner.dictation.lock().unwrap().clone()
    }

    /// Saves new settings of dictation and applies them (the trigger is registered or removed at once).
    pub fn set_dictation_settings(&self, mut settings: DictationSettings) -> Result<(), String> {
        settings.dictionary = dictation::normalize_dictionary(&settings.dictionary);
        if let Some(keys) = settings.trigger.chord_keys() {
            hotkey::parse_chord(keys)?;
        }
        settings.save(self.inner.agent.config_dir())?;
        *self.inner.dictation.lock().unwrap() = settings;
        self.register_dictation(is_on(&self.inner.service.status()));
        Ok(())
    }

    /// T62.F: the setting of the trigger with translation changed: the hook and the chord follow at once.
    pub fn apply_translate_hotkey(&self) {
        self.register_dictation(is_on(&self.inner.service.status()));
    }

    /// The trigger of dictation: the keyboard hook of the double Ctrl, or a chord, only while voice control is on.
    #[cfg(windows)]
    fn register_dictation(&self, on: bool) {
        let inner = &self.inner;
        let trigger = inner.dictation.lock().unwrap().trigger.clone();
        {
            use super::hold::HoldWatch;
            use super::winkeys::Held;
            // T54.6: the hook also watches the chords that are held: the voice hotkey with "Hold", the chord of a
            // dictation of `Hold`. It is started again when what it watches changes.
            let settings = inner.service.settings();
            let mut holds: Vec<(Held, (u32, u32))> = Vec::new();
            if settings.hotkey_hold {
                if let Ok(c) = hotkey::parse_chord(&settings.hotkey) {
                    holds.push((Held::Main, (c.mods, c.vk)));
                }
            }
            if let Trigger::Hold { keys } = &trigger {
                if let Ok(c) = hotkey::parse_chord(keys) {
                    holds.push((Held::Dictate, (c.mods, c.vk)));
                }
            }
            let double = trigger == Trigger::DoubleCtrl;
            // T62.F: the double Shift starts a dictation with translation unless the setting says otherwise.
            let double_shift = inner.agent.voice_translate_hotkey() == crate::model::TranslateHotkey::DoubleShift;
            let want = (on && (double || double_shift || !holds.is_empty())).then(|| (double, double_shift, holds.clone()));
            let mut watched = inner.hook_watch.lock().unwrap();
            let mut slot = inner.ctrl_hook.lock().unwrap();
            if want != *watched || (want.is_some() && slot.is_none()) {
                *slot = None;
                if let Some((double, double_shift, holds)) = &want {
                    let weak: Weak<Inner> = Arc::downgrade(inner);
                    let watches = holds.iter().map(|(which, (mods, vk))| (*which, HoldWatch::new(*mods, *vk))).collect();
                    match super::winkeys::CtrlHook::start(*double, *double_shift, watches, Arc::new(move |c| {
                        if let Some(inner) = weak.upgrade() {
                            inner.ctrl_pressed(c);
                        }
                    })) {
                        Ok(h) => *slot = Some(h),
                        Err(e) => tracing::warn!("dictation keyboard hook: {e}"),
                    }
                }
                *watched = want;
            }
        }
        let chord = match (trigger.chord_keys(), on) {
            (Some(keys), true) => hotkey::parse_chord(keys).ok(),
            _ => None,
        };
        // T62.F: the chord of the dictation with translation, when the setting is a chord.
        let translate_chord = match (inner.agent.voice_translate_hotkey(), on) {
            (crate::model::TranslateHotkey::Chord(keys), true) => hotkey::parse_chord(&keys).ok().map(|c| (c, keys)),
            _ => None,
        };
        {
            let mut current = inner.translate_chord.lock().unwrap();
            let wanted = translate_chord.as_ref().map(|(c, _)| *c);
            if *current != wanted {
                let shown = translate_chord.as_ref().map(|(_, k)| k.clone()).unwrap_or_default();
                let result = self.hotkeys().and_then(|h| h.as_ref().map_or(Ok(()), |h| h.set_dictation_translate(wanted, &shown)));
                if let Err(e) = result {
                    tracing::warn!("translate hotkey: {e}");
                }
                *current = wanted;
            }
        }
        let mut current = inner.dictation_chord.lock().unwrap();
        if *current != chord {
            let shown = trigger.chord_keys().map(<[String]>::to_vec).unwrap_or_default();
            let result = self.hotkeys().and_then(|h| h.as_ref().map_or(Ok(()), |h| h.set_dictation(chord, &shown)));
            if let Err(e) = result {
                tracing::warn!("dictation hotkey: {e}");
            }
            *current = chord;
        }
    }

    #[cfg(not(windows))]
    fn register_dictation(&self, _on: bool) {}

    #[cfg(windows)]
    fn register_hotkey(&self, wanted: Option<&[String]>) {
        let inner = &self.inner;
        let plan = inner.tracker.lock().unwrap().plan(wanted);
        let result = match plan {
            Ok(Plan::Nothing) => return,
            Ok(Plan::Unregister) => self.hotkeys().and_then(|h| h.as_ref().map_or(Ok(()), |h| h.set_main(None, &[]))),
            Ok(Plan::Register(chord)) => self.hotkeys().and_then(|h| h.as_ref().map_or(Ok(()), |h| h.set_main(Some(chord), wanted.unwrap_or(&[])))),
            Err(e) => Err(e),
        };
        if let Err(e) = &result {
            tracing::warn!("voice hotkey: {e}");
        }
        inner.service.set_hotkey_error(result.err());
    }

    #[cfg(not(windows))]
    fn register_hotkey(&self, _wanted: Option<&[String]>) {}

    #[cfg(windows)]
    fn hotkeys(&self) -> Result<std::sync::MutexGuard<'_, Option<hotkey::Hotkeys>>, String> {
        let mut guard = self.inner.hotkeys.lock().unwrap();
        if guard.is_none() {
            let weak: Weak<Inner> = Arc::downgrade(&self.inner);
            *guard = Some(hotkey::Hotkeys::start(Arc::new(move |p| {
                if let Some(inner) = weak.upgrade() {
                    inner.pressed(p);
                }
            }))?);
        }
        Ok(guard)
    }

    /// T30.2: the programs the island lists now, as `{ pid, name, mb }`.
    pub fn memory_shown(&self) -> Option<Vec<Value>> {
        let list = self.inner.heavy.lock().unwrap();
        let l = list.as_ref().filter(|l| l.shown && l.at.elapsed() < HEAVY_SHOWN && !l.list.is_empty())?;
        Some(l.list.iter().map(|h| serde_json::json!({ "pid": h.pid, "name": h.name, "mb": h.mb })).collect())
    }

    /// `memory_close` of the island (IPC): the "Close" button of one program of the list. It asks "close it?" first.
    pub fn memory_close(&self, pid: u32) -> Result<(), String> {
        let program = {
            let mut list = self.inner.heavy.lock().unwrap();
            let l = list.as_mut().filter(|l| l.at.elapsed() < HEAVY_FRESH).ok_or("The list is out of date")?;
            let program = l.list.iter().find(|h| h.pid == pid).cloned().ok_or("Unknown program")?;
            l.shown = false;
            program
        };
        let super::tools::Resolved::Ready(call) = super::tools::close_question(&program) else { return Err("Unknown program".into()) };
        // A recording that is running is not needed any more.
        if self.inner.driver().state().phase == Phase::Listening {
            self.inner.driver().handle_event(Event::Cancel);
        }
        self.inner.driver().handle_event(Event::Propose { id: format!("{:016x}", rand::random::<u64>()), call });
        Ok(())
    }

    /// T73.25: grows each time the user ends the listening for a continuation.
    pub fn dismissals(&self) -> u64 {
        self.inner.dismissals.load(Ordering::SeqCst)
    }

    /// T73.17: whether the task of this card is on pause and still kept: its card stays on the island.
    pub fn card_waits(&self, id: &str) -> bool {
        self.inner.screen.get().is_some_and(|s| s.has_paused_task_of(id))
    }

    /// `voice_confirm` of the pill (IPC).
    /// `ask`: the number of the question that was answered (PROTOCOL 11).
    pub fn confirm(&self, id: &str, yes: bool, ask: Option<&str>) {
        // T73.1: a question on the card of an agent of the user.
        if self.inner.agent.mcp().confirm_asked(id, yes, ask) {
            return;
        }
        // T76.6: "cancel" of a question with buttons gives the question up.
        let state = self.inner.driver().state();
        let asked = state.offer.as_ref().filter(|o| !yes && !matches!(state.phase, Phase::Confirming { .. }) && (o.card == id || o.on == id) && ask.is_none_or(|a| a == o.choices.ask));
        if asked.is_some() {
            self.inner.driver().handle_event(Event::GiveUp);
            return;
        }
        // A card on pause (PROTOCOL 9): "yes" goes on with the task, "no" is the same as "stop".
        let waits = self.inner.screen.get().is_some_and(|s| s.has_paused_task_of(id));
        match confirm_route(self.inner.tasks.is_paused(id), waits, yes) {
            // T73.15: the button names its task, and the number goes straight to the one who takes it.
            ConfirmRoute::ResumeTask => self.inner.resume_card(id),
            ConfirmRoute::StopTask => {
                let _ = self.task_stop(id);
            }
            ConfirmRoute::Pipeline => self.inner.driver().handle_event(Event::Answer { id: id.to_string(), yes, ask: ask.map(str::to_string) }),
        }
    }

    /// The hint chips of the island that is open now (T26.7), as `{ label, command }`; the first one starts or stops a
    /// meeting note (T30.1).
    pub fn context_chips(&self) -> Vec<Value> {
        let note = if self.inner.agent.notes().status().active { ("voice.chip.note_stop", "note_stop") } else { ("voice.chip.note", "note") };
        let mut chips = vec![serde_json::json!({ "label": note.0, "command": note.1 })];
        chips.extend(self.inner.chips.lock().unwrap().iter().cloned());
        chips
    }

    /// `voice_chip` of the PC window (IPC): a tap on a chip is the same request as saying it. The command is one of
    /// `context::COMMANDS`; what it does is decided here.
    pub fn chip(&self, command: &str) -> Result<(), String> {
        use super::textops::Op;
        let lang = self.inner.language();
        let call = match command {
            "translate" => ToolCall::TextTransform { op: Op::Translate, lang: Some(lang.to_string()), text: None },
            "explain" => ToolCall::TextTransform { op: Op::Explain, lang: None, text: None },
            "reply" => ToolCall::TextTransform { op: Op::Reply, lang: None, text: None },
            "error" => ToolCall::ScreenAsk { question: "What is this error and how can it be fixed?".into() },
            "note" => ToolCall::NotesRecord { start: Some(true) },
            "note_stop" => ToolCall::NotesRecord { start: Some(false) },
            _ => return Err("unknown chip".into()),
        };
        let inner = self.inner.clone();
        // The recording that is running is not needed any more.
        if self.inner.driver().state().phase == Phase::Listening {
            self.inner.driver().handle_event(Event::Cancel);
        }
        // T79.3: "Translate" and "Explain" of the island open the "Text" window, once the island is able to show it.
        if let (true, ToolCall::TextTransform { op: op @ (Op::Translate | Op::Explain), lang, .. }) = (self.inner.texts.watched(), &call) {
            let (action, lang) = match op {
                Op::Explain => (super::texttool::Action::Explain, None),
                _ => (super::texttool::Action::Translate, lang.clone()),
            };
            self.inner.handle.spawn(async move {
                inner.focus.remember();
                let tool = open_text_panel(&inner.texts, inner.focus.clone(), typing_gate(None)).await;
                if !tool.source.is_empty() {
                    let _ = inner.run_text_tool(&tool.id, action, lang, None);
                }
            });
            return Ok(());
        }
        let shows_text = matches!(call, ToolCall::TextTransform { .. });
        self.inner.handle.spawn(async move {
            match inner.execute(call).await {
                Ok(text) if !text.is_empty() => inner.plate(&text, shows_text, 20),
                Ok(_) => {}
                Err(e) => inner.plate(&e, false, 5),
            }
        });
        Ok(())
    }

    /// `voice_action` of the PC window (IPC): `copy`, `insert`, `speak`, `again`, `lang:<code>` on the answer that was just shown.
    /// The result of `again` and `lang` is shown as a new answer. The window only names an action; what it does is decided here.
    pub fn action(&self, kind: &str) -> Result<(), String> {
        // T43.2: the answer, not the wait for a continuation, is what the button is under.
        self.inner.driver().handle_event(Event::FollowEnd);
        // T30.2: the button of the memory note.
        if kind == "memory" {
            let inner = self.inner.clone();
            self.inner.handle.spawn(async move {
                match inner.execute(ToolCall::MemoryTop).await {
                    Ok(text) => inner.plate(&text, false, 20),
                    Err(e) => inner.plate(&e, false, 5),
                }
            });
            return Ok(());
        }
        let kind = super::followup::Kind::parse(kind).ok_or_else(|| "unknown action".to_string())?;
        let inner = self.inner.clone();
        self.inner.handle.spawn(async move {
            let sup = inner.service.supervisor().clone();
            let command = inner.screen.get().map(|screen| (screen.clone(), screen.consent(screen.ticket(false))));
            match reply_action(&sup, &inner.smart, &inner.focus, &inner.answers, &kind, inner.service.speech_style(), typing_gate(command)).await {
                Ok(text) if !text.is_empty() => inner.plate(&text, true, 20),
                Ok(_) => {}
                Err(e) => inner.plate(&e, false, 5),
            }
        });
        Ok(())
    }

    /// `voice_self_check` (T28.3): microphone, recognition, model and a dry run of the action; `progress` gets every
    /// change. Nothing is executed. A server that had given up gets another try.
    pub async fn self_check(&self, progress: CheckProgress) -> Result<Vec<CheckStep>, String> {
        let inner = self.inner.clone();
        if !is_on(&inner.service.status()) {
            return Err("Voice control is not installed".into());
        }
        let phase = inner.driver().state().phase;
        if is_active(&phase) || matches!(phase, Phase::Confirming { .. }) {
            return Err("A voice request is running".into());
        }
        if inner.checking.swap(true, Ordering::SeqCst) {
            return Err("The check is running already".into());
        }
        let _running = Checking(inner.clone());
        let sup = inner.service.supervisor().clone();
        if sup.failure_of(Server::Llm).is_some() || sup.failure_of(Server::Stt).is_some() {
            sup.retry().await;
        }
        let lang = inner.language();
        Ok(super::check::run(&HostCheck { inner, progress }, lang).await)
    }

    /// M48 (T48.4): the face now (`face_get`, the first frame of a window).
    pub fn face(&self) -> FaceInfo {
        self.inner.face.lock().unwrap().info
    }

    /// M48 (T48.4): the windows of the PC hear of every change of the face (the level up to 20 times a second).
    pub fn on_face(&self, hook: FaceHook) {
        *self.inner.face_hook.lock().unwrap() = Some(hook);
    }

    // ---- "Teach Aisana your voice" (M47, T47.2; PROTOCOL "IPC M47") ---------------------------------------------

    pub fn train_status(&self) -> TrainStatus {
        let profile = self.inner.service.settings().profile;
        let dir = training::recordings_dir(self.inner.agent.config_dir());
        TrainStatus { trained: profile.is_some(), at: profile.and_then(|p| training::trained_ms(&p.trained_at)), kept_recordings: training::kept_recordings(&dir), retrain_ask: self.inner.service.take_retrain_ask() }
    }

    /// A new session (one at a time: an older one is cancelled). The wake word and the voice commands wait until it ends.
    pub fn train_start(&self) -> Result<(String, Vec<TrainPhrase>), String> {
        let inner = &self.inner;
        if !is_on(&inner.service.status()) {
            return Err("Voice control is not installed".into());
        }
        if is_active(&inner.driver().state().phase) {
            return Err("A voice request is running".into());
        }
        let lang = inner.language();
        let phrases = training::phrases(lang, &inner.programs_and_captions().0);
        let session = format!("{:016x}", rand::random::<u64>());
        let dir = training::recordings_dir(inner.agent.config_dir());
        if let Some(old) = inner.training.lock().unwrap().replace(Training { session: session.clone(), lang, phrases: phrases.clone(), takes: BTreeMap::new(), dir: dir.clone() }) {
            training::delete_recordings(&old.dir, Some(&old.session));
        }
        Ok((session, phrases))
    }

    /// Records one phrase until the end of speech (the end of a command, at most 8 s); the window hears of it by `sink`.
    /// The same id again replaces the take.
    pub async fn train_record(&self, session: &str, id: u32, sink: TrainSink) -> Result<(), String> {
        let (phrase, dir) = {
            let guard = self.inner.training.lock().unwrap();
            let t = guard.as_ref().filter(|t| t.session == session).ok_or("Unknown session")?;
            (t.phrases.iter().find(|p| p.id == id).cloned().ok_or("Unknown phrase")?, t.dir.clone())
        };
        let event = |state: &'static str, level: Option<f32>| TrainEvent { session: session.to_string(), id: Some(id), state, level };
        let wanted = self.inner.service.microphone();
        let tuning = self.inner.service.settings().profile.map(|p| p.tuning());
        let (levels, ses) = (sink.clone(), session.to_string());
        let on_level = move |level: f32| levels(TrainEvent { session: ses.clone(), id: Some(id), state: "listening", level: Some(level.clamp(0.0, 1.0)) });
        sink(event("listening", Some(0.0)));
        let got = tokio::task::spawn_blocking(move || record_training(wanted, mic::Listen { tuning, ..Default::default() }, Duration::from_millis(training::MAX_RECORD_MS), on_level)).await.map_err(|e| e.to_string())?;
        let take = match got {
            Ok(take) if take.speech => take,
            Ok(_) => {
                sink(event("empty", None));
                return Ok(());
            }
            Err(e) => {
                sink(event("empty", None));
                return Err(e);
            }
        };
        training::save_recording(&training::recording_path(&dir, session, &phrase), &take.pcm)?;
        // A session cancelled meanwhile keeps nothing.
        let mut guard = self.inner.training.lock().unwrap();
        match guard.as_mut().filter(|t| t.session == session) {
            Some(t) => {
                t.takes.insert(id, take);
            }
            None => training::delete_recordings(&dir, Some(session)),
        }
        drop(guard);
        sink(event("done", None));
        Ok(())
    }

    /// Hears every take the way a command is heard, sets the profile and says how many phrases are understood before and
    /// after. The recordings are removed unless `keep_recordings`.
    pub async fn train_finish(&self, session: &str, keep_recordings: bool, sink: TrainSink) -> Result<TrainResult, String> {
        let inner = self.inner.clone();
        let (lang, phrases, takes, dir) = {
            let guard = inner.training.lock().unwrap();
            let t = guard.as_ref().filter(|t| t.session == session).ok_or("Unknown session")?;
            (t.lang, t.phrases.clone(), t.takes.iter().map(|(id, take)| (*id, take.pcm.clone(), take.rms.clone())).collect::<Vec<_>>(), t.dir.clone())
        };
        sink(TrainEvent { session: session.to_string(), id: None, state: "working", level: None });
        let result = self.train_settle(lang, &phrases, takes, &dir, session, keep_recordings).await;
        // Whatever happened, the session is over; its recordings go unless they are to be kept.
        let mut guard = inner.training.lock().unwrap();
        if guard.as_ref().is_some_and(|t| t.session == session) {
            *guard = None;
        }
        drop(guard);
        if !keep_recordings || result.is_err() {
            training::delete_recordings(&dir, if keep_recordings { Some(session) } else { None });
        }
        result
    }

    async fn train_settle(&self, lang: &'static str, phrases: &[TrainPhrase], takes: Vec<(u32, Vec<u8>, Vec<f32>)>, dir: &std::path::Path, session: &str, keep_recordings: bool) -> Result<TrainResult, String> {
        let inner = &self.inner;
        let of = takes.len();
        if of == 0 {
            return Ok(TrainResult { before: 0, after: 0, of });
        }
        let sup = inner.service.supervisor().clone();
        sup.ensure_stt().await.map_err(|f| super::pipeline::failure_msg(f.reason).to_string())?;
        let prompt = inner.command_prompt(lang);
        let table = inner.table(lang);
        let ctx = build_context(lang, &inner.agent.actions(), &inner.agent.layout(), &inner.installed.lock().unwrap().clone());
        // T80.20: heard the way a command is, so that the corrections are of what a command sounds like.
        let command = |text: &str, _: &str| is_command(&table, &ctx, &super::transcript::collapse_command(text));
        let mut heard: Vec<(TrainPhrase, String)> = Vec::new();
        for (id, pcm, _) in &takes {
            let Some(phrase) = phrases.iter().find(|p| p.id == *id) else { continue };
            let text = sup.transcribe_as_command(pcm, lang, Some(&prompt), &command).await.map(|t| super::transcript::collapse_command(&t))?;
            heard.push((phrase.clone(), text));
        }
        let previous = inner.service.settings().profile;
        let old: Vec<Correction> = previous.as_ref().map(|p| p.corrections.clone()).unwrap_or_default();
        let before = training::score(&table, lang, &heard, &old);
        let found = training::corrections(&table, lang, &heard, &old);
        let after = training::score(&table, lang, &heard, &found);
        let mut corrections: Vec<Correction> = old.into_iter().filter(|c| c.lang != lang).collect();
        corrections.extend(found);
        let levels: Vec<Vec<f32>> = takes.iter().map(|(_, _, rms)| rms.clone()).collect();
        let noise_floor = training::noise_floor(&levels);
        let end_silence_ms = training::end_silence_ms(&levels, noise_floor);
        let wake_files: Vec<std::path::PathBuf> = phrases.iter().filter(|p| p.kind == training::Kind::Wake && takes.iter().any(|(id, _, _)| *id == p.id)).map(|p| training::recording_path(dir, session, p)).collect();
        let default = previous.as_ref().map_or_else(|| inner.wake.default_threshold(), |p| p.kws_threshold);
        let total = wake_files.len();
        let wake = inner.wake.clone();
        let scores = tokio::task::spawn_blocking(move || wake.score(wake_files)).await.ok().flatten().unwrap_or_default();
        let kws_threshold = training::kws_threshold(&scores, if scores.is_empty() { 0 } else { total }, default);
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
        inner.service.set_profile(Some(VoiceProfile { trained_at: training::trained_at(now), noise_floor, end_silence_ms, kws_threshold, corrections, keep_recordings, wake_name: WAKE_NAME.into(), retrain_ask: false }));
        mic::log_line(&format!("voice training: {of} phrases, understood {before} -> {after}, floor={noise_floor:.4} end={end_silence_ms} kws={kws_threshold:.2}"));
        Ok(TrainResult { before, after, of })
    }

    /// M51 (12.4b): the last 10 phrases that nothing understood. While the journal is on they come from its file.
    pub fn unheard(&self) -> Vec<super::phrases::Unheard> {
        if self.inner.service.settings().keep_phrases {
            let found = super::phrases::recent_from_file(&super::phrases::dir(self.inner.agent.config_dir()));
            if !found.is_empty() {
                return found;
            }
        }
        self.inner.phrases.recent.lock().unwrap().list()
    }

    /// M51: "this was the command...": the phrase heard at `at` becomes a correction of the voice profile (as the
    /// training makes them). `meant` is a phrase that the tables of its language understand; nothing else is accepted,
    /// and a phrase that the tables know is never replaced.
    pub fn teach(&self, at: &str, meant: &str) -> Result<(), String> {
        let item = self.unheard().into_iter().find(|u| u.at == at).ok_or("Unknown phrase")?;
        let lang = super::training::LANGUAGES.iter().copied().find(|l| *l == item.lang).ok_or("Unknown language")?;
        if !matches!(self.inner.table(lang).matches(meant), super::matcher::Match::Hit(_)) {
            return Err("That is not a command".into());
        }
        if !super::training::safe(&item.heard) {
            return Err("That phrase is a command already".into());
        }
        let mut profile = self.inner.service.settings().profile.unwrap_or_else(|| VoiceProfile {
            trained_at: String::new(),
            noise_floor: 0.0,
            end_silence_ms: super::endpoint::END_SILENCE_MS,
            kws_threshold: self.inner.wake.default_threshold(),
            wake_name: WAKE_NAME.into(),
            retrain_ask: false,
            corrections: Vec::new(),
            keep_recordings: false,
        });
        profile.corrections.retain(|c| !(c.lang == item.lang && c.heard == item.heard));
        profile.corrections.push(Correction { heard: item.heard.clone(), meant: meant.to_string(), lang: item.lang.clone() });
        self.inner.service.set_profile(Some(profile));
        self.inner.phrases.recent.lock().unwrap().take(at);
        let dir = super::phrases::dir(self.inner.agent.config_dir());
        if self.inner.service.settings().keep_phrases {
            let _ = super::phrases::teach(&dir, at, meant);
        }
        Ok(())
    }

    /// T71.3s: the cards of the Talk screen, the newest first; `notify` is told of every change of one.
    pub fn tasks_recent(&self) -> Vec<super::tasks::TaskCard> {
        // T80.2: the "Talk" screen is being opened: the connection to the big model is made ahead (nothing when off).
        self.inner.smart.warm_ahead(&self.inner.handle);
        self.inner.tasks.recent()
    }

    pub fn on_task_changed(&self, notify: Arc<dyn Fn(super::tasks::TaskCard) + Send + Sync>) {
        self.inner.tasks.on_change(notify);
    }

    /// T71.3s: words typed in the Talk screen go the way of recognised words. Errors: `invalid_args: ...`, `busy`.
    pub fn voice_text(&self, text: &str) -> Result<String, String> {
        let text = text.trim();
        if text.is_empty() || text.chars().count() > 500 {
            return Err("invalid_args: the text is 1 to 500 characters".into());
        }
        if self.inner.checking.load(Ordering::SeqCst) || self.inner.training.lock().unwrap().is_some() {
            return Err("busy".into());
        }
        let state = self.inner.driver().state();
        if !super::pipeline::takes_typed(&state) {
            if let Some(id) = self.tell_guide(text) {
                return Ok(id);
            }
            // T80.8 p.11: a card of "yes" and "no" waits.
            use super::pipeline::ToCard;
            let (table, ctx) = Ports::env(&*self.inner);
            match super::pipeline::typed_to_card(&state, &table, &ctx, text) {
                None => return Err("busy".into()),
                Some(ToCard::PressByHand) => {
                    let id = format!("{:016x}", rand::random::<u64>());
                    self.inner.tasks.typed(&id, text);
                    self.inner.tasks.note(&id, "Press the button on the card.", "voice.reply.smart_press");
                    return Ok(id);
                }
                Some(answer) => {
                    let card = state.id.clone().unwrap_or_default();
                    self.inner.driver().handle_event(Event::Confirm { id: card.clone(), yes: answer == ToCard::Yes });
                    // Words that are no answer go on as a request of their own.
                    if answer != ToCard::Other {
                        return Ok(card);
                    }
                }
            }
        }
        // T76.7: "cancel" typed while a question waits gives it up, as Esc does, and makes no card of its own.
        let state = self.inner.driver().state();
        // T76.10: words that stop what runs go the usual way, which stops it and lets the question go.
        let table = self.inner.table(&self.inner.speech_language());
        let stops = super::pipeline::stops_what_runs(&table, self.inner.screen.get().is_some_and(|s| s.is_running()), self.inner.agent.show_recording(), text);
        if self.inner.question_waits(&state) && !stops && super::pipeline::gives_up(&table, &self.inner.language().to_string(), text) {
            self.inner.driver().handle_event(Event::GiveUp);
            return Ok(state.offer.map_or_else(|| format!("{:016x}", rand::random::<u64>()), |o| o.card));
        }
        let id = format!("{:016x}", rand::random::<u64>());
        self.inner.tasks.typed(&id, text);
        self.inner.driver().handle_event(Event::Typed { id: id.clone(), text: text.to_string() });
        Ok(id)
    }

    /// The request that runs a guide takes no other words until the guide ends, so "stop" typed meanwhile (and "next",
    /// "back", "done") goes to the guide itself. `None`: no guide, or these words are none of its controls.
    fn tell_guide(&self, text: &str) -> Option<String> {
        use super::tools::GuideCtl;
        let screen = self.inner.screen.get().filter(|s| s.is_guiding())?;
        let kind = match super::pipeline::guide_word(&self.inner.table(&self.inner.speech_language()), text)? {
            "next" => GuideCtl::Next,
            "back" => GuideCtl::Back,
            "done" => GuideCtl::Done,
            _ => GuideCtl::Stop,
        };
        if kind == GuideCtl::Stop {
            super::speak::stop();
        }
        screen.control(kind).ok()?;
        Some(format!("{:016x}", rand::random::<u64>()))
    }

    /// T78.1 (`voice_timers_get`): the timers, the one that ends first at the top.
    /// T78.9: the alarms and timers of a restored backup (`None`: they stay as they are).
    pub fn restore_clocks(&self, alarms: Option<Vec<super::extra::Alarm>>, timers: Option<Vec<super::timers::Timer>>) {
        if let Some(alarms) = alarms {
            self.inner.alarms.replace(alarms);
        }
        if let Some(timers) = timers {
            self.inner.timers.replace(timers);
        }
    }

    pub fn timers(&self) -> Vec<super::timers::View> {
        self.inner.timers.views()
    }

    /// T78.1 (`voice_timer_change`): a button of a timer in a window of this PC. An unknown id does nothing.
    pub fn timer_change(&self, id: &str, op: &str) -> Result<(), String> {
        match op {
            "add1" => _ = self.inner.timers.extend(id, 60, unix_ms()),
            "add5" => _ = self.inner.timers.extend(id, 300, unix_ms()),
            "cancel" => _ = self.inner.timers.cancel(id),
            "dismiss" => self.inner.timers.dismiss(id),
            _ => return Err("invalid_args: add1, add5, cancel or dismiss".into()),
        }
        Ok(())
    }

    /// Told the whole list after every change of the timers.
    pub fn on_timers(&self, told: impl Fn(Vec<super::timers::View>) + Send + Sync + 'static) {
        self.inner.timers.on_change(told);
    }

    /// T76.6 (`voice_choose`): a button of a question. A foreign or used `ask` and a number out of its list change nothing.
    pub fn voice_choose(&self, id: &str, ask: &str, index: usize) {
        if self.inner.checking.load(Ordering::SeqCst) || self.inner.training.lock().unwrap().is_some() {
            return;
        }
        let state = self.inner.driver().state();
        let busy = !super::pipeline::takes_typed(&state);
        let Some(offer) = state.offer.filter(|o| !busy && (o.card == id || o.on == id) && o.takes(ask, index)) else { return };
        let item = &offer.choices.items[index];
        let said = match item.key {
            Some(key) => crate::automations::words::say(&self.inner.speech_language(), key, &[]).unwrap_or_default(),
            None => item.text.clone().unwrap_or_default(),
        };
        let new = format!("{:016x}", rand::random::<u64>());
        self.inner.tasks.typed(&new, &said);
        self.inner.driver().handle_event(Event::Choose { id: new, ask: ask.to_string(), index, said });
    }

    /// T73.6: the answer to a question of an agent, written in its card. Errors: `invalid_args: ...`, `not_found: ...`.
    pub fn task_answer(&self, id: &str, text: &str, ask: Option<&str>) -> Result<(), String> {
        let text = text.trim();
        if text.is_empty() || text.chars().count() > 500 {
            return Err("invalid_args: the text is 1 to 500 characters".into());
        }
        self.inner.agent.mcp().answer_asked(id, text, ask).then_some(()).ok_or_else(|| "not_found: nothing is asked there".into())
    }

    /// T72.7: the orb of the field of the Talk screen listens. `send` is done like a spoken request, `draft` only gives its
    /// words back (`voice_draft`). Partial words come in `voice-pill` (`heard`) while it records. Error: `busy`.
    pub fn voice_listen(&self, mode: super::pipeline::ListenMode) -> Result<String, String> {
        if self.inner.checking.load(Ordering::SeqCst) || self.inner.training.lock().unwrap().is_some() {
            return Err("busy".into());
        }
        self.inner.drop_hushed();
        let id = self.inner.driver().listen(mode)?;
        *PC_STARTED.lock().unwrap() = Some(Instant::now());
        self.inner.refresh_chips();
        Ok(id)
    }

    /// T72.7: ends a listening of the orb (see `Driver::listen_stop`).
    pub fn voice_listen_stop(&self, id: &str) {
        self.inner.driver().listen_stop(id);
    }

    /// T72.7: the event `voice_draft`.
    pub fn on_voice_draft(&self, notify: DraftHook) {
        *self.inner.draft_notify.lock().unwrap() = Some(notify);
    }

    /// T71.3s: "stop" of a card: a task of the screen helper stops, a request that is not over is given up.
    pub fn task_stop(&self, id: &str) -> Result<(), String> {
        // T73.1: the card of an agent of the user.
        if self.inner.agent.mcp().stop(id) {
            return Ok(());
        }
        // T78.10: the card of the guide or of the recording that runs.
        if self.inner.tasks.guide_id().as_deref() == Some(id) {
            self.inner.stop_guide();
            return Ok(());
        }
        if let Some(screen) = self.inner.screen.get() {
            // T78.4: only what belongs to this card: another task and its question are not touched.
            if self.inner.tasks.is_held(id) || screen.has_paused_task_of(id) {
                super::speak::stop();
                if !screen.stop_card(id) {
                    self.inner.tasks.cancel(id);
                }
                return Ok(());
            }
        }
        let driver = self.inner.driver();
        let state = driver.state();
        if state.id.as_deref() == Some(id) {
            if let Some(e) = esc_event(&state) {
                driver.handle_event(e);
            }
        }
        Ok(())
    }

    /// T48.3f: the last requests of this run, and a signal that they changed.
    pub fn recent_requests(&self) -> Vec<super::phrases::Request> {
        self.inner.phrases.history()
    }

    pub fn recent_changes(&self) -> tokio::sync::watch::Receiver<u64> {
        self.inner.phrases.changes()
    }

    /// `voice_commands`: one sample of each command of the table of the interface language that holds `query`.
    pub fn commands(&self, query: Option<&str>) -> Vec<CommandSample> {
        command_samples(&self.inner.table(crate::tray_text::agent_language(self.inner.agent.layout().display.language.as_deref())), query)
    }

    /// M51: the folder of the phrase journal, what it holds (files, bytes) and "Clear".
    pub fn phrases_dir(&self) -> std::path::PathBuf {
        super::phrases::dir(self.inner.agent.config_dir())
    }

    pub fn phrases_usage(&self) -> (usize, u64) {
        super::phrases::usage(&self.phrases_dir())
    }

    pub fn phrases_clear(&self) {
        super::phrases::clear(&self.phrases_dir());
        self.inner.phrases.recent.lock().unwrap().clear();
    }

    /// Ends the session at once and removes its recordings.
    pub fn train_cancel(&self, session: &str) -> Result<(), String> {
        let mut guard = self.inner.training.lock().unwrap();
        let t = guard.take_if(|t| t.session == session).ok_or("Unknown session")?;
        training::delete_recordings(&t.dir, Some(&t.session));
        Ok(())
    }

    /// The settings window closed: whatever session runs is cancelled.
    pub fn train_cancel_any(&self) {
        if let Some(t) = self.inner.training.lock().unwrap().take() {
            training::delete_recordings(&t.dir, Some(&t.session));
        }
    }

    /// Starts or ends a PC voice request, as if the hotkey were pressed.
    pub fn trigger(&self) {
        self.inner.pressed(Pressed::Main);
    }

    /// M27: gives the screen help its highlight (the window of the application) and the sink of the guide events. Once.
    pub fn attach_screen(&self, highlighter: super::highlight::Highlighter, events: Arc<dyn super::screenrun::GuideSink>, danger: Vec<String>) {
        let inner = Arc::downgrade(&self.inner);
        let language: Arc<dyn Fn() -> String + Send + Sync> = Arc::new(move || inner.upgrade().map(|i| i.language().to_string()).unwrap_or_default());
        let events: Arc<dyn super::screenrun::GuideSink> = Arc::new(TaskSteps { inner: events, tasks: self.inner.tasks.clone(), service: self.inner.service.clone(), language });
        let guides = super::guides::Guides::new(self.inner.agent.config_dir());
        let run = super::screenrun::ScreenRun::new(Arc::new(super::screenrun::WinScreen::new()), highlighter, guides, events, danger);
        run.set_blocked_apps(self.inner.agent.assist_blocked_apps());
        let run = Arc::new(run);
        if self.inner.screen.set(run.clone()).is_ok() {
            // T73.1: the MCP server works with the same helper, the same cards and the same list of programs.
            let inner = Arc::downgrade(&self.inner);
            let programs: crate::mcp::Programs = Arc::new(move || {
                let apps: Vec<(String, String)> = inner.upgrade().map(|i| i.installed.lock().unwrap().iter().map(|a| (a.name.clone(), a.voice_target().to_string())).collect()).unwrap_or_default();
                let names = apps.iter().map(|a| a.0.clone()).collect();
                let runner = inner.upgrade().map(|i| i.agent.runner().clone());
                let owner = inner.clone();
                (names, opener(apps, runner, move || owner.upgrade().map(|i| i.agent.assist_blocked_apps()).unwrap_or_default()))
            });
            self.inner.agent.mcp().attach(crate::mcp::Desk { screen: run, tasks: self.inner.tasks.clone(), programs });
        }
    }

    /// `smart_get` (PROTOCOL.md 11): also asks Claude Code whether the user is signed in.
    pub async fn smart_get(&self) -> crate::smart::SmartMode {
        self.inner.smart.check_claude().await;
        self.inner.smart.mode()
    }

    /// `smart_set`: a provider only with the consent, and only one that is ready.
    pub async fn smart_set(&self, provider: Option<crate::model::SmartUse>, model: Option<String>, effort: Option<crate::model::SmartEffort>) -> Result<crate::smart::SmartMode, String> {
        use crate::model::SmartUse;
        let smart = &self.inner.smart;
        let mut config = self.inner.agent.smart_config();
        if let Some(provider) = provider {
            if provider != SmartUse::Off {
                if !config.consented() {
                    return Err("consent_required".into());
                }
                if provider == SmartUse::Claude {
                    smart.check_claude().await;
                }
                if !smart.provider_ready(provider) {
                    return Err("not_ready".into());
                }
            }
            config.provider = provider;
        }
        if let Some(model) = model {
            if !crate::smart::model_name_ok(&model) {
                return Err("invalid_args".into());
            }
            config.model = Some(model);
        }
        config.effort = effort.or(config.effort);
        self.inner.agent.save_smart_config(config)?;
        smart.settings_changed();
        Ok(smart.mode())
    }

    /// `smart_consent`: taking it back also switches the mode off.
    pub fn smart_consent(&self, yes: bool) -> Result<crate::smart::SmartMode, String> {
        let mut config = self.inner.agent.smart_config();
        config.consent = yes.then_some(crate::model::SMART_CONSENT);
        if !yes {
            config.provider = Default::default();
        }
        self.inner.agent.save_smart_config(config)?;
        self.inner.smart.settings_changed();
        Ok(self.inner.smart.mode())
    }

    /// `smart_sign_in`: the browser is opened, the event tells how it ended.
    pub fn smart_sign_in(&self) -> crate::smart::SmartMode {
        self.inner.smart.sign_in(&self.inner.handle, Box::new(crate::actions::process::open_url));
        self.inner.smart.mode()
    }

    pub fn smart_sign_in_cancel(&self) -> crate::smart::SmartMode {
        self.inner.smart.sign_in_cancel();
        self.inner.smart.mode()
    }

    /// `smart_sign_out`: the sign-in of ChatGPT is deleted; a mode that used it is switched off.
    pub async fn smart_sign_out(&self) -> Result<crate::smart::SmartMode, String> {
        self.inner.smart.sign_out().await;
        let mut config = self.inner.agent.smart_config();
        if config.provider == crate::model::SmartUse::Chatgpt {
            config.provider = Default::default();
            self.inner.agent.save_smart_config(config)?;
        }
        self.inner.smart.settings_changed();
        Ok(self.inner.smart.mode())
    }

    /// The event `aisana://smart`.
    pub fn on_smart_changed(&self, notify: Arc<dyn Fn(crate::smart::SmartMode) + Send + Sync>) {
        self.inner.smart.on_change(notify);
    }

    /// `task_refine`: the field "say more" of a smart task, taken like the same words said aloud.
    pub fn task_refine(&self, id: &str, text: &str) -> Result<(), String> {
        let text = text.trim();
        if text.is_empty() || text.chars().count() > 500 {
            return Err("invalid_args".into());
        }
        let driver = self.inner.driver();
        // T80.8: while the task asks something, the words of the field are about the question.
        if self.smart_card().is_some_and(|c| c.id == id && c.state == "confirm") && driver.answer_typed(text) {
            return Ok(());
        }
        self.inner.smart.refine(id, text, |paused| {
            let word = driver.control_of(text, paused);
            // T80.7: "stop" typed into the field is the same signal as the spoken one.
            if let (crate::smart::Word::Stop, Some(screen)) = (word, self.inner.screen.get()) {
                screen.stop_task();
            }
            word
        })
    }

    /// T80.5: the card of the smart task that runs or waits on pause: the island shows it. A question of the task is not
    /// here: the island shows it as a question.
    pub fn smart_card(&self) -> Option<super::tasks::TaskCard> {
        let card = self.inner.tasks.recent().into_iter().find(|c| c.smart)?;
        match card.state {
            "working" | "paused" | "confirm" => self.inner.smart.running().map(|_| card),
            "done" | "failed" => super::tasks::line_kept(&card, &self.inner.smart_over.lock().unwrap(), crate::auth::now_ms()).then_some(card),
            _ => None,
        }
    }

    /// T80.9: whether the mouse is over the card of a smart task that ended. Only then Esc is taken from the program in
    /// front: it closes the card (DESIGN §14 p.20).
    pub fn smart_under_pointer(&self, over: bool) {
        if self.inner.smart_under_pointer.swap(over, Ordering::SeqCst) != over {
            self.inner.set_aux(&self.inner.driver().state());
        }
    }

    /// T80.9: the island is done with the line of the task that ended.
    pub fn smart_done(&self, id: &str) {
        *self.inner.smart_over.lock().unwrap() = id.to_string();
    }

    /// T79.3: whether the "Text" window is open; unlike `text_tool_get` it says nothing about who listens.
    pub fn text_tool_shown(&self) -> bool {
        self.inner.texts.get().is_some()
    }

    /// `text_tool_get` (PROTOCOL.md 11).
    pub fn text_tool_get(&self) -> Option<super::texttool::TextTool> {
        self.inner.texts.watch();
        self.inner.texts.get()
    }

    /// The event `aisana://text_tool`; `None`: the window is closed.
    pub fn on_text_tool(&self, notify: Arc<dyn Fn(Option<super::texttool::TextTool>) + Send + Sync>) {
        self.inner.texts.on_change(notify);
    }

    /// `text_tool_open`: over the selection of the program in front, which is left as it was.
    pub async fn text_tool_open(&self) -> super::texttool::TextTool {
        self.inner.focus.remember();
        open_text_panel(&self.inner.texts, self.inner.focus.clone(), typing_gate(None)).await
    }

    /// `text_tool_run`.
    pub fn text_tool_run(&self, id: &str, action: super::texttool::Action, lang: Option<String>, source: Option<String>) -> Result<(), String> {
        self.inner.run_text_tool(id, action, lang, source)
    }

    pub fn text_tool_stop(&self, id: &str) {
        self.inner.texts.stop(id);
    }

    /// `text_tool_close`: the focus goes back to where the text came from when the window of Aisana had it.
    pub fn text_tool_close(&self, id: &str) {
        let spot = self.inner.texts.get().filter(|t| t.id == id).and_then(|_| self.inner.texts.spot(id));
        self.inner.texts.close(id);
        if let Some(spot) = spot {
            let focus = self.inner.focus.clone();
            self.inner.handle.spawn_blocking(move || back_from_own(&focus, &spot));
        }
    }

    /// `text_tool_copy`: the result of the memory of the agent, never a text the window sends.
    pub async fn text_tool_copy(&self, id: &str) -> Result<(), String> {
        let Some((result, _, _)) = self.inner.texts.result(id) else { return Ok(()) };
        tokio::task::spawn_blocking(move || copy_to_clipboard(&result)).await.map_err(|e| format!("The action did not finish: {e}"))?
    }

    /// `text_tool_replace`: over the selection only while the same field of the same window is in front.
    pub async fn text_tool_replace(&self, id: &str) -> Result<&'static str, String> {
        let Some((result, from, can_replace)) = self.inner.texts.result(id) else { return Err("invalid_args".into()) };
        let focus = self.inner.focus.clone();
        tokio::task::spawn_blocking(move || replace_text(&focus, &result, &from, can_replace)).await.map_err(|e| format!("The action did not finish: {e}"))?
    }

    /// T72.6: both switches of the screen helper; before the helper starts, what the config says.
    pub fn assist_get(&self) -> super::screentask::AssistInfo {
        match self.inner.screen.get() {
            Some(screen) => screen.assist(),
            None => super::screentask::AssistInfo { show_only: false, blocked_apps: self.inner.agent.assist_blocked_apps(), protected_apps: super::screentask::protected_apps() },
        }
    }

    /// T72.6: what is given changes, the rest stays. The list is saved in `config.json`, "only show" lives in memory.
    /// A list that does not fit is `invalid_args` and nothing changes.
    pub fn assist_set(&self, show_only: Option<bool>, blocked_apps: Option<Vec<String>>) -> Result<(), String> {
        let saved = blocked_apps.map(|apps| self.inner.agent.set_assist_blocked_apps(apps)).transpose()?;
        if let Some(screen) = self.inner.screen.get() {
            if let Some(apps) = saved {
                screen.set_blocked_apps(apps);
            }
            if let Some(on) = show_only {
                screen.set_show_only(on);
            }
        }
        Ok(())
    }

    /// T72.6: the event `assist_changed`, also when the voice changes "only show". Needs the screen helper to exist.
    pub fn on_assist_changed(&self, notify: Arc<dyn Fn(super::screentask::AssistInfo) + Send + Sync>) {
        if let Some(screen) = self.inner.screen.get() {
            screen.on_assist_changed(notify);
        }
    }

    /// T27.8: every few seconds looks at the widgets and, when a rule says so, shows a short note on the island (no sound).
    pub fn start_notices(&self) {
        let inner = self.inner.clone();
        self.inner.handle.spawn(async move {
            let (mut notices, started) = (super::notices::Notices::default(), Instant::now());
            loop {
                tokio::time::sleep(Duration::from_secs(5)).await;
                let store = inner.agent.store();
                let fullscreen = tokio::task::spawn_blocking(crate::lyrics_overlay::foreground_is_fullscreen).await.unwrap_or(false);
                let focus = inner.focus_timer.ended(Instant::now());
                let mut s = super::notices::sample(started.elapsed().as_millis() as u64, &store.get("sys"), &store.get("battery"), &store.get("ai"), focus, fullscreen);
                s.soon = super::notices::soon(&store.get("calendar"), crate::auth::now_ms() as i64);
                for n in notices.step(inner.agent.voice_notices_enabled(), &s) {
                    if n.rule == super::notices::Rule::Ram {
                        // T30.2: with the button "Show what uses it".
                        let pct = s.ram_pct.map_or_else(String::new, |v| format!("{}", v.round() as i64));
                        let said = super::status::Answer { key: "voice.reply.ram_notice", args: [("pct".to_string(), pct)].into(), text: n.text.clone() };
                        inner.plate_with(&super::status::encode(&said), vec!["memory"], 20);
                    } else if n.rule == super::notices::Rule::Phone {
                        let pct = s.phone_low.map_or_else(String::new, |v| format!("{}", v.round() as i64));
                        let said = super::status::Answer { key: "voice.reply.phone_battery_low", args: [("pct".to_string(), pct)].into(), text: n.text.clone() };
                        inner.plate(&super::status::encode(&said), false, 8);
                    } else if n.rule == super::notices::Rule::Event {
                        let args = n.event.map(|e| [("min".to_string(), e.minutes.to_string()), ("title".to_string(), e.title)].into()).unwrap_or_default();
                        let said = super::status::Answer { key: "voice.reply.calendar_soon", args, text: n.text.clone() };
                        inner.plate(&super::status::encode(&said), false, 12);
                    } else if n.rule == super::notices::Rule::Focus {
                        inner.focus_timer.told();
                        let said = super::status::Answer { key: "voice.reply.focus_over", args: Default::default(), text: n.text.clone() };
                        inner.plate(&super::status::encode(&said), false, 8);
                    } else {
                        inner.plate(&n.text, false, 6);
                    }
                }
            }
        });
    }

    pub fn screen(&self) -> Option<Arc<super::screenrun::ScreenRun>> {
        self.inner.screen.get().cloned()
    }

    /// The current state of the pipeline.
    pub fn state(&self) -> State {
        self.inner.driver().state()
    }

    /// The slow call that runs now (the vision model): the estimate and the time so far, for the island.
    pub fn slow_progress(&self) -> Option<super::slowpath::Progress> {
        let since = (*self.inner.slow_since.lock().unwrap())?;
        let eta_sec = self.inner.slow.lock().unwrap().eta_sec(false);
        Some(super::slowpath::Progress { eta_sec, elapsed_sec: since.elapsed().as_secs() as u32 })
    }

    /// T29.8: speaks the answer of the PC request that is on show, once, when "answer aloud" is on. The window of the island
    /// gives the text in the language of the interface; anything else than a short answer of the current request is ignored.
    pub fn speak_answer(&self, text: &str) {
        let inner = self.inner.clone();
        let state = inner.driver().state();
        let (on, speech, interface) = (inner.service.status().speak, inner.speech_language(), inner.language());
        let Some(Speech { text, lang }) = speech_for(&state, &mut inner.spoken.lock().unwrap(), on, text, &speech, interface) else { return };
        // T65.7: a Russian voice must not read Kazakh: without a Kazakh one (hers, Piper or Windows) a short sound.
        if lang == "kk" && inner.piper.voice_for("kk").is_none() && super::speak::voices_of("kk") == 0 {
            mic::log_line("speak: no Kazakh voice, a short sound");
            super::startsound::play_done();
            return;
        }
        let style = inner.service.speech_style();
        std::thread::spawn(move || {
            inner.ducker.hold(super::duck::Who::Speech, inner.agent.voice_duck_enabled());
            // T34.2: Esc ends the reading of an answer too (the request itself is over, so Esc is not caught otherwise).
            #[cfg(windows)]
            if let Some(h) = inner.hotkeys.lock().unwrap().as_ref() {
                h.set_aux(true, false);
            }
            if let Err(e) = super::speak::answer(&text, &lang, style) {
                tracing::warn!("speaking the answer: {e}");
            }
            inner.set_aux(&inner.driver().state());
            inner.ducker.hold(super::duck::Who::Speech, false);
        });
    }

    /// T29.6: gives the host a way to open the settings window. Once.
    pub fn attach_settings(&self, open: SettingsHook) {
        let _ = self.inner.settings.set(open);
    }

    /// T29.4: the orb of a dictation, while there is one: the island window shows it at the caret instead of the panel.
    pub fn orb(&self) -> Option<super::orb::View> {
        let mut view = self.inner.orb.lock().unwrap().view(Instant::now())?;
        // T62.5: `RU -> EN` while a dictation that will be translated is heard and worked on.
        if matches!(view.phase, super::orb::Phase::Listening | super::orb::Phase::Thinking) && !self.inner.service.supervisor().commands_only() {
            let from = self.inner.speech_langs().0;
            view.label = self.inner.translate_target().filter(|to| *to != from).map(|to| format!("{} \u{2192} {}", from.to_uppercase(), to.to_uppercase()));
        }
        Some(view)
    }

    /// "Quit": the helpers are asked to end (T32.H.4); what does not is taken by the job objects when the process is gone.
    pub async fn stop_helpers(&self) {
        // T73.7: one line per part, so that a stop that hangs can be told from the log.
        let began = std::time::Instant::now();
        super::speak::stop();
        self.inner.piper.unload();
        tracing::info!("stopping: speech done after {} ms", began.elapsed().as_millis());
        self.inner.wake.stop();
        tracing::info!("stopping: wake word done after {} ms", began.elapsed().as_millis());
        self.inner.service.supervisor().stop_for_exit();
        tracing::info!("stopping: model servers done after {} ms", began.elapsed().as_millis());
    }

    /// The program is ending: the volumes that were turned down come back first.
    pub fn quit(&self) {
        self.inner.wake.stop();
        self.inner.ducker.quit();
    }

    /// T33.1: the neural voices, for the settings window.
    pub fn reply_voices(&self) -> Arc<super::piper_host::Piper> {
        self.inner.piper.clone()
    }

    /// T33.1: "Listen" next to a voice. Blocking.
    pub fn preview_voice(&self, id: &str) -> Result<(), String> {
        super::speak::preview(&self.inner.piper, id, self.inner.service.speech_style())
    }

    /// T32.1: the wake word, for the settings window and the tray.
    pub fn wake(&self) -> &Wake {
        &self.inner.wake
    }

    /// A detection is the same request as the voice key, but it never ends a recording that runs. Twice a second the
    /// wake word hears what is going on (a note, a full-screen game, "Check voice").
    fn start_wake(&self) {
        // T78.1: the timers end by the clock of the PC, so a sleep does not shift them; those that ended while Aisana
        // was off are told once, together.
        let weak = Arc::downgrade(&self.inner);
        self.inner.handle.spawn(async move {
            let mut started = false;
            loop {
                tokio::time::sleep(Duration::from_secs(1)).await;
                let Some(inner) = weak.upgrade() else { break };
                if !std::mem::replace(&mut started, true) {
                    inner.timers_missed(unix_ms());
                }
                for timer in inner.timers.tick(unix_ms()) {
                    inner.timer_over(&timer);
                }
            }
        });
        // M52: the alarms of this PC ring, also one that came while the agent was starting.
        let weak = Arc::downgrade(&self.inner);
        self.inner.handle.spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(2)).await;
                let Some(inner) = weak.upgrade() else { break };
                for alarm in inner.alarms.due(unix_ms()) {
                    let body = alarm.label.clone().unwrap_or_else(|| alarm.clock());
                    inner.agent.push_notification(crate::proto::NotifyReq { title: "Alarm".into(), body: Some(body), level: Some(crate::model::NotifLevel::Info), source: Some("voice".into()) });
                }
            }
        });
        let weak = Arc::downgrade(&self.inner);
        self.inner.wake.on_wake(Arc::new(move |woken| {
            let Some(inner) = weak.upgrade() else { return };
            // T70.12: the name itself takes the place of a silent request.
            if !woken.weak {
                inner.drop_hushed();
            }
            // T43.2: while a continuation is waited for the name is part of what is being recorded: starting again
            // would cut off the beginning of the command. T68.3: otherwise the name while the PC listens restarts that
            // same request; there is never a second one.
            let state = inner.driver().state();
            let again = state.phase == Phase::Listening && state.follow.is_none() && state.source == Some(Source::Pc) && !inner.dictating();
            let free = matches!(state.phase, Phase::Idle | Phase::Done(_) | Phase::Failed(_));
            // A weak form neither restarts a request nor interrupts anything.
            let weak_refused = woken.weak && (!free || super::speak::is_speaking() || inner.checking.load(Ordering::SeqCst) || inner.training.lock().unwrap().is_some());
            if !weak_refused && (again || free) {
                mic::log_line(if woken.weak { "wake word (weak)" } else { "wake word" });
                let weak = woken.weak;
                // T70.10: the recording that opens now goes on from the stream of the wake word.
                let sound = woken.before.clone();
                *inner.woken.lock().unwrap() = Some(woken);
                if weak {
                    let id = format!("{:016x}", rand::random::<u64>());
                    *inner.hush.lock().unwrap() = Some(id.clone());
                    *PC_STARTED.lock().unwrap() = Some(Instant::now());
                    inner.dictation_request.store(false, Ordering::SeqCst);
                    inner.dictation_translate.store(false, Ordering::SeqCst);
                    inner.driver().handle_event(Event::Start { id, source: Source::Pc });
                } else if again {
                    *inner.named.lock().unwrap() = None;
                    inner.driver().handle_event(Event::NameAgain);
                } else {
                    inner.dictation_request.store(false, Ordering::SeqCst);
                    inner.dictation_translate.store(false, Ordering::SeqCst);
                    inner.pressed(Pressed::Main);
                }
                // T70.12: the second recognition, if a language of speech needs it, loads beside the phrase.
                let (main, others) = inner.speech_langs();
                let languages: Vec<String> = std::iter::once(main).chain(others).collect();
                inner.service.supervisor().preload_second(&languages);
                // T48.3b: the sound with the name goes in front of the command and is recognised with it.
                // T70.10: always, so that no word said in one breath with the name is missing; the setting `name_check`
                // says whether a text without the name is dropped.
                let strict = inner.service.settings().name_check;
                if !sound.is_empty() && inner.driver().prepend(&sound) {
                    *inner.named.lock().unwrap() = inner.driver().state().id.map(|id| (id, sound.len(), strict));
                }
                // No recording was opened (no microphone is asked for): the stream is not kept for a later one.
                inner.woken.lock().unwrap().take();
            }
        }));
        let weak = Arc::downgrade(&self.inner);
        self.inner.handle.spawn(async move {
            loop {
                // Often enough to listen for "stop" soon after a reading begins (T34.2).
                tokio::time::sleep(Duration::from_millis(250)).await;
                let Some(inner) = weak.upgrade() else { break };
                let speaking = super::speak::is_speaking();
                let around = if speaking || inner.wake.settings().enabled {
                    Surroundings {
                        speaking,
                        voice_on: inner.sink_on.load(Ordering::SeqCst),
                        recording_note: inner.agent.notes().status().active,
                        fullscreen: tokio::task::spawn_blocking(crate::lyrics_overlay::foreground_is_fullscreen).await.unwrap_or(false),
                        // M47 (T47.2): a voice training holds the microphone like the check.
                        checking: inner.checking.load(Ordering::SeqCst) || inner.training.lock().unwrap().is_some(),
                        mic: inner.service.microphone(),
                        threshold: inner.service.settings().profile.map(|p| p.kws_threshold),
                    }
                } else {
                    Surroundings::default()
                };
                // Starting and stopping a process is not work for the async threads.
                let wake = inner.wake.clone();
                if let Err(e) = tokio::task::spawn_blocking(move || wake.tick(around)).await {
                    tracing::warn!("wake word: {e}");
                }
            }
        });
    }

    /// M54 (DATA_MODEL 12.2): voice is on, so the window of the island is made ahead, hidden: the first ring then
    /// appears at once, not after the start of a page.
    pub fn island_ahead(&self) -> bool {
        is_on(&self.inner.service.status())
    }

    /// The download that a question waits for, in percent, for the island.
    pub fn download_progress(&self) -> Option<u8> {
        *self.inner.download.lock().unwrap()
    }

    /// `voice_stop` of the pill (IPC): the click on the stop button or on the pill ends the recording of the PC at once.
    pub fn stop(&self) {
        let driver = self.inner.driver();
        let s = driver.state();
        mic::log_line("voice_stop from the pill");
        if s.is_hearing() && s.source == Some(Source::Pc) && !too_early() {
            driver.handle_event(Event::AudioEnd);
        }
    }
}

/// T71.3s: the steps of a task of the screen helper go to its card as well as to the island.
struct TaskSteps {
    inner: Arc<dyn super::screenrun::GuideSink>,
    tasks: super::tasks::Tasks,
    /// M72: a step is said in a few words when the answers are spoken at all.
    service: VoiceService,
    language: Arc<dyn Fn() -> String + Send + Sync>,
}

impl super::screenrun::GuideSink for TaskSteps {
    fn event(&self, e: super::screenrun::GuideEvent) {
        // T78.10: the steps of a guide go to its own card and are not read aloud; a recording has none.
        if e.guide {
            if let Some(id) = self.tasks.guide_id().filter(|_| !e.recording) {
                self.tasks.screen_step(&id, e.step, &e.text, e.active);
            }
        } else if let Some(id) = self.tasks.held_id() {
            self.tasks.screen_step(&id, e.step, &e.text, e.active);
            if e.active && !e.text.is_empty() && !cfg!(test) && self.service.settings().speak {
                let (text, hint, style) = (e.text.clone(), (self.language)(), self.service.speech_style());
                std::thread::spawn(move || {
                    super::speak::stop();
                    let _ = super::speak::speak(&text, &hint, style);
                });
            }
        }
        self.inner.event(e);
    }
}

/// How `open_app` of the screen helper and of an agent starts one of `apps` (name and target).
/// T73.10: the one admission to opening a program: the real exe is compared with "Do not touch"; unknown is refused.
pub(super) fn opener(apps: Vec<(String, String)>, runner: Option<Arc<dyn crate::actions::ActionRunner>>, blocked: impl Fn() -> Vec<String> + Send + Sync + 'static) -> super::screenrun::Opener {
    Arc::new(move |name: &str, gate: &dyn Fn() -> Result<(), String>| {
        let (name, program) = apps.iter().find(|a| a.0 == name).cloned().ok_or("That program is not installed")?;
        let exe = crate::installed::exe_of(&program).ok_or(super::screentask::PROTECTED_PROGRAM)?;
        // T73.13: the same list holds exe names and apps of Store.
        let list = blocked();
        if super::screentask::blocked(&exe, "", &list).is_some() || crate::installed::forbidden(&program, &list) {
            return Err(super::screentask::PROTECTED_PROGRAM.into());
        }
        let (action, _) = tool_action(&ToolCall::OpenApp { name: name.clone(), program: program.clone() })?;
        let runner = runner.as_ref().ok_or("Cannot open programs")?;
        // T73.18: the permit of whoever asked, after everything that was looked up.
        gate()?;
        // A program that runs already is brought forward: launched again, it stays behind the window in front and the
        // task would go on in that one (T80, the live check with Notepad).
        if super::winops::switch_app(&program, &name).is_ok() {
            return Ok(());
        }
        runner.run("voice", &action)?;
        // A program started from behind may open behind the window in front (the Calculator did): its window is waited
        // for and brought forward.
        let began = std::time::Instant::now();
        while began.elapsed() < std::time::Duration::from_secs(3) && gate().is_ok() {
            std::thread::sleep(std::time::Duration::from_millis(200));
            if super::winops::switch_app(&program, &name).is_ok() {
                break;
            }
        }
        Ok(())
    })
}

/// M72: runs a task beside the voice requests, so that "stop" can be said meanwhile; how it ends comes back as a question
/// or as an answer of the island.
fn start_task(
    screen: Arc<super::screenrun::ScreenRun>,
    data: super::screentask::TaskData,
    apps: Vec<(String, String)>,
    runner: Arc<dyn crate::actions::ActionRunner>,
    asker: LlamaAsker,
    driver: Driver,
    tasks: super::tasks::Tasks,
    handle: &tokio::runtime::Handle,
) -> Result<(), String> {
    if !screen.claim_task() {
        return Err("A task is already running".into());
    }
    start_claimed(screen, data, apps, runner, asker, driver, tasks, handle);
    Ok(())
}

/// The same for a task whose claim of the screen is already held.
#[allow(clippy::too_many_arguments)]
fn start_claimed(screen: Arc<super::screenrun::ScreenRun>, data: super::screentask::TaskData, apps: Vec<(String, String)>, runner: Arc<dyn crate::actions::ActionRunner>, asker: LlamaAsker, driver: Driver, tasks: super::tasks::Tasks, handle: &tokio::runtime::Handle) {
    // The card of the request stays in progress until the task ends. T73.13: a task that goes on keeps its own card.
    let mut data = data;
    if data.card.is_empty() {
        data.card = driver.state().id.unwrap_or_else(|| format!("{:016x}", rand::random::<u64>()));
    }
    let card = data.card.clone();
    tasks.hold(&card, true);
    let owner = Arc::downgrade(&screen);
    screen.set_opener(opener(apps.clone(), Some(runner), move || owner.upgrade().map(|s| s.blocked_apps()).unwrap_or_default()));
    handle.spawn(async move {
        use super::screentask::Outcome;
        let names: Vec<String> = apps.into_iter().map(|a| a.0).collect();
        let began = Instant::now();
        let outcome = screen.run_task(data, &names, &asker).await;
        // A task that ends at once would be published before "working on it" and then be covered by it.
        tokio::time::sleep(Duration::from_millis(300).saturating_sub(began.elapsed())).await;
        let id = card;
        tasks.hold(&id, false);
        let event = match outcome {
            Outcome::Confirm(ask) => Event::Propose { id: id.clone(), call: super::pipeline::screen_question(&ask) },
            end => {
                let offer = screen.offer_of(&end, &id);
                let reply = super::screentask::reply_of(end);
                let args = reply.args.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
                Event::Announce { id: id.clone(), text: reply.text, key: ReplyKey { key: reply.key, args }, offer }
            }
        };
        driver.handle_event(event);
    });
}

/// T80.0: a task of the smart mode beside the requests: the card of the request waits for how it ends.
/// The answer of the request itself: a task already running takes the words as a change of it, and a question waits.
fn start_smart(smart: Arc<crate::smart::Smart>, request: String, question: bool, hub: Arc<crate::mcp::Hub>, driver: Driver, tasks: super::tasks::Tasks, handle: &tokio::runtime::Handle) -> Result<String, String> {
    let Some(ticket) = smart.begin() else {
        if question {
            return Err("A task is already running".into());
        }
        smart.steer(crate::smart::Word::Change, &request);
        return Ok(super::status::encode(&answer("voice.reply.smart_noted", None, "Noted")));
    };
    let card = driver.state().id.unwrap_or_else(|| format!("{:016x}", rand::random::<u64>()));
    let front = super::winops::remembered_front().map(|f| f.0);
    // Held from here: the end of the request itself must not end the card.
    tasks.hold(&card, true);
    let teller = driver.clone();
    // Words for the island while the task goes on: that it waits for the person.
    let tell = Box::new(move |said: crate::smart::Said| {
        let key = ReplyKey { key: said.key, args: said.args.into_iter().collect() };
        teller.handle_event(Event::Announce { id: format!("{:016x}", rand::random::<u64>()), text: said.text, key, offer: None });
    });
    handle.spawn(async move {
        let began = Instant::now();
        let ended = smart.task(ticket, &card, &request, hub, front, tell).await;
        // One that ends at once would come before the end of its own request.
        tokio::time::sleep(Duration::from_millis(300).saturating_sub(began.elapsed())).await;
        tasks.hold(&card, false);
        let key = ReplyKey { key: ended.said.key, args: ended.said.args.clone().into_iter().collect() };
        driver.handle_event(Event::Announce { id: card.clone(), text: ended.said.text, key, offer: None });
        tasks.smart_end(&card, ended.state, &ended.line.text, ended.line.key, ended.line.args, ended.done, ended.retry);
    });
    Ok(super::status::encode(&answer("voice.reply.task_started", None, "Working on it")))
}

/// T78.10: what runs beside the requests until the person ends it.
enum GuideWork {
    Guide { goal: String, lang_name: &'static str, asker: LlamaAsker },
    /// `note`: what its card says.
    Record { goal: String, note: String },
}

/// T78.10: a guide or a recording waits for the person for minutes, so it does not hold the request that began it: the
/// name, the voice key and typed words are taken meanwhile. How it ends comes back as the end of that request.
fn start_guide(screen: Arc<super::screenrun::ScreenRun>, claim: super::screenrun::GuideClaim, work: GuideWork, driver: Driver, tasks: super::tasks::Tasks, handle: &tokio::runtime::Handle) {
    let card = driver.state().id.unwrap_or_else(|| format!("{:016x}", rand::random::<u64>()));
    tasks.hold_guide(&card);
    handle.spawn(async move {
        let began = Instant::now();
        let (call, end) = match work {
            GuideWork::Guide { goal, lang_name, asker } => {
                let end = screen.run_guide(claim, &goal, lang_name, &asker).await;
                (ToolCall::Guide { goal }, end)
            }
            GuideWork::Record { goal, note } => {
                let end = screen.run_record(claim, &goal, &note).await;
                (ToolCall::GuideRecord { goal }, end)
            }
        };
        // One that ends at once would come before the end of its own request.
        tokio::time::sleep(Duration::from_millis(300).saturating_sub(began.elapsed())).await;
        tasks.hold(&card, false);
        if end.quiet {
            tasks.cancel(&card);
        } else {
            driver.handle_event(Event::Finished { id: card, call, result: end.result });
        }
    });
}

/// The time of a slow call is over also when the call is cut off.
struct SlowOver(Arc<Mutex<Option<Instant>>>);

impl Drop for SlowOver {
    fn drop(&mut self) {
        *self.0.lock().unwrap() = None;
    }
}

/// The model of the guide: the chat body goes to the local server, the text of the answer comes back. While it thinks the island
/// shows the estimate (the slow path).
struct LlamaAsker {
    sup: crate::ai::supervisor::Supervisor,
    slow_since: Arc<Mutex<Option<Instant>>>,
    slow: Arc<Mutex<super::slowpath::Tracker>>,
    dir: std::path::PathBuf,
}

impl super::screenrun::StepAsker for LlamaAsker {
    fn eta_sec(&self) -> Option<u32> {
        Some(self.slow.lock().unwrap().eta_sec(false))
    }

    fn ask(&self, body: Value) -> BoxFut<Option<String>> {
        let (sup, since, slow, dir) = (self.sup.clone(), self.slow_since.clone(), self.slow.clone(), self.dir.clone());
        Box::pin(async move {
            *since.lock().unwrap() = Some(Instant::now());
            let over = SlowOver(since);
            let started = Instant::now();
            let content = async {
                let (port, key) = sup.ensure_llm().await.ok()?;
                let client = reqwest::Client::builder().timeout(Duration::from_secs(60)).build().ok()?;
                let answer = client
                    .post(format!("http://127.0.0.1:{port}/v1/chat/completions"))
                    .bearer_auth(&key)
                    .header("Content-Type", "application/json")
                    .body(serde_json::to_vec(&body).ok()?)
                    .send()
                    .await
                    .ok()?;
                if !answer.status().is_success() {
                    return None;
                }
                let v: Value = serde_json::from_str(&answer.text().await.ok()?).ok()?;
                sup.touch_llm();
                v.pointer("/choices/0/message/content")?.as_str().map(str::to_string)
            }
            .await;
            drop(over);
            if content.is_some() {
                let mut t = slow.lock().unwrap();
                t.record(started.elapsed().as_millis() as u64);
                t.save(&dir);
            }
            content
        })
    }
}

impl Inner {
    fn driver(&self) -> &Driver {
        self.driver.get().expect("the driver is set in Host::new")
    }

    /// T73.15: "continue" of the card `card`: exactly its task goes on; while another task runs it stays on pause.
    fn resume_card(&self, card: &str) {
        let Some(screen) = self.screen.get().cloned() else { return };
        let Some(data) = screen.claim_paused(Some(card)) else { return };
        *self.last_done.lock().unwrap() = None;
        let apps: Vec<(String, String)> = self.installed.lock().unwrap().iter().map(|a| (a.name.clone(), a.voice_target().to_string())).collect();
        let asker = LlamaAsker { sup: self.service.supervisor().clone(), slow_since: self.slow_since.clone(), slow: self.slow.clone(), dir: self.agent.config_dir().to_path_buf() };
        start_claimed(screen, data, apps, self.agent.runner().clone(), asker, self.driver().clone(), self.tasks.clone(), &self.handle);
    }

    /// M48 (T48.4): the face now; `voice` is the state of the request when it has just changed. The phone gets the
    /// section `face` (the level at most 10 times a second, the progress twice), the windows of the PC the event.
    fn face_step(&self, voice: Option<&'static str>) {
        let now = Instant::now();
        let speaking = super::speak::is_speaking();
        let meter = self.speech_meter.get_or_init(crate::audio::PeakMeter::start);
        meter.set_active(speaking);
        let slow_due = self.face.lock().unwrap().slow_at.is_none_or(|t| now.duration_since(t) >= FACE_SLOW_EVERY);
        // Read outside the lock: the status of voice control and the layout take a moment.
        let slow = slow_due.then(|| {
            let progress = self.service.status().progress.filter(|p| p.total > 0).map(|p| p.done as f32 / p.total as f32);
            let work = progress.or_else(|| self.download.lock().unwrap().map(|p| f32::from(p) / 100.0)).or_else(|| self.wake.status().percent.map(|p| f32::from(p) / 100.0));
            let muted = self.agent.store().get("vars").get("mic.muted").and_then(Value::as_bool).unwrap_or(false);
            let display = self.agent.layout().display;
            let clock = crate::assistant::Local::now();
            (work, muted, display.night, display.sleep_after_sec, clock.hour * 60 + clock.minute)
        });
        let (info, phone, window) = {
            let mut run = self.face.lock().unwrap();
            if let Some(v) = voice {
                run.voice = v;
            }
            if run.voice != "idle" || speaking {
                run.active = now;
            }
            if let Some((work, muted, night, sleep_after, minute)) = slow {
                run.slow_at = Some(now);
                run.work = work;
                run.muted = muted;
                run.sleeping = face::sleeping(&night, minute, now.duration_since(run.active), sleep_after);
            }
            let level = if speaking { crate::audio::music_level(meter.level()) } else { f32::from_bits(self.mic_level.load(Ordering::Relaxed)) };
            let inputs = face::Inputs { voice: run.voice, speaking, work: run.work, muted: run.muted, sleeping: run.sleeping, level };
            run.face.update(&inputs, now);
            let info = run.face.info(&inputs);
            run.info = info;
            let phone = face::due(run.phone, &info, now, face::PHONE_LEVEL_EVERY, face::PHONE_PROGRESS_EVERY);
            let window = face::due(run.window, &info, now, face::WINDOW_LEVEL_EVERY, face::WINDOW_EVERY);
            if phone {
                run.phone = Some((info, now));
            }
            if window {
                run.window = Some((info, now));
            }
            (info, phone, window)
        };
        if phone {
            self.agent.store().set("face", serde_json::to_value(info).unwrap_or(Value::Null));
        }
        if window {
            if let Some(hook) = self.face_hook.lock().unwrap().clone() {
                hook(info);
            }
        }
    }

    fn run_text_tool(&self, id: &str, action: super::texttool::Action, lang: Option<String>, source: Option<String>) -> Result<(), String> {
        let ui_lang = self.language().to_string();
        let last = self.answers.lock().unwrap().last_translation().map(str::to_string).or_else(|| self.agent.voice_translate_to());
        let engine = Arc::new(TextEngine { smart: self.smart.clone(), sup: self.service.supervisor().clone(), ui_lang: ui_lang.clone() });
        if let Some(named) = &lang {
            self.answers.lock().unwrap().translated_into(named);
        }
        self.texts.run(&self.handle, engine, id, action, lang, source, &ui_lang, last.as_deref())
    }
    fn language(&self) -> &'static str {
        crate::tray_text::agent_language(self.agent.layout().display.language.as_deref())
    }

    /// M51, M56: the main language of speech (the language of the interface unless chosen) and the others, if any.
    fn speech_langs(&self) -> (String, Vec<String>) {
        let mut langs = self.service.settings().speech_langs;
        if langs.is_empty() {
            return (self.language().to_string(), Vec::new());
        }
        let main = langs.remove(0);
        langs.retain(|l| *l != main);
        (main, langs)
    }

    /// M51: the language of the phrase of this request: the one it was recognised in, while it is one of the languages
    /// of speech; else the main one.
    fn speech_language(&self) -> String {
        let (main, others) = self.speech_langs();
        self.speech_lang.lock().unwrap().clone().filter(|l| *l == main || others.contains(l)).unwrap_or(main)
    }
    fn table(&self, lang: &str) -> Arc<Table> {
        let mut tables = self.tables.lock().unwrap();
        tables
            .entry(lang.to_string())
            .or_insert_with(|| Arc::new(Table::parse(table_text(lang)).or_else(|_| Table::parse(table_text("en"))).expect("the English table is valid")))
            .clone()
    }

    /// T47.1: the prompt of the recognition for a command: the command words, then the programs of this PC (those with
    /// a button first), the captions of the buttons and what the voice profile corrects.
    fn command_prompt(&self, lang: &str) -> String {
        let (apps, labels) = self.programs_and_captions();
        let parts = super::sttprompt::Parts {
            commands: self.table(lang).stt_prompt(),
            apps,
            labels,
            meant: self.service.settings().profile.map(|p| p.corrections.into_iter().filter(|c| c.lang == lang).map(|c| c.meant).collect()).unwrap_or_default(),
        };
        self.stt_prompt.lock().unwrap().get(&parts)
    }

    /// M51: the prompt of a speaker of several languages: the command words of their tables in turn, within the same
    /// length.
    fn command_prompt_many(&self, main: &str, others: &[String]) -> String {
        let (apps, labels) = self.programs_and_captions();
        // T56.3: only whisper is told words, so those of a language another recognition hears would mislead it.
        let mut told: Vec<&str> = std::iter::once(main).chain(others.iter().map(String::as_str)).collect();
        if told.iter().any(|l| !self.service.supervisor().sherpa_for(l)) {
            told.retain(|l| !self.service.supervisor().sherpa_for(l));
        }
        let all = |l: &str| told.contains(&l);
        let parts = super::sttprompt::Parts {
            commands: told[1..].iter().fold(self.table(told[0]).stt_prompt(), |words, l| super::matcher::joined_prompt(&words, &self.table(l).stt_prompt())),
            apps,
            labels,
            meant: self.service.settings().profile.map(|p| p.corrections.into_iter().filter(|c| all(&c.lang)).map(|c| c.meant).collect()).unwrap_or_default(),
        };
        self.stt_prompt.lock().unwrap().get(&parts)
    }
    /// The names of the programs of this PC, those with a button first, and the captions of the buttons.
    fn programs_and_captions(&self) -> (Vec<String>, Vec<String>) {
        let (actions, layout) = (self.agent.actions(), self.agent.layout());
        let buttons: Vec<&crate::model::ButtonItem> = layout
            .pages
            .iter()
            .flat_map(|p| &p.items)
            .filter_map(|i| match i {
                crate::model::LayoutItem::Button(b) => Some(b),
                _ => None,
            })
            .collect();
        let launched: Vec<String> = buttons
            .iter()
            .filter_map(|b| match b.action_id.as_ref().and_then(|id| actions.actions.get(id)) {
                Some(Action::Launch { program, .. }) => Some(program.to_lowercase()),
                _ => None,
            })
            .collect();
        let mut apps: Vec<(bool, String)> = self.installed.lock().unwrap().iter().map(|a| (!launched.contains(&a.program.to_lowercase()), a.name.clone())).collect();
        apps.sort();
        (apps.into_iter().map(|(_, name)| name).collect(), buttons.iter().filter_map(|b| b.label.clone()).collect())
    }

    /// The double Ctrl starts a dictation; a single tap of Ctrl ends the one that is listening.
    #[cfg(windows)]
    fn ctrl_pressed(&self, c: super::winkeys::Ctrl) {
        use super::winkeys::Ctrl;
        let state = self.driver().state();
        let listening_dictation = state.phase == Phase::Listening && state.source == Some(Source::Pc) && self.dictation_request.load(Ordering::SeqCst);
        match c {
            Ctrl::Double if !listening_dictation => self.start_dictation(false),
            // T62.F: the double Shift starts a dictation with translation; while one listens, it ends it.
            Ctrl::DoubleShift if !listening_dictation => self.start_dictation(true),
            Ctrl::DoubleShift if !too_early() => self.driver().handle_event(Event::AudioEnd),
            Ctrl::Tap if listening_dictation && !too_early() => self.driver().handle_event(Event::AudioEnd),
            // T54.6: a held chord let go: the recording ends now; a short press stays an ordinary press.
            Ctrl::HoldUp(which, held) => {
                let recording = state.phase == Phase::Listening
                    && state.source == Some(Source::Pc)
                    && match which {
                        super::winkeys::Held::Dictate => listening_dictation,
                        super::winkeys::Held::Main => !self.dictation_request.load(Ordering::SeqCst),
                    };
                if super::hold::on_release(held, recording) == super::hold::Release::EndRecording {
                    self.driver().handle_event(Event::AudioEnd);
                }
            }
            _ => {}
        }
    }

    /// T62.F (DATA_MODEL.md 23): the language the running dictation is translated into: only a dictation started by the trigger with translation is, into the language chosen in the window (English by default).
    fn translate_target(&self) -> Option<String> {
        self.dictation_translate.load(Ordering::SeqCst).then(|| dictation::translate_target(self.agent.voice_translate_to().as_deref()).to_string())
    }

    /// Starts a request of the PC whose phrase is typed as it is (after the `clean` pass), whatever it sounds like.
    fn start_dictation(&self, translate: bool) {
        let state = self.driver().state();
        match (&state.phase, state.source) {
            (Phase::Idle | Phase::Done(_) | Phase::Failed(_), _) => {
                self.dictation_translate.store(translate, Ordering::SeqCst);
                self.dictation_request.store(true, Ordering::SeqCst);
                self.pressed(Pressed::Main);
            }
            // A dictation that is listening ends with the next press of its chord.
            (Phase::Listening, Some(Source::Pc)) if self.dictation_request.load(Ordering::SeqCst) => self.pressed(Pressed::Main),
            _ => {}
        }
    }

    /// T26.7: looks at the active program and the selection when the island opens by voice - only if the user turned it on.
    fn refresh_chips(&self) {
        self.chips.lock().unwrap().clear();
        if !self.agent.voice_context_enabled() {
            return;
        }
        let (chips, vision) = (self.chips.clone(), self.service.vision_installed());
        self.handle.spawn(async move {
            let found = tokio::task::spawn_blocking(move || super::context::chips_json(&super::context::chips(&super::context::snapshot(vision)))).await.unwrap_or_default();
            *chips.lock().unwrap() = found;
        });
    }

    fn pressed(&self, p: Pressed) {
        // "Check voice" and the voice training hold the microphone.
        if self.checking.load(Ordering::SeqCst) || self.training.lock().unwrap().is_some() {
            return;
        }
        if p == Pressed::Dictate {
            return self.start_dictation(false);
        }
        if p == Pressed::DictateTranslate {
            return self.start_dictation(true);
        }
        if p == Pressed::Esc {
            // T73.22: the Esc a button of ours sends is not the person's.
            if super::commandgate::was_our_esc() {
                return;
            }
            super::speak::stop();
            // T80.9: the island takes this as it takes any other end of a conversation by the person.
            if self.smart_under_pointer.load(Ordering::SeqCst) {
                self.dismissals.fetch_add(1, Ordering::SeqCst);
            }
        }
        // T70.12: a key is a request of its own: a silent one is given up first.
        self.drop_hushed();
        let state = self.driver().state();
        mic::log_line(&format!("hotkey {p:?} phase={:?}", std::mem::discriminant(&state.phase)));
        let event = match p {
            Pressed::Main => press_event(&state, format!("{:016x}", rand::random::<u64>())),
            Pressed::Esc => esc_event(&state),
            Pressed::Enter => enter_event(&state),
            Pressed::Dictate | Pressed::DictateTranslate => None,
        };
        if let Some(e) = event {
            if e == Event::AudioEnd && too_early() {
                mic::log_line("end ignored: too early");
                return;
            }
            if matches!(e, Event::Start { .. }) {
                *PC_STARTED.lock().unwrap() = Some(Instant::now());
                self.refresh_chips();
            }
            self.driver().handle_event(e);
        }
        // T78.10: Esc ends the guide, not only its card.
        if p == Pressed::Esc && self.screen.get().is_some_and(|s| esc_stops_guide(&state, s.is_guiding(), s.task_running())) {
            self.stop_guide();
        }
    }

    /// T78.10: ends the guide or the recording without a word; a new request is taken at once.
    fn stop_guide(&self) {
        if self.screen.get().is_some_and(|s| s.stop_guide()) {
            super::speak::stop();
            self.set_aux(&self.driver().state());
        }
    }

    /// T78.1: what the windows of this PC show and change.
    fn say_of(&self, key: &str, args: &[(&str, &str)]) -> String {
        crate::automations::words::say(&self.speech_language(), key, args).unwrap_or_default()
    }

    /// T78.1: one message about every timer that ended while Aisana was not running.
    fn timers_missed(&self, now_ms: u64) {
        let now = crate::assistant::Local::now();
        let said: Vec<String> = self
            .timers
            .take_missed(now_ms)
            .iter()
            .map(|t| {
                let at = crate::assistant::Local::from_minutes(now.minutes() - ((now_ms / 60_000).saturating_sub(t.ends_at / 60_000)) as i64);
                self.say_of("voice.reply.timer_missed", &[("name", &t.name()), ("time", &format!("{:02}:{:02}", at.hour, at.minute))])
            })
            .collect();
        if !said.is_empty() {
            self.agent.push_notification(crate::proto::NotifyReq { title: "Timer".into(), body: Some(said.join("; ")), level: Some(crate::model::NotifLevel::Info), source: Some("voice".into()) });
        }
    }

    /// The notification of a timer that ended, and its name aloud when the answers are spoken.
    fn timer_over(self: &Arc<Self>, timer: &super::timers::Timer) {
        let body = timer.label.clone().unwrap_or_else(|| if timer.total_sec % 60 == 0 { format!("{} min", timer.total_sec / 60) } else { super::timers::clock(timer.total_sec) });
        let lang = self.speech_language();
        // T65.7: a Russian voice must not read Kazakh.
        let silent = cfg!(test) || !self.service.status().speak || lang == "kk" && self.piper.voice_for("kk").is_none() && super::speak::voices_of("kk") == 0;
        let (text, style) = (self.say_of("voice.reply.timer_done", &[("name", &timer.name())]), self.service.speech_style());
        let held = self.dictating();
        let inner = self.clone();
        let notify = move || {
            inner.agent.push_notification(crate::proto::NotifyReq { title: "Timer".into(), body: Some(body.clone()), level: Some(crate::model::NotifLevel::Info), source: Some("voice".into()) });
        };
        if !held && silent {
            notify();
            return;
        }
        let inner = self.clone();
        std::thread::spawn(move || {
            // T78.19: one timer after another, and never over an answer, a recording or a dictation.
            static TURN: Mutex<()> = Mutex::new(());
            let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
            let say = (!silent).then_some(move || {
                if let Err(e) = super::speak::answer(&text, &lang, style) {
                    tracing::warn!("saying that a timer ended: {e}");
                }
                std::thread::sleep(Duration::from_millis(500));
                wait_while(super::speak::is_speaking, TIMER_WAITS);
            });
            tell_timer(held, || inner.busy_for_a_timer(), notify, say);
        });
    }

    /// Whether something is being said, heard, recorded or done: a timer's name waits for it.
    fn busy_for_a_timer(&self) -> bool {
        super::speak::is_speaking()
            || self.dictating()
            || self.agent.notes().status().active
            || self.agent.show_recording()
            || !matches!(self.driver().state().phase, super::pipeline::Phase::Idle | super::pipeline::Phase::Done(_) | super::pipeline::Phase::Failed(_))
    }

    fn drop_hushed(&self) {
        if self.hush.lock().unwrap().is_some() {
            self.driver().handle_event(Event::Cancel);
            *self.hush.lock().unwrap() = None;
        }
    }

    fn set_aux(&self, state: &State) {
        #[cfg(windows)]
        if let Some(h) = self.hotkeys.lock().unwrap().as_ref() {
            let (esc, enter) = aux_for(state);
            let esc = esc || self.smart_under_pointer.load(Ordering::SeqCst) || self.screen.get().is_some_and(|s| s.is_guiding() && !s.task_running());
            h.set_aux(esc, enter);
        }
        #[cfg(not(windows))]
        let _ = state;
    }

    /// The plate of a reminder (DATA_MODEL.md 13.7): the pill shows its text for 5 s, unless a voice request is running.
    fn remind_plate(self: &Arc<Self>, text: &str) {
        self.plate(text, false, 5);
    }

    /// A line on the pill for `secs` seconds; with `actions` the PC window offers what can be done with the answer (T26.3).
    fn plate(self: &Arc<Self>, text: &str, actions: bool, secs: u64) {
        self.plate_with(text, if actions { super::followup::ACTIONS.to_vec() } else { Vec::new() }, secs);
    }

    /// `plate` with the buttons of its own.
    fn plate_with(self: &Arc<Self>, text: &str, buttons: Vec<&'static str>, secs: u64) {
        if is_active(&self.driver().state().phase) {
            return;
        }
        // A fixed phrase is translated by the window ("Copied: paste with Ctrl+V"); a free text is shown as it is.
        let (text, key, args) = match super::status::decode(text) {
            Some((key, args, plain)) => (plain, Some(key), args),
            None => (text.to_string(), super::pipeline::executor_key(text), Default::default()),
        };
        let text = text.as_str();
        let info = move |state: &'static str, reply: Option<String>| VoiceInfo {
            state,
            id: reply.is_some().then(|| "0000000000000000".to_string()),
            source: reply.is_some().then_some(Source::Pc),
            heard: None,
            reply_key: key.filter(|_| reply.is_some()),
            reply_args: if reply.is_some() { args.clone() } else { Default::default() },
            reply,
            lang: None,
            confirm: None,
            activity: None,
            follow_ms: None,
            actions: if state == "done" { buttons.clone() } else { Vec::new() },
            understood: None,
            executing: false,
            card: None,
            choices: None,
        };
        self.show(&info("done", Some(text.chars().take(200).collect())), 0.0);
        let weak = Arc::downgrade(self);
        self.handle.spawn(async move {
            tokio::time::sleep(Duration::from_secs(secs)).await;
            if let Some(inner) = weak.upgrade() {
                // A voice request that started meanwhile owns the pill now.
                if !is_active(&inner.driver().state().phase) {
                    inner.show(&info("idle", None), 0.0);
                }
            }
        });
    }

    fn show(&self, info: &VoiceInfo, level: f32) {
        let hotkey = self.service.settings().hotkey;
        if let Some(mut cmd) = pill_cmd(info, &hotkey, level) {
            if let PillCmd::Show(Value::Object(payload)) = &mut cmd {
                let (speech, interface) = (self.speech_language(), self.language());
                let lang = answer_language(info.heard.as_deref(), &speech, interface);
                if lang != interface {
                    payload.insert("lang".into(), json!(lang));
                }
            }
            let pill = self.pill.clone();
            pill_worker(Box::new(move || pill(cmd)));
        }
    }
}

/// The recognition may be ready long before the model. While the model starts (a first start, or another one after a wait
/// that ran out) the request says "loading" and waits for it as long as the start may take; the 20 s of an answer begin
/// when the model is there (T35.6). Without a start to wait for it does nothing.
async fn await_model(sup: &crate::ai::supervisor::Supervisor, driver: &Driver) {
    if !sup.is_up(Server::Llm) && sup.can_start(Server::Llm) {
        driver.handle_event(Event::ModelLoading);
        if sup.ensure_llm().await.is_ok() {
            driver.handle_event(Event::ModelReady);
        }
    }
}

// ---- "Check voice" (T28.3) --------------------------------------------------------------------------------------

pub type CheckProgress = Arc<dyn Fn(&[CheckStep]) + Send + Sync>;

/// Clears `checking`, also when the check is abandoned.
struct Checking(Arc<Inner>);

impl Drop for Checking {
    fn drop(&mut self) {
        self.0.checking.store(false, Ordering::SeqCst);
    }
}

/// What a recording of the check is: the same rule as everywhere (T35.1, T35.5). Zeros are silence; it fails on an error
/// of the device before any sound (`Some`), or when not a single frame came in (`None`).
fn check_recording(broke: Option<String>, recording: Recording) -> Result<Recording, Option<String>> {
    match broke {
        Some(e) if !recording.sound => Err(Some(e)),
        _ if recording.pcm.is_empty() => Err(None),
        _ => Ok(recording),
    }
}

/// A recording of the PC microphone for the check: `max` long, or until the pause after speech when `to_the_pause`.
#[cfg(windows)]
fn record_for_check(wanted: Option<String>, max: Duration, to_the_pause: bool) -> Result<Recording, StepError> {
    // The test input of `capture` (T21.11) stands in for the microphone here too.
    if let Some(bytes) = std::env::var_os("AISANA_VOICE_WAV").and_then(|p| std::fs::read(p).ok()) {
        return Ok(Recording { pcm: bytes.get(44..).unwrap_or_default().to_vec(), level: 0.5, sound: true, speech: true, peak: 1.0 });
    }
    let failed = |e: String| {
        let error_key = if e == msg::NO_MIC { key::NO_MIC } else { key::MIC_UNAVAILABLE };
        StepError { reason: Some(Reason::Mic), error: e, error_key: Some(error_key) }
    };
    let got = Arc::new(Mutex::new(Recording::default()));
    let (tx, rx) = std::sync::mpsc::channel::<Result<(), String>>();
    let (sink, done, broke) = (got.clone(), tx.clone(), tx);
    let microphone = mic::start(
        wanted,
        false,
        move |fed| {
            let mut r = sink.lock().unwrap();
            r.pcm.extend_from_slice(&fed.pcm);
            r.level = r.level.max(fed.level);
            r.peak = r.peak.max(fed.decision.rms);
            r.sound |= fed.decision.rms >= mic::DIGITAL_SILENCE;
            r.speech |= fed.decision.speech_ms > 0;
            if to_the_pause && fed.verdict != Verdict::Continue {
                let _ = done.send(Ok(()));
            }
        },
        move |e| {
            let _ = broke.send(Err(e));
        },
        |_| {},
    )
    .map_err(failed)?;
    let ended = rx.recv_timeout(max);
    drop(microphone);
    let recording = got.lock().unwrap().clone();
    check_recording(ended.ok().and_then(Result::err), recording).map_err(|e| e.map_or_else(|| StepError { reason: Some(Reason::Mic), error: msg::NO_SOUND.into(), error_key: Some(key::NO_SOUND) }, failed))
}

#[cfg(not(windows))]
fn record_for_check(_: Option<String>, _: Duration, _: bool) -> Result<Recording, StepError> {
    Err(StepError::reason(Reason::Mic))
}

// ---- The face "Ring" (M48, T48.4) ------------------------------------------------------------------------------

/// Where the windows of the PC hear of the face (event `face`).
pub type FaceHook = Arc<dyn Fn(FaceInfo) + Send + Sync>;

/// What the slower inputs of the face are read this often.
const FACE_SLOW_EVERY: Duration = Duration::from_millis(500);

struct FaceRun {
    face: Face,
    /// The state of the request published last.
    voice: &'static str,
    /// When anything happened last (a request, a reading): the quiet of `sleep` counts from it.
    active: Instant,
    /// Read every `FACE_SLOW_EVERY`: the share of a download, the muted microphone, sleep.
    slow_at: Option<Instant>,
    work: Option<f32>,
    muted: bool,
    sleeping: bool,
    info: FaceInfo,
    phone: Option<(FaceInfo, Instant)>,
    window: Option<(FaceInfo, Instant)>,
}

impl FaceRun {
    fn new(now: Instant) -> FaceRun {
        FaceRun { face: Face::new(now), voice: "idle", active: now, slow_at: None, work: None, muted: false, sleeping: false, info: FaceInfo::idle(), phone: None, window: None }
    }
}

// ---- The voice training (M47, T47.2) ---------------------------------------------------------------------------

/// Where the window hears of a recording of the training (event `voice-train`).
pub type TrainSink = Arc<dyn Fn(TrainEvent) + Send + Sync>;

/// A session of "Teach Aisana your voice".
pub struct Training {
    session: String,
    lang: &'static str,
    phrases: Vec<TrainPhrase>,
    takes: BTreeMap<u32, Take>,
    dir: std::path::PathBuf,
}

/// One phrase as it was recorded: 16 kHz mono PCM and the RMS of each 100 ms.
#[derive(Debug, Clone, Default)]
struct Take {
    pcm: Vec<u8>,
    rms: Vec<f32>,
    speech: bool,
}

/// A phrase of the training from the PC microphone, until the end of speech or `max`; `on_level` gets the level of each
/// 50 ms.
#[cfg(windows)]
fn record_training(wanted: Option<String>, listen: mic::Listen, max: Duration, on_level: impl Fn(f32) + Send + 'static) -> Result<Take, String> {
    let got = Arc::new(Mutex::new(Take::default()));
    let (tx, rx) = std::sync::mpsc::channel::<Result<(), String>>();
    let (sink, done, broke) = (got.clone(), tx.clone(), tx);
    let microphone = mic::start_as(
        listen,
        wanted,
        false,
        move |fed| {
            let mut t = sink.lock().unwrap();
            t.pcm.extend_from_slice(&fed.pcm);
            t.rms.push(fed.decision.rms);
            t.speech = fed.decision.speech_ms >= super::endpoint::MIN_SPEECH_MS;
            drop(t);
            if fed.verdict != Verdict::Continue {
                let _ = done.send(Ok(()));
            }
        },
        on_level,
        move |e| {
            let _ = broke.send(Err(e));
        },
        |_| {},
    )?;
    let ended = rx.recv_timeout(max);
    drop(microphone);
    let take = got.lock().unwrap().clone();
    match ended {
        Ok(Err(e)) if take.pcm.is_empty() => Err(e),
        _ => Ok(take),
    }
}

#[cfg(not(windows))]
fn record_training(_: Option<String>, _: mic::Listen, _: Duration, _: impl Fn(f32) + Send + 'static) -> Result<Take, String> {
    Err(msg::NO_MIC.into())
}

struct HostCheck {
    inner: Arc<Inner>,
    progress: CheckProgress,
}

impl HostCheck {
    fn record(&self, max: Duration, to_the_pause: bool) -> BoxFut<Result<Recording, StepError>> {
        let wanted = self.inner.service.status().mic;
        Box::pin(async move { tokio::task::spawn_blocking(move || record_for_check(wanted, max, to_the_pause)).await.unwrap_or_else(|_| Err(StepError::reason(Reason::Mic))) })
    }
}

impl CheckPorts for HostCheck {
    fn env(&self) -> (Arc<Table>, Context) {
        Ports::env(&*self.inner)
    }

    fn record_level(&self) -> BoxFut<Result<Recording, StepError>> {
        self.record(Duration::from_secs(3), false)
    }

    fn start_stt(&self) -> BoxFut<Result<(), StepError>> {
        let sup = self.inner.service.supervisor().clone();
        Box::pin(async move { sup.ensure_stt().await.map(|_| ()).map_err(|f| StepError::reason(f.reason)) })
    }

    fn record_phrase(&self) -> BoxFut<Result<Recording, StepError>> {
        self.record(Duration::from_secs(10), true)
    }

    fn transcribe(&self, pcm: Vec<u8>) -> BoxFut<Result<String, StepError>> {
        let (sup, lang) = (self.inner.service.supervisor().clone(), self.inner.language());
        // The check hears a phrase the way a command is heard.
        let words = self.inner.command_prompt(lang);
        Box::pin(async move { sup.transcribe_prompted(&pcm, lang, Some(&words)).await.map_err(|e| sup.failure_of(Server::Stt).map_or_else(|| StepError::text(e, None), |f| StepError::reason(f.reason))) })
    }

    fn ask_model(&self, phrase: String, ctx: Context) -> BoxFut<Result<RawCall, StepError>> {
        let (sup, lang) = (self.inner.service.supervisor().clone(), self.inner.language());
        Box::pin(async move {
            if sup.commands_only() {
                return Err(StepError::text(msg::COMMANDS_ONLY, Some(key::COMMANDS_ONLY)));
            }
            // Starting it waits for `/health`.
            sup.ensure_llm().await.map_err(|f| StepError::reason(f.reason))?;
            let answer = super::llm::ask(&sup, lang, &phrase, &ctx).await;
            answer.map(|(call, _)| call).ok_or_else(|| StepError::text(msg::DIDNT_GET, Some(key::DIDNT_GET)))
        })
    }

    fn progress(&self, steps: &[CheckStep]) {
        (self.progress)(steps);
    }
}

/// T80.20: the answer the PC waits for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Expected {
    /// No question: a phrase is a command until it is none.
    Nothing,
    /// "Yes", "no" or the word of a button of the card with this key.
    YesNo(Option<&'static str>),
    /// A question with buttons ("which one?", "in the morning or in the evening?"): a short answer.
    Choice,
    /// An answer in one's own words ("what to write?", "to whom?").
    Words,
}

impl Expected {
    /// Whether these words of `stt-kkru` are the answer as they stand, so that GigaAM is not asked.
    fn takes(self, heard: &str, tables: &[(String, Arc<Table>)], ui_lang: &str) -> bool {
        match self {
            Expected::YesNo(key) => tables.iter().any(|(lang, table)| super::pipeline::is_yes_or_no(key, table, [ui_lang, lang], heard)),
            Expected::Choice => (1..=2).contains(&heard.split_whitespace().count()),
            Expected::Nothing | Expected::Words => false,
        }
    }
}

/// M51 (DATA_MODEL.md 12.4b): the language a phrase is understood in: the one it was recognised in when its table
/// knows the phrase, else the first other language of speech whose table knows it, else the one found (for the model).
/// M56: the words are a command as they stand: a template of the table, or the name of an action, a button or a
/// program. Nothing is repaired by sound and no model is asked: this decides that the first recognition of the cascade
/// heard enough, so it may miss, but it must not take another language for a command.
pub fn is_command(table: &Table, ctx: &Context, text: &str) -> bool {
    table.starts_known(text) && match table.matches(text) {
        super::matcher::Match::Hit(i) => {
            !matches!(super::tools::validate(&RawCall { tool: i.tool, args: serde_json::Value::Object(i.args) }, ctx), super::tools::Resolved::Reject(_)) || super::guard::named(text, ctx, table).is_some()
        }
        super::matcher::Match::Ambiguous(_) => true,
        super::matcher::Match::None => super::guard::named(text, ctx, table).is_some(),
    }
}

/// T70.11a: a short word the finished recognition puts into another language ("пауза" read as "pausa", English) is
/// still the command of the table line that ended the phrase. True when `heard` is no line as written in its language,
/// `words` is one in `lang`, and both lead to the same call.
pub fn fired_line(heard: &str, spoken: (&Table, &Context), words: &str, lang: (&Table, &Context)) -> bool {
    if spoken.0.is_written_bare(heard) || !lang.0.is_written_bare(words) {
        return false;
    }
    let call = |text: &str, of: (&Table, &Context)| super::pipeline::fast_call(text, of.0, of.1);
    call(heard, spoken).is_some_and(|c| call(words, lang) == Some(c))
}

pub fn pick_language(heard: &str, found: &str, others: &[String], table: impl Fn(&str) -> Option<Arc<Table>>) -> String {
    let knows = |l: &str| table(l).is_some_and(|t| matches!(t.matches(heard), super::matcher::Match::Hit(_)));
    std::iter::once(found).chain(others.iter().map(String::as_str).filter(|o| *o != found)).find(|l| knows(l)).unwrap_or(found).to_string()
}
/// T70.12: whether this request is the silent one.
fn hushed_request(hush: &Mutex<Option<String>>, state: &State) -> bool {
    hush.lock().unwrap().as_ref().is_some_and(|id| state.id.as_ref() == Some(id))
}

/// T70.12: whether this change of a silent request is kept from the user. It ends being silent when it turns out to be
/// a command; its end without one is silent too, unless something older is still on show.
fn stays_silent(hush: &Mutex<Option<String>>, state: &State, idle_shown: bool) -> bool {
    let mut hush = hush.lock().unwrap();
    let Some(id) = hush.as_ref() else { return false };
    let silent = match state.phase {
        Phase::Idle => {
            *hush = None;
            return idle_shown;
        }
        Phase::Executing | Phase::Confirming { .. } | Phase::Done(_) => false,
        _ => state.id.as_ref() == Some(id),
    };
    if !silent {
        *hush = None;
    }
    silent
}

/// T70.12: English words the first recognition wrote in Russian letters are the command of the table they belong to:
/// `(command, language)`. Only a language of speech is asked.
/// T70.12b: after the name (`named`) words that are a command of no table are also compared by their sound.
pub fn translit(heard: &str, tables: &[(String, Arc<Table>)], named: bool) -> Option<(String, String)> {
    let written = tables.iter().find_map(|(lang, table)| table.translit(heard).map(|said| (said.to_string(), lang.clone())));
    if written.is_some() || !named || tables.iter().any(|t| !matches!(t.1.matches(heard), super::matcher::Match::None)) {
        return written;
    }
    tables.iter().find_map(|(lang, table)| table.sounds_like(heard).map(|said| (said.to_string(), lang.clone())))
}

/// T70.12 p. 4a: what a request of a weak form of the name ("асана") may do.
#[derive(Debug, PartialEq, Eq)]
pub enum WeakName {
    /// The name itself is in the text after all: a request like any other.
    Strong,
    /// A command of the tables said in the same phrase.
    Command,
    /// Nothing happens.
    Nothing,
}

/// `said` is the whole text with the name, `command` what is left of it.
pub fn weak_verdict(said: &str, command: &str, forms: &[String], table: &Table, ctx: &Context) -> WeakName {
    if super::namecheck::strong(said, forms) {
        WeakName::Strong
    } else if is_command(table, ctx, command) {
        WeakName::Command
    } else {
        WeakName::Nothing
    }
}

impl Inner {
    /// T80.20: what kind of answer the PC waits for: it decides which recognition hears it.
    fn expected_answer(&self, state: &super::pipeline::State) -> Expected {
        if let super::pipeline::Phase::Confirming { call, .. } = &state.phase {
            return Expected::YesNo(call.key);
        }
        if state.offer.as_ref().is_some_and(|o| Instant::now() < o.until) || schedule_talk::reminder_waits(&self.schedule_asked) {
            return Expected::Choice;
        }
        match self.agent.mcp().open_question() {
            Some(q) if q.words => Expected::Words,
            Some(q) => Expected::YesNo(q.key),
            None if self.screen.get().is_some_and(|s| s.chat_waits() || s.pick_waits()) || schedule_talk::waits(&self.schedule_asked) => Expected::Words,
            None => Expected::Nothing,
        }
    }

    /// T76.9: whether anything asked by the PC waits for its answer.
    fn question_waits(&self, state: &super::pipeline::State) -> bool {
        state.offer.is_some() || self.screen.get().is_some_and(|s| s.chat_waits() || s.pick_waits()) || schedule_talk::waits(&self.schedule_asked)
    }

    /// Nothing waits for an answer any more: the question about a chat, a folder or a schedule is over.
    fn forget_asked(&self) {
        if let Some(screen) = self.screen.get() {
            screen.forget_question();
        }
        *self.schedule_asked.lock().unwrap() = None;
    }
}

impl Ports for Inner {
    fn open_settings(&self, target: &'static str) {
        if let Some(open) = self.settings.get() {
            open(target);
        }
    }

    fn download_smart(&self) {
        self.service.smart_download();
    }

    fn smart_offered(&self) {
        self.smart.offered();
    }

    fn steer(&self, word: crate::smart::Word, said: &str) {
        // T80.7: "stop" is one signal: it also reaches into the step that runs.
        if let (crate::smart::Word::Stop, Some(screen)) = (word, self.screen.get()) {
            screen.stop_task();
        }
        self.smart.steer(word, said);
    }

    fn smart_answer(&self, ask: &str, answer: &crate::mcp::ToQuestion) {
        self.agent.mcp().say(ask, answer);
    }

    fn offered(&self, offer: Option<&super::choices::Offer>) {
        self.tasks.choices(offer.map(|o| (o.card.as_str(), &o.choices)));
        let Some(offer) = offer else { return };
        let (driver, ask, wait) = (self.driver().clone(), offer.choices.ask.clone(), offer.until.saturating_duration_since(Instant::now()));
        std::thread::spawn(move || {
            std::thread::sleep(wait);
            driver.handle_event(Event::OfferOver { ask });
        });
    }

    fn env(&self) -> (Arc<Table>, Context) {
        // M51: the table of the language the phrase was understood in.
        let speech = self.speech_language();
        let lang = speech.as_str();
        let mut ctx = build_context(lang, &self.agent.actions(), &self.agent.layout(), &self.installed.lock().unwrap());
        let (installed, on) = (self.service.vision_installed(), self.agent.voice_context_enabled());
        ctx.vision_ready = installed && on;
        ctx.vision_off = installed && !on;
        ctx.ui_lang = self.language().to_string();
        ctx.heavy = fresh_heavy(&self.heavy);
        ctx.ha = self.agent.ha_voice_entities();
        ctx.no_reply = self.answers.lock().unwrap().fresh(Instant::now()).is_none();
        ctx.weather_place = self.agent.store().get("weather").get("place").and_then(|p| p.as_str()).map(str::to_string);
        ctx.guide_running = self.screen.get().is_some_and(|s| s.is_running());
        ctx.guide_recording = self.screen.get().is_some_and(|s| s.is_recording());
        ctx.chat_waits = self.screen.get().is_some_and(|s| s.chat_waits());
        ctx.pick_waits = self.screen.get().is_some_and(|s| s.pick_waits());
        ctx.timers = self.timers.running();
        ctx.schedule_waits = schedule_talk::waits(&self.schedule_asked);
        ctx.reminder_asks = schedule_talk::reminder_waits(&self.schedule_asked);
        ctx.folder_front = super::winops::remembered_front().is_some_and(|(_, folder)| folder);
        // T29.P: the page a phone shows; without a phone, the page the voice went to last.
        ctx.current_page = self.agent.voice().shown_page().or_else(|| self.current_page.lock().unwrap().clone());
        ctx.speech_interrupted = self.interrupted.load(Ordering::SeqCst);
        ctx.lyrics_open = self.agent.lyrics_open();
        ctx.show_recording = self.agent.show_recording();
        ctx.smart_coming = self.service.smart_coming();
        ctx.smart_left = self.service.smart_left_bytes();
        ctx.smart = self.smart.on();
        ctx.smart_task = self.smart.running();
        ctx.smart_question = self.agent.mcp().open_question();
        ctx.smart_offer = self.smart.offer_due();
        ctx.lists = self.agent.assistant().lists().into_iter().map(|l| l.name).collect();
        ctx.last_done = self.last_done.lock().unwrap().clone();
        (self.table(lang), ctx)
    }

    fn dictating(&self) -> bool {
        self.dictation_request.load(Ordering::SeqCst) || dictation_waiting(*self.dictate_until.lock().unwrap(), Instant::now())
    }

    /// T72.7: the words so far, recognised the way a dictation is (the languages of speech of the wake word). Not
    /// asked while the recognition is not in the memory: the warm-up of the request loads it, and waiting here would only delay.
    fn partial(&self, pcm: Vec<u8>) -> BoxFut<Option<String>> {
        let sup = self.service.supervisor().clone();
        if !sup.is_up(Server::Stt) || pcm.len() < super::MAX_CHUNK_BYTES {
            return Box::pin(async { None });
        }
        let (main, others) = self.speech_langs();
        Box::pin(async move {
            let raw = if others.is_empty() {
                sup.transcribe_prompted(&pcm, main.as_str(), None).await.ok()?
            } else {
                sup.transcribe_among(&pcm, &main, &others, None, &|_, _| false).await.ok()?.text
            };
            let raw = super::transcript::collapse_repeats(&raw);
            (!super::hallucination::is_invented(&raw)).then_some(raw)
        })
    }

    fn draft(&self, id: String, text: String) {
        let hook = self.draft_notify.lock().unwrap().clone();
        if let Some(hook) = hook {
            hook(VoiceDraft { id, text });
        }
    }

    fn quick_command(&self, pcm: Vec<u8>) -> BoxFut<bool> {
        let sup = self.service.supervisor().clone();
        if !sup.is_up(Server::Stt) {
            return Box::pin(async { false });
        }
        let (main, others) = self.speech_langs();
        let tables: Vec<(String, Arc<Table>)> = std::iter::once(&main).chain(&others).map(|l| (l.clone(), self.table(l))).collect();
        let (actions, layout, installed) = (self.agent.actions(), self.agent.layout(), self.installed.lock().unwrap().clone());
        // T70.10: a request of the wake word begins with the name, which is not part of the command.
        let id = self.driver().state().id;
        let named = self.named.lock().unwrap().as_ref().filter(|n| Some(&n.0) == id.as_ref()).map(|n| n.2);
        let forms: Vec<String> = tables.iter().flat_map(|t| t.1.wake_forms()).cloned().collect();
        let fired = self.fired.clone();
        Box::pin(async move {
            let Some((text, language)) = sup.hear_first(&pcm, &main, &others).await else { return false };
            let mut heard = super::transcript::collapse_command(&text);
            if let Some(strict) = named {
                match super::namecheck::strip(&heard, &forms) {
                    Some(command) => heard = command,
                    None if strict => return false,
                    None => {}
                }
            }
            let (mut heard, mut language) = translit(&heard, &tables, named.is_some()).unwrap_or((heard, language));
            let ends = |heard: &str, language: &str| tables.iter().find(|t| t.0 == language).is_some_and(|(lang, table)| super::safety::ends_early(heard, table, &build_context(lang, &actions, &layout, &installed)));
            let mut whole = ends(&heard, &language);
            // T70.12: after the name the other languages are heard at once, when their recognition is in the memory.
            if !whole && named.is_some() && !others.is_empty() && sup.second_is_up() {
                let strip = |text: &str| {
                    let text = super::transcript::collapse_command(text);
                    super::namecheck::strip(&text, &forms).or_else(|| (named == Some(false)).then_some(text))
                };
                let command = |text: &str, language: &str| strip(text).is_some_and(|c| ends(&c, language));
                if let Ok(said) = sup.transcribe_command_among(&pcm, &main, &others, None, &command).await {
                    if let Some(command) = strip(&said.text).filter(|c| ends(c, &said.language)) {
                        (heard, language, whole) = (command, said.language, true);
                    }
                }
            }
            if let (true, Some(id)) = (whole, id) {
                *fired.lock().unwrap() = Some((id, language, heard));
            }
            whole
        })
    }

    fn after_name(&self, pcm: Vec<u8>, again: bool) -> BoxFut<Option<bool>> {
        let sup = self.service.supervisor().clone();
        let (main, others) = self.speech_langs();
        let tables: Vec<(String, Arc<Table>)> = std::iter::once(&main).chain(&others).map(|l| (l.clone(), self.table(l))).collect();
        let (actions, layout, installed) = (self.agent.actions(), self.agent.layout(), self.installed.lock().unwrap().clone());
        let forms: Vec<String> = tables.iter().flat_map(|t| t.1.wake_forms()).cloned().collect();
        let (fired, id) = (self.fired.clone(), self.driver().state().id);
        let strict = self.service.settings().name_check;
        Box::pin(async move {
            if !sup.is_up(Server::Stt) && sup.can_start(Server::Stt) {
                let _ = sup.ensure_stt().await;
            }
            let (text, language) = sup.hear_first(&pcm, &main, &others).await?;
            let heard = super::transcript::collapse_command(&text);
            let read = |heard: &str, language: &str| -> Option<bool> {
                // A name that was heard as something else: two words or more still hold a command.
                // T70.12: the second recognition leaves the name out or bends it ("What time is it?"): a whole command
                // counts without it, as the finished phrase does when the name is not asked for.
                let command = match super::namecheck::strip(heard, &forms) {
                    Some(command) => command,
                    None if heard.split_whitespace().count() < 2 => return None,
                    None if strict => return Some(false),
                    None => heard.to_string(),
                };
                if command.is_empty() {
                    return None;
                }
                let (command, language) = translit(&command, &tables, true).unwrap_or_else(|| (command, language.to_string()));
                let whole = tables.iter().find(|t| t.0 == language).is_some_and(|(lang, table)| super::safety::ends_early(&command, table, &build_context(lang, &actions, &layout, &installed)));
                if let (true, Some(id)) = (whole, id.clone()) {
                    *fired.lock().unwrap() = Some((id, language, command));
                }
                Some(whole)
            };
            let found = read(&heard, &language);
            // T70.11: the first recognition hears the main language only ("volume up" as Russian words). The second look
            // goes through all the languages, as the recognition of the finished phrase does.
            // T70.12: with that recognition in the memory the first look already goes through them.
            if (again || sup.second_is_up()) && found != Some(true) && !others.is_empty() {
                let command = |text: &str, language: &str| read(&super::transcript::collapse_command(text), language) == Some(true);
                if let Ok(said) = sup.transcribe_command_among(&pcm, &main, &others, None, &command).await {
                    if read(&super::transcript::collapse_command(&said.text), &said.language) == Some(true) {
                        return Some(true);
                    }
                }
            }
            found
        })
    }

    fn transcribe(&self, pcm: Vec<u8>) -> BoxFut<Result<String, String>> {
        let (sup, driver) = (self.service.supervisor().clone(), self.driver().clone());
        // M51 (DATA_MODEL.md 12.4b): the languages of speech; a dictation is in the main one.
        let (main, others) = self.speech_langs();
        let lang = main.clone();
        // A dictation spells the words of the dictionary and, in `clean` mode, goes through the model (13.1).
        // T72.7: the words of the orb of the field are only written down: no translation, no tidying by the model.
        let draft = driver.state().listen == Some(super::pipeline::ListenMode::Draft);
        let dictating = self.dictating() || draft;
        let settings = self.dictation.lock().unwrap().clone();
        // T62.5: where the dictation is translated to; never without the model.
        let translate_to = self.translate_target().filter(|_| !sup.commands_only() && !draft);
        let missed = self.translate_missed.clone();
        missed.store(false, Ordering::SeqCst);
        // T32.H.2: a command is recognised with the words of frequent commands to expect (of both languages, M51).
        let words = if others.is_empty() { self.command_prompt(&main) } else { self.command_prompt_many(&main, &others) };
        let main_table = self.table(&main);
        let tables: Vec<(String, Arc<Table>)> = std::iter::once(&main).chain(&others).map(|l| (l.clone(), self.table(l))).collect();
        let chosen = self.speech_lang.clone();
        let fired = self.fired.clone();
        // M51: the journal keeps the recording only while it is on.
        let (phrases, keep) = (self.phrases.clone(), self.service.settings().keep_phrases);
        // T48.3b: only the first recording of a request of the wake word begins with the name (not the answer to a question).
        let (named, strict) = self.named.lock().unwrap().take().filter(|n| driver.state().id.as_ref() == Some(&n.0)).map_or((None, false), |(_, len, strict)| (Some(len), strict));
        let forms: Vec<String> = main_table.wake_forms().iter().chain(tables.iter().skip(1).flat_map(|t| t.1.wake_forms())).cloned().collect();
        let journal = keep.then(|| super::phrases::dir(self.agent.config_dir()));
        // M47 (T47.2): what this voice is steadily heard as is put right (a command only, never a dictation).
        let corrections = self.service.settings().profile.map(|p| p.corrections).unwrap_or_default();
        // T70.12: a request of a weak form of the name does a command of the tables or nothing.
        let weak = hushed_request(&self.hush, &driver.state());
        let hush = self.hush.clone();
        // M56: what the cascade needs to tell a command of each language (T80.20: also of one language, GigaAM is asked
        // only for what is none).
        let contexts: Vec<(String, Context)> = {
            let (actions, layout, installed, ha) = (self.agent.actions(), self.agent.layout(), self.installed.lock().unwrap().clone(), self.agent.ha_voice_entities());
            tables.iter().map(|(l, _)| (l.clone(), Context { ha: ha.clone(), ..build_context(l, &actions, &layout, &installed) })).collect()
        };
        let expected = self.expected_answer(&driver.state());
        let ui_lang = self.language().to_string();
        Box::pin(async move {
            let lang = lang.as_str();
            // T70.12b: a test copy with the flag keeps the sound of the phrases in which the name was heard.
            if named.is_some() {
                super::wake::keep_phrase(&pcm);
            }
            // Less than a tenth of a second is a key click, not speech.
            if pcm.len() < super::MAX_CHUNK_BYTES / 2 {
                return Ok(String::new());
            }
            // The recognition is not there by the end of the phrase (still starting, or started now): only now the pill
            // says so, and the request waits as long as the start may take (T36.3).
            if !sup.is_up(Server::Stt) && sup.can_start(Server::Stt) {
                driver.handle_event(Event::ModelLoading);
            }
            // A recognition that could not start has a fixed reason (T28.2); anything else keeps its own text.
            let reason = |e: String| sup.failure_of(Server::Stt).map_or(e, |f| super::pipeline::failure_msg(f.reason).to_string());
            // T29.2: a phrase that the recognition repeats is kept once.
            if !dictating {
                let command = |text: &str, language: &str| {
                    let heard = super::transcript::collapse_command(text);
                    let heard = match named {
                        Some(_) => super::namecheck::strip(&heard, &forms).or_else(|| (!strict).then_some(heard)),
                        None => Some(heard),
                    };
                    let found = heard.is_some_and(|heard| {
                        if expected.takes(&heard, &tables, &ui_lang) {
                            return true;
                        }
                        let (heard, language) = translit(&heard, &tables, named.is_some()).unwrap_or_else(|| (heard, language.to_string()));
                        let language = language.as_str();
                        let fixed = super::training::apply(&corrections, language, &heard);
                        tables.iter().find(|t| t.0 == language).zip(contexts.iter().find(|c| c.0 == language)).is_some_and(|(t, c)| is_command(&t.1, &c.1, &fixed))
                    });
                    // The second recognition may still be on its way into the memory: the request waits for it.
                    if !found && sup.cascade() && !sup.second_is_up() {
                        driver.handle_event(Event::ModelLoading);
                    }
                    found
                };
                // T80.20: an answer in one's own words is free speech: GigaAM hears it at once.
                let said = if matches!(expected, Expected::Words) {
                    sup.transcribe_among(&pcm, &main, &others, Some(&words), &command).await.map_err(reason)?
                } else {
                    sup.transcribe_command_among(&pcm, &main, &others, Some(&words), &command).await.map_err(reason)?
                };
                let found = said.language;
                let heard = super::transcript::collapse_command(&said.text);
                // T56.3: a recognition that is told no words cannot say them back.
                let echo = said.prompted && super::transcript::echoes_prompt(&heard, &words);
                let with_name = heard.clone();
                let heard = match named {
                    Some(_) => match super::namecheck::strip(&heard, &forms).filter(|_| !echo) {
                        Some(command) => command,
                        None if strict => return Err(rejected(&phrases, &main, heard, journal.as_deref())),
                        None if echo => return Ok(String::new()),
                        None => heard,
                    },
                    None if echo => return Ok(String::new()),
                    None => heard,
                };
                let (heard, found) = translit(&heard, &tables, named.is_some()).unwrap_or((heard, found));
                // M51: the fast path tries the table of the language found first, then the other one.
                let of = |l: &str| tables.iter().find(|t| t.0 == l).map(|t| t.1.clone());
                let languages: Vec<String> = tables.iter().map(|t| t.0.clone()).collect();
                let mut spoken = pick_language(&heard, &found, &languages, of);
                let mut heard = heard;
                let id = driver.state().id;
                if let Some((_, lang, words)) = fired.lock().unwrap().take().filter(|f| Some(&f.0) == id.as_ref()) {
                    let ctx = |l: &str| contexts.iter().find(|c| c.0 == l).map(|c| &c.1);
                    let side = |l: &str| of(l).zip(ctx(l));
                    if side(&spoken).zip(side(&lang)).is_some_and(|(s, l)| fired_line(&heard, (&s.0, s.1), &words, (&l.0, l.1))) {
                        (spoken, heard) = (lang, words);
                    }
                }
                *chosen.lock().unwrap() = Some(spoken.clone());
                let fixed = super::training::apply(&corrections, &spoken, &heard);
                if weak {
                    let ctx = contexts.iter().find(|c| c.0 == spoken).map(|c| &c.1);
                    let verdict = of(&spoken).zip(ctx).map_or(WeakName::Nothing, |(table, ctx)| weak_verdict(&with_name, &fixed, &forms, &table, ctx));
                    match verdict {
                        WeakName::Strong => *hush.lock().unwrap() = None,
                        WeakName::Command => {}
                        WeakName::Nothing => return Err(rejected(&phrases, &main, with_name, journal.as_deref())),
                    }
                }
                phrases.heard(super::phrases::Pending {
                    at: super::training::trained_at(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)),
                    lang: spoken,
                    heard: heard.clone(),
                    fixed: (fixed != heard).then(|| fixed.clone()),
                    began: Instant::now(),
                    ai: false,
                    // T48.3b: what was heard before the recording began never reaches the disk.
                    pcm: keep.then(|| pcm[named.unwrap_or(0).min(pcm.len())..].to_vec()),
                });
                return Ok(fixed);
            }
            // M56 (DATA_MODEL.md 12.2): a dictation is in the language the whole of it is heard in.
            let prompt = dictation::whisper_prompt(&settings.dictionary);
            let (raw, found) = if others.is_empty() {
                (sup.transcribe_prompted(&pcm, lang, prompt.as_deref()).await.map_err(reason)?, main.clone())
            } else {
                let said = sup.transcribe_among(&pcm, &main, &others, prompt.as_deref(), &|_, _| false).await.map_err(reason)?;
                (said.text, said.language)
            };
            let lang = found.as_str();
            let raw = super::transcript::collapse_repeats(&raw);
            *chosen.lock().unwrap() = Some(found.clone());
            let raw = match named {
                Some(_) => match super::namecheck::strip(&raw, &forms) {
                    Some(rest) => rest,
                    None if strict => return Err(rejected(&phrases, &main, raw.clone(), journal.as_deref())),
                    None => raw,
                },
                None => raw,
            };
            if let Some(to) = translate_to.filter(|to| to != lang && !raw.is_empty()) {
                // One call of the model translates and tidies; without it the words go in as they were said.
                if let Some(translated) = super::assist::translate_dictation(&sup, lang, &to, &raw, &settings.dictionary).await {
                    return Ok(translated);
                }
                missed.store(true, Ordering::SeqCst);
                return Ok(match settings.mode {
                    Mode::Clean => super::plainclean::clean(&raw, &super::plainclean::rules(lang)),
                    Mode::Raw => raw,
                });
            }
            if settings.mode == Mode::Clean && !raw.is_empty() && !draft {
                Ok(super::assist::clean_dictation(&sup, lang, &raw, &settings.dictionary).await)
            } else {
                Ok(raw)
            }
        })
    }

    fn ask_llm(&self, text: String, mut ctx: Context) -> BoxFut<Option<(RawCall, Option<String>)>> {
        // T80.0: what the tables do not know goes to the big model whole, instead of the model of this PC.
        if self.smart.on() {
            let goal: String = text.chars().take(300).collect();
            return Box::pin(async move { Some((RawCall { tool: "screen_task".into(), args: serde_json::json!({ "goal": goal }) }, None)) });
        }
        // M51: the model is asked in the language the phrase was said in.
        let (sup, speech) = (self.service.supervisor().clone(), self.speech_language());
        self.phrases.asked_model();
        // Up to 20 facts that fit the phrase go with it (13.6); the phrase itself is not stored.
        ctx.memory = self.agent.memory().for_phrase(&text);
        let driver = self.driver().clone();
        Box::pin(async move {
            // M49: no model on this PC: `model_failure` tells the pipeline why, it asks its guess or says so.
            if sup.commands_only() {
                return None;
            }
            await_model(&sup, &driver).await;
            super::llm::ask(&sup, &speech, &text, &ctx).await
        })
    }

    fn ask_wish(&self, text: String) -> BoxFut<Option<super::screensearch::Wish>> {
        // T80.3: the big model reads the phrase whole; no search is guessed by the model of this PC.
        if self.smart.on() {
            return Box::pin(async { Some(super::screensearch::Wish::Other) });
        }
        let sup = self.service.supervisor().clone();
        self.phrases.asked_model();
        let driver = self.driver().clone();
        Box::pin(async move {
            if sup.commands_only() {
                return None;
            }
            await_model(&sup, &driver).await;
            let folder = super::winops::remembered_front().map(|(handle, _)| super::winops::window_title(handle)).unwrap_or_default();
            super::llm::ask_wish(&sup, &text, &folder).await
        })
    }

    fn model_failure(&self) -> Option<&'static str> {
        let sup = self.service.supervisor();
        if sup.commands_only() {
            return Some(msg::COMMANDS_ONLY);
        }
        sup.failure_of(Server::Llm).map(|f| super::pipeline::failure_msg(f.reason))
    }

    fn remember(&self, saved: super::savebutton::Saved) {
        *self.last_done.lock().unwrap() = Some(saved);
    }

    fn execute(&self, call: ToolCall) -> BoxFut<Result<String, String>> {
        // A call that is not a command of the pipeline (a button of the window): not one of a phrase.
        let cancels = self.screen.get().map_or(0, |screen| screen.cancels());
        self.execute_for(call, super::permit::Ticket { cancels, phrase: false })
    }

    fn execute_for(&self, call: ToolCall, ticket: super::permit::Ticket) -> BoxFut<Result<String, String>> {
        // T44.2: another command begins: "save this as a button" never means the one before it.
        if !matches!(call, ToolCall::SaveButton { .. }) {
            *self.last_done.lock().unwrap() = None;
        }
        let agent = self.agent.clone();
        let player = self.installed.lock().unwrap().iter().find(|a| a.name.eq_ignore_ascii_case("spotify")).map(|a| (a.name.clone(), a.voice_target().to_string()));
        let (dictate, timers, goto_seq) = (self.dictate_until.clone(), self.timers.clone(), self.goto_seq.clone());
        let (alarms, stopwatch) = (self.alarms.clone(), self.stopwatch.clone());
        let answers = self.answers.clone();
        let (slow, slow_since, slow_dir) = (self.slow.clone(), self.slow_since.clone(), self.agent.config_dir().to_path_buf());
        let handle = self.handle.clone();
        let (sup, lang, service) = (self.service.supervisor().clone(), self.language(), self.service.clone());
        let screen = self.screen.get().cloned();
        // T73.21: taken once, here; the command carries it to whatever it types or presses.
        let consent = screen.as_ref().map(|screen| screen.consent(ticket));
        let tasks = self.tasks.clone();
        // M72: what `open_app` of a task may choose from.
        let apps: Vec<(String, String)> = self.installed.lock().unwrap().iter().map(|a| (a.name.clone(), a.voice_target().to_string())).collect();
        let focus = self.focus.clone();
        // T79.3: what the "Text" window needs.
        let (texts, text_smart) = (self.texts.clone(), self.smart.clone());
        let download = self.download.clone();
        let (current_page, settings) = (self.current_page.clone(), self.settings.get().cloned());
        let heavy = self.heavy.clone();
        let schedule_asked = self.schedule_asked.clone();
        let quiet_done = self.quiet_done.clone();
        if matches!(call, ToolCall::Schedules(crate::automations::said::Talk::Model(_))) {
            self.phrases.asked_model();
        }
        let focus_timer = self.focus_timer.clone();
        let driver = self.driver().clone();
        let smart = Some(self.smart.clone()).filter(|s| s.on());
        // T70.9: the answers without a key are written here, in the language of the phrase.
        let speech = self.speech_language();
        // T62.5: only the insertion of a dictation reports the missed translation.
        let missed = matches!(call, ToolCall::TypeText { .. } | ToolCall::PasteText { .. }) && self.translate_missed.swap(false, Ordering::SeqCst);
        // M63: what is said while recording is part of it (a button that runs is noted where it runs).
        if !matches!(call, ToolCall::Show(_) | ToolCall::RunAction { .. }) && agent.show_recording() {
            let summary = tool_action(&call).map_or_else(|_| super::intent_eval::label(&call), |(_, text)| text);
            agent.show_note_call(&call, &summary);
        }
        let coming = self.service.smart_coming();
        Box::pin(async move {
            // T54.1: in the mode `commands` what needs the model says so and starts nothing (no model, no screen pack).
            if smart.is_none() && sup.commands_only() && needs_model(&call) {
                let translate = matches!(call, ToolCall::TextTransform { op: super::textops::Op::Translate, .. });
                let why = match translate {
                    _ if coming => super::pipeline::msg::SMART_COMING,
                    true => super::pipeline::msg::TRANSLATE_SMART,
                    false => super::pipeline::msg::SMART_ONLY,
                };
                return Err(why.to_string());
            }
            let reply = answer_language(driver.state().heard.as_deref(), &speech, &lang).to_string();
            // T73.20: a command of a phrase of several goes on only while its one consent holds; the keys it presses are
            // ours, so that the command after it is not stopped by them.
            let mut _ours = None;
            if let (Some(screen), Some(consent)) = (screen.as_ref(), consent) {
                let (opens, into_front) = if consent.in_phrase() {
                    with_places(&agent, |places| (super::play::opened_by(&call, places).is_some(), super::play::goes_into_front(&call, places)))
                } else {
                    (false, false)
                };
                screen.check_start(consent, into_front)?;
                if consent.in_phrase() {
                    if opens {
                        screen.opening(consent);
                    }
                    _ours = Some(super::inputwatch::as_ours());
                }
            }
            // T80.0: a question and a task on the screen are the big model's, whole.
            if let Some(smart) = smart {
                // A command of its own only: one of several stays with the rule that took it.
                let heard = driver.state().heard.clone().unwrap_or_default();
                let whole = !consent.is_some_and(|c| c.in_phrase()) && crate::smart::screen_task(&heard);
                let request = match &call {
                    ToolCall::Ask { question } | ToolCall::ScreenAsk { question } => Some(question.clone()),
                    // The goal is cut at 300 characters: a longer phrase goes as it was said.
                    ToolCall::ScreenTask { goal: Some(goal), .. } => Some(if heard.starts_with(goal.as_str()) { heard.clone() } else { goal.clone() }),
                    ToolCall::FindOnScreen { query: Some(query) } => Some(if heard.is_empty() { query.clone() } else { heard.clone() }),
                    // Dictated words are not an order: their text is the phrase itself.
                    ToolCall::TypeText { text } if whole && *text != heard => Some(heard.clone()),
                    ToolCall::ListAdd { .. } if whole => Some(heard.clone()),
                    _ => None,
                };
                if let Some(request) = request {
                    let question = matches!(call, ToolCall::Ask { .. });
                    return start_smart(smart, request, question, agent.mcp().clone(), driver.clone(), tasks.clone(), &handle);
                }
            }
            let command = screen.clone().zip(consent);
            // T73.22: whatever the command does goes through this gate: the runner of its actions, a button's steps and
            // what is done around the runner.
            let gate = {
                let agent = agent.clone();
                CommandGate::new(command.clone(), Box::new(move |action| with_places(&agent, |places| super::play::button_opens(action, places))))
            };
            let hands: Arc<dyn ActionRunner> = Arc::new(GatedRunner::new(agent.runner().clone(), gate.clone()));
            // T29.P: while the model loads, the PC is busy and a window is read only in part ("did not find it"): the
            // search on the screen waits for the model, and the island says so.
            if matches!(call, ToolCall::FindOnScreen { .. }) && !sup.is_up(Server::Llm) && sup.can_start(Server::Llm) {
                driver.handle_event(Event::ModelLoading);
                // A model that cannot start does not stop the search.
                let _ = sup.ensure_llm().await;
                driver.handle_event(Event::ModelReady);
            }
            if let ToolCall::RunAction { action_id } = &call {
                return agent.execute_gated(action_id, gate).await.map(|_| String::new()).map_err(|(_, m)| m);
            }
            // Any command but a continuation ends the context of the last answer (T26.3).
            if !matches!(call, ToolCall::TextTransform { .. } | ToolCall::ReplyAction { .. }) {
                answers.lock().unwrap().clear();
            }
            // M72: typing waits in "only show", and a password field is asked about.
            let mut call = call;
            // T73.24: a command of its own (a dictation is one) is not refused where no text field is told of.
            let alone = !consent.is_some_and(|c| c.in_phrase());
            let mut field = target::Field::Text;
            if let (ToolCall::TypeText { text } | ToolCall::PasteText { text }, Some(screen)) = (&mut call, &screen) {
                let (screen, said) = (screen.clone(), text.clone());
                // T73.7: in an address bar a name alone becomes the full path of that folder, or nothing is typed.
                let (focus, words) = tokio::task::spawn_blocking(move || match screen.guard_command_typing(&said, alone) {
                    Err(held) => (Err(held), Ok(None)),
                    Ok(focus) => (Ok(focus), screen.address_words(&said)),
                })
                .await
                .map_err(|e| format!("The action did not finish: {e}"))?;
                match focus {
                    Err(held) => return held,
                    Ok(focus) => field = focus,
                }
                if let Some(path) = words? {
                    *text = path;
                }
            }
            let single = alone.then_some(field);
            match &call {
                ToolCall::ScreenNumbers => {
                    let Some(screen) = screen else { return Err("The screen help is not ready".into()) };
                    return tokio::task::spawn_blocking(move || screen.numbers()).await.map_err(|e| format!("The action did not finish: {e}"))?;
                }
                ToolCall::ScreenMode { show_only } => {
                    let Some(screen) = screen else { return Err("The screen help is not ready".into()) };
                    screen.set_show_only(*show_only);
                    let said = if *show_only { answer("voice.reply.show_only_on", None, "I will only show and press nothing") } else { answer("voice.reply.show_only_off", None, "I may press again") };
                    return Ok(super::status::encode(&said));
                }
                ToolCall::ScreenTask { goal, slot, .. } => {
                    let said = |key: &'static str, text: &str| Ok(super::status::encode(&answer(key, None, text)));
                    let Some(screen) = screen else { return said("voice.reply.task_not_ready", "The screen help is not ready") };
                    let data = match goal {
                        Some(goal) => super::screenrun::ScreenRun::with_front(super::screenrun::ScreenRun::new_task(goal, super::llm::language_name(lang)), super::winops::remembered_front()),
                        None => {
                            use super::screentask::Pending;
                            // T73.10: exactly the action this question was about.
                            let Some(pending) = screen.take_slot(*slot) else { return said("voice.reply.task_nothing", "Nothing is waiting") };
                            match pending {
                                Pending::Task(data) => data,
                                one => {
                                    let consent = consent.unwrap_or_else(|| screen.consent(ticket));
                                    return tokio::task::spawn_blocking(move || screen.confirmed_for(consent, one)).await.map_err(|e| format!("The action did not finish: {e}"))?;
                                }
                            }
                        }
                    };
                    let asker = LlamaAsker { sup: sup.clone(), slow_since: slow_since.clone(), slow: slow.clone(), dir: slow_dir.clone() };
                    if start_task(screen, data, apps, agent.runner().clone(), asker, driver.clone(), tasks.clone(), &handle).is_err() {
                        return said("voice.reply.task_busy", "A task is already running");
                    }
                    return said("voice.reply.task_started", "Working on it");
                }
                ToolCall::FolderSearch(search) => {
                    use super::screenrun::ScreenRun;
                    let said = |key: &'static str, text: &str| Ok(super::status::encode(&answer(key, None, text)));
                    let Some(screen) = screen else { return said("voice.reply.task_not_ready", "The screen help is not ready") };
                    let task = ScreenRun::with_front(ScreenRun::new_task(driver.state().heard.as_deref().unwrap_or(&search.said), super::llm::language_name(lang)), super::winops::remembered_front());
                    let asker = LlamaAsker { sup: sup.clone(), slow_since: slow_since.clone(), slow: slow.clone(), dir: slow_dir.clone() };
                    if start_task(screen, ScreenRun::with_search(task, search.clone()), apps, agent.runner().clone(), asker, driver.clone(), tasks.clone(), &handle).is_err() {
                        return said("voice.reply.task_busy", "A task is already running");
                    }
                    return said("voice.reply.task_started", "Working on it");
                }
                ToolCall::NotesRecord { start } => {
                    let start = start.unwrap_or(!agent.notes().status().active);
                    let said = tokio::task::spawn_blocking(move || {
                        if !start {
                            return Ok(if agent.notes().stop() { answer("voice.reply.note_stopped", None, "Note stopped, writing it down") } else { answer("voice.reply.note_none", None, "No note is being recorded") });
                        }
                        Ok::<_, String>(if agent.note_start()? { answer("voice.reply.note_first", None, WARN_OTHERS) } else { answer("voice.reply.note_started", None, "Recording a note") })
                    })
                    .await
                    .map_err(|e| format!("The action did not finish: {e}"))??;
                    return Ok(super::status::encode(&said));
                }
                ToolCall::Ha { entity_id, service, name } => {
                    // The choice is looked at again: it may have changed while the question was open.
                    if !agent.ha_voice_entities().iter().any(|e| e.0 == *entity_id) {
                        return Err("That device is not chosen for voice control".into());
                    }
                    gate.go()?;
                    agent.ha_call(entity_id, *service).await?;
                    return Ok(super::status::encode(&answer("voice.reply.ha_done", Some(name), &format!("Done: {name}"))));
                }
                ToolCall::MemoryTop => {
                    let list = tokio::task::spawn_blocking(super::heavy::look).await.map_err(|e| format!("The action did not finish: {e}"))?;
                    let said = if list.is_empty() {
                        answer("voice.reply.memory_none", None, "No program to show")
                    } else {
                        let text = super::heavy::list_text(&list);
                        super::status::Answer { key: "voice.reply.memory_top", args: [("list".to_string(), text.clone())].into(), text }
                    };
                    *heavy.lock().unwrap() = Some(HeavyList { at: Instant::now(), list, shown: true });
                    return Ok(super::status::encode(&said));
                }
                ToolCall::CloseHeavy { exe, name, force } => {
                    let (exe, name, force) = (exe.clone(), name.clone(), *force);
                    return tokio::task::spawn_blocking(move || {
                        use super::heavy::Closed;
                        gate.go()?;
                        Ok::<_, String>(match super::heavy::close(&super::heavy::WinOps, &exe, force)? {
                            Closed::Yes => super::status::encode(&answer("voice.reply.closed", Some(&name), &format!("Closed {name}"))),
                            Closed::Still => super::heavy::force_reply(&exe, &name),
                        })
                    })
                    .await
                    .map_err(|e| format!("The action did not finish: {e}"))?;
                }
                ToolCall::Volume(op @ (VolumeOp::Set(_) | VolumeOp::Up | VolumeOp::Down)) => {
                    let op = *op;
                    return tokio::task::spawn_blocking(move || {
                        let v = match op {
                            VolumeOp::Set(v) => v,
                            _ => winops::voice_step(crate::audio::read_state().volume.ok_or("No audio output")?, op == VolumeOp::Up),
                        };
                        gate.go()?;
                        crate::audio::set_volume(v).map(|_| winops::volume_text(v))
                    })
                        .await
                        .map_err(|e| format!("The action did not finish: {e}"))?;
                }
                ToolCall::SwitchApp { name, program } | ToolCall::CloseApp { name, program } => {
                    let (name, program, close) = (name.clone(), program.clone(), matches!(call, ToolCall::CloseApp { .. }));
                    return tokio::task::spawn_blocking(move || {
                        gate.go()?;
                        let done = if close { winops::close_app(&program, &name) } else { winops::switch_app(&program, &name) };
                        done.map(|_| if close { super::worded::closing(&name) } else { super::worded::switched(&name) })
                    })
                    .await
                    .map_err(|e| format!("The action did not finish: {e}"))?;
                }
                ToolCall::WindowOtherMonitor => {
                    return tokio::task::spawn_blocking(move || {
                        gate.press()?;
                        winops::move_to_other_monitor()
                    })
                    .await
                    .map_err(|e| format!("The action did not finish: {e}"))?;
                }
                ToolCall::WhichMonitor => {
                    return tokio::task::spawn_blocking(winops::which_monitor).await.map_err(|e| format!("The action did not finish: {e}"))?;
                }
                ToolCall::Status { topic } => {
                    let store = agent.store();
                    let sections = super::status::Sections {
                        weather: store.get("weather"),
                        sys: store.get("sys"),
                        battery: store.get("battery"),
                        media: store.get("media"),
                        ai: store.get("ai"),
                        focus: store.get("focus"),
                        reminder: agent.assistant().upcoming(1).into_iter().next(),
                    };
                    return Ok(super::status::encode(&super::status::answer_for(*topic, &sections, lang, &crate::assistant::Local::now())));
                }
                ToolCall::FindOnScreen { .. } | ToolCall::UiAct { .. } | ToolCall::Guide { .. } | ToolCall::GuideRecord { .. } | ToolCall::GuideControl { .. } | ToolCall::ModeRun { .. } | ToolCall::ModeSave { .. } => {
                    let Some(screen) = screen else { return Err("The screen help is not ready".into()) };
                    return match call.clone() {
                        ToolCall::FindOnScreen { query } => tokio::task::spawn_blocking(move || screen.find(query.as_deref())).await.map_err(|e| format!("The action did not finish: {e}"))?,
                        ToolCall::UiAct { target, action } => {
                            let consent = consent.unwrap_or_else(|| screen.consent(ticket));
                            tokio::task::spawn_blocking(move || screen.act_for(consent, target.as_deref(), action)).await.map_err(|e| format!("The action did not finish: {e}"))?
                        }
                        ToolCall::Guide { goal } => {
                            // The model reads the window and answers: the island shows "~N s" for as long as it thinks (slow path).
                            let asker = LlamaAsker { sup: sup.clone(), slow_since: slow_since.clone(), slow: slow.clone(), dir: slow_dir.clone() };
                            screen.replace_guide().await;
                            let claim = screen.claim_guide()?;
                            // Taken back (Esc) while the one before was ending.
                            gate.go().inspect_err(|_| screen.free_guide())?;
                            start_guide(screen, claim, GuideWork::Guide { goal, lang_name: super::llm::language_name(lang), asker }, driver.clone(), tasks.clone(), &handle);
                            *quiet_done.lock().unwrap() = driver.state().id;
                            Ok(super::pipeline::QUIET.into())
                        }
                        ToolCall::GuideRecord { goal } => {
                            let claim = screen.claim_record()?;
                            gate.go().inspect_err(|_| screen.free_guide())?;
                            let note = crate::automations::words::say(lang, "voice.reply.recording_note", &[]).unwrap_or_default();
                            start_guide(screen, claim, GuideWork::Record { goal, note }, driver.clone(), tasks.clone(), &handle);
                            *quiet_done.lock().unwrap() = driver.state().id;
                            Ok(super::pipeline::QUIET.into())
                        }
                        ToolCall::GuideControl { kind } => {
                            use super::tools::GuideCtl;
                            if kind == GuideCtl::Stop {
                                super::speak::stop();
                                if screen.stop_task() {
                                    return Ok(super::status::encode(&answer("voice.reply.task_stopped", None, "Stopped")));
                                }
                            }
                            // "Next" or "continue" goes on with a task that the person paused.
                            // A spoken "continue" takes the newest task; the button of a card names its own (`resume_card`).
                            if kind == GuideCtl::Next && screen.has_paused_task() {
                                if let Some(mut data) = screen.claim_paused(None) {
                                    // The words "continue" have a card of their own: the task goes on in it.
                                    let old = std::mem::take(&mut data.card);
                                    if driver.state().id.as_deref() != Some(old.as_str()) {
                                        tasks.cancel(&old);
                                    }
                                    let asker = LlamaAsker { sup: sup.clone(), slow_since: slow_since.clone(), slow: slow.clone(), dir: slow_dir.clone() };
                                    start_claimed(screen, data, apps, agent.runner().clone(), asker, driver.clone(), tasks.clone(), &handle);
                                    return Ok(String::new());
                                }
                            }
                            screen.control(kind)?;
                            // The guide answers itself: its card moves, or its end is told.
                            *quiet_done.lock().unwrap() = driver.state().id;
                            Ok(super::pipeline::QUIET.into())
                        }
                        // T27.10 (modes) is run by the application: it knows the windows.
                        ToolCall::ModeRun { name } => {
                            let (dir, asked) = (slow_dir.clone(), name.clone());
                            let gate = gate.clone();
                            let (mode, started) = tokio::task::spawn_blocking(move || super::modes::run_gated(&dir, &asked, &|| gate.go()))
                                .await
                                .map_err(|e| format!("The action did not finish: {e}"))??;
                            let done = said(&reply, Said::Mode(&mode, started));
                            // T30.4: a mode with focus minutes starts the focus timer; its end is a note on the island and
                            // a notification (a toast on the phone).
                            let Some(minutes) = super::modes::focus_of(&super::modes::load(&slow_dir), &name) else { return Ok(done) };
                            start_focus(&handle, &agent, &focus_timer, lang, minutes);
                            Ok(said(&reply, Said::Focus(&done, u32::from(minutes))))
                        }
                        ToolCall::ModeSave { name } => super::modes::save(&slow_dir, &name).map(|_| said(&reply, Said::LayoutSaved(name.trim()))),
                        _ => unreachable!(),
                    };
                }
                ToolCall::Calendar { when } => {
                    return Ok(super::status::encode(&crate::calendar::answer(&agent.store().get("calendar"), *when, &crate::assistant::Local::now(), crate::auth::now_ms() as i64)));
                }
                ToolCall::ReplyVoice(change) => {
                    let (voice, change) = (service.clone(), *change);
                    return tokio::task::spawn_blocking(move || change_reply_voice(&voice, lang, change)).await.map_err(|e| format!("The action did not finish: {e}"))?;
                }
                ToolCall::StopReading => {
                    super::speak::stop();
                    return Ok(String::new());
                }
                ToolCall::Window(_) | ToolCall::Mic(_) | ToolCall::MediaSeek { .. } => {
                    let (runner, call) = (hands.clone(), call.clone());
                    return tokio::task::spawn_blocking(move || run_control(runner.as_ref(), &call, || crate::audio::read_state().mic_muted).unwrap_or_else(|| Err("not an action of its own".into())))
                        .await
                        .map_err(|e| format!("The action did not finish: {e}"))?;
                }
                ToolCall::Help => {
                    let Some(open) = settings else { return Err("Open Aisana settings to see what you can say".into()) };
                    open("voice-commands");
                    let text = "You can open programs, change the sound, set timers and ask questions. The full list is on the screen";
                    return Ok(super::status::encode(&super::status::Answer { key: "voice.reply.help", args: Default::default(), text: text.into() }));
                }
                ToolCall::ReadAloud => {
                    let style = service.speech_style();
                    return tokio::task::spawn_blocking(move || {
                        // T29.1, T38.F: the selection of the place the user was in (also one only Ctrl+C gives), else the
                        // text under the mouse.
                        #[cfg(windows)]
                        let found = {
                            use super::clipboard::SystemClipboard;
                            let before = focus.remembered();
                            // T73.22: Ctrl+C is a key into the window in front like any other.
                            let press = |_first: bool| gate.press();
                            target::text_to_read(&focus, before.as_ref(), &|w| target::copy_stops_programs(&target::window_class(w)), &SystemClipboard, &GatedKeys(&press), &std::thread::sleep, &super::uia::text_at_cursor)
                        };
                        #[cfg(not(windows))]
                        let found = super::uia::selected_text().or_else(super::uia::text_at_cursor).map(|t| (t, "uia"));
                        let Some((text, by)) = found else {
                            mic::log_line("read: no text");
                            return Err("Nothing to read: select some text first".to_string());
                        };
                        // How it was found and how long it is, never the text.
                        mic::log_line(&format!("read: by={by} chars={}", text.chars().count()));
                        gate.go()?;
                        super::speak::read_aloud(&text, lang, style).map(|_| String::new())
                    })
                    .await
                    .map_err(|e| format!("The action did not finish: {e}"))?;
                }
                ToolCall::MediaPlay => {
                    let runner = hands.clone();
                    return tokio::task::spawn_blocking(move || {
                        gate.go()?;
                        let outcome = crate::media_control::resume();
                        if outcome == crate::media_control::SessionOutcome::Done {
                            return Ok(String::new());
                        }
                        // 0.81.0: with no player open the key presses nothing: the player is opened and plays.
                        if let Some((name, program)) = player_to_open(outcome, &player) {
                            return super::play::app_play(runner.as_ref(), name, program, None);
                        }
                        // No session, or it refused: the key, as for a button of the deck.
                        runner.run("voice", &Action::Media { name: "voice".into(), toggle_var: None, op: MediaOp::PlayPause }).map(|_| String::new())
                    })
                    .await
                    .map_err(|e| format!("The action did not finish: {e}"))?;
                }
                ToolCall::AppPlay { .. } | ToolCall::YoutubePlay { .. } => {
                    let (runner, call) = (hands.clone(), call.clone());
                    return tokio::task::spawn_blocking(move || match &call {
                        ToolCall::AppPlay { name, program, query } => super::play::app_play(runner.as_ref(), name, program, query.as_deref()),
                        ToolCall::YoutubePlay { query } => super::play::youtube_play(runner.as_ref(), query),
                        _ => Err("not a thing to play".into()),
                    })
                    .await
                    .map_err(|e| format!("The action did not finish: {e}"))?;
                }
                ToolCall::LyricsFold => {
                    agent.fold_lyrics();
                    return Ok(String::new());
                }
                ToolCall::LyricsWindow { show } => {
                    agent.show_lyrics(*show)?;
                    return Ok(said(&reply, Said::Lyrics(*show)));
                }
                ToolCall::TypeText { text } => {
                    *dictate.lock().unwrap() = None;
                    let text = text.clone();
                    let gate = typing_gate(command);
                    let done = tokio::task::spawn_blocking(move || deliver(&focus, &text, false, single, gate.as_ref()))
                        .await
                        .map_err(|e| format!("The action did not finish: {e}"))?;
                    return done.map(|said| not_translated(said, missed));
                }
                ToolCall::MemoryAdd { text } => {
                    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
                    return agent.memory().add(text, now).map(|f| said(&reply, Said::Remembered(&f.text)));
                }
                ToolCall::MemoryRemove { text } => {
                    return agent.memory().remove_matching(text).map(|f| said(&reply, Said::Forgot(&f.text)));
                }
                ToolCall::Schedules(talk) => {
                    use crate::automations::said::{Talk, Tell};
                    let mut talk = talk.clone();
                    // T75.3: what the rules did not read is read by the model, with the values of its schema only.
                    if let Talk::Model(text) = &talk {
                        if !sup.commands_only() {
                            await_model(&sup, &driver).await;
                            if let Some(raw) = super::llm::ask_schedule(&sup, text).await {
                                if let super::tools::Resolved::Ready(v) = super::tools::validate(&raw, &Context::default()) {
                                    if let ToolCall::Schedules(add) = v.call {
                                        talk = add;
                                    }
                                }
                            }
                        }
                    }
                    let voice = schedule_talk::Voice { agent, apps, asked: schedule_asked, lang: reply };
                    let tell: Result<Tell, String> = tokio::task::spawn_blocking(move || voice.tell(&talk)).await.map_err(|e| format!("The action did not finish: {e}"))?;
                    return tell.map(|t| t.encode());
                }
                ToolCall::DayBrief => {
                    return day_brief(&agent, &sup, &reply).await;
                }
                ToolCall::Remind { text, when, repeat } => {
                    let now = crate::assistant::Local::now();
                    let r = agent.assistant().add_reminder_repeat(text, when, *repeat, &now)?;
                    // T76.3: the reminder was said again in full: the question about its morning is over.
                    *schedule_asked.lock().unwrap() = None;
                    return Ok(said(&reply, Said::Reminder(&super::worded::reminder_set_as(&r, when, &now, &reply))));
                }
                ToolCall::RemindersShow => {
                    let now = crate::assistant::Local::now();
                    return Ok(super::worded::reminders(&agent.assistant().upcoming(5), &now, &reply));
                }
                ToolCall::ListAdd { list, item } => {
                    return agent.assistant().list_add(list, item).map(|name| super::worded::list_added(&name));
                }
                ToolCall::ListShow { list } => {
                    return agent.assistant().list_show(list).map(|l| super::worded::list_shown(&l));
                }
                ToolCall::ListRemove { list, item: Some(item) } => {
                    return agent.assistant().list_remove_item(list, item).map(|(name, gone)| super::worded::list_removed(&gone, &name));
                }
                ToolCall::ListRemove { list, item: None } => {
                    return agent.assistant().list_delete(list).map(|name| super::worded::list_deleted(&name));
                }
                ToolCall::Calc { expr } => {
                    return super::calc::answer(expr).map_err(|e| super::calc::error_text(&e).to_string());
                }
                ToolCall::Ask { question } => {
                    let body = super::ask::request_body(question, lang);
                    return match super::assist::chat_text(&sup, &body, super::ask::ASK_TIMEOUT).await.as_deref().and_then(super::ask::accept) {
                        Some(super::ask::Answer::Text(t)) => Ok(t),
                        Some(super::ask::Answer::Unknown) => Ok(super::ask::web_reply(question)),
                        None => Err(super::textops::NO_ANSWER.to_string()),
                    };
                }
                ToolCall::ScreenAsk { question } => {
                    screen_pack(&agent, &service, &download).await?;
                    // The slow path: the island shows "Looking at the screen..." with the estimate until this ends.
                    *slow_since.lock().unwrap() = Some(Instant::now());
                    let started = Instant::now();
                    let answer = screen_ask(&sup, lang, question).await;
                    *slow_since.lock().unwrap() = None;
                    if answer.is_ok() {
                        let mut tracker = slow.lock().unwrap();
                        tracker.record(started.elapsed().as_millis() as u64);
                        tracker.save(&slow_dir);
                    }
                    return answer;
                }
                ToolCall::TextPanel => {
                    open_text_panel(&texts, focus, typing_gate(command)).await;
                    return Ok(String::new());
                }
                ToolCall::TextTransform { op, lang: target, text } => {
                    // T79.3: what cannot be replaced in place (a page of a browser, a PDF) is answered in the "Text"
                    // window, when a window shows it.
                    let action = match op {
                        super::textops::Op::Translate => Some(super::texttool::Action::Translate),
                        super::textops::Op::Explain => Some(super::texttool::Action::Explain),
                        _ => None,
                    };
                    let page = text.is_none() && texts.watched() && focus.remembered().is_some_and(|spot| spot.edit == super::target::Edit::No);
                    if let Some(action) = action.filter(|_| page) {
                        let tool = open_text_panel(&texts, focus, typing_gate(command)).await;
                        if !tool.source.is_empty() {
                            let last = answers.lock().unwrap().last_translation().map(str::to_string).or_else(|| agent.voice_translate_to());
                            if let Some(named) = target {
                                answers.lock().unwrap().translated_into(named);
                            }
                            let engine = Arc::new(TextEngine { smart: text_smart, sup: sup.clone(), ui_lang: lang.to_string() });
                            texts.run(&handle, engine, &tool.id, action, target.clone(), None, lang, last.as_deref())?;
                        }
                        return Ok(String::new());
                    }
                    return run_transform(&sup, &text_smart, &focus, &answers, lang, *op, target.as_deref(), text.as_deref(), agent.voice_translate_to(), typing_gate(command)).await;
                }
                ToolCall::ReplyAction { kind } => {
                    return reply_action(&sup, &text_smart, &focus, &answers, kind, service.speech_style(), typing_gate(command)).await;
                }
                ToolCall::PasteText { text } => {
                    *dictate.lock().unwrap() = None;
                    let text = text.clone();
                    let gate = typing_gate(command);
                    let done = tokio::task::spawn_blocking(move || deliver(&focus, &text, true, single, gate.as_ref()))
                        .await
                        .map_err(|e| format!("The action did not finish: {e}"))?;
                    return done.map(|said| not_translated(said, missed));
                }
                ToolCall::Show(op) => {
                    use super::quick::answer;
                    use super::tools::ShowOp;
                    let (agent, op) = (agent.clone(), op.clone());
                    let card = matches!(op, ShowOp::Save(_));
                    // Looking at the windows and at the player takes a moment: not on a thread of the runtime.
                    let said = tokio::task::spawn_blocking(move || match op {
                        ShowOp::Start => agent.show_start().map(|()| answer("voice.reply.show_start", "Watching. Say: remember as, and a name", &[])),
                        ShowOp::Save(name) => match agent.show_stop(&name) {
                            Ok(steps) => Ok(answer("voice.reply.show_card", &format!("Steps remembered: {}. Check and save them in the window", steps.len()), &[("n", steps.len().to_string())])),
                            Err(e) if e == crate::show::NOTHING => Ok(answer("voice.reply.show_nothing", "There is nothing to remember", &[])),
                            Err(e) => Err(e),
                        },
                        ShowOp::Cancel => {
                            agent.show_cancel();
                            Ok(answer("voice.reply.show_cancelled", "Recording thrown away", &[]))
                        }
                    })
                    .await
                    .map_err(|e| format!("The action did not finish: {e}"))??;
                    if card && said.contains("voice.reply.show_card") {
                        if let Some(open) = settings {
                            open("actions:show");
                        }
                    }
                    return Ok(said);
                }
                ToolCall::DictationTranslate { to } => {
                    use super::quick::answer;
                    let to = agent.set_voice_translate_to(to.clone())?;
                    return Ok(match to.as_deref().map(super::dictation::native_name) {
                        Some(name) => answer("voice.reply.translate_on", &format!("Translating dictation into: {name}"), &[("lang", name.to_string())]),
                        None => answer("voice.reply.translate_off", "Dictation is written as you say it", &[]),
                    });
                }
                ToolCall::Dictate => {
                    *dictate.lock().unwrap() = Some(Instant::now() + DICTATE_WINDOW);
                    return Ok(said(&reply, Said::SayText));
                }
                ToolCall::Timers(op) => return run_timers(&timers, op, unix_ms()),
                ToolCall::Extra(extra) => {
                    let (runner, extra) = (hands.clone(), extra.clone());
                    return tokio::task::spawn_blocking(move || {
                        // The sound of a program and a radio are switched without the runner.
                        gate.go()?;
                        run_extra(runner.as_ref(), &extra, &alarms, &stopwatch)
                    })
                        .await
                        .map_err(|e| format!("The action did not finish: {e}"))?;
                }
                ToolCall::Quick(q) => {
                    let (runner, q) = (hands.clone(), *q);
                    return tokio::task::spawn_blocking(move || {
                        // The program in front decides whether a browser command may be sent; read only for those.
                        let front = if matches!(q, super::quick::Quick::Browser(_) | super::quick::Quick::Edit(super::quick::EditKey::NewFolder)) { crate::collectors::focus::foreground_app() } else { None };
                        run_quick(runner.as_ref(), q, front.as_deref())
                    })
                    .await
                    .map_err(|e| format!("The action did not finish: {e}"))?;
                }
                ToolCall::AddButton { catalog_id, page_id } => {
                    let (new_actions, new_layout) = super::addbutton::build(lang, catalog_id, page_id, &agent.actions(), &agent.layout())?;
                    let name = super::addbutton::catalog(lang).into_iter().find(|e| e.id == *catalog_id).map(|e| e.name).unwrap_or_default();
                    return save_button(agent, new_actions, new_layout, name).await;
                }
                ToolCall::SaveButton { page_id, label, calls } => {
                    let (new_actions, new_layout) = super::savebutton::build(label, calls, page_id, &agent.actions(), &agent.layout())?;
                    return save_button(agent, new_actions, new_layout, label.clone()).await;
                }
                ToolCall::SystemTheme(wanted) => {
                    let wanted = *wanted;
                    let light = tokio::task::spawn_blocking(move || crate::wintheme::apply(wanted)).await.map_err(|e| format!("The action did not finish: {e}"))??;
                    let (key, text) = if light { ("voice.reply.theme_light", "Switched Windows to the light theme") } else { ("voice.reply.theme_dark", "Switched Windows to the dark theme") };
                    return Ok(super::status::encode(&super::status::Answer { key, args: Default::default(), text: text.into() }));
                }
                ToolCall::AppearanceSettings => {
                    let Some(open) = settings else { return Err("Open Aisana settings to change its theme".into()) };
                    open("appearance");
                    return Ok(super::status::encode(&super::status::Answer { key: "voice.reply.theme_aisana", args: Default::default(), text: "The theme of Aisana is chosen in its settings".into() }));
                }
                ToolCall::SetupButton { catalog_id } => {
                    let Some(open) = settings else { return Err("Open Aisana settings to add this button".into()) };
                    let name = super::addbutton::catalog(lang).into_iter().find(|e| e.id == *catalog_id).map(|e| e.name).unwrap_or_default();
                    open(&format!("keys:catalog:{catalog_id}"));
                    return Ok(super::status::encode(&super::status::Answer { key: "voice.reply.setup_button", args: [("name".to_string(), name.clone())].into(), text: format!("Finish the button {name} in the settings") }));
                }
                ToolCall::GoPage { page_id, name } => {
                    *current_page.lock().unwrap() = Some(page_id.clone());
                    let value = goto_value(page_id, goto_seq.fetch_add(1, Ordering::SeqCst) + 1);
                    agent.store().update_vars(|vars| {
                        vars.insert("voice.goto".to_string(), VarValue::Str(value));
                    });
                    return Ok(said(&reply, Said::Page(name)));
                }
                _ => {}
            }
            let (action, mut text) = tool_action(&call)?;
            if let ToolCall::OpenApp { name, .. } = &call {
                text = said(&reply, Said::Opened(name));
            }
            let runner = hands;
            // 0.81.0: "open <program>" of one that is open shows it; it is started only when there is nothing to show.
            let open_already = match &call {
                ToolCall::OpenApp { program, .. } => Some(program.clone()),
                _ => None,
            };
            tokio::task::spawn_blocking(move || match open_already {
                Some(program) if runner.to_front(&program) => Ok(()),
                _ => runner.run("voice", &action),
            })
            .await
            .map_err(|e| format!("The action did not finish: {e}"))??;
            Ok(text)
        })
    }

    fn settle_for(&self, call: ToolCall, ticket: super::permit::Ticket) -> BoxFut<Result<(), String>> {
        let runner = self.agent.runner().clone();
        let agent = self.agent.clone();
        let screen = self.screen.get().cloned();
        let consent = screen.as_ref().map(|screen| screen.consent(ticket));
        Box::pin(async move {
            tokio::task::spawn_blocking(move || {
                let command = screen.zip(consent);
                let before = command.as_ref().map_or(0, |(screen, consent)| screen.front_of(*consent));
                super::play::settle(runner.as_ref(), &call, before)?;
                // T73.20: what was opened is in front, and the person has done nothing meanwhile.
                command.map_or(Ok(()), |(screen, consent)| {
                    let opened = with_places(&agent, |places| super::play::opened_by(&call, places));
                    screen.chain_settle(consent, opened.as_ref(), matches!(call, ToolCall::UiAct { .. }))
                })
            })
            .await
            .map_err(|e| format!("The action did not finish: {e}"))?
        })
    }

    fn chain_begin_for(&self, ticket: super::permit::Ticket) {
        if let Some(screen) = self.screen.get() {
            screen.hold_chain_for(ticket.cancels);
        }
    }

    fn cancels(&self) -> u64 {
        self.screen.get().map_or(0, |screen| screen.cancels())
    }

    fn cancelled(&self) {
        if let Some(screen) = self.screen.get() {
            screen.cancel_commands();
        }
    }

    fn dismissed(&self, keep_task_question: bool) {
        self.dismissals.fetch_add(1, Ordering::SeqCst);
        // T76.7: Esc, "cancel" and "thanks" end the conversation, and the question that waited with it.
        // T76.9: a question of a task that waits for its turn is not the one that was given up.
        if keep_task_question {
            *self.schedule_asked.lock().unwrap() = None;
        } else {
            self.forget_asked();
        }
    }

    fn chain_end(&self) {
        if let Some(screen) = self.screen.get() {
            screen.release_chain();
        }
    }

    fn speech_heard(&self) {
        self.ducker.heard_speech(self.agent.voice_duck_enabled());
    }

    fn speech_began(&self) {
        if hushed_request(&self.hush, &self.driver().state()) {
            return;
        }
        self.service.supervisor().preload_llm();
    }

    fn hearing_started(&self) {
        // T54.2: the recognition loads while the phrase is said; the recording keeps every word until it is ready.
        let sup = self.service.supervisor().clone();
        if sup.can_start(Server::Stt) && !sup.is_up(Server::Stt) {
            self.handle.spawn(async move {
                let _ = sup.ensure_stt().await;
            });
        }
    }

    fn capture(&self, on: bool) {
        // T29.3: other sounds are quiet for as long as the PC listens. T43.F: a continuation first waits for speech.
        let waiting = on && self.driver().state().follow.is_some_and(|f| !f.speaking);
        let hushed = hushed_request(&self.hush, &self.driver().state());
        if !(on && hushed) {
            self.ducker.microphone(on, waiting, self.agent.voice_duck_enabled());
        }
        #[cfg(windows)]
        {
            let mut slot = self.mic.lock().unwrap();
            if let Some(stop) = self.wake_rec.lock().unwrap().take() {
                stop.store(true, Ordering::SeqCst);
            }
            if !on {
                // Closing the device waits for the audio thread; it must never happen on the thread that handles the event
                // (the main thread of the application in the case of `voice_stop`): a thread of its own does it.
                if let Some(m) = slot.take() {
                    std::thread::spawn(move || drop(m));
                }
                return;
            }
            // Test input (T21.11): `AISANA_VOICE_WAV` = a 16 kHz mono PCM16 WAV that is fed instead of the microphone, in real time.
            if let Some(path) = std::env::var_os("AISANA_VOICE_WAV") {
                let read = std::fs::read(&path);
                mic::log_line(&format!("test wav: {}", match &read { Ok(b) => format!("{} bytes", b.len()), Err(e) => e.to_string() }));
                if let Ok(bytes) = read {
                    let pcm = bytes.get(44..).unwrap_or_default().to_vec();
                    let (driver, id) = (self.driver().clone(), self.driver().state().id);
                    std::thread::spawn(move || {
                        for chunk in pcm.chunks(super::MAX_CHUNK_BYTES) {
                            std::thread::sleep(Duration::from_millis(100));
                            let s = driver.state();
                            if !s.is_hearing() || s.id != id {
                                return;
                            }
                            driver.push_audio(chunk);
                        }
                        std::thread::sleep(Duration::from_millis(300));
                        let s = driver.state();
                        if s.is_hearing() && s.id == id {
                            driver.handle_event(Event::AudioEnd);
                        }
                    });
                    return;
                }
            }
            let wanted = self.service.settings().mic;
            let started = {
                let (feed, fail, service) = (self.driver().clone(), self.driver().clone(), self.service.clone());
                let pill_self = self.pill.clone();
                let hotkey = self.service.settings().hotkey;
                let last = self.last.clone();
                // T43.2: a continuation waits its own time for speech and says when it hears some.
                let state = self.driver().state();
                let follow = state.follow.clone();
                // T43.3: the start signal sounds with a request that was asked for (not with a continuation, not with
                // the answer to a question).
                let after_signal = !hushed && signals(&state, self.service.settings().start_sound);
                let tuning = self.service.settings().profile.map(|p| p.tuning());
                let (mic_level, level_ready) = (self.mic_level.clone(), self.level_ready.clone());
                let listen = mic::Listen { wait_ms: follow.as_ref().map(|f| f.window_ms), after_signal, tuning };
                let mut waiting = follow.is_some();
                mic::ring_clear();
                let decided = Arc::new(AtomicBool::new(false));
                // The decisions of the first requests after the start (or all of them with `AISANA_VOICE_DEBUG`) go to voice.log.
                let log = std::env::var_os("AISANA_VOICE_DEBUG").is_some() || LOGGED_REQUESTS.fetch_add(1, Ordering::SeqCst) < LOGGED_FIRST;
                let on_chunk =
                    move |fed: mic::Fed| {
                        let line = mic::decision_line(&fed.decision, fed.verdict);
                        if log {
                            mic::log_line(&line);
                        }
                        // The last 50 decisions are kept in memory and dumped to voice.log on NoSpeech / CaptureFailed.
                        mic::ring_push(line);
                        feed.note_speech(fed.decision.speech_ms);
                        feed.push_audio(&fed.pcm);
                        // The wave of the pill follows the voice (a chunk is 100 ms, so at most 10 times a second).
                        if waiting && fed.decision.speech_ms >= super::endpoint::MIN_SPEECH_MS {
                            waiting = false;
                            let driver = feed.clone();
                            std::thread::spawn(move || driver.handle_event(Event::SpeechStarted));
                        }
                        let info = last.lock().unwrap().clone();
                        if let Some(info) = info.as_ref().filter(|i| i.state == "listening") {
                            if let Some(cmd) = pill_cmd(info, &hotkey, fed.level) {
                                // Windows of the pill belong to the main thread: never wait for it on the audio thread.
                                let driver = feed.clone();
                                send_wave(move || driver.state(), pill_self.clone(), cmd, info.id.clone());
                            }
                        }
                        // T67.2: a whole command does not wait for the long pause.
                        let event = match feed.smart_end(fed.verdict, &fed.decision) {
                            Verdict::Continue => return,
                            Verdict::End => Event::AudioEnd,
                            Verdict::NoSpeech => Event::NoSpeech,
                        };
                        // Once, and not on the audio thread: the event stops the capture, which waits for this very thread.
                        if feed.state().is_hearing() && !decided.swap(true, Ordering::SeqCst) {
                            let driver = feed.clone();
                            std::thread::spawn(move || driver.handle_event(event));
                        }
                    };
                // M48: the face listens to the level of the microphone, 20 times a second.
                let on_level = move |level: f32| {
                    mic_level.store(level.to_bits(), Ordering::Relaxed);
                    level_ready.notify_one();
                };
                // T70.10: a request of the wake word goes on from its stream: no second microphone, no gap after the name.
                if let Some(woken) = self.woken.lock().unwrap().take() {
                    let stop = Arc::new(AtomicBool::new(false));
                    *self.wake_rec.lock().unwrap() = Some(stop.clone());
                    let driver = self.driver().clone();
                    std::thread::spawn(move || read_wake_stream(woken, listen, &stop, on_chunk, on_level, |e| driver.handle_event(Event::CaptureFailed(e))));
                    return;
                }
                mic::start_as(
                    listen,
                    wanted,
                    log,
                    on_chunk,
                    on_level,
                    move |e| fail.handle_event(Event::CaptureFailed(e)),
                    move |name| {
                        // The microphone that gave sound after the silence of the first one becomes the chosen one.
                        let _ = service.set(VoiceSetArgs { mic: Some(name), ..Default::default() });
                    },
                )
            };
            match started {
                // A stream that gives no frames reports it itself (`mic::judge`).
                Ok(m) => *slot = Some(m),
                Err(e) => {
                    drop(slot);
                    let text = if e == msg::NO_MIC { e } else { format!("Microphone: {e}") };
                    // After the effects of the current event are done: the state is `Listening` by then.
                    let driver = self.driver().clone();
                    std::thread::spawn(move || driver.handle_event(Event::CaptureFailed(text)));
                }
            }
        }
        #[cfg(not(windows))]
        let _ = on;
    }

    fn publish(&self, info: VoiceInfo) {
        let state = self.driver().state();
        let idle_shown = self.last.lock().unwrap().as_ref().is_none_or(|i| i.state == "idle");
        if stays_silent(&self.hush, &state, idle_shown) {
            return;
        }
        let was_listening = self.last.lock().unwrap().as_ref().is_some_and(|i| i.state == "listening");
        *self.last.lock().unwrap() = Some(info.clone());
        let quiet = if state.phase == Phase::Idle { self.quiet_done.lock().unwrap().take() } else { None };
        if let Some(id) = &quiet {
            self.tasks.close(id);
        }
        // T72.7: a `draft` is no request: it has no card.
        if state.listen != Some(super::pipeline::ListenMode::Draft) {
            self.tasks.update(&info, &state);
        }
        clear_shown_list(&self.heavy, &info);
        // M51: the request is over: what was heard goes to the unheard list and, when asked, to the journal.
        if matches!(state.phase, Phase::Done(_) | Phase::Failed(_)) {
            let key = state.reply_key.as_ref().map(|k| k.key);
            let outcome = super::phrases::outcome_of(matches!(state.phase, Phase::Failed(_)), key);
            let intent = state.done.first().or(state.doing.as_ref()).and_then(|c| format!("{c:?}").split([' ', '(', '{']).next().map(str::to_string));
            let journal = self.service.settings().keep_phrases.then(|| super::phrases::dir(self.agent.config_dir()));
            self.phrases.finish(outcome, intent, journal.as_deref());
        }
        // A request that was given up goes straight back to idle.
        if state.phase == Phase::Idle {
            let journal = self.service.settings().keep_phrases.then(|| super::phrases::dir(self.agent.config_dir()));
            let outcome = if quiet.is_some() { super::phrases::Outcome::Done } else { super::phrases::Outcome::Cancelled };
            self.phrases.finish(outcome, None, journal.as_deref());
        }
        // T29.1: where the user is as the request begins: text is read from and typed into this place.
        if info.state == "listening" && !was_listening {
            // T80.2: the connection to the big model is made while the phrase is still being said.
            self.smart.warm_ahead(&self.handle);
            self.focus.remember();
            // T29.8: a new request ends the answer that is being read.
            self.interrupted.store(super::speak::is_speaking(), Ordering::SeqCst);
            super::speak::stop();
        }
        if info.state == "idle" {
            super::speak::stop();
        }
        // T43.3: "I am listening". The microphone takes it out of the recording; a phone's sound is cleaned here.
        if info.state == "listening" && !was_listening && signals(&state, self.service.settings().start_sound) {
            if state.source == Some(Source::Phone) {
                self.driver().after_signal();
            }
            if !cfg!(test) {
                super::startsound::play();
            }
        }
        // T33.1: an answer that will be spoken finds its voice loaded.
        if info.state == "listening" && !was_listening && self.service.settings().speak {
            self.piper.warm(self.language());
        }
        // Warm-up: the recognition starts while the phrase is still being recorded (a no-op when it runs already). The
        // model waits for the first sound of speech (T67.3a, `speech_began`).
        if info.state == "listening" && !was_listening {
            let sup = self.service.supervisor().clone();
            self.handle.spawn(async move {
                if let Err(e) = sup.ensure_stt().await {
                    mic::log_line(&format!("warm-up failed: {}", e.detail));
                }
            });
        }
        // T29.4: a dictation of the PC shows the orb at the caret; a result that must be read becomes its bubble.
        if state.source != Some(Source::Phone) {
            let bubble = match info.state {
                "error" => info.reply.clone().map(|text| super::orb::Bubble { text, key: info.reply_key }),
                "done" if matches!(info.reply_key, Some(key::COPIED_PASTE | key::PASTED_CHECK | key::NOT_TRANSLATED)) => info.reply.clone().map(|text| super::orb::Bubble { text, key: info.reply_key }),
                _ => None,
            };
            let appeared = self.orb.lock().unwrap().on_state(info.state, info.activity == Some("dictate"), bubble, Instant::now());
            if appeared {
                let orb = self.orb.clone();
                std::thread::spawn(move || {
                    if let Some(at) = super::orb::caret_anchor() {
                        orb.lock().unwrap().set_anchor(at);
                    }
                });
            }
        }
        if matches!(info.state, "idle" | "done" | "error") {
            // The request that was a dictation is over.
            self.dictation_request.store(false, Ordering::SeqCst);
            self.dictation_translate.store(false, Ordering::SeqCst);
        }
        self.agent.store().set("voice", serde_json::to_value(phone_info(&info, &self.speech_language())).unwrap_or(Value::Null));
        // M48 (T48.4): the face hears of every change at once, so that a short question or a joy is never missed.
        if info.state != "listening" {
            self.mic_level.store(0, Ordering::Relaxed);
        }
        self.face_step(Some(info.state));
        let shown = Instant::now();
        self.show(&info, 0.0);
        self.set_aux(&state);
        // T78.10: a guide that waits for the person makes room for this request, and comes back when it is over.
        if let Some(screen) = self.screen.get() {
            screen.set_aside(state.phase != Phase::Idle);
            if state.phase != Phase::Idle && screen.is_guiding() {
                let screen = screen.clone();
                self.handle.spawn_blocking(move || screen.take_card_away());
            }
        }
        // The watchdog: a request waits in one stage for as long as `watchdog_ms` says, then it is cancelled.
        let seen = self.changes.fetch_add(1, Ordering::SeqCst) + 1;
        if matches!(info.state, "listening" | "loading" | "recognizing" | "thinking") {
            let (driver, changes) = (self.driver().clone(), self.changes.clone());
            let wait = stage_limit_ms(&state.phase, self.service.supervisor().llm_answered());
            mic::log_line(&format!("stage {} watchdog={}s pill={}ms", info.state, wait / 1000, shown.elapsed().as_millis()));
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(wait));
                if changes.load(Ordering::SeqCst) == seen {
                    driver.handle_event(Event::Watchdog);
                }
            });
        }
        // Idle always takes the pill away; a second, idempotent Destroy catches a window that was still being created.
        if info.state == "idle" {
            let (driver, pill) = (self.driver().clone(), self.pill.clone());
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(1500));
                // Through the queue of the pill: a Destroy that overtakes a Show would leave the window open.
                pill_worker(Box::new(move || {
                    if driver.state().phase == Phase::Idle {
                        pill(PillCmd::Destroy);
                    }
                }));
            });
        }
        // T43.2: continuations in a row are counted; a request that was asked for starts the count again.
        if info.state == "listening" && !was_listening {
            match state.follow {
                Some(_) => self.follow_turns.fetch_add(1, Ordering::SeqCst),
                None => self.follow_turns.swap(0, Ordering::SeqCst),
            };
        }
        // A result stays visible for a moment, then a continuation is listened for, or the pipeline is idle again.
        if matches!(info.state, "done" | "error") {
            let (driver, id) = (self.driver().clone(), info.id.clone());
            let shown_for = if info.card.is_some() { CARD_SHOWN_MS } else { RESULT_SHOWN_MS };
            let settings = self.service.settings();
            let mut window_ms = crate::ai::service::follow_up_sec(settings.follow_up_sec) * 1_000;
            // T73.16: the question of a chat is listened for at least 8 s, after it was said to the end, without the name.
            let asks = self.screen.get().is_some_and(|s| s.chat_waits());
            if asks {
                window_ms = window_ms.max(CHAT_ANSWER_MS);
            }
            let follow = window_ms > 0 && follow_up_after(&state) && (asks || self.follow_turns.load(Ordering::SeqCst) < MAX_FOLLOW_TURNS);
            let wait = match follow {
                false => shown_for,
                true if settings.speak => FOLLOW_AFTER_SPOKEN_MS,
                true => FOLLOW_AFTER_MS,
            };
            std::thread::spawn(move || {
                let still = || {
                    let s = driver.state();
                    s.id == id && matches!(s.phase, Phase::Done(_) | Phase::Failed(_))
                };
                let (shown, wait) = (Instant::now(), Duration::from_millis(wait));
                // The reading of the answer is heard to its end, by the user and not by the microphone.
                while still() && !answer_is_over(shown.elapsed(), wait, super::speak::is_speaking()) {
                    std::thread::sleep(Duration::from_millis(100));
                }
                if still() {
                    driver.handle_event(if follow { Event::FollowUp { id: format!("{:016x}", rand::random::<u64>()), window_ms } } else { Event::Reset });
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `voice_confirm` of a card on pause: "yes" goes on with the task, "no" stops it like "stop"; any other card is a
    /// question of the pipeline, and a pause that was forgotten (nothing kept) cannot be resumed.
    #[test]
    fn voice_confirm_on_a_paused_card_resumes_or_stops_the_task() {
        assert_eq!(confirm_route(true, true, true), ConfirmRoute::ResumeTask);
        assert_eq!(confirm_route(true, true, false), ConfirmRoute::StopTask);
        assert_eq!(confirm_route(true, false, false), ConfirmRoute::StopTask);
        assert_eq!(confirm_route(true, false, true), ConfirmRoute::Pipeline);
        for yes in [true, false] {
            assert_eq!(confirm_route(false, true, yes), ConfirmRoute::Pipeline);
        }
    }

    /// M56: what `stt-kkru` makes of an English phrase is no command of its languages.
    #[test]
    fn english_heard_as_russian_or_kazakh_is_no_command() {
        for lang in ["ru", "kk"] {
            let table = Table::parse(table_text(lang)).unwrap();
            let ctx = build_context(lang, &crate::config::default_actions(), &crate::config::default_layout(), &[]);
            // The owner's "take a screenshot": the last word alone would be a command.
            assert!(!is_command(&table, &ctx, "текк э скриншот"), "{lang}");
        }
        let ru = Table::parse(table_text("ru")).unwrap();
        let ctx = build_context("ru", &crate::config::default_actions(), &crate::config::default_layout(), &[]);
        assert!(is_command(&ru, &ctx, "сделай скриншот") && is_command(&ru, &ctx, "скриншот"));
    }

    #[test]
    fn play_music_opens_the_player_only_when_there_is_none() {
        use crate::media_control::SessionOutcome as O;
        let spotify = Some(("Spotify".to_string(), "C:\\Spotify.exe".to_string()));
        assert_eq!(player_to_open(O::NoSession, &spotify), Some(("Spotify", "C:\\Spotify.exe")));
        assert_eq!(player_to_open(O::NoSession, &None), None, "no player installed: the media key");
        for other in [O::Refused, O::Error, O::Done] {
            assert_eq!(player_to_open(other, &spotify), None, "{other:?}");
        }
    }

    /// 0.81.0: two requests in a row: nothing of the first is under the "Listening" of the second.
    #[test]
    fn a_new_request_drops_the_list_of_the_answer_before_it() {
        let shown = || Mutex::new(Some(HeavyList { at: Instant::now(), list: Vec::new(), shown: true }));
        let is_shown = |l: &Mutex<Option<HeavyList>>| l.lock().unwrap().as_ref().unwrap().shown;
        let listening = State { phase: Phase::Listening, id: Some("2".into()), source: Some(Source::Pc), ..State::idle() }.info();
        assert_eq!((listening.heard.as_ref(), listening.reply.as_ref(), listening.confirm.as_ref()), (None, None, None));
        let list = shown();
        clear_shown_list(&list, &State { phase: Phase::Done("list".into()), ..State::idle() }.info());
        assert!(is_shown(&list), "the answer itself keeps its list");
        clear_shown_list(&list, &listening);
        assert!(!is_shown(&list) && list.lock().unwrap().is_some(), "hidden, not forgotten");

        // The owner's path: the memory list, the microphone opens by itself, the hotkey (the window of the island is
        // made ahead, so all it can show is what these states and `memory_shown` give it).
        let table = Table::parse(table_text("ru")).unwrap();
        let ctx = crate::voice::tools::Context::default();
        let env = super::super::pipeline::Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
        let step = |s: &State, e: Event| super::super::pipeline::step(s, e, 100, &env).0;
        let answered = State { phase: Phase::Done("chrome 900 MB".into()), id: Some("1".into()), source: Some(Source::Pc), doing: Some(ToolCall::MemoryTop), actions: true, ..State::idle() };
        let waiting = step(&answered, Event::FollowUp { id: "2".into(), window_ms: 4000 });
        let pressed = step(&waiting, press_event(&waiting, "3".into()).expect("the key starts a request"));
        for info in [waiting.info(), pressed.info()] {
            assert_eq!((info.state, info.reply.as_ref(), info.reply_key, info.actions.len()), ("listening", None, None, 0));
            let list = shown();
            clear_shown_list(&list, &info);
            assert!(!is_shown(&list));
        }
    }

    /// T54.1: what reaches the model in `commands` answers "This works in Smart mode"; copy, insert, read aloud do not.
    #[test]
    fn in_commands_the_paths_of_the_model_are_known() {
        use super::super::followup::Kind;
        use super::super::textops::Op;
        for call in [
            ToolCall::Ask { question: "why".into() },
            ToolCall::ScreenAsk { question: "what is this".into() },
            ToolCall::TextTransform { op: Op::Explain, lang: None, text: None },
            ToolCall::ReplyAction { kind: Kind::Again },
            ToolCall::ReplyAction { kind: Kind::Lang("en".into()) },
            // T62.5: a translation cannot be switched on without the model; switching it off needs none.
            ToolCall::DictationTranslate { to: Some("en".into()) },
        ] {
            assert!(needs_model(&call), "{call:?}");
        }
        for call in [ToolCall::ReplyAction { kind: Kind::Copy }, ToolCall::ReplyAction { kind: Kind::Insert }, ToolCall::ReplyAction { kind: Kind::Speak }, ToolCall::MediaPlay, ToolCall::DictationTranslate { to: None }] {
            assert!(!needs_model(&call), "{call:?}");
        }
        assert_eq!(super::super::pipeline::executor_key(super::super::pipeline::msg::SMART_ONLY), Some(super::super::pipeline::key::SMART_ONLY));
    }

    /// M51 (DATA_MODEL.md 12.4b): with Russian first and English second, an English phrase goes by the English table,
    /// also when whisper took it for Russian; a phrase neither table knows stays in the language found.
    #[test]
    fn an_english_phrase_of_a_russian_speaker_goes_by_the_english_table() {
        let (ru, en) = (Arc::new(Table::parse(table_text("ru")).unwrap()), Arc::new(Table::parse(table_text("en")).unwrap()));
        let of = |l: &str| match l {
            "ru" => Some(ru.clone()),
            "en" => Some(en.clone()),
            _ => None,
        };
        assert_eq!(pick_language("open notepad", "en", &["ru".to_string()], of), "en");
        assert_eq!(pick_language("open notepad", "ru", &["en".to_string()], of), "en");
        assert_eq!(pick_language("открой блокнот", "ru", &["en".to_string()], of), "ru");
        assert_eq!(pick_language("как дела у тебя сегодня утром", "ru", &["en".to_string()], of), "ru");
        assert_eq!(pick_language("open notepad", "ru", &[], of), "ru");
        // T70.11a: "пауза" that the finished recognition read as English "pausa" stays the Russian command.
        let (ru, en) = (of("ru").unwrap(), of("en").unwrap());
        let (cr, ce) = (crate::voice::intent_eval::eval_context("ru"), crate::voice::intent_eval::eval_context("en"));
        assert!(fired_line("pausa.", (&en, &ce), "пауза", (&ru, &cr)));
        assert!(!fired_line("pause.", (&en, &ce), "пауза", (&ru, &cr)), "English said as written stays English");
        assert!(!fired_line("pausa.", (&en, &ce), "громче", (&ru, &cr)), "another command");
        // The prompt of the two: words of both tables, no longer than the prompt of one.
        let two = super::super::matcher::joined_prompt(&ru.stt_prompt(), &en.stt_prompt());
        assert!(two.contains("Открой") && two.contains("Open"), "{two}");
        assert!(two.chars().count() <= ru.stt_prompt().chars().count().max(en.stt_prompt().chars().count()) + 2, "{two}");
    }
    use crate::actions::testing::RecordingRunner;
    use crate::actions::DryRunner;
    use crate::model::SystemOp;
    use crate::voice::winops::WindowOp;

    /// Keeps the actions a quick command asked for.
    #[derive(Default)]
    struct Kept(std::sync::Mutex<Vec<Action>>);

    impl crate::actions::ActionRunner for Kept {
        fn run(&self, _: &str, action: &Action) -> Result<(), String> {
            self.0.lock().unwrap().push(action.clone());
            Ok(())
        }
        fn window(&self, _: WindowOp) -> Result<(), String> {
            Ok(())
        }
        fn seek(&self, _: i32) -> Result<(), String> {
            Ok(())
        }
        fn media(&self, _: &crate::voice::play::Step) -> bool {
            true
        }
    }

    fn quick_ran(q: crate::voice::quick::Quick, front: Option<&str>) -> (Vec<Action>, String) {
        let runner = Kept::default();
        let said = run_quick(&runner, q, front).unwrap();
        (runner.0.into_inner().unwrap(), said)
    }

    /// M50: every key command presses its own shortcut; a browser command needs a browser in front.
    #[test]
    fn quick_commands_press_their_keys_and_open_their_places() {
        use crate::voice::quick::{BrowserOp, EditKey, Quick, SysTarget};
        let keys = |a: &[Action]| match a {
            [Action::Hotkey { keys, .. }] => keys.join("+"),
            other => panic!("{other:?}"),
        };
        assert_eq!(keys(&quick_ran(Quick::Edit(EditKey::Copy), None).0), "ctrl+c");
        assert_eq!(keys(&quick_ran(Quick::Edit(EditKey::SaveAs), None).0), "ctrl+shift+s");
        assert_eq!(keys(&quick_ran(Quick::WindowSwitch, None).0), "alt+tab");
        assert_eq!(keys(&quick_ran(Quick::Discord(crate::voice::quick::DiscordKey::Mute), None).0), "ctrl+shift+alt+f9");
        assert_eq!(keys(&quick_ran(Quick::Discord(crate::voice::quick::DiscordKey::Deafen), None).0), "ctrl+shift+alt+f10");
        // The answer of a toggle whose state is unknown says "toggled", not "off" or "on".
        for (k, key) in [(crate::voice::quick::DiscordKey::Mute, "voice.reply.discord_mute"), (crate::voice::quick::DiscordKey::Deafen, "voice.reply.discord_deafen")] {
            let said = quick_ran(Quick::Discord(k), None).1;
            assert!(said.contains(key) && said.contains("Toggled"), "{said}");
        }
        assert_eq!(keys(&quick_ran(Quick::Browser(BrowserOp::NewTab), Some("chrome.exe")).0), "ctrl+t");
        assert_eq!(keys(&quick_ran(Quick::Browser(BrowserOp::PrivateWindow), Some("firefox.exe")).0), "ctrl+shift+p");
        let (ran, said) = quick_ran(Quick::Browser(BrowserOp::NewTab), Some("notepad.exe"));
        assert!(ran.is_empty() && said.contains("voice.reply.open_browser"), "{said}");
        assert!(quick_ran(Quick::Browser(BrowserOp::Refresh), None).0.is_empty());
        assert_eq!(keys(&quick_ran(Quick::OpenSystem(SysTarget::EmojiPanel), None).0), "win+period");
        match quick_ran(Quick::OpenSystem(SysTarget::Sound), None).0.as_slice() {
            [Action::Launch { args: Some(args), .. }] => assert_eq!(args, &["ms-settings:sound"]),
            other => panic!("{other:?}"),
        }
        #[cfg(windows)]
        match quick_ran(Quick::OpenSystem(SysTarget::Calculator), None).0.as_slice() {
            [Action::Launch { program, args: None, .. }] => assert!(program.to_lowercase().ends_with("\\system32\\calc.exe"), "{program}"),
            other => panic!("{other:?}"),
        }
        #[cfg(windows)]
        match quick_ran(Quick::ShutdownIn(30), None) {
            (ran, said) => {
                assert!(matches!(ran.as_slice(), [Action::Launch { args: Some(a), hidden: Some(true), .. }] if a == &["/s", "/t", "1800"]), "{ran:?}");
                assert!(said.contains("voice.reply.shutdown_in"));
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let book = crate::voice::timers::Timers::load(dir.path());
        let said = run_timers(&book, &crate::voice::timers::TimerOp::List { label: None }, 0).unwrap();
        assert!(said.contains("voice.reply.timers_none"));
    }

    /// T38.2: the window, the microphone and the winding of a track go through the runner: a copy with `--dry-run`
    /// touches nothing.
    #[test]
    fn the_new_controls_go_through_the_runner() {
        let ran = |call: ToolCall, muted: Option<bool>| {
            let runner = RecordingRunner::new();
            let reply = run_control(&runner, &call, || muted).expect("a control");
            let key = reply.as_ref().ok().and_then(|r| crate::voice::status::decode(r)).map(|d| d.0);
            (runner.calls(), key, reply.is_ok())
        };
        for (op, name) in [(WindowOp::Maximize, "window:maximize"), (WindowOp::Minimize, "window:minimize"), (WindowOp::Close, "window:close")] {
            assert_eq!(ran(ToolCall::Window(op), None), (vec![name.to_string()], None, true));
        }
        assert_eq!(ran(ToolCall::MediaSeek { seconds: -60 }, None).0, ["seek:-60"]);
        // The microphone is switched only when that is needed, and the answer says how it is now.
        for (op, muted, runs, key) in [
            (MicOp::Mute, false, true, "voice.reply.mic_off"),
            (MicOp::Mute, true, false, "voice.reply.mic_off"),
            (MicOp::Unmute, true, true, "voice.reply.mic_on"),
            (MicOp::Unmute, false, false, "voice.reply.mic_on"),
            (MicOp::Toggle, false, true, "voice.reply.mic_off"),
            (MicOp::Toggle, true, true, "voice.reply.mic_on"),
        ] {
            let (calls, got, ok) = ran(ToolCall::Mic(op), Some(muted));
            assert_eq!((calls.len(), got, ok), (usize::from(runs), Some(key), true), "{op:?} {muted}");
        }
        let runner = RecordingRunner::new();
        assert_eq!(run_control(&runner, &ToolCall::Mic(MicOp::Mute), || None), Some(Err(msg::NO_MIC.to_string())));
        assert!(runner.calls().is_empty());
        // The dry runner answers without doing anything, and other tools are not controls.
        assert!(matches!(run_control(&DryRunner, &ToolCall::Window(WindowOp::Close), || None), Some(Ok(_))));
        assert!(matches!(run_control(&DryRunner, &ToolCall::MediaSeek { seconds: 10 }, || None), Some(Ok(_))));
        assert_eq!(run_control(&DryRunner, &ToolCall::Help, || None), None);
        assert!(crate::voice::winops::is_shell_window("Progman") && crate::voice::winops::is_shell_window("Shell_TrayWnd") && !crate::voice::winops::is_shell_window("Notepad"));
    }

    #[test]
    fn the_first_answer_of_a_started_model_gets_longer() {
        use crate::voice::llm::{ask_limit, ASK_TIMEOUT, FIRST_ASK_TIMEOUT};
        assert_eq!((stage_limit_ms(&Phase::Thinking, true), ask_limit(true)), (20_000, ASK_TIMEOUT));
        assert_eq!(ask_limit(false), FIRST_ASK_TIMEOUT);
        // The watchdog is only the backstop of the request.
        assert!(stage_limit_ms(&Phase::Thinking, false) > FIRST_ASK_TIMEOUT.as_millis() as u64);
        assert_eq!(stage_limit_ms(&Phase::Listening, false), watchdog_ms(&Phase::Listening));
    }

    /// T35.6: a request that finds the model starting says "loading", waits for it past any 20 s of its own and gets the
    /// answer.
    #[tokio::test]
    async fn a_request_during_the_start_of_the_model_waits_for_its_answer() {
        use crate::ai::supervisor::{stand_in::{Behaviour, Script}, Supervisor, SupervisorConfig, IDLE_MS};
        use crate::voice::pipeline::BoxFut;

        struct Waiting {
            sup: Supervisor,
            driver: OnceLock<Driver>,
            states: Mutex<Vec<&'static str>>,
            ran: Mutex<Vec<ToolCall>>,
        }
        impl Ports for Waiting {
            fn env(&self) -> (Arc<Table>, Context) {
                (Arc::new(Table::parse(table_text("en")).unwrap()), Context { lang: "en".into(), ..Context::default() })
            }
            fn transcribe(&self, _: Vec<u8>) -> BoxFut<Result<String, String>> {
                Box::pin(async { Ok("tell me something no table knows".into()) })
            }
            fn ask_llm(&self, text: String, ctx: Context) -> BoxFut<Option<(RawCall, Option<String>)>> {
                let (sup, driver) = (self.sup.clone(), self.driver.get().unwrap().clone());
                Box::pin(async move {
                    await_model(&sup, &driver).await;
                    crate::voice::llm::ask(&sup, "en", &text, &ctx).await
                })
            }
            fn execute(&self, call: ToolCall) -> BoxFut<Result<String, String>> {
                self.ran.lock().unwrap().push(call);
                Box::pin(async { Ok("brief".into()) })
            }
            fn capture(&self, _: bool) {}
            fn publish(&self, info: crate::voice::pipeline::VoiceInfo) {
                self.states.lock().unwrap().push(info.state);
            }
        }

        let sup = Supervisor::new(tokio::runtime::Handle::current()).unwrap();
        sup.configure(Some(SupervisorConfig { llama_exe: "llama-server.exe".into(), llama_model: "m".into(), mmproj: None, ngl: 0, whisper_exe: "w.exe".into(), whisper_model: "w".into(), unload_after_ms: IDLE_MS, whisper_gpu: false, commands_only: false, no_card: false, sherpa: None, vosk: None }));
        let script = Script::install(&sup, vec![Behaviour::Ready(Duration::from_secs(3))]);
        sup.set_limits(Duration::from_secs(20), Duration::from_secs(60));
        let ports = Arc::new(Waiting { sup, driver: OnceLock::new(), states: Mutex::default(), ran: Mutex::default() });
        let driver = Driver::new(tokio::runtime::Handle::current(), ports.clone());
        let _ = ports.driver.set(driver.clone());
        driver.handle_event(Event::Start { id: "0011223344556677".into(), source: Source::Phone });
        driver.push_audio(&[1u8; 6400]);
        driver.handle_event(Event::AudioEnd);
        let deadline = Instant::now() + Duration::from_secs(30);
        while !matches!(driver.state().phase, Phase::Done(_) | Phase::Failed(_)) {
            assert!(Instant::now() < deadline, "{:?}", driver.state().phase);
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert_eq!(driver.state().phase, Phase::Done("brief".into()));
        assert_eq!(*ports.states.lock().unwrap(), ["listening", "recognizing", "thinking", "loading", "thinking", "thinking", "done"]);
        assert_eq!((ports.ran.lock().unwrap().clone(), script.layers()), (vec![ToolCall::DayBrief], vec![0]));
    }

    #[test]
    fn the_check_fails_only_without_frames_or_on_a_device_error() {
        let zeros = Recording { pcm: super::super::mic::zeros_of_a_gated_headset(3).into_iter().flat_map(|f| f.pcm).collect(), ..Recording::default() };
        assert_eq!(check_recording(None, zeros.clone()), Ok(zeros.clone()), "a gated headset in a quiet room");
        assert_eq!(check_recording(None, Recording::default()), Err(None), "not a single frame");
        assert_eq!(check_recording(Some("unplugged".into()), zeros), Err(Some("unplugged".into())));
    }

    fn state(phase: Phase, source: Source) -> State {
        State { phase, id: Some("0011223344556677".into()), source: Some(source), ..State::idle() }
    }

    fn info(state: &'static str, source: Option<Source>) -> VoiceInfo {
        VoiceInfo { state, id: Some("x".into()), source, heard: None, reply: None, reply_key: None, reply_args: Default::default(), lang: None, confirm: None, activity: None, follow_ms: None, actions: Vec::new(), understood: None, executing: false, card: None, choices: None }
    }

    /// T70.5: the phone is told the language of the request, in each of the three languages.
    #[test]
    fn a_phone_is_told_the_language_of_the_request() {
        for lang in ["ru", "kk", "en"] {
            let heard = VoiceInfo { heard: Some("x".into()), ..info("done", Some(Source::Phone)) };
            assert_eq!(serde_json::to_value(phone_info(&heard, lang)).unwrap()["lang"], lang);
            // A message nobody asked for keeps the language of the screen.
            assert!(serde_json::to_value(phone_info(&info("done", None), lang)).unwrap().get("lang").is_none());
        }
    }

    /// T70.10: the stream of the wake word goes through the end-of-phrase rules; a stream that breaks is an error, one
    /// that is stopped is not.
    #[test]
    fn the_stream_of_the_wake_word_is_read_like_a_microphone() {
        let chunk = |level: i16| (0..1600).map(|i| if i % 2 == 0 { level } else { -level }).flat_map(i16::to_le_bytes).collect::<Vec<u8>>();
        let (to, after) = std::sync::mpsc::channel();
        for level in [3000; 6].into_iter().chain([20; 25]) {
            to.send(chunk(level)).unwrap();
        }
        drop(to);
        let (mut verdicts, mut bytes, mut error) = (Vec::new(), 0, None);
        read_wake_stream(Woken { before: chunk(20), after, weak: false }, mic::Listen::default(), &AtomicBool::new(false), |fed| {
            bytes += fed.pcm.len();
            verdicts.push(fed.verdict);
        }, |_| {}, |e| error = Some(e));
        assert_eq!((verdicts.len(), bytes), (31, 31 * 3200), "every chunk after the name, none from before it");
        assert_eq!(verdicts.iter().position(|v| *v == Verdict::End), Some(6 + 20 - 1));
        assert_eq!(error.as_deref(), Some(mic::STALLED_ERROR), "the channel closed while nobody had stopped");
        let (_to, after) = std::sync::mpsc::channel();
        read_wake_stream(Woken { before: Vec::new(), after, weak: false }, mic::Listen::default(), &AtomicBool::new(true), |_| panic!("stopped"), |_| {}, |_| panic!("stopped"));
    }

    /// T70.9: the fast path of "open …" and of the other frequent answers: what the pill shows is what the voice reads,
    /// in the language of the phrase, for a request of the PC and of a phone.
    #[test]
    fn a_written_answer_keeps_the_language_of_the_phrase() {
        for (lang, expected) in [("ru", "Открыла Яндекс Музыку"), ("kk", "Яндекс Музыка ашылды"), ("en", "Opened Яндекс Музыка")] {
            let heard = Some("x".to_string());
            let reply = answer_language(heard.as_deref(), lang, "en");
            for what in [Said::Opened("Яндекс Музыка"), Said::Page("Игры"), Said::Lyrics(true), Said::SayText] {
                let text = said(reply, what);
                let done = State { phase: Phase::Done(text.clone()), heard: heard.clone(), ..state(Phase::Idle, Source::Pc) };
                assert_eq!(speech_for(&done, &mut None, true, &text, lang, "en"), Some(Speech { text: text.clone(), lang: lang.into() }));
                let phone = VoiceInfo { heard: heard.clone(), reply: Some(text.clone()), ..info("done", Some(Source::Phone)) };
                let sent = serde_json::to_value(phone_info(&phone, lang)).unwrap();
                assert_eq!((sent["reply"].as_str(), sent["lang"].as_str()), (Some(text.as_str()), Some(lang)));
                assert!(sent.get("replyKey").is_none(), "no key: an older APK shows the text as it is");
            }
            assert_eq!(said(reply, Said::Opened("Яндекс Музыка")), expected);
        }
    }

    /// T23.B: a wave of request N queued after the `Destroy` of request N must not bring the pill back.
    #[test]
    fn a_wave_queued_after_destroy_does_not_create_the_pill() {
        use std::sync::Mutex;
        let log: Arc<Mutex<Vec<&'static str>>> = Arc::new(Mutex::new(Vec::new()));
        let pill: PillHook = {
            let log = log.clone();
            Arc::new(move |c| log.lock().unwrap().push(if matches!(c, PillCmd::Destroy) { "destroy" } else { "show" }))
        };
        let shared = Arc::new(Mutex::new(state(Phase::Listening, Source::Pc)));
        let id = shared.lock().unwrap().id.clone();
        // The request ends: the state becomes idle and the destroy goes into the queue of the pill.
        {
            let (shared, pill) = (shared.clone(), pill.clone());
            pill_worker(Box::new(move || {
                *shared.lock().unwrap() = State::idle();
                pill(PillCmd::Destroy);
            }));
        }
        // The late wave of the same request is queued behind it.
        let s2 = shared.clone();
        send_wave(move || s2.lock().unwrap().clone(), pill.clone(), PillCmd::Show(json!({})), id);
        // A marker job: when it runs, everything before it has run.
        let (tx, rx) = std::sync::mpsc::channel();
        pill_worker(Box::new(move || {
            let _ = tx.send(());
        }));
        rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(*log.lock().unwrap(), ["destroy"]);
    }

    /// T43.2: nothing is listened for while the answer is read, however long that takes.
    #[test]
    fn the_microphone_waits_for_the_end_of_the_reading() {
        let (wait, ms) = (Duration::from_millis(300), Duration::from_millis);
        assert!(!answer_is_over(ms(100), wait, false));
        assert!(answer_is_over(ms(300), wait, false));
        assert!(!answer_is_over(ms(300), wait, true) && !answer_is_over(ms(60_000), wait, true), "reading");
        assert_eq!([0, 1, 2, 4, 10, 11, 600].map(crate::ai::service::follow_up_sec), [0, 2, 2, 4, 10, 10, 10]);
    }

    /// T43.3: the signal sounds for a request, whoever starts it, and not for a continuation or when it is off.
    #[test]
    fn the_start_signal_sounds_for_a_request_and_not_for_a_continuation() {
        let listening = |source| State { phase: Phase::Listening, source: Some(source), ..State::idle() };
        assert!(signals(&listening(Source::Pc), true) && signals(&listening(Source::Phone), true));
        assert!(!signals(&listening(Source::Pc), false));
        assert!(!signals(&State::idle(), true));
        let answered = State { phase: Phase::Done("ok".into()), source: Some(Source::Pc), ..State::idle() };
        let table = Table::parse(table_text("en")).unwrap();
        let env = super::super::pipeline::Env { table: &table, ctx: &Context::default(), confirm_ms: 8000, dictate: false };
        let (waiting, _) = super::super::pipeline::step(&answered, Event::FollowUp { id: "2".into(), window_ms: 4000 }, 0, &env);
        assert!(waiting.phase == Phase::Listening && !signals(&waiting, true));
    }

    #[test]
    fn the_hotkey_starts_ends_and_cancels() {
        let id = || "aaaaaaaaaaaaaaaa".to_string();
        assert_eq!(press_event(&State::idle(), id()), Some(Event::Start { id: id(), source: Source::Pc }));
        assert_eq!(press_event(&state(Phase::Done("x".into()), Source::Pc), id()), Some(Event::Start { id: id(), source: Source::Pc }));
        assert_eq!(press_event(&state(Phase::Listening, Source::Pc), id()), Some(Event::AudioEnd), "the second press ends the recording");
        assert_eq!(press_event(&state(Phase::Listening, Source::Phone), id()), None, "a phone recording is not ended from the PC");
        assert_eq!(press_event(&state(Phase::Thinking, Source::Pc), id()), Some(Event::Cancel));
        assert_eq!(press_event(&state(Phase::Executing, Source::Pc), id()), None);
    }

    /// T78.10 p. 3: Esc ends the guide when nothing else is on show; what covers it is ended first.
    #[test]
    fn t7810_esc_is_for_the_guide_when_nothing_covers_it() {
        let idle = State::idle();
        assert!(esc_stops_guide(&idle, true, false));
        assert!(!esc_stops_guide(&idle, false, false), "no guide");
        assert!(!esc_stops_guide(&idle, true, true), "a task over the guide has its own Esc");
        for phase in [Phase::Listening, Phase::Thinking, Phase::Done("x".into()), Phase::Executing] {
            assert!(!esc_stops_guide(&state(phase.clone(), Source::Pc), true, false), "{phase:?}");
        }
        let begins = State { doing: Some(ToolCall::Guide { goal: "x".into() }), ..state(Phase::Executing, Source::Pc) };
        assert!(esc_stops_guide(&begins, true, false), "the guide that begins right now");
        // The key and the name start a request as always: a waiting guide holds nothing.
        assert!(matches!(press_event(&idle, "n".into()), Some(Event::Start { .. })));
    }

    #[test]
    fn esc_cancels_or_says_no_and_enter_says_yes_only_in_a_confirmation() {
        let call = crate::voice::tools::Validated { call: ToolCall::Dictate, confirm: true, summary: "x".into(), key: None, args: Default::default() };
        let confirming = state(Phase::Confirming { call, deadline_ms: 1, ear: Ear::Open }, Source::Pc);
        assert_eq!(press_event(&confirming, "x".into()), Some(Event::AudioEnd), "the hotkey ends the spoken answer");
        assert_eq!(esc_event(&confirming), Some(Event::Confirm { id: "0011223344556677".into(), yes: false }));
        assert_eq!(enter_event(&confirming), Some(Event::Confirm { id: "0011223344556677".into(), yes: true }));
        assert_eq!(esc_event(&state(Phase::Listening, Source::Pc)), Some(Event::Cancel));
        assert_eq!(esc_event(&State::idle()), None);
        assert_eq!(enter_event(&state(Phase::Listening, Source::Pc)), None);
        assert_eq!(aux_for(&confirming), (true, true));
        assert_eq!(aux_for(&state(Phase::Listening, Source::Pc)), (true, false));
        assert_eq!(aux_for(&state(Phase::Listening, Source::Phone)), (false, false), "Esc is not taken for a phone request");
        assert_eq!(aux_for(&state(Phase::Done("x".into()), Source::Pc)), (false, false));
    }

    /// T33.1b: "faster" and "slower" move the speed in steps up to its limits, and the answers reach the phone as keys.
    #[test]
    fn the_voice_phrases_change_the_speed_within_its_limits() {
        use crate::voice::tools::VoiceChange;
        let dir = tempfile::tempdir().unwrap();
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let service = VoiceService::new(
            runtime.handle().clone(),
            crate::ai::service::VoiceDeps {
                root: dir.path().join("ai"),
                settings_path: dir.path().join("voice.json"),
                manifest: Vec::new(),
                hardware: Arc::new(crate::ai::service::DetectProbe),
                mics: Arc::new(Vec::new),
                downloader: crate::ai::download::Downloader::default(),
                layers: Arc::new(crate::ai::service::NoLayerMemory),
                emit: Arc::new(|_| {}),
                screen_help: Arc::new(|| false),
                language: Arc::new(|| "en".into()),
            },
        )
        .unwrap();
        let said = |change| crate::voice::status::decode(&change_reply_voice(&service, "ru", change).unwrap()).map(|(key, args, _)| (key, args.get("percent").cloned())).unwrap();
        assert_eq!(said(VoiceChange::Faster), ("voice.reply.speed", Some("115".into())));
        assert_eq!(said(VoiceChange::Faster), ("voice.reply.speed", Some("125".into())));
        assert_eq!(said(VoiceChange::Faster), ("voice.reply.speed", Some("130".into())));
        assert_eq!(said(VoiceChange::Faster), ("voice.reply.speed_max", None));
        for _ in 0..5 {
            said(VoiceChange::Slower);
        }
        assert_eq!((said(VoiceChange::Slower), service.speech_style().speed), (("voice.reply.speed_min", None), 80));
        // The choice is kept.
        assert!(std::fs::read_to_string(dir.path().join("voice.json")).unwrap().contains("\"speechPercent\": 80"));
    }

    /// T65.7: the island and the voice follow the language of the phrase only for Kazakh.
    #[test]
    fn a_kazakh_phrase_is_answered_in_kazakh() {
        assert_eq!(answer_language(Some("дыбысты елу пайыз"), "kk", "ru"), "kk");
        assert_eq!(answer_language(Some("сделай громче"), "ru", "ru"), "ru");
        assert_eq!(answer_language(None, "kk", "ru"), "ru", "no phrase was said: a chip, a notice");
        assert_eq!(answer_language(Some("louder"), "en", "ru"), "en", "an English command is answered in English");
    }

    /// T68.3: one phrase, one call of the voice, in the language of the command, however often the window hands the
    /// answer over (its translated text may change on the way).
    #[test]
    fn one_phrase_is_read_once() {
        let done = State { phase: Phase::Done("Volume 50%".into()), id: Some("1".into()), source: Some(Source::Pc), heard: Some("дыбысты елу пайыз".into()), ..State::idle() };
        let mut spoken = None;
        let first = speech_for(&done, &mut spoken, true, "Дыбыс деңгейі 50%", "kk", "ru");
        assert_eq!(first, Some(Speech { text: "Дыбыс деңгейі 50%".into(), lang: "kk".into() }));
        assert_eq!(speech_for(&done, &mut spoken, true, "Дыбыс деңгейі 50%", "kk", "ru"), None);
        assert_eq!(speech_for(&done, &mut spoken, true, "Громкость 50%", "ru", "ru"), None, "the same request");
        let next = State { id: Some("2".into()), ..done.clone() };
        assert!(speech_for(&next, &mut spoken, false, "x", "kk", "ru").is_none(), "answers aloud are off");
        assert!(speech_for(&next, &mut spoken, true, "x", "kk", "ru").is_some());
    }

    /// T68.3: the owner's Kazakh phrases without a letter only Kazakh has are Kazakh commands also when Russian is first.
    #[test]
    fn a_kazakh_command_without_kazakh_letters_goes_by_the_kazakh_table() {
        let (ru, kk) = (Arc::new(Table::parse(table_text("ru")).unwrap()), Arc::new(Table::parse(table_text("kk")).unwrap()));
        let of = |l: &str| match l {
            "ru" => Some(ru.clone()),
            "kk" => Some(kk.clone()),
            _ => None,
        };
        for say in ["дыбысты елу пайыз", "дыбыты елу пайыз", "айсана дыбысты елу пайыз"] {
            assert_eq!(pick_language(say, "ru", &["kk".to_string()], of), "kk", "{say}");
        }
    }

    #[test]
    fn the_pill_follows_requests_of_the_pc_only() {
        let hk = vec!["ctrl".to_string(), "alt".to_string(), "space".to_string()];
        assert!(matches!(pill_cmd(&info("listening", Some(Source::Pc)), &hk, 0.5), Some(PillCmd::Show(_))));
        assert_eq!(pill_cmd(&info("listening", Some(Source::Phone)), &hk, 0.5), None);
        assert_eq!(pill_cmd(&info("idle", None), &hk, 0.0), Some(PillCmd::Destroy));
        let Some(PillCmd::Show(v)) = pill_cmd(&info("done", Some(Source::Pc)), &hk, 0.456) else { panic!() };
        assert_eq!((v["state"].as_str(), v["level"].as_f64(), v["hotkey"].as_str()), (Some("done"), Some(0.46), Some("Ctrl+Alt+Space")));
    }

    #[test]
    fn tools_map_to_the_existing_executors_and_the_rest_runs_elsewhere() {
        let (a, text) = tool_action(&ToolCall::OpenApp { name: "Calculator".into(), program: "C:\\calc.exe".into() }).unwrap();
        assert!(matches!(a, Action::Launch { ref program, args: None, .. } if program == "C:\\calc.exe"));
        assert_eq!(text, "Opened Calculator");
        assert!(matches!(tool_action(&ToolCall::System(SystemOp::Lock)).unwrap().0, Action::System { op: SystemOp::Lock, .. }));
        assert!(matches!(tool_action(&ToolCall::Volume(VolumeOp::Mute)).unwrap().0, Action::Media { op: MediaOp::Mute, .. }));
        assert!(matches!(tool_action(&ToolCall::OpenUrl { url: "https://a.b".into() }).unwrap().0, Action::OpenUrl { .. }));
        // T61.2: "louder" / "quieter" by voice are not the key VolUp / VolDown any more, they step by 10 in `execute`.
        for stub in [ToolCall::Volume(VolumeOp::Up), ToolCall::Volume(VolumeOp::Down), ToolCall::Volume(VolumeOp::Set(30)), ToolCall::Dictate, ToolCall::WhichMonitor, ToolCall::Timers(crate::voice::timers::TimerOp::CancelAll)] {
            assert!(tool_action(&stub).is_err(), "{stub:?}");
        }
    }

    #[test]
    fn a_dictation_waits_for_a_minute_and_then_lapses() {
        let now = Instant::now();
        assert!(!dictation_waiting(None, now));
        assert!(dictation_waiting(Some(now + DICTATE_WINDOW), now));
        assert!(!dictation_waiting(Some(now), now), "the deadline itself is already over");
        assert!(!dictation_waiting(Some(now), now + Duration::from_secs(1)));
    }

    #[test]
    fn going_to_the_same_page_twice_is_a_new_value() {
        assert_ne!(goto_value("media", 1), goto_value("media", 2));
        assert_eq!(goto_value("media", 7), "media#7");
    }

    #[test]
    fn the_context_lists_buttons_confirmations_pages_and_programs() {
        let actions: ActionsFile = serde_json::from_str(r#"{"version":1,"actions":{"lock":{"type":"system","name":"Lock","op":"lock"}}}"#).unwrap();
        let layout: LayoutFile = serde_json::from_value(json!({
            "version": 1, "grid": {"cols": 7, "rows": 4},
            "display": {"dimAfterSec": 0, "dimLevel": 0.5, "sleepAfterSec": 0, "pixelShift": false, "night": {"enabled": false, "from": "22:00", "to": "07:00", "level": 0.3}},
            "pages": [
                {"id": "main", "name": "Main", "items": [
                    {"kind": "button", "id": "b1", "x": 0, "y": 0, "w": 1, "h": 1, "label": "Lock", "actionId": "lock", "confirm": true},
                    {"kind": "button", "id": "b2", "x": 1, "y": 0, "w": 1, "h": 1, "actionId": "lock"} ]},
                {"id": "pop", "name": "Popup", "popup": true, "items": []} ]
        }))
        .unwrap();
        let apps = vec![InstalledApp { name: "Calculator".into(), program: "C:\\calc.exe".into(), args: vec![], cwd: None, icon: None }];
        let c = build_context("kk", &actions, &layout, &apps);
        assert_eq!(c.lang, "kk");
        assert_eq!(c.buttons, [ButtonRef { label: "Lock".into(), action_id: "lock".into() }], "a button without a label cannot be named");
        assert_eq!(c.confirm_actions, ["lock"]);
        // T29.A: a key that ends the session asks by voice even when nobody marked it, also from inside a sequence.
        let risky: ActionsFile = serde_json::from_value(json!({ "version": 1, "actions": {
            "off": { "type": "system", "name": "Off", "op": "shutdown" },
            "bin": { "type": "system", "name": "Bin", "op": "empty_recycle_bin" },
            "night": { "type": "sequence", "name": "Night", "steps": [{ "delayMs": 10 }, { "actionId": "off" }] },
            "calm": { "type": "sequence", "name": "Calm", "steps": [{ "actionId": "tasks" }] },
            "tasks": { "type": "system", "name": "Tasks", "op": "task_manager" },
            "loop": { "type": "sequence", "name": "Loop", "steps": [{ "actionId": "loop" }] }
        } }))
        .unwrap();
        let mut asked = build_context("en", &risky, &layout, &[]).confirm_actions;
        asked.retain(|id| risky.actions.contains_key(id));
        asked.sort();
        assert_eq!(asked, ["bin", "night", "off"]);
        assert_eq!(c.pages, [PageRef { id: "main".into(), name: "Main".into() }], "popups are not pages to go to");
        assert_eq!((c.actions.len(), c.apps.len()), (1, 1));
    }

    #[test]
    fn every_language_has_a_table_that_parses() {
        for lang in crate::tray_text::LANGUAGES {
            let t = Table::parse(table_text(lang)).unwrap_or_else(|e| panic!("{lang}: {e}"));
            assert_eq!(&t.lang, lang);
        }
    }
}

/// T70.12 p. 4a: a silent request shows nothing until it is a command.
#[cfg(test)]
mod silent_tests {
    use super::*;

    #[test]
    fn a_silent_request_shows_only_its_command() {
        let at = |phase: Phase| State { phase, id: Some("a".into()), ..State::idle() };
        let hush = Mutex::new(Some("a".to_string()));
        for phase in [Phase::Listening, Phase::Transcribing, Phase::Loading, Phase::Failed("x".into())] {
            assert!(stays_silent(&hush, &at(phase), true));
        }
        assert!(stays_silent(&hush, &State::idle(), true) && hush.lock().unwrap().is_none());
        *hush.lock().unwrap() = Some("a".into());
        assert!(!stays_silent(&hush, &at(Phase::Executing), true) && hush.lock().unwrap().is_none());
        *hush.lock().unwrap() = Some("a".into());
        assert!(!stays_silent(&hush, &State::idle(), false), "an older answer is still on show");
    }
}
#[cfg(test)]
mod t7310 {
    use super::opener;
    use crate::voice::screentask::PROTECTED_PROGRAM;

    #[test]
    fn t7310_a_protected_program_under_another_name_is_not_opened() {
        let apps = [("Vault", r"C:\p\KeePass.exe"), ("My tool", r"C:\p\mytool.exe"), ("Editor", r"C:\p\editor.exe"), ("Odd", r"C:\p\thing.url")];
        let open = opener(apps.iter().map(|a| (a.0.to_string(), a.1.to_string())).collect(), None, || vec!["MyTool.exe".into()]);
        for name in ["Vault", "My tool", "Odd"] {
            assert_eq!(open(name, &|| Ok(())), Err(PROTECTED_PROGRAM.to_string()), "{name}");
        }
        // Admitted: it only lacks a runner here.
        assert_eq!(open("Editor", &|| Ok(())), Err("Cannot open programs".to_string()));
    }
}

#[cfg(test)]
mod t808_timer_tests {
    use super::*;

    /// T80.8 p.7: a timer that ends during a dictation is neither shown nor said until the dictation is over.
    #[test]
    fn t808_a_timer_waits_for_the_dictation_to_end() {
        let log = Mutex::new(Vec::new());
        let left = std::cell::Cell::new(2);
        let busy = || {
            let now = left.get();
            log.lock().unwrap().push(if now > 0 { "busy" } else { "free" });
            left.set(now - 1);
            now > 0
        };
        tell_timer(true, busy, || log.lock().unwrap().push("show"), Some(|| log.lock().unwrap().push("say")));
        assert_eq!(*log.lock().unwrap(), ["busy", "busy", "free", "show", "say"]);
        log.lock().unwrap().clear();
        left.set(1);
        tell_timer(false, busy, || log.lock().unwrap().push("show"), Some(|| log.lock().unwrap().push("say")));
        assert_eq!(*log.lock().unwrap(), ["show", "busy", "free", "say"]);
    }
}

#[cfg(test)]
mod t8020_tests {
    use super::*;

    /// T80.20: which words of `stt-kkru` are the answer a question waits for, so that GigaAM is not asked.
    #[test]
    fn t8020_a_known_answer_is_taken_and_free_words_are_not() {
        let tables = vec![("ru".to_string(), Arc::new(Table::parse(table_text("ru")).unwrap()))];
        let takes = |expected: Expected, words: &str| expected.takes(words, &tables, "ru");
        assert!(takes(Expected::YesNo(None), "да") && takes(Expected::YesNo(None), "нет"));
        assert!(!takes(Expected::YesNo(None), "напиши ему что я задержусь"));
        assert!(takes(Expected::Choice, "вечером") && takes(Expected::Choice, "второй") && takes(Expected::Choice, "давай вечером"));
        assert!(!takes(Expected::Choice, "а что у меня завтра"));
        assert!(!takes(Expected::Choice, "") && !takes(Expected::Words, "да") && !takes(Expected::Nothing, "да"));
    }
}
