use anyhow::{Result, anyhow};
use clap::{ArgAction, CommandFactory, FromArgMatches, Parser, Subcommand, ValueEnum};
use clap_complete::{Shell, generate};
use std::cell::Cell;
use std::io::{self, IsTerminal, Write};
use std::process::ExitCode;

use cascolor::{
    color::CasColor,
    config::Config,
    runtime::{Capabilities, Env, UiMode, detect_ui_mode},
};

#[derive(Debug, Parser)]
#[command(
    name = "cascolor",
    version = cascolor::version::VERSION,
    about = "Pick, inspect, and convert colors",
    after_help = "Exit codes: 0 success; 1 runtime error; 2 invalid arguments; 65 invalid input; 66 missing input/resource; 69 unavailable capability; 74 I/O error; 75 temporary failure; 77 permission denied; 78 invalid configuration.",
    disable_help_flag = true,
    disable_version_flag = true
)]
struct Args {
    #[arg(short, long, global = true, action = ArgAction::SetTrue)]
    help: bool,
    #[arg(short, long, global = true, action = ArgAction::SetTrue)]
    version: bool,
    #[arg(long, value_enum, global = true)]
    ui: Option<UiModeArg>,
    #[arg(long, value_parser = parse_color_mode, global = true)]
    color: Option<String>,
    #[arg(long, value_parser = ["table", "json", "plain"], conflicts_with_all = ["json", "plain"], global = true)]
    format: Option<String>,
    #[arg(long, global = true)]
    debug: bool,
    #[arg(long, conflicts_with = "json", global = true)]
    plain: bool,
    #[arg(long, conflicts_with = "plain", global = true)]
    json: bool,
    #[arg(long, global = true)]
    quiet: bool,
    #[arg(long, value_parser = ["completions", "init"], help = "Print shell completions or shell init command")]
    shell: Option<String>,
    #[arg(value_parser = ["bash", "zsh", "fish", "powershell", "pwsh", "sh", "dash", "ksh"], requires = "shell")]
    shell_name: Option<String>,
    #[arg(long, visible_alias = "credits", global = true)]
    licenses: bool,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum UiModeArg {
    Gui,
    Tui,
    Cli,
}

#[derive(Debug, Subcommand)]
enum Command {
    Convert {
        #[arg(value_name = "COLOR")]
        input: String,
    },
}

fn main() -> ExitCode {
    let debug = std::env::args_os().any(|argument| argument == "--debug")
        || std::env::var("CASCOLOR_DEBUG")
            .ok()
            .and_then(|value| cascolor::runtime::parse_bool(&value))
            .unwrap_or(false);
    std::panic::set_hook(Box::new(move |info| {
        if debug {
            eprintln!(
                "cascolor: {info}\n\n{}",
                std::backtrace::Backtrace::force_capture()
            );
        } else {
            eprintln!("cascolor: unexpected internal error: {info}");
        }
    }));
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let event_id = if error.code == 77 {
                "security.permission_denied"
            } else if error.code == 78 {
                "config.load_failed"
            } else {
                "app.failed"
            };
            cascolor::logging::record(event_id, "error", &error.message);
            eprintln!("cascolor: {}", error.message);
            ExitCode::from(error.code)
        }
    }
}

struct RunError {
    message: String,
    code: u8,
}

impl RunError {
    fn general(error: impl std::fmt::Display) -> Self {
        Self {
            message: error.to_string(),
            code: 1,
        }
    }
}

impl From<anyhow::Error> for RunError {
    fn from(error: anyhow::Error) -> Self {
        let code = if error.is::<io::Error>() { 74 } else { 1 };
        Self {
            message: format!("{error:#}"),
            code,
        }
    }
}

