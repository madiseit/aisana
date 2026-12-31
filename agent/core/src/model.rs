//! Serde types for on-disk files and state sections. JSON names match the TS types in /shared/src.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

// ===== actions.json =====

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActionsFile {
    pub version: u32,
    pub actions: BTreeMap<String, Action>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaOp {
    PlayPause,
    Next,
    Prev,
    VolUp,
    VolDown,
    Mute,
    /// M15: through the media session only.
    Shuffle,
    Repeat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemOp {
    Lock,
    Sleep,
    /// M17 (DATA_MODEL.md 10.8).
    Shutdown,
    Restart,
    Signout,
    Hibernate,
    DisplayOff,
    TaskManager,
    Settings,
    Explorer,
    EmptyRecycleBin,
}

/// M15: Core Audio toggles (DATA_MODEL.md 2.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioOp {
    MicToggle,
    OutMuteToggle,
}

/// M15: obs-websocket requests (DATA_MODEL.md 2.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObsOp {
    RecordToggle,
    StreamToggle,
    Scene,
    InputMuteToggle,
    SaveReplay,
}

/// Twitch actions (the stream of the signed-in channel): a clip of the last seconds, or an announcement in the chat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TwitchOp {
    Clip,
    Announce,
}

/// YouTube actions (the live stream of the signed-in channel): a message in the chat of the stream, go live with the stream that
/// was scheduled in YouTube Studio, end the stream that is live.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum YoutubeOp {
    Chat,
    Start,
    End,
}

/// One step of a `sequence`: run an action, or wait.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SequenceStep {
    Run {
        #[serde(rename = "actionId")]
        action_id: String,
    },
    Wait {
        #[serde(rename = "delayMs")]
        delay_ms: i64,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", rename_all_fields = "camelCase")]
pub enum Action {
    Hotkey {
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        toggle_var: Option<String>,
        keys: Vec<String>,
    },
    Media {
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        toggle_var: Option<String>,
        op: MediaOp,
    },
    Launch {
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        toggle_var: Option<String>,
        /// Empty when `aumid` names the program (an app of Microsoft Store, DATA_MODEL.md 21).
        #[serde(default, skip_serializing_if = "String::is_empty")]
        program: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        args: Option<Vec<String>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cwd: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        hidden: Option<bool>,
        /// T62.F: the AUMID of an app of Microsoft Store; started as `explorer.exe shell:AppsFolder\<AUMID>`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        aumid: Option<String>,
    },
    OpenUrl {
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        toggle_var: Option<String>,
        url: String,
    },
    System {
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        toggle_var: Option<String>,
        op: SystemOp,
    },
    Audio {
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        toggle_var: Option<String>,
        op: AudioOp,
    },
    Obs {
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        toggle_var: Option<String>,
        op: ObsOp,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scene: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        input: Option<String>,
    },
    Twitch {
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        toggle_var: Option<String>,
        op: TwitchOp,
        /// The text of an `announce`, and only there.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        message: Option<String>,
    },
    Youtube {
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        toggle_var: Option<String>,
        op: YoutubeOp,
        /// The text of the chat message (1..200).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        message: Option<String>,
    },
    Sequence {
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        toggle_var: Option<String>,
        steps: Vec<SequenceStep>,
    },
    /// M29 (T29.7): a picture of the screen, to the clipboard and a file.
    Screenshot {
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        toggle_var: Option<String>,
        area: ShotArea,
    },
    /// M29 (T29.9): a webhook; the rules are in `webhook`.
    Http {
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        toggle_var: Option<String>,
        method: HttpMethod,
        url: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        body: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        headers: Option<BTreeMap<String, String>>,
    },
    /// M30 (T30.1): starts a meeting note, or stops the one that is being recorded.
    NotesRecord {
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        toggle_var: Option<String>,
    },
    /// M63 (DATA_MODEL.md 21): puts the windows of programs where they were.
    WindowsLayout {
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        toggle_var: Option<String>,
        windows: Vec<WindowSpec>,
    },
    /// M30 (T30.8): a service on one entity of Home Assistant.
    Ha {
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        toggle_var: Option<String>,
        entity_id: String,
        service: HaService,
    },
}

/// One window of a `windows_layout`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WindowSpec {
    /// The file of the program, without a path. Empty when `aumid` names the window.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub exe: String,
    /// T62.F: an app of Microsoft Store; its window is found by `PKEY_AppUserModel_ID`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aumid: Option<String>,
    pub monitor: u32,
    /// `[x, y, w, h]` as shares (0..1) of the work area of the monitor.
    pub rect: [f64; 4],
    pub state: WindowState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WindowState {
    Normal,
    Maximized,
}

/// What a `ha` action does with its entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HaService {
    Toggle,
    TurnOn,
    TurnOff,
    Scene,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum HttpMethod {
    Get,
    Post,
}

/// What a `screenshot` action takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShotArea {
    Screen,
    Window,
    Region,
}

