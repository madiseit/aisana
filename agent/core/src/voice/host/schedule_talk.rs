//! T75.3: schedules by voice on this PC - the words of a phrase become the programs, the headphones and the modes that
//! are here. When a word means several, one question is asked. Nothing is kept before the "yes" to the card.

use std::time::Instant;

use super::schedules::PcCatalog;
use super::*;
use crate::assistant::{Day, Local, Repeat, When};
use crate::audio::Output;
use crate::automations::said::{self, Do, Said, Talk, Tell, When as SaidWhen};
use crate::automations::{self, phrase, Draft, Step, Trigger, What};

/// How long the answer to the question of the PC is waited for.
const WAITS: Duration = Duration::from_secs(60);
/// The most that is offered by name in a question.
const OFFERED: usize = 3;

enum Slot {
    Time,
    Device,
    Step(usize),
    /// Which schedule to turn off: the ids in the order of the options.
    Off(Vec<String>),
    /// T76.3: a reminder that waits for "morning or evening?".
    Half { text: String, when: When, repeat: Option<Repeat> },
    /// T78.12: a reminder that waits for "at what time?".
    Hour { text: String, when: When, part: Option<String> },
    /// T78.20: a reminder that waits for a date that is in the calendar.
    Date { text: String, time: Option<(u32, u32)> },
}

/// The one question that waits for its answer.
pub(super) struct Asked {
    at: Instant,
    said: Said,
    slot: Slot,
    options: Vec<String>,
    /// The line of the question, and whether it was asked a second time.
    key: String,
    again: bool,
}

pub(super) type Waiting = Arc<Mutex<Option<Asked>>>;

pub(super) fn waits(waiting: &Waiting) -> bool {
    waiting.lock().unwrap().as_ref().is_some_and(|a| a.at.elapsed() < WAITS)
}

/// T76.3: the question that waits is about a reminder, which may be answered from the phone too.
pub(super) fn reminder_waits(waiting: &Waiting) -> bool {
    waiting.lock().unwrap().as_ref().is_some_and(|a| a.at.elapsed() < WAITS && matches!(a.slot, Slot::Half { .. } | Slot::Hour { .. } | Slot::Date { .. }))
}

pub(super) struct Voice {
    pub(super) agent: Agent,
    /// The programs of this PC as (name, what is launched); empty right after the start.
    pub(super) apps: Vec<(String, String)>,
    pub(super) asked: Waiting,
    pub(super) lang: String,
}

impl Voice {
    fn catalog(&self) -> PcCatalog {
        let mut apps = self.apps.clone();
        if apps.is_empty() {
            apps = crate::installed::list_installed_apps().iter().map(|a| (a.name.clone(), a.voice_target().to_string())).collect();
        }
        PcCatalog { apps, modes: super::super::modes::load(self.agent.config_dir()), blocked: self.agent.assist_blocked_apps() }
    }

    fn ask(&self, said: Said, slot: Slot, options: Vec<String>, key: &str) -> Tell {
        let shown = options.iter().take(OFFERED).cloned().collect::<Vec<_>>().join(" / ");
        let tell = Tell::say(key, &[("options", &shown)]).with_options(&options);
        *self.asked.lock().unwrap() = Some(Asked { at: Instant::now(), said, slot, options, key: key.to_string(), again: false });
        tell
    }

    /// T75.6: an answer that is not understood: the same question once more, then that it was not. The phrase goes
    /// nowhere else, so the model makes no reminder of it.
    fn again(&self, mut asked: Asked) -> Tell {
        if asked.again {
            let key = match asked.slot {
                Slot::Time => "sched.say_no_time",
                Slot::Half { .. } => "sched.say_no_reminder",
                Slot::Hour { .. } => "sched.say_no_reminder_time",
                Slot::Date { .. } => "sched.say_no_reminder_date",
                _ => "sched.say_not_read",
            };
            return Tell::say(key, &[]);
        }
        (asked.again, asked.at) = (true, Instant::now());
        let shown = asked.options.iter().take(OFFERED).cloned().collect::<Vec<_>>().join(" / ");
        let hour = match &asked.slot {
            Slot::Half { when, .. } => hour_of(when).to_string(),
            _ => String::new(),
        };
        let tell = Tell::say(&asked.key, &[("options", &shown), ("hour", &hour)]).with_options(&asked.options);
        *self.asked.lock().unwrap() = Some(asked);
        tell
    }

    /// Everything but the question to the model (blocking).
    pub(super) fn tell(&self, talk: &Talk) -> Result<Tell, String> {
        if !matches!(talk, Talk::Answer(_) | Talk::Button(_)) {
            *self.asked.lock().unwrap() = None;
        }
        Ok(match talk {
            Talk::Add(said) => self.resolve(said.clone()),
            Talk::Model(_) => Tell::NotOne,
            Talk::Answer(text) => self.answer(text, false)?,
            Talk::Button(text) => self.answer(text, true)?,
            Talk::Date { text, time } => self.ask_date(text.clone(), *time),
            Talk::Keep(draft) => self.keep(draft),
            Talk::List => self.list(),
            Talk::Off(name) => self.off(name)?,
            Talk::Half { text, when, repeat } => self.ask_half(text.clone(), when.clone(), *repeat),
            Talk::Hour { text, when, part } => self.ask_hour(text.clone(), when.clone(), part.clone()),
        })
    }

    fn ask_half(&self, text: String, when: When, repeat: Option<Repeat>) -> Tell {
        let tell = Tell::say("sched.say_half", &[("hour", &hour_of(&when).to_string())]);
        let said = Said { when: SaidWhen::Audio { device: String::new() }, steps: Vec::new() };
        *self.asked.lock().unwrap() = Some(Asked { at: Instant::now(), said, slot: Slot::Half { text, when, repeat }, options: Vec::new(), key: "sched.say_half".into(), again: false });
        tell
    }

    fn ask_hour(&self, text: String, when: When, part: Option<String>) -> Tell {
        let said = Said { when: SaidWhen::Audio { device: String::new() }, steps: Vec::new() };
        let hours = hour_buttons(&when, &Local::now());
        self.ask(said, Slot::Hour { text, when, part }, hours, "sched.say_time")
    }

    fn ask_date(&self, text: String, time: Option<(u32, u32)>) -> Tell {
        let said = Said { when: SaidWhen::Audio { device: String::new() }, steps: Vec::new() };
        self.ask(said, Slot::Date { text, time }, Vec::new(), "sched.say_date")
    }

    /// The reminder that was asked about, on the date that was answered: at the hour that was said, else it is asked.
    fn date(&self, asked: Asked, answer: &str) -> Result<Tell, String> {
        let Slot::Date { text, time } = &asked.slot else { return Ok(Tell::NotOne) };
        let now = Local::now();
        let Some(day) = answered_date(answer, &now) else { return Ok(self.again(asked)) };
        let at = |hour: u32, minute: u32| When::At(Local::from_minutes(day * 1440 + i64::from(hour * 60 + minute)));
        match *time {
            Some((hour, minute)) if day * 1440 + i64::from(hour * 60 + minute) > now.minutes() => self.set_reminder(text, &at(hour, minute), None, &now),
            Some(_) => Ok(self.again(asked)),
            None => Ok(self.ask_hour(text.clone(), at(0, 0), None)),
        }
    }

