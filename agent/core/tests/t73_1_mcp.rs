//! T73.1: the MCP server "aisana-screen" (PROTOCOL.md 11) over real HTTP, with a made-up screen: who is let in, the consent, what is
//! never read or typed, what is asked about, and that the token stays on this PC.

use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use aisana_core::actions::DryRunner;
use aisana_core::mcp::{Desk, Limits};
use aisana_core::voice::chatmark::Chat;
use aisana_core::voice::guides::Guides;
use aisana_core::voice::highlight::{Highlighter, Recorder};
use aisana_core::voice::permit::Permit;
use aisana_core::voice::screenagent::{Patience, Seen, Shot};
use aisana_core::voice::screenhelp::UiAction;
use aisana_core::voice::screenrun::{NoGuideSink, Screen, ScreenRun};
use aisana_core::voice::screentask::Focused;
use aisana_core::voice::shellguard::ShellView;
use aisana_core::voice::tasks::{TaskCard, Tasks};
use aisana_core::voice::ui_snapshot::{Element, Rect, Snapshot};
use aisana_core::{Agent, AgentOptions};
use serde_json::{json, Value};

const SECRET: &str = "hunter2-never-told";
const DRAFT: &str = "draft-of-the-person";

/// A window of buttons 100 points apart; what happens to it is written down.
struct Fake {
    names: Mutex<Vec<(&'static str, &'static str)>>,
    process: Mutex<&'static str>,
    title: Mutex<&'static str>,
    focused: Mutex<Focused>,
    chat: Mutex<Option<(&'static str, &'static str)>>,
    window: AtomicU64,
    /// Counts the readings of the content of the window.
    reads: AtomicU64,
    /// The mouse never rests.
    restless: AtomicBool,
    input: AtomicU64,
    esc: AtomicBool,
    log: Mutex<Vec<String>>,
    /// What a folder window has selected, and what happens after the next text is typed.
    selected: Mutex<Vec<std::path::PathBuf>>,
    after_type: Mutex<Option<Box<dyn Fn() + Send>>>,
    /// T73.13: the person touches something right after our typing: the first look at the input mark sees ours.
    touch_after_type: AtomicBool,
}

impl Fake {
    fn new(process: &'static str, title: &'static str, names: &[(&'static str, &'static str)]) -> Arc<Fake> {
        Arc::new(Fake {
            names: Mutex::new(names.to_vec()),
            process: Mutex::new(process),
            title: Mutex::new(title),
            focused: Mutex::new(Focused { name: "Text".into(), editable: true, ..Focused::default() }),
            chat: Mutex::new(None),
            window: AtomicU64::new(7),
            reads: AtomicU64::new(0),
            restless: AtomicBool::new(false),
            input: AtomicU64::new(1),
            esc: AtomicBool::new(false),
            log: Mutex::default(),
            selected: Mutex::default(),
            after_type: Mutex::default(),
            touch_after_type: AtomicBool::new(false),
        })
    }
    fn did(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }
    fn elements(&self) -> Vec<Element> {
        self.names.lock().unwrap().iter().enumerate().map(|(i, (role, name))| Element { id: i as u32 + 1, role: (*role).into(), name: (*name).into(), automation_id: String::new(), rect: Rect { x: 100 * i as i32, y: 10, width: 80, height: 20 }, parent_name: String::new() }).collect()
    }
    /// Our own input: it does not move the mark, as with the hooks in place.
    fn note(&self, what: String) -> Result<(), String> {
        self.log.lock().unwrap().push(what);
        Ok(())
    }
}

