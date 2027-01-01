//! The fast path of voice control (DATA_MODEL.md 12.4 item 3): a phrase is matched against the phrase table of the
//! language (`shared/voice/<lang>.json`) without any model. Pure functions only.
//!
//! * Normalisation: lower case, no punctuation, number words to digits (en, ru), CJK text split into characters.
//! * Exact: a template matches when its literals are in the phrase (up to 3 filler words before it) and its slots take the
//!   rest; the longest literal wins. Two different winners of the same length are ambiguous.
//! * Fuzzy: otherwise the literals of slot-less templates may be an ordered subsequence of the phrase, each word equal or
//!   with a trigram similarity of at least 0.8.

use std::collections::HashSet;

use serde::Deserialize;
use serde_json::{json, Map, Value};

pub const FUZZY_THRESHOLD: f64 = 0.8;
/// The longest answer to a question: "yes, do it" in any of the languages.
const MAX_ANSWER_WORDS: usize = 3;
/// Filler words allowed in front of an exact template ("can you open calculator").
const MAX_LEAD: usize = 3;
/// Extra words a fuzzy match tolerates around the template.
const MAX_EXTRA: usize = 4;
/// Best scores closer than this are ambiguous.
const TIE_MARGIN: f64 = 0.05;

#[derive(Debug, Clone, PartialEq)]
pub struct Intent {
    pub tool: String,
    pub args: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Match {
    Hit(Intent),
    /// Two or more different intents fit equally well: ask, do not act.
    Ambiguous(Vec<Intent>),
    None,
}

/// T80.4: the words of one language about a smart task that runs.
#[derive(Deserialize, Default)]
struct RawTaskWords {
    #[serde(default)]
    stop: Vec<String>,
    #[serde(default)]
    wait: Vec<String>,
    /// These count only while the task is on pause.
    #[serde(default)]
    go_on: Vec<String>,
    /// With more words after them these change the task.
    #[serde(default)]
    change: Vec<String>,
    /// These change it alone too.
    #[serde(default)]
    another: Vec<String>,
}

#[derive(Deserialize)]
struct RawTable {
    lang: String,
    /// T48.3b: how the recognition writes the name of the assistant.
    #[serde(default, rename = "wakeForms")]
    wake_forms: Vec<String>,
    /// T70.12: command -> how the first recognition writes it when it is said in this language.
    #[serde(default)]
    translit: std::collections::BTreeMap<String, Vec<String>>,
    /// T70.12b: how a word of the commands sounds, in Cyrillic letters.
    #[serde(default)]
    sounds: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    yes: Vec<String>,
    #[serde(default)]
    no: Vec<String>,
    /// T76.10: words of agreement beyond `yes` ("fine", "go on"): by voice without the name they answer no question.
    #[serde(default)]
    agree: Vec<String>,
    /// T76.10: words that give a waiting question up beyond `no` and `end_words`.
    #[serde(default)]
    give_up: Vec<String>,
    #[serde(default)]
    place_prepositions: Vec<String>,
    #[serde(default)]
    place_postpositions: Vec<String>,
    #[serde(default)]
    place_suffixes: Vec<String>,
    #[serde(default)]
    place_ignore: Vec<String>,
    intents: Vec<RawIntent>,
    /// M27: what is said during a guide - `next`, `back`, `stop`, `done`.
    #[serde(default)]
    guide_controls: std::collections::BTreeMap<String, Vec<String>>,
    /// M27: words of elements that are dangerous to press (they wait for a "yes").
    #[serde(default)]
    danger_words: Vec<String>,
    /// T35.10: "show", "open", "start" in front of (or behind) the name of an action.
    #[serde(default)]
    name_verbs: Vec<String>,
    /// T35.10: phrases that ask for the desktop.
    #[serde(default)]
    desktop_phrases: Vec<String>,
    /// T36.4: words of a negation or of a question: a phrase with one of them orders nothing dangerous.
    #[serde(default)]
    hedges: Vec<String>,
    /// T36.4: the name of the assistant and polite words, left out at the edges of a phrase.
    #[serde(default)]
    fillers: Vec<String>,
    /// T47.5: words that negate an order ("не", "don't"): a command said with one of them is not done.
    #[serde(default)]
    negations: Vec<String>,
    /// T77.7: words of `guide_controls.stop` that mean "stop" only while something runs; with nothing running they are
    /// read as before.
    #[serde(default)]
    task_only: Vec<String>,
    /// T80.4: words about a smart task that runs.
    #[serde(default)]
    task_words: RawTaskWords,
    /// T78.1: the words of the timers.
    #[serde(default)]
    timers: super::timers::RawWords,
    /// T36.4: words that name the microphone, and words of winding a track.
    #[serde(default)]
    negated_orders: Vec<String>,
    #[serde(default)]
    microphone_words: Vec<String>,
    #[serde(default)]
    seek_words: Vec<String>,
    /// T36.4: shutting down and restarting the PC, which voice does only through an action of the user.
    #[serde(default)]
    power_phrases: Vec<String>,
    /// T38.1: commands told by their words.
    #[serde(default)]
    cues: super::cues::RawCues,
    /// T43.1: the words that join the commands of one phrase ("and", "then").
    #[serde(default)]
    then_words: Vec<String>,
    /// T43.4: "hide" said alone: it folds the words of a song while they are open.
    #[serde(default)]
    fold_words: Vec<String>,
    /// T43.2: what ends a conversation ("thanks", "that is all", "stop").
    #[serde(default)]
    end_words: Vec<String>,
    /// M63: "remember as {name}" and "cancel", heard only while "show me once" records.
    #[serde(default)]
    show_save: Vec<String>,
    #[serde(default)]
    show_cancel: Vec<String>,
    /// M51 (DATA_MODEL.md 12.4b): verbs said alike, by group ("turn_on": включи, вруби, поставь). `{v:turn_on}` in a
    /// template is each word of the group.
    #[serde(default)]
    verbs: std::collections::BTreeMap<String, Vec<String>>,
    /// M51: what the recognition often hears instead of a word of a command ("ключи" -> "включи").
    #[serde(default)]
    fixes: std::collections::BTreeMap<String, String>,
}

/// M51: groups of verbs that mean the opposite: a misheard word is never put right into the other one of a pair.
const OPPOSITE: [(&str, &str); 3] = [("open", "close"), ("turn_on", "turn_off"), ("louder", "quieter")];

fn opposite(a: &str, b: &str) -> bool {
    OPPOSITE.iter().any(|(x, y)| (a == *x && b == *y) || (a == *y && b == *x))
}

/// M51: a template with `{v:group}` is one template for each word of the group.
fn expand_verbs(pattern: &str, verbs: &std::collections::BTreeMap<String, Vec<String>>) -> Result<Vec<String>, String> {
    let Some(at) = pattern.find("{v:") else { return Ok(vec![pattern.to_string()]) };
    let close = pattern[at..].find('}').ok_or_else(|| format!("bad pattern: {pattern}"))? + at;
    let group = &pattern[at + 3..close];
    let words = verbs.get(group).filter(|w| !w.is_empty()).ok_or_else(|| format!("no verbs of the group {group}: {pattern}"))?;
    let mut out: Vec<String> = Vec::new();
    for word in words {
        for p in expand_verbs(&format!("{}{}{}", &pattern[..at], word, &pattern[close + 1..]), verbs)? {
            if !out.contains(&p) {
                out.push(p);
            }
        }
    }
    Ok(out)
}

#[derive(Deserialize)]
struct RawIntent {
    tool: String,
    #[serde(default)]
    args: Map<String, Value>,
    patterns: Vec<String>,
}

#[derive(Debug, Clone)]
enum Piece {
    Lit(Vec<String>),
    Slot(String),
}

#[derive(Debug, Clone)]
struct Compiled {
    intent: usize,
    pieces: Vec<Piece>,
    /// Number of characters in the literals: the longer, the more specific.
    weight: usize,
}

#[derive(Debug, Clone, Default)]
struct TaskWords {
    stop: Vec<Vec<String>>,
    wait: Vec<Vec<String>>,
    go_on: Vec<Vec<String>>,
    change: Vec<Vec<String>>,
    another: Vec<Vec<String>>,
}

#[derive(Debug, Clone)]
pub struct Table {
    pub lang: String,
    wake_forms: Vec<String>,
    /// Normalised words of another alphabet and the command they are.
    translit: Vec<(String, String)>,
    sounds: std::collections::BTreeMap<String, String>,
    /// T70.12b: (sound key, command) of every command without a slot whose words can be said.
    by_sound: Vec<(String, String)>,
    yes: Vec<Vec<String>>,
    no: Vec<Vec<String>>,
    agree: Vec<Vec<String>>,
    give_up: Vec<Vec<String>>,
    intents: Vec<(String, Map<String, Value>)>,
    patterns: Vec<Compiled>,
    /// The first template without a slot of each command, with its tool.
    examples: Vec<(String, String)>,
    /// Lead-ins of the `calc` templates ("calculate", "сколько будет", or empty for a bare expression).
    calc_leads: Vec<String>,
    /// Lead-ins of the `remind` templates ("напомни мне", "remind me to"), as words.
    remind_leads: Vec<Vec<String>>,
    guide_controls: Vec<(&'static str, Vec<Vec<String>>)>,
    danger_words: Vec<String>,
    name_verbs: Vec<Vec<String>>,
    desktop_phrases: Vec<Vec<String>>,
    hedges: Vec<Vec<String>>,
    fillers: Vec<Vec<String>>,
    negations: Vec<Vec<String>>,
    task_only: Vec<Vec<String>>,
    timers: super::timers::Words,
    task_words: TaskWords,
    /// T80: how the table names the Calculator, from the phrases that open it.
    calculator_names: Vec<String>,
    negated_orders: Vec<Vec<String>>,
    microphone_words: Vec<Vec<String>>,
    seek_words: Vec<Vec<String>>,
    power_phrases: Vec<Vec<String>>,
    place_prepositions: Vec<String>,
    place_postpositions: Vec<String>,
    place_suffixes: Vec<String>,
    place_ignore: Vec<String>,
    cues: super::cues::Cues,
    then_words: Vec<Vec<String>>,
    fold_words: Vec<Vec<String>>,
    end_words: Vec<Vec<String>>,
    /// M63: the words before and after the name, lower case.
    show_save: Vec<(String, String)>,
    show_cancel: Vec<Vec<String>>,
    /// M51: the verbs by group, one word each (as tokens).
    verbs: Vec<(String, Vec<String>)>,
    /// M51: what is heard and what was meant, the longest heard first.
    fixes: Vec<(Vec<String>, Vec<String>)>,
    /// M51: every word of the templates and of the verbs: such a word is never put right.
    known: std::collections::HashSet<String>,
}

// ---- Normalisation ----------------------------------------------------------------------------------------------

pub(super) fn is_cjk(c: char) -> bool {
    matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{ff66}'..='\u{ff9f}')
}

/// Combining marks (vowel signs, diacritics) belong to the word they sit in.
pub(super) fn is_mark(c: char) -> bool {
    matches!(c, '\u{0300}'..='\u{036f}' | '\u{064b}'..='\u{065f}' | '\u{0670}' | '\u{0900}'..='\u{0903}' | '\u{093a}'..='\u{094f}' | '\u{0951}'..='\u{0957}' | '\u{0962}'..='\u{0963}' | '\u{3099}' | '\u{309a}')
}

/// Lower case, no punctuation, single spaces; apostrophes vanish ("don't" -> "dont").
pub fn normalize(text: &str) -> String {
    tokens(text).join(" ")
}

/// Normalised tokens; CJK characters are tokens of their own; number words become digits.
pub fn tokens(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut Vec<String>| {
        if !word.is_empty() {
            out.push(std::mem::take(word));
        }
    };
    for c in text.chars().flat_map(|c| c.to_lowercase()) {
        if matches!(c, '\'' | '\u{2019}' | '\u{02bc}') {
            continue;
        }
        if is_cjk(c) {
            flush(&mut word, &mut out);
            out.push(c.to_string());
        } else if c.is_alphanumeric() || is_mark(c) {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
        }
    }
    flush(&mut word, &mut out);
    number_words(out)
}

fn unit(w: &str) -> Option<u32> {
    Some(match w {
        "zero" | "ноль" => 0,
        "one" | "один" | "одну" | "одна" => 1,
        "two" | "два" | "две" => 2,
        "three" | "три" => 3,
        "four" | "четыре" => 4,
        "five" | "пять" => 5,
        "six" | "шесть" => 6,
        "seven" | "семь" => 7,
        "eight" | "восемь" => 8,
        "nine" | "девять" => 9,
        "ten" | "десять" => 10,
        "eleven" | "одиннадцать" => 11,
        "twelve" | "двенадцать" => 12,
        "thirteen" | "тринадцать" => 13,
        "fourteen" | "четырнадцать" => 14,
        "fifteen" | "пятнадцать" => 15,
        "sixteen" | "шестнадцать" => 16,
        "seventeen" | "семнадцать" => 17,
        "eighteen" | "восемнадцать" => 18,
        "nineteen" | "девятнадцать" => 19,
        // T56.1: Kazakh. Not "бір" (also the article "a") and not "он" (the Russian "he"): one table serves every language.
        "екі" => 2,
        "үш" => 3,
        "төрт" => 4,
        "бес" => 5,
        "алты" => 6,
        "жеті" => 7,
        "сегіз" => 8,
        "тоғыз" => 9,
        _ => return None,
    })
}

fn tens(w: &str) -> Option<u32> {
    Some(match w {
        "twenty" | "двадцать" | "жиырма" => 20,
        "thirty" | "тридцать" | "отыз" => 30,
        "forty" | "сорок" | "қырық" => 40,
        "fifty" | "пятьдесят" | "елу" => 50,
        "sixty" | "шестьдесят" | "алпыс" => 60,
        "seventy" | "семьдесят" | "жетпіс" => 70,
        "eighty" | "восемьдесят" | "сексен" => 80,
        "ninety" | "девяносто" | "тоқсан" => 90,
        _ => return None,
    })
}

pub(super) fn number_words(toks: Vec<String>) -> Vec<String> {
    let mut out = Vec::with_capacity(toks.len());
    let mut i = 0;
    while i < toks.len() {
        if let Some(t) = tens(&toks[i]) {
            match toks.get(i + 1).and_then(|w| unit(w)).filter(|u| (1..10).contains(u)) {
                Some(u) => {
                    out.push((t + u).to_string());
                    i += 2;
                }
                None => {
                    out.push(t.to_string());
                    i += 1;
                }
            }
        } else if let Some(u) = unit(&toks[i]) {
            out.push(u.to_string());
            i += 1;
        } else {
            out.push(toks[i].clone());
            i += 1;
        }
    }
    out
}

// ---- Case suffixes of slot values -------------------------------------------------------------------------------

/// Suffix table per language: case endings that may sit on a spoken name ("калькуляторды" = calculator, accusative).
/// Longest first is enforced by `strip_suffix`, so the order here does not matter. Add other languages here.
fn suffixes(lang: &str) -> &'static [&'static str] {
    match lang {
        "kk" => &[
            "ды", "ді", "ты", "ті", "ны", "ні", "дан", "ден", "тан", "тен", "нан", "нен", "да", "де", "та", "те", "на", "не", "ға", "ге", "қа", "ке",
            "дың", "дің", "тың", "тің", "ның", "нің", "мен", "бен", "пен", "ын", "ін", "н",
        ],
        _ => &[],
    }
}

/// The stem of a word without its longest case suffix; the stem keeps at least 3 characters. `None` when nothing
/// can be cut (no suffix for the language, no match, stem too short).
pub fn strip_suffix(lang: &str, word: &str) -> Option<String> {
    let total = word.chars().count();
    suffixes(lang)
        .iter()
        .filter(|s| word.ends_with(**s) && total - s.chars().count() >= 3)
        .max_by_key(|s| s.chars().count())
        .map(|s| word[..word.len() - s.len()].to_string())
}

fn join(tokens: &[String]) -> String {
    let mut s = String::new();
    for (i, t) in tokens.iter().enumerate() {
        let cjk = |x: &str| x.chars().next().is_some_and(is_cjk);
        if i > 0 && !(cjk(t) && cjk(&tokens[i - 1])) {
            s.push(' ');
        }
        s.push_str(t);
    }
    s
}

// ---- Similarity -------------------------------------------------------------------------------------------------

fn trigrams(word: &str) -> HashSet<String> {
    let chars: Vec<char> = format!("  {word} ").chars().collect();
    chars.windows(3).map(|w| w.iter().collect()).collect()
}

/// Dice coefficient of the character trigrams of two strings (1.0 = same).
pub fn trigram_sim(a: &str, b: &str) -> f64 {
    if a == b {
        return 1.0;
    }
    let (x, y) = (trigrams(a), trigrams(b));
    let common = x.intersection(&y).count() as f64;
    2.0 * common / (x.len() + y.len()) as f64
}

/// T67.3c: the prefixes and the suffixes that turn a word of `lang` into its negation or its opposite.
fn negative_affixes(lang: &str) -> (&'static [&'static str], &'static [&'static str]) {
    match lang {
        "en" => (&["un", "de", "dis"], &[]),
        "de" => (&["de", "des", "ent", "un"], &[]),
        "es" | "pt" => (&["des", "de"], &[]),
        "fr" => (&["dé", "dés", "de", "des"], &[]),
        "ru" => (&["не", "вы", "от"], &[]),
        "kk" => (&[], &["ма", "ме", "ба", "бе", "па", "пе"]),
        _ => (&[], &[]),
    }
}

