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
    // Not set yet: the default list (password managers, terminals, the registry).
    let default = agent.assist_blocked_apps();
    for must in ["KeePass.exe", "1Password.exe", "Bitwarden.exe", "regedit.exe", "cmd.exe", "powershell.exe", "WindowsTerminal.exe"] {
        assert!(default.iter().any(|a| a == must), "{must}");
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
