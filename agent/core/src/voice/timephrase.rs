//! The time of a reminder out of a spoken phrase (DATA_MODEL.md 13.4), worked out here and not by the model: whisper writes
//! `в 22.14`, `в 2215`, `22:14`, `в 10 вечера`, `через 5 минут` in whatever way it likes, and a small model guessed wrong
//! (`в 2215` became 22:25, `в 22.14` became 23:53). The phrase of the time is cut out of the text of the reminder.
//! Numbers and day parts are understood in Russian and English; clock forms with digits in every language.

use serde_json::{json, Map, Value};

use super::datephrase::{self, Mention};
use super::matcher::{number_words, Intent};
use crate::assistant::{Local, Repeat};

/// Words that stand in front of a time ("в 22:15", "at 9").
const PREPS: &[&str] = &["в", "во", "к", "на", "at", "by", "a", "à", "um"];
/// Words in front of the text of the reminder that are not a part of it ("напомни мне что нужно ...", "remind me to ...").
const FILLERS: &[&str] = &["что", "чтобы", "to", "that", "нужно", "надо", "need"];
/// How many words may stand in front of the lead-in ("в 22:15 напомни ...").
const MAX_LEAD_AT: usize = 6;

/// T75.9 p. 6: "every morning / evening / night", one list for reminders and schedules. The night is apart in the two
/// languages: an English one is the evening (p. 7), a Russian one up to six is the morning.
pub(crate) const MORNINGS: [&str; 4] = ["каждое утро", "по утрам", "every morning", "each morning"];
pub(crate) const EVENINGS: [&str; 4] = ["каждый вечер", "по вечерам", "every evening", "each evening"];
pub(crate) const NIGHTS: [&str; 2] = ["каждую ночь", "по ночам"];
pub(crate) const ENGLISH_NIGHTS: [&str; 2] = ["every night", "each night"];

fn norm(word: &str) -> String {
    word.chars().filter(|c| !matches!(c, '\'' | '\u{2019}')).flat_map(char::to_lowercase).collect::<String>().trim_matches(|c: char| !c.is_alphanumeric()).to_string()
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())
}

/// A number written in digits or as a Russian/English word ("десять", "five").
fn number(word: &str) -> Option<u32> {
    if digits(word) && word.len() <= 6 {
        return word.parse().ok();
    }
    match number_words(vec![word.to_string()]).as_slice() {
        [n] if digits(n) => n.parse().ok(),
        _ => None,
    }
}

fn clock(h: u32, m: u32) -> Option<(u32, u32)> {
    (h < 24 && m < 60).then_some((h, m))
}

/// `22:14`, `22.14`, `22,14` -> (22, 14); `2215` and `930` -> (22, 15), (9, 30).
fn clock_word(word: &str, with_prep: bool) -> Option<(u32, u32)> {
    if let Some((h, m)) = word.split_once(':') {
        return (digits(h) && h.len() <= 2 && digits(m) && m.len() == 2).then(|| clock(h.parse().ok()?, m.parse().ok()?)).flatten();
    }
    // A dot or a comma may be a decimal separator: only after "в" / "at" it is a time.
    if let Some((h, m)) = word.split_once(['.', ',']) {
        return (with_prep && digits(h) && h.len() <= 2 && digits(m) && m.len() == 2).then(|| clock(h.parse().ok()?, m.parse().ok()?)).flatten();
    }
    if with_prep && digits(word) && (3..=4).contains(&word.len()) {
        let (h, m) = word.split_at(word.len() - 2);
        return clock(h.parse().ok()?, m.parse().ok()?);
    }
    None
}

/// The hour after a part of the day: `10 вечера` is 22, `12 ночи` is 0, `3 дня` is 15, `7 утра` is 7.
fn day_part(hour: u32, part: &str) -> Option<u32> {
    if hour > 23 {
        return None;
    }
    Some(match part {
        "утра" | "утром" | "am" | "a.m" => {
            if hour == 12 { 0 } else { hour }
        }
        "вечера" | "вечером" | "pm" | "p.m" => {
            if hour < 12 { hour + 12 } else { hour }
        }
        // T75.9 p. 9: "в 11 дня" is late in the morning.
        "дня" | "днем" | "днём" => {
            if (1..7).contains(&hour) { hour + 12 } else { hour }
        }
        // T75.8: 1..6 is that night's morning, 7..11 the evening before it.
        "ночи" | "ночью" => match hour {
            12 => 0,
            7..=11 => hour + 12,
            _ => hour,
        },
        // T75.9: an English night ("tonight", "at night") is the evening and what comes after it.
        "tonight" | "night" => match hour {
            12 => 0,
            5..=11 => hour + 12,
            _ => hour,
        },
        // "часов" keeps the hour as it is.
        "часов" | "часа" | "час" | "oclock" => hour,
        _ => return None,
    })
}

fn weekday(word: &str) -> Option<&'static str> {
    Some(match word {
        "понедельник" | "monday" => "mon",
        "вторник" | "tuesday" => "tue",
        "среду" | "среда" | "wednesday" => "wed",
        "четверг" | "thursday" => "thu",
        "пятницу" | "пятница" | "friday" => "fri",
        "субботу" | "суббота" | "saturday" => "sat",
        "воскресенье" | "sunday" => "sun",
        _ => return None,
    })
}

#[derive(Debug, PartialEq)]
enum Found {
    /// Minutes from now.
    In(u32),
    /// A time of the day, and a day when it was said.
    /// `after_day`: the hour belongs to the night that follows the named day ("завтра вечером в 12"). `rolls`: an hour of
    /// the night that has passed today is the next one ("сегодня ночью в 2").
    /// `nearest`: a bare 5..11 that today may be either of its two times (T75.10).
    /// `half`: a bare 5 or 6 that nothing says to be the morning (T76.3); asked about on a named day or in a series.
    At { hour: u32, minute: u32, day: Option<&'static str>, after_day: bool, rolls: bool, nearest: bool, half: bool },
}

fn minutes_unit(word: &str) -> Option<u32> {
    match word {
        "минуту" | "минуты" | "минут" | "мин" | "minute" | "minutes" | "min" | "mins" => Some(1),
        "час" | "часа" | "часов" | "hour" | "hours" | "hr" | "hrs" => Some(60),
        _ => None,
    }
}

/// A time of the day as it was said, read the same way for a reminder and for a schedule (T75.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SaidClock {
    pub hour: u32,
    pub minute: u32,
    /// The part of the day was said ("вечера", "pm", "полночь"): the hour needs no guess.
    pub part: bool,
    /// Said so that it can only be a time: "22:15", "в 2215", "9 часов", "9 вечера", "полночь".
    pub clear: bool,
    /// Two numbers in a row, "в 22 14" or "в двадцать два тридцать".
    pub pair: bool,
    /// The first word after it.
    pub to: usize,
    /// T75.8: the words of the part of the day said in front of the hour ("вечером" of "вечером в 7"), `[from, to)`.
    pub before: Option<(usize, usize)>,
    /// Written as a clock ("3:00", "в 0300", "3am", "03"): it is taken as it is.
    pub digital: bool,
}

/// The number at `at` in digits or words ("двадцать два" is one number) and how many words it took.
fn number_at(words: &[String], at: usize) -> Option<(u32, usize)> {
    if let Some(next) = words.get(at + 1) {
        if let [n] = number_words(vec![words.get(at)?.clone(), next.clone()]).as_slice() {
            return digits(n).then(|| n.parse().ok()).flatten().map(|n| (n, 2));
        }
    }
    number(words.get(at)?).map(|n| (n, 1))
}

/// "утра", "вечера", "pm", "in the evening", "at night": the part of the day and how many words it took.
fn part_at(words: &[String], at: usize) -> Option<(&str, usize)> {
    let word = |k: usize| words.get(at + k).map(String::as_str);
    Some(match (word(0)?, word(1), word(2)) {
        ("in", Some("the"), Some("morning")) => ("am", 3),
        ("in", Some("the"), Some("evening" | "afternoon")) => ("pm", 3),
        ("in", Some("the"), Some("night")) => ("night", 3),
        ("at", Some("night"), _) => ("night", 2),
        ("tonight", ..) => ("tonight", 1),
        (w @ ("утра" | "утром" | "вечера" | "вечером" | "дня" | "днем" | "днём" | "ночи" | "ночью" | "am" | "a.m" | "pm" | "p.m"), ..) => (w, 1),
        _ => return None,
    })
}

fn day_word(word: &str) -> bool {
    matches!(word, "послезавтра" | "завтра" | "tomorrow" | "сегодня" | "today") || weekday(word).is_some()
}

/// T76.3, T77.3: how far off a day said by its distance is.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Span {
    Days(u32),
    Months(u32),
    /// T78.12: "через полтора месяца": the months and fifteen days.
    Mid(u32),
    /// "через несколько лет", "in a few weeks": how far is not read.
    Unread,
    /// T78.20: a date of the calendar, as the number of its day.
    Date(i64),
}

/// T78.15: "через полтора часа", "in an hour and a half", "через полтора дня": the minutes of one and a half of a minute
/// (two: a reminder never comes early), an hour or a day said at `at`, and how many words it takes with "через" or "in".
fn and_a_half(words: &[String], at: usize) -> Option<(u32, usize)> {
    if !matches!(words.get(at)?.as_str(), "через" | "in") {
        return None;
    }
    let word = |k: usize| words.get(at + k).map(String::as_str);
    let minutes = |unit: &str| match unit {
        "минуты" | "минуту" | "minute" | "minutes" => Some(2),
        "часа" | "час" | "hour" | "hours" => Some(90),
        "дня" | "день" | "day" | "days" => Some(36 * 60),
        _ => None,
    };
    match (word(1)?, word(2), word(3), word(4), word(5)) {
        ("полтора" | "полторы", Some(unit), ..) => minutes(unit).map(|m| (m, 3)),
        // "через час с половиной".
        (unit @ ("минуту" | "час" | "день"), Some("с"), Some("половиной"), ..) => minutes(unit).map(|m| (m, 4)),
        ("a" | "an", Some(unit), Some("and"), Some("a"), Some("half")) | ("one", Some("and"), Some("a"), Some("half"), Some(unit)) => minutes(unit).map(|m| (m, 6)),
        _ => None,
    }
}

/// The unit a distance is counted in: one of it.
fn span_unit(word: &str) -> Option<Span> {
    Some(match word {
        "дня" | "дней" | "день" | "days" | "day" => Span::Days(1),
        "недели" | "недель" | "неделю" | "weeks" | "week" => Span::Days(7),
        "месяц" | "месяца" | "месяцев" | "month" | "months" => Span::Months(1),
        "год" | "года" | "лет" | "year" | "years" => Span::Months(12),
        "квартал" | "квартала" | "век" | "века" | "веков" | "столетие" | "десятилетие" | "quarter" | "decade" | "decades" | "century" | "centuries" => Span::Unread,
        _ => return None,
    })
}

