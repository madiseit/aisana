//! T35.10: the choice of a command is safe. A phrase that names an action of the user runs it without the model, and a
//! choice of the model that is dangerous or hard to take back counts only when the phrase has a word for it.
//! Pure functions only.

use super::matcher::{tokens, Table};
use super::tools::{Context, RawCall, ToolCall, Validated};
use crate::model::SystemOp;

/// What the model may not choose by its own guess.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Danger {
    Lock,
    Sleep,
    Shutdown,
    Restart,
    SignOut,
    Note,
    Mode,
    /// T36.4: closing a program, pressing something on the screen, removing from a list, forgetting a fact.
    Close,
    Press,
    Remove,
    Forget,
    /// T38.1: closing the window in front is asked for with a word for "window": "close Chrome" closes Chrome or nothing.
    /// The same for a tab, and for taking something off a list.
    Window,
    Tab,
    List,
}

/// The words a phrase has to have, in the languages of the interface. `*x`: `x` anywhere in the phrase (prefixes of
/// Russian verbs, scripts without spaces); `x$`: the whole word; otherwise the start of a word.
fn roots(danger: Danger) -> &'static [&'static str] {
    match danger {
        Danger::Lock => &["*блок", "*залоч", "lock", "sperr", "abschlie", "bloque", "verrouill", "tranca", "trava", "*锁", "*鎖", "*ロック", "*लॉक", "*قفل", "*құлып", "*бұғатта"],
        Danger::Sleep => &[
            "*спящ", "*спать", "*усып", "*усни", "*уснуть", "*засни", "*заснуть", "сон$", "сна$", "sleep", "suspen", "hibernat", "schlaf", "ruhezustand", "energiespar", "*energie spar", "dormir",
            "duerme", "reposo", "hiberna", "veille", "endor", "*睡", "*休眠", "*スリープ", "*休止", "*स्लीप", "*सुला", "*سكون", "*نوم", "*إسبات", "*ұйқы", "*ұйықта",
        ],
        Danger::Shutdown => &[
            "*выключ", "shut", "power", "off$", "herunterfahr", "fahr", "ausschalt", "abschalt", "apag", "étein", "eteindre", "arrêt", "arret", "deslig", "*关机", "*关闭", "*シャットダウン",
            "*電源", "*終了", "*बंद", "*शट", "*إيقاف", "*أطفئ", "*أغلق", "*өшір", "*сөндір",
            // M50: the words of the shutdown phrases of the tables.
            "*выруб", "*потуш", "*отключи комп", "*заверши работу", "*关掉", "extinct", "*pc aus", "*computer aus", "*rechner aus",
        ],
        Danger::Restart => &["*перезагр", "restart", "reboot", "neustart", "neu$", "reinici", "redémarr", "redemarr", "*重启", "*重新启动", "*再起動", "*रीस्टार्ट", "*पुनः", "*إعادة", "*қайта", "*рестарт", "*перезапус", "*ребут", "*أعد تشغيل"],
        Danger::SignOut => &["*выйти", "*выйди", "*выход", "*разлогин", "sign", "log", "abmeld", "cerrar", "déconn", "deconn", "sair", "*注销", "*サインアウト", "*ログアウト", "*साइन", "*خروج", "*шығу"],
        Danger::Note => &[
            "*заметк", "*запиш", "*диктофон", "*встреч", "note", "record", "meeting", "memo", "dictaphone", "notiz", "aufnahm", "aufzeich", "besprech", "nota", "graba", "reunión", "reunion",
            "enregistr", "réunion", "grav", "reunião", "reuniao", "*笔记", "*录音", "*记录", "*会议", "*メモ", "*録音", "*会議", "*ノート", "*नोट", "*रिकॉर्ड", "*मीटिंग", "*बैठक",
            "*ملاحظ", "*تسجيل", "*سجل", "*اجتماع", "*жазба", "*жазып", "*кездесу",
        ],
        Danger::Window => &["*окн", "*окош", "window", "fenster", "ventana", "fenêtre", "fenetre", "janela", "*窗", "*ウィンドウ", "*ウインドウ", "*窓", "*विंडो", "*विन्डो", "*खिड़की", "*نافذ", "*شباك", "*شبّاك", "*терезе"],
        Danger::Tab => &["*вкладк", "*вклатк", "tab", "pestaña", "pestana", "onglet", "aba$", "abas$", "guia$", "reiter", "*标签", "*页签", "*选项卡", "*网页", "*页面", "*タブ", "*ページ", "*टैब", "*تبويب", "*لسان", "*صفحة", "*қойынды", "*бет"],
        Danger::List => &["*списк", "*список", "*перечн", "*перечен", "list", "liste", "lista", "*清单", "*列表", "*单子", "*リスト", "*一覧", "*सूची", "*लिस्ट", "*قائمة", "*لائحة", "*ليست", "*тізім"],
        Danger::Mode => &["*режим", "mode", "*modus", "modo", "*模式", "*モード", "*मोड", "*وضع", "күй"],
        Danger::Close => &[
            "*закр", "*выйд", "*выход", "*заверш", "*убер", "*выключ", "*выруб", "*прибей", "close", "quit", "exit", "kill", "shut", "end$", "schlie", "beend", "zumach", "mach", "cierr", "cerrar", "sal", "quita", "termina",
            "ferm", "quitt", "arrêt", "arret", "termine", "fech", "encerr", "sai", "mata", "*关", "*退出", "*结束", "*閉じ", "*閉め", "*終了", "*消し", "*落と", "*बंद", "*निकल", "*أغلق", "*اغلق", "*سكر", "*اقفل", "*أنه", "*إنهاء", "*انهاء", "*жап", "*жау", "*шық", "*шығ", "*таста", "*өшір", "*тоқтат",
        ],
        Danger::Press => &[
            "*нажм", "*нажа", "*клик", "*тыкн", "*ткни", "*вкладк", "click", "press", "tap", "hit", "close", "klick", "drück", "druck", "schlie", "clic", "puls", "presion", "cierr", "cliqu", "appui", "ferm", "clica", "aperta", "press", "fech",
            "*点击", "*点一下", "*按", "*单击", "*关闭", "*关掉", "*クリック", "*押し", "*押す", "*閉じ", "*タップ", "*क्लिक", "*दबा", "*बंद", "*اضغط", "*انقر", "*أغلق", "*اغلق", "*бас", "*жап", "*шерт",
        ],
        Danger::Remove => &[
            "*удал", "*вычерк", "*вычеркн", "*убер", "*сотр", "*стер", "*очист", "*выкин", "remove", "delete", "cross", "clear", "erase", "take", "scratch", "drop", "check", "lösch", "entfern", "streich", "nimm", "quita", "borra", "elimina", "tacha", "saca",
            "supprim", "retir", "efface", "enlèv", "enlev", "raye", "barre", "vire", "remov", "apag", "tira", "tire", "exclu", "risc", "*删", "*去掉", "*划掉", "*移除", "*清除", "*清空", "*削除", "*消", "*外し", "*外す", "*हटा", "*मिटा", "*निकाल", "*काट",
            "*احذف", "*امسح", "*ازل", "*أزل", "*شيل", "*اشطب", "*امح", "*өшір", "*жой", "*алып таста", "*сыз",
            // M50: emptying the recycle bin.
            "empty", "*опустош", "vací", "vaci", "vide", "nettoie", "limpa", "limpia", "esvazi", "leere", "entleer", "*空に", "*空っぽ", "*清理", "*खाली", "*साफ़", "*أفرغ", "*إفراغ", "*نظف", "*тазала", "*тазарт", "*босат",
        ],
        // T38.1: forgetting is asked for with a word of forgetting or of memory; "delete" alone is for lists and files.
        Danger::Forget => &[
            "*забуд", "*забыв", "*память", "*памяти", "*запомн", "*помни", "forget", "memor", "remember", "vergiss", "vergess", "vergiß", "gedächtnis", "gemerkt", "merk", "olvid", "memoria", "recuerd",
            "oubli", "mémoire", "memoire", "souvien", "souven", "retenu", "esque", "esquec", "memória", "lembr", "*忘", "*记住", "*记忆", "*记得", "*记着", "*记的", "*記憶", "*覚え", "*भूल", "*याद", "*मेमोरी", "*स्मृति", "*انس", "*نسي", "*ذاكر",
            "*تذكر", "*ұмыт", "*есте", "*жадыңнан", "*жадтан",
        ],
    }
}

