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

/// Every phrase of the closed list, normalised, without repeats.
pub fn phrases(table: &str) -> Vec<String> {
    let Ok(table) = serde_json::from_str::<serde_json::Value>(table) else { return Vec::new() };
    let strings = |v: Option<&serde_json::Value>| -> Vec<String> { v.and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|s| s.as_str().map(str::to_string)).collect()).unwrap_or_default() };
    let mut out = BTreeSet::new();
    for intent in table.get("intents").and_then(|i| i.as_array()).into_iter().flatten() {
        for pattern in strings(intent.get("patterns")) {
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
