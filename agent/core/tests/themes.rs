// T65.7 p. 1: every theme of the picker is saved by the window's path and is what a phone is sent.
use std::sync::Arc;

use aisana_core::actions::testing::RecordingRunner;
use aisana_core::model::LayoutFile;
use aisana_core::{Agent, AgentOptions, SaveResult};

async fn start(dir: &std::path::Path) -> Agent {
    Agent::start(AgentOptions { config_dir: Some(dir.to_path_buf()), port_override: Some(0), bind_override: Some("127.0.0.1".into()), client_dist: None, runner: Arc::new(RecordingRunner::default()), fixed_pair_code: None }).await.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn each_of_the_four_themes_is_saved_and_survives_a_restart() {
    for theme in ["amoled", "studio", "moon", "glass"] {
        let dir = tempfile::tempdir().unwrap();
        let agent = start(dir.path()).await;
        // The window: `save_layout` gets the whole layout as JSON over IPC.
        let mut json = serde_json::to_value(agent.layout()).unwrap();
        json["display"]["theme"] = theme.into();
        assert_eq!(agent.save_layout(serde_json::from_value::<LayoutFile>(json).unwrap()), SaveResult::Saved, "{theme}");
        // The phone: the `layout` section of the state is this value.
        assert_eq!(serde_json::to_value(agent.layout()).unwrap()["display"]["theme"], theme);
        agent.shutdown().await;
        let again = start(dir.path()).await;
        assert_eq!(again.layout().display.theme.as_deref(), Some(theme));
        again.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_saved_material_is_read_as_moon() {
    let dir = tempfile::tempdir().unwrap();
    let agent = start(dir.path()).await;
    let mut json = serde_json::to_value(agent.layout()).unwrap();
    agent.shutdown().await;
    json["display"]["theme"] = "material".into();
    std::fs::write(dir.path().join("layout.json"), serde_json::to_string(&json).unwrap()).unwrap();
    let again = start(dir.path()).await;
    assert_eq!(again.layout().display.theme.as_deref(), Some("moon"));
    assert_eq!(again.save_layout(again.layout()), SaveResult::Saved);
    again.shutdown().await;
}

/// T65.7 p. 4: the chosen interface language is still there after a restart, and the language of speech does not touch it.
#[tokio::test(flavor = "multi_thread")]
async fn the_chosen_kazakh_survives_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let agent = start(dir.path()).await;
    let mut layout = agent.layout();
    layout.display.language = Some("kk".into());
    assert_eq!(agent.save_layout(layout), SaveResult::Saved);
    agent.shutdown().await;
    for _ in 0..2 {
        let again = start(dir.path()).await;
        assert_eq!(again.layout().display.language.as_deref(), Some("kk"));
        assert_eq!(aisana_core::tray_text::agent_language(again.layout().display.language.as_deref()), "kk");
        again.shutdown().await;
    }
}