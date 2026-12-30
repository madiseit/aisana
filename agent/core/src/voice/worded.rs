//! T75.8: what the PC itself answers, each under a key, so that it reaches the island and the voice in the language of
//! the request. The English text stays beside the key; a connected agent reads English as before.

use super::status::{encode, Answer};
use crate::assistant::{ListView, Local, Reminder};
use crate::automations::words::say;

fn keyed(key: &'static str, text: String, args: &[(&str, &str)]) -> String {
    encode(&Answer { key, args: args.iter().map(|(name, value)| (name.to_string(), value.to_string())).collect(), text })
}

pub fn switched(name: &str) -> String {
    keyed("voice.reply.switched", format!("Switched to {name}"), &[("name", name)])
}

pub fn closing(name: &str) -> String {
    keyed("voice.reply.closing", format!("Closing {name}"), &[("name", name)])
}

pub fn recipe_saved(goal: &str) -> String {
    keyed("voice.reply.recipe_saved", format!("Remembered: {goal}"), &[("goal", goal)])
}

pub fn list_added(name: &str) -> String {
    keyed("voice.reply.list_added", format!("Added to {name}"), &[("name", name)])
}

pub fn list_removed(item: &str, name: &str) -> String {
    keyed("voice.reply.list_removed", format!("Removed {item} from {name}"), &[("item", item), ("name", name)])
}

pub fn list_deleted(name: &str) -> String {
    keyed("voice.reply.list_deleted", format!("Deleted the list {name}"), &[("name", name)])
}

pub fn list_shown(list: &ListView) -> String {
    let of = |done: bool| list.items.iter().filter(|i| i.done == done).map(|i| i.text.as_str()).collect::<Vec<_>>().join(", ");
    let (open, done) = (of(false), of(true));
    let key = match () {
        _ if list.items.is_empty() => "voice.reply.list_empty",
        _ if open.is_empty() => "voice.reply.list_all_done",
        _ if done.is_empty() => "voice.reply.list_items",
        _ => "voice.reply.list_items_done",
    };
    keyed(key, crate::assistant::list_text(list), &[("name", &list.name), ("items", &open), ("done", &done)])
}

/// The reminders as one line, "tomorrow" in the language of the request.
pub fn reminders_line(list: &[Reminder], now: &Local, lang: &str) -> String {
    crate::assistant::reminders_in(list, now, &say(lang, "voice.brief.tomorrow", &[]).unwrap_or_else(|| "tomorrow".into()))
}

/// T76.3: the line of a reminder that was just set. A series is named by how it repeats: "каждый день в 21:00: ...".
pub fn reminder_set(r: &Reminder, now: &Local, lang: &str) -> String {
    series_line(r, None, lang).unwrap_or_else(|| reminders_line(std::slice::from_ref(r), now, lang))
}

/// T77.3: the same for what was asked as `when`: a series of several days names all of them.
pub fn reminder_set_as(r: &Reminder, when: &crate::assistant::When, now: &Local, lang: &str) -> String {
    use crate::assistant::{Day, When};
    match when {
        When::Day { day: Day::Weekdays(mask), .. } => series_line(r, Some(crate::assistant::days_of(*mask).map(|d| d as u8 + 1).collect()), lang),
        _ => None,
    }
    .unwrap_or_else(|| reminder_set(r, now, lang))
}

fn series_line(r: &Reminder, several: Option<Vec<u8>>, lang: &str) -> Option<String> {
    use crate::assistant::Repeat;
    let at = Local::parse_iso(&r.at)?;
    let days: Vec<u8> = match r.repeat? {
        Repeat::Daily => (1..=7).collect(),
        Repeat::Weekdays => (1..=5).collect(),
        Repeat::Weekly => several.unwrap_or_else(|| vec![at.weekday() as u8 + 1]),
    };
    let when = crate::automations::phrase::at_time(lang, &format!("{:02}:{:02}", at.hour, at.minute), &days);
    let mut letters = when.chars();
    let first: String = letters.next()?.to_lowercase().collect();
    Some(format!("{first}{}: {}", letters.as_str(), r.text))
}

pub fn reminders(list: &[Reminder], now: &Local, lang: &str) -> String {
    let line = reminders_line(list, now, lang);
    if list.is_empty() {
        return keyed("voice.reply.reminders_none", line, &[]);
    }
    keyed("voice.reply.reminders", line.clone(), &[("list", &line)])
}

