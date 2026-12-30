//! T78.9: the part of a backup that the person told Aisana: reminders, lists, schedules, alarms, timers and memory.
//!
//! A copy takes the place of what is here, one kind at a time: a kind the copy does not have stays. What time has made
//! useless is not brought back: a reminder of the past does not ring again, an alarm or a timer that has ended is left out,
//! and when nothing of them is left, the ones of this PC stay. A schedule that comes from another PC is off, to be checked.

use std::collections::HashSet;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::present;
use crate::agent::Agent;
use crate::assistant::{self, List, Local, Reminder};
use crate::automations::{self, Automation};
use crate::voice::extra::{Alarm, MAX_ALARMS, MAX_ALARM_LABEL};
use crate::voice::memory::{Fact, MAX_FACTS, MAX_FACT_CHARS};
use crate::voice::timers::{Timer, MAX_LABEL, MAX_SECS, MAX_TIMERS};

const NAMES: [&str; 6] = ["reminders.json", "lists.json", "automations.json", "alarms.json", "timers.json", "memory.json"];
/// An alarm is always for the next 24 hours; the rest is for a clock that was moved.
const ALARM_AHEAD_MS: u64 = 2 * 86_400_000;

/// How many of a kind the copy brings, and how many there are now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DataChange {
    /// `reminders`, `lists`, `schedules`, `alarms`, `timers` or `memory`.
    pub kind: &'static str,
    pub count: usize,
    pub now: usize,
    /// The schedules come from another PC and are restored switched off.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Reminders {
    reminders: Vec<Reminder>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Lists {
    lists: Vec<List>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Facts {
    facts: Vec<Fact>,
}

/// The schedules, and the records only another version of Aisana understands.
type Schedules = (Vec<Automation>, Vec<Value>);

/// `None`: the copy does not have the kind.
#[derive(Default)]
pub(super) struct Data {
    reminders: Option<Vec<Reminder>>,
    lists: Option<Vec<List>>,
    schedules: Option<Schedules>,
    alarms: Option<Vec<Alarm>>,
    timers: Option<Vec<Timer>>,
    memory: Option<Vec<Fact>>,
}

/// Tells this PC from another one: a hash of the number Windows gave this installation, which cannot be read back from it.
pub(super) fn pc() -> Option<String> {
    let guid = machine_guid()?;
    let hash = Sha256::digest(format!("aisana-backup-pc:{guid}").as_bytes());
    Some(hash.iter().take(8).map(|b| format!("{b:02x}")).collect())
}

#[cfg(windows)]
fn machine_guid() -> Option<String> {
    use windows::core::w;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    let mut buf = [0u16; 64];
    let mut bytes = std::mem::size_of_val(&buf) as u32;
    // SAFETY: `buf` and `bytes` live for the call and match each other.
    let read = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, w!(r"SOFTWARE\Microsoft\Cryptography"), w!("MachineGuid"), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut bytes)) };
    let len = buf.iter().position(|c| *c == 0)?;
    (read.is_ok() && len > 0).then(|| String::from_utf16_lossy(&buf[..len]))
}

#[cfg(not(windows))]
fn machine_guid() -> Option<String> {
    None
}

/// The files for a new copy, as they are on the disk: every change of them is written at once. A spoiled one is left out.
pub(super) fn files(dir: &Path) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut out = Vec::new();
    for name in NAMES {
        let Some(bytes) = present(dir, name)? else { continue };
        match Data::parse(|n| (n == name).then_some(bytes.as_slice())) {
            Ok(_) => out.push((name.to_string(), bytes)),
            Err(e) => tracing::warn!("not in the backup: {e}"),
        }
    }
    Ok(out)
}

/// One line of at most `max` characters; `None` when nothing is left of it.
fn line(text: &str, max: usize) -> Option<String> {
    let text: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let text: String = text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(max).collect();
    (!text.is_empty()).then_some(text)
}

/// Ids are the names the windows and the phone use: plain, and each once.
#[derive(Default)]
struct Ids(HashSet<String>);

impl Ids {
    fn keep(&mut self, id: &mut String) {
        let plain = !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        if !plain || self.0.contains(id) {
            *id = format!("{:016x}", rand::random::<u64>());
        }
        self.0.insert(id.clone());
    }
}

