//! T70.0b: the folders of the old name move to the new one when the program starts, before any data file is opened.
//! Only by renaming inside one disk: nothing is copied, and nothing is deleted except folders that became empty.
//!
//! Where the data is, is decided by looking at the disk, so a move that failed (a busy file) needs no memory: the old
//! folder stays in use and the next start tries again.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const NEW: &str = "Aisana";
const OLD: &str = "Decka";

/// The folders of `%LOCALAPPDATA%` that hold data. `%LOCALAPPDATA%\Aisana` is also the folder of the program, so these
/// move into it one by one.
const DATA: [&str; 7] = ["ai", "logs", "lyrics", "updates", "voice", "voice-training", "tools"];

/// What the installer puts into a data folder: it does not make the folder one with data.
const SHIPPED: &str = "manifest.json";

#[derive(Debug, Default)]
pub struct Report {
    /// Old place, new place.
    pub moved: Vec<(PathBuf, PathBuf)>,
    /// What stayed in use in the old place, and why.
    pub failed: Vec<(PathBuf, String)>,
    /// What the program no longer uses, with its size in bytes. It is never deleted here.
    pub leftovers: Vec<(PathBuf, u64)>,
}

fn has_settings(dir: &Path) -> bool {
    dir.join("config.json").is_file()
}

fn has_data(dir: &Path) -> bool {
    fs::read_dir(dir).is_ok_and(|entries| entries.flatten().any(|e| e.file_name() != SHIPPED))
}

/// The configuration folder under `base` (`%APPDATA%`).
pub fn config_dir_in(base: &Path) -> PathBuf {
    let (new, old) = (base.join(NEW), base.join(OLD));
    if has_settings(&old) && !has_settings(&new) {
        old
    } else {
        new
    }
}

/// The data folder `name` under `base` (`%LOCALAPPDATA%`).
pub fn data_dir_in(base: &Path, name: &str) -> PathBuf {
    let (new, old) = (base.join(NEW).join(name), base.join(OLD).join(name));
    if has_data(&old) && !has_data(&new) {
        old
    } else {
        new
    }
}

/// `%LOCALAPPDATA%\Aisana\<name>`, or the folder of the old name while the data is still there.
pub fn data_dir(name: &str) -> PathBuf {
    data_dir_in(&dirs::data_local_dir().unwrap_or_else(|| PathBuf::from(".")), name)
}

/// Moves what is not at the new place yet; a file that both places have stays where it is. `done` gets every rename,
/// so that a failure can be taken back.
fn merge(from: &Path, to: &Path, done: &mut Vec<(PathBuf, PathBuf)>) -> io::Result<()> {
    if fs::symlink_metadata(to).is_err() {
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::rename(from, to).map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", from.display())))?;
        done.push((from.to_path_buf(), to.to_path_buf()));
    } else if fs::symlink_metadata(from)?.is_dir() && fs::symlink_metadata(to)?.is_dir() {
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            merge(&entry.path(), &to.join(entry.file_name()), done)?;
        }
    }
    Ok(())
}

/// All of `pairs`, or nothing: parts of the data in two places would be worse than the old place.
fn move_together(pairs: &[(PathBuf, PathBuf)], report: &mut Report) {
    let mut done = Vec::new();
    for (from, to) in pairs.iter().filter(|(from, _)| from.exists()) {
        if let Err(e) = merge(from, to, &mut done) {
            for (from, to) in done.iter().rev() {
                if let Err(back) = fs::rename(to, from) {
                    report.failed.push((to.clone(), format!("could not be moved back: {back}")));
                }
            }
            report.failed.push((from.clone(), e.to_string()));
            return;
        }
    }
    report.moved.append(&mut done);
}

/// Removes `dir` and the folders in it, as far as they are empty (`remove_dir` refuses any other).
fn remove_empty(dir: &Path) {
    if fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir()) {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            remove_empty(&entry.path());
        }
        let _ = fs::remove_dir(dir);
    }
}

fn size(path: &Path) -> u64 {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_dir() => fs::read_dir(path).into_iter().flatten().flatten().map(|e| size(&e.path())).sum(),
        Ok(m) if m.is_file() => m.len(),
        _ => 0,
    }
}

