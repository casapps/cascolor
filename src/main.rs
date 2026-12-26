use anyhow::{Result, anyhow};
use clap::{CommandFactory, Parser, Subcommand, ValueEnum};
use clap_complete::{Shell, generate};
use std::io;

use cascolor::{
    color::CasColor,
    config::Config,
    runtime::{Capabilities, Env, UiMode, detect_ui_mode},
};

#[derive(Debug, Parser)]
#[command(
    name = "cascolor",
    version = cascolor::version::VERSION,
    about = "Pick, inspect, and convert colors"
)]
struct Args {
    #[arg(long, value_enum)]
    ui: Option<UiModeArg>,
    #[arg(long)]
    plain: bool,
    #[arg(long)]
    json: bool,
    #[arg(long)]
    quiet: bool,
    #[arg(long, value_parser = ["completions", "init"], help = "Print shell completions or shell init command")]
    shell: Option<String>,
    #[arg(value_parser = ["bash", "zsh", "fish", "powershell", "pwsh", "sh", "dash", "ksh"], requires = "shell")]
    shell_name: Option<String>,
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
    Convert { color: String },
}

fn main() {
    if let Err(error) = run() {
        eprintln!("cascolor: {error:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let args = Args::parse();
    if let Some(action) = &args.shell {
        return shell_action(action, args.shell_name.as_deref());
    }
    let config = Config::load();
    if let Some(Command::Convert { color }) = args.command {
        let color = CasColor::parse(&color).map_err(|error| anyhow!(error))?;
        if args.json {
            let formats = color.to_all_formats();
            println!("{}", serde_json::to_string(&formats_json(formats))?);
        } else if !args.quiet {
            println!("{}", color.to_all_formats());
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
        .as_deref()
        .and_then(parse_ui_mode);
    let forced = command_mode.or(configured_mode).or(environment_mode);
    let mode = detect_ui_mode(
        &Env::from_process(),
        &Capabilities::from_process(),
        forced,
        args.plain || args.json || args.quiet,
    );
    match mode {
        UiMode::Gui => cascolor::gui::run(config).map_err(|error| anyhow!(error.to_string())),
        UiMode::Tui => cascolor::tui::run(config).map_err(|error| anyhow!(error)),
        UiMode::Cli => {
            println!("cascolor — use `cascolor convert <color>` or run with --ui gui/--ui tui");
            Ok(())
        }
    }
}

fn parse_ui_mode(value: &str) -> Option<UiMode> {
    match value {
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

fn shell_action(action: &str, requested_shell: Option<&str>) -> Result<()> {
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
            "bash" | "zsh" => format!("source <(cascolor shell completions {shell})"),
            "fish" => "cascolor shell completions fish | source".to_owned(),
            "powershell" | "pwsh" => {
                format!("cascolor shell completions {shell} | Out-String | Invoke-Expression")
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
        "sh" | "dash" | "ksh" => return Err(anyhow!("completions are unavailable for {shell}")),
        _ => return Err(anyhow!("unsupported shell: {shell}")),
    };
    generate(shell, &mut Args::command(), "cascolor", &mut io::stdout());
    Ok(())
}
