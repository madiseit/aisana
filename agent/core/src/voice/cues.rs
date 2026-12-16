//! T38.1: a command told by what its words mean, not by the whole sentence. A rule of the phrase table lists groups of
//! word beginnings ("громч|прибав", "звук|громкост"); a phrase is that command when every group is found in it and
//! every other word of it carries no meaning of its own ("а", "пожалуйста", "можешь"). A number or the name of a
//! program may be the one thing left over, when the rule asks for it. Anything else is left to the model: a rule never
//! guesses, and no dangerous command is told this way. Pure functions only.

use serde::Deserialize;
use serde_json::{json, Map, Value};

use super::matcher::{tokens, Intent};

/// A longer phrase says more than a command: the model reads it.
const MAX_WORDS: usize = 12;
/// The same for text without spaces, characters.
const MAX_CHARS: usize = 26;

#[derive(Deserialize, Default)]
pub struct RawCues {
    /// Words that carry no command of their own.
    #[serde(default)]
    free: Vec<String>,
    #[serde(default)]
    rules: Vec<RawRule>,
}

#[derive(Deserialize)]
struct RawRule {
    tool: String,
    #[serde(default)]
    args: Map<String, Value>,
    /// Groups that must all be in the phrase; `|` between the words of a group. A word is matched by its beginning,
    /// `x$` only whole; a space asks for words in a row.
    need: Vec<String>,
    /// Words this rule may also have, besides the free words of the language.
    #[serde(default)]
    also: String,
    /// The argument a number of the phrase fills, multiplied by the value the rule gives that argument.
    #[serde(default)]
    number: Option<String>,
    /// The words left over are the name of a program.
    #[serde(default)]
    name: bool,
    /// A question may mean this command ("what time is it"); otherwise a question or a negation is not a command.
    #[serde(default)]
    ask: bool,
}

#[derive(Debug, Clone)]
struct Stem {
    words: Vec<String>,
    whole: bool,
}

#[derive(Debug, Clone)]
struct Rule {
    tool: String,
    args: Map<String, Value>,
    need: Vec<Vec<Stem>>,
    also: Vec<Stem>,
    number: Option<String>,
    name: bool,
    ask: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Cues {
    /// Chinese and Japanese are written without spaces: words are looked for inside the text.
    joined: bool,
    free: Vec<Stem>,
    rules: Vec<Rule>,
}

/// A command a rule told from a phrase.
#[derive(Debug, Clone, PartialEq)]
pub struct Cued {
    pub intent: Intent,
    /// A question may be this command.
    pub ask: bool,
}

/// What no rule may do, whatever a table says.
fn forbidden(tool: &str, args: &Map<String, Value>) -> bool {
    matches!(tool, "system" | "close_app" | "notes_record" | "mode_run" | "mode_save" | "memory_remove" | "list_remove" | "ui_act" | "press_button" | "run_action")
        || tool == "window" && args.get("op").and_then(Value::as_str) == Some("close")
}

/// The letters that speech and typing write in more than one way are made one: accents of Latin letters, ё, the forms of
/// the Arabic alif and the final letters, the dot below of Devanagari.
fn fold(word: &str) -> String {
    word.chars()
        .filter_map(|c| {
            Some(match c {
                'á' | 'à' | 'â' | 'ã' => 'a',
                'é' | 'è' | 'ê' | 'ë' => 'e',
                'í' | 'ì' | 'î' | 'ï' => 'i',
                'ó' | 'ò' | 'ô' | 'õ' => 'o',
                'ú' | 'ù' | 'û' => 'u',
                'ç' => 'c',
                'ñ' => 'n',
                'ё' => 'е',
                'أ' | 'إ' | 'آ' => 'ا',
                'ى' => 'ي',
                'ة' => 'ه',
                // Harakat, the tatweel and the nukta change nothing of the word.
                '\u{064b}'..='\u{065f}' | '\u{0670}' | '\u{0640}' | '\u{093c}' => return None,
                other => other,
            })
        })
        .collect()
}

fn stems(list: &str) -> Vec<Stem> {
    list.split('|')
        .filter_map(|s| {
            let s = s.trim();
            let (s, whole) = s.strip_suffix('$').map_or((s, false), |s| (s, true));
            let words: Vec<String> = tokens(s).iter().map(|w| fold(w)).collect();
            (!words.is_empty()).then_some(Stem { words, whole })
        })
        .collect()
}

impl Cues {
    pub fn new(raw: RawCues, lang: &str) -> Result<Cues, String> {
        let mut rules = Vec::new();
        for r in raw.rules {
            if forbidden(&r.tool, &r.args) {
                return Err(format!("a cue may not run {}", r.tool));
            }
            let need: Vec<Vec<Stem>> = r.need.iter().map(|g| stems(g)).collect();
            if need.is_empty() && !r.name || need.iter().any(Vec::is_empty) {
                return Err(format!("a cue of {} needs words", r.tool));
            }
            rules.push(Rule { tool: r.tool, args: r.args, need, also: stems(&r.also), number: r.number, name: r.name, ask: r.ask });
        }
        let free = raw.free.iter().flat_map(|f| stems(f)).collect();
        Ok(Cues { joined: matches!(lang, "zh" | "ja"), free, rules })
    }

