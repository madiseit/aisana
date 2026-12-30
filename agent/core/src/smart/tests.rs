//! The loop with a model and a screen that are played.

use std::collections::VecDeque;

use serde_json::json;
use tokio::sync::mpsc;

use super::run::Turn;
use super::*;

/// Answers in turn, in pieces of a few letters; keeps what it was told.
struct Scripted {
    answers: Mutex<VecDeque<Result<String, ModelError>>>,
    told: Mutex<Vec<Vec<Turn>>>,
}

impl Scripted {
    fn new(answers: &[&str]) -> Arc<Scripted> {
        Arc::new(Scripted { answers: Mutex::new(answers.iter().map(|a| Ok(a.to_string())).collect()), told: Default::default() })
    }

    fn last_told(&self) -> String {
        self.told.lock().unwrap().last().and_then(|t| t.last()).map(|t| t.text.clone()).unwrap_or_default()
    }
}

impl Model for Scripted {
    fn name(&self) -> &'static str {
        "Scripted"
    }

    fn ask(self: Arc<Self>, turns: Vec<Turn>, out: mpsc::UnboundedSender<String>) -> Fut<'static, Result<(), ModelError>> {
        Box::pin(async move {
            self.told.lock().unwrap().push(turns);
            let answer = self.answers.lock().unwrap().pop_front().unwrap_or_else(|| Ok(r#"{"steps":[],"done":false}"#.into()))?;
            for piece in answer.chars().collect::<Vec<_>>().chunks(7) {
                let _ = out.send(piece.iter().collect());
                tokio::task::yield_now().await;
            }
            Ok(())
        })
    }
}

/// A window whose elements are `screens`, one after another with each step; `fails` answers the step of that number.
#[derive(Default)]
struct Played {
    screens: Vec<Vec<&'static str>>,
    done: Vec<Call>,
    at: usize,
    fail: Option<(usize, &'static str)>,
    stop_after: Option<usize>,
}

impl Hands for Played {
    fn act<'a>(&'a mut self, call: Call) -> Fut<'a, Result<Value, Fail>> {
        Box::pin(async move {
            if call == Call::ReadWindow {
                let names = self.screens.get(self.at).or(self.screens.last()).cloned().unwrap_or_default();
                let elements: Vec<Value> = names.iter().enumerate().map(|(i, n)| json!({ "id": i + 1, "role": "button", "name": n })).collect();
                return Ok(json!({ "snapshot": format!("s{}", self.at), "program": "a.exe", "title": "A", "elements": elements }));
            }
            if let Some((_, word)) = self.fail.filter(|f| f.0 == self.done.len()) {
                self.fail = None;
                return Err(Fail(word, "no".into()));
            }
            let looks = call == Call::Screenshot;
            self.done.push(call);
            if looks {
                return Ok(json!({ "snapshot": "p1", "width": 800, "height": 600 }));
            }
            self.at += 1;
            Ok(json!({ "ok": true }))
        })
    }

    fn stopped(&self) -> bool {
        self.stop_after.is_some_and(|n| self.done.len() >= n)
    }

    fn picture(&mut self) -> Option<Arc<str>> {
        (self.done.last() == Some(&Call::Screenshot)).then(|| "png".into())
    }
}

#[test]
fn a_phrase_about_the_window_goes_whole_to_the_big_model() {
    for yes in ["напиши в поле новый пункт слово хлеб и нажми добавить", "добавь в этот список хлеб", "Type hello and press Send"] {
        assert!(screen_task(yes), "{yes}");
    }
    for no in ["напиши привет", "добавь молоко в список покупок", "открой блокнот", "поставь таймер на минуту"] {
        assert!(!screen_task(no), "{no}");
    }
}

#[tokio::test]
async fn a_picture_goes_with_the_next_turn_and_its_points_are_pressed() {
    let model = Scripted::new(&[
        r#"{"steps":[{"do":"look"},{"do":"click","id":1}],"done":false,"say":""}"#,
        r#"{"steps":[{"do":"point","x":10,"y":20}],"done":false,"say":""}"#,
        r#"{"steps":[],"done":true,"say":"Готово."}"#,
    ]);
    let mut screen = Played { screens: vec![vec!["Open"], vec!["Open", "Saved"]], ..Default::default() };
    let report = run::run(model.clone(), &mut screen, "нажми на картинку", "", Limits::default()).await;
    assert_eq!(report.end, End::Done("Готово.".into()));
    // The click after the look is dropped: the model had not seen the picture.
    assert_eq!(screen.done, vec![Call::Screenshot, Call::ClickXy { snapshot: "p1".into(), x: 10, y: 20 }]);
    let told = model.told.lock().unwrap();
    let second = told[1].last().unwrap();
    assert_eq!(second.picture.as_deref(), Some("png"));
    // No new reading between the look and the point: it would end the picture.
    assert_eq!(second.text, "The picture of the window is attached, 800x600.");
}

