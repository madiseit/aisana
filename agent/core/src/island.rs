//! The state machine of the "island" (T26.4, TASKS.md M26): one window at the top of the main monitor that shows the voice
//! assistant and the lyrics of the song. This file holds only the decision - which of `hidden | tab | compact | expanded` is
//! right now - as a pure step function with tests; the window, the cursor and the timers live in the application.

use serde::Serialize;
use serde_json::{json, Value};

use crate::lyrics_overlay::PcOverlay;
use crate::voice::slowpath::Progress;

/// T29.5: the cursor rests on the bar this long before it opens into the words.
pub const BAR_OPEN_MS: u64 = 150;
/// The cursor left the words: they fold into the bar after this.
pub const BAR_CLOSE_MS: u64 = 600;
/// An answer stays this long when nobody points at it; 20 s when it has buttons.
pub const ANSWER_HOLD_MS: u64 = 8_000;
pub const ANSWER_HOLD_ACTIONS_MS: u64 = 20_000;
/// Pointing at an answer keeps it at least this long after the cursor leaves.
pub const HOVER_GRACE_MS: u64 = 2_000;

/// The media button of the island window (`media_control { kind }`) as the same media operation the deck buttons use; anything
/// outside the four names is refused (T26.F.10).
/// The state of the lyrics for the island (`IslandLyricsState.status`): lines found, a search running, or nothing (off / not found).
pub fn lyrics_status(has_lines: bool, loading: bool) -> &'static str {
    if has_lines {
        "ready"
    } else if loading {
        "loading"
    } else {
        "none"
    }
}

pub fn media_op(kind: &str) -> Option<crate::model::MediaOp> {
    use crate::model::MediaOp;
    Some(match kind {
        "prev" => MediaOp::Prev,
        "play_pause" => MediaOp::PlayPause,
        "next" => MediaOp::Next,
        "mute" => MediaOp::Mute,
        _ => return None,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Hidden,
    Tab,
    Compact,
    Expanded,
    /// T29.4: a dictation - the window is a small orb at the text cursor (decided by the application from `voice::orb`).
    Orb,
}

pub const BAR_HEIGHT: u32 = 10;
pub const BAR_HEIGHTS: std::ops::RangeInclusive<u32> = 6..=16;

/// Where the bar and the words rest along the top edge.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Align {
    Left,
    #[default]
    Center,
    Right,
}

impl Rest {
    pub fn name(self) -> &'static str {
        match self {
            Rest::Bar => "bar",
            Rest::Lyrics => "lyrics",
        }
    }
}

/// The settings of the island as they are used (`config.island` with the defaults filled in), and as the settings window
/// reads and writes them.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(serialize_with = "rest_name")]
    pub resting_mode: Rest,
    pub bar_height: u32,
    pub bar_position: Align,
}

fn rest_name<S: serde::Serializer>(rest: &Rest, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(rest.name())
}

impl Default for Settings {
    fn default() -> Self {
        Settings { resting_mode: Rest::Bar, bar_height: BAR_HEIGHT, bar_position: Align::Center }
    }
}

impl Settings {
    pub fn of(config: Option<&crate::model::IslandConfig>) -> Settings {
        let defaults = Settings::default();
        let Some(c) = config else { return defaults };
        Settings {
            resting_mode: if c.resting_mode.as_deref() == Some("lyrics") { Rest::Lyrics } else { Rest::Bar },
            bar_height: c.bar_height.map_or(defaults.bar_height, |h| h.clamp(*BAR_HEIGHTS.start(), *BAR_HEIGHTS.end())),
            bar_position: match c.bar_position.as_deref() {
                Some("left") => Align::Left,
                Some("right") => Align::Right,
                _ => Align::Center,
            },
        }
    }
}

/// What the voice assistant is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceInput {
    Idle,
    /// Listening, recognising, thinking, waiting for a confirmation.
    Active,
    /// An answer or an error is on show; `actions`: it has buttons.
    Answer { actions: bool },
}

/// What the island is while a song plays and nobody asks anything (`config.island.rest`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Rest {
    /// A thin bar at the top edge; pointing at it opens the words.
    #[default]
    Bar,
    /// The words all the time.
    Lyrics,
}

/// T43.4: what voice did to the words of the song: nothing, opened them, or folded them away. It lasts until the song
/// is gone, the other command or a button of the island; the setting of the words does not change with it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Hold {
    #[default]
    None,
    Open,
    Folded,
}

#[derive(Debug, Clone, Copy)]
pub struct Inputs {
    pub hold: Hold,
    pub now_ms: u64,
    pub voice: VoiceInput,
    /// The cursor is inside the visible panel (or the zone of the tab).
    pub hovered: bool,
    /// `lyrics_overlay::visible`: a synced song plays, the feature is on, not hidden by voice.
    pub lyrics_visible: bool,
    pub lyrics_mode: PcOverlay,
    /// A song is playing (or was a moment ago) and the island may say so: the overlay is not off and not hidden by voice.
    pub music: bool,
    pub rest: Rest,
    pub fullscreen: bool,
    /// T30.1: a meeting note is being recorded: the island is never hidden then.
    pub recording: bool,
}

/// T73.17: a task on pause arrives as a finished answer with this key; its two buttons need the id of the card.
fn is_paused_card(v: &Value) -> bool {
    v.get("replyKey").and_then(Value::as_str) == Some("voice.reply.task_paused")
}

/// T73.17: the card the island keeps on show when the voice host has taken it away: a task on pause for as long as it
/// waits, and an answer the pointer rests on. Nothing new is asked of the page: the pointer is what the loop knows from
/// `island_rect`.
#[derive(Debug, Default)]
pub struct Keep {
    paused: Option<Value>,
    last: Option<Value>,
    /// T73.24: the request that listens for a continuation of `last`.
    follow: Option<String>,
}

impl Keep {
    /// T73.25: the user ended the conversation (Esc, "cancel", "thanks"): no answer is held for the pointer.
    pub fn forget(&mut self) {
        self.last = None;
        self.follow = None;
    }

