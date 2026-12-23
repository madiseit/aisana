//! T72.13: "find in this folder X" / "find here X" is a fixed recipe with no model: the File Explorer window that was in
//! front, Ctrl+E, X, Enter, then the number of items and their names are read from the window.

use std::time::{Duration, Instant};

use super::screenrun::ScreenRun;
use super::screentask::{here_wanted, Outcome};

/// A word that asks for a sort of file and not for a name ("all the music").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Music,
    Picture,
    Video,
    Document,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Search {
    /// What the owner named, as said.
    pub said: String,
    /// What is typed when there is no filter by kind: the plural ending is cut, the search of File Explorer matches the
    /// beginning of a word ("сметы" finds nothing among "смета_1", "смет" finds it).
    pub typed: String,
    pub kind: Option<Kind>,
}

const VERBS: &[&str] = &["найди", "найти", "ищи", "поищи", "find", "search"];
const PLACE: &[&str] = &["папке", "папку", "окне", "folder", "window"];
const MARKERS: &[&str] = &["этой", "этом", "открытой", "текущей", "this", "the", "open", "current"];
const FILLERS: &[&str] = &["все", "всё", "мне", "пожалуйста", "all", "me", "my", "please", "for"];
const FILES: &[&str] = &["файлы", "файлов", "файл", "files", "file"];
/// Names of the search box of File Explorer (never the address bar).
const SEARCH_BOX: &[&str] = &["search", "поиск", "іздеу", "suche", "buscar", "recherch", "pesquis", "搜索", "検索"];

fn stem(word: &str) -> String {
    let n = word.chars().count();
    let lower = word.to_lowercase();
    let cyrillic = lower.chars().all(|c| ('а'..='я').contains(&c) || c == 'ё');
    let cut = n >= 4 && ((cyrillic && lower.ends_with(['ы', 'и', 'а', 'я', 'у', 'ю'])) || (lower.ends_with('s') && !lower.ends_with("ss") && lower.chars().all(|c| c.is_ascii_alphabetic())));
    if cut { word.chars().take(n - 1).collect() } else { word.to_string() }
}

fn kind_of(word: &str) -> Option<Kind> {
    let w = word.to_lowercase();
    let is = |list: &[&str]| list.iter().any(|r| w.starts_with(r));
    if is(&["музык", "music"]) {
        Some(Kind::Music)
    } else if is(&["фото", "картинк", "изображен", "photo", "picture", "image"]) {
        Some(Kind::Picture)
    } else if is(&["видео", "video"]) {
        Some(Kind::Video)
    } else if is(&["документ", "document"]) {
        Some(Kind::Document)
    } else {
        None
    }
}

/// The search a goal asks for, when it is "find … in this folder / here".
pub fn search_of(goal: &str) -> Option<Search> {
    if !here_wanted(goal) {
        return None;
    }
    let words: Vec<&str> = goal.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric())).filter(|w| !w.is_empty()).collect();
    let lower: Vec<String> = words.iter().map(|w| w.to_lowercase()).collect();
    if !VERBS.contains(&lower.first()?.as_str()) {
        return None;
    }
    let mut keep = vec![true; words.len()];
    keep[0] = false;
    for i in 0..words.len() {
        let w = lower[i].as_str();
        if ["здесь", "тут", "here"].contains(&w) || FILLERS.contains(&w) {
            keep[i] = false;
        }
        // "в этой папке", "in the current folder": the place with the words that lead to it.
        if PLACE.contains(&w) {
            let mut j = i;
            while j > 1 && MARKERS.contains(&lower[j - 1].as_str()) {
                j -= 1;
            }
            if j > 1 && ["в", "во", "из", "in", "from"].contains(&lower[j - 1].as_str()) {
                j -= 1;
            }
            if j < i {
                keep[j..=i].iter_mut().for_each(|k| *k = false);
            }
        }
    }
    let mut left: Vec<&str> = words.iter().zip(&keep).filter(|(_, k)| **k).map(|(w, _)| *w).collect();
    if left.len() > 1 && FILES.contains(&left[0].to_lowercase().as_str()) {
        left.remove(0);
    }
    if left.is_empty() {
        return None;
    }
    Some(Search { said: left.join(" "), typed: left.iter().map(|w| stem(w)).collect::<Vec<_>>().join(" "), kind: if left.len() == 1 { kind_of(left[0]) } else { None } })
}

/// The filter by kind as the search box of Windows of this language spells it; `None` for a language that was not tried.
#[cfg(windows)]
pub fn kind_filter(kind: Kind) -> Option<String> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    // SAFETY: no arguments, returns a language id.
    let language = unsafe { GetUserDefaultUILanguage() } & 0x3ff;
    let (prefix, names) = match language {
        0x19 => ("тип:=", ["музыка", "изображение", "видео", "документ"]),
        0x09 => ("kind:=", ["music", "picture", "video", "document"]),
        _ => return None,
    };
    Some(format!("{prefix}{}", names[kind as usize]))
}

#[cfg(not(windows))]
pub fn kind_filter(_: Kind) -> Option<String> {
    None
}

