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
                let password = element.CurrentIsPassword().ok()?.as_bool();
                let kind = element.CurrentControlType().map(|t| t.0).unwrap_or(0);
                let role = super::ui_snapshot::role_of(kind);
                // T73.6: an item of a list says it has a value one may change (its name). It is no text: Delete there
                // removes the file, Enter opens it.
                let item = super::screentask::is_item(role);
                Some(Focused {
                    id: super::target::runtime_id(&element).iter().map(|n| format!("{n}.")).collect(),
                    name:format!("{} {}", element.CurrentName().map(|s| s.to_string()).unwrap_or_default(), element.CurrentAutomationId().map(|s| s.to_string()).unwrap_or_default()),
                    password,
                    label: element.CurrentName().map(|s| s.to_string()).unwrap_or_default(),
                    role: role.into(),
                    class: element.CurrentClassName().map(|s| s.to_string()).unwrap_or_default(),
                    value: (!password).then(|| value_of(&element)).flatten(),
                    // The rule of the dictation (`target`); a document that does not say whether it is read-only is a text (Word).
                    editable: !item && match super::target::editable(&element) {
                        super::target::Edit::Yes => true,
                        super::target::Edit::No => false,
                        super::target::Edit::Unknown => element.CurrentControlType().is_ok_and(|t| t.0 == 50030),
                    },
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
    rx.recv_timeout(std::time::Duration::from_millis(500)).ok().flatten().unwrap_or(Focused { password: true, ..Focused::default() })
}

/// T80.18: where an element is looked for: at the focus (by the id `focused` gave) or at a point of the screen.
pub enum Spot<'a> {
    Focus(&'a str),
    Point(i32, i32),
}

/// T80.18: whether the element there is inside a page, that is inside a Document: a browser names its own fields and the
/// fields of a page alike, but only a page has a Document around them. `None`: it cannot be told.
#[cfg(windows)]
pub fn in_page(spot: Spot) -> Option<bool> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation};
    const DOCUMENT: i32 = 50030;
    let (id, point) = match spot {
        Spot::Focus(id) => (id.to_string(), None),
        Spot::Point(x, y) => (String::new(), Some(POINT { x, y })),
    };
    let read = move || {
        // SAFETY: COM on a thread of its own; every object is dropped before `CoUninitialize`.
        unsafe {
            let initialised = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let out = (|| -> Option<bool> {
                let automation: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
                let mut at = match point {
                    Some(point) => automation.ElementFromPoint(point).ok()?,
                    None => automation.GetFocusedElement().ok()?,
                };
                // The focus has moved on: nothing is known of the field that was meant.
                if point.is_none() && super::target::runtime_id(&at).iter().map(|n| format!("{n}.")).collect::<String>() != id {
                    return None;
                }
                let walker = automation.ControlViewWalker().ok()?;
                let root = automation.GetRootElement().ok()?;
                // A page nests deeply below its Document.
                for _ in 0..200 {
                    if at.CurrentControlType().ok()?.0 == DOCUMENT {
                        return Some(true);
                    }
                    if automation.CompareElements(&at, &root).ok()?.as_bool() {
                        return Some(false);
                    }
                    at = walker.GetParentElement(&at).ok()?;
                }
                None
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
    rx.recv_timeout(std::time::Duration::from_millis(1000)).ok().flatten()
}

/// The text of a field: its value, else the text of its document (the first part).
#[cfg(windows)]
unsafe fn value_of(element: &windows::Win32::UI::Accessibility::IUIAutomationElement) -> Option<String> {
    use windows::Win32::UI::Accessibility::{IUIAutomationTextPattern, IUIAutomationValuePattern, UIA_TextPatternId, UIA_ValuePatternId};
    if let Ok(p) = element.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) {
        return p.CurrentValue().ok().map(|v| v.to_string());
    }
    let p = element.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId).ok()?;
    p.DocumentRange().ok()?.GetText(20_000).ok().map(|v| v.to_string())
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
                "shift" => 0x10,
                "f2" => 0x71,
                "f3" => 0x72,
                "f5" => 0x74,
                "f11" => 0x7A,
                "home" => 0x24,
                "end" => 0x23,
                "enter" => 0x0D,
                "tab" => 0x09,
                "escape" => 0x1B,
                "backspace" => 0x08,
                "delete" => 0x2E,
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
pub fn press(chord: &str, gate: &dyn Fn() -> Result<(), String>) -> Result<(), String> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{keybd_event, KEYEVENTF_KEYUP};
    let keys = codes(chord).ok_or("Unknown key")?;
    super::inputwatch::before_ours();
    gate()?;
    // SAFETY: plain input calls of this process.
    unsafe {
        for k in &keys {
            keybd_event(*k, 0, Default::default(), super::inputwatch::OWN);
        }
        for k in keys.iter().rev() {
            keybd_event(*k, 0, KEYEVENTF_KEYUP, super::inputwatch::OWN);
        }
    }
    Ok(())
}

/// T72.10: the `shell:` name of a known folder; only these names are ever given to Explorer.
pub fn shell_name(folder: &str) -> Option<&'static str> {
    Some(match folder {
        "downloads" => "shell:Downloads",
        "documents" => "shell:Personal",
        "desktop" => "shell:Desktop",
        "pictures" => "shell:My Pictures",
        "videos" => "shell:My Video",
        "music" => "shell:My Music",
        _ => return None,
    })
}