/// T76.3, T77.3: a day further than "tomorrow" said in words: how far ahead, and its words `[from, to)`.
fn far_day(words: &[String]) -> Option<(Span, usize, usize)> {
    let word = |k: usize| words.get(k).map(String::as_str);
    (0..words.len()).find_map(|i| match words[i].as_str() {
        "послезавтра" => Some((Span::Days(2), i, i + 1)),
        "day" if word(i + 1) == Some("after") && word(i + 2) == Some("tomorrow") => Some((Span::Days(2), if i > 0 && words[i - 1] == "the" { i - 1 } else { i }, i + 3)),
        "через" | "in" => {
            // One and a half of an hour or a day is a delay in minutes, not a distance in days.
            if and_a_half(words, i).is_some() {
                return None;
            }
            let at = i + 1;
            if word(at) == Some("полгода") {
                return Some((Span::Months(6), i, at + 1));
            }
            if word(at) == Some("пол") && word(at + 1) == Some("года") {
                return Some((Span::Months(6), i, at + 2));
            }
            if word(at) == Some("half") && word(at + 1) == Some("a") && word(at + 2) == Some("year") {
                return Some((Span::Months(6), i, at + 3));
            }
            // T78.12: "полтора месяца", "a month and a half", "one and a half months".
            let said = |from: usize, form: &[&str]| form.iter().enumerate().all(|(k, w)| word(from + k) == Some(*w));
            if matches!(word(at), Some("полтора" | "полторы")) && matches!(word(at + 1), Some("месяц" | "месяца")) {
                return Some((Span::Mid(1), i, at + 2));
            }
            // T78.15: a week and a half is ten days.
            if matches!(word(at), Some("полтора" | "полторы")) && matches!(word(at + 1), Some("недели" | "неделю")) {
                return Some((Span::Days(10), i, at + 2));
            }
            for form in [&["a", "week", "and", "a", "half"][..], &["one", "and", "a", "half", "weeks"]] {
                if said(at, form) {
                    return Some((Span::Days(10), i, at + form.len()));
                }
            }
            for form in [&["a", "month", "and", "a", "half"][..], &["one", "and", "a", "half", "months"]] {
                if said(at, form) {
                    return Some((Span::Mid(1), i, at + form.len()));
                }
            }
            // How many, and where the unit stands. `None`: it is said, but not as a number.
            let (count, unit) = match (word(at)?, word(at + 1), word(at + 2)) {
                ("пару", ..) => (Some(2), at + 1),
                ("a", Some("couple"), Some("of")) => (Some(2), at + 3),
                ("a", Some("few"), _) => (None, at + 2),
                ("a" | "one", ..) => (Some(1), at + 1),
                ("несколько" | "много" | "полтора" | "полторы" | "сто" | "тысячу" | "few" | "several" | "many", ..) => (None, at + 1),
                _ => match number_at(words, at) {
                    Some((n, len)) => (Some(n), at + len),
                    // "через неделю", "через месяц", "через год": one of them.
                    None if words[i] == "через" && matches!(word(at), Some("неделю" | "месяц" | "год")) => (Some(1), at),
                    None => return None,
                },
            };
            let span = match (count, span_unit(word(unit)?)?) {
                (Some(0), _) => return None,
                (Some(n), Span::Days(one)) => Span::Days(n.saturating_mul(one)),
                (Some(n), Span::Months(one)) => Span::Months(n.saturating_mul(one)),
                _ => Span::Unread,
            };
            Some((span, i, unit + 1))
        }
        _ => None,
    })
}

/// The number of the day that far from `now`; `None` when a reminder cannot be kept for it (more than a year ahead) or
/// the distance is not read.
fn span_day(span: Span, now: &Local) -> Option<i64> {
    let today = now.minutes().div_euclid(1440);
    match span {
        Span::Days(n) if n <= 365 => Some(today + i64::from(n)),
        Span::Months(n) if n <= 12 => {
            let months = now.month - 1 + n;
            let (year, month) = (now.year + (months / 12) as i32, months % 12 + 1);
            // The 31st of a month that has 30 days is its last day.
            (1..=now.day).rev().find_map(|day| Local::new(year, month, day, 0, 0)).map(|at| at.minutes().div_euclid(1440))
        }
        Span::Mid(n) if n < 12 => span_day(Span::Months(n), now).map(|date| date + 15),
        Span::Date(date) => Some(date),
        _ => None,
    }
}

/// T78.12: a weekday next to a distance ("через месяц в пятницу", "в пятницу через неделю"), Monday as 0, and the
/// words it takes with its preposition.
fn day_beside(words: &[String], from: usize, to: usize) -> Option<(usize, std::ops::Range<usize>)> {
    let prep = |k: usize| words.get(k).is_some_and(|w| matches!(w.as_str(), "в" | "во" | "на" | "on"));
    let after = to + usize::from(prep(to));
    if let Some(day) = words.get(after).and_then(|w| single_day(w)) {
        return Some((day, to..after + 1));
    }
    let before = from.checked_sub(1)?;
    let start = before - usize::from(before > 0 && prep(before - 1));
    single_day(&words[before]).map(|day| (day, start..before + 1))
}

/// The date of the first `day` of the week (Monday as 0) on or after `date`.
fn on_or_after(date: i64, day: usize) -> i64 {
    let of_date = i64::from(Local::from_minutes(date * 1440).weekday() as u32);
    date + (day as i64 - of_date).rem_euclid(7)
}

/// T78.12: a one-off reminder that names a day and no hour: its day, and the words that say it. The hour is asked for.
/// `far` is the distance in days or more, when one is said. `None`: no day is named, or the phrase is a question.
fn without_hour(words: &[String], far: Option<(Span, usize, usize)>, now: &Local) -> Option<(Map<String, Value>, Vec<usize>)> {
    const QUESTIONS: [&str; 11] = ["какие", "какой", "какая", "когда", "где", "сколько", "кто", "what", "when", "where", "which"];
    let mut asked = words.iter().map(String::as_str).skip_while(|w| FILLERS.contains(w) && *w != "что" || *w == "пожалуйста" || *w == "please");
    // "напомни что у меня завтра" asks about the day; "через пару часов" is a time that is not read.
    let question = match (asked.next(), asked.next()) {
        (Some("что"), Some("у" | "я" | "мы" | "там" | "на" | "по")) => true,
        (Some(first), _) => QUESTIONS.contains(&first),
        _ => false,
    };
    let soon = words.iter().enumerate().any(|(i, w)| matches!(w.as_str(), "через" | "in") && words[i + 1..].iter().take(3).any(|w| minutes_unit(w).is_some()));
    // The words of the distance and of the day beside it say no hour ("через 2 дня").
    let day_words: Vec<usize> = far.map_or_else(Vec::new, |(_, from, to)| (from..to).chain(day_beside(words, from, to).map_or(0..0, |(_, at)| at)).collect());
    // A date of the calendar that was not read: the day of the week beside it would be another day.
    let dated = words.iter().enumerate().any(|(i, w)| !day_words.contains(&i) && (MONTHS.contains(&w.as_str()) || w == "числа"));
    let others: Vec<String> = words.iter().enumerate().filter(|(i, _)| !day_words.contains(i)).map(|(_, w)| w.clone()).collect();
    // "в пятницу в 9 отчёт": the number may be the hour or a count; the model reads it.
    if question || soon || dated || says_hour(words) || says_time_otherwise(&others) || not_its_day(words, far, &day_words) {
        return None;
    }
    let mut args = Map::new();
    let mut used: Vec<usize> = match far {
        Some((span, from, to)) => {
            let mut date = span_day(span, now)?;
            let mut used: Vec<usize> = (from..to).collect();
            if let Some((day, at)) = day_beside(words, from, to) {
                date = on_or_after(date, day);
                used.extend(at);
            }
            args.insert("at".into(), json!(Local::from_minutes(date * 1440).iso()));
            used
        }
        None => {
            let text_clause = |i: usize| clause_before(words, i, &["что", "чтобы", "про", "о", "об", "that", "about"]).is_some();
            let (at, day) = words.iter().enumerate().filter(|(i, _)| !text_clause(*i)).find_map(|(i, w)| match w.as_str() {
                "завтра" | "tomorrow" => Some((i, "tomorrow")),
                "сегодня" | "today" => Some((i, "today")),
                other => weekday(other).map(|d| (i, d)),
            })?;
            args.insert("day".into(), json!(day));
            let mut used = vec![at];
            if at > 0 && matches!(words[at - 1].as_str(), "в" | "во" | "на" | "on") {
                used.push(at - 1);
            }
            used
        }
    };
    // "завтра вечером", "tomorrow in the morning": the part of the day beside the day says which hour is meant.
    let (first, last) = (used.iter().copied().min()?, used.iter().copied().max()?);
    let joins = |w: &String| matches!(w.as_str(), "in" | "the" | "this" | "с" | "рано" | "в");
    let beside = |k: usize| if k < first { words[k + 1..first].iter().all(joins) } else { k > last && words[last + 1..k].iter().all(joins) };
    if let Some((k, part)) = (0..words.len()).filter(|k| beside(*k)).find_map(|k| part_word(words, k).map(|p| (k, p))) {
        args.insert("part".into(), json!(part));
        let (from, to) = if k < first { (k, first) } else { (last + 1, k + 1) };
        used.extend(from..to);
        used.extend((from..k + 1).rev().take_while(|i| *i > 0 && joins(&words[*i - 1])).map(|i| i - 1));
    }
    args.insert("askTime".into(), json!(true));
    Some((args, used))
}

/// The check of 0.99.0, p. 6 and 7: the day found is not the reminder's alone, or words of it would be left in the text:
/// a second day, "следующую" or "next" in front of it, "за" or "for" in front of it (the day of what is to be done), or
/// "на" after what is to be done. Such a phrase is the model's, as in 0.98.0. `far_words`: the words of the distance and
/// of the day beside it.
fn not_its_day(words: &[String], far: Option<(Span, usize, usize)>, far_words: &[usize]) -> bool {
    let named = |i: &usize| {
        let w = words[*i].as_str();
        matches!(w, "завтра" | "послезавтра" | "tomorrow" | "сегодня" | "today") || weekday(w).is_some()
    };
    let in_text = |i: &usize| clause_before(words, *i, &["что", "чтобы", "про", "о", "об", "that", "about"]).is_some();
    let days: Vec<usize> = (0..words.len()).filter(|i| !far_words.contains(i) && named(i) && !in_text(i)).collect();
    if days.len() + usize::from(far.is_some()) > 1 || far.is_some_and(|(_, _, to)| far_day(&words[to..]).is_some()) {
        return true;
    }
    // "в пятницу на следующей неделе", "Friday next week".
    if words.windows(2).any(|w| (w[0].starts_with("следующ") || w[0] == "next") && matches!(w[1].as_str(), "неделе" | "неделю" | "week")) {
        return true;
    }
    let Some(day) = far_words.iter().copied().min().or_else(|| days.first().copied()) else { return false };
    let start = day - usize::from(day > 0 && matches!(words[day - 1].as_str(), "в" | "во" | "на" | "on"));
    let other = start.checked_sub(1).map(|k| words[k].as_str()).is_some_and(|w| {
        ["следующ", "будущ", "прошл", "ближайш"].iter().any(|s| w.starts_with(s))
            || matches!(w, "next" | "last" | "this" | "эту" | "этот" | "этой" | "этом" | "за" | "for")
            || w == "это" && words[day] == "воскресенье"
    });
    // "напомни на завтра купить хлеб" is the day of the reminder, "напомни купить билет на завтра" is the ticket's.
    let of_the_thing = (start..=day).chain(start.checked_sub(1)).any(|p| words[p] == "на" && (0..p).any(|k| !glue(&words[k])));
    other || of_the_thing
}

/// The hour a genitive ordinal names ("девятого" of "полдевятого", "четверть девятого").
pub(crate) fn hour_of_ordinal(word: &str) -> Option<u32> {
    const ORDINALS: [&str; 12] = ["первого", "второго", "третьего", "четвертого", "пятого", "шестого", "седьмого", "восьмого", "девятого", "десятого", "одиннадцатого", "двенадцатого"];
    let word = word.replace('ё', "е");
    ORDINALS.iter().position(|o| *o == word).map(|i| i as u32 + 1)
}

/// A number in the genitive or dative: "без пятнадцати девять", "к девяти".
pub(crate) fn number_of_genitive(word: &str) -> Option<u32> {
    Some(match word {
        "часу" => 1,
        "двух" => 2,
        "трех" | "трёх" | "трем" | "трём" => 3,
        "четырех" | "четырёх" | "четырем" | "четырём" => 4,
        "пяти" => 5,
        "шести" => 6,
        "семи" => 7,
        "восьми" => 8,
        "девяти" => 9,
        "десяти" => 10,
        "одиннадцати" => 11,
        "двенадцати" => 12,
        "пятнадцати" => 15,
        "двадцати" => 20,
        _ => return None,
    })
}

