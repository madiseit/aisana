//! T32.1: runs the wake word. Downloads its files when the user turns it on, starts and stops the worker process as the
//! conditions say (so a pause really closes the microphone) and passes a detection on. The rules are in `wake`.

use std::io::BufRead;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex, Weak};
use std::time::Instant;

use serde::Serialize;

use super::wake::{self, Conditions, Cooldown, Files, Keyword, Line, Sensitivity, WakeSettings, WakeState};
use super::wake_engine::WorkerArgs;
use crate::ai::download::{extract_archive, Downloader, ManifestEntry};
use crate::ai::supervisor::{on_crash, CrashDecision, Job};

/// How often a worker whose microphone keeps failing is started again.
const RETRY_MICROPHONE: std::time::Duration = std::time::Duration::from_secs(60);
/// T37.5: a microphone that stopped (3 s without sound under load) is asked again this soon, three times.
const MICROPHONE_AGAIN: std::time::Duration = std::time::Duration::from_secs(2);

/// T68.3: two copies of the agent that both hear the name open two requests and answer with two voices.
pub const ONE_LISTENER: &str = "Local\\Aisana.wake-word";
pub const OTHER_COPY: &str = "Another copy of Aisana on this PC listens for the name";

/// A name that only one process of the Windows session holds; it is free again when this is dropped or the process ends.
pub struct Sole(#[cfg(windows)] windows::Win32::Foundation::HANDLE);

// SAFETY: a handle of a mutex that is never waited on, only closed; any thread may do that.
#[cfg(windows)]
unsafe impl Send for Sole {}

impl Sole {
    #[cfg(windows)]
    pub fn take(name: &str) -> Option<Sole> {
        use windows::core::HSTRING;
        use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
        use windows::Win32::System::Threading::CreateMutexW;
        // SAFETY: the name lives until the call returns; the handle is closed here or by Drop.
        unsafe {
            let handle = CreateMutexW(None, false, &HSTRING::from(name)).ok()?;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = CloseHandle(handle);
                return None;
            }
            Some(Sole(handle))
        }
    }

    #[cfg(not(windows))]
    pub fn take(_: &str) -> Option<Sole> {
        Some(Sole())
    }
}

#[cfg(windows)]
impl Drop for Sole {
    fn drop(&mut self) {
        // SAFETY: the handle of `take`, closed once.
        let _ = unsafe { windows::Win32::Foundation::CloseHandle(self.0) };
    }
}

/// What the settings window and the tray are told (event `wake-status`).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WakeStatus {
    pub enabled: bool,
    pub sensitivity: Sensitivity,
    pub installed: bool,
    pub state: WakeState,
    pub reason: Option<String>,
    /// Of the download, while it runs.
    pub percent: Option<u8>,
    /// Detections since the start of the agent: the indicator of "Say Aisana".
    pub heard: u32,
    pub testing: bool,
    /// Bytes the download takes, from the manifest of the models; not given when the manifest does not know it (T72.9).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    /// It listens, but the microphone gave no sound at all in the last report (a noise gate, a muted headset).
    pub silent: bool,
    /// M49: nothing but zeros for `MIC_SILENT_MS` or longer: the window says `MIC_SILENT` (a microphone that is off or
    /// not allowed in the privacy settings of Windows gives zeros for hours).
    pub mic_silent: bool,
}

/// M49 (DATA_MODEL.md 12.2 "Quiet microphone").
pub const MIC_SILENT_MS: u32 = 10_000;
pub const MIC_SILENT: &str = "The microphone gives silence — check that it is on and allowed in Windows privacy settings";
pub const MIC_SILENT_KEY: &str = "voice.status.mic_silent";

/// What the host knows now.
#[derive(Debug, Clone, Default)]
pub struct Surroundings {
    pub voice_on: bool,
    pub recording_note: bool,
    pub fullscreen: bool,
    pub checking: bool,
    pub mic: Option<String>,
    /// Aisana reads something aloud now (T34.2).
    pub speaking: bool,
    /// M47 (T47.2): the threshold of the voice profile.
    pub threshold: Option<f32>,
}

pub struct WakeDeps {
    pub config_dir: PathBuf,
    /// The folder of the AI package.
    pub root: PathBuf,
    pub manifest: Vec<ManifestEntry>,
    pub downloader: Downloader,
    /// The program that is started as the worker (the agent itself).
    pub exe: PathBuf,
    /// The name that the one listening copy holds (`ONE_LISTENER`); `None` in tests.
    pub only_one: Option<&'static str>,
}

type Listener = Arc<dyn Fn(&WakeStatus) + Send + Sync>;
type OnWake = Arc<dyn Fn(Woken) + Send + Sync>;

