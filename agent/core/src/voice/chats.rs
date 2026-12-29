//! T73.16: a chat of a messenger is found, opened, written in, and sent only after a "yes". The model only reads the
//! request; every step is done and checked by code. Names and texts are written to no log.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::permit::Grant;
use super::screenrun::{ScreenRun, StepAsker};
use super::screenhelp::UiAction;
use super::screentask::{Ask, Outcome, Pending, Planned, TaskData};
use super::ui_snapshot::Rect;

/// The one switch of chats: `false` leaves such requests to the screen helper, as before.
pub const ON: bool = true;

/// How long a question of a chat ("to whom?") waits for its answer.
const WAITS: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum App {
    WhatsApp,
    Telegram,
}

impl App {
    pub fn of_process(process: &str) -> Option<App> {
        match process.to_lowercase().as_str() {
            "whatsapp.root.exe" | "whatsapp.exe" => Some(App::WhatsApp),
            "telegram.exe" => Some(App::Telegram),
            _ => None,
        }
    }

    pub fn said_in(phrase: &str) -> Option<App> {
        let p = phrase.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| p.contains(w));
        if has(&["whatsapp", "what's app", "ватсап", "вацап", "вотсап", "уотсап", "ватцап"]) {
            Some(App::WhatsApp)
        } else if has(&["telegram", "телеграм", "телега", "телегу", "телеге"]) {
            Some(App::Telegram)
        } else {
            None
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            App::WhatsApp => "WhatsApp",
            App::Telegram => "Telegram",
        }
    }
}

/// What the request asks for. What was not said is empty.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Request {
    pub app: Option<App>,
    pub to: String,
    pub text: String,
    /// Said in so many words ("send"); else the text is only put into the field.
    pub send: bool,
}

/// A request that waits for an answer of the person.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Talk {
    pub request: Option<Request>,
    pub phrase: String,
    /// The names the question "to whom?" offered.
    pub options: Vec<String>,
    /// The question was "what to write?".
    pub what: bool,
}

/// A chat in the list of a messenger: its name alone, and where it is pressed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub title: String,
    pub rect: Rect,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pick {
    One(Row),
    /// Several of this name, or only names like it: asked.
    Which(Vec<String>),
    Nobody,
}