/// The check of 0.99.0, p. 1: a time said in a way the rules do not read ("в полдевятого", "9.30", "без пятнадцати
/// девять", "на 9", "в обед", "half past eight"). Such a phrase is the model's, as in 0.98.0: asking "at what time?"
/// would leave the said time in the text.
fn says_time_otherwise(words: &[String]) -> bool {
    let word = |k: usize| words.get(k).map(String::as_str).unwrap_or_default();
    let amount = |w: &str| number(w).or_else(|| number_of_genitive(w));
    let clock_like = |w: &str| {
        let w = w.strip_suffix("am").or_else(|| w.strip_suffix("pm")).filter(|h| !h.is_empty() && h.starts_with(|c: char| c.is_ascii_digit())).map_or((w, false), |h| (h, true));
        w.1 || w.0.split_once(['.', ':', '-']).is_some_and(|(h, m)| digits(h) && h.len() <= 2 && digits(m) && m.len() == 2)
    };
    (0..words.len()).any(|i| {
        let (w, next) = (word(i), word(i + 1));
        clock_like(w)
            || matches!(w, "обед" | "обеда" | "обеде" | "lunch" | "lunchtime" | "noon" | "midnight" | "полдень" | "полудню" | "полночь" | "полуночи" | "четверть" | "четверти" | "oclock")
            || w.starts_with("половин")
            || w.strip_prefix("пол").and_then(hour_of_ordinal).is_some()
            || w == "пол" && hour_of_ordinal(next).is_some()
            || w == "без" && amount(next).is_some()
            || matches!(w, "half" | "quarter") && (matches!(next, "past" | "to") || amount(next).is_some())
            || w == "час" && matches!(next, "дня" | "ночи")
            || matches!(w, "на" | "около" | "до" | "с" | "к" | "примерно" | "by" | "around" | "about" | "before" | "after") && amount(next).is_some()
            || amount(w).is_some() && matches!(next, "час" | "часа" | "часов" | "дня" | "ночи" | "утра" | "вечера" | "am" | "pm")
            || number(w).is_some_and(|n| n < 24) && number(next).is_some_and(|m| m < 60)
    })
}

/// Whether a number stands where an hour is said: after "в", "во", "к" or "at".
fn says_hour(words: &[String]) -> bool {
    (1..words.len()).any(|i| matches!(words[i - 1].as_str(), "в" | "во" | "к" | "at") && clock_at(words, i).is_some())
}

/// What is left of the request without the lead-in and the words of the time.
fn text_without(raw: &[&str], keep: &[usize], used: &[usize]) -> Option<String> {
    let mut text: Vec<&str> = keep.iter().enumerate().filter(|(k, _)| !used.contains(k)).map(|(_, i)| raw[*i]).collect();
    // "напомни мне пожалуйста выпить таблетку": the politeness in front is no text either, unless it is all there is.
    while text.first().is_some_and(|w| FILLERS.contains(&norm(w).as_str()) || text.len() > 1 && matches!(norm(w).as_str(), "пожалуйста" | "please")) {
        text.remove(0);
    }
    let text = text.join(" ").trim_matches(|c: char| matches!(c, ',' | '.' | ';' | ':' | '-' | ' ' | '!')).to_string();
    (!text.is_empty() && text.chars().count() <= crate::assistant::MAX_TEXT).then_some(text)
}

/// T77.3: whether the phrase speaks of a distance in days or more ("через месяц", "in a few weeks"), and whether it is
/// one of months or years, which no day of the week can stand for.
pub(crate) fn far_span(phrase: &str) -> Option<bool> {
    let words: Vec<String> = phrase.split_whitespace().map(norm).collect();
    far_day(&words).map(|(span, ..)| !matches!(span, Span::Days(_)))
}
/// T78.17: the same of a text that is kept, for the answer to "at what time?".
pub(crate) fn says_waking(text: &str) -> bool {
    let words: Vec<String> = text.split_whitespace().map(norm).collect();
    wakes(&words)
}

/// T76.3: what is to be done says that it is the morning: no question about a bare 5 or 6.
fn wakes(words: &[String]) -> bool {
    (0..words.len()).any(|i| {
        let before = |k: usize| i.checked_sub(k).map(|p| words[p].as_str());
        let word = words[i].as_str();
        matches!(word, "встать" | "вставать" | "проснуться" | "просыпаться")
            // "поставить на зарядку" is the battery.
            || word.starts_with("зарядк") && before(1) != Some("на")
            || word == "up" && (matches!(before(1), Some("wake" | "get")) || before(2) == Some("wake"))
    })
}

/// A part of the day as it stands in front of a time or of the whole request: "вечером", "tonight".
fn leading_part(word: &str) -> Option<&'static str> {
    Some(match word {
        "утром" => "утра",
        "днем" | "днём" => "дня",
        "вечером" => "вечера",
        "ночью" => "ночи",
        "tonight" => "tonight",
        _ => return None,
    })
}

/// T75.8: the hour after a part of the day said in front of it. "днём в 11" is eleven in the morning and "вечером в 12"
/// is midnight, unlike the form that follows the hour.
pub(crate) fn hour_after(hour: u32, part: &str) -> Option<u32> {
    match (part, hour) {
        ("вечера", 12) => Some(0),
        _ => day_part(hour, part),
    }
}

/// T75.8: the part of the day in front of the hour, with only the words of the day between them: "вечером в 7",
/// "вечером в пятницу в 8", "tomorrow evening at 7", "in the evening at 7". The part and its words.
fn part_before(words: &[String], at: usize) -> Option<(&'static str, (usize, usize))> {
    let mut end = at;
    if end > 0 && PREPS.contains(&words[end - 1].as_str()) {
        end -= 1;
    }
    loop {
        if end == 0 {
            return None;
        }
        let word = words[end - 1].as_str();
        if day_word(word) || matches!(word, "в" | "во" | "на" | "on") && words.get(end).is_some_and(|w| day_word(w)) {
            end -= 1;
            continue;
        }
        break;
    }
    // T76.3: "после обеда" is the day.
    if end >= 2 && words[end - 1] == "обеда" && words[end - 2] == "после" {
        return Some(("дня", (end - 2, end)));
    }
    if let Some(part) = leading_part(&words[end - 1]) {
        return Some((part, (end - 1, end)));
    }
    // English says the part by its bare name, so it needs "tomorrow", "this", a weekday or "in the" in front of it.
    let part = match words[end - 1].as_str() {
        "morning" => "am",
        "afternoon" => "дня",
        "evening" => "вечера",
        "night" => "night",
        _ => return None,
    };
    // "tomorrow night" is the night after that day, as "tonight" is of this one.
    let of_a_day = if part == "night" { "tonight" } else { part };
    let word = |k: usize| end.checked_sub(k).map(|i| words[i].as_str());
    match (word(2), word(3)) {
        (Some("the"), Some("in")) => Some((part, (end - 3, end))),
        (Some("this"), _) => Some((of_a_day, (end - 2, end))),
        (Some(day), _) if day_word(day) => Some((of_a_day, (end - 1, end))),
        _ => None,
    }
}

/// T75.9: a word that names a part of the day wherever it stands before the hour: "утром", "с утра", "каждый вечер",
/// "tonight", "tomorrow night". The part it names.
fn part_word(words: &[String], at: usize) -> Option<&'static str> {
    let before = at.checked_sub(1).map(|p| words[p].as_str());
    let word = words.get(at)?.as_str();
    // "поздравить с днём рождения": after these it is the noun, not the time.
    if matches!(word, "утром" | "днем" | "днём" | "вечером") && matches!(before, Some("с" | "со" | "перед" | "за" | "добрым")) {
        return None;
    }
    Some(match word {
        "утром" => "утра",
        "утра" if before == Some("с") => "утра",
        "morning" => "am",
        "днем" | "днём" | "afternoon" => "дня",
        "обеда" if before == Some("после") => "дня",
        "вечером" | "evening" => "вечера",
        "вечер" if before == Some("каждый") => "вечера",
        "ночью" => "ночи",
        "ночь" if before == Some("каждую") => "ночи",
        "tonight" => "tonight",
        // "movie night" is no part of a day.
        "night" if before.is_some_and(|w| w == "this" || day_word(w)) => "tonight",
        "night" if matches!(before, Some("every" | "at")) => "night",
        _ => return None,
    })
}

fn morning(words: &[String], at: usize) -> bool {
    words[at] == "утро" || matches!(part_word(words, at), Some("утра" | "am"))
}

/// The part of the day of "every morning" and the like that begins with the word `at`.
fn habit_at(words: &[String], at: usize) -> Option<&'static str> {
    let said = format!("{} {}", words.get(at)?, words.get(at + 1)?);
    let said = said.as_str();
    [(&MORNINGS[..], "утра"), (&EVENINGS[..], "вечера"), (&NIGHTS[..], "ночи"), (&ENGLISH_NIGHTS[..], "night")].iter().find(|(forms, _)| forms.contains(&said)).map(|(_, part)| *part)
}

/// Words that may stand between the lead-in and a part of the day that begins the request.
fn glue(word: &str) -> bool {
    day_word(word) || FILLERS.contains(&word) || matches!(word, "в" | "во" | "на" | "on" | "in" | "the" | "this" | "с" | "рано" | "пожалуйста" | "мне" | "please")
}

/// Where a clause of the text begins before `at`: one of `opens` with something said in front of it.
fn clause_before(words: &[String], at: usize, opens: &[&str]) -> Option<usize> {
    let content = |k: usize| !glue(&words[k]) && part_word(words, k).is_none();
    (0..at).find(|k| opens.contains(&words[*k].as_str()) && (0..*k).any(content))
}

/// T75.9: the nearest part of the day before the hour, and where it stands. A clause of the text ("сказать, что вечером
/// встреча") does not speak of the time. "рано" and "утро" are the morning when nothing else is said.
fn part_in_front(words: &[String], at: usize) -> Option<(&'static str, usize)> {
    let clause = clause_before(words, at, &["что", "чтобы", "про", "о", "об", "that", "about"]);
    let end = clause.unwrap_or(at);
    (0..end).rev().find_map(|k| part_word(words, k).map(|p| (p, k))).or_else(|| (0..end).rev().find(|k| matches!(words[*k].as_str(), "рано" | "утро")).map(|k| ("утра", k)))
}

/// The time that begins with the word `at` (the hour, not the "в" in front of it). `words` are normalised.
pub(crate) fn clock_at(words: &[String], at: usize) -> Option<SaidClock> {
    let mut said = clock_after(words, at)?;
    // T75.8: "вечером в 7". Only a number after "в" or one that is a time anyway: "вечером 2 билета" is none.
    let prep = at > 0 && PREPS.contains(&words[at - 1].as_str());
    if !said.part && (prep || said.clear) {
        if let Some((part, span)) = part_before(words, at) {
            said.hour = hour_after(said.hour, part)?;
            (said.part, said.clear, said.before) = (true, true, Some(span));
        }
    }
    Some(said)
}