/// T70.10: a detection: the sound that ends with the name, and the sound that goes on after it (PCM16 16 kHz mono in
/// chunks of 100 ms). The channel closes when the worker stops sending.
pub struct Woken {
    pub before: Vec<u8>,
    pub after: mpsc::Receiver<Vec<u8>>,
    /// T70.12: a weak form of the name: the request is silent until it is a command.
    pub weak: bool,
}

struct Worker {
    child: Child,
    /// Closes with the agent and takes the worker along.
    _job: Option<Job>,
    args: WorkerArgs,
    id: u64,
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[derive(Default)]
struct Live {
    worker: Option<Worker>,
    /// Held while this copy is the one that listens.
    sole: Option<Sole>,
    next_id: u64,
    ready: bool,
    paused: bool,
    reason: Option<String>,
    percent: Option<u8>,
    heard: u32,
    test_until: Option<Instant>,
    crashes: Vec<u64>,
    /// No more restarts until the settings change.
    gave_up: bool,
    restart_at: Option<Instant>,
    cooldown: Cooldown,
    cancel: Option<Arc<AtomicBool>>,
    sent: Option<WakeStatus>,
    /// No sound in the last report of the worker.
    silent: bool,
    /// M49: milliseconds of zeros in a row over the reports of the worker.
    zeros_ms: u32,
    /// T70.10: where the sound after the last detection goes, and how many chunks it still takes.
    stream: Option<(mpsc::Sender<Vec<u8>>, u32)>,
    /// When `voice.log` last heard of a word that is on.
    noted: Option<Instant>,
}

struct Inner {
    handle: tokio::runtime::Handle,
    deps: WakeDeps,
    started: Instant,
    settings: Mutex<WakeSettings>,
    live: Mutex<Live>,
    listener: Mutex<Option<Listener>>,
    on_wake: Mutex<Option<OnWake>>,
}

#[derive(Clone)]
pub struct Wake {
    inner: Arc<Inner>,
}

impl Wake {
    pub fn new(handle: tokio::runtime::Handle, deps: WakeDeps) -> Wake {
        let settings = WakeSettings::load(&deps.config_dir);
        Wake { inner: Arc::new(Inner { handle, deps, started: Instant::now(), settings: Mutex::new(settings), live: Mutex::default(), listener: Mutex::new(None), on_wake: Mutex::new(None) }) }
    }

    pub fn listen(&self, listener: Listener) {
        *self.inner.listener.lock().unwrap() = Some(listener);
        self.inner.live.lock().unwrap().sent = None;
        self.inner.publish();
    }

    pub fn on_wake(&self, f: OnWake) {
        *self.inner.on_wake.lock().unwrap() = Some(f);
    }

    pub fn settings(&self) -> WakeSettings {
        *self.inner.settings.lock().unwrap()
    }

    pub fn status(&self) -> WakeStatus {
        self.inner.status()
    }

    /// The switch and the sensitivity of the settings. Turning it on downloads the files if they are not there.
    pub fn set(&self, enabled: bool, sensitivity: Sensitivity) -> Result<WakeStatus, String> {
        let next = WakeSettings { enabled, sensitivity };
        let files = self.inner.files();
        if enabled && files.is_none() {
            return Err("The wake word files are not in the package list".into());
        }
        next.save(&self.inner.deps.config_dir)?;
        *self.inner.settings.lock().unwrap() = next;
        {
            let mut live = self.inner.live.lock().unwrap();
            live.reason = None;
            live.gave_up = false;
            live.crashes.clear();
            live.restart_at = None;
            if !enabled {
                live.worker = None;
                live.ready = false;
                live.test_until = None;
                if let Some(cancel) = live.cancel.take() {
                    cancel.store(true, Ordering::SeqCst);
                }
            }
        }
        if enabled && files.is_some_and(|f| !f.installed()) {
            self.download();
        }
        self.inner.publish();
        Ok(self.status())
    }

    /// Whether a reading can be ended by voice (T34.2): the files are there and the worker has not been given up.
    pub fn hears_stop(&self) -> bool {
        self.inner.files().is_some_and(|f| f.installed()) && !self.inner.live.lock().unwrap().gave_up
    }

    /// "Say Aisana": for a short while a detection is only counted, it starts nothing.
    pub fn test(&self, on: bool) -> WakeStatus {
        self.inner.live.lock().unwrap().test_until = on.then(|| Instant::now() + wake::TEST_FOR);
        self.inner.publish();
        self.status()
    }

