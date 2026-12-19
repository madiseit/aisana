//! T62.F live run of "show me once" on this PC (Windows only, ignored by default; needs a screen):
//!   cargo test --release -p aisana-core --test live_show -- --ignored --nocapture
//! It opens Notepad, Calculator (both apps of Microsoft Store on Windows 11) and one plain program the way a user would,
//! spreads their windows over the screen, makes the card and the saved sequence from what the recorder saw, closes all
//! three, runs the sequence and checks that the three came back where they were.
#![cfg(windows)]

use std::process::Command;
use std::time::{Duration, Instant};

use aisana_core::actions::{ActionRunner, WindowsRunner};
use aisana_core::config::{default_actions, default_layout};
use aisana_core::model::{Action, SequenceStep};
use aisana_core::show::{build, plan, programs_of, Recorder};
use aisana_core::voice::winops::{desktop_windows, place_window, work_areas, DesktopWindow, Rect};

/// The plain program: a classic exe, not an app of Store.
const PLAIN: &str = "charmap.exe";

fn find<'a>(windows: &'a [DesktopWindow], what: &str) -> Option<&'a DesktopWindow> {
    windows.iter().find(|w| match what {
        "notepad" => w.aumid.as_deref().is_some_and(|a| a.to_lowercase().contains("notepad")),
        "calc" => w.aumid.as_deref().is_some_and(|a| a.to_lowercase().contains("calculator")),
        _ => w.exe.to_lowercase().ends_with(PLAIN),
    })
}

