//! T76.6: the buttons of a question in the pipeline: what they are, what one does, and when they are gone.

use super::*;
use crate::voice::tools::AppRef;

fn pc() -> (Table, Context) {
    let program = |n: &str| AppRef { name: n.to_string(), program: format!(r"C:\p\{n}.exe") };
    let ctx = Context { lang: "ru".into(), apps: ["Google Chrome", "Chrome Remote Desktop", "Telegram"].map(program).to_vec(), ..Context::default() };
    (Table::parse(crate::voice::host::table_text("ru")).unwrap(), ctx)
}

fn typed(env: &Env, say: &str) -> (State, Vec<Effect>) {
    step(&State::idle(), Event::Typed { id: "1".into(), text: say.into() }, 0, env)
}

fn choose(state: &State, ask: &str, index: usize, env: &Env) -> (State, Vec<Effect>) {
    step(state, Event::Choose { id: "9".into(), ask: ask.into(), index, said: "выбрано".into() }, 0, env)
}

/// "Morning or evening?" after "напомни завтра в 6 позвонить".
fn half(env: &Env) -> State {
    let asked = typed(env, "напомни завтра в 6 позвонить").0;
    step(&asked, Event::Executed(Ok(Tell::say("sched.say_half", &[("hour", "6")]).encode())), 1, env).0
}

fn ask_of(state: &State) -> String {
    state.offer.as_ref().expect("a question with buttons").choices.ask.clone()
}

#[test]
fn t791_a_translation_without_smart_answers_offers_to_download_them() {
    let (table, ctx) = pc();
    let ctx = Context { smart_left: 2_600_000_000, ..ctx };
    let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
    let (asked, effects) = typed(&env, "переведи выделенный текст");
    assert!(matches!(effects.iter().find(|e| matches!(e, Effect::Execute(_))), Some(Effect::Execute(ToolCall::TextTransform { lang: None, .. }))), "{effects:?}");
    let (answered, _) = step(&asked, Event::Executed(Err(msg::TRANSLATE_SMART.into())), 1, &env);
    assert_eq!((answered.info().state, answered.info().reply_key), ("done", Some(key::TRANSLATE_SMART)));
    let choices = answered.info().choices.expect("two buttons");
    assert_eq!(choices.items.iter().map(|i| i.key.unwrap()).collect::<Vec<_>>(), ["voice.download_plain", "m68.offer_later"]);
    // The button says how much it fetches, and a press begins it at once.
    assert_eq!(choices.items[0].note.as_deref(), Some("2600000000"));
    assert_eq!(choose(&answered, &choices.ask, 0, &env).1, vec![Effect::DownloadSmart, Effect::OpenSettings("voice")]);
    let (later, effects) = choose(&answered, &choices.ask, 1, &env);
    assert_eq!((later.info().state, effects), ("idle", Vec::new()));
}

#[test]
fn t791_the_language_of_the_text_itself_asks_into_which_one() {
    let (table, ctx) = pc();
    let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
    let (asked, _) = typed(&env, "переведи выделенный текст");
    let why = format!("{}|en,kk,es", msg::TRANSLATE_WHICH);
    let (answered, _) = step(&asked, Event::Executed(Err(why)), 1, &env);
    assert_eq!((answered.info().state, answered.info().reply_key), ("done", Some(key::TRANSLATE_WHICH)));
    let choices = answered.info().choices.expect("three buttons");
    assert_eq!(choices.items.iter().map(|i| i.text.as_deref().unwrap()).collect::<Vec<_>>(), ["English", "Қазақша", "Español"]);
    let translating = |effects: &[Effect], code: &str| matches!(effects.iter().find(|e| matches!(e, Effect::Execute(_))), Some(Effect::Execute(ToolCall::TextTransform { lang: Some(l), text: None, .. })) if l == code);
    let (_, effects) = choose(&answered, &choices.ask, 1, &env);
    assert!(translating(&effects, "kk"), "{effects:?}");
    // The word does what the button does.
    let (_, effects) = step(&answered, Event::Typed { id: "2".into(), text: "на английский".into() }, 2, &env);
    assert!(translating(&effects, "en"), "{effects:?}");
}