    /// T67.1a: whether all of these words carry no command of their own (the free words of the language).
    pub fn only_free(&self, words: &[String]) -> bool {
        if self.joined {
            let mut text = words.concat();
            let mut free: Vec<String> = self.free.iter().map(|s| s.words.concat()).collect();
            free.sort_by_key(|w| std::cmp::Reverse(w.chars().count()));
            for w in free {
                text = text.replace(&w, "");
            }
            return text.is_empty();
        }
        let folded: Vec<String> = words.iter().map(|w| fold(w)).collect();
        // `reach[i]`: the first `i` words are free words.
        let mut reach = vec![false; folded.len() + 1];
        reach[0] = true;
        for at in 0..folded.len() {
            if !reach[at] {
                continue;
            }
            for stem in &self.free {
                if folded[at..].starts_with(&stem.words) {
                    reach[at + stem.words.len()] = true;
                }
            }
        }
        reach[folded.len()]
    }

    /// Every command the rules tell from the phrase, the one that explains the most of it first; two that explain as
    /// much and differ make it ambiguous, and then there is none.
    pub fn tell(&self, phrase: &str) -> Option<Cued> {
        let toks: Vec<String> = tokens(phrase).iter().map(|w| fold(w)).collect();
        if toks.is_empty() || self.rules.is_empty() {
            return None;
        }
        let mut found: Vec<(usize, Cued)> = Vec::new();
        for rule in &self.rules {
            let told = if self.joined { self.joined_match(rule, &toks) } else { self.spaced_match(rule, &toks) };
            let Some((weight, number, name)) = told else { continue };
            let mut args = rule.args.clone();
            if let Some(key) = &rule.number {
                let Some(n) = number else { continue };
                let unit = rule.args.get(key).and_then(Value::as_i64).unwrap_or(1);
                let Some(value) = n.checked_mul(unit) else { continue };
                args.insert(key.clone(), json!(value));
            }
            if let Some(name) = name {
                args.insert("name".into(), json!(name));
            }
            found.push((weight, Cued { intent: Intent { tool: rule.tool.clone(), args }, ask: rule.ask }));
        }
        let best = found.iter().map(|f| f.0).max()?;
        let mut top = found.into_iter().filter(|f| f.0 == best).map(|f| f.1);
        let first = top.next()?;
        top.all(|other| other.intent == first.intent).then_some(first)
    }

