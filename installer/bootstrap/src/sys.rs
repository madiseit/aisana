//! T59.2: the few Windows calls of the shell, declared here so that it needs no crate beyond Tauri.

use crate::logic::{Registry, Root};
use std::ffi::c_void;

#[link(name = "kernel32")]
extern "system" {
    fn GetUserDefaultUILanguage() -> u16;
    fn GetProcessIoCounters(process: *mut c_void, counters: *mut IoCounters) -> i32;
    fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> *mut c_void;
    fn Process32FirstW(snapshot: *mut c_void, entry: *mut ProcessEntry) -> i32;
    fn Process32NextW(snapshot: *mut c_void, entry: *mut ProcessEntry) -> i32;
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
    fn QueryFullProcessImageNameW(process: *mut c_void, flags: u32, name: *mut u16, len: *mut u32) -> i32;
    fn TerminateProcess(process: *mut c_void, code: u32) -> i32;
    fn WaitForSingleObject(handle: *mut c_void, ms: u32) -> u32;
    fn CloseHandle(handle: *mut c_void) -> i32;
}

#[repr(C)]
struct ProcessEntry {
    size: u32,
    usage: u32,
    pid: u32,
    heap: usize,
    module: u32,
    threads: u32,
    parent: u32,
    priority: i32,
    flags: u32,
    exe: [u16; 260],
}

const TH32CS_SNAPPROCESS: u32 = 0x2;
const PROCESS_TERMINATE: u32 = 0x1;
const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
const SYNCHRONIZE: u32 = 0x10_0000;
const INVALID_HANDLE: isize = -1;

const WAIT_TIMEOUT: u32 = 0x102;

/// T60.F: open handles to the processes whose image lies in the folder of the installation; a handle keeps its PID
/// from being reused while the shell waits.
struct FolderProcs(Vec<(u32, String, *mut c_void)>);

impl crate::logic::Processes for FolderProcs {
    fn alive(&mut self, pid: u32) -> bool {
        self.0.iter().any(|(p, _, h)| *p == pid && unsafe { WaitForSingleObject(*h, 0) } == WAIT_TIMEOUT)
    }
    fn kill(&mut self, pid: u32) {
        if let Some((_, _, h)) = self.0.iter().find(|(p, _, _)| *p == pid) {
            unsafe {
                TerminateProcess(*h, 1);
                WaitForSingleObject(*h, 2000);
            }
        }
    }
    fn sleep(&mut self, ms: u64) {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
}

impl Drop for FolderProcs {
    fn drop(&mut self) {
        for (_, _, h) in &self.0 {
            unsafe {
                CloseHandle(*h);
            }
        }
    }
}

fn folder_procs(dir: &str) -> FolderProcs {
    let me = std::process::id();
    let mut pids = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap as isize == INVALID_HANDLE || snap.is_null() {
            return FolderProcs(vec![]);
        }
        let mut e: ProcessEntry = std::mem::zeroed();
        e.size = std::mem::size_of::<ProcessEntry>() as u32;
        let mut ok = Process32FirstW(snap, &mut e);
        while ok != 0 {
            if e.pid != me && e.pid != 0 {
                pids.push(e.pid);
            }
            ok = Process32NextW(snap, &mut e);
        }
        CloseHandle(snap);
    }
    let mut found = Vec::new();
    for pid in pids {
        unsafe {
            let h = OpenProcess(PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE, 0, pid);
            if h.is_null() {
                continue;
            }
            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            let path = if QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len) != 0 {
                String::from_utf16_lossy(&buf[..len as usize]).to_lowercase()
            } else {
                String::new()
            };
            // Only what runs from the folder being installed into, never a process found by its name alone.
            if path.starts_with(dir) {
                found.push((pid, path, h));
            } else {
                CloseHandle(h);
            }
        }
    }
    FolderProcs(found)
}

/// What `close_program` did.
pub struct Closed {
    /// Copies of the program it ended.
    pub closed: usize,
    /// Processes of the folder still running after `EXIT_WAIT_MS`, ended by force.
    pub forced: Vec<u32>,
}

