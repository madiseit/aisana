use std::sync::{Arc, Mutex};

use super::*;
use crate::voice::screentask::Ask;

fn info(state: &'static str, id: &str, heard: Option<&str>) -> VoiceInfo {
    VoiceInfo {
        state,
        id: Some(id.into()),
        source: Some(Source::Pc),
        heard: heard.map(str::to_string),
        reply: None,
        reply_key: None,
        reply_args: BTreeMap::new(),
        choices: None,
        lang: None,
        confirm: None,
        activity: None,
        follow_ms: None,
        actions: Vec::new(),
        understood: None,
        executing: false,
        card: None,
        ..VoiceInfo::default()
    }
}

fn did(text: &str) -> ConfirmInfo {
    ConfirmInfo { ask: String::new(), text: text.into(), key: None, args: BTreeMap::new(), voice: false }
}

fn watched() -> (Tasks, Arc<Mutex<Vec<TaskCard>>>) {
    let tasks = Tasks::default();
    let seen: Arc<Mutex<Vec<TaskCard>>> = Arc::default();
    let sink = seen.clone();
    tasks.on_change(Arc::new(move |c| sink.lock().unwrap().push(c)));
    (tasks, seen)
}

#[test]
fn a_card_begins_with_the_words_and_ends_with_the_answer() {
    let (tasks, seen) = watched();
    let idle = State::idle();
    tasks.update(&info("listening", "a", None), &idle);
    assert!(tasks.recent().is_empty(), "nothing was said yet");
    tasks.update(&info("thinking", "a", Some("open notepad")), &idle);
    let mut done = info("done", "a", Some("open notepad"));
    done.reply = Some("Opened Notepad".into());
    tasks.update(&done, &idle);
    let cards = tasks.recent();
    assert_eq!(cards.len(), 1);
    let c = &cards[0];
    assert_eq!((c.id.as_str(), c.source, c.heard.as_str(), c.state, c.reply.as_deref()), ("a", "voice", "open notepad", "done", Some("Opened Notepad")));
    assert!(c.ended_at.is_some() && c.steps.is_empty(), "one step is no list");
    assert_eq!(seen.lock().unwrap().last().map(|c| c.state), Some("done"), "every change is told");
}

#[test]
fn a_question_is_a_confirm_and_a_payment_is_physical_only() {
    let (tasks, _) = watched();
    for (press_only, expected) in [(false, false), (true, true)] {
        let call = crate::voice::pipeline::screen_question(&Ask { kind: "press", what: "Pay".into(), place: "Shop".into(), press_only, slot: 0 });
        let state = State { phase: Phase::Confirming { call: call.clone(), deadline_ms: 1, ear: crate::voice::pipeline::Ear::Off }, ..State::idle() };
        let mut i = info("confirm", if press_only { "p" } else { "q" }, Some("buy it"));
        i.confirm = Some(ConfirmInfo { ask: String::new(), text: call.summary.clone(), key: call.key, args: call.args.clone(), voice: false });
        tasks.update(&i, &state);
        let c = tasks.recent().into_iter().find(|c| c.id == if press_only { "p" } else { "q" }).unwrap();
        assert_eq!(c.state, "confirm");
        assert_eq!(c.confirm.as_ref().map(|c| c.physical_only), Some(expected));
        assert_eq!(c.confirm.unwrap().key, Some("voice.confirm.screen_press"));
    }
}

#[test]
fn a_chain_shows_what_ran_what_runs_and_what_waits() {
    let (tasks, _) = watched();
    let mut s = State::idle();
    s.rest = vec!["turn the music on".into()];
    let mut i = info("thinking", "c", Some("open notepad and turn the music on"));
    i.understood = Some(did("Opening Notepad"));
    i.executing = true;
    tasks.update(&i, &s);
    let steps = tasks.recent()[0].steps.clone();
    assert_eq!(steps.iter().map(|s| (s.label.as_deref().unwrap(), s.state)).collect::<Vec<_>>(), [("Opening Notepad", "running"), ("turn the music on", "pending")]);
    s.rest.clear();
    i.understood = Some(did("Playing music"));
    tasks.update(&i, &s);
    let mut done = info("done", "c", Some("open notepad and turn the music on"));
    done.reply = Some("Done".into());
    tasks.update(&done, &s);
    let c = &tasks.recent()[0];
    assert_eq!(c.steps.iter().map(|s| s.state).collect::<Vec<_>>(), ["done", "done"]);
    assert_eq!(c.state, "done");
}

#[test]
fn a_failed_chain_skips_nothing_it_did_not_start_and_marks_the_step_that_failed() {
    let (tasks, _) = watched();
    let mut s = State::idle();
    s.rest = vec!["second".into()];
    let mut i = info("thinking", "f", Some("first and second"));
    i.understood = Some(did("First"));
    i.executing = true;
    tasks.update(&i, &s);
    s.rest.clear();
    let mut fail = info("error", "f", Some("first and second"));
    fail.reply = Some("It did not work".into());
    tasks.update(&fail, &s);
    let c = &tasks.recent()[0];
    assert_eq!(c.state, "failed");
    assert_eq!(c.steps.iter().map(|s| s.state).collect::<Vec<_>>(), ["failed"]);
}