    /// Once at each step. `request`: the id of the request of `voice`; `on_show`: the panel on the screen is the card of
    /// a request (not the words of a song); `hovered`: the pointer is on it; `waits`: the task of this card is on pause
    /// and still kept.
    pub fn step(&mut self, mut input: VoiceInput, mut voice: Option<Value>, request: Option<&str>, hovered: bool, on_show: bool, waits: impl Fn(&str) -> bool) -> (VoiceInput, Option<Value>) {
        let id = |v: &Value| v.get("confirmId").and_then(Value::as_str).map(str::to_string);
        if let Some(v) = voice.as_ref().filter(|v| is_paused_card(v) && id(v).is_some()) {
            self.paused = Some(v.clone());
        }
        // Stopped, resumed or forgotten: the card goes at once, not with its time.
        if let Some(gone) = self.paused.as_ref().and_then(id).filter(|card| !waits(card)) {
            self.paused = None;
            if voice.as_ref().is_some_and(|v| is_paused_card(v) && id(v).as_deref() == Some(gone.as_str())) {
                (input, voice) = (VoiceInput::Idle, None);
                self.last = None;
            }
        }
        // T73.24: listening for a continuation is no new request: the answer is forgotten when words are recognised, or
        // when a request begins anew. A silence leaves it to the pointer.
        if voice.as_ref().is_some_and(|v| v.get("followMs").is_some() && v.get("phase").and_then(Value::as_str) == Some("listening")) {
            self.follow = request.map(str::to_string);
        }
        match input {
            VoiceInput::Active => {
                if self.follow.is_none() || self.follow.as_deref() != request || voice.as_ref().is_some_and(|v| v.get("heard").is_some()) {
                    self.last = None;
                    self.follow = None;
                }
            }
            VoiceInput::Answer { .. } => {
                self.follow = None;
                if voice.as_ref().is_some_and(is_paused_card) && self.paused.is_some() {
                    // Held like a request that goes on: it does not fold with time.
                    return (VoiceInput::Active, voice);
                }
                self.last = voice.clone().map(|mut v| {
                    if let Some(o) = v.as_object_mut() {
                        o.remove("followMs");
                    }
                    v
                });
            }
            VoiceInput::Idle => {
                self.follow = None;
                if let Some(paused) = &self.paused {
                    return (VoiceInput::Active, Some(paused.clone()));
                }
                if hovered && on_show && self.last.is_some() {
                    return (VoiceInput::Answer { actions: true }, self.last.clone());
                }
                self.last = None;
            }
        }
        (input, voice)
    }
}

/// The voice part of the event `island_state` (shared `IslandVoiceState`) and what the machine needs to know of it, made of
/// the payload the voice host sends to the PC window (`host::pill_payload`). `None` payload: nothing is going on.
pub fn voice_view(payload: Option<&Value>, slow: Option<Progress>, download: Option<u8>, loading_sec: Option<u32>, chips: &[Value]) -> (VoiceInput, Option<Value>) {
    let Some(p) = payload else { return (VoiceInput::Idle, None) };
    let state = p.get("state").and_then(Value::as_str).unwrap_or("idle");
    let actions: Vec<Value> = p.get("actions").and_then(Value::as_array).cloned().unwrap_or_default();
    let (input, phase) = match state {
        "listening" | "loading" | "recognizing" | "thinking" | "confirm" => (VoiceInput::Active, state),
        // T34.3: a card to read and paste by hand is held as long as an answer with buttons.
        "done" | "error" => (VoiceInput::Answer { actions: !actions.is_empty() || p.get("pasteHint").is_some() }, state),
        _ => return (VoiceInput::Idle, None),
    };
    let mut v = json!({ "active": input == VoiceInput::Active, "phase": phase });
    let o = v.as_object_mut().expect("an object");
    for (from, to) in [("level", "level"), ("heard", "heard"), ("understood", "understood"), ("executing", "executing"), ("reply", "reply"), ("replyKey", "replyKey"), ("replyArgs", "replyArgs"), ("confirm", "confirm"), ("id", "confirmId"), ("pasteHint", "pasteHint"), ("followMs", "followMs"), ("lang", "lang"), ("choices", "choices")] {
        match p.get(from) {
            // The id is only a handle of the confirmation: of a question, with buttons too, or of a card on pause.
            Some(_) if to == "confirmId" && phase != "confirm" && !is_paused_card(p) && p.get("choices").is_none() => {}
            Some(x) => {
                o.insert(to.into(), x.clone());
            }
            None => {}
        }
    }
    if !actions.is_empty() {
        o.insert("actions".into(), Value::Array(actions));
    }
    if let Some(s) = slow {
        o.insert("slow".into(), json!({ "etaSec": s.eta_sec, "elapsedSec": s.elapsed_sec }));
    }
    if let Some(pct) = download {
        o.insert("download".into(), json!({ "pct": pct }));
    }
    if let Some(sec) = loading_sec.filter(|_| phase == "loading") {
        o.insert("loading".into(), json!({ "etaSec": sec }));
    }
    if !chips.is_empty() && phase == "listening" {
        o.insert("chips".into(), Value::Array(chips.to_vec()));
    }
    (input, Some(v))
}

/// T80.9: the question of a smart task, as a payload of a request: the island shows every question in the same panel.
pub fn question_payload(card: &crate::voice::tasks::TaskCard) -> Option<Value> {
    let confirm = card.confirm.as_ref().filter(|_| card.smart && card.state == "confirm")?;
    Some(json!({ "state": "confirm", "id": card.id, "source": "pc", "confirm": confirm }))
}

/// T63.1: the short answer of the island after a `windows_layout` that did not find `missing` windows (the page translates
/// `replyKey` with `count`, so every language gets its own plural form).
pub fn windows_missing_payload(missing: usize) -> Value {
    json!({
        "state": "done",
        "source": "pc",
        "reply": format!("Could not find {missing} window{}", if missing == 1 { "" } else { "s" }),
        "replyKey": "voice.reply.windows_missing",
        "replyArgs": { "count": missing.to_string() },
    })
}

/// T53.6: the part of the answer that sounds now, only beside a finished answer: not beside a new request.
pub fn add_speaking_part(voice: Option<&mut Value>, part: Option<String>) {
    if let (Some(o), Some(part)) = (voice.and_then(Value::as_object_mut), part) {
        if matches!(o.get("phase").and_then(Value::as_str), Some("done" | "error")) {
            o.insert("speakingPart".into(), json!(part));
        }
    }
}

/// T34.2: while Aisana reads aloud the island says how to end it: by voice and Esc, or by Esc only without the files of
/// the wake word.
pub fn add_stop_hint(voice: Option<&mut Value>, by_voice: bool) {
    if let Some(o) = voice.and_then(Value::as_object_mut) {
        o.insert("stopHint".into(), json!(if by_voice { "voice" } else { "esc" }));
    }
}

