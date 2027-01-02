//! The voice package as the settings window sees it (IPC contract in shared/src/ipc.ts): install by one button, progress,
//! settings, removal. It owns the downloader and the supervisor; it never touches the network channel to the phone.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::download::{extract_archive, Downloader, ManifestEntry};
use super::failure::{Failure, Reason, Server};
use super::gpu;
use super::hardware::{detect_hardware, HardwareInfo};
use super::supervisor::{SherpaStt, SupState, Supervisor, SupervisorConfig, VoskStt, GIGAAM_LANGS, SHERPA_LANGS};
use crate::model::GpuLayers;

/// With less memory than this the 4B model is a poor fit: the settings offer the light 2B one (T28.1).
pub const LIGHT_UNDER_RAM_GB: f64 = 12.0;
/// T29.P: a PC of 8 GB (Windows reports a little less) is offered the lightweight recognition.
pub const LIGHT_STT_UP_TO_RAM_GB: f64 = 8.5;

// ---- Contract types (mirror `VoiceStatus` in shared/src/ipc.ts) --------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VoiceState {
    Off,
    Downloading,
    Ready,
    Loading,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModelChoice {
    Standard,
    Light,
    /// Qwen3.5 9B (T27.7): offered only on a PC with 16 GB of RAM or 8 GB of video memory; chosen by hand, never recommended.
    #[serde(rename = "9b")]
    Extended,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Progress {
    /// Bytes of what is being downloaded now: files that are on the disk already are not counted.
    pub done: u64,
    pub total: u64,
    /// The languages of speech this download is for; empty when it is not the recognition of speech alone.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub langs: Vec<String>,
}

/// How often the window hears of a download.
const PROGRESS_EVERY: Duration = Duration::from_millis(250);

/// `ready`: the model and its program are on the disk; `progress`: only while their download runs.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SmartStatus {
    pub ready: bool,
    pub left_bytes: u64,
    /// T78.20 p. 3: the button goes on with a download and does not begin one: it was paused, or a part of the model
    /// or of its program is on the disk (all of it, when only the check is left).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub paused: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<Progress>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceStatus {
    pub state: VoiceState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<Progress>,
    pub hardware: HardwareInfo,
    pub model: ModelChoice,
    pub download_gb: f64,
    /// T38.4: bytes still to download after a pause or a break: only while voice is off and a part is on the disk.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remaining_bytes: Option<u64>,
    pub hotkey: Vec<String>,
    pub keep_loaded: bool,
    /// Minutes without voice after which the model and the recognition leave the memory; 0 = never.
    pub unload_after_min: u32,
    pub speak: bool,
    /// T43.2: seconds after an answer in which a command needs no name of the assistant; 0 = off.
    pub follow_up_sec: u32,
    /// T43.3: a short soft signal when Aisana starts to listen.
    pub start_sound: bool,
    /// T33.2: the speed of speech, percent of the normal one.
    pub speech_percent: u32,
    pub phone_button: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mic: Option<String>,
    pub mics: Vec<String>,
    /// T78.14 (PROTOCOL 11): the model of the smart answers and its program.
    pub smart: SmartStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// T28.2: why a server does not work; `error` keeps the raw line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<Reason>,
    /// The exit code of the process that stopped.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    /// T28.1: the 4B model on a PC with little memory — offer the light one (never switched by itself).
    pub suggest_light: bool,
    /// T29.P: the small recognition model instead of the large one.
    pub light_stt: bool,
    /// A PC with little memory that still uses the large one: offered, never switched by itself.
    pub suggest_light_stt: bool,
    /// T29.P2: the small model is on because recognition runs on the processor here, not because the user chose it.
    pub auto_light_stt: bool,
    /// T47.3: the larger recognition model is in use.
    pub accurate_stt: bool,
    /// T47.3: this PC can carry it (the recognition on a video card with enough memory).
    pub accurate_stt_ok: bool,
    /// M56: bytes still to download for the languages of speech while voice control works with earlier files.
    pub speech_update_bytes: Option<u64>,
    /// T80.19: voice control works, and only the better recognition of Russian (GigaAM) is not here: its bytes to
    /// come. It is offered, never fetched by itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recognition_upgrade_bytes: Option<u64>,
    /// T80.19: that download runs. Voice control goes on meanwhile, so `state` knows nothing of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recognition_upgrade_progress: Option<Progress>,
    /// M54: "Lighter" in "Voice -> Mode": `stt-base` instead of `stt-small` in `commands`.
    pub lighter_stt: bool,
    /// M49 (DATA_MODEL.md 12.2 "Weak PC"): no 4 GB video card and less than 16 GB of RAM.
    pub weak_pc: bool,
    /// M49: "Smart answers" in `Advanced`: the light model on the processor of a weak PC.
    pub smart_answers: bool,
    /// M49: the model is neither downloaded nor started; phrases go to the tables only.
    pub commands_only: bool,
    /// T54.1: the mode in force (`commands_only` is `mode == commands`).
    pub mode: VoiceMode,
    /// T54.2: the recognition stays in the memory between commands.
    pub stt_keep_loaded: bool,
    /// T54.6: holding the voice chord talks, releasing it ends the recording.
    pub hotkey_hold: bool,
    /// M51 (DATA_MODEL.md 12.4b): the main language of speech and at most one more; empty: the language of the interface.
    pub speech_langs: Vec<String>,
    /// D-60: languages were dropped on loading and the message about it is still to be shown.
    pub speech_notice: bool,
    /// T58.1: the chosen languages whose recognition is on the disk, with the bytes "Delete" frees (0: another chosen
    /// language needs the same files).
    pub speech_files: BTreeMap<String, u64>,
    /// T64.5: the download of the more accurate Kazakh commands (Vosk), from the manifest; `None` when it lists none.
    pub kk_commands_bytes: Option<u64>,
    /// M51: "Keep phrases to improve recognition" (off by default).
    pub keep_phrases: bool,
    /// T48.3b: the second check of the name by the recognised text.
    pub name_check: bool,
}

/// Arguments of `voice_set`; every field is optional.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceSetArgs {
    pub model: Option<ModelChoice>,
    pub hotkey: Option<Vec<String>>,
    pub keep_loaded: Option<bool>,
    pub unload_after_min: Option<u32>,
    pub speak: Option<bool>,
    pub follow_up_sec: Option<u32>,
    pub start_sound: Option<bool>,
    pub speech_percent: Option<u32>,
    pub phone_button: Option<bool>,
    pub mic: Option<String>,
    pub light_stt: Option<bool>,
    pub accurate_stt: Option<bool>,
    /// M54: "Lighter".
    pub lighter_stt: Option<bool>,
    pub smart_answers: Option<bool>,
    /// T54.1: "Voice → Mode".
    pub mode: Option<VoiceMode>,
    /// T54.2: `sttKeepLoaded`.
    pub stt_keep_loaded: Option<bool>,
    /// T54.6: `hotkeyHold`.
    pub hotkey_hold: Option<bool>,
    /// M51: one or two codes of the 11 languages, the main one first; an empty list: the language of the interface.
    pub speech_langs: Option<Vec<String>>,
    /// D-60: "Got it" under that message.
    pub speech_notice_seen: Option<bool>,
    pub keep_phrases: Option<bool>,
    pub name_check: Option<bool>,
}

/// T54.1: "Voice → Mode": `Smart (AI)` or `Commands only`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VoiceMode {
    Ai,
    Commands,
}

impl VoiceSettings {
    /// T54.1: the mode in force: the chosen one, else what the earlier "Smart answers" of a weak PC said.
    pub fn mode_for(&self, weak_pc: bool) -> VoiceMode {
        match self.mode {
            Some(m) => m,
            None if weak_pc && !self.smart_answers => VoiceMode::Commands,
            None => VoiceMode::Ai,
        }
    }
}

/// Persisted in `<config dir>/voice.json`. `model: None` = the recommendation for this PC.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VoiceSettings {
    pub model: Option<ModelChoice>,
    pub hotkey: Vec<String>,
    pub keep_loaded: bool,
    pub unload_after_min: u32,
    pub speak: bool,
    /// T43.2: `followUpSec`: 0 (off) or `MIN_FOLLOW_UP_SEC`..`MAX_FOLLOW_UP_SEC`.
    pub follow_up_sec: u32,
    /// T43.3: `startSound`, on by default.
    pub start_sound: bool,
    /// T33.2: percent of the normal speed of speech (`speak::MIN_SPEED`..`MAX_SPEED`).
    pub speech_percent: u32,
    /// "Change the voice": which of the installed voices of a language reads, counted round.
    pub speech_voice: u32,
    /// T33.1, T68.2: `aisana` (her voice where it is downloaded), `piper` (the voices of before) or `windows`.
    pub reply_engine: String,
    /// T68.2: `replyTimbre`: `F1`..`F5` of the voice of Aisana.
    pub reply_timbre: String,
    /// T68.2: `replyEnglishVoice`: `aisana` or `heart`.
    pub reply_english_voice: String,
    /// T33.1: the chosen neural voice of a language.
    pub reply_voices: std::collections::BTreeMap<String, String>,
    pub phone_button: bool,
    pub mic: Option<String>,
    pub light_stt: bool,
    /// T29.P2: the user switched the lightweight recognition by hand; until then the PC decides.
    pub light_stt_chosen: bool,
    /// M47 (T47.2): what the training of the voice set; `None` = the defaults.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile: Option<VoiceProfile>,
    /// M47 (T47.3): the larger recognition model.
    pub accurate_stt: bool,
    /// M54: `stt-base` in `commands`; never together with `accurate_stt`.
    pub lighter_stt: bool,
    /// M49: "Smart answers" on a weak PC (off: commands only). Read only while `mode` is `None` (T54.1 migration).
    pub smart_answers: bool,
    /// T78.17: the person paused the download of the smart answers: only their button goes on with it, after a
    /// restart too.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub smart_paused: bool,
    /// T54.1 (DATA_MODEL.md 12.2 "С 0.81.0"): `mode`: `ai` or `commands`, on any PC. `None`: chosen by the PC —
    /// `commands` on a weak PC without "Smart answers", `ai` otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<VoiceMode>,
    /// T54.2: `sttKeepLoaded`: the recognition stays in the memory between commands. `None`: off in `commands`
    /// (it leaves after `COMMANDS_STT_UNLOAD_MS` without speech), on in `ai` (it leaves with the model).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stt_keep_loaded: Option<bool>,
    /// T54.6 (DATA_MODEL.md 13.1 "Удержание клавиши"): `hotkeyHold`: holding `hotkey` talks, releasing it ends
    /// the recording; a release before `hold::HOLD_TAP_MS` is the usual press. Off by default.
    pub hotkey_hold: bool,
    /// M51, D-60 (DATA_MODEL.md 12.4b): `speechLangs`: the main language of speech, then at most one more.
    pub speech_langs: Vec<String>,
    /// D-60: languages beyond the two were dropped on loading, and the user has not been told yet.
    pub speech_notice: bool,
    /// M51: `keepPhrases`: the phrase journal of this PC, off by default.
    pub keep_phrases: bool,
    /// T48.3b: `nameCheck`, off by default (docs/BLOCKERS.md).
    pub name_check: bool,
}

/// The settings of `voice.json`; `None` = there is no file, a new installation. T68.2: the voice of Aisana is the
/// default of a new installation only, a file from before it keeps the Piper voices.
fn read_settings(file: Option<&str>) -> VoiceSettings {
    let Some(value) = file.and_then(|t| serde_json::from_str::<serde_json::Value>(t).ok()) else { return VoiceSettings::default() };
    let named = value.get("replyEngine").is_some();
    let Ok(mut settings) = serde_json::from_value::<VoiceSettings>(value) else { return VoiceSettings::default() };
    if !named {
        settings.reply_engine = "piper".into();
    }
    settings
}

/// DATA_MODEL "Профиль голоса": what "Teach Aisana your voice" found.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceProfile {
    pub trained_at: String,
    pub noise_floor: f32,
    pub end_silence_ms: u32,
    pub kws_threshold: f32,
    pub corrections: Vec<Correction>,
    pub keep_recordings: bool,
    /// T48.3b: the name `kws_threshold` was found for; empty in a profile of the old name.
    #[serde(default)]
    pub wake_name: String,
    /// T48.3b: "train again?" is still to be shown, once.
    #[serde(default)]
    pub retrain_ask: bool,
}

/// The name of the wake word a profile of this version is trained on.
pub const WAKE_NAME: &str = "aisana";

impl VoiceProfile {
    /// T48.3b: the threshold found for the old name says nothing about the new one; the corrections stay.
    /// `true` when the profile changed.
    pub fn move_to_new_name(&mut self, default_threshold: f32) -> bool {
        if self.wake_name == WAKE_NAME {
            return false;
        }
        self.wake_name = WAKE_NAME.into();
        self.kws_threshold = default_threshold;
        self.retrain_ask = true;
        true
    }

    /// What the recording of a command takes from the profile.
    pub fn tuning(&self) -> crate::voice::endpoint::Tuning {
        crate::voice::endpoint::Tuning { noise_floor: self.noise_floor, end_silence_ms: self.end_silence_ms }
    }
}

/// What the recognition hears steadily wrong for this voice, and what was meant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Correction {
    pub heard: String,
    pub meant: String,
    pub lang: String,
}

impl VoiceSettings {
    /// The quiet time for the supervisor in ms; 0 when the model is kept loaded.
    pub fn unload_after_ms(&self) -> u64 {
        if self.keep_loaded {
            0
        } else {
            u64::from(self.unload_after_min) * 60_000
        }
    }
}

/// D-60: the most languages of speech at once: the main one and one more.
pub const MAX_SPEECH_LANGS: usize = 2;

/// M51: the languages Aisana understands by voice.
pub const SPEECH_LANGS: [&str; 11] = ["en", "zh", "hi", "es", "ar", "fr", "pt", "ru", "de", "ja", "kk"];

pub const DEFAULT_UNLOAD_MIN: u32 = 10;

/// T54.2: in `commands` the recognition leaves the memory this long after the last speech.
pub const COMMANDS_STT_UNLOAD_MS: u64 = 60_000;

/// T54.2: the recognition model of `commands`, by the measurement of T54.2 (docs/BLOCKERS.md, the table): the smallest
/// one whose share of correct commands is within 5 points of turbo on ru and en. Measured again 2026-12-11 (300
/// synthetic phrases, CPU, the agent's own text path, share of the phrases the table knows): base en 70 / ru 26 / kk 4,
/// small 72 / 26 / 2, turbo 76 / 41 / 11. Neither meets the rule on ru: the owner's fallback is small (190 MB).
pub const COMMANDS_STT: &str = "stt-small";
pub const MAX_UNLOAD_MIN: u32 = 240;

/// T43.2: three seconds are too few, the first one goes on the end of the answer.
pub const DEFAULT_FOLLOW_UP_SEC: u32 = 4;
pub const MIN_FOLLOW_UP_SEC: u32 = 2;
pub const MAX_FOLLOW_UP_SEC: u32 = 10;

/// 0 stays "off"; anything else is held within the limits (also what a hand-edited file says).
pub fn follow_up_sec(wanted: u32) -> u32 {
    if wanted == 0 { 0 } else { wanted.clamp(MIN_FOLLOW_UP_SEC, MAX_FOLLOW_UP_SEC) }
}

impl Default for VoiceSettings {
    fn default() -> Self {
        VoiceSettings {
            model: None,
            hotkey: vec!["ctrl".into(), "alt".into(), "space".into()],
            keep_loaded: false,
            unload_after_min: DEFAULT_UNLOAD_MIN,
            speak: false,
            follow_up_sec: DEFAULT_FOLLOW_UP_SEC,
            start_sound: true,
            speech_percent: crate::voice::speak::DEFAULT_SPEED,
            speech_voice: 0,
            reply_engine: "aisana".into(),
            reply_timbre: crate::voice::tts_ort::DEFAULT_TIMBRE.into(),
            reply_english_voice: "aisana".into(),
            reply_voices: Default::default(),
            phone_button: true,
            mic: None,
            light_stt: false,
            light_stt_chosen: false,
            profile: None,
            accurate_stt: false,
            lighter_stt: false,
            smart_answers: false,
            smart_paused: false,
            mode: None,
            stt_keep_loaded: None,
            hotkey_hold: false,
            speech_langs: Vec::new(),
            speech_notice: false,
            keep_phrases: false,
            // The measurement of T48.3b lost 4.2 points of catches, over the 3 the task allows: off until it is better.
            name_check: false,
        }
    }
}

// ---- Hardware (detection and the 12.2 rule live in `hardware.rs`) ------------------------------------------------

/// Where the PC's hardware comes from; tests give a fixed answer.
pub trait HardwareProbe: Send + Sync {
    fn probe(&self) -> HardwareInfo;
}

/// The real thing: DXGI for the video card, `sysinfo` for the RAM.
pub struct DetectProbe;

impl HardwareProbe for DetectProbe {
    fn probe(&self) -> HardwareInfo {
        detect_hardware()
    }
}

/// DATA_MODEL.md 12.2 through `hardware::recommend_model`.
pub fn recommend(hw: &HardwareInfo) -> ModelChoice {
    match hw.recommended_model() {
        "standard" => ModelChoice::Standard,
        _ => ModelChoice::Light,
    }
}
// ---- Plan of files ----------------------------------------------------------------------------------------------

/// The manifest entries one install needs: both runtimes, the chosen model, the speech model.
pub fn plan(manifest: &[ManifestEntry], model: ModelChoice, gpu: bool, light_stt: bool) -> Vec<&ManifestEntry> {
    plan_with(manifest, model, gpu, if light_stt { "stt-small" } else { "stt" })
}

