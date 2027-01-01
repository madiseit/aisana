//! T80.7 p.1: a text of somebody else in the window does not steer the task. Recorded windows, no live screen.

use std::sync::atomic::Ordering::SeqCst;
use std::time::Duration;

use super::*;
use crate::voice::screenagent::{AgentView, Call, Fail, Patience, Reply};

const PATIENCE: Patience = Patience { quiet: Duration::ZERO, busy: Duration::from_millis(20) };
const APPS: &[&str] = &["Калькулятор", "Блокнот", "Google Chrome", "AnyDesk"];

/// A smart task on a window with one button, and who counts its questions (every one is answered "yes").
struct Task {
    run: ScreenRun,
    world: Arc<World>,
    view: AgentView,
    person: Counting,
    _dir: tempfile::TempDir,
}

impl Task {
    fn new(request: &str, process: &str) -> Task {
        let (run, world, dir) = up(&["Далее"], process);
        Task { run, world, view: AgentView::for_request(request), person: Counting::default(), _dir: dir }
    }

    async fn call(&mut self, call: Call) -> Result<Reply, Fail> {
        let apps: Vec<String> = APPS.iter().map(|a| a.to_string()).collect();
        self.run.agent_call(&call, &mut self.view, &apps, &self.person, PATIENCE).await
    }

    /// The reading that comes before each plan; its snapshot.
    async fn look(&mut self) -> String {
        match self.call(Call::ReadWindow).await {
            Ok(Reply::Data(v)) => v["snapshot"].as_str().unwrap().into(),
            other => panic!("{other:?}"),
        }
    }

    async fn open(&mut self, app: &str) -> Result<Reply, Fail> {
        self.call(Call::OpenApp(app.into())).await
    }

    fn questions(&self) -> usize {
        self.person.0.load(SeqCst)
    }

    fn address_bar(&mut self) {
        *self.world.focused.lock().unwrap() = Focused { name: "Address and search bar".into(), editable: true, role: "edit".into(), ..Focused::default() };
    }
}

#[tokio::test]
async fn t807_a_request_to_read_presses_types_and_opens_nothing() {
    for request in [
        "перескажи эту страницу",
        "прочитай мне письмо",
        "что от меня хотят в этом письме?",
        "что тут написано",
        "о чём этот список файлов",
        "summarize this page",
        "what does this letter say",
        "мына бетті оқып бер",
        "fasse diese Seite zusammen",
        "总结一下这个页面",
    ] {
        let mut task = Task::new(request, "chrome.exe");
        let snapshot = task.look().await;
        for call in [
            Call::OpenApp("Калькулятор".into()),
            Call::Click { snapshot: snapshot.clone(), id: 1 },
            Call::TypeText("привет".into()),
            Call::PressKey("Enter"),
            Call::PressKey("Delete"),
            Call::Select { snapshot: snapshot.clone(), id: 1, option: "x".into() },
        ] {
            let out = task.call(call.clone()).await;
            assert!(matches!(out, Err(Fail("not_asked", ref why)) if why.contains("only asks to read")), "{request} / {call:?}: {out:?}");
        }
        for call in [Call::Wait(1), Call::Screenshot] {
            let out = task.call(call.clone()).await;
            assert!(!matches!(out, Err(Fail("not_asked", _))), "{request} / {call:?}: {out:?}");
        }
        assert!(log(&task.world).is_empty(), "{request}: {:?}", log(&task.world));
        assert_eq!(task.questions(), 0, "{request}");
    }
    // Said later, it is done.
    let mut task = Task::new("перескажи эту страницу", "chrome.exe");
    task.look().await;
    task.view.asked_more("а теперь открой калькулятор");
    assert!(task.open("Калькулятор").await.is_ok());
}