impl Action {
    pub fn name(&self) -> &str {
        match self {
            Action::Hotkey { name, .. }
            | Action::Media { name, .. }
            | Action::Launch { name, .. }
            | Action::OpenUrl { name, .. }
            | Action::System { name, .. }
            | Action::Audio { name, .. }
            | Action::Obs { name, .. }
            | Action::Twitch { name, .. }
            | Action::Youtube { name, .. }
            | Action::Sequence { name, .. }
            | Action::Screenshot { name, .. }
            | Action::Http { name, .. }
            | Action::NotesRecord { name, .. }
            | Action::WindowsLayout { name, .. }
            | Action::Ha { name, .. } => name,
        }
    }

    pub fn toggle_var(&self) -> Option<&str> {
        match self {
            Action::Hotkey { toggle_var, .. }
            | Action::Media { toggle_var, .. }
            | Action::Launch { toggle_var, .. }
            | Action::OpenUrl { toggle_var, .. }
            | Action::System { toggle_var, .. }
            | Action::Audio { toggle_var, .. }
            | Action::Obs { toggle_var, .. }
            | Action::Twitch { toggle_var, .. }
            | Action::Youtube { toggle_var, .. }
            | Action::Sequence { toggle_var, .. }
            | Action::Screenshot { toggle_var, .. }
            | Action::Http { toggle_var, .. }
            | Action::NotesRecord { toggle_var, .. }
            | Action::WindowsLayout { toggle_var, .. }
            | Action::Ha { toggle_var, .. } => toggle_var.as_deref(),
        }
    }

    /// Short type name, as it appears in JSON ("hotkey", "open_url", ...).
    pub fn type_name(&self) -> &'static str {
        match self {
            Action::Hotkey { .. } => "hotkey",
            Action::Media { .. } => "media",
            Action::Launch { .. } => "launch",
            Action::OpenUrl { .. } => "open_url",
            Action::System { .. } => "system",
            Action::Audio { .. } => "audio",
            Action::Obs { .. } => "obs",
            Action::Twitch { .. } => "twitch",
            Action::Youtube { .. } => "youtube",
            Action::Sequence { .. } => "sequence",
            Action::Screenshot { .. } => "screenshot",
            Action::Http { .. } => "http",
            Action::NotesRecord { .. } => "notes_record",
            Action::WindowsLayout { .. } => "windows_layout",
            Action::Ha { .. } => "ha",
        }
    }
}

// ===== layout.json =====

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Grid {
    /// 3..8 (DATA_MODEL.md 3.1); checked by `validate_layout`.
    pub cols: u8,
    /// 2..5.
    pub rows: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayoutFile {
    pub version: u32,
    pub grid: Grid,
    pub display: DisplaySettings,
    pub pages: Vec<Page>,
}

/// The layout section sent to the phone: LayoutFile without `version`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientLayout {
    pub grid: Grid,
    pub display: DisplaySettings,
    pub pages: Vec<Page>,
}

