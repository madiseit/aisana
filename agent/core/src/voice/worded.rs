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

pub fn reminders(list: &[Reminder], now: &Local, lang: &str) -> String {
    let line = reminders_line(list, now, lang);
    if list.is_empty() {
        return keyed("voice.reply.reminders_none", line, &[]);
    }
    keyed("voice.reply.reminders", line.clone(), &[("list", &line)])
}

pub fn brief_none() -> String {
    keyed("voice.reply.brief_none", super::brief::NOTHING.into(), &[])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant::Item;
    use crate::voice::status::decode;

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
