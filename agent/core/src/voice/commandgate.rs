//! T73.22: one consent check for everything a spoken command does. What sends keys into the window in front, or moves
//! it, asks for that window ([`CommandGate::press`]); everything else only that the command was not taken back and, in
//! a phrase of several commands, that the person has done nothing ([`CommandGate::go`]). Text that is typed or pasted
//! asks the same between its characters (`ScreenRun::check_command`).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use super::permit::Consent;
use super::play::{Go, Opened, Step};
use super::screenrun::ScreenRun;
use super::winops::WindowOp;
use crate::actions::{ActionRunner, StepGate};
use crate::model::{Action, WindowSpec};

/// What an action opens; `None`: nothing.
pub type Opens = Box<dyn Fn(&Action) -> Option<Opened> + Send + Sync>;

pub struct CommandGate {
    /// `None` without the help on the screen: there is nothing to ask.
    command: Option<(Arc<ScreenRun>, Consent)>,
    opens: Opens,
    /// What a step of a button opened and has not been waited for yet.
    opened: Mutex<Option<Opened>>,
}

impl CommandGate {
    pub fn new(command: Option<(Arc<ScreenRun>, Consent)>, opens: Opens) -> Arc<CommandGate> {
        Arc::new(CommandGate { command, opens, opened: Mutex::new(None) })
    }

    pub fn go(&self) -> Result<(), String> {
        self.command.as_ref().map_or(Ok(()), |(screen, consent)| screen.check_taken_back(*consent))
    }

    /// Right before keys: in a phrase the window in front must be the one the phrase knows. What an earlier step of the
    /// same button opened is waited for first.
    pub fn press(&self) -> Result<(), String> {
        let Some((screen, consent)) = &self.command else { return Ok(()) };
        let opened = self.opened.lock().unwrap().take();
        if let Some(what) = opened {
            screen.chain_settle(*consent, Some(&what), false)?;
        }
        screen.check_command(*consent, true)
    }

    fn phrase(&self) -> Option<&(Arc<ScreenRun>, Consent)> {
        self.command.as_ref().filter(|(_, consent)| consent.in_phrase())
    }
}

impl StepGate for CommandGate {
    fn cancelled(&self) -> bool {
        self.command.as_ref().is_some_and(|(screen, consent)| screen.cancels() != consent.cancels())
    }

    fn before(&self, action: &Action) -> Result<(), String> {
        if let Action::Hotkey { keys, .. } = action {
            self.press()?;
            if matches!(keys.as_slice(), [only] if only.eq_ignore_ascii_case("esc") || only.eq_ignore_ascii_case("escape")) {
                our_esc();
            }
            return Ok(());
        }
        self.go()?;
        if let Some((screen, consent)) = self.phrase() {
            if (self.opens)(action).is_some() {
                screen.opening(*consent);
            }
        }
        Ok(())
    }

    fn after(&self, action: &Action) {
        // Keys open nothing that could be waited for: the keys after them ask for the same window.
        if self.phrase().is_some() && !matches!(action, Action::Hotkey { .. }) {
            if let Some(what) = (self.opens)(action) {
                *self.opened.lock().unwrap() = Some(what);
            }
        }
    }
}

/// Esc that is a key of our own command is not the person's "cancel": it is passed over for this long.
const OUR_ESC_MS: u64 = 500;
static OUR_ESC: AtomicU64 = AtomicU64::new(0);

fn since_start() -> u64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}

fn our_esc() {
    OUR_ESC.store(since_start(), Ordering::SeqCst);
}

/// Whether the Esc that was just heard is the one our own command sent.
pub fn was_our_esc() -> bool {
    let at = OUR_ESC.load(Ordering::SeqCst);
    at != 0 && since_start().saturating_sub(at) < OUR_ESC_MS
}

/// The runner of the actions behind the gate of one command: nothing goes through without it.
pub struct GatedRunner {
    runner: Arc<dyn ActionRunner>,
    gate: Arc<CommandGate>,
}