/// The time without what was said in front of it.
fn clock_after(words: &[String], at: usize) -> Option<SaidClock> {
    let word = words.get(at)?.as_str();
    let prep = at > 0 && PREPS.contains(&words[at - 1].as_str());
    let said = |hour, minute, part, clear, to| SaidClock { hour, minute, part, clear, pair: false, to, before: None, digital: false };
    if matches!(word, "полночь" | "полуночь" | "midnight") {
        return Some(said(0, 0, true, true, at + 1));
    }
    if matches!(word, "полдень" | "noon") {
        return Some(said(12, 0, true, true, at + 1));
    }
    if let Some((h, m)) = clock_word(word, prep) {
        let part = part_at(words, at + 1);
        let hour = match part {
            Some((p, _)) => day_part(h, p)?,
            None => h,
        };
        return Some(SaidClock { digital: true, ..said(hour, m, part.is_some(), true, at + 1 + part.map_or(0, |p| p.1)) });
    }
    // "9am", "9pm"
    if let Some((h, half)) = word.strip_suffix("am").map(|h| (h, "am")).or_else(|| word.strip_suffix("pm").map(|h| (h, "pm"))).filter(|(h, _)| digits(h)) {
        return Some(SaidClock { digital: true, ..said(day_part(h.parse().ok()?, half)?, 0, true, true, at + 1) });
    }
    // "в час дня"
    let (hour, len) = if word == "час" && prep { (1, 1) } else { number_at(words, at)? };
    if hour > 23 {
        return None;
    }
    let (mut end, mut minute, mut clear, mut pair) = (at + len, 0, false, false);
    let hours = matches!(words.get(end).map(String::as_str), Some("час" | "часа" | "часов" | "oclock"));
    if hours {
        (end, clear) = (end + 1, true);
    }
    let mut part = part_at(words, end);
    end += part.map_or(0, |p| p.1);
    // "двенадцать часов ночи и пять минут"
    let after = end + usize::from(matches!(words.get(end).map(String::as_str), Some("и" | "and")));
    let minutes = number_at(words, after).filter(|(m, len)| *m < 60 && matches!(words.get(after + len).map(String::as_str), Some("минуту" | "минуты" | "минут" | "мин" | "minute" | "minutes")));
    if let Some((m, len)) = minutes {
        (minute, end, clear) = (m, after + len + 1, true);
    } else if prep && !hours && part.is_none() {
        // The minutes as a second number: two digits, or said in words from ten on.
        if let Some((m, len)) = number_at(words, end).filter(|(m, _)| *m < 60 && (words[end].len() == 2 && digits(&words[end]) || !digits(&words[end]) && *m >= 10)) {
            (minute, end, pair) = (m, end + len, true);
        }
    }
    if part.is_none() {
        part = part_at(words, end);
        end += part.map_or(0, |p| p.1);
    }
    let hour = match part {
        Some((p, _)) => day_part(hour, p)?,
        None => hour,
    };
    let digital = word.len() > 1 && word.starts_with('0');
    Some(SaidClock { hour, minute, part: part.is_some(), clear: clear || part.is_some(), pair, to: end, before: None, digital })
}

/// Whether a word is a verb that may follow a bare hour ("в 9 позвонить").
fn verb(word: &str) -> bool {
    let russian = word.chars().count() >= 4 && !matches!(word, "ночь" | "дочь") && ["ть", "ться", "чь", "тись"].iter().any(|e| word.ends_with(e));
    const ORDERS: &[&str] = &[
        "позвони", "перезвони", "напиши", "ответь", "отправь", "скинь", "купи", "закажи", "забери", "отнеси", "отвези", "проверь", "узнай", "спроси", "позови", "поздравь", "сходи", "зайди", "пойди", "иди",
        "приди", "выйди", "выпей", "прими", "сделай", "приготовь", "подготовь", "запиши", "забронируй", "оплати", "сдай", "включи", "выключи", "открой", "закрой", "убери", "помой", "вынеси", "полей",
        "покорми", "собери", "почини", "встань", "ложись",
    ];
    russian || matches!(word, "идти" | "найти" | "прийти" | "зайти" | "уйти" | "пойти" | "выйти") || ORDERS.contains(&word)
}

/// T75.8: whether what follows a bare hour leaves it a time: the end, a verb, a day, or a word no counted thing begins
/// with. "в 2 магазина" and "в 3 банка" are no times.
fn time_goes_on(words: &[String], from: usize) -> bool {
    let mut rest = words.iter().skip(from).map(String::as_str).filter(|w| !w.is_empty());
    let Some(next) = rest.next() else { return true };
    let after = rest.next();
    verb(next)
        // T76.3: "в 6 зарядка" - two or five of them are "зарядки", "зарядок".
        || matches!(next, "зарядка" | "зарядку")
        || day_word(next)
        || leading_part(next).is_some()
        || matches!(next, "пожалуйста" | "ровно" | "про" | "о" | "об" | "что" | "чтобы" | "мне" | "по" | "насчет" | "насчёт")
        || matches!(next, "и" | "а") && after.is_some_and(verb)
        || matches!(next, "в" | "во" | "на") && after.is_some_and(day_word)
}

/// English "at 2 shops": the number counts the word after it.
fn counts(words: &[String], from: usize) -> bool {
    words.get(from).is_some_and(|w| w.ends_with('s') && !matches!(w.as_str(), "this" | "as" | "us" | "its" | "thanks"))
}

/// T75.10: what a morning word behind the hour is told by: right behind it, or behind the day that follows it, "рано"
/// and "с" aside ("в 3 утром", "в 4 завтра рано утром"). Further on it is a word of the text. Where the word of a part
/// behind the day stands, the words before it that go with it, and whether the morning was said.
fn behind_hour(words: &[String], to: usize) -> (Option<(&'static str, usize)>, std::ops::Range<usize>, bool) {
    let day = words.get(to).is_some_and(|w| day_word(w));
    let from = to + usize::from(day);
    // T76.3: "в 5 после обеда", "в 5 завтра после обеда".
    if words.get(from).is_some_and(|w| w == "после") && words.get(from + 1).is_some_and(|w| w == "обеда") {
        return (Some(("дня", from + 1)), from..from + 1, false);
    }
    let mut k = from;
    while words.get(k).is_some_and(|w| matches!(w.as_str(), "рано" | "пораньше" | "early") || w == "с" && words.get(k + 1).is_some_and(|n| n == "утра")) {
        k += 1;
    }
    let early = words[from..k].iter().any(|w| w == "рано");
    let part = part_word(words, k).filter(|_| day || k > from && morning(words, k));
    let said = early || part.is_some() && morning(words, k);
    (part.map(|p| (p, k)), if part.is_some() { from..k } else { from..from }, said)
}

/// A time of the day, and a day when it was said. `habit` is the part of the day of the series cut from the words
/// ("every evening").
fn find(words: &[String], habit: Option<&'static str>, series: bool) -> Option<(Found, Vec<usize>)> {
    // Relative: "через 5 минут", "in 2 hours", "через час", "через полчаса", "in half an hour".
    for (i, w) in words.iter().enumerate() {
        if !matches!(w.as_str(), "через" | "in") {
            continue;
        }
        if let Some((minutes, len)) = and_a_half(words, i) {
            return Some((Found::In(minutes), (i..i + len).collect()));
        }
        let at = |k: usize| words.get(i + k).map(String::as_str);
        let found = match (at(1), at(2), at(3)) {
            (Some("час"), _, _) | (Some("полчаса"), _, _) | (Some("an"), Some("hour"), _) | (Some("half"), Some("an"), Some("hour")) | (Some("a"), Some("half"), _) => {
                let half = matches!(at(1), Some("полчаса" | "half")) || at(2) == Some("half");
                let len = match (at(1), at(2)) {
                    (Some("час" | "полчаса"), _) => 1,
                    (Some("an"), _) => 2,
                    (Some("half"), _) => 3,
                    _ => 0,
                };
                (len > 0).then_some((if half { 30 } else { 60 }, len))
            }
            (Some(n), Some(unit), _) => number(n).zip(minutes_unit(unit)).map(|(n, u)| match (at(3), at(4), at(5)) {
                // T78.15: "через 2 часа с половиной", "in 2 hours and a half": the half of the unit, rounded up.
                (Some("с"), Some("половиной"), _) => (n * u + u.div_ceil(2), 4),
                (Some("and"), Some("a"), Some("half")) => (n * u + u.div_ceil(2), 5),
                _ => (n * u, 2),
            }),
            _ => None,
        };
        if let Some((minutes, len)) = found.filter(|(m, _)| (1..=525_600).contains(m)) {
            return Some((Found::In(minutes), (i..=i + len).collect()));
        }
    }
    // A day word that goes with a time of the day.
    let day_at = words.iter().enumerate().find_map(|(i, w)| match w.as_str() {
        "завтра" | "tomorrow" => Some((i, "tomorrow")),
        "сегодня" | "today" => Some((i, "today")),
        // T76.3: every far day is written so by `remind_intent`, which knows how far.
        "послезавтра" => Some((i, "later")),
        other => weekday(other).map(|d| (i, d)),
    });
    for i in 0..words.len() {
        let Some(said) = clock_at(words, i) else { continue };
        let prep = i > 0 && PREPS.contains(&words[i - 1].as_str());
        // T75.9: the part of the day of this hour: said with it, behind the day that follows it ("at 6 tomorrow night"),
        // or anywhere in front of it.
        let (behind, between, morning_behind) = if said.part { (None, 0..0, false) } else { behind_hour(words, said.to) };
        let front = if said.part || behind.is_some() { None } else { part_in_front(words, i) };
        let habit = habit.filter(|_| !said.part && behind.is_none() && front.is_none());
        // A bare hour is a time after "в" only, when nothing it could count follows it (T75.8). English "at" needs the
        // day or the part of it: "remind me to call mom at 9" stays with the model, as before.
        let before = if i > 0 { words[i - 1].as_str() } else { "" };
        let bare = matches!(before, "в" | "во" | "к") && (time_goes_on(words, said.to) || behind.is_some()) || before == "at" && (day_at.is_some() || front.is_some() || habit.is_some() || series) && !counts(words, said.to);
        if !(said.clear || said.pair || bare) {
            continue;
        }
        let (mut hour, minute) = (said.hour, said.minute);
        let mut used: Vec<usize> = (i..said.to).collect();
        used.extend(said.before.map_or(0..0, |(from, to)| from..to));
        let heard = behind.or(front).map(|(part, _)| part).or(habit);
        if let Some(part) = heard {
            hour = hour_after(hour, part)?;
        }
        used.extend(behind.map(|(_, k)| k));
        used.extend(between);
        // The word that gave the hour its part is no text of the reminder: "маме утром позвонить в 6" is "маме позвонить".
        if let Some((_, k)) = front {
            if matches!(words[k].as_str(), "утром" | "днем" | "днём" | "вечером" | "ночью" | "tonight") {
                used.push(k);
                used.extend((k > 0 && words[k - 1] == "рано").then(|| k - 1));
            } else if matches!(words[k].as_str(), "утра" | "обеда") {
                used.extend([k - 1, k]);
            }
        }
        let has_part = said.part || heard.is_some();
        let spoken = said.before.map_or(i, |(from, _)| from)..said.to;
        let morning_said = match heard {
            Some(part) => matches!(part, "утра" | "am"),
            None => said.part && spoken.clone().any(|k| matches!(words[k].as_str(), "утра" | "утром" | "am" | "a.m" | "morning") || words[k].ends_with("am") && words[k].starts_with(|c: char| c.is_ascii_digit())),
        };
        // "утром позвонить в 12" is noon.
        if hour == 0 && (heard.is_some_and(|p| matches!(p, "утра" | "am")) || said.before.is_some_and(|(from, to)| (from..to).any(|k| morning(words, k)))) {
            hour = 12;
        }
        let tonight = heard == Some("tonight") || said.part && spoken.clone().any(|k| part_word(words, k) == Some("tonight"));
        // T75.9: a bare 1..4 is the hour of the day, 5..12 is as said. A morning word in front of the hour or right
        // behind it keeps the morning (T75.10). "03:00" and English "at 3:00" are clocks and stay as written; a Russian
        // "в 3:00" is "в 3" (T76.3).
        let morning_kept = morning_behind || (0..i).any(|k| morning(words, k));
        let bare_hour = !has_part && !morning_kept;
        let exact = said.digital && (words[i].starts_with('0') || minute == 0 && !matches!(before, "в" | "во" | "к"));
        if bare_hour && !exact && (1..=4).contains(&hour) {
            hour += 12;
        }
        // T75.10: "в 6" of today is six in the evening once six in the morning has passed. "06:30" stays.
        let nearest = bare_hour && (5..=11).contains(&hour) && !words[i].starts_with('0');
        let half = nearest && minute == 0 && matches!(hour, 5 | 6);
        if prep {
            used.push(i - 1);
        }
        // The other words of the time before it: "с утра пораньше", "утром часов".
        let mut k = said.before.map_or(if prep { i - 1 } else { i }, |(from, _)| from);
        let (mut named, mut waiting) = (said.before.is_some(), Vec::new());
        while k > 0 {
            let word = words[k - 1].as_str();
            if matches!(word, "утром" | "днем" | "днём" | "вечером" | "ночью" | "tonight") {
                used.push(k - 1);
                named = true;
            } else if word == "утра" && k >= 2 && words[k - 2] == "с" {
                used.extend([k - 2, k - 1]);
                named = true;
                k -= 1;
            } else if matches!(word, "рано" | "пораньше" | "часов" | "early") {
                waiting.push(k - 1);
            } else if !(day_word(word) || matches!(word, "в" | "во" | "на" | "on")) {
                break;
            }
            k -= 1;
        }
        if named {
            used.extend(waiting);
        }
        // "вечером позвонить маме в 7": the part that begins the request is no text of it. "каждое утро" stays.
        if let Some((_, k)) = front {
            if !matches!(words[k].as_str(), "рано" | "утро" | "вечер" | "ночь") && words[..k].iter().all(|w| glue(w)) {
                used.push(k);
                let mut p = k;
                while p > 0 && matches!(words[p - 1].as_str(), "с" | "рано" | "in" | "the" | "this") {
                    p -= 1;
                    used.push(p);
                }
            }
        }
        let mut day = None;
        if let Some((d, name)) = day_at {
            day = Some(name);
            used.push(d);
            // "на завтра", "в пятницу", "on friday".
            if d > 0 && matches!(words[d - 1].as_str(), "на" | "в" | "во" | "on") && !used.contains(&(d - 1)) {
                used.push(d - 1);
            }
        }
        used.sort_unstable();
        used.dedup();
        // "tonight at 9" and "this evening at 7" are today's.
        if day.is_none() && hour >= 12 && (tonight || used.iter().any(|k| words[*k] == "this")) {
            day = Some("today");
        }
        let night_said = has_part && !morning_said;
        let after_day = night_said && hour == 0 || tonight && (1..=4).contains(&hour);
        let rolls = night_said && hour <= 6;
        return Some((Found::At { hour, minute, day, after_day, rolls, nearest, half }, used));
    }
    None
}

/// The day that follows a named one, as the reminder tool names days.
fn day_after(day: &str, now: &Local) -> &'static str {
    const WEEK: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
    let at = match day {
        "tomorrow" => now.weekday() as usize + 1,
        named => WEEK.iter().position(|d| *d == named).unwrap_or_default(),
    };
    WEEK[(at + 1) % 7]
}

