//! Installed programs for the "Choose installed app" picker (M12, DATA_MODEL.md 8.3) and for the voice: Start menu
//! shortcuts to `.exe` files, and (T38.F) the apps of Microsoft Store, which Explorer starts by their id.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

/// Longest list the window gets.
pub const MAX_APPS: usize = 500;

/// The start of the argument that names an app of Microsoft Store: `shell:AppsFolder\<family>!<app>`.
pub const STORE_PREFIX: &str = r"shell:AppsFolder\";

/// Explorer of this PC: what starts a Store app.
pub fn explorer() -> String {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
    format!(r"{root}\explorer.exe")
}

/// The package family (`<name>_<publisher>`) of a Store target (`STORE_PREFIX` + id); `None` for a path of a program.
pub fn store_family(target: &str) -> Option<&str> {
    target.strip_prefix(STORE_PREFIX)?.split_once('!').map(|(family, _)| family)
}

/// One entry per name, for the voice (a name is all it can say): of two shortcuts the one without arguments, which can
/// be started by its path alone. The order stays.
pub fn one_per_name(apps: &[InstalledApp]) -> Vec<&InstalledApp> {
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut out: Vec<&InstalledApp> = Vec::new();
    for app in apps {
        match at.get(&app.name.to_lowercase()) {
            None => {
                at.insert(app.name.to_lowercase(), out.len());
                out.push(app);
            }
            Some(&i) if app.args.is_empty() && !out[i].args.is_empty() => out[i] = app,
            Some(_) => {}
        }
    }
    out
}

