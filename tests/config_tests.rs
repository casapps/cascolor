use cascolor::config::{Config, ThemeMode};

#[test]
fn defaults_use_user_friendly_settings() {
    let config = Config::default();
    assert_eq!(config.general.theme, ThemeMode::Dark);
    assert_eq!(config.general.history_size, 20);
    assert_eq!(config.updates.channel, "stable");
    assert_eq!(config.ui.default_color_format, "hex");
    assert!(config.color_history.is_empty());
    assert!(config.ui.mode.is_none());
}

#[test]
fn config_round_trips_theme_mode_and_history() {
    let mut config = Config::default();
    config.general.theme = ThemeMode::Light;
    config.ui.mode = Some("tui".to_owned());
    config.color_history.push("#FF5733".to_owned());
    let encoded = toml::to_string(&config).unwrap();
    let decoded: Config = toml::from_str(&encoded).unwrap();
    assert_eq!(decoded.general.theme, ThemeMode::Light);
    assert_eq!(decoded.ui.mode.as_deref(), Some("tui"));
    assert_eq!(decoded.color_history, ["#FF5733"]);
}

#[test]
fn partial_config_uses_defaults_for_missing_fields() {
    let config: Config = toml::from_str("[general]\ntheme = \"auto\"\n").unwrap();
    assert_eq!(config.general.theme, ThemeMode::Auto);
    assert_eq!(config.general.history_size, 20);
    assert_eq!(config.updates.channel, "stable");
    assert!(config.ui.mode.is_none());
}
