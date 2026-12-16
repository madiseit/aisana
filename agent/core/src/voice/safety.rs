//! T67.1a: a misheard phrase must not become somebody else's command. A question is only answered, a dangerous action
//! waits for a "yes", one word does nothing dangerous, and the model changes the loudness or the theme only for a phrase
//! that speaks of them. The words and the kinds are data (`shared/voice/safety.json`). Pure functions only.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;

use super::matcher::{tokens, Table};
use super::quick::Quick;
use super::tools::{Context, ToolCall, Validated};
use crate::model::SystemOp;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Raw {
    question_words: HashMap<String, Vec<String>>,
    question_marks: Vec<String>,
    answer_tools: Vec<String>,
    confirm: RawConfirm,
    model_needs_word: HashMap<String, Vec<String>>,
}

#[derive(Deserialize)]
struct RawConfirm {
    ms: u64,
    kinds: Vec<String>,
}

fn data() -> &'static Raw {
    static DATA: OnceLock<Raw> = OnceLock::new();
    DATA.get_or_init(|| serde_json::from_str(include_str!("../../../../shared/voice/safety.json")).expect("shared/voice/safety.json parses"))
}

/// Whether the phrase asks: it has a question mark, or begins (the name of the assistant and polite words aside) with a
/// question word of its language.
pub fn is_question(phrase: &str, table: &Table) -> bool {
    let d = data();
    if d.question_marks.iter().any(|m| phrase.contains(m.as_str())) {
        return true;
    }
    let Some(words) = d.question_words.get(table.lang()) else { return false };
    let bare = table.without_fillers(phrase);
    let said = tokens(bare.as_deref().unwrap_or(phrase));
    // Chinese and Japanese are written without spaces: the question word is the beginning of the text.
    if matches!(table.lang(), "zh" | "ja") {
        let text: String = said.concat();
        return words.iter().any(|w| text.starts_with(w.as_str()));
    }
    let all = tokens(phrase);
    // "Что-то слишком громко" begins with no question word: a word with a hyphen is one word.
    let lower = phrase.to_lowercase();
    if lower.split_whitespace().take(2).any(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).contains('-') && all.first().is_some_and(|f| w.starts_with(f.as_str()))) {
        return false;
    }
    words.iter().map(|w| tokens(w)).any(|w| !w.is_empty() && (said.starts_with(&w) || all.starts_with(&w)))
}

/// What a question may end in: the tools that tell something.
pub fn answers(call: &ToolCall) -> bool {
    let tool = super::intent_eval::raw_of(call).0;
    data().answer_tools.iter().any(|t| t == tool)
}

/// The kind of a dangerous call, as `confirm.kinds` names it.
fn kind(call: &ToolCall, ctx: &Context) -> Option<&'static str> {
    use super::guard::Danger;
    match call {
        ToolCall::CloseApp { .. } => Some("close_app"),
        ToolCall::CloseHeavy { force: false, .. } => Some("close_app"),
        ToolCall::CloseHeavy { force: true, .. } => Some("kill_process"),
        ToolCall::Window(super::winops::WindowOp::Close) => Some("close_window"),
        ToolCall::System(SystemOp::Shutdown) | ToolCall::Quick(Quick::ShutdownIn(_)) => Some("shutdown"),
        ToolCall::System(SystemOp::Restart) => Some("restart"),
        ToolCall::System(SystemOp::Sleep) => Some("sleep"),
        ToolCall::System(SystemOp::Signout) => Some("sign_out"),
        ToolCall::RunAction { action_id } => ctx.guarded.iter().filter(|(id, _)| id == action_id).find_map(|(_, d)| match d {
            Danger::Sleep => Some("sleep"),
            Danger::Shutdown => Some("shutdown"),
            Danger::Restart => Some("restart"),
            Danger::SignOut => Some("sign_out"),
            Danger::Close => Some("close_app"),
            _ => None,
        }),
        _ => None,
    }
}

/// Whether the call is done by voice only after a "yes".
pub fn dangerous(call: &ToolCall, ctx: &Context) -> bool {
    kind(call, ctx).is_some_and(|k| data().confirm.kinds.iter().any(|have| have == k))
}

/// How long a question about a dangerous call waits for its "yes".
pub fn confirm_ms() -> u64 {
    data().confirm.ms
}

/// Makes a dangerous call a question, with the text of the question when the call brings none.
pub fn ask_first(v: &mut Validated, ctx: &Context) {
    if !dangerous(&v.call, ctx) {
        return;
    }
    v.confirm = true;
    if v.key.is_some() && v.key != Some("voice.confirm.run") {
        return;
    }
    match &v.call {
        ToolCall::CloseApp { name, .. } | ToolCall::CloseHeavy { name, .. } => {
            v.summary = format!("Close {name}?");
            v.args = [("name".to_string(), name.clone())].into_iter().collect();
            v.key = Some("voice.confirm.close_heavy");
        }
        ToolCall::Window(_) => {
            v.summary = "Close the window?".into();
            v.args.clear();
            v.key = Some("voice.confirm.close_window");
        }
        _ => {}
    }
}

