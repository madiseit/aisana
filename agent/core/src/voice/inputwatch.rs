//! T73.13: tells the person's input from ours while a screen task runs, with low-level mouse and keyboard hooks that
//! live only for that time. Our own input carries [`OWN`] in `dwExtraInfo`. Of everything else one thing is kept:
//! that there was input (and, for T73.14, how many keys and buttons went down). Which key was pressed is not read, not kept and not logged. A mouse that only shakes (no
//! farther than [`SLACK`] pixels from where it rested) is not input. Windows removes a slow hook without a word and
//! gives it no input while a window of an administrator is in front, so the hooks are checked against the time of the
//! last input of the session: input they did not see is the person's (not sure means pause).
//!
//! T73.19: one exception. Windows moves that time by itself when Explorer opens a window of a folder. For 2 seconds after
//! a folder or a file of ours is opened, unseen input is not the person's when the hooks prove they are alive: they hear
//! an empty move of our own, the pointer rests where they left it and the window in front is none of an administrator.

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

/// How long after a folder or a file of ours is opened Windows may move the time of the last input by itself.
const OPENING_MS: u32 = 2000;

/// T73.19: whether input the hooks did not see may be Windows itself: stamped after our own open (`opened`, a tick count),
/// no more than 2 seconds ago, and `proof` says the hooks are alive and nothing speaks of the person. Else it is theirs.
pub(crate) fn windows_itself(opened: Option<u32>, now: u32, last: u32, proof: impl FnOnce() -> bool) -> bool {
    opened.is_some_and(|at| now.wrapping_sub(at) <= OPENING_MS && last.wrapping_sub(at) as i32 >= 0) && proof()
}

