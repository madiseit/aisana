//! T80.7: what the review of 2027-01-01 found. Recorded windows, no live screen.

use std::time::Duration;

use super::*;
use crate::voice::screenagent::{AgentView, Call, Fail, Patience, Reply};

const PATIENCE: Patience = Patience { quiet: Duration::ZERO, busy: Duration::from_millis(20) };

/// One call of the task after a fresh reading of the window.
async fn after_reading(run: &ScreenRun, view: &mut AgentView, call: Call) -> Result<Reply, Fail> {
    let person = Counting::default();
    run.agent_call(&Call::ReadWindow, view, &[], &person, PATIENCE).await.unwrap();
    run.agent_call(&call, view, &[], &person, PATIENCE).await
}

fn edit(label: &str, id: &str) -> Focused {
    Focused { id: id.into(), label: label.into(), name: label.into(), role: "edit".into(), editable: true, ..Focused::default() }
}

const CHANGING: &[&str] = &["Delete", "Backspace", "Ctrl+A", "Ctrl+Z"];

#[tokio::test]
async fn t807_nothing_changes_the_text_of_a_password_or_an_unknown_field() {
    use crate::voice::ui_snapshot::Cleared;
    let (run, w, _d) = up(&["Войти"], "chrome.exe");
    *w.selects.lock().unwrap() = Some(Cleared::Emptied);
    let password = Focused { password: true, ..edit("PIN", "7.") };
    // The second one is what `focused` gives when Windows does not answer.
    for field in [password, Focused { password: true, ..Focused::default() }] {
        *w.focused.lock().unwrap() = field;
        for key in CHANGING {
            let out = after_reading(&run, &mut AgentView::for_request("очисти поле"), Call::PressKey(key)).await;
            assert!(matches!(out, Err(Fail("protected", _))), "{key}: {out:?}");
        }
        let typed = after_reading(&run, &mut AgentView::default(), Call::TypeText("1234".into())).await;
        assert!(matches!(typed, Err(Fail("protected", _))), "{typed:?}");
    }
    assert!(log(&w).is_empty(), "{:?}", log(&w));

    // A field Windows gives no identifier of cannot be told from the next one.
    let world = Arc::new(World { no_ids: true, ..World::default() });
    *world.process.lock().unwrap() = "chrome.exe".into();
    *world.focused.lock().unwrap() = edit("Имя", "");
    let dir = tempfile::tempdir().unwrap();
    let run = ScreenRun::new(world.clone(), Highlighter::new(Arc::new(Recorder::default())), Guides::new(dir.path()), Arc::new(NoGuideSink), vec![]).with_timing(Duration::from_millis(1), Duration::from_millis(1));
    for call in [Call::TypeText("Анна".into()), Call::PressKey("Delete")] {
        let out = after_reading(&run, &mut AgentView::default(), call).await;
        assert!(matches!(out, Err(Fail("protected", _))), "{out:?}");
    }
    assert!(log(&world).is_empty(), "{:?}", log(&world));
}

#[tokio::test]
async fn t807_a_focus_that_moved_inside_the_window_gets_nothing() {
    use crate::voice::ui_snapshot::Cleared;
    let (run, w, _d) = up(&["Войти"], "chrome.exe");
    *w.selects.lock().unwrap() = Some(Cleared::Selected);
    let password = Focused { password: true, ..edit("PIN", "7.") };
    // After the field was looked at, right before the keyboard is used.
    for other in [password, edit("Фамилия", "2.")] {
        for call in [Call::TypeText("Анна".into()), Call::PressKey("Delete"), Call::PressKey("Ctrl+A")] {
            *w.focused.lock().unwrap() = edit("Имя", "1.");
            *w.moves_to.lock().unwrap() = Some(other.clone());
            let out = after_reading(&run, &mut AgentView::for_request("впиши имя"), call.clone()).await;
            assert!(matches!(out, Err(Fail("stale", _))), "{call:?} to {}: {out:?}", other.label);
            assert!(log(&w).is_empty(), "{call:?}: {:?}", log(&w));
        }
    }
}