#[test]
fn t766_which_program_has_buttons_and_one_opens_the_very_one() {
    let (table, ctx) = pc();
    let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
    let (asked, effects) = typed(&env, "открой хром");
    assert!(effects.is_empty(), "{effects:?}");
    let choices = asked.info().choices.expect("buttons");
    let names: Vec<_> = choices.items.iter().map(|i| i.text.clone().unwrap()).collect();
    assert_eq!(names, ["Google Chrome", "Chrome Remote Desktop"]);
    // The window of the PC gets them, the phone does not.
    assert_eq!(crate::voice::host::pill_payload(&asked.info(), &[], 0.0)["choices"]["items"][1]["text"], "Chrome Remote Desktop");
    assert!(serde_json::to_value(asked.info()).unwrap().get("choices").is_none());
    // A foreign number and one out of the list do nothing.
    for (ask, index) in [("0000000000000000", 0), (choices.ask.as_str(), 2)] {
        assert_eq!(choose(&asked, ask, index, &env), (asked.clone(), Vec::new()), "{ask} {index}");
    }
    let (opening, effects) = choose(&asked, &choices.ask, 1, &env);
    assert!(matches!(effects.as_slice(), [Effect::Execute(ToolCall::OpenApp { name, .. })] if name == "Chrome Remote Desktop"), "{effects:?}");
    assert_eq!((opening.id.as_deref(), opening.offer.is_none()), (Some("9"), true));
    // A used number does nothing, also when the request is over.
    let (done, _) = step(&opening, Event::Executed(Ok("Opened".into())), 1, &env);
    assert!(choose(&done, &choices.ask, 0, &env).1.is_empty());
}

#[test]
fn t766_morning_or_evening_has_buttons_and_the_voice_answers_as_before() {
    let (table, mut ctx) = pc();
    let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
    let asked = half(&env);
    let keys: Vec<_> = asked.info().choices.expect("buttons").items.iter().map(|i| i.key.unwrap()).collect();
    assert_eq!(keys, ["sched.half_morning", "sched.half_evening"]);
    // They stay while the continuation is waited for, and a press ends the listening.
    let waiting = step(&asked, Event::FollowUp { id: "2".into(), window_ms: 6000 }, 2, &env).0;
    assert!(waiting.info().choices.is_some());
    let answered = |effects: &[Effect], words: &str| effects.iter().any(|e| matches!(e, Effect::Execute(ToolCall::Schedules(Talk::Answer(a))) if a == words));
    let (next, effects) = choose(&waiting, &ask_of(&waiting), 1, &env);
    assert!(effects.first() == Some(&Effect::StopCapture) && answered(&effects, "вечером"), "{effects:?}");
    assert!(next.offer.is_none());
    // A press ends the listening also when a sound was taken for speech; while a phrase is read it does nothing.
    let speaking = step(&waiting, Event::SpeechStarted, 3, &env).0;
    assert!(!choose(&speaking, &ask_of(&waiting), 0, &env).1.is_empty());
    let hearing = step(&speaking, Event::AudioEnd, 4, &env).0;
    assert!(choose(&hearing, &ask_of(&waiting), 0, &env).1.is_empty());
    // The spoken answer goes as before, and the buttons go with it.
    (ctx.schedule_waits, ctx.reminder_asks) = (true, true);
    let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
    let (said, effects) = step(&hearing, Event::Transcript(Ok("давай вечером".into())), 5, &env);
    assert!(answered(&effects, "давай вечером"), "{effects:?}");
    assert!(said.offer.is_none());
}

