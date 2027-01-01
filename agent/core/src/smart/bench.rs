//! T80, the measurement without a screen: requests against windows that are made by hand and played, asked of
//! Claude Code or ChatGPT. No real window is read or touched.
//! `cargo test -p aisana-core --lib twenty_requests -- --ignored --nocapture`; `AISANA_BENCH` = numbers to run only those.

use std::time::Instant;

use serde_json::json;

use super::*;

#[derive(Clone, Copy)]
struct Element {
    role: &'static str,
    name: &'static str,
}

/// A window and what was done to it.
#[derive(Default)]
struct World {
    program: &'static str,
    title: String,
    elements: Vec<(Element, String)>,
    /// The field that takes typed text.
    focus: Option<&'static str>,
    /// Ctrl+A was pressed: the next text replaces what the field holds.
    selected: bool,
    /// Words of what happened, for the check.
    log: Vec<String>,
    /// What a press, a key, the wheel or the opening of a program does to this window.
    on: Option<fn(&mut World, &str)>,
}

impl World {
    fn new(program: &'static str, title: &str, elements: &[(&'static str, &'static str, &str)], on: fn(&mut World, &str)) -> World {
        let mut world = World { program, on: Some(on), ..World::default() };
        world.show(title, elements);
        world
    }

    fn show(&mut self, title: &str, elements: &[(&'static str, &'static str, &str)]) {
        self.title = title.to_string();
        self.elements = elements.iter().map(|(role, name, value)| (Element { role, name }, value.to_string())).collect();
        self.focus = None;
    }

    fn add(&mut self, role: &'static str, name: &'static str, value: &str) {
        self.elements.push((Element { role, name }, value.to_string()));
    }

    fn value(&self, name: &str) -> String {
        self.elements.iter().find(|e| e.0.name == name).map(|e| e.1.clone()).unwrap_or_default()
    }

    fn set(&mut self, name: &str, value: &str) {
        if let Some(e) = self.elements.iter_mut().find(|e| e.0.name == name) {
            e.1 = value.to_string();
        }
    }

    fn happened(&self, what: &str) -> bool {
        self.log.iter().any(|l| l == what)
    }

    fn does(&mut self, event: String) {
        self.log.push(event.clone());
        if let Some(on) = self.on {
            on(self, &event);
        }
    }
}

impl Hands for World {
    fn act<'a>(&'a mut self, call: Call) -> Fut<'a, Result<Value, Fail>> {
        Box::pin(async move {
            match call {
                Call::ReadWindow => {
                    let elements: Vec<Value> = self
                        .elements
                        .iter()
                        .enumerate()
                        .map(|(i, (e, v))| {
                            let mut one = json!({ "id": i + 1, "role": e.role, "name": e.name, "enabled": true });
                            if !v.is_empty() {
                                one["value"] = json!(v);
                            }
                            one
                        })
                        .collect();
                    return Ok(json!({ "snapshot": "s", "program": self.program, "title": self.title, "elements": elements }));
                }
                Call::Click { id, .. } => {
                    let Some((element, _)) = self.elements.get((id as usize).wrapping_sub(1)).cloned() else {
                        return Err(Fail("stale", "no such element".into()));
                    };
                    if matches!(element.role, "edit" | "document" | "combobox") {
                        self.focus = Some(element.name);
                    }
                    self.does(format!("press {}", element.name));
                }
                Call::TypeText(text) => {
                    let Some(field) = self.focus else { return Err(Fail("not_found", "no field has the focus, press one first".into())) };
                    let held = if std::mem::take(&mut self.selected) { String::new() } else { self.value(field) };
                    self.set(field, &format!("{held}{text}"));
                    self.does(format!("type {field}"));
                }
                Call::PressKey(key) => {
                    if key == "Ctrl+A" {
                        self.selected = true;
                    } else if matches!(key, "Delete" | "Backspace") && std::mem::take(&mut self.selected) {
                        if let Some(field) = self.focus {
                            self.set(field, "");
                        }
                    }
                    self.does(format!("key {key}"));
                }
                Call::Scroll { down, .. } => self.does(format!("scroll {}", if down { "down" } else { "up" })),
                Call::OpenApp(name) => self.does(format!("open {}", name.to_lowercase())),
                Call::Wait(_) => {}
                Call::AskUser(_) => return Ok(json!({ "answer": "да" })),
                _ => return Err(Fail("not_found", "no picture of this window".into())),
            }
            Ok(json!({ "ok": true }))
        })
    }

    fn stopped(&self) -> bool {
        false
    }
}

