//! Voice control (DATA_MODEL.md 12): phrase matching (`matcher`), the tools that are its only power (`tools`), the state
//! machine of one request (`pipeline`) and, here, the entrance for the phone: the `voice_*` messages of protocol v2.
//!
//! The phone sends audio and answers; it never says what to run. Every message passes `VoiceHub`, which checks the shape
//! and the limits, and only then reaches the pipeline (ARCHITECTURE.md S24).

pub mod addbutton;
pub mod assist;
pub mod audio;
pub mod ask;
pub mod brief;
pub mod calc;
pub mod caption;
pub mod check;
pub mod clipboard;
pub mod context;
pub mod cues;
pub mod dictation;
pub mod duck;
pub mod endpoint;
pub mod extra;
pub mod front;
pub mod face;
pub mod host;
pub mod hallucination;
pub mod guides;
pub mod intent_eval;
pub mod heavy;
pub mod highlight;
pub mod hotkey;
pub mod llm;
pub mod matcher;
pub mod memory;
pub mod mic;
pub mod namecheck;
pub mod modes;
pub mod notices;
pub mod ocr;
pub mod orb;
pub mod piper;
pub mod piper_engine;
pub mod piper_host;
pub mod tts_ort;
pub mod hold;
pub mod permit;
pub mod phrases;
pub mod pipeline;
pub mod plainclean;
pub mod screen;
pub mod textops;
pub mod texttool;
pub mod wake;
pub mod wake_engine;
pub mod wake_host;
pub mod chain;
pub mod commandgate;
mod asked;
mod finishing;
pub mod chatmark;
pub mod chats;
pub mod choices;
pub mod screenagent;
pub mod savebutton;
pub mod safety;
pub mod said;
pub mod stt_engine;
pub mod vosk_engine;
pub mod kk_grammar;
pub mod sttprompt;
pub mod followup;
pub mod play;
pub mod startsound;
pub mod guard;
pub mod screenhelp;
pub mod inputwatch;
pub mod screenkeys;
pub mod openitem;
pub mod screenrun;
pub mod screensearch;
pub mod screentask;
pub mod shellguard;
pub mod tasks;
pub mod slowpath;
pub mod soundlike;
pub mod speak;
pub mod spoken;
mod stay;
pub mod status;
pub mod target;
pub mod quick;
pub mod sites;
pub mod appnames;
pub mod timephrase;
/// T78.20: the dates of the calendar in a reminder.
mod datephrase;
/// T78.1: the timers by voice.
pub mod timers;
#[cfg(test)]
mod timetable_tests;
pub mod tools;
pub mod training;
pub mod transcript;
pub mod uia;
pub mod uia_events;
pub mod ui_snapshot;
pub mod webview;
pub mod winkeys;
pub mod winops;
pub mod worded;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;

use crate::proto::ErrorCode;

