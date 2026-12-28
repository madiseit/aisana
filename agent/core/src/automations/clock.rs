//! When a schedule is due and what is done then (DATA_MODEL.md 25). The clock, the zone and the lock of the screen are
//! given from outside, so a sleep or a change of the clock can be played in a test.

use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use super::{minutes_of, Automation, Automations, Claim, Outcome, Step, Trigger};
use crate::assistant::Local;
use crate::calendar::Zone;

/// A moment that was slept through or locked out is still run this long after it (seconds).
pub const LATE: i64 = 15 * 60;
const DAY: i64 = 86_400;

/// A moment of one schedule that has come.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Due {
    pub id: String,
    /// What makes this moment one of a kind: it is run once at most.
    pub key: String,
    /// Unix seconds.
    pub at: i64,
    /// The calendar data it comes from is old: the time it is of (unix seconds).
    pub as_of: Option<i64>,
}

/// What a tick asks to be done.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    /// Claimed: run the steps.
    Run { item: Box<Automation>, as_of: Option<i64> },
    /// Too late: say once that it was missed; its reminders are shown all the same.
    Missed { item: Box<Automation>, at: i64, as_of: Option<i64> },
    /// The screen is locked: "Reminder" without its text, once.
    Bare { id: String },
}

/// The first instant the clock of the PC shows `civil` (seconds); a time the spring change skips is the first one after.
pub fn instant(zone: &dyn Zone, civil: i64) -> i64 {
    for minute in 0..=180 {
        let wanted = civil + minute * 60;
        let utc = zone.to_utc(wanted);
        if zone.to_civil(utc) == wanted {
            return utc;
        }
    }
    zone.to_utc(civil)
}

/// Monday = 1.
fn weekday(day: i64) -> u8 {
    ((day + 3).rem_euclid(7) + 1) as u8
}

/// The days (since 1970) and the instants of a time trigger, from `from_day` on, for eight days.
fn moments<'a>(at: &str, days: &'a [u8], zone: &'a dyn Zone, from_day: i64) -> impl Iterator<Item = (i64, i64)> + 'a {
    let minutes = i64::from(minutes_of(at).unwrap_or(0));
    (from_day..from_day + 8).filter(move |d| days.contains(&weekday(*d))).map(move |d| (d, instant(zone, d * DAY + minutes * 60)))
}

/// The newest moment of a time trigger that has come, as its key and instant.
pub fn last_moment(at: &str, days: &[u8], zone: &dyn Zone, now: i64) -> Option<(String, i64)> {
    let today = zone.to_civil(now).div_euclid(DAY);
    let (day, utc) = moments(at, days, zone, today - 7).filter(|(_, utc)| *utc <= now).last()?;
    let date = Local::from_minutes(day * 1440).iso();
    Some((format!("{} {at}", &date[..10]), utc))
}

/// The next moment of a time trigger that has not come yet.
pub fn next_moment(at: &str, days: &[u8], zone: &dyn Zone, now: i64) -> Option<i64> {
    let today = zone.to_civil(now).div_euclid(DAY);
    moments(at, days, zone, today).map(|m| m.1).find(|utc| *utc > now)
}

/// The moments of the time triggers that have come and have not fired.
pub fn time_due(items: &[Automation], zone: &dyn Zone, now: i64) -> Vec<Due> {
    items
        .iter()
        .filter_map(|item| {
            let (Trigger::Time { at, days }, _) = item.live()? else { return None };
            let (key, utc) = last_moment(&at, &days, zone, now)?;
            (utc > item.armed && !item.handled.contains(&key)).then(|| Due { id: item.id.clone(), key, at: utc, as_of: None })
        })
        .collect()
}

/// The clock time of an instant, `YYYY-MM-DDTHH:MM`.
pub fn clock_of(zone: &dyn Zone, utc: i64) -> String {
    Local::from_minutes(zone.to_civil(utc).div_euclid(60)).iso()
}

/// What waits between two ticks: moments that came while the screen was locked.
#[derive(Debug, Default)]
pub struct Clockwork {
    waiting: BTreeMap<(String, String), Waiting>,
}

#[derive(Debug)]
struct Waiting {
    at: i64,
    as_of: Option<i64>,
    told: bool,
}

