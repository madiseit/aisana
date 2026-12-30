//! T78.20 p. 1: a date of the calendar in a reminder ("5 декабря", "пятого декабря", "December 5th", "желтоқсанның
//! бесінде", "05.12"), in Russian, English and Kazakh. The words are normalised (lowercase, punctuation trimmed).

use crate::assistant::Local;

/// A date said at the words `[from, to)`, its preposition and year included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Mention {
    pub from: usize,
    pub to: usize,
    pub month: u32,
    pub day: u32,
    pub year: Option<i32>,
}

const RU: [&str; 12] = ["января", "февраля", "марта", "апреля", "мая", "июня", "июля", "августа", "сентября", "октября", "ноября", "декабря"];
const RU_IN: [&str; 12] = ["январе", "феврале", "марте", "апреле", "мае", "июне", "июле", "августе", "сентябре", "октябре", "ноябре", "декабре"];
const EN: [&str; 12] = ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];
const KK: [&str; 12] = ["қаңтар", "ақпан", "наурыз", "сәуір", "мамыр", "маусым", "шілде", "тамыз", "қыркүйек", "қазан", "қараша", "желтоқсан"];
const KK_GENITIVE: [&str; 6] = ["ның", "нің", "дың", "дің", "тың", "тің"];
const KK_CASES: [&str; 8] = ["да", "де", "та", "те", "ға", "ге", "қа", "ке"];

fn word(words: &[String], k: usize) -> &str {
    words.get(k).map(String::as_str).unwrap_or_default()
}

/// A Kazakh month with its case ending; `true` with the genitive, after which the day follows.
fn kk_month(w: &str) -> Option<(u32, bool)> {
    KK.iter().zip(1..).find_map(|(stem, n)| {
        let end = w.strip_prefix(stem)?;
        let genitive = KK_GENITIVE.contains(&end);
        (genitive || end.is_empty() || KK_CASES.contains(&end)).then_some((n, genitive))
    })
}

/// A month that may follow its day.
fn month_after_day(w: &str) -> Option<u32> {
    let w = w.replace('ё', "е");
    RU.iter().position(|m| *m == w).or_else(|| EN.iter().position(|m| *m == w)).map(|i| i as u32 + 1).or_else(|| kk_month(&w).map(|(n, _)| n))
}

fn ru_ordinal(w: &str) -> Option<u32> {
    const GENITIVE: [&str; 20] = ["первого", "второго", "третьего", "четвертого", "пятого", "шестого", "седьмого", "восьмого", "девятого", "десятого", "одиннадцатого", "двенадцатого", "тринадцатого", "четырнадцатого", "пятнадцатого", "шестнадцатого", "семнадцатого", "восемнадцатого", "девятнадцатого", "двадцатого"];
    const NOMINATIVE: [&str; 20] = ["первое", "второе", "третье", "четвертое", "пятое", "шестое", "седьмое", "восьмое", "девятое", "десятое", "одиннадцатое", "двенадцатое", "тринадцатое", "четырнадцатое", "пятнадцатое", "шестнадцатое", "семнадцатое", "восемнадцатое", "девятнадцатое", "двадцатое"];
    let w = w.replace('ё', "е");
    if w == "тридцатого" || w == "тридцатое" {
        return Some(30);
    }
    GENITIVE.iter().position(|o| *o == w).or_else(|| NOMINATIVE.iter().position(|o| *o == w)).map(|i| i as u32 + 1)
}

fn en_ordinal(w: &str) -> Option<u32> {
    const ORDINALS: [&str; 20] = ["first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth", "eleventh", "twelfth", "thirteenth", "fourteenth", "fifteenth", "sixteenth", "seventeenth", "eighteenth", "nineteenth", "twentieth"];
    if w == "thirtieth" {
        return Some(30);
    }
    ORDINALS.iter().position(|o| *o == w).map(|i| i as u32 + 1)
}