/// Adds the Store apps, given as (name, application id), to the programs of the Start menu: only packaged apps (their id
/// is `family!app`), and none whose name a shortcut already has.
pub fn add_store_apps(mut apps: Vec<InstalledApp>, store: Vec<(String, String)>) -> Vec<InstalledApp> {
    let mut known: HashSet<String> = apps.iter().map(|a| a.name.to_lowercase()).collect();
    for (name, id) in store {
        let packaged = id.split_once('!').is_some_and(|(family, app)| family.contains('_') && !family.contains(['\\', '/']) && !app.is_empty());
        if packaged && !name.trim().is_empty() && known.insert(name.to_lowercase()) {
            apps.push(InstalledApp { name, program: explorer(), args: vec![format!("{STORE_PREFIX}{id}")], cwd: None, icon: None });
        }
    }
    sort_by_name(&mut apps);
    apps.truncate(MAX_APPS);
    apps
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledApp {
    /// Shortcut name without `.lnk`.
    pub name: String,
    /// Full path of the `.exe`.
    pub program: String,
    pub args: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    /// 32 px PNG data URL for the list; may be absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

impl InstalledApp {
    /// What the voice knows the program by: its path, or for a Store app the target with its id.
    pub fn voice_target(&self) -> &str {
        self.args.first().filter(|a| a.starts_with(STORE_PREFIX)).unwrap_or(&self.program)
    }
}

/// A shortcut as found on disk, before filtering.
#[derive(Debug, Clone)]
pub struct Found {
    pub app: InstalledApp,
    /// From the user's Start menu (`%APPDATA%`) rather than the shared one (`%ProgramData%`).
    pub per_user: bool,
}

/// Uninstall shortcuts are not programs to launch: by shortcut name (`uninstall`, `удал`) or target (`unins*.exe`).
pub fn is_uninstaller(name: &str, target: &str) -> bool {
    let name = name.to_lowercase();
    if name.contains("uninstall") || name.contains("удал") {
        return true;
    }
    let file = target.rsplit(['\\', '/']).next().unwrap_or(target).to_lowercase();
    file.starts_with("unins")
}

/// One entry per (target path in lower case, arguments); between a shared and a per-user shortcut the per-user one stays.
pub fn dedupe(found: Vec<Found>) -> Vec<InstalledApp> {
    let mut by_key: HashMap<(String, Vec<String>), Found> = HashMap::new();
    let mut order: Vec<(String, Vec<String>)> = Vec::new();
    for f in found {
        let key = (f.app.program.to_lowercase(), f.app.args.clone());
        match by_key.get(&key) {
            None => {
                order.push(key.clone());
                by_key.insert(key, f);
            }
            Some(existing) if f.per_user && !existing.per_user => {
                by_key.insert(key, f);
            }
            Some(_) => {}
        }
    }
    let mut apps: Vec<InstalledApp> = order.into_iter().filter_map(|k| by_key.remove(&k)).map(|f| f.app).collect();
    sort_by_name(&mut apps);
    apps
}

/// Alphabetical, ignoring case.
pub fn sort_by_name(apps: &mut [InstalledApp]) {
    apps.sort_by_cached_key(|a| (a.name.to_lowercase(), a.program.to_lowercase()));
}

/// Start menu programs and Store apps; slow (seconds): call it off the UI thread. Other platforms: empty.
pub fn list_installed_apps() -> Vec<InstalledApp> {
    #[cfg(windows)]
    {
        crate::sta::run(|| add_store_apps(win::scan(), win::store_apps())).unwrap_or_default()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// File name without the extension: the name of a program that has no better one.
pub fn stem_of(path: &str) -> String {
    let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
    match file.rfind('.') {
        Some(i) if i > 0 => file[..i].to_string(),
        _ => file.to_string(),
    }
}

/// T73.10: the file name of the exe behind a target of the list: the path of a program, or for a Store app the
/// executable its package names for that app. `None`: it cannot be told.
pub fn exe_of(target: &str) -> Option<String> {
    match final_target(target) {
        Target::Program(exe) | Target::Store { exe, .. } => Some(exe),
        Target::Other | Target::Unknown => None,
    }
}

/// T73.13: where opening a path or a target of the list really ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// The file name of the exe that runs.
    Program(String),
    /// T73.15: an app of Store: its exe and its own name (`STORE_PREFIX` + id); "Do not touch" may hold either.
    Store { exe: String, app: String },
    /// A folder or a file that is no program.
    Other,
    /// A shortcut or a package that does not say what it runs.
    Unknown,
}

/// A shortcut to a shortcut is followed this many times.
const HOPS: u8 = 4;

pub fn final_target(target: &str) -> Target {
    follow(target, HOPS)
}

fn follow(target: &str, hops: u8) -> Target {
    let name_of = |p: &str| p.rsplit(['\\', '/']).next().unwrap_or_default().to_string();
    let prefixed = target.len() >= STORE_PREFIX.len() && target.is_char_boundary(STORE_PREFIX.len()) && target[..STORE_PREFIX.len()].eq_ignore_ascii_case(STORE_PREFIX);
    let path = if prefixed {
        match store_executable(&target[STORE_PREFIX.len()..]) {
            Some(exe) => exe,
            None => return Target::Unknown,
        }
    } else if target.to_ascii_lowercase().ends_with(".lnk") {
        return match link_of(target) {
            // A shortcut to an app of Store goes through Explorer and names it in the arguments.
            Some((_, args)) if args.trim().trim_matches('"').starts_with(STORE_PREFIX) && hops > 0 => follow(args.trim().trim_matches('"'), hops - 1),
            Some((to, _)) if !to.is_empty() && hops > 0 => follow(&to, hops - 1),
            _ => Target::Unknown,
        };
    } else {
        if std::path::Path::new(target).is_dir() {
            return Target::Other;
        }
        // A link of the file system is followed; what cannot be resolved (an alias of Store) keeps its own name.
        std::fs::canonicalize(target).ok().map_or_else(|| target.to_string(), |p| p.to_string_lossy().into_owned())
    };
    let file = name_of(&path);
    let lower = file.to_ascii_lowercase();
    let program = [".exe", ".com", ".scr"].iter().any(|x| lower.ends_with(x));
    match (program, prefixed) {
        (true, true) => Target::Store { exe: file, app: target.to_string() },
        (true, false) => Target::Program(file),
        (false, _) => Target::Other,
    }
}

/// Whether this must not be opened by the helper: its final target is protected, listed by the owner or cannot be told.
pub fn forbidden(target: &str, blocked: &[String]) -> bool {
    use crate::voice::screentask::is_protected;
    let listed = |name: &str| blocked.iter().any(|b| b.eq_ignore_ascii_case(name));
    match final_target(target) {
        Target::Program(exe) => is_protected(&exe) || listed(&exe) || listed(target),
        Target::Store { exe, app } => is_protected(&exe) || listed(&exe) || listed(&app) || listed(target),
        Target::Other => false,
        Target::Unknown => true,
    }
}

/// Creates a shortcut file (tests).
#[cfg(all(test, windows))]
pub fn write_test_lnk(lnk: &std::path::Path, target: &str, args: &str) {
    let (lnk, target, args) = (lnk.to_string_lossy().into_owned(), target.to_string(), args.to_string());
    crate::sta::run(move || win::write_lnk(&lnk, &target, &args)).unwrap().unwrap();
}

#[cfg(windows)]
fn link_of(path: &str) -> Option<(String, String)> {
    let path = path.to_string();
    crate::sta::run(move || win::link_of(&path)).ok().flatten()
}

#[cfg(not(windows))]
fn link_of(_: &str) -> Option<(String, String)> {
    None
}

/// T73.13: the name Windows shows for an app of Store (`shell:AppsFolder\<AUMID>`).
#[cfg(windows)]
pub fn store_name(target: &str) -> Option<String> {
    let target = target.to_string();
    crate::sta::run(move || win::shell_name(&target)).ok().flatten()
}

#[cfg(not(windows))]
pub fn store_name(_: &str) -> Option<String> {
    None
}

/// The package is found by the family name of its AUMID, not by the shell item: for a second app of a package and for a
/// package with an outside folder the shell names no folder, or the outside one, which holds no manifest.
#[cfg(windows)]
fn store_executable(id: &str) -> Option<String> {
    let (family, app) = id.split_once('!')?;
    one_exe(package_folders(family).iter().filter_map(|folder| {
        let manifest = std::fs::read_to_string(std::path::Path::new(folder).join("AppxManifest.xml")).ok()?;
        manifest_executable(&manifest, app)
    }))
}

#[cfg(not(windows))]
fn store_executable(_: &str) -> Option<String> {
    None
}

/// The install folders of the packages of a family that this user has.
#[cfg(windows)]
fn package_folders(family: &str) -> Vec<String> {
    use windows::core::{HSTRING, PWSTR};
    use windows::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS};
    use windows::Win32::Storage::Packaging::Appx::{GetPackagePathByFullName, GetPackagesByPackageFamily};

    let family = HSTRING::from(family);
    let (mut count, mut length) = (0u32, 0u32);
    // SAFETY: the first call only asks for the sizes; the buffers of the second have them and outlive the reading of the names.
    unsafe {
        if GetPackagesByPackageFamily(&family, &mut count, None, &mut length, None) != ERROR_INSUFFICIENT_BUFFER {
            return Vec::new();
        }
        let mut names = vec![PWSTR::null(); count as usize];
        let mut buffer = vec![0u16; length as usize];
        if GetPackagesByPackageFamily(&family, &mut count, Some(names.as_mut_ptr()), &mut length, Some(PWSTR(buffer.as_mut_ptr()))) != ERROR_SUCCESS {
            return Vec::new();
        }
        names
            .into_iter()
            .take(count as usize)
            .filter_map(|name| {
                let mut size = 0u32;
                if GetPackagePathByFullName(name, &mut size, None) != ERROR_INSUFFICIENT_BUFFER {
                    return None;
                }
                let mut path = vec![0u16; size as usize];
                (GetPackagePathByFullName(name, &mut size, Some(PWSTR(path.as_mut_ptr()))) == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&path[..(size as usize).saturating_sub(1)]))
            })
            .collect()
    }
}

/// The one executable the manifests name. `None` when there is none, or when they name different files.
#[cfg_attr(not(windows), allow(dead_code))]
fn one_exe(mut named: impl Iterator<Item = String>) -> Option<String> {
    let file = |path: &str| path.rsplit(['\\', '/']).next().unwrap_or_default().to_ascii_lowercase();
    let first = named.next()?;
    named.all(|other| file(&other) == file(&first)).then_some(first)
}
/// `Executable` of the `Application` with this id in the manifest of a package.
#[cfg_attr(not(windows), allow(dead_code))]
fn manifest_executable(manifest: &str, app: &str) -> Option<String> {
    let attribute = |tag: &str, name: &str| {
        let at = tag.find(&format!(" {name}=\""))? + name.len() + 3;
        Some(tag[at..].split('"').next()?.to_string())
    };
    manifest.split("<Application").skip(1).filter(|t| t.starts_with(char::is_whitespace)).map(|t| format!(" {}", t.split('>').next().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" "))).find(|t| attribute(t, "Id").as_deref() == Some(app)).and_then(|t| attribute(&t, "Executable"))
}

