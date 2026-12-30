//! Config directory: load with defaults, atomic save (DATA_MODEL.md sections 1-4).

use std::fs;
use std::path::Path;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use rand::rngs::SysRng;
use rand::TryRng;
use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::model::*;
use crate::validate::{errors, esc, validate_actions, validate_config, validate_layout};

const DEFAULT_ACTIONS: &str = include_str!("../../../shared/fixtures/actions.default.json");
const DEFAULT_LAYOUT: &str = include_str!("../../../shared/fixtures/layout.default.json");

pub struct Loaded {
    pub config: ConfigFile,
    pub actions: ActionsFile,
    pub layout: LayoutFile,
    pub devices: DevicesFile,
    /// (file name, issue) for every file that could not be used as written.
    pub issues: Vec<(String, ValidationIssue)>,
    /// T77.8: files of the deck and the settings that another program holds: a fallback stands in, and nothing is written
    /// to them until they have been read.
    pub busy: Vec<&'static str>,
}

/// Cryptographically secure random bytes from the OS.
pub fn random_bytes(n: usize) -> Vec<u8> {
    let mut buf = vec![0u8; n];
    SysRng.try_fill_bytes(&mut buf).expect("OS random generator failed");
    buf
}

pub fn generate_api_token() -> String {
    format!("dk_{}", URL_SAFE_NO_PAD.encode(random_bytes(32)))
}

pub fn default_config() -> ConfigFile {
    let name = std::env::var("COMPUTERNAME").unwrap_or_default();
    let name: String = name.chars().take(40).collect();
    ConfigFile {
        version: 1,
        agent_name: if name.is_empty() { "PC".to_string() } else { name },
        port: 9247,
        bind: "0.0.0.0".to_string(),
        api_token: generate_api_token(),
        autostart: false,
        update_check: None,
        usb: UsbConfig { enabled: false, adb_path: "adb".to_string() },
        collectors: Collectors {
            sys: SysCollectorConfig { enabled: true, interval_sec: 2 },
            checks: Vec::new(),
            focus: None,
            media: None,
            audio: None,
        },
        weather: None,
        obs: None,
        ai: None,
        twitch: None,
        youtube: None,
        mail: None,
        windows_notifications: None,
        network: None,
        media: None,
        voice: None,
        island: None,
        server: None,
        notes: None,
        ha: None,
        calendar: None,
        tray: None,
        assist: None,
    }
}

pub fn default_actions() -> ActionsFile {
    serde_json::from_str(DEFAULT_ACTIONS).expect("embedded default actions are valid")
}

pub fn default_layout() -> LayoutFile {
    serde_json::from_str(DEFAULT_LAYOUT).expect("embedded default layout is valid")
}

pub fn default_devices() -> DevicesFile {
    DevicesFile { version: 1, devices: Vec::new() }
}

/// Used when actions.json / layout.json is invalid at start-up.
pub fn empty_actions() -> ActionsFile {
    ActionsFile { version: 1, actions: Default::default() }
}

pub fn empty_layout() -> LayoutFile {
    let mut layout = default_layout();
    layout.pages = vec![Page { id: "main".to_string(), name: "Main".to_string(), items: Vec::new(), apps: None, popup: None, stay_open: None, time: None }];
    layout
}

/// Exact text written to disk: pretty JSON (2 spaces) plus a trailing newline.
pub fn json_text<T: Serialize>(value: &T) -> std::io::Result<String> {
    let mut text = serde_json::to_string_pretty(value).map_err(std::io::Error::other)?;
    text.push('\n');
    Ok(text)
}

/// Write `<path>.tmp`, fsync, then rename over the target.
pub fn save_json_atomic<T: Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    let text = json_text(value)?;
    save_text_atomic(path, &text)
}

pub fn save_text_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    crate::userfile::write(path, text.as_bytes())
}

