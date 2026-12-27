//! Whether the screen of this session is locked (`WTSRegisterSessionNotification`). The watcher is started the first time
//! it is asked - that is, only once there is a schedule that can fire - and then stays.

#[cfg(windows)]
pub fn locked() -> bool {
    win::locked()
}

#[cfg(not(windows))]
pub fn locked() -> bool {
    false
}

#[cfg(windows)]
mod win {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Once;

    use windows::core::{w, PWSTR};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::RemoteDesktop::{WTSFreeMemory, WTSQuerySessionInformationW, WTSRegisterSessionNotification, WTSSessionInfoEx, NOTIFY_FOR_THIS_SESSION, WTSINFOEXW, WTS_CURRENT_SESSION};
    use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW, HWND_MESSAGE, MSG, WINDOW_EX_STYLE, WINDOW_STYLE, WM_WTSSESSION_CHANGE, WNDCLASSW, WTS_SESSION_LOCK, WTS_SESSION_UNLOCK};

    static LOCKED: AtomicBool = AtomicBool::new(false);
    static STARTED: Once = Once::new();

    pub fn locked() -> bool {
        STARTED.call_once(|| {
            LOCKED.store(locked_now(), Ordering::SeqCst);
            let _ = std::thread::Builder::new().name("aisana-session".into()).spawn(watch);
        });
        LOCKED.load(Ordering::SeqCst)
    }

    /// The state at the start: the notifications tell only the changes.
    fn locked_now() -> bool {
        let (mut buffer, mut bytes) = (PWSTR::null(), 0u32);
        // SAFETY: the buffer is allocated by the call and freed below; it is read only when it is large enough.
        unsafe {
            if WTSQuerySessionInformationW(None, WTS_CURRENT_SESSION, WTSSessionInfoEx, &mut buffer, &mut bytes).is_err() {
                return false;
            }
            let info = buffer.0.cast::<WTSINFOEXW>();
            // SessionFlags: 0 = locked, 1 = unlocked (WTS_SESSIONSTATE_*).
            let locked = bytes as usize >= std::mem::size_of::<WTSINFOEXW>() && (*info).Level == 1 && (*info).Data.WTSInfoExLevel1.SessionFlags == 0;
            WTSFreeMemory(buffer.0.cast());
            locked
        }
    }

    unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if msg == WM_WTSSESSION_CHANGE {
            match wparam.0 as u32 {
                WTS_SESSION_LOCK => LOCKED.store(true, Ordering::SeqCst),
                WTS_SESSION_UNLOCK => LOCKED.store(false, Ordering::SeqCst),
                _ => {}
            }
        }
        // SAFETY: the arguments are the ones Windows gave.
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    /// A window that only listens, on a thread of its own.
    fn watch() {
        // SAFETY: plain Win32 calls on this thread; the class and the window live as long as the process.
        unsafe {
            let Ok(module) = GetModuleHandleW(None) else { return };
            let class = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: module.into(), lpszClassName: w!("AisanaSession"), ..Default::default() };
            RegisterClassW(&class);
            let Ok(hwnd) = CreateWindowExW(WINDOW_EX_STYLE(0), w!("AisanaSession"), w!(""), WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(module.into()), None) else { return };
            if WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION).is_err() {
                tracing::warn!("automations: the lock of the screen cannot be watched");
                return;
            }
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                DispatchMessageW(&msg);
            }
        }
    }
}
