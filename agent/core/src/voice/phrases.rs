//! M51 (DATA_MODEL.md 12.4b): what was heard and what became of it.
//!
//! Two things live here. The list of the last 10 phrases that nothing understood is in memory only (`Recent`). The
//! phrase journal (`voice.keepPhrases`, off by default) is `phrases.jsonl` with the sound of the failures next to it;
//! both stay on this PC and nothing reads them but the user and `tools/voice-phrases-report`.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Sound files kept, and their total size; the oldest go first.
pub const MAX_AUDIO_FILES: usize = 1000;
pub const MAX_AUDIO_BYTES: u64 = 30 * 1024 * 1024;
/// The text file; past it the oldest lines are cut off.
pub const MAX_TEXT_BYTES: u64 = 10 * 1024 * 1024;
/// How many unheard phrases the window shows.
pub const RECENT: usize = 10;
/// The silence kept before and after the speech of a saved phrase.
pub const PAD_MS: usize = 200;
const SAMPLE_RATE: u32 = 16_000;
const CHUNK: usize = 1600;

pub const TEXT_FILE: &str = "phrases.jsonl";
pub const AUDIO_DIR: &str = "audio";

/// How a request ended, as the journal says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Done,
    Failed,
    NotUnderstood,
    Cancelled,
    ConfirmedNo,
    /// T48.3b: the wake word fired, but the text did not start with the name.
    WakeRejected,
}

impl Outcome {
    /// Only these leave a sound behind.
    pub fn is_failure(self) -> bool {
        matches!(self, Outcome::Failed | Outcome::NotUnderstood)
    }
}

/// One line of `phrases.jsonl`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub at: String,
    pub lang: String,
    pub heard: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixed: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intent: Option<String>,
    /// `fast` (the tables), `ai` (the model was asked) or `none` (nothing took the phrase).
    pub path: String,
    pub result: Outcome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taught: Option<String>,
    pub ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio: Option<String>,
}

/// A phrase that nothing understood, as the window lists it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Unheard {
    pub at: String,
    pub lang: String,
    pub heard: String,
}

/// The last `RECENT` phrases that nothing understood (memory only; gone with the agent).
#[derive(Debug, Default)]
pub struct Recent {
    list: Vec<Unheard>,
}

impl Recent {
    pub fn push(&mut self, item: Unheard) {
        self.list.retain(|u| u.at != item.at);
        self.list.insert(0, item);
        self.list.truncate(RECENT);
    }

    pub fn list(&self) -> Vec<Unheard> {
        self.list.clone()
    }

    /// The phrase was taught: it leaves the list. Returns it.
    pub fn take(&mut self, at: &str) -> Option<Unheard> {
        let i = self.list.iter().position(|u| u.at == at)?;
        Some(self.list.remove(i))
    }

    pub fn clear(&mut self) {
        self.list.clear();
    }
}

/// The ending of a request, from the final state (see `Inner::publish`): `key` is the reply key of a fixed phrase.
pub fn outcome_of(failed: bool, key: Option<&str>) -> Outcome {
    match (failed, key) {
        (true, _) => Outcome::Failed,
        (_, Some("voice.reply.didnt_catch" | "voice.reply.didnt_get")) => Outcome::NotUnderstood,
        (_, Some("voice.reply.cancelled" | "voice.reply.wont")) => Outcome::Cancelled,
        (_, Some("voice.reply.say_otherwise")) => Outcome::ConfirmedNo,
        _ => Outcome::Done,
    }
}

/// `%LOCALAPPDATA%\Aisana\voice`; a test copy (`AISANA_CONFIG_DIR`) keeps it inside its own folder.
pub fn dir(config_dir: &Path) -> PathBuf {
    if std::env::var_os("AISANA_CONFIG_DIR").is_some_and(|d| !d.is_empty()) {
        return config_dir.join("voice");
    }
    dirs::data_local_dir().unwrap_or_else(|| PathBuf::from(".")).join("Decka").join("voice")
}

