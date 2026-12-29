//! T73.16: chats on a made-up messenger, with a scripted model. Another chat is never written in, and nothing is sent
//! without the "yes".

use std::time::Duration;

use super::*;
use crate::voice::chats::{self, parse, pick, App, Pick, Row};

fn messenger(m: Messenger) -> (ScreenRun, Arc<World>, tempfile::TempDir) {
    let world = Arc::new(World { messenger: Some(m), ..World::default() });
    *world.process.lock().unwrap() = "whatsapp.root.exe".into();
    let dir = tempfile::tempdir().unwrap();
    let run = ScreenRun::new(world.clone(), Highlighter::new(Arc::new(Recorder::default())), Guides::new(dir.path()), Arc::new(NoGuideSink), vec![])
        .with_timing(Duration::from_millis(1), Duration::from_millis(1));
    (run, world, dir)
}

pub(super) fn listed(names: &[&'static str]) -> Messenger {
    Messenger { listed: names.to_vec(), found: names.to_vec(), ..Messenger::default() }
}

pub(super) fn read(to: &str, text: &str) -> String {
    format!(r#"{{"to":"{to}","text":"{text}"}}"#)
}

async fn say(run: &ScreenRun, phrase: &str, answers: &[&str]) -> Outcome {
    go(run, phrase, &model(answers), &["WhatsApp"]).await
}

fn key_of(out: &Outcome) -> (&'static str, String) {
    match out {
        Outcome::Chat { key, name } => (*key, name.clone()),
        other => panic!("{other:?}"),
    }
}

pub(super) const SEND: &str = "открой ватсап, найди чат с Асетом, напиши ему буду в пять и отправь";

/// Answers "yes" to the question that waits and runs the task on.
async fn yes(run: &ScreenRun, ask: &Ask) -> Outcome {
    let Some(Pending::Task(data)) = run.take_slot(ask.slot) else { panic!("no task is waiting") };
    assert!(run.claim_task());
    run.run_task(data, &[], &model(&[])).await
}

fn sent(w: &World) -> usize {
    log(w).iter().filter(|l| *l == "key enter").count()
}

#[tokio::test]
async fn t7316_a_message_is_written_and_sent_only_after_the_yes() {
    let (run, w, _d) = messenger(listed(&["Мама", "Асет"]));
    let Outcome::Confirm(ask) = say(&run, SEND, &[&read("Асет", "буду в пять")]).await else { panic!("not asked") };
    assert_eq!((ask.kind, ask.what.as_str(), ask.place.as_str(), ask.press_only), ("send", "буду в пять", "Асет · WhatsApp", false));
    assert_eq!(log(&w), ["key ctrl+a", "type Асет", "chat Асет", "type буду в пять"]);
    assert_eq!(key_of(&yes(&run, &ask).await).0, "voice.reply.chat_sent");
    assert_eq!(sent(&w), 1);
}

#[tokio::test]
async fn t7316_another_chat_or_another_text_after_the_question_is_not_sent() {
    for changed in ["chat", "text"] {
        let (run, w, _d) = messenger(listed(&["Асет"]));
        let Outcome::Confirm(ask) = say(&run, SEND, &[&read("Асет", "буду в пять")]).await else { panic!("not asked") };
        let m = w.messenger.as_ref().unwrap();
        match changed {
            "chat" => *m.open.lock().unwrap() = Some("Мама".into()),
            _ => *m.draft.lock().unwrap() = "другое".into(),
        }
        assert_eq!(key_of(&yes(&run, &ask).await).0, "voice.reply.chat_changed", "{changed}");
        assert_eq!(sent(&w), 0);
    }
}

/// T75.6: after the "yes" the chat cannot be read: nothing is sent, and that is what is said (not that it changed).
#[tokio::test]
async fn t756_a_chat_that_cannot_be_read_after_the_yes_is_not_sent() {
    let (run, w, _d) = messenger(listed(&["Асет"]));
    let Outcome::Confirm(ask) = say(&run, SEND, &[&read("Асет", "буду в пять")]).await else { panic!("not asked") };
    *w.messenger.as_ref().unwrap().open.lock().unwrap() = None;
    assert_eq!(key_of(&yes(&run, &ask).await).0, "voice.reply.chat_unread_not_sent");
    assert_eq!(sent(&w), 0);
}

/// T75.8 p.7: Enter is pressed once. A field that empties a little later is "sent"; one that stays full is "not sure it
/// went", not "did not work".
#[tokio::test]
async fn t758_a_field_that_stays_full_is_not_sure_and_nothing_is_pressed_twice() {
    for (keeps, key) in [(Keeps::Readings(5), "voice.reply.chat_sent"), (Keeps::Forever, "voice.reply.chat_maybe_sent")] {
        let (run, w, _d) = messenger(Messenger { keeps, ..listed(&["Асет"]) });
        let run = run.with_chat_waits(Duration::from_millis(400), Duration::from_secs(5));
        let Outcome::Confirm(ask) = say(&run, SEND, &[&read("Асет", "буду в пять")]).await else { panic!("not asked") };
        assert_eq!(key_of(&yes(&run, &ask).await).0, key);
        assert_eq!(sent(&w), 1, "{key}");
    }
}

/// T75.8 p.7: the field is watched for `sent_wait` more after the first look. A window that takes most of that time for
/// one reading, and shows the old text at the first one, is still seen to have sent.
#[tokio::test]
async fn t758_a_slow_window_is_looked_at_again_after_the_first_look() {
    let slow = Messenger { keeps: Keeps::Readings(2), takes: Duration::from_millis(300), ..listed(&["Асет"]) };
    let (run, w, _d) = messenger(slow);
    let run = run.with_chat_waits(Duration::from_millis(500), Duration::from_secs(10));
    let Outcome::Confirm(ask) = say(&run, SEND, &[&read("Асет", "буду в пять")]).await else { panic!("not asked") };
    assert_eq!(key_of(&yes(&run, &ask).await).0, "voice.reply.chat_sent");
    assert_eq!(sent(&w), 1);
}

/// T75.8 p.8: a chat window that does not answer is waited for no longer than the limit, and that is not "no such chat";
/// Esc ends the wait at once, in the middle of a reading.
#[tokio::test]
async fn t758_a_window_that_does_not_answer_is_left_in_time_and_on_esc() {
    let slow = || Messenger { hangs: true, ..listed(&["Асет"]) };
    let (run, w, _d) = messenger(slow());
    let run = run.with_chat_waits(Duration::from_millis(50), Duration::from_millis(200));
    let started = std::time::Instant::now();
    assert_eq!(key_of(&say(&run, SEND, &[&read("Асет", "буду в пять")]).await).0, "voice.reply.chat_failed");
    assert!(started.elapsed() < Duration::from_secs(3), "{:?}", started.elapsed());
    assert_eq!(sent(&w), 0);
    let (run, w, _d) = messenger(slow());
    let esc = w.clone();
    let pressed = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(100));
        *esc.esc.lock().unwrap() = true;
    });
    let started = std::time::Instant::now();
    assert_eq!(say(&run, SEND, &[&read("Асет", "буду в пять")]).await, Outcome::Stopped);
    assert!(started.elapsed() < Duration::from_secs(3), "{:?}", started.elapsed());
    pressed.join().unwrap();
    assert!(log(&w).iter().all(|l| !l.starts_with("chat ") && !l.starts_with("type буду")), "{:?}", log(&w));
}