    fn download(&self) {
        let cancel = Arc::new(AtomicBool::new(false));
        {
            let mut live = self.inner.live.lock().unwrap();
            if live.cancel.is_some() {
                return;
            }
            live.cancel = Some(cancel.clone());
            live.percent = Some(0);
        }
        let weak = Arc::downgrade(&self.inner);
        self.inner.handle.spawn(async move {
            let result = fetch_all(&weak, &cancel).await;
            let Some(inner) = weak.upgrade() else { return };
            {
                let mut live = inner.live.lock().unwrap();
                live.percent = None;
                live.cancel = None;
                if let Err(e) = result {
                    if !cancel.load(Ordering::SeqCst) {
                        tracing::warn!("wake word download: {e}");
                        live.reason = Some(e);
                    }
                }
            }
            inner.publish();
        });
    }

    /// Called twice a second: starts, restarts or stops the worker.
    pub fn tick(&self, around: Surroundings) {
        let inner = &self.inner;
        let settings = self.settings();
        let files = inner.files();
        let conditions = Conditions {
            enabled: settings.enabled,
            voice_on: around.voice_on,
            installed: files.as_ref().is_some_and(Files::installed),
            recording_note: around.recording_note,
            fullscreen: around.fullscreen,
            checking: around.checking,
            speaking: around.speaking,
        };
        let wanted = wake::wanted(conditions);
        {
            let mut live = inner.live.lock().unwrap();
            live.paused = wanted == WakeState::Paused;
            if wanted == WakeState::Starting && live.sole.is_none() {
                live.sole = inner.deps.only_one.and_then(Sole::take);
            }
            let others = inner.deps.only_one.is_some() && live.sole.is_none();
            if live.reason.as_deref() == Some(OTHER_COPY) && (wanted != WakeState::Starting || !others) {
                live.reason = None;
            }
            if wanted != WakeState::Starting {
                live.stream = None;
                live.worker = None;
                live.ready = false;
                live.sole = None;
            } else if others {
                if live.reason.as_deref() != Some(OTHER_COPY) {
                    super::mic::log_line("wake word: another copy of the agent listens");
                    live.reason = Some(OTHER_COPY.into());
                }
            } else if let Some(files) = files {
                match files.library() {
                    Some(library) => {
                        let args = WorkerArgs { library, model: files.model, sensitivity: settings.sensitivity, mic: around.mic, threshold: around.threshold };
                        if live.worker.as_ref().is_some_and(|w| w.args != args) {
                            live.worker = None;
                        }
                        let waiting = live.restart_at.is_some_and(|t| Instant::now() < t);
                        if live.worker.is_none() && !live.gave_up && !waiting {
                            live.ready = false;
                            live.next_id += 1;
                            let id = live.next_id;
                            match inner.start(args, id) {
                                Ok(worker) => live.worker = Some(worker),
                                Err(e) => {
                                    tracing::warn!("wake word: {e}");
                                    live.reason = Some(e);
                                    live.gave_up = true;
                                }
                            }
                        }
                    }
                    None => live.reason = Some("The wake word library is missing".into()),
                }
            }
        }
        inner.publish();
        if settings.enabled {
            inner.note_not_listening();
        }
    }

    /// M47 (T47.2): the threshold of the first spelling of the name at the chosen sensitivity.
    pub fn default_threshold(&self) -> f32 {
        self.settings().sensitivity.spellings()[0].2
    }

    /// M47 (T47.2): tries the thresholds on the wake phrases of a training in a worker of its own (a fault of the native
    /// library ends only that process). `None` without the files of the wake word or when the worker failed.
    pub fn score(&self, files: Vec<PathBuf>) -> Option<Vec<(f32, usize)>> {
        let installed = self.inner.files().filter(Files::installed)?;
        let args = super::wake_engine::ScoreArgs { library: installed.library()?, model: installed.model, sensitivity: self.settings().sensitivity, files };
        let mut command = std::process::Command::new(&self.inner.deps.exe);
        command.args(args.to_args()).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let child = command.spawn().map_err(|e| tracing::warn!("wake score: {e}")).ok()?;
        let out = child.wait_with_output().ok()?;
        let scores = super::wake_engine::parse_scores(&String::from_utf8_lossy(&out.stdout));
        (!scores.is_empty()).then_some(scores)
    }

