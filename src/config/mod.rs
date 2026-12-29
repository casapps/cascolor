// Configuration management

use serde::{Deserialize, Serialize};
use std::fmt;
use std::fs;
use std::io::Write;
use std::path::PathBuf;

#[derive(Debug)]
pub enum ConfigError {
    IoError(std::io::Error),
    ParseError(toml::de::Error),
    SerializeError(toml::ser::Error),
    InvalidPath,
    InvalidValue(String),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::IoError(error) => write!(
                f,
                "{}",
                crate::i18n::render("errors.config_io", &[("error", &error.to_string())])
            ),
            ConfigError::ParseError(error) => write!(
                f,
                "{}",
                crate::i18n::render("errors.config_parse", &[("error", &error.to_string())])
            ),
            ConfigError::SerializeError(error) => write!(
                f,
                "{}",
                crate::i18n::render("errors.config_serialize", &[("error", &error.to_string())])
            ),
            ConfigError::InvalidPath => f.write_str(crate::i18n::text("errors.config_path")),
            ConfigError::InvalidValue(value) => f.write_str(&crate::i18n::render(
                "errors.config_value",
                &[("value", value)],
            )),
        }
    }
}

impl std::error::Error for ConfigError {}

impl From<std::io::Error> for ConfigError {
    fn from(e: std::io::Error) -> Self {
        ConfigError::IoError(e)
    }
}

impl From<toml::de::Error> for ConfigError {
    fn from(e: toml::de::Error) -> Self {
        ConfigError::ParseError(e)
    }
}