impl From<cascolor::config::ConfigError> for RunError {
    fn from(error: cascolor::config::ConfigError) -> Self {
        let code = match &error {
            cascolor::config::ConfigError::IoError(_) => 74,
            cascolor::config::ConfigError::InvalidPath => 66,
            cascolor::config::ConfigError::InvalidValue(_)
            | cascolor::config::ConfigError::ParseError(_)
            | cascolor::config::ConfigError::EditableParseError(_)
            | cascolor::config::ConfigError::SerializeError(_) => 78,
        };
        Self {
            message: error.to_string(),
            code,
        }
    }
}

impl From<cascolor::tui::TuiError> for RunError {
    fn from(error: cascolor::tui::TuiError) -> Self {
        let code = match &error {
            cascolor::tui::TuiError::IoError(_) => 74,
            cascolor::tui::TuiError::TerminalError(_) => 69,
            cascolor::tui::TuiError::AppError(_) => 1,
        };
        Self {
            message: error.to_string(),
            code,
        }
    }
}

fn run() -> std::result::Result<(), RunError> {
    let binary_name = std::env::args_os()
        .next()
        .and_then(|path| {
            std::path::PathBuf::from(path)
                .file_name()
                .map(|name| name.to_owned())
        })
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "cascolor".to_owned());
    let command = Args::command()
        .name(binary_name.clone())
        .bin_name(binary_name.clone())
        .about(cascolor::i18n::text("cli.about"))
        .after_help(cascolor::i18n::text("cli.exit_codes"))
        .mut_arg("help", |argument| {
            argument.help(cascolor::i18n::text("cli.print_help"))
        })
        .mut_arg("version", |argument| {
            argument.help(cascolor::i18n::text("cli.version_help"))
        })
        .mut_arg("shell", |argument| {
            argument.help(cascolor::i18n::text("cli.shell_help"))
        });
    let matches = match command.clone().try_get_matches_from(std::env::args_os()) {
        Ok(matches) => matches,
        Err(_) => {
            return Err(RunError {
                message: cascolor::i18n::text("cli.invalid_arguments").to_owned(),
                code: 2,
            });
        }
    };
    let args = Args::from_arg_matches(&matches).map_err(|error| RunError {
        message: format!("{}: {error}", cascolor::i18n::text("cli.invalid_arguments")),
        code: 2,
    })?;
    if args.help {
        let mut command = command;
        command.print_help().map_err(|error| RunError {
            message: error.to_string(),
            code: 74,
        })?;
        println!();
        return Ok(());
    }
    if args.licenses && args.command.is_some() {
        return Err(RunError {
            message: cascolor::i18n::text("cli.licenses_command").to_owned(),
            code: 2,
        });
    }
    if args.version {
        cascolor::version::print_version(&binary_name);
        return Ok(());
    }
    if args.debug {
        eprintln!("debug: command-line arguments parsed");
    }
    if let Some(action) = &args.shell {
        return shell_action(action, args.shell_name.as_deref(), &binary_name).map_err(|error| {
            RunError {
                message: error.to_string(),
                code: 2,
            }
        });
    }
    if args.licenses {
        println!(
            "cascolor {} | {} | {}",
            cascolor::i18n::render("common.version", &[("value", cascolor::version::VERSION)]),
            cascolor::i18n::render("common.commit", &[("value", cascolor::version::COMMIT_ID)]),
            cascolor::i18n::render(
                "common.built",
                &[("value", &cascolor::version::build_date())]
            )
        );
        print!("{}", include_str!("../LICENSE.md"));
        return Ok(());
    }

    cascolor::lifecycle::drop_container_privileges().map_err(|error| RunError {
        message: error.to_string(),
        code: 77,
    })?;
    let _instance_lock =
        cascolor::lifecycle::acquire_instance_lock().map_err(|error| RunError {
            message: error.to_string(),
            code: 75,
        })?;
    cascolor::lifecycle::install_signal_handler().map_err(|error| RunError {
        message: error.to_string(),
        code: 69,
    })?;

    let logger_ready = Cell::new(false);
    let (_reset_notice, mut config) = cascolor::lifecycle::run_startup_steps(
        Config::reset_before_startup,
        || match cascolor::logging::initialize(&Config::default()) {
            Ok(()) => logger_ready.set(true),
            Err(error) => eprintln!(
                "cascolor: {}",
                cascolor::i18n::render("cli.warning_log", &[("error", &error.to_string())])
            ),
        },
        |notice| {
            if let Some(notice) = notice {
                let message = if notice.reset_performed {
                    format!(
                        "application state reset; spec_version={}; reset_cutoff={}; skipped_paths={}",
                        notice.recorded_version,
                        notice.reset_cutoff,
                        notice
                            .skipped_paths
                            .iter()
                            .map(|path| path.display().to_string())
                            .collect::<Vec<_>>()
                            .join(",")
                    )
                } else {
                    format!(
                        "install is older than the reset cutoff and app_reset is not set; spec_version={}; reset_cutoff={}; skipped_paths={}",
                        notice.recorded_version,
                        notice.reset_cutoff,
                        notice
                            .skipped_paths
                            .iter()
                            .map(|path| path.display().to_string())
                            .collect::<Vec<_>>()
                            .join(",")
                    )
                };
                if logger_ready.get() {
                    cascolor::logging::record("config.reset", "warn", &message);
                } else {
                    eprintln!("cascolor: WARN config.reset: {message}");
                }
            }
        },
        Config::load,
    )
    .map_err(RunError::from)?;
    let recorded_spec_version = config.spec_version.clone();
    cascolor::migrations::run(recorded_spec_version.as_deref(), |version| {
        config.spec_version = Some(version.to_owned());
        config
            .save()
            .map_err(|error| io::Error::other(error.to_string()))
    })
    .map_err(RunError::general)?;
    cascolor::logging::reconfigure(&config);
    cascolor::logging::record("config.loaded", "info", "configuration loaded");
    cascolor::logging::record("app.started", "info", "application started");
    if let Some(theme) = std::env::var("CASCOLOR_THEME")
        .ok()
        .filter(|value| !value.trim().is_empty())
    {
        config.general.theme = match theme.trim().to_ascii_lowercase().as_str() {
            "dark" => cascolor::config::ThemeMode::Dark,
            "light" => cascolor::config::ThemeMode::Light,
            "auto" => cascolor::config::ThemeMode::Auto,
            _ => {
                return Err(RunError {
                    message: cascolor::i18n::render(
                        "cli.invalid_theme",
                        &[("value", &format!("{theme:?}"))],
                    ),
                    code: 65,
                });
            }
        };
    }
    let environment_color = std::env::var("CASCOLOR_COLOR")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .map(|value| parse_color_mode(&value))
        .transpose()
        .map_err(|message| RunError { message, code: 65 })?;
    let color_setting = args
        .color
        .as_deref()
        .or(environment_color.as_deref())
        .unwrap_or("auto");
    if let Some(Command::Convert { input }) = args.command {
        let color = CasColor::parse(&input).map_err(|error| RunError {
            message: cascolor::i18n::render("cli.invalid_color", &[("error", &error.to_string())]),
            code: 65,
        })?;
        let output_format = args.format.as_deref().unwrap_or("table");
        if args.json || output_format == "json" {
            let formats = color.to_all_formats();
            let value = serde_json::json!({"ok": true, "data": formats_json(formats)});
            let serialized = serde_json::to_string_pretty(&value).map_err(RunError::general)?;
            println!("{serialized}");
        } else if !args.quiet {
            let plain = args.plain
                || output_format == "plain"
                || !color_enabled(
                    color_setting,
                    config.terminal.color,
                    config.terminal.color_set,
                );
            print_formats(&color, plain);
        }
        return Ok(());
    }

    let command_mode = args.ui.map(|mode| match mode {
        UiModeArg::Gui => UiMode::Gui,
        UiModeArg::Tui => UiMode::Tui,
        UiModeArg::Cli => UiMode::Cli,
    });
    let configured_mode = config.ui.mode.as_deref().and_then(parse_ui_mode);
    let environment_mode = std::env::var("CASCOLOR_UI")
        .ok()
        .map(|value| {
            if value.trim().eq_ignore_ascii_case("auto") {
                Ok(None)
            } else {
                parse_ui_mode(&value).map(Some).ok_or_else(|| RunError {
                    message: cascolor::i18n::render(
                        "cli.invalid_ui",
                        &[("value", &format!("{value:?}"))],
                    ),
                    code: 65,
                })
            }
        })
        .transpose()?
        .flatten();
    let mut forced = command_mode.or(environment_mode).or(configured_mode);
    if forced == Some(UiMode::Tui)
        && !color_enabled(
            color_setting,
            config.terminal.color,
            config.terminal.color_set,
        )
    {
        forced = Some(UiMode::Cli);
    }
    let mode = detect_ui_mode(
        &Env::from_process(),
        &Capabilities::from_process(),
        forced,
        args.plain
            || args.json
            || args.quiet
            || args.format.is_some()
            || !color_enabled(
                color_setting,
                config.terminal.color,
                config.terminal.color_set,
            ),
    );
    match mode {
        UiMode::Gui => {
            #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
            {
                cascolor::gui::run(config).map_err(|error| {
                    let unavailable = error.to_string() == "gui_unavailable";
                    let code = if unavailable {
                        69
                    } else if error.downcast_ref::<io::Error>().is_some() {
                        74
                    } else {
                        1
                    };
                    RunError {
                        message: if unavailable {
                            cascolor::i18n::text("cli.gui_unavailable").to_owned()
                        } else {
                            error.to_string()
                        },
                        code,
                    }
                })
            }
            #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
            {
                let _ = config;
                Err(RunError {
                    message: cascolor::i18n::text("cli.gui_unavailable").to_owned(),
                    code: 69,
                })
            }
        }
        UiMode::Tui => cascolor::tui::run(config).map_err(RunError::from),
        UiMode::Cli => {
            println!("{}", cascolor::i18n::text("cli.no_command"));
            Ok(())
        }
    }?;
    if cascolor::lifecycle::shutdown_requested() {
        cascolor::logging::record("app.stopped", "info", "application stopped after signal");
        return Err(RunError::general(cascolor::i18n::text("cli.interrupted")));
    }
    cascolor::logging::record("app.stopped", "info", "application stopped");
    Ok(())
}

