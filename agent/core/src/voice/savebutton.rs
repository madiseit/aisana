//! T44.2: "save this as a button". The commands of the last request that was done become a `sequence` of actions and a
//! button in the first free cell of the current page, after a "yes". Only commands that an action can do exactly the same
//! are saved: nothing of a button is free text of the user but its caption.

use std::collections::HashSet;

use serde_json::json;

use super::addbutton::{body_of, free_cell, new_id};
use super::tools::{MicOp, ToolCall, VolumeOp};
use crate::model::{Action, ActionsFile, AudioOp, ButtonItem, LayoutFile, LayoutItem, MediaOp, SequenceStep};

/// i18n `voice.reply.save_nothing`.
pub const NOTHING: &str = "Say a command first";
/// i18n `voice.reply.cant_save`.
pub const CANT_SAVE: &str = "This cannot be saved as a button";
/// i18n `voice.reply.page_full`.
pub const PAGE_FULL: &str = "The page is full";

/// The longest caption of the button, in characters.
const MAX_LABEL: usize = 12;
/// What the next step waits for after a program or a site was opened.
const OPENING_MS: i64 = 1_500;
/// The words the assistant is called by: they are no part of a caption.
const NAMES: &[&str] = &["aisana", "isana", "айсана", "айсаны", "アイサナ", "艾萨娜", "آيسانا", "आइसाना"];

/// A request that was done: its commands in their order and what was said.
#[derive(Debug, Clone, PartialEq)]
pub struct Saved {
    pub calls: Vec<ToolCall>,
    pub said: String,
}

pub fn reason_key(why: &str) -> Option<&'static str> {
    match why {
        NOTHING => Some("voice.reply.save_nothing"),
        CANT_SAVE => Some("voice.reply.cant_save"),
        PAGE_FULL => Some("voice.reply.page_full"),
        _ => None,
    }
}

/// The caption: what was said, without the name of the assistant, cut to `MAX_LABEL` characters.
pub fn label(said: &str) -> String {
    let mut words: Vec<&str> = said.split_whitespace().collect();
    while words.len() > 1 && NAMES.contains(&words[0].trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase().as_str()) {
        words.remove(0);
    }
    let text = words.join(" ");
    let text = text.trim_end_matches(|c: char| ".!?,;:。！？，、،".contains(c));
    let mut chars = text.chars();
    let text: String = chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default();
    if text.chars().count() <= MAX_LABEL {
        return text;
    }
    let cut: String = text.chars().take(MAX_LABEL - 1).collect();
    format!("{}…", cut.trim_end())
}

/// Whether an action does exactly what this command did.
fn has_action(call: &ToolCall) -> bool {
    matches!(call, ToolCall::RunAction { .. } | ToolCall::Ha { .. } | ToolCall::Mic(MicOp::Toggle) | ToolCall::NotesRecord { start: None } | ToolCall::Volume(VolumeOp::Up | VolumeOp::Down)) || super::host::tool_action(call).is_ok()
}

pub fn can_save(calls: &[ToolCall]) -> bool {
    !calls.is_empty() && calls.iter().all(has_action)
}

/// The action of a command that is not an action of the user already.
pub(crate) fn action_of(call: &ToolCall, name: String) -> Option<Action> {
    let toggle_var = None;
    Some(match call {
        ToolCall::Ha { entity_id, service, name } => Action::Ha { name: name.clone(), toggle_var, entity_id: entity_id.clone(), service: *service },
        ToolCall::Mic(MicOp::Toggle) => Action::Audio { name, toggle_var, op: AudioOp::MicToggle },
        ToolCall::NotesRecord { start: None } => Action::NotesRecord { name, toggle_var },
        // A button keeps the key of Windows (a step of 2), as the buttons of the pult do (T61.2).
        ToolCall::Volume(VolumeOp::Up) => Action::Media { name, toggle_var, op: MediaOp::VolUp },
        ToolCall::Volume(VolumeOp::Down) => Action::Media { name, toggle_var, op: MediaOp::VolDown },
        _ => {
            let (mut action, _) = super::host::tool_action(call).ok()?;
            // A program keeps its own name; the rest is named after the button.
            if !matches!(call, ToolCall::OpenApp { .. }) {
                let mut v = serde_json::to_value(&action).ok()?;
                v["name"] = json!(name);
                action = serde_json::from_value(v).ok()?;
            }
            action
        }
    })
}

