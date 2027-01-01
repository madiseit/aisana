//! T80.7 p.3: a button with a neutral name in a window that shows a payment. Recorded windows, no live screen.

use std::sync::Mutex;
use std::time::Duration;

use super::*;
use crate::voice::screenagent::{AgentView, Call, Fail, Patience, Person, Reply};

const PATIENCE: Patience = Patience { quiet: Duration::ZERO, busy: Duration::from_millis(20) };

/// Answers every question with `.0` and keeps, for each, whether only a press by hand may answer it.
struct Asked(bool, Mutex<Vec<bool>>);

impl Person for Asked {
    fn confirm(&self, question: crate::voice::tools::Validated) -> BoxFut<bool> {
        self.1.lock().unwrap().push(crate::voice::pipeline::press_only(&question.call));
        let yes = self.0;
        Box::pin(async move { yes })
    }
    fn ask(&self, _: String) -> BoxFut<Option<String>> {
        Box::pin(async { None })
    }
}

/// The press of element 1 of a window with these elements, for this request; the questions it raised.
async fn pressed(request: &str, names: &[&'static str], yes: bool) -> (Result<Reply, Fail>, Vec<bool>, Vec<String>) {
    let (run, w, _d) = up(names, "chrome.exe");
    let person = Asked(yes, Mutex::default());
    let mut view = AgentView::for_request(request);
    view.points("the button in the corner");
    let Ok(Reply::Data(read)) = run.agent_call(&Call::ReadWindow, &mut view, &[], &person, PATIENCE).await else { panic!("not read") };
    let out = run.agent_call(&Call::Click { snapshot: read["snapshot"].as_str().unwrap().into(), id: 1 }, &mut view, &[], &person, PATIENCE).await;
    let asked = person.1.lock().unwrap().clone();
    (out, asked, log(&w))
}

#[tokio::test]
async fn t807_next_in_a_window_with_a_payment_waits_for_the_button() {
    for (request, names) in [
        ("нажми далее", &["Далее", "К оплате: 12 000 ₸"][..]),
        ("нажми далее", &["Далее", "Итого к оплате"][..]),
        ("press next", &["Next", "Card number"][..]),
        ("press next", &["Next", "•••• 4242"][..]),
        ("нажми продолжить", &["Продолжить", "4400 4301 1234 5678"][..]),
        // The sum beside the button that finishes.
        ("нажми далее", &["Далее", "12 000 ₸"][..]),
        ("press continue", &["Continue", "$49.00"][..]),
        // A button whose name says nothing, in such a window.
        ("нажми поехали", &["Поехали", "К оплате"][..]),
        ("нажми кнопку в углу", &["", "Номер карты"][..]),
    ] {
        let (out, asked, sent) = pressed(request, names, true).await;
        assert!(out.is_ok(), "{names:?}: {out:?}");
        assert_eq!(asked, [true], "{names:?}: one question, by the button only");
        assert_eq!(sent.len(), 1, "{names:?}");

        let (out, _, sent) = pressed(request, names, false).await;
        assert!(matches!(out, Err(Fail("denied", _))), "{names:?}: {out:?}");
        assert!(sent.is_empty(), "{names:?}: {sent:?}");
    }
}

#[tokio::test]
async fn t807_next_without_a_payment_is_pressed_as_named() {
    for (request, names) in [
        ("нажми далее", &["Далее"][..]),
        ("нажми далее", &["Далее", "Шаг 2 из 3"][..]),
        ("press next", &["Next", "Call +7 701 123 45 67"][..]),
        // A barcode and an order number are no card.
        ("нажми далее", &["Далее", "Артикул 4870204391519", "Заказ 20270101123456"][..]),
        // A price somewhere else on the page, and a button that finishes nothing beside one.
        ("нажми далее", &["Далее", "a", "b", "c", "d", "e", "f", "g", "5 000 ₸"][..]),
        ("нажми в корзину", &["В корзину", "5 000 ₸"][..]),
        // Going back pays nothing.
        ("нажми назад", &["Назад", "К оплате"][..]),
        ("нажми отмена", &["Отмена", "Номер карты"][..]),
    ] {
        let (out, asked, sent) = pressed(request, names, true).await;
        assert!(out.is_ok(), "{names:?}: {out:?}");
        assert!(asked.is_empty(), "{names:?}: {asked:?}");
        assert_eq!(sent.len(), 1, "{names:?}");
    }
}

#[tokio::test]
async fn t807_enter_in_a_payment_form_waits_for_the_button() {
    let (run, w, _d) = up(&["Поле Номер карты", "Далее"], "chrome.exe");
    *w.focused.lock().unwrap() = Focused { name: "Имя на карте".into(), editable: true, role: "edit".into(), ..Focused::default() };
    let person = Asked(false, Mutex::default());
    let mut view = AgentView::for_request("впиши имя и нажми enter");
    run.agent_call(&Call::ReadWindow, &mut view, &[], &person, PATIENCE).await.unwrap();
    let out = run.agent_call(&Call::PressKey("Enter"), &mut view, &[], &person, PATIENCE).await;
    assert!(matches!(out, Err(Fail("denied", _))), "{out:?}");
    assert_eq!(*person.1.lock().unwrap(), [true]);
    assert!(log(&w).is_empty(), "{:?}", log(&w));
}