/// "бесінші", "бесінде", "бесі": the day of a Kazakh month.
fn kk_ordinal(w: &str) -> Option<u32> {
    const STEMS: [(&str, u32); 11] = [("бір", 1), ("екі", 2), ("үш", 3), ("төрт", 4), ("бес", 5), ("алты", 6), ("жеті", 7), ("сегіз", 8), ("тоғыз", 9), ("жиырма", 20), ("отыз", 30)];
    const ENDS: [&str; 15] = ["інші", "інде", "і", "ыншы", "ында", "ы", "нші", "ншы", "сінде", "сында", "сі", "сы", "сыншы", "інші", "де"];
    if let Some(end) = w.strip_prefix("он") {
        if ENDS.contains(&end) {
            return Some(10);
        }
    }
    STEMS.iter().find_map(|(stem, n)| w.strip_prefix(stem).filter(|end| ENDS.contains(end)).map(|_| *n))
}

/// A day written in digits: "5", "5-го", "5th", "5-і".
fn digits_day(w: &str) -> Option<u32> {
    let digits = w.chars().take_while(char::is_ascii_digit).count();
    if !(1..=2).contains(&digits) {
        return None;
    }
    let end = &w[digits..];
    let suffix = matches!(end, "" | "го" | "е" | "ое" | "st" | "nd" | "rd" | "th") || end.strip_prefix('-').is_some_and(|e| !e.is_empty() && e.chars().all(|c| c.is_alphabetic()));
    suffix.then(|| w[..digits].parse().ok()).flatten()
}

/// The day that begins at `k` and how many words it takes.
fn day_at(words: &[String], k: usize) -> Option<(u32, usize)> {
    let w = word(words, k);
    if let Some(day) = digits_day(w) {
        return Some((day, 1));
    }
    // "двадцать пятого", "twenty first", "жиырма бесінде", and "twenty-first".
    let tens = |w: &str| match w {
        "двадцать" | "twenty" | "жиырма" => Some(20),
        "тридцать" | "thirty" | "отыз" => Some(30),
        "он" => Some(10),
        _ => None,
    };
    let unit = |w: &str| ru_ordinal(w).or_else(|| en_ordinal(w)).or_else(|| kk_ordinal(w)).filter(|n| (1..10).contains(n));
    if let Some(t) = tens(w) {
        if let Some(u) = unit(word(words, k + 1)) {
            return Some((t + u, 2));
        }
    }
    if let Some((t, u)) = w.split_once('-').and_then(|(a, b)| tens(a).zip(unit(b))) {
        return Some((t + u, 1));
    }
    ru_ordinal(w).or_else(|| en_ordinal(w)).or_else(|| kk_ordinal(w)).map(|day| (day, 1))
}

/// A year behind a date: "2027", "2027 года".
fn year_at(words: &[String], k: usize) -> Option<(i32, usize)> {
    let w = word(words, k);
    let year: i32 = (w.len() == 4).then(|| w.parse().ok()).flatten().filter(|y| (2000..2100).contains(y))?;
    Some((year, 1 + usize::from(matches!(word(words, k + 1), "года" | "год" | "г"))))
}

/// "05.12", "05.12.2026", and "на 5.12": the month always has two digits. A dot after "в" or "at" is a time, and a
/// bare one in the middle of the words is most often a number.
fn numeric(words: &[String], i: usize) -> Option<Mention> {
    let w = word(words, i);
    let mut parts = w.split('.');
    let (d, m, y) = (parts.next()?, parts.next()?, parts.next());
    if parts.next().is_some() || !(1..=2).contains(&d.len()) || m.len() != 2 || ![d, m].iter().all(|p| p.chars().all(|c| c.is_ascii_digit())) {
        return None;
    }
    let before = i.checked_sub(1).map(|p| word(words, p)).unwrap_or_default();
    if matches!(before, "в" | "во" | "к" | "at" | "by") {
        return None;
    }
    let year = match y {
        Some(y) => Some((y.len() == 4).then(|| y.parse::<i32>().ok()).flatten().filter(|y| (2000..2100).contains(y))?),
        None => None,
    };
    let month: u32 = m.parse().ok()?;
    let day: u32 = d.parse().ok()?;
    let marked = year.is_some() || matches!(before, "на" | "on");
    // Without a year and "на": two digits on both sides, at the start of the words or next to a time.
    let time_beside = matches!(word(words, i + 1), "в" | "at") || i >= 2 && matches!(word(words, i - 2), "в" | "at");
    if !(1..=12).contains(&month) || !(marked || d.len() == 2 && (i == 0 || time_beside)) {
        return None;
    }
    Some(Mention { from: i, to: i + 1, month, day, year })
}

