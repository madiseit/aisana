//! T59.2: the decisions of the installer window that need no Windows: the language, install or update, the percentage
//! and the texts of `setup_done`.

/// The registry as the window reads it (a fake one in the tests).
pub trait Registry {
    /// A string value; `""` is the default value of the key.
    fn string(&self, root: Root, key: &str, value: &str) -> Option<String>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Root {
    CurrentUser,
    LocalMachine,
}

/// Where the NSIS installer of Tauri keeps the folder of the program (`${MANUPRODUCTKEY}`, default value) and the
/// version (`${UNINSTKEY}`, `DisplayVersion`); the agent installs per user (HKCU), a per-machine copy would be in HKLM.
pub const PRODUCT_KEY: &str = r"Software\decka\Aisana";
pub const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Aisana";
/// The Evergreen WebView2 runtime (Microsoft's documented check: `pv` of its EdgeUpdate client).
const WEBVIEW2_KEYS: [(Root, &str); 3] = [
    (Root::LocalMachine, r"SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"),
    (Root::LocalMachine, r"SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"),
    (Root::CurrentUser, r"Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"),
];

/// The installed copy of Aisana, as NSIS finds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    pub dir: String,
    pub version: Option<String>,
}

pub fn installed(reg: &dyn Registry) -> Option<Installed> {
    [Root::CurrentUser, Root::LocalMachine].into_iter().find_map(|root| {
        let dir = reg.string(root, PRODUCT_KEY, "").filter(|d| !d.trim().is_empty())?;
        let version = reg.string(root, UNINSTALL_KEY, "DisplayVersion").filter(|v| !v.trim().is_empty());
        Some(Installed { dir: dir.trim().trim_matches('"').to_string(), version })
    })
}

/// `setup_info().mode`.
pub fn mode(reg: &dyn Registry) -> &'static str {
    if installed(reg).is_some() {
        "update"
    } else {
        "install"
    }
}

/// T59.3a: the command line of the silent NSIS installer. An update creates no shortcuts and restores none the user
/// removed: `/NS` of the Tauri NSIS template (2.12.4) makes `CreateOrUpdate*Shortcut` return early; a shortcut that
/// already exists is still retargeted by the template.
pub fn nsis_args(mode: &str) -> &'static [&'static str] {
    if mode == "update" {
        &["/S", "/NS"]
    } else {
        &["/S"]
    }
}

pub fn has_webview2(reg: &dyn Registry) -> bool {
    WEBVIEW2_KEYS.iter().any(|(root, key)| reg.string(*root, key, "pv").is_some_and(|v| !v.is_empty() && v != "0.0.0.0"))
}

/// DESIGN 6: the 11 languages of the interface, by the primary language of a Windows LANGID; anything else is English.
pub fn lang_of(langid: u16) -> &'static str {
    match langid & 0x3ff {
        0x01 => "ar",
        0x04 => "zh",
        0x07 => "de",
        0x0a => "es",
        0x0c => "fr",
        0x11 => "ja",
        0x16 => "pt",
        0x19 => "ru",
        0x39 => "hi",
        0x3f => "kk",
        _ => "en",
    }
}

/// The percentage of the installation: what NSIS has added to the folder of the program, or (an update overwrites
/// files without growing the folder) what its process has written, out of the size of the files. Never goes down,
/// stays below 100 until NSIS has finished well.
#[derive(Debug)]
pub struct Meter {
    expected: u64,
    base: u64,
    last: u8,
}

impl Meter {
    /// `base`: the size of the counted files before NSIS starts.
    pub fn new(expected: u64, base: u64) -> Self {
        Self { expected: expected.max(1), base, last: 0 }
    }

    pub fn update(&mut self, folder: u64, written: u64) -> u8 {
        let done = folder.saturating_sub(self.base).max(written);
        let pct = (done.saturating_mul(100) / self.expected).min(99) as u8;
        self.last = self.last.max(pct);
        self.last
    }

    pub fn finish(&mut self) -> u8 {
        self.last = 100;
        self.last
    }
}

