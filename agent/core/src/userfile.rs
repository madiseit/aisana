//! The files of the user (T77.5, T77.6): config, actions, layout, devices, reminders, lists, alarms, modes, memory,
//! automations, voice and dictation are read and written here.
//!
//! - Reading tells apart a missing file, a read one and one that cannot be opened now (tried for 2 s).
//! - What cannot be used as written is kept beside the file before anything writes over it: `<name>.broken`, or
//!   `<name>.broken.<date_time>` when another one is there. The program never deletes them, and the window says it once.
//! - A write goes through a temporary file of its own name, is flushed to the disk and renamed over the target; writes of
//!   one file wait for each other.
//! - A file that could not be opened is not written over: before a write it is read again and joined with what is held.
//!   It stays marked until that write has succeeded. The deck and the settings are stricter: see `Agent::busy` (T77.8).

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;

/// How long a file that is busy is tried again.
const PATIENCE: Duration = Duration::from_secs(2);
const PAUSE: Duration = Duration::from_millis(50);
/// The names of the files whose copy the window has not spoken of yet, in the folder of the files.
const NOTICES: &str = "broken-notices.txt";

pub enum Read {
    Missing,
    /// Without a byte order mark.
    Bytes(Vec<u8>),
    /// The file is there (or may be) and cannot be opened: it must not be written over.
    Unopened(std::io::Error),
}

