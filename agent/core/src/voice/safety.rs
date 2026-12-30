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
    question_anywhere: Vec<String>,
    not_question: HashMap<String, Vec<String>>,
    requests: HashMap<String, Vec<String>>,
    request_tools: Vec<String>,
    request_words: HashMap<String, Vec<String>>,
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

/// Whether the phrase asks: it has a question mark, or a question word of its language.
pub fn is_question(phrase: &str, table: &Table) -> bool {
    data().question_marks.iter().any(|m| phrase.contains(m.as_str())) || has_question_word(phrase, table)
}

/// What kind of question a phrase is, if any.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asking {
    No,
    /// T67.1c: a polite request, "can you pause?": a safe action it names is done.
    Request,
    /// A question about the world, or one that cannot be told from it: only answered.
    World,
}

pub fn asking(phrase: &str, table: &Table) -> Asking {
    match request_rest(phrase, table) {
        // "Can you tell me why it is so loud" asks about the world.
        // Without a question mark "could you start a video" is an order like any other.
        Some(rest) if !has_question_word(&rest, table) => {
            if is_question(phrase, table) {
                Asking::Request
            } else {
                Asking::No
            }
        }
        Some(_) => Asking::World,
        None if is_question(phrase, table) => Asking::World,
        None => Asking::No,
    }
}

fn anywhere(table: &Table) -> bool {
    data().question_anywhere.iter().any(|l| l == table.lang())
}

/// The words of a polite request without the words that make it one, when the phrase is one. They stand first in most
/// languages, and anywhere (often last) in those of `questionAnywhere`.
pub fn request_rest(phrase: &str, table: &Table) -> Option<String> {
    let lang = table.lang();
    let openers = data().requests.get(lang)?;
    if matches!(lang, "zh" | "ja") {
        let text: String = tokens(phrase).concat();
        let found = openers.iter().filter(|o| text.contains(o.as_str())).max_by_key(|o| o.len())?;
        // The Japanese forms begin with the "te" that belongs to the verb before them.
        let with = if lang == "ja" { "て" } else { "" };
        return Some(text.replacen(found.as_str(), with, 1).trim_end_matches(['吗', '嗎']).to_string());
    }
    let bare = table.without_fillers(phrase);
    for said in bare.as_deref().into_iter().chain([phrase]) {
        let mut said = tokens(said);
        let mut found = false;
        // Hindi puts one half of the request first and the other last: every part that is there goes.
        for opener in openers {
            let o = tokens(opener);
            let at = if anywhere(table) { said.windows(o.len()).position(|w| w == o.as_slice()) } else { said.starts_with(&o).then_some(0) };
            if let Some(at) = at {
                said.drain(at..at + o.len());
                found = true;
                if !anywhere(table) {
                    break;
                }
            }
        }
        if found && !said.is_empty() {
            return Some(said.join(" "));
        }
    }
    None
}

/// Whether a polite request may end in this call: a dangerous one (it waits for its "yes"), or a safe one of
/// `requestTools` that the tables read or that the phrase names in so many words.
pub fn request_allows(call: &ToolCall, phrase: &str, ctx: &Context, from_model: bool) -> bool {
    if dangerous(call, ctx) {
        return true;
    }
    let d = data();
    let (tool, args) = super::intent_eval::raw_of(call);
    if !d.request_tools.iter().any(|t| t == tool) {
        return false;
    }
    if !from_model {
        return true;
    }
    let what = ["op", "mode"].iter().find_map(|k| args.get(*k).and_then(|v| v.as_str()));
    let key = what.map_or(tool.to_string(), |w| format!("{tool}:{w}"));
    let lower = phrase.to_lowercase();
    d.request_words.get(&key).is_some_and(|roots| roots.iter().any(|r| lower.contains(r.as_str())))
}

/// A search on the screen for words that themselves ask is a misheard question, not a search.
pub fn asks_inside(call: &ToolCall, table: &Table) -> bool {
    matches!(call, ToolCall::FindOnScreen { query: Some(q) } if has_question_word(q, table))
}

/// Whether a question word of the language is in the phrase: at its beginning (the name of the assistant and polite words
/// aside), and in the languages of `questionAnywhere` at any place.
fn has_question_word(phrase: &str, table: &Table) -> bool {
    let d = data();
    let Some(words) = d.question_words.get(table.lang()) else { return false };
    let bare = table.without_fillers(phrase);
    let said = tokens(bare.as_deref().unwrap_or(phrase));
    // Chinese and Japanese are written without spaces.
    if matches!(table.lang(), "zh" | "ja") {
        let mut text: String = said.concat();
        for harmless in d.not_question.get(table.lang()).into_iter().flatten() {
            text = text.replace(harmless.as_str(), "");
        }
        return words.iter().any(|w| text.contains(w.as_str()));
    }
    let all = tokens(phrase);
    if anywhere(table) {
        return words.iter().map(|w| tokens(w)).any(|w| !w.is_empty() && all.windows(w.len()).any(|have| have == w.as_slice()));
    }
    // "Что-то слишком громко" begins with no question word: a word with a hyphen is one word.
    let lower = phrase.to_lowercase();
    if lower.split_whitespace().take(2).any(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).contains('-') && all.first().is_some_and(|f| w.starts_with(f.as_str()))) {
        return false;
    }
    words.iter().map(|w| tokens(w)).any(|w| !w.is_empty() && (said.starts_with(&w) || all.starts_with(&w)))
}