/// T73.19: the text was seen in the field, then the field or the chat changed before the mark of the question was read:
/// there is no question with another text than the one an Enter would send, and nothing is sent.
#[tokio::test]
async fn t7319_a_draft_that_changes_between_the_check_and_the_mark_is_not_asked_about() {
    for (to, draft) in [("Асет", "другое"), ("Мама", "буду в пять")] {
        let (run, w, _d) = messenger(listed(&["Асет"]));
        *w.messenger.as_ref().unwrap().changes.lock().unwrap() = Some((to, draft));
        let out = say(&run, SEND, &[&read("Асет", "буду в пять")]).await;
        assert_eq!(key_of(&out).0, "voice.reply.chat_changed", "{to} {draft}");
        assert_eq!(sent(&w), 0);
    }
}

/// T73.19: the same for a step of the screen helper: its question would show the text it typed, the field shows none.
#[tokio::test]
async fn t7319_a_question_never_shows_a_text_the_field_does_not_hold() {
    let world = Arc::new(World::default());
    *world.process.lock().unwrap() = "telegram.exe".into();
    *world.names.lock().unwrap() = vec!["Message"];
    *world.chat.lock().unwrap() = Some(("Aset", ""));
    {
        let mut f = world.focused.lock().unwrap();
        (f.name, f.editable) = ("Message".into(), true);
    }
    let dir = tempfile::tempdir().unwrap();
    let run = ScreenRun::new(world.clone(), Highlighter::new(Arc::new(Recorder::default())), Guides::new(dir.path()), Arc::new(NoGuideSink), vec![])
        .with_timing(Duration::from_millis(1), Duration::from_millis(1));
    let out = go(&run, "type a note and finish", &model(&[&type_("hello"), ENTER, DONE]), &[]).await;
    assert_eq!(key_of(&out).0, "voice.reply.chat_changed");
    assert_eq!(sent(&world), 0);
}

