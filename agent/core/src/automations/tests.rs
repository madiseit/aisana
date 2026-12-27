//! T75.1: the file, the checks, the clock. The zone and the instants are given, so a sleep and a change of the clock are
//! played without waiting.

use std::sync::Mutex;

use serde_json::{json, Value};

use super::clock::{instant, run_steps, time_due, Act, Clockwork, Doing, Due, Hands};
use super::*;
use crate::assistant::Local;
use crate::calendar::{Fixed, Zone};

struct Pc;

impl Catalog for Pc {
    fn app(&self, name: &str) -> Result<(), String> {
        (name == "Outlook").then_some(()).ok_or_else(|| "That program is not installed".to_string())
    }
    fn mode(&self, name: &str) -> Result<(), String> {
        (name == "work").then_some(()).ok_or_else(|| "No such mode".to_string())
    }
}

/// Unix seconds of a wall clock time in a zone of no offset.
fn at(month: u32, day: u32, hour: u32, minute: u32) -> i64 {
    Local::new(2026, month, day, hour, minute).unwrap().minutes() * 60
}

fn draft(trigger: Value, steps: Value) -> Draft {
    Draft { id: None, name: String::new(), on: true, trigger, steps: steps.as_array().unwrap().clone() }
}

fn every_day(time: &str) -> Value {
    json!({ "type": "time", "at": time, "days": [1, 2, 3, 4, 5, 6, 7] })
}

fn morning() -> Draft {
    draft(every_day("09:00"), json!([{ "do": "open_app", "app": "Outlook" }, { "do": "say", "what": "weather" }]))
}

/// Created on 2026-12-26 at noon: the first 9:00 after it is on the 27th.
fn kept(draft: &Draft) -> (tempfile::TempDir, Automations, String) {
    let dir = tempfile::tempdir().unwrap();
    let store = Automations::load(dir.path());
    let id = store.upsert(draft, &Pc, at(12, 26, 12, 0), "2026-12-26T12:00").unwrap()["id"].as_str().unwrap().to_string();
    (dir, store, id)
}

fn tick(clockwork: &mut Clockwork, store: &Automations, now: i64, locked: bool) -> Vec<Act> {
    let due = time_due(&store.items(), &Fixed(0), now);
    clockwork.tick(store, &Fixed(0), now, locked, due)
}

fn ran(acts: &[Act]) -> usize {
    acts.iter().filter(|a| matches!(a, Act::Run(_))).count()
}

fn missed(acts: &[Act]) -> usize {
    acts.iter().filter(|a| matches!(a, Act::Missed { .. })).count()
}

#[derive(Default)]
struct Steps {
    done: Mutex<Vec<Step>>,
    /// The number of the step that fails.
    fails: Option<usize>,
}

impl Hands for Steps {
    fn step<'a>(&'a self, step: &'a Step, _: &'a Trigger) -> Doing<'a> {
        Box::pin(async move {
            let mut done = self.done.lock().unwrap();
            done.push(step.clone());
            match self.fails {
                Some(n) if done.len() == n => Err("no".to_string()),
                _ => Ok(()),
            }
        })
    }
}

#[test]
fn a_time_fires_once_and_not_before() {
    let (_dir, store, _) = kept(&morning());
    let mut work = Clockwork::default();
    assert!(tick(&mut work, &store, at(12, 27, 8, 59), false).is_empty());
    assert_eq!(ran(&tick(&mut work, &store, at(12, 27, 9, 0), false)), 1);
    assert!(tick(&mut work, &store, at(12, 27, 9, 0) + 20, false).is_empty());
    assert_eq!(store.items()[0].last.as_ref().unwrap().key, "2026-12-27 09:00");
    assert_eq!(ran(&tick(&mut work, &store, at(12, 28, 9, 0), false)), 1, "the next day");
}

#[test]
fn ten_minutes_of_sleep_are_caught_up_and_forty_are_missed() {
    let (_dir, store, _) = kept(&morning());
    let acts = tick(&mut Clockwork::default(), &store, at(12, 27, 9, 10), false);
    assert_eq!((ran(&acts), missed(&acts)), (1, 0));

    let (_dir, store, _) = kept(&morning());
    let mut work = Clockwork::default();
    let acts = tick(&mut work, &store, at(12, 27, 9, 40), false);
    assert_eq!((ran(&acts), missed(&acts)), (0, 1));
    assert_eq!(store.items()[0].last.as_ref().unwrap().result, Outcome::Missed);
    assert!(tick(&mut work, &store, at(12, 27, 9, 41), false).is_empty(), "told once");
}

#[test]
fn days_without_the_pc_are_one_notice() {
    let (_dir, store, _) = kept(&morning());
    let acts = tick(&mut Clockwork::default(), &store, at(12, 31, 18, 0), false);
    assert_eq!((ran(&acts), missed(&acts)), (0, 1));
}