    /// The reminder that was asked about, at the time that was answered. An answer that is no time, or a time that has
    /// passed, sets nothing and the question is asked once more.
    fn hour(&self, asked: Asked, answer: &str, button: bool) -> Result<Tell, String> {
        let Slot::Hour { text, when, part } = &asked.slot else { return Ok(Tell::NotOne) };
        let now = Local::now();
        match at_the_hour(when, answer, part.as_deref(), button, &now) {
            // The check of 0.99.0, p. 5: "в 5" answered is "morning or evening?", as said in the request (T76.3).
            Some((when, true)) if !crate::voice::timephrase::says_waking(text) => Ok(self.ask_half(text.clone(), when, None)),
            Some((when, _)) => self.set_reminder(text, &when, None, &now),
            None => Ok(self.again(asked)),
        }
    }

    fn set_reminder(&self, text: &str, when: &When, repeat: Option<Repeat>, now: &Local) -> Result<Tell, String> {
        let r = self.agent.assistant().add_reminder_repeat(text, when, repeat, now)?;
        let line = crate::voice::worded::reminder_set_as(&r, when, now, &self.lang);
        // A key that no dictionary of schedules has: the text is already in the language of the request.
        let text = crate::voice::said::said(&self.lang, crate::voice::said::Said::Reminder(&line));
        Ok(Tell::Say { key: String::new(), args: Vec::new(), text, options: Vec::new() })
    }

    /// The reminder that was asked about, at the hour that was answered. An unclear answer sets nothing.
    fn half(&self, asked: Asked, answer: &str) -> Result<Tell, String> {
        let Slot::Half { text, when, repeat } = &asked.slot else { return Ok(Tell::NotOne) };
        let Some((hour, minute)) = half_answer(answer, hour_of(when)) else { return Ok(self.again(asked)) };
        self.set_reminder(text, &moved(when, hour, minute), *repeat, &Local::now())
    }

    fn resolve(&self, said: Said) -> Tell {
        let trigger = match &said.when {
            SaidWhen::Time { at: None, .. } => return self.ask(said, Slot::Time, Vec::new(), "sched.say_time"),
            SaidWhen::Time { at: Some(at), days } => Trigger::Time { at: at.clone(), days: days.clone() },
            SaidWhen::Audio { device } => {
                let outputs = crate::audio::outputs();
                let mut found = pick_device(device, &outputs);
                if found.is_empty() && says_headphones(device) {
                    found = may_be_headphones(&outputs);
                }
                match found.as_slice() {
                    [] => return Tell::say("sched.say_no_device", &[]),
                    [one] => Trigger::Audio { device_id: one.id.clone(), device_name: one.name.clone() },
                    many => {
                        let names = many.iter().map(|o| o.name.clone()).collect();
                        return self.ask(said, Slot::Device, names, "sched.say_which_device");
                    }
                }
            }
            SaidWhen::Calendar { edge, offset, title, once } => {
                if self.agent.config().calendar.is_none() {
                    return Tell::say("sched.say_no_calendar", &[]);
                }
                Trigger::Calendar { edge: *edge, offset_min: *offset, title: title.clone(), once: once.then_some(true) }
            }
        };
        let catalog = self.catalog();
        let mut steps = Vec::new();
        for (at, step) in said.steps.iter().enumerate() {
            steps.push(match step {
                Do::Open(words) => match pick_app(words, &catalog, &self.lang).as_slice() {
                    [] => return Tell::say("sched.say_no_app", &[("name", words)]),
                    [one] => Step::OpenApp { app: one.clone() },
                    many => {
                        let key = if mail_word(words) { "sched.say_which_mail" } else { "sched.say_which" };
                        let many = many.to_vec();
                        return self.ask(said.clone(), Slot::Step(at), many, key);
                    }
                },
                Do::Mode(words) => {
                    let wanted = words.to_lowercase();
                    let mode = catalog.modes.iter().find(|m| m.name.to_lowercase() == wanted).or_else(|| catalog.modes.iter().find(|m| m.name.to_lowercase().contains(&wanted)));
                    match mode {
                        Some(mode) => Step::Mode { mode_id: mode.name.clone() },
                        None => return Tell::say("sched.say_no_mode", &[("name", words)]),
                    }
                }
                Do::Music => Step::MusicPlay,
                Do::Volume(level) => Step::Volume { level: *level },
                Do::Weather => Step::Say { what: What::Weather, text: None },
                Do::Brief => Step::Say { what: What::Brief, text: None },
                Do::Say(text) => Step::Say { what: What::Text, text: Some(text.clone()) },
                Do::Remind(text) if text.trim().is_empty() => return Tell::say("sched.say_not_read", &[]),
                Do::Remind(text) => Step::Remind { text: text.clone() },
                Do::Other(what) => return Tell::say("sched.say_cannot", &[("what", what)]),
            });
        }
        let draft = Draft {
            id: None,
            name: String::new(),
            on: true,
            trigger: serde_json::json!(trigger),
            steps: steps.iter().map(|s| serde_json::json!(s)).collect(),
        };
        // The same checks as for the window.
        match automations::check(&draft, &catalog) {
            Ok((trigger, steps)) => Tell::Card { phrase: phrase::full(&self.lang, &trigger, &steps), draft },
            Err(e) => {
                tracing::info!("automations: not offered: {e}");
                Tell::say("sched.say_not_added", &[])
            }
        }
    }

    fn keep(&self, draft: &Draft) -> Tell {
        let catalog = self.catalog();
        let clock = crate::assistant::Local::now().iso();
        let kept = automations::check(draft, &catalog).and_then(|(trigger, steps)| {
            self.agent.automations().upsert(draft, &catalog, (crate::auth::now_ms() / 1000) as i64, &clock)?;
            Ok(phrase::full(&self.lang, &trigger, &steps))
        });
        match kept {
            Ok(phrase) => Tell::say("sched.say_added", &[("phrase", &phrase)]),
            Err(e) => {
                tracing::warn!("automations: not added: {e}");
                Tell::say("sched.say_not_added", &[])
            }
        }
    }