/// T53.7: a click on the answer field of the panel by the clock shows the last answer in the island, whole, also after
/// the island has folded. The window only asks; the answer is the one kept here.
#[derive(Debug, Default)]
pub struct Reopen {
    last: Option<Value>,
    open: bool,
}

impl Reopen {
    /// Once at each step: the voice view that goes on, and whether it is the opened answer. A new request forgets the old
    /// answer, a new answer closes it.
    pub fn step(&mut self, input: VoiceInput, mut voice: Option<Value>, asked: bool) -> (VoiceInput, Option<Value>, bool) {
        if input == VoiceInput::Active {
            *self = Reopen::default();
            return (input, voice, false);
        }
        if let (VoiceInput::Answer { .. }, Some(view)) = (input, voice.as_ref()) {
            // What can still be pressed or timed belongs to the request that is on show, not to a kept copy.
            let mut kept = view.clone();
            if let Some(o) = kept.as_object_mut() {
                for key in ["actions", "confirm", "pasteHint", "slow", "download", "followMs"] {
                    o.remove(key);
                }
            }
            if self.last.as_ref().is_some_and(|l| l.get("reply") != kept.get("reply")) {
                self.open = false;
            }
            self.last = Some(kept);
        }
        self.open = (self.open || asked) && self.last.is_some();
        if !self.open {
            return (input, voice, false);
        }
        if input == VoiceInput::Idle {
            voice = self.last.clone();
        }
        // Long: held as an answer with buttons.
        (VoiceInput::Answer { actions: true }, voice, true)
    }

    /// The island no longer shows it.
    pub fn close(&mut self) {
        self.open = false;
    }
}

/// T78.6a: a timer that was set or changed is on show this long.
pub const TIMER_SET_MS: u64 = 4_000;
/// The last seconds of a timer are on show.
pub const TIMER_LAST_MS: u64 = 10_000;
/// The book notices an end within a second or two: until then the island does not close between "last" and "done".
const TIMER_END_LAG_MS: u64 = 3_000;
/// A finished timer that left the list sooner than this was dismissed, not timed out (the list keeps it for 60 s).
const TIMER_DISMISSED_MS: u64 = 59_000;

/// Why the island is open for a timer (`island_state.timer`, PROTOCOL 11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TimerShow {
    Set,
    Last,
    Done,
}

#[derive(Debug, Clone)]
struct SeenTimer {
    ends_at: u64,
    /// When it was first seen finished (the clock of the loop).
    done_at: Option<u64>,
    /// It was finished before this run of Aisana: its message is enough.
    old: bool,
}

/// T78.6a: when the island opens for a timer. It looks at the list of the timers at every step of the loop and needs no
/// events: what was set or changed is what differs from the last look.
#[derive(Debug, Default)]
pub struct TimerWatch {
    /// `None` until the first look: the timers of the last run are not new ones.
    seen: Option<std::collections::HashMap<String, SeenTimer>>,
    show: Option<TimerShow>,
    set_until: u64,
}

impl TimerWatch {
    /// Whether the panel on the screen is there for a timer.
    pub fn open(&self) -> bool {
        self.show.is_some()
    }

    /// `unix_ms` is the clock of the timers, `now_ms` the one of the loop. `busy`: a question, work, an answer, a
    /// dictation or a guide is on show; `set` and `last` are skipped then, `done` waits for its end. `hovered`: the
    /// pointer is on the panel of the timer.
    pub fn step(&mut self, list: &[crate::voice::timers::View], unix_ms: u64, now_ms: u64, busy: bool, hovered: bool) -> Option<TimerShow> {
        let first = self.seen.is_none();
        let before = self.seen.take().unwrap_or_default();
        let (mut changed, mut seen) = (false, std::collections::HashMap::new());
        for t in list {
            let was = before.get(&t.id);
            let done = t.done == Some(true);
            changed |= !first && !done && was.is_none_or(|w| w.ends_at != t.ends_at);
            let done_at = done.then(|| was.and_then(|w| w.done_at).unwrap_or(now_ms));
            seen.insert(t.id.clone(), SeenTimer { ends_at: t.ends_at, done_at, old: done && (first || was.is_some_and(|w| w.old)) });
        }
        let dismissed = before.iter().any(|(id, w)| !w.old && w.done_at.is_some_and(|at| now_ms.saturating_sub(at) < TIMER_DISMISSED_MS) && !seen.contains_key(id));
        if dismissed || busy {
            self.set_until = 0;
        }
        if changed && !busy {
            self.set_until = now_ms + TIMER_SET_MS;
        }
        let was = self.show.take().filter(|_| !dismissed);
        let running = || seen.values().filter(|t| t.done_at.is_none());
        let last = |t: &SeenTimer| match t.ends_at.checked_sub(unix_ms) {
            Some(left) if left > 0 => left <= TIMER_LAST_MS,
            _ => was == Some(TimerShow::Last) && unix_ms - t.ends_at < TIMER_END_LAG_MS,
        };
        if !busy {
            if seen.values().any(|t| t.done_at.is_some() && !t.old) {
                self.show = Some(TimerShow::Done);
            } else if running().any(last) {
                self.show = Some(TimerShow::Last);
            } else if running().next().is_some() {
                if hovered && was.is_some() {
                    self.set_until = self.set_until.max(now_ms + HOVER_GRACE_MS);
                }
                self.show = (now_ms < self.set_until).then_some(TimerShow::Set);
            }
        }
        self.seen = Some(seen);
        self.show
    }
}

#[derive(Debug, Default)]
pub struct Machine {
    /// The bar was opened into the words by the cursor.
    open: bool,
    hover_since: Option<u64>,
    left_at: Option<u64>,
    answer_since: Option<u64>,
    hold_until: u64,
    /// The words of a song were on screen at the last look without the voice.
    words: bool,
    had_song: bool,
    song_ended: bool,
}

impl Machine {
    pub fn step(&mut self, i: &Inputs) -> Mode {
        match i.voice {
            VoiceInput::Active => {
                self.answer_since = None;
                self.fold();
                return Mode::Expanded;
            }
            VoiceInput::Answer { actions } => {
                if self.answer_since.is_none() {
                    self.answer_since = Some(i.now_ms);
                    self.hold_until = i.now_ms + if actions { ANSWER_HOLD_ACTIONS_MS } else { ANSWER_HOLD_MS };
                }
                if i.hovered {
                    self.hold_until = self.hold_until.max(i.now_ms + HOVER_GRACE_MS);
                }
                if i.now_ms < self.hold_until {
                    self.fold();
                    return Mode::Expanded;
                }
            }
            VoiceInput::Idle => self.answer_since = None,
        }
        let mode = self.lyrics(i);
        self.words = mode == Mode::Compact && i.lyrics_visible;
        mode
    }

