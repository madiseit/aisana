//! T73.14: the one place that brings a window to the front. Windows gives the foreground to the process of the last input,
//! so just before the call an empty mouse move of our own is sent (never Alt: in a foreign window it opens the menu). This
//! is done only for a request of the person and only just after it: once they have typed or clicked, the window stays
//! behind (T73.18: also when the request is older than [`FRESH`] or nothing is known of it, since keys typed into a window
//! that comes forward on its own go to it). A window that does not come forward flashes its button on the taskbar.

use std::time::Duration;

/// How long after a request a window is still brought forward for it.
pub const FRESH: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// Just after a request, and nothing was pressed since: the window comes forward.
    Bring,
    /// The person has typed or clicked since their request: the window stays where it is.
    Stay,
    /// No request to speak of: the plain call, as far as Windows allows it.
    Plain,
}

/// `request`: the count of presses when the person's request ended, and how long ago that was.
pub fn way(request: Option<(u64, Duration)>, pressed: u64) -> Way {
    match request {
        Some((then, age)) if age <= FRESH => {
            if pressed == then {
                Way::Bring
            } else {
                Way::Stay
            }
        }
        _ => Way::Plain,
    }
}

#[cfg(windows)]
mod win {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows::Win32::UI::Input::KeyboardAndMouse::{SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_MOVE, MOUSEINPUT};
    use windows::Win32::UI::WindowsAndMessaging::{
        FlashWindowEx, GetForegroundWindow, GetWindowThreadProcessId, IsIconic, IsWindow, SetForegroundWindow, ShowWindow, FLASHWINFO, FLASHW_TIMERNOFG, FLASHW_TRAY, SW_RESTORE,
    };

    use super::{way, Way, FRESH};
    use crate::voice::inputwatch;

    struct Request {
        /// Counts the person's presses while the request is fresh.
        _watch: inputwatch::Watching,
        then: u64,
        since: Instant,
    }

    static REQUEST: Mutex<Option<Request>> = Mutex::new(None);

    fn request() -> std::sync::MutexGuard<'static, Option<Request>> {
        REQUEST.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The person's request has just ended: the words arrived, or a "yes" was pressed.
    pub fn asked() {
        let watch = inputwatch::presses();
        // Without the hooks it cannot be told whether the person went on to type: the plain call then.
        if !watch.hooked() {
            *request() = None;
            return;
        }
        let since = Instant::now();
        *request() = Some(Request { _watch: watch, then: inputwatch::pressed(), since });
        // The hooks do not stay for longer than the request is fresh.
        let _ = std::thread::Builder::new().name("front-request".into()).spawn(move || {
            std::thread::sleep(FRESH + Duration::from_secs(1));
            let mut held = request();
            if held.as_ref().is_some_and(|r| r.since == since) {
                *held = None;
            }
        });
    }

    /// Moves the mouse by nothing: this process has then had the last input.
    fn nudge() {
        let input = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: 0, dwFlags: MOUSEEVENTF_MOVE, time: 0, dwExtraInfo: inputwatch::OWN } } };
        inputwatch::before_ours();
        // SAFETY: one fully set INPUT and its size. A refusal (a window of an administrator in front) changes nothing.
        let _ = unsafe { SendInput(&[input], std::mem::size_of::<INPUT>() as i32) };
    }

    fn flash(hwnd: HWND) {
        let info = FLASHWINFO { cbSize: std::mem::size_of::<FLASHWINFO>() as u32, hwnd, dwFlags: FLASHW_TRAY | FLASHW_TIMERNOFG, uCount: 0, dwTimeout: 0 };
        // SAFETY: a filled struct that lives for the call.
        let _ = unsafe { FlashWindowEx(&info) };
    }

    /// Brings `window` to the front, restoring it when minimised. `false`: it is gone, or it stayed behind. `allowed`: what
    /// else must still hold, looked at again right before the switch.
    pub fn bring(window: isize, allowed: &dyn Fn() -> bool) -> bool {
        let hwnd = HWND(window as *mut core::ffi::c_void);
        // SAFETY: plain queries of a window handle.
        let (there, iconic) = unsafe { (IsWindow(Some(hwnd)).as_bool(), IsIconic(hwnd).as_bool()) };
        if !there {
            return false;
        }
        // SAFETY: a plain query.
        let in_front = || unsafe { GetForegroundWindow() } == hwnd;
        if in_front() && !iconic {
            return true;
        }
        let may = || {
            let way = way(request().as_ref().map(|r| (r.then, r.since.elapsed())), inputwatch::pressed());
            if way != Way::Bring {
                tracing::info!("front: the window stays behind: {way:?}");
            }
            way == Way::Bring && allowed()
        };
        if !may() {
            flash(hwnd);
            return false;
        }
        nudge();
        // SAFETY: Win32 calls on a handle checked above; the input queues are detached again before returning.
        unsafe {
            if iconic {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            let (fore, me) = (GetWindowThreadProcessId(GetForegroundWindow(), None), GetCurrentThreadId());
            let attached = fore != 0 && fore != me && AttachThreadInput(me, fore, true).as_bool();
            // T73.18: the last look, right before the switch.
            if may() {
                let _ = SetForegroundWindow(hwnd);
            }
            if attached {
                let _ = AttachThreadInput(me, fore, false);
            }
        }
        // What Windows says is not enough: the window has to be there.
        for _ in 0..10 {
            if in_front() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        flash(hwnd);
        false
    }
}

#[cfg(windows)]
pub use win::{asked, bring};

#[cfg(not(windows))]
pub fn asked() {}
#[cfg(not(windows))]
pub fn bring(_: isize, _: &dyn Fn() -> bool) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t7314_a_window_comes_forward_only_just_after_a_request_and_before_the_person_presses_anything() {
        let second = Duration::from_secs(1);
        assert_eq!(way(Some((3, second)), 3), Way::Bring);
        assert_eq!(way(Some((3, FRESH)), 3), Way::Bring);
        assert_eq!(way(Some((3, second)), 4), Way::Stay, "they typed or clicked since");
        assert_eq!(way(Some((3, FRESH + second)), 3), Way::Plain);
        assert_eq!(way(None, 3), Way::Plain);
    }
}
