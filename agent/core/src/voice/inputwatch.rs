//! T73.13: tells the person's input from ours while a screen task runs, with low-level mouse and keyboard hooks that
//! live only for that time. Our own input carries [`OWN`] in `dwExtraInfo`. Of everything else one thing is kept:
//! that there was input. Which key was pressed is not read, not kept and not logged. A mouse that only shakes (no
//! farther than [`SLACK`] pixels from where it rested) is not input.

/// The mark in `dwExtraInfo` of every mouse and keyboard event Aisana sends.
pub const OWN: usize = 0x4149_5341;

/// How far a mouse may be from where it rested and still only shake.
pub const SLACK: i32 = 2;

/// Whether an event is the person's. `moved_to`: where a plain move of the mouse goes; `None` for a key, a button or the
/// wheel. A move counts once it is farther than [`SLACK`] from `rest`, and the mouse then rests there.
fn counts(own: bool, moved_to: Option<(i32, i32)>, rest: &mut (i32, i32)) -> bool {
    if own {
        return false;
    }
    let Some(to) = moved_to else { return true };
    let far = (to.0 - rest.0).abs() > SLACK || (to.1 - rest.1).abs() > SLACK;
    if far {
        *rest = to;
    }
    far
}

#[cfg(windows)]
mod win {
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
    use std::sync::{mpsc, Mutex};

    use windows::Win32::Foundation::{LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, GetCursorPos, GetMessageW, PeekMessageW, PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx, KBDLLHOOKSTRUCT, MSG,
        MSLLHOOKSTRUCT, PM_NOREMOVE, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_MOUSEMOVE, WM_QUIT,
    };

    use super::{counts, OWN};

    /// Goes up with every input of the person while somebody watches.
    static SEEN: AtomicU64 = AtomicU64::new(0);
    /// Watchers whose hooks are in place.
    static HOOKED: AtomicUsize = AtomicUsize::new(0);
    /// The time of the last input of the session when the last watch ended.
    static LEFT: AtomicU64 = AtomicU64::new(u64::MAX);
    static REST: Mutex<(i32, i32)> = Mutex::new((0, 0));

    /// The time of the last input of the session, ours too.
    fn last_input() -> u64 {
        let mut info = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        // SAFETY: a plain query into a struct of our own.
        if unsafe { GetLastInputInfo(&mut info) }.as_bool() {
            u64::from(info.dwTime)
        } else {
            0
        }
    }

    fn seen(own: bool, moved_to: Option<(i32, i32)>) {
        let mut rest = REST.lock().unwrap_or_else(|e| e.into_inner());
        if counts(own, moved_to, &mut rest) {
            SEEN.fetch_add(1, Ordering::SeqCst);
        }
    }

    unsafe extern "system" fn keyboard(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 {
            // SAFETY: for WH_KEYBOARD_LL `lparam` points to a KBDLLHOOKSTRUCT that is valid during the call. Only our
            // mark is read from it, never the key.
            let own = unsafe { (*(lparam.0 as *const KBDLLHOOKSTRUCT)).dwExtraInfo } == OWN;
            seen(own, None);
        }
        // SAFETY: passes the event on.
        unsafe { CallNextHookEx(None, code, wparam, lparam) }
    }

    unsafe extern "system" fn mouse(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 {
            // SAFETY: for WH_MOUSE_LL `lparam` points to a MSLLHOOKSTRUCT that is valid during the call.
            let info = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
            seen(info.dwExtraInfo == OWN, (wparam.0 as u32 == WM_MOUSEMOVE).then_some((info.pt.x, info.pt.y)));
        }
        // SAFETY: passes the event on.
        unsafe { CallNextHookEx(None, code, wparam, lparam) }
    }

    /// Our own `SetCursorPos` goes there: said before the call, so that the mouse rests where we put it.
    pub fn own_cursor(x: i32, y: i32) {
        *REST.lock().unwrap_or_else(|e| e.into_inner()) = (x, y);
    }

    /// The hooks are in place until this is dropped.
    pub struct Watching(Option<u32>);

    /// Starts the watch; when the hooks cannot be set, [`mark`] stays the time of the last input of any kind.
    pub fn watch() -> Watching {
        // What happened since the last watch was not seen: any input then counts.
        if last_input() != LEFT.load(Ordering::SeqCst) {
            SEEN.fetch_add(1, Ordering::SeqCst);
        }
        let mut at = POINT::default();
        // SAFETY: a plain query.
        if unsafe { GetCursorPos(&mut at) }.is_ok() {
            own_cursor(at.x, at.y);
        }
        let (tx, rx) = mpsc::channel();
        let started = std::thread::Builder::new().name("input-watch".into()).spawn(move || {
            let mut msg = MSG::default();
            // SAFETY: creates the message queue of this thread before anyone posts to it.
            let _ = unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE) };
            // SAFETY: a low-level hook needs no module handle; the procedures are plain functions.
            let (keys, moves) = unsafe { (SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), None, 0), SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), None, 0)) };
            let both = keys.is_ok() && moves.is_ok();
            // SAFETY: a plain query.
            let _ = tx.send(both.then(|| unsafe { GetCurrentThreadId() }));
            // SAFETY: the loop ends on WM_QUIT; the hooks are removed by the thread that set them.
            unsafe {
                while both && GetMessageW(&mut msg, None, 0, 0).0 > 0 {}
                for hook in [keys, moves].into_iter().flatten() {
                    let _ = UnhookWindowsHookEx(hook);
                }
            }
        });
        let thread = started.ok().and_then(|_| rx.recv().ok().flatten());
        if thread.is_some() {
            HOOKED.fetch_add(1, Ordering::SeqCst);
        } else {
            tracing::warn!("voice: the person's input cannot be told from ours, any input pauses a task");
        }
        Watching(thread)
    }

    impl Drop for Watching {
        fn drop(&mut self) {
            if let Some(thread) = self.0 {
                HOOKED.fetch_sub(1, Ordering::SeqCst);
                LEFT.store(last_input(), Ordering::SeqCst);
                // SAFETY: asks the message loop of our own thread to end.
                let _ = unsafe { PostThreadMessageW(thread, WM_QUIT, WPARAM(0), LPARAM(0)) };
            }
        }
    }

    /// Changes with the person's input while somebody watches; else with any input of the session.
    pub fn mark() -> u64 {
        if HOOKED.load(Ordering::SeqCst) > 0 {
            SEEN.load(Ordering::SeqCst)
        } else {
            last_input()
        }
    }
}

#[cfg(windows)]
pub use win::{mark, own_cursor, watch, Watching};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t7313_a_shaking_mouse_is_not_the_persons_input() {
        let mut rest = (100, 100);
        for to in [(101, 100), (99, 101), (102, 98), (100, 100)] {
            assert!(!counts(false, Some(to), &mut rest), "{to:?}");
        }
        assert_eq!(rest, (100, 100));
        // A slow drift in one direction is a move, and the mouse then rests at the new place.
        assert!(!counts(false, Some((102, 100)), &mut rest));
        assert!(counts(false, Some((103, 100)), &mut rest));
        assert_eq!(rest, (103, 100));
        assert!(!counts(false, Some((104, 101)), &mut rest));
    }

    #[test]
    fn t7313_a_key_or_a_button_of_the_person_counts_and_ours_never_does() {
        let mut rest = (0, 0);
        assert!(counts(false, None, &mut rest));
        assert!(!counts(true, None, &mut rest));
        assert!(!counts(true, Some((500, 500)), &mut rest));
        assert_eq!(rest, (0, 0));
    }
}
