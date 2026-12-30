//! T76.6 (PROTOCOL 11): the choices of a question ("to whom?", "which one?", "morning or evening?") as buttons of the
//! windows of this PC. A window sends back only the number of one; what it means is kept here. A phone never gets them,
//! and the names go to no log and no disk.

use std::time::{Duration, Instant};

use serde::Serialize;

use super::tools::RawCall;

/// The most that is offered as buttons; with more the question stays as words.
const MAX: usize = 5;
/// The longest name on a button, and the longest name of a program beside it.
const MAX_TEXT: usize = 120;
const MAX_NOTE: usize = 40;
/// How long the buttons stay: as long as a question of a chat or of a schedule waits for a spoken answer.
pub const WAITS: Duration = Duration::from_secs(60);
/// T76.9: the buttons go this much earlier: the question was asked a moment before them, and a press at the last instant
/// must not find it gone and become a new task.
const EARLIER: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Item {
    /// A name as it is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Aisana's own words: an i18n key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Choices {
    /// The one-time number of this question.
    pub ask: String,
    pub items: Vec<Item>,
}

/// What a number of a choice means.
#[derive(Debug, Clone, PartialEq)]
pub enum Pick {
    /// The call that could not tell which program: it is made again for the chosen one, with the words of the request.
    Program { raw: RawCall, names: Vec<String>, heard: Option<String>, said: Option<String>, from_model: bool },
    /// The answer goes to the screen helper as the name of a chat or of a file.
    Screen(Vec<String>),
    /// "In the morning or in the evening?"
    Half,
    /// T78.2: "which mail?", "which program?", "which headphones?", "which schedule?": the name is the answer.
    Schedule(Vec<String>),
    /// T78.1: "which timer?"; `names` as on the buttons, for the spoken answer.
    Timer { op: super::timers::TimerOp, ids: Vec<String>, names: Vec<String> },
    /// T79.1: "Download" or "Not now" under what needs smart answers.
    Download,
    /// T79.1 p. 4: "into which language?"; `text` is the text that was said, `None` for the selection.
    Language { codes: Vec<String>, text: Option<String> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub choices: Choices,
    pub pick: Pick,
    /// The card of the Talk screen that shows the question.
    pub card: String,
    /// The request whose view shows it now: the card's own, then the listening for a continuation.
    pub on: String,
    pub until: Instant,
}

impl Offer {
    fn new(card: &str, items: Vec<Item>, pick: Pick) -> Offer {
        Offer { choices: Choices { ask: format!("{:016x}", rand::random::<u64>()), items }, pick, card: card.to_string(), on: card.to_string(), until: Instant::now() + WAITS - EARLIER }
    }

    /// Buttons with names. `None`: fewer than two, more than five, or two that cannot be told apart.
    pub fn names(card: &str, names: &[String], note: Option<&str>, pick: Pick) -> Option<Offer> {
        let mut seen = std::collections::HashSet::new();
        if !(2..=MAX).contains(&names.len()) || !names.iter().all(|n| !n.trim().is_empty() && seen.insert(n.trim().to_lowercase())) {
            return None;
        }
        let note = note.map(|n| n.chars().take(MAX_NOTE).collect::<String>());
        let items = names.iter().map(|n| Item { text: Some(n.chars().take(MAX_TEXT).collect()), key: None, note: note.clone() }).collect();
        Some(Offer::new(card, items, pick))
    }

    /// "Morning" and "Evening".
    pub fn half(card: &str) -> Offer {
        let item = |key| Item { text: None, key: Some(key), note: None };
        Offer::new(card, vec![item("sched.half_morning"), item("sched.half_evening")], Pick::Half)
    }

    /// "Download" and "Not now". The note of the first is the bytes to fetch: the window writes them on the button.
    pub fn download(card: &str, bytes: u64) -> Offer {
        let item = |key, note| Item { text: None, key: Some(key), note };
        let size = (bytes > 0).then(|| bytes.to_string());
        Offer::new(card, vec![item("voice.download_plain", size), item("m68.offer_later", None)], Pick::Download)
    }

    /// The languages a translation may go into, each by its own name.
    pub fn languages(card: &str, codes: &[String], text: Option<String>) -> Option<Offer> {
        let names: Vec<String> = codes.iter().map(|code| super::textops::native_name(code).to_string()).collect();
        Offer::names(card, &names, None, Pick::Language { codes: codes.to_vec(), text })
    }

    /// Whether `index` of the question `ask` can still be chosen.
    pub fn takes(&self, ask: &str, index: usize) -> bool {
        self.choices.ask == ask && index < self.choices.items.len() && Instant::now() < self.until
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t766_buttons_only_for_two_to_five_different_names() {
        let offer = |names: &[&str]| Offer::names("c", &names.iter().map(|n| n.to_string()).collect::<Vec<_>>(), Some("Telegram"), Pick::Screen(Vec::new()));
        for none in [&["Асет"][..], &["Асет", "Асет"], &["Асет", "асет "], &["1", "2", "3", "4", "5", "6"], &["Асет", " "]] {
            assert!(offer(none).is_none(), "{none:?}");
        }
        let five = offer(&["1", "2", "3", "4", "5"]).unwrap();
        // T76.9: a button does not live as long as the question it answers.
        assert!(five.until <= Instant::now() + WAITS - EARLIER);
        assert_eq!(serde_json::to_value(&five.choices.items[0]).unwrap(), serde_json::json!({ "text": "1", "note": "Telegram" }));
        assert!(five.takes(&five.choices.ask, 4));
        assert!(!five.takes(&five.choices.ask, 5) && !five.takes("another", 0));
        let long = offer(&[&"а".repeat(200), "б"]).unwrap();
        assert_eq!(long.choices.items[0].text.as_ref().unwrap().chars().count(), 120);
    }
}
