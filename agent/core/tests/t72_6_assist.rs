// T72.6: the list "Do not touch" is checked, kept in config.json and comes back after a restart.
use std::sync::Arc;

use aisana_core::actions::testing::RecordingRunner;
use aisana_core::{Agent, AgentOptions};

async fn start(dir: &std::path::Path) -> Agent {
    Agent::start(AgentOptions { config_dir: Some(dir.to_path_buf()), port_override: Some(0), bind_override: Some("127.0.0.1".into()), client_dist: None, runner: Arc::new(RecordingRunner::default()), fixed_pair_code: None }).await.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_blocked_list_is_checked_and_survives_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let agent = start(dir.path()).await;
    // Not set yet: the owner's list is empty; password managers, terminals and the registry are always protected (T72.8).
    let default = agent.assist_blocked_apps();
    assert!(default.is_empty());
    let protected = aisana_core::voice::screentask::protected_apps();
    for must in ["KeePass.exe", "1Password.exe", "Bitwarden.exe", "regedit.exe", "cmd.exe", "powershell.exe", "WindowsTerminal.exe"] {
        assert!(protected.iter().any(|p| p.exe == must && !p.name.is_empty()), "{must}");
    }
    let too_many: Vec<String> = (0..51).map(|i| format!("p{i}.exe")).collect();
    for bad in [too_many, vec!["".into()], vec!["C:\\x\\a.exe".into()], vec!["a".repeat(65)]] {
        assert!(agent.set_assist_blocked_apps(bad).unwrap_err().starts_with("invalid_args"));
    }
    assert_eq!(agent.assist_blocked_apps(), default, "a refused list changes nothing");
    assert_eq!(agent.set_assist_blocked_apps(vec!["Bank.exe".into(), "bank.EXE".into()]).unwrap(), ["Bank.exe"]);
    agent.shutdown().await;

    let again = start(dir.path()).await;
    assert_eq!(again.assist_blocked_apps(), ["Bank.exe"]);
    // An empty list is the owner's choice, not "default".
    again.set_assist_blocked_apps(vec![]).unwrap();
    assert!(again.assist_blocked_apps().is_empty());
    again.shutdown().await;
}

/// T72.8: an old config that holds the protected names in `blockedApps` is read without them; a save drops them too.
#[tokio::test(flavor = "multi_thread")]
async fn an_old_config_loses_the_protected_names_from_the_owners_list() {
    let dir = tempfile::tempdir().unwrap();
    let mut config = aisana_core::config::default_config();
    config.assist = Some(aisana_core::model::AssistConfig { blocked_apps: Some(vec!["cmd.exe".into(), "Bank.exe".into(), "KeePass.EXE".into()]), mcp: None, smart: None });
    aisana_core::config::save_json_atomic(&dir.path().join("config.json"), &config).unwrap();
    let agent = start(dir.path()).await;
    assert_eq!(agent.assist_blocked_apps(), ["Bank.exe"]);
    assert_eq!(agent.set_assist_blocked_apps(vec!["regedit.exe".into(), "A.exe".into()]).unwrap(), ["A.exe"]);
    agent.shutdown().await;
}

/// T73.13: an app of Store is listed by its id; the frame it is drawn in is no program and is not kept.
#[tokio::test(flavor = "multi_thread")]
async fn t7313_an_app_of_store_is_listed_by_its_id_and_the_frame_never() {
    let dir = tempfile::tempdir().unwrap();
    let agent = start(dir.path()).await;
    let app = r"shell:AppsFolder\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App";
    assert_eq!(agent.set_assist_blocked_apps(vec![app.into(), "ApplicationFrameHost.exe".into()]).unwrap(), [app]);
    assert_eq!(agent.assist_blocked_apps(), [app]);
    for bad in [r"shell:AppsFolder\a b", r"shell:AppsFolder\..\x", "shell:Downloads"] {
        assert!(agent.set_assist_blocked_apps(vec![bad.into()]).is_err(), "{bad}");
    }
    agent.shutdown().await;
}
