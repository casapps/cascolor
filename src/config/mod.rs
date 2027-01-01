// Configuration management

use serde::{Deserialize, Serialize};
use std::ffi::OsStr;
use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use toml_edit::{DocumentMut, Item, TableLike};

include!(concat!(env!("OUT_DIR"), "/startup_policy.rs"));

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResetNotice {
    pub recorded_version: String,
    pub reset_cutoff: String,
    pub reset_performed: bool,
    pub skipped_paths: Vec<PathBuf>,
}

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
    #[serde(default)]
    pub spec_version: Option<String>,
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
            spec_version: Some(first_run_spec_version(&crate::runtime::utc_stamp())),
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

fn version_is_older(recorded_version: Option<&str>, cutoff: &str) -> bool {
    let Some(stamp) = recorded_version else {
        return true;
    };
    stamp.len() != 12 || !stamp.bytes().all(|byte| byte.is_ascii_digit()) || stamp < cutoff
}

fn first_run_spec_version(now: &str) -> String {
    spec_version_for(
        CASCOLOR_SPEC_VERSION,
        AppResetCutoff,
        DEFAULT_APP_RESET_CUTOFF,
        AppReset,
        AppResetFloor,
        now,
    )
    .to_owned()
}

fn spec_version_for<'a>(
    title_version: &'a str,
    spec_cutoff: &'a str,
    default_cutoff: &'a str,
    app_reset: bool,
    reset_floor: Option<&'a str>,
    now: &str,
) -> &'a str {
    let cutoff = reset_cutoff_in_force(spec_cutoff, default_cutoff, now);
    [
        title_version,
        if app_reset { cutoff } else { title_version },
        reset_floor.unwrap_or(title_version),
    ]
    .into_iter()
    .max()
    .unwrap_or(title_version)
}

fn reset_cutoff_in_force<'a>(spec_cutoff: &'a str, default_cutoff: &'a str, now: &str) -> &'a str {
    if spec_cutoff > now {
        default_cutoff
    } else {
        spec_cutoff
    }
}

struct ResetPolicy<'a> {
    cutoff: &'a str,
    stale_record: bool,
    reset_enabled: bool,
}

fn reset_policy<'a>(
    recorded_version: Option<&str>,
    app_reset: bool,
    reset_floor: Option<&'a str>,
    app_reset_cutoff: &'a str,
    default_cutoff: &'a str,
) -> ResetPolicy<'a> {
    let cutoff = if app_reset {
        app_reset_cutoff
    } else {
        reset_floor.unwrap_or(default_cutoff)
    };
    ResetPolicy {
        cutoff,
        stale_record: version_is_older(recorded_version, cutoff),
        reset_enabled: app_reset || reset_floor.is_some(),
    }
}

fn recorded_spec_version(path: &Path) -> Result<Option<String>, ConfigError> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    if !metadata.is_file() {
        return Ok(None);
    }
    let contents = fs::read_to_string(path)?;
    let Ok(value) = toml::from_str::<toml::Value>(&contents) else {
        return Ok(None);
    };
    Ok(value
        .get("spec_version")
        .and_then(toml::Value::as_str)
        .map(str::to_owned))
}

fn write_spec_version(path: &Path, version: &str) -> Result<(), ConfigError> {
    if let Some(parent) = path.parent() {
        create_private_dir(parent)?;
    }
    let mut document = match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            return Err(ConfigError::IoError(io::Error::other(format!(
                "refusing to replace symbolic-link configuration at {}",
                path.display()
            ))));
        }
        Ok(metadata) if metadata.is_file() => fs::read_to_string(path)?
            .parse::<DocumentMut>()
            .map_err(|error| ConfigError::EditableParseError(error.to_string()))?,
        Ok(_) => {
            return Err(ConfigError::IoError(io::Error::other(format!(
                "configuration path is not a regular file: {}",
                path.display()
            ))));
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => DocumentMut::new(),
        Err(error) => return Err(error.into()),
    };
    document["spec_version"] = toml_edit::value(version);
    write_atomic(path, document.to_string().as_bytes())
}

struct ApplicationStateDirectories {
    owned: Vec<PathBuf>,
    skipped: Vec<PathBuf>,
    data: PathBuf,
}

