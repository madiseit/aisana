use super::ActionRunner;
use crate::model::Action;
use crate::voice::winops::WindowOp;

/// Real executor for Windows. On other platforms every action fails with "unsupported platform".
///
/// Keyboard emulation runs on one dedicated OS thread that owns the `Enigo` instance
/// (it is not guaranteed to be `Send`); jobs reach it through an mpsc channel.
pub struct WindowsRunner {
    #[cfg(windows)]
    keyboard: std::sync::mpsc::Sender<keyboard::Job>,
}

#[cfg(windows)]
mod keyboard {
    use std::sync::mpsc::{self, Receiver, Sender};
    use std::time::Duration;

    use enigo::{Direction, Enigo, Key, Keyboard, Settings};

    pub enum Keys {
        /// Press in order, pause, release in reverse order.
        Hotkey(Vec<Key>),
        Click(Key),
        /// T73.13: a media key asked for by voice. It carries our mark, so that a running screen task does not take it for
        /// the person's; a media key reaches no field. A press on the phone stays the person's.
        OwnClick(Key),
    }

    pub struct Job {
        pub keys: Keys,
        pub reply: Sender<Result<(), String>>,
    }

    fn hotkey(enigo: &mut Enigo, keys: Vec<Key>) -> Result<(), String> {
        let mut pressed: Vec<Key> = Vec::new();
        for key in keys {
            if let Err(e) = enigo.key(key, Direction::Press) {
                for p in pressed.iter().rev() {
                    let _ = enigo.key(*p, Direction::Release);
                }
                return Err(e.to_string());
            }
            pressed.push(key);
            // Office and the Windows shell drop combos that arrive too fast.
            std::thread::sleep(Duration::from_millis(10));
        }
        std::thread::sleep(Duration::from_millis(30));
        let mut first_error = None;
        for p in pressed.iter().rev() {
            if let Err(e) = enigo.key(*p, Direction::Release) {
                first_error.get_or_insert(e.to_string());
            }
        }
        first_error.map_or(Ok(()), Err)
    }

    fn serve(rx: Receiver<Job>) {
        let mut enigo = Enigo::new(&Settings::default()).map_err(|e| e.to_string());
        let marked = Settings { windows_dw_extra_info: Some(crate::voice::inputwatch::OWN), ..Settings::default() };
        let mut own = Enigo::new(&marked).map_err(|e| e.to_string());
        for job in rx {
            if let Keys::OwnClick(key) = job.keys {
                crate::voice::inputwatch::before_ours();
                let result = match &mut own {
                    Ok(enigo) => enigo.key(key, Direction::Click).map_err(|e| e.to_string()),
                    Err(e) => Err(format!("keyboard unavailable: {e}")),
                };
                let _ = job.reply.send(result);
                continue;
            }
            // T73.20: the keys of a command of a phrase are ours, so that the command after it goes on.
            let ours = crate::voice::inputwatch::sending_as_ours();
            if ours {
                crate::voice::inputwatch::before_ours();
            }
            let result = match if ours { &mut own } else { &mut enigo } {
                Ok(enigo) => match job.keys {
                    Keys::Hotkey(keys) => hotkey(enigo, keys),
                    Keys::Click(key) | Keys::OwnClick(key) => enigo.key(key, Direction::Click).map_err(|e| e.to_string()),
                },
                Err(e) => Err(format!("keyboard unavailable: {e}")),
            };
            let _ = job.reply.send(result);
        }
    }

    pub fn start() -> Sender<Job> {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || serve(rx));
        tx
    }
}

#[cfg(windows)]
impl WindowsRunner {
    pub fn new() -> WindowsRunner {
        WindowsRunner { keyboard: keyboard::start() }
    }

    fn send_keys(&self, keys: keyboard::Keys) -> Result<(), String> {
        let (reply, answer) = std::sync::mpsc::channel();
        self.keyboard.send(keyboard::Job { keys, reply }).map_err(|_| "keyboard thread stopped".to_string())?;
        answer.recv().map_err(|_| "keyboard thread stopped".to_string())?
    }
}

/// 0.81.0: a running browser takes the new tab in the background: its window is brought forward once it is there. A
/// refusal of Windows is final (the taskbar button blinks); only a window that is not there yet is waited for.
#[cfg(windows)]
fn show_browser() {
    use crate::voice::winops::{bring_forward, default_browser, Forward};
    std::thread::spawn(|| {
        let Some(browser) = default_browser() else { return };
        for _ in 0..10 {
            std::thread::sleep(std::time::Duration::from_millis(400));
            if bring_forward(&browser) != Forward::NoWindow {
                return;
            }
        }
    });
}

#[cfg(windows)]
impl ActionRunner for WindowsRunner {
    fn window(&self, op: WindowOp) -> Result<(), String> {
        crate::voice::winops::window_op(op)
    }

