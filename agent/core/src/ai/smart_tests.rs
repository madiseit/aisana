//! T78.14a (PROTOCOL 11): the smart answers are downloaded by a button. A local server stands in for the model files.

use super::*;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[derive(Clone, Copy, PartialEq)]
enum Way {
    Full,
    /// Half of the file at once, then a byte every 50 ms until the way changes.
    Slow,
    /// Half of the file, then the connection is gone.
    Cut,
}

#[derive(Clone, Default)]
struct Web {
    base: String,
    bodies: Arc<HashMap<String, Vec<u8>>>,
    ways: Arc<Mutex<HashMap<String, Way>>>,
    /// Every request: the name of the file and where it was asked to start.
    asked: Arc<Mutex<Vec<(String, usize)>>>,
}

impl Web {
    fn way(&self, file: &str) -> Way {
        self.ways.lock().unwrap().get(file).copied().unwrap_or(Way::Full)
    }
    fn set(&self, file: &str, way: Way) {
        self.ways.lock().unwrap().insert(file.into(), way);
    }
    fn files_asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().iter().map(|a| a.0.clone()).collect()
    }
}

/// An archive that holds one program, as the runtimes are published.
fn zip(program: &str) -> Vec<u8> {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(program), b"x").unwrap();
    let tar = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32").join("tar.exe");
    let done = std::process::Command::new(tar).args(["-a", "-cf", "a.zip", program]).current_dir(dir.path()).status().unwrap();
    assert!(done.success());
    std::fs::read(dir.path().join("a.zip")).unwrap()
}

const LLM: &str = "Qwen3.5-4B-Q4_K_M.gguf";
const STT: &str = "ggml-large-v3-turbo-q5_0.bin";

async fn web() -> Web {
    let mut bodies = HashMap::new();
    bodies.insert("llama.zip".to_string(), zip("llama-server.exe"));
    bodies.insert("whisper.zip".to_string(), zip("whisper-server.exe"));
    bodies.insert(LLM.to_string(), (0..4_000u32).map(|i| (i % 251) as u8).collect());
    bodies.insert("Qwen3.5-2B-Q4_K_M.gguf".to_string(), vec![7u8; 100]);
    bodies.insert(STT.to_string(), vec![3u8; 300]);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let web = Web { base: format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port()), bodies: Arc::new(bodies), ..Default::default() };
    let served = web.clone();
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let web = served.clone();
            tokio::spawn(async move {
                let mut head = Vec::new();
                let mut one = [0u8; 1024];
                while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                    match socket.read(&mut one).await {
                        Ok(n) if n > 0 => head.extend_from_slice(&one[..n]),
                        _ => return,
                    }
                }
                let head = String::from_utf8_lossy(&head).to_ascii_lowercase();
                let name = head.split_whitespace().nth(1).unwrap_or_default().trim_start_matches('/').to_string();
                let Some((file, body)) = web.bodies.iter().find(|(k, _)| k.to_ascii_lowercase() == name) else { return };
                let from = head.split("range: bytes=").nth(1).and_then(|r| r.split('-').next()).and_then(|n| n.parse::<usize>().ok()).unwrap_or(0);
                web.asked.lock().unwrap().push((file.clone(), from));
                let part = &body[from..];
                let status = if from > 0 { format!("206 Partial Content\r\nContent-Range: bytes {from}-{}/{}", body.len() - 1, body.len()) } else { "200 OK".into() };
                let header = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", part.len());
                if socket.write_all(header.as_bytes()).await.is_err() {
                    return;
                }
                let way = web.way(file);
                let mut sent = if way == Way::Full { part.len() } else { part.len() / 2 };
                if socket.write_all(&part[..sent]).await.is_err() || way == Way::Cut {
                    return;
                }
                while sent < part.len() {
                    let next = if web.way(file) == Way::Slow { sent + 1 } else { part.len() };
                    if socket.write_all(&part[sent..next]).await.is_err() {
                        return;
                    }
                    sent = next;
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
            });
        }
    });
    web
}