/// The name of a sound file: the time of the phrase without the characters Windows does not allow.
pub fn stem(at: &str) -> String {
    at.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect()
}

// ---- Sound ---------------------------------------------------------------------------------------------------------

fn rms_chunks(samples: &[i16]) -> Vec<f32> {
    samples.chunks(CHUNK).map(|c| (c.iter().map(|s| (*s as f32 / 32768.0).powi(2)).sum::<f32>() / c.len() as f32).sqrt()).collect()
}

/// The speech of a phrase with `PAD_MS` of silence on both sides (the threshold of 12.6a); `None` when nothing was said.
pub fn trim_silence(pcm: &[u8]) -> Option<Vec<u8>> {
    let samples: Vec<i16> = pcm.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)).collect();
    let rms = rms_chunks(&samples);
    let floor = rms.iter().take(3).sum::<f32>() / rms.len().clamp(1, 3) as f32;
    let threshold = super::endpoint::start_threshold(floor);
    let first = rms.iter().position(|r| *r > threshold)?;
    let last = rms.iter().rposition(|r| *r > threshold)?;
    let pad = PAD_MS * SAMPLE_RATE as usize / 1000;
    let from = (first * CHUNK).saturating_sub(pad);
    let to = ((last + 1) * CHUNK + pad).min(samples.len());
    Some(samples[from..to].iter().flat_map(|s| s.to_le_bytes()).collect())
}

/// The sound as a file: AAC in `.m4a` through Media Foundation, a WAV where it is not there (N editions).
pub fn encode_audio(pcm: &[u8], base: &Path) -> Result<PathBuf, String> {
    #[cfg(windows)]
    {
        let m4a = base.with_extension("m4a");
        match mf::encode_aac(pcm, &m4a) {
            Ok(()) => return Ok(m4a),
            Err(e) => {
                tracing::debug!("AAC was not written, a WAV is kept instead: {e}");
                let _ = std::fs::remove_file(&m4a);
            }
        }
    }
    let wav = base.with_extension("wav");
    super::training::save_recording(&wav, pcm)?;
    Ok(wav)
}

/// A kept sound back as 16 kHz mono PCM16 (`.m4a` through Media Foundation, `.wav` by its header).
pub fn decode_audio(path: &Path) -> Result<Vec<u8>, String> {
    if path.extension().is_some_and(|e| e == "wav") {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        return bytes.get(44..).map(<[u8]>::to_vec).ok_or_else(|| "The file is too short".to_string());
    }
    #[cfg(windows)]
    {
        mf::decode(path)
    }
    #[cfg(not(windows))]
    {
        Err("Only a WAV can be read here".into())
    }
}

// ---- The files -----------------------------------------------------------------------------------------------------

/// Keeps at most `MAX_AUDIO_FILES` files and `MAX_AUDIO_BYTES` bytes; the oldest (by name, a time) go first.
pub fn prune_audio(dir: &Path, max_files: usize, max_bytes: u64) {
    let Ok(read) = std::fs::read_dir(dir) else { return };
    let mut files: Vec<(String, u64)> = read.flatten().filter_map(|f| Some((f.file_name().to_string_lossy().into_owned(), f.metadata().ok()?.len()))).collect();
    files.sort();
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    let mut count = files.len();
    for (name, size) in files {
        if count <= max_files && total <= max_bytes {
            break;
        }
        if std::fs::remove_file(dir.join(&name)).is_ok() {
            count -= 1;
            total -= size;
        }
    }
}

/// Cuts the oldest lines off a text that is larger than `max`.
pub fn cut_text(text: &str, max: usize) -> &str {
    if text.len() <= max {
        return text;
    }
    let mut from = text.len() - max;
    while !text.is_char_boundary(from) {
        from += 1;
    }
    match text[from..].find('\n') {
        Some(i) => &text[from + i + 1..],
        None => "",
    }
}

