//! T33.1: the neural voice of the answers and of "read aloud": which voices there are (the manifest), what is on the disk,
//! the download of a voice with the runtime and espeak-ng, and a reading through the worker process (`piper_engine`).
//! espeak-ng is a separate program under GPL-3.0: it is run as a process and its text output is read, nothing more.
//! Whatever goes wrong here, the caller reads the text with the voice of Windows; the log gets one line without the text.
//! T68.2: the voice of Aisana is read the same way: Supertonic 3 for its languages, a Piper model for Kazakh and, for
//! whoever asks, Kokoro "Heart" for English. A reading names its voice by an id: an id of the manifest, `aisana:<lang>:<timbre>`,
//! `aisana-kk` or `heart`.

use std::collections::BTreeMap;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;

use super::piper::{assemble, parse_config, sentences, Clause, VoiceConfig};
use super::piper_engine::{Command as Order, Model, VoiceFiles};
use super::tts_ort::{DEFAULT_TIMBRE, SUPERTONIC_LANGS, TIMBRES};
use crate::ai::download::{extract_archive, sha256_file, Downloader, ManifestEntry};

/// The longest the worker may take to load a voice.
const LOAD_LIMIT: Duration = Duration::from_secs(30);
/// The longest silence of the worker during a reading before it counts as stuck.
const STUCK: Duration = Duration::from_secs(60);
/// How often "stop" is looked for while the worker speaks (T33.1: at most 200 ms to silence).
const POLL: Duration = Duration::from_millis(25);
const ESPEAK_LIMIT: Duration = Duration::from_secs(10);

pub const RUNTIME_ID: &str = "tts-runtime";
pub const ESPEAK_ID: &str = "espeak-ng";

/// T68.2: what the settings window downloads and deletes as one voice.
pub const AISANA: &str = "aisana";
pub const HEART: &str = "heart";
/// The route of a Kazakh reading of Aisana.
const AISANA_KK: &str = "aisana-kk";
/// The packages of those voices in the manifest (kind `tts-pack`).
const SUPERTONIC_ID: &str = "tts-supertonic-3";
const ISSAI_ID: &str = "tts-issai-kk";
const KOKORO_ID: &str = "tts-kokoro-heart";
/// The speaker of the ISSAI model that the owner chose: KazakhTTS F1 "Raya".
const ISSAI_RAYA: i32 = 3;

/// The licenses a voice of the manifest may have (T33.1); a test fails on any other.
pub const VOICE_LICENSES: [&str; 4] = ["MIT", "Apache-2.0", "CC0-1.0", "CC-BY-4.0"];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Engine {
    /// T68.2: the voice of Aisana where it is downloaded and speaks the language; otherwise as with `Piper`.
    #[default]
    Aisana,
    /// The Piper voice when one of the language is there, the voice of Windows otherwise.
    Piper,
    Windows,
}

impl Engine {
    pub fn parse(name: &str) -> Option<Engine> {
        match name {
            "aisana" => Some(Engine::Aisana),
            "piper" => Some(Engine::Piper),
            "windows" => Some(Engine::Windows),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Engine::Aisana => "aisana",
            Engine::Piper => "piper",
            Engine::Windows => "windows",
        }
    }
}

/// What the user chose (kept in `voice.json`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReplySettings {
    pub engine: Engine,
    /// Language -> voice id.
    pub selected: BTreeMap<String, String>,
    /// T68.2: the timbre of Aisana, one of `TIMBRES`; anything else reads as the default.
    pub timbre: String,
    /// T68.2: English is read by Kokoro "Heart".
    pub heart: bool,
}

impl ReplySettings {
    pub fn timbre(&self) -> &'static str {
        TIMBRES.into_iter().find(|t| *t == self.timbre).unwrap_or(DEFAULT_TIMBRE)
    }
}

/// What of the voice of Aisana can read now: the model with its runtime, the Kazakh voice, Heart.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Ready {
    pub supertonic: bool,
    pub kazakh: bool,
    pub heart: bool,
}

/// The voice of Aisana that reads a text of `lang`, if she does.
pub fn aisana_for(settings: &ReplySettings, ready: Ready, lang: &str) -> Option<String> {
    if settings.engine != Engine::Aisana {
        return None;
    }
    if lang == "en" && settings.heart && ready.heart {
        return Some(HEART.to_string());
    }
    if lang == "kk" {
        return ready.kazakh.then(|| AISANA_KK.to_string());
    }
    (ready.supertonic && SUPERTONIC_LANGS.contains(&lang)).then(|| aisana_id(lang, settings.timbre()))
}

pub fn aisana_id(lang: &str, timbre: &str) -> String {
    format!("{AISANA}:{lang}:{timbre}")
}

/// Whether `id` is a voice of Aisana (she says her name, not the Latin spelling of it).
pub fn is_aisana(id: &str) -> bool {
    id == HEART || id == AISANA_KK || id.split(':').next() == Some(AISANA)
}

/// The language a voice of Aisana reads by its id, for the sample of "Listen".
pub fn aisana_lang(id: &str) -> Option<&str> {
    match id {
        HEART => Some("en"),
        AISANA_KK => Some("kk"),
        _ => id.strip_prefix("aisana:")?.split(':').next(),
    }
}

/// A voice of the manifest.
#[derive(Debug, Clone, PartialEq)]
pub struct Voice {
    pub id: String,
    pub lang: String,
    pub name: String,
    pub model: ManifestEntry,
    pub config: ManifestEntry,
}

/// The voices of the manifest: an entry of kind `tts-voice` with its `<id>-config` of kind `tts-config`.
pub fn catalogue(manifest: &[ManifestEntry]) -> Vec<Voice> {
    manifest
        .iter()
        .filter(|e| e.kind == "tts-voice")
        .filter_map(|model| {
            let config = manifest.iter().find(|c| c.kind == "tts-config" && c.id == format!("{}-config", model.id))?;
            let id = model.id.clone();
            Some(Voice { lang: model.lang.clone()?, name: model.name.clone()?, model: model.clone(), config: config.clone(), id })
        })
        .collect()
}

/// Which voice reads a text of `lang`: the chosen one if it is on the disk, else the first that is; `None` = Windows.
pub fn choose(settings: &ReplySettings, voices: &[Voice], installed: &dyn Fn(&str) -> bool, lang: &str) -> Option<String> {
    if settings.engine == Engine::Windows {
        return None;
    }
    let chosen = settings.selected.get(lang).filter(|id| voices.iter().any(|v| v.lang == lang && v.id == **id) && installed(id));
    chosen.cloned().or_else(|| voices.iter().find(|v| v.lang == lang && installed(&v.id)).map(|v| v.id.clone()))
}

/// Where everything of the neural voice lives.
#[derive(Debug, Clone)]
pub struct Dirs {
    /// `%LOCALAPPDATA%\Aisana\ai`
    pub ai: PathBuf,
    /// `%LOCALAPPDATA%\Aisana\tools`
    pub tools: PathBuf,
}

impl Dirs {
    pub fn of(ai: &Path) -> Dirs {
        Dirs { ai: ai.to_path_buf(), tools: ai.parent().map_or_else(|| ai.join("tools"), |p| p.join("tools")) }
    }

