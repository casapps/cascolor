use crate::config::Config;
use flate2::{Compression, write::GzEncoder};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

struct Logger {
    directory: PathBuf,
    config: std::sync::RwLock<crate::config::LogConfig>,
}

static LOGGER: OnceLock<Logger> = OnceLock::new();
static WRITE_LOCK: Mutex<()> = Mutex::new(());
const EVENT_IDS: &[&str] = &[
    "app.started",
    "app.stopped",
    "app.failed",
    "config.loaded",
    "config.template_reset",
    "config.boolean_invalid",
    "config.load_failed",
    "config.saved",
    "config.save_failed",
    "security.permission_denied",
    "state.color_saved",
    "state.color_save_failed",
];

pub fn initialize(config: &Config) -> io::Result<()> {
    let mut directory = dirs::data_local_dir().ok_or_else(|| {
        io::Error::new(io::ErrorKind::NotFound, "local data directory unavailable")
    })?;
    directory.push("casapps");
    directory.push("cascolor");
    directory.push("logs");
    create_private_dir(&directory)?;
    let old_directory = directory.join("old");
    create_private_dir(&old_directory)?;
    for file_config in [&config.logging.app_log, &config.logging.error_log] {
        let path = directory.join(&file_config.file);
        OpenOptions::new().create(true).append(true).open(&path)?;
        set_private_file(&path)?;
    }
    LOGGER
        .set(Logger {
            directory,
            config: std::sync::RwLock::new(config.logging.clone()),
        })
        .map_err(|_| io::Error::other("logging was initialized more than once"))
}

pub fn reconfigure(config: &Config) {
    if let Some(logger) = LOGGER.get()
        && let Ok(mut current) = logger.config.write()
    {
        let replacement = config.logging.clone();
        let _ = std::mem::replace(&mut *current, replacement);
    }
}

pub fn record(event_id: &str, level: &str, message: &str) {
    assert!(
        EVENT_IDS.contains(&event_id),
        "operational log event ID must be declared"
    );
    let Some(logger) = LOGGER.get() else {
        return;
    };
    let Ok(config) = logger.config.read() else {
        return;
    };
    let level = level.to_ascii_lowercase();
    if level_rank(&level) < level_rank(&config.level) {
        return;
    }
    let Ok(_guard) = WRITE_LOCK.lock() else {
        return;
    };
    let timestamp = now_seconds();
    let mut files = vec![(&config.app_log, config.rotate.as_str())];
    if matches!(level.as_str(), "warn" | "error") {
        files.push((&config.error_log, config.rotate.as_str()));
    }
    for (file_config, default_rotation) in files {
        let path = logger.directory.join(&file_config.file);
        let rotation = file_config.rotate.as_deref().unwrap_or(default_rotation);
        if rotate_if_needed(
            &path,
            rotation,
            config.retention.as_str(),
            config.compress,
            timestamp,
        )
        .is_err()
        {
            continue;
        }
        if append_record(&path, timestamp, event_id, &level, message).is_err() {
            continue;
        }
    }
}

fn append_record(
    path: &Path,
    timestamp: u64,
    event_id: &str,
    level: &str,
    message: &str,
) -> io::Result<()> {
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    set_private_file(path)?;
    writeln!(file, "{timestamp} {event_id} {level}: {message}")
}

fn rotate_if_needed(
    path: &Path,
    policy: &str,
    keep: &str,
    compress: bool,
    now: u64,
) -> io::Result<()> {
    if !path.exists() || policy == "never" {
        return Ok(());
    }
    let metadata = fs::metadata(path)?;
    let modified = metadata
        .modified()?
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let normalized_policy = policy.to_ascii_lowercase();
    let rotate = normalized_policy.split(',').any(|part| match part.trim() {
        "daily" => now / 86_400 != modified / 86_400,
        "weekly" => now / 604_800 != modified / 604_800,
        "monthly" => now.saturating_sub(modified) >= 30 * 86_400,
        "yearly" => now.saturating_sub(modified) >= 365 * 86_400,
        _ => parse_size_limit(part).is_some_and(|limit| metadata.len() >= limit),
    });
    if !rotate {
        return Ok(());
    }
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let old_directory = parent.join("old");
    create_private_dir(&old_directory)?;
    let stem = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "log path has no filename"))?;
    let mut rotated = old_directory.join(format!("{}.{}", stem.to_string_lossy(), now));
    let mut collision = 0u32;
    while rotated.exists() {
        collision = collision.saturating_add(1);
        rotated = old_directory.join(format!("{}.{}.{}", stem.to_string_lossy(), now, collision));
    }
    fs::rename(path, &rotated)?;
    if keep == "0" {
        fs::remove_file(rotated)?;
        return Ok(());
    }
    if compress {
        compress_file(&rotated)?;
    }
    prune_rotated(&old_directory, stem.to_string_lossy().as_ref(), keep, now)
}

fn compress_file(path: &Path) -> io::Result<()> {
    let output_path = PathBuf::from(format!("{}.gz", path.display()));
    let mut input = File::open(path)?;
    let output = File::create(&output_path)?;
    set_private_file(&output_path)?;
    let mut encoder = GzEncoder::new(output, Compression::default());
    io::copy(&mut input, &mut encoder)?;
    encoder.finish()?.sync_all()?;
    fs::remove_file(path)
}

