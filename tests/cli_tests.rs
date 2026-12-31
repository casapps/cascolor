use std::process::{Command, Output};

fn run(arguments: &[&str]) -> Output {
    run_in_locale(arguments, "en")
}

fn run_in_locale(arguments: &[&str], locale: &str) -> Output {
    let directory = tempfile::tempdir().expect("test temp directory should be available");
    run_in_directory(arguments, locale, directory.path())
}

fn run_in_directory(arguments: &[&str], locale: &str, directory: &std::path::Path) -> Output {
    make_accessible_to_app(directory);
    let mut command = Command::new(env!("CARGO_BIN_EXE_cascolor"));
    command
        .args(arguments)
        .env("HOME", directory)
        .env("XDG_CONFIG_HOME", directory.join("config"))
        .env("XDG_DATA_HOME", directory.join("data"))
        .env("LC_ALL", locale)
        .env_remove("CASCOLOR_UI")
        .env_remove("CASCOLOR_COLOR")
        .env_remove("CASCOLOR_THEME")
        .env_remove("CASCOLOR_HEADLESS")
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

#[cfg(not(feature = "gui"))]
#[test]
fn gui_mode_reports_unavailable_without_gui_feature() {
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
    let version = include_str!("../AI.md")
        .lines()
        .next()
        .and_then(|line| line.rsplit_once(" - ").map(|(_, version)| version))
        .expect("specification title should contain its template version");
    std::fs::write(
        config_directory.join("config.toml"),
        format!("template_version = \"{version}\"\n[logging]\nlevel = 'info'\n"),
    )
    .expect("info log level should be written");
    let output = run_in_directory(&["convert", "red"], "en", directory.path());
    assert!(output.status.success());
    let log_path = directory.path().join("data/casapps/cascolor/logs/app.log");
    let log = std::fs::read_to_string(log_path).expect("application log should be readable");
    assert!(
        log.contains("config.loaded"),
        "configuration load event missing: {log}"
    );
}

#[test]
fn outdated_config_is_backed_up_reset_and_logged_with_both_versions() {
    let directory = tempfile::tempdir().expect("test temp directory should be available");
    let config_dir = directory.path().join("config/casapps/cascolor");
    std::fs::create_dir_all(&config_dir).expect("config directory should be created");
    make_accessible_to_app(&config_dir);
    #[cfg(unix)]
    make_owned_by_app(&config_dir);
    let path = config_dir.join("config.toml");
    let specification = include_str!("../AI.md");
    let template_version = specification
        .lines()
        .next()
        .and_then(|line| line.rsplit_once(" - ").map(|(_, version)| version))
        .expect("specification title should contain its template version");
    let reset_cutoff = specification
        .split_once("reset cutoff `")
        .and_then(|(_, tail)| tail.split_once('`').map(|(version, _)| version))
        .expect("specification should contain its reset cutoff");
    let previous = "template_version = \"0.0.200001010000\"\n[general]\ntheme = \"light\"\n";
    std::fs::write(&path, previous).expect("outdated config should be written");

    let output = run_in_directory(&["convert", "red"], "en", directory.path());
    assert!(
        output.status.success(),
        "reset failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(path.with_extension("toml.bak")).unwrap(),
        previous
    );
    let reset = std::fs::read_to_string(path).expect("reset config should be readable");
    assert!(reset.contains(&format!("template_version = \"{template_version}\"")));
    assert!(reset.contains("theme = \"dark\""));
    let log = std::fs::read_to_string(
        directory
            .path()
            .join("data/casapps/cascolor/logs/error.log"),
    )
    .expect("reset warning should be logged");
    assert!(log.contains("config.template_reset"));
    assert!(log.contains("0.0.200001010000"));
    assert!(log.contains(reset_cutoff));
}

#[test]
fn invalid_config_uses_configuration_exit_and_stderr() {
    let directory = tempfile::tempdir().expect("test temp directory should be available");
    make_accessible_to_app(directory.path());
    let config_dir = directory.path().join("config/casapps/cascolor");
    std::fs::create_dir_all(&config_dir).expect("config directory should be created");
    let version = include_str!("../AI.md")
        .lines()
        .next()
        .and_then(|line| line.rsplit_once(" - ").map(|(_, version)| version))
        .expect("specification title should contain its template version");
    std::fs::write(
        config_dir.join("config.toml"),
        format!("template_version = \"{version}\"\n[ui]\nmode = 'desktop'\n"),
    )
    .expect("invalid config should be written");
    let output = Command::new(env!("CARGO_BIN_EXE_cascolor"))
        .arg("convert")
        .arg("red")
        .env("HOME", directory.path())
        .env("XDG_CONFIG_HOME", directory.path().join("config"))
        .env("XDG_DATA_HOME", directory.path().join("data"))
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
