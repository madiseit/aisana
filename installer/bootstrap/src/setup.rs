//! T59.2: unpacking the embedded NSIS installer, running it silently and measuring it; the journal of the shell.

use crate::logic::{installed, text, Meter};
use crate::sys::{written_bytes, WinRegistry};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The NSIS installer of this build (`AISANA_NSIS_PAYLOAD` at build time).
static PAYLOAD: &[u8] = include_bytes!(env!("AISANA_PAYLOAD_FILE"));
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The bytes `installed_bytes` counts once NSIS has finished (measured at build time).
const EXPECTED: &str = env!("AISANA_INSTALL_BYTES_BUILT");
/// At most 10 percentages a second.
const TICK: Duration = Duration::from_millis(100);
/// The program inside the folder of the installation (`${MAINBINARYNAME}`).
pub const PROGRAM: &str = "aisana-agent.exe";
/// The same program up to 0.93.1; an update may find it running.
const OLD_PROGRAM: &str = "decka-agent.exe";

pub fn log_path() -> PathBuf {
    std::env::temp_dir().join("aisana-setup.log")
}

pub fn log(line: &str) {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(log_path()) {
        let _ = writeln!(f, "[{secs}] {line}");
    }
}

/// The folder of the program: the one NSIS recorded, else where a per-user installation goes.
pub fn install_dir() -> PathBuf {
    installed(&WinRegistry).map(|i| PathBuf::from(i.dir)).unwrap_or_else(|| {
        let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
        local.join("Aisana")
    })
}

/// What NSIS puts there and `build.rs` measured: the files at the top, `client\` and `ai\manifest.json`. The rest of
/// the folder (the voice package, logs) is data and is not counted.
pub fn installed_bytes(dir: &Path) -> u64 {
    let len = |p: &Path| fs::metadata(p).map_or(0, |m| m.len());
    let top: u64 = fs::read_dir(dir)
        .map(|rd| rd.flatten().filter_map(|e| e.metadata().ok().filter(|m| m.is_file()).map(|m| m.len())).sum())
        .unwrap_or(0);
    top + tree_bytes(&dir.join("client")) + len(&dir.join("ai").join("manifest.json"))
}

fn tree_bytes(dir: &Path) -> u64 {
    fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| match e.metadata() {
                    Ok(m) if m.is_dir() => tree_bytes(&e.path()),
                    Ok(m) => m.len(),
                    Err(_) => 0,
                })
                .sum()
        })
        .unwrap_or(0)
}

fn temp_dir() -> PathBuf {
    std::env::temp_dir().join(format!("aisana-setup-{VERSION}"))
}

/// Writes the NSIS installer into `%TEMP%\aisana-setup-<v>\`.
fn unpack() -> std::io::Result<PathBuf> {
    let dir = temp_dir();
    fs::create_dir_all(&dir)?;
    let exe = dir.join(format!("Aisana-{VERSION}-nsis.exe"));
    fs::write(&exe, PAYLOAD)?;
    Ok(exe)
}

fn clean_up() {
    for _ in 0..20 {
        if fs::remove_dir_all(temp_dir()).is_ok() || !temp_dir().exists() {
            return;
        }
        std::thread::sleep(Duration::from_millis(250)); // NSIS is still letting its file go
    }
    log("the temporary folder stayed");
}

/// The silent installation; `progress` gets each new percentage. `Ok(())` or the text for `setup_done.error`.
/// `mode`: `"install"` or `"update"` (`logic::mode`), it decides the shortcuts (`logic::nsis_args`).
pub fn install(lang: &str, mode: &str, mut progress: impl FnMut(u8)) -> Result<(), String> {
    let result = run(lang, mode, &mut progress);
    clean_up();
    result
}

fn run(lang: &str, mode: &str, progress: &mut dyn FnMut(u8)) -> Result<(), String> {
    let start_failed = |what: &str, e: std::io::Error| {
        log(&format!("{what}: {e}"));
        text(lang, "setup.error_start").to_string()
    };
    let exe = unpack().map_err(|e| start_failed("unpacking failed", e))?;
    let dir = install_dir();
    let expected: u64 = EXPECTED.parse().unwrap_or(1);
    let mut meter = Meter::new(expected, installed_bytes(&dir));
    log(&format!("install {VERSION} into {} (expected {expected} bytes)", dir.display()));
    // An update while Aisana runs: NSIS's own closing of it ends the silent installation with code 2.
    for program in [PROGRAM, OLD_PROGRAM] {
        let c = crate::sys::close_program(&dir.join(program));
        if c.closed > 0 {
            log(&format!("closed {} running process(es) of {program}", c.closed));
        }
        if !c.forced.is_empty() {
            log(&format!("still running after {} ms, ended by force: {:?}", crate::logic::EXIT_WAIT_MS, c.forced));
        }
    }
    let args = crate::logic::nsis_args(mode);
    let mut last = None;
    let code = crate::logic::run_with_retry::<String>(
        |attempt| {
            log(&format!("{mode}: NSIS {} (attempt {attempt})", args.join(" ")));
            let mut child: Child = Command::new(&exe).args(args).spawn().map_err(|e| start_failed("NSIS did not start", e))?;
            let status: ExitStatus = loop {
                match child.try_wait() {
                    Ok(Some(status)) => break status,
                    Ok(None) => {}
                    Err(e) => {
                        log(&format!("waiting for NSIS failed: {e}"));
                        break child.wait().map_err(|e| start_failed("NSIS was lost", e))?;
                    }
                }
                // The folder can appear only once NSIS has started.
                let pct = meter.update(installed_bytes(&dir), written_bytes(&child));
                if last != Some(pct) {
                    last = Some(pct);
                    progress(pct);
                }
                std::thread::sleep(TICK);
            };
            let code = status.code().unwrap_or(-1);
            log(&format!("NSIS exited with {code}"));
            Ok(code)
        },
        || {
            log(&format!("NSIS code {}: one more run in {} ms", crate::logic::NSIS_BUSY, crate::logic::NSIS_RETRY_MS));
            std::thread::sleep(Duration::from_millis(crate::logic::NSIS_RETRY_MS));
        },
    )?;
    if code == 0 {
        progress(meter.finish());
        Ok(())
    } else {
        Err(text(lang, "setup.error_exit").replace("{code}", &code.to_string()))
    }
}

/// No WebView2: the NSIS installer in its usual window, then the shell ends.
pub fn install_plain() {
    match unpack() {
        Ok(exe) => match Command::new(&exe).status() {
            Ok(s) => log(&format!("no WebView2: NSIS with its own window exited with {:?}", s.code())),
            Err(e) => log(&format!("no WebView2: NSIS did not start: {e}")),
        },
        Err(e) => log(&format!("no WebView2: unpacking failed: {e}")),
    }
    clean_up();
}
