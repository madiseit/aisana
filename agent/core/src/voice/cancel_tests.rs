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

fn pc(lang: &str, question: Question) -> (Table, Context) {
    let mut ctx = Context { lang: lang.into(), ui_lang: lang.into(), ..Context::default() };
    ctx.chat_waits = matches!(question, Question::Whom | Question::WhichOne | Question::What);
    ctx.schedule_waits = matches!(question, Question::Half | Question::Schedule);
    ctx.reminder_asks = question == Question::Half;
    (Table::parse(crate::voice::host::table_text(lang)).unwrap(), ctx)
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
            for question in [Question::Whom, Question::Half, Question::Folder] {
                let (table, mut ctx) = pc(lang, question);
                let (_, mut free) = pc(lang, Question::Folder);
                for c in [&mut ctx, &mut free] {
                    (c.guide_running, c.show_recording) = (matches!(running, Running::Guide), matches!(running, Running::Show));
                }
                let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
                let env_free = Env { table: &table, ctx: &free, confirm_ms: 8000, dictate: false };
                for way in WAYS {
                    for word in &words {
                        let before = unasked(way, word, &env_free);
                        if !stops(&before) {
                            continue;
                        }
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