    fn seek(&self, seconds: i32) -> Result<(), String> {
        use crate::media_control::SessionOutcome;
        match crate::media_control::seek_by(seconds) {
            SessionOutcome::Done => Ok(()),
            SessionOutcome::NoSession => Err(crate::voice::winops::NO_PLAYER.to_string()),
            SessionOutcome::Refused | SessionOutcome::Error => Err(crate::voice::winops::NO_SEEK.to_string()),
        }
    }

    fn media(&self, step: &crate::voice::play::Step) -> bool {
        crate::voice::play::run_step(step)
    }

    fn media_gated(&self, step: &crate::voice::play::Step, go: crate::voice::play::Go) -> bool {
        crate::voice::play::run_step_gated(step, go)
    }

    fn to_front(&self, program: &str) -> bool {
        crate::voice::winops::bring_forward(program) == crate::voice::winops::Forward::Shown
    }

    fn layout(&self, windows: &[crate::model::WindowSpec]) -> usize {
        crate::voice::winops::apply_layout(windows)
    }

    fn run(&self, id: &str, action: &Action) -> Result<(), String> {
        use super::{keys, process};
        // 0.81.0: what is opened may come to the front, when Windows lets this process say so.
        if matches!(action, Action::Launch { .. } | Action::OpenUrl { .. }) {
            crate::voice::winops::allow_foreground();
        }
        match action {
            // T62.F: an app of Microsoft Store is opened by its AUMID; a made-up one is not launched.
            Action::Launch { aumid: Some(aumid), .. } => {
                if !crate::show::valid_aumid(aumid) {
                    return Err("invalid aumid".to_string());
                }
                let (program, args) = crate::show::aumid_command(aumid);
                process::launch(&program, &args, None, false)
            }
            Action::Launch { program, args, cwd, hidden, .. } => {
                process::launch(program, args.as_deref().unwrap_or(&[]), cwd.as_deref(), hidden.unwrap_or(false))
            }
            Action::OpenUrl { url, .. } => {
                process::open_url(url)?;
                show_browser();
                Ok(())
            }
            Action::System { op, .. } => process::system(*op),
            Action::Hotkey { keys: names, .. } => {
                let mapped: Option<Vec<_>> = names.iter().map(|n| keys::map_key(n)).collect();
                self.send_keys(keyboard::Keys::Hotkey(mapped.ok_or("unknown key name")?))
            }
            // A program that did not show its window is skipped: the rest is still put in place.
            Action::WindowsLayout { windows, .. } => {
                let missing = crate::voice::winops::apply_layout(windows);
                if missing > 0 {
                    tracing::warn!("windows_layout: {missing} windows not found");
                }
                Ok(())
            }
            Action::Audio { op, .. } => crate::audio::toggle(*op),
            Action::Screenshot { area, .. } => crate::shot::take(*area),
            Action::Http { method, url, body, headers, .. } => {
                let code = crate::webhook::send(*method, url, body.as_deref(), headers.as_ref())?;
                tracing::info!("webhook answered {code}");
                crate::webhook::outcome(code)
            }
            // `obs` (T15.6) and `sequence` (run by the agent, it needs the other actions) never reach a runner yet.
            Action::Obs { .. } | Action::Twitch { .. } | Action::Youtube { .. } | Action::Sequence { .. } | Action::NotesRecord { .. } | Action::Ha { .. } => Err("not implemented yet".to_string()),
            Action::Media { op, .. } if crate::media_control::session_only(*op) => {
                use crate::media_control::{try_session, SessionOutcome, UNSUPPORTED};
                match try_session(*op) {
                    SessionOutcome::Done => Ok(()),
                    _ => Err(UNSUPPORTED.to_string()),
                }
            }
            Action::Media { op, .. } => {
                use crate::media_control::{choose_path, op_name, try_session, uses_session, Path};
                if uses_session(*op) && choose_path(try_session(*op)) == Path::Session {
                    tracing::info!("media {} via session", op_name(*op));
                    return Ok(());
                }
                tracing::info!("media {} via key", op_name(*op));
                let key = keys::map_media(*op).ok_or("no key for this media operation")?;
                // "voice": the id of what is run for a phrase, not for a button.
                self.send_keys(if id == "voice" { keyboard::Keys::OwnClick(key) } else { keyboard::Keys::Click(key) })
            }
        }
    }
}

#[cfg(not(windows))]
impl WindowsRunner {
    pub fn new() -> WindowsRunner {
        WindowsRunner {}
    }
}

#[cfg(not(windows))]
impl ActionRunner for WindowsRunner {
    fn run(&self, _id: &str, _action: &Action) -> Result<(), String> {
        Err("unsupported platform".to_string())
    }

    fn window(&self, _op: WindowOp) -> Result<(), String> {
        Err("unsupported platform".to_string())
    }

    fn seek(&self, _seconds: i32) -> Result<(), String> {
        Err("unsupported platform".to_string())
    }

    fn media(&self, _step: &crate::voice::play::Step) -> bool {
        false
    }
}

impl Default for WindowsRunner {
    fn default() -> Self {
        Self::new()
    }
}