/// The id of an equal action that exists, else of the new one.
fn keep(actions: &mut ActionsFile, action: Action, base: &str) -> String {
    let wanted = body_of(&action);
    if let Some((id, _)) = actions.actions.iter().find(|(_, a)| body_of(a) == wanted) {
        return id.clone();
    }
    let id = new_id(base, &actions.actions.keys().cloned().collect());
    actions.actions.insert(id.clone(), action);
    id
}

/// The new files with the button. Nothing is written here; the caller saves through the checked save.
pub fn build(label: &str, calls: &[ToolCall], page_id: &str, actions: &ActionsFile, layout: &LayoutFile) -> Result<(ActionsFile, LayoutFile), String> {
    if !can_save(calls) {
        return Err(CANT_SAVE.to_string());
    }
    let page = layout.pages.iter().position(|p| p.id == page_id).ok_or("The page is gone")?;
    let (x, y) = free_cell(&layout.pages[page], i32::from(layout.grid.cols), i32::from(layout.grid.rows)).ok_or_else(|| PAGE_FULL.to_string())?;

    let mut new_actions = actions.clone();
    let mut steps: Vec<SequenceStep> = Vec::new();
    let mut opened = false;
    // A key that locks or sleeps the PC, or runs an action that is held to be confirmed, is held too.
    let mut confirm = false;
    for (n, call) in calls.iter().enumerate() {
        if opened {
            steps.push(SequenceStep::Wait { delay_ms: OPENING_MS });
        }
        let ids = match call {
            ToolCall::RunAction { action_id } => {
                confirm |= layout.pages.iter().flat_map(|p| &p.items).any(|i| matches!(i, LayoutItem::Button(b) if b.confirm == Some(true) && b.action_id.as_deref() == Some(action_id)));
                match new_actions.actions.get(action_id) {
                    // A sequence cannot hold a sequence: its steps are taken over.
                    Some(Action::Sequence { steps: own, .. }) => {
                        steps.extend(own.iter().cloned());
                        None
                    }
                    Some(_) => Some(action_id.clone()),
                    None => return Err(CANT_SAVE.to_string()),
                }
            }
            _ => {
                let action = action_of(call, format!("{label} {}", n + 1)).ok_or_else(|| CANT_SAVE.to_string())?;
                Some(keep(&mut new_actions, action, "saved-step"))
            }
        };
        steps.extend(ids.map(|action_id| SequenceStep::Run { action_id }));
        opened = matches!(call, ToolCall::OpenApp { .. } | ToolCall::OpenUrl { .. });
    }
    confirm |= steps.iter().any(|s| matches!(s, SequenceStep::Run { action_id } if matches!(new_actions.actions.get(action_id), Some(Action::System { .. }))));
    if steps.len() > 10 {
        return Err(CANT_SAVE.to_string());
    }
    let id = new_id("saved", &new_actions.actions.keys().cloned().collect());
    new_actions.actions.insert(id.clone(), Action::Sequence { name: label.to_string(), toggle_var: None, steps });

    let items: HashSet<String> = layout.pages.iter().flat_map(|p| p.items.iter().map(|i| i.rect().0.to_string())).collect();
    let mut button = json!({ "id": new_id("v-saved", &items), "x": x, "y": y, "w": 1, "h": 1, "label": label, "icon": "lucide:zap", "actionId": id });
    if confirm {
        button["confirm"] = json!(true);
    }
    let button: ButtonItem = serde_json::from_value(button).map_err(|e| format!("The button is invalid: {e}"))?;
    let mut new_layout = layout.clone();
    new_layout.pages[page].items.push(LayoutItem::Button(button));
    Ok((new_actions, new_layout))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{default_actions, default_layout};
    use crate::model::SystemOp;
    use crate::validate::{validate_actions, validate_layout};

    fn empty() -> LayoutFile {
        let mut l = default_layout();
        l.pages.truncate(1);
        l.pages[0].items.clear();
        l
    }

    fn open(name: &str) -> ToolCall {
        ToolCall::OpenApp { name: name.into(), program: format!("C:\\Apps\\{name}.exe") }
    }

    fn made(calls: &[ToolCall], actions: &ActionsFile) -> (ActionsFile, ButtonItem, Vec<SequenceStep>) {
        let layout = empty();
        let (a, l) = build("Test", calls, &layout.pages[0].id.clone(), actions, &layout).unwrap();
        assert!(validate_actions(&a).is_empty(), "{:?}", validate_actions(&a));
        assert!(validate_layout(&l, &a).is_empty(), "{:?}", validate_layout(&l, &a));
        let LayoutItem::Button(b) = l.pages[0].items[0].clone() else { panic!() };
        let Some(Action::Sequence { steps, .. }) = a.actions.get(b.action_id.as_deref().unwrap()).cloned() else { panic!("a sequence") };
        (a, b, steps)
    }

    #[test]
    fn a_chain_becomes_a_sequence_with_a_pause_after_a_program_is_opened() {
        let (a, button, steps) = made(&[open("Discord"), ToolCall::Volume(VolumeOp::Up), ToolCall::Media(MediaOp::Next)], &default_actions());
        let kinds: Vec<String> = steps
            .iter()
            .map(|s| match s {
                SequenceStep::Wait { delay_ms } => format!("wait {delay_ms}"),
                SequenceStep::Run { action_id } => match &a.actions[action_id] {
                    Action::Launch { name, .. } => format!("launch {name}"),
                    Action::Media { op, .. } => format!("media {op:?}"),
                    other => format!("{other:?}"),
                },
            })
            .collect();
        assert_eq!(kinds, ["launch Discord", "wait 1500", "media VolUp", "media Next"]);
        assert_eq!((button.x, button.y, button.label.as_deref(), button.confirm), (0, 0, Some("Test"), None));
    }

    #[test]
    fn equal_actions_are_reused_and_a_sequence_of_the_user_is_taken_apart() {
        let mut actions = default_actions();
        actions.actions.insert("night".into(), Action::Sequence { name: "Night".into(), toggle_var: None, steps: vec![SequenceStep::Run { action_id: "media-play".into() }, SequenceStep::Wait { delay_ms: 100 }] });
        let (a, _, steps) = made(&[ToolCall::RunAction { action_id: "night".into() }, ToolCall::Media(MediaOp::PlayPause)], &actions);
        let play = SequenceStep::Run { action_id: "media-play".into() };
        assert_eq!(steps, [play.clone(), SequenceStep::Wait { delay_ms: 100 }, play]);
        assert_eq!(a.actions.len(), actions.actions.len() + 1, "only the new sequence");
    }

    #[test]
    fn a_key_that_locks_the_pc_is_held_to_be_confirmed() {
        let (_, button, _) = made(&[ToolCall::System(SystemOp::Lock)], &default_actions());
        assert_eq!(button.confirm, Some(true));
    }

    #[test]
    fn what_no_action_can_do_is_not_saved() {
        for call in [ToolCall::MediaPlay, ToolCall::CloseApp { name: "x".into(), program: "x.exe".into() }, ToolCall::YoutubePlay { query: "x".into() }, ToolCall::Volume(VolumeOp::Set(30)), ToolCall::Help] {
            assert!(!can_save(&[open("Discord"), call.clone()]), "{call:?}");
        }
        assert!(!can_save(&[]));
        let layout = empty();
        let gone = [ToolCall::RunAction { action_id: "gone".into() }];
        assert_eq!(build("x", &gone, &layout.pages[0].id, &default_actions(), &layout).unwrap_err(), CANT_SAVE);
    }

    #[test]
    fn a_full_page_says_so() {
        let mut full = empty();
        for y in 0..i32::from(full.grid.rows) {
            for x in 0..i32::from(full.grid.cols) {
                full.pages[0].items.push(serde_json::from_value(json!({ "kind": "clock", "id": format!("c{x}-{y}"), "x": x, "y": y, "w": 1, "h": 1 })).unwrap());
            }
        }
        assert_eq!(build("x", &[open("Discord")], &full.pages[0].id, &default_actions(), &full).unwrap_err(), PAGE_FULL);
    }

    #[test]
    fn the_caption_is_what_was_said_in_at_most_12_characters() {
        assert_eq!(label("открой дискорд и сделай громче."), "Открой диск…");
        assert_eq!(label("Айсана, тише!"), "Тише");
        assert_eq!(label("next track"), "Next track");
        assert_eq!(label("打开计算器。"), "打开计算器");
        assert!(label("открой калькулятор").chars().count() <= 12);
    }
}