impl GatedRunner {
    pub fn new(runner: Arc<dyn ActionRunner>, gate: Arc<CommandGate>) -> GatedRunner {
        GatedRunner { runner, gate }
    }
}

impl ActionRunner for GatedRunner {
    fn run(&self, id: &str, action: &Action) -> Result<(), String> {
        self.gate.before(action)?;
        self.runner.run(id, action)?;
        self.gate.after(action);
        Ok(())
    }

    /// Maximize, minimize, close: the window in front.
    fn window(&self, op: WindowOp) -> Result<(), String> {
        self.gate.press()?;
        self.runner.window(op)
    }

    fn seek(&self, seconds: i32) -> Result<(), String> {
        self.gate.go()?;
        self.runner.seek(seconds)
    }

    fn media(&self, step: &Step) -> bool {
        if self.gate.go().is_err() {
            return false;
        }
        let gate = self.gate.clone();
        let go: Go = Arc::new(move || gate.go().is_ok());
        self.runner.media_gated(step, go)
    }

    fn to_front(&self, program: &str) -> bool {
        self.gate.go().is_ok() && self.runner.to_front(program)
    }

    fn layout(&self, windows: &[WindowSpec]) -> usize {
        if self.gate.go().is_err() {
            return 0;
        }
        self.runner.layout(windows)
    }
}

/// T73.22: every command there can be, what it does and where the consent is asked. The `match` has no catch-all arm:
/// a new command does not build until it has its row here.
#[cfg(test)]
mod table {
    use crate::model::{HaService, MediaOp, ShotArea, SystemOp};
    use crate::voice::extra::{AlarmOp, Chance, DesktopOp, Extra, Info, RadioOp, StopwatchOp};
    use crate::voice::followup::Kind as Reply;
    use crate::voice::play::{goes_into_front, Places};
    use crate::voice::quick::{Brightness, BrowserOp, DiscordKey, EditKey, PageKey, Quick, SysTarget, Talk};
    use crate::voice::screenhelp::UiAction;
    use crate::voice::screensearch::Search;
    use crate::voice::tools::{GuideCtl, MicOp, ShowOp, ToolCall as T, VoiceChange, VolumeOp};
    use crate::voice::winops::WindowOp;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Does {
        /// Characters into the window in front.
        Types,
        /// Keys or an act on the window in front.
        Keys,
        /// A press in a window it has found itself.
        Press,
        /// A key that no program in front takes as typing: media, recording, Discord.
        GlobalKey,
        /// Opens, closes or switches something.
        Acts,
        Nothing,
    }

    const START: &str = "check_start in execute_for, nothing is awaited after it";
    const GO: &str = "CommandGate::go right before it";
    const PRESS: &str = "CommandGate::press right before the keys";
    const TYPING: &str = "typing_gate: check_command before the first character and between them";
    const TASK: &str = "the task's own Permit before every step (T73.18)";
    const PLAY: &str = "CommandGate::go right before the first result is pressed";

    macro_rules! rows {
        ($($pattern:pat => $sample:expr, $name:literal, $does:ident, $gate:expr;)*) => {
            fn row(call: &T) -> (&'static str, Does, &'static str) {
                match call {
                    $($pattern => ($name, Does::$does, $gate),)*
                }
            }
            fn samples() -> Vec<T> {
                vec![$($sample),*]
            }
        };
    }

    fn s() -> String {
        "x".into()
    }

