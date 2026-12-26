//! T73.23: a dictated or inserted text goes into the window it was meant for, or nowhere else. The window is asked for
//! before every character, every new line and `Ctrl+V`. The mouse, and another field of the same window, are not looked at.

use std::sync::atomic::{AtomicBool, Ordering};

use super::permit::{WindowId, CHANGED};
use super::pipeline::msg::COPIED_PASTE;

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
    /// Puts the text in through the clipboard, asking the gate right before `Ctrl+V`.
    fn paste(&self, text: &str, gate: Gate) -> Result<(), String>;
    fn copy(&self, text: &str) -> Result<(), String>;
}

/// Puts `text` into `window`. Another window in front, or none, ends it. `command` is the gate of the command itself:
/// what it refuses (Esc, "cancel", the window of a phrase) is its own answer and leaves the clipboard alone. When only
/// the window is the reason, the whole text is left on the clipboard and the reply says so.
pub fn put(place: &dyn Place, window: u64, paste: bool, text: &str, command: Gate) -> Result<String, String> {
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
    let done = if paste { place.paste(text, &gate) } else { place.type_text(text, &gate) };
    match done {
        Err(_) if left.load(Ordering::SeqCst) => place.copy(text).map(|()| COPIED_PASTE.to_string()),
        done => done.map(|()| String::new()),
    }
}