const DAY_NAMES: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];

fn single_day(word: &str) -> Option<usize> {
    weekday(word).and_then(|d| DAY_NAMES.iter().position(|n| *n == d))
}

/// T77.3: a weekday in the plural of "по пятницам", "on Fridays".
fn plural_day(word: &str) -> Option<usize> {
    Some(match word {
        "понедельникам" | "mondays" => 0,
        "вторникам" | "tuesdays" => 1,
        "средам" | "wednesdays" => 2,
        "четвергам" | "thursdays" => 3,
        "пятницам" | "fridays" => 4,
        "субботам" | "saturdays" => 5,
        "воскресеньям" | "sundays" => 6,
        _ => return None,
    })
}

/// The days listed from `at` ("понедельникам, средам и пятницам"): their bits, Monday the lowest, and the word after.
fn day_list(words: &[String], at: usize, day: fn(&str) -> Option<usize>) -> (u8, usize) {
    let (mut mask, mut end) = (0u8, at);
    loop {
        let mut k = end;
        while mask != 0 && words.get(k).is_some_and(|w| matches!(w.as_str(), "и" | "and" | "по" | "on")) {
            k += 1;
        }
        let Some(found) = words.get(k).and_then(|w| day(w)) else { return (mask, end) };
        mask |= 1 << found;
        end = k + 1;
    }
}

/// How a series of those days repeats, and the days a weekly one has ("mon,wed").
fn series_days(mask: u8) -> (Repeat, Option<String>) {
    match mask {
        0x7f => (Repeat::Daily, None),
        0x1f => (Repeat::Weekdays, None),
        _ => (Repeat::Weekly, Some((0..7).filter(|d| mask & (1 << d) != 0).map(|d| DAY_NAMES[d]).collect::<Vec<_>>().join(","))),
    }
}

/// "в 9 сказать что по пятницам выходной": after a time and "что" the words are the text of the reminder.
fn in_text(words: &[String], from: usize) -> bool {
    clause_before(words, from, &["что", "чтобы", "that"]).is_some_and(|c| (1..c).any(|k| PREPS.contains(&words[k - 1].as_str()) && clock_at(words, k).is_some()))
}

/// T77.9: how a series was said.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Said {
    /// "каждый …", "every …", "ежедневно": a series wherever it stands.
    Each,
    /// "по будням", "on weekdays", "по утрам".
    On,
    /// "по субботам", "on Sundays", "по выходным" (T77.3): part of the text when it follows it, away from the hour.
    OnDays,
}

/// T77.9: the series a phrase asks for: (how it repeats, the weekdays of a weekly one, the indices of its words). Words
/// that only describe what is to be done ("спросить про скидки по выходным") are no series.
fn find_repeat(words: &[String]) -> Option<(Repeat, Option<String>, Vec<usize>)> {
    let mut from = 0;
    loop {
        let (repeat, days, used, said) = repeat_from(words, from)?;
        if said == Said::Each || of_the_schedule(words, &used, said) {
            return Some((repeat, days, used));
        }
        from = used.last()? + 1;
    }
}

/// A word of the request itself: it is neither a time nor the beginning of what is to be done.
fn asking(word: &str) -> bool {
    FILLERS.contains(&word) || matches!(word, "напомни" | "напомните" | "напомнить" | "напоминай" | "мне" | "remind" | "me" | "пожалуйста" | "please")
}

const MONTHS: [&str; 23] = ["января", "февраля", "марта", "апреля", "мая", "июня", "июля", "августа", "сентября", "октября", "ноября", "декабря", "january", "february", "march", "april", "june", "july", "august", "september", "october", "november", "december"];

/// "через час", "in half an hour": a delay in minutes or hours said at `at`, and the word after it. "через дорогу" is none.
fn a_while(words: &[String], at: usize) -> Option<usize> {
    if !matches!(words[at].as_str(), "через" | "in") {
        return None;
    }
    if let Some((_, len)) = and_a_half(words, at) {
        return Some(at + len);
    }
    let unit = |w: &String| minutes_unit(w).is_some() || matches!(w.as_str(), "полчаса" | "секунду" | "секунды" | "секунд" | "second" | "seconds");
    let first = words.get(at + 1)?;
    if matches!(first.as_str(), "час" | "минуту" | "полчаса" | "секунду") {
        return Some(at + 2);
    }
    let amount = number(first).is_some() || matches!(first.as_str(), "a" | "an" | "half" | "пару" | "несколько" | "few" | "couple");
    let end = words.iter().enumerate().skip(at + 1).take(4).find(|(_, w)| unit(w)).map(|(k, _)| k + 1)?;
    amount.then_some(end)
}

/// The number of a day of a month: "5", "5-го", "пятого", "5th", "first".
fn day_of_month(word: &str) -> bool {
    word.starts_with(|c: char| c.is_ascii_digit()) || number(word).is_some() || ["ого", "его", "first", "second", "third"].iter().any(|e| word.ends_with(e)) || word.len() > 3 && word.ends_with("th")
}

/// T77.12: where the phrase says a day or a distance of its own, as spans of words: "завтра", "в пятницу", "5 декабря",
/// "через час", "in two days". "с 1 декабря", "до 5 декабря", "через дорогу" and a month without its number are none.
/// The words of the series (`used`) are no day of their own.
fn own_days(words: &[String], used: &[usize]) -> Vec<(usize, usize)> {
    let mut found: Vec<(usize, usize)> = Vec::new();
    for i in 0..words.len() {
        let w = words[i].as_str();
        let numbered = |k: Option<usize>| k.and_then(|k| words.get(k)).is_some_and(|n| day_of_month(n));
        let span = if used.contains(&i) {
            None
        } else if day_word(w) || w == "tonight" {
            Some((i, i + 1))
        } else if (MONTHS.contains(&w) || w == "числа") && numbered(i.checked_sub(1)) {
            Some((i - 1, i + 1))
        } else if MONTHS.contains(&w) && numbered(Some(i + 1)) {
            Some((i, i + 2))
        } else if let Some(end) = a_while(words, i) {
            Some((i, end))
        } else {
            far_day(&words[i..]).filter(|(_, from, _)| *from == 0).map(|(_, _, to)| (i, i + to))
        };
        let Some((mut from, to)) = span else { continue };
        while from > 0 && !used.contains(&(from - 1)) && matches!(words[from - 1].as_str(), "в" | "во" | "на" | "on" | "this" | "next" | "следующую" | "следующий" | "следующее" | "эту" | "этот") {
            from -= 1;
        }
        // Where a series starts or ends is not the day of this reminder.
        if from > 0 && matches!(words[from - 1].as_str(), "с" | "со" | "до" | "from" | "until" | "till" | "starting") {
            continue;
        }
        found.push((from, to));
    }
    found
}

/// Where the hour is said, with its "в" or "at" and its part of the day.
fn hours_said(words: &[String], used: &[usize], days: &[(usize, usize)]) -> Vec<(usize, usize)> {
    (0..words.len())
        .filter(|i| !used.contains(i) && !days.iter().any(|(from, to)| (*from..*to).contains(i) && !day_word(&words[*i])))
        .filter_map(|i| {
            let said = clock_at(words, i)?;
            let prep = i > 0 && PREPS.contains(&words[i - 1].as_str());
            let of_a_date = words.get(said.to).is_some_and(|w| MONTHS.contains(&w.as_str()) || w == "числа");
            (!of_a_date && (said.clear || said.pair || prep)).then(|| (said.before.map_or(if prep { i - 1 } else { i }, |(from, _)| from), said.to))
        })
        .collect()
}

/// Where the text of the reminder begins: the first word that neither asks nor says when.
fn text_from(words: &[String], used: &[usize], days: &[(usize, usize)], hours: &[(usize, usize)]) -> usize {
    let of_time = |i: usize| {
        used.contains(&i)
            || days.iter().chain(hours).any(|(from, to)| (*from..*to).contains(&i))
            || part_word(words, i).is_some()
            || habit_at(words, i).is_some()
            || i > 0 && habit_at(words, i - 1).is_some()
            || matches!(words[i].as_str(), "в" | "во" | "на" | "к" | "on" | "at" | "in" | "the" | "this" | "и" | "and" | "рано" | "пораньше" | "early")
    };
    (0..words.len()).find(|i| !asking(&words[*i]) && !of_time(*i)).unwrap_or(words.len())
}

/// T77.12: whether these words say when and not what. Where they stand decides, in this order:
/// 1. a day of the phrase's own in front of the text: one reminder;
/// 2. the series in front of the text or right next to the hour, and no day next to the hour: a series;
/// 3. a day next to the hour and the series away from it: one reminder;
/// 4. anything else as 0.98.0 did it: a series, but for "по субботам", "on Sundays", which it did not know as one.
fn of_the_schedule(words: &[String], used: &[usize], said: Said) -> bool {
    let (Some(&start), Some(&last)) = (used.first(), used.last()) else { return false };
    let days = own_days(words, used);
    let hours = hours_said(words, used, &days);
    let text = text_from(words, used, &days, &hours);
    if days.iter().any(|(from, _)| *from < text) {
        return false;
    }
    let beside = |from: usize, to: usize| hours.iter().any(|(a, b)| *b == from || *a == to);
    let series_beside = beside(start, last + 1);
    let day_beside = days.iter().any(|(from, to)| beside(*from, *to));
    if (start < text || series_beside) && !day_beside {
        return true;
    }
    if day_beside && !series_beside {
        return false;
    }
    said != Said::OnDays
}
/// The first series said in words from `from` on.
fn repeat_from(words: &[String], from: usize) -> Option<(Repeat, Option<String>, Vec<usize>, Said)> {
    for i in from..words.len() {
        let w = words[i].as_str();
        let next = words.get(i + 1).map(String::as_str);
        let after = words.get(i + 2).map(String::as_str);
        if habit_at(words, i).is_some() {
            return Some((Repeat::Daily, None, vec![i, i + 1], if w == "по" { Said::On } else { Said::Each }));
        }
        // T77.3: "по пятницам", "по понедельникам и средам", "по выходным", "on Fridays", "every weekend".
        let weekend = matches!((w, next), ("по", Some("выходным")) | ("on", Some("weekends")) | ("every", Some("weekend")));
        let (mask, end) = match w {
            _ if weekend => (0x60, i + 2 + usize::from(after == Some("дням"))),
            "по" | "on" => day_list(words, i + 1, plural_day),
            "каждый" | "каждую" | "каждое" | "every" => day_list(words, i + 1, single_day),
            _ => (0, i),
        };
        if mask != 0 && !in_text(words, i) {
            let (repeat, days) = series_days(mask);
            return Some((repeat, days, (i..end).collect(), if matches!(w, "по" | "on") { Said::OnDays } else { Said::Each }));
        }
        match (w, next) {
            ("ежедневно" | "daily" | "everyday", _) => return Some((Repeat::Daily, None, vec![i], Said::Each)),
            ("каждый" | "every", Some("день" | "day")) => return Some((Repeat::Daily, None, vec![i, i + 1], Said::Each)),
            ("every", Some("weekday")) => return Some((Repeat::Weekdays, None, vec![i, i + 1], Said::Each)),
            ("по", Some("будням")) | ("в", Some("будни")) | ("on", Some("weekdays")) => return Some((Repeat::Weekdays, None, vec![i, i + 1], Said::On)),
            ("по", Some("рабочим")) if after == Some("дням") => return Some((Repeat::Weekdays, None, vec![i, i + 1, i + 2], Said::On)),
            ("weekdays", _) => return Some((Repeat::Weekdays, None, vec![i], Said::Each)),

            _ => {}
        }
    }
    None
}

