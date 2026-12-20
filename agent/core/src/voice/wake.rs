//! T32.1: the wake word "Aisana". This file is the policy: the settings (off by default), the sensitivity, the keywords, when
//! the microphone may listen, the energy gate in front of the model and the lines the worker prints. The model itself runs
//! in a process of its own (`wake_engine`). Audio is never written anywhere (a test copy may keep misses, `Misses`): the worker keeps the last 1.5 s in memory (`PreRoll`) and hands them to the agent with the `wake` line.

use std::collections::VecDeque;

use base64::Engine as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::ai::download::ManifestEntry;

/// The files of `shared/ai/manifest.json` the wake word needs: the runtime archive first, then the model.
pub const IDS: [&str; 5] = ["wake-runtime", "wake-encoder", "wake-decoder", "wake-joiner", "wake-tokens"];
/// The names of the model files on disk, in the order of `IDS[1..]`.
pub const MODEL_FILES: [&str; 4] = ["encoder.onnx", "decoder.onnx", "joiner.onnx", "tokens.txt"];
/// Written next to the unpacked runtime: the folder is complete.
pub const RUNTIME_DONE: &str = ".done";
/// A detection this soon after the last one is the same word.
pub const COOLDOWN: Duration = Duration::from_millis(2500);
/// "Say Aisana" in the settings: detections are only counted for this long.
pub const TEST_FOR: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sensitivity {
    Low,
    #[default]
    Medium,
    High,
}

impl Sensitivity {
    /// The spellings of the word in the pieces of the model ("айсана", "айсона", "эйсана"), each with the bonus of the
    /// search and the threshold it must reach (larger is more careful). Measured on synthetic speech (T45.3, BLOCKERS).
    /// T70.12: said in one breath with the command the "й" is lost and the model hears "асана"; its small bonus keeps
    /// ordinary speech from reaching it, look-alike words ("а сама", "Асан") still do.
    pub fn spellings(self) -> &'static [(&'static str, f32, f32)] {
        match self {
            Sensitivity::Low => &[("▁а й са на", 2.0, 0.20), ("▁а й со на", 2.0, 0.20), ("▁э й са на", 2.0, 0.20)],
            // The one without "й" is the weak form ("weak" below).
            Sensitivity::Medium => &[("▁а й са на", 2.0, 0.12), ("▁а й со на", 2.0, 0.12), ("▁э й са на", 2.0, 0.12), ("▁а са на", 1.0, 0.12)],
            Sensitivity::High => &[("▁а й са на", 3.0, 0.08), ("▁а й со на", 3.0, 0.08), ("▁э й са на", 3.0, 0.08), ("▁а са на", 1.5, 0.08)],
        }
    }

    /// How many guesses the search keeps: more of them hear the word more often, also when nobody said it.
    pub fn active_paths(self) -> i32 {
        match self {
            Sensitivity::High => 8,
            Sensitivity::Low | Sensitivity::Medium => 4,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Sensitivity::Low => "low",
            Sensitivity::Medium => "medium",
            Sensitivity::High => "high",
        }
    }

    pub fn parse(s: &str) -> Option<Sensitivity> {
        [Sensitivity::Low, Sensitivity::Medium, Sensitivity::High].into_iter().find(|x| x.name() == s)
    }
}

/// `wake.json` of the configuration folder.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WakeSettings {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub sensitivity: Sensitivity,
}

impl WakeSettings {
    pub fn load(dir: &Path) -> WakeSettings {
        let path = dir.join("wake.json");
        let Ok(text) = std::fs::read_to_string(&path) else { return WakeSettings::default() };
        serde_json::from_str(&text).unwrap_or_else(|e| {
            tracing::warn!("wake.json is damaged, the wake word stays off: {e}");
            WakeSettings::default()
        })
    }

    pub fn save(&self, dir: &Path) -> Result<(), String> {
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(dir.join("wake.json"), text).map_err(|e| format!("cannot save the wake word settings: {e}"))
    }
}

