//! T43.1: music in a program and the first video of YouTube: what is done, in which order. Everything that touches the
//! PC goes through the runner (`ActionRunner::run` and `ActionRunner::media`), so a copy with `--dry-run` touches
//! nothing. The Windows side of the steps is at the end: media sessions, windows and UI Automation.

use std::path::PathBuf;

use super::status;
use super::tools::percent_encode;
use crate::actions::ActionRunner;
use crate::model::Action;

/// The answer when the search is open and its first result could not be started.
pub const SEARCH_OPENED: &str = "Opened the search";
pub const SEARCH_KEY: &str = "voice.reply.search_opened";

/// A new window of a program is waited for this long, its music session that long, a first result that long.
pub const WINDOW_WAIT_MS: u64 = 5_000;
pub const SESSION_WAIT_MS: u64 = 8_000;
pub const RESULT_WAIT_MS: u64 = 8_000;
/// A site that was just opened.
pub const SITE_WAIT_MS: u64 = 1_500;

/// A step that is not an action of `actions.json`. The answer of `ActionRunner::media` says whether it succeeded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Whether the program has a window now.
    IsRunning { program: String },
    /// Waits for a window of a program that was just opened. `before`: the window that was in front before the command,
    /// whose title says nothing about it (T73.21).
    WaitWindow { program: String, name: String, before: u64 },
    /// Waits for the music session of the program and starts playing in it.
    PlayIn { program: String, name: String },
    /// A moment for a site that was just opened.
    WaitSite,
    /// Starts the first result of the Spotify search that was just opened.
    FirstSpotify { program: String },
    /// Starts the first video of the YouTube search for `query` that was just opened.
    FirstVideo { query: String },
}

impl Step {
    /// For the log of a dry run: the name of the step, never a query.
    pub fn name(&self) -> &'static str {
        match self {
            Step::IsRunning { .. } => "is_running",
            Step::WaitWindow { .. } => "wait_window",
            Step::PlayIn { .. } => "play_in",
            Step::WaitSite => "wait_site",
            Step::FirstSpotify { .. } => "first_spotify",
            Step::FirstVideo { .. } => "first_video",
        }
    }
}

/// T73.22: whether the command a step belongs to may still press: asked right before the press.
pub type Go = std::sync::Arc<dyn Fn() -> bool + Send + Sync>;

/// How a program of the list is started.
pub fn open_action(name: &str, program: &str) -> Result<Action, String> {
    let call = super::tools::ToolCall::OpenApp { name: name.to_string(), program: program.to_string() };
    super::host::tool_action(&call).map(|(action, _)| action)
}

fn search_opened() -> String {
    status::encode(&status::Answer { key: SEARCH_KEY, args: Default::default(), text: SEARCH_OPENED.into() })
}

pub fn spotify_uri(query: &str) -> String {
    format!("spotify:search:{}", percent_encode(query))
}

pub fn youtube_url(query: &str) -> String {
    format!("https://www.youtube.com/results?search_query={}", percent_encode(query))
}

/// Music in a program: opened when it is not running, then "play" in its session (without one, the play key). With a
/// `query` (Spotify): its search, then the first result.
pub fn app_play(runner: &dyn ActionRunner, name: &str, program: &str, query: Option<&str>) -> Result<String, String> {
    if let Some(query) = query {
        let open = Action::Launch { name: name.to_string(), toggle_var: None, program: crate::installed::explorer(), args: Some(vec![spotify_uri(query)]), cwd: None, hidden: None, aumid: None };
        runner.run("voice", &open)?;
        if !runner.media(&Step::FirstSpotify { program: program.to_string() }) {
            return Ok(search_opened());
        }
        // The button of a track that plays already is its pause: after a moment the music is started again if so.
        runner.media(&Step::WaitSite);
        runner.media(&Step::PlayIn { program: program.to_string(), name: name.to_string() });
        return Ok(String::new());
    }
    if !runner.media(&Step::IsRunning { program: program.to_string() }) {
        runner.run("voice", &open_action(name, program)?)?;
    }
    if !runner.media(&Step::PlayIn { program: program.to_string(), name: name.to_string() }) {
        runner.run("voice", &Action::Media { name: "voice".into(), toggle_var: None, op: crate::model::MediaOp::PlayPause })?;
    }
    Ok(String::new())
}

pub fn youtube_play(runner: &dyn ActionRunner, query: &str) -> Result<String, String> {
    runner.run("voice", &Action::OpenUrl { name: "voice".into(), toggle_var: None, url: youtube_url(query) })?;
    Ok(if runner.media(&Step::FirstVideo { query: query.to_string() }) { String::new() } else { search_opened() })
}

