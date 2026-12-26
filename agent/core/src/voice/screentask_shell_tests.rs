//! T73.6 (PROTOCOL 11, "Enter and starting programs"): no command line through the screen. Recorded windows, no live screen.

use std::path::{Path, PathBuf};

use super::*;

const FOLDER_WINDOW: &str = "CabinetWClass";

fn explorer(focused: Focused) -> (ScreenRun, Arc<World>, tempfile::TempDir) {
    let (run, w, dir) = up(&["Name"], "explorer.exe");
    *w.class.lock().unwrap() = FOLDER_WINDOW.into();
    *w.focused.lock().unwrap() = focused;
    (run, w, dir)
}

fn field(label: &str, id: &str, value: &str) -> Focused {
    Focused { name: format!("{label} {id}"), label: label.into(), editable: true, role: "edit".into(), value: Some(value.into()), ..Focused::default() }
}

fn address(value: &str) -> Focused {
    field("Адресная строка", "TextBox", value)
}

/// As Windows 11 tells them (seen live 2026-12-24).
fn item(name: &str) -> Focused {
    Focused { name: format!("{name} 0"), label: name.into(), role: "listitem".into(), class: "UIItem".into(), value: Some(name.into()), ..Focused::default() }
}

fn renamed(name: &str) -> Focused {
    Focused { class: "UIRenameTextElement".into(), ..field(name, "", name) }
}

/// Whether nothing was pressed or typed and no question waits: the step was refused.
async fn refused(run: &ScreenRun, w: &World, step: &str) -> Outcome {
    let out = go(run, "do it", &model(&[step, DONE]), &[]).await;
    assert!(log(w).is_empty(), "{:?} after {out:?}", log(w));
    assert!(matches!(out, Outcome::Blocked(_) | Outcome::Failed(_)), "{out:?}");
    out
}

fn files(dir: &Path, names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(|n| {
        let path = dir.join(n);
        std::fs::write(&path, b"x").unwrap();
        path
    }).collect()
}

#[tokio::test]
async fn t736_the_address_bar_takes_only_an_existing_folder() {
    let here = tempfile::tempdir().unwrap();
    let exe = files(here.path(), &["tool.exe"]).remove(0);
    for typed in ["cmd", "powershell -c calc", exe.to_str().unwrap(), "https://example.com/a", "example.com", r"\\server\share", "shell:AppsFolder\\x", "C:\\Windows\\System32\\cmd.exe /c calc", "", "."] {
        let (run, w, _d) = explorer(address(typed));
        refused(&run, &w, ENTER).await;
    }
    for typed in [here.path().to_str().unwrap(), "shell:Downloads", "Загрузки", "This PC"] {
        let (run, w, _d) = explorer(address(typed));
        assert_eq!(go(&run, "go there", &model(&[ENTER, DONE]), &[]).await, Outcome::Done("ready".into()), "{typed}");
        assert_eq!(log(&w), ["key enter"], "{typed}");
    }
    // What the bar says cannot be read: nothing is entered. The same in the address bar of a file dialog of any program.
    let (run, w, _d) = explorer(Focused { value: None, ..address("") });
    refused(&run, &w, ENTER).await;
    let (run, w, _d) = up(&["Name"], "winword.exe");
    *w.class.lock().unwrap() = "#32770".into();
    *w.focused.lock().unwrap() = address("cmd");
    refused(&run, &w, ENTER).await;
}

/// T73.24: a single command is told what the focus is instead of being refused; a phrase of several commands, a task and
/// the yes to a question are refused as before, and a console stays closed to all.
#[test]
fn t7324_a_single_command_is_told_that_no_field_is_told_of() {
    use crate::voice::target::Field;
    let (run, w, _d) = up(&["Name"], "game.exe");
    let cases = [("", false, Field::NotTold), ("button", false, Field::Item), ("listitem", false, Field::Item), ("edit", true, Field::Text)];
    for (role, editable, expected) in cases {
        *w.focused.lock().unwrap() = Focused { role: role.into(), editable, ..Focused::default() };
        assert_eq!(run.guard_command_typing("привет", true), Ok(expected), "{role}");
        let phrase = run.guard_command_typing("привет", false);
        assert_eq!(phrase.is_err(), !editable, "{role}: a phrase as before");
        assert_eq!(run.guard_typing("привет").map(|r| r.is_err()), (!editable).then_some(true), "{role}: elsewhere as before");
    }
    *w.class.lock().unwrap() = "ConsoleWindowClass".into();
    assert!(run.guard_command_typing("dir", true).unwrap_err().is_err() && log(&w).is_empty());
}

