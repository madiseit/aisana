//! T20.4: the phone app update from the PC. The APK is fetched from a local stand-in for the release (no network), its SHA-256
//! is checked against `SHA256SUMS.txt`, the signature of that file against a public key, and the pieces handed to a phone
//! reassemble to the same file. The fixtures are signed with a TEST-ONLY key of their own (shared/fixtures/apk-update/README.md),
//! never with the release key; a test makes sure the release key refuses them.

use std::collections::HashMap;
use std::sync::Arc;

use aisana_core::actions::DryRunner;
use aisana_core::agent::ApkGetError;
use aisana_core::apk_update::{self, ApkError, DownloadGate, CHUNK, UPDATE_PUBKEY};
use aisana_core::proto::ServerMsg;
use aisana_core::{Agent, AgentOptions};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// The set of a release under the current name.
const SUMS: &str = include_str!("../../../shared/fixtures/apk-update/SHA256SUMS.aisana.txt");
const SIG: &str = include_str!("../../../shared/fixtures/apk-update/SHA256SUMS.aisana.txt.sig");
const APK: &[u8] = include_bytes!("../../../shared/fixtures/apk-update/Aisana-9.9.0.apk");
/// The set of a release under the old name (before T48.3).
const OLD_SUMS: &str = include_str!("../../../shared/fixtures/apk-update/SHA256SUMS.txt");
const OLD_SIG: &str = include_str!("../../../shared/fixtures/apk-update/SHA256SUMS.txt.sig");
const OLD_APK: &[u8] = include_bytes!("../../../shared/fixtures/apk-update/Decka-9.9.0.apk");
const FOREIGN_SIG: &str = include_str!("../../../shared/fixtures/apk-update/SHA256SUMS.foreign.sig");
/// TEST ONLY: the public half of the fixtures' key. The agent's own code knows only `UPDATE_PUBKEY`.
const TEST_PUBKEY: &str = include_str!("../../../shared/fixtures/apk-update/TEST-ONLY-updater.key.pub");
const TAURI_CONF: &str = include_str!("../../src-tauri/tauri.conf.json");

fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// Serves `files` (path -> bytes) over HTTP on a free port; returns the base URL.
async fn fake_release(files: Vec<(&'static str, Vec<u8>)>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let files: Arc<HashMap<String, Vec<u8>>> = Arc::new(files.into_iter().map(|(p, b)| (p.to_string(), b)).collect());
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else { return };
            let files = files.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 4096];
                let n = socket.read(&mut buf).await.unwrap_or(0);
                let request = String::from_utf8_lossy(&buf[..n]).to_string();
                let path = request.split_whitespace().nth(1).unwrap_or("/").to_string();
                // T48.1: `/moved/...` is the old address of a repository that moved: a redirect to the file.
                if let Some(rest) = path.strip_prefix("/moved") {
                    let head = format!("HTTP/1.1 301 Moved\r\nLocation: {rest}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                    let _ = socket.write_all(head.as_bytes()).await;
                    return;
                }
                let (status, body) = match files.get(&path) {
                    Some(b) => (200, b.clone()),
                    None => (404, Vec::new()),
                };
                let head = format!("HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = socket.write_all(head.as_bytes()).await;
                let _ = socket.write_all(&body).await;
            });
        }
    });
    base
}

fn release_files(sums: &str, sig: &str, apk: &[u8]) -> Vec<(&'static str, Vec<u8>)> {
    vec![("/SHA256SUMS.txt", sums.as_bytes().to_vec()), ("/SHA256SUMS.txt.sig", sig.as_bytes().to_vec()), ("/Aisana-9.9.0.apk", apk.to_vec())]
}

fn old_release_files() -> Vec<(&'static str, Vec<u8>)> {
    vec![("/SHA256SUMS.txt", OLD_SUMS.as_bytes().to_vec()), ("/SHA256SUMS.txt.sig", OLD_SIG.as_bytes().to_vec()), ("/Decka-9.9.0.apk", OLD_APK.to_vec())]
}