impl LayoutFile {
    pub fn to_client(&self) -> ClientLayout {
        ClientLayout {
            grid: self.grid.clone(),
            display: self.display.clone(),
            pages: self.pages.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Page {
    pub id: String,
    pub name: String,
    pub items: Vec<LayoutItem>,
    /// Context page (M11): shown while one of these apps (lower-case exe names) is active on the PC.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apps: Option<Vec<String>>,
    /// M13: a popup group, opened over the current page by a button with `popup`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub popup: Option<bool>,
    /// M13: popup pages only: keep the panel open after a key inside it was pressed.
    #[serde(default, skip_serializing_if = "Option::is_none", rename = "stayOpen")]
    pub stay_open: Option<bool>,
    /// Shown automatically between these two times of day on the phone (when no app page applies).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<PageTime>,
}

/// `from` and `to` are `HH:MM` on the phone's clock; `from` later than `to` crosses midnight.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageTime {
    pub from: String,
    pub to: String,
}

/// `material` was replaced by `moon` in 0.92.0; layouts, backups and old windows may still send it.
fn read_theme<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    Ok(Option::<String>::deserialize(d)?.map(|t| if t == "material" { "moon".to_string() } else { t }))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplaySettings {
    pub dim_after_sec: i64,
    pub dim_level: f64,
    pub sleep_after_sec: i64,
    pub pixel_shift: bool,
    pub night: Night,
    /// M11: switch to context pages automatically; absent = true.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_pages: Option<bool>,
    /// M13: `amoled` | `studio` | `moon` | `glass`; absent = amoled (checked by `validate_layout`).
    /// A saved `material` (before 0.92.0) is read as `moon`.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "read_theme")]
    pub theme: Option<String>,
    /// M13: `#rrggbb`; absent = `#7c5cff`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
    /// M13: `aurora` | `sunset` | `ocean` | `graphite` | `album` (Glass only); absent = aurora.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wallpaper: Option<String>,
    /// M14: `standard` | `full` (DESIGN.md 2.1); absent = standard.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_face: Option<String>,
    /// M14: show the labels of keys by default; absent = true.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_labels: Option<bool>,
    /// M14: interface language `auto` | `en` | `ru` (DESIGN.md 6); absent = auto.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// M14: `landscape` | `portrait` (DATA_MODEL.md 3.7); absent = landscape.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orientation: Option<String>,
    /// DESIGN.md 4.15: theme of the settings window `system` | `light` | `dark`; absent = system.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_theme: Option<String>,
    /// DESIGN.md 11.4: `"moon"` | `"graphite"` | `"classic"`; absent = `"moon"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_style: Option<String>,
    /// M48 (DESIGN.md 9.2): the voice assistant on the phone; absent = true. `false`: no `voice`/`face` sections to phones.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assistant: Option<bool>,
    /// M48 (DESIGN.md 9.3): glow of the face on the phone `bright` | `soft` | `off`; absent or unknown = bright (kept as is).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face_glow: Option<String>,
}

impl DisplaySettings {
    /// M48: whether the voice assistant is on for the phones (absent = on).
    pub fn assistant_on(&self) -> bool {
        self.assistant != Some(false)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Night {
    pub enabled: bool,
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ButtonLook {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bind {
    pub var: String,
    pub states: BTreeMap<String, ButtonLook>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ButtonItem {
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub navigate: Option<String>,
    /// M13: id of a popup page opened over the current one (alone, or after `actionId` succeeded).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub popup: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confirm: Option<bool>,
    /// M44: the action of a double tap; the phone sends it in an ordinary `press`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub double_action_id: Option<String>,
    /// M44: the action of a hold; never together with `confirm: true`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hold_action_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bind: Option<Bind>,
    /// T31.R: the catalog item the button was made from; its caption follows the language of the phone until renamed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalog_id: Option<String>,
    /// M14: `standard` | `full`; overrides `display.keyFace`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<String>,
    /// M14: overrides `display.keyLabels`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_label: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClockItem {
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SysItem {
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// M15: a graph of the last 2 minutes (DATA_MODEL.md 6.5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graph: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatusesItem {
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusTileItem {
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub status_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NotificationsItem {
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// "Now playing" widget (M11); a missing action id means the key is not drawn.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaItem {
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prev_action: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub play_action: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_action: Option<String>,
}

/// M15: volume slider (DATA_MODEL.md 6.6); a missing action falls back to `vol-up` / `vol-down` / `vol-mute` when they exist.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VolumeItem {
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub up_action: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub down_action: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mute_action: Option<String>,
}

/// M15: timer (DATA_MODEL.md 6.7); lives on the phone only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimerItem {
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// Minutes, 1..4 values of 1..180; absent = [25, 5].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presets: Option<Vec<i64>>,
}

/// M15: weather (DATA_MODEL.md 6.3) and OBS (6.4) widgets carry no settings of their own.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlainItem {
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// M21: 1x1 voice key (DATA_MODEL.md 12); sends no actionId, the phone starts the voice session itself.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoiceItem {
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// M22: one list on the phone (DATA_MODEL.md 13.7); `list_id` is the id of a list the agent issued.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListWidgetItem {
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub list_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
// A button is the largest item and the most common one: a few hundred of them at most, so no box.
#[allow(clippy::large_enum_variant)]
pub enum LayoutItem {
    Button(ButtonItem),
    Clock(ClockItem),
    Sys(SysItem),
    Statuses(StatusesItem),
    Status(StatusTileItem),
    Notifications(NotificationsItem),
    Media(MediaItem),
    Volume(VolumeItem),
    Timer(TimerItem),
    Weather(PlainItem),
    Obs(PlainItem),
    Ai(AiItem),
    Twitch(PlainItem),
    Youtube(PlainItem),
    /// M17: charge of the PC and of Bluetooth devices (DATA_MODEL.md 10.6).
    Battery(PlainItem),
    /// M17: unread mail (DATA_MODEL.md 10.7).
    Mail(PlainItem),
    /// M32 (T32.2): the next events of the calendar.
    Calendar(PlainItem),
    /// The keys of the page of the app in front, shown inside a widget.
    Context(PlainItem),
    Voice(VoiceItem),
    /// M22: the next reminders (DATA_MODEL.md 13.7).
    Reminders(PlainItem),
    /// M22: one list with tick marks (DATA_MODEL.md 13.7).
    List(ListWidgetItem),
    /// M48 (DESIGN.md 9.1): the ring face with text; reads the `face` and `voice` sections.
    Assistant(PlainItem),
}

impl LayoutItem {
    /// (id, x, y, w, h) of any item kind.
    pub fn rect(&self) -> (&str, i32, i32, i32, i32) {
        match self {
            LayoutItem::Button(i) => (&i.id, i.x, i.y, i.w, i.h),
            LayoutItem::Clock(i) => (&i.id, i.x, i.y, i.w, i.h),
            LayoutItem::Sys(i) => (&i.id, i.x, i.y, i.w, i.h),
            LayoutItem::Statuses(i) => (&i.id, i.x, i.y, i.w, i.h),
            LayoutItem::Status(i) => (&i.id, i.x, i.y, i.w, i.h),
            LayoutItem::Voice(i) => (&i.id, i.x, i.y, i.w, i.h),
            LayoutItem::Notifications(i) => (&i.id, i.x, i.y, i.w, i.h),
            LayoutItem::Media(i) => (&i.id, i.x, i.y, i.w, i.h),
            LayoutItem::Volume(i) => (&i.id, i.x, i.y, i.w, i.h),
            LayoutItem::Timer(i) => (&i.id, i.x, i.y, i.w, i.h),
            LayoutItem::Weather(i) | LayoutItem::Obs(i) | LayoutItem::Twitch(i) | LayoutItem::Youtube(i) | LayoutItem::Context(i) | LayoutItem::Battery(i) | LayoutItem::Mail(i) | LayoutItem::Calendar(i) | LayoutItem::Assistant(i) => (&i.id, i.x, i.y, i.w, i.h),
            LayoutItem::Ai(i) => (&i.id, i.x, i.y, i.w, i.h),
            LayoutItem::Reminders(i) => (&i.id, i.x, i.y, i.w, i.h),
            LayoutItem::List(i) => (&i.id, i.x, i.y, i.w, i.h),
        }
    }

    /// Moves any item kind to (x, y).
    pub fn set_pos(&mut self, x: i32, y: i32) {
        match self {
            LayoutItem::Button(i) => (i.x, i.y) = (x, y),
            LayoutItem::Clock(i) => (i.x, i.y) = (x, y),
            LayoutItem::Sys(i) => (i.x, i.y) = (x, y),
            LayoutItem::Statuses(i) => (i.x, i.y) = (x, y),
            LayoutItem::Status(i) => (i.x, i.y) = (x, y),
            LayoutItem::Voice(i) => (i.x, i.y) = (x, y),
            LayoutItem::Notifications(i) => (i.x, i.y) = (x, y),
            LayoutItem::Media(i) => (i.x, i.y) = (x, y),
            LayoutItem::Volume(i) => (i.x, i.y) = (x, y),
            LayoutItem::Timer(i) => (i.x, i.y) = (x, y),
            LayoutItem::Weather(i) | LayoutItem::Obs(i) | LayoutItem::Twitch(i) | LayoutItem::Youtube(i) | LayoutItem::Context(i) | LayoutItem::Battery(i) | LayoutItem::Mail(i) | LayoutItem::Calendar(i) | LayoutItem::Assistant(i) => (i.x, i.y) = (x, y),
            LayoutItem::Ai(i) => (i.x, i.y) = (x, y),
            LayoutItem::Reminders(i) => (i.x, i.y) = (x, y),
            LayoutItem::List(i) => (i.x, i.y) = (x, y),
        }
    }

    pub fn kind_name(&self) -> &'static str {
        match self {
            LayoutItem::Button(_) => "button",
            LayoutItem::Clock(_) => "clock",
            LayoutItem::Sys(_) => "sys",
            LayoutItem::Statuses(_) => "statuses",
            LayoutItem::Status(_) => "status",
            LayoutItem::Notifications(_) => "notifications",
            LayoutItem::Media(_) => "media",
            LayoutItem::Volume(_) => "volume",
            LayoutItem::Timer(_) => "timer",
            LayoutItem::Weather(_) => "weather",
            LayoutItem::Obs(_) => "obs",
            LayoutItem::Ai(_) => "ai",
            LayoutItem::Twitch(_) => "twitch",
            LayoutItem::Youtube(_) => "youtube",
            LayoutItem::Battery(_) => "battery",
            LayoutItem::Mail(_) => "mail",
            LayoutItem::Calendar(_) => "calendar",
            LayoutItem::Context(_) => "context",
            LayoutItem::Voice(_) => "voice",
            LayoutItem::Reminders(_) => "reminders",
            LayoutItem::List(_) => "list",
            LayoutItem::Assistant(_) => "assistant",
        }
    }
}

// ===== config.json / devices.json =====

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigFile {
    pub version: u32,
    pub agent_name: String,
    pub port: u32,
    pub bind: String,
    pub api_token: String,
    pub autostart: bool,
    /// M14: ask GitHub once a day for a newer release (ARCHITECTURE.md 8a); absent = true.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_check: Option<bool>,
    pub usb: UsbConfig,
    pub collectors: Collectors,
    /// M15 (DATA_MODEL.md 6.3); absent = off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weather: Option<WeatherConfig>,
    /// M15 (DATA_MODEL.md 6.4); absent = off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub obs: Option<ObsConfig>,
    /// M16 (DATA_MODEL.md 6.8); absent = off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ai: Option<AiConfig>,
    /// Twitch (stream numbers and keys of the signed-in channel); absent = off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub twitch: Option<TwitchConfig>,
    /// YouTube (live numbers and a chat key of the signed-in channel); absent = off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub youtube: Option<YoutubeConfig>,
    /// M17 (DATA_MODEL.md 10.7): the mailboxes whose unread count is shown; absent = none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mail: Option<MailConfig>,
    /// M17 (DATA_MODEL.md 10.4): Windows notifications on the phone; absent = off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub windows_notifications: Option<WindowsNotificationsConfig>,
    /// M18 (DATA_MODEL.md 11.2): the policy for phones on public networks; absent = `allowPublic: true`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network: Option<NetworkConfig>,
    /// M24 (DATA_MODEL.md 14): `media.lyrics.enabled`, off by default; absent = off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media: Option<MediaConfig>,
    /// T26.7: `voice.context.enabled` - hints by the active program when the island opens; absent = off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<VoiceConfig>,
    /// T29.5: how the island of the PC rests while a song plays; absent = the bar, 10 px, in the middle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub island: Option<IslandConfig>,
    /// T29.P: how the server of the phone is reached.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<ServerConfig>,
    /// M30 (T30.1): meeting notes; absent = the sound is not kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<NotesConfig>,
    /// M30 (T30.8): Home Assistant; absent = off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ha: Option<HaConfig>,
    /// M32 (T32.2): the calendar; absent = off. Written by `calendar_set` only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calendar: Option<CalendarConfig>,
    /// M32 (T32.3): the mini panel of the tray; absent = the first keys of the first page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tray: Option<TrayConfig>,
    /// T72.6 (DATA_MODEL.md 4): the screen helper; absent = the default list of programs it does not touch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assist: Option<AssistConfig>,
}

/// `config.assist` (T72.6), written by `assist_set` only.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistConfig {
    /// Names of programs (exe, no path) the owner added; absent = empty. The always protected ones live in code (T72.8).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked_apps: Option<Vec<String>>,
    /// T73.1: the MCP server; absent = off. Written by `mcp_set` and `mcp_reset` only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcp: Option<McpConfig>,
    /// T80: the smart mode; absent = off. Written by the `smart_*` commands only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smart: Option<SmartConfig>,
}

/// The number of the text of the consent: it grows when the text changes in meaning, and the consent is asked again.
pub const SMART_CONSENT: u32 = 1;

/// Who the smart mode asks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SmartUse {
    #[default]
    Off,
    Chatgpt,
    Claude,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SmartEffort {
    Low,
    Medium,
    High,
}

impl SmartEffort {
    pub fn word(self) -> &'static str {
        match self {
            SmartEffort::Low => "low",
            SmartEffort::Medium => "medium",
            SmartEffort::High => "high",
        }
    }
}

/// `config.assist.smart` (DATA_MODEL.md).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SmartConfig {
    #[serde(default, rename = "use")]
    pub provider: SmartUse,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consent: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<SmartEffort>,
}

impl SmartConfig {
    pub fn consented(&self) -> bool {
        self.consent == Some(SMART_CONSENT)
    }

    /// The provider that may be asked: only with the consent.
    pub fn active(&self) -> SmartUse {
        if self.consented() { self.provider } else { SmartUse::Off }
    }
}

/// `config.assist.mcp` (T73.1).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct McpConfig {
    pub on: bool,
    /// `dpapi:...`; never given to the window, a backup or a report.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
}

/// `config.tray` (T32.3), written by `tray_favorites_set` only.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayConfig {
    /// At most six ids of `actions.json`.
    pub favorites: Vec<String>,
}

/// `config.calendar` (T32.2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarConfig {
    /// The ICS link under DPAPI (`dpapi:...`): whoever has it reads the calendar.
    pub url: String,
}

/// `config.ha` (T30.8), written by the settings window only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HaConfig {
    /// `https://...`, or `http://` of this computer or the local network.
    pub url: String,
    /// The long-lived token as a DPAPI blob.
    pub token: String,
    /// The entities the user chose for voice control and the state of buttons.
    #[serde(default)]
    pub entities: Vec<String>,
}