    fn answer(&self, text: &str, button: bool) -> Result<Tell, String> {
        let Some(mut asked) = self.asked.lock().unwrap().take().filter(|a| a.at.elapsed() < WAITS) else { return Ok(Tell::NotOne) };
        if matches!(asked.slot, Slot::Half { .. }) {
            return self.half(asked, text);
        }
        if matches!(asked.slot, Slot::Hour { .. }) {
            return self.hour(asked, text, button);
        }
        if matches!(asked.slot, Slot::Date { .. }) {
            return self.date(asked, text);
        }
        if matches!(asked.slot, Slot::Time) {
            return Ok(match time_answer(&asked.said, text) {
                Some(said) => self.resolve(said),
                None => self.again(asked),
            });
        }
        // T78.2: a button answers with the whole name, which a shorter name must not share.
        let whole = text.trim().to_lowercase();
        let picked = asked.options.iter().position(|o| o.trim().to_lowercase() == whole).or_else(|| chosen(text, &asked.options));
        Ok(match (&asked.slot, picked) {
            (Slot::Device, Some(i)) => {
                asked.said.when = SaidWhen::Audio { device: asked.options[i].clone() };
                self.resolve(asked.said)
            }
            (Slot::Step(at), Some(i)) if *at < asked.said.steps.len() => {
                asked.said.steps[*at] = Do::Open(asked.options[i].clone());
                self.resolve(asked.said)
            }
            (Slot::Off(ids), Some(i)) => self.turn_off(&ids[i], &asked.options[i])?,
            // A whole new phrase instead of the choice.
            _ => match said::read(text) {
                said::Read::Schedule(said) => self.resolve(said),
                _ => self.again(asked),
            },
        })
    }
    /// (id, how it is called, on) of every schedule that can be said.
    fn kept(&self) -> Vec<(String, String, bool)> {
        self.agent
            .automations()
            .items()
            .iter()
            .filter_map(|item| {
                let (trigger, steps) = item.parsed()?;
                let said = phrase::full(&self.lang, &trigger, &steps);
                let called = if item.name.is_empty() { said } else { format!("{}: {said}", item.name) };
                Some((item.id.clone(), called, item.on))
            })
            .collect()
    }

    fn list(&self) -> Tell {
        let list: Vec<String> = self
            .kept()
            .into_iter()
            .map(|(_, called, on)| if on { called } else { automations::words::say(&self.lang, "sched.say_off_mark", &[("what", &called)]).unwrap_or(called) })
            .collect();
        if list.is_empty() {
            Tell::say("sched.say_list_empty", &[])
        } else {
            Tell::say("sched.say_list", &[("list", &list.join("; "))])
        }
    }

    fn turn_off(&self, id: &str, called: &str) -> Result<Tell, String> {
        self.agent.automations().set_on(id, false, (crate::auth::now_ms() / 1000) as i64)?;
        Ok(Tell::say("sched.say_off", &[("what", called)]))
    }

    fn off(&self, name: &str) -> Result<Tell, String> {
        // A word fits by its first four letters: "почта" and "почту" are one.
        let stem = |w: &str| w.chars().take(4).collect::<String>();
        let words = |text: &str| text.to_lowercase().replace('ё', "е").split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() >= 3).map(stem).collect::<Vec<_>>();
        let wanted = words(name);
        let found: Vec<(String, String, bool)> = self.kept().into_iter().filter(|(_, called, on)| *on && wanted.iter().all(|w| words(called).contains(w))).collect();
        Ok(match found.as_slice() {
            [] => Tell::say("sched.say_no_such", &[]),
            [(id, called, _)] => self.turn_off(id, called)?,
            many => {
                let ids = many.iter().map(|f| f.0.clone()).collect();
                let options = many.iter().map(|f| f.1.clone()).collect();
                let said = Said { when: SaidWhen::Audio { device: String::new() }, steps: Vec::new() };
                self.ask(said, Slot::Off(ids), options, "sched.say_which_off")
            }
        })
    }
}

/// Which option the answer means: by its number, or by a word of it.
fn chosen(text: &str, options: &[String]) -> Option<usize> {
    let text = text.to_lowercase();
    let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    for (i, forms) in ["первый|первую|первое|первая|first", "второй|вторую|второе|вторая|second", "третий|третью|третье|третья|third"].iter().enumerate() {
        if i < options.len() && forms.split('|').any(|f| words.contains(&f)) {
            return Some(i);
        }
    }
    let fits: Vec<usize> = options
        .iter()
        .enumerate()
        .filter(|(_, option)| {
            let option = option.to_lowercase();
            words.iter().any(|w| w.chars().count() >= 3 && option.split(|c: char| !c.is_alphanumeric()).any(|o| o.starts_with(w)))
        })
        .map(|(i, _)| i)
        .collect();
    match fits.as_slice() {
        [one] => Some(*one),
        _ => None,
    }
}

fn mail_word(words: &str) -> bool {
    ["почт", "mail", "email", "e-mail", "имейл"].iter().any(|w| words.to_lowercase().contains(w))
}

/// The programs of this PC that the words mean.
fn pick_app(words: &str, catalog: &PcCatalog, lang: &str) -> Vec<String> {
    let lower = words.to_lowercase();
    let openable = || catalog.apps.iter().filter(|a| catalog.may_open(&a.1));
    if let Some((name, _)) = openable().find(|a| a.0.to_lowercase() == lower) {
        return vec![name.clone()];
    }
    let group: Option<&[&str]> = if mail_word(words) {
        Some(&["outlook", "thunderbird", "mail", "почта", "the bat"])
    } else if ["браузер", "browser"].iter().any(|w| lower.contains(w)) {
        Some(&["chrome", "edge", "firefox", "opera", "brave", "yandex", "яндекс"])
    } else {
        None
    };
    let mut found: Vec<String> = match group {
        Some(group) => openable()
            .filter(|a| {
                let name = a.0.to_lowercase();
                group.iter().any(|w| name.contains(w)) && !["webview", "helper", "update", "install", "remove", "удал"].iter().any(|w| name.contains(w))
            })
            .map(|a| a.0.clone())
            .collect(),
        None => {
            let apps = openable().map(|a| AppRef { name: a.0.clone(), program: a.1.clone() }).collect();
            let ctx = Context { lang: lang.to_string(), apps, ..Default::default() };
            crate::voice::tools::find_apps(words, &ctx).0.into_iter().map(|i| ctx.apps[i].name.clone()).collect()
        }
    };
    found.sort_by_key(|n| n.to_lowercase());
    found.dedup();
    found
}

/// What the answer to "at what time?" gives: the time for what was asked, or the whole phrase said again.
fn time_answer(asked: &Said, text: &str) -> Option<Said> {
    if let said::Read::Schedule(new) = said::read(text) {
        return (!matches!(new.when, SaidWhen::Time { at: None, .. })).then_some(new);
    }
    let time = said::time_of(text)?;
    let mut with = asked.clone();
    let SaidWhen::Time { at, .. } = &mut with.when else { return None };
    *at = Some(time);
    Some(with)
}

fn hour_of(when: &When) -> u32 {
    match when {
        When::Day { hour, .. } => *hour,
        When::At(at) => at.hour,
        When::InMinutes(_) => 0,
    }
}

fn moved(when: &When, hour: u32, minute: u32) -> When {
    match when {
        When::Day { day, .. } => When::Day { day: *day, hour, minute },
        When::At(at) => When::At(Local { hour, minute, ..*at }),
        When::InMinutes(m) => When::InMinutes(*m),
    }
}