/// The series a phrase speaks of ("каждую пятницу", "on weekdays"): how it repeats and the weekday of a weekly one.
pub(crate) fn series_of(phrase: &str) -> Option<(&'static str, Option<String>)> {
    let words: Vec<String> = phrase.split_whitespace().map(norm).collect();
    find_repeat(&words).map(|(repeat, day, _)| (repeat.as_str(), day))
}

/// T72.12: a relative time in a phrase ("через час", "через полчаса", "через два часа", "in 90 minutes"): the minutes and the
/// phrase without those words. For the commands that take a delay (the shutdown), so that the time is worked out here and not by the template.
pub fn relative_minutes(phrase: &str) -> Option<(u32, String)> {
    let raw: Vec<&str> = phrase.split_whitespace().collect();
    let words: Vec<String> = raw.iter().map(|w| norm(w)).collect();
    match find(&words, None, false)? {
        (Found::In(minutes), used) => {
            let rest: Vec<&str> = raw.iter().enumerate().filter(|(i, _)| !used.contains(i)).map(|(_, w)| *w).collect();
            Some((minutes, rest.join(" ")))
        }
        _ => None,
    }
}

/// The reminder of a phrase that has a lead-in word (one of `leads`, each a list of normalised words) and a time: the
/// `remind` call with the text cut free of the lead-in and the time. `None` when there is no lead-in, no time or no text.
pub fn remind_intent(phrase: &str, leads: &[Vec<String>], now: &Local) -> Option<Intent> {
    let raw: Vec<&str> = phrase.split_whitespace().collect();
    let words: Vec<String> = raw.iter().map(|w| norm(w)).collect();
    // The first lead-in (the longest of those at the same place).
    let Some((at, len)) = (0..words.len().min(MAX_LEAD_AT + 1))
        .find_map(|p| leads.iter().filter(|l| !l.is_empty() && words.len() >= p + l.len() && words[p..p + l.len()] == l[..]).map(|l| (p, l.len())).max_by_key(|(_, n)| *n))
    else {
        return kazakh_dated(&raw, &words, now);
    };
    let keep: Vec<usize> = (0..words.len()).filter(|i| *i < at || *i >= at + len).collect();
    let rest: Vec<String> = keep.iter().map(|i| words[*i].clone()).collect();
    // "every day", "on weekdays", "every Monday": a series. Its words are cut first, the time is looked for in the others.
    let mut series = find_repeat(&rest);
    // "каждый день по вечерам": the part of the day of a series goes with it wherever it stands.
    let habit = (0..rest.len()).find_map(|i| habit_at(&rest, i).map(|part| (part, i)));
    if let (Some((_, _, used)), Some((_, i))) = (&mut series, habit) {
        used.extend([i, i + 1]);
    }
    let (cut, outside): (Vec<usize>, Vec<usize>) = match &series {
        Some((_, _, used)) => (used.clone(), (0..rest.len()).filter(|i| !used.contains(i)).collect()),
        None => (Vec::new(), (0..rest.len()).collect()),
    };
    let rest_free: Vec<String> = outside.iter().map(|i| rest[*i].clone()).collect();
    // T76.3: a far day goes to the search as one known word. After a time and "что ..." it is a word of the text.
    let mut far = far_day(&rest_free);
    let mut seen = rest_free.clone();
    if let Some((_, from, to)) = far {
        let text_of_it = in_text(&rest_free, from);
        seen[from..to].fill(if text_of_it { "_" } else { "послезавтра" }.to_string());
        far = far.filter(|_| !text_of_it);
    }
    let habit = habit.filter(|_| series.is_some()).map(|(part, _)| part);
    // T78.20 p. 1: a date of the calendar. A series keeps what it did with one; a date of a deadline, a holiday or a
    // subject is a word of the text.
    let mentions = if series.is_none() { datephrase::dates(&rest_free) } else { Vec::new() };
    let own: Vec<Mention> = mentions.iter().filter(|m| !datephrase::of_the_text(&rest_free, m.from) && !in_text(&rest_free, m.from)).copied().collect();
    let unread = series.is_none() && datephrase::unread_date(&rest_free, &mentions);
    let dated = own.first().copied();
    if let Some(m) = dated {
        // Two dates, another day or a distance beside one, a yearly reminder: not for the rules.
        let other_day = (0..rest_free.len()).any(|i| !(m.from..m.to).contains(&i) && day_word(&rest_free[i]) && !in_text(&rest_free, i));
        let yearly = rest_free.iter().any(|w| matches!(w.as_str(), "каждый" | "каждое" | "каждую" | "каждого" | "every" | "ежегодно" | "ежемесячно" | "yearly" | "monthly" | "annually"));
        if own.len() > 1 || other_day || yearly || far.is_some() || (0..rest_free.len()).any(|i| a_while(&rest_free, i).is_some()) {
            return None;
        }
        let Some(date) = datephrase::day_of(&m, now) else {
            // There is no such date ("31 февраля"): the date is asked for, the hour that was said is kept.
            seen[m.from..m.to].fill("_".to_string());
            let (mut used, time) = match find(&seen, None, false) {
                Some((Found::At { hour, minute, .. }, used)) => (used, Some(format!("{hour:02}:{minute:02}"))),
                Some(_) => return None,
                None => (Vec::new(), None),
            };
            used.extend(m.from..m.to);
            let used: Vec<usize> = used.iter().map(|i| outside[*i]).collect();
            let mut args = Map::new();
            args.insert("text".into(), Value::String(text_without(&raw, &keep, &used)?));
            args.insert("noDate".into(), json!(true));
            if let Some(time) = time {
                args.insert("time".into(), json!(time));
            }
            return Some(Intent { tool: "remind".into(), args });
        };
        far = Some((Span::Date(date), m.from, m.to));
        seen[m.from..m.to].fill("послезавтра".to_string());
    }
    // T77.3: further than a reminder can be kept, or not read: never set for today instead. It is given a date that the
    // keeper refuses, so the answer says that it cannot be set that far.
    if let Some((_, from, to)) = far.filter(|(span, ..)| series.is_none() && span_day(*span, now).is_none()) {
        let mut used = find(&seen, habit, false).map(|(_, used)| used).unwrap_or_default();
        used.extend(from..to);
        let mut used: Vec<usize> = used.iter().map(|i| outside[*i]).collect();
        used.sort_unstable();
        let text: Vec<&str> = keep.iter().enumerate().filter(|(k, _)| !used.contains(k)).map(|(_, i)| raw[*i]).collect();
        let text = if text.is_empty() { phrase.to_string() } else { text.join(" ") };
        let never = Local::from_minutes(now.minutes() + 2 * crate::assistant::MAX_AHEAD_MINUTES);
        let mut args = Map::new();
        args.insert("text".into(), Value::String(text.chars().take(crate::assistant::MAX_TEXT).collect()));
        args.insert("at".into(), json!(never.iso()));
        return Some(Intent { tool: "remind".into(), args });
    }
    // T78.15: "через полтора дня в 9": thirty-six hours and an hour of the day do not go together; the model reads it.
    if (0..rest_free.len()).any(|i| and_a_half(&rest_free, i).is_some_and(|(minutes, _)| minutes == 36 * 60)) && says_hour(&rest_free) {
        return None;
    }
    let Some((found, mut used_free)) = find(&seen, habit, series.is_some()) else {
        // T78.12: a day and no hour. Without a series `rest_free` is all of the request.
        let (mut args, used) = series.is_none().then(|| without_hour(&rest_free, far, now)).flatten()?;
        args.insert("text".into(), Value::String(text_without(&raw, &keep, &used)?));
        return Some(Intent { tool: "remind".into(), args });
    };
    // A date that was spoken of and not read is never replaced with "today" or "tomorrow".
    if unread && matches!(found, Found::At { day: None, .. }) {
        return None;
    }
    let beside = far.and_then(|(_, from, to)| day_beside(&rest_free, from, to));
    let far_date = match (far, &found) {
        (Some((span, from, to)), Found::At { day: Some(day), .. }) if *day == "later" || beside.is_some() => {
            used_free.extend(from..to);
            span_day(span, now).map(|date| match &beside {
                Some((day, at)) => {
                    used_free.extend(at.clone());
                    on_or_after(date, *day)
                }
                None => date,
            })
        }
        _ => None,
    };
    // The indices of `rest_free` back to those of `rest`.
    let mut used: Vec<usize> = used_free.iter().map(|i| outside[*i]).collect();
    used.extend(cut);
    let mut args = Map::new();
    args.insert("text".into(), Value::String(text_without(&raw, &keep, &used)?));
    if let Some((repeat, weekday, _)) = series {
        // A series needs a clock time and no other day; `weekly` carries its weekday.
        let Found::At { hour, minute, day: None, after_day, half, .. } = found else { return None };
        if half && !wakes(&rest) {
            args.insert("half".into(), json!(true));
        }
        args.insert("repeat".into(), json!(repeat.as_str()));
        args.insert("time".into(), json!(format!("{hour:02}:{minute:02}")));
        if let Some(days) = weekday {
            // "каждую пятницу вечером в 12" is the night between Friday and Saturday.
            let days = if after_day { days.split(',').map(|d| day_after(d, now)).collect::<Vec<_>>().join(",") } else { days };
            args.insert("day".into(), json!(days));
        }
        return Some(Intent { tool: "remind".into(), args });
    }
    match found {
        Found::In(m) => {
            args.insert("inMinutes".into(), json!(m));
        }
        Found::At { hour, minute, day, after_day, rolls, nearest, half } => {
            if half && day.is_some_and(|d| d != "today") && !wakes(&rest) {
                args.insert("half".into(), json!(true));
            }
            // T76.3: a day further than the names of the tool go is written as its date.
            if let Some(date) = far_date {
                let (mut date, mut hour) = (date + i64::from(after_day), hour);
                // T78.20: a date that is today with an hour that has passed: the evening one, else the next year's.
                let passed = |date: i64, hour: u32| date * 1440 + i64::from(hour * 60 + minute) <= now.minutes();
                if let Some(m) = dated.filter(|_| passed(date, hour)) {
                    if nearest && !passed(date, hour + 12) {
                        hour += 12;
                    } else if m.year.is_none() {
                        date = datephrase::day_of(&Mention { year: Some(now.year + 1), ..m }, now).map_or(date, |next| next + i64::from(after_day));
                    }
                }
                args.insert("at".into(), json!(Local::from_minutes(date * 1440 + i64::from(hour * 60 + minute)).iso()));
                return Some(Intent { tool: "remind".into(), args });
            }
            let later = |h: u32| (h * 60 + minute) as i64 > now.minutes().rem_euclid(1440);
            // As said when it is still ahead today, else twelve hours on when that is.
            let hour = if nearest && matches!(day, None | Some("today")) && !later(hour) && later(hour + 12) { hour + 12 } else { hour };
            let ahead = later(hour);
            // A time without a day is the next such time: later today, else tomorrow.
            let day = match day {
                Some("today") if rolls && !ahead => "tomorrow",
                Some("today") => "today",
                Some(named) if after_day => day_after(named, now),
                Some(named) => named,
                None if ahead => "today",
                None => "tomorrow",
            };
            args.insert("day".into(), json!(day));
            args.insert("time".into(), json!(format!("{hour:02}:{minute:02}")));
        }
    }
    Some(Intent { tool: "remind".into(), args })
}