    /// The agent is leaving.
    pub fn stop(&self) {
        let mut live = self.inner.live.lock().unwrap();
        live.worker = None;
        live.ready = false;
    }
}

async fn fetch_all(weak: &Weak<Inner>, cancel: &AtomicBool) -> Result<(), String> {
    let (files, entries, downloader) = {
        let inner = weak.upgrade().ok_or("stopped")?;
        let files = inner.files().ok_or("The wake word files are not in the package list")?;
        let entries: Vec<ManifestEntry> = wake::IDS.iter().filter_map(|id| inner.deps.manifest.iter().find(|e| e.id == *id).cloned()).collect();
        (files, entries, inner.deps.downloader.clone())
    };
    let total: u64 = entries.iter().map(|e| e.size).sum::<u64>().max(1);
    let mut before = 0u64;
    for (i, entry) in entries.iter().enumerate() {
        let dest = if i == 0 { files.archive.clone() } else { files.model.join(wake::MODEL_FILES[i - 1]) };
        if !(i == 0 && files.runtime.join(wake::RUNTIME_DONE).is_file()) {
            let mut progress = |done: u64| {
                let percent = (((before + done) * 100) / total).min(99) as u8;
                if let Some(inner) = weak.upgrade() {
                    let changed = inner.live.lock().unwrap().percent.replace(percent) != Some(percent);
                    if changed {
                        inner.publish();
                    }
                }
            };
            downloader.fetch(entry, &dest, cancel, &mut progress).await.map_err(|e| e.to_string())?;
            if i == 0 {
                let (archive, runtime) = (files.archive.clone(), files.runtime.clone());
                tokio::task::spawn_blocking(move || -> Result<(), String> {
                    extract_archive(&archive, &runtime).map_err(|e| e.to_string())?;
                    std::fs::write(runtime.join(wake::RUNTIME_DONE), b"").map_err(|e| e.to_string())?;
                    // The archive is not needed once unpacked; a leftover only takes disk space.
                    if let Err(e) = std::fs::remove_file(&archive) {
                        tracing::warn!("wake word archive stays on the disk: {e}");
                    }
                    Ok(())
                })
                .await
                .map_err(|e| e.to_string())??;
            }
        }
        before += entry.size;
    }
    Ok(())
}

impl Inner {
    fn files(&self) -> Option<Files> {
        Files::of(&self.deps.root, &self.deps.manifest)
    }

    fn status(&self) -> WakeStatus {
        let settings = *self.settings.lock().unwrap();
        let installed = self.files().is_some_and(|f| f.installed());
        let size: u64 = wake::IDS.iter().filter_map(|id| self.deps.manifest.iter().find(|e| e.id == *id)).map(|e| e.size).sum();
        let size = (size > 0).then_some(size);
        let live = self.live.lock().unwrap();
        let state = if !settings.enabled {
            WakeState::Off
        } else if live.percent.is_some() {
            WakeState::Downloading
        } else if live.reason.is_some() && live.worker.is_none() {
            WakeState::Error
        } else if live.paused {
            WakeState::Paused
        } else if live.worker.is_some() {
            if live.ready { WakeState::Listening } else { WakeState::Starting }
        } else {
            WakeState::Off
        };
        WakeStatus {
            enabled: settings.enabled,
            sensitivity: settings.sensitivity,
            installed,
            state,
            reason: live.reason.clone(),
            percent: live.percent,
            heard: live.heard,
            testing: live.test_until.is_some_and(|t| Instant::now() < t),
            size,
            silent: state == WakeState::Listening && live.silent,
            mic_silent: state == WakeState::Listening && live.zeros_ms >= MIC_SILENT_MS,
        }
    }

    /// A word that is on but does not listen says so in `voice.log` (a listening worker reports by itself).
    fn note_not_listening(&self) {
        let status = self.status();
        if status.state == WakeState::Listening {
            return;
        }
        {
            let mut live = self.live.lock().unwrap();
            if live.noted.is_some_and(|t| t.elapsed() < wake::REPORT_EVERY) {
                return;
            }
            live.noted = Some(Instant::now());
        }
        let reason = status.reason.map(|r| format!(" reason={r}")).unwrap_or_default();
        super::mic::log_line(&format!("wake not listening: state={:?}{reason}", status.state));
    }

    /// Tells the listener, only when something changed.
    fn publish(&self) {
        let status = self.status();
        {
            let mut live = self.live.lock().unwrap();
            if live.sent.as_ref() == Some(&status) {
                return;
            }
            live.sent = Some(status.clone());
        }
        let listener = self.listener.lock().unwrap().clone();
        if let Some(l) = listener {
            l(&status);
        }
    }