fn reminders(list: Vec<Reminder>, now: &Local) -> Vec<Reminder> {
    let mut ids = Ids::default();
    list.into_iter()
        .filter_map(|mut r| {
            r.text = line(&r.text, assistant::MAX_TEXT)?;
            let at = Local::parse_iso(&r.at)?;
            // It was told when its time came, or it is too late for it: nothing rings the moment a copy is restored.
            if !r.done && at.minutes() <= now.minutes() {
                match r.repeat {
                    Some(repeat) => r.at = assistant::occurrence_after(&at, repeat, now, false).iso(),
                    None => r.done = true,
                }
            }
            ids.keep(&mut r.id);
            Some(r)
        })
        .take(assistant::MAX_REMINDERS)
        .collect()
}

fn lists(list: Vec<List>) -> Vec<List> {
    let mut ids = Ids::default();
    list.into_iter()
        .filter_map(|mut l| {
            l.name = line(&l.name, assistant::MAX_TEXT)?;
            ids.keep(&mut l.id);
            let mut inner = Ids::default();
            l.items.retain_mut(|i| match line(&i.text, assistant::MAX_TEXT) {
                Some(text) => {
                    i.text = text;
                    inner.keep(&mut i.id);
                    true
                }
                None => false,
            });
            l.items.truncate(assistant::MAX_ITEMS);
            Some(l)
        })
        .take(assistant::MAX_LISTS)
        .collect()
}

fn alarms(list: Vec<Alarm>, now_ms: u64) -> Vec<Alarm> {
    let mut list: Vec<Alarm> = list
        .into_iter()
        .filter(|a| a.at > now_ms && a.at <= now_ms + ALARM_AHEAD_MS && a.hour < 24 && a.minute < 60)
        .map(|a| Alarm { label: a.label.as_deref().and_then(|l| line(l, MAX_ALARM_LABEL)), ..a })
        .take(MAX_ALARMS)
        .collect();
    list.sort_by_key(|a| a.at);
    list
}

fn timers(list: Vec<Timer>, now_ms: u64) -> Vec<Timer> {
    let mut ids = Ids::default();
    let mut list: Vec<Timer> = list
        .into_iter()
        .filter(|t| t.done_at.is_none() && t.ends_at > now_ms && t.ends_at <= now_ms + MAX_SECS * 1000 && (1..=MAX_SECS).contains(&t.total_sec))
        .map(|mut t| {
            ids.keep(&mut t.id);
            t.label = t.label.as_deref().and_then(|l| line(l, MAX_LABEL));
            t
        })
        .take(MAX_TIMERS)
        .collect();
    list.sort_by_key(|t| t.ends_at);
    list
}

fn memory(list: Vec<Fact>) -> Vec<Fact> {
    let mut ids = Ids::default();
    list.into_iter()
        .filter_map(|mut f| {
            f.text = line(&f.text, MAX_FACT_CHARS)?;
            ids.keep(&mut f.id);
            Some(f)
        })
        .take(MAX_FACTS)
        .collect()
}

/// `now`: unix seconds. What was due before the restoring is neither run nor told as missed.
fn schedules((mut items, foreign): Schedules, now: i64, same_pc: bool) -> Schedules {
    let mut ids = Ids::default();
    for item in &mut items {
        ids.keep(&mut item.id);
        item.name = line(&item.name, automations::MAX_NAME).unwrap_or_default();
        item.armed = now;
        if !same_pc {
            (item.on, item.last, item.check) = (false, None, true);
            item.handled.clear();
        }
    }
    (items, foreign)
}

/// What a person sees of the schedules; when they last ran does not make two copies different.
fn shown((items, foreign): &Schedules) -> Value {
    json!([items.iter().map(|i| json!([i.id, i.name, i.on, i.check, i.trigger, i.steps])).collect::<Vec<_>>(), foreign])
}