/// "With" of Kazakh begins like a negative suffix and negates nothing.
fn negative_ending(rest: &str, suffixes: &[&str]) -> bool {
    !matches!(rest, "мен" | "бен" | "пен") && suffixes.iter().any(|s| rest.starts_with(s))
}

/// T67.3c: whether one of the two words is the other with a negative prefix or suffix ("desactivar" and "activar",
/// "выключи" and "включи", "көтерме" and "көтер"). No loose comparison takes one for the other.
fn negated_form(lang: &str, a: &str, b: &str) -> bool {
    if a == b {
        return false;
    }
    if lang == "ru" {
        let pair = |x: &str, y: &str| x.strip_prefix("вы").zip(y.strip_prefix('в')).is_some_and(|(p, q)| p.chars().take(3).eq(q.chars().take(3)));
        if pair(a, b) || pair(b, a) {
            return true;
        }
    }
    let (short, long) = if a.chars().count() <= b.chars().count() { (a, b) } else { (b, a) };
    let (prefixes, suffixes) = negative_affixes(lang);
    let len = short.chars().count();
    if len >= 2 && long.strip_prefix(short).is_some_and(|rest| negative_ending(rest, suffixes)) {
        return true;
    }
    prefixes.iter().any(|p| {
        let Some(rest) = long.strip_prefix(p) else { return false };
        // The stems agree but for an ending ("desactiva" and "activar").
        let common = rest.chars().zip(short.chars()).take_while(|(x, y)| x == y).count();
        len >= 4 && common >= (len - 2).max(4) && rest.chars().count().abs_diff(len) <= 2
    })
}

fn word_sim(a: &str, b: &str) -> f64 {
    if a == b {
        return 1.0;
    }
    // Single characters (CJK) and digits must be equal.
    if a.chars().count() < 3 || b.chars().count() < 3 || a.chars().all(|c| c.is_ascii_digit()) {
        return 0.0;
    }
    // A stem inside a longer form (громче in погромче) counts as the same word.
    let (short, long) = if a.chars().count() <= b.chars().count() { (a, b) } else { (b, a) };
    if short.chars().count() >= 4 && long.contains(short) && short.chars().count() * 10 >= long.chars().count() * 6 {
        return 0.85;
    }
    trigram_sim(a, b)
}

// ---- Compile and match ------------------------------------------------------------------------------------------

fn compile(pattern: &str, intent: usize) -> Option<Compiled> {
    let mut pieces = Vec::new();
    let mut rest = pattern;
    while !rest.is_empty() {
        match rest.find('{') {
            Some(open) => {
                let lit = tokens(&rest[..open]);
                if !lit.is_empty() {
                    pieces.push(Piece::Lit(lit));
                }
                let close = rest[open..].find('}')? + open;
                pieces.push(Piece::Slot(rest[open + 1..close].trim().to_string()));
                rest = &rest[close + 1..];
            }
            None => {
                let lit = tokens(rest);
                if !lit.is_empty() {
                    pieces.push(Piece::Lit(lit));
                }
                break;
            }
        }
    }
    if pieces.is_empty() {
        return None;
    }
    let weight = pieces.iter().map(|p| if let Piece::Lit(l) = p { l.iter().map(|t| t.chars().count()).sum() } else { 0 }).sum();
    Some(Compiled { intent, pieces, weight })
}

/// Anchored match of `pieces` against `toks`: returns the slot values.
fn match_pieces(pieces: &[Piece], toks: &[String]) -> Option<Vec<(String, Vec<String>)>> {
    match pieces.split_first() {
        None => toks.is_empty().then(Vec::new),
        Some((Piece::Lit(lit), rest)) => {
            if toks.len() >= lit.len() && toks[..lit.len()] == lit[..] {
                match_pieces(rest, &toks[lit.len()..])
            } else {
                None
            }
        }
        Some((Piece::Slot(name), rest)) => {
            if rest.is_empty() {
                return (!toks.is_empty()).then(|| vec![(name.clone(), toks.to_vec())]);
            }
            // The slot takes words up to the next literal (the first position where the rest matches).
            for end in 1..=toks.len() {
                if let Some(mut tail) = match_pieces(rest, &toks[end..]) {
                    tail.insert(0, (name.clone(), toks[..end].to_vec()));
                    return Some(tail);
                }
            }
            None
        }
    }
}

/// Commands of the tables that do harm or are hard to take back when nobody asked for them (T36.4).
fn is_dangerous_hit(tool: &str, args: &Map<String, Value>) -> bool {
    matches!(tool, "system" | "close_app" | "notes_record" | "mode_run" | "mode_save" | "memory_remove" | "list_remove") || tool == "window" && args.get("op").and_then(Value::as_str) == Some("close")
}

/// T38.2: commands that match only as they are written: a word apart is the opposite ("unmute" holds "mute") or
/// another command ("minimize all windows" holds "minimize window").
fn is_exact_only(tool: &str, args: &Map<String, Value>) -> bool {
    let op = args.get("op").and_then(Value::as_str);
    matches!(tool, "mic" | "window" | "help" | "discord" | "dictation_translate" | "show") || matches!((tool, op), ("media", Some("seek")) | ("read_aloud", Some("stop")))
}

/// M50 (DATA_MODEL.md 12.5a): the commands of the PC added without the model.
pub(crate) fn is_m50(tool: &str, args: &Map<String, Value>) -> bool {
    let op = args.get("op").or_else(|| args.get("action")).and_then(Value::as_str).unwrap_or_default();
    matches!(tool, "edit_keys" | "browser" | "brightness" | "screen_record" | "open_system" | "smalltalk")
        // M52 (12.5b).
        || matches!(tool, "desktop" | "info" | "audio_device" | "app_volume" | "radio" | "alarm" | "stopwatch" | "convert" | "random" | "discord" | "dictation_translate" | "show")
        || matches!(
            (tool, op),
            ("window", "snap_left" | "snap_right") | ("system", "sign_out")
        )
        || matches!(
            (tool, op),
            ("ui_act", "right_click" | "double_click" | "page_up" | "page_down" | "scroll_top" | "scroll_bottom")
                | ("window", "switch" | "restore")
                | ("media", "stop")
                | ("timer", "list" | "left" | "add" | "cancel" | "cancel_all")
                | ("system", "shutdown" | "restart" | "shutdown_in" | "cancel_shutdown" | "empty_recycle_bin")
        )
}

/// Last words of a spoken web address.
const TLDS: &[&str] = &["com", "org", "net", "ru", "kz", "io", "dev", "app", "tv", "me", "info", "edu", "gov", "co", "uk", "de", "fr", "es", "ua", "by", "ai"];

// ---- Words the recognition gets wrong (T32.H.2) -----------------------------------------------------------------

/// Tools whose command is a verb followed by the name of a program.
const APP_TOOLS: &[&str] = &["open_app", "close_app", "switch_app"];
/// Tools whose whole phrase may be matched by sound: what they do is undone by saying the opposite.
const SOFT_TOOLS: &[&str] = &["volume", "media", "lyrics_window"];
/// Tools whose commands the recognition is told about, in this order.
const PROMPT_TOOLS: &[&str] = &["open_app", "close_app", "switch_app", "volume", "media", "text_transform", "timer", "remind", "web_search", "screenshot", "read_aloud"];
/// The longest prompt of the recognition, characters.
pub const PROMPT_CHARS: usize = 200;
/// The longest command that is matched by sound, words.
const MAX_NEAR_WORDS: usize = 7;

/// How words sound, roughly: no spaces and no signs of softness, vowels that are not told apart without stress made one,
/// voiced consonants made voiceless, a doubled letter once.
fn sound(words: &[String]) -> Vec<char> {
    let mut out: Vec<char> = Vec::new();
    for c in words.iter().flat_map(|w| w.chars()) {
        let c = match c {
            'ь' | 'ъ' => continue,
            'о' => 'а',
            'е' | 'ё' | 'э' | 'ы' | 'й' => 'и',
            'б' => 'п',
            'в' => 'ф',
            'г' => 'к',
            'д' => 'т',
            'ж' => 'ш',
            'з' => 'с',
            'c' | 'q' => 'k',
            'z' => 's',
            'y' => 'i',
            other => other,
        };
        if out.last() != Some(&c) {
            out.push(c);
        }
    }
    out
}

/// Levenshtein distance.
fn distance(a: &[char], b: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let next = (diagonal + usize::from(x != y)).min(row[j] + 1).min(row[j + 1] + 1);
            diagonal = row[j + 1];
            row[j + 1] = next;
        }
    }
    row[b.len()]
}

/// How far a verb of `len` sounds may be heard from: at most 2, one for each 3 sounds (a short word is not guessed).
fn allowed(len: usize) -> usize {
    (len / 3).min(2)
}

/// Whether `heard` is `word` with a slip at its end or with letters put in: both begin alike; either they differ in
/// the last letter only (five letters or more), or, with `extra_letters`, `heard` holds every letter of `word` in
/// order and one to three more.
fn slip(heard: &str, word: &str, extra_letters: bool) -> bool {
    let (heard, word): (Vec<char>, Vec<char>) = (heard.chars().collect(), word.chars().collect());
    let common = heard.iter().zip(&word).take_while(|(a, b)| a == b).count();
    if word.len() < 3 || common < 3 || heard.iter().chain(&word).any(|c| c.is_ascii_digit()) {
        return false;
    }
    let ending = common >= 4 && heard.len().max(word.len()) == common + 1;
    let mut rest = word.iter().peekable();
    for c in &heard {
        if rest.peek() == Some(&c) {
            rest.next();
        }
    }
    let extra = heard.len() > word.len() && heard.len() - word.len() <= 3 && rest.peek().is_none();
    ending || extra_letters && extra
}

/// M51 (DATA_MODEL.md 12.4b): the recognition prompt of two languages: the sentences of both prompts in turn, the
/// name of the assistant once, within the length of one prompt.
pub fn joined_prompt(a: &str, b: &str) -> String {
    let parts = |p: &str| p.trim_end_matches('.').split(". ").map(str::to_string).collect::<Vec<_>>();
    let (a, b) = (parts(a), parts(b));
    let mut words: Vec<String> = Vec::new();
    let mut length = 0;
    for i in 0..a.len().max(b.len()) {
        for w in [a.get(i), b.get(i)].into_iter().flatten() {
            let more = w.chars().count() + 2;
            if !w.is_empty() && !words.contains(w) && length + more < PROMPT_CHARS {
                length += more;
                words.push(w.clone());
            }
        }
    }
    format!("{}.", words.join(". "))
}

/// Template slot -> argument name of the tool (DATA_MODEL.md 12.5).
fn arg_name(tool: &str, slot: &str) -> &'static str {
    match (slot, tool) {
        ("n", "volume" | "brightness" | "app_volume" | "convert") => "value",
        ("n", "random") => "max",
        ("from", _) => "from",
        ("to", _) => "to",
        ("at", _) => "at",
        ("letter", "info") => "drive",
        ("letter", _) => "letter",
        ("n", "remind") => "inMinutes",
        ("n", "media") => "seconds",
        ("text", "screen_ask") => "question",
        ("text", _) => "text",
        ("item", _) => "item",
        ("list", _) => "list",
        ("lang", _) => "lang",
        ("time", _) => "time",
        ("n", _) => "minutes",
        ("app", _) | ("name", _) => "name",
        ("label", _) => "label",
        ("page", _) => "page",
        ("query", _) => "query",
        ("goal", _) => "goal",
        ("target", _) => "target",
        ("domain", _) => "domain",
        _ => "name",
    }
}

/// The code of a language said by its name (English, Russian or its own name).
pub(crate) fn lang_code(name: &str) -> Option<&'static str> {
    const NAMES: [(&str, &[&str]); 11] = [
        ("en", &["english", "английский", "англійски", "inglés", "anglais", "inglês", "englisch", "英语", "英語", "ағылшын"]),
        ("zh", &["chinese", "китайский", "chino", "chinois", "chinês", "chinesisch", "中文", "汉语", "中国語", "қытай"]),
        ("hi", &["hindi", "хинди", "हिंदी", "हिन्दी", "ヒンディー語", "印地语", "印地語"]),
        ("es", &["spanish", "испанский", "español", "espagnol", "espanhol", "spanisch", "西班牙语", "スペイン語", "испан"]),
        ("ar", &["arabic", "арабский", "árabe", "arabe", "árabe", "arabisch", "العربية", "阿拉伯语", "アラビア語", "араб"]),
        ("fr", &["french", "французский", "francés", "français", "francês", "französisch", "法语", "フランス語", "француз"]),
        ("pt", &["portuguese", "португальский", "portugués", "portugais", "português", "portugiesisch", "葡萄牙语", "ポルトガル語", "португал"]),
        ("ru", &["russian", "русский", "ruso", "russe", "russo", "russisch", "俄语", "ロシア語", "орыс"]),
        ("de", &["german", "немецкий", "alemán", "allemand", "alemão", "deutsch", "德语", "ドイツ語", "неміс"]),
        ("ja", &["japanese", "японский", "japonés", "japonais", "japonês", "japanisch", "日语", "日本語", "жапон"]),
        ("kk", &["kazakh", "казахский", "kazajo", "kazakh", "cazaque", "kasachisch", "哈萨克语", "カザフ語", "қазақ"]),
    ];
    let n = name.trim().to_lowercase();
    NAMES.iter().find(|(_, names)| names.iter().any(|x| *x == n)).map(|(c, _)| *c)
}

/// The slot of a program in a pattern; `voice_commands` keeps it as it is (T60.F).
pub const APP_SLOT: &str = "{app}";

/// T77.10: an intent that pauses or stops what plays.
fn stops_music(intent: &Intent) -> bool {
    intent.tool == "media" && matches!(intent.args.get("op").and_then(Value::as_str), Some("play_pause" | "stop"))
}

impl Table {
    /// (tool, phrase) of every command that can be said without filling anything in, or with only a program filled in
    /// (then the phrase holds `{app}`).
    pub fn examples(&self) -> impl Iterator<Item = (&str, &str)> {
        self.examples.iter().map(|(tool, text)| (tool.as_str(), text.as_str()))
    }

    /// T78.1: the arguments of the tool `timer` the phrase asks for, the name of the assistant aside.
    pub fn timer(&self, phrase: &str, running: &[super::timers::Running]) -> Option<serde_json::Value> {
        let rest = super::namecheck::strip(phrase, &self.wake_forms);
        self.timers.parse(rest.as_deref().unwrap_or(phrase), running)
    }

    /// T80: whether the phrase speaks of the Calculator ("count it in the calculator"): then a sum is not just answered.
    pub fn names_calculator(&self, said: &str) -> bool {
        let said = said.to_lowercase();
        self.calculator_names.iter().any(|name| said.contains(name.as_str()))
    }

    /// T80.4: what a phrase says to a smart task that runs: "wait", "go on", "stop", or new words about it ("no, another
    /// one", "now by price"). `None`: it is not about the task.
    pub fn task_word(&self, said: &str, paused: bool) -> Option<crate::smart::Word> {
        use crate::smart::Word;
        let phrase = tokens(said);
        let is = |list: &[Vec<String>]| list.contains(&phrase);
        let begins = |list: &[Vec<String>]| list.iter().any(|w| phrase.len() > w.len() && phrase.starts_with(w));
        let words = &self.task_words;
        if is(&words.stop) {
            Some(Word::Stop)
        } else if is(&words.wait) {
            Some(Word::Pause)
        } else if paused && is(&words.go_on) {
            Some(Word::Resume)
        } else if begins(&words.change) || begins(&words.another) || is(&words.another) {
            Some(Word::Change)
        } else {
            None
        }
    }

