//! T43.1: music in a program and the first video of YouTube: what is done, in which order. Everything that touches the
//! PC goes through the runner (`ActionRunner::run` and `ActionRunner::media`), so a copy with `--dry-run` touches
//! nothing. The Windows side of the steps is at the end: media sessions, windows and UI Automation.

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
    /// Waits for a window of a program that was just opened.
    WaitWindow { program: String, name: String },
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
    /// A window of this program (`name` also counts in the title; empty: the title says nothing).
    Program { program: String, name: String },
    /// A window that is not the one that was in front: the program behind it cannot be named.
    Window,
}

/// T73.20: what a command opens; `browser` gives the exe that opens a web page.
pub fn opened_by(call: &super::tools::ToolCall, browser: impl FnOnce() -> Option<String>) -> Option<Opened> {
    use super::quick::{Open, Quick};
    use super::tools::ToolCall;
    let program = |program: String| Opened::Program { program, name: String::new() };
    match call {
        ToolCall::OpenApp { name, program } => Some(Opened::Program { program: program.clone(), name: name.clone() }),
        ToolCall::OpenUrl { .. } => Some(browser().map_or(Opened::Window, program)),
        ToolCall::Quick(Quick::OpenSystem(target)) => Some(match super::quick::open_of(*target) {
            Open::System32(file) => program(file.into()),
            Open::DefaultBrowser => browser().map_or(Opened::Window, program),
            Open::Uri(_) | Open::Folder(_) | Open::Keys(_) | Open::Terminal => Opened::Window,
        }),
        _ => None,
    }
}

/// What a command of a chain waits for before the next one: the window of a program it opened, a moment for a site.
pub fn settle(runner: &dyn ActionRunner, call: &super::tools::ToolCall) -> Result<(), String> {
    use super::tools::ToolCall;
    match call {
        ToolCall::OpenApp { name, program } => {
            if runner.media(&Step::WaitWindow { program: program.clone(), name: name.clone() }) {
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
pub use win::run_step;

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

    pub fn run_step(step: &Step) -> bool {
        match step {
            Step::IsRunning { program } => !winops::program_windows(program).is_empty(),
            Step::WaitWindow { program, name } => {
                let name = name.to_lowercase();
                // A program that starts another one to show its window is known by the name in the title.
                until(WINDOW_WAIT_MS, || !winops::program_windows(program).is_empty() || winops::titled_windows().iter().any(|w| w.1.to_lowercase().contains(&name)))
            }
            Step::PlayIn { program, name } => {
                let hints = session_hints(program, name);
                until(SESSION_WAIT_MS, || crate::media_control::resume_in(&hints) == crate::media_control::SessionOutcome::Done)
            }
            Step::WaitSite => {
                std::thread::sleep(Duration::from_millis(SITE_WAIT_MS));
                true
            }
            Step::FirstSpotify { program } => {
                let program = program.clone();
                // The table of the search before this one is still there for a moment.
                std::thread::sleep(Duration::from_millis(SITE_WAIT_MS));
                on_com_thread(move |ui| until(RESULT_WAIT_MS, || winops::program_windows(&program).iter().any(|w| press_spotify(ui, *w))))
            }
            Step::FirstVideo { query } => {
                let query = query.clone();
                on_com_thread(move |ui| {
                    until(RESULT_WAIT_MS, || winops::titled_windows().iter().filter(|w| is_search_title(&w.1, &query)).any(|w| press_video(ui, w.0)))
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

    fn press_spotify(ui: &IUIAutomation, window: isize) -> bool {
        spotify_buttons(ui, window).iter().rev().any(invoke)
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
    fn press_video(ui: &IUIAutomation, window: isize) -> bool {
        // SAFETY: a handle that was just listed.
        let Ok(root) = (unsafe { ui.ElementFromHandle(HWND(window as *mut _)) }) else { return false };
        all(ui, &root, UIA_AutomationIdPropertyId, VARIANT::from(BSTR::from("video-title")))
            .iter()
            .find(|e| {
                // SAFETY: plain queries.
                unsafe { e.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId).ok().and_then(|p| p.CurrentValue().ok()) }.is_none_or(|v| v.to_string().contains("/watch?"))
            })
            .is_some_and(invoke)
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

    #[test]
    fn only_the_search_that_was_asked_for_is_looked_at() {
        assert!(is_search_title("Lofi music - YouTube — Zen Browser", "lofi  music"));
        assert!(!is_search_title("lofi music — notes", "lofi music"));
        assert!(!is_search_title("Cats - YouTube", "lofi music"));
    }
}

#[cfg(test)]
mod opened_tests {
    use super::*;
    use crate::voice::quick::{Quick, SysTarget};
    use crate::voice::tools::ToolCall;
    use crate::voice::winops::is_window_of;

    /// T73.20: every command that opens something says what has to be in front before the next one of its phrase.
    #[test]
    fn t7320_every_command_that_opens_says_what_has_to_be_in_front() {
        let browser = || Some(r"C:\b\chrome.exe".to_string());
        let program = |program: &str, name: &str| Some(Opened::Program { program: program.into(), name: name.into() });
        let open = |target| opened_by(&ToolCall::Quick(Quick::OpenSystem(target)), browser);
        assert_eq!(open(SysTarget::Notepad), program("notepad.exe", ""));
        assert_eq!(open(SysTarget::Settings), Some(Opened::Window));
        let app = ToolCall::OpenApp { name: "Discord".into(), program: r"C:\p\Discord.exe".into() };
        assert_eq!(opened_by(&app, browser), program(r"C:\p\Discord.exe", "Discord"));
        assert_eq!(opened_by(&ToolCall::OpenUrl { url: "https://example.org".into() }, browser), program(r"C:\b\chrome.exe", ""));
        assert_eq!(opened_by(&ToolCall::TypeText { text: "a".into() }, browser), None);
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