/// Whether a message of a hook is a key or a button going down: what "typing or clicking" is (the wheel and a move are not).
fn is_press(message: u32) -> bool {
    // WM_KEYDOWN, WM_SYSKEYDOWN; the left, right, middle and side buttons.
    matches!(message, 0x100 | 0x104 | 0x201 | 0x204 | 0x207 | 0x20B)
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

/// T73.20: commands of a phrase that are pressing keys of ours just now.
static AS_OURS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// While this is held the keys of the actions carry our mark: a command of a phrase must not stop the one after it.
pub struct AsOurs(());

pub fn as_ours() -> AsOurs {
    AS_OURS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    AsOurs(())
}

pub fn sending_as_ours() -> bool {
    AS_OURS.load(std::sync::atomic::Ordering::SeqCst) > 0
}

impl Drop for AsOurs {
    fn drop(&mut self) {
        AS_OURS.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

#[cfg(windows)]
mod win {
    use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
    use std::sync::{mpsc, Mutex};
    use std::time::Duration;

    use windows::Win32::Foundation::{CloseHandle, HANDLE, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::System::Threading::{GetCurrentThreadId, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, SendInput, INPUT, INPUT_0, INPUT_MOUSE, LASTINPUTINFO, MOUSEEVENTF_MOVE, MOUSEINPUT};
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, GetCursorPos, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId, PeekMessageW, PostThreadMessageW, SetWindowsHookExW,
        UnhookWindowsHookEx, KBDLLHOOKSTRUCT, MSG, MSLLHOOKSTRUCT, PM_NOREMOVE, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_MOUSEMOVE, WM_QUIT,
    };

    use super::{counts, is_press, missed, windows_itself, OPENING_MS, OWN, SLACK};

    /// T73.19: moves of ours the mouse hook has heard; one more after an empty move proves the hook alive.
    static PROBED: AtomicU64 = AtomicU64::new(0);
    /// The tick count when a folder or a file of ours was last opened; `u64::MAX`: never.
    static OPENED: AtomicU64 = AtomicU64::new(u64::MAX);
    /// One judgement of unseen input at a time.
    static JUDGING: Mutex<()> = Mutex::new(());

    /// How long a hook that is only late is waited for, before its input is taken for unseen.
    const LATE: Duration = Duration::from_millis(100);

    /// When a hook last saw an event, ours too: the tick count at the call.
    static HEARD: AtomicU32 = AtomicU32::new(0);
    /// Goes up with every input of the person while somebody watches.
    static SEEN: AtomicU64 = AtomicU64::new(0);
    /// Watchers whose hooks are in place.
    static HOOKED: AtomicUsize = AtomicUsize::new(0);
    /// Goes up with every key or button the person presses while there are hooks.
    static PRESSED: AtomicU64 = AtomicU64::new(0);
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
            if !own && is_press(wparam.0 as u32) {
                PRESSED.fetch_add(1, Ordering::SeqCst);
            }
        }
        // SAFETY: passes the event on.
        unsafe { CallNextHookEx(None, code, wparam, lparam) }
    }

    unsafe extern "system" fn mouse(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 {
            // SAFETY: for WH_MOUSE_LL `lparam` points to a MSLLHOOKSTRUCT that is valid during the call.
            let info = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
            let own = info.dwExtraInfo == OWN;
            seen(own, (wparam.0 as u32 == WM_MOUSEMOVE).then_some((info.pt.x, info.pt.y)));
            if own && wparam.0 as u32 == WM_MOUSEMOVE {
                PROBED.fetch_add(1, Ordering::SeqCst);
            }
            if !own && is_press(wparam.0 as u32) {
                PRESSED.fetch_add(1, Ordering::SeqCst);
            }
        }
        // SAFETY: passes the event on.
        unsafe { CallNextHookEx(None, code, wparam, lparam) }
    }

    /// The mouse rests there: where it was when the watch began, or where a `SetCursorPos` of ours has put it (that
    /// call reaches no hook).
    pub fn own_cursor(x: i32, y: i32) {
        *REST.lock().unwrap_or_else(|e| e.into_inner()) = (x, y);
    }

    /// The hooks are in place until this is dropped. The second field: whether this watch makes [`mark`] tell the
    /// person's input from ours.
    pub struct Watching(Option<u32>, bool);

    impl Watching {
        /// Whether the hooks could be set.
        pub fn hooked(&self) -> bool {
            self.0.is_some()
        }
    }

    /// How many keys and buttons the person has pressed, as far as hooks were there to see.
    pub fn pressed() -> u64 {
        PRESSED.load(Ordering::SeqCst)
    }

    /// T73.14: hooks that only count the person's presses: [`live`] and [`mark`] stay as they are.
    pub fn presses() -> Watching {
        Watching(hooks(), false)
    }

    /// Starts the watch; when the hooks cannot be set, [`mark`] stays the time of the last input of any kind.
    pub fn watch() -> Watching {
        if live() {
            // T73.20: a watch inside another one (a task inside a phrase) leaves what the first one has seen as it is.
            mark();
        } else {
            // What happened since the last watch was not seen: any input then counts.
            if last_input() != LEFT.load(Ordering::SeqCst) {
                SEEN.fetch_add(1, Ordering::SeqCst);
            }
            let mut at = POINT::default();
            // SAFETY: a plain query.
            if unsafe { GetCursorPos(&mut at) }.is_ok() {
                own_cursor(at.x, at.y);
            }
        }
        let thread = hooks();
        if thread.is_some() {
            HEARD.store(ticks(), Ordering::SeqCst);
            HOOKED.fetch_add(1, Ordering::SeqCst);
        } else {
            tracing::warn!("voice: the person's input cannot be told from ours, any input pauses a task");
        }
        Watching(thread, true)
    }

    /// Sets both hooks on a thread of their own; its id, or `None` when they could not be set.
    fn hooks() -> Option<u32> {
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
        started.ok().and_then(|_| rx.recv().ok().flatten())
    }

    impl Drop for Watching {
        fn drop(&mut self) {
            if let Some(thread) = self.0 {
                if self.1 {
                    HOOKED.fetch_sub(1, Ordering::SeqCst);
                    LEFT.store(last_input(), Ordering::SeqCst);
                }
                // SAFETY: asks the message loop of our own thread to end.
                let _ = unsafe { PostThreadMessageW(thread, WM_QUIT, WPARAM(0), LPARAM(0)) };
            }
        }
    }

    /// Whether the hooks are in place, so that our own input does not move [`mark`].
    pub fn live() -> bool {
        HOOKED.load(Ordering::SeqCst) > 0
    }

    /// T73.15: called just before every input of ours. An event the hooks skipped must be found now: once our own event
    /// reaches them, they look up to date again.
    pub fn before_ours() {
        if live() {
            mark();
        }
    }

    /// Changes with the person's input while somebody watches; else with any input of the session.
    pub fn mark() -> u64 {
        if !live() {
            return last_input();
        }
        let _one = JUDGING.lock().unwrap_or_else(|e| e.into_inner());
        let last = last_input() as u32;
        if missed(last, HEARD.load(Ordering::SeqCst)) {
            std::thread::sleep(LATE);
            if missed(last, HEARD.load(Ordering::SeqCst)) {
                let opened = u32::try_from(OPENED.load(Ordering::SeqCst)).ok();
                if !windows_itself(opened, ticks(), last, proven) {
                    // Read again: an empty move of ours that was not heard has moved it.
                    HEARD.store(last_input() as u32, Ordering::SeqCst);
                    SEEN.fetch_add(1, Ordering::SeqCst);
                }
            }
        }
        SEEN.load(Ordering::SeqCst)
    }

    /// T73.19: called just before a folder or a file of ours is opened. What Windows does with the time of the last input is
    /// judged while the two seconds last: the next step of a task may look only after they are over.
    pub fn opened() {
        let at = ticks();
        OPENED.store(u64::from(at), Ordering::SeqCst);
        if !live() {
            return;
        }
        let _ = std::thread::Builder::new().name("input-opening".into()).spawn(move || {
            while live() && ticks().wrapping_sub(at) < OPENING_MS {
                std::thread::sleep(Duration::from_millis(50));
                mark();
            }
        });
    }

    /// The pointer rests where the hooks left it, the window in front is one they hear, and they hear an empty move of our
    /// own now. Any doubt is `false`.
    fn proven() -> bool {
        if !rests() || !front_is_plain() {
            return false;
        }
        let before = PROBED.load(Ordering::SeqCst);
        let probe = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: 0, dwFlags: MOUSEEVENTF_MOVE, time: 0, dwExtraInfo: OWN } } };
        // SAFETY: one fully set INPUT and its size. A refusal (the secure desktop, a window of an administrator) is doubt.
        if unsafe { SendInput(&[probe], std::mem::size_of::<INPUT>() as i32) } != 1 {
            return false;
        }
        for _ in 0..10 {
            if PROBED.load(Ordering::SeqCst) != before {
                return rests() && front_is_plain();
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    }

    /// Whether the pointer is where the hooks last saw it rest: a move they did not see takes it elsewhere.
    fn rests() -> bool {
        let mut at = POINT::default();
        // SAFETY: a plain query.
        if unsafe { GetCursorPos(&mut at) }.is_err() {
            return false;
        }
        let rest = *REST.lock().unwrap_or_else(|e| e.into_inner());
        (at.x - rest.0).abs() <= SLACK && (at.y - rest.1).abs() <= SLACK
    }

    /// Whether there is a window in front and it is known not to be of a program run as administrator, to whose input
    /// the hooks are deaf.
    fn front_is_plain() -> bool {
        // SAFETY: plain queries; both handles opened here are closed; the buffer is the struct the class asks for.
        unsafe {
            let mut pid = 0;
            let window = GetForegroundWindow();
            if window.is_invalid() || GetWindowThreadProcessId(window, Some(&mut pid)) == 0 {
                return false;
            }
            let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
            let mut token = HANDLE::default();
            let opened = OpenProcessToken(process, TOKEN_QUERY, &mut token);
            let _ = CloseHandle(process);
            if opened.is_err() {
                return false;
            }
            let mut elevation = TOKEN_ELEVATION::default();
            let mut size = 0;
            let read = GetTokenInformation(token, TokenElevation, Some(std::ptr::from_mut(&mut elevation).cast()), std::mem::size_of::<TOKEN_ELEVATION>() as u32, &mut size);
            let _ = CloseHandle(token);
            read.is_ok() && elevation.TokenIsElevated == 0
        }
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

        /// Ends the hooks behind the back of the watch, as Windows does with a slow one.
        fn drop_hooks(watching: &Watching) {
            let thread = watching.0.expect("hooks");
            // SAFETY: ends the message loop of our own thread, which removes its hooks.
            unsafe { PostThreadMessageW(thread, WM_QUIT, WPARAM(0), LPARAM(0)) }.unwrap();
            std::thread::sleep(Duration::from_millis(300));
        }

        /// T73.19: Explorer opens a folder of ours and Windows moves the time of the last input: nobody's input. The window
        /// it opens stays; close it by hand.
        #[test]
        #[ignore = "opens a folder on the desktop: run by hand on an idle desktop with -- --ignored --test-threads=1 --nocapture"]
        fn t7319_live_a_folder_we_open_moves_no_mark() {
            let _watching = watch();
            for n in 0..5 {
                let (before, probes) = (mark(), PROBED.load(Ordering::SeqCst));
                let heard = HEARD.load(Ordering::SeqCst);
                opened();
                std::process::Command::new("explorer.exe").arg(["shell:Downloads", "shell:Personal"][n % 2]).status().unwrap();
                std::thread::sleep(Duration::from_millis(3000));
                println!("try {n}: empty moves {}, heard moved {} ms", PROBED.load(Ordering::SeqCst) - probes, HEARD.load(Ordering::SeqCst).wrapping_sub(heard));
                assert_eq!(mark(), before, "try {n}");
            }
        }

        /// T73.19: in the same two seconds a person's input is still theirs: heard by the hooks, or with the hooks gone.
        #[test]
        #[ignore = "sends real input: run by hand on an idle desktop with -- --ignored --test-threads=1"]
        fn t7319_live_in_the_two_seconds_foreign_input_is_still_the_persons() {
            let watching = watch();
            for n in 0..5 {
                let before = mark();
                opened();
                foreign_key();
                std::thread::sleep(Duration::from_millis(200));
                assert_ne!(mark(), before, "hooks alive, try {n}");
            }
            drop_hooks(&watching);
            for n in 0..5 {
                let before = mark();
                opened();
                foreign_key();
                std::thread::sleep(Duration::from_millis(200));
                assert_ne!(mark(), before, "hooks gone, try {n}");
            }
        }

        /// T73.15: a hook skipped the person's event, then ours arrives: the skip is seen before ours hides it.
        #[test]
        fn t7315_a_skipped_event_is_found_before_our_own_input() {
            let _watching = watch();
            assert!(live());
            let last = || {
                let mut info = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
                // SAFETY: a plain query into a struct of our own.
                unsafe { GetLastInputInfo(&mut info) }.unwrap();
                info.dwTime
            };
            let before = SEEN.load(Ordering::SeqCst);
            // The hooks last heard something a second before the last input of the session: that input was skipped.
            HEARD.store(last().wrapping_sub(1000), Ordering::SeqCst);
            before_ours();
            seen(true, None);
            assert!(SEEN.load(Ordering::SeqCst) > before);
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
pub use win::{before_ours, live, mark, opened, own_cursor, pressed, presses, watch, Watching};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t7319_unseen_input_is_windows_only_just_after_our_open_and_with_the_hooks_proven() {
        let yes = || true;
        assert!(windows_itself(Some(1000), 1500, 1200, yes));
        assert!(windows_itself(Some(1000), 3000, 1000, yes), "the last moment");
        assert!(windows_itself(Some(u32::MAX - 100), 400, 200, yes), "the tick count wraps");
        assert!(!windows_itself(Some(1000), 3001, 1200, yes), "two seconds are over");
        assert!(!windows_itself(Some(1000), 1500, 999, yes), "input from before the open");
        assert!(!windows_itself(None, 1500, 1200, yes), "nothing of ours was opened");
        assert!(!windows_itself(Some(1000), 1500, 1200, || false), "the hooks are not proven");
        assert!(!windows_itself(Some(1000), 9000, 1200, || panic!("no empty move outside the two seconds")));
    }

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
    fn t7314_typing_and_clicking_are_presses_a_move_the_wheel_and_a_release_are_not() {
        for down in [0x100, 0x104, 0x201, 0x204, 0x207, 0x20B] {
            assert!(is_press(down), "{down:#x}");
        }
        for other in [0x101, 0x105, 0x200, 0x202, 0x205, 0x20A, 0x20E] {
            assert!(!is_press(other), "{other:#x}");
        }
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