/// What the picker would show for one file dropped or chosen by the user (PROTOCOL.md 9, `describe_program`):
/// `.exe` -> the file's `FileDescription` (else its name without `.exe`); `.lnk` -> the shortcut's target, arguments and
/// working folder. Only reads the file; nothing is started.
pub fn describe_program(path: &str) -> Result<InstalledApp, String> {
    let lower = path.to_lowercase();
    let is_exe = lower.ends_with(".exe");
    let is_lnk = lower.ends_with(".lnk");
    if !is_exe && !is_lnk {
        return Err("Only .exe programs and .lnk shortcuts are supported".to_string());
    }
    if !std::path::Path::new(path).is_file() {
        return Err("The file does not exist".to_string());
    }
    #[cfg(windows)]
    {
        let path = path.to_string();
        crate::sta::run(move || if is_lnk { win::describe_lnk(&path) } else { win::describe_exe(&path) })?
    }
    #[cfg(not(windows))]
    {
        Err("Reading programs is only supported on Windows".to_string())
    }
}
#[cfg(windows)]
mod win {
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};

    use windows::core::{Interface, HSTRING, PCWSTR};
    use windows::Win32::Foundation::{HLOCAL, MAX_PATH};
    use windows::Win32::Foundation::LocalFree;
    use windows::Win32::Storage::FileSystem::WIN32_FIND_DATAW;
    use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ};
    use windows::Win32::UI::Shell::{CommandLineToArgvW, IShellLinkW, ShellLink};

    use super::{dedupe, is_uninstaller, Found, InstalledApp, MAX_APPS};

    const START_MENU: &str = r"Microsoft\Windows\Start Menu\Programs";

    fn roots() -> Vec<(PathBuf, bool)> {
        let mut roots = Vec::new();
        if let Some(p) = std::env::var_os("ProgramData") {
            roots.push((Path::new(&p).join(START_MENU), false));
        }
        if let Some(p) = std::env::var_os("APPDATA") {
            roots.push((Path::new(&p).join(START_MENU), true));
        }
        roots
    }

    fn collect_lnk(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if depth < 8 {
                    collect_lnk(&path, out, depth + 1);
                }
            } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
                out.push(path);
            }
        }
    }

    fn wide_to_string(buf: &[u16]) -> String {
        let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..end])
    }

    /// Splits a command line by the Windows rules (`CommandLineToArgvW`).
    fn split_args(args: &str) -> Vec<String> {
        if args.trim().is_empty() {
            return Vec::new();
        }
        // The API treats the first token as the program name, so a dummy one goes in front.
        let line = HSTRING::from(format!("x {args}"));
        let mut count = 0i32;
        // SAFETY: the returned block is read within `count` entries and freed once.
        unsafe {
            let argv = CommandLineToArgvW(PCWSTR(line.as_ptr()), &mut count);
            if argv.is_null() {
                return Vec::new();
            }
            let out = (1..count.max(1) as usize).filter_map(|i| (*argv.add(i)).to_string().ok()).collect();
            let _ = LocalFree(Some(HLOCAL(argv as *mut _)));
            out
        }
    }

    /// (target, arguments, working folder) of a shortcut.
    fn read_link(link: &IShellLinkW, file: &Path) -> Option<(String, String, String)> {
        // SAFETY: COM calls on the apartment thread with buffers that outlive them.
        unsafe {
            let persist: IPersistFile = link.cast().ok()?;
            persist.Load(&HSTRING::from(file.as_os_str()), STGM_READ).ok()?;
            let mut target = [0u16; MAX_PATH as usize];
            let mut find = WIN32_FIND_DATAW::default();
            link.GetPath(&mut target, &mut find, 0).ok()?;
            let mut args = [0u16; 2048];
            link.GetArguments(&mut args).ok()?;
            let mut cwd = [0u16; MAX_PATH as usize];
            link.GetWorkingDirectory(&mut cwd).ok()?;
            Some((wide_to_string(&target), wide_to_string(&args), wide_to_string(&cwd)))
        }
    }

    /// (target, arguments) of a shortcut file; a target that is no path of a file is empty.
    pub fn link_of(path: &str) -> Option<(String, String)> {
        // SAFETY: standard in-process COM activation on the apartment thread.
        let link: IShellLinkW = unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }.ok()?;
        read_link(&link, Path::new(path)).map(|(target, args, _)| (target, args))
    }

    /// The display name of an item of the shell, by its parsing name.
    pub fn shell_name(parsing: &str) -> Option<String> {
        use windows::Win32::System::Com::{CoTaskMemFree, IBindCtx};
        use windows::Win32::UI::Shell::{IShellItem, SHCreateItemFromParsingName, SIGDN_NORMALDISPLAY};
        // SAFETY: the item is made and read on this apartment thread; its string is freed after it is copied.
        unsafe {
            let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(parsing), None::<&IBindCtx>).ok()?;
            let text = item.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?;
            let out = text.to_string().ok();
            CoTaskMemFree(Some(text.0 as *const _));
            out.filter(|n| !n.trim().is_empty())
        }
    }

    /// `FileDescription` from the version resource of an `.exe`, if it has one.
    fn file_description(path: &str) -> Option<String> {
        use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
        let file = HSTRING::from(path);
        // SAFETY: the buffer is sized by the API itself and outlives the queries; returned pointers point into it.
        unsafe {
            let size = GetFileVersionInfoSizeW(PCWSTR(file.as_ptr()), None);
            if size == 0 {
                return None;
            }
            let mut block = vec![0u8; size as usize];
            GetFileVersionInfoW(PCWSTR(file.as_ptr()), None, size, block.as_mut_ptr().cast()).ok()?;
            let mut ptr: *mut std::ffi::c_void = std::ptr::null_mut();
            let mut len = 0u32;
            // The first (language, code page) pair of the file; English and neutral as fallbacks.
            let mut langs: Vec<String> = Vec::new();
            if VerQueryValueW(block.as_ptr().cast(), &HSTRING::from(r"\VarFileInfo\Translation"), &mut ptr, &mut len).as_bool() && len >= 4 {
                let pair = std::slice::from_raw_parts(ptr as *const u16, 2);
                langs.push(format!("{:04x}{:04x}", pair[0], pair[1]));
            }
            langs.push("040904b0".to_string());
            langs.push("040904e4".to_string());
            langs.push("000004b0".to_string());
            for lang in langs {
                let key = HSTRING::from(format!(r"\StringFileInfo\{lang}\FileDescription"));
                if VerQueryValueW(block.as_ptr().cast(), &key, &mut ptr, &mut len).as_bool() && len > 1 {
                    let text = std::slice::from_raw_parts(ptr as *const u16, len as usize);
                    let text = wide_to_string(text).trim().to_string();
                    if !text.is_empty() {
                        return Some(text);
                    }
                }
            }
            None
        }
    }

    pub fn describe_exe(path: &str) -> Result<InstalledApp, String> {
        let name = file_description(path).unwrap_or_else(|| super::stem_of(path));
        Ok(InstalledApp { name, program: path.to_string(), args: Vec::new(), cwd: None, icon: crate::icons::win::list_icon_data_url(path) })
    }

    pub fn describe_lnk(path: &str) -> Result<InstalledApp, String> {
        // SAFETY: standard in-process COM activation on the apartment thread.
        let link: IShellLinkW = unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }.map_err(|e| format!("Cannot read the shortcut: {e}"))?;
        let file = Path::new(path);
        let (target, args, cwd) = read_link(&link, file).ok_or_else(|| "Cannot read the shortcut".to_string())?;
        if !target.to_lowercase().ends_with(".exe") || !Path::new(&target).is_file() {
            return Err("The shortcut does not point to a program (.exe)".to_string());
        }
        let name = super::stem_of(path);
        let cwd = (!cwd.is_empty()).then_some(cwd);
        let icon = crate::icons::win::list_icon_data_url(&target);
        Ok(InstalledApp { name, program: target, args: split_args(&args), cwd, icon })
    }

    /// Creates a shortcut file (tests).
    #[cfg(test)]
    pub fn write_lnk(lnk: &str, target: &str, args: &str) -> Result<(), String> {
        let link: IShellLinkW = unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }.map_err(|e| e.to_string())?;
        unsafe {
            link.SetPath(&HSTRING::from(target)).map_err(|e| e.to_string())?;
            link.SetArguments(&HSTRING::from(args)).map_err(|e| e.to_string())?;
            let persist: IPersistFile = link.cast().map_err(|e| e.to_string())?;
            persist.Save(&HSTRING::from(lnk), true).map_err(|e| e.to_string())
        }
    }
    /// (display name, application id) of everything in the "Apps" folder of the shell.
    pub fn store_apps() -> Vec<(String, String)> {
        use windows::Win32::System::Com::{CoTaskMemFree, IBindCtx};
        use windows::Win32::UI::Shell::{BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, SHGetKnownFolderItem, KF_FLAG_DEFAULT, SIGDN, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING};

        fn name_of(item: &IShellItem, kind: SIGDN) -> Option<String> {
            // SAFETY: the returned string is read once and freed with the allocator that made it.
            unsafe {
                let text = item.GetDisplayName(kind).ok()?;
                let out = text.to_string().ok();
                CoTaskMemFree(Some(text.0 as *const _));
                out
            }
        }
        // SAFETY: shell calls on the apartment thread; every interface is released when dropped.
        let items: windows::core::Result<IEnumShellItems> = unsafe {
            SHGetKnownFolderItem::<IShellItem>(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None).and_then(|folder| folder.BindToHandler(None::<&IBindCtx>, &BHID_EnumItems))
        };
        let items = match items {
            Ok(items) => items,
            Err(e) => {
                tracing::warn!("cannot list Store apps: {e}");
                return Vec::new();
            }
        };
        let mut out = Vec::new();
        while out.len() < 2 * MAX_APPS {
            let mut next = [None];
            let mut got = 0u32;
            // SAFETY: room for one item; `got` says whether it was filled.
            if unsafe { items.Next(&mut next, Some(&mut got)) }.is_err() || got == 0 {
                break;
            }
            let Some(item) = next[0].take() else { break };
            if let (Some(name), Some(id)) = (name_of(&item, SIGDN_NORMALDISPLAY), name_of(&item, SIGDN_PARENTRELATIVEPARSING)) {
                out.push((name, id));
            }
        }
        out
    }

    pub fn scan() -> Vec<InstalledApp> {
        // SAFETY: standard in-process COM activation on the apartment thread.
        let link: IShellLinkW = match unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) } {
            Ok(link) => link,
            Err(e) => {
                tracing::warn!("cannot read shortcuts: {e}");
                return Vec::new();
            }
        };
        let mut found = Vec::new();
        for (root, per_user) in roots() {
            let mut files = Vec::new();
            collect_lnk(&root, &mut files, 0);
            for file in files {
                let Some(name) = file.file_stem().map(|s| s.to_string_lossy().into_owned()) else { continue };
                let Some((target, args, cwd)) = read_link(&link, &file) else { continue };
                if !target.to_lowercase().ends_with(".exe") || !Path::new(&target).is_file() || is_uninstaller(&name, &target) {
                    continue;
                }
                let cwd = (!cwd.is_empty()).then_some(cwd);
                found.push(Found { app: InstalledApp { name, program: target, args: split_args(&args), cwd, icon: None }, per_user });
            }
        }
        let mut apps = dedupe(found);
        apps.truncate(MAX_APPS);
        // One Shell icon per program, however many shortcuts point at it.
        let mut icons: HashMap<String, Option<String>> = HashMap::new();
        for app in &mut apps {
            app.icon = icons.entry(app.program.to_lowercase()).or_insert_with(|| crate::icons::win::list_icon_data_url(&app.program)).clone();
        }
        apps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, program: &str, args: &[&str]) -> InstalledApp {
        InstalledApp { name: name.into(), program: program.into(), args: args.iter().map(|a| a.to_string()).collect(), cwd: None, icon: None }
    }

    #[test]
    fn uninstallers_are_recognised_by_name_and_target() {
        assert!(is_uninstaller("Uninstall Foo", r"C:\Foo\foo.exe"));
        assert!(is_uninstaller("Удалить Foo", r"C:\Foo\foo.exe"));
        assert!(is_uninstaller("Remove Foo", r"C:\Foo\unins000.exe"));
        assert!(is_uninstaller("Foo", r"C:\Foo\UNINS000.EXE"));
        assert!(!is_uninstaller("Foo", r"C:\Foo\foo.exe"));
        assert!(!is_uninstaller("Union", r"C:\Foo\union.exe"));
    }

    #[test]
    fn a_duplicate_keeps_the_per_user_shortcut() {
        let shared = Found { app: app("Foo (shared)", r"C:\Foo\Foo.exe", &[]), per_user: false };
        let mine = Found { app: app("Foo", r"c:\foo\foo.exe", &[]), per_user: true };
        let apps = dedupe(vec![shared.clone(), mine.clone()]);
        assert_eq!(apps, vec![mine.app.clone()]);
        // The order of discovery does not matter.
        assert_eq!(dedupe(vec![mine.clone(), shared]), vec![mine.app]);
    }

    #[test]
    fn different_arguments_are_different_entries() {
        let a = Found { app: app("Foo", r"C:\Foo\foo.exe", &[]), per_user: false };
        let b = Found { app: app("Foo safe mode", r"C:\Foo\foo.exe", &["--safe"]), per_user: false };
        assert_eq!(dedupe(vec![a, b]).len(), 2);
    }

    #[test]
    fn store_apps_join_the_list_once_and_are_started_by_their_id() {
        let shortcut = app("Telegram", r"C:\T\Telegram.exe", &[]);
        let store = [
            ("Spotify", "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"),
            ("telegram", "TelegramMessengerLLP.TelegramDesktop_t4vj0pshhgkwm!App"),
            ("Chrome", "Chrome"),
            ("Manual", r"{6D809377-6AF0-444B-8957-A3773F02200E}\Foo\manual_1!x.pdf"),
        ];
        let apps = add_store_apps(vec![shortcut.clone()], store.iter().map(|(n, i)| (n.to_string(), i.to_string())).collect());
        assert_eq!(apps.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Spotify", "Telegram"]);
        assert_eq!(apps[0].program, explorer());
        assert_eq!(apps[0].voice_target(), r"shell:AppsFolder\SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify");
        assert_eq!(store_family(apps[0].voice_target()), Some("SpotifyAB.SpotifyMusic_zpdnekdrzrea0"));
        assert_eq!((apps[1].voice_target(), store_family(&shortcut.program)), (shortcut.program.as_str(), None));
    }

    /// Every PC with Windows has packaged apps of its own (Settings, Calculator, ...).
    #[cfg(windows)]
    #[test]
    fn the_real_list_holds_apps_of_microsoft_store() {
        assert!(list_installed_apps().iter().any(|a| store_family(a.voice_target()).is_some()));
    }

    /// By hand: `cargo test -p aisana-core --lib spoken_names_on_this_pc -- --ignored --nocapture`. Reads only.
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn spoken_names_on_this_pc() {
        let apps = list_installed_apps();
        println!("programs {}, of Store {}", apps.len(), apps.iter().filter(|a| store_family(a.voice_target()).is_some()).count());
        for said in ["spotify", "спотифай", "телеграм", "вс код", "ватсап", "дискорд", "хром"] {
            let found = crate::voice::appnames::closest(said, apps.iter().map(|a| a.name.as_str()));
            println!("{said}: {:?}", found.iter().map(|i| (&apps[*i].name, store_family(apps[*i].voice_target()).is_some())).collect::<Vec<_>>());
        }
    }

    #[test]
    fn the_voice_gets_one_program_per_name_the_one_its_path_starts() {
        let apps = [app("Discord", r"C:\D\Update.exe", &["--processStart", "Discord.exe"]), app("Discord", r"C:\D\Discord.exe", &[]), app("Foo", r"C:\foo.exe", &[])];
        assert_eq!(one_per_name(&apps), [&apps[1], &apps[2]]);
    }

    #[test]
    fn the_list_is_sorted_ignoring_case() {
        let found = ["zeta", "Alpha", "beta", "Gamma"].iter().map(|n| Found { app: app(n, &format!(r"C:\{n}.exe"), &[]), per_user: false }).collect();
        let names: Vec<String> = dedupe(found).into_iter().map(|a| a.name).collect();
        assert_eq!(names, ["Alpha", "beta", "Gamma", "zeta"]);
    }

    #[cfg(windows)]
    #[test]
    fn the_real_start_menu_lists_existing_exe_programs() {
        let apps = list_installed_apps();
        assert!(apps.len() <= MAX_APPS);
        for a in &apps {
            assert!(a.program.to_lowercase().ends_with(".exe"), "{}", a.program);
            assert!(std::path::Path::new(&a.program).exists(), "{}", a.program);
            assert!(!is_uninstaller(&a.name, &a.program), "{}", a.name);
        }
        let names: Vec<String> = apps.iter().map(|a| a.name.to_lowercase()).collect();
        let mut sorted = names.clone();
        sorted.sort();
        assert_eq!(names, sorted);
    }

    #[test]
    fn stem_drops_the_directory_and_the_extension() {
        assert_eq!(stem_of(r"C:\Apps\Foo Bar.exe"), "Foo Bar");
        assert_eq!(stem_of("foo.exe"), "foo");
        assert_eq!(stem_of(r"C:\x\.hidden"), ".hidden");
    }

    #[test]
    fn other_extensions_and_missing_files_are_errors() {
        assert!(describe_program(r"C:\Windows\System32\drivers\etc\hosts").is_err());
        assert!(describe_program(r"C:\Windows\readme.txt").unwrap_err().contains(".exe"));
        assert_eq!(describe_program(r"C:\definitely\not\here.exe").unwrap_err(), "The file does not exist");
        assert_eq!(describe_program(r"C:\definitely\not\here.lnk").unwrap_err(), "The file does not exist");
    }

    #[cfg(windows)]
    #[test]
    fn an_exe_is_named_by_its_file_description() {
        let notepad = r"C:\Windows\System32\notepad.exe";
        let app = describe_program(notepad).unwrap();
        assert_eq!(app.program, notepad);
        assert!(app.args.is_empty() && app.cwd.is_none());
        // The description is localised ("Notepad", "Блокнот"), so only its presence is checked.
        assert!(!app.name.trim().is_empty());
        assert!(app.icon.as_deref().is_some_and(|i| i.starts_with("data:image/png;base64,")));
    }

    #[cfg(windows)]
    #[test]
    fn a_shortcut_gives_its_target_arguments_and_name() {
        let dir = tempfile::tempdir().unwrap();
        let lnk = dir.path().join("My Notes.lnk");
        let notepad = r"C:\Windows\System32\notepad.exe";
        let (l, n) = (lnk.to_string_lossy().into_owned(), notepad.to_string());
        crate::sta::run(move || win::write_lnk(&l, &n, r#"--flag "two words""#)).unwrap().unwrap();
        let app = describe_program(&lnk.to_string_lossy()).unwrap();
        assert_eq!(app.name, "My Notes");
        assert_eq!(app.program.to_lowercase(), notepad.to_lowercase());
        assert_eq!(app.args, ["--flag", "two words"]);
    }

    #[cfg(windows)]
    #[test]
    fn a_shortcut_to_a_non_program_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let lnk = dir.path().join("Hosts.lnk");
        let (l, n) = (lnk.to_string_lossy().into_owned(), r"C:\Windows\System32\drivers\etc\hosts".to_string());
        crate::sta::run(move || win::write_lnk(&l, &n, "")).unwrap().unwrap();
        assert!(describe_program(&lnk.to_string_lossy()).is_err());
    }}

#[cfg(test)]
mod t7310 {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn t7313_a_shortcut_is_followed_to_what_it_runs() {
        let dir = tempfile::tempdir().unwrap();
        let link = |name: &str, target: &str| {
            let path = dir.path().join(name);
            write_test_lnk(&path, target, "");
            path.to_string_lossy().into_owned()
        };
        let cmd = link("a.lnk", r"C:\Windows\System32\cmd.exe");
        let notepad = link("b.lnk", r"C:\Windows\System32\notepad.exe");
        let again = link("c.lnk", &cmd);
        for shortcut in [&cmd, &again] {
            assert_eq!(exe_of(shortcut).map(|e| e.to_lowercase()).as_deref(), Some("cmd.exe"), "{shortcut}");
            assert!(forbidden(shortcut, &[]), "{shortcut}");
        }
        assert!(!forbidden(&notepad, &[]));
        assert!(forbidden(&notepad, &["Notepad.exe".to_string()]));
        // A shortcut that cannot be read says nothing about what it runs.
        std::fs::write(dir.path().join("broken.lnk"), b"no").unwrap();
        assert!(forbidden(&dir.path().join("broken.lnk").to_string_lossy(), &[]));
        assert!(!forbidden(&dir.path().to_string_lossy(), &[]));
    }

    #[test]
    fn t7310_the_exe_of_a_store_app_is_read_from_its_manifest() {
        let manifest = r#"<Package><Applications><Application Id="Other" Executable="a.exe"/><Application
            Id="App" Executable="bin/Tool.exe" EntryPoint="x"><uap:VisualElements/></Application></Applications></Package>"#;
        assert_eq!(manifest_executable(manifest, "App").as_deref(), Some("bin/Tool.exe"));
        assert_eq!(manifest_executable(manifest, "Missing"), None);
        assert_eq!(exe_of(r"C:\Program Files\KeePass\KeePass.exe").as_deref(), Some("KeePass.exe"));
        assert_eq!(exe_of(r"C:\x\link.url"), None);
    }

    #[test]
    fn t7312_manifests_that_disagree_name_no_program() {
        let one = |names: &[&str]| one_exe(names.iter().map(|n| n.to_string()));
        assert_eq!(one(&["bin/Tool.exe", r"x\TOOL.exe"]).as_deref(), Some("bin/Tool.exe"));
        assert_eq!(one(&["a.exe", "b.exe"]), None);
        assert_eq!(one(&[]), None);
    }

    /// The Settings app is a package every Windows has; what cannot be told stays refused.
    #[cfg(windows)]
    #[test]
    fn t7312_a_package_is_found_by_its_family_and_an_unknown_one_is_not() {
        let settings = r"shell:AppsFolder\windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel";
        assert_eq!(exe_of(settings).as_deref(), Some("SystemSettings.exe"));
        assert_eq!(exe_of(r"shell:AppsFolder\windows.immersivecontrolpanel_cw5n1h2txyewy!NoSuchApp"), None);
        assert_eq!(exe_of(r"shell:AppsFolder\No.Such_0000000000000!App"), None);
        assert_eq!(exe_of("shell:AppsFolder\\,6.u@rf3a=D6`_vJfA6?>47Nb'h4(,ANaB`sh_U!$"), None);
    }

    /// Which programs of this PC would be refused: run by hand.
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn t7310_live_every_program_has_an_exe() {
        let apps = list_installed_apps();
        let without: Vec<(&str, &str)> = apps.iter().filter(|a| exe_of(a.voice_target()).is_none()).map(|a| (a.name.as_str(), a.voice_target())).collect();
        println!("{} programs, {} without an exe: {without:?}", apps.len(), without.len());
    }
}