fn files(web: &Web) -> Vec<ManifestEntry> {
    [("llama-runtime", "runtime", "llama.zip"), ("whisper-runtime", "runtime", "whisper.zip"), ("llm-standard", "llm", LLM), ("llm-light", "llm", "Qwen3.5-2B-Q4_K_M.gguf"), ("stt", "stt", STT)]
        .iter()
        .map(|(id, kind, file)| {
            let data = &web.bodies[*file];
            let sha256 = Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect();
            ManifestEntry { id: (*id).into(), kind: (*kind).into(), url: format!("{}/{file}", web.base), sha256, size: data.len() as u64, license: "MIT".into(), lang: None, name: None, credit: None }
        })
        .collect()
}

struct Pc(HardwareInfo);
impl HardwareProbe for Pc {
    fn probe(&self) -> HardwareInfo {
        self.0.clone()
    }
}

fn strong() -> HardwareInfo {
    HardwareInfo { gpu: Some("GPU".into()), vram_gb: Some(8.0), ram_gb: 16.0 }
}

fn weak() -> HardwareInfo {
    HardwareInfo { gpu: None, vram_gb: None, ram_gb: 8.0 }
}

fn service(dir: &Path, web: &Web, hardware: HardwareInfo) -> VoiceService {
    VoiceService::new(
        tokio::runtime::Handle::current(),
        VoiceDeps {
            root: dir.join("ai"),
            settings_path: dir.join("voice.json"),
            manifest: files(web),
            hardware: Arc::new(Pc(hardware)),
            mics: Arc::new(Vec::new),
            downloader: Downloader::with_hosts(&["127.0.0.1"]),
            layers: Arc::new(NoLayerMemory),
            emit: Arc::new(|_| {}),
            screen_help: Arc::new(|| false),
            language: Arc::new(|| "de".into()),
        },
    )
    .unwrap()
}

/// Puts files of the manifest where the service looks for them.
fn put(svc: &VoiceService, ids: &[&str]) {
    for id in ids {
        let e = svc.entry(id).unwrap().clone();
        let target = target_of(&svc.inner.root, &e);
        let program = match *id {
            "llama-runtime" => Some("llama-server.exe"),
            "whisper-runtime" => Some("whisper-server.exe"),
            _ => None,
        };
        match program {
            Some(program) => {
                std::fs::create_dir_all(&target).unwrap();
                std::fs::write(target.join(program), b"x").unwrap();
            }
            None => {
                std::fs::create_dir_all(target.parent().unwrap()).unwrap();
                std::fs::write(&target, vec![0u8; e.size as usize]).unwrap();
            }
        }
    }
    svc.configure_supervisor();
}

const SPEECH: [&str; 2] = ["whisper-runtime", "stt"];