/// The release key refuses both test sets: a set signed with the test key never passes the agent's own check.
#[tokio::test]
async fn the_release_key_refuses_the_test_signed_sets() {
    assert_ne!(TEST_PUBKEY.trim(), UPDATE_PUBKEY);
    for (sums, sig) in [(SUMS, SIG), (OLD_SUMS, OLD_SIG)] {
        assert_eq!(apk_update::verify_sums_with(TEST_PUBKEY, sums, sig), Ok(()), "signed with the test key");
        assert_eq!(apk_update::verify_sums(sums, sig), Err(ApkError::BadSignature), "the release key refuses it");
    }
    let dir = tempfile::tempdir().unwrap();
    for files in [release_files(SUMS, SIG, APK), old_release_files()] {
        let base = fake_release(files).await;
        assert_eq!(apk_update::prepare(&base, "9.9.0", dir.path(), UPDATE_PUBKEY).await, Err(ApkError::BadSignature));
    }
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

/// The test key lives only in the fixtures: no source of the agent names it.
#[test]
fn no_agent_source_knows_the_test_key() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let key = TEST_PUBKEY.trim();
    let mut stack = vec![root.join("src"), root.join("../src-tauri/src")];
    let mut seen = 0;
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                seen += 1;
                assert!(!std::fs::read_to_string(&path).unwrap().contains(key), "{} names the test key", path.display());
            }
        }
    }
    assert!(seen > 10, "the sources were found");
}

/// A release under the old name: its list is signed, but it names no `Aisana-<version>.apk`, so nothing is taken.
#[tokio::test]
async fn a_release_under_the_old_name_offers_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let base = fake_release(old_release_files()).await;
    assert_eq!(apk_update::prepare(&base, "9.9.0", dir.path(), TEST_PUBKEY).await, Err(ApkError::NoEntry));
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

/// T48.1: the files of a release are fetched through the redirect of a repository that moved.
#[tokio::test]
async fn the_phone_app_is_fetched_through_a_redirect() {
    let dir = tempfile::tempdir().unwrap();
    let base = fake_release(release_files(SUMS, SIG, APK)).await;
    let update = apk_update::prepare(&format!("{base}/moved"), "9.9.0", dir.path(), TEST_PUBKEY).await.expect("followed and checked");
    assert_eq!(std::fs::read(&update.path).unwrap(), APK);
}

#[test]
fn the_built_in_key_is_the_one_of_the_updater_config() {
    let conf: serde_json::Value = serde_json::from_str(TAURI_CONF).unwrap();
    assert_eq!(conf["plugins"]["updater"]["pubkey"].as_str(), Some(UPDATE_PUBKEY));
}

/// T38.G: a release of the PC only has no line for the APK. Nothing is downloaded and nothing is left behind.
#[tokio::test]
async fn a_release_without_a_phone_app_offers_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let base = fake_release(release_files(SUMS, SIG, APK)).await;
    // The signed list names only Aisana-9.9.0.apk: for 9.9.1 there is no entry.
    assert_eq!(apk_update::prepare(&base, "9.9.1", dir.path(), TEST_PUBKEY).await, Err(ApkError::NoEntry));
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn the_signature_of_the_sums_file_is_checked() {
    assert_eq!(apk_update::verify_sums_with(TEST_PUBKEY, SUMS, SIG), Ok(()));
    let tampered = SUMS.replacen('0', "1", 1);
    assert_eq!(apk_update::verify_sums_with(TEST_PUBKEY, &tampered, SIG), Err(ApkError::BadSignature), "a changed file");
    assert_eq!(apk_update::verify_sums_with(TEST_PUBKEY, SUMS, FOREIGN_SIG), Err(ApkError::BadSignature), "a signature of another key");
    assert_eq!(apk_update::verify_sums_with(TEST_PUBKEY, SUMS, "not a signature"), Err(ApkError::BadSignature));
    assert_eq!(apk_update::verify_sums_with(TEST_PUBKEY, SUMS, ""), Err(ApkError::BadSignature));
}