/// T60.F: after a good installation Aisana starts by itself after this long, whether the window is seen or not.
pub const LAUNCH_AFTER: std::time::Duration = std::time::Duration::from_secs(10);

/// The time source of the countdown; a fake one in the tests.
pub trait Clock {
    fn now(&self) -> std::time::Duration;
    fn sleep(&self, d: std::time::Duration);
}

/// Counts `total` down: `tick` gets the whole seconds left each time they change (10, 9, ... 1). Returns true when the
/// time is up, false as soon as `stopped()` (the launch button was pressed, the window was closed).
pub fn count_down(clock: &dyn Clock, total: std::time::Duration, stopped: &dyn Fn() -> bool, tick: &mut dyn FnMut(u32)) -> bool {
    const STEP: std::time::Duration = std::time::Duration::from_millis(200);
    let start = clock.now();
    let mut last = None;
    loop {
        if stopped() {
            return false;
        }
        let left = total.saturating_sub(clock.now().saturating_sub(start));
        if left.is_zero() {
            return true;
        }
        let secs = left.as_millis().div_ceil(1000) as u32;
        if last != Some(secs) {
            last = Some(secs);
            tick(secs);
        }
        clock.sleep(STEP.min(left));
    }
}

/// The `setup.*` texts of the shell; en and ru until the second agent moves them to `shared/src/i18n` (T59.1b).
pub fn text(lang: &str, key: &str) -> &'static str {
    let ru = lang == "ru";
    match key {
        "setup.error_exit" => {
            if ru {
                "Установка не завершилась (код {code}). Подробности — в журнале."
            } else {
                "The installation did not finish (code {code}). The log has the details."
            }
        }
        "setup.error_start" => {
            if ru {
                "Не удалось запустить установку. Подробности — в журнале."
            } else {
                "Could not start the installation. The log has the details."
            }
        }
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct FakeRegistry(HashMap<(Root, String, String), String>);

    impl FakeRegistry {
        fn with(mut self, root: Root, key: &str, value: &str, data: &str) -> Self {
            self.0.insert((root, key.to_string(), value.to_string()), data.to_string());
            self
        }
    }

    impl Registry for FakeRegistry {
        fn string(&self, root: Root, key: &str, value: &str) -> Option<String> {
            self.0.get(&(root, key.to_string(), value.to_string())).cloned()
        }
    }

    struct FakeClock(std::cell::Cell<std::time::Duration>);

    impl Clock for FakeClock {
        fn now(&self) -> std::time::Duration {
            self.0.get()
        }
        fn sleep(&self, d: std::time::Duration) {
            self.0.set(self.0.get() + d);
        }
    }

    #[test]
    fn the_countdown_ticks_each_second_and_ends_after_ten() {
        let clock = FakeClock(std::cell::Cell::new(std::time::Duration::from_secs(1000)));
        let mut ticks = Vec::new();
        assert!(count_down(&clock, LAUNCH_AFTER, &|| false, &mut |s| ticks.push(s)));
        assert_eq!(ticks, (1..=10).rev().collect::<Vec<u32>>());
        assert_eq!(clock.now(), std::time::Duration::from_secs(1010));
    }

    #[test]
    fn the_countdown_stops_when_launched_by_hand() {
        let clock = FakeClock(std::cell::Cell::new(std::time::Duration::ZERO));
        let stop_at = std::time::Duration::from_millis(3500);
        let mut ticks = Vec::new();
        assert!(!count_down(&clock, LAUNCH_AFTER, &|| clock.now() >= stop_at, &mut |s| ticks.push(s)));
        assert_eq!(ticks, vec![10, 9, 8, 7]);
    }

    #[test]
    fn the_language_is_the_system_one_when_it_is_one_of_eleven() {
        assert_eq!(lang_of(0x0419), "ru");
        assert_eq!(lang_of(0x043f), "kk");
        assert_eq!(lang_of(0x0409), "en");
        assert_eq!(lang_of(0x0809), "en");
        assert_eq!(lang_of(0x0407), "de");
        assert_eq!(lang_of(0x0c0c), "fr");
        assert_eq!(lang_of(0x0c0a), "es");
        assert_eq!(lang_of(0x0416), "pt");
        assert_eq!(lang_of(0x0401), "ar");
        assert_eq!(lang_of(0x0439), "hi");
        assert_eq!(lang_of(0x0411), "ja");
        assert_eq!(lang_of(0x0804), "zh");
        assert_eq!(lang_of(0x0422), "en", "Ukrainian is not one of the 11");
        assert_eq!(lang_of(0x0415), "en", "Polish is not one of the 11");
    }

    #[test]
    fn the_mode_follows_the_record_of_the_installed_copy() {
        assert_eq!(mode(&FakeRegistry::default()), "install");
        let user = FakeRegistry::default()
            .with(Root::CurrentUser, PRODUCT_KEY, "", r"C:\Users\a\AppData\Local\Aisana")
            .with(Root::CurrentUser, UNINSTALL_KEY, "DisplayVersion", "0.82.0");
        assert_eq!(mode(&user), "update");
        assert_eq!(installed(&user), Some(Installed { dir: r"C:\Users\a\AppData\Local\Aisana".into(), version: Some("0.82.0".into()) }));
        let machine = FakeRegistry::default().with(Root::LocalMachine, PRODUCT_KEY, "", r"C:\Program Files\Aisana");
        assert_eq!((mode(&machine), installed(&machine).unwrap().version), ("update", None));
        let empty = FakeRegistry::default().with(Root::CurrentUser, PRODUCT_KEY, "", " ");
        assert_eq!(mode(&empty), "install", "an empty record is no installation");
        assert_eq!(mode(&FakeRegistry::default().with(Root::CurrentUser, UNINSTALL_KEY, "DisplayVersion", "0.1.0")), "install");
    }

    #[test]
    fn an_update_creates_no_shortcuts_a_first_install_does() {
        assert_eq!(nsis_args("install"), ["/S"]);
        assert_eq!(nsis_args("update"), ["/S", "/NS"]);
        let user = FakeRegistry::default().with(Root::CurrentUser, PRODUCT_KEY, "", r"C:\Users\a\AppData\Local\Aisana");
        assert!(nsis_args(mode(&user)).contains(&"/NS"));
        assert!(!nsis_args(mode(&FakeRegistry::default())).contains(&"/NS"));
    }

    #[test]
    fn webview2_is_found_by_its_version() {
        assert!(!has_webview2(&FakeRegistry::default()));
        assert!(!has_webview2(&FakeRegistry::default().with(Root::LocalMachine, WEBVIEW2_KEYS[0].1, "pv", "0.0.0.0")));
        assert!(has_webview2(&FakeRegistry::default().with(Root::CurrentUser, WEBVIEW2_KEYS[2].1, "pv", "131.0.2903.70")));
    }

    #[test]
    fn the_percentage_only_grows_and_stays_within_0_100() {
        let mut m = Meter::new(1000, 0);
        assert_eq!(m.update(0, 0), 0);
        assert_eq!(m.update(250, 0), 25);
        assert_eq!(m.update(100, 0), 25, "a folder that shrinks (old files removed) does not move it back");
        assert_eq!(m.update(5000, 9000), 99, "never 100 before NSIS has finished");
        assert_eq!(m.finish(), 100);

        // An update: the folder is full already, what NSIS writes counts.
        let mut m = Meter::new(1000, 1200);
        assert_eq!(m.update(1200, 0), 0);
        assert_eq!(m.update(1200, 600), 60);
        assert_eq!(m.update(1150, 300), 60);

        let mut zero = Meter::new(0, 0);
        assert!(zero.update(u64::MAX, u64::MAX) <= 99);
    }

    #[test]
    fn the_errors_speak_the_language_of_the_window() {
        assert!(text("ru", "setup.error_exit").starts_with("Установка"));
        assert!(text("de", "setup.error_exit").starts_with("The installation"));
        assert!(text("en", "setup.error_start").contains("log"));
    }
}
