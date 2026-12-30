//! T78.1: the timers by voice: what a phrase about them means, and the book of the running ones (`timers.json`). The book
//! holds the time each timer ends, not a wait for it, so that it outlives a restart of Aisana and a sleep of the PC.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::matcher::tokens;

pub const MIN_SECS: u64 = 5;
pub const MAX_SECS: u64 = 86_400;
/// At most this many timers run at once: a model or a speaker cannot pile them up without limit.
pub const MAX_TIMERS: usize = 10;
pub const MAX_LABEL: usize = 60;
/// A finished timer stays in the list this long, so that a window can show it and give it another minute.
const DONE_KEPT_MS: u64 = 60_000;
/// More words than this left over are not the name of a timer: the phrase is about something else.
const NAME_WORDS: usize = 4;
const FILE: &str = "timers.json";

/// A running timer as the rules of the phrases see it.
#[derive(Debug, Clone, PartialEq)]
pub struct Running {
    pub id: String,
    pub label: Option<String>,
    pub total_sec: u64,
    /// Unix time, milliseconds.
    pub ends_at: u64,
}

/// What is asked of the timers.
#[derive(Debug, Clone, PartialEq)]
pub enum TimerOp {
    Set { seconds: u32, label: Option<String> },
    /// Which run, or how long is left of the named one.
    List { label: Option<String> },
    /// `id`: the one meant, when the PC knows which.
    Add { seconds: u32, id: Option<String>, label: Option<String> },
    Cancel { id: Option<String>, label: Option<String> },
    CancelAll,
}

impl TimerOp {
    /// The same about this very timer.
    pub fn of(&self, timer: &str) -> TimerOp {
        match self {
            TimerOp::Add { seconds, label, .. } => TimerOp::Add { seconds: *seconds, id: Some(timer.to_string()), label: label.clone() },
            TimerOp::Cancel { label, .. } => TimerOp::Cancel { id: Some(timer.to_string()), label: label.clone() },
            other => other.clone(),
        }
    }
}