/// Whether the phrase has a word for this.
pub fn said(danger: Danger, phrase: &str) -> bool {
    // A notepad is no lock.
    let lower = phrase.to_lowercase().replace("блокнот", " ");
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    roots(danger).iter().any(|r| match (r.strip_prefix('*'), r.strip_suffix('$')) {
        (Some(part), _) => lower.contains(part),
        (None, Some(word)) => words.contains(&word),
        (None, None) => words.iter().any(|w| w.starts_with(r)),
    })
}

/// T38.1: whether a phrase that removes something speaks of a list: it has a word for "list", or names a list the user
/// has ("take the milk off the shopping"). "Remove the sticker from the car" is neither.
pub fn list_meant(list: &str, phrase: &str, ctx: &Context) -> bool {
    if said(Danger::List, phrase) {
        return true;
    }
    let lower = phrase.to_lowercase();
    ctx.lists.iter().chain(std::iter::once(&list.to_string()).filter(|l| ctx.lists.iter().any(|have| have.eq_ignore_ascii_case(l)))).any(|name| {
        // A name is said with endings: its beginning is enough, at least four letters of it.
        let name = name.to_lowercase();
        let stem: String = name.chars().take(name.chars().count().saturating_sub(2).max(4)).collect();
        !stem.is_empty() && lower.contains(&stem)
    })
}

/// What is dangerous in a call: the call itself, or the action it runs.
fn dangers(call: &ToolCall, ctx: &Context) -> Vec<Danger> {
    match call {
        ToolCall::System(SystemOp::Lock) => vec![Danger::Lock],
        ToolCall::System(SystemOp::Sleep) => vec![Danger::Sleep],
        // M50: the model may switch the PC off only when the phrase says so.
        ToolCall::System(SystemOp::Shutdown) | ToolCall::Quick(super::quick::Quick::ShutdownIn(_)) => vec![Danger::Shutdown],
        ToolCall::System(SystemOp::Restart) => vec![Danger::Restart],
        ToolCall::System(SystemOp::EmptyRecycleBin) => vec![Danger::Remove],
        ToolCall::NotesRecord { .. } => vec![Danger::Note],
        ToolCall::ModeRun { .. } | ToolCall::ModeSave { .. } => vec![Danger::Mode],
        ToolCall::CloseApp { .. } | ToolCall::CloseHeavy { .. } | ToolCall::Window(super::winops::WindowOp::Close) => vec![Danger::Close],
        ToolCall::UiAct { action: super::screenhelp::UiAction::Click | super::screenhelp::UiAction::DoubleClick | super::screenhelp::UiAction::CloseTab, .. } => vec![Danger::Press],
        ToolCall::ListRemove { .. } => vec![Danger::Remove],
        ToolCall::MemoryRemove { .. } => vec![Danger::Forget],
        ToolCall::RunAction { action_id } => ctx.guarded.iter().filter(|(id, _)| id == action_id).map(|(_, d)| *d).collect(),
        _ => Vec::new(),
    }
}