fn read_entries(dir: &Path) -> Vec<Entry> {
    std::fs::read_to_string(dir.join(TEXT_FILE)).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

fn write_entries(dir: &Path, entries: &[Entry]) -> Result<(), String> {
    let mut text = String::new();
    for e in entries {
        text.push_str(&serde_json::to_string(e).map_err(|e| e.to_string())?);
        text.push('\n');
    }
    std::fs::write(dir.join(TEXT_FILE), cut_text(&text, MAX_TEXT_BYTES as usize)).map_err(|e| e.to_string())
}

/// Writes one request into the journal. `pcm` is the whole recording; it is kept (trimmed, packed) for failures only.
pub fn record(dir: &Path, mut entry: Entry, pcm: Option<&[u8]>) -> Result<Entry, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    if let (true, Some(pcm)) = (entry.result.is_failure(), pcm) {
        if let Some(speech) = trim_silence(pcm) {
            let audio = dir.join(AUDIO_DIR);
            std::fs::create_dir_all(&audio).map_err(|e| e.to_string())?;
            if let Ok(file) = encode_audio(&speech, &audio.join(stem(&entry.at))) {
                entry.audio = file.file_name().map(|n| n.to_string_lossy().into_owned());
            }
            prune_audio(&audio, MAX_AUDIO_FILES, MAX_AUDIO_BYTES);
        }
    }
    let mut line = serde_json::to_string(&entry).map_err(|e| e.to_string())?;
    line.push('\n');
    use std::io::Write;
    let path = dir.join(TEXT_FILE);
    std::fs::OpenOptions::new().create(true).append(true).open(&path).and_then(|mut f| f.write_all(line.as_bytes())).map_err(|e| e.to_string())?;
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > MAX_TEXT_BYTES) {
        write_entries(dir, &read_entries(dir))?;
    }
    Ok(entry)
}

/// The phrase `at` was the command `meant`: written into its line.
pub fn teach(dir: &Path, at: &str, meant: &str) -> Result<(), String> {
    let mut all = read_entries(dir);
    let Some(e) = all.iter_mut().find(|e| e.at == at) else { return Ok(()) };
    e.taught = Some(meant.to_string());
    write_entries(dir, &all)
}

/// The last `RECENT` phrases that nothing understood and nobody taught (for the window while the journal is on).
pub fn recent_from_file(dir: &Path) -> Vec<Unheard> {
    read_entries(dir).into_iter().rev().filter(|e| e.result == Outcome::NotUnderstood && e.taught.is_none() && !e.heard.is_empty()).take(RECENT).map(|e| Unheard { at: e.at, lang: e.lang, heard: e.heard }).collect()
}

/// "Clear": the text and the sound.
pub fn clear(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(TEXT_FILE));
    let _ = std::fs::remove_dir_all(dir.join(AUDIO_DIR));
}

/// How many sound files are kept and how many bytes they take (for the window).
pub fn usage(dir: &Path) -> (usize, u64) {
    let Ok(read) = std::fs::read_dir(dir.join(AUDIO_DIR)) else { return (0, 0) };
    read.flatten().filter_map(|f| f.metadata().ok()).fold((0, 0), |(n, b), m| (n + 1, b + m.len()))
}

// ---- A request that is on its way ---------------------------------------------------------------------------------

/// What is known of the request from the recognition until its end.
#[derive(Debug)]
pub struct Pending {
    pub at: String,
    pub lang: String,
    pub heard: String,
    pub fixed: Option<String>,
    pub began: std::time::Instant,
    pub ai: bool,
    /// The recording, only while the journal is on.
    pub pcm: Option<Vec<u8>>,
}

