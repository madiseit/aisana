//! T75.3: schedules by voice on this PC - the words of a phrase become the programs, the headphones and the modes that
//! are here. When a word means several, one question is asked. Nothing is kept before the "yes" to the card.

use std::time::Instant;

use super::schedules::PcCatalog;
use super::*;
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
}

/// The one question that waits for its answer.
pub(super) struct Asked {
    at: Instant,
    said: Said,
    slot: Slot,
    options: Vec<String>,
}

pub(super) type Waiting = Arc<Mutex<Option<Asked>>>;

pub(super) fn waits(waiting: &Waiting) -> bool {
    waiting.lock().unwrap().as_ref().is_some_and(|a| a.at.elapsed() < WAITS)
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
        *self.asked.lock().unwrap() = Some(Asked { at: Instant::now(), said, slot, options });
        Tell::say(key, &[("options", &shown)])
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
        })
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
        Ok(match &asked.slot {
            Slot::Time => match (said::time_of(text), &mut asked.said.when) {
                (Some(time), SaidWhen::Time { at, .. }) => {
                    *at = Some(time);
                    self.resolve(asked.said)
                }
                _ => Tell::NotOne,
            },
            Slot::Device => match chosen(text, &asked.options) {
                Some(i) => {
                    asked.said.when = SaidWhen::Audio { device: asked.options[i].clone() };
                    self.resolve(asked.said)
                }
                None => Tell::NotOne,
            },
            Slot::Step(at) => match (chosen(text, &asked.options), asked.said.steps.get_mut(*at)) {
                (Some(i), Some(step)) => {
                    *step = Do::Open(asked.options[i].clone());
                    self.resolve(asked.said)
                }
                _ => Tell::NotOne,
            },
            Slot::Off(ids) => match chosen(text, &asked.options) {
                Some(i) => self.turn_off(&ids[i], &asked.options[i])?,
                None => Tell::NotOne,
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

    #[test]
    fn t753_the_answer_to_the_question_is_a_name_or_a_number() {
        let options = vec!["Outlook".to_string(), "Mozilla Thunderbird".to_string()];
        assert_eq!(chosen("Outlook.", &options), Some(0));
        assert_eq!(chosen("вторую", &options), Some(1));
        assert_eq!(chosen("thunderbird давай", &options), Some(1));
        assert_eq!(chosen("открой калькулятор", &options), None);
    }
}
