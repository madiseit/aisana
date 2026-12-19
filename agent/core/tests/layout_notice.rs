//! T63.1: a `windows_layout` that leaves windows not found still succeeds; the agent counts it for the island.

use std::sync::Arc;

use aisana_core::actions::testing::RecordingRunner;
use aisana_core::config::{default_actions, default_config, save_json_atomic};
use aisana_core::model::{Action, SwitchConfig, WindowSpec, WindowState};
use aisana_core::{Agent, AgentOptions};

async fn start(runner: Arc<RecordingRunner>) -> (Agent, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let mut actions = default_actions();
    let windows = vec![WindowSpec { exe: "a.exe".into(), aumid: None, monitor: 0, rect: [0.0, 0.0, 0.5, 1.0], state: WindowState::Normal }];
    actions.actions.insert("lay".into(), Action::WindowsLayout { name: "Work".into(), toggle_var: None, windows });
    save_json_atomic(&dir.path().join("actions.json"), &actions).unwrap();
    let mut config = default_config();
    config.collectors.audio = Some(SwitchConfig { enabled: false });
    config.collectors.media = Some(SwitchConfig { enabled: false });
    config.collectors.focus = Some(SwitchConfig { enabled: false });
    save_json_atomic(&dir.path().join("config.json"), &config).unwrap();
    let agent = Agent::start(AgentOptions { bind_override: Some("127.0.0.1".to_string()), config_dir: Some(dir.path().to_path_buf()), client_dist: None, port_override: Some(0), runner, fixed_pair_code: None })
        .await
        .unwrap();
    (agent, dir)
}

#[tokio::test]
async fn missing_windows_do_not_fail_the_action_and_are_counted() {
    let runner = Arc::new(RecordingRunner::new().missing_windows(2));
    let (agent, _dir) = start(runner.clone()).await;
    assert_eq!(agent.layout_missing(), (0, 0));
    agent.execute("lay").await.expect("the action succeeds");
    assert_eq!(agent.layout_missing(), (1, 2));
    agent.execute("lay").await.unwrap();
    assert_eq!(agent.layout_missing(), (2, 2), "every run is a new notice");
    assert_eq!(runner.calls(), ["layout:1", "layout:1"]);
    agent.shutdown().await;
}

#[tokio::test]
async fn a_full_layout_says_nothing() {
    let runner = Arc::new(RecordingRunner::new());
    let (agent, _dir) = start(runner).await;
    agent.execute("lay").await.unwrap();
    assert_eq!(agent.layout_missing(), (0, 0));
    agent.shutdown().await;
}
