// Configuration management

use serde::{Deserialize, Serialize};
use std::fmt;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use toml_edit::{DocumentMut, Item, TableLike};

static INVALID_BOOLEAN_WARNED: AtomicBool = AtomicBool::new(false);

#[derive(Debug)]
pub enum ConfigError {
    IoError(std::io::Error),
    ParseError(toml::de::Error),
    EditableParseError(String),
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
            ConfigError::EditableParseError(error) => write!(
                f,
                "{}",
                crate::i18n::render("errors.config_parse", &[("error", error)])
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(default = "template_version")]
    pub template_version: String,
    #[serde(default)]
    pub general: GeneralConfig,
    #[serde(default)]
    pub ui: UiConfig,
    #[serde(default)]
    pub terminal: TerminalConfig,
    #[serde(default)]
    pub logging: LogConfig,
    #[serde(default)]
    pub color_history: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            template_version: template_version(),
            general: GeneralConfig::default(),
            ui: UiConfig::default(),
            terminal: TerminalConfig::default(),
            logging: LogConfig::default(),
            color_history: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogConfig {
    #[serde(default = "default_log_level")]
    pub level: String,
    #[serde(default = "default_log_rotate")]
    pub rotate: String,
    #[serde(default = "default_log_retention")]
    pub retention: String,
    #[serde(default = "default_true", deserialize_with = "deserialize_boolean")]
    pub compress: bool,
    #[serde(default = "default_app_log")]
    pub app_log: LogFileConfig,
    #[serde(default = "default_error_log")]
    pub error_log: LogFileConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogFileConfig {
    #[serde(default = "default_app_log_file")]
    pub file: String,
    #[serde(default)]
    pub rotate: Option<String>,
}

impl Default for LogConfig {
    fn default() -> Self {
        Self {
            level: default_log_level(),
            rotate: default_log_rotate(),
            retention: default_log_retention(),
            compress: true,
            app_log: default_app_log(),
            error_log: default_error_log(),
        }
    }
}

impl Default for LogFileConfig {
    fn default() -> Self {
        Self {
            file: default_app_log_file(),
            rotate: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TerminalConfig {
    pub color_set: bool,
    pub color: bool,
    pub emoji: bool,
}

impl Serialize for TerminalConfig {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        #[derive(Serialize)]
        struct Output {
            #[serde(skip_serializing_if = "Option::is_none")]
            color: Option<bool>,
            emoji: bool,
        }

        Output {
            color: self.color_set.then_some(self.color),
            emoji: self.emoji,
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for TerminalConfig {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Input {
            #[serde(default, deserialize_with = "deserialize_optional_boolean")]
            color: Option<bool>,
            #[serde(default = "default_true", deserialize_with = "deserialize_boolean")]
            emoji: bool,
        }

        let input = Input::deserialize(deserializer)?;
        Ok(Self {
            color_set: input.color.is_some(),
            color: input.color.unwrap_or_else(default_true),
            emoji: input.emoji,
        })
    }
}

impl Default for TerminalConfig {
    fn default() -> Self {
        Self {
            color_set: false,
            color: true,
            emoji: true,
        }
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
fn default_log_retention() -> String {
    "0".to_owned()
}
fn default_app_log_file() -> String {
    "app.log".to_owned()
}
fn default_error_log_file() -> String {
    "error.log".to_owned()
}
fn default_app_log() -> LogFileConfig {
    LogFileConfig {
        file: default_app_log_file(),
        rotate: None,
    }
}
fn default_error_log() -> LogFileConfig {
    LogFileConfig {
        file: default_error_log_file(),
        rotate: None,
    }
}

fn template_version() -> String {
    include_str!("../../AI.md")
        .lines()
        .next()
        .and_then(|line| line.rsplit_once(" - ").map(|(_, version)| version))
        .unwrap_or("0.0.000000000000")
        .to_owned()
}

fn reset_cutoff() -> String {
    let specification = include_str!("../../AI.md");
    let marker = "reset cutoff `";
    specification
        .split_once(marker)
        .and_then(|(_, tail)| tail.split_once('`').map(|(version, _)| version))
        .unwrap_or("000000000000")
        .to_owned()
}

fn version_stamp(version: &str) -> &str {
    version.rsplit('.').next().unwrap_or(version)
}

fn deserialize_boolean<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct BooleanVisitor;

    impl serde::de::Visitor<'_> for BooleanVisitor {
        type Value = bool;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("a recognized truthy or falsey boolean value")
        }

        fn visit_bool<E>(self, value: bool) -> Result<Self::Value, E> {
            Ok(value)
        }

        fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
        where
            E: serde::de::Error,
        {
            Ok(crate::runtime::parse_bool(value).unwrap_or_else(|| {
                warn_invalid_boolean(value);
                default_true()
            }))
        }

        fn visit_string<E>(self, value: String) -> Result<Self::Value, E>
        where
            E: serde::de::Error,
        {
            self.visit_str(&value)
        }

        fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
        where
            E: serde::de::Error,
        {
            self.visit_str(&value.to_string())
        }

        fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
        where
            E: serde::de::Error,
        {
            self.visit_str(&value.to_string())
        }

        fn visit_f64<E>(self, value: f64) -> Result<Self::Value, E>
        where
            E: serde::de::Error,
        {
            self.visit_str(&value.to_string())
        }
    }

    deserializer.deserialize_any(BooleanVisitor)
}

fn warn_invalid_boolean(value: &str) {
    if INVALID_BOOLEAN_WARNED
        .compare_exchange(false, true, Ordering::Relaxed, Ordering::Relaxed)
        .is_ok()
    {
        crate::logging::record(
            "config.boolean_invalid",
            "warn",
            &format!("unrecognized boolean value {value:?} ignored; default used"),
        );
    }
}

fn deserialize_optional_boolean<'de, D>(deserializer: D) -> Result<Option<bool>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    deserialize_boolean(deserializer).map(Some)
}

fn valid_rotation(value: &str) -> bool {
    let normalized = value.to_ascii_lowercase();
    let parts = normalized.split(',').map(str::trim).collect::<Vec<_>>();
    let times = parts
        .iter()
        .filter(|part| matches!(**part, "daily" | "weekly" | "monthly" | "yearly"))
        .count();
    let sizes = parts
        .iter()
        .filter(|part| crate::logging::parse_size_limit(part).is_some())
        .count();
    let has_never = parts.contains(&"never");
    !parts.is_empty()
        && parts.len() <= 2
        && times <= 1
        && sizes <= 1
        && (!has_never || parts.len() == 1)
        && parts.iter().all(|part| {
            matches!(*part, "never" | "daily" | "weekly" | "monthly" | "yearly")
                || crate::logging::parse_size_limit(part).is_some_and(|size| size > 0)
        })
}

fn valid_retention(value: &str) -> bool {
    let value = value.to_ascii_lowercase();
    value == "forever"
        || value.parse::<u64>().is_ok()
        || ["d", "w", "mo", "y"].iter().any(|unit| {
            value
                .strip_suffix(unit)
                .is_some_and(|count| !count.is_empty() && count.parse::<u64>().is_ok())
        })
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
            let parsed: toml::Value = toml::from_str(&contents)?;
            let recorded_version = parsed
                .get("template_version")
                .and_then(toml::Value::as_str)
                .unwrap_or("missing");
            let cutoff = reset_cutoff();
            if recorded_version == "missing" || version_stamp(recorded_version) < cutoff.as_str() {
                crate::logging::record(
                    "config.template_reset",
                    "warn",
                    &format!(
                        "configuration template_version={recorded_version}; reset_cutoff={cutoff}"
                    ),
                );
                fs::copy(path, path.with_extension("toml.bak"))?;
                let config = Self::default();
                config.save_to(path)?;
                return Ok(config);
            }
            let mut document = contents
                .parse::<DocumentMut>()
                .map_err(|error| ConfigError::EditableParseError(error.to_string()))?;
            if remove_unknown_keys(&mut document) {
                fs::copy(path, path.with_extension("toml.bak"))?;
                write_atomic(path, document.to_string().as_bytes())?;
            }
            let config: Self = toml::from_str(&document.to_string())?;
            config.validate()?;
            Ok(config)
        } else {
            let config = Self::default();
            config.save_to(path)?;
            Ok(config)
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
        if !matches!(
            self.logging.level.as_str(),
            "debug" | "info" | "warn" | "error"
        ) || !valid_rotation(&self.logging.rotate)
            || !valid_retention(&self.logging.retention)
            || self
                .logging
                .app_log
                .rotate
                .as_deref()
                .is_some_and(|value| !valid_rotation(value))
            || self
                .logging
                .error_log
                .rotate
                .as_deref()
                .is_some_and(|value| !valid_rotation(value))
            || !valid_log_filename(&self.logging.app_log.file)
            || !valid_log_filename(&self.logging.error_log.file)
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
        write_atomic(path, contents.as_bytes())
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

fn write_atomic(path: &std::path::Path, contents: &[u8]) -> Result<(), ConfigError> {
    let parent = path.parent().ok_or(ConfigError::InvalidPath)?;
    create_private_dir(parent)?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
    temporary.write_all(contents)?;
    temporary.as_file().sync_all()?;
    set_private_file(temporary.path())?;
    temporary.persist(path).map_err(|error| error.error)?;
    Ok(())
}

fn remove_unknown_keys(document: &mut DocumentMut) -> bool {
    let mut changed = remove_unlisted(
        document.as_table_mut(),
        &[
            "template_version",
            "general",
            "ui",
            "terminal",
            "logging",
            "color_history",
        ],
    );
    for (name, allowed) in [
        ("general", &["theme", "history_size"][..]),
        ("ui", &["default_color_format", "mode"][..]),
        ("terminal", &["color", "emoji"][..]),
        (
            "logging",
            &[
                "level",
                "rotate",
                "retention",
                "compress",
                "app_log",
                "error_log",
            ][..],
        ),
    ] {
        if let Some(table) = document.get_mut(name).and_then(Item::as_table_like_mut) {
            changed |= remove_unlisted(table, allowed);
        }
    }
    if let Some(logging) = document
        .get_mut("logging")
        .and_then(Item::as_table_like_mut)
    {
        for name in ["app_log", "error_log"] {
            if let Some(table) = logging.get_mut(name).and_then(Item::as_table_like_mut) {
                changed |= remove_unlisted(table, &["file", "rotate"]);
            }
        }
    }
    changed
}

fn remove_unlisted(table: &mut dyn TableLike, allowed: &[&str]) -> bool {
    let unknown = table
        .iter()
        .map(|(key, _)| key.to_owned())
        .filter(|key| !allowed.contains(&key.as_str()))
        .collect::<Vec<_>>();
    for key in &unknown {
        table.remove(key);
    }
    !unknown.is_empty()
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
        assert!(config.terminal.color);
        assert!(config.terminal.emoji);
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
        config.logging.rotate = "sometimes".to_owned();
        assert!(matches!(
            config.validate(),
            Err(ConfigError::InvalidValue(_))
        ));
    }

    #[test]
    fn logging_defaults_match_the_specification() {
        let config = Config::default();
        assert_eq!(config.logging.level, "warn");
        assert_eq!(config.logging.rotate, "weekly,50MB");
        assert_eq!(config.logging.retention, "0");
        assert!(config.logging.compress);
        assert_eq!(config.logging.app_log.file, "app.log");
        assert_eq!(config.logging.error_log.file, "error.log");
    }

    #[test]
    fn rotation_policy_accepts_one_time_and_size_rule_only() {
        assert!(valid_rotation("weekly,50MB"));
        assert!(valid_rotation("WeEkLy, 50mb"));
        assert!(valid_rotation("80K"));
        assert!(valid_rotation("2"));
        assert!(valid_rotation("never"));
        assert!(!valid_rotation("weekly,daily"));
        assert!(!valid_rotation("never,50MB"));
        assert!(!valid_rotation("weekly,50MB,1GB"));
    }

    #[test]
    fn unknown_config_keys_are_backed_up_removed_and_comments_are_kept() {
        let directory = tempfile::tempdir().expect("temporary directory should be available");
        let path = directory.path().join("config.toml");
        let previous = format!(
            "# Keep this note\ntemplate_version = {:?}\nunknown_root = true\n[general]\ntheme = 'light'\nhistory_size = 8\nunknown_nested = 'remove'\n[logging]\nlevel = 'info'\nunknown_log = 'remove'\n",
            template_version()
        );
        fs::write(&path, &previous).expect("test config should write");

        let loaded = Config::load_from(&path).expect("known config keys should load");
        assert_eq!(loaded.general.theme, ThemeMode::Light);
        assert_eq!(loaded.general.history_size, 8);
        assert_eq!(
            fs::read_to_string(path.with_extension("toml.bak")).unwrap(),
            previous
        );
        let cleaned = fs::read_to_string(path).expect("cleaned config should be readable");
        assert!(cleaned.contains("# Keep this note"));
        assert!(!cleaned.contains("unknown_root"));
        assert!(!cleaned.contains("unknown_nested"));
        assert!(!cleaned.contains("unknown_log"));
    }

    #[test]
    fn boolean_settings_use_the_shared_truthy_falsey_words() {
        let config: Config = toml::from_str(&format!(
            "template_version = {:?}\n[terminal]\ncolor = 'yeah'\nemoji = 'nope'\n[logging]\ncompress = 'nay'\n",
            template_version()
        ))
        .expect("recognized boolean words should deserialize");
        assert!(config.terminal.color);
        assert!(!config.terminal.emoji);
        assert!(!config.logging.compress);
        assert!(config.terminal.color_set);
    }

    #[test]
    fn missing_template_version_resets_config_and_keeps_exact_backup() {
        let directory = tempfile::tempdir().expect("temporary directory should be available");
        let path = directory.path().join("config.toml");
        let previous = "[general]\ntheme = 'light'\n";
        fs::write(&path, previous).expect("old config should write");

        let config = Config::load_from(&path).expect("old config should reset");
        assert_eq!(config.general.theme, ThemeMode::Dark);
        assert_eq!(
            fs::read_to_string(path.with_extension("toml.bak")).unwrap(),
            previous
        );
        assert_eq!(
            Config::load_from(&path).unwrap().template_version,
            template_version()
        );
    }

    #[test]
    fn config_save_is_atomic_and_load_rejects_invalid_values() {
        let directory = tempfile::tempdir().expect("temporary directory should be available");
        let path = directory.path().join("nested/config.toml");
        let config = Config::default();
        config.save_to(&path).expect("valid config should save");
        let loaded = Config::load_from(&path).expect("saved config should load");
        assert_eq!(loaded.general.theme, ThemeMode::Dark);
        assert!(loaded.terminal.color);
        assert!(!loaded.terminal.color_set);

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

        fs::write(
            &path,
            format!(
                "template_version = {:?}\n[ui]\nmode = 'desktop'\n",
                template_version()
            ),
        )
        .expect("test config should write");
        assert!(matches!(
            Config::load_from(&path),
            Err(ConfigError::InvalidValue(_))
        ));
    }
}