/// T72.10: a known folder as a window of File Explorer (a command, no shell, no window of its own).
#[cfg(windows)]
pub fn open_folder(folder: &str, gate: &dyn Fn() -> Result<(), String>) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let name = shell_name(folder).ok_or("Unknown folder")?;
    gate()?;
    super::inputwatch::opened();
    std::process::Command::new("explorer.exe").arg(name).creation_flags(0x0800_0000).spawn().map(|_| ()).map_err(|e| format!("Cannot open the folder: {e}"))
}

/// T72.10: the newest file of a known folder (not a folder, nothing hidden or half downloaded) by the date of its change.
#[cfg(windows)]
fn newest_file(dir: &std::path::Path) -> Option<std::path::PathBuf> {
    use std::os::windows::fs::MetadataExt;
    const HIDDEN_OR_SYSTEM: u32 = 0x2 | 0x4;
    std::fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            let name = e.file_name().to_string_lossy().to_lowercase();
            let partial = [".crdownload", ".part", ".tmp", ".download"].iter().any(|x| name.ends_with(x));
            if !meta.is_file() || meta.file_attributes() & HIDDEN_OR_SYSTEM != 0 || partial {
                return None;
            }
            Some((meta.modified().ok()?, e.path()))
        })
        .max_by_key(|(at, _)| *at)
        .map(|(_, path)| path)
}

/// T72.10: File Explorer on a known folder with its newest file selected; the folder alone when it holds no file.
#[cfg(windows)]
pub fn show_latest(folder: &str, gate: &dyn Fn() -> Result<(), String>) -> Result<(), String> {
    use super::quick::Folder;
    use std::os::windows::process::CommandExt;
    let known = match folder {
        "downloads" => Folder::Downloads,
        "documents" => Folder::Documents,
        "desktop" => Folder::Desktop,
        "pictures" => Folder::Pictures,
        _ => return open_folder(folder, gate),
    };
    let dir = super::quick::folder_path(known).ok_or("That folder is not on this PC")?;
    let Some(file) = newest_file(std::path::Path::new(&dir)) else { return open_folder(folder, gate) };
    gate()?;
    super::inputwatch::opened();
    // `/select,"path"` is one raw argument: Explorer reads it as it is written, not as the quoting of Rust.
    std::process::Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{}\"", file.display()))
        .creation_flags(0x0800_0000)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Cannot open the folder: {e}"))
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
    // T73.13: one capture through the admission of the model: the place is told of the picture that was allowed.
    let picture = super::screen::capture_for_model().ok()?;
    let (w, h, (x, y)) = (picture.1, picture.2, picture.3);
    let url = super::screen::data_url_of(picture).ok()?;
    Some((url, Rect { x, y, width: w as i32, height: h as i32 }))
}

#[cfg(not(windows))]
mod other {
    use super::{Focused, Rect};
    pub fn in_page(_: super::Spot) -> Option<bool> {
        None
    }
    pub fn title() -> String {
        String::new()
    }
    pub fn focused() -> Focused {
        Focused { password: true, ..Focused::default() }
    }
    pub fn press(_: &str, _: &dyn Fn() -> Result<(), String>) -> Result<(), String> {
        Err("unsupported platform".into())
    }
    pub fn open_folder(_: &str, _: &dyn Fn() -> Result<(), String>) -> Result<(), String> {
        Err("unsupported platform".into())
    }
    pub fn show_latest(_: &str, _: &dyn Fn() -> Result<(), String>) -> Result<(), String> {
        Err("unsupported platform".into())
    }
    pub fn esc_down() -> bool {
        false
    }
    pub fn picture() -> Option<(String, Rect)> {
        None
    }
}
#[cfg(not(windows))]
pub use other::{esc_down, focused, in_page, open_folder, picture, press, show_latest, title};

#[cfg(all(test, windows))]
mod tests {
    /// T80.18: which field has the focus and whether it is told to be in a page, for a look at a real browser:
    /// `cargo test -p aisana-core --lib t8018_live -- --ignored --nocapture`, with the browser in front.
    #[test]
    #[ignore = "tells of the focused field of the desktop: run by hand"]
    fn t8018_live_where_the_focus_is() {
        let f = super::focused();
        println!("label={:?} role={} class={:?} editable={} in_page={:?}", f.label, f.role, f.class, f.editable, super::in_page(super::Spot::Focus(&f.id)));
    }
}