/// `config.notes`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotesConfig {
    /// "Keep the sound": the recording stays next to the note as a WAV file; off by default.
    #[serde(default)]
    pub keep_audio: bool,
    /// The reminder to tell the others about the recording was shown (once, at the first note).
    #[serde(default)]
    pub warned: bool,
}

/// `config.server` (T29.P).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerConfig {
    /// Names of the owner's own (a domain, a VPN name) that requests may carry in `Host`; empty by default.
    #[serde(default)]
    pub allowed_hosts: Vec<String>,
}

/// `config.island` (T29.5). Words that are not known fall back to the default.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IslandConfig {
    /// `bar` or `lyrics`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resting_mode: Option<String>,
    /// 6..=16 logical pixels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bar_height: Option<u32>,
    /// `left`, `center` or `right`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bar_position: Option<String>,
}

/// `config.voice`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct VoiceConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<VoiceContextConfig>,
    /// T27.8: `voice.notices.enabled`, on by default; absent = on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notices: Option<VoiceNoticesConfig>,
    /// T29.3: `voice.duckMusic`, other sounds are turned down while the microphone records; absent = on.
    #[serde(default, rename = "duckMusic", skip_serializing_if = "Option::is_none")]
    pub duck_music: Option<bool>,
    /// T62.5: `voice.dictation`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dictation: Option<VoiceDictationConfig>,
}

