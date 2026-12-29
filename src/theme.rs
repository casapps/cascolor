use crate::config::ThemeMode;
use std::sync::OnceLock;

static SYSTEM_THEME_IS_DARK: OnceLock<Option<bool>> = OnceLock::new();

pub fn system_theme_is_dark(mode: &ThemeMode) -> Option<bool> {
    if !matches!(mode, ThemeMode::Auto) {
        return None;
    }
    SYSTEM_THEME_IS_DARK
        .get_or_init(detect_system_theme)
        .to_owned()
}

fn detect_system_theme() -> Option<bool> {
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    {
        futures_lite::future::block_on(async {
            let connection = zbus::Connection::session().await.ok()?;
            let proxy = zbus::Proxy::new(
                &connection,
                "org.freedesktop.portal.Desktop",
                "/org/freedesktop/portal/desktop",
                "org.freedesktop.portal.Settings",
            )
            .await
            .ok()?;
            let value: zbus::OwnedVariant = proxy
                .call("Read", &("org.freedesktop.appearance", "color-scheme"))
                .await
                .ok()?;
            match u32::try_from(&value).ok()? {
                1 => Some(true),
                2 => Some(false),
                _ => None,
            }
        })
    }
    #[cfg(target_os = "windows")]
    {
        windows_system_theme_is_dark()
    }
    #[cfg(target_os = "macos")]
    {
        let output = std::process::Command::new("defaults")
            .args(["read", "-g", "AppleInterfaceStyle"])
            .output()
            .ok()?;
        Some(
            String::from_utf8_lossy(&output.stdout)
                .trim()
                .eq_ignore_ascii_case("dark"),
        )
    }
    #[cfg(not(any(
        target_os = "linux",
        target_os = "freebsd",
        target_os = "windows",
        target_os = "macos"
    )))]
    None
}