#[tokio::test]
async fn t7316_only_one_chat_of_this_very_name_is_opened() {
    // The list, what the search finds, and what is asked or said.
    for (listed, found, key, names) in [
        (vec!["Асет", "Асет"], vec![], "voice.reply.chat_which", "Асет, Асет"),
        (vec!["Мама"], vec!["Асет Нурланов", "Асетова Дана"], "voice.reply.chat_which", "Асет Нурланов, Асетова Дана"),
        (vec!["Асель"], vec!["Мама"], "voice.reply.chat_none", "Асет"),
    ] {
        let (run, w, _d) = messenger(Messenger { listed, found, ..Messenger::default() });
        let out = say(&run, SEND, &[&read("Асет", "буду в пять")]).await;
        assert_eq!(key_of(&out), (key, names.to_string()));
        assert!(log(&w).iter().all(|l| !l.starts_with("chat ") && !l.starts_with("type буду")), "{:?}", log(&w));
    }
}

#[tokio::test]
async fn t7316_the_answer_to_to_whom_goes_on_with_the_same_request() {
    let (run, w, _d) = messenger(Messenger { listed: vec!["Асет Нурланов", "Асет Ким"], found: vec!["Асет Нурланов", "Асет Ким"], ..Messenger::default() });
    let out = say(&run, SEND, &[&read("Асет", "буду в пять")]).await;
    assert_eq!(key_of(&out).0, "voice.reply.chat_which");
    assert!(run.chat_waits());
    // No model and no name of the assistant: the second of the offered names.
    let Outcome::Confirm(ask) = say(&run, "второй", &[]).await else { panic!("not asked") };
    assert_eq!(ask.place, "Асет Ким · WhatsApp");
    assert_eq!(sent(&w), 0);
    assert!(!run.chat_waits());
}

#[tokio::test]
async fn t7316_to_whom_and_what_are_asked_when_not_said() {
    let (run, w, _d) = messenger(listed(&["Асет"]));
    let out = say(&run, "напиши в ватсапе и отправь", &[&read("", "")]).await;
    assert_eq!(key_of(&out).0, "voice.reply.chat_who");
    let out = say(&run, "Асет", &[]).await;
    assert_eq!(key_of(&out).0, "voice.reply.chat_what");
    let Outcome::Confirm(ask) = say(&run, "Буду в пять.", &[]).await else { panic!("not asked") };
    assert_eq!(ask.what, "Буду в пять");
    assert_eq!(sent(&w), 0);
}

#[tokio::test]
async fn t7316_a_draft_another_chat_and_writing_only() {
    // A draft is left as it is.
    let (run, w, _d) = messenger(Messenger { open: Mutex::new(Some("Асет".into())), draft: Mutex::new("черновик".into()), ..Messenger::default() });
    let out = say(&run, SEND, &[&read("Асет", "буду в пять")]).await;
    assert_eq!(key_of(&out).0, "voice.reply.chat_draft");
    assert!(log(&w).is_empty());
    // The press opened another chat: nothing is typed.
    let (run, w, _d) = messenger(Messenger { listed: vec!["Асет"], found: vec!["Асет"], opens_other: Some("Мама"), ..Messenger::default() });
    let out = say(&run, SEND, &[&read("Асет", "буду в пять")]).await;
    assert_eq!(key_of(&out).0, "voice.reply.chat_failed");
    assert_eq!(log(&w), ["key ctrl+a", "type Асет", "chat Мама"]);
    // "Write", not "send": no question and nothing sent.
    let (run, w, _d) = messenger(listed(&["Асет"]));
    let out = say(&run, "напиши Асету в ватсапе буду в пять", &[&read("Асет", "буду в пять")]).await;
    assert_eq!(key_of(&out), ("voice.reply.chat_typed", "Асет".to_string()));
    assert_eq!(sent(&w), 0);
    assert!(!run.has_paused_task());
}