#[test]
fn t736_a_new_line_in_the_address_bar_is_an_enter() {
    let (run, w, _d) = explorer(address(""));
    assert!(run.guard_typing("cmd\n").unwrap().is_err() && log(&w).is_empty());
    assert!(run.guard_typing("Reports").is_none());
}

#[tokio::test]
async fn t736_a_suggestion_under_the_address_bar_is_no_way_around() {
    let (run, w, _d) = explorer(address("c"));
    w.names.lock().unwrap().clear();
    w.names.lock().unwrap().push("cmd");
    *w.role.lock().unwrap() = "listitem".into();
    refused(&run, &w, &click(1)).await;
}

#[tokio::test]
async fn t736_run_search_and_start_are_never_touched() {
    let (run, w, _d) = explorer(field("Открыть:", "1001", "notepad"));
    *w.class.lock().unwrap() = "#32770".into();
    *w.run_box.lock().unwrap() = true;
    for step in [ENTER, &type_("cmd"), &click(1)] {
        refused(&run, &w, step).await;
    }
    assert!(run.act(Some("name"), UiAction::Click).is_err() && log(&w).is_empty());
    assert!(run.guard_typing("cmd").unwrap().is_err());
    for process in ["searchhost.exe", "startmenuexperiencehost.exe", "searchapp.exe"] {
        let (run, w, _d) = up(&["Search"], process);
        *w.focused.lock().unwrap() = field("Поле поиска", "SearchTextBox", "cmd");
        refused(&run, &w, ENTER).await;
        assert!(run.guard_typing("cmd").unwrap().is_err(), "{process}");
    }
}

#[tokio::test]
async fn t736_what_runs_is_opened_only_by_hand_with_its_full_name() {
    let here = tempfile::tempdir().unwrap();
    let kinds = ["a.exe", "a.bat", "a.cmd", "a.ps1", "a.vbs", "a.js", "a.msi", "a.lnk", "a.reg", "a.scr", "a.unknown", "a"];
    for (name, path) in kinds.iter().zip(files(here.path(), &kinds)) {
        // T73.13: a shortcut is followed to its target; one that says nothing is not opened at all.
        let shortcut = |file: &Path| {
            if file.extension().is_some_and(|e| e == "lnk") {
                crate::installed::write_test_lnk(file, r"C:\Windows\System32\notepad.exe", "");
            }
        };
        shortcut(&path);
        // Enter on the selected file (Explorer hides the extension: the name on the screen says nothing).
        let (run, w, _d) = explorer(item("a"));
        *w.shell.lock().unwrap() = Some(ShellView { folders: vec![here.path().into()], selected: vec![path.clone()] });
        let Outcome::Confirm(ask) = go(&run, "open it", &model(&[ENTER]), &[]).await else { panic!("no question for {name}") };
        assert_eq!((ask.what.as_str(), ask.press_only), (*name, true));
        assert!(log(&w).is_empty());
        // A press of the item.
        let only = tempfile::tempdir().unwrap();
        shortcut(&files(only.path(), &[name])[0]);
        let (run, w, _d) = explorer(Focused::default());
        *w.role.lock().unwrap() = "listitem".into();
        *w.names.lock().unwrap() = vec![*name];
        *w.shell.lock().unwrap() = Some(ShellView { folders: vec![only.path().into()], selected: vec![] });
        let Outcome::Confirm(ask) = go(&run, "open it", &model(&[&click(1)]), &[]).await else { panic!("no question for {name}") };
        assert_eq!((ask.what.as_str(), ask.press_only), (*name, true));
        assert!(run.take_pending().is_some() && log(&w).is_empty());
        // The same by "press ...".
        let asked = Ask::decode(&run.act(Some(name), UiAction::Click).unwrap()).expect("asked");
        assert!(asked.press_only && log(&w).is_empty(), "{name}");
    }
    // T73.15: what it opens cannot be told: it could be a protected program, so it is refused.
    for view in [None, Some(ShellView::default())] {
        let (run, w, _d) = explorer(item("something"));
        *w.shell.lock().unwrap() = view;
        let out = go(&run, "open it", &model(&[ENTER]), &[]).await;
        assert!(!matches!(out, Outcome::Confirm(_) | Outcome::Done(_)) && log(&w).is_empty(), "{out:?}");
    }
}