/// T78.20 p. 1: a Kazakh reminder says its lead-in last ("5 желтоқсанда сағат 9-да анамды құттықтауды еске сал").
/// Only a phrase with a date of the calendar is read here; the rest goes on as before.
fn kazakh_dated(raw: &[&str], words: &[String], now: &Local) -> Option<Intent> {
    const LEADS: [[&str; 2]; 4] = [["еске", "сал"], ["есіме", "сал"], ["еске", "салшы"], ["есіме", "салшы"]];
    const ENDS: [&str; 8] = ["-да", "-де", "-та", "-те", "-ға", "-ге", "-қа", "-ке"];
    let end = words.len().checked_sub(2)?;
    if !LEADS.iter().any(|l| words[end..] == l[..]) {
        return None;
    }
    let rest = &words[..end];
    let mentions = datephrase::dates(rest);
    let [m] = mentions.as_slice() else { return None };
    // Another day, a distance or a repeat is not read here.
    if rest.iter().any(|w| matches!(w.as_str(), "ертең" | "бүгін" | "бүрсігүні" | "кейін" | "соң" | "әр" | "сайын" | "күнде")) {
        return None;
    }
    let part = |w: &str| match w {
        "таңғы" | "таңертең" | "таңертеңгі" => Some("am"),
        "түскі" => Some("дня"),
        "кешкі" | "кешке" => Some("вечера"),
        _ => None,
    };
    let mut used: Vec<usize> = (m.from..m.to).collect();
    let mut time = None;
    for i in (0..rest.len()).filter(|i| !(m.from..m.to).contains(i)) {
        let word = rest[i].as_str();
        let cased = ENDS.iter().find_map(|e| word.strip_suffix(e));
        let number_word = cased.unwrap_or(word);
        let (h, min) = number_word.split_once([':', '.']).map_or((number_word, None), |(h, m)| (h, Some(m)));
        if !(digits(h) && h.len() <= 2 && min.is_none_or(|m| digits(m) && m.len() == 2)) {
            continue;
        }
        let named = i > 0 && (rest[i - 1] == "сағат" || part(&rest[i - 1]).is_some());
        // A bare number is a word of the text ("5 нан сатып ал").
        if !(named || cased.is_some() || min.is_some()) {
            continue;
        }
        if time.is_some() {
            return None;
        }
        let mut hour: u32 = h.parse().ok()?;
        let mut said_part = None;
        used.push(i);
        let mut k = i;
        while k > 0 && (rest[k - 1] == "сағат" || part(&rest[k - 1]).is_some()) {
            k -= 1;
            said_part = said_part.or_else(|| part(&rest[k]));
            used.push(k);
        }
        hour = match said_part {
            Some(p) => hour_after(hour, p)?,
            None if (1..=4).contains(&hour) && min.is_none() => hour + 12,
            None => hour,
        };
        time = Some(clock(hour, min.map_or(Some(0), |m| m.parse().ok())?)?);
    }
    // A word of a time that was not read: the model's.
    if (0..rest.len()).any(|i| !used.contains(&i) && (rest[i] == "сағат" || part(&rest[i]).is_some() || matches!(rest[i].as_str(), "түсте" | "түнде" | "түнгі"))) {
        return None;
    }
    let mut args = Map::new();
    let text: Vec<&str> = raw[..end].iter().enumerate().filter(|(i, _)| !used.contains(i)).map(|(_, w)| *w).collect();
    let text = text.join(" ").trim_matches(|c: char| matches!(c, ',' | '.' | ';' | ':' | '-' | ' ' | '!')).to_string();
    if text.is_empty() || text.chars().count() > crate::assistant::MAX_TEXT {
        return None;
    }
    args.insert("text".into(), Value::String(text));
    let Some(mut date) = datephrase::day_of(m, now) else {
        args.insert("noDate".into(), json!(true));
        if let Some((hour, minute)) = time {
            args.insert("time".into(), json!(format!("{hour:02}:{minute:02}")));
        }
        return Some(Intent { tool: "remind".into(), args });
    };
    match time {
        Some((hour, minute)) => {
            if m.year.is_none() && date * 1440 + i64::from(hour * 60 + minute) <= now.minutes() {
                date = datephrase::day_of(&Mention { year: Some(now.year + 1), ..*m }, now).unwrap_or(date);
            }
            args.insert("at".into(), json!(Local::from_minutes(date * 1440 + i64::from(hour * 60 + minute)).iso()));
        }
        None => {
            args.insert("at".into(), json!(Local::from_minutes(date * 1440).iso()));
            args.insert("askTime".into(), json!(true));
        }
    }
    Some(Intent { tool: "remind".into(), args })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leads() -> Vec<Vec<String>> {
        [&["напомни", "мне"][..], &["напомни"], &["remind", "me", "to"], &["remind", "me"]].iter().map(|l| l.iter().map(|s| s.to_string()).collect()).collect()
    }

    /// 2026-11-24 21:00, a Tuesday.
    fn evening() -> Local {
        Local::new(2026, 11, 24, 21, 0).unwrap()
    }

    fn call(phrase: &str) -> Option<(String, Value)> {
        remind_intent(phrase, &leads(), &evening()).map(|i| (i.args["text"].as_str().unwrap().to_string(), json!({ "day": i.args.get("day"), "time": i.args.get("time"), "in": i.args.get("inMinutes") })))
    }

    fn at(text: &str, day: &str, time: &str) -> Option<(String, Value)> {
        Some((text.to_string(), json!({ "day": day, "time": time, "in": null })))
    }

    /// T78.12: a day without an hour is asked about, and a distance with a half or with a weekday is read.
    /// Today is Tuesday 2026-11-24; "in a month" is Thursday 2026-12-24.
    #[test]
    fn t7812_a_day_without_an_hour_and_the_far_days() {
        let read = |phrase: &str| {
            remind_intent(phrase, &leads(), &evening()).map(|i| {
                let get = |k: &str| i.args.get(k).and_then(|v| v.as_str()).map(String::from).unwrap_or_default();
                let ask = i.args.get("askTime").and_then(|v| v.as_bool()) == Some(true);
                (get("text"), [get("day"), get("at"), get("time"), get("part")].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" "), ask)
            })
        };
        let ask = |text: &str, when: &str| Some((text.to_string(), when.to_string(), true));
        let set = |text: &str, when: &str| Some((text.to_string(), when.to_string(), false));
        for (phrase, expected) in [
            ("Напомни завтра купить хлеб", ask("купить хлеб", "tomorrow")),
            ("remind me on Friday to call", ask("call", "fri")),
            ("напомни мне в пятницу позвонить маме", ask("позвонить маме", "fri")),
            ("напомни сегодня полить цветы", ask("полить цветы", "today")),
            ("напомни послезавтра забрать посылку", ask("забрать посылку", "2026-11-26T00:00")),
            ("напомни через месяц оплатить", ask("оплатить", "2026-12-24T00:00")),
            ("напомни через 3 дня сдать отчёт", ask("сдать отчёт", "2026-11-27T00:00")),
            ("напомни завтра вечером полить цветы", ask("полить цветы", "tomorrow вечера")),
            ("remind me tomorrow morning to water the plants", ask("water the plants", "tomorrow am")),
            ("напомни через полтора месяца продлить полис", ask("продлить полис", "2027-01-08T00:00")),
            ("напомни через полтора месяца в 9 продлить полис", set("продлить полис", "2027-01-08T09:00")),
            ("remind me in a month and a half at 9 pm to renew", set("renew", "2027-01-08T21:00")),
            ("remind me in one and a half months at 9 pm to renew", set("renew", "2027-01-08T21:00")),
            ("напомни через месяц в пятницу в 9 оплатить", set("оплатить", "2026-12-25T09:00")),
            ("напомни в пятницу через неделю в 9 оплатить", set("оплатить", "2026-12-04T09:00")),
            ("напомни позвонить в пятницу через неделю", ask("позвонить", "2026-12-04T00:00")),
            // No day of the reminder: as before, these are left to the model.
            ("напомни купить хлеб", None),
            ("напомни сказать что завтра встреча", None),
            // T78.20: a date of the calendar; it has passed this year (today is 24 November, so 5 December has not).
            ("напомни 5 декабря поздравить", ask("поздравить", "2026-12-05T00:00")),
            ("напоминай по пятницам поливать цветы", None),
            ("напомни завтра", None),
            ("напомни что у меня завтра", None),
            ("remind me what I have tomorrow", None),
            ("напомни сегодня через пару часов позвонить", None),
            // The check of 0.99.0, p. 6: a second day or "next" is the model's, no half of it goes into the text.
            ("напомни в понедельник и среду сходить в зал", None),
            ("напомни завтра купить хлеб и послезавтра молоко", None),
            ("напомни в следующую пятницу оплатить", None),
            ("remind me next Friday to pay", None),
            ("напомни в пятницу на следующей неделе оплатить", None),
            // p. 7: the day is of the thing, not of the reminder.
            ("напомни подготовить отчёт за сегодня", None),
            ("remind me to buy a ticket for Friday", None),
            ("напомни купить билет на пятницу", None),
            ("напомни на завтра купить хлеб", ask("купить хлеб", "tomorrow")),
            ("напомни в понедельник сказать что в среду встреча", ask("сказать что в среду встреча", "mon")),
        ] {
            assert_eq!(read(phrase), expected, "{phrase}");
        }
    }

    /// T78.20 p. 1: a day and a month, in digits and in words, give that date; a passed one is the next year's; one
    /// that does not exist is asked about; a date that is not read is never turned into "tomorrow".
    #[test]
    fn t7820_a_date_of_the_calendar() {
        let leads = leads();
        let read = |phrase: &str| {
            remind_intent(phrase, &leads, &evening()).map(|i| {
                let get = |k: &str| i.args.get(k).and_then(|v| v.as_str()).map(String::from).unwrap_or_default();
                let flag = |k: &str| if i.args.get(k).and_then(|v| v.as_bool()) == Some(true) { format!(" {k}") } else { String::new() };
                let when = [get("day"), get("at"), get("time"), get("part")].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
                format!("{when}{}{}{} «{}»", flag("askTime"), flag("noDate"), flag("half"), get("text")).trim_start().to_string()
            })
        };
        // Today is Tuesday 2026-11-24, 21:00.
        let mut wrong = Vec::new();
        for (phrase, expected) in [
            ("напомни 5 декабря в 9 утра поздравить маму", Some("2026-12-05T09:00 «поздравить маму»")),
            ("напомни пятого декабря в 9 утра поздравить маму", Some("2026-12-05T09:00 «поздравить маму»")),
            ("напомни в 9 утра 5 декабря поздравить маму", Some("2026-12-05T09:00 «поздравить маму»")),
            ("напомни поздравить маму 5 декабря в 9 утра", Some("2026-12-05T09:00 «поздравить маму»")),
            ("напомни 5 декабря поздравить маму", Some("2026-12-05T00:00 askTime «поздравить маму»")),
            ("напомни на 5 декабря купить билет", Some("2026-12-05T00:00 askTime «купить билет»")),
            ("напомни двадцать пятого декабря вечером позвонить", Some("2026-12-25T00:00 вечера askTime «позвонить»")),
            ("напомни 5 января в 10 позвонить", Some("2027-01-05T10:00 «позвонить»")),
            ("напомни 24 ноября в 10 позвонить", Some("2026-11-24T22:00 «позвонить»")),
            ("напомни 24 ноября в 8 утра позвонить", Some("2027-11-24T08:00 «позвонить»")),
            ("напомни 5 декабря 2027 года в 9 позвонить", Some("2027-12-05T09:00 «позвонить»")),
            ("напомни 05.12 в 9:30 позвонить", Some("2026-12-05T09:30 «позвонить»")),
            ("напомни 5 декабря в 6 позвонить", Some("2026-12-05T06:00 half «позвонить»")),
            ("remind me on December 5 at 9 am to call mom", Some("2026-12-05T09:00 «call mom»")),
            ("remind me on the fifth of December at 9 am to call mom", Some("2026-12-05T09:00 «call mom»")),
            ("remind me 5 December to call mom", Some("2026-12-05T00:00 askTime «call mom»")),
            ("напомни 31 февраля в 9 поздравить", Some("09:00 noDate «поздравить»")),
            ("напомни 31 апреля поздравить", Some("noDate «поздравить»")),
            ("напомни 5 декабря в 9 узнать расписание по будням", Some("2026-12-05T09:00 «узнать расписание по будням»")),
            // A deadline, a holiday or a subject is a word of the text: the hour alone is the next one.
            ("напомни в 9 поздравить маму с 8 марта", Some("tomorrow 09:00 «поздравить маму с 8 марта»")),
            ("напомни в 9 сдать отчёт до 5 декабря", Some("tomorrow 09:00 «сдать отчёт до 5 декабря»")),
            ("напомни в 9 сказать что 5 декабря собрание", Some("tomorrow 09:00 «сказать что 5 декабря собрание»")),
            // Not read by the rules: never "tomorrow".
            ("напомни в декабре в 9 поздравить", None),
            ("напомни 5 числа в 9 поздравить", None),
            ("напомни 5 декабря и 7 декабря в 9 поздравить", None),
            ("напомни завтра 5 декабря в 9 поздравить", None),
            ("напомни каждое 5 декабря в 9 поздравить", None),
            ("напомни купить билет на 5 декабря", None),
            // Kazakh: the lead-in comes last.
            ("5 желтоқсанда сағат 9-да анамды құттықтауды еске сал", Some("2026-12-05T09:00 «анамды құттықтауды»")),
            ("желтоқсанның бесінде кешкі 7-де анамды құттықтауды есіме сал", Some("2026-12-05T19:00 «анамды құттықтауды»")),
            ("бесінші желтоқсанда анамды құттықтауды еске сал", Some("2026-12-05T00:00 askTime «анамды құттықтауды»")),
            ("31 ақпанда анамды құттықтауды еске сал", Some("noDate «анамды құттықтауды»")),
            ("5 желтоқсанда түнде анамды құттықтауды еске сал", None),
            ("анамды құттықтауды еске сал", None),
        ] {
            if read(phrase).as_deref() != expected {
                wrong.push(format!("{phrase} => {:?}, not {expected:?}", read(phrase)));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// T78.15: "one and a half" of a week is ten days (the half rounds down), of a minute, an hour or a day it is a delay.
    /// A delay never ends early: a minute and a half is two minutes.
    #[test]
    fn t7815_one_and_a_half() {
        let read = |phrase: &str| {
            remind_intent(phrase, &leads(), &evening()).map(|i| {
                let ask = if i.args.get("askTime").is_some() { "ask " } else { "" };
                let when = i.args.get("inMinutes").map(|m| format!("+{m}")).or_else(|| i.args.get("at").and_then(|a| a.as_str()).map(String::from)).unwrap_or_default();
                format!("{ask}{when} «{}»", i.args["text"].as_str().unwrap_or_default())
            })
        };
        for (phrase, expected) in [
            ("напомни через полторы недели позвонить", Some("ask 2026-12-04T00:00 «позвонить»")),
            ("напомни через полторы недели в 9 позвонить", Some("2026-12-04T09:00 «позвонить»")),
            ("remind me in a week and a half to call", Some("ask 2026-12-04T00:00 «call»")),
            ("remind me in one and a half weeks at 9 to call", Some("2026-12-04T09:00 «call»")),
            ("напомни через полторы минуты выключить плиту", Some("+2 «выключить плиту»")),
            ("напомни через минуту с половиной выключить плиту", Some("+2 «выключить плиту»")),
            ("напомни через час с половиной выключить плиту", Some("+90 «выключить плиту»")),
            ("напомни через 2 часа с половиной выключить плиту", Some("+150 «выключить плиту»")),
            ("напомни через 5 минут с половиной выключить плиту", Some("+6 «выключить плиту»")),
            ("напомни через день с половиной позвонить", Some("+2160 «позвонить»")),
            ("напомни через полтора часа выключить плиту", Some("+90 «выключить плиту»")),
            ("напомни через полтора дня позвонить", Some("+2160 «позвонить»")),
            ("remind me in a minute and a half to stretch", Some("+2 «stretch»")),
            ("remind me in one and a half minutes to stretch", Some("+2 «stretch»")),
            ("remind me in 2 hours and a half to stretch", Some("+150 «stretch»")),
            ("remind me in an hour and a half to stretch", Some("+90 «stretch»")),
            ("remind me in one and a half hours to stretch", Some("+90 «stretch»")),
            ("remind me in a day and a half to call", Some("+2160 «call»")),
            // An hour said beside thirty-six hours: which of the two is meant is left to the model.
            ("напомни через полтора дня в 9 позвонить", None),
        ] {
            assert_eq!(read(phrase).as_deref(), expected, "{phrase}");
        }
        assert_eq!(relative_minutes("выключи компьютер через полтора часа"), Some((90, "выключи компьютер".to_string())));
    }

    #[test]
    fn the_strings_of_the_owner_report() {
        // "в 2215 сделать дюзен" was saved at 22:25, "в 22.14 сделать дизайн" at 23:53.
        assert_eq!(call("напомни мне в 2215 сделать дюзен"), at("сделать дюзен", "today", "22:15"));
        assert_eq!(call("Напомни в 22.14 сделать дизайн"), at("сделать дизайн", "today", "22:14"));
        assert_eq!(call("напомни мне в 22:14 сделать дизайн"), at("сделать дизайн", "today", "22:14"));
        assert_eq!(call("напомни сделать дизайн в 22,14"), at("сделать дизайн", "today", "22:14"));
        assert_eq!(call("в 22 14 напомни сделать дизайн"), at("сделать дизайн", "today", "22:14"));
    }

    #[test]
    fn day_parts_and_relative_times() {
        assert_eq!(call("напомни мне в 10 вечера позвонить маме"), at("позвонить маме", "today", "22:00"));
        assert_eq!(call("напомни мне в десять вечера позвонить маме"), at("позвонить маме", "today", "22:00"));
        assert_eq!(call("напомни в 7 утра выпить воду"), at("выпить воду", "tomorrow", "07:00"), "7:00 has passed: the next one is tomorrow");
        assert_eq!(call("напомни завтра в 9 утра про встречу"), at("про встречу", "tomorrow", "09:00"));
        assert_eq!(call("напомни в пятницу в 15:30 забрать посылку"), at("забрать посылку", "fri", "15:30"));
        assert_eq!(call("напомни в 12 ночи спать"), at("спать", "tomorrow", "00:00"));
        assert_eq!(call("remind me to call mom at 10 pm"), at("call mom", "today", "22:00"));
        assert_eq!(call("remind me at 9:30 to send the report"), at("send the report", "today", "21:30"), "T75.10: the nearest 9:30");
        let (text, when) = call("напомни мне через 5 минут проверить чайник").unwrap();
        assert_eq!((text.as_str(), when["in"].clone()), ("проверить чайник", json!(5)));
        assert_eq!(call("напомни через два часа выключить духовку").unwrap().1["in"], json!(120));
        assert_eq!(call("напомни через час позвонить").unwrap().1["in"], json!(60));
        assert_eq!(call("remind me in half an hour to stretch").unwrap().1["in"], json!(30));
        assert_eq!(call("remind me to stand up in 45 minutes").unwrap(), ("stand up".to_string(), json!({ "day": null, "time": null, "in": 45 })));
    }

    /// T75.6: a bare hour after "в" is a time when the phrase names a day, a verb follows it or it ends the phrase.
    #[test]
    fn t756_a_bare_hour_with_a_day_a_verb_or_at_the_end_is_a_time() {
        assert_eq!(call("напомни завтра в девять позвонить"), at("позвонить", "tomorrow", "09:00"));
        assert_eq!(call("напомни завтра в 9 позвонить"), at("позвонить", "tomorrow", "09:00"));
        // T75.8 p. 3: a noun after a bare hour may be what it counts ("в 3 банка"): the model reads it.
        assert_eq!(call("напомни в пятницу в 9 отчёт"), None);
        assert_eq!(call("напомни в 9 позвонить маме"), at("позвонить маме", "tomorrow", "09:00"));
        assert_eq!(call("напомни позвонить в 9"), at("позвонить", "tomorrow", "09:00"));
        assert_eq!(call("напомни мне в 5 яблок"), None);
        assert_eq!(call("напомни ноль часов пять минут лечь спать"), at("лечь спать", "tomorrow", "00:05"));
        assert_eq!(call("напомни в десять часов вечера выключить свет"), at("выключить свет", "today", "22:00"));
    }

    /// T24.4: a series said in words; the words and the time are cut from the text.
    #[test]
    fn a_series_comes_with_its_repeat_time_and_weekday() {
        let get = |phrase: &str| {
            remind_intent(phrase, &leads(), &evening()).map(|i| {
                let s = |k: &str| i.args.get(k).and_then(|v| v.as_str()).map(String::from);
                (s("text").unwrap(), s("repeat"), s("time"), s("day"), i.args.get("inMinutes").is_some())
            })
        };
        let row = |text: &str, repeat: &str, time: &str, day: Option<&str>| Some((text.to_string(), Some(repeat.to_string()), Some(time.to_string()), day.map(String::from), false));
        assert_eq!(get("напомни каждый день в 9 утра выпить воду"), row("выпить воду", "daily", "09:00", None));
        assert_eq!(get("напомни мне по будням в 8:30 вставать"), row("вставать", "weekdays", "08:30", None));
        assert_eq!(get("напомни по рабочим дням в 18.00 закрывать задачи"), row("закрывать задачи", "weekdays", "18:00", None));
        assert_eq!(get("напомни каждый понедельник в 10 вечера выносить мусор"), row("выносить мусор", "weekly", "22:00", Some("mon")));
        assert_eq!(get("напомни каждую пятницу в 18:00 подводить итоги"), row("подводить итоги", "weekly", "18:00", Some("fri")));
        assert_eq!(get("напомни в 7:15 ежедневно делать зарядку"), row("делать зарядку", "daily", "07:15", None));
        assert_eq!(get("remind me every day at 7 am to take pills"), row("take pills", "daily", "07:00", None));
        assert_eq!(get("remind me on weekdays at 8:30 to stretch"), row("stretch", "weekdays", "08:30", None));
        assert_eq!(get("remind me every Monday at 9:15 to plan the week"), row("plan the week", "weekly", "09:15", Some("mon")));
        // A series without a clock time, or with "in N minutes", is not a series the table can read.
        assert_eq!(get("напомни каждый день пить воду"), None);
        assert_eq!(get("напомни каждый день через 5 минут пить"), None);
    }

    #[test]
    fn what_has_no_time_or_no_text_is_left_to_others() {
        assert_eq!(call("напомни мне купить хлеб"), None, "no time");
        assert_eq!(call("напомни мне в 2215"), None, "no text");
        assert_eq!(call("открой калькулятор в 2215"), None, "no lead-in");
        assert_eq!(call("напомни купить 2.50 литра"), None, "a decimal is not a time without в");
        assert_eq!(call("напомни в 25:99 сделать"), None, "not a clock");
        assert_eq!(call("напомни мне в 5 яблок"), None);
    }
}