/// T73.20: what has to be in front before the next command of a phrase goes on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opened {
    /// A window of this program (`name` also counts in the title of a window that was not in front before; empty: the
    /// title says nothing).
    Program { program: String, name: String },
    /// The Settings of Windows.
    Settings,
    /// A File Explorer window that shows this folder.
    Folder(PathBuf),
    /// Something is opened that cannot be named: nothing is typed or pressed after it (T73.21).
    Unknown,
}

/// T73.21: what the names in a call stand for on this PC.
pub struct Places<'a> {
    /// The exe that opens a web page.
    pub browser: &'a dyn Fn() -> Option<String>,
    /// The saved button with this id.
    pub action: &'a dyn Fn(&str) -> Option<Action>,
    /// The programs of the saved mode with this name.
    pub mode: &'a dyn Fn(&str) -> Vec<String>,
}

fn program(program: impl Into<String>) -> Opened {
    Opened::Program { program: program.into(), name: String::new() }
}

impl Places<'_> {
    fn browser_window(&self) -> Opened {
        (self.browser)().map_or(Opened::Unknown, program)
    }

    /// A web page is shown by the browser; any other link by a program that the link does not name.
    fn link(&self, url: &str) -> Opened {
        let url = url.trim_start().to_ascii_lowercase();
        if url.starts_with("http://") || url.starts_with("https://") { self.browser_window() } else { Opened::Unknown }
    }
}

/// Programs that only run something else: what comes up is not theirs.
const HOSTS: &[&str] = &["cmd.exe", "powershell.exe", "pwsh.exe", "wscript.exe", "cscript.exe", "mshta.exe", "rundll32.exe", "conhost.exe", "wt.exe", "python.exe", "pythonw.exe", "py.exe", "node.exe", "java.exe", "javaw.exe"];

/// What a "launch" button brings up.
fn launched(path: &str, aumid: Option<&str>, args: Option<&[String]>, hidden: bool) -> Opened {
    if let Some(aumid) = aumid.filter(|a| !a.is_empty()) {
        return program(format!("{}{aumid}", crate::installed::STORE_PREFIX));
    }
    if crate::installed::store_family(path).is_some() {
        return program(path);
    }
    let file = path.rsplit(['\\', '/']).next().unwrap_or(path).to_ascii_lowercase();
    if file == "explorer.exe" {
        return match args.and_then(<[String]>::first) {
            Some(a) if crate::installed::store_family(a).is_some() => program(a.clone()),
            Some(a) if a.starts_with(super::winops::SETTINGS) => Opened::Settings,
            Some(a) if std::path::Path::new(a).is_dir() => Opened::Folder(a.into()),
            _ => Opened::Unknown,
        };
    }
    // A script, a document or a shortcut is not a program whose window could be waited for.
    if hidden || !file.ends_with(".exe") || HOSTS.contains(&file.as_str()) {
        return Opened::Unknown;
    }
    program(path)
}

fn system_opens(op: crate::model::SystemOp) -> Option<Opened> {
    use crate::model::SystemOp;
    match op {
        SystemOp::TaskManager => Some(program("Taskmgr.exe")),
        SystemOp::Settings => Some(Opened::Settings),
        SystemOp::Explorer => Some(Opened::Unknown),
        _ => None,
    }
}

/// What a saved button opens; a sequence: what its last step that opens something does, unless one cannot be named.
fn action_opens(action: &Action, places: &Places, depth: u8) -> Option<Opened> {
    match action {
        Action::Launch { program, args, hidden, aumid, .. } => Some(launched(program, aumid.as_deref(), args.as_deref(), *hidden == Some(true))),
        Action::OpenUrl { url, .. } => Some(places.link(url)),
        Action::Hotkey { .. } | Action::WindowsLayout { .. } => Some(Opened::Unknown),
        Action::Screenshot { area: crate::model::ShotArea::Region, .. } => Some(Opened::Unknown),
        Action::System { op, .. } => system_opens(*op),
        Action::Sequence { .. } if depth >= 3 => Some(Opened::Unknown),
        Action::Sequence { steps, .. } => steps
            .iter()
            .filter_map(|step| match step {
                crate::model::SequenceStep::Run { action_id } => (places.action)(action_id).and_then(|a| action_opens(&a, places, depth + 1)),
                crate::model::SequenceStep::Wait { .. } => None,
            })
            .reduce(|before, after| if before == Opened::Unknown { before } else { after }),
        _ => None,
    }
}

/// T73.22: what one action of a button opens.
pub fn button_opens(action: &Action, places: &Places) -> Option<Opened> {
    action_opens(action, places, 0)
}

