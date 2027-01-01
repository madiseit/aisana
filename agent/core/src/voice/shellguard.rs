//! T73.6 (PROTOCOL.md 11, "Enter and starting programs"): neither an agent nor the local model may get a command line
//! through the screen. What Windows is asked for that is here; the rules are used by the screen helper and the agent tools.

use std::path::{Path, PathBuf};

use super::openitem;
use super::screenrun::ScreenRun;
use super::screentask::{blocked, Focused, Planned};

/// Why a step is not done: it would give a command line.
pub const PROTECTED_WINDOW: &str = "This window is protected, nothing is read";
pub const NO_COMMAND_LINE: &str = "That would start a command, so it is not done";
/// T73.7: the words for an address bar name no folder, or more than one. The names follow.
pub const NO_SUCH_FOLDER: &str = "No folder called ";
pub const WHICH_FOLDER: &str = "Several folders are called so: ";
/// Why nothing is typed.
pub const NO_FIELD: &str = "No text field has the focus";

/// Window classes of a console, whatever program runs in it (python, ssh, wsl).
const CONSOLES: &[&str] = &["ConsoleWindowClass", "CASCADIA_HOSTING_WINDOW_CLASS", "mintty", "VirtualConsoleClass"];
/// Editors with a terminal of their own inside.
const EDITORS: &[&str] = &["code.exe", "code - insiders.exe", "vscodium.exe", "cursor.exe", "windsurf.exe", "antigravity.exe", "devenv.exe", "idea64.exe", "pycharm64.exe", "webstorm64.exe", "rider64.exe", "clion64.exe", "goland64.exe", "phpstorm64.exe", "studio64.exe"];
pub(super) const BROWSERS: &[&str] = &["chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "browser.exe"];
const MESSENGERS: &[&str] = &["telegram.exe", "whatsapp.exe", "whatsapp.root.exe", "discord.exe", "slack.exe", "signal.exe", "ms-teams.exe", "teams.exe", "viber.exe", "skype.exe", "weixin.exe", "wechat.exe"];
const MESSENGER_TITLES: &[&str] = &["whatsapp", "telegram", "discord", "slack", "messenger", "instagram", "microsoft teams", "signal", "viber"];

/// The first words of a button or a menu item of an editor that runs the code (T73.7).
const RUNS: &[&str] = &["run", "debug", "start debugging", "start without", "restart debugging", "запуск", "запустить", "отладка", "отладить", "начать отладку", "перезапустить отладку"];
/// What File Explorer opens without a question: a folder, or a file of one of these kinds. Everything else is asked
/// about, so a kind nobody thought of is not started by itself.
const PLAIN: &[&str] = &[
    "txt", "log", "md", "rtf", "csv", "json", "xml", "pdf", "doc", "docx", "odt", "xls", "xlsx", "ods", "ppt", "pptx", "odp", "htm", "html",
    "jpg", "jpeg", "png", "gif", "bmp", "webp", "tif", "tiff", "heic", "svg", "ico", "psd",
    "mp3", "wav", "flac", "m4a", "ogg", "aac", "wma", "mp4", "mkv", "avi", "mov", "wmv", "webm", "srt", "zip", "7z", "rar", "epub",
];
/// In a browser a press on a file of the downloads starts it; names of these kinds are asked about.
const DOWNLOADED_PROGRAMS: &[&str] = &[".exe", ".bat", ".cmd", ".ps1", ".vbs", ".msi", ".lnk", ".reg", ".scr", ".com", ".hta", ".jar"];
/// The first word of a button or a menu item that opens what is selected.
const OPENS: &[&str] = &["открыть", "open", "запуск", "запустить", "run", "ашу", "іске"];
/// A button or a menu item of File Explorer that opens a command line.
const TERMINALS: &[&str] = &["terminal", "терминал", "powershell", "command window", "command prompt", "окно команд", "командн", "git bash", "bash here"];
/// Names of places File Explorer goes to by a word.
const PLACES: &[&str] = &[
    "shell:downloads", "shell:personal", "shell:desktop", "shell:my pictures", "shell:my video", "shell:my music",
    "downloads", "загрузки", "documents", "документы", "desktop", "рабочий стол", "pictures", "изображения", "music", "музыка",
    "videos", "видео", "this pc", "этот компьютер", "recycle bin", "корзина",
];

fn has(list: &[&str], name: &str) -> bool {
    list.iter().any(|x| x.eq_ignore_ascii_case(name))
}

/// Whether what an address bar says is a folder that exists on a disk of this PC, or a place by its name.
pub fn is_place(text: &str) -> bool {
    let text = text.trim();
    if PLACES.contains(&text.to_lowercase().as_str()) {
        return true;
    }
    // Only a full path with a drive: a word alone would be looked for among the programs, a server is not touched.
    let bytes = text.as_bytes();
    bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && &bytes[1..3] == b":\\" && Path::new(text).is_dir()
}

fn words_of(f: &Focused) -> String {
    f.name.to_lowercase()
}

/// The field of a name that is being given (a new folder, a rename).
fn names_an_item(f: &Focused) -> bool {
    // The box of Windows 11 (seen live); the classic one is told by the id of its column.
    f.class == "UIRenameTextElement" || f.name.contains("System.ItemNameDisplay")
}

fn searches(f: &Focused) -> bool {
    let name = words_of(f);
    ["search", "поиск", "іздеу"].iter().any(|w| name.contains(w))
}

/// Whether the focus is in a field that goes to what is written in it: the address bar of File Explorer or of a file
/// dialog. In a folder window every field that is not a name or a search counts as one.
fn address_bar(process: &str, class: &str, f: &Focused) -> bool {
    if !f.editable || !(process == "explorer.exe" || class == "#32770") || names_an_item(f) {
        return false;
    }
    let name = words_of(f);
    ["address", "адрес", "мекенжай"].iter().any(|w| name.contains(w)) || process == "explorer.exe" && class == "CabinetWClass" && !searches(f)
}

/// The field of a terminal inside an editor or a web page.
fn terminal_field(process: &str, f: &Focused) -> bool {
    if f.class.to_lowercase().contains("xterm") {
        return true;
    }
    // "Terminal 1, powershell", "Terminal input"; not the editor of a file "terminal.rs".
    let label = f.label.to_lowercase();
    has(EDITORS, process) && ["terminal", "терминал"].iter().any(|w| label.strip_prefix(w).is_some_and(|rest| !rest.starts_with(['.', '_', '-']) && !rest.starts_with(char::is_alphabetic)))
}

fn plain_to_open(path: &Path) -> bool {
    !path.as_os_str().is_empty() && (path.is_dir() || path.extension().and_then(|e| e.to_str()).is_some_and(|e| has(PLAIN, e)))
}

pub(super) fn is_editor(process: &str) -> bool {
    has(EDITORS, process)
}

/// How a new line of a dictated text is typed (T73.7): it must never send or run anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewLine {
    Enter,
    ShiftEnter,
    Space,
}