    fn start(self: &Arc<Self>, args: WorkerArgs, id: u64) -> Result<Worker, String> {
        let mut command = Command::new(&self.deps.exe);
        command.args(args.to_args()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000);
        }
        let mut child = command.spawn().map_err(|e| format!("The wake word did not start: {e}"))?;
        #[cfg(windows)]
        let job = {
            use std::os::windows::io::AsRawHandle;
            Job::new().and_then(|job| job.assign(child.as_raw_handle()).map(|()| job)).map_err(|e| tracing::warn!("wake word job object: {e}")).ok()
        };
        #[cfg(not(windows))]
        let job: Option<Job> = None;
        let out = child.stdout.take().ok_or("The wake word did not start: no output")?;
        let weak = Arc::downgrade(self);
        std::thread::Builder::new()
            .name("aisana-wake".into())
            .spawn(move || {
                for line in std::io::BufReader::new(out).lines() {
                    let Ok(line) = line else { break };
                    let (Some(inner), Some(line)) = (weak.upgrade(), wake::parse_line(&line)) else { continue };
                    inner.line(id, line);
                }
                if let Some(inner) = weak.upgrade() {
                    inner.ended(id);
                }
            })
            .map_err(|e| format!("The wake word did not start: {e}"))?;
        Ok(Worker { child, _job: job, args, id })
    }

    fn line(&self, id: u64, line: Line) {
        if self.line_at(id, line, super::speak::is_speaking(), &|word| super::speak::is_saying(word.written())) {
            super::mic::log_line("wake word ends the reading");
            super::speak::stop();
        }
    }

    /// Takes a line of the worker; `speaking` = Aisana reads aloud now. True when the reading is to end: both "stop" and
    /// "Aisana" end it. "Aisana" also starts a request, if the wake word itself is on; "stop" never does. T35.2: a word that
    /// `own_voice` finds in what Aisana is saying is its own voice from the speakers and does nothing.
    fn line_at(&self, id: u64, line: Line, speaking: bool, own_voice: &dyn Fn(Keyword) -> bool) -> bool {
        // T70.10: ten times a second, and nothing else changes with it.
        if let Line::Audio(chunk) = line {
            let mut live = self.live.lock().unwrap();
            if live.worker.as_ref().is_some_and(|w| w.id == id) {
                if let Some((to, left)) = &mut live.stream {
                    *left = left.saturating_sub(1);
                    if to.send(chunk).is_err() || *left == 0 {
                        live.stream = None;
                    }
                }
            }
            return false;
        }
        let word = match line {
            Line::Wake(_) => Some(Keyword::Name),
            Line::Weak(_) => Some(Keyword::WeakName),
            Line::Stop => Some(Keyword::Stop),
            Line::Enough => Some(Keyword::Enough),
            _ => None,
        };
        if word.is_some_and(own_voice) {
            super::mic::log_line("keyword ignored: it is in what is being read");
            return false;
        }
        let enabled = self.settings.lock().unwrap().enabled;
        let mut ends_reading = false;
        let mut sound = Vec::new();
        let mut after = None;
        let weak = matches!(line, Line::Weak(_));
        let wake_now = {
            let mut live = self.live.lock().unwrap();
            if live.worker.as_ref().is_none_or(|w| w.id != id) {
                return false;
            }
            match line {
                Line::Stop | Line::Enough => {
                    ends_reading = speaking;
                    false
                }
                Line::Ready => {
                    live.ready = true;
                    live.silent = false;
                    live.zeros_ms = 0;
                    live.reason = None;
                    false
                }
                Line::Level(m) => {
                    live.silent = m.no_signal();
                    let was = live.zeros_ms >= MIC_SILENT_MS;
                    live.zeros_ms = if live.silent { live.zeros_ms.saturating_add(m.chunks * super::endpoint::CHUNK_MS) } else { 0 };
                    if !was && live.zeros_ms >= MIC_SILENT_MS {
                        super::mic::log_line(&format!("microphone silent for {} s", live.zeros_ms / 1000));
                    }
                    super::mic::log_line(&format!("wake alive: chunks={} peak={:.4} silent={} model={} hits={}", m.chunks, m.peak, m.silent, m.model, m.hits));
                    false
                }
                Line::Failed(e) => {
                    tracing::warn!("wake word worker: {e}");
                    live.reason = Some(e);
                    false
                }
                Line::Wake(before) | Line::Weak(before) => {
                    sound = before;
                    let now = Instant::now();
                    let new = live.cooldown.accept(now);
                    if new {
                        live.heard += 1;
                    }
                    // A weak form stops no reading.
                    ends_reading = speaking && !weak;
                    // T70.12: a weak form never takes the sound away from a recording that goes on (its stream is dropped
                    // with the next chunk once the recording is over).
                    let start = new && enabled && !live.test_until.is_some_and(|t| now < t) && !(weak && live.stream.is_some());
                    if start {
                        let (to, from) = mpsc::channel();
                        live.stream = Some((to, wake::STREAM_CHUNKS));
                        after = Some(from);
                    }
                    start
                }
                Line::Audio(_) => false,
            }
        };
        self.publish();
        if wake_now {
            let on_wake = self.on_wake.lock().unwrap().clone();
            if let (Some(f), Some(after)) = (on_wake, after) {
                f(Woken { before: sound, after, weak });
            }
        }
        ends_reading
    }