    pub fn voice(&self, id: &str) -> PathBuf {
        self.ai.join("tts").join("voices").join(id)
    }

    fn versioned(base: PathBuf, e: &ManifestEntry) -> PathBuf {
        base.join(format!("{}-{}", e.id, &e.sha256[..8.min(e.sha256.len())]))
    }

    pub fn runtime(&self, e: &ManifestEntry) -> PathBuf {
        Dirs::versioned(self.ai.join("tts"), e)
    }

    pub fn espeak(&self, e: &ManifestEntry) -> PathBuf {
        Dirs::versioned(self.tools.join("espeak-ng"), e)
    }
}

const MODEL: &str = "model.onnx";
const TOKENS: &str = "tokens.txt";
const CONFIG: &str = "voice.json";

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VoiceEntry {
    pub id: String,
    pub lang: String,
    pub name: String,
    pub size_mb: u64,
    pub installed: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PackEntry {
    pub installed: bool,
    pub size_mb: u64,
    pub license: String,
    /// The languages it speaks.
    pub langs: Vec<String>,
}

/// The state of the "voice of the answers" block of the settings window (`reply_voice_*`).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReplyVoiceState {
    pub engine: &'static str,
    pub voices: Vec<VoiceEntry>,
    pub selected_by_lang: BTreeMap<String, String>,
    pub espeak_installed: bool,
    pub downloading_id: Option<String>,
    pub download_pct: Option<u8>,
    pub timbre: &'static str,
    /// `aisana` or `heart`: who reads English.
    pub english_voice: &'static str,
    pub aisana: PackEntry,
    pub heart: PackEntry,
}

struct Worker {
    voice: String,
    child: Child,
    stdin: ChildStdin,
    lines: mpsc::Receiver<String>,
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

type Settings = Box<dyn Fn() -> ReplySettings + Send + Sync>;

pub struct Piper {
    dirs: Dirs,
    manifest: Vec<ManifestEntry>,
    downloader: Downloader,
    settings: Settings,
    /// The executable that runs as the worker: this one.
    worker_exe: PathBuf,
    /// The loaded voices, the one used last at the end.
    workers: Mutex<Vec<Worker>>,
    /// T70.4: when a voice was last asked for or finished reading.
    used: Mutex<Instant>,
    ids: AtomicU64,
    /// The voice being downloaded and how far it is.
    download: Mutex<Option<(String, u8)>>,
}

impl Piper {
    pub fn new(dirs: Dirs, manifest: Vec<ManifestEntry>, downloader: Downloader, settings: Settings) -> Piper {
        let worker_exe = std::env::current_exe().unwrap_or_else(|_| "aisana-agent.exe".into());
        Piper { dirs, manifest, downloader, settings, worker_exe, workers: Mutex::new(Vec::new()), used: Mutex::new(Instant::now()), ids: AtomicU64::new(0), download: Mutex::new(None) }
    }

    pub fn voices(&self) -> Vec<Voice> {
        catalogue(&self.manifest)
    }

    fn entry(&self, id: &str) -> Result<&ManifestEntry, String> {
        self.manifest.iter().find(|e| e.id == id).ok_or_else(|| "The voice package list is incomplete".to_string())
    }

    pub fn installed(&self, id: &str) -> bool {
        let dir = self.dirs.voice(id);
        [MODEL, TOKENS, CONFIG].iter().all(|f| dir.join(f).is_file())
    }

    fn library(&self) -> Option<PathBuf> {
        let e = self.entry(RUNTIME_ID).ok()?;
        crate::ai::service::find_file(&self.dirs.runtime(e), "sherpa-onnx-c-api.dll")
    }

    pub fn espeak_exe(&self) -> Option<PathBuf> {
        let e = self.entry(ESPEAK_ID).ok()?;
        crate::ai::service::find_file(&self.dirs.espeak(e), "espeak-ng.exe")
    }

    pub fn state(&self) -> ReplyVoiceState {
        let settings = (self.settings)();
        let voices = self.voices();
        let selected = voices.iter().map(|v| v.lang.clone()).collect::<std::collections::BTreeSet<_>>().into_iter().filter_map(|lang| {
            let wanted = settings.selected.get(&lang).filter(|id| voices.iter().any(|v| v.lang == lang && v.id == **id)).cloned();
            let id = wanted.or_else(|| voices.iter().find(|v| v.lang == lang && self.installed(&v.id)).map(|v| v.id.clone()))?;
            Some((lang, id))
        });
        let download = self.download.lock().unwrap().clone();
        ReplyVoiceState {
            engine: settings.engine.name(),
            selected_by_lang: selected.collect(),
            voices: voices.iter().map(|v| VoiceEntry { id: v.id.clone(), lang: v.lang.clone(), name: v.name.clone(), size_mb: (v.model.size + v.config.size + 500_000) / 1_000_000, installed: self.installed(&v.id) }).collect(),
            espeak_installed: self.espeak_exe().is_some(),
            downloading_id: download.as_ref().map(|d| d.0.clone()),
            download_pct: download.map(|d| d.1),
            timbre: settings.timbre(),
            english_voice: if settings.heart { HEART } else { AISANA },
            aisana: self.pack_entry(AISANA),
            heart: self.pack_entry(HEART),
        }
    }

    // ---- The voice of Aisana (T68.2) ------------------------------------------------------------------------------

    /// The folder of a package of the manifest, named by its hash: a new package is a new folder.
    fn pack(&self, id: &str) -> Option<PathBuf> {
        let e = self.manifest.iter().find(|e| e.id == id && e.kind == "tts-pack")?;
        Some(Dirs::versioned(self.dirs.ai.join("tts"), e))
    }

    fn pack_there(&self, id: &str) -> bool {
        let files: &[&str] = match id {
            SUPERTONIC_ID => &["onnx/duration_predictor.onnx", "onnx/text_encoder.onnx", "onnx/vector_estimator.onnx", "onnx/vocoder.onnx", "onnx/tts.json", "onnx/unicode_indexer.json"],
            ISSAI_ID => &[MODEL, TOKENS, CONFIG],
            _ => &["model.onnx", "af_heart.bin", "tokenizer.json"],
        };
        self.pack(id).is_some_and(|dir| files.iter().all(|f| dir.join(f).is_file()))
    }

    fn onnxruntime(&self) -> Option<PathBuf> {
        let e = self.entry(RUNTIME_ID).ok()?;
        crate::ai::service::find_file(&self.dirs.runtime(e), "onnxruntime.dll")
    }

    fn ready(&self) -> Ready {
        let espeak = self.espeak_exe().is_some();
        Ready {
            supertonic: self.pack_there(SUPERTONIC_ID) && self.onnxruntime().is_some(),
            kazakh: self.pack_there(ISSAI_ID) && espeak && self.library().is_some(),
            heart: self.pack_there(KOKORO_ID) && espeak && self.onnxruntime().is_some(),
        }
    }