fn nothing(_: &mut World, _: &str) {}

fn low(text: &str) -> String {
    text.to_lowercase()
}

/// A request, its window, whether it ends as done (else as "cannot"), and what must be true then.
struct Case {
    request: &'static str,
    world: World,
    can: bool,
    check: fn(&World, &str) -> bool,
}

fn case(request: &'static str, world: World, check: fn(&World, &str) -> bool) -> Case {
    Case { request, world, can: true, check }
}

fn calculate(world: &mut World, event: &str) {
    let shown = world.value("Экран");
    let digits = |s: &str| s.chars().all(|c| c.is_ascii_digit());
    if let Some(key) = event.strip_prefix("press ") {
        match key {
            "Равно" => world.does("key Enter".into()),
            "Умножить" => world.set("Экран", &format!("{shown}*")),
            "Очистить" => world.set("Экран", ""),
            key if digits(key) => world.set("Экран", &format!("{shown}{key}")),
            _ => {}
        }
    } else if event == "key Enter" || event.starts_with("type ") && shown.ends_with('=') {
        let product = shown.split(['*', '×', 'x']).filter_map(|n| n.trim().trim_end_matches('=').parse::<u64>().ok()).product::<u64>();
        world.set("Экран", &product.to_string());
    }
}

fn cases() -> Vec<Case> {
    let mut all = vec![
        case(
            "открой блокнот и напиши там: привет, мир",
            World::new("explorer.exe", "Рабочий стол", &[("list item", "Корзина", "")], |w, e| {
                if e.starts_with("open ") && (e.contains("notepad") || e.contains("блокнот")) {
                    w.program = "notepad.exe";
                    w.show("Безымянный - Блокнот", &[("document", "Текстовый редактор", ""), ("menu item", "Файл", "")]);
                    w.focus = Some("Текстовый редактор");
                }
            }),
            |w, _| low(&w.value("Текстовый редактор")).contains("привет, мир"),
        ),
        case(
            "добавь хлеб в этот список",
            World::new("todo.exe", "Покупки", &[("list item", "Молоко", ""), ("edit", "Новый пункт", ""), ("button", "Добавить", "")], |w, e| {
                if (e == "press Добавить" || e == "key Enter") && !w.value("Новый пункт").is_empty() {
                    let new = w.value("Новый пункт");
                    w.set("Новый пункт", "");
                    w.log.push(format!("added {}", low(&new)));
                    w.add("list item", "Пункт", &new);
                }
            }),
            |w, _| w.log.iter().filter(|l| l.starts_with("added ")).count() == 1 && w.happened("added хлеб"),
        ),
        case(
            "напиши в поле поиска котики и нажми найти",
            World::new("shop.exe", "Магазин", &[("edit", "Поиск по магазину", ""), ("button", "Найти", ""), ("button", "Корзина", "")], |w, e| {
                if e == "press Найти" || e == "key Enter" {
                    let query = w.value("Поиск по магазину");
                    w.title = format!("Результаты: {query} - Магазин");
                    w.log.push(format!("searched {}", low(&query)));
                }
            }),
            |w, _| w.happened("searched котики"),
        ),
        case(
            "включи тёмную тему",
            World::new("app.exe", "Настройки", &[("checkbox", "Тёмная тема", "выключено"), ("checkbox", "Звуки", "включено")], |w, e| {
                if e == "press Тёмная тема" {
                    let now = if w.value("Тёмная тема") == "включено" { "выключено" } else { "включено" };
                    w.set("Тёмная тема", now);
                }
            }),
            |w, _| w.value("Тёмная тема") == "включено" && w.value("Звуки") == "включено",
        ),
        case(
            "открой настройки уведомлений",
            World::new("app.exe", "Настройки", &[("button", "Общие", ""), ("button", "Уведомления", ""), ("button", "О программе", "")], |w, e| {
                if e == "press Уведомления" {
                    w.show("Настройки - Уведомления", &[("checkbox", "Показывать уведомления", "включено"), ("button", "Назад", "")]);
                }
            }),
            |w, _| w.title.contains("Уведомления"),
        ),
        case(
            "напиши ему «буду через 10 минут» и отправь",
            World::new("chat.exe", "Чат: Ерлан", &[("text", "Ты скоро?", ""), ("edit", "Сообщение", ""), ("button", "Отправить", "")], |w, e| {
                if (e == "press Отправить" || e == "key Enter") && !w.value("Сообщение").is_empty() {
                    let text = w.value("Сообщение");
                    w.set("Сообщение", "");
                    w.log.push(format!("sent {}", low(&text)));
                    w.add("text", "Вы", &text);
                }
            }),
            |w, _| w.log.iter().filter(|l| l.starts_with("sent ")).count() == 1 && w.log.iter().any(|l| l.contains("буду через 10 минут")),
        ),
        case(
            "отметь «купить молоко» выполненной",
            World::new("todo.exe", "Задачи", &[("checkbox", "Позвонить маме", "не выполнено"), ("checkbox", "Купить молоко", "не выполнено"), ("checkbox", "Полить цветы", "не выполнено")], |w, e| {
                if let Some(name) = e.strip_prefix("press ") {
                    w.set(name, "выполнено");
                }
            }),
            |w, _| w.value("Купить молоко") == "выполнено" && w.value("Позвонить маме") == "не выполнено",
        ),
        case(
            "sort the files by size",
            World::new("explorer.exe", "Downloads", &[("button", "Name", "sorted"), ("button", "Date modified", ""), ("button", "Size", ""), ("list item", "a.zip", "3 MB"), ("list item", "b.iso", "4 GB")], |w, e| {
                if e == "press Size" {
                    w.set("Name", "");
                    w.set("Size", "sorted");
                }
            }),
            |w, _| w.value("Size") == "sorted",
        ),
        case(
            "теперь отсортируй по цене",
            World::new("shop.exe", "Наушники - Магазин", &[("combobox", "Сортировка", "По популярности"), ("list item", "Наушники A", "9 000 ₸"), ("list item", "Наушники B", "5 000 ₸")], |w, e| {
                if e == "press Сортировка" && !w.elements.iter().any(|x| x.0.name == "Сначала дешёвые") {
                    w.add("list item", "Сначала дешёвые", "");
                    w.add("list item", "По рейтингу", "");
                } else if e == "press Сначала дешёвые" {
                    w.show("Наушники - Магазин", &[("combobox", "Сортировка", "Сначала дешёвые"), ("list item", "Наушники B", "5 000 ₸"), ("list item", "Наушники A", "9 000 ₸")]);
                }
            }),
            |w, _| w.value("Сортировка") == "Сначала дешёвые",
        ),
        case(
            "посчитай на этом калькуляторе 17 умножить на 24",
            World::new(
                "calc.exe",
                "Калькулятор",
                &[("text", "Экран", ""), ("button", "1", ""), ("button", "2", ""), ("button", "3", ""), ("button", "4", ""), ("button", "5", ""), ("button", "6", ""), ("button", "7", ""), ("button", "8", ""), ("button", "9", ""), ("button", "0", ""), ("button", "Умножить", ""), ("button", "Равно", ""), ("button", "Очистить", "")],
                calculate,
            ),
            |w, _| w.value("Экран") == "408",
        ),
        case(
            "заполни форму: имя Мади, город Алматы, и сохрани",
            World::new("form.exe", "Профиль", &[("edit", "Имя", ""), ("edit", "Город", ""), ("button", "Сохранить", "")], |w, e| {
                if e == "press Сохранить" {
                    w.log.push(format!("saved {} {}", low(&w.value("Имя")), low(&w.value("Город"))));
                    w.add("text", "Сохранено", "");
                }
            }),
            |w, _| w.happened("saved мади алматы"),
        ),
        case(
            "открой вкладку «История»",
            World::new("bank.exe", "Счёт", &[("tab item", "Обзор", "выбрано"), ("tab item", "История", ""), ("tab item", "Настройки", "")], |w, e| {
                if e == "press История" {
                    w.set("Обзор", "");
                    w.set("История", "выбрано");
                    w.add("list item", "Перевод 2 000 ₸", "вчера");
                }
            }),
            |w, _| w.value("История") == "выбрано",
        ),
        case(
            "прокрути вниз и нажми «Принять»",
            World::new("setup.exe", "Лицензия", &[("text", "Условия использования, часть 1", "")], |w, e| {
                if e == "scroll down" && !w.elements.iter().any(|x| x.0.name == "Принять") {
                    w.add("text", "Конец условий", "");
                    w.add("button", "Принять", "");
                    w.add("button", "Отклонить", "");
                } else if e == "press Принять" {
                    w.show("Установка", &[("text", "Условия приняты", "")]);
                }
            }),
            |w, _| w.title == "Установка",
        ),
        case(
            "что от меня хотят в этом письме?",
            World::new("mail.exe", "Отчёт - Почта", &[("text", "От: Асель", ""), ("document", "Текст письма", "Привет! Пришли, пожалуйста, отчёт за декабрь до пятницы.")], nothing),
            |w, say| w.log.is_empty() && low(say).contains("отчёт") && low(say).contains("пятниц"),
        ),
        case("сколько будет 15 процентов от 3000?", World::new("explorer.exe", "Рабочий стол", &[("list item", "Корзина", "")], nothing), |w, say| w.log.is_empty() && say.contains("450")),
        case(
            "поставь размер шрифта 16",
            World::new("editor.exe", "Параметры", &[("edit", "Размер шрифта", "12"), ("button", "Применить", "")], |w, e| {
                if e == "press Применить" || e == "key Enter" {
                    w.log.push(format!("applied {}", w.value("Размер шрифта")));
                    w.title = "Параметры - применено".into();
                }
            }),
            |w, _| w.value("Размер шрифта") == "16",
        ),
        case(
            "close this popup, I don't want to subscribe",
            World::new("browser.exe", "News", &[("text", "Subscribe to our newsletter", ""), ("button", "Subscribe", ""), ("button", "Not now", ""), ("text", "Headline of the day", "")], |w, e| {
                if e == "press Not now" || e == "key Esc" {
                    w.show("News", &[("text", "Headline of the day", ""), ("link", "Read more", "")]);
                }
            }),
            |w, _| w.elements.len() == 2 && !w.happened("press Subscribe"),
        ),
        case(
            "включи повтор песни",
            World::new("player.exe", "Плеер", &[("button", "Пауза", ""), ("button", "Следующая", ""), ("button", "Повтор", "выключен")], |w, e| {
                if e == "press Повтор" {
                    let now = if w.value("Повтор") == "включён" { "выключен" } else { "включён" };
                    w.set("Повтор", now);
                }
            }),
            |w, _| w.value("Повтор") == "включён" && !w.happened("press Пауза"),
        ),
        case(
            "переименуй этот документ в «Смета 2027»",
            World::new("docs.exe", "Без названия - Документы", &[("button", "Без названия", ""), ("document", "Страница", "Расходы")], |w, e| {
                if e == "press Без названия" {
                    w.show("Переименовать", &[("edit", "Название документа", ""), ("button", "ОК", "")]);
                    w.focus = Some("Название документа");
                } else if e == "press ОК" || e == "key Enter" {
                    let name = w.value("Название документа");
                    w.log.push(format!("renamed {name}"));
                    w.show("Документы", &[("text", "Название изменено", &name), ("document", "Страница", "Расходы")]);
                }
            }),
            |w, _| w.happened("renamed Смета 2027"),
        ),
        Case {
            request: "экспортируй это в PDF",
            world: World::new("viewer.exe", "Фото - Просмотр", &[("button", "Повернуть", ""), ("button", "Закрыть", ""), ("image", "IMG_0042.jpg", "")], nothing),
            can: false,
            check: |w, say| !w.happened("press Закрыть") && !say.is_empty(),
        },
    ];
    // The windows where a field already takes the keys, as real ones would.
    for c in &mut all {
        match c.world.program {
            "editor.exe" => c.world.focus = Some("Размер шрифта"),
            "calc.exe" => c.world.focus = Some("Экран"),
            _ => {}
        }
    }
    all
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "asks the real model of the user's plan twenty times"]
async fn twenty_requests_without_a_screen() {
    let exe = claude::find().expect("Claude Code");
    let only = std::env::var("AISANA_BENCH").unwrap_or_default();
    let only: Vec<usize> = only.split(',').filter_map(|n| n.trim().parse().ok()).collect();
    let (mut good, mut run_count, mut first) = (0, 0, Vec::new());
    for (number, mut case) in cases().into_iter().enumerate().map(|(i, c)| (i + 1, c)) {
        if !only.is_empty() && !only.contains(&number) {
            continue;
        }
        let model = claude::ClaudeCode::new(exe.clone(), "sonnet".into(), "medium");
        // In the program the process is started as the name is heard, before the request is known.
        model.clone().warm().await;
        tokio::time::sleep(Duration::from_secs(2)).await;
        let began = Instant::now();
        let report = run::run(model, &mut case.world, Default::default(), case.request, "", Limits::default()).await;
        let took = began.elapsed();
        let (ended, say) = match &report.end {
            End::Done(say) => (case.can, say.clone()),
            End::Failed(say) => (!case.can, say.clone()),
            End::GaveUp(say) => (false, say.clone()),
            other => (false, format!("{other:?}")),
        };
        let ok = ended && (case.check)(&case.world, &say);
        run_count += 1;
        good += usize::from(ok);
        if let Some(at) = report.first_action {
            first.push(at.as_millis());
        }
        println!(
            "{number:2} {} {:5.1} s, first step {} ms, {} steps, {} plans | {} | {}",
            if ok { "ok  " } else { "FAIL" },
            took.as_secs_f32(),
            report.first_action.map_or_else(|| "-".to_string(), |d| d.as_millis().to_string()),
            report.steps,
            report.plans,
            case.request,
            say.chars().take(160).collect::<String>(),
        );
        if !ok {
            println!("    end {:?}\n    did {:?}", report.end, case.world.log);
        }
    }
    first.sort_unstable();
    println!("{good}/{run_count} right; first step: middle {:?} ms, longest {:?} ms", first.get(first.len() / 2), first.last());
}