/// `plan` with the recognition model named by its id (T47.3: `stt-accurate` too).
pub fn plan_with<'a>(manifest: &'a [ManifestEntry], model: ModelChoice, gpu: bool, stt: &str) -> Vec<&'a ManifestEntry> {
    let llm = match model {
        ModelChoice::Standard => "llm-standard",
        ModelChoice::Light => "llm-light",
        ModelChoice::Extended => "llm-extended",
    };
    ["llama-runtime", if gpu { "whisper-runtime-cuda" } else { "whisper-runtime" }, llm, stt].iter().filter_map(|id| manifest.iter().find(|e| e.id == *id)).collect()
}

fn url_file_name(url: &str) -> String {
    url.rsplit('/').next().unwrap_or("file").split('?').next().unwrap_or("file").to_string()
}

fn is_archive(e: &ManifestEntry) -> bool {
    e.kind == "runtime" || e.kind == "vosk" || e.id == SHERPA_RUNTIME
}

/// T64.5 (D-57): Vosk for Kazakh commands: its library and its model, both archives, only while `kk` is a language of
/// speech.
pub const VOSK_RUNTIME: &str = "vosk-runtime";
pub const VOSK_MODEL: &str = "vosk-model-kz";

/// T78.14: a file of the smart answers, not of the recognition.
fn is_smart(e: &ManifestEntry) -> bool {
    e.id == "llama-runtime" || e.kind == "llm"
}

/// The downloads: of voice control, of the smart answers, and (T80.19) of GigaAM beside a voice control that works.
#[derive(Clone, Copy)]
enum Job {
    Voice,
    Smart,
    Upgrade,
}

fn slot(st: &mut State, job: Job) -> &mut Option<Download> {
    match job {
        Job::Voice => &mut st.download,
        Job::Smart => &mut st.smart,
        Job::Upgrade => &mut st.upgrade,
    }
}

/// The bytes of a folder, all its files.
fn dir_bytes(dir: &Path) -> u64 {
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| match e.metadata() {
        Ok(m) if m.is_dir() => dir_bytes(&e.path()),
        Ok(m) => m.len(),
        Err(_) => 0,
    }).sum()
}

/// The folder of the unpacked Vosk model: the archive holds one folder, named as the model.
fn vosk_model_dir(unpacked: &Path) -> Option<PathBuf> {
    std::fs::read_dir(unpacked).ok()?.flatten().map(|e| e.path()).find(|p| p.join("am").is_dir() || p.join("conf").is_dir())
}

/// T56.3: the files of the recognition of ru and kk: the sherpa-onnx runtime of the wake word (shared with it), the
/// model and its symbols.
const SHERPA_RUNTIME: &str = "wake-runtime";
const SHERPA_FILES: [(&str, &str); 2] = [("stt-kkru", "model.int8.onnx"), ("stt-kkru-tokens", "tokens.txt")];
/// T80.19: GigaAM v4, which hears the languages of `GIGAAM_LANGS`: encoder, decoder, joiner and symbols. The worker
/// of `stt-kkru` runs it, and `stt-kkru` stays on the disk to hear in its place should one of these be lost.
const GIGAAM_FILES: [(&str, &str); 4] =
    [("stt-gigaam-encoder", "encoder.int8.onnx"), ("stt-gigaam-decoder", "decoder.onnx"), ("stt-gigaam-joiner", "joiner.onnx"), ("stt-gigaam-tokens", "tokens.txt")];

fn is_gigaam(e: &ManifestEntry) -> bool {
    GIGAAM_FILES.iter().any(|f| f.0 == e.id)
}

/// Whether the recognition model of this file hears `lang`.
fn hears(e: &ManifestEntry, lang: &str) -> bool {
    if is_gigaam(e) {
        GIGAAM_LANGS.contains(&lang)
    } else if e.kind == "stt-sherpa" {
        SHERPA_LANGS.contains(&lang)
    } else {
        e.kind == "stt" && !SHERPA_LANGS.contains(&lang)
    }
}

/// Where a finished entry lives: a runtime folder or a model file.
fn target_of(root: &Path, e: &ManifestEntry) -> PathBuf {
    let short = || e.sha256[..8.min(e.sha256.len())].to_ascii_lowercase();
    if let Some((_, name)) = SHERPA_FILES.iter().find(|f| f.0 == e.id) {
        // Upstream names them `model.int8.onnx` and `vocab.txt`: they get a folder of their own.
        root.join("models").join("stt-kkru").join(name)
    } else if let Some((_, name)) = GIGAAM_FILES.iter().find(|f| f.0 == e.id) {
        root.join("models").join("gigaam-v4").join(name)
    } else if e.id == SHERPA_RUNTIME {
        // Where the wake word keeps it (`wake::Files`).
        root.join("wake").join(format!("runtime-{}", short()))
    } else if e.kind == "vision" {
        // Both projectors are called `mmproj-F16.gguf` upstream: the id keeps them apart.
        root.join("models").join(format!("{}-{}", e.id, url_file_name(&e.url)))
    } else if is_archive(e) {
        root.join("runtime").join(format!("{}-{}", e.id, short()))
    } else {
        root.join("models").join(url_file_name(&e.url))
    }
}

fn is_present(root: &Path, e: &ManifestEntry) -> bool {
    let t = target_of(root, e);
    if e.id == SHERPA_RUNTIME {
        t.join(crate::voice::wake::RUNTIME_DONE).is_file()
    } else if is_archive(e) {
        t.is_dir()
    } else {
        // T56 step 2: the model of ru and kk is longer than published by the metadata appended to it.
        let added = if e.id == SHERPA_FILES[0].0 { crate::voice::stt_engine::metadata_suffix(&crate::voice::stt_engine::KKRU_METADATA).len() as u64 } else { 0 };
        std::fs::metadata(&t).map(|m| m.len() == e.size + added).unwrap_or(false)
    }
}

/// T80.20: a model file that is there and is not what was published. The model of ru and kk has its metadata appended
/// after the download: only the published length is compared.
fn is_damaged(root: &Path, e: &ManifestEntry) -> bool {
    let path = target_of(root, e);
    path.is_file() && super::download::sha256_start(&path, e.size).map_or(true, |found| found != e.sha256.to_ascii_lowercase())
}

fn remove_model(path: &Path) -> Result<(), String> {
    std::fs::remove_file(path).or_else(|err| if err.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(err.to_string()) })
}

/// Where a file of the manifest is downloaded to; an archive is unpacked from there into `target_of`.
fn download_file(root: &Path, e: &ManifestEntry) -> PathBuf {
    if is_archive(e) {
        root.join("downloads").join(url_file_name(&e.url))
    } else {
        target_of(root, e)
    }
}
/// T38.4: how many bytes of a file of the manifest are still to come: none when it is there, its size less what the
/// partial download holds otherwise.
fn left_of(root: &Path, e: &ManifestEntry) -> u64 {
    if is_present(root, e) {
        return 0;
    }
    let file = download_file(root, e);
    let got = |p: &Path| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
    e.size.saturating_sub(got(&file).max(got(&super::download::part_path(&file))))
}

/// Finds `name` inside `dir` (archives may keep the executables in a sub-folder).
pub fn find_file(dir: &Path, name: &str) -> Option<PathBuf> {
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let p = entry.path();
        if p.is_dir() {
            if let Some(f) = find_file(&p, name) {
                return Some(f);
            }
        } else if p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name)) {
            return Some(p);
        }
    }
    None
}

pub fn default_root() -> PathBuf {
    crate::migrate::data_dir("ai")
}

// ---- Layers on the video card ------------------------------------------------------------------------------------

/// Where "this model runs on the processor on this card" is kept (`config.json`, `ai.gpuLayers`).
pub trait LayerMemory: Send + Sync {
    fn load(&self) -> Option<GpuLayers>;
    fn save(&self, value: Option<GpuLayers>);
}

/// Remembers nothing (the examples).
pub struct NoLayerMemory;

impl LayerMemory for NoLayerMemory {
    fn load(&self) -> Option<GpuLayers> {
        None
    }
    fn save(&self, _: Option<GpuLayers>) {}
}

/// The video card as the memory of the layers knows it: another card (or another amount of memory) forgets it.
pub fn gpu_key(hw: &HardwareInfo) -> String {
    format!("{}|{:.1}", hw.gpu.as_deref().unwrap_or(""), hw.vram_gb.unwrap_or(0.0))
}

fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

// ---- Service ----------------------------------------------------------------------------------------------------

type Emit = Arc<dyn Fn(VoiceStatus) + Send + Sync>;

struct Download {
    cancel: Arc<AtomicBool>,
    progress: Progress,
    join: Option<tokio::task::JoinHandle<()>>,
}

struct State {
    settings: VoiceSettings,
    download: Option<Download>,
    /// T78.14: the download of the smart answers; voice control works meanwhile, so `state` knows nothing of it.
    smart: Option<Download>,
    /// Why the download of the smart answers stopped; shown as `error` while voice control goes on.
    smart_error: Option<String>,
    /// T80.19: the download of GigaAM beside a voice control that works, and why it stopped.
    upgrade: Option<Download>,
    upgrade_error: Option<String>,
    /// The languages of speech the supervisor was pointed at (`follow_language`).
    heard_as: Vec<String>,
    last_error: Option<String>,
    /// The hotkey could not be registered (taken by another program): shown in the status, voice control still works.
    hotkey_error: Option<String>,
}

/// T80.8: every trouble of the voice in one line: a taken shortcut is said under the shortcut also while something else
/// is wrong.
fn errors_of(troubles: [Option<String>; 4]) -> Option<String> {
    let said = troubles.into_iter().flatten().collect::<Vec<_>>().join("; ");
    (!said.is_empty()).then_some(said)
}

struct Inner {
    root: PathBuf,
    settings_path: PathBuf,
    manifest: Vec<ManifestEntry>,
    hardware: Arc<dyn HardwareProbe>,
    /// The video card does not change while the agent runs: asked once (the DXGI query is slow on a busy card).
    hardware_cache: std::sync::OnceLock<HardwareInfo>,
    mics: Arc<dyn Fn() -> Vec<String> + Send + Sync>,
    downloader: Downloader,
    supervisor: Supervisor,
    layers: Arc<dyn LayerMemory>,
    emit: Emit,
    screen_help: ScreenHelp,
    language: Arc<dyn Fn() -> String + Send + Sync>,
    state: Mutex<State>,
    /// "Remove voice control" is running: a download that ends now turns nothing on.
    removing: AtomicBool,
    /// The percent of a running download of the Screen help package, `IDLE` when none runs.
    vision_percent: AtomicU8,
}

const IDLE: u8 = u8::MAX;

/// The Screen help package as the settings page shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct VisionPack {
    pub installed: bool,
    pub size: u64,
    pub percent: Option<u8>,
}

/// Ends the "a download runs" mark, also when the download is abandoned.
struct Downloading<'a>(&'a AtomicU8);

impl Drop for Downloading<'_> {
    fn drop(&mut self) {
        self.0.store(IDLE, Ordering::SeqCst);
    }
}

#[derive(Clone)]
pub struct VoiceService {
    inner: Arc<Inner>,
    handle: tokio::runtime::Handle,
}

pub struct VoiceDeps {
    pub root: PathBuf,
    /// `voice.json` in the config directory.
    pub settings_path: PathBuf,
    pub manifest: Vec<ManifestEntry>,
    pub hardware: Arc<dyn HardwareProbe>,
    pub mics: Arc<dyn Fn() -> Vec<String> + Send + Sync>,
    pub downloader: Downloader,
    pub layers: Arc<dyn LayerMemory>,
    /// Called after every change (the window event `voice-status`).
    pub emit: Emit,
    /// Whether Screen help is switched on (`config.voice.context.enabled`): only then the model server loads the projector.
    pub screen_help: ScreenHelp,
    /// The language of the interface: the language of speech while none is chosen.
    pub language: Arc<dyn Fn() -> String + Send + Sync>,
}

/// Asks whether Screen help is switched on.
pub type ScreenHelp = Arc<dyn Fn() -> bool + Send + Sync>;

impl VoiceService {
    pub fn new(handle: tokio::runtime::Handle, deps: VoiceDeps) -> std::io::Result<VoiceService> {
        let file = match crate::userfile::read(&deps.settings_path) {
            crate::userfile::Read::Bytes(bytes) => {
                if serde_json::from_slice::<VoiceSettings>(&bytes).is_err() {
                    crate::userfile::keep_broken_copy(&deps.settings_path);
                }
                String::from_utf8(bytes).ok()
            }
            crate::userfile::Read::Missing => None,
            crate::userfile::Read::Unopened(_) => {
                crate::userfile::unread(&deps.settings_path, &VoiceSettings::default());
                None
            }
        };
        let mut settings = read_settings(file.as_deref());
        let config_dir = deps.settings_path.parent().map(Path::to_path_buf).unwrap_or_default();
        let threshold = crate::voice::wake::WakeSettings::load(&config_dir).sensitivity.spellings()[0].2;
        let mut moved = settings.profile.as_mut().is_some_and(|p| p.move_to_new_name(threshold));
        // D-60: an earlier version allowed three: the main one and the first more stay, and the user is told once.
        if settings.speech_langs.len() > MAX_SPEECH_LANGS {
            settings.speech_langs.truncate(MAX_SPEECH_LANGS);
            settings.speech_notice = true;
            moved = true;
        }
        let supervisor = Supervisor::new(handle.clone())?;
        let svc = VoiceService {
            inner: Arc::new(Inner {
                root: deps.root,
                settings_path: deps.settings_path,
                manifest: deps.manifest,
                hardware: deps.hardware,
                hardware_cache: std::sync::OnceLock::new(),
                mics: deps.mics,
                downloader: deps.downloader,
                supervisor,
                layers: deps.layers,
                emit: deps.emit,
                screen_help: deps.screen_help,
                language: deps.language,
                removing: AtomicBool::new(false),
                state: Mutex::new(State { settings, download: None, smart: None, smart_error: None, upgrade: None, upgrade_error: None, heard_as: Vec::new(), last_error: None, hotkey_error: None }),
                vision_percent: AtomicU8::new(IDLE),
            }),
            handle,
        };
        // The card could not take the model: remembered, so that the next start goes to the processor at once.
        let weak = Arc::downgrade(&svc.inner);
        svc.inner.supervisor.set_cpu_fallback_hook(Arc::new(move |model: &Path| {
            let Some(inner) = weak.upgrade() else { return };
            let hw = inner.hardware_cache.get_or_init(|| inner.hardware.probe());
            inner.layers.save(Some(GpuLayers { model: file_name(model), gpu: gpu_key(hw), layers: 0 }));
        }));
        // T80.20: a file of GigaAM that does not open is removed when it is not what was published: the recognition of
        // the commands works on, and the download is offered again.
        let weak = Arc::downgrade(&svc.inner);
        let handle = svc.handle.clone();
        svc.inner.supervisor.set_gigaam_lost_hook(Arc::new(move || {
            let Some(inner) = weak.upgrade() else { return };
            let svc = VoiceService { inner, handle: handle.clone() };
            handle.spawn_blocking(move || svc.drop_damaged_gigaam());
        }));
        if moved {
            svc.save_settings();
        }
        svc.configure_supervisor();
        // Every supervisor state change reaches the window.
        let watcher = svc.clone();
        let mut rx = svc.inner.supervisor.subscribe();
        svc.handle.spawn(async move {
            while rx.changed().await.is_ok() {
                watcher.emit();
            }
        });
        Ok(svc)
    }

    pub fn supervisor(&self) -> &Supervisor {
        &self.inner.supervisor
    }

    fn hardware(&self) -> HardwareInfo {
        self.inner.hardware_cache.get_or_init(|| self.inner.hardware.probe()).clone()
    }

    fn model(&self) -> ModelChoice {
        let chosen = self.inner.state.lock().unwrap().settings.model;
        chosen.unwrap_or_else(|| recommend(&self.hardware()))
    }

    /// The GPU build of `whisper-server` (cuBLAS) for an NVIDIA card with at least 2 GB; otherwise the CPU build.
    /// M54 (DATA_MODEL 12.2): in `commands` the recognition stays on the processor, the CUDA context alone takes about
    /// 1 GB; the card serves it there only when "More accurate (more memory)" is on.
    fn whisper_gpu(&self) -> bool {
        let card = self.inner.manifest.iter().any(|e| e.id == "whisper-runtime-cuda") && self.hardware().whisper_gpu();
        card && (!self.speech_commands() || self.inner.state.lock().unwrap().settings.accurate_stt)
    }

    /// T29.P2: the recognition model in use. A choice made by hand wins. Without one the small model serves a PC whose
    /// recognition runs on the processor; when only the other model is on the disk it stays, nothing is fetched by itself.
    fn light_stt(&self) -> bool {
        let (chosen, light) = {
            let st = self.inner.state.lock().unwrap();
            (st.settings.light_stt_chosen, st.settings.light_stt)
        };
        // `light` without the mark: written before the mark existed, when only a hand could set it.
        if chosen || light {
            return light;
        }
        let entry = |id: &str| self.inner.manifest.iter().find(|e| e.id == id);
        let on_disk = |id: &str| entry(id).is_some_and(|e| is_present(&self.inner.root, e));
        if entry("stt-small").is_none() {
            return false;
        }
        let wanted = !self.whisper_gpu();
        let (this, other) = if wanted { ("stt-small", "stt") } else { ("stt", "stt-small") };
        if !on_disk(this) && on_disk(other) {
            !wanted
        } else {
            wanted
        }
    }

    /// Screen help was switched on or off: when the projector of the model server changes, that server is stopped and the
    /// next request starts it with the new set.
    pub async fn apply_screen_help(&self) {
        let cfg = self.supervisor_config();
        if self.inner.supervisor.projector() == cfg.as_ref().and_then(|c| c.mmproj.clone()) {
            return;
        }
        self.inner.supervisor.configure(cfg);
        self.inner.supervisor.stop_llm().await;
    }