    fn packs_of(id: &str) -> Option<&'static [&'static str]> {
        match id {
            AISANA => Some(&[SUPERTONIC_ID, ISSAI_ID]),
            HEART => Some(&[KOKORO_ID]),
            _ => None,
        }
    }

    fn pack_entry(&self, id: &str) -> PackEntry {
        let ids = Piper::packs_of(id).unwrap_or_default();
        let entries: Vec<&ManifestEntry> = ids.iter().filter_map(|p| self.manifest.iter().find(|e| e.id == *p)).collect();
        let ready = self.ready();
        let mut licenses: Vec<String> = entries.iter().map(|e| e.license.clone()).collect();
        licenses.dedup();
        let langs: Vec<String> = if id == HEART { vec!["en".into()] } else { SUPERTONIC_LANGS.iter().copied().chain(["kk"]).map(String::from).collect() };
        PackEntry {
            installed: if id == HEART { ready.heart } else { ready.supertonic && ready.kazakh },
            size_mb: (entries.iter().map(|e| e.size).sum::<u64>() + 500_000) / 1_000_000,
            license: licenses.join(" · "),
            langs,
        }
    }

    // ---- Download -------------------------------------------------------------------------------------------------

    /// Downloads a voice, and with the first one the runtime and espeak-ng. One download at a time.
    pub async fn download(&self, id: &str) -> Result<(), String> {
        let packs = Piper::packs_of(id);
        let voice = self.voices().into_iter().find(|v| v.id == id);
        if packs.is_none() && voice.is_none() {
            return Err("There is no such voice".into());
        }
        {
            let mut running = self.download.lock().unwrap();
            if running.is_some() {
                return Err("A voice is being downloaded already".into());
            }
            *running = Some((id.to_string(), 0));
        }
        let done = match voice {
            Some(voice) => self.fetch_voice(&voice).await,
            None => self.fetch_packs(packs.unwrap_or_default()).await,
        };
        *self.download.lock().unwrap() = None;
        done
    }

    /// Downloads the runtime and espeak-ng when they are not there, unpacks them and gives the folder of the downloads.
    /// `more` is the size of what the caller downloads afterwards, for the percent.
    async fn fetch_programs(&self, more: u64) -> Result<(PathBuf, u64, u64), String> {
        let runtime = self.entry(RUNTIME_ID)?.clone();
        let espeak = self.entry(ESPEAK_ID)?.clone();
        let need_runtime = self.library().is_none();
        let need_espeak = self.espeak_exe().is_none();
        let total: u64 = more + if need_runtime { runtime.size } else { 0 } + if need_espeak { espeak.size } else { 0 };
        let mut finished = 0u64;
        let temp = self.dirs.ai.join("tts").join("download");
        std::fs::create_dir_all(&temp).map_err(|e| format!("Disk error: {e}"))?;
        if need_espeak {
            let msi = temp.join("espeak-ng.msi");
            self.fetch_file(&espeak, &msi, &mut finished, total).await?;
            let target = self.dirs.espeak(&espeak);
            let unpack_from = msi.clone();
            blocking(move || unpack_msi(&unpack_from, &target)).await?;
            let _ = std::fs::remove_file(&msi);
        }
        if need_runtime {
            let archive = temp.join("tts-runtime.tar.bz2");
            self.fetch_file(&runtime, &archive, &mut finished, total).await?;
            let (from, to) = (archive.clone(), self.dirs.runtime(&runtime));
            blocking(move || extract_archive(&from, &to).map_err(|e| e.to_string())).await?;
            let _ = std::fs::remove_file(&archive);
        }
        Ok((temp, finished, total))
    }

    async fn fetch_file(&self, entry: &ManifestEntry, dest: &Path, finished: &mut u64, total: u64) -> Result<(), String> {
        let before = *finished;
        *finished += entry.size;
        let cancel = AtomicBool::new(false);
        let slot = &self.download;
        self.downloader
            .fetch(entry, dest, &cancel, &mut |done| {
                if let Some(d) = slot.lock().unwrap().as_mut() {
                    d.1 = ((before + done).saturating_mul(100) / total.max(1)).min(99) as u8;
                }
            })
            .await
            .map_err(|e| e.to_string())
    }

    async fn fetch_voice(&self, voice: &Voice) -> Result<(), String> {
        let (temp, mut finished, total) = self.fetch_programs(voice.model.size + voice.config.size).await?;
        let model = temp.join(format!("{}.onnx", voice.id));
        let config = temp.join(format!("{}.json", voice.id));
        self.fetch_file(&voice.config, &config, &mut finished, total).await?;
        self.fetch_file(&voice.model, &model, &mut finished, total).await?;
        let target = self.dirs.voice(&voice.id);
        blocking(move || prepare_voice(&model, &config, &target)).await
    }

    async fn fetch_packs(&self, ids: &[&str]) -> Result<(), String> {
        let mut missing = Vec::new();
        for id in ids.iter().filter(|id| !self.pack_there(id)) {
            missing.push(self.entry(id)?.clone());
        }
        let (temp, mut finished, total) = self.fetch_programs(missing.iter().map(|e| e.size).sum()).await?;
        for entry in missing {
            let target = self.pack(&entry.id).ok_or("The voice package list is incomplete")?;
            let archive = temp.join(format!("{}.zip", entry.id));
            self.fetch_file(&entry, &archive, &mut finished, total).await?;
            let (from, kazakh, raw) = (archive.clone(), entry.id == ISSAI_ID, temp.join(&entry.id));
            blocking(move || {
                if !kazakh {
                    return extract_archive(&from, &target).map_err(|e| e.to_string());
                }
                // A Piper model: it is made fit for sherpa-onnx like the other Piper voices.
                extract_archive(&from, &raw).map_err(|e| e.to_string())?;
                prepare_voice(&raw.join(MODEL), &raw.join(CONFIG), &target)?;
                let _ = std::fs::remove_dir_all(&raw);
                Ok(())
            })
            .await?;
            let _ = std::fs::remove_file(&archive);
        }
        Ok(())
    }