impl From<toml::ser::Error> for ConfigError {
    fn from(e: toml::ser::Error) -> Self {
        ConfigError::SerializeError(e)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Config {
    #[serde(default)]
    pub general: GeneralConfig,
    #[serde(default)]
    pub ui: UiConfig,
    #[serde(default)]
    pub output: OutputConfig,
    #[serde(default)]
    pub log: LogConfig,
    #[serde(default)]
    pub color_history: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogConfig {
    #[serde(default = "default_log_level")]
    pub level: String,
    #[serde(default = "default_log_rotate")]
    pub rotate: String,
    #[serde(default = "default_log_keep")]
    pub keep: String,
    #[serde(default = "default_app_log")]
    pub app: LogFileConfig,
    #[serde(default = "default_error_log")]
    pub error: LogFileConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogFileConfig {
    #[serde(default = "default_app_log_file")]
    pub file: String,
    #[serde(default = "default_log_type", rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub compress: bool,
    #[serde(default)]
    pub rotate: Option<String>,
}

impl Default for LogConfig {
    fn default() -> Self {
        Self {
            level: default_log_level(),
            rotate: default_log_rotate(),
            keep: default_log_keep(),
            app: LogFileConfig {
                file: default_app_log_file(),
                kind: default_log_type(),
                compress: false,
                rotate: None,
            },
            error: LogFileConfig {
                file: default_error_log_file(),
                kind: default_log_type(),
                compress: false,
                rotate: None,
            },
        }
    }
}

impl Default for LogFileConfig {
    fn default() -> Self {
        Self {
            file: default_app_log_file(),
            kind: default_log_type(),
            compress: false,
            rotate: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutputConfig {
    #[serde(default = "default_true")]
    pub color: bool,
}

impl Default for OutputConfig {
    fn default() -> Self {
        Self { color: true }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneralConfig {
    #[serde(default = "default_theme")]
    pub theme: ThemeMode,
    #[serde(default = "default_history_size")]
    pub history_size: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    Dark,
    Light,
    Auto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiConfig {
    #[serde(default = "default_format")]
    pub default_color_format: String,
    #[serde(default)]
    pub mode: Option<String>,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            theme: default_theme(),
            history_size: default_history_size(),
        }
    }
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            default_color_format: default_format(),
            mode: None,
        }
    }
}

fn default_theme() -> ThemeMode {
    ThemeMode::Dark
}

fn default_history_size() -> usize {
    20
}

fn default_true() -> bool {
    true
}

fn default_log_level() -> String {
    "warn".to_owned()
}
fn default_log_rotate() -> String {
    "weekly,50MB".to_owned()
}
fn default_log_keep() -> String {
    "none".to_owned()
}
fn default_app_log_file() -> String {
    "app.log".to_owned()
}
fn default_error_log_file() -> String {
    "error.log".to_owned()
}
fn default_log_type() -> String {
    "text".to_owned()
}
fn default_app_log() -> LogFileConfig {
    LogFileConfig {
        file: default_app_log_file(),
        kind: default_log_type(),
        compress: false,
        rotate: None,
    }
}
fn default_error_log() -> LogFileConfig {
    LogFileConfig {
        file: default_error_log_file(),
        kind: default_log_type(),
        compress: false,
        rotate: None,
    }
}

fn valid_rotation(value: &str) -> bool {
    let parts = value.split(',').collect::<Vec<_>>();
    let times = parts
        .iter()
        .filter(|part| matches!(**part, "daily" | "weekly" | "monthly" | "yearly"))
        .count();
    let sizes = parts
        .iter()
        .filter(|part| part.strip_suffix("MB").is_some() || part.strip_suffix("GB").is_some())
        .count();
    let has_never = parts.contains(&"never");
    !parts.is_empty()
        && parts.len() <= 2
        && times <= 1
        && sizes <= 1
        && (!has_never || parts.len() == 1)
        && parts.iter().all(|part| {
            matches!(*part, "never" | "daily" | "weekly" | "monthly" | "yearly")
                || part
                    .strip_suffix("MB")
                    .is_some_and(|size| size.parse::<u64>().is_ok_and(|n| n > 0))
                || part
                    .strip_suffix("GB")
                    .is_some_and(|size| size.parse::<u64>().is_ok_and(|n| n > 0))
        })
}

fn valid_retention(value: &str) -> bool {
    value == "none"
        || value == "forever"
        || value
            .strip_suffix('d')
            .or_else(|| value.strip_suffix('w'))
            .or_else(|| value.strip_suffix('m'))
            .is_some_and(|count| count.parse::<u64>().is_ok())
        || value.parse::<u64>().is_ok()
}

fn valid_log_filename(value: &str) -> bool {
    let path = std::path::Path::new(value);
    !value.is_empty() && path.file_name().is_some_and(|name| name == value) && !path.is_absolute()
}

fn default_format() -> String {
    "hex".to_string()
}

impl Config {
    pub fn load() -> Result<Self, ConfigError> {
        Self::try_load()
    }

    fn try_load() -> Result<Self, ConfigError> {
        let path = Self::config_path()?;
        Self::load_from(&path)
    }

    fn load_from(path: &std::path::Path) -> Result<Self, ConfigError> {
        if path.exists() {
            let contents = fs::read_to_string(path)?;
            let config: Self = toml::from_str(&contents)?;
            config.validate()?;
            Ok(config)
        } else {
            Ok(Self::default())
        }
    }

    fn validate(&self) -> Result<(), ConfigError> {
        if let Some(mode) = self.ui.mode.as_deref()
            && !matches!(mode, "auto" | "gui" | "tui" | "cli")
        {
            return Err(ConfigError::InvalidValue(format!("ui.mode={mode:?}")));
        }
        if !matches!(
            self.ui.default_color_format.as_str(),
            "hex"
                | "rgb"
                | "hsl"
                | "hsv"
                | "cmyk"
                | "lab"
                | "lch"
                | "luv"
                | "xyz"
                | "oklab"
                | "oklch"
                | "css_name"
        ) {
            return Err(ConfigError::InvalidValue(format!(
                "ui.default_color_format={:?}",
                self.ui.default_color_format
            )));
        }
        if !matches!(self.log.level.as_str(), "debug" | "info" | "warn" | "error")
            || !matches!(self.log.app.kind.as_str(), "text" | "json")
            || !matches!(self.log.error.kind.as_str(), "text" | "json")
            || !valid_rotation(&self.log.rotate)
            || !valid_retention(&self.log.keep)
            || self
                .log
                .app
                .rotate
                .as_deref()
                .is_some_and(|value| !valid_rotation(value))
            || self
                .log
                .error
                .rotate
                .as_deref()
                .is_some_and(|value| !valid_rotation(value))
            || !valid_log_filename(&self.log.app.file)
            || !valid_log_filename(&self.log.error.file)
        {
            return Err(ConfigError::InvalidValue("log settings".to_owned()));
        }
        Ok(())
    }

    pub fn save(&self) -> Result<(), ConfigError> {
        let path = Self::config_path()?;
        self.save_to(&path)
    }

    fn save_to(&self, path: &std::path::Path) -> Result<(), ConfigError> {
        self.validate()?;

        if let Some(parent) = path.parent() {
            create_private_dir(parent)?;
        }

        let contents = toml::to_string_pretty(self)?;
        let parent = path.parent().ok_or(ConfigError::InvalidPath)?;
        let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
        temporary.write_all(contents.as_bytes())?;
        temporary.as_file().sync_all()?;
        set_private_file(temporary.path())?;
        temporary.persist(path).map_err(|error| error.error)?;

        Ok(())
    }

    pub fn config_path() -> Result<PathBuf, ConfigError> {
        let mut path = dirs::config_dir().ok_or(ConfigError::InvalidPath)?;
        path.push("casapps");
        path.push("cascolor");
        path.push("config.toml");
        Ok(path)
    }

    pub fn config_path_string() -> String {
        Self::config_path()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| "Unknown".to_string())
    }
}

#[cfg(unix)]
fn create_private_dir(path: &std::path::Path) -> Result<(), ConfigError> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};

    let mut builder = fs::DirBuilder::new();
    builder.recursive(true).mode(0o700).create(path)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    Ok(())
}

#[cfg(not(unix))]
fn create_private_dir(path: &std::path::Path) -> Result<(), ConfigError> {
    fs::create_dir_all(path)?;
    Ok(())
}

#[cfg(unix)]
fn set_private_file(path: &std::path::Path) -> Result<(), ConfigError> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    Ok(())
}

#[cfg(not(unix))]
fn set_private_file(_path: &std::path::Path) -> Result<(), ConfigError> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_defaults_are_sensible_for_a_fresh_user() {
        let config = Config::default();
        assert_eq!(config.general.theme, ThemeMode::Dark);
        assert_eq!(config.general.history_size, 20);
        assert!(config.output.color);
        assert_eq!(config.ui.default_color_format, "hex");
    }

    #[test]
    fn config_validation_rejects_unknown_modes_and_formats() {
        let mut config = Config::default();
        config.ui.mode = Some("desktop".to_owned());
        assert!(matches!(
            config.validate(),
            Err(ConfigError::InvalidValue(_))
        ));
        config.ui.mode = None;
        config.ui.default_color_format = "rgb24".to_owned();
        assert!(matches!(
            config.validate(),
            Err(ConfigError::InvalidValue(_))
        ));
        config.ui.default_color_format = "hex".to_owned();
        config.log.rotate = "sometimes".to_owned();
        assert!(matches!(
            config.validate(),
            Err(ConfigError::InvalidValue(_))
        ));
    }

    #[test]
    fn logging_defaults_match_the_specification() {
        let config = Config::default();
        assert_eq!(config.log.level, "warn");
        assert_eq!(config.log.rotate, "weekly,50MB");
        assert_eq!(config.log.keep, "none");
        assert_eq!(config.log.app.file, "app.log");
        assert_eq!(config.log.error.file, "error.log");
        assert_eq!(config.log.app.kind, "text");
    }

    #[test]
    fn rotation_policy_accepts_one_time_and_size_rule_only() {
        assert!(valid_rotation("weekly,50MB"));
        assert!(valid_rotation("never"));
        assert!(!valid_rotation("weekly,daily"));
        assert!(!valid_rotation("never,50MB"));
        assert!(!valid_rotation("weekly,50MB,1GB"));
    }

    #[test]
    fn config_save_is_atomic_and_load_rejects_invalid_values() {
        let directory = tempfile::tempdir().expect("temporary directory should be available");
        let path = directory.path().join("nested/config.toml");
        let config = Config::default();
        config.save_to(&path).expect("valid config should save");
        let loaded = Config::load_from(&path).expect("saved config should load");
        assert_eq!(loaded.general.theme, ThemeMode::Dark);
        assert!(loaded.output.color);

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path)
                .expect("saved config should exist")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o600);
        }

        fs::write(&path, "[ui]\nmode = 'desktop'\n").expect("test config should write");
        assert!(matches!(
            Config::load_from(&path),
            Err(ConfigError::InvalidValue(_))
        ));
    }
}
