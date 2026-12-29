//! A schedule in one phrase of the person: "Every day at 9:00: open Outlook and say the weather". The same as
//! `formatAutomationPhrase` of `shared/src/automations.ts`, from the same words: what the window shows and what the PC
//! says are one text.

use super::words::say;
use super::{Edge, Step, Trigger, What};

fn word(lang: &str, key: &str, args: &[(&str, &str)]) -> String {
    say(lang, key, args).unwrap_or_default()
}

fn join(lang: &str, items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [head @ .., last] => {
            let head = head.join(&word(lang, "sched.list_sep", &[]));
            word(lang, "sched.list_pair", &[("a", &head), ("b", last)])
        }
    }
}

fn days(lang: &str, days: &[u8]) -> String {
    let labels: Vec<String> = days.iter().map(|d| word(lang, &format!("sched.day_phrase.{d}"), &[])).collect();
    match labels.as_slice() {
        [] => word(lang, "sched.days_none", &[]),
        [day] => word(lang, "sched.days_single", &[("day", day)]),
        many => word(lang, "sched.days_multi", &[("days", &join(lang, many))]),
    }
}

/// The days and the clock: "Every day at 9:00", "On Mondays at 09:00". The clock is written as it is given.
pub(crate) fn at_time(lang: &str, time: &str, on: &[u8]) -> String {
    let key = match on {
        [1, 2, 3, 4, 5, 6, 7] => "sched.when_every_day_at",
        [1, 2, 3, 4, 5] => "sched.when_weekdays_at",
        [6, 7] => "sched.when_weekends_at",
        [] => "sched.when_at_only",
        some => return word(lang, "sched.when_days_at", &[("days", &days(lang, some)), ("time", time)]),
    };
    word(lang, key, &[("time", time)])
}

/// "When": the first half of the phrase.
pub fn trigger(lang: &str, trigger: &Trigger) -> String {
    match trigger {
        Trigger::Time { at, days: on } => at_time(lang, at.strip_prefix('0').unwrap_or(at), on),
        Trigger::Audio { device_id, device_name } => {
            let device = Some(device_name.trim()).filter(|n| !n.is_empty()).unwrap_or(device_id.trim());
            match device {
                "" => word(lang, "sched.when_audio_any", &[]),
                device => word(lang, "sched.when_audio_device", &[("device", device)]),
            }
        }
        Trigger::Calendar { edge, offset_min, title, .. } => {
            let min = offset_min.unsigned_abs().to_string();
            let key = match (edge, offset_min.signum()) {
                (Edge::Start, -1) => "sched.when_cal_before_start",
                (Edge::Start, 1) => "sched.when_cal_after_start",
                (Edge::Start, _) => "sched.when_cal_start",
                (Edge::End, -1) => "sched.when_cal_before_end",
                (Edge::End, 1) => "sched.when_cal_after_end",
                (Edge::End, _) => "sched.when_cal_end",
            };
            let base = word(lang, key, &[("min", &min)]);
            match title.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
                Some(title) => word(lang, "sched.when_cal_match", &[("base", &base), ("match", title)]),
                None => base,
            }
        }
    }
}

fn step(lang: &str, step: &Step) -> String {
    match step {
        Step::OpenApp { app } => word(lang, "sched.do_open_app", &[("app", app)]),
        Step::Mode { mode_id } => word(lang, "sched.do_mode", &[("mode", mode_id)]),
        Step::MusicPlay => word(lang, "sched.do_music_play", &[]),
        Step::Volume { level } => word(lang, "sched.do_volume", &[("level", &level.to_string())]),
        Step::Say { what: What::Weather, .. } => word(lang, "sched.do_say_weather", &[]),
        Step::Say { what: What::Brief, .. } => word(lang, "sched.do_say_brief", &[]),
        Step::Say { what: What::Text, text } => word(lang, "sched.do_say_text", &[("text", text.as_deref().unwrap_or_default())]),
        Step::Remind { text } => word(lang, "sched.do_remind", &[("text", text)]),
    }
}

/// The whole phrase.
pub fn full(lang: &str, when: &Trigger, steps: &[Step]) -> String {
    let what: Vec<String> = steps.iter().map(|s| step(lang, s)).collect();
    word(lang, "sched.full_phrase", &[("when", &trigger(lang, when)), ("what", &join(lang, &what))])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t753_the_phrase_of_a_schedule_is_the_one_of_the_window() {
        let morning = Trigger::Time { at: "09:00".into(), days: vec![1, 2, 3, 4, 5, 6, 7] };
        let steps = [Step::OpenApp { app: "Outlook".into() }, Step::Say { what: What::Weather, text: None }];
        let said = full("ru", &morning, &steps);
        assert!(said.starts_with("Каждый день в 9:00: ") && said.contains("Outlook") && !said.contains('{'), "{said}");
        for lang in ["en", "zh", "hi", "es", "ar", "fr", "pt", "ru", "de", "ja", "kk"] {
            let meeting = Trigger::Calendar { edge: Edge::End, offset_min: 5, title: Some("Budget".into()), once: None };
            let said = full(lang, &meeting, &[Step::MusicPlay, Step::Volume { level: 30 }, Step::Remind { text: "notes".into() }]);
            assert!(said.contains("Budget") && said.contains("30") && !said.contains('{'), "{lang}: {said}");
        }
    }
}
