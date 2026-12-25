//! T73.15: a program that draws itself with WebView2 (WhatsApp) shows its content in a top-level window of
//! `msedgewebview2.exe` that lies over its own empty frame. Such a window is read together with the frame, and no other
//! window of WebView2 ever is.

const WEBVIEW: &str = "msedgewebview2.exe";
/// The frame of a window ends a few invisible pixels outside what is seen.
const TOLERANCE: i32 = 8;

/// A process: its id, the file name of its exe and when it was created.
type Process = (u32, String, u64);

/// Left, top, right, bottom.
type Frame = (i32, i32, i32, i32);

/// `chain`: the process of the window first, then its parents. The window is content of `host` when the first process
/// of the chain that is not WebView2 is that very process. A parent younger than its child is a reused number.
fn hosted_by(chain: &[Process], host: &Process) -> bool {
    let mut child: Option<u64> = None;
    for (i, (pid, exe, created)) in chain.iter().enumerate() {
        if child.is_some_and(|c| *created > c) {
            return false;
        }
        if !exe.eq_ignore_ascii_case(WEBVIEW) {
            return i > 0 && *pid == host.0 && *created == host.2;
        }
        child = Some(*created);
    }
    false
}

fn inside(window: Frame, front: Frame) -> bool {
    window.2 > window.0
        && window.3 > window.1
        && window.0 >= front.0 - TOLERANCE
        && window.1 >= front.1 - TOLERANCE
        && window.2 <= front.2 + TOLERANCE
        && window.3 <= front.3 + TOLERANCE
}

/// The windows that hold what the window `front` shows, besides itself.
#[cfg(windows)]
pub fn content_windows(front: u64) -> Vec<u64> {
    win::content_windows(front)
}

#[cfg(not(windows))]
pub fn content_windows(_: u64) -> Vec<u64> {
    Vec::new()
}

#[cfg(windows)]
mod win {
    use windows::core::{BOOL, PWSTR};
    use windows::Win32::Foundation::{CloseHandle, FILETIME, HWND, LPARAM, RECT};
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
    use windows::Win32::System::Threading::{GetProcessTimes, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible};

    use super::{hosted_by, inside, Frame, Process, WEBVIEW};

