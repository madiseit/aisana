//! T75.3: schedules by voice on this PC - the words of a phrase become the programs, the headphones and the modes that
//! are here. When a word means several, one question is asked. Nothing is kept before the "yes" to the card.

use std::time::Instant;

use super::schedules::PcCatalog;
use super::*;
use crate::assistant::{Local, Repeat, When};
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
    waiting.lock().unwrap().as_ref().is_some_and(|a| a.at.elapsed() < WAITS && matches!(a.slot, Slot::Half { .. }))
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
        if !matches!(talk, Talk::Answer(_)) {
            *self.asked.lock().unwrap() = None;
        }
        Ok(match talk {
            Talk::Add(said) => self.resolve(said.clone()),
            Talk::Model(_) => Tell::NotOne,
            Talk::Answer(text) => self.answer(text)?,
            Talk::Keep(draft) => self.keep(draft),
            Talk::List => self.list(),
            Talk::Off(name) => self.off(name)?,
            Talk::Half { text, when, repeat } => self.ask_half(text.clone(), when.clone(), *repeat),
        })
    }

    fn ask_half(&self, text: String, when: When, repeat: Option<Repeat>) -> Tell {
        let tell = Tell::say("sched.say_half", &[("hour", &hour_of(&when).to_string())]);
        let said = Said { when: SaidWhen::Audio { device: String::new() }, steps: Vec::new() };
        *self.asked.lock().unwrap() = Some(Asked { at: Instant::now(), said, slot: Slot::Half { text, when, repeat }, options: Vec::new(), key: "sched.say_half".into(), again: false });
        tell
    }

    /// The reminder that was asked about, at the hour that was answered. An unclear answer sets nothing.
    fn half(&self, asked: Asked, answer: &str) -> Result<Tell, String> {
        let Slot::Half { text, when, repeat } = &asked.slot else { return Ok(Tell::NotOne) };
        let Some((hour, minute)) = half_answer(answer, hour_of(when)) else { return Ok(self.again(asked)) };
        let now = Local::now();
        let when = moved(when, hour, minute);
        let r = self.agent.assistant().add_reminder_repeat(text, &when, *repeat, &now)?;
        let line = crate::voice::worded::reminder_set_as(&r, &when, &now, &self.lang);
        // A key that no dictionary of schedules has: the text is already in the language of the request.
        let text = crate::voice::said::said(&self.lang, crate::voice::said::Said::Reminder(&line));
        Ok(Tell::Say { key: String::new(), args: Vec::new(), text, options: Vec::new() })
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

    fn answer(&self, text: &str) -> Result<Tell, String> {
        let Some(mut asked) = self.asked.lock().unwrap().take().filter(|a| a.at.elapsed() < WAITS) else { return Ok(Tell::NotOne) };
        if matches!(asked.slot, Slot::Half { .. }) {
            return self.half(asked, text);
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
