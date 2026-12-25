//! T73.15: the five findings of the last check. Recorded windows, no live screen.

use std::sync::atomic::Ordering::SeqCst;
use std::time::Duration;

use super::*;
use crate::voice::screensearch::Search;

fn run_on(world: World) -> (Arc<ScreenRun>, Arc<World>, tempfile::TempDir) {
    let world = Arc::new(world);
    let dir = tempfile::tempdir().unwrap();
    let run = ScreenRun::new(world.clone(), Highlighter::new(Arc::new(Recorder::default())), Guides::new(dir.path()), Arc::new(NoGuideSink), vec![])
        .with_timing(Duration::from_millis(1), Duration::from_millis(1));
    (Arc::new(run), world, dir)
}

// 1. The person's input stops the search in File Explorer, and a second start of a program.

#[tokio::test]
async fn t7315_the_search_in_a_folder_stops_when_the_person_touches_something() {
    for (touch, done) in [("key ctrl+e", vec!["key ctrl+e"]), ("key ctrl+a", vec!["key ctrl+e", "key ctrl+a"])] {
        let (run, w, _d) = run_on(World { touch_on: touch, ..World::default() });
        *w.process.lock().unwrap() = "explorer.exe".into();
        *w.focused.lock().unwrap() = Focused { name: "Search Box".into(), editable: true, ..Focused::default() };
        let search = Search { said: "report".into(), typed: "report".into(), kind: None, whole: true };
        let task = ScreenRun::with_front(ScreenRun::with_search(ScreenRun::new_task("find the report", "English"), search), Some((1, true)));
        assert!(run.claim_task());
        assert_eq!(run.run_task(task, &[], &model(&[])).await, Outcome::Paused, "{touch}");
        assert_eq!(log(&w), done);
    }
}

#[tokio::test]
async fn t7315_a_program_is_not_started_again_after_the_persons_input_or_stop() {
    let step = r#"{"action":"open_app","app":"Google Chrome","say":"open"}"#;
    // The person's input during the first start itself.
    let touched = World { touch_on: "open Google Chrome", stays: true, ..World::default() };
    // "Stop" said while the program was waited for.
    let stopped = World { esc_on_open: true, stays: true, ..World::default() };
    for (world, end) in [(touched, Outcome::Paused), (stopped, Outcome::Stopped)] {
        let (run, w, _d) = run_on(world);
        *w.process.lock().unwrap() = "app.exe".into();
        let out = go(&run, "open chrome", &model(&[step, DONE]), &["Google Chrome"]).await;
        assert!(out == end || matches!(&out, Outcome::Failed(why) if why == "Stopped" && end == Outcome::Stopped), "{out:?}");
        assert_eq!(log(&w), ["open Google Chrome"]);
    }
}

#[tokio::test]
async fn t7315_no_delete_after_stop() {
    let (run, w, _d) = run_on(World { esc_on_type: true, ..World::default() });
    *w.names.lock().unwrap() = vec!["Next"];
    *w.process.lock().unwrap() = "chrome.exe".into();
    *w.focused.lock().unwrap() = Focused { name: "Address and search bar".into(), editable: true, ..Focused::default() };
    let out = go(&run, "find weather", &model(&[&type_("weather"), DONE]), &[]).await;
    assert!(!matches!(out, Outcome::Done(_)), "{out:?}");
    assert_eq!(log(&w), ["type weather"]);
}

// 2. "Continue" of a card takes that card, not whatever was said last.

#[test]
fn t7315_continue_claims_the_task_of_its_own_card() {
    let (run, _w, _d) = up(&[], "app.exe");
    for (card, goal) in [("a", "first"), ("b", "second")] {
        let mut data = ScreenRun::new_task(goal, "English");
        data.card = card.into();
        run.keep(Pending::Task(data));
    }
    assert_eq!(run.claim_paused(Some("a")).map(|t| t.goal), Some("first".into()));
    // While it runs the other card stays on pause.
    assert!(run.claim_paused(Some("b")).is_none());
    assert!(run.has_paused_task_of("b"));
}

// 3. What "Do not touch" holds is found behind a shortcut, and a launch that leads nowhere is refused.

#[test]
fn t7315_a_shortcut_to_a_listed_app_of_store_is_forbidden() {
    let here = tempfile::tempdir().unwrap();
    let link = here.path().join("settings.lnk");
    let app = format!("{}windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel", crate::installed::STORE_PREFIX);
    crate::installed::write_test_lnk(&link, &crate::installed::explorer(), &app);
    assert!(!crate::installed::forbidden(&link.to_string_lossy(), &[]));
    assert!(crate::installed::forbidden(&link.to_string_lossy(), &[app]));
}

#[test]
fn t7315_a_launch_that_leads_to_no_known_file_is_refused() {
    let (run, w, _d) = up(&["Tool"], "explorer.exe");
    *w.role.lock().unwrap() = "listitem".into();
    *w.shell.lock().unwrap() = Some(ShellView::default());
    assert_eq!(run.act(Some("Tool"), UiAction::Click), Err(PROTECTED_PROGRAM.to_string()));
    assert!(log(&w).is_empty(), "{:?}", log(&w));
}

// 4. Two unknown identifiers are not one target.

#[test]
fn t7315_two_missing_identifiers_are_not_equal() {
    let here = tempfile::tempdir().unwrap();
    let (run, _w, _d) = up(&[], "explorer.exe");
    let gone = Planned::OpenItem { path: here.path().join("gone.exe") };
    assert_ne!(run.identity(&gone), run.identity(&gone));
    assert!(!Focused::default().same_field(&Focused::default()));
}

#[test]
fn t7315_a_yes_for_a_field_with_no_identifier_types_nothing_and_asks_again() {
    let (run, w, _d) = run_on(World { no_ids: true, ..World::default() });
    *w.process.lock().unwrap() = "app.exe".into();
    *w.focused.lock().unwrap() = Focused { label: "PIN".into(), password: true, editable: true, ..Focused::default() };
    let ask = Ask::decode(&run.guard_typing("1234").unwrap().unwrap()).unwrap();
    let again = run.confirmed(run.take_slot(ask.slot).unwrap()).unwrap();
    assert!(Ask::decode(&again).is_some(), "{again}");
    assert!(log(&w).is_empty());
}

// 5. A task that is cut off or panics leaves no watch of the input and no busy screen.

struct Hangs(bool);

impl StepAsker for Hangs {
    fn ask(&self, _body: Value) -> BoxFut<Option<String>> {
        let panics = self.0;
        Box::pin(async move {
            assert!(!panics, "the model broke");
            std::future::pending().await
        })
    }
}

#[tokio::test]
async fn t7315_a_task_that_is_cut_off_or_panics_frees_the_screen() {
    for panics in [false, true] {
        let (run, w, _d) = run_on(World::default());
        *w.process.lock().unwrap() = "app.exe".into();
        assert!(run.claim_task());
        let task = tokio::spawn({
            let run = run.clone();
            async move { run.run_task(ScreenRun::new_task("look", "English"), &[], &Hangs(panics)).await }
        });
        if !panics {
            tokio::time::sleep(Duration::from_millis(100)).await;
            task.abort();
        }
        assert!(task.await.is_err());
        assert_eq!(w.watching.load(SeqCst), 0, "panics {panics}");
        assert!(run.claim_task(), "panics {panics}");
    }
}