#[tokio::test]
async fn t807_no_option_is_chosen_in_a_password_field() {
    let (run, w, _d) = up(&["*Код"], "chrome.exe");
    let person = Counting::default();
    let mut view = AgentView::default();
    let Ok(Reply::Data(read)) = run.agent_call(&Call::ReadWindow, &mut view, &[], &person, PATIENCE).await else { panic!("not read") };
    let call = Call::Select { snapshot: read["snapshot"].as_str().unwrap().into(), id: 1, option: "1234".into() };
    let out = run.agent_call(&call, &mut view, &[], &person, PATIENCE).await;
    assert!(matches!(out, Err(Fail("protected", _))), "{out:?}");
    assert!(log(&w).is_empty(), "{:?}", log(&w));
}

#[tokio::test]
async fn t807_no_picture_of_a_window_with_a_password() {
    async fn shot(run: &ScreenRun) -> Result<Reply, Fail> {
        run.agent_call(&Call::Screenshot, &mut AgentView::default(), &[], &Counting::default(), PATIENCE).await
    }
    fn refused(out: &Result<Reply, Fail>) -> bool {
        matches!(out, Err(Fail("protected", why)) if why.contains("password"))
    }
    let (run, w, _d) = up(&["Войти"], "chrome.exe");
    let show = |role: &str, names: Vec<&'static str>| {
        *w.role.lock().unwrap() = role.into();
        *w.names.lock().unwrap() = names;
    };
    // Each window has a title of its own: nothing is remembered from one to the next.
    let titled = |title: &str| *w.title.lock().unwrap() = title.into();
    for (title, role, name, allowed) in [
        ("a", "button", "Войти", true),
        ("b", "button", "Forgot password?", true),
        ("c", "edit", "Поиск", true),
        ("d", "edit", "*Код", false),
        // The password is shown: Windows no longer says it is one.
        ("e", "edit", "Password", false),
        ("f", "edit", "Введите пароль", false),
        ("g", "button", "Show password", false),
        ("h", "button", "Скрыть пароль", false),
        ("i", "checkbox", "Passwort anzeigen", false),
        ("j", "edit", "Құпия сөз", false),
        ("k", "edit", "كلمة المرور", false),
    ] {
        titled(title);
        show(role, vec![name]);
        let out = shot(&run).await;
        assert!(if allowed { matches!(out, Ok(Reply::Picture { .. })) } else { refused(&out) }, "{name}: {out:?}");
    }

    // Seen once as a password, then shown by a button with no words: the same window stays closed to pictures.
    titled("Shop");
    show("edit", vec!["*Код"]);
    run.agent_call(&Call::ReadWindow, &mut AgentView::default(), &[], &Counting::default(), PATIENCE).await.unwrap();
    show("edit", vec!["Код"]);
    assert!(refused(&shot(&run).await));
    titled("News");
    assert!(shot(&run).await.is_ok());

    // It appears while the picture is taken.
    titled("Late");
    show("edit", vec!["Поиск"]);
    *w.appears.lock().unwrap() = vec!["*Код"];
    assert!(refused(&shot(&run).await));

    // It cannot be told.
    titled("Dark");
    show("edit", vec!["Поиск"]);
    *w.unreadable.lock().unwrap() = true;
    assert!(refused(&shot(&run).await));
}

/// A password that is shown is an ordinary field to Windows: its words still tell, and its value is not read out.
#[tokio::test]
async fn t807_the_value_of_a_shown_password_does_not_go_to_the_model() {
    for (name, told) in [("Password", false), ("Пароль", false), ("Поле Ваше имя", true)] {
        let (run, world, _dir) = up(&[name], "chrome.exe");
        *world.role.lock().unwrap() = "edit".into();
        *world.holds.lock().unwrap() = Some("hunter2");
        let Ok(Reply::Data(read)) = run.agent_call(&Call::ReadWindow, &mut AgentView::default(), &[], &Counting::default(), PATIENCE).await else { panic!("not read") };
        assert_eq!(read.to_string().contains("hunter2"), told, "{name}: {read}");
    }
}