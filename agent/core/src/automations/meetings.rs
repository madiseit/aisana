//! T75.2: the moments of the calendar triggers. The planned start and end of the ICS file, never of the tile: a moved
//! meeting moves the moment, a cancelled one takes it away. Meetings of a whole day have no moment.

use sha2::{Digest, Sha256};

use super::clock::Due;
use super::{Automation, Edge, Trigger};
use crate::calendar::{Calendar, Meeting, Zone};

/// A moment missed while the PC was off is still told of for a day.
const TOLD: i64 = 86_400;
/// Data older than this is named with the time it is of.
pub const STALE: i64 = 3600;

/// The moments of one calendar trigger that lie in `(from, to]`, with the meeting each is of.
fn moments(calendar: &Calendar, zone: &dyn Zone, edge: Edge, offset_min: i32, title: Option<&str>, from: i64, to: i64) -> Vec<(Meeting, i64)> {
    let offset = i64::from(offset_min) * 60;
    let wanted = title.map(str::to_lowercase);
    calendar
        .meetings(from - offset, to - offset, zone)
        .into_iter()
        .filter(|m| wanted.as_deref().is_none_or(|w| m.title.to_lowercase().contains(w)))
        .map(|m| {
            let at = offset + if edge == Edge::Start { m.start } else { m.end };
            (m, at)
        })
        .filter(|(_, at)| *at > from && *at <= to)
        .collect()
}

/// UID, the start of the instance and the edge: a meeting fires once, a moved one is a new moment.
fn key(meeting: &Meeting, edge: Edge) -> String {
    let uid: String = Sha256::digest(&meeting.uid).iter().take(8).map(|b| format!("{b:02x}")).collect();
    format!("cal-{uid}-{}-{}", meeting.start, if edge == Edge::Start { "start" } else { "end" })
}

/// The moments that have come and have not fired. `as_of`: unix seconds of the last reading of the calendar.
pub fn due(items: &[Automation], calendar: &Calendar, zone: &dyn Zone, now: i64, as_of: i64) -> Vec<Due> {
    let mut out = Vec::new();
    for item in items {
        let Some((Trigger::Calendar { edge, offset_min, title, .. }, _)) = item.live() else { continue };
        for (meeting, at) in moments(calendar, zone, edge, offset_min, title.as_deref(), (now - TOLD).max(item.armed), now) {
            let key = key(&meeting, edge);
            if !item.handled.contains(&key) {
                out.push(Due { id: item.id.clone(), key, at, as_of: (now - as_of > STALE).then_some(as_of) });
            }
        }
    }
    out
}

/// The next moment of the calendar triggers within a day.
pub fn next(items: &[Automation], calendar: &Calendar, zone: &dyn Zone, now: i64) -> Option<i64> {
    items
        .iter()
        .filter_map(|item| match item.live()?.0 {
            Trigger::Calendar { edge, offset_min, title, .. } => moments(calendar, zone, edge, offset_min, title.as_deref(), now, now + TOLD).into_iter().map(|m| m.1).min(),
            _ => None,
        })
        .min()
}