/// T34.2: the words that end a reading, "stop" (as a Russian and as an English voice says it) and "enough". They act only
/// while Aisana speaks, the same at every level.
const STOP_SPELLINGS: [(&str, f32, f32); 4] = [("▁сто п", 2.0, 0.15), ("▁с то п", 2.0, 0.15), ("▁с т о п", 2.0, 0.15), ("▁с та п", 2.0, 0.15)];
const ENOUGH_SPELLINGS: [(&str, f32, f32); 2] = [("▁х ва ти т", 2.0, 0.15), ("▁х ва т и т", 2.0, 0.15)];

/// T70.12: what is left of the name when its "й" is lost; ordinary speech reaches it too, so it acts silently.
const WEAK_PIECES: &str = "▁а са на";

/// The keywords in the form of the spotter: the pieces of the model (its SentencePiece vocabulary), then the score, the
/// threshold and the name. The word is "Aisana" alone: nothing in the interface asks for a greeting before it (T34.5).
pub fn keywords(s: Sensitivity) -> String {
    keywords_tuned(s, None)
}

/// M47 (T47.2): `keywords` with the threshold the training of the voice found for the first spelling of "Aisana"; the
/// other spellings keep their distance to it (a riskier spelling stays stricter).
pub fn keywords_tuned(s: Sensitivity, threshold: Option<f32>) -> String {
    let lines = |words: &[(&str, f32, f32)], name: &str| -> String {
        words.iter().enumerate().map(|(i, (pieces, score, threshold))| format!("{pieces} :{score:.2} #{threshold:.2} @{}{i}\n", if *pieces == WEAK_PIECES { "weak" } else { name })).collect()
    };
    let spellings: Vec<(&str, f32, f32)> = match threshold {
        Some(t) => {
            let first = s.spellings()[0].2;
            s.spellings().iter().map(|(p, score, own)| (*p, *score, (t * own / first).clamp(0.04, 0.6))).collect()
        }
        None => s.spellings().to_vec(),
    };
    lines(&spellings, "name") + &lines(&STOP_SPELLINGS, "stop") + &lines(&ENOUGH_SPELLINGS, "enough")
}

/// Which word the model heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keyword {
    /// "Aisana".
    Name,
    /// T70.12: a weak form of it ("asana").
    WeakName,
    /// "Stop".
    Stop,
    /// "Enough".
    Enough,
}

impl Keyword {
    /// By the name of the keyword line (`@name0`, `@stop3`, `@enough1`).
    pub fn of(name: &str) -> Keyword {
        if name.starts_with("weak") {
            Keyword::WeakName
        } else if name.starts_with("stop") {
            Keyword::Stop
        } else if name.starts_with("enough") {
            Keyword::Enough
        } else {
            Keyword::Name
        }
    }

    /// The line of the worker for this word.
    pub fn line(self) -> &'static str {
        match self {
            Keyword::Name => "wake",
            Keyword::WeakName => "weak",
            Keyword::Stop => "stop",
            Keyword::Enough => "enough",
        }
    }

    /// Whether this is the name, in a strong or a weak form.
    pub fn is_name(self) -> bool {
        matches!(self, Keyword::Name | Keyword::WeakName)
    }

    /// T35.2: how a text contains what the spotter takes for this word, in lower case.
    pub fn written(self) -> &'static [&'static str] {
        match self {
            Keyword::Name | Keyword::WeakName => &["aisana", "isana", "asana", "асана", "айсана", "айсаны", "айсане", "айсану", "айсаной", "ай сана", "アイサナ", "艾萨娜", "آيسانا", "आइसाना"],
            Keyword::Stop => &["стоп", "stop"],
            Keyword::Enough => &["хватит"],
        }
    }
}

/// Where the files of the wake word are inside the folder of the AI package.
#[derive(Debug, Clone, PartialEq)]
pub struct Files {
    pub archive: PathBuf,
    pub runtime: PathBuf,
    pub model: PathBuf,
}