    /// T43.4: whether the words are open: what "hide" said alone is about. It keeps its value while the voice is on show.
    pub fn words_open(&self) -> bool {
        self.words
    }

    /// T43.4: whether a song that was there is gone since the last question: what voice did to its words is over.
    pub fn take_song_ended(&mut self) -> bool {
        std::mem::take(&mut self.song_ended)
    }

    /// T53.7: the next step takes the answer as a new one and holds it from then.
    pub fn restart_answer(&mut self) {
        self.answer_since = None;
    }

    /// Back to the bar: after a request the words are not left open.
    fn fold(&mut self) {
        self.open = false;
        self.hover_since = None;
        self.left_at = None;
    }

    /// The part of the song: the voice is not on show.
    fn lyrics(&mut self, i: &Inputs) -> Mode {
        // A full-screen program hides it; only `always` is meant to stay over it (DESIGN.md 4.17).
        let song = (i.lyrics_visible || i.music) && !(i.fullscreen && i.lyrics_mode != PcOverlay::Always);
        self.song_ended |= self.had_song && !(i.lyrics_visible || i.music);
        self.had_song = i.lyrics_visible || i.music;
        // T30.1: a recording is always on show; over a full screen only as the bar.
        if !song && (!i.recording || i.fullscreen) {
            self.fold();
            return if i.recording { Mode::Tab } else { Mode::Hidden };
        }
        // T43.4: folded by voice, the words stay away until they are pointed at.
        if song && i.hold != Hold::Folded && (i.hold == Hold::Open || i.lyrics_mode == PcOverlay::Always || i.rest == Rest::Lyrics) {
            return Mode::Compact;
        }
        if i.hovered {
            self.left_at = None;
            let since = *self.hover_since.get_or_insert(i.now_ms);
            self.open |= i.now_ms.saturating_sub(since) >= BAR_OPEN_MS;
        } else {
            self.hover_since = None;
            if self.open {
                let left = *self.left_at.get_or_insert(i.now_ms);
                if i.now_ms.saturating_sub(left) >= BAR_CLOSE_MS {
                    self.fold();
                }
            }
        }
        if self.open {
            Mode::Compact
        } else {
            Mode::Tab
        }
    }
}
#[cfg(test)]
mod tests {
    /// T53.6: the part being read goes beside a finished answer only; without one nothing is added.
    #[test]
    fn the_part_being_read_goes_beside_a_finished_answer() {
        let mut done = Some(serde_json::json!({ "phase": "done", "reply": "a. b." }));
        super::add_speaking_part(done.as_mut(), Some("b.".into()));
        assert_eq!(done.as_ref().unwrap()["speakingPart"], "b.");
        let mut listening = Some(serde_json::json!({ "phase": "listening", "reply": "a. b." }));
        super::add_speaking_part(listening.as_mut(), Some("b.".into()));
        assert!(listening.unwrap().get("speakingPart").is_none());
        let mut short = Some(serde_json::json!({ "phase": "done", "reply": "a." }));
        super::add_speaking_part(short.as_mut(), None);
        assert!(short.unwrap().get("speakingPart").is_none());
    }
    /// T53.7: the answer opens again after the island folded; a new request forgets it.
    #[test]
    fn the_answer_field_of_the_panel_opens_the_last_answer_again() {
        use super::{Reopen, VoiceInput};
        let answer = |text: &str| Some(serde_json::json!({ "phase": "done", "reply": text, "actions": ["a"] }));
        let done = VoiceInput::Answer { actions: false };
        let mut r = Reopen::default();
        assert_eq!(r.step(VoiceInput::Idle, None, true), (VoiceInput::Idle, None, false), "nothing was answered yet");
        r.step(done, answer("one"), false);
        let (input, view, open) = r.step(VoiceInput::Idle, None, true);
        assert_eq!((input, open), (VoiceInput::Answer { actions: true }, true));
        assert_eq!(view, Some(serde_json::json!({ "phase": "done", "reply": "one" })), "no stale buttons");
        r.close();
        assert!(!r.step(VoiceInput::Idle, None, false).2);
        // Still on show: it stays as it is, and a new answer takes over.
        assert_eq!(r.step(done, answer("one"), true).1, answer("one"));
        assert!(!r.step(done, answer("two"), false).2);
        r.step(VoiceInput::Active, None, false);
        assert!(!r.step(VoiceInput::Idle, None, true).2, "a new request forgot it");
    }

    #[test]
    fn the_lyrics_status_is_loading_only_while_searching() {
        assert_eq!([lyrics_status(true, true), lyrics_status(false, true), lyrics_status(false, false)], ["ready", "loading", "none"]);
    }

    #[test]
    fn media_buttons_name_four_operations_and_nothing_else() {
        use crate::model::MediaOp;
        assert_eq!(media_op("mute"), Some(MediaOp::Mute), "mute is the toggle of the output");
        assert_eq!([media_op("prev"), media_op("play_pause"), media_op("next")], [Some(MediaOp::Prev), Some(MediaOp::PlayPause), Some(MediaOp::Next)]);
        for bad in ["", "vol_up", "shuffle", "Mute", "run:calc", "next "] {
            assert_eq!(media_op(bad), None, "{bad}");
        }
    }

    #[test]
    fn windows_not_found_are_said_as_a_short_answer_with_the_count() {
        let p = windows_missing_payload(2);
        let (input, view) = voice_view(Some(&p), None, None, None, &[]);
        assert_eq!(input, VoiceInput::Answer { actions: false });
        let view = view.unwrap();
        assert_eq!(view["replyKey"], "voice.reply.windows_missing");
        assert_eq!(view["replyArgs"]["count"], "2");
        assert_eq!(windows_missing_payload(1)["reply"], "Could not find 1 window");
    }

    use super::*;

    fn song(now_ms: u64) -> Inputs {
        Inputs { hold: Hold::None, now_ms, voice: VoiceInput::Idle, hovered: false, lyrics_visible: true, lyrics_mode: PcOverlay::Auto, music: true, rest: Rest::Bar, fullscreen: false, recording: false }
    }

    /// Nothing plays.
    fn silence(now_ms: u64) -> Inputs {
        Inputs { lyrics_visible: false, music: false, ..song(now_ms) }
    }

