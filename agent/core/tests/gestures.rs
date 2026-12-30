//! M44 «Жесты кнопки» (DATA_MODEL.md 3): `doubleActionId` and `holdActionId` in the Rust validator (same paths and
//! texts as shared/src/validate.ts), in the layout the phone gets, and an ordinary `press` of each of the three actions.

use std::sync::Arc;
use std::time::Duration;

use aisana_core::actions::testing::RecordingRunner;
use aisana_core::agent::SaveResult;
use aisana_core::config::default_actions;
use aisana_core::model::{ButtonItem, LayoutFile, LayoutItem};
use aisana_core::validate::validate_layout;
use aisana_core::{Agent, AgentOptions};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::time::timeout;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;

const FIXTURE: &str = include_str!("../../../shared/fixtures/layout.popup.json");

/// The fixture with the key `b-more` (first page, item 14) changed.
fn with(mutate: impl FnOnce(&mut ButtonItem)) -> LayoutFile {
    let mut layout: LayoutFile = serde_json::from_str(FIXTURE).expect("layout.popup.json parses");
    let button = layout
        .pages
        .iter_mut()
        .flat_map(|p| p.items.iter_mut())
        .find_map(|i| match i {
            LayoutItem::Button(b) if b.id == "b-more" => Some(b),
            _ => None,
        })
        .expect("the button exists");
    mutate(button);
    layout
}

fn problems(mutate: impl FnOnce(&mut ButtonItem)) -> Vec<(String, String)> {
    validate_layout(&with(mutate), &default_actions()).into_iter().map(|i| (i.path, i.message)).collect()
}

fn gestures(b: &mut ButtonItem) {
    b.action_id = Some("media-play".into());
    b.double_action_id = Some("media-next".into());
    b.hold_action_id = Some("media-prev".into());
}

/// T77.4: what was deleted is also said by a code, so that the window has its own words for it.
#[test]
fn what_was_deleted_has_a_code_for_the_window() {
    let layout = with(|b| {
        b.action_id = Some("gone".into());
        b.hold_action_id = Some("lost".into());
    });
    let codes: Vec<_> = validate_layout(&layout, &default_actions()).into_iter().map(|i| (i.path, i.code.unwrap_or_default(), i.arg.unwrap_or_default())).collect();
    let row = |path: &str, code: &str, arg: &str| (path.to_string(), code.to_string(), arg.to_string());
    assert_eq!(codes, [row("/pages/0/items/14", "action_gone", "gone"), row("/pages/0/items/14/holdActionId", "gesture_gone", "lost")]);
}

#[test]
fn gestures_name_actions_that_exist() {
    assert!(problems(gestures).is_empty());
    // A key that only opens a group may have them too.
    assert!(problems(|b| b.double_action_id = Some("media-next".into())).is_empty());
    assert_eq!(
        problems(|b| {
            b.double_action_id = Some("gone".into());
            b.hold_action_id = Some("lost".into());
        }),
        [
            ("/pages/0/items/14/doubleActionId".to_string(), "action \"gone\" no longer exists — choose another".to_string()),
            ("/pages/0/items/14/holdActionId".to_string(), "action \"lost\" no longer exists — choose another".to_string()),
        ]
    );
}

#[test]
fn a_confirmed_key_has_no_hold_action() {
    assert_eq!(
        problems(|b| {
            gestures(b);
            b.confirm = Some(true);
        }),
        [("/pages/0/items/14/holdActionId".to_string(), "a key that is confirmed by holding cannot have a hold action".to_string())]
    );
    assert!(problems(|b| {
        gestures(b);
        b.confirm = Some(false);
    })
    .is_empty());
    assert!(problems(|b| {
        gestures(b);
        b.hold_action_id = None;
        b.confirm = Some(true);
    })
    .is_empty());
}

#[tokio::test]
async fn the_phone_gets_the_gestures_and_presses_each_by_its_id() {
    let dir = tempfile::tempdir().unwrap();
    let runner = Arc::new(RecordingRunner::new());
    let agent = Agent::start(AgentOptions { bind_override: Some("127.0.0.1".into()), config_dir: Some(dir.path().to_path_buf()), client_dist: None, port_override: Some(0), runner: runner.clone(), fixed_pair_code: Some("TESTCDE2".into()) })
        .await
        .unwrap();
    assert!(matches!(agent.save_layout(with(gestures)), SaveResult::Saved));
    let saved = std::fs::read_to_string(dir.path().join("layout.json")).unwrap();
    assert!(saved.contains("\"doubleActionId\"") && saved.contains("\"holdActionId\""));

    let port = agent.status().listening.unwrap().port;
    let mut ws = connect_async(format!("ws://127.0.0.1:{port}/ws")).await.unwrap().0;
    let mut next = Vec::new();
    ws.send(Message::text(json!({ "t": "pair", "v": 1, "code": "TESTCDE2", "client": { "name": "test", "app": "web", "version": "0.0.0" } }).to_string())).await.unwrap();
    for (id, action) in ["media-play", "media-next", "media-prev", "gone"].into_iter().enumerate() {
        ws.send(Message::text(json!({ "t": "press", "id": id + 1, "actionId": action }).to_string())).await.unwrap();
        loop {
            let msg = timeout(Duration::from_secs(2), ws.next()).await.expect("timed out").expect("closed").unwrap();
            let Message::Text(text) = msg else { continue };
            let v: Value = serde_json::from_str(text.as_str()).unwrap();
            if v["t"] == "welcome" {
                next.push(v["state"]["layout"].to_string());
            }
            if v["t"] == "press_result" {
                assert_eq!(v["ok"], action != "gone", "{action}");
                break;
            }
        }
    }
    assert!(next[0].contains("\"holdActionId\":\"media-prev\""), "the phone gets the gestures");
    assert_eq!(runner.calls(), ["media-play", "media-next", "media-prev"]);
    agent.shutdown().await;
}
