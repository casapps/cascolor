use std::process::{Command, Output};

fn run(arguments: &[&str]) -> Output {
    run_in_locale(arguments, "en")
}

fn run_in_locale(arguments: &[&str], locale: &str) -> Output {
    let directory = tempfile::tempdir().expect("test temp directory should be available");
    run_in_directory(arguments, locale, directory.path())
}

fn run_in_directory(arguments: &[&str], locale: &str, directory: &std::path::Path) -> Output {
    run_with_state_directories(
        arguments,
        locale,
        directory,
        directory.join("config"),
        directory.join("data"),
        directory.join("cache"),
        directory.join("state"),
    )
}

fn run_with_state_directories(
    arguments: &[&str],
    locale: &str,
    directory: &std::path::Path,
    config_home: std::path::PathBuf,
    data_home: std::path::PathBuf,
    cache_home: std::path::PathBuf,
    state_home: std::path::PathBuf,
) -> Output {
    make_accessible_to_app(directory);
    let mut command = Command::new(env!("CARGO_BIN_EXE_cascolor"));
    command
        .args(arguments)
        .env("HOME", directory)
        .env("XDG_CONFIG_HOME", config_home)
        .env("XDG_DATA_HOME", data_home)
        .env("XDG_CACHE_HOME", cache_home)
        .env("XDG_STATE_HOME", state_home)
        .env("XDG_RUNTIME_DIR", directory.join("runtime"))
        .env("LC_ALL", locale)
        .env_remove("CASCOLOR_UI")
        .env_remove("CASCOLOR_COLOR")
        .env_remove("CASCOLOR_THEME")
        .env_remove("CASCOLOR_HEADLESS")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env("APP_UID", "1000")
        .env("APP_GID", "1000")
        .env_remove("NO_COLOR");
    if std::env::var_os("LLVM_PROFILE_FILE").is_some() {
        let profile_directory = std::path::PathBuf::from(
            std::env::var_os("CARGO_TARGET_DIR")
                .expect("coverage runs should set CARGO_TARGET_DIR"),
        )
        .join("tarpaulin/profraws");
        std::fs::create_dir_all(&profile_directory)
            .expect("coverage profile directory should be available");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;

            std::fs::set_permissions(&profile_directory, std::fs::Permissions::from_mode(0o733))
                .expect("coverage profile directory should be writable by the app identity");
        }
        command.env(
            "LLVM_PROFILE_FILE",
            profile_directory.join("cascolor-%m-%p.profraw"),
        );
    }
    command.output().expect("cascolor should start")
}

fn make_accessible_to_app(path: &std::path::Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o777))
            .expect("test directory should be accessible to the app identity");
    }
}

#[cfg(unix)]
fn make_owned_by_app(path: &std::path::Path) {
    std::os::unix::fs::chown(path, Some(1000), Some(1000))
        .expect("test config directory should be owned by the app identity");
}

#[test]
fn version_flag_prints_version_and_succeeds() {
    let output = run(&["--version"]);
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("cascolor"));
    assert!(
        output.stderr.is_empty(),
        "unexpected stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn help_uses_the_selected_locale_for_every_shipped_catalog() {
    let catalogs = [
        ("en", include_str!("../src/common/i18n/locales/en.json")),
        ("es", include_str!("../src/common/i18n/locales/es.json")),
        ("fr", include_str!("../src/common/i18n/locales/fr.json")),
        ("de", include_str!("../src/common/i18n/locales/de.json")),
        ("it", include_str!("../src/common/i18n/locales/it.json")),
        ("ar", include_str!("../src/common/i18n/locales/ar.json")),
    ];
    for (language, source) in catalogs {
        let catalog: serde_json::Value =
            serde_json::from_str(source).expect("locale catalog should be valid JSON");
        let output = run_in_locale(&["--help"], language);
        assert!(output.status.success(), "help failed for {language}");
        let help = String::from_utf8_lossy(&output.stdout);
        for key in [
            "about",
            "print_help",
            "version_help",
            "shell_help",
            "exit_codes",
        ] {
            let expected = catalog["cli"][key]
                .as_str()
                .expect("CLI help message should exist in each catalog");
            assert!(
                help.contains(expected),
                "missing {key} for {language}: {help}"
            );
        }
        assert!(
            output.stderr.is_empty(),
            "help wrote to stderr for {language}"
        );
    }
}