    #[test]
    fn a_recording_is_never_hidden_and_the_cursor_opens_it() {
        let mut m = Machine::default();
        let rec = |now, hovered, fullscreen| Inputs { recording: true, hovered, fullscreen, rest: Rest::Lyrics, ..silence(now) };
        assert_eq!(m.step(&rec(0, false, false)), Mode::Tab);
        assert_eq!(m.step(&rec(100, true, false)), Mode::Tab);
        assert_eq!(m.step(&rec(100 + BAR_OPEN_MS, true, false)), Mode::Compact);
        assert_eq!(m.step(&rec(5_000, false, true)), Mode::Tab, "over a full screen: the bar");
        assert_eq!(m.step(&Inputs { recording: true, fullscreen: true, ..song(6_000) }), Mode::Tab);
        assert_eq!(m.step(&Inputs { recording: true, voice: VoiceInput::Active, ..silence(7_000) }), Mode::Expanded);
        assert_eq!(m.step(&silence(40_000)), Mode::Hidden);
    }

    /// T43.4: "show the lyrics" opens the words, "hide" folds them into the bar whatever the settings say; the words
    /// stay "open" while the voice is on show, and the end of the song is told once.
    #[test]
    fn voice_opens_the_words_and_folds_them() {
        let mut m = Machine::default();
        assert_eq!(m.step(&song(0)), Mode::Tab);
        assert!(!m.words_open());
        assert_eq!(m.step(&Inputs { hold: Hold::Open, ..song(100) }), Mode::Compact);
        assert!(m.words_open());
        assert_eq!(m.step(&Inputs { voice: VoiceInput::Active, ..song(200) }), Mode::Expanded);
        assert!(m.words_open(), "what was on screen as the request began");
        for pinned in [Inputs { lyrics_mode: PcOverlay::Always, ..song(300) }, Inputs { rest: Rest::Lyrics, ..song(400) }] {
            assert_eq!(m.step(&pinned), Mode::Compact);
            assert_eq!(m.step(&Inputs { hold: Hold::Folded, ..pinned }), Mode::Tab);
            assert!(!m.words_open());
        }
        // The cursor still opens a folded bar.
        let pointed = |now| Inputs { hold: Hold::Folded, hovered: true, ..song(now) };
        m.step(&pointed(500));
        assert_eq!(m.step(&pointed(500 + BAR_OPEN_MS)), Mode::Compact);
        assert!(!m.take_song_ended());
        m.step(&silence(9_000));
        assert!(m.take_song_ended() && !m.words_open());
        m.step(&silence(9_100));
        assert!(!m.take_song_ended(), "told once");
    }

    #[test]
    fn nothing_to_show_is_hidden() {
        let mut m = Machine::default();
        assert_eq!(m.step(&silence(0)), Mode::Hidden);
    }

    #[test]
    fn voice_is_expanded_and_an_answer_is_held_8_seconds_or_20_with_buttons() {
        let mut m = Machine::default();
        assert_eq!(m.step(&Inputs { voice: VoiceInput::Active, ..song(0) }), Mode::Expanded);
        let answer = |now, actions| Inputs { voice: VoiceInput::Answer { actions }, ..silence(now) };
        assert_eq!(m.step(&answer(1_000, false)), Mode::Expanded);
        assert_eq!(m.step(&answer(8_999, false)), Mode::Expanded);
        assert_eq!(m.step(&answer(9_000, false)), Mode::Hidden, "8 s after the answer, back to what was");
        let mut m = Machine::default();
        assert_eq!(m.step(&answer(0, true)), Mode::Expanded);
        assert_eq!(m.step(&answer(19_999, true)), Mode::Expanded);
        assert_eq!(m.step(&answer(20_000, true)), Mode::Hidden);
    }

    #[test]
    fn pointing_at_an_answer_keeps_it_and_it_leaves_two_seconds_after_the_cursor() {
        let mut m = Machine::default();
        let answer = |now, hovered| Inputs { voice: VoiceInput::Answer { actions: false }, hovered, ..silence(now) };
        assert_eq!(m.step(&answer(0, false)), Mode::Expanded);
        assert_eq!(m.step(&answer(7_000, true)), Mode::Expanded);
        assert_eq!(m.step(&answer(30_000, true)), Mode::Expanded, "held while pointed at");
        assert_eq!(m.step(&answer(31_999, false)), Mode::Expanded);
        assert_eq!(m.step(&answer(32_000, false)), Mode::Hidden);
    }

    #[test]
    fn a_song_rests_as_the_bar_and_an_answer_returns_to_it() {
        let mut m = Machine::default();
        assert_eq!(m.step(&song(0)), Mode::Tab);
        assert_eq!(m.step(&Inputs { voice: VoiceInput::Active, ..song(500) }), Mode::Expanded);
        assert_eq!(m.step(&Inputs { voice: VoiceInput::Answer { actions: false }, ..song(1_000) }), Mode::Expanded);
        assert_eq!(m.step(&Inputs { voice: VoiceInput::Answer { actions: false }, ..song(9_000) }), Mode::Tab);
        // A song without lines still shows the bar.
        assert_eq!(m.step(&Inputs { lyrics_visible: false, ..song(10_000) }), Mode::Tab);
        assert_eq!(m.step(&silence(11_000)), Mode::Hidden);
    }

    #[test]
    fn the_bar_opens_after_a_short_hover_and_folds_after_the_cursor_left() {
        let mut m = Machine::default();
        let at = |now, hovered| Inputs { hovered, ..song(now) };
        assert_eq!(m.step(&at(0, true)), Mode::Tab);
        assert_eq!(m.step(&at(149, true)), Mode::Tab);
        assert_eq!(m.step(&at(150, true)), Mode::Compact);
        assert_eq!(m.step(&at(5_000, false)), Mode::Compact, "just left");
        assert_eq!(m.step(&at(5_599, false)), Mode::Compact);
        assert_eq!(m.step(&at(5_600, false)), Mode::Tab);
        // Passing over it does not open it.
        assert_eq!(m.step(&at(6_000, true)), Mode::Tab);
        assert_eq!(m.step(&at(6_060, false)), Mode::Tab);
        assert_eq!(m.step(&at(6_200, true)), Mode::Tab);
        // Coming back before the fold keeps it open.
        assert_eq!(m.step(&at(6_400, true)), Mode::Compact);
        assert_eq!(m.step(&at(7_000, false)), Mode::Compact);
        assert_eq!(m.step(&at(7_300, true)), Mode::Compact);
        assert_eq!(m.step(&at(7_800, false)), Mode::Compact);
    }

