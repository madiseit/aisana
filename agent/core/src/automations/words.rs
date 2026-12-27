//! The words of the schedules in the 11 languages, taken at build time from `shared/src/i18n` (see `build.rs`): what the
//! PC says or notifies by itself, without a window that could translate a key.

include!(concat!(env!("OUT_DIR"), "/words.rs"));

/// The phrase of `key` in `lang` (English when the language has none) with `{name}` replaced by the arguments.
pub fn say(lang: &str, key: &str, args: &[(&str, &str)]) -> Option<String> {
    let mut text = phrase(lang, key).or_else(|| phrase("en", key))?.to_string();
    for (name, value) in args {
        text = text.replace(&format!("{{{name}}}"), value);
    }
    Some(text)
}
