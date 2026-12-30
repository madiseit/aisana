//! T73.13: what the recheck of T73.11 found. Recorded windows, no live screen.

use std::time::Duration;

use super::*;
use crate::voice::shellguard::PROTECTED_WINDOW;

/// The person touches something right after our typing or opening.
fn touching(names: &[&'static str], process: &str, stays: bool) -> (ScreenRun, Arc<World>, tempfile::TempDir) {
    let world = Arc::new(World { touch_after_input: true, stays, ..World::default() });
    *world.names.lock().unwrap() = names.to_vec();
    *world.process.lock().unwrap() = process.into();
    *world.focused.lock().unwrap() = Focused { name: "Address and search bar".into(), editable: true, ..Focused::default() };
    let dir = tempfile::tempdir().unwrap();
    let run = ScreenRun::new(world.clone(), Highlighter::new(Arc::new(Recorder::default())), Guides::new(dir.path()), Arc::new(NoGuideSink), vec![])
        .with_timing(Duration::from_millis(1), Duration::from_millis(1));
    (run, world, dir)
}

#[tokio::test]
async fn t7313_the_persons_input_between_two_portions_pauses_the_typing() {
    let (run, w, _d) = touching(&["Next"], "app.exe", false);
    let out = go(&run, "type it", &model(&[&type_(&"a".repeat(300)), DONE]), &[]).await;
    assert_eq!(out, Outcome::Paused);
    assert_eq!(log(&w), [format!("type {}", "a".repeat(200))]);
    // "Continue" goes on with the task.
    assert!(run.has_paused_task());
}

#[tokio::test]
async fn t7313_a_key_of_the_person_while_ours_are_sent_is_not_swallowed() {
    // Typing: the second portion is not sent. A press: the next one is not done.
    let click = r#"{"action":"click","id":1,"say":"press"}"#;
    for (step, done) in [(type_(&"a".repeat(300)), format!("type {}", "a".repeat(200))), (click.into(), "click Next".into())] {
        let world = Arc::new(World { touch_during_input: true, ..World::default() });
        *world.names.lock().unwrap() = vec!["Next"];
        *world.process.lock().unwrap() = "app.exe".into();
        *world.focused.lock().unwrap() = Focused { editable: true, ..Focused::default() };
        let dir = tempfile::tempdir().unwrap();
        let run = ScreenRun::new(world.clone(), Highlighter::new(Arc::new(Recorder::default())), Guides::new(dir.path()), Arc::new(NoGuideSink), vec![])
            .with_timing(Duration::from_millis(1), Duration::from_millis(1));
        let out = go(&run, "press next and type it", &model(&[&step, click, DONE]), &[]).await;
        assert_eq!(out, Outcome::Paused);
        assert_eq!(log(&world), [done]);
    }
}

#[tokio::test]
async fn t7313_no_delete_after_the_person_touched_something() {
    let (run, w, _d) = touching(&["Next"], "chrome.exe", false);
    let out = go(&run, "find weather", &model(&[&type_("weather"), DONE]), &[]).await;
    assert_eq!(out, Outcome::Paused);
    assert_eq!(log(&w), ["type weather"]);
}

#[tokio::test]
async fn t7313_a_browser_is_not_started_again_after_the_person_touched_something() {
    let (run, w, _d) = touching(&[], "app.exe", true);
    let step = r#"{"action":"open_app","app":"Google Chrome","say":"open"}"#;
    let out = go(&run, "open chrome", &model(&[step, DONE]), &["Google Chrome"]).await;
    assert_eq!(out, Outcome::Paused);
    assert_eq!(log(&w), ["open Google Chrome"]);
}

#[test]
fn t7313_continue_of_a_card_takes_the_task_of_that_card() {
    let (run, _w, _d) = up(&[], "app.exe");
    for (card, goal) in [("a", "first"), ("b", "second")] {
        let mut data = ScreenRun::new_task(goal, "English");
        data.card = card.into();
        run.keep(Pending::Task(data));
    }
    assert!(matches!(run.take_paused(Some("a")), Some(Pending::Task(t)) if t.goal == "first"));
    assert!(run.take_paused(Some("a")).is_none() && !run.has_paused_task_of("a") && run.has_paused_task_of("b"));
    assert!(matches!(run.take_paused(None), Some(Pending::Task(t)) if t.goal == "second"));
}

#[test]
fn t784_stopping_one_card_leaves_the_question_of_another() {
    let (run, _w, _d) = up(&[], "app.exe");
    let keep = |card: &str| {
        let mut data = ScreenRun::new_task("goal", "English");
        data.card = card.into();
        run.keep(Pending::Task(data));
    };
    keep("a");
    keep("b");
    assert!(!run.stop_card("a"), "nothing of it runs");
    assert!(!run.has_paused_task_of("a") && run.has_paused_task_of("b"));
    // While the task of "c" runs, "stop" of "b" takes its question only.
    assert!(run.claim_task());
    *run.running_card.lock().unwrap() = Some("c".into());
    assert!(!run.stop_card("b"));
    assert!(!run.has_paused_task_of("b") && !run.stop.load(std::sync::atomic::Ordering::SeqCst));
    keep("a");
    assert!(run.stop_card("c"), "its own task");
    assert!(run.has_paused_task_of("a") && run.stop.load(std::sync::atomic::Ordering::SeqCst));
}

#[test]
fn t7313_an_unknown_program_and_a_listed_app_of_store_are_protected() {
    for process in ["", "applicationframehost.exe"] {
        let (run, _w, _d) = up(&["Secret"], process);
        assert_eq!(run.numbers(), Err(PROTECTED_WINDOW.to_string()), "{process:?}");
    }
    let (run, w, _d) = up(&["Seven"], "calculatorapp.exe");
    *w.app.lock().unwrap() = r"shell:AppsFolder\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App".into();
    assert!(run.numbers().is_ok());
    // As the window of Aisana saves it, in any case of letters.
    run.set_blocked_apps(vec![r"shell:appsfolder\microsoft.windowscalculator_8wekyb3d8bbwe!app".into()]);
    assert_eq!(run.numbers(), Err(PROTECTED_WINDOW.to_string()));
}

#[tokio::test]
async fn t7313_a_shortcut_to_a_command_line_is_not_opened_in_a_folder() {
    let here = tempfile::tempdir().unwrap();
    let link = here.path().join("go.lnk");
    crate::installed::write_test_lnk(&link, r"C:\Windows\System32\cmd.exe", "");
    let (run, w, _d) = up(&["go"], "explorer.exe");
    *w.role.lock().unwrap() = "listitem".into();
    *w.shell.lock().unwrap() = Some(ShellView { folders: vec![here.path().into()], selected: Vec::new() });
    assert_eq!(run.act(Some("go"), UiAction::Click), Err(PROTECTED_PROGRAM.to_string()));
    let mut data = ScreenRun::new_task("open go", "English");
    let (grant, scene) = (run.grant(), run.scene());
    assert_eq!(run.carry_out(&Planned::OpenItem { path: link }, &mut data, &grant, &scene, Vec::new()).await, Err(PROTECTED_PROGRAM.to_string()));
    assert!(log(&w).is_empty(), "{:?}", log(&w));
}

/// The press asked about and the press done are told by one mark: the same program still there is opened.
#[test]
fn t7313_a_yes_to_a_program_that_did_not_change_opens_it() {
    let here = tempfile::tempdir().unwrap();
    std::fs::write(here.path().join("tool.exe"), b"x").unwrap();
    let (run, w, _d) = up(&["tool.exe"], "explorer.exe");
    *w.role.lock().unwrap() = "listitem".into();
    *w.shell.lock().unwrap() = Some(ShellView { folders: vec![here.path().into()], selected: Vec::new() });
    let ask = Ask::decode(&run.act(Some("tool.exe"), UiAction::Click).unwrap()).unwrap();
    assert_eq!(ask.kind, "open");
    run.confirmed(run.take_slot(ask.slot).unwrap()).unwrap();
    assert_eq!(log(&w).len(), 1, "{:?}", log(&w));
}

#[test]
fn t7313_another_file_at_the_same_path_with_the_same_size_and_time_is_another() {
    let here = tempfile::tempdir().unwrap();
    let (path, other) = (here.path().join("run.exe"), here.path().join("other.exe"));
    let time = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    for (file, content) in [(&path, b"one"), (&other, b"two")] {
        std::fs::write(file, content).unwrap();
        std::fs::File::options().write(true).open(file).unwrap().set_modified(time).unwrap();
    }
    let (run, _w, _d) = up(&[], "explorer.exe");
    let planned = Planned::OpenItem { path: path.clone() };
    let before = run.identity(&planned);
    std::fs::rename(&other, &path).unwrap();
    assert_ne!(run.identity(&planned), before);
}

#[test]
fn t7313_two_equal_fields_are_two_fields() {
    let (run, w, _d) = up(&[], "app.exe");
    let field = |id: &str| Focused { id: id.into(), label: "PIN".into(), password: true, editable: true, ..Focused::default() };
    *w.focused.lock().unwrap() = field("42.1.");
    let ask = Ask::decode(&run.guard_typing("1234").unwrap().unwrap()).unwrap();
    *w.focused.lock().unwrap() = field("42.2.");
    assert!(run.confirmed(run.take_slot(ask.slot).unwrap()).is_err());
    assert!(log(&w).is_empty());
}

#[tokio::test]
async fn t7313_the_address_bar_of_a_closed_browser_is_not_read() {
    let (run, _w, _d) = up(&["Address and search bar"], "chrome.exe");
    assert!(run.browser_ready("Google Chrome").await);
    run.set_blocked_apps(vec!["chrome.exe".into()]);
    assert!(!run.browser_ready("Google Chrome").await);
}

#[tokio::test]
async fn t7313_the_persons_input_is_watched_only_while_a_task_runs() {
    let (run, w, _d) = up(&["Next"], "app.exe");
    let held = || w.watching.load(std::sync::atomic::Ordering::SeqCst);
    assert_eq!(held(), 0);
    assert!(run.claim_task());
    assert_eq!(held(), 1);
    // A second claim is refused and starts no second watch.
    assert!(!run.claim_task());
    assert_eq!(held(), 1);
    run.run_task(ScreenRun::new_task("look", "English"), &[], &model(&[DONE])).await;
    assert_eq!(held(), 0);
}