impl Files {
    /// The paths for the entries of the manifest; `None` if the manifest has no complete set.
    pub fn of(root: &Path, manifest: &[ManifestEntry]) -> Option<Files> {
        let short = |id: &str| manifest.iter().find(|e| e.id == id).map(|e| e.sha256[..8.min(e.sha256.len())].to_ascii_lowercase());
        for id in IDS {
            short(id)?;
        }
        let wake = root.join("wake");
        let runtime = short(IDS[0])?;
        Some(Files { archive: wake.join(format!("runtime-{runtime}.tar.bz2")), runtime: wake.join(format!("runtime-{runtime}")), model: wake.join(format!("model-{}", short(IDS[1])?)) })
    }

    pub fn installed(&self) -> bool {
        self.runtime.join(RUNTIME_DONE).is_file() && MODEL_FILES.iter().all(|f| self.model.join(f).is_file())
    }

    /// The library inside the unpacked archive (`<name of the release>/lib/`).
    pub fn library(&self) -> Option<PathBuf> {
        let name = "sherpa-onnx-c-api.dll";
        let mut folders = vec![self.runtime.clone()];
        folders.extend(std::fs::read_dir(&self.runtime).ok()?.flatten().map(|e| e.path()));
        folders.iter().flat_map(|f| [f.join(name), f.join("lib").join(name)]).find(|p| p.is_file())
    }
}

/// What decides whether the microphone listens now.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Conditions {
    pub enabled: bool,
    /// Voice control is on: there is something the word can start.
    pub voice_on: bool,
    pub installed: bool,
    pub recording_note: bool,
    pub fullscreen: bool,
    pub checking: bool,
    /// Aisana reads something aloud: "stop" ends it (T34.2), also when the wake word is off.
    pub speaking: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum WakeState {
    Off,
    Downloading,
    Starting,
    Listening,
    Paused,
    Error,
}

/// The state without the worker: `Starting` means "the worker should run".
pub fn wanted(c: Conditions) -> WakeState {
    if c.speaking && c.installed && !c.checking {
        WakeState::Starting
    } else if !c.enabled || !c.voice_on || !c.installed {
        WakeState::Off
    } else if c.recording_note || c.fullscreen || c.checking {
        WakeState::Paused
    } else {
        WakeState::Starting
    }
}

/// Two detections close together are one.
#[derive(Debug, Default)]
pub struct Cooldown(Option<Instant>);

impl Cooldown {
    pub fn accept(&mut self, now: Instant) -> bool {
        if self.0.is_some_and(|last| now.saturating_duration_since(last) < COOLDOWN) {
            return false;
        }
        self.0 = Some(now);
        true
    }
}

/// How often the worker tells what it hears, and the agent writes it to `voice.log` (T34.1).
pub const REPORT_EVERY: Duration = Duration::from_secs(5);

/// What the worker heard since the last report: numbers only, never sound or text. The library gives no score of the
/// keyword, so `hits` is all that is known of the model's answer.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Meter {
    /// Chunks of 100 ms that came from the microphone.
    pub chunks: u32,
    /// The loudest of them.
    pub peak: f32,
    /// How many were digital silence.
    pub silent: u32,
    /// How many went through the gate to the model.
    pub model: u32,
    pub hits: u32,
}

impl Meter {
    pub fn chunk(&mut self, rms: f32) {
        self.chunks += 1;
        self.peak = self.peak.max(rms);
        self.silent += u32::from(rms < super::mic::DIGITAL_SILENCE);
    }

    /// No sound at all: nothing came, or only zeros.
    pub fn no_signal(&self) -> bool {
        self.silent >= self.chunks
    }

    pub fn line(&self) -> String {
        format!("level {} {:.4} {} {} {}", self.chunks, self.peak, self.silent, self.model, self.hits)
    }

    fn parse(text: &str) -> Option<Meter> {
        let mut parts = text.split(' ');
        let meter = Meter {
            chunks: parts.next()?.parse().ok()?,
            peak: parts.next()?.parse().ok()?,
            silent: parts.next()?.parse().ok()?,
            model: parts.next()?.parse().ok()?,
            hits: parts.next()?.parse().ok()?,
        };
        parts.next().is_none().then_some(meter)
    }
}