/// T73.15: whether the phrase has the word "chat" (a conversation) and names no GPT, and whether it says with whom.
/// "Open the chat with Aset" is no request for ChatGPT.
pub fn chat_words(phrase: &str) -> Option<bool> {
    const CHATS: &[&str] = &["переписка", "переписку", "переписке", "переписки", "диалог", "диалога", "диалоге", "диалогу", "chat", "conversation"];
    let words = tokens(&phrase.to_lowercase());
    // "чат GPT", "чат джи пи ти", "чатгпт" are the name of the program.
    if words.iter().any(|w| w.contains("gpt") || w.contains("гпт") || w.starts_with("джи")) {
        return None;
    }
    if !words.iter().any(|w| w.starts_with("чат") || CHATS.contains(&w.as_str())) {
        return None;
    }
    // Russian and English say "with"; Kazakh says it by the end of the name ("Асетпен").
    Some(words.iter().any(|w| matches!(w.as_str(), "с" | "со" | "with" | "мен" | "бен" | "пен") || w.chars().count() >= 6 && ["пен", "бен", "мен"].iter().any(|s| w.ends_with(s))))
}

/// T73.15: a program the helper must not open for such a phrase: any one for "the chat with someone"; for a phrase that
/// only has the word "chat", one that the words do not name, only sound like.
pub fn chat_is_no_program(raw: &RawCall, phrase: &str, ctx: &Context) -> bool {
    if !matches!(raw.tool.as_str(), "open_app" | "switch_app" | "open_site") {
        return false;
    }
    let Some(with_someone) = chat_words(phrase) else { return false };
    let name = raw.args.get("name").or_else(|| raw.args.get("domain")).and_then(|n| n.as_str()).unwrap_or_default();
    let lower = phrase.to_lowercase();
    with_someone || name.to_lowercase().contains("gpt") || !lower.contains(&name.to_lowercase()) && super::tools::find_apps(name, ctx).1
}

/// A choice of the model that the phrase does not allow: a dangerous one without its word, or one on a phrase that
/// negates or asks (T36.4).
pub fn refused(v: &Validated, phrase: &str, ctx: &Context, table: &Table) -> bool {

    if match &v.call {
        ToolCall::Window(super::winops::WindowOp::Close) => !said(Danger::Window, phrase),
        ToolCall::UiAct { action: super::screenhelp::UiAction::CloseTab, .. } => !said(Danger::Tab, phrase),
        ToolCall::ListRemove { list, .. } => !list_meant(list, phrase, ctx),
        _ => false,
    } {
        return true;
    }
    let d = dangers(&v.call, ctx);
    !d.is_empty() && (!d.iter().any(|d| said(*d, phrase)) || table.hedged(phrase))
}