fn parse_ui_mode(value: &str) -> Option<UiMode> {
    match value.trim().to_ascii_lowercase().as_str() {
        "gui" => Some(UiMode::Gui),
        "tui" => Some(UiMode::Tui),
        "cli" => Some(UiMode::Cli),
        _ => None,
    }
}

fn formats_json(formats: cascolor::color::ColorFormats) -> serde_json::Value {
    serde_json::json!({
        "hex": formats.hex,
        "rgb": formats.rgb,
        "hsl": formats.hsl,
        "hsv": formats.hsv,
        "cmyk": formats.cmyk,
        "lab": formats.lab,
        "lch": formats.lch,
        "luv": formats.luv,
        "xyz": formats.xyz,
        "oklab": formats.oklab,
        "oklch": formats.oklch,
        "css_name": formats.css_name,
    })
}

fn color_enabled(requested: &str, configured: bool, configured_set: bool) -> bool {
    if std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty()) {
        return false;
    }
    if requested == "off" {
        return false;
    }
    if std::env::var("TERM").is_ok_and(|term| term == "dumb") {
        return requested == "on";
    }
    if requested == "on" {
        return true;
    }
    if configured_set {
        return configured;
    }
    io::stdout().is_terminal()
}

fn parse_color_mode(value: &str) -> Result<String, String> {
    let normalized = value.trim().to_ascii_lowercase();
    if normalized == "auto" {
        Ok(normalized)
    } else {
        cascolor::runtime::parse_bool(&normalized)
            .map(|enabled| if enabled { "on" } else { "off" }.to_owned())
            .ok_or_else(|| "expected `auto` or a recognized truthy/falsey value".to_owned())
    }
}