    #[test]
    fn words_all_the_time_by_the_setting_or_the_overlay() {
        let mut m = Machine::default();
        assert_eq!(m.step(&Inputs { rest: Rest::Lyrics, ..song(0) }), Mode::Compact);
        assert_eq!(m.step(&Inputs { rest: Rest::Lyrics, fullscreen: true, ..song(1) }), Mode::Hidden);
        for t in [0, 10_000, 100_000] {
            assert_eq!(m.step(&Inputs { lyrics_mode: PcOverlay::Always, ..song(t) }), Mode::Compact);
        }
        assert_eq!(m.step(&Inputs { lyrics_mode: PcOverlay::Always, fullscreen: true, ..song(1) }), Mode::Compact);
    }

    #[test]
    fn a_full_screen_program_hides_the_bar_but_not_the_voice() {
        let mut m = Machine::default();
        assert_eq!(m.step(&Inputs { fullscreen: true, ..song(0) }), Mode::Hidden);
        assert_eq!(m.step(&Inputs { fullscreen: true, voice: VoiceInput::Active, ..song(1) }), Mode::Expanded);
        assert_eq!(m.step(&Inputs { fullscreen: true, voice: VoiceInput::Answer { actions: false }, ..song(2) }), Mode::Expanded);
    }
    #[test]
    fn the_settings_have_defaults_and_stay_in_range() {
        use crate::model::IslandConfig;
        assert_eq!(Settings::of(None), Settings { resting_mode: Rest::Bar, bar_height: 10, bar_position: Align::Center });
        let c = IslandConfig { resting_mode: Some("lyrics".into()), bar_height: Some(40), bar_position: Some("right".into()) };
        assert_eq!(Settings::of(Some(&c)), Settings { resting_mode: Rest::Lyrics, bar_height: 16, bar_position: Align::Right });
        let c = IslandConfig { resting_mode: Some("else".into()), bar_height: Some(1), bar_position: Some("else".into()) };
        assert_eq!(Settings::of(Some(&c)), Settings { bar_height: 6, ..Settings::default() });
        assert_eq!(serde_json::to_value(Settings::default()).unwrap(), json!({ "restingMode": "bar", "barHeight": 10, "barPosition": "center" }));
    }

    #[test]
    fn the_voice_payload_becomes_the_voice_of_the_event() {
        let none = voice_view(None, None, None, None, &[]);
        assert_eq!((none.0, none.1), (VoiceInput::Idle, None));
        let idle = json!({ "state": "idle" });
        assert_eq!(voice_view(Some(&idle), None, None, None, &[]).0, VoiceInput::Idle);
        let listening = json!({ "state": "listening", "level": 0.4, "id": "a1", "hotkey": "Ctrl+Alt+Space", "source": "pc" });
        let (input, v) = voice_view(Some(&listening), None, None, None, &[json!({ "label": "Translate", "command": "translate" })]);
        let v = v.unwrap();
        assert_eq!(input, VoiceInput::Active);
        assert_eq!((v["active"].clone(), v["phase"].clone(), v["level"].clone()), (json!(true), json!("listening"), json!(0.4)));
        assert!(v.get("confirmId").is_none() && v.get("hotkey").is_none() && v.get("source").is_none(), "only what the island shows");
        assert_eq!(v["chips"][0]["label"], "Translate", "chips are offered while it listens");
        let done = json!({ "state": "done", "reply": "It is about cats.", "actions": ["copy", "insert"], "replyKey": "voice.status.cpu", "replyArgs": { "pct": "23" } });
        let (input, v) = voice_view(Some(&done), None, None, None, &[json!({ "label": "x" })]);
        let v = v.unwrap();
        assert_eq!(input, VoiceInput::Answer { actions: true });
        assert_eq!((v["active"].clone(), v["actions"].clone(), v["replyArgs"]["pct"].clone()), (json!(false), json!(["copy", "insert"]), json!("23")));
        assert!(v.get("chips").is_none());
        let card = json!({ "state": "done", "reply": "the translation", "pasteHint": "copied" });
        let (input, v) = voice_view(Some(&card), None, None, None, &[]);
        assert_eq!((input, v.unwrap()["pasteHint"].clone()), (VoiceInput::Answer { actions: true }, json!("copied")));
        let plain = json!({ "state": "error", "reply": "Nothing to continue" });
        assert_eq!(voice_view(Some(&plain), None, None, None, &[]).0, VoiceInput::Answer { actions: false });
        let confirm = json!({ "state": "confirm", "id": "c9", "confirm": { "text": "Lock the computer", "key": "voice.confirm.lock" } });
        assert_eq!(voice_view(Some(&confirm), None, None, None, &[]).1.unwrap()["confirmId"], "c9");
        let slow = voice_view(Some(&json!({ "state": "thinking" })), Some(Progress { eta_sec: 10, elapsed_sec: 3 }), None, None, &[]).1.unwrap();
        assert_eq!(slow["slow"], json!({ "etaSec": 10, "elapsedSec": 3 }));
        let downloading = voice_view(Some(&json!({ "state": "thinking" })), None, Some(42), None, &[]).1.unwrap();
        assert_eq!(downloading["download"], json!({ "pct": 42 }));
        let loading = voice_view(Some(&json!({ "state": "loading" })), None, None, Some(7), &[]).1.unwrap();
        assert_eq!(loading["loading"], json!({ "etaSec": 7 }));
        assert!(voice_view(Some(&json!({ "state": "thinking" })), None, None, Some(7), &[]).1.unwrap().get("loading").is_none());
        let mut reading = voice_view(Some(&json!({ "state": "thinking" })), None, None, None, &[]).1;
        add_stop_hint(reading.as_mut(), true);
        assert_eq!(reading.as_ref().unwrap()["stopHint"], "voice");
        add_stop_hint(reading.as_mut(), false);
        assert_eq!(reading.unwrap()["stopHint"], "esc");
        add_stop_hint(None, true);
    }

    /// T76.6: the buttons go to the island with the handle their "cancel" needs.
    #[test]
    fn t766_the_island_gets_the_buttons_of_a_question() {
        let asked = json!({ "state": "done", "id": "c3", "replyKey": "sched.say_half", "choices": { "ask": "n", "items": [] } });
        let view = voice_view(Some(&asked), None, None, None, &[]).1.unwrap();
        assert_eq!((view["confirmId"].as_str(), view["choices"]["ask"].as_str()), (Some("c3"), Some("n")));
    }

    use crate::voice::timers::{Timers, View};

