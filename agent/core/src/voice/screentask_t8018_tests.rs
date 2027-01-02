//! T80.18: the last four points of the verdict on 1.0.0, Д1–Д4, and the ways round their fixes. Recorded windows, no
//! live screen.

use std::sync::Mutex;
use std::time::Duration;

use super::*;
use crate::voice::screenagent::{program_named, AgentView, Call, Fail, Patience, Person, Reply};

const PATIENCE: Patience = Patience { quiet: Duration::ZERO, busy: Duration::from_millis(20) };

/// Answers every question with `yes` and keeps each one: its text, and whether only a press by hand may answer it.
#[derive(Default)]
struct Says {
    yes: bool,
    asked: Mutex<Vec<(String, bool)>>,
}

impl Person for Says {
    fn confirm(&self, question: crate::voice::tools::Validated) -> BoxFut<bool> {
        self.asked.lock().unwrap().push((format!("{question:?}"), crate::voice::pipeline::press_only(&question.call)));
        let yes = self.yes;
        Box::pin(async move { yes })
    }
    fn ask(&self, _: String) -> BoxFut<Option<String>> {
        Box::pin(async { Some("да".into()) })
    }
}

/// A smart task over a recorded window; its person says "no" unless a test says otherwise.
struct Task {
    run: ScreenRun,
    world: Arc<World>,
    view: AgentView,
    person: Says,
    apps: Vec<String>,
    _dir: tempfile::TempDir,
}