fn wait_for(what: &str, secs: u64) -> Option<DesktopWindow> {
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
        if let Some(w) = find(&desktop_windows(), what) {
            return Some(w.clone());
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    println!("no window of {what}; the windows are:");
    for w in desktop_windows() {
        println!("  exe={} aumid={:?} title={:?}", w.exe, w.aumid, w.title);
    }
    None
}

fn close(w: &DesktopWindow) {
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};
    // SAFETY: posts WM_CLOSE to a window listed a moment ago; the program asks about unsaved work itself.
    let _ = unsafe { PostMessageW(Some(HWND(w.handle as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
}

fn show(w: &DesktopWindow) -> String {
    format!("{} aumid={:?} rect=({},{} {}x{})", w.title, w.aumid, w.rect.left, w.rect.top, w.rect.width(), w.rect.height())
}

#[test]
#[ignore = "live: opens Notepad, Calculator and a plain program on this PC"]
fn notepad_calculator_and_a_plain_program_are_remembered_and_come_back() {
    let areas = work_areas();
    let area = areas[0];
    let before = desktop_windows();
    for what in ["notepad", "calc", "plain"] {
        assert!(find(&before, what).is_none(), "close {what} first: the test needs it closed");
    }
    let mut recorder = Recorder::new(&programs_of(&before), false, Instant::now());
    recorder.look(&before, false);

    // Open the three the way a user does: by their names.
    let mut children = Vec::new();
    for program in ["notepad.exe", "calc.exe", PLAIN] {
        children.push(Command::new(program).spawn().unwrap_or_else(|e| panic!("{program}: {e}")));
    }
    let (n, c, p) = (wait_for("notepad", 20), wait_for("calc", 20), wait_for("plain", 20));
    let (n, c, p) = (n.expect("the window of Notepad"), c.expect("the window of Calculator"), p.expect("the window of the plain program"));
    println!("opened: {}\n        {}\n        {}", show(&n), show(&c), show(&p));
    assert!(n.aumid.is_some() && c.aumid.is_some(), "the AUMID of both Store apps is read");
    assert!(p.aumid.is_none(), "the plain program has none");
    for _ in 0..3 {
        recorder.look(&desktop_windows(), false);
        std::thread::sleep(Duration::from_secs(1));
    }

    // Spread them over the work area: thirds side by side.
    let third = area.width() / 3;
    for (i, w) in [&n, &c, &p].iter().enumerate() {
        let left = area.left + third * i as i32;
        place_window(w.handle, Rect { left, top: area.top + 100, right: left + third - 20, bottom: area.top + 100 + 600 }, false);
    }
    std::thread::sleep(Duration::from_secs(2));
    recorder.look(&desktop_windows(), false);

    // The card.
    let windows = desktop_windows();
    let lines = plan(&recorder, &default_actions(), &windows, &areas, &|_| None);
    println!("card ({} lines):", lines.len());
    for l in &lines {
        println!("  {} | {}", l.step.kind, l.step.label);
    }
    let launches = lines.iter().filter(|l| l.step.kind == "launch").count();
    assert_eq!(launches, 3, "three programs to start");
    assert!(lines.iter().all(|l| l.step.kind != "skipped"), "nothing that could not be remembered");

    // Save: the actions and the sequence.
    let layout = default_layout();
    let (actions, _, id) = build("live check", &lines, &default_actions(), &layout, None).expect("the sequence");
    let Action::Sequence { steps, .. } = &actions.actions[&id] else { panic!("a sequence") };
    println!("sequence: {steps:?}");
    for s in steps {
        if let SequenceStep::Run { action_id } = s {
            println!("  {action_id}: {}", serde_json::to_string(&actions.actions[action_id]).unwrap());
        }
    }
    let want: Vec<DesktopWindow> = [&n, &c, &p].iter().map(|w| desktop_windows().into_iter().find(|x| x.handle == w.handle).unwrap()).collect();

    // Close all three.
    for w in &want {
        close(w);
    }
    let end = Instant::now() + Duration::from_secs(15);
    while Instant::now() < end {
        let now = desktop_windows();
        if ["notepad", "calc", "plain"].iter().all(|w| find(&now, w).is_none()) {
            break;
        }
        std::thread::sleep(Duration::from_millis(400));
    }
    let now = desktop_windows();
    for what in ["notepad", "calc", "plain"] {
        assert!(find(&now, what).is_none(), "{what} did not close");
    }
    println!("all three closed");

    // Run the saved sequence as the agent does: each step in turn.
    let runner = WindowsRunner::new();
    for s in steps {
        match s {
            SequenceStep::Wait { delay_ms } => std::thread::sleep(Duration::from_millis(*delay_ms as u64)),
            SequenceStep::Run { action_id } => {
                let action = &actions.actions[action_id];
                println!("run {action_id}");
                runner.run(action_id, action).unwrap_or_else(|e| panic!("{action_id}: {e}"));
            }
        }
    }
    std::thread::sleep(Duration::from_secs(2));

    // Back where they were?
    let after = desktop_windows();
    let mut ok = true;
    for (what, was) in [("notepad", &want[0]), ("calc", &want[1]), ("plain", &want[2])] {
        match find(&after, what) {
            None => {
                println!("{what}: NOT opened");
                ok = false;
            }
            Some(w) => {
                let near = |a: i32, b: i32| (a - b).abs() <= 24;
                let placed = near(w.rect.left, was.rect.left) && near(w.rect.top, was.rect.top) && near(w.rect.width(), was.rect.width()) && near(w.rect.height(), was.rect.height());
                println!("{what}: opened, was ({},{} {}x{}), now ({},{} {}x{}) -> {}", was.rect.left, was.rect.top, was.rect.width(), was.rect.height(), w.rect.left, w.rect.top, w.rect.width(), w.rect.height(), if placed { "in place" } else { "NOT in place" });
                ok &= placed;
            }
        }
    }
    // Leave the PC as it was.
    for what in ["notepad", "calc", "plain"] {
        if let Some(w) = find(&after, what) {
            close(w);
        }
    }
    for mut child in children {
        let _ = child.wait_timeout_or_kill();
    }
    assert!(ok, "the three did not all come back in place");
}

trait WaitOrKill {
    fn wait_timeout_or_kill(&mut self) -> std::io::Result<()>;
}

impl WaitOrKill for std::process::Child {
    /// A child that is a stub of a Store app has already exited; a plain one closed with its window.
    fn wait_timeout_or_kill(&mut self) -> std::io::Result<()> {
        std::thread::sleep(Duration::from_millis(300));
        let _ = self.try_wait()?;
        Ok(())
    }
}