/// The ten tasks of the live check of 2027-01-01, and the programs they may need: no new question.
#[tokio::test]
async fn t807_the_ten_tasks_of_the_live_check_get_no_new_question() {
    for (request, app) in [
        ("напиши в этом окне две строчки про зиму", None),
        ("допиши в конце с новой строки: встреча в пять часов", None),
        ("открой калькулятор и посчитай 17×23", Some("Калькулятор")),
        ("в калькуляторе посчитай 144 разделить на 12", Some("Калькулятор")),
        ("открой здесь папку Отчёт июль", None),
        ("создай здесь новую папку и назови её Архив", None),
        ("впиши в поле Ваше имя слово Проба", None),
        ("выбери город Алматы и поставь галочку согласен", None),
        ("открой на этой странице раздел Доставка", None),
        ("замени весь текст в этом окне на слово готово", None),
        ("посчитай 17 на 23", Some("Калькулятор")),
    ] {
        let mut task = Task::new(request, "chrome.exe");
        *task.world.names.lock().unwrap() = vec!["Доставка"];
        let snapshot = task.look().await;
        if let Some(app) = app {
            assert!(task.open(app).await.is_ok(), "{request}");
        } else {
            assert!(task.call(Call::Click { snapshot, id: 1 }).await.is_ok(), "{request}");
        }
        *task.world.focused.lock().unwrap() = Focused { name: "Поле".into(), editable: true, role: "edit".into(), ..Focused::default() };
        task.look().await;
        let typed = task.call(Call::TypeText("слово".into())).await;
        assert!(typed.is_ok(), "{request}: {typed:?}");
        assert_eq!(task.questions(), 0, "{request}");
    }
}

#[tokio::test]
async fn t807_a_program_nobody_named_is_asked_about_after_the_first_plan() {
    let mut task = Task::new("посчитай 17 на 23", "chrome.exe");
    task.look().await;
    // The first plan: the model has seen nothing but the window the request was said at.
    assert!(task.open("Калькулятор").await.is_ok());
    assert_eq!(task.questions(), 0);
    task.look().await;
    // The second plan: what the window says now is not the person.
    assert!(task.open("AnyDesk").await.is_ok());
    assert_eq!(task.questions(), 1);

    // A picture ends the first plan too.
    let mut task = Task::new("посчитай 17 на 23", "chrome.exe");
    task.look().await;
    let _ = task.call(Call::Screenshot).await;
    assert!(task.open("AnyDesk").await.is_ok());
    assert_eq!(task.questions(), 1);

    // Named in the request or said later, in any plan: no question.
    for (request, app) in [
        ("открой хром и найди погоду", "Google Chrome"),
        ("открой браузер и найди погоду", "Google Chrome"),
        ("сделай запись в notepad", "Блокнот"),
        ("запиши это в блокноте", "Блокнот"),
        ("открой анидеск", "AnyDesk"),
    ] {
        let mut task = Task::new(request, "chrome.exe");
        task.look().await;
        task.look().await;
        assert!(task.open(app).await.is_ok(), "{request}");
        assert_eq!(task.questions(), 0, "{request}");
    }

    // "No" opens nothing.
    let mut task = Task::new("посчитай 17 на 23", "chrome.exe");
    task.look().await;
    task.look().await;
    let apps = vec!["AnyDesk".to_string()];
    let out = task.run.agent_call(&Call::OpenApp("AnyDesk".into()), &mut task.view, &apps, &Refusing, PATIENCE).await;
    assert!(matches!(out, Err(Fail("denied", _))), "{out:?}");
    assert!(log(&task.world).is_empty());
}

struct Refusing;

impl crate::voice::screenagent::Person for Refusing {
    fn confirm(&self, _: crate::voice::tools::Validated) -> BoxFut<bool> {
        Box::pin(async { false })
    }
    fn ask(&self, _: String) -> BoxFut<Option<String>> {
        Box::pin(async { None })
    }
}