/// The name of the assistant is not needed for the answer, one word as it is; without a question one word stays nothing.
#[test]
fn t763_a_one_word_answer_in_the_listening_after_the_question_is_heard() {
    let (table, ctx) = pc();
    let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
    let waiting = step(&half(&env), Event::FollowUp { id: "2".into(), window_ms: 6000 }, 2, &env).0;
    let hearing = step(&step(&waiting, Event::SpeechStarted, 3, &env).0, Event::AudioEnd, 4, &env).0;
    let heard = |ctx: &Context, word: &str| step(&hearing, Event::Transcript(Ok(word.into())), 5, &Env { table: &table, ctx, confirm_ms: 8000, dictate: false }).1;
    assert!(heard(&ctx, "вечером").is_empty(), "nothing is asked: one word is noise");
    let mut asked = ctx.clone();
    (asked.schedule_waits, asked.reminder_asks) = (true, true);
    assert!(matches!(heard(&asked, "вечером").as_slice(), [Effect::Execute(ToolCall::Schedules(Talk::Answer(a)))] if a == "вечером"));
    let chat = Context { chat_waits: true, ..ctx.clone() };
    assert!(matches!(heard(&chat, "второй").as_slice(), [Effect::Execute(ToolCall::ScreenTask { goal: Some(g), .. })] if g == "второй"));
}

/// T76.8: typed words end the listening for a continuation: the answer to the question, or a new request.
#[test]
fn t768_typed_words_are_taken_while_a_continuation_is_waited_for() {
    let (table, mut ctx) = pc();
    (ctx.schedule_waits, ctx.reminder_asks) = (true, true);
    let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
    let waiting = step(&half(&env), Event::FollowUp { id: "2".into(), window_ms: 6000 }, 2, &env).0;
    let speaking = step(&waiting, Event::SpeechStarted, 3, &env).0;
    let typed = |state: &State, text: &str| step(state, Event::Typed { id: "7".into(), text: text.into() }, 4, &env);
    for state in [&waiting, &speaking] {
        assert!(takes_typed(state));
        let (next, effects) = typed(state, "вечером");
        assert!(matches!(effects.as_slice(), [Effect::StopCapture, Effect::Execute(ToolCall::Schedules(Talk::Answer(a)))] if a == "вечером"), "{effects:?}");
        assert_eq!((next.id.as_deref(), next.follow.is_none(), next.offer.is_none()), (Some("7"), true, true));
    }
    // Words that are no answer are a request of their own.
    let env_free = Env { table: &table, ctx: &pc().1, confirm_ms: 8000, dictate: false };
    let (_, effects) = step(&waiting, Event::Typed { id: "7".into(), text: "открой Telegram".into() }, 4, &env_free);
    assert!(effects.iter().any(|e| matches!(e, Effect::Execute(ToolCall::OpenApp { name, .. }) if name == "Telegram")), "{effects:?}");
    // Busy stays while a phrase is recorded by the key, recognised, read by the model or done.
    let by_key = step(&State::idle(), Event::Start { id: "3".into(), source: Source::Pc }, 0, &env).0;
    let recognising = step(&speaking, Event::AudioEnd, 5, &env).0;
    let executing = typed(&waiting, "вечером").0;
    let thinking = State { phase: Phase::Thinking, ..executing.clone() };
    for state in [&by_key, &recognising, &thinking, &executing] {
        assert!(!takes_typed(state), "{:?}", state.phase);
        assert_eq!(typed(state, "вечером"), (state.clone(), Vec::new()), "{:?}", state.phase);
    }
}

