//! M63, "show me once" (DATA_MODEL.md 21, D-55). While it records, the PC notes high-level events only: which programs got a
//! window, which actions of Aisana ran, whether music began to play. It looks at the list of windows and at the player once a
//! second; it never listens to the keyboard or the mouse, and reads neither text, addresses nor the content of a window. At
//! the end the events become ordinary actions and one `sequence`, shown to the user before anything is saved.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::model::{Action, ActionsFile, ButtonItem, LayoutFile, LayoutItem, MediaOp, Page, SequenceStep, WindowSpec, WindowState};
use crate::voice::addbutton::{free_cell, new_id};
use crate::voice::tools::ToolCall;
use crate::voice::winops::{order_monitors, DesktopWindow, Rect};

/// A recording stops by itself after this.
pub const LIMIT: Duration = Duration::from_secs(300);
/// How often the windows and the player are looked at.
pub const LOOK_EVERY: Duration = Duration::from_secs(1);
/// The pause after the programs were started.
const AFTER_LAUNCH_MS: i64 = 500;
const MAX_STEPS: usize = 10;
pub const MAX_WINDOWS: usize = 8;
/// The smallest side of a window, as a share of the work area.
const MIN_SIDE: f64 = 0.1;
pub const MAX_NAME: usize = 40;

pub const ALREADY: &str = "Already recording";
pub const NOT_RECORDING: &str = "Not recording";
pub const NOTHING: &str = "Nothing was recorded";

/// One line of the card: only for showing; what runs is kept by the PC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShowStep {
    /// `launch`, `windows_layout`, `action` or `media_play`.
    pub kind: String,
    /// The name of a program or of an action; the number of windows of a layout; empty for music.
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

/// What the window shows of a recording (`show_state`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct ShowState {
    pub recording: bool,
    pub seconds: u64,
    pub steps: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// A program that had no window before (its full path).
    Launch(String),
    /// An action of the user that ran.
    Action(String),
    /// A voice command an action can repeat, with its words for the card.
    Call(Box<ToolCall>, String),
}

/// T62.F: an AUMID in an action: 1..260 characters of `A-Z a-z 0-9 . _ ! -`. Nothing else is ever put after `shell:AppsFolder\`.
pub fn valid_aumid(aumid: &str) -> bool {
    (1..=260).contains(&aumid.chars().count()) && aumid.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '!' | '-'))
}

/// T62.F: how an app of Microsoft Store is started: `explorer.exe shell:AppsFolder\<AUMID>` (a command, no shell).
pub fn aumid_command(aumid: &str) -> (String, Vec<String>) {
    (crate::installed::explorer(), vec![format!("{}{aumid}", crate::installed::STORE_PREFIX)])
}

/// The AUMID in `shell:AppsFolder\<AUMID>`, the way the recording names an app of Store.
pub fn aumid_of_target(program: &str) -> Option<&str> {
    program.get(..crate::installed::STORE_PREFIX.len()).filter(|p| p.eq_ignore_ascii_case(crate::installed::STORE_PREFIX)).map(|_| &program[crate::installed::STORE_PREFIX.len()..])
}

/// The program of a `launch` as the recording knows it: an app of Store is `shell:AppsFolder\<AUMID>`.
fn launch_program(program: &str, aumid: &Option<String>) -> String {
    match aumid {
        Some(a) => format!("{}{a}", crate::installed::STORE_PREFIX),
        None => program.to_string(),
    }
}

/// The key of a window of a layout, the same as `file_of` gives for its program.
fn spec_key(spec: &WindowSpec) -> String {
    spec.aumid.as_deref().map_or_else(|| spec.exe.to_lowercase(), str::to_lowercase)
}

/// How far a window must move (pixels, any edge) to count as "rearranged".
const MOVED_BY: i32 = 8;

fn moved(a: Rect, b: Rect) -> bool {
    [(a.left, b.left), (a.top, b.top), (a.right, b.right), (a.bottom, b.bottom)].iter().any(|(x, y)| (x - y).abs() > MOVED_BY)
}

/// The events of one recording.
pub struct Recorder {
    before: HashSet<String>,
    was_playing: bool,
    playing: bool,
    events: Vec<Event>,
    pub started: Instant,
    /// T62.F: the window of each program (largest, not minimized) at the first look, to see who was only moved.
    shapes: Option<HashMap<String, (Rect, bool)>>,
    /// T62.F: programs that were open before and were moved or resized (their program as `programs_of` names it).
    rearranged: Vec<String>,
    /// T62.F: titles of windows that could not be told apart, for the line "could not remember".
    skipped: Vec<String>,
    unknown_seen: HashSet<String>,
}

impl Recorder {
    /// `running`: the programs that have a window now; `playing`: whether music plays now.
    pub fn new(running: &[String], playing: bool, now: Instant) -> Recorder {
        Recorder {
            before: running.iter().map(|p| p.to_lowercase()).collect(),
            was_playing: playing,
            playing,
            events: Vec::new(),
            started: now,
            shapes: None,
            rearranged: Vec::new(),
            skipped: Vec::new(),
            unknown_seen: HashSet::new(),
        }
    }

    /// One look at the windows (T62.F): the new programs, the old ones that were moved, the windows that cannot be named.
    /// The first look is the starting point: what is there already is not news.
    pub fn look(&mut self, windows: &[DesktopWindow], playing: bool) {
        self.observe(&programs_of(windows), playing);
        let now = shapes_of(windows);
        let first = self.shapes.is_none();
        if let Some(start) = &self.shapes {
            // In a fixed order, so the layout is the same each time.
            let mut keys: Vec<&String> = now.keys().collect();
            keys.sort();
            for key in keys {
                let (rect, maximized, program) = &now[key];
                if let Some((r0, m0)) = start.get(key) {
                    if (moved(*rect, *r0) || maximized != m0) && !self.rearranged.iter().any(|p| file_of(p) == *key) {
                        self.rearranged.push(program.clone());
                    }
                }
            }
        } else {
            self.shapes = Some(now.iter().map(|(k, (r, m, _))| (k.clone(), (*r, *m))).collect());
        }
        for w in windows.iter().filter(|w| w.is_unknown_store_window() && !w.title.trim().is_empty() && !w.minimized) {
            if self.unknown_seen.insert(w.title.to_lowercase()) && !first {
                tracing::warn!("show me once: could not tell which program the window \"{}\" is (no AUMID, exe {:?})", w.title, w.exe);
                self.skipped.push(w.title.chars().take(MAX_NAME).collect());
            }
        }
    }