/// `config.voice.dictation` (DATA_MODEL.md 22).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct VoiceDictationConfig {
    /// The language a dictation is translated into; absent = written as it was said.
    #[serde(default, rename = "translateTo", skip_serializing_if = "Option::is_none")]
    pub translate_to: Option<String>,
    /// T62.F (DATA_MODEL.md 23): what starts a dictation with translation; absent = a double Shift.
    #[serde(default, rename = "translateHotkey", skip_serializing_if = "TranslateHotkey::is_default")]
    pub translate_hotkey: TranslateHotkey,
}

/// `voice.dictation.translateHotkey`: `"double_shift"`, a chord (a list of key names) or `null` (off).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum TranslateHotkey {
    #[default]
    DoubleShift,
    Chord(Vec<String>),
    Off,
}

impl TranslateHotkey {
    pub fn is_default(&self) -> bool {
        *self == TranslateHotkey::DoubleShift
    }
}

impl Serialize for TranslateHotkey {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            TranslateHotkey::DoubleShift => s.serialize_str("double_shift"),
            TranslateHotkey::Chord(keys) => keys.serialize(s),
            TranslateHotkey::Off => s.serialize_none(),
        }
    }
}

impl<'de> Deserialize<'de> for TranslateHotkey {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        match serde_json::Value::deserialize(d)? {
            serde_json::Value::Null => Ok(TranslateHotkey::Off),
            serde_json::Value::String(s) if s == "double_shift" => Ok(TranslateHotkey::DoubleShift),
            serde_json::Value::Array(items) => {
                let keys: Option<Vec<String>> = items.into_iter().map(|v| v.as_str().map(str::to_string)).collect();
                keys.filter(|k| !k.is_empty() && k.len() <= 4).map(TranslateHotkey::Chord).ok_or_else(|| D::Error::custom("translateHotkey: a chord is 1..4 key names"))
            }
            _ => Err(D::Error::custom("translateHotkey is \"double_shift\", a list of keys or null")),
        }
    }
}