/// The one action whose name or button the phrase says, with or without "show", "open", "start"; or the action that shows
/// the desktop for the phrases that ask for it. `None` when nothing or more than one thing is meant.
pub fn named(phrase: &str, ctx: &Context, table: &Table) -> Option<RawCall> {
    let said = tokens(phrase);
    if said.is_empty() {
        return None;
    }
    let mut readings = vec![said.clone()];
    for verb in table.name_verbs() {
        // The verb stands in front of the name, or behind it (Japanese, Kazakh, Hindi).
        if said.len() > verb.len() && said.starts_with(verb) {
            readings.push(said[verb.len()..].to_vec());
        }
        if said.len() > verb.len() && said.ends_with(verb) {
            readings.push(said[..said.len() - verb.len()].to_vec());
        }
    }
    let run = |id: &str| RawCall { tool: "run_action".into(), args: serde_json::json!({ "id": id }) };
    for reading in &readings {
        let mut ids: Vec<&str> = ctx.actions.iter().filter(|a| tokens(&a.name) == *reading).map(|a| a.id.as_str()).collect();
        ids.extend(ctx.buttons.iter().filter(|b| tokens(&b.label) == *reading).map(|b| b.action_id.as_str()));
        ids.sort_unstable();
        ids.dedup();
        match ids.as_slice() {
            [] => {}
            [id] => return Some(run(id)),
            _ => return None,
        }
    }
    let bare = table.without_fillers(phrase).map(|b| tokens(&b));
    if !table.desktop_phrases().iter().any(|p| readings.contains(p) || bare.as_ref() == Some(p)) {
        return None;
    }
    // T36.1: without an action of the user for it, the built-in Win+D.
    Some(ctx.show_desktop.as_deref().map(run).unwrap_or_else(|| RawCall { tool: "show_desktop".into(), args: serde_json::json!({}) }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice::host::{build_context, table_text};
    use crate::voice::pipeline::{step, Effect, Env, Event, Phase, Source, State, CONFIRM_TIMEOUT_MS};
    use crate::voice::status::Topic;
    use crate::voice::tools::MicOp;
    use crate::voice::winops::WindowOp;
    use serde_json::json;

    /// The actions of a PC like the owner's: the desktop, sleep, a note.
    fn pc(lang: &str) -> Context {
        let actions = serde_json::from_value(json!({ "version": 1, "actions": {
            "show-desktop": { "type": "hotkey", "name": "Рабочий стол", "keys": ["win", "d"] },
            "night": { "type": "system", "name": "Спящий режим", "op": "sleep" },
            "off": { "type": "system", "name": "Выключить", "op": "shutdown" },
            "calc": { "type": "hotkey", "name": "Счёты", "keys": ["win", "c"] }
        } }))
        .unwrap();
        let layout = serde_json::from_value(json!({ "version": 1, "grid": { "cols": 7, "rows": 4 }, "display": { "dimAfterSec": 0, "dimLevel": 0.5, "sleepAfterSec": 0, "pixelShift": false, "night": { "enabled": false, "from": "22:00", "to": "07:00", "level": 0.3 } },
            "pages": [ { "id": "main", "name": "Main", "items": [] } ] }))
        .unwrap();
        build_context(lang, &actions, &layout, &[])
    }

    /// The request of a phone with this transcript; the model gives `answers` in turn. Returns the last state, every
    /// call that ran and every question to the model.
    fn say(lang: &str, ctx: &Context, phrase: &str, answers: &[(&str, serde_json::Value)]) -> (State, Vec<ToolCall>, Vec<Effect>) {
        let table = Table::parse(table_text(lang)).unwrap();
        let env = Env { table: &table, ctx, confirm_ms: CONFIRM_TIMEOUT_MS, dictate: false };
        let mut events = vec![Event::Start { id: "00112233aabbccdd".into(), source: Source::Phone }, Event::AudioEnd, Event::Transcript(Ok(phrase.into()))];
        events.extend(answers.iter().map(|(tool, args)| Event::LlmAnswer(Some((RawCall { tool: tool.to_string(), args: args.clone() }, Some("Готово".into()))))));
        let (mut state, mut calls, mut asked) = (State::idle(), Vec::new(), Vec::new());
        for (i, e) in events.into_iter().enumerate() {
            let (next, effects) = step(&state, e, 1_000 + i as u64, &env);
            state = next;
            for e in effects {
                match e {
                    Effect::Execute(call) => calls.push(call),
                    e @ (Effect::AskLlm(_) | Effect::AskAgain { .. }) => asked.push(e),
                    _ => {}
                }
            }
        }
        // T67.1a: a window is closed after a "yes"; what these tests tell is which command it is.
        if let Phase::Confirming { call, .. } = &state.phase {
            if call.call == ToolCall::Window(WindowOp::Close) {
                calls.push(call.call.clone());
            }
        }
        (state, calls, asked)
    }

    fn run_id(id: &str) -> ToolCall {
        ToolCall::RunAction { action_id: id.into() }
    }

    fn confirming(s: &State) -> bool {
        matches!(s.phase, Phase::Confirming { .. })
    }

    /// T72.12: through the real router (not a shortcut of a live example): the phrases of tasks reach the screen helper
    /// without the model of commands.
    #[test]
    fn t7212_the_phrases_of_tasks_reach_the_screen_helper_through_the_router() {
        let ctx = pc("ru");
        for phrase in ["Создай папку Отчёты на рабочем столе", "Найди в папке все сметы", "найди в папке все музыки", "Покажи последний файл"] {
            let (_, calls, asked) = say("ru", &ctx, phrase, &[]);
            assert!(asked.is_empty(), "{phrase}: the model was asked");
            assert!(matches!(calls.as_slice(), [ToolCall::ScreenTask { goal: Some(g), .. }] if g == phrase), "{phrase}: {calls:?}");
        }
    }

    /// T72.12: the delay of the shutdown is read by the shared time parser, up to 240 minutes.
    #[test]
    fn t7212_shutdown_takes_its_delay_from_the_shared_time_phrase() {
        use crate::voice::quick::Quick;
        let ctx = pc("ru");
        for (phrase, minutes) in [
            ("выключи компьютер через час", 60),
            ("выключи компьютер через полчаса", 30),
            ("выключи компьютер через два часа", 120),
            ("выключи компьютер через 90 минут", 90),
            ("выключи компьютер через 5 минут", 5),
            ("выключи пк через четыре часа", 240),
        ] {
            let (state, calls, asked) = say("ru", &ctx, phrase, &[]);
            assert!(asked.is_empty(), "{phrase}: the model was asked");
            // A shutdown waits for a yes: the call is in the card of the confirmation.
            let found = calls.iter().cloned().chain(match &state.phase {
                Phase::Confirming { call, .. } => Some(call.call.clone()),
                _ => None,
            });
            assert!(found.into_iter().any(|c| c == ToolCall::Quick(Quick::ShutdownIn(minutes))), "{phrase}");
        }
        // Over 240 minutes, and a plain shutdown, are not this command.
        let (state, ..) = say("ru", &ctx, "выключи компьютер через пять часов", &[]);
        assert!(!matches!(&state.phase, Phase::Confirming { call, .. } if matches!(call.call, ToolCall::Quick(Quick::ShutdownIn(_)))));
        let (state, ..) = say("ru", &ctx, "выключи компьютер", &[]);
        assert!(matches!(&state.phase, Phase::Confirming { call, .. } if call.call == ToolCall::System(SystemOp::Shutdown)));
    }

    #[test]
    fn the_phrases_of_the_owner_run_the_right_command_without_the_model() {
        let ctx = pc("ru");
        for (phrase, want) in [
            ("Сверни все окна.", run_id("show-desktop")),
            ("Покажи рабочий стол", run_id("show-desktop")),
            ("Рабочий стол", run_id("show-desktop")),
            ("Включи счёты", run_id("calc")),
            ("Прочитай вслух на колонках", ToolCall::ReadAloud),
            ("Прочитай вслух.", ToolCall::ReadAloud),
            ("Какая погода на завтра?", ToolCall::Status { topic: Topic::WeatherTomorrow }),
            ("Какая погода на послезавтра", ToolCall::Status { topic: Topic::WeatherAfter }),
            ("Какая погода", ToolCall::Status { topic: Topic::Weather }),
        ] {
            let (_, calls, asked) = say("ru", &ctx, phrase, &[]);
            assert_eq!((calls, asked.len()), (vec![want], 0), "{phrase}");
        }
        // An action that ends the work is still asked about.
        let (s, calls, _) = say("ru", &ctx, "Включи выключить", &[]);
        assert!(confirming(&s) && calls.is_empty(), "{s:?}");
    }

    #[test]
    fn a_dangerous_choice_without_its_word_is_refused_and_the_model_is_asked_once_more() {
        let ctx = pc("ru");
        let lock = ("system", json!({ "op": "lock" }));
        let sleep = ("system", json!({ "op": "sleep" }));
        let note = ("notes_record", json!({ "op": "start" }));
        let read = ("read_aloud", json!({}));
        // What the recognition may hand on when the table does not know the phrase.
        let phrase = "Зачитай-ка мне вон тот кусочек через динамики";
        for wrong in [&lock, &sleep, &note, &("mode_run", json!({ "name": "Рабочий стол" })), &("run_action", json!({ "id": "off" })), &("press_button", json!({ "label": "Спящий режим" }))] {
            let (s, calls, asked) = say("ru", &ctx, phrase, std::slice::from_ref(wrong));
            assert!(calls.is_empty() && !confirming(&s), "{wrong:?}: {s:?}");
            assert_eq!(s.phase, Phase::Thinking);
            let Some(Effect::AskAgain { tool, action, .. }) = asked.last() else { panic!("{wrong:?}: {asked:?}") };
            assert_eq!((tool.as_str(), action.is_some()), (wrong.0, matches!(wrong.0, "run_action" | "press_button")));
            // The second answer is a harmless one: it runs.
            let (_, calls, _) = say("ru", &ctx, phrase, &[wrong.clone(), read.clone()]);
            assert_eq!(calls, [ToolCall::ReadAloud], "{wrong:?}");
        }
        // A second miss: nothing runs, and the answer says it was not understood.
        let (s, calls, asked) = say("ru", &ctx, phrase, &[lock.clone(), sleep.clone()]);
        assert!(calls.is_empty() && asked.len() == 2, "{asked:?}");
        assert_eq!(s.info().reply_key, Some("voice.reply.didnt_get"));
        // With the word the choice counts: a lock runs at once (M52), a sleep still waits for the "yes".
        let (_, calls, _) = say("ru", &ctx, "заблокируй это дело", std::slice::from_ref(&lock));
        assert_eq!(calls.len(), 1, "{calls:?}");
        for (phrase, call) in [("пора спать компьютеру", &sleep)] {
            let (s, _, asked) = say("ru", &ctx, phrase, std::slice::from_ref(call));
            assert!(confirming(&s) && asked.len() <= 1, "{phrase}: {s:?}");
        }
        let (_, calls, _) = say("ru", &ctx, "запиши-ка нашу беседу", std::slice::from_ref(&note));
        assert_eq!(calls, [ToolCall::NotesRecord { start: Some(true) }]);
        assert!(!said(Danger::Lock, "открой блокнот") && !said(Danger::Lock, "what is on the clock"));
    }

    #[test]
    fn a_mode_that_does_not_exist_is_the_action_of_that_name_or_a_plain_answer() {
        let ctx = pc("ru");
        let table = Table::parse(table_text("ru")).unwrap();
        let env = Env { table: &table, ctx: &ctx, confirm_ms: CONFIRM_TIMEOUT_MS, dictate: false };
        let gone = |name: &str| {
            let (s, calls, _) = say("ru", &ctx, &format!("включи режим {name}"), &[]);
            assert!(matches!(calls.as_slice(), [ToolCall::ModeRun { .. }]), "{calls:?}");
            step(&s, Event::Executed(Err(format!("{}{name}", crate::voice::modes::NO_MODE))), 5_000, &env)
        };
        let (_, effects) = gone("Рабочий стол");
        assert_eq!(effects, [Effect::Execute(run_id("show-desktop"))]);
        let (s, effects) = gone("Игры");
        let info = s.info();
        assert!(effects.is_empty());
        assert_eq!((info.reply_key, info.reply_args.get("name").cloned()), (Some("voice.reply.no_mode"), Some("Игры".to_string())));
    }

    #[test]
    fn a_name_is_found_with_a_verb_on_either_side_and_two_of_a_name_are_nobody() {
        let mut ctx = pc("en");
        ctx.actions[0].name = "Music".into();
        let first = ctx.actions[0].id.clone();
        for (lang, phrase) in [("en", "Turn on music"), ("en", "music"), ("ja", "musicを開いて"), ("kk", "music аш"), ("de", "Öffne Music")] {
            let table = Table::parse(table_text(lang)).unwrap();
            assert_eq!(named(phrase, &ctx, &table).map(|c| c.args["id"].clone()), Some(json!(first)), "{lang} {phrase}");
        }
        let table = Table::parse(table_text("en")).unwrap();
        assert_eq!(named("delete music", &ctx, &table), None);
        ctx.actions[1].name = "Music".into();
        assert_eq!(named("open music", &ctx, &table), None);
        ctx.show_desktop = None;
        assert_eq!(named("minimize all windows", &ctx, &table).map(|c| c.tool), Some("show_desktop".to_string()));
    }

    /// T56.1: the owner's 60 phrases are understood as written, by a template or by the desktop phrases.
    #[test]
    fn the_owners_phrases_need_no_model() {
        let all: serde_json::Value = serde_json::from_str(include_str!("../../../../tools/voice-eval/record/phrases.json")).unwrap();
        let now = crate::assistant::Local::now();
        let call = |lang: &str, say: &str| {
            let table = Table::parse(table_text(lang)).unwrap();
            // A PC with the usual programs; a command for a program it does not have goes to the model.
            let ctx = crate::voice::intent_eval::eval_context(lang);
            let raw = match table.matches(say) {
                crate::voice::matcher::Match::Hit(i) => Some(RawCall { tool: i.tool, args: serde_json::Value::Object(i.args) }),
                _ => named(say, &ctx, &table),
            }?;
            if matches!(crate::voice::tools::validate(&raw, &ctx), crate::voice::tools::Resolved::Reject(_)) {
                return None;
            }
            let args = raw.args.as_object().map(|m| crate::voice::tools::normalize(&raw.tool, m, &now))?;
            Some((raw.tool, serde_json::Value::Object(args)))
        };
        for lang in ["ru", "kk", "en"] {
            for say in all[lang].as_array().unwrap().iter().map(|s| s.as_str().unwrap()) {
                assert!(call(lang, say).is_some(), "{lang}: {say}");
            }
        }
        for (lang, say) in [("ru", "открой браузер"), ("kk", "браузерді аш"), ("en", "open the browser")] {
            assert_eq!(call(lang, say), Some(("open_system".to_string(), json!({ "target": "browser" }))), "{lang}: {say}");
        }
        for (lang, say) in [("ru", "открой YouTube"), ("kk", "YouTube аш"), ("en", "open YouTube")] {
            assert_eq!(call(lang, say).map(|c| c.0), Some("open_site".to_string()), "{lang}: {say}");
        }
        // T56.4: heard on the owner's recording: the infinitive instead of the imperative.
        assert_eq!(call("ru", "Напомнить через 2 минуты выпить воды."), call("ru", "напомни через две минуты выпить воды"));
        // The same command as the phrase of another language that was understood before.
        assert_eq!(call("ru", "открой настройки"), call("kk", "параметрлерді аш"));
        assert_eq!(call("kk", "кідіртіп қой"), call("en", "pause"));
        let remind = call("kk", "екі минуттан кейін су ішуді еске сал").unwrap();
        assert_eq!((remind.0.as_str(), &remind.1["text"], &remind.1["inMinutes"]), ("remind", &json!("су ішуді"), &json!(2)));
        for (lang, say) in [("ru", "покажи рабочий стол"), ("kk", "жұмыс үстелін көрсет"), ("en", "show the desktop")] {
            assert_eq!(call(lang, say).map(|c| c.0), Some("show_desktop".to_string()), "{lang}: {say}");
        }
    }

    /// T36.1: the clock, the date and the desktop need no model, with or without an action of the user.
    #[test]
    fn the_time_the_date_and_the_desktop_need_no_model() {
        let mut ctx = pc("ru");
        let status = |topic| ToolCall::Status { topic };
        for phrase in ["Который час?", "Сколько времени?", "А сколько сейчас времени", "Сколько времени сейчас", "Подскажи время"] {
            let (_, calls, asked) = say("ru", &ctx, phrase, &[]);
            assert_eq!((calls, asked.len()), (vec![status(Topic::Time)], 0), "{phrase}");
        }
        for phrase in ["Какое сегодня число?", "Какой сегодня день недели", "Какой сегодня день", "Какая сегодня дата"] {
            let (_, calls, asked) = say("ru", &ctx, phrase, &[]);
            assert_eq!((calls, asked.len()), (vec![status(Topic::Date)], 0), "{phrase}");
        }
        // Another place, or a question that only starts alike, is for the model.
        for phrase in ["Сколько времени в Лондоне", "В Токио который час", "Сколько времени лететь до Луны", "Сколько времени варить яйцо"] {
            let (_, calls, asked) = say("ru", &ctx, phrase, &[]);
            assert_eq!((calls.len(), asked.len()), (0, 1), "{phrase}");
        }
        for phrase in ["Сверни все окна", "Покажи рабочий стол", "Сверни всё", "Сверни все приложения"] {
            let (_, calls, asked) = say("ru", &ctx, phrase, &[]);
            assert_eq!((calls, asked.len()), (vec![run_id("show-desktop")], 0), "{phrase}");
        }
        // No action of the user shows the desktop: the built-in Win+D.
        ctx.show_desktop = None;
        ctx.actions.retain(|a| a.id != "show-desktop");
        for phrase in ["Сверни все окна", "Покажи рабочий стол", "Сверни всё"] {
            let (s, calls, asked) = say("ru", &ctx, phrase, &[]);
            assert_eq!((calls, asked.len()), (vec![ToolCall::ShowDesktop], 0), "{phrase}: {s:?}");
        }
        // An action of the user with this very name wins over the built-in command.
        ctx.actions.push(crate::voice::tools::ActionRef { id: "mine".into(), name: "Сверни все окна".into() });
        let (_, calls, _) = say("ru", &ctx, "Сверни все окна", &[]);
        assert_eq!(calls, [run_id("mine")]);
        for lang in ["en", "kk", "de", "es", "fr", "pt", "zh", "ja", "hi", "ar"] {
            let table: serde_json::Value = serde_json::from_str(table_text(lang)).unwrap();
            for intent in table["intents"].as_array().unwrap() {
                let topic = match intent["args"]["topic"].as_str() {
                    Some("time") => Topic::Time,
                    Some("date") => Topic::Date,
                    _ => continue,
                };
                for pattern in &pats(&table, intent) {
                    let phrase = pattern.as_str().unwrap();
                    let (_, calls, _) = say(lang, &pc(lang), phrase, &[]);
                    assert_eq!(calls, [status(topic)], "{lang}: {phrase}");
                }
            }
        }
    }

    /// T38.2: every phrase of the tables for the new tools runs it without the model, in all 11 languages; an action
    /// of the user with this very name is meant instead.
    #[test]
    fn the_new_tools_of_every_table_need_no_model() {
        let mut wrong = Vec::new();
        for lang in ["en", "ru", "zh", "hi", "es", "ar", "fr", "pt", "de", "ja", "kk"] {
            let table: serde_json::Value = serde_json::from_str(table_text(lang)).unwrap();
            let ctx = pc(lang);
            let mut seen = std::collections::HashSet::new();
            for intent in table["intents"].as_array().unwrap() {
                let (tool, args) = (intent["tool"].as_str().unwrap(), &intent["args"]);
                let op = args["op"].as_str();
                // The commands of M50 (window switch and restore) have their own test in the matcher.
                let m50 = matches!((tool, op), ("window", Some("switch" | "restore" | "snap_left" | "snap_right")));
                if m50 || !(matches!(tool, "mic" | "window" | "help" | "discord") || matches!((tool, op), ("media", Some("seek")) | ("read_aloud", Some("stop")))) {
                    continue;
                }
                seen.insert(match op {
                    Some(op) => format!("{tool}:{op}"),
                    None => tool.to_string(),
                });
                for pattern in &pats(&table, intent) {
                    let pattern = pattern.as_str().unwrap();
                    let phrase = pattern.replace("{n}", "5");
                    let want = match (tool, op) {
                        ("mic", Some("mute")) => ToolCall::Mic(MicOp::Mute),
                        ("mic", Some("unmute")) => ToolCall::Mic(MicOp::Unmute),
                        ("mic", _) => ToolCall::Mic(MicOp::Toggle),
                        ("window", Some("maximize")) => ToolCall::Window(WindowOp::Maximize),
                        ("window", Some("minimize")) => ToolCall::Window(WindowOp::Minimize),
                        ("window", _) => ToolCall::Window(WindowOp::Close),
                        ("help", _) => ToolCall::Help,
                        ("discord", Some("mute")) => ToolCall::Quick(crate::voice::quick::Quick::Discord(crate::voice::quick::DiscordKey::Mute)),
                        ("discord", _) => ToolCall::Quick(crate::voice::quick::Quick::Discord(crate::voice::quick::DiscordKey::Deafen)),
                        ("read_aloud", _) => ToolCall::StopReading,
                        _ => {
                            let unit = args["seconds"].as_i64().unwrap();
                            let n = if pattern.contains("{n}") { 5 } else { 1 };
                            ToolCall::MediaSeek { seconds: (unit * n) as i32 }
                        }
                    };
                    let (_, calls, asked) = say(lang, &ctx, &phrase, &[]);
                    if calls != [want.clone()] || !asked.is_empty() {
                        wrong.push(format!("{lang} {phrase:?}: {calls:?}, wanted {want:?}"));
                    }
                }
            }
            assert_eq!(seen.len(), 11, "{lang}: {seen:?}");
        }
        assert!(wrong.is_empty(), "{}", wrong.join("
"));
        let mut ctx = pc("ru");
        ctx.actions.push(crate::voice::tools::ActionRef { id: "mine".into(), name: "Выключи микрофон".into() });
        let (_, calls, _) = say("ru", &ctx, "Выключи микрофон", &[]);
        assert_eq!(calls, [run_id("mine")]);
        // A negation closes nothing, and a window the model wants closed needs the word for it.
        let (_, calls, _) = say("ru", &pc("ru"), "не закрывай окно", &[("window", json!({ "op": "close" }))]);
        assert!(calls.is_empty(), "{calls:?}");
        let (_, calls, _) = say("ru", &pc("ru"), "покажи что-нибудь другое", &[("window", json!({ "op": "close" })), ("window", json!({ "op": "close" }))]);
        assert!(calls.is_empty(), "{calls:?}");
        // The model winds a track on a phrase with a word of winding; the next track it may not choose there.
        let (_, calls, _) = say("ru", &pc("ru"), "промотай чуть подальше", &[("media", json!({ "op": "seek", "seconds": 15 }))]);
        assert_eq!(calls, [ToolCall::MediaSeek { seconds: 15 }]);
        let (_, calls, _) = say("ru", &pc("ru"), "промотай чуть подальше", &[("media", json!({ "op": "next" }))]);
        assert!(calls.is_empty(), "{calls:?}");
    }

    /// T38.1: a removal needs a word for "list" or the name of a list the user has, by the table and by the model.
    #[test]
    fn a_removal_speaks_of_a_list() {
        let mut ctx = pc("ru");
        let remove = ("list_remove", json!({ "list": "машины", "item": "наклейку" }));
        for phrase in ["удали наклейку из машины", "убери наклейку с машины"] {
            let (s, calls, _) = say("ru", &ctx, phrase, &[remove.clone(), remove.clone()]);
            assert!(calls.is_empty() && !confirming(&s), "{phrase}: {s:?}");
        }
        let (_, calls, asked) = say("ru", &ctx, "удали молоко из списка покупок", &[]);
        assert_eq!((calls.len(), asked.len()), (1, 0), "{calls:?}");
        ctx.lists = vec!["Покупки".into()];
        let (_, calls, _) = say("ru", &ctx, "убери молоко из покупок", &[("list_remove", json!({ "list": "Покупки", "item": "молоко" }))]);
        assert_eq!(calls.len(), 1, "{calls:?}");
        // A tab is closed only when a tab is spoken of.
        let tab = ("ui_act", json!({ "action": "close_tab" }));
        let (s, calls, _) = say("ru", &pc("ru"), "закрой эту подсказку", &[tab.clone(), tab]);
        assert!(calls.is_empty() && !confirming(&s), "{s:?}");
    }

    /// T38.1: the model may close the window only when the phrase speaks of a window.
    #[test]
    fn a_window_is_closed_only_for_a_phrase_about_a_window() {
        let close = ("window", json!({ "op": "close" }));
        let (_, calls, _) = say("ru", &pc("ru"), "закрывай уже это вот окошко", std::slice::from_ref(&close));
        assert_eq!(calls, [ToolCall::Window(WindowOp::Close)]);
        let (s, calls, _) = say("ru", &pc("ru"), "закрой-ка вот этот браузер", &[close.clone(), close]);
        assert!(calls.is_empty() && !confirming(&s), "{s:?}");
        for lang in ["en", "ru", "zh", "hi", "es", "ar", "fr", "pt", "de", "ja", "kk"] {
            let table: serde_json::Value = serde_json::from_str(table_text(lang)).unwrap();
            for intent in table["intents"].as_array().unwrap().iter().filter(|i| i["tool"] == "window" && i["args"]["op"] == "close") {
                for pattern in &pats(&table, intent) {
                    assert!(said(Danger::Window, pattern.as_str().unwrap()), "{lang}: {pattern}");
                }
            }
        }
    }

    /// M51: the templates of an intent as they are matched ({v:group} is each verb of the group).
    fn pats(table: &serde_json::Value, intent: &serde_json::Value) -> Vec<serde_json::Value> {
        intent["patterns"].as_array().unwrap().iter().filter_map(|p| p.as_str()).flat_map(|p| crate::voice::matcher::Table::expand_raw(table, p)).map(serde_json::Value::String).collect()
    }

    /// Every command of the tables that is dangerous has the word the model would need for it.
    #[test]
    fn the_dangerous_commands_of_every_table_say_their_word() {
        let mut silent = Vec::new();
        for lang in ["en", "ru", "zh", "hi", "es", "ar", "fr", "pt", "de", "ja", "kk"] {
            let table: serde_json::Value = serde_json::from_str(table_text(lang)).unwrap();
            for intent in table["intents"].as_array().unwrap() {
                let danger = match (intent["tool"].as_str().unwrap(), intent["args"]["op"].as_str()) {
                    ("system", Some("lock")) => Danger::Lock,
                    ("system", Some("sleep")) => Danger::Sleep,
                    // M50: switching the PC off asks a "yes" too, and the model may choose it only on its word.
                    ("system", Some("shutdown" | "shutdown_in")) => Danger::Shutdown,
                    ("system", Some("restart")) => Danger::Restart,
                    ("system", Some("empty_recycle_bin")) => Danger::Remove,
                    ("notes_record", _) => Danger::Note,
                    ("mode_run", _) => Danger::Mode,
                    ("close_app", _) | ("window", Some("close")) => Danger::Close,
                    ("list_remove", _) => Danger::Remove,
                    ("memory_remove", _) => Danger::Forget,
                    _ => continue,
                };
                for pattern in &pats(&table, intent) {
                    let phrase = pattern.as_str().unwrap().replace("{name}", "x");
                    if !said(danger, &phrase) {
                        silent.push(format!("{lang} {danger:?}: {phrase}"));
                    }
                }
            }
        }
        assert!(silent.is_empty(), "{}", silent.join("\n"));
    }
}