/// The number of items (the status bar, else the items seen) and the names of the items of a File Explorer window.
#[cfg(windows)]
pub fn results(handle: u64) -> Option<(usize, Vec<String>)> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationTreeWalker};

    struct Found {
        names: Vec<String>,
        total: Option<usize>,
        budget: usize,
        until: Instant,
    }

    fn walk(walker: &IUIAutomationTreeWalker, el: &IUIAutomationElement, depth: usize, in_count: bool, out: &mut Found) {
        if depth > 14 || out.budget == 0 || Instant::now() > out.until {
            return;
        }
        out.budget -= 1;
        // SAFETY: COM calls on the thread that initialised COM; the objects are local to this walk.
        unsafe {
            let id = el.CurrentAutomationId().map(|s| s.to_string()).unwrap_or_default();
            if el.CurrentClassName().is_ok_and(|c| c.to_string() == "UIItem") {
                out.names.push(el.CurrentName().map(|s| s.to_string()).unwrap_or_default());
                return;
            }
            if in_count && id == "PropertyValue" {
                let digits: String = el.CurrentName().map(|s| s.to_string()).unwrap_or_default().chars().filter(char::is_ascii_digit).collect();
                out.total = digits.parse().ok();
            }
            let in_count = in_count || id == "System.StatusBarViewItemCount";
            let mut child = walker.GetFirstChildElement(el).ok();
            while let Some(c) = child {
                if out.budget == 0 || Instant::now() > out.until {
                    break;
                }
                walk(walker, &c, depth + 1, in_count, out);
                child = walker.GetNextSiblingElement(&c).ok();
            }
        }
    }

    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        // SAFETY: COM on a thread of its own; every COM object is dropped inside `read` before `CoUninitialize`.
        unsafe {
            let initialised = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let read = || -> Option<(usize, Vec<String>)> {
                let automation: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
                let root = automation.ElementFromHandle(HWND(handle as usize as *mut core::ffi::c_void)).ok()?;
                let walker = automation.ControlViewWalker().ok()?;
                let mut found = Found { names: Vec::new(), total: None, budget: 3000, until: Instant::now() + Duration::from_millis(1500) };
                walk(&walker, &root, 0, false, &mut found);
                Some((found.total.unwrap_or(found.names.len()), found.names))
            };
            let _ = tx.send(read());
            if initialised {
                CoUninitialize();
            }
        }
    });
    rx.recv_timeout(Duration::from_secs(3)).ok().flatten()
}

#[cfg(not(windows))]
pub fn results(_: u64) -> Option<(usize, Vec<String>)> {
    None
}

impl ScreenRun {
    /// The recipe itself; the File Explorer window `handle` is already in front.
    pub(super) async fn folder_search(&self, search: &Search, handle: u64) -> Result<Outcome, String> {
        self.screen.key("ctrl+e")?;
        tokio::time::sleep(self.settle * 3).await;
        // Without this the words would be typed into the list and the whole folder would be told as found.
        let focused = self.screen.focused().name.to_lowercase();
        if !SEARCH_BOX.iter().any(|w| focused.contains(w)) {
            return Err("The search box did not open".into());
        }
        let text = search.kind.and_then(|k| self.screen.kind_filter(k)).unwrap_or_else(|| search.typed.clone());
        // A search that is already in the box would be continued, not replaced.
        self.screen.key("ctrl+a")?;
        self.screen.type_text(&text)?;
        tokio::time::sleep(self.settle * 2).await;
        self.screen.key("enter")?;
        // The results arrive one by one: read until two readings agree.
        let mut last = None;
        for turn in 0..20 {
            tokio::time::sleep(self.settle * 2).await;
            if self.stop.load(std::sync::atomic::Ordering::SeqCst) {
                return Ok(Outcome::Stopped);
            }
            let now = self.screen.search_results(handle);
            // An empty list may only mean that nothing has arrived yet.
            let settled = now.is_some() && now == last && (now.as_ref().is_some_and(|n| n.0 > 0) || turn >= 7);
            last = now;
            if settled {
                break;
            }
        }
        let (count, mut names) = last.ok_or("Cannot read this window")?;
        names.truncate(3);
        Ok(Outcome::Found { count, names, query: search.said.clone() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t7213_the_words_searched_for_are_cut_out_of_the_goal() {
        let of = |g: &str| search_of(g).map(|s| (s.said, s.typed, s.kind));
        assert_eq!(of("найди в папке все сметы"), Some(("сметы".into(), "смет".into(), None)));
        assert_eq!(of("Найди в папке все музыки."), Some(("музыки".into(), "музык".into(), Some(Kind::Music))));
        assert_eq!(of("найди здесь файлы отчёты"), Some(("отчёты".into(), "отчёт".into(), None)));
        assert_eq!(of("find all invoices in this folder"), Some(("invoices".into(), "invoice".into(), None)));
        assert_eq!(of("найди в этой папке договор в тенге"), Some(("договор в тенге".into(), "договор в тенге".into(), None)));
        for other in ["найди в загрузках сметы", "покажи здесь сметы", "найди в папке", "найди кнопку сохранить"] {
            assert_eq!(of(other), None, "{other}");
        }
    }
}