pub(super) fn new_line_for(process: &str, class: &str, title: &str, field: &Focused) -> NewLine {
    let title = title.to_lowercase();
    let label = field.label.to_lowercase();
    if has(CONSOLES, class) || terminal_field(process, field) {
        NewLine::Space
    } else if has(BROWSERS, process) || has(MESSENGERS, process) || MESSENGER_TITLES.iter().any(|t| title.contains(t)) || is_editor(process) && ["chat", "чат"].iter().any(|w| label.contains(w)) {
        NewLine::ShiftEnter
    } else {
        NewLine::Enter
    }
}

/// The same for the window in front.
#[cfg(windows)]
pub fn new_line() -> NewLine {
    let process = crate::collectors::focus::foreground_app().unwrap_or_default().to_lowercase();
    new_line_for(&process, &window_class(), &super::screenkeys::title(), &super::screenkeys::focused())
}

pub(super) fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(|| "?".into(), |n| n.to_string_lossy().into_owned())
}

/// The items of the folders on the screen that are shown under this name (File Explorer may hide the extension).
fn named(view: &ShellView, name: &str) -> Vec<PathBuf> {
    let wanted = name.trim().to_lowercase();
    let same = |path: &Path| file_name(path).to_lowercase() == wanted || path.file_stem().is_some_and(|s| s.to_string_lossy().to_lowercase() == wanted);
    let mut out: Vec<PathBuf> = view.selected.iter().filter(|p| same(p)).cloned().collect();
    for folder in &view.folders {
        out.extend(std::fs::read_dir(folder).into_iter().flatten().filter_map(Result::ok).take(5_000).map(|e| e.path()).filter(|p| same(p)));
    }
    out
}

impl ScreenRun {
    /// Whether nothing at all is touched in the window in front: a protected program, a console, the Run dialog.
    pub(super) fn shielded(&self, process: &str, title: &str) -> Option<String> {
        let list = self.blocked_apps();
        if let Some(what) = blocked(process, title, &list) {
            return Some(what);
        }
        if super::screentask::listed(&self.screen.app_id(), &list) {
            return Some(process.to_string());
        }
        (self.screen.has_run_box() || has(CONSOLES, &self.screen.window_class())).then(|| process.to_string())
    }