/// The date that begins with the word `i`: the day and the month in either order. The preposition is not in it.
fn date_at(words: &[String], i: usize) -> Option<Mention> {
    if let Some(found) = numeric(words, i) {
        return Some(found);
    }
    let mention = |to: usize, month: u32, day: u32| Some(Mention { from: i, to, month, day, year: None });
    if let Some((day, len)) = day_at(words, i) {
        let k = i + len + usize::from(word(words, i + len) == "of");
        if let Some(month) = month_after_day(word(words, k)) {
            // "at 9 december 5": the nine is a time.
            let time = matches!(i.checked_sub(1).map(|p| word(words, p)), Some("в" | "во" | "at")) && digits_day(word(words, k + 1)).is_some();
            if !time {
                return mention(k + 1, month, day);
            }
        }
    }
    // The month first: "december 5", "december the fifth", "желтоқсанның бесінде".
    let w = word(words, i);
    let en = EN.iter().position(|m| *m == w).map(|n| n as u32 + 1);
    let kk = kk_month(w).filter(|(_, genitive)| *genitive).map(|(n, _)| n);
    if let Some(month) = en.or(kk) {
        let k = i + 1 + usize::from(word(words, i + 1) == "the");
        if let Some((day, len)) = day_at(words, k) {
            return mention(k + len, month, day);
        }
    }
    None
}

/// Every date of the words, each with its preposition ("на", "on the"), its year and "күні".
pub(crate) fn dates(words: &[String]) -> Vec<Mention> {
    let mut found: Vec<Mention> = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let Some(mut m) = date_at(words, i) else {
            i += 1;
            continue;
        };
        if m.year.is_none() {
            if let Some((year, len)) = year_at(words, m.to) {
                (m.year, m.to) = (Some(year), m.to + len);
            } else if m.from >= 2 && word(words, m.from - 1) == "жылы" {
                if let Some((year, _)) = year_at(words, m.from - 2) {
                    (m.year, m.from) = (Some(year), m.from - 2);
                }
            }
        }
        m.to += usize::from(word(words, m.to) == "күні");
        let floor = found.last().map_or(0, |f| f.to);
        while m.from > floor && matches!(word(words, m.from - 1), "на" | "on" | "the") {
            m.from -= 1;
        }
        i = m.to;
        found.push(m);
    }
    found
}

/// Whether a date at `from` is a word of what is to be done: a deadline, a holiday or a subject ("до 5 декабря",
/// "с 8 марта", "about the December 5 meeting").
pub(crate) fn of_the_text(words: &[String], from: usize) -> bool {
    from.checked_sub(1).map(|p| word(words, p)).is_some_and(|w| matches!(w, "с" | "со" | "до" | "за" | "к" | "про" | "о" | "об" | "перед" | "после" | "from" | "until" | "till" | "by" | "for" | "before" | "after" | "about" | "of" | "starting"))
}

/// A date is spoken of that was not read ("в декабре", "в конце декабря", "5 числа"): such a phrase must never be set
/// for "today" or "tomorrow" by the hour alone.
pub(crate) fn unread_date(words: &[String], read: &[Mention]) -> bool {
    (0..words.len()).filter(|i| !read.iter().any(|m| (m.from..m.to).contains(i))).any(|i| {
        let w = word(words, i).replace('ё', "е");
        let before = i.checked_sub(1).map(|p| word(words, p)).unwrap_or_default();
        let month = RU.contains(&w.as_str())
            || RU_IN.contains(&w.as_str()) && matches!(before, "в" | "во")
            || EN.contains(&w.as_str()) && !matches!(w.as_str(), "may" | "march")
            || matches!(w.as_str(), "may" | "march") && matches!(before, "in")
            || kk_month(&w).is_some() && day_at(words, i + 1).is_some();
        let numbers = w == "числа" && i > 0 && day_at(words, i - 1).is_some();
        (month || numbers) && !of_the_text(words, i)
    })
}

