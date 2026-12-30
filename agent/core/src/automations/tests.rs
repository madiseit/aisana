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
    acts.iter().filter(|a| matches!(a, Act::Run { .. })).count()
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
    store.finish(&store.items()[0].id, Outcome::Done, None);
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
    let (_dir, store, id) = kept(&morning());
    let mut work = Clockwork::default();
    assert_eq!(ran(&tick(&mut work, &store, at(12, 27, 9, 0), false)), 1);
    store.finish(&id, Outcome::Done, None);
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
    let Some(Act::Run { item, .. }) = tick(&mut Clockwork::default(), &store, at(12, 27, 9, 0), false).pop() else { panic!("due") };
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
    // The file cannot be written over: every write fails.
    std::fs::remove_file(dir.path().join("automations.json")).unwrap();
    std::fs::create_dir(dir.path().join("automations.json")).unwrap();
    let mut work = Clockwork::default();
    assert!(tick(&mut work, &store, at(12, 27, 9, 0), false).is_empty());
    assert!(store.items()[0].last.is_none() && store.items()[0].handled.is_empty());
    // The disk is back while it is not too late: it runs.
    std::fs::remove_dir(dir.path().join("automations.json")).unwrap();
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

/// T76.5: a time, a day or a volume that cannot be: that schedule is off, to be checked, and the others go on.
#[test]
fn t765_a_wrong_value_switches_one_schedule_off_and_the_file_stays() {
    let dir = tempfile::tempdir().unwrap();
    let item = |id: &str, trigger: Value, steps: Value| json!({ "id": id, "name": id, "on": true, "createdAt": "x", "trigger": trigger, "steps": steps });
    let music = json!([{ "do": "music_play" }]);
    let file = json!({ "version": 1, "items": [
        item("good", every_day("09:00"), music.clone()),
        item("time", every_day("25:00"), music.clone()),
        item("short time", every_day("9:00"), music.clone()),
        item("day", json!({ "type": "time", "at": "09:00", "days": [1, 9] }), music.clone()),
        item("no days", json!({ "type": "time", "at": "09:00", "days": [] }), music.clone()),
        item("loud", every_day("09:00"), json!([{ "do": "volume", "level": 100 }])),
        item("offset", json!({ "type": "calendar", "edge": "start", "offsetMin": 5000 }), music.clone()),
    ] })
    .to_string();
    std::fs::write(dir.path().join("automations.json"), &file).unwrap();
    let store = Automations::load(dir.path());
    let shown: Vec<(String, bool, bool)> = store.list().iter().rev().map(|i| (i["id"].as_str().unwrap().to_string(), i["on"].as_bool().unwrap(), i["unsupported"].as_bool().unwrap_or(false))).collect();
    assert_eq!(shown[0], ("good".to_string(), true, false));
    assert_eq!(shown.len(), 7);
    assert!(shown[1..].iter().all(|(_, on, check)| !on && *check), "{shown:?}");
    assert_eq!(store.items().iter().filter(|i| i.live().is_some()).count(), 1);
    assert_eq!(ran(&tick(&mut Clockwork::default(), &store, at(12, 27, 9, 0), false)), 1, "the good one runs");
    assert!(store.claim_manual("loud", "x").is_err());
    let (dir, file) = (tempfile::tempdir().unwrap(), file);
    std::fs::write(dir.path().join("automations.json"), &file).unwrap();
    let _ = Automations::load(dir.path()).list();
    assert_eq!(std::fs::read_to_string(dir.path().join("automations.json")).unwrap(), file, "reading writes nothing");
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
    let both = || vec![Due { id: id.clone(), key: "a".into(), at: at(12, 27, 10, 0), as_of: None }, Due { id: id.clone(), key: "b".into(), at: at(12, 27, 10, 0), as_of: None }];
    let mut work = Clockwork::default();
    // T75.6: they come at once: the steps run once, and the second moment is spent with it.
    assert_eq!(ran(&work.tick(&store, &Fixed(0), at(12, 27, 10, 0), false, both())), 1);
    store.finish(&id, Outcome::Done, None);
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

// ---- T75.2: meetings and headphones ----

use super::meetings;
use super::outputs::{may_resume, Plugs};
use std::collections::HashSet;

fn calendar(events: &str) -> crate::calendar::Calendar {
    crate::calendar::parse(&format!("BEGIN:VCALENDAR\n{events}END:VCALENDAR\n")).unwrap()
}

/// A meeting of 27 December (UTC): `from` and `to` as `HHMM`.
fn meeting(uid: &str, title: &str, from: &str, to: &str) -> String {
    format!("BEGIN:VEVENT\nUID:{uid}\nSUMMARY:{title}\nDTSTART:20261227T{from}00Z\nDTEND:20261227T{to}00Z\nEND:VEVENT\n")
}

fn after_meetings(edge: &str, offset: i64, more: Value) -> Draft {
    let mut trigger = json!({ "type": "calendar", "edge": edge, "offsetMin": offset });
    for (k, v) in more.as_object().unwrap() {
        trigger[k] = v.clone();
    }
    draft(trigger, json!([{ "do": "remind", "text": "send the notes" }]))
}

fn moments(store: &Automations, calendar: &crate::calendar::Calendar, now: i64) -> Vec<Due> {
    meetings::due(&store.items(), calendar, &Fixed(0), now, now)
}

#[test]
fn a_meeting_that_ends_is_one_moment() {
    let (_dir, store, _) = kept(&after_meetings("end", 0, json!({})));
    let day = calendar(&meeting("one", "Sync", "0930", "1000"));
    assert!(moments(&store, &day, at(12, 27, 9, 59)).is_empty());
    let due = moments(&store, &day, at(12, 27, 10, 0));
    assert_eq!((due.len(), due[0].at, due[0].as_of), (1, at(12, 27, 10, 0), None));
    let mut work = Clockwork::default();
    assert_eq!(ran(&work.tick(&store, &Fixed(0), at(12, 27, 10, 0), false, due)), 1);
    assert!(moments(&store, &day, at(12, 27, 10, 1)).is_empty());
    assert_eq!(meetings::next(&store.items(), &day, &Fixed(0), at(12, 27, 9, 0)), Some(at(12, 27, 10, 0)));
}

#[test]
fn a_moved_meeting_moves_the_moment_and_a_cancelled_one_takes_it_away() {
    let (_dir, store, _) = kept(&after_meetings("end", 0, json!({})));
    let series = "BEGIN:VEVENT\nUID:daily\nSUMMARY:Standup\nDTSTART:20261226T090000Z\nDTEND:20261226T100000Z\nRRULE:FREQ=DAILY\nEND:VEVENT\n";
    let other = |body: &str| format!("{series}BEGIN:VEVENT\nUID:daily\nSUMMARY:Standup\nRECURRENCE-ID:20261227T090000Z\n{body}END:VEVENT\n");
    let moved = calendar(&other("DTSTART:20261227T110000Z\nDTEND:20261227T120000Z\n"));
    assert!(moments(&store, &moved, at(12, 27, 10, 0)).is_empty());
    assert_eq!(moments(&store, &moved, at(12, 27, 12, 0)).len(), 1);
    let cancelled = calendar(&other("DTSTART:20261227T090000Z\nDTEND:20261227T100000Z\nSTATUS:CANCELLED\n"));
    assert!(moments(&store, &cancelled, at(12, 27, 10, 0)).is_empty());

    // Cancelled while it waited for the screen to be unlocked.
    let mut work = Clockwork::default();
    let plain = calendar(series);
    work.tick(&store, &Fixed(0), at(12, 27, 10, 0), true, moments(&store, &plain, at(12, 27, 10, 0)));
    assert!(work.tick(&store, &Fixed(0), at(12, 27, 10, 5), false, moments(&store, &cancelled, at(12, 27, 10, 5))).is_empty());
}

#[test]
fn every_meeting_of_the_file_counts_also_beyond_the_list() {
    let (_dir, store, _) = kept(&after_meetings("end", 0, json!({})));
    let many: String = (0..25).map(|i| meeting(&format!("m{i}"), "Sync", "0900", "1000")).collect();
    let day = calendar(&many);
    assert!(day.upcoming(at(12, 27, 8, 0), &Fixed(0)).0.len() < 25, "the tile shows fewer");
    let due = moments(&store, &day, at(12, 27, 10, 0));
    assert_eq!(due.len(), 25);
    assert_eq!(due.iter().map(|d| &d.key).collect::<HashSet<_>>().len(), 25);
}

#[test]
fn whole_days_are_left_out_and_the_title_and_the_offset_are_kept_to() {
    let (_dir, store, _) = kept(&after_meetings("start", -5, json!({ "match": "sync" })));
    let day = calendar(&format!(
        "BEGIN:VEVENT\nUID:whole\nSUMMARY:Sync day\nDTSTART;VALUE=DATE:20261227\nEND:VEVENT\n{}{}",
        meeting("a", "Weekly SYNC", "1100", "1200"),
        meeting("b", "Lunch", "1100", "1200")
    ));
    assert_eq!(moments(&store, &day, at(12, 27, 10, 55)).len(), 1);
    assert_eq!(moments(&store, &day, at(12, 27, 10, 55))[0].at, at(12, 27, 10, 55));
}

#[test]
fn old_data_is_marked_and_only_once_switches_it_off() {
    let (_dir, store, id) = kept(&after_meetings("end", 0, json!({ "once": true })));
    let day = calendar(&format!("{}{}", meeting("a", "One", "0900", "1000"), meeting("b", "Two", "0900", "1000")));
    let due = meetings::due(&store.items(), &day, &Fixed(0), at(12, 27, 10, 0), at(12, 27, 8, 0));
    assert_eq!(due[0].as_of, Some(at(12, 27, 8, 0)));
    let acts = Clockwork::default().tick(&store, &Fixed(0), at(12, 27, 10, 0), false, due);
    assert_eq!(ran(&acts), 1);
    assert!(!store.get(&id).unwrap().on);
}

fn connected(ids: &[&str]) -> HashSet<String> {
    ids.iter().map(|s| s.to_string()).collect()
}

fn told(plugs: &mut Plugs, now: i64) -> Vec<String> {
    plugs.due(now).into_iter().map(|p| p.0).collect()
}

#[test]
fn what_is_connected_at_the_start_is_no_event() {
    let mut plugs = Plugs::start(&connected(&["head"]));
    plugs.seen(&connected(&["head"]), 10_000);
    assert!(told(&mut plugs, 100_000).is_empty());
}

/// A screen that is locked for the first `locked` looks; what was done, and how often the wait was told.
struct Screen {
    locked: Mutex<u32>,
    patience: std::time::Duration,
    done: Mutex<Vec<Step>>,
    held: Mutex<u32>,
}

impl Screen {
    fn new(locked: u32, patience_secs: u64) -> Screen {
        Screen { locked: Mutex::new(locked), patience: std::time::Duration::from_secs(patience_secs), done: Mutex::default(), held: Mutex::default() }
    }
}

impl Hands for Screen {
    fn step<'a>(&'a self, step: &'a Step, _: &'a Trigger) -> Doing<'a> {
        Box::pin(async move {
            self.done.lock().unwrap().push(step.clone());
            Ok(())
        })
    }
    fn locked(&self) -> bool {
        let mut left = self.locked.lock().unwrap();
        let locked = *left > 0;
        *left = left.saturating_sub(1);
        locked
    }
    fn held(&self) {
        *self.held.lock().unwrap() += 1;
    }
    fn patience(&self) -> std::time::Duration {
        self.patience
    }
}