/// T76.3: what "5 (or 6) in the morning or in the evening?" was answered: "утром", "вечером", "в шесть вечера", "18:00".
fn half_answer(text: &str, hour: u32) -> Option<(u32, u32)> {
    let lower = text.to_lowercase().replace('ё', "е").replace("a.m", "am").replace("p.m", "pm");
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    const MORNING: &[&str] = &["утра", "утром", "утро", "ночи", "ночью", "morning", "am"];
    const EVENING: &[&str] = &["вечера", "вечером", "вечер", "дня", "днем", "evening", "afternoon", "night", "tonight", "pm"];
    const AROUND: &[&str] = &["в", "во", "на", "к", "часов", "часа", "час", "ровно", "да", "давай", "тогда", "конечно", "лучше", "пожалуйста", "at", "in", "the", "please"];
    // An answer is a part of the day or a time and little else: "кто вечером звонил" is a question of its own.
    let number = |w: &str| matches!(crate::voice::matcher::number_words(vec![w.to_string()]).as_slice(), [n] if n.chars().all(|c| c.is_ascii_digit()));
    if !words.iter().all(|w| MORNING.contains(w) || EVENING.contains(w) || AROUND.contains(w) || number(w)) {
        return None;
    }
    let any = |list: &[&str]| words.iter().any(|w| list.contains(w));
    let (morning, evening) = (any(MORNING), any(EVENING));
    let clock = said::time_of(text).and_then(|t| {
        let (h, m) = t.split_once(':')?;
        Some((h.parse::<u32>().ok()?, m.parse::<u32>().ok()?))
    });
    match (morning, evening) {
        (true, false) => Some(clock.filter(|c| c.0 < 12).unwrap_or((hour, 0))),
        (false, true) => Some(clock.filter(|c| c.0 >= 12).unwrap_or((hour + 12, 0))),
        (false, false) => clock.filter(|c| c.0 == hour + 12),
        (true, true) => None,
    }
}

/// T78.12: the buttons of "at what time?".
const HOURS: [&str; 3] = ["9:00", "13:00", "19:00"];

/// T78.19: the buttons of "at what time?"; for today, only the hours that are still to come.
fn hour_buttons(day: &When, now: &Local) -> Vec<String> {
    let today = now.minutes().div_euclid(1440);
    let is_today = match day {
        When::Day { day: Day::Today, .. } => true,
        When::At(at) => at.minutes().div_euclid(1440) == today,
        _ => false,
    };
    let ahead = |label: &str| !is_today || label.split(':').next().and_then(|h| h.parse::<i64>().ok()).is_some_and(|h| today * 1440 + h * 60 > now.minutes());
    HOURS.iter().filter(|label| ahead(label)).map(|h| h.to_string()).collect()
}

/// A number of an answer, in digits or words.
fn said_number(word: &str) -> Option<u32> {
    match crate::voice::matcher::number_words(vec![word.to_string()]).as_slice() {
        [n] if n.chars().all(|c| c.is_ascii_digit()) => n.parse().ok(),
        _ => None,
    }
}

/// The words of an answer with the spoken forms of a time written as two numbers: "полдевятого", "в половине девятого"
/// and "half past eight" are "8 30", "без пятнадцати девять" and "quarter to nine" are "8 45", "к девяти" is "к 9".
fn plain_clock(words: &[String]) -> Vec<String> {
    use crate::voice::timephrase::{hour_of_ordinal, number_of_genitive};
    let word = |k: usize| words.get(k).map(String::as_str).unwrap_or_default();
    let hour = |w: &str| said_number(w).filter(|h| (1..=23).contains(h));
    // The hour before the one a clock form names: "half of the ninth" is 8, "of the first" is 12.
    let before = |h: u32| if h == 1 { 12 } else { h - 1 };
    let mut out = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let (w, next) = (word(i), word(i + 1));
        let read: Option<(u32, u32, usize)> = if let Some(h) = w.strip_prefix("пол").and_then(hour_of_ordinal) {
            Some((before(h), 30, 1))
        } else if matches!(w, "пол" | "половина" | "половине" | "половину") {
            hour_of_ordinal(next).map(|h| (before(h), 30, 2))
        } else if matches!(w, "четверть" | "четверти") {
            hour_of_ordinal(next).map(|h| (before(h), 15, 2))
        } else if w == "без" {
            let (minutes, len) = match (next, number_of_genitive(word(i + 2))) {
                ("четверти", _) => (Some(15), 1),
                ("двадцати", Some(5)) => (Some(25), 2),
                _ => (number_of_genitive(next).or_else(|| said_number(next)), 1),
            };
            let at = i + 1 + len;
            let h = if word(at) == "час" { Some(1) } else { hour(word(at)) };
            minutes.filter(|m| (1..60).contains(m)).zip(h).map(|(m, h)| (before(h), 60 - m, at + 1 - i))
        } else if matches!(w, "half" | "quarter") && matches!(next, "past" | "to") {
            let minutes = if w == "half" { 30 } else { 15 };
            hour(word(i + 2)).map(|h| if next == "past" { (h, minutes, 3) } else { (before(h), 60 - minutes, 3) })
        } else {
            None
        };
        match read {
            Some((h, m, len)) => {
                out.extend([h.to_string(), format!("{m:02}")]);
                i += len;
            }
            None => {
                let of_hour = matches!(out.last().map(String::as_str), Some("к" | "около" | "примерно"));
                out.push(number_of_genitive(w).filter(|_| of_hour).map_or_else(|| w.to_string(), |n| n.to_string()));
                i += 1;
            }
        }
    }
    out
}

/// T78.20: the day of the date an answer to "what date?" names ("28 февраля", "на первое марта"): one date and no
/// other words but the small ones. `None`: no date, or there is none such.
fn answered_date(answer: &str, now: &Local) -> Option<i64> {
    use crate::voice::datephrase;
    const AROUND: &[&str] = &["на", "давай", "тогда", "пожалуйста", "лучше", "ну", "on", "please", "then", "the"];
    let words: Vec<String> = answer.to_lowercase().split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_string()).filter(|w| !w.is_empty()).collect();
    let mentions = datephrase::dates(&words);
    let [m] = mentions.as_slice() else { return None };
    let rest = (0..words.len()).filter(|i| !(m.from..m.to).contains(i)).all(|i| AROUND.contains(&words[i].as_str()));
    datephrase::day_of(m, now).filter(|_| rest)
}

