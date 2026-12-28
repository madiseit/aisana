//! T70.12b: English said to a recognition of another language comes out as words that only sound like it ("плэйс
//! мьюзик"). Both sides are reduced to one rough sound key and compared by distance. The English side is the plain
//! commands of the table whose words have a pronunciation in `sounds` of the table.

/// A key shorter than this is too easy to hit by chance.
const MIN_KEY: usize = 6;
/// One wrong sound for every so many of the command.
const PER_EDIT: usize = 5;
/// No command is said in more words than this.
const MAX_WORDS: usize = 6;

/// The rough sound of words written in Cyrillic letters: vowels that are reduced alike and voiced and voiceless
/// consonants are one, the spaces and doubled sounds are gone.
pub fn key(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars().flat_map(char::to_lowercase) {
        let sound = match c {
            'э' | 'е' | 'є' | 'и' | 'ы' | 'і' | 'й' => 'i',
            'о' | 'а' | 'ә' | 'ө' | 'я' | 'ё' => 'a',
            'у' | 'ү' | 'ұ' | 'ю' => 'u',
            'б' | 'п' => 'p',
            'в' | 'ф' => 'f',
            'г' | 'к' | 'қ' => 'k',
            'д' | 'т' => 't',
            'ж' | 'ш' | 'щ' | 'ч' => 'x',
            'з' | 'с' | 'ц' => 's',
            'л' => 'l',
            'м' => 'm',
            'н' | 'ң' => 'n',
            'р' => 'r',
            'х' | 'һ' => 'h',
            'ь' | 'ъ' => continue,
            c if c.is_alphanumeric() => c,
            _ => continue,
        };
        if !out.ends_with(sound) {
            out.push(sound);
        }
    }
    out
}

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

/// T75.7: a Latin name in Cyrillic letters, roughly as it is read: "Codex" is "кодекс", "Downloads" is "даунлоадс".
fn read_latin(name: &str) -> String {
    const PAIRS: [(&str, &str); 9] = [("sh", "ш"), ("ch", "ч"), ("ph", "ф"), ("th", "т"), ("ck", "к"), ("oo", "у"), ("ee", "и"), ("ow", "ау"), ("ou", "ау")];
    let mut rest = name.to_lowercase();
    let mut out = String::new();
    while let Some(c) = rest.chars().next() {
        if let Some((pair, sound)) = PAIRS.iter().find(|(pair, _)| rest.starts_with(pair)) {
            out.push_str(sound);
            rest.drain(..pair.len());
            continue;
        }
        rest.drain(..c.len_utf8());
        out.push_str(match c {
            'a' => "а",
            'b' => "б",
            'c' if rest.starts_with(['e', 'i', 'y']) => "с",
            'c' | 'k' | 'q' => "к",
            'd' => "д",
            'e' => "е",
            'f' => "ф",
            'g' => "г",
            'h' => "х",
            'i' | 'y' => "и",
            'j' => "дж",
            'l' => "л",
            'm' => "м",
            'n' => "н",
            'o' => "о",
            'p' => "п",
            'r' => "р",
            's' => "с",
            't' => "т",
            'u' => "у",
            'v' | 'w' => "в",
            'x' => "кс",
            'z' => "з",
            _ => {
                out.push(c);
                continue;
            }
        });
    }
    out
}

/// T75.7: how far two names are by sound, whichever letters each is written in; `None`: they do not sound alike.
pub fn name_distance(a: &str, b: &str) -> Option<usize> {
    let sound = |name: &str| key(&read_latin(name)).chars().collect::<Vec<char>>();
    let (a, b) = (sound(a), sound(b));
    let shorter = a.len().min(b.len());
    if shorter < 3 {
        return None;
    }
    let allowed = if shorter < MIN_KEY { 0 } else { shorter / PER_EDIT };
    Some(distance(&a, &b)).filter(|d| *d <= allowed)
}

/// The words as they sound: a Latin word takes its pronunciation. `None`: a word nobody told how to say.
pub fn spoken(words: &[String], sounds: &std::collections::BTreeMap<String, String>) -> Option<String> {
    let said: Option<Vec<&str>> = words.iter().map(|w| if w.chars().any(|c| c.is_ascii_alphabetic()) { sounds.get(w).map(String::as_str) } else { Some(w.as_str()) }).collect();
    said.map(|s| s.join(" "))
}

/// The commands that sound like `heard`, the closest ones only.
pub fn closest<'a>(heard: &[String], sounds: &std::collections::BTreeMap<String, String>, commands: &'a [(String, String)]) -> Vec<&'a str> {
    if heard.is_empty() || heard.len() > MAX_WORDS {
        return Vec::new();
    }
    let Some(said) = spoken(heard, sounds) else { return Vec::new() };
    let said: Vec<char> = key(&said).chars().collect();
    let mut best = usize::MAX;
    let mut out: Vec<&str> = Vec::new();
    for (sound, command) in commands {
        let sound: Vec<char> = sound.chars().collect();
        if sound.len() < MIN_KEY {
            continue;
        }
        let d = distance(&said, &sound);
        if d > sound.len() / PER_EDIT || d > best {
            continue;
        }
        if d < best {
            (best, out) = (d, Vec::new());
        }
        out.push(command);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::{host, matcher::Table};

    fn tables() -> Vec<(String, std::sync::Arc<Table>)> {
        ["ru", "en"].iter().map(|l| (l.to_string(), std::sync::Arc::new(Table::parse(host::table_text(l)).unwrap()))).collect()
    }

    /// T70.12b: what the live checks heard, and other ways to write it.
    #[test]
    fn english_is_known_by_its_sound() {
        let tables = tables();
        let en = &tables[1].1;
        for (heard, meant) in [
            ("плэйс мьюзик", "play music"),
            ("плеймьюзик", "play music"),
            ("плэй музик", "play music"),
            ("Плей мюзик.", "play music"),
            ("play мьюзик", "play music"),
            ("ава таймезет", "what time is it"),
            ("вот тайм из ит", "what time is it"),
            ("волюм ап", "volume up"),
            ("волюм даун", "volume down"),
            ("некст трэк", "next track"),
        ] {
            let (said, lang) = host::translit(heard, &tables, true).unwrap_or_else(|| panic!("{heard}"));
            assert_eq!((en.matches(&said), lang.as_str()), (en.matches(meant), "en"), "{heard} -> {said}");
        }
        assert_eq!(host::translit("плэйс мьюзик", &tables, false), None, "by sound only after the name");
        assert_eq!(host::translit("плэйс мьюзик", &tables[..1], true), None, "English is no language of speech here");
    }

    #[test]
    fn ordinary_russian_phrases_stay_russian() {
        let tables = tables();
        for heard in [
            "позвони маме",
            "плейлист открой",
            "поставь музыку потише",
            "плей мне музыку",
            "напиши письмо начальнику",
            "какая погода в Алматы",
            "что нового в мире",
            "открой мои документы",
            "вот это да",
            "а что там по времени",
            "выключи свет в комнате",
            "мы идем в магазин",
            "расскажи анекдот",
            "сделай мне кофе",
            "где мой телефон",
            "покажи фотографии",
            "сколько стоит билет",
            "напомни купить молоко",
            "тайна третьей планеты",
            "волки и овцы",
        ] {
            assert_eq!(host::translit(heard, &tables, true), None, "{heard}");
        }
    }
}
