//! Whether the screen of this session is locked. Windows is asked each time - at each look of the clock and before
//! each step (T75.6); when it does not say, the screen counts as locked.

#[cfg(windows)]
pub fn locked() -> bool {
    locked_by(flags())
}

#[cfg(not(windows))]
pub fn locked() -> bool {
    false
}

/// `SessionFlags` of Windows: 1 is unlocked, 0 locked, -1 unknown; `None`: Windows did not answer.
pub fn locked_by(flags: Option<i32>) -> bool {
    flags != Some(1)
}

#[cfg(windows)]
fn flags() -> Option<i32> {
    use windows::core::PWSTR;
    use windows::Win32::System::RemoteDesktop::{WTSFreeMemory, WTSQuerySessionInformationW, WTSSessionInfoEx, WTSINFOEXW, WTS_CURRENT_SESSION};

    let (mut buffer, mut bytes) = (PWSTR::null(), 0u32);
    // SAFETY: the buffer is allocated by the call and freed below; it is read only when it is large enough.
    unsafe {
        WTSQuerySessionInformationW(None, WTS_CURRENT_SESSION, WTSSessionInfoEx, &mut buffer, &mut bytes).ok()?;
        let info = buffer.0.cast::<WTSINFOEXW>();
        let flags = (bytes as usize >= std::mem::size_of::<WTSINFOEXW>() && (*info).Level == 1).then(|| (*info).Data.WTSInfoExLevel1.SessionFlags);
        WTSFreeMemory(buffer.0.cast());
        flags
    }
}
