//! One voice request from the first word to the result (DATA_MODEL.md 12.4): record -> recognise -> match -> (confirm)
//! -> execute. `step` is a pure function over events; `Driver` runs its effects against `Ports` (whisper, the model, the
//! executors, the microphone), which tests replace with fakes.

use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;

use super::choices::{Choices, Offer, Pick};
use super::matcher::{Intent, Match, Table};
use crate::automations::said::{self, Talk, Tell};
use crate::smart::Word;
use super::permit::Ticket;
use super::timers::TimerOp;
use crate::mcp::ToQuestion;
use super::tools::{SmartQuestion, validate, Context, RawCall, Resolved, ToolCall, Validated};

/// A risky call waits this long for `voice_confirm` (or a spoken yes/no), then it is cancelled.
pub const CONFIRM_TIMEOUT_MS: u64 = 10_000;
const MAX_TEXT: usize = 300;
/// T47.4: how many more sounds a guess may be away than a reading that is done at once (measured on the sets of
/// phrases, `guesses_are_measured_on_the_sets`).
pub const GUESS_SLACK: usize = 1;
/// T47.4: a guess waits for its "yes" as long as a continuation of a conversation (T43.2).
pub const GUESS_WAIT_MS: u64 = 4_000;

/// Texts the user sees (PROTOCOL.md 3, DATA_MODEL.md 12.4).
/// T48.3b: what the recognition answers when a request of the wake word does not start with the name.
pub const WAKE_REJECTED: &str = "wake_rejected";

pub mod msg {
    pub const DIDNT_CATCH: &str = "Didn't catch that";
    pub const DIDNT_GET: &str = "Didn't get that — try again";
    pub const SMART_OFFER: &str = "Didn't get that. The smart mode takes such requests: switch it on in Assistant.";
    /// T28.2: why the model or the recognition does not work (the texts of `m28.err_*_short`).
    pub const FAIL_VRAM: &str = "Not enough GPU memory for the model";
    pub const FAIL_RAM: &str = "Not enough RAM for the model";
    pub const FAIL_MODEL_FILE: &str = "Voice model file is damaged";
    pub const FAIL_PORT: &str = "Voice server port is busy";
    pub const FAIL_CRASH: &str = "Voice server stopped unexpectedly";
    pub const FAIL_STT: &str = "Speech recognition failed to start";
    pub const CANCELLED: &str = "Cancelled";
    pub const DONE: &str = "Done";
    pub const NO_MIC: &str = "No microphone found";
    pub const MIC_UNAVAILABLE: &str = "Microphone is unavailable";
    pub const NO_SPEECH: &str = "Didn't hear anything";
    /// T32.H.3: a phone ended its recording and no sound of it arrived.
    pub const NO_AUDIO: &str = "The PC got no sound from the phone";
    pub const NO_SOUND: &str = crate::voice::mic::NO_SOUND;
    pub const WRONG: &str = "Something went wrong, try again";
    pub const ASK_WEB: &str = "I can't know that offline, search the web?";
    /// T43.1: a phrase with more commands than are done at once.
    pub const TOO_MANY: &str = "Say up to three commands at once";
    /// T29.1: there was no field to type into; the text waits on the clipboard.
    pub const COPIED_PASTE: &str = "Copied: paste with Ctrl+V";
    /// T73.25: pasted where nothing tells whether it landed; the text is still on the clipboard.
    pub const PASTED_CHECK: &str = "Pasted. If you don't see the text, press Ctrl+V";
    /// T47.4: a guess was answered "no".
    pub const SAY_OTHERWISE: &str = "Say it another way";
    /// T47.5: a command was said with a negation.
    pub const WONT: &str = "Okay, I won't";
    /// M49: a weak PC without "Smart answers": what the tables did not understand is not asked of a model.
    pub const COMMANDS_ONLY: &str = "On this PC Aisana understands commands only";
    /// T54.1: what needs the model (another variant, a question about the screen, a rewrite) in the mode `commands`.
    pub const SMART_ONLY: &str = "This works in Smart mode: switch it in Voice → Mode";
    /// T79.1: a translation needs the model; the answer offers to download it.
    pub const TRANSLATE_SMART: &str = "Translating needs smart answers";
    /// T79.1 p. 4: the text is in the language asked for; after a `|` come the codes of the languages offered.
    pub const TRANSLATE_WHICH: &str = "Into which language should I translate?";
    pub const SMART_COMING: &str = "The smart answers are still downloading";
    pub use crate::voice::calc::{DIV_ZERO, NOT_NUMBER};
    pub use crate::voice::textops::{NO_ANSWER, NO_CONTEXT, SELECT_FIRST, TOO_LONG};
}

/// i18n keys of the fixed phrases (`shared/src/i18n`, `voice.reply.*`); the English text of `msg` is their fallback.
pub mod key {
    pub const DIDNT_CATCH: &str = "voice.reply.didnt_catch";
    pub const DIDNT_GET: &str = "voice.reply.didnt_get";
    pub const SMART_OFFER: &str = "voice.reply.smart_offer";
    pub const CANCELLED: &str = "voice.reply.cancelled";
    pub const SAY_OTHERWISE: &str = "voice.reply.say_otherwise";
    pub const WONT: &str = "voice.reply.wont";
    pub const COMMANDS_ONLY: &str = "voice.reply.commands_only";
    pub const SMART_ONLY: &str = "voice.reply.smart_only";
    pub const TRANSLATE_SMART: &str = "voice.reply.translate_smart";
    pub const TRANSLATE_WHICH: &str = "voice.reply.translate_which";
    pub const SMART_COMING: &str = "voice.reply.smart_coming";
    /// T62.5: the translation of a dictation did not come in time.
    pub const NOT_TRANSLATED: &str = "voice.reply.not_translated";
    pub const GUESS: &str = "voice.confirm.guess";
    pub const DONE: &str = "voice.reply.done";
    pub const WHICH: &str = "voice.reply.which";
    pub const CANT: &str = "voice.reply.cant";
    /// T38.F: no program of this PC has the name that was said; two or three have names close to it.
    pub const NO_APP: &str = "voice.reply.no_app";
    pub const WHICH_APP: &str = "voice.reply.which_app";
    pub const WHICH_APP_3: &str = "voice.reply.which_app3";
    pub const NO_MIC: &str = "voice.reply.no_mic";
    pub const MIC_UNAVAILABLE: &str = "voice.reply.mic_unavailable";
    pub const NO_SPEECH: &str = "voice.reply.no_speech";
    pub const NO_AUDIO: &str = "voice.reply.no_audio";
    pub const NO_SOUND: &str = "voice.reply.no_sound";
    pub const WRONG: &str = "voice.reply.wrong";
    pub const SELECT_FIRST: &str = "voice.reply.select_text";
    pub const TOO_LONG: &str = "voice.reply.text_too_long";
    pub const NO_CONTEXT: &str = "voice.reply.no_context";
    pub const DIV_ZERO: &str = "voice.reply.div_zero";
    pub const NOT_NUMBER: &str = "voice.reply.calc_failed";
    /// A confirmation, not a reply: the question "search the web?" after an `ask` the model could not answer.
    pub const ASK_WEB: &str = "voice.confirm.ask_web";
    pub const COPIED_PASTE: &str = "voice.reply.copied_paste";
    pub const PASTED_CHECK: &str = "voice.reply.pasted_check";
    pub const TOO_MANY: &str = "voice.reply.too_many_steps";
    /// T43.1: the window of a program that a chain opened did not come: the chain stops.
    pub const NOT_OPENED: &str = "voice.reply.not_opened";
    pub const NO_ROOM: &str = "voice.reply.no_room";
    pub const NO_MODE: &str = "voice.reply.no_mode";
    pub const FAIL_VRAM: &str = "m28.err_vram_short";
    pub const FAIL_RAM: &str = "m28.err_ram_short";
    pub const FAIL_MODEL_FILE: &str = "m28.err_model_file_short";
    pub const FAIL_PORT: &str = "m28.err_port_short";
    pub const FAIL_CRASH: &str = "m28.err_crash_short";
    pub const FAIL_STT: &str = "m28.err_stt_short";
}

/// The short text of a failure of the servers (T28.2); the island shows its key.
pub fn failure_msg(reason: crate::ai::failure::Reason) -> &'static str {
    use crate::ai::failure::Reason;
    match reason {
        Reason::Vram => msg::FAIL_VRAM,
        Reason::Ram => msg::FAIL_RAM,
        Reason::ModelFile => msg::FAIL_MODEL_FILE,
        Reason::Port => msg::FAIL_PORT,
        Reason::Crash => msg::FAIL_CRASH,
        Reason::Mic => msg::MIC_UNAVAILABLE,
        Reason::Stt => msg::FAIL_STT,
    }
}

/// "Understood: ..." (T28.3): what a call is going to do, as an i18n key with the English text as its fallback.
pub fn understood(v: &Validated) -> ConfirmInfo {
    let plain = |key: &'static str| (Some(key), BTreeMap::new());
    let with = |key: &'static str, name: &str, value: String| (Some(key), BTreeMap::from([(name.to_string(), value)]));
    let (key, args) = match &v.call {
        // The question of a screen request is about the download; what was understood is still a look at the screen.
        ToolCall::ScreenAsk { .. } => plain("voice.did.screen"),
        ToolCall::AddButton { .. } | ToolCall::SaveButton { .. } => plain("voice.did.button"),
        _ if v.confirm && v.key.is_some() => (v.key, v.args.clone()),
        ToolCall::OpenApp { name, .. } => with("voice.did.open", "name", name.clone()),
        ToolCall::SwitchApp { name, .. } => with("voice.did.switch", "name", name.clone()),
        ToolCall::CloseApp { name, .. } => with("voice.did.close", "name", name.clone()),
        ToolCall::RunAction { .. } => match v.args.get("name") {
            Some(name) => with("voice.did.run", "name", name.clone()),
            None => (None, BTreeMap::new()),
        },
        ToolCall::GoPage { name, .. } => with("voice.did.page", "name", name.clone()),
        ToolCall::SetupButton { .. } => plain("voice.did.button"),
        ToolCall::Screenshot(_) => plain("voice.did.screenshot"),
        ToolCall::SystemTheme(_) | ToolCall::AppearanceSettings => plain("voice.did.theme"),
        ToolCall::ModeRun { name } => with("voice.did.mode", "name", name.clone()),
        ToolCall::Schedules(_) => plain("voice.did.schedule"),
        ToolCall::Timers(TimerOp::Set { seconds, .. }) => with("voice.did.timer", "minutes", (seconds / 60).max(1).to_string()),
        ToolCall::Timers(_) => plain("voice.did.timers"),
        ToolCall::OpenUrl { .. } => plain("voice.did.web"),
        ToolCall::TypeText { .. } | ToolCall::PasteText { .. } | ToolCall::Dictate => plain("voice.did.type"),
        ToolCall::Volume(_) => plain("voice.did.volume"),
        ToolCall::ShowDesktop => plain("voice.did.desktop"),
        ToolCall::Media(_) | ToolCall::MediaPlay | ToolCall::MediaSeek { .. } | ToolCall::AppPlay { query: None, .. } => plain("voice.did.media"),
        ToolCall::AppPlay { .. } | ToolCall::YoutubePlay { .. } => plain("voice.did.web"),
        ToolCall::Window(_) => plain("voice.did.window"),
        ToolCall::Mic(_) => plain("voice.did.mic"),
        ToolCall::Help => plain("voice.did.question"),
        ToolCall::FindOnScreen { .. } | ToolCall::UiAct { .. } | ToolCall::ReadAloud => plain("voice.did.screen"),
        ToolCall::ReplyVoice(_) | ToolCall::StopReading => plain("voice.did.speech"),
        ToolCall::Guide { .. } | ToolCall::GuideRecord { .. } | ToolCall::GuideControl { .. } => plain("voice.did.guide"),
        ToolCall::ScreenTask { .. } | ToolCall::FolderSearch(_) => plain("voice.did.task"),
        ToolCall::ScreenNumbers | ToolCall::ScreenMode { .. } => plain("voice.did.screen"),
        ToolCall::Ask { .. } => plain("voice.did.question"),
        // T68.3: a state command is named by what it tells.
        ToolCall::Calc { .. } => plain("voice.did.calc"),
        ToolCall::Calendar { .. } => plain("voice.did.calendar"),
        ToolCall::Status { topic } => {
            use crate::voice::status::Topic;
            plain(match topic {
                Topic::Time => "voice.did.time",
                Topic::Date => "voice.did.date",
                Topic::Weather | Topic::WeatherTomorrow | Topic::WeatherAfter => "voice.did.weather",
                Topic::Cpu => "voice.did.cpu",
                Topic::Ram => "voice.did.ram",
                Topic::Disk => "voice.did.disk",
                Topic::Network => "voice.did.network",
                Topic::Battery => "voice.did.battery",
                Topic::Media => "voice.did.playing",
                Topic::AiLimits => "voice.did.ai_limits",
                Topic::Focus => "voice.did.focus",
                Topic::NextReminder => "voice.did.reminder",
            })
        }
        ToolCall::TextTransform { .. } | ToolCall::ReplyAction { .. } | ToolCall::DictationTranslate { .. } | ToolCall::TextPanel => plain("voice.did.text"),
        ToolCall::Show(_) => plain("voice.did.button"),
        ToolCall::Quick(q) => {
            use crate::voice::quick::Quick;
            match q {
                Quick::Edit(_) | Quick::Page(_) | Quick::WindowSwitch | Quick::Snap { .. } | Quick::Discord(_) => plain("voice.did.keys"),
                Quick::Browser(_) => plain("voice.did.browser"),
                Quick::MediaStop => plain("voice.did.media"),
                Quick::Brightness(_) => plain("voice.did.brightness"),
                Quick::ScreenRecord { .. } => plain("voice.did.record"),
                Quick::OpenSystem(_) => plain("voice.did.open_system"),
                Quick::ShutdownIn(_) | Quick::CancelShutdown => plain("voice.did.power"),
                Quick::Talk(_) => plain("voice.did.question"),
            }
        }
        ToolCall::Extra(e) => {
            use crate::voice::extra::Extra;
            match e {
                Extra::Desktop(_) => plain("voice.did.keys"),
                Extra::Info(_) | Extra::Convert { .. } | Extra::Chance(_) => plain("voice.did.question"),
                Extra::AudioList | Extra::AudioOutput | Extra::AppVolume { .. } => plain("voice.did.media"),
                Extra::Radio(_) | Extra::Drive(_) => plain("voice.did.open_system"),
                Extra::Alarm(_) | Extra::Stopwatch(_) => plain("voice.did.timers"),
            }
        }
        _ => (None, BTreeMap::new()),
    };
    ConfirmInfo { ask: String::new(), text: cut(&v.summary), key, args, voice: false }
}

/// The i18n key of a fixed text of an executor (the English text is its fallback).
pub(crate) fn executor_key(text: &str) -> Option<&'static str> {
    match text {
        msg::COPIED_PASTE => Some(key::COPIED_PASTE),
        // T77.3
        crate::assistant::TOO_FAR => Some("voice.reply.remind_too_far"),
        msg::PASTED_CHECK => Some(key::PASTED_CHECK),
        crate::voice::addbutton::NO_ROOM => Some(key::NO_ROOM),
        // T44.2: why a request could not be saved as a button.
        crate::voice::savebutton::PAGE_FULL | crate::voice::savebutton::CANT_SAVE => crate::voice::savebutton::reason_key(text),
        // T29.A: the fixed answers of the screen help, the memory and the window tools in the language of the user.
        "Did not find it on the screen" | "Not found on the screen" => Some("voice.reply.not_found_screen"),
        "The window changed, nothing was pressed" | "The window changed, nothing was typed" => Some("voice.reply.task_window_changed"),
        crate::voice::permit::PERSON => Some("voice.reply.person_busy"),
        crate::voice::permit::STOPPED => Some("voice.reply.task_stopped"),
        "It is not on the screen any more" => Some("voice.reply.task_gone"),
        "No other candidates" => Some("voice.reply.no_candidates"),
        "Cannot read this window" | "No window to look at" => Some("voice.reply.cannot_read_window"),
        crate::voice::screentask::UNSENT => Some("voice.reply.chat_unread_not_sent"),
        crate::voice::ui_snapshot::UNSURE_PRESS => Some("voice.reply.press_unsure"),
        "Cannot see any buttons in this window" => Some("voice.reply.no_buttons"),
        "No guide is running" => Some("voice.reply.no_guide"),
        "A guide is already running" => Some("voice.reply.guide_busy"),
        "The assistant could not choose a step" | "The assistant did not answer" => Some("voice.reply.no_step"),
        "I do not remember that" => Some("voice.reply.no_memory"),
        "The memory is full: forget something first" => Some("voice.reply.memory_full"),
        "That fact is already there" => Some("voice.reply.known_fact"),
        "There is no active window" => Some("voice.reply.no_window"),
        "There is only one monitor" => Some("voice.reply.one_monitor"),
        "Too many timers are running" => Some("voice.reply.timers_full"),
        "That button cannot be added by voice" => Some("voice.reply.cannot_add_button"),
        crate::notes::ALREADY => Some("voice.reply.note_already"),
        crate::voice::heavy::NOT_ALLOWED => Some("voice.reply.close_not_allowed"),
        crate::homeassistant::NOT_CONFIGURED => Some("voice.reply.ha_not_set"),
        crate::homeassistant::REFUSED => Some("voice.reply.ha_refused"),
        crate::homeassistant::NO_ANSWER => Some("voice.reply.ha_no_answer"),
        crate::voice::heavy::NOT_RUNNING => Some("voice.reply.close_not_running"),
        crate::voice::heavy::NOT_CLOSED => Some("voice.reply.close_failed"),
        crate::notes::NO_DISK => Some("voice.reply.note_no_disk"),
        crate::voice::winops::NO_SEEK => Some("voice.reply.no_seek"),
        crate::voice::winops::NO_PLAYER => Some("voice.reply.no_player"),
        msg::NO_MIC => Some(key::NO_MIC),
        msg::SELECT_FIRST => Some(key::SELECT_FIRST),
        msg::TOO_LONG => Some(key::TOO_LONG),
        msg::NO_CONTEXT => Some(key::NO_CONTEXT),
        msg::NO_ANSWER => Some(key::DIDNT_GET),
        msg::DIV_ZERO => Some(key::DIV_ZERO),
        msg::NOT_NUMBER => Some(key::NOT_NUMBER),
        msg::FAIL_VRAM => Some(key::FAIL_VRAM),
        msg::FAIL_RAM => Some(key::FAIL_RAM),
        msg::FAIL_MODEL_FILE => Some(key::FAIL_MODEL_FILE),
        msg::FAIL_PORT => Some(key::FAIL_PORT),
        msg::FAIL_CRASH => Some(key::FAIL_CRASH),
        msg::FAIL_STT => Some(key::FAIL_STT),
        msg::MIC_UNAVAILABLE => Some(key::MIC_UNAVAILABLE),
        msg::COMMANDS_ONLY => Some(key::COMMANDS_ONLY),
        msg::SMART_ONLY => Some(key::SMART_ONLY),
        msg::TRANSLATE_SMART => Some(key::TRANSLATE_SMART),
        _ if text.starts_with(msg::TRANSLATE_WHICH) => Some(key::TRANSLATE_WHICH),
        msg::SMART_COMING => Some(key::SMART_COMING),
        _ => None,
    }
}

/// T73.24: the key of a command that did not work. Every known reason has words in the language of the user, so that no
/// English sentence of the agent is shown or read aloud; an unknown one is "that did not work".
pub(crate) fn failure_key(why: &str) -> ReplyKey {
    use super::shellguard as shell;
    if let Some(key) = executor_key(why) {
        return ReplyKey::plain(key);
    }
    if let Some(name) = why.strip_prefix(shell::NO_SUCH_FOLDER) {
        return ReplyKey::with("voice.reply.task_no_folder", "name", name);
    }
    if let Some(names) = why.strip_prefix(shell::WHICH_FOLDER) {
        return ReplyKey::with("voice.reply.task_which", "names", names);
    }
    if let Some(name) = why.strip_suffix(" did not open") {
        return ReplyKey::with("voice.reply.task_not_opened", "name", name);
    }
    ReplyKey::plain(match why {
        shell::NO_FIELD => "voice.reply.task_no_field",
        shell::NO_COMMAND_LINE => "voice.reply.task_no_command",
        shell::PROTECTED_WINDOW | super::screentask::PROTECTED_PROGRAM => "voice.reply.task_protected",
        "The window changed, nothing was read" => "voice.reply.task_window_changed",
        "Nothing to scroll" => "voice.reply.task_no_scroll",
        "The numbers are gone: say \"show numbers\" again" => "voice.reply.task_gone",
        "There is no such number" => "voice.reply.not_found_screen",
        "Only showing: say \"you may press\" to let me type" => "voice.reply.show_only_on",
        "Nothing to read: select some text first" => key::SELECT_FIRST,
        "A task is already running" => "voice.reply.task_busy",
        "The screen help is not ready" => "voice.reply.task_not_ready",
        _ => "voice.reply.task_failed",
    })
}

/// T75.8: the fixed words the screen help and the guide answer with, under their keys. Only for their own commands: a
/// model's answer is never touched.
fn of_screen(doing: Option<&ToolCall>, reply: &str) -> Option<ReplyKey> {
    if !matches!(doing, Some(ToolCall::UiAct { .. } | ToolCall::ScreenTask { .. } | ToolCall::Guide { .. } | ToolCall::GuideControl { .. } | ToolCall::FindOnScreen { .. } | ToolCall::ScreenNumbers)) {
        return None;
    }
    Some(ReplyKey::plain(match reply {
        "Pressed" => "voice.reply.pressed",
        "Scrolled" => "voice.reply.scrolled",
        "Tab closed" => "voice.reply.tab_closed",
        "OK" | "Done" => key::DONE,
        "Stopped" => "voice.reply.task_stopped",
        "That is as far as I can guide" => "voice.reply.guide_end",
        _ => return None,
    }))
}

/// A fixed phrase as an i18n key with its arguments (PROTOCOL.md 3: `replyKey` / `replyArgs`).
#[derive(Debug, Clone, PartialEq)]
pub struct ReplyKey {
    pub key: &'static str,
    pub args: BTreeMap<String, String>,
}

impl ReplyKey {
    pub fn plain(key: &'static str) -> ReplyKey {
        ReplyKey { key, args: BTreeMap::new() }
    }

    pub fn with(key: &'static str, name: &str, value: &str) -> ReplyKey {
        ReplyKey { key, args: BTreeMap::from([(name.to_string(), value.to_string())]) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Pc,
    Phone,
}

/// The microphone while a question waits for its "yes" or "no" (T29.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ear {
    /// Only the buttons and the keys answer (a phone, or the microphone failed).
    Off,
    /// The PC records the answer.
    Open,
    /// The recorded answer is being recognised.
    Busy,
}

/// T78.10: the result of a command that shows itself on the island in its own way (a guide that begins, "next" to one):
/// the request ends without an answer.
pub(crate) const QUIET: &str = "\u{1}quiet";
/// T78.10: while the clicks of a recipe are remembered only "done" and "stop" are taken.
const RECORDING_FIRST: &str = "Finish the recording first";

/// T72.7: the longest text of a `draft` (the field of the Talk screen takes 500 characters).
const DRAFT_MAX: usize = 500;
/// T72.7: the partial words of a listening of the orb are asked for this often, from the sound recorded so far.
pub const PARTIAL_EVERY_MS: u64 = 250;
/// T72.7: only this much of the end of the recording is recognised for the partial words (12 s of 16 kHz PCM16).
const PARTIAL_TAIL_BYTES: usize = 12 * super::BYTES_PER_SECOND;
/// The recognition of an answer that was said just before the deadline still gets this long.
const ANSWER_GRACE_MS: u64 = 5_000;

#[derive(Debug, Clone, PartialEq)]
pub enum Phase {
    Idle,
    Listening,
    Transcribing,
    /// The servers are starting (the first request after a pause).
    Loading,
    /// Waiting for the model's answer.
    Thinking,
    Confirming { call: Validated, deadline_ms: u64, ear: Ear },
    Executing,
    Done(String),
    Failed(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct State {
    /// T73.10: the number of the question that waits, and whether it is the first one of its card.
    pub ask: String,
    pub first_ask: bool,
    pub phase: Phase,
    pub id: Option<String>,
    pub source: Option<Source>,
    pub heard: Option<String>,
    /// The model's own short answer; replaces the standard result text.
    pub say: Option<String>,
    /// The key of the fixed phrase in `Done` / `Failed`; `None` for free text (the model's answer, an executor's result).
    pub reply_key: Option<ReplyKey>,
    /// What the request is, for the label of the pill (DATA_MODEL.md 13.7): `dictate` (a dictation) or `screen` (the screen is being looked at).
    pub activity: Option<&'static str>,
    /// T26.3: the shown answer can be continued; the window of the PC offers `followup::ACTIONS` under it.
    pub actions: bool,
    /// T28.3: what the phrase was understood as (`Heard` -> `Understood` -> doing it), set when a call starts.
    pub understood: Option<ConfirmInfo>,
    /// T29.P: a running call waits for the model to load first (a search on the screen): shown as "loading".
    pub model_wait: bool,
    /// T34.3: the result in `Done` was not pasted: the hint of its card (`textops::HINT_*`).
    pub paste: Option<&'static str>,
    /// T35.10: the model was asked a second time already.
    pub retried: bool,
    /// T43.1: the commands of the phrase that wait for their turn.
    pub rest: Vec<String>,
    /// T73.20: the phrase has several commands: one consent of the person holds for all of them.
    pub chain: bool,
    /// T43.1: the call of a command that is not the last one of its phrase: the next one waits until it is ready.
    pub running: Option<ToolCall>,
    /// T43.2: the request listens for a continuation of the one before, without the name of the assistant.
    pub follow: Option<Follow>,
    /// T43.2: what this request did needs no continuation (the PC was locked).
    pub no_follow: bool,
    /// T43.4: the call that runs ends the request without an answer.
    pub silent: bool,
    /// T44.2: the whole phrase of the request, the commands of it that were carried out, and the one that runs now.
    pub said: Option<String>,
    pub done: Vec<ToolCall>,
    pub doing: Option<ToolCall>,
    /// T47.4: the question that waits is a guess: "no" asks to say it another way.
    pub guessing: bool,
    /// T72.7: the request was started by the orb of the field of the Talk screen (`voice_listen`).
    pub listen: Option<ListenMode>,
    /// T75.7: how a task ended, or what it asks, when a request was in progress: it is told when that one is over.
    pub held: Vec<Event>,
    /// T76.6: the question with buttons that can still be answered.
    pub offer: Option<Offer>,
    /// T76.9: the request began while a question with buttons waited (its buttons are gone by now): "cancel" said in it
    /// is still meant for that question.
    pub after_question: bool,
}

/// T72.7: what the orb of the input field does with the phrase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListenMode {
    /// Like a spoken request: it is done after the phrase.
    Send,
    /// Only the words come back (`voice_draft`); nothing is done.
    Draft,
}

/// T43.2: the wait for a continuation: the answer that stays on show while it lasts.
#[derive(Debug, Clone, PartialEq)]
pub struct Follow {
    pub window_ms: u32,
    /// Speech was heard: the wait is over, the phrase is being recorded.
    pub speaking: bool,
    reply: String,
    reply_key: Option<ReplyKey>,
    actions: bool,
}

impl State {
    pub fn idle() -> State {
        State { ask: String::new(), first_ask: false, phase: Phase::Idle, id: None, source: None, heard: None, say: None, reply_key: None, activity: None, actions: false, understood: None, model_wait: false, paste: None, retried: false, rest: Vec::new(), chain: false, running: None, follow: None, no_follow: false, silent: false, said: None, done: Vec::new(), doing: None, guessing: false, listen: None, held: Vec::new(), offer: None, after_question: false }
    }

    /// Whether sound is being recorded now: the phrase, or the answer to a question.
    pub fn is_hearing(&self) -> bool {
        matches!(self.phase, Phase::Listening | Phase::Confirming { ear: Ear::Open, .. })
    }
}

/// The `voice` section of the state (PROTOCOL.md 3).
#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct VoiceInfo {
    pub state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<Source>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heard: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply: Option<String>,
    #[serde(rename = "replyKey", skip_serializing_if = "Option::is_none")]
    pub reply_key: Option<&'static str>,
    #[serde(rename = "replyArgs", skip_serializing_if = "BTreeMap::is_empty")]
    pub reply_args: BTreeMap<String, String>,
    /// The language of the request: a phone translates `replyKey` into it. Absent when nothing was heard.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confirm: Option<ConfirmInfo>,
    /// `dictate` or `screen` while the request runs: the pill says `Dictating...` or `Looking at the screen`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub activity: Option<&'static str>,
    /// T43.2: a continuation is waited for this long from now (`listening`, the answer before it stays in `reply`).
    /// For the window of the PC only.
    #[serde(skip)]
    pub follow_ms: Option<u32>,
    /// T26.3: what can be done with the shown answer. Only for the window of the PC (`pill_payload`); the phones do not get it.
    #[serde(skip)]
    pub actions: Vec<&'static str>,
    /// T28.3: what was understood and whether it is being done now; for the window of the PC only.
    #[serde(skip)]
    pub understood: Option<ConfirmInfo>,
    #[serde(skip)]
    pub executing: bool,
    /// T34.3: `(hint, whole text)` of a result that was not pasted; for the window of the PC only.
    #[serde(skip)]
    pub card: Option<(&'static str, String)>,
    /// T76.6: the buttons of the question that is on show; for the windows of the PC only.
    #[serde(skip)]
    pub choices: Option<Choices>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ConfirmInfo {
    /// The number of this question (PROTOCOL 11); empty in what is not one.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub ask: String,
    /// The English text: free text or the fallback of `key`.
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<&'static str>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub args: BTreeMap<String, String>,
    /// T75.7: a spoken word answers this question: the card says which ones.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub voice: bool,
}

fn cut(s: &str) -> String {
    s.chars().take(MAX_TEXT).collect()
}

impl State {
    pub fn info(&self) -> VoiceInfo {
        let (state, reply, confirm) = match &self.phase {
            Phase::Idle => ("idle", None, None),
            Phase::Listening => ("listening", None, None),
            Phase::Transcribing => ("recognizing", None, None),
            Phase::Executing if self.model_wait => ("loading", None, None),
            Phase::Thinking | Phase::Executing => ("thinking", None, None),
            Phase::Loading => ("loading", None, None),
            Phase::Confirming { call, ear, .. } => {
                let voice = *ear != Ear::Off && !press_only(&call.call);
                ("confirm", None, Some(ConfirmInfo { ask: self.ask.clone(), text: cut(&call.summary), key: call.key, args: call.args.clone(), voice }))
            }
            Phase::Done(r) => ("done", Some(cut(r)), None),
            Phase::Failed(r) => ("error", Some(cut(r)), None),
        };
        let idle = state == "idle";
        // T43.2: while a continuation is waited for, the answer before it stays on show.
        let waiting = self.follow.as_ref().filter(|f| state == "listening" && !f.speaking);
        let key = match waiting {
            Some(f) => f.reply_key.as_ref(),
            None => self.reply_key.as_ref().filter(|_| matches!(state, "done" | "error")),
        };
        VoiceInfo {
            state,
            id: self.id.clone().filter(|_| !idle),
            source: self.source.filter(|_| !idle),
            heard: self.heard.as_deref().map(cut),
            reply: waiting.map_or(reply, |f| Some(cut(&f.reply)).filter(|r| !r.is_empty())),
            reply_key: key.map(|k| k.key),
            reply_args: key.map(|k| k.args.clone()).unwrap_or_default(),
            lang: None,
            confirm,
            activity: self.activity.filter(|_| matches!(state, "listening" | "recognizing" | "thinking" | "loading")),
            follow_ms: waiting.map(|f| f.window_ms),
            actions: if waiting.map_or(self.actions && state == "done", |f| f.actions) { super::followup::ACTIONS.to_vec() } else { Vec::new() },
            understood: self.understood.clone().filter(|_| !idle),
            // While the call waits for the model the island says that, not "doing it".
            executing: self.phase == Phase::Executing && !self.model_wait,
            card: match (&self.phase, self.paste) {
                (Phase::Done(text), Some(hint)) => Some((hint, text.clone())),
                _ => None,
            },
            // Under the answer that asked, and while its continuation is waited for.
            choices: self.offer.as_ref().filter(|o| self.id.as_deref() == Some(o.on.as_str()) && (matches!(state, "done" | "error") || waiting.is_some())).map(|o| o.choices.clone()),
        }
    }
}

/// What `voice.log` says about an execution: never the text of the result or of the error.
fn executed_line(r: &Result<String, String>) -> &'static str {
    match r {
        Ok(_) => "executed: ok",
        Err(_) => "executed: error",
    }
}

/// The variant of an event without its payload (for `voice.log`).
fn event_name(e: &Event) -> &'static str {
    match e {
        Event::Start { source: Source::Pc, .. } => "Start(pc)",
        Event::Start { .. } => "Start(phone)",
        Event::NameAgain => "NameAgain",
        Event::FollowUp { .. } => "FollowUp",
        Event::SpeechStarted => "SpeechStarted",
        Event::FollowEnd => "FollowEnd",
        Event::AudioEnd => "AudioEnd",
        Event::NoAudio => "NoAudio",
        Event::TooShort => "TooShort",
        Event::Cancel => "Cancel",
        Event::GiveUp => "GiveUp",
        Event::Typed { .. } => "Typed",
        Event::Announce { .. } => "Announce",
        Event::Finished { .. } => "Finished",
        Event::Choose { .. } => "Choose",
        Event::OfferOver { .. } => "OfferOver",
        Event::Propose { .. } => "Propose",
        Event::ModelLoading => "ModelLoading",
        Event::ModelReady => "ModelReady",
        Event::Transcript(_) => "Transcript",
        Event::Spoken { .. } => "Spoken",
        Event::CaptureFailed(_) => "CaptureFailed",
        Event::NoSpeech => "NoSpeech",
        Event::Watchdog => "Watchdog",
        Event::LlmAnswer(_) => "LlmAnswer",
        Event::Wished(_) => "Wished",
        Event::Confirm { .. } => "Confirm",
        Event::Answer { .. } => "Answer",
        Event::Tick { .. } => "Tick",
        Event::Executed(_) => "Executed",
        Event::Settled(_) => "Settled",
        Event::Reset => "Reset",
        #[allow(unreachable_patterns)]
        _ => "Other",
    }
}

fn phase_name(p: &Phase) -> &'static str {
    match p {
        Phase::Idle => "Idle",
        Phase::Listening => "Listening",
        Phase::Transcribing => "Transcribing",
        Phase::Loading => "Loading",
        Phase::Thinking => "Thinking",
        Phase::Confirming { .. } => "Confirming",
        Phase::Executing => "Executing",
        Phase::Done(_) => "Done",
        Phase::Failed(_) => "Failed",
        #[allow(unreachable_patterns)]
        _ => "Other",
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Start { id: String, source: Source },
    /// T72.7: the orb of the field of the Talk screen listens (the PC microphone), with the partial words shown.
    StartListen { id: String, mode: ListenMode },
    /// T68.3: the name was said again while the PC listens: the same request records from the beginning, there is never a
    /// second one.
    NameAgain,
    /// T43.2: the answer is on show and was said to the end: a continuation is listened for this long.
    FollowUp { id: String, window_ms: u32 },
    /// T43.2: someone began to speak while a continuation was waited for.
    SpeechStarted,
    /// T43.2: a button under the answer was used while a continuation was waited for: the wait is over, the answer stays.
    FollowEnd,
    /// The recording is over (release, second hotkey press, silence, 30 s).
    AudioEnd,
    Cancel,
    /// T76.9: the question that waits is given up (a word of cancel, a "cancel" button); no command is stopped.
    GiveUp,
    /// The servers are starting.
    ModelLoading,
    /// T29.P: the model a running call waited for has loaded (or will not).
    ModelReady,
    Transcript(Result<String, String>),
    /// T73.20: the words of a recording made for the question with this number.
    Spoken { ask: String, text: Result<String, String> },
    /// The PC microphone could not be opened or died while recording.
    CaptureFailed(String),
    /// Nothing was said for 5 s (DATA_MODEL.md 12.6a): the request ends, no sound goes to recognition.
    NoSpeech,
    /// T32.H.3: a phone recording ended without any sound.
    NoAudio,
    /// T67.3b: a recording of the PC ended with less speech than a phrase has.
    TooShort,
    /// The state has not changed for 30 s (the watchdog).
    Watchdog,
    /// The model's answer: a tool call (with its short text) or nothing usable.
    LlmAnswer(Option<(RawCall, Option<String>)>),
    /// T73.4: what the phrase said over an open folder wants; `None`: the model did not say.
    Wished(Option<super::screensearch::Wish>),
    /// The model cannot answer at all (T28.2): the fixed text that says why.
    ModelFailed(&'static str),
    Confirm { id: String, yes: bool },
    /// An answer that names its question; `ask: None` is an app of a phone from before the numbers.
    Answer { id: String, yes: bool, ask: Option<String> },
    Tick { now_ms: u64 },
    Executed(Result<String, String>),
    /// T43.1: what a command of a chain started is there (or did not come): the next command may begin.
    Settled(Result<(), String>),
    Reset,
    /// M30: the PC itself asks (a button of the island): the call waits for the "yes" like a spoken one.
    Propose { id: String, call: Validated },
    /// T71.3s: a request typed in the field of the Talk screen: it goes the way of recognised words.
    Typed { id: String, text: String },
    /// M72: the end of a task that ran by itself, or why it waits.
    Announce { id: String, text: String, key: ReplyKey, offer: Option<Offer> },
    /// T78.10: the end of a guide or of a recording that ran beside the requests: `call` is what began it.
    Finished { id: String, call: ToolCall, result: Result<String, String> },
    /// T76.6 (`voice_choose`): a button of the question `ask` was pressed; `said` is what its card says was answered.
    Choose { id: String, ask: String, index: usize, said: String },
    /// The time of the buttons is over, or their question was given up.
    OfferOver { ask: String },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// T73.20: before the first command of a phrase of several, and at a "yes" inside it: one consent for them all.
    HoldChain,
    StartCapture,
    StopCapture,
    /// T43.F: a continuation heard speech.
    SpeechHeard,
    /// T44.2: a request was done; "save this as a button" now means it.
    Remember(super::savebutton::Saved),
    Transcribe,
    /// T72.7: the words of a `draft` listening (empty when nothing was said): the window puts them in its field.
    Draft { id: String, text: String },
    AskLlm(String),
    /// T73.4: a folder is in front: does the phrase look for files of it, for something on the web, or neither?
    AskWish(String),
    /// T35.10: the model chose what the phrase has no word for: asked once more without that tool (or that action).
    AskAgain { text: String, tool: String, action: Option<String> },
    Execute(ToolCall),
    /// T43.1: wait until what this call started is ready, then send `Event::Settled`.
    Settle(ToolCall),
    /// Send `Event::Tick` after this many milliseconds.
    ScheduleTick(u64),
    /// T79.1: the settings window is shown at this tab.
    OpenSettings(&'static str),
    /// T79.1: the download of the smart answers begins.
    DownloadSmart,
    /// T80.4: a word about the smart task that runs, and the words themselves.
    Steer(Word, String),
    /// T80.8: words answer the open question of the smart task, by its number.
    SmartAnswer(String, ToQuestion),
}

pub struct Env<'a> {
    pub table: &'a Table,
    pub ctx: &'a Context,
    pub confirm_ms: u64,
    /// "Dictate" is waiting: the next phrase is typed as it is, not understood as a command.
    pub dictate: bool,
}

fn describe(i: &Intent) -> String {
    let arg = i.args.values().filter_map(|v| v.as_str().map(str::to_string).or_else(|| v.as_u64().map(|n| n.to_string()))).collect::<Vec<_>>().join(" ");
    if arg.is_empty() { i.tool.replace('_', " ") } else { format!("{} {arg}", i.tool.replace('_', " ")) }
}

/// The name of a program that was asked for and is not on this PC, as the table or the words of the phrase read it.
fn unknown_app(s: &State, env: &Env) -> Option<String> {
    let heard = s.heard.as_deref()?;
    let intent = match env.table.matches(heard) {
        Match::Hit(i) => i,
        Match::None => env.table.cue(heard)?,
        Match::Ambiguous(_) => return None,
    };
    let name = intent.args.get("name")?.as_str()?.to_string();
    if !matches!(intent.tool.as_str(), "open_app" | "switch_app" | "close_app") {
        return None;
    }
    let raw = RawCall { tool: intent.tool, args: serde_json::Value::Object(intent.args) };
    matches!(validate(&raw, env.ctx), Resolved::Reject(why) if why == super::tools::NOT_INSTALLED).then_some(name)
}

fn no_app(s: State, name: &str) -> (State, Vec<Effect>) {
    finish_key(s, Phase::Failed(format!("Couldn't find the program {name}")), ReplyKey::with(key::NO_APP, "name", name))
}

/// T47.4: the one command a phrase that was not understood most likely meant, by sound, with the question to ask about
/// it ("Открой Spotify?"). Nothing when the nearest readings mean different things or none can be done here.
pub fn best_guess(heard: &str, env: &Env, slack: usize) -> Option<Validated> {
    let mut found: Vec<Validated> = Vec::new();
    let mut nearest = None;
    for (distance, intent, words) in env.table.guesses(heard, slack) {
        if nearest.is_some_and(|n| distance > n) {
            break;
        }
        let Resolved::Ready(mut v) = validate(&RawCall { tool: intent.tool, args: serde_json::Value::Object(intent.args) }, env.ctx) else { continue };
        // What is dangerous is never guessed: it is asked as before, from words that say it.
        if v.confirm || matches!(v.call, ToolCall::CloseApp { .. }) {
            continue;
        }
        nearest = Some(distance);
        if found.iter().any(|other| other.call == v.call) {
            continue;
        }
        let what = match &v.call {
            ToolCall::OpenApp { name, .. } | ToolCall::SwitchApp { name, .. } | ToolCall::CloseApp { name, .. } => format!("{words} {name}"),
            _ => words,
        };
        let mut chars = what.chars();
        let what: String = chars.next().into_iter().flat_map(char::to_uppercase).chain(chars).collect();
        v.summary = format!("{what}?");
        v.key = Some(key::GUESS);
        v.args = [("what".to_string(), what)].into_iter().collect();
        v.confirm = true;
        found.push(v);
    }
    if found.len() == 1 { found.pop() } else { None }
}

/// T47.4: asks the guess, or says "didn't get" when there is none.
fn guess_or(s: State, env: &Env, now_ms: u64, otherwise: (State, Vec<Effect>)) -> (State, Vec<Effect>) {
    // T67.1a: no command is guessed from a question.
    // T68.3: nor from a phrase that says not to do it.
    match s.heard.as_deref().filter(|h| !super::safety::is_question(h, env.table) && !env.table.negated(h, &[])).and_then(|h| best_guess(h, env, GUESS_SLACK)) {
        Some(v) => {
            let mut s = s;
            s.guessing = true;
            s.say = None;
            let pc = s.source == Some(Source::Pc);
            number_question(&mut s);
            s.phase = Phase::Confirming { call: v, deadline_ms: now_ms + GUESS_WAIT_MS, ear: if pc { Ear::Open } else { Ear::Off } };
            let mut effects = vec![Effect::ScheduleTick(GUESS_WAIT_MS)];
            if pc {
                effects.insert(0, Effect::StartCapture);
            }
            (s, effects)
        }
        None => otherwise,
    }
}

/// Two words or more, or a question mark: somebody said something, even if it is no command.
fn is_a_sentence(heard: &str) -> bool {
    heard.trim_end().ends_with('?') || heard.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count() >= 2
}

/// The model gave nothing: say why the table's own reading was refused, when there was one, else `otherwise`.
fn no_answer(s: State, env: &Env, otherwise: &str, now_ms: u64) -> (State, Vec<Effect>) {
    if let Some(name) = unknown_app(&s, env) {
        return no_app(s, &name);
    }
    let table_reject = s.heard.as_deref().and_then(|h| match env.table.matches(h) {
        Match::Hit(i) => match validate(&RawCall { tool: i.tool, args: serde_json::Value::Object(i.args) }, env.ctx) {
            Resolved::Reject(why) => Some(why),
            _ => None,
        },
        _ => None,
    });
    match table_reject {
        // T73.24: the refusal is an English sentence, so the reply is a key without it.
        Some(why) => {
            let key = failure_key(&why);
            finish_key(s, Phase::Failed(format!("Can't do that: {why}")), key)
        }
        None => no_guess(s, env, otherwise, now_ms),
    }
}

/// "Didn't get that" (or why the model is not there), unless a guess can be asked instead.
fn no_guess(s: State, env: &Env, otherwise: &str, now_ms: u64) -> (State, Vec<Effect>) {
    let failed = finish_key(s.clone(), Phase::Failed(otherwise.to_string()), ReplyKey::plain(executor_key(otherwise).unwrap_or(key::DIDNT_GET)));
    guess_or(s, env, now_ms, failed)
}

/// T70.11a: the call a phrase leads to without the model, by a template as written or by one put right.
pub(crate) fn fast_call(text: &str, table: &Table, ctx: &Context) -> Option<ToolCall> {
    let env = Env { table, ctx, confirm_ms: CONFIRM_TIMEOUT_MS, dictate: false };
    let resolved = match table.matches(text) {
        Match::Hit(intent) => validate(&RawCall { tool: intent.tool, args: serde_json::Value::Object(intent.args) }, ctx),
        Match::None => repaired(text, &env)?.1,
        Match::Ambiguous(_) => return None,
    };
    match resolved {
        Resolved::Ready(v) => Some(v.call),
        _ => None,
    }
}

/// T70.14: whether the word is a control command of the tables (`safety::control`).
fn steers(text: &str, env: &Env) -> bool {
    let cued = || {
        let intent = env.table.cue(text)?;
        match validate(&RawCall { tool: intent.tool, args: serde_json::Value::Object(intent.args) }, env.ctx) {
            Resolved::Ready(v) => Some(v.call),
            _ => None,
        }
    };
    fast_call(text, env.table, env.ctx).or_else(cued).is_some_and(|call| super::safety::control(&call))
}

/// T32.H.2: the command behind a verb the recognition got wrong. Of the readings that can be done on this PC the nearest
/// ones are taken, and they must mean one thing; otherwise nothing is guessed and the model gets the phrase.
fn repaired(text: &str, env: &Env) -> Option<(RawCall, Resolved)> {
    let mut found: Vec<(RawCall, Resolved)> = Vec::new();
    let mut nearest = None;
    for (distance, intent) in env.table.near_commands(text) {
        if nearest.is_some_and(|n| distance > n) {
            break;
        }
        let raw = RawCall { tool: intent.tool, args: serde_json::Value::Object(intent.args) };
        let resolved = validate(&raw, env.ctx);
        if matches!(resolved, Resolved::Reject(_)) {
            continue;
        }
        nearest = Some(distance);
        if !found.iter().any(|(_, other)| *other == resolved) {
            found.push((raw, resolved));
        }
    }
    let (raw, mut resolved) = if found.len() == 1 { found.pop()? } else { return None };
    // A program is never closed on a guess without a "yes".
    if let Resolved::Ready(v) = &mut resolved {
        if let ToolCall::CloseApp { name, .. } = &v.call {
            v.args = [("name".to_string(), name.clone())].into_iter().collect();
            v.key = Some("voice.confirm.close_heavy");
            v.confirm = true;
        }
    }
    Some((raw, resolved))
}

/// T43.2: whether a continuation is listened for after what `state` shows: an answer to a request of the PC. Not after
/// a failure (but "no such program", which asks to be said again), a dictation, a text that waits to be pasted by hand
/// or a lock of the PC.
pub fn follow_up_after(state: &State) -> bool {
    let answered = match &state.phase {
        Phase::Done(_) => true,
        Phase::Failed(_) => state.reply_key.as_ref().is_some_and(|k| k.key == key::NO_APP),
        _ => false,
    };
    answered && state.source == Some(Source::Pc) && state.paste.is_none() && state.activity != Some("dictate") && !state.no_follow
}

/// Starts a call; the pill says what is going on while it runs.
fn executing(mut s: State, v: &Validated) -> (State, Vec<Effect>) {
    let mut call = v.call.clone();
    // T35.10: "the weather tomorrow" is answered with that day.
    if let (ToolCall::Status { topic }, Some(heard)) = (&mut call, s.heard.as_deref()) {
        *topic = super::status::on_the_day(*topic, heard);
    }
    s.understood = Some(understood(v));
    s.doing = Some(call.clone());
    s.phase = Phase::Executing;
    s.model_wait = false;
    if matches!(call, ToolCall::ScreenAsk { .. }) {
        s.activity = Some("screen");
    }
    // The result of arithmetic and of a question is the answer itself, not the few words the model said with the call.
    // The same for what is read from the PC (T35.S: the model said a time of its own instead of the brief of the day).
    if matches!(call, ToolCall::Calc { .. } | ToolCall::Ask { .. } | ToolCall::Status { .. } | ToolCall::Calendar { .. } | ToolCall::TextTransform { .. } | ToolCall::ReplyAction { .. } | ToolCall::DayBrief | ToolCall::RemindersShow | ToolCall::ListShow { .. } | ToolCall::MemoryTop) {
        s.say = None;
    }
    // An answer that is shown (not pasted) can be continued; the flag only counts when the result is not empty.
    s.actions = matches!(call, ToolCall::TextTransform { .. } | ToolCall::ReplyAction { kind: super::followup::Kind::Again });
    s.running = (!s.rest.is_empty()).then(|| call.clone());
    s.no_follow |= matches!(call, ToolCall::System(_));
    // T43.4: the island shows what was asked for itself: an answer on top of the words would hide them.
    s.silent = s.source == Some(Source::Pc) && matches!(call, ToolCall::LyricsWindow { .. } | ToolCall::LyricsFold);
    (s, vec![Effect::Execute(call)])
}

/// T43.1: "open Spotify and turn the music on": the program that was just opened is where the music is started.
fn in_that_program(previous: Option<&ToolCall>, resolved: Resolved) -> Resolved {
    match (previous, resolved) {
        (Some(ToolCall::OpenApp { name, program }), Resolved::Ready(v)) if matches!(v.call, ToolCall::MediaPlay) => {
            Resolved::Ready(Validated { call: ToolCall::AppPlay { name: name.clone(), program: program.clone(), query: None }, ..v })
        }
        (_, resolved) => resolved,
    }
}

/// Whatever ends a request ends its chain.
fn ends_chain(s: &mut State) {
    if matches!(s.phase, Phase::Done(_) | Phase::Failed(_)) {
        s.rest.clear();
        s.running = None;
        s.chain = false;
    }
}

fn finish(mut s: State, phase: Phase) -> (State, Vec<Effect>) {
    s.phase = phase;
    s.reply_key = None;
    ends_chain(&mut s);
    if !matches!(s.phase, Phase::Done(ref t) if !t.is_empty()) {
        s.actions = false;
    }
    (s, Vec::new())
}

/// `finish` for a fixed phrase: the text is the English fallback of `key`.
fn finish_key(mut s: State, phase: Phase, key: ReplyKey) -> (State, Vec<Effect>) {
    s.phase = phase;
    ends_chain(&mut s);
    s.reply_key = Some(key);
    s.actions = false;
    (s, Vec::new())
}

/// Runs a tool call through `validate` and moves to confirm, execute, a question or a failure.
fn resolve(s: State, raw: &RawCall, now_ms: u64, env: &Env, from_model: bool) -> (State, Vec<Effect>) {
    if negated(&s, raw, env) {
        return finish_key(s, Phase::Done(msg::WONT.into()), ReplyKey::plain(key::WONT));
    }
    // T73.15: "the chat with someone" opens no program by the tables; the model reads the phrase.
    if let Some(heard) = s.heard.clone().filter(|h| !from_model && !env.dictate && super::guard::chat_is_no_program(raw, h, env.ctx)) {
        let mut s = s;
        s.phase = Phase::Thinking;
        return (s, vec![Effect::AskLlm(heard)]);
    }
    let resolved = validate(raw, env.ctx);
    offering(s, raw, resolved, now_ms, env, from_model)
}

enum Which {
    /// One timer is meant, or none runs by that name (the answer says so).
    One(State, ToolCall),
    /// Several are: the question, with a button for each.
    Asked(State),
}

/// T78.1: which timer `op` is about, by its name among those that run.
fn which_timer(mut s: State, op: &TimerOp, env: &Env) -> Which {
    let label = match op {
        TimerOp::Add { label, .. } | TimerOp::Cancel { label, .. } => label.as_deref(),
        _ => None,
    };
    let meant = super::timers::named(&env.ctx.timers, label);
    let repeated = |name: &str| meant.iter().filter(|t| t.label.as_deref() == Some(name)).count() > 1;
    // Two called alike are told apart by the length they were set for.
    let names: Vec<String> = meant
        .iter()
        .map(|t| match t.label.as_deref() {
            Some(l) if repeated(l) => format!("{l} {}", super::timers::clock(t.total_sec)),
            Some(l) => l.to_string(),
            None => super::timers::clock(t.total_sec),
        })
        .collect();
    let ids: Vec<String> = meant.iter().map(|t| t.id.clone()).collect();
    let card = s.id.clone().unwrap_or_default();
    // Alike in the name and in the length, or too many for buttons: the nearest one is meant.
    match Offer::names(&card, &names, None, Pick::Timer { op: op.clone(), ids: ids.clone(), names: names.clone() }) {
        Some(offer) if meant.len() > 1 => {
            s.offer = Some(offer);
            let (asked, _) = finish_key(s, Phase::Done("Which timer?".into()), ReplyKey::plain("voice.reply.timer_which"));
            Which::Asked(asked)
        }
        _ => {
            let call = match ids.first() {
                Some(id) => op.of(id),
                None => op.clone(),
            };
            Which::One(s, ToolCall::Timers(call))
        }
    }
}

/// T78.1: the name of one of the timers asked about, or its number ("the second"), said or typed as the answer.
fn timer_answer(s: &State, text: &str, env: &Env) -> Option<ToolCall> {
    let offer = s.offer.as_ref().filter(|o| std::time::Instant::now() < o.until)?;
    let Pick::Timer { op, ids, names } = &offer.pick else { return None };
    let rest = super::namecheck::strip(text, env.table.wake_forms());
    let said = rest.as_deref().unwrap_or(text);
    let index = super::timers::ordinal(said).filter(|i| *i < ids.len()).or_else(|| names.iter().position(|n| super::timers::same_name(n, said)))?;
    Some(ToolCall::Timers(op.of(&ids[index])))
}

/// T79.1 p. 4: the name of a language, said or typed as the answer to "into which language?".
fn language_answer(s: &State, text: &str, env: &Env) -> Option<ToolCall> {
    let offer = s.offer.as_ref().filter(|o| std::time::Instant::now() < o.until)?;
    let Pick::Language { text: source, .. } = &offer.pick else { return None };
    let rest = super::namecheck::strip(text, env.table.wake_forms());
    let code = super::textops::spoken_language(rest.as_deref().unwrap_or(text))?;
    Some(ToolCall::TextTransform { op: super::textops::Op::Translate, lang: Some(code.to_string()), text: source.clone() })
}

/// `proceed`, with buttons when the question is which of several programs.
fn offering(mut s: State, raw: &RawCall, resolved: Resolved, now_ms: u64, env: &Env, from_model: bool) -> (State, Vec<Effect>) {
    let resolved = match resolved {
        Resolved::Ready(mut v) => match v.call.clone() {
            ToolCall::Timers(op @ (TimerOp::Add { id: None, .. } | TimerOp::Cancel { id: None, .. })) => match which_timer(s, &op, env) {
                Which::One(state, call) => {
                    s = state;
                    v.call = call;
                    Resolved::Ready(v)
                }
                Which::Asked(asked) => return (asked, Vec::new()),
            },
            _ => Resolved::Ready(v),
        },
        other => other,
    };
    if let (Resolved::Ask { options, .. }, "open_app" | "switch_app" | "close_app" | "app_play") = (&resolved, raw.tool.as_str()) {
        let pick = Pick::Program { raw: raw.clone(), names: options.clone(), heard: s.heard.clone(), said: s.said.clone(), from_model };
        let card = s.id.clone().unwrap_or_default();
        s.offer = Offer::names(&card, options, None, pick);
    }
    proceed(s, resolved, now_ms, env, from_model)
}

/// T47.5: commands whose own words are a negation ("не то", "stop reading", "don't remember").
const SAID_AS_NEGATION: &[&str] = &["find_on_screen", "screen_mode", "screen_task", "read_aloud", "memory_remove", "text_transform", "guide_control", "reply_action", "type_text"];

/// T47.5: the phrase negates the command it reads as ("не включай ничего на ютубе"): nothing is done, by the tables
/// and by the model alike. The words the command takes as they are (a query, a text) may hold a negation of their own.
fn negated(s: &State, raw: &RawCall, env: &Env) -> bool {
    let Some(heard) = s.heard.as_deref() else { return false };
    if SAID_AS_NEGATION.contains(&raw.tool.as_str()) {
        return false;
    }
    // A name of a program is not free: a slot swallows "discord मत" as well as "discord".
    let free: Vec<&str> = raw.args.as_object().map(|a| a.iter().filter(|(k, _)| k.as_str() != "name").filter_map(|(_, v)| v.as_str()).collect()).unwrap_or_default();
    env.table.negated(heard, &free)
}

fn proceed(mut s: State, resolved: Resolved, now_ms: u64, env: &Env, from_model: bool) -> (State, Vec<Effect>) {
    let mut resolved = in_that_program(s.running.as_ref(), resolved);
    if let (Resolved::Ready(v), Some(heard), false) = (&mut resolved, s.heard.clone(), env.dictate) {
        // T67.1a: a question is only answered: the tables hand it to the model, and what the model chose becomes an answer.
        // T67.1c: except a polite request for a safe action it names, or for a dangerous one, which asks first.
        let said = s.said.as_deref().unwrap_or(&heard);
        let held = match super::safety::asking(said, env.table) {
            super::safety::Asking::No => false,
            super::safety::Asking::Request => !super::safety::answers(&v.call) && !super::safety::request_allows(&v.call, &heard, env.ctx, from_model),
            super::safety::Asking::World => !super::safety::answers(&v.call),
        };
        // T70.11: a question the tables write out in full ("what is in the recycle bin") is their command, not a guess.
        let written = !from_model && env.table.is_written_bare(said) && !super::safety::dangerous(&v.call, env.ctx);
        if (held && !written) || super::safety::asks_inside(&v.call, env.table) {
            if !from_model {
                s.phase = Phase::Thinking;
                return (s, vec![Effect::AskLlm(heard)]);
            }
            s.say = None;
            return match validate(&RawCall { tool: "ask".into(), args: serde_json::json!({ "question": heard }) }, env.ctx) {
                Resolved::Ready(answer) => executing(s, &answer),
                _ => finish_key(s, Phase::Failed(msg::DIDNT_GET.into()), ReplyKey::plain(key::DIDNT_GET)),
            };
        }
        // One word is too little to close or switch off anything by; anything else of the kind waits for a "yes".
        if super::safety::dangerous(&v.call, env.ctx) && super::safety::one_word(&heard, env.table) {
            return finish_key(s, Phase::Failed(msg::DIDNT_GET.into()), ReplyKey::plain(key::DIDNT_GET));
        }
        super::safety::ask_first(v, env.ctx);
    }
    match resolved {
        Resolved::Ready(v) if v.confirm => confirming(s, v, now_ms, env),
        Resolved::Ready(v) => executing(s, &v),
        Resolved::Ask { question, options, apps } => {
            let reply = match options.as_slice() {
                [a, b] if apps => ReplyKey { key: key::WHICH_APP, args: [("a".to_string(), a.clone()), ("b".to_string(), b.clone())].into_iter().collect() },
                [a, b, c, ..] if apps => ReplyKey { key: key::WHICH_APP_3, args: [("a".to_string(), a.clone()), ("b".to_string(), b.clone()), ("c".to_string(), c.clone())].into_iter().collect() },
                _ => ReplyKey::with(key::WHICH, "options", &options.iter().take(3).cloned().collect::<Vec<_>>().join(" / ")),
            };
            finish_key(s, Phase::Done(question), reply)
        }
        Resolved::Reject(why) if super::savebutton::reason_key(&why).is_some() => {
            let key = super::savebutton::reason_key(&why).expect("checked above");
            finish_key(s, Phase::Failed(why), ReplyKey::plain(key))
        }
        Resolved::Reject(why) if from_model => match unknown_app(&s, env).filter(|_| why == super::tools::NOT_INSTALLED) {
            Some(name) => no_app(s, &name),
            None => no_guess(s, env, msg::DIDNT_GET, now_ms),
        },
        Resolved::Reject(why) => {
            let key = failure_key(&why);
            finish_key(s, Phase::Failed(format!("Can't do that: {why}")), key)
        }
    }
}

/// How long a question that needs a press waits.
const PRESS_WAIT_MS: u64 = 30_000;

/// M72: what a spoken "yes" cannot allow: paying and passwords.
pub(crate) fn press_only(call: &ToolCall) -> bool {
    match call {
        ToolCall::ScreenTask { goal: None, press_only, .. } => *press_only,
        ToolCall::UiAct { target: Some(target), action, .. } => action.presses() && super::screentask::pays(target),
        _ => false,
    }
}

/// The question of `screentask::Ask` as a confirmation of the island.
pub fn screen_question(ask: &super::screentask::Ask) -> Validated {
    let (key, summary) = match ask.kind {
        // "to whom · where · what" (T72.3): `place` is already "to whom · where".
        "type" => ("voice.confirm.screen_type", format!("{} · Type {} into a password field", ask.place, ask.what)),
        "enter" => ("voice.confirm.screen_enter", format!("{} · Press Enter and send “{}”", ask.place, ask.what)),
        "open" => ("voice.confirm.screen_open", format!("{} · Open “{}”", ask.place, ask.what)),
        "run" => ("voice.confirm.screen_run", format!("{} · Run “{}”?", ask.place, ask.what)),
        // T73.16: the name is the one in the head of the open chat, the text is whole.
        "send" => ("voice.confirm.chat_send", format!("{} · Send “{}”?", ask.place, ask.what)),
        "unread" => ("voice.confirm.chat_send_unread", format!("{} · Send the message? Its text could not be read", ask.place)),
        "form" => ("voice.confirm.screen_enter_form", format!("{} · {} · Press Enter?", ask.place, ask.what)),
        _ => ("voice.confirm.screen_press", format!("{} · Press “{}”", ask.place, ask.what)),
    };
    Validated {
        call: ToolCall::ScreenTask { goal: None, press_only: ask.press_only, slot: ask.slot },
        confirm: true,
        summary,
        key: Some(key),
        args: [("what".to_string(), ask.what.clone()), ("place".to_string(), ask.place.clone())].into_iter().collect(),
    }
}

/// A number of its own for a new question; remembers which cards were asked about already.
fn number_question(s: &mut State) {
    // T73.13: never forgotten while the program runs: a card pushed out of a short history would count as new, and a
    // "yes" without a number would be taken for it. A number is kept per card that was ever asked about.
    static ASKED: std::sync::LazyLock<std::sync::Mutex<std::collections::HashSet<String>>> = std::sync::LazyLock::new(Default::default);
    s.ask = format!("{:016x}", rand::random::<u64>());
    s.first_ask = ASKED.lock().unwrap().insert(s.id.clone().unwrap_or_default());
}

/// Asks the question. A request of the PC also listens for the spoken answer, and gets half as long again to say it.
fn confirming(mut s: State, call: Validated, now_ms: u64, env: &Env) -> (State, Vec<Effect>) {
    let pc = s.source == Some(Source::Pc);
    // T67.1a: a dangerous call waits a short, fixed time wherever it was asked from.
    let window = if pc { env.confirm_ms + env.confirm_ms / 2 } else { env.confirm_ms };
    let window = if super::safety::dangerous(&call.call, env.ctx) { window.min(super::safety::confirm_ms()) } else { window };
    // M72: a press by hand needs the time to reach the PC.
    // T75.3: a whole schedule is read before the "yes".
    let window = if press_only(&call.call) || matches!(call.call, ToolCall::Schedules(_)) { window.max(PRESS_WAIT_MS) } else { window };
    number_question(&mut s);
    s.phase = Phase::Confirming { call, deadline_ms: now_ms + window, ear: if pc { Ear::Open } else { Ear::Off } };
    let mut effects = vec![Effect::ScheduleTick(window)];
    if pc {
        effects.insert(0, Effect::StartCapture);
    }
    (s, effects)
}

/// What a phrase says to the card `key`: "yes" and "no" of the table, or the word of one of its own two buttons.
fn card_answer(key: Option<&str>, env: &Env, text: &str) -> Option<bool> {
    env.table.answer(text).or_else(|| button_answer(key, [&env.ctx.ui_lang, &env.ctx.lang], text))
}

/// T80.20: whether the phrase is a "yes" or a "no" to the card `key`.
pub(crate) fn is_yes_or_no(key: Option<&str>, table: &Table, langs: [&str; 2], text: &str) -> bool {
    table.answer(text).or_else(|| button_answer(key, langs, text)).is_some()
}

/// T75.7: the label of the card's "yes" button or a form of it, or the same of "Cancel", said as the whole phrase
/// ("please" may go with it). The words are those of the dictionaries the window reads.
fn button_answer(key: Option<&str>, langs: [&str; 2], text: &str) -> Option<bool> {
    use super::matcher::tokens;
    use crate::automations::words::{confirm_action, phrase};
    let action = confirm_action(key.unwrap_or_default());
    langs.iter().find_map(|lang| {
        let forms = |of: &str| phrase(lang, of).into_iter().flat_map(|w| w.split('|')).map(tokens).filter(|w| !w.is_empty()).collect::<Vec<_>>();
        let please = forms("voice.word.please");
        let mut said = tokens(text);
        for polite in &please {
            if said.starts_with(polite) {
                said.drain(..polite.len());
            }
            if said.ends_with(polite) {
                said.truncate(said.len() - polite.len());
            }
        }
        if forms(&format!("voice.word.{action}")).contains(&said) {
            Some(true)
        } else {
            forms("voice.word.common.cancel").contains(&said).then_some(false)
        }
    })
}

/// What words typed into the field say to an open card of "yes" and "no".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ToCard {
    Yes,
    No,
    /// A "yes" where only the button counts.
    PressByHand,
    /// No answer: the card closes with nothing done, and the words are a request of their own.
    Other,
}

/// T80.8 p.11: typed words answer the card of a command as the ones of a smart task's question do. `None`: no card of
/// this PC waits.
pub(crate) fn typed_to_card(state: &State, table: &Table, ctx: &Context, text: &str) -> Option<ToCard> {
    let Phase::Confirming { call, .. } = &state.phase else { return None };
    if state.source != Some(Source::Pc) {
        return None;
    }
    let rest = super::namecheck::strip(text, table.wake_forms());
    let env = Env { table, ctx, confirm_ms: 0, dictate: false };
    Some(match card_answer(call.key, &env, rest.as_deref().unwrap_or(text)) {
        Some(true) if press_only(&call.call) => ToCard::PressByHand,
        Some(true) => ToCard::Yes,
        Some(false) => ToCard::No,
        None => ToCard::Other,
    })
}

/// A "yes": the microphone closes and the call runs. A "no": the microphone closes.
fn answered(mut s: State, call: &Validated, yes: bool) -> (State, Vec<Effect>) {
    let pc = s.source == Some(Source::Pc);
    // T47.4: a guess that was wrong asks for other words.
    let guess = std::mem::take(&mut s.guessing);
    let (next, mut effects) = match (yes, guess) {
        (true, _) => executing(s, call),
        (false, _) if matches!(call.key, Some("voice.confirm.chat_send" | "voice.confirm.chat_send_unread")) => finish_key(s, Phase::Done(msg::CANCELLED.into()), ReplyKey::plain("voice.reply.chat_not_sent")),
        (false, true) => finish_key(s, Phase::Done(msg::SAY_OTHERWISE.into()), ReplyKey::plain(key::SAY_OTHERWISE)),
        (false, false) => finish_key(s, Phase::Done(msg::CANCELLED.into()), ReplyKey::plain(key::CANCELLED)),
    };
    // T73.20: the "yes" of the person is a new consent for what is left of the phrase.
    if yes && next.chain {
        effects.insert(0, Effect::HoldChain);
    }
    if pc {
        effects.insert(0, Effect::StopCapture);
    }
    (next, effects)
}

/// The same question with the microphone in another state.
fn hearing(mut s: State, ear: Ear) -> State {
    if let Phase::Confirming { ear: now, .. } = &mut s.phase {
        *now = ear;
    }
    s
}

/// T73.4: whether a phrase said over an open folder may be a search there: what no fast command reads, and what the tables take
/// for a search. Everything the tables know is done at once as before.
fn may_search_folder(text: &str, env: &Env) -> bool {
    // T78.1: "how long is left" is no command of the tables, yet it is about a running timer, not about a file.
    if !env.ctx.folder_front || env.dictate || orders_to_type(text) || env.table.timer(text, &env.ctx.timers).is_some() {
        return false;
    }
    let search = |raw: &RawCall| raw.tool == "find_on_screen" || raw.tool == "web_search" && raw.args.get("site").and_then(|v| v.as_str()).is_none_or(|site| site == "web");
    let polite = super::safety::request_rest(text, env.table);
    let said = polite.as_deref().unwrap_or(text);
    match env.table.matches(said) {
        Match::Hit(i) => {
            let raw = RawCall { tool: i.tool, args: serde_json::Value::Object(i.args) };
            search(&raw) || matches!(validate(&raw, env.ctx), Resolved::Reject(_)) && super::guard::named(text, env.ctx, env.table).is_none()
        }
        Match::Ambiguous(_) => false,
        Match::None => {
            if super::guard::named(text, env.ctx, env.table).is_some() {
                return false;
            }
            if let Some((raw, _)) = repaired(text, env) {
                return search(&raw);
            }
            // A word that only hints at a command ("photo", "song") says nothing over a folder, except of what steers the PC itself.
            !env.table.cue(text).is_some_and(|i| matches!(i.tool.as_str(), "volume" | "brightness" | "mic" | "status" | "timer" | "remind" | "system"))
        }
    }
}

/// T75.3: what the phrase says about schedules; `None`: it goes on as usual.
fn about_schedules(text: &str, env: &Env) -> Option<Talk> {
    // T75.6: a message to a chat is a message, whatever it says about days and meetings.
    if super::chats::ON && super::chats::wanted(text) {
        return None;
    }
    let command = || matches!(env.table.matches(text), Match::Hit(_));
    // While the PC asks, a whole phrase of a schedule is an answer too, and no other command takes it.
    if env.ctx.schedule_waits && (!command() || matches!(said::read(text), said::Read::Schedule(_))) {
        return Some(Talk::Answer(text.to_string()));
    }
    if env.table.negated(text, &[]) {
        return None;
    }
    match said::read(text) {
        said::Read::Schedule(said) => Some(Talk::Add(said)),
        said::Read::List => Some(Talk::List),
        said::Read::Off(name) => Some(Talk::Off(name)),
        said::Read::Unclear if !command() => Some(Talk::Model(text.to_string())),
        _ => None,
    }
}

/// T80.4: what these words say to the smart task that runs, and the words without the name.
fn about_the_task(text: &str, env: &Env) -> Option<(Word, String)> {
    let paused = env.ctx.smart_task.filter(|_| !env.dictate && !env.ctx.guide_recording)?;
    let rest = super::namecheck::strip(text, env.table.wake_forms());
    let said = rest.as_deref().unwrap_or(text);
    let word = env.table.task_word(said, paused)?;
    let taken = match word {
        // "Now louder" is a command of its own.
        Word::Change => !matches!(env.table.matches(said), Match::Hit(_)),
        // The stop of the screen helper takes its own words as before.
        Word::Stop => !(env.ctx.guide_running && guide_word(env.table, said).is_some()),
        Word::Pause | Word::Resume => true,
    };
    taken.then(|| (word, said.to_string()))
}

/// T80.8: what a phrase does to the open question of the smart task: "yes" or the word of its button allows it, "no"
/// refuses, other words are the answer it asks for, or else change the task and close the question with nothing done.
/// `None`: there is no question, or the words are about the task itself (pause, go on).
fn about_its_question(text: &str, env: &Env) -> Option<(&'static str, &'static str, Vec<Effect>)> {
    let question = env.ctx.smart_question.as_ref().filter(|_| !env.dictate && !env.ctx.guide_recording && !text.is_empty())?;
    let rest = super::namecheck::strip(text, env.table.wake_forms());
    let said = rest.as_deref().unwrap_or(text);
    let answer = |a: ToQuestion| Effect::SmartAnswer(question.ask.clone(), a);
    let heard = card_answer(question.key, env, said);
    // "Cancel", as the button says it, refuses the question only; "stop" ends the task.
    let cancel = button_answer(question.key, [&env.ctx.ui_lang, &env.ctx.lang], said) == Some(false);
    match env.table.task_word(said, env.ctx.smart_task.unwrap_or(false)) {
        Some(Word::Stop) if !cancel => return Some(("Stopped", "voice.reply.task_stopped", vec![Effect::Steer(Word::Stop, said.to_string()), answer(ToQuestion::No)])),
        Some(Word::Pause | Word::Resume) => return None,
        _ => {}
    }
    Some(match heard {
        Some(true) if question.press_only => ("Press the button on the card.", "voice.reply.smart_press", Vec::new()),
        Some(true) => ("Going on", "voice.reply.smart_go", vec![answer(ToQuestion::Yes)]),
        Some(false) => ("Cancelled", key::CANCELLED, vec![answer(ToQuestion::No)]),
        None if question.words => ("Noted", "voice.reply.smart_noted", vec![answer(ToQuestion::Words(said.to_string()))]),
        // The change first: the task then knows that the "no" is not its end.
        None => ("Noted", "voice.reply.smart_noted", vec![Effect::Steer(Word::Change, said.to_string()), answer(ToQuestion::No)]),
    })
}

/// T80.8: a question that appeared after the phrase began is not what the phrase answers.
fn asked_before(question: Option<SmartQuestion>, heard_at: Option<std::time::Instant>) -> Option<SmartQuestion> {
    question.filter(|q| heard_at.is_some_and(|at| q.since <= at))
}

/// T80.3: a phrase of several commands of which one is not a plain command of the PC is one task for the big model.
fn for_the_big_model(text: &str, steps: &[String], env: &Env) -> bool {
    env.ctx.smart && (crate::smart::screen_task(text) || steps.is_empty() || steps.iter().any(|step| !matches!(env.table.matches(step), Match::Hit(i) if i.tool != "type_text")))
}

/// T43.1: several commands in one phrase are done one after another.
fn split_and_understand(mut s: State, text: String, now_ms: u64, env: &Env) -> (State, Vec<Effect>) {
    let split = super::chain::split(&text, env.table, env.ctx);
    let whole = match &split {
        super::chain::Split::Steps(steps) => for_the_big_model(&text, steps, env),
        super::chain::Split::TooMany => for_the_big_model(&text, &[], env),
        _ => false,
    };
    if whole {
        s.heard = Some(text.clone());
        s.phase = Phase::Thinking;
        return (s, vec![Effect::AskLlm(text)]);
    }
    match split {
        super::chain::Split::One => understand(s, text, now_ms, env),
        super::chain::Split::Steps(mut steps) => {
            let first = steps.remove(0);
            s.rest = steps;
            s.chain = true;
            s.heard = Some(first.clone());
            let (next, mut effects) = understand(s, first, now_ms, env);
            // T73.20: the consent is taken before the first command of the phrase.
            if next.chain {
                effects.insert(0, Effect::HoldChain);
            }
            (next, effects)
        }
        super::chain::Split::Task => {
            s.heard = Some(text.clone());
            screen_task(s, &text, now_ms, env)
        }
        super::chain::Split::TooMany => finish_key(s, Phase::Failed(msg::TOO_MANY.into()), ReplyKey::plain(key::TOO_MANY)),
    }
}

fn ask_wish(mut s: State, text: String) -> (State, Vec<Effect>) {
    s.phase = Phase::Thinking;
    (s, vec![Effect::AskWish(text)])
}

fn screen_task(s: State, text: &str, now_ms: u64, env: &Env) -> (State, Vec<Effect>) {
    let goal: String = text.chars().take(300).collect();
    resolve(s, &RawCall { tool: "screen_task".into(), args: serde_json::json!({ "goal": goal }) }, now_ms, env, false)
}

/// The words of `text` with their lower-case form without punctuation, and where each begins.
fn words_at(text: &str) -> Vec<(usize, String)> {
    text.split_whitespace()
        .map(|w| (w.as_ptr() as usize - text.as_ptr() as usize, w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()))
        .collect()
}

/// T73.14: the words to type of "type in this window ..." (also after "do it for me:"); `None` for anything else.
fn into_this_window(text: &str) -> Option<String> {
    const PLACES: [&str; 8] = ["в этом окне", "в это окно", "в открытом окне", "в активном окне", "in this window", "into this window", "in the open window", "into the active window"];
    let words = words_at(text);
    let mut at = 0;
    if words.len() > 3 && words[0].1 == "сделай" && words[1].1 == "за" && words[2].1 == "меня" {
        at = 3;
    } else if words.len() > 4 && words[0].1 == "do" && words[1].1 == "it" && words[2].1 == "for" && words[3].1 == "me" {
        at = 4;
    }
    if !["напиши", "напечатай", "введи", "набери", "type", "write"].contains(&words.get(at)?.1.as_str()) {
        return None;
    }
    let place = PLACES.iter().find_map(|place| {
        let n = place.split(' ').count();
        let said = words.get(at + 1..at + 1 + n)?;
        said.iter().map(|w| w.1.as_str()).eq(place.split(' ')).then_some(n)
    })?;
    let from = words.get(at + 1 + place)?.0;
    let rest = text[from..].trim_start_matches(|c: char| !c.is_alphanumeric() && !matches!(c, '«' | '"' | '(')).trim();
    (!rest.is_empty()).then(|| rest.to_string())
}

/// T73.24: the orders to type: the imperative the tables know, and its frequent forms.
const ORDERS: [(&str, [&str; 3]); 4] = [
    ("напечатай", ["напечатай", "напечатайте", "напечатать"]),
    ("напиши", ["напиши", "напишите", "написать"]),
    ("введи", ["введи", "введите", "ввести"]),
    ("набери", ["набери", "наберите", "набрать"]),
];

/// T76.9: the one rule of "cancel" for a waiting question, for the voice and for typed words: the whole phrase is a word
/// of cancel (`Table::is_cancel`), in the language of the speech or of the windows. A phrase that only begins so is an
/// answer: "no, I will not come" is the text of a message.
pub(crate) fn gives_up(table: &Table, ui_lang: &str, text: &str) -> bool {
    let button = |lang: &str| crate::automations::words::say(lang, "common.cancel", &[]).unwrap_or_default();
    let (spoken, shown) = (button(table.lang()), button(ui_lang));
    let buttons = [spoken.as_str(), shown.as_str()];
    table.is_cancel(text, &buttons) || super::matcher::shared_table(ui_lang).is_cancel(text, &buttons)
}

/// T76.10: whether the words stop or end what runs now: a guide or a task on the screen ("stop", "done"), or "show me
/// once". Such a phrase goes its way at once, whatever question waits.
pub(crate) fn stops_what_runs(table: &Table, guide: bool, show: bool, text: &str) -> bool {
    guide && (table.is_halt(text) || table.guide_control(text) == Some("done")) || show && table.is_show_cancel(text)
}

/// T27.5: the control of a guide or of a recording these words are: `next`, `back`, `done`, or `stop` however it is said.
pub(crate) fn guide_word(table: &Table, text: &str) -> Option<&'static str> {
    table.guide_control(text).or_else(|| table.is_halt(text).then_some("stop"))
}

/// T76.9: whether a question of a chat, a folder, a program or a schedule is there now.
fn asked_now(state: &State, ctx: &Context) -> bool {
    ctx.chat_waits || ctx.pick_waits || ctx.schedule_waits || state.offer.as_ref().is_some_and(|o| std::time::Instant::now() < o.until)
}

/// The same, or the request began while one was there.
fn question_waits(state: &State, ctx: &Context) -> bool {
    state.after_question || asked_now(state, ctx)
}

/// Whether these words end the question: a word of cancel, or one that stops what runs (the question goes with it).
fn ends_question(table: &Table, ctx: &Context, text: &str) -> bool {
    // "Done" is said about a step of a guide: it takes a question with it only when it is a word of cancel too.
    let stops = stops_what_runs(table, ctx.guide_running, ctx.show_recording, text) && !(ctx.guide_running && table.guide_control(text) == Some("done"));
    gives_up(table, &ctx.ui_lang, text) || stops
}

/// T73.25: whether event is the user's own end of a question or of a listening for a continuation: Esc, a word of cancel,
/// "thanks". A silence is not one. The cards of "yes or no" are not judged here.
fn says_goodbye(state: &State, event: &Event, table: &Table, ctx: &Context, dictate: bool) -> bool {
    match event {
        Event::GiveUp => true,
        Event::Cancel => state.follow.is_some(),
        Event::Typed { text, .. } => takes_typed(state) && asked_now(state, ctx) && ends_question(table, ctx, text.trim()),
        Event::Transcript(Ok(text)) if !dictate && matches!(state.phase, Phase::Transcribing | Phase::Loading) && state.listen != Some(ListenMode::Draft) => {
            let text = text.trim();
            if question_waits(state, ctx) {
                ends_question(table, ctx, text)
            } else {
                // T77.1: a "stop" of what runs is a command for it, not the end of the conversation.
                state.follow.is_some() && !stops_what_runs(table, ctx.guide_running, ctx.show_recording, text) && (table.is_end(text) || table.answer(text) == Some(false))
            }
        }
        _ => false,
    }
}

/// T73.24: "напиши-ка ..." is "напиши ..." for the tables too, which would take "ка" for a part of the text.
fn without_particle(text: &str) -> Option<String> {
    let words = words_at(text);
    let stem = words.first()?.1.strip_suffix("-ка")?;
    ORDERS.iter().any(|(_, forms)| forms.contains(&stem)).then(|| {
        let rest = words.get(1).map_or("", |w| text[w.0..].trim_end());
        format!("{stem} {rest}")
    })
}

/// T73.25: "набери / введи" with "в гугле", "на ютубе", "в поиске", "в браузере" and the like: a search to make, not
/// words to type.
fn is_search_order(text: &str) -> bool {
    const PLACES: [&str; 14] = ["гугле", "гугл", "google", "яндексе", "яндекс", "yandex", "поиске", "поиск", "ютубе", "ютуб", "youtube", "браузере", "браузер", "browser"];
    let words = words_at(text);
    let asks = words.first().is_some_and(|first| ORDERS.iter().any(|(order, forms)| matches!(*order, "введи" | "набери") && forms.contains(&first.1.as_str())));
    asks && words.windows(2).any(|w| (w[0].1 == "в" || w[0].1 == "на") && PLACES.contains(&w[1].1.as_str()))
}

/// T75.7: what the recognition writes for "напечатай".
const MISHEARD_ORDERS: [&str; 4] = ["напечатая", "напечатаю", "печатай", "печатайте"];

/// Verbs that begin a command which opens something: what follows their "и" or comma may be another order.
const OPENS: [&str; 8] = ["открой", "открыть", "запусти", "запустить", "перейди", "переключись", "open", "launch"];

/// T75.7: the phrase with a misheard "напечатай" put right: at its start, or after "и", "потом" or a comma of a phrase
/// that opens something. `None`: nothing to put right. The words of a message are never touched.
fn heard_order(text: &str) -> Option<String> {
    let words = words_at(text);
    let opens = OPENS.contains(&words.first()?.1.as_str());
    let at = (0..words.len()).find_map(|i| {
        let begins = i == 0 || opens && (["и", "потом", "затем"].contains(&words[i - 1].1.as_str()) || text[..words[i].0].trim_end().ends_with(','));
        if !begins {
            return None;
        }
        if MISHEARD_ORDERS.contains(&words[i].1.as_str()) {
            return Some((i, i));
        }
        let split = words[i].1 == "на" && words.get(i + 1).is_some_and(|next| next.1 == "печатай" || MISHEARD_ORDERS.contains(&next.1.as_str()));
        split.then_some((i, i + 1))
    })?;
    let token = |i: usize| text[words[i].0..].split_whitespace().next().unwrap_or_default();
    let from = words[at.0].0 + token(at.0).find(char::is_alphanumeric).unwrap_or(0);
    let to = words[at.1].0 + token(at.1).trim_end_matches(|c: char| !c.is_alphanumeric()).len();
    Some(format!("{}напечатай{}", &text[..from], &text[to..]))
}

/// T75.7: whether the phrase begins with an order to type: what nothing reads of it is never a search or a program.
fn orders_to_type(text: &str) -> bool {
    let said = heard_order(text);
    let first = words_at(said.as_deref().unwrap_or(text)).into_iter().next();
    first.is_some_and(|first| ORDERS.iter().any(|(_, forms)| forms.contains(&first.1.as_str()))) && !is_search_order(text) && !(super::chats::ON && super::chats::wanted(text))
}

/// Verbs a further command may begin with that the phrase table does not have.
const MORE_ORDERS: [&str; 22] = ["напечатай", "напиши", "введи", "набери", "заведи", "создай", "запиши", "добавь", "отправь", "найди", "сделай", "поставь", "покажи", "проверь", "переведи", "прочитай", "вставь", "нажми", "сохрани", "type", "write", "create"];

/// T75.7: whether the phrase holds a second command after "и", "потом" or a comma, which one call leaves undone.
fn holds_more(text: &str, table: &Table) -> bool {
    if table.is_written(text) || table.holds_connector(text) {
        return false;
    }
    let said = heard_order(text);
    let text = said.as_deref().unwrap_or(text);
    let words = words_at(text);
    (1..words.len()).any(|i| {
        let parted = ["и", "а", "потом", "затем", "and", "then"].contains(&words[i - 1].1.as_str()) || text[..words[i].0].trim_end().ends_with(',');
        parted && (MORE_ORDERS.contains(&words[i].1.as_str()) || table.begins_command(&text[words[i].0..]))
    })
}

/// T73.24: the words of a phrase that begins with an order to type ("напечатай ...", also "напечатать" and
/// "напечатай:"), cut out of it as said. A phrase the tables or a chat read otherwise is not one.
fn typed_as_said(text: &str, table: &Table) -> Option<String> {
    let words = words_at(text);
    let first = words.first()?.1.as_str();
    let (order, _) = ORDERS.iter().find(|(_, forms)| forms.contains(&first))?;
    let mut rest = text[words.get(1)?.0..].trim();
    // A dash or a colon that stands apart belongs to the order, not to the text ("-5" keeps its sign).
    while let Some(after) = rest.strip_prefix(['—', '–', '-', ':', ',']).filter(|after| after.starts_with(char::is_whitespace)) {
        rest = after.trim_start();
    }
    if rest.is_empty() || super::chats::ON && super::chats::wanted(text) {
        return None;
    }
    if is_search_order(text) {
        return None;
    }
    let other = |said: &str| match table.matches(said) {
        Match::Hit(intent) => intent.tool != "type_text",
        Match::Ambiguous(_) => true,
        Match::None => false,
    };
    (!other(text) && !other(&format!("{order} {rest}"))).then(|| rest.to_string())
}

/// T73.24: an order to type is obeyed as said: a question inside the text is a part of it, not a question to answer.
fn type_as_said(s: State, words: &str, now_ms: u64, env: &Env) -> (State, Vec<Effect>) {
    let raw = RawCall { tool: "type_text".into(), args: serde_json::json!({ "text": words }) };
    match validate(&raw, env.ctx) {
        Resolved::Ready(v) => executing(s, &v),
        _ => resolve(s, &raw, now_ms, env, false),
    }
}

/// T73.14: `text` is "do it for me: open X" and "open X" alone is done without the model: then "open X". More than one
/// thing to do ("... and ...") stays a task.
fn single_open(s: &State, text: &str, now_ms: u64, env: &Env) -> Option<String> {
    let Match::Hit(intent) = env.table.matches(text) else { return None };
    if intent.tool != "screen_task" {
        return None;
    }
    // The slot of the table has lost the capitals: the words are cut out of the phrase as said.
    let opens = ["открой", "открыть", "запусти", "open", "launch"];
    let goal = intent.args.get("goal")?.as_str()?.trim_start_matches(|c: char| !c.is_alphanumeric());
    if !opens.contains(&words_at(goal).first()?.1.as_str()) {
        return None;
    }
    let from = words_at(text).into_iter().find(|w| opens.contains(&w.1.as_str()))?.0;
    let goal = text[from..].trim();
    let words = words_at(goal);
    let more = words.iter().any(|w| ["и", "а", "потом", "затем", "после", "and", "then"].contains(&w.1.as_str()));
    let comma = goal.match_indices(',').any(|(i, _)| !["пожалуйста", "please"].contains(&goal[i + 1..].trim().trim_end_matches(['.', '!']).to_lowercase().as_str()));
    if more || comma {
        return None;
    }
    // A folder or a file by its name: the screen helper opens those itself.
    if super::openitem::wanted(goal).is_some() {
        return Some(goal.to_string());
    }
    let (_, effects) = command(s.clone(), goal.to_string(), now_ms, env);
    effects.iter().any(|e| matches!(e, Effect::Execute(ToolCall::OpenApp { .. } | ToolCall::OpenUrl { .. } | ToolCall::RunAction { .. }))).then(|| goal.to_string())
}

/// One command: over an open folder the model first says whether it is a search there, else `command`.
fn understand(s: State, text: String, now_ms: u64, env: &Env) -> (State, Vec<Effect>) {
    if may_search_folder(&text, env) {
        return ask_wish(s, text);
    }
    command(s, text, now_ms, env)
}

/// What the words mean, by the tables, by a name, by sound, or else by the model.
fn command(mut s: State, text: String, now_ms: u64, env: &Env) -> (State, Vec<Effect>) {
    // T73.16: a chat of a messenger goes to its own steps; so does the answer to its question, unless it is a command.
    let chat = super::chats::ON && !env.dictate && (super::chats::wanted(&text) && !text.to_lowercase().starts_with("не ") || env.ctx.chat_waits && !matches!(env.table.matches(&text), Match::Hit(_)));
    if chat {
        let call = ToolCall::ScreenTask { goal: Some(text.clone()), press_only: false, slot: 0 };
        return executing(s, &Validated { call, confirm: false, summary: "Chat".into(), key: None, args: Default::default() });
    }
    // T78.1: timers have rules of their own: any length, a name, how long is left.
    if !env.dictate {
        if let Some(args) = env.table.timer(&text, &env.ctx.timers) {
            return resolve(s, &RawCall { tool: "timer".into(), args }, now_ms, env, false);
        }
    }
    // T67.1c: the tables read a polite request without its polite words: "could you open calculator".
    if !env.dictate && super::safety::asking(&text, env.table) != super::safety::Asking::World && !env.table.negated(&text, &[]) {
        if let Some(Match::Hit(intent)) = super::safety::request_rest(&text, env.table).map(|rest| env.table.matches(&rest)) {
            let raw = RawCall { tool: intent.tool, args: serde_json::Value::Object(intent.args) };
            let chat = super::guard::chat_is_no_program(&raw, &text, env.ctx);
            if let (false, Resolved::Ready(v)) = (chat, validate(&raw, env.ctx)) {
                if super::safety::request_allows(&v.call, &text, env.ctx, false) {
                    return proceed(s, Resolved::Ready(v), now_ms, env, false);
                }
            }
        }
    }
    match env.table.matches(&text) {
        Match::Hit(intent) => {
            // T80: "count it in the calculator" is done there when the smart mode is on, not only answered.
            if intent.tool == "calc" && env.ctx.smart && !env.dictate && env.table.names_calculator(&text) {
                return screen_task(s, &text, now_ms, env);
            }
            // "weather in Paris" is not the weather of the widget: the model searches the web for it (T26.F-6).
            // The same for the time or the date somewhere else (T36.1).
            if intent.tool == "status"
                && matches!(intent.args.get("topic").and_then(|t| t.as_str()), Some("weather" | "time" | "date"))
                && !env.table.is_written(&text)
                && env.table.names_other_place(&text, env.ctx.weather_place.as_deref())
            {
                s.phase = Phase::Thinking;
                return (s, vec![Effect::AskLlm(text)]);
            }
            // T38.1: a removal that speaks of no list is for the model to read.
            if intent.tool == "list_remove" {
                let list = intent.args.get("list").and_then(|l| l.as_str()).unwrap_or_default();
                if !super::guard::list_meant(list, &text, env.ctx) {
                    s.phase = Phase::Thinking;
                    return (s, vec![Effect::AskLlm(text)]);
                }
            }
            // T38.2: an action of the user with this very name is meant, not the built-in command.
            let built_in = matches!(intent.tool.as_str(), "mic" | "window" | "help") || intent.args.get("op").and_then(|v| v.as_str()) == Some("seek");
            // T38.F: a program found only by likeness does not win over an action that has the very name.
            let alike = intent.tool == "open_app" && intent.args.get("name").and_then(|n| n.as_str()).is_some_and(|n| super::tools::find_apps(n, env.ctx).1);
            if let Some(own) = super::guard::named(&text, env.ctx, env.table).filter(|c| (built_in || alike) && c.tool == "run_action") {
                return resolve(s, &own, now_ms, env, false);
            }
            let mut args = intent.args;
            // T70.11: what a written phrase leaves unsaid is filled in here, the model is not needed for it: the screen is
            // asked about in the user's own words, and the "main page" is the first one.
            if intent.tool == "screen_ask" && !args.contains_key("question") {
                args.insert("question".into(), text.clone().into());
            }
            if intent.tool == "go_page" && !args.contains_key("name") {
                if let Some(page) = env.ctx.pages.first() {
                    args.insert("name".into(), page.name.clone().into());
                }
            }
            let raw = RawCall { tool: intent.tool, args: serde_json::Value::Object(args) };
            // T73.25: "введи {text}" of the tables would type "в поиске ..." as it is: the model reads a search.
            if raw.tool == "type_text" && is_search_order(&text) {
                s.phase = Phase::Thinking;
                return (s, vec![Effect::AskLlm(text)]);
            }
            // A template can swallow a phrase meant for another tool ("open main page" is no program): the
            // model gets the phrase before it is given up on. Not T44.2: why nothing can be saved is the answer.
            if matches!(validate(&raw, env.ctx), Resolved::Reject(why) if super::savebutton::reason_key(&why).is_none()) {
                // T35.10: "open <name>" may name an action of the user and no program.
                if let Some(raw) = super::guard::named(&text, env.ctx, env.table) {
                    return resolve(s, &raw, now_ms, env, false);
                }
                if !cfg!(test) {
                    // The reason can quote the user's words: only the tool is written down.
                    super::mic::log_line(&format!("table hit {} but refused (apps known: {})", raw.tool, env.ctx.apps.len()));
                }
                s.phase = Phase::Thinking;
                return (s, vec![Effect::AskLlm(text)]);
            }
            resolve(s, &raw, now_ms, env, false)
        }
        Match::Ambiguous(list) => {
            let names: Vec<String> = list.iter().take(3).map(describe).collect();
            let shown = names.join(" / ");
            finish_key(s, Phase::Done(format!("Which one: {}?", names.join(" or "))), ReplyKey::with(key::WHICH, "options", &shown))
        }
        Match::None => {
            // T35.10: the name of an action or of a button needs no model.
            if let Some(raw) = super::guard::named(&text, env.ctx, env.table) {
                return resolve(s, &raw, now_ms, env, false);
            }
            if let Some((raw, resolved)) = repaired(&text, env) {
                // T68.3: "не делай тише" sounds like "сделай тише": this way past `resolve` holds a negation too.
                if negated(&s, &raw, env) {
                    return finish_key(s, Phase::Done(msg::WONT.into()), ReplyKey::plain(key::WONT));
                }
                if !cfg!(test) {
                    super::mic::log_line(&format!("command heard by sound: {}", raw.tool));
                }
                return offering(s, &raw, resolved, now_ms, env, false);
            }
            // T38.1: the words tell the command; only one that can be done as it is, else the model reads it.
            if let Some(intent) = env.table.cue(&text) {
                let raw = RawCall { tool: intent.tool, args: serde_json::Value::Object(intent.args) };
                let elsewhere = raw.tool == "status" && env.table.names_other_place(&text, env.ctx.weather_place.as_deref());
                if !elsewhere && matches!(validate(&raw, env.ctx), Resolved::Ready(_)) {
                    return resolve(s, &raw, now_ms, env, false);
                }
            }
            s.phase = Phase::Thinking;
            (s, vec![Effect::AskLlm(text)])
        }
    }
}

fn type_unclear(s: State) -> (State, Vec<Effect>) {
    finish_key(s, Phase::Failed("I did not get what to type".into()), ReplyKey::plain("voice.reply.type_unclear"))
}

/// The state machine. Events that make no sense in the current phase change nothing.
pub fn step(state: &State, event: Event, now_ms: u64, env: &Env) -> (State, Vec<Effect>) {
    // T73.20: a "yes" answers the question that stood on the screen when it was said. Said to another one, or recognised
    // when no question waits any more, it answers nothing.
    let event = match event {
        Event::Spoken { ask, text } => {
            if !matches!(state.phase, Phase::Confirming { .. }) {
                return (state.clone(), Vec::new());
            }
            let call = match &state.phase {
                Phase::Confirming { call, .. } => call.key,
                _ => None,
            };
            let other = ask != state.ask && text.as_ref().is_ok_and(|said| card_answer(call, env, said) == Some(true));
            Event::Transcript(if other { Ok(String::new()) } else { text })
        }
        event => event,
    };
    // T75.7: how a task ended, or what it asks, is never lost while a request is in progress: it waits for its end.
    // T76.5: several wait, and each comes in its turn - a later one does not go in front of those that wait.
    if matches!(event, Event::Announce { .. } | Event::Propose { .. } | Event::Finished { .. }) && (!free_for_a_task(state) || !state.held.is_empty()) {
        let mut held = state.held.clone();
        held.push(event);
        held.drain(..held.len().saturating_sub(HELD_MAX));
        return (State { held, ..state.clone() }, Vec::new());
    }
    // The answer of that request has been on show: what waited comes now, instead of the next listening.
    if !state.held.is_empty() && matches!(state.phase, Phase::Done(_) | Phase::Failed(_)) && matches!(event, Event::FollowUp { .. } | Event::Reset) {
        return give(state, now_ms, env, Vec::new());
    }
    let succeeded = state.phase == Phase::Executing && matches!(event, Event::Executed(Ok(_)));
    let (mut next, mut effects) = advance(state, event, now_ms, env);
    // T44.2: what was carried out is what "save this as a button" saves, once the whole request is done. A result
    // that asks a question first ("search the web?") is not done.
    if let (true, Some(call), false) = (succeeded, &state.doing, matches!(next.phase, Phase::Confirming { .. } | Phase::Failed(_))) {
        let mut done = state.done.clone();
        done.push(call.clone());
        if next.phase == Phase::Executing {
            next.done = done;
        } else if let Some(said) = state.said.clone().filter(|_| !done.iter().any(|c| matches!(c, ToolCall::SaveButton { .. }))) {
            effects.push(Effect::Remember(super::savebutton::Saved { calls: done, said }));
        }
    }
    next.held = state.held.clone();
    // The request ended with nothing to show (silence, "cancel"): what waited comes at once.
    if next.phase == Phase::Idle && !next.held.is_empty() {
        return give(&next, now_ms, env, effects);
    }
    (next, effects)
}

/// T76.8: whether typed words (or a button of a question) are taken now: between requests, and while the microphone only
/// waits for a continuation, which they end. While a phrase is recognised, read or done the answer is "busy".
pub(crate) fn takes_typed(state: &State) -> bool {
    matches!(state.phase, Phase::Idle | Phase::Done(_) | Phase::Failed(_)) || state.phase == Phase::Listening && state.follow.is_some()
}

/// T78.4: the island shows something else than the question whose buttons wait: how another task ended.
fn shows_another(state: &State) -> bool {
    state.offer.as_ref().is_some_and(|o| state.id.as_deref().is_some_and(|id| id != o.on && id != o.card))
}

/// T75.7: whether the island can tell how a task ended: nothing is in progress, or a continuation nobody has begun.
fn free_for_a_task(state: &State) -> bool {
    matches!(state.phase, Phase::Idle | Phase::Done(_) | Phase::Failed(_)) || state.phase == Phase::Listening && state.follow.as_ref().is_some_and(|f| !f.speaking)
}

/// T76.5: the most results and questions of tasks that wait for their turn; with one more, the oldest goes.
const HELD_MAX: usize = 5;

/// Tells what waited (`State::held`), the oldest first, after `effects` of the step that freed the island.
fn give(state: &State, now_ms: u64, env: &Env, mut effects: Vec<Effect>) -> (State, Vec<Effect>) {
    let mut from = state.clone();
    // What leaves nothing on show makes way for the next one at once.
    while !from.held.is_empty() {
        let mut rest = std::mem::take(&mut from.held);
        let first = rest.remove(0);
        let (mut next, more) = advance(&from, first, now_ms, env);
        effects.extend(more);
        next.held = rest;
        if next.phase != Phase::Idle {
            return (next, effects);
        }
        from = next;
    }
    (from, effects)
}

/// Whether the whole phrase is a word for the next or the previous one.
fn names_a_track(table: &Table, text: &str) -> bool {
    matches!(table.guide_control(text), Some("next" | "back"))
}

/// T76.6: `transition` with the question that has buttons: it lives until it is answered (by voice, by text or by a
/// button), another request begins, it is given up, a "yes" is asked for, or its time is over.
fn advance(state: &State, event: Event, now_ms: u64, env: &Env) -> (State, Vec<Effect>) {
    // These two say themselves what becomes of it.
    let own = matches!(event, Event::Choose { .. } | Event::OfferOver { .. });
    let begins = matches!(event, Event::Start { .. } | Event::StartListen { .. } | Event::Typed { .. });
    let heard = matches!(event, Event::Transcript(Ok(_)));
    let given_up = matches!(event, Event::Cancel) || says_goodbye(state, &event, env.table, env.ctx, env.dictate);
    // T77.2: "next" or "back" said without the name while a chat or a schedule asks: the player moves, the question stays.
    let beside = state.follow.is_some() && (env.ctx.chat_waits || env.ctx.schedule_waits) && matches!(&event, Event::Transcript(Ok(text)) if names_a_track(env.table, text.trim()));
    let (mut next, effects) = transition(state, event, now_ms, env);
    let steered = beside && effects.iter().any(|e| matches!(e, Effect::Execute(ToolCall::Media(_))));
    if begins && next.id != state.id {
        next.after_question |= state.offer.as_ref().is_some_and(|o| std::time::Instant::now() < o.until);
    }
    let Some(old) = state.offer.as_ref().filter(|_| !own) else { return (next, effects) };
    if next.offer.as_ref().is_some_and(|new| new.choices.ask != old.choices.ask) {
        return (next, effects);
    }
    let over = given_up
        || begins && next.id != state.id
        || heard && !steered && next.phase != Phase::Idle
        || matches!(next.phase, Phase::Confirming { .. })
        || std::time::Instant::now() >= old.until;
    next.offer = (!over).then(|| {
        let mut kept = old.clone();
        // The listening for a continuation shows it under its own number.
        if next.follow.is_some() && state.id.as_deref() == Some(kept.on.as_str()) {
            kept.on = next.id.clone().unwrap_or_default();
        }
        kept
    });
    (next, effects)
}

/// T76.6: a button does what the spoken answer would do, with the same checks.
fn choose(state: &State, id: String, ask: &str, index: usize, said: String, now_ms: u64, env: &Env) -> (State, Vec<Effect>) {
    let Some(offer) = state.offer.as_ref().filter(|o| takes_typed(state) && o.takes(ask, index)) else { return (state.clone(), Vec::new()) };
    let from = |heard: Option<String>, said: Option<String>| State { phase: Phase::Transcribing, id: Some(id.clone()), source: Some(Source::Pc), heard, said, ..State::idle() };
    let answer = |call: ToolCall| executing(from(Some(said.clone()), Some(said.clone())), &Validated { call, confirm: false, summary: "Answer".into(), key: None, args: Default::default() });
    let (next, mut effects) = match &offer.pick {
        Pick::Program { raw, names, heard, said: phrase, from_model } => {
            let mut raw = raw.clone();
            raw.args["name"] = names[index].clone().into();
            // The very program of the button, however many others are called alike.
            let mut only = env.ctx.clone();
            only.apps.retain(|a| a.name == names[index]);
            resolve(from(heard.clone(), phrase.clone()), &raw, now_ms, &Env { ctx: &only, ..*env }, *from_model)
        }
        Pick::Screen(names) => answer(ToolCall::ScreenTask { goal: Some(names[index].clone()), press_only: false, slot: 0 }),
        Pick::Timer { op, ids, .. } => answer(ToolCall::Timers(op.of(&ids[index]))),
        // The words the question of the reminder reads.
        Pick::Half => answer(ToolCall::Schedules(Talk::Answer(["утром", "вечером"][index].into()))),
        // T78.20: a press says so: "9:00" on a button is not the "9:00" that is said.
        Pick::Schedule(names) => answer(ToolCall::Schedules(Talk::Button(names[index].clone()))),
        // "Download" begins the download at once and shows where it goes on; "Not now" only takes the question away.
        Pick::Download => (State::idle(), if index == 0 { vec![Effect::DownloadSmart, Effect::OpenSettings("voice")] } else { Vec::new() }),
        Pick::Language { codes, text } => answer(ToolCall::TextTransform { op: super::textops::Op::Translate, lang: Some(codes[index].clone()), text: text.clone() }),
    };
    if state.phase == Phase::Listening {
        effects.insert(0, Effect::StopCapture);
    }
    (next, effects)
}

fn transition(state: &State, event: Event, now_ms: u64, env: &Env) -> (State, Vec<Effect>) {
    let s = state.clone();
    match (&state.phase, event) {
        (_, Event::Choose { id, ask, index, said }) => choose(state, id, &ask, index, said, now_ms, env),
        (_, Event::OfferOver { ask }) => {
            let mut s = s;
            s.offer = s.offer.filter(|o| o.choices.ask != ask);
            (s, Vec::new())
        }
        (Phase::Idle | Phase::Done(_) | Phase::Failed(_), Event::Start { id, source }) => {
            let effects = if source == Source::Pc { vec![Effect::StartCapture] } else { Vec::new() };
            (State { phase: Phase::Listening, id: Some(id), source: Some(source), activity: env.dictate.then_some("dictate"), ..State::idle() }, effects)
        }
        // T72.7: the orb of the field of the Talk screen.
        (Phase::Idle | Phase::Done(_) | Phase::Failed(_), Event::StartListen { id, mode }) => {
            (State { phase: Phase::Listening, id: Some(id), source: Some(Source::Pc), listen: Some(mode), ..State::idle() }, vec![Effect::StartCapture])
        }
        // A `draft` that heard nothing still ends: the window waits for its words.
        (Phase::Listening, Event::NoSpeech | Event::NoAudio | Event::TooShort) if state.listen == Some(ListenMode::Draft) => {
            (State::idle(), vec![Effect::StopCapture, Effect::Draft { id: s.id.clone().unwrap_or_default(), text: String::new() }])
        }
        // T43.2: the answer stays on show and the microphone opens again.
        (Phase::Done(reply) | Phase::Failed(reply), Event::FollowUp { id, window_ms }) if state.source == Some(Source::Pc) => {
            // 0.81.0: the list of "what uses the memory" is long and stale by now: the microphone opens on a clean island.
            let follow = match s.doing {
                Some(ToolCall::MemoryTop) => Follow { window_ms, speaking: false, reply: String::new(), reply_key: None, actions: false },
                _ => Follow { window_ms, speaking: false, reply: reply.clone(), reply_key: s.reply_key.clone(), actions: s.actions },
            };
            (State { phase: Phase::Listening, id: Some(id), source: Some(Source::Pc), follow: Some(follow), ..State::idle() }, vec![Effect::StartCapture])
        }
        // The voice key or the wake word while a continuation is waited for: a new request. (After the memory list the
        // island is already clean here.)
        (Phase::Listening, Event::Start { id, source }) if state.follow.as_ref().is_some_and(|f| !f.speaking) => {
            let mut effects = vec![Effect::StopCapture];
            effects.extend((source == Source::Pc).then_some(Effect::StartCapture));
            (State { phase: Phase::Listening, id: Some(id), source: Some(source), activity: env.dictate.then_some("dictate"), ..State::idle() }, effects)
        }
        // T68.3. A continuation and a dictation keep what they have: there the name is part of the words.
        (Phase::Listening, Event::NameAgain) if state.follow.is_none() && state.source == Some(Source::Pc) && !env.dictate => (s, vec![Effect::StopCapture, Effect::StartCapture]),
        (Phase::Listening, Event::SpeechStarted) => {
            let mut s = s;
            let mut effects = Vec::new();
            if let Some(f) = &mut s.follow {
                // T43.F: only now are the other sounds turned down.
                effects.extend((!f.speaking).then_some(Effect::SpeechHeard));
                f.speaking = true;
            }
            (s, effects)
        }
        (Phase::Listening, Event::FollowEnd) if state.follow.as_ref().is_some_and(|f| !f.speaking) => {
            let f = state.follow.clone().expect("checked above");
            let answer = State { phase: Phase::Done(f.reply), id: s.id.clone(), source: s.source, reply_key: f.reply_key, actions: f.actions, no_follow: true, ..State::idle() };
            (answer, vec![Effect::StopCapture])
        }
        // Silence after an answer (or a microphone that failed then) ends the conversation without a word.
        (Phase::Listening, Event::NoSpeech | Event::CaptureFailed(_)) if state.follow.is_some() => (State::idle(), vec![Effect::StopCapture]),
        // M30: a button of the island asks for something that needs a "yes" (closing a program).
        (Phase::Idle | Phase::Done(_) | Phase::Failed(_), Event::Propose { id, call }) => {
            let s = State { id: Some(id), source: Some(Source::Pc), ..State::idle() };
            confirming(s, call, now_ms, env)
        }
        (Phase::Idle, Event::Cancel) => (s, Vec::new()),
        // T71.3s: the typed words are what the recognition would have heard, with no microphone.
        (Phase::Idle | Phase::Done(_) | Phase::Failed(_), Event::Typed { id, text }) => {
            // T76.10: the note of a question lasts one request: only buttons that are still there make it.
            let after_question = state.offer.is_some();
            // T78.1, T79.1: "which timer?" and "into which language?" are kept only here, so the typed answer needs it.
            let offer = state.offer.clone().filter(|o| matches!(o.pick, Pick::Timer { .. } | Pick::Language { .. }));
            let typed = State { phase: Phase::Transcribing, id: Some(id), source: Some(Source::Pc), offer, after_question, ..State::idle() };
            advance(&typed, Event::Transcript(Ok(text)), now_ms, env)
        }
        // T76.8: typed words end the listening for a continuation and are its answer, or a new request.
        (Phase::Listening, event @ Event::Typed { .. }) if state.follow.is_some() => {
            let from = State { offer: state.offer.clone(), ..State::idle() };
            let (next, mut effects) = advance(&from, event, now_ms, env);
            effects.insert(0, Effect::StopCapture);
            (next, effects)
        }
        // T75.7: a continuation nobody has begun gives way to the end of a task and to its question.
        (Phase::Listening, event @ (Event::Announce { .. } | Event::Propose { .. } | Event::Finished { .. })) if free_for_a_task(state) => {
            let (next, mut effects) = advance(&State::idle(), event, now_ms, env);
            effects.insert(0, Effect::StopCapture);
            (next, effects)
        }
        // T78.10: it ends as a request that ran to this moment would.
        (Phase::Idle | Phase::Done(_) | Phase::Failed(_), Event::Finished { id, call, result }) => {
            let from = State { phase: Phase::Executing, id: Some(id), source: Some(Source::Pc), doing: Some(call), offer: s.offer.clone(), ..State::idle() };
            transition(&from, Event::Executed(result), now_ms, env)
        }
        // M72: a task in the background says how it ended.
        (Phase::Idle | Phase::Done(_) | Phase::Failed(_), Event::Announce { id, text, key, offer }) => {
            // Buttons that came with another question stay until this one brings its own.
            let offer = offer.or_else(|| s.offer.clone());
            finish_key(State { id: Some(id), source: Some(Source::Pc), offer, ..State::idle() }, Phase::Done(text), key)
        }
        (Phase::Listening, Event::CaptureFailed(e)) => {
            tracing::warn!("voice microphone: {e}");
            if !cfg!(test) {
                super::mic::log_line(&format!("capture failed: {e}"));
                super::mic::ring_dump("capture failed");
            }
            let (mut next, _) = finish_key(s, Phase::Failed(msg::MIC_UNAVAILABLE.into()), ReplyKey::plain(key::MIC_UNAVAILABLE));
            next.heard = None;
            (next, vec![Effect::StopCapture])
        }
        // T67.3b: a click or a cough, not a phrase: nothing is recognised and nothing is said.
        (Phase::Listening, Event::TooShort) => (State::idle(), vec![Effect::StopCapture]),
        (Phase::Listening, Event::NoAudio) => {
            let (mut next, _) = finish_key(s, Phase::Failed(msg::NO_AUDIO.into()), ReplyKey::plain(key::NO_AUDIO));
            next.heard = None;
            (next, vec![Effect::StopCapture])
        }
        (Phase::Listening, Event::NoSpeech) => {
            if !cfg!(test) {
                super::mic::ring_dump("no speech");
            }
            let (mut next, _) = finish_key(s, Phase::Failed(msg::NO_SPEECH.into()), ReplyKey::plain(key::NO_SPEECH));
            next.heard = None;
            (next, vec![Effect::StopCapture])
        }
        (Phase::Listening | Phase::Transcribing | Phase::Loading | Phase::Thinking, Event::Watchdog) => {
            let (mut next, _) = finish_key(s, Phase::Failed(msg::WRONG.into()), ReplyKey::plain(key::WRONG));
            next.heard = None;
            (next, vec![Effect::StopCapture])
        }
        (_, Event::Cancel) => (State::idle(), vec![Effect::StopCapture]),
        // T76.9: only what is on show for the question goes; a request in progress goes on.
        // T78.4: "cancel" on the card of a question closes that question only: another result on the island stays.
        (_, Event::GiveUp) if shows_another(state) => (s, Vec::new()),
        (Phase::Listening, Event::GiveUp) if state.follow.is_some() => (State::idle(), vec![Effect::StopCapture]),
        (Phase::Done(_) | Phase::Failed(_), Event::GiveUp) => (State::idle(), Vec::new()),
        (Phase::Done(_) | Phase::Failed(_), Event::Reset) => (State::idle(), Vec::new()),
        (Phase::Listening, Event::AudioEnd) => {
            let mut s = s;
            s.phase = Phase::Transcribing;
            (s, vec![Effect::StopCapture, Effect::Transcribe])
        }
        (Phase::Transcribing | Phase::Thinking, Event::ModelLoading) => finish(s, Phase::Loading),
        (Phase::Executing, Event::ModelLoading) => (State { model_wait: true, ..s }, Vec::new()),
        (Phase::Executing, Event::ModelReady) => (State { model_wait: false, ..s }, Vec::new()),
        // T35.6: the model is there: the request waits for its answer with the usual limit again.
        (Phase::Loading, Event::ModelReady) => finish(s, Phase::Thinking),
        // T48.3b: the text after the wake word did not begin with the name: nothing happens, without a word.
        (Phase::Transcribing | Phase::Loading, Event::Transcript(Err(e))) if e == WAKE_REJECTED => (State::idle(), Vec::new()),
        (Phase::Transcribing | Phase::Loading, Event::Transcript(Err(e))) => match executor_key(&e) {
            Some(k) => finish_key(s, Phase::Failed(e), ReplyKey::plain(k)),
            None => finish(s, Phase::Failed(e)),
        },
        // T72.7: a `draft` is only the words: nothing is understood, nothing is done.
        (Phase::Transcribing | Phase::Loading, Event::Transcript(Ok(text))) if state.listen == Some(ListenMode::Draft) => {
            let text: String = text.trim().chars().take(DRAFT_MAX).collect();
            (State::idle(), vec![Effect::Draft { id: s.id.clone().unwrap_or_default(), text }])
        }
        (Phase::Transcribing | Phase::Loading, Event::Transcript(Ok(text))) => {
            let text = text.trim().to_string();
            // T76.9: a word of cancel while a question waits: nothing is typed, searched or asked again.
            // T76.10: unless it stops what runs: then it does that, and the question goes with it.
            if !env.dictate && question_waits(&s, env.ctx) && gives_up(env.table, &env.ctx.ui_lang, &text) && !stops_what_runs(env.table, env.ctx.guide_running, env.ctx.show_recording, &text) {
                return (State::idle(), Vec::new());
            }
            // T80.8: while the smart task waits on a question, the words are about it.
            if let Some((reply, reply_key, effects)) = (!question_waits(&s, env.ctx)).then(|| about_its_question(&text, env)).flatten() {
                let mut s = s;
                s.heard = Some(text.clone());
                let (next, mut out) = finish_key(s, Phase::Done(reply.into()), ReplyKey::plain(reply_key));
                out.extend(effects);
                return (next, out);
            }
            // T80.4: a word about the smart task that runs changes it, without beginning anew.
            if let Some((word, said)) = about_the_task(&text, env) {
                let (reply, reply_key) = match word {
                    Word::Pause => ("I will wait. Say “continue”.", "voice.reply.smart_wait"),
                    Word::Resume => ("Going on", "voice.reply.smart_go"),
                    Word::Change => ("Noted", "voice.reply.smart_noted"),
                    Word::Stop => ("Stopped", "voice.reply.task_stopped"),
                };
                let mut s = s;
                s.heard = Some(text.clone());
                let (next, mut effects) = finish_key(s, Phase::Done(reply.into()), ReplyKey::plain(reply_key));
                effects.push(Effect::Steer(word, said));
                return (next, effects);
            }
            // T43.2: nothing but noise, or "thanks", "that is all", "stop" ends the conversation.
            // T77.1: but while something runs, "stop" stops it first.
            let stops = stops_what_runs(env.table, env.ctx.guide_running, env.ctx.show_recording, &text);
            if s.follow.is_some() && (text.is_empty() || !env.dictate && !stops && env.table.is_end(&text)) {
                return (State::idle(), Vec::new());
            }
            if text.is_empty() {
                return finish_key(s, Phase::Failed(msg::DIDNT_CATCH.into()), ReplyKey::plain(key::DIDNT_CATCH));
            }
            // T67.3b: what the recognition invents on silence is nobody's phrase: no answer, no model.
            if !env.dictate && (super::hallucination::is_invented(&text) || s.follow.is_some() && super::hallucination::is_invented_in_follow_up(&text)) {
                return (State::idle(), Vec::new());
            }
            let mut s = s;
            s.heard = Some(text.clone());
            s.said = Some(text.clone());
            // T78.10: while a recipe is remembered nothing else is done, typed or asked.
            if env.ctx.guide_recording && !matches!(guide_word(env.table, &text), Some("done" | "stop")) {
                s.no_follow = true;
                return finish_key(s, Phase::Done(RECORDING_FIRST.into()), ReplyKey::plain("voice.reply.recording_first"));
            }
            if env.dictate && !env.ctx.guide_recording {
                // Long text goes through the clipboard (a call of the model could never name this: it is not in the white list).
                if let super::dictation::Insert::Paste(text) = super::dictation::insert_plan(&text) {
                    s.phase = Phase::Executing;
                    return (s, vec![Effect::Execute(ToolCall::PasteText { text })]);
                }
                let args = serde_json::json!({ "text": text });
                return resolve(s, &RawCall { tool: "type_text".into(), args }, now_ms, env, false);
            }
            // T29.8: "stop" said over a spoken answer: the answer is silent already, nothing else is stopped.
            // T77.7: with nothing running the words added for a task mean what they did.
            if env.ctx.speech_interrupted && !env.ctx.guide_running && env.table.guide_control(&text) == Some("stop") && !env.table.is_task_only(&text) {
                return finish_key(s, Phase::Done(msg::DONE.into()), ReplyKey::plain(key::DONE));
            }
            // M63: while "show me once" records, "remember as ..." and "cancel" end it, before anything else.
            if env.ctx.show_recording {
                let args = match env.table.show_save_name(&text) {
                    Some(name) => Some(serde_json::json!({ "op": "save", "name": name })),
                    None => env.table.is_show_cancel(&text).then(|| serde_json::json!({ "op": "cancel" })),
                };
                if let Some(args) = args {
                    return resolve(s, &RawCall { tool: "show".into(), args }, now_ms, env, false);
                }
            }
            // During a guide the words "next", "back", "stop", "done" are its controls, before anything else (T27.5).
            if env.ctx.guide_running {
                if let Some(kind) = guide_word(env.table, &text) {
                    let raw = RawCall { tool: "guide_control".into(), args: serde_json::json!({ "kind": kind }) };
                    return resolve(s, &raw, now_ms, env, false);
                }
            }
            // T78.1: the answer to "which timer?".
            if let Some(call) = (!env.dictate).then(|| timer_answer(&s, &text, env)).flatten() {
                s.offer = None;
                return executing(s, &Validated { call, confirm: false, summary: "Answer".into(), key: None, args: Default::default() });
            }
            // T79.1 p. 4: the answer to "into which language?".
            if let Some(call) = (!env.dictate).then(|| language_answer(&s, &text, env)).flatten() {
                s.offer = None;
                return executing(s, &Validated { call, confirm: false, summary: "Answer".into(), key: None, args: Default::default() });
            }
            // T43.4: "hide" said alone while the words of a song are open folds them; otherwise it means what it did.
            if env.ctx.lyrics_open && env.table.is_fold(&text) {
                let fold = Validated { call: ToolCall::LyricsFold, confirm: false, summary: "Hide the lyrics".into(), key: None, args: Default::default() };
                return executing(s, &fold);
            }
            // T76.10: words of agreement without the name answer no question: somebody else's "yes, fine" would type a
            // message, and the next "yes" send it. With the name, or typed, they are an answer.
            if s.follow.is_some() && !env.dictate && question_waits(&s, env.ctx) && env.table.is_agreement(&text) && super::namecheck::strip(&text, env.table.wake_forms()).is_none() {
                return (State::idle(), Vec::new());
            }
            // T70.14: without the name, one word in the follow-up window only steers; it never reaches the model.
            // But the one word that answers what was just asked ("вечером", "второй") is heard, unless it is a command.
            // T77.2: "next" and "back" are never that word: they steer what plays, as in 0.97.0.
            let answers = (env.ctx.schedule_waits || env.ctx.chat_waits) && !matches!(env.table.matches(&text), Match::Hit(_)) && !names_a_track(env.table, &text);
            // T77.7: "next step" and the words of ja and zh are not "one word" by their shape; they steer all the same.
            if s.follow.is_some() && !env.dictate && !answers && (super::safety::one_word(&text, env.table) || names_a_track(env.table, &text)) {
                // "Next" and "back" are controls of a guide; with none running they steer what plays.
                let track = match env.table.guide_control(&text) {
                    Some("next") => Some("next"),
                    Some("back") => Some("prev"),
                    _ => None,
                };
                if let Some(op) = track {
                    return resolve(s, &RawCall { tool: "media".into(), args: serde_json::json!({ "op": op }) }, now_ms, env, false);
                }
                if !steers(&text, env) {
                    if !cfg!(test) {
                        super::mic::log_line("one word in the follow-up window is no control command: dropped");
                    }
                    return (State::idle(), Vec::new());
                }
            }
            // T75.8: "напечатаю ..." without the name is someone saying what they will do, not the order "напечатай".
            if s.follow.is_some() && !env.dictate && words_at(&text).first().is_some_and(|w| w.1 == "напечатаю") {
                if !cfg!(test) {
                    super::mic::log_line("'I will type' in the follow-up window is no command: dropped");
                }
                return (State::idle(), Vec::new());
            }
            let text = (!env.dictate).then(|| heard_order(&text)).flatten().unwrap_or(text);
            let text = without_particle(&text).unwrap_or(text);
            // T80: with the smart mode on, an order to type that speaks of the window or of a field ("write in this window
            // two lines about winter") is a request to the big model, whole: else the words are typed as they are.
            if !env.dictate && env.ctx.smart && !env.ctx.chat_waits && crate::smart::screen_task(&text) && (into_this_window(&text).is_some() || typed_as_said(&text, env.table).is_some()) {
                s.heard = Some(text.clone());
                return screen_task(s, &text, now_ms, env);
            }
            // T73.14: "type in this window ..." is typing into the active window, not something about a folder.
            if let Some(words) = (!env.dictate).then(|| into_this_window(&text)).flatten() {
                s.heard = Some(words.clone());
                return type_as_said(s, &words, now_ms, env);
            }
            // T73.24: an order to type is not read by the model, which leaves the order itself in the text.
            if let Some(words) = (!env.dictate && !env.ctx.chat_waits).then(|| typed_as_said(&text, env.table)).flatten() {
                return type_as_said(s, &words, now_ms, env);
            }
            // T73.14: "do it for me: open X" with one thing to open is "open X" and goes its way, with no model.
            let text = match (!env.dictate).then(|| single_open(&s, &text, now_ms, env)).flatten() {
                Some(open) => {
                    s.heard = Some(open.clone());
                    open
                }
                None => text,
            };
            // T75.3: "every morning at 9 ..." is one schedule, not commands of now: before the chain and the tasks.
            let phone = s.source == Some(Source::Phone);
            // T75.6: what the rules do not read is an ordinary question on the phone, not a refusal.
            let about = (!env.dictate && !env.ctx.chat_waits).then(|| about_schedules(&text, env)).flatten().filter(|talk| !(phone && matches!(talk, Talk::Model(_))));
            if let Some(talk) = about {
                s.heard = Some(text.clone());
                // T76.3: the phone sets reminders, so it answers their question too.
                let answers = env.ctx.reminder_asks && matches!(talk, Talk::Answer(_));
                if phone && talk != Talk::List && !answers {
                    return finish_key(s, Phase::Done("Schedules are set up on the PC only.".into()), ReplyKey::plain("sched.say_pc_only"));
                }
                return executing(s, &Validated { call: ToolCall::Schedules(talk), confirm: false, summary: "Schedule".into(), key: None, args: Default::default() });
            }
            // T72.12: a task over the screen or the files goes to the screen helper before the model of commands,
            // which would take it for an ordinary command ("open Windows settings").
            if !env.dictate && super::screentask::is_task_phrase(&text) {
                s.heard = Some(text.clone());
                // T73.4: what to look for in the open folder is understood, not cut out of the words.
                if env.ctx.folder_front && super::screentask::finds(&text) && super::screentask::folder_of(&text).is_none() {
                    return ask_wish(s, text);
                }
                return screen_task(s, &text, now_ms, env);
            }
            split_and_understand(s, text, now_ms, env)
        }
        (Phase::Thinking | Phase::Loading, Event::Wished(wish)) => {
            use super::screensearch::Wish;
            let text = s.heard.clone().unwrap_or_default();
            if matches!(wish, Some(Wish::Files(_) | Wish::Web(_))) && env.table.negated(&text, &[]) {
                return finish_key(s, Phase::Done(msg::WONT.into()), ReplyKey::plain(key::WONT));
            }
            match wish {
                Some(Wish::Files(mut search)) => {
                    // A literal filename from the request takes precedence over plural stemming.
                    if search.kind.is_none() && text.to_lowercase().contains(&search.said.to_lowercase())
                        && search.said.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '_' | '-' | ' '))
                    {
                        search.typed = search.said.clone();
                    }
                    let summary = format!("Find {} in the folder", search.said);
                    executing(s, &Validated { call: ToolCall::FolderSearch(search), confirm: false, summary, key: None, args: Default::default() })
                }
                Some(Wish::Web(query)) => resolve(s, &RawCall { tool: "web_search".into(), args: serde_json::json!({ "query": query, "site": "web" }) }, now_ms, env, true),
                // A missing classifier result must never leak a possible local filename to the web.
                None => finish_key(s, Phase::Failed(msg::DIDNT_GET.into()), ReplyKey::plain(key::DIDNT_GET)),
                Some(Wish::Other) if super::screentask::is_task_phrase(&text) => screen_task(s, &text, now_ms, env),
                Some(Wish::Other) => command(s, text, now_ms, env),
            }
        }
        (Phase::Thinking | Phase::Loading | Phase::Transcribing, Event::LlmAnswer(answer)) => match answer {
            // T75.7: an order to type that nothing reads.
            None if s.heard.as_deref().is_some_and(orders_to_type) => type_unclear(s),
            None => no_answer(s, env, msg::DIDNT_GET, now_ms),
            // The model may remember something only when the user asked for it in so many words (13.6).
            Some((raw, _)) if raw.tool == "memory_add" && !s.heard.as_deref().is_some_and(super::memory::asks_to_remember) => {
                finish_key(s, Phase::Failed(msg::DIDNT_GET.into()), ReplyKey::plain(key::DIDNT_GET))
            }
            Some((raw, say)) => {
                let mut s = s;
                s.say = say.filter(|t| !t.trim().is_empty());
                // T75.7: what was to be typed is not searched for, told as the weather or started as a program.
                const NOT_TYPING: [&str; 10] = ["web_search", "find_on_screen", "status", "open_app", "switch_app", "close_app", "open_url", "run_action", "youtube_play", "media"];
                if NOT_TYPING.contains(&raw.tool.as_str()) && s.heard.as_deref().is_some_and(orders_to_type) {
                    return type_unclear(s);
                }
                // T30.7: the rules the model does not always keep.
                let raw = match s.heard.as_deref() {
                    Some(heard) => super::llm::adjust(raw, heard, env.table, env.ctx, &env.ctx.lang),
                    None => raw,
                };
                // T47.5: the model reads "do not play anything" as playing: a negation is the same for it.
                if negated(&s, &raw, env) {
                    return finish_key(s, Phase::Done(msg::WONT.into()), ReplyKey::plain(key::WONT));
                }
                // T73.15: nor by the model.
                if s.heard.as_deref().is_some_and(|heard| super::guard::chat_is_no_program(&raw, heard, env.ctx)) {
                    return finish_key(s, Phase::Failed(msg::DIDNT_GET.into()), ReplyKey::plain(key::DIDNT_GET));
                }
                let resolved = validate(&raw, env.ctx);
                // T36.4: a thing no tool does is not done by a tool that sounds like it, and a second try would only
                // find the next one.
                // T67.1a: a question is turned into an answer in `proceed`, whatever was chosen for it.
                let asks = s.said.as_deref().or(s.heard.as_deref()).is_some_and(|heard| super::safety::asking(heard, env.table) == super::safety::Asking::World);
                if !asks && matches!(resolved, Resolved::Ready(_)) && s.heard.as_deref().is_some_and(|heard| env.table.misfit(&raw.tool, &raw.args, heard)) {
                    return finish_key(s, Phase::Failed(msg::DIDNT_GET.into()), ReplyKey::plain(key::DIDNT_GET));
                }
                if let (Resolved::Ready(v), Some(heard), false) = (&resolved, s.heard.clone(), asks) {
                    if super::guard::refused(v, &heard, env.ctx, env.table) || super::safety::unworded(&v.call, &heard) {
                        if s.retried {
                            return finish_key(s, Phase::Failed(msg::DIDNT_GET.into()), ReplyKey::plain(key::DIDNT_GET));
                        }
                        let action = match &v.call {
                            ToolCall::RunAction { action_id } => Some(action_id.clone()),
                            _ => None,
                        };
                        s.retried = true;
                        s.say = None;
                        s.phase = Phase::Thinking;
                        return (s, vec![Effect::AskAgain { text: heard, tool: raw.tool, action }]);
                    }
                }
                offering(s, &raw, resolved, now_ms, env, true)
            }
        },
        (Phase::Thinking | Phase::Loading | Phase::Transcribing, Event::ModelFailed(why)) => {
            // 0.81.0: in "commands only" what is no command but a question or talk says where it works; "didn't get
            // that" is left for a scrap of a word the recognition made of noise.
            let why = if why != msg::COMMANDS_ONLY {
                why
            } else if s.heard.as_deref().is_some_and(is_a_sentence) {
                if env.ctx.smart_coming { msg::SMART_COMING } else { msg::SMART_ONLY }
            } else {
                msg::DIDNT_GET
            };
            no_answer(s, env, why, now_ms)
        }
        // The PC recorded an answer: recognise it; the deadline waits for the recognition.
        (Phase::Confirming { call, deadline_ms, ear: Ear::Open }, Event::AudioEnd) => {
            let deadline_ms = (*deadline_ms).max(now_ms + ANSWER_GRACE_MS);
            let mut s = s;
            s.phase = Phase::Confirming { call: call.clone(), deadline_ms, ear: Ear::Busy };
            (s, vec![Effect::StopCapture, Effect::Transcribe, Effect::ScheduleTick(deadline_ms - now_ms)])
        }
        // Silence: keep listening until the deadline.
        (Phase::Confirming { ear: Ear::Open, .. }, Event::NoSpeech) => (s, vec![Effect::StopCapture, Effect::StartCapture]),
        // Without a microphone the buttons and the keys still answer.
        (Phase::Confirming { ear: Ear::Open, .. }, Event::CaptureFailed(_)) => (hearing(s, Ear::Off), vec![Effect::StopCapture]),
        (Phase::Confirming { ear: Ear::Busy, .. }, Event::Transcript(Err(_)) | Event::ModelFailed(_)) => (hearing(s, Ear::Off), Vec::new()),
        // A spoken yes or no while a confirmation is open; anything else is not an answer.
        (Phase::Confirming { call, ear, .. }, Event::Transcript(Ok(text))) => match card_answer(call.key, env, &text).filter(|yes| !*yes || !press_only(&call.call)) {
            Some(yes) => answered(s, call, yes),
            None if *ear == Ear::Busy => (hearing(s, Ear::Open), vec![Effect::StartCapture]),
            None => (s, Vec::new()),
        },
        (Phase::Confirming { call, .. }, Event::Confirm { id, yes }) if state.id.as_deref() == Some(id.as_str()) => answered(s, call, yes),
        // T73.10: an answer to an earlier question of the card says nothing about this one. Without a number (an older
        // phone) "no" counts, "yes" only for the first question of a card and never where a press by hand is needed.
        (Phase::Confirming { call, .. }, Event::Answer { id, yes, ask })
            if state.id.as_deref() == Some(id.as_str()) && ask.as_ref().map_or(!yes || state.first_ask && !press_only(&call.call), |a| *a == state.ask) =>
        {
            answered(s, call, yes)
        }
        (Phase::Confirming { call, deadline_ms, .. }, Event::Tick { now_ms }) if now_ms >= *deadline_ms => answered(s, call, false),
        // M72: what was about to be pressed or typed cannot be taken back: the question comes first.
        (Phase::Executing, Event::Executed(Ok(reply))) if super::screentask::Ask::decode(&reply).is_some() => {
            let ask = super::screentask::Ask::decode(&reply).expect("checked above");
            let mut s = s;
            s.say = None;
            confirming(s, screen_question(&ask), now_ms, env)
        }
        // The model cannot know the answer offline: the pill asks, and only a yes searches the web (DATA_MODEL.md 12.5).
        (Phase::Executing, Event::Executed(Ok(reply))) if super::ask::web_question(&reply).is_some() => {
            let query = super::ask::web_question(&reply).unwrap_or_default();
            let raw = RawCall { tool: "web_search".into(), args: serde_json::json!({ "query": query, "site": "web" }) };
            match validate(&raw, env.ctx) {
                Resolved::Ready(mut v) => {
                    v.confirm = true;
                    v.summary = msg::ASK_WEB.into();
                    v.key = Some(key::ASK_WEB);
                    v.args.clear();
                    let mut s = s;
                    s.say = None;
                    confirming(s, v, now_ms, env)
                }
                _ => finish_key(s, Phase::Failed(msg::DIDNT_GET.into()), ReplyKey::plain(key::DIDNT_GET)),
            }
        }
        // M30 (T30.2): the program did not close by itself: force needs another "yes".
        (Phase::Executing, Event::Executed(Ok(reply))) if super::heavy::force_question(&reply).is_some() => {
            let (exe, name) = super::heavy::force_question(&reply).unwrap_or_default();
            let call = Validated {
                summary: format!("Close {name} by force?"),
                key: Some("voice.confirm.close_force"),
                args: [("name".to_string(), name.clone())].into(),
                call: ToolCall::CloseHeavy { exe, name, force: true },
                confirm: true,
            };
            let mut s = s;
            s.say = None;
            confirming(s, call, now_ms, env)
        }
        // T43.1: a command of a chain is done; the next one waits until what it started is there. A question of the
        // executor (search the web? close by force?) ends the chain and is asked as always.
        (Phase::Executing, Event::Executed(Ok(reply))) if !s.rest.is_empty() && s.running.is_some() && super::ask::web_question(&reply).is_none() && super::heavy::force_question(&reply).is_none() => {
            let call = s.running.clone().expect("checked above");
            (s, vec![Effect::Settle(call)])
        }
        (Phase::Executing, Event::Settled(Ok(()))) if !s.rest.is_empty() => {
            let mut s = s;
            let next = s.rest.remove(0);
            (s.heard, s.say, s.retried) = (Some(next.clone()), None, false);
            understand(s, next, now_ms, env)
        }
        // T73.20: the person came between two commands of the phrase, or what was opened is not in front.
        (Phase::Executing, Event::Settled(Err(e))) if [super::permit::PERSON, super::permit::STOPPED, super::permit::CHANGED].contains(&e.as_str()) => {
            let k = executor_key(&e).unwrap_or(key::DIDNT_GET);
            finish_key(s, Phase::Failed(e), ReplyKey::plain(k))
        }
        (Phase::Executing, Event::Settled(Err(e))) => {
            let name = match &s.running {
                Some(ToolCall::OpenApp { name, .. }) => name.clone(),
                _ => String::new(),
            };
            finish_key(s, Phase::Failed(e), ReplyKey::with(key::NOT_OPENED, "name", &name))
        }
        // T75.3: what the PC answers about schedules: a card for a "yes", a line, or "this is no schedule".
        (Phase::Executing, Event::Executed(Ok(reply))) if Tell::decode(&reply).is_some() => {
            let mut s = s;
            s.say = None;
            match Tell::decode(&reply).expect("checked above") {
                Tell::Card { draft, phrase } => {
                    let call = ToolCall::Schedules(Talk::Keep(Box::new(draft)));
                    let args = [("phrase".to_string(), phrase.clone())].into();
                    confirming(s, Validated { call, confirm: true, summary: phrase, key: Some("voice.confirm.schedule"), args }, now_ms, env)
                }
                Tell::Say { key, args, text, options } => match said::SAY_KEYS.iter().find(|k| **k == key) {
                    Some(key) => {
                        if *key == "sched.say_half" {
                            s.offer = Some(Offer::half(s.id.as_deref().unwrap_or_default()));
                        }
                        // T78.12: "at what time?" of a reminder comes with its three times; that of a schedule has none.
                        if key.starts_with("sched.say_which") || *key == "sched.say_time" {
                            s.offer = Offer::names(s.id.as_deref().unwrap_or_default(), &options, None, Pick::Schedule(options.clone()));
                        }
                        finish_key(s, Phase::Done(text), ReplyKey { key, args: args.into_iter().collect() })
                    }
                    None => finish(s, Phase::Done(text)),
                },
                Tell::NotOne => {
                    (s.understood, s.doing) = (None, None);
                    let text = s.heard.clone().unwrap_or_default();
                    split_and_understand(s, text, now_ms, env)
                }
            }
        }
        (Phase::Executing, Event::Executed(Ok(_))) if s.silent => (State::idle(), Vec::new()),
        (Phase::Executing, Event::Executed(Ok(reply))) if reply == QUIET => match s.source {
            Some(Source::Phone) => finish_key(s, Phase::Done(msg::DONE.to_string()), ReplyKey::plain(key::DONE)),
            _ => (State::idle(), Vec::new()),
        },
        // T75.7: the program was opened and the rest of the phrase was not understood.
        (Phase::Executing, Event::Executed(Ok(_))) if !s.chain && matches!(s.doing, Some(ToolCall::OpenApp { .. } | ToolCall::SwitchApp { .. } | ToolCall::RunAction { .. })) && s.heard.as_deref().is_some_and(|heard| holds_more(heard, env.table)) => {
            let reply = match &s.doing {
                Some(ToolCall::OpenApp { name, .. }) => ReplyKey::with("voice.reply.rest_lost_open", "name", name),
                _ => ReplyKey::plain("voice.reply.rest_lost"),
            };
            finish_key(s, Phase::Done("Done in part. I did not get the rest, say it again".into()), reply)
        }
        // A `status` answer: a template key with its numbers, the text is the English fallback.
        (Phase::Executing, Event::Executed(Ok(reply))) if super::status::decode(&reply).is_some() => {
            let (k, args, text) = super::status::decode(&reply).unwrap_or(("", Default::default(), String::new()));
            finish_key(s, Phase::Done(text), ReplyKey { key: k, args })
        }
        // T27.3: the element that was found, by its name.
        (Phase::Executing, Event::Executed(Ok(reply))) if reply.starts_with("Here: ") => {
            let name = reply.trim_start_matches("Here: ").to_string();
            finish_key(s, Phase::Done(reply), ReplyKey::with("voice.reply.found_here", "name", &name))
        }
        // T75.8: the words of the screen help ("Pressed") are said in the language of the request.
        (Phase::Executing, Event::Executed(Ok(reply))) if s.say.is_none() && of_screen(s.doing.as_ref(), &reply).is_some() => {
            let key = of_screen(s.doing.as_ref(), &reply).unwrap_or(ReplyKey::plain(key::DONE));
            finish_key(s, Phase::Done(reply), key)
        }
        // T29.1: whatever the model said with the call ("Done"), the user must learn that the text is on the clipboard.
        (Phase::Executing, Event::Executed(Ok(reply))) if reply == msg::COPIED_PASTE => finish_key(s, Phase::Done(reply), ReplyKey::plain(key::COPIED_PASTE)),
        (Phase::Executing, Event::Executed(Ok(reply))) if reply == msg::PASTED_CHECK => finish_key(s, Phase::Done(reply), ReplyKey::plain(key::PASTED_CHECK)),
        // T32.H.1, T34.3: the result was not seen in its place: it is shown, with what to do.
        (Phase::Executing, Event::Executed(Ok(reply))) if super::textops::decode_card(&reply).is_some() => {
            let mut s = s;
            let (hint, text) = super::textops::decode_card(&reply).unwrap_or((super::textops::HINT_COPIED, ""));
            s.paste = Some(hint);
            s.actions = false;
            finish(s, Phase::Done(text.to_string()))
        }
        (Phase::Executing, Event::Executed(Ok(reply))) => {
            match (s.say.clone(), reply.is_empty()) {
                (Some(say), _) => finish(s, Phase::Done(say)),
                (None, true) => finish_key(s, Phase::Done(msg::DONE.to_string()), ReplyKey::plain(key::DONE)),
                (None, false) => finish(s, Phase::Done(reply)),
            }
        }
        // T35.10: there is no mode of that name: an action of that name is what was meant.
        (Phase::Executing, Event::Executed(Err(e))) if e.starts_with(super::modes::NO_MODE) => {
            let name = e.trim_start_matches(super::modes::NO_MODE).to_string();
            match super::guard::named(&name, env.ctx, env.table) {
                Some(raw) => resolve(s, &raw, now_ms, env, false),
                None => finish_key(s, Phase::Failed(e), ReplyKey::with(key::NO_MODE, "name", &name)),
            }
        }
        // T79.1: said as a question with buttons, so it is "done", as "which timer?" is.
        (Phase::Executing, Event::Executed(Err(e))) if e == msg::TRANSLATE_SMART => {
            let mut s = s;
            if s.source == Some(Source::Pc) {
                s.offer = Some(Offer::download(s.id.as_deref().unwrap_or_default(), env.ctx.smart_left));
            }
            finish_key(s, Phase::Done(e), ReplyKey::plain(key::TRANSLATE_SMART))
        }
        // T79.1 p. 4: nothing is given back unchanged: the other languages are offered, as buttons or said.
        (Phase::Executing, Event::Executed(Err(e))) if e.starts_with(msg::TRANSLATE_WHICH) => {
            let mut s = s;
            if s.source == Some(Source::Pc) {
                let codes: Vec<String> = e.split_once('|').map(|(_, c)| c.split(',').map(str::to_string).collect()).unwrap_or_default();
                let text = match &s.doing {
                    Some(ToolCall::TextTransform { op: super::textops::Op::Translate, text, .. }) => text.clone(),
                    _ => None,
                };
                s.offer = Offer::languages(s.id.as_deref().unwrap_or_default(), &codes, text);
            }
            finish_key(s, Phase::Done(msg::TRANSLATE_WHICH.to_string()), ReplyKey::plain(key::TRANSLATE_WHICH))
        }
        (Phase::Executing, Event::Executed(Err(e))) => {
            let key = failure_key(&e);
            finish_key(s, Phase::Failed(e), key)
        }
        _ => (s, Vec::new()),
    }
}

/// What the model is asked with the second time (T35.10): an action that was refused leaves the lists; any other tool
/// leaves the schema.
pub fn second_try(ctx: &Context, tool: String, action: Option<String>) -> Context {
    let mut ctx = ctx.clone();
    match action {
        Some(id) => {
            ctx.actions.retain(|a| a.id != id);
            ctx.buttons.retain(|b| b.action_id != id);
        }
        None => ctx.without = Some(tool),
    }
    ctx
}

// ---- Driver -----------------------------------------------------------------------------------------------------

pub type BoxFut<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// Everything the pipeline needs from outside: speech recognition, the model, the executors, the microphone, the screen.
pub trait Ports: Send + Sync + 'static {
    /// The phrase table and the things that exist on this PC, read fresh for every request.
    fn env(&self) -> (Arc<Table>, Context);
    /// "Dictate" is waiting for the phrase to type (default: never).
    fn dictating(&self) -> bool {
        false
    }
    /// 16 kHz mono PCM16 -> text.
    fn transcribe(&self, pcm: Vec<u8>) -> BoxFut<Result<String, String>>;
    /// T67.2: whether the recording so far (16 kHz mono PCM16) is already a whole command of the phrase tables, so it
    /// may end after a short pause (default: never). Nothing of the request may change by asking.
    fn quick_command(&self, _pcm: Vec<u8>) -> BoxFut<bool> {
        Box::pin(async { false })
    }
    /// T70.10: whether the recording of a request of the wake word says something after the name: `None` = the name alone,
    /// `Some(whole)` = a command, `whole` when it is one of the phrase tables that ends early (T67.2). It waits for the
    /// recognition while that still starts.
    fn after_name(&self, _pcm: Vec<u8>, _again: bool) -> BoxFut<Option<bool>> {
        Box::pin(async { None })
    }
    /// The AI path; `None` = no usable answer.
    fn ask_llm(&self, text: String, ctx: Context) -> BoxFut<Option<(RawCall, Option<String>)>>;
    /// T73.4: what a phrase said over an open folder wants (default: the model does not say).
    fn ask_wish(&self, _text: String) -> BoxFut<Option<super::screensearch::Wish>> {
        Box::pin(async { None })
    }
    /// Why the model cannot answer at all, after `ask_llm` gave nothing (default: it can).
    fn model_failure(&self) -> Option<&'static str> {
        None
    }
    /// Runs a validated call with Aisana's own executors; the text is the result for the user.
    fn execute(&self, call: ToolCall) -> BoxFut<Result<String, String>>;
    /// T43.1: waits until what `call` started is ready for the next command (default: it is at once).
    fn settle(&self, _call: ToolCall) -> BoxFut<Result<(), String>> {
        Box::pin(async { Ok(()) })
    }
    /// T73.20: a phrase of several commands begins, or the person said "yes" inside it: what the person does from now
    /// on stops the commands that are left.
    fn chain_begin(&self) {}
    /// T73.20: the phrase of several commands is over (default: nothing is held).
    fn chain_end(&self) {}
    /// T73.21: how many times "cancel" has come (default: it is not counted).
    fn cancels(&self) -> u64 {
        0
    }
    /// T73.21: "cancel" or Esc: what the commands in flight would still type or press is not theirs any more.
    fn cancelled(&self) {}
    /// T73.25: the user ended the listening for a continuation: the answer it stood under is done with.
    fn dismissed(&self, _keep_task_question: bool) {}
    /// T73.21: [`Ports::chain_begin`] for a phrase decided on with this ticket.
    fn chain_begin_for(&self, _ticket: Ticket) {
        self.chain_begin();
    }
    /// T73.21: [`Ports::execute`] of a command of the pipeline, which carries what was so when it was decided on.
    fn execute_for(&self, call: ToolCall, _ticket: Ticket) -> BoxFut<Result<String, String>> {
        self.execute(call)
    }
    /// T73.21: [`Ports::settle`] of the same command.
    fn settle_for(&self, call: ToolCall, _ticket: Ticket) -> BoxFut<Result<(), String>> {
        self.settle(call)
    }
    /// The PC microphone on (`true`) or off.
    fn capture(&self, on: bool);
    /// T54.2: a new request begins to listen (the wake word, the key, a phone): the recognition may load meanwhile, so
    /// a model that was unloaded is ready about when the phrase ends (default: nothing to do).
    fn hearing_started(&self) {}
    /// T67.3a: the first sound of speech of a request, on the PC (the endpoint) or from a phone (its first chunk)
    /// (default: nothing to do).
    fn speech_began(&self) {}
    /// T43.F: a continuation that was waited for has begun (default: nothing to do).
    fn speech_heard(&self) {}
    /// T44.2: the request that was done last; it is forgotten when another command starts to run (default: not kept).
    fn remember(&self, _saved: super::savebutton::Saved) {}
    /// T72.7: the words said so far in the recording (16 kHz mono PCM16), for the orb of the field. `None` = nothing yet
    /// (default: never). Nothing of the request may change by asking.
    fn partial(&self, _pcm: Vec<u8>) -> BoxFut<Option<String>> {
        Box::pin(async { None })
    }
    /// T72.7: the words of a `draft` listening, empty when nothing was said (default: dropped).
    fn draft(&self, _id: String, _text: String) {}
    /// The new `voice` section.
    fn publish(&self, info: VoiceInfo);
    /// T76.6: the question with buttons is another one, or there is none now: the card of the Talk screen follows.
    fn offered(&self, _offer: Option<&Offer>) {}
    /// T79.1: the settings window at a tab (default: nothing to show).
    fn open_settings(&self, _target: &'static str) {}
    /// T79.1: the download of the smart answers begins (default: there are none to fetch).
    fn download_smart(&self) {}
    /// T80.4: a word about the smart task (default: there is none).
    fn steer(&self, _word: Word, _said: &str) {}
    /// T80.8: words answer the question `ask` of the smart task (default: there is none).
    fn smart_answer(&self, _ask: &str, _answer: &ToQuestion) {}
    /// T80.3: the offer to switch the smart mode on was said.
    fn smart_offered(&self) {}
}

struct Shared {
    state: State,
    audio: Vec<u8>,
    /// Speech the endpoint heard in this recording (`None`: not known, e.g. a phone).
    speech_ms: Option<u32>,
    /// T43.3: takes the start signal out of the beginning of a recording that comes from a phone.
    signal: Option<super::startsound::Cleaner>,
    early: Early,
    /// Sound from before the recording is in front of it (the name of the assistant, and maybe the whole command): the
    /// endpoint did not count its speech.
    prepended: bool,
    /// T73.20: when the question that waits appeared.
    asked_at: Option<std::time::Instant>,
    /// T80.8: when the phrase that is being heard began.
    heard_at: Option<std::time::Instant>,
}

/// T73.20: a click or Enter on a question is not taken this long after it appeared: it may have been meant for what
/// was there before. "Cancel" and Esc are taken at once.
const ANSWER_SETTLE: Duration = Duration::from_millis(500);

/// T67.2: the early end of a recording. A pause is told apart from the one before by the speech heard up to it.
#[derive(Default)]
struct Early {
    /// The pause a hearing was started for.
    probed: Option<u32>,
    probing: bool,
    /// The pause after which the recording is a whole command.
    whole: Option<u32>,
    /// T70.10: what was found after the name (`Ports::after_name`), and the speech heard when it was asked.
    after: Option<(u32, u32, Option<bool>)>,
}

/// T32.H.3: the end of a phone recording of which nothing but zeros (or less than one chunk of 100 ms) arrived: the
/// recognizer is not asked, the phone is told that no sound came.
fn audio_end_or_no_audio(event: Event, source: Option<Source>, audio: &[u8]) -> Event {
    let empty = audio.len() < super::MAX_CHUNK_BYTES || audio.iter().all(|b| *b == 0);
    match event {
        Event::AudioEnd if source == Some(Source::Phone) && empty => Event::NoAudio,
        e => e,
    }
}

/// A recording of the PC without a single chunk of speech never goes to the recognizer: whisper invents text from silence.
pub fn audio_end_or_no_speech(event: Event, speech_ms: Option<u32>) -> Event {
    match (event, speech_ms) {
        (Event::AudioEnd, Some(0)) => Event::NoSpeech,
        (e, _) => e,
    }
}

/// T67.3b: the endpoint heard speech, but less than a phrase has. No speech at all is told to the user as before.
pub(crate) fn too_short(speech_ms: Option<u32>) -> bool {
    speech_ms.is_some_and(|ms| ms > 0 && ms < super::endpoint::MIN_SPEECH_MS)
}

/// How a request of a phone is marked in the log: the start of its id.
fn tag(state: &State) -> String {
    match (&state.source, &state.id) {
        (Some(Source::Phone), Some(id)) => format!(" phone {}", id.get(..8).unwrap_or(id)),
        _ => String::new(),
    }
}

/// Owns one pipeline: feeds events to `step` and runs the effects. Cheap to clone.
#[derive(Clone)]
pub struct Driver {
    ports: Arc<dyn Ports>,
    shared: Arc<Mutex<Shared>>,
    handle: tokio::runtime::Handle,
    t0: std::time::Instant,
    confirm_ms: u64,
}

impl Driver {
    pub fn new(handle: tokio::runtime::Handle, ports: Arc<dyn Ports>) -> Driver {
        Driver::with_confirm_timeout(handle, ports, CONFIRM_TIMEOUT_MS)
    }

    pub fn with_confirm_timeout(handle: tokio::runtime::Handle, ports: Arc<dyn Ports>, confirm_ms: u64) -> Driver {
        Driver { ports, shared: Arc::new(Mutex::new(Shared { state: State::idle(), audio: Vec::new(), speech_ms: None, signal: None, early: Early::default(), prepended: false, asked_at: None, heard_at: None })), handle, t0: std::time::Instant::now(), confirm_ms }
    }

    pub fn state(&self) -> State {
        self.shared.lock().unwrap().state.clone()
    }

    /// The endpoint's count of speech so far in the running recording.
    pub fn note_speech(&self, ms: u32) {
        let began = {
            let mut sh = self.shared.lock().unwrap();
            if !sh.state.is_hearing() {
                return;
            }
            // A `draft` (T72.7) is only written down: the model is not warmed up for it.
            let began = ms > 0 && sh.speech_ms.unwrap_or(0) == 0 && sh.state.phase == Phase::Listening && sh.state.listen != Some(ListenMode::Draft);
            sh.speech_ms = Some(ms);
            if began {
                sh.heard_at = Some(std::time::Instant::now());
            }
            began
        };
        if began && !self.ports.dictating() {
            self.ports.speech_began();
        }
    }

    /// T67.2: the verdict about the chunk that was just pushed. While the PC listens for a command, the first moment of a
    /// pause has the recording heard in the background, and a pause after a whole command ends it early.
    pub fn smart_end(&self, verdict: super::endpoint::Verdict, decision: &super::endpoint::Decision) -> super::endpoint::Verdict {
        let ended = self.end_of_phrase(verdict, decision);
        // T70.11a: the wait after the last word is part of the time of a command, and the log has no other trace of it.
        if ended == super::endpoint::Verdict::End && !cfg!(test) {
            super::mic::log_line(&format!("end of phrase: quiet={} ms", decision.quiet_ms));
        }
        ended
    }

    fn end_of_phrase(&self, verdict: super::endpoint::Verdict, decision: &super::endpoint::Decision) -> super::endpoint::Verdict {
        use super::endpoint::{Verdict, EARLY_END_SILENCE_MS, MIN_SPEECH_MS, PROBE_SILENCE_MS};
        // T70.10: said in one breath with the name, the command is over when the recording begins.
        if decision.speech_ms < MIN_SPEECH_MS && !self.ports.dictating() {
            return self.said_with_name(verdict, decision);
        }
        if verdict != Verdict::Continue || decision.speech_ms < MIN_SPEECH_MS || decision.silence_ms < PROBE_SILENCE_MS || self.ports.dictating() {
            return verdict;
        }
        let pause = decision.speech_ms;
        let pcm = {
            let mut sh = self.shared.lock().unwrap();
            // T72.7: words that are only written down are not "a whole command": the usual pause ends them.
            if sh.state.phase != Phase::Listening || sh.state.source != Some(Source::Pc) || sh.state.listen == Some(ListenMode::Draft) {
                return verdict;
            }
            if sh.early.whole == Some(pause) && decision.silence_ms >= EARLY_END_SILENCE_MS {
                return Verdict::End;
            }
            if sh.early.probing || sh.early.probed == Some(pause) {
                return verdict;
            }
            sh.early.probing = true;
            sh.early.probed = Some(pause);
            sh.audio.clone()
        };
        let me = self.clone();
        let id = self.state().id;
        self.handle.spawn(async move {
            let whole = me.ports.quick_command(pcm).await;
            let mut sh = me.shared.lock().unwrap();
            if sh.state.id == id && sh.early.probed == Some(pause) {
                sh.early.probing = false;
                sh.early.whole = whole.then_some(pause);
            }
        });
        verdict
    }

    /// T70.10: the verdict of a recording that began with the name and has heard no speech of its own. The first moment of
    /// quiet has the recording looked at: a command that is already in it ends the recording as one said after the name
    /// would; the name alone waits for the command as before.
    fn said_with_name(&self, verdict: super::endpoint::Verdict, decision: &super::endpoint::Decision) -> super::endpoint::Verdict {
        use super::endpoint::{Verdict, EARLY_END_SILENCE_MS, END_SILENCE_MS, PROBE_SILENCE_MS};
        const SECOND_LOOK_MS: u32 = 300;
        let (key, quiet) = (decision.speech_ms, decision.quiet_ms);
        let (pcm, again) = {
            let mut sh = self.shared.lock().unwrap();
            if !sh.prepended || sh.state.phase != Phase::Listening || sh.state.source != Some(Source::Pc) {
                return verdict;
            }
            match sh.early.after {
                // T70.11: the first look can fall inside a word that fades: one more after a slightly longer pause. It starts
                // before the pause that ends the phrase is over, so its answer is there by then.
                Some((asked, at, found)) if asked == key && (found == Some(true) || at >= SECOND_LOOK_MS || quiet < SECOND_LOOK_MS || sh.early.probing) => {
                    return match found {
                        Some(whole) if decision.quiet_ms >= if whole { EARLY_END_SILENCE_MS } else { END_SILENCE_MS } => Verdict::End,
                        // A command is there: the silence that ends it is still to come.
                        Some(_) if verdict == Verdict::NoSpeech => Verdict::Continue,
                        Some(_) | None => verdict,
                    };
                }
                // T70.12: nothing ends the recording while it is being looked at: a command said with the name is not yet
                // known, and the end of the sound would pass for silence ("not heard").
                _ if sh.early.probing => return Verdict::Continue,
                _ if decision.quiet_ms < PROBE_SILENCE_MS => return verdict,
                _ => {}
            }
            sh.early.probing = true;
            (sh.audio.clone(), matches!(sh.early.after, Some((asked, ..)) if asked == key))
        };
        let me = self.clone();
        let id = self.state().id;
        self.handle.spawn(async move {
            let found = me.ports.after_name(pcm, again).await;
            {
                let mut sh = me.shared.lock().unwrap();
                if sh.state.id != id {
                    return;
                }
                sh.early.probing = false;
                sh.early.after = Some((key, quiet, found));
            }
            if found == Some(false) {
                me.ports.speech_began();
            }
        });
        if verdict == Verdict::NoSpeech { Verdict::Continue } else { verdict }
    }

    /// T72.7 (`voice_listen`): the PC listens for the orb of the field of the Talk screen. `busy` while another request runs.
    pub fn listen(&self, mode: ListenMode) -> Result<String, String> {
        if !matches!(self.state().phase, Phase::Idle | Phase::Done(_) | Phase::Failed(_)) {
            return Err("busy".into());
        }
        let id = format!("{:016x}", rand::random::<u64>());
        self.handle_event(Event::StartListen { id: id.clone(), mode });
        Ok(id)
    }

    /// T72.7 (`voice_listen_stop`): the phrase of a `draft` ends now and its words come back; a `send` that was stopped is
    /// given up (the window keeps the words it showed). Another id, or a listening that is over, changes nothing.
    pub fn listen_stop(&self, id: &str) {
        let state = self.state();
        if state.id.as_deref() != Some(id) {
            return;
        }
        match (state.listen, &state.phase) {
            (Some(ListenMode::Draft), Phase::Listening) => self.handle_event(Event::AudioEnd),
            (Some(ListenMode::Send), Phase::Listening | Phase::Transcribing) => self.handle_event(Event::Cancel),
            _ => {}
        }
    }

    /// T72.7: while the request of the orb listens, the words said so far are recognised again and again from the sound
    /// recorded, and every new text goes out in `voice_state.heard` (at most every `PARTIAL_EVERY_MS`, as fast as the
    /// recognition is). One recognition at a time; one that ends after the phrase did is thrown away.
    fn watch_partials(&self, id: String) {
        let me = self.clone();
        self.handle.spawn(async move {
            let mut tick = tokio::time::interval(Duration::from_millis(PARTIAL_EVERY_MS));
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                tick.tick().await;
                let pcm = {
                    let sh = me.shared.lock().unwrap();
                    if sh.state.id.as_deref() != Some(id.as_str()) || sh.state.phase != Phase::Listening {
                        return;
                    }
                    // Nothing is asked before the endpoint heard speech: the recognition invents words from silence.
                    if sh.speech_ms.unwrap_or(0) == 0 {
                        continue;
                    }
                    let from = sh.audio.len().saturating_sub(PARTIAL_TAIL_BYTES) & !1;
                    sh.audio[from..].to_vec()
                };
                let Some(text) = me.ports.partial(pcm).await else { continue };
                let text = text.trim();
                if text.is_empty() {
                    continue;
                }
                let info = {
                    let mut sh = me.shared.lock().unwrap();
                    if sh.state.id.as_deref() != Some(id.as_str()) || sh.state.phase != Phase::Listening || sh.state.heard.as_deref() == Some(text) {
                        continue;
                    }
                    sh.state.heard = Some(text.to_string());
                    sh.state.info()
                };
                me.ports.publish(info);
            }
        });
    }

    pub fn push_audio(&self, pcm: &[u8]) {
        let mut guard = self.shared.lock().unwrap();
        let sh = &mut *guard;
        let began = sh.audio.is_empty() && !pcm.is_empty() && sh.state.phase == Phase::Listening && sh.state.source == Some(Source::Phone);
        if sh.state.is_hearing() {
            match &mut sh.signal {
                Some(signal) => {
                    let mut samples: Vec<i16> = pcm.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)).collect();
                    signal.clean(&mut samples);
                    sh.audio.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
                }
                None => sh.audio.extend_from_slice(pcm),
            }
        }
        if began {
            sh.heard_at = Some(std::time::Instant::now());
        }
        drop(guard);
        if began && !self.ports.dictating() {
            self.ports.speech_began();
        }
    }

    /// T48.3b: the sound from before the recording began (the name of the assistant) goes in front of it.
    pub fn prepend(&self, pcm: &[u8]) -> bool {
        let mut sh = self.shared.lock().unwrap();
        let hearing = sh.state.is_hearing();
        if hearing {
            sh.audio.splice(0..0, pcm.iter().copied());
            sh.prepended = true;
        }
        hearing
    }

    /// T43.3: the start signal sounds now: it is taken out of the sound that comes next.
    pub fn after_signal(&self) {
        self.shared.lock().unwrap().signal = Some(super::startsound::Cleaner::new(16_000));
    }

    /// T80.8: `task_refine` while the task waits on a question: the same as the words said aloud. `false`: they are not
    /// about the question.
    pub fn answer_typed(&self, text: &str) -> bool {
        let (table, ctx) = self.ports.env();
        let env = Env { table: &table, ctx: &ctx, confirm_ms: self.confirm_ms, dictate: false };
        let Some((_, _, effects)) = about_its_question(text, &env) else { return false };
        for effect in effects {
            match effect {
                Effect::Steer(word, said) => self.ports.steer(word, &said),
                Effect::SmartAnswer(ask, answer) => self.ports.smart_answer(&ask, &answer),
                _ => {}
            }
        }
        true
    }

    /// T80.4: the word typed words about a running task are (`task_refine`); words the table does not know change it.
    pub fn control_of(&self, text: &str, paused: bool) -> Word {
        self.ports.env().0.task_word(text, paused).unwrap_or(Word::Change)
    }

    /// Feeds one event; effects run in the background and answer with further events.
    pub fn handle_event(&self, event: Event) {
        if matches!(event, Event::Confirm { yes: true, .. } | Event::Answer { yes: true, .. }) {
            let sh = self.shared.lock().unwrap();
            if matches!(sh.state.phase, Phase::Confirming { .. }) && sh.asked_at.is_some_and(|at| at.elapsed() < ANSWER_SETTLE) {
                return;
            }
        }
        // T72.12: the window in front is taken before the island or the window of Aisana can take the focus. (T73.4: also of a
        // continuation, and before the context is made: it tells whether a folder is in front.)
        if !cfg!(test) && matches!(event, Event::Start { .. } | Event::StartListen { .. } | Event::Typed { .. } | Event::Choose { .. } | Event::FollowUp { .. }) {
            super::winops::remember_front();
        }
        // T73.14: the person's request has just ended (their words, typed or heard, or a "yes" they pressed).
        if !cfg!(test) && matches!(event, Event::Typed { .. } | Event::Choose { .. } | Event::Transcript(Ok(_)) | Event::Spoken { text: Ok(_), .. } | Event::Confirm { yes: true, .. } | Event::Answer { yes: true, .. }) {
            super::front::asked();
        }
        let (table, mut ctx) = self.ports.env();
        if matches!(event, Event::Transcript(_) | Event::Spoken { .. }) {
            ctx.smart_question = asked_before(ctx.smart_question.take(), self.shared.lock().unwrap().heard_at);
        }
        let env = Env { table: &table, ctx: &ctx, confirm_ms: self.confirm_ms, dictate: self.ports.dictating() };
        let now_ms = self.t0.elapsed().as_millis() as u64;
        let name = event_name(&event);
        if !cfg!(test) {
            match &event {
                Event::LlmAnswer(Some((call, _))) => super::mic::log_line(&format!("model chose tool {}", call.tool)),
                Event::LlmAnswer(None) => super::mic::log_line("model gave no usable answer"),
                // The choice only, never the words.
                Event::Wished(w) => super::mic::log_line(match w {
                    Some(super::screensearch::Wish::Files(s)) if s.kind.is_some() => "over a folder: files by type",
                    Some(super::screensearch::Wish::Files(_)) => "over a folder: files by name",
                    Some(super::screensearch::Wish::Web(_)) => "over a folder: web",
                    Some(super::screensearch::Wish::Other) => "over a folder: no search",
                    None => "over a folder: no answer",
                }),
                // The outcome only: the text of a result can be a translation, a screen answer or a remembered fact.
                Event::Executed(r) => super::mic::log_line(executed_line(r)),
                _ => {}
            }
        }
        if let (Event::Transcript(Err(e)) | Event::Spoken { text: Err(e), .. }, false) = (&event, cfg!(test)) {
            // The error of the servers, not the words of the user.
            super::mic::log_line(&format!("transcript error: {e}"));
        }
        let partials: Option<String>;
        // T73.20: the phrase of several commands is over, or another one has taken its place.
        let chain_over;
        // T73.20: the question the recording that goes to be recognised was made for.
        let question;
        // T73.21: what the commands decided on now carry.
        let ticket;
        let offer;
        let (info, effects, pcm, begins) = {
            let mut sh = self.shared.lock().unwrap();
            let before = phase_name(&sh.state.phase);
            let event = match event {
                // A "yes" is shorter than a phrase has to be: whatever speech there was in an answer is recognised.
                Event::NoSpeech if matches!(sh.state.phase, Phase::Confirming { ear: Ear::Open, .. }) && sh.speech_ms.is_some_and(|ms| ms > 0) => Event::AudioEnd,
                Event::AudioEnd if sh.state.phase == Phase::Listening && sh.state.source == Some(Source::Pc) && !env.dictate && !sh.prepended && sh.state.listen != Some(ListenMode::Draft) && too_short(sh.speech_ms) => Event::TooShort,
                // T70.10: the command was said before the recording heard any speech of its own.
                event @ Event::AudioEnd if sh.state.phase == Phase::Listening && matches!(sh.early.after, Some((_, _, Some(_)))) => event,
                event if sh.state.phase == Phase::Listening => audio_end_or_no_audio(audio_end_or_no_speech(event, sh.speech_ms), sh.state.source, &sh.audio),
                event if sh.state.is_hearing() => audio_end_or_no_speech(event, sh.speech_ms),
                event => event,
            };
            // T73.21: counted under the same lock as the commands are decided on, so none is decided on in between.
            if matches!(event, Event::Cancel) {
                self.ports.cancelled();
            }
            let goodbye = says_goodbye(&sh.state, &event, env.table, env.ctx, env.dictate);
            let asked = matches!(event, Event::GiveUp) || question_waits(&sh.state, env.ctx);
            // T76.9: a result that waits for its turn may have brought a question of its own: that one stays.
            let chat_key = |key: &str| key.strip_prefix("voice.reply.").is_some_and(|k| k.starts_with("chat_"));
            // T78.4: so does the question of the result on show, when it is another one that is given up.
            let held_asks = sh.state.held.iter().any(|e| matches!(e, Event::Announce { key, offer, .. } if offer.is_some() || chat_key(key.key)))
                || matches!(event, Event::GiveUp) && shows_another(&sh.state) && sh.state.reply_key.as_ref().is_some_and(|k| chat_key(k.key));
            let (mut next, effects) = step(&sh.state, event, now_ms, &env);
            // T80.8: until speech is heard, the phrase begins with its recording.
            if next.phase == Phase::Listening && sh.state.phase != Phase::Listening {
                sh.heard_at = Some(std::time::Instant::now());
            }
            // T80.3: the first phrase that is not understood while the smart mode is off says once that it would help.
            if env.ctx.smart_offer && matches!(next.phase, Phase::Failed(_)) && !matches!(sh.state.phase, Phase::Failed(_)) && next.reply_key.as_ref().is_some_and(|k| k.key == key::DIDNT_GET) {
                (next.phase, next.reply_key) = (Phase::Failed(msg::SMART_OFFER.into()), Some(ReplyKey::plain(key::SMART_OFFER)));
                self.ports.smart_offered();
            }
            if goodbye && (asked || next.phase == Phase::Idle) {
                self.ports.dismissed(held_asks);
            }
            if matches!(next.phase, Phase::Idle | Phase::Done(_) | Phase::Failed(_) | Phase::Listening) {
                next.chain = false;
            }
            chain_over = sh.state.chain && !next.chain;
            if name != "Tick" && !cfg!(test) {
                // Names only: never sound or text.
                let reply = next.reply_key.as_ref().map(|k| format!(" reply={}", k.key)).unwrap_or_default();
                super::mic::log_line(&format!("event {name}{} t={now_ms}ms {before} -> {}{reply}", tag(&next), phase_name(&next.phase)));
            }
            // T75.7: a result that only went to wait changes nothing anyone sees.
            // T76.6: nor do buttons that go away while nothing is on show.
            let changed = next != State { held: next.held.clone(), offer: next.offer.clone(), ..sh.state.clone() } || next.info() != sh.state.info();
            offer = (next.offer.as_ref().map(|o| &o.choices.ask) != sh.state.offer.as_ref().map(|o| &o.choices.ask)).then(|| next.offer.clone());
            let begins = next.is_hearing() && !sh.state.is_hearing();
            // A new recording starts empty (a phone request has no capture of its own).
            if effects.contains(&Effect::StartCapture) || begins {
                sh.audio.clear();
                sh.speech_ms = None;
                sh.signal = None;
                sh.early = Early::default();
                sh.prepended = false;
            }
            let pcm = if effects.contains(&Effect::Transcribe) { std::mem::take(&mut sh.audio) } else { Vec::new() };
            question = (effects.contains(&Effect::Transcribe) && matches!(next.phase, Phase::Confirming { .. })).then(|| next.ask.clone());
            if matches!(next.phase, Phase::Confirming { .. }) && (!matches!(sh.state.phase, Phase::Confirming { .. }) || next.ask != sh.state.ask) {
                sh.asked_at = Some(std::time::Instant::now());
            }
            sh.state = next;
            ticket = Ticket { cancels: self.ports.cancels(), phrase: sh.state.chain };
            partials = (begins && sh.state.listen.is_some()).then(|| sh.state.id.clone()).flatten();
            (changed.then(|| sh.state.info()), effects, pcm, begins)
        };
        if chain_over {
            self.ports.chain_end();
        }
        if begins {
            self.ports.hearing_started();
        }
        if let Some(id) = partials {
            self.watch_partials(id);
        }
        if let Some(info) = info {
            self.ports.publish(info);
        }
        // After the state: the card of a new question is there by now.
        if let Some(offer) = offer {
            self.ports.offered(offer.as_ref());
        }
        for effect in effects {
            self.run(effect, &ctx, pcm.clone(), question.clone(), ticket);
        }
    }

    fn ask(&self, text: String, ctx: Context) {
        let me = self.clone();
        self.handle.spawn(async move {
            let a = me.ports.ask_llm(text, ctx).await;
            let failed = if a.is_none() { me.ports.model_failure() } else { None };
            me.handle_event(failed.map_or(Event::LlmAnswer(a), Event::ModelFailed));
        });
    }

    fn run(&self, effect: Effect, ctx: &Context, pcm: Vec<u8>, question: Option<String>, ticket: Ticket) {
        let me = self.clone();
        // T32.H.3: the steps of a request, by their names and sizes only.
        let who = tag(&self.state());
        if !cfg!(test) {
            match &effect {
                Effect::Transcribe => super::mic::log_line(&format!("recognise{who}: {} ms of sound", pcm.len() * 1000 / super::BYTES_PER_SECOND)),
                Effect::AskLlm(_) => super::mic::log_line(&format!("ask the model{who}")),
                Effect::AskWish(_) => super::mic::log_line(&format!("ask the model{who}: a search in the folder?")),
                Effect::AskAgain { tool, .. } => super::mic::log_line(&format!("ask the model again{who}, without {tool}")),
                Effect::Execute(call) => super::mic::log_line(&format!("run{who}: {}", format!("{call:?}").split([' ', '(', '{']).next().unwrap_or_default())),
                _ => {}
            }
        }
        match effect {
            Effect::HoldChain => self.ports.chain_begin_for(ticket),
            Effect::StartCapture => self.ports.capture(true),
            Effect::StopCapture => self.ports.capture(false),
            Effect::OpenSettings(target) => self.ports.open_settings(target),
            Effect::DownloadSmart => self.ports.download_smart(),
            Effect::Steer(word, said) => self.ports.steer(word, &said),
            Effect::SmartAnswer(ask, answer) => self.ports.smart_answer(&ask, &answer),
            Effect::SpeechHeard => self.ports.speech_heard(),
            Effect::Remember(saved) => self.ports.remember(saved),
            Effect::Draft { id, text } => self.ports.draft(id, text),
            Effect::Transcribe => {
                self.handle.spawn(async move {
                    let began = std::time::Instant::now();
                    let r = me.ports.transcribe(pcm).await;
                    if let (Ok(text), false) = (&r, cfg!(test)) {
                        super::mic::log_line(&format!("recognised{who}: {} characters in {} ms", text.chars().count(), began.elapsed().as_millis()));
                    }
                    me.handle_event(match question {
                        Some(ask) => Event::Spoken { ask, text: r },
                        None => Event::Transcript(r),
                    });
                });
            }
            Effect::AskLlm(text) => self.ask(text, ctx.clone()),
            Effect::AskWish(text) => {
                self.handle.spawn(async move {
                    let wish = me.ports.ask_wish(text).await;
                    me.handle_event(Event::Wished(wish));
                });
            }
            // T35.10: an action that was refused leaves the lists; any other tool leaves the schema.
            Effect::AskAgain { text, tool, action } => self.ask(text, second_try(ctx, tool, action)),
            Effect::Execute(call) => {
                self.handle.spawn(async move {
                    let r = me.ports.execute_for(call, ticket).await;
                    // T73.21: what a cancelled command says is not taken for the answer of the one that came after it.
                    if me.ports.cancels() == ticket.cancels {
                        me.handle_event(Event::Executed(r));
                    }
                });
            }
            Effect::Settle(call) => {
                self.handle.spawn(async move {
                    let r = me.ports.settle_for(call, ticket).await;
                    if me.ports.cancels() == ticket.cancels {
                        me.handle_event(Event::Settled(r));
                    }
                });
            }
            Effect::ScheduleTick(ms) => {
                self.handle.spawn(async move {
                    tokio::time::sleep(Duration::from_millis(ms)).await;
                    let now_ms = me.t0.elapsed().as_millis() as u64;
                    me.handle_event(Event::Tick { now_ms });
                });
            }
        }
    }
}

#[cfg(test)]
#[path = "choices_tests.rs"]
mod choices_tests;

#[cfg(test)]
#[path = "cancel_tests.rs"]
mod cancel_tests;

#[cfg(test)]
mod tests {
    /// T32.H.2: `shared/voice/eval/misheard.json` - commands as the recognition gets them wrong reach their tool, a program
    /// is closed only after a "yes", and talk that merely sounds alike does nothing.
    #[test]
    fn misheard_commands_reach_their_tool_in_ru_and_en() {
        use super::super::tools::{AppRef, Context};
        let sets: serde_json::Value = serde_json::from_str(include_str!("../../../../shared/voice/eval/misheard.json")).unwrap();
        let apps = ["Google Chrome", "Telegram", "Calculator", "Notepad", "Spotify", "Discord"];
        let apps = apps.iter().map(|n| AppRef { name: n.to_string(), program: format!("C:\\p\\{n}.exe") }).collect::<Vec<_>>();
        for lang in ["ru", "en"] {
            let table = super::Table::parse(crate::voice::host::table_text(lang)).unwrap();
            let ctx = Context { lang: lang.into(), apps: apps.clone(), ..Context::default() };
            let env = super::Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
            let rows = sets[lang].as_array().unwrap();
            assert!(rows.len() >= 10);
            for row in rows {
                let (say, tool) = (row["say"].as_str().unwrap(), row["tool"].as_str().unwrap());
                let (raw, resolved) = match table.matches(say) {
                    super::Match::Hit(i) => {
                        let raw = super::RawCall { tool: i.tool, args: serde_json::Value::Object(i.args) };
                        let resolved = super::validate(&raw, &ctx);
                        (raw, resolved)
                    }
                    _ => super::repaired(say, &env).unwrap_or_else(|| panic!("{say}: not understood, near {:?}", table.near_commands(say))),
                };
                assert_eq!(raw.tool, tool, "{say}");
                let super::Resolved::Ready(v) = resolved else { panic!("{say}: {resolved:?}") };
                let said = format!("{:?}", v.call).to_lowercase();
                let want = row["args"]["name"].as_str().or_else(|| row["args"]["op"].as_str()).or_else(|| row["args"]["target"].as_str()).unwrap().to_lowercase();
                assert!(said.contains(&want), "{say}: {said}");
                assert_eq!(v.confirm, tool == "close_app", "{say}");
            }
            for say in ["какой сегодня хороший день", "открыл вчера книгу", "the clothes are dry", "we closed the deal"] {
                assert!(super::repaired(say, &env).is_none(), "{say}");
            }
        }
    }

    use super::*;

    /// A PC with these programs; Spotify and WhatsApp come from Microsoft Store.
    fn pc(lang: &str) -> Context {
        let apps = ["Discord", "Firefox", "Google Chrome", "Spotify", "Steam", "Telegram", "Visual Studio Code", "WhatsApp"];
        let program = |n: &str| if matches!(n, "Spotify" | "WhatsApp") { format!(r"shell:AppsFolder\{n}_x!App") } else { format!(r"C:\p\{n}.exe") };
        Context { lang: lang.into(), apps: apps.iter().map(|n| AppRef { name: n.to_string(), program: program(n) }).collect(), ..Context::default() }
    }

    /// T75.7: two commands of one phrase are both done, a misheard "напечатай" still types, and what was left undone is
    /// said.
    #[test]
    fn t757_the_second_command_of_a_phrase_is_not_lost() {
        let ru = Table::parse(crate::voice::host::table_text("ru")).unwrap();
        let ctx = pc("ru");
        let env = Env { table: &ru, ctx: &ctx, confirm_ms: 8000, dictate: false };
        let typed = |say: &str| step(&State::idle(), Event::Typed { id: "1".into(), text: say.into() }, 0, &env);
        for say in ["на печатай привет", "напечатая привет", "напечатаю, привет", "печатай привет"] {
            let effects = typed(say).1;
            assert!(matches!(effects.as_slice(), [Effect::Execute(ToolCall::TypeText { text })] if text == "привет"), "{say}: {effects:?}");
        }
        assert!(!typed("не печатай привет").1.iter().any(|e| matches!(e, Effect::Execute(ToolCall::TypeText { .. }))));
        for (say, rest) in [
            ("открой Spotify и на печатай привет", "напечатай привет"),
            ("открой Spotify и напечатаю привет", "напечатай привет"),
            ("открой Spotify, напечатай привет", "напечатай привет"),
            ("открой Spotify, сделай громче", "сделай громче"),
            ("открой Spotify и напечатай привет, сделай громче", "напечатай привет, сделай громче"),
        ] {
            let (next, effects) = typed(say);
            assert!(matches!(effects.as_slice(), [Effect::HoldChain, Effect::Execute(ToolCall::OpenApp { .. })]), "{say}: {effects:?}");
            assert_eq!(next.rest, [rest], "{say}");
        }
        // Words of a message stay as they are said, commas and all.
        let effects = typed("напечатай привет, открой дверь и на печатай").1;
        assert!(matches!(effects.as_slice(), [Effect::Execute(ToolCall::TypeText { text })] if text == "привет, открой дверь и на печатай"), "{effects:?}");

        // An order to type that nothing reads never becomes a search, the weather or a program.
        let thinking = |heard: &str| {
            let mut s = State::idle();
            s.phase = Phase::Thinking;
            s.heard = Some(heard.into());
            s
        };
        for (tool, args) in [("web_search", serde_json::json!({ "query": "погода", "site": "web" })), ("status", serde_json::json!({ "topic": "weather" })), ("open_app", serde_json::json!({ "name": "Spotify" }))] {
            let answer = Some((RawCall { tool: tool.into(), args }, None));
            let (told, effects) = step(&thinking("напечатай"), Event::LlmAnswer(answer), 1, &env);
            assert_eq!(told.reply_key.as_ref().map(|k| k.key), Some("voice.reply.type_unclear"), "{tool}: {effects:?}");
        }
        assert_eq!(step(&thinking("на печатай"), Event::LlmAnswer(None), 1, &env).0.reply_key.map(|k| k.key), Some("voice.reply.type_unclear"));

        // The model did the first command only: the answer says so.
        let answer = Some((RawCall { tool: "open_app".into(), args: serde_json::json!({ "name": "Spotify" }) }, Some("Открываю".into())));
        let (running, _) = step(&thinking("открой мой плеер и заведи в нём заметку"), Event::LlmAnswer(answer.clone()), 1, &env);
        assert_eq!(running.phase, Phase::Executing);
        let (told, _) = step(&running, Event::Executed(Ok(String::new())), 2, &env);
        assert_eq!(told.reply_key.map(|k| (k.key, k.args.get("name").cloned())), Some(("voice.reply.rest_lost_open", Some("Spotify".into()))));
        // Nothing was left of one command, a name with "и" in it among them.
        for heard in ["открой мой плеер", "открой плеер, пожалуйста", "открой плеер Тома и Джерри"] {
            let (running, _) = step(&thinking(heard), Event::LlmAnswer(answer.clone()), 1, &env);
            let (told, _) = step(&running, Event::Executed(Ok(String::new())), 2, &env);
            assert_ne!(told.reply_key.map(|k| k.key), Some("voice.reply.rest_lost_open"), "{heard}");
        }
    }

    /// T75.3: a schedule said aloud is shown as a card and kept only after the "yes"; a phrase that turns out to be none
    /// goes on as usual.
    #[test]
    fn t753_a_schedule_waits_for_the_yes_and_a_phrase_that_is_none_goes_on() {
        let ru = Table::parse(crate::voice::host::table_text("ru")).unwrap();
        let ctx = pc("ru");
        let env = Env { table: &ru, ctx: &ctx, confirm_ms: 8000, dictate: false };
        let typed = |say: &str| step(&State::idle(), Event::Typed { id: "1".into(), text: say.into() }, 0, &env);
        let (asked, effects) = typed("каждое утро в 9 открой Telegram и скажи погоду");
        assert!(matches!(effects.as_slice(), [Effect::Execute(ToolCall::Schedules(Talk::Add(_)))]), "{effects:?}");
        // What the PC offers.
        let draft = crate::automations::Draft { id: None, name: String::new(), on: true, trigger: serde_json::json!({ "type": "time", "at": "09:00", "days": [1] }), steps: vec![serde_json::json!({ "do": "music_play" })] };
        let card = Tell::Card { draft: draft.clone(), phrase: "Каждый день в 9:00: включить музыку".into() }.encode();
        let (waiting, _) = step(&asked, Event::Executed(Ok(card)), 1, &env);
        let info = waiting.info();
        assert_eq!((info.state, info.confirm.as_ref().and_then(|c| c.key)), ("confirm", Some("voice.confirm.schedule")));
        // A "no" keeps nothing, a "yes" keeps the draft that was shown.
        let id = waiting.id.clone().unwrap();
        let answer = |yes| step(&waiting, Event::Answer { id: id.clone(), yes, ask: Some(waiting.ask.clone()) }, 2, &env);
        assert!(!answer(false).1.iter().any(|e| matches!(e, Effect::Execute(_))));
        let (kept, effects) = answer(true);
        assert!(effects.iter().any(|e| matches!(e, Effect::Execute(ToolCall::Schedules(Talk::Keep(d))) if **d == draft)), "{effects:?}");
        let (done, _) = step(&kept, Event::Executed(Ok(Tell::say("sched.say_added", &[("phrase", "x")]).encode())), 3, &env);
        assert_eq!(done.info().reply_key, Some("sched.say_added"));
        // "Remind me every Friday" is the reminder it was, and an ordinary command is not a schedule.
        assert!(!typed("каждую пятницу в 19:00 напоминай про бэкап").1.iter().any(|e| matches!(e, Effect::Execute(ToolCall::Schedules(_)))));
        assert!(!typed("открой Telegram").1.iter().any(|e| matches!(e, Effect::Execute(ToolCall::Schedules(_)))));
        // The model says "no schedule": the phrase goes its usual way.
        let (asked, effects) = typed("когда закончится этот цирк");
        assert!(matches!(effects.as_slice(), [Effect::Execute(ToolCall::Schedules(Talk::Model(_)))]), "{effects:?}");
        let (_, effects) = step(&asked, Event::Executed(Ok(Tell::NotOne.encode())), 1, &env);
        assert!(!effects.iter().any(|e| matches!(e, Effect::Execute(ToolCall::Schedules(_)))) && !effects.is_empty(), "{effects:?}");
    }

    /// T76.3: a bare 6 on a named day asks first; while the question waits, its answer is taken from the phone too.
    #[test]
    fn t763_morning_or_evening_is_asked_and_the_phone_may_answer() {
        let ru = Table::parse(crate::voice::host::table_text("ru")).unwrap();
        let mut ctx = pc("ru");
        let env = Env { table: &ru, ctx: &ctx, confirm_ms: 8000, dictate: false };
        let (asked, effects) = step(&State::idle(), Event::Typed { id: "1".into(), text: "напомни завтра в 6 позвонить".into() }, 0, &env);
        assert!(matches!(effects.as_slice(), [Effect::Execute(ToolCall::Schedules(Talk::Half { .. }))]), "{effects:?}");
        let (done, _) = step(&asked, Event::Executed(Ok(Tell::say("sched.say_half", &[("hour", "6")]).encode())), 1, &env);
        assert_eq!(done.info().reply_key, Some("sched.say_half"));
        let heard = |ctx: &Context| {
            let env = Env { table: &ru, ctx, confirm_ms: 8000, dictate: false };
            let from = State { id: Some("2".into()), phase: Phase::Transcribing, source: Some(Source::Phone), ..State::idle() };
            step(&from, Event::Transcript(Ok("вечером".into())), 2, &env).1
        };
        let answered = |effects: &[Effect]| effects.iter().any(|e| matches!(e, Effect::Execute(ToolCall::Schedules(Talk::Answer(_)))));
        (ctx.schedule_waits, ctx.reminder_asks) = (true, true);
        assert!(answered(&heard(&ctx)), "{:?}", heard(&ctx));
        // A question about a schedule stays with the PC.
        ctx.reminder_asks = false;
        assert!(!answered(&heard(&ctx)));
    }

    /// T78.12: a day without an hour asks "At what time?" with three buttons, and a button answers it.
    #[test]
    fn t7812_at_what_time_is_asked_with_buttons() {
        let ru = Table::parse(crate::voice::host::table_text("ru")).unwrap();
        let ctx = pc("ru");
        let env = Env { table: &ru, ctx: &ctx, confirm_ms: 8000, dictate: false };
        let (asked, effects) = step(&State::idle(), Event::Typed { id: "1".into(), text: "напомни завтра купить хлеб".into() }, 0, &env);
        assert!(matches!(effects.as_slice(), [Effect::Execute(ToolCall::Schedules(Talk::Hour { text, .. }))] if text == "купить хлеб"), "{effects:?}");
        let buttons = ["9:00".to_string(), "13:00".into(), "19:00".into()];
        let (done, _) = step(&asked, Event::Executed(Ok(Tell::say("sched.say_time", &[]).with_options(&buttons).encode())), 1, &env);
        assert_eq!(done.info().reply_key, Some("sched.say_time"));
        let offer = done.offer.clone().expect("buttons");
        assert_eq!(offer.choices.items.iter().filter_map(|i| i.text.clone()).collect::<Vec<_>>(), buttons);
        let (_, effects) = step(&done, Event::Choose { id: "2".into(), ask: offer.choices.ask, index: 1, said: "13:00".into() }, 2, &env);
        assert!(effects.iter().any(|e| matches!(e, Effect::Execute(ToolCall::Schedules(Talk::Button(a))) if a == "13:00")), "{effects:?}");
    }

    /// T75.6: a message to a chat is a message, and a question of the phone is a question - neither is a schedule.
    #[test]
    fn t756_a_message_is_not_a_schedule_and_a_question_of_the_phone_is_not_refused() {
        let ru = Table::parse(crate::voice::host::table_text("ru")).unwrap();
        let ctx = pc("ru");
        let env = Env { table: &ru, ctx: &ctx, confirm_ms: 8000, dictate: false };
        let typed = |say: &str| step(&State::idle(), Event::Typed { id: "1".into(), text: say.into() }, 0, &env).1;
        let schedules = |effects: &[Effect]| effects.iter().any(|e| matches!(e, Effect::Execute(ToolCall::Schedules(_))));
        for say in [
            "напиши в телеграме Асету: до встречи",
            "напиши Асету в телеграме позвоню после встречи",
            "напиши в ватсапе маме что я приеду каждый день в 9",
            "write to John in telegram: see you after the meeting",
        ] {
            assert!(!schedules(&typed(say)), "{say}: {:?}", typed(say));
        }
        let phone = |say: &str| {
            let from = State { id: Some("1".into()), phase: Phase::Transcribing, source: Some(Source::Phone), ..State::idle() };
            step(&from, Event::Transcript(Ok(say.to_string())), 0, &env)
        };
        for say in ["расскажи почему каждый человек спит", "tell me a story about every planet"] {
            let (next, effects) = phone(say);
            assert!(next.info().reply_key != Some("sched.say_pc_only") && !schedules(&effects), "{say}: {:?} {effects:?}", next.info().reply_key);
        }
        let (refused, _) = phone("каждое утро в 9 открой Telegram");
        assert_eq!(refused.info().reply_key, Some("sched.say_pc_only"));
    }

    /// T80.3, T80.4: in the smart mode a phrase that is more than plain commands goes whole to the big model, and words
    /// about the task that runs reach it.
    #[test]
    fn t803_the_big_model_takes_the_whole_phrase_and_words_about_its_task() {
        let ru = Table::parse(crate::voice::host::table_text("ru")).unwrap();
        let typed = |say: &str, smart: bool, task: Option<bool>, guide: bool| {
            let ctx = Context { smart, smart_task: task, guide_running: guide, ..pc("ru") };
            let env = Env { table: &ru, ctx: &ctx, confirm_ms: 8000, dictate: false };
            step(&State::idle(), Event::Typed { id: "1".into(), text: say.into() }, 0, &env).1
        };
        let whole = "открой telegram и напиши привет";
        assert_eq!(typed(whole, true, None, false), [Effect::AskLlm(whole.into())]);
        assert!(!typed(whole, false, None, false).contains(&Effect::AskLlm(whole.into())));
        // Plain commands are done on the PC as before.
        let plain = typed("открой telegram и открой steam", true, None, false);
        assert!(plain.iter().any(|e| matches!(e, Effect::Execute(ToolCall::OpenApp { .. }))), "{plain:?}");
        let steer = |say: &str, task: Option<bool>, guide: bool| {
            typed(say, true, task, guide).into_iter().find_map(|e| match e {
                Effect::Steer(word, _) => Some(word),
                _ => None,
            })
        };
        for (say, paused, word) in [("Подожди.", false, Word::Pause), ("Нет, другое", false, Word::Change), ("теперь по цене", false, Word::Change), ("продолжай", true, Word::Resume), ("хватит", false, Word::Stop)] {
            assert_eq!(steer(say, Some(paused), false), Some(word), "{say}");
            assert_eq!(steer(say, None, false), None, "{say}");
        }
        assert_eq!(steer("продолжай", Some(false), false), None);
        assert_eq!(steer("сделай тише", Some(false), false), None);
        // The stop of the screen helper stays its own.
        assert_eq!(steer("стоп", Some(false), true), None);
    }

    /// T80.8: "yes" and the word of the button answer the question of a smart task, by voice or typed; paying needs the
    /// button; other words change the task and close the question with nothing done.
    #[test]
    fn t808_words_answer_the_question_of_a_smart_task() {
        let ru = Table::parse(crate::voice::host::table_text("ru")).unwrap();
        let typed = |say: &str, press_only: bool, words: bool| {
            let question = SmartQuestion { ask: "q1".into(), key: Some("voice.confirm.screen_enter_form"), press_only, words, since: std::time::Instant::now() };
            let ctx = Context { smart: true, smart_task: Some(false), smart_question: Some(question), ui_lang: "ru".into(), ..pc("ru") };
            let env = Env { table: &ru, ctx: &ctx, confirm_ms: 8000, dictate: false };
            let (next, effects) = step(&State::idle(), Event::Typed { id: "1".into(), text: say.into() }, 0, &env);
            (next.info().reply_key, effects)
        };
        let answered = |say: &str, press_only, words| typed(say, press_only, words).1.into_iter().filter(|e| matches!(e, Effect::SmartAnswer(..) | Effect::Steer(..))).collect::<Vec<_>>();
        let yes = Effect::SmartAnswer("q1".into(), ToQuestion::Yes);
        let no = Effect::SmartAnswer("q1".into(), ToQuestion::No);
        assert_eq!(answered("да", false, false), [yes.clone()]);
        for say in ["нет", "отмена"] {
            assert_eq!(answered(say, false, false), [no.clone()], "{say}");
        }
        assert!(answered("да", true, false).is_empty());
        assert_eq!(typed("да", true, false).0, Some("voice.reply.smart_press"));
        assert_eq!(answered("сначала сохрани черновик", false, false), [Effect::Steer(Word::Change, "сначала сохрани черновик".into()), no.clone()]);
        assert_eq!(answered("во второй папке", false, true), [Effect::SmartAnswer("q1".into(), ToQuestion::Words("во второй папке".into()))]);
        assert_eq!(answered("стоп", false, false), [Effect::Steer(Word::Stop, "стоп".into()), no]);
        // A phrase that began before the question does not answer it.
        let since = std::time::Instant::now();
        let question = SmartQuestion { ask: "q1".into(), key: None, press_only: false, words: false, since };
        assert!(super::asked_before(Some(question.clone()), Some(since + Duration::from_millis(1))).is_some());
        assert!(super::asked_before(Some(question.clone()), since.checked_sub(Duration::from_millis(1))).is_none());
        assert!(super::asked_before(Some(question), None).is_none());
    }

    /// T80.8 p.11: the card of "press the button ..." takes a typed "yes" and "no"; paying needs the button.
    #[test]
    fn t808_typed_words_answer_the_card_of_a_command() {
        use super::{typed_to_card, ToCard};
        let ru = Table::parse(crate::voice::host::table_text("ru")).unwrap();
        let ctx = Context { ui_lang: "ru".into(), ..pc("ru") };
        let env = Env { table: &ru, ctx: &ctx, confirm_ms: 8000, dictate: false };
        let waits = |press_only, source| {
            let call = screen_question(&crate::voice::screentask::Ask { kind: "press", what: "Отправить".into(), place: "Чат".into(), press_only, slot: 7 });
            step(&State { source: Some(source), ..State::idle() }, Event::Propose { id: "t".into(), call }, 0, &env).0
        };
        let says = |press_only, say: &str| typed_to_card(&waits(press_only, Source::Pc), &ru, &ctx, say);
        for yes in ["да", "Айсана, да", "нажми"] {
            assert_eq!(says(false, yes), Some(ToCard::Yes), "{yes}");
            assert_eq!(says(true, yes), Some(ToCard::PressByHand), "{yes}");
        }
        for no in ["нет", "отмена"] {
            assert_eq!(says(true, no), Some(ToCard::No), "{no}");
        }
        assert_eq!(says(false, "открой блокнот"), Some(ToCard::Other));
        // The card of a phone is answered on the phone; with no card there is nothing to answer.
        let mut phone = waits(false, Source::Pc);
        phone.source = Some(Source::Phone);
        assert_eq!(typed_to_card(&phone, &ru, &ctx, "да"), None);
        assert_eq!(typed_to_card(&State::idle(), &ru, &ctx, "да"), None);
        // The answer closes the card as a press of its button does.
        let card = waits(false, Source::Pc);
        let (next, effects) = step(&card, Event::Confirm { id: "t".into(), yes: true }, 100, &env);
        assert!(!matches!(next.phase, Phase::Confirming { .. }) && effects.iter().any(|e| matches!(e, Effect::Execute(_))), "{effects:?}");
    }

    /// T73.14: "do it for me: open X" is "open X" with no model, over any window; "type in this window" types.
    #[test]
    fn t7314_one_thing_to_open_needs_no_model_and_typing_into_this_window_is_typing() {
        let ru = Table::parse(crate::voice::host::table_text("ru")).unwrap();
        let ctx = pc("ru");
        let env = Env { table: &ru, ctx: &ctx, confirm_ms: 8000, dictate: false };
        let typed = |say: &str| step(&State::idle(), Event::Typed { id: "1".into(), text: say.into() }, 0, &env).1;
        for say in ["сделай за меня: открой Telegram", "Сделай за меня открой телеграм, пожалуйста", "выполни задачу открой Telegram"] {
            assert_eq!(typed(say), typed("открой Telegram"), "{say}");
            assert!(matches!(typed(say).as_slice(), [Effect::Execute(ToolCall::OpenApp { .. })]), "{say}: {:?}", typed(say));
        }
        // A folder by its name stays with the screen helper, which opens it itself, now without the lead-in.
        assert!(matches!(typed("сделай за меня: открой папку Отчёты").as_slice(), [Effect::Execute(ToolCall::ScreenTask { goal: Some(goal), .. })] if goal == "открой папку Отчёты"), "{:?}", typed("сделай за меня: открой папку Отчёты"));
        // More than one thing, or nothing the PC knows: still a task, with the phrase as said.
        for say in ["сделай за меня открой Telegram и напиши маме", "сделай за меня открой Telegram, найди Асета", "сделай за меня открой в телеграме чат с Асетом", "сделай за меня найди билеты в Алматы"] {
            // (A phrase that is cut into commands takes its one consent first, T73.20.)
            assert!(matches!(typed(say).iter().filter(|e| **e != Effect::HoldChain).collect::<Vec<_>>().as_slice(), [Effect::Execute(ToolCall::ScreenTask { .. })]), "{say}: {:?}", typed(say));
        }
        for (say, words) in [("напиши в этом окне привет", "привет"), ("Напечатай в это окно: Буду в семь.", "Буду в семь."), ("сделай за меня: напиши в этом окне добрый день", "добрый день"), ("введи в активном окне 12 500", "12 500")] {
            assert_eq!(into_this_window(say).as_deref(), Some(words), "{say}");
            assert!(matches!(typed(say).as_slice(), [Effect::Execute(ToolCall::TypeText { text })] if text == words), "{say}: {:?}", typed(say));
        }
        for say in ["напиши в этом окне", "напиши маме привет", "найди в этом окне сметы", "открой в этом окне сайт"] {
            assert_eq!(into_this_window(say), None, "{say}");
        }
        assert!(!crate::voice::screentask::here_wanted("напиши в этом окне привет и нажми отправить"));
    }

    /// T73.4: over an open folder the model says what a phrase looks for; fast commands do not wait for it, and without a
    /// folder nothing changes.
    #[test]
    fn t734_over_a_folder_a_search_is_understood_and_fast_commands_stay_fast() {
        use crate::voice::screensearch::{Kind, Search, Wish};
        let ru = Table::parse(crate::voice::host::table_text("ru")).unwrap();
        let ctx = Context { folder_front: true, ..pc("ru") };
        let env = Env { table: &ru, ctx: &ctx, confirm_ms: 8000, dictate: false };
        let typed = |say: &str, env: &Env| step(&State::idle(), Event::Typed { id: "1".into(), text: say.into() }, 0, env);
        for say in ["сделай громче", "который час", "открой Telegram", "следующий трек", "поставь таймер на 5 минут"] {
            assert!(!typed(say, &env).1.iter().any(|e| matches!(e, Effect::AskWish(_))), "{say}");
        }
        // T78.1: over the same folder the words about a running timer are about the timer.
        let tea = crate::voice::timers::Running { id: "t".into(), label: Some("чай".into()), total_sec: 20, ends_at: 20_000 };
        for folder_front in [true, false] {
            let timed = Context { folder_front, timers: vec![tea.clone()], ..pc("ru") };
            let with_timer = Env { ctx: &timed, ..env };
            for say in ["сколько осталось", "сколько осталось?", "сколько осталось до чая", "добавь минуту"] {
                assert!(matches!(typed(say, &with_timer).1.iter().find(|e| matches!(e, Effect::Execute(_) | Effect::AskWish(_))), Some(Effect::Execute(ToolCall::Timers(_)))), "{say}, {folder_front}");
            }
        }
        let (asked, effects) = typed("найди ключи", &env);
        assert_eq!(effects, [Effect::AskWish("найди ключи".into())]);
        let wished = |w| step(&asked, Event::Wished(w), 1, &env).1;
        let search = Search::new("ключи", Some(Kind::Document)).unwrap();
        assert_eq!(wished(Some(Wish::Files(search.clone()))), [Effect::Execute(ToolCall::FolderSearch(search.clone()))]);
        assert!(matches!(wished(Some(Wish::Web("ключи от машины".into()))).as_slice(), [Effect::Execute(ToolCall::OpenUrl { url })] if url.contains("google")));
        assert!(!wished(None).iter().any(|e| matches!(e, Effect::Execute(_))));
        let other = wished(Some(Wish::Other));
        let plain = pc("ru");
        let env = Env { ctx: &plain, ..env };
        assert_eq!(other, typed("найди ключи", &env).1, "non-search falls back to normal command handling");
        assert!(!other.iter().any(|e| matches!(e, Effect::AskWish(_))));
        let ctx = Context { folder_front: true, ..pc("ru") };
        let env = Env { ctx: &ctx, ..env };
        let (asked, _) = typed("не ищи ключи", &env);
        assert!(!step(&asked, Event::Wished(Some(Wish::Files(search))), 1, &env).1.iter().any(|e| matches!(e, Effect::Execute(_))), "a negation finds nothing");
    }

    /// The call a recognised phrase leads to without the model.
    fn without_model(table: &Table, ctx: &Context, say: &str) -> Option<ToolCall> {
        let env = Env { table, ctx, confirm_ms: 8000, dictate: false };
        let listening = State { phase: Phase::Transcribing, id: Some("1".into()), source: Some(Source::Phone), ..State::idle() };
        let (_, effects) = step(&listening, Event::Transcript(Ok(say.to_string())), 0, &env);
        effects.into_iter().find_map(|e| match e {
            Effect::Execute(call) => Some(call),
            _ => None,
        })
    }

    /// Whether the phrase is left to the model, from a fresh request of the PC.
    fn asks_model(table: &Table, ctx: &Context, say: &str) -> bool {
        let env = Env { table, ctx, confirm_ms: 8000, dictate: false };
        let listening = State { phase: Phase::Transcribing, id: Some("1".into()), source: Some(Source::Pc), ..State::idle() };
        let (_, effects) = step(&listening, Event::Transcript(Ok(say.to_string())), 0, &env);
        effects.iter().any(|e| matches!(e, Effect::AskLlm(_) | Effect::AskAgain { .. }))
    }

    /// T70.11: every command the tables write out in full is done without the model.
    #[test]
    fn no_phrase_of_the_tables_needs_the_model() {
        let mut lost = Vec::new();
        for lang in ["ru", "kk", "en"] {
            let text = super::super::host::table_text(lang);
            let raw: serde_json::Value = serde_json::from_str(text).unwrap();
            let table = Table::parse(text).unwrap();
            let mut ctx = pc(lang);
            ctx.pages = vec![crate::voice::tools::PageRef { id: "main".into(), name: "Main".into() }];
            let mut count = 0;
            for intent in raw["intents"].as_array().unwrap() {
                for pattern in intent["patterns"].as_array().unwrap() {
                    for say in Table::expand_raw(&raw, pattern.as_str().unwrap()) {
                        if say.contains('{') {
                            continue;
                        }
                        count += 1;
                        if asks_model(&table, &ctx, &say) {
                            lost.push(format!("{lang} {} {} {say}", intent["tool"].as_str().unwrap(), intent["args"]));
                        }
                    }
                }
            }
            assert!(count > 200, "{lang}: {count}");
        }
        assert!(lost.is_empty(), "{} phrases go to the model:\n{}", lost.len(), lost.join("\n"));
    }

    /// T70.11: what the owner says most often (the phrase journal) and the everyday commands of the tables.
    #[test]
    fn the_most_frequent_commands_need_no_model() {
        let often: &[(&str, &[&str])] = &[
            ("ru", &["сколько времени", "который час", "что есть память", "громче", "тише", "включи музыку", "поставь музыку", "открой калькулятор", "открой браузер", "что ты умеешь", "выключи компьютер через пять минут", "открой настройки", "пауза", "какая сегодня погода", "закрой хром", "поставь громкость пятьдесят", "покажи рабочий стол", "прибавь громкость", "сделай тише", "следующий трек"]),
            ("en", &["what time is it", "open the browser", "open the settings", "how are you", "volume up", "play music", "pause"]),
            ("kk", &["дыбысты елу пайыз", "дыбысты елу пайызға қой", "сағат неше", "дыбысты отыз пайыз", "жарықтықты жетпіс пайыз"]),
        ];
        let mut lost = Vec::new();
        for (lang, said) in often {
            let table = Table::parse(super::super::host::table_text(lang)).unwrap();
            let ctx = pc(lang);
            lost.extend(said.iter().filter(|say| asks_model(&table, &ctx, say)).map(|say| format!("{lang} {say}")));
        }
        assert!(often.iter().map(|o| o.1.len()).sum::<usize>() >= 30);
        assert!(lost.is_empty(), "{lost:?}");
    }

    /// T70.12: English said to the Russian recognition is a command of the English table, and needs no model.
    #[test]
    fn english_written_in_russian_letters_is_the_english_command() {
        use crate::voice::{host, matcher::Table};
        let tables: Vec<(String, std::sync::Arc<Table>)> = ["ru", "en"].iter().map(|l| (l.to_string(), std::sync::Arc::new(Table::parse(host::table_text(l)).unwrap()))).collect();
        let raw: serde_json::Value = serde_json::from_str(host::table_text("en")).unwrap();
        let context = pc("en");
        for (said, ways) in raw["translit"].as_object().unwrap() {
            for way in ways.as_array().unwrap() {
                let way = way.as_str().unwrap();
                assert_eq!(host::translit(way, &tables, false), Some((said.clone(), "en".to_string())), "{way}");
            }
            assert!(!asks_model(&tables[1].1, &context, said), "{said} needs the model");
        }
        assert_eq!(host::translit("включи музыку", &tables, false), None);
        assert_eq!(host::translit("тайм из ит", &tables[..1], false), None, "English is no language of speech here");
    }

    /// T70.12: "what time is it" ends the phrase as soon as "который час" does; more words after it are waited for.
    #[test]
    fn a_written_question_about_the_time_ends_the_phrase_early() {
        let table = Table::parse(super::super::host::table_text("en")).unwrap();
        let ends = |heard: &str| super::super::safety::ends_early(heard, &table, &pc("en"));
        assert!(ends("what time is it") && ends("What time is it?"));
        assert!(!ends("what time is it in london") && !ends("why is it so loud?"));
    }

    /// T70.11: "I saw the" is how the name is heard in English; said in ordinary speech it runs nothing.
    #[test]
    fn i_saw_the_is_a_name_but_not_a_command() {
        let table = Table::parse(super::super::host::table_text("en")).unwrap();
        let forms = table.wake_forms().to_vec();
        assert_eq!(super::super::namecheck::strip("I saw the volume up.", &forms).map(|s| s.trim_end_matches('.').to_lowercase()), Some("volume up".into()));
        for say in ["I saw the movie yesterday", "I saw the new volume of the book", "I saw the door open"] {
            let heard = super::super::namecheck::strip(say, &forms).expect("the name is stripped");
            assert!(without_model(&table, &pc("en"), &heard).is_none(), "{heard}");
            assert!(without_model(&table, &pc("en"), say).is_none(), "{say}");
        }
    }

    /// T70.12 p. 4a: a weak form of the name does a command of the tables said with it, and nothing else.
    #[test]
    fn a_weak_form_of_the_name_needs_a_command() {
        use crate::voice::host::{weak_verdict, WeakName};
        let table = Table::parse(super::super::host::table_text("ru")).unwrap();
        let forms = table.wake_forms().to_vec();
        let verdict = |said: &str| {
            let command = super::super::namecheck::strip(said, &forms).unwrap_or_else(|| said.to_string());
            weak_verdict(said, &command, &forms, &table, &pc("ru"))
        };
        for said in ["Оксана пришла", "а сама не знаю", "асана помогает от боли в спине"] {
            assert_eq!(verdict(said), WeakName::Nothing, "{said}");
        }
        assert_eq!((verdict("асана пауза"), verdict("Асана, громче.")), (WeakName::Command, WeakName::Command));
        for said in ["Айсана, расскажи анекдот", "Ай сана пауза", "Айсанна, пауза", "Aisana, volume up"] {
            assert_eq!(verdict(said), WeakName::Strong, "{said}");
        }
    }

    /// The calls of a phrase in their order, when every command succeeds; and the state at the end.
    fn chain(table: &Table, ctx: &Context, say: &str) -> (Vec<String>, State) {
        let env = Env { table, ctx, confirm_ms: 8000, dictate: false };
        let listening = State { phase: Phase::Transcribing, id: Some("1".into()), source: Some(Source::Phone), ..State::idle() };
        let (mut state, mut effects) = step(&listening, Event::Transcript(Ok(say.to_string())), 0, &env);
        let mut calls = Vec::new();
        while let Some(effect) = effects.pop() {
            let event = match effect {
                Effect::Execute(call) => {
                    calls.push(crate::voice::intent_eval::label(&call));
                    Event::Executed(Ok(String::new()))
                }
                Effect::Settle(_) => Event::Settled(Ok(())),
                _ => continue,
            };
            let (next, more) = step(&state, event, 0, &env);
            (state, effects) = (next, more);
        }
        (calls, state)
    }

    /// T47.4: a phrase that is neither understood nor heard close enough to be done at once is asked about: "yes" does
    /// it, "no" and silence ask for other words. A program is never closed on a guess.
    #[test]
    fn what_is_not_understood_is_asked_as_one_guess() {
        let ru = Table::parse(crate::voice::host::table_text("ru")).unwrap();
        let ctx = pc("ru");
        let env = Env { table: &ru, ctx: &ctx, confirm_ms: 8000, dictate: false };
        assert!(ru.near_commands("отвари telegram").is_empty(), "not near enough to be done at once");
        let start = State { phase: Phase::Thinking, id: Some("1".into()), source: Some(Source::Pc), heard: Some("отвари telegram".into()), ..State::idle() };
        // The model gave nothing.
        let (asked, effects) = step(&start, Event::LlmAnswer(None), 100, &env);
        let Phase::Confirming { call, deadline_ms, .. } = &asked.phase else { panic!("{:?}", asked.phase) };
        assert_eq!((call.key, call.args.get("what").map(String::as_str), *deadline_ms), (Some(key::GUESS), Some("Открой Telegram"), 100 + GUESS_WAIT_MS));
        assert_eq!(effects, [Effect::StartCapture, Effect::ScheduleTick(GUESS_WAIT_MS)]);
        // A spoken "yes".
        let (yes, _) = step(&asked, Event::AudioEnd, 200, &env);
        let (done, effects) = step(&yes, Event::Transcript(Ok("да".into())), 300, &env);
        assert!(matches!(effects.as_slice(), [Effect::StopCapture, Effect::Execute(ToolCall::OpenApp { name, .. })] if name == "Telegram"), "{effects:?}");
        assert!(!done.guessing);
        // "No", and the time running out.
        let key_of = |s: &State| s.reply_key.as_ref().map(|k| k.key);
        let (no, _) = step(&yes, Event::Transcript(Ok("нет".into())), 300, &env);
        assert_eq!(key_of(&no), Some(key::SAY_OTHERWISE));
        let (late, _) = step(&asked, Event::Tick { now_ms: 100 + GUESS_WAIT_MS }, 100 + GUESS_WAIT_MS, &env);
        assert_eq!(key_of(&late), Some(key::SAY_OTHERWISE));
        // Words that are close to nothing: "didn't get" as before.
        let lost = State { heard: Some("какая красивая погода сегодня".into()), ..start.clone() };
        assert_eq!(key_of(&step(&lost, Event::LlmAnswer(None), 100, &env).0), Some(key::DIDNT_GET));
        // A guess of closing is not asked.
        let close = State { heard: Some("закрутка telegram".into()), ..start };
        assert!(!matches!(step(&close, Event::LlmAnswer(None), 100, &env).0.phase, Phase::Confirming { .. }));
    }

    /// T47.5: a command said with a negation does nothing, in every language; the same command without it is done.
    /// The words of a reminder may hold a negation of their own, and "not that one" is a command.
    #[test]
    fn a_negated_command_is_not_done_in_all_11_languages() {
        let rows = [
            ("en", "do not play anything on youtube", "play lofi on youtube"),
            ("ru", "не включай ничего на ютубе", "включи на ютубе lofi"),
            // T68.3: these two are commands only by sound.
            ("ru", "не делай тише", "сделай тише"),
            ("ru", "не делай громче", "сделай громче"),
            ("es", "no subas el volumen", "sube el volumen"),
            ("de", "nicht lauter", "lauter"),
            ("fr", "ne monte pas le son", "monte le son"),
            ("pt", "não aumente o volume", "aumentar volume"),
            ("zh", "别打开discord", "打开discord"),
            ("ja", "discordを開かないで", "discordを開いて"),
            ("kk", "discord ашпа", "discord аш"),
            ("hi", "discord मत खोलो", "discord खोलो"),
            ("ar", "لا تفتح discord", "افتح discord"),
        ];
        let mut wrong = Vec::new();
        for (lang, negated, plain) in rows {
            let table = Table::parse(crate::voice::host::table_text(lang)).unwrap();
            let ctx = pc(lang);
            let (calls, state) = chain(&table, &ctx, negated);
            // Not understood by the tables, the phrase goes to the model, whose answer is held the same way (below).
            if !calls.is_empty() || (state.reply_key.as_ref().map(|k| k.key) != Some(key::WONT) && state.phase != Phase::Thinking) {
                wrong.push(format!("{lang} {negated}: {calls:?} {:?}", state.reply_key.map(|k| k.key)));
            }
            if chain(&table, &ctx, plain).0.is_empty() {
                wrong.push(format!("{lang} {plain}: nothing"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
        let ru = Table::parse(crate::voice::host::table_text("ru")).unwrap();
        // The model reads it as an order: the same answer.
        let env = Env { table: &ru, ctx: &pc("ru"), confirm_ms: 8000, dictate: false };
        let thinking = State { phase: Phase::Thinking, id: Some("1".into()), source: Some(Source::Phone), heard: Some("не включай ничего на ютубе".into()), ..State::idle() };
        let (s, effects) = step(&thinking, Event::LlmAnswer(Some((RawCall { tool: "media".into(), args: json!({ "op": "play_pause" }) }, None))), 0, &env);
        assert_eq!((s.reply_key.map(|k| k.key), effects), (Some(key::WONT), Vec::new()));
        // "Запусти на ютубе клип queen" is a YouTube search and its first video (T43.F).
        assert_eq!(chain(&ru, &pc("ru"), "запусти на ютубе клип queen").0, ["youtube_play"]);
        let en = Table::parse(crate::voice::host::table_text("en")).unwrap();
        assert_eq!(chain(&en, &pc("en"), "could you start a queen video on youtube").0, ["youtube_play"]);
    }

    /// T72.10: the model answers "show the version of Windows" with the load of the processor: a status says only what the phrase names.
    #[test]
    fn a_status_the_phrase_does_not_name_is_not_told() {
        let ru = Table::parse(crate::voice::host::table_text("ru")).unwrap();
        let env = Env { table: &ru, ctx: &pc("ru"), confirm_ms: 8000, dictate: false };
        let ask = |heard: &str, topic: &str| {
            let thinking = State { phase: Phase::Thinking, id: Some("1".into()), source: Some(Source::Pc), heard: Some(heard.into()), retried: true, ..State::idle() };
            step(&thinking, Event::LlmAnswer(Some((RawCall { tool: "status".into(), args: json!({ "topic": topic }) }, None))), 0, &env)
        };
        let (s, effects) = ask("покажи версию программы", "cpu");
        assert_eq!((s.reply_key.map(|k| k.key), effects.iter().any(|e| matches!(e, Effect::Execute(_)))), (Some(key::DIDNT_GET), false));
        for (heard, topic) in [("как там процессор", "cpu"), ("сколько памяти занято", "ram"), ("сколько места на диске", "disk")] {
            assert_ne!(ask(heard, topic).0.reply_key.map(|k| k.key), Some(key::DIDNT_GET), "{heard}");
        }
    }

    /// T47.4: "yes" and "no" to a guess in every language.
    #[test]
    fn a_guess_is_answered_yes_or_no_in_all_11_languages() {
        let rows = [("en", "yes", "no"), ("ru", "да", "нет"), ("es", "sí", "no"), ("de", "ja", "nein"), ("fr", "oui", "non"), ("pt", "sim", "não"), ("zh", "是的", "不"), ("ja", "はい", "いいえ"), ("kk", "иә", "жоқ"), ("hi", "हाँ", "नहीं"), ("ar", "نعم", "لا")];
        for (lang, yes, no) in rows {
            let table = Table::parse(crate::voice::host::table_text(lang)).unwrap();
            let ctx = pc(lang);
            let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
            let guess = Validated { call: ToolCall::Volume(crate::voice::tools::VolumeOp::Up), confirm: true, summary: "Louder?".into(), key: Some(key::GUESS), args: Default::default() };
            let asked = State { phase: Phase::Confirming { call: guess, deadline_ms: 9_000, ear: Ear::Busy }, id: Some("1".into()), source: Some(Source::Pc), guessing: true, ..State::idle() };
            let (_, effects) = step(&asked, Event::Transcript(Ok(yes.into())), 0, &env);
            assert!(effects.iter().any(|e| matches!(e, Effect::Execute(_))), "{lang} {yes}");
            let (said_no, _) = step(&asked, Event::Transcript(Ok(no.into())), 0, &env);
            assert_eq!(said_no.reply_key.map(|k| k.key), Some(key::SAY_OTHERWISE), "{lang} {no}");
        }
    }

    /// T44.2: a request that was done is remembered, "save this as a button" asks, and only a "yes" runs it.
    #[test]
    fn a_chain_that_was_done_can_be_saved_as_a_button() {
        let ru = Table::parse(crate::voice::host::table_text("ru")).unwrap();
        let mut ctx = pc("ru");
        ctx.pages = vec![crate::voice::tools::PageRef { id: "main".into(), name: "Главная".into() }];
        // The chain is done: what it did is remembered, in its order, with what was said.
        let saved = {
            let env = Env { table: &ru, ctx: &ctx, confirm_ms: 8000, dictate: false };
            let listening = State { phase: Phase::Transcribing, id: Some("1".into()), source: Some(Source::Phone), ..State::idle() };
            let (mut state, mut effects) = step(&listening, Event::Transcript(Ok("открой discord и сделай громче".into())), 0, &env);
            let mut saved = Vec::new();
            while let Some(effect) = effects.pop() {
                let event = match effect {
                    Effect::Execute(_) => Event::Executed(Ok(String::new())),
                    Effect::Settle(_) => Event::Settled(Ok(())),
                    Effect::Remember(s) => {
                        saved.push(s);
                        continue;
                    }
                    _ => continue,
                };
                let (next, more) = step(&state, event, 0, &env);
                state = next;
                effects.extend(more);
            }
            assert_eq!(saved.len(), 1, "once, when the whole request is done");
            saved.remove(0)
        };
        assert_eq!(saved.calls.iter().map(crate::voice::intent_eval::label).collect::<Vec<_>>(), ["open_app:Discord", "volume:up"]);
        assert_eq!(saved.said, "открой discord и сделай громче");

        // Nothing was done yet: the answer says so, and no model is asked.
        let ask = |ctx: &Context, say: &str| {
            let env = Env { table: &ru, ctx, confirm_ms: 8000, dictate: false };
            let listening = State { phase: Phase::Transcribing, id: Some("2".into()), source: Some(Source::Phone), ..State::idle() };
            step(&listening, Event::Transcript(Ok(say.into())), 0, &env)
        };
        let key = |s: &State| s.reply_key.as_ref().map(|k| k.key);
        let (state, effects) = ask(&ctx, "сделай кнопку");
        assert_eq!((key(&state), effects), (Some("voice.reply.save_nothing"), Vec::new()));

        // After the chain: a question in the island; a "yes" runs it, and saving is not remembered itself.
        ctx.last_done = Some(saved.clone());
        let (state, effects) = ask(&ctx, "Сохрани это как кнопку.");
        let Phase::Confirming { call, .. } = &state.phase else { panic!("{:?} {effects:?}", state.phase) };
        assert_eq!((call.key, call.args.get("name").map(String::as_str)), (Some("voice.confirm.save_button"), Some("Открой disc…")));
        let env = Env { table: &ru, ctx: &ctx, confirm_ms: 8000, dictate: false };
        let (running, effects) = step(&state, Event::Confirm { id: "2".into(), yes: true }, 1, &env);
        assert!(matches!(effects.as_slice(), [Effect::Execute(ToolCall::SaveButton { page_id, calls, .. })] if page_id == "main" && *calls == saved.calls), "{effects:?}");
        let (done, effects) = step(&running, Event::Executed(Ok(String::new())), 2, &env);
        assert!(matches!(done.phase, Phase::Done(_)) && effects.is_empty(), "{effects:?}");
        let (no, effects) = step(&state, Event::Confirm { id: "2".into(), yes: false }, 1, &env);
        assert_eq!((key(&no), effects), (Some(key::CANCELLED), Vec::new()));

        // The page is full; a command that no action can do.
        ctx.full_pages = vec!["main".into()];
        assert_eq!(key(&ask(&ctx, "сделай кнопку").0), Some("voice.reply.page_full"));
        ctx.full_pages.clear();
        ctx.last_done = Some(crate::voice::savebutton::Saved { calls: vec![ToolCall::MediaPlay], said: "включи музыку".into() });
        assert_eq!(key(&ask(&ctx, "сделай кнопку").0), Some("voice.reply.cant_save"));
    }

    /// T73.13: a card asked about long ago is still not a new one: a "yes" without a number is not taken for it.
    #[test]
    fn t7313_an_old_phone_answers_only_the_first_question_however_long_ago() {
        let ru = table();
        let ctx = Context::default();
        let env = Env { table: &ru, ctx: &ctx, confirm_ms: 8000, dictate: false };
        let ask = || super::screen_question(&crate::voice::screentask::Ask { kind: "press", what: "Send".into(), place: "Chat".into(), press_only: false, slot: 7 });
        let propose = |id: String| step(&State::idle(), Event::Propose { id, call: ask() }, 0, &env).0;
        propose("7313000000000000".into());
        for n in 1..80 {
            propose(format!("73130000000000{n:02}"));
        }
        let again = propose("7313000000000000".into());
        let (after, _) = step(&again, Event::Answer { id: "7313000000000000".into(), yes: true, ask: None }, 1, &env);
        assert!(matches!(after.phase, Phase::Confirming { .. }), "{:?}", after.phase);
    }

    /// T73.10: a late "yes" for an earlier question of the card runs nothing; a phone without numbers answers the first one only.
    #[test]
    fn t7310_an_answer_belongs_to_one_question() {
        let ru = table();
        let ctx = Context::default();
        let env = Env { table: &ru, ctx: &ctx, confirm_ms: 8000, dictate: false };
        let ask = |press_only| super::screen_question(&crate::voice::screentask::Ask { kind: "press", what: "Send".into(), place: "Chat".into(), press_only, slot: 7 });
        let id = "7310000000000001".to_string();
        let answer = |yes, ask: Option<&str>| Event::Answer { id: id.clone(), yes, ask: ask.map(str::to_string) };
        let (first, _) = step(&State::idle(), Event::Propose { id: id.clone(), call: ask(false) }, 0, &env);
        let waits = |s: &State| matches!(s.phase, Phase::Confirming { .. });
        assert!(waits(&first) && !first.ask.is_empty(), "{:?}", first.phase);
        assert!(!waits(&step(&first, answer(true, None), 1, &env).0), "an old phone, the first question");
        let (second, _) = step(&State::idle(), Event::Propose { id: id.clone(), call: ask(false) }, 2, &env);
        assert_ne!(first.ask, second.ask);
        assert!(waits(&step(&second, answer(true, Some(&first.ask)), 3, &env).0), "the answer to the earlier question");
        assert!(waits(&step(&second, answer(false, Some(&first.ask)), 3, &env).0));
        assert!(waits(&step(&second, answer(true, None), 3, &env).0), "an old phone, not the first question");
        assert!(!waits(&step(&second, answer(false, None), 3, &env).0), "no always counts");
        assert!(!waits(&step(&second, answer(true, Some(&second.ask)), 3, &env).0));
        let (hand, _) = step(&State::idle(), Event::Propose { id: "7310000000000002".into(), call: ask(true) }, 4, &env);
        assert!(waits(&step(&hand, Event::Answer { id: "7310000000000002".into(), yes: true, ask: None }, 5, &env).0), "by hand only");
    }
    /// T44.2: the phrase of every language; a command that failed is not remembered.
    #[test]
    fn save_as_a_button_is_heard_in_all_11_languages() {
        let rows = [
            ("en", "save this as a button"),
            ("ru", "сделай кнопку"),
            ("es", "guarda esto como botón"),
            ("de", "speichere das als Taste"),
            ("fr", "enregistre ça comme bouton"),
            ("pt", "salva isso como botão"),
            ("zh", "把这个保存为按钮"),
            ("ja", "これをボタンにして"),
            ("kk", "батырма жаса"),
            ("hi", "इसे बटन के रूप में सहेजो"),
            ("ar", "احفظ هذا كزر"),
        ];
        for (lang, say) in rows {
            let table = Table::parse(crate::voice::host::table_text(lang)).unwrap();
            let (calls, state) = chain(&table, &pc(lang), say);
            assert_eq!((calls.len(), state.reply_key.map(|k| k.key)), (0, Some("voice.reply.save_nothing")), "{lang} {say}");
        }
        let en = table();
        let ctx = ctx();
        let env = Env { table: &en, ctx: &ctx, confirm_ms: 8000, dictate: false };
        let listening = State { phase: Phase::Transcribing, id: Some("1".into()), source: Some(Source::Phone), ..State::idle() };
        let (running, _) = step(&listening, Event::Transcript(Ok("open calculator".into())), 0, &env);
        let (failed, effects) = step(&running, Event::Executed(Err("no".into())), 0, &env);
        assert!(matches!(failed.phase, Phase::Failed(_)) && effects.is_empty(), "{effects:?}");
    }

    /// T43.1: three phrases with two commands in each of the 11 languages, done in their order.
    #[test]
    fn two_commands_of_one_phrase_run_in_their_order_in_all_11_languages() {
        const LOUDER: [&str; 2] = ["open_app:Discord", "volume:up"];
        const NEXT: [&str; 2] = ["open_app:Discord", "media:next"];
        // "Open a program and play music" starts the music in that program.
        const MUSIC: [&str; 2] = ["open_app:Discord", "app_play:Discord"];
        let rows: [(&str, [&str; 3]); 11] = [
            ("en", ["open discord and then louder", "launch discord and play next one", "open discord, then play music"]),
            ("ru", ["Открой Discord и сделай громче.", "открой discord, потом следующий трек", "запусти discord а потом включи музыку"]),
            ("es", ["abre discord y sube el volumen", "abre discord y luego siguiente pista", "inicia discord después pon música"]),
            ("de", ["öffne discord und lauter", "starte discord und dann nächster titel", "öffne discord danach spiel musik"]),
            ("fr", ["ouvre discord et monte le son", "ouvre discord puis piste suivante", "lance discord ensuite mets de la musique"]),
            ("pt", ["abre discord e aumentar volume", "abrir discord depois próxima faixa", "abre discord e então coloca música"]),
            ("zh", ["打开discord然后大点声", "打开discord，并下一首", "启动discord接着播放音乐"]),
            ("ja", ["discordを開いて、そして音量を上げて", "discordを開いてそれから次の曲", "discordを起動してそして音楽をかけて"]),
            ("kk", ["discord аш және дыбысты көтер", "discord аш сосын келесі трек", "discord іске қос содан кейін музыка қос"]),
            ("hi", ["discord खोलो और आवाज़ बढ़ाओ", "discord खोलो फिर अगला गाना", "discord शुरू करो उसके बाद गाना चलाओ"]),
            ("ar", ["افتح discord ثم ارفع الصوت", "افتح discord وبعد ذلك المقطع التالي", "افتح discord وشغل الموسيقى"]),
        ];
        let mut wrong = Vec::new();
        for (lang, phrases) in rows {
            let table = Table::parse(crate::voice::host::table_text(lang)).unwrap();
            for (say, want) in phrases.into_iter().zip([LOUDER, NEXT, MUSIC]) {
                let (calls, state) = chain(&table, &pc(lang), say);
                if calls != want || !matches!(state.phase, Phase::Done(_)) || !state.rest.is_empty() {
                    wrong.push(format!("{lang} {say}: {calls:?} {:?}", state.phase));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
        let ru = Table::parse(crate::voice::host::table_text("ru")).unwrap();
        let (calls, _) = chain(&ru, &pc("ru"), "открой discord и сделай громче, а потом следующий трек");
        assert_eq!(calls, ["open_app:Discord", "volume:up", "media:next"]);
        let (calls, state) = chain(&ru, &pc("ru"), "открой discord и громче и следующий трек и пауза");
        assert!(calls.is_empty(), "more than three: nothing is done");
        assert_eq!(state.reply_key.map(|k| k.key), Some(key::TOO_MANY));
    }

    /// T43.1: music in a program, a song in Spotify and a video of YouTube, in each language.
    #[test]
    fn music_songs_and_videos_are_one_command_in_all_11_languages() {
        let rows: [(&str, [&str; 4]); 11] = [
            ("en", ["play music in discord", "play Spotify and music", "play queen on spotify", "find lofi beats on youtube and play it"]),
            ("ru", ["включи музыку в discord", "включи Spotify и музыку", "включи кино на ютубе в спотифае", "найди на ютубе котиков и включи"]),
            ("es", ["pon música en discord", "pon spotify y música", "pon queen en spotify", "busca lofi en youtube y ponlo"]),
            ("de", ["spiel musik in discord", "spiel spotify und musik", "spiel queen auf spotify", "suche lofi auf youtube und spiel es ab"]),
            ("fr", ["mets de la musique sur discord", "lance spotify et la musique", "mets queen sur spotify", "cherche lofi sur youtube et lance le"]),
            ("pt", ["toca música no discord", "abre spotify e música", "toca queen no spotify", "pesquisa lofi no youtube e toca"]),
            ("zh", ["在discord播放音乐", "打开spotify和音乐", "在spotify播放queen", "在youtube上搜索lofi并播放"]),
            ("ja", ["discordで音楽をかけて", "spotifyと音楽を再生して", "spotifyでqueenをかけて", "youtubeでlofiを検索して再生して"]),
            ("kk", ["discord ішінде музыка қос", "spotify мен музыканы қос", "spotify да queen қос", "ютубтан lofi тауып қос"]),
            ("hi", ["discord में संगीत चलाओ", "spotify और संगीत चलाओ", "spotify पर queen चलाओ", "youtube पर lofi खोजकर चलाओ"]),
            ("ar", ["شغل الموسيقى في discord", "شغل spotify والموسيقى", "شغل queen على spotify", "ابحث عن lofi على يوتيوب وشغله"]),
        ];
        let mut wrong = Vec::new();
        for (lang, [music, and_music, song, video]) in rows {
            let table = Table::parse(crate::voice::host::table_text(lang)).unwrap();
            let call = |say: &str| without_model(&table, &pc(lang), say);
            let ok = [
                (music, matches!(call(music), Some(ToolCall::AppPlay { ref name, query: None, .. }) if name == "Discord")),
                (and_music, matches!(call(and_music), Some(ToolCall::AppPlay { ref name, query: None, .. }) if name == "Spotify")),
                (song, matches!(call(song), Some(ToolCall::AppPlay { ref name, query: Some(_), .. }) if name == "Spotify")),
                (video, matches!(call(video), Some(ToolCall::YoutubePlay { .. }))),
            ];
            wrong.extend(ok.into_iter().filter(|o| !o.1).map(|(say, _)| format!("{lang} {say}: {:?}", call(say))));
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// T75.7: how a task ended, and its question, are not lost while something is listened for: a continuation nobody
    /// has begun gives way; a phrase that is being said, or a request by name, ends first.
    #[test]
    fn t757_the_end_of_a_task_is_not_lost_while_it_listens() {
        let ru = Table::parse(crate::voice::host::table_text("ru")).unwrap();
        let ctx = pc("ru");
        let env = Env { table: &ru, ctx: &ctx, confirm_ms: 8000, dictate: false };
        let to = |s: &State, e: Event| step(s, e, 0, &env);
        let news = || Event::Announce { id: "t".into(), text: "Мышь у тебя, я жду".into(), key: ReplyKey::plain("voice.reply.task_paused"), offer: None };
        let told = |s: &State| (s.phase.clone(), s.reply_key.as_ref().map(|k| k.key));
        let expected = (Phase::Done("Мышь у тебя, я жду".into()), Some("voice.reply.task_paused"));
        let answered = State { phase: Phase::Done("Готово".into()), id: Some("1".into()), source: Some(Source::Pc), ..State::idle() };
        let (waiting, _) = to(&answered, Event::FollowUp { id: "2".into(), window_ms: 4000 });
        // Nobody speaks yet: the result takes its place, the microphone is closed.
        let (shown, effects) = to(&waiting, news());
        assert_eq!(told(&shown), expected);
        assert_eq!(effects, [Effect::StopCapture]);
        // A question of the task too.
        let ask = crate::voice::screentask::Ask { kind: "press", what: "Далее".into(), place: "Программа".into(), press_only: false, slot: 0 };
        let (card, effects) = to(&waiting, Event::Propose { id: "t".into(), call: screen_question(&ask) });
        assert!(matches!(card.phase, Phase::Confirming { .. }) && effects.first() == Some(&Effect::StopCapture), "{:?} {effects:?}", card.phase);
        // Somebody speaks: the phrase is heard out and answered, then the result comes, instead of the next listening.
        let (speaking, _) = to(&waiting, Event::SpeechStarted);
        let (held, effects) = to(&speaking, news());
        assert_eq!((held.phase.clone(), effects), (Phase::Listening, Vec::new()));
        let (heard, _) = to(&held, Event::AudioEnd);
        let (doing, _) = to(&heard, Event::Transcript(Ok("следующий трек".into())));
        let (done, _) = to(&doing, Event::Executed(Ok("OK".into())));
        assert!(matches!(done.phase, Phase::Done(_)) && told(&done) != expected, "their own answer first: {:?}", done.phase);
        for next in [Event::FollowUp { id: "3".into(), window_ms: 4000 }, Event::Reset] {
            let (shown, _) = to(&done, next);
            assert_eq!(told(&shown), expected);
            assert!(to(&shown, Event::Reset).0 == State::idle(), "told once");
        }
        // A request by name or by the key is not interrupted; with nothing said in it, the result comes at once.
        let (listening, _) = to(&State::idle(), Event::Start { id: "4".into(), source: Source::Pc });
        let (held, effects) = to(&listening, news());
        assert_eq!((held.phase.clone(), effects), (Phase::Listening, Vec::new()));
        assert_eq!(told(&to(&held, Event::Cancel).0), expected);
        let (failed, _) = to(&held, Event::NoSpeech);
        assert_eq!(told(&to(&failed, Event::Reset).0), expected);
    }

    /// T76.5: several ended tasks are told one after another, in their order; five wait at most.
    #[test]
    fn t765_several_results_wait_and_each_comes_in_its_turn() {
        let ru = Table::parse(crate::voice::host::table_text("ru")).unwrap();
        let ctx = pc("ru");
        let env = Env { table: &ru, ctx: &ctx, confirm_ms: 8000, dictate: false };
        let to = |s: &State, e: Event| step(s, e, 0, &env);
        let news = |n: u32| Event::Announce { id: format!("t{n}"), text: format!("итог {n}"), key: ReplyKey::plain("voice.reply.task_done"), offer: None };
        let told = |s: &State| match &s.phase {
            Phase::Done(text) => text.clone(),
            other => format!("{other:?}"),
        };
        for (sent, shown) in [(2, vec![1, 2]), (7, vec![3, 4, 5, 6, 7])] {
            let (mut state, _) = to(&State::idle(), Event::Start { id: "4".into(), source: Source::Pc });
            for n in 1..=sent {
                state = to(&state, news(n)).0;
            }
            // Nothing is said in the request: the first comes at once, each next one when the one on show goes.
            state = to(&state, Event::Cancel).0;
            for n in shown {
                assert_eq!(told(&state), format!("итог {n}"));
                state = to(&state, Event::Reset).0;
            }
            assert!(state == State::idle(), "{:?}", state.phase);
        }
        // One that arrives while others still wait goes behind them.
        let (listening, _) = to(&State::idle(), Event::Start { id: "4".into(), source: Source::Pc });
        let two = to(&to(&listening, news(1)).0, news(2)).0;
        let first = to(&two, Event::Cancel).0;
        let more = to(&first, news(3)).0;
        assert_eq!(told(&more), "итог 1");
        let second = to(&more, Event::Reset).0;
        assert_eq!((told(&second), told(&to(&second, Event::Reset).0)), ("итог 2".to_string(), "итог 3".to_string()));
    }

    /// T75.7: a card is answered with the word of its own button, said as the whole phrase; "yes", "no" and "cancel" go
    /// with every card. Another card's word is no answer, and what needs a press by hand is not confirmed by voice.
    #[test]
    fn t757_the_word_of_the_button_answers_its_card() {
        let ru = Table::parse(crate::voice::host::table_text("ru")).unwrap();
        let ctx = pc("ru");
        let env = Env { table: &ru, ctx: &ctx, confirm_ms: 8000, dictate: false };
        let ask = |kind: &'static str, press_only| screen_question(&crate::voice::screentask::Ask { kind, what: "привет".into(), place: "Чат".into(), press_only, slot: 7 });
        let card = |key: Option<&'static str>, kind, press_only| {
            let mut call = ask(kind, press_only);
            call.key = key.or(call.key);
            step(&State::idle(), Event::Propose { id: "1".into(), call }, 0, &env).0
        };
        // What became of the card: Some(true) it was pressed, Some(false) it was refused, None it still waits.
        let said = |from: &State, text: &str| {
            let (next, effects) = step(from, Event::Transcript(Ok(text.into())), 0, &env);
            match next.phase {
                Phase::Confirming { .. } => None,
                _ => Some(effects.iter().any(|e| matches!(e, Effect::Execute(_)))),
            }
        };
        let send = card(None, "send", false);
        for yes in ["отправить", "Отправь.", "отправляй", "отправить, пожалуйста", "пожалуйста отправь", "да"] {
            assert_eq!(said(&send, yes), Some(true), "{yes}");
        }
        for no in ["не отправляй", "не надо", "отмена", "отмени", "нет"] {
            assert_eq!(said(&send, no), Some(false), "{no}");
        }
        for other in ["удалить", "открыть", "отправить всё", "напиши отправить", "пожалуйста"] {
            assert_eq!(said(&send, other), None, "{other}");
        }
        let delete = card(Some("voice.confirm.list_delete"), "press", false);
        assert_eq!((said(&delete, "удали"), said(&delete, "удалить"), said(&delete, "отправить")), (Some(true), Some(true), None));
        let close = card(Some("voice.confirm.close_window"), "press", false);
        assert_eq!((said(&close, "закрывай"), said(&close, "отмена")), (Some(true), Some(false)));
        // Paying, a password, an opening: a press by hand, whatever is said.
        let by_hand = card(None, "open", true);
        assert_eq!((said(&by_hand, "открыть"), said(&by_hand, "да"), said(&by_hand, "отмена")), (None, None, Some(false)));
        // A word said to an earlier card does not answer the next one.
        let old = Event::Spoken { ask: "0000000000000000".into(), text: Ok("отправить".into()) };
        assert!(matches!(step(&send, old, 0, &env).0.phase, Phase::Confirming { .. }));
    }

    /// T43.2: an answer to a request of the PC is followed by a wait for the next command; silence ends it without a
    /// word, speech makes it an ordinary request.
    #[test]
    fn after_an_answer_the_next_command_needs_no_name() {
        let ru = Table::parse(crate::voice::host::table_text("ru")).unwrap();
        let ctx = pc("ru");
        let env = Env { table: &ru, ctx: &ctx, confirm_ms: 8000, dictate: false };
        let to = |s: &State, e: Event| step(s, e, 0, &env);
        let answered = State { phase: Phase::Done("Готово".into()), id: Some("1".into()), source: Some(Source::Pc), actions: true, ..State::idle() };
        assert!(follow_up_after(&answered));
        let (waiting, effects) = to(&answered, Event::FollowUp { id: "2".into(), window_ms: 4000 });
        assert_eq!(effects, [Effect::StartCapture]);
        let info = waiting.info();
        assert_eq!((info.state, info.follow_ms, info.reply.as_deref(), info.actions.is_empty()), ("listening", Some(4000), Some("Готово"), false));
        // Silence.
        assert_eq!(to(&waiting, Event::NoSpeech), (State::idle(), vec![Effect::StopCapture]));
        // Speech: the wait is over, the phrase is recorded and done as any other.
        let (speaking, effects) = to(&waiting, Event::SpeechStarted);
        assert_eq!(effects, [Effect::SpeechHeard]);
        assert!(to(&speaking, Event::SpeechStarted).1.is_empty(), "reported once");
        let info = speaking.info();
        assert_eq!((info.state, info.follow_ms, info.reply), ("listening", None, None));
        let (heard, _) = to(&speaking, Event::AudioEnd);
        let (done, effects) = to(&heard, Event::Transcript(Ok("следующий трек".into())));
        assert!(matches!(effects.as_slice(), [Effect::Execute(ToolCall::Media(_))]) && done.info().follow_ms.is_none(), "{effects:?}");
        // The voice key while it waits: a request of its own.
        let (again, effects) = to(&waiting, Event::Start { id: "3".into(), source: Source::Pc });
        assert_eq!((again.follow, effects), (None, vec![Effect::StopCapture, Effect::StartCapture]));
        // A button under the answer: the answer stays, without another wait.
        let (back, effects) = to(&waiting, Event::FollowEnd);
        assert_eq!((back.phase.clone(), effects), (Phase::Done("Готово".into()), vec![Effect::StopCapture]));
        assert!(!follow_up_after(&back));
        // Only for the PC, and not after a failure, a dictation, a card or a lock.
        let not = [
            State { source: Some(Source::Phone), ..answered.clone() },
            State { phase: Phase::Failed("x".into()), ..answered.clone() },
            State { activity: Some("dictate"), ..answered.clone() },
            State { paste: Some(crate::voice::textops::HINT_COPIED), ..answered.clone() },
            State { no_follow: true, ..answered.clone() },
        ];
        assert!(not.iter().all(|s| !follow_up_after(s)));
        let no_app = State { phase: Phase::Failed("x".into()), reply_key: Some(ReplyKey::with(key::NO_APP, "name", "x")), ..answered };
        assert!(follow_up_after(&no_app), "an unknown program may be said again");
        let (locked, _) = chain(&ru, &ctx, "усыпи компьютер");
        assert!(locked.is_empty(), "sleep asks first: {locked:?}");
    }

    /// T43.2: "thanks", "that is all", "stop" end the conversation at once, in each of the 11 languages.
    #[test]
    fn the_words_of_goodbye_end_a_conversation_in_all_11_languages() {
        let rows: [(&str, [&str; 3]); 11] = [
            ("en", ["Thanks.", "That's all", "stop"]),
            ("ru", ["Спасибо!", "Всё, спасибо", "Айсана, отбой"]),
            ("es", ["Gracias", "Eso es todo", "Basta"]),
            ("de", ["Danke", "Das war's", "Stopp"]),
            ("fr", ["Merci", "C'est tout", "Stop"]),
            ("pt", ["Obrigado", "É só isso", "Chega"]),
            ("zh", ["谢谢", "好了", "停"]),
            ("ja", ["ありがとう", "もういい", "ストップ"]),
            ("kk", ["Рахмет", "Болды", "Тоқта"]),
            ("hi", ["धन्यवाद", "बस इतना ही", "रुको"]),
            ("ar", ["شكرا", "هذا كل شيء", "توقف"]),
        ];
        for (lang, phrases) in rows {
            let table = Table::parse(crate::voice::host::table_text(lang)).unwrap();
            let ctx = pc(lang);
            let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
            let answered = State { phase: Phase::Done("ok".into()), id: Some("1".into()), source: Some(Source::Pc), ..State::idle() };
            let (waiting, _) = step(&answered, Event::FollowUp { id: "2".into(), window_ms: 4000 }, 0, &env);
            let (heard, _) = step(&waiting, Event::AudioEnd, 0, &env);
            for say in phrases.into_iter().chain([""]) {
                let (over, effects) = step(&heard, Event::Transcript(Ok(say.to_string())), 0, &env);
                assert_eq!((over, effects), (State::idle(), Vec::new()), "{lang} {say}");
            }
            let (_, effects) = step(&heard, Event::Transcript(Ok(format!("{} xyzzy plugh", phrases[0]))), 0, &env);
            assert!(!effects.is_empty(), "{lang}: more than a goodbye is a request");
        }
    }

    /// T43.4: "hide" said alone folds the words only while they are open, in each of the 11 languages; the island then
    /// says nothing of its own.
    #[test]
    fn hide_said_alone_folds_open_lyrics_in_all_11_languages() {
        let rows: [(&str, [&str; 4]); 11] = [
            ("en", ["Hide.", "remove it", "collapse", "put it away"]),
            ("ru", ["Убери.", "скрой", "Айсана, спрячь", "сверни"]),
            ("es", ["Quita", "ocúltalo", "esconde", "minimiza"]),
            ("de", ["Ausblenden", "weg damit", "Versteck es", "einklappen"]),
            ("fr", ["Enlève", "cache ça", "masque", "réduis"]),
            ("pt", ["Tira", "esconde isso", "oculta", "recolhe"]),
            ("zh", ["收起来", "隐藏", "关掉", "最小化"]),
            ("ja", ["閉じて", "隠して", "消して", "しまって"]),
            ("kk", ["Алып таста", "жасыр", "жинап қой", "кетір"]),
            ("hi", ["हटाओ", "छुपा दो", "समेटो", "छोटा करो"]),
            ("ar", ["أخف", "أزله", "صغر", "اطو"]),
        ];
        let mut wrong = Vec::new();
        for (lang, phrases) in rows {
            let table = Table::parse(crate::voice::host::table_text(lang)).unwrap();
            let (closed, open) = (pc(lang), Context { lyrics_open: true, ..pc(lang) });
            for say in phrases {
                if without_model(&table, &open, say) != Some(ToolCall::LyricsFold) {
                    wrong.push(format!("{lang} {say}: open -> {:?}", without_model(&table, &open, say)));
                }
                if without_model(&table, &closed, say) == Some(ToolCall::LyricsFold) {
                    wrong.push(format!("{lang} {say}: folded with nothing open"));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
        // With something named the word means what it did.
        let ru = Table::parse(crate::voice::host::table_text("ru")).unwrap();
        let open = Context { lyrics_open: true, ..pc("ru") };
        for say in ["убери текст песни", "сверни окно", "убери молоко из списка покупок", "скрой все окна"] {
            assert_ne!(without_model(&ru, &open, say), Some(ToolCall::LyricsFold), "{say}");
        }
        // The island shows the words (or their end) and no card on top of them; a phone is told.
        let env = Env { table: &ru, ctx: &open, confirm_ms: 8000, dictate: false };
        for (source, silent) in [(Source::Pc, true), (Source::Phone, false)] {
            let heard = State { phase: Phase::Transcribing, id: Some("1".into()), source: Some(source), ..State::idle() };
            let (running, _) = step(&heard, Event::Transcript(Ok("покажи текст песни".into())), 0, &env);
            let (after, _) = step(&running, Event::Executed(Ok("Lyrics shown".into())), 0, &env);
            assert_eq!(after.phase == Phase::Idle, silent, "{source:?}");
        }
    }

    /// T43.1: "and" inside a name cuts nothing, and neither does it inside a text that is typed.
    #[test]
    fn and_inside_a_name_does_not_cut_the_phrase() {
        let ru = Table::parse(crate::voice::host::table_text("ru")).unwrap();
        let ctx = pc("ru");
        for say in ["включи Тома и Джерри на ютубе", "открой Тома и Джерри", "напечатай привет и открой дверь", "найди на ютубе том и джерри и включи"] {
            assert_eq!(crate::voice::chain::split(say, &ru, &ctx), crate::voice::chain::Split::One, "{say}");
        }
        assert!(matches!(without_model(&ru, &ctx, "включи Тома и Джерри на ютубе"), Some(ToolCall::YoutubePlay { ref query }) if query == "тома и джерри"));
    }

    /// T43.1: a command that fails, or a program that does not come, ends the chain with what went wrong; a dangerous
    /// one asks as it does alone.
    #[test]
    fn a_chain_stops_at_a_failure_and_asks_like_a_single_command() {
        let ru = Table::parse(crate::voice::host::table_text("ru")).unwrap();
        let ctx = pc("ru");
        let env = Env { table: &ru, ctx: &ctx, confirm_ms: 8000, dictate: false };
        let listening = State { phase: Phase::Transcribing, id: Some("1".into()), source: Some(Source::Phone), ..State::idle() };
        let (first, effects) = step(&listening, Event::Transcript(Ok("открой discord и сделай громче".into())), 0, &env);
        assert!(matches!(effects.as_slice(), [Effect::HoldChain, Effect::Execute(ToolCall::OpenApp { .. })]));
        let (waiting, effects) = step(&first, Event::Executed(Ok(String::new())), 0, &env);
        assert!(matches!(effects.as_slice(), [Effect::Settle(ToolCall::OpenApp { .. })]), "{effects:?}");
        let (gone, effects) = step(&waiting, Event::Settled(Err("Discord did not open".into())), 0, &env);
        assert!(effects.is_empty() && gone.rest.is_empty());
        assert_eq!((gone.phase.clone(), gone.reply_key.map(|k| k.key)), (Phase::Failed("Discord did not open".into()), Some(key::NOT_OPENED)));
        let (failed, effects) = step(&first, Event::Executed(Err("no".into())), 0, &env);
        assert!(effects.is_empty() && failed.rest.is_empty() && matches!(failed.phase, Phase::Failed(_)));
        // The second command is dangerous: it waits for its "yes".
        let (calls, state) = chain(&ru, &ctx, "открой discord и усыпи компьютер");
        assert_eq!(calls, ["open_app:Discord"]);
        assert!(matches!(state.phase, Phase::Confirming { .. }), "{:?}", state.phase);
    }

    /// T38.F: three phrases "open <program>" with a name heard wrong, in each of the 11 languages.
    #[test]
    fn a_program_with_a_distorted_name_opens_in_all_11_languages() {
        let rows: [(&str, [(&str, &str); 3]); 11] = [
            ("en", [("open spotifi", "Spotify"), ("launch telegramm", "Telegram"), ("start vs code", "Visual Studio Code")]),
            ("ru", [("Открой спотифай.", "Spotify"), ("запусти телеграм", "Telegram"), ("открой вс код", "Visual Studio Code")]),
            ("zh", [("打开 spotifi", "Spotify"), ("打开 diskord", "Discord"), ("启动 vs code", "Visual Studio Code")]),
            ("hi", [("spotifi खोलो", "Spotify"), ("telegramm खोलो", "Telegram"), ("wats app शुरू करो", "WhatsApp")]),
            ("es", [("abre espotifai spotifi", ""), ("abre diskord", "Discord"), ("inicia faierfox", "Firefox")]),
            ("ar", [("افتح spotifi", "Spotify"), ("شغل telegramm", "Telegram"), ("افتح vs code", "Visual Studio Code")]),
            ("fr", [("ouvre spotifaï", "Spotify"), ("lance diskorde", "Discord"), ("ouvre watsap", "WhatsApp")]),
            ("pt", [("abre spotifai", "Spotify"), ("abrir telegran", "Telegram"), ("iniciar discordi", "Discord")]),
            ("de", [("öffne spottifei", "Spotify"), ("starte telegramm", "Telegram"), ("whats up öffnen", "WhatsApp")]),
            ("ja", [("spotifiを開いて", "Spotify"), ("diskordを起動して", "Discord"), ("vs codeを開いて", "Visual Studio Code")]),
            ("kk", [("спотифай аш", "Spotify"), ("телеграм іске қос", "Telegram"), ("дискорд бағдарламасын аш", "Discord")]),
        ];
        let mut wrong = Vec::new();
        for (lang, phrases) in rows {
            let table = Table::parse(crate::voice::host::table_text(lang)).unwrap();
            for (say, app) in phrases {
                let got = match without_model(&table, &pc(lang), say) {
                    Some(ToolCall::OpenApp { name, .. }) => name,
                    _ => String::new(),
                };
                if got != app {
                    wrong.push(format!("{lang} {say}: {got:?} {:?}", table.matches(say)));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
        // The phrase of the report, as it is after the repeats are gone.
        let (ru, ctx) = (Table::parse(crate::voice::host::table_text("ru")).unwrap(), pc("ru"));
        let said = crate::voice::transcript::collapse_command("Открой Spotify. Открой Spotify. Компотрой Spotify.");
        assert!(matches!(without_model(&ru, &ctx, &said), Some(ToolCall::OpenApp { ref name, .. }) if name == "Spotify"));
    }

    /// T38.F: close names are asked about; a name no program has is said, also when the model could not help.
    #[test]
    fn close_names_are_asked_about_and_an_unknown_name_is_told() {
        let table = Table::parse(crate::voice::host::table_text("ru")).unwrap();
        let mut ctx = pc("ru");
        ctx.apps.push(AppRef { name: "Chrome Remote Desktop".into(), program: r"C:\p\crd.exe".into() });
        let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
        let listening = State { phase: Phase::Transcribing, id: Some("1".into()), source: Some(Source::Phone), ..State::idle() };
        let (asked, _) = step(&listening, Event::Transcript(Ok("открой хром".into())), 0, &env);
        let reply = asked.reply_key.unwrap();
        assert_eq!((reply.key, reply.args["a"].as_str(), reply.args["b"].as_str()), (key::WHICH_APP, "Google Chrome", "Chrome Remote Desktop"));
        for answer in [None, Some((RawCall { tool: "open_app".into(), args: serde_json::json!({ "name": "фотошоп" }) }, None))] {
            let (thinking, effects) = step(&listening, Event::Transcript(Ok("открой фотошоп".into())), 0, &env);
            assert!(matches!(effects.as_slice(), [Effect::AskLlm(_)]), "the model may still read it: {effects:?}");
            let (told, _) = step(&thinking, Event::LlmAnswer(answer), 1, &env);
            let reply = told.reply_key.unwrap();
            assert_eq!((reply.key, reply.args["name"].as_str()), (key::NO_APP, "фотошоп"));
        }
        // A program found only by likeness is closed only after a "yes".
        let guessed = validate(&RawCall { tool: "close_app".into(), args: serde_json::json!({ "name": "спатифай" }) }, &ctx);
        assert!(matches!(guessed, Resolved::Ready(ref v) if v.confirm), "{guessed:?}");
    }

    /// T38.F: "read the selected text" and "show / hide the words of the song" in all 11 languages.
    #[test]
    fn reading_the_selection_and_the_lyrics_are_told_in_all_11_languages() {
        let rows = [
            ("en", "Read the selected text.", "Show the song lyrics.", "Hide the song lyrics."),
            ("ru", "Прочитай выделенный текст.", "Покажи текст песни.", "Скрой текст песни."),
            ("zh", "朗读选中的文字。", "显示歌词。", "隐藏歌词。"),
            ("hi", "चुना हुआ टेक्स्ट पढ़कर सुनाओ", "गाने के बोल दिखाओ", "गाने के बोल छिपाओ"),
            ("es", "Lee el texto seleccionado.", "Muestra la letra de la canción.", "Oculta la letra de la canción."),
            ("ar", "اقرأ النص المحدد", "أظهر كلمات الأغنية", "أخف كلمات الأغنية"),
            ("fr", "Lis le texte sélectionné.", "Affiche les paroles de la chanson.", "Masque les paroles de la chanson."),
            ("pt", "Leia o texto selecionado.", "Mostre a letra da música.", "Esconda a letra da música."),
            ("de", "Lies den markierten Text vor.", "Zeig den Songtext an.", "Blende den Songtext aus."),
            ("ja", "選択したテキストを読み上げて", "歌詞を表示して", "歌詞を隠して"),
            ("kk", "Белгіленген мәтінді оқып бер.", "Ән мәтінін көрсет.", "Ән мәтінін жасыр."),
        ];
        let mut wrong = Vec::new();
        for (lang, read, show, hide) in rows {
            let table = Table::parse(crate::voice::host::table_text(lang)).unwrap();
            for (say, want) in [(read, ToolCall::ReadAloud), (show, ToolCall::LyricsWindow { show: true }), (hide, ToolCall::LyricsWindow { show: false })] {
                let got = without_model(&table, &pc(lang), say);
                if got.as_ref() != Some(&want) {
                    wrong.push(format!("{lang} {say}: {got:?}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn the_fixed_answers_of_the_tools_have_a_key_in_the_dictionary() {
        let english = include_str!("../../../../shared/src/i18n/en.ts");
        let found = [
            "Did not find it on the screen", "Not found on the screen", "No other candidates", "Cannot read this window", "No window to look at",
            "Cannot see any buttons in this window", "No guide is running", "A guide is already running", "The assistant could not choose a step",
            "The assistant did not answer", "I do not remember that", "The memory is full: forget something first", "That fact is already there",
            "There is no active window", "There is only one monitor", "Too many timers are running", "That button cannot be added by voice",
        ];
        for text in found {
            let key = executor_key(text).unwrap_or_else(|| panic!("no key: {text}"));
            assert!(english.contains(&format!("\"{key}\"")), "{key} is not in en.ts");
        }
        assert!(english.contains("\"voice.reply.found_here\""));
    }

    #[test]
    fn the_log_of_an_execution_never_holds_its_text() {
        for r in [Ok("My password is hunter2".to_string()), Err("no program called secret-plan".to_string())] {
            let line = executed_line(&r);
            assert!(line == "executed: ok" || line == "executed: error", "{line}");
        }
    }
    use crate::voice::tools::{ActionRef, AppRef};
    use serde_json::json;

    fn table() -> Table {
        Table::parse(include_str!("../../../../shared/voice/en.json")).unwrap()
    }

    fn ctx() -> Context {
        Context {
            actions: vec![ActionRef { id: "lock".into(), name: "Lock".into() }],
            apps: vec![AppRef { name: "Calculator".into(), program: "calc.exe".into() }],
            ..Default::default()
        }
    }

    #[test]
    fn typed_words_take_the_way_of_recognised_words() {
        let (s, fx) = run(vec![Event::Typed { id: "t1".into(), text: "open calculator".into() }]);
        assert_eq!(s.id.as_deref(), Some("t1"));
        assert_eq!(s.source, Some(Source::Pc));
        assert_eq!(s.heard.as_deref(), Some("open calculator"));
        assert!(fx.iter().any(|e| matches!(e, Effect::Execute(_))), "{fx:?}");
        assert!(!fx.contains(&Effect::StartCapture), "no microphone for typed words");
        // Not while another request is in progress.
        let (busy, _) = run(vec![Event::Start { id: "a".into(), source: Source::Pc }, Event::Typed { id: "t2".into(), text: "open calculator".into() }]);
        assert_eq!(busy.id.as_deref(), Some("a"));
    }

    /// Runs `events` from idle; returns the last state and every effect.
    fn run(events: Vec<Event>) -> (State, Vec<Effect>) {
        let (t, c) = (table(), ctx());
        let env = Env { table: &t, ctx: &c, confirm_ms: CONFIRM_TIMEOUT_MS, dictate: false };
        let mut state = State::idle();
        let mut all = Vec::new();
        for (i, e) in events.into_iter().enumerate() {
            let (s, fx) = step(&state, e, 1_000 + i as u64, &env);
            state = s;
            all.extend(fx);
        }
        (state, all)
    }

    fn start(source: Source) -> Event {
        Event::Start { id: "00112233aabbccdd".into(), source }
    }

    fn said(text: &str) -> Event {
        Event::Transcript(Ok(text.into()))
    }

    /// T73.15: "the chat with someone" is no request for the program ChatGPT, by the tables and by the model.
    #[test]
    fn t7315_a_chat_with_someone_opens_no_program() {
        for say in ["открой чат с асетом", "Открой переписку с мамой", "open the chat with Aset", "Асетпен чатты аш", "открой чат асета"] {
            assert!(super::super::guard::chat_words(say).is_some(), "{say}");
        }
        for say in ["открой чат GPT", "открой ChatGPT", "открой чат джи пи ти", "открой чатгпт", "открой калькулятор"] {
            assert!(super::super::guard::chat_words(say).is_none(), "{say}");
        }
        let gpt = || (RawCall { tool: "open_app".into(), args: json!({ "name": "ChatGPT" }) }, None);
        let opens = |say: &str| run(vec![start(Source::Phone), Event::AudioEnd, said(say), Event::LlmAnswer(Some(gpt()))]).1.iter().any(|e| matches!(e, Effect::Execute(ToolCall::OpenApp { .. } | ToolCall::OpenUrl { .. })));
        assert!(!opens("open the chat with Aset"));
        assert!(!opens("open the chat"), "a program that the words do not name");
        assert!(opens("could you get me chat GPT"));
    }

    /// What becomes of `words` said to the PC in this context.
    fn heard_in(c: &Context, words: &str, dictate: bool) -> (State, Vec<Effect>) {
        let t = table();
        let env = Env { table: &t, ctx: c, confirm_ms: CONFIRM_TIMEOUT_MS, dictate };
        let (mut state, mut last) = (State::idle(), Vec::new());
        for (i, e) in [start(Source::Pc), Event::AudioEnd, said(words)].into_iter().enumerate() {
            (state, last) = step(&state, e, 1_000 + i as u64, &env);
        }
        (state, last)
    }

    /// T78.10 p. 4: while a recipe is remembered only "done" and "stop" are taken; nothing else is done, typed or asked.
    #[test]
    fn t7810_a_recording_takes_done_and_stop_only() {
        use crate::voice::tools::GuideCtl;
        let c = Context { guide_running: true, guide_recording: true, ..ctx() };
        for (word, kind) in [("done", GuideCtl::Done), ("stop", GuideCtl::Stop)] {
            for dictate in [false, true] {
                assert_eq!(heard_in(&c, word, dictate).1, [Effect::Execute(ToolCall::GuideControl { kind })], "{word} {dictate}");
            }
        }
        for (words, dictate) in [("next", false), ("back", false), ("volume up", false), ("what is a neutron star", false), ("dear colleagues", true)] {
            let (s, fx) = heard_in(&c, words, dictate);
            assert_eq!((s.reply_key.map(|k| k.key), fx.len()), (Some("voice.reply.recording_first"), 0), "{words}");
            assert!(s.no_follow, "it does not listen on by itself");
        }
        let after = Context { guide_running: false, guide_recording: false, ..ctx() };
        assert!(!heard_in(&after, "volume up", false).1.is_empty());
    }

    /// T78.10 p. 2: a guide that waits changes nothing for the other requests.
    #[test]
    fn t7810_other_requests_are_done_while_a_guide_waits() {
        let waits = Context { guide_running: true, ..ctx() };
        for words in ["volume up", "what is a neutron star"] {
            let (with, without) = (heard_in(&waits, words, false), heard_in(&ctx(), words, false));
            assert_eq!((with.0.phase, with.1), (without.0.phase, without.1), "{words}");
        }
    }

    /// T78.10: the request that begins a guide ends without an answer; the end of the guide is told as before, and waits
    /// for a request that is in progress.
    #[test]
    fn t7810_a_guide_does_not_hold_the_request_that_began_it() {
        let (t, c) = (table(), ctx());
        let env = Env { table: &t, ctx: &c, confirm_ms: CONFIRM_TIMEOUT_MS, dictate: false };
        let call = ToolCall::Guide { goal: "save as pdf".into() };
        let begun = |source| State { phase: Phase::Executing, id: Some("g".into()), source: Some(source), doing: Some(call.clone()), ..State::idle() };
        let (s, _) = step(&begun(Source::Pc), Event::Executed(Ok(QUIET.into())), 1, &env);
        assert_eq!(s.phase, Phase::Idle);
        let (s, _) = step(&begun(Source::Phone), Event::Executed(Ok(QUIET.into())), 1, &env);
        assert_eq!(s.reply_key.map(|k| k.key), Some(key::DONE), "a phone has no island to look at");
        let over = |result: Result<&str, &str>| Event::Finished { id: "g".into(), call: call.clone(), result: result.map(str::to_string).map_err(str::to_string) };
        for (result, key, failed) in [(Ok("Stopped"), "voice.reply.task_stopped", false), (Ok("That is as far as I can guide"), "voice.reply.guide_end", false), (Err("The assistant did not answer"), "", true)] {
            let (s, fx) = step(&State::idle(), over(result), 5, &env);
            assert_eq!((s.id.as_deref(), matches!(s.phase, Phase::Failed(_)), fx.len()), (Some("g"), failed, 0), "{result:?}");
            assert!(key.is_empty() || s.reply_key.is_some_and(|k| k.key == key), "{result:?}");
        }
        // A request is being recorded: it goes on, and the end of the guide comes after it.
        let (listening, _) = step(&State::idle(), start(Source::Pc), 10, &env);
        let (s, _) = step(&listening, over(Ok("Done")), 11, &env);
        assert_eq!((s.phase.clone(), s.held.len()), (Phase::Listening, 1));
        let (s, _) = step(&s, Event::Cancel, 12, &env);
        assert_eq!((s.id.as_deref(), s.held.len()), (Some("g"), 0));
    }

    /// T27.5: while a guide runs, "stop" and "next" are its controls (without the model); otherwise they are ordinary words.
    #[test]
    fn during_a_guide_stop_and_next_are_its_controls() {
        let (t, mut c) = (table(), ctx());
        let go = |c: &Context, phrase: &str| {
            let env = Env { table: &t, ctx: c, confirm_ms: CONFIRM_TIMEOUT_MS, dictate: false };
            let mut state = State::idle();
            let mut all = Vec::new();
            for (i, e) in vec![start(Source::Phone), Event::AudioEnd, said(phrase)].into_iter().enumerate() {
                let (s, fx) = step(&state, e, 1_000 + i as u64, &env);
                state = s;
                all.extend(fx);
            }
            all
        };
        c.guide_running = true;
        assert!(go(&c, "stop").contains(&Effect::Execute(ToolCall::GuideControl { kind: crate::voice::tools::GuideCtl::Stop })));
        assert!(go(&c, "next").contains(&Effect::Execute(ToolCall::GuideControl { kind: crate::voice::tools::GuideCtl::Next })));
        c.guide_running = false;
        assert!(!go(&c, "next").iter().any(|e| matches!(e, Effect::Execute(ToolCall::GuideControl { .. }))), "no guide: not a control");
    }

    /// T23.B: a question the model cannot answer offline asks "search the web?"; the search opens only after a yes.
    #[test]
    fn an_unknown_answer_asks_before_the_web_and_a_calc_reply_is_shown_as_it_is() {
        let ask = RawCall { tool: "ask".into(), args: serde_json::json!({ "question": "bitcoin price today" }) };
        let base = vec![start(Source::Phone), Event::AudioEnd, said("bitcoin price today"), Event::LlmAnswer(Some((ask.clone(), Some("hmm".into()))))];
        let (s, fx) = run(base.clone());
        assert_eq!((s.phase.clone(), fx.last().cloned()), (Phase::Executing, Some(Effect::Execute(ToolCall::Ask { question: "bitcoin price today".into() }))));
        assert_eq!(s.say, None, "the answer is the reply, not the words said with the call");

        let mut asked = base.clone();
        asked.push(Event::Executed(Ok(super::super::ask::web_reply("bitcoin price today"))));
        let (s, _) = run(asked.clone());
        let Phase::Confirming { call, .. } = &s.phase else { panic!("{:?}", s.phase) };
        assert!(call.confirm && call.key == Some("voice.confirm.ask_web"));
        assert!(matches!(&call.call, ToolCall::OpenUrl { url } if url.starts_with("https://www.google.com/search?q=bitcoin")));
        assert_eq!(s.info().state, "confirm");

        let mut no = asked.clone();
        no.push(Event::Confirm { id: "00112233aabbccdd".into(), yes: false });
        assert_eq!(run(no).0.phase, Phase::Done(msg::CANCELLED.into()), "no search without a yes");
        let mut yes = asked;
        yes.push(Event::Confirm { id: "00112233aabbccdd".into(), yes: true });
        let (s, fx) = run(yes);
        assert_eq!(s.phase, Phase::Executing);
        assert!(matches!(fx.last(), Some(Effect::Execute(ToolCall::OpenUrl { .. }))));

        // A status answer keeps its key and numbers, and the model's own words do not replace it (T26.1).
        let st = RawCall { tool: "status".into(), args: serde_json::json!({ "topic": "cpu" }) };
        let answer = crate::voice::status::answer_for(crate::voice::status::Topic::Cpu, &crate::voice::status::Sections { sys: serde_json::json!({ "cpu": 23 }), ..Default::default() }, "en", &crate::assistant::Local::now());
        let events = vec![start(Source::Phone), Event::AudioEnd, said("how is the processor"), Event::LlmAnswer(Some((st, Some("it is fine".into())))), Event::Executed(Ok(crate::voice::status::encode(&answer)))];
        let (s, _) = run(events);
        let i = s.info();
        assert_eq!((s.phase.clone(), i.reply_key, i.reply_args.get("pct").map(String::as_str)), (Phase::Done("Processor: 23% busy".into()), Some("voice.status.cpu"), Some("23")));

        // T26.3: a shown rewrite offers the actions of the PC window; a pasted one (empty result) and a status answer do not.
        let tt = |op: &str| RawCall { tool: "text_transform".into(), args: serde_json::json!({ "op": op }) };
        let (shown, _) = run(vec![start(Source::Pc), Event::AudioEnd, said("hm"), Event::LlmAnswer(Some((tt("summarize"), Some("ok".into())))), Event::Executed(Ok("It is about cats.".into()))]);
        assert_eq!((shown.phase.clone(), shown.info().actions), (Phase::Done("It is about cats.".into()), crate::voice::followup::ACTIONS.to_vec()));
        let (pasted, _) = run(vec![start(Source::Pc), Event::AudioEnd, said("hm"), Event::LlmAnswer(Some((tt("polite"), None))), Event::Executed(Ok(String::new()))]);
        assert!(pasted.info().actions.is_empty());
        let (failed, _) = run(vec![start(Source::Pc), Event::AudioEnd, said("hm"), Event::LlmAnswer(Some((tt("summarize"), None))), Event::Executed(Err(msg::NO_CONTEXT.into()))]);
        assert_eq!((failed.info().reply_key, failed.info().actions.is_empty()), (Some("voice.reply.no_context"), true));

        // The result of arithmetic and a division by zero.
        let sum = RawCall { tool: "calc".into(), args: serde_json::json!({ "expr": "54 умножить на 114" }) };
        let events = vec![start(Source::Phone), Event::AudioEnd, said("hm"), Event::LlmAnswer(Some((sum, Some("hmm".into())))), Event::Executed(Ok("54 × 114 = 6156".into()))];
        assert_eq!(run(events).0.phase, Phase::Done("54 × 114 = 6156".into()));
        let zero = RawCall { tool: "calc".into(), args: serde_json::json!({ "expr": "5 / 0" }) };
        let events = vec![start(Source::Phone), Event::AudioEnd, said("hm"), Event::LlmAnswer(Some((zero, None))), Event::Executed(Err(msg::DIV_ZERO.into()))];
        let (s, _) = run(events);
        assert_eq!((s.phase.clone(), s.info().reply_key), (Phase::Failed(msg::DIV_ZERO.into()), Some("voice.reply.div_zero")));
    }

    #[test]
    fn what_is_read_from_the_pc_is_the_reply_not_the_words_of_the_model() {
        for tool in [ToolCall::DayBrief, ToolCall::RemindersShow, ToolCall::ListShow { list: "Shopping".into() }, ToolCall::MemoryTop] {
            let (mut s, env_table) = (State::idle(), (table(), ctx()));
            s.say = Some("It is 14:32.".into());
            let running = executing(s, &Validated { call: tool.clone(), confirm: false, summary: String::new(), key: None, args: Default::default() }).0;
            let env = Env { table: &env_table.0, ctx: &env_table.1, confirm_ms: CONFIRM_TIMEOUT_MS, dictate: false };
            let (done, _) = step(&running, Event::Executed(Ok("The facts of the PC".into())), 5, &env);
            assert_eq!(done.phase, Phase::Done("The facts of the PC".into()), "{tool:?}");
        }
    }

    #[test]
    fn a_phone_recording_without_sound_says_so_and_is_not_recognised() {
        let (phone, pc) = (Some(Source::Phone), Some(Source::Pc));
        for silent in [Vec::new(), vec![1u8; 100], vec![0u8; 64_000]] {
            assert_eq!(audio_end_or_no_audio(Event::AudioEnd, phone, &silent), Event::NoAudio, "{} bytes", silent.len());
            assert_eq!(audio_end_or_no_audio(Event::AudioEnd, pc, &silent), Event::AudioEnd, "the PC has its own rule");
        }
        assert_eq!(audio_end_or_no_audio(Event::AudioEnd, phone, &[1u8; 3200]), Event::AudioEnd);
        assert_eq!(audio_end_or_no_audio(Event::Cancel, phone, &[]), Event::Cancel);
        let (t, c) = (table(), ctx());
        let env = Env { table: &t, ctx: &c, confirm_ms: CONFIRM_TIMEOUT_MS, dictate: false };
        let (listening, _) = step(&State::idle(), start(Source::Phone), 1, &env);
        let (said, effects) = step(&listening, Event::NoAudio, 2, &env);
        assert_eq!((said.info().reply_key, effects), (Some("voice.reply.no_audio"), vec![Effect::StopCapture]));
    }

    #[test]
    fn a_recording_without_speech_is_not_sent_to_the_recognizer() {
        assert_eq!(audio_end_or_no_speech(Event::AudioEnd, Some(0)), Event::NoSpeech);
        assert_eq!(audio_end_or_no_speech(Event::AudioEnd, Some(300)), Event::AudioEnd);
        assert_eq!(audio_end_or_no_speech(Event::AudioEnd, None), Event::AudioEnd);
        let (s, fx) = run(vec![start(Source::Pc), audio_end_or_no_speech(Event::AudioEnd, Some(0))]);
        assert_eq!(s.phase, Phase::Failed(msg::NO_SPEECH.into()));
        assert!(!fx.contains(&Effect::Transcribe));
    }

    #[test]
    fn ten_seconds_of_zeros_end_a_command_and_a_dictation_by_the_silence_timer() {
        // T35.1: what the host does with the chunks of the PC microphone, for a headset that sends zeros.
        use crate::voice::endpoint::Verdict;
        let (t, c) = (table(), ctx());
        for dictate in [false, true] {
            let env = Env { table: &t, ctx: &c, confirm_ms: CONFIRM_TIMEOUT_MS, dictate };
            let (mut state, _) = step(&State::idle(), start(Source::Pc), 0, &env);
            let mut ended = None;
            for (i, fed) in crate::voice::mic::zeros_of_a_gated_headset(10).iter().enumerate() {
                let event = match fed.verdict {
                    Verdict::Continue => continue,
                    Verdict::End => Event::AudioEnd,
                    Verdict::NoSpeech => Event::NoSpeech,
                };
                if state.phase == Phase::Listening {
                    ended = Some((i, event.clone()));
                    state = step(&state, event, 100 * i as u64, &env).0;
                }
            }
            assert_eq!(ended, Some((49, Event::NoSpeech)), "dictate={dictate}: after 5 s, as in a quiet room");
            assert_eq!((state.phase.clone(), state.info().reply_key), (Phase::Failed(msg::NO_SPEECH.into()), Some("voice.reply.no_speech")), "dictate={dictate}");
        }
    }

    #[test]
    fn repeated_presses_always_end_in_idle() {
        // Failed -> Start during the result -> NoSpeech -> Reset -> Idle; five times in a row.
        let mut events = Vec::new();
        for _ in 0..5 {
            events.extend([start(Source::Pc), Event::NoSpeech, start(Source::Pc), Event::NoSpeech, Event::Reset]);
        }
        let (s, _) = run(events);
        assert_eq!(s.phase, Phase::Idle);
        assert_eq!(s.id, None);
        // A stale Reset after a new Start changes nothing; the session goes on.
        let (s, _) = run(vec![start(Source::Pc), Event::NoSpeech, start(Source::Pc), Event::Reset]);
        assert_eq!(s.phase, Phase::Listening);
    }

    /// T75.8 p.11: what the PC itself answers never reaches a Russian request as English text without a key.
    #[test]
    fn t758_an_english_answer_without_a_key_does_not_pass() {
        use crate::voice::tools::GuideCtl;
        use crate::voice::{winops, worded};
        let act = || ToolCall::UiAct { target: Some("send".into()), action: crate::voice::screenhelp::UiAction::Click };
        let list = || crate::assistant::ListView { id: "1".into(), name: "покупки".into(), items: Vec::new() };
        let replies: Vec<(ToolCall, String)> = vec![
            (act(), "Pressed".into()),
            (act(), "Scrolled".into()),
            (act(), "Tab closed".into()),
            (ToolCall::GuideControl { kind: GuideCtl::Next }, "OK".into()),
            (ToolCall::Guide { goal: "цель".into() }, "Done".into()),
            (ToolCall::Guide { goal: "цель".into() }, "Stopped".into()),
            (ToolCall::Guide { goal: "цель".into() }, "That is as far as I can guide".into()),
            (ToolCall::GuideRecord { goal: "цель".into() }, worded::recipe_saved("цель")),
            (ToolCall::WhichMonitor, winops::monitor_text(1, 2)),
            (ToolCall::Timers(TimerOp::Set { seconds: 300, label: None }), worded::timer_set(300, None)),
            (ToolCall::RemindersShow, worded::reminders(&[], &crate::assistant::Local::now(), "ru")),
            (ToolCall::ListShow { list: "покупки".into() }, worded::list_shown(&list())),
            (ToolCall::ListAdd { list: "покупки".into(), item: "хлеб".into() }, worded::list_added("покупки")),
            (ToolCall::ListRemove { list: "покупки".into(), item: Some("хлеб".into()) }, worded::list_removed("хлеб", "покупки")),
            (ToolCall::ListRemove { list: "покупки".into(), item: None }, worded::list_deleted("покупки")),
            (ToolCall::SwitchApp { name: "Блокнот".into(), program: "notepad.exe".into() }, worded::switched("Блокнот")),
            (ToolCall::CloseApp { name: "Блокнот".into(), program: "notepad.exe".into() }, worded::closing("Блокнот")),
            (ToolCall::DayBrief, worded::brief_none()),
        ];
        let (t, c) = (table(), ctx());
        let env = Env { table: &t, ctx: &c, confirm_ms: CONFIRM_TIMEOUT_MS, dictate: false };
        for (call, reply) in replies {
            let call = Validated { call, confirm: false, summary: "x".into(), key: None, args: Default::default() };
            let (mut s, _) = executing(State::idle(), &call);
            s.heard = Some("сделай это".into());
            let (s, _) = step(&s, Event::Executed(Ok(reply.clone())), 1, &env);
            let info = s.info();
            assert!(info.reply_key.is_some(), "{reply:?} -> {:?}", info.reply);
            assert!(info.reply.as_deref().is_some_and(|r| !r.starts_with('\u{1}')), "{:?}", info.reply);
        }
        // A model's answer is not touched, even when it is one of these words.
        let asked = Validated { call: ToolCall::Ask { question: "?".into() }, confirm: false, summary: "x".into(), key: None, args: Default::default() };
        let (s, _) = executing(State::idle(), &asked);
        assert_eq!(step(&s, Event::Executed(Ok("Pressed".into())), 1, &env).0.info().reply_key, None);
    }

    /// T75.8 p.9: "напечатаю отчёт завтра" said without the name, while a continuation is waited for, is talk in the room.
    #[test]
    fn t758_i_will_type_in_the_follow_up_window_is_no_command() {
        let phrase = "Напечатаю отчёт завтра";
        let typed = |fx: &[Effect]| fx.iter().any(|e| matches!(e, Effect::Execute(_)));
        // After the name or the hotkey it is the misheard "напечатай", as before.
        let (_, fx) = run(vec![start(Source::Pc), Event::AudioEnd, said(phrase)]);
        assert!(typed(&fx), "{fx:?}");
        let (s, fx) = run(vec![start(Source::Pc), Event::AudioEnd, said("volume up"), Event::Executed(Ok("Done".into())), Event::FollowUp { id: "2".into(), window_ms: 4000 }, Event::AudioEnd]);
        assert!(s.follow.is_some(), "{s:?}");
        let (t, c) = (table(), ctx());
        let env = Env { table: &t, ctx: &c, confirm_ms: CONFIRM_TIMEOUT_MS, dictate: false };
        let (after, more) = step(&s, said(phrase), 9_000, &env);
        assert!(!more.iter().any(|e| matches!(e, Effect::Execute(_) | Effect::AskLlm(..))), "{more:?} {fx:?}");
        assert_eq!(after.phase, Phase::Idle);
    }

    #[test]
    fn a_running_call_that_waits_for_the_model_says_loading_and_goes_on() {
        let call = |call: ToolCall| Validated { call, confirm: false, summary: "x".into(), key: None, args: Default::default() };
        let (s, _) = executing(State::idle(), &call(ToolCall::FindOnScreen { query: Some("file".into()) }));
        assert_eq!(s.info().state, "thinking");
        let (t, c) = (table(), ctx());
        let env = Env { table: &t, ctx: &c, confirm_ms: CONFIRM_TIMEOUT_MS, dictate: false };
        let (s, fx) = step(&s, Event::ModelLoading, 1, &env);
        assert_eq!((s.phase.clone(), s.info().state, s.info().executing, fx.len()), (Phase::Executing, "loading", false, 0));
        // The long watchdog of a request does not end a call that is running.
        assert_eq!(step(&s, Event::Watchdog, 2, &env).0.phase, Phase::Executing);
        let (s, _) = step(&s, Event::ModelReady, 3, &env);
        assert_eq!(s.info().state, "thinking");
        let (s, _) = step(&s, Event::Executed(Ok("Here: File".into())), 4, &env);
        assert_eq!(s.info().reply_key, Some("voice.reply.found_here"));
        // A new call starts without the mark.
        let mut waiting = State::idle();
        waiting.model_wait = true;
        assert_eq!(executing(waiting, &call(ToolCall::DayBrief)).0.info().state, "thinking");
    }

    #[test]
    fn a_phone_request_walks_record_recognise_match_execute() {
        let (s, fx) = run(vec![start(Source::Phone), Event::AudioEnd, said("volume up")]);
        assert_eq!(s.phase, Phase::Executing);
        assert_eq!(s.heard.as_deref(), Some("volume up"));
        assert_eq!(fx, [Effect::StopCapture, Effect::Transcribe, Effect::Execute(ToolCall::Volume(crate::voice::tools::VolumeOp::Up))]);
        let (s, _) = run(vec![start(Source::Phone), Event::AudioEnd, said("volume up"), Event::Executed(Ok("Done".into()))]);
        assert_eq!(s.phase, Phase::Done("Done".into()));
        let info = s.info();
        assert_eq!((info.state, info.reply.as_deref(), info.source), ("done", Some("Done"), Some(Source::Phone)));
    }

    #[test]
    fn a_dictated_phrase_is_typed_as_it_is_even_when_it_sounds_like_a_command() {
        let (t, c) = (table(), ctx());
        let env = Env { table: &t, ctx: &c, confirm_ms: CONFIRM_TIMEOUT_MS, dictate: true };
        let (s, _) = step(&State::idle(), start(Source::Phone), 1, &env);
        let (s, _) = step(&s, Event::AudioEnd, 2, &env);
        let (s, fx) = step(&s, said("volume up"), 3, &env);
        assert_eq!(s.phase, Phase::Executing);
        assert_eq!(fx, [Effect::Execute(ToolCall::TypeText { text: "volume up".into() })]);
    }

    #[test]
    fn the_pill_knows_a_dictation_and_a_look_at_the_screen_while_they_run() {
        let (t, c) = (table(), ctx());
        let dictating = Env { table: &t, ctx: &c, confirm_ms: CONFIRM_TIMEOUT_MS, dictate: true };
        let (s, _) = step(&State::idle(), start(Source::Pc), 1, &dictating);
        assert_eq!(s.info().activity, Some("dictate"));
        let (s, _) = step(&s, Event::AudioEnd, 2, &dictating);
        let (s, _) = step(&s, said("hello there"), 3, &dictating);
        assert_eq!(s.phase, Phase::Executing, "typed");
        let (s, _) = step(&s, Event::Executed(Ok(String::new())), 4, &dictating);
        assert_eq!((s.info().state, s.info().activity), ("done", None), "the label goes with the end of the request");
        let ordinary = Env { table: &t, ctx: &c, confirm_ms: CONFIRM_TIMEOUT_MS, dictate: false };
        assert_eq!(step(&State::idle(), start(Source::Pc), 1, &ordinary).0.info().activity, None);
        // The screen: the call that looks at it marks the request, any other call does not.
        let call = |call: ToolCall| Validated { call, confirm: false, summary: "x".into(), key: None, args: Default::default() };
        let (s, fx) = executing(State::idle(), &call(ToolCall::ScreenAsk { question: "what is this".into() }));
        assert_eq!((s.phase.clone(), s.info().state, s.info().activity), (Phase::Executing, "thinking", Some("screen")));
        assert_eq!(fx.len(), 1);
        assert_eq!(executing(State::idle(), &call(ToolCall::DayBrief)).0.info().activity, None);
        // It is part of the section the phone gets only while it runs.
        assert_eq!(serde_json::to_value(s.info()).unwrap()["activity"], "screen");
        assert!(serde_json::to_value(State::idle().info()).unwrap().get("activity").is_none());
    }

    #[test]
    fn the_fixed_failures_of_the_text_tools_carry_their_i18n_keys() {
        let (t, c) = (table(), ctx());
        let env = Env { table: &t, ctx: &c, confirm_ms: CONFIRM_TIMEOUT_MS, dictate: false };
        let mut s = State::idle();
        s.phase = Phase::Executing;
        let (s, _) = step(&s, Event::Executed(Err(msg::SELECT_FIRST.into())), 5, &env);
        assert_eq!((s.phase.clone(), s.info().reply_key), (Phase::Failed("Select text first".into()), Some("voice.reply.select_text")));
        let mut s = State::idle();
        s.phase = Phase::Executing;
        let (s, _) = step(&s, Event::Executed(Err("something else".into())), 5, &env);
        assert_eq!(s.info().reply_key, Some("voice.reply.task_failed"), "T73.24: free text is not shown as it is");
    }

    /// T73.24: every reason a single command can end with has words of its own in all the dictionaries.
    #[test]
    fn t7324_no_single_command_ends_with_an_english_sentence() {
        use crate::voice::shellguard as shell;
        let dictionaries = [
            include_str!("../../../../shared/src/i18n/ar.ts"),
            include_str!("../../../../shared/src/i18n/de.ts"),
            include_str!("../../../../shared/src/i18n/en.ts"),
            include_str!("../../../../shared/src/i18n/es.ts"),
            include_str!("../../../../shared/src/i18n/fr.ts"),
            include_str!("../../../../shared/src/i18n/hi.ts"),
            include_str!("../../../../shared/src/i18n/ja.ts"),
            include_str!("../../../../shared/src/i18n/kk.ts"),
            include_str!("../../../../shared/src/i18n/pt.ts"),
            include_str!("../../../../shared/src/i18n/ru.ts"),
            include_str!("../../../../shared/src/i18n/zh.ts"),
        ];
        let known = [
            shell::NO_FIELD.to_string(),
            shell::NO_COMMAND_LINE.to_string(),
            shell::PROTECTED_WINDOW.to_string(),
            crate::voice::screentask::PROTECTED_PROGRAM.to_string(),
            format!("{}Reports", shell::NO_SUCH_FOLDER),
            format!("{}a, b", shell::WHICH_FOLDER),
            "Notepad did not open".to_string(),
            "The window changed, nothing was pressed".to_string(),
            "The window changed, nothing was typed".to_string(),
            "The window changed, nothing was read".to_string(),
            "Cannot read this window".to_string(),
            "No window to look at".to_string(),
            "Cannot see any buttons in this window".to_string(),
            "It is not on the screen any more".to_string(),
            "Did not find it on the screen".to_string(),
            "Not found on the screen".to_string(),
            "No other candidates".to_string(),
            "Nothing to scroll".to_string(),
            "The numbers are gone: say \"show numbers\" again".to_string(),
            "There is no such number".to_string(),
            "Only showing: say \"you may press\" to let me type".to_string(),
            "Nothing to read: select some text first".to_string(),
            "A task is already running".to_string(),
            "The screen help is not ready".to_string(),
            "No guide is running".to_string(),
            "There is no active window".to_string(),
            crate::voice::permit::STOPPED.to_string(),
            crate::voice::permit::PERSON.to_string(),
        ];
        let (t, c) = (table(), ctx());
        let env = Env { table: &t, ctx: &c, confirm_ms: CONFIRM_TIMEOUT_MS, dictate: false };
        for why in &known {
            let mut s = State::idle();
            s.phase = Phase::Executing;
            let (s, _) = step(&s, Event::Executed(Err(why.clone())), 5, &env);
            let key = s.info().reply_key.unwrap_or_else(|| panic!("{why}: shown as it is"));
            assert_ne!(key, "voice.reply.task_failed", "{why}: a known reason says what it is");
            for dictionary in dictionaries {
                assert!(dictionary.contains(&format!("\"{key}\":")), "{why}: {key} is missing in a dictionary");
            }
        }
        for dictionary in dictionaries {
            assert!(dictionary.contains("\"voice.reply.task_failed\":"));
        }
        // A command of the table whose arguments are refused: the refusal is English, so it is never put into the reply.
        let ru = Table::parse(crate::voice::host::table_text("ru")).unwrap();
        let ctx = pc("ru");
        let env = Env { table: &ru, ctx: &ctx, confirm_ms: CONFIRM_TIMEOUT_MS, dictate: false };
        let (asked, _) = step(&State::idle(), Event::Typed { id: "1".into(), text: "таймер на 2000 минут".into() }, 0, &env);
        let (s, _) = step(&asked, Event::LlmAnswer(None), 1, &env);
        let info = s.info();
        assert_eq!((info.reply_key, info.reply_args.is_empty()), (Some("voice.reply.task_failed"), true), "{:?}", info.reply);
    }

    /// T73.24: an order to type is typed as it was said, with no model; what has another meaning keeps it.
    #[test]
    fn t7324_an_order_to_type_is_typed_as_said() {
        let ru = Table::parse(crate::voice::host::table_text("ru")).unwrap();
        let ctx = pc("ru");
        let env = Env { table: &ru, ctx: &ctx, confirm_ms: 8000, dictate: false };
        let typed = |say: &str| step(&State::idle(), Event::Typed { id: "1".into(), text: say.into() }, 0, &env).1;
        for (say, words) in [
            ("Напечатай привет, как дела?", "привет, как дела?"),
            ("напечатать Буду в семь.", "Буду в семь."),
            ("Напечатай-ка: сдам отчёт в 5", "сдам отчёт в 5"),
            ("Напечатайте, пожалуйста, это письмо", "пожалуйста, это письмо"),
            ("напиши Асету привет", "Асету привет"),
            ("Введите — Мади Сеит", "Мади Сеит"),
            ("набери +7 700 000 00 00", "+7 700 000 00 00"),
            ("написать -5 градусов и открой дверь", "-5 градусов и открой дверь"),
        ] {
            let effects = typed(say);
            assert!(matches!(effects.as_slice(), [Effect::Execute(ToolCall::TypeText { text })] if text == words), "{say}: {effects:?}");
        }
        for say in ["напиши вежливее", "напечатай документ", "напиши-ка вежливее", "напиши ответ"] {
            assert!(!typed(say).iter().any(|e| matches!(e, Effect::Execute(ToolCall::TypeText { .. }))), "{say}: {:?}", typed(say));
        }
        for say in ["напиши в ватсапе что я еду", "напиши в телеграме Асету буду в пять"] {
            assert!(matches!(typed(say).as_slice(), [Effect::Execute(ToolCall::ScreenTask { .. })]), "{say}: {:?}", typed(say));
        }
    }

    /// T34.3: a result that was not pasted is shown whole on the PC, cut for the protocol, without a phrase over it.
    #[test]
    fn a_result_that_was_not_pasted_is_a_card_with_its_text() {
        let (t, c) = (table(), ctx());
        let env = Env { table: &t, ctx: &c, confirm_ms: CONFIRM_TIMEOUT_MS, dictate: false };
        let mut s = State::idle();
        s.phase = Phase::Executing;
        s.say = Some("Done".into());
        let long = "word ".repeat(100);
        let reply = crate::voice::textops::card(crate::voice::textops::HINT_COPIED, &long);
        let (s, _) = step(&s, Event::Executed(Ok(reply)), 5, &env);
        let info = s.info();
        assert_eq!((info.state, info.reply_key, info.reply.as_deref().map(|r| r.chars().count())), ("done", None, Some(MAX_TEXT)));
        assert_eq!(info.card.as_ref().map(|(h, text)| (*h, text.as_str())), Some(("copied", long.as_str())));
        let pill = crate::voice::host::pill_payload(&info, &[], 0.0);
        assert_eq!((pill["pasteHint"].as_str(), pill["reply"].as_str()), (Some("copied"), Some(long.as_str())));
        assert!(serde_json::to_value(&info).unwrap().get("card").is_none(), "the phones get the protocol only");
    }

    #[test]
    fn the_model_may_remember_a_fact_only_after_an_explicit_phrase() {
        let (t, c) = (table(), ctx());
        let env = Env { table: &t, ctx: &c, confirm_ms: CONFIRM_TIMEOUT_MS, dictate: false };
        let ask = |heard: &str| {
            let mut s = State::idle();
            s.phase = Phase::Thinking;
            s.heard = Some(heard.into());
            let call = RawCall { tool: "memory_add".into(), args: serde_json::json!({ "text": "Aigerim is my wife" }) };
            step(&s, Event::LlmAnswer(Some((call, None))), 5, &env)
        };
        let (s, fx) = ask("remember that Aigerim is my wife");
        assert_eq!((s.phase, fx), (Phase::Executing, vec![Effect::Execute(ToolCall::MemoryAdd { text: "Aigerim is my wife".into() })]));
        let (s, fx) = ask("Aigerim called me yesterday");
        assert_eq!((s.phase, fx.is_empty()), (Phase::Failed(msg::DIDNT_GET.into()), true), "no cue: the model learns nothing by itself");
    }

    #[test]
    fn a_long_dictation_is_pasted_through_the_clipboard() {
        let (t, c) = (table(), ctx());
        let env = Env { table: &t, ctx: &c, confirm_ms: CONFIRM_TIMEOUT_MS, dictate: true };
        let (s, _) = step(&State::idle(), start(Source::Pc), 1, &env);
        let (s, _) = step(&s, Event::AudioEnd, 2, &env);
        let long = "word ".repeat(80);
        let (s, fx) = step(&s, said(long.trim()), 3, &env);
        assert_eq!(s.phase, Phase::Executing);
        assert_eq!(fx, [Effect::Execute(ToolCall::PasteText { text: long.trim().to_string() })]);
    }

    #[test]
    fn the_pc_microphone_is_started_only_for_pc_requests() {
        assert_eq!(run(vec![start(Source::Pc)]).1, [Effect::StartCapture]);
        assert!(run(vec![start(Source::Phone)]).1.is_empty());
    }

    #[test]
    fn a_risky_tool_waits_for_confirmation_and_runs_only_after_yes() {
        let (s, fx) = run(vec![start(Source::Phone), Event::AudioEnd, said("sleep computer")]);
        assert!(matches!(s.phase, Phase::Confirming { .. }));
        assert!(!fx.iter().any(|e| matches!(e, Effect::Execute(_))), "nothing runs before the answer");
        assert!(fx.contains(&Effect::ScheduleTick(crate::voice::safety::confirm_ms())));
        let info = s.info();
        assert_eq!((info.state, info.confirm.map(|c| c.text)), ("confirm", Some("Put the computer to sleep".to_string())));

        let (s, fx) = run(vec![start(Source::Phone), Event::AudioEnd, said("sleep computer"), Event::Confirm { id: "00112233aabbccdd".into(), yes: true }]);
        assert_eq!(s.phase, Phase::Executing);
        assert!(fx.iter().any(|e| matches!(e, Effect::Execute(ToolCall::System(_)))));
    }

    #[test]
    fn no_or_a_timeout_cancels_without_running() {
        let go = || vec![start(Source::Phone), Event::AudioEnd, said("sleep computer")];
        let mut no = go();
        no.push(Event::Confirm { id: "00112233aabbccdd".into(), yes: false });
        let (s, fx) = run(no);
        assert_eq!(s.phase, Phase::Done(msg::CANCELLED.into()));
        assert!(!fx.iter().any(|e| matches!(e, Effect::Execute(_))));

        // Timeout: a tick before the deadline changes nothing, a tick after it cancels.
        let (t, c) = (table(), ctx());
        let env = Env { table: &t, ctx: &c, confirm_ms: 10_000, dictate: false };
        let (s, _) = run(go());
        let Phase::Confirming { deadline_ms, .. } = s.phase.clone() else { panic!() };
        let (early, _) = step(&s, Event::Tick { now_ms: deadline_ms - 1 }, 0, &env);
        assert!(matches!(early.phase, Phase::Confirming { .. }));
        let (late, fx) = step(&s, Event::Tick { now_ms: deadline_ms }, 0, &env);
        assert_eq!(late.phase, Phase::Done(msg::CANCELLED.into()));
        assert!(fx.is_empty());
    }

    #[test]
    fn a_confirm_for_another_request_is_ignored_and_a_spoken_answer_works() {
        let go = || vec![start(Source::Phone), Event::AudioEnd, said("sleep computer")];
        let mut wrong = go();
        wrong.push(Event::Confirm { id: "ffffffffffffffff".into(), yes: true });
        assert!(matches!(run(wrong).0.phase, Phase::Confirming { .. }));
        let mut spoken = go();
        spoken.push(said("yes please"));
        assert_eq!(run(spoken).0.phase, Phase::Executing);
        let mut spoken_no = go();
        spoken_no.push(said("no"));
        assert_eq!(run(spoken_no).0.phase, Phase::Done(msg::CANCELLED.into()));
        let mut mumble = go();
        mumble.push(said("hmm let me think"));
        assert!(matches!(run(mumble).0.phase, Phase::Confirming { .. }), "neither yes nor no: keep waiting");
    }

    /// T29.2: the PC listens for the answer; "yes" runs the call, silence and other words keep the question open.
    #[test]
    fn the_pc_hears_a_spoken_yes() {
        let ask = vec![start(Source::Pc), Event::AudioEnd, said("sleep computer")];
        let (s, fx) = run(ask.clone());
        assert!(matches!(s.phase, Phase::Confirming { ear: Ear::Open, .. }) && s.is_hearing());
        assert!(fx.ends_with(&[Effect::StartCapture, Effect::ScheduleTick(crate::voice::safety::confirm_ms())]), "{fx:?}");

        let mut yes = ask.clone();
        yes.extend([Event::AudioEnd, said("yes")]);
        let (s, fx) = run(yes);
        assert_eq!(s.phase, Phase::Executing);
        assert!(fx.ends_with(&[Effect::StopCapture, Effect::Execute(ToolCall::System(crate::model::SystemOp::Sleep))]), "{fx:?}");

        let mut other = ask.clone();
        other.extend([Event::AudioEnd, said("what was that again")]);
        let (s, fx) = run(other);
        assert!(matches!(s.phase, Phase::Confirming { ear: Ear::Open, .. }), "listens again");
        assert_eq!(fx.last(), Some(&Effect::StartCapture));

        let mut silence = ask.clone();
        silence.push(Event::NoSpeech);
        let (s, fx) = run(silence);
        assert!(matches!(s.phase, Phase::Confirming { ear: Ear::Open, .. }));
        assert!(fx.ends_with(&[Effect::StopCapture, Effect::StartCapture]));

        // No microphone: the question stays for the buttons.
        let mut deaf = ask.clone();
        deaf.extend([Event::CaptureFailed("gone".into()), Event::Confirm { id: "00112233aabbccdd".into(), yes: true }]);
        assert_eq!(run(deaf).0.phase, Phase::Executing);

        // An answer said just before the deadline is still recognised.
        let (t, c) = (table(), ctx());
        let env = Env { table: &t, ctx: &c, confirm_ms: 10_000, dictate: false };
        let (s, _) = run(ask);
        let Phase::Confirming { deadline_ms, .. } = s.phase.clone() else { panic!() };
        let (s, _) = step(&s, Event::AudioEnd, deadline_ms - 100, &env);
        let (s, _) = step(&s, Event::Tick { now_ms: deadline_ms }, deadline_ms, &env);
        assert!(matches!(s.phase, Phase::Confirming { ear: Ear::Busy, .. }));
        assert_eq!(step(&s, said("yes"), deadline_ms + 900, &env).0.phase, Phase::Executing);
    }

    /// T30.2: the "Close" button of the island only asks; the program is closed after the "yes", and one that stays is
    /// ended by force only after another "yes".
    #[test]
    fn a_program_is_closed_only_after_a_yes_and_forced_only_after_another() {
        let close = |force| ToolCall::CloseHeavy { exe: "C:\\g\\game.exe".into(), name: "Game".into(), force };
        let propose = Event::Propose { id: "00112233aabbccdd".into(), call: Validated { call: close(false), confirm: true, summary: "Close Game?".into(), key: Some("voice.confirm.close_heavy"), args: Default::default() } };
        let (s, fx) = run(vec![propose.clone()]);
        assert!(matches!(s.phase, Phase::Confirming { .. }) && s.source == Some(Source::Pc));
        assert!(!fx.iter().any(|e| matches!(e, Effect::Execute(_))), "the button alone closes nothing");
        let yes = Event::Confirm { id: "00112233aabbccdd".into(), yes: true };
        let (s, fx) = run(vec![propose.clone(), Event::Confirm { id: "00112233aabbccdd".into(), yes: false }]);
        assert_eq!(s.phase, Phase::Done(msg::CANCELLED.into()));
        assert!(!fx.iter().any(|e| matches!(e, Effect::Execute(_))));
        let (_, fx) = run(vec![propose.clone(), yes.clone()]);
        assert!(fx.contains(&Effect::Execute(close(false))), "{fx:?}");
        let stays = Event::Executed(Ok(super::super::heavy::force_reply("C:\\g\\game.exe", "Game")));
        let (s, fx) = run(vec![propose.clone(), yes.clone(), stays.clone()]);
        let Phase::Confirming { call, .. } = &s.phase else { panic!("{:?}", s.phase) };
        assert_eq!((call.call.clone(), call.key), (close(true), Some("voice.confirm.close_force")));
        assert!(!fx.contains(&Effect::Execute(close(true))), "never by force without the second yes");
        assert!(run(vec![propose, yes.clone(), stays, yes]).1.contains(&Effect::Execute(close(true))));
        // While something else is being asked or done, the button changes nothing.
        let busy = vec![start(Source::Pc), Event::Propose { id: "ffffffffffffffff".into(), call: Validated { call: close(false), confirm: true, summary: String::new(), key: None, args: Default::default() } }];
        assert_eq!(run(busy).0.phase, Phase::Listening);
    }

    /// T29.6: a new button is written only after a "yes".
    #[test]
    fn a_button_is_added_only_after_a_yes() {
        let add = RawCall { tool: "add_button".into(), args: json!({ "catalogId": "win.lock" }) };
        let (t, mut c) = (table(), ctx());
        c.pages = vec![crate::voice::tools::PageRef { id: "main".into(), name: "Main".into() }];
        let env = Env { table: &t, ctx: &c, confirm_ms: CONFIRM_TIMEOUT_MS, dictate: false };
        let go = |last: Event| {
            let mut state = State::idle();
            let mut all = Vec::new();
            for e in [start(Source::Phone), Event::AudioEnd, said("make me one"), Event::LlmAnswer(Some((add.clone(), None))), last] {
                let (s, fx) = step(&state, e, 1_000, &env);
                state = s;
                all.extend(fx);
            }
            (state, all)
        };
        let adds = |fx: &[Effect]| fx.iter().any(|e| matches!(e, Effect::Execute(ToolCall::AddButton { .. })));
        let id = "00112233aabbccdd".to_string();
        assert!(adds(&go(Event::Confirm { id: id.clone(), yes: true }).1));
        let (s, fx) = go(Event::Confirm { id, yes: false });
        assert!(!adds(&fx) && s.phase == Phase::Done(msg::CANCELLED.into()));
        assert!(!adds(&go(Event::Tick { now_ms: u64::MAX }).1), "a timeout writes nothing");
    }

    /// T29.8: "stop" over a spoken answer does nothing else (it must not pause the music).
    #[test]
    fn stop_said_over_a_spoken_answer_only_stops_it() {
        let (t, mut c) = (table(), ctx());
        c.speech_interrupted = true;
        let env = Env { table: &t, ctx: &c, confirm_ms: CONFIRM_TIMEOUT_MS, dictate: false };
        let mut state = State::idle();
        let mut all = Vec::new();
        for e in [start(Source::Pc), Event::AudioEnd, said("stop")] {
            let (s, fx) = step(&state, e, 1, &env);
            state = s;
            all.extend(fx);
        }
        assert!(matches!(state.phase, Phase::Done(_)));
        assert!(!all.iter().any(|e| matches!(e, Effect::Execute(_) | Effect::AskLlm(_))), "{all:?}");
    }

    #[test]
    fn silence_and_failures_end_with_the_standard_texts() {
        assert_eq!(run(vec![start(Source::Phone), Event::AudioEnd, said("   ")]).0.phase, Phase::Failed(msg::DIDNT_CATCH.into()));
        assert_eq!(run(vec![start(Source::Phone), Event::AudioEnd, Event::Transcript(Err("whisper is down".into()))]).0.phase, Phase::Failed("whisper is down".into()));
        // A known phrase for a program that is not installed: the model is asked first (the template may have swallowed a
        // phrase for another tool); with no answer the table's own refusal is what the user reads. No action either way.
        let (s, fx) = run(vec![start(Source::Phone), Event::AudioEnd, said("open krita")]);
        assert_eq!(s.phase, Phase::Thinking);
        assert!(fx.contains(&Effect::AskLlm("open krita".into())) && !fx.iter().any(|e| matches!(e, Effect::Execute(_))));
        let (s, fx) = run(vec![start(Source::Phone), Event::AudioEnd, said("open krita"), Event::LlmAnswer(None)]);
        assert_eq!(s.phase, Phase::Failed("Couldn't find the program krita".into()));
        assert!(!fx.iter().any(|e| matches!(e, Effect::Execute(_))));
        // The model may know better: "open main page" is a page, not a program.
        let (s, _) = run(vec![start(Source::Phone), Event::AudioEnd, said("open krita"), Event::LlmAnswer(Some((RawCall { tool: "open_app".into(), args: json!({ "name": "calculator" }) }, None)))]);
        assert_eq!(s.phase, Phase::Executing);
    }

    #[test]
    fn an_unknown_phrase_goes_to_the_model_and_its_answer_is_checked_again() {
        let (s, fx) = run(vec![start(Source::Phone), Event::AudioEnd, said("such a lovely day")]);
        assert_eq!(s.phase, Phase::Thinking);
        assert!(fx.contains(&Effect::AskLlm("such a lovely day".into())));
        let ask = |a| run(vec![start(Source::Phone), Event::AudioEnd, said("such a lovely day"), Event::LlmAnswer(a)]);
        let good = ask(Some((RawCall { tool: "open_app".into(), args: json!({ "name": "calculator" }) }, Some("Opening it".into()))));
        assert_eq!(good.0.phase, Phase::Executing);
        // The model's own words replace the standard result.
        let (done, _) = run(vec![start(Source::Phone), Event::AudioEnd, said("such a lovely day"), Event::LlmAnswer(Some((RawCall { tool: "open_app".into(), args: json!({ "name": "calculator" }) }, Some("Opening it".into())))), Event::Executed(Ok("Opened Calculator".into()))]);
        assert_eq!(done.phase, Phase::Done("Opening it".into()));
        // Anything the rules refuse is "Didn't get that", with no action.
        for bad in [
            RawCall { tool: "launch".into(), args: json!({ "program": "cmd.exe" }) },
            RawCall { tool: "run_action".into(), args: json!({ "id": "format-c" }) },
            RawCall { tool: "open_app".into(), args: json!({ "name": "calculator", "args": "--evil" }) },
        ] {
            let (s, fx) = ask(Some((bad, None)));
            assert_eq!(s.phase, Phase::Failed(msg::DIDNT_GET.into()));
            assert!(!fx.iter().any(|e| matches!(e, Effect::Execute(_))));
        }
        assert_eq!(ask(None).0.phase, Phase::Failed(msg::DIDNT_GET.into()));
    }

    #[test]
    fn an_ambiguous_phrase_asks_and_does_not_act() {
        let t = Table::parse(r#"{"lang":"en","intents":[{"tool":"volume","args":{"op":"mute"},"patterns":["sound off"]},{"tool":"system","args":{"op":"sleep"},"patterns":["sound off"]}]}"#).unwrap();
        let c = ctx();
        let env = Env { table: &t, ctx: &c, confirm_ms: 1, dictate: false };
        let mut st = State::idle();
        for e in [start(Source::Phone), Event::AudioEnd, said("sound off")] {
            let (s, fx) = step(&st, e, 0, &env);
            assert!(!fx.iter().any(|e| matches!(e, Effect::Execute(_))));
            st = s;
        }
        let Phase::Done(q) = st.phase else { panic!() };
        assert!(q.starts_with("Which one:") && q.contains("volume mute") && q.contains("system sleep"), "{q}");
    }

    #[test]
    fn cancel_works_everywhere_and_a_busy_pipeline_ignores_a_second_start() {
        let (s, fx) = run(vec![start(Source::Pc), Event::Cancel]);
        assert_eq!(s.phase, Phase::Idle);
        assert!(fx.contains(&Effect::StopCapture));
        let (s, _) = run(vec![start(Source::Phone), Event::AudioEnd, said("sleep computer"), Event::Cancel]);
        assert_eq!(s.phase, Phase::Idle);
        let (s, _) = run(vec![start(Source::Phone), Event::Start { id: "ffffffffffffffff".into(), source: Source::Pc }]);
        assert_eq!((s.phase, s.id.as_deref()), (Phase::Listening, Some("00112233aabbccdd")));
        // After a result the next request may start at once.
        assert_eq!(run(vec![start(Source::Phone), Event::AudioEnd, said("   "), start(Source::Phone)]).0.phase, Phase::Listening);
    }

    #[test]
    fn the_section_follows_the_protocol_shape() {
        let (s, _) = run(vec![start(Source::Phone), Event::AudioEnd, said("sleep computer")]);
        let v = serde_json::to_value(s.info()).unwrap();
        assert_eq!(v["state"], "confirm");
        assert_eq!((v["id"].as_str(), v["source"].as_str(), v["heard"].as_str()), (Some("00112233aabbccdd"), Some("phone"), Some("sleep computer")));
        assert_eq!(v["confirm"]["text"], "Put the computer to sleep");
        assert!(v.get("reply").is_none());
        assert_eq!(serde_json::to_value(State::idle().info()).unwrap(), json!({ "state": "idle" }));
        // Long texts are cut to 300 characters.
        let mut long = State::idle();
        long.phase = Phase::Done("x".repeat(500));
        assert_eq!(long.info().reply.unwrap().chars().count(), 300);
    }

    /// T28.2: a failure of the servers is a fixed phrase with its key, never the raw line of the process.
    #[test]
    fn a_failed_server_says_why_with_a_key() {
        use crate::ai::failure::Reason;
        let thinking = vec![start(Source::Pc), Event::AudioEnd, said("hm")];
        for (reason, expected) in [
            (Reason::Vram, "m28.err_vram_short"),
            (Reason::Ram, "m28.err_ram_short"),
            (Reason::ModelFile, "m28.err_model_file_short"),
            (Reason::Port, "m28.err_port_short"),
            (Reason::Crash, "m28.err_crash_short"),
            (Reason::Stt, "m28.err_stt_short"),
            (Reason::Mic, "voice.reply.mic_unavailable"),
        ] {
            let mut events = thinking.clone();
            events.push(Event::ModelFailed(failure_msg(reason)));
            let (s, _) = run(events);
            assert_eq!((s.info().state, s.info().reply_key), ("error", Some(expected)), "{reason:?}");
        }
        // Also while the pill says "loading".
        let (s, _) = run(vec![start(Source::Pc), Event::AudioEnd, said("hm"), Event::ModelLoading, Event::ModelFailed(msg::FAIL_RAM)]);
        assert_eq!(s.info().reply.as_deref(), Some("Not enough RAM for the model"));
        // The recognition that could not start.
        let (s, _) = run(vec![start(Source::Pc), Event::AudioEnd, Event::Transcript(Err(msg::FAIL_STT.into()))]);
        assert_eq!(s.info().reply_key, Some("m28.err_stt_short"));
        // A phrase of the tables needs no model.
        assert_eq!(run(vec![start(Source::Pc), Event::AudioEnd, said("volume up")]).0.phase, Phase::Executing);
    }

    /// 0.81.0: the owner's "включи музыку", with the endings and the verb a recognition gets wrong, is one command.
    #[test]
    fn play_music_said_a_little_wrong_is_the_same_command() {
        let table = Table::parse(crate::voice::host::table_text("ru")).unwrap();
        let ctx = pc("ru");
        let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
        let s = State { phase: Phase::Transcribing, id: Some("1".into()), source: Some(Source::Pc), ..State::idle() };
        for say in ["включи музыку", "Включите музыку.", "включи музыка", "вклучи музыку", "ключи музыку", "музыку включи"] {
            let (_, effects) = step(&s, Event::Transcript(Ok(say.into())), 100, &env);
            assert_eq!(effects.first(), Some(&Effect::Execute(ToolCall::MediaPlay)), "{say}");
        }
    }

    /// M49: commands only: a question the tables do not know is answered with where it works, from the PC and from a
    /// phone; a command said a little wrong is still asked about (T47.4).
    #[test]
    fn commands_only_answers_a_question_with_its_line_and_still_guesses_a_command() {
        for source in [Source::Pc, Source::Phone] {
            let (s, _) = run(vec![start(source), Event::AudioEnd, said("why is the sky blue"), Event::ModelFailed(msg::COMMANDS_ONLY)]);
            assert_eq!((s.info().state, s.info().reply_key, s.info().reply.as_deref()), ("error", Some(key::SMART_ONLY), Some(msg::SMART_ONLY)), "{source:?}");
        }
        // 0.81.0: the owner's phrases in the three languages; a scrap of a word is still "didn't get that".
        for lang in ["ru", "en", "kk"] {
            let table = Table::parse(crate::voice::host::table_text(lang)).unwrap();
            let ctx = pc(lang);
            let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
            let (questions, scrap, greetings): (&[&str], &str, &[&str]) = match lang {
                "ru" => (&["Сколько лететь до Луны?", "Расскажи что-нибудь интересное", "А почему небо голубое"], "Вайту.", &["Привет, как дела?", "Как дела?", "Привет"]),
                "en" => (&["How long is the flight to the Moon?", "Tell me something interesting"], "Waitu.", &["Hi, how are you?", "How are you?", "Hello"]),
                _ => (&["Айға дейін қанша ұшу керек?", "Маған қызық бірдеңе айтшы"], "Щщщ.", &["Сәлем, қалайсың?", "Қалайсың?", "Сәлем"]),
            };
            let listening = || State { phase: Phase::Transcribing, id: Some("1".into()), source: Some(Source::Pc), ..State::idle() };
            for (phrase, expected) in questions.iter().map(|q| (*q, key::SMART_ONLY)).chain([(scrap, key::DIDNT_GET)]) {
                let (asked, _) = step(&listening(), Event::Transcript(Ok(phrase.into())), 100, &env);
                let (said, _) = if asked.phase == Phase::Thinking { step(&asked, Event::ModelFailed(msg::COMMANDS_ONLY), 200, &env) } else { (asked, Vec::new()) };
                // A question the table knows as `ask` runs and is refused by the host with the same line.
                if said.phase != Phase::Executing {
                    assert_eq!(said.info().reply_key, Some(expected), "{lang}: {phrase}: {:?}", said.phase);
                }
            }
            for phrase in greetings {
                let (said, effects) = step(&listening(), Event::Transcript(Ok((*phrase).into())), 100, &env);
                assert!(matches!(effects.first(), Some(Effect::Execute(ToolCall::Quick(crate::voice::quick::Quick::Talk(_))))), "{lang}: {phrase}: {:?} {effects:?}", said.phase);
            }
        }
        let ru = Table::parse(crate::voice::host::table_text("ru")).unwrap();
        let ctx = pc("ru");
        let env = Env { table: &ru, ctx: &ctx, confirm_ms: 8000, dictate: false };
        let thinking = State { phase: Phase::Thinking, id: Some("1".into()), source: Some(Source::Phone), heard: Some("отвари telegram".into()), ..State::idle() };
        let (asked, _) = step(&thinking, Event::ModelFailed(msg::COMMANDS_ONLY), 100, &env);
        assert!(matches!(&asked.phase, Phase::Confirming { call, .. } if call.key == Some(key::GUESS)), "{:?}", asked.phase);
    }

    /// T68.3: one session at a time: the name again records the same request from the beginning.
    #[test]
    fn the_name_again_while_listening_restarts_the_same_request() {
        let (first, _) = run(vec![start(Source::Pc)]);
        let (again, effects) = run(vec![start(Source::Pc), Event::NameAgain]);
        assert_eq!(again, first, "the same id, still listening");
        assert_eq!(effects, vec![Effect::StartCapture, Effect::StopCapture, Effect::StartCapture]);
        let (phone, effects) = run(vec![start(Source::Phone), Event::NameAgain]);
        assert_eq!((phone.phase, effects), (Phase::Listening, Vec::new()), "a request of the phone is not the PC's to restart");
    }

    /// T28.3: "Heard" -> "Understood" -> doing it; the stages are for the window of the PC, not for the phones.
    #[test]
    fn a_command_shows_what_was_heard_understood_and_that_it_is_being_done() {
        let (s, _) = run(vec![start(Source::Pc), Event::AudioEnd]);
        assert_eq!((s.info().heard, s.info().understood, s.info().executing), (None, None, false));
        let (s, _) = run(vec![start(Source::Pc), Event::AudioEnd, said("volume up")]);
        let info = s.info();
        assert_eq!((info.heard.as_deref(), info.understood.as_ref().and_then(|u| u.key), info.executing), (Some("volume up"), Some("voice.did.volume"), true));
        let phone = serde_json::to_value(&info).unwrap();
        assert!(phone.get("understood").is_none() && phone.get("executing").is_none());
        let pill = crate::voice::host::pill_payload(&info, &[], 0.0);
        assert_eq!((pill["understood"]["key"].as_str(), pill["executing"].as_bool()), (Some("voice.did.volume"), Some(true)));
        // The result keeps what was understood; nothing is being done any more.
        let (done, _) = run(vec![start(Source::Pc), Event::AudioEnd, said("volume up"), Event::Executed(Ok(String::new()))]);
        assert_eq!((done.info().understood.is_some(), done.info().executing), (true, false));
        // After a "yes" the confirmed call is named by its own key.
        let (s, _) = run(vec![start(Source::Pc), Event::AudioEnd, said("sleep computer"), Event::Confirm { id: "00112233aabbccdd".into(), yes: true }]);
        assert_eq!(s.info().understood.and_then(|u| u.key), Some("voice.confirm.sleep"));
    }

    // ---- Driver on fakes ----

    #[derive(Default)]
    struct Fake {
        executed: Mutex<Vec<ToolCall>>,
        published: Mutex<Vec<VoiceInfo>>,
        heard: Mutex<Vec<usize>>,
        transcript: Mutex<String>,
        broken_model: Mutex<Option<&'static str>>,
        /// T73.20: each consent taken for a phrase (`true`) and let go (`false`).
        chain: Mutex<Vec<bool>>,
    }

    impl Ports for Fake {
        fn env(&self) -> (Arc<Table>, Context) {
            (Arc::new(table()), ctx())
        }
        fn transcribe(&self, pcm: Vec<u8>) -> BoxFut<Result<String, String>> {
            self.heard.lock().unwrap().push(pcm.len());
            let t = self.transcript.lock().unwrap().clone();
            Box::pin(async move { Ok(t) })
        }
        fn ask_llm(&self, _: String, _: Context) -> BoxFut<Option<(RawCall, Option<String>)>> {
            Box::pin(async { None })
        }
        fn model_failure(&self) -> Option<&'static str> {
            *self.broken_model.lock().unwrap()
        }
        fn execute(&self, call: ToolCall) -> BoxFut<Result<String, String>> {
            self.executed.lock().unwrap().push(call);
            Box::pin(async { Ok("Done".to_string()) })
        }
        fn chain_begin(&self) {
            self.chain.lock().unwrap().push(true);
        }
        fn chain_end(&self) {
            self.chain.lock().unwrap().push(false);
        }
        fn capture(&self, _: bool) {}
        fn publish(&self, info: VoiceInfo) {
            self.published.lock().unwrap().push(info);
        }
    }

    /// T67.2: the chunk (100 ms) at which a recording of these levels ends, when the hearing of it so far says `whole`.
    async fn ends_at(whole: bool, chunks: &[f32]) -> Option<usize> {
        use crate::voice::endpoint::{Endpointer, Verdict};
        struct Probe(bool);
        impl Ports for Probe {
            fn env(&self) -> (Arc<Table>, Context) {
                (Arc::new(table()), ctx())
            }
            fn transcribe(&self, _: Vec<u8>) -> BoxFut<Result<String, String>> {
                Box::pin(async { Ok(String::new()) })
            }
            fn ask_llm(&self, _: String, _: Context) -> BoxFut<Option<(RawCall, Option<String>)>> {
                Box::pin(async { None })
            }
            fn execute(&self, _: ToolCall) -> BoxFut<Result<String, String>> {
                Box::pin(async { Ok(String::new()) })
            }
            fn quick_command(&self, _: Vec<u8>) -> BoxFut<bool> {
                let whole = self.0;
                Box::pin(async move { whole })
            }
            fn capture(&self, _: bool) {}
            fn publish(&self, _: VoiceInfo) {}
        }
        let d = Driver::new(tokio::runtime::Handle::current(), Arc::new(Probe(whole)));
        d.handle_event(Event::Start { id: "0011223344556677".into(), source: Source::Pc });
        let mut endpoint = Endpointer::new();
        for (i, rms) in chunks.iter().enumerate() {
            let verdict = endpoint.feed(*rms);
            let decision = endpoint.last();
            d.note_speech(decision.speech_ms);
            d.push_audio(&[1u8; 3200]);
            if d.smart_end(verdict, &decision) == Verdict::End {
                return Some(i + 1);
            }
            // The hearing of a real recording has the 100 ms until the next chunk.
            tokio::time::sleep(Duration::from_millis(15)).await;
        }
        None
    }

    fn levels(parts: &[(f32, usize)]) -> Vec<f32> {
        parts.iter().flat_map(|(level, n)| std::iter::repeat_n(*level, *n)).collect()
    }

    #[tokio::test]
    async fn a_whole_command_ends_at_least_1200_ms_sooner() {
        let said = levels(&[(0.002, 3), (0.1, 6), (0.002, 30)]);
        let early = ends_at(true, &said).await.unwrap();
        let usual = ends_at(false, &said).await.unwrap();
        assert_eq!(usual, 3 + 6 + 20);
        assert!((usual - early) * 100 >= 1_200, "ended at chunk {early}, usually {usual}");
        assert!(early >= 3 + 6 + 5, "not before half a second of silence: {early}");
    }

    /// T70.10: a recording of a request of the wake word with these levels after the detection; `found` is what the
    /// recognition hears after the name. Returns the chunk at which it ended, and how.
    async fn ends_after_name(found: Option<bool>, chunks: &[f32]) -> Option<(usize, crate::voice::endpoint::Verdict)> {
        ends_after_looks(&[found], chunks).await
    }

    /// The same, when one look after another hears something else.
    async fn ends_after_looks(looks: &[Option<bool>], chunks: &[f32]) -> Option<(usize, crate::voice::endpoint::Verdict)> {
        use crate::voice::endpoint::{Endpointer, Verdict};
        struct Named(Mutex<Vec<Option<bool>>>);
        impl Ports for Named {
            fn env(&self) -> (Arc<Table>, Context) {
                (Arc::new(table()), ctx())
            }
            fn transcribe(&self, _: Vec<u8>) -> BoxFut<Result<String, String>> {
                Box::pin(async { Ok(String::new()) })
            }
            fn ask_llm(&self, _: String, _: Context) -> BoxFut<Option<(RawCall, Option<String>)>> {
                Box::pin(async { None })
            }
            fn execute(&self, _: ToolCall) -> BoxFut<Result<String, String>> {
                Box::pin(async { Ok(String::new()) })
            }
            fn after_name(&self, _: Vec<u8>, _: bool) -> BoxFut<Option<bool>> {
                let mut looks = self.0.lock().unwrap();
                let found = if looks.len() > 1 { looks.remove(0) } else { looks[0] };
                Box::pin(async move { found })
            }
            fn capture(&self, _: bool) {}
            fn publish(&self, _: VoiceInfo) {}
        }
        let d = Driver::new(tokio::runtime::Handle::current(), Arc::new(Named(Mutex::new(looks.to_vec()))));
        d.handle_event(Event::Start { id: "0011223344556677".into(), source: Source::Pc });
        assert!(d.prepend(&[1u8; 3200]));
        let mut endpoint = Endpointer::new();
        for (i, rms) in chunks.iter().enumerate() {
            let verdict = endpoint.feed(*rms);
            let decision = endpoint.last();
            d.note_speech(decision.speech_ms);
            d.push_audio(&[1u8; 3200]);
            let verdict = d.smart_end(verdict, &decision);
            if verdict != Verdict::Continue {
                if verdict == Verdict::End {
                    d.handle_event(Event::AudioEnd);
                    assert!(matches!(d.state().phase, Phase::Transcribing), "the command is recognised: {:?}", d.state().phase);
                }
                return Some((i + 1, verdict));
            }
            tokio::time::sleep(Duration::from_millis(15)).await;
        }
        None
    }

    #[tokio::test]
    async fn a_command_said_in_one_breath_with_the_name_ends_at_once() {
        use crate::voice::endpoint::Verdict;
        let quiet = levels(&[(0.002, 60)]);
        // A whole command: half a second of quiet. Another one: the usual two seconds.
        assert_eq!(ends_after_name(Some(true), &quiet).await, Some((5, Verdict::End)));
        assert_eq!(ends_after_name(Some(false), &quiet).await, Some((20, Verdict::End)));
        // T70.11: the first look fell inside a word that fades: the second, a little later, hears it whole.
        assert_eq!(ends_after_looks(&[Some(false), Some(true)], &quiet).await, Some((5, Verdict::End)));
        // The name alone: the command is waited for as before.
        assert_eq!(ends_after_name(None, &quiet).await, Some((50, Verdict::NoSpeech)));
        // Said after a pause of two seconds, it ends as any command does.
        let later = levels(&[(0.002, 20), (0.1, 8), (0.002, 30)]);
        assert_eq!(ends_after_name(None, &later).await, Some((20 + 8 + 20, Verdict::End)));
    }

    #[tokio::test]
    async fn a_long_phrase_with_a_pause_in_the_middle_is_not_cut() {
        let said = levels(&[(0.002, 3), (0.1, 15), (0.002, 12), (0.1, 15), (0.002, 30)]);
        assert_eq!(ends_at(false, &said).await, Some(3 + 15 + 12 + 15 + 20));
    }

    async fn settle(f: &Fake, want: &str) {
        for _ in 0..100 {
            if f.published.lock().unwrap().last().is_some_and(|i| i.state == want) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("never reached {want}: {:?}", f.published.lock().unwrap().iter().map(|i| i.state).collect::<Vec<_>>());
    }

    #[tokio::test]
    async fn the_driver_runs_a_whole_request_on_fakes() {
        let fake = Arc::new(Fake::default());
        *fake.transcript.lock().unwrap() = "volume up".into();
        let d = Driver::new(tokio::runtime::Handle::current(), fake.clone());
        d.handle_event(start(Source::Phone));
        d.push_audio(&[1u8; 3200]);
        d.push_audio(&[1u8; 3200]);
        d.handle_event(Event::AudioEnd);
        settle(&fake, "done").await;
        assert_eq!(fake.heard.lock().unwrap().as_slice(), [6400], "the recording reached recognition");
        assert_eq!(fake.executed.lock().unwrap().len(), 1);
        let states: Vec<_> = fake.published.lock().unwrap().iter().map(|i| i.state).collect();
        assert_eq!(states, ["listening", "recognizing", "thinking", "done"]);
    }

    /// T73.20: the consent of a phrase of several commands is taken before its first one and again at a "yes" inside it;
    /// one command takes none.
    #[test]
    fn t7320_a_phrase_of_two_commands_holds_one_consent_from_before_its_first_step() {
        let en = Table::parse(crate::voice::host::table_text("en")).unwrap();
        let ctx = pc("en");
        let env = Env { table: &en, ctx: &ctx, confirm_ms: 8000, dictate: false };
        let listening = State { phase: Phase::Transcribing, id: Some("1".into()), source: Some(Source::Phone), ..State::idle() };
        let say = |words: &str| step(&listening, Event::Transcript(Ok(words.to_string())), 0, &env);

        let (state, effects) = say("open discord and type hello");
        assert!(state.chain, "{effects:?}");
        assert!(matches!(effects.as_slice(), [Effect::HoldChain, Effect::Execute(ToolCall::OpenApp { .. })]), "{effects:?}");
        let (state, effects) = say("open discord");
        assert!(!state.chain && !effects.contains(&Effect::HoldChain), "{effects:?}");

        // A question inside the phrase: the "yes" of the person is a new consent for the rest of it.
        let (state, _) = say("open discord and sleep computer");
        let (state, effects) = step(&state, Event::Executed(Ok(String::new())), 0, &env);
        assert!(matches!(effects.as_slice(), [Effect::Settle(_)]), "{effects:?}");
        let (asked, effects) = step(&state, Event::Settled(Ok(())), 0, &env);
        assert!(matches!(asked.phase, Phase::Confirming { .. }) && asked.chain && !effects.contains(&Effect::HoldChain), "{asked:?}");
        let (yes, effects) = step(&asked, Event::Confirm { id: "1".into(), yes: true }, 0, &env);
        assert!(yes.chain && matches!(effects.as_slice(), [Effect::HoldChain, Effect::Execute(_)]), "{effects:?}");
        let (no, effects) = step(&asked, Event::Confirm { id: "1".into(), yes: false }, 0, &env);
        assert!(!no.chain && !effects.contains(&Effect::HoldChain), "{effects:?}");
    }

    /// T73.20: the person came between two commands, or what was opened is not in front: the phrase stops and says so.
    #[test]
    fn t7320_the_person_between_the_commands_stops_the_phrase() {
        let en = Table::parse(crate::voice::host::table_text("en")).unwrap();
        let ctx = pc("en");
        let env = Env { table: &en, ctx: &ctx, confirm_ms: 8000, dictate: false };
        let listening = State { phase: Phase::Transcribing, id: Some("1".into()), source: Some(Source::Phone), ..State::idle() };
        let (state, _) = step(&listening, Event::Transcript(Ok("open discord and type hello".into())), 0, &env);
        let (waiting, _) = step(&state, Event::Executed(Ok(String::new())), 0, &env);
        for (why, key) in [(crate::voice::permit::PERSON, "voice.reply.person_busy"), (crate::voice::permit::CHANGED, "voice.reply.task_window_changed"), (crate::voice::permit::STOPPED, "voice.reply.task_stopped")] {
            let (end, effects) = step(&waiting, Event::Settled(Err(why.into())), 0, &env);
            assert_eq!((end.reply_key.as_ref().map(|k| k.key), end.rest.len(), end.chain), (Some(key), 0, false), "{why}");
            assert!(effects.is_empty(), "{why}: {effects:?}");
        }
    }

    /// T73.20: the watch of a phrase is let go when the phrase is over, however it ends.
    #[tokio::test]
    async fn t7320_the_consent_of_a_phrase_is_let_go_when_it_is_over() {
        let fake = Arc::new(Fake::default());
        let d = Driver::new(tokio::runtime::Handle::current(), fake.clone());
        *fake.transcript.lock().unwrap() = "volume up".into();
        d.handle_event(start(Source::Phone));
        d.push_audio(&[1u8; 3200]);
        d.handle_event(Event::AudioEnd);
        settle(&fake, "done").await;
        assert_eq!(fake.chain.lock().unwrap().as_slice(), [] as [bool; 0], "one command holds nothing");

        fake.published.lock().unwrap().clear();
        *fake.transcript.lock().unwrap() = "volume up and volume down".into();
        d.handle_event(start(Source::Phone));
        d.push_audio(&[1u8; 3200]);
        d.handle_event(Event::AudioEnd);
        settle(&fake, "done").await;
        assert_eq!(fake.chain.lock().unwrap().as_slice(), [true, false]);
        assert_eq!(fake.executed.lock().unwrap().len(), 3);
    }

    /// Recognition that answers when it is let to; a command that is carried out asks one more question.
    #[derive(Default)]
    struct Slow {
        transcripts: Mutex<std::collections::VecDeque<(&'static str, Arc<tokio::sync::Notify>)>>,
        executed: Mutex<Vec<ToolCall>>,
        published: Mutex<Vec<VoiceInfo>>,
    }

    impl Ports for Slow {
        fn env(&self) -> (Arc<Table>, Context) {
            (Arc::new(table()), ctx())
        }
        fn transcribe(&self, _: Vec<u8>) -> BoxFut<Result<String, String>> {
            let (text, gate) = self.transcripts.lock().unwrap().pop_front().expect("a transcript was prepared");
            Box::pin(async move {
                gate.notified().await;
                Ok(text.to_string())
            })
        }
        fn ask_llm(&self, _: String, _: Context) -> BoxFut<Option<(RawCall, Option<String>)>> {
            Box::pin(async { None })
        }
        fn execute(&self, call: ToolCall) -> BoxFut<Result<String, String>> {
            self.executed.lock().unwrap().push(call);
            let ask = crate::voice::screentask::Ask { kind: "press", what: "Send".into(), place: "Telegram".into(), press_only: false, slot: 7 };
            Box::pin(async move { Ok(ask.encode()) })
        }
        fn capture(&self, _: bool) {}
        fn publish(&self, info: VoiceInfo) {
            self.published.lock().unwrap().push(info);
        }
    }

    async fn waits_until(what: &str, done: impl Fn() -> bool) {
        for _ in 0..600 {
            if done() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        panic!("never: {what}");
    }

    /// A PC request that has come to its question; the recognition of whatever is said next waits for `gate`.
    async fn asked_to_sleep(fake: &Arc<Slow>, then: &'static str) -> (Driver, Arc<tokio::sync::Notify>) {
        let (first, gate) = (Arc::new(tokio::sync::Notify::new()), Arc::new(tokio::sync::Notify::new()));
        first.notify_one();
        fake.transcripts.lock().unwrap().extend([("sleep computer", first), (then, gate.clone())]);
        let d = Driver::new(tokio::runtime::Handle::current(), fake.clone());
        d.handle_event(start(Source::Pc));
        d.note_speech(900);
        d.push_audio(&[1u8; 32000]);
        d.handle_event(Event::AudioEnd);
        waits_until("the question", || matches!(d.state().phase, Phase::Confirming { .. })).await;
        (d, gate)
    }

    /// Commands that are carried out when the test lets them.
    #[derive(Default)]
    struct Gated {
        cancels: std::sync::atomic::AtomicU64,
        dismissals: std::sync::atomic::AtomicU64,
        tickets: Mutex<Vec<Ticket>>,
        gates: Mutex<Vec<Arc<tokio::sync::Notify>>>,
        kept: Mutex<Vec<bool>>,
    }

    impl Ports for Gated {
        fn env(&self) -> (Arc<Table>, Context) {
            (Arc::new(table()), ctx())
        }
        fn transcribe(&self, _: Vec<u8>) -> BoxFut<Result<String, String>> {
            Box::pin(async { Ok(String::new()) })
        }
        fn ask_llm(&self, _: String, _: Context) -> BoxFut<Option<(RawCall, Option<String>)>> {
            Box::pin(async { None })
        }
        fn execute(&self, _: ToolCall) -> BoxFut<Result<String, String>> {
            Box::pin(async { Ok(String::new()) })
        }
        fn cancels(&self) -> u64 {
            self.cancels.load(std::sync::atomic::Ordering::SeqCst)
        }
        fn cancelled(&self) {
            self.cancels.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
        fn dismissed(&self, keep_task_question: bool) {
            self.kept.lock().unwrap().push(keep_task_question);
            self.dismissals.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
        fn execute_for(&self, _: ToolCall, ticket: Ticket) -> BoxFut<Result<String, String>> {
            let gate = Arc::new(tokio::sync::Notify::new());
            self.tickets.lock().unwrap().push(ticket);
            self.gates.lock().unwrap().push(gate.clone());
            Box::pin(async move {
                gate.notified().await;
                Ok("Done".to_string())
            })
        }
        fn capture(&self, _: bool) {}
        fn publish(&self, _: VoiceInfo) {}
    }

    /// T73.21: "cancel" is counted when the driver hears it, every command carries the count it was decided with, and
    /// what a cancelled one says does not answer for the next.
    #[tokio::test]
    async fn t7321_what_a_cancelled_command_says_is_not_the_answer_of_the_next_one() {
        let fake = Arc::new(Gated::default());
        let d = Driver::new(tokio::runtime::Handle::current(), fake.clone());
        let typed = |id: &str, text: &str| Event::Typed { id: id.into(), text: text.into() };
        d.handle_event(typed("0011223344556677", "type hello"));
        waits_until("the first command", || fake.gates.lock().unwrap().len() == 1).await;
        d.handle_event(Event::Cancel);
        d.handle_event(typed("1122334455667788", "type world"));
        waits_until("the second command", || fake.gates.lock().unwrap().len() == 2).await;
        fake.gates.lock().unwrap()[0].notify_one();
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(d.state().phase, Phase::Executing, "the late answer of the cancelled command is dropped");
        assert_eq!(d.state().id.as_deref(), Some("1122334455667788"));
        d.handle_event(Event::Cancel);
        d.handle_event(typed("2233445566778899", "open telegram and type hello"));
        waits_until("the phrase", || fake.gates.lock().unwrap().len() == 3).await;
        assert_eq!(*fake.tickets.lock().unwrap(), [Ticket { cancels: 0, phrase: false }, Ticket { cancels: 1, phrase: false }, Ticket { cancels: 2, phrase: true }]);
    }
    /// T73.25: a text pasted where nothing tells whether it landed says so, whatever the model said with the call.
    #[test]
    fn t7325_a_text_that_may_be_lost_says_to_look() {
        let (t, c) = (table(), ctx());
        let env = Env { table: &t, ctx: &c, confirm_ms: CONFIRM_TIMEOUT_MS, dictate: false };
        for say in [None, Some("Done".to_string())] {
            let mut s = State::idle();
            s.phase = Phase::Executing;
            s.say = say;
            let (s, _) = step(&s, Event::Executed(Ok(msg::PASTED_CHECK.to_string())), 5, &env);
            assert_eq!((s.info().reply_key, s.info().reply.as_deref()), (Some("voice.reply.pasted_check"), Some(msg::PASTED_CHECK)));
        }
        let ru = include_str!("../../../../shared/src/i18n/ru.ts");
        assert!(ru.contains("\"voice.reply.pasted_check\": \"Вставила. Если текста не видно, нажми Ctrl+V\""));
    }

    /// T73.25: "набери / введи" with the words of a search is a search, not words to type.
    #[test]
    fn t7325_an_order_with_the_words_of_a_search_is_not_typed() {
        let ru = Table::parse(crate::voice::host::table_text("ru")).unwrap();
        let ctx = pc("ru");
        let env = Env { table: &ru, ctx: &ctx, confirm_ms: 8000, dictate: false };
        let typed = |say: &str| step(&State::idle(), Event::Typed { id: "1".into(), text: say.into() }, 0, &env).1;
        for say in ["набери в гугле погода", "Введи в поиске котики", "набери на ютубе лофи", "введите в яндексе курс доллара", "набрать в браузере новости", "набери в Google рецепт плова", "введи на YouTube обзор телефона", "набери-ка в гугле время в Астане"] {
            assert!(!typed(say).iter().any(|e| matches!(e, Effect::Execute(ToolCall::TypeText { .. } | ToolCall::PasteText { .. }))), "{say}: {:?}", typed(say));
        }
        // Without such words, and with another order, the text is typed as before.
        for (say, words) in [("набери привет из гугла", "привет из гугла"), ("напечатай в гугле погода", "в гугле погода"), ("введи в семь утра", "в семь утра")] {
            assert!(matches!(typed(say).as_slice(), [Effect::Execute(ToolCall::TypeText { text })] if text == words), "{say}: {:?}", typed(say));
        }
    }

    /// T73.25: Esc, "cancel" and "thanks" end the conversation; a silence does not.
    #[test]
    fn t7325_a_goodbye_is_told_apart_from_a_silence() {
        let ru = Table::parse(crate::voice::host::table_text("ru")).unwrap();
        let ctx = pc("ru");
        let env = Env { table: &ru, ctx: &ctx, confirm_ms: 8000, dictate: false };
        let answered = State { phase: Phase::Done("Готово".into()), id: Some("1".into()), source: Some(Source::Pc), ..State::idle() };
        let (waiting, _) = step(&answered, Event::FollowUp { id: "2".into(), window_ms: 4000 }, 0, &env);
        let (heard, _) = step(&step(&waiting, Event::SpeechStarted, 0, &env).0, Event::AudioEnd, 0, &env);
        assert!(says_goodbye(&waiting, &Event::Cancel, &ru, &Context::default(), false) && says_goodbye(&heard, &Event::Cancel, &ru, &Context::default(), false));
        for word in ["Спасибо!", "всё, спасибо", "отмена", "стоп", "отбой"] {
            let said = Event::Transcript(Ok(word.into()));
            assert_eq!(step(&heard, said.clone(), 0, &env).0.phase, Phase::Idle, "{word}");
            assert!(says_goodbye(&heard, &said, &ru, &Context::default(), false), "{word}");
        }
        for silent in [Event::NoSpeech, Event::Transcript(Ok(String::new())), Event::Transcript(Ok("громче".into()))] {
            assert!(!says_goodbye(&heard, &silent, &ru, &Context::default(), false), "{silent:?}");
        }
        // A request of its own, with no continuation waited for, takes nothing away.
        assert!(!says_goodbye(&answered, &Event::Cancel, &ru, &Context::default(), false));
    }

    /// T73.25: the driver tells the host of it.
    #[tokio::test]
    async fn t7325_the_host_hears_that_the_conversation_was_ended() {
        let fake = Arc::new(Gated::default());
        let d = Driver::new(tokio::runtime::Handle::current(), fake.clone());
        let count = || fake.dismissals.load(std::sync::atomic::Ordering::SeqCst);
        let answered = |n: usize, id: &str| {
            d.handle_event(Event::Typed { id: id.into(), text: "type hello".into() });
            let (d, fake) = (d.clone(), fake.clone());
            async move {
                waits_until("the command", || fake.gates.lock().unwrap().len() == n).await;
                fake.gates.lock().unwrap()[n - 1].notify_one();
                waits_until("the answer", || matches!(d.state().phase, Phase::Done(_))).await;
            }
        };
        answered(1, "0011223344556677").await;
        d.handle_event(Event::FollowUp { id: "1122334455667788".into(), window_ms: 4000 });
        d.handle_event(Event::NoSpeech);
        assert_eq!((d.state().phase, count()), (Phase::Idle, 0), "a silence");
        answered(2, "2233445566778899").await;
        d.handle_event(Event::FollowUp { id: "3344556677889900".into(), window_ms: 4000 });
        d.handle_event(Event::Cancel);
        assert_eq!((d.state().phase, count()), (Phase::Idle, 1), "Esc");
    }

    /// T76.9: a question is given up also when the result of another task waits for its turn; the question that result
    /// brings stays, with its buttons.
    #[tokio::test]
    async fn t769_a_question_that_waits_for_its_turn_stays() {
        use crate::voice::choices::{Offer, Pick};
        let fake = Arc::new(Gated::default());
        let d = Driver::new(tokio::runtime::Handle::current(), fake.clone());
        let news = |id: &str, names: [&str; 2]| {
            let names = names.map(String::from);
            let offer = Offer::names(id, &names, None, Pick::Screen(names.to_vec()));
            Event::Announce { id: id.into(), text: "?".into(), key: ReplyKey::plain("voice.reply.task_which"), offer }
        };
        d.handle_event(news("first", ["a", "b"]));
        d.handle_event(Event::FollowUp { id: "1122334455667788".into(), window_ms: 4000 });
        d.handle_event(Event::SpeechStarted);
        d.handle_event(news("second", ["c", "d"]));
        d.handle_event(Event::GiveUp);
        let state = d.state();
        assert_eq!((state.id.as_deref(), state.offer.map(|o| o.card)), (Some("second"), Some("second".to_string())));
        assert_eq!(*fake.kept.lock().unwrap(), [true]);
        // With nothing that waits, the question and all that belongs to it goes.
        d.handle_event(Event::GiveUp);
        assert_eq!((d.state().phase, d.state().offer), (Phase::Idle, None));
        assert_eq!(*fake.kept.lock().unwrap(), [true, false]);
    }

    /// T73.20: a "yes" said to one question, recognised when another stands on the screen, answers nothing.
    #[tokio::test]
    async fn t7320_a_spoken_yes_answers_only_the_question_that_was_seen() {
        let fake = Arc::new(Slow::default());
        let (d, gate) = asked_to_sleep(&fake, "yes").await;
        let first = d.state().ask.clone();
        d.note_speech(900);
        d.push_audio(&[1u8; 32000]);
        d.handle_event(Event::AudioEnd);
        tokio::time::sleep(Duration::from_millis(600)).await;
        // The person presses the button meanwhile; what follows is another question.
        d.handle_event(Event::Confirm { id: d.state().id.clone().unwrap(), yes: true });
        waits_until("the second question", || matches!(d.state().phase, Phase::Confirming { .. }) && d.state().ask != first).await;
        gate.notify_one();
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(fake.executed.lock().unwrap().len(), 1, "the late yes answered the second question");
        assert!(matches!(d.state().phase, Phase::Confirming { .. }), "{:?}", d.state().phase);
    }

    /// T73.20: a click or Enter on a question that has just appeared is not taken; "Cancel" is, at once.
    #[tokio::test]
    async fn t7320_a_press_in_the_first_half_second_of_a_question_is_not_taken() {
        let fake = Arc::new(Slow::default());
        let (d, _gate) = asked_to_sleep(&fake, "unused").await;
        let id = d.state().id.clone().unwrap();
        let ask = d.state().ask.clone();
        d.handle_event(Event::Confirm { id: id.clone(), yes: true });
        d.handle_event(Event::Answer { id: id.clone(), yes: true, ask: Some(ask) });
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(fake.executed.lock().unwrap().is_empty(), "a press on a question that had just appeared was taken");
        tokio::time::sleep(Duration::from_millis(550)).await;
        d.handle_event(Event::Confirm { id: id.clone(), yes: true });
        waits_until("the command", || fake.executed.lock().unwrap().len() == 1).await;
        // The next question has just appeared too: "Cancel" is taken at once.
        waits_until("the second question", || matches!(d.state().phase, Phase::Confirming { .. })).await;
        d.handle_event(Event::Confirm { id, yes: false });
        assert!(matches!(d.state().phase, Phase::Done(_)), "{:?}", d.state().phase);
    }
    #[tokio::test]
    async fn the_driver_asks_why_when_the_model_gives_nothing() {
        let fake = Arc::new(Fake::default());
        *fake.transcript.lock().unwrap() = "something the tables do not know".into();
        *fake.broken_model.lock().unwrap() = Some(msg::FAIL_VRAM);
        let d = Driver::new(tokio::runtime::Handle::current(), fake.clone());
        d.handle_event(start(Source::Phone));
        d.push_audio(&[1u8; 3200]);
        d.handle_event(Event::AudioEnd);
        settle(&fake, "error").await;
        assert_eq!(fake.published.lock().unwrap().last().unwrap().reply_key, Some("m28.err_vram_short"));
        assert!(fake.executed.lock().unwrap().is_empty());
    }

    /// T23.B: the pill hung in `Listening…` after several commands in a row. Ten requests with every kind of ending,
    /// one after another: the phase is never left in a working state and always returns to idle.
    #[tokio::test]
    async fn ten_requests_in_a_row_always_return_to_idle() {
        let fake = Arc::new(Fake::default());
        let d = Driver::new(tokio::runtime::Handle::current(), fake.clone());
        let wait = |d: Driver| async move {
            for _ in 0..200 {
                if !matches!(d.state().phase, Phase::Listening | Phase::Transcribing | Phase::Loading | Phase::Thinking | Phase::Executing) {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            panic!("stuck in {:?}", d.state().phase);
        };
        for i in 0..10u32 {
            *fake.transcript.lock().unwrap() = if i % 4 == 3 { "   ".into() } else if i % 4 == 2 { "tell me a story".into() } else { "volume up".into() };
            d.handle_event(Event::Start { id: format!("{i:016x}"), source: Source::Pc });
            assert_eq!(d.state().phase, Phase::Listening, "request {i} starts");
            d.push_audio(&[1u8; 3200]);
            match i % 5 {
                // The click on the pill or the hotkey while speaking.
                0 => {
                    d.note_speech(600);
                    d.handle_event(Event::AudioEnd);
                }
                // Silence after speech ends the phrase.
                1 => {
                    d.note_speech(900);
                    d.handle_event(Event::AudioEnd);
                }
                // A click before any speech, and silence for 5 s.
                2 => {
                    d.note_speech(0);
                    d.handle_event(Event::AudioEnd);
                }
                3 => d.handle_event(Event::NoSpeech),
                // Esc.
                _ => d.handle_event(Event::Cancel),
            }
            wait(d.clone()).await;
            // The result stays for a while, then the reset of the host (or a new request) follows.
            if matches!(d.state().phase, Phase::Done(_) | Phase::Failed(_)) {
                // A new request may start over a finished one at once.
                if i % 3 == 0 {
                    d.handle_event(Event::Start { id: format!("{:016x}", 100 + i), source: Source::Pc });
                    assert_eq!(d.state().phase, Phase::Listening);
                    d.handle_event(Event::Watchdog);
                    // A reset from the earlier request is stale and changes nothing.
                }
                d.handle_event(Event::Reset);
            }
            assert_eq!(d.state().phase, Phase::Idle, "request {i} returns to idle");
            assert_eq!(d.state().id, None);
        }
        assert_eq!(fake.published.lock().unwrap().last().unwrap().state, "idle");
    }

    #[tokio::test]
    async fn the_driver_cancels_an_unanswered_confirmation_and_never_executes() {
        let fake = Arc::new(Fake::default());
        *fake.transcript.lock().unwrap() = "sleep computer".into();
        let d = Driver::with_confirm_timeout(tokio::runtime::Handle::current(), fake.clone(), 60);
        d.handle_event(start(Source::Phone));
        d.push_audio(&[1u8; 3200]);
        d.handle_event(Event::AudioEnd);
        settle(&fake, "confirm").await;
        settle(&fake, "done").await;
        assert_eq!(fake.published.lock().unwrap().last().unwrap().reply.as_deref(), Some(msg::CANCELLED));
        assert!(fake.executed.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn the_driver_runs_a_confirmed_call_once() {
        let fake = Arc::new(Fake::default());
        *fake.transcript.lock().unwrap() = "sleep computer".into();
        let d = Driver::new(tokio::runtime::Handle::current(), fake.clone());
        d.handle_event(start(Source::Phone));
        d.push_audio(&[1u8; 3200]);
        d.handle_event(Event::AudioEnd);
        settle(&fake, "confirm").await;
        tokio::time::sleep(ANSWER_SETTLE).await;
        d.handle_event(Event::Confirm { id: "00112233aabbccdd".into(), yes: true });
        d.handle_event(Event::Confirm { id: "00112233aabbccdd".into(), yes: true });
        settle(&fake, "done").await;
        assert_eq!(fake.executed.lock().unwrap().len(), 1);
    }

    #[test]
    fn fixed_phrases_carry_i18n_keys_and_free_text_does_not() {
        let (s, _) = run(vec![start(Source::Phone), Event::AudioEnd, said("   ")]);
        let i = s.info();
        assert_eq!((i.reply_key, i.reply.as_deref()), (Some("voice.reply.didnt_catch"), Some(msg::DIDNT_CATCH)));
        let (s, _) = run(vec![start(Source::Phone), Event::AudioEnd, said("sleep pc")]);
        let c = s.info().confirm.unwrap();
        assert_eq!((c.key, c.text.as_str()), (Some("voice.confirm.sleep"), "Put the computer to sleep"));
        let (s, _) = run(vec![start(Source::Phone), Event::AudioEnd, said("sleep pc"), Event::Confirm { id: "00112233aabbccdd".into(), yes: false }]);
        assert_eq!(s.info().reply_key, Some("voice.reply.cancelled"));
        // The model's own answer is free text: no key.
        let (done, _) = run(vec![start(Source::Phone), Event::AudioEnd, said("such a lovely day"), Event::LlmAnswer(Some((RawCall { tool: "open_app".into(), args: json!({ "name": "calculator" }) }, Some("Opening it".into())))), Event::Executed(Ok(String::new()))]);
        let i = done.info();
        assert_eq!((i.reply_key, i.reply.as_deref()), (None, Some("Opening it")));
    }

    #[test]
    fn a_microphone_that_fails_ends_the_request_and_stops_the_capture() {
        let (t, c) = (table(), ctx());
        let env = Env { table: &t, ctx: &c, confirm_ms: CONFIRM_TIMEOUT_MS, dictate: false };
        let (listening, _) = step(&State::idle(), Event::Start { id: "0011223344556677".into(), source: Source::Pc }, 0, &env);
        let (failed, effects) = step(&listening, Event::CaptureFailed(msg::NO_MIC.into()), 1, &env);
        assert_eq!(failed.phase, Phase::Failed(msg::MIC_UNAVAILABLE.into()));
        assert_eq!(failed.info().reply_key, Some("voice.reply.mic_unavailable"));
        assert_eq!(effects, [Effect::StopCapture]);
        let (other, _) = step(&listening, Event::CaptureFailed("Microphone stopped".into()), 1, &env);
        assert_eq!(other.info().reply_key, Some("voice.reply.mic_unavailable"));
        // Outside of a recording it changes nothing.
        assert_eq!(step(&State::idle(), Event::CaptureFailed("x".into()), 1, &env).0, State::idle());
    }

    #[test]
    fn nothing_said_and_the_watchdog_end_the_request_with_their_own_phrases() {
        let (t, c) = (table(), ctx());
        let env = Env { table: &t, ctx: &c, confirm_ms: CONFIRM_TIMEOUT_MS, dictate: false };
        let (listening, _) = step(&State::idle(), Event::Start { id: "0011223344556677".into(), source: Source::Pc }, 0, &env);
        let (quiet, effects) = step(&listening, Event::NoSpeech, 1, &env);
        assert_eq!((quiet.phase.clone(), quiet.info().reply_key), (Phase::Failed(msg::NO_SPEECH.into()), Some("voice.reply.no_speech")));
        assert_eq!(effects, [Effect::StopCapture], "the sound does not go to recognition");
        for phase in [Phase::Listening, Phase::Transcribing, Phase::Loading, Phase::Thinking] {
            let mut s = listening.clone();
            s.phase = phase;
            let (w, effects) = step(&s, Event::Watchdog, 1, &env);
            assert_eq!((w.phase.clone(), w.info().reply_key, effects), (Phase::Failed(msg::WRONG.into()), Some("voice.reply.wrong"), vec![Effect::StopCapture]));
        }
        assert_eq!(step(&State::idle(), Event::Watchdog, 1, &env).0, State::idle());
        let (done, _) = step(&quiet, Event::Watchdog, 1, &env);
        assert_eq!(done, quiet, "a finished request is not touched");
    }

    // ---- T72.7: the orb of the field of the Talk screen ----

    /// A recognition that gives one more word with every look, and keeps what it was asked and told.
    #[derive(Default)]
    struct Orb {
        looks: std::sync::atomic::AtomicUsize,
        executed: Mutex<Vec<ToolCall>>,
        published: Mutex<Vec<VoiceInfo>>,
        drafts: Mutex<Vec<(String, String)>>,
    }

    impl Ports for Orb {
        fn env(&self) -> (Arc<Table>, Context) {
            (Arc::new(table()), ctx())
        }
        fn transcribe(&self, _: Vec<u8>) -> BoxFut<Result<String, String>> {
            // What sounds like a command: a `draft` must not do it.
            Box::pin(async { Ok("sleep computer".to_string()) })
        }
        fn partial(&self, _: Vec<u8>) -> BoxFut<Option<String>> {
            let n = self.looks.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
            Box::pin(async move { Some(vec!["word"; n].join(" ")) })
        }
        fn ask_llm(&self, _: String, _: Context) -> BoxFut<Option<(RawCall, Option<String>)>> {
            Box::pin(async { None })
        }
        fn execute(&self, call: ToolCall) -> BoxFut<Result<String, String>> {
            self.executed.lock().unwrap().push(call);
            Box::pin(async { Ok("Done".to_string()) })
        }
        fn capture(&self, _: bool) {}
        fn publish(&self, info: VoiceInfo) {
            self.published.lock().unwrap().push(info);
        }
        fn draft(&self, id: String, text: String) {
            self.drafts.lock().unwrap().push((id, text));
        }
    }

    fn orb() -> (Driver, Arc<Orb>) {
        let ports = Arc::new(Orb::default());
        (Driver::new(tokio::runtime::Handle::current(), ports.clone()), ports)
    }

    #[tokio::test]
    async fn the_partial_words_come_at_least_four_times_a_second_while_the_orb_records() {
        let (d, ports) = orb();
        let id = d.listen(ListenMode::Send).unwrap();
        d.note_speech(300);
        d.push_audio(&[1u8; 3200]);
        tokio::time::sleep(Duration::from_millis(1_100)).await;
        let heard: Vec<String> = ports.published.lock().unwrap().iter().filter(|i| i.state == "listening" && i.id.as_deref() == Some(id.as_str())).filter_map(|i| i.heard.clone()).collect();
        assert!(heard.len() >= 4, "{heard:?}");
        assert!(heard.windows(2).all(|w| w[0] != w[1]), "only a new text is published: {heard:?}");
        // The words grow and go on only while it records: after the end of the phrase nothing is published more.
        d.handle_event(Event::Cancel);
        let after = ports.published.lock().unwrap().len();
        tokio::time::sleep(Duration::from_millis(600)).await;
        assert_eq!(ports.published.lock().unwrap().len(), after);
    }

    #[tokio::test]
    async fn a_draft_gives_its_words_and_does_nothing_even_when_they_are_a_command() {
        let (d, ports) = orb();
        let id = d.listen(ListenMode::Draft).unwrap();
        assert_eq!(d.listen(ListenMode::Send), Err("busy".to_string()), "one request at a time");
        d.note_speech(500);
        d.push_audio(&[1u8; 3200]);
        // The window ends it: the words come back as `voice_draft`, the state is idle, nothing ran.
        d.listen_stop(&id);
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(*ports.drafts.lock().unwrap(), [(id.clone(), "sleep computer".to_string())]);
        assert!(ports.executed.lock().unwrap().is_empty());
        assert_eq!(d.state().phase, Phase::Idle);
        // A draft that heard nothing still ends, with empty words.
        let silent = d.listen(ListenMode::Draft).unwrap();
        d.handle_event(Event::NoSpeech);
        assert_eq!(ports.drafts.lock().unwrap().last(), Some(&(silent, String::new())));
        assert_eq!(d.state().phase, Phase::Idle);
    }

    #[tokio::test]
    async fn a_send_is_a_spoken_request_and_stopping_it_gives_it_up() {
        let (d, ports) = orb();
        let id = d.listen(ListenMode::Send).unwrap();
        d.note_speech(500);
        d.push_audio(&[1u8; 3200]);
        // Another id changes nothing.
        d.listen_stop("ffffffffffffffff");
        assert_eq!(d.state().phase, Phase::Listening);
        d.listen_stop(&id);
        assert_eq!(d.state().phase, Phase::Idle);
        assert!(ports.drafts.lock().unwrap().is_empty() && ports.executed.lock().unwrap().is_empty());
        // Left alone, it is done like a request said aloud: recognised, understood, a risky one asks.
        let id = d.listen(ListenMode::Send).unwrap();
        d.note_speech(500);
        d.push_audio(&[1u8; 3200]);
        d.handle_event(Event::AudioEnd);
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(matches!(d.state().phase, Phase::Confirming { .. }), "{:?}", d.state().phase);
        assert_eq!(d.state().id.as_deref(), Some(id.as_str()));
        assert!(ports.drafts.lock().unwrap().is_empty());
    }
}
