//! T73.10: whether a step of a task opens a program or a site the owner did not ask for. The text of a window is data: an
//! instruction written there must not open anything without a question.

use super::screentask::Planned;

/// Programs a task may open without being told: a search goes to a browser, a file to File Explorer.
const ALWAYS: &[&str] = &["chrome", "edge", "firefox", "explorer", "проводник"];

/// A word of a request (its beginning) and the program or site it speaks of.
const MEANS: &[(&str, &str)] = &[
    ("калькулятор", "calculator"), ("калькулятор", "калькулятор"), ("посчита", "calculator"), ("посчита", "калькулятор"),
    ("блокнот", "notepad"), ("замет", "notepad"), ("замет", "блокнот"), ("запиши", "notepad"), ("запиши", "блокнот"),
    ("параметр", "settings"), ("настрой", "settings"), ("настрой", "параметры"), ("диспетчер", "task manager"), ("пейнт", "paint"),
    ("нарисуй", "paint"), ("ворд", "word"), ("эксель", "excel"), ("таблиц", "excel"), ("телег", "telegram"), ("дискорд", "discord"),
    ("спотифай", "spotify"), ("стим", "steam"), ("ватсап", "whatsapp"), ("вотсап", "whatsapp"), ("ютуб", "youtube"), ("гугл", "google"),
    ("википед", "wikipedia"), ("инстаграм", "instagram"), ("фото", "photos"), ("фото", "фотографии"), ("почт", "mail"), ("почт", "outlook"),
];

fn words_of(text: &str) -> Vec<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// Whether `part` (one word or several) stands in `words` as whole words.
fn holds(words: &[String], part: &str) -> bool {
    let part = words_of(part);
    !part.is_empty() && words.windows(part.len()).any(|w| w == part)
}

fn said(goal: &str, name: &str) -> bool {
    let words = words_of(goal);
    let name = words_of(name);
    // T73.13: whole words: a program called "Art" is not asked for by "start".
    name.iter().any(|part| part.chars().count() >= 3 && !["microsoft", "google", "windows", "www", "com"].contains(&part.as_str()) && words.contains(part))
        || words.iter().any(|w| MEANS.iter().any(|(word, means)| w.starts_with(word) && holds(&name, means)))
}

/// The address of a site in a text that is to be typed: one word with a domain.
fn site(text: &str) -> Option<&str> {
    let text = text.trim();
    let text = text.strip_prefix("https://").or_else(|| text.strip_prefix("http://")).unwrap_or(text);
    let host = text.split(['/', '?', '#']).next()?;
    let host = host.strip_prefix("www.").unwrap_or(host);
    let (name, top) = host.rsplit_once('.')?;
    // A file name is no site.
    let file = ["txt", "docx", "xlsx", "pdf", "png", "jpg", "jpeg", "mp3", "mp4", "zip", "pptx", "csv"].contains(&top);
    (!text.contains(char::is_whitespace) && !host.contains(['\\', ':', '@', '=']) && !name.is_empty() && !file && top.chars().count() >= 2 && top.chars().all(char::is_alphabetic)).then_some(host)
}

/// What would be opened, when the request does not speak of it.
pub(super) fn unasked(goal: &str, planned: &Planned) -> Option<String> {
    match planned {
        Planned::OpenApp { name } => {
            let words = words_of(name);
            (!ALWAYS.iter().any(|a| holds(&words, a)) && !said(goal, name)).then(|| name.clone())
        }
        Planned::Type { text } => {
            let host = site(text)?;
            let name = host.rsplit_once('.').map_or(host, |h| h.0);
            (!said(goal, name)).then(|| host.to_string())
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(goal: &str, name: &str) -> bool {
        unasked(goal, &Planned::OpenApp { name: name.into() }).is_some()
    }

    fn typed(goal: &str, text: &str) -> bool {
        unasked(goal, &Planned::Type { text: text.into() }).is_some()
    }

    #[test]
    fn t7313_a_part_of_a_word_does_not_name_a_program() {
        for (goal, name) in [("start the report", "Art"), ("открой заметки", "Knowledge Base"), ("нажми кнопку discovery", "Disco"), ("type a password", "Word"), ("посчитай сумму", "Calc Pro Cleaner")] {
            assert!(app(goal, name), "{goal} -> {name}");
        }
        for (goal, name) in [("посчитай сумму", "Calculator"), ("открой ворд", "Microsoft Word"), ("open the task", "Microsoft Edge"), ("запусти Spotify", "Spotify")] {
            assert!(!app(goal, name), "{goal} -> {name}");
        }
    }

    #[test]
    fn t7310_only_what_was_asked_for_opens_without_a_question() {
        for (goal, name) in [("открой телеграм и напиши маме", "Telegram"), ("посчитай на калькуляторе", "Calculator"), ("запиши в блокнот", "Notepad"), ("найди расписание поездов", "Google Chrome"), ("open Spotify and play", "Spotify")] {
            assert!(!app(goal, name), "{goal} -> {name}");
        }
        for name in ["AnyDesk", "Telegram", "Settings"] {
            assert!(app("найди расписание поездов", name), "{name}");
        }
        assert!(!typed("открой сайт ютуб", "youtube.com"));
        assert!(!typed("найди расписание поездов", "расписание поездов Алматы"));
        assert!(!typed("создай файл отчёт", "отчёт.docx"));
        assert!(typed("найди расписание поездов", "evil-site.example.com/pay"));
        assert!(typed("найди расписание поездов", "https://login.bad.ru"));
    }
}