#[test]
fn invalid_arguments_use_the_selected_locale() {
    let output = run_in_locale(&["--not-a-flag"], "es");
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Argumentos no válidos."));
}

#[test]
fn forced_gui_without_display_reports_unavailable() {
    let output = run(&["--ui", "gui"]);
    assert_eq!(output.status.code(), Some(69));
    assert!(output.stdout.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&output.stderr).trim(),
        format!("cascolor: {}", cascolor::i18n::text("cli.gui_unavailable"))
    );
}

#[test]
fn json_conversion_returns_all_supported_formats() {
    let output = run(&["--json", "convert", "red"]);
    assert!(output.status.success());
    let value: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("JSON should parse");
    assert_eq!(value["ok"], true);
    assert_eq!(value["data"]["hex"], "#FF0000");
    assert!(value["data"]["oklch"].is_string());
    assert!(
        output.stderr.is_empty(),
        "unexpected stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn invalid_color_uses_data_error_exit_and_stderr() {
    let output = run(&["convert", "not-a-color"]);
    assert_eq!(output.status.code(), Some(65));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).starts_with("cascolor: invalid color:"));
}

#[test]
fn invalid_flags_use_usage_exit_and_stderr() {
    let output = run(&["--not-a-flag"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Invalid arguments."));
}

#[test]
fn configuration_load_is_logged_with_a_stable_event_id() {
    let directory = tempfile::tempdir().expect("test temp directory should be available");
    let config_directory = directory.path().join("config/casapps/cascolor");
    std::fs::create_dir_all(&config_directory).expect("config directory should be created");
    let version = std::cmp::max(
        cascolor::config::CASCOLOR_SPEC_VERSION,
        cascolor::config::AppResetCutoff,
    );
    std::fs::write(
        config_directory.join("config.toml"),
        format!("spec_version = \"{version}\"\n[logging]\nlevel = 'info'\n"),
    )
    .expect("info log level should be written");
    let output = run_in_directory(&["convert", "red"], "en", directory.path());
    assert!(output.status.success());
    let log_path = directory.path().join("state/casapps/cascolor/logs/app.log");
    let log = std::fs::read_to_string(log_path).expect("application log should be readable");
    assert!(
        log.contains("config.loaded"),
        "configuration load event missing: {log}"
    );
}

#[test]
fn first_run_records_the_current_specification_version() {
    let directory = tempfile::tempdir().expect("test temp directory should be available");
    let output = run_in_directory(&["convert", "red"], "en", directory.path());
    assert!(
        output.status.success(),
        "first run failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let path = directory.path().join("config/casapps/cascolor/config.toml");
    let contents = std::fs::read_to_string(path).expect("first-run config should be readable");
    let expected = std::cmp::max(
        cascolor::config::CASCOLOR_SPEC_VERSION,
        cascolor::config::AppResetCutoff,
    );
    assert!(contents.contains(&format!("spec_version = \"{expected}\"")));
    let log_path = directory.path().join("state/casapps/cascolor/logs/app.log");
    let log = std::fs::read_to_string(log_path).expect("first-run log should be readable");
    assert!(!log.contains("config.reset"));
}

#[test]
fn missing_config_with_existing_data_is_not_a_first_run() {
    let directory = tempfile::tempdir().expect("test temp directory should be available");
    let data_dir = directory.path().join("data/casapps/cascolor");
    std::fs::create_dir_all(&data_dir).expect("application data directory should be created");
    make_accessible_to_app(&data_dir);
    let old_data = data_dir.join("saved-state");
    std::fs::write(&old_data, "old state").expect("old state should be written");

    let output = run_in_directory(&["convert", "red"], "en", directory.path());
    assert!(
        output.status.success(),
        "startup with prior state failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!old_data.exists());
    let config_path = directory.path().join("config/casapps/cascolor/config.toml");
    let config = std::fs::read_to_string(config_path).expect("reset config should be written");
    assert!(config.contains("spec_version = "));
    let log_path = directory.path().join("state/casapps/cascolor/logs/app.log");
    let log = std::fs::read_to_string(log_path).expect("reset warning should be logged");
    assert_eq!(log.matches("config.reset").count(), 1);
}

#[test]
fn help_does_not_acquire_runtime_state_or_reset_old_configuration() {
    let directory = tempfile::tempdir().expect("test temp directory should be available");
    let config_dir = directory.path().join("config/casapps/cascolor");
    std::fs::create_dir_all(&config_dir).expect("config directory should be created");
    make_accessible_to_app(&config_dir);
    let config = config_dir.join("config.toml");
    std::fs::write(&config, "spec_version = \"200001010000\"\n")
        .expect("old config should be written");
    let output = run_in_directory(&["--help"], "en", directory.path());
    assert!(output.status.success());
    assert_eq!(
        std::fs::read_to_string(&config).expect("old config should remain"),
        "spec_version = \"200001010000\"\n"
    );
    assert!(!directory.path().join("runtime").exists());
}

#[test]
fn app_reset_removes_old_state_once_and_keeps_declared_exceptions() {
    let directory = tempfile::tempdir().expect("test temp directory should be available");
    let config_dir = directory.path().join("config/casapps/cascolor");
    std::fs::create_dir_all(&config_dir).expect("config directory should be created");
    make_accessible_to_app(&config_dir);
    #[cfg(unix)]
    make_owned_by_app(&config_dir);
    let path = config_dir.join("config.toml");
    let spec_version = std::cmp::max(
        cascolor::config::CASCOLOR_SPEC_VERSION,
        cascolor::config::AppResetCutoff,
    );
    let project_specification = include_str!("../SPEC.md");
    assert_eq!(
        cascolor::config::AppReset,
        project_specification.contains("app_reset: true")
    );
    let reset_cutoff = project_specification
        .lines()
        .find_map(|line| line.trim().strip_prefix("reset_cutoff:"))
        .expect("SPEC.md should define the reset cutoff")
        .trim();
    assert_eq!(cascolor::config::AppResetCutoff, reset_cutoff);
    assert_eq!(cascolor::config::AppResetFloor, None);
    let ai_version = include_str!("../AI.md")
        .lines()
        .next()
        .and_then(|line| line.rsplit_once(" - ").map(|(_, version)| version))
        .and_then(|version| version.rsplit('.').next())
        .expect("AI.md title should contain a timestamp");
    assert_eq!(cascolor::config::CASCOLOR_SPEC_VERSION, ai_version);
    let previous = "spec_version = \"200001010000\"\n[general]\ntheme = \"light\"\n";
    std::fs::write(&path, previous).expect("outdated config should be written");
    let data_dir = directory.path().join("data/casapps/cascolor");
    std::fs::create_dir_all(&data_dir).expect("application data directory should be created");
    make_accessible_to_app(&data_dir);
    let old_data = data_dir.join("old-data.txt");
    std::fs::write(&old_data, "delete on reset").unwrap();
    let preserved_tor = data_dir.join("tor");
    std::fs::create_dir_all(&preserved_tor).unwrap();
    make_accessible_to_app(&preserved_tor);
    std::fs::write(preserved_tor.join("identity"), "keep tor state").unwrap();
    let backup_dir = data_dir.join("backups");
    std::fs::create_dir_all(&backup_dir).unwrap();
    make_accessible_to_app(&backup_dir);
    std::fs::write(backup_dir.join("old-backup"), "delete backup").unwrap();
    let cache_dir = directory.path().join("cache/casapps/cascolor");
    std::fs::create_dir_all(&cache_dir).unwrap();
    make_accessible_to_app(&cache_dir);
    std::fs::write(cache_dir.join("old-cache"), "delete cache").unwrap();
    let logs_dir = directory.path().join("state/casapps/cascolor/logs");
    std::fs::create_dir_all(&logs_dir).unwrap();
    make_accessible_to_app(&logs_dir);
    #[cfg(unix)]
    make_owned_by_app(&logs_dir);
    std::fs::write(logs_dir.join("app.log"), "old log marker\n").unwrap();
    std::fs::write(logs_dir.join("audit.log"), "keep audit log\n").unwrap();
    let preserved_ssl = config_dir.join("ssl");
    std::fs::create_dir_all(&preserved_ssl).unwrap();
    make_accessible_to_app(&preserved_ssl);
    std::fs::write(preserved_ssl.join("cert.pem"), "keep certificate").unwrap();
    let preserved_i2p = cache_dir.join("i2p");
    std::fs::create_dir_all(&preserved_i2p).unwrap();
    make_accessible_to_app(&preserved_i2p);
    std::fs::write(preserved_i2p.join("private-key"), "keep i2p state").unwrap();
    #[cfg(unix)]
    {
        let external = directory.path().join("external");
        std::fs::write(&external, "outside application state").unwrap();
        std::os::unix::fs::symlink(&external, data_dir.join("external-link")).unwrap();
    }

    let output = run_in_directory(&["convert", "red"], "en", directory.path());
    assert!(
        output.status.success(),
        "reset failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let updated = std::fs::read_to_string(&path).expect("updated config should be readable");
    assert!(updated.contains(&format!("spec_version = \"{spec_version}\"")));
    assert!(updated.contains("theme = \"dark\""));
    assert!(!path.with_extension("toml.bak").exists());
    assert!(!old_data.exists());
    assert!(!backup_dir.join("old-backup").exists());
    assert!(!cache_dir.join("old-cache").exists());
    assert_eq!(
        std::fs::read_to_string(preserved_tor.join("identity")).unwrap(),
        "keep tor state"
    );
    assert_eq!(
        std::fs::read_to_string(preserved_ssl.join("cert.pem")).unwrap(),
        "keep certificate"
    );
    assert_eq!(
        std::fs::read_to_string(preserved_i2p.join("private-key")).unwrap(),
        "keep i2p state"
    );
    let log = std::fs::read_to_string(logs_dir.join("app.log"))
        .expect("new application log should be readable");
    assert!(!log.contains("old log marker"));
    assert_eq!(log.matches("config.reset").count(), 1);
    assert!(log.contains("200001010000"));
    assert!(log.contains(reset_cutoff));
    assert_eq!(
        std::fs::read_to_string(logs_dir.join("audit.log")).unwrap(),
        "keep audit log\n"
    );
    #[cfg(unix)]
    {
        assert!(directory.path().join("external").exists());
        assert!(!data_dir.join("external-link").exists());
    }

    let next_data = data_dir.join("created-after-reset");
    std::fs::write(&next_data, "survive later starts").unwrap();
    let restarted = run_in_directory(&["convert", "blue"], "en", directory.path());
    assert!(restarted.status.success());
    assert!(next_data.exists());
    let log = std::fs::read_to_string(logs_dir.join("app.log")).unwrap();
    assert_eq!(log.matches("config.reset").count(), 1);
}

#[test]
fn app_reset_leaves_configured_state_outside_owned_tree_and_names_it() {
    let directory = tempfile::tempdir().expect("test home directory should be available");
    let external = tempfile::tempdir().expect("external state directory should be available");
    let config_dir = directory.path().join("config/casapps/cascolor");
    std::fs::create_dir_all(&config_dir).expect("config directory should be created");
    make_accessible_to_app(&config_dir);
    #[cfg(unix)]
    make_owned_by_app(&config_dir);
    std::fs::write(
        config_dir.join("config.toml"),
        "spec_version = \"200001010000\"\n",
    )
    .expect("outdated config should be written");
    let external_data = external.path().join("data/casapps/cascolor");
    std::fs::create_dir_all(&external_data).expect("external data directory should be created");
    make_accessible_to_app(external.path());
    make_accessible_to_app(&external_data);
    let external_file = external_data.join("keep-me.txt");
    std::fs::write(&external_file, "outside app-owned tree")
        .expect("external state should be written");

    let output = run_with_state_directories(
        &["convert", "red"],
        "en",
        directory.path(),
        directory.path().join("config"),
        external.path().join("data"),
        directory.path().join("cache"),
        directory.path().join("state"),
    );
    assert!(
        output.status.success(),
        "reset failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(&external_file).unwrap(),
        "outside app-owned tree"
    );
    let log_path = directory.path().join("state/casapps/cascolor/logs/app.log");
    let log = std::fs::read_to_string(log_path).expect("reset warning should be logged");
    assert!(log.contains(&external_data.display().to_string()));
    assert!(log.contains("200001010000"));
    assert!(log.contains(cascolor::config::AppResetCutoff));
}

#[cfg(unix)]
#[test]
fn app_reset_unlinks_app_data_root_symlink_without_touching_target() {
    let directory = tempfile::tempdir().expect("test home directory should be available");
    let external = tempfile::tempdir().expect("external data directory should be available");
    let config_dir = directory.path().join("config/casapps/cascolor");
    std::fs::create_dir_all(&config_dir).expect("config directory should be created");
    make_accessible_to_app(&config_dir);
    make_owned_by_app(&config_dir);
    std::fs::write(
        config_dir.join("config.toml"),
        "spec_version = \"200001010000\"\n",
    )
    .expect("outdated config should be written");

    let data_home = directory.path().join("data");
    let app_data_parent = data_home.join("casapps");
    std::fs::create_dir_all(&app_data_parent).expect("application data parent should be created");
    make_accessible_to_app(&data_home);
    make_accessible_to_app(&app_data_parent);
    let app_data = app_data_parent.join("cascolor");
    let target_data = external.path().join("external-app-data");
    std::fs::create_dir_all(&target_data).expect("external data target should be created");
    make_accessible_to_app(external.path());
    make_accessible_to_app(&target_data);
    let target_file = target_data.join("keep-me.txt");
    std::fs::write(&target_file, "external data stays intact")
        .expect("external data should be written");
    std::os::unix::fs::symlink(&target_data, &app_data)
        .expect("application data root should link to external data");

    let output = run_in_directory(&["convert", "red"], "en", directory.path());
    assert!(
        output.status.success(),
        "reset failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(matches!(
        std::fs::symlink_metadata(&app_data),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound
    ));
    assert_eq!(
        std::fs::read_to_string(&target_file).expect("external target should remain readable"),
        "external data stays intact"
    );
    let log_path = directory.path().join("state/casapps/cascolor/logs/app.log");
    let log = std::fs::read_to_string(log_path).expect("reset warning should be logged");
    assert!(log.contains(&target_data.display().to_string()));
}

#[test]
fn app_reset_preserves_external_config_and_updates_only_its_version_record() {
    let directory = tempfile::tempdir().expect("test home directory should be available");
    let external = tempfile::tempdir().expect("external config directory should be available");
    make_accessible_to_app(external.path());
    let config_dir = external.path().join("casapps/cascolor");
    std::fs::create_dir_all(&config_dir).expect("external config directory should be created");
    make_accessible_to_app(&config_dir);
    #[cfg(unix)]
    make_owned_by_app(&config_dir);
    let config_path = config_dir.join("config.toml");
    std::fs::write(
        &config_path,
        "spec_version = \"200001010000\"\n[general]\ntheme = \"light\"\n",
    )
    .expect("old external config should be written");
    #[cfg(unix)]
    make_owned_by_app(&config_path);
    let data_dir = directory.path().join("data/casapps/cascolor");
    std::fs::create_dir_all(&data_dir).expect("owned data directory should be created");
    make_accessible_to_app(&data_dir);
    let old_data = data_dir.join("old-data");
    std::fs::write(&old_data, "remove during reset").expect("old data should be written");

    let output = run_with_state_directories(
        &["convert", "red"],
        "en",
        directory.path(),
        external.path().to_path_buf(),
        directory.path().join("data"),
        directory.path().join("cache"),
        directory.path().join("state"),
    );
    assert!(
        output.status.success(),
        "reset failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!old_data.exists());
    let config =
        std::fs::read_to_string(&config_path).expect("external config should remain readable");
    assert!(config.contains("theme = \"light\""));
    let expected = std::cmp::max(
        cascolor::config::CASCOLOR_SPEC_VERSION,
        cascolor::config::AppResetCutoff,
    );
    assert!(config.contains(&format!("spec_version = \"{expected}\"")));
}

#[test]
fn completed_reset_marker_does_not_clear_state_created_after_config_write() {
    let directory = tempfile::tempdir().expect("test temp directory should be available");
    let config_dir = directory.path().join("config/casapps/cascolor");
    std::fs::create_dir_all(&config_dir).expect("config directory should be created");
    make_accessible_to_app(&config_dir);
    let required_version = std::cmp::max(
        cascolor::config::CASCOLOR_SPEC_VERSION,
        cascolor::config::AppResetCutoff,
    );
    std::fs::write(
        config_dir.join("config.toml"),
        format!("spec_version = \"{required_version}\"\n"),
    )
    .expect("completed reset config should be written");
    let data_dir = directory.path().join("data/casapps/cascolor");
    std::fs::create_dir_all(&data_dir).expect("data directory should be created");
    make_accessible_to_app(&data_dir);
    let post_reset_data = data_dir.join("created-after-reset");
    std::fs::write(&post_reset_data, "keep this data").expect("post-reset data should be written");
    let marker = directory
        .path()
        .join("runtime/casapps/cascolor/reset-pending");
    std::fs::create_dir_all(marker.parent().unwrap()).expect("runtime directory should be created");
    make_accessible_to_app(marker.parent().unwrap());
    std::fs::write(&marker, "reset pending\n").expect("pending marker should be written");

    let output = run_in_directory(&["convert", "red"], "en", directory.path());
    assert!(
        output.status.success(),
        "startup failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(post_reset_data.exists());
    assert!(!marker.exists());
}

#[test]
fn invalid_config_uses_configuration_exit_and_stderr() {
    let directory = tempfile::tempdir().expect("test temp directory should be available");
    make_accessible_to_app(directory.path());
    let config_dir = directory.path().join("config/casapps/cascolor");
    std::fs::create_dir_all(&config_dir).expect("config directory should be created");
    let version = std::cmp::max(
        cascolor::config::CASCOLOR_SPEC_VERSION,
        cascolor::config::AppResetCutoff,
    );
    std::fs::write(
        config_dir.join("config.toml"),
        format!("spec_version = \"{version}\"\n[ui]\nmode = 'desktop'\n"),
    )
    .expect("invalid config should be written");
    let output = Command::new(env!("CARGO_BIN_EXE_cascolor"))
        .arg("convert")
        .arg("red")
        .env("HOME", directory.path())
        .env("XDG_CONFIG_HOME", directory.path().join("config"))
        .env("XDG_DATA_HOME", directory.path().join("data"))
        .env("XDG_CACHE_HOME", directory.path().join("cache"))
        .env("XDG_STATE_HOME", directory.path().join("state"))
        .env("XDG_RUNTIME_DIR", directory.path().join("runtime"))
        .env("APP_UID", "1000")
        .env("APP_GID", "1000")
        .output()
        .expect("cascolor should start");
    assert_eq!(output.status.code(), Some(78));
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .starts_with("cascolor: Invalid configuration value:")
    );
}

#[test]
fn color_off_emits_no_ansi_sequences() {
    let output = run(&["--color", "off", "convert", "#336699"]);
    assert!(output.status.success());
    assert!(!output.stdout.contains(&0x1b));
}

#[test]
fn shell_completion_uses_the_invoked_command_name() {
    let output = run(&["--shell", "completions", "bash"]);
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("cascolor"));
}

#[test]
fn licenses_flag_prints_the_embedded_license_document() {
    let output = run(&["--licenses"]);
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("# 1. Source Code"));
    assert!(text.contains("# 2. Built Binaries"));
    assert!(text.contains("# 3. Attributions"));
    assert!(text.contains("cascolor"));
}

#[test]
fn licenses_flag_rejects_subcommands() {
    let output = run(&["--licenses", "convert", "red"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("--licenses cannot be used with a subcommand")
    );
}