/// Whether the phrase is a single word. Chinese and Japanese have no spaces and are not counted.
pub fn one_word(phrase: &str, table: &Table) -> bool {
    !matches!(table.lang(), "zh" | "ja") && phrase.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count() == 1
}

/// A choice of the model the phrase has no word for: "даун айт" is no order to turn the sound down.
pub fn unworded(call: &ToolCall, phrase: &str) -> bool {
    let tool = match call {
        ToolCall::Volume(_) => "volume",
        ToolCall::SystemTheme(_) => "system_theme",
        _ => return false,
    };
    let Some(words) = data().model_needs_word.get(tool) else { return false };
    let lower = phrase.to_lowercase();
    let said: Vec<&str> = lower.split(|c: char| c.is_whitespace() || ".,!;:".contains(c)).filter(|w| !w.is_empty()).collect();
    !words.iter().any(|root| {
        // Scripts without spaces or with letters stuck to the front are searched whole; elsewhere a word begins with it.
        let inside = root.contains(' ') || root.chars().any(|c| ('\u{0600}'..='\u{06ff}').contains(&c) || ('\u{3040}'..='\u{9fff}').contains(&c));
        if inside {
            lower.contains(root.as_str())
        } else {
            said.iter().any(|w| w.starts_with(root.as_str()))
        }
    })
}

