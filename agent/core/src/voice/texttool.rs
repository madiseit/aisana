//! T79.3 (PROTOCOL.md 11): the "Text" window of the island. One at a time, in the memory only: the text, what was asked
//! and the answer are never written to disk or to a log. The text is data: nothing in it is obeyed. Here the state of the
//! window; who answers (the big model of the smart mode or the model of this PC) is the `Engine`.

use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use super::clipboard::Grabbed;
use super::target::Spot;
use super::textops::{self, Op};
use crate::voice::pipeline::BoxFut;

/// The temperature of the same question asked again: "another variant".
const AGAIN: f64 = 0.8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Translate,
    Fix,
    Shorter,
    Politer,
    Explain,
}

impl Action {
    pub fn op(self) -> Op {
        match self {
            Action::Translate => Op::Translate,
            Action::Fix => Op::Fix,
            Action::Shorter => Op::Shorter,
            Action::Politer => Op::Polite,
            Action::Explain => Op::Explain,
        }
    }
}

/// `text_tool_get` and the event `aisana://text_tool`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextTool {
    pub id: String,
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<Action>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    /// `empty`, `working`, `result`, `error` or `no_smart`.
    pub state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_key: Option<&'static str>,
    pub can_replace: bool,
}

/// Why there is no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// No model answers texts: the smart mode is off and this PC has no smart answers.
    NoSmart,
    /// A key of `voice.reply.*`.
    Failed(&'static str),
}

/// Who answers.
pub trait Engine: Send + Sync {
    fn ask(&self, op: Op, target: Option<String>, text: String, temperature: f64) -> BoxFut<Result<String, Why>>;
}

/// Where the text was taken from.
#[derive(Debug, Clone, Default)]
pub struct From {
    pub spot: Option<Spot>,
    /// Text can be typed there.
    pub editable: bool,
}

struct Open {
    tool: TextTool,
    from: From,
    /// What the shown result was made of: the same again is another variant.
    made: Option<(Action, Option<String>, String)>,
    /// Counts the runs: an answer of an earlier one is dropped.
    run: u64,
    task: Option<tokio::task::AbortHandle>,
}

type Notify = Arc<dyn Fn(Option<TextTool>) + Send + Sync>;

#[derive(Default)]
pub struct Panel {
    open: Mutex<Option<Open>>,
    notify: Mutex<Option<Notify>>,
    watched: std::sync::atomic::AtomicBool,
}

impl Panel {
    pub fn on_change(&self, notify: Notify) {
        *self.notify.lock().unwrap() = Some(notify);
    }

