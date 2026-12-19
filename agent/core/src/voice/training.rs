//! M47 (T47.2): "Teach Aisana your voice". The user reads 25 phrases; from the recordings the PC sets the noise of the room,
//! the pause that ends a phrase, the threshold of the wake word and the personal corrections (what the recognition hears
//! steadily wrong). The model itself never changes. Everything here is pure: the host records, transcribes and stores.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::Serialize;
use serde_json::Value;

use super::endpoint::{CHUNK_MS, END_SILENCE_MS, MAX_THRESHOLD, NOISE_FACTOR};
use super::matcher::{tokens, Match, Table};
use crate::ai::service::Correction;

/// PROTOCOL "IPC M47": the phrases of a session.
pub const PHRASES: usize = 25;
pub const WAKE_PHRASES: usize = 5;
pub const CASUAL_PHRASES: usize = 5;
/// The longest recording of one phrase.
pub const MAX_RECORD_MS: u64 = 8_000;
/// The shortest pause that ends a phrase after the training; the longest is the usual one (`END_SILENCE_MS`).
pub const MIN_END_SILENCE_MS: u32 = 1_000;
/// Added to the longest pause inside the phrases of this voice.
pub const END_MARGIN_MS: u32 = 600;
/// A correction is taken when the recognition heard it at least this often in one session.
pub const MIN_REPEATS: usize = 2;
/// The thresholds of the wake word tried on the recordings, the strictest first.
pub const KWS_CANDIDATES: [f32; 9] = [0.40, 0.30, 0.25, 0.20, 0.16, 0.12, 0.10, 0.08, 0.06];
/// The languages whose phrase sets a correction must not change.
pub const LANGUAGES: [&str; 11] = ["en", "ru", "es", "de", "fr", "pt", "zh", "hi", "ar", "ja", "kk"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Command,
    Wake,
    Casual,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TrainPhrase {
    pub id: u32,
    pub text: String,
    pub kind: Kind,
}

/// PROTOCOL `TrainEvent`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TrainEvent {
    pub session: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    pub state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct TrainResult {
    pub before: usize,
    pub after: usize,
    pub of: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrainStatus {
    pub trained: bool,
    pub at: Option<u64>,
    pub kept_recordings: usize,
    /// T48.3b: the profile was trained on the old name; true once.
    pub retrain_ask: bool,
}

/// The name said before a command, as the screen writes it in every language (T48.3).
pub fn wake_name(_lang: &str) -> &'static str {
    "Aisana"
}

fn table_json(lang: &str) -> Value {
    serde_json::from_str(super::host::table_text(lang)).unwrap_or(Value::Null)
}

/// The patterns of `tools` in the table of `lang`, in the order of the table.
fn patterns(json: &Value, tools: &[&str]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for intent in json["intents"].as_array().into_iter().flatten() {
        let tool = intent["tool"].as_str().unwrap_or_default();
        if !tools.contains(&tool) {
            continue;
        }
        // M51: a template of a group of verbs is each of its verbs.
        for p in intent["patterns"].as_array().into_iter().flatten().filter_map(Value::as_str).flat_map(|p| Table::expand_raw(json, p)) {
            out.push((tool.to_string(), p));
        }
    }
    out
}

/// The 25 phrases of a session in the language of the interface: commands with the programs of this PC (`apps`, the
/// frequent ones first), then five with the wake word before them, then five to be said quickly and carelessly. Only
/// phrases that the tables understand when read as written.
pub fn phrases(lang: &str, apps: &[String]) -> Vec<TrainPhrase> {
    let json = table_json(lang);
    let table = Table::parse(super::host::table_text(lang)).ok();
    let understood = |text: &str| table.as_ref().is_some_and(|t| matches!(t.matches(text), Match::Hit(_)));
    // Two forms of each command on a program; the commands without a name of their own, the first form of each.
    let mut with_app: Vec<String> = Vec::new();
    for tool in ["open_app", "close_app", "switch_app"] {
        let forms = patterns(&json, &[tool]).into_iter().map(|(_, p)| p).filter(|p| p.contains("{app}") && p.matches('{').count() == 1);
        with_app.extend(forms.take(2));
    }
    let mut fixed: Vec<String> = Vec::new();
    for intent in json["intents"].as_array().into_iter().flatten() {
        let tool = intent["tool"].as_str().unwrap_or_default();
        if !["media", "volume", "window", "screenshot", "system_theme"].contains(&tool) {
            continue;
        }
        if let Some(p) = intent["patterns"].as_array().into_iter().flatten().filter_map(Value::as_str).flat_map(|p| Table::expand_raw(&json, p)).find(|p| !p.contains('{')) {
            fixed.push(p);
        }
    }
    let apps: Vec<&String> = apps.iter().filter(|a| !a.trim().is_empty()).take(5).collect();
    // Every form with every program, the programs taking turns.
    let mut on_apps: Vec<String> = Vec::new();
    for round in 0..apps.len() {
        for (t, form) in with_app.iter().enumerate() {
            on_apps.push(form.replace("{app}", apps[(t + round) % apps.len()]));
        }
    }
    // Two commands on a program, then one without, while either lasts.
    let (mut a, mut f) = (on_apps.into_iter(), fixed.into_iter());
    let mut pool: Vec<String> = Vec::new();
    for step in 0.. {
        let next = if step % 3 == 2 { f.next().or_else(|| a.next()) } else { a.next().or_else(|| f.next()) };
        let Some(text) = next else { break };
        if understood(&text) && !pool.contains(&text) {
            pool.push(text);
        }
    }
    if pool.is_empty() {
        return Vec::new();
    }
    let needed = PHRASES - WAKE_PHRASES;
    let pick = |i: usize| pool[i % pool.len()].clone();
    let mut out: Vec<TrainPhrase> = Vec::with_capacity(PHRASES);
    for i in 0..PHRASES {
        let (kind, text) = if i < needed - CASUAL_PHRASES {
            (Kind::Command, pick(i))
        } else if i < needed {
            (Kind::Wake, format!("{}, {}", wake_name(lang), pick(i)))
        } else {
            (Kind::Casual, pick(i))
        };
        out.push(TrainPhrase { id: i as u32 + 1, text, kind });
    }
    out
}

fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::String(x), Value::String(y)) => x.to_lowercase() == y.to_lowercase(),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w))),
        _ => a == b,
    }
}

