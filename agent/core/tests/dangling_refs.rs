//! T77.5: a reference to something deleted is a warning, and a file that is partly spoiled loads the rest of it.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use aisana_core::actions::DryRunner;
use aisana_core::agent::{Agent, AgentOptions};
use aisana_core::config::{default_actions, default_config, default_layout, load_or_init, save_json_atomic};
use aisana_core::model::{ButtonItem, LayoutFile, LayoutItem, SwitchConfig};
use aisana_core::SaveResult;
use serde_json::{json, Value};

fn read(dir: &Path, name: &str) -> Value {
    serde_json::from_str(&fs::read_to_string(dir.join(name)).unwrap()).unwrap()
}

fn buttons(layout: &LayoutFile) -> usize {
    layout.pages.iter().flat_map(|p| &p.items).filter(|i| matches!(i, LayoutItem::Button(_))).count()
}

/// Twenty keys on one page; the first one runs `media-prev`, the others `media-next`.
fn twenty() -> LayoutFile {
    let mut layout = default_layout();
    layout.grid.cols = 7;
    layout.grid.rows = 4;
    layout.pages.truncate(1);
    layout.pages[0].items = (0..20)
        .map(|n| {
            let action = if n == 0 { "media-prev" } else { "media-next" };
            serde_json::from_value::<ButtonItem>(json!({ "id": format!("b{n}"), "x": n % 7, "y": n / 7, "w": 1, "h": 1, "actionId": action })).map(LayoutItem::Button).unwrap()
        })
        .collect();
    layout
}

fn write(dir: &Path, name: &str, value: &Value) {
    fs::write(dir.join(name), serde_json::to_string_pretty(value).unwrap()).unwrap();
}

async fn start(dir: &Path) -> Agent {
    if !dir.join("config.json").exists() {
        let mut config = default_config();
        config.collectors.focus = Some(SwitchConfig { enabled: false });
        config.collectors.media = Some(SwitchConfig { enabled: false });
        save_json_atomic(&dir.join("config.json"), &config).unwrap();
    }
    Agent::start(AgentOptions { config_dir: Some(dir.to_path_buf()), bind_override: Some("127.0.0.1".into()), client_dist: None, port_override: Some(0), runner: Arc::new(DryRunner), fixed_pair_code: None }).await.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn t775_deleting_a_used_action_keeps_the_deck() {
    let dir = tempfile::tempdir().unwrap();
    let first = start(dir.path()).await;
    assert_eq!(first.save_layout(twenty()), SaveResult::Saved);
    let mut actions = first.actions();
    actions.actions.remove("media-prev");
    assert_eq!(first.save_actions(actions), SaveResult::Saved);
    // While it runs: any change of the deck is saved, and a backup made now can be restored.
    assert_eq!(first.save_layout(first.layout()), SaveResult::Saved);
    let backup = dir.path().join("copy.aisanabackup");
    fs::write(&backup, aisana_core::backup::export(&first).unwrap()).unwrap();
    let preview = aisana_core::backup::preview(&first, &backup).unwrap_or_else(|e| panic!("{e}"));
    aisana_core::backup::apply(&first, &backup, &preview.digest).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(buttons(&first.layout()), 20);
    first.shutdown().await;

    // After a restart: twenty keys, none lost, and a change of the look writes twenty.
    let second = start(dir.path()).await;
    assert_eq!(buttons(&second.layout()), 20);
    let mut layout = second.layout();
    layout.display.accent = Some("#FF8800".into());
    assert_eq!(second.save_layout(layout), SaveResult::Saved);
    let disk: LayoutFile = serde_json::from_value(read(dir.path(), "layout.json")).unwrap();
    assert_eq!(buttons(&disk), 20);
    assert!(!dir.path().join("layout.json.broken").exists(), "nothing was left out");

    // The action comes back under its id: the key works again.
    let mut actions = second.actions();
    actions.actions.insert("media-prev".into(), default_actions().actions["media-prev"].clone());
    assert_eq!(second.save_actions(actions), SaveResult::Saved);
    second.shutdown().await;
}

#[test]
fn t775_one_bad_button_among_twenty() {
    let dir = tempfile::tempdir().unwrap();
    load_or_init(dir.path());
    let mut layout = serde_json::to_value(twenty()).unwrap();
    layout["pages"][0]["items"][3]["color"] = json!("red");
    layout["pages"][0]["items"][5]["w"] = json!("wide");
    layout["pages"][0]["items"][7]["x"] = json!(1);
    layout["pages"][0]["items"][7]["y"] = json!(0);
    write(dir.path(), "layout.json", &layout);
    let written = fs::read(dir.path().join("layout.json")).unwrap();

    let loaded = load_or_init(dir.path());
    let left: Vec<&str> = loaded.layout.pages[0].items.iter().map(|i| i.rect().0).collect();
    assert_eq!(left.len(), 17, "{left:?}");
    assert!(!left.contains(&"b3") && !left.contains(&"b5") && !left.contains(&"b7"), "the bad colour, the bad type, the later of two on one place: {left:?}");
    assert!(left.contains(&"b1"), "the first of two on one place stays");
    assert_eq!(loaded.issues.len(), 3, "{:?}", loaded.issues);
    assert_eq!(fs::read(dir.path().join("layout.json")).unwrap(), written, "loading writes nothing");
    assert_eq!(fs::read(dir.path().join("layout.json.broken")).unwrap(), written, "the untouched file is kept");
}

#[test]
fn t775_one_bad_action() {
    let dir = tempfile::tempdir().unwrap();
    load_or_init(dir.path());
    let mut actions = read(dir.path(), "actions.json");
    let count = actions["actions"].as_object().unwrap().len();
    actions["actions"]["from-a-newer-version"] = json!({ "name": "New", "type": "teleport" });
    actions["actions"]["bad-keys"] = json!({ "name": "Keys", "type": "hotkey", "keys": ["no-such-key"] });
    actions["actions"]["chain"] = json!({ "name": "Chain", "type": "sequence", "steps": [{ "actionId": "from-a-newer-version" }] });
    write(dir.path(), "actions.json", &actions);
    let written = fs::read(dir.path().join("actions.json")).unwrap();

    let loaded = load_or_init(dir.path());
    assert_eq!(loaded.actions.actions.len(), count + 1, "the sequence stays, its step is only without its action");
    assert!(loaded.actions.actions.contains_key("chain") && !loaded.actions.actions.contains_key("bad-keys"));
    let left_out: Vec<&str> = loaded.issues.iter().filter(|(f, _)| f == "actions.json").map(|(_, i)| i.path.as_str()).collect();
    assert_eq!(left_out, ["/actions/from-a-newer-version", "/actions/bad-keys/keys/0"]);
    assert_eq!(fs::read(dir.path().join("actions.json.broken")).unwrap(), written);
    assert!(!dir.path().join("layout.json.broken").exists(), "{:?}", loaded.issues);
}

#[test]
fn t775_a_file_that_is_not_read_at_all_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    load_or_init(dir.path());
    fs::write(dir.path().join("layout.json"), "{ half").unwrap();
    let loaded = load_or_init(dir.path());
    assert_eq!(buttons(&loaded.layout), 0);
    assert_eq!(fs::read_to_string(dir.path().join("layout.json.broken")).unwrap(), "{ half");
}