    pub fn wake_forms(&self) -> &[String] {
        &self.wake_forms
    }

    /// T70.12: the command of this table that `heard` is, written in another alphabet ("тайм из ит").
    pub fn translit(&self, heard: &str) -> Option<&str> {
        // The recognition splits the words as it likes ("плэймьюзик", "вол юм ап").
        let heard = normalize(heard).replace(' ', "");
        self.translit.iter().find(|t| t.0 == heard).map(|t| t.1.as_str())
    }

    /// T70.12b: the command of this table that `heard` sounds like, when only one is that close.
    pub fn sounds_like(&self, heard: &str) -> Option<&str> {
        let found = super::soundlike::closest(&tokens(heard), &self.sounds, &self.by_sound);
        let first = *found.first()?;
        let meant = self.matches(first);
        (matches!(meant, Match::Hit(_)) && found.iter().all(|c| self.matches(c) == meant)).then_some(first)
    }

    /// The language of this table (`ru`, `en`, ...).
    pub fn lang(&self) -> &str {
        &self.lang
    }

    pub fn parse(text: &str) -> Result<Table, String> {
        let raw: RawTable = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let mut patterns = Vec::new();
        let mut intents = Vec::new();
        let mut examples = Vec::new();
        let mut calc_leads = Vec::new();
        let mut remind_leads: Vec<Vec<String>> = Vec::new();
        let mut calculator_names: Vec<String> = Vec::new();
        for (i, mut def) in raw.intents.into_iter().enumerate() {
            if def.tool == "open_system" && def.args.get("target").and_then(Value::as_str) == Some("calculator") {
                calculator_names.extend(def.patterns.iter().filter(|p| !p.contains(['{', '[', '('])).map(|p| p.to_lowercase()));
            }
            // M51: `{v:group}` becomes each verb of the group; what comes out twice is kept once.
            let mut expanded: Vec<String> = Vec::new();
            for p in &def.patterns {
                for e in expand_verbs(p, &raw.verbs)? {
                    if !expanded.contains(&e) {
                        expanded.push(e);
                    }
                }
            }
            def.patterns = expanded;
            // T60.F: a command said with a program keeps its slot as the template `{app}` (no sample name is put in).
            let plain = |p: &&String| !p.contains(['{', '[', '(']);
            let with_app = |p: &&String| p.contains(APP_SLOT) && !p.replace(APP_SLOT, "").contains(['{', '[', '(']);
            if let Some(p) = def.patterns.iter().find(plain).or_else(|| def.patterns.iter().find(with_app)) {
                examples.push((def.tool.clone(), p.clone()));
            }
            if def.tool == "calc" {
                // Arithmetic keeps its symbols, which the tokens below would lose: its templates are only lead-ins before `{expr}`.
                for p in &def.patterns {
                    let lead = p.split("{expr}").next().unwrap_or_default();
                    calc_leads.push(lead.chars().filter(|c| !matches!(c, '\'' | '\u{2019}')).flat_map(char::to_lowercase).collect::<String>().trim().to_string());
                }
                intents.push((def.tool, def.args));
                continue;
            }
            for p in &def.patterns {
                let compiled = compile(p, i).ok_or_else(|| format!("bad pattern: {p}"))?;
                // "напомни мне {text} ...": the words in front of the text are the lead-in the time of a reminder is looked for after.
                if def.tool == "remind" {
                    if let [Piece::Lit(lead), Piece::Slot(slot), ..] = compiled.pieces.as_slice() {
                        if slot == "text" && !remind_leads.contains(lead) {
                            remind_leads.push(lead.clone());
                        }
                    }
                }
                patterns.push(compiled);
            }
            intents.push((def.tool, def.args));
        }
        let words = |v: Vec<String>| v.iter().map(|s| tokens(s)).filter(|t| !t.is_empty()).collect::<Vec<_>>();
        let guide_controls = ["next", "back", "stop", "done"]
            .into_iter()
            .map(|k| (k, words(raw.guide_controls.get(k).cloned().unwrap_or_default())))
            .collect();
        let lower = |v: Vec<String>| v.into_iter().map(|s| s.to_lowercase()).collect();
        let cues = super::cues::Cues::new(raw.cues, &raw.lang)?;
        let verbs: Vec<(String, Vec<String>)> = raw.verbs.iter().flat_map(|(g, list)| list.iter().map(move |w| (g.clone(), tokens(w)))).filter(|(_, t)| !t.is_empty()).collect();
        let mut fixes: Vec<(Vec<String>, Vec<String>)> = raw.fixes.iter().map(|(h, m)| (tokens(h), tokens(m))).filter(|(h, m)| !h.is_empty() && !m.is_empty()).collect();
        fixes.sort_by_key(|(h, _)| std::cmp::Reverse(h.len()));
        let mut known: std::collections::HashSet<String> = verbs.iter().flat_map(|(_, w)| w.iter().cloned()).collect();
        for c in &patterns {
            for piece in &c.pieces {
                if let Piece::Lit(lit) = piece {
                    known.extend(lit.iter().cloned());
                }
            }
        }
        let mut by_sound: Vec<(String, String)> = Vec::new();
        let plain = patterns.iter().filter_map(|c| match c.pieces.as_slice() {
            [Piece::Lit(words)] => Some(words.clone()),
            _ => None,
        });
        for words in plain.chain(raw.translit.keys().map(|said| tokens(said))) {
            if let Some(said) = super::soundlike::spoken(&words, &raw.sounds) {
                let entry = (super::soundlike::key(&said), words.join(" "));
                if !raw.sounds.is_empty() && !by_sound.contains(&entry) {
                    by_sound.push(entry);
                }
            }
        }
        Ok(Table {
            sounds: raw.sounds,
            by_sound,
            verbs,
            fixes,
            known,
            cues,
            lang: raw.lang,
            wake_forms: raw.wake_forms,
            translit: raw.translit.iter().flat_map(|(said, ways)| ways.iter().map(move |w| (normalize(w).replace(' ', ""), said.clone()))).collect(),
            yes: words(raw.yes),
            no: words(raw.no),
            agree: words(raw.agree),
            give_up: words(raw.give_up),
            intents,
            patterns,
            examples,
            calc_leads,
            remind_leads,
            guide_controls,
            danger_words: raw.danger_words,
            name_verbs: words(raw.name_verbs),
            desktop_phrases: words(raw.desktop_phrases),
            hedges: words(raw.hedges),
            fillers: words(raw.fillers),
            negations: words(raw.negations),
            task_only: words(raw.task_only),
            timers: super::timers::Words::new(raw.timers),
            calculator_names,
            task_words: TaskWords {
                stop: words(raw.task_words.stop),
                wait: words(raw.task_words.wait),
                go_on: words(raw.task_words.go_on),
                change: words(raw.task_words.change),
                another: words(raw.task_words.another),
            },
            negated_orders: words(raw.negated_orders),
            microphone_words: words(raw.microphone_words),
            seek_words: words(raw.seek_words),
            power_phrases: words(raw.power_phrases),
            place_prepositions: lower(raw.place_prepositions),
            place_postpositions: lower(raw.place_postpositions),
            place_suffixes: lower(raw.place_suffixes),
            place_ignore: lower(raw.place_ignore),
            then_words: words(raw.then_words),
            fold_words: words(raw.fold_words),
            end_words: words(raw.end_words),
            show_save: raw.show_save.iter().filter_map(|p| p.to_lowercase().split_once("{name}").map(|(a, b)| (a.to_string(), b.to_string()))).collect(),
            show_cancel: words(raw.show_cancel),
        })
    }

    pub fn then_words(&self) -> &[Vec<String>] {
        &self.then_words
    }

    /// M63: the name of "remember as {name}", as it was said.
    pub fn show_save_name(&self, phrase: &str) -> Option<String> {
        let edge = |c: char| c.is_whitespace() || ".!?,;:\u{3002}\u{ff01}\u{ff1f}\u{ff0c}\u{3001}\u{060c}\u{0964}\"\u{ab}\u{bb}".contains(c);
        let said: Vec<char> = phrase.trim_matches(edge).chars().collect();
        // One lower case character for one character, so that places in both texts are the same.
        let lower: String = said.iter().map(|c| c.to_lowercase().next().unwrap_or(*c)).collect();
        self.show_save.iter().find_map(|(before, after)| {
            let rest = lower.strip_prefix(before.as_str())?;
            let name = rest.strip_suffix(after.as_str())?;
            let (skip, len) = (before.chars().count(), name.chars().count());
            let name: String = said.get(skip..skip + len)?.iter().collect();
            let name = name.trim_matches(edge);
            (!name.is_empty()).then(|| name.chars().take(crate::show::MAX_NAME).collect())
        })
    }

    pub fn is_show_cancel(&self, phrase: &str) -> bool {
        self.only(&self.show_cancel, phrase)
    }

    /// T77.1: whether the phrase is a word that stops what runs and nothing else but what may stand beside it: the name,
    /// polite words, a repetition, a word that ends a conversation or cancels. "Don't stop" is not one.
    pub fn is_halt(&self, phrase: &str) -> bool {
        let Some((_, stop)) = self.guide_controls.iter().find(|(kind, _)| *kind == "stop") else { return false };
        let beside: Vec<Vec<String>> = self.end_words.iter().chain(&self.no).chain(&self.give_up).chain(&self.negations).cloned().collect();
        // T77.7: a negation turns a word of stop round only when it stands right before it, with no pause written
        // between: "не стоп" goes on, "не, стоп" and "не надо стоп" stop. T77.10: right after it too ("arrête pas"),
        // unless it begins a dismissal ("stop never mind"), which is no "don't".
        const DISMISSALS: [&str; 4] = ["не надо", "never mind", "नहीं चाहिए", "não quero"];
        let dismissals: Vec<Vec<String>> = DISMISSALS.iter().map(|d| tokens(d)).collect();
        let turned = phrase.split([',', '.', ';', ':', '!', '?', '…', '，', '。', '、', '！', '？', '؟', '،', '؛', '।']).any(|part| {
            let toks = tokens(part);
            self.negations.iter().any(|n| {
                stop.iter().any(|s| {
                    toks.windows(n.len() + s.len()).enumerate().any(|(i, w)| {
                        let before = w[..n.len()] == n[..] && w[n.len()..] == s[..];
                        let rest = &toks[i + s.len()..];
                        before || w[..s.len()] == s[..] && w[s.len()..] == n[..] && !dismissals.iter().any(|d| rest.starts_with(d))
                    })
                })
            })
        });
        !turned && self.only_beside(stop, &beside, phrase)
    }

    /// T77.7: a word that means "stop" only while something runs.
    pub fn is_task_only(&self, phrase: &str) -> bool {
        self.only(&self.task_only, phrase)
    }

    /// Whether the phrase is one of `list` and nothing else but the name of the assistant and polite words.
    fn only(&self, list: &[Vec<String>], phrase: &str) -> bool {
        self.only_beside(list, &[], phrase)
    }

    /// The same, where the words of `beside` may stand there too.
    fn only_beside(&self, list: &[Vec<String>], beside: &[Vec<String>], phrase: &str) -> bool {
        let toks = tokens(phrase);
        // `reach[i]`: the first `i` words are covered; the flag says that one of them is a word of the list.
        let mut reach: Vec<Option<bool>> = vec![None; toks.len() + 1];
        reach[0] = Some(false);
        for at in 0..toks.len() {
            let Some(found) = reach[at] else { continue };
            for (words, of_list) in list.iter().map(|w| (w, true)).chain(self.fillers.iter().chain(beside).map(|w| (w, false))) {
                if toks[at..].starts_with(words) {
                    let end = at + words.len();
                    reach[end] = Some(reach[end] == Some(true) || found || of_list);
                }
            }
        }
        reach[toks.len()] == Some(true)
    }

    /// T76.9: whether the whole phrase is a word of cancel: a "no", a word that ends a conversation or the word of a
    /// "Cancel" button, with nothing beside it but the name of the assistant and polite words.
    pub fn is_cancel(&self, phrase: &str, buttons: &[&str]) -> bool {
        let words: Vec<Vec<String>> = self.no.iter().chain(&self.end_words).chain(&self.give_up).cloned().chain(buttons.iter().map(|b| tokens(b)).filter(|b| !b.is_empty())).collect();
        self.only(&words, phrase)
    }

    /// T76.10: whether the phrase is words of agreement and nothing else: "yes yes", "all right", "go on".
    pub fn is_agreement(&self, phrase: &str) -> bool {
        let words: Vec<Vec<String>> = self.yes.iter().chain(&self.agree).cloned().collect();
        self.only(&words, phrase)
    }

    /// T43.4: "hide", "put it away" with nothing named.
    pub fn is_fold(&self, phrase: &str) -> bool {
        self.only(&self.fold_words, phrase)
    }

    /// T43.2: "thanks", "that is all", "stop": the conversation is over.
    pub fn is_end(&self, phrase: &str) -> bool {
        self.only(&self.end_words, phrase)
    }

    /// T43.1: whether the phrase starts as a command does: with the first word of a template, or as a whole template.
    pub fn begins_command(&self, phrase: &str) -> bool {
        let bare = self.without_fillers(phrase);
        let toks = tokens(bare.as_deref().unwrap_or(phrase));
        let Some(first) = toks.first() else { return false };
        self.patterns.iter().any(|c| match c.pieces.first() {
            Some(Piece::Lit(lit)) => lit.first() == Some(first),
            _ => match_pieces(&c.pieces, &toks).is_some(),
        })
    }

    /// T43.1: whether a template that holds a word of order itself ("... on YouTube and play it") matches the phrase:
    /// then the phrase is that one command.
    pub fn holds_connector(&self, phrase: &str) -> bool {
        let toks = tokens(phrase);
        let joined = |lit: &[String]| self.then_words.iter().any(|w| lit.windows(w.len()).any(|x| x == w.as_slice()));
        self.patterns
            .iter()
            .filter(|c| c.pieces.iter().any(|p| matches!(p, Piece::Lit(lit) if joined(lit))))
            .any(|c| (0..=MAX_LEAD.min(toks.len().saturating_sub(1))).any(|lead| match_pieces(&c.pieces, &toks[lead..]).is_some()))
    }

    /// Whether a weather phrase names a place other than `configured` according to this language's place rules.
    pub fn names_other_place(&self, phrase: &str, configured: Option<&str>) -> bool {
        super::status::names_other_place_with(
            phrase,
            configured,
            &self.place_prepositions,
            &self.place_postpositions,
            &self.place_suffixes,
            &self.place_ignore,
        )
    }

    fn intent(&self, idx: usize, slots: &[(String, Vec<String>)]) -> Option<Intent> {
        let (tool, base) = &self.intents[idx];
        let mut args = base.clone();
        for (slot, toks) in slots {
            let name = arg_name(tool, slot);
            // A web address is spoken "github dot com" or written "github.com" (the tokens lose the dot): only an open_site takes it.
            let domain = toks.len() >= 2 && toks.last().is_some_and(|t| TLDS.contains(&t.as_str()));
            // "Whats app" is a program, not an address (T38.F).
            if matches!(tool.as_str(), "open_app" | "close_app" | "switch_app") && name == "name" && domain && toks.last().is_some_and(|t| t != "app") {
                return None;
            }
            if name == "domain" {
                if !domain {
                    return None;
                }
                args.insert(name.into(), json!(toks[toks.len() - 2..].join(".")));
                continue;
            }
            if name == "lang" {
                // A language said by name ("Russian", "русский") becomes its code; an unknown one is left to the model.
                args.insert(name.into(), json!(lang_code(&join(toks))?));
            } else if name == "time" {
                // "at 9:30" needs the clock to know the day: the model resolves it, not this table.
                return None;
            } else if name == "seconds" {
                // T38.2: the template says the unit and the direction (`-60`: minutes back), the slot how many.
                let unit = base.get("seconds").and_then(Value::as_i64).unwrap_or(1);
                args.insert(name.into(), json!(i64::from(toks.first()?.parse::<u32>().ok()?).checked_mul(unit)?));
            } else if name == "minutes" || name == "value" || name == "inMinutes" || name == "max" {
                args.insert(name.into(), json!(toks.first()?.parse::<u32>().ok()?));
            } else {
                args.insert(name.into(), json!(join(toks)));
            }
        }
        // Templates that cannot make a valid call alone are left to the model: a reminder without a time, a fact (its case matters).
        if (tool == "remind" && !args.contains_key("inMinutes")) || tool == "memory_add" {
            return None;
        }
        Some(Intent { tool: tool.clone(), args })
    }