#[tokio::test]
async fn t756_a_step_waits_for_the_screen_and_is_not_done_on_a_locked_one() {
    let two = draft(every_day("09:00"), json!([{ "do": "open_app", "app": "Outlook" }, { "do": "remind", "text": "tea" }]));
    let (_dir, store, id) = kept(&two);
    // Locked for two looks: the steps come after.
    let item = store.claim(&id, "k1", "2026-12-27T09:00").unwrap();
    let screen = Screen::new(2, 60);
    run_steps(&store, &item, &screen).await;
    assert_eq!(screen.done.lock().unwrap().len(), 2);
    assert_eq!(store.items()[0].last.as_ref().unwrap().result, Outcome::Done);
    // Locked longer than the patience: the program is not opened.
    let item = store.claim(&id, "k2", "2026-12-27T09:01").unwrap();
    let screen = Screen::new(1_000, 0);
    run_steps(&store, &item, &screen).await;
    assert!(screen.done.lock().unwrap().is_empty());
    let last = store.items()[0].last.clone().unwrap();
    assert_eq!((last.result, last.step), (Outcome::Failed, Some(1)));
}

#[tokio::test]
async fn t756_a_reminder_waits_for_the_screen_and_says_that_it_waits() {
    let (_dir, store, id) = kept(&draft(every_day("09:00"), json!([{ "do": "remind", "text": "tea" }])));
    let item = store.claim(&id, "k1", "2026-12-27T09:00").unwrap();
    let screen = Screen::new(2, 0);
    run_steps(&store, &item, &screen).await;
    assert_eq!((screen.done.lock().unwrap().len(), *screen.held.lock().unwrap()), (1, 1));
}