/// What a question may end in: the tools that tell something.
pub fn answers(call: &ToolCall) -> bool {
    // T78.1: "how long is left" only tells; the other calls of the timers share the name of the tool and change something.
    if matches!(call, ToolCall::Timers(super::timers::TimerOp::List { .. })) {
        return true;
    }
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

/// T70.14: what one word may do in the follow-up window: steer what is already going on. A word the recognition made
/// of noise must not open a site or a program, or start a search.
pub fn control(call: &ToolCall) -> bool {
    use super::quick::{BrowserOp, EditKey};
    matches!(
        call,
        ToolCall::Media(_)
            | ToolCall::MediaPlay
            | ToolCall::MediaSeek { .. }
            | ToolCall::Volume(_)
            | ToolCall::StopReading
            | ToolCall::ReplyVoice(_)
            | ToolCall::ReplyAction { .. }
            | ToolCall::GuideControl { .. }
            | ToolCall::LyricsFold
            | ToolCall::LyricsWindow { .. }
            | ToolCall::Quick(
                Quick::MediaStop
                    | Quick::Page(_)
                    | Quick::Brightness(_)
                    | Quick::Edit(EditKey::Copy | EditKey::Paste)
                    | Quick::Browser(BrowserOp::Back | BrowserOp::Forward)
            )
    )
}

/// A choice of the model the phrase has no word for: "даун айт" is no order to turn the sound down.
pub fn unworded(call: &ToolCall, phrase: &str) -> bool {
    use super::status::Topic;
    let tool = match call {
        ToolCall::Volume(_) => "volume",
        ToolCall::SystemTheme(_) => "system_theme",
        // T72.10: the load of the processor is no answer to "show the version of Windows": the phrase must name the thing.
        ToolCall::Status { topic: Topic::Cpu } => "status_cpu",
        ToolCall::Status { topic: Topic::Ram } => "status_ram",
        ToolCall::Status { topic: Topic::Disk } => "status_disk",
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
    // T70.12: in English the time or the date asked as the table writes it is whole, also with the "?" the recognition puts: the
    // answer cannot be of harm, and the question would else wait the full silence. In Russian "сколько времени" goes on.
    let asked = heard.trim_end_matches(['?', '.', '!', ' ']);
    let told = |i: &super::matcher::Intent| i.tool == "status" && matches!(i.args.get("topic").and_then(|t| t.as_str()), Some("time" | "date"));
    if table.lang() == "en" && table.is_written_bare(asked) && matches!(table.matches(asked), Match::Hit(i) if told(&i)) {
        return true;
    }
    if table.negated(heard, &[]) || data().question_marks.iter().any(|m| heard.contains(m.as_str())) {
        return false;
    }
    let intent = match table.matches(heard) {
        Match::Hit(intent) => intent,
        // T70.11: the full name of an action or a button, or a phrase that shows the desktop.
        Match::None => {
            let Some(raw) = super::guard::named(heard, ctx, table) else { return false };
            let Resolved::Ready(v) = validate(&raw, ctx) else { return false };
            return !dangerous(&v.call, ctx) && !is_question(heard, table);
        }
        Match::Ambiguous(_) => return false,
    };
    let name = intent.args.get("name").and_then(|n| n.as_str()).map(tokens);
    let Resolved::Ready(v) = validate(&RawCall { tool: intent.tool, args: serde_json::Value::Object(intent.args) }, ctx) else { return false };
    if dangerous(&v.call, ctx) && one_word(heard, table) {
        return false;
    }
    // "Сағат неше" has its question word last and is a whole phrase of the tables that only tells: it ends early too.
    if is_question(heard, table) && !(anywhere(table) && answers(&v.call) && !asks_inside(&v.call, table)) {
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

    /// T70.11: the full name of a button, and the phrase that shows the desktop, are whole commands.
    #[test]
    fn a_button_said_in_full_ends_early() {
        use crate::voice::tools::ActionRef;
        let table = Table::parse(table_text("ru")).unwrap();
        let mut ctx = eval_context("ru");
        ctx.actions.push(ActionRef { id: "show-desktop".into(), name: "Рабочий стол".into() });
        ctx.show_desktop = Some("show-desktop".into());
        for whole in ["покажи рабочий стол", "рабочий стол", "прибавь громкость", "пауза"] {
            assert!(ends_early(whole, &table, &ctx), "{whole}");
        }
        for part in ["покажи рабочий", "прибавь гром", "покажи рабочий стол?"] {
            assert!(!ends_early(part, &table, &ctx), "{part}");
        }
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
        for (lang, phrase) in [("ru", "громче"), ("ru", "Айсана, громче."), ("en", "open calculator"), ("kk", "дыбысты азайт"), ("kk", "сағат неше")] {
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
