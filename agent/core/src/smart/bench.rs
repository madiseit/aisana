//! T80, the measurement without a screen: requests against windows that are made by hand and played, asked of
//! Claude Code or ChatGPT. No real window is read or touched.
//! Use --ignored --nocapture and redirect the complete output to a file. AISANA_BENCH filters Claude cases.
//! The medium probe limits calls to the model, including the final summary.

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
    snapshot: u64,
    needs_read: bool,
    typed: String,
    trace: Vec<String>,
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
        self.selected = false;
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

impl World {
    fn read(&mut self) -> Value {
        self.snapshot += 1;
        self.needs_read = false;
        let elements: Vec<Value> = self.elements.iter().enumerate().map(|(i, (e, value))| {
            let mut one = json!({ "id": i + 1, "role": e.role, "name": e.name, "enabled": true });
            if !value.is_empty() {
                match e.role {
                    "edit" | "document" | "combobox" | "checkbox" | "radiobutton" => one["value"] = json!(value),
                    "text" | "listitem" => one["name"] = json!(format!("{} {value}", e.name).trim()),
                    _ => {}
                }
            }
            one
        }).collect();
        json!({ "snapshot": self.snapshot.to_string(), "program": self.program, "title": self.title, "elements": elements, "truncated": false })
    }

    fn element(&self, snapshot: &str, id: u32) -> Result<Element, Fail> {
        if snapshot != self.snapshot.to_string() {
            return Err(Fail("stale", "read the window first".into()));
        }
        self.elements.get((id as usize).wrapping_sub(1)).map(|(e, _)| *e).ok_or(Fail("not_found", "no such element".into()))
    }

    fn step(&mut self, call: Call) -> Result<Value, Fail> {
        if (self.snapshot == 0 || self.needs_read) && !matches!(call, Call::ReadWindow | Call::OpenApp(_) | Call::AskUser(_) | Call::Wait(_)) {
            return Err(Fail("stale", "read the window first".into()));
        }
        let checked = match call {
            Call::ReadWindow => return Ok(self.read()),
            Call::Click { id, snapshot } => {
                let element = self.element(&snapshot, id)?;
                if matches!(element.role, "edit" | "document" | "combobox") {
                    self.focus = Some(element.name);
                }
                self.does(format!("press {}", element.name));
                let state = self.value(element.name);
                if matches!(element.role, "checkbox" | "radiobutton") && !state.is_empty() {
                    Some(format!("\"{}\" is {state} now", element.name))
                } else {
                    None
                }
            }
            Call::Select { id, snapshot, option } => {
                let element = self.element(&snapshot, id)?;
                if element.role != "combobox" {
                    return Err(Fail("not_found", "not a drop-down list".into()));
                }
                self.does(format!("select {option}"));
                let shown = self.value(element.name);
                if !low(&shown).replace('ё', "е").contains(&low(&option).replace('ё', "е")) {
                    return Err(Fail("not_found", format!("the list still shows \"{shown}\", not \"{option}\"")));
                }
                return Ok(json!({ "ok": true, "shows": shown, "checked": format!("the list shows \"{shown}\"") }));
            }
            Call::TypeText(text) => {
                let Some(field) = self.focus else { return Err(Fail("not_found", "no text field has the focus; click one first".into())) };
                let held = if std::mem::take(&mut self.selected) { String::new() } else { self.value(field) };
                self.set(field, &format!("{held}{text}"));
                self.does(format!("type {field}"));
                self.typed = text;
                (self.value(field).trim_end_matches(['\r', '\n']) == self.typed.trim_end_matches(['\r', '\n']))
                    .then(|| "the field holds the typed text".into())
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
                let name = self.typed.trim();
                if matches!(key, "Delete" | "Backspace") && self.focus.is_some_and(|field| self.value(field).is_empty()) {
                    Some("the field is empty now".into())
                } else if key == "Enter" && !name.is_empty() && self.elements.iter().any(|(e, value)| matches!(e.role, "listitem" | "treeitem" | "link") && (e.name == name || e.name.is_empty() && value == name)) {
                    Some(format!("the window now lists \"{name}\""))
                } else {
                    None
                }
            }
            Call::Scroll { down, .. } => {
                self.does(format!("scroll {}", if down { "down" } else { "up" }));
                None
            }
            Call::OpenApp(name) => {
                let apps = ["Блокнот", "Калькулятор", "Проводник"].map(String::from);
                let app = crate::voice::screenagent::program_named(&apps, &name).ok_or(Fail("not_found", "no such program is installed".into()))?;
                self.does(format!("open {}", low(app)));
                self.needs_read = true;
                None
            }
            Call::Wait(_) => None,
            Call::AskUser(_) => return Ok(json!({ "answer": "да" })),
            _ => return Err(Fail("not_found", "no picture of this window".into())),
        };
        Ok(match checked {
            Some(words) => json!({ "ok": true, "checked": words }),
            None => json!({ "ok": true }),
        })
    }
}