/// `config.voice.notices`: short notes of the island about the state of the PC.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoiceNoticesConfig {
    #[serde(default = "yes")]
    pub enabled: bool,
}

impl Default for VoiceNoticesConfig {
    fn default() -> Self {
        VoiceNoticesConfig { enabled: true }
    }
}

fn yes() -> bool {
    true
}

/// `config.voice.context`: the island may look at the name of the active program and the selected text when it opens.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct VoiceContextConfig {
    #[serde(default)]
    pub enabled: bool,
}

/// `config.media`: what the "Now playing" widget may do besides showing the session.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MediaConfig {
    /// Song lyrics from lrclib.net (the artist, the title and the duration are sent); absent = off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lyrics: Option<LyricsConfig>,
}

/// `config.media.lyrics`: the lookup switch and the window of the words on the PC (DESIGN.md 4.17).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsConfig {
    #[serde(default)]
    pub enabled: bool,
    /// `"off" | "auto" | "always"`; absent or unknown = `"auto"` (read through `PcOverlay::parse`, so a hand-edited value never rejects the file).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pc_overlay: Option<String>,
}

/// `allowPublic: false` closes every connection that arrives on a public network.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkConfig {
    pub allow_public: bool,
}

/// The switch of the Windows notifications and the apps (display names) that are not shown.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WindowsNotificationsConfig {
    pub enabled: bool,
    #[serde(default)]
    pub exclude: Vec<String>,
    /// M18 (DATA_MODEL.md 11.5): how much of a notification is sent to the phone; absent = the defaults.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub privacy: Option<NotifPrivacy>,
}

/// `full` = title and text, `app` = only the name of the program (the text never leaves the PC).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PrivacyMode {
    Full,
    App,
}

/// `default` applies to every program that is not in `apps` (and not one of the built-in messenger names, see `winnotif::privacy_for`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NotifPrivacy {
    pub default: PrivacyMode,
    #[serde(default)]
    pub apps: std::collections::BTreeMap<String, PrivacyMode>,
}

/// Up to three mailboxes. Only the host given here is ever connected to for mail (ARCHITECTURE.md S21).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MailConfig {
    pub accounts: Vec<MailAccount>,
}