pub fn read(path: &Path) -> Read {
    let start = Instant::now();
    loop {
        match std::fs::read(path) {
            Ok(mut bytes) => {
                if bytes.starts_with(b"\xef\xbb\xbf") {
                    bytes.drain(..3);
                }
                return Read::Bytes(bytes);
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Read::Missing,
            Err(e) if start.elapsed() >= PATIENCE => {
                tracing::warn!("{} cannot be opened: {e}", name_of(path));
                return Read::Unopened(e);
            }
            Err(_) => std::thread::sleep(PAUSE),
        }
    }
}

fn name_of(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Whether the file can be opened now, without waiting. A file that is not there counts as open.
pub fn opens(path: &Path) -> bool {
    !matches!(std::fs::File::open(path), Err(e) if e.kind() != std::io::ErrorKind::NotFound) && !matches!(std::fs::read(path), Err(e) if e.kind() != std::io::ErrorKind::NotFound)
}

/// Reads a file of one value. Missing: `default`, and nothing is written. Spoiled: `default`, and the file is kept as
/// `.broken`. Cannot be opened: `default`, and the file is not written until it has been read and joined (`rejoin`).
pub fn load<T: DeserializeOwned + Serialize>(path: &Path, default: impl FnOnce() -> T) -> T {
    match read(path) {
        Read::Missing => default(),
        Read::Bytes(bytes) => {
            // A file that is read again on every use (modes, dictation) has nothing left to join.
            read_again(path);
            serde_json::from_slice(&bytes).unwrap_or_else(|_| {
                keep_broken_copy(path);
                default()
            })
        }
        Read::Unopened(_) => {
            let value = default();
            unread(path, &value);
            value
        }
    }
}

/// What was held for a file when it could not be opened: the base the changes since then are told from.
static UNREAD: LazyLock<Mutex<HashMap<PathBuf, Value>>> = LazyLock::new(Default::default);

pub fn unread<T: Serialize>(path: &Path, held: &T) {
    let base = serde_json::to_value(held).unwrap_or(Value::Null);
    UNREAD.lock().unwrap().insert(path.to_path_buf(), base);
}

pub fn is_unread(path: &Path) -> bool {
    UNREAD.lock().unwrap().contains_key(path)
}

/// The file has been read as it is by somebody else (the watcher): there is nothing to join any more.
pub fn read_again(path: &Path) {
    UNREAD.lock().unwrap().remove(path);
}

/// To be called before a file is written. A file that was read: nothing happens. One that could not be opened is read
/// now and joined with `held` (`Ok(true)`: `held` changed); `Err`: it must not be written. The mark stays until `write`
/// has succeeded, and what was read is the new base, so that a write that fails loses nothing and can be tried again.
pub fn rejoin<T: Serialize + DeserializeOwned>(path: &Path, held: &mut T) -> Result<bool, String> {
    let Some(base) = UNREAD.lock().unwrap().get(path).cloned() else { return Ok(false) };
    let bytes = match read(path) {
        Read::Unopened(e) => return Err(format!("{} cannot be read now, so it is not written: {e}", name_of(path))),
        Read::Missing => {
            read_again(path);
            return Ok(false);
        }
        Read::Bytes(bytes) => bytes,
    };
    let ours = serde_json::to_value(&*held).map_err(|e| e.to_string())?;
    let joined = serde_json::from_slice::<T>(&bytes).ok().and_then(|file| {
        let file = serde_json::to_value(&file).ok()?;
        let value = serde_json::from_value::<T>(join(&base, &ours, &file)).ok()?;
        Some((value, file))
    });
    match joined {
        Some((value, file)) => {
            UNREAD.lock().unwrap().insert(path.to_path_buf(), file);
            let changed = serde_json::to_value(&value).is_ok_and(|now| now != ours);
            *held = value;
            Ok(changed)
        }
        // Spoiled: what is held goes to the file, and only after a copy of it is there.
        None => match keep_broken_copy(path) {
            Some(_) => Ok(false),
            None => Err(format!("no copy of {} can be kept, so it is not written", name_of(path))),
        },
    }
}

/// Three ways: what changed from `base` to `ours` is done to `theirs`. Objects join by key, records of a list by their
/// `id` or `name`, other elements by their value.
fn join(base: &Value, ours: &Value, theirs: &Value) -> Value {
    if ours == base {
        return theirs.clone();
    }
    match (ours, theirs) {
        (Value::Object(a), Value::Object(b)) => {
            let none = Value::Null;
            let old = base.as_object();
            let mut out = serde_json::Map::new();
            for (key, their) in b {
                let was = old.and_then(|o| o.get(key));
                match a.get(key) {
                    Some(our) => {
                        out.insert(key.clone(), join(was.unwrap_or(&none), our, their));
                    }
                    // Not held: taken out by us if we had it, otherwise new in the file.
                    None if was.is_some() => {}
                    None => {
                        out.insert(key.clone(), their.clone());
                    }
                }
            }
            for (key, our) in a {
                if !b.contains_key(key) && old.and_then(|o| o.get(key)) != Some(our) {
                    out.insert(key.clone(), our.clone());
                }
            }
            Value::Object(out)
        }
        (Value::Array(a), Value::Array(b)) => {
            fn key(v: &Value) -> &Value {
                v.get("id").or_else(|| v.get("name")).unwrap_or(v)
            }
            fn find(list: &[Value], k: &Value) -> Option<usize> {
                list.iter().position(|v| key(v) == k)
            }
            let old = base.as_array().map(Vec::as_slice).unwrap_or_default();
            let mut out = Vec::new();
            for their in b {
                let was = find(old, key(their)).map(|i| &old[i]);
                match find(a, key(their)) {
                    Some(i) => out.push(join(was.unwrap_or(&Value::Null), &a[i], their)),
                    None if was.is_some() => {}
                    None => out.push(their.clone()),
                }
            }
            for our in a {
                if find(b, key(our)).is_none() && find(old, key(our)).map(|i| &old[i]) != Some(our) {
                    out.push(our.clone());
                }
            }
            Value::Array(out)
        }
        _ => ours.clone(),
    }
}

/// One writer of a file at a time.
static WRITERS: LazyLock<Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>> = LazyLock::new(Default::default);
static TEMPORARY: AtomicU64 = AtomicU64::new(0);

pub fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let writer = WRITERS.lock().unwrap().entry(path.to_path_buf()).or_default().clone();
    let _turn = writer.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(format!(".{}-{}.tmp", std::process::id(), TEMPORARY.fetch_add(1, Ordering::Relaxed)));
    let tmp = PathBuf::from(tmp);
    let result = (|| {
        let mut file = std::fs::File::create(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        // A program that reads the target without sharing the delete right (a scanner, a sync) holds the rename up.
        let start = Instant::now();
        loop {
            match std::fs::rename(&tmp, path) {
                Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied && path.is_file() && start.elapsed() < PATIENCE => std::thread::sleep(PAUSE),
                done => return done,
            }
        }
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    } else {
        // What is there now is what was written: nothing of an unread file is left to join.
        read_again(path);
    }
    result
}

/// An untouched copy of `path` beside it; returns where it is. The same content is kept once, so a file that is never
/// rewritten does not gather a copy at every start. `None`: there is nothing to copy or the copy could not be written.
pub fn keep_broken_copy(path: &Path) -> Option<PathBuf> {
    let bytes = std::fs::read(path).ok()?;
    let file = name_of(path);
    let name = format!("{file}.broken");
    let dir = path.parent()?;
    let kept = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| name_of(p).starts_with(&name) && std::fs::read(p).is_ok_and(|b| b == bytes));
    if kept.is_some() {
        return kept;
    }
    let mut target = dir.join(&name);
    let at = crate::assistant::Local::now();
    let stamp = format!("{:04}-{:02}-{:02}_{:02}-{:02}", at.year, at.month, at.day, at.hour, at.minute);
    let mut n = 1;
    while target.exists() {
        target = dir.join(if n == 1 { format!("{name}.{stamp}") } else { format!("{name}.{stamp}-{n}") });
        n += 1;
    }
    match std::fs::write(&target, &bytes) {
        Ok(()) => {
            tracing::warn!("{file} could not be used as written; it is kept as {}", name_of(&target));
            note(dir, &file);
            Some(target)
        }
        Err(e) => {
            tracing::error!("cannot keep a copy of {file}: {e}");
            None
        }
    }
}

fn note(dir: &Path, file: &str) {
    let path = dir.join(NOTICES);
    let mut names = notices_in(&path);
    if !names.iter().any(|n| n == file) {
        names.push(file.to_string());
        if let Err(e) = write(&path, names.join("\n").as_bytes()) {
            tracing::warn!("cannot note the copy of {file}: {e}");
        }
    }
}

fn notices_in(path: &Path) -> Vec<String> {
    std::fs::read_to_string(path).unwrap_or_default().lines().filter(|l| !l.is_empty()).map(str::to_string).collect()
}

/// The files that were kept as `.broken` and not spoken of yet; asking forgets them (the window says it once).
pub fn take_notices(dir: &Path) -> Vec<String> {
    let path = dir.join(NOTICES);
    let names = notices_in(&path);
    if !names.is_empty() {
        let _ = std::fs::remove_file(&path);
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn t775_a_copy_is_made_once_and_never_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("layout.json");
        assert_eq!(keep_broken_copy(&path), None, "no file, no copy");
        std::fs::write(&path, b"\xef\xbb\xbfone").unwrap();
        let first = keep_broken_copy(&path).unwrap();
        assert_eq!(first, dir.path().join("layout.json.broken"));
        assert_eq!(std::fs::read(&first).unwrap(), b"\xef\xbb\xbfone", "byte for byte");
        assert_eq!(keep_broken_copy(&path).unwrap(), first, "the same content is kept once");
        std::fs::write(&path, b"two").unwrap();
        let second = keep_broken_copy(&path).unwrap();
        std::fs::write(&path, b"three").unwrap();
        let third = keep_broken_copy(&path).unwrap();
        assert!(second != first && third != second && third != first, "{second:?} {third:?}");
        assert_eq!(std::fs::read(&first).unwrap(), b"\xef\xbb\xbfone");
        assert_eq!(std::fs::read(&second).unwrap(), b"two");
        assert_eq!(take_notices(dir.path()), ["layout.json"], "said once");
        assert!(take_notices(dir.path()).is_empty());
    }

    #[test]
    fn t776_what_changed_is_done_to_the_file() {
        let base = json!({ "list": [], "on": false, "name": "a" });
        let ours = json!({ "list": [{ "id": "new", "text": "n" }], "on": false, "name": "b" });
        let file = json!({ "list": [{ "id": "old", "text": "o" }], "on": true, "name": "a" });
        assert_eq!(join(&base, &ours, &file), json!({ "list": [{ "id": "old", "text": "o" }, { "id": "new", "text": "n" }], "on": true, "name": "b" }));
        // Words of a dictionary and records without an id join by their value; what we took out stays out.
        assert_eq!(join(&json!(["x"]), &json!(["y"]), &json!(["x", "z"])), json!(["z", "y"]));
    }

    #[test]
    fn t776_four_writes_at_once_leave_a_readable_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        write(&path, b"{}").unwrap();
        for round in 0..100 {
            std::thread::scope(|scope| {
                for n in 0..4 {
                    let path = &path;
                    scope.spawn(move || write(path, serde_json::to_string(&json!({ "round": round, "n": n, "pad": "x".repeat(20_000) })).unwrap().as_bytes()).unwrap());
                }
            });
            let Read::Bytes(bytes) = read(&path) else { panic!("round {round}") };
            assert_eq!(serde_json::from_slice::<Value>(&bytes).unwrap()["round"], round);
        }
        let left = std::fs::read_dir(dir.path()).unwrap().count();
        assert_eq!(left, 1, "no temporary file is left");
    }
}