/// A failure of the microphone passes (a headset that was switched off comes back), so the worker is tried again.
pub fn microphone_trouble(reason: &str) -> bool {
    reason.starts_with("Microphone") || reason.starts_with("No microphone")
}

/// One line of the worker's standard output.
#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    Ready,
    /// T48.3b: with the sound just before the detection (PCM16 16 kHz mono); empty if the line carried none.
    Wake(Vec<u8>),
    /// T70.12: the same for a weak form of the name.
    Weak(Vec<u8>),
    /// T70.10: the sound that goes on after a detection, chunk by chunk.
    Audio(Vec<u8>),
    Stop,
    Enough,
    Level(Meter),
    Failed(String),
}

pub fn parse_line(line: &str) -> Option<Line> {
    match line.trim() {
        "ready" => Some(Line::Ready),
        "wake" => Some(Line::Wake(Vec::new())),
        "stop" => Some(Line::Stop),
        "enough" => Some(Line::Enough),
        other if other.starts_with("audio ") => {
            let sound = base64::engine::general_purpose::STANDARD.decode(&other[6..]).ok()?;
            (sound.len() <= 6400 && sound.len() % 2 == 0).then_some(Line::Audio(sound))
        }
        other if other.starts_with("wake ") || other.starts_with("weak ") => {
            let sound = base64::engine::general_purpose::STANDARD.decode(&other[5..]).ok()?;
            let line = if other.starts_with("weak") { Line::Weak } else { Line::Wake };
            (sound.len() <= PreRoll::CHUNKS * 3200 && sound.len() % 2 == 0).then(|| line(sound))
        }
        other => match other.strip_prefix("level ") {
            Some(numbers) => Meter::parse(numbers).map(Line::Level),
            None => other.strip_prefix("error ").map(|e| Line::Failed(e.to_string())),
        },
    }
}

/// T70.10: after the name the worker keeps sending the sound for this many chunks of 100 ms (a command is at most 20 s),
/// so that the command is recorded from the same stream and no word after the name is lost.
pub const STREAM_CHUNKS: u32 = 250;

/// T70.10: one chunk of that stream as a line of the worker.
pub fn audio_line(chunk: &[i16]) -> String {
    let bytes: Vec<u8> = chunk.iter().flat_map(|s| s.to_le_bytes()).collect();
    format!("audio {}", base64::engine::general_purpose::STANDARD.encode(bytes))
}

/// T48.3b: the last 1.5 s of the microphone, in memory only, so that the agent can check the name by its text.
#[derive(Debug, Default)]
pub struct PreRoll(VecDeque<Vec<i16>>);

impl PreRoll {
    /// Chunks of 100 ms.
    pub const CHUNKS: usize = 15;

    pub fn push(&mut self, chunk: &[i16]) {
        self.0.push_back(chunk.to_vec());
        while self.0.len() > Self::CHUNKS {
            self.0.pop_front();
        }
    }

    /// The line `wake` (or `weak`) with the sound.
    pub fn line(&self, word: Keyword) -> String {
        let bytes: Vec<u8> = self.0.iter().flatten().flat_map(|s| s.to_le_bytes()).collect();
        format!("{} {}", word.line(), base64::engine::general_purpose::STANDARD.encode(bytes))
    }
}

/// T70.12: the stretch of sound a test copy keeps of a miss, in chunks of 100 ms.
pub const MISS_CHUNKS: usize = 50;

/// T70.12: a test copy (`AISANA_CONFIG_DIR`) with `AISANA_WAKE_MISSES=1` keeps the last 5 s of every stretch of speech
/// in which the name was not found, so that a miss can be heard again. The installed copy never keeps any.
#[derive(Debug)]
pub struct Misses {
    folder: PathBuf,
    ring: VecDeque<Vec<i16>>,
    /// Chunks of the stretch that runs, and whether the name was found in it.
    open: usize,
    found: bool,
}

impl Misses {
    pub fn from_env() -> Option<Misses> {
        Misses::of(std::env::var_os("AISANA_WAKE_MISSES"), std::env::var_os("AISANA_CONFIG_DIR"))
    }

