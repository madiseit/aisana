//! T73.5: where a message would go. Before "Send" (or Enter in a message field) is asked about, the recipient and the text of
//! the field are read; after the "yes" they are read again. Another chat of the same window has the same title in WhatsApp
//! Web, so the title alone is not enough. Only a keyed hash is kept between the two readings, and nothing goes to a log.

use std::hash::{BuildHasher, RandomState};
use std::sync::OnceLock;

/// What the message field and the head of the chat say now.
#[derive(Clone, PartialEq, Eq)]
pub struct Chat {
    pub to: String,
    pub draft: String,
}

/// Two marks are equal only for the same window, recipient, text and field. The key lives as long as the process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mark(u64);

impl Mark {
    pub fn of(window: u64, parts: &[&str]) -> Mark {
        static KEY: OnceLock<RandomState> = OnceLock::new();
        Mark(KEY.get_or_init(RandomState::new).hash_one((window, parts)))
    }

    /// `field` is the focused element when a key is to be pressed: it goes there and nowhere else.
    pub fn of_chat(window: u64, chat: &Chat, field: &str) -> Mark {
        Mark::of(window, &[&chat.to, &chat.draft, field])
    }
}

/// A title without the numbers of unread messages: "(3) WhatsApp" is "WhatsApp"; "Room 2" stays as it is.
pub fn without_counts(title: &str) -> String {
    let mut out = String::new();
    let mut rest = title;
    while let Some(open) = rest.find('(') {
        let after = &rest[open + 1..];
        match after.find(')') {
            Some(close) if close > 0 && after[..close].bytes().all(|b| b.is_ascii_digit()) => {
                out.push_str(&rest[..open]);
                rest = &after[close + 1..];
            }
            _ => {
                out.push_str(&rest[..=open]);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The chat of the active window, or `None` when its field or its recipient cannot be read.
#[cfg(windows)]
pub fn read() -> Option<Chat> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(win::read());
    });
    rx.recv_timeout(std::time::Duration::from_millis(1500)).ok().flatten()
}

#[cfg(not(windows))]
pub fn read() -> Option<Chat> {
    None
}

#[cfg(windows)]
mod win {
    use windows::core::BSTR;
    use windows::Win32::Foundation::RECT;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationCondition, IUIAutomationElement, IUIAutomationTextPattern, IUIAutomationValuePattern, TreeScope_Descendants,
        UIA_ControlTypePropertyId, UIA_IsOffscreenPropertyId, UIA_NamePropertyId, UIA_TextPatternId, UIA_ValuePatternId,
    };
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

    const BUTTON: i32 = 50000;
    const EDIT: i32 = 50004;
    const TEXT: i32 = 50020;
    const DOCUMENT: i32 = 50030;
    /// A longer message is told apart by its first part and its length.
    const MAX_DRAFT: i32 = 20_000;

    pub fn read() -> Option<super::Chat> {
        // SAFETY: COM on a thread of its own; every COM object is dropped inside `chat` before `CoUninitialize`.
        unsafe {
            let initialised = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let out = chat();
            if initialised {
                CoUninitialize();
            }
            out
        }
    }

    unsafe fn seen(a: &IUIAutomation, kind: i32) -> Option<IUIAutomationCondition> {
        let kind = a.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(kind)).ok()?;
        let on = a.CreatePropertyCondition(UIA_IsOffscreenPropertyId, &VARIANT::from(false)).ok()?;
        a.CreateAndCondition(&kind, &on).ok()
    }

    unsafe fn all(root: &IUIAutomationElement, wanted: &IUIAutomationCondition) -> Vec<(IUIAutomationElement, RECT)> {
        let Ok(found) = root.FindAll(TreeScope_Descendants, wanted) else { return Vec::new() };
        (0..found.Length().unwrap_or(0))
            .filter_map(|i| {
                let e = found.GetElement(i).ok()?;
                let r = e.CurrentBoundingRectangle().ok()?;
                (r.right > r.left && r.bottom > r.top).then_some((e, r))
            })
            .collect()
    }

    unsafe fn text_of(e: &IUIAutomationElement) -> Option<String> {
        if let Ok(p) = e.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId) {
            return p.DocumentRange().ok()?.GetText(MAX_DRAFT).ok().map(|t| t.to_string());
        }
        let p = e.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId).ok()?;
        p.CurrentValue().ok().map(|t| t.to_string())
    }

    unsafe fn chat() -> Option<super::Chat> {
        let hwnd = GetForegroundWindow();
        if hwnd.is_invalid() {
            return None;
        }
        let a: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        // T73.15: the window and what shows its content.
        let roots = super::super::ui_snapshot::roots(&a, hwnd)?;
        let everywhere = |wanted: &IUIAutomationCondition| {
            let mut out: Vec<(IUIAutomationElement, RECT)> = Vec::new();
            for found in roots.iter().flat_map(|root| all(root, wanted)) {
                if !out.iter().any(|(_, r)| *r == found.1) {
                    out.push(found);
                }
            }
            out
        };

        // The message field stands in the row of the only Send button; without one it is what has the focus.
        let mut named: Option<IUIAutomationCondition> = None;
        for label in super::super::screenhelp::SEND_LABELS {
            let one = a.CreatePropertyCondition(UIA_NamePropertyId, &VARIANT::from(BSTR::from(*label))).ok()?;
            named = Some(match named {
                None => one,
                Some(others) => a.CreateOrCondition(&others, &one).ok()?,
            });
        }
        let sends = everywhere(&a.CreateAndCondition(&seen(&a, BUTTON)?, &named?).ok()?);
        let (field, at, right) = match sends.as_slice() {
            [(_, send)] => {
                let middle = (send.top + send.bottom) / 2;
                let mut row: Vec<_> = everywhere(&seen(&a, EDIT)?).into_iter().filter(|(_, r)| r.left < send.left && (r.top - 40..=r.bottom + 40).contains(&middle)).collect();
                row.sort_by_key(|(_, r)| (send.left - r.right).abs());
                let (field, r) = row.into_iter().next()?;
                (field, r, send.right)
            }
            _ => {
                let field = a.GetFocusedElement().ok()?;
                if field.CurrentControlType().ok()?.0 != EDIT {
                    return None;
                }
                let r = field.CurrentBoundingRectangle().ok()?;
                (field, r, r.right)
            }
        };
        let draft = text_of(&field)?;

        // The page the field is in: the tabs and the address bar of the browser are no part of a chat.
        let walker = a.ControlViewWalker().ok()?;
        let (mut page, mut up) = (None, walker.GetParentElement(&field).ok());
        for _ in 0..60 {
            let Some(e) = up else { break };
            if e.CurrentControlType().is_ok_and(|t| t.0 == DOCUMENT) {
                page = Some(e);
                break;
            }
            up = walker.GetParentElement(&e).ok();
        }
        let title = {
            let title = super::without_counts(&super::super::screenkeys::title());
            let process = crate::collectors::focus::foreground_app().unwrap_or_default().to_lowercase();
            super::super::screentask::title_without_program(&title, &process)
        };
        // Only the places of the texts are read; the name is read of the one that heads the column of the field.
        let head = |scope: &IUIAutomationElement| -> Option<String> {
            let frame = scope.CurrentBoundingRectangle().ok()?;
            let zone = frame.top + ((frame.bottom - frame.top) / 5).max(160);
            let mut texts: Vec<_> = all(scope, &seen(&a, TEXT)?)
                .into_iter()
                .filter(|(_, r)| r.bottom <= at.top && r.top < zone && (at.left - 160..=right + 20).contains(&((r.left + r.right) / 2)))
                .collect();
            texts.sort_by_key(|(_, r)| (r.top, r.left));
            texts.iter().take(5).find_map(|(e, _)| e.CurrentName().ok().map(|n| n.to_string().trim().to_string()).filter(|n| !n.is_empty()))
        };
        let to = match &page {
            Some(page) => head(page).or(title),
            None => title.or_else(|| roots.iter().find_map(head)),
        }?;
        Some(super::Chat { to, draft })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_is_of_the_window_the_recipient_the_text_and_the_field() {
        let chat = |to: &str, draft: &str| Chat { to: to.into(), draft: draft.into() };
        let one = Mark::of_chat(1, &chat("Aset", "hi"), "");
        assert_eq!(one, Mark::of_chat(1, &chat("Aset", "hi"), ""));
        for other in [Mark::of_chat(2, &chat("Aset", "hi"), ""), Mark::of_chat(1, &chat("Asel", "hi"), ""), Mark::of_chat(1, &chat("Aset", "hi!"), ""), Mark::of_chat(1, &chat("Aset", "hi"), "Search"), Mark::of_chat(1, &chat("Aseth", "i"), "")] {
            assert_ne!(one, other);
        }
    }

    #[test]
    fn only_the_number_of_unread_messages_goes() {
        for (title, bare) in [("(3) WhatsApp", "WhatsApp"), ("Aset (12)", "Aset"), ("Room (b) 2", "Room (b) 2"), ("f(x", "f(x"), ("()", "()")] {
            assert_eq!(without_counts(title), bare);
        }
    }
}