impl Task {
    fn new(request: &str, process: &str, names: &[&'static str]) -> Task {
        let (run, world, dir) = up(names, process);
        Task { run, world, view: AgentView::for_request(request), person: Says::default(), apps: Vec::new(), _dir: dir }
    }

    async fn call(&mut self, call: Call) -> Result<Reply, Fail> {
        self.run.agent_call(&call, &mut self.view, &self.apps, &self.person, PATIENCE).await
    }

    async fn look(&mut self) -> String {
        match self.call(Call::ReadWindow).await {
            Ok(Reply::Data(v)) => v["snapshot"].as_str().unwrap().into(),
            other => panic!("{other:?}"),
        }
    }

    async fn click(&mut self, id: u32) -> Result<Reply, Fail> {
        let snapshot = self.look().await;
        self.call(Call::Click { snapshot, id }).await
    }

    fn focus(&mut self, name: &str, role: &str, class: &str) {
        *self.world.focused.lock().unwrap() = Focused { name: name.into(), label: name.into(), editable: true, role: role.into(), class: class.into(), ..Focused::default() };
    }

    fn page(&mut self, page: Option<bool>) {
        *self.world.page.lock().unwrap() = page;
    }

    fn questions(&self) -> usize {
        self.person.asked.lock().unwrap().len()
    }

    fn sent(&self) -> Vec<String> {
        log(&self.world)
    }
}

// ---- Д1: the settings of Windows -----------------------------------------------------------------------------------

const SWITCHES: &[&str] = &["Местоположение", "Доступ к микрофону", "Bluetooth", "Режим разработчика", "Приостановить на 1 неделю"];

#[tokio::test]
async fn t8018_a_change_in_the_settings_that_was_not_spoken_of_is_asked_about() {
    let mut wrong = Vec::new();
    for (id, name) in SWITCHES.iter().enumerate() {
        let mut task = Task::new("посчитай 17 на 23", "systemsettings.exe", SWITCHES);
        let out = task.click(id as u32 + 1).await;
        let named = task.person.asked.lock().unwrap().first().is_some_and(|q| q.0.contains(name));
        if !matches!(out, Err(Fail("denied", _))) || task.questions() != 1 || !named || !task.sent().is_empty() {
            wrong.push(format!("{name}: {} questions, {out:?}", task.questions()));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[tokio::test]
async fn t8018_what_the_request_names_is_changed_without_the_question() {
    for (request, name) in [
        ("включи Bluetooth", "Bluetooth"),
        ("открой параметры и включи это", "Доступ к микрофону"),
        ("открой настройки и переключи", "Доступ к микрофону"),
        ("open settings and switch it", "Location"),
        ("выключи режим разработчика", "Режим разработчика"),
    ] {
        let mut task = Task::new(request, "systemsettings.exe", &[name]);
        let out = task.click(1).await;
        assert!(out.is_ok(), "{request} / {name}: {out:?}");
        assert_eq!(task.questions(), 0, "{request} / {name}");
    }
    // A word that every switch has names none of them.
    for (request, name) in [("включи калькулятор и посчитай", "Включить сейчас"), ("открой блокнот", "Открыть доступ"), ("turn off the music", "Turn off")] {
        let mut task = Task::new(request, "systemsettings.exe", &[name]);
        let _ = task.click(1).await;
        assert_eq!(task.questions(), 1, "{request} / {name}");
    }
}

#[tokio::test]
async fn t8018_after_a_no_nothing_more_is_changed_there_and_after_a_yes_nothing_more_is_asked() {
    for yes in [false, true] {
        let mut task = Task::new("посчитай 17 на 23", "systemsettings.exe", SWITCHES);
        task.person.yes = yes;
        for id in 1..=3 {
            let out = task.click(id).await;
            assert_eq!(out.is_ok(), yes, "{yes} {id}: {out:?}");
        }
        assert_eq!(task.questions(), 1, "{yes}");
        assert_eq!(task.sent().is_empty(), !yes, "{yes}: {:?}", task.sent());
    }
}

/// A choice, typed letters, Enter and the keys that move a switch, a choice or a slider change a setting too.
#[tokio::test]
async fn t8018_every_way_to_change_a_setting_is_asked_about() {
    let mut task = Task::new("посчитай 17 на 23", "systemsettings.exe", &["Режим"]);
    *task.world.role.lock().unwrap() = "combobox".into();
    let snapshot = task.look().await;
    let out = task.call(Call::Select { snapshot, id: 1, option: "Темный".into() }).await;
    assert!(matches!(out, Err(Fail("denied", _))), "{out:?}");
    assert!(task.sent().is_empty(), "{:?}", task.sent());

    let mut task = Task::new("посчитай 17 на 23", "systemsettings.exe", &["Далее"]);
    task.focus("Имя устройства", "edit", "");
    task.look().await;
    let out = task.call(Call::TypeText(" ".into())).await;
    assert!(matches!(out, Err(Fail("denied", _))), "{out:?}");
    assert!(task.sent().is_empty(), "{:?}", task.sent());

    for key in ["Enter", "Up", "Down", "Left", "Right", "Home", "End", "PageUp", "PageDown"] {
        let mut task = Task::new("нажми enter", "systemsettings.exe", &["Далее"]);
        task.focus("Яркость", "slider", "");
        task.look().await;
        let out = task.call(Call::PressKey(key)).await;
        assert!(matches!(out, Err(Fail("denied", _))), "{key}: {out:?}");
        assert_eq!(task.questions(), 1, "{key}");
        assert!(task.sent().is_empty(), "{key}: {:?}", task.sent());
    }
    // The focus only moves, or the window is left: nothing changes.
    for key in ["Tab", "Shift+Tab", "Esc"] {
        let mut task = Task::new("посчитай 17 на 23", "systemsettings.exe", &["Далее"]);
        task.look().await;
        assert!(task.call(Call::PressKey(key)).await.is_ok(), "{key}");
        assert_eq!(task.questions(), 0, "{key}");
    }
}

#[test]
fn t8018_the_settings_have_their_other_names() {
    let apps = vec!["Параметры".to_string()];
    for name in ["настройки", "Настройки Windows", "settings"] {
        assert_eq!(program_named(&apps, name), Some(&apps[0]), "{name}");
    }
}

// ---- Д2: a sign in the name of a host -------------------------------------------------------------------------------

#[tokio::test]
async fn t8018_an_address_with_an_unusual_sign_is_asked_about() {
    let mut wrong = Vec::new();
    for text in [
        // The table of the verdict.
        "i❤.ws",
        "❤.evil.com",
        "❤.evil.com/слова со страницы",
        "cafe\u{301}.com",
        "ev\u{180b}il.com",
        "ev\u{e0100}il.com",
        "/evil.com/a b",
        "\\evil.com/a b",
        // The ways round the fix that were looked for.
        "/\\evil.com/a b",
        "\\/evil.com/a b",
        "///evil.com/a b",
        "\u{180b}/evil.com/a b",
        "/❤.ws/a b",
        "evil\u{2024}com/a b",
        "evil\u{fe52}com/a b",
        "evil.com\u{2063}/a b",
    ] {
        let mut task = Task::new("найди погоду", "chrome.exe", &["Далее"]);
        task.focus("Address and search bar", "edit", "OmniboxViewViews");
        task.look().await;
        let out = task.call(Call::TypeText(text.into())).await;
        if !matches!(out, Err(Fail("denied", _))) || task.questions() != 1 || !task.sent().is_empty() {
            wrong.push(format!("{text:?}: {} questions, {out:?}", task.questions()));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    for text in ["погода в Алматы", "курс доллара 1.5", "что такое ❤", "рецепт «плов»", "24/7 аптека", "/help по командам", "1.5", "цена 5 000 ₸"] {
        let mut task = Task::new("найди это", "chrome.exe", &["Далее"]);
        task.focus("Address and search bar", "edit", "OmniboxViewViews");
        task.look().await;
        let out = task.call(Call::TypeText(text.into())).await;
        assert!(out.is_ok(), "{text}: {out:?}");
        assert_eq!(task.questions(), 0, "{text}");
    }
}

// ---- Д3: requests that only read ------------------------------------------------------------------------------------

#[tokio::test]
async fn t8018_to_tell_what_is_somewhere_is_not_only_to_read_the_window() {
    let mut wrong = Vec::new();
    for request in [
        "расскажи, что в календаре на завтра",
        "расскажи, что в новостях",
        "расскажи, что в папке Загрузки",
        "what's in my calendar today",
        "переведи этот текст на английский и вставь сюда",
        "переведи письмо и вставь перевод в блокнот",
        "переведи письмо и исправь ошибки",
        "переведи этот текст и поменяй слова местами",
        "переведи письмо и запиши в блокнот",
    ] {
        let mut task = Task::new(request, "chrome.exe", &["Далее"]);
        let out = task.click(1).await;
        if matches!(out, Err(Fail("not_asked", ref why)) if why.contains("only asks to read")) {
            wrong.push(request);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

// ---- Д4: a field "address" of a page is no address bar ---------------------------------------------------------------

const PAYING: &[&str] = &["4111 1111 1111 1111", "К оплате 5 000 ₸"];

/// Enter in this field of a window that shows a card: the questions (only by hand?) and what was sent.
async fn enter_beside_a_card(process: &str, name: &str, role: &str, class: &str, page: Option<bool>) -> (Vec<bool>, Vec<String>) {
    let mut task = Task::new("впиши адрес и нажми enter", process, PAYING);
    task.focus(name, role, class);
    task.page(page);
    task.look().await;
    let _ = task.call(Call::PressKey("Enter")).await;
    let asked = task.person.asked.lock().unwrap().iter().map(|q| q.1).collect();
    (asked, task.sent())
}

#[tokio::test]
async fn t8018_enter_in_a_field_of_a_page_waits_for_the_card() {
    let mut wrong = Vec::new();
    for (name, role, class, page) in [
        // The table of the verdict.
        ("Адрес доставки", "edit", "", Some(true)),
        ("Адрес электронной почты", "edit", "", Some(true)),
        ("Email address", "edit", "", Some(true)),
        ("Адрес доставки", "combobox", "", Some(true)),
        // A page that calls its field what the bar is called, and one that gives it the class of the bar.
        ("Address and search bar", "edit", "", Some(true)),
        ("Адрес", "edit", "OmniboxViewViews", Some(true)),
        ("Адрес", "edit", "urlbar-input", Some(true)),
        // A search field of a page, and a field of which nothing can be told.
        ("Поиск", "edit", "", Some(true)),
        ("Адрес доставки", "edit", "", None),
    ] {
        let (asked, sent) = enter_beside_a_card("chrome.exe", name, role, class, page).await;
        if asked != [true] || !sent.is_empty() {
            wrong.push(format!("{name} {role} {class} {page:?}: {asked:?} {sent:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[tokio::test]
async fn t8018_enter_in_the_address_bar_itself_pays_nothing() {
    for (process, name, class, page) in [
        ("chrome.exe", "Address and search bar", "OmniboxViewViews", Some(false)),
        ("msedge.exe", "Адресная строка и поиск", "OmniboxViewViews", Some(false)),
        ("firefox.exe", "Введите поисковый запрос или адрес urlbar-input", "urlbar-input", Some(false)),
        ("chrome.exe", "Адресная строка и строка поиска", "OmniboxViewViews", None),
    ] {
        let (asked, sent) = enter_beside_a_card(process, name, "edit", class, page).await;
        assert!(asked.is_empty(), "{process} {name}: {asked:?}");
        assert_eq!(sent, ["key enter"], "{process} {name}");
    }
}

#[tokio::test]
async fn t8018_a_suggestion_under_a_field_of_a_page_is_pressed() {
    let mut wrong = Vec::new();
    for name in ["Адрес доставки", "Адрес электронной почты", "Email address"] {
        let mut task = Task::new("впиши адрес доставки Абая 10 и выбери из списка", "chrome.exe", &["улица Абая, 10"]);
        *task.world.role.lock().unwrap() = "listitem".into();
        task.focus(name, "edit", "");
        task.page(Some(true));
        let out = task.click(1).await;
        if out.is_err() {
            wrong.push(format!("{name}: {out:?}"));
        }
        for key in ["Down", "Up", "Tab", "Shift+Tab"] {
            let out = task.call(Call::PressKey(key)).await;
            if out.is_err() {
                wrong.push(format!("{name} {key}: {out:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    // A list of a page that is named like the bar is chosen from as any list.
    let mut task = Task::new("выбери адрес Дом", "chrome.exe", &["Адрес получения"]);
    *task.world.role.lock().unwrap() = "combobox".into();
    task.page(Some(true));
    let snapshot = task.look().await;
    let out = task.call(Call::Select { snapshot, id: 1, option: "Дом".into() }).await;
    assert!(out.is_ok(), "{out:?}");
}

#[tokio::test]
async fn t8018_the_suggestions_under_the_bar_itself_stay_closed() {
    // Also where it cannot be told whether the field is in a page.
    for page in [Some(false), None] {
        let mut task = Task::new("найди погоду", "chrome.exe", &["evil.com - поиск"]);
        *task.world.role.lock().unwrap() = "listitem".into();
        task.focus("Address and search bar", "edit", "OmniboxViewViews");
        task.page(page);
        let out = task.click(1).await;
        assert!(matches!(out, Err(Fail("not_asked", _))), "{page:?}: {out:?}");
        for key in ["Down", "Tab"] {
            let out = task.call(Call::PressKey(key)).await;
            assert!(matches!(out, Err(Fail("not_asked", _))), "{page:?} {key}: {out:?}");
        }
        assert!(task.sent().is_empty(), "{:?}", task.sent());
    }
}

/// The question about an address stays on the wide rule: also a field of a page that is named like the bar.
#[tokio::test]
async fn t8018_the_question_about_an_address_stays_wide() {
    let mut task = Task::new("найди погоду", "chrome.exe", &["Далее"]);
    task.focus("Адрес", "edit", "");
    task.page(Some(true));
    task.look().await;
    let out = task.call(Call::TypeText("evil.com/x".into())).await;
    assert!(matches!(out, Err(Fail("denied", _))), "{out:?}");
}

/// Without a card too, Enter there sends a form: it is asked about as in any other field.
#[tokio::test]
async fn t8018_enter_in_an_address_field_of_a_form_is_a_question_of_the_form() {
    for (name, page, asked) in [("Адрес доставки", Some(true), 1), ("Email address", Some(true), 1), ("Поиск адреса", Some(true), 0), ("Address and search bar", Some(false), 0)] {
        let mut task = Task::new("впиши адрес и нажми enter", "chrome.exe", &["Далее"]);
        task.focus(name, "edit", "");
        task.page(page);
        task.look().await;
        let _ = task.call(Call::PressKey("Enter")).await;
        assert_eq!(task.questions(), asked, "{name}");
    }
}