/// M15 migration (T15.2 step 4): the default `vol-mute` used to carry `toggleVar: "audio.muted"`, and the audio collector now
/// sets that variable itself. This one case is dropped silently (logged); any other `toggleVar` on a reserved name stays an
/// error. Returns whether something changed.
pub fn migrate_actions(actions: &mut ActionsFile) -> bool {
    let Some(Action::Media { op: MediaOp::Mute, toggle_var, .. }) = actions.actions.get_mut("vol-mute") else { return false };
    if toggle_var.as_deref() != Some("audio.muted") {
        return false;
    }
    *toggle_var = None;
    tracing::info!("actions.json: dropped toggleVar \"audio.muted\" from vol-mute (the audio collector sets it now)");
    true
}

/// What of a file could be used and what was left out of it; `Err`: nothing of it can be used.
type Readable<T> = Result<(T, Vec<ValidationIssue>), Vec<ValidationIssue>>;

fn trouble(path: impl Into<String>, message: impl Into<String>) -> ValidationIssue {
    ValidationIssue { code: None, arg: None, path: path.into(), message: message.into() }
}

/// Generic per-file loading: missing -> create from defaults; what cannot be used -> left out (or the fallback), and
/// the file is kept as `<name>.broken` before anything writes over it (T77.5). The file itself is not touched here.
/// `Err`: it cannot be opened now.
fn load_file<T: Serialize>(dir: &Path, name: &str, default: impl FnOnce() -> T, fallback: impl FnOnce() -> T, read: impl FnOnce(&str) -> Readable<T>, issues: &mut Vec<(String, ValidationIssue)>) -> Result<T, std::io::Error> {
    use crate::userfile::Read;
    let path = dir.join(name);
    let bytes = match crate::userfile::read(&path) {
        Read::Bytes(bytes) => bytes,
        Read::Missing => {
            let value = default();
            if let Err(e) = save_json_atomic(&path, &value) {
                issues.push((name.to_string(), trouble("", format!("cannot create file: {e}"))));
            }
            return Ok(value);
        }
        Read::Unopened(e) => return Err(e),
    };
    let found = match std::str::from_utf8(&bytes) {
        Ok(text) => read(text),
        Err(_) => Err(vec![trouble("", "invalid JSON: the file is not UTF-8 text")]),
    };
    let (value, left_out) = match found {
        Ok((value, left_out)) => (value, left_out),
        Err(found) => (fallback(), found),
    };
    if !left_out.is_empty() {
        crate::userfile::keep_broken_copy(&path);
        issues.extend(left_out.into_iter().map(|i| (name.to_string(), i)));
    }
    Ok(value)
}

/// A file that is used as a whole or not at all (config.json, devices.json).
fn whole<T: DeserializeOwned>(text: &str, migrate: impl FnOnce(&mut T), validate: impl FnOnce(&T) -> Vec<ValidationIssue>) -> Readable<T> {
    let mut value = serde_json::from_str::<T>(text).map_err(|e| vec![trouble("", format!("invalid JSON: {e}"))])?;
    migrate(&mut value);
    let found = validate(&value);
    if found.is_empty() { Ok((value, found)) } else { Err(found) }
}

/// actions.json: an action that cannot be used is left out alone.
fn read_actions(text: &str, migrate: impl FnOnce(&mut ActionsFile)) -> Readable<ActionsFile> {
    let mut left_out = Vec::new();
    let mut file = match serde_json::from_str::<ActionsFile>(text) {
        Ok(file) => file,
        Err(e) => {
            let unreadable = || vec![trouble("", format!("invalid JSON: {e}"))];
            let mut raw: serde_json::Value = serde_json::from_str(text).map_err(|_| unreadable())?;
            if let Some(all) = raw.get_mut("actions").and_then(serde_json::Value::as_object_mut) {
                all.retain(|id, action| match serde_json::from_value::<Action>(action.clone()) {
                    Ok(_) => true,
                    Err(why) => {
                        left_out.push(trouble(format!("/actions/{}", esc(id)), format!("action \"{id}\" was not loaded: {why}")));
                        false
                    }
                });
            }
            serde_json::from_value(raw).map_err(|_| unreadable())?
        }
    };
    migrate(&mut file);
    loop {
        let found = errors(validate_actions(&file));
        if found.is_empty() {
            return Ok((file, left_out));
        }
        let under = |issue: &ValidationIssue, id: &str| {
            let own = format!("/actions/{}", esc(id));
            issue.path == own || issue.path.starts_with(&format!("{own}/"))
        };
        let bad: Vec<String> = file.actions.keys().filter(|id| found.iter().any(|i| under(i, id))).cloned().collect();
        // Something about the file as a whole (its version, too many actions).
        if found.iter().any(|i| !bad.iter().any(|id| under(i, id))) {
            return Err(found);
        }
        left_out.extend(found);
        for id in &bad {
            file.actions.remove(id);
        }
    }
}