/// Whether what was heard does what the phrase on the screen does.
pub fn understood(table: &Table, phrase: &str, heard: &str) -> bool {
    match (table.matches(phrase), table.matches(heard)) {
        (Match::Hit(want), Match::Hit(got)) => want.tool == got.tool && same(&Value::Object(want.args), &Value::Object(got.args)),
        _ => false,
    }
}

/// `text` with the corrections of `lang`: a whole word (or two) heard is replaced with what was meant.
pub fn apply(corrections: &[Correction], lang: &str, text: &str) -> String {
    let mine: Vec<(Vec<String>, &str)> = corrections.iter().filter(|c| c.lang == lang).map(|c| (tokens(&c.heard), c.meant.as_str())).filter(|(h, _)| !h.is_empty()).collect();
    if mine.is_empty() {
        return text.to_string();
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    let keys: Vec<Vec<String>> = words.iter().map(|w| tokens(w)).collect();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    'words: while i < words.len() {
        for (heard, meant) in &mine {
            let mut joined: Vec<String> = Vec::new();
            for (n, key) in keys[i..].iter().enumerate() {
                joined.extend(key.iter().cloned());
                if joined.len() >= heard.len() {
                    if joined == *heard {
                        // The mark after the last word stays ("…spotifay," -> "…Spotify,").
                        let tail: String = words[i + n].chars().rev().take_while(|c| !c.is_alphanumeric()).collect::<Vec<_>>().into_iter().rev().collect();
                        out.push(format!("{meant}{tail}"));
                        i += n + 1;
                        continue 'words;
                    }
                    break;
                }
            }
        }
        out.push(words[i].to_string());
        i += 1;
    }
    out.join(" ")
}