    /// `(characters explained by the rule, the number, the name)` when the rule tells the whole phrase.
    fn spaced_match(&self, rule: &Rule, toks: &[String]) -> Option<(usize, Option<i64>, Option<String>)> {
        if toks.len() > MAX_WORDS {
            return None;
        }
        let fits = |stem: &Stem, at: usize| {
            toks.len() >= at + stem.words.len()
                && stem.words.iter().zip(&toks[at..]).all(|(s, t)| {
                    // The Arabic article and "and" stick to the word.
                    let bare = t.strip_prefix("وال").or_else(|| t.strip_prefix("ال"));
                    if stem.whole { t == s || bare == Some(s.as_str()) } else { t.starts_with(s.as_str()) || bare.is_some_and(|b| b.starts_with(s.as_str())) }
                })
        };
        let mut used = vec![false; toks.len()];
        let mut weight = 0;
        for group in &rule.need {
            // The longest stem of the group that is there and not taken yet.
            let (at, stem) = (0..toks.len())
                .flat_map(|at| group.iter().filter(move |s| fits(s, at)).map(move |s| (at, s)))
                .filter(|(at, s)| used[*at..*at + s.words.len()].iter().all(|u| !u))
                .max_by_key(|(_, s)| s.words.iter().map(|w| w.chars().count()).sum::<usize>())?;
            used[at..at + stem.words.len()].fill(true);
            weight += stem.words.iter().map(|w| w.chars().count()).sum::<usize>() + 1;
        }
        // What the rule names again ("make the sound sound louder"), what it may have, and what means nothing.
        for list in rule.need.iter().chain(std::iter::once(&rule.also)).chain(std::iter::once(&self.free)) {
            for at in 0..toks.len() {
                for stem in list {
                    let free = std::ptr::eq(list, &self.free);
                    // A free word is a whole word: "и" is not the beginning of every word that starts with it.
                    let stem = Stem { words: stem.words.clone(), whole: stem.whole || free };
                    if fits(&stem, at) && used[at..at + stem.words.len()].iter().all(|u| !u) {
                        used[at..at + stem.words.len()].fill(true);
                    }
                }
            }
        }
        let mut number = None;
        if rule.number.is_some() {
            for (i, t) in toks.iter().enumerate() {
                if let Ok(n) = t.parse::<i64>() {
                    if number.is_some() {
                        return None;
                    }
                    number = Some(n);
                    used[i] = true;
                }
            }
            number?;
        }
        let left: Vec<&str> = toks.iter().zip(&used).filter(|(_, u)| !**u).map(|(t, _)| t.as_str()).collect();
        if rule.name {
            return (!left.is_empty() && left.len() <= 3).then(|| (weight, number, Some(left.join(" "))));
        }
        left.is_empty().then_some((weight, number, None))
    }