    /// Whether the window in front is a chat, as far as can be told: a messenger, or a window with a Send button.
    pub(super) fn messenger(&self) -> bool {
        let title = self.screen.title().to_lowercase();
        has(MESSENGERS, &self.screen.process()) || MESSENGER_TITLES.iter().any(|t| title.contains(t))
    }

    pub(super) fn chat_like(&self) -> bool {
        self.messenger()
            || self.screen.send_buttons().is_some_and(|s| !s.elements.is_empty())
    }

    /// T73.10: the one admission to reading the window: tree, numbers, hints, a recording. The window is checked right before
    /// the reading and again before its result is given out.
    pub(super) fn guarded_read<T>(&self, read: impl FnOnce() -> T) -> Result<T, &'static str> {
        let window = self.admitted()?;
        let value = read();
        self.still_admitted(window)?;
        Ok(value)
    }

    /// T80.7: the same admission for a reading inside a step of a task, on a thread of its own: "stop" does not wait
    /// for a window that is slow to read.
    pub(super) async fn guarded_read_aside<T: Send + 'static>(&self, read: impl FnOnce() -> T + Send + 'static) -> Result<T, &'static str> {
        let window = self.admitted()?;
        let value = tokio::task::spawn_blocking(read).await.map_err(|_| "The window was not read")?;
        self.still_admitted(window)?;
        Ok(value)
    }

    /// The window in front and what it shows, when it may be read.
    fn admitted(&self) -> Result<(u64, Vec<u64>), &'static str> {
        let window = self.screen.foreground();
        // T73.15: a window that shows its content in another one: both must be the same after the reading.
        let content = self.screen.content(window);
        if self.shielded(&self.screen.process(), &self.screen.title()).is_some() {
            return Err(PROTECTED_WINDOW);
        }
        Ok((window, content))
    }

    fn still_admitted(&self, (window, content): (u64, Vec<u64>)) -> Result<(), &'static str> {
        if self.shielded(&self.screen.process(), &self.screen.title()).is_some() {
            return Err(PROTECTED_WINDOW);
        }
        if self.screen.foreground() != window || self.screen.content(window) != content {
            return Err("The window changed, nothing was read");
        }
        Ok(())
    }

    /// Why a step is not done at all: it would give a command line.
    pub(super) fn refusal(&self, planned: &Planned) -> Option<&'static str> {
        let (process, class) = (self.screen.process(), self.screen.window_class());
        if self.screen.has_run_box() || has(CONSOLES, &class) {
            return Some(NO_COMMAND_LINE);
        }
        let focused = self.screen.focused();
        let bad = match planned {
            // A new line is typed as the Enter key.
            Planned::Type { text } => terminal_field(&process, &focused) || text.contains(['\n', '\r']) && address_bar(&process, &class, &focused),
            Planned::Key { key } => terminal_field(&process, &focused) || key == "enter" && address_bar(&process, &class, &focused) && !focused.value.as_deref().is_some_and(is_place),
            Planned::Click { step, .. } if process == "explorer.exe" => {
                let name = step.name.to_lowercase();
                // A suggestion under the address bar goes where Enter would.
                matches!(step.role.as_str(), "button" | "menuitem" | "splitbutton") && TERMINALS.iter().any(|w| name.contains(w))
                    || step.role == "listitem" && address_bar(&process, &class, &focused) && !is_place(&step.name)
            }
            Planned::ClickAt { .. } => process == "explorer.exe" && address_bar(&process, &class, &focused),
            _ => false,
        };
        if bad {
            return Some(NO_COMMAND_LINE);
        }
        // T73.13: a shortcut in a folder is judged by what it leads to, with or without a "yes".
        let opens = matches!(planned, Planned::Key { .. } | Planned::Click { .. }) && process == "explorer.exe" && self.opens(planned).is_some();
        // T73.15: what is recognised as a launch and leads to no known file is refused too. T73.18: the ban looks at the
        // very list the question and the permit keep.
        let banned = |paths: Vec<PathBuf>| paths.is_empty() || paths.iter().any(|p| self.forbidden_target(p));
        (opens && banned(self.paths_of(planned))).then_some(super::screentask::PROTECTED_PROGRAM)
    }

    /// T73.13: the one check of the final target of a path that is to be opened: a shortcut is followed to its end; a
    /// program that is protected, listed by the owner or cannot be told is not opened.
    pub(super) fn forbidden_target(&self, path: &Path) -> bool {
        crate::installed::forbidden(&path.to_string_lossy(), &self.blocked_apps())
    }

    /// T73.7: what goes into an address bar instead of these words: the full path of the folder they name. `None`: it is
    /// no address bar, or the words are a place already.
    pub(super) fn address_words(&self, text: &str) -> Result<Option<String>, String> {
        let (process, class) = (self.screen.process(), self.screen.window_class());
        if !address_bar(&process, &class, &self.screen.focused()) || is_place(text) {
            return Ok(None);
        }
        let here = self.screen.shell_view(self.screen.foreground()).and_then(|v| v.folders.first().cloned());
        let wanted = openitem::Wanted { folder: true, name: text.trim().to_string() };
        // T75.8: only a name that matches in full is typed as a path.
        let (found, sure) = openitem::resolve_sure(&wanted, here.as_deref(), &self.screen.known_folders());
        match found.as_slice() {
            [path] if sure => Ok(Some(path.to_string_lossy().into_owned())),
            _ if !sure || found.is_empty() => Err(format!("{NO_SUCH_FOLDER}{}", wanted.name)),
            many => Err(format!("{WHICH_FOLDER}{}", many.iter().take(4).map(|p| file_name(p)).collect::<Vec<_>>().join(", "))),
        }
    }

    /// T73.7: what an editor would run by this step: asked about like a program.
    fn runs_code(&self, planned: &Planned) -> Option<String> {
        match planned {
            Planned::Key { key } if ["f5", "ctrl+f5", "shift+f10"].contains(&key.as_str()) => Some(key.to_uppercase()),
            Planned::Key { key } if key == "enter" => {
                let f = self.screen.focused();
                let label = f.name.to_lowercase();
                let value = f.value.as_deref().unwrap_or_default().trim().to_string();
                let palette = value.starts_with('>') || ["command", "palette", "палитр", "команд"].iter().any(|w| label.contains(w));
                palette.then(|| if value.is_empty() { f.label.clone() } else { value })
            }
            Planned::Click { step, .. } if matches!(step.role.as_str(), "button" | "menuitem" | "splitbutton" | "link" | "hyperlink") => {
                let name = step.name.to_lowercase();
                RUNS.iter().any(|w| name.strip_prefix(w).is_some_and(|rest| !rest.starts_with(char::is_alphanumeric))).then(|| step.name.clone())
            }
            _ => None,
        }
    }

    /// The full name of what an Enter or a press would start and that must be asked about first; `None`: nothing that
    /// runs. What cannot be told is asked about too.
    pub(super) fn opens(&self, planned: &Planned) -> Option<String> {
        // T73.7: a file the task opens by its path.
        if let Planned::OpenItem { path } = planned {
            return (!plain_to_open(path)).then(|| file_name(path));
        }
        let process = self.screen.process();
        if is_editor(&process) {
            return self.runs_code(planned);
        }
        if has(BROWSERS, &process) {
            let Planned::Click { step, .. } = planned else { return None };
            let name = step.name.to_lowercase();
            return DOWNLOADED_PROGRAMS.iter().any(|x| name.ends_with(x)).then(|| step.name.clone());
        }
        if process != "explorer.exe" {
            return None;
        }
        match planned {
            Planned::Key { key } if key == "enter" => {
                let f = self.screen.focused();
                // A field (the address bar is judged by `refusal`), a folder of the tree, a button (judged by its name).
                if f.editable || matches!(f.role.as_str(), "treeitem" | "button" | "splitbutton" | "menuitem" | "tab" | "checkbox" | "radiobutton") {
                    return None;
                }
                self.opens_selected(&f)
            }
            Planned::Click { step, .. } => {
                let first = step.name.to_lowercase().split(|c: char| !c.is_alphanumeric()).find(|w| !w.is_empty()).unwrap_or_default().to_string();
                match step.role.as_str() {
                    "menuitem" | "button" | "splitbutton" if OPENS.contains(&first.as_str()) => self.opens_selected(&self.screen.focused()),
                    "menuitem" | "button" | "splitbutton" | "treeitem" | "tab" | "checkbox" | "radiobutton" | "edit" | "combobox" => None,
                    role => {
                        let found = self.screen.shell_view(self.screen.foreground()).map(|v| named(&v, &step.name)).unwrap_or_default();
                        match found.iter().find(|p| !plain_to_open(p)) {
                            Some(p) => Some(file_name(p)),
                            None => (found.is_empty() && role == "listitem").then(|| step.name.clone()),
                        }
                    }
                }
            }
            _ => None,
        }
    }

    /// Whether a file this step would open has no identifier of its own.
    pub(super) fn unidentified(&self, planned: &Planned) -> bool {
        self.paths_of(planned).iter().any(|p| file_id(p).is_none())
    }

    /// The files a step would open: the one list for the ban, the question and the permit (T73.18). Empty: it cannot be
    /// told, and what is recognised as a launch is then refused.
    fn paths_of(&self, planned: &Planned) -> Vec<PathBuf> {
        if let Planned::OpenItem { path } = planned {
            return vec![path.clone()];
        }
        let view = self.screen.shell_view(self.screen.foreground()).unwrap_or_default();
        match planned {
            // An item is pressed by its name: that file, and what is selected with it.
            Planned::Click { step, .. } if !matches!(step.role.as_str(), "menuitem" | "button" | "splitbutton") => {
                let mut found = named(&view, &step.name);
                if !found.is_empty() {
                    found.extend(view.selected.iter().cloned());
                }
                found
            }
            _ if !view.selected.is_empty() => view.selected,
            // The desktop tells no selection: the focused icon says it.
            _ => {
                let focused = self.screen.focused();
                if focused.role == "listitem" { named(&view, &focused.label) } else { Vec::new() }
            }
        }
    }

    /// T73.18: the files a step would open and what tells each apart now; nothing for a step that opens no file.
    pub(super) fn files_of(&self, planned: &Planned) -> super::permit::Files {
        if !matches!(planned, Planned::OpenItem { .. }) && (!matches!(planned, Planned::Key { .. } | Planned::Click { .. }) || self.screen.process() != "explorer.exe") {
            return Vec::new();
        }
        self.paths_of(planned).into_iter().map(|p| { let was = identity_of(&p); (p, was) }).collect()
    }

    /// T73.10: what a step would open, told apart from another file of the same name: full path, size, time of change and
    /// (T73.13) the volume and the id of the file.
    pub(super) fn identity(&self, planned: &Planned) -> String {
        self.paths_of(planned).iter().map(|p| identity_of(p)).collect()
    }

    /// The same for what is selected.
    fn opens_selected(&self, focused: &Focused) -> Option<String> {
        let view = self.screen.shell_view(self.screen.foreground()).unwrap_or_default();
        let mut paths = view.selected.clone();
        // The desktop tells no selection: the focused icon says it.
        if paths.is_empty() && focused.role == "listitem" {
            paths = named(&view, &focused.label);
        }
        match paths.iter().find(|p| !plain_to_open(p)) {
            Some(p) if p.file_name().is_some() => Some(file_name(p)),
            Some(_) => Some(if focused.label.is_empty() { "?".into() } else { focused.label.clone() }),
            None => paths.is_empty().then(|| if focused.label.is_empty() { "?".into() } else { focused.label.clone() }),
        }
    }
}