    /// A window asked for the panel: from now on a text that cannot be replaced in place is answered there.
    pub fn watch(&self) {
        self.watched.store(true, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn watched(&self) -> bool {
        self.watched.load(std::sync::atomic::Ordering::Relaxed)
    }

    fn tell(&self, tool: Option<TextTool>) {
        let notify = self.notify.lock().unwrap().clone();
        if let Some(notify) = notify {
            notify(tool);
        }
    }

    pub fn get(&self) -> Option<TextTool> {
        self.open.lock().unwrap().as_ref().map(|o| o.tool.clone())
    }

    /// Changes the open window `id` and tells; `None`: another one is open, or none.
    fn change<T>(&self, id: &str, change: impl FnOnce(&mut Open) -> T) -> Option<T> {
        let (out, tool) = {
            let mut open = self.open.lock().unwrap();
            let o = open.as_mut().filter(|o| o.tool.id == id)?;
            let out = change(o);
            (out, o.tool.clone())
        };
        self.tell(Some(tool));
        Some(out)
    }

    /// Opens the window over the selection `taken`; a new one takes the place of the old one.
    pub fn open(&self, taken: Result<String, &'static str>, from: From) -> TextTool {
        let (source, state, error_key) = match taken {
            Ok(text) => (text, "empty", None),
            // Nothing selected is no error: the text can be put in by hand.
            Err(key) if key == "voice.reply.select_text" => (String::new(), "empty", None),
            Err(key) => (String::new(), "error", Some(key)),
        };
        let tool = TextTool { id: format!("{:016x}", rand::random::<u64>()), source, action: None, lang: None, state, result: None, error_key, can_replace: false };
        let old = self.open.lock().unwrap().replace(Open { tool: tool.clone(), from, made: None, run: 0, task: None });
        if let Some(task) = old.and_then(|o| o.task) {
            task.abort();
        }
        self.tell(Some(tool.clone()));
        tool
    }

    /// `text_tool_run`. An unknown `id` is ignored. `last`: the language translated into before.
    #[allow(clippy::too_many_arguments)]
    pub fn run(self: &Arc<Self>, handle: &tokio::runtime::Handle, engine: Arc<dyn Engine>, id: &str, action: Action, lang: Option<String>, source: Option<String>, ui_lang: &str, last: Option<&str>) -> Result<(), String> {
        let invalid = || "invalid_args".to_string();
        if lang.as_deref().is_some_and(|l| action != Action::Translate || !textops::LANGS.contains(&l)) {
            return Err(invalid());
        }
        if source.as_ref().is_some_and(|s| s.chars().count() > textops::MAX_SELECTION) {
            return Err(invalid());
        }
        let Some(source) = source.or_else(|| self.open.lock().unwrap().as_ref().filter(|o| o.tool.id == id).map(|o| o.tool.source.clone())) else { return Ok(()) };
        if source.trim().is_empty() {
            return Err(invalid());
        }
        let lang = (action == Action::Translate).then(|| lang.unwrap_or_else(|| textops::unnamed_target(&source, ui_lang, last)));
        let asked = (action, lang.clone(), source.clone());
        let started = self.change(id, |o| {
            if let Some(task) = o.task.take() {
                task.abort();
            }
            o.run += 1;
            let again = o.made.as_ref() == Some(&asked);
            let t = &mut o.tool;
            (t.source, t.action, t.lang) = (source.clone(), Some(action), lang.clone());
            (t.state, t.result, t.error_key, t.can_replace) = ("working", None, None, false);
            (o.run, if again { AGAIN } else { 0.2 })
        });
        let Some((run, temperature)) = started else { return Ok(()) };
        let (panel, id) = (self.clone(), id.to_string());
        let own = id.clone();
        let task = handle.spawn(async move {
            let answer = engine.ask(action.op(), lang, source.clone(), temperature).await;
            panel.finish(&own, run, asked, answer);
        });
        if let Some(o) = self.open.lock().unwrap().as_mut().filter(|o| o.tool.id == id && o.run == run && o.tool.state == "working") {
            o.task = Some(task.abort_handle());
        }
        Ok(())
    }

    fn finish(&self, id: &str, run: u64, asked: (Action, Option<String>, String), answer: Result<String, Why>) {
        let tool = {
            let mut open = self.open.lock().unwrap();
            let Some(o) = open.as_mut().filter(|o| o.tool.id == id && o.run == run) else { return };
            o.task = None;
            let (action, source) = (asked.0, asked.2.clone());
            let answer = answer.and_then(|a| fit(action.op(), &source, &a).ok_or(Why::Failed("voice.reply.didnt_get")));
            match answer {
                Ok(result) => {
                    let t = &mut o.tool;
                    (t.state, t.result, t.can_replace) = ("result", Some(result), o.from.editable && action.op().replaces());
                    o.made = Some(asked);
                }
                Err(Why::NoSmart) => o.tool.state = "no_smart",
                Err(Why::Failed(key)) => (o.tool.state, o.tool.error_key) = ("error", Some(key)),
            }
            o.tool.clone()
        };
        self.tell(Some(tool));
    }

    /// `text_tool_stop`: the text stays.
    pub fn stop(&self, id: &str) {
        self.change(id, |o| {
            if let Some(task) = o.task.take() {
                task.abort();
            }
            o.run += 1;
            if o.tool.state == "working" {
                o.tool.state = "empty";
            }
        });
    }

    /// `text_tool_close`: nothing of it stays.
    pub fn close(&self, id: &str) {
        let closed = {
            let mut open = self.open.lock().unwrap();
            if !open.as_ref().is_some_and(|o| o.tool.id == id) {
                return;
            }
            open.take()
        };
        if let Some(task) = closed.and_then(|o| o.task) {
            task.abort();
        }
        self.tell(None);
    }

    /// Where the text of the window `id` came from.
    pub fn spot(&self, id: &str) -> Option<Spot> {
        self.open.lock().unwrap().as_ref().filter(|o| o.tool.id == id).and_then(|o| o.from.spot.clone())
    }

    /// The result of the window `id` and where its text came from, for "copy" and "replace".
    pub fn result(&self, id: &str) -> Option<(String, From, bool)> {
        let open = self.open.lock().unwrap();
        let o = open.as_ref().filter(|o| o.tool.id == id && o.tool.state == "result")?;
        Some((o.tool.result.clone()?, o.from.clone(), o.tool.can_replace))
    }
}

/// The answer as it is shown and pasted: a rewrite has to be a text of a length that can be the same text; an
/// explanation is shown whole.
fn fit(op: Op, source: &str, answer: &str) -> Option<String> {
    if op.replaces() {
        textops::accept_transform(op, source, answer)
    } else {
        let answer = answer.trim();
        (!answer.is_empty()).then(|| answer.to_string())
    }
}

/// The selection to open over, with the clipboard given back.
pub fn selection(taken: Result<Grabbed, String>, cb: &dyn super::clipboard::Clipboard) -> Result<String, &'static str> {
    match taken {
        Ok(grabbed) => {
            super::clipboard::give_back(cb, &grabbed);
            Ok(grabbed.text)
        }
        Err(e) if e == textops::TOO_LONG => Err("voice.reply.text_too_long"),
        Err(_) => Err("voice.reply.select_text"),
    }
}

#[cfg(test)]
#[path = "texttool_tests.rs"]
mod tests;