/// Every text of the phrase tables of the 11 languages, as tokens.
fn known_texts() -> &'static Vec<Vec<String>> {
    static KNOWN: OnceLock<Vec<Vec<String>>> = OnceLock::new();
    KNOWN.get_or_init(|| {
        fn walk(v: &Value, out: &mut Vec<Vec<String>>) {
            match v {
                Value::String(s) => {
                    let t = tokens(&s.replace(['{', '}'], " "));
                    if !t.is_empty() {
                        out.push(t);
                    }
                }
                Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
                Value::Object(o) => o.iter().filter(|(k, _)| k.as_str() != "lang").for_each(|(_, x)| walk(x, out)),
                _ => {}
            }
        }
        let mut out = Vec::new();
        for lang in LANGUAGES {
            walk(&table_json(lang), &mut out);
        }
        out
    })
}

fn contains(hay: &[String], needle: &[String]) -> bool {
    !needle.is_empty() && hay.windows(needle.len()).any(|w| w == needle)
}

/// A correction may not touch a phrase the tables of any language know: what it replaces is no word of them.
pub fn safe(heard: &str) -> bool {
    let h = tokens(heard);
    !h.is_empty() && h.iter().map(|t| t.chars().count()).sum::<usize>() >= 3 && !known_texts().iter().any(|t| contains(t, &h))
}

/// The pieces that differ between what was meant and what was heard, word by word (the longest common sequence is the
/// same): (heard, meant), at most two words heard for at most three meant.
fn differences(meant: &[String], heard: &[String]) -> Vec<(Vec<String>, Vec<String>)> {
    let (n, m) = (meant.len(), heard.len());
    let mut lcs = vec![vec![0usize; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            lcs[i][j] = if meant[i] == heard[j] { lcs[i + 1][j + 1] + 1 } else { lcs[i + 1][j].max(lcs[i][j + 1]) };
        }
    }
    let (mut i, mut j) = (0, 0);
    let (mut gap_m, mut gap_h) = (Vec::new(), Vec::new());
    let mut out = Vec::new();
    let mut flush = |gm: &mut Vec<String>, gh: &mut Vec<String>| {
        if !gm.is_empty() && gm.len() == gh.len() {
            // As many words heard as meant: word for word.
            out.extend(gh.iter().zip(gm.iter()).map(|(h, m)| (vec![h.clone()], vec![m.clone()])));
        } else if !gm.is_empty() && !gh.is_empty() && gh.len() <= 2 && gm.len() <= 3 {
            out.push((std::mem::take(gh), std::mem::take(gm)));
        }
        gm.clear();
        gh.clear();
    };
    while i < n || j < m {
        if i < n && j < m && meant[i] == heard[j] {
            flush(&mut gap_m, &mut gap_h);
            i += 1;
            j += 1;
        } else if j < m && (i == n || lcs[i][j + 1] >= lcs[i + 1][j]) {
            gap_h.push(heard[j].clone());
            j += 1;
        } else {
            gap_m.push(meant[i].clone());
            i += 1;
        }
    }
    flush(&mut gap_m, &mut gap_h);
    out
}

/// The corrections of one session: what was heard instead of the same words at least `MIN_REPEATS` times, always as
/// the same thing, is no word of the phrases on the screen nor of any phrase table, and changes no meaning of the
/// session for the worse. `previous` are the corrections of the last training, kept when they still help.
pub fn corrections(table: &Table, lang: &str, takes: &[(TrainPhrase, String)], previous: &[Correction]) -> Vec<Correction> {
    let shown: Vec<Vec<String>> = takes.iter().map(|(p, _)| tokens(&p.text)).collect();
    let mut seen: BTreeMap<Vec<String>, Vec<Vec<String>>> = BTreeMap::new();
    for ((_, heard), meant) in takes.iter().zip(&shown) {
        for (h, m) in differences(meant, &tokens(heard)) {
            seen.entry(h).or_default().push(m);
        }
    }
    let mut candidates: Vec<Correction> = previous.iter().filter(|c| c.lang == lang).cloned().collect();
    for (heard, meant) in seen {
        let one_meaning = meant.iter().all(|m| *m == meant[0]);
        if meant.len() < MIN_REPEATS || !one_meaning || shown.iter().any(|s| contains(s, &heard)) {
            continue;
        }
        // What was meant, written the way the phrase on the screen writes it ("Spotify", not "spotify").
        let written = takes.iter().find_map(|(p, _)| written_as(&p.text, &meant[0])).unwrap_or_else(|| meant[0].join(" "));
        let heard = heard.join(" ");
        if safe(&heard) && !candidates.iter().any(|c| tokens(&c.heard) == tokens(&heard)) {
            candidates.push(Correction { heard, meant: written, lang: lang.to_string() });
        }
    }
    // Each one is kept only if the phrases of the session are understood at least as well with it.
    let score = |set: &[Correction]| takes.iter().filter(|(p, h)| understood(table, &p.text, &apply(set, lang, h))).count();
    let mut kept: Vec<Correction> = Vec::new();
    let mut best = score(&kept);
    for c in candidates {
        let mut next = kept.clone();
        next.push(c);
        let s = score(&next);
        if s >= best {
            best = s;
            kept = next;
        }
    }
    kept
}

