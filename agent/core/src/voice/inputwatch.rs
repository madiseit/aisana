//! T73.13: tells the person's input from ours while a screen task runs, with low-level mouse and keyboard hooks that
//! live only for that time. Our own input carries [`OWN`] in `dwExtraInfo`. Of everything else one thing is kept:
//! that there was input. Which key was pressed is not read, not kept and not logged. A mouse that only shakes (no
//! farther than [`SLACK`] pixels from where it rested) is not input. Windows removes a slow hook without a word and
//! gives it no input while a window of an administrator is in front, so the hooks are checked against the time of the
//! last input of the session: input they did not see is the person's (not sure means pause).

/// The mark in `dwExtraInfo` of every mouse and keyboard event Aisana sends.
pub const OWN: usize = 0x4149_5341;

/// How far a mouse may be from where it rested and still only shake.
pub const SLACK: i32 = 2;

/// How far the last input of the session may be ahead of the last event the hooks saw: the clock of the session moves in
/// steps of up to 16 ms.
const LAG_MS: i32 = 50;

/// Whether the session had input the hooks did not see. Both times are tick counts in ms, which wrap.
fn missed(last: u32, heard: u32) -> bool {
    last.wrapping_sub(heard) as i32 > LAG_MS
}

/// Whether an event is the person's. `moved_to`: where a plain move of the mouse goes; `None` for a key, a button or the
/// wheel. A move counts once it is farther than [`SLACK`] from `rest`, and the mouse then rests there. Our own move
/// takes the resting place with it, in the order of the events.
fn counts(own: bool, moved_to: Option<(i32, i32)>, rest: &mut (i32, i32)) -> bool {
    if own {
        if let Some(to) = moved_to {
            *rest = to;
        }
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
    use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
    use std::sync::{mpsc, Mutex};
    use std::time::Duration;

    use windows::Win32::Foundation::{LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, GetCursorPos, GetMessageW, PeekMessageW, PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx, KBDLLHOOKSTRUCT, MSG,
        MSLLHOOKSTRUCT, PM_NOREMOVE, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_MOUSEMOVE, WM_QUIT,
    };

    use super::{counts, missed, OWN};

    /// How long a hook that is only late is waited for, before its input is taken for unseen.
    const LATE: Duration = Duration::from_millis(100);

    /// When a hook last saw an event, ours too: the tick count at the call.
    static HEARD: AtomicU32 = AtomicU32::new(0);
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

    /// The tick count now.
    fn ticks() -> u32 {
        // SAFETY: a plain query.
        unsafe { GetTickCount() }
    }

    fn seen(own: bool, moved_to: Option<(i32, i32)>) {
        HEARD.store(ticks(), Ordering::SeqCst);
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

    /// The mouse rests there: where it was when the watch began, or where a `SetCursorPos` of ours has put it (that
    /// call reaches no hook).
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
            HEARD.store(ticks(), Ordering::SeqCst);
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

    /// Whether the hooks are in place, so that our own input does not move [`mark`].
    pub fn live() -> bool {
        HOOKED.load(Ordering::SeqCst) > 0
    }

    /// Changes with the person's input while somebody watches; else with any input of the session.
    pub fn mark() -> u64 {
        if !live() {
            return last_input();
        }
        let last = last_input() as u32;
        if missed(last, HEARD.load(Ordering::SeqCst)) {
            std::thread::sleep(LATE);
            if missed(last, HEARD.load(Ordering::SeqCst)) {
                HEARD.store(last, Ordering::SeqCst);
                SEEN.fetch_add(1, Ordering::SeqCst);
            }
        }
        SEEN.load(Ordering::SeqCst)
    }

    /// Live checks on a desktop nobody is using: another process sends unmarked input.
    #[cfg(test)]
    mod live_tests {
        use super::*;
        use windows::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_QUIT};

        /// Shift down and up with no mark, from a process of its own.
        fn foreign_key() {
            let script = "Add-Type -Name K -Namespace T -MemberDefinition '[DllImport(\"user32.dll\")] public static extern void keybd_event(byte k, byte s, uint f, System.UIntPtr e);'; [T.K]::keybd_event(0x10,0,0,[UIntPtr]::Zero); [T.K]::keybd_event(0x10,0,2,[UIntPtr]::Zero)";
            let status = std::process::Command::new("powershell.exe").args(["-NoProfile", "-Command", script]).status().unwrap();
            assert!(status.success());
        }

        #[test]
        #[ignore = "sends real input: run by hand on an idle desktop with -- --ignored --test-threads=1"]
        fn t7313_live_foreign_input_moves_the_mark_with_and_without_hooks() {
            let watching = watch();
            assert!(live());
            for n in 0..5 {
                let before = mark();
                foreign_key();
                std::thread::sleep(Duration::from_millis(200));
                assert_ne!(mark(), before, "hooks alive, try {n}");
            }
            // The hooks are taken away behind the back of the watch, as Windows does with a slow one.
            let thread = watching.0.expect("hooks");
            // SAFETY: ends the message loop of our own thread, which removes its hooks.
            unsafe { PostThreadMessageW(thread, WM_QUIT, WPARAM(0), LPARAM(0)) }.unwrap();
            std::thread::sleep(Duration::from_millis(300));
            assert!(live(), "the watch does not know");
            for n in 0..5 {
                let before = mark();
                foreign_key();
                std::thread::sleep(Duration::from_millis(200));
                assert_ne!(mark(), before, "hooks gone, try {n}");
            }
        }
    }
}

#[cfg(windows)]
pub use win::{live, mark, own_cursor, watch, Watching};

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
        assert_eq!(rest, (0, 0));
        assert!(!counts(true, Some((500, 500)), &mut rest));
        // Our own move takes the resting place along: a shake there is not the person's.
        assert_eq!(rest, (500, 500));
        assert!(!counts(false, Some((501, 499)), &mut rest));
    }

    #[test]
    fn t7313_input_the_hooks_did_not_see_is_missed() {
        // Seen at the call, a little after the event; our clock may be a step ahead.
        assert!(!missed(1000, 1001));
        assert!(!missed(1000, 1000));
        assert!(!missed(1050, 1000));
        assert!(missed(1051, 1000));
        // The tick count wraps after 49 days.
        assert!(missed(100, u32::MAX - 100));
        assert!(!missed(u32::MAX - 100, 100));
    }
}