#[test]
fn t756_a_screen_windows_does_not_tell_about_counts_as_locked() {
    use super::session::locked_by;
    assert!(locked_by(None) && locked_by(Some(0)) && locked_by(Some(-1)));
    assert!(!locked_by(Some(1)));
}

#[cfg(windows)]
#[test]
fn t756_a_file_that_is_held_at_the_start_is_read_later_and_never_written_over() {
    use std::os::windows::fs::OpenOptionsExt;
    let (dir, store, first) = kept(&morning());
    drop(store);
    let path = dir.path().join("automations.json");
    let before = std::fs::read(&path).unwrap();
    let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&path).unwrap();
    let store = Automations::load(dir.path());
    assert!(store.items().is_empty());
    assert!(store.upsert(&morning(), &Pc, at(12, 26, 12, 0), "2026-12-26T12:00").is_err());
    drop(held);
    assert_eq!(std::fs::read(&path).unwrap(), before);
    assert_eq!(store.items().iter().map(|i| i.id.clone()).collect::<Vec<_>>(), [first]);
    store.upsert(&morning(), &Pc, at(12, 26, 12, 0), "2026-12-26T12:00").unwrap();
    assert_eq!(Automations::load(dir.path()).items().len(), 2);
}

#[test]
fn t756_nothing_starts_a_schedule_while_it_runs() {
    let (_dir, store, id) = kept(&morning());
    store.claim(&id, "k1", "2026-12-27T09:00").unwrap();
    assert_eq!(store.claim(&id, "k2", "2026-12-27T09:00"), Err(Claim::No));
    assert!(store.claim_manual(&id, "2026-12-27T09:00").is_err());
    store.finish(&id, Outcome::Done, None);
    // The moment that came while it ran is spent: it does not fire afterwards.
    assert_eq!(store.claim(&id, "k2", "2026-12-27T09:00"), Err(Claim::No));
    assert!(store.claim(&id, "k3", "2026-12-27T09:02").is_ok());
}