impl Data {
    pub(super) fn parse<'a>(find: impl Fn(&str) -> Option<&'a [u8]>) -> Result<Data, String> {
        fn part<T: serde::de::DeserializeOwned>(name: &str, bytes: Option<&[u8]>) -> Result<Option<T>, String> {
            bytes.map(|b| super::parse(name, b)).transpose()
        }
        Ok(Data {
            reminders: part::<Reminders>("reminders.json", find("reminders.json"))?.map(|f| f.reminders),
            lists: part::<Lists>("lists.json", find("lists.json"))?.map(|f| f.lists),
            schedules: find("automations.json").map(|b| automations::records(b).ok_or("automations.json: not the schedules of Aisana")).transpose()?,
            alarms: part("alarms.json", find("alarms.json"))?,
            timers: part("timers.json", find("timers.json"))?,
            memory: part::<Facts>("memory.json", find("memory.json"))?.map(|f| f.facts),
        })
    }

    /// Only what differs from the state of this PC, ready to be written, and the numbers for the question.
    pub(super) fn to_restore(self, dir: &Path, same_pc: bool) -> Result<(Data, Vec<DataChange>), String> {
        let (now, unix) = (Local::now(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default());
        self.at(dir, same_pc, &now, unix.as_millis() as u64)
    }

    fn at(self, dir: &Path, same_pc: bool, now: &Local, now_ms: u64) -> Result<(Data, Vec<DataChange>), String> {
        let here = files(dir)?;
        let here = Data::parse(|name| here.iter().find(|(n, _)| n == name).map(|(_, b)| b.as_slice()))?;
        let mut told = Vec::new();
        fn pick<T: PartialEq>(told: &mut Vec<DataChange>, kind: &'static str, copy: Option<Vec<T>>, here: Option<Vec<T>>, clean: impl Fn(Vec<T>) -> Vec<T>, keep_empty: bool) -> Option<Vec<T>> {
            let (copy, here) = (clean(copy?), clean(here.unwrap_or_default()));
            if copy == here || (copy.is_empty() && !keep_empty) {
                return None;
            }
            told.push(DataChange { kind, count: copy.len(), now: here.len(), off: false });
            Some(copy)
        }
        let reminders = pick(&mut told, "reminders", self.reminders, here.reminders, |l| reminders(l, now), true);
        let lists = pick(&mut told, "lists", self.lists, here.lists, lists, true);
        let secs = (now_ms / 1000) as i64;
        let schedules = self.schedules.and_then(|copy| {
            let (copy, here) = (schedules(copy, secs, same_pc), schedules(here.schedules.unwrap_or_default(), secs, true));
            (shown(&copy) != shown(&here)).then(|| {
                told.push(DataChange { kind: "schedules", count: copy.0.len(), now: here.0.len(), off: !same_pc });
                copy
            })
        });
        let alarms = pick(&mut told, "alarms", self.alarms, here.alarms, |l| alarms(l, now_ms), false);
        let timers = pick(&mut told, "timers", self.timers, here.timers, |l| timers(l, now_ms), false);
        let memory = pick(&mut told, "memory", self.memory, here.memory, memory, true);
        Ok((Data { reminders, lists, schedules, alarms, timers, memory }, told))
    }

    /// Hands every kind to its keeper. The alarms and timers are written to their files, and returned for the voice control
    /// that runs with them; `Err`: what was not restored, and why.
    #[allow(clippy::type_complexity)]
    pub(super) fn write(self, agent: &Agent) -> Result<(Option<Vec<Alarm>>, Option<Vec<Timer>>), (&'static str, String)> {
        fn file<T: Serialize>(dir: &Path, name: &'static str, list: &Option<Vec<T>>) -> Result<(), (&'static str, String)> {
            let Some(list) = list else { return Ok(()) };
            let path = dir.join(name);
            crate::userfile::read_again(&path);
            crate::config::save_json_atomic(&path, list).map_err(|e| (name, e.to_string()))
        }
        if let Some(list) = self.reminders {
            agent.assistant().replace_reminders(list).map_err(|e| ("reminders.json", e))?;
        }
        if let Some(list) = self.lists {
            agent.assistant().replace_lists(list).map_err(|e| ("lists.json", e))?;
        }
        if let Some((items, foreign)) = self.schedules {
            agent.automations().replace(items, foreign).map_err(|e| ("automations.json", e))?;
        }
        if let Some(list) = self.memory {
            agent.memory().replace(list).map_err(|e| ("memory.json", e))?;
        }
        file(agent.config_dir(), "alarms.json", &self.alarms)?;
        file(agent.config_dir(), "timers.json", &self.timers)?;
        Ok((self.alarms, self.timers))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: u64 = 3_600_000;

    fn copy(files: &[(&str, Value)]) -> Data {
        let files: Vec<(String, Vec<u8>)> = files.iter().map(|(n, v)| (n.to_string(), v.to_string().into_bytes())).collect();
        Data::parse(|name| files.iter().find(|(n, _)| n == name).map(|(_, b)| b.as_slice())).unwrap()
    }

    fn noon() -> Local {
        Local::parse_iso("2026-12-30T12:00").unwrap()
    }

    #[test]
    fn t789_nothing_of_the_past_rings_when_a_copy_is_restored() {
        let dir = tempfile::tempdir().unwrap();
        let now_ms = 1_000 * HOUR;
        std::fs::write(dir.path().join("alarms.json"), json!([{ "at": now_ms + HOUR, "hour": 13, "minute": 0 }]).to_string()).unwrap();
        let data = copy(&[
            ("reminders.json", json!({ "reminders": [
                { "id": "a", "text": "last week", "at": "2026-12-23T09:00", "done": false },
                { "id": "b", "text": "every day", "at": "2026-12-23T09:00", "done": false, "repeat": "daily" },
                { "id": "c", "text": "tomorrow", "at": "2026-12-31T09:00", "done": false },
                { "id": "c", "text": "no such time", "at": "soon", "done": false },
            ] })),
            ("alarms.json", json!([{ "at": now_ms - HOUR, "hour": 11, "minute": 0 }])),
            ("timers.json", json!([{ "id": "t", "totalSec": 60, "endsAt": now_ms - 1 }, { "id": "u", "label": "tea", "totalSec": 7200, "endsAt": now_ms + HOUR }])),
        ]);
        let (data, told) = data.at(dir.path(), true, &noon(), now_ms).unwrap();
        let reminders: Vec<(String, String, bool)> = data.reminders.unwrap().into_iter().map(|r| (r.text, r.at, r.done)).collect();
        assert_eq!(
            reminders,
            [("last week".into(), "2026-12-23T09:00".into(), true), ("every day".into(), "2026-12-31T09:00".into(), false), ("tomorrow".into(), "2026-12-31T09:00".to_string(), false)]
        );
        assert!(data.alarms.is_none(), "the only alarm of the copy has rung: the one of this PC stays");
        assert_eq!(data.timers.unwrap().iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["u"]);
        assert_eq!(told.iter().map(|d| (d.kind, d.count, d.now)).collect::<Vec<_>>(), [("reminders", 3, 0), ("timers", 1, 0)]);
        assert!(data.lists.is_none() && data.memory.is_none() && data.schedules.is_none(), "not in the copy, not touched");
    }

    #[test]
    fn t789_a_schedule_of_another_pc_is_off_and_marked() {
        let dir = tempfile::tempdir().unwrap();
        let file = json!({ "version": 1, "items": [
            { "id": "s1", "name": "Morning", "on": true, "createdAt": "2026-12-01T08:00", "trigger": { "type": "time", "at": "09:00", "days": [1] }, "steps": [{ "do": "music_play" }], "last": { "key": "k", "at": "2026-12-28T09:00", "result": "done" }, "handled": ["k"] },
            { "from": "a later version" },
        ] });
        let (data, told) = copy(&[("automations.json", file.clone())]).at(dir.path(), false, &noon(), HOUR).unwrap();
        let (items, foreign) = data.schedules.unwrap();
        assert_eq!((items[0].on, items[0].check, items[0].last.is_none(), items[0].handled.len(), items[0].armed), (false, true, true, 0, 3600));
        assert_eq!((told[0].kind, told[0].count, told[0].off, foreign.len()), ("schedules", 1, true, 1));

        let (data, told) = copy(&[("automations.json", file.clone())]).at(dir.path(), true, &noon(), HOUR).unwrap();
        let (items, _) = data.schedules.unwrap();
        assert_eq!((items[0].on, items[0].check, items[0].armed, told[0].off), (true, false, 3600, false), "the same PC: as it was, from now on");

        std::fs::write(dir.path().join("automations.json"), file.to_string()).unwrap();
        let (data, told) = copy(&[("automations.json", file)]).at(dir.path(), true, &noon(), HOUR).unwrap();
        assert!(data.schedules.is_none() && told.is_empty(), "the same schedules are not a change");
    }

    #[test]
    fn t789_a_foreign_file_brings_no_odd_ids_and_no_endless_text() {
        let items: Vec<Value> = (0..300).map(|_| json!({ "id": "../x", "text": "y".repeat(500), "done": false })).collect();
        let dir = tempfile::tempdir().unwrap();
        let (data, _) = copy(&[("lists.json", json!({ "lists": [{ "id": "", "name": " to\n buy ", "items": items }, { "id": "l", "name": "  ", "items": [] }] }))]).at(dir.path(), false, &noon(), HOUR).unwrap();
        let lists = data.lists.unwrap();
        assert_eq!((lists.len(), lists[0].name.as_str(), lists[0].id.len(), lists[0].items.len()), (1, "to buy", 16, assistant::MAX_ITEMS));
        assert_eq!(lists[0].items[0].text.chars().count(), assistant::MAX_TEXT);
        assert_eq!(lists[0].items.iter().map(|i| &i.id).collect::<HashSet<_>>().len(), assistant::MAX_ITEMS);
    }

    #[test]
    fn t789_a_spoiled_or_missing_file_is_not_in_a_copy() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("lists.json"), "{").unwrap();
        std::fs::write(dir.path().join("memory.json"), r#"{"facts":[]}"#).unwrap();
        assert_eq!(files(dir.path()).unwrap().into_iter().map(|(n, _)| n).collect::<Vec<_>>(), ["memory.json"]);
    }
}