    rows! {
        T::RunAction { .. } => T::RunAction { action_id: s() }, "run_action (a button)", Keys, "CommandGate before every step, in and after a pause";
        T::OpenApp { .. } => T::OpenApp { name: s(), program: s() }, "open_app", Acts, GO;
        T::SwitchApp { .. } => T::SwitchApp { name: s(), program: s() }, "switch_app", Acts, GO;
        T::CloseApp { .. } => T::CloseApp { name: s(), program: s() }, "close_app", Acts, GO;
        T::ShowDesktop => T::ShowDesktop, "show_desktop", Keys, PRESS;
        T::WindowOtherMonitor => T::WindowOtherMonitor, "window_other_monitor", Keys, PRESS;
        T::WhichMonitor => T::WhichMonitor, "which_monitor", Nothing, "";
        T::LyricsWindow { .. } => T::LyricsWindow { show: true }, "lyrics_window", Nothing, "";
        T::LyricsFold => T::LyricsFold, "lyrics_fold", Nothing, "";
        T::AppPlay { .. } => T::AppPlay { name: s(), program: s(), query: None }, "app_play", Press, PLAY;
        T::YoutubePlay { .. } => T::YoutubePlay { query: s() }, "youtube_play", Press, PLAY;
        T::ReplyAction { .. } => T::ReplyAction { kind: Reply::Insert }, "reply_action (insert)", Types, TYPING;
        T::Status { .. } => T::Status { topic: crate::voice::status::Topic::Cpu }, "status", Nothing, "";
        T::FindOnScreen { .. } => T::FindOnScreen { query: None, }, "find_on_screen (highlights)", Nothing, "";
        T::UiAct { .. } => T::UiAct { target: None, action: UiAction::Click }, "ui_act", Press, "check_command in act_for and the Permit right before the press";
        T::Guide { .. } => T::Guide { goal: s() }, "guide (highlights)", Nothing, "";
        T::GuideRecord { .. } => T::GuideRecord { goal: s() }, "guide_record (reads)", Nothing, "";
        T::GuideControl { .. } => T::GuideControl { kind: GuideCtl::Next }, "guide_control (\"continue\" goes on with a task)", Nothing, TASK;
        T::ScreenTask { .. } => T::ScreenTask { goal: None, press_only: false, slot: 0 }, "screen_task", Press, TASK;
        T::FolderSearch(..) => T::FolderSearch(Search { said: s(), typed: s(), kind: None, whole: false }), "folder_search", Press, TASK;
        T::ScreenNumbers => T::ScreenNumbers, "screen_numbers", Nothing, "";
        T::ScreenMode { .. } => T::ScreenMode { show_only: true }, "screen_mode", Nothing, "";
        T::ReadAloud => T::ReadAloud, "read_aloud (Ctrl+C)", Keys, PRESS;
        T::ReplyVoice(..) => T::ReplyVoice(VoiceChange::Faster), "reply_voice", Nothing, "";
        T::StopReading => T::StopReading, "stop_reading", Nothing, "";
        T::Window(..) => T::Window(WindowOp::Close), "window", Keys, PRESS;
        T::Mic(..) => T::Mic(MicOp::Toggle), "mic", Acts, GO;
        T::Help => T::Help, "help", Nothing, "";
        T::MediaSeek { .. } => T::MediaSeek { seconds: 10 }, "media_seek", Acts, GO;
        T::ModeRun { .. } => T::ModeRun { name: s() }, "mode_run", Acts, "go before every launch, in the pause and before every place";
        T::ModeSave { .. } => T::ModeSave { name: s() }, "mode_save", Nothing, "";
        T::NotesRecord { .. } => T::NotesRecord { start: None }, "notes_record", Nothing, "";
        T::MemoryTop => T::MemoryTop, "memory_top", Nothing, "";
        T::Ha { .. } => T::Ha { entity_id: s(), service: HaService::Toggle, name: s() }, "ha", Acts, GO;
        T::CloseHeavy { .. } => T::CloseHeavy { exe: s(), name: s(), force: false }, "close_heavy", Acts, GO;
        T::Volume(..) => T::Volume(VolumeOp::Up), "volume", Acts, GO;
        T::Media(..) => T::Media(MediaOp::PlayPause), "media", GlobalKey, GO;
        T::GoPage { .. } => T::GoPage { page_id: s(), name: s() }, "go_page", Nothing, "";
        T::OpenUrl { .. } => T::OpenUrl { url: s() }, "open_url", Acts, GO;
        T::TypeText { .. } => T::TypeText { text: s() }, "type_text", Types, TYPING;
        T::PasteText { .. } => T::PasteText { text: s() }, "paste_text", Types, TYPING;
        T::DictationTranslate { .. } => T::DictationTranslate { to: None }, "dictation_translate", Nothing, "";
        T::Show(..) => T::Show(ShowOp::Start), "show_me_once", Nothing, "";
        T::MediaPlay => T::MediaPlay, "media_play", GlobalKey, GO;
        T::AddButton { .. } => T::AddButton { catalog_id: s(), page_id: s() }, "add_button", Nothing, "";
        T::SetupButton { .. } => T::SetupButton { catalog_id: s() }, "setup_button", Nothing, "";
        T::SaveButton { .. } => T::SaveButton { page_id: s(), label: s(), calls: Vec::new() }, "save_button", Nothing, "";
        T::Screenshot(..) => T::Screenshot(ShotArea::Screen), "screenshot", Acts, GO;
        T::SystemTheme(..) => T::SystemTheme(crate::wintheme::Wanted::Dark), "system_theme", Acts, START;
        T::AppearanceSettings => T::AppearanceSettings, "appearance_settings", Acts, START;
        T::Dictate => T::Dictate, "dictate", Nothing, "";
        T::Timer { .. } => T::Timer { minutes: 1, label: None }, "timer", Nothing, "";
        T::System(..) => T::System(SystemOp::Lock), "system", Acts, GO;
        T::TextTransform { .. } => T::TextTransform { op: crate::voice::textops::Op::Fix, lang: None, text: None }, "text_transform", Types, "Ctrl+C and the paste behind typing_gate";
        T::ScreenAsk { .. } => T::ScreenAsk { question: s() }, "screen_ask", Nothing, "";
        T::Calc { .. } => T::Calc { expr: s() }, "calc", Nothing, "";
        T::Ask { .. } => T::Ask { question: s() }, "ask", Nothing, "";
        T::Remind { .. } => T::Remind { text: s(), when: crate::assistant::When::InMinutes(1), repeat: None }, "remind", Nothing, "";
        T::RemindersShow => T::RemindersShow, "reminders_show", Nothing, "";
        T::Schedules(..) => T::Schedules(crate::automations::said::Talk::List), "schedules", Nothing, "";
        T::DayBrief => T::DayBrief, "day_brief", Nothing, "";
        T::Calendar { .. } => T::Calendar { when: crate::calendar::Ask::Today }, "calendar", Nothing, "";
        T::MemoryAdd { .. } => T::MemoryAdd { text: s() }, "memory_add", Nothing, "";
        T::MemoryRemove { .. } => T::MemoryRemove { text: s() }, "memory_remove", Nothing, "";
        T::ListAdd { .. } => T::ListAdd { list: s(), item: s() }, "list_add", Nothing, "";
        T::ListShow { .. } => T::ListShow { list: s() }, "list_show", Nothing, "";
        T::ListRemove { .. } => T::ListRemove { list: s(), item: None }, "list_remove", Nothing, "";
        T::Quick(Quick::Edit(..)) => T::Quick(Quick::Edit(EditKey::Paste)), "quick: edit keys", Keys, PRESS;
        T::Quick(Quick::Browser(..)) => T::Quick(Quick::Browser(BrowserOp::NewTab)), "quick: browser keys", Keys, PRESS;
        T::Quick(Quick::Page(..)) => T::Quick(Quick::Page(PageKey::PageDown)), "quick: page keys", Keys, PRESS;
        T::Quick(Quick::WindowSwitch) => T::Quick(Quick::WindowSwitch), "quick: window switch (Alt+Tab)", Keys, PRESS;
        T::Quick(Quick::Snap { .. }) => T::Quick(Quick::Snap { left: true }), "quick: snap (Win+arrow)", Keys, PRESS;
        T::Quick(Quick::MediaStop) => T::Quick(Quick::MediaStop), "quick: media stop", GlobalKey, START;
        T::Quick(Quick::Brightness(..)) => T::Quick(Quick::Brightness(Brightness::Up)), "quick: brightness", Acts, START;
        T::Quick(Quick::ScreenRecord { .. }) => T::Quick(Quick::ScreenRecord { start: true }), "quick: screen record", GlobalKey, PRESS;
        T::Quick(Quick::Discord(..)) => T::Quick(Quick::Discord(DiscordKey::Mute)), "quick: discord", GlobalKey, PRESS;
        T::Quick(Quick::OpenSystem(..)) => T::Quick(Quick::OpenSystem(SysTarget::Notepad)), "quick: open_system", Acts, "go before a launch, press before keys";
        T::Quick(Quick::TimerList) => T::Quick(Quick::TimerList), "quick: timer list", Nothing, "";
        T::Quick(Quick::TimerCancel) => T::Quick(Quick::TimerCancel), "quick: timer cancel", Nothing, "";
        T::Quick(Quick::ShutdownIn(..)) => T::Quick(Quick::ShutdownIn(5)), "quick: shutdown in", Acts, GO;
        T::Quick(Quick::CancelShutdown) => T::Quick(Quick::CancelShutdown), "quick: cancel shutdown", Acts, GO;
        T::Quick(Quick::Talk(..)) => T::Quick(Quick::Talk(Talk::Hello)), "quick: small talk", Nothing, "";
        T::Extra(Extra::Desktop(..)) => T::Extra(Extra::Desktop(DesktopOp::New)), "extra: virtual desktop", Keys, PRESS;
        T::Extra(Extra::Info(..)) => T::Extra(Extra::Info(Info::Weekday)), "extra: info", Nothing, "";
        T::Extra(Extra::AudioList) => T::Extra(Extra::AudioList), "extra: audio list", Nothing, "";
        T::Extra(Extra::AudioOutput) => T::Extra(Extra::AudioOutput), "extra: sound settings", Acts, GO;
        T::Extra(Extra::AppVolume { .. }) => T::Extra(Extra::AppVolume { name: s(), program: s(), op: VolumeOp::Up }), "extra: volume of a program", Acts, GO;
        T::Extra(Extra::Radio(..)) => T::Extra(Extra::Radio(RadioOp::WifiOn)), "extra: radio", Acts, GO;
        T::Extra(Extra::Alarm(..)) => T::Extra(Extra::Alarm(AlarmOp::List)), "extra: alarm", Nothing, "";
        T::Extra(Extra::Stopwatch(..)) => T::Extra(Extra::Stopwatch(StopwatchOp::Start)), "extra: stopwatch", Nothing, "";
        T::Extra(Extra::Convert { .. }) => T::Extra(Extra::Convert { value: 1.0, from: "m", to: "ft" }), "extra: convert", Nothing, "";
        T::Extra(Extra::Chance(..)) => T::Extra(Extra::Chance(Chance::Coin)), "extra: chance", Nothing, "";
        T::Extra(Extra::Drive(..)) => T::Extra(Extra::Drive('c')), "extra: open a drive", Acts, GO;
    }

    /// Whatever types or presses says where the consent is asked, and what goes into the window in front is known to the
    /// rule of the window of a phrase.
    #[test]
    fn t7322_every_command_that_types_or_presses_says_where_consent_is_asked() {
        let none = Places { browser: &|| None, action: &|_| None, mode: &|_| Vec::new() };
        let mut names = std::collections::HashSet::new();
        for call in samples() {
            let (name, does, gate) = row(&call);
            assert!(names.insert(name), "{name}: its sample has the row of another command");
            if does != Does::Nothing {
                assert!(!gate.is_empty(), "{name}: {does:?} without a place where the consent is asked");
            }
            if matches!(does, Does::Types | Does::Keys) {
                assert!(goes_into_front(&call, &none), "{name}: goes into the window in front");
            }
            println!("| {name} | {does:?} | {gate} |");
        }
    }
}