/// T78.1: a timer was set; the length is a clock, which every language reads.
pub fn timer_set(seconds: u32, label: Option<&str>) -> String {
    let time = super::timers::clock(u64::from(seconds));
    match label {
        Some(name) => encode(&Answer { key: "voice.reply.timer_named", args: [("name".to_string(), name.to_string()), ("time".to_string(), time.clone())].into(), text: format!("Timer \"{name}\" set: {time}") }),
        None => encode(&Answer { key: "voice.reply.timer_for", args: [("time".to_string(), time.clone())].into(), text: format!("Timer set: {time}") }),
    }
}

/// T78.1: how long is left of each, the nearest first; `added` says that more time was just given.
pub fn timers_left(list: &[&super::timers::Running], now_ms: u64, added: bool) -> String {
    let list = list
        .iter()
        .map(|t| {
            let left = super::timers::clock(t.ends_at.saturating_sub(now_ms).div_ceil(1000));
            t.label.as_ref().map_or_else(|| left.clone(), |name| format!("{name} \u{2014} {left}"))
        })
        .collect::<Vec<_>>()
        .join(", ");
    let (key, text) = if added { ("voice.reply.timer_added", format!("Added. Time left: {list}")) } else { ("voice.reply.timer_left", format!("Time left: {list}")) };
    encode(&Answer { key, args: [("list".to_string(), list)].into(), text })
}

pub fn brief_none() -> String {
    keyed("voice.reply.brief_none", super::brief::NOTHING.into(), &[])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant::Item;
    use crate::voice::status::decode;

    /// T76.3: the reply to a series names the repeat, in every language.
    #[test]
    fn t763_a_series_is_named_by_its_repeat() {
        use crate::assistant::Repeat;
        // 2026-11-30 is a Monday.
        let line = |repeat, at: &str, lang: &str| reminder_set(&Reminder { id: "1".into(), text: "пить таблетки".into(), at: at.into(), done: false, repeat }, &Local::new(2026, 11, 24, 12, 0).unwrap(), lang);
        assert_eq!(line(Some(Repeat::Daily), "2026-11-24T21:00", "ru"), "каждый день в 21:00: пить таблетки");
        assert_eq!(line(Some(Repeat::Weekly), "2026-11-30T09:00", "ru"), "по понедельникам в 09:00: пить таблетки");
        for lang in ["en", "zh", "hi", "es", "ar", "fr", "pt", "ru", "de", "ja", "kk"] {
            for repeat in [Repeat::Daily, Repeat::Weekdays, Repeat::Weekly] {
                let said = line(Some(repeat), "2026-11-30T09:00", lang);
                assert!(said.contains("09:00: пить таблетки") || said.ends_with(": пить таблетки") && said.contains("09:00"), "{lang} {repeat:?}: {said}");
                assert!(!said.contains('{'), "{lang}: {said}");
            }
        }
        assert!(!line(None, "2026-11-30T09:00", "ru").contains("кажд"), "once is named by its day");
    }

    fn list(items: &[(&str, bool)]) -> ListView {
        ListView { id: "1".into(), name: "shopping".into(), items: items.iter().map(|(t, done)| Item { id: t.to_string(), text: t.to_string(), done: *done }).collect() }
    }

    #[test]
    fn t758_every_answer_of_the_pc_has_a_key() {
        for (answer, key) in [
            (switched("Notepad"), "voice.reply.switched"),
            (closing("Notepad"), "voice.reply.closing"),
            (recipe_saved("save a file"), "voice.reply.recipe_saved"),
            (list_added("shopping"), "voice.reply.list_added"),
            (list_removed("milk", "shopping"), "voice.reply.list_removed"),
            (list_deleted("shopping"), "voice.reply.list_deleted"),
            (list_shown(&list(&[])), "voice.reply.list_empty"),
            (list_shown(&list(&[("milk", true)])), "voice.reply.list_all_done"),
            (list_shown(&list(&[("milk", false)])), "voice.reply.list_items"),
            (list_shown(&list(&[("milk", false), ("tea", true)])), "voice.reply.list_items_done"),
            (reminders(&[], &Local::now(), "ru"), "voice.reply.reminders_none"),
            (brief_none(), "voice.reply.brief_none"),
        ] {
            assert_eq!(decode(&answer).map(|a| a.0), Some(key), "{answer:?}");
        }
    }
}