/// 16 kHz mono PCM16.
pub const BYTES_PER_SECOND: usize = 32_000;
pub const MAX_RECORDING_SECONDS: usize = 30;
pub const MAX_RECORDING_BYTES: usize = BYTES_PER_SECOND * MAX_RECORDING_SECONDS;
/// One chunk is 100 ms.
pub const MAX_CHUNK_BYTES: usize = 3200;
/// The bucket of one phone (PROTOCOL.md, limits of `voice_chunk`): after a delay of the PC the chunks arrive in a burst,
/// so 60 may come at once, and 15 more every second.
pub const CHUNK_BURST: f64 = 60.0;
pub const CHUNKS_PER_SECOND: f64 = 15.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoiceError {
    /// Voice control is not turned on on this PC.
    Off,
    /// A recording of this phone, or another voice request, is already running.
    Busy,
    BadId,
    /// A chunk without a recording, with a gap in `seq`, bad base64, odd or oversized data.
    BadChunk(&'static str),
    TooFast,
}

impl VoiceError {
    pub fn code(&self) -> ErrorCode {
        match self {
            VoiceError::Off => ErrorCode::NotFound,
            VoiceError::Busy | VoiceError::TooFast => ErrorCode::RateLimited,
            VoiceError::BadId | VoiceError::BadChunk(_) => ErrorCode::BadMessage,
        }
    }

    pub fn message(&self) -> String {
        match self {
            VoiceError::Off => "voice control is off".into(),
            VoiceError::Busy => "another voice request is running".into(),
            VoiceError::BadId => "bad voice id".into(),
            VoiceError::BadChunk(why) => format!("bad voice chunk: {why}"),
            VoiceError::TooFast => "too many voice chunks".into(),
        }
    }
}

/// What the hub needs from the pipeline (the pipeline `Driver` implements it).
pub trait PhoneSink: Send + Sync {
    /// A phone wants to record. `Err(Busy)` when a request is already running.
    fn start(&self, id: &str) -> Result<(), VoiceError>;
    fn audio(&self, pcm: &[u8]);
    fn end(&self, id: &str);
    fn cancel(&self, id: &str);
    fn confirm(&self, id: &str, yes: bool, ask: Option<&str>);
    /// Whether the sound of the request `id` is still waited for. The PC ends a request by itself too (the watchdog, a
    /// key, the PC's own request), and the hub learns it only here.
    fn recording(&self, id: &str) -> bool;
}

impl PhoneSink for pipeline::Driver {
    fn recording(&self, id: &str) -> bool {
        let state = self.state();
        state.id.as_deref() == Some(id) && state.phase == pipeline::Phase::Listening
    }
    fn start(&self, id: &str) -> Result<(), VoiceError> {
        use pipeline::{Event, Phase, Source};
        if !matches!(self.state().phase, Phase::Idle | Phase::Done(_) | Phase::Failed(_)) {
            return Err(VoiceError::Busy);
        }
        self.handle_event(Event::Start { id: id.to_string(), source: Source::Phone });
        Ok(())
    }
    fn audio(&self, pcm: &[u8]) {
        self.push_audio(pcm);
    }
    fn end(&self, id: &str) {
        if self.state().id.as_deref() == Some(id) {
            self.handle_event(pipeline::Event::AudioEnd);
        }
    }
    fn cancel(&self, id: &str) {
        if self.state().id.as_deref() == Some(id) {
            self.handle_event(pipeline::Event::Cancel);
        }
    }
    fn confirm(&self, id: &str, yes: bool, ask: Option<&str>) {
        self.handle_event(pipeline::Event::Answer { id: id.to_string(), yes, ask: ask.map(str::to_string) });
    }
}

struct Session {
    id: String,
    next_seq: u64,
    bytes: usize,
    /// The loudest sample so far: 0 tells a silent microphone from a quiet speaker.
    peak: u16,
    /// T35.9: the end of the phrase by silence, over whole chunks of 100 ms (a message of the phone is shorter).
    end: endpoint::PhoneEndpoint,
    pending: Vec<u8>,
    /// T36.2: the button is held: only its release (`voice_end`) or the limit of 30 s ends the recording, never silence.
    hold: bool,
}

impl Session {
    /// Takes the sound of one message; `true`: the phrase is over.
    fn phrase_over(&mut self, pcm: &[u8]) -> bool {
        if self.hold {
            return false;
        }
        self.pending.extend_from_slice(pcm);
        while self.pending.len() >= MAX_CHUNK_BYTES {
            let sum: f32 = self.pending.drain(..MAX_CHUNK_BYTES).collect::<Vec<u8>>().as_chunks::<2>().0.iter().map(|s| (i16::from_le_bytes(*s) as f32 / 32768.0).powi(2)).sum();
            if self.end.feed((sum / (MAX_CHUNK_BYTES / 2) as f32).sqrt()) {
                return true;
            }
        }
        false
    }
}

/// How many chunks a phone may still send now. It outlives the recording: a new one does not refill it.
struct Bucket {
    tokens: f64,
    at: Instant,
}

impl Bucket {
    fn take(&mut self, now: Instant) -> bool {
        let passed = now.saturating_duration_since(self.at).as_secs_f64();
        self.tokens = (self.tokens + passed * CHUNKS_PER_SECOND).min(CHUNK_BURST);
        self.at = self.at.max(now);
        if self.tokens < 1.0 {
            return false;
        }
        self.tokens -= 1.0;
        true
    }
}

impl Session {
    fn sound(&self) -> String {
        format!("{} chunks, {} ms of sound, peak {}", self.next_seq, self.bytes * 1000 / BYTES_PER_SECOND, self.peak)
    }
}

/// T32.H.3: one step of a phone request in `voice.log`, under the start of its id. Numbers and reasons only.
fn note(id: &str, step: &str) {
    if !cfg!(test) {
        mic::log_line(&format!("phone voice {}: {step}", id.get(..8).unwrap_or("?")));
    }
}

#[derive(Default)]
struct Hub {
    sink: Option<Arc<dyn PhoneSink>>,
    /// One recording per device.
    sessions: HashMap<String, Session>,
    /// The chunk limit of each phone.
    buckets: HashMap<String, Bucket>,
    /// T35.9: the recording of a phone that the PC ended by silence: what is still on its way is dropped without a word.
    ended: HashMap<String, String>,
    /// The device and id of the latest request: only it may answer its confirmation.
    owner: Option<(String, String)>,
    /// The latest refusal that was logged: a refused recording keeps sending chunks, one line says it.
    refused: Option<(String, String)>,
}

/// The page each phone shows (`page_shown`), and the phone that said it or spoke last. Kept while the agent runs: a phone
/// says its page again after every connection. It has a lock of its own: the pipeline asks for the page while the hub,
/// under its lock, is handing it a message of a phone (T32.H.3: with one lock the first `voice_start` never returned).
#[derive(Default)]
struct Pages {
    shown: HashMap<String, String>,
    latest: Option<String>,
}

/// The entrance of the `voice_*` messages. Without a sink (voice control off) every start is refused.
#[derive(Clone, Default)]
pub struct VoiceHub {
    inner: Arc<Mutex<Hub>>,
    /// Taken after `inner` when both are needed, never before it.
    pages: Arc<Mutex<Pages>>,
}

fn valid_id(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

impl VoiceHub {
    pub fn new() -> VoiceHub {
        VoiceHub::default()
    }

    /// Connects the pipeline (voice control turned on) or disconnects it (`None`).
    pub fn set_sink(&self, sink: Option<Arc<dyn PhoneSink>>) {
        let mut hub = self.inner.lock().unwrap();
        hub.sink = sink;
        if hub.sink.is_none() {
            hub.sessions.clear();
            hub.owner = None;
        }
    }

    pub fn start(&self, device: &str, id: &str) -> Result<(), VoiceError> {
        self.start_with(device, id, false)
    }

    /// `voice_start`; `hold`: the phone says its button is held (T36.2).
    pub fn start_with(&self, device: &str, id: &str, hold: bool) -> Result<(), VoiceError> {
        let result = self.begin(device, id, hold);
        match &result {
            Ok(()) => note(id, if hold { "start (held)" } else { "start" }),
            Err(e) => self.note_refusal(id, e),
        }
        result
    }

    fn note_refusal(&self, id: &str, e: &VoiceError) {
        let now = (id.to_string(), e.message());
        let mut hub = self.inner.lock().unwrap();
        if hub.refused.as_ref() != Some(&now) {
            note(id, &format!("refused: {}", now.1));
            hub.refused = Some(now);
        }
    }

    fn begin(&self, device: &str, id: &str, hold: bool) -> Result<(), VoiceError> {
        if !valid_id(id) {
            return Err(VoiceError::BadId);
        }
        let mut hub = self.inner.lock().unwrap();
        let sink = hub.sink.clone().ok_or(VoiceError::Off)?;
        // 0.81.0: a recording the PC has already ended is forgotten. Before, it stayed until the phone reconnected, and
        // every following request of that phone was refused with "another voice request is running".
        if hub.sessions.get(device).is_some_and(|s| sink.recording(&s.id)) {
            return Err(VoiceError::Busy);
        }
        sink.start(id)?;
        {
            let mut pages = self.pages.lock().unwrap();
            if pages.shown.contains_key(device) {
                pages.latest = Some(device.to_string());
            }
        }
        hub.ended.remove(device);
        hub.sessions.insert(device.to_string(), Session { id: id.to_string(), next_seq: 0, bytes: 0, peak: 0, end: Default::default(), pending: Vec::new(), hold });
        hub.owner = Some((device.to_string(), id.to_string()));
        Ok(())
    }

    /// One chunk (`seq` counts from 0 and grows by exactly 1). A gap cancels the recording; more than 30 s is cut and ended.
    pub fn chunk(&self, device: &str, id: &str, seq: u64, data: &str, now: Instant) -> Result<(), VoiceError> {
        let result = self.take_chunk(device, id, seq, data, now);
        if let Err(e) = &result {
            self.note_refusal(id, e);
        }
        result
    }

    fn take_chunk(&self, device: &str, id: &str, seq: u64, data: &str, now: Instant) -> Result<(), VoiceError> {
        let mut hub = self.inner.lock().unwrap();
        let sink = hub.sink.clone().ok_or(VoiceError::Off)?;
        if !hub.sessions.contains_key(device) && hub.ended.get(device).is_some_and(|e| e == id) {
            return Ok(());
        }
        let session = hub.sessions.get_mut(device).filter(|s| s.id == id).ok_or(VoiceError::BadChunk("no such recording"))?;
        if seq != session.next_seq {
            hub.sessions.remove(device);
            sink.cancel(id);
            return Err(VoiceError::BadChunk("a chunk is missing"));
        }
        if !hub.buckets.entry(device.to_string()).or_insert(Bucket { tokens: CHUNK_BURST, at: now }).take(now) {
            return Err(VoiceError::TooFast);
        }
        let session = hub.sessions.get_mut(device).expect("checked above");
        if data.len() > MAX_CHUNK_BYTES * 4 / 3 + 4 {
            return Err(VoiceError::BadChunk("too big"));
        }
        let mut pcm = STANDARD.decode(data).map_err(|_| VoiceError::BadChunk("not base64"))?;
        if pcm.len() > MAX_CHUNK_BYTES {
            return Err(VoiceError::BadChunk("too big"));
        }
        if pcm.is_empty() || pcm.len() % 2 != 0 {
            return Err(VoiceError::BadChunk("not 16-bit samples"));
        }
        session.next_seq += 1;
        let room = MAX_RECORDING_BYTES - session.bytes;
        let last = pcm.len() >= room;
        pcm.truncate(room);
        session.bytes += pcm.len();
        session.peak = pcm.as_chunks::<2>().0.iter().map(|s| i16::from_le_bytes(*s).unsigned_abs()).fold(session.peak, u16::max);
        sink.audio(&pcm);
        let over = session.phrase_over(&pcm);
        if last || over {
            if let Some(s) = hub.sessions.remove(device) {
                note(id, &format!("{}: {}", if last { "cut at the limit" } else { "end by silence" }, s.sound()));
            }
            if !last {
                hub.ended.insert(device.to_string(), id.to_string());
            }
            sink.end(id);
        }
        Ok(())
    }

    /// `voice_end` of an unknown recording is ignored (it may have ended by the 30 s limit).
    pub fn end(&self, device: &str, id: &str) {
        let mut hub = self.inner.lock().unwrap();
        if hub.sessions.get(device).is_some_and(|s| s.id == id) {
            if let Some(s) = hub.sessions.remove(device) {
                note(id, &format!("end: {}", s.sound()));
            }
            if let Some(sink) = hub.sink.clone() {
                sink.end(id);
            }
        }
    }

    pub fn cancel(&self, device: &str, id: &str) {
        let mut hub = self.inner.lock().unwrap();
        let ours = hub.sessions.get(device).is_some_and(|s| s.id == id) || hub.owner.as_ref().is_some_and(|o| o.0 == device && o.1 == id);
        if ours {
            note(id, "cancelled by the phone");
            hub.sessions.remove(device);
            if let Some(sink) = hub.sink.clone() {
                sink.cancel(id);
            }
        }
    }

    /// `voice_confirm`: only the phone that started the request may answer; anything else is ignored.
    pub fn confirm(&self, device: &str, id: &str, yes: bool, ask: Option<&str>) {
        let hub = self.inner.lock().unwrap();
        if hub.owner.as_ref().is_some_and(|o| o.0 == device && o.1 == id) {
            if let Some(sink) = hub.sink.clone() {
                sink.confirm(id, yes, ask);
            }
        }
    }

    /// The page a phone shows now. Another phone that turns pages while one is recording does not take the lead.
    pub fn page_shown(&self, device: &str, page_id: &str) {
        let hub = self.inner.lock().unwrap();
        let mut pages = self.pages.lock().unwrap();
        pages.shown.insert(device.to_string(), page_id.to_string());
        if hub.sessions.is_empty() || hub.sessions.contains_key(device) {
            pages.latest = Some(device.to_string());
        }
    }

    /// The page of the phone that spoke or turned a page last (`None`: no phone has said one).
    pub fn shown_page(&self) -> Option<String> {
        let pages = self.pages.lock().unwrap();
        pages.latest.as_ref().and_then(|d| pages.shown.get(d)).cloned()
    }

    /// The phone went away: its recording is cancelled.
    pub fn device_gone(&self, device: &str) {
        let mut hub = self.inner.lock().unwrap();
        if let Some(s) = hub.sessions.remove(device) {
            note(&s.id, &format!("the phone went away: {}", s.sound()));
            if let Some(sink) = hub.sink.clone() {
                sink.cancel(&s.id);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[derive(Default)]
    struct Rec {
        log: Mutex<Vec<String>>,
        busy: Mutex<bool>,
        audio: Mutex<usize>,
        /// The PC has ended the recording by itself.
        over: Mutex<bool>,
    }

    impl PhoneSink for Rec {
        fn start(&self, id: &str) -> Result<(), VoiceError> {
            if *self.busy.lock().unwrap() {
                return Err(VoiceError::Busy);
            }
            self.log.lock().unwrap().push(format!("start {id}"));
            Ok(())
        }
        fn audio(&self, pcm: &[u8]) {
            *self.audio.lock().unwrap() += pcm.len();
        }
        fn end(&self, id: &str) {
            self.log.lock().unwrap().push(format!("end {id}"));
        }
        fn cancel(&self, id: &str) {
            self.log.lock().unwrap().push(format!("cancel {id}"));
        }
        fn confirm(&self, id: &str, yes: bool, _: Option<&str>) {
            self.log.lock().unwrap().push(format!("confirm {id} {yes}"));
        }
        fn recording(&self, _: &str) -> bool {
            !*self.over.lock().unwrap()
        }
    }

    const ID: &str = "00112233aabbccdd";

    fn hub() -> (VoiceHub, Arc<Rec>) {
        let (h, r) = (VoiceHub::new(), Arc::new(Rec::default()));
        h.set_sink(Some(r.clone()));
        (h, r)
    }

    fn chunk_data(n: usize) -> String {
        STANDARD.encode(vec![1u8; n])
    }

    /// 0.81.0: twenty requests in a row, each ended by the PC without a word to the hub: the twentieth is taken like the
    /// first, and the hub keeps one recording.
    #[test]
    fn twenty_requests_ended_by_the_pc_leave_nothing_behind() {
        let (h, r) = hub();
        for n in 0..20u32 {
            let id = format!("{n:016x}");
            assert_eq!(h.start("d1", &id), Ok(()), "request {n}");
            *r.over.lock().unwrap() = false;
            assert_eq!(h.start("d1", &id), Err(VoiceError::Busy), "a live recording is not replaced");
            h.chunk("d1", &id, 0, &chunk_data(1600), Instant::now()).unwrap();
            *r.over.lock().unwrap() = true;
            assert_eq!(h.inner.lock().unwrap().sessions.len(), 1);
        }
    }

    #[test]
    fn without_a_pipeline_voice_is_off() {
        let h = VoiceHub::new();
        assert_eq!(h.start("d1", ID), Err(VoiceError::Off));
        assert_eq!(VoiceError::Off.code(), ErrorCode::NotFound);
    }

    #[test]
    fn the_page_of_the_phone_that_spoke_or_turned_last_is_the_current_one() {
        let (h, _) = hub();
        assert_eq!(h.shown_page(), None);
        h.page_shown("d1", "home");
        h.page_shown("d2", "media");
        assert_eq!(h.shown_page().as_deref(), Some("media"));
        // The first phone speaks: its page counts, and the other one turning meanwhile does not.
        h.start("d1", ID).unwrap();
        h.page_shown("d2", "games");
        assert_eq!(h.shown_page().as_deref(), Some("home"));
        h.end("d1", ID);
        h.page_shown("d2", "games");
        assert_eq!(h.shown_page().as_deref(), Some("games"));
        // A phone that never said its page changes nothing by speaking.
        h.start("d3", "ffffffffffffffff").unwrap();
        assert_eq!(h.shown_page().as_deref(), Some("games"));
        h.set_sink(None);
        assert_eq!(h.shown_page().as_deref(), Some("games"), "turning voice off keeps the pages");
    }

    /// T32.H.3: the pipeline asks for the page of the phone from inside every call the hub makes into it.
    #[test]
    fn a_pipeline_that_asks_for_the_page_does_not_block_the_hub() {
        struct Asks(VoiceHub);
        impl PhoneSink for Asks {
            fn start(&self, _: &str) -> Result<(), VoiceError> {
                self.0.shown_page();
                Ok(())
            }
            fn audio(&self, _: &[u8]) {
                self.0.shown_page();
            }
            fn end(&self, _: &str) {
                self.0.shown_page();
            }
            fn cancel(&self, _: &str) {
                self.0.shown_page();
            }
            fn recording(&self, _: &str) -> bool {
                self.0.shown_page();
                true
            }
            fn confirm(&self, _: &str, _: bool, _: Option<&str>) {
                self.0.shown_page();
            }
        }
        let (done, wait) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let h = VoiceHub::new();
            h.set_sink(Some(Arc::new(Asks(h.clone()))));
            h.page_shown("d1", "home");
            h.start("d1", ID).unwrap();
            h.chunk("d1", ID, 0, &chunk_data(3200), Instant::now()).unwrap();
            h.end("d1", ID);
            h.confirm("d1", ID, true, None);
            h.cancel("d1", ID);
            h.start("d1", ID).unwrap();
            h.device_gone("d1");
            h.set_sink(None);
            done.send(()).unwrap();
        });
        assert_eq!(wait.recv_timeout(Duration::from_secs(5)), Ok(()), "a call into the pipeline never returned");
    }

    #[test]
    fn ids_must_be_16_hex_characters() {
        let (h, _) = hub();
        for bad in ["", "abc", "00112233AABBCCDD", "00112233aabbccd", "00112233aabbccddee", "zz112233aabbccdd"] {
            assert_eq!(h.start("d1", bad), Err(VoiceError::BadId), "{bad:?}");
        }
        assert_eq!(VoiceError::BadId.code(), ErrorCode::BadMessage);
        assert_eq!(h.start("d1", ID), Ok(()));
    }

    #[test]
    fn a_second_recording_of_the_same_phone_is_refused() {
        let (h, r) = hub();
        h.start("d1", ID).unwrap();
        assert_eq!(h.start("d1", "ffffffffffffffff"), Err(VoiceError::Busy));
        assert_eq!(VoiceError::Busy.code(), ErrorCode::RateLimited);
        // Another phone is refused by the pipeline while it is busy.
        *r.busy.lock().unwrap() = true;
        assert_eq!(h.start("d2", "ffffffffffffffff"), Err(VoiceError::Busy));
    }

    #[test]
    fn chunks_count_from_zero_and_a_gap_cancels_the_recording() {
        let (h, r) = hub();
        let t = Instant::now();
        h.start("d1", ID).unwrap();
        assert_eq!(h.chunk("d1", ID, 0, &chunk_data(3200), t), Ok(()));
        assert_eq!(h.chunk("d1", ID, 1, &chunk_data(3200), t), Ok(()));
        assert_eq!(*r.audio.lock().unwrap(), 6400);
        assert_eq!(h.chunk("d1", ID, 3, &chunk_data(3200), t), Err(VoiceError::BadChunk("a chunk is missing")));
        assert!(r.log.lock().unwrap().contains(&format!("cancel {ID}")));
        // The recording is gone: the next chunk has nothing to join.
        assert!(matches!(h.chunk("d1", ID, 2, &chunk_data(3200), t), Err(VoiceError::BadChunk(_))));
        // A repeated seq is a gap too.
        h.start("d1", ID).unwrap();
        h.chunk("d1", ID, 0, &chunk_data(320), t).unwrap();
        assert!(h.chunk("d1", ID, 0, &chunk_data(320), t).is_err());
    }

    #[test]
    fn bad_chunks_are_refused_without_ending_the_recording() {
        let (h, r) = hub();
        let t = Instant::now();
        h.start("d1", ID).unwrap();
        for bad in [chunk_data(3202), chunk_data(3), chunk_data(0), "not base64!!".to_string(), "A".repeat(10_000)] {
            let e = h.chunk("d1", ID, 0, &bad, t).unwrap_err();
            assert_eq!(e.code(), ErrorCode::BadMessage, "{bad:.20}");
        }
        assert!(h.chunk("d1", "ffffffffffffffff", 0, &chunk_data(320), t).is_err(), "another id");
        assert!(h.chunk("d2", ID, 0, &chunk_data(320), t).is_err(), "another device");
        assert_eq!(h.chunk("d1", ID, 0, &chunk_data(320), t), Ok(()), "the recording survived");
        assert_eq!(*r.audio.lock().unwrap(), 320);
    }

    #[test]
    fn a_burst_after_a_pause_passes_and_the_bucket_holds_sixty() {
        let (h, _) = hub();
        let t = Instant::now();
        h.start("d1", ID).unwrap();
        // T35.5: the PC was busy for a while and 40 chunks arrive at once.
        for seq in 0..40 {
            h.chunk("d1", ID, seq, &chunk_data(320), t + Duration::from_secs(4)).unwrap();
        }
        for seq in 40..60 {
            h.chunk("d1", ID, seq, &chunk_data(320), t + Duration::from_secs(4)).unwrap();
        }
        assert_eq!(h.chunk("d1", ID, 60, &chunk_data(320), t + Duration::from_secs(4)), Err(VoiceError::TooFast));
        // 15 a second come back, and a new recording does not refill the bucket.
        h.end("d1", ID);
        h.start("d1", ID).unwrap();
        for seq in 0..15 {
            h.chunk("d1", ID, seq, &chunk_data(320), t + Duration::from_secs(5)).unwrap();
        }
        assert_eq!(h.chunk("d1", ID, 15, &chunk_data(320), t + Duration::from_secs(5)), Err(VoiceError::TooFast));
        // Another phone has its own.
        h.device_gone("d1");
        h.start("d2", ID).unwrap();
        assert_eq!(h.chunk("d2", ID, 0, &chunk_data(320), t + Duration::from_secs(5)), Ok(()));
    }

    #[test]
    fn thirty_seconds_at_twenty_chunks_a_second_are_refused() {
        let (h, _) = hub();
        let t = Instant::now();
        h.start("d1", ID).unwrap();
        let refused = (0..600u64).find_map(|seq| h.chunk("d1", ID, seq, &chunk_data(320), t + Duration::from_millis(50 * seq)).err().map(|e| (seq, e)));
        let (seq, e) = refused.expect("20 chunks a second are too many");
        assert_eq!(e.message(), "too many voice chunks");
        assert!((200..300).contains(&seq), "the burst of 60 lasts about 12 s: {seq}");
    }

    #[test]
    fn a_recording_over_30_seconds_is_cut_and_ended() {
        let (h, r) = hub();
        let t = Instant::now();
        h.start("d1", ID).unwrap();
        let per_chunk = 3200usize;
        let chunks = MAX_RECORDING_BYTES / per_chunk; // 300
        for seq in 0..chunks as u64 - 1 {
            h.chunk("d1", ID, seq, &chunk_data(per_chunk), t + Duration::from_millis(100 * seq)).unwrap();
        }
        assert!(!r.log.lock().unwrap().iter().any(|l| l.starts_with("end")));
        // The 300th chunk reaches 30 s exactly; one more second is cut off and the recording ends.
        h.chunk("d1", ID, chunks as u64 - 1, &chunk_data(per_chunk), t + Duration::from_millis(100 * chunks as u64)).unwrap();
        assert_eq!(*r.audio.lock().unwrap(), MAX_RECORDING_BYTES);
        assert!(r.log.lock().unwrap().contains(&format!("end {ID}")));
        assert!(h.chunk("d1", ID, chunks as u64, &chunk_data(per_chunk), t + Duration::from_secs(40)).is_err(), "nothing is accepted after the end");
        // A single oversized tail is truncated to the limit.
        h.start("d1", ID).unwrap();
        for seq in 0..299u64 {
            h.chunk("d1", ID, seq, &chunk_data(per_chunk), t + Duration::from_secs(50 + seq / 10)).unwrap();
        }
        let before = *r.audio.lock().unwrap();
        h.chunk("d1", ID, 299, &chunk_data(per_chunk), t + Duration::from_secs(90)).unwrap();
        assert_eq!(*r.audio.lock().unwrap() - before, per_chunk);
    }

    /// One message of the phone: `samples` of a square wave of this RMS (90 ms, as the phone sends them).
    fn sound(rms: f32) -> String {
        let v = (rms * 32768.0) as i16;
        STANDARD.encode((0..1440).flat_map(|i| (if i % 2 == 0 { v } else { -v }).to_le_bytes()).collect::<Vec<u8>>())
    }

    /// T36.2: a pause of 3 s does not end a recording whose button is held; without the hold 1.2 s of silence end it.
    #[test]
    fn silence_ends_a_recording_only_when_the_button_is_not_held() {
        for hold in [true, false] {
            let (h, r) = hub();
            let t = Instant::now();
            h.start_with("d1", ID, hold).unwrap();
            let (mut seq, mut ended_at) = (0u64, None);
            // 0.36 s of noise, a phrase of 2 s, a pause of 3 s, then more words: messages of 90 ms.
            let parts = [(0.01f32, 4u64), (0.1, 22), (0.01, 34), (0.1, 11)];
            for (rms, n) in parts {
                for _ in 0..n {
                    h.chunk("d1", ID, seq, &sound(rms), t + Duration::from_millis(90 * seq)).unwrap();
                    seq += 1;
                    if ended_at.is_none() && r.log.lock().unwrap().contains(&format!("end {ID}")) {
                        ended_at = Some(seq);
                    }
                }
            }
            if hold {
                assert_eq!(ended_at, None, "held: only the release ends it");
                h.end("d1", ID);
                assert!(r.log.lock().unwrap().contains(&format!("end {ID}")));
                assert_eq!(*r.audio.lock().unwrap(), seq as usize * 2880);
            } else {
                // 1.2 s after the last word: 26 messages of noise and speech, then about 14 of silence.
                let at = ended_at.expect("silence ends it");
                assert!((38..=42).contains(&at), "{at}");
            }
        }
    }

    #[test]
    fn the_pc_ends_a_phone_recording_by_silence_and_drops_what_is_still_on_its_way() {
        let (h, r) = hub();
        let t = Instant::now();
        h.start("d1", ID).unwrap();
        // 0.36 s of noise of -40 dB, a phrase of about 2 s, then noise again: messages of 90 ms.
        let mut seq = 0u64;
        let mut say = |h: &VoiceHub, rms: f32| {
            let out = h.chunk("d1", ID, seq, &sound(rms), t + Duration::from_millis(90 * seq));
            seq += 1;
            out
        };
        for rms in std::iter::repeat_n(0.01, 4).chain(std::iter::repeat_n(0.2, 22)) {
            say(&h, rms).unwrap();
        }
        let ended = |r: &Rec| r.log.lock().unwrap().iter().filter(|l| l.starts_with("end")).count();
        let mut messages = 26;
        while ended(&r) == 0 && messages < 100 {
            say(&h, 0.01).unwrap();
            messages += 1;
        }
        assert!(messages * 90 <= 3600, "ended after {} ms", messages * 90);
        // The phone has not heard of it yet: its sound and its voice_end change nothing and are no error.
        let heard = *r.audio.lock().unwrap();
        assert_eq!(say(&h, 0.2), Ok(()));
        h.end("d1", ID);
        assert_eq!((ended(&r), *r.audio.lock().unwrap()), (1, heard));
        // The request lives on: the phone that spoke may still cancel it.
        h.cancel("d1", ID);
        assert_eq!(r.log.lock().unwrap().last().unwrap(), &format!("cancel {ID}"));
        // A new recording forgets the old one.
        h.start("d1", "ffffffffffffffff").unwrap();
        assert!(say(&h, 0.2).is_err());
    }

    #[test]
    fn end_cancel_and_confirm_reach_the_pipeline_only_from_their_owner() {
        let (h, r) = hub();
        h.start("d1", ID).unwrap();
        h.confirm("d2", ID, true, None); // another phone
        h.confirm("d1", "ffffffffffffffff", true, None); // another request
        assert!(!r.log.lock().unwrap().iter().any(|l| l.starts_with("confirm")));
        h.end("d1", ID);
        h.end("d1", ID); // a repeated end is ignored
        h.confirm("d1", ID, false, None); // the recording has ended, the request lives on
        let log = r.log.lock().unwrap().clone();
        assert_eq!(log, [format!("start {ID}"), format!("end {ID}"), format!("confirm {ID} false")]);
        h.cancel("d2", ID);
        assert_eq!(r.log.lock().unwrap().len(), 3);
        h.cancel("d1", ID);
        assert_eq!(r.log.lock().unwrap().last().unwrap(), &format!("cancel {ID}"));
    }

    #[test]
    fn a_disconnected_phone_cancels_its_recording_and_turning_voice_off_forgets_everything() {
        let (h, r) = hub();
        h.start("d1", ID).unwrap();
        h.device_gone("d1");
        assert_eq!(r.log.lock().unwrap().last().unwrap(), &format!("cancel {ID}"));
        h.start("d1", ID).unwrap();
        h.set_sink(None);
        assert_eq!(h.start("d1", ID), Err(VoiceError::Off));
        h.set_sink(Some(r.clone()));
        assert_eq!(h.start("d1", ID), Ok(()), "the old recording was forgotten");
    }
}