#[test]
fn a_screen_task_keeps_its_card_in_progress_and_fills_the_steps() {
    let (tasks, _) = watched();
    let idle = State::idle();
    tasks.update(&info("thinking", "t", Some("do it for me find tickets")), &idle);
    tasks.hold("t", true);
    // The request itself is over, the card is not.
    tasks.update(&info("done", "t", Some("do it for me find tickets")), &idle);
    assert_eq!(tasks.recent()[0].state, "working");
    assert_eq!(tasks.held_id().as_deref(), Some("t"));
    tasks.screen_step("t", 1, "", true);
    tasks.screen_step("t", 1, "opening the browser", true);
    tasks.screen_step("t", 2, "searching", true);
    let steps = tasks.recent()[0].steps.clone();
    assert_eq!(steps.iter().map(|s| (s.label.as_deref(), s.state)).collect::<Vec<_>>(), [(Some("opening the browser"), "done"), (Some("searching"), "running")]);
    tasks.screen_step("t", 0, "", false);
    tasks.hold("t", false);
    let mut end = info("done", "t", Some("do it for me find tickets"));
    end.reply = Some("Done".into());
    tasks.update(&end, &idle);
    let c = &tasks.recent()[0];
    assert_eq!((c.state, c.steps.iter().map(|s| s.state).collect::<Vec<_>>()), ("done", vec!["done", "done"]));
    assert!(tasks.held_id().is_none());
}

#[test]
fn a_paused_task_and_a_stop_of_a_waiting_card() {
    let (tasks, _) = watched();
    let idle = State::idle();
    tasks.update(&info("thinking", "p", Some("sort the table")), &idle);
    tasks.hold("p", true);
    tasks.hold("p", false);
    let mut paused = info("done", "p", Some("sort the table"));
    paused.reply_key = Some("voice.reply.task_paused");
    tasks.update(&paused, &idle);
    assert_eq!(tasks.recent()[0].state, "paused");
    tasks.cancel("p");
    assert_eq!(tasks.recent()[0].state, "cancelled");
}

#[test]
fn t7810_the_card_of_a_guide_is_not_the_one_of_a_screen_task_and_next_closes_its_own() {
    let (tasks, _) = watched();
    let idle = State::idle();
    tasks.update(&info("thinking", "g", Some("show me how to print")), &idle);
    tasks.hold_guide("g");
    assert_eq!(tasks.guide_id().as_deref(), Some("g"));
    assert!(tasks.held_id().is_none(), "a guide is not a screen task");
    // "Next" said while the guide waits: its own card is done, the one of the guide goes on.
    tasks.update(&info("thinking", "n", Some("next")), &idle);
    tasks.close("n");
    tasks.close("g");
    let state = |id: &str| tasks.recent().iter().find(|c| c.id == id).map(|c| c.state);
    assert_eq!((state("n"), state("g")), (Some("done"), Some("working")));
    tasks.cancel("g");
    assert!(tasks.guide_id().is_none());
    assert_eq!(tasks.recent().iter().find(|c| c.id == "g").map(|c| c.state), Some("cancelled"));
}

#[test]
fn what_was_not_understood_is_told_from_what_failed() {
    let (tasks, _) = watched();
    let idle = State::idle();
    let mut i = info("error", "n", Some("blah"));
    i.reply_key = Some("voice.reply.didnt_get");
    tasks.update(&i, &idle);
    assert_eq!(tasks.recent()[0].state, "not_understood");
}

#[test]
fn a_typed_request_is_a_text_card_and_a_request_given_up_is_cancelled() {
    let (tasks, _) = watched();
    tasks.typed("x", "what time is it");
    let idle = State::idle();
    tasks.update(&info("thinking", "x", Some("what time is it")), &idle);
    let c = &tasks.recent()[0];
    assert_eq!((c.source, c.heard.as_str(), c.state), ("text", "what time is it", "working"));
    let mut gone = info("idle", "x", None);
    gone.id = None;
    tasks.update(&gone, &idle);
    assert_eq!(tasks.recent()[0].state, "cancelled");
}

#[test]
fn only_thirty_cards_are_kept_the_newest_first() {
    let (tasks, _) = watched();
    for n in 0..35 {
        tasks.typed(&format!("id{n}"), &format!("request {n}"));
    }
    let cards = tasks.recent();
    assert_eq!(cards.len(), MAX_CARDS);
    assert_eq!(cards[0].id, "id34");
    assert_eq!(cards.last().unwrap().id, "id5");
}

#[test]
fn a_card_goes_over_the_wire_as_the_protocol_writes_it() {
    let (tasks, _) = watched();
    tasks.typed("w", "hi");
    let v = serde_json::to_value(&tasks.recent()[0]).unwrap();
    for key in ["id", "source", "heard", "state", "steps", "startedAt"] {
        assert!(v.get(key).is_some(), "{key}");
    }
    assert!(v.get("endedAt").is_none() && v.get("confirm").is_none());
}

/// T76.6: the buttons are on the card of the question only, and go with it.
#[test]
fn t766_the_buttons_are_on_one_card() {
    let tasks = Tasks::default();
    tasks.typed("a", "напиши Асету");
    tasks.typed("b", "открой хром");
    let choices = crate::voice::choices::Offer::half("a").choices;
    let shown = || tasks.recent().iter().map(|c| (c.id.clone(), c.choices.is_some())).collect::<Vec<_>>();
    tasks.choices(Some(("a", &choices)));
    assert_eq!(shown(), [("b".to_string(), false), ("a".to_string(), true)]);
    tasks.choices(None);
    assert_eq!(shown(), [("b".to_string(), false), ("a".to_string(), false)]);
}