#[tokio::test]
async fn steps_are_done_and_the_result_is_checked_by_the_changes() {
    let model = Scripted::new(&[r#"{"steps":[{"do":"click","id":1}],"done":false,"say":""}"#, r#"{"steps":[],"done":true,"say":"Открыто."}"#]);
    let mut screen = Played { screens: vec![vec!["Open", "Close"], vec!["Open", "Close", "Saved"]], ..Default::default() };
    let report = run::run(model.clone(), &mut screen, "открой", "", Limits::default()).await;
    assert_eq!(report.end, End::Done("Открыто.".into()));
    assert_eq!((report.steps, report.plans), (1, 2));
    assert!(report.first_action.is_some());
    assert_eq!(screen.done, vec![Call::Click { snapshot: "s0".into(), id: 1 }]);
    assert_eq!(model.last_told(), "Changes:\n+ 3 button \"Saved\"");
}

#[tokio::test]
async fn done_said_with_steps_is_checked_first() {
    let model = Scripted::new(&[r#"{"steps":[{"do":"key","text":"Enter"}],"done":true,"say":"sent"}"#, r#"{"steps":[],"done":true,"say":"sent indeed"}"#]);
    let mut screen = Played { screens: vec![vec!["Send"], vec!["Sent"]], ..Default::default() };
    let report = run::run(model, &mut screen, "send", "", Limits::default()).await;
    assert_eq!((report.end, report.plans), (End::Done("sent indeed".into()), 2));
}

#[tokio::test]
async fn a_question_needs_no_step() {
    let model = Scripted::new(&[r#"{"steps":[],"done":true,"say":"Астана."}"#]);
    let mut screen = Played::default();
    let report = run::run(model.clone(), &mut screen, "столица Казахстана?", "Said before: \"привет\"", Limits::default()).await;
    assert_eq!((report.end, report.steps, report.first_action), (End::Done("Астана.".into()), 0, None));
    assert!(model.last_told().starts_with("Said before: \"привет\"\nRequest: столица Казахстана?\n"));
}

#[tokio::test]
async fn a_step_that_fails_drops_the_rest_and_is_told() {
    let model = Scripted::new(&[r#"{"steps":[{"do":"click","id":1},{"do":"type","text":"x"},{"do":"key","text":"Enter"}],"done":false}"#, r#"{"steps":[],"done":true,"say":"no"}"#]);
    let mut screen = Played { screens: vec![vec!["Field"]], fail: Some((1, "not_found")), ..Default::default() };
    let report = run::run(model.clone(), &mut screen, "x", "", Limits::default()).await;
    assert_eq!(screen.done.len(), 1);
    assert!(model.last_told().starts_with("Step 2 of this plan was not done (not_found: no)"), "{}", model.last_told());
    assert_eq!(report.end, End::Done("no".into()));
}

#[tokio::test]
async fn a_no_of_the_person_and_stop_end_it() {
    for (word, end) in [("denied", End::Blocked("denied")), ("paused", End::Blocked("paused")), ("stopped", End::Cancelled)] {
        let model = Scripted::new(&[r#"{"steps":[{"do":"click","id":1},{"do":"click","id":1}],"done":false}"#]);
        let mut screen = Played { screens: vec![vec!["Pay"]], fail: Some((0, word)), ..Default::default() };
        let report = run::run(model, &mut screen, "pay", "", Limits::default()).await;
        assert_eq!((report.end, screen.done.len()), (end, 0), "{word}");
    }
    let model = Scripted::new(&[r#"{"steps":[{"do":"click","id":1},{"do":"click","id":1}],"done":false}"#]);
    let mut screen = Played { screens: vec![vec!["Next"]], stop_after: Some(1), ..Default::default() };
    let report = run::run(model, &mut screen, "next", "", Limits::default()).await;
    assert_eq!(report.end, End::Cancelled);
}

#[tokio::test]
async fn it_gives_up_when_nothing_changes_and_at_the_most_steps() {
    let same = r#"{"steps":[{"do":"scroll","text":"down"}],"done":false}"#;
    let mut screen = Played { screens: vec![vec!["End"]], ..Default::default() };
    let report = run::run(Scripted::new(&[same; 10]), &mut screen, "find", "", Limits::default()).await;
    assert_eq!((report.end, report.plans), (End::GaveUp, 3));
    let many = format!(r#"{{"steps":[{}],"done":false}}"#, vec![r#"{"do":"wait","id":1}"#; 8].join(","));
    let mut screen = Played { screens: (0..40).map(|i| if i % 2 == 0 { vec!["a"] } else { vec!["b"] }).collect(), ..Default::default() };
    let report = run::run(Scripted::new(&[many.as_str(); 5]), &mut screen, "wait", "", Limits::default()).await;
    assert_eq!((report.end, report.steps, screen.done.len()), (End::GaveUp, 20, 20));
}

#[tokio::test]
async fn what_the_model_cannot_answer_ends_it() {
    let model = Arc::new(Scripted { answers: Mutex::new([Err(ModelError::Refused("403: subscription_sharing_user_not_eligible".into()))].into()), told: Default::default() });
    let mut screen = Played::default();
    let report = run::run(model, &mut screen, "x", "", Limits::default()).await;
    assert_eq!((report.end, report.steps), (End::Model(ModelError::Refused("403: subscription_sharing_user_not_eligible".into())), 0));
}

/// A desktop, then Notepad once it is opened, then its text once something is typed. No real screen is touched.
struct Desktop {
    done: Vec<Call>,
}

impl Hands for Desktop {
    fn act<'a>(&'a mut self, call: Call) -> Fut<'a, Result<Value, Fail>> {
        Box::pin(async move {
            if call != Call::ReadWindow {
                self.done.push(call);
                return Ok(json!({ "ok": true }));
            }
            let opened = self.done.iter().any(|c| matches!(c, Call::OpenApp(_)));
            let typed = self.done.iter().find_map(|c| if let Call::TypeText(t) = c { Some(t.clone()) } else { None }).unwrap_or_default();
            Ok(match opened {
                false => json!({ "snapshot": "a", "program": "explorer.exe", "title": "Рабочий стол", "elements": [{ "id": 1, "role": "list item", "name": "Корзина" }] }),
                true => json!({ "snapshot": "b", "program": "notepad.exe", "title": "Безымянный - Блокнот", "elements": [{ "id": 1, "role": "document", "name": "Текстовый редактор", "value": typed }, { "id": 2, "role": "menu item", "name": "Файл" }] }),
            })
        })
    }

    fn stopped(&self) -> bool {
        false
    }
}

/// The unchanged Claude Code of this PC against a played screen: `cargo test -p aisana-core --lib live_claude -- --ignored --nocapture`.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "asks the real model of the user's plan"]
async fn live_claude_writes_in_a_played_notepad() {
    let model = claude::ClaudeCode::new(claude::find().expect("Claude Code"));
    let mut screen = Desktop { done: Vec::new() };
    let began = std::time::Instant::now();
    let report = run::run(model, &mut screen, "открой блокнот и напиши там: привет, мир", "", Limits::default()).await;
    println!("end {:?}, {} steps, {} plans, first action {:?}, all {:?}\n{:?}", report.end, report.steps, report.plans, report.first_action, began.elapsed(), screen.done);
    assert!(matches!(report.end, End::Done(_)));
    assert!(screen.done.iter().any(|c| matches!(c, Call::TypeText(t) if t.contains("привет, мир"))));
}

#[test]
fn the_memory_keeps_the_last_phrases_and_how_the_task_ended() {
    let mut memory = Memory::default();
    assert_eq!(memory.before(), "");
    for n in 1..=4 {
        memory.add(&format!("phrase {n}"), "Done");
    }
    assert_eq!(memory.before(), "Said before: \"phrase 2\"; \"phrase 3\"; \"phrase 4\"\nThe task before ended: Done");
}

#[test]
fn every_end_has_its_words() {
    assert_eq!(ending(&End::Done("Hi".into())).0, Said { key: "voice.reply.smart_say", args: [("text".to_string(), "Hi".to_string())].into(), text: "Hi".into() });
    assert_eq!(ending(&End::Done(String::new())).0.key, "voice.reply.smart_done");
    assert_eq!(ending(&End::Cancelled).1, "cancelled");
    assert_eq!(ending(&End::GaveUp).1, "error");
}