impl Screen for Fake {
    fn snapshot(&self) -> Option<Snapshot> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        Some(Snapshot { elements: self.elements(), truncated: false, text: false })
    }
    fn read(&self) -> Option<Vec<Seen>> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        Some(self.elements().into_iter().map(|element| {
            let password = element.name == "Password";
            Seen { value: (element.role == "edit").then(|| if password { SECRET } else { "typed before" }.to_string()), enabled: true, password, element }
        }).collect())
    }
    fn shot(&self, _: &[String]) -> Option<Shot> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        Some(Shot { png: b"\x89PNG".to_vec(), width: 400, height: 20, place: Rect { x: 0, y: 0, width: 800, height: 40 } })
    }
    fn process(&self) -> String {
        self.process.lock().unwrap().to_string()
    }
    fn foreground(&self) -> u64 {
        self.window.load(Ordering::SeqCst)
    }
    fn tells_own_input(&self) -> bool {
        true
    }
    fn perform(&self, permit: &Permit, rect: Rect, action: UiAction) -> Result<String, String> {
        permit.check(self)?;
        self.note(format!("{} {}", action.name(), rect.x / 100)).map(|()| "Pressed".into())
    }
    fn now_ms(&self) -> u64 {
        0
    }
    fn click(&self) -> Option<(i32, i32)> {
        None
    }
    fn title(&self) -> String {
        self.title.lock().unwrap().to_string()
    }
    fn chat(&self) -> Option<Chat> {
        self.chat.lock().unwrap().map(|(to, draft)| Chat { to: to.into(), draft: draft.into() })
    }
    fn focused(&self) -> Focused {
        let mut focused = self.focused.lock().unwrap().clone();
        // As Windows does, the field has an identifier: two fields without one are never the same (T73.15).
        if focused.id.is_empty() {
            focused.id = "1.".into();
        }
        focused
    }
    fn type_text(&self, permit: &Permit, text: &str) -> Result<(), String> {
        permit.check(self)?;
        let done = self.note(format!("type {text}"));
        if self.touch_after_type.load(Ordering::SeqCst) {
            self.input.fetch_add(1, Ordering::SeqCst);
        }
        if let Some(then) = self.after_type.lock().unwrap().as_ref() {
            then();
        }
        done
    }
    fn shell_view(&self, _: u64) -> Option<ShellView> {
        Some(ShellView { folders: Vec::new(), selected: self.selected.lock().unwrap().clone() })
    }
    fn key(&self, permit: &Permit, key: &str) -> Result<(), String> {
        permit.check(self)?;
        self.note(format!("key {key}"))
    }
    fn open_app(&self, permit: &Permit, name: &str) -> Result<(), String> {
        permit.check(self)?;
        self.note(format!("open {name}"))
    }
    fn focus_window(&self, permit: &Permit, handle: u64) -> Result<(), String> {
        permit.check(self)?;
        self.window.store(handle, Ordering::SeqCst);
        Ok(())
    }
    fn input_mark(&self) -> u64 {
        if self.restless.load(Ordering::SeqCst) {
            self.input.fetch_add(1, Ordering::SeqCst);
        }
        self.input.load(Ordering::SeqCst)
    }
    fn esc_down(&self) -> bool {
        self.esc.load(Ordering::SeqCst)
    }
}

#[derive(Clone, Default)]
struct Capture(Arc<Mutex<Vec<u8>>>);

impl Write for Capture {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Everything the tests of this file log.
fn log() -> &'static Capture {
    static LOG: OnceLock<Capture> = OnceLock::new();
    LOG.get_or_init(|| {
        let log = Capture::default();
        let writer = log.clone();
        tracing_subscriber::fmt().with_writer(move || writer.clone()).with_max_level(tracing::Level::DEBUG).with_ansi(false).init();
        log
    })
}

struct Rig {
    agent: Agent,
    screen: Arc<ScreenRun>,
    tasks: Tasks,
    base: String,
    http: reqwest::Client,
    dir: tempfile::TempDir,
}

async fn rig(fake: Arc<Fake>) -> Rig {
    log();
    let dir = tempfile::tempdir().unwrap();
    let mut config = aisana_core::config::default_config();
    config.collectors.focus = Some(aisana_core::model::SwitchConfig { enabled: false });
    config.collectors.media = Some(aisana_core::model::SwitchConfig { enabled: false });
    config.collectors.audio = Some(aisana_core::model::SwitchConfig { enabled: false });
    aisana_core::config::save_json_atomic(&dir.path().join("config.json"), &config).unwrap();
    let agent = Agent::start(AgentOptions { bind_override: Some("127.0.0.1".into()), config_dir: Some(dir.path().to_path_buf()), client_dist: None, port_override: Some(0), runner: Arc::new(DryRunner), fixed_pair_code: None }).await.unwrap();
    let ms = Duration::from_millis;
    let screen = Arc::new(ScreenRun::new(fake, Highlighter::new(Arc::new(Recorder::default())), Guides::new(dir.path()), Arc::new(NoGuideSink), vec![]).with_timing(ms(1), ms(1)));
    let tasks = Tasks::default();
    agent.mcp().attach(Desk { screen: screen.clone(), tasks: tasks.clone(), programs: Arc::new(|| (vec!["Notepad".into(), "Windows PowerShell".into()], Arc::new(|_: &str, gate: &dyn Fn() -> Result<(), String>| gate()))) });
    agent.mcp().set_limits(Limits { answer: ms(1500), patience: Patience { quiet: ms(2), busy: ms(150) }, per_second: 1000, ..Limits::default() });
    let base = format!("http://127.0.0.1:{}", agent.status().listening.unwrap().port);
    Rig { agent, screen, tasks, base, http: reqwest::Client::new(), dir }
}

struct Client<'a> {
    rig: &'a Rig,
    token: String,
    session: String,
}

