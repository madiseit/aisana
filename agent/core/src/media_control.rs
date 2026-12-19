//! Play/pause/next/previous through the current Windows media session (T12.0, DATA_MODEL.md 2.3).
//! Synthetic media keys are not reliable (Spotify ignores them in some setups); the session is asked first and
//! the key path stays as the fallback. T35.7: the track bar of the island moves the position (the session only).

use crate::model::MediaOp;

/// What the session said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionOutcome {
    /// The session accepted the command.
    Done,
    /// There is no current session.
    NoSession,
    /// The session refused (`false`).
    Refused,
    /// WinRT failed or timed out.
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Path {
    Session,
    Key,
}

/// `session ok` -> the session did it; anything else -> the media key.
pub fn choose_path(outcome: SessionOutcome) -> Path {
    match outcome {
        SessionOutcome::Done => Path::Session,
        SessionOutcome::NoSession | SessionOutcome::Refused | SessionOutcome::Error => Path::Key,
    }
}

/// Only these three go through the session with a key as the fallback; volume is always a key.
pub fn uses_session(op: MediaOp) -> bool {
    matches!(op, MediaOp::PlayPause | MediaOp::Next | MediaOp::Prev)
}

/// `shuffle` and `repeat` (M15): the session only, no key to fall back on (DATA_MODEL.md 2.3).
pub fn session_only(op: MediaOp) -> bool {
    matches!(op, MediaOp::Shuffle | MediaOp::Repeat)
}

/// The repeat mode after a press: `none -> list -> track -> none`.
pub fn next_repeat(current: &str) -> &'static str {
    match current {
        "none" => "list",
        "list" => "track",
        _ => "none",
    }
}

/// What a `shuffle` / `repeat` press answers when the session did not do it.
pub const UNSUPPORTED: &str = "The player does not support this";

pub fn op_name(op: MediaOp) -> &'static str {
    match op {
        MediaOp::PlayPause => "play_pause",
        MediaOp::Next => "next",
        MediaOp::Prev => "prev",
        MediaOp::VolUp => "vol_up",
        MediaOp::VolDown => "vol_down",
        MediaOp::Mute => "mute",
        MediaOp::Shuffle => "shuffle",
        MediaOp::Repeat => "repeat",
    }
}

/// Asks the current media session to do `op`. Blocks for at most about 2 s. Other platforms: `NoSession`.
pub fn try_session(op: MediaOp) -> SessionOutcome {
    #[cfg(windows)]
    {
        win::try_session(op)
    }
    #[cfg(not(windows))]
    {
        let _ = op;
        SessionOutcome::NoSession
    }
}