#[test]
fn what_was_due_before_it_was_switched_on_is_not_missed() {
    let (_dir, store, id) = kept(&morning());
    store.set_on(&id, false, at(12, 26, 13, 0)).unwrap();
    store.set_on(&id, true, at(12, 29, 10, 0)).unwrap();
    assert!(tick(&mut Clockwork::default(), &store, at(12, 29, 10, 1), false).is_empty());

    // A new time counts from now too.
    let mut changed = morning();
    changed.id = Some(id);
    changed.trigger = every_day("08:00");
    store.upsert(&changed, &Pc, at(12, 29, 10, 0), "x").unwrap();
    assert!(tick(&mut Clockwork::default(), &store, at(12, 29, 10, 1), false).is_empty());
}

#[test]
fn a_clock_set_back_does_not_run_it_again() {
    let (_dir, store, _) = kept(&morning());
    let mut work = Clockwork::default();
    assert_eq!(ran(&tick(&mut work, &store, at(12, 27, 9, 0), false)), 1);
    assert_eq!(ran(&tick(&mut work, &store, at(12, 28, 9, 0), false)), 1);
    assert!(tick(&mut work, &store, at(12, 27, 9, 0), false).is_empty(), "yesterday is remembered");
}

/// The clock goes from 2:00 to 3:00 at `jump` (seconds of UTC).
struct Spring {
    jump: i64,
}

impl Zone for Spring {
    fn to_utc(&self, civil: i64) -> i64 {
        if civil < self.jump + 3600 { civil } else { civil - 3600 }
    }
    fn to_civil(&self, utc: i64) -> i64 {
        if utc < self.jump { utc } else { utc + 3600 }
    }
}

#[test]
fn a_time_the_spring_skips_fires_at_the_first_one_after() {
    let zone = Spring { jump: at(12, 27, 2, 0) };
    assert_eq!(instant(&zone, at(12, 27, 2, 30)), at(12, 27, 2, 0), "the clock shows 3:00 then");
    assert_eq!(instant(&zone, at(12, 27, 1, 30)), at(12, 27, 1, 30));
}

#[tokio::test]
async fn the_steps_run_in_order_and_the_one_that_fails_is_named() {
    let (_dir, store, id) = kept(&morning());
    let Some(Act::Run(item)) = tick(&mut Clockwork::default(), &store, at(12, 27, 9, 0), false).pop() else { panic!("due") };
    assert!(store.list()[0].get("last").is_none(), "no result while it runs");
    let hands = Steps { fails: Some(2), ..Default::default() };
    run_steps(&store, &item, &hands).await;
    assert_eq!(hands.done.lock().unwrap().len(), 2);
    let last = store.get(&id).unwrap().last.unwrap();
    assert_eq!((last.result, last.step), (Outcome::Failed, Some(2)));
}

#[test]
fn a_restart_between_the_steps_does_not_run_them_again() {
    let (dir, store, _) = kept(&morning());
    assert_eq!(ran(&tick(&mut Clockwork::default(), &store, at(12, 27, 9, 0), false)), 1);
    // The agent stops here: the steps were never finished.
    drop(store);
    let again = Automations::load(dir.path());
    assert!(tick(&mut Clockwork::default(), &again, at(12, 27, 9, 1), false).is_empty());
    let last = &again.list()[0]["last"];
    assert_eq!((last["result"].as_str(), last.get("step")), (Some("failed"), None));
}

#[test]
fn nothing_runs_when_the_key_cannot_be_written() {
    let (dir, store, _) = kept(&morning());
    // The temporary file cannot be made: every write fails.
    std::fs::create_dir(dir.path().join("automations.json.tmp")).unwrap();
    let mut work = Clockwork::default();
    assert!(tick(&mut work, &store, at(12, 27, 9, 0), false).is_empty());
    assert!(store.items()[0].last.is_none() && store.items()[0].handled.is_empty());
    // The disk is back while it is not too late: it runs.
    std::fs::remove_dir(dir.path().join("automations.json.tmp")).unwrap();
    assert_eq!(ran(&tick(&mut work, &store, at(12, 27, 9, 5), false)), 1);
}

#[test]
fn a_locked_screen_keeps_it_waiting_for_a_quarter_of_an_hour() {
    let reminder = draft(every_day("09:00"), json!([{ "do": "remind", "text": "secret" }]));
    let (_dir, store, _) = kept(&reminder);
    let mut work = Clockwork::default();
    let acts = tick(&mut work, &store, at(12, 27, 9, 0), true);
    assert!(matches!(acts.as_slice(), [Act::Bare { .. }]), "{acts:?}");
    assert!(tick(&mut work, &store, at(12, 27, 9, 5), true).is_empty(), "said once");
    assert_eq!(ran(&tick(&mut work, &store, at(12, 27, 9, 10), false)), 1);

    let (_dir, store, _) = kept(&morning());
    let mut work = Clockwork::default();
    assert!(tick(&mut work, &store, at(12, 27, 9, 0), true).is_empty(), "no reminder, nothing to say");
    assert_eq!(missed(&tick(&mut work, &store, at(12, 27, 10, 0), false)), 1);
}

