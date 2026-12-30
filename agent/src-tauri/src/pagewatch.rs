//! T78.11: a window whose page process died (an overlay of another program that is injected into it can do that) gets
//! its page loaded again; one that keeps dying is closed and can be opened anew. The program, its tasks and the phones
//! go on. (The death of the browser process, shared by all windows, is `island::watch_browser`.)

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};
use tauri::{Manager, Wry};

/// Within this long a page is loaded again at most `RELOADS` times.
const SPAN: Duration = Duration::from_secs(60);
const RELOADS: usize = 3;

/// The reloads of each window so far, by its label.
static RELOADED: LazyLock<Mutex<HashMap<String, Vec<Instant>>>> = LazyLock::new(Default::default);

/// Whether the page of a window may be loaded once more. `false` forgets the window: opened anew it starts afresh.
fn may_reload(all: &mut HashMap<String, Vec<Instant>>, label: &str, now: Instant) -> bool {
    let times = all.entry(label.to_string()).or_default();
    times.retain(|t| now.duration_since(*t) < SPAN);
    if times.len() >= RELOADS {
        all.remove(label);
        return false;
    }
    times.push(now);
    true
}

/// Watches the page of every window the program makes.
pub fn plugin() -> tauri::plugin::TauriPlugin<Wry> {
    tauri::plugin::Builder::new("page-watch").on_webview_ready(watch).build()
}

fn watch(webview: tauri::Webview<Wry>) {
    #[cfg(windows)]
    {
        use webview2_com::Microsoft::Web::WebView2::Win32::{COREWEBVIEW2_PROCESS_FAILED_KIND, COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED};
        use webview2_com::ProcessFailedEventHandler;
        let (app, label) = (webview.app_handle().clone(), webview.label().to_string());
        let done = webview.with_webview(move |platform| {
            let handler = ProcessFailedEventHandler::create(Box::new(move |core, args| {
                let Some(args) = args else { return Ok(()) };
                let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                // SAFETY: the arguments of the event, read while it is handled.
                unsafe { args.ProcessFailedKind(&mut kind)? };
                if kind != COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED {
                    return Ok(());
                }
                if may_reload(&mut RELOADED.lock().unwrap(), &label, Instant::now()) {
                    tracing::warn!("{label}: the page process died, the page is loaded again");
                    if let Some(core) = core {
                        // SAFETY: the view that raised the event, on the thread that owns it.
                        unsafe { core.Reload()? };
                    }
                    if label == crate::island::LABEL {
                        crate::island::page_reloaded(&app);
                    }
                } else {
                    tracing::error!("{label}: the page process keeps dying, the window is closed");
                    if let Some(window) = app.get_webview_window(&label) {
                        let _ = window.close();
                    }
                }
                Ok(())
            }));
            let mut token = 0;
            // SAFETY: calls on the COM objects of this window, on the thread that owns them.
            let added = unsafe { platform.controller().CoreWebView2().and_then(|core| core.add_ProcessFailed(&handler, &mut token)) };
            if let Err(e) = added {
                tracing::warn!("page watch: {e}");
            }
        });
        if let Err(e) = done {
            tracing::warn!("page watch: {e}");
        }
    }
    #[cfg(not(windows))]
    let _ = webview;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t7811_three_reloads_a_minute_then_the_window_is_closed() {
        let (mut all, start) = (HashMap::new(), Instant::now());
        let at = |sec| start + Duration::from_secs(sec);
        assert_eq!([0, 1, 2].map(|s| may_reload(&mut all, "settings", at(s))), [true, true, true]);
        assert!(may_reload(&mut all, "island", at(3)), "each window has its own count");
        assert!(!may_reload(&mut all, "settings", at(4)), "the fourth within a minute");
        assert!(may_reload(&mut all, "settings", at(5)), "opened anew it starts afresh");
        // Old reloads do not count: one every half a minute goes on for ever.
        assert!((0..20).all(|n| may_reload(&mut all, "mini", at(100 + n * 30))));
    }
}
