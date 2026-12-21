// T72.9: the starting actions get the names of the interface language once, at the first start; the user's own are never touched.
use std::sync::Arc;

use aisana_core::actions::testing::RecordingRunner;
use aisana_core::{Agent, AgentOptions, SaveResult};

async fn start(dir: &std::path::Path) -> Agent {
    Agent::start(AgentOptions { config_dir: Some(dir.to_path_buf()), port_override: Some(0), bind_override: Some("127.0.0.1".into()), client_dist: None, runner: Arc::new(RecordingRunner::default()), fixed_pair_code: None }).await.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_starting_actions_are_named_once_in_the_language_of_the_interface() {
    let dir = tempfile::tempdir().unwrap();
    let agent = start(dir.path()).await;
    assert!(!agent.localize_first_run_actions("en"), "English is what the file has");
    assert!(agent.localize_first_run_actions("ru"));
    assert_eq!(agent.actions().actions["vol-mute"].name(), "Без звука");
    assert_eq!(agent.actions().actions["media-next"].name(), "Следующий трек");
    assert!(!agent.localize_first_run_actions("de"), "only once: the names are not the starting ones any more");
    agent.shutdown().await;
    // The names are on disk: the next start keeps them.
    let again = start(dir.path()).await;
    assert_eq!(again.actions().actions["vol-mute"].name(), "Без звука");
    again.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn actions_the_user_has_changed_are_left_as_they_are() {
    let dir = tempfile::tempdir().unwrap();
    let agent = start(dir.path()).await;
    let mut actions = agent.actions();
    let mut value = serde_json::to_value(&actions).unwrap();
    value["actions"]["vol-mute"]["name"] = "My mute".into();
    actions = serde_json::from_value(value).unwrap();
    assert_eq!(agent.save_actions(actions), SaveResult::Saved);
    assert!(!agent.localize_first_run_actions("ru"));
    assert_eq!(agent.actions().actions["vol-mute"].name(), "My mute");
    assert_eq!(agent.actions().actions["media-next"].name(), "Next track");
    agent.shutdown().await;
}