#[test]
fn a_step_of_another_version_switches_it_off_and_the_file_keeps_it() {
    let dir = tempfile::tempdir().unwrap();
    let file = json!({ "version": 1, "items": [
        { "id": "a", "name": "n", "on": true, "createdAt": "x", "trigger": every_day("09:00"), "steps": [{ "do": "send_mail", "to": "someone" }] },
        { "strange": true },
    ] });
    std::fs::write(dir.path().join("automations.json"), file.to_string()).unwrap();
    let store = Automations::load(dir.path());
    let shown = &store.list()[0];
    assert_eq!((shown["unsupported"].as_bool(), shown["on"].as_bool()), (Some(true), Some(false)));
    assert!(tick(&mut Clockwork::default(), &store, at(12, 27, 9, 0), false).is_empty());
    assert!(store.claim_manual("a", "x").is_err());
    store.upsert(&morning(), &Pc, 0, "x").unwrap();
    let written: Value = serde_json::from_slice(&std::fs::read(dir.path().join("automations.json")).unwrap()).unwrap();
    let text = written.to_string();
    assert!(text.contains("send_mail") && text.contains("\"strange\":true"), "{text}");
}

#[test]
fn a_file_that_cannot_be_read_is_put_aside() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("automations.json"), "{ nonsense").unwrap();
    assert!(Automations::load(dir.path()).list().is_empty());
    assert!(dir.path().join("automations.json.broken").exists());
}

#[test]
fn only_the_six_steps_and_what_is_on_this_pc_are_taken() {
    let ok = |trigger: Value, steps: Value| check(&draft(trigger, steps), &Pc);
    let nine = every_day("09:00");
    assert!(ok(nine.clone(), json!([{ "do": "mode", "modeId": "work" }, { "do": "music_play" }, { "do": "volume", "level": 60 }])).is_ok());
    for bad in [
        json!([]),
        json!([{ "do": "type_text", "text": "x" }]),
        json!([{ "do": "open_app", "app": "cmd" }]),
        json!([{ "do": "mode", "modeId": "none" }]),
        json!([{ "do": "volume", "level": 61 }]),
        json!([{ "do": "remind", "text": "  " }]),
        json!([{ "do": "say", "what": "text", "text": "я".repeat(201) }]),
        json!([{ "do": "music_play" }, { "do": "music_play" }, { "do": "music_play" }, { "do": "music_play" }, { "do": "music_play" }, { "do": "music_play" }]),
    ] {
        assert!(ok(nine.clone(), bad.clone()).is_err(), "{bad}");
    }
    let play = json!([{ "do": "music_play" }]);
    for bad in [
        json!({ "type": "time", "at": "9:00", "days": [1] }),
        json!({ "type": "time", "at": "24:00", "days": [1] }),
        json!({ "type": "time", "at": "09:00", "days": [] }),
        json!({ "type": "audio", "deviceId": "", "deviceName": "x" }),
        json!({ "type": "calendar", "edge": "end", "offsetMin": 121 }),
        json!({ "type": "process_started" }),
    ] {
        assert!(ok(bad.clone(), play.clone()).is_err(), "{bad}");
    }
}

#[test]
fn a_check_now_does_not_make_the_time_fire_again() {
    let (_dir, store, id) = kept(&morning());
    let mut work = Clockwork::default();
    assert_eq!(ran(&tick(&mut work, &store, at(12, 27, 9, 0), false)), 1);
    store.finish(&id, Outcome::Done, None);
    store.claim_manual(&id, "2026-12-27T09:05").unwrap();
    assert!(store.claim_manual(&id, "x").is_err(), "it runs already");
    store.finish(&id, Outcome::Done, None);
    assert!(tick(&mut work, &store, at(12, 27, 9, 6), false).is_empty());
}

#[test]
fn two_moments_of_one_schedule_each_fire_once() {
    let meeting = draft(json!({ "type": "calendar", "edge": "end", "offsetMin": 0 }), json!([{ "do": "remind", "text": "send" }]));
    let (_dir, store, id) = kept(&meeting);
    let both = || vec![Due { id: id.clone(), key: "a".into(), at: at(12, 27, 10, 0) }, Due { id: id.clone(), key: "b".into(), at: at(12, 27, 10, 0) }];
    let mut work = Clockwork::default();
    assert_eq!(ran(&work.tick(&store, &Fixed(0), at(12, 27, 10, 0), false, both())), 2);
    assert!(work.tick(&store, &Fixed(0), at(12, 27, 10, 1), false, both()).is_empty());
}

#[test]
fn the_words_of_a_notice_are_in_every_language() {
    for lang in ["en", "zh", "hi", "es", "ar", "fr", "pt", "ru", "de", "ja", "kk"] {
        for key in ["sched.notify_reminder", "sched.notify_missed", "sched.notify_was_due", "sched.notify_nothing_to_play", "voice.status.weather"] {
            assert!(words::phrase(lang, key).is_some(), "{lang} {key}");
        }
    }
    assert_eq!(words::say("ru", "sched.notify_missed", &[("what", "почта")]).as_deref(), Some("Пропущено: почта"));
}