fn prune_rotated(directory: &Path, stem: &str, keep: &str, now: u64) -> io::Result<()> {
    let prefix = format!("{stem}.");
    let mut rotated = fs::read_dir(directory)?
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name();
            let name = name.to_str()?;
            let timestamp = name
                .strip_prefix(&prefix)?
                .split('.')
                .next()?
                .parse::<u64>()
                .ok()?;
            Some((timestamp, entry.path()))
        })
        .collect::<Vec<_>>();
    rotated.sort_by_key(|(timestamp, _)| std::cmp::Reverse(*timestamp));
    let keep = keep.to_ascii_lowercase();
    let age_limit = retention_seconds(&keep);
    let count_limit = keep.parse::<usize>().ok();
    for (index, (timestamp, old_path)) in rotated.into_iter().enumerate() {
        if count_limit.is_some_and(|limit| index >= limit)
            || age_limit.is_some_and(|age| now.saturating_sub(timestamp) > age)
        {
            fs::remove_file(old_path)?;
        }
    }
    Ok(())
}

fn retention_seconds(value: &str) -> Option<u64> {
    let units = ["mo", "d", "w", "y"];
    let unit = units.iter().find(|unit| value.ends_with(**unit)).copied()?;
    let count = value.strip_suffix(unit)?.parse::<u64>().ok()?;
    match unit {
        "d" => Some(count.saturating_mul(86_400)),
        "w" => Some(count.saturating_mul(7 * 86_400)),
        "mo" => Some(count.saturating_mul(30 * 86_400)),
        "y" => Some(count.saturating_mul(365 * 86_400)),
        _ => None,
    }
}

pub(crate) fn parse_size_limit(value: &str) -> Option<u64> {
    let value = value.trim().to_ascii_uppercase();
    let (number, multiplier) = if let Some(number) = value.strip_suffix("KB") {
        (number, 1024)
    } else if let Some(number) = value.strip_suffix('K') {
        (number, 1024)
    } else if let Some(number) = value.strip_suffix("MB") {
        (number, 1024 * 1024)
    } else if let Some(number) = value.strip_suffix('M') {
        (number, 1024 * 1024)
    } else if let Some(number) = value.strip_suffix("GB") {
        (number, 1024 * 1024 * 1024)
    } else if let Some(number) = value.strip_suffix('G') {
        (number, 1024 * 1024 * 1024)
    } else {
        (value.as_str(), 1024 * 1024)
    };
    number.parse::<u64>().ok()?.checked_mul(multiplier)
}

fn level_rank(level: &str) -> u8 {
    match level {
        "debug" => 0,
        "info" => 1,
        "warn" => 2,
        "error" => 3,
        _ => 2,
    }
}

fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(unix)]
fn create_private_dir(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true).mode(0o700).create(path)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
}

#[cfg(not(unix))]
fn create_private_dir(path: &Path) -> io::Result<()> {
    fs::create_dir_all(path)
}

#[cfg(unix)]
fn set_private_file(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
}

#[cfg(not(unix))]
fn set_private_file(_path: &Path) -> io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_rotation_values_use_binary_units() {
        assert_eq!(parse_size_limit("50MB"), Some(50 * 1024 * 1024));
        assert_eq!(parse_size_limit("1GB"), Some(1024 * 1024 * 1024));
        assert_eq!(parse_size_limit("0MB"), Some(0));
        assert_eq!(parse_size_limit("50mb"), Some(50 * 1024 * 1024));
        assert_eq!(parse_size_limit("80K"), Some(80 * 1024));
        assert_eq!(parse_size_limit("2"), Some(2 * 1024 * 1024));
    }

    #[test]
    fn no_retention_deletes_rotated_log() {
        let directory = tempfile::tempdir().expect("temporary directory should be available");
        let path = directory.path().join("app.log");
        fs::write(&path, "existing log line").expect("log file should write");
        let modified = fs::metadata(&path)
            .expect("log metadata should be available")
            .modified()
            .expect("log modification time should be available")
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        rotate_if_needed(&path, "daily", "0", false, modified + 86_400)
            .expect("daily log rotation should succeed");
        assert!(!path.exists());
        assert!(directory.path().join("old").is_dir());
        assert_eq!(
            fs::read_dir(directory.path().join("old"))
                .expect("directory should be readable")
                .count(),
            0
        );
    }

    #[test]
    fn compressed_rotation_preserves_log_contents() {
        use flate2::read::GzDecoder;
        use std::io::Read;

        let directory = tempfile::tempdir().expect("temporary directory should be available");
        let path = directory.path().join("app.log.42");
        fs::write(&path, "existing log line").expect("rotated log should write");
        compress_file(&path).expect("rotated log should compress");
        assert!(!path.exists());
        let compressed = File::open(directory.path().join("app.log.42.gz"))
            .expect("compressed log should exist");
        let mut decoder = GzDecoder::new(compressed);
        let mut contents = String::new();
        decoder
            .read_to_string(&mut contents)
            .expect("compressed log should decode");
        assert_eq!(contents, "existing log line");
    }

    #[test]
    fn count_retention_keeps_the_newest_rotated_logs() {
        let directory = tempfile::tempdir().expect("temporary directory should be available");
        let old = directory.path().join("old");
        fs::create_dir(&old).expect("old log directory should be created");
        fs::write(old.join("app.log.10"), "old").expect("old log should write");
        fs::write(old.join("app.log.20.gz"), "new").expect("new log should write");
        prune_rotated(&old, "app.log", "1", 30).expect("old logs should prune");
        assert!(!old.join("app.log.10").exists());
        assert!(old.join("app.log.20.gz").exists());
    }
}
