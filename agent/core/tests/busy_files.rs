//! T77.8: a file of the deck that another program holds at the start is not written by anybody until Aisana has read
//! it: no join, no fallback over it. Other files are joined, and a record is either saved or refused.

use std::fs;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use aisana_core::actions::DryRunner;
use aisana_core::agent::{Agent, AgentOptions};
use aisana_core::assistant::{Assistant, Local, When};
use aisana_core::config::{load_or_init, save_json_atomic};
use aisana_core::model::SwitchConfig;
use aisana_core::voice::memory::Memory;
use aisana_core::SaveResult;
use serde_json::{json, Value};

/// Another program that lets nobody else open the file.
fn hold(path: &Path) -> fs::File {
    fs::OpenOptions::new().read(true).share_mode(0).open(path).unwrap()
}

/// Another program that lets others read the file but not replace it (FILE_SHARE_READ).
fn hold_readable(path: &Path) -> fs::File {
    fs::OpenOptions::new().read(true).share_mode(1).open(path).unwrap()
}

fn json_of(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

/// A folder with a deck of 20 buttons, a PC name of its own and quiet collectors.
fn folder() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    load_or_init(dir.path());
    let mut config = load_or_init(dir.path()).config;
    config.agent_name = "Study".into();
    config.collectors.focus = Some(SwitchConfig { enabled: false });
    config.collectors.media = Some(SwitchConfig { enabled: false });
    save_json_atomic(&dir.path().join("config.json"), &config).unwrap();
    let mut layout = json_of(&dir.path().join("layout.json"));
    let buttons: Vec<Value> = (0..20).map(|n| button(n, "vol-up")).collect();
    layout["pages"][0]["items"] = buttons.into();
    fs::write(dir.path().join("layout.json"), serde_json::to_vec_pretty(&layout).unwrap()).unwrap();
    assert_eq!(load_or_init(dir.path()).layout.pages[0].items.len(), 20);
    dir
}

fn button(n: usize, action: &str) -> Value {
    json!({ "id": format!("key-{n}"), "kind": "button", "x": n % 7, "y": n / 7, "w": 1, "h": 1, "actionId": action })
}

fn buttons_on_disk(dir: &Path) -> usize {
    json_of(&dir.join("layout.json"))["pages"][0]["items"].as_array().unwrap().len()
}

async fn start(dir: &Path) -> Agent {
    Agent::start(AgentOptions { config_dir: Some(dir.to_path_buf()), bind_override: Some("127.0.0.1".into()), client_dist: None, port_override: Some(0), runner: Arc::new(DryRunner), fixed_pair_code: None }).await.unwrap()
}