    /// One look at the PC.
    pub fn observe(&mut self, running: &[String], playing: bool) {
        for program in running {
            if self.before.insert(program.to_lowercase()) {
                self.events.push(Event::Launch(program.clone()));
            }
        }
        self.playing = playing;
    }

    pub fn note_action(&mut self, action_id: &str) {
        self.events.push(Event::Action(action_id.to_string()));
    }

    pub fn note_call(&mut self, call: ToolCall, summary: &str) {
        self.events.push(Event::Call(Box::new(call), summary.chars().take(60).collect()));
    }

    fn music_began(&self) -> bool {
        self.playing && !self.was_playing
    }

    pub fn count(&self) -> usize {
        self.events.len() + usize::from(self.music_began())
    }

    /// The programs that were started.
    pub fn launched(&self) -> Vec<&str> {
        self.events.iter().filter_map(|e| if let Event::Launch(p) = e { Some(p.as_str()) } else { None }).collect()
    }
}

/// The file of a program, lower case.
pub fn file_of(program: &str) -> String {
    program.rsplit(['\\', '/']).next().unwrap_or(program).to_lowercase()
}

/// The name of a program for the card: its file without `.exe`; for an app of Store the last word of its package name.
pub fn program_name(program: &str) -> String {
    if let Some(aumid) = aumid_of_target(program) {
        let package = aumid.split('!').next().unwrap_or(aumid);
        let package = package.rsplit_once('_').map_or(package, |(name, _hash)| name);
        return package.rsplit('.').next().unwrap_or(package).chars().take(MAX_NAME).collect();
    }
    let file = program.rsplit(['\\', '/']).next().unwrap_or(program);
    let stem = if file.to_lowercase().ends_with(".exe") { &file[..file.len() - 4] } else { file };
    stem.chars().take(MAX_NAME).collect()
}

/// The monitor at the origin of the desktop is the primary one.
fn primary(areas: &[Rect]) -> usize {
    areas.iter().position(|a| a.left <= 0 && a.right > 0 && a.top <= 0 && a.bottom > 0).unwrap_or(0)
}

/// The rectangle of a window in pixels: shares of the work area of its monitor; a monitor that is gone is the primary one.
pub fn to_pixels(monitor: u32, rect: [f64; 4], areas: &[Rect]) -> Option<Rect> {
    let area = areas.get(monitor as usize).or_else(|| areas.get(primary(areas)))?;
    let (w, h) = (f64::from(area.width()), f64::from(area.height()));
    let left = area.left + (rect[0] * w).round() as i32;
    let top = area.top + (rect[1] * h).round() as i32;
    Some(Rect { left, top, right: left + (rect[2] * w).round() as i32, bottom: top + (rect[3] * h).round() as i32 })
}

/// A window in shares of the work area it is on (0..1; width and height at least 0.1).
pub fn to_fractions(window: Rect, area: Rect) -> [f64; 4] {
    let (w, h) = (f64::from(area.width().max(1)), f64::from(area.height().max(1)));
    let round = |v: f64| (v * 10_000.0).round() / 10_000.0;
    [
        round((f64::from(window.left - area.left) / w).clamp(0.0, 1.0)),
        round((f64::from(window.top - area.top) / h).clamp(0.0, 1.0)),
        round((f64::from(window.width()) / w).clamp(MIN_SIDE, 1.0)),
        round((f64::from(window.height()) / h).clamp(MIN_SIDE, 1.0)),
    ]
}

/// The monitor of a window: the one that holds its centre, else the primary one.
fn monitor_under(window: Rect, areas: &[Rect]) -> usize {
    let (x, y) = (window.left + window.width() / 2, window.top + window.height() / 2);
    areas.iter().position(|a| x >= a.left && x < a.right && y >= a.top && y < a.bottom).unwrap_or_else(|| primary(areas))
}

/// The layout of the windows of `programs` as they are now: one window a program (its largest), minimized ones left out.
pub fn layout_of(programs: &[&str], windows: &[DesktopWindow], areas: &[Rect]) -> Vec<WindowSpec> {
    let areas = order_monitors(areas.to_vec());
    let mut out: Vec<WindowSpec> = Vec::new();
    for program in programs {
        let file = file_of(program);
        if out.iter().any(|s| spec_key(s) == file) {
            continue;
        }
        let size = |w: &&DesktopWindow| i64::from(w.rect.width()) * i64::from(w.rect.height());
        let Some(window) = windows.iter().filter(|w| !w.minimized && file_of(&w.program()) == file).max_by_key(size) else { continue };
        let monitor = monitor_under(window.rect, &areas);
        let Some(area) = areas.get(monitor) else { continue };
        let (exe, aumid) = match &window.aumid {
            Some(a) => (String::new(), Some(a.clone())),
            None => (window.exe.rsplit(['\\', '/']).next().unwrap_or(&window.exe).to_string(), None),
        };
        let state = if window.maximized { WindowState::Maximized } else { WindowState::Normal };
        out.push(WindowSpec { exe, aumid, monitor: monitor as u32, rect: to_fractions(window.rect, *area), state });
        if out.len() == MAX_WINDOWS {
            break;
        }
    }
    out
}