    /// Deletes a voice. The runtime and espeak-ng stay for the others.
    pub fn remove(&self, id: &str) -> Result<(), String> {
        let folders: Vec<PathBuf> = match Piper::packs_of(id) {
            Some(packs) => packs.iter().filter_map(|p| self.pack(p)).collect(),
            None if self.voices().iter().any(|v| v.id == id) => vec![self.dirs.voice(id)],
            None => return Err("There is no such voice".into()),
        };
        // The worker holds the model.
        self.unload();
        for folder in folders {
            match std::fs::remove_dir_all(folder) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(format!("Cannot delete the voice: {e}")),
            }
        }
        Ok(())
    }

    // ---- Reading --------------------------------------------------------------------------------------------------

    /// The voice that would read a text of `lang` now; `None` means Windows.
    pub fn voice_for(&self, lang: &str) -> Option<String> {
        let settings = (self.settings)();
        if settings.engine == Engine::Aisana {
            if let Some(id) = aisana_for(&settings, self.ready(), lang) {
                return Some(id);
            }
        }
        let voice = choose(&settings, &self.voices(), &|id| self.installed(id), lang)?;
        (self.espeak_exe().is_some() && self.library().is_some()).then_some(voice)
    }

    /// A request of the user has begun and the answer will be spoken: the voice of `lang` is loaded meanwhile, so that
    /// its first sound does not wait for the load. Returns at once.
    pub fn warm(self: &Arc<Self>, lang: &str) {
        let Some(id) = self.voice_for(lang) else { return };
        let me = self.clone();
        std::thread::spawn(move || {
            let Ok(mut loaded) = me.workers.try_lock() else { return };
            me.touch();
            let ready = me.route(&id).and_then(|route| last_used(&mut loaded, route.key, running, || spawn_worker(&me.worker_exe, route.key, &route.files)).map(|_| ()));
            if let Err(why) = ready {
                tracing::warn!("neural voice: {why}");
            }
        });
    }

    fn touch(&self) {
        *self.used.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
    }

    /// T70.4: ends the workers that nobody asked for during `after` (`voice.unloadAfterMin`; zero = they stay). A voice
    /// that is reading holds the lock and is left alone; `true` when workers left.
    pub fn unload_if_idle(&self, after: Duration) -> bool {
        let Ok(mut loaded) = self.workers.try_lock() else { return false };
        let idle = !loaded.is_empty() && idle(*self.used.lock().unwrap_or_else(|e| e.into_inner()), Instant::now(), after);
        if idle {
            loaded.clear();
        }
        idle
    }

    /// Ends the workers (their memory is free at once).
    pub fn unload(&self) {
        self.workers.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }

    /// Reads `text` with the voice `id` and returns when it has been heard or `alive` says no. `on_sentence` is told each
    /// sentence as it begins to sound. An error before the first sound lets the caller use another voice.
    pub fn read(&self, id: &str, text: &str, speed: f32, alive: &dyn Fn() -> bool, on_sentence: &mut dyn FnMut(&str)) -> Result<(), Failed> {
        self.read_pieces(id, &[text], speed, alive, &mut |sentence, _, _| on_sentence(sentence))
    }

    /// `read` of a text given in pieces (T53.6): `on_sentence` is also told which piece the sentence belongs to and
    /// how long it sounds, when the worker says so.
    pub fn read_pieces(&self, id: &str, pieces: &[&str], speed: f32, alive: &dyn Fn() -> bool, on_sentence: &mut OnSentence) -> Result<(), Failed> {
        let silent = |why: String| Failed { why, heard: false };
        let (owners, all): (Vec<usize>, Vec<Vec<Clause>>) = pieces.iter().enumerate().flat_map(|(n, piece)| sentences(piece).into_iter().map(move |s| (n, s))).unzip();
        if all.is_empty() {
            return Ok(());
        }
        let route = self.route(id).map_err(silent)?;
        let mut loaded = self.workers.lock().unwrap_or_else(|e| e.into_inner());
        let worker = last_used(&mut loaded, route.key, running, || spawn_worker(&self.worker_exe, route.key, &route.files)).map_err(silent)?;
        // Lines of an earlier reading are of no interest.
        while worker.lines.try_recv().is_ok() {}
        let reading = self.ids.fetch_add(1, Ordering::SeqCst) + 1;
        let done = drive(worker, reading, &route, &all, &owners, speed, alive, on_sentence);
        if done.is_err() {
            loaded.pop();
        }
        self.touch();
        done
    }

    /// The sound of `text` in the voice `id`, made in this process and not played: for measurements and recordings
    /// (`examples/aisana_say.rs`). The second value of the closure's result is the sample rate.
    #[cfg(windows)]
    pub fn renderer(&self, id: &str, speed: f32) -> Result<impl FnMut(&str) -> Result<(Vec<f32>, u32), String>, String> {
        let route = self.route(id)?;
        let mut speaker = super::piper_engine::Speaker::open(&route.files)?;
        let route = Route { key: "", files: route.files, input: route.input, lang: route.lang, timbre: route.timbre };
        Ok(move |text: &str| {
            let (mut sound, mut rate) = (Vec::new(), 0);
            for clauses in sentences(text) {
                let sentence = clauses.iter().map(|c| format!("{}{}", c.text, c.end)).collect::<Vec<_>>().join(" ");
                for codes in route.input.codes(&clauses, &sentence, &|| true)? {
                    let (mut samples, from) = speaker.say(&codes, speed, &route.lang, &route.timbre)?;
                    super::piper_engine::lift(&mut samples, from);
                    rate = from;
                    sound.extend(samples);
                    sound.extend(std::iter::repeat_n(0.0, from as usize / 8));
                }
            }
            Ok((sound, rate))
        })
    }

    /// How the voice `id` is read: the worker that speaks it and what that worker is given.
    fn route<'a>(&self, id: &'a str) -> Result<Route<'a>, String> {
        let missing = || "the files of the voice are not there".to_string();
        let espeak = || self.espeak_exe().ok_or_else(|| "espeak-ng is not there".to_string());
        let onnxruntime = || self.onnxruntime().ok_or_else(|| "the speech runtime is not there".to_string());
        if let Some(rest) = id.strip_prefix("aisana:") {
            let (lang, timbre) = rest.split_once(':').filter(|(l, t)| SUPERTONIC_LANGS.contains(l) && TIMBRES.contains(t)).ok_or("There is no such voice")?;
            let dir = self.pack(SUPERTONIC_ID).ok_or_else(missing)?;
            return Ok(Route { key: AISANA, files: VoiceFiles { library: onnxruntime()?, model: Model::Supertonic { dir } }, input: Input::Text, lang: lang.into(), timbre: timbre.into() });
        }
        if id == HEART {
            let dir = self.pack(KOKORO_ID).ok_or_else(missing)?;
            let tokenizer: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("tokenizer.json")).map_err(|_| missing())?).map_err(|e| e.to_string())?;
            let vocab = kokoro_vocab(&tokenizer).ok_or_else(missing)?;
            return Ok(Route { key: HEART, files: VoiceFiles { library: onnxruntime()?, model: Model::Kokoro { dir } }, input: Input::Kokoro { vocab, espeak: espeak()? }, lang: String::new(), timbre: String::new() });
        }
        let (dir, speaker) = match id {
            AISANA_KK => (self.pack(ISSAI_ID).ok_or_else(missing)?, ISSAI_RAYA),
            _ => (self.dirs.voice(id), 0),
        };
        let config = parse_config(&std::fs::read_to_string(dir.join(CONFIG)).map_err(|e| e.to_string())?)?;
        let model = Model::Piper { model: dir.join(MODEL), tokens: dir.join(TOKENS), noise: [config.noise_scale, config.noise_w, config.length_scale], speaker };
        let files = VoiceFiles { library: self.library().ok_or("the speech runtime is not there")?, model };
        Ok(Route { key: id, files, input: Input::Piper { config, espeak: espeak()? }, lang: String::new(), timbre: String::new() })
    }
}

/// How a sentence becomes what the worker is given.
enum Input {
    /// The phonemes of espeak-ng, as the symbols of a Piper voice.
    Piper { config: VoiceConfig, espeak: PathBuf },
    /// The phonemes of espeak-ng, as the ids of Kokoro.
    Kokoro { vocab: BTreeMap<char, i32>, espeak: PathBuf },
    /// The characters themselves: Supertonic reads text.
    Text,
}

