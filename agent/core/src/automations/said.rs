//! T75.3: what is said about schedules. The rules read Russian and English without the model; what has the marks of a
//! schedule and is not read by them goes to the model (`Read::Unclear`), which answers with the same types. Nothing here
//! makes a schedule: the host names the programs and the outputs of this PC, checks the draft and shows it for a "yes".

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Draft, Edge, MAX_OFFSET, MAX_STEPS, MAX_TEXT, MAX_VOLUME, MIN_OFFSET};
use crate::voice::timephrase::{clock_at, ENGLISH_NIGHTS, EVENINGS, MORNINGS, NIGHTS};

/// When, in words: the time, the output or the meeting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum When {
    /// `at: None`: the days were said and the time was not.
    Time { at: Option<String>, days: Vec<u8> },
    /// `device` as said; empty or "headphones" means any headphones of this PC.
    Audio { device: String },
    Calendar {
        edge: Edge,
        offset: i32,
        #[serde(default)]
        title: Option<String>,
        #[serde(default)]
        once: bool,
    },
}

/// What, in words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "do", content = "with", rename_all = "snake_case")]
pub enum Do {
    Open(String),
    Mode(String),
    Music,
    Volume(u8),
    Weather,
    Brief,
    Say(String),
    Remind(String),
    /// Something a schedule cannot do: it is answered honestly.
    Other(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Said {
    pub when: When,
    pub steps: Vec<Do>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Read {
    /// Nothing to do with schedules.
    No,
    /// "Remind me every Friday ..." stays a repeating reminder.
    Reminder,
    Schedule(Said),
    /// It sounds like a schedule and the rules do not read it: the model is asked.
    Unclear,
    List,
    /// "Turn off the schedule ...": the words that name it, maybe none.
    Off(String),
}

/// What the voice asks the PC to do with schedules: the payload of `ToolCall::Schedules`.
#[derive(Debug, Clone, PartialEq)]
pub enum Talk {
    Add(Said),
    /// The rules did not read it: the model is asked.
    Model(String),
    /// The answer to the one question of the PC.
    Answer(String),
    /// T78.20: a button of that question was pressed: the name on it. Not words: a button "9:00" is nine o'clock
    /// whatever part of the day was said with the request.
    Button(String),
    /// T78.20: a reminder for a date that is not in the calendar: "What date?" is asked. `time`: the hour that was said.
    Date { text: String, time: Option<(u32, u32)> },
    /// The "yes" to the card.
    Keep(Box<Draft>),
    List,
    Off(String),
    /// T76.3: a reminder whose bare 5 or 6 could be the morning or the evening: asked about before it is set.
    Half { text: String, when: crate::assistant::When, repeat: Option<crate::assistant::Repeat> },
    /// T78.12: a reminder with a day and no hour: "At what time?" before it is set. The clock of `when` is not used;
    /// `part` is the part of the day said beside the day ("tomorrow evening").
    Hour { text: String, when: crate::assistant::When, part: Option<String> },
}

/// The answer of the PC, carried through the executor as text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Tell {
    /// The card with "Turn on" and "Cancel".
    Card { draft: Draft, phrase: String },
    /// A line of the dictionaries (`sched.say_*`) with its arguments; `text` is the English of it.
    Say {
        key: String,
        args: Vec<(String, String)>,
        text: String,
        /// T78.2: all the names a "which one?" is asked about: the buttons of the question.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        options: Vec<String>,
    },
    /// Not about a schedule after all: the phrase goes on as usual.
    NotOne,
}

const TOLD: &str = "\u{2}schedule ";

impl Tell {
    pub fn encode(&self) -> String {
        format!("{TOLD}{}", serde_json::to_string(self).unwrap_or_default())
    }

    pub fn decode(reply: &str) -> Option<Tell> {
        serde_json::from_str(reply.strip_prefix(TOLD)?).ok()
    }

    pub fn say(key: &str, args: &[(&str, &str)]) -> Tell {
        let text = super::words::say("en", key, args).unwrap_or_default();
        Tell::Say { key: key.to_string(), args: args.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), text, options: Vec::new() }
    }

    pub fn with_options(mut self, names: &[String]) -> Tell {
        if let Tell::Say { options, .. } = &mut self {
            *options = names.to_vec();
        }
        self
    }
}

/// The lines the PC answers with: a key that travels as text is one of these.
pub const SAY_KEYS: [&str; 24] = [
    "sched.say_date",
    "sched.say_no_reminder_date",
    "sched.say_half",
    "sched.say_no_reminder",
    "sched.say_no_reminder_time",
    "sched.say_added",
    "sched.say_which_mail",
    "sched.say_which",
    "sched.say_which_device",
    "sched.say_time",
    "sched.say_no_app",
    "sched.say_no_mode",
    "sched.say_no_device",
    "sched.say_no_calendar",
    "sched.say_cannot",
    "sched.say_not_added",
    "sched.say_list",
    "sched.say_list_empty",
    "sched.say_off",
    "sched.say_no_such",
    "sched.say_which_off",
    "sched.say_pc_only",
    "sched.say_not_read",
    "sched.say_no_time",
];

/// The arguments of `automation_add` as the model writes them; only the values of its schema are taken.
pub fn from_args(args: &serde_json::Map<String, Value>) -> Option<Said> {
    let text = |v: &Value, key: &str| v.get(key).and_then(Value::as_str).map(|s| s.trim().chars().take(MAX_TEXT).collect::<String>()).filter(|s| !s.is_empty());
    let trigger = args.get("trigger")?;
    let when = match trigger.get("type")?.as_str()? {
        "time" => {
            let mut days: Vec<u8> = trigger.get("days")?.as_array()?.iter().filter_map(Value::as_u64).filter(|d| (1..=7).contains(d)).map(|d| d as u8).collect();
            days.sort_unstable();
            days.dedup();
            let at = text(trigger, "at").filter(|at| super::minutes_of(at).is_some());
            (!days.is_empty()).then_some(When::Time { at, days })?
        }
        "audio" => When::Audio { device: text(trigger, "device").unwrap_or_default() },
        "calendar" => When::Calendar {
            edge: if trigger.get("edge")?.as_str()? == "start" { Edge::Start } else { Edge::End },
            offset: trigger.get("offsetMin").and_then(Value::as_i64).unwrap_or(0).clamp(i64::from(MIN_OFFSET), i64::from(MAX_OFFSET)) as i32,
            title: text(trigger, "match"),
            once: false,
        },
        _ => return None,
    };
    let steps = args.get("steps")?.as_array()?;
    if steps.is_empty() || steps.len() > MAX_STEPS {
        return None;
    }
    let steps = steps
        .iter()
        .map(|step| {
            Some(match step.get("do")?.as_str()? {
                "open_app" => Do::Open(text(step, "app")?),
                "mode" => Do::Mode(text(step, "name")?),
                "music_play" => Do::Music,
                "volume" => Do::Volume(step.get("level")?.as_u64()?.min(u64::from(MAX_VOLUME)) as u8),
                "say" => match step.get("what")?.as_str()? {
                    "weather" => Do::Weather,
                    "brief" => Do::Brief,
                    _ => Do::Say(text(step, "text")?),
                },
                "remind" => Do::Remind(text(step, "text")?),
                "other" => Do::Other(text(step, "text").unwrap_or_default()),
                _ => return None,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Said { when, steps })
}

/// "9", "в 9 утра", "ноль часов пять минут": the answer to "at what time?".
pub fn time_of(text: &str) -> Option<String> {
    let low: Vec<String> = words(text).into_iter().map(|w| w.low).collect();
    (0..low.len()).find_map(|at| {
        let said = clock_at(&low, at)?;
        let whole = low.get(said.to).is_none_or(|w| matches!(w.as_str(), "пожалуйста" | "please"));
        // A bare number is the hour when it is the answer itself.
        let bare = whole && (at == 0 || after_at(&low, at));
        (said.clear || said.pair || bare).then(|| format!("{:02}:{:02}", said.hour, said.minute))
    })
}

fn after_at(low: &[String], at: usize) -> bool {
    at > 0 && matches!(low[at - 1].as_str(), "в" | "во" | "к" | "at")
}
const EVERY_DAY: [u8; 7] = [1, 2, 3, 4, 5, 6, 7];

/// A word of the phrase: as compared (lower case, ё as е, no punctuation) and as said, with what follows it.
struct Word {
    low: String,
    said: String,
    comma: bool,
}

fn words(text: &str) -> Vec<Word> {
    text.split_whitespace()
        .filter_map(|w| {
            let said = w.trim_matches(|c: char| !c.is_alphanumeric() && c != '%').to_string();
            let low = said.to_lowercase().replace('ё', "е");
            let comma = w.ends_with([',', ';', '.']);
            (!low.is_empty()).then_some(Word { low, said, comma })
        })
        .collect()
}

/// The words `[at..]` begin with `pattern`: words separated by spaces, alternatives by `|`, a trailing `*` any ending.
fn starts(words: &[Word], at: usize, pattern: &str) -> Option<usize> {
    let mut n = at;
    for part in pattern.split(' ') {
        let word = &words.get(n)?.low;
        let fits = part.split('|').any(|p| match p.strip_suffix('*') {
            Some(stem) => word.starts_with(stem),
            None => word == p,
        });
        if !fits {
            return None;
        }
        n += 1;
    }
    Some(n)
}

/// The first place where one of `patterns` is said: (begin, end).
fn find(words: &[Word], patterns: &[&str]) -> Option<(usize, usize)> {
    (0..words.len()).find_map(|at| patterns.iter().find_map(|p| starts(words, at, p)).map(|end| (at, end)))
}

fn number(word: &str) -> Option<u32> {
    if let Ok(n) = word.parse() {
        return Some(n);
    }
    const SPOKEN: [(&str, &str); 12] = [
        ("один|одну|час|one", "1"),
        ("два|две|two", "2"),
        ("три|three", "3"),
        ("четыре|four", "4"),
        ("пять|five", "5"),
        ("шесть|six", "6"),
        ("семь|seven", "7"),
        ("восемь|eight", "8"),
        ("девять|nine", "9"),
        ("десять|ten", "10"),
        ("одиннадцать|eleven", "11"),
        ("двенадцать|twelve|полдень|noon", "12"),
    ];
    SPOKEN.iter().find(|(forms, _)| forms.split('|').any(|f| f == word)).and_then(|(_, n)| n.parse().ok())
}

/// What the days of a series say about an hour with no part of the day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Daytime {
    Any,
    /// "every evening at 9" is 21:00.
    Evening,
    /// "каждую ночь в 3" is 03:00, "в 11" is 23:00.
    Night,
    /// T75.9: "every night at 6" is 18:00, as "tonight" is.
    EnglishNight,
}

/// "в 9", "в 9:30", "ноль часов пять минут", "at 9 pm": the clock and the words it took.
fn clock(words: &[Word], daytime: Daytime) -> Option<(String, usize, usize)> {
    let low: Vec<String> = words.iter().map(|w| w.low.clone()).collect();
    (0..low.len()).find_map(|at| {
        let said = clock_at(&low, at)?;
        let after = after_at(&low, at);
        if !(said.clear || after) {
            return None;
        }
        let pm = |from: u32| (from..12).contains(&said.hour);
        let hour = match daytime {
            Daytime::Evening | Daytime::Night | Daytime::EnglishNight if !said.part && said.hour == 12 => 0,
            Daytime::Evening if !said.part && pm(1) => said.hour + 12,
            Daytime::Night if !said.part && pm(7) => said.hour + 12,
            Daytime::EnglishNight if !said.part && pm(5) => said.hour + 12,
            _ => said.hour,
        };
        let from = said.before.map_or(at - usize::from(after), |(from, _)| from);
        Some((format!("{hour:02}:{:02}", said.minute), from, said.to))
    })
}
const WEEKDAYS: [&str; 7] = [
    "понедельник*|monday|mondays",
    "вторник*|tuesday|tuesdays",
    "сред|среду|среда|средам|средамъ|wednesday|wednesdays",
    "четверг*|thursday|thursdays",
    "пятниц*|friday|fridays",
    "суббот*|saturday|saturdays",
    "воскресень*|sunday|sundays",
];

fn weekday(word: &Word) -> Option<u8> {
    let one = std::slice::from_ref(word);
    WEEKDAYS.iter().position(|p| starts(one, 0, p).is_some()).map(|i| i as u8 + 1)
}

/// The days of a series and the words that say it: (days, daytime, begin, end).
fn series(words: &[Word]) -> Option<(Vec<u8>, Daytime, usize, usize)> {
    // "по понедельникам, средам и пятницам", "on mondays and fridays", "каждый вторник"
    let lead = ["по", "on", "каждый|каждую|каждое", "every|each"];
    for at in 0..words.len() {
        if !lead.iter().any(|p| starts(words, at, p).is_some()) {
            continue;
        }
        let mut days = Vec::new();
        let mut end = at + 1;
        while let Some(word) = words.get(end) {
            match weekday(word) {
                Some(day) => days.push(day),
                None if !days.is_empty() && matches!(word.low.as_str(), "и" | "and") && words.get(end + 1).is_some_and(|w| weekday(w).is_some()) => {}
                None => break,
            }
            end += 1;
        }
        if !days.is_empty() {
            days.sort_unstable();
            days.dedup();
            return Some((days, Daytime::Any, at, end));
        }
    }
    let fixed: [(&[&str], &[u8], Daytime); 7] = [
        (&["по будн* дням", "по будням", "в будни", "по рабочим дням", "в рабочие дни", "on weekdays", "every weekday", "each weekday", "every working day", "on work days"], &[1, 2, 3, 4, 5], Daytime::Any),
        (&["по выходным дням", "по выходным", "в выходные", "on weekends", "every weekend", "each weekend"], &[6, 7], Daytime::Any),
        (&EVENINGS, &EVERY_DAY, Daytime::Evening),
        (&NIGHTS, &EVERY_DAY, Daytime::Night),
        (&ENGLISH_NIGHTS, &EVERY_DAY, Daytime::EnglishNight),
        (&MORNINGS, &EVERY_DAY, Daytime::Any),
        (&["каждый день", "ежедневно", "every day", "each day", "daily"], &EVERY_DAY, Daytime::Any),
    ];
    fixed.iter().find_map(|(patterns, days, daytime)| find(words, patterns).map(|(a, b)| (days.to_vec(), *daytime, a, b)))
}
/// The verbs a step begins with.
const OPEN: &str = "открой|открывай|открыть|открывать|запусти|запускай|запустить|запускать|open|launch|start";
const PLAY: &str = "включи|включай|включить|включать|запусти|запускай|поставь|продолжи|продолжай|turn|play|resume|start";
const TELL: &str = "скажи|говори|сказать|расскажи|рассказывай|рассказать|озвучь|say|tell|read";
const REMIND: &str = "напомни|напоминай|напомнить|напоминать|напоминание|remind";
const OTHER: &str = "выключи|выключай|выключить|отключи|закрой|закрывай|закрыть|отправь|отправляй|напиши|удали|нажми|напечатай|перезагрузи|заблокируй|сделай|turn|close|send|write|delete|press|type|shut|lock|restart";

fn is_verb(word: &str) -> bool {
    [OPEN, PLAY, TELL, REMIND, OTHER].iter().any(|verbs| verbs.split('|').any(|v| v == word)) || word.starts_with("громкост") || matches!(word, "volume" | "режим" | "set")
}

/// The phrase cut into steps: at "и", "then", a comma - but only where a new step begins, so that a text keeps its "and".
fn parts(words: &[Word]) -> Vec<&[Word]> {
    let joiner = |w: &str| matches!(w, "и" | "а" | "потом" | "затем" | "после" | "этого" | "еще" | "также" | "and" | "then" | "also" | "after" | "that");
    let mut out = Vec::new();
    let mut from = 0;
    while words.get(from).is_some_and(|w| joiner(&w.low) || matches!(w.low.as_str(), "то" | "мне" | "пожалуйста" | "please")) {
        from += 1;
    }
    let mut at = from + 1;
    while at < words.len() {
        let mut next = at;
        while words.get(next).is_some_and(|w| joiner(&w.low)) {
            next += 1;
        }
        let cut = (next > at || words[at - 1].comma) && words.get(next).is_some_and(|w| is_verb(&w.low));
        if cut {
            out.push(&words[from..at]);
            from = next;
            at = next + 1;
        } else {
            at += 1;
        }
    }
    if from < words.len() {
        out.push(&words[from..]);
    }
    out
}

fn said(words: &[Word]) -> String {
    let text = words.iter().map(|w| w.said.as_str()).collect::<Vec<_>>().join(" ");
    text.chars().take(MAX_TEXT).collect()
}

fn step(part: &[Word]) -> Option<Do> {
    let skip = |mut at: usize, fillers: &[&str]| {
        while part.get(at).is_some_and(|w| fillers.contains(&w.low.as_str())) {
            at += 1;
        }
        at
    };
    let first = &part.first()?.low;
    let verb = |verbs: &str| verbs.split('|').any(|v| v == first);
    let has = |patterns: &[&str]| find(part, patterns).is_some();
    if verb(REMIND) {
        let at = skip(1, &["мне", "me", "что", "чтобы", "to", "about", "про", "о", "об"]);
        return Some(Do::Remind(said(&part[at..])));
    }
    if has(&["громкост*", "volume"]) {
        let level = part.iter().find_map(|w| number(w.low.trim_end_matches('%')));
        return Some(level.map_or_else(|| Do::Other(said(part)), |n| Do::Volume(n.min(u32::from(MAX_VOLUME)) as u8)));
    }
    if (verb(PLAY) || first == "музыка" || first == "music") && has(&["музык*", "music"]) {
        // T75.6: "turn off", "на паузу" ask for the opposite of the step: a schedule has no such one. T75.8: nor has it
        // one that makes what plays quieter or louder; a level said by number is the step of the loudness above.
        let other = has(&[
            "off", "stop", "pause", "паузу|паузе|пауза", "выключи|выключай|выключить|отключи|отключай|отключить|останови|останавливай|остановить|выруби|заглуши",
            "down|up|lower|louder|quieter", "потише|тише|погромче|громче",
        ]);
        return Some(if other { Do::Other(said(part)) } else { Do::Music });
    }
    if verb(TELL) {
        if has(&["погод*", "прогноз*", "weather", "forecast"]) {
            return Some(Do::Weather);
        }
        if has(&["сводк*", "brief|briefing", "план на день", "my day", "мой день"]) {
            return Some(Do::Brief);
        }
        let at = skip(1, &["мне", "me", "что"]);
        return Some(if at < part.len() { Do::Say(said(&part[at..])) } else { Do::Other(said(part)) });
    }
    if matches!(first.as_str(), "погода" | "прогноз" | "weather") {
        return Some(Do::Weather);
    }
    if matches!(first.as_str(), "сводка" | "сводку" | "brief") {
        return Some(Do::Brief);
    }
    // "включи режим работа", "turn on work mode"
    let mode_word = part.iter().position(|w| matches!(w.low.as_str(), "режим" | "mode"));
    if let Some(at) = mode_word {
        let name = if part[at].low == "режим" { said(&part[at + 1..]) } else { said(&part[skip(1, &["on", "the", "to"]).min(at)..at]) };
        return Some(if name.is_empty() { Do::Other(said(part)) } else { Do::Mode(name) });
    }
    if verb(OPEN) {
        let at = skip(1, &["мне", "программу", "приложение", "the", "my", "мою", "мой", "app", "up"]);
        return Some(if at < part.len() { Do::Open(said(&part[at..])) } else { Do::Other(said(part)) });
    }
    Some(Do::Other(said(part)))
}

fn steps(words: &[Word]) -> Vec<Do> {
    parts(words).into_iter().filter_map(step).collect()
}

/// The words of a device or a meeting title: up to a comma or the first verb of a step.
fn until_step(words: &[Word], from: usize) -> usize {
    let mut at = from;
    while at < words.len() {
        if at > from && (is_verb(&words[at].low) || matches!(words[at].low.as_str(), "то" | "тогда" | "then") || words[at].low == "и" && words.get(at + 1).is_some_and(|w| is_verb(&w.low))) {
            break;
        }
        if words[at].comma {
            return at + 1;
        }
        at += 1;
    }
    at
}

const MEETING: &str = "встреч*|совещани*|созвон*|митинг*|планерк*|meeting|meetings|call|calls";

/// "когда закончится встреча", "за 5 минут до встречи", "after each meeting": (when, begin, end).
fn meeting(words: &[Word]) -> Option<(When, usize, usize)> {
    let fill = |mut at: usize| {
        while words.get(at).is_some_and(|w| matches!(w.low.as_str(), "каждой" | "каждая" | "каждую" | "очередной" | "очередная" | "следующей" | "следующая" | "любой" | "любая" | "a" | "an" | "the" | "each" | "every" | "my" | "next" | "of" | "начала" | "конца" | "окончания")) {
            at += 1;
        }
        at
    };
    let noun = |at: usize| starts(words, fill(at), MEETING).map(|end| (end, words[at..end].iter().any(|w| w.low.starts_with("следующ") || w.low == "next")));
    for at in 0..words.len() {
        // "за 10 минут до (начала|конца) встречи", "10 minutes before a meeting"
        let lead = starts(words, at, "за").unwrap_or(at);
        let amount = words.get(lead).and_then(|w| number(&w.low)).and_then(|n| starts(words, lead + 1, "минут*|мин|minute|minutes|min").map(|next| (n as i32, next)));
        let (minutes, mut next) = match amount {
            Some((n, next)) => (n, next),
            None => (0, at),
        };
        let found = if let Some(after) = starts(words, next, "до|перед|before") {
            next = after;
            let end_of = words.get(next).is_some_and(|w| matches!(w.low.as_str(), "конца" | "окончания" | "end"));
            noun(next).map(|(end, once)| (if end_of { Edge::End } else { Edge::Start }, -minutes, end, once))
        } else if let Some(after) = starts(words, next, "после|after|через") {
            next = after;
            let start_of = words.get(next).is_some_and(|w| w.low == "начала");
            noun(next).map(|(end, once)| (if start_of { Edge::Start } else { Edge::End }, minutes, end, once))
        } else if let Some(after) = starts(words, next, "когда|when|whenever|как").map(|n| starts(words, n, "только").unwrap_or(n)) {
            next = after;
            let verb_end = "закончится|заканчивается|кончится|кончается|завершится";
            let verb_start = "начнется|начинается|стартует";
            if let Some(v) = starts(words, next, verb_end).map(|n| (Edge::End, n)).or_else(|| starts(words, next, verb_start).map(|n| (Edge::Start, n))) {
                noun(v.1).map(|(end, once)| (v.0, 0, end, once))
            } else {
                noun(next).and_then(|(end, once)| {
                    starts(words, end, verb_end)
                        .map(|n| (Edge::End, 0, n, once))
                        .or_else(|| starts(words, end, verb_start).map(|n| (Edge::Start, 0, n, once)))
                        .or_else(|| starts(words, end, "ends|finishes").or_else(|| starts(words, end, "is over|finished")).map(|n| (Edge::End, 0, n, once)))
                        .or_else(|| starts(words, end, "starts|begins").map(|n| (Edge::Start, 0, n, once)))
                })
            }
        } else {
            None
        };
        let Some((edge, offset, mut end, once)) = found else { continue };
        // "встречи про бюджет", "a meeting about the budget"
        let mut title = None;
        if let Some(from) = starts(words, end, "про|о|об|about") {
            let to = until_step(words, from);
            let text = said(&words[from..to]);
            if !text.is_empty() {
                title = Some(text);
                end = to;
            }
        }
        return Some((When::Calendar { edge, offset: offset.clamp(MIN_OFFSET, MAX_OFFSET), title, once }, at, end));
    }
    None
}

/// "когда подключу наушники", "when I plug in my headphones": (when, begin, end).
fn audio(words: &[Word]) -> Option<(When, usize, usize)> {
    const LEADS: [&str; 10] = [
        "когда я подключу|подключаю|подсоединю|подсоединяю|надену|надеваю|вставлю|вставляю|воткну|включу",
        "когда подключу|подключаю|подключаются|подключатся|подключаешь|подсоединю|надену|вставлю|воткну",
        "как только подключу|надену|вставлю",
        "как только я подключу|надену|вставлю",
        "при подключении",
        "when|whenever i connect|plug|put|pair",
        "when|whenever my|the headphones|headset|earbuds|airpods",
        "when|whenever headphones|headset|earbuds|airpods",
        "when|whenever i'm|i wear",
        "каждый раз когда подключу|подключаю|надену",
    ];
    let (at, mut from) = find(words, &LEADS)?;
    // "when my headphones connect"
    if words.get(at + 1).is_some_and(|w| matches!(w.low.as_str(), "my" | "the" | "headphones" | "headset" | "earbuds" | "airpods")) {
        from = at + 1;
    }
    while words.get(from).is_some_and(|w| matches!(w.low.as_str(), "in" | "on" | "мои" | "мою" | "my" | "the" | "a" | "свои" | "свою")) {
        from += 1;
    }
    let to = until_step(words, from);
    let mut device: Vec<&Word> = words[from..to].iter().collect();
    device.retain(|w| !matches!(w.low.as_str(), "to" | "the" | "my" | "in" | "on" | "connect" | "connects" | "are" | "is" | "connected" | "к" | "компьютеру" | "пк" | "then" | "то"));
    let device = device.iter().map(|w| w.said.as_str()).collect::<Vec<_>>().join(" ");
    (!device.is_empty()).then_some((When::Audio { device }, at, to))
}

/// Words that make a phrase of another language (or one the rules missed) worth asking the model about.
const MARKS: &[&str] = &[
    "каждый", "каждое", "каждую", "каждая", "ежедневно", "по будням", "по выходным", "по утрам", "по вечерам", "всякий раз", "когда подключ", "когда надену", "когда законч", "когда начн", "после встреч", "перед встреч",
    "every ", "daily", "whenever", "each time", "when i ", "after meeting", "after each", "before each",
    "每天", "每周", "每当", "每次", "हर दिन", "हर सुबह", "जब भी", "cada día", "cada mañana", "todos los días", "cada vez que", "cuando conecte",
    "كل يوم", "كل صباح", "عندما", "chaque jour", "chaque matin", "tous les jours", "à chaque fois", "quand je branche",
    "todo dia", "todos os dias", "cada manhã", "sempre que", "quando eu", "jeden tag", "jeden morgen", "täglich", "immer wenn", "wenn ich",
    "毎日", "毎朝", "たびに", "つないだら", "күн сайын", "әр таң", "сайын", "қосқанда",
];

fn list(words: &[Word]) -> bool {
    let said = find(words, &["расписания", "расписаний", "schedules", "automations"]).is_some();
    said && find(words, &["какие", "покажи", "перечисли", "мои", "список", "what", "which", "show", "list", "my"]).is_some()
}

fn off(words: &[Word]) -> Option<String> {
    let (_, end) = find(words, &["выключи|отключи|выруби расписани*", "turn off the|my schedule|automation", "turn off schedule|automation", "disable schedule|automation", "disable the|my schedule|automation"])?;
    Some(said(&words[end..]))
}

/// T76.5: "найди счета за каждый месяц" asks for a search, whatever it says about days.
fn search(words: &[Word]) -> bool {
    let first = words.iter().map(|w| w.low.as_str()).find(|w| !matches!(*w, "aisana" | "айсана" | "пожалуйста" | "please" | "а" | "мне"));
    matches!(first, Some("найди" | "найти" | "отыщи" | "поищи" | "find" | "search"))
}

/// T76.5: the words of a series that are none: "за каждый день" counts what was, and in "песню каждый день" with no
/// clock they are the name of the song.
fn no_series(words: &[Word], at: usize, clock: bool) -> bool {
    let before = at.checked_sub(1).map(|i| words[i].low.as_str());
    matches!(before, Some("за" | "for")) || !clock && matches!(before, Some("песню" | "трек" | "song" | "track"))
}

/// What the phrase says about schedules.
pub fn read(text: &str) -> Read {
    let words = words(text);
    if let Some(name) = off(&words) {
        return Read::Off(name);
    }
    if list(&words) {
        return Read::List;
    }
    if search(&words) {
        return Read::No;
    }
    // A question about a day is not a schedule.
    if words.first().is_some_and(|w| matches!(w.low.as_str(), "что" | "какой" | "какая" | "какие" | "сколько" | "почему" | "what" | "why" | "how")) {
        return Read::No;
    }
    let event = meeting(&words).or_else(|| audio(&words));
    let timed = series(&words);
    if event.is_none() && timed.as_ref().is_some_and(|(_, daytime, a, _)| no_series(&words, *a, clock(&words, *daytime).is_some())) {
        return Read::No;
    }
    let (when, spans) = match (event, &timed) {
        (Some((when, a, b)), _) => (when, vec![(a, b)]),
        (None, Some((days, daytime, a, b))) => {
            let mut spans = vec![(*a, *b)];
            let at = clock(&words, *daytime).map(|(at, from, to)| {
                spans.push((from, to));
                at
            });
            (When::Time { at, days: days.clone() }, spans)
        }
        (None, None) => {
            // "за каждый месяц" is no mark of a schedule.
            let lower = ["за кажд", "for every ", "for each "].iter().fold(text.to_lowercase(), |t, counted| t.replace(counted, " "));
            return if MARKS.iter().any(|m| lower.contains(m)) { Read::Unclear } else { Read::No };
        }
    };
    let rest: Vec<Word> = words
        .into_iter()
        .enumerate()
        .filter(|(i, _)| !spans.iter().any(|(a, b)| (*a..*b).contains(i)))
        .map(|(_, w)| w)
        .collect();
    let mut rest = &rest[..];
    while rest.first().is_some_and(|w| matches!(w.low.as_str(), "и" | "то" | "тогда" | "then" | "aisana" | "айсана" | "пожалуйста" | "please" | "а")) {
        rest = &rest[1..];
    }
    let mut todo = steps(rest);
    if matches!(when, When::Time { .. }) && todo.first().is_some_and(|d| matches!(d, Do::Remind(_))) && todo.len() == 1 {
        return Read::Reminder;
    }
    if todo.is_empty() || matches!(todo.as_slice(), [Do::Other(_)]) && !rest.first().is_some_and(|w| is_verb(&w.low)) {
        return Read::Unclear;
    }
    todo.truncate(MAX_STEPS);
    Read::Schedule(Said { when, steps: todo })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// T76.5: a search and the name of a song do not go to the schedules.
    #[test]
    fn t765_a_search_and_the_name_of_a_song_are_no_schedules() {
        for text in [
            "Включи песню каждый день",
            "включи трек каждый вечер",
            "play the song every day",
            "найди счета за каждый месяц",
            "Aisana, найди отчёты за каждый день",
            "покажи расходы за каждый день",
            "поищи фото, где мы каждое лето на даче",
            "find the invoices for each month",
            "show me the totals for every day",
        ] {
            assert_eq!(read(text), Read::No, "{text}");
        }
        for text in ["каждый день в 9 включи песню", "включи песню каждый день в 9", "включай музыку каждый день в 9", "каждый день в 9 открой почту"] {
            assert!(matches!(read(text), Read::Schedule(_)), "{text}: {:?}", read(text));
        }
    }

    fn schedule(text: &str) -> Said {
        match read(text) {
            Read::Schedule(said) => said,
            other => panic!("{text}: {other:?}"),
        }
    }

    fn time(at: &str, days: &[u8]) -> When {
        When::Time { at: Some(at.into()), days: days.to_vec() }
    }

    #[test]
    fn t753_the_three_requests_of_the_owner_are_read_without_the_model() {
        let morning = schedule("каждое утро в 9 открой почту и скажи погоду");
        assert_eq!(morning.when, time("09:00", &EVERY_DAY));
        assert_eq!(morning.steps, [Do::Open("почту".into()), Do::Weather]);
        let headphones = schedule("Когда подключу наушники, включи музыку");
        assert_eq!(headphones.when, When::Audio { device: "наушники".into() });
        assert_eq!(headphones.steps, [Do::Music]);
        let meeting = schedule("Когда закончится встреча, напомни отправить итоги.");
        assert_eq!(meeting.when, When::Calendar { edge: Edge::End, offset: 0, title: None, once: false });
        assert_eq!(meeting.steps, [Do::Remind("отправить итоги".into())]);
    }

    #[test]
    fn t753_the_same_in_english_and_the_other_shapes() {
        let s = schedule("every morning at 9 open mail and tell me the weather");
        assert_eq!((s.when, s.steps), (time("09:00", &EVERY_DAY), vec![Do::Open("mail".into()), Do::Weather]));
        let s = schedule("when I plug in my headphones, turn on the music");
        assert_eq!((s.when, s.steps), (When::Audio { device: "headphones".into() }, vec![Do::Music]));
        let s = schedule("when a meeting ends remind me to send the notes");
        assert_eq!((s.when, s.steps), (When::Calendar { edge: Edge::End, offset: 0, title: None, once: false }, vec![Do::Remind("send the notes".into())]));
        let s = schedule("по будням в 8:30 открой календарь, поставь громкость 30 и расскажи сводку");
        assert_eq!((s.when, s.steps), (time("08:30", &[1, 2, 3, 4, 5]), vec![Do::Open("календарь".into()), Do::Volume(30), Do::Brief]));
        let s = schedule("по понедельникам и пятницам в 7 вечера включи режим работа");
        assert_eq!((s.when, s.steps), (time("19:00", &[1, 5]), vec![Do::Mode("работа".into())]));
        let s = schedule("за 5 минут до встречи включи музыку");
        assert_eq!(s.when, When::Calendar { edge: Edge::Start, offset: -5, title: None, once: false });
        let s = schedule("каждый день открывай хром");
        assert_eq!((s.when, s.steps), (When::Time { at: None, days: EVERY_DAY.to_vec() }, vec![Do::Open("хром".into())]));
    }

    #[test]
    fn t753_a_plain_reminder_stays_a_reminder_and_other_talk_is_left_alone() {
        assert_eq!(read("напомни завтра в 9 позвонить маме"), Read::No);
        assert_eq!(read("каждую пятницу в 19:00 напоминай про бэкап"), Read::Reminder);
        assert_eq!(read("remind me every day at 9 to drink water"), Read::Reminder);
        assert_eq!(read("открой почту"), Read::No);
        assert_eq!(read("какое у меня расписание на сегодня"), Read::No);
        assert_eq!(read("когда следующая встреча"), Read::No);
    }

    /// T75.6: "turn off the music" is never "turn it on": there is no such step, and that is said.
    #[test]
    fn t756_switching_the_music_off_is_not_the_step_that_starts_it() {
        for say in [
            "turn off the music before the meeting",
            "every evening at 11 turn off the music",
            "поставь музыку на паузу каждый день в 9",
            "каждый день в 9 включи паузу в музыке",
            "every day at 9 turn the music off",
            "каждый вечер в 11 выключи музыку",
        ] {
            let said = schedule(say);
            assert!(!said.steps.contains(&Do::Music) && said.steps.iter().any(|d| matches!(d, Do::Other(_))), "{say}: {:?}", said.steps);
        }
        assert_eq!(schedule("каждый день в 9 поставь музыку").steps, [Do::Music]);
    }

    /// T75.6: the time said in words, without "в" next to "часов", and the hours of the night.
    #[test]
    fn t756_the_time_of_a_schedule_is_read_from_words() {
        for (say, at) in [
            ("каждый день ноль часов пять минут открой калькулятор", "00:05"),
            ("каждый день двенадцать часов ночи и пять минут открой калькулятор", "00:05"),
            ("каждый день в двадцать два тридцать открой калькулятор", "22:30"),
            ("каждый день в девять часов пятнадцать минут утра открой калькулятор", "09:15"),
            ("каждый день ноль часов двадцать пять минут открой калькулятор", "00:25"),
            ("каждый день девять вечера открой калькулятор", "21:00"),
            ("каждый день в полночь открой калькулятор", "00:00"),
            ("каждый день в полдень открой калькулятор", "12:00"),
            ("каждый день в 11 ночи открой калькулятор", "23:00"),
            ("каждую ночь в 3 открой калькулятор", "03:00"),
            ("каждую ночь в 11 открой калькулятор", "23:00"),
            ("каждый вечер в 12 открой калькулятор", "00:00"),
            ("every night at 12 open the calculator", "00:00"),
            ("every evening at 9 open the calculator", "21:00"),
            ("every day at nine thirty open the calculator", "09:30"),
        ] {
            let said = schedule(say);
            assert_eq!(said.when, time(at, &EVERY_DAY), "{say}");
            assert_eq!(said.steps.len(), 1, "{say}: {:?}", said.steps);
        }
        for (answer, at) in [("9", "09:00"), ("в 9 утра", "09:00"), ("ноль часов пять минут", "00:05"), ("двенадцать часов ночи и пять минут", "00:05"), ("в двадцать два тридцать", "22:30"), ("полночь", "00:00"), ("at 7:30 pm", "19:30")] {
            assert_eq!(time_of(answer).as_deref(), Some(at), "{answer}");
        }
        for answer in ["не знаю", "открой калькулятор", "в 5 яблок"] {
            assert_eq!(time_of(answer), None, "{answer}");
        }
    }

    #[test]
    fn t753_a_step_that_is_not_of_the_six_is_kept_as_such_and_the_list_and_off_are_read() {
        let s = schedule("каждый вечер в 11 выключи компьютер");
        assert_eq!((s.when, s.steps), (time("23:00", &EVERY_DAY), vec![Do::Other("выключи компьютер".into())]));
        assert_eq!(read("Какие у меня расписания?"), Read::List);
        assert_eq!(read("покажи мои расписания"), Read::List);
        assert_eq!(read("выключи расписание почта по утрам"), Read::Off("почта по утрам".into()));
        assert_eq!(read("turn off my schedule"), Read::Off(String::new()));
        assert_eq!(read("cada mañana abre el correo"), Read::Unclear);
    }
}
