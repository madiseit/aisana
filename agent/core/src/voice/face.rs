//! M48 (T48.4): the one state of the face "Ring" for the whole system (PROTOCOL "M48", DESIGN 9): the island and the mini
//! panel of the PC (event `face`) and the phone (section `face`). Pure: which state, how long a short one is held, how
//! often the level and the progress may be sent.

use std::time::{Duration, Instant};

use serde::Serialize;

/// "Done": the waves and the hop (DESIGN 9, the double tap shows it 1.5 s).
pub const HAPPY_MS: u64 = 1_500;
/// "Asks": the tilt and the "?" (the reference shows a question 1.2 s at the least before an answer can come).
pub const ASK_MS: u64 = 1_200;
/// The window of the PC: the level up to 20 times a second.
pub const WINDOW_EVERY: Duration = Duration::from_millis(50);
/// The least time between two levels for the window: under `WINDOW_EVERY`, so that a level of the microphone that comes a
/// millisecond early is not dropped.
pub const WINDOW_LEVEL_EVERY: Duration = Duration::from_millis(40);
/// The phone: the level at most 10 times a second, the progress at most twice.
pub const PHONE_LEVEL_EVERY: Duration = Duration::from_millis(100);
pub const PHONE_PROGRESS_EVERY: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FaceState {
    Idle,
    Listen,
    Think,
    Speak,
    Happy,
    Ask,
    Error,
    Work,
    Muted,
    Sleep,
}

/// PROTOCOL `FaceInfo`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct FaceInfo {
    pub state: FaceState,
    /// 0..1, only with `listen` and `speak`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<f32>,
    /// 0..1, only with `work`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<f32>,
}

impl FaceInfo {
    pub fn idle() -> FaceInfo {
        FaceInfo { state: FaceState::Idle, level: None, progress: None }
    }
}

/// What the PC knows now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Inputs<'a> {
    /// `VoiceInfo.state` of the request: `idle`, `listening`, `recognizing`, `loading`, `thinking`, `confirm`, `done`,
    /// `error`.
    pub voice: &'a str,
    /// Aisana reads an answer aloud.
    pub speaking: bool,
    /// The share of a long task with a known end (a download of models), 0..1.
    pub work: Option<f32>,
    /// The microphone is muted by the user.
    pub muted: bool,
    /// The night of the layout, or nothing happened for as long as the phone waits before its screensaver.
    pub sleeping: bool,
    /// The level of the microphone (`listen`) or of the speech (`speak`), 0..1.
    pub level: f32,
}

/// The state that `inputs` ask for, before any holding: a request first, then a long task, the muted microphone, sleep.
pub fn wanted(i: &Inputs) -> FaceState {
    if i.speaking {
        return FaceState::Speak;
    }
    match i.voice {
        "listening" => FaceState::Listen,
        "recognizing" | "loading" | "thinking" => FaceState::Think,
        // T47.4's guess and the question before a dangerous command alike wait for "yes".
        "confirm" => FaceState::Ask,
        "done" => FaceState::Happy,
        "error" => FaceState::Error,
        _ if i.work.is_some() => FaceState::Work,
        _ if i.muted => FaceState::Muted,
        _ if i.sleeping => FaceState::Sleep,
        _ => FaceState::Idle,
    }
}

/// The face over time: "Done" is shown once per result; "Done" and "Asks" stay at least as long as their animation.
#[derive(Debug, Clone)]
pub struct Face {
    shown: FaceState,
    since: Instant,
    /// When the result that shows "Done" came.
    happy_from: Option<Instant>,
}

impl Face {
    pub fn new(now: Instant) -> Face {
        Face { shown: FaceState::Idle, since: now, happy_from: None }
    }

    pub fn shown(&self) -> FaceState {
        self.shown
    }

    /// The state to show now; call it with every change of the request and on a clock.
    pub fn update(&mut self, inputs: &Inputs, now: Instant) -> FaceState {
        let mut want = wanted(inputs);
        if want == FaceState::Happy {
            let from = *self.happy_from.get_or_insert(now);
            // The result stays on the screen longer than the joy: then the face rests.
            if now.duration_since(from) >= Duration::from_millis(HAPPY_MS) {
                want = wanted(&Inputs { voice: "idle", ..*inputs });
            }
        } else {
            self.happy_from = None;
        }
        let hold = match self.shown {
            FaceState::Happy => HAPPY_MS,
            FaceState::Ask => ASK_MS,
            _ => 0,
        };
        if want != self.shown && now.duration_since(self.since) >= Duration::from_millis(hold) {
            self.shown = want;
            self.since = now;
        }
        self.shown
    }