/// The reminder's day at the time the answer gives: "9:00", "в семь вечера", "at 8", "утром", "в обед", "девять
/// тридцать", "в полдевятого". `part` is the part of the day said with the request. `None`: the answer is no time, has a
/// number that is not read, or the time has passed. `true` with the time: a bare 5 or 6 of a day that is not today, which
/// is asked about. `button`: a button was pressed, which says its own time.
fn at_the_hour(day: &When, answer: &str, part: Option<&str>, button: bool, now: &Local) -> Option<(When, bool)> {
    const AROUND: &[&str] = &["в", "во", "на", "к", "с", "часов", "часа", "час", "ровно", "да", "давай", "тогда", "конечно", "лучше", "пожалуйста", "и", "минут", "минуты", "минуту", "около", "примерно", "где", "то", "можно", "рано", "после", "at", "in", "the", "please", "oclock", "and", "minutes", "around", "about", "by", "early"];
    const PARTS: &[&str] = &["утра", "утром", "ночи", "ночью", "дня", "днем", "вечера", "вечером", "обед", "обеда", "полдень", "полночь", "morning", "afternoon", "evening", "night", "tonight", "noon", "midnight", "am", "pm"];
    let lower = answer.to_lowercase().replace('ё', "е").replace("a.m", "am").replace("p.m", "pm").replace(['\'', '\u{2019}'], "");
    let words: Vec<String> = lower.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_string()).filter(|w| !w.is_empty()).collect();
    let mut words = plain_clock(&words);
    // An answer is a time and little else: "купи в 5 магазине" is none.
    let number = |w: &str| {
        let w = w.strip_suffix("am").or_else(|| w.strip_suffix("pm")).filter(|h| !h.is_empty()).unwrap_or(w);
        w.chars().all(|c| c.is_ascii_digit() || matches!(c, ':' | '.' | '-')) || said_number(w).is_some()
    };
    if !words.iter().all(|w| AROUND.contains(&w.as_str()) || PARTS.contains(&w.as_str()) || number(w)) {
        return None;
    }
    // "18-30" is a clock. The answer is read as if "в" stood in front of the hour: then "девять тридцать" has its minutes.
    for w in &mut words {
        if w.starts_with(|c: char| c.is_ascii_digit()) {
            *w = w.replace('-', ":");
        }
    }
    let first = (0..words.len()).find(|i| number(&words[*i]) || words[*i] == "час" && words.get(i + 1).is_some_and(|w| w == "дня" || w == "ночи"));
    // "06:00" and "6:00" said alone are clocks; "в 6:00" is "в 6" (T76.3).
    let written = first.is_some_and(|at| words[at].starts_with('0') || at == 0 || !matches!(words[at - 1].as_str(), "в" | "во" | "к"));
    // The check of 0.99.0, 2A-1: a time written with a colon or a dot says no part of the day ("вечером" and "9:30" is
    // 21:30): only a zero in front of the hour ("03:30") and the button, which says its own time, are taken as written.
    let zero = first.is_some_and(|at| words[at].starts_with('0'));
    if let Some(at) = first {
        if at == 0 || !matches!(words[at - 1].as_str(), "в" | "во" | "к" | "на" | "at") {
            words.insert(at, "в".into());
        }
    }
    let has = |list: &[&str]| words.iter().any(|w| list.contains(&w.as_str()));
    let found = (0..words.len()).find_map(|at| crate::voice::timephrase::clock_at(&words, at));
    // A number left over is a part of the time that was not read: ask again rather than set another time.
    if found.is_some_and(|clock| words[clock.to..].iter().any(|w| number(w))) {
        return None;
    }
    let digital = found.is_some_and(|clock| clock.digital) && written;
    let part_said = found.is_some_and(|clock| clock.part) || part.is_some() || has(PARTS) || has(&["рано", "early"]);
    let (mut hour, minute, told) = match found {
        Some(clock) => (clock.hour, clock.minute, clock.part || button || zero),
        // A part of the day alone: the hour of its button.
        None if has(&["утром", "утра", "morning"]) => (9, 0, true),
        None if has(&["обед", "обеда", "днем", "afternoon"]) => (13, 0, true),
        None if has(&["вечером", "вечера", "evening", "tonight"]) => (19, 0, true),
        None => return None,
    };
    let today = now.minutes().div_euclid(1440);
    let date = match day {
        When::Day { day: Day::Today, .. } => Some(today),
        When::At(at) => Some(at.minutes().div_euclid(1440)),
        _ => None,
    };
    let passed = |hour: u32| date.is_some_and(|d| d * 1440 + i64::from(hour * 60 + minute) <= now.minutes());
    if !told {
        match part {
            // As in the request said in one phrase: "днём в 11" is 11, "вечером в 12" is midnight, "утром в 12" is noon.
            Some(part) if !(hour == 12 && matches!(part, "утра" | "am")) => hour = crate::voice::timephrase::hour_after(hour, part)?,
            Some(_) => {}
            // T75.9, T75.10: a bare 1..4 is the afternoon; a bare hour of today that has passed is the evening one.
            None if (1..=4).contains(&hour) || (5..=11).contains(&hour) && passed(hour) => hour += 12,
            None => {}
        }
    }
    // The midnight of an evening is the one after the named day, and so is "tomorrow night at 2".
    let evening = part.is_some_and(|p| matches!(p, "вечера" | "ночи" | "night" | "tonight")) || has(&["вечера", "вечером", "ночи", "ночью", "night", "tonight", "midnight", "полночь"]);
    if evening && hour == 0 || part == Some("tonight") && (1..=4).contains(&hour) {
        let named = match day {
            When::At(at) => at.minutes(),
            When::Day { day, .. } => crate::assistant::resolve(&When::Day { day: *day, hour: 23, minute: 59 }, now).ok()?.minutes(),
            When::InMinutes(_) => return None,
        };
        let at = (named.div_euclid(1440) + 1) * 1440 + i64::from(hour * 60 + minute);
        return (at > now.minutes()).then(|| (When::At(Local::from_minutes(at)), false));
    }
    let bare = !part_said && !digital && minute == 0 && matches!(hour, 5 | 6) && date != Some(today);
    (!passed(hour)).then(|| (moved(day, hour, minute), bare))
}

/// The outputs the words mean: a name of the list, any headphones, or the outputs that have a word of it.
fn pick_device<'a>(said: &str, outputs: &'a [Output]) -> Vec<&'a Output> {
    let lower = said.to_lowercase();
    if let Some(exact) = outputs.iter().find(|o| o.name.to_lowercase() == lower) {
        return vec![exact];
    }
    let headphones = |o: &&Output| {
        let name = o.name.to_lowercase();
        ["headphone", "headset", "earbud", "buds", "airpods", "наушник", "гарнитур", "wh-", "wf-"].iter().any(|w| name.contains(w))
    };
    let own: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() >= 2 && !headphone_word(w)).collect();
    if !own.is_empty() {
        let named: Vec<&Output> = outputs.iter().filter(|o| own.iter().any(|w| o.name.to_lowercase().contains(w))).collect();
        if !named.is_empty() {
            return named;
        }
    }
    if says_headphones(said) {
        return outputs.iter().filter(headphones).collect();
    }
    Vec::new()
}

fn headphone_word(word: &str) -> bool {
    ["наушник", "гарнитур", "headphone", "headset", "earbud", "уши"].iter().any(|g| word.starts_with(g))
}

fn says_headphones(said: &str) -> bool {
    said.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(headphone_word)
}

/// When no output is called headphones: Windows often names a wireless headset "Speakers", so every real output is
/// offered, the connected ones first. The card names the device before anything is kept.
fn may_be_headphones(outputs: &[Output]) -> Vec<&Output> {
    let program_made = |name: String| name.contains("virtual") || name.contains("steam streaming");
    let mut real: Vec<&Output> = outputs.iter().filter(|o| !program_made(o.name.to_lowercase())).collect();
    real.sort_by_key(|o| !o.connected);
    real
}

#[cfg(test)]
mod tests {
    use super::*;

    fn output(name: &str) -> Output {
        Output { id: format!("id of {name}"), name: name.into(), connected: false }
    }