    /// Matches a recognised phrase.
    pub fn matches(&self, phrase: &str) -> Match {
        self.matches_at(phrase, &crate::assistant::Local::now())
    }

    /// A call of the model that only sounds like what was asked, for a thing no tool does: the loudness for the
    /// microphone, another track for winding this one, anything at all for shutting the PC down (T36.4).
    pub fn misfit(&self, tool: &str, args: &Value, phrase: &str) -> bool {
        let power = Table::has(&self.power_phrases, phrase) && !matches!(tool, "run_action" | "press_button" | "ask" | "remind" | "timer" | "web_search" | "text_transform" | "type_text" | "memory_add" | "list_add");
        let seek = args.get("op").and_then(Value::as_str) == Some("seek");
        power
            || match tool {
                "volume" | "reply_action" | "ui_act" | "press_button" | "read_aloud" => Table::has(&self.microphone_words, phrase) || tool == "volume" && Table::has(&self.seek_words, phrase),
                "media" => Table::has(&self.seek_words, phrase) && !seek || Table::has(&self.microphone_words, phrase),
                _ => false,
            }
    }

    /// Whether the phrase negates or asks ("do not lock", "how do I turn off sleep"): such a phrase is no order for
    /// anything dangerous (T36.4).
    pub fn hedged(&self, phrase: &str) -> bool {
        let mut toks = tokens(phrase);
        // An order that is worded as a negation ("do not keep this") is an order.
        for order in &self.negated_orders {
            if let Some(at) = toks.windows(order.len()).position(|w| w == order.as_slice()) {
                toks.drain(at..at + order.len());
            }
        }
        self.hedges.iter().any(|h| toks.windows(h.len()).any(|w| w == h.as_slice()))
    }

    /// T47.5: whether an order is negated ("не включай ничего на ютубе", "do not play anything"): a negation outside the
    /// words the command takes as they are (`free`: a query, a text, a name), and not an order worded as a negation.
    pub fn negated(&self, phrase: &str, free: &[&str]) -> bool {
        let mut toks = tokens(phrase);
        for order in self.negated_orders.iter().chain(free.iter().map(|f| tokens(f)).collect::<Vec<_>>().iter()) {
            if order.is_empty() {
                continue;
            }
            if let Some(at) = toks.windows(order.len()).position(|w| w == order.as_slice()) {
                toks.drain(at..at + order.len());
            }
        }
        self.negations.iter().any(|n| toks.windows(n.len()).any(|w| w == n.as_slice()))
    }

    /// M56: the phrase begins, the polite words aside, with a word of this table. Elsewhere up to three words in front
    /// of a command are passed over; the first recognition of the cascade gets no such allowance, or a phrase of another
    /// language that ends like a command would be one.
    pub fn starts_known(&self, phrase: &str) -> bool {
        let bare = self.without_fillers(phrase);
        tokens(bare.as_deref().unwrap_or(phrase)).first().is_some_and(|w| self.known.contains(w))
    }

    /// The phrase without the name of the assistant and the polite words at its edges; `None` when it has none or
    /// nothing else (T36.4).
    pub fn without_fillers(&self, phrase: &str) -> Option<String> {
        let all = tokens(phrase);
        let (mut from, mut to) = (0, all.len());
        loop {
            let rest = &all[from..to];
            if let Some(f) = self.fillers.iter().find(|f| rest.len() > f.len() && rest.starts_with(f)) {
                from += f.len();
            } else if let Some(f) = self.fillers.iter().find(|f| rest.len() > f.len() && rest.ends_with(f)) {
                to -= f.len();
            } else {
                break;
            }
        }
        (from > 0 || to < all.len()).then(|| join(&all[from..to]))
    }

    /// T38.1: the command the words of the phrase tell, when the templates know no such sentence. A question or a
    /// negation orders nothing but what is asked about.
    pub fn cue(&self, phrase: &str) -> Option<Intent> {
        // T67.3c: a stem of a rule would take "көтерме" for "көтер".
        if self.negates(phrase) {
            return None;
        }
        let told = |p: &str| self.cues.tell(p);
        let found = told(phrase).or_else(|| told(&self.without_fillers(phrase)?))?;
        (found.ask || !self.hedged(phrase)).then_some(found.intent)
    }

    /// T67.3c: whether a word of the phrase is a word of the table negated. Such a phrase is read as written or not at
    /// all: a loose comparison would find another form of the word and do what was forbidden.
    fn negates(&self, phrase: &str) -> bool {
        tokens(phrase).iter().any(|w| self.negates_known(w))
    }

    /// T67.3c: a word the table does not know that is a word of it with a negative prefix or suffix put on.
    fn negates_known(&self, word: &str) -> bool {
        let (prefixes, suffixes) = negative_affixes(&self.lang);
        // A suffix counts on a known word too: "оқыма" ("do not read") is in the table for stopping.
        if word.char_indices().any(|(at, _)| self.known.contains(&word[..at]) && negative_ending(&word[at..], suffixes)) {
            return true;
        }
        !self.known.contains(word) && prefixes
            .iter()
            .filter_map(|p| word.strip_prefix(p))
            // Three letters at least: "отк" of a word torn apart is not "к" negated.
            .any(|rest| rest.chars().count() >= 3 && self.known.contains(rest))
    }

    /// Whether the phrase has one of the words of `list` (a word, or a run of characters in Chinese and Japanese).
    fn has(list: &[Vec<String>], phrase: &str) -> bool {
        let toks = tokens(phrase);
        list.iter().any(|h| toks.windows(h.len()).any(|w| w == h.as_slice()))
    }

    fn asks_for_desktop(&self, phrase: &str) -> bool {
        let (all, bare) = (tokens(phrase), self.without_fillers(phrase).map(|b| tokens(&b)));
        self.desktop_phrases.iter().any(|d| *d == all || bare.as_ref() == Some(d))
    }

    /// A hit that does something dangerous counts only in a phrase that neither negates nor asks.
    fn careful(&self, found: Match, phrase: &str) -> Match {
        match &found {
            Match::Hit(i) if is_dangerous_hit(&i.tool, &i.args) && self.hedged(phrase) => Match::None,
            // T36.4: "mute the microphone" is not the loudness, and "wind forward a minute" is not the next track.
            // T38.2: "alle Fenster minimieren" holds "Fenster minimieren": what asks for the desktop is not one window.
            Match::Hit(i) if i.tool == "window" && self.asks_for_desktop(phrase) => Match::None,
            Match::Hit(i) if i.tool == "volume" && Table::has(&self.microphone_words, phrase) => Match::None,
            // T72.1: "press the button mute the microphone" is no press on the screen.
            Match::Hit(i) if i.tool == "press_button" && Table::has(&self.microphone_words, phrase) => Match::None,
            Match::Hit(i) if i.tool == "media" && i.args.get("op").and_then(Value::as_str) != Some("seek") && Table::has(&self.seek_words, phrase) => Match::None,
            // "Explain why the sky is blue" is a question for the model, not work on the selected text.
            Match::Hit(i) if i.tool == "text_transform" && self.hedged(phrase) && !self.is_written_bare(phrase) => Match::None,
            _ => found,
        }
    }

    /// `matches` with the clock given: a time of the day without a day is the next such time after `now`.
    /// M51 (DATA_MODEL.md 12.4b): a phrase no template fits as written is tried once more with its misheard words put
    /// right ([`Table::fixed`]); only a hit of that counts. Otherwise the phrase stays as it was ("найди ключи" is a
    /// search) and only then is matched loosely.
    pub fn matches_at(&self, phrase: &str, now: &crate::assistant::Local) -> Match {
        // T65.7: a loudness or a brightness said in Kazakh words ("дыбысты елу пайыз") is matched with digits.
        let digits = (self.lang == "kk").then(|| super::kk_grammar::level_digits(phrase)).flatten();
        let phrase = digits.as_deref().unwrap_or(phrase);
        let found = self.matches_said(phrase, now, false);
        if found != Match::None {
            // T56: "открой настройке" fits "open {name}" too; only an ending is put right there ("фотошоп" is no "фото").
            return match &found {
                Match::Hit(i) if APP_TOOLS.contains(&i.tool.as_str()) => match self.slipped(phrase, false) {
                    Match::None => found,
                    written => written,
                },
                _ => found,
            };
        }
        if self.negates(phrase) {
            return Match::None;
        }
        match self.fixed(phrase).map(|f| self.matches_said(&f, now, false)) {
            // What is dangerous is never done on a word put right: such a phrase goes the way of a guess, with a "yes".
            Some(Match::Hit(i)) if !is_dangerous_hit(&i.tool, &i.args) => Match::Hit(i),
            _ => match self.matches_said(phrase, now, true) {
                Match::None => self.slipped(phrase, true),
                loose => loose,
            },
        }
    }

    /// T56 step 2a: a command said whole but with one word slightly wrong, as a recognition writes it: another last
    /// letter ("открой настройке") or letters too many ("что естьст память"). Only a sentence of the table with no
    /// slot, word for word apart from that one, never the first word (the verb has [`Table::near_verb`]), never a word
    /// the table knows, never a command that is dangerous or has to be said exactly; two readings are none.
    fn slipped(&self, phrase: &str, extra: bool) -> Match {
        for said in self.without_fillers(phrase).iter().map(String::as_str).chain([phrase]) {
            let toks = tokens(said);
            if toks.len() < 2 {
                continue;
            }
            let mut found: Vec<Intent> = Vec::new();
            for c in &self.patterns {
                let [Piece::Lit(lit)] = c.pieces.as_slice() else { continue };
                if lit.len() != toks.len() {
                    continue;
                }
                let mut wrong = lit.iter().zip(&toks).enumerate().filter(|(_, (word, heard))| word != heard);
                let (Some((at, (word, heard))), None) = (wrong.next(), wrong.next()) else { continue };
                let (tool, args) = &self.intents[c.intent];
                if at == 0 || self.known.contains(heard.as_str()) || is_exact_only(tool, args) || negated_form(&self.lang, heard, word) || !slip(heard, word, extra) {
                    continue;
                }
                if let Some(intent) = self.intent(c.intent, &[]).filter(|i| !is_dangerous_hit(&i.tool, &i.args)) {
                    found.push(intent);
                }
            }
            if let hit @ Match::Hit(_) = self.careful(unique(found.iter().collect()), phrase) {
                return hit;
            }
        }
        Match::None
    }

    /// M51: the phrase as [`Table::matches_at`] understood it: put right when only that fits, else `None`.
    pub fn fixed_if_used(&self, phrase: &str) -> Option<String> {
        let now = crate::assistant::Local::now();
        if self.matches_said(phrase, &now, false) != Match::None {
            return None;
        }
        self.fixed(phrase).filter(|f| matches!(self.matches_said(f, &now, false), Match::Hit(i) if !is_dangerous_hit(&i.tool, &i.args)))
    }

    /// M51: every template of a raw table as it is matched: `{v:group}` turned into each verb of the group (for
    /// tests and checks that read the JSON of a table).
    pub fn expand_raw(table: &Value, pattern: &str) -> Vec<String> {
        let verbs: std::collections::BTreeMap<String, Vec<String>> = serde_json::from_value(table["verbs"].clone()).unwrap_or_default();
        expand_verbs(pattern, &verbs).unwrap_or_else(|_| vec![pattern.to_string()])
    }

    /// M51: the phrase with what is often misheard put right: the `fixes` of the table, then a first word that is near
    /// a verb of the groups. A word of a group or of a template is never changed, and a word as near to a verb as to
    /// its opposite ("ыключи": включи or выключи) is left as it is. `None` when nothing changes.
    pub fn fixed(&self, phrase: &str) -> Option<String> {
        let mut toks = tokens(phrase);
        let mut changed = false;
        for (heard, meant) in &self.fixes {
            if heard.len() == 1 && self.known.contains(&heard[0]) {
                continue;
            }
            let mut at = 0;
            while at + heard.len() <= toks.len() {
                if toks[at..at + heard.len()] == heard[..] {
                    toks.splice(at..at + heard.len(), meant.iter().cloned());
                    at += meant.len();
                    changed = true;
                } else {
                    at += 1;
                }
            }
        }
        // The first word after the name of the assistant and the polite words.
        let mut first = 0;
        while let Some(f) = self.fillers.iter().find(|f| toks.len() > first + f.len() && toks[first..].starts_with(f)) {
            first += f.len();
        }
        if let Some(verb) = toks.get(first).and_then(|w| self.near_verb(w)) {
            toks[first] = verb;
            changed = true;
        }
        changed.then(|| join(&toks))
    }

    /// M51: the one verb of the groups a word that is no word of this table is a slip of: at most one letter away
    /// (two for a word longer than six letters). A word of Chinese or Japanese (one character) and a short word are
    /// not guessed; neither is a word near two verbs, or near a verb and its opposite.
    pub fn near_verb(&self, word: &str) -> Option<String> {
        let chars: Vec<char> = word.chars().collect();
        if chars.len() < 3 || chars.iter().any(|c| is_cjk(*c) || c.is_ascii_digit()) || self.known.contains(word) {
            return None;
        }
        let limit = if chars.len() <= 6 { 1 } else { 2 };
        let mut best: Vec<(usize, &str, &str)> = Vec::new();
        for (group, verb) in &self.verbs {
            let [verb] = verb.as_slice() else { continue };
            let d = distance(&chars, &verb.chars().collect::<Vec<_>>());
            if d > limit || negated_form(&self.lang, word, verb) {
                continue;
            }
            match best.first().map(|b| b.0) {
                Some(b) if d > b => {}
                Some(b) if d < b => best = vec![(d, group, verb)],
                _ => best.push((d, group, verb)),
            }
        }
        let words: std::collections::HashSet<&str> = best.iter().map(|b| b.2).collect();
        let flips = best.iter().any(|a| best.iter().any(|b| opposite(a.1, b.1)));
        (words.len() == 1 && !flips).then(|| best[0].2.to_string())
    }

    fn matches_said(&self, phrase: &str, now: &crate::assistant::Local, loose: bool) -> Match {
        // The words of a text that is typed or kept stay as they were said; any other command is matched without the
        // fillers.
        if let Some(bare) = self.without_fillers(phrase) {
            match self.careful(self.matches_whole(&bare, now, loose), phrase) {
                Match::Hit(i) if !matches!(i.tool.as_str(), "type_text" | "list_add" | "memory_add" | "remind" | "calc") => return Match::Hit(i),
                _ => {}
            }
        }
        self.careful(self.matches_whole(phrase, now, loose), phrase)
    }

    fn matches_whole(&self, phrase: &str, now: &crate::assistant::Local, loose: bool) -> Match {
        let toks = tokens(phrase);
        if toks.is_empty() {
            return Match::None;
        }
        // A reminder with a time said in any order ("напомни в 2215 сделать X"): the time is worked out here, not guessed by the model.
        // "Remind me in 10 minutes with a timer" asks for the timer.
        let timer = phrase.to_lowercase().contains("таймер") || phrase.to_lowercase().contains("timer");
        if let Some(intent) = super::timephrase::remind_intent(phrase, &self.remind_leads, now).filter(|_| !timer) {
            return Match::Hit(intent);
        }
        // T72.12: "выключи компьютер через час": the delay is worked out by the shared time parser, whatever its words.
        if let Some((minutes, rest)) = super::timephrase::relative_minutes(phrase).filter(|(_, rest)| !rest.trim().is_empty()) {
            if let Match::Hit(i) = self.matches_whole(&rest, now, loose) {
                if i.tool == "system" && i.args.get("op").and_then(|o| o.as_str()) == Some("shutdown") {
                    let args = Map::from_iter([("op".to_string(), json!("shutdown_in")), ("minutes".to_string(), json!(minutes))]);
                    return Match::Hit(Intent { tool: "system".into(), args });
                }
            }
        }
        // Arithmetic first: its phrase has digits and signs, nothing else in the table looks like it.
        if let Some(expr) = super::calc::extract(phrase, &self.calc_leads) {
            return Match::Hit(Intent { tool: "calc".into(), args: Map::from_iter([("expr".to_string(), json!(expr))]) });
        }
        // Exact templates. T67.1a: the whole phrase, never a piece of a longer one: up to MAX_LEAD words in front are
        // passed over only when they carry no meaning ("please", "can you").
        let mut hits: Vec<(usize, usize, Intent)> = Vec::new(); // (weight, lead, intent)
        for c in &self.patterns {
            // M50: a command of the PC gets no words in front at all.
            let leads = if self.whole_only(c) { 0 } else { MAX_LEAD.min(toks.len().saturating_sub(1)) };
            for lead in 0..=leads {
                if lead > 0 && !self.meaningless(&toks[..lead]) {
                    continue;
                }
                if let Some(slots) = match_pieces(&c.pieces, &toks[lead..]) {
                    if let Some(intent) = self.intent(c.intent, &slots) {
                        hits.push((c.weight, lead, intent));
                        break;
                    }
                }
            }
        }
        if let Some(best) = hits.iter().map(|h| (h.0, usize::MAX - h.1)).max() {
            let top: Vec<&Intent> = hits.iter().filter(|h| (h.0, usize::MAX - h.1) == best).map(|h| &h.2).collect();
            return unique(top);
        }
        if loose { self.fuzzy(&toks) } else { Match::None }
    }