impl Clockwork {
    pub fn is_waiting(&self) -> bool {
        !self.waiting.is_empty()
    }

    /// `due`: the moments that have come by now (of the clock, the headphones and the calendar).
    pub fn tick(&mut self, store: &Automations, zone: &dyn Zone, now: i64, locked: bool, due: Vec<Due>) -> Vec<Act> {
        // A meeting that was moved or cancelled while it waited is no longer among the moments of now.
        self.waiting.retain(|(id, key), _| !key.starts_with("cal-") || due.iter().any(|d| d.id == *id && d.key == *key));
        for d in due {
            // A time of day that waits from yesterday gives way to today's: one notice, not one a day.
            if matches!(store.get(&d.id).and_then(|i| i.parsed()), Some((Trigger::Time { .. }, _))) {
                self.waiting.retain(|(id, _), w| *id != d.id || w.at >= d.at);
            }
            self.waiting.entry((d.id, d.key)).or_insert(Waiting { at: d.at, as_of: d.as_of, told: false });
        }
        let mut acts = Vec::new();
        let mut done = Vec::new();
        for ((id, key), waiting) in &mut self.waiting {
            let Some((_, steps)) = store.get(id).and_then(|i| i.live()) else {
                done.push((id.clone(), key.clone()));
                continue;
            };
            if locked {
                if !waiting.told && steps.iter().any(|s| matches!(s, Step::Remind { .. })) {
                    waiting.told = true;
                    acts.push(Act::Bare { id: id.clone() });
                }
                continue;
            }
            match store.claim(id, key, &clock_of(zone, now)) {
                Ok(item) if now - waiting.at <= LATE => acts.push(Act::Run { item: Box::new(item), as_of: waiting.as_of }),
                Ok(item) => {
                    store.finish(id, Outcome::Missed, None);
                    acts.push(Act::Missed { item: Box::new(item), at: waiting.at, as_of: waiting.as_of });
                }
                Err(Claim::No) => {}
                // Nothing is run without the key on the disk; it is tried again while it is not too late.
                Err(Claim::NotSaved(e)) => {
                    tracing::warn!("automations: the key is not saved, nothing is run: {e}");
                    if now - waiting.at <= LATE {
                        continue;
                    }
                }
            }
            done.push((id.clone(), key.clone()));
        }
        for k in done {
            self.waiting.remove(&k);
        }
        acts
    }
}

pub type Doing<'a> = Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>>;

/// What carries out the steps: the voice host, or a fake in a test.
pub trait Hands: Send + Sync {
    fn step<'a>(&'a self, step: &'a Step, trigger: &'a Trigger) -> Doing<'a>;

    /// Whether the screen is locked now; asked before each step.
    fn locked(&self) -> bool {
        false
    }

    /// A reminder waits for the screen to be open: told once.
    fn held(&self) {}

    /// How long a step that does something waits for the screen.
    fn patience(&self) -> Duration {
        Duration::from_secs(LATE as u64)
    }
}

/// The steps of a claimed schedule, in order; the first that fails ends the run and is named by its number.
pub async fn run_steps(store: &Automations, item: &Automation, hands: &dyn Hands) {
    let Some((trigger, steps)) = item.parsed() else { return store.finish(&item.id, Outcome::Failed, None) };
    let (began, mut told) = (tokio::time::Instant::now(), false);
    for (i, step) in steps.iter().enumerate() {
        // T75.6: the screen may have been locked while the step before was running.
        while hands.locked() {
            if matches!(step, Step::Remind { .. }) {
                // Words wait as long as it takes: they are shown to the one who unlocks.
                if !told {
                    told = true;
                    hands.held();
                }
            } else if began.elapsed() >= hands.patience() {
                tracing::warn!("automations: {} not done from step {}: the screen stayed locked", item.id, i + 1);
                return store.finish(&item.id, Outcome::Failed, Some(i as u8 + 1));
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        if let Err(e) = hands.step(step, &trigger).await {
            tracing::warn!("automations: {} failed at step {}: {e}", item.id, i + 1);
            return store.finish(&item.id, Outcome::Failed, Some(i as u8 + 1));
        }
    }
    store.finish(&item.id, Outcome::Done, None);
}