fn application_state_directories() -> Result<ApplicationStateDirectories, ConfigError> {
    #[cfg(target_os = "macos")]
    let (data, cache) = {
        let home = dirs::home_dir().ok_or(ConfigError::InvalidPath)?;
        (
            home.join("Library/Application Support/casapps/cascolor/data"),
            home.join("Library/Caches/casapps/cascolor"),
        )
    };

    #[cfg(target_os = "windows")]
    let (data, cache) = {
        let local = dirs::data_local_dir().ok_or(ConfigError::InvalidPath)?;
        (
            local.join("casapps/cascolor/data"),
            local.join("casapps/cascolor/cache"),
        )
    };

    #[cfg(all(unix, not(target_os = "macos")))]
    let (data, cache) = {
        let mut data = dirs::data_local_dir().ok_or(ConfigError::InvalidPath)?;
        data.push("casapps/cascolor");
        let mut cache = dirs::cache_dir().ok_or(ConfigError::InvalidPath)?;
        cache.push("casapps/cascolor");
        (data, cache)
    };

    let directories = application_directories()?;
    let paths = vec![
        directories.config,
        data.clone(),
        cache,
        directories.logs,
        data.join("backups"),
    ];
    let home = dirs::home_dir().ok_or(ConfigError::InvalidPath)?;
    let mut owned = Vec::new();
    let mut skipped = Vec::new();
    for path in paths {
        if path_is_owned_and_safe(&path, &home)? {
            match fs::symlink_metadata(&path) {
                Ok(metadata) if metadata.file_type().is_symlink() => {
                    let target = fs::read_link(&path)?;
                    skipped.push(if target.is_absolute() {
                        target
                    } else {
                        path.parent().unwrap_or_else(|| Path::new(".")).join(target)
                    });
                }
                Ok(_) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
            owned.push(path);
        } else {
            skipped.push(path);
        }
    }
    Ok(ApplicationStateDirectories {
        owned,
        skipped,
        data,
    })
}

fn path_is_owned_and_safe(path: &Path, home: &Path) -> Result<bool, ConfigError> {
    if path.components().any(|component| {
        matches!(
            component,
            std::path::Component::ParentDir | std::path::Component::CurDir
        )
    }) {
        return Ok(false);
    }

    let home_relative = path.strip_prefix(home).ok();
    let has_application_identity = home_relative.is_some_and(|relative| {
        let components = relative.components().collect::<Vec<_>>();
        components.windows(2).any(|pair| {
            pair[0].as_os_str() == OsStr::new("casapps")
                && pair[1].as_os_str() == OsStr::new("cascolor")
        })
    });
    let root = if has_application_identity {
        home.to_path_buf()
    } else if path.starts_with("/config/cascolor") {
        PathBuf::from("/config")
    } else if path.starts_with("/data/cascolor") {
        PathBuf::from("/data")
    } else {
        return Ok(false);
    };

    let root_metadata = match fs::symlink_metadata(&root) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(true),
        Err(error) => return Err(error.into()),
    };
    if root_metadata.file_type().is_symlink() || !root_metadata.is_dir() {
        return Ok(false);
    }

    let relative = path
        .strip_prefix(&root)
        .map_err(|_| ConfigError::InvalidPath)?;
    let components = relative.components().collect::<Vec<_>>();
    let mut current = root;
    for (index, component) in components.iter().enumerate() {
        current.push(component.as_os_str());
        let metadata = match fs::symlink_metadata(&current) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(true),
            Err(error) => return Err(error.into()),
        };
        if metadata.file_type().is_symlink() {
            return Ok(index + 1 == components.len());
        }
        if index + 1 < components.len() && !metadata.is_dir() {
            return Ok(false);
        }
    }
    Ok(true)
}

struct ApplicationDirectories {
    config: PathBuf,
    logs: PathBuf,
}

fn application_directories() -> Result<ApplicationDirectories, ConfigError> {
    Ok(ApplicationDirectories {
        config: config_directory()?,
        logs: log_directory()?,
    })
}