    /// A template of an M50 command matches only as the whole phrase (the filler words aside): a word in front may be
    /// the opposite verb ("закрой блокнот" is no "блокнот", "关闭记事本" no "记事本").
    fn whole_only(&self, c: &Compiled) -> bool {
        let (tool, args) = &self.intents[c.intent];
        is_m50(tool, args)
    }

    /// T67.1a: words that may stand around a command without changing it: polite words and the free words of the cues.
    fn meaningless(&self, words: &[String]) -> bool {
        self.cues.only_free(words) || words.iter().all(|w| self.fillers.iter().any(|f| f.len() == 1 && f[0] == *w))
    }

    /// The phrase is a template as it is written, with no word added: nothing in it names a place (T36.1, "现在几点").
    pub fn is_written(&self, phrase: &str) -> bool {
        let toks = tokens(phrase);
        self.patterns.iter().any(|c| matches!(c.pieces.as_slice(), [Piece::Lit(lit)] if *lit == toks))
    }

    /// T70.11: `is_written`, the name of the assistant and polite words aside.
    pub fn is_written_bare(&self, phrase: &str) -> bool {
        self.is_written(phrase) || self.without_fillers(phrase).is_some_and(|bare| self.is_written(&bare))
    }

    fn fuzzy(&self, toks: &[String]) -> Match {
        // T77.7: a word of stop only sounds like another command ("ストップ" is not "スキップ"): the one guess for it is the
        // one that stops the music too (T77.10).
        let stopping = self.is_stop_word(toks);
        let phrase_chars: usize = toks.iter().map(|t| t.chars().count()).sum();
        let mut scored: Vec<(f64, Intent)> = Vec::new();
        for c in &self.patterns {
            let [Piece::Lit(lit)] = c.pieces.as_slice() else { continue };
            // T36.1: "how much time does it take to ..." is no question about the clock: these match as written only.
            let (tool, args) = &self.intents[c.intent];
            // M50: a word apart is another command ("close notepad" is no "open notepad", "cut the pc" no Ctrl+X).
            if is_m50(tool, args) {
                continue;
            }
            // "Describe my screen" is no screenshot, and the Kazakh "switch off" is a letter away from "copy".
            if is_exact_only(tool, args) || matches!(tool.as_str(), "screenshot" | "reply_action") || tool == "status" && matches!(args.get("topic").and_then(Value::as_str), Some("time" | "date")) {
                continue;
            }
            // T67.1a: every word heard is a word of the template; a misheard one is allowed, an extra one is not.
            if toks.len() > lit.len() + MAX_EXTRA {
                continue;
            }
            let (mut at, mut matched, mut ok) = (0usize, 0.0f64, true);
            let mut extra: Vec<String> = Vec::new();
            for word in lit {
                match (at..toks.len()).find(|&j| !negated_form(&self.lang, word, &toks[j]) && word_sim(word, &toks[j]) >= FUZZY_THRESHOLD) {
                    Some(j) => {
                        matched += word.chars().count() as f64 * word_sim(word, &toks[j]);
                        extra.extend(toks[at..j].iter().cloned());
                        at = j + 1;
                    }
                    None => {
                        ok = false;
                        break;
                    }
                }
            }
            extra.extend(toks[at.min(toks.len())..].iter().cloned());
            // T67.1a: a word the template has no place for must carry no meaning.
            ok = ok && (extra.is_empty() || self.meaningless(&extra));
            if ok {
                if let Some(intent) = self.intent(c.intent, &[]).filter(|i| !stopping || stops_music(i)) {
                    scored.push((matched / phrase_chars.max(1) as f64, intent));
                }
            }
        }
        let Some(best) = scored.iter().map(|s| s.0).fold(None, |m: Option<f64>, x| Some(m.map_or(x, |y| y.max(x)))) else {
            return Match::None;
        };
        unique(scored.iter().filter(|s| best - s.0 < TIE_MARGIN).map(|s| &s.1).collect())
    }

    /// T32.H.2: readings of a phrase whose command was heard wrong ("за кровь хром" for "закрой хром"), each with its
    /// distance in sounds, nearest first. Only commands of programs (the verb is compared, the rest is the name) and
    /// short commands of sound and music (the whole phrase). The caller acts only when exactly one of the nearest
    /// readings can be done on this PC.
    pub fn near_commands(&self, phrase: &str) -> Vec<(usize, Intent)> {
        let stopping = self.is_stop_word(&tokens(phrase));
        self.near_within(phrase, 0).into_iter().map(|(d, intent, _)| (d, intent)).filter(|(_, i)| !stopping || stops_music(i)).collect()
    }

    /// The words are a word of stop as the table writes it.
    fn is_stop_word(&self, toks: &[String]) -> bool {
        self.guide_controls.iter().any(|(kind, list)| *kind == "stop" && list.iter().any(|w| w.as_slice() == toks))
    }

    /// T47.4: readings of a phrase a little further away than [`Table::near_commands`] allows (`slack` more sounds),
    /// each with the words of the command as this table says it (of a program: its verb, "открой"): what Aisana asks
    /// back instead of "didn't get".
    pub fn guesses(&self, phrase: &str, slack: usize) -> Vec<(usize, Intent, String)> {
        self.near_within(phrase, slack)
    }

    fn near_within(&self, phrase: &str, slack: usize) -> Vec<(usize, Intent, String)> {
        let toks = tokens(phrase);
        if toks.is_empty() || toks.len() > MAX_NEAR_WORDS || self.negates(phrase) {
            return Vec::new();
        }
        let mut out: Vec<(usize, Intent, String)> = Vec::new();
        for c in &self.patterns {
            let tool = self.intents[c.intent].0.as_str();
            match c.pieces.as_slice() {
                [Piece::Lit(said_verb), Piece::Slot(slot)] if APP_TOOLS.contains(&tool) => {
                    let verb = sound(said_verb);
                    // The verb may have come apart into up to three words; the name of the program stays behind it.
                    for k in 1..toks.len().min(4) {
                        if negated_form(&self.lang, &toks[..k].concat(), &said_verb.concat()) {
                            continue;
                        }
                        let d = distance(&sound(&toks[..k]), &verb);
                        if d <= allowed(verb.len()) + slack {
                            if let Some(intent) = self.intent(c.intent, &[(slot.clone(), toks[k..].to_vec())]) {
                                // The verb only: the caller names the program as this PC calls it.
                                out.push((d, intent, join(said_verb)));
                            }
                        }
                    }
                }
                [Piece::Lit(words)] if SOFT_TOOLS.contains(&tool) && !is_exact_only(tool, &self.intents[c.intent].1) && toks.len().abs_diff(words.len()) <= 1 => {
                    if negated_form(&self.lang, &toks.concat(), &words.concat()) || toks.len() == words.len() && toks.iter().zip(words).any(|(heard, word)| negated_form(&self.lang, heard, word)) {
                        continue;
                    }
                    let said = sound(words);
                    let d = distance(&sound(&toks), &said);
                    if d <= allowed(said.len()) + slack {
                        if let Some(intent) = self.intent(c.intent, &[]) {
                            out.push((d, intent, join(words)));
                        }
                    }
                }
                _ => {}
            }
        }
        out.sort_by_key(|x| x.0);
        out
    }

    /// T32.H.2: the words of frequent commands, for the recognition to expect them (its initial prompt): the name of the
    /// assistant, then the command words of the templates, a template of each intent in turn, up to [`PROMPT_CHARS`].
    /// Each is a sentence of its own: given a list with commas, the recognition wrote commands with commas and said parts
    /// of the list back on silence.
    pub fn stt_prompt(&self) -> String {
        let mut words: Vec<String> = vec![if matches!(self.lang.as_str(), "ru" | "kk") { "Айсана" } else { "Aisana" }.to_string()];
        let mut length = words[0].chars().count();
        let leads: Vec<Vec<String>> = PROMPT_TOOLS
            .iter()
            .flat_map(|tool| {
                // Of the work on a text only the translation is frequent enough to be named.
                let frequent = move |(t, args): &(String, Map<String, Value>)| t == tool && !is_exact_only(t, args) && !is_m50(t, args) && (t != "text_transform" || args.get("op").and_then(Value::as_str) == Some("translate"));
                (0..self.intents.len()).filter(move |i| frequent(&self.intents[*i])).map(|i| {
                    self.patterns
                        .iter()
                        .filter(|c| c.intent == i)
                        .filter_map(|c| match c.pieces.first() {
                            Some(Piece::Lit(lit)) => Some(join(lit)),
                            _ => None,
                        })
                        .collect()
                })
            })
            .collect();
        for round in 0..leads.iter().map(Vec::len).max().unwrap_or(0) {
            for word in leads.iter().filter_map(|l| l.get(round)) {
                let mut chars = word.chars();
                let sentence: String = chars.next().into_iter().flat_map(char::to_uppercase).chain(chars).collect();
                let more = sentence.chars().count() + 2;
                if length + more < PROMPT_CHARS && !words.contains(&sentence) {
                    length += more;
                    words.push(sentence);
                }
            }
        }
        format!("{}.", words.join(". "))
    }

    /// What is said during a guide: the whole phrase is "next", "back", "stop" or "done" (T27.5).
    pub fn guide_control(&self, phrase: &str) -> Option<&'static str> {
        let toks = tokens(phrase);
        self.guide_controls.iter().find(|(_, list)| list.contains(&toks)).map(|(k, _)| *k)
    }

    pub fn name_verbs(&self) -> &[Vec<String>] {
        &self.name_verbs
    }

    pub fn desktop_phrases(&self) -> &[Vec<String>] {
        &self.desktop_phrases
    }

    /// The words of this language that make an element dangerous to press.
    pub fn danger_words(&self) -> &[String] {
        &self.danger_words
    }

    /// A spoken answer to a confirmation: `Some(true)` yes, `Some(false)` no, `None` neither.
    pub fn answer(&self, phrase: &str) -> Option<bool> {
        let toks = tokens(phrase);
        // An answer is short. A sentence that merely begins with "yes" (a song, a talk in the room) confirms nothing.
        if toks.len() > MAX_ANSWER_WORDS {
            return None;
        }
        let first = |list: &Vec<Vec<String>>| list.iter().any(|w| toks.len() >= w.len() && toks[..w.len()] == w[..]);
        match (first(&self.yes), first(&self.no)) {
            (true, false) => Some(true),
            (false, true) => Some(false),
            _ => None,
        }
    }
}

/// T76.9: the built-in table of a language, read once: the language of the windows beside the one of the speech.
pub fn shared_table(lang: &str) -> std::sync::Arc<Table> {
    static READ: std::sync::Mutex<Vec<(String, std::sync::Arc<Table>)>> = std::sync::Mutex::new(Vec::new());
    let mut read = READ.lock().unwrap();
    if let Some((_, table)) = read.iter().find(|(l, _)| l == lang) {
        return table.clone();
    }
    let table = std::sync::Arc::new(Table::parse(super::host::table_text(lang)).expect("a built-in table"));
    read.push((lang.to_string(), table.clone()));
    table
}