    /// `FaceInfo` of the shown state with the level or the progress it carries.
    pub fn info(&self, inputs: &Inputs) -> FaceInfo {
        let round = |x: f32| (x.clamp(0.0, 1.0) * 100.0).round() / 100.0;
        FaceInfo {
            state: self.shown,
            level: matches!(self.shown, FaceState::Listen | FaceState::Speak).then(|| round(inputs.level)),
            progress: (self.shown == FaceState::Work).then(|| round(inputs.work.unwrap_or(0.0))),
        }
    }
}

/// Whether `next` goes out after `last` was sent at `at`: a new state at once, a new level or progress not sooner than
/// its interval, the same thing never.
pub fn due(last: Option<(FaceInfo, Instant)>, next: &FaceInfo, now: Instant, level_every: Duration, progress_every: Duration) -> bool {
    let Some((last, at)) = last else { return true };
    if last.state != next.state {
        return true;
    }
    let since = now.duration_since(at);
    (last.level != next.level && since >= level_every) || (last.progress != next.progress && since >= progress_every)
}

/// Minutes of the day of `HH:MM`.
fn minutes(hhmm: &str) -> Option<u32> {
    let (h, m) = hhmm.trim().split_once(':')?;
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// `sleep`: inside the night of the layout (`from`..`to`, across midnight too), or nothing happened for `sleep_after_sec`
/// (0 or less: never), as the screensaver of the phone.
pub fn sleeping(night: &crate::model::Night, minute_of_day: u32, quiet: Duration, sleep_after_sec: i64) -> bool {
    let at_night = night.enabled
        && match (minutes(&night.from), minutes(&night.to)) {
            (Some(from), Some(to)) if from < to => (from..to).contains(&minute_of_day),
            (Some(from), Some(to)) if from > to => minute_of_day >= from || minute_of_day < to,
            _ => false,
        };
    at_night || (sleep_after_sec > 0 && quiet >= Duration::from_secs(sleep_after_sec as u64))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(voice: &str) -> Inputs<'_> {
        Inputs { voice, speaking: false, work: None, muted: false, sleeping: false, level: 0.0 }
    }

    fn ms(t0: Instant, n: u64) -> Instant {
        t0 + Duration::from_millis(n)
    }

    #[test]
    fn every_phase_of_a_request_has_its_state_and_a_request_comes_before_the_rest() {
        let cases = [("listening", FaceState::Listen), ("recognizing", FaceState::Think), ("loading", FaceState::Think), ("thinking", FaceState::Think), ("confirm", FaceState::Ask), ("done", FaceState::Happy), ("error", FaceState::Error), ("idle", FaceState::Idle)];
        for (voice, state) in cases {
            assert_eq!(wanted(&at(voice)), state, "{voice}");
        }
        let busy = Inputs { work: Some(0.4), muted: true, sleeping: true, ..at("idle") };
        assert_eq!(wanted(&busy), FaceState::Work);
        assert_eq!(wanted(&Inputs { work: None, ..busy }), FaceState::Muted);
        assert_eq!(wanted(&Inputs { work: None, muted: false, ..busy }), FaceState::Sleep);
        assert_eq!(wanted(&Inputs { voice: "listening", ..busy }), FaceState::Listen);
        assert_eq!(wanted(&Inputs { speaking: true, ..at("done") }), FaceState::Speak, "an answer read aloud speaks");
    }

    #[test]
    fn a_question_and_a_joy_are_not_lost_when_the_next_state_comes_at_once() {
        let t0 = Instant::now();
        let mut face = Face::new(t0);
        assert_eq!(face.update(&at("thinking"), t0), FaceState::Think);
        // The guess is answered within 200 ms: "Asks" stays its 1.2 s, then the request goes on.
        assert_eq!(face.update(&at("confirm"), ms(t0, 100)), FaceState::Ask);
        assert_eq!(face.update(&at("thinking"), ms(t0, 300)), FaceState::Ask);
        assert_eq!(face.update(&at("done"), ms(t0, 1_000)), FaceState::Ask);
        assert_eq!(face.update(&at("done"), ms(t0, 1_300)), FaceState::Happy);
        // The window opens a new request at once: "Done" plays its 1.5 s first.
        assert_eq!(face.update(&at("listening"), ms(t0, 1_400)), FaceState::Happy);
        assert_eq!(face.update(&at("listening"), ms(t0, 2_799)), FaceState::Happy);
        assert_eq!(face.update(&at("listening"), ms(t0, 2_800)), FaceState::Listen);
    }

    #[test]
    fn done_is_a_joy_once_then_the_face_rests_while_the_result_is_on_show() {
        let t0 = Instant::now();
        let mut face = Face::new(t0);
        assert_eq!(face.update(&at("done"), t0), FaceState::Happy);
        assert_eq!(face.update(&at("done"), ms(t0, 1_499)), FaceState::Happy);
        assert_eq!(face.update(&at("done"), ms(t0, 1_500)), FaceState::Idle);
        assert_eq!(face.update(&Inputs { muted: true, ..at("done") }, ms(t0, 3_000)), FaceState::Muted);
        // The next result is a joy again.
        face.update(&at("thinking"), ms(t0, 4_000));
        assert_eq!(face.update(&at("done"), ms(t0, 4_100)), FaceState::Happy);
        // An error is shown as long as the request says so.
        assert_eq!(face.update(&at("error"), ms(t0, 6_000)), FaceState::Error);
        assert_eq!(face.update(&at("error"), ms(t0, 9_000)), FaceState::Error);
    }

    #[test]
    fn the_level_goes_with_listen_and_speak_only_and_the_progress_with_work() {
        let t0 = Instant::now();
        let mut face = Face::new(t0);
        let listen = Inputs { level: 0.456, ..at("listening") };
        face.update(&listen, t0);
        assert_eq!(face.info(&listen), FaceInfo { state: FaceState::Listen, level: Some(0.46), progress: None });
        let work = Inputs { work: Some(1.7), level: 0.9, ..at("idle") };
        face.update(&work, ms(t0, 10));
        assert_eq!(face.info(&work), FaceInfo { state: FaceState::Work, level: None, progress: Some(1.0) });
        assert_eq!(serde_json::to_value(face.info(&work)).unwrap(), serde_json::json!({ "state": "work", "progress": 1.0 }));
        assert_eq!(serde_json::to_value(FaceInfo::idle()).unwrap(), serde_json::json!({ "state": "idle" }));
    }

    #[test]
    fn a_new_state_goes_out_at_once_the_level_and_the_progress_at_their_rate() {
        let t0 = Instant::now();
        let listen = |l: f32| FaceInfo { state: FaceState::Listen, level: Some(l), progress: None };
        let sent = Some((listen(0.1), t0));
        assert!(due(None, &listen(0.1), t0, PHONE_LEVEL_EVERY, PHONE_PROGRESS_EVERY));
        assert!(!due(sent, &listen(0.1), ms(t0, 1_000), PHONE_LEVEL_EVERY, PHONE_PROGRESS_EVERY), "nothing new");
        assert!(!due(sent, &listen(0.3), ms(t0, 60), PHONE_LEVEL_EVERY, PHONE_PROGRESS_EVERY));
        assert!(due(sent, &listen(0.3), ms(t0, 60), WINDOW_EVERY, WINDOW_EVERY), "the window takes 20 a second");
        // 0.82.0: 20 levels of a second, each as early or late as a callback of the device is, all go out.
        let (mut last, mut out) = (None, 0);
        for i in 0..20u64 {
            let info = listen(i as f32 / 20.0);
            let at = ms(t0, i * 50 + if i % 2 == 0 { 6 } else { 0 });
            if due(last, &info, at, WINDOW_LEVEL_EVERY, WINDOW_EVERY) {
                (last, out) = (Some((info, at)), out + 1);
            }
        }
        assert_eq!(out, 20);
        assert!(due(sent, &listen(0.3), ms(t0, 100), PHONE_LEVEL_EVERY, PHONE_PROGRESS_EVERY));
        assert!(due(sent, &FaceInfo::idle(), ms(t0, 1), PHONE_LEVEL_EVERY, PHONE_PROGRESS_EVERY), "a state at once");
        let work = |p: f32| FaceInfo { state: FaceState::Work, level: None, progress: Some(p) };
        let sent = Some((work(0.1), t0));
        assert!(!due(sent, &work(0.2), ms(t0, 300), PHONE_LEVEL_EVERY, PHONE_PROGRESS_EVERY));
        assert!(due(sent, &work(0.2), ms(t0, 500), PHONE_LEVEL_EVERY, PHONE_PROGRESS_EVERY));
    }

    #[test]
    fn the_face_sleeps_at_night_across_midnight_and_after_the_quiet_of_the_screensaver() {
        let night = crate::model::Night { enabled: true, from: "23:00".into(), to: "07:00".into() };
        let quiet = Duration::from_secs(10);
        assert!(sleeping(&night, 23 * 60 + 30, quiet, 0));
        assert!(sleeping(&night, 3 * 60, quiet, 0));
        assert!(!sleeping(&night, 7 * 60, quiet, 0));
        assert!(!sleeping(&night, 12 * 60, quiet, 0));
        let day = crate::model::Night { enabled: true, from: "13:00".into(), to: "14:00".into() };
        assert!(sleeping(&day, 13 * 60 + 59, quiet, 0) && !sleeping(&day, 14 * 60, quiet, 0));
        let off = crate::model::Night { enabled: false, ..night };
        assert!(!sleeping(&off, 3 * 60, quiet, 0));
        assert!(sleeping(&off, 12 * 60, Duration::from_secs(300), 300));
        assert!(!sleeping(&off, 12 * 60, Duration::from_secs(299), 300));
    }
}