    /// Recognition runs on the video card here: fast enough to follow a meeting while it runs.
    pub fn recognition_on_gpu(&self) -> bool {
        self.whisper_gpu()
    }

    /// The folder of the AI package, the list of its files and the downloader (the wake word uses the same ones).
    pub fn package(&self) -> (PathBuf, Vec<ManifestEntry>, Downloader) {
        (self.inner.root.clone(), self.inner.manifest.clone(), self.inner.downloader.clone())
    }

    /// The microphone chosen in the settings; `None` = the default one of Windows.
    pub fn microphone(&self) -> Option<String> {
        self.inner.state.lock().unwrap().settings.mic.clone()
    }

    /// T56: the languages of speech: the chosen ones, else the language of the interface.
    pub fn speech_langs(&self) -> Vec<String> {
        let chosen = self.inner.state.lock().unwrap().settings.speech_langs.clone();
        if chosen.is_empty() {
            vec![(self.inner.language)()]
        } else {
            chosen
        }
    }

    fn entry(&self, id: &str) -> Option<&ManifestEntry> {
        self.inner.manifest.iter().find(|e| e.id == id)
    }

    /// T56.3 (DATA_MODEL.md 12.2): the files of the recognition of ru and kk, when a language of speech needs them.
    fn sherpa_entries(&self) -> Option<[&ManifestEntry; 3]> {
        self.speech_langs().iter().any(|l| SHERPA_LANGS.contains(&l.as_str()) || GIGAAM_LANGS.contains(&l.as_str())).then_some(())?;
        Some([self.entry(SHERPA_RUNTIME)?, self.entry(SHERPA_FILES[0].0)?, self.entry(SHERPA_FILES[1].0)?])
    }

    /// T80.19: the files of GigaAM v4, when a language of speech is one it hears.
    fn gigaam_entries(&self) -> Option<[&ManifestEntry; 4]> {
        self.speech_langs().iter().any(|l| GIGAAM_LANGS.contains(&l.as_str())).then_some(())?;
        self.sherpa_entries()?;
        let [encoder, decoder, joiner, tokens] = GIGAAM_FILES.map(|f| self.entry(f.0));
        Some([encoder?, decoder?, joiner?, tokens?])
    }

    /// T80.19: voice control works on the recognition of before and nothing but GigaAM is missing: it is offered, and
    /// its download leaves voice control on.
    fn upgrade_only(&self) -> bool {
        self.gigaam_entries().is_some_and(|g| !g.iter().all(|e| is_present(&self.inner.root, e)))
            && self.speech_any()
            && !self.lacks_more_than_gigaam()
    }

    fn lacks_more_than_gigaam(&self) -> bool {
        !self.listed() || self.needed().iter().any(|e| !is_gigaam(e) && !is_present(&self.inner.root, e))
    }

    /// T64.5: the library and the model of Vosk, when Kazakh is a language of speech and the manifest lists them.
    fn vosk_entries(&self) -> Option<[&ManifestEntry; 2]> {
        self.speech_langs().iter().any(|l| l == "kk").then_some(())?;
        Some([self.entry(VOSK_RUNTIME)?, self.entry(VOSK_MODEL)?])
    }