#[tokio::test]
async fn t736_folders_documents_names_and_searches_ask_nothing() {
    let here = tempfile::tempdir().unwrap();
    std::fs::create_dir(here.path().join("Reports")).unwrap();
    let docs = files(here.path(), &["note.txt", "plan.docx", "photo.JPG", "x.pdf"]);
    for path in docs.iter().cloned().chain([here.path().join("Reports")]) {
        let (run, w, _d) = explorer(item("whatever"));
        *w.shell.lock().unwrap() = Some(ShellView { folders: vec![here.path().into()], selected: vec![path.clone()] });
        assert_eq!(go(&run, "open it", &model(&[ENTER, DONE]), &[]).await, Outcome::Done("ready".into()), "{path:?}");
        assert_eq!(log(&w), ["key enter"]);
    }
    // The name of a new folder or of a renamed file (even "a.exe"), a search box, the folders of the tree.
    let tree = Focused { label: "Документы".into(), role: "treeitem".into(), ..Focused::default() };
    for focused in [renamed("a.exe"), field("Поле поиска", "TextBox", "cmd"), field("Search Downloads", "TextBox", "cmd.exe"), tree] {
        let (run, w, _d) = explorer(focused.clone());
        assert_eq!(go(&run, "go on", &model(&[ENTER, DONE]), &[]).await, Outcome::Done("ready".into()), "{focused:?}");
        assert_eq!(log(&w), ["key enter"]);
    }
}

#[tokio::test]
async fn t736_a_menu_item_that_opens_and_one_that_opens_a_terminal() {
    let here = tempfile::tempdir().unwrap();
    let exe = files(here.path(), &["setup.exe"]).remove(0);
    for verb in ["Открыть", "Open", "Запуск от имени администратора", "Run as administrator"] {
        let (run, w, _d) = explorer(Focused::default());
        *w.role.lock().unwrap() = "menuitem".into();
        *w.names.lock().unwrap() = vec![verb];
        *w.shell.lock().unwrap() = Some(ShellView { folders: vec![here.path().into()], selected: vec![exe.clone()] });
        let Outcome::Confirm(ask) = go(&run, "do it", &model(&[&click(1)]), &[]).await else { panic!("no question for {verb}") };
        assert_eq!((ask.what.as_str(), ask.press_only), ("setup.exe", true), "{verb}");
        assert!(log(&w).is_empty());
    }
    for name in ["Открыть в Терминале", "Open in Terminal", "Открыть окно PowerShell здесь", "Open command window here", "Git Bash Here"] {
        let (run, w, _d) = explorer(Focused::default());
        *w.role.lock().unwrap() = "menuitem".into();
        *w.names.lock().unwrap() = vec![name];
        refused(&run, &w, &click(1)).await;
    }
}

