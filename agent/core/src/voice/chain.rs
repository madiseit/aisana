//! T43.1: one phrase with several commands ("open Spotify and then turn it up"). The phrase is cut at the words of order
//! of its language (`then_words` of the phrase table) only where what follows begins a command the table knows, so the
//! "and" inside a name ("Tom and Jerry") cuts nothing. Pure functions only.

use super::matcher::{Match, Table};
use super::tools::Context;

/// The most commands of one phrase.
pub const MAX_STEPS: usize = 3;

/// Tools whose command carries free words: what follows them belongs to those words ("write: hello and open the door").
const FREE_TEXT: &[&str] = &["type_text", "remind", "memory_add", "list_add", "calc", "ask", "text_transform"];

#[derive(Debug, Clone, PartialEq)]
pub enum Split {
    /// One command (or none): the phrase goes on as it is.
    One,
    /// Two or three commands in their order.
    Steps(Vec<String>),
    /// A part of the phrase is no command of the fast path: the whole phrase is one task of the screen helper (T72.5).
    Task,
    /// More commands than may be done at once.
    TooMany,
}

/// A word of the phrase (a character in Chinese and Japanese) with its place in the original text.
struct Word {
    start: usize,
    end: usize,
    lower: String,
}

/// Arabic writes "and" as a letter of the next word: it is cut off where a verb of a command may follow.
fn cut_arabic_and(words: Vec<Word>) -> Vec<Word> {
    const AND: char = 'و';
    words
        .into_iter()
        .flat_map(|w| match w.lower.strip_prefix(AND) {
            Some(rest) if rest.chars().count() >= 3 => {
                let at = w.start + AND.len_utf8();
                vec![Word { start: w.start, end: at, lower: AND.to_string() }, Word { start: at, end: w.end, lower: rest.to_string() }]
            }
            _ => vec![w],
        })
        .collect()
}

fn words(text: &str) -> Vec<Word> {
    let mut out: Vec<Word> = Vec::new();
    let mut open: Option<Word> = None;
    for (at, c) in text.char_indices() {
        let end = at + c.len_utf8();
        let cjk = matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{ff66}'..='\u{ff9f}');
        // Letters, digits, the marks that sit in a word and the apostrophe inside one.
        let part = !cjk && (c.is_alphanumeric() || matches!(c, '\'' | '\u{2019}' | '\u{02bc}' | '\u{0300}'..='\u{036f}' | '\u{064b}'..='\u{065f}' | '\u{0670}' | '\u{0900}'..='\u{0903}' | '\u{093a}'..='\u{094f}' | '\u{0951}'..='\u{0957}' | '\u{0962}'..='\u{0963}'));
        if part {
            let w = open.get_or_insert_with(|| Word { start: at, end, lower: String::new() });
            w.end = end;
            if !matches!(c, '\'' | '\u{2019}' | '\u{02bc}') {
                w.lower.extend(c.to_lowercase());
            }
            continue;
        }
        out.extend(open.take());
        if cjk {
            out.push(Word { start: at, end, lower: c.to_string() });
        }
    }
    out.extend(open);
    out
}

/// The length in words of the longest word of order that begins at `at`.
fn connector(words: &[Word], at: usize, connectors: &[Vec<String>]) -> Option<usize> {
    connectors.iter().filter(|c| words.len() - at >= c.len() && c.iter().zip(&words[at..]).all(|(c, w)| *c == w.lower)).map(Vec::len).max()
}

/// Whether `part` begins with a command and is one the PC understands without the model.
fn is_command(part: &str, table: &Table, ctx: &Context) -> bool {
    table.begins_command(part) && (matches!(table.matches(part), Match::Hit(_)) || super::guard::named(part, ctx, table).is_some() || table.cue(part).is_some())
}

pub fn split(phrase: &str, table: &Table, ctx: &Context) -> Split {
    let connectors = table.then_words();
    // A phrase that is a template as it stands is one command, whatever words it holds.
    if connectors.is_empty() || table.is_written(phrase) || table.holds_connector(phrase) {
        return Split::One;
    }
    // Cutting a word that merely begins with that letter does no harm: a cut counts only before a known command.
    let all = if table.lang == "ar" { cut_arabic_and(words(phrase)) } else { words(phrase) };
    // T75.7: a comma parts two commands as "and" does, but not in a message to a chat, where it is one of its words.
    let commas = !(super::chats::ON && super::chats::wanted(phrase));
    // (first word of a connector, the word after it)
    let mut cuts: Vec<(usize, usize)> = Vec::new();
    let mut at = 1;
    while at < all.len() {
        let Some(mut len) = connector(&all, at, connectors) else {
            if commas && phrase[all[at - 1].end..all[at].start].contains([',', '\u{ff0c}', '\u{3001}', '\u{060c}']) {
                cuts.push((at, at));
            }
            at += 1;
            continue;
        };
        // "and then", "and after that": connectors in a row are one.
        while at + len < all.len() {
            match connector(&all, at + len, connectors) {
                Some(more) => len += more,
                None => break,
            }
        }
        if at + len < all.len() {
            cuts.push((at, at + len));
        }
        at += len;
    }
    // A cut counts when what follows it, up to the next possible cut or to the end, is a command.
    let slice = |from: usize, to: usize| phrase[all[from].start..all[to - 1].end].to_string();
    let mut starts: Vec<(usize, usize)> = Vec::new();
    for (i, &(before, after)) in cuts.iter().enumerate() {
        let next = cuts.get(i + 1).map_or(all.len(), |c| c.0);
        // A comma inside free words ("напиши привет, как дела") is one of them.
        let head_from = starts.last().map_or(0, |s| s.1);
        if before == after && matches!(table.matches(&slice(head_from, before)), Match::Hit(h) if FREE_TEXT.contains(&h.tool.as_str())) {
            continue;
        }
        if is_command(&slice(after, next), table, ctx) || next != all.len() && is_command(&slice(after, all.len()), table, ctx) {
            starts.push((before, after));
        } else if all.len() - after >= 2 && table.begins_command(&slice(after, all.len())) {
            // T72.R: what follows is said like a command but is none of the fast path ("open Chrome and find tickets for Friday"):
            // the phrase is one task of the screen helper and is not cut, so that the part that is no command is not lost.
            let from = starts.last().map_or(0, |s| s.1);
            let head = slice(from, before);
            let free = matches!(table.matches(&head), Match::Hit(h) if FREE_TEXT.contains(&h.tool.as_str()));
            // A phrase that is a task by its own template ("do it for me ...") is one command as it stands.
            let own_task = matches!(table.matches(phrase), Match::Hit(h) if h.tool == "screen_task");
            if !free && !own_task && is_command(&head, table, ctx) {
                return Split::Task;
            }
        }
    }
    if starts.is_empty() {
        return Split::One;
    }
    let mut steps = Vec::new();
    let mut from = 0;
    for &(before, after) in &starts {
        steps.push(slice(from, before));
        from = after;
    }
    steps.push(slice(from, all.len()));
    // The first command is one too, and its own words are not free text that goes on over the "and".
    match table.matches(&steps[0]) {
        Match::Hit(i) if FREE_TEXT.contains(&i.tool.as_str()) => return Split::One,
        Match::Hit(_) => {}
        _ if is_command(&steps[0], table, ctx) => {}
        _ => return Split::One,
    }
    if steps.len() > MAX_STEPS {
        return Split::TooMany;
    }
    Split::Steps(steps)
}
