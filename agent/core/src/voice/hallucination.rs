//! T67.3b: a recognition of silence or noise writes what it saw most in its training: subtitle credits, "thanks for
//! watching". Such a text is dropped before it is understood, without a word. The phrases are data
//! (`shared/voice/hallucinations.json`).

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;

#[derive(Deserialize)]
struct Raw {
    exact: HashMap<String, Vec<String>>,
    starts: HashMap<String, Vec<String>>,
}

struct Lists {
    exact: Vec<String>,
    starts: Vec<String>,
}

/// The text as it is compared: lower case, `ё` as `е`, apostrophes gone, any other punctuation a space.
fn plain(text: &str) -> String {
    let mut out = String::new();
    for c in text.to_lowercase().chars() {
        match c {
            '\'' | '’' => {}
            'ё' => out.push('е'),
            c if c.is_whitespace() || c.is_ascii_punctuation() || "…«»“”„¡¿。、，！？：；・「」『』（）؟،؛।–—♪".contains(c) => out.push(' '),
            c => out.push(c),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn lists() -> &'static Lists {
    static LISTS: OnceLock<Lists> = OnceLock::new();
    LISTS.get_or_init(|| {
        let raw: Raw = serde_json::from_str(include_str!("../../../../shared/voice/hallucinations.json")).expect("shared/voice/hallucinations.json parses");
        let flat = |m: HashMap<String, Vec<String>>| m.into_values().flatten().map(|p| plain(&p)).filter(|p| !p.is_empty()).collect();
        Lists { exact: flat(raw.exact), starts: flat(raw.starts) }
    })
}

/// Whether the recognised text is a known invention of the recognition. Every language is looked at: what is invented
/// does not keep to the language of speech.
pub fn is_invented(text: &str) -> bool {
    let said = plain(text);
    let l = lists();
    l.exact.iter().any(|p| *p == said)
        || l.starts.iter().any(|p| {
            said.strip_prefix(p.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with(' ') || p.chars().any(super::matcher::is_cjk))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice::host::table_text;
    use crate::voice::intent_eval::eval_context;
    use crate::voice::matcher::Table;
    use crate::voice::pipeline::{step, Env, Event, Phase, Source, State, CONFIRM_TIMEOUT_MS};

    fn heard(lang: &str, text: &str) -> (State, usize) {
        let (table, ctx) = (Table::parse(table_text(lang)).unwrap(), eval_context(lang));
        let env = Env { table: &table, ctx: &ctx, confirm_ms: CONFIRM_TIMEOUT_MS, dictate: false };
        let s = State { phase: Phase::Transcribing, id: Some("1".into()), source: Some(Source::Pc), ..State::idle() };
        let (state, effects) = step(&s, Event::Transcript(Ok(text.into())), 0, &env);
        (state, effects.len())
    }

    /// The two requests of the owner's journal (2026-12-11) that went to the model and were answered.
    #[test]
    fn the_credits_from_the_owners_journal_never_reach_the_model() {
        for text in ["Субтитры создавал DimaTorzok", "субтитры создавал dimatorzok"] {
            let (state, effects) = heard("ru", text);
            assert_eq!((state.phase, state.reply_key.map(|k| k.key), effects), (Phase::Idle, None, 0), "{text}");
        }
    }

    #[test]
    fn every_phrase_of_the_list_is_dropped_without_a_word() {
        let raw: Raw = serde_json::from_str(include_str!("../../../../shared/voice/hallucinations.json")).unwrap();
        for lang in ["en", "ru", "kk", "de", "es", "fr", "pt", "zh", "ja", "hi", "ar"] {
            let (exact, starts) = (raw.exact.get(lang).expect(lang), raw.starts.get(lang).expect(lang));
            let credited = starts.iter().map(|p| format!("{p} Alex"));
            for text in exact.iter().cloned().chain(credited) {
                let (state, effects) = heard(lang, &text);
                assert_eq!((state.phase, effects), (Phase::Idle, 0), "{lang}: {text}");
            }
        }
    }

    /// How many requests of a journal the filter drops: `AISANA_JOURNAL=<phrases.jsonl> cargo test -p aisana-core --lib
    /// the_filter_on_a_journal -- --ignored --nocapture`. It prints only what is dropped.
    #[test]
    #[ignore]
    fn the_filter_on_a_journal() {
        let text = std::fs::read_to_string(std::env::var("AISANA_JOURNAL").expect("AISANA_JOURNAL")).unwrap();
        let heard: Vec<String> = text.lines().filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok()).filter_map(|v| v["heard"].as_str().map(str::to_string)).collect();
        let dropped: Vec<&String> = heard.iter().filter(|h| is_invented(h)).collect();
        println!("dropped {} of {} requests", dropped.len(), heard.len());
        for h in dropped {
            println!("  {h}");
        }
    }

    #[test]
    fn a_recording_with_less_than_300_ms_of_speech_ends_without_a_word() {
        use crate::voice::pipeline::{too_short, Effect};
        assert!(too_short(Some(100)) && too_short(Some(299)));
        assert!(!too_short(Some(0)) && !too_short(Some(300)) && !too_short(None));
        let (table, ctx) = (Table::parse(table_text("ru")).unwrap(), eval_context("ru"));
        let env = Env { table: &table, ctx: &ctx, confirm_ms: CONFIRM_TIMEOUT_MS, dictate: false };
        let s = State { phase: Phase::Listening, id: Some("1".into()), source: Some(Source::Pc), ..State::idle() };
        let (state, effects) = step(&s, Event::TooShort, 0, &env);
        assert_eq!((state.phase, state.reply_key.map(|k| k.key), effects), (Phase::Idle, None, vec![Effect::StopCapture]));
    }

    #[test]
    fn a_real_phrase_is_kept() {
        for text in ["включи субтитры", "что такое субтитры", "спасибо", "спасибо за помощь", "thank you", "thanks for the help", "open subtitles", "продолжение", "подписывайся", "громче", "字幕", "谢谢", "ありがとう", "gracias", "merci", "danke"] {
            assert!(!is_invented(text), "{text}");
        }
    }
}
