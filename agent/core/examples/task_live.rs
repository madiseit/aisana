//! T72.10: one task of the screen helper on the real screen, with a local llama-server that is already running (started by
//! hand, by its own process id). Every step is printed with its time; a question for a yes is NOT answered (the run ends
//! there and says so), so nothing dangerous is ever pressed by this tool.
//!
//!   cargo run --release -p aisana-core --example task_live -- --port 18090 --key k --goal "Открой Загрузки" [--lang Russian]

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aisana_core::voice::guides::Guides;
use aisana_core::voice::highlight::{Highlighter, Recorder};
use aisana_core::voice::screenrun::{BoxFut, NoGuideSink, ScreenRun, StepAsker, WinScreen};
use serde_json::Value;

struct Llama {
    port: u16,
    key: String,
    log: Arc<Mutex<Vec<String>>>,
    started: Instant,
}

impl StepAsker for Llama {
    fn ask(&self, body: Value) -> BoxFut<Option<String>> {
        let (port, key, log, started) = (self.port, self.key.clone(), self.log.clone(), self.started);
        Box::pin(async move {
            let at = Instant::now();
            let client = reqwest::Client::builder().timeout(Duration::from_secs(120)).build().ok()?;
            let answer = client
                .post(format!("http://127.0.0.1:{port}/v1/chat/completions"))
                .bearer_auth(&key)
                .header("Content-Type", "application/json")
                .body(serde_json::to_vec(&body).ok()?)
                .send()
                .await
                .ok()?;
            let v: Value = serde_json::from_str(&answer.text().await.ok()?).ok()?;
            let content = v.pointer("/choices/0/message/content")?.as_str()?.to_string();
            let line = format!("  model {:>5} ms (at {:>6} ms): {content}", at.elapsed().as_millis(), started.elapsed().as_millis());
            println!("{line}");
            log.lock().unwrap().push(line);
            Some(content)
        })
    }
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let get = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let port: u16 = get("--port").expect("--port").parse().expect("port");
    let key = get("--key").expect("--key");
    let goal = get("--goal").expect("--goal");
    let lang = get("--lang").unwrap_or_else(|| "Russian".into());

    let dir = std::env::temp_dir().join("aisana-task-live");
    let run = ScreenRun::new(Arc::new(WinScreen::new()), Highlighter::new(Arc::new(Recorder::default())), Guides::new(&dir), Arc::new(NoGuideSink), vec![]);
    // The programs a task may open: a fixed small list, started as plain commands.
    let apps: Vec<(&str, &str)> = vec![
        ("Notepad", "notepad"),
        ("File Explorer", "explorer.exe"),
        ("Settings", "ms-settings:"),
        ("Google Chrome", "chrome"),
        ("Visual Studio Code", "code"),
        ("Excel", "excel"),
    ];
    let list = apps.clone();
    run.set_opener(Arc::new(move |name: &str, gate: &dyn Fn() -> Result<(), String>| {
        let program = list.iter().find(|a| a.0 == name).map(|a| a.1).ok_or("not installed")?;
        gate()?;
        // `start` resolves the registered programs by their short names.
        std::process::Command::new("cmd").args(["/C", "start", "", program]).spawn().map(|_| ()).map_err(|e| e.to_string())
    }));
    let names: Vec<String> = apps.iter().map(|a| a.0.to_string()).collect();
    let log = Arc::new(Mutex::new(Vec::new()));
    let asker = Llama { port, key, log, started: Instant::now() };
    assert!(run.claim_task());
    println!("goal: {goal}");
    let started = Instant::now();
    let outcome = run.run_task(ScreenRun::new_task(&goal, &lang), &names, &asker).await;
    println!("outcome: {outcome:?}");
    println!("total: {} ms", started.elapsed().as_millis());
    let _ = std::fs::remove_dir_all(dir);
}