/// What a line of the card does when it is saved.
#[derive(Debug, Clone, PartialEq)]
pub enum What {
    Launch(String),
    Existing(String),
    New(Box<Action>),
    /// The windows, and the keys of the programs that have a line of their own that starts them: a window of one whose
    /// line was removed is not moved. A program that was only rearranged has no such line and stays.
    Layout(Vec<WindowSpec>, HashSet<String>),
    Music,
    /// T62.F: a window that could not be remembered; only a line of the card, nothing is saved for it.
    Skipped,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Planned {
    pub step: ShowStep,
    pub what: What,
}

fn step(kind: &str, label: impl Into<String>, icon: Option<&str>) -> ShowStep {
    ShowStep { kind: kind.to_string(), label: label.into(), icon: icon.map(str::to_string) }
}

fn play_pause(action: &Action) -> bool {
    matches!(action, Action::Media { op: MediaOp::PlayPause, .. })
}

/// The lines of the card: the programs, then what else was done, then the windows and the music. A program is started once:
/// an action of the user that starts it stands for it. `name_of`: the name of an installed program, else its file.
pub fn plan(recorder: &Recorder, actions: &ActionsFile, windows: &[DesktopWindow], areas: &[Rect], name_of: &dyn Fn(&str) -> Option<String>) -> Vec<Planned> {
    let mut started: HashSet<String> = HashSet::new();
    let mut launches: Vec<Planned> = Vec::new();
    let mut done: Vec<Planned> = Vec::new();
    // The programs the actions of the user start, for the layout.
    let mut programs: Vec<String> = Vec::new();

    for event in &recorder.events {
        match event {
            Event::Action(id) => {
                let Some(action) = actions.actions.get(id) else { continue };
                if let Action::Launch { program, name, aumid, .. } = action {
                    let program = launch_program(program, aumid);
                    if started.insert(file_of(&program)) {
                        launches.retain(|p| !matches!(&p.what, What::Launch(other) if file_of(other) == file_of(&program)));
                        launches.push(Planned { step: step("launch", name.clone(), None), what: What::Existing(id.clone()) });
                        programs.push(program);
                    }
                } else if !play_pause(action) && !matches!(action, Action::Sequence { .. } | Action::WindowsLayout { .. }) {
                    done.push(Planned { step: step("action", action.name(), None), what: What::Existing(id.clone()) });
                }
            }
            Event::Launch(program) => {
                if started.insert(file_of(program)) {
                    let name = name_of(program).unwrap_or_else(|| program_name(program));
                    launches.push(Planned { step: step("launch", name, None), what: What::Launch(program.clone()) });
                    programs.push(program.clone());
                }
            }
            Event::Call(call, summary) => {
                let Some(action) = crate::voice::savebutton::action_of(call, summary.clone()) else { continue };
                if !play_pause(&action) && !matches!(action, Action::Launch { .. }) {
                    done.push(Planned { step: step("action", summary.clone(), None), what: What::New(Box::new(action)) });
                }
            }
        }
    }

    // T62.F: a program that was open before and only rearranged gets its place in the layout, without a line that starts it.
    let launch_keys = started;
    for program in &recorder.rearranged {
        if !programs.iter().any(|p| file_of(p) == file_of(program)) {
            programs.push(program.clone());
        }
    }
    let refs: Vec<&str> = programs.iter().map(String::as_str).collect();
    let layout = layout_of(&refs, windows, areas);
    let music = recorder.music_began();

    // At most ten steps with the pause: the windows and the music stay, the last actions and programs give way.
    let extra = usize::from(!layout.is_empty()) + usize::from(music) + usize::from(!launches.is_empty());
    launches.truncate(MAX_STEPS.saturating_sub(extra).min(MAX_WINDOWS));
    done.truncate(MAX_STEPS.saturating_sub(extra + launches.len()));

    let mut out = launches;
    out.append(&mut done);
    if !layout.is_empty() {
        out.push(Planned { step: step("windows_layout", layout.len().to_string(), None), what: What::Layout(layout, launch_keys) });
    }
    if music {
        out.push(Planned { step: step("media_play", "", None), what: What::Music });
    }
    for title in &recorder.skipped {
        out.push(Planned { step: step("skipped", title.clone(), None), what: What::Skipped });
    }
    out
}

/// The lines the window sent back: a part of `planned`, in its order. Nothing can be added or changed.
pub fn kept(planned: &[Planned], steps: &[ShowStep]) -> Result<Vec<Planned>, String> {
    let mut rest = planned.iter();
    let mut out = Vec::new();
    for wanted in steps {
        let found = rest.find(|p| p.step == *wanted).ok_or("The steps do not match the recording")?;
        out.push(found.clone());
    }
    Ok(out)
}

/// The id of an equal action that exists, else of the new one.
fn keep(actions: &mut ActionsFile, action: Action, base: &str) -> String {
    let body = |a: &Action| {
        let mut v = serde_json::to_value(a).unwrap_or_default();
        if let Some(map) = v.as_object_mut() {
            map.remove("name");
        }
        v
    };
    let wanted = body(&action);
    if let Some((id, _)) = actions.actions.iter().find(|(_, a)| body(a) == wanted) {
        return id.clone();
    }
    let id = new_id(base, &actions.actions.keys().cloned().collect());
    actions.actions.insert(id.clone(), action);
    id
}

/// The new files: the actions of the lines, a `sequence` named `name` and its button on the first free cell of `page_id`
/// (a new page when that one is full). Nothing is written here. Returns the id of the sequence too.
pub fn build(name: &str, lines: &[Planned], actions: &ActionsFile, layout: &LayoutFile, page_id: Option<&str>) -> Result<(ActionsFile, LayoutFile, String), String> {
    let name: String = name.trim().chars().take(MAX_NAME).collect();
    if name.is_empty() {
        return Err("The button needs a name".to_string());
    }
    if lines.is_empty() {
        return Err(NOTHING.to_string());
    }
    let mut new_actions = actions.clone();
    // The files of the programs that are still started: a window of a removed one is not moved.
    let mut removed_keep: HashSet<String> = HashSet::new();
    for line in lines {
        match &line.what {
            What::Launch(program) => {
                removed_keep.insert(file_of(program));
            }
            What::Existing(id) => {
                if let Some(Action::Launch { program, aumid, .. }) = actions.actions.get(id) {
                    removed_keep.insert(file_of(&launch_program(program, aumid)));
                }
            }
            _ => {}
        }
    }

    let launches = lines.iter().take_while(|l| l.step.kind == "launch").count();
    let mut steps: Vec<SequenceStep> = Vec::new();
    for (n, line) in lines.iter().enumerate() {
        let action_id = match &line.what {
            What::Launch(program) => {
                // An app of Store is started by its AUMID (T62.F), any other program by its path.
                let aumid = aumid_of_target(program).map(str::to_string);
                if aumid.as_deref().is_some_and(|a| !valid_aumid(a)) {
                    return Err("An app of the recording has no valid AUMID".to_string());
                }
                let path = if aumid.is_some() { String::new() } else { program.clone() };
                let action = Action::Launch { name: line.step.label.clone(), toggle_var: None, program: path, args: None, cwd: None, hidden: None, aumid: aumid.clone() };
                // A program that has a button already keeps its action, whatever it is called.
                let same = new_actions.actions.iter().find(|(_, a)| {
                    matches!(a, Action::Launch { program: p, args, aumid: other, .. }
                        if args.as_ref().is_none_or(Vec::is_empty)
                            && match &aumid {
                                Some(mine) => other.as_deref().is_some_and(|o| o.eq_ignore_ascii_case(mine)),
                                None => other.is_none() && p.eq_ignore_ascii_case(program),
                            })
                });
                match same {
                    Some((id, _)) => id.clone(),
                    None => keep(&mut new_actions, action, "show-app"),
                }
            }
            What::Existing(id) => {
                if !new_actions.actions.contains_key(id) {
                    return Err("An action of the recording is gone".to_string());
                }
                id.clone()
            }
            What::New(action) => {
                let mut v = serde_json::to_value(action.as_ref()).map_err(|e| e.to_string())?;
                v["name"] = json!(format!("{name} {}", n + 1));
                let action: Action = serde_json::from_value(v).map_err(|e| e.to_string())?;
                keep(&mut new_actions, action, "show-step")
            }
            What::Skipped => continue,
            What::Layout(windows, started) => {
                let windows: Vec<WindowSpec> = windows.iter().filter(|w| !started.contains(&spec_key(w)) || removed_keep.contains(&spec_key(w))).cloned().collect();
                if windows.is_empty() {
                    continue;
                }
                keep(&mut new_actions, Action::WindowsLayout { name: format!("{name}: windows"), toggle_var: None, windows }, "show-windows")
            }
            What::Music => keep(&mut new_actions, Action::Media { name: format!("{name}: music"), toggle_var: None, op: MediaOp::PlayPause }, "show-music"),
        };
        steps.push(SequenceStep::Run { action_id });
        if launches > 0 && n + 1 == launches && lines.len() > launches {
            steps.push(SequenceStep::Wait { delay_ms: AFTER_LAUNCH_MS });
        }
    }
    if steps.is_empty() {
        return Err(NOTHING.to_string());
    }
    let id = new_id("show", &new_actions.actions.keys().cloned().collect());
    new_actions.actions.insert(id.clone(), Action::Sequence { name: name.clone(), toggle_var: None, steps });

    let mut new_layout = layout.clone();
    let (cols, rows) = (i32::from(layout.grid.cols), i32::from(layout.grid.rows));
    let current = page_id.and_then(|p| layout.pages.iter().position(|page| page.id == p && page.popup != Some(true))).unwrap_or(0);
    let spot = layout.pages.get(current).and_then(|page| free_cell(page, cols, rows)).map(|(x, y)| (current, x, y));
    let items: HashSet<String> = layout.pages.iter().flat_map(|p| p.items.iter().map(|i| i.rect().0.to_string())).collect();
    let (page, x, y) = match spot {
        Some(spot) => spot,
        None => {
            let pages: HashSet<String> = layout.pages.iter().map(|p| p.id.clone()).collect();
            let page: Page = serde_json::from_value(json!({ "id": new_id("p-show", &pages), "name": name.chars().take(20).collect::<String>(), "items": [] })).map_err(|e| e.to_string())?;
            new_layout.pages.push(page);
            (new_layout.pages.len() - 1, 0, 0)
        }
    };
    let button = json!({ "id": new_id("v-show", &items), "x": x, "y": y, "w": 1, "h": 1, "label": crate::voice::savebutton::label(&name), "icon": "lucide:zap", "actionId": id });
    let button: ButtonItem = serde_json::from_value(button).map_err(|e| format!("The button is invalid: {e}"))?;
    new_layout.pages[page].items.push(LayoutItem::Button(button));
    Ok((new_actions, new_layout, id))
}

/// Whether a window is one of a program a recording cares about: not Aisana itself, not the shell of Windows. An app of
/// Store counts by its AUMID, a program by its exe.
fn counts(w: &DesktopWindow, me: Option<&String>) -> bool {
    if let Some(aumid) = &w.aumid {
        let lower = aumid.to_ascii_lowercase();
        return !["microsoftwindows.client.", "microsoft.windows.shellexperiencehost", "microsoft.windows.startmenuexperiencehost", "microsoft.windows.search"].iter().any(|p| lower.starts_with(p));
    }
    let file = file_of(&w.exe);
    !file.is_empty()
        && Some(&file) != me
        && !matches!(file.as_str(), "explorer.exe" | "applicationframehost.exe" | "textinputhost.exe" | "shellexperiencehost.exe" | "searchhost.exe" | "startmenuexperiencehost.exe")
}

/// The programs that have a window now (an app of Store as `shell:AppsFolder\<AUMID>`), without Aisana itself and the shell
/// of Windows.
pub fn programs_of(windows: &[DesktopWindow]) -> Vec<String> {
    let me = std::env::current_exe().ok().map(|p| file_of(&p.to_string_lossy()));
    let mut seen: HashMap<String, ()> = HashMap::new();
    windows.iter().filter(|w| counts(w, me.as_ref()) && seen.insert(w.program().to_lowercase(), ()).is_none()).map(DesktopWindow::program).collect()
}

/// The largest window that is not minimized of each program: `key -> (rect, maximized, program)`.
fn shapes_of(windows: &[DesktopWindow]) -> HashMap<String, (Rect, bool, String)> {
    let me = std::env::current_exe().ok().map(|p| file_of(&p.to_string_lossy()));
    let mut out: HashMap<String, (Rect, bool, String)> = HashMap::new();
    for w in windows.iter().filter(|w| !w.minimized && counts(w, me.as_ref())) {
        let program = w.program();
        let area = |r: Rect| i64::from(r.width()) * i64::from(r.height());
        let entry = out.entry(file_of(&program)).or_insert((w.rect, w.maximized, program));
        if area(w.rect) > area(entry.0) {
            entry.0 = w.rect;
            entry.1 = w.maximized;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{default_actions, default_layout};
    use crate::validate::{validate_actions, validate_layout};

    fn rect(left: i32, top: i32, width: i32, height: i32) -> Rect {
        Rect { left, top, right: left + width, bottom: top + height }
    }

    /// A primary monitor with a task bar below and a second one to the right.
    fn areas() -> Vec<Rect> {
        vec![rect(0, 0, 1920, 1040), rect(1920, 0, 2560, 1440)]
    }

    fn window(exe: &str, r: Rect) -> DesktopWindow {
        DesktopWindow { handle: 0, exe: exe.to_string(), rect: r, maximized: false, minimized: false, title: String::new(), aumid: None }
    }

    const FRAME: &str = "C:\\Windows\\System32\\ApplicationFrameHost.exe";
    const CALC: &str = "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App";
    const NOTEPAD: &str = "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App";

    /// A window of an app of Microsoft Store: hosted by the shell, known by its AUMID.
    fn store_window(aumid: &str, title: &str, r: Rect) -> DesktopWindow {
        DesktopWindow { aumid: Some(aumid.to_string()), title: title.to_string(), ..window(FRAME, r) }
    }

    fn target(aumid: &str) -> String {
        format!("{}{aumid}", crate::installed::STORE_PREFIX)
    }

    const CODE: &str = "C:\\Apps\\Code.exe";
    const MUSIC: &str = "C:\\Apps\\Spotify.exe";

    fn recorded() -> (Recorder, Vec<DesktopWindow>) {
        let mut r = Recorder::new(&["C:\\Apps\\Old.exe".into()], false, Instant::now());
        r.observe(&["C:\\Apps\\Old.exe".into(), CODE.into()], false);
        r.observe(&["C:\\Apps\\Old.exe".into(), CODE.into(), MUSIC.into()], true);
        // Seen again: nothing new.
        r.observe(&[CODE.into(), MUSIC.into()], true);
        let windows = vec![window(CODE, rect(0, 0, 960, 1040)), window(MUSIC, rect(1920 + 1280, 0, 1280, 1440)), window(CODE, rect(10, 10, 200, 200))];
        (r, windows)
    }

    #[test]
    fn shares_of_a_work_area_become_pixels_on_two_monitors_and_a_missing_one_is_the_primary() {
        let a = areas();
        assert_eq!(to_pixels(0, [0.0, 0.0, 0.5, 1.0], &a), Some(rect(0, 0, 960, 1040)));
        assert_eq!(to_pixels(1, [0.5, 0.0, 0.5, 1.0], &a), Some(rect(3200, 0, 1280, 1440)));
        assert_eq!(to_pixels(7, [0.0, 0.5, 1.0, 0.5], &a), Some(rect(0, 520, 1920, 520)));
        assert_eq!(to_pixels(0, [0.0, 0.0, 1.0, 1.0], &[]), None);
        // And back, on both.
        assert_eq!(to_fractions(rect(3200, 0, 1280, 1440), a[1]), [0.5, 0.0, 0.5, 1.0]);
        assert_eq!(to_fractions(rect(-7, 0, 50, 2000), a[0]), [0.0, 0.0, 0.1, 1.0], "clamped to what an action may hold");
    }

    #[test]
    fn a_recording_becomes_a_chain_of_the_new_programs_their_windows_and_the_music() {
        let (r, windows) = recorded();
        let lines = plan(&r, &default_actions(), &windows, &areas(), &|_| None);
        let shown: Vec<(&str, &str)> = lines.iter().map(|l| (l.step.kind.as_str(), l.step.label.as_str())).collect();
        assert_eq!(shown, [("launch", "Code"), ("launch", "Spotify"), ("windows_layout", "2"), ("media_play", "")]);

        let layout = default_layout();
        let (a, l, id) = build("work", &lines, &default_actions(), &layout, Some(&layout.pages[0].id)).unwrap();
        assert!(validate_actions(&a).is_empty(), "{:?}", validate_actions(&a));
        assert!(validate_layout(&l, &a).is_empty(), "{:?}", validate_layout(&l, &a));
        let Action::Sequence { steps, name, .. } = &a.actions[&id] else { panic!("a sequence") };
        assert_eq!((name.as_str(), steps.len()), ("work", 5), "two programs, the pause, the windows, the music");
        assert!(matches!(steps[2], SequenceStep::Wait { delay_ms: 500 }));
        let windows = a.actions.values().find_map(|x| if let Action::WindowsLayout { windows, .. } = x { Some(windows.clone()) } else { None }).unwrap();
        assert_eq!((windows[0].exe.as_str(), windows[0].monitor, windows[0].rect), ("Code.exe", 0, [0.0, 0.0, 0.5, 1.0]), "the largest window of a program");
        assert_eq!((windows[1].monitor, windows[1].rect), (1, [0.5, 0.0, 0.5, 1.0]));
    }

    #[test]
    fn a_program_that_has_an_action_is_not_added_twice_and_removed_lines_take_their_windows_along() {
        let mut actions = default_actions();
        actions.actions.insert("my-code".into(), Action::Launch { name: "My editor".into(), toggle_var: None, program: CODE.into(), args: None, cwd: None, hidden: None, aumid: None });
        let (r, windows) = recorded();
        let lines = plan(&r, &actions, &windows, &areas(), &|_| None);
        let layout = default_layout();
        let (a, _, _) = build("work", &lines, &actions, &layout, None).unwrap();
        let launches = a.actions.values().filter(|x| matches!(x, Action::Launch { program, .. } if program == CODE)).count();
        assert_eq!(launches, 1, "the existing action is used");

        // Without Spotify its window is not moved; a second save adds no action again.
        let without: Vec<ShowStep> = lines.iter().map(|l| l.step.clone()).filter(|s| s.label != "Spotify").collect();
        let (b, _, _) = build("work", &kept(&lines, &without).unwrap(), &actions, &layout, None).unwrap();
        let windows = b.actions.values().find_map(|x| if let Action::WindowsLayout { windows, .. } = x { Some(windows.clone()) } else { None }).unwrap();
        assert_eq!(windows.len(), 1);

        let mut changed = lines[0].step.clone();
        changed.label = "format c:".into();
        assert!(kept(&lines, &[changed]).is_err(), "a line cannot be changed");
        assert!(kept(&lines, &[lines[1].step.clone(), lines[0].step.clone()]).is_err(), "nor moved");
    }

    #[test]
    fn a_full_page_gets_a_new_one_and_a_long_recording_stays_within_ten_steps() {
        let mut r = Recorder::new(&[], false, Instant::now());
        let many: Vec<String> = (0..14).map(|n| format!("C:\\Apps\\p{n}.exe")).collect();
        r.observe(&many, true);
        let windows: Vec<DesktopWindow> = many.iter().map(|p| window(p, rect(0, 0, 800, 600))).collect();
        let lines = plan(&r, &default_actions(), &windows, &areas(), &|_| None);
        let mut layout = default_layout();
        layout.pages.truncate(1);
        let (cols, rows) = (i32::from(layout.grid.cols), i32::from(layout.grid.rows));
        let page = layout.pages[0].id.clone();
        layout.pages[0].items.clear();
        for y in 0..rows {
            for x in 0..cols {
                let b = json!({ "id": format!("b{x}-{y}"), "x": x, "y": y, "w": 1, "h": 1, "label": "x", "icon": "lucide:zap" });
                layout.pages[0].items.push(LayoutItem::Button(serde_json::from_value(b).unwrap()));
            }
        }
        let (a, l, id) = build("big", &lines, &default_actions(), &layout, Some(&page)).unwrap();
        let Action::Sequence { steps, .. } = &a.actions[&id] else { panic!() };
        assert!(steps.len() <= 10, "{}", steps.len());
        assert_eq!(l.pages.len(), 2, "the button went to a new page");
        assert!(validate_actions(&a).is_empty(), "{:?}", validate_actions(&a));
    }

    #[test]
    fn a_windows_layout_is_checked_before_it_is_saved() {
        let good = WindowSpec { exe: "Code.exe".into(), aumid: None, monitor: 0, rect: [0.0, 0.0, 0.5, 1.0], state: WindowState::Normal };
        let check = |windows: Vec<WindowSpec>| {
            let mut a = default_actions();
            a.actions.insert("w".into(), Action::WindowsLayout { name: "w".into(), toggle_var: None, windows });
            validate_actions(&a).iter().map(|i| i.path.clone()).collect::<Vec<_>>()
        };
        assert!(check(vec![good.clone()]).is_empty());
        assert_eq!(check(Vec::new()), ["/actions/w/windows"]);
        assert_eq!(check(vec![good.clone(); 9]), ["/actions/w/windows"]);
        for (bad, at) in [
            (WindowSpec { exe: "C:\\x\\Code.exe".into(), ..good.clone() }, "exe"),
            (WindowSpec { exe: String::new(), ..good.clone() }, "exe"),
            (WindowSpec { exe: "a".repeat(261), ..good.clone() }, "exe"),
            (WindowSpec { monitor: 8, ..good.clone() }, "monitor"),
            (WindowSpec { rect: [0.0, 0.0, 0.05, 1.0], ..good.clone() }, "rect"),
            (WindowSpec { rect: [1.2, 0.0, 0.5, 1.0], ..good.clone() }, "rect"),
            (WindowSpec { rect: [0.0, f64::NAN, 0.5, 1.0], ..good.clone() }, "rect"),
        ] {
            assert_eq!(check(vec![bad]), [format!("/actions/w/windows/0/{at}")]);
        }
    }

    /// T62.F: the same rules as DATA_MODEL.md 21: an AUMID is 1..260 characters of `A-Za-z0-9._!-`.
    #[test]
    fn an_aumid_is_checked_in_a_launch_and_in_a_window() {
        for good in [CALC, "A", &"a".repeat(260)] {
            assert!(valid_aumid(good), "{good}");
        }
        for bad in ["", &"a".repeat(261), "Calc App!x", "a\\b", "a:b", "a/b", "a&calc", "a\"b", "a%b", "{a}"] {
            assert!(!valid_aumid(bad), "{bad}");
        }
        let launch = |program: &str, aumid: Option<&str>| {
            let mut a = default_actions();
            a.actions.insert("l".into(), Action::Launch { name: "l".into(), toggle_var: None, program: program.into(), args: None, cwd: None, hidden: None, aumid: aumid.map(str::to_string) });
            validate_actions(&a).iter().map(|i| i.path.clone()).collect::<Vec<_>>()
        };
        assert!(launch("", Some(CALC)).is_empty());
        assert!(launch("C:\\a.exe", None).is_empty());
        assert_eq!(launch("", None), ["/actions/l/program"], "one of the two is needed");
        assert_eq!(launch("C:\\a.exe", Some(CALC)), ["/actions/l/program"], "and not both");
        assert_eq!(launch("", Some("a b")), ["/actions/l/aumid"]);

        let window = |exe: &str, aumid: Option<&str>| {
            let spec = WindowSpec { exe: exe.into(), aumid: aumid.map(str::to_string), monitor: 0, rect: [0.0, 0.0, 0.5, 1.0], state: WindowState::Normal };
            let mut a = default_actions();
            a.actions.insert("w".into(), Action::WindowsLayout { name: "w".into(), toggle_var: None, windows: vec![spec] });
            validate_actions(&a).iter().map(|i| i.path.clone()).collect::<Vec<_>>()
        };
        assert!(window("", Some(NOTEPAD)).is_empty());
        assert_eq!(window("", None), ["/actions/w/windows/0/exe"]);
        assert_eq!(window("Code.exe", Some(NOTEPAD)), ["/actions/w/windows/0/exe"]);
        assert_eq!(window("", Some("x y")), ["/actions/w/windows/0/aumid"]);
    }

    /// T62.F: a Store app is started by `explorer.exe shell:AppsFolder\<AUMID>`, as a command, and a made-up AUMID is not.
    #[test]
    fn a_store_app_is_started_by_its_aumid_through_explorer() {
        let (program, args) = aumid_command(CALC);
        assert_eq!(program, crate::installed::explorer());
        assert_eq!(args, [format!("shell:AppsFolder\\{CALC}")]);
        assert_eq!(aumid_of_target(&target(CALC)), Some(CALC));
        assert_eq!(aumid_of_target(r"C:\Windows\calc.exe"), None);
        assert_eq!(program_name(&target(CALC)), "WindowsCalculator");
    }

    /// T62.F: the windows of Notepad and Calculator (of Store, hosted by the shell) and of a plain program become
    /// three `launch` steps and a layout; the Store ones by AUMID, not by `ApplicationFrameHost.exe`.
    #[test]
    fn store_apps_are_recorded_by_aumid_next_to_a_plain_program() {
        let at = |x| rect(x, 0, 600, 800);
        let mut windows = vec![window(CODE, at(1200))];
        let mut r = Recorder::new(&programs_of(&windows), false, Instant::now());
        r.look(&windows, false);
        windows.push(store_window(NOTEPAD, "Untitled - Notepad", at(0)));
        windows.push(store_window(CALC, "Calculator", at(600)));
        r.look(&windows, false);

        let lines = plan(&r, &default_actions(), &windows, &areas(), &|p| (p == target(CALC)).then(|| "Calculator".to_string()));
        let shown: Vec<(&str, &str)> = lines.iter().map(|l| (l.step.kind.as_str(), l.step.label.as_str())).collect();
        assert_eq!(shown, [("launch", "WindowsNotepad"), ("launch", "Calculator"), ("windows_layout", "2")], "the exe that was open before is not a step; its place was not changed");
        let layout = default_layout();
        let (a, _, id) = build("work", &lines, &default_actions(), &layout, None).unwrap();
        assert!(validate_actions(&a).is_empty(), "{:?}", validate_actions(&a));
        let launched: Vec<Option<String>> = a.actions.values().filter_map(|x| if let Action::Launch { aumid: Some(aumid), program, .. } = x { assert!(program.is_empty()); Some(Some(aumid.clone())) } else { None }).collect();
        assert!(launched.contains(&Some(NOTEPAD.to_string())) && launched.contains(&Some(CALC.to_string())), "{launched:?}");
        let windows = a.actions.values().find_map(|x| if let Action::WindowsLayout { windows, .. } = x { Some(windows.clone()) } else { None }).unwrap();
        assert_eq!(windows.iter().map(|w| (w.exe.as_str(), w.aumid.as_deref())).collect::<Vec<_>>(), [("", Some(NOTEPAD)), ("", Some(CALC))]);
        assert_eq!(windows[1].rect, [600.0 / 1920.0, 0.0, 600.0 / 1920.0, 800.0 / 1040.0].map(|v: f64| (v * 10_000.0).round() / 10_000.0));
        let Action::Sequence { steps, .. } = &a.actions[&id] else { panic!("a sequence") };
        assert_eq!(steps.len(), 4, "two apps, the pause, the windows");
        // Saved twice, the apps are not added twice.
        let (b, _, _) = build("again", &lines, &a, &layout, None).unwrap();
        assert_eq!(b.actions.values().filter(|x| matches!(x, Action::Launch { aumid: Some(_), .. })).count(), 2);
    }

    /// T62.F: a window of a Store app is found by its AUMID, never by the file of the host.
    #[test]
    fn a_window_is_found_by_aumid() {
        let notepad = store_window(NOTEPAD, "Notepad", rect(0, 0, 10, 10));
        let calc = store_window(CALC, "Calculator", rect(0, 0, 10, 10));
        let by_aumid = |a: &str| WindowSpec { exe: String::new(), aumid: Some(a.to_string()), monitor: 0, rect: [0.0, 0.0, 0.5, 1.0], state: WindowState::Normal };
        let by_exe = |e: &str| WindowSpec { exe: e.to_string(), aumid: None, monitor: 0, rect: [0.0, 0.0, 0.5, 1.0], state: WindowState::Normal };
        assert!(notepad.matches(&by_aumid(NOTEPAD)) && notepad.matches(&by_aumid(&NOTEPAD.to_lowercase())));
        assert!(!notepad.matches(&by_aumid(CALC)) && !calc.matches(&by_aumid(NOTEPAD)));
        assert!(!notepad.matches(&by_exe("Code.exe")));
        assert!(window(CODE, rect(0, 0, 1, 1)).matches(&by_exe("code.exe")));
        assert!(!window(CODE, rect(0, 0, 1, 1)).matches(&by_aumid(NOTEPAD)));
        assert!(!window("", rect(0, 0, 1, 1)).matches(&by_exe("")), "a window with no exe is nobody's");
        // And in the layout of a recording: the window of the right AUMID gives its place.
        let windows = [notepad, store_window(CALC, "Calculator", rect(1920 + 100, 50, 640, 480))];
        let layout = layout_of(&[target(CALC).as_str()], &windows, &areas());
        assert_eq!(layout.len(), 1);
        assert_eq!((layout[0].aumid.as_deref(), layout[0].monitor), (Some(CALC), 1));
    }

    /// T62.F: a program that was open before and only moved is in the layout, without a step that starts it.
    #[test]
    fn a_program_that_was_open_and_moved_gets_into_the_layout() {
        let before = [window(CODE, rect(0, 0, 960, 1040)), window(MUSIC, rect(0, 0, 500, 500)), store_window(CALC, "Calculator", rect(100, 100, 400, 500))];
        let mut r = Recorder::new(&programs_of(&before), false, Instant::now());
        r.look(&before, false);
        let after = [window(CODE, rect(960, 0, 960, 1040)), window(MUSIC, rect(2, 3, 500, 500)), store_window(CALC, "Calculator", rect(1200, 100, 400, 500))];
        r.look(&after, false);
        let lines = plan(&r, &default_actions(), &after, &areas(), &|_| None);
        let shown: Vec<(&str, &str)> = lines.iter().map(|l| (l.step.kind.as_str(), l.step.label.as_str())).collect();
        assert_eq!(shown, [("windows_layout", "2")], "Spotify moved by 3 pixels only");
        let layout = default_layout();
        let (a, _, id) = build("work", &lines, &default_actions(), &layout, None).unwrap();
        let windows = a.actions.values().find_map(|x| if let Action::WindowsLayout { windows, .. } = x { Some(windows.clone()) } else { None }).unwrap();
        assert_eq!(windows.iter().map(|w| spec_key(w)).collect::<Vec<_>>(), ["code.exe", CALC.to_lowercase().as_str()]);
        let Action::Sequence { steps, .. } = &a.actions[&id] else { panic!("a sequence") };
        assert_eq!(steps.len(), 1);
    }

    /// T62.F: a window that cannot be told apart is a line "could not remember" in the card, not a silent gap.
    #[test]
    fn a_window_that_cannot_be_named_is_a_line_of_the_card() {
        let mut r = Recorder::new(&[], false, Instant::now());
        // Open before the recording: not news.
        let mut windows = vec![DesktopWindow { title: "Old settings".into(), ..window(FRAME, rect(0, 0, 10, 10)) }];
        r.look(&windows, false);
        windows.push(window(CODE, rect(0, 0, 960, 1040)));
        windows.push(DesktopWindow { title: "Mystery app".into(), ..window(FRAME, rect(0, 0, 10, 10)) });
        windows.push(DesktopWindow { title: "Locked".into(), ..window("", rect(0, 0, 10, 10)) });
        r.look(&windows, false);
        r.look(&windows, false);
        let lines = plan(&r, &default_actions(), &windows, &areas(), &|_| None);
        let shown: Vec<(&str, &str)> = lines.iter().map(|l| (l.step.kind.as_str(), l.step.label.as_str())).collect();
        assert_eq!(shown, [("launch", "Code"), ("windows_layout", "1"), ("skipped", "Mystery app"), ("skipped", "Locked")]);
        let layout = default_layout();
        let (a, _, id) = build("work", &lines, &default_actions(), &layout, None).unwrap();
        assert!(validate_actions(&a).is_empty());
        let Action::Sequence { steps, .. } = &a.actions[&id] else { panic!("a sequence") };
        assert_eq!(steps.len(), 3, "the line that was not remembered adds no step");
        // Only such lines: nothing to save.
        let only = [lines[2].clone()];
        assert_eq!(build("work", &only, &default_actions(), &layout, None).unwrap_err(), NOTHING);
        // The card sends its lines back as they were.
        assert!(kept(&lines, &lines.iter().map(|l| l.step.clone()).collect::<Vec<_>>()).is_ok());
    }

    const TABLES: [(&str, &str); 11] = [("en", include_str!("../../../shared/voice/en.json")), ("ru", include_str!("../../../shared/voice/ru.json")), ("kk", include_str!("../../../shared/voice/kk.json")), ("zh", include_str!("../../../shared/voice/zh.json")), ("hi", include_str!("../../../shared/voice/hi.json")), ("es", include_str!("../../../shared/voice/es.json")), ("ar", include_str!("../../../shared/voice/ar.json")), ("fr", include_str!("../../../shared/voice/fr.json")), ("pt", include_str!("../../../shared/voice/pt.json")), ("de", include_str!("../../../shared/voice/de.json")), ("ja", include_str!("../../../shared/voice/ja.json"))];

    /// The phrases heard only while it records, in every language.
    #[test]
    fn every_language_names_the_button_and_cancels_the_recording() {
        for (lang, json) in TABLES {
            let table = crate::voice::matcher::Table::parse(json).unwrap();
            let file: serde_json::Value = serde_json::from_str(json).unwrap();
            for template in file["show_save"].as_array().unwrap() {
                let said = format!("{}!", template.as_str().unwrap().replace("{name}", "Work 2"));
                assert_eq!(table.show_save_name(&said).as_deref(), Some("Work 2"), "{lang}: {said}");
            }
            for phrase in file["show_cancel"].as_array().unwrap() {
                assert!(table.is_show_cancel(phrase.as_str().unwrap()), "{lang}: {phrase}");
            }
            assert_eq!(table.show_save_name("Work 2"), None, "{lang}");
        }
    }

    /// D-55: the recording never listens to keys or the mouse.
    #[test]
    fn the_recording_code_has_no_keyboard_or_mouse_hook_and_no_raw_input() {
        let banned = [concat!("SetWindows", "HookEx"), concat!("RegisterRaw", "InputDevices"), concat!("GetRaw", "Input"), concat!("GetAsync", "KeyState"), concat!("WH_", "KEYBOARD"), concat!("WH_", "MOUSE"), concat!("winkeys", "::")];
        let agent = include_str!("agent.rs");
        let part = agent.split("// ---- show me once ----").nth(1).expect("the recording part of the agent is marked");
        let winops = include_str!("voice/winops.rs");
        let windows = winops.split("// ---- desktop windows ----").nth(1).and_then(|s| s.split("// ---- end of desktop windows ----").next()).expect("the window part of winops is marked");
        for source in [include_str!("show.rs"), part, windows] {
            for word in banned {
                assert!(!source.contains(word), "{word} in the recording code");
            }
        }
    }
}