/// The words of `text` whose tokens are `wanted`, as they are written there.
fn written_as(text: &str, wanted: &[String]) -> Option<String> {
    let words: Vec<&str> = text.split(|c: char| c.is_whitespace() || c == ',').filter(|w| !w.is_empty()).collect();
    for start in 0..words.len() {
        for end in start + 1..=words.len().min(start + wanted.len()) {
            let piece = words[start..end].join(" ");
            if tokens(&piece) == wanted {
                return Some(piece.trim_end_matches(['.', '!', '?']).to_string());
            }
        }
    }
    // A text without spaces (Chinese, Japanese): the same letters, whatever their case.
    let joined = wanted.join(" ");
    let at = text.to_lowercase().find(&joined)?;
    text.get(at..at + joined.len()).filter(|s| s.to_lowercase() == joined).map(str::to_string)
}

/// How many of `takes` are understood with `corrections`.
pub fn score(table: &Table, lang: &str, takes: &[(TrainPhrase, String)], corrections: &[Correction]) -> usize {
    takes.iter().filter(|(p, h)| understood(table, &p.text, &apply(corrections, lang, h))).count()
}

fn percentile(mut v: Vec<f32>, p: f32) -> Option<f32> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    v.get(((v.len() - 1) as f32 * p).round() as usize).copied()
}

/// The noise of the room: a low share of all the chunks recorded (RMS of 100 ms, PCM normalised to 1.0). At most the
/// floor at which the start threshold reaches its cap.
pub fn noise_floor(recordings: &[Vec<f32>]) -> f32 {
    percentile(recordings.iter().flatten().copied().collect(), 0.1).unwrap_or(0.0).clamp(0.0, MAX_THRESHOLD / NOISE_FACTOR)
}

/// The pause that ends a phrase of this voice: the longest pause inside a phrase (nine of ten phrases have no longer
/// one) and a margin, in whole tenths of a second, between `MIN_END_SILENCE_MS` and the usual `END_SILENCE_MS`.
pub fn end_silence_ms(recordings: &[Vec<f32>], floor: f32) -> u32 {
    // M49: the same start as a command's recording.
    let threshold = super::endpoint::start_threshold(floor);
    let pauses: Vec<f32> = recordings
        .iter()
        .filter_map(|r| {
            let speech: Vec<usize> = r.iter().enumerate().filter(|(_, x)| **x > threshold).map(|(i, _)| i).collect();
            (speech.len() >= 2).then(|| speech.windows(2).map(|w| (w[1] - w[0] - 1) as f32 * CHUNK_MS as f32).fold(0.0, f32::max))
        })
        .collect();
    let Some(pause) = percentile(pauses, 0.9) else { return END_SILENCE_MS };
    let ms = (pause as u32 + END_MARGIN_MS).div_ceil(100) * 100;
    ms.clamp(MIN_END_SILENCE_MS, END_SILENCE_MS)
}

/// The threshold of the wake word: the strictest that still catches this voice (all of its wake phrases but one), so
/// that a television is heard less. `caught` is (threshold, phrases caught) per candidate; nothing measured keeps
/// `default`.
pub fn kws_threshold(caught: &[(f32, usize)], total: usize, default: f32) -> f32 {
    if total == 0 {
        return default;
    }
    let need = total.saturating_sub(1).max(1);
    KWS_CANDIDATES.iter().copied().find(|t| caught.iter().any(|(c, n)| (c - t).abs() < 1e-4 && *n >= need)).unwrap_or(default)
}