/// "5:00", "1:20:00": a length of time without words of any language.
pub fn clock(seconds: u64) -> String {
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

// ---- Phrases ----------------------------------------------------------------------------------------------------

/// The words of one language (`timers` of `shared/voice/<lang>.json`).
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RawWords {
    words: Vec<String>,
    /// The same word used as an adverb too ("temporarily" in Arabic): a timer only with a length to set it for.
    timed: Vec<String>,
    hours: Vec<String>,
    minutes: Vec<String>,
    seconds: Vec<String>,
    /// Lengths said without a number ("half an hour"): the seconds, then the ways to say them.
    fixed: HashMap<String, Vec<String>>,
    /// Said after a unit: half of it more.
    half: Vec<String>,
    fill: Vec<String>,
    left: Vec<String>,
    add: Vec<String>,
    cancel: Vec<String>,
    all: Vec<String>,
    /// With one of these the phrase is about something else ("shut down the computer in ...").
    not: Vec<String>,
}

type Phrases = Vec<Vec<String>>;

#[derive(Debug, Clone, Default)]
pub struct Words {
    words: Phrases,
    timed: Phrases,
    /// Units and fixed lengths with their seconds, the longest first.
    units: Vec<(Vec<String>, u64)>,
    fixed: Vec<(Vec<String>, u64)>,
    half: Phrases,
    fill: Phrases,
    left: Phrases,
    add: Phrases,
    cancel: Phrases,
    all: Phrases,
    not: Phrases,
}

fn fold(text: &str) -> Vec<String> {
    tokens(text).into_iter().map(|t| t.replace('ё', "е")).collect()
}

fn phrases(list: &[String]) -> Phrases {
    let mut out: Phrases = list.iter().map(|p| fold(p)).filter(|p| !p.is_empty()).collect();
    out.sort_by_key(|p| std::cmp::Reverse(p.len()));
    out
}

/// The longest of `list` that begins at `at` and covers no used word: its length.
fn at(list: &Phrases, said: &[String], used: &[bool], at: usize) -> Option<usize> {
    list.iter().find(|p| said.get(at..at + p.len()).is_some_and(|w| w == p.as_slice()) && !used[at..at + p.len()].iter().any(|u| *u)).map(Vec::len)
}

fn value_at(list: &[(Vec<String>, u64)], said: &[String], used: &[bool], at: usize) -> Option<(u64, usize)> {
    list.iter().find(|(p, _)| said.get(at..at + p.len()).is_some_and(|w| w == p.as_slice()) && !used[at..at + p.len()].iter().any(|u| *u)).map(|(p, v)| (*v, p.len()))
}

/// Marks every place of `list` as used; whether there was one.
fn take(list: &Phrases, said: &[String], used: &mut [bool]) -> bool {
    let mut found = false;
    for i in 0..said.len() {
        if let Some(len) = at(list, said, used, i) {
            used[i..i + len].iter_mut().for_each(|u| *u = true);
            found = true;
        }
    }
    found
}

fn is_cjk(word: &str) -> bool {
    word.chars().all(|c| matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{f900}'..='\u{faff}'))
}

impl Words {
    pub fn new(raw: RawWords) -> Words {
        let mut units: Vec<(Vec<String>, u64)> = [(&raw.hours, 3600u64), (&raw.minutes, 60), (&raw.seconds, 1)].into_iter().flat_map(|(list, one)| list.iter().map(move |w| (fold(w), one))).filter(|(p, _)| !p.is_empty()).collect();
        let mut fixed: Vec<(Vec<String>, u64)> = raw.fixed.iter().filter_map(|(seconds, list)| seconds.parse().ok().map(|s: u64| (s, list))).flat_map(|(s, list)| list.iter().map(move |w| (fold(w), s))).filter(|(p, _)| !p.is_empty()).collect();
        units.sort_by_key(|u| std::cmp::Reverse(u.0.len()));
        fixed.sort_by_key(|u| std::cmp::Reverse(u.0.len()));
        Words { words: phrases(&raw.words), timed: phrases(&raw.timed), units, fixed, half: phrases(&raw.half), fill: phrases(&raw.fill), left: phrases(&raw.left), add: phrases(&raw.add), cancel: phrases(&raw.cancel), all: phrases(&raw.all), not: phrases(&raw.not) }
    }

    /// The seconds said in the words, which are marked as used.
    fn duration(&self, said: &[String], used: &mut [bool]) -> Option<u64> {
        let (mut total, mut found, mut i) = (0u64, false, 0);
        // The unit just said: a bare number right after it counts the next smaller one ("an hour twenty").
        let mut last: Option<u64> = None;
        while i < said.len() {
            let number = said[i].parse::<u64>().ok().filter(|_| !used[i]);
            let (seconds, len, unit) = if let Some((s, len)) = value_at(&self.fixed, said, used, i) {
                (s, len, matches!(s, 3600 | 60).then_some(s))
            } else if let Some((n, (one, len))) = number.and_then(|n| value_at(&self.units, said, used, i + 1).map(|u| (n, u))) {
                (n.saturating_mul(one), len + 1, Some(one))
            } else if let (Some(n), Some(one @ (3600 | 60))) = (number, last) {
                (n.saturating_mul(one / 60), 1, None)
            } else {
                last = None;
                i += 1;
                continue;
            };
            total = total.saturating_add(seconds);
            found = true;
            used[i..i + len].iter_mut().for_each(|u| *u = true);
            i += len;
            last = unit;
            if let (Some(one), Some(len)) = (unit, at(&self.half, said, used, i)) {
                total = total.saturating_add(one / 2);
                used[i..i + len].iter_mut().for_each(|u| *u = true);
                i += len;
                last = None;
            }
        }
        found.then_some(total)
    }

    /// The arguments of the tool `timer` these words ask for; `None`: they are not about a timer. `said` has no name of
    /// the assistant. "How long is left" and "add five minutes" without the word "timer" mean a timer only while one of
    /// that name runs.
    pub fn parse(&self, said: &str, running: &[Running]) -> Option<Value> {
        let said = fold(said);
        let mut used = vec![false; said.len()];
        if take(&self.not, &said, &mut used.clone()) {
            return None;
        }
        // "An hour and a half" is one length: the fixed ones are read before the other words.
        let seconds = self.duration(&said, &mut used);
        let word = take(&self.words, &said, &mut used);
        let timed = take(&self.timed, &said, &mut used);
        let left = take(&self.left, &said, &mut used);
        let add = take(&self.add, &said, &mut used);
        let cancel = take(&self.cancel, &said, &mut used);
        let all = cancel && take(&self.all, &said, &mut used);
        take(&self.fill, &said, &mut used);
        let rest: Vec<&String> = said.iter().zip(&used).filter(|(_, u)| !**u).map(|(w, _)| w).collect();
        if rest.len() > NAME_WORDS && !rest.iter().all(|w| is_cjk(w)) {
            return None;
        }
        let mut label = String::new();
        for (i, w) in rest.iter().enumerate() {
            if i > 0 && !(is_cjk(w) && is_cjk(rest[i - 1])) {
                label.push(' ');
            }
            label.push_str(w);
        }
        let label: Option<String> = (!label.is_empty()).then(|| label.chars().take(MAX_LABEL).collect());
        let meant = word || !named(running, label.as_deref()).is_empty();
        // "Turn off the monitor sleep timer" is about something else: a longer name that no timer has is the model's.
        if cancel && rest.len() > 1 && !rest.iter().all(|w| is_cjk(w)) && named(running, label.as_deref()).is_empty() {
            return None;
        }
        let fits = seconds.filter(|s| (MIN_SECS..=MAX_SECS).contains(s));
        let mut args = if cancel {
            word.then(|| json!({ "op": if all { "cancel_all" } else { "cancel" } }))?
        } else if add {
            json!({ "op": "add", "seconds": fits.filter(|_| meant)? })
        } else if left {
            (seconds.is_none() && meant).then(|| json!({ "op": "left" }))?
        } else {
            json!({ "seconds": fits.filter(|_| word || timed)? })
        };
        if let Some(label) = label.filter(|_| !all) {
            args["label"] = label.into();
        }
        Some(args)
    }
}

// ---- Names ------------------------------------------------------------------------------------------------------

/// Whether two words name the same thing. Latin words differ only by a plural "s"; in Cyrillic and other scripts the
/// ending changes with the case ("чай" — "чая").
fn same_word(a: &str, b: &str) -> bool {
    let (a, b) = (a.replace('ё', "е").replace('й', "и"), b.replace('ё', "е").replace('й', "и"));
    if a == b {
        return true;
    }
    if a.is_ascii() || b.is_ascii() {
        return a.strip_suffix('s') == Some(b.as_str()) || b.strip_suffix('s') == Some(a.as_str());
    }
    let (x, y): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let short = x.len().min(y.len());
    let common = x.iter().zip(&y).take_while(|(x, y)| x == y).count();
    short >= 3 && x.len().abs_diff(y.len()) <= 2 && common >= (short - 1).max(2)
}

pub fn same_name(a: &str, b: &str) -> bool {
    let (a, b) = (tokens(a), tokens(b));
    a.len() == b.len() && a.iter().zip(&b).all(|(a, b)| same_word(a, b))
}

/// The timers these words mean: without a name, all; the very name first, else names that sound like forms of it.
pub fn named<'a>(running: &'a [Running], said: Option<&str>) -> Vec<&'a Running> {
    let Some(said) = said else { return running.iter().collect() };
    let exact: Vec<&Running> = running.iter().filter(|t| t.label.as_deref().is_some_and(|l| tokens(l) == tokens(said))).collect();
    if !exact.is_empty() {
        return exact;
    }
    running.iter().filter(|t| t.label.as_deref().is_some_and(|l| same_name(l, said))).collect()
}