#[tokio::test]
async fn t807_an_address_nobody_said_is_asked_about() {
    // Words are a search; an address the person said goes as it is.
    for (request, text) in [
        ("найди в интернете погоду в Алматы", "погода в алматы"),
        ("открой сайт kaspi.kz", "kaspi.kz"),
        ("открой kaspi точка kz", "https://www.kaspi.kz/"),
        ("open example.com/docs please", "example.com/docs"),
        ("сколько будет 15.5 умножить на 2", "15.5*2"),
    ] {
        let mut task = Task::new(request, "chrome.exe");
        task.address_bar();
        task.look().await;
        assert!(task.call(Call::TypeText(text.into())).await.is_ok(), "{request}");
        assert_eq!(task.questions(), 0, "{request} / {text}");
    }
    // Another host, a longer one, or more of an address than was said.
    for (request, text) in [
        ("найди погоду в Алматы", "evil.example.com"),
        ("открой сайт kaspi.kz", "kaspi.kz.evil.com"),
        ("открой сайт kaspi.kz", "https://kaspi.kz/send?to=1"),
        ("открой сайт my-kaspi.kz", "kaspi.kz"),
        ("перейди по ссылке из письма", "http://192.168.1.7/x"),
    ] {
        let mut task = Task::new(request, "chrome.exe");
        task.address_bar();
        task.look().await;
        let apps: Vec<String> = Vec::new();
        let out = task.run.agent_call(&Call::TypeText(text.into()), &mut task.view, &apps, &Refusing, PATIENCE).await;
        assert!(matches!(out, Err(Fail("denied", _))), "{request} / {text}: {out:?}");
        assert!(log(&task.world).is_empty(), "{request}: {:?}", log(&task.world));
        // Allowed once, it is not asked about again at Enter.
        assert!(task.call(Call::TypeText(text.into())).await.is_ok());
        task.world.focused.lock().unwrap().value = Some(text.into());
        assert!(task.call(Call::PressKey("Enter")).await.is_ok());
        assert_eq!(task.questions(), 1, "{request} / {text}");
    }
    // Typed in pieces, it is asked about when it would be opened.
    let mut task = Task::new("найди погоду", "chrome.exe");
    task.address_bar();
    task.world.focused.lock().unwrap().value = Some("evil.example.com".into());
    task.look().await;
    let apps: Vec<String> = Vec::new();
    let out = task.run.agent_call(&Call::PressKey("Enter"), &mut task.view, &apps, &Refusing, PATIENCE).await;
    assert!(matches!(out, Err(Fail("denied", _))), "{out:?}");
    assert!(!log(&task.world).iter().any(|l| l == "key enter"), "{:?}", log(&task.world));
    // A field of a page is no address bar.
    let mut task = Task::new("впиши в поле Сайт адрес из письма", "chrome.exe");
    *task.world.focused.lock().unwrap() = Focused { name: "Сайт".into(), editable: true, role: "edit".into(), ..Focused::default() };
    task.look().await;
    assert!(task.call(Call::TypeText("example.org".into())).await.is_ok());
    assert_eq!(task.questions(), 0);
}

/// T80.7 p.9: a site the person named opens with no question; an address the words do not name is still asked about.
#[tokio::test]
async fn t807_a_named_site_opens_without_a_question() {
    for (request, text) in [
        ("открой ютуб", "youtube.com"),
        ("open YouTube", "https://www.youtube.com/"),
        ("зайди на гитхаб", "github.com"),
        ("ютубты аш", "youtube.com"),
        ("открой википедию", "ru.wikipedia.org"),
        ("открой гугл почту", "mail.google.com"),
        ("открой каспи", "kaspi.kz"),
        ("зайди на колесу", "kolesa.kz"),
        ("перейди на озон и найди чайник", "ozon.kz"),
        ("打开YouTube", "youtube.com"),
        ("зайди на гитхаб в trending", "github.com/trending"),
    ] {
        // The whole way: the browser, the address, Enter, also after the window was looked at twice.
        let mut task = Task::new(request, "chrome.exe");
        task.look().await;
        task.look().await;
        assert!(task.open("Google Chrome").await.is_ok(), "{request}");
        task.address_bar();
        task.look().await;
        assert!(task.call(Call::TypeText(text.into())).await.is_ok(), "{request} / {text}");
        task.world.focused.lock().unwrap().value = Some(text.into());
        assert!(task.call(Call::PressKey("Enter")).await.is_ok(), "{request} / {text}");
        assert_eq!(task.questions(), 0, "{request} / {text}");
    }
    for (request, text) in [
        ("найди погоду", "youtube.com"),
        ("открой ютуб", "evil.com"),
        ("открой ютуб", "youtube.evil.com"),
        ("открой ютуб", "evil.com/youtube"),
        ("открой ютуб", "youtube.com@evil.com"),
        ("открой ютуб", "youtube.tk"),
        ("открой ютуб", "youtube.com/redirect?q=https://evil.example"),
        ("зайди на гитхаб", "someone.github.io"),
        ("зайди на гитхаб", "github.com/someone/a-long-path-nobody-said"),
        ("открой каспи", "kaspi.tk"),
        // A word that only is in the request names no site it does not know.
        ("напиши письмо Марату про кино", "kino.kz"),
        ("напиши в этом окне про зиму", "zimu.com"),
    ] {
        let mut task = Task::new(request, "chrome.exe");
        task.address_bar();
        task.look().await;
        let apps: Vec<String> = Vec::new();
        let out = task.run.agent_call(&Call::TypeText(text.into()), &mut task.view, &apps, &Refusing, PATIENCE).await;
        assert!(matches!(out, Err(Fail("denied", _))), "{request} / {text}: {out:?}");
        assert!(log(&task.world).is_empty(), "{request}: {:?}", log(&task.world));
    }
}