// ---- Time ------------------------------------------------------------------------------------------------------

/// `trainedAt`: UTC, `YYYY-MM-DDTHH:MM:SSZ`.
pub fn trained_at(unix_ms: u64) -> String {
    let secs = unix_ms / 1000;
    let local = crate::assistant::Local::from_minutes((secs / 60) as i64);
    format!("{}:{:02}Z", local.iso(), secs % 60)
}

/// Unix ms of a `trainedAt`.
pub fn trained_ms(at: &str) -> Option<u64> {
    let body = at.strip_suffix('Z')?;
    let (minute, sec) = body.rsplit_once(':')?;
    let local = crate::assistant::Local::parse_iso(minute)?;
    let sec: u64 = sec.parse().ok().filter(|s| *s < 60)?;
    Some((local.minutes() as u64 * 60 + sec) * 1000)
}

// ---- Recordings ------------------------------------------------------------------------------------------------

/// `%LOCALAPPDATA%\Aisana\voice-training`; a test copy (`AISANA_CONFIG_DIR`) keeps it inside its own folder.
pub fn recordings_dir(config_dir: &Path) -> PathBuf {
    if std::env::var_os("AISANA_CONFIG_DIR").is_some_and(|d| !d.is_empty()) {
        return config_dir.join("voice-training");
    }
    dirs::data_local_dir().unwrap_or_else(|| PathBuf::from(".")).join("Decka").join("voice-training")
}

/// The file of one phrase: `<dir>/<session>/<kind>-<id>.wav` (16 kHz mono).
pub fn recording_path(dir: &Path, session: &str, phrase: &TrainPhrase) -> PathBuf {
    let kind = match phrase.kind {
        Kind::Command => "command",
        Kind::Wake => "wake",
        Kind::Casual => "casual",
    };
    dir.join(session).join(format!("{kind}-{:02}.wav", phrase.id))
}

pub fn save_recording(path: &Path, pcm: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let samples: Vec<i16> = pcm.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)).collect();
    std::fs::write(path, super::audio::encode_wav_pcm16(&samples, 16_000)).map_err(|e| e.to_string())
}

/// Removes the recordings of `session`, or all of them.
pub fn delete_recordings(dir: &Path, session: Option<&str>) {
    let target = session.map_or_else(|| dir.to_path_buf(), |s| dir.join(s));
    if target.exists() {
        if let Err(e) = std::fs::remove_dir_all(&target) {
            tracing::warn!("voice training recordings were not removed: {e}");
        }
    }
}