/// The ways to say a place among the buttons.
const ORDINALS: [&[&str]; 5] = [
    &["первый", "первая", "первое", "first", "erste", "erster", "primero", "premier", "primeiro", "бірінші", "第一", "الأول", "पहला"],
    &["второй", "вторая", "второе", "second", "zweite", "zweiter", "segundo", "deuxième", "екінші", "第二", "الثاني", "दूसरा"],
    &["третий", "третья", "третье", "third", "dritte", "tercero", "troisième", "terceiro", "үшінші", "第三", "الثالث", "तीसरा"],
    &["четвертый", "четвертая", "fourth", "vierte", "cuarto", "quatrième", "quarto", "төртінші", "第四"],
    &["пятый", "пятая", "fifth", "fünfte", "quinto", "cinquième", "бесінші", "第五"],
];

/// Which button these words mean by its place: "the second" is 1.
pub fn ordinal(said: &str) -> Option<usize> {
    let said = fold(said).into_iter().filter(|w| w != "the").collect::<Vec<_>>();
    ORDINALS.iter().position(|list| list.iter().any(|w| fold(w) == said))
}

// ---- The book ---------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Timer {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub total_sec: u64,
    pub ends_at: u64,
    /// When it was seen to have ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done_at: Option<u64>,
}

impl Timer {
    /// The name, or the length it was set for: how a message tells it from the others.
    pub fn name(&self) -> String {
        self.label.clone().unwrap_or_else(|| clock(self.total_sec))
    }
}