    /// The worker ended without being asked to.
    fn ended(&self, id: u64) {
        {
            let mut live = self.live.lock().unwrap();
            if live.worker.as_ref().is_none_or(|w| w.id != id) {
                return;
            }
            live.worker = None;
            live.stream = None;
            live.ready = false;
            let now_ms = self.started.elapsed().as_millis() as u64;
            let microphone = live.reason.as_deref().is_some_and(wake::microphone_trouble);
            match on_crash(&mut live.crashes, now_ms) {
                CrashDecision::Restart { after_ms } => {
                    let after = if microphone { MICROPHONE_AGAIN } else { std::time::Duration::from_millis(after_ms) };
                    live.restart_at = Some(Instant::now() + after);
                }
                CrashDecision::GiveUp => {
                    // T34.1: a microphone that is gone for a while must not end the wake word until the next restart.
                    if microphone {
                        live.restart_at = Some(Instant::now() + RETRY_MICROPHONE);
                    } else {
                        live.gave_up = true;
                        live.reason.get_or_insert_with(|| "The wake word stopped unexpectedly".into());
                    }
                }
            }
        }
        self.publish();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use super::*;

    fn wake_in(dir: &std::path::Path, install: bool) -> Wake {
        let manifest = crate::ai::download::parse_manifest(include_str!("../../../../shared/ai/manifest.json")).unwrap();
        let files = Files::of(dir, &manifest).unwrap();
        if install {
            std::fs::create_dir_all(files.runtime.join("lib")).unwrap();
            std::fs::create_dir_all(&files.model).unwrap();
            std::fs::write(files.runtime.join(wake::RUNTIME_DONE), b"").unwrap();
            std::fs::write(files.runtime.join("lib").join("sherpa-onnx-c-api.dll"), b"x").unwrap();
            for f in wake::MODEL_FILES {
                std::fs::write(files.model.join(f), b"x").unwrap();
            }
        }
        let deps = WakeDeps { config_dir: dir.into(), root: dir.into(), manifest, downloader: Downloader::with_hosts(&[]), exe: dir.join("no-such-program.exe"), only_one: None };
        Wake::new(tokio::runtime::Handle::current(), deps)
    }

    /// T68.3: one listener in a Windows session, so one "Aisana" never opens two requests.
    #[cfg(windows)]
    #[test]
    fn only_one_copy_holds_the_name() {
        let name = format!("Local\\Aisana.test-{}", std::process::id());
        let first = Sole::take(&name);
        assert!(first.is_some() && Sole::take(&name).is_none(), "the second copy does not listen");
        drop(first);
        assert!(Sole::take(&name).is_some(), "free again when the first is gone");
    }

    /// T68.3: two detections within 1.5 s are one.
    #[test]
    fn two_detections_close_together_are_one() {
        let (mut cooldown, now) = (Cooldown::default(), Instant::now());
        assert!(cooldown.accept(now) && !cooldown.accept(now + std::time::Duration::from_millis(1500)));
    }

    #[tokio::test]
    async fn off_by_default_and_a_worker_that_cannot_start_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let wake = wake_in(dir.path(), true);
        let around = Surroundings { voice_on: true, ..Default::default() };
        wake.tick(around.clone());
        assert_eq!(wake.status().state, WakeState::Off);
        assert!(wake.status().installed && wake.status().size.is_some_and(|s| s > 30_000_000));
        wake.set(true, Sensitivity::Medium).unwrap();
        wake.tick(Surroundings { fullscreen: true, ..around.clone() });
        assert_eq!(wake.status().state, WakeState::Paused);
        wake.tick(around);
        let s = wake.status();
        assert_eq!(s.state, WakeState::Error);
        assert!(s.reason.unwrap().contains("did not start"));
        assert_eq!(wake.set(false, Sensitivity::Low).unwrap().state, WakeState::Off);
    }

