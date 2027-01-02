//! Supervisor of the two local servers behind voice control (DATA_MODEL.md 12.3): `llama-server` and `whisper-server`
//! as hidden child processes inside a Job Object (they die with the agent), on free 127.0.0.1 ports, `llama-server`
//! behind a random key per launch. Lazy start, unload after idle, restart with back-off, stop after repeated crashes.
//! The two are independent (T28.3): the recognition works while the model cannot load.
//!
//! The decisions (`on_crash`, `idle_expired`, `with_cpu_fallback`, argument lists) are plain functions; Windows and process
//! calls are thin.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio::sync::{watch, Mutex as AsyncMutex};

use super::failure::{after_cpu_retry, classify, stronger, Failure, Reason, Server, NOT_READY};
use super::gpu::ALL_LAYERS;

pub const RESTART_DELAYS_MS: [u64; 3] = [2_000, 5_000, 15_000];
pub const CRASH_WINDOW_MS: u64 = 10 * 60 * 1000;
/// More crashes than this inside `CRASH_WINDOW_MS` stop the server until a manual retry.
pub const MAX_CRASHES: usize = 3;
/// The context window the server is started with, tokens (`-c`); the prompts are made to fit it (T68.4).
pub const CONTEXT_TOKENS: usize = 4096;
pub const IDLE_MS: u64 = 10 * 60 * 1000;
/// T36.3: a start is given up when the server has written nothing for this long (a slow disk is slow, not dead) ...
pub const START_SILENCE: Duration = Duration::from_secs(60);
/// ... or when it still is not ready after this long, whatever it writes.
pub const START_LIMIT: Duration = Duration::from_secs(600);
/// After a start that ran out of time, the next request starts the server again, but not sooner than this (T35.6).
pub const RETRY_GAP: Duration = Duration::from_secs(60);
/// This many starts in a row on which the card failed with an error (not by time) keep the model on the processor.
const CARD_FAILURES_TO_REMEMBER: u32 = 2;
/// T54.2: often enough that the 60 s of the recognition in `commands` end within 65 s.
const IDLE_CHECK: Duration = Duration::from_secs(5);
const MAX_LOG_LINES: usize = 50;

#[derive(Debug, Clone, PartialEq)]
pub enum CrashDecision {
    Restart { after_ms: u64 },
    GiveUp,
}

/// Records a crash at `now_ms` and decides: restart after 2, 5, 15 s, or give up on the 4th crash within 10 minutes.
pub fn on_crash(history: &mut Vec<u64>, now_ms: u64) -> CrashDecision {
    history.retain(|t| now_ms.saturating_sub(*t) < CRASH_WINDOW_MS);
    history.push(now_ms);
    if history.len() > MAX_CRASHES {
        CrashDecision::GiveUp
    } else {
        CrashDecision::Restart { after_ms: RESTART_DELAYS_MS[history.len() - 1] }
    }
}

/// True when the servers should be unloaded: running and idle for `after_ms` (0 = they are kept loaded).
pub fn idle_expired(last_used_ms: u64, now_ms: u64, after_ms: u64, running: bool) -> bool {
    running && after_ms > 0 && now_ms.saturating_sub(last_used_ms) >= after_ms
}

/// How long the start of a server probably takes, in seconds: the last one measured, else guessed from the size of its
/// model (about 300 MB a second from the disk and 3 s on top).
pub fn load_estimate_sec(last_ms: u64, model_bytes: u64) -> u64 {
    if last_ms > 0 {
        last_ms.div_ceil(1000)
    } else {
        model_bytes / 300_000_000 + 3
    }
}

/// `ngl` layers go to the video card (T28.1); with less than all of them the projector stays on the processor.
/// M49: with `no_card` (built-in graphics) no device is used at all: the Vulkan build would otherwise hand the long
/// prompt to the built-in graphics even with `-ngl 0`, many times slower than the processor.
pub fn llama_args(model: &Path, mmproj: Option<&Path>, port: u16, key: &str, ngl: u32, no_card: bool) -> Vec<String> {
    let ngl = if no_card { 0 } else { ngl };
    let mut a: Vec<String> = ["-m"].iter().map(|s| s.to_string()).collect();
    a.push(model.display().to_string());
    // The optional Screen help package (DATA_MODEL.md 13.3): the projector that lets the model read an image.
    if let Some(p) = mmproj {
        a.push("--mmproj".into());
        a.push(p.display().to_string());
        if ngl < ALL_LAYERS {
            a.push("--no-mmproj-offload".into());
        }
    }
    let ngl = ngl.to_string();
    // T29.A, memory: by default llama-server keeps up to 8 GB of old prompts in the RAM and 32 checkpoints per slot. No
    // prompt cache and 4 checkpoints are as fast for our few long prompts and take about half a gigabyte less (measured).
    // T70.4: one conversation is asked at a time, so one slot (the server takes four by itself).
    let context = CONTEXT_TOKENS.to_string();
    for s in ["-c", context.as_str(), "--parallel", "1", "-ngl", ngl.as_str(), "--cache-ram", "0", "--ctx-checkpoints", "4", "--jinja", "--no-webui", "--host", "127.0.0.1", "--port"] {
        a.push(s.to_string());
    }
    a.push(port.to_string());
    a.push("--api-key".into());
    a.push(key.into());
    // M49: on the processor the threads are the physical cores (hyper-threads only slow the arithmetic down).
    if ngl == "0" {
        a.push("-t".into());
        a.push(physical_cores().to_string());
    }
    if no_card {
        a.push("-dev".into());
        a.push("none".into());
    }
    a
}

pub fn whisper_args(model: &Path, port: u16, threads: usize) -> Vec<String> {
    vec![
        "-m".into(),
        model.display().to_string(),
        "--host".into(),
        "127.0.0.1".into(),
        "--port".into(),
        port.to_string(),
        "-t".into(),
        threads.max(1).to_string(),
    ]
}

/// A free loopback port (bind to 0, read it, release it).
pub fn free_port() -> std::io::Result<u16> {
    Ok(std::net::TcpListener::bind(("127.0.0.1", 0))?.local_addr()?.port())
}

/// A random key for one launch of `llama-server` (64 hex characters).
pub fn new_key() -> String {
    crate::config::random_bytes(32).iter().map(|b| format!("{b:02x}")).collect()
}

// ---- Job Object -------------------------------------------------------------------------------------------------

#[cfg(windows)]
pub use job::Job;

#[cfg(windows)]
mod job {
    use std::ffi::c_void;
    use std::os::windows::io::RawHandle;

    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };

    /// A Job Object with `KILL_ON_JOB_CLOSE`: every process assigned to it dies when this value (or the agent) goes away.
    pub struct Job(HANDLE);

    // SAFETY: a job handle is only passed to thread-safe kernel calls.
    unsafe impl Send for Job {}
    unsafe impl Sync for Job {}

    impl Job {
        pub fn new() -> std::io::Result<Job> {
            // SAFETY: plain Win32 calls with valid arguments; the handle is closed in `Drop`.
            unsafe {
                let handle = CreateJobObjectW(None, PCWSTR::null()).map_err(|e| std::io::Error::other(e.to_string()))?;
                let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
                info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                let set = SetInformationJobObject(
                    handle,
                    JobObjectExtendedLimitInformation,
                    &info as *const _ as *const c_void,
                    std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                );
                if let Err(e) = set {
                    let _ = CloseHandle(handle);
                    return Err(std::io::Error::other(e.to_string()));
                }
                Ok(Job(handle))
            }
        }

        pub fn assign(&self, process: RawHandle) -> std::io::Result<()> {
            // SAFETY: `process` is a live process handle owned by the caller.
            unsafe { AssignProcessToJobObject(self.0, HANDLE(process)).map_err(|e| std::io::Error::other(e.to_string())) }
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            // SAFETY: the handle came from `CreateJobObjectW` and is closed once.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

#[cfg(not(windows))]
pub struct Job;

#[cfg(not(windows))]
impl Job {
    pub fn new() -> std::io::Result<Job> {
        Ok(Job)
    }
}

// ---- Supervisor -------------------------------------------------------------------------------------------------

/// What `ensure_started` hands to the pipeline.
#[derive(Debug, Clone, PartialEq)]
pub struct Endpoints {
    pub llama_port: u16,
    pub llama_key: String,
    pub whisper_port: u16,
    /// The recognition runs on the video card (a longer first start, a short limit).
    pub whisper_gpu: bool,
}

/// What the settings window shows: `Loading` -> `loading`, `Ready` -> `ready`, `Stopped` -> `error`.
#[derive(Debug, Clone, PartialEq)]
pub enum SupState {
    Idle,
    Loading,
    Ready,
    /// A server gave up after repeated crashes or could not start. The other one may still work (the model's comes first).
    Stopped(Failure),
}

#[derive(Debug, Clone)]
pub struct SupervisorConfig {
    pub llama_exe: PathBuf,
    pub llama_model: PathBuf,
    /// The projector of the Screen help package, when it is installed.
    pub mmproj: Option<PathBuf>,
    /// Layers of the model on the video card (`-ngl`, `gpu::gpu_layers`).
    pub ngl: u32,
    pub whisper_exe: PathBuf,
    pub whisper_model: PathBuf,
    /// Quiet time after which both servers are unloaded (`voice.unloadAfterMin`); 0 = never.
    pub unload_after_ms: u64,
    /// whisper_exe is the GPU build.
    pub whisper_gpu: bool,
    /// M49: a weak PC without "Smart answers": the model is never started.
    pub commands_only: bool,
    /// M49: built-in graphics only: the model uses no device (`-dev none`).
    pub no_card: bool,
    /// T56.3: the recognition of ru and kk, when its files are there. `whisper_model` is empty when no language of
    /// speech needs whisper.
    pub sherpa: Option<SherpaStt>,
    /// T64.5: Kazakh commands by Vosk, when Kazakh is a language of speech and its files are there.
    pub vosk: Option<VoskStt>,
}

/// T64.5: what the worker of `voice::vosk_engine` is started with.
#[derive(Debug, Clone, PartialEq)]
pub struct VoskStt {
    /// The agent itself (`--vosk-worker`).
    pub exe: PathBuf,
    pub library: PathBuf,
    pub model: PathBuf,
    pub grammar: PathBuf,
}

/// T56.3: what the worker of `voice::stt_engine` is started with.
#[derive(Debug, Clone, PartialEq)]
pub struct SherpaStt {
    /// The agent itself (`--stt-worker`).
    pub exe: PathBuf,
    pub library: PathBuf,
    pub model: PathBuf,
    pub tokens: PathBuf,
    /// T80.19: the folder of GigaAM v4, when its files are there and a language of speech it hears is chosen.
    pub gigaam: Option<PathBuf>,
    /// T80.19: Kazakh is a language of speech: `stt-kkru` hears first also in free speech, and its words with a Kazakh
    /// letter stay.
    pub kazakh: bool,
}

/// The languages `stt-kkru` hears (DATA_MODEL.md 12.2).
pub const SHERPA_LANGS: [&str; 2] = ["ru", "kk"];
/// T80.19: the languages GigaAM v4 hears. English joins when a measurement says so (the line that offers the download
/// in `voice.recognition_offer` speaks of Russian only).
pub const GIGAAM_LANGS: [&str; 1] = ["ru"];

impl SupervisorConfig {
    fn whisper_present(&self) -> bool {
        !self.whisper_model.as_os_str().is_empty()
    }

    /// Whether a phrase of this language goes to sherpa-onnx.
    fn sherpa_for(&self, language: &str) -> bool {
        let gigaam = self.sherpa.as_ref().is_some_and(|s| s.gigaam.is_some()) && GIGAAM_LANGS.contains(&language);
        self.sherpa.is_some() && (SHERPA_LANGS.contains(&language) || gigaam || !self.whisper_present())
    }

    /// English words of sherpa-onnx are English: GigaAM is loaded and hears English.
    fn sherpa_english(&self) -> bool {
        GIGAAM_LANGS.contains(&"en") && self.sherpa.as_ref().is_some_and(|s| s.gigaam.is_some())
    }
}

/// T56.3: a recognised phrase, the language it was recognised in and whether it was told words to expect.
#[derive(Debug, Clone, PartialEq)]
pub struct Recognised {
    pub text: String,
    pub language: String,
    pub prompted: bool,
}

/// T56.3: whether a phrase of languages of two recognitions is one of `others` (whisper's), by the chances whisper
/// gives (`verbose_json`): only when one of them is three times as probable as Russian and Kazakh together. Whisper
/// hardly ever calls Kazakh by its name and spreads it over other languages, so a small lead of another one means
/// nothing. Measured on the owner's 60 recordings: ru 20, kk 16, en 18 sent to the right recognition (docs/BLOCKERS.md).
pub fn told_by_whisper(body: &str, others: &[&str]) -> Option<String> {
    leads(body, others, 3.0)
}

/// The most probable of `others`, when it is more than `times` as probable as Russian and Kazakh together.
fn leads(body: &str, others: &[&str], times: f64) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let chances = v.get("language_probabilities")?.as_object()?;
    let chance = |l: &str| chances.get(l).and_then(serde_json::Value::as_f64).unwrap_or(0.0);
    let (best, p) = others.iter().map(|l| (*l, chance(l))).max_by(|a, b| a.1.total_cmp(&b.1))?;
    let sherpa: f64 = SHERPA_LANGS.iter().map(|l| chance(l)).sum();
    (p > times * sherpa).then(|| best.to_string())
}

/// M56, the cascade: `stt-kkru` heard no command of its languages, whisper (forced to the first of `whisper`) hears the
/// same sound. The language of whisper whose text is to be used, or `None`: the words of `stt-kkru` stay. Whisper's own
/// language is taken when it is far ahead (`told_by_whisper`) — the wide lead is for Kazakh, so without `kazakh` among the
/// languages of speech the likelier one wins (0.82.0: an English dictation stayed in Cyrillic; of the owner's 20 Russian
/// recordings none was likelier English). A text that is a command of it needs only that smaller lead in any case, so a
/// Russian phrase whisper translates into an English command is not carried out.
fn second_hearing(body: &str, whisper: &[&str], kazakh: bool, command: &dyn Fn(&str, &str) -> bool) -> Option<String> {
    let told = if kazakh { told_by_whisper(body, whisper) } else { leads(body, whisper, 1.0) };
    if let Some(language) = told {
        return Some(language);
    }
    let text = parse_whisper_response(body).ok()?;
    let first = *whisper.first()?;
    (command(&text, first) && leads(body, &[first], 1.0).is_some()).then(|| first.to_string())
}

/// Which of the sherpa languages of speech a recognised text is: Kazakh by the letters only it has.
fn sherpa_language<'a>(text: &str, among: &[&'a str], english: bool) -> Option<&'a str> {
    let latin = text.chars().any(|c| c.is_ascii_alphabetic()) && !text.chars().any(|c| ('а'..='я').contains(&c) || ('А'..='Я').contains(&c));
    if latin && english && among.contains(&"en") {
        return among.iter().find(|l| **l == "en").copied();
    }
    let wanted = if crate::voice::stt_engine::kazakh(text) { "kk" } else { "ru" };
    among.iter().find(|l| **l == wanted).or_else(|| among.iter().find(|l| SHERPA_LANGS.contains(l))).copied()
}

/// One attempt with `ngl` layers; if it fails and layers were on the card, one more entirely on the processor (T28.1).
/// Both attempts are logged. Returns what started, the layers it runs with and the failure of the card, if there was one.
pub async fn with_cpu_fallback<T, F, Fut>(ngl: u32, mut attempt: F) -> Result<(T, u32, Option<Failure>), Failure>
where
    F: FnMut(u32) -> Fut,
    Fut: std::future::Future<Output = Result<T, Failure>>,
{
    let first = match attempt(ngl).await {
        Ok(started) => return Ok((started, ngl, None)),
        Err(f) => f,
    };
    tracing::warn!(target: "voice", "model start with -ngl {ngl} failed ({:?}, exit {:?}): {}", first.reason, first.code, first.detail);
    if ngl == 0 {
        return Err(first);
    }
    match attempt(0).await {
        Ok(started) => {
            tracing::info!(target: "voice", "model start with -ngl 0 succeeded");
            Ok((started, 0, Some(first)))
        }
        Err(second) => {
            tracing::warn!(target: "voice", "model start with -ngl 0 failed ({:?}, exit {:?}): {}", second.reason, second.code, second.detail);
            Err(after_cpu_retry(&first, second))
        }
    }
}