/// `/pages/1/items/3...` -> (1, 3).
fn item_at(path: &str) -> Option<(usize, usize)> {
    let mut parts = path.strip_prefix("/pages/")?.split('/');
    let page = parts.next()?.parse().ok()?;
    (parts.next()? == "items").then_some(())?;
    Some((page, parts.next()?.parse().ok()?))
}

/// layout.json: a button (or a widget) that cannot be used is left out alone; the rest of the deck stays.
fn read_layout(text: &str, actions: &ActionsFile) -> Readable<LayoutFile> {
    let mut left_out = Vec::new();
    let mut layout = match serde_json::from_str::<LayoutFile>(text) {
        Ok(layout) => layout,
        Err(e) => {
            let unreadable = || vec![trouble("", format!("invalid JSON: {e}"))];
            let mut raw: serde_json::Value = serde_json::from_str(text).map_err(|_| unreadable())?;
            for (pi, page) in raw.get_mut("pages").and_then(serde_json::Value::as_array_mut).into_iter().flatten().enumerate() {
                let Some(items) = page.get_mut("items").and_then(serde_json::Value::as_array_mut) else { continue };
                let mut ii = 0;
                items.retain(|item| {
                    ii += 1;
                    match serde_json::from_value::<LayoutItem>(item.clone()) {
                        Ok(_) => true,
                        Err(why) => {
                            left_out.push(trouble(format!("/pages/{pi}/items/{}", ii - 1), format!("this item was not loaded: {why}")));
                            false
                        }
                    }
                });
            }
            serde_json::from_value(raw).map_err(|_| unreadable())?
        }
    };
    loop {
        let found = errors(validate_layout(&layout, actions));
        if found.is_empty() {
            return Ok((layout, left_out));
        }
        let Some(places) = found.iter().map(|i| item_at(&i.path)).collect::<Option<Vec<_>>>() else { return Err(found) };
        // What is wrong by itself goes first; of two that overlap or share an id one goes at a time, so that no third
        // one is taken with them.
        let second = |i: &ValidationIssue| i.message.starts_with("item overlaps") || i.message.starts_with("duplicate item id");
        let mut drop: Vec<(usize, usize)> = found.iter().zip(&places).filter(|(i, _)| !second(i)).map(|(_, at)| *at).collect();
        if drop.is_empty() {
            drop.push(places[0]);
        }
        left_out.extend(found.iter().zip(&places).filter(|(_, at)| drop.contains(at)).map(|(i, _)| i.clone()));
        drop.sort_unstable();
        drop.dedup();
        for (page, item) in drop.into_iter().rev() {
            layout.pages[page].items.remove(item);
        }
    }
}

/// Turns a secret that was typed or pasted into the file as plain text into `dpapi:<base64>` (DATA_MODEL.md 11.6). Anything that
/// is already a blob stays; without DPAPI (not Windows) the text is left alone. Returns whether it changed.
/// T73.10: a failure of DPAPI is an error: nothing is written then, so that no secret goes to the file in clear.
fn protect_plain(value: &mut Option<String>, protect: &impl Fn(&str) -> Result<String, String>) -> Result<bool, String> {
    let Some(plain) = value.as_deref().filter(|v| !v.is_empty() && !v.starts_with(crate::dpapi::PREFIX)) else { return Ok(false) };
    match protect(plain) {
        Ok(blob) => {
            *value = Some(blob);
            Ok(true)
        }
        Err(e) if cfg!(windows) => Err(format!("cannot protect a secret of config.json: {e}")),
        Err(e) => {
            tracing::warn!("cannot protect a secret of config.json: {e}");
            Ok(false)
        }
    }
}