    fn of(flag: Option<std::ffi::OsString>, config: Option<std::ffi::OsString>) -> Option<Misses> {
        let config = config.filter(|d| !d.is_empty())?;
        (flag? == "1").then(|| Misses { folder: PathBuf::from(config).join("wake-misses"), ring: VecDeque::new(), open: 0, found: false })
    }

    pub fn heard(&mut self, chunk: &[i16]) {
        self.ring.push_back(chunk.to_vec());
        while self.ring.len() > MISS_CHUNKS {
            self.ring.pop_front();
        }
    }

    /// The model had `chunks` more of them; `found` = the name was in them. Music keeps the gate open for minutes, so
    /// a stretch also ends after 5 s.
    pub fn fed(&mut self, chunks: usize, found: bool) -> Option<PathBuf> {
        self.open += chunks;
        self.found |= found;
        if self.open >= MISS_CHUNKS {
            self.close()
        } else {
            None
        }
    }

    /// The stretch is over; the file that was written, if the name was not in it.
    pub fn close(&mut self) -> Option<PathBuf> {
        let (open, found) = (std::mem::take(&mut self.open), std::mem::take(&mut self.found));
        if open == 0 || found {
            return None;
        }
        let samples: Vec<i16> = self.ring.iter().flatten().copied().collect();
        std::fs::create_dir_all(&self.folder).ok()?;
        let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        let path = self.folder.join(format!("miss-{at}.wav"));
        std::fs::write(&path, super::audio::encode_wav_pcm16(&samples, 16_000)).ok()?;
        Some(path)
    }
}

/// T70.12b: how many phrases with the name a test copy keeps.
const KEPT_PHRASES: usize = 20;

/// T70.12b: a test copy with `AISANA_WAKE_MISSES=1` also keeps the sound of the last phrases in which the name was heard.
pub fn keep_phrase(pcm: &[u8]) {
    if let Some(misses) = Misses::from_env() {
        keep_phrase_in(&misses.folder.with_file_name("wake-phrases"), pcm);
    }
}

fn keep_phrase_in(folder: &Path, pcm: &[u8]) {
    if std::fs::create_dir_all(folder).is_err() {
        return;
    }
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let samples: Vec<i16> = pcm.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)).collect();
    let _ = std::fs::write(folder.join(format!("phrase-{at}.wav")), super::audio::encode_wav_pcm16(&samples, 16_000));
    let mut kept: Vec<PathBuf> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "wav")).collect();
    kept.sort();
    for old in kept.iter().take(kept.len().saturating_sub(KEPT_PHRASES)) {
        let _ = std::fs::remove_file(old);
    }
}

/// The level under which nothing is speech, whatever the room sounds like.
pub const GATE_MIN: f32 = 0.006;
/// Chunks (100 ms) kept before the gate opens, so that the start of the word is not lost.
pub const PREROLL: usize = 3;
/// Quiet chunks after which the gate closes.
pub const HANGOVER: u32 = 15;

/// What to do with one chunk.
#[derive(Debug, PartialEq)]
pub enum Gated {
    /// Quiet: the model sleeps.
    Skip,
    /// These chunks go to the model (the first time with the pre-roll).
    Feed(Vec<Vec<i16>>),
    /// The sound ended: forget what was heard.
    Close,
}

/// The energy gate: in a quiet room the model does not run at all.
#[derive(Debug, Default)]
pub struct Gate {
    preroll: VecDeque<Vec<i16>>,
    levels: VecDeque<f32>,
    open: bool,
    quiet: u32,
}

impl Gate {
    fn threshold(&self) -> f32 {
        let mut sorted: Vec<f32> = self.levels.iter().copied().collect();
        sorted.sort_by(f32::total_cmp);
        let floor = sorted.get(sorted.len() / 5).copied().unwrap_or(0.0);
        // Constant music raises the floor; the cap keeps speech over it audible to the model.
        (floor * 2.0).clamp(GATE_MIN, 0.03)
    }