    #[tokio::test]
    async fn a_detection_starts_a_request_but_not_during_the_test_and_not_twice() {
        let dir = tempfile::tempdir().unwrap();
        let wake = wake_in(dir.path(), true);
        let started = Arc::new(AtomicUsize::new(0));
        let count = started.clone();
        wake.on_wake(Arc::new(move |_| {
            count.fetch_add(1, Ordering::SeqCst);
        }));
        wake.set(true, Sensitivity::Medium).unwrap();
        // A stand-in worker that waits on its input.
        let child = Command::new("cmd.exe").args(["/c", "pause"]).stdin(Stdio::piped()).stdout(Stdio::null()).spawn().unwrap();
        let args = WorkerArgs { library: "x".into(), model: "y".into(), sensitivity: Sensitivity::Medium, mic: None, threshold: None };
        wake.inner.live.lock().unwrap().worker = Some(Worker { child, _job: None, args, id: 7 });
        wake.test(true);
        wake.inner.line(7, Line::Wake(Vec::new()));
        assert_eq!((wake.status().heard, started.load(Ordering::SeqCst)), (1, 0));
        wake.test(false);
        wake.inner.live.lock().unwrap().cooldown = Cooldown::default();
        wake.inner.line(7, Line::Wake(Vec::new()));
        wake.inner.line(7, Line::Wake(Vec::new()));
        assert_eq!((wake.status().heard, started.load(Ordering::SeqCst)), (2, 1));
        // T70.10: the sound after the name goes to whoever took the detection, until the worker is gone.
        let heard: Arc<Mutex<Vec<mpsc::Receiver<Vec<u8>>>>> = Arc::default();
        let kept = heard.clone();
        wake.on_wake(Arc::new(move |woken| kept.lock().unwrap().push(woken.after)));
        wake.inner.live.lock().unwrap().cooldown = Cooldown::default();
        wake.inner.line(7, Line::Wake(Vec::new()));
        wake.inner.line(7, Line::Audio(vec![1, 0]));
        wake.inner.line(6, Line::Audio(vec![9, 0]));
        wake.inner.line(7, Line::Audio(vec![2, 0]));
        let after = heard.lock().unwrap().pop().expect("a stream");
        assert_eq!(after.try_iter().collect::<Vec<_>>(), [vec![1, 0], vec![2, 0]]);
        // T70.12: a weak form heard during that recording leaves its stream alone.
        wake.inner.live.lock().unwrap().cooldown = Cooldown::default();
        wake.inner.line(7, Line::Weak(Vec::new()));
        wake.inner.line(7, Line::Audio(vec![3, 0]));
        assert_eq!((after.try_recv(), heard.lock().unwrap().len()), (Ok(vec![3, 0]), 0));
        wake.inner.ended(7);
        assert_eq!(after.try_recv(), Err(mpsc::TryRecvError::Disconnected));
        // A line of an older worker is ignored.
        wake.inner.line(6, Line::Wake(Vec::new()));
        assert_eq!(wake.status().heard, 4);
        wake.stop();
    }

    /// Lets the stand-in worker fail with `reason` four times in a row.
    fn fail_four_times(wake: &Wake, reason: &str) {
        for id in 1..=4 {
            let child = Command::new("cmd.exe").args(["/c", "pause"]).stdin(Stdio::piped()).stdout(Stdio::null()).spawn().unwrap();
            let args = WorkerArgs { library: "x".into(), model: "y".into(), sensitivity: Sensitivity::Medium, mic: None, threshold: None };
            wake.inner.live.lock().unwrap().worker = Some(Worker { child, _job: None, args, id });
            wake.inner.line(id, Line::Failed(reason.into()));
            wake.inner.ended(id);
        }
    }

    #[tokio::test]
    async fn a_failing_microphone_is_tried_again_and_a_failing_model_is_not() {
        let dir = tempfile::tempdir().unwrap();
        let wake = wake_in(dir.path(), true);
        wake.set(true, Sensitivity::Medium).unwrap();
        fail_four_times(&wake, "Microphone stopped: the device is gone");
        {
            let live = wake.inner.live.lock().unwrap();
            assert!(!live.gave_up && live.restart_at.is_some_and(|t| t > Instant::now() + RETRY_MICROPHONE / 2));
        }
        let s = wake.status();
        assert_eq!((s.state, s.reason.as_deref()), (WakeState::Error, Some("Microphone stopped: the device is gone")));
        wake.set(true, Sensitivity::Medium).unwrap();
        fail_four_times(&wake, "the wake word model did not load");
        assert!(wake.inner.live.lock().unwrap().gave_up);
    }