/// `password` is only ever `dpapi:<base64>` on disk, written by `set_mail_password`; the IPC answer leaves it out and sets `passwordSet`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MailAccount {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: u32,
    pub user: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password_set: Option<bool>,
    /// A plain action (for example `open_url`) pressed by a tap on the mailbox in the widget.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open_action_id: Option<String>,
}

/// The `mail` section (PROTOCOL.md 3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MailInfo {
    pub accounts: Vec<MailAccountInfo>,
    pub updated_at: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MailAccountInfo {
    pub id: String,
    pub name: String,
    pub unread: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// The action a tap on the mailbox presses (an id only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open_action_id: Option<String>,
}

/// One device in the `battery` section.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BatteryDevice {
    pub name: String,
    pub pct: u32,
    /// `pc` or `bt`.
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub charging: Option<bool>,
}

/// The `battery` section: the PC first, then the devices by name, at most 8.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatteryInfo {
    pub devices: Vec<BatteryDevice>,
    pub updated_at: u64,
}

/// `secret` (the client secret of the owner's Google application, which Google's device flow requires and which is not
/// confidential for this kind of client) and `tokens` are only ever `dpapi:<base64>` on disk; the IPC answer leaves them out
/// and sets `secretSet` / `tokensSet`. The secret is written by `set_youtube_secret`, the tokens by the sign-in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct YoutubeConfig {
    pub enabled: bool,
    #[serde(default)]
    pub client_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secret: Option<String>,
    /// The channel that signed in (its title); written by the sign-in only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tokens: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secret_set: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tokens_set: Option<bool>,
}

/// The `youtube` section: what the phone shows. No token ever appears here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct YoutubeInfo {
    pub connected: bool,
    pub channel: String,
    pub live: bool,
    pub viewers: u64,
    /// Absent when the channel hides its subscriber count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subscribers: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<u64>,
}

/// `tokens` is only ever `dpapi:<base64>` on disk (the access and the refresh token together); the IPC answer leaves it out
/// and sets `tokensSet`. `client_id` is the id of a Twitch application of the owner (a public client: no secret exists).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TwitchConfig {
    pub enabled: bool,
    #[serde(default)]
    pub client_id: String,
    /// The channel that signed in (`login`, `id`); written by the sign-in only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub login: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tokens: Option<String>,
    /// Only in `get_config` answers; never stored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tokens_set: Option<bool>,
}

/// The `twitch` section: what the phone shows. No token ever appears here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TwitchInfo {
    pub connected: bool,
    pub login: String,
    pub live: bool,
    pub viewers: u64,
    pub followers: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<u64>,
}

/// M16: AI coding helpers. `hook_token` is created by `cc_install`, guards only `/api/cc/*`, and is never sent to the window.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiConfig {
    pub claude: AiClaudeConfig,
    pub codex: AiCodexConfig,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hook_token: Option<String>,
    /// What the user chose to allow always (the phone's "Always allow"); changed only by the agent and the rules list of the window.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<crate::ai::AiRule>,
    /// The ready answers of "Deny and say" (0..4 texts); absent = the built-in three.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replies: Option<Vec<String>>,
    /// T28.1: the local model could not load on the video card; written by the agent only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gpu_layers: Option<GpuLayers>,
}

/// `config.ai.gpuLayers`: the layers a model runs with on a video card, after a failed start. Another model or another card
/// forgets it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GpuLayers {
    /// The file name of the model.
    pub model: String,
    /// `<name>|<video memory in GB>`.
    pub gpu: String,
    pub layers: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiClaudeConfig {
    pub enabled: bool,
    pub approvals: bool,
    /// 60 | 120 | 300.
    pub timeout_sec: u32,
    /// Read the limits from the Claude account (needed for the VS Code extension, which has no statusline); off by default.
    #[serde(default)]
    pub account_limits: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiCodexConfig {
    pub enabled: bool,
    /// Phone approvals for Codex (its `PermissionRequest` hook); absent = on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approvals: Option<bool>,
}

/// M16: the `ai` widget (DATA_MODEL.md 6.8); `show` is `both` (default) | `claude` | `codex`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiItem {
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeatherConfig {
    pub enabled: bool,
    pub place: String,
    pub lat: f64,
    pub lon: f64,
    /// `metric` | `imperial`.
    pub units: String,
}

/// `password` is only ever `dpapi:<base64>` on disk; the IPC answer leaves it out and sets `passwordSet` instead.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObsConfig {
    pub enabled: bool,
    pub port: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    /// Only in `get_config` answers; never stored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password_set: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsbConfig {
    pub enabled: bool,
    pub adb_path: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Collectors {
    pub sys: SysCollectorConfig,
    pub checks: Vec<HttpCheck>,
    /// M11; absent = enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus: Option<SwitchConfig>,
    /// M11; absent = enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media: Option<SwitchConfig>,
    /// M15 (DATA_MODEL.md 6.6); absent = enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio: Option<SwitchConfig>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SwitchConfig {
    pub enabled: bool,
}

impl Collectors {
    pub fn audio_enabled(&self) -> bool {
        self.audio.as_ref().is_none_or(|c| c.enabled)
    }

    pub fn focus_enabled(&self) -> bool {
        self.focus.as_ref().is_none_or(|c| c.enabled)
    }

    pub fn media_enabled(&self) -> bool {
        self.media.as_ref().is_none_or(|c| c.enabled)
    }
}

/// One key of the app strip (DATA_MODEL.md 10.5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StripKey {
    pub action_id: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

/// The `strip` section: the keys of the built-in template of the app in front, at most 16.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StripInfo {
    pub app: String,
    pub template: String,
    pub name: String,
    pub keys: Vec<StripKey>,
    /// `img:<hash16>` of the program's own icon when its exe is among the installed programs (DATA_MODEL.md 10.5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

/// Active PC window: the executable name only, NEVER the window title (S16).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FocusInfo {
    pub app: Option<String>,
}