#[tokio::test]
async fn t7316_stop_and_the_persons_input_stop_the_steps() {
    let (run, w, _d) = messenger(listed(&["Асет"]));
    *w.esc.lock().unwrap() = true;
    assert_eq!(say(&run, SEND, &[&read("Асет", "буду в пять")]).await, Outcome::Stopped);
    assert!(log(&w).is_empty());
    let (run, w, _d) = messenger(listed(&["Асет"]));
    let mut touched = model(&[&read("Асет", "буду в пять")]);
    touched.2 = Some(w.clone());
    assert_eq!(go(&run, SEND, &touched, &["WhatsApp"]).await, Outcome::Paused);
    assert!(log(&w).is_empty());
}

#[test]
fn t7316_what_was_not_said_is_not_taken_from_the_model() {
    let r = parse(&read("Дамир", "перезвони мне"), "напиши в ватсапе что я еду");
    assert_eq!((r.to.as_str(), r.text.as_str(), r.send, r.app), ("", "", false, Some(App::WhatsApp)));
    let r = parse(&read("мама", "я еду"), "скинь маме в телеграме я еду");
    assert_eq!((r.to.as_str(), r.text.as_str(), r.send, r.app), ("мама", "я еду", false, Some(App::Telegram)));
    assert!(parse(&read("мама", "я еду"), "отправь маме я еду").send);
    assert_eq!(parse("not json", "открой чат с мамой").to, "");
    // A nominative that was never heard gives way to the name as said.
    let strayed = r#"{"said":"Асету","text":"","to":"Марат"}"#;
    assert_eq!(parse(strayed, "открой чат Асету").to, "Асету");
    let invented = r#"{"said":"Марат","text":"","to":"Марат"}"#;
    assert_eq!(parse(invented, "открой чат Асету").to, "");
}

#[test]
fn t7316_which_phrases_are_about_a_chat() {
    for said in [SEND, "открой чат с мамой", "напиши в телеграме что я еду", "открой ватсап и найди там Асета", "message Kate on telegram that it is ready"] {
        assert!(chats::wanted(said), "{said}");
    }
    for said in ["открой телеграм", "открой ChatGPT", "открой чат GPT", "напиши в этом окне привет из ватсапа", "какая погода", "напиши письмо"] {
        assert!(!chats::wanted(said), "{said}");
    }
    let row = |t: &str| Row { title: t.into(), rect: Rect { x: 0, y: 0, width: 1, height: 1 } };
    // The exact name wins over longer ones; an ending of the case is only asked about.
    assert!(matches!(pick(&[row("Асет Нурланов"), row("Асет")], "асет"), Pick::One(r) if r.title == "Асет"));
    assert_eq!(pick(&[row("Асет")], "Асету"), Pick::Which(vec!["Асет".into()]));
    assert_eq!(pick(&[row("Мама")], "Асет"), Pick::Nobody);
}