/// T73.20: what a command opens.
pub fn opened_by(call: &super::tools::ToolCall, places: &Places) -> Option<Opened> {
    use super::extra::Extra;
    use super::quick::{Open, Quick};
    use super::tools::ToolCall;
    match call {
        ToolCall::OpenApp { name, program } | ToolCall::SwitchApp { name, program } | ToolCall::AppPlay { name, program, .. } => Some(Opened::Program { program: program.clone(), name: name.clone() }),
        ToolCall::OpenUrl { url } => Some(places.link(url)),
        ToolCall::YoutubePlay { .. } => Some(places.browser_window()),
        ToolCall::Quick(Quick::OpenSystem(target)) => Some(match super::quick::open_of(*target) {
            Open::System32(file) => program(file),
            Open::DefaultBrowser => places.browser_window(),
            Open::Uri(uri) if uri.starts_with(super::winops::SETTINGS) => Opened::Settings,
            Open::Folder(folder) => super::quick::folder_path(folder).map_or(Opened::Unknown, |path| Opened::Folder(path.into())),
            Open::Uri(_) | Open::Keys(_) | Open::Terminal => Opened::Unknown,
        }),
        ToolCall::Extra(Extra::Drive(letter)) => Some(Opened::Folder(format!("{letter}:\\").into())),
        ToolCall::Extra(Extra::AudioOutput) => Some(Opened::Settings),
        ToolCall::Quick(Quick::WindowSwitch) | ToolCall::Extra(Extra::Desktop(_)) | ToolCall::ShowDesktop | ToolCall::Help | ToolCall::AppearanceSettings | ToolCall::SetupButton { .. } | ToolCall::ScreenTask { .. } | ToolCall::FolderSearch(_) => Some(Opened::Unknown),
        ToolCall::System(op) => system_opens(*op),
        ToolCall::RunAction { action_id } => (places.action)(action_id).and_then(|a| action_opens(&a, places, 0)),
        ToolCall::ModeRun { name } => match (places.mode)(name).as_slice() {
            [] => None,
            [only] => Some(program(only.clone())),
            _ => Some(Opened::Unknown),
        },
        _ => None,
    }
}

/// T73.21: whether a command types, presses or sends keys into the window in front, so it must not run when that window
/// cannot be told. Whatever is not named here as harmless does.
pub fn goes_into_front(call: &super::tools::ToolCall, places: &Places) -> bool {
    use super::extra::Extra;
    use super::quick::{Open, Quick};
    use super::tools::ToolCall as T;
    match call {
        T::Volume(_) | T::Media(_) | T::MediaPlay | T::MediaSeek { .. } | T::Mic(_) | T::Status { .. } | T::Timers(_) | T::Calc { .. } => false,
        T::Remind { .. } | T::RemindersShow | T::ListAdd { .. } | T::ListShow { .. } | T::ListRemove { .. } | T::MemoryAdd { .. } | T::MemoryRemove { .. } | T::MemoryTop => false,
        T::Calendar { .. } | T::DayBrief | T::Ask { .. } | T::ReplyVoice(_) | T::StopReading | T::NotesRecord { .. } | T::Ha { .. } => false,
        T::DictationTranslate { .. } | T::LyricsWindow { .. } | T::GoPage { .. } | T::SystemTheme(_) | T::CloseHeavy { .. } => false,
        T::OpenApp { .. } | T::SwitchApp { .. } | T::CloseApp { .. } | T::OpenUrl { .. } | T::AppPlay { .. } | T::YoutubePlay { .. } => false,
        T::Quick(Quick::OpenSystem(target)) => matches!(super::quick::open_of(*target), Open::Keys(_)),
        T::Quick(Quick::MediaStop | Quick::Brightness(_) | Quick::Talk(_) | Quick::ShutdownIn(_) | Quick::CancelShutdown) => false,
        T::Extra(extra) => matches!(extra, Extra::Desktop(_)),
        T::RunAction { action_id } => !matches!(
            (places.action)(action_id),
            Some(Action::Media { .. } | Action::Audio { .. } | Action::Obs { .. } | Action::Twitch { .. } | Action::Youtube { .. } | Action::Http { .. } | Action::NotesRecord { .. } | Action::Ha { .. } | Action::Launch { .. } | Action::OpenUrl { .. })
        ),
        _ => true,
    }
}

/// T73.21: whether the name of a program (lower case) in the title says that it has opened its window: only in a window
/// that was not in front before the command.
pub fn named_window(window: u64, title: &str, name: &str, before: u64) -> bool {
    !name.is_empty() && window != before && title.to_lowercase().contains(name)
}

