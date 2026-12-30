//! M75 (DATA_MODEL.md 25, D-66): schedules and events - "when -> what to do". This module keeps the file
//! `automations.json` and its checks; `clock` says what is due and runs the steps; what a step does is the host's business.
//! There are six steps and no other: nothing that types, sends, deletes or presses.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub mod clock;
pub mod meetings;
pub mod outputs;
pub mod phrase;
pub mod said;
pub mod session;
pub mod words;

pub const MAX_ITEMS: usize = 50;
pub const MAX_NAME: usize = 80;
pub const MAX_STEPS: usize = 5;
pub const MAX_VOLUME: u8 = 60;
pub const MAX_TEXT: usize = 200;
pub const MIN_OFFSET: i32 = -60;
pub const MAX_OFFSET: i32 = 120;
/// How many fired keys are remembered: two meetings that end at once each have their own.
const HANDLED: usize = 40;
const FILE: &str = "automations.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Edge {
    Start,
    End,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Trigger {
    /// `at` is `HH:mm` of the clock of the PC; `days`: 1 = Monday ... 7 = Sunday.
    Time { at: String, days: Vec<u8> },
    Audio {
        #[serde(rename = "deviceId")]
        device_id: String,
        #[serde(rename = "deviceName")]
        device_name: String,
    },
    Calendar {
        edge: Edge,
        #[serde(rename = "offsetMin")]
        offset_min: i32,
        #[serde(rename = "match", default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        once: Option<bool>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum What {
    Weather,
    Brief,
    Text,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Step {
    OpenApp { app: String },
    Mode {
        #[serde(rename = "modeId")]
        mode_id: String,
    },
    MusicPlay,
    Volume { level: u8 },
    Say {
        what: What,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        text: Option<String>,
    },
    Remind { text: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Done,
    Missed,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Last {
    pub key: String,
    /// `YYYY-MM-DDTHH:MM` of the PC.
    pub at: String,
    pub result: Outcome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<u8>,
}

/// One schedule as it is kept. The trigger and the steps stay as they were read: a type of another version of Aisana is
/// not lost when the file is written again.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Automation {
    pub id: String,
    pub name: String,
    pub on: bool,
    pub created_at: String,
    pub trigger: Value,
    pub steps: Vec<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<Last>,
    /// Unix seconds since when the trigger as it is now is on: what was due before is neither run nor "missed".
    #[serde(default)]
    pub armed: i64,
    /// The keys that have fired: each moment fires once, also when another one fired after it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub handled: Vec<String>,
    /// T78.9: it came with a backup of another PC and nobody has looked at it here: off until it is saved or switched on.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub check: bool,
}

impl Automation {
    /// `None`: a trigger or a step of another version, or a time, a day or a volume that cannot be (T76.5): the schedule
    /// is shown as off, to be checked, and never runs.
    pub fn parsed(&self) -> Option<(Trigger, Vec<Step>)> {
        let trigger = serde_json::from_value(self.trigger.clone()).ok()?;
        let steps: Vec<Step> = self.steps.iter().map(|s| serde_json::from_value(s.clone()).ok()).collect::<Option<_>>()?;
        (!steps.is_empty() && steps.len() <= MAX_STEPS && sound(&trigger, &steps)).then_some((trigger, steps))
    }

    /// Whether it may fire: on and understood.
    pub fn live(&self) -> Option<(Trigger, Vec<Step>)> {
        self.parsed().filter(|_| self.on)
    }

    /// What the window gets (`Automation` of `shared/src/automations.ts`).
    fn view(&self, running: bool) -> Value {
        let known = self.parsed().is_some();
        let mut v = json!({ "id": self.id, "name": self.name, "on": self.on && known, "createdAt": self.created_at, "trigger": self.trigger, "steps": self.steps });
        // While it runs, the result is not known yet.
        if let Some(last) = self.last.as_ref().filter(|_| !running) {
            v["last"] = json!(last);
        }
        if !known {
            v["unsupported"] = true.into();
        }
        if self.check {
            v["check"] = true.into();
        }
        v
    }
}

/// T76.5: whether the values are ones `check` could have kept. A hand in the file may have written others.
fn sound(trigger: &Trigger, steps: &[Step]) -> bool {
    let when = match trigger {
        Trigger::Time { at, days } => minutes_of(at).is_some() && !days.is_empty() && days.iter().all(|d| (1..=7).contains(d)),
        Trigger::Calendar { offset_min, .. } => (MIN_OFFSET..=MAX_OFFSET).contains(offset_min),
        Trigger::Audio { .. } => true,
    };
    when && !steps.iter().any(|s| matches!(s, Step::Volume { level } if *level > MAX_VOLUME))
}

/// What the window or the voice asks to keep.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Draft {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub name: String,
    pub on: bool,
    pub trigger: Value,
    pub steps: Vec<Value>,
}

/// What a step may name on this PC. An `Err` says why not.
pub trait Catalog {
    fn app(&self, name: &str) -> Result<(), String>;
    fn mode(&self, name: &str) -> Result<(), String>;
}

/// The trigger and the steps of a draft, checked and in the form they are kept in. The same checks for the window and the voice.
pub fn check(draft: &Draft, catalog: &dyn Catalog) -> Result<(Trigger, Vec<Step>), String> {
    if draft.name.chars().count() > MAX_NAME {
        return Err("The name is too long".into());
    }
    let mut trigger: Trigger = serde_json::from_value(draft.trigger.clone()).map_err(|_| "Unknown kind of trigger".to_string())?;
    match &mut trigger {
        Trigger::Time { at, days } => {
            minutes_of(at).ok_or("The time must be HH:MM")?;
            days.retain(|d| (1..=7).contains(d));
            days.sort_unstable();
            days.dedup();
            if days.is_empty() {
                return Err("Pick at least one day".into());
            }
        }
        Trigger::Audio { device_id, .. } => {
            if device_id.trim().is_empty() {
                return Err("Choose headphones".into());
            }
        }
        Trigger::Calendar { offset_min, title, .. } => {
            if !(MIN_OFFSET..=MAX_OFFSET).contains(offset_min) {
                return Err("The offset must be between -60 and 120 minutes".into());
            }
            *title = title.take().map(|t| t.trim().chars().take(MAX_NAME).collect::<String>()).filter(|t| !t.is_empty());
        }
    }
    if draft.steps.is_empty() {
        return Err("Add at least one step".into());
    }
    if draft.steps.len() > MAX_STEPS {
        return Err("Up to 5 steps".into());
    }
    let mut steps = Vec::new();
    for raw in &draft.steps {
        let step: Step = serde_json::from_value(raw.clone()).map_err(|_| "This step cannot be run by a schedule".to_string())?;
        let text = |t: &str| {
            let t = t.trim();
            match t.chars().count() {
                0 => Err("Enter the text".to_string()),
                n if n > MAX_TEXT => Err("The text is too long".to_string()),
                _ => Ok(t.to_string()),
            }
        };
        steps.push(match step {
            Step::OpenApp { app } => {
                catalog.app(&app)?;
                Step::OpenApp { app }
            }
            Step::Mode { mode_id } => {
                catalog.mode(&mode_id)?;
                Step::Mode { mode_id }
            }
            Step::Volume { level } if level > MAX_VOLUME => return Err("The volume is 0 to 60".into()),
            Step::Say { what: What::Text, text: said } => Step::Say { what: What::Text, text: Some(text(said.as_deref().unwrap_or(""))?) },
            Step::Say { what, .. } => Step::Say { what, text: None },
            Step::Remind { text: said } => Step::Remind { text: text(&said)? },
            other => other,
        });
    }
    Ok((trigger, steps))
}

/// `HH:mm` as minutes of the day.
pub fn minutes_of(at: &str) -> Option<u32> {
    let (h, m) = at.split_once(':')?;
    let two = |s: &str| (s.len() == 2 && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse::<u32>().ok()).flatten();
    let (h, m) = (two(h)?, two(m)?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// Why a fired moment was not taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Claim {
    /// It is gone, or it has fired already.
    No,
    /// The file could not be written: nothing may be run.
    NotSaved(String),
}

#[derive(Default)]
struct Kept {
    items: Vec<Automation>,
    /// Records of the file that could not be read at all: written back as they are.
    foreign: Vec<Value>,
    running: HashSet<String>,
    /// The file is there and could not be read (another program holds it): nothing is written until it is.
    unread: bool,
}

/// The schedules of a file and the records of it that could not be read; `None`: not a file of this version.
pub(crate) fn records(bytes: &[u8]) -> Option<(Vec<Automation>, Vec<Value>)> {
    let file: Value = serde_json::from_slice(bytes).ok()?;
    let (mut items, mut foreign) = (Vec::new(), Vec::new());
    for raw in Some(&file).filter(|f| f["version"] == 1)?["items"].as_array()? {
        match serde_json::from_value::<Automation>(raw.clone()) {
            Ok(mut item) if items.len() < MAX_ITEMS => {
                item.on &= item.parsed().is_some();
                items.push(item);
            }
            _ => foreign.push(raw.clone()),
        }
    }
    Some((items, foreign))
}

fn read_file(dir: &Path) -> Kept {
    let mut kept = Kept::default();
    let path = dir.join(FILE);
    let bytes = match crate::userfile::read(&path) {
        crate::userfile::Read::Bytes(bytes) => bytes,
        crate::userfile::Read::Missing => return kept,
        crate::userfile::Read::Unopened(_) => {
            kept.unread = true;
            return kept;
        }
    };
    match records(&bytes) {
        Some((items, foreign)) => (kept.items, kept.foreign) = (items, foreign),
        // Not a file of this version: it is kept beside, and only then written over.
        None => {
            crate::userfile::keep_broken_copy(&path);
        }
    }
    kept
}

/// The schedules of this PC. Every change is written at once (a temporary file, then rename).
pub struct Automations {
    dir: PathBuf,
    kept: Mutex<Kept>,
    changed: tokio::sync::watch::Sender<u64>,
}

impl Automations {
    pub fn load(dir: &Path) -> Automations {
        let kept = read_file(dir);
        if kept.unread {
            tracing::warn!("automations.json cannot be opened now; it is read later and not written before that");
        }
        Automations { dir: dir.to_path_buf(), kept: Mutex::new(kept), changed: tokio::sync::watch::channel(0).0 }
    }

    /// The records under their lock; a file that could not be read before is tried again.
    fn kept(&self) -> std::sync::MutexGuard<'_, Kept> {
        let mut kept = self.kept.lock().unwrap();
        if kept.unread {
            let again = read_file(&self.dir);
            if !again.unread {
                *kept = again;
                self.touched();
            }
        }
        kept
    }

    /// Whether the file is still to be read.
    pub fn unread(&self) -> bool {
        self.kept().unread
    }
    fn save(&self, kept: &Kept) -> Result<(), String> {
        if kept.unread {
            return Err("automations.json cannot be read now".into());
        }
        let items: Vec<Value> = kept.items.iter().map(|i| json!(i)).chain(kept.foreign.iter().cloned()).collect();
        let bytes = serde_json::to_vec_pretty(&json!({ "version": 1, "items": items })).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        crate::userfile::write(&self.dir.join(FILE), &bytes).map_err(|e| e.to_string())
    }

    /// Wakes when a schedule was added, changed or deleted.
    pub fn subscribe(&self) -> tokio::sync::watch::Receiver<u64> {
        self.changed.subscribe()
    }

    fn touched(&self) {
        self.changed.send_modify(|n| *n += 1);
    }

    /// The schedules for the window, newest first.
    pub fn list(&self) -> Vec<Value> {
        let kept = self.kept();
        kept.items.iter().rev().map(|i| i.view(kept.running.contains(&i.id))).collect()
    }

    pub fn view(&self, id: &str) -> Option<Value> {
        let kept = self.kept();
        kept.items.iter().find(|i| i.id == id).map(|i| i.view(kept.running.contains(id)))
    }

    pub fn items(&self) -> Vec<Automation> {
        self.kept().items.clone()
    }

    pub fn get(&self, id: &str) -> Option<Automation> {
        self.kept().items.iter().find(|i| i.id == id).cloned()
    }

    /// Adds a schedule (no id) or replaces the one of this id. `now`: unix seconds and the clock of the PC.
    pub fn upsert(&self, draft: &Draft, catalog: &dyn Catalog, now: i64, clock: &str) -> Result<Value, String> {
        let (trigger, steps) = check(draft, catalog)?;
        let trigger = json!(trigger);
        let steps: Vec<Value> = steps.iter().map(|s| json!(s)).collect();
        let mut kept = self.kept();
        let before = kept.items.clone();
        let id = match draft.id.as_deref() {
            Some(id) => {
                let item = kept.items.iter_mut().find(|i| i.id == id).ok_or("There is no such schedule")?;
                // A new trigger, or one switched on again, counts from now.
                if item.trigger != trigger || (draft.on && !item.on) {
                    item.armed = now;
                }
                item.name = draft.name.trim().to_string();
                item.on = draft.on;
                item.check = false;
                item.trigger = trigger;
                item.steps = steps;
                item.id.clone()
            }
            None => {
                if kept.items.len() + kept.foreign.len() >= MAX_ITEMS {
                    return Err("There are too many schedules".into());
                }
                let id = new_id();
                kept.items.push(Automation { id: id.clone(), name: draft.name.trim().to_string(), on: draft.on, created_at: clock.to_string(), trigger, steps, last: None, armed: now, handled: Vec::new(), check: false });
                id
            }
        };
        if let Err(e) = self.save(&kept) {
            kept.items = before;
            return Err(format!("Not saved: {e}"));
        }
        let view = kept.items.iter().find(|i| i.id == id).map(|i| i.view(false)).unwrap_or_default();
        drop(kept);
        self.touched();
        Ok(view)
    }

    /// Switches a schedule on or off (the voice); the same rule of "from now" as the window.
    pub fn set_on(&self, id: &str, on: bool, now: i64) -> Result<(), String> {
        let mut kept = self.kept();
        let before = kept.items.clone();
        let item = kept.items.iter_mut().find(|i| i.id == id).ok_or("There is no such schedule")?;
        if on && !item.on {
            item.armed = now;
        }
        item.on = on;
        item.check &= !on;
        if let Err(e) = self.save(&kept) {
            kept.items = before;
            return Err(format!("Not saved: {e}"));
        }
        drop(kept);
        self.touched();
        Ok(())
    }

    /// T78.9: a restored backup takes the place of every schedule.
    pub(crate) fn replace(&self, items: Vec<Automation>, foreign: Vec<Value>) -> Result<(), String> {
        let mut kept = self.kept();
        let before = (std::mem::replace(&mut kept.items, items), std::mem::replace(&mut kept.foreign, foreign));
        if let Err(e) = self.save(&kept) {
            (kept.items, kept.foreign) = before;
            return Err(e);
        }
        drop(kept);
        self.touched();
        Ok(())
    }

    pub fn delete(&self, id: &str) -> Result<(), String> {
        let mut kept = self.kept();
        let before = kept.items.clone();
        kept.items.retain(|i| i.id != id);
        if kept.items.len() == before.len() {
            return Err("There is no such schedule".into());
        }
        if let Err(e) = self.save(&kept) {
            kept.items = before;
            return Err(format!("Not saved: {e}"));
        }
        drop(kept);
        self.touched();
        Ok(())
    }

    /// Takes a fired moment before anything is done: its key is on the disk before the first step, so it runs once at
    /// most. Until the end is told, the result reads "failed": that is what a stop in the middle leaves behind.
    pub fn claim(&self, id: &str, key: &str, clock: &str) -> Result<Automation, Claim> {
        let mut kept = self.kept();
        let at = kept.items.iter().position(|i| i.id == id).ok_or(Claim::No)?;
        if kept.items[at].handled.iter().any(|k| k == key) {
            return Err(Claim::No);
        }
        let running = kept.running.contains(id);
        let before = kept.items[at].clone();
        let item = &mut kept.items[at];
        item.handled.push(key.to_string());
        let extra = item.handled.len().saturating_sub(HANDLED);
        item.handled.drain(..extra);
        // T75.6: it runs already: this moment is spent, or it would start right after.
        if running {
            if let Err(e) = self.save(&kept) {
                kept.items[at] = before;
                return Err(Claim::NotSaved(e));
            }
            return Err(Claim::No);
        }
        item.last = Some(Last { key: key.to_string(), at: clock.to_string(), result: Outcome::Failed, step: None });
        // "Only once" of a calendar trigger: it is off with its first moment.
        if matches!(item.parsed(), Some((Trigger::Calendar { once: Some(true), .. }, _))) {
            item.on = false;
        }
        if let Err(e) = self.save(&kept) {
            kept.items[at] = before;
            return Err(Claim::NotSaved(e));
        }
        kept.running.insert(id.to_string());
        Ok(kept.items[at].clone())
    }

    /// "Check now": the same steps, outside of the trigger. The key of the trigger stays: a check does not make it fire again.
    pub fn claim_manual(&self, id: &str, clock: &str) -> Result<Automation, String> {
        let mut kept = self.kept();
        let at = kept.items.iter().position(|i| i.id == id).ok_or("There is no such schedule")?;
        if kept.items[at].parsed().is_none() {
            return Err("This schedule has a value to check".into());
        }
        if kept.running.contains(id) {
            return Err("This schedule runs already".into());
        }
        let before = kept.items[at].clone();
        let key = before.last.as_ref().map_or_else(|| "manual".to_string(), |l| l.key.clone());
        kept.items[at].last = Some(Last { key, at: clock.to_string(), result: Outcome::Failed, step: None });
        if let Err(e) = self.save(&kept) {
            kept.items[at] = before;
            return Err(format!("Not saved: {e}"));
        }
        kept.running.insert(id.to_string());
        Ok(kept.items[at].clone())
    }

    /// How a claimed run ended.
    pub fn finish(&self, id: &str, result: Outcome, step: Option<u8>) {
        let mut kept = self.kept();
        kept.running.remove(id);
        let Some(last) = kept.items.iter_mut().find(|i| i.id == id).and_then(|i| i.last.as_mut()) else { return };
        last.result = result;
        last.step = step;
        if let Err(e) = self.save(&kept) {
            tracing::warn!("automations: the result is not saved: {e}");
        }
        drop(kept);
        self.touched();
    }
}

fn new_id() -> String {
    format!("sched-{:016x}", rand::random::<u64>())
}

#[cfg(test)]
mod tests;