/// All passwords and sign-in tokens of config.json (OBS, mail, YouTube, Twitch) are kept only as DPAPI blobs. The setters of the
/// window already write blobs; this catches a value written by hand. `apiToken` and the hook token stay readable: scripts and the
/// Claude Code hooks read them from the file (see BLOCKERS.md). Returns whether anything was changed (the file must be rewritten).
pub fn protect_secrets(config: &mut ConfigFile) -> Result<bool, String> {
    protect_secrets_with(config, &|plain| crate::dpapi::protect(plain))
}

fn protect_secrets_with(config: &mut ConfigFile, protect: &impl Fn(&str) -> Result<String, String>) -> Result<bool, String> {
    let mut changed = false;
    if let Some(obs) = config.obs.as_mut() {
        changed |= protect_plain(&mut obs.password, protect)?;
    }
    if let Some(mcp) = config.assist.as_mut().and_then(|a| a.mcp.as_mut()) {
        changed |= protect_plain(&mut mcp.token, protect)?;
    }
    if let Some(mail) = config.mail.as_mut() {
        for account in &mut mail.accounts {
            changed |= protect_plain(&mut account.password, protect)?;
        }
    }
    if let Some(yt) = config.youtube.as_mut() {
        changed |= protect_plain(&mut yt.secret, protect)?;
        changed |= protect_plain(&mut yt.tokens, protect)?;
    }
    if let Some(tw) = config.twitch.as_mut() {
        changed |= protect_plain(&mut tw.tokens, protect)?;
    }
    Ok(changed)
}

/// Written once the layers of versions before 0.71.2 have been looked at.
const GPU_LAYERS_MARK: &str = "gpu-layers-0.71.2";

/// T35.R (BLOCKERS 2026-11-29, decision 2): versions before 0.71.2 wrote "this model runs on the processor" also after a
/// start that only ran out of time, and nothing told such a note apart. It is forgotten once; the mark keeps what 0.71.2
/// writes itself, after two errors of the card (T35.6).
fn forget_processor_layers_once(dir: &Path, config: &mut ConfigFile) {
    let mark = dir.join(GPU_LAYERS_MARK);
    if mark.exists() {
        return;
    }
    let processor = |ai: &AiConfig| ai.gpu_layers.as_ref().is_some_and(|g| g.layers == 0);
    if config.ai.as_ref().is_some_and(processor) {
        let mut next = config.clone();
        if let Some(ai) = next.ai.as_mut() {
            ai.gpu_layers = None;
        }
        // Without the file rewritten the mark is not set: the next start tries again.
        if let Err(e) = save_json_atomic(&dir.join("config.json"), &next) {
            tracing::warn!("cannot rewrite config.json without ai.gpuLayers: {e}");
            return;
        }
        *config = next;
        tracing::info!("config.json: forgot that the model runs on the processor (ai.gpuLayers of an older version)");
    }
    if let Err(e) = save_text_atomic(&mark, "ai.gpuLayers of versions before 0.71.2 was looked at once\n") {
        tracing::warn!("cannot write {GPU_LAYERS_MARK}: {e}");
    }
}

/// Written once the accent of versions before 0.80.0 has been looked at.
const ACCENT_MARK: &str = "accent-0.80.0";

/// DESIGN §10.1: the old default accent becomes the new one at the first start of 0.80.0; another colour stays, and so
/// does the old violet when it is chosen again later.
fn move_accent_once(dir: &Path, layout: &mut LayoutFile) {
    let mark = dir.join(ACCENT_MARK);
    if mark.exists() {
        return;
    }
    if layout.display.accent.as_deref().is_some_and(|a| a.eq_ignore_ascii_case("#7c5cff")) {
        let mut next = layout.clone();
        next.display.accent = Some("#49C9F4".to_string());
        // Without the file rewritten the mark is not set: the next start tries again.
        if let Err(e) = save_json_atomic(&dir.join("layout.json"), &next) {
            tracing::warn!("cannot rewrite layout.json with the new accent: {e}");
            return;
        }
        *layout = next;
    }
    if let Err(e) = save_text_atomic(&mark, "the accent of versions before 0.80.0 was looked at once\n") {
        tracing::warn!("cannot write {ACCENT_MARK}: {e}");
    }
}