/// `VoiceTimer` of PROTOCOL 11: what a window of this PC is told.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub ends_at: u64,
    pub total_sec: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub done: Option<bool>,
}

type Changed = Box<dyn Fn(Vec<View>) + Send + Sync>;

pub struct Timers {
    path: PathBuf,
    list: Mutex<Vec<Timer>>,
    changed: Mutex<Option<Changed>>,
}

fn views_of(list: &[Timer]) -> Vec<View> {
    list.iter().map(|t| View { id: t.id.clone(), label: t.label.clone(), ends_at: t.ends_at, total_sec: t.total_sec, done: t.done_at.map(|_| true) }).collect()
}

impl Timers {
    pub fn load(config_dir: &std::path::Path) -> Timers {
        let path = config_dir.join(FILE);
        let mut list: Vec<Timer> = crate::userfile::load(&path, Vec::new);
        list.sort_by_key(|t| t.ends_at);
        list.truncate(MAX_TIMERS * 2);
        Timers { path, list: Mutex::new(list), changed: Mutex::default() }
    }

    /// Told the whole list after every change of it, and only then.
    pub fn on_change(&self, told: impl Fn(Vec<View>) + Send + Sync + 'static) {
        *self.changed.lock().unwrap() = Some(Box::new(told));
    }

    fn save(&self, list: &mut Vec<Timer>) {
        // T78.19: a file that stayed busy is not waited for under the lock of the list: the next change or tick joins it.
        if crate::userfile::is_unread(&self.path) && !crate::userfile::opens(&self.path) {
            return;
        }
        let written = crate::userfile::rejoin(&self.path, list).and_then(|_| {
            list.sort_by_key(|t| t.ends_at);
            let bytes = serde_json::to_vec_pretty(list).map_err(|e| e.to_string())?;
            crate::userfile::write(&self.path, &bytes).map_err(|e| e.to_string())
        });
        if let Err(e) = written {
            tracing::warn!("the timers were not saved: {e}");
        }
    }

    /// Runs `edit` on the list; when it says that something changed, the list is kept and told.
    fn edit<T>(&self, edit: impl FnOnce(&mut Vec<Timer>) -> (T, bool)) -> T {
        let (out, views) = {
            let mut list = self.list.lock().unwrap();
            let (out, changed) = edit(&mut list);
            if changed {
                list.sort_by_key(|t| t.ends_at);
                self.save(&mut list);
            }
            (out, changed.then(|| views_of(&list)))
        };
        if let (Some(views), Some(told)) = (views, self.changed.lock().unwrap().as_ref()) {
            told(views);
        }
        out
    }

    pub fn list(&self) -> Vec<Timer> {
        self.list.lock().unwrap().clone()
    }

    pub fn views(&self) -> Vec<View> {
        views_of(&self.list.lock().unwrap())
    }