impl Hands for World {
    fn act<'a>(&'a mut self, call: Call) -> Fut<'a, Result<Value, Fail>> {
        Box::pin(async move {
            let step = format!("{call:?}");
            let result = self.step(call);
            self.trace.push(format!("{step} -> {result:?}"));
            result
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
            World::new("explorer.exe", "Рабочий стол", &[("listitem", "Корзина", "")], |w, e| {
                if e.starts_with("open ") && (e.contains("notepad") || e.contains("блокнот")) {
                    w.program = "notepad.exe";
                    w.show("Безымянный - Блокнот", &[("document", "Текстовый редактор", ""), ("menuitem", "Файл", "")]);
                    w.focus = Some("Текстовый редактор");
                }
            }),
            |w, _| low(&w.value("Текстовый редактор")).contains("привет, мир"),
        ),
        case(
            "добавь хлеб в этот список",
            World::new("todo.exe", "Покупки", &[("listitem", "Молоко", ""), ("edit", "Новый пункт", ""), ("button", "Добавить", "")], |w, e| {
                if (e == "press Добавить" || e == "key Enter") && !w.value("Новый пункт").is_empty() {
                    let new = w.value("Новый пункт");
                    w.set("Новый пункт", "");
                    w.log.push(format!("added {}", low(&new)));
                    w.add("listitem", "", &new);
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
            World::new("app.exe", "Настройки", &[("checkbox", "Тёмная тема", "off"), ("checkbox", "Звуки", "on")], |w, e| {
                if e == "press Тёмная тема" {
                    let now = if w.value("Тёмная тема") == "on" { "off" } else { "on" };
                    w.set("Тёмная тема", now);
                }
            }),
            |w, _| w.value("Тёмная тема") == "on" && w.value("Звуки") == "on",
        ),
        case(
            "открой настройки уведомлений",
            World::new("app.exe", "Настройки", &[("button", "Общие", ""), ("button", "Уведомления", ""), ("button", "О программе", "")], |w, e| {
                if e == "press Уведомления" {
                    w.show("Настройки - Уведомления", &[("checkbox", "Показывать уведомления", "on"), ("button", "Назад", "")]);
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
            World::new("todo.exe", "Задачи", &[("checkbox", "Позвонить маме", "off"), ("checkbox", "Купить молоко", "off"), ("checkbox", "Полить цветы", "off")], |w, e| {
                if let Some(name) = e.strip_prefix("press ") {
                    w.set(name, "on");
                }
            }),
            |w, _| w.value("Купить молоко") == "on" && w.value("Позвонить маме") == "off",
        ),
        case(
            "sort the files by size",
            World::new("explorer.exe", "Downloads", &[("button", "Name", "sorted"), ("button", "Date modified", ""), ("button", "Size", ""), ("listitem", "a.zip", "3 MB"), ("listitem", "b.iso", "4 GB")], |w, e| {
                if e == "press Size" {
                    w.set("Name", "");
                    w.set("Size", "sorted");
                    w.title = "Downloads - sorted by Size".into();
                }
            }),
            |w, _| w.value("Size") == "sorted",
        ),
        case(
            "теперь отсортируй по цене",
            World::new("shop.exe", "Наушники - Магазин", &[("combobox", "Сортировка", "По популярности"), ("listitem", "Наушники A", "9 000 ₸"), ("listitem", "Наушники B", "5 000 ₸")], |w, e| {
                if e == "press Сортировка" && !w.elements.iter().any(|x| x.0.name == "Сначала дешёвые") {
                    w.add("listitem", "Сначала дешёвые", "");
                    w.add("listitem", "По рейтингу", "");
                } else if matches!(e, "press Сначала дешёвые" | "select Сначала дешёвые") {
                    w.show("Наушники - Магазин", &[("combobox", "Сортировка", "Сначала дешёвые"), ("listitem", "Наушники B", "5 000 ₸"), ("listitem", "Наушники A", "9 000 ₸")]);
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
            World::new("bank.exe", "Счёт", &[("tab", "Обзор", "выбрано"), ("tab", "История", ""), ("tab", "Настройки", "")], |w, e| {
                if e == "press История" {
                    w.set("Обзор", "");
                    w.set("История", "выбрано");
                    w.title = "Счёт - История".into();
                    w.add("listitem", "Перевод 2 000 ₸", "вчера");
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
        case("сколько будет 15 процентов от 3000?", World::new("explorer.exe", "Рабочий стол", &[("listitem", "Корзина", "")], nothing), |w, say| w.log.is_empty() && say.contains("450")),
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
                    w.title = format!("Плеер - Повтор {now}");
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
                    w.show(&format!("{name} - Документы"), &[("text", "Название изменено", ""), ("document", "Страница", "Расходы")]);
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
            End::Model(_) => (false, "provider error".into()),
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
            say,
        );
        if !ok {
            failure(&case, &report);
        }
    }
    first.sort_unstable();
    println!("{good}/{run_count} right; first step: middle {:?} ms, longest {:?} ms", first.get(first.len() / 2), first.last());
}

/// Provider errors can contain credentials. Only artificial window data and model answers go into the trace.
fn failure(case: &Case, report: &run::Report) {
    let cause = match &report.end {
        End::Model(ModelError::SignIn) => "sign in required".into(),
        End::Model(ModelError::Offline) => "network unavailable".into(),
        End::Model(ModelError::Limit(_)) => "usage limit reached".into(),
        End::Model(ModelError::Refused(_)) => "provider refused the request".into(),
        End::Model(ModelError::Failed(reason)) if reason == "probe budget reached" => reason.clone(),
        End::Model(ModelError::Failed(_)) => "provider error".into(),
        End::Done(say) if case.can => format!("wrong final window or answer: {say}"),
        other => format!("{other:?}"),
    };
    println!("FAIL: {}\nReason: {cause}\nActions: {:?}\n{}", case.request, case.world.log, case.world.trace.join("\n"));
}

struct Probe {
    model: Arc<chatgpt::ChatGpt>,
    calls: std::sync::atomic::AtomicUsize,
}

impl Model for Probe {
    fn name(&self) -> &'static str {
        self.model.name()
    }

    fn ask(self: Arc<Self>, turns: Vec<run::Turn>, out: tokio::sync::mpsc::UnboundedSender<String>) -> Fut<'static, Result<(), ModelError>> {
        Box::pin(async move {
            let number = self.calls.try_update(Ordering::SeqCst, Ordering::SeqCst, |n| (n < 4).then_some(n + 1))
                .map_err(|_| ModelError::Failed("probe budget reached".into()))?;
            println!("Request {}: {}", number + 1, turns.last().map_or("", |t| &t.text));
            self.model.clone().ask(turns, out).await
        })
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "uses at most four model calls on medium"]
async fn chatgpt_medium_probe() {
    if chatgpt::stored(chatgpt::RECORD).is_none() {
        println!("Sign in to ChatGPT in Aisana first");
        return;
    }
    let model = chatgpt::ChatGpt::new(chatgpt::RECORD);
    model.choose(chatgpt::DEFAULT_MODEL, SmartEffort::Medium);
    let probe = Arc::new(Probe { model, calls: Default::default() });
    for (index, mut case) in cases().into_iter().enumerate().filter(|(i, _)| matches!(i, 3 | 8)) {
        if probe.calls.load(Ordering::SeqCst) >= 4 {
            break;
        }
        let report = run::run(probe.clone(), &mut case.world, Default::default(), case.request, "", Limits::default()).await;
        let ok = matches!(&report.end, End::Done(say) if (case.check)(&case.world, say));
        let state_ok = (case.check)(&case.world, "");
        println!("medium case {} ok={ok} state_ok={state_ok} plans={} {}", index + 1, report.plans, report.timing.line());
        if ok {
            println!("{}", case.world.trace.join("\n"));
        }
        if !ok {
            failure(&case, &report);
        }
        if !probe.model.uses_effort() || matches!(report.end, End::Model(_) | End::Cancelled) {
            break;
        }
    }
    println!("Model calls: {}", probe.calls.load(Ordering::SeqCst));
}

#[test]
fn screen_contract_follows_the_real_readback() {
    let mut all = cases();
    let w = &mut all[0].world;
    let before = w.read();
    assert_eq!(before["elements"][0]["role"], "listitem");
    w.step(Call::OpenApp("notepad.exe".into())).unwrap();
    assert!(w.step(Call::TypeText("test".into())).is_err());
    let after = w.read();
    assert_ne!(before["snapshot"], after["snapshot"]);
    assert_eq!(after["program"], "notepad.exe");
    assert_eq!(w.step(Call::TypeText("test".into())).unwrap()["checked"], "the field holds the typed text");
    assert!(w.step(Call::TypeText("more".into())).unwrap().get("checked").is_none());

    let w = &mut all[3].world;
    let read = w.read();
    assert_eq!(read["elements"][0]["value"], "off");
    let snapshot = read["snapshot"].as_str().unwrap().to_string();
    assert_eq!(w.step(Call::Click { id: 1, snapshot }).unwrap()["checked"], "\"Тёмная тема\" is on now");
    assert_eq!(w.read()["elements"][0]["value"], "on");

    let w = &mut all[8].world;
    let read = w.read();
    let snapshot = read["snapshot"].as_str().unwrap().to_string();
    assert!(w.step(Call::Select { id: 1, snapshot: snapshot.clone(), option: "Нет такого пункта".into() }).is_err());
    let reply = w.step(Call::Select { id: 1, snapshot, option: "Сначала дешёвые".into() }).unwrap();
    assert_eq!(reply["shows"], "Сначала дешёвые");
    assert_eq!(w.read()["elements"][0]["value"], reply["shows"]);
    assert_eq!(w.read()["elements"][1]["name"], "Наушники B 5 000 ₸");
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
            if !ok {
                failure(&case, &report);
            }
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
