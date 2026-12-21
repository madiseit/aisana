//! M72: what the screen helper asks Windows besides the elements: the title, the focused field, keys, whether the person
//! touched the mouse or the keyboard, and a picture of a window that has no elements.

use super::screentask::Focused;
use super::ui_snapshot::Rect;

#[cfg(windows)]
pub fn title() -> String {
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW};
    let mut buf = [0u16; 256];
    // SAFETY: a plain query with a buffer of our own.
    let n = unsafe { GetWindowTextW(GetForegroundWindow(), &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

/// The focused element. When it cannot be read it counts as a password field: nothing is typed or sent without a yes.
#[cfg(windows)]
pub fn focused() -> Focused {
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation};
    let read = || {
        // SAFETY: COM on a thread of its own; every object is dropped before `CoUninitialize`.
        unsafe {
            let initialised = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let out = (|| -> Option<Focused> {
                let automation: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
                let element = automation.GetFocusedElement().ok()?;
                Some(Focused {
                    name: format!("{} {}", element.CurrentName().map(|s| s.to_string()).unwrap_or_default(), element.CurrentAutomationId().map(|s| s.to_string()).unwrap_or_default()),
                    password: element.CurrentIsPassword().ok()?.as_bool(),
                })
            })();
            if initialised {
                CoUninitialize();
            }
            out
        }
    };
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(read());
    });
    rx.recv_timeout(std::time::Duration::from_millis(500)).ok().flatten().unwrap_or(Focused { name: String::new(), password: true })
}

/// The keys of a chord like "ctrl+l" as virtual codes.
#[cfg(windows)]
fn codes(chord: &str) -> Option<Vec<u8>> {
    chord
        .split('+')
        .map(|k| {
            Some(match k {
                "ctrl" => 0x11,
                "alt" => 0x12,
                "enter" => 0x0D,
                "tab" => 0x09,
                "escape" => 0x1B,
                "backspace" => 0x08,
                "left" => 0x25,
                "up" => 0x26,
                "right" => 0x27,
                "down" => 0x28,
                "page_up" => 0x21,
                "page_down" => 0x22,
                k if k.len() == 1 => k.as_bytes()[0].to_ascii_uppercase(),
                _ => return None,
            })
        })
        .collect()
}

#[cfg(windows)]
pub fn press(chord: &str) -> Result<(), String> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{keybd_event, KEYEVENTF_KEYUP};
    let keys = codes(chord).ok_or("Unknown key")?;
    // SAFETY: plain input calls of this process.
    unsafe {
        for k in &keys {
            keybd_event(*k, 0, Default::default(), 0);
        }
        for k in keys.iter().rev() {
            keybd_event(*k, 0, KEYEVENTF_KEYUP, 0);
        }
    }
    Ok(())
}

/// The time of the last input of the session: it moves with every touch of the mouse or the keyboard.
#[cfg(windows)]
pub fn input_mark() -> u64 {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut info = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: a plain query into a struct of our own.
    if unsafe { GetLastInputInfo(&mut info) }.as_bool() {
        u64::from(info.dwTime)
    } else {
        0
    }
}

#[cfg(windows)]
pub fn esc_down() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE};
    // SAFETY: a plain query.
    (unsafe { GetAsyncKeyState(i32::from(VK_ESCAPE.0)) } as u16) & 0x8000 != 0
}

/// Only with the Screen help package: the model can then look at the picture.
#[cfg(windows)]
pub fn picture() -> Option<(String, Rect)> {
    let (_, w, h, (x, y)) = super::screen::capture_active_window_at().ok()?;
    let url = super::screen::capture_data_url().ok()?;
    Some((url, Rect { x, y, width: w as i32, height: h as i32 }))
}

#[cfg(not(windows))]
mod other {
    use super::{Focused, Rect};
    pub fn title() -> String {
        String::new()
    }
    pub fn focused() -> Focused {
        Focused { name: String::new(), password: true }
    }
    pub fn press(_: &str) -> Result<(), String> {
        Err("unsupported platform".into())
    }
    pub fn input_mark() -> u64 {
        0
    }
    pub fn esc_down() -> bool {
        false
    }
    pub fn picture() -> Option<(String, Rect)> {
        None
    }
}
#[cfg(not(windows))]
pub use other::{esc_down, focused, input_mark, picture, press, title};