/// The limits of one start and the gap before the next one (the tests shorten them).
#[derive(Debug, Clone, Copy)]
struct Limits {
    silence: Duration,
    total: Duration,
    gap: Duration,
}

#[derive(Default)]
struct Tail {
    /// When the server last wrote anything; `None` before its first output.
    heard: Option<Instant>,
    last: String,
    logged: usize,
    /// The line that says the most about a failure.
    hint: Option<(Reason, String)>,
}

struct Spec {
    server: Server,
    exe: PathBuf,
    args: Vec<String>,
    port: u16,
    health: &'static str,
}

struct Live {
    port: u16,
    key: String,
    /// Dropping the sender (or sending) tells the monitor to kill its child and exit.
    stop: watch::Sender<bool>,
    /// Ends when the monitor has killed its child (the sender of it is dropped).
    gone: tokio::sync::oneshot::Receiver<()>,
}

/// One of the two servers: it starts, fails and restarts on its own.
#[derive(Default)]
struct Slot {
    live: AsyncMutex<Option<Live>>,
    failure: Mutex<Option<Failure>>,
    crashes: Mutex<Vec<u64>>,
    starting: AtomicBool,
    up: AtomicBool,
    /// T37.1: this start of the server has answered a real request.
    answered: AtomicBool,
    /// When the running start began, and how long the last successful one took (ms).
    since: Mutex<Option<Instant>>,
    last_load_ms: std::sync::atomic::AtomicU64,
    /// When the failure of this server was noted (`RETRY_GAP` counts from here).
    failed_at: Mutex<Option<Instant>>,
}

impl Slot {
    fn fail(&self, failure: Failure) {
        tracing::warn!(target: "voice", "{} did not start or stopped ({:?}{}): {}", failure.server.name(), failure.reason, if failure.timed_out { ", out of time" } else { "" }, failure.detail);
        *self.failed_at.lock().unwrap() = Some(Instant::now());
        *self.failure.lock().unwrap() = Some(failure);
    }
}

/// `starting` of a slot, cleared also when the start is abandoned.
struct Starting<'a>(&'a AtomicBool);

impl<'a> Starting<'a> {
    fn new(flag: &'a AtomicBool) -> Starting<'a> {
        flag.store(true, Ordering::SeqCst);
        Starting(flag)
    }
}

impl Drop for Starting<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// Told the model file that runs on the processor only because the card could not take it.
pub type CpuFallbackHook = Arc<dyn Fn(&Path) + Send + Sync>;
/// T80.20: told that the worker of sherpa-onnx holds no GigaAM though it was given one.
pub type GigaamLostHook = Arc<dyn Fn() + Send + Sync>;

struct Inner {
    job: Job,
    cfg: Mutex<Option<SupervisorConfig>>,
    llm: Slot,
    /// whisper.
    stt: Slot,
    /// M56: sherpa-onnx (`stt-kkru`), beside whisper.
    kkru: Slot,
    /// T64.5: Vosk, for the Kazakh commands; loaded by the first Kazakh phrase, never when Kazakh is not chosen.
    vosk: Slot,
    /// M56: `stt-kkru` of a speaker of both recognitions is loaded at the start (the host asks for it); T70.4: once it
    /// has left for being idle, it comes back with the next phrase only.
    resident: AtomicBool,
    /// T70.4: `voice.unloadAfterMin` as the settings have it, for `stt-kkru`; 0 = never.
    recognition_after_ms: AtomicU64,
    /// T67.3a: the last request to the model; the recognition does not move it.
    llm_used_ms: Mutex<u64>,
    state: watch::Sender<SupState>,
    on_cpu_fallback: Mutex<Option<CpuFallbackHook>>,
    on_gigaam_lost: Mutex<Option<GigaamLostHook>>,
    t0: Instant,
    last_used_ms: Mutex<u64>,
    /// `START_SILENCE`, `START_LIMIT`, `RETRY_GAP`.
    limits: Mutex<Limits>,
    /// Starts of the model in a row on which the card failed with an error and the processor worked.
    card_failures: std::sync::atomic::AtomicU32,
    /// The tests run a stand-in instead of the real server.
    #[cfg(test)]
    stand_in: Mutex<Option<StandIn>>,
}

#[cfg(test)]
type StandIn = Arc<dyn Fn(Server, u16, &[String]) -> std::process::Command + Send + Sync>;

/// One process of the supervisor. Both recognitions are `Server::Stt` to the outside.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Proc {
    Llm,
    Whisper,
    Kkru,
    Vosk,
}

impl Proc {
    fn server(self) -> Server {
        match self {
            Proc::Llm => Server::Llm,
            _ => Server::Stt,
        }
    }
}

#[derive(Clone)]
pub struct Supervisor {
    inner: Arc<Inner>,
    /// Background work runs on this handle, never on a bare `tokio::spawn` (commands may run outside the runtime).
    handle: tokio::runtime::Handle,
}

fn plain_failure(server: Server, detail: impl Into<String>) -> Failure {
    Failure { server, reason: if server == Server::Llm { Reason::Crash } else { Reason::Stt }, code: None, detail: detail.into(), timed_out: false }
}

const NOT_INSTALLED: &str = "Voice control is not installed";
/// M49: the detail of the refusal to start the model in commands-only mode (the log only).
const COMMANDS_ONLY: &str = "Commands only on this PC: the model is not used";

impl Supervisor {
    pub fn new(handle: tokio::runtime::Handle) -> std::io::Result<Supervisor> {
        let sup = Supervisor {
            inner: Arc::new(Inner {
                job: Job::new()?,
                cfg: Mutex::new(None),
                llm: Slot::default(),
                stt: Slot::default(),
                kkru: Slot::default(),
                vosk: Slot::default(),
                resident: AtomicBool::new(false),
                recognition_after_ms: AtomicU64::new(IDLE_MS),
                llm_used_ms: Mutex::new(0),
                state: watch::channel(SupState::Idle).0,
                on_cpu_fallback: Mutex::new(None),
                on_gigaam_lost: Mutex::new(None),
                t0: Instant::now(),
                last_used_ms: Mutex::new(0),
                limits: Mutex::new(Limits { silence: START_SILENCE, total: START_LIMIT, gap: RETRY_GAP }),
                card_failures: Default::default(),
                #[cfg(test)]
                stand_in: Mutex::new(None),
            }),
            handle,
        };
        sup.spawn_idle_watch();
        Ok(sup)
    }

    pub fn subscribe(&self) -> watch::Receiver<SupState> {
        self.inner.state.subscribe()
    }

    pub fn state(&self) -> SupState {
        self.inner.state.borrow().clone()
    }

    fn slot(&self, proc: Proc) -> &Slot {
        match proc {
            Proc::Llm => &self.inner.llm,
            Proc::Whisper => &self.inner.stt,
            Proc::Kkru => &self.inner.kkru,
            Proc::Vosk => &self.inner.vosk,
        }
    }

    /// The recognition that hears a phrase first: `stt-kkru` when it is there.
    fn first_speech(&self) -> Proc {
        if self.inner.cfg.lock().unwrap().as_ref().is_some_and(|c| c.sherpa.is_some()) {
            Proc::Kkru
        } else {
            Proc::Whisper
        }
    }

    /// M56: the speaker's languages need both recognitions.
    pub fn cascade(&self) -> bool {
        self.inner.cfg.lock().unwrap().as_ref().is_some_and(|c| c.sherpa.is_some() && c.whisper_present())
    }

    /// M56: the second recognition of the cascade is in the memory.
    pub fn second_is_up(&self) -> bool {
        self.inner.stt.up.load(Ordering::SeqCst)
    }

    /// M56: `stt-kkru` of the cascade is loaded at once, before the first phrase.
    pub fn keep_first_recognition(&self) {
        self.inner.resident.store(true, Ordering::SeqCst);
    }

    /// T67.3a: somebody began to speak: a model that is not in the memory starts loading beside the phrase and its
    /// recognition. One that is there is left alone, so speech that never reaches it does not keep it loaded.
    pub fn preload_llm(&self) {
        let slot = &self.inner.llm;
        if slot.up.load(Ordering::SeqCst) || slot.starting.load(Ordering::SeqCst) || !self.may_start(Proc::Llm) || self.inner.cfg.lock().unwrap().is_none() {
            return;
        }
        let sup = self.clone();
        self.handle.spawn(async move {
            let _ = sup.ensure_llm().await;
        });
    }

    /// T70.12: the name was heard: when a language of speech is heard by whisper, it starts loading beside the phrase,
    /// after the first recognition (two loads at once starve each other). It leaves by the same quiet time as before.
    pub fn preload_second(&self, languages: &[String]) {
        let slot = &self.inner.stt;
        if !self.cascade() || languages.iter().all(|l| self.sherpa_for(l)) || slot.up.load(Ordering::SeqCst) || slot.starting.load(Ordering::SeqCst) || !self.may_start(Proc::Whisper) {
            return;
        }
        let sup = self.clone();
        self.handle.spawn(async move {
            let _ = sup.ensure_stt().await;
            let _ = sup.ensure(Proc::Whisper).await;
        });
    }

    /// Why this server is down; `None` while it works or has not been asked for.
    pub fn failure_of(&self, server: Server) -> Option<Failure> {
        let of = |proc: Proc| self.slot(proc).failure.lock().unwrap().clone();
        match server {
            Server::Llm => of(Proc::Llm),
            Server::Stt => of(self.first_speech()),
        }
    }

    /// A request may start this server: nothing failed, or the start ran out of time and the gap has gone by. Any other
    /// failure (the device, a file, repeated crashes) waits for a manual `retry`.
    pub fn can_start(&self, server: Server) -> bool {
        let proc = match server {
            Server::Llm => Proc::Llm,
            Server::Stt => self.first_speech(),
        };
        self.may_start(proc)
    }

    fn may_start(&self, proc: Proc) -> bool {
        let gap = self.inner.limits.lock().unwrap().gap;
        let slot = self.slot(proc);
        let long_ago = slot.failed_at.lock().unwrap().is_none_or(|t| t.elapsed() >= gap);
        let failure = slot.failure.lock().unwrap().clone();
        !(proc == Proc::Llm && self.commands_only()) && failure.is_none_or(|f| f.timed_out && long_ago)
    }

    /// T37.1: the model has answered since it started. Until then an answer may take far longer: the first one after
    /// installing compiles the programs of the video card.
    pub fn llm_answered(&self) -> bool {
        self.inner.llm.answered.load(Ordering::SeqCst)
    }

    pub fn note_llm_answer(&self) {
        self.inner.llm.answered.store(true, Ordering::SeqCst);
    }

    /// The server answers requests now.
    pub fn is_up(&self, server: Server) -> bool {
        let proc = match server {
            Server::Llm => Proc::Llm,
            Server::Stt => self.first_speech(),
        };
        self.slot(proc).up.load(Ordering::SeqCst)
    }

    fn slots(&self) -> [&Slot; 4] {
        [&self.inner.llm, &self.inner.stt, &self.inner.kkru, &self.inner.vosk]
    }

    fn compute_state(&self) -> SupState {
        let slots = self.slots();
        if slots.iter().any(|s| s.starting.load(Ordering::SeqCst)) {
            SupState::Loading
            // Vosk only sharpens the Kazakh commands: its failure is in the log, not a stopped voice control.
        } else if let Some(f) = slots[..3].iter().find_map(|s| s.failure.lock().unwrap().clone()) {
            SupState::Stopped(f)
        } else if slots.iter().any(|s| s.up.load(Ordering::SeqCst)) {
            SupState::Ready
        } else {
            SupState::Idle
        }
    }

    fn publish(&self) {
        self.inner.state.send_if_modified(|state| {
            let next = self.compute_state();
            let changed = *state != next;
            *state = next;
            changed
        });
    }

    /// Sets the files to run. A changed config takes effect at the next start and forgets the failure of what changed.
    pub fn configure(&self, cfg: Option<SupervisorConfig>) {
        let (llm_changed, stt_changed, sherpa_changed) = {
            let mut current = self.inner.cfg.lock().unwrap();
            let sherpa = current.as_ref().and_then(|c| c.sherpa.clone()) != cfg.as_ref().and_then(|c| c.sherpa.clone());
            let llm = |c: &SupervisorConfig| (c.llama_exe.clone(), c.llama_model.clone(), c.mmproj.clone(), c.ngl, c.commands_only, c.no_card);
            let stt = |c: &SupervisorConfig| (c.whisper_exe.clone(), c.whisper_model.clone(), c.whisper_gpu, c.sherpa.clone(), c.vosk.clone());
            let changed = (current.as_ref().map(llm) != cfg.as_ref().map(llm), current.as_ref().map(stt) != cfg.as_ref().map(stt));
            *current = cfg;
            (changed.0, changed.1, sherpa)
        };
        // T80.19: the worker of sherpa-onnx that runs holds the models it started with: other ones (GigaAM has come, or
        // Kazakh was chosen) take a new worker, the next phrase starts it.
        if sherpa_changed && self.inner.kkru.up.load(Ordering::SeqCst) {
            let sup = self.clone();
            self.handle.spawn(async move {
                Self::unload(&sup.inner.kkru).await;
                sup.publish();
            });
        }
        if llm_changed {
            self.inner.card_failures.store(0, Ordering::SeqCst);
        }
        for (changed, slot) in [(llm_changed, &self.inner.llm), (stt_changed, &self.inner.stt), (stt_changed, &self.inner.kkru), (stt_changed, &self.inner.vosk)] {
            if changed {
                *slot.failure.lock().unwrap() = None;
                slot.crashes.lock().unwrap().clear();
            }
        }
        self.publish();
    }

    pub fn set_cpu_fallback_hook(&self, hook: CpuFallbackHook) {
        *self.inner.on_cpu_fallback.lock().unwrap() = Some(hook);
    }

    /// T80.20: told when the worker of sherpa-onnx runs without the GigaAM it was given.
    pub fn set_gigaam_lost_hook(&self, hook: GigaamLostHook) {
        *self.inner.on_gigaam_lost.lock().unwrap() = Some(hook);
    }

    fn gigaam_lost(&self) {
        let hook = self.inner.on_gigaam_lost.lock().unwrap().clone();
        if let Some(hook) = hook {
            hook();
        }
    }

    /// T80.20: the worker of sherpa-onnx is let go, the next phrase starts one with the files that are there now.
    pub async fn reload_sherpa(&self) {
        Self::unload(&self.inner.kkru).await;
        self.publish();
    }

    /// T70.4: the quiet time of `stt-kkru` (`set_unload_after` is shorter when only commands are recognized).
    pub fn set_recognition_after(&self, ms: u64) {
        self.inner.recognition_after_ms.store(ms, Ordering::SeqCst);
    }

    pub fn set_unload_after(&self, ms: u64) {
        if let Some(c) = self.inner.cfg.lock().unwrap().as_mut() {
            c.unload_after_ms = ms;
        }
    }

    /// While a server starts: the seconds that are probably left (at least 1).
    pub fn loading_eta_sec(&self) -> Option<u32> {
        let cfg = self.inner.cfg.lock().unwrap().clone()?;
        let kkru = cfg.sherpa.as_ref().map(|s| (&self.inner.kkru, &s.model));
        [(&self.inner.llm, &cfg.llama_model), (&self.inner.stt, &cfg.whisper_model)]
            .into_iter()
            .chain(kkru)
            .filter(|(slot, _)| slot.starting.load(Ordering::SeqCst))
            .filter_map(|(slot, model)| {
                let since = (*slot.since.lock().unwrap())?;
                let size = std::fs::metadata(model).map_or(0, |m| m.len());
                let expected = load_estimate_sec(slot.last_load_ms.load(Ordering::SeqCst), size);
                Some(expected.saturating_sub(since.elapsed().as_secs()).max(1) as u32)
            })
            .max()
    }