    fn joined_match(&self, rule: &Rule, toks: &[String]) -> Option<(usize, Option<i64>, Option<String>)> {
        // Latin words keep their spaces (a name of a program), characters of the script stand together.
        let mut text = String::new();
        for t in toks {
            if text.chars().last().is_some_and(|c| c.is_ascii_alphanumeric()) && t.starts_with(|c: char| c.is_ascii_alphanumeric()) {
                text.push(' ');
            }
            text.push_str(t);
        }
        if text.chars().count() > MAX_CHARS {
            return None;
        }
        const GONE: char = '\u{1}';
        let word = |s: &Stem| s.words.concat();
        let mut weight = 0;
        for group in &rule.need {
            let best = group.iter().map(word).filter(|w| text.contains(w.as_str())).max_by_key(|w| w.chars().count())?;
            weight += best.chars().count() + 1;
            text = text.replacen(&best, &GONE.to_string(), 1);
        }
        let mut rest: Vec<String> = rule.need.iter().flatten().chain(&rule.also).chain(&self.free).map(word).collect();
        rest.sort_by_key(|w| std::cmp::Reverse(w.chars().count()));
        let mut number = None;
        if rule.number.is_some() {
            let digits: String = text.chars().skip_while(|c| !c.is_ascii_digit()).take_while(char::is_ascii_digit).collect();
            number = Some(digits.parse::<i64>().ok()?);
            text = text.replacen(&digits, &GONE.to_string(), 1);
        }
        for w in rest {
            text = text.replace(&w, &GONE.to_string());
        }
        let left: Vec<&str> = text.split([GONE, ' ']).filter(|s| !s.is_empty()).collect();
        if rule.name {
            return (left.len() == 1).then(|| (weight, number, Some(left[0].to_string())));
        }
        left.is_empty().then_some((weight, number, None))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cues(lang: &str, raw: Value) -> Cues {
        Cues::new(serde_json::from_value(raw).unwrap(), lang).unwrap()
    }

    fn told(c: &Cues, phrase: &str) -> Option<(String, Value)> {
        c.tell(phrase).map(|c| (c.intent.tool, Value::Object(c.intent.args)))
    }

    #[test]
    fn words_in_any_order_with_free_words_around_them_tell_the_command() {
        let c = cues("ru", json!({ "free": ["а", "можешь", "пожалуйста", "мне", "на", "сделай"], "rules": [
            { "tool": "volume", "args": { "op": "up" }, "need": ["громч|прибав|повыс", "звук|громкост"] },
            { "tool": "volume", "args": { "op": "set" }, "need": ["громкост|звук"], "number": "value", "also": "постав|процент" },
            { "tool": "open_app", "need": ["запуст|открой"], "name": true },
        ] }));
        let up = Some(("volume".to_string(), json!({ "op": "up" })));
        for phrase in ["а можешь прибавить звук пожалуйста", "громкость повысь мне", "сделай звук громче"] {
            assert_eq!(told(&c, phrase), up, "{phrase}");
        }
        // A word with a meaning of its own, one group alone, or too long a phrase: not a command of this rule.
        for phrase in ["прибавь звук в игре", "звук", "прибавь зарплату", "прибавь звук а потом напиши маме что я скоро буду дома и поставь чайник пожалуйста"] {
            assert_eq!(told(&c, phrase), None, "{phrase}");
        }
        assert_eq!(told(&c, "поставь громкость на 30 процентов"), Some(("volume".into(), json!({ "op": "set", "value": 30 }))));
        assert_eq!(told(&c, "громкость на 30 или 40"), None);
        assert_eq!(told(&c, "запусти мне гугл хром"), Some(("open_app".into(), json!({ "name": "гугл хром" }))));
        assert_eq!(told(&c, "запусти"), None);
    }

    #[test]
    fn a_number_takes_the_unit_and_direction_of_its_rule_and_two_commands_are_none() {
        let c = cues("en", json!({ "free": ["the", "please"], "rules": [
            { "tool": "media", "args": { "op": "seek", "seconds": -60 }, "need": ["back|rewind", "minute"], "number": "seconds" },
            { "tool": "media", "args": { "op": "next" }, "need": ["skip"] },
            { "tool": "media", "args": { "op": "prev" }, "need": ["skip"] },
        ] }));
        assert_eq!(told(&c, "please rewind 2 minutes"), Some(("media".into(), json!({ "op": "seek", "seconds": -120 }))));
        assert_eq!(told(&c, "skip"), None);
    }

    #[test]
    fn text_without_spaces_and_letters_written_two_ways() {
        let zh = cues("zh", json!({ "free": ["请", "帮我", "一下", "把"], "rules": [ { "tool": "volume", "args": { "op": "up" }, "need": ["调大|调高|大点", "声音|音量"] } ] }));
        for phrase in ["请帮我把音量调高一下", "声音大点"] {
            assert_eq!(told(&zh, phrase).map(|t| t.0), Some("volume".into()), "{phrase}");
        }
        assert_eq!(told(&zh, "把屏幕亮度调高"), None);
        let ar = cues("ar", json!({ "free": ["من فضلك"], "rules": [ { "tool": "volume", "args": { "op": "up" }, "need": ["ارفع", "صوت"] } ] }));
        assert_eq!(told(&ar, "أرفع الصوت من فضلك").map(|t| t.0), Some("volume".into()));
        let es = cues("es", json!({ "free": ["la"], "rules": [ { "tool": "volume", "args": { "op": "up" }, "need": ["sube", "música"] } ] }));
        assert_eq!(told(&es, "Súbe la musica").map(|t| t.0), Some("volume".into()));
    }

    #[test]
    fn no_table_may_give_a_cue_to_a_dangerous_command() {
        for raw in [json!({ "rules": [ { "tool": "system", "args": { "op": "lock" }, "need": ["lock"] } ] }), json!({ "rules": [ { "tool": "close_app", "need": ["close"], "name": true } ] }), json!({ "rules": [ { "tool": "window", "args": { "op": "close" }, "need": ["close"] } ] })] {
            assert!(Cues::new(serde_json::from_value(raw.clone()).unwrap(), "en").is_err(), "{raw}");
        }
    }
}
