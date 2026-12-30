//! Writes `words.rs`: the strings of `shared/src/i18n` that the PC itself says or notifies (the schedules and the
//! weather), so that the dictionaries stay the only place they are written in.

use std::fmt::Write as _;
use std::path::PathBuf;

const LANGS: [&str; 11] = ["en", "zh", "hi", "es", "ar", "fr", "pt", "ru", "de", "ja", "kk"];
const WANTED: [&str; 9] = ["common.cancel", "sched.", "voice.status.weather", "voice.status.none.weather", "voice.word.", "voice.brief.", "voice.reply.brief_none", "voice.reply.timer_done", "voice.reply.timer_missed"];

/// `\uXXXX` of TypeScript is `\u{XXXX}` in Rust; the other escapes of the dictionaries are the same in both.
fn rust_literal(value: &str) -> String {
    let mut out = String::new();
    let mut rest = value;
    while let Some(at) = rest.find("\\u") {
        out.push_str(&rest[..at]);
        match rest.get(at + 2..at + 6).filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit())) {
            Some(hex) => {
                let _ = write!(out, "\\u{{{hex}}}");
                rest = &rest[at + 6..];
            }
            None => {
                out.push_str("\\u");
                rest = &rest[at + 2..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn main() {
    let dictionaries = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo")).join("../../shared/src/i18n");
    println!("cargo:rerun-if-changed=build.rs");
    let mut code = String::from("pub fn phrase(lang: &str, key: &str) -> Option<&'static str> {\n    match (lang, key) {\n");
    for lang in LANGS {
        let file = dictionaries.join(format!("{lang}.ts"));
        println!("cargo:rerun-if-changed={}", file.display());
        let text = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        for line in text.lines() {
            let Some(rest) = line.trim().strip_prefix('"') else { continue };
            let Some((key, value)) = rest.split_once("\":") else { continue };
            let value = value.trim().trim_end_matches(',');
            if WANTED.iter().any(|w| key.starts_with(w)) && value.len() >= 2 && value.starts_with('"') && value.ends_with('"') {
                let _ = writeln!(code, "        (\"{lang}\", \"{key}\") => Some({}),", rust_literal(value));
            }
        }
    }
    code.push_str("        _ => None,\n    }\n}\n");
    // T75.7: which button each card has, from the table the window reads.
    let table = dictionaries.join("../confirm.ts");
    println!("cargo:rerun-if-changed={}", table.display());
    let text = std::fs::read_to_string(&table).unwrap_or_else(|e| panic!("{}: {e}", table.display()));
    code.push_str("pub fn confirm_action(card: &str) -> &'static str {\n    match card {\n");
    for line in text.lines() {
        if let Some((card, action)) = line.trim().trim_end_matches(',').strip_prefix('"').and_then(|l| l.split_once("\": ")) {
            let _ = writeln!(code, "        \"{card}\" => {action},");
        }
    }
    code.push_str("        _ => \"talk.btn_confirm_action\",\n    }\n}\n");
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("cargo")).join("words.rs");
    std::fs::write(out, code).expect("words.rs");
}
