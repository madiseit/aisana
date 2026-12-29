//! The files of the user. What cannot be read as written is kept beside the file before anything is written over it
//! (T77.5): `<name>.broken`, or `<name>.broken.<date_time>` when another one is there. The program never deletes them.

use std::path::{Path, PathBuf};

/// An untouched copy of `path` beside it; returns where it is. The same content is kept once, so a file that is never
/// rewritten does not gather a copy at every start. `None`: there is nothing to copy or the copy could not be written.
pub fn keep_broken_copy(path: &Path) -> Option<PathBuf> {
    let bytes = std::fs::read(path).ok()?;
    let name = format!("{}.broken", path.file_name()?.to_string_lossy());
    let dir = path.parent()?;
    let kept = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| {
        p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&name)) && std::fs::read(p).is_ok_and(|b| b == bytes)
    });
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
            tracing::warn!("{} could not be used as written; it is kept as {}", path.file_name()?.to_string_lossy(), target.file_name()?.to_string_lossy());
            Some(target)
        }
        Err(e) => {
            tracing::error!("cannot keep a copy of {}: {e}", path.file_name()?.to_string_lossy());
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    }
}