    fn timer(id: &str, ends_at: u64) -> View {
        View { id: id.into(), label: None, ends_at, total_sec: 60, done: None }
    }

    fn over(id: &str, ends_at: u64) -> View {
        View { done: Some(true), ..timer(id, ends_at) }
    }

    /// A watch that has looked at `list` once, at the moment 0.
    fn watching(list: &[View]) -> TimerWatch {
        let mut w = TimerWatch::default();
        assert_ne!(w.step(list, 0, 0, false, false), Some(TimerShow::Set), "the timers of the last run are not new");
        w
    }

    #[test]
    fn t786a_a_timer_that_is_set_or_changed_is_on_show_for_four_seconds() {
        let mut w = watching(&[]);
        let set = [timer("a", 300_000)];
        assert_eq!(w.step(&set, 1_000, 1_000, false, false), Some(TimerShow::Set));
        assert!(w.open());
        assert_eq!(w.step(&set, 4_999, 4_999, false, false), Some(TimerShow::Set));
        assert_eq!(w.step(&set, 5_000, 5_000, false, false), None);
        assert!(!w.open());
        let longer = [timer("a", 360_000)];
        assert_eq!(w.step(&longer, 9_000, 9_000, false, false), Some(TimerShow::Set), "more time");
        assert_eq!(w.step(&[], 9_100, 9_100, false, false), None, "cancelled: nothing to show");
        let mut w = watching(&[timer("a", 300_000), timer("b", 400_000)]);
        assert_eq!(w.step(&[timer("b", 400_000)], 100, 100, false, false), None, "a cancel opens nothing");
    }

    #[test]
    fn t786a_the_last_ten_seconds_lead_to_the_end_without_a_gap() {
        let mut w = watching(&[timer("a", 60_000)]);
        let at = |w: &mut TimerWatch, now: u64| w.step(&[timer("a", 60_000)], now, now, false, false);
        assert_eq!(at(&mut w, 49_999), None);
        assert_eq!(at(&mut w, 50_000), Some(TimerShow::Last));
        assert_eq!(at(&mut w, 60_900), Some(TimerShow::Last), "the book has not noticed the end yet");
        assert_eq!(w.step(&[over("a", 60_000)], 61_000, 61_000, false, false), Some(TimerShow::Done));
    }

    #[test]
    fn t786a_a_finished_timer_stays_until_it_is_dismissed_or_leaves_the_list() {
        let others = timer("b", 900_000);
        let mut w = watching(&[timer("a", 1_000), others.clone()]);
        let done = [over("a", 1_000), others.clone()];
        assert_eq!(w.step(&done, 1_500, 1_500, false, false), Some(TimerShow::Done));
        assert_eq!(w.step(&done, 60_000, 60_000, false, false), Some(TimerShow::Done));
        assert_eq!(w.step(std::slice::from_ref(&others), 61_500, 61_500, false, false), None, "60 s are over");
        // "Close" under the pointer closes it although another timer runs.
        let mut w = watching(&[timer("a", 1_000), others.clone()]);
        w.step(&done, 1_500, 1_500, false, true);
        assert_eq!(w.step(std::slice::from_ref(&others), 5_000, 5_000, false, true), None);
        // "+1 min" of a finished one is a new countdown.
        let mut w = watching(&[timer("a", 1_000)]);
        w.step(&done, 1_500, 1_500, false, true);
        assert_eq!(w.step(&[timer("a", 65_000), others], 5_000, 5_000, false, false), Some(TimerShow::Set));
    }

    #[test]
    fn t786a_what_is_going_on_comes_first_and_only_the_end_waits_for_it() {
        let mut w = watching(&[]);
        let set = [timer("a", 60_000)];
        assert_eq!(w.step(&set, 1_000, 1_000, true, false), None);
        assert_eq!(w.step(&set, 1_100, 1_100, false, false), None, "set during an answer: skipped, not shown late");
        assert_eq!(w.step(&set, 52_000, 52_000, true, false), None, "the last seconds are skipped");
        let done = [over("a", 60_000)];
        assert_eq!(w.step(&done, 60_500, 60_500, true, false), None);
        assert_eq!(w.step(&done, 80_000, 80_000, false, false), Some(TimerShow::Done), "the end waited");
        assert_eq!(w.step(&done, 81_000, 81_000, true, false), None, "a new request takes the place");
        assert_eq!(w.step(&done, 90_000, 90_000, false, false), Some(TimerShow::Done), "and gives it back");
    }

    #[test]
    fn t786a_the_pointer_keeps_it_open_and_never_opens_it() {
        let set = [timer("a", 300_000)];
        let mut w = watching(&[]);
        w.step(&set, 1_000, 1_000, false, false);
        for now in [4_900, 9_000, 30_000] {
            assert_eq!(w.step(&set, now, now, false, true), Some(TimerShow::Set), "{now}");
        }
        assert_eq!(w.step(&set, 31_900, 31_900, false, false), Some(TimerShow::Set));
        assert_eq!(w.step(&set, 32_000, 32_000, false, false), None);
        assert_eq!(w.step(&set, 33_000, 33_000, false, true), None);
        // The finished one timed out under the pointer: the others stay on show.
        let both = |done: bool| if done { vec![over("a", 1_000), timer("b", 900_000)] } else { vec![timer("b", 900_000)] };
        let mut w = watching(&[timer("a", 1_000), timer("b", 900_000)]);
        w.step(&both(true), 1_500, 1_500, false, true);
        assert_eq!(w.step(&both(false), 61_500, 61_500, false, true), Some(TimerShow::Set));
    }