fn words(text: &str) -> Vec<String> {
    text.to_lowercase().replace('ё', "е").split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

fn says(phrase: &str, stems: &[&str]) -> bool {
    words(phrase).iter().any(|w| stems.iter().any(|s| w.starts_with(s)))
}

const WRITES: &[&str] = &["напиш", "отправ", "пошли", "послать", "скинь", "ответь", "передай", "write", "send", "message", "tell", "reply", "жаз", "жібер"];
const SENDS: &[&str] = &["отправ", "пошли", "послать", "send", "жібер"];

/// Whether the phrase is about a chat of a messenger: "the chat with someone", or a messenger named with a word for
/// writing, a chat or a search.
pub fn wanted(phrase: &str) -> bool {
    if says(phrase, &["окне", "window", "терезе"]) {
        return false;
    }
    if super::guard::chat_words(phrase) == Some(true) {
        return true;
    }
    App::said_in(phrase).is_some() && (says(phrase, WRITES) || says(phrase, &["чат", "переписк", "диалог", "chat", "найди", "find"]))
}

pub fn request_body(phrase: &str) -> Value {
    // The name is asked for twice: as said, then as a contact list writes it. A small model gets the case right
    // far more often when it has the said form in front of it. (The keys go out sorted: said, text, to.)
    let schema = json!({
        "type": "object",
        "properties": { "said": { "type": "string", "maxLength": 60 }, "text": { "type": "string", "maxLength": 500 }, "to": { "type": "string", "maxLength": 60 } },
        "required": ["said", "text", "to"],
        "additionalProperties": false,
    });
    let system = "You read a request to a messenger and answer with JSON only. \"said\" is the name or the word for who the chat is with, exactly as it stands in the request. \"text\" is the message to write, exactly the words of the person, without \"что\", \"that\" and without the command itself. \"to\" is \"said\" put in the nominative case, as it would be written in a contact list (\"Асету\" -> \"Асет\", \"мамой\" -> \"мама\", \"директору\" -> \"директор\", \"Жанне\" -> \"Жанна\"). What is not said is an empty string. Never invent a name or a text.";
    let shots = [
        ("открой ватсап, найди там чат с Дамиром, напиши ему буду через час и отправь", r#"{"said":"Дамиром","text":"буду через час","to":"Дамир"}"#),
        ("открой чат с бабушкой", r#"{"said":"бабушкой","text":"","to":"бабушка"}"#),
        ("ответь Жанне в ватсапе что договорились", r#"{"said":"Жанне","text":"договорились","to":"Жанна"}"#),
        ("напиши директору что отпуск согласован", r#"{"said":"директору","text":"отпуск согласован","to":"директор"}"#),
        ("передай брату, пусть купит молоко", r#"{"said":"брату","text":"пусть купит молоко","to":"брат"}"#),
        ("напиши в телеграме что я опаздываю", r#"{"said":"","text":"я опаздываю","to":""}"#),
        ("message Kate on telegram that the report is ready and send it", r#"{"said":"Kate","text":"the report is ready","to":"Kate"}"#),
        ("write to Bob that I am on my way", r#"{"said":"Bob","text":"I am on my way","to":"Bob"}"#),
    ];
    let mut messages = vec![json!({ "role": "system", "content": system })];
    for (said, answer) in shots {
        messages.push(json!({ "role": "user", "content": said }));
        messages.push(json!({ "role": "assistant", "content": answer }));
    }
    messages.push(json!({ "role": "user", "content": phrase }));
    json!({
        "messages": messages,
        "response_format": { "type": "json_schema", "json_schema": { "name": "chat", "strict": true, "schema": schema } },
        "temperature": 0.0,
        "max_tokens": 250,
        "stream": false,
        "chat_template_kwargs": { "enable_thinking": false },
    })
}

/// Whether a word of the answer is a word of the phrase in some form: the same but for its ending.
fn said(word: &str, phrase: &[String]) -> bool {
    let stem: String = word.chars().take(word.chars().count().saturating_sub(2).max(2)).collect();
    phrase.iter().any(|w| w == word || w.starts_with(&stem) && w.chars().count() <= word.chars().count() + 3)
}

/// The answer of the model, held to the phrase: a name or a text that was not said is dropped, and "send" and the
/// program are read from the words themselves.
pub fn parse(content: &str, phrase: &str) -> Request {
    let v: Value = serde_json::from_str(content.trim()).unwrap_or(Value::Null);
    let get = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().trim().to_string();
    let heard = words(phrase);
    let (mut to, mut text) = (get("to"), get("text"));
    let names = |name: &str| !words(name).is_empty() && words(name).iter().all(|w| said(w, &heard)) && App::said_in(name).is_none();
    // A nominative that strays from what was heard is dropped for the name as it was said.
    if !names(&to) {
        to = Some(get("said")).filter(|s| names(s)).unwrap_or_default();
    }
    if !words(&text).iter().all(|w| heard.contains(w)) {
        text.clear();
    }
    text = text.replace(['\r', '\n'], " ");
    Request { app: App::said_in(phrase), to, text, send: says(phrase, SENDS) }
}

fn same(a: &str, b: &str) -> bool {
    words(a) == words(b) && !words(a).is_empty()
}

/// T75.7: whether the words name the chat with oneself, under any of its names.
fn saved(name: &str) -> bool {
    const NAMES: [&str; 9] = ["избранное", "избранные", "избранном", "избранного", "сохраненное", "сохраненные", "сохраненные сообщения", "сохраненных", "saved messages"];
    NAMES.contains(&words(name).join(" ").as_str())
}

/// Every word that was said begins a word of the title, or is that word with the ending of another case.
fn like(title: &str, to: &str) -> bool {
    const VOWELS: &str = "аеиоуыэюя";
    let title = words(title);
    let to = words(to);
    !to.is_empty() && to.iter().all(|t| {
        let n = t.chars().count();
        // "мама" and "маме": the last vowel changes.
        // T75.7: an ending of two letters ("рабочий", "избранные") does not count either.
        let adjective = n >= 6 && ["ое", "ые", "ый", "ий", "ая", "яя", "ие", "ой", "ей"].iter().any(|end| t.ends_with(end));
        let cut = if adjective { 2 } else { usize::from(t.chars().last().is_some_and(|c| VOWELS.contains(c))) };
        let stem: String = t.chars().take(if cut == 0 { n } else { n.saturating_sub(cut).max(3) }).collect();
        title.iter().any(|w| w.starts_with(&stem) || n >= 4 && t.starts_with(w.as_str()) && n - w.chars().count() <= 2)
    })
}
/// Who is meant among the chats of the list. Only one chat of exactly this name is opened without a question.
pub fn pick(rows: &[Row], to: &str) -> Pick {
    let exact: Vec<&Row> = rows.iter().filter(|r| same(&r.title, to)).collect();
    match exact.as_slice() {
        [one] => Pick::One((*one).clone()),
        [] => {
            if saved(to) {
                let own: Vec<&Row> = rows.iter().filter(|r| saved(&r.title)).collect();
                match own.as_slice() {
                    [one] => return Pick::One((*one).clone()),
                    [] => {}
                    many => return Pick::Which(many.iter().take(4).map(|r| r.title.clone()).collect()),
                }
            }
            let near: Vec<String> = rows.iter().filter(|r| like(&r.title, to)).map(|r| r.title.clone()).take(4).collect();
            if near.is_empty() {
                Pick::Nobody
            } else {
                Pick::Which(near)
            }
        }
        many => Pick::Which(many.iter().take(4).map(|r| r.title.clone()).collect()),
    }
}

/// The answer to "to whom?": one of the names offered, by itself or by its place, else another name.
fn chosen(answer: &str, options: &[String]) -> Option<String> {
    let said = words(answer);
    const PLACES: [&[&str]; 4] = [&["перв", "first", "1"], &["втор", "second", "2"], &["трет", "third", "3"], &["четверт", "fourth", "4"]];
    for (i, names) in PLACES.iter().enumerate() {
        if said.len() <= 2 && said.iter().any(|w| names.iter().any(|n| w.starts_with(n))) {
            return options.get(i).cloned();
        }
    }
    options.iter().find(|o| same(o, answer)).cloned()
}

/// Whether a field is the search box, by its name.
fn searches(field: &str) -> bool {
    let field = field.to_lowercase();
    ["search", "поиск", "іздеу"].iter().any(|w| field.contains(w))
}

fn said_of(key: &'static str, name: &str) -> Outcome {
    Outcome::Chat { key, name: name.to_string() }
}

impl ScreenRun {
    /// Whether a question of a chat waits for its answer.
    pub fn chat_waits(&self) -> bool {
        self.asked.lock().unwrap().as_ref().is_some_and(|(at, _)| at.elapsed() < WAITS)
    }

    /// T76.9: whether the question "which folder?" waits for its answer.
    pub fn pick_waits(&self) -> bool {
        self.picks.lock().unwrap().as_ref().is_some_and(|(at, _)| at.elapsed() < WAITS)
    }

    /// Whether this task is a chat: asked for, continued, or the answer to a question of one.
    pub(super) fn is_chat(&self, data: &TaskData) -> bool {
        ON && (data.chat.is_some() || data.done.is_empty() && data.planned.is_none() && data.search.is_none() && !self.has_pick(&data.goal) && (wanted(&data.goal) || self.chat_waits()))
    }

    /// T76.6: the file of the question "which one?" that has this name, while the question stands.
    fn has_pick(&self, name: &str) -> bool {
        self.picks.lock().unwrap().as_ref().is_some_and(|(at, paths)| at.elapsed() < WAITS && paths.iter().any(|p| super::shellguard::file_name(p) == name))
    }

    /// The same, taken: a question is answered once.
    pub(super) fn picked(&self, name: &str) -> Option<std::path::PathBuf> {
        if !self.has_pick(name) {
            return None;
        }
        self.picks.lock().unwrap().take()?.1.into_iter().find(|p| super::shellguard::file_name(p) == name)
    }

    /// T76.6: the buttons of the question a task ended with.
    pub(super) fn offer_of(&self, outcome: &Outcome, card: &str) -> Option<super::choices::Offer> {
        use super::choices::{Offer, Pick};
        match outcome {
            Outcome::Chat { key: "voice.reply.chat_which", .. } => {
                let asked = self.asked.lock().unwrap();
                let talk = &asked.as_ref()?.1;
                let note = talk.request.as_ref().and_then(|r| r.app).map(App::name);
                Offer::names(card, &talk.options, note, Pick::Screen(talk.options.clone()))
            }
            Outcome::Which { names } => Offer::names(card, names, None, Pick::Screen(names.clone())),
            _ => None,
        }
    }

    /// T76.6: "cancel" of a question with buttons: nothing waits for its answer any more.
    pub fn forget_question(&self) {
        *self.asked.lock().unwrap() = None;
        *self.picks.lock().unwrap() = None;
    }

    fn ask_and_wait(&self, mut talk: Talk, key: &'static str, name: &str, options: Vec<String>, what: bool) -> Outcome {
        talk.options = options;
        talk.what = what;
        *self.asked.lock().unwrap() = Some((Instant::now(), talk));
        said_of(key, name)
    }

    /// The request of this task: kept, the answer to a question, or read by the model.
    async fn chat_request(&self, data: &TaskData, asker: &dyn StepAsker) -> Option<Talk> {
        if let Some(talk) = data.chat.clone() {
            return Some(talk);
        }
        let waiting = self.asked.lock().unwrap().take().filter(|(at, _)| at.elapsed() < WAITS);
        // T76.6: the very name of a button needs no reading, whatever it looks like.
        let named = |t: &Talk| !t.what && t.options.contains(&data.goal);
        if let Some((_, mut talk)) = waiting.filter(|(_, t)| named(t) || !wanted(&data.goal)) {
            if named(&talk) {
                talk.request.as_mut()?.to = data.goal.clone();
                return Some(talk);
            }
            let request = talk.request.as_mut()?;
            let answer = data.goal.trim().trim_end_matches(['.', '!', '?']).to_string();
            if talk.what {
                request.text = answer.replace(['\r', '\n'], " ");
            } else {
                request.to = chosen(&answer, &talk.options).unwrap_or(answer);
            }
            return Some(talk);
        }
        let content = asker.ask(request_body(&data.goal)).await?;
        Some(Talk { request: Some(parse(&content, &data.goal)), phrase: data.goal.clone(), options: Vec::new(), what: false })
    }

    /// The steps of a chat, by code. Before each one: "stop", Esc and the person's own input.
    /// T73.18: everything typed, pressed or opened takes a permit of the task's `grant`.
    pub(super) async fn chat_task(&self, mut data: TaskData, installed: &[String], asker: &dyn StepAsker, grant: &Grant) -> Outcome {
        let Some(talk) = self.chat_request(&data, asker).await else { return said_of("voice.reply.chat_failed", "") };
        let request = talk.request.clone().unwrap_or_default();
        data.chat = Some(talk.clone());
        if self.show_only() {
            return Outcome::Shown(String::new());
        }
        let Some(app) = request.app.or_else(|| App::of_process(&self.screen.process())) else { return said_of("voice.reply.chat_no_app", "") };
        // The program that was named is kept for the answers to come.
        let mut talk = talk;
        if let Some(r) = talk.request.as_mut() {
            r.app = Some(app);
        }
        data.chat = Some(talk.clone());
        if request.to.is_empty() {
            return self.ask_and_wait(talk, "voice.reply.chat_who", "", Vec::new(), false);
        }
        // T75.8: every reading of the chat is left at once on Esc or the mouse, also in the middle of it.
        let left = || self.escaped() || self.moved(grant);
        macro_rules! go_on {
            () => {
                if self.stop.load(std::sync::atomic::Ordering::SeqCst) || self.screen.esc_down() {
                    return Outcome::Stopped;
                }
                if self.moved(grant) {
                    return self.pause(data);
                }
            };
        }
        macro_rules! done {
            ($done:expr) => {
                if let Err(why) = $done {
                    return self.refused(why, data);
                }
                tokio::time::sleep(self.settle * 2).await;
            };
        }
        go_on!();
        if App::of_process(&self.screen.process()) != Some(app) {
            let program = installed.iter().find(|n| n.eq_ignore_ascii_case(app.name())).or_else(|| installed.iter().find(|n| n.to_lowercase().starts_with(&app.name().to_lowercase())));
            let Some(program) = program else { return said_of("voice.reply.chat_no_app", app.name()) };
            done!(self.screen.open_app(&self.permit(grant, &self.scene()), program));
            for _ in 0..20 {
                if App::of_process(&self.screen.process()) == Some(app) || left() {
                    break;
                }
                tokio::time::sleep(self.settle * 2).await;
            }
            // The window that came is read from here on, unless the person took over meanwhile.
            go_on!();
        }
        if App::of_process(&self.screen.process()) != Some(app) {
            return said_of("voice.reply.chat_failed", app.name());
        }
        if let Some(what) = self.shielded(&self.screen.process(), &self.screen.title()) {
            return Outcome::Blocked(what);
        }
        // The chat is read and written in this one window.
        let scene = self.scene();
        let window = scene.front.handle;
        // T75.8: the chat that was asked for is waited for no longer than this in all, however slow the window.
        let until = Instant::now() + self.chat_total;
        let waited = || left() || Instant::now() >= until;
        let header = || self.screen.chat_until(&waited).map(|c| c.to);
        let rows = || pick(&self.screen.chat_rows_until(&waited), &request.to);
        let open = header().filter(|h| same(h, &request.to));
        go_on!();
        let name = match open {
            Some(name) => name,
            None => {
                let mut found = rows();
                go_on!();
                // The list shows only its top: a second chat of this name is further down, so it is always searched.
                if let Some(field) = self.screen.chat_search_box() {
                    let aim = match self.aim_at(&scene, field) {
                        Ok(aim) => aim,
                        Err(why) => return self.refused(why, data),
                    };
                    done!(self.screen.perform(&self.permit(grant, &scene).on(aim), field, UiAction::Click));
                    let focused = self.screen.focused();
                    // Without this the name would be typed into a chat.
                    if !focused.editable || !searches(&focused.name) {
                        return said_of("voice.reply.chat_failed", app.name());
                    }
                    done!(self.screen.key(&self.permit(grant, &scene), "ctrl+a"));
                    // T75.7: the search of the messenger knows the chat with oneself by its own name, not by a form of it.
                    let sought = match saved(&request.to) {
                        true if request.to.chars().any(|c| c.is_ascii_alphabetic()) => "Saved Messages",
                        true => "Избранное",
                        false => &request.to,
                    };
                    done!(self.screen.type_text(&self.permit(grant, &scene), sought));
                    let mut after = Pick::Nobody;
                    for _ in 0..6 {
                        tokio::time::sleep(self.settle * 2).await;
                        after = rows();
                        if matches!(after, Pick::One(_)) || waited() {
                            break;
                        }
                    }
                    go_on!();
                    // A search that found nothing of the name takes back what the list showed: its places have moved.
                    found = match (after, found) {
                        (Pick::Nobody, Pick::Which(names)) => Pick::Which(names),
                        (after, _) => after,
                    };
                }
                let row = match found {
                    Pick::One(row) => row,
                    Pick::Which(names) => {
                        let list = names.join(", ");
                        return self.ask_and_wait(talk, "voice.reply.chat_which", &list, names, false);
                    }
                    // A window that was not read in time has not said that there is no such chat.
                    Pick::Nobody if Instant::now() >= until => return said_of("voice.reply.chat_failed", app.name()),
                    Pick::Nobody => return said_of("voice.reply.chat_none", &request.to),
                };
                if self.screen.foreground() != window {
                    return said_of("voice.reply.chat_failed", app.name());
                }
                let aim = match self.aim_at(&scene, row.rect) {
                    Ok(aim) => aim,
                    Err(why) => return self.refused(why, data),
                };
                done!(self.screen.perform(&self.permit(grant, &scene).on(aim), row.rect, UiAction::Click));
                let mut seen = header();
                for _ in 0..6 {
                    if seen.as_deref().is_some_and(|h| same(h, &row.title)) || waited() {
                        break;
                    }
                    tokio::time::sleep(self.settle * 2).await;
                    seen = header();
                }
                go_on!();
                // The head of the chat must say the very name that was pressed: nothing is typed into another one.
                match seen {
                    Some(h) if same(&h, &row.title) => h,
                    _ => return said_of("voice.reply.chat_failed", app.name()),
                }
            }
        };
        if request.text.is_empty() {
            return match says(&talk.phrase, WRITES) {
                true => {
                    if let Some(r) = talk.request.as_mut() {
                        r.to = name.clone();
                    }
                    self.ask_and_wait(talk, "voice.reply.chat_what", &name, Vec::new(), true)
                }
                false => said_of("voice.reply.chat_opened", &name),
            };
        }
        go_on!();
        let chat = self.screen.chat_until(&left).filter(|c| same(&c.to, &name));
        go_on!();
        let Some(chat) = chat else { return said_of("voice.reply.chat_failed", app.name()) };
        if !chat.draft.trim().is_empty() {
            return said_of("voice.reply.chat_draft", &name);
        }
        let focused = self.screen.focused();
        if !focused.editable || searches(&focused.name) {
            let Some(field) = self.screen.chat_message_box() else { return said_of("voice.reply.chat_failed", app.name()) };
            let aim = match self.aim_at(&scene, field) {
                Ok(aim) => aim,
                Err(why) => return self.refused(why, data),
            };
            done!(self.screen.perform(&self.permit(grant, &scene).on(aim), field, UiAction::Click));
        }
        let focused = self.screen.focused();
        let empty = focused.editable && !focused.password && self.screen.foreground() == window && self.screen.chat_until(&left).is_some_and(|c| same(&c.to, &name) && c.draft.trim().is_empty());
        go_on!();
        if !empty {
            return said_of("voice.reply.chat_failed", app.name());
        }
        done!(self.screen.type_text(&self.permit(grant, &scene), &request.text));
        let written = self.screen.chat_until(&left).is_some_and(|c| same(&c.to, &name) && c.draft.trim() == request.text.trim());
        go_on!();
        if !written {
            return said_of("voice.reply.chat_failed", app.name());
        }
        if !request.send {
            return said_of("voice.reply.chat_typed", &name);
        }
        // Sending is always asked about, with the name of the head of the chat and the whole text.
        let planned = Planned::Key { key: "enter".into() };
        let (now, seen) = self.mark_of(&planned);
        if now.is_none() {
            return said_of("voice.reply.chat_typed", &name);
        }
        // T73.19: the question says what the very reading of the mark says: a chat or a draft that changed after the text
        // was typed is not asked about, so the "yes" cannot send another text than the one in the question.
        if !seen.is_some_and(|c| same(&c.to, &name) && c.draft.trim() == request.text.trim()) {
            return said_of("voice.reply.chat_changed", "");
        }
        go_on!();
        let ask = Ask { kind: "send", what: super::screentask::message_shown(&request.text), place: format!("{name} · {}", app.name()), press_only: false, slot: 0 };
        data.mark = now;
        data.planned = Some(planned);
        data.window = window;
        data.process = self.screen.process();
        (data.scene, data.files) = (scene, Vec::new());
        data.done.push("typed".into());
        Outcome::Confirm(self.keep_asked(Pending::Task(data), ask))
    }
}