    fn now_ms(&self) -> u64 {
        self.inner.t0.elapsed().as_millis() as u64
    }

    /// Marks a voice request: restarts the idle clock of the recognition.
    pub fn touch(&self) {
        *self.inner.last_used_ms.lock().unwrap() = self.now_ms();
    }

    /// Marks a request to the model: restarts its own idle clock.
    pub fn touch_llm(&self) {
        *self.inner.llm_used_ms.lock().unwrap() = self.now_ms();
    }

    fn touch_of(&self, proc: Proc) {
        if proc == Proc::Llm {
            self.touch_llm();
        } else {
            self.touch();
        }
    }

    /// Lazy start of both servers, one after the other (T36.3: two loads at once starve each other on a slow disk): the
    /// recognition first, as the phrase needs it first. The error is the model's when both failed.
    pub async fn ensure_started(&self) -> Result<Endpoints, String> {
        let stt = self.ensure_stt().await;
        // M49: in commands-only mode the recognition is all there is (no model port).
        if self.commands_only() {
            let (whisper_port, whisper_gpu) = stt.map_err(|f| f.detail)?;
            return Ok(Endpoints { llama_port: 0, llama_key: String::new(), whisper_port, whisper_gpu });
        }
        let llm = self.ensure_llm().await;
        let (llama_port, llama_key) = llm.map_err(|f| f.detail)?;
        let (whisper_port, whisper_gpu) = stt.map_err(|f| f.detail)?;
        Ok(Endpoints { llama_port, llama_key, whisper_port, whisper_gpu })
    }

    /// The model server (port and key), started on the first call; waits until it is healthy.
    pub async fn ensure_llm(&self) -> Result<(u16, String), Failure> {
        self.ensure(Proc::Llm).await
    }

    /// The recognition that hears first (port, whether it runs on the card), started on the first call. It does not need
    /// the model.
    pub async fn ensure_stt(&self) -> Result<(u16, bool), Failure> {
        self.stt_of(self.first_speech()).await
    }

    async fn stt_of(&self, proc: Proc) -> Result<(u16, bool), Failure> {
        let (port, _) = self.ensure(proc).await?;
        let gpu = proc == Proc::Whisper && self.inner.cfg.lock().unwrap().as_ref().is_some_and(|c| c.whisper_gpu);
        Ok((port, gpu))
    }

    fn sherpa_english(&self) -> bool {
        self.inner.cfg.lock().unwrap().as_ref().is_some_and(SupervisorConfig::sherpa_english)
    }

    /// Whether a phrase of this language is heard by sherpa-onnx.
    pub fn sherpa_for(&self, language: &str) -> bool {
        self.inner.cfg.lock().unwrap().as_ref().is_some_and(|c| c.sherpa_for(language))
    }

    /// M49: the model is not used on this PC (a weak PC without "Smart answers").
    pub fn commands_only(&self) -> bool {
        self.inner.cfg.lock().unwrap().as_ref().is_some_and(|c| c.commands_only)
    }

    async fn ensure(&self, proc: Proc) -> Result<(u16, String), Failure> {
        let server = proc.server();
        // M49: nothing starts the model in commands-only mode; it is no failure of the model either.
        if server == Server::Llm && self.commands_only() {
            return Err(plain_failure(server, COMMANDS_ONLY));
        }
        // T36.3: the model waits while the recognition is starting (the lock of its slot is held for the whole start).
        if server == Server::Llm {
            drop(self.slot(self.first_speech()).live.lock().await);
        }
        let slot = self.slot(proc);
        let mut live = slot.live.lock().await;
        self.touch_of(proc);
        let failed = slot.failure.lock().unwrap().clone();
        if let Some(f) = failed {
            if !self.may_start(proc) {
                return Err(f);
            }
            // T35.6: the start ran out of time: this request starts the server again.
            *slot.failure.lock().unwrap() = None;
            slot.crashes.lock().unwrap().clear();
            *live = None;
        }
        if let Some(l) = live.as_ref() {
            return Ok((l.port, l.key.clone()));
        }
        if self.inner.cfg.lock().unwrap().is_none() {
            return Err(plain_failure(server, NOT_INSTALLED));
        }
        let port = free_port().map_err(|e| plain_failure(server, e.to_string()))?;
        let key = new_key();
        let began = Instant::now();
        let started = {
            *slot.since.lock().unwrap() = Some(began);
            let _starting = Starting::new(&slot.starting);
            self.publish();
            self.launch(proc, port, &key).await
        };
        let result = match started {
            Ok(running) => {
                let (stop, stop_rx) = watch::channel(false);
                let (ended, gone) = tokio::sync::oneshot::channel();
                slot.answered.store(false, Ordering::SeqCst);
                slot.up.store(true, Ordering::SeqCst);
                self.spawn_monitor(proc, port, key.clone(), running, stop_rx, ended);
                *live = Some(Live { port, key: key.clone(), stop, gone });
                slot.last_load_ms.store(began.elapsed().as_millis().max(1) as u64, Ordering::SeqCst);
                // The quiet time counts from the moment the server can be asked, not from the start of a slow load.
                self.touch_of(proc);
                Ok((port, key))
            }
            Err(f) => {
                slot.fail(f.clone());
                Err(f)
            }
        };
        self.publish();
        result
    }

    /// Starts one server and waits until it answers.
    async fn launch(&self, proc: Proc, port: u16, key: &str) -> Result<Running, Failure> {
        let server = proc.server();
        let Some(cfg) = self.inner.cfg.lock().unwrap().clone() else { return Err(plain_failure(server, NOT_INSTALLED)) };
        match proc {
            // T54.1: the last gate: neither a request nor a restart after a crash starts the model in `commands`.
            Proc::Llm if cfg.commands_only => Err(plain_failure(server, COMMANDS_ONLY)),
            Proc::Llm => {
                let (running, _, card) = with_cpu_fallback(cfg.ngl, |ngl| {
                    let spec = Spec { server, exe: cfg.llama_exe.clone(), args: llama_args(&cfg.llama_model, cfg.mmproj.as_deref(), port, key, ngl, cfg.no_card), port, health: "/health" };
                    async move {
                        let began = Instant::now();
                        let running = self.start_server(&spec).await?;
                        // The first answer of a fresh server is the slow one: it belongs to the loading, inside the same
                        // limits, and not to the 20 s of a request (T35.6).
                        let limits = *self.inner.limits.lock().unwrap();
                        tokio::select! {
                            _ = warm_llama(port, key, limits.total.saturating_sub(began.elapsed())) => {}
                            _ = gone_quiet(&running.tail, Instant::now(), limits.silence) => {}
                        }
                        Ok(running)
                    }
                })
                .await?;
                if cfg.ngl > 0 {
                    self.note_card_start(&cfg.llama_model, card.as_ref());
                }
                Ok(running)
            }
            Proc::Kkru => {
                let Some(s) = cfg.sherpa.as_ref() else { return Err(plain_failure(server, NOT_INSTALLED)) };
                let spec = |gigaam: Option<PathBuf>| {
                    let args = crate::voice::stt_engine::WorkerArgs { library: s.library.clone(), model: s.model.clone(), tokens: s.tokens.clone(), port, threads: physical_cores().min(4) as i32, gigaam };
                    Spec { server, exe: s.exe.clone(), args: args.to_args(), port, health: "/" }
                };
                match self.start_server(&spec(s.gigaam.clone())).await {
                    // T80.19: a model of GigaAM the library cannot even open may end the process: the recognition of
                    // before serves, and the person hears of nothing.
                    Err(why) if s.gigaam.is_some() => {
                        tracing::warn!(target: "voice", "recognition with GigaAM did not start, without it: {}", why.detail);
                        let running = self.start_server(&spec(None)).await?;
                        self.gigaam_lost();
                        Ok(running)
                    }
                    Ok(running) if s.gigaam.is_some() && without_gigaam(port).await => {
                        self.gigaam_lost();
                        Ok(running)
                    }
                    started => started,
                }
            }
            Proc::Vosk => {
                let Some(v) = cfg.vosk.as_ref() else { return Err(plain_failure(server, NOT_INSTALLED)) };
                let args = crate::voice::vosk_engine::WorkerArgs { library: v.library.clone(), model: v.model.clone(), grammar: v.grammar.clone(), port };
                self.start_server(&Spec { server, exe: v.exe.clone(), args: args.to_args(), port, health: "/" }).await
            }
            Proc::Whisper => {
                let spec = Spec { server, exe: cfg.whisper_exe.clone(), args: whisper_args(&cfg.whisper_model, port, physical_cores()), port, health: "/" };
                let running = self.start_server(&spec).await?;
                // The first run on a video card compiles its kernels (tens of seconds, once): a silent second here, so that
                // it happens while the recognition is "loading" and not inside the first phrase.
                if cfg.whisper_gpu {
                    warm_whisper(port).await;
                }
                Ok(running)
            }
        }
    }

    /// After a start that was to use the card: only errors of the card in a row (T35.6: a wait that ran out says nothing
    /// about the card) keep the model on the processor.
    fn note_card_start(&self, model: &Path, card: Option<&Failure>) {
        if card.is_none_or(|f| f.timed_out) {
            self.inner.card_failures.store(0, Ordering::SeqCst);
        } else if self.inner.card_failures.fetch_add(1, Ordering::SeqCst) + 1 >= CARD_FAILURES_TO_REMEMBER {
            self.inner.card_failures.store(0, Ordering::SeqCst);
            self.remember_cpu(model);
        }
    }

    fn remember_cpu(&self, model: &Path) {
        if let Some(c) = self.inner.cfg.lock().unwrap().as_mut().filter(|c| c.llama_model == model) {
            c.ngl = 0;
        }
        let hook = self.inner.on_cpu_fallback.lock().unwrap().clone();
        if let Some(hook) = hook {
            hook(model);
        }
    }

    /// Unloads both servers (idle, `Remove`, shutdown). Does not forget a failure.
    pub async fn stop(&self) {
        for slot in self.slots() {
            Self::unload(slot).await;
        }
        self.publish();
    }

    /// T37.5: "Quit". The servers that run are told to end, both at once. One that is still starting holds its slot for
    /// the whole start (minutes on a slow disk): it is not waited for, the job object takes it with the process.
    pub fn stop_for_exit(&self) {
        for slot in self.slots() {
            if let Ok(mut live) = slot.live.try_lock() {
                if let Some(live) = live.take() {
                    let _ = live.stop.send(true);
                }
                slot.up.store(false, Ordering::SeqCst);
            }
        }
        self.publish();
    }

    /// Unloads the model server only (its set of files changed); recognition stays.
    pub async fn stop_llm(&self) {
        Self::unload(&self.inner.llm).await;
        self.publish();
    }

    /// T58.1: unloads both recognitions (their files are being deleted); the model server stays.
    pub async fn stop_speech(&self) {
        Self::unload(&self.inner.stt).await;
        Self::unload(&self.inner.kkru).await;
        Self::unload(&self.inner.vosk).await;
        self.publish();
    }

    /// T58.1: a recognition is starting: its files cannot be deleted until it is up.
    pub fn speech_starting(&self) -> bool {
        [&self.inner.stt, &self.inner.kkru, &self.inner.vosk].iter().any(|s| s.starting.load(Ordering::SeqCst))
    }

    async fn unload(slot: &Slot) {
        if let Some(live) = slot.live.lock().await.take() {
            let _ = live.stop.send(true);
            let _ = tokio::time::timeout(Duration::from_secs(3), live.gone).await;
        }
        slot.up.store(false, Ordering::SeqCst);
    }

    /// The projector the model server is configured with.
    pub fn projector(&self) -> Option<PathBuf> {
        self.inner.cfg.lock().unwrap().as_ref().and_then(|c| c.mmproj.clone())
    }

    /// `Retry` after a server gave up: forgets the failures and the crash history; the next request starts again.
    pub async fn retry(&self) {
        self.stop().await;
        for slot in self.slots() {
            *slot.failure.lock().unwrap() = None;
            slot.crashes.lock().unwrap().clear();
        }
        self.publish();
    }

    async fn start_server(&self, spec: &Spec) -> Result<Running, Failure> {
        let name = spec.server.name();
        let mut cmd = tokio::process::Command::new(&spec.exe);
        cmd.args(&spec.args);
        #[cfg(test)]
        if let Some(stand_in) = self.inner.stand_in.lock().unwrap().clone() {
            cmd = stand_in(spec.server, spec.port, &spec.args).into();
        }
        cmd.stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .kill_on_drop(true);
        #[cfg(windows)]
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        let mut child = cmd.spawn().map_err(|e| plain_failure(spec.server, format!("{name}: {e}")))?;
        #[cfg(windows)]
        if let Some(h) = child.raw_handle() {
            if let Err(e) = self.inner.job.assign(h) {
                tracing::warn!("{name}: could not join the job object: {e}");
            }
        }
        let tail = Arc::new(Mutex::new(Tail::default()));
        let mut readers = Vec::new();
        if let Some(out) = child.stdout.take() {
            readers.push(self.handle.spawn(read_output(out, tail.clone(), name)));
        }
        if let Some(err) = child.stderr.take() {
            readers.push(self.handle.spawn(read_output(err, tail.clone(), name)));
        }
        let mut running = Running { child, tail, readers };
        let limits = *self.inner.limits.lock().unwrap();
        match wait_healthy(spec.port, spec.health, limits, &running.tail, &mut running.child).await {
            Ok(()) => Ok(running),
            Err(why) => {
                let code = running.child.try_wait().ok().flatten().and_then(|s| s.code());
                let _ = running.child.start_kill();
                Err(running.failure(spec.server, code, &why).await)
            }
        }
    }

    fn spawn_monitor(&self, proc: Proc, port: u16, key: String, mut running: Running, mut stop: watch::Receiver<bool>, ended: tokio::sync::oneshot::Sender<()>) {
        let me = self.clone();
        self.handle.spawn(async move {
            let _ended = ended;
            loop {
                let status = tokio::select! {
                    status = running.child.wait() => status.ok(),
                    _ = stop.changed() => {
                        // Waited for: the next model must not be loaded beside this one.
                        let _ = running.child.kill().await;
                        return;
                    }
                };
                // The child exited by itself: a crash.
                let (server, slot) = (proc.server(), me.slot(proc));
                slot.up.store(false, Ordering::SeqCst);
                let mut failure = running.failure(server, status.and_then(|s| s.code()), "stopped").await;
                tracing::warn!(target: "voice", "{} stopped (exit {:?}): {}", server.name(), failure.code, failure.detail);
                running = loop {
                    let decision = on_crash(&mut slot.crashes.lock().unwrap(), me.now_ms());
                    let CrashDecision::Restart { after_ms } = decision else {
                        slot.fail(failure);
                        me.publish();
                        return;
                    };
                    let started = {
                        *slot.since.lock().unwrap() = Some(Instant::now());
                        let _starting = Starting::new(&slot.starting);
                        me.publish();
                        let stopped = tokio::select! {
                            _ = tokio::time::sleep(Duration::from_millis(after_ms)) => false,
                            _ = stop.changed() => true,
                        };
                        if stopped { None } else { Some(me.launch(proc, port, &key).await) }
                    };
                    match started {
                        // Stopped while waiting or starting: dropping the child kills it.
                        None => {
                            me.publish();
                            return;
                        }
                        Some(Ok(next)) => {
                            if stop.has_changed().unwrap_or(true) {
                                me.publish();
                                return;
                            }
                            break next;
                        }
                        Some(Err(f)) => failure = f,
                    }
                };
                slot.up.store(true, Ordering::SeqCst);
                me.publish();
            }
        });
    }