fn clear_application_state(directories: &[PathBuf], config_file: &Path) -> Result<(), ConfigError> {
    for directory in directories {
        if directory == config_file {
            continue;
        }
        match fs::symlink_metadata(directory) {
            Ok(metadata)
                if metadata.file_type().is_symlink() || metadata.is_dir() || metadata.is_file() => {
            }
            Ok(_) => {
                return Err(ConfigError::IoError(io::Error::other(format!(
                    "cannot reset application state at {} because it is not a regular file or directory",
                    directory.display()
                ))));
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }

    for directory in directories {
        match fs::symlink_metadata(directory) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                fs::remove_file(directory)?;
            }
            Ok(metadata) if metadata.is_file() => {
                fs::remove_file(directory)?;
                create_private_dir(directory)?;
            }
            Ok(metadata) if metadata.is_dir() => clear_directory_contents(directory, config_file)?,
            Ok(_) => unreachable!("application directory types were checked before reset"),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

fn clear_directory_contents(directory: &Path, config_file: &Path) -> Result<(), ConfigError> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        if path == config_file {
            continue;
        }
        let name = entry.file_name();
        let file_type = fs::symlink_metadata(&path)?.file_type();
        if file_type.is_dir()
            && ["ssl", "tor", "i2p"]
                .iter()
                .any(|kept| name == OsStr::new(kept))
        {
            continue;
        }
        if name == OsStr::new("audit.log") && file_type.is_file() {
            continue;
        }
        if file_type.is_dir() {
            clear_directory_contents(&path, config_file)?;
            if fs::read_dir(&path)?.next().is_none() {
                fs::remove_dir(&path)?;
            }
        } else {
            fs::remove_file(&path)?;
        }
    }
    Ok(())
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

    pub fn reset_before_startup() -> Result<Option<ResetNotice>, ConfigError> {
        let path = Self::config_path()?;
        let directories = application_state_directories()?;
        let recorded = recorded_spec_version(&path)?;
        let runtime_directory = crate::lifecycle::application_runtime_directory()
            .map_err(|error| ConfigError::IoError(io::Error::other(error.to_string())))?;
        let pending_marker = runtime_directory.join("reset-pending");
        let pending = match fs::symlink_metadata(&pending_marker) {
            Ok(metadata) if metadata.is_file() => true,
            Ok(_) => {
                return Err(ConfigError::IoError(io::Error::other(format!(
                    "reset marker is not a regular file: {}",
                    pending_marker.display()
                ))));
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => false,
            Err(error) => return Err(error.into()),
        };
        let first_run = recorded.is_none()
            && !path.exists()
            && directory_has_no_entries(&directories.data)?
            && !pending;
        let now = crate::runtime::utc_stamp();
        let ordinary_cutoff = reset_cutoff_in_force(AppResetCutoff, DEFAULT_APP_RESET_CUTOFF, &now);
        let policy = reset_policy(
            recorded.as_deref(),
            AppReset,
            AppResetFloor,
            ordinary_cutoff,
            DEFAULT_APP_RESET_CUTOFF,
        );
        if pending && !policy.stale_record {
            fs::remove_file(&pending_marker)?;
            return Ok(None);
        }
        let stale = !first_run && (pending || policy.stale_record);
        if !stale {
            return Ok(None);
        }

        let reset_performed = policy.reset_enabled;
        if reset_performed {
            let config_is_owned = directories
                .owned
                .iter()
                .any(|directory| path.starts_with(directory));
            if config_is_owned {
                fs::write(&pending_marker, b"reset pending\n")?;
                clear_application_state(&directories.owned, &path)?;
                match fs::symlink_metadata(&path) {
                    Ok(metadata) if metadata.file_type().is_symlink() || metadata.is_file() => {
                        fs::remove_file(&path)?;
                    }
                    Ok(_) => {
                        return Err(ConfigError::IoError(io::Error::other(format!(
                            "cannot remove configuration at {} because it is not a regular file",
                            path.display()
                        ))));
                    }
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                    Err(error) => return Err(error.into()),
                }
                Config::default().save_to(&path)?;
                fs::remove_file(&pending_marker)?;
            } else {
                clear_application_state(&directories.owned, &path)?;
                write_spec_version(
                    &path,
                    spec_version_for(
                        CASCOLOR_SPEC_VERSION,
                        AppResetCutoff,
                        DEFAULT_APP_RESET_CUTOFF,
                        AppReset,
                        AppResetFloor,
                        &now,
                    ),
                )?;
            }
        }
        Ok(Some(ResetNotice {
            recorded_version: recorded.unwrap_or_else(|| "missing".to_owned()),
            reset_cutoff: policy.cutoff.to_owned(),
            reset_performed,
            skipped_paths: directories.skipped,
        }))
    }

    fn try_load() -> Result<Self, ConfigError> {
        let path = Self::config_path()?;
        Self::load_from(&path)
    }

    fn load_from(path: &std::path::Path) -> Result<Self, ConfigError> {
        if path.exists() {
            let contents = fs::read_to_string(path)?;
            let mut document = contents
                .parse::<DocumentMut>()
                .map_err(|error| ConfigError::EditableParseError(error.to_string()))?;
            let unknown_keys_removed = remove_unknown_keys(&mut document);
            if unknown_keys_removed {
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
        Ok(config_directory()?.join("config.toml"))
    }

    pub fn config_path_string() -> String {
        Self::config_path()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| "Unknown".to_string())
    }
}

fn directory_has_no_entries(path: &Path) -> Result<bool, ConfigError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
            return Ok(false);
        }
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(true),
        Err(error) => return Err(error.into()),
    }
    match fs::read_dir(path) {
        Ok(mut entries) => Ok(entries.next().is_none()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(true),
        Err(error) => Err(error.into()),
    }
}

fn config_directory() -> Result<PathBuf, ConfigError> {
    #[cfg(target_os = "macos")]
    {
        Ok(dirs::home_dir()
            .ok_or(ConfigError::InvalidPath)?
            .join("Library/Application Support/casapps/cascolor/config"))
    }
    #[cfg(target_os = "windows")]
    {
        Ok(dirs::config_dir()
            .ok_or(ConfigError::InvalidPath)?
            .join("casapps/cascolor/config"))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Ok(dirs::config_dir()
            .ok_or(ConfigError::InvalidPath)?
            .join("casapps/cascolor"))
    }
}

pub(crate) fn log_directory() -> Result<PathBuf, ConfigError> {
    #[cfg(target_os = "macos")]
    {
        Ok(dirs::home_dir()
            .ok_or(ConfigError::InvalidPath)?
            .join("Library/Logs/casapps/cascolor"))
    }
    #[cfg(target_os = "windows")]
    {
        Ok(dirs::data_local_dir()
            .ok_or(ConfigError::InvalidPath)?
            .join("casapps/cascolor/logs"))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Ok(dirs::state_dir()
            .ok_or(ConfigError::InvalidPath)?
            .join("casapps/cascolor/logs"))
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
            "spec_version",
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
            "# Keep this note\nspec_version = {:?}\nunknown_root = true\n[general]\ntheme = 'light'\nhistory_size = 8\nunknown_nested = 'remove'\n[logging]\nlevel = 'info'\nunknown_log = 'remove'\n",
            CASCOLOR_SPEC_VERSION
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
            "spec_version = {:?}\n[terminal]\ncolor = 'yeah'\nemoji = 'nope'\n[logging]\ncompress = 'nay'\n",
            CASCOLOR_SPEC_VERSION
        ))
        .expect("recognized boolean words should deserialize");
        assert!(config.terminal.color);
        assert!(!config.terminal.emoji);
        assert!(!config.logging.compress);
        assert!(config.terminal.color_set);
    }

    #[test]
    fn existing_install_without_spec_version_keeps_it_missing_until_reset() {
        let directory = tempfile::tempdir().expect("temporary directory should be available");
        let path = directory.path().join("config.toml");
        let previous = "[general]\ntheme = 'light'\n";
        fs::write(&path, previous).expect("old config should write");

        let config = Config::load_from(&path).expect("existing preferences should load");
        assert_eq!(config.general.theme, ThemeMode::Light);
        assert_eq!(config.spec_version, None);
        assert!(!path.with_extension("toml.bak").exists());
        let updated = fs::read_to_string(path).expect("updated config should be readable");
        assert_eq!(updated, previous);
    }

    #[test]
    fn future_reset_cutoff_is_ignored_until_its_utc_minute() {
        assert_eq!(
            reset_cutoff_in_force("202701010000", "202612311211", "202612311725"),
            "202612311211"
        );
        assert_eq!(
            reset_cutoff_in_force("202701010000", "202612311211", "202701010000"),
            "202701010000"
        );
        assert_eq!(
            spec_version_for(
                "202612311212",
                "202701010000",
                "202612311211",
                true,
                None,
                "202612311725"
            ),
            "202612311212"
        );
        assert_eq!(
            spec_version_for(
                "202612311212",
                "202701010000",
                "202612311211",
                false,
                Some("202612311300"),
                "202612311725"
            ),
            "202612311300"
        );
        assert_eq!(
            spec_version_for(
                "202612311212",
                "202701010000",
                "202612311211",
                true,
                None,
                "202701010000"
            ),
            "202701010000"
        );
        assert_eq!(
            spec_version_for(
                "202612311212",
                "202701010000",
                "202612311211",
                false,
                None,
                "202701010000"
            ),
            "202612311212"
        );
    }

    #[test]
    fn reset_floor_resets_missing_and_older_records_but_keeps_current_records() {
        let floor = "202612311300";
        let current_cutoff = "202612311725";
        let missing = reset_policy(None, false, Some(floor), current_cutoff, "202612311211");
        assert_eq!(missing.cutoff, floor);
        assert!(missing.stale_record && missing.reset_enabled);

        let older = reset_policy(
            Some("202612311259"),
            false,
            Some(floor),
            current_cutoff,
            "202612311211",
        );
        assert_eq!(older.cutoff, floor);
        assert!(older.stale_record && older.reset_enabled);

        for version in [floor, "202701010000"] {
            let current = reset_policy(
                Some(version),
                false,
                Some(floor),
                current_cutoff,
                "202612311211",
            );
            assert_eq!(current.cutoff, floor);
            assert!(!current.stale_record);
            assert!(current.reset_enabled);
        }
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
                "spec_version = {:?}\n[ui]\nmode = 'desktop'\n",
                CASCOLOR_SPEC_VERSION
            ),
        )
        .expect("test config should write");
        assert!(matches!(
            Config::load_from(&path),
            Err(ConfigError::InvalidValue(_))
        ));
    }
}
