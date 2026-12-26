#[cfg(windows)]
pub mod keys;
#[cfg(windows)]
pub mod process;
pub mod testing;
pub mod windows;

pub use windows::WindowsRunner;

use crate::model::Action;
use crate::voice::winops::WindowOp;

/// Executes an action on the PC. Implementations must not block for long: spawn and return.
pub trait ActionRunner: Send + Sync {
    fn run(&self, id: &str, action: &Action) -> Result<(), String>;
    /// T38.2: voice controls that are no action of `actions.json`: the window in focus and the position of the track.
    fn window(&self, op: WindowOp) -> Result<(), String>;
    fn seek(&self, seconds: i32) -> Result<(), String>;
    /// T43.1: a step of "play in a program" or "play on YouTube" that touches or looks at the PC; whether it succeeded.
    fn media(&self, step: &crate::voice::play::Step) -> bool;
    /// T73.22: the same step, with a question asked right before it presses something in a window it found: a request
    /// that was taken back meanwhile presses nothing.
    fn media_gated(&self, step: &crate::voice::play::Step, _go: crate::voice::play::Go) -> bool {
        self.media(step)
    }
    /// 0.81.0: shows the window of a program that is open already; `false`: there is none to show, so it is started.
    fn to_front(&self, _program: &str) -> bool {
        false
    }
    /// T63.1: puts the windows of a `windows_layout` in place; how many were not found.
    fn layout(&self, _windows: &[crate::model::WindowSpec]) -> usize {
        0
    }
}

/// T73.22: what a button pressed by voice asks before each of its steps.
pub trait StepGate: Send + Sync {
    /// The request was taken back ("cancel", Esc): a pause of the button ends at once.
    fn cancelled(&self) -> bool;
    /// Right before a step; an error stops the button. It may block: a window that a step opened is waited for.
    fn before(&self, action: &Action) -> Result<(), String>;
    /// After a step that ran.
    fn after(&self, action: &Action);
}

/// Prints `DRY <id> <type>` instead of doing anything (headless tests, `--dry-run`).
pub struct DryRunner;

impl ActionRunner for DryRunner {
    fn run(&self, id: &str, action: &Action) -> Result<(), String> {
        println!("DRY {} {}", id, action.type_name());
        Ok(())
    }

    fn window(&self, op: WindowOp) -> Result<(), String> {
        println!("DRY voice window {}", op.name());
        Ok(())
    }

    fn seek(&self, seconds: i32) -> Result<(), String> {
        println!("DRY voice seek {seconds}");
        Ok(())
    }

    /// Nothing runs, and everything that is asked for succeeds.
    fn media(&self, step: &crate::voice::play::Step) -> bool {
        println!("DRY voice media {}", step.name());
        !matches!(step, crate::voice::play::Step::IsRunning { .. })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::SystemOp;

    /// The dry runner never reaches `process::system`: even the most destructive operations only answer `Ok`.
    #[test]
    fn dry_run_runs_no_system_operation() {
        for op in [SystemOp::Shutdown, SystemOp::Restart, SystemOp::Signout, SystemOp::Hibernate, SystemOp::DisplayOff, SystemOp::EmptyRecycleBin] {
            let action = Action::System { name: "x".into(), toggle_var: None, op };
            assert_eq!(DryRunner.run("x", &action), Ok(()));
        }
    }

    #[test]
    fn new_system_ops_parse_and_old_ones_still_do() {
        for name in ["lock", "sleep", "shutdown", "restart", "signout", "hibernate", "display_off", "task_manager", "settings", "explorer", "empty_recycle_bin"] {
            let json = format!(r#"{{"type":"system","name":"x","op":"{name}"}}"#);
            assert!(serde_json::from_str::<Action>(&json).is_ok(), "{name}");
        }
        assert!(serde_json::from_str::<Action>(r#"{"type":"system","name":"x","op":"format_c"}"#).is_err());
    }
}
