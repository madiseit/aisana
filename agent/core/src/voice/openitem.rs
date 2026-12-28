//! T73.7: "open the folder X" and "open the file X". The PC finds the item itself (in the folder in front, a folder also
//! among the known ones of Windows) and opens it by its full path: a name alone is never typed into an address bar, where
//! Windows would look for it among the programs. Also: the month and the year a request speaks of, which a found file
//! must agree with.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Most entries of one folder that are looked through.
const MAX_ENTRIES: usize = 5_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted {
    pub folder: bool,
    pub name: String,
}

/// A known folder of Windows and the words it is called by.
pub type Known = (&'static [&'static str], PathBuf);

/// The words the known folders are called by, in the order of `screentask::FOLDERS`.
pub const KNOWN_NAMES: [&[&str]; 6] = [
    &["downloads", "загрузки", "жүктемелер"],
    &["documents", "документы", "құжаттар"],
    &["desktop", "рабочий стол"],
    &["pictures", "изображения", "картинки", "суреттер"],
    &["videos", "видео", "бейне"],
    &["music", "музыка"],
];

fn lower(text: &str) -> String {
    text.to_lowercase().replace('ё', "е")
}

fn words(text: &str) -> Vec<String> {
    lower(text).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// "open the folder X" / "open the file X" in the words of the owner; `None` for anything else. A known folder alone
/// ("open the folder Downloads") is left to the recipe that was there before.
pub fn wanted(goal: &str) -> Option<Wanted> {
    let mut said: Vec<&str> = goal.split_whitespace().collect();
    let bare = |w: &str| lower(w.trim_matches(|c: char| !c.is_alphanumeric()));
    // "do it for me: ..." is how a task is often begun.
    if said.len() > 3 && bare(said[0]) == "сделай" && bare(said[1]) == "за" && bare(said[2]) == "меня" {
        said.drain(..3);
    }
    let first = bare(said.first()?);
    if !["открой", "открыть", "открывай", "open", "аш"].contains(&first.as_str()) {
        return None;
    }
    let folder_word = |w: &str| ["папку", "папка", "folder", "қалтаны"].contains(&w);
    let file_word = |w: &str| ["файл", "file", "файлды"].contains(&w);
    let at = (1..said.len().min(4)).find(|i| {
        let w = bare(said[*i]);
        folder_word(&w) || file_word(&w)
    })?;
    let folder = folder_word(&bare(said[at]));
    let mut name: Vec<&str> = said[at + 1..].to_vec();
    // "open the reports folder"
    if name.is_empty() && first == "open" {
        name = said[1..at].iter().copied().skip_while(|w| ["the", "a", "my", "this"].contains(&bare(w).as_str())).collect();
    }
    while name.first().is_some_and(|w| ["с", "под", "названием", "именем", "named", "called"].contains(&bare(w).as_str())) {
        name.remove(0);
    }
    while name.last().is_some_and(|w| ["пожалуйста", "please", "здесь", "тут", "here"].contains(&bare(w).as_str())) {
        name.pop();
    }
    let n = name.len();
    if n >= 3 && ["в", "in"].contains(&bare(name[n - 3]).as_str()) && ["этой", "этом", "this", "the"].contains(&bare(name[n - 2]).as_str()) {
        name.truncate(n - 3);
    }
    let name = name.join(" ");
    let name = name.trim_matches(|c: char| matches!(c, '.' | ',' | '!' | '?' | '«' | '»' | '"' | ' '));
    // "open the file manager", "open File Explorer" are programs, not files.
    if name.is_empty() || ["explorer", "manager"].contains(&lower(name).as_str()) || KNOWN_NAMES.iter().any(|k| k.contains(&lower(name).as_str())) {
        return None;
    }
    Some(Wanted { folder, name: name.to_string() })
}

/// The same word in another form: "накладную" is "накладная", "смету" is "смета". Numbers are only themselves.
fn same_word(said: &str, name: &str) -> bool {
    if said == name {
        return true;
    }
    let (a, b) = (said.chars().count(), name.chars().count());
    if a.min(b) < 4 || a.abs_diff(b) > 3 || said.chars().any(|c| c.is_ascii_digit()) {
        return false;
    }
    let common = said.chars().zip(name.chars()).take_while(|(x, y)| x == y).count();
    common >= 4.max(a.min(b) - 2)
}

/// The runs of digits of a name, in order: "счет 117" and "Счет 118" are two things.
fn numbers(name: &str) -> Vec<&str> {
    name.split(|c: char| !c.is_ascii_digit()).filter(|n| !n.is_empty()).collect()
}

/// Whether one of the two is written in Cyrillic letters only and the other in Latin ones only.
fn crosses(a: &str, b: &str) -> bool {
    let of = |s: &str| (s.chars().any(|c| ('\u{400}'..='\u{4ff}').contains(&c)), s.chars().any(|c| c.is_ascii_alphabetic()));
    matches!((of(a), of(b)), ((true, false), (false, true)) | ((false, true), (true, false)))
}

/// T75.8: how far two names are by sound. Only words written in different alphabets are compared so ("кодекс" and
/// `Codex`); words of the same letters follow the rules of the names, and the numbers are the same or it is no match.
fn sound_distance(said: &str, called: &str) -> Option<usize> {
    if numbers(said) != numbers(called) {
        return None;
    }
    if crosses(said, called) {
        return super::soundlike::name_distance(said, called);
    }
    let (said, called) = (words(said), words(called));
    if said.len() != called.len() {
        return None;
    }
    let (mut total, mut crossed) = (0, false);
    for (s, c) in said.iter().zip(&called) {
        if crosses(s, c) {
            total += super::soundlike::name_distance(s, c)?;
            crossed = true;
        } else if !same_word(s, c) {
            return None;
        }
    }
    crossed.then_some(total)
}

/// T75.7: the closest by sound of the named items; several equally close are all given, to be asked about. `true`: they
/// sound exactly so.
fn closest_sound<'a>(name: &str, items: impl Iterator<Item = (String, &'a PathBuf)>) -> (Vec<PathBuf>, bool) {
    let near: Vec<(usize, &PathBuf)> = items.filter_map(|(called, path)| sound_distance(name, &called).map(|d| (d, path))).collect();
    let best = near.iter().map(|n| n.0).min();
    let mut out: Vec<PathBuf> = near.into_iter().filter(|n| Some(n.0) == best).map(|n| n.1.clone()).collect();
    out.sort();
    out.dedup();
    (out, best == Some(0))
}
/// The paths among `entries` that are meant by `name`: those called exactly so, else those whose name has every word of it.
fn meant(name: &str, entries: &[PathBuf]) -> Vec<PathBuf> {
    let text = |s: Option<&std::ffi::OsStr>| s.map(|s| lower(&s.to_string_lossy())).unwrap_or_default();
    let exact = lower(name);
    let same: Vec<PathBuf> = entries.iter().filter(|p| text(p.file_name()) == exact || p.is_file() && text(p.file_stem()) == exact).cloned().collect();
    if !same.is_empty() {
        return same;
    }
    let said: Vec<String> = words(name).into_iter().filter(|w| !["с", "на", "за", "по", "про", "для", "the", "of", "a"].contains(&w.as_str())).collect();
    if said.is_empty() {
        return Vec::new();
    }
    entries.iter().filter(|p| {
        let has = words(&p.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned()));
        said.iter().all(|s| has.iter().any(|w| same_word(s, w)))
    }).cloned().collect()
}