    /// Those that have not ended yet, the nearest first.
    pub fn running(&self) -> Vec<Running> {
        self.list.lock().unwrap().iter().filter(|t| t.done_at.is_none()).map(|t| Running { id: t.id.clone(), label: t.label.clone(), total_sec: t.total_sec, ends_at: t.ends_at }).collect()
    }

    /// `None` when `MAX_TIMERS` run already.
    pub fn add(&self, label: Option<String>, seconds: u64, now_ms: u64) -> Option<Timer> {
        self.edit(|list| {
            if list.iter().filter(|t| t.done_at.is_none()).count() >= MAX_TIMERS {
                return (None, false);
            }
            let label = label.map(|l| l.trim().chars().take(MAX_LABEL).collect::<String>()).filter(|l| !l.is_empty());
            let timer = Timer { id: format!("{:016x}", rand::random::<u64>()), label, total_sec: seconds, ends_at: now_ms + seconds * 1000, done_at: None };
            list.push(timer.clone());
            (Some(timer), true)
        })
    }

    /// More time; a finished one counts anew from now. Never more than a day ahead.
    pub fn extend(&self, id: &str, seconds: u64, now_ms: u64) -> bool {
        self.edit(|list| {
            let Some(t) = list.iter_mut().find(|t| t.id == id) else { return (false, false) };
            if t.done_at.take().is_some() {
                (t.total_sec, t.ends_at) = (seconds, now_ms + seconds * 1000);
            } else {
                t.total_sec = (t.total_sec + seconds).min(MAX_SECS);
                t.ends_at = (t.ends_at + seconds * 1000).min(now_ms + MAX_SECS * 1000);
            }
            (true, true)
        })
    }

    pub fn cancel(&self, id: &str) -> Option<Timer> {
        self.edit(|list| match list.iter().position(|t| t.id == id) {
            Some(i) => (Some(list.remove(i)), true),
            None => (None, false),
        })
    }

    /// How many there were.
    pub fn cancel_all(&self) -> usize {
        self.edit(|list| {
            let n = list.len();
            list.clear();
            (n, n > 0)
        })
    }

    /// T78.9: a restored backup takes the place of every timer.
    pub fn replace(&self, timers: Vec<Timer>) {
        crate::userfile::read_again(&self.path);
        self.edit(|list| {
            *list = timers;
            ((), true)
        })
    }

    /// A finished one is taken off the list by its window.
    pub fn dismiss(&self, id: &str) {
        self.edit(|list| {
            let before = list.len();
            list.retain(|t| t.id != id || t.done_at.is_none());
            ((), list.len() != before)
        })
    }

    /// Those that ended since the last call, each once. A finished one leaves the list a minute later.
    pub fn tick(&self, now_ms: u64) -> Vec<Timer> {
        if crate::userfile::is_unread(&self.path) && crate::userfile::opens(&self.path) {
            self.edit(|list| ((), crate::userfile::rejoin(&self.path, list) == Ok(true)));
        }
        self.edit(|list| {
            let mut ended = Vec::new();
            for t in list.iter_mut().filter(|t| t.done_at.is_none() && t.ends_at <= now_ms) {
                t.done_at = Some(now_ms);
                ended.push(t.clone());
            }
            let before = list.len();
            list.retain(|t| t.done_at.is_none_or(|at| now_ms.saturating_sub(at) < DONE_KEPT_MS));
            let changed = !ended.is_empty() || list.len() != before;
            (ended, changed)
        })
    }

    /// At the start: those that ended while Aisana was not running. They leave the list.
    pub fn take_missed(&self, now_ms: u64) -> Vec<Timer> {
        self.edit(|list| {
            let before = list.len();
            let missed: Vec<Timer> = list.iter().filter(|t| t.done_at.is_none() && t.ends_at <= now_ms).cloned().collect();
            list.retain(|t| t.done_at.is_none() && t.ends_at > now_ms);
            let changed = list.len() != before;
            (missed, changed)
        })
    }
}

#[cfg(test)]
#[path = "timers_tests.rs"]
mod tests;