/// What a command of a chain waits for before the next one: the window of a program it opened, a moment for a site.
pub fn settle(runner: &dyn ActionRunner, call: &super::tools::ToolCall, before: u64) -> Result<(), String> {
    use super::tools::ToolCall;
    match call {
        ToolCall::OpenApp { name, program } => {
            if runner.media(&Step::WaitWindow { program: program.clone(), name: name.clone(), before }) {
                Ok(())
            } else {
                Err(format!("{name} did not open"))
            }
        }
        ToolCall::OpenUrl { .. } => {
            runner.media(&Step::WaitSite);
            Ok(())
        }
        _ => Ok(()),
    }
}

/// The hints a media session of a program is known by: the name of its exe or of its package, and its own name.
pub fn session_hints(program: &str, name: &str) -> Vec<String> {
    let plain = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    let file = match crate::installed::store_family(program) {
        Some(family) => family.rsplit_once('_').map_or(family, |(package, _)| package),
        None => program.rsplit(['\\', '/']).next().unwrap_or(program).trim_end_matches(".exe").trim_end_matches(".EXE"),
    };
    let mut out: Vec<String> = [plain(file), plain(name)].into_iter().filter(|h| h.len() >= 3).collect();
    out.dedup();
    out
}

/// Whether the id of a media session (`Spotify.exe`, `SpotifyAB.SpotifyMusic_...!Spotify`) is of the program.
pub fn session_of(source: &str, hints: &[String]) -> bool {
    let source: String = source.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
    hints.iter().any(|h| source.contains(h.as_str()))
}

/// Whether a window title is of the YouTube search for `query` ("<query> - YouTube - <browser>").
pub fn is_search_title(title: &str, query: &str) -> bool {
    let words = |s: &str| s.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
    let title = words(title);
    title.contains("youtube") && title.contains(&words(query))
}

#[cfg(windows)]
pub use win::{run_step, run_step_gated};

#[cfg(windows)]
mod win {
    use std::time::{Duration, Instant};