    fn process(pid: u32) -> Option<Process> {
        if pid == 0 {
            return None;
        }
        // SAFETY: the handle is closed here; the buffers outlive the calls and `len` holds the size in characters.
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buffer = [0u16; 1024];
            let mut len = buffer.len() as u32;
            let named = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buffer.as_mut_ptr()), &mut len);
            let [mut created, mut ended, mut kernel, mut user] = [FILETIME::default(); 4];
            let timed = GetProcessTimes(handle, &mut created, &mut ended, &mut kernel, &mut user);
            let _ = CloseHandle(handle);
            named.ok()?;
            timed.ok()?;
            let path = String::from_utf16_lossy(&buffer[..len as usize]);
            let name = path.rsplit(['\\', '/']).next().unwrap_or_default().to_string();
            Some((pid, name, u64::from(created.dwHighDateTime) << 32 | u64::from(created.dwLowDateTime)))
        }
    }

    /// The process and its parents, up to the first that is not WebView2.
    fn chain(first: Process) -> Vec<Process> {
        let mut out = vec![first];
        let Ok(mut system) = sysinfo::System::new() else { return out };
        for _ in 0..6 {
            let Some((pid, exe, _)) = out.last() else { break };
            if !exe.eq_ignore_ascii_case(WEBVIEW) {
                break;
            }
            let at = sysinfo::Pid::from_u32(*pid);
            system.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[at]), true);
            let Some(parent) = system.process(at).and_then(|p| p.parent()).and_then(|p| process(p.as_u32())) else { break };
            out.push(parent);
        }
        out
    }

    fn frame(hwnd: HWND) -> Option<Frame> {
        let mut r = RECT::default();
        // SAFETY: `r` lives for the call.
        unsafe { GetWindowRect(hwnd, &mut r) }.ok()?;
        Some((r.left, r.top, r.right, r.bottom))
    }

    fn pid_of(hwnd: HWND) -> u32 {
        let mut pid = 0;
        // SAFETY: a plain query; a stale handle leaves the pid at 0.
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        pid
    }

    fn cloaked(hwnd: HWND) -> bool {
        let mut cloaked = 0u32;
        // SAFETY: `cloaked` outlives the call and is the size the attribute needs.
        let told = unsafe { DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut _, 4) };
        // Not told: it counts as hidden.
        told.is_err() || cloaked != 0
    }

    pub fn content_windows(front: u64) -> Vec<u64> {
        unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> BOOL {
            // SAFETY: `lparam` is the address of the Vec below, which lives until EnumWindows returns.
            let list = unsafe { &mut *(lparam.0 as *mut Vec<HWND>) };
            if unsafe { IsWindowVisible(hwnd) }.as_bool() {
                list.push(hwnd);
            }
            BOOL(1)
        }
        let at = HWND(front as usize as *mut core::ffi::c_void);
        let (Some(host), Some(around)) = (process(pid_of(at)), frame(at)) else { return Vec::new() };
        if host.1.eq_ignore_ascii_case(WEBVIEW) {
            return Vec::new();
        }
        let mut windows: Vec<HWND> = Vec::new();
        // SAFETY: the callback only uses the Vec during the call.
        let _ = unsafe { EnumWindows(Some(visit), LPARAM(&mut windows as *mut Vec<HWND> as isize)) };
        windows
            .into_iter()
            .filter(|w| w.0 != at.0 && !cloaked(*w) && frame(*w).is_some_and(|f| inside(f, around)))
            .filter(|w| process(pid_of(*w)).is_some_and(|p| p.1.eq_ignore_ascii_case(WEBVIEW) && hosted_by(&chain(p), &host)))
            .map(|w| w.0 as usize as u64)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// By hand: AISANA_HWND=<handle> of an open WhatsApp. Numbers only, no names and no texts.
    #[test]
    #[ignore]
    #[cfg(windows)]
    fn t7315_live_counts_of_a_window() {
        let front: u64 = std::env::var("AISANA_HWND").unwrap().parse().unwrap();
        let buttons = |s: &crate::voice::ui_snapshot::Snapshot| (s.elements.len(), s.elements.iter().filter(|e| e.role == "button").count(), s.elements.iter().filter(|e| e.role == "edit").count());
        println!("content windows: {}", content_windows(front).len());
        let start = std::time::Instant::now();
        println!("elements, buttons, fields: {:?} in {:?}", crate::voice::ui_snapshot::window(Some(front as isize)).map(|s| buttons(&s)), start.elapsed());
    }

    fn p(pid: u32, exe: &str, created: u64) -> Process {
        (pid, exe.to_string(), created)
    }

    #[test]
    fn t7315_only_the_webview_of_the_front_program_is_its_content() {
        let host = p(10, "WhatsApp.Root.exe", 100);
        assert!(hosted_by(&[p(20, WEBVIEW, 200), host.clone()], &host));
        assert!(hosted_by(&[p(30, "MSEdgeWebView2.exe", 300), p(20, WEBVIEW, 200), host.clone()], &host));
        // A foreign program's WebView2, also one that the front program (the shell) has started.
        assert!(!hosted_by(&[p(20, WEBVIEW, 200), p(11, "Teams.exe", 150)], &host));
        let shell = p(4, "explorer.exe", 50);
        assert!(!hosted_by(&[p(20, WEBVIEW, 200), p(11, "Teams.exe", 150), shell.clone()], &shell));
        // The number of the front program was given to a process after the window's: another one, not its parent.
        assert!(!hosted_by(&[p(20, WEBVIEW, 200), p(10, "WhatsApp.Root.exe", 250)], &p(10, "WhatsApp.Root.exe", 250)));
        assert!(!hosted_by(&[p(20, WEBVIEW, 200), p(10, "WhatsApp.Root.exe", 90)], &host));
        // No parent told, and a window that is not of WebView2 at all.
        assert!(!hosted_by(&[p(20, WEBVIEW, 200)], &host));
        assert!(!hosted_by(std::slice::from_ref(&host), &host));
    }

    #[test]
    fn t7315_content_lies_inside_the_front_window() {
        let front = (0, 0, 1000, 800);
        assert!(inside((0, 32, 1000, 800), front));
        assert!(inside((-7, -7, 1007, 807), front));
        assert!(!inside((-200, 0, 800, 800), front));
        assert!(!inside((0, 0, 1200, 800), front));
        assert!(!inside((10, 10, 10, 10), front));
    }
}