fn hidden(entry: &std::fs::DirEntry) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        entry.metadata().is_ok_and(|m| m.file_attributes() & (0x2 | 0x4) != 0)
    }
    #[cfg(not(windows))]
    {
        entry.file_name().to_string_lossy().starts_with('.')
    }
}

/// What the request means: items of the folder `here`; a folder that is not in it may be one of the known ones.
pub fn resolve(wanted: &Wanted, here: Option<&Path>, known: &[Known]) -> Vec<PathBuf> {
    resolve_sure(wanted, here, known).0
}

/// The same, and whether it is what was said: `false` for a name that only sounds nearly so, which is opened after a
/// "yes" and is never typed anywhere (T75.8).
pub fn resolve_sure(wanted: &Wanted, here: Option<&Path>, known: &[Known]) -> (Vec<PathBuf>, bool) {
    let entries: Vec<PathBuf> = here
        .into_iter()
        .flat_map(|dir| std::fs::read_dir(dir).into_iter().flatten().filter_map(Result::ok).take(MAX_ENTRIES))
        .filter(|e| !hidden(e))
        .map(|e| e.path())
        .filter(|p| p.is_dir() == wanted.folder)
        .collect();
    let mut found = meant(&wanted.name, &entries);
    if found.is_empty() && wanted.folder {
        let name = lower(&wanted.name);
        found = known.iter().filter(|(names, _)| names.iter().any(|n| same_word(&name, n))).map(|(_, p)| p.clone()).collect();
    }
    let mut sure = true;
    // T75.7: nothing is called so: a name said in one alphabet and written in the other ("кодекс", "Codex").
    if found.is_empty() {
        let called = |p: &PathBuf| if wanted.folder { p.file_name() } else { p.file_stem() }.map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        (found, sure) = closest_sound(&wanted.name, entries.iter().map(|p| (called(p), p)));
    }
    if found.is_empty() && wanted.folder {
        (found, sure) = closest_sound(&wanted.name, known.iter().flat_map(|(names, p)| names.iter().map(move |n| (n.to_string(), p))));
    }
    found.sort();
    (found, sure)
}

