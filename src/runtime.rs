use std::collections::HashMap;
use std::io::IsTerminal;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UiMode {
    Gui,
    Tui,
    Cli,
}

pub struct Env(HashMap<String, String>);

impl Env {
    pub fn from_process() -> Self {
        Self(std::env::vars().collect())
    }

    pub fn from_pairs(values: &[(&str, &str)]) -> Self {
        Self(
            values
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect(),
        )
    }

    fn has(&self, key: &str) -> bool {
        self.0.get(key).is_some_and(|value| !value.is_empty())
    }

    fn truthy(&self, key: &str) -> bool {
        self.0
            .get(key)
            .is_some_and(|value| parse_bool(value) == Some(true))
    }

    fn falsey(&self, key: &str) -> bool {
        self.0
            .get(key)
            .is_some_and(|value| parse_bool(value) == Some(false))
    }

    fn is(&self, key: &str, value: &str) -> bool {
        self.0.get(key).is_some_and(|found| found == value)
    }
}

pub fn parse_bool(value: &str) -> Option<bool> {
    let value = value.trim().to_ascii_lowercase();
    if is_truthy(&value) {
        Some(true)
    } else if is_falsey(&value) {
        Some(false)
    } else {
        None
    }
}

pub fn utc_stamp() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};

    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time must not predate the Unix epoch")
        .as_secs();
    let days = (seconds / 86_400) as i64;
    let seconds_in_day = seconds % 86_400;
    let shifted_days = days + 719_468;
    let era = if shifted_days >= 0 {
        shifted_days
    } else {
        shifted_days - 146_096
    } / 146_097;
    let day_of_era = shifted_days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    if month <= 2 {
        year += 1;
    }
    let hour = seconds_in_day / 3_600;
    let minute = seconds_in_day % 3_600 / 60;
    format!("{year:04}{month:02}{day:02}{hour:02}{minute:02}")
}

fn is_truthy(value: &str) -> bool {
    matches!(
        value.to_ascii_lowercase().as_str(),
        "1" | "y"
            | "t"
            | "yes"
            | "true"
            | "on"
            | "ok"
            | "okay"
            | "enable"
            | "enabled"
            | "yep"
            | "yup"
            | "yeah"
            | "ja"
            | "aye"
            | "si"
            | "oui"
            | "da"
            | "hai"
            | "affirmative"
            | "accept"
            | "allow"
            | "grant"
            | "agree"
            | "approve"
            | "confirm"
            | "permit"
            | "include"
            | "active"
            | "sure"
            | "totally"
            | "always"
    )
}

fn is_falsey(value: &str) -> bool {
    matches!(
        value.to_ascii_lowercase().as_str(),
        "0" | "n"
            | "f"
            | "no"
            | "false"
            | "off"
            | "disable"
            | "disabled"
            | "nope"
            | "nah"
            | "nay"
            | "nee"
            | "nix"
            | "nein"
            | "non"
            | "niet"
            | "iie"
            | "lie"
            | "negative"
            | "reject"
            | "block"
            | "revoke"
            | "deny"
            | "disagree"
            | "decline"
            | "cancel"
            | "forbid"
            | "exclude"
            | "inactive"
            | "noway"
            | "never"
            | "none"
    )
}

#[derive(Clone, Copy, Debug)]
pub struct Capabilities {
    pub gui_supported: bool,
    pub tui_supported: bool,
    pub stdin_tty: bool,
    pub stdout_tty: bool,
    pub interactive_launch: bool,
    pub machine_output_requested: bool,
    pub tui_requires_formatting: bool,
    pub local_windows_session: bool,
    pub local_macos_session: bool,
}

impl Capabilities {
    pub fn from_process() -> Self {
        let has_display = std::env::var_os("WAYLAND_DISPLAY")
            .is_some_and(|value| !value.is_empty())
            || std::env::var_os("DISPLAY").is_some_and(|value| !value.is_empty());
        let local_desktop = (cfg!(target_os = "windows") || cfg!(target_os = "macos"))
            && !std::env::var("CI").is_ok_and(|value| parse_bool(&value) == Some(true));
        Self {
            gui_supported: cfg!(any(
                target_os = "linux",
                target_os = "macos",
                target_os = "windows"
            )),
            tui_supported: true,
            stdin_tty: std::io::stdin().is_terminal(),
            stdout_tty: std::io::stdout().is_terminal(),
            interactive_launch: std::io::stdin().is_terminal() || has_display || local_desktop,
            machine_output_requested: false,
            tui_requires_formatting: true,
            local_windows_session: cfg!(target_os = "windows") && local_desktop,
            local_macos_session: cfg!(target_os = "macos") && local_desktop,
        }
    }
}