#[cfg(target_os = "windows")]
fn windows_system_theme_is_dark() -> Option<bool> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, KEY_READ, REG_DWORD, RegCloseKey, RegOpenKeyExW, RegQueryValueExW,
    };

    let key_path =
        std::ffi::OsStr::new("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize")
            .encode_wide()
            .chain(Some(0))
            .collect::<Vec<_>>();
    let value_name = "AppsUseLightTheme"
        .encode_utf16()
        .chain(Some(0))
        .collect::<Vec<_>>();
    let mut key = std::ptr::null_mut();
    let status =
        unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, key_path.as_ptr(), 0, KEY_READ, &mut key) };
    if status != 0 {
        return None;
    }
    let mut value = 1u32;
    let mut value_type = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegQueryValueExW(
            key,
            value_name.as_ptr(),
            std::ptr::null(),
            &mut value_type,
            (&mut value as *mut u32).cast(),
            &mut size,
        )
    };
    unsafe { RegCloseKey(key) };
    (status == 0 && value_type == REG_DWORD).then_some(value == 0)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Color {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

impl Color {
    pub const fn new(red: u8, green: u8, blue: u8) -> Self {
        Self { red, green, blue }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StatusColors {
    pub fg: Color,
    pub bg: Color,
    pub border: Color,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Theme {
    pub bg: Color,
    pub bg_subtle: Color,
    pub bg_elevated: Color,
    pub bg_overlay: Color,
    pub bg_inset: Color,
    pub fg: Color,
    pub fg_muted: Color,
    pub fg_subtle: Color,
    pub fg_disabled: Color,
    pub fg_on_accent: Color,
    pub fg_link: Color,
    pub border_subtle: Color,
    pub border: Color,
    pub border_strong: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_pressed: Color,
    pub accent_subtle: Color,
    pub accent_fg: Color,
    pub success: StatusColors,
    pub warning: StatusColors,
    pub error: StatusColors,
    pub info: StatusColors,
}

impl Theme {
    pub fn resolve(mode: &ThemeMode, system_is_dark: Option<bool>) -> Self {
        if matches!(mode, ThemeMode::Light)
            || (matches!(mode, ThemeMode::Auto) && system_is_dark == Some(false))
        {
            Self::light()
        } else {
            Self::dark()
        }
    }

    pub fn dark() -> Self {
        Self {
            bg: Color::new(40, 42, 54),
            bg_subtle: Color::new(33, 34, 44),
            bg_elevated: Color::new(43, 45, 58),
            bg_overlay: Color::new(52, 55, 70),
            bg_inset: Color::new(30, 31, 41),
            fg: Color::new(248, 248, 242),
            fg_muted: Color::new(163, 169, 204),
            fg_subtle: Color::new(123, 131, 173),
            fg_disabled: Color::new(86, 95, 137),
            fg_on_accent: Color::new(40, 42, 54),
            fg_link: Color::new(189, 147, 249),
            border_subtle: Color::new(43, 45, 58),
            border: Color::new(68, 71, 90),
            border_strong: Color::new(163, 169, 204),
            accent: Color::new(189, 147, 249),
            accent_hover: Color::new(202, 169, 250),
            accent_pressed: Color::new(166, 121, 242),
            accent_subtle: Color::new(61, 58, 92),
            accent_fg: Color::new(189, 147, 249),
            success: StatusColors {
                fg: Color::new(80, 250, 123),
                bg: Color::new(22, 40, 29),
                border: Color::new(47, 168, 85),
            },
            warning: StatusColors {
                fg: Color::new(255, 184, 108),
                bg: Color::new(46, 33, 19),
                border: Color::new(214, 143, 62),
            },
            error: StatusColors {
                fg: Color::new(255, 85, 85),
                bg: Color::new(46, 22, 22),
                border: Color::new(214, 63, 63),
            },
            info: StatusColors {
                fg: Color::new(139, 233, 253),
                bg: Color::new(22, 40, 42),
                border: Color::new(79, 196, 220),
            },
        }
    }

    pub fn light() -> Self {
        Self {
            bg: Color::new(255, 255, 255),
            bg_subtle: Color::new(246, 248, 250),
            bg_elevated: Color::new(255, 255, 255),
            bg_overlay: Color::new(255, 255, 255),
            bg_inset: Color::new(234, 238, 242),
            fg: Color::new(31, 35, 40),
            fg_muted: Color::new(99, 108, 118),
            fg_subtle: Color::new(129, 139, 152),
            fg_disabled: Color::new(173, 181, 192),
            fg_on_accent: Color::new(255, 255, 255),
            fg_link: Color::new(9, 105, 218),
            border_subtle: Color::new(234, 238, 242),
            border: Color::new(208, 215, 222),
            border_strong: Color::new(99, 108, 118),
            accent: Color::new(9, 105, 218),
            accent_hover: Color::new(8, 96, 202),
            accent_pressed: Color::new(5, 80, 174),
            accent_subtle: Color::new(221, 244, 255),
            accent_fg: Color::new(9, 105, 218),
            success: StatusColors {
                fg: Color::new(26, 127, 55),
                bg: Color::new(218, 251, 225),
                border: Color::new(130, 207, 176),
            },
            warning: StatusColors {
                fg: Color::new(154, 103, 0),
                bg: Color::new(255, 248, 197),
                border: Color::new(212, 167, 44),
            },
            error: StatusColors {
                fg: Color::new(209, 36, 47),
                bg: Color::new(255, 235, 233),
                border: Color::new(207, 34, 46),
            },
            info: StatusColors {
                fg: Color::new(9, 105, 218),
                bg: Color::new(221, 244, 255),
                border: Color::new(84, 174, 255),
            },
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TerminalPalette {
    pub foreground: String,
    pub muted: String,
    pub subtle: String,
    pub disabled: String,
    pub on_accent: String,
    pub primary: String,
    pub success: String,
    pub warning: String,
    pub error: String,
    pub info: String,
    pub border: String,
}

pub fn terminal_palette_dark() -> TerminalPalette {
    TerminalPalette {
        foreground: "15".into(),
        muted: "7".into(),
        subtle: "8".into(),
        disabled: "8".into(),
        on_accent: "0".into(),
        primary: "13".into(),
        success: "10".into(),
        warning: "11".into(),
        error: "9".into(),
        info: "12".into(),
        border: "13".into(),
    }
}

pub fn terminal_palette_light() -> TerminalPalette {
    TerminalPalette {
        foreground: "0".into(),
        muted: "8".into(),
        subtle: "8".into(),
        disabled: "8".into(),
        on_accent: "15".into(),
        primary: "4".into(),
        success: "2".into(),
        warning: "3".into(),
        error: "1".into(),
        info: "4".into(),
        border: "4".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_theme_modes_override_system_preference() {
        assert_eq!(Theme::resolve(&ThemeMode::Dark, Some(false)), Theme::dark());
        assert_eq!(
            Theme::resolve(&ThemeMode::Light, Some(true)),
            Theme::light()
        );
    }

    #[test]
    fn auto_theme_uses_system_preference_and_defaults_to_dark() {
        assert_eq!(
            Theme::resolve(&ThemeMode::Auto, Some(false)),
            Theme::light()
        );
        assert_eq!(Theme::resolve(&ThemeMode::Auto, Some(true)), Theme::dark());
        assert_eq!(Theme::resolve(&ThemeMode::Auto, None), Theme::dark());
    }
}