fn choose(dir: &Path, mode: &str) {
    std::fs::write(dir.join("voice.json"), format!(r#"{{"mode":"{mode}"}}"#)).unwrap();
}

async fn until(what: &str, mut done: impl FnMut() -> bool) {
    for _ in 0..200 {
        if done() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("never happened: {what}");
}

fn smart_size(web: &Web) -> u64 {
    (web.bodies["llama.zip"].len() + web.bodies[LLM].len()) as u64
}

/// Voice works with the commands: the servers are configured and the model is not asked for.
fn commands_work(svc: &VoiceService) {
    let s = svc.status();
    assert_eq!((s.state, s.mode, s.commands_only), (VoiceState::Ready, VoiceMode::Commands, true));
    assert!(svc.supervisor().commands_only() && svc.supervisor_config().is_some());
}

async fn becomes_smart(svc: &VoiceService) {
    until("the mode becomes ai", || svc.status().mode == VoiceMode::Ai && svc.status().smart.progress.is_none()).await;
    let s = svc.status();
    assert_eq!((s.state, s.smart.ready, s.smart.left_bytes), (VoiceState::Ready, true, 0));
    assert_eq!(svc.settings().mode, Some(VoiceMode::Ai), "saved");
    assert!(!svc.supervisor().commands_only());
}

#[tokio::test]
async fn t7814_switching_to_smart_without_the_model_downloads_nothing() {
    let (dir, web) = (tempfile::tempdir().unwrap(), web().await);
    choose(dir.path(), "commands");
    let svc = service(dir.path(), &web, strong());
    put(&svc, &SPEECH);
    let refused = svc.set(VoiceSetArgs { mode: Some(VoiceMode::Ai), ..Default::default() });
    assert_eq!(refused.err().as_deref(), Some("not_downloaded"));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(svc.settings().mode, Some(VoiceMode::Commands));
    commands_work(&svc);
    assert_eq!(web.files_asked(), Vec::<String>::new());
    assert_eq!(svc.status().smart.left_bytes, smart_size(&web));
}

#[tokio::test]
async fn t7814_an_old_file_with_smart_and_no_model_works_in_commands() {
    let (dir, web) = (tempfile::tempdir().unwrap(), web().await);
    choose(dir.path(), "ai");
    let svc = service(dir.path(), &web, strong());
    put(&svc, &SPEECH);
    svc.configure_supervisor();
    commands_work(&svc);
    let s = svc.status();
    assert_eq!((s.smart.ready, s.smart.left_bytes), (false, smart_size(&web)));
    let json = serde_json::to_value(&s).unwrap();
    assert_eq!(json["smart"], serde_json::json!({ "ready": false, "leftBytes": smart_size(&web) }));
}

#[tokio::test]
async fn t7814_commands_work_while_the_smart_answers_download_and_the_mode_becomes_ai() {
    let (dir, web) = (tempfile::tempdir().unwrap(), web().await);
    choose(dir.path(), "commands");
    let svc = service(dir.path(), &web, strong());
    put(&svc, &SPEECH);
    web.set(LLM, Way::Slow);
    svc.smart_download();
    until("the model is coming", || svc.status().smart.progress.is_some_and(|p| p.done > 1_000)).await;
    commands_work(&svc);
    assert_eq!(svc.status().smart.progress.map(|p| p.total), Some(smart_size(&web)));
    web.set(LLM, Way::Full);
    becomes_smart(&svc).await;
    assert_eq!(web.files_asked(), ["llama.zip", LLM], "only the model and its program");
}

#[tokio::test]
async fn t7814_a_pause_keeps_what_was_downloaded_and_it_goes_on_from_there() {
    let (dir, web) = (tempfile::tempdir().unwrap(), web().await);
    choose(dir.path(), "commands");
    let svc = service(dir.path(), &web, strong());
    put(&svc, &SPEECH);
    web.set(LLM, Way::Slow);
    svc.smart_download();
    until("the model is coming", || svc.status().smart.progress.is_some_and(|p| p.done > 1_000)).await;
    assert!(svc.smart_pause().smart.progress.is_none());
    until("the download has stopped", || svc.inner.state.lock().unwrap().smart.is_none()).await;
    commands_work(&svc);
    let left = svc.status().smart.left_bytes;
    assert!(left > 0 && left < web.bodies[LLM].len() as u64, "half of the model is kept: {left}");
    assert_eq!(svc.status().error, None, "a pause is not a failure");

    web.set(LLM, Way::Full);
    svc.smart_download();
    becomes_smart(&svc).await;
    let (file, from) = web.asked.lock().unwrap().last().cloned().unwrap();
    assert!(file == LLM && from as u64 == web.bodies[LLM].len() as u64 - left, "from where it stopped: {from}");
}

/// The check of 0.99.0, p. 3: "Pause" when all of it is already there turns the smart answers on for real.
#[tokio::test]
async fn t7817_a_pause_when_everything_is_there_stops_nothing() {
    let (dir, web) = (tempfile::tempdir().unwrap(), web().await);
    choose(dir.path(), "commands");
    let svc = service(dir.path(), &web, strong());
    put(&svc, &SPEECH);
    put(&svc, &["llama-runtime", "llm-standard"]);
    // As the download itself does it: every file is fetched and checked, the flag of the pause is set meanwhile.
    let cancel = Arc::new(AtomicBool::new(true));
    svc.inner.state.lock().unwrap().smart = Some(Download { cancel: cancel.clone(), progress: Progress { done: 0, total: 0, langs: Vec::new() }, join: None });
    svc.clone().run_smart(cancel, None).await;
    becomes_smart(&svc).await;
    assert!(!svc.settings().smart_paused);
}

/// The check of 0.99.0, p. 4: a paused download goes on by its button only: not with another language, not after a
/// restart.
#[tokio::test]
async fn t7817_a_paused_download_waits_for_its_button() {
    let (dir, web) = (tempfile::tempdir().unwrap(), web().await);
    let svc = service(dir.path(), &web, strong());
    web.set(LLM, Way::Slow);
    svc.enable();
    until("the model is coming", || svc.status().smart.progress.is_some_and(|p| p.done > 1_000)).await;
    svc.smart_pause();
    until("the download has stopped", || svc.inner.state.lock().unwrap().smart.is_none()).await;
    assert!(svc.settings().smart_paused);
    let asked = web.files_asked().len();
    drop(svc);

    let svc = service(dir.path(), &web, strong());
    svc.configure_supervisor();
    web.set(LLM, Way::Full);
    // What the download of one more language does: `run_download` to its end.
    svc.clone().run_download(Arc::new(AtomicBool::new(false))).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(svc.inner.state.lock().unwrap().smart.is_none() && !svc.status().smart.ready, "still paused");
    assert_eq!(web.files_asked().len(), asked);
    commands_work(&svc);

    svc.smart_download();
    becomes_smart(&svc).await;
    assert!(!svc.settings().smart_paused);
}

/// T78.20 p. 3: after a restart the status still says that the button goes on; before anything it does not.
#[tokio::test]
async fn t7820_a_begun_download_says_so_after_a_restart() {
    let (dir, web) = (tempfile::tempdir().unwrap(), web().await);
    choose(dir.path(), "commands");
    let svc = service(dir.path(), &web, strong());
    put(&svc, &SPEECH);
    assert!(!svc.status().smart.paused, "nothing is begun");
    web.set(LLM, Way::Slow);
    svc.smart_download();
    until("the model is coming", || svc.status().smart.progress.is_some_and(|p| p.done > 1_000)).await;
    assert!(!svc.status().smart.paused, "it runs");
    svc.smart_pause();
    until("the download has stopped", || svc.inner.state.lock().unwrap().smart.is_none()).await;
    assert!(svc.status().smart.paused);
    drop(svc);

    let svc = service(dir.path(), &web, strong());
    assert!(svc.status().smart.paused, "paused stays paused");
    // Without the flag (the program was closed in the middle) the part on the disk says the same.
    svc.set_smart_paused(false);
    assert!(svc.status().smart.paused);
}

/// The check of 0.99.0, p. 8: "Download" under "Smart" with nothing on the disk brings recognition and then the model.
#[tokio::test]
async fn t7817_download_with_nothing_on_the_disk_brings_everything() {
    let (dir, web) = (tempfile::tempdir().unwrap(), web().await);
    choose(dir.path(), "commands");
    let svc = service(dir.path(), &web, strong());
    assert_eq!(svc.set(VoiceSetArgs { mode: Some(VoiceMode::Ai), ..Default::default() }).err().as_deref(), Some("not_downloaded"));
    assert_eq!(svc.settings().mode, Some(VoiceMode::Commands), "the choice stays");
    assert_eq!(svc.smart_download().state, VoiceState::Downloading);
    // With nothing on the disk the mode says "ai" from the start: the files are waited for.
    until("everything is there", || svc.status().smart.ready && svc.status().state == VoiceState::Ready).await;
    becomes_smart(&svc).await;
    assert_eq!(web.files_asked(), ["whisper.zip", STT, "llama.zip", LLM]);
}

#[tokio::test]
async fn t7814_a_broken_network_keeps_voice_working() {
    let (dir, web) = (tempfile::tempdir().unwrap(), web().await);
    choose(dir.path(), "commands");
    let svc = service(dir.path(), &web, strong());
    put(&svc, &SPEECH);
    web.set(LLM, Way::Cut);
    svc.smart_download();
    until("the failure is told", || svc.status().smart.progress.is_none() && svc.status().error.is_some()).await;
    commands_work(&svc);
    assert!(!svc.status().smart.ready);

    web.set(LLM, Way::Full);
    assert_eq!(svc.smart_download().error, None);
    becomes_smart(&svc).await;
}

#[tokio::test]
async fn t7814_a_restart_in_the_middle_leaves_voice_in_commands_and_goes_on_by_the_button() {
    let (dir, web) = (tempfile::tempdir().unwrap(), web().await);
    choose(dir.path(), "ai");
    let before = service(dir.path(), &web, strong());
    put(&before, &SPEECH);
    put(&before, &["llama-runtime"]);
    // What a download that was cut off leaves.
    let dest = download_file(&before.inner.root, before.entry("llm-standard").unwrap());
    std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
    std::fs::write(super::super::download::part_path(&dest), &web.bodies[LLM][..1_500]).unwrap();
    drop(before);

    let svc = service(dir.path(), &web, strong());
    svc.configure_supervisor();
    tokio::time::sleep(Duration::from_millis(300)).await;
    commands_work(&svc);
    assert_eq!(web.files_asked(), Vec::<String>::new(), "nothing starts by itself");
    assert_eq!(svc.status().smart.left_bytes, web.bodies[LLM].len() as u64 - 1_500);
    svc.smart_download();
    becomes_smart(&svc).await;
    assert_eq!(web.asked.lock().unwrap().clone(), [(LLM.to_string(), 1_500)]);
}

#[tokio::test]
async fn t7814_the_first_turning_on_brings_recognition_first_then_the_smart_answers() {
    let (dir, web) = (tempfile::tempdir().unwrap(), web().await);
    let svc = service(dir.path(), &web, strong());
    web.set(LLM, Way::Slow);
    assert_eq!(svc.enable().state, VoiceState::Downloading);
    until("recognition is there and the model is coming", || svc.status().state == VoiceState::Ready && svc.status().smart.progress.is_some_and(|p| p.done > 0)).await;
    commands_work(&svc);
    web.set(LLM, Way::Full);
    becomes_smart(&svc).await;
    assert_eq!(web.files_asked(), ["whisper.zip", STT, "llama.zip", LLM]);
}

#[tokio::test]
async fn t7814_a_weak_pc_gets_only_the_recognition() {
    let (dir, web) = (tempfile::tempdir().unwrap(), web().await);
    let svc = service(dir.path(), &web, weak());
    svc.enable();
    until("recognition is there", || svc.status().state == VoiceState::Ready).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    commands_work(&svc);
    assert_eq!(web.files_asked(), ["whisper.zip", STT]);
    assert!(!svc.status().smart.ready && svc.status().smart.progress.is_none());
}

#[tokio::test]
async fn t7814_a_user_of_the_smart_answers_sees_no_change() {
    let (dir, web) = (tempfile::tempdir().unwrap(), web().await);
    choose(dir.path(), "ai");
    let svc = service(dir.path(), &web, strong());
    put(&svc, &SPEECH);
    put(&svc, &["llama-runtime", "llm-standard"]);
    svc.enable();
    tokio::time::sleep(Duration::from_millis(300)).await;
    let s = svc.status();
    assert_eq!((s.state, s.mode, s.smart.ready, s.smart.left_bytes, s.speech_update_bytes), (VoiceState::Ready, VoiceMode::Ai, true, 0, None));
    assert_eq!(web.files_asked(), Vec::<String>::new());
    // Commands and back: the model is still there, nothing is fetched.
    svc.set(VoiceSetArgs { mode: Some(VoiceMode::Commands), ..Default::default() }).unwrap();
    let s = svc.set(VoiceSetArgs { mode: Some(VoiceMode::Ai), ..Default::default() }).unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!((s.mode, web.files_asked()), (VoiceMode::Ai, Vec::new()));
}