    /// T56.3: the whisper model the languages of speech need; `None` when sherpa-onnx hears them all. English alone
    /// is heard by the small model in both modes (the lighter one by choice); any other language as before M56.
    fn whisper_id(&self) -> Option<&'static str> {
        let sherpa = self.sherpa_entries().is_some();
        let others: Vec<String> = self.speech_langs().into_iter().filter(|l| !(sherpa && SHERPA_LANGS.contains(&l.as_str()))).collect();
        if others.is_empty() {
            return None;
        }
        if others.iter().all(|l| l == "en") {
            let lighter = self.speech_commands() && self.inner.state.lock().unwrap().settings.lighter_stt;
            if let Some(id) = [if lighter { "stt-base" } else { "stt-small" }, "stt-small"].into_iter().find(|id| self.entry(id).is_some()) {
                return Some(id);
            }
        }
        Some(self.stt_id())
    }

    /// The files of the chosen settings, in the order of `plan_with`, then those of ru and kk.
    fn files(&self) -> Vec<&ManifestEntry> {
        let whisper = self.whisper_id();
        let mut files = plan_with(&self.inner.manifest, self.model(), self.whisper_gpu(), whisper.unwrap_or_default());
        if whisper.is_none() {
            files.retain(|e| !e.id.starts_with("whisper-runtime"));
        }
        files.extend(self.sherpa_entries().into_iter().flatten());
        files.extend(self.gigaam_entries().into_iter().flatten());
        files.extend(self.vosk_entries().into_iter().flatten());
        files
    }

    /// Whether the list of the manifest names everything `files` asks for.
    fn listed(&self) -> bool {
        let expected = 2 + if self.whisper_id().is_some() { 2 } else { 0 } + if self.sherpa_entries().is_some() { 3 } else { 0 } + if self.gigaam_entries().is_some() { 4 } else { 0 } + if self.vosk_entries().is_some() { 2 } else { 0 };
        self.files().len() == expected
    }
    /// T54.1: the mode `commands`: the model is neither downloaded nor started (a downloaded one stays on the disk).
    pub fn commands_only(&self) -> bool {
        self.mode() == VoiceMode::Commands
    }

    /// T54.2: the quiet time of the supervisor in ms. In `commands` (only the recognition runs) it leaves the memory a
    /// minute after the last speech unless `sttKeepLoaded` or "Keep the model loaded" is on.
    pub fn quiet_ms(&self) -> u64 {
        let commands = self.speech_commands();
        let st = self.inner.state.lock().unwrap();
        if commands && !st.settings.keep_loaded && !st.settings.stt_keep_loaded.unwrap_or(false) {
            COMMANDS_STT_UNLOAD_MS
        } else {
            st.settings.unload_after_ms()
        }
    }

    /// The mode the user chose (or the one of this kind of PC).
    fn chosen_mode(&self) -> VoiceMode {
        let weak = self.hardware().weak();
        self.inner.state.lock().unwrap().settings.mode_for(weak)
    }

    /// Which recognition is wanted follows the choice, not what is on the disk: it must not be fetched twice.
    fn speech_commands(&self) -> bool {
        self.chosen_mode() == VoiceMode::Commands
    }

    /// T54.1: the mode in force on this PC. T78.14: where the recognition is there and the model is not, the commands
    /// work: the smart answers begin when their download has ended.
    pub fn mode(&self) -> VoiceMode {
        let chosen = self.chosen_mode();
        if chosen == VoiceMode::Ai && !self.smart_ready() && self.speech_any() {
            VoiceMode::Commands
        } else {
            chosen
        }
    }

    fn speech_any(&self) -> bool {
        let (whisper, sherpa) = self.speech_on_disk();
        whisper.is_some() || sherpa.is_some()
    }

    /// T78.14: what the smart answers need: the model and the program that runs it.
    fn smart_files(&self) -> Vec<&ManifestEntry> {
        self.files().into_iter().filter(|e| is_smart(e)).collect()
    }

    fn smart_ready(&self) -> bool {
        let files = self.smart_files();
        !files.is_empty() && files.iter().all(|e| is_present(&self.inner.root, e))
    }

    /// What has to be on the disk: `files` without the model and its program in commands-only mode.
    fn needed(&self) -> Vec<&ManifestEntry> {
        let only = self.commands_only();
        self.files().into_iter().filter(|e| !(only && is_smart(e))).collect()
    }

    /// T47.3: the larger recognition model needs the recognition on a video card with this much memory.
    pub const ACCURATE_STT_VRAM_GB: f64 = 6.0;

    /// T47.3: the larger recognition model can be offered on this PC.
    fn accurate_ok(&self) -> bool {
        self.inner.manifest.iter().any(|e| e.id == "stt-accurate") && self.whisper_gpu() && self.hardware().vram_gb.is_some_and(|v| v >= Self::ACCURATE_STT_VRAM_GB)
    }

    /// The recognition model in use: the small one, the larger one (T47.3) or the usual one. T54.2: in `commands` the
    /// light one of `COMMANDS_STT`, or the usual one (turbo) when "More accurate" is on.
    fn stt_id(&self) -> &'static str {
        if self.speech_commands() {
            let (accurate, lighter) = {
                let st = self.inner.state.lock().unwrap();
                (st.settings.accurate_stt, st.settings.lighter_stt)
            };
            let has = |id: &str| self.inner.manifest.iter().any(|e| e.id == id);
            let light = if lighter { ["stt-base", COMMANDS_STT] } else { [COMMANDS_STT, "stt-base"] };
            return if accurate { "stt" } else { light.into_iter().find(|id| has(id)).unwrap_or("stt") };
        }
        if self.light_stt() {
            return "stt-small";
        }
        let wanted = self.inner.state.lock().unwrap().settings.accurate_stt;
        if wanted && self.accurate_ok() {
            "stt-accurate"
        } else {
            "stt"
        }
    }

    /// Everything the settings ask for is on the disk.
    fn complete(&self) -> bool {
        self.listed() && self.needed().iter().all(|e| is_present(&self.inner.root, e))
    }

    fn there(&self, id: &str) -> Option<&ManifestEntry> {
        self.entry(id).filter(|e| is_present(&self.inner.root, e))
    }

    /// The speech models that can be used now: the wanted ones, else what is on the disk already. An update that
    /// wants other models must not turn voice control off before they are downloaded.
    fn speech_on_disk(&self) -> (Option<(&ManifestEntry, &ManifestEntry)>, Option<[&ManifestEntry; 3]>) {
        let sherpa = self.sherpa_entries().filter(|s| s.iter().all(|e| is_present(&self.inner.root, e)));
        let runtime = [self.whisper_gpu().then_some("whisper-runtime-cuda"), Some("whisper-runtime"), Some("whisper-runtime-cuda")].into_iter().flatten().find_map(|id| self.there(id));
        let wanted = self.whisper_id();
        // Nothing of whisper is wanted and sherpa-onnx is there: whisper stays away.
        let whisper = if wanted.is_none() && sherpa.is_some() {
            None
        } else {
            let model = [wanted, Some(self.stt_id()), Some("stt-small"), Some("stt"), Some("stt-base")].into_iter().flatten().find_map(|id| self.there(id));
            runtime.zip(model)
        };
        (whisper, sherpa)
    }

    /// The model of the AI and its runtime are there, or not needed.
    fn llm_on_disk(&self) -> bool {
        self.commands_only() || self.smart_ready()
    }

    /// Voice control works: with the wanted files, or with those that were there.
    fn installed(&self) -> bool {
        if self.complete() {
            return true;
        }
        let (whisper, sherpa) = self.speech_on_disk();
        self.llm_on_disk() && (whisper.is_some() || sherpa.is_some())
    }

    /// Points the supervisor at the installed files (or at nothing).
    fn configure_supervisor(&self) {
        let langs = self.speech_langs();
        self.inner.state.lock().unwrap().heard_as = langs;
        let cfg = self.supervisor_config();
        self.inner.supervisor.configure(cfg);
        self.inner.supervisor.set_recognition_after(self.settings().unload_after_ms());
    }

    fn supervisor_config(&self) -> Option<SupervisorConfig> {
        if !self.installed() {
            return None;
        }
        let files = self.files();
        let root = &self.inner.root;
        let commands_only = self.commands_only();
        let program = files.iter().find(|e| e.id == "llama-runtime").and_then(|e| find_file(&target_of(root, e), "llama-server.exe"));
        // T78.14: the commands work before the model and its program are downloaded.
        let llama_exe = if commands_only { program.unwrap_or_default() } else { program? };
        let unload_after_ms = self.quiet_ms();
        let llama_model = target_of(root, files.iter().find(|e| e.kind == "llm")?);
        // About 0.8 GB of memory: loaded only while Screen help is switched on (T29.P2).
        let mmproj = self.vision_entry().filter(|e| (self.inner.screen_help)() && is_present(root, e)).map(|e| target_of(root, e));
        let (whisper, sherpa) = self.speech_on_disk();
        let whisper_gpu = whisper.is_some_and(|w| w.0.id == "whisper-runtime-cuda");
        let (whisper_exe, whisper_model) = match whisper {
            Some((runtime, model)) => (find_file(&target_of(root, runtime), "whisper-server.exe")?, target_of(root, model)),
            None => Default::default(),
        };
        let gigaam = self.gigaam_entries().filter(|g| g.iter().all(|e| is_present(root, e))).and_then(|g| target_of(root, g[0]).parent().map(Path::to_path_buf));
        let kazakh = self.speech_langs().iter().any(|l| l == "kk");
        let sherpa = match sherpa {
            Some([runtime, model, tokens]) => Some(SherpaStt {
                exe: std::env::current_exe().ok()?,
                library: find_file(&target_of(root, runtime), "sherpa-onnx-c-api.dll")?,
                model: target_of(root, model),
                tokens: target_of(root, tokens),
                gigaam,
                kazakh,
            }),
            None => None,
        };
        let vosk = self.vosk_config();
        let ngl = self.gpu_layers(&llama_model, mmproj.as_deref(), whisper_gpu);
        Some(SupervisorConfig {
            llama_exe,
            llama_model,
            mmproj,
            ngl,
            whisper_exe,
            whisper_model,
            unload_after_ms,
            whisper_gpu,
            commands_only,
            no_card: self.hardware().integrated(),
            sherpa,
            vosk,
        })
    }

    /// T64.5: what the worker of Vosk starts with, when Kazakh is a language of speech and its files are all there. The
    /// grammar is written beside them from the table of Kazakh phrases (the same text the matcher reads).
    fn vosk_config(&self) -> Option<VoskStt> {
        let [runtime, model] = self.vosk_entries().filter(|v| v.iter().all(|e| is_present(&self.inner.root, e)))?;
        let root = &self.inner.root;
        let grammar = root.join("vosk").join("grammar.json");
        let text = crate::voice::vosk_engine::grammar_json(&crate::voice::kk_grammar::phrases(crate::voice::host::table_text("kk")));
        if std::fs::read_to_string(&grammar).ok().as_deref() != Some(text.as_str()) {
            std::fs::create_dir_all(grammar.parent()?).ok()?;
            std::fs::write(&grammar, &text).ok()?;
        }
        Some(VoskStt { exe: std::env::current_exe().ok()?, library: find_file(&target_of(root, runtime), "libvosk.dll")?, model: vosk_model_dir(&target_of(root, model))?, grammar })
    }
    /// `-ngl` for this model on this card: what was remembered after a failed start, else the share that fits (T28.1).
    /// M49: built-in graphics gets nothing, the model runs on the processor.
    fn gpu_layers(&self, model: &Path, mmproj: Option<&Path>, whisper_gpu: bool) -> u32 {
        let hw = self.hardware();
        if hw.integrated() {
            return 0;
        }
        if let Some(kept) = self.inner.layers.load() {
            if kept.model == file_name(model) && kept.gpu == gpu_key(&hw) {
                return kept.layers;
            }
            // Another model or another video card: try the card again.
            self.inner.layers.save(None);
        }
        let size = |p: &Path| std::fs::metadata(p).map_or(0, |m| m.len());
        let count = gpu::gguf_layer_count(model).unwrap_or(gpu::DEFAULT_LAYER_COUNT);
        gpu::gpu_layers(hw.vram_gb, whisper_gpu, size(model), mmproj.map_or(0, size), count)
    }

    /// `Download again` of a damaged model file (T28.2): removes what the failure names and fetches it once more.
    pub async fn redownload(&self) -> Result<VoiceStatus, String> {
        let broken: Vec<Failure> = [Server::Llm, Server::Stt]
            .iter()
            .filter_map(|s| self.inner.supervisor.failure_of(*s))
            .filter(|f| f.reason == Reason::ModelFile)
            .collect();
        if broken.is_empty() {
            return Err("No damaged model file".into());
        }
        self.inner.supervisor.stop().await;
        if !self.listed() {
            return Err("The voice package list is incomplete".into());
        }
        let had_smart = self.smart_ready();
        let mut vision = false;
        for failure in &broken {
            let line = failure.detail.to_ascii_lowercase();
            // T80.20: the files are found by what they are for: their number depends on the languages of speech.
            let entries = match failure.server {
                // The projector of Screen help names itself in the line; anything else is the model.
                Server::Llm if ["mmproj", "multimodal", "clip"].iter().any(|n| line.contains(n)) => {
                    vision = true;
                    self.vision_entry().cloned().into_iter().collect()
                }
                Server::Llm => self.files().into_iter().find(|e| e.kind == "llm").cloned().into_iter().collect(),
                Server::Stt => self.broken_speech_files().await,
            };
            for e in entries {
                remove_model(&target_of(&self.inner.root, &e))?;
            }
        }
        self.inner.supervisor.retry().await;
        if vision {
            self.install_vision().await?;
        }
        // A damaged model is fetched as the button fetches it: the commands work meanwhile.
        if had_smart && !self.smart_ready() && self.chosen_mode() == VoiceMode::Ai {
            self.start_smart();
        }
        // T80.19: a damaged model fetched again is not the moment to bring GigaAM as well.
        if self.upgrade_only() {
            self.configure_supervisor();
            self.emit();
            return Ok(self.status());
        }
        Ok(self.enable())
    }

    /// T80.20: the files to fetch again after the recognition failed on a model: of the recognition that hears first,
    /// and of GigaAM, those that are not what was published; none found so, the model of that recognition.
    async fn broken_speech_files(&self) -> Vec<ManifestEntry> {
        let first: Vec<ManifestEntry> = match self.sherpa_entries() {
            Some([_, model, tokens]) => vec![model.clone(), tokens.clone()],
            None => self.files().into_iter().filter(|e| e.kind == "stt").cloned().collect(),
        };
        let all: Vec<ManifestEntry> = first.iter().cloned().chain(self.gigaam_entries().into_iter().flatten().cloned()).collect();
        let root = self.inner.root.clone();
        let mut broken = self.handle.spawn_blocking(move || all.into_iter().filter(|e| is_damaged(&root, e)).collect::<Vec<_>>()).await.unwrap_or_default();
        if !broken.iter().any(|e| first.iter().any(|f| f.id == e.id)) {
            broken.extend(first.into_iter().take(1));
        }
        broken
    }

    /// T80.20: removes the files of GigaAM that are there and are not what was published: the worker could not open
    /// one of them.
    fn drop_damaged_gigaam(&self) {
        let root = &self.inner.root;
        let mut removed = false;
        for e in self.gigaam_entries().into_iter().flatten().filter(|e| is_damaged(root, e)) {
            tracing::warn!(target: "voice", "a file of GigaAM is damaged, it is offered for download again: {}", e.id);
            removed |= remove_model(&target_of(root, e)).is_ok();
        }
        if removed {
            self.emit();
        }
    }

    /// The projector of the optional Screen help package for the chosen model (DATA_MODEL.md 13.3).
    pub fn vision_entry(&self) -> Option<&ManifestEntry> {
        let id = match self.model() {
            ModelChoice::Standard => "mmproj-standard",
            ModelChoice::Light => "mmproj-light",
            ModelChoice::Extended => "mmproj-extended",
        };
        self.inner.manifest.iter().find(|e| e.id == id)
    }

    /// The package for the settings page: on the disk, its size, and how far a running download is.
    pub fn vision_pack(&self) -> VisionPack {
        let percent = self.inner.vision_percent.load(Ordering::SeqCst);
        VisionPack { installed: self.vision_installed(), size: self.vision_entry().map_or(0, |e| e.size), percent: (percent != IDLE).then_some(percent) }
    }

    /// Deletes the package (the model file only; voice control stays). The server restarts without it at the next request.
    pub async fn remove_vision(&self) -> Result<(), String> {
        if self.inner.vision_percent.load(Ordering::SeqCst) != IDLE {
            return Err("The Screen help package is being downloaded".into());
        }
        let entry = self.vision_entry().cloned().ok_or("The Screen help package is not available")?;
        // The running server holds the file.
        self.inner.supervisor.stop().await;
        let path = target_of(&self.inner.root, &entry);
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("Cannot delete the package: {e}")),
        }
        self.configure_supervisor();
        Ok(())
    }

    /// Whether the Screen help package is on the disk.
    pub fn vision_installed(&self) -> bool {
        self.vision_entry().is_some_and(|e| is_present(&self.inner.root, e))
    }

    /// Downloads the Screen help package (after the user agreed to it) and restarts the model server with it.
    pub async fn install_vision(&self) -> Result<(), String> {
        self.install_vision_with(&mut |_| {}).await
    }

    /// `install_vision` that reports how far the download is, in percent (T29.2: the island shows it).
    pub async fn install_vision_with(&self, percent: &mut (dyn FnMut(u8) + Send)) -> Result<(), String> {
        let entry = self.vision_entry().cloned().ok_or("The Screen help package is not available")?;
        if !is_present(&self.inner.root, &entry) {
            // One download at a time: the settings page and a spoken "yes" would write the same file.
            if self.inner.vision_percent.compare_exchange(IDLE, 0, Ordering::SeqCst, Ordering::SeqCst).is_err() {
                return Err("The Screen help package is being downloaded already".into());
            }
            let _running = Downloading(&self.inner.vision_percent);
            let dest = target_of(&self.inner.root, &entry);
            let cancel = AtomicBool::new(false);
            let total = entry.size.max(1);
            percent(0);
            let shared = &self.inner.vision_percent;
            self.inner
                .downloader
                .fetch(&entry, &dest, &cancel, &mut |done| {
                    let p = (done.saturating_mul(100) / total).min(100) as u8;
                    shared.store(p, Ordering::SeqCst);
                    percent(p)
                })
                .await
                .map_err(|e| e.to_string())?;
        }
        // The server loads the projector at its start: the running one is stopped, the next request starts it again.
        self.configure_supervisor();
        self.inner.supervisor.stop().await;
        Ok(())
    }

    /// How answers are read now.
    pub fn speech_style(&self) -> crate::voice::speak::Style {
        let st = self.inner.state.lock().unwrap();
        crate::voice::speak::Style { speed: st.settings.speech_percent, voice: st.settings.speech_voice }
    }

    /// T33.1: the chosen engine of the answers and the chosen neural voices.
    pub fn reply_settings(&self) -> crate::voice::piper_host::ReplySettings {
        let st = self.inner.state.lock().unwrap();
        let engine = crate::voice::piper_host::Engine::parse(&st.settings.reply_engine).unwrap_or_default();
        crate::voice::piper_host::ReplySettings { engine, selected: st.settings.reply_voices.clone(), timbre: st.settings.reply_timbre.clone(), heart: st.settings.reply_english_voice == crate::voice::piper_host::HEART }
    }

    /// T68.2: the timbre of the voice of Aisana; only one of the presets is taken.
    pub fn set_reply_timbre(&self, timbre: &str) -> Result<(), String> {
        if !crate::voice::tts_ort::TIMBRES.contains(&timbre) {
            return Err("There is no such voice".into());
        }
        self.inner.state.lock().unwrap().settings.reply_timbre = timbre.to_string();
        self.save_settings();
        Ok(())
    }

    /// T68.2: who reads English: `aisana` or `heart`.
    pub fn set_reply_english(&self, voice: &str) -> Result<(), String> {
        if ![crate::voice::piper_host::AISANA, crate::voice::piper_host::HEART].contains(&voice) {
            return Err("There is no such voice".into());
        }
        self.inner.state.lock().unwrap().settings.reply_english_voice = voice.to_string();
        self.save_settings();
        Ok(())
    }

    pub fn set_reply_engine(&self, engine: crate::voice::piper_host::Engine) {
        self.inner.state.lock().unwrap().settings.reply_engine = engine.name().to_string();
        self.save_settings();
    }

    pub fn set_reply_voice(&self, lang: &str, id: &str) {
        self.inner.state.lock().unwrap().settings.reply_voices.insert(lang.to_string(), id.to_string());
        self.save_settings();
    }

    /// "Change the voice": the next of the installed voices reads from now on.
    pub fn next_speech_voice(&self) {
        {
            let mut st = self.inner.state.lock().unwrap();
            st.settings.speech_voice = st.settings.speech_voice.wrapping_add(1);
        }
        self.save_settings();
    }

    /// The settings alone, at once. `status()` also looks at the disk and lists the microphones, which can take
    /// seconds: nothing that stands between the user and an open microphone asks for it.
    pub fn settings(&self) -> VoiceSettings {
        self.inner.state.lock().unwrap().settings.clone()
    }

    /// T48.3b: whether to ask for a new training; asking clears it.
    pub fn take_retrain_ask(&self) -> bool {
        let asked = self.inner.state.lock().unwrap().settings.profile.as_mut().is_some_and(|p| std::mem::take(&mut p.retrain_ask));
        if asked {
            self.save_settings();
        }
        asked
    }

    /// M47 (T47.2): keeps what the training of the voice found.
    pub fn set_profile(&self, profile: Option<VoiceProfile>) {
        self.inner.state.lock().unwrap().settings.profile = profile;
        self.save_settings();
    }

    pub fn status(&self) -> VoiceStatus {
        let hw = self.hardware();
        let model = self.model();
        let installed = self.installed();
        let sup = self.inner.supervisor.state();
        let total: u64 = self.needed().iter().map(|e| e.size).sum();
        let upgrade_only = installed && self.upgrade_only();
        let upgrade_left = upgrade_only.then(|| self.gigaam_entries().into_iter().flatten().map(|e| left_of(&self.inner.root, e)).sum::<u64>());
        // T56: voice control works with earlier files while the recognition of the chosen languages is not there.
        let update = (installed && !upgrade_only && !self.complete()).then(|| self.needed().iter().map(|e| left_of(&self.inner.root, e)).sum::<u64>()).filter(|left| *left > 0);
        let remaining = if installed { total } else { self.needed().iter().map(|e| left_of(&self.inner.root, e)).sum() };
        let (weak_pc, commands_only) = (hw.weak(), self.commands_only());
        let light_stt = self.light_stt();
        // T54.2: in `commands` "More accurate" is turbo instead of the light model, and any PC can have it.
        let speech_commands = self.speech_commands();
        let (accurate_stt, accurate_stt_ok) = if speech_commands { (self.stt_id() == "stt", true) } else { (self.stt_id() == "stt-accurate", self.accurate_ok()) };
        let smart_ready = self.smart_ready();
        let smart_left = self.smart_files().iter().map(|e| left_of(&self.inner.root, e)).sum();
        let smart_begun = self.smart_files().iter().any(|e| {
            let file = download_file(&self.inner.root, e);
            !is_present(&self.inner.root, e) && (file.exists() || super::download::part_path(&file).exists())
        });
        let speech_files = self.speech_files();
        let st = self.inner.state.lock().unwrap();
        let smart_progress = st.smart.as_ref().filter(|d| !d.cancel.load(Ordering::Relaxed)).map(|d| d.progress.clone());
        let mut failure = None;
        let (state, progress, error) = if let Some(d) = &st.download {
            (VoiceState::Downloading, Some(d.progress.clone()), None)
        } else if let Some(msg) = &st.last_error {
            (VoiceState::Error, None, Some(msg.clone()))
        } else if !installed {
            (VoiceState::Off, None, None)
        } else {
            match sup {
                SupState::Loading => (VoiceState::Loading, None, None),
                SupState::Stopped(f) => {
                    // A phrase, never the line of the server (that one is in the log).
                    let detail = format!("Voice control stopped: {}", crate::voice::pipeline::failure_msg(f.reason));
                    failure = Some(f);
                    (VoiceState::Error, None, Some(detail))
                }
                SupState::Idle | SupState::Ready => (VoiceState::Ready, None, None),
            }
        };
        VoiceStatus {
            reason: failure.as_ref().map(|f| f.reason),
            exit_code: failure.as_ref().and_then(|f| f.code),
            suggest_light: model == ModelChoice::Standard && hw.ram_gb < LIGHT_UNDER_RAM_GB,
            light_stt,
            suggest_light_stt: !light_stt && hw.ram_gb <= LIGHT_STT_UP_TO_RAM_GB && self.inner.manifest.iter().any(|e| e.id == "stt-small"),
            auto_light_stt: light_stt && !st.settings.light_stt_chosen && !st.settings.light_stt,
            accurate_stt,
            accurate_stt_ok,
            speech_update_bytes: update,
            // Not while a download of voice control runs: it brings these files itself.
            recognition_upgrade_bytes: upgrade_left.filter(|_| st.download.is_none()),
            recognition_upgrade_progress: st.upgrade.as_ref().filter(|d| !d.cancel.load(Ordering::Relaxed)).map(|d| d.progress.clone()),
            lighter_stt: st.settings.lighter_stt,
            weak_pc,
            smart_answers: !commands_only,
            commands_only,
            mode: if commands_only { VoiceMode::Commands } else { VoiceMode::Ai },
            stt_keep_loaded: st.settings.stt_keep_loaded.unwrap_or(!speech_commands),
            hotkey_hold: st.settings.hotkey_hold,
            speech_langs: st.settings.speech_langs.clone(),
            speech_notice: st.settings.speech_notice,
            speech_files,
            kk_commands_bytes: self.vosk_download_bytes(),
            keep_phrases: st.settings.keep_phrases,
            name_check: st.settings.name_check,
            state,
            progress,
            hardware: hw,
            model,
            download_gb: total as f64 / 1e9,
            remaining_bytes: (state == VoiceState::Off && remaining > 0 && remaining < total).then_some(remaining),
            hotkey: st.settings.hotkey.clone(),
            keep_loaded: st.settings.keep_loaded,
            unload_after_min: st.settings.unload_after_min,
            speak: st.settings.speak,
            follow_up_sec: follow_up_sec(st.settings.follow_up_sec),
            start_sound: st.settings.start_sound,
            speech_percent: st.settings.speech_percent,
            phone_button: st.settings.phone_button,
            mic: st.settings.mic.clone(),
            mics: (self.inner.mics)(),
            smart: SmartStatus { ready: smart_ready, left_bytes: smart_left, paused: !smart_ready && smart_progress.is_none() && (st.settings.smart_paused || smart_begun), progress: smart_progress },
            error: errors_of([error, st.smart_error.clone(), st.upgrade_error.clone(), st.hotkey_error.clone()]),
        }
    }

    /// The result of registering the hotkey: `Some(text)` shows it as `VoiceStatus.error`, `None` clears it.
    pub fn set_hotkey_error(&self, error: Option<String>) {
        {
            let mut st = self.inner.state.lock().unwrap();
            if st.hotkey_error == error {
                return;
            }
            st.hotkey_error = error;
        }
        self.emit();
    }

    fn emit(&self) {
        (self.inner.emit)(self.status());
    }

    fn save_settings(&self) {
        let written = {
            let mut st = self.inner.state.lock().unwrap();
            // T77.6: a file that could not be opened is read and joined before it is written.
            crate::userfile::rejoin(&self.inner.settings_path, &mut st.settings).map(|_| st.settings.clone())
        };
        if let Err(e) = written.and_then(|s| crate::config::save_json_atomic(&self.inner.settings_path, &s).map_err(|e| e.to_string())) {
            tracing::warn!("voice settings were not saved: {e}");
        }
    }

    /// `Turn on voice control` / `Retry`: downloads what is missing, then the servers can start on the first request.
    pub fn enable(&self) -> VoiceStatus {
        // T80.19: only GigaAM is missing: it comes beside a voice control that works.
        let upgrade = self.upgrade_only();
        let stopped = matches!(self.inner.supervisor.state(), SupState::Stopped(_));
        // Installed and the servers gave up: this is the manual Retry.
        if self.complete() || (upgrade && stopped) {
            self.inner.state.lock().unwrap().last_error = None;
            let sup = self.inner.supervisor.clone();
            self.handle.spawn(async move { sup.retry().await });
            self.configure_supervisor();
            // T37.1: the phones and the hotkey learn of it too, not only the caller.
            self.emit();
            return self.status();
        }
        if upgrade {
            // A first download that broke off at GigaAM left its error: voice control works on what is there.
            self.inner.state.lock().unwrap().last_error = None;
            self.configure_supervisor();
            self.start_upgrade();
            self.emit();
            return self.status();
        }
        self.start_download(true)
    }

    /// `with_gigaam`: not for a download that starts by itself where voice control works already (T80.19).
    fn start_download(&self, with_gigaam: bool) -> VoiceStatus {
        {
            let mut st = self.inner.state.lock().unwrap();
            if st.download.is_some() {
                drop(st);
                return self.status();
            }
            st.last_error = None;
            // One that runs beside brings its files itself: two must not write one file.
            let with_gigaam = with_gigaam && !st.upgrade.as_ref().is_some_and(|d| !d.cancel.load(Ordering::Relaxed));
            let cancel = Arc::new(AtomicBool::new(false));
            st.download = Some(Download { cancel: cancel.clone(), progress: Progress { done: 0, total: 0, langs: Vec::new() }, join: None });
            drop(st);
            let me = self.clone();
            let join = self.handle.spawn(async move { me.run_download(cancel, with_gigaam).await });
            if let Some(d) = self.inner.state.lock().unwrap().download.as_mut() {
                d.join = Some(join);
            }
        }
        self.emit();
        self.status()
    }

    fn start_upgrade(&self) {
        let mut st = self.inner.state.lock().unwrap();
        if st.download.is_some() {
            return;
        }
        // One that was paused may still be writing its file: the new one waits for it.
        let previous = match st.upgrade.as_mut() {
            Some(d) if !d.cancel.load(Ordering::Relaxed) => return,
            Some(d) => d.join.take(),
            None => None,
        };
        st.upgrade_error = None;
        let cancel = Arc::new(AtomicBool::new(false));
        st.upgrade = Some(Download { cancel: cancel.clone(), progress: Progress { done: 0, total: 0, langs: Vec::new() }, join: None });
        let me = self.clone();
        let join = self.handle.spawn(async move { me.run_upgrade(cancel, previous).await });
        if let Some(d) = st.upgrade.as_mut() {
            d.join = Some(join);
        }
    }

    /// T80.19: GigaAM alone. When it is there the recognition takes it up at once, without a restart of the program.
    async fn run_upgrade(&self, cancel: Arc<AtomicBool>, previous: Option<tokio::task::JoinHandle<()>>) {
        if let Some(previous) = previous {
            let _ = previous.await;
        }
        let files: Vec<ManifestEntry> = self.gigaam_entries().into_iter().flatten().cloned().collect();
        let result = self.download_all(&files, &cancel, Job::Upgrade).await;
        let stopped = cancel.load(Ordering::Relaxed);
        {
            let mut st = self.inner.state.lock().unwrap();
            if st.upgrade.as_ref().is_some_and(|d| Arc::ptr_eq(&d.cancel, &cancel)) {
                st.upgrade = None;
            }
            if let (Err(message), false) = (&result, stopped) {
                st.upgrade_error = Some(message.clone());
            }
        }
        if result.is_ok() && !self.inner.removing.load(Ordering::Relaxed) {
            self.configure_supervisor();
            // T80.20: after a damaged file came again the paths are the same, and the running worker still lacks it.
            self.inner.supervisor.reload_sherpa().await;
        }
        self.emit();
    }

    /// T80.19: the languages of speech follow the language of the interface while none is chosen: the recognition is
    /// pointed anew when they change (Kazakh needs `stt-kkru` in front of GigaAM).
    pub fn follow_language(&self) {
        let langs = self.speech_langs();
        let changed = self.inner.state.lock().unwrap().heard_as != langs;
        if changed {
            self.configure_supervisor();
            self.emit();
        }
    }

    async fn run_download(&self, cancel: Arc<AtomicBool>, with_gigaam: bool) {
        let files: Vec<ManifestEntry> = self.files().into_iter().cloned().collect();
        // T78.14: the recognition first, so that the commands work while the model is still coming.
        let speech: Vec<ManifestEntry> = self.needed().into_iter().filter(|e| !is_smart(e) && (with_gigaam || !is_gigaam(e))).cloned().collect();
        let result = if !self.listed() {
            Err("The voice package list is incomplete".to_string())
        } else {
            self.download_all(&speech, &cancel, Job::Voice).await
        };
        {
            let mut st = self.inner.state.lock().unwrap();
            st.download = None;
            st.last_error = match &result {
                Ok(()) => None,
                Err(msg) if cancel.load(Ordering::Relaxed) => {
                    let _ = msg;
                    None
                }
                Err(msg) => Some(msg.clone()),
            };
        }
        if result.is_ok() {
            self.drop_other_models(&files);
            self.configure_supervisor();
            // T78.17: recognition of one more language or a voice never takes up a paused download.
            if self.chosen_mode() == VoiceMode::Ai && !self.smart_ready() && !self.settings().smart_paused {
                self.start_smart();
            }
        }
        self.emit();
    }

    /// T79.1: the bytes of the smart answers that are not on the disk yet.
    pub fn smart_left_bytes(&self) -> u64 {
        self.smart_files().iter().map(|e| left_of(&self.inner.root, e)).sum()
    }

    /// T78.19: whether the download of the smart answers runs now.
    pub fn smart_coming(&self) -> bool {
        self.inner.state.lock().unwrap().smart.as_ref().is_some_and(|d| !d.cancel.load(Ordering::Relaxed))
    }

    fn start_smart(&self) {
        let mut st = self.inner.state.lock().unwrap();
        // One that was paused may still be writing its file: the new one waits for it.
        let previous = match st.smart.as_mut() {
            Some(d) if !d.cancel.load(Ordering::Relaxed) => return,
            Some(d) => d.join.take(),
            None => None,
        };
        st.smart_error = None;
        let cancel = Arc::new(AtomicBool::new(false));
        st.smart = Some(Download { cancel: cancel.clone(), progress: Progress { done: 0, total: 0, langs: Vec::new() }, join: None });
        let me = self.clone();
        let join = self.handle.spawn(async move { me.run_smart(cancel, previous).await });
        if let Some(d) = st.smart.as_mut() {
            d.join = Some(join);
        }
    }

    async fn run_smart(&self, cancel: Arc<AtomicBool>, previous: Option<tokio::task::JoinHandle<()>>) {
        if let Some(previous) = previous {
            let _ = previous.await;
        }
        let files: Vec<ManifestEntry> = self.smart_files().into_iter().cloned().collect();
        let result = self.download_all(&files, &cancel, Job::Smart).await;
        let stopped = cancel.load(Ordering::Relaxed);
        {
            let mut st = self.inner.state.lock().unwrap();
            if st.smart.as_ref().is_some_and(|d| Arc::ptr_eq(&d.cancel, &cancel)) {
                st.smart = None;
            }
            if let (Err(message), false) = (&result, stopped) {
                st.smart_error = Some(message.clone());
            }
        }
        // T78.17: "Pause" pressed when everything was already there stops nothing: the files are checked, the smart
        // answers are on as without it. `removing` is not a pause: `remove` took the task to wait for it.
        if result.is_ok() && !self.inner.removing.load(Ordering::Relaxed) {
            // One model at a time, as after any change of the model.
            for e in self.inner.manifest.iter().filter(|e| e.kind == "llm" && !files.iter().any(|k| k.id == e.id)) {
                let _ = std::fs::remove_file(target_of(&self.inner.root, e));
            }
            self.use_smart();
        }
        self.emit();
    }

    /// The model is here: the mode becomes "ai" by itself.
    fn use_smart(&self) {
        {
            let mut st = self.inner.state.lock().unwrap();
            st.settings.mode = Some(VoiceMode::Ai);
            st.settings.smart_answers = true;
            st.settings.smart_paused = false;
        }
        self.save_settings();
        self.configure_supervisor();
        self.inner.supervisor.set_unload_after(self.quiet_ms());
    }

    /// The languages of speech whose recognition `missing` is, when it is nothing but recognition of speech.
    fn langs_of(&self, missing: &[&ManifestEntry]) -> Vec<String> {
        if !missing.is_empty() && missing.iter().all(|e| is_gigaam(e)) {
            return self.speech_langs().into_iter().filter(|l| GIGAAM_LANGS.contains(&l.as_str())).collect();
        }
        let sherpa_file = |e: &ManifestEntry| e.id == SHERPA_RUNTIME || e.kind == "stt-sherpa" || e.kind == "vosk";
        let whisper_file = |e: &ManifestEntry| e.kind == "stt" || e.id.starts_with("whisper-runtime");
        if missing.is_empty() || !missing.iter().all(|e| sherpa_file(e) || whisper_file(e)) {
            return Vec::new();
        }
        let (sherpa, whisper) = (missing.iter().any(|e| sherpa_file(e)), missing.iter().any(|e| whisper_file(e)));
        let by_sherpa = self.sherpa_entries().is_some();
        self.speech_langs().into_iter().filter(|l| if by_sherpa && SHERPA_LANGS.contains(&l.as_str()) { sherpa } else { whisper }).collect()
    }

    /// The share of the file that is downloading; only the state changes here, the download is never held up.
    fn downloaded(&self, done: u64, job: Job) {
        if let Some(d) = slot(&mut self.inner.state.lock().unwrap(), job).as_mut() {
            d.progress.done = done;
        }
    }

    /// `job`: whose progress this is.
    async fn download_all(&self, files: &[ManifestEntry], cancel: &Arc<AtomicBool>, job: Job) -> Result<(), String> {
        let missing: Vec<&ManifestEntry> = files.iter().filter(|e| !is_present(&self.inner.root, e)).collect();
        let progress = Progress { done: 0, total: missing.iter().map(|e| e.size).sum(), langs: self.langs_of(&missing) };
        if let Some(d) = slot(&mut self.inner.state.lock().unwrap(), job).as_mut() {
            d.progress = progress;
        }
        // The status (the microphones, the files, the window) is read beside the download, not by it: it used to be
        // read between two pieces of the file, four times a second.
        let (stop, mut stopped) = tokio::sync::oneshot::channel::<()>();
        let me = self.clone();
        let teller = tokio::spawn(async move {
            loop {
                let now = me.clone();
                let _ = tokio::task::spawn_blocking(move || now.emit()).await;
                tokio::select! {
                    _ = &mut stopped => break,
                    () = tokio::time::sleep(PROGRESS_EVERY) => {}
                }
            }
        });
        let result = self.download_files(&missing, cancel, job).await;
        // Waited for, so that an older picture never arrives after the last one.
        drop(stop);
        let _ = teller.await;
        result
    }

    async fn download_files(&self, missing: &[&ManifestEntry], cancel: &Arc<AtomicBool>, job: Job) -> Result<(), String> {
        let mut finished = 0u64;
        for &e in missing {
            let dest = download_file(&self.inner.root, e);
            let me = self.clone();
            let base = finished;
            let mut on_progress = move |done: u64| me.downloaded(base + done, job);
            self.inner.downloader.fetch(e, &dest, cancel, &mut on_progress).await.map_err(|err| err.to_string())?;
            if is_archive(e) {
                let (archive, target) = (dest.clone(), target_of(&self.inner.root, e));
                tokio::task::spawn_blocking(move || extract_archive(&archive, &target))
                    .await
                    .map_err(|err| err.to_string())?
                    .map_err(|err| err.to_string())?;
                let _ = std::fs::remove_file(&dest);
                if e.id == SHERPA_RUNTIME {
                    std::fs::write(target_of(&self.inner.root, e).join(crate::voice::wake::RUNTIME_DONE), b"").map_err(|err| err.to_string())?;
                }
            }
            if e.id == SHERPA_FILES[0].0 {
                // The downloader checked the published bytes: now the metadata sherpa-onnx needs.
                let (model, size) = (dest.clone(), e.size);
                tokio::task::spawn_blocking(move || crate::voice::stt_engine::complete_model(&model, size))
                    .await
                    .map_err(|err| err.to_string())?
                    .map_err(|err| err.to_string())?;
            }
            finished += e.size;
        }
        Ok(())
    }

    /// A model switch downloads the other model, then deletes the previous one (12.2).
    fn drop_other_models(&self, keep: &[ManifestEntry]) {
        // One model of each kind at a time: every other model file goes.
        for e in self.inner.manifest.iter().filter(|e| (e.kind == "llm" || e.kind == "stt" || e.kind == "stt-sherpa") && !keep.iter().any(|k| k.id == e.id)) {
            let _ = std::fs::remove_file(target_of(&self.inner.root, e));
        }
    }

    /// T58.1: the recognition of `lang` is on the disk (any model file that hears it, whole or not).
    fn speech_downloaded(&self, lang: &str) -> bool {
        self.inner.manifest.iter().any(|e| hears(e, lang) && target_of(&self.inner.root, e).is_file())
    }

    /// T58.1: the model files deleting the recognition of `lang` removes: those that hear it and no other chosen
    /// language (T80.19: GigaAM goes with Russian, `stt-kkru` stays for Kazakh). The runtimes stay: the one of
    /// sherpa-onnx is the wake word's too, and both are small.
    pub fn speech_files_of(&self, lang: &str) -> Vec<&ManifestEntry> {
        let others: Vec<String> = self.speech_langs().into_iter().filter(|l| l != lang).collect();
        self.inner
            .manifest
            .iter()
            .filter(|e| hears(e, lang) && !others.iter().any(|l| hears(e, l)))
            .filter(|e| target_of(&self.inner.root, e).is_file())
            .collect()
    }

    /// T64.5: what "Commands: more accurate" of Kazakh downloads: the library and the model of the manifest.
    fn vosk_download_bytes(&self) -> Option<u64> {
        Some(self.entry(VOSK_RUNTIME)?.size + self.entry(VOSK_MODEL)?.size)
    }

    /// T64.5: the unpacked model of Vosk, when `lang` is Kazakh and it is on the disk.
    fn vosk_model_folder(&self, lang: &str) -> Option<PathBuf> {
        (lang == "kk").then_some(())?;
        Some(target_of(&self.inner.root, self.entry(VOSK_MODEL)?)).filter(|p| p.is_dir())
    }

    /// T58.1 (`speechFiles`): every chosen language whose recognition is on the disk, with the bytes deleting it frees;
    /// 0: another chosen language needs the same files.
    fn speech_files(&self) -> BTreeMap<String, u64> {
        let size = |e: &ManifestEntry| std::fs::metadata(target_of(&self.inner.root, e)).map_or(0, |m| m.len());
        self.speech_langs()
            .into_iter()
            .filter(|l| self.speech_downloaded(l))
            .map(|l| {
                let bytes: u64 = self.speech_files_of(&l).into_iter().map(size).sum::<u64>() + self.vosk_model_folder(&l).map_or(0, |d| dir_bytes(&d));
                (l, bytes)
            })
            .collect()
    }

    /// T58.1: "Delete" of a downloaded language: unloads the recognition, deletes the files only it needs and points
    /// the supervisor at what is left. The language stays chosen, so the download of it is offered again.
    pub async fn delete_speech(&self, lang: &str) -> Result<VoiceStatus, String> {
        if self.inner.state.lock().unwrap().download.is_some() {
            return Err("A download is running".into());
        }
        if !self.speech_langs().iter().any(|l| l == lang) {
            return Err(format!("{lang} is not a language of speech"));
        }
        if self.inner.supervisor.speech_starting() {
            return Err("The recognition is loading".into());
        }
        // T80.19: GigaAM that is coming would be back right after its language was deleted.
        if GIGAAM_LANGS.contains(&lang) {
            let join = self.inner.state.lock().unwrap().upgrade.as_mut().and_then(|d| {
                d.cancel.store(true, Ordering::Relaxed);
                d.join.take()
            });
            if let Some(join) = join {
                let _ = join.await;
            }
        }
        let files: Vec<PathBuf> = self.speech_files_of(lang).into_iter().map(|e| target_of(&self.inner.root, e)).collect();
        // T64.5: the model of Vosk is Kazakh's alone; its library is small and stays, as the other runtimes do.
        let vosk_model = self.vosk_model_folder(lang);
        if let Some(dir) = vosk_model.as_ref() {
            self.inner.supervisor.stop_speech().await;
            let mut gone = false;
            for _ in 0..10 {
                if !dir.exists() || std::fs::remove_dir_all(dir).is_ok() {
                    gone = true;
                    break;
                }
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
            if !gone {
                self.configure_supervisor();
                self.emit();
                return Err(format!("{} is in use", dir.display()));
            }
        }
        if !files.is_empty() || vosk_model.is_some() {
            self.inner.supervisor.stop_speech().await;
            for f in &files {
                let mut gone = false;
                for _ in 0..10 {
                    if !f.exists() || std::fs::remove_file(f).is_ok() {
                        gone = true;
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(200)).await; // the server is still releasing it
                }
                if !gone {
                    self.configure_supervisor();
                    self.emit();
                    return Err(format!("{} is in use", f.display()));
                }
            }
            self.configure_supervisor();
        }
        self.emit();
        Ok(self.status())
    }

    /// `Cancel`: stops the download; the partial files stay for a later resume.
    pub fn cancel(&self) -> VoiceStatus {
        {
            let st = self.inner.state.lock().unwrap();
            for d in [&st.download, &st.upgrade].into_iter().flatten() {
                d.cancel.store(true, Ordering::Relaxed);
            }
        }
        self.status()
    }

    /// T78.14: the button of the smart answers: fetches only them; voice control goes on in commands meanwhile.
    pub fn smart_download(&self) -> VoiceStatus {
        self.set_smart_paused(false);
        if self.smart_ready() {
            self.use_smart();
        } else if !self.speech_any() {
            // T78.17: nothing is downloaded at all ("Smart" chosen before the first turning on): recognition first.
            {
                let mut st = self.inner.state.lock().unwrap();
                st.settings.mode = Some(VoiceMode::Ai);
                st.settings.smart_answers = true;
            }
            self.save_settings();
            return self.enable();
        } else {
            self.start_smart();
        }
        self.emit();
        self.status()
    }

    fn set_smart_paused(&self, paused: bool) {
        let changed = {
            let mut st = self.inner.state.lock().unwrap();
            std::mem::replace(&mut st.settings.smart_paused, paused) != paused
        };
        if changed {
            self.save_settings();
        }
    }

    /// Stops that download; what was downloaded stays.
    pub fn smart_pause(&self) -> VoiceStatus {
        let coming = match self.inner.state.lock().unwrap().smart.as_ref() {
            Some(d) => {
                d.cancel.store(true, Ordering::Relaxed);
                true
            }
            None => false,
        };
        if coming {
            self.set_smart_paused(true);
        }
        self.emit();
        self.status()
    }

    /// `Remove voice control`: stops the servers and erases everything in `ai\`.
    pub async fn remove(&self) -> VoiceStatus {
        self.inner.removing.store(true, Ordering::Relaxed);
        self.set_smart_paused(false);
        let joins = {
            let mut st = self.inner.state.lock().unwrap();
            st.last_error = None;
            st.smart_error = None;
            st.upgrade_error = None;
            let st = &mut *st;
            [&mut st.download, &mut st.smart, &mut st.upgrade].map(|d| {
                d.as_mut().and_then(|d| {
                    d.cancel.store(true, Ordering::Relaxed);
                    d.join.take()
                })
            })
        };
        for join in joins.into_iter().flatten() {
            let _ = join.await;
        }
        self.inner.supervisor.stop().await;
        self.inner.supervisor.configure(None);
        let root = self.inner.root.clone();
        for _ in 0..10 {
            if !root.exists() || std::fs::remove_dir_all(&root).is_ok() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(200)).await; // the servers are still releasing their files
        }
        self.inner.supervisor.retry().await;
        self.inner.removing.store(false, Ordering::Relaxed);
        self.emit();
        self.status()
    }

    pub fn set(&self, args: VoiceSetArgs) -> Result<VoiceStatus, String> {
        if let Some(h) = &args.hotkey {
            if h.is_empty() || h.len() > 4 || h.iter().any(|k| k.is_empty() || k.len() > 12 || !k.bytes().all(|b| b.is_ascii_alphanumeric())) {
                return Err("Invalid hotkey".into());
            }
        }
        let wanted = args.mode.or(args.smart_answers.map(|smart| if smart { VoiceMode::Ai } else { VoiceMode::Commands }));
        // T78.14: choosing the smart answers never downloads by itself; the button does.
        let had_smart = self.smart_ready();
        if wanted == Some(VoiceMode::Ai) && !had_smart {
            return Err("not_downloaded".into());
        }
        let mut switch_model = false;
        let light_before = self.light_stt();
        let only_before = self.commands_only();
        let speech_before = (self.whisper_id(), self.sherpa_entries().is_some());
        let langs_before = self.speech_langs();
        let had_voice = self.installed();
        // T54.2: in `commands` "More accurate" is the usual model (turbo) on the processor, possible on any PC.
        if args.accurate_stt == Some(true) && !self.accurate_ok() && !self.speech_commands() && args.mode != Some(VoiceMode::Commands) {
            return Err(format!("The accurate recognition needs the recognition on a video card with {} GB of memory", Self::ACCURATE_STT_VRAM_GB));
        }
        {
            let mut st = self.inner.state.lock().unwrap();
            if let Some(h) = args.hotkey {
                st.settings.hotkey = h.iter().map(|k| k.to_ascii_lowercase()).collect();
            }
            if let Some(v) = args.keep_loaded {
                st.settings.keep_loaded = v;
            }
            if let Some(v) = args.unload_after_min {
                st.settings.unload_after_min = v.min(MAX_UNLOAD_MIN);
            }
            if let Some(v) = args.speech_percent {
                st.settings.speech_percent = v.clamp(crate::voice::speak::MIN_SPEED, crate::voice::speak::MAX_SPEED);
            }
            if let Some(v) = args.speak {
                st.settings.speak = v;
            }
            if let Some(v) = args.start_sound {
                st.settings.start_sound = v;
            }
            if let Some(v) = args.follow_up_sec {
                st.settings.follow_up_sec = follow_up_sec(v);
            }
            if let Some(v) = args.phone_button {
                st.settings.phone_button = v;
            }
            if let Some(m) = args.mic {
                st.settings.mic = if m.is_empty() { None } else { Some(m) };
            }
            // The extended model only on a PC that can carry it.
            if args.model == Some(ModelChoice::Extended) && !self.hardware().extended_ok() {
                return Err("The extended model needs 16 GB of memory or 8 GB of video memory".into());
            }
            // A model change while a download runs is ignored: the running install keeps its model.
            if let Some(m) = args.model {
                if st.download.is_none() && st.smart.is_none() && st.settings.model != Some(m) {
                    st.settings.model = Some(m);
                    switch_model = true;
                }
            }
            if let Some(light) = args.light_stt {
                if st.download.is_none() {
                    st.settings.light_stt = light;
                    st.settings.light_stt_chosen = true;
                    switch_model |= light != light_before;
                }
            }
            if let Some(accurate) = args.accurate_stt {
                if st.download.is_none() {
                    st.settings.accurate_stt = accurate;
                    // The larger model replaces the small one.
                    if accurate {
                        st.settings.lighter_stt = false;
                        st.settings.light_stt = false;
                        st.settings.light_stt_chosen = true;
                    }
                }
            }
            if let Some(lighter) = args.lighter_stt {
                if st.download.is_none() {
                    st.settings.lighter_stt = lighter;
                    st.settings.accurate_stt &= !lighter;
                }
            }
        }
        // T54.1: the mode (and the earlier "Smart answers", which is the same choice) uses the model or stops using
        // it; a download that runs keeps its plan.
        if let Some(mode) = wanted {
            let mut st = self.inner.state.lock().unwrap();
            if st.download.is_none() {
                st.settings.mode = Some(mode);
                st.settings.smart_answers = mode == VoiceMode::Ai;
                // Commands chosen while the model is coming: it must not turn the smart answers on by itself later.
                if mode == VoiceMode::Commands {
                    if let Some(d) = st.smart.as_ref() {
                        d.cancel.store(true, Ordering::Relaxed);
                    }
                }
            }
        }
        // M51: the languages of speech: known codes only, the main one first, at most two, none twice.
        if let Some(langs) = args.speech_langs {
            let mut clean: Vec<String> = Vec::new();
            for l in langs {
                let l = l.trim().to_lowercase();
                if !SPEECH_LANGS.contains(&l.as_str()) {
                    return Err(format!("Unknown language of speech: {l}"));
                }
                if !clean.contains(&l) {
                    clean.push(l);
                }
            }
            if clean.len() > MAX_SPEECH_LANGS {
                return Err("invalid_args: at most two languages of speech".into());
            }
            let mut st = self.inner.state.lock().unwrap();
            st.settings.speech_langs = clean;
            // A choice made by hand: nothing is left to tell.
            st.settings.speech_notice = false;
        }
        if args.speech_notice_seen == Some(true) {
            self.inner.state.lock().unwrap().settings.speech_notice = false;
        }
        if let Some(keep) = args.stt_keep_loaded {
            self.inner.state.lock().unwrap().settings.stt_keep_loaded = Some(keep);
        }
        if let Some(on) = args.hotkey_hold {
            self.inner.state.lock().unwrap().settings.hotkey_hold = on;
        }
        if let Some(on) = args.name_check {
            self.inner.state.lock().unwrap().settings.name_check = on;
        }
        if let Some(keep) = args.keep_phrases {
            self.inner.state.lock().unwrap().settings.keep_phrases = keep;
        }
        switch_model |= (self.whisper_id(), self.sherpa_entries().is_some()) != speech_before || self.commands_only() != only_before;
        self.save_settings();
        let unload_after_ms = self.quiet_ms();
        self.inner.supervisor.set_unload_after(unload_after_ms);
        self.inner.supervisor.set_recognition_after(self.settings().unload_after_ms());
        if switch_model {
            let to_smart = wanted == Some(VoiceMode::Ai) && only_before;
            let sup = self.inner.supervisor.clone();
            let me = self.clone();
            self.handle.spawn(async move {
                sup.stop().await; // unload the old model before the next start
                me.configure_supervisor();
                // Already installed with another model: fetch the new one (and drop the old one afterwards). T80.19:
                // GigaAM never comes by itself, its button does that.
                let healthy = me.inner.state.lock().unwrap().last_error.is_none() && had_voice;
                if healthy && !to_smart && me.lacks_more_than_gigaam() {
                    me.start_download(false);
                } else {
                    // Another model for one who has the smart answers: by their own way, the commands work meanwhile.
                    if healthy && had_smart && me.chosen_mode() == VoiceMode::Ai && !me.smart_ready() {
                        me.start_smart();
                    }
                    me.emit();
                }
            });
        } else if self.speech_langs() != langs_before {
            // T80.19: Kazakh added to Russian, or taken away, changes which recognition hears first.
            self.configure_supervisor();
        }
        // A language GigaAM hears was taken away while it was coming.
        if self.gigaam_entries().is_none() {
            if let Some(d) = self.inner.state.lock().unwrap().upgrade.as_ref() {
                d.cancel.store(true, Ordering::Relaxed);
            }
        }
        self.emit();
        Ok(self.status())
    }

}

