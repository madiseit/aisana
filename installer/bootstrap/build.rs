//! T59.2: the NSIS installer of the build is embedded (`AISANA_NSIS_PAYLOAD`), the size of its files after the
//! installation is known for the percentage (`AISANA_INSTALL_BYTES`, else measured next to the payload), and the page of
//! the window is `../ui/dist` when the second agent's screens are built, else `stub/`.

use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-env-changed=AISANA_NSIS_PAYLOAD");
    println!("cargo:rerun-if-env-changed=AISANA_INSTALL_BYTES");
    println!("cargo:rerun-if-changed=stub");
    println!("cargo:rerun-if-changed=../ui/dist");

    let given = std::env::var("AISANA_NSIS_PAYLOAD").ok().filter(|p| !p.trim().is_empty());
    let release = std::env::var("PROFILE").as_deref() == Ok("release");
    let (payload, stub) = match given {
        Some(p) => {
            let p = PathBuf::from(p.trim());
            (fs::canonicalize(&p).unwrap_or_else(|_| fail(&format!("AISANA_NSIS_PAYLOAD: {} does not exist", p.display()))), false)
        }
        // The release build of the shell (`npm run release:agent`) must embed the real installer.
        None if release => fail("AISANA_NSIS_PAYLOAD is not set: give the path of the NSIS installer to embed, e.g. target\\release\\bundle\\nsis\\Aisana_0.90.0_x64-setup.exe"),
        // Tests and debug builds: an empty payload, so `cargo test -p aisana-setup` needs no variables.
        None => {
            println!("cargo:warning=AISANA_NSIS_PAYLOAD is not set: an empty stub payload is embedded (not for release)");
            let p = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("stub-payload.exe");
            fs::write(&p, b"").unwrap_or_else(|e| fail(&format!("could not write the stub payload: {e}")));
            (p, true)
        }
    };
    println!("cargo:rerun-if-changed={}", payload.display());
    println!("cargo:rustc-env=AISANA_PAYLOAD_FILE={}", payload.display());

    let bytes = match std::env::var("AISANA_INSTALL_BYTES") {
        Ok(v) => v.trim().parse::<u64>().unwrap_or_else(|_| fail("AISANA_INSTALL_BYTES must be a number of bytes")),
        Err(_) if stub => 1,
        Err(_) => measure(&payload).unwrap_or_else(|| {
            fail("AISANA_INSTALL_BYTES is not set and the built program is not next to the payload (target\\release\\aisana-agent.exe, client\\, ai\\manifest.json)")
        }),
    };
    println!("cargo:rustc-env=AISANA_INSTALL_BYTES_BUILT={bytes}");

    copy_frontend();
    tauri_build::build();
}

fn fail(msg: &str) -> ! {
    eprintln!("error: {msg}");
    panic!("{msg}");
}

/// What NSIS puts into the folder of the program: the exe, the page of the phone and the list of the voice package
/// (the files `src/setup.rs::installed_bytes` counts), from `target\release` next to `bundle\nsis\<payload>`.
fn measure(payload: &Path) -> Option<u64> {
    let release = payload.parent()?.parent()?.parent()?;
    let exe = fs::metadata(release.join("aisana-agent.exe")).ok()?.len();
    let manifest = fs::metadata(release.join("ai").join("manifest.json")).ok()?.len();
    let client = dir_size(&release.join("client"))?;
    Some(exe + manifest + client)
}

fn dir_size(dir: &Path) -> Option<u64> {
    let mut total = 0;
    for e in fs::read_dir(dir).ok()? {
        let e = e.ok()?;
        let m = e.metadata().ok()?;
        total += if m.is_dir() { dir_size(&e.path())? } else { m.len() };
    }
    Some(total)
}

/// `frontend/` (not in git) is the copy `tauri.conf.json` serves.
fn copy_frontend() {
    let here = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let ui = here.join("..").join("ui").join("dist");
    let src = if ui.join("index.html").is_file() { ui } else { here.join("stub") };
    let dst = here.join("frontend");
    let _ = fs::remove_dir_all(&dst);
    copy_dir(&src, &dst).unwrap_or_else(|e| fail(&format!("could not copy the page of the window from {}: {e}", src.display())));
}

fn copy_dir(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for e in fs::read_dir(src)? {
        let e = e?;
        let to = dst.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_dir(&e.path(), &to)?;
        } else {
            fs::copy(e.path(), to)?;
        }
    }
    Ok(())
}