/// The number of the day of the date (minutes of `Local` by 1440): this year, or the next one when the day has passed.
/// `None`: there is no such date.
pub(crate) fn day_of(m: &Mention, now: &Local) -> Option<i64> {
    let on = |year: i32| Local::new(year, m.month, m.day, 0, 0).map(|at| at.minutes().div_euclid(1440));
    match m.year {
        Some(year) => on(year),
        None => {
            let today = now.minutes().div_euclid(1440);
            on(now.year).filter(|day| *day >= today).or_else(|| on(now.year + 1))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split(text: &str) -> Vec<String> {
        text.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()).collect()
    }

    fn read(text: &str) -> Vec<(u32, u32, Option<i32>)> {
        dates(&split(text)).iter().map(|m| (m.day, m.month, m.year)).collect()
    }

    #[test]
    fn t7820_dates_in_digits_and_words() {
        let mut wrong = Vec::new();
        for (text, day, month, year) in [
            ("5 декабря", 5, 12, None), ("пятого декабря", 5, 12, None), ("пятое декабря", 5, 12, None), ("5-го декабря", 5, 12, None), ("двадцать пятого декабря", 25, 12, None),
            ("тридцать первого декабря", 31, 12, None), ("1 января 2027 года", 1, 1, Some(2027)), ("на 8 марта", 8, 3, None), ("31 февраля", 31, 2, None),
            ("05.12", 5, 12, None), ("05.12.2026", 5, 12, Some(2026)), ("на 5.12", 5, 12, None),
            ("December 5", 5, 12, None), ("December 5th", 5, 12, None), ("5 December", 5, 12, None), ("5th of December", 5, 12, None), ("on the fifth of December", 5, 12, None),
            ("December the twenty first", 21, 12, None), ("twenty-first of May", 21, 5, None), ("May 5, 2027", 5, 5, Some(2027)),
            ("5 желтоқсанда", 5, 12, None), ("бесінші желтоқсанда", 5, 12, None), ("желтоқсанның 5-і", 5, 12, None), ("желтоқсанның бесінде", 5, 12, None),
            ("жиырма бесінші қаңтарда", 25, 1, None), ("желтоқсанның он бесінде", 15, 12, None), ("2027 жылы 5 желтоқсанда", 5, 12, Some(2027)), ("5 наурыз күні", 5, 3, None),
        ] {
            if read(text) != vec![(day, month, year)] {
                wrong.push(format!("{text} => {:?}", read(text)));
            }
        }
        for text in ["купить 1.5 литра молока", "в 12.10 позвонить", "проверить курс 12.50", "в 5 позвонить", "may I ask", "march five miles", "мне 5 раз позвонить"] {
            if !read(text).is_empty() {
                wrong.push(format!("{text} => {:?}", read(text)));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn t7820_a_passed_date_is_next_year_and_no_such_date_is_none() {
        let now = Local::new(2026, 12, 31, 10, 0).unwrap();
        let day = |y: i32, m: u32, d: u32| Local::new(y, m, d, 0, 0).map(|at| at.minutes().div_euclid(1440));
        let of = |day: u32, month: u32, year: Option<i32>| day_of(&Mention { from: 0, to: 0, month, day, year }, &now);
        assert_eq!(of(5, 12, None), day(2027, 12, 5));
        assert_eq!(of(31, 12, None), day(2026, 12, 31));
        assert_eq!(of(31, 2, None), None);
        assert_eq!(of(31, 4, None), None);
        assert_eq!(of(0, 3, None), None);
        assert_eq!(of(5, 12, Some(2025)), day(2025, 12, 5));
    }

    #[test]
    fn t7820_a_date_that_is_not_read_is_seen() {
        let unread = |text: &str| {
            let words = split(text);
            unread_date(&words, &dates(&words))
        };
        for text in ["напомни в декабре в 9", "в конце декабря в 9", "5 числа в 9", "remind me in December at 9"] {
            assert!(unread(text), "{text}");
        }
        for text in ["в 9 сдать отчёт за декабрь", "сдать отчёт до декабря", "may I call at 9", "позвонить про мартини", "5 декабря"] {
            assert!(!unread(text), "{text}");
        }
    }
}
