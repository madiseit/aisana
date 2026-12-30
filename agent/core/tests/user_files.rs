//! T77.6: the files of the user after a byte order mark, zeros, a cut in the middle and while another program holds
//! them. What was there is never lost: it is read, kept as `.broken`, or left alone until it can be read and joined.

use std::fs;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::Arc;

use aisana_core::actions::DryRunner;
use aisana_core::agent::{Agent, AgentOptions};
use aisana_core::assistant::{Assistant, Local, When};
use aisana_core::auth::Devices;
use aisana_core::automations::Automations;
use aisana_core::config::{default_config, load_or_init, save_json_atomic};
use aisana_core::model::SwitchConfig;
use aisana_core::voice::dictation::DictationSettings;
use aisana_core::voice::extra::{Alarm, Alarms};
use aisana_core::voice::memory::Memory;
use aisana_core::voice::modes::{self, Mode};
use aisana_core::voice::timers::Timers;
use aisana_core::SaveResult;
use serde_json::{json, Value};

/// Another program that lets nobody else open the file.
fn hold(path: &Path) -> fs::File {
    fs::OpenOptions::new().read(true).share_mode(0).open(path).unwrap()
}

fn json_of(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

/// A store as the program holds it: how many records it has, and one more added and written.
trait Store {
    fn count(&self) -> usize;
    fn add(&mut self, n: usize);
}

struct Reminders(Assistant);
impl Store for Reminders {
    fn count(&self) -> usize {
        self.0.reminders_all().len()
    }
    fn add(&mut self, n: usize) {
        let _ = self.0.add_reminder(&format!("r{n}"), &When::InMinutes(60 + n as u32), &Local::now());
    }
}

struct Lists(Assistant);
impl Store for Lists {
    fn count(&self) -> usize {
        self.0.lists().len()
    }
    fn add(&mut self, n: usize) {
        // Names that are not taken for one another.
        let name = ["shopping", "garage", "holiday", "books", "films", "music", "doctor", "school", "travel"][n - 1];
        let _ = self.0.list_add(name, "milk");
    }
}

struct Clocks(Alarms);
impl Store for Clocks {
    fn count(&self) -> usize {
        self.0.list().len()
    }
    fn add(&mut self, n: usize) {
        self.0.add(Alarm { at: 4_000_000_000_000 + n as u64, hour: 7, minute: n as u32, label: None });
    }
}

struct Facts(Memory);
impl Store for Facts {
    fn count(&self) -> usize {
        self.0.all().len()
    }
    fn add(&mut self, n: usize) {
        let _ = self.0.add(&format!("fact number {n}"), 1);
    }
}

struct Modes(std::path::PathBuf);
impl Store for Modes {
    fn count(&self) -> usize {
        modes::load(&self.0).len()
    }
    fn add(&mut self, n: usize) {
        let mut all = modes::load(&self.0);
        all.push(Mode { name: format!("mode {n}"), apps: Vec::new(), focus_minutes: None });
        let _ = modes::write(&self.0, &all);
    }
}

struct Words(std::path::PathBuf);
impl Store for Words {
    fn count(&self) -> usize {
        DictationSettings::load(&self.0).dictionary.len()
    }
    fn add(&mut self, n: usize) {
        let mut settings = DictationSettings::load(&self.0);
        settings.dictionary.push(format!("word{n}"));
        let _ = settings.save(&self.0);
    }
}

struct Countdowns(Timers);
impl Store for Countdowns {
    fn count(&self) -> usize {
        self.0.list().len()
    }
    fn add(&mut self, n: usize) {
        self.0.add(Some(format!("t{n}")), 3600, 4_000_000_000_000);
    }
}

type Open = fn(&Path) -> Box<dyn Store>;

fn stores() -> Vec<(&'static str, Open)> {
    vec![
        ("reminders.json", |d| Box::new(Reminders(Assistant::load(d)))),
        ("lists.json", |d| Box::new(Lists(Assistant::load(d)))),
        ("alarms.json", |d| Box::new(Clocks(Alarms::load(d)))),
        ("memory.json", |d| Box::new(Facts(Memory::load(d)))),
        ("modes.json", |d| Box::new(Modes(d.to_path_buf()))),
        ("dictation.json", |d| Box::new(Words(d.to_path_buf()))),
        ("timers.json", |d| Box::new(Countdowns(Timers::load(d)))),
    ]
}

/// The file of one store with three records, and its bytes.
fn three(dir: &Path, name: &str, open: Open) -> Vec<u8> {
    let mut store = open(dir);
    for n in 1..=3 {
        store.add(n);
    }
    assert_eq!(store.count(), 3, "{name}");
    fs::read(dir.join(name)).unwrap()
}

#[test]
fn t776_a_byte_order_mark_zeros_and_a_cut() {
    for (name, open) in stores() {
        let good = {
            let dir = tempfile::tempdir().unwrap();
            three(dir.path(), name, open)
        };
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(name);
        fs::write(&path, [b"\xef\xbb\xbf".as_slice(), &good].concat()).unwrap();
        assert_eq!(open(dir.path()).count(), 3, "{name}: with a byte order mark");
        assert!(!dir.path().join(format!("{name}.broken")).exists(), "{name}");

        for (what, spoiled) in [("zeros", vec![0u8; good.len()]), ("a cut", good[..good.len() / 2].to_vec())] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join(name);
            fs::write(&path, &spoiled).unwrap();
            let mut store = open(dir.path());
            assert_eq!(store.count(), 0, "{name}: {what}");
            store.add(9);
            assert_eq!(open(dir.path()).count(), 1, "{name}: {what}");
            assert_eq!(fs::read(dir.path().join(format!("{name}.broken"))).unwrap(), spoiled, "{name}: {what} is kept as it was");
        }
    }
}