/// The log of the tray application under its new name, inside the configuration folder.
fn rename_log(config_dir: &Path) {
    for suffix in ["", ".1"] {
        let logs = config_dir.join("logs");
        let (old, new) = (logs.join(format!("decka.log{suffix}")), logs.join(format!("aisana.log{suffix}")));
        if old.is_file() && !new.exists() {
            let _ = fs::rename(old, new);
        }
    }
}

/// The move itself: `config` is `%APPDATA%`, `local` is `%LOCALAPPDATA%` (on macOS both are `Application Support`).
pub fn migrate(config: &Path, local: &Path) -> Report {
    let mut report = Report::default();
    let (new, old) = (config.join(NEW), config.join(OLD));
    // Settings of the new name win: they appear only by this move, so the old ones are older or a later downgrade's.
    if old.exists() && !has_settings(&new) {
        move_together(&[(old.clone(), new)], &mut report);
    }
    let pairs: Vec<_> = DATA.iter().map(|n| (local.join(OLD).join(n), local.join(NEW).join(n))).collect();
    move_together(&pairs, &mut report);

    for base in [config, local] {
        let old = base.join(OLD);
        if report.failed.iter().any(|(path, _)| path.starts_with(&old)) {
            continue;
        }
        remove_empty(&old);
        for entry in fs::read_dir(&old).into_iter().flatten().flatten() {
            let path = entry.path();
            if !report.leftovers.iter().any(|(p, _)| *p == path) {
                let bytes = size(&path);
                report.leftovers.push((path, bytes));
            }
        }
    }
    report
}

/// What the tray application does at its start. A copy with a configuration folder of its own (a test copy) moves
/// nothing: the folders of this user belong to the installed program.
pub fn run(own_config_dir: Option<PathBuf>) -> Report {
    if let Some(dir) = own_config_dir.filter(|d| !d.as_os_str().is_empty()) {
        rename_log(&dir);
        return Report::default();
    }
    let (Some(config), Some(local)) = (dirs::config_dir(), dirs::data_local_dir()) else {
        return Report::default();
    };
    // A helper of an earlier run that is still alive would keep the voice package from being renamed.
    crate::children::sweep(&local.join(OLD).join("ai"));
    let report = migrate(&config, &local);
    rename_log(&config_dir_in(&config));
    report
}