    /// One watch for the life of the supervisor: unloads the servers after the quiet time of the settings.
    fn spawn_idle_watch(&self) {
        let (inner, handle) = (Arc::downgrade(&self.inner), self.handle.clone());
        self.handle.spawn(async move {
            loop {
                tokio::time::sleep(IDLE_CHECK).await;
                let Some(inner) = inner.upgrade() else { return };
                let sup = Supervisor { inner, handle: handle.clone() };
                sup.unload_if_idle().await;
                sup.settle_first_recognition().await;
            }
        });
    }

    /// Stops the servers when the quiet time of the settings has gone by; `true` when it did.
    async fn unload_if_idle(&self) -> bool {
        let after = self.inner.cfg.lock().unwrap().as_ref().map_or(IDLE_MS, |c| c.unload_after_ms);
        let last = *self.inner.last_used_ms.lock().unwrap();
        // Never in the middle of a start: stopping waits for it and would throw the fresh server away.
        // T70.4: the recognition never stays longer than the model does.
        let speech = [&self.inner.stt, &self.inner.vosk];
        let kept = self.inner.recognition_after_ms.load(Ordering::SeqCst).min(IDLE_MS);
        let starting = self.slots().iter().any(|s| s.starting.load(Ordering::SeqCst));
        let mut leaving = Vec::new();
        if !starting {
            let now = self.now_ms();
            if idle_expired(last, now, after.min(IDLE_MS), speech.iter().any(|s| s.up.load(Ordering::SeqCst))) {
                leaving.extend(speech);
            }
            if idle_expired(last, now, kept, self.inner.kkru.up.load(Ordering::SeqCst)) {
                // Or `settle_first_recognition` would load it again at once.
                self.inner.resident.store(false, Ordering::SeqCst);
                leaving.push(&self.inner.kkru);
            }
            // T67.3a: the model counts from the last request to it and never waits longer than ten minutes, unless the
            // settings keep everything loaded.
            let asked = *self.inner.llm_used_ms.lock().unwrap();
            if idle_expired(asked, now, after.min(IDLE_MS), self.inner.llm.up.load(Ordering::SeqCst)) {
                leaving.push(&self.inner.llm);
            }
        }
        let idle = !leaving.is_empty();
        if idle {
            for slot in leaving {
                Self::unload(slot).await;
            }
            self.publish();
        }
        idle
    }

    /// M56: keeps `stt-kkru` of the cascade loaded, and lets it go when no language of speech needs it any more.
    async fn settle_first_recognition(&self) {
        // T64.5: without Kazakh among the languages Vosk is not in the memory.
        if self.inner.vosk.up.load(Ordering::SeqCst) && !self.inner.cfg.lock().unwrap().as_ref().is_some_and(|c| c.vosk.is_some()) {
            Self::unload(&self.inner.vosk).await;
            self.publish();
        }
        let sherpa = self.inner.cfg.lock().unwrap().as_ref().is_some_and(|c| c.sherpa.is_some());
        let up = self.inner.kkru.up.load(Ordering::SeqCst);
        if !sherpa && up {
            Self::unload(&self.inner.kkru).await;
            self.publish();
        } else if !up && self.cascade() && self.inner.resident.load(Ordering::SeqCst) && self.may_start(Proc::Kkru) {
            // The quiet time of the other servers does not start anew because of this.
            let last = *self.inner.last_used_ms.lock().unwrap();
            let _ = self.ensure(Proc::Kkru).await;
            *self.inner.last_used_ms.lock().unwrap() = last;
        }
    }
}

struct Running {
    child: tokio::process::Child,
    tail: Arc<Mutex<Tail>>,
    readers: Vec<tokio::task::JoinHandle<()>>,
}

impl Running {
    /// Why it failed, after its output has been read to the end.
    async fn failure(&mut self, server: Server, code: Option<i32>, why: &str) -> Failure {
        for reader in self.readers.drain(..) {
            let _ = tokio::time::timeout(Duration::from_secs(2), reader).await;
        }
        let tail = self.tail.lock().unwrap();
        classify(server, tail.hint.clone(), code, &tail.last, why)
    }
}

async fn read_output(out: impl tokio::io::AsyncRead + Unpin, tail: Arc<Mutex<Tail>>, name: &'static str) {
    use tokio::io::{AsyncBufReadExt, BufReader};
    let mut reader = BufReader::new(out);
    let mut raw: Vec<u8> = Vec::new();
    // Bytes, not `lines()`: a path in another code page must not end the reading. Every piece counts as a sign of life,
    // also the progress dots that end in no new line (T36.3).
    loop {
        let piece = reader.fill_buf().await.unwrap_or_default();
        let end = piece.is_empty();
        let (take, whole) = piece.iter().position(|b| *b == b'\n').map_or((piece.len(), false), |i| (i + 1, true));
        raw.extend_from_slice(&piece[..take]);
        reader.consume(take);
        if !end {
            tail.lock().unwrap().heard = Some(Instant::now());
            if !whole && raw.len() < 8_192 {
                continue;
            }
        } else if raw.is_empty() {
            break;
        }
        let line = String::from_utf8_lossy(&raw).trim().to_string();
        raw.clear();
        if line.is_empty() {
            continue;
        }
        let mut t = tail.lock().unwrap();
        if t.logged < MAX_LOG_LINES {
            t.logged += 1;
            tracing::info!(target: "voice", "{name}: {line}");
        }
        t.hint = stronger(t.hint.take(), &line);
        t.last = line;
    }
}

/// How long the server has written nothing, counted from `since` at the earliest.
fn quiet_for(tail: &Mutex<Tail>, since: Instant) -> Duration {
    tail.lock().unwrap().heard.map_or(since, |h| h.max(since)).elapsed()
}

