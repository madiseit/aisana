//! T76.9: while a question waits, a phrase that is wholly a word of cancel gives it up, whatever way it comes.
//! The table is "question x way in x word".

use super::*;
use crate::voice::choices::{Offer, Pick};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Question {
    Whom,
    WhichOne,
    What,
    Half,
    Folder,
    Schedule,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Way {
    VoiceNoName,
    VoiceWithName,
    TypedWhileListening,
    TypedAfter,
}

const QUESTIONS: [Question; 6] = [Question::Whom, Question::WhichOne, Question::What, Question::Half, Question::Folder, Question::Schedule];
const WAYS: [Way; 4] = [Way::VoiceNoName, Way::VoiceWithName, Way::TypedWhileListening, Way::TypedAfter];

fn pc(lang: &str, question: Question) -> (std::sync::Arc<Table>, Context) {
    let mut ctx = Context { lang: lang.into(), ui_lang: lang.into(), ..Context::default() };
    ctx.chat_waits = matches!(question, Question::Whom | Question::WhichOne | Question::What);
    ctx.schedule_waits = matches!(question, Question::Half | Question::Schedule);
    ctx.reminder_asks = question == Question::Half;
    // Read once per language: reading a table for every combination made these tests take minutes.
    (crate::voice::matcher::shared_table(lang), ctx)
}

/// The question on show: its answer is done, buttons where the question has them.
fn asked(question: Question, env: &Env) -> State {
    let names = ["Отчёт июнь".to_string(), "Отчёт июль".to_string()];
    let offer = match question {
        Question::WhichOne | Question::Folder => Offer::names("c", &names, None, Pick::Screen(names.to_vec())),
        Question::Half => Some(Offer::half("c")),
        _ => None,
    };
    let news = Event::Announce { id: "c".into(), text: "?".into(), key: ReplyKey::plain("voice.reply.task_which"), offer };
    step(&State::idle(), news, 0, env).0
}

/// The words come the given way; the state after and everything that was to be done.
fn give(question: Question, way: Way, word: &str, env: &Env) -> (State, Vec<Effect>) {
    let shown = asked(question, env);
    let follow = |s: &State| step(s, Event::FollowUp { id: "2".into(), window_ms: 6000 }, 1, env).0;
    let heard = |s: &State| {
        let s = step(s, Event::SpeechStarted, 2, env).0;
        let s = step(&s, Event::AudioEnd, 3, env).0;
        step(&s, Event::Transcript(Ok(word.into())), 4, env)
    };
    let typed = |s: &State| step(s, Event::Typed { id: "7".into(), text: word.into() }, 4, env);
    match way {
        Way::VoiceNoName => heard(&follow(&shown)),
        Way::VoiceWithName => heard(&step(&shown, Event::Start { id: "3".into(), source: Source::Pc }, 1, env).0),
        Way::TypedWhileListening => typed(&follow(&shown)),
        Way::TypedAfter => typed(&step(&follow(&shown), Event::NoSpeech, 2, env).0),
    }
}

fn does_something(effects: &[Effect]) -> bool {
    effects.iter().any(|e| !matches!(e, Effect::StopCapture | Effect::StartCapture | Effect::Transcribe))
}

fn report(cases: usize, failed: Vec<String>) {
    println!("cases: {cases}, failed: {}", failed.len());
    assert!(failed.is_empty(), "{} of {cases} failed:\n{}", failed.len(), failed.iter().take(40).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn t769_a_word_of_cancel_gives_every_question_up_whatever_way_it_comes() {
    const WORDS: [(&str, &[&str]); 2] = [
        ("ru", &["отмена", "Отмена.", "нет", "не надо", "спасибо", "стоп", "отбой", "хватит", "отмена, пожалуйста", "Айсана, не надо"]),
        ("en", &["cancel", "no", "never mind", "stop", "thanks", "cancel please", "Aisana, cancel"]),
    ];
    let (mut cases, mut failed) = (0, Vec::new());
    for (lang, words) in WORDS {
        for question in QUESTIONS {
            let (table, ctx) = pc(lang, question);
            let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
            for way in WAYS {
                for word in words {
                    cases += 1;
                    let (next, effects) = give(question, way, word, &env);
                    if does_something(&effects) || next.phase != Phase::Idle || next.offer.is_some() {
                        failed.push(format!("{question:?} {way:?} {word:?}: {:?} {effects:?}", next.phase));
                    }
                }
            }
        }
    }
    report(cases, failed);
}

#[test]
fn t769_more_than_a_word_of_cancel_is_an_answer() {
    let (mut cases, mut failed) = (0, Vec::new());
    let answers = [(Question::What, "нет, не приду"), (Question::What, "стоп, я передумал ехать"), (Question::Whom, "Стоп-лист"), (Question::Half, "вечером"), (Question::WhichOne, "второй"), (Question::Schedule, "второе")];
    for (question, word) in answers {
        let (table, ctx) = pc("ru", question);
        let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
        for way in WAYS {
            cases += 1;
            let (_, effects) = give(question, way, word, &env);
            if !effects.iter().any(|e| matches!(e, Effect::Execute(_))) {
                failed.push(format!("{question:?} {way:?} {word:?}: {effects:?}"));
            }
        }
    }
    report(cases, failed);
}

#[test]
fn t769_one_word_of_yes_without_the_name_answers_nothing() {
    let (mut cases, mut failed) = (0, Vec::new());
    for (lang, words) in [("ru", ["да", "ага", "конечно"]), ("en", ["yes", "yeah", "sure"])] {
        for question in [Question::Whom, Question::What, Question::Schedule] {
            let (table, ctx) = pc(lang, question);
            let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
            for word in words {
                cases += 1;
                let (_, effects) = give(question, Way::VoiceNoName, word, &env);
                if does_something(&effects) {
                    failed.push(format!("no name {question:?} {word:?}: {effects:?}"));
                }
                // With the name, or typed, it is an answer.
                for (way, said) in [(Way::VoiceWithName, word.to_string()), (Way::TypedWhileListening, word.to_string())] {
                    cases += 1;
                    let (_, effects) = give(question, way, &said, &env);
                    if question != Question::Schedule && !effects.iter().any(|e| matches!(e, Effect::Execute(_))) {
                        failed.push(format!("{way:?} {question:?} {said:?}: {effects:?}"));
                    }
                }
            }
        }
    }
    report(cases, failed);
}

/// The host drops the question on the same rule as the pipeline: not for a phrase that only begins as a "no".
#[test]
fn t769_the_host_hears_of_the_end_only_for_a_whole_word_of_cancel() {
    let (table, ctx) = pc("ru", Question::What);
    let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
    let follow = step(&asked(Question::What, &env), Event::FollowUp { id: "2".into(), window_ms: 6000 }, 1, &env).0;
    let hearing = step(&step(&follow, Event::SpeechStarted, 2, &env).0, Event::AudioEnd, 3, &env).0;
    let ends = |word: &str| says_goodbye(&hearing, &Event::Transcript(Ok(word.into())), &table, &ctx, false);
    for word in ["отмена", "не надо", "стоп"] {
        assert!(ends(word), "{word}");
    }
    for word in ["нет, не приду", "отмени встречу с Асетом", "да"] {
        assert!(!ends(word), "{word}");
    }
    // The language of the windows counts beside the one of the speech.
    assert!(gives_up(&table, "en", "never mind") && gives_up(&table, "kk", "Бас тарту") && !gives_up(&table, "ru", "never mind"));
}
const LANGS: [&str; 11] = ["en", "ru", "zh", "hi", "es", "ar", "fr", "pt", "de", "ja", "kk"];

/// The words of a list of a table, as they are written.
fn listed(lang: &str, key: &str) -> Vec<String> {
    let json: serde_json::Value = serde_json::from_str(crate::voice::host::table_text(lang)).unwrap();
    let list = if key == "stop" { &json["guide_controls"]["stop"] } else { &json[key] };
    list.as_array().map(|l| l.iter().map(|w| w.as_str().unwrap().to_string()).collect()).unwrap_or_default()
}

#[derive(Debug, Clone, Copy)]
enum Running {
    Guide,
    Show,
}

/// The same words with nothing asked: what 0.97.0 does, whatever waits.
fn unasked(way: Way, word: &str, env: &Env) -> Vec<Effect> {
    let news = Event::Announce { id: "c".into(), text: "ok".into(), key: ReplyKey::plain("voice.reply.done"), offer: None };
    let shown = step(&State::idle(), news, 0, env).0;
    let follow = step(&shown, Event::FollowUp { id: "2".into(), window_ms: 6000 }, 1, env).0;
    let heard = |s: &State| {
        let s = step(&step(s, Event::SpeechStarted, 2, env).0, Event::AudioEnd, 3, env).0;
        step(&s, Event::Transcript(Ok(word.into())), 4, env).1
    };
    let typed = |s: &State| step(s, Event::Typed { id: "7".into(), text: word.into() }, 4, env).1;
    match way {
        Way::VoiceNoName => heard(&follow),
        Way::VoiceWithName => heard(&step(&shown, Event::Start { id: "3".into(), source: Source::Pc }, 1, env).0),
        Way::TypedWhileListening => typed(&follow),
        Way::TypedAfter => typed(&step(&follow, Event::NoSpeech, 2, env).0),
    }
}

fn done(effects: &[Effect]) -> Vec<String> {
    effects.iter().filter(|e| matches!(e, Effect::Execute(_))).map(|e| format!("{e:?}")).collect()
}

fn stops(effects: &[Effect]) -> bool {
    done(effects).iter().any(|e| e.contains("GuideControl") || e.contains("Show"))
}

#[test]
fn t7610_stop_stops_what_runs_at_once_also_while_a_question_waits() {
    let (mut cases, mut failed) = (0, Vec::new());
    for lang in LANGS {
        let mut words: Vec<String> = ["stop", "show_cancel", "no", "end_words"].iter().flat_map(|k| listed(lang, k)).collect();
        words.sort();
        words.dedup();
        for running in [Running::Guide, Running::Show] {
            let (table, mut free) = pc(lang, Question::Folder);
            (free.guide_running, free.show_recording) = (matches!(running, Running::Guide), matches!(running, Running::Show));
            let env_free = Env { table: &table, ctx: &free, confirm_ms: 8000, dictate: false };
            for way in WAYS {
                for word in &words {
                    // Only a word of these two exact lists can have stopped anything; the others are not worth running.
                    if table.guide_control(word).is_none() && !table.is_show_cancel(word) {
                        continue;
                    }
                    // With nothing asked the outcome is one for all the questions: found once.
                    let before = unasked(way, word, &env_free);
                    if !stops(&before) {
                        continue;
                    }
                    for question in [Question::Whom, Question::Half, Question::Folder] {
                        let (_, mut ctx) = pc(lang, question);
                        (ctx.guide_running, ctx.show_recording) = (free.guide_running, free.show_recording);
                        let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
                        cases += 1;
                        let (next, effects) = give(question, way, word, &env);
                        if done(&effects) != done(&before) || next.offer.is_some() {
                            failed.push(format!("{lang} {running:?} {question:?} {way:?} {word:?}: {:?}", done(&effects)));
                        }
                    }
                }
            }
        }
    }
    report(cases, failed);
}

#[test]
fn t7610_words_of_agreement_without_the_name_answer_nothing() {
    const WORDS: [(&str, &[&str]); 11] = [
        ("ru", &["да", "да-да", "да, да", "ну да", "ага", "ок", "хорошо", "ладно", "давай", "давай, хорошо"]),
        ("en", &["yes", "yes yes", "ok", "okay", "all right", "fine", "yeah sure"]),
        ("zh", &["好", "好的", "嗯", "可以"]),
        ("hi", &["हाँ", "अच्छा", "ठीक है", "चलो"]),
        ("es", &["sí", "sí sí", "vale", "está bien"]),
        ("ar", &["نعم", "حسنا", "طيب", "تمام"]),
        ("fr", &["oui", "oui oui", "bon", "ça marche"]),
        ("pt", &["sim", "sim sim", "está bem", "beleza"]),
        ("de", &["ja", "ja ja", "gut", "in ordnung"]),
        ("ja", &["はい", "うん", "いいよ", "わかった"]),
        ("kk", &["иә", "жақсы", "мейлі", "иә иә"]),
    ];
    let (mut cases, mut failed) = (0, Vec::new());
    for (lang, words) in WORDS {
        for question in [Question::Whom, Question::What, Question::Schedule] {
            let (table, ctx) = pc(lang, question);
            let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
            for word in words {
                cases += 1;
                let (_, effects) = give(question, Way::VoiceNoName, word, &env);
                if does_something(&effects) {
                    failed.push(format!("no name {lang} {question:?} {word:?}: {effects:?}"));
                }
                if question == Question::Schedule {
                    continue;
                }
                // Typed, or said with the name, it is an answer.
                for (way, said) in [(Way::TypedWhileListening, word.to_string()), (Way::VoiceWithName, word.to_string()), (Way::VoiceNoName, format!("Aisana, {word}"))] {
                    cases += 1;
                    let (_, effects) = give(question, way, &said, &env);
                    if done(&effects).is_empty() {
                        failed.push(format!("{way:?} {lang} {question:?} {said:?}: {effects:?}"));
                    }
                }
            }
        }
    }
    report(cases, failed);
}

/// The note "a question waited" lasts one request: what comes after it means what it usually means.
#[test]
fn t7610_the_note_of_a_question_lasts_one_request() {
    let (table, ctx) = pc("ru", Question::Folder);
    let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
    let typed = |s: &State, text: &str| step(s, Event::Typed { id: "7".into(), text: text.into() }, 4, &env);
    let other = typed(&asked(Question::Folder, &env), "открой диспетчер задач").0;
    let over = step(&other, Event::Executed(Ok("Opened".into())), 5, &env).0;
    assert!(matches!(over.phase, Phase::Done(_)) && over.offer.is_none(), "{over:?}");
    for word in ["стоп", "спасибо", "отмена"] {
        assert_eq!(done(&typed(&over, word).1), done(&typed(&State::idle(), word).1), "{word}");
        assert_eq!(says_goodbye(&over, &Event::Typed { id: "7".into(), text: word.into() }, &table, &ctx, false), false, "{word}");
    }
}

/// «Отмени» alone gives a waiting question up; in a longer phrase, or with nothing asked, it is what it was.
#[test]
fn t7610_otmeni_gives_the_question_up_and_presses_nothing() {
    let (mut cases, mut failed) = (0, Vec::new());
    for question in QUESTIONS {
        let (table, ctx) = pc("ru", question);
        let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
        for way in WAYS {
            for word in ["отмени", "Отмени.", "Айсана, отмени"] {
                cases += 1;
                let (next, effects) = give(question, way, word, &env);
                if does_something(&effects) || next.phase != Phase::Idle || next.offer.is_some() {
                    failed.push(format!("{question:?} {way:?} {word:?}: {effects:?}"));
                }
            }
            cases += 1;
            let (_, effects) = give(question, way, "отмени встречу с Асетом", &env);
            if done(&effects).is_empty() && !effects.iter().any(|e| matches!(e, Effect::AskLlm(_))) {
                failed.push(format!("{question:?} {way:?} longer: {effects:?}"));
            }
        }
    }
    let (table, ctx) = pc("ru", Question::Folder);
    let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
    assert!(!done(&unasked(Way::TypedAfter, "отмени", &env)).is_empty(), "with nothing asked it undoes as before");
    report(cases, failed);
}
/// T77.1: what runs while the words come.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Task {
    Guide,
    Show,
    Nothing,
}

/// T77.1: what the PC does when they come.
#[derive(Debug, Clone, Copy, PartialEq)]
enum When {
    FollowsAnAnswer,
    AQuestionWaits,
    Nothing,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Said {
    NoName,
    WithName,
    Typed,
}

fn say(task: Task, when: When, said: Said, lang: &str, word: &str) -> (State, Vec<Effect>, bool) {
    let (table, mut ctx) = pc(lang, Question::Folder);
    ctx.pick_waits = when == When::AQuestionWaits;
    (ctx.guide_running, ctx.show_recording) = (task == Task::Guide, task == Task::Show);
    let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
    let shown = match when {
        When::AQuestionWaits => asked(Question::Folder, &env),
        When::FollowsAnAnswer => {
            let news = Event::Announce { id: "c".into(), text: "ok".into(), key: ReplyKey::plain("voice.reply.done"), offer: None };
            step(&State::idle(), news, 0, &env).0
        }
        When::Nothing => State::idle(),
    };
    let follow = |s: &State| if when == When::Nothing { s.clone() } else { step(s, Event::FollowUp { id: "2".into(), window_ms: 6000 }, 1, &env).0 };
    let heard = |s: &State, text: &str| {
        let s = step(s, Event::SpeechStarted, 2, &env).0;
        let s = step(&s, Event::AudioEnd, 3, &env).0;
        let event = Event::Transcript(Ok(text.into()));
        let goodbye = says_goodbye(&s, &event, &table, &ctx, false);
        let (next, effects) = step(&s, event, 4, &env);
        (next, effects, goodbye)
    };
    let pressed = |s: &State| step(s, Event::Start { id: "3".into(), source: Source::Pc }, 1, &env).0;
    match said {
        // With nothing on show a phrase with no name comes by the voice key.
        Said::NoName if when == When::Nothing => heard(&pressed(&shown), word),
        Said::NoName => heard(&follow(&shown), word),
        Said::WithName => heard(&pressed(&shown), word),
        Said::Typed => {
            let from = follow(&shown);
            let event = Event::Typed { id: "7".into(), text: word.into() };
            let goodbye = says_goodbye(&from, &event, &table, &ctx, false);
            let (next, effects) = step(&from, event, 4, &env);
            (next, effects, goodbye)
        }
    }
}

const WHENS: [When; 3] = [When::FollowsAnAnswer, When::AQuestionWaits, When::Nothing];
const SAIDS: [Said; 3] = [Said::NoName, Said::WithName, Said::Typed];

fn halted(effects: &[Effect]) -> bool {
    done(effects).iter().any(|e| e.contains("GuideControl { kind: Stop }"))
}

/// Phrases that are a word of stop and nothing but what may stand beside it, in every language.
fn stop_phrases(lang: &str) -> Vec<String> {
    let name = match lang {
        "ru" | "kk" => "Айсана",
        "zh" => "艾萨娜",
        "ja" => "アイサナ",
        "hi" => "आइसाना",
        _ => "Aisana",
    };
    let polite = match lang {
        "ru" => "пожалуйста",
        "en" => "please",
        "zh" => "请",
        "hi" => "कृपया",
        "es" => "por favor",
        "ar" => "من فضلك",
        "fr" => "s il te plaît",
        "pt" => "por favor",
        "de" => "bitte",
        "ja" => "お願いします",
        _ => "өтінемін",
    };
    let end = listed(lang, "end_words").into_iter().next().unwrap();
    listed(lang, "stop").iter().flat_map(|w| [w.clone(), format!("{name}, {w}"), format!("{w}, {polite}"), format!("{w}, {w}"), format!("{w}, {end}")]).collect()
}

#[test]
fn t771_stop_stops_what_runs_however_it_is_said() {
    let (mut cases, mut failed) = (0, Vec::new());
    let own: [(&str, &[&str]); 2] = [
        ("ru", &["стоп", "Стоп.", "Айсана, стоп", "стоп, хватит", "стоп-стоп", "стоп, пожалуйста", "стоп, спасибо", "отмена, стоп", "нет, стоп"]),
        ("en", &["stop", "Aisana, stop", "stop, please", "stop stop", "stop, that's enough", "no, stop"]),
    ];
    let mut all: Vec<(&str, Vec<String>)> = own.iter().map(|(l, w)| (*l, w.iter().map(|w| w.to_string()).collect())).collect();
    all.extend(LANGS.iter().map(|l| (*l, stop_phrases(l))));
    for (lang, words) in &all {
        for when in WHENS {
            for said in SAIDS {
                for word in words {
                    cases += 1;
                    let (next, effects, _) = say(Task::Guide, when, said, lang, word);
                    if !halted(&effects) || next.offer.is_some() {
                        failed.push(format!("{lang} {when:?} {said:?} {word:?}: {:?} {effects:?}", next.phase));
                    }
                }
            }
        }
    }
    report(cases, failed);
}

#[test]
fn t771_more_than_a_stop_is_what_it_was_and_a_recording_is_not_stopped() {
    let other: [(&str, &[&str]); 7] = [
        ("ru", &["стоп-лист", "стоп, открой почту", "останови музыку", "спасибо", "не стоп"]),
        ("en", &["don't stop", "do not stop", "stop and open the mail", "thanks"]),
        ("zh", &["不要停止", "别停止"]),
        ("es", &["no parar", "nunca parar"]),
        ("pt", &["não parar"]),
        ("ar", &["لا توقف"]),
        ("hi", &["मत रोकें"]),
    ];
    let (mut cases, mut failed) = (0, Vec::new());
    for (lang, words) in other {
        for when in WHENS {
            for said in SAIDS {
                for word in words {
                    cases += 1;
                    let (_, effects, _) = say(Task::Guide, when, said, lang, word);
                    if halted(&effects) {
                        failed.push(format!("{lang} {when:?} {said:?} {word:?}: {effects:?}"));
                    }
                }
            }
        }
    }
    // "Stop" does not cancel "show me once"; nothing at all is stopped when nothing runs.
    for (task, words) in [(Task::Show, ["стоп", "Айсана, стоп", "стоп, хватит"]), (Task::Nothing, ["стоп", "Айсана, стоп", "стоп, хватит"])] {
        for when in WHENS {
            for said in SAIDS {
                for word in words {
                    cases += 1;
                    let (_, effects, _) = say(task, when, said, "ru", word);
                    if done(&effects).iter().any(|e| e.contains("GuideControl") || e.contains("Show")) {
                        failed.push(format!("{task:?} {when:?} {said:?} {word:?}: {effects:?}"));
                    }
                }
            }
        }
    }
    report(cases, failed);
}

/// T77.7: the table of the night review. The plain words of stop of every language stop a task however they are said.
#[test]
fn t777_the_other_words_of_stop_in_eleven_languages() {
    let table: [(&str, &[&str]); 11] = [
        ("ru", &["стой", "остановись", "прекрати", "не надо, стоп", "не, стоп", "не надо стоп"]),
        ("en", &["stop", "no need, stop", "no need stop"]),
        ("kk", &["стоп", "тоқта", "тоқтат"]),
        ("de", &["stopp", "stop", "halt", "hör auf"]),
        ("es", &["para", "stop", "alto"]),
        ("pt", &["para", "pare", "stop"]),
        ("fr", &["stop", "arrête"]),
        ("hi", &["रुको", "स्टॉप"]),
        ("ja", &["ストップ", "やめて", "止めて"]),
        ("zh", &["停", "停下", "停止"]),
        ("ar", &["قف", "توقف", "ستوب"]),
    ];
    let (mut cases, mut failed) = (0, Vec::new());
    for (lang, words) in table {
        for when in WHENS {
            for said in SAIDS {
                for word in words {
                    cases += 1;
                    let (next, effects, _) = say(Task::Guide, when, said, lang, word);
                    if !halted(&effects) || next.offer.is_some() {
                        failed.push(format!("{lang} {when:?} {said:?} {word:?}: {:?} {effects:?}", next.phase));
                    }
                }
            }
        }
    }
    // A negation right before the word goes on; with a pause between them it is a stop.
    for (lang, word) in [("ru", "не стоп"), ("ru", "не останавливай"), ("en", "don't stop"), ("de", "nicht stoppen"), ("zh", "不要停"), ("zh", "别停下"), ("es", "no para"), ("fr", "ne pas stop"), ("ar", "لا تقف")] {
        for said in SAIDS {
            cases += 1;
            let (_, effects, _) = say(Task::Guide, When::FollowsAnAnswer, said, lang, word);
            if halted(&effects) {
                failed.push(format!("{lang} {said:?} {word:?}: {effects:?}"));
            }
        }
    }
    // With the name and nothing running "ストップ" is not "スキップ", and nothing of a task is done.
    for task in [Task::Nothing, Task::Guide] {
        for when in WHENS {
            for said in SAIDS {
                cases += 1;
                let (_, effects, _) = say(task, when, said, "ja", "ストップ");
                if track(&effects).is_some() {
                    failed.push(format!("ja {task:?} {when:?} {said:?}: {effects:?}"));
                }
            }
        }
    }
    report(cases, failed);
}

/// T77.7 p. 4: words for the next one that are two words, or of ja and zh, steer past a question as "дальше" does.
#[test]
fn t777_longer_words_for_next_steer_past_a_question() {
    let (mut cases, mut failed) = (0, Vec::new());
    for (lang, word, op) in [("ru", "следующий шаг", "next"), ("en", "next step", "next"), ("en", "go on", "next"), ("de", "nächster schritt", "next"), ("kk", "әрі қарай", "next"), ("ja", "次へ", "next"), ("zh", "下一步", "next"), ("zh", "继续", "next")] {
        for question in [Question::Whom, Question::WhichOne, Question::What, Question::Half, Question::Schedule] {
            let (table, ctx) = pc(lang, question);
            let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
            let had = asked(question, &env).offer.is_some();
            cases += 1;
            let (next, effects) = give(question, Way::VoiceNoName, word, &env);
            if track(&effects) != Some(op) || done(&effects).len() != 1 || next.offer.is_some() != had {
                failed.push(format!("{lang} {question:?} {word:?}: {:?}", done(&effects)));
            }
        }
    }
    report(cases, failed);
}

/// With no task, the words that end a conversation end it as before, and the listening for more stops with no card.
#[test]
fn t771_with_nothing_running_stop_and_thanks_end_the_conversation() {
    let (mut cases, mut failed) = (0, Vec::new());
    for (lang, words) in [("ru", ["стоп", "спасибо", "хватит"]), ("en", ["stop", "thanks", "that's enough"])] {
        for task in [Task::Nothing, Task::Show] {
            for word in words {
                cases += 1;
                let (next, effects, goodbye) = say(task, When::FollowsAnAnswer, Said::NoName, lang, word);
                if next.phase != Phase::Idle || does_something(&effects) || !goodbye {
                    failed.push(format!("{lang} {task:?} {word:?}: {:?} {effects:?} {goodbye}", next.phase));
                }
            }
        }
    }
    // While a task runs, only a stop stops it: "thanks" still just ends the conversation.
    for (lang, word) in [("ru", "спасибо"), ("en", "thanks")] {
        cases += 1;
        let (next, effects, goodbye) = say(Task::Guide, When::FollowsAnAnswer, Said::NoName, lang, word);
        if next.phase != Phase::Idle || does_something(&effects) || !goodbye {
            failed.push(format!("{lang} guide {word:?}: {effects:?} {goodbye}"));
        }
    }
    // A "stop" said while a task runs is a command of the task, not the user's goodbye.
    for (lang, word) in [("ru", "стоп"), ("en", "stop")] {
        cases += 1;
        if say(Task::Guide, When::FollowsAnAnswer, Said::NoName, lang, word).2 {
            failed.push(format!("{lang} {word:?} counted as a goodbye"));
        }
    }
    report(cases, failed);
}
fn track(effects: &[Effect]) -> Option<&'static str> {
    let done = done(effects);
    if done.iter().any(|e| e.contains("Media(Next)")) {
        Some("next")
    } else if done.iter().any(|e| e.contains("Media(Prev)")) {
        Some("prev")
    } else {
        None
    }
}

/// T77.2: while a question of a chat or a schedule waits, "next" and "back" said without the name steer what plays, and
/// the question stays. Every other word answers it as before.
#[test]
fn t772_next_and_back_without_the_name_steer_and_leave_the_question() {
    const TRACKS: [(&str, &str, &str); 9] = [("ru", "дальше", "next"), ("ru", "Далее.", "next"), ("ru", "назад", "prev"), ("ru", "Назад!", "prev"), ("ru", "продолжай", "next"), ("en", "next", "next"), ("en", "back", "prev"), ("en", "previous", "prev"), ("en", "continue", "next")];
    let (mut cases, mut failed) = (0, Vec::new());
    for (lang, word, op) in TRACKS {
        for question in [Question::Whom, Question::WhichOne, Question::What, Question::Half, Question::Schedule] {
            let (table, ctx) = pc(lang, question);
            let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
            let had = asked(question, &env).offer.is_some();
            cases += 1;
            let (next, effects) = give(question, Way::VoiceNoName, word, &env);
            let kept = next.offer.is_some();
            if track(&effects) != Some(op) || done(&effects).len() != 1 || kept != had {
                failed.push(format!("{lang} {question:?} {word:?}: {:?}, buttons {had} -> {kept}", done(&effects)));
            }
        }
    }
    report(cases, failed);
}

#[test]
fn t772_other_words_and_the_other_ways_are_as_before() {
    let (mut cases, mut failed) = (0, Vec::new());
    // Answers stay answers.
    for (lang, question, word) in [("ru", Question::WhichOne, "второй"), ("ru", Question::Half, "вечером"), ("ru", Question::What, "следующая неделя"), ("ru", Question::Schedule, "второе"), ("en", Question::WhichOne, "second"), ("en", Question::Half, "evening")] {
        let (table, ctx) = pc(lang, question);
        let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
        cases += 1;
        let (next, effects) = give(question, Way::VoiceNoName, word, &env);
        if track(&effects).is_some() || done(&effects).is_empty() || next.offer.is_some() {
            failed.push(format!("{lang} {question:?} {word:?}: {effects:?}"));
        }
    }
    // With the name, or typed, the words do what they did in 0.98.0: in Russian they are commands of the player, in
    // English they answer the question.
    for (lang, word, before) in [("ru", "дальше", Some("next")), ("ru", "назад", Some("prev")), ("en", "next", None), ("en", "back", None)] {
        for question in [Question::Whom, Question::What, Question::Schedule] {
            let (table, ctx) = pc(lang, question);
            let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
            for (way, said) in [(Way::VoiceWithName, format!("Aisana, {word}")), (Way::TypedWhileListening, word.to_string()), (Way::TypedAfter, word.to_string())] {
                cases += 1;
                let (_, effects) = give(question, way, &said, &env);
                if track(&effects) != before {
                    failed.push(format!("{way:?} {lang} {question:?} {said:?}: {effects:?}"));
                }
            }
        }
    }
    report(cases, failed);
}

/// T77.2: after the song moved, the same buttons are still there and the next word answers them.
#[test]
fn t772_the_question_is_answered_after_the_track_moved() {
    let (table, ctx) = pc("ru", Question::WhichOne);
    let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
    let (moved, _) = give(Question::WhichOne, Way::VoiceNoName, "дальше", &env);
    let ask = moved.offer.as_ref().map(|o| o.choices.ask.clone()).expect("the buttons stay");
    let over = step(&moved, Event::Executed(Ok("Done".into())), 5, &env).0;
    let follow = step(&over, Event::FollowUp { id: "9".into(), window_ms: 6000 }, 6, &env).0;
    assert_eq!(follow.offer.as_ref().map(|o| o.choices.ask.clone()), Some(ask));
    let s = step(&step(&follow, Event::SpeechStarted, 7, &env).0, Event::AudioEnd, 8, &env).0;
    let (next, effects) = step(&s, Event::Transcript(Ok("второй".into())), 9, &env);
    assert!(!done(&effects).is_empty() && next.offer.is_none(), "{effects:?}");
}

/// T77.1: the request that runs a guide takes no words, so what is typed meanwhile goes to the guide by this rule.
#[test]
fn t771_the_words_that_reach_a_running_guide() {
    let (table, _) = pc("ru", Question::Whom);
    for (said, kind) in [("Айсана, стоп", Some("stop")), ("стой", Some("stop")), ("не надо, стоп", Some("stop")), ("дальше", Some("next")), ("готово", Some("done")), ("не останавливай", None), ("стоп-лист", None), ("открой почту", None)] {
        assert_eq!(guide_word(&table, said), kind, "{said}");
    }
}

/// T77.10 p. 1: a negation right after a word of stop turns it round too; with a pause written between, it stops.
#[test]
fn t7710_do_not_stop_said_the_other_way_round() {
    const ON: [(&str, &str); 7] = [("de", "stopp nicht"), ("de", "halt nicht"), ("fr", "arrête pas"), ("fr", "stop pas"), ("hi", "रुको मत"), ("hi", "स्टॉप मत करो"), ("kk", "тоқтат емес")];
    for (lang, phrase) in ON {
        let table = Table::parse(crate::voice::host::table_text(lang)).unwrap();
        assert!(!table.is_halt(phrase), "{lang} «{phrase}» goes on");
    }
    for (lang, phrase) in [("de", "halt, nicht"), ("fr", "arrête, non"), ("en", "stop never mind"), ("ru", "стоп не надо"), ("de", "stopp"), ("fr", "stop")] {
        let table = Table::parse(crate::voice::host::table_text(lang)).unwrap();
        assert!(table.is_halt(phrase), "{lang} «{phrase}» stops");
    }
}

/// T77.10 p. 2: with nothing running every word of stop of T77.7 is read as 0.98.0 read it (measured on its matcher):
/// these had a rule for the music, the others none. "ストップ" alone had one too, the next track: T77.7 took it away.
#[test]
fn t7710_with_no_task_the_words_of_stop_mean_what_they_did() {
    const WORDS: [(&str, &[&str]); 11] = [
        ("en", &["stop"]),
        ("ru", &["стоп", "стой", "остановись", "прекрати"]),
        ("zh", &["停", "停下", "停止"]),
        ("hi", &["रुको", "स्टॉप", "रोकें"]),
        ("es", &["para", "stop", "alto", "parar"]),
        ("ar", &["قف", "توقف", "ستوب"]),
        ("fr", &["stop", "arrête", "arrêter"]),
        ("pt", &["para", "pare", "stop", "parar"]),
        ("de", &["stop", "stopp", "halt", "hör auf"]),
        ("ja", &["ストップ", "やめて", "止めて", "停止"]),
        ("kk", &["стоп", "тоқта", "тоқтат"]),
    ];
    const MUSIC: [(&str, &str, &str); 7] = [("fr", "arrête", "play_pause"), ("fr", "arrêter", "play_pause"), ("es", "parar", "play_pause"), ("pt", "parar", "play_pause"), ("zh", "停止", "stop"), ("hi", "रोकें", "play_pause"), ("ja", "停止", "play_pause")];
    let mut wrong = Vec::new();
    for (lang, words) in WORDS {
        let table = Table::parse(crate::voice::host::table_text(lang)).unwrap();
        for word in words {
            let mut ops: Vec<String> = table.near_commands(word).iter().map(|(_, i)| format!("{} {}", i.tool, i.args.get("op").and_then(|o| o.as_str()).unwrap_or_default())).collect();
            if let Match::Hit(i) = table.matches(word) {
                ops.push(format!("{} {}", i.tool, i.args.get("op").and_then(|o| o.as_str()).unwrap_or_default()));
            }
            ops.sort();
            ops.dedup();
            // "стоп", "stop" and the like are written commands of their own in some tables: they are as they were.
            let written = table.is_written(word);
            let expected: Vec<String> = MUSIC.iter().filter(|(l, w, _)| *l == lang && w == word).map(|(_, _, op)| format!("media {op}")).collect();
            if !written && ops != expected {
                wrong.push(format!("{lang} «{word}»: {ops:?}, was {expected:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The same through the whole way of a phrase: the music is paused by the rules, without the model.
#[test]
fn t7710_the_music_pauses_without_the_model() {
    let mut wrong = Vec::new();
    for (lang, word) in [("fr", "arrête"), ("fr", "arrête, ouvre le courrier"), ("es", "parar"), ("pt", "parar"), ("zh", "停止")] {
        let (table, ctx) = pc(lang, Question::Folder);
        let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
        for way in [Way::VoiceWithName, Way::TypedAfter] {
            let effects = unasked(way, word, &env);
            if !done(&effects).iter().any(|e| e.contains("Media")) {
                wrong.push(format!("{lang} {way:?} «{word}»: {effects:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