    #[test]
    fn t753_headphones_are_found_by_name_or_as_headphones_and_several_are_asked_about() {
        let outputs = [output("Speakers (Realtek Audio)"), output("Наушники (WH-1000XM4)"), output("Headphones (AirPods Pro)")];
        let names = |said: &str| pick_device(said, &outputs).iter().map(|o| o.name.clone()).collect::<Vec<_>>();
        assert_eq!(names("наушники"), ["Наушники (WH-1000XM4)", "Headphones (AirPods Pro)"]);
        assert_eq!(names("airpods"), ["Headphones (AirPods Pro)"]);
        assert_eq!(names("наушники airpods"), ["Headphones (AirPods Pro)"]);
        assert!(names("телевизор").is_empty());
    }

    #[test]
    fn t755_a_headset_windows_calls_speakers_is_still_offered() {
        let outputs = [output("Speakers (Steam Streaming Speakers)"), output("Динамики (MCHOSE V9 PRO)"), output("Virtual Speakers (Virtual Speakers for AudioRelay)")];
        assert!(pick_device("наушники", &outputs).is_empty());
        let offered: Vec<&str> = may_be_headphones(&outputs).iter().map(|o| o.name.as_str()).collect();
        assert_eq!(offered, ["Динамики (MCHOSE V9 PRO)"]);
        assert!(says_headphones("мои наушники") && !says_headphones("телевизор"));
    }

