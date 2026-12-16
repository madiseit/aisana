//! T64.5 (D-57): the closed list of Kazakh command phrases Vosk is limited to, made of `shared/voice/kk.json`.
//! Every pattern that is made of fixed words, verbs (`{v:name}`) and programs (`{app}`) is written out in full; a
//! pattern with free text or a number (`{query}`, `{n}`, `{name}`...) is no closed list and stays with the usual path.
//! Same rules as the measurement of T64.1 (`tools/voice-eval/kk-closed.py`), whose 94 % this list stands for.

use std::collections::BTreeSet;

/// The programs a phrase may name, as the measurement had them (the nominative and the accusative).
const APPS: [&str; 6] = ["калькулятор", "youtube", "браузер", "калькуляторды", "youtube", "браузерді"];

/// Latin names the recognition writes in Cyrillic.
const LATIN: [(&str, &str); 10] = [
    ("youtube", "ютуб"),
    ("discord", "дискорд"),
    ("spotify", "спотифай"),
    ("google", "гугл"),
    ("chrome", "хром"),
    ("wifi", "вайфай"),
    ("bluetooth", "блютуз"),
    ("windows", "виндовс"),
    ("steam", "стим"),
    ("telegram", "телеграм"),
];

/// A phrase as the grammar and the answer of the recognition are compared: lower case, Latin names in Cyrillic, no
/// punctuation, single spaces.
pub fn norm(text: &str) -> String {
    let mut text = text.to_lowercase().replace('ё', "е");
    for (latin, cyrillic) in LATIN {
        text = text.replace(latin, cyrillic);
    }
    let plain: String = text.chars().map(|c| if c.is_alphanumeric() || c.is_whitespace() { c } else { ' ' }).collect();
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

const ONES: [&str; 10] = ["нөл", "бір", "екі", "үш", "төрт", "бес", "алты", "жеті", "сегіз", "тоғыз"];
const TENS: [&str; 10] = ["", "он", "жиырма", "отыз", "қырық", "елу", "алпыс", "жетпіс", "сексен", "тоқсан"];

/// 0..=100 in Kazakh words: "нөл", "он бір", "елу бес", "жүз".
fn number_words(n: usize) -> String {
    match (n, n / 10, n % 10) {
        (100, ..) => "жүз".to_string(),
        (_, 0, one) => ONES[one].to_string(),
        (_, ten, 0) => TENS[ten].to_string(),
        (_, ten, one) => format!("{} {}", TENS[ten], ONES[one]),
    }
}

/// The phrase with its Kazakh number words as digits, when it is about the loudness or the brightness; `None` when
/// nothing changes. Only there: "бір" is also the article "a" and "он" the Russian "he".
pub fn level_digits(phrase: &str) -> Option<String> {
    let lower = phrase.to_lowercase();
    if !["дыбыс", "дауыс", "даус", "жарықтық", "жарықтығ"].iter().any(|stem| lower.contains(stem)) {
        return None;
    }
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let one = |w: &str| ONES.iter().position(|o| *o == w);
    let mut out: Vec<String> = Vec::new();
    let (mut i, mut changed) = (0, false);
    while i < words.len() {
        let (value, used) = if words[i] == "жүз" {
            (Some(100), 1)
        } else if let Some(ten) = TENS.iter().position(|t| !t.is_empty() && *t == words[i]) {
            match words.get(i + 1).and_then(|w| one(w)).filter(|u| *u > 0) {
                Some(unit) => (Some(ten * 10 + unit), 2),
                None => (Some(ten * 10), 1),
            }
        } else {
            (one(words[i]), 1)
        };
        match value {
            Some(v) => {
                out.push(v.to_string());
                changed = true;
            }
            None => out.push(words[i].to_string()),
        }
        i += used;
    }
    changed.then(|| out.join(" "))
}

/// Every phrase of the closed list, normalised, without repeats.
pub fn phrases(table: &str) -> Vec<String> {
    let Ok(table) = serde_json::from_str::<serde_json::Value>(table) else { return Vec::new() };
    let strings = |v: Option<&serde_json::Value>| -> Vec<String> { v.and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|s| s.as_str().map(str::to_string)).collect()).unwrap_or_default() };
    let mut out = BTreeSet::new();
    for intent in table.get("intents").and_then(|i| i.as_array()).into_iter().flatten() {
        // T65.7: the number of "set the loudness / the brightness" is closed too: 0..=100 in words.
        let level = matches!(intent.get("tool").and_then(|t| t.as_str()), Some("volume" | "brightness")) && intent.pointer("/args/op").and_then(|o| o.as_str()) == Some("set");
        for pattern in strings(intent.get("patterns")) {
            if level && pattern.contains("громкость") {
                continue;
            }
            let mut choices: Vec<Vec<String>> = Vec::new();
            let mut closed = true;
            let mut rest = pattern.as_str();
            while !rest.is_empty() {
                let Some(open) = rest.find('{') else {
                    choices.push(vec![rest.to_string()]);
                    break;
                };
                if open > 0 {
                    choices.push(vec![rest[..open].to_string()]);
                }
                let Some(length) = rest[open..].find('}') else {
                    closed = false;
                    break;
                };
                let slot = &rest[open + 1..open + length];
                if let Some(name) = slot.strip_prefix("v:") {
                    choices.push(strings(table.get("verbs").and_then(|v| v.get(name))));
                } else if slot == "app" {
                    choices.push(APPS.iter().map(|a| a.to_string()).collect());
                } else if slot == "n" && level {
                    choices.push((0..=100).map(number_words).collect());
                } else {
                    // Free text or a number: not a closed list.
                    closed = false;
                    break;
                }
                rest = &rest[open + length + 1..];
            }
            if !closed {
                continue;
            }
            let mut combos = vec![String::new()];
            for options in &choices {
                combos = combos.iter().flat_map(|head| options.iter().map(move |o| format!("{head}{o}"))).collect();
            }
            out.extend(combos.iter().map(|c| norm(c)).filter(|c| !c.is_empty()));
        }
    }
    // The phrases of "show the desktop" are whole sentences of the table, no patterns.
    out.extend(strings(table.get("desktop_phrases")).iter().map(|p| norm(p)).filter(|p| !p.is_empty()));
    out.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = r#"{
        "verbs": { "turn_on": ["қос", "қосып жібер"], "open": ["аш"] },
        "intents": [
            { "tool": "music_play", "patterns": ["музыканы {v:turn_on}", "Музыканы  {v:turn_on}!"] },
            { "tool": "app_open", "patterns": ["{app} {v:open}", "{query} {v:open}", "дыбыс {n} пайыз"] },
            { "tool": "broken", "patterns": ["{v:open"] }
        ]
    }"#;

    #[test]
    fn a_pattern_of_fixed_words_verbs_and_programs_is_written_out_in_full() {
        let list = phrases(TABLE);
        assert!(list.contains(&"музыканы қос".to_string()) && list.contains(&"музыканы қосып жібер".to_string()));
        assert!(list.contains(&"калькулятор аш".to_string()) && list.contains(&"браузерді аш".to_string()));
        // `youtube` is written as the recognition writes it.
        assert!(list.contains(&"ютуб аш".to_string()));
    }

    #[test]
    fn a_pattern_with_free_text_a_number_or_a_broken_slot_is_left_out() {
        let list = phrases(TABLE);
        assert!(list.iter().all(|p| !p.contains("query") && !p.contains("пайыз")));
        assert!(!list.iter().any(|p| p == "аш"), "the broken pattern gives nothing");
        assert_eq!(list.iter().filter(|p| *p == "музыканы қос").count(), 1, "the same phrase twice is one");
    }

    /// T65.7: what Vosk may hear for a loudness and a brightness, and that the table understands it.
    #[test]
    fn a_level_said_in_words_is_in_the_grammar_and_is_understood() {
        use crate::voice::matcher::{Match, Table};
        let text = include_str!("../../../../shared/voice/kk.json");
        let list = phrases(text);
        let table = Table::parse(text).unwrap();
        for (say, tool, value) in [
            ("дыбысты елу пайыз", "volume", 50),
            ("дыбыс елу", "volume", 50),
            ("дыбыс елу бес", "volume", 55),
            ("дыбысты он пайыз", "volume", 10),
            ("дыбысты он бір пайыз", "volume", 11),
            ("дыбыс нөл пайыз", "volume", 0),
            ("дыбысты жүз пайыз", "volume", 100),
            ("дыбысты тоқсан тоғыз пайызға қой", "volume", 99),
            ("жарықтықты жетпіс пайыз", "brightness", 70),
            ("жарықтық отыз бес", "brightness", 35),
            ("дыбысты 50 пайыз", "volume", 50),
        ] {
            if !say.contains("50") {
                assert!(list.binary_search(&say.to_string()).is_ok(), "not in the grammar: {say}");
            }
            let Match::Hit(hit) = table.matches(say) else { panic!("not understood: {say}") };
            assert_eq!(hit.tool, tool, "{say}");
            assert_eq!(hit.args.get("op").and_then(|o| o.as_str()), Some("set"), "{say}");
            assert_eq!(hit.args.get("value").and_then(|v| v.as_i64()), Some(value), "{say}: {:?}", hit.args);
        }
        for n in 0..=100 {
            let say = format!("дыбысты {} пайыз", number_words(n));
            assert_eq!(level_digits(&say), Some(format!("дыбысты {n} пайыз")));
        }
        assert_eq!(level_digits("бір минуттан кейін"), None, "only a loudness or a brightness");
    }

    #[test]
    fn the_phrases_are_normalised_like_the_answers() {
        assert_eq!(norm("  Музыканы,  ҚОС! "), "музыканы қос");
        assert_eq!(norm("YouTube аш"), "ютуб аш");
        assert!(phrases("not json").is_empty());
    }

    /// The real table: thousands of phrases, and the everyday commands of the owner are among them (T64.4).
    #[test]
    fn the_real_table_has_the_everyday_commands() {
        let list = phrases(include_str!("../../../../shared/voice/kk.json"));
        assert!(list.len() > 1500, "{} phrases", list.len());
        for phrase in ["музыканы қос", "жұмыс үстелін көрсет", "бүгін ауа райы қандай"] {
            assert!(list.iter().any(|p| p == phrase), "missing: {phrase}");
        }
        assert!(list.windows(2).all(|w| w[0] < w[1]), "sorted and without repeats");
    }
}