/// Waits for what the agent does by itself.
async fn until(what: &str, mut done: impl FnMut() -> bool) {
    for _ in 0..100 {
        if done() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("never happened: {what}");
}

/// The page of the window with one more button in the last row.
fn with_button(layout: &aisana_core::model::LayoutFile, n: usize) -> aisana_core::model::LayoutFile {
    let mut layout = serde_json::to_value(layout).unwrap();
    layout["pages"][0]["items"].as_array_mut().unwrap().push(button(21 + n, "vol-up"));
    serde_json::from_value(layout).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn t778_a_busy_deck_keeps_its_twenty_buttons() {
    let dir = folder();
    let path = dir.path().join("layout.json");
    let held = hold(&path);
    let agent = start(dir.path()).await;
    let mut window = with_button(&agent.layout(), 0);
    assert!(matches!(agent.save_layout(window.clone()), SaveResult::Rejected(_)));
    drop(held);
    // The same window saves twice more before Aisana has read the file again.
    window = with_button(&window, 1);
    let _ = agent.save_layout(window.clone());
    window = with_button(&window, 2);
    let _ = agent.save_layout(window);
    assert_eq!(buttons_on_disk(dir.path()), 20, "nothing of the deck is lost");

    until("the deck is read again", || agent.layout().pages[0].items.len() == 20).await;
    assert_eq!(buttons_on_disk(dir.path()), 20);
    assert_eq!(agent.save_layout(with_button(&agent.layout(), 3)), SaveResult::Saved, "it can be written again");
    assert_eq!(buttons_on_disk(dir.path()), 21);
    agent.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn t778_a_file_freed_after_five_seconds_is_read_by_itself() {
    let dir = folder();
    let held = hold(&dir.path().join("layout.json"));
    let agent = start(dir.path()).await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert!(agent.layout().pages[0].items.is_empty());
    assert!(matches!(agent.add_template("media"), SaveResult::Rejected(_)), "not even half of a template");
    drop(held);
    until("the deck is read", || agent.layout().pages[0].items.len() == 20).await;
    assert_eq!(buttons_on_disk(dir.path()), 20);
    agent.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn t778_busy_settings_keep_the_name_and_the_key() {
    let dir = folder();
    let path = dir.path().join("config.json");
    let before = fs::read(&path).unwrap();
    let key = json_of(&path)["apiToken"].clone();
    let held = hold(&path);
    let agent = start(dir.path()).await;
    let mut window = agent.config();
    window.autostart = true;
    assert!(matches!(agent.save_config(window.clone()), SaveResult::Rejected(_)));
    assert!(agent.regenerate_api_token().is_err(), "the program does not write it either");
    assert!(aisana_core::backup::export_to(&agent, &dir.path().join("copy.aisana")).is_err(), "no copy of the fallback");
    drop(held);
    let _ = agent.save_config(window.clone());
    let _ = agent.save_config(window);
    assert_eq!(fs::read(&path).unwrap(), before, "the file is as it was");

    until("the settings are read", || agent.config().agent_name == "Study").await;
    assert_eq!(json!(agent.config().api_token), key);
    let mut config = agent.config();
    config.autostart = true;
    assert_eq!(agent.save_config(config), SaveResult::Saved);
    let written = json_of(&path);
    assert_eq!((&written["agentName"], &written["apiToken"], &written["autostart"]), (&json!("Study"), &key, &json!(true)));
    agent.shutdown().await;
}

/// The autostart entry of Windows follows the settings only once they have been read: the fallback says "off", and
/// following it would remove the entry of the user.
#[tokio::test(flavor = "multi_thread")]
async fn t778_busy_settings_say_nothing_about_autostart() {
    let dir = folder();
    let path = dir.path().join("config.json");
    let mut config = json_of(&path);
    config["autostart"] = true.into();
    fs::write(&path, serde_json::to_vec_pretty(&config).unwrap()).unwrap();
    let held = hold(&path);
    let agent = start(dir.path()).await;
    assert_eq!(agent.autostart_wanted(), None, "the fallback must not be followed");
    drop(held);
    until("the settings are read", || agent.autostart_wanted() == Some(true)).await;
    agent.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn t778_busy_actions_are_not_replaced() {
    let dir = folder();
    let path = dir.path().join("actions.json");
    let before = fs::read(&path).unwrap();
    let held = hold(&path);
    let agent = start(dir.path()).await;
    let mut window = agent.actions();
    window.actions.insert("new-one".into(), serde_json::from_value(json!({ "name": "New", "type": "open_url", "url": "https://example.com" })).unwrap());
    assert!(matches!(agent.save_actions(window.clone()), SaveResult::Rejected(_)));
    drop(held);
    let _ = agent.save_actions(window.clone());
    let _ = agent.save_actions(window);
    assert_eq!(fs::read(&path).unwrap(), before);
    until("the actions are read", || agent.actions().actions.len() > 1).await;
    assert_eq!(buttons_on_disk(dir.path()), 20);
    agent.shutdown().await;
}

/// The other files are joined: a reminder, a list item and a fact are either saved, or refused and not held.
#[test]
fn t778_a_record_of_a_busy_file_is_saved_or_refused() {
    let dir = tempfile::tempdir().unwrap();
    let now = Local::now();
    {
        let store = Assistant::load(dir.path());
        store.add_reminder("one", &When::InMinutes(60), &now).unwrap();
        store.list_add("shopping", "bread").unwrap();
        Memory::load(dir.path()).add("the first fact", 1).unwrap();
    }
    let names = ["reminders.json", "lists.json", "memory.json"];
    let held: Vec<fs::File> = names.iter().map(|n| hold(&dir.path().join(n))).collect();
    let (store, memory) = (Assistant::load(dir.path()), Memory::load(dir.path()));
    assert!(store.add_reminder("two", &When::InMinutes(70), &now).is_err());
    assert!(store.list_add("shopping", "milk").is_err());
    assert!(memory.add("the second fact", 2).is_err());
    assert!(store.reminders_all().is_empty() && store.lists().is_empty() && memory.all().is_empty(), "nothing is half saved");
    drop(held);

    // Read, but not replaceable: the write fails, nothing is kept of the request and nothing of the file is forgotten.
    let held: Vec<fs::File> = names.iter().map(|n| hold_readable(&dir.path().join(n))).collect();
    assert!(store.add_reminder("two", &When::InMinutes(70), &now).is_err());
    assert!(store.list_add("shopping", "milk").is_err());
    assert!(memory.add("the second fact", 2).is_err());
    assert_eq!((store.reminders_all().len(), store.lists()[0].items.len(), memory.all().len()), (1, 1, 1));
    drop(held);

    // The request repeated: one record each.
    store.add_reminder("two", &When::InMinutes(70), &now).unwrap();
    store.list_add("shopping", "milk").unwrap();
    memory.add("the second fact", 2).unwrap();
    let again = Assistant::load(dir.path());
    assert_eq!(again.reminders_all().len(), 2);
    assert_eq!(again.lists().len(), 1);
    assert_eq!(again.lists()[0].items.len(), 2);
    assert_eq!(Memory::load(dir.path()).all().len(), 2);
}