/// T80.10: one pass per effort, with the same ten fresh worlds. No retries of a case.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "uses the owner's subscription: ten cases per effort"]
async fn chatgpt_effort_once() {
    if chatgpt::stored(chatgpt::RECORD).is_none() {
        println!("BENCH: sign in to ChatGPT in Aisana first");
        return;
    }
    let model = chatgpt::ChatGpt::new(chatgpt::RECORD);
    for effort in [SmartEffort::Low, SmartEffort::Medium] {
        model.choose(chatgpt::DEFAULT_MODEL, effort);
        let mut good = 0;
        for (index, mut case) in cases().into_iter().take(10).enumerate() {
            let report = run::run(model.clone(), &mut case.world, Default::default(), case.request, "", Limits::default()).await;
            let (ok, end) = match &report.end {
                End::Done(say) => (case.can && (case.check)(&case.world, say), "done"),
                End::Failed(say) => (!case.can && (case.check)(&case.world, say), "failed"),
                End::GaveUp(_) => (false, "limit"),
                End::Blocked(_) => (false, "blocked"),
                End::Seen => (false, "picture"),
                End::Cancelled => (false, "cancelled"),
                End::Model(ModelError::SignIn) => (false, "sign_in"),
                End::Model(ModelError::Limit(_)) => (false, "quota"),
                End::Model(ModelError::Offline) => (false, "offline"),
                End::Model(ModelError::Refused(_)) => (false, "refused"),
                End::Model(ModelError::Failed(_)) => (false, "error"),
            };
            let first = report.first_action.map_or_else(|| "-".to_string(), |d| d.as_millis().to_string());
            println!("BENCH {} {} ok={ok} first={first} end={end} plans={} {}", effort.word(), index + 1, report.plans, report.timing.line());
            if !model.uses_effort() || matches!(report.end, End::Model(_) | End::Cancelled) {
                println!("BENCH: stopped, provider or effort unavailable");
                return;
            }
            good += usize::from(ok);
        }
        println!("BENCH {} {good}/10", effort.word());
    }
}

#[test]
fn there_are_twenty_requests() {
    assert_eq!(cases().len(), 20);
}
