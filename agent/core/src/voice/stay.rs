//! T73.23: a dictated or inserted text goes into the window it was meant for, or nowhere else. The window is asked for
//! before every character, every new line and `Ctrl+V`. The mouse, and another field of the same window, are not looked at.

use std::sync::atomic::{AtomicBool, Ordering};

use super::permit::{WindowId, CHANGED};
use super::target::Paste;
use super::pipeline::msg::{COPIED_PASTE, PASTED_CHECK};

/// Asked right before a text goes (`true`), and before every further character of it (`false`).
pub type Gate<'a> = &'a (dyn Fn(bool) -> Result<(), String> + Send + Sync);

/// Where a text is put: the windows of this PC, its keyboard and its clipboard.
pub trait Place: Sync {
    /// A window told apart from a later one with the same handle; all zero when there is no such window.
    fn identity(&self, handle: u64) -> WindowId;
    /// The window in front; 0 when there is none.
    fn front(&self) -> u64;
    /// Types the text, asking the gate before every character and every new line.
    fn type_text(&self, text: &str, gate: Gate) -> Result<(), String>;
    /// Puts the text in through the clipboard, asking the gate right before `Ctrl+V`. `keep`: the text stays there
    /// (T73.25) unless the gate refused.
    fn paste(&self, text: &str, keep: bool, gate: Gate) -> Result<(), String>;
    fn copy(&self, text: &str) -> Result<(), String>;
}

/// Puts `text` into `window`. A kept text answers that it was pasted and can be pasted again. Another window in front, or none, ends it. `command` is the gate of the command itself:
/// what it refuses (Esc, "cancel", the window of a phrase) is its own answer and leaves the clipboard alone. When only
/// the window is the reason, the whole text is left on the clipboard and the reply says so.
pub fn put(place: &dyn Place, window: u64, paste: Paste, text: &str, command: Gate) -> Result<String, String> {
    let meant = place.identity(window);
    let left = AtomicBool::new(false);
    let gate = |first: bool| -> Result<(), String> {
        command(first)?;
        if meant.handle != 0 && place.identity(place.front()) == meant {
            return Ok(());
        }
        // The command is asked once more: an Esc, or a phrase that knows the window has changed, comes first.
        command(false)?;
        left.store(true, Ordering::SeqCst);
        Err(CHANGED.into())
    };
    let done = match paste {
        Paste::No => place.type_text(text, &gate),
        Paste::Yes => place.paste(text, false, &gate),
        Paste::Kept => place.paste(text, true, &gate),
    };
    match done {
        Err(_) if left.load(Ordering::SeqCst) => place.copy(text).map(|()| COPIED_PASTE.to_string()),
        done => done.map(|()| if paste == Paste::Kept { PASTED_CHECK.to_string() } else { String::new() }),
    }
}