#[test]
fn t776_a_busy_file_is_not_written_over_and_is_joined_later() {
    for (name, open) in stores() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(name);
        let good = three(dir.path(), name, open);
        let held = hold(&path);
        let mut store = open(dir.path());
        assert_eq!(store.count(), 0, "{name}: nothing can be read");
        store.add(4);
        drop(held);
        assert_eq!(fs::read(&path).unwrap(), good, "{name}: not written over while it could not be read");
        store.add(5);
        let now = open(dir.path()).count();
        assert!(now == 4 || now == 5, "{name}: the three of the file and what was added: {now}");
    }
}

#[test]
fn t776_schedules() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("automations.json");
    let good = json!({ "version": 1, "items": [{ "id": "a", "name": "n", "on": true, "createdAt": "x", "trigger": { "type": "time", "at": "09:00", "days": [1] }, "steps": [{ "do": "music_play" }] }] }).to_string();
    fs::write(&path, format!("\u{feff}{good}")).unwrap();
    assert_eq!(Automations::load(dir.path()).list().len(), 1);
    let held = hold(&path);
    let store = Automations::load(dir.path());
    assert!(store.unread() && store.list().is_empty());
    drop(held);
    assert_eq!(store.list().len(), 1, "read as soon as it can be");
    for spoiled in [vec![0u8; good.len()], good.as_bytes()[..good.len() / 2].to_vec()] {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("automations.json"), &spoiled).unwrap();
        assert!(Automations::load(dir.path()).list().is_empty());
        assert_eq!(fs::read(dir.path().join("automations.json.broken")).unwrap(), spoiled);
    }
}

#[test]
fn t776_the_four_files_of_the_start() {
    let good = tempfile::tempdir().unwrap();
    load_or_init(good.path());
    for name in ["config.json", "actions.json", "layout.json", "devices.json"] {
        let original = fs::read(good.path().join(name)).unwrap();
        let cases = [("a byte order mark", [b"\xef\xbb\xbf".as_slice(), &original].concat()), ("zeros", vec![0u8; original.len()]), ("a cut", original[..original.len() / 2].to_vec())];
        for (what, content) in cases {
            let dir = tempfile::tempdir().unwrap();
            load_or_init(dir.path());
            fs::write(dir.path().join(name), &content).unwrap();
            let loaded = load_or_init(dir.path());
            let kept = dir.path().join(format!("{name}.broken"));
            if what == "a byte order mark" {
                assert!(loaded.issues.is_empty() && !kept.exists(), "{name}: {:?}", loaded.issues);
            } else {
                assert_eq!(fs::read(&kept).unwrap(), content, "{name}: {what}");
                assert_eq!(fs::read(dir.path().join(name)).unwrap(), content, "{name}: {what}, loading writes nothing");
            }
        }
    }
}

async fn start(dir: &Path) -> Agent {
    Agent::start(AgentOptions { config_dir: Some(dir.to_path_buf()), bind_override: Some("127.0.0.1".into()), client_dist: None, port_override: Some(0), runner: Arc::new(DryRunner), fixed_pair_code: None }).await.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn t776_busy_settings_are_joined_not_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let mut config = default_config();
    config.agent_name = "Study".into();
    config.collectors.focus = Some(SwitchConfig { enabled: false });
    config.collectors.media = Some(SwitchConfig { enabled: false });
    save_json_atomic(&dir.path().join("config.json"), &config).unwrap();
    load_or_init(dir.path());
    let phones = Devices::new(dir.path().join("devices.json"), load_or_init(dir.path()).devices);
    phones.create("Old phone");
    let before = fs::read(dir.path().join("config.json")).unwrap();
    let actions_before = json_of(&dir.path().join("actions.json"));

    let held: Vec<fs::File> = ["config.json", "actions.json", "layout.json", "devices.json"].iter().map(|n| hold(&dir.path().join(n))).collect();
    let agent = start(dir.path()).await;
    // While they are held nothing is written over them.
    let mut changed = agent.config();
    changed.update_check = Some(Default::default());
    assert!(matches!(agent.save_config(changed.clone()), SaveResult::Rejected(_)));
    drop(held);
    assert_eq!(fs::read(dir.path().join("config.json")).unwrap(), before);

    // Read again at the first write: the change is done to what the file holds.
    changed.autostart = true;
    assert_eq!(agent.save_config(changed), SaveResult::Saved);
    let written = json_of(&dir.path().join("config.json"));
    assert_eq!(written["agentName"], "Study");
    assert_eq!(written["apiToken"], json!(config.api_token), "the token of the file, not the one made for the fallback");
    assert_eq!(written["autostart"], true);
    let mut actions = agent.actions();
    actions.actions.insert("new-one".into(), serde_json::from_value(json!({ "name": "New", "type": "open_url", "url": "https://example.com" })).unwrap());
    assert_eq!(agent.save_actions(actions), SaveResult::Saved);
    let now = json_of(&dir.path().join("actions.json"));
    assert_eq!(now["actions"].as_object().unwrap().len(), actions_before["actions"].as_object().unwrap().len() + 1);
    assert_eq!(agent.save_layout(agent.layout()), SaveResult::Saved);
    assert!(json_of(&dir.path().join("layout.json"))["pages"][0]["items"].as_array().is_some_and(|i| !i.is_empty()), "the deck of the file is there");
    agent.shutdown().await;
}
