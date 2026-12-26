use cascolor::color::CasColor;
use cascolor::config::{Config, ThemeMode};
use cascolor::runtime::{Capabilities, Env, UiMode, detect_ui_mode};

#[test]
fn color_conversion_and_history_workflow() {
    let color = CasColor::parse("#FF5733").unwrap();
    let formats = color.to_all_formats();
    assert_eq!(formats.hex, "#FF5733");
    assert!(formats.rgb.contains("255"));
    assert!(formats.hsl.starts_with("hsl("));

    let mut config = Config::default();
    config.color_history.insert(0, color.to_hex());
    config.color_history.truncate(config.general.history_size);
    assert_eq!(config.color_history, ["#FF5733"]);
}

#[test]
fn ui_mode_selection_respects_remote_and_cli_contexts() {
    let caps = Capabilities {
        gui_supported: true,
        tui_supported: true,
        stdin_tty: true,
        stdout_tty: true,
        interactive_launch: true,
        machine_output_requested: false,
        tui_requires_formatting: true,
        local_windows_session: false,
        local_macos_session: false,
    };
    assert_eq!(
        detect_ui_mode(
            &Env::from_pairs(&[("SSH_CONNECTION", "client")]),
            &caps,
            None,
            false
        ),
        UiMode::Tui,
    );
    assert_eq!(
        detect_ui_mode(&Env::from_pairs(&[]), &caps, Some(UiMode::Cli), false),
        UiMode::Cli,
    );
}

#[test]
fn themes_and_history_settings_remain_mutable() {
    let mut config = Config::default();
    config.general.theme = ThemeMode::Light;
    config.color_history = vec!["#FF5733".to_owned()];
    assert_eq!(config.general.theme, ThemeMode::Light);
    assert_eq!(config.color_history.len(), 1);
}