impl Rig {
    fn token(&self) -> String {
        let copy = self.agent.mcp_command("antigravity").unwrap().config_copy;
        let at = copy.find("dk_").unwrap();
        copy[at..].split('"').next().unwrap().to_string()
    }
    fn post(&self, token: &str) -> reqwest::RequestBuilder {
        self.http.post(format!("{}/mcp", self.base)).header("Authorization", format!("Bearer {token}")).header("Content-Type", "application/json")
    }
    async fn client(&self, name: &str) -> Client<'_> {
        let token = self.token();
        let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": name, "version": "1" } } });
        let res = self.post(&token).body(body.to_string()).send().await.unwrap();
        assert_eq!(res.status(), 200);
        let session = res.headers()["mcp-session-id"].to_str().unwrap().to_string();
        Client { rig: self, token, session }
    }
    /// Answers the next question of a card.
    async fn answer(&self, yes: bool) -> TaskCard {
        let card = self.question().await;
        assert!(self.agent.mcp().confirm(&card.id, yes));
        card
    }
    async fn question(&self) -> TaskCard {
        for _ in 0..500 {
            if let Some(c) = self.tasks.recent().into_iter().find(|c| c.state == "confirm") {
                return c;
            }
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
        panic!("no question came");
    }
}

impl Client<'_> {
    async fn send(&self, method: &str, params: Value) -> (u16, Value) {
        let body = json!({ "jsonrpc": "2.0", "id": 5, "method": method, "params": params });
        let res = self.rig.post(&self.token).header("Mcp-Session-Id", &self.session).body(body.to_string()).send().await.unwrap();
        (res.status().as_u16(), serde_json::from_str(&res.text().await.unwrap()).unwrap_or(Value::Null))
    }
    /// The data of a tool, or the word of its error.
    async fn tool(&self, name: &str, args: Value) -> Result<Value, String> {
        let (status, v) = self.send("tools/call", json!({ "name": name, "arguments": args })).await;
        assert_eq!(status, 200, "{v}");
        let last = v["result"]["content"].as_array().unwrap().last().unwrap()["text"].as_str().unwrap().to_string();
        if v["result"]["isError"] == true { Err(last.split(':').next().unwrap().to_string()) } else { Ok(serde_json::from_str(&last).unwrap()) }
    }
    /// The first call, with the "yes" to the consent.
    async fn allowed(&self) -> Value {
        let (r, _) = tokio::join!(self.tool("read_window", json!({})), self.rig.answer(true));
        r.unwrap()
    }
}

fn notepad() -> Arc<Fake> {
    Fake::new("notepad.exe", "Notes - Notepad", &[("button", "Open"), ("edit", "Text"), ("edit", "Password"), ("button", "Delete all")])
}