/// The months (1..=12) and the years a text speaks of.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct When {
    pub months: Vec<u32>,
    pub years: Vec<i32>,
}

/// The beginnings of the names of the months. "may" of English is left out: it is a word of its own.
const MONTHS: [&[&str]; 12] = [
    &["январ", "january", "қаңтар"],
    &["феврал", "february", "ақпан"],
    &["март", "march", "наурыз"],
    &["апрел", "april", "сәуір"],
    &["май", "мая", "мае", "мамыр"],
    &["июн", "june", "маусым"],
    &["июл", "july", "шілде"],
    &["август", "august", "тамыз"],
    &["сентябр", "september", "қыркүйек"],
    &["октябр", "october", "қазан"],
    &["ноябр", "november", "қараша"],
    &["декабр", "december", "желтоқсан"],
];

fn year_of(word: &str) -> Option<i32> {
    (word.len() == 4).then(|| word.parse().ok()).flatten().filter(|y| (1990..2100).contains(y))
}

impl When {
    pub fn of(text: &str) -> When {
        let mut out = When::default();
        for word in words(text) {
            // "май" is the whole word or its form; "майка" is none.
            let month = MONTHS.iter().position(|names| names.iter().any(|n| if n.chars().count() == 3 { word == *n } else { word.starts_with(n) }));
            out.months.extend(month.map(|m| m as u32 + 1));
            out.years.extend(year_of(&word));
        }
        // "2026-10-05", "05.10.2026"
        for part in text.split_whitespace() {
            let numbers: Vec<&str> = part.split(['-', '.', '_', '/']).collect();
            for pair in numbers.windows(2) {
                let month = |s: &str| (s.len() == 2).then(|| s.parse::<u32>().ok()).flatten().filter(|m| (1..=12).contains(m));
                if let (Some(_), Some(m)) = (year_of(pair[0]), month(pair[1])) {
                    out.months.push(m);
                } else if let (Some(m), Some(y)) = (month(pair[0]), year_of(pair[1])) {
                    out.months.push(m);
                    out.years.push(y);
                }
            }
        }
        out
    }

    pub fn is_empty(&self) -> bool {
        self.months.is_empty() && self.years.is_empty()
    }

    /// Whether a file of this name, changed at this time, is of the time that is asked for. What the name says counts; the
    /// date of the file only when the name says nothing.
    pub fn agrees(&self, name: &str, changed: Option<SystemTime>) -> bool {
        let said = When::of(name);
        let date = changed.and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok()).map(|d| crate::calendar::civil_from_days((d.as_secs() / 86_400) as i64));
        let month = self.months.is_empty()
            || if said.months.is_empty() { date.is_some_and(|d| self.months.contains(&d.1)) } else { said.months.iter().any(|m| self.months.contains(m)) };
        let year = self.years.is_empty()
            || if said.years.is_empty() { date.is_some_and(|d| self.years.contains(&d.0)) } else { said.years.iter().any(|y| self.years.contains(y)) };
        month && year
    }
}