pub fn detect_ui_mode(
    env: &Env,
    caps: &Capabilities,
    forced: Option<UiMode>,
    plain: bool,
) -> UiMode {
    if let Some(mode) = forced {
        return mode;
    }
    let remote = [
        "SSH_CONNECTION",
        "SSH_CLIENT",
        "SSH_TTY",
        "MOSH_IP",
        "MOSH_KEY",
    ]
    .iter()
    .any(|name| env.has(name));
    let display = env.has("WAYLAND_DISPLAY")
        || env.has("DISPLAY")
        || caps.local_windows_session
        || caps.local_macos_session;
    let headless = env.truthy("CASCOLOR_HEADLESS");
    let automation = env.truthy("CI") || (env.has("CI") && !env.falsey("CI"));
    if caps.gui_supported
        && !env.is("TERM", "dumb")
        && !remote
        && !headless
        && display
        && caps.interactive_launch
    {
        return UiMode::Gui;
    }
    let no_tui = plain
        || !caps.stdin_tty
        || !caps.stdout_tty
        || env.is("TERM", "dumb")
        || automation
        || (env.has("NO_COLOR") && caps.tui_requires_formatting)
        || caps.machine_output_requested;
    if caps.tui_supported && !no_tui {
        UiMode::Tui
    } else {
        UiMode::Cli
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caps() -> Capabilities {
        Capabilities {
            gui_supported: true,
            tui_supported: true,
            stdin_tty: true,
            stdout_tty: true,
            interactive_launch: true,
            machine_output_requested: false,
            tui_requires_formatting: true,
            local_windows_session: false,
            local_macos_session: false,
        }
    }

    #[test]
    fn prefers_local_gui_and_keeps_tui_available_over_ssh() {
        assert_eq!(
            detect_ui_mode(
                &Env::from_pairs(&[("WAYLAND_DISPLAY", "wayland-0")]),
                &caps(),
                None,
                false
            ),
            UiMode::Gui
        );
        assert_eq!(
            detect_ui_mode(
                &Env::from_pairs(&[("DISPLAY", ":0"), ("SSH_TTY", "/dev/pts/0")]),
                &caps(),
                None,
                false
            ),
            UiMode::Tui
        );
    }

    #[test]
    fn term_dumb_blocks_automatic_gui_selection() {
        assert_eq!(
            detect_ui_mode(
                &Env::from_pairs(&[("DISPLAY", ":0"), ("TERM", "dumb")]),
                &caps(),
                None,
                false,
            ),
            UiMode::Cli
        );
    }

    #[test]
    fn selects_cli_for_plain_or_noninteractive_contexts() {
        let mut capabilities = caps();
        capabilities.stdout_tty = false;
        assert_eq!(
            detect_ui_mode(&Env::from_pairs(&[]), &capabilities, None, false),
            UiMode::Cli
        );
        assert_eq!(
            detect_ui_mode(&Env::from_pairs(&[]), &caps(), None, true),
            UiMode::Cli
        );
    }

    #[test]
    fn explicit_mode_wins_and_automation_uses_cli() {
        assert_eq!(
            detect_ui_mode(
                &Env::from_pairs(&[("CI", "true")]),
                &caps(),
                Some(UiMode::Gui),
                false
            ),
            UiMode::Gui
        );
        assert_eq!(
            detect_ui_mode(&Env::from_pairs(&[("CI", "true")]), &caps(), None, false),
            UiMode::Cli
        );
    }

    #[test]
    fn boolean_words_are_trimmed_and_case_insensitive() {
        for value in ["  TRUE ", "Ja", "enabled", "OKAY", "always"] {
            assert!(Env::from_pairs(&[("VALUE", value)]).truthy("VALUE"));
        }
        for value in ["  FALSE ", "No", "disabled", "NIET", "never"] {
            assert!(Env::from_pairs(&[("VALUE", value)]).falsey("VALUE"));
        }
        let unknown = Env::from_pairs(&[("VALUE", "perhaps")]);
        assert!(!unknown.truthy("VALUE"));
        assert!(!unknown.falsey("VALUE"));
    }

    #[test]
    fn nonempty_no_color_prevents_automatic_tui_selection() {
        assert_eq!(
            detect_ui_mode(
                &Env::from_pairs(&[("NO_COLOR", "anything")]),
                &caps(),
                None,
                false
            ),
            UiMode::Cli
        );
        assert_eq!(
            detect_ui_mode(&Env::from_pairs(&[("NO_COLOR", "")]), &caps(), None, false),
            UiMode::Tui
        );
    }
}