/// How many recordings are kept for another training.
pub fn kept_recordings(dir: &Path) -> usize {
    let Ok(sessions) = std::fs::read_dir(dir) else { return 0 };
    sessions.flatten().filter_map(|s| std::fs::read_dir(s.path()).ok()).flat_map(|f| f.flatten()).filter(|f| f.path().extension().is_some_and(|e| e == "wav")).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(lang: &str) -> Table {
        Table::parse(super::super::host::table_text(lang)).unwrap()
    }

    fn apps() -> Vec<String> {
        ["Spotify", "Telegram", "Discord"].map(String::from).to_vec()
    }

    #[test]
    fn a_session_has_25_phrases_of_three_kinds_that_the_tables_understand_in_every_language() {
        for lang in LANGUAGES {
            let list = phrases(lang, &apps());
            assert_eq!(list.len(), PHRASES, "{lang}");
            let count = |k: Kind| list.iter().filter(|p| p.kind == k).count();
            assert_eq!((count(Kind::Command), count(Kind::Wake), count(Kind::Casual)), (15, 5, 5), "{lang}");
            assert_eq!(list.iter().map(|p| p.id).collect::<Vec<_>>(), (1..=25).collect::<Vec<_>>());
            let t = table(lang);
            for p in &list {
                assert!(matches!(t.matches(&p.text), Match::Hit(_)), "{lang}: {}", p.text);
                assert!(understood(&t, &p.text, &p.text), "{lang}: {}", p.text);
            }
            assert!(list.iter().filter(|p| p.kind == Kind::Wake).all(|p| p.text.starts_with(wake_name(lang))), "{lang}");
            assert!(list.iter().any(|p| p.text.contains("Spotify")), "{lang}: the programs of this PC are named");
        }
        // Without programs the commands without a name are read.
        assert_eq!(phrases("en", &[]).len(), PHRASES);
    }

    #[test]
    fn a_misheard_word_said_twice_becomes_a_correction_and_lifts_the_score() {
        let t = table("ru");
        let p = |id: u32, text: &str| TrainPhrase { id, text: text.into(), kind: Kind::Command };
        let takes = vec![
            (p(1, "открой Spotify"), "открой спотифаи".to_string()),
            (p(2, "закрой Spotify"), "закрой спотифаи".to_string()),
            (p(3, "открой Telegram"), "компотрой телеграм".to_string()),
            (p(4, "открой Discord"), "компотрой дискорд".to_string()),
            // Once only: not frequent enough.
            (p(5, "открой Steam"), "открой стимик".to_string()),
        ];
        let before = score(&t, "ru", &takes, &[]);
        let found = corrections(&t, "ru", &takes, &[]);
        let pairs: Vec<(&str, &str)> = found.iter().map(|c| (c.heard.as_str(), c.meant.as_str())).collect();
        assert!(pairs.contains(&("компотрой", "открой")), "{pairs:?}");
        assert!(pairs.contains(&("спотифаи", "Spotify")), "{pairs:?}");
        assert!(!pairs.iter().any(|(h, _)| *h == "стимик"), "{pairs:?}");
        let after = score(&t, "ru", &takes, &found);
        assert!(after > before, "{before} -> {after}");
        assert_eq!(apply(&found, "ru", "Компотрой спотифаи, пожалуйста"), "открой Spotify, пожалуйста");
        // Another language is untouched.
        assert_eq!(apply(&found, "en", "компотрой"), "компотрой");
    }

    #[test]
    fn a_word_heard_as_two_different_things_or_a_known_word_is_not_a_correction() {
        let t = table("en");
        let p = |id: u32, text: &str| TrainPhrase { id, text: text.into(), kind: Kind::Command };
        let ambiguous = vec![
            (p(1, "open Spotify"), "open spotty".to_string()),
            (p(2, "open Telegram"), "open spotty".to_string()),
            (p(3, "close Spotify"), "close spotty".to_string()),
        ];
        assert!(corrections(&t, "en", &ambiguous, &[]).is_empty());
        // "close" is a word of the tables: "close" heard for "open" never becomes "open".
        let known = vec![(p(1, "open Spotify"), "close Spotify".to_string()), (p(2, "open Telegram"), "close Telegram".to_string())];
        assert!(corrections(&t, "en", &known, &[]).is_empty());
    }

    #[test]
    fn corrections_never_change_a_phrase_of_the_tables_or_the_test_sets_of_11_languages() {
        let evals = [
            include_str!("../../../../shared/voice/eval/en.json"),
            include_str!("../../../../shared/voice/eval/ru.json"),
            include_str!("../../../../shared/voice/eval/es.json"),
            include_str!("../../../../shared/voice/eval/de.json"),
            include_str!("../../../../shared/voice/eval/fr.json"),
            include_str!("../../../../shared/voice/eval/pt.json"),
            include_str!("../../../../shared/voice/eval/zh.json"),
            include_str!("../../../../shared/voice/eval/hi.json"),
            include_str!("../../../../shared/voice/eval/ar.json"),
            include_str!("../../../../shared/voice/eval/ja.json"),
            include_str!("../../../../shared/voice/eval/kk.json"),
        ];
        // What a training of each language would take: the misheard forms of the commands of its own session.
        for (lang, eval) in LANGUAGES.iter().zip(evals) {
            let t = table(lang);
            let list = phrases(lang, &apps());
            let takes: Vec<(TrainPhrase, String)> = list.iter().map(|p| (p.clone(), p.text.replace("Spotify", "spotifai").replace("Telegram", "telegrem"))).collect();
            let found = corrections(&t, lang, &takes, &[]);
            assert!(found.iter().any(|c| c.meant == "Spotify"), "{lang}: {found:?}");
            for c in &found {
                assert!(safe(&c.heard), "{lang}: {c:?}");
            }
            let says: Vec<Value> = serde_json::from_str(eval).unwrap();
            for other in LANGUAGES {
                for s in says.iter().filter_map(|s| s["say"].as_str()) {
                    assert_eq!(apply(&found, other, s), s.split_whitespace().collect::<Vec<_>>().join(" "), "{lang} -> {other}: {s}");
                }
            }
        }
        // A word of any table is never safe.
        for word in ["открой", "close", "pausa", "音量", "громкость"] {
            assert!(!safe(word), "{word}");
        }
        assert!(safe("компотрой") && !safe("ab"));
    }

    #[test]
    fn the_noise_and_the_end_of_a_phrase_follow_the_recordings() {
        // A quiet room (0.002), a phrase with a pause of 0.6 s in it.
        let quiet = 0.002;
        let mut phrase = vec![quiet; 5];
        phrase.extend([0.1; 6]);
        phrase.extend([quiet; 6]);
        phrase.extend([0.1; 4]);
        phrase.extend([quiet; 20]);
        let recs = vec![phrase.clone(); 10];
        let floor = noise_floor(&recs);
        assert!((floor - quiet).abs() < 1e-6, "{floor}");
        assert_eq!(end_silence_ms(&recs, floor), 1_200);
        // A slow voice with a long pause keeps the usual end; nothing recorded keeps it too.
        let mut slow = vec![0.1; 5];
        slow.extend([quiet; 25]);
        slow.extend([0.1; 5]);
        assert_eq!(end_silence_ms(&[slow], floor), END_SILENCE_MS);
        assert_eq!(end_silence_ms(&[], floor), END_SILENCE_MS);
        // A loud room never lifts the floor past the cap of the threshold.
        assert!(noise_floor(&[vec![0.5; 30]]) <= MAX_THRESHOLD / NOISE_FACTOR);
        // Short pauses still leave a second.
        assert_eq!(end_silence_ms(&[vec![0.1; 10]], floor), MIN_END_SILENCE_MS);
    }

    #[test]
    fn the_wake_threshold_is_the_strictest_that_still_hears_this_voice() {
        let caught = [(0.40, 0), (0.30, 2), (0.25, 4), (0.20, 5), (0.16, 5), (0.12, 5), (0.10, 5), (0.08, 5), (0.06, 5)];
        assert_eq!(kws_threshold(&caught, 5, 0.08), 0.25);
        assert_eq!(kws_threshold(&[(0.06, 1)], 5, 0.08), 0.08, "nothing catches enough: the default stays");
        assert_eq!(kws_threshold(&[], 0, 0.12), 0.12);
    }

    #[test]
    fn the_time_of_the_training_goes_both_ways_and_recordings_are_removed() {
        let at = trained_at(1_764_806_405_000);
        assert_eq!(at, "2025-12-04T00:00:05Z");
        assert_eq!(trained_ms(&at), Some(1_764_806_405_000));
        assert_eq!(trained_ms("2025-12-04T00:00"), None);

        let dir = tempfile::tempdir().unwrap();
        let p = TrainPhrase { id: 3, text: "x".into(), kind: Kind::Wake };
        let path = recording_path(dir.path(), "s1", &p);
        assert!(path.ends_with("s1/wake-03.wav") || path.ends_with("s1\\wake-03.wav"));
        save_recording(&path, &[0, 0, 1, 0]).unwrap();
        save_recording(&recording_path(dir.path(), "s2", &p), &[0, 0]).unwrap();
        assert_eq!(std::fs::read(&path).unwrap().len(), 44 + 4);
        assert_eq!(kept_recordings(dir.path()), 2);
        delete_recordings(dir.path(), Some("s1"));
        assert_eq!(kept_recordings(dir.path()), 1);
        delete_recordings(dir.path(), None);
        assert_eq!(kept_recordings(dir.path()), 0);
        assert!(!dir.path().exists());
    }
}