    /// With the real book: what ended while Aisana was closed leaves a message only.
    #[test]
    fn t786a_a_timer_that_ended_while_aisana_was_closed_opens_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let book = Timers::load(dir.path());
        book.add(Some("tea".into()), 20, 0).unwrap();
        book.add(None, 30, 0).unwrap();
        book.tick(20_000);
        drop(book);
        let book = Timers::load(dir.path());
        let mut w = TimerWatch::default();
        assert_eq!(book.views().len(), 2);
        assert_eq!(w.step(&book.views(), 40_000, 0, false, false), None, "one finished before, one ended meanwhile");
        assert_eq!(book.take_missed(40_000).len(), 1);
        assert_eq!(w.step(&book.views(), 41_000, 1_000, false, false), None);
        // The same book goes on as usual.
        let id = book.add(None, 5, 41_000).unwrap().id;
        assert_eq!(w.step(&book.views(), 41_100, 1_100, false, false), Some(TimerShow::Last), "5 s: its last seconds at once");
        book.tick(46_000);
        assert_eq!(w.step(&book.views(), 46_000, 6_000, false, false), Some(TimerShow::Done));
        book.dismiss(&id);
        assert_eq!(w.step(&book.views(), 47_000, 7_000, false, true), None);
        assert_eq!(serde_json::to_value(TimerShow::Last).unwrap(), "last");
    }

    fn paused_card(id: &str) -> Value {
        json!({ "state": "done", "id": id, "replyKey": "voice.reply.task_paused", "reply": "You have the mouse, waiting" })
    }

    #[test]
    fn t7317_a_card_on_pause_names_its_task() {
        let (input, view) = voice_view(Some(&paused_card("c1")), None, None, None, &[]);
        assert_eq!(view.unwrap()["confirmId"], "c1", "Continue and Stop of the card are about its own task");
        assert_eq!(input, VoiceInput::Answer { actions: false });
        let done = json!({ "state": "done", "id": "c2", "replyKey": "voice.reply.task_done", "reply": "Done" });
        assert!(voice_view(Some(&done), None, None, None, &[]).1.unwrap().get("confirmId").is_none());
    }

    #[test]
    fn t7317_the_card_on_pause_stays_while_its_task_waits() {
        let mut keep = Keep::default();
        let view = |p: &Value| voice_view(Some(p), None, None, None, &[]);
        let (input, voice) = view(&paused_card("c1"));
        assert_eq!(keep.step(input, voice, None, false, false, |c| c == "c1").0, VoiceInput::Active, "it does not fold with time");
        // The host has taken the pill away.
        let (input, voice) = keep.step(VoiceInput::Idle, None, None, false, true, |c| c == "c1");
        assert_eq!((input, voice.unwrap()["confirmId"].clone()), (VoiceInput::Active, json!("c1")));
        // Another request and its answer are shown, and the card comes back after them.
        let other = json!({ "state": "done", "reply": "Volume 40" });
        let (input, voice) = view(&other);
        assert_eq!(keep.step(input, voice, None, false, true, |_| true).1.unwrap()["reply"], "Volume 40");
        assert_eq!(keep.step(VoiceInput::Idle, None, None, false, true, |_| true).1.unwrap()["confirmId"], "c1");
        // Stopped, resumed or forgotten: gone at once, also when the host still shows it.
        let (input, voice) = view(&paused_card("c1"));
        assert_eq!(keep.step(input, voice, None, true, true, |_| false), (VoiceInput::Idle, None));
        assert_eq!(keep.step(VoiceInput::Idle, None, None, true, true, |_| false), (VoiceInput::Idle, None));
    }

    #[test]
    fn t7317_an_answer_under_the_pointer_does_not_go() {
        let mut keep = Keep::default();
        let shown = json!({ "state": "done", "reply": "It is about cats.", "actions": ["copy"], "followMs": 5000 });
        let (input, voice) = voice_view(Some(&shown), None, None, None, &[]);
        keep.step(input, voice, None, false, false, |_| false);
        let (input, voice) = keep.step(VoiceInput::Idle, None, None, true, true, |_| false);
        let voice = voice.expect("held by the pointer");
        assert_eq!((input, voice["reply"].clone()), (VoiceInput::Answer { actions: true }, json!("It is about cats.")));
        assert!(voice.get("followMs").is_none() && voice.get("actions").is_some(), "{voice}");
        assert_eq!(keep.step(VoiceInput::Idle, None, None, false, true, |_| false), (VoiceInput::Idle, None), "the pointer left");
        assert_eq!(keep.step(VoiceInput::Idle, None, None, true, true, |_| false), (VoiceInput::Idle, None), "and it does not come back");
        // The pointer on the words of a song brings no old answer back.
        let (input, voice) = voice_view(Some(&shown), None, None, None, &[]);
        keep.step(input, voice, None, false, false, |_| false);
        assert_eq!(keep.step(VoiceInput::Idle, None, None, true, false, |_| false), (VoiceInput::Idle, None));
    }

    /// T73.24: the listening for a continuation that ends in silence leaves the answer to the pointer on it.
    #[test]
    fn t7324_the_answer_under_the_pointer_outlives_the_silent_follow_up() {
        let mut keep = Keep::default();
        let mut step = |payload: Option<Value>, request: &str, hovered: bool| {
            let (input, voice) = voice_view(payload.as_ref(), None, None, None, &[]);
            keep.step(input, voice, Some(request), hovered, true, |_| false)
        };
        let answer = json!({ "state": "done", "reply": "It is 14:05" });
        let listening = json!({ "state": "listening", "reply": "It is 14:05", "followMs": 4000 });
        step(Some(answer.clone()), "1", true);
        step(Some(listening.clone()), "2", true);
        // A sound that is taken for speech: the countdown and the answer leave the card, the request is the same.
        step(Some(json!({ "state": "listening" })), "2", true);
        step(Some(json!({ "state": "recognizing" })), "2", true);
        let (input, voice) = step(None, "", true);
        assert_eq!((input, voice.map(|v| v["reply"].clone())), (VoiceInput::Answer { actions: true }, Some(json!("It is 14:05"))));
        // Words are recognised: a new request, the old answer is gone with it.
        step(Some(listening.clone()), "3", true);
        step(Some(json!({ "state": "thinking", "heard": "louder" })), "3", true);
        assert_eq!(step(None, "", true), (VoiceInput::Idle, None));
        // A request begun anew while the continuation is waited for forgets it too.
        step(Some(answer), "4", true);
        step(Some(listening), "5", true);
        step(Some(json!({ "state": "listening" })), "6", true);
        assert_eq!(step(None, "", true), (VoiceInput::Idle, None));
    }

    /// T73.25: after Esc or "thanks" the answer does not come back, the pointer on it or not.
    #[test]
    fn t7325_the_answer_goes_when_the_conversation_is_ended() {
        let mut keep = Keep::default();
        let answer = json!({ "state": "done", "reply": "It is 14:05" });
        let listening = json!({ "state": "listening", "reply": "It is 14:05", "followMs": 4000 });
        for (payload, request) in [(&answer, "1"), (&listening, "2")] {
            let (input, voice) = voice_view(Some(payload), None, None, None, &[]);
            keep.step(input, voice, Some(request), true, true, |_| false);
        }
        keep.forget();
        assert_eq!(keep.step(VoiceInput::Idle, None, None, true, true, |_| false), (VoiceInput::Idle, None));
    }
}