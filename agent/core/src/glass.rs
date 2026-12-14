//! The cut of the glass windows (T26.F.3): the acrylic of the island and the tray panel (Tauri `set_effects`, T60.F,
//! `backdrop`) fills the whole window, so the window is cut to the rounded panel with a window region.

/// Cuts the window to a rounded rectangle (physical pixels from the top-left corner of the window); `None` removes the cut.
pub fn set_region(hwnd: isize, rect: Option<(i32, i32, i32, i32)>, radius: i32) {
    #[cfg(windows)]
    win::set_region(hwnd, rect, radius);
    #[cfg(not(windows))]
    let _ = (hwnd, rect, radius);
}

#[cfg(windows)]
mod win {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Gdi::{CreateRoundRectRgn, SetWindowRgn};

    pub fn set_region(hwnd: isize, rect: Option<(i32, i32, i32, i32)>, radius: i32) {
        let hwnd = HWND(hwnd as *mut _);
        // SAFETY: the region is handed to the window, which owns it from then on.
        unsafe {
            match rect {
                Some((x, y, w, h)) => {
                    let rgn = CreateRoundRectRgn(x, y, x + w + 1, y + h + 1, radius * 2, radius * 2);
                    SetWindowRgn(hwnd, Some(rgn), true);
                }
                None => {
                    SetWindowRgn(hwnd, None, true);
                }
            }
        }
    }
}
