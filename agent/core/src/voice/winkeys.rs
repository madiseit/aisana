//! The low-level keyboard hook for the double Ctrl of dictation and the release of a held chord (T54.6, DATA_MODEL.md 13.1). The hook only looks: every key goes on
//! to the program that has the focus. Keys that Aisana sends itself (`Ctrl+C` of a selection, typed text) are marked as
//! injected and are not counted. Which presses make a double Ctrl is `dictation::DoubleCtrl`.

#[cfg(windows)]
mod win {
    use std::sync::mpsc;
    use std::sync::{Arc, Mutex, OnceLock};
    use std::time::Instant;

    use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, GetMessageW, PeekMessageW, PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx, KBDLLHOOKSTRUCT, MSG, PM_NOREMOVE,
        WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_QUIT, WM_SYSKEYDOWN, WM_SYSKEYUP,
    };

    use crate::voice::dictation::{DoubleTap, Key};
    use crate::voice::hold::HoldWatch;

    const LLKHF_INJECTED: u32 = 0x10;
    const VK_CONTROL: u32 = 0x11;
    const VK_LCONTROL: u32 = 0xA2;
    const VK_RCONTROL: u32 = 0xA3;
    const VK_SHIFT: u32 = 0x10;
    const VK_LSHIFT: u32 = 0xA0;
    const VK_RSHIFT: u32 = 0xA1;

    /// What the hook reports.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Ctrl {
        /// Ctrl pressed and released twice, quickly.
        Double,
        /// T62.F: Shift pressed and released twice, quickly (a dictation with translation).
        DoubleShift,
        /// One short Ctrl tap (the end of a dictation).
        Tap,
        /// T54.6: a chord watched for "Hold" was let go after this many ms.
        HoldUp(Held, u64),
    }

    /// T54.6: which chord was held.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Held {
        /// The voice hotkey of commands.
        Main,
        /// The chord of dictation.
        Dictate,
    }

    struct Shared {
        /// `None`: the double Ctrl is not the trigger of dictation, only held chords are watched.
        detector: Option<DoubleTap>,
        /// T62.F: None: the double Shift is not a trigger.
        shift: Option<DoubleTap>,
        holds: Vec<(Held, HoldWatch)>,
        t0: Instant,
        on: Arc<dyn Fn(Ctrl) + Send + Sync>,
    }

    /// The hook procedure has no closure: its state lives here. One hook per process.
    static SHARED: OnceLock<Mutex<Option<Shared>>> = OnceLock::new();

    unsafe extern "system" fn hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 {
            // SAFETY: for WH_KEYBOARD_LL `lparam` points to a KBDLLHOOKSTRUCT that is valid during the call.
            let info = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
            if info.flags.0 & LLKHF_INJECTED == 0 {
                let down = matches!(wparam.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
                let up = matches!(wparam.0 as u32, WM_KEYUP | WM_SYSKEYUP);
                if down || up {
                    let key = match info.vkCode {
                        VK_CONTROL | VK_LCONTROL | VK_RCONTROL => Key::Ctrl,
                        VK_SHIFT | VK_LSHIFT | VK_RSHIFT => Key::Shift,
                        _ => Key::Other,
                    };
                    let mut events = Vec::new();
                    let mut on = None;
                    if let Some(Ok(mut guard)) = SHARED.get().map(|m| m.lock()) {
                        if let Some(s) = guard.as_mut() {
                            let t = s.t0.elapsed().as_millis() as u64;
                            on = Some(s.on.clone());
                            if let Some(detector) = s.detector.as_mut() {
                                if detector.feed(key, down, t) {
                                    events.push(Ctrl::Double);
                                } else if key == Key::Ctrl && up && detector.take_tap() {
                                    events.push(Ctrl::Tap);
                                }
                            }
                            if let Some(detector) = s.shift.as_mut() {
                                if detector.feed(key, down, t) {
                                    events.push(Ctrl::DoubleShift);
                                }
                            }
                            for (which, watch) in s.holds.iter_mut() {
                                if let Some(held) = watch.feed(info.vkCode, down, t) {
                                    events.push(Ctrl::HoldUp(*which, held));
                                }
                            }
                        }
                    }
                    // The callback runs outside the lock and must not block the keyboard: it only sends a message on.
                    if let Some(on) = on {
                        for e in events {
                            on(e);
                        }
                    }
                }
            }
        }
        // SAFETY: passes the event on unchanged.
        unsafe { CallNextHookEx(None, code, wparam, lparam) }
    }

    /// The installed hook and its thread. Dropping it removes the hook.
    pub struct CtrlHook {
        thread_id: u32,
        join: Mutex<Option<std::thread::JoinHandle<()>>>,
    }

    impl CtrlHook {
        /// `double`: the double Ctrl starts dictation; `holds`: the chords whose release is reported (T54.6).
        pub fn start(double: bool, double_shift: bool, holds: Vec<(Held, HoldWatch)>, on: Arc<dyn Fn(Ctrl) + Send + Sync>) -> Result<CtrlHook, String> {
            let (id_tx, id_rx) = mpsc::channel();
            let join = std::thread::Builder::new()
                .name("aisana-ctrl-hook".into())
                .spawn(move || {
                    let mut msg = MSG::default();
                    // SAFETY: touching the queue creates it, so that the quit message is not lost.
                    let _ = unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE) };
                    *SHARED.get_or_init(|| Mutex::new(None)).lock().unwrap() = Some(Shared { detector: double.then(DoubleTap::default), shift: double_shift.then(|| DoubleTap::new(Key::Shift)), holds, t0: Instant::now(), on });
                    // SAFETY: a low-level hook needs no module handle; the procedure is a plain function.
                    let hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), None, 0) };
                    // SAFETY: a plain query.
                    let tid = unsafe { GetCurrentThreadId() };
                    match hook {
                        Ok(h) => {
                            let _ = id_tx.send(Ok(tid));
                            // The hook is called from this loop.
                            // SAFETY: `msg` is valid; 0 / -1 end the loop.
                            while unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 > 0 {}
                            // SAFETY: removes the hook installed above.
                            let _ = unsafe { UnhookWindowsHookEx(h) };
                        }
                        Err(e) => {
                            let _ = id_tx.send(Err(e.to_string()));
                        }
                    }
                    *SHARED.get_or_init(|| Mutex::new(None)).lock().unwrap() = None;
                })
                .map_err(|e| e.to_string())?;
            let thread_id = id_rx.recv().map_err(|_| "The keyboard hook did not start".to_string())??;
            Ok(CtrlHook { thread_id, join: Mutex::new(Some(join)) })
        }
    }

    impl Drop for CtrlHook {
        fn drop(&mut self) {
            // SAFETY: posts WM_QUIT to the thread that owns the loop.
            let _ = unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
            if let Some(j) = self.join.lock().unwrap().take() {
                let _ = j.join();
            }
        }
    }
}

#[cfg(windows)]
pub use win::{Ctrl, CtrlHook, Held};