#[tokio::test(flavor = "multi_thread")]
async fn the_door_404_403_401_in_this_order() {
    let rig = rig(notepad()).await;
    let init = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }).to_string();
    // Off: nothing is here, whatever is sent and by whatever name.
    for name in ["127.0.0.1", "evil.example"] {
        let res = rig.post("dk_x").header("Host", name).body(init.clone()).send().await.unwrap();
        assert_eq!(res.status(), 404, "{name}");
    }
    assert_eq!(rig.http.get(format!("{}/mcp", rig.base)).send().await.unwrap().status(), 404);
    assert_eq!(rig.agent.mcp().info().state, "off");
    assert!(rig.agent.mcp_command("claude").is_err(), "no token yet");

    rig.agent.mcp_set(true).unwrap();
    let token = rig.token();
    assert!(token.starts_with("dk_") && token.len() == 46);
    assert_eq!(rig.agent.mcp().info().state, "waiting");
    let port = rig.base.rsplit(':').next().unwrap();
    // A page of a browser, another name, another port: also with the right token.
    let with = |k: &'static str, v: String| rig.post(&token).header(k, v).body(init.clone()).send();
    assert_eq!(with("Origin", rig.base.clone()).await.unwrap().status(), 403);
    assert_eq!(with("Origin", "null".into()).await.unwrap().status(), 403);
    for host in ["evil.example".to_string(), format!("evil.example:{port}"), "127.0.0.1".into(), "127.0.0.1:1".into(), format!("[::1]:{port}")] {
        assert_eq!(with("Host", host.clone()).await.unwrap().status(), 403, "{host}");
    }
    assert_eq!(rig.agent.mcp().info().state, "failed");
    assert_eq!(with("Host", format!("localhost:{port}")).await.unwrap().status(), 200);
    assert_eq!(rig.agent.mcp().info().state, "connected");
    // The other tokens of Aisana do not open it.
    let api = rig.agent.config().api_token;
    assert_eq!(rig.post(&api).body(init.clone()).send().await.unwrap().status(), 401);
    assert_eq!(rig.http.post(format!("{}/mcp", rig.base)).body(init.clone()).send().await.unwrap().status(), 401);
    assert_eq!(rig.agent.mcp().info().state, "failed");
    // And its token does not open the API.
    assert_eq!(rig.http.post(format!("{}/api/notify", rig.base)).header("Authorization", format!("Bearer {token}")).body("{}").send().await.unwrap().status(), 401);
    let get = rig.http.get(format!("{}/mcp", rig.base)).header("Authorization", format!("Bearer {token}")).send().await.unwrap();
    assert_eq!(get.status(), 405);
    assert_eq!(rig.post(&token).body("x".repeat(65 * 1024)).send().await.unwrap().status(), 413);
    // Ten wrong tokens in a minute close the door for a while, for the right one too.
    for _ in 0..8 {
        assert_eq!(rig.post("dk_wrong").body(init.clone()).send().await.unwrap().status(), 401);
    }
    assert_eq!(rig.post(&token).body(init.clone()).send().await.unwrap().status(), 429);
    rig.agent.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_read_before_the_yes_and_one_agent_works_at_a_time() {
    let fake = notepad();
    let rig = rig(fake.clone()).await;
    rig.agent.mcp_set(true).unwrap();
    let c = rig.client("<b>Claude</b> Code").await;
    let (_, list) = c.send("tools/list", json!({})).await;
    assert_eq!(list["result"]["tools"].as_array().unwrap().len(), 10);
    assert!(rig.tasks.recent().is_empty(), "the list asks nothing");

    // "No", and no answer at all.
    let (no, card) = tokio::join!(c.tool("read_window", json!({})), rig.answer(false));
    assert_eq!(no.unwrap_err(), "denied");
    assert_eq!((card.source, card.agent.as_deref()), ("agent", Some("b Claude b Code")));
    assert!(card.confirm.unwrap().physical_only);
    let late = c.tool("screenshot", json!({})).await;
    assert_eq!(late.unwrap_err(), "denied");
    assert_eq!(rig.tasks.recent()[0].state, "cancelled");
    assert_eq!(fake.reads.load(Ordering::SeqCst), 0, "the screen was not read");

    let seen = c.allowed().await;
    assert_eq!((seen["program"].as_str(), seen["title"].as_str()), (Some("notepad.exe"), Some("Notes - Notepad")));
    assert_eq!(seen["elements"][1]["value"], "typed before");
    // The consent holds: no second question. Another agent waits.
    let _ = c.tool("read_window", json!({})).await.unwrap();
    let other = rig.client("Codex").await;
    assert_eq!(other.tool("read_window", json!({})).await.unwrap_err(), "busy");
    // "Stop" of the card: the next call asks again.
    let card = rig.tasks.recent()[0].clone();
    assert!(rig.agent.mcp().stop(&card.id));
    assert_eq!(rig.tasks.recent()[0].state, "cancelled");
    let (no, _) = tokio::join!(other.tool("read_window", json!({})), rig.answer(false));
    assert_eq!(no.unwrap_err(), "denied");
    rig.agent.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_protected_window_a_changed_one_and_only_show() {
    let fake = notepad();
    let rig = rig(fake.clone()).await;
    rig.agent.mcp_set(true).unwrap();
    let c = rig.client("Agent").await;
    let seen = c.allowed().await;
    let snapshot = seen["snapshot"].clone();

    let reads = fake.reads.load(Ordering::SeqCst);
    *fake.process.lock().unwrap() = "keepass.exe";
    for (tool, args) in [("read_window", json!({})), ("screenshot", json!({})), ("click", json!({ "snapshot": snapshot, "id": 1 })), ("type_text", json!({ "text": "x" })), ("press_key", json!({ "key": "Tab" })), ("scroll", json!({ "direction": "down", "amount": 1 }))] {
        assert_eq!(c.tool(tool, args).await.unwrap_err(), "protected", "{tool}");
    }
    assert_eq!(fake.reads.load(Ordering::SeqCst), reads, "a protected window is not read");
    assert_eq!(c.tool("open_app", json!({ "name": "Windows PowerShell" })).await.unwrap_err(), "protected");
    *fake.process.lock().unwrap() = "notepad.exe";
    // The owner's own list counts too.
    rig.screen.set_blocked_apps(vec!["Notepad.exe".into()]);
    assert_eq!(c.tool("read_window", json!({})).await.unwrap_err(), "protected");
    rig.screen.set_blocked_apps(vec![]);

    // Another title, another window, another element, another snapshot.
    let press = |s: &Value| json!({ "snapshot": s, "id": 1 });
    *fake.title.lock().unwrap() = "Letter - Notepad";
    assert_eq!(c.tool("click", press(&snapshot)).await.unwrap_err(), "stale");
    *fake.title.lock().unwrap() = "Notes - Notepad";
    fake.window.store(8, Ordering::SeqCst);
    assert_eq!(c.tool("click", press(&snapshot)).await.unwrap_err(), "stale");
    fake.window.store(7, Ordering::SeqCst);
    fake.names.lock().unwrap()[0].1 = "Save";
    assert_eq!(c.tool("click", press(&snapshot)).await.unwrap_err(), "stale");
    fake.names.lock().unwrap()[0].1 = "Open";
    assert_eq!(c.tool("click", press(&json!("00000000"))).await.unwrap_err(), "stale");
    assert!(fake.did().is_empty(), "{:?}", fake.did());

    rig.screen.set_show_only(true);
    for (tool, args) in [("click", press(&snapshot)), ("type_text", json!({ "text": "x" })), ("press_key", json!({ "key": "Tab" })), ("open_app", json!({ "name": "Notepad" }))] {
        assert_eq!(c.tool(tool, args).await.unwrap_err(), "show_only", "{tool}");
    }
    assert!(fake.did().is_empty());
    rig.screen.set_show_only(false);
    assert!(c.tool("click", press(&snapshot)).await.is_ok());
    assert_eq!(fake.did(), ["click 0"]);

    // The person uses the mouse: the call waits, then says so. A locked PC has no window.
    fake.restless.store(true, Ordering::SeqCst);
    assert_eq!(c.tool("press_key", json!({ "key": "Tab" })).await.unwrap_err(), "paused");
    fake.restless.store(false, Ordering::SeqCst);
    fake.window.store(0, Ordering::SeqCst);
    assert_eq!(c.tool("read_window", json!({})).await.unwrap_err(), "locked");
    assert_eq!(fake.did(), ["click 0"]);
    rig.agent.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_password_is_neither_read_nor_typed() {
    let fake = notepad();
    let rig = rig(fake.clone()).await;
    rig.agent.mcp_set(true).unwrap();
    let c = rig.client("Agent").await;
    let seen = c.allowed().await;
    assert_eq!(seen["elements"][2]["name"], "Password");
    assert!(seen["elements"][2].get("value").is_none() && !seen.to_string().contains(SECRET));
    *fake.focused.lock().unwrap() = Focused { name: "Password".into(), password: true, editable: true, ..Focused::default() };
    assert_eq!(c.tool("type_text", json!({ "text": "guess" })).await.unwrap_err(), "protected");
    assert!(fake.did().is_empty());
    // A space would press a focused button: outside a field nothing is typed.
    *fake.focused.lock().unwrap() = Focused { name: "Delete all".into(), ..Focused::default() };
    assert_eq!(c.tool("type_text", json!({ "text": " " })).await.unwrap_err(), "not_found");
    assert!(fake.did().is_empty());
    *fake.focused.lock().unwrap() = Focused { name: "Password".into(), password: true, editable: true, ..Focused::default() };
    // Enter in it is only for the hand of the person.
    let (no, _) = tokio::join!(c.tool("press_key", json!({ "key": "Enter" })), rig.answer(false));
    assert_eq!(no.unwrap_err(), "denied");
    assert!(fake.did().is_empty());
    rig.agent.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn sending_deleting_and_a_point_without_a_name_are_asked_about() {
    let fake = Fake::new("telegram.exe", "Telegram", &[("button", "Open"), ("button", ""), ("button", "Delete chat"), ("other", "Pane")]);
    *fake.chat.lock().unwrap() = Some(("Aset", DRAFT));
    fake.focused.lock().unwrap().name = "Message".into();
    let rig = rig(fake.clone()).await;
    rig.agent.mcp_set(true).unwrap();
    let c = rig.client("Agent").await;
    let seen = c.allowed().await;

    // Enter in the field of a message: the question names whom it goes to; "no" presses nothing.
    let enter = || c.tool("press_key", json!({ "key": "Enter" }));
    let (no, card) = tokio::join!(enter(), rig.answer(false));
    assert_eq!(no.unwrap_err(), "denied");
    let q = card.confirm.unwrap();
    assert_eq!((q.key, q.args["place"].as_str(), q.args["what"].as_str(), q.physical_only), (Some("voice.confirm.screen_enter"), "Aset · Telegram", DRAFT, true));
    // Another chat between the question and the "yes".
    let (changed, _) = tokio::join!(enter(), async {
        let card = rig.question().await;
        *fake.chat.lock().unwrap() = Some(("Boss", DRAFT));
        assert!(rig.agent.mcp().confirm(&card.id, true));
    });
    assert_eq!(changed.unwrap_err(), "stale");
    // It cannot be read where the message goes: not even asked.
    *fake.chat.lock().unwrap() = None;
    assert_eq!(enter().await.unwrap_err(), "stale");
    assert!(fake.did().is_empty(), "{:?}", fake.did());
    *fake.chat.lock().unwrap() = Some(("Aset", DRAFT));
    let (yes, _) = tokio::join!(enter(), rig.answer(true));
    assert!(yes.is_ok());
    assert_eq!(fake.did(), ["key enter"]);

    // Delete by name, the key Delete outside a text, a button without a name.
    let snapshot = &seen["snapshot"];
    fake.focused.lock().unwrap().editable = false;
    for (tool, args) in [("click", json!({ "snapshot": snapshot, "id": 3 })), ("press_key", json!({ "key": "Delete" })), ("click", json!({ "snapshot": snapshot, "id": 2 }))] {
        let (no, _) = tokio::join!(c.tool(tool, args), rig.answer(false));
        assert_eq!(no.unwrap_err(), "denied", "{tool}");
    }
    fake.focused.lock().unwrap().editable = true;
    assert!(c.tool("press_key", json!({ "key": "Delete" })).await.is_ok(), "in a text it removes a letter");

    // Points of the picture, which is half the size of the window: a named button is pressed, the rest is asked about.
    let shot = c.tool("screenshot", json!({})).await.unwrap()["snapshot"].clone();
    let at = |x: i32| json!({ "snapshot": shot, "x": x, "y": 10 });
    assert!(c.tool("click_xy", at(20)).await.is_ok());
    for x in [70, 170, 95] {
        // The button without a name, a pane, nothing at all.
        let (no, _) = tokio::join!(c.tool("click_xy", at(x)), rig.answer(false));
        assert_eq!(no.unwrap_err(), "denied", "{x}");
    }
    assert_eq!(c.tool("click_xy", at(400)).await.unwrap_err(), "invalid_args");
    assert_eq!(fake.did(), ["key enter", "key delete", "click 0"]);
    rig.agent.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn typing_asking_the_user_the_limits_and_esc_twice() {
    let fake = notepad();
    let rig = rig(fake.clone()).await;
    rig.agent.mcp_set(true).unwrap();
    let c = rig.client("Agent").await;
    assert_eq!(c.tool("type_text", json!({ "text": "a\nb" })).await.unwrap_err(), "invalid_args");
    assert!(rig.tasks.recent().is_empty(), "a wrong call asks nobody");
    c.allowed().await;
    let long = "abcdefghij".repeat(9);
    // As a real field: what it says changes with every portion, and it is still the same field (T73.13).
    let typed_into = fake.clone();
    *fake.after_type.lock().unwrap() = Some(Box::new(move || typed_into.focused.lock().unwrap().value.get_or_insert_with(String::new).push('x')));
    c.tool("type_text", json!({ "text": long })).await.unwrap();
    *fake.after_type.lock().unwrap() = None;
    assert_eq!(fake.did().iter().map(|t| t.strip_prefix("type ").unwrap()).collect::<String>(), long);

    // T73.6: the words written in the card are the answer; a "yes" is none.
    let (said, card) = tokio::join!(c.tool("ask_user", json!({ "question": "Which file?" })), async {
        let card = rig.question().await;
        let confirm = card.confirm.unwrap();
        assert_eq!((confirm.args["text"].as_str(), confirm.answer), ("Which file?", true));
        assert!(rig.agent.mcp().confirm(&card.id, true), "the card is the agent's");
        assert!(!rig.agent.mcp().answer("another", "x"));
        assert!(rig.agent.mcp().answer_asked(&card.id, "the second", Some(&confirm.ask)));
        card.id
    });
    assert_eq!(said.unwrap()["answer"], "the second");
    assert!(!rig.agent.mcp().answer(&card, "hello"), "with no question there is nothing to answer");
    // T73.10: every question has a number of its own; an answer to an earlier one is ignored.
    let (no, _) = tokio::join!(c.tool("ask_user", json!({ "question": "Sure?" })), async {
        let first = rig.question().await;
        let ask = first.confirm.unwrap().ask;
        assert!(!rig.agent.mcp().answer_asked(&first.id, "late", Some("0000000000000000")));
        assert!(rig.agent.mcp().confirm_asked(&first.id, false, Some("0000000000000000")));
        assert!(rig.agent.mcp().confirm_asked(&first.id, true, None));
        assert_eq!(rig.agent.mcp().waiting(&first.id), Some(ask.clone()), "still waiting");
        assert!(rig.agent.mcp().confirm_asked(&first.id, false, Some(&ask)));
        assert_eq!(rig.agent.mcp().waiting(&first.id), None, "used once");
    });
    assert_eq!(no.unwrap_err(), "denied");

    // Esc twice while a call runs: it is cut off and the consent is over.
    let (cut, _) = tokio::join!(c.tool("wait", json!({ "ms": 5000 })), async {
        tokio::time::sleep(Duration::from_millis(80)).await;
        for down in [true, false, true, false] {
            fake.esc.store(down, Ordering::SeqCst);
            tokio::time::sleep(Duration::from_millis(70)).await;
        }
    });
    assert_eq!(cut.unwrap_err(), "stopped");
    assert_eq!(rig.tasks.recent()[0].state, "cancelled");
    assert!(!rig.screen.task_running(), "the screen is free again");

    // Five calls a second, and a number of calls for one consent.
    let patience = Patience { quiet: Duration::from_millis(1), busy: Duration::from_millis(100) };
    rig.agent.mcp().set_limits(Limits { answer: Duration::from_millis(1500), patience, per_second: 1000, per_consent: 2, ..Limits::default() });
    c.allowed().await;
    c.tool("read_window", json!({})).await.unwrap();
    assert_eq!(c.tool("read_window", json!({})).await.unwrap_err(), "stopped");
    rig.agent.mcp().set_limits(Limits { answer: Duration::from_millis(1500), patience, idle: Duration::from_millis(200), ..Limits::default() });
    tokio::time::sleep(Duration::from_millis(1050)).await;
    c.allowed().await;
    for _ in 0..4 {
        c.tool("wait", json!({ "ms": 0 })).await.unwrap();
    }
    assert_eq!(c.tool("wait", json!({ "ms": 0 })).await.unwrap_err(), "busy");
    // Nobody calls: the consent ends by itself, and "connected" is "waiting" again.
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(rig.tasks.recent()[0].state, "done");
    assert_eq!(rig.agent.mcp().info().state, "waiting");
    rig.agent.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_that_hangs_up_leaves_no_question() {
    let fake = notepad();
    let rig = rig(fake.clone()).await;
    rig.agent.mcp_set(true).unwrap();
    let c = rig.client("Agent").await;
    let body = json!({ "jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": { "name": "read_window", "arguments": {} } });
    let gone = rig.post(&c.token).header("Mcp-Session-Id", &c.session).timeout(Duration::from_millis(200)).body(body.to_string()).send().await;
    assert!(gone.is_err());
    for _ in 0..200 {
        if rig.tasks.recent()[0].state == "cancelled" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let card = rig.tasks.recent()[0].clone();
    assert_eq!(card.state, "cancelled");
    assert!(!rig.agent.mcp().confirm(&card.id, true), "a late yes allows nothing");
    assert_eq!(fake.reads.load(Ordering::SeqCst), 0);
    rig.agent.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_token_dies_with_a_reset_and_never_leaves_this_pc() {
    let fake = notepad();
    let rig = rig(fake.clone()).await;
    rig.agent.mcp_set(true).unwrap();
    let c = rig.client("Agent").await;
    c.allowed().await;
    let (old, blob) = (rig.token(), rig.agent.config().assist.unwrap().mcp.unwrap().token.unwrap());
    if cfg!(windows) {
        assert!(blob.starts_with("dpapi:") && !blob.contains(&old));
    }
    let on_disk = std::fs::read_to_string(rig.dir.path().join("config.json")).unwrap();
    assert!(!on_disk.contains(&old), "encrypted in the file");

    // The window: neither gets the token nor changes the section.
    let mut form = rig.agent.config_for_window();
    assert_eq!(form.assist.as_ref().unwrap().mcp.as_ref().unwrap().token, None);
    form.assist = None;
    assert_eq!(rig.agent.save_config(form), aisana_core::SaveResult::Saved);
    assert_eq!(rig.token(), old);
    assert!(rig.agent.mcp().is_on());

    // The backup and the report of a problem.
    let zip = aisana_core::backup::export(&rig.agent).unwrap();
    let report = aisana_core::report::build(&rig.agent, &Default::default(), &aisana_core::assistant::Local::now());
    for (what, files) in [("backup", aisana_core::zipfile::read(&zip, 64 << 20).unwrap()), ("report", report)] {
        let texts: String = files.into_iter().map(|f| String::from_utf8_lossy(&f.1).into_owned()).collect();
        assert!(!texts.contains(&old) && !texts.contains(&blob), "{what}");
        assert!(what != "backup" || !texts.contains("\"mcp\""), "{what}");
    }

    rig.agent.mcp_reset().unwrap();
    assert_eq!(rig.tasks.recent()[0].state, "cancelled", "the session is closed");
    let body = json!({ "jsonrpc": "2.0", "id": 5, "method": "tools/list" }).to_string();
    assert_eq!(rig.post(&old).header("Mcp-Session-Id", &c.session).body(body.clone()).send().await.unwrap().status(), 401);
    let new = rig.token();
    assert_ne!(new, old);
    // The old session is unknown, a new one works.
    assert_eq!(rig.post(&new).header("Mcp-Session-Id", &c.session).body(body).send().await.unwrap().status(), 404);
    rig.client("Agent").await;
    rig.agent.mcp_set(false).unwrap();
    assert_eq!(rig.post(&new).body("{}").send().await.unwrap().status(), 404);

    // The log of all the tests of this file: names of tools, no tokens, texts or titles.
    let text = String::from_utf8_lossy(&log().0.lock().unwrap()).into_owned();
    assert!(text.contains("mcp: read_window ok"), "{text}");
    for secret in [old.as_str(), new.as_str(), "dk_", SECRET, DRAFT, "Notes - Notepad", "typed before", "abcdefghij", "Which file?"] {
        assert!(!text.contains(secret), "{secret}");
    }
    rig.agent.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn t736_no_command_line_through_the_address_bar_and_a_program_only_by_hand() {
    let fake = Fake::new("explorer.exe", "Folder", &[("listitem", "setup.exe"), ("menuitem", "Open in Terminal")]);
    *fake.focused.lock().unwrap() = Focused { name: "Address bar TextBox".into(), label: "Address bar".into(), role: "edit".into(), editable: true, value: Some("powershell -c calc".into()), ..Focused::default() };
    let rig = rig(fake.clone()).await;
    rig.agent.mcp_set(true).unwrap();
    let c = rig.client("Agent").await;
    let snapshot = c.allowed().await["snapshot"].clone();
    assert_eq!(c.tool("press_key", json!({ "key": "Enter" })).await.unwrap_err(), "protected");
    assert_eq!(c.tool("click", json!({ "snapshot": snapshot, "id": 2 })).await.unwrap_err(), "protected");
    assert!(fake.did().is_empty(), "{:?}", fake.did());
    // A program: asked with its name, by hand. It is a file of the folder: what cannot be told is refused (T73.15).
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("setup.exe"), b"a program").unwrap();
    *fake.selected.lock().unwrap() = vec![folder.path().join("setup.exe")];
    *fake.focused.lock().unwrap() = Focused::default();
    let (no, card) = tokio::join!(c.tool("click", json!({ "snapshot": snapshot, "id": 1 })), rig.answer(false));
    assert_eq!(no.unwrap_err(), "denied");
    let q = card.confirm.unwrap();
    assert_eq!((q.key, q.args["what"].as_str(), q.physical_only), (Some("voice.confirm.screen_open"), "setup.exe", true));
    assert!(fake.did().is_empty());
    rig.agent.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn t7312_a_file_replaced_between_the_question_and_the_yes_is_not_opened() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("setup.exe");
    std::fs::write(&file, b"the file that was asked about").unwrap();
    let fake = Fake::new("explorer.exe", "Folder", &[("listitem", "setup.exe")]);
    *fake.selected.lock().unwrap() = vec![file.clone()];
    *fake.focused.lock().unwrap() = Focused::default();
    let rig = rig(fake.clone()).await;
    rig.agent.mcp_set(true).unwrap();
    let c = rig.client("Agent").await;
    let snapshot = c.allowed().await["snapshot"].clone();
    let press = json!({ "snapshot": snapshot, "id": 1 });
    let (swapped, _) = tokio::join!(c.tool("click", press.clone()), async {
        rig.question().await;
        std::fs::write(&file, b"another file under the same name").unwrap();
        rig.answer(true).await;
    });
    assert_eq!(swapped.unwrap_err(), "stale");
    assert!(fake.did().is_empty(), "{:?}", fake.did());
    // The same file as asked about: the "yes" opens it.
    let (same, _) = tokio::join!(c.tool("click", press), rig.answer(true));
    same.unwrap();
    assert_eq!(fake.did().len(), 1, "{:?}", fake.did());
    rig.agent.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn t7312_stop_between_two_parts_of_a_text_ends_the_typing() {
    for by_esc in [false, true] {
        let fake = notepad();
        let rig = rig(fake.clone()).await;
        rig.agent.mcp_set(true).unwrap();
        let c = rig.client("Agent").await;
        c.allowed().await;
        let (screen, person) = (rig.screen.clone(), Arc::downgrade(&fake));
        *fake.after_type.lock().unwrap() = Some(Box::new(move || match person.upgrade() {
            Some(fake) if by_esc => fake.esc.store(true, Ordering::SeqCst),
            _ => {
                screen.stop_task();
            }
        }));
        let long = "abcdefghij".repeat(9);
        assert_eq!(c.tool("type_text", json!({ "text": long })).await.unwrap_err(), "stopped", "esc: {by_esc}");
        assert_eq!(fake.did(), [format!("type {}", &long[..40])], "esc: {by_esc}");
        rig.agent.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn t7313_the_persons_input_between_two_parts_of_a_text_pauses_the_agent() {
    let fake = notepad();
    let rig = rig(fake.clone()).await;
    rig.agent.mcp_set(true).unwrap();
    let c = rig.client("Agent").await;
    c.allowed().await;
    fake.touch_after_type.store(true, Ordering::SeqCst);
    let long = "abcdefghij".repeat(9);
    assert_eq!(c.tool("type_text", json!({ "text": long })).await.unwrap_err(), "paused");
    assert_eq!(fake.did(), [format!("type {}", &long[..40])]);
    rig.agent.shutdown().await;
}
