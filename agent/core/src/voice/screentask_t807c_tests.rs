//! T80.7 p.5: "stop" reaches into the step that runs. Recorded windows, no live screen.

use std::sync::atomic::Ordering::SeqCst;
use std::time::{Duration, Instant};

use super::*;
use crate::voice::screenagent::{AgentView, Call, Fail, Patience, Person, Reply};

const PATIENCE: Patience = Patience { quiet: Duration::ZERO, busy: Duration::from_millis(20) };
const SOON: Duration = Duration::from_millis(300);

/// A person who never answers.
struct Silent;

impl Person for Silent {
    fn confirm(&self, _: crate::voice::tools::Validated) -> BoxFut<bool> {
        Box::pin(std::future::pending())
    }
    fn ask(&self, _: String) -> BoxFut<Option<String>> {
        Box::pin(std::future::pending())
    }
}

/// `call` runs, "stop" is said 100 ms later: how it ended, and how long after the word.
async fn stopped_during(run: &Arc<ScreenRun>, call: Call) -> (Result<Reply, Fail>, Duration) {
    assert!(run.claim_task());
    let mut view = AgentView::default();
    run.agent_call(&Call::ReadWindow, &mut view, &[], &Silent, PATIENCE).await.unwrap();
    let word = tokio::spawn({
        let run = run.clone();
        async move {
            tokio::time::sleep(Duration::from_millis(100)).await;
            run.stop_task();
            Instant::now()
        }
    });
    let out = tokio::time::timeout(Duration::from_secs(3), run.agent_call(&call, &mut view, &[], &Silent, PATIENCE)).await;
    let ended = Instant::now();
    run.release_task();
    (out.expect("the step never ended"), ended.saturating_duration_since(word.await.unwrap()))
}

#[tokio::test]
async fn t807_stop_ends_a_wait_and_a_question_at_once() {
    let (run, w, _d) = up(&["Удалить всё"], "chrome.exe");
    let run = Arc::new(run);
    let mut view = AgentView::default();
    run.agent_call(&Call::ReadWindow, &mut view, &[], &Silent, PATIENCE).await.unwrap();
    for call in [Call::Wait(5000), Call::AskUser("Какой файл?".into())] {
        let (out, after) = stopped_during(&run, call.clone()).await;
        assert!(matches!(out, Err(Fail("stopped", _))), "{call:?}: {out:?}");
        assert!(after < SOON, "{call:?}: {after:?}");
    }
    // A press that waits for the "yes" of the person.
    assert!(run.claim_task());
    let mut view = AgentView::default();
    let Ok(Reply::Data(read)) = run.agent_call(&Call::ReadWindow, &mut view, &[], &Silent, PATIENCE).await else { panic!("not read") };
    run.release_task();
    let press = Call::Click { snapshot: read["snapshot"].as_str().unwrap().into(), id: 1 };
    assert!(run.claim_task());
    let stop = tokio::spawn({
        let run = run.clone();
        async move {
            tokio::time::sleep(Duration::from_millis(100)).await;
            run.stop_task();
        }
    });
    let out = tokio::time::timeout(Duration::from_secs(3), run.agent_call(&press, &mut view, &[], &Silent, PATIENCE)).await.expect("the question stayed");
    stop.await.unwrap();
    assert!(matches!(out, Err(Fail("stopped", _))), "{out:?}");
    assert!(log(&w).is_empty(), "{:?}", log(&w));
}

/// A card closed by its button or by Esc twice drops the call: what still runs on a thread of its own may not go on.
#[tokio::test]
async fn t807_a_call_that_is_dropped_takes_its_permits_with_it() {
    let (run, _w, _d) = up(&["Пуск"], "chrome.exe");
    let mut view = AgentView::default();
    let before = run.stops.load(SeqCst);
    let dropped = tokio::time::timeout(Duration::from_millis(50), run.agent_call(&Call::Wait(5000), &mut view, &[], &Silent, PATIENCE)).await;
    assert!(dropped.is_err());
    assert_ne!(run.stops.load(SeqCst), before);
    // A call that ends by itself takes nothing away.
    let before = run.stops.load(SeqCst);
    run.agent_call(&Call::Wait(1), &mut view, &[], &Silent, PATIENCE).await.unwrap();
    assert_eq!(run.stops.load(SeqCst), before);
}