/// Ends the installed Aisana (`exe`), then waits by PID up to 10 s for every process of its folder to exit and ends
/// the ones still running. The silent NSIS installer aborts (code 2) when a file of the program is still in use.
pub fn close_program(exe: &std::path::Path) -> Closed {
    use crate::logic::{wait_for_exit, EXIT_WAIT_MS};
    let want = exe.to_string_lossy().to_lowercase();
    let dir = match exe.parent() {
        Some(d) => format!("{}\\", d.to_string_lossy().to_lowercase().trim_end_matches('\\')),
        None => return Closed { closed: 0, forced: vec![] },
    };
    let mut procs = folder_procs(&dir);
    let mut closed = 0;
    for (_, path, h) in &procs.0 {
        if *path == want && unsafe { TerminateProcess(*h, 0) } != 0 {
            closed += 1;
        }
    }
    let pids: Vec<u32> = procs.0.iter().map(|(p, _, _)| *p).collect();
    let forced = wait_for_exit(&mut procs, &pids, EXIT_WAIT_MS);
    Closed { closed, forced }
}

#[link(name = "user32")]
extern "system" {
    fn FlashWindowEx(info: *const FlashInfo) -> i32;
}

#[repr(C)]
struct FlashInfo {
    size: u32,
    hwnd: *mut c_void,
    flags: u32,
    count: u32,
    timeout: u32,
}

const FLASHW_TRAY: u32 = 0x2;
const FLASHW_TIMERNOFG: u32 = 0xC;

/// T60.F: the taskbar button flashes until the window is brought forward; the focus is not taken.
pub fn flash_taskbar(hwnd: *mut c_void) {
    let info = FlashInfo { size: std::mem::size_of::<FlashInfo>() as u32, hwnd, flags: FLASHW_TRAY | FLASHW_TIMERNOFG, count: 0, timeout: 0 };
    unsafe {
        FlashWindowEx(&info);
    }
}

#[link(name = "advapi32")]
extern "system" {
    fn RegGetValueW(key: isize, sub_key: *const u16, value: *const u16, flags: u32, kind: *mut u32, data: *mut c_void, len: *mut u32) -> i32;
}

#[repr(C)]
#[derive(Default)]
struct IoCounters {
    read_ops: u64,
    write_ops: u64,
    other_ops: u64,
    read_bytes: u64,
    write_bytes: u64,
    other_bytes: u64,
}

const HKEY_CURRENT_USER: isize = 0x8000_0001u32 as i32 as isize;
const HKEY_LOCAL_MACHINE: isize = 0x8000_0002u32 as i32 as isize;
const RRF_RT_REG_SZ: u32 = 0x2;
const RRF_RT_REG_EXPAND_SZ: u32 = 0x4;
const RRF_NOEXPAND: u32 = 0x1000_0000;

pub fn ui_language() -> u16 {
    unsafe { GetUserDefaultUILanguage() }
}

/// What the process has written so far (files of the installation, mostly).
pub fn written_bytes(process: &std::process::Child) -> u64 {
    use std::os::windows::io::AsRawHandle;
    let mut c = IoCounters::default();
    if unsafe { GetProcessIoCounters(process.as_raw_handle(), &mut c) } != 0 {
        c.write_bytes
    } else {
        0
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub struct WinRegistry;

impl Registry for WinRegistry {
    fn string(&self, root: Root, key: &str, value: &str) -> Option<String> {
        let hkey = match root {
            Root::CurrentUser => HKEY_CURRENT_USER,
            Root::LocalMachine => HKEY_LOCAL_MACHINE,
        };
        let (key, value) = (wide(key), wide(value));
        let value_ptr = if value.len() == 1 { std::ptr::null() } else { value.as_ptr() };
        let flags = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND;
        let mut len = 0u32;
        let rc = unsafe { RegGetValueW(hkey, key.as_ptr(), value_ptr, flags, std::ptr::null_mut(), std::ptr::null_mut(), &mut len) };
        if rc != 0 || len == 0 {
            return None;
        }
        let mut buf = vec![0u16; (len as usize).div_ceil(2)];
        let rc = unsafe { RegGetValueW(hkey, key.as_ptr(), value_ptr, flags, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut len) };
        if rc != 0 {
            return None;
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..end]))
    }
}