/// T73.16 acceptance, by hand: the reading of ten requests by the real model. AISANA_LLM=<port of a llama-server>.
#[tokio::test]
#[ignore]
async fn t7316_live_ten_requests_read_by_the_model() {
    const ASKED: &[(&str, &str, &str, bool)] = &[
        ("напиши в телеграме Санжару что машина готова", "Санжар", "машина готова", false),
        ("открой ватсап найди чат с Динарой напиши ей спасибо за помощь и отправь", "Динара", "спасибо за помощь", true),
        ("скинь в ватсапе коллеге ссылку пришлю вечером", "коллега", "ссылку пришлю вечером", false),
        ("открой переписку с дедушкой в телеграме", "дедушка", "", false),
        ("отправь Арману в телеграме я освободился", "Арман", "я освободился", true),
        ("ответь в ватсапе Ольге, что завтра не смогу", "Ольга", "завтра не смогу", false),
        ("передай жене в ватсапе, что я заеду за детьми, и отправь", "жена", "я заеду за детьми", true),
        ("напиши Максиму в ватсапе где ты", "Максим", "где ты", false),
        ("message Peter on whatsapp that the meeting moved to Friday and send it", "Peter", "the meeting moved to Friday", true),
        ("напиши в ватсапе что буду поздно", "", "буду поздно", false),
    ];
    let port = std::env::var("AISANA_LLM").unwrap();
    let client = reqwest::Client::new();
    let norm = |s: &str| s.to_lowercase().replace('ё', "е").split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    let mut right = 0;
    for (phrase, to, text, send) in ASKED {
        assert!(chats::wanted(phrase), "not taken as a chat: {phrase}");
        let answer = client.post(format!("http://127.0.0.1:{port}/v1/chat/completions")).header("Content-Type", "application/json").body(serde_json::to_vec(&chats::request_body(phrase)).unwrap()).send().await.unwrap();
        let v: serde_json::Value = serde_json::from_str(&answer.text().await.unwrap()).unwrap();
        let raw = v["choices"][0]["message"]["content"].as_str().unwrap_or_default();
        let got = parse(raw, phrase);
        let ok = norm(&got.to) == norm(to) && norm(&got.text) == norm(text) && got.send == *send;
        right += usize::from(ok);
        println!("{} | {phrase} | to={} | text={} | send={}", if ok { "OK" } else { "NO" }, got.to, got.text, got.send);
        if !ok {
            println!("RAW {raw}");
        }
    }
    println!("RIGHT {right}/{}", ASKED.len());
}

/// T75.7: "Избранное" is the chat with oneself under any of its names; the ending of a name does not count.
#[test]
fn t757_the_saved_messages_are_found_by_any_of_their_names() {
    let row = |t: &str| Row { title: t.into(), rect: Rect { x: 0, y: 0, width: 1, height: 1 } };
    for said in ["избранное", "Избранные", "в избранном", "сохранённые", "Saved Messages"] {
        for title in ["Избранное", "Saved Messages"] {
            let to = said.trim_start_matches("в ");
            assert!(matches!(pick(&[row("Мама"), row(title)], to), Pick::One(r) if r.title == title), "{said} / {title}");
        }
    }
    // The very name wins; two that could be meant are asked about.
    assert!(matches!(pick(&[row("Избранные"), row("Избранное")], "Избранные"), Pick::One(r) if r.title == "Избранные"));
    assert_eq!(pick(&[row("Избранное"), row("Saved Messages")], "избранные"), Pick::Which(vec!["Избранное".into(), "Saved Messages".into()]));
    assert_eq!(pick(&[row("Мама")], "избранное"), Pick::Nobody);
    assert_eq!(pick(&[row("Рабочие чаты")], "рабочий чат"), Pick::Which(vec!["Рабочие чаты".into()]));
}
/// T76.6: "to whom?" has a button for each name, with the program; the number goes on with the very chat of that name.
#[tokio::test]
async fn t766_to_whom_has_buttons_and_one_goes_on_with_that_chat() {
    let two = vec!["Асет Второй", "Асет Первый"];
    let (run, w, _d) = messenger(Messenger { listed: two.clone(), found: two, ..Messenger::default() });
    let out = say(&run, SEND, &[&read("Асет", "буду в пять")]).await;
    assert_eq!(key_of(&out).0, "voice.reply.chat_which");
    let offer = run.offer_of(&out, "c").expect("buttons");
    let shown: Vec<_> = offer.choices.items.iter().map(|i| (i.text.clone().unwrap(), i.note.clone().unwrap())).collect();
    assert_eq!(shown, [("Асет Второй".to_string(), "WhatsApp".to_string()), ("Асет Первый".to_string(), "WhatsApp".to_string())]);
    // By its whole name: "Второй" in it is not "the second of them". The question before "send" is asked as always.
    let Outcome::Confirm(ask) = say(&run, "Асет Второй", &[]).await else { panic!("not asked") };
    assert_eq!(ask.place, "Асет Второй · WhatsApp");
    assert_eq!(sent(&w), 0);
    // Two chats of one name cannot be told apart on a button.
    let (run, _w, _d) = messenger(listed(&["Асет", "Асет"]));
    let out = say(&run, SEND, &[&read("Асет", "буду в пять")]).await;
    assert_eq!(key_of(&out).0, "voice.reply.chat_which");
    assert!(run.offer_of(&out, "c").is_none());
}