    use windows::core::BSTR;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern, IUIAutomationValuePattern, TreeScope_Descendants, UIA_AutomationIdPropertyId,
        UIA_ButtonControlTypeId, UIA_ControlTypePropertyId, UIA_DataGridControlTypeId, UIA_DataItemControlTypeId, UIA_InvokePatternId, UIA_NamePropertyId, UIA_ValuePatternId,
    };

    use super::*;
    use crate::voice::winops;

    /// Spotify names the table of its results so in every language of its interface.
    const SPOTIFY_RESULTS: &str = "Search results";
    const LOOK_EVERY: Duration = Duration::from_millis(500);

    /// Looks every `LOOK_EVERY` until `done` or `wait_ms` are over.
    fn until(wait_ms: u64, mut done: impl FnMut() -> bool) -> bool {
        let started = Instant::now();
        loop {
            if done() {
                return true;
            }
            if started.elapsed() >= Duration::from_millis(wait_ms) {
                return false;
            }
            std::thread::sleep(LOOK_EVERY);
        }
    }

    /// T78.4: a session that is waited for, to "play" in it; a request that was taken back starts nothing.
    pub(super) fn play_when_there(go: &Go, wait_ms: u64, mut resume: impl FnMut() -> bool) -> bool {
        let mut gone = false;
        until(wait_ms, || {
            gone = !go();
            gone || resume()
        }) && !gone
    }

    pub fn run_step(step: &Step) -> bool {
        run_step_gated(step, std::sync::Arc::new(|| true))
    }

    /// Looks as `until` does; a request that was taken back ends the looking.
    fn until_pressed(go: &Go, mut pressed: impl FnMut() -> bool) -> bool {
        let mut gone = false;
        until(RESULT_WAIT_MS, || {
            gone = !go();
            gone || pressed()
        }) && !gone
    }

    pub fn run_step_gated(step: &Step, go: Go) -> bool {
        match step {
            Step::IsRunning { program } => !winops::program_windows(program).is_empty(),
            Step::WaitWindow { program, name, before } => {
                let name = name.to_lowercase();
                // A program that starts another one to show its window is known by the name in the title.
                until(WINDOW_WAIT_MS, || !winops::program_windows(program).is_empty() || winops::titled_windows().iter().any(|w| named_window(w.0 as u64, &w.1, &name, *before)))
            }
            Step::PlayIn { program, name } => {
                let hints = session_hints(program, name);
                play_when_there(&go, SESSION_WAIT_MS, || crate::media_control::resume_in(&hints) == crate::media_control::SessionOutcome::Done)
            }
            Step::WaitSite => {
                std::thread::sleep(Duration::from_millis(SITE_WAIT_MS));
                true
            }
            Step::FirstSpotify { program } => {
                let program = program.clone();
                // The table of the search before this one is still there for a moment.
                std::thread::sleep(Duration::from_millis(SITE_WAIT_MS));
                on_com_thread(move |ui| until_pressed(&go, || winops::program_windows(&program).iter().any(|w| press_spotify(ui, *w, &go))))
            }
            Step::FirstVideo { query } => {
                let query = query.clone();
                on_com_thread(move |ui| {
                    until_pressed(&go, || winops::titled_windows().iter().filter(|w| is_search_title(&w.1, &query)).any(|w| press_video(ui, w.0, &go)))
                })
            }
        }
    }

    /// UI Automation on a thread of its own; a window that does not answer is given up on.
    fn on_com_thread(work: impl FnOnce(&IUIAutomation) -> bool + Send + 'static) -> bool {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            // SAFETY: COM is initialised and released on this thread; every object lives inside the call to `work`.
            let done = unsafe {
                let ready = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
                let done = CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER).is_ok_and(|ui| work(&ui));
                if ready {
                    CoUninitialize();
                }
                done
            };
            let _ = tx.send(done);
        });
        rx.recv_timeout(Duration::from_millis(RESULT_WAIT_MS + 4_000)).unwrap_or(false)
    }

    fn all(ui: &IUIAutomation, root: &IUIAutomationElement, property: windows::Win32::UI::Accessibility::UIA_PROPERTY_ID, value: VARIANT) -> Vec<IUIAutomationElement> {
        // SAFETY: plain queries on the thread that initialised COM.
        unsafe {
            let Ok(condition) = ui.CreatePropertyCondition(property, &value) else { return Vec::new() };
            let Ok(found) = root.FindAll(TreeScope_Descendants, &condition) else { return Vec::new() };
            (0..found.Length().unwrap_or(0)).filter_map(|i| found.GetElement(i).ok()).collect()
        }
    }

    fn invoke(element: &IUIAutomationElement) -> bool {
        // SAFETY: calls on an element of the thread that initialised COM.
        unsafe { element.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).is_ok_and(|p| p.Invoke().is_ok()) }
    }

    /// The buttons of the first row of the table of results; its "play" button is the last that can be pressed.
    fn spotify_buttons(ui: &IUIAutomation, window: isize) -> Vec<IUIAutomationElement> {
        // SAFETY: a handle that was just listed.
        let Ok(root) = (unsafe { ui.ElementFromHandle(HWND(window as *mut _)) }) else { return Vec::new() };
        // The table: the data grid that carries that name.
        let named = all(ui, &root, UIA_NamePropertyId, VARIANT::from(BSTR::from(SPOTIFY_RESULTS)));
        // SAFETY: plain queries.
        let Some(grid) = named.into_iter().find(|e| unsafe { e.CurrentControlType() }.ok() == Some(UIA_DataGridControlTypeId)) else { return Vec::new() };
        // SAFETY: plain queries.
        let row = unsafe {
            ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_DataItemControlTypeId.0)).ok().and_then(|c| grid.FindFirst(TreeScope_Descendants, &c).ok())
        };
        row.map_or_else(Vec::new, |row| all(ui, &row, UIA_ControlTypePropertyId, VARIANT::from(UIA_ButtonControlTypeId.0)))
    }

    fn press_spotify(ui: &IUIAutomation, window: isize, go: &Go) -> bool {
        spotify_buttons(ui, window).iter().rev().any(|button| go() && invoke(button))
    }

    /// The name of the button that `press_spotify` would try first; nothing is pressed (for the check on a real screen).
    #[cfg(test)]
    pub fn spotify_button_name(program: &str) -> Option<String> {
        let program = program.to_string();
        let (tx, rx) = std::sync::mpsc::channel();
        on_com_thread(move |ui| {
            let found = winops::program_windows(&program).iter().find_map(|w| {
                // SAFETY: plain queries.
                spotify_buttons(ui, *w).iter().rev().find(|b| unsafe { b.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) }.is_ok()).and_then(|b| unsafe { b.CurrentName() }.ok())
            });
            let _ = tx.send(found.map(|n| n.to_string()));
            true
        });
        rx.try_recv().ok().flatten()
    }

    /// The first link with the id of a video title that leads to a video (not to a short or an advertisement).
    fn press_video(ui: &IUIAutomation, window: isize, go: &Go) -> bool {
        // SAFETY: a handle that was just listed.
        let Ok(root) = (unsafe { ui.ElementFromHandle(HWND(window as *mut _)) }) else { return false };
        all(ui, &root, UIA_AutomationIdPropertyId, VARIANT::from(BSTR::from("video-title")))
            .iter()
            .find(|e| {
                // SAFETY: plain queries.
                unsafe { e.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId).ok().and_then(|p| p.CurrentValue().ok()) }.is_none_or(|v| v.to_string().contains("/watch?"))
            })
            .is_some_and(|video| go() && invoke(video))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::testing::RecordingRunner;

    const SPOTIFY: &str = "store:SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify";

    #[test]
    fn the_searches_are_built_here_and_the_words_are_encoded() {
        assert_eq!(youtube_url("котики & co"), "https://www.youtube.com/results?search_query=%D0%BA%D0%BE%D1%82%D0%B8%D0%BA%D0%B8%20%26%20co");
        assert_eq!(spotify_uri("bohemian rhapsody"), "spotify:search:bohemian%20rhapsody");
        assert_eq!(spotify_uri(r#"a" /c calc"#), "spotify:search:a%22%20%2Fc%20calc");
    }

    #[test]
    fn music_in_a_program_opens_it_and_plays_in_its_session() {
        let runner = RecordingRunner::new().answering("is_running", false);
        assert_eq!(app_play(&runner, "Spotify", r"C:\Apps\Spotify.exe", None), Ok(String::new()));
        assert_eq!(runner.calls(), ["media:is_running", "voice", "media:play_in"], "open, then play in its session");

        let running = RecordingRunner::new();
        app_play(&running, "Spotify", r"C:\Apps\Spotify.exe", None).unwrap();
        assert_eq!(running.calls(), ["media:is_running", "media:play_in"], "a running program is not opened again");

        let silent = RecordingRunner::new().answering("play_in", false);
        app_play(&silent, "Spotify", r"C:\Apps\Spotify.exe", None).unwrap();
        assert_eq!(silent.calls(), ["media:is_running", "media:play_in", "voice"], "no session: the play key");
    }

    #[test]
    fn a_song_and_a_video_start_the_first_result_or_leave_the_search_open() {
        for (found, reply) in [(true, false), (false, true)] {
            let runner = RecordingRunner::new().answering("first_spotify", found).answering("first_video", found);
            let song = app_play(&runner, "Spotify", r"C:\Apps\Spotify.exe", Some("queen")).unwrap();
            let video = youtube_play(&runner, "lofi").unwrap();
            let song_steps: &[&str] = if found { &["voice", "media:first_spotify", "media:wait_site", "media:play_in"] } else { &["voice", "media:first_spotify"] };
            assert_eq!(runner.calls(), [song_steps, &["voice", "media:first_video"]].concat());
            for answer in [song, video] {
                assert_eq!(status::decode(&answer).map(|a| a.0), reply.then_some(SEARCH_KEY), "found: {found}");
            }
        }
    }

    #[test]
    fn a_session_is_known_by_the_exe_or_the_package() {
        let store = session_hints(SPOTIFY, "Spotify");
        assert!(session_of("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", &store));
        let plain = session_hints(r"C:\Users\x\AppData\Roaming\Spotify\Spotify.exe", "Spotify");
        assert!(session_of("Spotify.exe", &plain));
        assert!(!session_of("chrome.exe", &plain));
        assert!(session_of("Spotify.exe", &store), "the name is a hint too");
    }

    /// By hand, on a real screen: the search is open already (`AISANA_LIVE_VIDEO=<query>`, `AISANA_LIVE_SPOTIFY=<path or id>`),
    /// the step starts its first result.
    #[cfg(windows)]
    #[test]
    #[ignore = "presses on the real screen"]
    fn live_first_result() {
        if let Ok(query) = std::env::var("AISANA_LIVE_VIDEO") {
            assert!(run_step(&Step::FirstVideo { query }), "the first video");
        }
        if let Ok(program) = std::env::var("AISANA_LIVE_SPOTIFY_LOOK") {
            println!("button: {:?}", super::win::spotify_button_name(&program).expect("a button in the first row"));
        }
        if let Ok(program) = std::env::var("AISANA_LIVE_SPOTIFY") {
            assert!(run_step(&Step::FirstSpotify { program: program.clone() }), "the first result of Spotify");
            std::thread::sleep(std::time::Duration::from_secs(2));
            assert!(run_step(&Step::PlayIn { program, name: "Spotify".into() }), "its music session");
        }
    }

    #[cfg(windows)]
    #[test]
    fn t784_after_cancel_nothing_is_started_seconds_later() {
        let asked = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = asked.clone();
        // "Cancel" comes after the second look; the session appears only after that.
        let go: Go = std::sync::Arc::new(move || counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst) < 2);
        let mut presses = 0;
        let played = super::win::play_when_there(&go, 5_000, || {
            presses += 1;
            presses > 2
        });
        assert!(!played);
        assert_eq!(presses, 2, "nothing was asked of the player after the cancel");
        let free: Go = std::sync::Arc::new(|| true);
        assert!(super::win::play_when_there(&free, 5_000, || true));
    }

    #[test]
    fn only_the_search_that_was_asked_for_is_looked_at() {
        assert!(is_search_title("Lofi music - YouTube — Zen Browser", "lofi  music"));
        assert!(!is_search_title("lofi music — notes", "lofi music"));
        assert!(!is_search_title("Cats - YouTube", "lofi music"));
    }
}