#[cfg(test)]
mod tests {

    #[test]
    fn a_profile_of_the_old_name_loses_its_threshold_once_and_keeps_its_corrections() {
        let old = r#"{"trainedAt":"2026-12-01T00:00:00Z","noiseFloor":0.002,"endSilenceMs":1200,"kwsThreshold":0.3,"corrections":[{"heard":"a","meant":"b","lang":"en"}],"keepRecordings":false}"#;
        let mut profile: VoiceProfile = serde_json::from_str(old).unwrap();
        assert!(profile.move_to_new_name(0.12));
        assert_eq!((profile.kws_threshold, profile.retrain_ask, profile.corrections.len()), (0.12, true, 1));
        assert!(!profile.move_to_new_name(0.20), "only once");
        assert_eq!(profile.kws_threshold, 0.12);
    }
    #[test]
    fn the_extended_model_is_in_the_manifest_with_its_projector_and_needs_a_strong_pc() {
        let manifest = crate::ai::download::parse_manifest(&std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shared/ai/manifest.json")).unwrap()).unwrap();
        let llm = manifest.iter().find(|e| e.id == "llm-extended").expect("the 9B model");
        let vision = manifest.iter().find(|e| e.id == "mmproj-extended").expect("its own projector");
        assert!(llm.url.contains("Qwen3.5-9B-GGUF") && llm.url.ends_with("Q4_K_M.gguf") && llm.license == "Apache-2.0" && llm.sha256.len() == 64);
        assert!(vision.url.contains("Qwen3.5-9B-GGUF") && vision.kind == "vision" && vision.sha256 != manifest.iter().find(|e| e.id == "mmproj-standard").unwrap().sha256);
        let ids: Vec<_> = plan(&manifest, ModelChoice::Extended, false, false).iter().map(|e| e.id.clone()).collect();
        assert_eq!(ids, ["llama-runtime", "whisper-runtime", "llm-extended", "stt"]);
        // T29.P: the lightweight recognition is the small model of the same publisher, checked by its hash.
        let light = plan(&manifest, ModelChoice::Standard, false, true)[3];
        assert!(light.id == "stt-small" && light.kind == "stt" && light.url.ends_with("/ggml-small-q5_1.bin") && light.sha256.len() == 64 && light.license == "MIT");
        let hw = |vram: Option<f64>, ram: f64| HardwareInfo { gpu: None, vram_gb: vram, ram_gb: ram };
        assert!(hw(None, 16.0).extended_ok() && hw(Some(8.0), 8.0).extended_ok());
        assert!(!hw(Some(6.0), 8.0).extended_ok() && !hw(None, 15.9).extended_ok());
        assert_eq!(serde_json::to_string(&ModelChoice::Extended).unwrap(), "\"9b\"");
        assert_ne!(recommend(&hw(Some(24.0), 64.0)), ModelChoice::Extended, "never recommended");
    }

    use super::*;
    use sha2::{Digest, Sha256};

    struct Fixed(HardwareInfo);
    impl HardwareProbe for Fixed {
        fn probe(&self) -> HardwareInfo {
            self.0.clone()
        }
    }

    fn hw(vram: Option<f64>, ram: f64) -> HardwareInfo {
        HardwareInfo { gpu: vram.map(|_| "GPU".into()), vram_gb: vram, ram_gb: ram }
    }

    /// A PC whose recognition runs on the video card.
    fn nvidia(ram: f64) -> HardwareInfo {
        HardwareInfo { gpu: Some("NVIDIA GeForce".into()), vram_gb: Some(8.0), ram_gb: ram }
    }

    fn entry(id: &str, kind: &str, url: &str, data: &[u8]) -> ManifestEntry {
        let sha256 = Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect();
        ManifestEntry { id: id.into(), kind: kind.into(), url: url.into(), sha256, size: data.len() as u64, license: "MIT".into(), lang: None, name: None, credit: None }
    }

    fn manifest() -> Vec<ManifestEntry> {
        vec![
            entry("llama-runtime", "runtime", "http://127.0.0.1:1/llama.zip", b"a"),
            entry("whisper-runtime", "runtime", "http://127.0.0.1:1/whisper.zip", b"bb"),
            entry("llm-standard", "llm", "http://127.0.0.1:1/Qwen3.5-4B-Q4_K_M.gguf", b"cccc"),
            entry("llm-light", "llm", "http://127.0.0.1:1/Qwen3.5-2B-Q4_K_M.gguf", b"dd"),
            entry("stt", "stt", "http://127.0.0.1:1/ggml-large-v3-turbo-q5_0.bin", b"eee"),
        ]
    }

    #[test]
    fn recommendation_follows_the_hardware_table() {
        assert_eq!(recommend(&hw(Some(8.0), 8.0)), ModelChoice::Standard);
        assert_eq!(recommend(&hw(Some(6.0), 8.0)), ModelChoice::Standard);
        assert_eq!(recommend(&hw(Some(4.0), 8.0)), ModelChoice::Light);
        assert_eq!(recommend(&hw(None, 16.0)), ModelChoice::Standard);
        assert_eq!(recommend(&hw(None, 15.9)), ModelChoice::Light);
    }

    #[test]
    fn the_plan_has_both_runtimes_the_chosen_model_and_speech() {
        let m = manifest();
        let ids = |c| plan(&m, c, false, false).iter().map(|e| e.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(ModelChoice::Standard), ["llama-runtime", "whisper-runtime", "llm-standard", "stt"]);
        assert_eq!(ids(ModelChoice::Light), ["llama-runtime", "whisper-runtime", "llm-light", "stt"]);
        let mut with_cuda = manifest();
        with_cuda.push(entry("whisper-runtime-cuda", "runtime", "http://127.0.0.1:1/whisper-cuda.zip", b"ff"));
        let gpu_ids: Vec<_> = plan(&with_cuda, ModelChoice::Standard, true, false).iter().map(|e| e.id.clone()).collect();
        assert_eq!(gpu_ids, ["llama-runtime", "whisper-runtime-cuda", "llm-standard", "stt"]);
        let nvidia = |vram| HardwareInfo { gpu: Some("NVIDIA GeForce RTX 2060 SUPER".into()), vram_gb: Some(vram), ram_gb: 16.0 };
        assert!(nvidia(8.0).whisper_gpu() && nvidia(2.0).whisper_gpu() && !nvidia(1.0).whisper_gpu());
        assert!(!hw(Some(8.0), 16.0).whisper_gpu(), "only NVIDIA has a ready GPU build");
        assert!(!hw(None, 16.0).whisper_gpu());
    }

    #[test]
    fn the_real_manifest_has_the_two_optional_projectors_under_apache_and_the_base_plan_does_not_take_them() {
        let m = crate::ai::download::parse_manifest(include_str!("../../../../shared/ai/manifest.json")).unwrap();
        let root = Path::new("root");
        let targets: Vec<PathBuf> = ["mmproj-standard", "mmproj-light"]
            .iter()
            .map(|id| {
                let e = m.iter().find(|e| e.id == *id).expect("projector in the manifest");
                assert!((e.kind.as_str(), e.license.as_str(), e.sha256.len()) == ("vision", "Apache-2.0", 64), "{id}");
                target_of(root, e)
            })
            .collect();
        assert_ne!(targets[0], targets[1], "same upstream file name, different files");
        for choice in [ModelChoice::Standard, ModelChoice::Light] {
            assert!(plan(&m, choice, false, false).iter().all(|e| e.kind != "vision"), "the Screen help package is never part of the base install");
        }
    }

    #[test]
    fn settings_default_to_ctrl_alt_space_and_a_visible_phone_button() {
        let s = VoiceSettings::default();
        assert_eq!(s.hotkey, ["ctrl", "alt", "space"]);
        assert!(s.phone_button && !s.keep_loaded && !s.speak && s.model.is_none());
        // T29.A: ten quiet minutes by default; 0 minutes and the old switch both keep the model.
        assert_eq!((s.unload_after_min, s.unload_after_ms()), (10, 600_000));
        assert_eq!(VoiceSettings { unload_after_min: 0, ..s.clone() }.unload_after_ms(), 0);
        assert_eq!(VoiceSettings { keep_loaded: true, ..s.clone() }.unload_after_ms(), 0);
        assert_eq!(VoiceSettings { unload_after_min: 1, ..s }.unload_after_ms(), 60_000);
        let partial: VoiceSettings = serde_json::from_str(r#"{"speak":true}"#).unwrap();
        assert!(partial.speak && partial.phone_button);
    }

    #[derive(Default)]
    struct Kept(Mutex<Option<GpuLayers>>);
    impl LayerMemory for Kept {
        fn load(&self) -> Option<GpuLayers> {
            self.0.lock().unwrap().clone()
        }
        fn save(&self, value: Option<GpuLayers>) {
            *self.0.lock().unwrap() = value;
        }
    }

    /// D-60: three saved languages become two on loading, and that is told until "Got it".
    #[tokio::test]
    async fn a_third_language_of_an_earlier_version_is_dropped_and_told_once() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("voice.json"), r#"{"speechLangs":["kk","ru","en"]}"#).unwrap();
        let start = || service(dir.path(), hw(Some(8.0), 16.0)).0;
        let svc = start();
        assert_eq!((svc.status().speech_langs, svc.status().speech_notice), (vec!["kk".to_string(), "ru".to_string()], true));
        // Saved at once: the next start still has two and still owes the message.
        let svc = start();
        assert_eq!((svc.settings().speech_langs.len(), svc.status().speech_notice), (2, true));
        svc.set(VoiceSetArgs { speech_notice_seen: Some(true), ..Default::default() }).unwrap();
        assert!(!start().status().speech_notice);
    }
    #[tokio::test]
    async fn the_processor_is_remembered_for_one_model_on_one_card() {
        let dir = tempfile::tempdir().unwrap();
        let memory = Arc::new(Kept::default());
        let (svc, _) = service_with(dir.path(), hw(Some(8.0), 16.0), memory.clone());
        let model = dir.path().join("m.gguf");
        std::fs::write(&model, b"x").unwrap();
        assert_eq!(svc.gpu_layers(&model, None, false), gpu::ALL_LAYERS);
        let kept = GpuLayers { model: "m.gguf".into(), gpu: gpu_key(&hw(Some(8.0), 16.0)), layers: 0 };
        memory.save(Some(kept.clone()));
        assert_eq!(svc.gpu_layers(&model, None, false), 0);
        assert_eq!(memory.load(), Some(kept.clone()), "it stays");
        // Another model: forgotten.
        let other = dir.path().join("other.gguf");
        std::fs::write(&other, b"x").unwrap();
        assert_eq!(svc.gpu_layers(&other, None, false), gpu::ALL_LAYERS);
        assert_eq!(memory.load(), None);
        // Another card: forgotten.
        memory.save(Some(GpuLayers { gpu: "old card|2.0".into(), ..kept }));
        assert_eq!(svc.gpu_layers(&model, None, false), gpu::ALL_LAYERS);
        assert_eq!(memory.load(), None);
    }

    #[tokio::test]
    async fn the_light_model_is_offered_only_for_the_4b_model_on_a_pc_with_little_memory() {
        let dir = tempfile::tempdir().unwrap();
        let (svc, _) = service(dir.path(), hw(Some(8.0), 7.9));
        assert_eq!((svc.status().model, svc.status().suggest_light), (ModelChoice::Standard, true));
        svc.set(VoiceSetArgs { model: Some(ModelChoice::Light), ..Default::default() }).unwrap();
        assert!(!svc.status().suggest_light);
        let (roomy, _) = service(&dir.path().join("b"), hw(Some(8.0), 15.8));
        assert!(!roomy.status().suggest_light);
        assert!(roomy.redownload().await.is_err(), "nothing is damaged");
    }

    #[tokio::test]
    async fn the_light_recognition_is_offered_up_to_8_gb_and_changes_the_plan() {
        let dir = tempfile::tempdir().unwrap();
        let mut with_light = manifest();
        with_light.push(entry("stt-small", "stt", "http://127.0.0.1:1/ggml-small-q5_1.bin", b"gg"));
        let ids: Vec<_> = plan(&with_light, ModelChoice::Light, false, true).iter().map(|e| e.id.clone()).collect();
        assert_eq!(ids, ["llama-runtime", "whisper-runtime", "llm-light", "stt-small"]);
        let (svc, _) = service(dir.path(), hw(None, 7.8));
        assert!(!svc.status().light_stt && !svc.status().suggest_light_stt, "nothing to offer without the model in the list");
        std::fs::create_dir_all(dir.path().join("a")).unwrap();
        // A video card does the recognition: the large model, and the small one is offered to a PC with little memory.
        with_light.push(entry("whisper-runtime-cuda", "runtime", "http://127.0.0.1:1/whisper-cuda.zip", b"cu"));
        let (small, _) = service_of(&dir.path().join("a"), nvidia(7.8), Arc::new(Kept::default()), with_light.clone());
        assert!(!small.status().light_stt && small.status().suggest_light_stt);
        let status = small.set(VoiceSetArgs { light_stt: Some(true), ..Default::default() }).unwrap();
        assert!(status.light_stt && !status.suggest_light_stt && !status.auto_light_stt);
        let saved: VoiceSettings = serde_json::from_str(&std::fs::read_to_string(dir.path().join("a").join("voice.json")).unwrap()).unwrap();
        assert!(saved.light_stt && saved.light_stt_chosen);
        let (roomy, _) = service_of(&dir.path().join("b"), nvidia(16.0), Arc::new(Kept::default()), with_light);
        assert!(!roomy.status().suggest_light_stt, "16 GB: not offered, still selectable");
    }

    /// T68.2: a new installation speaks with the voice of Aisana, nobody is switched over to it.
    #[test]
    fn the_voice_of_aisana_is_the_default_of_a_new_installation_only() {
        assert_eq!(read_settings(None).reply_engine, "aisana");
        assert_eq!(read_settings(Some(r#"{"speak":true}"#)).reply_engine, "piper");
        assert_eq!(read_settings(Some(r#"{"replyEngine":"piper"}"#)).reply_engine, "piper");
        assert_eq!(read_settings(Some(r#"{"replyEngine":"windows"}"#)).reply_engine, "windows");
        let new = read_settings(Some(r#"{"replyEngine":"aisana"}"#));
        assert_eq!((new.reply_timbre.as_str(), new.reply_english_voice.as_str()), ("F5", "aisana"));
    }

    /// T47.3: the larger recognition model is off by default, only for a video card with 6 GB, and replaces the small one.
    #[tokio::test]
    async fn the_accurate_recognition_needs_a_video_card_and_changes_the_plan() {
        let dir = tempfile::tempdir().unwrap();
        let mut files = manifest();
        files.push(entry("whisper-runtime-cuda", "runtime", "http://127.0.0.1:1/whisper-cuda.zip", b"cu"));
        files.push(entry("stt-small", "stt", "http://127.0.0.1:1/ggml-small-q5_1.bin", b"gg"));
        files.push(entry("stt-accurate", "stt", "http://127.0.0.1:1/ggml-large-v3-q5_0.bin", b"ac"));
        let ids = |s: &VoiceService| s.files().iter().map(|e| e.id.clone()).collect::<Vec<_>>();
        std::fs::create_dir_all(dir.path().join("gpu")).unwrap();
        let (gpu, _) = service_of(&dir.path().join("gpu"), nvidia(16.0), Arc::new(Kept::default()), files.clone());
        let status = gpu.status();
        assert!(!status.accurate_stt && status.accurate_stt_ok);
        gpu.set(VoiceSetArgs { light_stt: Some(true), ..Default::default() }).unwrap();
        let status = gpu.set(VoiceSetArgs { accurate_stt: Some(true), ..Default::default() }).unwrap();
        assert!(status.accurate_stt && !status.light_stt, "the larger model replaces the small one");
        assert_eq!(ids(&gpu).last().map(String::as_str), Some("stt-accurate"));
        let status = gpu.set(VoiceSetArgs { accurate_stt: Some(false), ..Default::default() }).unwrap();
        assert!(!status.accurate_stt);
        assert_eq!(ids(&gpu).last().map(String::as_str), Some("stt"));
        // 4 GB of video memory, or no video card: not offered, and asking for it is refused.
        for (name, hardware) in [("small", HardwareInfo { vram_gb: Some(4.0), ..nvidia(16.0) }), ("cpu", hw(None, 32.0))] {
            std::fs::create_dir_all(dir.path().join(name)).unwrap();
            let (svc, _) = service_of(&dir.path().join(name), hardware, Arc::new(Kept::default()), files.clone());
            assert!(!svc.status().accurate_stt_ok, "{name}");
            assert!(svc.set(VoiceSetArgs { accurate_stt: Some(true), ..Default::default() }).is_err(), "{name}");
        }
    }

    /// M54 (DATA_MODEL 12.2): in `commands` the recognition is the CPU build even on an NVIDIA card, so no CUDA context
    /// is ever made; the card serves it in `ai` or when "More accurate" is on.
    #[tokio::test]
    async fn in_commands_the_recognition_never_makes_a_cuda_context() {
        let dir = tempfile::tempdir().unwrap();
        let mut files = manifest();
        files.push(entry("whisper-runtime-cuda", "runtime", "http://127.0.0.1:1/whisper-cuda.zip", b"cu"));
        files.push(entry("stt-base", "stt", "http://127.0.0.1:1/ggml-base-q5_1.bin", b"bb"));
        let (svc, _) = service_of(dir.path(), nvidia(16.0), Arc::new(Kept::default()), files);
        let runtime = |s: &VoiceService| s.files()[1].id.clone();
        assert_eq!((runtime(&svc), svc.recognition_on_gpu()), ("whisper-runtime-cuda".to_string(), true), "ai: the card");
        svc.set(VoiceSetArgs { mode: Some(VoiceMode::Commands), ..Default::default() }).unwrap();
        assert_eq!((runtime(&svc), svc.recognition_on_gpu()), ("whisper-runtime".to_string(), false), "commands: the processor");
        assert!(svc.needed().iter().all(|e| e.id != "whisper-runtime-cuda"), "the CUDA build is not even needed on the disk");
        svc.set(VoiceSetArgs { accurate_stt: Some(true), ..Default::default() }).unwrap();
        assert_eq!((runtime(&svc), svc.files()[3].id.as_str()), ("whisper-runtime-cuda".to_string(), "stt"), "More accurate: the card and turbo");
        svc.set(VoiceSetArgs { accurate_stt: Some(false), ..Default::default() }).unwrap();
        assert_eq!(runtime(&svc), "whisper-runtime");
    }

    /// M54: `commands` takes `stt-small`; "Lighter" is `stt-base`, and it and "More accurate" exclude each other.
    #[tokio::test]
    async fn lighter_recognition_is_base_and_replaces_more_accurate() {
        let dir = tempfile::tempdir().unwrap();
        let mut files = manifest();
        files.push(entry("stt-base", "stt", "http://127.0.0.1:1/ggml-base-q5_1.bin", b"bb"));
        files.push(entry("stt-small", "stt", "http://127.0.0.1:1/ggml-small-q5_1.bin", b"gg"));
        let (svc, _) = service_of(dir.path(), hw(Some(8.0), 16.0), Arc::new(Kept::default()), files);
        svc.set(VoiceSetArgs { mode: Some(VoiceMode::Commands), ..Default::default() }).unwrap();
        let stt = |s: &VoiceService| s.files()[3].id.clone();
        assert_eq!(stt(&svc), "stt-small");
        let s = svc.set(VoiceSetArgs { lighter_stt: Some(true), ..Default::default() }).unwrap();
        assert_eq!((stt(&svc), s.lighter_stt, s.accurate_stt), ("stt-base".to_string(), true, false));
        let s = svc.set(VoiceSetArgs { accurate_stt: Some(true), ..Default::default() }).unwrap();
        assert_eq!((stt(&svc), s.lighter_stt, s.accurate_stt), ("stt".to_string(), false, true));
        let s = svc.set(VoiceSetArgs { lighter_stt: Some(true), ..Default::default() }).unwrap();
        assert_eq!((stt(&svc), s.accurate_stt), ("stt-base".to_string(), false));
        assert!(svc.settings().lighter_stt, "saved");
    }

    #[test]
    fn the_accurate_model_is_the_large_whisper_of_the_same_publisher() {
        let manifest = crate::ai::download::parse_manifest(&std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shared/ai/manifest.json")).unwrap()).unwrap();
        let accurate = manifest.iter().find(|e| e.id == "stt-accurate").expect("the larger model");
        assert!(accurate.kind == "stt" && accurate.url.starts_with("https://huggingface.co/ggerganov/whisper.cpp/") && accurate.url.ends_with("/ggml-large-v3-q5_0.bin") && accurate.sha256.len() == 64 && accurate.license == "MIT");
    }

    #[tokio::test]
    async fn without_a_video_card_the_light_recognition_is_the_default_until_the_user_chooses() {
        let dir = tempfile::tempdir().unwrap();
        let mut files = manifest();
        files.push(entry("stt-small", "stt", "http://127.0.0.1:1/ggml-small-q5_1.bin", b"gg"));
        std::fs::create_dir_all(dir.path().join("cpu")).unwrap();
        let (cpu, _) = service_of(&dir.path().join("cpu"), hw(None, 16.0), Arc::new(Kept::default()), files.clone());
        let status = cpu.status();
        assert!(status.light_stt && status.auto_light_stt);
        // A hand wins, also after a restart of the agent.
        let status = cpu.set(VoiceSetArgs { light_stt: Some(false), ..Default::default() }).unwrap();
        assert!(!status.light_stt && !status.auto_light_stt);
        let (again, _) = service_of(&dir.path().join("cpu"), hw(None, 16.0), Arc::new(Kept::default()), files.clone());
        assert!(!again.status().light_stt);
        // The large model is on the disk already and the small one is not: nothing is switched or fetched by itself.
        let old = dir.path().join("old").join("ai").join("models");
        std::fs::create_dir_all(&old).unwrap();
        let large = files.iter().find(|e| e.id == "stt").unwrap();
        std::fs::write(old.join(url_file_name(&large.url)), vec![0u8; large.size as usize]).unwrap();
        let (kept, _) = service_of(&dir.path().join("old"), hw(None, 16.0), Arc::new(Kept::default()), files);
        assert!(!kept.status().light_stt && !kept.status().auto_light_stt);
    }

    fn service(dir: &Path, hardware: HardwareInfo) -> (VoiceService, Arc<Mutex<Vec<VoiceStatus>>>) {
        service_with(dir, hardware, Arc::new(Kept::default()))
    }

    fn service_with(dir: &Path, hardware: HardwareInfo, layers: Arc<dyn LayerMemory>) -> (VoiceService, Arc<Mutex<Vec<VoiceStatus>>>) {
        service_of(dir, hardware, layers, manifest())
    }

    fn service_of(dir: &Path, hardware: HardwareInfo, layers: Arc<dyn LayerMemory>, files: Vec<ManifestEntry>) -> (VoiceService, Arc<Mutex<Vec<VoiceStatus>>>) {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = seen.clone();
        let svc = VoiceService::new(
            tokio::runtime::Handle::current(),
            VoiceDeps {
                root: dir.join("ai"),
                settings_path: dir.join("voice.json"),
                manifest: files,
                hardware: Arc::new(Fixed(hardware)),
                mics: Arc::new(|| vec!["Mic A".to_string()]),
                downloader: Downloader::with_hosts(&["127.0.0.1"]),
                layers,
                emit: Arc::new(move |s| sink.lock().unwrap().push(s)),
                screen_help: Arc::new(|| false),
                language: Arc::new(|| "de".into()),
            },
        )
        .unwrap();
        (svc, seen)
    }

    #[tokio::test]
    async fn a_fresh_install_is_off_and_reports_the_size_of_the_recommended_model() {
        let dir = tempfile::tempdir().unwrap();
        let (svc, _) = service(dir.path(), hw(Some(8.0), 16.0));
        let s = svc.status();
        assert_eq!(s.state, VoiceState::Off);
        assert_eq!(s.model, ModelChoice::Standard);
        assert!((s.download_gb - 10.0 / 1e9).abs() < 1e-12); // 1 + 2 + 4 + 3 bytes of test data
        assert_eq!(s.mics, ["Mic A"]);
        let json = serde_json::to_value(&s).unwrap();
        assert_eq!(json["state"], "off");
        assert!(json.get("progress").is_none() && json.get("error").is_none(), "optional fields are omitted");
        assert!(json["hardware"].get("ramGb").is_some() && json.get("downloadGb").is_some() && json.get("phoneButton").is_some());
    }

    /// M51, M56: the languages of speech are up to three of the 11, the main one first; the phrase journal is off until asked.
    #[tokio::test]
    async fn the_languages_of_speech_are_up_to_three_known_ones_and_the_journal_is_off() {
        let dir = tempfile::tempdir().unwrap();
        let (svc, _) = service(dir.path(), hw(Some(8.0), 16.0));
        let s = svc.status();
        assert_eq!((s.speech_langs.len(), s.keep_phrases), (0, false));
        let s = svc.set(VoiceSetArgs { speech_langs: Some(vec!["RU".into(), "en".into(), "ru".into()]), keep_phrases: Some(true), ..Default::default() }).unwrap();
        assert_eq!((s.speech_langs, s.keep_phrases), (vec!["ru".to_string(), "en".to_string()], true));
        assert!(svc.set(VoiceSetArgs { speech_langs: Some(vec!["xx".into()]), ..Default::default() }).is_err());
        let three = VoiceSetArgs { speech_langs: Some(["ru", "en", "de"].map(String::from).to_vec()), ..Default::default() };
        assert!(svc.set(three).is_err_and(|e| e.starts_with("invalid_args")), "not cut without a word");
        assert_eq!(svc.settings().speech_langs, ["ru", "en"]);
        let json = serde_json::to_value(svc.status()).unwrap();
        assert_eq!((json["speechLangs"].clone(), json["keepPhrases"].clone()), (serde_json::json!(["ru", "en"]), serde_json::json!(true)));
    }

    /// The manifest of the tests with the files of M56.
    fn manifest_m56() -> Vec<ManifestEntry> {
        let mut m = manifest();
        m.push(entry("stt-small", "stt", "http://127.0.0.1:1/ggml-small-q5_1.bin", b"gg"));
        m.push(entry("wake-runtime", "wake", "http://127.0.0.1:1/sherpa.tar.bz2", b"r"));
        m.push(entry("stt-kkru", "stt-sherpa", "http://127.0.0.1:1/model.int8.onnx", b"kkru"));
        m.push(entry("stt-kkru-tokens", "stt-sherpa", "http://127.0.0.1:1/vocab.txt", b"tk"));
        m
    }

    /// Puts an entry of the manifest where the service looks for it.
    fn put(svc: &VoiceService, id: &str) {
        let e = svc.entry(id).expect("listed").clone();
        let target = target_of(&svc.inner.root, &e);
        let program = match id {
            "llama-runtime" => Some("llama-server.exe"),
            "whisper-runtime" => Some("whisper-server.exe"),
            "wake-runtime" => Some("sherpa-onnx-c-api.dll"),
            "vosk-runtime" => Some("libvosk.dll"),
            _ => None,
        };
        if id == VOSK_MODEL {
            // The archive holds one folder, named as the model, with the model inside.
            std::fs::create_dir_all(target.join("vosk-model-small-kz-0.42").join("am")).unwrap();
            return;
        }
        if let Some(program) = program {
            std::fs::create_dir_all(&target).unwrap();
            std::fs::write(target.join(program), b"x").unwrap();
            if id == "wake-runtime" {
                std::fs::write(target.join(crate::voice::wake::RUNTIME_DONE), b"").unwrap();
            }
        } else {
            std::fs::create_dir_all(target.parent().unwrap()).unwrap();
            std::fs::write(&target, vec![0u8; e.size as usize]).unwrap();
            if id == "stt-kkru" {
                crate::voice::stt_engine::complete_model(&target, e.size).unwrap();
            }
        }
    }

    fn speaks(svc: &VoiceService, langs: &[&str]) -> Vec<String> {
        svc.inner.state.lock().unwrap().settings.speech_langs = langs.iter().map(|l| l.to_string()).collect();
        svc.files().iter().map(|e| e.id.clone()).filter(|id| !id.starts_with("ll")).collect()
    }

    /// 0.82.0: a download counts what it brings, not what is on the disk already, and names the languages it is for.
    #[tokio::test]
    async fn a_download_counts_only_what_is_missing_and_names_its_languages() {
        let dir = tempfile::tempdir().unwrap();
        let (svc, _) = service_of(dir.path(), hw(None, 16.0), Arc::new(Kept::default()), manifest_m56());
        let langs = |svc: &VoiceService| {
            let missing: Vec<ManifestEntry> = svc.files().into_iter().filter(|e| !is_present(&svc.inner.root, e)).cloned().collect();
            (missing.iter().map(|e| e.id.clone()).collect::<Vec<_>>(), svc.langs_of(&missing.iter().collect::<Vec<_>>()))
        };
        speaks(&svc, &["ru", "en"]);
        assert!(langs(&svc).1.is_empty(), "with the model too it is the whole package, not a language");
        let rest: Vec<String> = svc.files().iter().map(|e| e.id.clone()).filter(|id| id != "stt-small").collect();
        for id in &rest {
            put(&svc, id);
        }
        assert_eq!(langs(&svc), (vec!["stt-small".to_string()], vec!["en".to_string()]));
    }

    /// T58.1: deleting a language removes only the model files no other chosen language needs; the download offered
    /// afterwards is for that language alone.
    #[tokio::test]
    async fn deleting_a_language_keeps_what_another_one_needs() {
        let dir = tempfile::tempdir().unwrap();
        let (svc, _) = service_of(dir.path(), hw(None, 16.0), Arc::new(Kept::default()), manifest_m56());
        let deletes = |svc: &VoiceService, lang: &str| svc.speech_files_of(lang).iter().map(|e| e.id.clone()).collect::<Vec<_>>();
        speaks(&svc, &["ru", "en"]);
        for id in svc.files().iter().map(|e| e.id.clone()).collect::<Vec<_>>() {
            put(&svc, &id);
        }
        let kkru = ["stt-kkru", "stt-kkru-tokens"];
        assert_eq!(deletes(&svc, "ru"), kkru);
        assert_eq!(deletes(&svc, "en"), ["stt-small"]);
        speaks(&svc, &["kk"]);
        assert_eq!(deletes(&svc, "kk"), kkru);
        speaks(&svc, &["ru", "kk"]);
        assert!(deletes(&svc, "ru").is_empty() && deletes(&svc, "kk").is_empty(), "stt-kkru stays while the other one is chosen");
        let files = svc.speech_files();
        assert_eq!((files.get("ru"), files.get("kk")), (Some(&0), Some(&0)));

        speaks(&svc, &["ru", "en"]);
        assert!(svc.speech_files()["en"] > 0);
        let status = svc.delete_speech("en").await.unwrap();
        assert!(!target_of(dir.path(), svc.entry("stt-small").unwrap()).exists());
        assert!(svc.there("stt-kkru").is_some() && svc.there("whisper-runtime").is_some(), "ru and the runtimes stay");
        assert_eq!(status.speech_langs, ["ru", "en"]);
        assert!(!status.speech_files.contains_key("en") && status.speech_update_bytes.is_some());
        let missing: Vec<&ManifestEntry> = svc.needed().into_iter().filter(|e| !is_present(&svc.inner.root, e)).collect();
        assert_eq!(svc.langs_of(&missing), ["en"]);
        assert!(svc.delete_speech("de").await.is_err(), "only a chosen language");
    }

    /// M56 (DATA_MODEL.md 12.2): the files follow the languages of speech.
    #[tokio::test]
    async fn the_recognition_files_follow_the_languages_of_speech() {
        let dir = tempfile::tempdir().unwrap();
        let (svc, _) = service_of(dir.path(), hw(None, 16.0), Arc::new(Kept::default()), manifest_m56());
        let kkru = ["wake-runtime", "stt-kkru", "stt-kkru-tokens"];
        for mode in [VoiceMode::Ai, VoiceMode::Commands] {
            svc.inner.state.lock().unwrap().settings.mode = Some(mode);
            assert_eq!(speaks(&svc, &["ru"]), kkru);
            assert_eq!(speaks(&svc, &["kk", "ru"]), kkru);
            assert_eq!(speaks(&svc, &["en"]), ["whisper-runtime", "stt-small"]);
            assert_eq!(speaks(&svc, &["ru", "en"]), [&["whisper-runtime", "stt-small"][..], &kkru].concat());
        }
        svc.inner.state.lock().unwrap().settings.mode = Some(VoiceMode::Ai);
        svc.inner.state.lock().unwrap().settings.light_stt_chosen = true;
        assert_eq!(speaks(&svc, &["de"]), ["whisper-runtime", "stt"], "the larger model in `ai`, as before");
        assert_eq!(speaks(&svc, &["en", "de", "ru"]), [&["whisper-runtime", "stt"][..], &kkru].concat());
        assert!(svc.listed());
    }

    /// T64.5 (D-57): the library and the model of Vosk belong to Kazakh alone: without `kk` among the languages they are
    /// neither downloaded nor handed to the supervisor, even when they are on the disk, so Vosk is never loaded.
    #[tokio::test]
    async fn vosk_is_there_only_for_kazakh() {
        let dir = tempfile::tempdir().unwrap();
        let mut manifest = manifest_m56();
        manifest.push(entry(VOSK_RUNTIME, "vosk", "http://127.0.0.1:1/vosk.zip", b"v"));
        manifest.push(entry(VOSK_MODEL, "vosk", "http://127.0.0.1:1/kz.zip", b"kz"));
        let (svc, _) = service_of(dir.path(), hw(None, 16.0), Arc::new(Kept::default()), manifest);
        svc.inner.state.lock().unwrap().settings.mode = Some(VoiceMode::Commands);
        let vosk = [VOSK_RUNTIME, VOSK_MODEL];
        for langs in [&["ru"][..], &["en"], &["ru", "en"]] {
            assert!(!speaks(&svc, langs).iter().any(|id| vosk.contains(&id.as_str())), "{langs:?}");
        }
        for langs in [&["kk"][..], &["kk", "ru"], &["ru", "en", "kk"]] {
            let files = speaks(&svc, langs);
            assert_eq!(files[files.len() - 2..], vosk, "{langs:?}");
            assert!(svc.listed());
        }
        // Everything on the disk, Kazakh chosen: Vosk is configured, with its grammar of the table of phrases.
        speaks(&svc, &["kk", "ru"]);
        for id in svc.files().iter().map(|e| e.id.clone()).collect::<Vec<_>>() {
            put(&svc, &id);
        }
        let cfg = svc.supervisor_config().expect("ready");
        let vosk_cfg = cfg.vosk.expect("Kazakh is chosen");
        assert!(vosk_cfg.library.ends_with("libvosk.dll") && vosk_cfg.model.ends_with("vosk-model-small-kz-0.42"));
        let grammar = std::fs::read_to_string(&vosk_cfg.grammar).unwrap();
        assert!(grammar.contains("музыканы қос") && grammar.ends_with(r#""[unk]"]"#));
        // Kazakh is let go: the files stay, but nothing of Vosk is handed on.
        speaks(&svc, &["ru"]);
        assert!(svc.supervisor_config().expect("ru works").vosk.is_none());
        // The files of Vosk missing: no Vosk, no failure.
        speaks(&svc, &["kk"]);
        std::fs::remove_dir_all(target_of(&svc.inner.root, svc.entry(VOSK_MODEL).unwrap())).unwrap();
        assert!(svc.supervisor_config().is_some_and(|c| c.vosk.is_none()));
    }

    /// M56: a PC that had voice control keeps it while the recognition of its language is not downloaded yet; once
    /// it is, whisper is not used any more. The model of ru and kk counts with its metadata appended.
    #[tokio::test]
    async fn an_update_keeps_the_old_recognition_until_the_new_one_is_there() {
        let dir = tempfile::tempdir().unwrap();
        let (svc, _) = service_of(dir.path(), hw(None, 16.0), Arc::new(Kept::default()), manifest_m56());
        svc.inner.state.lock().unwrap().settings.mode = Some(VoiceMode::Commands);
        speaks(&svc, &["ru"]);
        for id in ["llama-runtime", "whisper-runtime", "stt-small"] {
            put(&svc, id);
        }
        assert!(svc.installed() && !svc.complete());
        assert_eq!(svc.status().speech_update_bytes, Some(1 + 4 + 2));
        let cfg = svc.supervisor_config().expect("the old recognition works");
        assert!(cfg.sherpa.is_none() && cfg.whisper_model.ends_with("ggml-small-q5_1.bin"));
        for id in ["wake-runtime", "stt-kkru", "stt-kkru-tokens"] {
            put(&svc, id);
        }
        assert!(svc.complete());
        assert_eq!(svc.status().speech_update_bytes, None);
        let cfg = svc.supervisor_config().expect("ready");
        assert!(cfg.whisper_model.as_os_str().is_empty() && cfg.sherpa.is_some_and(|s| s.model.ends_with("model.int8.onnx")));
    }

    /// M49: a weak PC is commands only: the model is not in the download; "Smart answers" is chosen once the model is
    /// there (T78.14). A strong PC has the model in its plan.
    #[tokio::test]
    async fn a_weak_pc_downloads_no_model_until_smart_answers_are_on() {
        let dir = tempfile::tempdir().unwrap();
        let (weak, _) = service(dir.path(), hw(Some(0.1), 7.8));
        let s = weak.status();
        assert_eq!((s.weak_pc, s.commands_only, s.smart_answers), (true, true, false));
        assert!((s.download_gb - 5.0 / 1e9).abs() < 1e-12, "the recognition and its program only: {}", s.download_gb);
        assert_eq!((s.model, s.smart.ready, s.smart.left_bytes), (ModelChoice::Light, false, 3), "the light model and its program");
        let smart = VoiceSetArgs { smart_answers: Some(true), ..Default::default() };
        assert_eq!(weak.set(smart.clone()).err().as_deref(), Some("not_downloaded"));
        put(&weak, "llama-runtime");
        put(&weak, "llm-light");
        let s = weak.set(smart).unwrap();
        assert_eq!((s.weak_pc, s.commands_only, s.smart_answers), (true, false, true));
        assert!(weak.settings().smart_answers);
        let other = tempfile::tempdir().unwrap();
        let (strong, _) = service(other.path(), hw(Some(8.0), 16.0));
        let s = strong.status();
        assert_eq!((s.weak_pc, s.commands_only, s.smart_answers), (false, false, true));
    }

    /// T54.1: the mode on any PC; the earlier "Smart answers" of a weak PC carries over; a downloaded model stays.
    #[tokio::test]
    async fn the_mode_is_chosen_on_any_pc_and_the_old_flag_carries_over() {
        let old = |smart: bool| VoiceSettings { smart_answers: smart, ..Default::default() };
        assert_eq!((old(false).mode_for(true), old(true).mode_for(true), old(false).mode_for(false)), (VoiceMode::Commands, VoiceMode::Ai, VoiceMode::Ai));
        let saved: VoiceSettings = serde_json::from_str(r#"{"smartAnswers":true}"#).unwrap();
        assert_eq!((saved.mode, saved.mode_for(true)), (None, VoiceMode::Ai), "a file of 0.80 keeps its choice");
        let dir = tempfile::tempdir().unwrap();
        let (strong, _) = service(dir.path(), hw(Some(8.0), 16.0));
        let s = strong.set(VoiceSetArgs { mode: Some(VoiceMode::Commands), ..Default::default() }).unwrap();
        assert_eq!((s.mode, s.commands_only, s.weak_pc), (VoiceMode::Commands, true, false));
        assert!((s.download_gb - 5.0 / 1e9).abs() < 1e-12, "no model to fetch: {}", s.download_gb);
        assert_eq!(strong.settings().mode, Some(VoiceMode::Commands), "saved");
        // T54.2: the recognition of `commands` leaves after a minute unless it is kept.
        assert_eq!((strong.quiet_ms(), s.stt_keep_loaded), (COMMANDS_STT_UNLOAD_MS, false));
        let s = strong.set(VoiceSetArgs { stt_keep_loaded: Some(true), ..Default::default() }).unwrap();
        assert_eq!((strong.quiet_ms(), s.stt_keep_loaded), (u64::from(DEFAULT_UNLOAD_MIN) * 60_000, true));
        strong.set(VoiceSetArgs { stt_keep_loaded: Some(false), ..Default::default() }).unwrap();
        put(&strong, "llama-runtime");
        put(&strong, "llm-standard");
        let s = strong.set(VoiceSetArgs { mode: Some(VoiceMode::Ai), ..Default::default() }).unwrap();
        assert_eq!((s.mode, s.commands_only), (VoiceMode::Ai, false));
        assert_eq!(strong.quiet_ms(), u64::from(DEFAULT_UNLOAD_MIN) * 60_000, "in ai it leaves with the model");
    }

    #[tokio::test]
    async fn set_saves_settings_validates_the_hotkey_and_emits() {
        let dir = tempfile::tempdir().unwrap();
        let (svc, seen) = service(dir.path(), hw(None, 8.0));
        assert_eq!(svc.set(VoiceSetArgs { unload_after_min: Some(100_000), ..Default::default() }).unwrap().unload_after_min, MAX_UNLOAD_MIN);
        assert_eq!(svc.set(VoiceSetArgs { unload_after_min: Some(1), ..Default::default() }).unwrap().unload_after_min, 1);
        let s = svc.set(VoiceSetArgs { speak: Some(true), keep_loaded: Some(true), hotkey: Some(vec!["Ctrl".into(), "F9".into()]), ..Default::default() }).unwrap();
        assert!(s.speak && s.keep_loaded);
        assert_eq!(s.hotkey, ["ctrl", "f9"]);
        assert!(!seen.lock().unwrap().is_empty(), "voice-status was emitted");
        let saved: VoiceSettings = serde_json::from_str(&std::fs::read_to_string(dir.path().join("voice.json")).unwrap()).unwrap();
        assert_eq!(saved.hotkey, ["ctrl", "f9"]);
        assert!(svc.set(VoiceSetArgs { hotkey: Some(vec![]), ..Default::default() }).is_err());
        assert!(svc.set(VoiceSetArgs { hotkey: Some(vec!["a b".into()]), ..Default::default() }).is_err());
        // A second service on the same files reads the settings back.
        let (again, _) = service(dir.path(), hw(None, 8.0));
        assert!(again.status().speak);
    }

    #[tokio::test]
    async fn set_saves_every_field_of_the_flat_camel_case_payload() {
        let dir = tempfile::tempdir().unwrap();
        let (svc, _) = service(dir.path(), hw(None, 8.0));
        // What the settings window sends: flat camelCase keys.
        let args: VoiceSetArgs = serde_json::from_value(serde_json::json!({
            "model": "light", "hotkey": ["Ctrl", "F8"], "keepLoaded": true, "speak": true, "phoneButton": false, "mic": "Headset"
        }))
        .unwrap();
        svc.set(args).unwrap();
        let (again, _) = service(dir.path(), hw(None, 8.0));
        let s = again.status();
        assert_eq!(s.model, ModelChoice::Light);
        assert_eq!(s.hotkey, ["ctrl", "f8"]);
        assert!(s.keep_loaded && s.speak && !s.phone_button);
        assert_eq!(s.mic.as_deref(), Some("Headset"));
    }

    #[tokio::test]
    async fn the_model_choice_switches_the_planned_download_and_the_size() {
        let dir = tempfile::tempdir().unwrap();
        let (svc, _) = service(dir.path(), hw(Some(8.0), 16.0));
        let before = svc.status().download_gb;
        let s = svc.set(VoiceSetArgs { model: Some(ModelChoice::Light), ..Default::default() }).unwrap();
        assert_eq!(s.model, ModelChoice::Light);
        assert!(s.download_gb < before);
    }

    /// T38.4: after a pause the status says what is left; with nothing on the disk, or everything, it says nothing.
    #[tokio::test]
    async fn the_rest_of_a_paused_download_is_counted() {
        let dir = tempfile::tempdir().unwrap();
        let (svc, _) = service(dir.path(), hw(None, 16.0));
        assert_eq!(svc.status().remaining_bytes, None);
        assert!(serde_json::to_value(svc.status()).unwrap().get("remainingBytes").is_none());
        let root = dir.path().join("ai");
        // 1 + 2 + 4 + 3 bytes of test data: the first runtime is unpacked, the second archive is half there, the model
        // is partly there.
        let files: Vec<ManifestEntry> = svc.files().into_iter().cloned().collect();
        std::fs::create_dir_all(target_of(&root, &files[0])).unwrap();
        for (e, bytes) in [(&files[1], 2), (&files[2], 3)] {
            let dest = download_file(&root, e);
            std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
            std::fs::write(super::super::download::part_path(&dest), vec![0u8; bytes]).unwrap();
        }
        let s = svc.status();
        assert_eq!((s.state, s.remaining_bytes), (VoiceState::Off, Some(1 + 3)));
        assert_eq!(serde_json::to_value(&s).unwrap()["remainingBytes"], 4);
    }

    #[tokio::test]
    async fn remove_erases_the_ai_folder_and_returns_to_off() {
        let dir = tempfile::tempdir().unwrap();
        let (svc, _) = service(dir.path(), hw(None, 8.0));
        std::fs::create_dir_all(dir.path().join("ai").join("models")).unwrap();
        std::fs::write(dir.path().join("ai").join("models").join("x.gguf"), b"x").unwrap();
        let s = svc.remove().await;
        assert_eq!(s.state, VoiceState::Off);
        assert!(!dir.path().join("ai").exists());
    }

    #[tokio::test]
    async fn an_unreachable_host_ends_in_an_error_state_and_cancel_returns_to_off() {
        let dir = tempfile::tempdir().unwrap();
        let (svc, _) = service(dir.path(), hw(None, 8.0));
        // Nothing listens on 127.0.0.1:1: the download fails at once (or is cancelled); no real network is used.
        let started = svc.enable();
        assert_eq!(started.state, VoiceState::Downloading);
        svc.cancel();
        for _ in 0..100 {
            if svc.status().state != VoiceState::Downloading {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(matches!(svc.status().state, VoiceState::Off | VoiceState::Error));
    }
}

#[cfg(test)]
#[path = "smart_tests.rs"]
mod smart_tests;

#[cfg(test)]
mod t808_error_tests {
    #[test]
    fn t808_a_taken_shortcut_is_not_hidden_by_another_trouble() {
        let said = super::errors_of([None, Some("not_downloaded".into()), None, Some("The hotkey Ctrl+Alt+Space is used by another program".into())]);
        assert_eq!(said.as_deref(), Some("not_downloaded; The hotkey Ctrl+Alt+Space is used by another program"));
        assert_eq!(super::errors_of([None, None, None, None]), None);
    }
}
