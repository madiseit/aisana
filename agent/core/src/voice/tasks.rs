//! T71.3s: the feed of the "Talk" screen (PROTOCOL.md 9, `TaskCard`). One card for each request: from the words to the result.
//! Memory only. The pipeline's `publish` feeds it; chains of commands and the screen helper (T72.5) fill the steps.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use serde::Serialize;

use super::pipeline::{ConfirmInfo, Phase, Source, State, VoiceInfo};

/// Most cards kept.
pub const MAX_CARDS: usize = 30;
/// Most steps of a card.
pub const MAX_STEPS: usize = 20;
/// The words of a request are cut to this.
const MAX_HEARD: usize = 300;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Step {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<&'static str>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub args: BTreeMap<String, String>,
    /// `pending`, `running`, `done`, `failed` or `skipped`.
    pub state: &'static str,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Confirm {
    /// The number of this question: the answer names it (PROTOCOL 11).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub ask: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<&'static str>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub args: BTreeMap<String, String>,
    /// Paying and passwords: only a press answers, never a spoken yes.
    pub physical_only: bool,
    /// T75.7: a spoken word answers it now.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub voice: bool,
    /// T73.6: a question of an agent: it is answered by words written in the card (`task_answer`), there is no "yes".
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub answer: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskCard {
    pub id: String,
    /// `voice`, `text`, `phone` or `agent` (T73.1).
    pub source: &'static str,
    /// The name an agent gave itself, plain text (T73.1).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    pub heard: String,
    /// `working`, `confirm`, `done`, `failed`, `not_understood`, `cancelled` or `paused`.
    pub state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_key: Option<&'static str>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub reply_args: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confirm: Option<Confirm>,
    /// T76.6: the buttons of the question of this card, while it waits.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub choices: Option<super::choices::Choices>,
    pub steps: Vec<Step>,
    /// T80: a task of the smart mode; its steps come as the plan does, with no total.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub smart: bool,
    /// T80.9: a smart task that did not finish: what was done before it stopped, in the words of the model.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub done: Option<String>,
    /// T80.9: asking again is safe and may help.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub retry: bool,
    pub started_at: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<u64>,
}

/// What the card keeps besides what it shows.
#[derive(Debug, Clone, Default)]
struct Inner {
    card: Option<TaskCard>,
    /// Steps of a chain that are over, and the one that runs.
    chain_done: Vec<Step>,
    running: Option<ConfirmInfo>,
    pending: Vec<Step>,
    /// More than one step was seen: the list stays after the last one.
    chained: bool,
    /// Steps of a screen task, by their number.
    task: Vec<Step>,
    /// A task of the screen helper runs for this card: the request itself is over, the card is not.
    held: bool,
    /// T78.10: what runs for it is a guide or a recording, which waits while other requests come and go.
    guide: bool,
    typed: bool,
    /// T80: a task of the smart mode writes the steps of the card itself.
    own_steps: bool,
}

#[derive(Default)]
struct Cards {
    /// Oldest first.
    list: Vec<Inner>,
}

impl Cards {
    /// The oldest card goes when there are too many; the one of an agent or of the smart mode that works stays (T73.1).
    fn trim(&mut self) {
        if self.list.len() > MAX_CARDS {
            let at = self.list.iter().position(|i| i.card.as_ref().is_none_or(|c| c.source != "agent" && !c.smart || c.ended_at.is_some())).unwrap_or(0);
            self.list.remove(at);
        }
    }
}

/// T80.9: whether the island may still show how this smart task ended. `over`: the card the island has closed. The
/// island times its line itself; ten minutes are the end of it whatever happens.
pub fn line_kept(card: &TaskCard, over: &str, now: u64) -> bool {
    card.id != over && card.ended_at.is_some_and(|at| now.saturating_sub(at) < 600_000)
}

type Notify = Arc<dyn Fn(TaskCard) + Send + Sync>;

#[derive(Clone, Default)]
pub struct Tasks {
    cards: Arc<Mutex<Cards>>,
    notify: Arc<Mutex<Option<Notify>>>,
}

fn now_ms() -> u64 {
    crate::auth::now_ms()
}

fn cut(s: &str) -> String {
    s.chars().take(MAX_HEARD).collect()
}

impl Tasks {
    /// The card changed: who listens is told (the window of the PC).
    pub fn on_change(&self, notify: Notify) {
        *self.notify.lock().unwrap() = Some(notify);
    }

    /// The newest first.
    pub fn recent(&self) -> Vec<TaskCard> {
        self.cards.lock().unwrap().list.iter().rev().filter_map(|i| i.card.clone()).collect()
    }

    /// The request of this id was typed, not said: its card begins here, with the words.
    pub fn typed(&self, id: &str, text: &str) {
        let card = {
            let mut cards = self.cards.lock().unwrap();
            let mut card = TaskCard::new(id, "text");
            card.heard = cut(text);
            cards.list.push(Inner { typed: true, card: Some(card.clone()), ..Inner::default() });
            cards.trim();
            card
        };
        self.tell(Some(card));
    }

    /// T80.8 p.11: the card of typed words that only get an answer of their own: nothing was done for them.
    pub fn note(&self, id: &str, reply: &str, key: &'static str) {
        let changed = {
            let mut cards = self.cards.lock().unwrap();
            let Some(c) = cards.list.iter_mut().filter_map(|i| i.card.as_mut()).find(|c| c.id == id) else { return };
            (c.state, c.ended_at) = ("done", Some(now_ms()));
            (c.reply, c.reply_key) = (Some(reply.to_string()), Some(key));
            c.clone()
        };
        self.tell(Some(changed));
    }

    /// The card is given up by "stop" while it waits (a paused task, a question).
    pub fn cancel(&self, id: &str) {
        let changed = {
            let mut cards = self.cards.lock().unwrap();
            let Some(i) = cards.list.iter_mut().find(|i| i.card.as_ref().is_some_and(|c| c.id == id)) else { return };
            i.held = false;
            if let Some(c) = i.card.as_mut() {
                c.state = "cancelled";
                c.confirm = None;
                c.ended_at = Some(now_ms());
            }
            i.finish_steps(false);
            i.refresh();
            i.card.clone()
        };
        self.tell(changed);
    }

    /// A task of the screen helper begins or ends for the card of this id.
    pub fn hold(&self, id: &str, on: bool) {
        let changed = {
            let mut cards = self.cards.lock().unwrap();
            let Some(i) = cards.list.iter_mut().find(|i| i.card.as_ref().is_some_and(|c| c.id == id)) else { return };
            i.held = on;
            if on {
                i.task.clear();
                if let Some(c) = i.card.as_mut() {
                    c.state = "working";
                    c.ended_at = None;
                }
            }
            i.card.clone()
        };
        self.tell(changed);
    }

    /// T78.10: a guide or a recording begins for the card of this id; `hold(id, false)` ends it.
    pub fn hold_guide(&self, id: &str) {
        if let Some(i) = self.cards.lock().unwrap().list.iter_mut().find(|i| i.card.as_ref().is_some_and(|c| c.id == id)) {
            i.guide = true;
        }
        self.hold(id, true);
    }

    /// The card whose guide or recording runs.
    pub fn guide_id(&self) -> Option<String> {
        self.cards.lock().unwrap().list.iter().rev().find(|i| i.held && i.guide).and_then(|i| i.card.as_ref().map(|c| c.id.clone()))
    }

    /// T78.10: a request that did its work without an answer ("next" to a guide) is done, not given up.
    pub fn close(&self, id: &str) {
        let changed = {
            let mut cards = self.cards.lock().unwrap();
            let Some(i) = cards.list.iter_mut().find(|i| !i.held && i.card.as_ref().is_some_and(|c| c.id == id)) else { return };
            if let Some(c) = i.card.as_mut() {
                c.state = "done";
                c.ended_at = Some(now_ms());
            }
            i.finish_steps(true);
            i.refresh();
            i.card.clone()
        };
        self.tell(changed);
    }

    /// A step of the screen task of the card of this id: `step` from 1, `active: false` is the end.
    pub fn screen_step(&self, id: &str, step: u32, text: &str, active: bool) {
        let changed = {
            let mut cards = self.cards.lock().unwrap();
            let Some(i) = cards.list.iter_mut().find(|i| i.card.as_ref().is_some_and(|c| c.id == id)) else { return };
            if !active {
                for s in i.task.iter_mut().filter(|s| matches!(s.state, "running" | "pending")) {
                    s.state = "done";
                }
            } else if (1..=MAX_STEPS as u32).contains(&step) {
                let at = step as usize - 1;
                for s in i.task.iter_mut().take(at) {
                    if s.state == "running" {
                        s.state = "done";
                    }
                }
                while i.task.len() <= at {
                    i.task.push(Step { label: None, key: None, args: BTreeMap::new(), state: "pending" });
                }
                // The model is still thinking about the step: no words yet.
                i.task[at].state = "running";
                if !text.is_empty() {
                    i.task[at].label = Some(cut(text));
                }
            }
            i.refresh();
            i.card.clone()
        };
        self.tell(changed);
    }

    // ---- T73.1: the card of an agent, from the question to "Stop" ----

    pub fn agent_begin(&self, id: &str, agent: &str) {
        let mut card = TaskCard::new(id, "agent");
        card.heard = agent.to_string();
        card.agent = Some(agent.to_string());
        {
            let mut cards = self.cards.lock().unwrap();
            cards.list.push(Inner { card: Some(card.clone()), ..Inner::default() });
            cards.trim();
        }
        self.tell(Some(card));
    }

    /// T80: the card of the request `id` (a new one when it has none) becomes the card of a task of the smart mode. From
    /// now on its steps, questions and end are those of the task, not of the pipeline.
    pub fn smart_begin(&self, id: &str, request: &str) {
        let card = {
            let mut cards = self.cards.lock().unwrap();
            let at = match cards.list.iter().position(|i| i.card.as_ref().is_some_and(|c| c.id == id)) {
                Some(at) => at,
                None => {
                    cards.list.push(Inner { card: Some(TaskCard::new(id, "voice")), ..Inner::default() });
                    cards.list.len() - 1
                }
            };
            let inner = &mut cards.list[at];
            (inner.held, inner.own_steps) = (true, true);
            if let Some(c) = inner.card.as_mut() {
                (c.smart, c.state, c.ended_at, c.confirm) = (true, "working", None, None);
                (c.done, c.retry) = (None, false);
                c.heard = cut(request);
                c.steps.clear();
            }
            let card = inner.card.clone();
            cards.trim();
            card
        };
        self.tell(card);
    }

    /// The task of the smart mode is over: how it ended and in which words.
    pub fn smart_end(&self, id: &str, state: &'static str, reply: &str, key: &'static str, args: BTreeMap<String, String>, done: Option<String>, retry: bool) {
        let changed = {
            let mut cards = self.cards.lock().unwrap();
            let Some(i) = cards.list.iter_mut().find(|i| i.card.as_ref().is_some_and(|c| c.id == id && c.smart)) else { return };
            i.held = false;
            if let Some(c) = i.card.as_mut() {
                (c.state, c.confirm, c.ended_at) = (state, None, c.ended_at.or_else(|| Some(now_ms())));
                (c.reply, c.reply_key, c.reply_args) = (Some(reply.to_string()), Some(key), args);
                (c.done, c.retry) = (done, retry);
                for s in c.steps.iter_mut().filter(|s| s.state == "running") {
                    s.state = if state == "done" { "done" } else { "skipped" };
                }
            }
            i.card.clone()
        };
        self.tell(changed);
    }

    fn agent_card(&self, id: &str, change: impl FnOnce(&mut TaskCard)) {
        let changed = {
            let mut cards = self.cards.lock().unwrap();
            let Some(card) = cards.list.iter_mut().filter_map(|i| i.card.as_mut()).find(|c| c.id == id && c.ended_at.is_none()) else { return };
            change(card);
            card.clone()
        };
        self.tell(Some(changed));
    }

    /// A question of the agent or about it; `None`: it is answered or gone.
    pub fn agent_confirm(&self, id: &str, confirm: Option<Confirm>) {
        self.agent_card(id, |c| {
            c.state = if confirm.is_some() { "confirm" } else { "working" };
            c.confirm = confirm;
        });
    }

    /// The step that runs now; only the last `MAX_STEPS` are kept.
    pub fn agent_step(&self, id: &str, step: Step) {
        self.agent_card(id, |c| {
            c.steps.push(step);
            if c.steps.len() > MAX_STEPS {
                c.steps.remove(0);
            }
        });
    }

    pub fn agent_step_done(&self, id: &str, ok: bool) {
        self.agent_card(id, |c| {
            if let Some(s) = c.steps.last_mut().filter(|s| s.state == "running") {
                s.state = if ok { "done" } else { "failed" };
            }
        });
    }

    /// `done` or `cancelled`.
    pub fn agent_end(&self, id: &str, state: &'static str) {
        self.agent_card(id, |c| {
            c.state = state;
            c.confirm = None;
            c.ended_at = Some(now_ms());
            for s in c.steps.iter_mut().filter(|s| s.state == "running") {
                s.state = "skipped";
            }
        });
    }

    /// The id of the card that waits for a task of the screen helper, or the one in progress.
    pub fn held_id(&self) -> Option<String> {
        self.cards.lock().unwrap().list.iter().rev().find(|i| i.held && !i.guide).and_then(|i| i.card.as_ref().map(|c| c.id.clone()))
    }

    pub fn is_held(&self, id: &str) -> bool {
        self.cards.lock().unwrap().list.iter().any(|i| i.held && i.card.as_ref().is_some_and(|c| c.id == id))
    }

    /// The card `id` is on pause (`paused`): its task waits for a "yes" to go on.
    pub fn is_paused(&self, id: &str) -> bool {
        self.cards.lock().unwrap().list.iter().any(|i| i.card.as_ref().is_some_and(|c| c.id == id && c.state == "paused"))
    }

    /// Called with every state of the pipeline.
    pub fn update(&self, info: &VoiceInfo, state: &State) {
        let changed = {
            let mut cards = self.cards.lock().unwrap();
            let Some(id) = info.id.clone() else {
                // Given up before anything was heard: nothing to show. A card in progress ends as cancelled.
                if info.state == "idle" {
                    if let Some(i) = cards.list.iter_mut().rev().find(|i| i.card.as_ref().is_some_and(|c| matches!(c.state, "working" | "confirm") && c.source != "agent") && !i.held) {
                        if let Some(c) = i.card.as_mut() {
                            c.state = "cancelled";
                            c.ended_at = Some(now_ms());
                        }
                        i.finish_steps(false);
                        i.refresh();
                        let c = i.card.clone();
                        drop(cards);
                        return self.tell(c);
                    }
                }
                return;
            };
            let at = match cards.list.iter().position(|i| i.card.as_ref().is_some_and(|c| c.id == id)) {
                Some(at) => at,
                None => {
                    // Nothing is said yet: the card begins with the words.
                    if info.heard.is_none() {
                        return;
                    }
                    let source = match info.source {
                        Some(Source::Phone) => "phone",
                        _ => "voice",
                    };
                    cards.list.push(Inner { card: Some(TaskCard::new(&id, source)), ..Inner::default() });
                    cards.trim();
                    cards.list.len() - 1
                }
            };
            let inner = &mut cards.list[at];
            inner.apply(info, state);
            inner.card.clone()
        };
        self.tell(changed);
    }

    /// T76.6: the buttons of `card`; every other card has none.
    pub fn choices(&self, card: Option<(&str, &super::choices::Choices)>) {
        let changed: Vec<TaskCard> = {
            let mut cards = self.cards.lock().unwrap();
            cards
                .list
                .iter_mut()
                .filter_map(|i| i.card.as_mut())
                .filter_map(|c| {
                    let now = card.filter(|(id, _)| *id == c.id).map(|(_, choices)| choices.clone());
                    (c.choices != now).then(|| {
                        c.choices = now;
                        c.clone()
                    })
                })
                .collect()
        };
        for card in changed {
            self.tell(Some(card));
        }
    }

    fn tell(&self, card: Option<TaskCard>) {
        let (Some(card), Some(notify)) = (card, self.notify.lock().unwrap().clone()) else { return };
        notify(card);
    }
}

impl TaskCard {
    fn new(id: &str, source: &'static str) -> TaskCard {
        TaskCard {
            id: id.to_string(),
            source,
            agent: None,
            heard: String::new(),
            state: "working",
            reply: None,
            reply_key: None,
            reply_args: BTreeMap::new(),
            confirm: None,
            choices: None,
            steps: Vec::new(),
            smart: false,
            done: None,
            retry: false,
            started_at: now_ms(),
            ended_at: None,
        }
    }
}

impl Inner {
    fn apply(&mut self, info: &VoiceInfo, state: &State) {
        let typed = self.typed;
        let held = self.held;
        // A chain: what ran is a step done, what runs now is the step that runs, what is left is pending.
        let current = info.understood.clone().filter(|_| info.executing);
        // The end of the request closes the step that ran, by how it ended.
        let closing = matches!(info.state, "done" | "error") && !held || info.state == "idle";
        if current != self.running && !closing {
            if let Some(done) = self.running.take() {
                self.chain_done.push(step_of(&done, "done"));
            }
            self.running = current;
        }
        let Some(card) = self.card.as_mut() else { return };
        if let Some(heard) = &info.heard {
            card.heard = cut(heard);
        }
        if typed {
            card.source = "text";
        }
        // T80: the card of a task of the smart mode is the task's until it ends.
        if self.own_steps {
            return;
        }
        card.reply = info.reply.clone();
        card.reply_key = info.reply_key;
        card.reply_args = info.reply_args.clone();
        card.confirm = None;
        let ended = matches!(info.state, "done" | "error");
        card.state = match info.state {
            "confirm" => {
                let physical = match &state.phase {
                    Phase::Confirming { call, .. } => super::pipeline::press_only(&call.call),
                    _ => false,
                };
                card.confirm = info.confirm.as_ref().map(|c| Confirm { ask: c.ask.clone(), text: Some(c.text.clone()), key: c.key, args: c.args.clone(), physical_only: physical, answer: false, voice: c.voice });
                "confirm"
            }
            "done" if held => "working",
            "done" if info.reply_key == Some("voice.reply.task_paused") => "paused",
            "done" => "done",
            // A failure that only says "did not get it" is not a failure of the work.
            "error" if matches!(info.reply_key, Some("voice.reply.didnt_get" | "voice.reply.smart_offer" | "voice.reply.didnt_catch" | "voice.reply.no_speech")) => "not_understood",
            "error" => "failed",
            "idle" => "cancelled",
            _ => "working",
        };
        let over = ended && !held || info.state == "idle";
        card.ended_at = if over || card.state == "paused" { card.ended_at.or(Some(now_ms())) } else { None };
        if over {
            let ok = card.state == "done" || card.state == "paused";
            self.finish_steps(ok);
        }
        self.pending = state.rest.iter().take(MAX_STEPS).map(|p| Step { label: Some(cut(p)), key: None, args: BTreeMap::new(), state: "pending" }).collect();
        self.refresh();
    }

    /// The step that runs ends; what is left pending is skipped when the request did not succeed.
    fn finish_steps(&mut self, ok: bool) {
        if let Some(done) = self.running.take() {
            self.chain_done.push(step_of(&done, if ok { "done" } else { "failed" }));
        }
        if !ok {
            for s in self.task.iter_mut().filter(|s| matches!(s.state, "running" | "pending")) {
                s.state = "failed";
            }
        }
        self.pending.clear();
    }

    /// The steps of the card: the chain, then the screen task. One step alone is no list.
    fn refresh(&mut self) {
        if self.own_steps {
            return;
        }
        let mut steps: Vec<Step> = self.chain_done.clone();
        if let Some(r) = &self.running {
            steps.push(step_of(r, "running"));
        }
        steps.extend(self.pending.iter().cloned());
        let chain = steps.len();
        self.chained |= chain > 1;
        // A finished step without words (the model said none in the language of the owner) would be an empty line.
        steps.extend(self.task.iter().filter(|s| s.state != "done" || s.label.is_some() || s.key.is_some()).cloned());
        if !self.chained && self.task.is_empty() {
            steps.clear();
        }
        steps.truncate(MAX_STEPS);
        if let Some(c) = self.card.as_mut() {
            c.steps = steps;
        }
    }
}

fn step_of(info: &ConfirmInfo, state: &'static str) -> Step {
    Step { label: Some(info.text.clone()), key: info.key, args: info.args.clone(), state }
}

#[cfg(test)]
#[path = "tasks_tests.rs"]
mod tests;