#[test]
fn t766_the_buttons_go_with_the_question() {
    let (table, ctx) = pc();
    let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
    let asked = half(&env);
    let ask = ask_of(&asked);
    let gone = |event: Event| step(&asked, event, 5, &env).0.offer.is_none();
    assert!(gone(Event::Typed { id: "3".into(), text: "открой Telegram".into() }), "another request, typed");
    assert!(gone(Event::Start { id: "3".into(), source: Source::Pc }), "another request, spoken");
    assert!(gone(Event::Cancel), "given up");
    assert!(gone(Event::OfferOver { ask: ask.clone() }), "its time is over");
    assert!(!gone(Event::OfferOver { ask: "another".into() }));
    // Silence after the question: the island goes, the card keeps them for as long as the question stands.
    let waiting = step(&asked, Event::FollowUp { id: "2".into(), window_ms: 6000 }, 2, &env).0;
    let quiet = step(&waiting, Event::NoSpeech, 3, &env).0;
    assert_eq!((quiet.info().state, quiet.info().choices.is_none(), ask_of(&quiet)), ("idle", true, ask.clone()));
    assert!(!choose(&quiet, &ask, 0, &env).1.is_empty());
    // A question of a task in the background brings its own.
    let offer = Offer::names("t", &["А".to_string(), "Б".to_string()], None, Pick::Screen(vec!["А".into(), "Б".into()])).unwrap();
    let news = Event::Announce { id: "t".into(), text: "?".into(), key: ReplyKey::plain("voice.reply.task_which"), offer: Some(offer.clone()) };
    let told = step(&State::idle(), news, 4, &env).0;
    assert_eq!(told.info().choices, Some(offer.choices.clone()));
    let (_, effects) = choose(&told, &offer.choices.ask, 1, &env);
    assert!(matches!(effects.as_slice(), [Effect::Execute(ToolCall::ScreenTask { goal: Some(g), .. })] if g == "Б"), "{effects:?}");
}

/// T76.7: Esc or "cancel" in the listening after the question is the user's own end of it, which the host hears as
/// `dismissed` and drops the question; the words that give a typed question up are the same.
#[test]
fn t767_esc_and_cancel_end_the_question_with_its_buttons() {
    let (table, ctx) = pc();
    let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
    let waiting = step(&half(&env), Event::FollowUp { id: "2".into(), window_ms: 6000 }, 2, &env).0;
    assert!(says_goodbye(&waiting, &Event::Cancel, &table, &ctx, false));
    let (over, _) = step(&waiting, Event::Cancel, 3, &env);
    assert!(over.phase == Phase::Idle && over.offer.is_none());
    for word in ["отмена", "нет", "спасибо"] {
        assert!(gives_up(&table, "ru", word), "{word}");
    }
    for word in ["вечером", "да", "открой хром"] {
        assert!(!gives_up(&table, "ru", word), "{word}");
    }
}
/// T78.1: "cancel the timer" with two running asks which one; a button, a number or a name answers.
#[test]
fn t781_which_timer_has_buttons_and_the_voice_answers_too() {
    use crate::voice::timers::{Running, TimerOp};
    let (table, mut ctx) = pc();
    let timer = |id: &str, label: &str, ends_at: u64| Running { id: id.into(), label: Some(label.into()), total_sec: 300, ends_at };
    ctx.timers = vec![timer("a", "чай", 1_000), timer("b", "паста", 2_000)];
    let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
    let cancels = |effects: &[Effect], wanted: &str| matches!(effects, [Effect::Execute(ToolCall::Timers(TimerOp::Cancel { id: Some(id), .. }))] if id == wanted);
    let (asked, effects) = typed(&env, "отмени таймер");
    assert!(effects.is_empty(), "{effects:?}");
    let ask = ask_of(&asked);
    assert!(choose(&asked, &ask, 2, &env).1.is_empty(), "out of the list");
    let effects = choose(&asked, &ask, 1, &env).1;
    assert!(cancels(&effects, "b"), "{effects:?}");
    for (answer, id) in [("второй", "b"), ("чай", "a"), ("пасты", "b")] {
        let effects = step(&asked, Event::Typed { id: "2".into(), text: answer.into() }, 1, &env).1;
        assert!(cancels(&effects, id), "{answer}: {effects:?}");
    }
    // The same said in the listening after the question, one word without the name too.
    let waiting = step(&asked, Event::FollowUp { id: "3".into(), window_ms: 6000 }, 2, &env).0;
    let hearing = step(&step(&waiting, Event::SpeechStarted, 3, &env).0, Event::AudioEnd, 4, &env).0;
    let effects = step(&hearing, Event::Transcript(Ok("второй".into())), 5, &env).1;
    assert!(cancels(&effects, "b"), "{effects:?}");
    // Another request drops the question and is what it was.
    let effects = step(&asked, Event::Typed { id: "4".into(), text: "открой телеграм".into() }, 1, &env).1;
    assert!(matches!(effects.as_slice(), [Effect::Execute(ToolCall::OpenApp { .. })]), "{effects:?}");
    // Its name leaves nothing to ask.
    let effects = typed(&env, "отмени таймер пасты").1;
    assert!(cancels(&effects, "b"), "{effects:?}");
}