fn print_formats(color: &CasColor, plain: bool) {
    let formats = color.to_all_formats();
    let rows = [
        ("HEX", formats.hex),
        ("RGB", formats.rgb),
        ("HSL", formats.hsl),
        ("HSV", formats.hsv),
        ("CMYK", formats.cmyk),
        ("Lab", formats.lab),
        ("LCh", formats.lch),
        ("Luv", formats.luv),
        ("XYZ", formats.xyz),
        ("Oklab", formats.oklab),
        ("Oklch", formats.oklch),
        ("CSS name", formats.css_name),
    ];
    for (name, value) in rows {
        if plain {
            println!("{name:8}{value}");
        } else {
            println!("\u{1b}[1;35m{name:8}\u{1b}[0m{value}");
        }
    }
}

fn shell_action(action: &str, requested_shell: Option<&str>, binary_name: &str) -> Result<()> {
    let shell = requested_shell
        .map(str::to_owned)
        .or_else(|| {
            std::env::var("SHELL")
                .ok()
                .and_then(|path| path.rsplit('/').next().map(str::to_owned))
        })
        .unwrap_or_else(|| "bash".to_owned());
    if action == "init" {
        let line = match shell.as_str() {
            "bash" | "zsh" => format!(
                "source <({} --shell completions {shell})",
                shell_quote(binary_name)
            ),
            "fish" => format!(
                "{} --shell completions fish | source",
                shell_quote(binary_name)
            ),
            "powershell" | "pwsh" => {
                format!(
                    "{} --shell completions {shell} | Out-String | Invoke-Expression",
                    powershell_quote(binary_name)
                )
            }
            "sh" | "dash" | "ksh" => {
                "# cascolor completions are unavailable for this shell".to_owned()
            }
            _ => return Err(anyhow!("unsupported shell: {shell}")),
        };
        println!("{line}");
        return Ok(());
    }
    if action != "completions" {
        return Err(anyhow!("expected `completions` or `init`"));
    }
    let shell = match shell.as_str() {
        "bash" => Shell::Bash,
        "zsh" => Shell::Zsh,
        "fish" => Shell::Fish,
        "powershell" | "pwsh" => Shell::PowerShell,
        "sh" | "dash" | "ksh" => {
            return Err(anyhow!("completions are unavailable for {shell}"));
        }
        _ => return Err(anyhow!("unsupported shell: {shell}")),
    };
    generate(shell, &mut Args::command(), binary_name, &mut io::stdout());
    io::stdout().flush()?;
    Ok(())
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

fn powershell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

#[cfg(test)]
mod tests {
    use super::{Args, parse_color_mode};
    use clap::Parser;

    #[test]
    fn universal_cli_options_parse_in_any_order() {
        let args = Args::try_parse_from(["cascolor", "convert", "red", "--json", "--color", "yes"])
            .expect("valid options should parse");
        assert!(args.json);
        assert_eq!(args.color.as_deref(), Some("on"));
    }

    #[test]
    fn output_format_shortcuts_parse_after_the_command() {
        let args = Args::try_parse_from(["cascolor", "convert", "red", "--format", "json"])
            .expect("format option should parse after the command");
        assert_eq!(args.format.as_deref(), Some("json"));
    }

    #[test]
    fn color_flag_accepts_all_boolean_words_and_rejects_unknown_values() {
        assert_eq!(parse_color_mode("  YES ").as_deref(), Ok("on"));
        assert_eq!(parse_color_mode("never").as_deref(), Ok("off"));
        assert_eq!(parse_color_mode("auto").as_deref(), Ok("auto"));
        assert!(parse_color_mode("maybe").is_err());
    }

    #[test]
    fn version_flag_is_available_alongside_global_options() {
        let args = Args::try_parse_from(["cascolor", "--version"]).expect("version parses");
        assert!(args.version);
    }
}