struct Route<'a> {
    /// The worker: every language and timbre of Supertonic is read by one.
    key: &'a str,
    files: VoiceFiles,
    input: Input,
    lang: String,
    timbre: String,
}

/// The most phonemes Kokoro takes at once (its style has 510 rows).
const KOKORO_MOST: usize = 500;

fn kokoro_vocab(tokenizer: &serde_json::Value) -> Option<BTreeMap<char, i32>> {
    let vocab = tokenizer.pointer("/model/vocab")?.as_object()?;
    Some(vocab.iter().filter_map(|(symbol, id)| {
        let mut chars = symbol.chars();
        let (one, None) = (chars.next()?, chars.next()) else { return None };
        Some((one, i32::try_from(id.as_i64()?).ok()?))
    }).collect())
}

/// The ids of Kokoro for a sentence from the IPA that espeak-ng wrote for each of its clauses, in parts it can take.
fn kokoro_codes(clauses: &[Clause], ipa: &[String], vocab: &BTreeMap<char, i32>) -> Vec<Vec<i32>> {
    let mut said = String::new();
    for (clause, raw) in clauses.iter().zip(ipa) {
        let mut flag = false;
        let words: String = raw
            .chars()
            .filter(|c| match c {
                '(' => {
                    flag = true;
                    false
                }
                ')' => {
                    flag = false;
                    false
                }
                _ => !flag,
            })
            .collect();
        let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
        if words.is_empty() {
            continue;
        }
        if !said.is_empty() {
            said.push(' ');
        }
        said.push_str(&words);
        said.push(clause.end);
    }
    let codes: Vec<i32> = said.chars().filter_map(|c| vocab.get(&c).copied()).collect();
    codes.chunks(KOKORO_MOST).map(<[i32]>::to_vec).collect()
}

impl Input {
    /// What the worker is given for one sentence: usually one list of codes, none when nothing is to be said.
    fn codes(&self, clauses: &[Clause], sentence: &str, alive: &dyn Fn() -> bool) -> Result<Vec<Vec<i32>>, String> {
        let ipa = |espeak: &Path, voice: &str| -> Result<Vec<String>, String> {
            clauses.iter().map(|clause| if alive() { phonemize(espeak, voice, &clause.text) } else { Ok(String::new()) }).collect()
        };
        Ok(match self {
            Input::Piper { config, espeak } => vec![config.encode(&assemble(clauses, &ipa(espeak, &config.espeak_voice)?))],
            Input::Kokoro { vocab, espeak } => kokoro_codes(clauses, &ipa(espeak, "en-us")?, vocab),
            Input::Text => vec![sentence.chars().map(|c| c as i32).collect()],
        }
        .into_iter()
        .filter(|codes| !codes.is_empty())
        .collect())
    }
}

fn idle(used: Instant, now: Instant, after: Duration) -> bool {
    !after.is_zero() && now.saturating_duration_since(used) >= after
}

/// T67.2: how many voices stay loaded. An answer in the other language of the speaker does not wait for a load.
const KEPT_VOICES: usize = 2;

trait Loaded {
    fn voice(&self) -> &str;
}

impl Loaded for Worker {
    fn voice(&self) -> &str {
        &self.voice
    }
}

fn running(worker: &mut Worker) -> bool {
    matches!(worker.child.try_wait(), Ok(None))
}

/// The loaded voice `id`, moved to the end of `loaded` as the one used last; loaded now when it is not there or has
/// died. Over `KEPT_VOICES` the one not used for the longest goes.
fn last_used<'a, W: Loaded>(loaded: &'a mut Vec<W>, id: &str, alive: impl Fn(&mut W) -> bool, load: impl FnOnce() -> Result<W, String>) -> Result<&'a mut W, String> {
    loaded.retain_mut(|w| alive(w));
    let worker = match loaded.iter().position(|w| w.voice() == id) {
        Some(at) => loaded.remove(at),
        None => {
            if loaded.len() >= KEPT_VOICES {
                loaded.remove(0);
            }
            load()?
        }
    };
    loaded.push(worker);
    Ok(loaded.last_mut().expect("just pushed"))
}

/// What is told when a sentence begins to sound: its words, the piece of the text it is of, the length of its sound.
pub type OnSentence<'a> = dyn FnMut(&str, usize, Option<std::time::Duration>) + 'a;

/// A reading that did not end well; `heard` says whether something had sounded already.
#[derive(Debug, Clone, PartialEq)]
pub struct Failed {
    pub why: String,
    pub heard: bool,
}