/// The state of the requests of the host: the one that runs, and the unheard list.
#[derive(Debug, Default)]
pub struct Session {
    pub pending: std::sync::Mutex<Option<Pending>>,
    pub recent: std::sync::Mutex<Recent>,
    /// T48.3f: the last requests of this run, newest first. Memory only.
    history: std::sync::Mutex<std::collections::VecDeque<Request>>,
    changed: tokio::sync::watch::Sender<u64>,
}

/// How many requests "Recent" of the home page shows.
pub const HISTORY: usize = 5;

/// One line of `voice_recent` (PROTOCOL §9).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Request {
    pub heard: String,
    /// `done`, `failed`, `not_understood` or `cancelled`.
    pub result: &'static str,
    /// Milliseconds since 1970.
    pub at: u64,
}

impl Session {
    /// The recognition gave a phrase.
    pub fn heard(&self, pending: Pending) {
        *self.pending.lock().unwrap() = Some(pending);
    }

    pub fn history(&self) -> Vec<Request> {
        self.history.lock().unwrap().iter().cloned().collect()
    }

    /// Fires after each change of `history`.
    pub fn changes(&self) -> tokio::sync::watch::Receiver<u64> {
        self.changed.subscribe()
    }

    fn remember(&self, heard: &str, outcome: Outcome) {
        let result = match outcome {
            Outcome::Done => "done",
            Outcome::Failed => "failed",
            Outcome::NotUnderstood => "not_understood",
            Outcome::Cancelled | Outcome::ConfirmedNo => "cancelled",
            // Nobody asked for anything.
            Outcome::WakeRejected => return,
        };
        let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        {
            let mut history = self.history.lock().unwrap();
            history.push_front(Request { heard: heard.to_string(), result, at });
            history.truncate(HISTORY);
        }
        self.changed.send_modify(|n| *n += 1);
    }

    /// The model was asked about the phrase.
    pub fn asked_model(&self) {
        if let Some(p) = self.pending.lock().unwrap().as_mut() {
            p.ai = true;
        }
    }

    /// The request ended: what was heard goes to the unheard list (when nothing understood it) and, when `journal` is
    /// a folder, into the journal.
    pub fn finish(&self, outcome: Outcome, intent: Option<String>, journal: Option<&Path>) -> Option<Entry> {
        let p = self.pending.lock().unwrap().take()?;
        if p.heard.trim().is_empty() {
            return None;
        }
        self.remember(&p.heard, outcome);
        if outcome == Outcome::NotUnderstood {
            self.recent.lock().unwrap().push(Unheard { at: p.at.clone(), lang: p.lang.clone(), heard: p.heard.clone() });
        }
        let path = match (p.ai, outcome) {
            (true, _) => "ai",
            (false, Outcome::NotUnderstood) => "none",
            _ => "fast",
        };
        let entry = Entry { at: p.at, lang: p.lang, heard: p.heard, fixed: p.fixed, intent, path: path.into(), result: outcome, taught: None, ms: p.began.elapsed().as_millis() as u64, audio: None };
        let dir = journal?;
        match record(dir, entry, p.pcm.as_deref()) {
            Ok(e) => Some(e),
            Err(e) => {
                tracing::warn!("a phrase was not written to the journal: {e}");
                None
            }
        }
    }
}

// ---- Media Foundation ------------------------------------------------------------------------------------------------

#[cfg(windows)]
mod mf {
    use std::path::Path;
    use windows::core::{Result, PCWSTR};
    use windows::Win32::Media::MediaFoundation::*;
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

    /// AAC of the PC: it takes 44.1 or 48 kHz and the lowest rate it has (the sink writer resamples the 16 kHz input).
    /// Measured 2026-12-07: 16 kHz and 24 kbps (the spec) are refused by this encoder; 96 kbps is its lowest.
    const OUT: &[(u32, u32)] = &[(44_100, 12_000), (48_000, 12_000), (44_100, 16_000)];