/// The known folders of this user of Windows.
#[cfg(windows)]
pub fn known_folders() -> Vec<Known> {
    use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Videos, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
    [FOLDERID_Downloads, FOLDERID_Documents, FOLDERID_Desktop, FOLDERID_Pictures, FOLDERID_Videos, FOLDERID_Music]
        .iter()
        .zip(KNOWN_NAMES)
        .filter_map(|(id, names)| {
            // SAFETY: the string Windows allocates is read and then freed.
            unsafe {
                let path = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
                let text = path.to_string().ok();
                windows::Win32::System::Com::CoTaskMemFree(Some(path.0.cast()));
                Some((names, PathBuf::from(text?)))
            }
        })
        .collect()
}

#[cfg(not(windows))]
pub fn known_folders() -> Vec<Known> {
    Vec::new()
}

/// Opens a folder or a file as a double click would. The caller has asked about anything that runs. `true`: it is open,
/// but its window stayed behind (T73.14).
#[cfg(windows)]
pub fn open_path(path: &Path, gate: &dyn Fn() -> Result<(), String>, switch: &dyn Fn() -> Result<(), String>) -> Result<bool, String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::{w, PCWSTR};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let file: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let dir: Vec<u16> = path.parent().unwrap_or(path).as_os_str().encode_wide().chain([0]).collect();
    let before = super::winops::titled_windows();
    gate()?;
    super::inputwatch::opened();
    // SAFETY: both strings are ended by a zero and live through the call.
    let done = unsafe { ShellExecuteW(None, w!("open"), PCWSTR(file.as_ptr()), PCWSTR::null(), PCWSTR(dir.as_ptr()), SW_SHOWNORMAL) };
    if done.0 as usize <= 32 {
        return Err("Windows did not open it".into());
    }
    Ok(bring_up(path, &before, switch))
}

/// A program that is not in front may open its window behind the active one, and the owner sees nothing. The window that
/// appeared, or took the name, is brought forward; one that was open already counts after a moment without a new one.
#[cfg(windows)]
fn bring_up(path: &Path, before: &[(isize, String, String)], switch: &dyn Fn() -> Result<(), String>) -> bool {
    let name = if path.is_dir() { path.file_name() } else { path.file_stem() };
    let Some(name) = name.map(|n| n.to_string_lossy().to_lowercase()) else { return false };
    for turn in 0..20 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        let now = super::winops::titled_windows();
        let found = now.iter().find(|(handle, title, _)| {
            title.to_lowercase().contains(&name) && !before.iter().any(|(h, t, _)| h == handle && t == title)
        });
        let found = found.or_else(|| (turn >= 12).then(|| now.iter().find(|(_, title, _)| title.to_lowercase().starts_with(&name))).flatten());
        if let Some((handle, _, _)) = found {
            // Refused: the window stays where it is, the item is open all the same, and the answer says so.
            return !super::front::bring(*handle, &|| switch().inspect_err(|why| tracing::info!("front: the window stays behind: {why}")).is_ok());
        }
    }
    false
}

