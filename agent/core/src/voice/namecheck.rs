//! T48.3b: the second check of the wake word. The recognised text of the sound before the detection and of the command
//! has to start with the name; the name is cut off and the rest is the command.

use super::matcher::{is_cjk, is_mark};

/// The name is among the first words of the text: it starts at one of these.
const STARTS: usize = 3;
/// Shorter words are compared exactly ("aisa" and "лиса" are not the name).
const FUZZY_FROM: usize = 5;
const MAX_DISTANCE: usize = 2;

/// Words in lower case with the byte at which each one ends; CJK characters are words of their own.
fn words(text: &str) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = Vec::new();
    let mut open = false;
    for (at, c) in text.char_indices() {
        let end = at + c.len_utf8();
        if is_cjk(c) {
            out.push((c.to_string(), end));
            open = false;
        } else if c.is_alphanumeric() || is_mark(c) {
            if !open {
                out.push((String::new(), end));
                open = true;
            }
            let last = out.last_mut().expect("a word was just opened");
            last.0.extend(c.to_lowercase());
            last.1 = end;
        } else {
            open = false;
        }
    }
    out
}

fn distance(a: &[char], b: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let next = (diagonal + usize::from(x != y)).min(row[j] + 1).min(row[j + 1] + 1);
            diagonal = row[j + 1];
            row[j + 1] = next;
        }
    }
    row[b.len()]
}

/// The text after the name, or `None` when it does not start with the name.
pub fn strip(text: &str, forms: &[String]) -> Option<String> {
    let said = words(text);
    let forms: Vec<Vec<char>> = forms.iter().map(|f| words(f).into_iter().flat_map(|w| w.0.chars().collect::<Vec<_>>()).collect()).collect();
    // (distance, start, count of words): the closest one, then the earliest, then the shortest.
    let mut best: Option<(usize, usize, usize)> = None;
    for start in 0..said.len().min(STARTS) {
        let mut joined: Vec<char> = Vec::new();
        for (count, (word, _)) in said[start..].iter().take(6).enumerate() {
            // A name in letters is at most three words ("ай сана"); one of CJK characters is longer.
            if count >= 3 && !word.chars().all(is_cjk) {
                break;
            }
            joined.extend(word.chars());
            for form in &forms {
                let d = distance(&joined, form);
                let near = joined.len() >= FUZZY_FROM && form.len() >= FUZZY_FROM && d <= MAX_DISTANCE;
                if (d == 0 || near) && best.is_none_or(|b| (d, start, count) < b) {
                    best = Some((d, start, count));
                }
            }
        }
    }
    let (_, start, count) = best?;
    let rest = &text[said[start + count].1..];
    Some(rest.trim_start_matches(|c: char| !(c.is_alphanumeric() || is_mark(c))).trim_end().to_string())
}

/// T70.12: whether the name itself is among the first words, not only a weak form of it: "asana", "I saw the", or a
/// word that is two sounds away ("Оксана").
pub fn strong(text: &str, forms: &[String]) -> bool {
    const WEAK: [&str; 5] = ["asana", "асана", "eizana", "alzani", "isawthe"];
    let said = words(text);
    let forms: Vec<Vec<char>> = forms
        .iter()
        .map(|f| words(f).into_iter().map(|w| w.0).collect::<String>())
        .filter(|f| !WEAK.contains(&f.as_str()))
        .map(|f| f.chars().collect())
        .collect();
    (0..said.len().min(STARTS)).any(|start| {
        let mut joined = String::new();
        said[start..].iter().take(6).enumerate().any(|(count, (word, _))| {
            if count >= 3 && !word.chars().all(is_cjk) {
                return false;
            }
            joined.push_str(word);
            // Without the "й" these are yoga and "а сама".
            if ["asan", "асан", "асам"].iter().any(|w| joined.starts_with(w)) {
                return false;
            }
            let heard: Vec<char> = joined.chars().collect();
            forms.iter().any(|form| distance(&heard, form) == 0 || heard.len() >= FUZZY_FROM && form.len() >= FUZZY_FROM && distance(&heard, form) <= 1)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn forms(lang: &str) -> Vec<String> {
        super::super::matcher::Table::parse(super::super::host::table_text(lang)).unwrap().wake_forms().to_vec()
    }

    #[test]
    fn the_name_is_cut_off_and_the_command_stays_as_it_was_said() {
        let ru = forms("ru");
        for (said, command) in [
            ("Айсана, открой Chrome.", "открой Chrome."),
            ("Ай сана открой хром", "открой хром"),
            ("Эй, Айсана, громче", "громче"),
            ("Aisana, volume up", "volume up"),
            ("Айсанна, пауза", "пауза"),
            ("Asana pause", "pause"),
            ("ну вот айсана стоп", "стоп"),
            ("Айсана.", ""),
        ] {
            assert_eq!(strip(said, &ru).as_deref(), Some(command), "{said}");
        }
        assert_eq!(strip("アイサナ、音量を上げて", &forms("ja")).as_deref(), Some("音量を上げて"));
        assert_eq!(strip("艾萨娜打开计算器", &forms("zh")).as_deref(), Some("打开计算器"));
        assert_eq!(strip("आइसाना आवाज़ बढ़ाओ", &forms("hi")).as_deref(), Some("आवाज़ बढ़ाओ"));
    }

    #[test]
    fn what_only_sounds_alike_is_not_the_name() {
        let ru = forms("ru");
        for said in ["aisa open chrome", "Алиса, включи свет", "Лиса бежит", "открой браузер", "мы вчера были там а айсана нет", ""] {
            assert_eq!(strip(said, &ru), None, "{said}");
        }
    }

    #[test]
    fn every_language_has_the_forms() {
        for lang in ["ar", "de", "en", "es", "fr", "hi", "ja", "kk", "pt", "ru", "zh"] {
            assert!(forms(lang).iter().any(|f| f == "aisana"), "{lang}");
        }
    }
}