/// T67.2: whether what was heard so far is already a whole command of the tables, so the phrase may end after a short
/// pause: no question, a hit that can be done here, and nothing a further word could belong to (a template without a
/// slot, or the full name of a program of this PC).
pub fn ends_early(heard: &str, table: &Table, ctx: &Context) -> bool {
    use super::matcher::Match;
    use super::tools::{validate, RawCall, Resolved};
    if is_question(heard, table) || table.negated(heard, &[]) {
        return false;
    }
    let Match::Hit(intent) = table.matches(heard) else { return false };
    let name = intent.args.get("name").and_then(|n| n.as_str()).map(tokens);
    let Resolved::Ready(v) = validate(&RawCall { tool: intent.tool, args: serde_json::Value::Object(intent.args) }, ctx) else { return false };
    if dangerous(&v.call, ctx) && one_word(heard, table) {
        return false;
    }
    match &v.call {
        ToolCall::OpenApp { name: app, .. } | ToolCall::SwitchApp { name: app, .. } | ToolCall::CloseApp { name: app, .. } => name.is_some_and(|said| said == tokens(app)),
        _ => {
            let bare = table.without_fillers(heard);
            table.is_written(bare.as_deref().unwrap_or(heard))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice::host::table_text;
    use crate::voice::intent_eval::eval_context;
    use crate::voice::pipeline::{step, Effect, Env, Event, Phase, Source, State, CONFIRM_TIMEOUT_MS};
    use crate::voice::tools::{RawCall, VolumeOp};
    use crate::voice::winops::WindowOp;
    use serde_json::{json, Value};

    fn table(lang: &str) -> Table {
        Table::parse(table_text(lang)).unwrap()
    }

    #[test]
    fn a_question_is_known_by_its_mark_or_its_first_word() {
        for (lang, phrase) in [
            ("ru", "Сколько лететь до Луны?"),
            ("ru", "почему так громко"),
            ("ru", "Айсана, где мой файл"),
            ("ru", "сделаешь потише?"),
            ("en", "why is the sky blue"),
            ("en", "What's playing"),
            ("kk", "Аспан неге көк болады?"),
            ("kk", "қалай жасаймын"),
            ("de", "warum ist es so laut"),
            ("es", "por qué no suena"),
            ("fr", "pourquoi le ciel est bleu"),
            ("pt", "o que é isso"),
            ("zh", "为什么天是蓝的"),
            ("ja", "なぜ空は青い"),
            ("hi", "क्यों नहीं चल रहा"),
            ("ar", "لماذا السماء زرقاء"),
        ] {
            assert!(is_question(phrase, &table(lang)), "{lang}: {phrase}");
        }
        for (lang, phrase) in [("ru", "громче"), ("ru", "не закрывай окно"), ("ru", "какао"), ("ru", "Что-то слишком громко"), ("en", "close chrome"), ("en", "show me how"), ("kk", "дыбысты қаттырақ"), ("de", "leiser")] {
            assert!(!is_question(phrase, &table(lang)), "{lang}: {phrase}");
        }
    }

    #[test]
    fn only_a_whole_command_of_the_tables_may_end_a_phrase_early() {
        for (lang, phrase) in [("ru", "громче"), ("ru", "Айсана, громче."), ("en", "open calculator"), ("kk", "дыбысты азайт")] {
            assert!(ends_early(phrase, &table(lang), &eval_context(lang)), "{lang}: {phrase}");
        }
        // A question, the beginning of a command, a free text that may go on, talk.
        for (lang, phrase) in [("ru", "громче?"), ("ru", "сколько времени"), ("ru", "открой"), ("ru", "найди рецепт"), ("ru", "напомни через 5 минут позвонить"), ("ru", "я вчера ходил в кино"), ("en", "open calc"), ("en", "Close.")] {
            assert!(!ends_early(phrase, &table(lang), &eval_context(lang)), "{lang}: {phrase}");
        }
    }

    #[test]
    fn every_language_has_its_question_words() {
        for lang in ["en", "ru", "zh", "hi", "es", "ar", "fr", "pt", "de", "ja", "kk"] {
            assert!(data().question_words.get(lang).is_some_and(|w| w.len() >= 5), "{lang}");
        }
    }

    #[test]
    fn the_model_needs_a_word_for_the_loudness_and_the_theme() {
        let down = ToolCall::Volume(VolumeOp::Down);
        assert!(unworded(&down, "даун айт"));
        assert!(!unworded(&down, "сделай потише"));
        assert!(!unworded(&down, "дыбысты бәсеңдет"));
        let dark = ToolCall::SystemTheme(crate::wintheme::Wanted::Dark);
        assert!(unworded(&dark, "аш панелі көк болады"));
        assert!(!unworded(&dark, "включи тёмную тему"));
    }

    /// The state after a phrase of the PC, with the answer of the model when it is asked.
    fn after(lang: &str, phrase: &str, answer: (&str, Value)) -> (State, Vec<ToolCall>) {
        let (table, ctx) = (table(lang), eval_context(lang));
        let env = Env { table: &table, ctx: &ctx, confirm_ms: CONFIRM_TIMEOUT_MS, dictate: false };
        let mut events = std::collections::VecDeque::from([Event::Start { id: "00112233aabbccdd".into(), source: Source::Pc }, Event::AudioEnd, Event::Transcript(Ok(phrase.into()))]);
        let (mut state, mut calls) = (State::idle(), Vec::new());
        while let Some(event) = events.pop_front() {
            let (next, effects) = step(&state, event, 1_000, &env);
            state = next;
            for effect in effects {
                match effect {
                    Effect::Execute(call) => calls.push(call),
                    Effect::AskLlm(_) | Effect::AskAgain { .. } => events.push_back(Event::LlmAnswer(Some((RawCall { tool: answer.0.into(), args: answer.1.clone() }, None)))),
                    _ => {}
                }
            }
        }
        (state, calls)
    }

    #[test]
    fn closing_asks_and_waits_six_seconds() {
        for (lang, phrase, answer, key) in [
            ("en", "close chrome", ("close_app", json!({ "name": "Google Chrome" })), "voice.confirm.close_heavy"),
            ("ru", "закрой окно", ("window", json!({ "op": "close" })), "voice.confirm.close_window"),
        ] {
            let (state, calls) = after(lang, phrase, answer);
            assert!(calls.is_empty(), "{phrase}: {calls:?}");
            let Phase::Confirming { call, deadline_ms, .. } = &state.phase else { panic!("{phrase}: {state:?}") };
            assert_eq!((call.key, *deadline_ms), (Some(key), 7_000), "{phrase}");
            // Six seconds without an answer: cancelled.
            let (table, ctx) = (table(lang), eval_context(lang));
            let env = Env { table: &table, ctx: &ctx, confirm_ms: CONFIRM_TIMEOUT_MS, dictate: false };
            let (late, effects) = step(&state, Event::Tick { now_ms: 7_000 }, 7_000, &env);
            assert!(!effects.iter().any(|e| matches!(e, Effect::Execute(_))));
            assert_eq!(late.info().reply_key, Some("voice.reply.cancelled"));
        }
    }

    #[test]
    fn a_yes_in_the_language_of_the_command_does_it() {
        for (lang, phrase, answer, yes) in [("en", "close chrome", ("close_app", json!({ "name": "Google Chrome" })), "yes"), ("ru", "закрой окно", ("window", json!({ "op": "close" })), "да")] {
            let (state, _) = after(lang, phrase, answer);
            let (table, ctx) = (table(lang), eval_context(lang));
            let env = Env { table: &table, ctx: &ctx, confirm_ms: CONFIRM_TIMEOUT_MS, dictate: false };
            let (_, effects) = step(&state, Event::Transcript(Ok(yes.into())), 2_000, &env);
            assert!(effects.iter().any(|e| matches!(e, Effect::Execute(ToolCall::CloseApp { .. } | ToolCall::Window(WindowOp::Close)))), "{phrase}: {effects:?}");
        }
    }

    #[test]
    fn one_word_does_nothing_dangerous_not_even_a_question() {
        let (state, calls) = after("en", "Close.", ("close_app", json!({ "name": "Google Chrome" })));
        assert!(calls.is_empty() && !matches!(state.phase, Phase::Confirming { .. }), "{state:?}");
    }

    #[test]
    fn a_question_is_answered_whatever_the_model_chose() {
        let (_, calls) = after("ru", "Сделать громче?", ("volume", json!({ "op": "up" })));
        assert!(matches!(calls.as_slice(), [ToolCall::Ask { .. }]), "{calls:?}");
        let (_, calls) = after("kk", "Аспан неге көк болады?", ("system_theme", json!({ "mode": "dark" })));
        assert!(matches!(calls.as_slice(), [ToolCall::Ask { .. }]), "{calls:?}");
    }
}