#[test]
fn the_apk_line_is_read_from_the_sums() {
    assert_eq!(apk_update::parse_sums(SUMS, "Aisana-9.9.0.apk"), Some(hex(APK)));
    assert_eq!(apk_update::parse_sums(SUMS, "Aisana-9.9.1.apk"), None);
    assert_eq!(apk_update::parse_sums(OLD_SUMS, "Decka-9.9.0.apk"), Some(hex(OLD_APK)), "the old prefix");
    assert_eq!(apk_update::parse_sums(OLD_SUMS, "Aisana-9.9.0.apk"), None);
    assert_eq!(apk_update::parse_sums("zz  Decka-9.9.0.apk\n", "Decka-9.9.0.apk"), None, "a short or non-hex hash");
}

#[tokio::test]
async fn a_good_release_is_stored_and_its_pieces_rebuild_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let base = fake_release(release_files(SUMS, SIG, APK)).await;
    let update = apk_update::prepare(&base, "9.9.0", dir.path(), TEST_PUBKEY).await.expect("signed and matching");
    assert_eq!((update.size, update.sha256.as_str()), (APK.len() as u64, hex(APK).as_str()));
    assert!(dir.path().join("Aisana-9.9.0.apk").exists());
    assert!(!dir.path().join("Aisana-9.9.0.apk.part").exists());

    // The pieces a phone asks for, one by one, give the same bytes and the same SHA-256.
    let mut rebuilt = Vec::new();
    let mut offset = 0u64;
    while offset < update.size {
        let piece = apk_update::read_chunk(&update, offset).expect("inside the file");
        assert!(piece.len() <= CHUNK);
        rebuilt.extend_from_slice(&piece);
        offset += CHUNK as u64;
    }
    assert_eq!(rebuilt, APK);
    assert_eq!(hex(&rebuilt), update.sha256);
    assert!(apk_update::read_chunk(&update, 1).is_none(), "not a multiple of 3000");
    assert!(apk_update::read_chunk(&update, update.size).is_none(), "past the end");
}

#[tokio::test]
async fn an_apk_that_does_not_match_is_refused_and_leaves_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut changed = APK.to_vec();
    changed[100] ^= 0xFF;
    let base = fake_release(release_files(SUMS, SIG, &changed)).await;
    assert_eq!(apk_update::prepare(&base, "9.9.0", dir.path(), TEST_PUBKEY).await, Err(ApkError::HashMismatch));
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0, "no APK and no partial file");
}