/// What tells a file from another one put at the same path.
pub(super) fn identity_of(path: &Path) -> String {
    let about = std::fs::metadata(path).ok().map(|m| (m.len(), m.modified().ok()));
    let id = file_id(path).map(|id| format!("{id:?}")).unwrap_or_default();
    format!("{}|{about:?}|{};", path.display(), super::screentask::told_apart(&id))
}

/// The volume and the number of a file on it: another file put at the same path has another.
#[cfg(windows)]
pub(super) fn file_id(path: &Path) -> Option<(u32, u64)> {
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::{GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION};
    const BACKUP_SEMANTICS: u32 = 0x0200_0000; // a folder can be opened too
    let file = std::fs::OpenOptions::new().access_mode(0).custom_flags(BACKUP_SEMANTICS).open(path).ok()?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the handle lives for the call and the struct is our own.
    unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut info) }.ok()?;
    Some((info.dwVolumeSerialNumber, u64::from(info.nFileIndexHigh) << 32 | u64::from(info.nFileIndexLow)))
}

#[cfg(not(windows))]
pub(super) fn file_id(_: &Path) -> Option<(u32, u64)> {
    None
}

/// What a File Explorer window (or the desktop) shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShellView {
    /// The folders whose items are on the screen (the desktop has two).
    pub folders: Vec<PathBuf>,
    pub selected: Vec<PathBuf>,
}