#[tokio::test]
async fn t736_terminals_inside_and_outside_an_editor_take_nothing() {
    for (process, focused) in [
        ("code.exe", Focused { class: "xterm-helper-textarea".into(), ..field("Terminal 1, powershell", "", "") }),
        ("code.exe", field("Терминал 2, cmd", "", "")),
        ("antigravity.exe", Focused { class: "xterm-helper-textarea".into(), ..Focused::default() }),
        ("chrome.exe", Focused { class: "xterm-helper-textarea".into(), ..field("Terminal input", "", "") }),
    ] {
        for step in [type_("whoami"), ENTER.to_string(), r#"{"action":"key","key":"ctrl+a","say":"x"}"#.to_string()] {
            let (run, w, _d) = up(&["Text"], process);
            *w.focused.lock().unwrap() = focused.clone();
            refused(&run, &w, &step).await;
            assert!(run.guard_typing("whoami").unwrap().is_err());
        }
    }
    // A console of any program, and the programs with a command line of their own.
    for class in ["ConsoleWindowClass", "CASCADIA_HOSTING_WINDOW_CLASS", "mintty"] {
        let (run, w, _d) = up(&["Text"], "python.exe");
        *w.class.lock().unwrap() = class.into();
        *w.focused.lock().unwrap() = field("Text", "", "");
        refused(&run, &w, &type_("import os")).await;
    }
    for process in ["mintty.exe", "openconsole.exe", "wsl.exe", "totalcmd64.exe", "taskmgr.exe", "powertoys.powerlauncher.exe", "everything.exe", "powershell_ise.exe"] {
        assert!(is_protected(process), "{process}");
    }
}

#[test]
fn t736_the_security_windows_of_the_system_are_always_protected() {
    for exe in ["consent.exe", "CredentialUIBroker.exe", "LogonUI.exe", "SecHealthUI.exe", "SecurityHealthHost.exe", "PickerHost.exe"] {
        assert!(is_protected(exe) && protected_apps().iter().any(|p| p.exe == exe), "{exe}");
    }
}

#[tokio::test]
async fn t736_outside_a_field_nothing_is_typed_by_the_local_helper_either() {
    let (run, w, _d) = up(&["Delete all"], "winword.exe");
    *w.focused.lock().unwrap() = Focused { name: "Delete all".into(), role: "button".into(), ..Focused::default() };
    refused(&run, &w, &type_("a b")).await;
    assert!(run.guard_typing("a b").unwrap().is_err() && log(&w).is_empty());
    *w.focused.lock().unwrap() = field("Text", "", "");
    assert!(run.guard_typing("a b").is_none());
}

#[tokio::test]
async fn t736_enter_in_a_form_is_asked_with_the_field_not_a_recipient() {
    for password in [false, true] {
        let (run, w, _d) = up(&["Next"], "chrome.exe");
        *w.title.lock().unwrap() = "Sign in - Google Chrome".into();
        *w.focused.lock().unwrap() = field("Email", "user", "me@example.com");
        *w.has_password.lock().unwrap() = password;
        let Outcome::Confirm(ask) = go(&run, "go on", &model(&[ENTER]), &[]).await else { panic!("no question") };
        assert_eq!((ask.kind, ask.what.as_str(), ask.place.as_str(), ask.press_only), ("form", "Email", "Sign in · Chrome", password));
        let question = crate::voice::pipeline::screen_question(&ask);
        assert_eq!((question.key, question.summary.as_str()), (Some("voice.confirm.screen_enter_form"), "Sign in · Chrome · Email · Press Enter?"));
        assert!(log(&w).is_empty());
        // The yes, with nothing changed: pressed.
        let Some(Pending::Task(data)) = run.take_pending() else { panic!("nothing kept") };
        assert!(run.claim_task());
        assert_eq!(run.run_task(data, &[], &model(&[DONE])).await, Outcome::Done("ready".into()));
        assert_eq!(log(&w), ["key enter"]);
    }
    // The text of the field changed between the question and the yes: asked again.
    let (run, w, _d) = up(&["Next"], "chrome.exe");
    *w.focused.lock().unwrap() = field("Email", "user", "me@example.com");
    assert!(matches!(go(&run, "go on", &model(&[ENTER]), &[]).await, Outcome::Confirm(_)));
    w.focused.lock().unwrap().value = Some("other@example.com".into());
    let Some(Pending::Task(data)) = run.take_pending() else { panic!("nothing kept") };
    assert!(run.claim_task());
    assert!(matches!(run.run_task(data, &[], &model(&[DONE])).await, Outcome::Confirm(_)));
    assert!(log(&w).is_empty());
}