    /// T37.5: three more tries 2 s apart, then once a minute.
    #[tokio::test]
    async fn a_stopped_microphone_is_asked_again_after_two_seconds_three_times() {
        let dir = tempfile::tempdir().unwrap();
        let wake = wake_in(dir.path(), true);
        wake.set(true, Sensitivity::Medium).unwrap();
        for attempt in 1..=4u64 {
            let child = Command::new("cmd.exe").args(["/c", "pause"]).stdin(Stdio::piped()).stdout(Stdio::null()).spawn().unwrap();
            let args = WorkerArgs { library: "x".into(), model: "y".into(), sensitivity: Sensitivity::Medium, mic: None, threshold: None };
            wake.inner.live.lock().unwrap().worker = Some(Worker { child, _job: None, args, id: attempt });
            wake.inner.line(attempt, Line::Failed(crate::voice::mic::STALLED_ERROR.into()));
            wake.inner.ended(attempt);
            let wait = wake.inner.live.lock().unwrap().restart_at.expect("started again").saturating_duration_since(Instant::now());
            if attempt <= 3 {
                assert!(wait <= MICROPHONE_AGAIN, "try {attempt}: {wait:?}");
            } else {
                assert!(wait > RETRY_MICROPHONE / 2, "{wait:?}");
            }
        }
    }

    #[tokio::test]
    async fn a_listening_worker_that_gets_no_sound_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let wake = wake_in(dir.path(), true);
        wake.set(true, Sensitivity::Medium).unwrap();
        let child = Command::new("cmd.exe").args(["/c", "pause"]).stdin(Stdio::piped()).stdout(Stdio::null()).spawn().unwrap();
        let args = WorkerArgs { library: "x".into(), model: "y".into(), sensitivity: Sensitivity::Medium, mic: None, threshold: None };
        wake.inner.live.lock().unwrap().worker = Some(Worker { child, _job: None, args, id: 1 });
        wake.inner.line(1, Line::Ready);
        wake.inner.line(1, Line::Level(wake::Meter { chunks: 50, silent: 50, ..Default::default() }));
        assert!(wake.status().silent && !wake.status().mic_silent, "5 s of zeros: not yet");
        // M49: 10 s of zeros: the microphone is silent; one report with sound takes it back.
        wake.inner.line(1, Line::Level(wake::Meter { chunks: 50, silent: 50, ..Default::default() }));
        assert!(wake.status().mic_silent);
        assert_eq!(serde_json::to_value(wake.status()).unwrap()["micSilent"], true);
        wake.inner.line(1, Line::Level(wake::Meter { chunks: 50, silent: 2, peak: 0.1, ..Default::default() }));
        assert!(!wake.status().mic_silent);
        assert!(!wake.status().silent && wake.status().state == WakeState::Listening);
        wake.stop();
    }

    #[tokio::test]
    async fn stop_ends_a_reading_and_never_starts_a_request() {
        let dir = tempfile::tempdir().unwrap();
        let wake = wake_in(dir.path(), true);
        let started = Arc::new(AtomicUsize::new(0));
        let count = started.clone();
        wake.on_wake(Arc::new(move |_| {
            count.fetch_add(1, Ordering::SeqCst);
        }));
        let child = Command::new("cmd.exe").args(["/c", "pause"]).stdin(Stdio::piped()).stdout(Stdio::null()).spawn().unwrap();
        let args = WorkerArgs { library: "x".into(), model: "y".into(), sensitivity: Sensitivity::Medium, mic: None, threshold: None };
        wake.inner.live.lock().unwrap().worker = Some(Worker { child, _job: None, args, id: 1 });
        // The word is off: a worker that runs for a reading only ends it.
        assert!(wake.hears_stop());
        assert!(wake.inner.line_at(1, Line::Stop, true, &|_| false));
        assert!(wake.inner.line_at(1, Line::Wake(Vec::new()), true, &|_| false));
        assert!(!wake.inner.line_at(1, Line::Stop, false, &|_| false), "nothing is read: nothing to end");
        // T35.2: a word that Aisana is saying itself neither ends the reading nor starts a request; the others work.
        let own = |word: Keyword| word != Keyword::Enough;
        assert!(!wake.inner.line_at(1, Line::Stop, true, &own));
        assert!(!wake.inner.line_at(1, Line::Wake(Vec::new()), true, &own));
        assert!(!wake.inner.line_at(1, Line::Wake(Vec::new()), false, &own), "the last word of the reading");
        assert!(wake.inner.line_at(1, Line::Enough, true, &own));
        assert_eq!(started.load(Ordering::SeqCst), 0);
        wake.stop();
    }

    #[tokio::test]
    async fn without_files_turning_it_on_starts_the_download_and_turning_off_cancels_it() {
        let dir = tempfile::tempdir().unwrap();
        let wake = wake_in(dir.path(), false);
        let s = wake.set(true, Sensitivity::Medium).unwrap();
        assert!(!s.installed);
        assert_eq!(s.state, WakeState::Downloading);
        assert_eq!(wake.set(false, Sensitivity::Medium).unwrap().state, WakeState::Off);
    }
}