/// Current Windows media session.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaInfo {
    pub source: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artist: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album: Option<String>,
    pub playing: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position_sec: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_sec: Option<u64>,
    pub position_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub art: Option<String>,
    /// M15: GSMTC `IsShuffleActive`; absent when the source has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shuffle: Option<bool>,
    /// M15: `none` | `list` | `track`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat: Option<String>,
}

/// M15: weather section (DATA_MODEL.md 6.3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeatherInfo {
    pub place: String,
    pub units: String,
    pub updated_at: u64,
    pub current: WeatherNow,
    pub daily: Vec<WeatherDay>,
    /// 0.23 (PROTOCOL.md WeatherInfo): the next 6 hours, `time` is the local `HH:mm`; absent when the answer has no hours.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hourly: Option<Vec<WeatherHour>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeatherHour {
    pub time: String,
    pub temp: i64,
    pub code: u32,
    pub is_day: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeatherNow {
    pub temp: i64,
    pub code: u32,
    pub is_day: bool,
    pub wind: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeatherDay {
    pub date: String,
    pub min: i64,
    pub max: i64,
    pub code: u32,
}

/// M15: OBS section (DATA_MODEL.md 6.4); the password never appears here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObsInfo {
    pub connected: bool,
    pub recording: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record_started_at: Option<u64>,
    pub streaming: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream_started_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene: Option<String>,
    pub replay_buffer: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SysCollectorConfig {
    pub enabled: bool,
    pub interval_sec: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HttpCheck {
    pub id: String,
    pub label: String,
    pub url: String,
    pub interval_sec: i64,
    pub timeout_sec: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expect_status: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DevicesFile {
    pub version: u32,
    pub devices: Vec<DeviceRecord>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceRecord {
    pub id: String,
    pub name: String,
    /// Before M18: SHA-256 of the token as hex. Migrated to `key_dpapi` at the first start and then removed from the file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token_hash: Option<String>,
    /// M18: `K_dev` (SHA-256 of the token, hex) protected by DPAPI as `dpapi:<base64>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_dpapi: Option<String>,
    /// M18 (DATA_MODEL.md 11.3): may this phone answer Claude Code questions. Phones paired before M18 got `true` at the
    /// update; new ones start with `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub can_approve: Option<bool>,
    pub created_at: u64,
    pub last_seen_at: u64,
    /// M14: `client.version` of the last `pair` / `hello` (ARCHITECTURE.md 8a); absent for phones seen before it was kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_version: Option<String>,
}

// ===== State sections =====

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SysStats {
    pub cpu: u32,
    pub mem: SysMem,
    pub disks: Vec<SysDisk>,
    pub net: SysNet,
    pub uptime_sec: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SysMem {
    pub used_mb: u64,
    pub total_mb: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SysDisk {
    pub mount: String,
    pub used_gb: u64,
    pub total_gb: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SysNet {
    pub rx_kbps: u64,
    pub tx_kbps: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StatusState {
    Ok,
    Warn,
    Error,
    Running,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StatusSource {
    Push,
    Check,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusItem {
    pub id: String,
    pub label: String,
    pub state: StatusState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    pub source: StatusSource,
    pub updated_at: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NotifLevel {
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Notification {
    pub id: String,
    pub ts: u64,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    pub level: NotifLevel,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// M17: the display name of the Windows app a `source: "windows"` notification came from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    /// M17: a tap on the phone sends `notif_open` (the program is known).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub openable: Option<bool>,
    /// M18 (DATA_MODEL.md 11.5): the text was kept on the PC; the phone shows `New notification` and `title` is the program.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum VarValue {
    Bool(bool),
    Num(serde_json::Number),
    Str(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationIssue {
    pub path: String,
    pub message: String,
    /// T77.4: what the window says in its own language ("action_gone"), and what it is about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arg: Option<String>,
}