#[test]
fn headphones_count_after_two_seconds_once_and_at_most_once_a_minute() {
    let mut plugs = Plugs::start(&connected(&[]));
    // A contact that does not hold.
    plugs.seen(&connected(&["head"]), 1_000);
    assert!(told(&mut plugs, 2_000).is_empty());
    assert_eq!(plugs.settles_in(2_000), Some(1_000));
    plugs.seen(&connected(&[]), 2_500);
    assert!(told(&mut plugs, 5_000).is_empty());
    plugs.seen(&connected(&["head"]), 10_000);
    assert_eq!(plugs.due(12_000), [("head".to_string(), 10_000)]);
    plugs.seen(&connected(&["head"]), 20_000);
    assert!(told(&mut plugs, 30_000).is_empty(), "once until it is gone");
    plugs.seen(&connected(&[]), 31_000);
    plugs.seen(&connected(&["head"]), 40_000);
    assert!(told(&mut plugs, 45_000).is_empty(), "not within a minute");
    assert!(told(&mut plugs, 80_000).is_empty(), "and not later for the same connection");
    plugs.seen(&connected(&[]), 90_000);
    plugs.seen(&connected(&["head"]), 100_000);
    assert_eq!(told(&mut plugs, 103_000), ["head"]);
}

#[test]
fn music_starts_only_into_the_headphones_and_a_playing_one_is_left_alone() {
    assert!(may_resume(Some("head"), Some("head"), false));
    assert!(!may_resume(Some("head"), Some("speakers"), false));
    assert!(!may_resume(Some("head"), None, false));
    assert!(!may_resume(Some("head"), Some("head"), true));
    assert!(may_resume(None, None, false));
}