#[cfg(windows)]
pub fn window_class() -> String {
    use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow};
    let mut buf = [0u16; 128];
    // SAFETY: a plain query with a buffer of our own.
    let n = unsafe { GetClassNameW(GetForegroundWindow(), &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

/// The "Run" dialog of Windows, in any language and of any program that shows it: its box has a fixed id.
#[cfg(windows)]
pub fn has_run_box() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{GetDlgItem, GetForegroundWindow};
    const RUN_BOX: i32 = 0x300A;
    // SAFETY: a plain query.
    window_class() == "#32770" && unsafe { GetDlgItem(Some(GetForegroundWindow()), RUN_BOX) }.is_ok_and(|w| !w.is_invalid())
}

#[cfg(windows)]
pub fn shell_view(handle: u64) -> Option<ShellView> {
    let class = window_class();
    if class == "Progman" || class == "WorkerW" {
        use super::quick::{folder_path, Folder};
        let mut folders: Vec<PathBuf> = folder_path(Folder::Desktop).map(PathBuf::from).into_iter().collect();
        folders.extend(std::env::var_os("PUBLIC").map(|p| PathBuf::from(p).join("Desktop")));
        // The desktop tells nothing of its selection: the focused icon says it.
        return Some(ShellView { folders, selected: Vec::new() });
    }
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(explorer_view(handle));
    });
    rx.recv_timeout(std::time::Duration::from_secs(2)).ok().flatten()
}