/// One distinct intent is a hit, several are ambiguous.
fn unique(found: Vec<&Intent>) -> Match {
    let mut out: Vec<Intent> = Vec::new();
    for i in found {
        if !out.contains(i) {
            out.push(i.clone());
        }
    }
    match out.len() {
        0 => Match::None,
        1 => Match::Hit(out.remove(0)),
        _ => Match::Ambiguous(out),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_tables_carry_guide_controls_and_danger_words_and_the_m27_phrases_reach_their_tools() {
        use crate::voice::screenhelp::{all_danger_words, is_dangerous};
        let ru = Table::parse(crate::voice::host::table_text("ru")).unwrap();
        assert_eq!([ru.guide_control("стоп"), ru.guide_control("Дальше!"), ru.guide_control("назад"), ru.guide_control("готово"), ru.guide_control("привет")], [Some("stop"), Some("next"), Some("back"), Some("done"), None]);
        let words: Vec<&str> = all_danger_words().iter().map(String::as_str).collect();
        assert!(is_dangerous("Удалить всё", &words) && is_dangerous("削除する", &words) && is_dangerous("Delete", &words));
        assert!(!is_dangerous("Сохранить", &words) && !is_dangerous("保存", &words));
        let hit = |t: &Table, say: &str| match t.matches(say) {
            Match::Hit(i) => (i.tool, serde_json::Value::Object(i.args)),
            other => panic!("{say}: {other:?}"),
        };
        assert_eq!(hit(&ru, "где сохранить"), ("find_on_screen".to_string(), serde_json::json!({ "query": "сохранить" })));
        assert_eq!(hit(&ru, "не то"), ("find_on_screen".to_string(), serde_json::json!({ "next": true })));
        assert_eq!(hit(&ru, "покажи как сохранить в пдф"), ("guide".to_string(), serde_json::json!({ "goal": "сохранить в пдф" })));
        assert_eq!(hit(&ru, "нажми это"), ("ui_act".to_string(), serde_json::json!({ "action": "click", "target": "this" })));
        assert_eq!(hit(&ru, "прокрути вниз"), ("ui_act".to_string(), serde_json::json!({ "action": "scroll_down" })));
        assert_eq!(hit(&ru, "прочитай вслух").0, "read_aloud");
    }

    use super::*;

    fn en() -> Table {
        Table::parse(include_str!("../../../../shared/voice/en.json")).unwrap()
    }

    fn hit(t: &Table, say: &str) -> Intent {
        match t.matches(say) {
            Match::Hit(i) => i,
            other => panic!("{say:?} -> {other:?}"),
        }
    }

    #[test]
    fn status_phrases_reach_status_not_web_search_in_en_and_ru() {
        let ru = Table::parse(include_str!("../../../../shared/voice/ru.json")).unwrap();
        for (t, say, topic) in [
            (en(), "what is the weather", "weather"),
            (en(), "how much ram is free", "ram"),
            (en(), "next reminder", "next_reminder"),
            (ru.clone(), "какая погода", "weather"),
            (ru.clone(), "сколько места на диске", "disk"),
            (ru, "что сейчас играет", "media"),
        ] {
            let i = hit(&t, say);
            assert_eq!((i.tool.as_str(), i.args["topic"].as_str()), ("status", Some(topic)), "{say}");
        }
    }

    #[test]
    fn follow_up_phrases_in_en_and_ru() {
        let ru = Table::parse(include_str!("../../../../shared/voice/ru.json")).unwrap();
        for (t, say, kind) in [(en(), "copy it", "copy"), (en(), "insert it", "insert"), (en(), "speak it", "speak"), (en(), "another option", "again"), (ru.clone(), "вставь", "insert"), (ru.clone(), "скопируй", "copy"), (ru.clone(), "озвучь", "speak"), (ru.clone(), "скопируй", "copy"), (ru.clone(), "ещё вариант", "again")] {
            let i = hit(&t, say);
            assert_eq!((i.tool.as_str(), i.args["kind"].as_str()), ("reply_action", Some(kind)), "{say}");
        }
        // "and in German" is a translation; the agent continues the last answer when there is one.
        let i = hit(&ru, "а на немецкий");
        assert_eq!((i.tool.as_str(), i.args["op"].as_str(), i.args["lang"].as_str()), ("text_transform", Some("translate"), Some("de")));
        let i = hit(&en(), "and in german");
        assert_eq!((i.tool.as_str(), i.args["op"].as_str(), i.args["lang"].as_str()), ("text_transform", Some("translate"), Some("de")));
    }

    /// T79.1: "translate the selected text" names no language, in every language; sleep and units stay what they were.
    #[test]
    fn t791_a_translation_without_a_language() {
        macro_rules! table {
            ($lang:literal) => {
                Table::parse(include_str!(concat!("../../../../shared/voice/", $lang, ".json"))).unwrap()
            };
        }
        // T80: a table knows the Calculator by its own name.
        assert!(table!("ru").names_calculator("посчитай в калькуляторе 2 плюс 2") && !table!("ru").names_calculator("посчитай 2 плюс 2"));
        assert!(table!("en").names_calculator("open the calculator and add 2 and 2") && table!("de").names_calculator("rechne im taschenrechner 2 plus 2"));
        // T79.3: every phrase of the "Text" window of every table is its own, not the lyrics or "open the program ...".
        for raw in [
            include_str!("../../../../shared/voice/ru.json"), include_str!("../../../../shared/voice/en.json"), include_str!("../../../../shared/voice/kk.json"),
            include_str!("../../../../shared/voice/de.json"), include_str!("../../../../shared/voice/es.json"), include_str!("../../../../shared/voice/fr.json"),
            include_str!("../../../../shared/voice/pt.json"), include_str!("../../../../shared/voice/zh.json"), include_str!("../../../../shared/voice/ja.json"),
            include_str!("../../../../shared/voice/hi.json"), include_str!("../../../../shared/voice/ar.json"),
        ] {
            let table = Table::parse(raw).unwrap();
            let json: Value = serde_json::from_str(raw).unwrap();
            let rows = json["intents"].as_array().unwrap().iter().filter(|row| row["tool"] == "text_panel");
            let patterns: Vec<&str> = rows.flat_map(|row| row["patterns"].as_array().unwrap().iter().filter_map(Value::as_str)).collect();
            assert!(patterns.len() >= 2, "{}", json["lang"]);
            for say in patterns {
                assert_eq!(hit(&table, say).tool, "text_panel", "{say}");
            }
        }
        let cases: [(Table, &[&str]); 11] = [
            (table!("ru"), &["переведи", "переведи это", "переведи выделенное", "переведи выделенный текст", "переведи в выделенный текст", "что тут написано"]),
            (table!("en"), &["translate", "translate the selected text"]),
            (table!("kk"), &["аудар", "белгіленген мәтінді аудар"]),
            (table!("de"), &["übersetze den markierten text"]),
            (table!("es"), &["traduce el texto seleccionado"]),
            (table!("fr"), &["traduis le texte sélectionné"]),
            (table!("pt"), &["traduza o texto selecionado"]),
            (table!("zh"), &["翻译选中的文字"]),
            (table!("ja"), &["選択したテキストを翻訳して"]),
            (table!("hi"), &["चुने हुए पाठ का अनुवाद करो"]),
            (table!("ar"), &["ترجم النص المحدد"]),
        ];
        for (table, phrases) in &cases {
            for say in *phrases {
                let i = hit(table, say);
                assert_eq!((i.tool.as_str(), i.args["op"].as_str(), i.args.get("lang").and_then(|v| v.as_str())), ("text_transform", Some("translate"), None), "{say}");
            }
        }
        let ru = &cases[0].0;
        for say in ["переведи в сон", "переведи в спящий режим"] {
            assert_ne!(hit(ru, say).tool, "text_transform", "{say}");
        }
        assert_eq!(hit(ru, "переведи 5 км в мили").tool, "convert");
        assert_eq!(hit(ru, "переведи на казахский").args["lang"].as_str(), Some("kk"));
    }

    #[test]
    fn lyrics_window_phrases_hide_and_show_in_en_and_ru() {
        let ru = Table::parse(include_str!("../../../../shared/voice/ru.json")).unwrap();
        for (t, say, show) in [
            (en(), "hide lyrics", false),
            (en(), "show the lyrics", true),
            (ru.clone(), "скрой текст песни", false),
            (ru, "покажи текст песни", true),
        ] {
            let i = hit(&t, say);
            assert_eq!((i.tool.as_str(), i.args["show"].as_bool()), ("lyrics_window", Some(show)), "{say}");
        }
    }

    /// The eval phrases (`shared/voice/eval`) through the phrase tables, without a model: what the fast path answers right, what
    /// it answers wrong (a template that swallowed a phrase of another tool) and what it leaves to the model. A wrong answer of
    /// the fast path is a bug of the table (the model never gets a say). `cargo test -p aisana-core eval_phrases -- --nocapture`.
    #[test]
    fn eval_phrases_through_the_tables() {
        use std::collections::BTreeMap;
        let sets: [(&str, &str, &str); 11] = [
            ("en", include_str!("../../../../shared/voice/en.json"), include_str!("../../../../shared/voice/eval/en.json")),
            ("zh", include_str!("../../../../shared/voice/zh.json"), include_str!("../../../../shared/voice/eval/zh.json")),
            ("hi", include_str!("../../../../shared/voice/hi.json"), include_str!("../../../../shared/voice/eval/hi.json")),
            ("es", include_str!("../../../../shared/voice/es.json"), include_str!("../../../../shared/voice/eval/es.json")),
            ("ar", include_str!("../../../../shared/voice/ar.json"), include_str!("../../../../shared/voice/eval/ar.json")),
            ("fr", include_str!("../../../../shared/voice/fr.json"), include_str!("../../../../shared/voice/eval/fr.json")),
            ("pt", include_str!("../../../../shared/voice/pt.json"), include_str!("../../../../shared/voice/eval/pt.json")),
            ("ru", include_str!("../../../../shared/voice/ru.json"), include_str!("../../../../shared/voice/eval/ru.json")),
            ("de", include_str!("../../../../shared/voice/de.json"), include_str!("../../../../shared/voice/eval/de.json")),
            ("ja", include_str!("../../../../shared/voice/ja.json"), include_str!("../../../../shared/voice/eval/ja.json")),
            ("kk", include_str!("../../../../shared/voice/kk.json"), include_str!("../../../../shared/voice/eval/kk.json")),
        ];
        let now = crate::assistant::Local::new(2026, 11, 25, 14, 30).unwrap();
        // Expected arguments must be among the answered ones (strings without case), as `tools/voice-eval.mjs` compares. Names
        // of programs, pages, buttons and the words to search come as spoken (the tools resolve them against the PC), so only
        // the fixed arguments are compared; arithmetic is compared by its value.
        let args_ok = |tool: &str, want: &Map<String, Value>, got: &Map<String, Value>| {
            if tool == "calc" {
                let (a, b) = (want.get("expr").and_then(|v| v.as_str()), got.get("expr").and_then(|v| v.as_str()));
                return matches!((a, b), (Some(a), Some(b)) if super::super::calc::eval(a).is_ok() && super::super::calc::eval(a) == super::super::calc::eval(b));
            }
            let spoken = |k: &str| {
                matches!(
                    (tool, k),
                    ("open_app" | "close_app" | "switch_app" | "go_page" | "press_button" | "open_site" | "type_text" | "list_add" | "list_show" | "list_remove" | "remind" | "memory_add" | "memory_remove" | "ask" | "screen_ask" | "ha" | "mode_run", _)
                        | ("web_search", "query")
                        | ("text_transform", "lang")
                )
            };
            want.iter().filter(|(k, _)| !spoken(k)).all(|(k, v)| got.get(k).is_some_and(|g| g == v || g.to_string().trim_matches('"').to_lowercase() == v.to_string().trim_matches('"').to_lowercase()))
        };
        let mut per_tool: BTreeMap<String, (u32, u32, u32)> = BTreeMap::new();
        // A hit the tools refuse goes to the model (the pipeline asks it): only a hit that would run can be wrong.
        let runs = |lang: &str, say: &str, i: &Intent| {
            let ctx = crate::voice::intent_eval::eval_context(lang);
            let raw = crate::voice::tools::RawCall { tool: i.tool.clone(), args: Value::Object(i.args.clone()) };
            matches!(crate::voice::tools::validate(&raw, &ctx), crate::voice::tools::Resolved::Ready(_)) && !crate::voice::intent_eval::unsupported(&i.tool, &raw.args) && !say.is_empty()
        };
        let mut wrong: Vec<String> = Vec::new();
        for (lang, table, eval) in sets {
            let table = Table::parse(table).unwrap();
            let items: Vec<Value> = serde_json::from_str(eval).unwrap();
            let (mut ok, mut bad, mut miss) = (0, 0, 0);
            for item in &items {
                let (say, tool) = (item["say"].as_str().unwrap(), item["tool"].as_str().unwrap());
                let want = item.get("args").and_then(|a| a.as_object()).cloned().unwrap_or_default();
                let slot = per_tool.entry(tool.to_string()).or_default();
                match table.matches_at(say, &now) {
                    Match::Hit(i) if i.tool == "status" && i.args.get("topic").and_then(|t| t.as_str()) == Some("weather") && table.names_other_place(say, Some("Almaty")) => {
                        miss += 1;
                        slot.2 += 1;
                    }
                    Match::Hit(i) if i.tool == tool && args_ok(tool, &want, &i.args) => {
                        ok += 1;
                        slot.0 += 1;
                    }
                    // "The weather tomorrow" is the weather of that day (the pipeline picks it), and a theme without a
                    // target is the theme of Windows.
                    Match::Hit(i) if i.tool == tool && tool == "status" && want.get("topic").and_then(Value::as_str) == Some("weather_tomorrow") && i.args.get("topic").and_then(Value::as_str) == Some("weather") => {
                        ok += 1;
                        slot.0 += 1;
                    }
                    Match::Hit(i) if i.tool == tool && tool == "system_theme" && args_ok(tool, &want.iter().filter(|(k, _)| *k != "target").map(|(k, v)| (k.clone(), v.clone())).collect(), &i.args) => {
                        ok += 1;
                        slot.0 += 1;
                    }
                    // M50: a program that is not installed but is a site of `sites.json` opens that site.
                    Match::Hit(i) if i.tool == "open_app" && tool == "open_site" && i.args.get("name").and_then(Value::as_str).and_then(crate::voice::sites::url_of).zip(want.get("domain").and_then(Value::as_str)).is_some_and(|(url, d)| url.ends_with(d)) => {
                        ok += 1;
                        slot.0 += 1;
                    }
                    // The fast path gave an answer that is not the one of the set (another tool, or other fixed arguments).
                    Match::Hit(i) if runs(lang, say, &i) => {
                        bad += 1;
                        slot.1 += 1;
                        wrong.push(format!("{lang}: {say:?} -> {} {:?}, wanted {tool} {want:?}", i.tool, i.args));                    }
                    _ => {
                        miss += 1;
                        slot.2 += 1;
                    }
                }
            }
            println!("eval {lang}: {} phrases, fast path right {ok}, wrong {bad}, left to the model {miss}", items.len());
        }
        println!("per tool (right / wrong / model): {per_tool:?}");
        for w in &wrong {
            println!("WRONG {w}");
        }
        // Arithmetic is understood by the table, and no phrase of ru or en is answered wrongly.
        assert!(per_tool["calc"].0 >= 7, "calc fast path: {:?}", per_tool["calc"]);
        let bad_ru_en: Vec<&String> = wrong.iter().filter(|w| w.starts_with("ru:") || w.starts_with("en:")).collect();
        assert!(bad_ru_en.is_empty(), "{bad_ru_en:#?}");
    }

    /// T23.B: arithmetic is the fast path; a question is for the model (`ask`), never the web; a search stays a search.
    #[test]
    fn ten_phrases_in_two_languages_go_to_calc_ask_or_search() {
        let ru = Table::parse(include_str!("../../../../shared/voice/ru.json")).unwrap();
        let en = en();
        let calc = |t: &Table, say: &str, expr: &str| {
            let i = hit(t, say);
            assert_eq!((i.tool.as_str(), i.args["expr"].as_str()), ("calc", Some(expr)), "{say}");
        };
        calc(&ru, "54 умножить на 114", "54 умножить на 114");
        calc(&ru, "Сколько будет 15 процентов от 200?", "15 процентов от 200");
        calc(&ru, "посчитай корень из 144", "корень из 144");
        calc(&en, "calculate 54 times 114", "54 times 114");
        calc(&en, "What is 2 plus 2?", "2 plus 2");
        // Questions are not commands of the table: the model answers them with `ask`.
        for (t, say) in [(&ru, "сколько дней в високосном году"), (&ru, "почему небо голубое"), (&en, "how many days are in a leap year"), (&en, "what is the capital of France")] {
            assert_eq!(t.matches(say), Match::None, "{say}");
        }
        // A real search request still searches.
        let i = hit(&en, "search for cat videos");
        assert_eq!((i.tool.as_str(), i.args["query"].as_str()), ("web_search", Some("cat videos")));
    }

    #[test]
    fn weather_other_place_in_all_11_languages() {
        let cases: [(&str, &str, &str); 11] = [
            (include_str!("../../../../shared/voice/en.json"), "how is the weather", "what is the weather in Paris"),
            (include_str!("../../../../shared/voice/ru.json"), "какая сейчас погода", "погода в Париже"),
            (include_str!("../../../../shared/voice/de.json"), "wie wird das wetter", "wie ist das wetter in Paris"),
            (include_str!("../../../../shared/voice/fr.json"), "quel temps fait-il", "quel temps fait-il à Paris"),
            (include_str!("../../../../shared/voice/es.json"), "cómo está el clima", "qué tiempo hace en París"),
            (include_str!("../../../../shared/voice/pt.json"), "qual é o clima", "como está o tempo em Paris"),
            (include_str!("../../../../shared/voice/ar.json"), "ما حالة الطقس", "كيف الطقس في باريس"),
            (include_str!("../../../../shared/voice/hi.json"), "मौसम बताओ", "पेरिस में मौसम कैसा है"),
            (include_str!("../../../../shared/voice/ja.json"), "天気はどう", "パリの天気はどう"),
            (include_str!("../../../../shared/voice/zh.json"), "现在天气如何", "巴黎的天气怎么样"),
            (include_str!("../../../../shared/voice/kk.json"), "қазір ауа райы қалай", "Парижде ауа райы қандай"),
        ];
        for (raw, local, other) in cases {
            let t = Table::parse(raw).unwrap();
            let hit_local = hit(&t, local);
            assert_eq!((hit_local.tool.as_str(), hit_local.args["topic"].as_str()), ("status", Some("weather")), "{}: {local}", t.lang);
            assert!(!t.names_other_place(local, Some("Almaty")), "{}: {local}", t.lang);
            assert!(t.names_other_place(other, Some("Almaty")), "{}: {other}", t.lang);
        }
    }

    /// T23.B: the phrases of the owner report go through the real tables, 21:00 on a Tuesday.
    #[test]
    fn reminder_times_of_the_report_come_from_the_table_not_the_model() {
        let now = crate::assistant::Local::new(2026, 11, 24, 21, 0).unwrap();
        let ru = Table::parse(include_str!("../../../../shared/voice/ru.json")).unwrap();
        let get = |t: &Table, say: &str| match t.matches_at(say, &now) {
            Match::Hit(i) => (i.tool, i.args["text"].as_str().unwrap().to_string(), i.args.get("time").and_then(|v| v.as_str()).map(String::from), i.args.get("inMinutes").and_then(|v| v.as_u64())),
            other => panic!("{say:?} -> {other:?}"),
        };
        let rem = |text: &str, time: Option<&str>, m: Option<u64>| ("remind".to_string(), text.to_string(), time.map(String::from), m);
        assert_eq!(get(&ru, "Напомни мне в 2215 сделать дюзен"), rem("сделать дюзен", Some("22:15"), None));
        assert_eq!(get(&ru, "напомни в 22.14 сделать дизайн"), rem("сделать дизайн", Some("22:14"), None));
        assert_eq!(get(&ru, "напомни мне в 22:14 сделать дизайн"), rem("сделать дизайн", Some("22:14"), None));
        assert_eq!(get(&ru, "напомни мне в 10 вечера позвонить"), rem("позвонить", Some("22:00"), None));
        assert_eq!(get(&ru, "напомни мне через 5 минут проверить чайник"), rem("проверить чайник", None, Some(5)));
        assert_eq!(get(&en(), "remind me to call mom in 5 minutes"), rem("call mom", None, Some(5)));
        // Without a time the table leaves a reminder to the model, as before.
        assert_eq!(ru.matches_at("напомни мне купить хлеб", &now), Match::None);
    }

    #[test]
    fn the_prompt_of_the_recognition_holds_the_command_words_of_every_language() {
        for lang in ["en", "zh", "hi", "es", "ar", "fr", "pt", "ru", "de", "ja", "kk"] {
            let prompt = Table::parse(crate::voice::host::table_text(lang)).unwrap().stt_prompt();
            assert!(prompt.chars().count() <= PROMPT_CHARS && prompt.split(". ").count() >= 8, "{lang}: {prompt}");
        }
        let ru = Table::parse(crate::voice::host::table_text("ru")).unwrap().stt_prompt();
        for word in ["Айсана.", "Открой.", "Закрой.", "Громче.", "Тише.", "Переведи"] {
            assert!(ru.contains(word), "{word}: {ru}");
        }
    }

    #[test]
    fn a_verb_heard_wrong_is_near_its_command_and_far_from_the_opposite_one() {
        let ru = Table::parse(crate::voice::host::table_text("ru")).unwrap();
        let near = ru.near_commands("за кровь хром");
        assert_eq!((near[0].0, near[0].1.tool.as_str()), (1, "close_app"), "{near:?}");
        assert!(near.iter().all(|(_, i)| i.tool == "close_app"), "{near:?}");
        // A short word, a long sentence and plain talk are not guessed.
        for say in ["тыща", "мы вчера за кровь отдали все что у нас было дома"] {
            assert_eq!(ru.near_commands(say), [], "{say}");
        }
    }

    #[test]
    fn normalisation_drops_punctuation_and_turns_number_words_into_digits() {
        assert_eq!(normalize("  Set a TIMER, for twenty-five minutes! "), "set a timer for 25 minutes");
        assert_eq!(normalize("Don't stop"), "dont stop");
        assert_eq!(normalize("таймер на пятнадцать минут"), "таймер на 15 минут");
        assert_eq!(tokens("打开计算器"), ["打", "开", "计", "算", "器"]);
    }

    #[test]
    fn exact_templates_fill_the_slots() {
        let t = en();
        assert_eq!(hit(&t, "Volume up").args["op"], "up");
        let i = hit(&t, "open Spotify");
        assert_eq!((i.tool.as_str(), i.args["name"].as_str()), ("open_app", Some("spotify")));
        // M50: the calculator is a program of Windows, opened by its own path.
        let i = hit(&t, "open Calculator");
        assert_eq!((i.tool.as_str(), i.args["target"].as_str()), ("open_system", Some("calculator")));
        let i = hit(&t, "set a timer for fifteen minutes");
        assert_eq!((i.tool.as_str(), i.args["minutes"].as_u64()), ("timer", Some(15)));
        let i = hit(&t, "search youtube for cat videos");
        assert_eq!((i.tool.as_str(), i.args["site"].as_str(), i.args["query"].as_str()), ("web_search", Some("youtube"), Some("cat videos")));
    }

    #[test]
    fn m22_templates_fill_the_arguments_the_tools_expect() {
        let t = en();
        let i = hit(&t, "remind me to call mom in 10 minutes");
        assert_eq!((i.tool.as_str(), i.args["text"].as_str(), i.args["inMinutes"].as_u64()), ("remind", Some("call mom"), Some(10)));
        let i = hit(&t, "translate to Russian");
        assert_eq!((i.tool.as_str(), i.args["op"].as_str(), i.args["lang"].as_str()), ("text_transform", Some("translate"), Some("ru")));
        let i = hit(&t, "add milk to shopping list");
        assert_eq!((i.tool.as_str(), i.args["item"].as_str(), i.args["list"].as_str()), ("list_add", Some("milk"), Some("shopping")));
        let i = hit(&t, "show shopping list");
        assert_eq!((i.tool.as_str(), i.args["list"].as_str()), ("list_show", Some("shopping")));
        // Left to the model: a day-less clock time, a reminder without a time, an unknown language, a fact (its case matters).
        for phrase in ["remind me to call mom at 9", "remind me to call mom", "translate to Klingon", "remember that Aigerim is my wife"] {
            assert!(!matches!(t.matches(phrase), Match::Hit(_)), "{phrase}");
        }
    }

    #[test]
    fn the_longest_literal_wins() {
        let t = en();
        // "go to {app}" also fits, but "go to page {name}" is longer.
        let i = hit(&t, "go to page media");
        assert_eq!((i.tool.as_str(), i.args["name"].as_str()), ("go_page", Some("media")));
        assert_eq!(hit(&t, "go to chrome").tool, "switch_app");
    }

    /// T56 step 2a: an ending or a few letters too many, the way a recognition writes a command.
    #[test]
    fn a_command_with_one_word_slightly_wrong_is_still_that_command() {
        let ru = Table::parse(crate::voice::host::table_text("ru")).unwrap();
        for (heard, written) in [("открой настройке", "открой настройки"), ("что естьст память", "что ест память")] {
            assert_eq!(hit(&ru, heard), hit(&ru, written), "{heard}");
        }
        // Another word, a slip in two words, a slip in a word the table knows: no command by this rule.
        for heard in ["открой настроение", "аткрой настройке", "что едят память"] {
            assert_eq!(ru.slipped(heard, true), Match::None, "{heard}");
        }
        let slip = |heard, word| super::slip(heard, word, true);
        assert!(slip("settingss", "settings") && slip("setting", "settings") && !slip("sitting", "settings") && !slip("stool", "steel"));
        assert!(!super::slip("фотошоп", "фото", false), "a longer name of a program stays that program");
    }

    #[test]
    fn t7210_the_version_of_windows_is_the_about_page() {
        let ru = Table::parse(include_str!("../../../../shared/voice/ru.json")).unwrap();
        for say in ["покажи версию windows", "покажи версию виндовс", "версия windows"] {
            let i = hit(&ru, say);
            assert_eq!((i.tool.as_str(), i.args["target"].as_str()), ("open_system", Some("about")), "{say}");
        }
        let i = hit(&en(), "show windows version");
        assert_eq!(i.args["target"], "about");
    }

    #[test]
    fn filler_words_before_a_template_are_skipped() {
        let t = en();
        let i = hit(&t, "can you open spotify");
        assert_eq!((i.tool.as_str(), i.args["name"].as_str()), ("open_app", Some("spotify")));
    }

    #[test]
    fn fuzzy_match_takes_extra_words_and_refuses_unrelated_text() {
        let t = en();
        assert_eq!(hit(&t, "can you make it louder").args["op"], "up");
        assert_eq!(hit(&t, "please lock my pc").args["op"], "lock");
        assert_eq!(t.matches("what is the capital of france today please"), Match::None);
        assert_eq!(t.matches(""), Match::None);
        assert_eq!(t.matches("..."), Match::None);
    }

    #[test]
    fn a_word_one_letter_off_is_not_enough_but_a_close_misspelling_is_not_needed_for_short_words() {
        assert!(trigram_sim("louder", "louder") == 1.0);
        assert!(trigram_sim("louder", "lauder") < FUZZY_THRESHOLD);
        assert!(trigram_sim("calculator", "calculators") >= FUZZY_THRESHOLD);
    }

    #[test]
    fn two_different_answers_of_equal_weight_are_ambiguous() {
        let t = Table::parse(
            r#"{"lang":"en","intents":[
              {"tool":"volume","args":{"op":"mute"},"patterns":["sound off"]},
              {"tool":"system","args":{"op":"sleep"},"patterns":["sound off"]},
              {"tool":"media","args":{"op":"next"},"patterns":["next"]} ]}"#,
        )
        .unwrap();
        match t.matches("sound off") {
            Match::Ambiguous(list) => assert_eq!(list.len(), 2),
            other => panic!("{other:?}"),
        }
        // The same template twice for the same intent is not ambiguous.
        let t = Table::parse(r#"{"lang":"en","intents":[{"tool":"media","args":{"op":"next"},"patterns":["next","next"]}]}"#).unwrap();
        assert!(matches!(t.matches("next"), Match::Hit(_)));
    }

    #[test]
    fn yes_and_no_are_recognised_at_the_start_of_the_answer() {
        let t = en();
        assert_eq!(t.answer("Yes, please"), Some(true));
        assert_eq!(t.answer("no"), Some(false));
        assert_eq!(t.answer("don't"), Some(false));
        assert_eq!(t.answer("maybe later"), None);
        assert_eq!(t.answer("yes I told her yesterday"), None, "talk in the room is not an answer");
    }

    #[test]
    fn a_broken_table_is_an_error() {
        assert!(Table::parse("{").is_err());
        assert!(Table::parse(r#"{"lang":"en","intents":[{"tool":"x","patterns":["{"]}]}"#).is_err());
    }

    /// T64.4: the frequent Kazakh commands (music, volume, windows, weather, time) are all in the table; none may be lost.
    /// Phrases that the owner says are first. The desktop ("жұмыс үстелін көрсет") is the guard's, not the matcher's.
    #[test]
    fn kazakh_table_covers_the_frequent_commands() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("shared").join("voice");
        let table = Table::parse(&std::fs::read_to_string(root.join("kk.json")).unwrap()).unwrap();
        let cases: [(&str, &str, Value); 40] = [
            ("музыканы қос", "media", json!({ "op": "play" })),
            ("әнді қос", "media", json!({ "op": "play" })),
            ("музыканы кідірт", "media", json!({ "op": "play_pause" })),
            ("музыканы тоқтат", "media", json!({ "op": "stop" })),
            ("музыканы өшір", "media", json!({ "op": "stop" })),
            ("келесі ән", "media", json!({ "op": "next" })),
            ("келесі әнді қос", "media", json!({ "op": "next" })),
            ("алдыңғы ән", "media", json!({ "op": "prev" })),
            ("алдыңғы әнді қос", "media", json!({ "op": "prev" })),
            ("дыбысты көтер", "volume", json!({ "op": "up" })),
            ("дыбысты арттыр", "volume", json!({ "op": "up" })),
            ("дыбысты қаттырақ қой", "volume", json!({ "op": "up" })),
            ("қаттырақ", "volume", json!({ "op": "up" })),
            ("дыбысты азайт", "volume", json!({ "op": "down" })),
            ("дыбысты кемит", "volume", json!({ "op": "down" })),
            ("дыбысты түсір", "volume", json!({ "op": "down" })),
            ("ақырынырақ", "volume", json!({ "op": "down" })),
            ("дыбысты өшір", "volume", json!({ "op": "mute" })),
            ("дыбысты 30 пайызға қой", "volume", json!({ "op": "set", "value": 30 })),
            ("терезені жап", "window", json!({ "op": "close" })),
            ("терезені үлкейт", "window", json!({ "op": "maximize" })),
            ("терезені кішірейт", "window", json!({ "op": "minimize" })),
            ("терезені жина", "window", json!({ "op": "minimize" })),
            ("терезені ауыстыр", "window", json!({ "op": "switch" })),
            ("терезені солға қой", "window", json!({ "op": "snap_left" })),
            ("терезені оңға қой", "window", json!({ "op": "snap_right" })),
            ("бүгін ауа райы қандай", "status", json!({ "topic": "weather" })),
            ("бүгінгі ауа райы", "status", json!({ "topic": "weather" })),
            ("ауа райы қандай", "status", json!({ "topic": "weather" })),
            ("ауа райын айт", "status", json!({ "topic": "weather" })),
            ("ертең ауа райы қандай", "status", json!({ "topic": "weather" })),
            ("қазір ауа райы қалай", "status", json!({ "topic": "weather" })),
            ("ауа райы", "status", json!({ "topic": "weather" })),
            ("сағат неше", "status", json!({ "topic": "time" })),
            ("қазір сағат неше", "status", json!({ "topic": "time" })),
            ("уақыт қанша", "status", json!({ "topic": "time" })),
            ("қазір уақыт қанша", "status", json!({ "topic": "time" })),
            ("уақытты айт", "status", json!({ "topic": "time" })),
            ("бүгін қай күн", "status", json!({ "topic": "date" })),
            ("бүгін нешесі", "status", json!({ "topic": "date" })),
        ];
        let mut missed = Vec::new();
        for (say, tool, args) in cases {
            let want = args.as_object().unwrap();
            match table.matches(say) {
                Match::Hit(i) if i.tool == tool && want.iter().all(|(k, v)| i.args.get(k) == Some(v)) => {}
                other => missed.push(format!("{say:?} -> {other:?}")),
            }
        }
        assert!(missed.is_empty(), "not covered:\n{}", missed.join("\n"));
    }

    /// Every `shared/voice/tests/<lang>.json` that exists runs through the matcher of its table.
    /// `en` must pass completely. The other tables were written for T21.3b against a matcher that did not exist yet; their
    /// misses (inflections, particles, number words) are listed in the output and held by a floor that may only rise.
    #[test]
    fn every_phrase_test_file_passes() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("shared").join("voice");
        let (mut en_failures, mut other_failures, mut other_total, mut en_total) = (Vec::new(), Vec::new(), 0, 0);
        let mut per_lang_misses: std::collections::BTreeMap<String, usize> = Default::default();
        let mut files = 0;
        for entry in std::fs::read_dir(root.join("tests")).unwrap().flatten() {
            let path = entry.path();
            let Some(lang) = path.file_stem().and_then(|s| s.to_str()).map(str::to_string) else { continue };
            files += 1;
            let table = Table::parse(&std::fs::read_to_string(root.join(format!("{lang}.json"))).unwrap()).unwrap();
            let cases: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
            for case in cases {
                let say = case["say"].as_str().unwrap();
                let want_args = case["args"].as_object().cloned().unwrap_or_default();
                // A name slot may still carry a case suffix: tools.rs cuts it when the raw name matches nothing.
                let same = |got: Option<&Value>, want: &Value| {
                    got == Some(want)
                        || got.zip(want.as_str()).is_some_and(|(g, w)| g.as_str().and_then(|g| strip_suffix(&lang, g)).as_deref() == Some(w))
                };
                let bad = match table.matches(say) {
                    Match::Hit(i) if i.tool == case["tool"] && want_args.iter().all(|(k, v)| same(i.args.get(k), v)) => None,
                    other => Some(format!("{lang}: {say:?} -> {other:?}")),
                };
                if lang == "en" {
                    en_total += 1;
                } else {
                    other_total += 1;
                }
                match (bad, lang == "en") {
                    (Some(b), true) => en_failures.push(b),
                    (Some(b), false) => {
                        other_failures.push(b);
                        *per_lang_misses.entry(lang.clone()).or_insert(0) += 1;
                    }
                    (None, _) => {}
                }
            }
        }
        assert!(files >= 1);
        assert!(en_failures.is_empty(), "en must pass:\n{}", en_failures.join("\n"));
        let passed = other_total - other_failures.len();
        eprintln!("other languages: {passed} of {other_total} phrases matched; misses:\n{}", other_failures.join("\n"));
        // M50 added three phrases for each new command to every file: en passes all of them, the others keep the bar of
        // at most one miss each (of the ten phrases written before).
        assert!(en_total >= 10 + 3 * 89, "en has {en_total} phrases");
        for (lang, misses) in &per_lang_misses {
            assert!(*misses <= 1, "{lang} missed {misses}");
        }
    }

    /// M50 (DATA_MODEL.md 12.5a): no template of one command is heard as another. Every template of a new command
    /// matches its own command, and no older template is taken by a new one, in all languages.
    /// M51 (DATA_MODEL.md 12.4b): "ключи свет" is "включи свет", "найди ключи" stays a search, "поставь музыку" is
    /// "включи музыку".
    #[test]
    fn a_misheard_verb_is_put_right_only_when_nothing_else_fits() {
        let ru = Table::parse(crate::voice::host::table_text("ru")).unwrap();
        assert_eq!(ru.fixed("ключи свет").as_deref(), Some("включи свет"));
        assert_eq!(ru.fixed("в ключи музыку").as_deref(), Some("включи музыку"));
        let on = hit(&ru, "включи музыку");
        assert_eq!(hit(&ru, "ключи музыку"), on);
        assert_eq!(hit(&ru, "поставь музыку"), on);
        assert_eq!(hit(&ru, "вруби музыку"), on);
        // "найди ключи" is no command with a misheard verb: it stays as said (a search, the model's or the table's).
        assert_eq!(ru.fixed_if_used("найди ключи"), None);
        assert!(!matches!(ru.matches("найди ключи"), Match::Hit(i) if i.tool != "web_search"));
        let search = hit(&ru, "найди в интернете ключи");
        assert_eq!((search.tool.as_str(), search.args["query"].as_str()), ("web_search", Some("ключи")));
        assert_eq!(ru.fixed_if_used("ключи музыку").as_deref(), Some("включи музыку"));
        // A first word one letter away from a verb, and never a word of the table.
        assert_eq!(ru.near_verb("аткрой").as_deref(), Some("открой"));
        for word in ["закрой", "выключи", "включи", "музыку", "ключ"] {
            assert_eq!(ru.near_verb(word), None, "{word}");
        }
        let en = en();
        assert_eq!(hit(&en, "pley the music"), hit(&en, "play the music"));
        assert_eq!(hit(&en, "start the music"), hit(&en, "play the music"));
        assert_eq!(en.near_verb("opan").as_deref(), Some("open"));
        // What is dangerous is not done on a word put right.
        assert_eq!(ru.matches("за крой телеграм"), Match::None);
    }

    /// M51: in all languages a word of a group or of a template is never put right, a correction never goes to the
    /// opposite group (open/close, on/off, louder/quieter), and the tables have their groups and their misheard words.
    #[test]
    fn a_correction_never_turns_a_command_into_its_opposite() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("shared").join("voice");
        let mut wrong = Vec::new();
        for lang in ["en", "ru", "kk", "de", "es", "fr", "pt", "ar", "zh", "ja", "hi"] {
            let text = std::fs::read_to_string(root.join(format!("{lang}.json"))).unwrap();
            let table = Table::parse(&text).unwrap();
            let raw: Value = serde_json::from_str(&text).unwrap();
            let groups = raw["verbs"].as_object().unwrap_or_else(|| panic!("{lang}: no verbs"));
            assert_eq!(groups.len(), 10, "{lang}");
            assert!(groups.values().all(|g| g.as_array().unwrap().len() >= 5), "{lang}");
            assert!(raw["fixes"].as_object().unwrap().len() >= 15, "{lang}");
            for heard in raw["fixes"].as_object().unwrap().keys() {
                let toks = tokens(heard);
                if toks.len() == 1 && table.known.contains(&toks[0]) {
                    wrong.push(format!("{lang}: the misheard {heard:?} is a word of the table"));
                }
            }
            for word in &table.known {
                if let Some(v) = table.near_verb(word) {
                    wrong.push(format!("{lang}: {word:?} -> {v:?}"));
                }
            }
            let group_of = |w: &str| table.verbs.iter().filter(|(_, v)| v.len() == 1 && v[0] == w).map(|(g, _)| g.clone()).collect::<Vec<_>>();
            for (group, verb) in &table.verbs {
                let [verb] = verb.as_slice() else { continue };
                let chars: Vec<char> = verb.chars().collect();
                // Every slip of one letter: one left out, or one changed to a letter of another verb.
                let mut slips: Vec<String> = (0..chars.len()).map(|i| chars.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, c)| *c).collect()).collect();
                for (_, other) in &table.verbs {
                    for c in other.concat().chars().take(3) {
                        slips.extend((0..chars.len()).map(|i| chars.iter().enumerate().map(|(j, x)| if j == i { c } else { *x }).collect::<String>()));
                    }
                }
                for slip in slips {
                    if let Some(v) = table.near_verb(&slip) {
                        if group_of(&v).iter().any(|g| opposite(g, group)) && !group_of(&v).contains(group) {
                            wrong.push(format!("{lang}: {slip:?} (a slip of {verb:?}, {group}) -> {v:?}"));
                        }
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// T67.3c: actions that are the opposite of each other: the name of the pair, the tool and the two values of its
    /// argument (`""`: the command without arguments).
    const OPPOSITE_ACTIONS: [(&str, &str, &str, &str, &str); 20] = [
        ("louder / quieter", "volume", "op", "up", "down"),
        ("play / stop", "media", "op", "play", "stop"),
        ("play / pause", "media", "op", "play", "play_pause"),
        ("next / previous", "media", "op", "next", "prev"),
        ("dark / light theme", "system_theme", "mode", "dark", "light"),
        ("brighter / dimmer", "brightness", "op", "up", "down"),
        ("microphone off / on", "mic", "op", "mute", "unmute"),
        ("Wi-Fi on / off", "radio", "op", "wifi_on", "wifi_off"),
        ("Bluetooth on / off", "radio", "op", "bluetooth_on", "bluetooth_off"),
        ("maximize / minimize", "window", "op", "maximize", "minimize"),
        ("snap left / right", "window", "op", "snap_left", "snap_right"),
        ("lyrics show / hide", "lyrics_window", "show", "true", "false"),
        ("meeting notes start / stop", "notes_record", "op", "start", "stop"),
        ("screen recording start / stop", "screen_record", "op", "start", "stop"),
        ("read aloud start / stop", "read_aloud", "op", "", "stop"),
        ("speak faster / slower", "read_aloud", "op", "faster", "slower"),
        ("scroll up / down", "ui_act", "action", "scroll_up", "scroll_down"),
        ("scroll to top / bottom", "ui_act", "action", "scroll_top", "scroll_bottom"),
        ("zoom in / out", "browser", "op", "zoom_in", "zoom_out"),
        ("shut down / cancel it", "system", "op", "shutdown", "cancel_shutdown"),
    ];

    fn is_action(intent: &(String, Map<String, Value>), tool: &str, key: &str, value: &str) -> bool {
        let have = match intent.1.get(key) {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Bool(b)) => b.to_string(),
            _ => String::new(),
        };
        intent.0 == tool && have == value
    }

    /// What the tables make of a phrase with no model: a template (as written, put right or loose), the words of a cue, or
    /// the nearest command by sound when it is the only one.
    fn read_as(table: &Table, phrase: &str) -> Option<Intent> {
        match table.matches(phrase) {
            Match::Hit(i) => return Some(i),
            Match::Ambiguous(_) => return None,
            Match::None => {}
        }
        if let Some(i) = table.cue(phrase) {
            return Some(i);
        }
        let near = table.near_commands(phrase);
        let best = near.first()?;
        near.iter().filter(|n| n.0 == best.0).all(|n| n.1 == best.1).then(|| best.1.clone())
    }

    /// A phrase with a negative prefix or suffix put on its verb (the first word; the last one in Kazakh) or taken off a
    /// word that has one, as `lang` makes them.
    fn flips(lang: &str, lit: &[String]) -> Vec<Vec<String>> {
        let (put_on, taken_off, suffixes): (&[&str], &[&str], &[&str]) = match lang {
            "en" => (&["un", "de", "dis"], &["un", "de", "dis"], &[]),
            "de" => (&["de", "ent"], &["de", "des", "ent"], &[]),
            "es" | "pt" => (&["des"], &["des"], &[]),
            "fr" => (&["dé", "dés"], &["dé", "dés"], &[]),
            "ru" => (&["не"], &["не", "вы", "от"], &[]),
            "kk" => (&[], &[], &["ма", "ме", "ба", "бе", "па", "пе"]),
            _ => (&[], &[], &[]),
        };
        let mut out: Vec<Vec<String>> = Vec::new();
        let mut with = |at: usize, word: String| {
            let mut said = lit.to_vec();
            said[at] = word;
            out.push(said);
        };
        let last = lit.len() - 1;
        for s in suffixes {
            if lit[last].chars().count() >= 3 {
                with(last, format!("{}{s}", lit[last]));
            }
        }
        if lit[0].chars().count() >= 4 {
            for p in put_on.iter().filter(|p| !lit[0].starts_with(**p)) {
                with(0, format!("{p}{}", lit[0]));
            }
        }
        for (at, word) in lit.iter().enumerate() {
            for p in taken_off {
                if let Some(rest) = word.strip_prefix(p).filter(|r| r.chars().count() >= 4) {
                    with(at, rest.to_string());
                }
            }
        }
        out
    }

    /// T67.3c: in no language does a phrase of one action of a pair give the other one, and a phrase with a negative prefix
    /// or suffix put on or taken off is not read as the command it was made of (unless the table says it in those words).
    /// `-- --nocapture` prints how much was checked per language.
    #[test]
    fn no_phrase_gives_the_opposite_action() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("shared").join("voice");
        let mut wrong = Vec::new();
        for lang in ["ru", "en", "kk", "de", "es", "fr", "pt", "zh", "ja", "hi", "ar"] {
            let table = Table::parse(&std::fs::read_to_string(root.join(format!("{lang}.json"))).unwrap()).unwrap();
            let (mut pairs, mut phrases, mut variants, before) = (0, 0, 0, wrong.len());
            for (name, tool, key, a, b) in OPPOSITE_ACTIONS {
                let written = |value: &str| -> Vec<Vec<String>> {
                    table
                        .patterns
                        .iter()
                        .filter(|c| is_action(&table.intents[c.intent], tool, key, value))
                        .filter_map(|c| match c.pieces.as_slice() {
                            [Piece::Lit(lit)] => Some(lit.clone()),
                            _ => None,
                        })
                        .collect()
                };
                let sides = [(a, b, written(a)), (b, a, written(b))];
                pairs += usize::from(sides.iter().all(|s| !s.2.is_empty()));
                for (own, other, templates) in &sides {
                    for lit in templates {
                        let phrase = join(lit);
                        phrases += 1;
                        let got = read_as(&table, &phrase);
                        // "Pause" is a toggle: said as "play" it is right.
                        if got.as_ref().is_some_and(|i| is_action(&(i.tool.clone(), i.args.clone()), tool, key, other)) && !(name == "play / pause") {
                            wrong.push(format!("{lang} [{name}] {phrase:?} ({own}) -> {other}"));
                        }
                        if name == "play / pause" {
                            if *own == "play_pause" && got.as_ref().is_some_and(|i| is_action(&(i.tool.clone(), i.args.clone()), tool, key, "play")) {
                                wrong.push(format!("{lang} [{name}] {phrase:?} (pause) -> play"));
                            }
                            continue;
                        }
                        for said in flips(lang, lit) {
                            if table.patterns.iter().any(|c| matches!(c.pieces.as_slice(), [Piece::Lit(l)] if *l == said)) {
                                continue;
                            }
                            let said = join(&said);
                            variants += 1;
                            if read_as(&table, &said).is_some_and(|i| is_action(&(i.tool.clone(), i.args.clone()), tool, key, own)) {
                                wrong.push(format!("{lang} [{name}] {said:?} (made of {phrase:?}) -> {own}"));
                            }
                        }
                    }
                }
            }
            println!("{lang}: {pairs} pairs, {phrases} phrases, {variants} variants with an affix, {} wrong", wrong.len() - before);
        }
        assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
    }

    #[test]
    fn the_templates_of_the_new_commands_do_not_cross() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("shared").join("voice");
        let mut crossed = Vec::new();
        for lang in ["en", "ru", "kk", "de", "es", "fr", "pt", "ar", "zh", "ja", "hi"] {
            let text = std::fs::read_to_string(root.join(format!("{lang}.json"))).unwrap();
            let table = Table::parse(&text).unwrap();
            let raw: Value = serde_json::from_str(&text).unwrap();
            for intent in raw["intents"].as_array().unwrap() {
                let tool = intent["tool"].as_str().unwrap();
                let args = intent["args"].as_object().cloned().unwrap_or_default();
                let new = is_m50(tool, &args);
                for p in intent["patterns"].as_array().unwrap().iter().filter_map(Value::as_str).flat_map(|p| Table::expand_raw(&raw, p)) {
                    let said = p.replace("{n}", "30").replace("{target}", "ok");
                    if said.contains('{') {
                        continue;
                    }
                    match table.matches(&said) {
                        Match::Hit(i) if new && !(i.tool == tool && args.iter().all(|(k, v)| i.args.get(k) == Some(v))) => crossed.push(format!("{lang}: {p:?} ({tool} {args:?}) -> {} {:?}", i.tool, i.args)),
                        Match::Hit(i) if !new && is_m50(&i.tool, &i.args) => crossed.push(format!("{lang}: {p:?} ({tool}) is taken by {} {:?}", i.tool, i.args)),
                        Match::Hit(_) => {}
                        other if new => crossed.push(format!("{lang}: {p:?} ({tool} {args:?}) -> {other:?}")),
                        _ => {}
                    }
                }
            }
        }
        assert!(crossed.is_empty(), "{} crossed:\n{}", crossed.len(), crossed.join("\n"));
    }

    /// M50: a one-word command is the whole phrase: "back" said inside a longer phrase is not "back in the browser".
    #[test]
    fn a_one_word_command_is_never_part_of_a_longer_phrase() {
        let ru = Table::parse(include_str!("../../../../shared/voice/ru.json")).unwrap();
        assert!(matches!(ru.matches("инкогнито"), Match::Hit(i) if i.tool == "browser"));
        assert!(!matches!(ru.matches("расскажи что такое инкогнито"), Match::Hit(i) if i.tool == "browser"));
        let en = en();
        assert!(matches!(en.matches("reboot"), Match::Hit(i) if i.tool == "system"));
        assert!(!matches!(en.matches("why does windows want a reboot"), Match::Hit(i) if i.tool == "system"));
    }

    /// T29.11: the theme of Windows is switched without the model; "the theme of Aisana" is another thing.
    #[test]
    fn the_windows_theme_is_asked_for_without_the_model() {
        let ru = Table::parse(include_str!("../../../../shared/voice/ru.json")).unwrap();
        let en = en();
        let theme = |t: &Table, say: &str| match t.matches(say) {
            Match::Hit(i) if i.tool == "system_theme" => (i.args["mode"].as_str().unwrap().to_string(), i.args.get("target").and_then(|v| v.as_str()).map(String::from)),
            other => panic!("{say:?} -> {other:?}"),
        };
        for (say, mode) in [("Включи тёмную тему.", "dark"), ("включи темную тему виндовс", "dark"), ("светлая тема", "light"), ("Включи светлую тему Windows", "light"), ("переключи тему", "toggle")] {
            assert_eq!(theme(&ru, say), (mode.to_string(), None), "{say}");
        }
        for (say, mode) in [("Dark mode", "dark"), ("switch to light theme", "light"), ("toggle theme", "toggle")] {
            assert_eq!(theme(&en, say), (mode.to_string(), None), "{say}");
        }
        assert_eq!(theme(&ru, "смени тему айсаны").1.as_deref(), Some("aisana"));
        assert_eq!(theme(&en, "aisana theme").1.as_deref(), Some("aisana"));
    }

    #[test]
    fn screenshots_are_asked_for_without_the_model() {
        let ru = Table::parse(include_str!("../../../../shared/voice/ru.json")).unwrap();
        let en = en();
        let area = |t: &Table, say: &str| match t.matches(say) {
            Match::Hit(i) if i.tool == "screenshot" => i.args["area"].as_str().unwrap().to_string(),
            other => panic!("{say:?} -> {other:?}"),
        };
        for (say, want) in [("Сделай скриншот.", "screen"), ("скриншот окна", "window"), ("снимок области", "region")] {
            assert_eq!(area(&ru, say), want, "{say}");
        }
        for (say, want) in [("Take a screenshot", "screen"), ("window screenshot", "window"), ("screenshot a region", "region")] {
            assert_eq!(area(&en, say), want, "{say}");
        }
    }

    #[test]
    fn a_button_is_asked_for_by_its_name_and_page() {
        let ru = Table::parse(include_str!("../../../../shared/voice/ru.json")).unwrap();
        let hit = |say: &str| match ru.matches(say) {
            Match::Hit(i) => (i.tool, i.args.get("name").and_then(|v| v.as_str()).map(String::from), i.args.get("page").and_then(|v| v.as_str()).map(String::from)),
            other => panic!("{say:?} -> {other:?}"),
        };
        assert_eq!(hit("добавь кнопку блокировки"), ("add_button".into(), Some("блокировки".into()), None));
        assert_eq!(hit("добавь кнопку калькулятор на страницу медиа"), ("add_button".into(), Some("калькулятор".into()), Some("медиа".into())));
    }

    /// T29.2: "play music" starts it (no model needed); "pause the music" stays the toggle.
    #[test]
    fn play_music_is_a_start_and_pause_stays_a_toggle() {
        let ru = Table::parse(include_str!("../../../../shared/voice/ru.json")).unwrap();
        let en = en();
        let op = |t: &Table, say: &str| match t.matches(say) {
            Match::Hit(i) if i.tool == "media" => i.args["op"].as_str().unwrap().to_string(),
            other => panic!("{say:?} -> {other:?}"),
        };
        for say in ["Поставь музыку.", "включи музыку", "Продолжи музыку"] {
            assert_eq!(op(&ru, say), "play", "{say}");
        }
        for say in ["Play music", "play the music", "resume music"] {
            assert_eq!(op(&en, say), "play", "{say}");
        }
        for (t, say) in [(&ru, "поставь музыку на паузу"), (&ru, "пауза"), (&en, "pause the music"), (&en, "pause")] {
            assert_eq!(op(t, say), "play_pause", "{say}");
        }
    }

    #[test]
    fn kk_case_suffixes_are_cut_longest_first_and_keep_a_stem() {
        assert_eq!(strip_suffix("kk", "калькуляторды").as_deref(), Some("калькулятор"));
        assert_eq!(strip_suffix("kk", "бетін").as_deref(), Some("бет"));
        assert_eq!(strip_suffix("kk", "хромнан").as_deref(), Some("хром"));
        assert_eq!(strip_suffix("kk", "ады"), None); // stem would be 1 character
        assert_eq!(strip_suffix("kk", "калькулятор"), None);
        assert_eq!(strip_suffix("en", "calculators"), None);
    }
}
