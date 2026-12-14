//! T60.F: the backdrop of the tray panel and the island. A transparent WebView2 window cannot blur the desktop with
//! `backdrop-filter`, so the «Moon» glass is the system acrylic of the window (Tauri `set_effects`) with the page's tint
//! over it. Without acrylic (an old Windows 10, «Transparency effects» off) or with an opaque style, the page draws an
//! opaque surface: the text of the windows below must never show through.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Backdrop {
    /// The system acrylic under a light tint of the page.
    Acrylic,
    /// No system effect: an opaque surface (`rgb(16 16 18 / .96)`, light `rgb(247 247 248 / .96)`).
    #[default]
    Solid,
}

/// The first Windows build whose acrylic Tauri can apply (Windows 10 1809; Windows 11 has it too).
pub const ACRYLIC_MIN_BUILD: u32 = 17763;

/// What the choice depends on.
#[derive(Debug, Clone, Copy)]
pub struct Inputs<'a> {
    /// The Windows build number; 0 when unknown.
    pub build: u32,
    /// «Transparency effects» in the settings of Windows (`EnableTransparency`, absent = on).
    pub transparency: bool,
    /// `display.windowStyle`: `moon` (absent) is glass; `graphite` and `classic` are opaque by design (DESIGN 11.4).
    pub window_style: Option<&'a str>,
}

pub fn choose(i: &Inputs) -> Backdrop {
    let glass_style = !matches!(i.window_style, Some("graphite" | "classic"));
    if glass_style && i.transparency && i.build >= ACRYLIC_MIN_BUILD {
        Backdrop::Acrylic
    } else {
        Backdrop::Solid
    }
}

/// The choice for this computer now (the registry is read on each call: a change of the setting applies at once).
pub fn current(window_style: Option<&str>) -> Backdrop {
    choose(&Inputs { build: windows_build(), transparency: transparency_on(), window_style })
}

#[cfg(windows)]
fn windows_build() -> u32 {
    use std::sync::OnceLock;
    use windows::core::w;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    static BUILD: OnceLock<u32> = OnceLock::new();
    *BUILD.get_or_init(|| {
        let mut buf = [0u16; 32];
        let mut size = std::mem::size_of_val(&buf) as u32;
        // SAFETY: `buf` and `size` live for the call and match each other.
        let read = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"), w!("CurrentBuildNumber"), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut size)) };
        if read.is_err() {
            return 0;
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..end]).trim().parse().unwrap_or(0)
    })
}

#[cfg(windows)]
fn transparency_on() -> bool {
    use windows::core::w;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
    let mut value = 1u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: `value` and `size` live for the call and match each other.
    let read = unsafe { RegGetValueW(HKEY_CURRENT_USER, w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"), w!("EnableTransparency"), RRF_RT_REG_DWORD, None, Some((&mut value as *mut u32).cast()), Some(&mut size)) };
    read.is_err() || value != 0
}

#[cfg(not(windows))]
fn windows_build() -> u32 {
    0
}

#[cfg(not(windows))]
fn transparency_on() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pick(build: u32, transparency: bool, window_style: Option<&str>) -> Backdrop {
        choose(&Inputs { build, transparency, window_style })
    }

    #[test]
    fn moon_on_a_windows_with_acrylic_and_transparency_is_acrylic() {
        assert_eq!(pick(26100, true, None), Backdrop::Acrylic);
        assert_eq!(pick(22631, true, Some("moon")), Backdrop::Acrylic);
        assert_eq!(pick(ACRYLIC_MIN_BUILD, true, None), Backdrop::Acrylic);
    }

    #[test]
    fn no_acrylic_means_an_opaque_surface() {
        assert_eq!(pick(17134, true, None), Backdrop::Solid, "Windows 10 before 1809");
        assert_eq!(pick(0, true, None), Backdrop::Solid, "the build is unknown");
        assert_eq!(pick(26100, false, None), Backdrop::Solid, "transparency effects are off");
        assert_eq!(pick(26100, true, Some("graphite")), Backdrop::Solid);
        assert_eq!(pick(26100, true, Some("classic")), Backdrop::Solid);
    }

    #[test]
    fn the_page_gets_a_lowercase_word() {
        assert_eq!(serde_json::to_value(Backdrop::Acrylic).unwrap(), "acrylic");
        assert_eq!(serde_json::to_value(Backdrop::Solid).unwrap(), "solid");
    }
}
