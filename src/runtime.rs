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
        self.0.get(key).is_some_and(|value| {
            !value.is_empty()
                && !matches!(value.to_ascii_lowercase().as_str(), "0" | "false" | "no")
        })
    }

    fn is(&self, key: &str, value: &str) -> bool {
        self.0.get(key).is_some_and(|found| found == value)
    }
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
        Self {
            gui_supported: true,
            tui_supported: true,
            stdin_tty: std::io::stdin().is_terminal(),
            stdout_tty: std::io::stdout().is_terminal(),
            interactive_launch: std::io::stdin().is_terminal(),
            machine_output_requested: false,
            tui_requires_formatting: true,
            local_windows_session: cfg!(target_os = "windows"),
            local_macos_session: cfg!(target_os = "macos"),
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
    if caps.gui_supported && !remote && !headless && display && caps.interactive_launch {
        return UiMode::Gui;
    }
    let no_tui = plain
        || !caps.stdin_tty
        || !caps.stdout_tty
        || env.is("TERM", "dumb")
        || env.truthy("CI")
        || (env.truthy("NO_COLOR") && caps.tui_requires_formatting)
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
    fn prefers_local_gui_and_blocks_remote_gui() {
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
}