/// The folder and the selection of the visible tab of the File Explorer window `handle`.
#[cfg(windows)]
fn explorer_view(handle: u64) -> Option<ShellView> {
    use windows::core::Interface;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IServiceProvider, CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED};
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Shell::{IFolderView2, IPersistFolder2, IShellBrowser, IShellWindows, SHGetPathFromIDListW, SID_STopLevelBrowser, ShellWindows, SIGDN_FILESYSPATH};
    use windows::Win32::UI::WindowsAndMessaging::{GetAncestor, IsWindowVisible, GA_ROOT};

    // SAFETY: COM on a thread of its own; every COM object is dropped inside `find` before `CoUninitialize`, and what the
    // shell allocates is freed after its last use.
    unsafe {
        let initialised = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let find = || -> Option<ShellView> {
            let windows: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER).ok()?;
            for i in 0..windows.Count().ok()? {
                let view = (|| {
                    let services: IServiceProvider = windows.Item(&VARIANT::from(i)).ok()?.cast().ok()?;
                    let browser: IShellBrowser = services.QueryService(&SID_STopLevelBrowser).ok()?;
                    // Each tab has a window of its own; only that of the active one is visible.
                    let tab = browser.GetWindow().ok()?;
                    if GetAncestor(tab, GA_ROOT) != HWND(handle as usize as *mut core::ffi::c_void) || !IsWindowVisible(tab).as_bool() {
                        return None;
                    }
                    let view: IFolderView2 = browser.QueryActiveShellView().ok()?.cast().ok()?;
                    let mut out = ShellView::default();
                    if let Ok(list) = view.GetFolder::<IPersistFolder2>().and_then(|f| f.GetCurFolder()) {
                        let mut path = [0u16; 260];
                        if SHGetPathFromIDListW(list, &mut path).as_bool() {
                            out.folders.push(PathBuf::from(String::from_utf16_lossy(&path[..path.iter().position(|c| *c == 0).unwrap_or(0)])));
                        }
                        CoTaskMemFree(Some(list.cast()));
                    }
                    // Nothing selected is an error here.
                    if let Ok(items) = view.GetSelection(false) {
                        for n in 0..items.GetCount().unwrap_or(0).min(100) {
                            // An item that is no file of the disk stays as an empty path: it cannot be told what it opens.
                            let path = items.GetItemAt(n).and_then(|item| item.GetDisplayName(SIGDN_FILESYSPATH)).ok();
                            out.selected.push(path.map_or_else(PathBuf::new, |p| {
                                let text = p.to_string().unwrap_or_default();
                                CoTaskMemFree(Some(p.0.cast()));
                                PathBuf::from(text)
                            }));
                        }
                    }
                    Some(out)
                })();
                if view.is_some() {
                    return view;
                }
            }
            None
        };
        let out = find();
        if initialised {
            CoUninitialize();
        }
        out
    }
}

#[cfg(not(windows))]
pub fn window_class() -> String {
    String::new()
}

#[cfg(not(windows))]
pub fn has_run_box() -> bool {
    false
}

#[cfg(not(windows))]
pub fn shell_view(_: u64) -> Option<ShellView> {
    None
}
