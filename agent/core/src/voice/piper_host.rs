//! T33.1: the neural voice of the answers and of "read aloud": which voices there are (the manifest), what is on the disk,
//! the download of a voice with the runtime and espeak-ng, and a reading through the worker process (`piper_engine`).
//! espeak-ng is a separate program under GPL-3.0: it is run as a process and its text output is read, nothing more.
//! Whatever goes wrong here, the caller reads the text with the voice of Windows; the log gets one line without the text.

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
use super::piper_engine::{Command as Order, VoiceFiles};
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

/// The licenses a voice of the manifest may have (T33.1); a test fails on any other.
pub const VOICE_LICENSES: [&str; 4] = ["MIT", "Apache-2.0", "CC0-1.0", "CC-BY-4.0"];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Engine {
    /// The neural voice when one of the language is there, the voice of Windows otherwise.
    #[default]
    Piper,
    Windows,
}

impl Engine {
    pub fn parse(name: &str) -> Option<Engine> {
        match name {
            "piper" => Some(Engine::Piper),
            "windows" => Some(Engine::Windows),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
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
    if settings.engine != Engine::Piper {
        return None;
    }
    let chosen = settings.selected.get(lang).filter(|id| voices.iter().any(|v| v.lang == lang && v.id == **id) && installed(id));
    chosen.cloned().or_else(|| voices.iter().find(|v| v.lang == lang && installed(&v.id)).map(|v| v.id.clone()))
}

/// Where everything of the neural voice lives.
#[derive(Debug, Clone)]
pub struct Dirs {
    /// `%LOCALAPPDATA%\Decka\ai`
    pub ai: PathBuf,
    /// `%LOCALAPPDATA%\Decka\tools`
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
    ids: AtomicU64,
    /// The voice being downloaded and how far it is.
    download: Mutex<Option<(String, u8)>>,
}

impl Piper {
    pub fn new(dirs: Dirs, manifest: Vec<ManifestEntry>, downloader: Downloader, settings: Settings) -> Piper {
        let worker_exe = std::env::current_exe().unwrap_or_else(|_| "decka-agent.exe".into());
        Piper { dirs, manifest, downloader, settings, worker_exe, workers: Mutex::new(Vec::new()), ids: AtomicU64::new(0), download: Mutex::new(None) }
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
        }
    }

    // ---- Download -------------------------------------------------------------------------------------------------

    /// Downloads a voice, and with the first one the runtime and espeak-ng. One download at a time.
    pub async fn download(&self, id: &str) -> Result<(), String> {
        let voice = self.voices().into_iter().find(|v| v.id == id).ok_or("There is no such voice")?;
        {
            let mut running = self.download.lock().unwrap();
            if running.is_some() {
                return Err("A voice is being downloaded already".into());
            }
            *running = Some((voice.id.clone(), 0));
        }
        let done = self.fetch_voice(&voice).await;
        *self.download.lock().unwrap() = None;
        done
    }

    async fn fetch_voice(&self, voice: &Voice) -> Result<(), String> {
        let runtime = self.entry(RUNTIME_ID)?.clone();
        let espeak = self.entry(ESPEAK_ID)?.clone();
        let need_runtime = self.library().is_none();
        let need_espeak = self.espeak_exe().is_none();
        let total: u64 = voice.model.size + voice.config.size + if need_runtime { runtime.size } else { 0 } + if need_espeak { espeak.size } else { 0 };
        let mut finished = 0u64;
        let cancel = AtomicBool::new(false);
        let temp = self.dirs.ai.join("tts").join("download");
        std::fs::create_dir_all(&temp).map_err(|e| format!("Disk error: {e}"))?;
        let mut fetch = |entry: ManifestEntry, dest: PathBuf| {
            let before = finished;
            finished += entry.size;
            let (downloader, cancel, slot) = (self.downloader.clone(), &cancel, &self.download);
            async move {
                downloader
                    .fetch(&entry, &dest, cancel, &mut |done| {
                        if let Some(d) = slot.lock().unwrap().as_mut() {
                            d.1 = ((before + done).saturating_mul(100) / total.max(1)).min(99) as u8;
                        }
                    })
                    .await
                    .map_err(|e| e.to_string())
            }
        };
        if need_espeak {
            let msi = temp.join("espeak-ng.msi");
            fetch(espeak.clone(), msi.clone()).await?;
            let target = self.dirs.espeak(&espeak);
            let unpack_from = msi.clone();
            blocking(move || unpack_msi(&unpack_from, &target)).await?;
            let _ = std::fs::remove_file(&msi);
        }
        if need_runtime {
            let archive = temp.join("tts-runtime.tar.bz2");
            fetch(runtime.clone(), archive.clone()).await?;
            let (from, to) = (archive.clone(), self.dirs.runtime(&runtime));
            blocking(move || extract_archive(&from, &to).map_err(|e| e.to_string())).await?;
            let _ = std::fs::remove_file(&archive);
        }
        let model = temp.join(format!("{}.onnx", voice.id));
        let config = temp.join(format!("{}.json", voice.id));
        fetch(voice.config.clone(), config.clone()).await?;
        fetch(voice.model.clone(), model.clone()).await?;
        let target = self.dirs.voice(&voice.id);
        blocking(move || prepare_voice(&model, &config, &target)).await
    }

    /// Deletes a voice. The runtime and espeak-ng stay for the others.
    pub fn remove(&self, id: &str) -> Result<(), String> {
        if !self.voices().iter().any(|v| v.id == id) {
            return Err("There is no such voice".into());
        }
        // The worker holds the model.
        self.unload();
        match std::fs::remove_dir_all(self.dirs.voice(id)) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("Cannot delete the voice: {e}")),
        }
    }

    // ---- Reading --------------------------------------------------------------------------------------------------

    /// The voice that would read a text of `lang` now; `None` means Windows.
    pub fn voice_for(&self, lang: &str) -> Option<String> {
        let voice = choose(&(self.settings)(), &self.voices(), &|id| self.installed(id), lang)?;
        (self.espeak_exe().is_some() && self.library().is_some()).then_some(voice)
    }

    /// A request of the user has begun and the answer will be spoken: the voice of `lang` is loaded meanwhile, so that
    /// its first sound does not wait for the load. Returns at once.
    pub fn warm(self: &Arc<Self>, lang: &str) {
        let Some(id) = self.voice_for(lang) else { return };
        let me = self.clone();
        std::thread::spawn(move || {
            let Ok(mut loaded) = me.workers.try_lock() else { return };
            let ready = last_used(&mut loaded, &id, running, || {
                let json = std::fs::read_to_string(me.dirs.voice(&id).join(CONFIG)).map_err(|e| e.to_string())?;
                me.spawn(&id, &parse_config(&json)?)
            });
            if let Err(why) = ready {
                tracing::warn!("neural voice: {why}");
            }
        });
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
        let config = parse_config(&std::fs::read_to_string(self.dirs.voice(id).join(CONFIG)).map_err(|e| silent(e.to_string()))?).map_err(silent)?;
        let espeak = self.espeak_exe().ok_or_else(|| silent("espeak-ng is not there".into()))?;
        let mut loaded = self.workers.lock().unwrap_or_else(|e| e.into_inner());
        let worker = last_used(&mut loaded, id, running, || self.spawn(id, &config)).map_err(silent)?;
        // Lines of an earlier reading are of no interest.
        while worker.lines.try_recv().is_ok() {}
        let reading = self.ids.fetch_add(1, Ordering::SeqCst) + 1;
        let done = drive(worker, reading, &config, &espeak, &all, &owners, speed, alive, on_sentence);
        if done.is_err() {
            loaded.pop();
        }
        done
    }

    fn spawn(&self, id: &str, config: &VoiceConfig) -> Result<Worker, String> {
        let dir = self.dirs.voice(id);
        let files = VoiceFiles {
            library: self.library().ok_or("the speech runtime is not there")?,
            model: dir.join(MODEL),
            tokens: dir.join(TOKENS),
            noise: [config.noise_scale, config.noise_w, config.length_scale],
        };
        spawn_worker(&self.worker_exe, id, &files)
    }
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
fn drive(worker: &mut Worker, id: u64, config: &VoiceConfig, espeak: &Path, all: &[Vec<Clause>], owners: &[usize], speed: f32, alive: &dyn Fn() -> bool, on_sentence: &mut OnSentence) -> Result<(), Failed> {
    let mut heard = false;
    let mut spoken: Vec<(String, usize)> = Vec::new();
    let send = |stdin: &mut ChildStdin, order: Order, heard: bool| writeln!(stdin, "{}", order.line()).and_then(|()| stdin.flush()).map_err(|e| Failed { why: format!("the speech worker is gone: {e}"), heard });
    send(&mut worker.stdin, Order::Start { id, speed }, heard)?;
    let (mut next, mut finished) = (0, false);
    let mut quiet_since = Instant::now();
    loop {
        if !alive() {
            return send(&mut worker.stdin, Order::Stop, heard);
        }
        if next < all.len() {
            let clauses = &all[next];
            let mut ipa = Vec::new();
            for clause in clauses {
                if !alive() {
                    return send(&mut worker.stdin, Order::Stop, heard);
                }
                ipa.push(phonemize(espeak, &config.espeak_voice, &clause.text).map_err(|why| Failed { why, heard })?);
            }
            next += 1;
            let codes = config.encode(&assemble(clauses, &ipa));
            if !codes.is_empty() {
                let sentence = clauses.iter().map(|c| format!("{}{}", c.text, c.end)).collect::<Vec<_>>().join(" ");
                spoken.push((sentence, owners.get(next - 1).copied().unwrap_or(0)));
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
            let done = drive(&mut worker, 5, &config, Path::new("none.exe"), &[], &[], 1.0, &alive, &mut |_, _, _| {});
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
        let e = drive(&mut worker, 1, &config, Path::new("none.exe"), &[], &[], 1.0, &|| true, &mut |_, _, _| {}).unwrap_err();
        assert_eq!(e, Failed { why: "no audio output".into(), heard: false });
        let broken = drive(&mut worker, 2, &config, Path::new("Z:\\none\\espeak-ng.exe"), &sentences("Привет."), &[0], 1.0, &|| true, &mut |_, _, _| {}).unwrap_err();
        assert!(broken.why.contains("espeak-ng") && !broken.heard, "{broken:?}");
    }
}
