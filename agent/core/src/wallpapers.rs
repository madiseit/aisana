//! T74.1: one wallpaper comes with the installer, the others are downloaded when they are chosen. Only the names of
//! `shared/wallpapers/manifest.json` are known here, and a file is taken only when its SHA-256 is that of the list.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use serde::Deserialize;

use crate::ai::download::{sha256_file, Downloader, ManifestEntry};

/// Where the files are published: the release tagged `wallpapers` of the repository.
const BASE_URL: &str = "https://github.com/madiseit/aisana/releases/download/wallpapers/";

#[derive(Deserialize)]
struct Item {
    file: String,
    sha256: String,
    size: u64,
}

fn manifest() -> Vec<Item> {
    serde_json::from_str(include_str!("../../../shared/wallpapers/manifest.json")).expect("shared/wallpapers/manifest.json")
}

/// The folder of the downloaded files.
pub fn store(config_dir: &Path) -> PathBuf {
    config_dir.join("wallpapers")
}

/// The wallpapers next to the web client in the installed program; the repository's own in a debug build without them.
pub fn bundled(client_dist: Option<&Path>) -> Option<PathBuf> {
    let installed = client_dist.and_then(|c| c.parent()).map(|p| p.join("wallpapers")).filter(|p| p.is_dir());
    installed.or_else(|| cfg!(debug_assertions).then(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shared/wallpapers")))
}

/// The file of this name on this PC; `None` for a name that is not in the list or a file that is not here yet.
pub fn find(config_dir: &Path, bundled: Option<&Path>, file: &str) -> Option<PathBuf> {
    if !manifest().iter().any(|i| i.file == file) {
        return None;
    }
    bundled.map(|d| d.join(file)).into_iter().chain([store(config_dir).join(file)]).find(|p| p.is_file())
}

/// The file as a data URL, for the window of the PC.
pub fn data_url(config_dir: &Path, bundled: Option<&Path>, file: &str) -> Option<String> {
    use base64::Engine;
    let bytes = std::fs::read(find(config_dir, bundled, file)?).ok()?;
    Some(format!("data:image/webp;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

/// The two files (portrait and landscape) of a wallpaper.
fn files_of(id: &str) -> Vec<Item> {
    manifest().into_iter().filter(|i| i.file.strip_prefix(id).is_some_and(|rest| rest.starts_with('-'))).collect()
}

/// Whether both files of the wallpaper are on this PC. A name without files (`album`) has nothing to wait for.
pub fn ready(config_dir: &Path, bundled: Option<&Path>, id: &str) -> bool {
    files_of(id).iter().all(|i| find(config_dir, bundled, &i.file).is_some())
}

/// Downloads what is missing of a wallpaper. Without a network nothing changes and the error says why.
pub async fn fetch(config_dir: &Path, bundled: Option<&Path>, id: &str) -> Result<(), String> {
    fetch_from(&Downloader::default(), BASE_URL, config_dir, bundled, id).await
}

async fn fetch_from(downloader: &Downloader, base: &str, config_dir: &Path, bundled: Option<&Path>, id: &str) -> Result<(), String> {
    let cancel = AtomicBool::new(false);
    for item in files_of(id) {
        if find(config_dir, bundled, &item.file).is_some() {
            continue;
        }
        let entry = ManifestEntry { id: item.file.clone(), kind: "wallpaper".into(), url: format!("{base}{}", item.file), sha256: item.sha256, size: item.size, license: String::new(), lang: None, name: None, credit: None };
        downloader.fetch(&entry, &store(config_dir).join(&item.file), &cancel, &mut |_| {}).await.map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// The update keeps what the version before had inside it: files of `dirs` with the hash of the list, whatever their
/// name there, become the downloaded files.
pub fn adopt(config_dir: &Path, bundled: Option<&Path>, dirs: &[PathBuf]) {
    let missing: Vec<Item> = manifest().into_iter().filter(|i| find(config_dir, bundled, &i.file).is_none()).collect();
    if missing.is_empty() {
        return;
    }
    let old = dirs.iter().flat_map(|d| std::fs::read_dir(d).into_iter().flatten().filter_map(Result::ok).map(|e| e.path()));
    for path in old.filter(|p| p.extension().is_some_and(|e| e == "webp")) {
        let size = std::fs::metadata(&path).map_or(0, |m| m.len());
        let Some(item) = missing.iter().find(|i| i.size == size) else { continue };
        if sha256_file(&path).is_ok_and(|h| h == item.sha256) {
            let to = store(config_dir).join(&item.file);
            if let Err(e) = std::fs::create_dir_all(store(config_dir)).and_then(|()| std::fs::copy(&path, &to).map(|_| ())) {
                tracing::warn!("wallpaper {} was not kept: {e}", item.file);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repository() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shared/wallpapers")
    }

    #[test]
    fn t741_the_list_is_that_of_the_files() {
        assert_eq!(manifest().len(), 8);
        for item in manifest() {
            let path = repository().join(&item.file);
            assert_eq!((std::fs::metadata(&path).unwrap().len(), sha256_file(&path).unwrap()), (item.size, item.sha256), "{}", item.file);
        }
        assert_eq!(files_of("water").len(), 2);
        assert!(files_of("album").is_empty());
    }

    #[test]
    fn t741_only_names_of_the_list_and_old_files_of_the_same_hash_are_taken() {
        let config = tempfile::tempdir().unwrap();
        let old = tempfile::tempdir().unwrap();
        std::fs::copy(repository().join("water-portrait.webp"), old.path().join("water-portrait-Ab12.webp")).unwrap();
        // The size of the landscape one, other bytes.
        std::fs::write(old.path().join("water-landscape-Cd34.webp"), vec![0u8; 331_772]).unwrap();
        assert!(!ready(config.path(), None, "water"));
        adopt(config.path(), None, &[old.path().into()]);
        assert!(find(config.path(), None, "water-portrait.webp").is_some());
        assert!(find(config.path(), None, "water-landscape.webp").is_none());
        for name in ["..\\config.json", "../config.json", "manifest.json", "water-portrait-Ab12.webp"] {
            assert!(find(config.path(), Some(&repository()), name).is_none(), "{name}");
        }
    }

    #[tokio::test]
    async fn t741_without_a_network_nothing_changes() {
        let config = tempfile::tempdir().unwrap();
        let out = fetch_from(&Downloader::with_hosts(&["127.0.0.1"]), "http://127.0.0.1:1/", config.path(), None, "water").await;
        assert!(out.is_err());
        assert!(!ready(config.path(), None, "water"));
        // What is on the PC already needs no network.
        assert!(fetch_from(&Downloader::with_hosts(&[]), "http://127.0.0.1:1/", config.path(), Some(&repository()), "water").await.is_ok());
    }
}