    fn started() -> Result<()> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            MFStartup(MF_VERSION, MFSTARTUP_FULL)
        }
    }

    fn pcm_type(rate: u32) -> Result<IMFMediaType> {
        unsafe {
            let t = MFCreateMediaType()?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
            t.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)?;
            t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
            t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, rate)?;
            t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 1)?;
            t.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 2)?;
            t.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, rate * 2)?;
            Ok(t)
        }
    }

    fn wide(path: &Path) -> Vec<u16> {
        use std::os::windows::ffi::OsStrExt;
        path.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
    }

    fn write(pcm: &[u8], path: &Path, rate: u32, bytes_per_sec: u32) -> Result<()> {
        unsafe {
            let w = wide(path);
            let writer = MFCreateSinkWriterFromURL(PCWSTR(w.as_ptr()), None, None)?;
            let out = MFCreateMediaType()?;
            out.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
            out.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_AAC)?;
            out.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
            out.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, rate)?;
            out.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 1)?;
            out.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, bytes_per_sec)?;
            out.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 1)?;
            out.SetUINT32(&MF_MT_AAC_PAYLOAD_TYPE, 0)?;
            out.SetUINT32(&MF_MT_AAC_AUDIO_PROFILE_LEVEL_INDICATION, 0x29)?;
            let stream = writer.AddStream(&out)?;
            writer.SetInputMediaType(stream, &pcm_type(super::SAMPLE_RATE)?, None)?;
            writer.BeginWriting()?;
            let buffer = MFCreateMemoryBuffer(pcm.len() as u32)?;
            let (mut data, mut max, mut len) = (std::ptr::null_mut(), 0u32, 0u32);
            buffer.Lock(&mut data, Some(&mut max), Some(&mut len))?;
            std::ptr::copy_nonoverlapping(pcm.as_ptr(), data, pcm.len());
            buffer.Unlock()?;
            buffer.SetCurrentLength(pcm.len() as u32)?;
            let sample = MFCreateSample()?;
            sample.AddBuffer(&buffer)?;
            sample.SetSampleTime(0)?;
            sample.SetSampleDuration((pcm.len() as i64 / 2) * 10_000_000 / i64::from(super::SAMPLE_RATE))?;
            writer.WriteSample(stream, &sample)?;
            writer.Finalize()
        }
    }

    pub fn encode_aac(pcm: &[u8], path: &Path) -> std::result::Result<(), String> {
        started().map_err(|e| e.to_string())?;
        let mut last = "no AAC encoder".to_string();
        for (rate, bps) in OUT {
            match write(pcm, path, *rate, *bps) {
                Ok(()) => {
                    unsafe { let _ = MFShutdown(); }
                    return Ok(());
                }
                Err(e) => last = e.to_string(),
            }
        }
        unsafe { let _ = MFShutdown(); }
        Err(last)
    }

    pub fn decode(path: &Path) -> std::result::Result<Vec<u8>, String> {
        started().map_err(|e| e.to_string())?;
        let r = read(path).map_err(|e| e.to_string());
        unsafe { let _ = MFShutdown(); }
        r
    }

    fn read(path: &Path) -> Result<Vec<u8>> {
        unsafe {
            let w = wide(path);
            let reader = MFCreateSourceReaderFromURL(PCWSTR(w.as_ptr()), None)?;
            let stream = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
            reader.SetCurrentMediaType(stream, None, &pcm_type(super::SAMPLE_RATE)?)?;
            let mut out = Vec::new();
            loop {
                let (mut flags, mut sample) = (0u32, None);
                reader.ReadSample(stream, 0, None, Some(&mut flags), None, Some(&mut sample))?;
                if let Some(sample) = sample {
                    let buffer = sample.ConvertToContiguousBuffer()?;
                    let (mut data, mut max, mut len) = (std::ptr::null_mut(), 0u32, 0u32);
                    buffer.Lock(&mut data, Some(&mut max), Some(&mut len))?;
                    out.extend_from_slice(std::slice::from_raw_parts(data, len as usize));
                    buffer.Unlock()?;
                }
                if flags & (MF_SOURCE_READERF_ENDOFSTREAM.0 as u32) != 0 {
                    return Ok(out);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(ms: usize, amp: f32) -> Vec<u8> {
        (0..ms * 16).flat_map(|i| (((i as f32 * 0.2).sin() * amp * 32767.0) as i16).to_le_bytes()).collect()
    }

    fn quiet(ms: usize) -> Vec<u8> {
        vec![0; ms * 32]
    }

    fn entry(at: &str, result: Outcome) -> Entry {
        Entry { at: at.into(), lang: "ru".into(), heard: "ключи свет".into(), fixed: None, intent: None, path: "none".into(), result, taught: None, ms: 40, audio: None }
    }

    #[test]
    fn the_end_of_a_request_is_told_from_its_reply() {
        assert_eq!(outcome_of(false, Some("voice.reply.done")), Outcome::Done);
        assert_eq!(outcome_of(false, None), Outcome::Done);
        assert_eq!(outcome_of(false, Some("voice.reply.didnt_catch")), Outcome::NotUnderstood);
        assert_eq!(outcome_of(false, Some("voice.reply.say_otherwise")), Outcome::ConfirmedNo);
        assert_eq!(outcome_of(false, Some("voice.reply.cancelled")), Outcome::Cancelled);
        assert_eq!(outcome_of(true, Some("voice.reply.done")), Outcome::Failed);
    }

    #[test]
    fn the_recent_requests_are_a_ring_of_five_newest_first() {
        let session = Session::default();
        let changes = session.changes();
        let ask = |heard: &str, outcome| {
            session.heard(Pending { at: heard.into(), lang: "en".into(), heard: heard.into(), fixed: None, began: std::time::Instant::now(), ai: false, pcm: None });
            session.finish(outcome, None, None);
        };
        for i in 0..6 {
            ask(&format!("phrase {i}"), Outcome::Done);
        }
        ask("no", Outcome::ConfirmedNo);
        ask("noise", Outcome::WakeRejected);
        let list = session.history();
        assert_eq!(list.iter().map(|r| r.heard.as_str()).collect::<Vec<_>>(), ["no", "phrase 5", "phrase 4", "phrase 3", "phrase 2"]);
        assert_eq!((list[0].result, list[1].result), ("cancelled", "done"));
        assert_eq!(*changes.borrow(), 7);
    }

    #[test]
    fn the_unheard_list_keeps_the_last_ten_newest_first_and_forgets_a_taught_one() {
        let mut r = Recent::default();
        for i in 0..13 {
            r.push(Unheard { at: format!("t{i:02}"), lang: "ru".into(), heard: format!("фраза {i}") });
        }
        let list = r.list();
        assert_eq!((list.len(), list[0].at.as_str(), list[9].at.as_str()), (10, "t12", "t03"));
        assert!(r.take("t12").is_some() && r.take("t12").is_none());
        assert_eq!(r.list().len(), 9);
    }

    #[test]
    fn silence_is_cut_to_200_ms_around_the_speech() {
        let pcm = [quiet(1500), tone(800, 0.3), quiet(1500)].concat();
        let kept = trim_silence(&pcm).unwrap();
        let ms = kept.len() / 32;
        // The speech is 800 ms; the cut falls on 100 ms chunks, so a chunk more or less on each side is fine.
        assert!((1200..=1600).contains(&ms), "{ms} ms");
        assert!(trim_silence(&quiet(2000)).is_none());
    }

    #[test]
    fn a_journal_keeps_the_text_of_every_request_and_the_sound_of_failures_only() {
        let tmp = tempfile::tempdir().unwrap();
        let pcm = [quiet(600), tone(900, 0.3), quiet(600)].concat();
        record(tmp.path(), entry("2026-12-07T10-00-00Z", Outcome::Done), Some(&pcm)).unwrap();
        let bad = record(tmp.path(), entry("2026-12-07T10-00-05Z", Outcome::NotUnderstood), Some(&pcm)).unwrap();
        assert!(bad.audio.is_some());
        let (files, bytes) = usage(tmp.path());
        assert_eq!(files, 1);
        assert!(bytes > 0 && (bytes as usize) < pcm.len(), "{bytes} bytes of {}", pcm.len());
        let lines = std::fs::read_to_string(tmp.path().join(TEXT_FILE)).unwrap();
        assert_eq!(lines.lines().count(), 2);
        assert!(!lines.lines().next().unwrap().contains("audio"));
        // The next one shows in the list; a taught one does not.
        assert_eq!(recent_from_file(tmp.path()).len(), 1);
        teach(tmp.path(), "2026-12-07T10-00-05Z", "включи свет").unwrap();
        assert!(recent_from_file(tmp.path()).is_empty());
        assert!(std::fs::read_to_string(tmp.path().join(TEXT_FILE)).unwrap().contains("включи свет"));
        clear(tmp.path());
        assert_eq!((usage(tmp.path()), read_entries(tmp.path()).len()), ((0, 0), 0));
    }

    #[test]
    fn the_sound_goes_back_to_pcm_of_about_the_same_length() {
        let tmp = tempfile::tempdir().unwrap();
        let pcm = [quiet(300), tone(1200, 0.3)].concat();
        let file = encode_audio(&pcm, &tmp.path().join("one")).unwrap();
        let back = decode_audio(&file).unwrap();
        let (a, b) = (pcm.len() as i64, back.len() as i64);
        // AAC pads its frames: a tenth of a second either way is the same phrase.
        assert!((a - b).abs() < 6400, "{a} -> {b} ({file:?})");
        let size = std::fs::metadata(&file).unwrap().len() as usize;
        eprintln!("{:?}: {size} bytes for {} bytes of PCM", file.extension(), pcm.len());
        assert!(size < pcm.len());
    }

    #[test]
    fn old_files_and_old_lines_are_dropped_first() {
        let tmp = tempfile::tempdir().unwrap();
        for i in 0..7 {
            std::fs::write(tmp.path().join(format!("f{i}.m4a")), vec![0u8; 100]).unwrap();
        }
        prune_audio(tmp.path(), 5, 10_000);
        let left: Vec<String> = std::fs::read_dir(tmp.path()).unwrap().flatten().map(|f| f.file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(left.len(), 5);
        assert!(!left.contains(&"f0.m4a".to_string()) && left.contains(&"f6.m4a".to_string()));
        prune_audio(tmp.path(), 1000, 250);
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 2);
        let text = "aaaa\nbbbb\ncccc\n";
        assert_eq!(cut_text(text, 10), "cccc\n");
        assert_eq!(cut_text(text, 100), text);
    }

    #[test]
    fn a_session_lists_what_nothing_understood_and_writes_the_journal_only_when_asked() {
        let s = Session::default();
        let pending = |at: &str| Pending { at: at.into(), lang: "ru".into(), heard: "ключи свет".into(), fixed: None, began: std::time::Instant::now(), ai: false, pcm: None };
        s.heard(pending("a"));
        assert!(s.finish(Outcome::NotUnderstood, None, None).is_none());
        assert_eq!(s.recent.lock().unwrap().list().len(), 1);
        let tmp = tempfile::tempdir().unwrap();
        s.heard(pending("b"));
        s.asked_model();
        let e = s.finish(Outcome::Done, Some("Volume".into()), Some(tmp.path())).unwrap();
        assert_eq!((e.path.as_str(), e.intent.as_deref()), ("ai", Some("Volume")));
        assert_eq!(s.recent.lock().unwrap().list().len(), 1);
        // No phrase pending: nothing to write.
        assert!(s.finish(Outcome::Done, None, Some(tmp.path())).is_none());
    }
}