/// config.json as at a start: its migrations are written back. `None`: another program holds it.
pub(crate) fn load_config(dir: &Path, issues: &mut Vec<(String, ValidationIssue)>) -> Option<ConfigFile> {
    let before = issues.len();
    // Secrets written by hand are encrypted before the file is validated (the validator accepts blobs only), and written back;
    // a config.json that could not be used is never rewritten.
    let protected = std::cell::Cell::new(false);
    let mut config = load_file(dir, "config.json", default_config, default_config, |text| whole(text, |c| protected.set(protect_secrets(c).unwrap_or_else(|e| {
        tracing::warn!("{e}; config.json is left as it is");
        false
    })), validate_config), issues).ok()?;
    if issues.len() == before {
        if protected.get() {
            if let Err(e) = save_json_atomic(&dir.join("config.json"), &config) {
                tracing::warn!("cannot rewrite config.json with protected secrets: {e}");
            }
        }
        forget_processor_layers_once(dir, &mut config);
    }
    Some(config)
}

pub(crate) fn load_actions(dir: &Path, issues: &mut Vec<(String, ValidationIssue)>) -> Option<ActionsFile> {
    let before = issues.len();
    // T29.P: webhook headers that are still plain text (an older version, a hand edit) are protected and written back.
    let protected = std::cell::Cell::new(false);
    let migrate = |a: &mut ActionsFile| {
        migrate_actions(a);
        protected.set(crate::webhook::protect_headers(a));
    };
    let actions = load_file(dir, "actions.json", default_actions, empty_actions, |text| read_actions(text, migrate), issues).ok()?;
    if protected.get() && issues.len() == before {
        if let Err(e) = save_json_atomic(&dir.join("actions.json"), &actions) {
            tracing::warn!("cannot rewrite actions.json with protected headers: {e}");
        }
    }
    Some(actions)
}

pub(crate) fn load_layout(dir: &Path, actions: &ActionsFile, issues: &mut Vec<(String, ValidationIssue)>) -> Option<LayoutFile> {
    let before = issues.len();
    let mut layout = load_file(dir, "layout.json", default_layout, empty_layout, |text| read_layout(text, actions), issues).ok()?;
    if issues.len() == before {
        move_accent_once(dir, &mut layout);
    }
    Some(layout)
}

pub fn load_or_init(dir: &Path) -> Loaded {
    let mut issues = Vec::new();
    if let Err(e) = fs::create_dir_all(dir) {
        issues.push(("config.json".to_string(), ValidationIssue { code: None, arg: None, path: String::new(), message: format!("cannot create config dir: {e}") }));
    }
    let mut busy = Vec::new();
    let config = load_config(dir, &mut issues).unwrap_or_else(|| {
        busy.push("config.json");
        default_config()
    });
    let actions = load_actions(dir, &mut issues).unwrap_or_else(|| {
        busy.push("actions.json");
        empty_actions()
    });
    let layout = load_layout(dir, &actions, &mut issues).unwrap_or_else(|| {
        busy.push("layout.json");
        empty_layout()
    });
    let devices = load_file(dir, "devices.json", default_devices, default_devices, |text| whole(text, |_| {}, |d: &DevicesFile| {
        if d.version == 1 { Vec::new() } else { vec![trouble("/version", "version must be 1")] }
    }), &mut issues).unwrap_or_else(|e| {
        // T77.6: not written over until it has been read and joined with what is held.
        let held = default_devices();
        crate::userfile::unread(&dir.join("devices.json"), &held);
        issues.push(("devices.json".to_string(), trouble("", format!("cannot read file: {e}"))));
        held
    });

    Loaded { config, actions, layout, devices, issues, busy }
}
#[cfg(test)]
mod accent_tests {
    use super::*;

    fn start(dir: &Path, accent: Option<&str>) -> Option<String> {
        let mut layout = default_layout();
        layout.display.accent = accent.map(str::to_string);
        save_json_atomic(&dir.join("layout.json"), &layout).unwrap();
        let loaded = load_or_init(dir);
        assert_eq!(loaded.issues, []);
        let disk: LayoutFile = serde_json::from_str(&fs::read_to_string(dir.join("layout.json")).unwrap()).unwrap();
        assert_eq!(disk.display.accent, loaded.layout.display.accent, "memory and file agree");
        loaded.layout.display.accent
    }