#[tokio::test]
async fn a_release_with_a_foreign_or_missing_signature_is_refused_before_any_download() {
    let dir = tempfile::tempdir().unwrap();
    let foreign = fake_release(release_files(SUMS, FOREIGN_SIG, APK)).await;
    assert_eq!(apk_update::prepare(&foreign, "9.9.0", dir.path(), TEST_PUBKEY).await, Err(ApkError::BadSignature));
    let unsigned = fake_release(vec![("/SHA256SUMS.txt", SUMS.as_bytes().to_vec()), ("/Aisana-9.9.0.apk", APK.to_vec())]).await;
    assert_eq!(apk_update::prepare(&unsigned, "9.9.0", dir.path(), TEST_PUBKEY).await, Err(ApkError::Network));
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

/// T38.3: the sums file and its signature are read no further than 64 KB, also when the server names no length and
/// never stops sending.
#[tokio::test]
async fn an_oversized_sums_file_or_signature_is_refused_while_it_comes() {
    let dir = tempfile::tempdir().unwrap();
    let long = "x".repeat(64 * 1024 + 1);
    for files in [release_files(&long, SIG, APK), release_files(SUMS, &long, APK)] {
        let base = fake_release(files).await;
        assert_eq!(apk_update::prepare(&base, "9.9.0", dir.path(), TEST_PUBKEY).await, Err(ApkError::TooBig));
    }
    // Under the limit the text is read and then judged by its signature.
    let base = fake_release(release_files(&"x".repeat(64 * 1024), SIG, APK)).await;
    assert_eq!(apk_update::prepare(&base, "9.9.0", dir.path(), TEST_PUBKEY).await, Err(ApkError::BadSignature));

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endless = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        let Ok((mut socket, _)) = listener.accept().await else { return };
        let mut buf = vec![0u8; 4096];
        let _ = socket.read(&mut buf).await;
        let _ = socket.write_all(b"HTTP/1.1 200 X\r\nConnection: close\r\n\r\n").await;
        while socket.write_all(&[b'x'; 4096]).await.is_ok() {}
    });
    let answer = tokio::time::timeout(std::time::Duration::from_secs(20), apk_update::prepare(&endless, "9.9.0", dir.path(), TEST_PUBKEY)).await;
    assert_eq!(answer.expect("it does not wait for the end"), Err(ApkError::TooBig));
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn one_download_per_device_at_a_time() {
    let mut gate = DownloadGate::default();
    assert!(gate.allow("dev1", "usb", 1_000));
    assert!(gate.allow("dev1", "usb", 2_000), "the same connection goes on");
    assert!(!gate.allow("dev1", "lan", 3_000), "a second connection of the same device waits");
    assert!(gate.allow("dev2", "lan", 3_000), "another device is independent");
    assert!(gate.allow("dev1", "lan", 2_000 + 15_000), "the first one has been silent for 15 s");
    gate.release("dev2", "lan");
    assert!(gate.allow("dev2", "usb", 3_001), "a finished connection frees its place");
}

#[tokio::test]
async fn the_agent_offers_only_a_verified_apk_and_serves_it_in_pieces() {
    let dir = tempfile::tempdir().unwrap();
    let agent = Agent::start(AgentOptions { bind_override: Some("127.0.0.1".to_string()), config_dir: Some(dir.path().to_path_buf()), client_dist: None, port_override: Some(0), runner: Arc::new(DryRunner), fixed_pair_code: None }).await.unwrap();
    assert!(matches!(agent.apk_chunk("dev", "c1", 0), Err(ApkGetError::NoUpdate)));
    assert_eq!(agent.store().get("update"), serde_json::Value::Null);

    let foreign = fake_release(release_files(SUMS, FOREIGN_SIG, APK)).await;
    assert!(!agent.prepare_app_update(&foreign, "9.9.0", TEST_PUBKEY).await);
    assert_eq!(agent.store().get("update"), serde_json::Value::Null, "nothing is offered after a failed check");

    let good = fake_release(release_files(SUMS, SIG, APK)).await;
    assert!(agent.prepare_app_update(&good, "9.9.0", TEST_PUBKEY).await);
    let section = agent.store().get("update");
    assert_eq!(section["app"]["version"], "9.9.0");
    assert_eq!(section["app"]["size"], APK.len() as u64);
    assert_eq!(section["app"]["sha256"], hex(APK));

    let Ok(ServerMsg::ApkChunk { offset, data, total, sha256 }) = agent.apk_chunk("dev", "c1", 3000) else { panic!("a chunk") };
    assert_eq!((offset, total, sha256.as_str()), (3000, APK.len() as u64, hex(APK).as_str()));
    use base64::Engine as _;
    assert_eq!(base64::engine::general_purpose::STANDARD.decode(data).unwrap(), &APK[3000..6000]);
    assert!(matches!(agent.apk_chunk("dev", "c1", 100), Err(ApkGetError::BadOffset)));
    assert!(matches!(agent.apk_chunk("dev", "c1", 9000), Err(ApkGetError::BadOffset)));
    assert!(matches!(agent.apk_chunk("dev", "c2", 0), Err(ApkGetError::Busy)), "a second connection of the same device");
    agent.apk_release("dev", "c1");
    assert!(agent.apk_chunk("dev", "c2", 0).is_ok());
}