    /// The check of 0.99.0, p. 2: what is said to "at what time?" sets that time, with its minutes, or is asked again.
    #[test]
    fn t7812_the_answer_to_at_what_time_keeps_its_minutes() {
        let now = Local::new(2026, 11, 24, 8, 0).unwrap();
        let day = When::Day { day: Day::Tomorrow, hour: 0, minute: 0 };
        let read = |answer: &str| at_the_hour(&day, answer, None, false, &now).map(|(w, _)| match w {
            When::Day { hour, minute, .. } => format!("{hour:02}:{minute:02}"),
            other => format!("{other:?}"),
        });
        let mut wrong = Vec::new();
        for (answer, time) in [
            ("девять тридцать", "09:30"), ("девять сорок пять", "09:45"), ("9 30", "09:30"), ("19 30", "19:30"), ("nine thirty", "09:30"), ("seven fifteen", "07:15"), ("в девять тридцать", "09:30"),
            ("полдевятого", "08:30"), ("в полдевятого", "08:30"), ("в половине девятого", "08:30"), ("в половине девятого вечера", "20:30"), ("без пятнадцати девять", "08:45"), ("без четверти девять", "08:45"),
            ("9.30", "09:30"), ("9am", "09:00"), ("8pm", "20:00"), ("nine o'clock", "09:00"), ("half past eight", "08:30"), ("quarter to nine", "08:45"), ("around 9", "09:00"),
            ("после обеда", "13:00"), ("с утра", "09:00"), ("рано утром", "09:00"), ("к девяти", "09:00"), ("около девяти", "09:00"), ("примерно в 9", "09:00"), ("можно в 9", "09:00"),
            ("в 8", "08:00"), ("в обед", "13:00"), ("9:00", "09:00"), ("в семь вечера", "19:00"), ("в 3 часа", "15:00"), ("18-30", "18:30"),
        ] {
            if read(answer).as_deref() != Some(time) {
                wrong.push(format!("{answer} => {:?}", read(answer)));
            }
        }
        for answer in ["купи в 5 магазине", "девять ноль пять", "не знаю", "в 9 10 11"] {
            if read(answer).is_some() {
                wrong.push(format!("{answer} => {:?}", read(answer)));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
    #[test]
    fn t7819_an_hour_that_has_passed_today_is_no_button() {
        let today = When::Day { day: Day::Today, hour: 0, minute: 0 };
        let at = |hour| Local::new(2026, 11, 24, hour, 0).unwrap();
        assert_eq!(hour_buttons(&today, &at(8)), ["9:00", "13:00", "19:00"]);
        assert_eq!(hour_buttons(&today, &at(12)), ["13:00", "19:00"]);
        assert!(hour_buttons(&today, &at(20)).is_empty());
        assert_eq!(hour_buttons(&When::Day { day: Day::Tomorrow, hour: 0, minute: 0 }, &at(20)).len(), 3);
    }

    /// The check of 0.99.0, 2A-1: the part of the day said with the request and the afternoon of 1..4 hold for "9:30" too.
    #[test]
    fn t7817_a_time_with_a_colon_keeps_the_part_of_the_day() {
        let now = Local::new(2026, 11, 24, 8, 0).unwrap();
        let tomorrow = When::Day { day: Day::Tomorrow, hour: 0, minute: 0 };
        let read = |answer: &str, part: Option<&str>| {
            at_the_hour(&tomorrow, answer, part, false, &now).map(|(w, _)| match w {
                When::Day { hour, minute, .. } => format!("{hour:02}:{minute:02}"),
                When::At(at) => at.iso(),
                other => format!("{other:?}"),
            })
        };
        let mut wrong = Vec::new();
        for (answer, part, time) in [
            ("в 9:30", Some("вечера"), "21:30"), ("в 9.30", Some("вечера"), "21:30"), ("9:30", Some("вечера"), "21:30"), ("в 8:15", Some("вечера"), "20:15"),
            ("at 9:30", Some("вечера"), "21:30"), ("at 8:45", Some("tonight"), "20:45"), ("в 2:30", Some("дня"), "14:30"), ("в 11", Some("дня"), "11:00"),
            ("в 3:30", None, "15:30"), ("at 2:30", None, "14:30"), ("03:30", None, "03:30"), ("09:30", Some("вечера"), "09:30"),
            // T78.20 p. 2: "9:00" said is a time like any other; only the button is nine as it is written.
            ("19:00", Some("вечера"), "19:00"), ("21:30", Some("вечера"), "21:30"), ("9:00", Some("вечера"), "21:00"), ("9:00", Some("утра"), "09:00"), ("в 12", Some("утра"), "12:00"),
            // The midnight and the night hours after "tomorrow evening" are those after it.
            ("в 12", Some("вечера"), "2026-11-26T00:00"), ("в 12", Some("ночи"), "2026-11-26T00:00"), ("в 12 ночи", None, "2026-11-26T00:00"), ("at 2", Some("tonight"), "2026-11-26T02:00"),
        ] {
            if read(answer, part).as_deref() != Some(time) {
                wrong.push(format!("{answer} {part:?} => {:?}, not {time}", read(answer, part)));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[tokio::test]
    async fn t7820_a_button_is_nine_and_the_same_words_keep_the_evening() {
        let dir = tempfile::tempdir().unwrap();
        let opts = crate::agent::AgentOptions { config_dir: Some(dir.path().to_path_buf()), port_override: Some(0), bind_override: Some("127.0.0.1".into()), client_dist: None, runner: Arc::new(crate::actions::DryRunner), fixed_pair_code: None };
        let voice = Voice { agent: Agent::start(opts).await.unwrap(), apps: Vec::new(), asked: Waiting::default(), lang: "ru".into() };
        let times = || voice.agent.assistant().upcoming(20).iter().map(|r| r.at[11..].to_string()).collect::<Vec<_>>();
        let ask = |text: &str| Talk::Hour { text: text.into(), when: When::Day { day: Day::Tomorrow, hour: 0, minute: 0 }, part: Some("вечера".into()) };

        voice.tell(&ask("слова")).unwrap();
        voice.tell(&Talk::Answer("9:00".into())).unwrap();
        assert_eq!(times(), ["21:00"]);
        voice.tell(&ask("кнопка")).unwrap();
        voice.tell(&Talk::Button("9:00".into())).unwrap();
        assert_eq!(times(), ["09:00", "21:00"]);
    }

    #[tokio::test]
    async fn t7820_a_date_that_is_not_there_is_asked_about() {
        let dir = tempfile::tempdir().unwrap();
        let opts = crate::agent::AgentOptions { config_dir: Some(dir.path().to_path_buf()), port_override: Some(0), bind_override: Some("127.0.0.1".into()), client_dist: None, runner: Arc::new(crate::actions::DryRunner), fixed_pair_code: None };
        let voice = Voice { agent: Agent::start(opts).await.unwrap(), apps: Vec::new(), asked: Waiting::default(), lang: "ru".into() };
        let kept = || voice.agent.assistant().upcoming(20).iter().map(|r| r.at[4..].to_string()).collect::<Vec<_>>();
        let key = |tell: Tell| match tell {
            Tell::Say { key, .. } => key,
            other => panic!("{other:?}"),
        };

        // The hour that was said is kept: the date alone is the answer.
        assert_eq!(key(voice.tell(&Talk::Date { text: "поздравить".into(), time: Some((9, 0)) }).unwrap()), "sched.say_date");
        assert_eq!(key(voice.tell(&Talk::Answer("31 апреля".into())).unwrap()), "sched.say_date", "there is none such either");
        voice.tell(&Talk::Answer("на 28 февраля".into())).unwrap();
        assert_eq!(kept(), ["-02-28T09:00"]);
        // Without an hour it is asked next.
        voice.tell(&Talk::Date { text: "позвонить".into(), time: None }).unwrap();
        assert_eq!(key(voice.tell(&Talk::Answer("первого марта".into())).unwrap()), "sched.say_time");
        voice.tell(&Talk::Button("13:00".into())).unwrap();
        assert_eq!(kept(), ["-02-28T09:00", "-03-01T13:00"]);
        // What is no date is asked once more and then nothing is set.
        voice.tell(&Talk::Date { text: "полить".into(), time: None }).unwrap();
        voice.tell(&Talk::Answer("не знаю".into())).unwrap();
        assert_eq!(key(voice.tell(&Talk::Answer("купи 5 марта хлеб".into())).unwrap()), "sched.say_no_reminder_date");
        assert_eq!(kept().len(), 2);
    }

    /// The check of 0.99.0, p. 5: a bare 5 or 6 answered is asked about; a part of the day, a clock and "today" are not.
    #[test]
    fn t7817_a_bare_five_or_six_answered_is_asked_about() {
        let now = Local::new(2026, 11, 24, 8, 0).unwrap();
        let tomorrow = When::Day { day: Day::Tomorrow, hour: 0, minute: 0 };
        let today = When::Day { day: Day::Today, hour: 0, minute: 0 };
        let bare = |day: &When, answer: &str, part: Option<&str>| at_the_hour(day, answer, part, false, &now).map(|(_, bare)| bare);
        for answer in ["в 5", "в 6", "5", "шесть", "в пять", "в 5 часов", "к шести", "at 6", "в 6:00"] {
            assert_eq!(bare(&tomorrow, answer, None), Some(true), "{answer}");
        }
        for answer in ["в 5 утра", "в шесть вечера", "утром в 5", "с утра в 6", "рано в 5", "06:00", "6:00", "6am", "at 5 pm", "в 7", "в 5:30", "17:00"] {
            assert_eq!(bare(&tomorrow, answer, None), Some(false), "{answer}");
        }
        assert_eq!(bare(&tomorrow, "в 5", Some("вечера")), Some(false), "the part was said with the request");
        assert_eq!(bare(&today, "в 6", None), Some(false), "today it is the nearest one");
    }

    #[tokio::test]
    async fn t7817_morning_or_evening_after_at_what_time() {
        let dir = tempfile::tempdir().unwrap();
        let opts = crate::agent::AgentOptions { config_dir: Some(dir.path().to_path_buf()), port_override: Some(0), bind_override: Some("127.0.0.1".into()), client_dist: None, runner: Arc::new(crate::actions::DryRunner), fixed_pair_code: None };
        let voice = Voice { agent: Agent::start(opts).await.unwrap(), apps: Vec::new(), asked: Waiting::default(), lang: "ru".into() };
        let day = When::Day { day: Day::Tomorrow, hour: 0, minute: 0 };
        let times = || voice.agent.assistant().upcoming(20).iter().map(|r| r.at[11..].to_string()).collect::<Vec<_>>();

        voice.tell(&Talk::Hour { text: "позвонить".into(), when: day.clone(), part: None }).unwrap();
        assert_eq!(voice.tell(&Talk::Answer("в 5".into())).unwrap(), Tell::say("sched.say_half", &[("hour", "5")]));
        assert!(reminder_waits(&voice.asked) && times().is_empty(), "nothing is set yet");
        voice.tell(&Talk::Answer("вечером".into())).unwrap();
        assert_eq!(times(), ["17:00"]);

        // What is to be done says the morning: no question.
        voice.tell(&Talk::Hour { text: "встать".into(), when: day, part: None }).unwrap();
        voice.tell(&Talk::Answer("в 6".into())).unwrap();
        assert!(times().contains(&"06:00".to_string()));
    }

    /// T75.6: the owner said the whole phrase again instead of the time: it is read as that schedule.
    #[test]
    fn t756_the_answer_to_at_what_time_is_a_time_or_the_whole_phrase_again() {
        let asked = Said { when: SaidWhen::Time { at: None, days: vec![1, 2, 3, 4, 5, 6, 7] }, steps: vec![Do::Weather] };
        let at = |text: &str| time_answer(&asked, text).map(|s| (s.when, s.steps.len()));
        let time = |at: &str| SaidWhen::Time { at: Some(at.into()), days: vec![1, 2, 3, 4, 5, 6, 7] };
        assert_eq!(at("в девять"), Some((time("09:00"), 1)));
        assert_eq!(at("каждый день двенадцать часов ночи и пять минут открой калькулятор и скажи погоду"), Some((time("00:05"), 2)));
        assert_eq!(at("каждый день открой калькулятор"), None, "still no time");
        assert_eq!(at("ну как обычно"), None);
    }

    #[test]
    fn t763_the_answer_to_morning_or_evening() {
        for (text, hour) in [("утра", 6), ("Утром.", 6), ("в 6 утра", 6), ("вечером", 18), ("вечера", 18), ("в шесть вечера", 18), ("18:00", 18), ("in the evening", 18), ("6 a.m.", 6)] {
            assert_eq!(half_answer(text, 6), Some((hour, 0)), "{text}");
        }
        assert_eq!(half_answer("в семь вечера", 6), Some((19, 0)), "another time said is taken");
        for text in ["не знаю", "в 6", "шесть", "ну ладно", "не утром, а вечером", "кто вечером звонил", "что мне вечером приготовить", "вечеромнапомни каждый день в 9 вечера пить таблетки"] {
            assert_eq!(half_answer(text, 6), None, "{text}");
        }
    }

    /// T76.3: one question, and only its answer sets the reminder.
    #[tokio::test]
    async fn t763_a_reminder_waits_for_morning_or_evening() {
        let dir = tempfile::tempdir().unwrap();
        let opts = crate::agent::AgentOptions { config_dir: Some(dir.path().to_path_buf()), port_override: Some(0), bind_override: Some("127.0.0.1".into()), client_dist: None, runner: Arc::new(crate::actions::DryRunner), fixed_pair_code: None };
        let voice = Voice { agent: Agent::start(opts).await.unwrap(), apps: Vec::new(), asked: Waiting::default(), lang: "ru".into() };
        let ask = Talk::Half { text: "позвонить".into(), when: When::Day { day: crate::assistant::Day::Tomorrow, hour: 6, minute: 0 }, repeat: None };
        let set = || voice.agent.assistant().upcoming(5);

        assert_eq!(voice.tell(&ask).unwrap(), Tell::say("sched.say_half", &[("hour", "6")]));
        assert!(reminder_waits(&voice.asked) && set().is_empty(), "nothing is set yet");
        let Tell::Say { text, .. } = voice.tell(&Talk::Answer("вечером".into())).unwrap() else { panic!("no reply") };
        assert!(text.contains("позвонить") && text.contains("18:00"), "{text}");
        assert_eq!(set().iter().map(|r| &r.at[11..]).collect::<Vec<_>>(), ["18:00"]);
        assert!(!waits(&voice.asked));

        // No answer that can be read: asked once more, then nothing is set.
        voice.tell(&ask).unwrap();
        assert_eq!(voice.tell(&Talk::Answer("ну не знаю".into())).unwrap(), Tell::say("sched.say_half", &[("options", ""), ("hour", "6")]));
        assert_eq!(voice.tell(&Talk::Answer("как обычно".into())).unwrap(), Tell::say("sched.say_no_reminder", &[]));
        assert_eq!(set().len(), 1);
    }

    /// T78.12: "At what time?" with three buttons; a spoken answer or a button sets the reminder, nothing else does.
    #[tokio::test]
    async fn t7812_a_reminder_without_an_hour_is_asked_about() {
        let dir = tempfile::tempdir().unwrap();
        let opts = crate::agent::AgentOptions { config_dir: Some(dir.path().to_path_buf()), port_override: Some(0), bind_override: Some("127.0.0.1".into()), client_dist: None, runner: Arc::new(crate::actions::DryRunner), fixed_pair_code: None };
        let voice = Voice { agent: Agent::start(opts).await.unwrap(), apps: Vec::new(), asked: Waiting::default(), lang: "ru".into() };
        let ask = |part: Option<&str>| Talk::Hour { text: "купить хлеб".into(), when: When::Day { day: crate::assistant::Day::Tomorrow, hour: 0, minute: 0 }, part: part.map(String::from) };
        let asks = |tell: Tell| matches!(tell, Tell::Say { key, options, .. } if key == "sched.say_time" && options == ["9:00", "13:00", "19:00"]);
        let times = || voice.agent.assistant().upcoming(20).iter().map(|r| r.at[11..].to_string()).collect::<Vec<_>>();

        assert!(asks(voice.tell(&ask(None)).unwrap()));
        assert!(reminder_waits(&voice.asked) && times().is_empty(), "nothing is set yet");
        let Tell::Say { text, .. } = voice.tell(&Talk::Answer("в семь вечера".into())).unwrap() else { panic!("no reply") };
        assert!(text.contains("купить хлеб") && text.contains("19:00"), "{text}");
        assert!(!waits(&voice.asked));
        // A button, a bare hour, a part of the day alone, and the part said with the request.
        for (part, answer) in [(None, "13:00"), (None, "в 8"), (None, "в обед"), (None, "утром"), (Some("вечера"), "в 7"), (None, "в 3 часа")] {
            voice.tell(&ask(part)).unwrap();
            voice.tell(&Talk::Answer(answer.into())).unwrap();
        }
        let mut set = times();
        set.sort();
        assert_eq!(set, ["08:00", "09:00", "13:00", "13:00", "15:00", "19:00", "19:00"]);

        // No answer that can be read: asked once more, then nothing is set.
        voice.tell(&ask(None)).unwrap();
        assert!(asks(voice.tell(&Talk::Answer("ну не знаю".into())).unwrap()));
        assert_eq!(voice.tell(&Talk::Answer("купи в 5 магазине".into())).unwrap(), Tell::say("sched.say_no_reminder_time", &[]));
        assert_eq!(times().len(), 7);

        // A time of today that has passed is asked about again.
        let past = Talk::Hour { text: "полить".into(), when: When::At(Local::from_minutes(Local::now().minutes() - 1440)), part: None };
        voice.tell(&past).unwrap();
        assert!(asks(voice.tell(&Talk::Answer("9:00".into())).unwrap()));
        assert_eq!(times().len(), 7);
    }

    #[test]
    fn t782_the_whole_name_of_a_button_wins_over_a_shorter_one() {
        let options = vec!["Outlook".to_string(), "Outlook (classic)".to_string()];
        assert_eq!(chosen("Outlook", &options), None, "the word alone fits both");
    }

    #[tokio::test]
    async fn t782_the_question_carries_its_names_and_the_button_name_is_understood() {
        let dir = tempfile::tempdir().unwrap();
        let opts = crate::agent::AgentOptions { config_dir: Some(dir.path().to_path_buf()), port_override: Some(0), bind_override: Some("127.0.0.1".into()), client_dist: None, runner: Arc::new(crate::actions::DryRunner), fixed_pair_code: None };
        let apps = ["Outlook", "Outlook (classic)"].map(|n| (n.to_string(), format!(r"C:\p\{n}.exe"))).to_vec();
        let voice = Voice { agent: Agent::start(opts).await.unwrap(), apps, asked: Waiting::default(), lang: "ru".into() };
        let said = Said { when: SaidWhen::Time { at: Some("09:00".into()), days: vec![1] }, steps: vec![Do::Open("почту".into())] };
        let Tell::Say { key, options, .. } = voice.tell(&Talk::Add(said)).unwrap() else { panic!("no question") };
        assert_eq!((key.as_str(), options.len()), ("sched.say_which_mail", 2));
        let answered = voice.tell(&Talk::Answer(options[0].clone())).unwrap();
        assert!(matches!(answered, Tell::Card { .. }), "{answered:?}");
    }

    #[test]
    fn t753_the_answer_to_the_question_is_a_name_or_a_number() {
        let options = vec!["Outlook".to_string(), "Mozilla Thunderbird".to_string()];
        assert_eq!(chosen("Outlook.", &options), Some(0));
        assert_eq!(chosen("вторую", &options), Some(1));
        assert_eq!(chosen("thunderbird давай", &options), Some(1));
        assert_eq!(chosen("открой калькулятор", &options), None);
    }
}