/// The report in the log; call after the log is set up.
pub fn log(report: &Report) {
    for (from, to) in &report.moved {
        tracing::info!("moved {} to {}", from.display(), to.display());
    }
    for (path, why) in &report.failed {
        tracing::warn!("{} stays in use, the move is tried again at the next start: {why}", path.display());
    }
    for (path, bytes) in &report.leftovers {
        tracing::info!("can be deleted: {} ({} MB)", path.display(), bytes.div_ceil(1024 * 1024));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(path: &Path) -> String {
        fs::read_to_string(path).unwrap()
    }

    /// The disk of a user of 0.93: settings and data under the old name, the program under the new one.
    fn old_install(root: &Path) -> (PathBuf, PathBuf) {
        let (config, local) = (root.join("Roaming"), root.join("Local"));
        put(&config.join("Decka/config.json"), "settings");
        put(&config.join("Decka/devices.json"), "paired");
        put(&config.join("Decka/logs/decka.log"), "log");
        put(&local.join("Decka/ai/models/q.gguf"), "model");
        put(&local.join("Decka/ai/manifest.json"), "old manifest");
        put(&local.join("Decka/tools/espeak-ng/espeak.exe"), "tool");
        put(&local.join("Decka/client/index.html"), "old program");
        put(&local.join("Aisana/ai/manifest.json"), "shipped manifest");
        put(&local.join("Aisana/client/index.html"), "program");
        (config, local)
    }

    #[test]
    fn everything_moves_and_the_program_folder_keeps_its_own_files() {
        let dir = tempfile::tempdir().unwrap();
        let (config, local) = old_install(dir.path());
        assert_eq!(data_dir_in(&local, "ai"), local.join("Decka/ai"), "before the move the data is where it was");
        assert_eq!(config_dir_in(&config), config.join("Decka"));

        let report = migrate(&config, &local);
        rename_log(&config_dir_in(&config));

        assert!(report.failed.is_empty(), "{report:?}");
        assert_eq!(config_dir_in(&config), config.join("Aisana"));
        assert_eq!(read(&config.join("Aisana/devices.json")), "paired");
        assert_eq!(read(&config.join("Aisana/logs/aisana.log")), "log");
        assert!(!config.join("Decka").exists());
        assert_eq!(data_dir_in(&local, "ai"), local.join("Aisana/ai"));
        assert_eq!(read(&local.join("Aisana/ai/models/q.gguf")), "model");
        assert_eq!(read(&local.join("Aisana/tools/espeak-ng/espeak.exe")), "tool");
        assert_eq!(read(&local.join("Aisana/ai/manifest.json")), "shipped manifest");
        assert_eq!(read(&local.join("Aisana/client/index.html")), "program");
        let mut left: Vec<_> = report.leftovers.iter().map(|(p, _)| p.strip_prefix(&local).unwrap().to_path_buf()).collect();
        left.sort();
        assert_eq!(left, [PathBuf::from("Decka/ai"), PathBuf::from("Decka/client")], "the manifest and the old program");
        assert!(!local.join("Decka/tools").exists(), "an emptied folder goes");
    }

    #[test]
    fn a_second_start_moves_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let (config, local) = old_install(dir.path());
        migrate(&config, &local);
        let second = migrate(&config, &local);
        assert!(second.moved.is_empty() && second.failed.is_empty(), "{second:?}");
        // A later run of an old version writes default settings again: ours are not replaced by them.
        put(&config.join("Decka/config.json"), "defaults");
        migrate(&config, &local);
        assert_eq!(read(&config_dir_in(&config).join("config.json")), "settings");
        assert_eq!(read(&config.join("Decka/config.json")), "defaults");
    }

    #[test]
    fn with_both_folders_the_one_in_use_wins_and_nothing_is_lost() {
        let dir = tempfile::tempdir().unwrap();
        let (config, local) = old_install(dir.path());
        put(&config.join("Aisana/logs/other.log"), "other");
        put(&local.join("Aisana/ai/models/q.gguf"), "same model, fetched again");
        put(&local.join("Aisana/ai/models/more.gguf"), "more");
        let report = migrate(&config, &local);
        assert!(report.failed.is_empty(), "{report:?}");
        assert_eq!(read(&config.join("Aisana/config.json")), "settings");
        assert_eq!(read(&config.join("Aisana/logs/other.log")), "other");
        assert_eq!(read(&local.join("Aisana/ai/models/q.gguf")), "same model, fetched again");
        assert_eq!(read(&local.join("Decka/ai/models/q.gguf")), "model", "a file of both places is not deleted");
        assert!(report.leftovers.iter().any(|(p, n)| *p == local.join("Decka/ai") && *n > 0));
    }

    #[cfg(windows)]
    #[test]
    fn a_busy_file_leaves_the_old_folders_in_use_until_the_next_start() {
        let dir = tempfile::tempdir().unwrap();
        let (config, local) = old_install(dir.path());
        let busy = fs::File::open(local.join("Decka/tools/espeak-ng/espeak.exe")).unwrap();
        let report = migrate(&config, &local);
        assert_eq!(report.failed.len(), 1, "{report:?}");
        // `ai` was moved before `tools` failed, and came back.
        assert_eq!(data_dir_in(&local, "ai"), local.join("Decka/ai"));
        assert_eq!(data_dir_in(&local, "tools"), local.join("Decka/tools"));
        assert_eq!(read(&local.join("Decka/ai/models/q.gguf")), "model");
        assert!(!report.leftovers.iter().any(|(p, _)| p.starts_with(local.join("Decka"))), "data in use is not offered for deletion");
        drop(busy);
        assert!(migrate(&config, &local).failed.is_empty());
        assert_eq!(data_dir_in(&local, "tools"), local.join("Aisana/tools"));
    }

    #[test]
    fn a_copy_with_its_own_settings_folder_moves_only_its_log() {
        let dir = tempfile::tempdir().unwrap();
        put(&dir.path().join("logs/decka.log"), "log");
        let report = run(Some(dir.path().to_path_buf()));
        assert!(report.moved.is_empty() && report.leftovers.is_empty());
        assert_eq!(read(&dir.path().join("logs/aisana.log")), "log");
    }
}