#[cfg(test)]
mod opened_tests {
    use std::collections::HashMap;

    use super::*;
    use crate::model::{MediaOp, SequenceStep, SystemOp};
    use crate::voice::quick::{Folder, Quick, SysTarget};
    use crate::voice::tools::{ToolCall, VolumeOp};
    use crate::voice::winops::{is_window_of, SETTINGS};

    fn program(program: &str) -> Option<Opened> {
        Some(Opened::Program { program: program.into(), name: String::new() })
    }

    fn launch(path: &str, args: Option<Vec<String>>, hidden: bool) -> Action {
        Action::Launch { name: "b".into(), toggle_var: None, program: path.into(), args, cwd: None, hidden: hidden.then_some(true), aumid: None }
    }

    fn buttons() -> HashMap<&'static str, Action> {
        let run = |id: &str| SequenceStep::Run { action_id: id.into() };
        let sequence = |steps| Action::Sequence { name: "b".into(), toggle_var: None, steps };
        HashMap::from([
            ("slow", launch(r"C:\p\slow.exe", None, false)),
            ("store", Action::Launch { name: "b".into(), toggle_var: None, program: String::new(), args: None, cwd: None, hidden: None, aumid: Some("Pub.App_abc!App".into()) }),
            ("shell", launch(r"C:\Windows\System32\cmd.exe", Some(vec!["/c".into(), "x.bat".into()]), false)),
            ("script", launch(r"C:\x\do.ps1", None, false)),
            ("quiet", launch(r"C:\p\quiet.exe", None, true)),
            ("web", Action::OpenUrl { name: "b".into(), toggle_var: None, url: "https://example.org".into() }),
            ("steam", Action::OpenUrl { name: "b".into(), toggle_var: None, url: "steam://run/1".into() }),
            ("keys", Action::Hotkey { name: "b".into(), toggle_var: None, keys: vec!["ctrl".into(), "t".into()] }),
            ("mute", Action::Media { name: "b".into(), toggle_var: None, op: MediaOp::Mute }),
            ("manager", Action::System { name: "b".into(), toggle_var: None, op: SystemOp::TaskManager }),
            ("both", sequence(vec![run("mute"), SequenceStep::Wait { delay_ms: 10 }, run("slow")])),
            ("typed", sequence(vec![run("keys"), run("slow")])),
            ("sounds", sequence(vec![run("mute")])),
        ])
    }

    fn with<T>(browser: Option<&str>, look: impl FnOnce(&Places) -> T) -> T {
        let buttons = buttons();
        let browser = browser.map(str::to_string);
        look(&Places {
            browser: &|| browser.clone(),
            action: &|id| buttons.get(id).cloned(),
            mode: &|name| match name {
                "one" => vec![r"C:\p\one.exe".to_string()],
                "two" => vec![r"C:\p\one.exe".to_string(), r"C:\p\two.exe".to_string()],
                _ => Vec::new(),
            },
        })
    }

    fn opened(call: ToolCall) -> Option<Opened> {
        with(Some(r"C:\b\chrome.exe"), |places| opened_by(&call, places))
    }

    fn button(id: &str) -> ToolCall {
        ToolCall::RunAction { action_id: id.into() }
    }

    /// T73.20, T73.21: every command that opens something says what has to be in front before the next one of its phrase.
    #[test]
    fn t7321_every_command_that_opens_says_what_has_to_be_in_front() {
        let system = |target| opened(ToolCall::Quick(Quick::OpenSystem(target)));
        assert_eq!(system(SysTarget::Notepad), program("notepad.exe"));
        assert_eq!(system(SysTarget::Settings), Some(Opened::Settings));
        assert_eq!(system(SysTarget::Terminal), Some(Opened::Unknown));
        assert_eq!(system(SysTarget::RunDialog), Some(Opened::Unknown));
        if let Some(downloads) = crate::voice::quick::folder_path(Folder::Downloads) {
            assert_eq!(system(SysTarget::Downloads), Some(Opened::Folder(downloads.into())));
        }
        let discord = ToolCall::OpenApp { name: "Discord".into(), program: r"C:\p\Discord.exe".into() };
        assert_eq!(opened(discord), Some(Opened::Program { program: r"C:\p\Discord.exe".into(), name: "Discord".into() }));
        let music = ToolCall::AppPlay { name: "Spotify".into(), program: r"C:\p\Spotify.exe".into(), query: None };
        assert_eq!(opened(music), Some(Opened::Program { program: r"C:\p\Spotify.exe".into(), name: "Spotify".into() }));
        let url = ToolCall::OpenUrl { url: "https://example.org".into() };
        assert_eq!(opened(url.clone()), program(r"C:\b\chrome.exe"));
        assert_eq!(with(None, |places| opened_by(&url, places)), Some(Opened::Unknown), "no browser known");
        assert_eq!(opened(button("slow")), program(r"C:\p\slow.exe"));
        assert_eq!(opened(button("store")), program(&format!("{}Pub.App_abc!App", crate::installed::STORE_PREFIX)));
        assert_eq!(opened(button("web")), program(r"C:\b\chrome.exe"));
        assert_eq!(opened(button("manager")), program("Taskmgr.exe"));
        assert_eq!(opened(button("both")), program(r"C:\p\slow.exe"));
        for unnamed in ["shell", "script", "quiet", "steam", "keys", "typed"] {
            assert_eq!(opened(button(unnamed)), Some(Opened::Unknown), "{unnamed}");
        }
        for nothing in ["mute", "sounds", "gone"] {
            assert_eq!(opened(button(nothing)), None, "{nothing}");
        }
        assert_eq!(opened(ToolCall::ModeRun { name: "one".into() }), program(r"C:\p\one.exe"));
        assert_eq!(opened(ToolCall::ModeRun { name: "two".into() }), Some(Opened::Unknown));
        assert_eq!(opened(ToolCall::Volume(VolumeOp::Up)), None);
        assert_eq!(opened(ToolCall::TypeText { text: "a".into() }), None);
    }

    /// T73.21: what may still run when the window in front cannot be told.
    #[test]
    fn t7321_what_types_or_presses_is_told_from_what_does_not() {
        let into = |call: ToolCall| with(None, |places| goes_into_front(&call, places));
        for call in [ToolCall::TypeText { text: "a".into() }, ToolCall::PasteText { text: "a".into() }, button("keys"), button("typed"), button("gone")] {
            assert!(into(call.clone()), "{call:?}");
        }
        for call in [ToolCall::Volume(VolumeOp::Up), button("mute"), button("slow"), ToolCall::Quick(Quick::OpenSystem(SysTarget::Notepad))] {
            assert!(!into(call.clone()), "{call:?}");
        }
    }

    /// T73.21: the window that was in front is not the program's because of its title.
    #[test]
    fn t7321_a_title_counts_only_for_a_window_that_was_not_in_front() {
        assert!(!named_window(7, "Discord - Google Chrome", "discord", 7));
        assert!(named_window(8, "Friends - Discord", "discord", 7));
        assert!(!named_window(8, "Untitled", "discord", 7));
        assert!(is_window_of(r"C:\Windows\ImmersiveControlPanel\SystemSettings.exe", "settings", "", SETTINGS, ""));
        assert!(is_window_of(r"C:\Windows\System32\ApplicationFrameHost.exe", "settings", r"shell:AppsFolder\windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel", SETTINGS, ""));
        assert!(!is_window_of(r"C:\p\chrome.exe", "settings - google chrome", "", SETTINGS, ""));
    }
    #[test]
    fn t7320_a_window_of_a_program_is_told_by_its_exe_its_app_or_its_name() {
        let of = |exe: &str, title: &str, app_id: &str, program: &str, name: &str| is_window_of(exe, title, app_id, program, name);
        assert!(of(r"C:\Program Files\WindowsApps\Microsoft.WindowsNotepad_11_x64__8wekyb3d8bbwe\Notepad\Notepad.exe", "untitled - notepad", "", "notepad.exe", ""));
        assert!(of(r"C:\Windows\System32\ApplicationFrameHost.exe", "calculator", r"shell:AppsFolder\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", "calc.exe", ""));
        assert!(of(r"C:\x\starter_child.exe", "my game - level 1", "", r"C:\x\starter.exe", "My Game"));
        assert!(!of(r"C:\p\Telegram.exe", "telegram", "", "notepad.exe", ""));
        assert!(!of(r"C:\p\Telegram.exe", "telegram", "", r"C:\p\Discord.exe", "Discord"));
    }
}