#[cfg(not(windows))]
pub fn open_path(_: &Path, _: &dyn Fn() -> Result<(), String>, _: &dyn Fn() -> Result<(), String>) -> Result<bool, String> {
    Err("unsupported platform".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t737_what_is_asked_to_be_opened() {
        let of = |folder, name: &str| Some(Wanted { folder, name: name.into() });
        for (said, expected) in [
            ("открой папку Отчёты", of(true, "Отчёты")),
            ("сделай за меня: открой папку Проверка736", of(true, "Проверка736")),
            ("открой мне папку с названием Старые фото, пожалуйста", of(true, "Старые фото")),
            ("открой файл заметки в этой папке", of(false, "заметки")),
            ("open the file notes.txt", of(false, "notes.txt")),
            ("open the reports folder", of(true, "reports")),
            ("открой папку загрузки", None),
            ("открой File Explorer", None),
            ("открой файл", None),
            ("открой хром", None),
            ("найди папку отчёты", None),
        ] {
            assert_eq!(wanted(said), expected, "{said}");
        }
    }

    #[test]
    fn t737_only_the_item_that_is_meant() {
        let here = tempfile::tempdir().unwrap();
        for d in ["Отчёты", "Старые фото", "Проект 1", "Проект 2"] {
            std::fs::create_dir(here.path().join(d)).unwrap();
        }
        for f in ["Заметки.txt", "Накладная май.docx", "Накладная октябрь.docx"] {
            std::fs::write(here.path().join(f), b"x").unwrap();
        }
        let known: Vec<Known> = vec![(KNOWN_NAMES[0], PathBuf::from(r"C:\Users\x\Downloads"))];
        let names = |folder, name: &str| -> Vec<String> {
            resolve(&Wanted { folder, name: name.into() }, Some(here.path()), &known).iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect()
        };
        assert_eq!(names(true, "отчеты"), ["Отчёты"]);
        assert_eq!(names(true, "старых фото"), ["Старые фото"]);
        assert_eq!(names(true, "старую фото"), ["Старые фото"]);
        assert_eq!(names(true, "проект"), ["Проект 1", "Проект 2"]);
        assert_eq!(names(true, "проект 2"), ["Проект 2"]);
        assert_eq!(names(true, "загрузок"), ["Downloads"]);
        assert_eq!(names(false, "заметки"), ["Заметки.txt"]);
        assert_eq!(names(false, "накладную за октябрь"), ["Накладная октябрь.docx"]);
        assert_eq!(names(false, "отчёты"), Vec::<String>::new());
        assert_eq!(names(true, "cmd"), Vec::<String>::new());
    }

    #[test]
    fn t757_a_name_is_found_by_how_it_sounds() {
        let root = std::env::temp_dir().join(format!("aisana-t757-{}", std::process::id()));
        for dir in ["Codex", "Отчёты", "Projects", "two\\Codeks", "two\\Codex", "Downloads"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        let known: Vec<Known> = vec![(KNOWN_NAMES[0], root.join("Downloads"))];
        let names = |name: &str, here: &Path| -> Vec<String> {
            let found = resolve(&Wanted { folder: true, name: name.into() }, Some(here), &known);
            found.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect()
        };
        assert_eq!(names("кодекс", &root), ["Codex"]);
        assert_eq!(names("проджектс", &root), ["Projects"]);
        assert_eq!(names("даунлоадс", &root.join("two")), ["Downloads"]);
        assert_eq!(names("кодекс", &root.join("two")), ["Codeks", "Codex"]);
        assert_eq!(names("Codex", &root.join("two")), ["Codex"]);
        assert_eq!(names("отчеты", &root), ["Отчёты"]);
        for nothing in ["кот", "договоры", "кодировки"] {
            assert!(names(nothing, &root).is_empty(), "{nothing}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn t758_a_number_or_a_name_that_only_sounds_alike_is_not_opened() {
        let here = tempfile::tempdir().unwrap();
        for d in ["Отчеты 2025", "Счета июль", "Project"] {
            std::fs::create_dir(here.path().join(d)).unwrap();
        }
        for f in ["Договор 13.docx", "Счет 118.pdf", "Смета Марина.xlsx"] {
            std::fs::write(here.path().join(f), b"x").unwrap();
        }
        let found = |folder, name: &str| resolve(&Wanted { folder, name: name.into() }, Some(here.path()), &[]);
        for (folder, name) in [(true, "отчеты 2024"), (true, "счета июнь"), (false, "договор 12"), (false, "счет 117"), (false, "смета марата")] {
            assert_eq!(found(folder, name), Vec::<PathBuf>::new(), "{name}");
        }
        assert_eq!(found(false, "договор 13"), [here.path().join("Договор 13.docx")]);
    }

    #[test]
    fn t737_another_month_is_no_result() {
        // 2026-12-24
        let december = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_798_070_400);
        let october = When::of("отыщи тут накладную за октябрь");
        assert_eq!(october.months, [10]);
        assert!(october.agrees("Накладная октябрь.docx", Some(december)));
        assert!(!october.agrees("Накладная май.docx", Some(december)));
        assert!(!october.agrees("Накладная.docx", Some(december)));
        assert!(october.agrees("scan_2026-10-03.pdf", None));
        assert!(When::of("за декабрь").agrees("Накладная.docx", Some(december)));
        assert!(!When::of("за 2025 год").agrees("Накладная.docx", Some(december)));
        assert!(When::of("найди майку и договор").is_empty());
    }
}
