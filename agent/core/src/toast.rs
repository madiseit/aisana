//! T78.16: a notification of Windows shown by Aisana itself, for what its own windows cannot say: they are gone.

/// Shows a notification under the application id of the installed copy (the identifier the installer puts on the
/// shortcut); `clicked` runs when it is pressed while this program is running. A copy without the shortcut shows nothing.
#[cfg(windows)]
pub fn show(app_id: &str, title: &str, line: Option<&str>, clicked: impl Fn() + Send + 'static) -> Result<(), String> {
    use windows::core::{IInspectable, HSTRING};
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::Foundation::TypedEventHandler;
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};

    // The event of a press reaches only a notification that is still held.
    static SHOWN: std::sync::Mutex<Option<ToastNotification>> = std::sync::Mutex::new(None);

    let text = |s: &str| format!("<text>{}</text>", escape(s));
    let xml = format!("<toast><visual><binding template=\"ToastGeneric\">{}{}</binding></visual></toast>", text(title), line.map(text).unwrap_or_default());
    let show = || -> windows::core::Result<()> {
        let document = XmlDocument::new()?;
        document.LoadXml(&HSTRING::from(&xml))?;
        let toast = ToastNotification::CreateToastNotification(&document)?;
        toast.Activated(&TypedEventHandler::<ToastNotification, IInspectable>::new(move |_, _| {
            clicked();
            Ok(())
        }))?;
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(app_id))?.Show(&toast)?;
        *SHOWN.lock().unwrap() = Some(toast);
        Ok(())
    };
    show().map_err(|e| e.to_string())
}

#[cfg(not(windows))]
pub fn show(_: &str, _: &str, _: Option<&str>, _: impl Fn() + Send + 'static) -> Result<(), String> {
    Err("unsupported platform".into())
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Whether RivaTuner Statistics Server runs: its overlay is what was found to crash the windows (BLOCKERS, 2026-12-31).
pub fn rivatuner_running() -> bool {
    let Ok(mut system) = sysinfo::System::new() else { return false };
    system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    system.processes().values().any(|p| p.name().eq_ignore_ascii_case("rtss.exe"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t7816_the_words_of_a_notification_are_not_markup() {
        assert_eq!(escape(r#"A <b> & "c""#), "A &lt;b&gt; &amp; &quot;c&quot;");
    }
}