    pub fn feed(&mut self, chunk: Vec<i16>, rms: f32) -> Gated {
        let loud = rms >= self.threshold();
        self.levels.push_back(rms);
        while self.levels.len() > 50 {
            self.levels.pop_front();
        }
        if self.open {
            self.quiet = if loud { 0 } else { self.quiet + 1 };
            if self.quiet >= HANGOVER {
                self.open = false;
                self.quiet = 0;
                return Gated::Close;
            }
            return Gated::Feed(vec![chunk]);
        }
        if loud {
            self.open = true;
            let mut out: Vec<Vec<i16>> = self.preroll.drain(..).collect();
            out.push(chunk);
            return Gated::Feed(out);
        }
        self.preroll.push_back(chunk);
        while self.preroll.len() > PREROLL {
            self.preroll.pop_front();
        }
        Gated::Skip
    }
}

/// The tray icon with a dot of a microphone in the lower right corner (RGBA, row by row).
pub fn dot_icon(rgba: &[u8], width: u32, height: u32) -> Vec<u8> {
    let mut out = rgba.to_vec();
    let r = (width.min(height) as f32 * 0.24).max(2.0);
    let (cx, cy) = (width as f32 - r - 0.5, height as f32 - r - 0.5);
    for y in 0..height {
        for x in 0..width {
            let d = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt();
            let i = ((y * width + x) * 4) as usize;
            if i + 3 >= out.len() {
                continue;
            }
            // A white ring around a red dot reads on a light and on a dark taskbar.
            if d <= r * 0.72 {
                out[i..i + 4].copy_from_slice(&[0xef, 0x44, 0x44, 0xff]);
            } else if d <= r {
                out[i..i + 4].copy_from_slice(&[0xff, 0xff, 0xff, 0xff]);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// T70.12: the weak form has its own line, and a test copy keeps the last 20 phrases.
    #[test]
    fn a_weak_line_and_the_kept_phrases() {
        let mut roll = PreRoll::default();
        roll.push(&[1; 1600]);
        assert!(matches!(parse_line(&roll.line(Keyword::WeakName)), Some(Line::Weak(sound)) if sound.len() == 3200));
        let dir = tempfile::tempdir().unwrap();
        for _ in 0..KEPT_PHRASES + 3 {
            keep_phrase_in(dir.path(), &[0; 3200]);
            std::thread::sleep(Duration::from_millis(3));
        }
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), KEPT_PHRASES);
    }

    /// T70.12: only a test copy with the flag keeps a miss, and only a stretch without the name.
    #[test]
    fn a_test_copy_keeps_the_stretches_without_the_name() {
        let dir = tempfile::tempdir().unwrap();
        let config = || Some(dir.path().as_os_str().to_owned());
        assert!(Misses::of(None, config()).is_none() && Misses::of(Some("1".into()), None).is_none());
        let mut misses = Misses::of(Some("1".into()), config()).unwrap();
        for _ in 0..MISS_CHUNKS + 10 {
            misses.heard(&[5; 1600]);
        }
        assert_eq!(misses.close(), None, "the model had nothing");
        assert_eq!((misses.fed(10, true), misses.close()), (None, None), "the name was found");
        assert_eq!(misses.fed(10, false), None);
        let file = misses.close().expect("a miss");
        assert_eq!(std::fs::metadata(&file).unwrap().len(), 44 + (MISS_CHUNKS * 3200) as u64);
        assert!(misses.fed(MISS_CHUNKS, false).is_some(), "a gate that stays open");
    }

    #[test]
    fn the_wake_word_is_off_until_the_user_turns_it_on() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!WakeSettings::load(dir.path()).enabled);
        let on = WakeSettings { enabled: true, sensitivity: Sensitivity::High };
        on.save(dir.path()).unwrap();
        assert_eq!(WakeSettings::load(dir.path()), on);
        std::fs::write(dir.path().join("wake.json"), "{broken").unwrap();
        assert!(!WakeSettings::load(dir.path()).enabled);
    }

    #[test]
    fn a_setting_saved_by_an_earlier_version_keeps_its_level() {
        let dir = tempfile::tempdir().unwrap();
        // wake.json as 0.70.0 wrote it, and without the level (the default is the middle one).
        std::fs::write(dir.path().join("wake.json"), "{\n  \"enabled\": true,\n  \"sensitivity\": \"low\"\n}").unwrap();
        assert_eq!(WakeSettings::load(dir.path()), WakeSettings { enabled: true, sensitivity: Sensitivity::Low });
        std::fs::write(dir.path().join("wake.json"), "{\"enabled\":true}").unwrap();
        assert_eq!(WakeSettings::load(dir.path()), WakeSettings { enabled: true, sensitivity: Sensitivity::Medium });
    }

    #[test]
    fn a_higher_sensitivity_lowers_the_threshold_of_every_spelling() {
        let (low, high) = (Sensitivity::Low, Sensitivity::High);
        for (a, b) in [(low, Sensitivity::Medium), (Sensitivity::Medium, high)] {
            assert!(a.spellings().iter().zip(b.spellings()).all(|(x, y)| x.2 > y.2), "{}", a.name());
        }
        assert!(low.active_paths() < high.active_paths());
        let lines: Vec<String> = keywords(Sensitivity::Medium).lines().map(str::to_string).collect();
        assert_eq!(lines.len(), 10);
        assert_eq!(lines[3], "▁а са на :1.00 #0.12 @weak3");
        assert_eq!((Keyword::of("weak3"), Keyword::of("name0")), (Keyword::WeakName, Keyword::Name));
        assert_eq!((lines[8].as_str(), Keyword::of("enough0")), ("▁х ва ти т :2.00 #0.15 @enough0", Keyword::Enough));
        assert_eq!(lines[0], "▁а й са на :2.00 #0.12 @name0");
        assert_eq!(lines[4], "▁сто п :2.00 #0.15 @stop0");
        assert_eq!((Keyword::of("name2"), Keyword::of("stop5")), (Keyword::Name, Keyword::Stop));
        assert_eq!(Sensitivity::parse("high"), Some(high));
        assert_eq!(Sensitivity::parse("max"), None);
    }

    #[test]
    fn the_trained_threshold_moves_every_spelling_of_the_name_and_leaves_stop_alone() {
        let lines: Vec<String> = keywords_tuned(Sensitivity::Medium, Some(0.20)).lines().map(str::to_string).collect();
        assert_eq!(lines[0], "▁а й са на :2.00 #0.20 @name0");
        assert_eq!(lines[2], "▁э й са на :2.00 #0.20 @name2");
        assert_eq!(lines[4], "▁сто п :2.00 #0.15 @stop0");
        assert_eq!(keywords_tuned(Sensitivity::High, None), keywords(Sensitivity::High));
    }

    #[test]
    fn the_microphone_listens_only_when_nothing_is_in_the_way() {
        let ok = Conditions { enabled: true, voice_on: true, installed: true, ..Default::default() };
        assert_eq!(wanted(ok), WakeState::Starting);
        for c in [Conditions { enabled: false, ..ok }, Conditions { voice_on: false, ..ok }, Conditions { installed: false, ..ok }] {
            assert_eq!(wanted(c), WakeState::Off);
        }
        for c in [Conditions { recording_note: true, ..ok }, Conditions { fullscreen: true, ..ok }, Conditions { checking: true, ..ok }] {
            assert_eq!(wanted(c), WakeState::Paused);
        }
        // T34.2: while Aisana speaks, "stop" is listened for with the word off and over a full screen; not during the check
        // of the voice, and not without the files.
        let speaking = Conditions { speaking: true, installed: true, ..Default::default() };
        assert_eq!(wanted(speaking), WakeState::Starting);
        assert_eq!(wanted(Conditions { fullscreen: true, ..speaking }), WakeState::Starting);
        assert_eq!(wanted(Conditions { installed: false, ..speaking }), WakeState::Off);
        assert_eq!(wanted(Conditions { checking: true, ..speaking }), WakeState::Off);
    }

    #[test]
    fn the_gate_sleeps_in_silence_and_opens_with_the_start_of_the_word() {
        let mut gate = Gate::default();
        for i in 0..10 {
            assert_eq!(gate.feed(vec![i], 0.001), Gated::Skip);
        }
        assert_eq!(gate.feed(vec![100], 0.05), Gated::Feed(vec![vec![7], vec![8], vec![9], vec![100]]));
        for _ in 0..HANGOVER - 1 {
            assert!(matches!(gate.feed(vec![0], 0.001), Gated::Feed(_)));
        }
        assert_eq!(gate.feed(vec![0], 0.001), Gated::Close);
        assert_eq!(gate.feed(vec![0], 0.001), Gated::Skip);
    }

    #[test]
    fn the_worker_lines_and_the_cooldown() {
        assert_eq!(parse_line("ready\r"), Some(Line::Ready));
        assert_eq!(parse_line("wake"), Some(Line::Wake(Vec::new())));
        let mut roll = PreRoll::default();
        for i in 0..20 {
            roll.push(&[i; 1600]);
        }
        let Some(Line::Wake(sound)) = parse_line(&roll.line(Keyword::Name)) else { panic!("no wake line") };
        assert_eq!((sound.len(), i16::from_le_bytes([sound[0], sound[1]])), (48_000, 5), "the last 1.5 s");
        assert_eq!(parse_line("wake ???"), None);
        assert_eq!(parse_line(&audio_line(&[1, -2])), Some(Line::Audio(vec![1, 0, 254, 255])));
        assert_eq!(parse_line("audio ???"), None);
        assert_eq!(parse_line("stop"), Some(Line::Stop));
        assert_eq!(parse_line("enough"), Some(Line::Enough));
        assert_eq!(parse_line("error no library"), Some(Line::Failed("no library".into())));
        assert_eq!(parse_line("noise"), None);
        let mut meter = Meter::default();
        assert!(meter.no_signal(), "nothing came");
        meter.chunk(0.0);
        assert!(meter.no_signal(), "only zeros");
        meter.chunk(0.0213);
        (meter.model, meter.hits) = (3, 1);
        assert!(!meter.no_signal());
        assert_eq!(meter.line(), "level 2 0.0213 1 3 1");
        assert_eq!(parse_line(&meter.line()), Some(Line::Level(meter)));
        assert_eq!(parse_line("level 2 x 1 3 1"), None);
        assert!(microphone_trouble("Microphone stopped: x") && microphone_trouble("No microphone found") && !microphone_trouble("the wake word model did not load"));
        let (mut c, t) = (Cooldown::default(), Instant::now());
        assert!(c.accept(t));
        assert!(!c.accept(t + Duration::from_secs(1)));
        assert!(c.accept(t + COOLDOWN));
    }

    #[test]
    fn the_real_manifest_has_the_wake_files_under_apache_and_the_voice_package_does_not_take_them() {
        let m = crate::ai::download::parse_manifest(include_str!("../../../../shared/ai/manifest.json")).unwrap();
        for id in IDS {
            let e = m.iter().find(|e| e.id == id).expect(id);
            assert!(e.license == "Apache-2.0" && e.kind == "wake" && e.size > 0, "{id}");
        }
        let plan = crate::ai::service::plan(&m, crate::ai::service::ModelChoice::Standard, false, false);
        assert!(plan.iter().all(|e| e.kind != "wake"));
        let dir = tempfile::tempdir().unwrap();
        let files = Files::of(dir.path(), &m).unwrap();
        assert!(!files.installed());
        assert!(Files::of(dir.path(), &m[..3]).is_none());
    }

    #[test]
    fn the_dot_changes_only_the_lower_right_corner() {
        let icon = dot_icon(&vec![0u8; 32 * 32 * 4], 32, 32);
        assert_eq!(&icon[..4], &[0, 0, 0, 0]);
        let centre = (24 * 32 + 24) * 4;
        assert_eq!(&icon[centre..centre + 4], &[0xef, 0x44, 0x44, 0xff]);
    }
}
