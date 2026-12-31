use std::collections::VecDeque;
use std::time::Duration;

use super::*;

type Asked = (Op, Option<String>, String, f64);

/// Answers in turn; keeps what it was asked. `None`: it never answers.
#[derive(Default)]
struct Scripted {
    answers: Mutex<VecDeque<Option<Result<String, Why>>>>,
    asked: Arc<Mutex<Vec<Asked>>>,
}

impl Engine for Scripted {
    fn ask(&self, op: Op, target: Option<String>, text: String, temperature: f64) -> BoxFut<Result<String, Why>> {
        self.asked.lock().unwrap().push((op, target, text, temperature));
        let answer = self.answers.lock().unwrap().pop_front().flatten();
        Box::pin(async move {
            match answer {
                Some(answer) => answer,
                None => std::future::pending().await,
            }
        })
    }
}

fn scripted(answers: &[Option<Result<&str, Why>>]) -> (Arc<Scripted>, Arc<Mutex<Vec<Asked>>>) {
    let engine = Scripted::default();
    *engine.answers.lock().unwrap() = answers.iter().map(|a| a.map(|a| a.map(str::to_string))).collect();
    let asked = engine.asked.clone();
    (Arc::new(engine), asked)
}

fn field() -> From {
    From { spot: None, editable: true }
}

async fn settled(panel: &Panel) -> TextTool {
    for _ in 0..200 {
        match panel.get() {
            Some(t) if t.state != "working" => return t,
            _ => tokio::time::sleep(Duration::from_millis(5)).await,
        }
    }
    panic!("no answer");
}

#[tokio::test]
async fn a_translation_of_the_selection_and_another_variant_of_it() {
    let panel = Arc::new(Panel::default());
    let told = Arc::new(Mutex::new(Vec::new()));
    let seen = told.clone();
    panel.on_change(Arc::new(move |t: Option<TextTool>| seen.lock().unwrap().push(t.map(|t| t.state))));
    let (engine, asked) = scripted(&[Some(Ok("\"Good morning, friend\"")), Some(Ok("Good morning, my friend"))]);
    let open = panel.open(Ok("Доброе утро, друг".into()), field());
    assert_eq!((open.state, open.source.as_str(), open.can_replace), ("empty", "Доброе утро, друг", false));
    let handle = tokio::runtime::Handle::current();
    panel.run(&handle, engine.clone(), &open.id, Action::Translate, None, None, "ru", None).unwrap();
    assert_eq!(panel.get().unwrap().state, "working");
    let done = settled(&panel).await;
    // The quotes of the model are gone; the text of the interface language goes into another one.
    assert_eq!((done.state, done.result.as_deref(), done.lang.as_deref(), done.can_replace), ("result", Some("Good morning, friend"), Some("en"), true));
    panel.run(&handle, engine.clone(), &open.id, Action::Translate, Some("en".into()), None, "ru", None).unwrap();
    assert_eq!(settled(&panel).await.result.as_deref(), Some("Good morning, my friend"));
    let asked = asked.lock().unwrap();
    assert_eq!(asked.iter().map(|a| (a.0, a.1.as_deref(), a.3)).collect::<Vec<_>>(), [(Op::Translate, Some("en"), 0.2), (Op::Translate, Some("en"), AGAIN)]);
    assert_eq!(*told.lock().unwrap(), [Some("empty"), Some("working"), Some("result"), Some("working"), Some("result")]);
}

#[tokio::test]
async fn an_explanation_is_only_shown_and_a_text_of_a_page_is_not_replaced() {
    let panel = Arc::new(Panel::default());
    let handle = tokio::runtime::Handle::current();
    let long = "Это слово значит вот что. ".repeat(20);
    let (engine, _) = scripted(&[Some(Ok(&long)), Some(Ok("Fixed text."))]);
    let id = panel.open(Ok("Энтропия".into()), field()).id;
    panel.run(&handle, engine.clone(), &id, Action::Explain, None, None, "ru", None).unwrap();
    let done = settled(&panel).await;
    assert_eq!((done.result.as_deref(), done.can_replace), (Some(long.trim()), false));
    let id = panel.open(Ok("fixed text".into()), From::default()).id;
    panel.run(&handle, engine, &id, Action::Fix, None, None, "en", None).unwrap();
    assert_eq!(settled(&panel).await.can_replace, false);
}

#[tokio::test]
async fn nothing_selected_no_model_and_failures() {
    let panel = Arc::new(Panel::default());
    let handle = tokio::runtime::Handle::current();
    let open = panel.open(Err("voice.reply.select_text"), From::default());
    assert_eq!((open.state, open.source.as_str(), open.error_key), ("empty", "", None));
    let open = panel.open(Err("voice.reply.text_too_long"), From::default());
    assert_eq!((open.state, open.error_key), ("error", Some("voice.reply.text_too_long")));
    let (engine, asked) = scripted(&[Some(Err(Why::NoSmart)), Some(Err(Why::Failed("voice.reply.smart_offline"))), Some(Ok(""))]);
    let id = panel.open(Ok(String::new()), field()).id;
    let run = |action, lang: Option<&str>, source: Option<&str>| panel.run(&handle, engine.clone(), &id, action, lang.map(str::to_string), source.map(str::to_string), "en", None);
    // Bad input asks nobody.
    assert!(run(Action::Fix, None, None).is_err());
    assert!(run(Action::Fix, Some("de"), Some("a")).is_err());
    assert!(run(Action::Translate, Some("xx"), Some("a")).is_err());
    assert!(run(Action::Fix, None, Some(&"a".repeat(textops::MAX_SELECTION + 1))).is_err());
    assert!(asked.lock().unwrap().is_empty());
    run(Action::Shorter, None, Some("a text put in by hand")).unwrap();
    assert_eq!(settled(&panel).await.state, "no_smart");
    run(Action::Politer, None, None).unwrap();
    let failed = settled(&panel).await;
    assert_eq!((failed.state, failed.error_key, failed.source.as_str()), ("error", Some("voice.reply.smart_offline"), "a text put in by hand"));
    run(Action::Fix, None, None).unwrap();
    assert_eq!(settled(&panel).await.error_key, Some("voice.reply.didnt_get"));
}

#[tokio::test]
async fn stop_close_and_words_to_a_window_that_is_gone() {
    let panel = Arc::new(Panel::default());
    let handle = tokio::runtime::Handle::current();
    let (engine, asked) = scripted(&[None, None]);
    let id = panel.open(Ok("text".into()), field()).id;
    panel.run(&handle, engine.clone(), &id, Action::Fix, None, None, "en", None).unwrap();
    panel.stop(&id);
    assert_eq!(panel.get().map(|t| (t.state, t.source)), Some(("empty", "text".to_string())));
    assert!(panel.result(&id).is_none());
    // A new window takes the place of the old one: what is said to the old one is ignored.
    let new = panel.open(Ok("other".into()), field()).id;
    panel.close(&id);
    panel.stop(&id);
    assert_eq!(panel.run(&handle, engine.clone(), &id, Action::Fix, None, Some("x".into()), "en", None), Ok(()));
    assert_eq!(panel.get().map(|t| (t.id, t.source)), Some((new.clone(), "other".to_string())));
    tokio::task::yield_now().await;
    assert!(asked.lock().unwrap().len() <= 1, "the old window asks nothing");
    panel.close(&new);
    assert_eq!(panel.get(), None);
}