fn spawn_worker(exe: &Path, voice: &str, files: &VoiceFiles) -> Result<Worker, String> {
    let mut command = Command::new(exe);
    command.args(files.to_args()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    hide(&mut command);
    let mut child = command.spawn().map_err(|e| format!("the speech worker did not start: {e}"))?;
    let stdin = child.stdin.take().ok_or("no pipe to the speech worker")?;
    let stdout = child.stdout.take().ok_or("no pipe from the speech worker")?;
    let (tx, lines) = mpsc::channel();
    std::thread::spawn(move || {
        for line in std::io::BufReader::new(stdout).lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let worker = Worker { voice: voice.to_string(), child, stdin, lines };
    let until = Instant::now() + LOAD_LIMIT;
    loop {
        match worker.lines.recv_timeout(until.saturating_duration_since(Instant::now())) {
            Ok(line) if line == "ready" => return Ok(worker),
            Ok(line) if line.starts_with("error ") => return Err(line[6..].to_string()),
            Ok(_) => {}
            Err(_) => return Err("the voice did not load".into()),
        }
    }
}

/// One reading: the sentences go to the worker as their phonemes are ready, its lines are followed to the end.
#[allow(clippy::too_many_arguments)]
fn drive(worker: &mut Worker, id: u64, route: &Route, all: &[Vec<Clause>], owners: &[usize], speed: f32, alive: &dyn Fn() -> bool, on_sentence: &mut OnSentence) -> Result<(), Failed> {
    let mut heard = false;
    let mut spoken: Vec<(String, usize)> = Vec::new();
    let send = |stdin: &mut ChildStdin, order: Order, heard: bool| writeln!(stdin, "{}", order.line()).and_then(|()| stdin.flush()).map_err(|e| Failed { why: format!("the speech worker is gone: {e}"), heard });
    send(&mut worker.stdin, Order::Start { id, speed, lang: route.lang.clone(), timbre: route.timbre.clone() }, heard)?;
    let (mut next, mut finished) = (0, false);
    let mut quiet_since = Instant::now();
    loop {
        if !alive() {
            return send(&mut worker.stdin, Order::Stop, heard);
        }
        if next < all.len() {
            let clauses = &all[next];
            let sentence = clauses.iter().map(|c| format!("{}{}", c.text, c.end)).collect::<Vec<_>>().join(" ");
            let ready = route.input.codes(clauses, &sentence, alive).map_err(|why| Failed { why, heard })?;
            if !alive() {
                return send(&mut worker.stdin, Order::Stop, heard);
            }
            next += 1;
            for codes in ready {
                spoken.push((sentence.clone(), owners.get(next - 1).copied().unwrap_or(0)));
                send(&mut worker.stdin, Order::Add { id, codes }, heard)?;
            }
        } else if !finished {
            finished = true;
            send(&mut worker.stdin, Order::Finish { id }, heard)?;
        }
        // While sentences are left the lines are only looked at; afterwards they are waited for.
        let wait = if finished { POLL } else { Duration::ZERO };
        match worker.lines.recv_timeout(wait) {
            Ok(line) => {
                quiet_since = Instant::now();
                let mut words = line.split(' ');
                match (words.next(), words.next().and_then(|w| w.parse::<u64>().ok())) {
                    (Some("playing"), Some(of)) if of == id => {
                        heard = true;
                        if let Some((sentence, piece)) = words.next().and_then(|w| w.parse::<usize>().ok()).and_then(|i| spoken.get(i)) {
                            let length = words.next().and_then(|w| w.parse().ok()).map(std::time::Duration::from_millis);
                            on_sentence(sentence, *piece, length);
                        }
                    }
                    (Some("first"), Some(of)) if of == id => {
                        if let Some(ms) = words.next() {
                            tracing::info!(target: "voice", "neural voice: first sound after {ms} ms");
                        }
                    }
                    (Some("done"), Some(of)) if of == id => return Ok(()),
                    (Some("error"), _) => return Err(Failed { why: line.trim_start_matches("error ").to_string(), heard }),
                    _ => {}
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if finished && quiet_since.elapsed() >= STUCK {
                    return Err(Failed { why: "the speech worker is stuck".into(), heard });
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err(Failed { why: "the speech worker ended".into(), heard }),
        }
    }
}

fn hide(_command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        _command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
}

/// The IPA that espeak-ng writes for one clause. The text goes in on standard input: it is never part of a command line.
pub fn phonemize(espeak: &Path, voice: &str, text: &str) -> Result<String, String> {
    let home = espeak.parent().ok_or("espeak-ng has no folder")?;
    let mut path = std::ffi::OsString::from("--path=");
    path.push(home);
    let mut command = Command::new(espeak);
    command.arg(path).args(["-v", voice, "-q", "--ipa", "-b", "1", "--stdin"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    hide(&mut command);
    let mut child = command.spawn().map_err(|e| format!("espeak-ng did not start: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        // Without the new line espeak-ng loses the last character.
        stdin.write_all(format!("{}\n", text.replace(['\r', '\n'], " ")).as_bytes()).map_err(|e| format!("espeak-ng did not take the text: {e}"))?;
    }
    let mut stdout = child.stdout.take().ok_or("espeak-ng has no output")?;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut out = Vec::new();
        let read = std::io::Read::read_to_end(&mut stdout, &mut out);
        let _ = tx.send(read.map(|_| out));
    });
    let out = rx.recv_timeout(ESPEAK_LIMIT).map_err(|_| {
        let _ = child.kill();
        "espeak-ng did not answer".to_string()
    })?;
    let status = child.wait().map_err(|e| e.to_string())?;
    if !status.success() {
        return Err(format!("espeak-ng failed ({status})"));
    }
    Ok(String::from_utf8_lossy(&out.map_err(|e| e.to_string())?).into_owned())
}

/// The files of an installed MSI package taken out of it into `target`, without installing anything (`msiexec /a`).
fn unpack_msi(msi: &Path, target: &Path) -> Result<(), String> {
    let tmp = target.with_extension("tmp");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| format!("Disk error: {e}"))?;
    let mut command = Command::new("msiexec.exe");
    command.arg("/a").arg(msi).arg("/qn");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // msiexec wants the quotes around the value, not around the whole property.
        command.raw_arg(format!("TARGETDIR=\"{}\"", tmp.display()));
    }
    hide(&mut command);
    let status = command.status().map_err(|e| format!("msiexec did not start: {e}"))?;
    if !status.success() || crate::ai::service::find_file(&tmp, "espeak-ng.exe").is_none() {
        let _ = std::fs::remove_dir_all(&tmp);
        return Err(format!("espeak-ng could not be unpacked ({status})"));
    }
    let _ = std::fs::remove_dir_all(target);
    std::fs::rename(&tmp, target).map_err(|e| format!("Disk error: {e}"))
}

/// A downloaded voice made fit for sherpa-onnx: the model with its metadata, `tokens.txt` and the configuration. The
/// folder appears only when all of it is there.
pub fn prepare_voice(model: &Path, config: &Path, target: &Path) -> Result<(), String> {
    let disk = |e: std::io::Error| format!("Disk error: {e}");
    let json = std::fs::read_to_string(config).map_err(disk)?;
    let voice = parse_config(&json)?;
    let tmp = target.with_extension("tmp");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(disk)?;
    std::fs::rename(model, tmp.join(MODEL)).map_err(disk)?;
    let mut file = std::fs::OpenOptions::new().append(true).open(tmp.join(MODEL)).map_err(disk)?;
    file.write_all(&voice.onnx_metadata()).map_err(disk)?;
    drop(file);
    std::fs::write(tmp.join(TOKENS), voice.tokens()).map_err(disk)?;
    std::fs::write(tmp.join(CONFIG), json).map_err(disk)?;
    let _ = std::fs::remove_file(config);
    let _ = std::fs::remove_dir_all(target);
    std::fs::rename(&tmp, target).map_err(disk)
}

/// Checks a downloaded file against the manifest (used by tools that bring the files by hand).
pub fn matches(entry: &ManifestEntry, file: &Path) -> bool {
    sha256_file(file).is_ok_and(|h| h == entry.sha256.to_ascii_lowercase())
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tokio::task::spawn_blocking(f).await.map_err(|e| format!("The download did not finish: {e}"))?
}

/// The neural voice of this process, for `speak`. `None` until the voice host sets it.
static CURRENT: Mutex<Option<Arc<Piper>>> = Mutex::new(None);

pub fn set_current(piper: Option<Arc<Piper>>) {
    *CURRENT.lock().unwrap_or_else(|e| e.into_inner()) = piper;
}

pub fn current() -> Option<Arc<Piper>> {
    CURRENT.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest() -> Vec<ManifestEntry> {
        crate::ai::download::parse_manifest(include_str!("../../../../shared/ai/manifest.json")).unwrap()
    }

    /// T33.1: every voice of the manifest has a free license, its credit and both its files; the two programs are pinned.
    #[test]
    fn every_voice_of_the_manifest_has_an_allowed_license() {
        let m = manifest();
        let voices = catalogue(&m);
        assert_eq!(voices.len(), m.iter().filter(|e| e.kind == "tts-voice").count(), "a voice without its configuration or name");
        assert!(voices.len() >= 10);
        for v in &voices {
            for e in [&v.model, &v.config] {
                assert!(VOICE_LICENSES.contains(&e.license.as_str()), "{}: license {:?}", e.id, e.license);
                assert!(e.url.starts_with("https://huggingface.co/rhasspy/piper-voices/resolve/") && !e.url.contains("/main/"), "{}: a pinned revision", e.id);
            }
            assert!(v.model.credit.as_deref().is_some_and(|c| !c.is_empty()), "{}: no credit", v.id);
        }
        for lang in ["ru", "kk", "en", "de", "fr", "es", "pt"] {
            let n = voices.iter().filter(|v| v.lang == lang).count();
            assert!((1..=2).contains(&n), "{lang}: {n}");
        }
        let runtime = m.iter().find(|e| e.id == RUNTIME_ID).unwrap();
        assert!(runtime.license == "Apache-2.0" && runtime.url.contains("/v2.0.3/"));
        let espeak = m.iter().find(|e| e.id == ESPEAK_ID).unwrap();
        assert!(espeak.license == "GPL-3.0" && espeak.url.starts_with("https://github.com/espeak-ng/espeak-ng/releases/download/1.52.0/"));
        // The base install of voice control never takes any of this along.
        for choice in [crate::ai::service::ModelChoice::Standard, crate::ai::service::ModelChoice::Light] {
            assert!(crate::ai::service::plan(&m, choice, true, false).iter().all(|e| !e.kind.starts_with("tts") && e.id != ESPEAK_ID));
        }
    }

    #[test]
    fn the_engine_is_chosen_by_the_language_and_what_is_on_the_disk() {
        let voices = catalogue(&manifest());
        let mut settings = ReplySettings::default();
        let none = |_: &str| false;
        assert_eq!(choose(&settings, &voices, &none, "ru"), None, "nothing downloaded: Windows");
        let ru: Vec<String> = voices.iter().filter(|v| v.lang == "ru").map(|v| v.id.clone()).collect();
        let second = ru[1].clone();
        let only_second = |id: &str| id == second;
        assert_eq!(choose(&settings, &voices, &only_second, "ru"), Some(second.clone()), "the downloaded one");
        assert_eq!(choose(&settings, &voices, &only_second, "de"), None);
        assert_eq!(choose(&settings, &voices, &|_| true, "ru"), Some(ru[0].clone()));
        settings.selected.insert("ru".into(), second.clone());
        assert_eq!(choose(&settings, &voices, &|_| true, "ru"), Some(second.clone()));
        let german = voices.iter().find(|v| v.lang == "de").unwrap().id.clone();
        settings.selected.insert("ru".into(), german);
        assert_eq!(choose(&settings, &voices, &|_| true, "ru"), Some(ru[0].clone()), "a voice of another language is not taken");
        for lang in ["ja", "hi", "ar", "zh"] {
            assert_eq!(choose(&settings, &voices, &|_| true, lang), None, "{lang}: Windows");
        }
        settings.engine = Engine::Windows;
        assert_eq!(choose(&settings, &voices, &|_| true, "ru"), None);
    }

    #[test]
    fn a_downloaded_voice_is_prepared_and_listed_and_removed() {
        let dir = tempfile::tempdir().unwrap();
        let piper = Piper::new(Dirs::of(&dir.path().join("ai")), manifest(), Downloader::default(), Box::new(ReplySettings::default));
        let id = piper.voices()[0].id.clone();
        assert!(!piper.state().voices[0].installed && !piper.state().espeak_installed);
        assert_eq!(piper.dirs.tools, dir.path().join("tools"), "espeak-ng lives next to the ai folder");
        let (model, config) = (dir.path().join("m.onnx"), dir.path().join("m.json"));
        std::fs::write(&model, b"MODEL").unwrap();
        std::fs::write(&config, r#"{"audio":{"sample_rate":22050},"espeak":{"voice":"ru"},"phoneme_id_map":{"_":[0],"a":[1]}}"#).unwrap();
        prepare_voice(&model, &config, &piper.dirs.voice(&id)).unwrap();
        assert!(piper.installed(&id) && !model.exists() && !config.exists());
        let bytes = std::fs::read(piper.dirs.voice(&id).join(MODEL)).unwrap();
        assert!(bytes.starts_with(b"MODEL\x72"), "the metadata is behind the model");
        assert!(piper.state().voices[0].installed);
        assert_eq!(piper.voice_for(&piper.voices()[0].lang.clone()), None, "without espeak-ng Windows reads");
        piper.remove(&id).unwrap();
        assert!(!piper.installed(&id));
        assert!(piper.remove("../x").is_err());
    }

    /// T67.2: a change of the language of the answer loads nothing, as long as two voices are enough.
    #[test]
    fn the_two_voices_used_last_stay_loaded() {
        struct Fake(String);
        impl Loaded for Fake {
            fn voice(&self) -> &str {
                &self.0
            }
        }
        let mut loaded: Vec<Fake> = Vec::new();
        let mut loads = Vec::new();
        for id in ["ru", "en", "ru", "en", "ru", "de", "ru", "en"] {
            let got = last_used(&mut loaded, id, |_| true, || {
                loads.push(id);
                Ok(Fake(id.to_string()))
            })
            .unwrap();
            assert_eq!(got.0, id);
            assert!(loaded.len() <= KEPT_VOICES);
        }
        assert_eq!(loads, ["ru", "en", "de", "en"], "the third voice takes the place of the one unused the longest");
        // A voice whose process has died is loaded again.
        let mut again = false;
        last_used(&mut loaded, "en", |w| w.0 != "en", || {
            again = true;
            Ok(Fake("en".to_string()))
        })
        .unwrap();
        assert!(again);
    }

    fn piper_route(config: VoiceConfig, espeak: &str) -> Route<'static> {
        let files = VoiceFiles { library: PathBuf::new(), model: Model::Supertonic { dir: PathBuf::new() } };
        Route { key: "x", files, input: Input::Piper { config, espeak: espeak.into() }, lang: String::new(), timbre: String::new() }
    }

    /// T68.2: who reads a language, by the settings and by what is on the disk.
    #[test]
    fn aisana_reads_what_she_speaks_and_has_downloaded() {
        let all = Ready { supertonic: true, kazakh: true, heart: true };
        let mut s = ReplySettings::default();
        assert_eq!(s.engine, Engine::Aisana);
        for lang in ["ru", "en", "de", "ar", "es", "fr", "pt", "hi", "ja"] {
            assert_eq!(aisana_for(&s, all, lang), Some(format!("aisana:{lang}:F5")));
        }
        assert_eq!(aisana_for(&s, all, "kk").as_deref(), Some("aisana-kk"));
        assert_eq!(aisana_for(&s, all, "zh"), None, "neither model has Chinese");
        assert_eq!(aisana_for(&s, Ready::default(), "ru"), None, "nothing downloaded: the voice of before");
        s.timbre = "F2".into();
        assert_eq!(aisana_for(&s, all, "de").as_deref(), Some("aisana:de:F2"));
        s.timbre = "../x".into();
        assert_eq!(aisana_for(&s, all, "de").as_deref(), Some("aisana:de:F5"));
        s.heart = true;
        assert_eq!(aisana_for(&s, all, "en").as_deref(), Some("heart"));
        assert_eq!(aisana_for(&s, all, "ru").as_deref(), Some("aisana:ru:F5"), "Heart is English only");
        assert_eq!(aisana_for(&s, Ready { heart: false, ..all }, "en").as_deref(), Some("aisana:en:F5"));
        for engine in [Engine::Piper, Engine::Windows] {
            s.engine = engine;
            assert_eq!(aisana_for(&s, all, "en"), None, "{engine:?} is not switched over by a download");
        }
    }

    #[test]
    fn the_packages_of_aisana_are_in_the_manifest_and_are_removed_as_one() {
        let m = manifest();
        for (id, license) in [(SUPERTONIC_ID, "OpenRAIL-M"), (ISSAI_ID, "CC-BY-4.0"), (KOKORO_ID, "Apache-2.0")] {
            let e = m.iter().find(|e| e.id == id).unwrap();
            assert_eq!((e.kind.as_str(), e.license.as_str()), ("tts-pack", license));
            assert!(e.url.starts_with("https://github.com/madiseit/aisana/releases/download/tts-models/") && e.sha256.len() == 64 && e.size > 1_000_000, "{id}");
        }
        let dir = tempfile::tempdir().unwrap();
        let piper = Piper::new(Dirs::of(&dir.path().join("ai")), m, Downloader::default(), Box::new(ReplySettings::default));
        let state = piper.state();
        assert!(!state.aisana.installed && !state.heart.installed);
        assert_eq!((state.engine, state.timbre, state.english_voice), ("aisana", "F5", "aisana"));
        assert_eq!(state.aisana.license, "OpenRAIL-M · CC-BY-4.0");
        assert_eq!(state.aisana.langs.len(), 10);
        for id in [SUPERTONIC_ID, ISSAI_ID, KOKORO_ID] {
            std::fs::create_dir_all(piper.pack(id).unwrap()).unwrap();
        }
        piper.remove(AISANA).unwrap();
        assert!(!piper.pack(SUPERTONIC_ID).unwrap().exists() && !piper.pack(ISSAI_ID).unwrap().exists() && piper.pack(KOKORO_ID).unwrap().exists());
        piper.remove(HEART).unwrap();
        assert!(!piper.pack(KOKORO_ID).unwrap().exists());
    }

    #[test]
    fn the_phonemes_of_heart_become_its_ids() {
        let vocab = kokoro_vocab(&serde_json::json!({ "model": { "vocab": { "d": 46, "ʌ": 138, "n": 56, ".": 4, ",": 3, " ": 16 } } })).unwrap();
        let clauses = sentences("done, done.").remove(0);
        let ipa = ["dʌn\n".to_string(), "(en)dʌn(en-us)".to_string()];
        assert_eq!(kokoro_codes(&clauses, &ipa, &vocab), [vec![46, 138, 56, 3, 16, 46, 138, 56, 4]]);
        assert!(kokoro_codes(&clauses, &[String::new(), String::new()], &vocab).is_empty());
    }

    /// A stand-in for the worker: PowerShell that answers as the worker does and writes down what it was told.
    fn stand_in(dir: &Path, answers: &str) -> Worker {
        let script = dir.join("worker.ps1");
        let log = dir.join("told.txt");
        std::fs::write(&script, format!("$log = '{}'\nWrite-Output 'ready'\nwhile ($null -ne ($line = [Console]::In.ReadLine())) {{ Add-Content -LiteralPath $log -Value $line\n{answers} }}\n", log.display())).unwrap();
        let mut command = Command::new("powershell.exe");
        command.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]).arg(&script).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        hide(&mut command);
        let mut child = command.spawn().unwrap();
        let (stdin, stdout) = (child.stdin.take().unwrap(), child.stdout.take().unwrap());
        let (tx, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in std::io::BufReader::new(stdout).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        assert_eq!(lines.recv_timeout(Duration::from_secs(30)).unwrap(), "ready");
        Worker { voice: "x".into(), child, stdin, lines }
    }

    /// T33.1: "stop" reaches the worker within 200 ms of being asked.
    #[cfg(windows)]
    #[test]
    fn a_stop_ends_a_reading_at_once_and_tells_the_worker() {
        let dir = tempfile::tempdir().unwrap();
        // It starts to "play" and never finishes.
        let mut worker = stand_in(dir.path(), "if ($line.StartsWith('finish')) { Write-Output ('playing ' + $line.Split(' ')[1] + ' 0') }");
        let config = parse_config(r#"{"audio":{"sample_rate":22050},"espeak":{"voice":"ru"},"phoneme_id_map":{"a":[1]}}"#).unwrap();
        // No sentence needs espeak-ng here.
        let stopped = AtomicBool::new(false);
        let mut asked = None;
        let done = std::thread::scope(|s| {
            let alive = || !stopped.load(Ordering::SeqCst);
            s.spawn(|| {
                std::thread::sleep(Duration::from_millis(1500));
                stopped.store(true, Ordering::SeqCst);
            });
            let began = Instant::now();
            let done = drive(&mut worker, 5, &piper_route(config.clone(), "none.exe"), &[], &[], 1.0, &alive, &mut |_, _, _| {});
            asked = Some(began.elapsed());
            done
        });
        assert_eq!(done, Ok(()));
        let took = asked.unwrap();
        assert!(took >= Duration::from_millis(1500) && took < Duration::from_millis(1700), "{took:?}");
        // The stand-in writes what it is told a moment later.
        let until = Instant::now() + Duration::from_secs(10);
        let told = loop {
            let told = std::fs::read_to_string(dir.path().join("told.txt")).unwrap_or_default();
            if told.lines().count() >= 3 || Instant::now() >= until {
                break told;
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        assert_eq!(told.lines().collect::<Vec<_>>(), ["start 5 1", "finish 5", "stop"]);
    }

    #[cfg(windows)]
    #[test]
    fn a_worker_that_fails_gives_the_reason_and_whether_anything_sounded() {
        let dir = tempfile::tempdir().unwrap();
        let mut worker = stand_in(dir.path(), "if ($line.StartsWith('finish')) { Write-Output 'error no audio output' }");
        let config = parse_config(r#"{"audio":{"sample_rate":22050},"espeak":{"voice":"ru"},"phoneme_id_map":{"a":[1]}}"#).unwrap();
        let e = drive(&mut worker, 1, &piper_route(config.clone(), "none.exe"), &[], &[], 1.0, &|| true, &mut |_, _, _| {}).unwrap_err();
        assert_eq!(e, Failed { why: "no audio output".into(), heard: false });
        let broken = drive(&mut worker, 2, &piper_route(config, "Z:\\none\\espeak-ng.exe"), &sentences("Привет."), &[0], 1.0, &|| true, &mut |_, _, _| {}).unwrap_err();
        assert!(broken.why.contains("espeak-ng") && !broken.heard, "{broken:?}");
    }

    #[test]
    fn a_voice_leaves_after_the_quiet_time_and_stays_when_it_is_zero() {
        let used = Instant::now();
        let after = Duration::from_secs(600);
        assert!(!idle(used, used + Duration::from_secs(599), after));
        assert!(idle(used, used + after, after));
        assert!(!idle(used, used + after * 100, Duration::ZERO));
    }
}