    #[test]
    fn only_the_old_default_accent_moves_and_only_once() {
        for (before, after) in [(Some("#7C5CFF"), Some("#49C9F4")), (Some("#16a34a"), Some("#16a34a")), (None, None)] {
            let dir = std::env::temp_dir().join(format!("aisana-accent-{}", random_bytes(8).iter().map(|b| format!("{b:02x}")).collect::<String>()));
            fs::create_dir_all(&dir).unwrap();
            assert_eq!(start(&dir, before).as_deref(), after);
            // The violet chosen after the move stays.
            assert_eq!(start(&dir, Some("#7c5cff")).as_deref(), Some("#7c5cff"));
            let _ = fs::remove_dir_all(&dir);
        }
    }
}

#[cfg(test)]
mod gpu_layers_tests {
    use super::*;

    fn with_layers(config: &mut ConfigFile, layers: u32) {
        let mut value = serde_json::to_value(&*config).expect("config serializes");
        value["ai"] = serde_json::json!({ "claude": { "enabled": false, "approvals": true, "timeoutSec": 120 }, "codex": { "enabled": false },
            "gpuLayers": { "model": "Qwen3.5-4B-Q4_K_M.gguf", "gpu": "NVIDIA GeForce RTX 2060 SUPER|7.8", "layers": layers } });
        *config = serde_json::from_value(value).expect("a config of 0.71.1");
    }

    fn layers_on_disk(dir: &Path) -> Option<u32> {
        let text = fs::read_to_string(dir.join("config.json")).expect("config.json");
        let value: serde_json::Value = serde_json::from_str(&text).expect("json");
        value.pointer("/ai/gpuLayers/layers").and_then(|l| l.as_u64()).map(|l| l as u32)
    }

    fn start(dir: &Path) -> Option<u32> {
        let loaded = load_or_init(dir);
        assert_eq!(loaded.issues, [], "the config is a good one");
        let held = loaded.config.ai.and_then(|a| a.gpu_layers).map(|g| g.layers);
        assert_eq!(held, layers_on_disk(dir), "memory and file agree");
        held
    }

    /// T35.R: the note "on the processor" of an older version goes at the first start of 0.71.2, and only then.
    #[test]
    fn the_processor_note_of_an_older_version_is_forgotten_once() {
        let dir = std::env::temp_dir().join(format!("aisana-gpu-layers-{}", random_bytes(8).iter().map(|b| format!("{b:02x}")).collect::<String>()));
        fs::create_dir_all(&dir).unwrap();
        let mut old = default_config();
        with_layers(&mut old, 0);
        save_json_atomic(&dir.join("config.json"), &old).unwrap();
        assert_eq!(start(&dir), None);
        // What 0.71.2 writes after two errors of the card stays.
        save_json_atomic(&dir.join("config.json"), &old).unwrap();
        assert_eq!(start(&dir), Some(0));
        assert_eq!(start(&dir), Some(0));
        // A note that leaves layers on the card is no note of a failure.
        fs::remove_file(dir.join(GPU_LAYERS_MARK)).unwrap();
        with_layers(&mut old, 18);
        save_json_atomic(&dir.join("config.json"), &old).unwrap();
        assert_eq!(start(&dir), Some(18));
        assert!(dir.join(GPU_LAYERS_MARK).exists());
        fs::remove_dir_all(&dir).unwrap();
    }
}

#[cfg(test)]
mod t7310 {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn t7310_when_dpapi_fails_nothing_is_to_be_written() {
        let mut config = default_config();
        config.assist.get_or_insert_with(Default::default).mcp.get_or_insert_with(Default::default).token = Some("plain-token".into());
        let failing = |_: &str| Err::<String, String>("DPAPI is not available".into());
        assert!(protect_secrets_with(&mut config, &failing).is_err(), "the caller does not write the file");
        assert_eq!(protect_secrets_with(&mut config, &|_| Ok(format!("{}x", crate::dpapi::PREFIX))), Ok(true));
    }
}
