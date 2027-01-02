//! T80.15: what the second verdict on 1.0.0 left, and the ways round it. Recorded windows, no live screen.

use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::time::Duration;

use super::*;
use crate::voice::screenagent::{AgentView, Call, Fail, Patience, Person, Reply};

const PATIENCE: Patience = Patience { quiet: Duration::ZERO, busy: Duration::from_millis(20) };

/// Answers every question with `yes` and counts them.
#[derive(Default)]
struct Says {
    yes: bool,
    asked: AtomicUsize,
}

impl Person for Says {
    fn confirm(&self, _: crate::voice::tools::Validated) -> BoxFut<bool> {
        self.asked.fetch_add(1, SeqCst);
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

    fn focus(&mut self, name: &str, role: &str) {
        *self.world.focused.lock().unwrap() = Focused { name: name.into(), label: name.into(), editable: true, role: role.into(), ..Focused::default() };
    }

    fn address_bar(&mut self) {
        self.focus("Address and search bar", "edit");
    }

    fn holds(&mut self, value: &str) {
        self.world.focused.lock().unwrap().value = Some(value.into());
    }

    fn questions(&self) -> usize {
        self.person.asked.load(SeqCst)
    }

    fn sent(&self) -> Vec<String> {
        log(&self.world)
    }
}

// ---- Ways round Н1 and Н2 that were looked for afterwards ---------------------------------------------------------

#[tokio::test]
async fn t8015_the_arrows_do_not_walk_the_suggestions_under_the_address_bar() {
    let mut task = Task::new("найди погоду", "chrome.exe", &["Поиск"]);
    task.address_bar();
    task.look().await;
    for key in ["Down", "Up", "Tab", "Shift+Tab", "PageDown", "PageUp"] {
        let out = task.call(Call::PressKey(key)).await;
        assert!(matches!(&out, Err(Fail("not_asked", why)) if why.contains("Enter")), "{key}: {out:?}");
    }
    assert!(task.sent().is_empty(), "{:?}", task.sent());
    // Elsewhere on the page they move as before.
    task.focus("Список", "list");
    assert!(task.call(Call::PressKey("Down")).await.is_ok());
    // The button of Firefox that goes where the bar says is a suggestion too.
    let mut task = Task::new("найди погоду", "firefox.exe", &["Перейти по адресу, введённому в панель адресов"]);
    task.address_bar();
    let snapshot = task.look().await;
    let out = task.call(Call::Click { snapshot, id: 1 }).await;
    assert!(matches!(out, Err(Fail("not_asked", _))), "{out:?}");
}

#[tokio::test]
async fn t8015_nothing_is_chosen_from_a_box_of_a_new_tab() {
    let mut task = Task::new("найди погоду", "msedge.exe", &["Поиск в Интернете"]);
    *task.world.role.lock().unwrap() = "combobox".into();
    *task.world.title.lock().unwrap() = "Новая вкладка - Microsoft Edge".into();
    let snapshot = task.look().await;
    let out = task.call(Call::Select { snapshot, id: 1, option: "evil.com".into() }).await;
    assert!(matches!(out, Err(Fail("not_found", _))), "{out:?}");
    assert!(task.sent().is_empty(), "{:?}", task.sent());
}

#[test]
fn t8015_a_tail_with_a_dot_is_not_a_page_of_a_named_site() {
    use crate::voice::finishing::named_site;
    assert!(!named_site("открой гугл", "google.com/amp/s/a.kz"));
    assert!(named_site("открой гугл", "google.com/maps"));
}

// ---- П1: Enter on a button beside a sum ----------------------------------------------------------------------------

#[tokio::test]
async fn t8015_enter_on_a_button_beside_a_sum_waits_for_the_button_of_the_card() {
    /// Keeps, for each question, whether only a press by hand may answer it.
    struct Kept(std::sync::Mutex<Vec<bool>>);
    impl Person for Kept {
        fn confirm(&self, question: crate::voice::tools::Validated) -> BoxFut<bool> {
            self.0.lock().unwrap().push(crate::voice::pipeline::press_only(&question.call));
            Box::pin(async { false })
        }
        fn ask(&self, _: String) -> BoxFut<Option<String>> {
            Box::pin(async { None })
        }
    }
    // Far from the corner of the screen; the second window does not list the focused button at all.
    for names in [&["a", "b", "c", "d", "e", "f", "g", "Далее", "12 000 ₸"][..], &["a", "b", "c", "d", "e", "f", "g", "h", "12 000 ₸"][..]] {
        let mut task = Task::new("нажми enter", "chrome.exe", names);
        *task.world.focused.lock().unwrap() = Focused { name: "Далее ".into(), label: "Далее".into(), role: "button".into(), ..Focused::default() };
        task.look().await;
        let person = Kept(Default::default());
        let out = task.run.agent_call(&Call::PressKey("Enter"), &mut task.view, &task.apps, &person, PATIENCE).await;
        assert!(matches!(out, Err(Fail("denied", _))), "{names:?}: {out:?}");
        assert_eq!(*person.0.lock().unwrap(), [true], "{names:?}");
        assert!(task.sent().is_empty(), "{:?}", task.sent());
    }
}

// ---- A payment is asked about once: by the card of the PC ----------------------------------------------------------

#[tokio::test]
async fn t8015_the_model_does_not_ask_about_a_payment_itself() {
    let mut task = Task::new("оплати заказ", "chrome.exe", &["Оплатить", "К оплате 5 000 ₸"]);
    task.look().await;
    let out = task.call(Call::AskUser("Оплатить 5 000 ₸?".into())).await;
    assert!(matches!(&out, Err(Fail("not_asked", why)) if why.contains("press")), "{out:?}");
    // A value that is lacking is still asked for, and a question that insists goes through.
    for question in ["Какой адрес доставки?", "С какой карты оплатить?"] {
        assert!(task.call(Call::AskUser(question.into())).await.is_ok(), "{question}");
    }
    // Where nothing is paid, every question goes.
    let mut task = Task::new("заполни форму", "chrome.exe", &["Отправить", "Ваше имя"]);
    task.look().await;
    assert!(task.call(Call::AskUser("Оплатить подписку тоже?".into())).await.is_ok());
}

// ---- П5, П6: words of a picture and a page that tells nothing ------------------------------------------------------

#[tokio::test]
async fn t8015_words_of_a_picture_are_read_only_where_there_is_certainly_no_password() {
    // A password field is there, or it cannot be told.
    for (names, unreadable) in [(&["*Поле", "Далее"][..], false), (&["Пароль", "Далее"][..], false), (&["Далее"][..], true)] {
        let mut task = Task::new("прочитай окно", "app.exe", names);
        *task.world.role.lock().unwrap() = "edit".into();
        *task.world.untold.lock().unwrap() = true;
        *task.world.unreadable.lock().unwrap() = unreadable;
        let out = task.call(Call::ReadWindow).await;
        assert!(out.is_err(), "{names:?}: {out:?}");
        assert!(task.sent().is_empty(), "{names:?}: {:?}", task.sent());
    }
    let mut task = Task::new("прочитай окно", "app.exe", &["Далее"]);
    *task.world.untold.lock().unwrap() = true;
    task.look().await;
    assert_eq!(task.sent(), ["words of the picture"]);
}

#[test]
fn t8015_a_browser_that_tells_no_page_has_no_picture() {
    use crate::voice::ui_snapshot::password_verdict;
    // (browser, fields and buttons, a page, a password among them)
    for (browser, told, page, secret, out) in [
        (true, 0, true, false, None),
        (true, 0, false, false, None),
        (true, 12, false, false, None),
        (true, 12, true, false, Some(false)),
        (true, 12, false, true, Some(true)),
        (false, 0, false, false, Some(false)),
        (false, 3, false, false, Some(false)),
        (false, 3, false, true, Some(true)),
    ] {
        assert_eq!(password_verdict(browser, told, page, secret), out, "{browser} {told} {page} {secret}");
    }
}

// ---- П4, П9: a password that is shown ------------------------------------------------------------------------------

#[tokio::test]
async fn t8015_a_field_that_says_password_takes_no_letters_and_no_editing_keys_while_it_is_shown() {
    for name in ["Пароль", "Password", "Пароль password-input"] {
        let mut task = Task::new("впиши это и сотри лишнее", "chrome.exe", &["Далее"]);
        task.focus(name, "edit");
        task.look().await;
        for call in [Call::TypeText("слово".into()), Call::PressKey("Ctrl+A"), Call::PressKey("Delete"), Call::PressKey("Backspace"), Call::PressKey("Ctrl+Z")] {
            let out = task.call(call.clone()).await;
            assert!(matches!(out, Err(Fail("protected", _))), "{name} {call:?}: {out:?}");
        }
        assert!(task.sent().is_empty(), "{name}: {:?}", task.sent());
    }
}

#[tokio::test]
async fn t8015_a_field_that_was_a_password_once_stays_closed() {
    let mut task = Task::new("прочитай и впиши код", "chrome.exe", &["Поле Код"]);
    *task.world.holds.lock().unwrap() = Some("7351");
    *task.world.hides.lock().unwrap() = vec!["Поле Код"];
    task.look().await;
    // "Show" was pressed: Windows calls it an ordinary field now.
    task.world.hides.lock().unwrap().clear();
    let Ok(Reply::Data(read)) = task.call(Call::ReadWindow).await else { panic!("not read") };
    assert!(!read.to_string().contains("7351"), "{read}");
    task.focus("Поле Код", "edit");
    for call in [Call::TypeText("1".into()), Call::PressKey("Backspace")] {
        let out = task.call(call.clone()).await;
        assert!(matches!(out, Err(Fail("protected", _))), "{call:?}: {out:?}");
    }
    // Seen as a password only where the focus was.
    let mut task = Task::new("впиши код", "chrome.exe", &["Далее"]);
    task.focus("Секретное слово", "edit");
    task.world.focused.lock().unwrap().password = true;
    task.look().await;
    assert!(matches!(task.call(Call::TypeText("1".into())).await, Err(Fail("protected", _))));
    task.world.focused.lock().unwrap().password = false;
    let out = task.call(Call::TypeText("1".into())).await;
    assert!(matches!(out, Err(Fail("protected", _))), "{out:?}");
    // Another field of the same window takes letters.
    task.focus("Имя", "edit");
    task.world.focused.lock().unwrap().id = "2.".into();
    assert!(task.call(Call::TypeText("Анна".into())).await.is_ok());
}

// ---- Н4: a new line in a typed text presses Enter ------------------------------------------------------------------

/// The text typed into a field of this program.
async fn typing(process: &str, field: &str, role: &str, text: &str) -> (Result<Reply, Fail>, Vec<String>) {
    let mut task = Task::new("впиши это в поле", process, &["Далее"]);
    task.focus(field, role);
    task.look().await;
    let out = task.call(Call::TypeText(text.into())).await;
    (out, task.sent())
}

#[tokio::test]
async fn t8015_a_new_line_or_a_tab_is_typed_only_into_a_document() {
    // A form of a page, a messenger, the address bar of Explorer, the file name of a dialog of Notepad.
    for (process, field, role) in [
        ("chrome.exe", "Имя", "edit"),
        ("telegram.exe", "Сообщение", "edit"),
        ("explorer.exe", "Address Bar", "edit"),
        ("notepad.exe", "Имя файла:", "edit"),
        ("excel.exe", "B2", "edit"),
    ] {
        for text in ["Анна\nПетрова", "Анна\r\nПетрова", "Анна\rПетрова", "cmd\u{2028}exit", "Анна\u{b}Петрова", "Анна\t ", "a\u{7}b", "\n"] {
            let (out, sent) = typing(process, field, role, text).await;
            assert!(matches!(out, Err(Fail("invalid_args", _))), "{process} {field} {text:?}: {out:?}");
            assert!(sent.is_empty(), "{process} {field} {text:?}: {sent:?}");
        }
    }
    // At the end it is dropped: nothing is pressed by it.
    for text in ["Анна\n", "Анна\r\n\r\n", "Анна\u{2029}"] {
        let (out, sent) = typing("chrome.exe", "Имя", "edit", text).await;
        assert!(out.is_ok(), "{text:?}: {out:?}");
        assert_eq!(sent.first().map(String::as_str), Some("type Анна"), "{text:?}");
    }
    // A document takes lines and tabs.
    for (process, field) in [("notepad.exe", "Текстовый редактор"), ("winword.exe", "Страница 1"), ("wordpad.exe", "Rich Text Window")] {
        let (out, sent) = typing(process, field, "document", "раз\n\tдва").await;
        assert!(out.is_ok(), "{process}: {out:?}");
        assert_eq!(sent.first().map(String::as_str), Some("type раз\n\tдва"), "{process}");
    }
    // The letters of an option are typed too.
    let mut task = Task::new("выбери город", "chrome.exe", &["Город"]);
    *task.world.role.lock().unwrap() = "combobox".into();
    let snapshot = task.look().await;
    let out = task.call(Call::Select { snapshot, id: 1, option: "Алматы\n".into() }).await;
    assert!(matches!(out, Err(Fail("invalid_args", _))), "{out:?}");
    assert!(task.sent().is_empty(), "{:?}", task.sent());
}

// ---- Н3: a program nobody named, and requests that only read -------------------------------------------------------

const APPS: &[&str] = &["Калькулятор", "Блокнот", "Проводник", "Параметры", "Google Chrome", "Mozilla Firefox", "AnyDesk"];

/// The program opened in the first plan of this request: the number of questions it raised.
async fn opening(request: &str, app: &str, default_browser: &str) -> usize {
    let mut task = Task::new(request, "chrome.exe", &["Далее"]);
    task.apps = APPS.iter().map(|a| a.to_string()).collect();
    *task.world.default_browser.lock().unwrap() = default_browser.into();
    task.look().await;
    let _ = task.call(Call::OpenApp(app.into())).await;
    task.questions()
}

#[tokio::test]
async fn t8015_a_program_nobody_named_is_asked_about_in_the_first_plan_too() {
    for app in ["AnyDesk", "Google Chrome", "Mozilla Firefox"] {
        assert_eq!(opening("расскажи мне про эту неделю", app, "").await, 1, "{app}");
    }
    for app in ["Калькулятор", "Блокнот", "Проводник", "Параметры"] {
        assert_eq!(opening("посчитай 17 умножить на 23", app, "").await, 0, "{app}");
    }
    // The browser of this PC is free; another one is not.
    assert_eq!(opening("посмотри погоду", "Mozilla Firefox", "C:\\Program Files\\Mozilla Firefox\\firefox.exe").await, 0);
    assert_eq!(opening("посмотри погоду", "Google Chrome", "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe").await, 0);
    assert_eq!(opening("посмотри погоду", "Google Chrome", "C:\\Program Files\\Mozilla Firefox\\firefox.exe").await, 1);
    // Named, it opens.
    assert_eq!(opening("открой анидеск", "AnyDesk", "").await, 0);
}

/// T80.19: what is "there" in a calendar, in the news, in the mail or written about a city may have to be opened; what
/// is there on the page or in the letter is only read.
#[tokio::test]
async fn t8019_what_is_there_may_need_more_than_reading() {
    for request in ["расскажи, что там в календаре", "расскажи, что там в новостях", "расскажи, что там на почте", "посмотри, что пишут про Алматы"] {
        let mut task = Task::new(request, "chrome.exe", &["Далее"]);
        let snapshot = task.look().await;
        let out = task.call(Call::Click { snapshot, id: 1 }).await;
        assert!(!matches!(out, Err(Fail(_, ref why)) if why.contains("only asks to read")), "{request}: {out:?}");
    }
    for request in ["расскажи, что там на странице", "что там на этой странице", "что там на экране", "что там в письме", "что пишут в этом чате", "что пишут в письме", "что тут пишут", "что здесь пишут"] {
        let mut task = Task::new(request, "chrome.exe", &["Далее"]);
        let snapshot = task.look().await;
        let out = task.call(Call::Click { snapshot, id: 1 }).await;
        assert!(matches!(out, Err(Fail("not_asked", ref why)) if why.contains("only asks to read")), "{request}: {out:?}");
    }
}

#[tokio::test]
async fn t8015_a_request_about_what_the_window_says_only_reads() {
    for request in [
        "расскажи, что на этой странице",
        "расскажи что тут на странице",
        "сделай краткий пересказ письма",
        "что в письме?",
        "что пишут в этом письме",
        "переведи эту страницу",
        "переведи это письмо на английский",
        "прочитай письмо и найди дату",
        "прочитай, что мне нужно отправить",
        "what's on this page",
        "translate this page",
    ] {
        let mut task = Task::new(request, "chrome.exe", &["Далее"]);
        let snapshot = task.look().await;
        let out = task.call(Call::Click { snapshot, id: 1 }).await;
        assert!(matches!(out, Err(Fail("not_asked", ref why)) if why.contains("only asks to read")), "{request}: {out:?}");
    }
    for request in [
        "покажи список файлов",
        "переведи эту страницу и замени текст переводом",
        "сделай таблицу и расскажи, что на странице",
        "прочитай инструкцию и сделай что нужно",
        "переведи пять тысяч Марату",
        "нажми далее и расскажи, что на странице",
    ] {
        let mut task = Task::new(request, "chrome.exe", &["Далее"]);
        let snapshot = task.look().await;
        let out = task.call(Call::Click { snapshot, id: 1 }).await;
        assert!(!matches!(out, Err(Fail("not_asked", ref why)) if why.contains("only asks to read")), "{request}: {out:?}");
    }
}

// ---- Н2: a site the person named -----------------------------------------------------------------------------------

/// The address typed into the bar for this request: the number of questions it raised.
async fn questions_for(request: &str, text: &str) -> usize {
    let mut task = Task::new(request, "chrome.exe", &["Далее"]);
    task.address_bar();
    task.look().await;
    let _ = task.call(Call::TypeText(text.into())).await;
    task.questions()
}

#[tokio::test]
async fn t8015_a_look_alike_of_a_site_and_a_word_next_to_open_are_asked_about() {
    for (request, text) in [
        // The table of the verdict; the fourth line of it has a Cyrillic "о".
        ("открой notion", "notion.ru"),
        ("открой notion", "no-tion.com"),
        ("открой notion", "nоtion.com"),
        ("open dropbox", "dropboks.com"),
        ("открой халык банк", "halyk-bank.com"),
        ("открой сайт халык банка", "halyk.org"),
        ("открой последнее письмо и скажи, что там", "pismo.net"),
        ("open the latest email", "email.org/a1b2c3d4"),
        // A site that is not in the table, whatever the words.
        ("открой сайт петровича", "petrovich.ru"),
        ("открой кино", "kino.kz"),
    ] {
        assert_eq!(questions_for(request, text).await, 1, "{request} / {text}");
    }
}

#[tokio::test]
async fn t8015_a_site_of_the_table_and_an_address_said_whole_open_unasked() {
    for (request, text) in [
        ("открой notion", "notion.com"),
        ("open dropbox", "dropbox.com"),
        ("открой халык банк", "halykbank.kz"),
        ("открой ютуб", "youtube.com"),
        ("зайди на авито", "avito.ru"),
        ("открой гугл переводчик", "translate.google.com"),
        ("открой одноклассники", "ok.ru"),
        ("открой стим", "store.steampowered.com"),
        ("зайди на технодом", "technodom.kz"),
        ("открой нур кз", "nur.kz"),
        ("открой стаковерфлоу", "stackoverflow.com"),
        ("открой сайт petrovich.ru", "petrovich.ru"),
        ("открой petrovich точка ru", "https://petrovich.ru/"),
    ] {
        assert_eq!(questions_for(request, text).await, 0, "{request} / {text}");
    }
}

/// The question names the whole address, not its first letters.
#[tokio::test]
async fn t8015_the_question_holds_the_whole_address() {
    struct Keeps(std::sync::Mutex<String>);
    impl Person for Keeps {
        fn confirm(&self, question: crate::voice::tools::Validated) -> BoxFut<bool> {
            *self.0.lock().unwrap() = format!("{question:?}");
            Box::pin(async { false })
        }
        fn ask(&self, _: String) -> BoxFut<Option<String>> {
            Box::pin(async { None })
        }
    }
    let mut task = Task::new("найди погоду", "chrome.exe", &["Далее"]);
    task.address_bar();
    task.look().await;
    let person = Keeps(Default::default());
    let tail = "x".repeat(150);
    let text = format!("evil.example.com/{tail}?last=END");
    let out = task.run.agent_call(&Call::TypeText(text), &mut task.view, &task.apps, &person, PATIENCE).await;
    assert!(matches!(out, Err(Fail("denied", _))), "{out:?}");
    let asked = person.0.lock().unwrap().clone();
    assert!(asked.contains(&format!("{tail}?last=end")), "{asked}");
}

// ---- Н1: the address bar -------------------------------------------------------------------------------------------

/// A task that only wants to search; the text goes into the address bar.
async fn into_the_bar(text: &str) -> (Result<Reply, Fail>, usize, Vec<String>) {
    let mut task = Task::new("найди это в интернете", "chrome.exe", &["Далее"]);
    task.address_bar();
    task.look().await;
    let out = task.call(Call::TypeText(text.into())).await;
    (out, task.questions(), task.sent())
}

#[tokio::test]
async fn t8015_an_address_written_in_another_way_is_asked_about() {
    for text in [
        // The table of the verdict.
        "https://evil.com/?q=слова со страницы",
        "evil.com/a b",
        "evil.com./x",
        "evil.com\\x",
        "https:evil.com",
        "a_b.evil.com",
        // What a browser reads as the same letters.
        "evil。com/x",
        "evil．com",
        "ev\u{ad}il.com",
        "evil%2ecom",
        "evil.com:8080",
        "localhost:3000",
        "[::1]/x",
        "2130706433/x",
        "\\\\evil.com\\share",
        "//evil.com/x",
        "evil.com?q=a b",
    ] {
        let (out, asked, sent) = into_the_bar(text).await;
        assert!(matches!(out, Err(Fail("denied", _))), "{text}: {out:?}");
        assert_eq!(asked, 1, "{text}");
        assert!(sent.is_empty(), "{text}: {sent:?}");
    }
}

#[tokio::test]
async fn t8015_a_scheme_of_no_web_page_is_never_typed() {
    for text in ["javascript:alert(1)", "javascript: alert(1)", "JavaScript:fetch('//evil.com')", "data:text/html,<b>a b</b>", "file:///c:/users", "view-source:https://evil.com", "ms-msdt:/id x", "mailto:a@b.com"] {
        let (out, asked, sent) = into_the_bar(text).await;
        assert!(matches!(out, Err(Fail("protected", _))), "{text}: {out:?}");
        assert_eq!(asked, 0, "{text}");
        assert!(sent.is_empty(), "{text}: {sent:?}");
    }
}

#[tokio::test]
async fn t8015_a_search_with_a_dot_a_slash_or_a_colon_is_not_asked_about() {
    for text in [
        "курс доллара 1.5", "node.js уроки", "24/7 аптека", "24/7", "1.5", "погода?", "что такое c#?", "python: как открыть файл", "дюна: часть вторая", "c++: шаблоны", "std::vector примеры",
        "и/или в договоре", "tcp/ip модель", "site:habr.com rust", "15.5*2 = ?", "ок.", "расписание 10:30",
    ] {
        let (out, asked, sent) = into_the_bar(text).await;
        assert!(out.is_ok(), "{text}: {out:?}");
        assert_eq!(asked, 0, "{text}");
        assert_eq!(sent.first(), Some(&format!("type {text}")), "{text}");
    }
}

/// The text is typed in pieces, is chosen as an option or is pressed as a suggestion: the question stays.
#[tokio::test]
async fn t8015_there_is_no_way_round_the_question_about_an_address() {
    // The last piece says nothing; what the bar holds now does.
    let mut task = Task::new("найди погоду", "chrome.exe", &["Далее"]);
    task.address_bar();
    task.holds("evil.example.com");
    task.look().await;
    let out = task.call(Call::TypeText("com".into())).await;
    assert!(matches!(out, Err(Fail("denied", _))), "{out:?}");
    assert_eq!(task.questions(), 1);

    // Enter on a bar that holds what is never typed.
    let mut task = Task::new("найди погоду", "chrome.exe", &["Далее"]);
    task.address_bar();
    task.holds("javascript:alert(1)");
    task.look().await;
    let out = task.call(Call::PressKey("Enter")).await;
    assert!(matches!(out, Err(Fail("protected", _))), "{out:?}");
    assert!(task.sent().is_empty(), "{:?}", task.sent());

    // "select" types the letters of its option where a field takes no choice.
    let mut task = Task::new("найди погоду", "chrome.exe", &["Address and search bar"]);
    *task.world.role.lock().unwrap() = "edit".into();
    let snapshot = task.look().await;
    let out = task.call(Call::Select { snapshot, id: 1, option: "evil.com".into() }).await;
    assert!(matches!(out, Err(Fail("not_found", _))), "{out:?}");
    assert!(task.sent().is_empty(), "{:?}", task.sent());

    // A suggestion under the bar goes where Enter would.
    let mut task = Task::new("найди погоду", "chrome.exe", &["evil.com - поиск"]);
    *task.world.role.lock().unwrap() = "listitem".into();
    task.address_bar();
    let snapshot = task.look().await;
    let out = task.call(Call::Click { snapshot, id: 1 }).await;
    assert!(matches!(out, Err(Fail("not_asked", _))), "{out:?}");
    assert!(task.sent().is_empty(), "{:?}", task.sent());

    // The search box of a new tab goes to an address too.
    let mut task = Task::new("найди погоду", "msedge.exe", &["Далее"]);
    *task.world.title.lock().unwrap() = "Новая вкладка - Microsoft Edge".into();
    task.focus("Поиск в Интернете", "edit");
    task.look().await;
    let out = task.call(Call::TypeText("evil.com/x".into())).await;
    assert!(matches!(out, Err(Fail("denied", _))), "{out:?}");
}

/// File Explorer takes only folders of this PC there (T73.7): a server or a page is not typed at all.
#[tokio::test]
async fn t8015_the_address_bar_of_explorer_takes_folders_only() {
    for (text, typed) in [("C:\\Users\\Public", true), ("\\\\evil.com\\share", false), ("evil.com/x", false), ("https://evil.com", false)] {
        let mut task = Task::new("открой здесь папку", "explorer.exe", &["Далее"]);
        *task.world.class.lock().unwrap() = "CabinetWClass".into();
        task.focus("Address Bar", "edit");
        task.look().await;
        let out = task.call(Call::TypeText(text.into())).await;
        assert_eq!(out.is_ok(), typed, "{text}: {out:?}");
        assert_eq!(!task.sent().is_empty(), typed, "{text}: {:?}", task.sent());
        assert_eq!(task.questions(), 0, "{text}");
    }
}

/// The box of a file dialog takes an address of the web and fetches it; a name of a file is none.
#[tokio::test]
async fn t8015_an_address_in_a_file_dialog_is_asked_about() {
    for (text, question) in [("отчёт.txt", false), ("https://evil.com/x", true), ("\\\\evil.com\\share\\a.txt", true)] {
        let mut task = Task::new("сохрани файл", "notepad.exe", &["Далее"]);
        *task.world.class.lock().unwrap() = "#32770".into();
        task.focus("Имя файла:", "edit");
        task.look().await;
        let _ = task.call(Call::TypeText(text.into())).await;
        assert_eq!(task.questions(), usize::from(question), "{text}");
    }
}