/// M63: whether the current media session plays. Blocks for at most about 2 s. Other platforms: `false`.
pub fn is_playing() -> bool {
    #[cfg(windows)]
    {
        win::is_playing()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// "Play music" (T29.2): starts the current media session if it is paused; a playing one is left alone. Blocks for at most
/// about 2 s. Anything but `Done` leaves it to the play/pause key.
pub fn resume() -> SessionOutcome {
    #[cfg(windows)]
    {
        win::resume()
    }
    #[cfg(not(windows))]
    {
        SessionOutcome::NoSession
    }
}

/// T43.1: "play" in the media session of one program (`voice::play::session_of` with `hints`), whichever session is the
/// current one. `NoSession`: the program has none. Blocks for at most about 2 s.
pub fn resume_in(hints: &[String]) -> SessionOutcome {
    #[cfg(windows)]
    {
        win::resume_in(hints)
    }
    #[cfg(not(windows))]
    {
        let _ = hints;
        SessionOutcome::NoSession
    }
}

/// The second a seek goes to: within the track. `None`: the length is unknown (a live stream), there is nowhere to move.
pub fn clamp_seek(position_sec: u64, duration_sec: Option<u64>) -> Option<u64> {
    duration_sec.filter(|d| *d > 0).map(|d| position_sec.min(d))
}

/// T38.2: the second a seek by `delta` goes to. `position` is what the player last said, `elapsed` the time since then
/// when it plays; the result stays within the track. `None`: the length is unknown.
pub fn seek_target(position: u64, elapsed: u64, delta: i32, duration: Option<u64>) -> Option<u64> {
    let duration = duration.filter(|d| *d > 0)?;
    let now = position.saturating_add(elapsed).min(duration);
    Some(now.saturating_add_signed(i64::from(delta)).min(duration))
}

/// Winds the current session by `seconds` (negative: back). Outcomes as of `seek`.
pub fn seek_by(seconds: i32) -> SessionOutcome {
    #[cfg(windows)]
    {
        win::seek_by(seconds)
    }
    #[cfg(not(windows))]
    {
        let _ = seconds;
        SessionOutcome::NoSession
    }
}

/// Moves the current session to `position_sec` (clamped to the track). `Refused`: the player takes no position commands,
/// the length is unknown, or it said no. Blocks for at most about 2 s. Other platforms: `NoSession`.
pub fn seek(position_sec: u64) -> SessionOutcome {
    #[cfg(windows)]
    {
        win::seek(position_sec)
    }
    #[cfg(not(windows))]
    {
        let _ = position_sec;
        SessionOutcome::NoSession
    }
}

#[cfg(windows)]
mod win {
    use std::sync::mpsc::{self, Sender};
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};

    use windows::Media::Control::{GlobalSystemMediaTransportControlsSessionManager, GlobalSystemMediaTransportControlsSessionPlaybackStatus as Playback};
    use windows::Media::MediaPlaybackAutoRepeatMode;
    use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

    use super::{clamp_seek, next_repeat, MediaOp, SessionOutcome};

    const TIMEOUT: Duration = Duration::from_secs(2);
    /// The session needs a moment to report the new state before it is read again.
    const SETTLE: Duration = Duration::from_millis(150);

    #[derive(Clone)]
    enum Request {
        /// M63: whether the current session plays (`Done`) or not.
        Playing,
        Resume,
        /// "Play" in the session of the program these hints name.
        ResumeIn(Vec<String>),
        Op(MediaOp),
        /// To this second of the track.
        Seek(u64),
        /// By this many seconds from where it is.
        SeekBy(i32),
    }

    struct Job {
        request: Request,
        reply: Sender<SessionOutcome>,
    }

    static WORKER: OnceLock<Mutex<Sender<Job>>> = OnceLock::new();

    fn worker() -> Sender<Job> {
        WORKER
            .get_or_init(|| {
                let (tx, rx) = mpsc::channel::<Job>();
                std::thread::Builder::new()
                    .name("aisana-media-control".to_string())
                    .spawn(move || {
                        // SAFETY: first WinRT call on this thread.
                        if let Err(e) = unsafe { RoInitialize(RO_INIT_MULTITHREADED) } {
                            tracing::warn!("media control: WinRT is unavailable: {e}");
                        }
                        let mut manager: Option<GlobalSystemMediaTransportControlsSessionManager> = None;
                        for job in rx {
                            let outcome = run(&mut manager, &job.request);
                            let _ = job.reply.send(outcome);
                            if outcome == SessionOutcome::Done && !matches!(job.request, Request::Playing) {
                                std::thread::sleep(SETTLE);
                                match job.request {
                                    Request::Seek(_) | Request::SeekBy(_) => crate::collectors::media::note_seek(),
                                    _ => crate::collectors::media::request_refresh(),
                                }
                            }
                        }
                    })
                    .expect("spawn media control thread");
                Mutex::new(tx)
            })
            .lock()
            .unwrap()
            .clone()
    }

    fn run(manager: &mut Option<GlobalSystemMediaTransportControlsSessionManager>, request: &Request) -> SessionOutcome {
        if manager.is_none() {
            match GlobalSystemMediaTransportControlsSessionManager::RequestAsync().and_then(|r| r.join()) {
                Ok(m) => *manager = Some(m),
                Err(e) => {
                    tracing::debug!("media control: no session manager: {e}");
                    return SessionOutcome::Error;
                }
            }
        }
        let all = manager.as_ref().expect("set above");
        let found = match request {
            Request::ResumeIn(hints) => all.GetSessions().ok().and_then(|list| {
                (0..list.Size().unwrap_or(0))
                    .filter_map(|i| list.GetAt(i).ok())
                    .find(|s| s.SourceAppUserModelId().is_ok_and(|id| crate::voice::play::session_of(&id.to_string(), hints)))
            }),
            _ => all.GetCurrentSession().ok(),
        };
        let Some(session) = found else {
            return SessionOutcome::NoSession;
        };
        let started = match *request {
            Request::Playing => {
                let playing = session.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|s| s == Playback::Playing);
                return if playing { SessionOutcome::Done } else { SessionOutcome::Refused };
            }
            Request::ResumeIn(_) => {
                if session.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|s| s == Playback::Playing) {
                    return SessionOutcome::Done;
                }
                session.TryPlayAsync()
            }
            Request::SeekBy(delta) => {
                let info = session.GetPlaybackInfo();
                let enabled = info.as_ref().ok().and_then(|i| i.Controls().ok()).and_then(|c| c.IsPlaybackPositionEnabled().ok()).unwrap_or(false);
                let playing = info.and_then(|i| i.PlaybackStatus()).is_ok_and(|s| s == Playback::Playing);
                let Ok(timeline) = session.GetTimelineProperties() else { return SessionOutcome::Refused };
                let seconds = |ticks: i64| (ticks.max(0) / 10_000_000) as u64;
                let duration = timeline.EndTime().ok().map(|e| seconds(e.Duration));
                let position = timeline.Position().map(|p| seconds(p.Duration)).unwrap_or(0);
                // A player reports its position now and then only: while it plays, the time since the report is added.
                // A report without a time (before 2000) adds nothing.
                let elapsed = timeline.LastUpdatedTime().ok().filter(|_| playing).map_or(0, |at| {
                    let at_ms = at.UniversalTime / 10_000 - 11_644_473_600_000;
                    let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
                    if at_ms > 946_684_800_000 { ((now_ms - at_ms).max(0) / 1_000) as u64 } else { 0 }
                });
                let Some(to) = super::seek_target(position, elapsed, delta, duration).filter(|_| enabled) else {
                    return SessionOutcome::Refused;
                };
                session.TryChangePlaybackPositionAsync(to as i64 * 10_000_000)
            }
            Request::Seek(wanted) => {
                let enabled = session.GetPlaybackInfo().and_then(|i| i.Controls()).and_then(|c| c.IsPlaybackPositionEnabled()).unwrap_or(false);
                // In 100 ns ticks, like the position the collector reads.
                let duration = session.GetTimelineProperties().and_then(|t| t.EndTime()).ok().map(|e| (e.Duration.max(0) / 10_000_000) as u64);
                let Some(to) = clamp_seek(wanted, duration).filter(|_| enabled) else {
                    return SessionOutcome::Refused;
                };
                session.TryChangePlaybackPositionAsync(to as i64 * 10_000_000)
            }
            Request::Resume => {
                if session.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|s| s == Playback::Playing) {
                    return SessionOutcome::Done;
                }
                session.TryPlayAsync()
            }
            Request::Op(op) => match op {
            MediaOp::PlayPause => session.TryTogglePlayPauseAsync(),
            MediaOp::Next => session.TrySkipNextAsync(),
            MediaOp::Prev => session.TrySkipPreviousAsync(),
            MediaOp::Shuffle => {
                // A source that reports no shuffle state does not support the command.
                let Ok(current) = session.GetPlaybackInfo().and_then(|i| i.IsShuffleActive()).and_then(|r| r.Value()) else {
                    return SessionOutcome::Refused;
                };
                session.TryChangeShuffleActiveAsync(!current)
            }
            MediaOp::Repeat => {
                let Ok(current) = session.GetPlaybackInfo().and_then(|i| i.AutoRepeatMode()).and_then(|r| r.Value()) else {
                    return SessionOutcome::Refused;
                };
                let current = match current {
                    MediaPlaybackAutoRepeatMode::List => "list",
                    MediaPlaybackAutoRepeatMode::Track => "track",
                    _ => "none",
                };
                session.TryChangeAutoRepeatModeAsync(match next_repeat(current) {
                    "list" => MediaPlaybackAutoRepeatMode::List,
                    "track" => MediaPlaybackAutoRepeatMode::Track,
                    _ => MediaPlaybackAutoRepeatMode::None,
                })
            }
            _ => return SessionOutcome::Error,
            },
        };
        // Waits for the operation, but never longer than TIMEOUT (`AsyncStatus::Started` is 0).
        let waited = started.and_then(|o| {
            let begun = Instant::now();
            while o.Status()?.0 == 0 {
                if begun.elapsed() >= TIMEOUT {
                    let _ = o.Cancel();
                    return Err(windows::core::Error::from(windows::Win32::Foundation::E_ABORT));
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            o.GetResults()
        });
        match waited {
            Ok(true) => SessionOutcome::Done,
            Ok(false) => SessionOutcome::Refused,
            Err(e) => {
                tracing::debug!("media control: {e}");
                *manager = None; // a stale manager is renewed next time
                SessionOutcome::Error
            }
        }
    }

    pub fn is_playing() -> bool {
        send(Request::Playing) == SessionOutcome::Done
    }

    pub fn try_session(op: MediaOp) -> SessionOutcome {
        send(Request::Op(op))
    }

    pub fn resume() -> SessionOutcome {
        send(Request::Resume)
    }

    pub fn resume_in(hints: &[String]) -> SessionOutcome {
        send(Request::ResumeIn(hints.to_vec()))
    }

    pub fn seek(position_sec: u64) -> SessionOutcome {
        send(Request::Seek(position_sec))
    }

    pub fn seek_by(seconds: i32) -> SessionOutcome {
        send(Request::SeekBy(seconds))
    }

    fn send(request: Request) -> SessionOutcome {
        let (reply, answer) = mpsc::channel();
        if worker().send(Job { request, reply }).is_err() {
            return SessionOutcome::Error;
        }
        answer.recv_timeout(TIMEOUT + Duration::from_millis(500)).unwrap_or(SessionOutcome::Error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_accepted_session_command_skips_the_key() {
        assert_eq!(choose_path(SessionOutcome::Done), Path::Session);
        for outcome in [SessionOutcome::NoSession, SessionOutcome::Refused, SessionOutcome::Error] {
            assert_eq!(choose_path(outcome), Path::Key, "{outcome:?}");
        }
    }

    #[test]
    fn repeat_goes_round_none_list_track() {
        assert_eq!([next_repeat("none"), next_repeat("list"), next_repeat("track"), next_repeat("whatever")], ["list", "track", "none", "none"]);
    }

    #[test]
    fn shuffle_and_repeat_have_no_key_to_fall_back_on() {
        assert!(session_only(MediaOp::Shuffle) && session_only(MediaOp::Repeat));
        assert!(!uses_session(MediaOp::Shuffle) && !uses_session(MediaOp::Repeat));
        assert!(!session_only(MediaOp::PlayPause) && !session_only(MediaOp::Mute));
    }

    #[test]
    fn a_seek_stays_within_the_track_and_needs_its_length() {
        assert_eq!([clamp_seek(0, Some(200)), clamp_seek(90, Some(200)), clamp_seek(200, Some(200)), clamp_seek(u64::from(u32::MAX), Some(200))], [Some(0), Some(90), Some(200), Some(200)]);
        assert_eq!((clamp_seek(5, None), clamp_seek(5, Some(0))), (None, None));
    }

    #[test]
    fn winding_counts_from_where_the_track_is_and_stays_in_it() {
        assert_eq!(seek_target(60, 5, 30, Some(200)), Some(95));
        assert_eq!(seek_target(60, 0, -90, Some(200)), Some(0));
        assert_eq!(seek_target(190, 0, 60, Some(200)), Some(200));
        // A report that is older than the track is long does not push past its end.
        assert_eq!(seek_target(10, 10_000, -30, Some(200)), Some(170));
        assert_eq!((seek_target(10, 0, 5, None), seek_target(10, 0, 5, Some(0))), (None, None));
    }

    #[test]
    fn volume_never_goes_through_the_session() {
        assert!(uses_session(MediaOp::PlayPause) && uses_session(MediaOp::Next) && uses_session(MediaOp::Prev));
        assert!(!uses_session(MediaOp::VolUp) && !uses_session(MediaOp::VolDown) && !uses_session(MediaOp::Mute));
    }
}