/// T78.2: the four "which one?" of the schedules have buttons; a button answers with the name, as the voice does.
#[test]
fn t782_the_questions_of_the_schedules_have_buttons() {
    let (table, ctx) = pc();
    let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
    let asked_with = |key: &str, names: &[&str]| {
        let names: Vec<String> = names.iter().map(|n| n.to_string()).collect();
        let tell = Tell::say(key, &[("options", &names.join(" / "))]).with_options(&names);
        step(&typed(&env, "напомни завтра в 6 позвонить").0, Event::Executed(Ok(tell.encode())), 1, &env).0
    };
    for key in ["sched.say_which", "sched.say_which_mail", "sched.say_which_device", "sched.say_which_off"] {
        let asked = asked_with(key, &["Outlook", "Outlook (classic)"]);
        let choices = asked.info().choices.expect(key);
        let shown: Vec<_> = choices.items.iter().map(|i| i.text.clone().unwrap()).collect();
        assert_eq!(shown, ["Outlook", "Outlook (classic)"], "{key}");
        // An old number and one out of the list do nothing.
        for (ask, index) in [("0000000000000000", 0), (choices.ask.as_str(), 2)] {
            assert_eq!(choose(&asked, ask, index, &env), (asked.clone(), Vec::new()), "{key} {ask} {index}");
        }
        let (next, effects) = choose(&asked, &choices.ask, 0, &env);
        assert!(matches!(effects.as_slice(), [Effect::Execute(ToolCall::Schedules(Talk::Button(a)))] if a == "Outlook"), "{key}: {effects:?}");
        assert!(next.offer.is_none(), "{key}");
        // One name, two alike, or too many to show: the words only.
        for names in [&["Outlook"][..], &["Outlook", "outlook"], &["1", "2", "3", "4", "5", "6"]] {
            assert!(asked_with(key, names).offer.is_none(), "{key} {names:?}");
        }
    }
}

/// T78.4: "cancel" on the card of a question takes its buttons; how another task ended stays on the island.
#[test]
fn t784_giving_up_a_question_leaves_another_result() {
    let (table, ctx) = pc();
    let env = Env { table: &table, ctx: &ctx, confirm_ms: 8000, dictate: false };
    let asked = typed(&env, "открой хром").0;
    assert!(asked.offer.is_some());
    // Alone on the island the question goes away with its view.
    let gone = step(&asked, Event::GiveUp, 1, &env).0;
    assert_eq!((&gone.phase, gone.offer.is_none()), (&Phase::Idle, true));
    let news = Event::Announce { id: "b".into(), text: "Готово: отчёт".into(), key: ReplyKey::plain("voice.reply.task_done"), offer: None };
    let shown = step(&asked, news, 1, &env).0;
    assert!(shown.offer.is_some() && shown.id.as_deref() == Some("b"));
    let after = step(&shown, Event::GiveUp, 2, &env).0;
    assert_eq!((after.id.as_deref(), &after.phase, after.offer.is_none()), (Some("b"), &shown.phase, true));
}