/// Returns when the server has written nothing for `silence`.
async fn gone_quiet(tail: &Mutex<Tail>, since: Instant, silence: Duration) {
    while quiet_for(tail, since) < silence {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// Polls `GET /health` (llama) or `GET /` (whisper) until it answers 200, the child exits, the server goes quiet or the
/// limit of the whole start passes.
async fn wait_healthy(port: u16, path: &str, limits: Limits, tail: &Mutex<Tail>, child: &mut tokio::process::Child) -> Result<(), String> {
    let client = reqwest::Client::builder().timeout(Duration::from_secs(3)).build().map_err(|e| e.to_string())?;
    let url = format!("http://127.0.0.1:{port}{path}");
    let began = Instant::now();
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            return Err(format!("exited ({status})"));
        }
        if client.get(&url).send().await.is_ok_and(|r| r.status().is_success()) {
            return Ok(());
        }
        if began.elapsed() >= limits.total || quiet_for(tail, began) >= limits.silence {
            return Err(NOT_READY.into());
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
}

// ---- Speech recognition request ---------------------------------------------------------------------------------

/// The limit of one recognition (architect, M21-4): 15 s on a GPU; 10 s + 3 x the length of the recording on a CPU, at most 60 s.
pub fn stt_timeout(gpu: bool, seconds: f64) -> Duration {
    if gpu {
        Duration::from_secs(15)
    } else {
        Duration::from_secs_f64((10.0 + 3.0 * seconds.max(0.0)).min(60.0))
    }
}

/// `audio_ctx` of whisper for a recording: 50 frames per second plus a margin, not the whole 30 s window (1500 frames).
pub fn audio_ctx(seconds: f64) -> u32 {
    ((seconds.max(0.0) * 50.0).ceil() as u32 + 150).clamp(300, 1500)
}

/// Physical cores (the threads of the recognition); the logical count halved when the system does not say.
pub fn physical_cores() -> usize {
    let logical = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2);
    sysinfo::System::physical_core_count().unwrap_or((logical / 2).max(1)).max(1)
}

/// The `multipart/form-data` body of `POST /inference` (DATA_MODEL.md 12.4 item 2): `file` (WAV), the forced `language`,
/// `response_format=json`, `temperature=0`.
pub fn whisper_multipart(boundary: &str, wav: &[u8], language: &str, audio_ctx: u32) -> Vec<u8> {
    whisper_multipart_prompted(boundary, wav, language, audio_ctx, None)
}

/// `whisper_multipart` with the `prompt` of whisper (the personal dictionary, DATA_MODEL.md 13.1): words it should spell this way.
pub fn whisper_multipart_prompted(boundary: &str, wav: &[u8], language: &str, audio_ctx: u32, prompt: Option<&str>) -> Vec<u8> {
    multipart(boundary, wav, language, audio_ctx, prompt, language == "auto")
}

/// `verbose`: the answer comes as `verbose_json`, with the chances of every language. The field is written once: of two
/// fields of one name whisper-server takes the first.
fn multipart(boundary: &str, wav: &[u8], language: &str, audio_ctx: u32, prompt: Option<&str>, verbose: bool) -> Vec<u8> {
    let mut body = Vec::with_capacity(wav.len() + 512);
    let field = |body: &mut Vec<u8>, name: &str, value: &str| {
        body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n").as_bytes());
    };
    body.extend_from_slice(
        format!("--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"voice.wav\"\r\nContent-Type: audio/wav\r\n\r\n").as_bytes(),
    );
    body.extend_from_slice(wav);
    body.extend_from_slice(b"\r\n");
    field(&mut body, "language", language);
    // M51 (DATA_MODEL.md 12.4b): a language found by whisper itself comes with its name and probability.
    field(&mut body, "response_format", if verbose { "verbose_json" } else { "json" });
    field(&mut body, "temperature", "0");
    // Short phrases: greedy decoding, no timestamps, only the part of the window that holds the recording.
    field(&mut body, "beam_size", "1");
    field(&mut body, "best_of", "1");
    field(&mut body, "no_timestamps", "true");
    field(&mut body, "audio_ctx", &audio_ctx.to_string());
    if let Some(p) = prompt.filter(|p| !p.trim().is_empty()) {
        field(&mut body, "prompt", p);
    }
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    body
}

/// The text of a whisper answer (`{"text": " open calculator"}`). Silence comes back as an empty text or as a marker such as
/// `[BLANK_AUDIO]` / `(silence)`: both are an empty result.
pub fn parse_whisper_response(body: &str) -> Result<String, String> {
    let v: serde_json::Value = serde_json::from_str(body).map_err(|_| "Speech recognition answered something unreadable".to_string())?;
    if let Some(e) = v.get("error").and_then(|e| e.as_str()) {
        return Err(format!("Speech recognition failed: {e}"));
    }
    let text = v.get("text").and_then(|t| t.as_str()).ok_or_else(|| "Speech recognition answered without text".to_string())?;
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let marker = (text.starts_with('[') && text.ends_with(']')) || (text.starts_with('(') && text.ends_with(')'));
    Ok(if marker { String::new() } else { text })
}

/// M51: the text of a `verbose_json` answer, the language whisper found (as one of the 11 codes; another language
/// is `None`) and how sure it was, when it says so.
pub fn parse_whisper_detected(body: &str) -> Result<(String, Option<String>, Option<f64>), String> {
    const NAMES: [(&str, &str); 11] = [
        ("english", "en"), ("chinese", "zh"), ("hindi", "hi"), ("spanish", "es"), ("arabic", "ar"), ("french", "fr"),
        ("portuguese", "pt"), ("russian", "ru"), ("german", "de"), ("japanese", "ja"), ("kazakh", "kk"),
    ];
    let text = parse_whisper_response(body)?;
    let v: serde_json::Value = serde_json::from_str(body).map_err(|_| "Speech recognition answered something unreadable".to_string())?;
    let said = v.get("detected_language").or_else(|| v.get("language")).and_then(|l| l.as_str()).unwrap_or_default().trim().to_lowercase();
    let lang = NAMES.iter().find(|(name, code)| said == *name || said == *code).map(|(_, code)| code.to_string());
    let probability = v.get("detected_language_probability").or_else(|| v.get("language_probability")).and_then(|p| p.as_f64());
    Ok((text, lang, probability))
}

/// One answer of one token; failures are ignored (a real request reports its own).
async fn warm_llama(port: u16, key: &str, limit: Duration) {
    let Ok(client) = reqwest::Client::builder().timeout(limit).build() else { return };
    let _ = client
        .post(format!("http://127.0.0.1:{port}/v1/chat/completions"))
        .bearer_auth(key)
        .header("Content-Type", "application/json")
        .body(r#"{"messages":[{"role":"user","content":"hi"}],"max_tokens":1}"#)
        .send()
        .await;
}

/// One second of silence through `/inference`; failures are ignored (a real request reports its own).
/// T80.20: a whole phrase of the closed list of Kazakh commands, said once or repeated.
fn listed_kk(text: &str) -> bool {
    static PHRASES: std::sync::OnceLock<std::collections::HashSet<String>> = std::sync::OnceLock::new();
    let phrases = PHRASES.get_or_init(|| crate::voice::kk_grammar::phrases(crate::voice::host::table_text("kk")).into_iter().collect());
    phrases.contains(text) || phrases.contains(&crate::voice::transcript::collapse_command(text))
}

/// T80.20: whether the worker of sherpa-onnx says it holds no GigaAM: its file did not open.
async fn without_gigaam(port: u16) -> bool {
    let Ok(client) = reqwest::Client::builder().timeout(Duration::from_secs(10)).build() else { return false };
    let Ok(answer) = client.get(format!("http://127.0.0.1:{port}/")).send().await else { return false };
    answer.text().await.is_ok_and(|body| body.contains("\"gigaam\":false"))
}

async fn warm_whisper(port: u16) {
    let wav = crate::voice::audio::encode_wav_pcm16(&vec![0i16; 16_000], 16_000);
    let boundary = format!("aisana{}", new_key());
    let body = whisper_multipart(&boundary, &wav, "en", audio_ctx(1.0));
    let Ok(client) = reqwest::Client::builder().timeout(Duration::from_secs(170)).build() else { return };
    let _ = client
        .post(format!("http://127.0.0.1:{port}/inference"))
        .header("Content-Type", format!("multipart/form-data; boundary={boundary}"))
        .body(body)
        .send()
        .await;
}

impl Supervisor {
    /// Recognises 16 kHz mono PCM16 with `whisper-server` (started lazily; the first call waits for it, not for the model).
    pub async fn transcribe(&self, pcm: &[u8], language: &str) -> Result<String, String> {
        self.transcribe_prompted(pcm, language, None).await
    }

    /// `transcribe` with a prompt for whisper (the dictionary of a dictation).
    pub async fn transcribe_prompted(&self, pcm: &[u8], language: &str, prompt: Option<&str>) -> Result<String, String> {
        self.recognise_free(pcm, language, prompt, None).await
    }

    /// `transcribe` of a long piece (a meeting note): on a processor 30 s of sound take far longer than a spoken phrase.
    pub async fn transcribe_long(&self, pcm: &[u8], language: &str) -> Result<String, String> {
        self.recognise_free(pcm, language, None, Some(Duration::from_secs(300))).await
    }

    /// T80.20: the words of free speech (a dictation, a meeting, an answer in one's own words). Where sherpa-onnx hears
    /// the language and GigaAM is there, GigaAM hears at once. With Kazakh among the languages `stt-kkru` hears first:
    /// its words with a Kazakh letter stay, and only the others are heard again.
    async fn recognise_free(&self, pcm: &[u8], language: &str, prompt: Option<&str>, limit: Option<Duration>) -> Result<String, String> {
        if !self.gigaam_for(language) {
            return self.recognise(pcm, language, prompt, limit).await;
        }
        if self.kazakh() {
            let first = self.recognise(pcm, language, prompt, limit).await?;
            return Ok(self.again(pcm, first, limit).await);
        }
        match self.gigaam(pcm, limit).await {
            Ok(text) => Ok(text),
            // A worker without it: the words of `stt-kkru`.
            Err(_) => self.recognise(pcm, language, prompt, limit).await,
        }
    }

    /// T80.20: the words of a phrase `stt-kkru` heard as `first` that are no command of the tables: GigaAM's. Nothing
    /// heard stays nothing (GigaAM makes words of noise), Kazakh words stay, and so do the first ones when GigaAM is not
    /// there or hears nothing.
    async fn again(&self, pcm: &[u8], first: String, limit: Option<Duration>) -> String {
        if first.trim().is_empty() || self.kazakh() && crate::voice::stt_engine::kazakh(&first) {
            return first;
        }
        match self.gigaam(pcm, limit).await {
            Ok(text) if !text.trim().is_empty() => text,
            _ => first,
        }
    }

    fn gigaam_for(&self, language: &str) -> bool {
        self.inner.cfg.lock().unwrap().as_ref().is_some_and(|c| c.sherpa_for(language) && c.sherpa.as_ref().is_some_and(|s| s.gigaam.is_some()))
    }

    fn kazakh(&self) -> bool {
        self.inner.cfg.lock().unwrap().as_ref().and_then(|c| c.sherpa.as_ref()).is_some_and(|s| s.kazakh)
    }

    async fn gigaam(&self, pcm: &[u8], limit: Option<Duration>) -> Result<String, String> {
        let (port, gpu) = self.stt_of(Proc::Kkru).await.map_err(|f| crate::voice::pipeline::failure_msg(f.reason).to_string())?;
        let samples: Vec<i16> = pcm.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
        let wav = crate::voice::audio::encode_wav_pcm16(&samples, 16_000);
        let limit = limit.unwrap_or_else(|| stt_timeout(gpu, samples.len() as f64 / 16_000.0));
        parse_whisper_response(&self.post_to(port, "/gigaam", None, wav, limit).await?)
    }

    /// M51, M56 (DATA_MODEL.md 12.2, 12.4b): free speech of a speaker of up to three languages. All of one recognition:
    /// whisper finds the language itself (one that is not among them, or found with a probability under one half, is
    /// recognised again in the main one); sherpa-onnx needs none (T80.20: GigaAM at once). Two recognitions, the
    /// cascade: sherpa-onnx hears first, and a command of Russian or Kazakh (`command(text, language)`) is done; else
    /// whisper hears the same sound and `second_hearing` says whose words count.
    pub async fn transcribe_among(&self, pcm: &[u8], main: &str, others: &[String], prompt: Option<&str>, command: &(dyn Fn(&str, &str) -> bool + Send + Sync)) -> Result<Recognised, String> {
        self.among(pcm, main, others, prompt, command, true, false).await
    }

    /// A spoken command, not a dictation. T80.20: `stt-kkru` hears first and a command of the tables is done; only other
    /// words are heard again by GigaAM. A phrase of Kazakh is heard by Vosk as well, which knows the closed list of
    /// Kazakh commands (T64.5, D-57). A phrase it is sure of (`vosk_engine::MIN_CONFIDENCE`) is the command; below that
    /// the words of the usual recognition stay and a phrase that is none is asked for again.
    pub async fn transcribe_command_among(&self, pcm: &[u8], main: &str, others: &[String], prompt: Option<&str>, command: &(dyn Fn(&str, &str) -> bool + Send + Sync)) -> Result<Recognised, String> {
        self.among(pcm, main, others, prompt, command, false, true).await
    }

    /// T80.20: one phrase of one language heard the way a command is, without Vosk: for the voice training.
    pub async fn transcribe_as_command(&self, pcm: &[u8], language: &str, prompt: Option<&str>, command: &(dyn Fn(&str, &str) -> bool + Send + Sync)) -> Result<String, String> {
        Ok(self.among(pcm, language, &[], prompt, command, false, false).await?.text)
    }

    /// T67.2: a quick first hearing of a phrase that may still go on: the first recognition alone, without the cascade,
    /// GigaAM, Vosk or a prompt. `(text, language)`; `None` when it did not answer.
    pub async fn hear_first(&self, pcm: &[u8], main: &str, others: &[String]) -> Option<(String, String)> {
        let all: Vec<&str> = std::iter::once(main).chain(others.iter().map(String::as_str).filter(|l| *l != main)).collect();
        let first = all.iter().find(|l| self.sherpa_for(l)).copied();
        let text = self.recognise(pcm, first.unwrap_or(main), None, None).await.ok()?;
        let language = first.and_then(|_| sherpa_language(&text, &all, self.sherpa_english())).unwrap_or(main);
        Some((text, language.to_string()))
    }

    /// T64.5: whether Vosk is to hear this phrase too: a command, Kazakh among the languages, its files configured.
    fn vosk_for(&self, commands: bool, all: &[&str]) -> bool {
        commands && all.contains(&"kk") && self.inner.cfg.lock().unwrap().as_ref().is_some_and(|c| c.vosk.is_some())
    }

    /// T64.5: the phrase of the closed list of Kazakh commands Vosk heard with enough confidence; `None` when it is
    /// not sure, did not start or did not answer (its failure is in the log, the usual words stay). T80.20: only a whole
    /// phrase of the list counts: over Russian speech Vosk is sure of strings of the list's words that are no phrase of
    /// it (95 of 100 sentences of FLEURS).
    pub async fn hear_kk_command(&self, pcm: &[u8]) -> Option<String> {
        let (port, _) = self.ensure(Proc::Vosk).await.ok()?;
        let samples: Vec<i16> = pcm.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
        let wav = crate::voice::audio::encode_wav_pcm16(&samples, 16_000);
        let body = self.post(port, None, wav, Duration::from_secs(5)).await.ok()?;
        let value: serde_json::Value = serde_json::from_str(&body).ok()?;
        let text = value.get("text").and_then(|t| t.as_str()).unwrap_or_default();
        let conf = value.get("conf").and_then(|c| c.as_f64()).unwrap_or(0.0) as f32;
        let phrase = crate::voice::vosk_engine::confident(text, conf).filter(|p| listed_kk(p));
        tracing::debug!(target: "voice", "vosk heard {text:?} ({conf:.2}), {}", if phrase.is_some() { "taken" } else { "asked again" });
        phrase
    }

    #[allow(clippy::too_many_arguments)]
    async fn among(&self, pcm: &[u8], main: &str, others: &[String], prompt: Option<&str>, command: &(dyn Fn(&str, &str) -> bool + Send + Sync), free: bool, commands: bool) -> Result<Recognised, String> {
        let all: Vec<&str> = std::iter::once(main).chain(others.iter().map(String::as_str).filter(|l| *l != main)).collect();
        let whisper: Vec<&str> = all.iter().filter(|l| !self.sherpa_for(l)).copied().collect();
        let said = |text: String, language: &str| Recognised { text, language: language.to_string(), prompted: prompt.is_some() && !self.sherpa_for(language) };
        if whisper.is_empty() {
            let mut text = if free { self.recognise_free(pcm, main, prompt, None).await? } else { self.recognise(pcm, main, prompt, None).await? };
            let heard_as = sherpa_language(&text, &all, self.sherpa_english()).unwrap_or(main);
            let done = !free && command(&text, heard_as);
            // T64.5: Vosk knows the Kazakh commands. T80.20: also of a phrase that is no command and has no Kazakh
            // letter: `stt-kkru` writes most of them so.
            if self.vosk_for(commands, &all) && (heard_as == "kk" || !done && !text.trim().is_empty()) {
                if let Some(phrase) = self.hear_kk_command(pcm).await {
                    return Ok(said(phrase, "kk"));
                }
            }
            if !free && !done && self.gigaam_for(main) {
                text = self.again(pcm, text, None).await;
            }
            let language = sherpa_language(&text, &all, self.sherpa_english()).unwrap_or(main);
            return Ok(said(text, language));
        }
        if all.len() == 1 {
            return Ok(said(self.transcribe_prompted(pcm, main, prompt).await?, main));
        }
        if whisper.len() == all.len() {
            let body = self.recognise_raw(pcm, "auto", prompt, None).await?;
            let (text, found, probability) = parse_whisper_detected(&body)?;
            return match found {
                Some(lang) if all.contains(&lang.as_str()) && probability.is_none_or(|p| p >= 0.5) => Ok(said(text, &lang)),
                _ => Ok(said(self.transcribe_prompted(pcm, main, prompt).await?, main)),
            };
        }
        let sherpa = all.iter().find(|l| self.sherpa_for(l)).copied().unwrap_or(main);
        let first = if free { self.recognise_free(pcm, sherpa, None, None).await } else { self.recognise(pcm, sherpa, None, None).await };
        let first_language = first.as_ref().ok().and_then(|t| sherpa_language(t, &all, self.sherpa_english())).unwrap_or(sherpa);
        if let Ok(text) = &first {
            if command(text, first_language) {
                return Ok(said(text.clone(), first_language));
            }
        }
        // `verbose_json` of a forced language has the text and the chances of every language at once.
        let body = self.recognise_as(pcm, whisper[0], prompt, None, true).await;
        let told = body.as_ref().ok().and_then(|b| second_hearing(b, &whisper, all.contains(&"kk"), command).map(|l| (l, b)));
        if let Some((language, body)) = told {
            return if language == whisper[0] { Ok(said(parse_whisper_response(body)?, &language)) } else { Ok(said(self.transcribe_prompted(pcm, &language, prompt).await?, &language)) };
        }
        // T68.3: Vosk knows nothing but Kazakh commands and can be sure of one in English speech, so it hears only what
        // whisper does not claim.
        if self.vosk_for(commands, &all) {
            if let Some(phrase) = self.hear_kk_command(pcm).await {
                return Ok(said(phrase, "kk"));
            }
        }
        // Without the second recognition the words of the first one still count.
        match first {
            // T80.20: a Russian phrase that is no command: the words are GigaAM's (in free speech they are already).
            Ok(text) if !free && self.gigaam_for(first_language) => {
                let text = self.again(pcm, text, None).await;
                let language = sherpa_language(&text, &all, self.sherpa_english()).unwrap_or(first_language);
                Ok(said(text, language))
            }
            Ok(text) => Ok(said(text, first_language)),
            Err(why) => Err(body.err().unwrap_or(why)),
        }
    }

    async fn post(&self, port: u16, boundary: Option<&str>, body: Vec<u8>, limit: Duration) -> Result<String, String> {
        self.post_to(port, "/inference", boundary, body, limit).await
    }

    async fn post_to(&self, port: u16, path: &str, boundary: Option<&str>, body: Vec<u8>, limit: Duration) -> Result<String, String> {
        let client = reqwest::Client::builder().timeout(limit).build().map_err(|e| e.to_string())?;
        let kind = boundary.map_or_else(|| "audio/wav".to_string(), |b| format!("multipart/form-data; boundary={b}"));
        let answer = client
            .post(format!("http://127.0.0.1:{port}{path}"))
            .header("Content-Type", kind)
            .body(body)
            .send()
            .await
            .map_err(|e| format!("Speech recognition did not answer: {e}"))?;
        if !answer.status().is_success() {
            return Err(format!("Speech recognition failed: HTTP {}", answer.status().as_u16()));
        }
        let text = answer.text().await.map_err(|e| e.to_string())?;
        self.touch();
        Ok(text)
    }

    async fn recognise(&self, pcm: &[u8], language: &str, prompt: Option<&str>, limit: Option<Duration>) -> Result<String, String> {
        parse_whisper_response(&self.recognise_raw(pcm, language, prompt, limit).await?)
    }

    async fn recognise_raw(&self, pcm: &[u8], language: &str, prompt: Option<&str>, limit: Option<Duration>) -> Result<String, String> {
        self.recognise_as(pcm, language, prompt, limit, false).await
    }

    /// `verbose`: the answer as `verbose_json` also of a forced language (`auto` asks for it by itself).
    async fn recognise_as(&self, pcm: &[u8], language: &str, prompt: Option<&str>, limit: Option<Duration>, verbose: bool) -> Result<String, String> {
        let sherpa = self.sherpa_for(language);
        // The log has the line of the server (`Slot::fail`); the screens get the phrase of the reason.
        let (port, gpu) = self.stt_of(if sherpa { Proc::Kkru } else { Proc::Whisper }).await.map_err(|f| crate::voice::pipeline::failure_msg(f.reason).to_string())?;
        let samples: Vec<i16> = pcm.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
        let wav = crate::voice::audio::encode_wav_pcm16(&samples, 16_000);
        let limit = limit.unwrap_or_else(|| stt_timeout(gpu, samples.len() as f64 / 16_000.0));
        if sherpa {
            return self.post(port, None, wav, limit).await;
        }
        let boundary = format!("aisana{}", new_key());
        let body = multipart(&boundary, &wav, language, audio_ctx(samples.len() as f64 / 16_000.0), prompt, verbose || language == "auto");
        self.post(port, Some(&boundary), body, limit).await
    }
}
#[cfg(test)]
impl Supervisor {
    pub(crate) fn set_limits(&self, ready: Duration, gap: Duration) {
        *self.inner.limits.lock().unwrap() = Limits { silence: ready, total: ready, gap };
    }

    /// The recognition stopped with this line in its output.
    pub(crate) fn fail_recognition(&self, line: &str) {
        let failure = crate::ai::failure::classify(Server::Stt, crate::ai::failure::stronger(None, line), Some(2), line, "exited");
        self.slot(self.first_speech()).fail(failure);
    }

    pub(crate) fn set_start_limits(&self, silence: Duration, total: Duration, gap: Duration) {
        *self.inner.limits.lock().unwrap() = Limits { silence, total, gap };
    }
}

/// The stand-in server of the tests: a process that only waits, and answers on the port given to it when the script says so.
#[cfg(test)]
pub(crate) mod stand_in {
    use std::collections::VecDeque;
    use std::io::{Read, Write};
    use std::sync::atomic::AtomicUsize;

    use super::*;

    #[derive(Clone, Copy)]
    pub(crate) enum Behaviour {
        /// Never answers.
        Hangs,
        /// Exits with an error at once.
        Dies,
        /// Answers every request after this long, and keeps writing a line a second meanwhile.
        Ready(Duration),
        /// Answers after this long and writes nothing.
        Silent(Duration),
    }

    pub(crate) struct Script {
        layers: Arc<Mutex<Vec<u32>>>,
        remembered: Arc<AtomicUsize>,
    }

    impl Script {
        /// Every start takes the next behaviour; `answer` is the content of each chat answer.
        pub(crate) fn install(sup: &Supervisor, behaviours: Vec<Behaviour>) -> Script {
            Script::answering(sup, behaviours, r#"{"tool":"day_brief","args":{}}"#)
        }

        pub(crate) fn answering(sup: &Supervisor, behaviours: Vec<Behaviour>, answer: &'static str) -> Script {
            let script = Script { layers: Arc::default(), remembered: Arc::default() };
            let (layers, queue) = (script.layers.clone(), Mutex::new(VecDeque::from(behaviours)));
            *sup.inner.stand_in.lock().unwrap() = Some(Arc::new(move |_, port, args: &[String]| {
                let ngl: Option<u32> = args.iter().position(|a| a == "-ngl").and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok());
                layers.lock().unwrap().extend(ngl);
                let behaviour = queue.lock().unwrap().pop_front().expect("one more start than the test expects");
                let (program, arguments): (&str, &[&str]) = match behaviour {
                    Behaviour::Dies => ("cmd.exe", &["/C", "exit", "1"]),
                    // Waits for a signal nobody sends, without a word.
                    Behaviour::Silent(_) => ("waitfor.exe", &["/t", "120", "AisanaStandInNeverSignalled"]),
                    _ => ("ping.exe", &["-n", "120", "127.0.0.1"]),
                };
                if let Behaviour::Ready(after) | Behaviour::Silent(after) = behaviour {
                    serve(port, after, answer);
                }
                let mut command = std::process::Command::new(program);
                command.args(arguments);
                command
            }));
            let count = script.remembered.clone();
            sup.set_cpu_fallback_hook(Arc::new(move |_| {
                count.fetch_add(1, Ordering::SeqCst);
            }));
            script
        }

        /// `-ngl` of every start, in order.
        pub(crate) fn layers(&self) -> Vec<u32> {
            self.layers.lock().unwrap().clone()
        }

        /// How often the processor was to be written down.
        pub(crate) fn remembered(&self) -> usize {
            self.remembered.load(Ordering::SeqCst)
        }
    }

    /// T80.20: the worker of sherpa-onnx and whisper stood in for, each answering by the path asked. `answer(who, path)`
    /// gives the body, `None` for 404; `who` is "sherpa" or "whisper". What was asked is listed as "who path".
    pub(crate) fn recognitions(sup: &Supervisor, answer: impl Fn(&str, &str) -> Option<String> + Send + Sync + 'static) -> Arc<Mutex<Vec<String>>> {
        let (asked, answer) = (Arc::new(Mutex::new(Vec::new())), Arc::new(answer));
        let seen = asked.clone();
        *sup.inner.stand_in.lock().unwrap() = Some(Arc::new(move |_, port, args: &[String]| {
            let who = match args.first().map(String::as_str) { Some("--stt-worker") => "sherpa", Some(crate::voice::vosk_engine::FLAG) => "vosk", _ => "whisper" };
            let (seen, answer) = (seen.clone(), answer.clone());
            let listener = std::net::TcpListener::bind(("127.0.0.1", port)).expect("the port of the stand-in");
            std::thread::spawn(move || {
                for mut stream in listener.incoming().flatten() {
                    let (mut request, mut buffer) = (Vec::new(), [0u8; 4096]);
                    while let Ok(n @ 1..) = stream.read(&mut buffer) {
                        request.extend_from_slice(&buffer[..n]);
                        let Some(head_end) = request.windows(4).position(|w| w == b"\r\n\r\n") else { continue };
                        let head = String::from_utf8_lossy(&request[..head_end]).to_ascii_lowercase();
                        let length = head.lines().find_map(|l| l.strip_prefix("content-length:").and_then(|v| v.trim().parse::<usize>().ok()));
                        if request.len() >= head_end + 4 + length.unwrap_or(0) {
                            break;
                        }
                    }
                    let line = String::from_utf8_lossy(&request).lines().next().unwrap_or_default().to_string();
                    let path = line.split(' ').nth(1).unwrap_or_default();
                    if line.starts_with("POST") {
                        seen.lock().unwrap().push(format!("{who} {path}"));
                    }
                    let (status, body) = answer(who, path).map_or(("404 Not Found", "{}".to_string()), |b| ("200 OK", b));
                    let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                }
            });
            let mut command = std::process::Command::new("ping.exe");
            command.args(["-n", "120", "127.0.0.1"]);
            command
        }));
        asked
    }

    fn serve(port: u16, after: Duration, answer: &'static str) {
        std::thread::spawn(move || {
            std::thread::sleep(after);
            let listener = std::net::TcpListener::bind(("127.0.0.1", port)).expect("the port of the stand-in");
            let body = serde_json::json!({ "choices": [{ "message": { "content": answer } }] }).to_string();
            for mut stream in listener.incoming().flatten() {
                let (mut request, mut buffer) = (Vec::new(), [0u8; 4096]);
                while let Ok(n @ 1..) = stream.read(&mut buffer) {
                    request.extend_from_slice(&buffer[..n]);
                    let text = String::from_utf8_lossy(&request);
                    let Some((head, sent)) = text.split_once("\r\n\r\n") else { continue };
                    let length = head.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|v| v.trim().parse::<usize>().ok()));
                    if sent.len() >= length.unwrap_or(0) {
                        break;
                    }
                }
                let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// M51: two languages of speech: whisper finds the language itself and says how sure it is.
    #[test]
    fn a_language_found_by_whisper_is_read_from_its_answer() {
        let auto = String::from_utf8_lossy(&whisper_multipart("B", b"W", "auto", 400)).to_string();
        assert!(auto.contains("name=\"response_format\"\r\n\r\nverbose_json\r\n"), "{auto}");
        let one = String::from_utf8_lossy(&whisper_multipart("B", b"W", "ru", 400)).to_string();
        assert!(one.contains("name=\"response_format\"\r\n\r\njson\r\n"));
        let chances = String::from_utf8_lossy(&multipart("B", b"W", "en", 400, None, true)).to_string();
        assert!(chances.contains("name=\"response_format\"\r\n\r\nverbose_json\r\n"), "{chances}");
        assert_eq!(chances.matches("name=\"response_format\"").count(), 1);
        let body = r#"{"task":"transcribe","language":"english","text":" open notepad","detected_language":"english","detected_language_probability":0.93}"#;
        assert_eq!(parse_whisper_detected(body).unwrap(), ("open notepad".to_string(), Some("en".to_string()), Some(0.93)));
        let unsure = r#"{"text":"привет","language":"ru","language_probability":0.4}"#;
        assert_eq!(parse_whisper_detected(unsure).unwrap(), ("привет".to_string(), Some("ru".to_string()), Some(0.4)));
        let other = r#"{"text":"hola","detected_language":"italian"}"#;
        assert_eq!(parse_whisper_detected(other).unwrap(), ("hola".to_string(), None, None));
        assert!(parse_whisper_detected("{}").is_err());
    }

    #[test]
    fn the_multipart_body_has_the_file_and_the_fixed_fields_in_order() {
        let body = whisper_multipart("BND", b"RIFFdata", "ru", 400);
        let text = String::from_utf8_lossy(&body).to_string();
        assert!(text.starts_with("--BND\r\nContent-Disposition: form-data; name=\"file\"; filename=\"voice.wav\"\r\nContent-Type: audio/wav\r\n\r\nRIFFdata\r\n"));
        let at = |needle: &str| text.find(needle).unwrap_or_else(|| panic!("{needle} missing"));
        assert!(at("name=\"language\"\r\n\r\nru\r\n") < at("name=\"response_format\"\r\n\r\njson\r\n"));
        assert!(at("name=\"response_format\"") < at("name=\"temperature\"\r\n\r\n0\r\n"));
        assert!(text.ends_with("--BND--\r\n"));
        assert_eq!(text.matches("--BND\r\n").count(), 8);
        assert!(text.contains("name=\"audio_ctx\"\r\n\r\n400\r\n") && text.contains("name=\"beam_size\"\r\n\r\n1\r\n"));
        assert_eq!(stt_timeout(true, 20.0).as_secs(), 15);
        assert_eq!(stt_timeout(false, 2.0).as_secs(), 16);
        assert_eq!(stt_timeout(false, 30.0).as_secs(), 60);
        assert_eq!(audio_ctx(2.0), 300);
        assert_eq!(audio_ctx(30.0), 1500);
    }

    #[test]
    fn the_dictionary_goes_to_whisper_as_a_prompt_only_when_there_is_one() {
        let with = String::from_utf8_lossy(&whisper_multipart_prompted("B", b"W", "ru", 400, Some("Aisana, Qwen"))).to_string();
        assert!(with.contains("name=\"prompt\"\r\n\r\nAisana, Qwen\r\n"));
        let without = String::from_utf8_lossy(&whisper_multipart_prompted("B", b"W", "ru", 400, Some("  "))).to_string();
        assert!(!without.contains("prompt"));
        assert_eq!(whisper_multipart("B", b"W", "ru", 400), whisper_multipart_prompted("B", b"W", "ru", 400, None));
    }

    #[test]
    fn a_whisper_answer_gives_clean_text_and_silence_gives_nothing() {
        assert_eq!(parse_whisper_response(r#"{"text":"  open   calculator\n"}"#).unwrap(), "open calculator");
        assert_eq!(parse_whisper_response(r#"{"text":" [BLANK_AUDIO]"}"#).unwrap(), "");
        assert_eq!(parse_whisper_response(r#"{"text":"(silence)"}"#).unwrap(), "");
        assert_eq!(parse_whisper_response(r#"{"text":""}"#).unwrap(), "");
        assert!(parse_whisper_response(r#"{"error":"bad audio"}"#).unwrap_err().contains("bad audio"));
        assert!(parse_whisper_response("<html>").is_err());
        assert!(parse_whisper_response(r#"{"other":1}"#).is_err());
    }

    #[test]
    fn crashes_restart_after_2_5_15_seconds_and_the_fourth_in_ten_minutes_gives_up() {
        let mut h = Vec::new();
        assert_eq!(on_crash(&mut h, 1_000), CrashDecision::Restart { after_ms: 2_000 });
        assert_eq!(on_crash(&mut h, 10_000), CrashDecision::Restart { after_ms: 5_000 });
        assert_eq!(on_crash(&mut h, 30_000), CrashDecision::Restart { after_ms: 15_000 });
        assert_eq!(on_crash(&mut h, 60_000), CrashDecision::GiveUp);
    }

    #[test]
    fn old_crashes_leave_the_window() {
        let mut h = Vec::new();
        for t in [0, 1_000, 2_000] {
            on_crash(&mut h, t);
        }
        // 10 minutes after the first three: they are forgotten, the back-off starts over.
        assert_eq!(on_crash(&mut h, 2_000 + CRASH_WINDOW_MS), CrashDecision::Restart { after_ms: 2_000 });
        assert_eq!(h.len(), 1);
        // Exactly at the window edge the first one still counts.
        let mut h = vec![0, 100, 200];
        assert_eq!(on_crash(&mut h, CRASH_WINDOW_MS - 1), CrashDecision::GiveUp);
    }

    #[test]
    fn idle_unload_needs_a_running_server_and_the_quiet_time_of_the_settings() {
        assert!(idle_expired(0, IDLE_MS, IDLE_MS, true));
        assert!(!idle_expired(0, IDLE_MS - 1, IDLE_MS, true));
        assert!(idle_expired(0, 60_000, 60_000, true), "one minute");
        assert!(!idle_expired(0, IDLE_MS * 50, 0, true), "0 keeps the model loaded");
        assert!(!idle_expired(0, IDLE_MS * 5, IDLE_MS, false), "nothing to unload");
        assert!(!idle_expired(IDLE_MS, 0, IDLE_MS, true), "clock going backwards is not idle");
    }

    #[test]
    fn the_load_estimate_is_the_last_load_else_a_guess_from_the_size() {
        assert_eq!(load_estimate_sec(0, 0), 3);
        assert_eq!(load_estimate_sec(0, 3_000_000_000), 13);
        assert_eq!(load_estimate_sec(7_200, 3_000_000_000), 8);
    }

    #[test]
    fn server_arguments_follow_section_12_3() {
        let a = llama_args(Path::new("m.gguf"), None, 5555, "k", 99, false);
        assert_eq!(
            a.join(" "),
            "-m m.gguf -c 4096 --parallel 1 -ngl 99 --cache-ram 0 --ctx-checkpoints 4 --jinja --no-webui --host 127.0.0.1 --port 5555 --api-key k"
        );
        let with = llama_args(Path::new("m.gguf"), Some(Path::new("p.gguf")), 5555, "k", 99, false);
        assert_eq!(with.join(" "), "-m m.gguf --mmproj p.gguf -c 4096 --parallel 1 -ngl 99 --cache-ram 0 --ctx-checkpoints 4 --jinja --no-webui --host 127.0.0.1 --port 5555 --api-key k");
        // T28.1: a part of the layers (or none) puts the projector on the processor.
        let part = llama_args(Path::new("m.gguf"), Some(Path::new("p.gguf")), 5555, "k", 18, false);
        assert_eq!(part.join(" "), "-m m.gguf --mmproj p.gguf --no-mmproj-offload -c 4096 --parallel 1 -ngl 18 --cache-ram 0 --ctx-checkpoints 4 --jinja --no-webui --host 127.0.0.1 --port 5555 --api-key k");
        assert!(!llama_args(Path::new("m.gguf"), None, 5555, "k", 0, false).contains(&"--no-mmproj-offload".to_string()));
        // M49: on the processor the threads are the physical cores; built-in graphics uses no device at all.
        let cores = physical_cores();
        let cpu = llama_args(Path::new("m.gguf"), None, 5555, "k", 0, false).join(" ");
        assert!(cpu.ends_with(&format!("--api-key k -t {cores}")), "{cpu}");
        let built_in = llama_args(Path::new("m.gguf"), None, 5555, "k", 99, true).join(" ");
        assert!(built_in.contains("-ngl 0 ") && built_in.ends_with(&format!("-t {cores} -dev none")), "{built_in}");
        assert_eq!(whisper_args(Path::new("w.bin"), 6000, 4).join(" "), "-m w.bin --host 127.0.0.1 --port 6000 -t 4");
        assert_eq!(whisper_args(Path::new("w.bin"), 6000, 1).last().unwrap(), "1", "at least one thread");
    }

    fn failed(reason: Reason) -> Failure {
        Failure { server: Server::Llm, reason, code: Some(1), detail: format!("{reason:?}"), timed_out: false }
    }

    /// Runs `with_cpu_fallback` over a script of results; returns the outcome and the `-ngl` of every attempt.
    async fn attempts(ngl: u32, script: Vec<Result<(), Failure>>) -> (Result<u32, Failure>, Vec<u32>) {
        let tried = std::cell::RefCell::new(Vec::new());
        let mut script = script.into_iter();
        let result = with_cpu_fallback(ngl, |n| {
            tried.borrow_mut().push(n);
            std::future::ready(script.next().expect("no further attempt"))
        })
        .await;
        (result.map(|(_, used, _)| used), tried.into_inner())
    }

    #[tokio::test]
    async fn a_failed_start_is_retried_once_on_the_processor() {
        assert_eq!(attempts(99, vec![Ok(())]).await, (Ok(99), vec![99]));
        assert_eq!(attempts(99, vec![Err(failed(Reason::Crash)), Ok(())]).await, (Ok(0), vec![99, 0]), "after a crash");
        assert_eq!(attempts(18, vec![Err(failed(Reason::Vram)), Ok(())]).await, (Ok(0), vec![18, 0]));
        let (result, tried) = attempts(99, vec![Err(failed(Reason::Vram)), Err(failed(Reason::Crash))]).await;
        assert_eq!((result.unwrap_err().reason, tried), (Reason::Vram, vec![99, 0]), "only one retry");
        let (result, tried) = attempts(0, vec![Err(failed(Reason::Ram))]).await;
        assert_eq!((result.unwrap_err().reason, tried), (Reason::Ram, vec![0]), "already on the processor");
    }

    #[test]
    fn ports_are_free_and_keys_are_random_per_launch() {
        let p = free_port().unwrap();
        assert!(p > 0);
        std::net::TcpListener::bind(("127.0.0.1", p)).expect("the port was released");
        let (a, b) = (new_key(), new_key());
        assert_eq!(a.len(), 64);
        assert_ne!(a, b);
    }

    #[cfg(windows)]
    #[test]
    fn a_process_in_the_job_dies_when_the_job_closes() {
        use std::os::windows::io::AsRawHandle;
        use std::os::windows::process::CommandExt;
        let mut child = std::process::Command::new("ping.exe")
            .args(["-n", "60", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .creation_flags(0x0800_0000)
            .spawn()
            .unwrap();
        let job = Job::new().unwrap();
        job.assign(child.as_raw_handle()).unwrap();
        assert!(child.try_wait().unwrap().is_none());
        drop(job);
        let deadline = Instant::now() + Duration::from_secs(5);
        while child.try_wait().unwrap().is_none() {
            assert!(Instant::now() < deadline, "the child must be killed with the job");
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    use stand_in::{Behaviour, Script};

    const SHORT: Duration = Duration::from_millis(500);
    const GAP: Duration = Duration::from_secs(1);

    fn card() -> SupervisorConfig {
        SupervisorConfig { llama_exe: PathBuf::from("llama-server.exe"), ..missing() }
    }

    /// T35.6: a start that ran out of time does not turn the voice off: the next request after the gap starts again.
    #[tokio::test]
    async fn after_a_start_out_of_time_the_next_request_starts_again() {
        let sup = Supervisor::new(tokio::runtime::Handle::current()).unwrap();
        sup.configure(Some(card()));
        // On the card, then on the processor: both only wait.
        let script = Script::install(&sup, vec![Behaviour::Hangs, Behaviour::Hangs, Behaviour::Ready(Duration::ZERO)]);
        sup.set_limits(SHORT, GAP);
        assert!(sup.ensure_llm().await.expect_err("out of time").timed_out);
        assert!(!sup.can_start(Server::Llm));
        assert!(sup.ensure_llm().await.is_err(), "not sooner than the gap");
        assert_eq!(script.layers(), [99, 0], "and without a new start");
        tokio::time::sleep(GAP).await;
        assert!(sup.can_start(Server::Llm));
        sup.set_limits(Duration::from_secs(15), GAP);
        sup.ensure_llm().await.expect("the next request starts it");
        assert_eq!(script.layers(), [99, 0, 99], "the card is tried again");
        assert_eq!((sup.failure_of(Server::Llm), sup.state()), (None, SupState::Ready));
    }

    /// T35.6: a card that was too slow says nothing about the card: `ai.gpuLayers` is not written.
    #[tokio::test]
    async fn a_card_out_of_time_is_not_remembered() {
        let sup = Supervisor::new(tokio::runtime::Handle::current()).unwrap();
        sup.configure(Some(card()));
        let script = Script::install(&sup, vec![Behaviour::Hangs, Behaviour::Ready(Duration::ZERO), Behaviour::Hangs, Behaviour::Ready(Duration::ZERO), Behaviour::Ready(Duration::ZERO)]);
        sup.set_limits(Duration::from_secs(3), GAP);
        for _ in 0..2 {
            sup.ensure_llm().await.expect("the processor answers");
            sup.stop().await;
        }
        sup.ensure_llm().await.unwrap();
        assert_eq!(script.layers(), [99, 0, 99, 0, 99]);
        assert_eq!(script.remembered(), 0);
    }

    /// T35.6: two errors of the card in a row keep the model on the processor; a start out of time between them does not count.
    #[tokio::test]
    async fn two_errors_of_the_card_in_a_row_are_remembered() {
        let sup = Supervisor::new(tokio::runtime::Handle::current()).unwrap();
        sup.configure(Some(card()));
        let ok = Behaviour::Ready(Duration::ZERO);
        let script = Script::install(&sup, vec![Behaviour::Dies, ok, Behaviour::Hangs, ok, Behaviour::Dies, ok, Behaviour::Dies, ok, ok]);
        sup.set_limits(Duration::from_secs(3), GAP);
        for (round, remembered) in [0, 0, 0, 1].into_iter().enumerate() {
            sup.ensure_llm().await.expect("the processor answers");
            assert_eq!(script.remembered(), remembered, "round {round}");
            sup.stop().await;
        }
        sup.ensure_llm().await.unwrap();
        assert_eq!(script.layers(), [99, 0, 99, 0, 99, 0, 99, 0, 0]);
    }

    /// T36.3: a server that is slow but keeps writing is waited for, far past the limit of silence (here 6 s of loading
    /// against 2 s of silence, as 3 minutes against 60 s).
    #[tokio::test]
    async fn a_slow_start_that_keeps_writing_succeeds() {
        let sup = Supervisor::new(tokio::runtime::Handle::current()).unwrap();
        sup.configure(Some(card()));
        let script = Script::install(&sup, vec![Behaviour::Ready(Duration::from_secs(6))]);
        sup.set_start_limits(Duration::from_secs(2), Duration::from_secs(30), GAP);
        sup.ensure_llm().await.expect("slow and alive");
        assert_eq!(script.layers(), [99]);
    }

    /// T36.3: silence fails the start as a wait that ran out, and the next request tries again (T35.6); output alone does
    /// not hold a start open past the limit of the whole start.
    #[tokio::test]
    async fn silence_or_the_whole_limit_fail_the_start_and_it_is_tried_again() {
        let sup = Supervisor::new(tokio::runtime::Handle::current()).unwrap();
        sup.configure(Some(card()));
        let late = Behaviour::Silent(Duration::from_secs(60));
        let script = Script::install(&sup, vec![late, late, Behaviour::Ready(Duration::ZERO)]);
        sup.set_start_limits(Duration::from_secs(1), Duration::from_secs(30), GAP);
        let began = Instant::now();
        assert!(sup.ensure_llm().await.expect_err("silent").timed_out);
        assert!(began.elapsed() < Duration::from_secs(15), "given up for the silence, not for the whole limit");
        tokio::time::sleep(GAP).await;
        sup.ensure_llm().await.expect("the next request starts it");
        assert_eq!(script.layers(), [99, 0, 99]);

        let talks = Behaviour::Ready(Duration::from_secs(60));
        sup.stop().await;
        Script::install(&sup, vec![talks, talks]);
        sup.set_start_limits(Duration::from_secs(10), Duration::from_secs(2), GAP);
        assert!(sup.ensure_llm().await.expect_err("never ready").timed_out);
    }

    /// T36.3: the recognition is started first and the model only when it is up.
    #[tokio::test]
    async fn the_model_starts_after_the_recognition_is_ready() {
        let sup = Supervisor::new(tokio::runtime::Handle::current()).unwrap();
        sup.configure(Some(card()));
        let order = Arc::new(Mutex::new(Vec::new()));
        Script::install(&sup, vec![Behaviour::Ready(Duration::from_secs(2)), Behaviour::Ready(Duration::ZERO)]);
        let inner = sup.inner.stand_in.lock().unwrap().clone().unwrap();
        let (seen, watched) = (order.clone(), sup.clone());
        *sup.inner.stand_in.lock().unwrap() = Some(Arc::new(move |server, port, args: &[String]| {
            seen.lock().unwrap().push((server, watched.is_up(Server::Stt)));
            inner(server, port, args)
        }));
        sup.set_start_limits(Duration::from_secs(10), Duration::from_secs(30), GAP);
        // The model is asked for while the recognition is still loading.
        let (stt, llm) = tokio::join!(sup.ensure_stt(), async {
            tokio::time::sleep(Duration::from_millis(300)).await;
            sup.ensure_llm().await
        });
        stt.expect("recognition");
        llm.expect("model");
        assert_eq!(*order.lock().unwrap(), [(Server::Stt, false), (Server::Llm, true)]);
    }

    #[tokio::test]
    async fn an_error_of_the_device_waits_for_retry_as_before() {
        let sup = Supervisor::new(tokio::runtime::Handle::current()).unwrap();
        sup.configure(Some(card()));
        let script = Script::install(&sup, vec![Behaviour::Dies, Behaviour::Dies]);
        sup.set_limits(Duration::from_secs(5), Duration::ZERO);
        assert!(!sup.ensure_llm().await.expect_err("it exits").timed_out);
        assert!(!sup.can_start(Server::Llm));
        assert!(sup.ensure_llm().await.is_err());
        assert_eq!(script.layers(), [99, 0]);
    }

    #[tokio::test]
    async fn without_files_the_start_is_refused_and_the_state_stays_idle() {
        let sup = Supervisor::new(tokio::runtime::Handle::current()).unwrap();
        assert!(sup.ensure_started().await.is_err());
        assert_eq!(sup.state(), SupState::Idle);
    }

    /// T64.5: Vosk hears a spoken command only when Kazakh is among the languages and its files are configured; it is
    /// never started otherwise, and a Vosk that cannot start leaves the usual words (and the state) alone.
    #[tokio::test]
    async fn vosk_hears_only_kazakh_commands_and_never_stops_the_voice() {
        let sup = Supervisor::new(tokio::runtime::Handle::current()).unwrap();
        sup.configure(Some(missing()));
        assert!(!sup.vosk_for(true, &["kk"]), "no files, no Vosk");
        let vosk = VoskStt { exe: PathBuf::from("Z:\\nope\\aisana-agent.exe"), library: "l".into(), model: "m".into(), grammar: "g".into() };
        sup.configure(Some(SupervisorConfig { vosk: Some(vosk), ..missing() }));
        assert!(sup.vosk_for(true, &["kk"]) && sup.vosk_for(true, &["ru", "kk"]));
        assert!(!sup.vosk_for(true, &["ru", "en"]), "Kazakh is not spoken");
        assert!(!sup.vosk_for(false, &["kk"]), "a dictation is not a command");
        assert!(!sup.inner.vosk.up.load(Ordering::SeqCst), "nothing started it");
        assert_eq!(sup.hear_kk_command(&vec![0u8; 3200]).await, None, "it cannot start: the words stay");
        assert!(!matches!(sup.state(), SupState::Stopped(_)), "Vosk is no reason to stop the voice control");
    }

    fn missing() -> SupervisorConfig {
        SupervisorConfig {
            llama_exe: PathBuf::from("Z:\\nope\\llama-server.exe"),
            llama_model: PathBuf::from("m"),
            mmproj: None,
            ngl: 99,
            whisper_exe: PathBuf::from("Z:\\nope\\whisper-server.exe"),
            whisper_model: PathBuf::from("w"),
            unload_after_ms: IDLE_MS,
            whisper_gpu: false,
            commands_only: false,
            no_card: false,
            sherpa: None,
            vosk: None,
        }
    }

    /// T56.3: with two recognitions another language of whisper wins only when it is far ahead of ru and kk; Kazakh
    /// is told from Russian by its letters.
    #[test]
    fn whisper_tells_its_language_only_when_it_is_far_ahead_of_russian_and_kazakh() {
        let told = |chances: &str| told_by_whisper(&format!(r#"{{"language_probabilities":{chances}}}"#), &["en", "de"]);
        assert_eq!(told(r#"{"en":0.29}"#).as_deref(), Some("en"));
        assert_eq!(told(r#"{"de":0.8,"en":0.1,"ru":0.01}"#).as_deref(), Some("de"));
        assert_eq!(told(r#"{"en":0.18,"ru":0.12,"tr":0.4}"#), None);
        assert_eq!(told(r#"{"ru":0.9}"#), None);
        assert_eq!(told(r#"{}"#), None);
        assert_eq!(sherpa_language("дыбысты көтер", &["ru", "kk", "en"], false), Some("kk"));
        assert_eq!(sherpa_language("сделай громче", &["kk", "ru"], false), Some("ru"));
        assert_eq!(sherpa_language("тыныш", &["ru", "en"], false), Some("ru"));
        assert_eq!(sherpa_language("open notepad", &["ru", "en"], false), Some("ru"));
        assert_eq!(sherpa_language("open notepad", &["ru", "en"], true), Some("en"));
    }

    fn sherpa(gigaam: Option<&str>) -> SherpaStt {
        SherpaStt { exe: "a.exe".into(), library: "l.dll".into(), model: "m.onnx".into(), tokens: "t.txt".into(), gigaam: gigaam.map(PathBuf::from), kazakh: false }
    }

    /// T80.19: a worker that does not come up with GigaAM is started without it, and nothing is said of a failure.
    #[tokio::test]
    async fn t8019_without_gigaam_the_recognition_of_before_starts() {
        let sup = Supervisor::new(tokio::runtime::Handle::current()).unwrap();
        sup.configure(Some(SupervisorConfig { sherpa: Some(sherpa(Some("g"))), ..card() }));
        let _script = Script::install(&sup, vec![Behaviour::Dies, Behaviour::Ready(Duration::ZERO)]);
        let (script, with) = (sup.inner.stand_in.lock().unwrap().clone().unwrap(), Arc::new(Mutex::new(Vec::new())));
        let seen = with.clone();
        *sup.inner.stand_in.lock().unwrap() = Some(Arc::new(move |server, port, args: &[String]| {
            seen.lock().unwrap().push(args.iter().any(|a| a == "--gigaam"));
            script(server, port, args)
        }));
        sup.ensure_stt().await.expect("the recognition of before");
        assert_eq!(*with.lock().unwrap(), [true, false]);
        assert!(sup.is_up(Server::Stt) && sup.failure_of(Server::Stt).is_none());
    }

    /// T80.19: GigaAM that has come is used without a restart of the program: the running worker is let go.
    #[tokio::test]
    async fn t8019_other_models_of_sherpa_take_a_new_worker() {
        let sup = Supervisor::new(tokio::runtime::Handle::current()).unwrap();
        sup.configure(Some(SupervisorConfig { sherpa: Some(sherpa(None)), ..card() }));
        let ready = Behaviour::Ready(Duration::ZERO);
        let _script = Script::install(&sup, vec![ready]);
        sup.ensure_stt().await.expect("stt-kkru");
        sup.configure(Some(SupervisorConfig { sherpa: Some(sherpa(Some("g"))), ..card() }));
        for _ in 0..200 {
            if !sup.is_up(Server::Stt) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert!(!sup.is_up(Server::Stt));
    }

    // ---- T80.20: `stt-kkru` hears the commands, GigaAM the free speech -----------------------------------------------

    const PHRASE: [u8; 32_000] = [0; 32_000];

    /// A PC that hears with sherpa-onnx and GigaAM, and whisper when `english`: what each would write, and what was asked.
    async fn both(kazakh: bool, english: Option<&'static str>, fast: &'static str, accurate: Option<&'static str>) -> (Supervisor, Arc<Mutex<Vec<String>>>) {
        let sup = Supervisor::new(tokio::runtime::Handle::current()).unwrap();
        let sherpa = SherpaStt { kazakh, ..sherpa(Some("g")) };
        let whisper = if english.is_some() { PathBuf::from("ggml.bin") } else { PathBuf::new() };
        sup.configure(Some(SupervisorConfig { sherpa: Some(sherpa), whisper_model: whisper.clone(), whisper_exe: whisper, ..card() }));
        let text = |t: &str| serde_json::json!({ "text": t }).to_string();
        let asked = stand_in::recognitions(&sup, move |who, path| match (who, path) {
            ("whisper", "/inference") => {
                let (said, en) = english.map_or(("", 0.0), |said| (said, if said.is_ascii() { 0.9 } else { 0.01 }));
                Some(serde_json::json!({ "text": said, "language_probabilities": { "en": en, "ru": 0.9 - en } }).to_string())
            }
            (_, "/inference") => Some(text(fast)),
            (_, "/gigaam") => accurate.map(text),
            _ => Some("{}".into()),
        });
        (sup, asked)
    }

    fn command(text: &str, _: &str) -> bool {
        text == "сделай громче" || text == "open notepad"
    }

    async fn spoken(sup: &Supervisor, others: &[&str]) -> (String, String) {
        let others: Vec<String> = others.iter().map(|l| l.to_string()).collect();
        let said = sup.transcribe_command_among(&PHRASE, "ru", &others, None, &command).await.expect("heard");
        (said.text, said.language)
    }

    fn took(asked: &Mutex<Vec<String>>) -> Vec<String> {
        std::mem::take(&mut *asked.lock().unwrap())
    }

    #[tokio::test]
    async fn t8020_a_command_of_the_tables_is_done_by_stt_kkru_alone() {
        let (sup, asked) = both(false, None, "сделай громче", Some("Сделай громче.")).await;
        assert_eq!(spoken(&sup, &[]).await.0, "сделай громче");
        assert_eq!(took(&asked), ["sherpa /inference"]);
        // The first look at a phrase that may go on asks the same one only.
        assert_eq!(sup.hear_first(&PHRASE, "ru", &[]).await.map(|h| h.0).as_deref(), Some("сделай громче"));
        assert_eq!(took(&asked), ["sherpa /inference"]);
    }

    #[tokio::test]
    async fn t8020_other_words_are_heard_again_by_gigaam() {
        let (sup, asked) = both(false, None, "раскажи а погоде", Some("Расскажи о погоде.")).await;
        assert_eq!(spoken(&sup, &[]).await.0, "Расскажи о погоде.");
        assert_eq!(took(&asked), ["sherpa /inference", "sherpa /gigaam"]);
        // A worker without GigaAM, and one whose GigaAM hears nothing: the words of `stt-kkru` stay.
        for accurate in [None, Some("")] {
            let (sup, _) = both(false, None, "раскажи а погоде", accurate).await;
            assert_eq!(spoken(&sup, &[]).await.0, "раскажи а погоде");
        }
    }

    #[tokio::test]
    async fn t8020_silence_and_noise_are_not_given_to_gigaam() {
        let (sup, asked) = both(false, None, "", Some("Да.")).await;
        assert_eq!(spoken(&sup, &[]).await.0, "");
        assert_eq!(took(&asked), ["sherpa /inference"]);
    }

    #[tokio::test]
    async fn t8020_free_speech_goes_to_gigaam_at_once() {
        let (sup, asked) = both(false, None, "раскажи а погоде", Some("Расскажи о погоде.")).await;
        // A dictation, a meeting note, an answer in one's own words.
        assert_eq!(sup.transcribe_prompted(&PHRASE, "ru", None).await.unwrap(), "Расскажи о погоде.");
        assert_eq!(sup.transcribe_long(&PHRASE, "ru").await.unwrap(), "Расскажи о погоде.");
        assert_eq!(sup.transcribe_among(&PHRASE, "ru", &[], None, &|_, _| false).await.unwrap().text, "Расскажи о погоде.");
        assert_eq!(took(&asked), ["sherpa /gigaam"; 3]);
        let (sup, asked) = both(false, None, "раскажи а погоде", None).await;
        assert_eq!(sup.transcribe_prompted(&PHRASE, "ru", None).await.unwrap(), "раскажи а погоде");
        assert_eq!(took(&asked), ["sherpa /gigaam", "sherpa /inference"]);
    }

    #[tokio::test]
    async fn t8020_kazakh_words_stay_with_stt_kkru() {
        let (sup, asked) = both(true, None, "дыбысты өшір", Some("Дыбысты ошир.")).await;
        assert_eq!(spoken(&sup, &["kk"]).await, ("дыбысты өшір".into(), "kk".into()));
        assert_eq!(sup.transcribe_prompted(&PHRASE, "ru", None).await.unwrap(), "дыбысты өшір");
        assert_eq!(took(&asked), ["sherpa /inference"; 2]);
        // Russian of a speaker of both: free speech is heard by `stt-kkru` first.
        let (sup, asked) = both(true, None, "раскажи а погоде", Some("Расскажи о погоде.")).await;
        assert_eq!(sup.transcribe_prompted(&PHRASE, "ru", None).await.unwrap(), "Расскажи о погоде.");
        assert_eq!(spoken(&sup, &["kk"]).await, ("Расскажи о погоде.".into(), "ru".into()));
        assert_eq!(took(&asked), ["sherpa /inference", "sherpa /gigaam", "sherpa /inference", "sherpa /gigaam"]);
    }

    /// Over Russian speech Vosk is sure of strings of words of its list: only a whole phrase of the list counts.
    #[tokio::test]
    async fn t8020_kazakh_commands_are_found_and_strings_of_their_words_are_not() {
        for (heard, vosk, want, runs) in [
            ("дбысты ошир", "дыбысты өшір", ("дыбысты өшір", "kk"), vec!["sherpa /inference", "vosk /inference"]),
            ("раскажи а погоде", "кідіртіп қытай пайызға он екі", ("Расскажи о погоде.", "ru"), vec!["sherpa /inference", "vosk /inference", "sherpa /gigaam"]),
        ] {
            let sup = Supervisor::new(tokio::runtime::Handle::current()).unwrap();
            let recognizer = SherpaStt { kazakh: true, ..sherpa(Some("g")) };
            let grammar = VoskStt { exe: "v.exe".into(), library: "v.dll".into(), model: "m".into(), grammar: "g.json".into() };
            sup.configure(Some(SupervisorConfig { sherpa: Some(recognizer), vosk: Some(grammar), whisper_model: PathBuf::new(), whisper_exe: PathBuf::new(), ..card() }));
            let text = |t: &str| serde_json::json!({ "text": t }).to_string();
            let asked = stand_in::recognitions(&sup, move |who, path| match (who, path) {
                ("vosk", "/inference") => Some(serde_json::json!({ "text": vosk, "conf": 0.93 }).to_string()),
                (_, "/inference") => Some(text(heard)),
                (_, "/gigaam") => Some(text("Расскажи о погоде.")),
                _ => Some("{}".into()),
            });
            assert_eq!(spoken(&sup, &["kk"]).await, (want.0.to_string(), want.1.to_string()));
            assert_eq!(took(&asked), runs, "{heard}");
        }
    }

    #[tokio::test]
    async fn t8020_russian_beside_english_keeps_the_rule_of_the_language() {
        // A command: one run.
        let (sup, asked) = both(false, Some("turn it up"), "сделай громче", Some("Сделай громче.")).await;
        assert_eq!(spoken(&sup, &["en"]).await.1, "ru");
        assert_eq!(took(&asked), ["sherpa /inference"]);
        // English: two, GigaAM is not asked.
        let (sup, asked) = both(false, Some("tell me a story"), "тел ми э стори", Some("Tell me.")).await;
        assert_eq!(spoken(&sup, &["en"]).await, ("tell me a story".into(), "en".into()));
        assert_eq!(took(&asked), ["sherpa /inference", "whisper /inference"]);
        // Russian that is no command: whisper says it is not English, then GigaAM.
        let (sup, asked) = both(false, Some("про погоду"), "раскажи а погоде", Some("Расскажи о погоде.")).await;
        assert_eq!(spoken(&sup, &["en"]).await, ("Расскажи о погоде.".into(), "ru".into()));
        assert_eq!(took(&asked), ["sherpa /inference", "whisper /inference", "sherpa /gigaam"]);
        // Free speech in Russian: GigaAM and the question of the language, no third run.
        assert_eq!(sup.transcribe_among(&PHRASE, "ru", &["en".into()], None, &|_, _| false).await.unwrap().text, "Расскажи о погоде.");
        assert_eq!(took(&asked), ["sherpa /gigaam", "whisper /inference"]);
    }

    /// M49: in commands-only mode the model is refused without a start and without a failure; the recognition starts.
    #[tokio::test]
    async fn commands_only_never_starts_the_model() {
        let sup = Supervisor::new(tokio::runtime::Handle::current()).unwrap();
        sup.configure(Some(SupervisorConfig { commands_only: true, ..missing() }));
        let refused = sup.ensure_llm().await.expect_err("no model in commands-only mode");
        assert_eq!(refused.detail, COMMANDS_ONLY);
        assert_eq!((sup.failure_of(Server::Llm), sup.state()), (None, SupState::Idle), "nothing started, nothing failed");
        assert!(!sup.can_start(Server::Llm) && sup.can_start(Server::Stt));
    }

    /// T54.1: in `commands` every way to the model stops at the gate before a process is made: a request, the start of
    /// both servers, the restart after a crash (`launch`). The program is a real one, so a start would fail otherwise.
    #[tokio::test]
    async fn in_commands_no_path_starts_the_model() {
        let sup = Supervisor::new(tokio::runtime::Handle::current()).unwrap();
        let real = PathBuf::from(std::env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".into()));
        sup.configure(Some(SupervisorConfig { llama_exe: real, commands_only: true, ..missing() }));
        assert_eq!(sup.ensure_llm().await.expect_err("a request").detail, COMMANDS_ONLY);
        assert_eq!(sup.launch(Proc::Llm, 1, "k").await.err().expect("a restart").detail, COMMANDS_ONLY);
        // Both servers: the recognition fails on its missing file, the model is never asked for.
        assert!(sup.ensure_started().await.is_err());
        assert!(!sup.is_up(Server::Llm) && sup.failure_of(Server::Llm).is_none());
        assert!(!sup.can_start(Server::Llm));
    }

    /// T54.2: in `commands` the recognition leaves the memory after 60 s without speech, and the next command starts it
    /// again: its phrase is recognised, nothing of it is lost.
    /// M56: both recognitions are in the memory together; T70.4: the first one leaves too, after its own quiet time, and
    /// is not loaded again until a phrase.
    #[tokio::test]
    async fn in_the_cascade_both_recognitions_leave_each_after_its_quiet_time() {
        let sup = Supervisor::new(tokio::runtime::Handle::current()).unwrap();
        sup.configure(Some(SupervisorConfig { commands_only: true, unload_after_ms: 300, sherpa: Some(sherpa(None)), ..card() }));
        let ready = Behaviour::Ready(Duration::ZERO);
        let _script = Script::install(&sup, vec![ready, ready]);
        sup.set_recognition_after(900);
        sup.keep_first_recognition();
        sup.ensure_stt().await.expect("stt-kkru");
        sup.stt_of(Proc::Whisper).await.expect("whisper beside it");
        assert!(sup.cascade() && sup.is_up(Server::Stt) && sup.second_is_up(), "two in the memory");
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert!(sup.unload_if_idle().await, "the quiet time went by");
        assert!(sup.is_up(Server::Stt) && !sup.second_is_up(), "the time of stt-kkru has not gone by");
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert!(sup.unload_if_idle().await && !sup.is_up(Server::Stt), "now it has");
        sup.settle_first_recognition().await;
        assert!(!sup.is_up(Server::Stt), "and it is not loaded again without a phrase");
    }

    /// T70.12: the name loads whisper beside `stt-kkru` when a language of speech needs it, and not otherwise.
    #[tokio::test]
    async fn the_name_loads_the_second_recognition_for_its_languages() {
        let sup = Supervisor::new(tokio::runtime::Handle::current()).unwrap();
        sup.configure(Some(SupervisorConfig { sherpa: Some(sherpa(None)), ..card() }));
        let ready = Behaviour::Ready(Duration::ZERO);
        let _script = Script::install(&sup, vec![ready, ready]);
        sup.preload_second(&["ru".to_string()]);
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(!sup.second_is_up() && !sup.is_up(Server::Stt), "Russian alone needs no whisper");
        sup.preload_second(&["ru".to_string(), "en".to_string()]);
        for _ in 0..100 {
            if sup.second_is_up() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert!(sup.second_is_up() && sup.is_up(Server::Stt), "both are in the memory");
        sup.stop().await;
    }

    /// T67.3a: speech loads the model without a request; the model leaves by its own clock, which neither the recognition
    /// nor more speech moves.
    #[tokio::test]
    async fn speech_loads_the_model_and_only_requests_to_it_keep_it() {
        let sup = Supervisor::new(tokio::runtime::Handle::current()).unwrap();
        sup.configure(Some(SupervisorConfig { unload_after_ms: 300, ..card() }));
        let ready = Behaviour::Ready(Duration::ZERO);
        let _script = Script::install(&sup, vec![ready, ready]);
        sup.preload_llm();
        for _ in 0..100 {
            if sup.is_up(Server::Llm) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert!(sup.is_up(Server::Llm), "speech loads the model");
        sup.ensure_stt().await.expect("the recognition");
        tokio::time::sleep(Duration::from_millis(500)).await;
        sup.touch();
        sup.preload_llm();
        assert!(sup.unload_if_idle().await, "no request to the model for the quiet time");
        assert!(!sup.is_up(Server::Llm) && sup.is_up(Server::Stt), "only the model left");
        sup.stop().await;
    }

    /// M56: what whisper's words count for after `stt-kkru` heard no command.
    #[test]
    fn the_second_hearing_takes_whisper_only_for_its_own_language() {
        let body = |en: f64, ru: f64, text: &str| format!(r#"{{"text":"{text}","language_probabilities":{{"en":{en},"ru":{ru}}}}}"#);
        let command = |text: &str, _: &str| text == "open calculator";
        let taken = |b: String| second_hearing(&b, &["en"], true, &command);
        // Without Kazakh among the languages of speech, the likelier of English and Russian is enough.
        let without_kazakh = |b: String| second_hearing(&b, &["en"], false, &command);
        assert_eq!(without_kazakh(body(0.5, 0.3, "what a day")).as_deref(), Some("en"), "English dictation in an accent");
        assert_eq!(without_kazakh(body(0.3, 0.5, "what a day")), None, "the likelier language is Russian");
        assert_eq!(taken(body(0.5, 0.3, "what a day")), None, "with Kazakh a small lead means nothing");
        assert_eq!(taken(body(0.9, 0.05, "what a day")).as_deref(), Some("en"), "clearly English");
        assert_eq!(taken(body(0.4, 0.3, "open calculator")).as_deref(), Some("en"), "a command and the likelier language");
        assert_eq!(taken(body(0.4, 0.3, "what a day")), None, "no command and not clearly English");
        assert_eq!(taken(body(0.2, 0.7, "open calculator")), None, "Russian that whisper translated");
    }

    #[tokio::test]
    async fn the_recognition_unloads_after_a_minute_and_the_next_command_loads_it() {
        let sup = Supervisor::new(tokio::runtime::Handle::current()).unwrap();
        // The minute itself is the service's (`VoiceService` test); here a short one stands for it.
        sup.configure(Some(SupervisorConfig { commands_only: true, unload_after_ms: 300, ..card() }));
        let script = Script::install(&sup, vec![Behaviour::Ready(Duration::ZERO), Behaviour::Ready(Duration::from_millis(1600))]);
        sup.ensure_stt().await.expect("the first command");
        assert!(!sup.unload_if_idle().await, "not before the quiet time");
        tokio::time::sleep(Duration::from_millis(350)).await;
        assert!(sup.unload_if_idle().await && !sup.is_up(Server::Stt), "unloaded");
        // The command right after: the recognition loads again (here longer than the 1.5 s of the wake buffer) and answers.
        let began = Instant::now();
        let heard = sup.transcribe_prompted(&vec![0u8; 32_000], "ru", None).await;
        // The stand-in answers like a chat server: the request reached a ready recognition (no failure to start).
        assert_eq!(heard, Err("Speech recognition answered without text".to_string()));
        assert!(began.elapsed() >= Duration::from_millis(1500), "the phrase waited for the model");
        assert!(sup.is_up(Server::Stt) && !sup.is_up(Server::Llm));
        assert_eq!(script.layers(), Vec::<u32>::new(), "no model was started");
    }

    /// T37.5: "Quit" while the recognition is still starting returns at once.
    #[tokio::test]
    async fn quitting_does_not_wait_for_a_start() {
        let sup = Supervisor::new(tokio::runtime::Handle::current()).unwrap();
        sup.configure(Some(missing()));
        let _script = stand_in::Script::install(&sup, vec![stand_in::Behaviour::Silent(Duration::from_secs(20))]);
        sup.set_limits(Duration::from_secs(30), Duration::from_secs(60));
        let starting = sup.clone();
        let start = tokio::spawn(async move { starting.ensure_stt().await });
        while sup.state() != SupState::Loading {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let began = Instant::now();
        sup.stop_for_exit();
        assert!(began.elapsed() < Duration::from_millis(500));
        start.abort();
    }

    #[tokio::test]
    async fn a_missing_executable_stops_with_a_message_and_retry_clears_it() {
        let sup = Supervisor::new(tokio::runtime::Handle::current()).unwrap();
        sup.configure(Some(missing()));
        let err = sup.ensure_started().await.unwrap_err();
        assert!(err.contains("server"), "{err}");
        assert!(matches!(sup.state(), SupState::Stopped(_)));
        assert!(sup.ensure_started().await.is_err(), "no new attempts before Retry");
        assert_eq!(sup.failure_of(Server::Llm).map(|f| f.reason), Some(Reason::Crash));
        assert_eq!(sup.failure_of(Server::Stt).map(|f| f.reason), Some(Reason::Stt));
        sup.retry().await;
        assert_eq!(sup.state(), SupState::Idle);
    }

    #[tokio::test]
    async fn the_servers_fail_apart_and_another_model_forgets_the_failure_of_the_model() {
        let sup = Supervisor::new(tokio::runtime::Handle::current()).unwrap();
        sup.configure(Some(missing()));
        assert!(sup.ensure_llm().await.is_err());
        assert_eq!(sup.failure_of(Server::Stt), None, "the recognition was not asked for and is not blamed");
        sup.configure(Some(SupervisorConfig { llama_model: PathBuf::from("other"), ..missing() }));
        assert_eq!((sup.failure_of(Server::Llm), sup.state()), (None, SupState::Idle));
    }
}
