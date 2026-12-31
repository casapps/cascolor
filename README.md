# cascolor

[![CI](https://github.com/casapps/cascolor/actions/workflows/ci.yml/badge.svg)](https://github.com/casapps/cascolor/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/casapps/cascolor)](https://github.com/casapps/cascolor/releases)
[![License](https://img.shields.io/badge/license-MIT%20source%20%7C%20GPL--3.0%20binaries-blue.svg)](LICENSE.md)

## About

cascolor is a cross-platform color picker and converter for designers and developers. It provides one native application with GUI, terminal, and command-line experiences. Color history and preferences stay on the local device; the application has no inbound network service or telemetry.

## Features

- Pick a color with the GUI, including from a screen capture, or use the interactive terminal palette.
- Convert and inspect HEX, RGB, HSL, HSV, CMYK, Lab, LCh, Luv, XYZ, Oklab, Oklch, and named CSS colors.
- Copy color values and save recent selections locally.
- Use dark, light, or automatic theme preferences.
- Run on Linux, Windows, macOS, and FreeBSD. Linux and FreeBSD GUI sessions support X11 and Wayland.
- Select GUI, TUI, or CLI explicitly, or let cascolor choose an appropriate mode.

## Installation

Download the matching binary from [the latest GitHub release](https://github.com/casapps/cascolor/releases/latest). The standard artifact includes the CLI and TUI; choose the `-gui-` artifact for the native desktop interface.

| Platform | CLI and TUI | GUI |
|---|---|---|
| Linux x86_64 | [cascolor-linux-amd64](https://github.com/casapps/cascolor/releases/latest/download/cascolor-linux-amd64) | [cascolor-gui-linux-amd64](https://github.com/casapps/cascolor/releases/latest/download/cascolor-gui-linux-amd64) |
| Linux ARM64 | [cascolor-linux-arm64](https://github.com/casapps/cascolor/releases/latest/download/cascolor-linux-arm64) | [cascolor-gui-linux-arm64](https://github.com/casapps/cascolor/releases/latest/download/cascolor-gui-linux-arm64) |
| Windows x86_64 | [cascolor-windows-amd64.exe](https://github.com/casapps/cascolor/releases/latest/download/cascolor-windows-amd64.exe) | [cascolor-gui-windows-amd64.exe](https://github.com/casapps/cascolor/releases/latest/download/cascolor-gui-windows-amd64.exe) |
| Windows ARM64 | [cascolor-windows-arm64.exe](https://github.com/casapps/cascolor/releases/latest/download/cascolor-windows-arm64.exe) | [cascolor-gui-windows-arm64.exe](https://github.com/casapps/cascolor/releases/latest/download/cascolor-gui-windows-arm64.exe) |
| macOS x86_64 | [cascolor-darwin-amd64](https://github.com/casapps/cascolor/releases/latest/download/cascolor-darwin-amd64) | [cascolor-gui-darwin-amd64](https://github.com/casapps/cascolor/releases/latest/download/cascolor-gui-darwin-amd64) |
| macOS ARM64 | [cascolor-darwin-arm64](https://github.com/casapps/cascolor/releases/latest/download/cascolor-darwin-arm64) | [cascolor-gui-darwin-arm64](https://github.com/casapps/cascolor/releases/latest/download/cascolor-gui-darwin-arm64) |
| FreeBSD x86_64 | [cascolor-freebsd-amd64](https://github.com/casapps/cascolor/releases/latest/download/cascolor-freebsd-amd64) | Not available |

Verify downloads with the published `sha256.txt` or `sha512.txt` manifest.

### Linux

```sh
mkdir -p "$HOME/.local/bin"
ARCH="$(uname -m | sed 's/x86_64/amd64/;s/aarch64/arm64/')"
curl -LSsf "https://github.com/casapps/cascolor/releases/latest/download/cascolor-linux-${ARCH}" -o "$HOME/.local/bin/cascolor"
chmod +x "$HOME/.local/bin/cascolor"
```

### macOS

```sh
mkdir -p "$HOME/.local/bin"
ARCH="$(uname -m | sed 's/x86_64/amd64/;s/arm64/arm64/')"
curl -LSsf "https://github.com/casapps/cascolor/releases/latest/download/cascolor-darwin-${ARCH}" -o "$HOME/.local/bin/cascolor"
chmod +x "$HOME/.local/bin/cascolor"
xattr -d com.apple.quarantine "$HOME/.local/bin/cascolor" 2>/dev/null || true
```

### Windows

Download the matching `.exe` from the table above, then place it in a directory on your user `PATH`.

### FreeBSD

```sh
mkdir -p "$HOME/.local/bin"
curl -LSsf "https://github.com/casapps/cascolor/releases/latest/download/cascolor-freebsd-amd64" -o "$HOME/.local/bin/cascolor"
chmod +x "$HOME/.local/bin/cascolor"
```

The binary distribution is GPL-3.0-or-later; source files are MIT licensed. See [LICENSE.md](LICENSE.md).

## Docker

Docker is required for development toolchains. You can also build the production image locally with `make docker` for the CLI/TUI, and use the development Compose services for X11 or Wayland GUI sessions. See [docker/README.md](docker/README.md) for socket forwarding and scoped X11 access.

## Usage

```text
cascolor
cascolor --ui gui
cascolor --ui tui
cascolor --ui cli
cascolor convert '#FF5733'
cascolor --json convert '#FF5733'
cascolor --shell completions bash
cascolor --shell init
cascolor --licenses
cascolor --help
cascolor --version
```

The `convert` command accepts HEX, RGB, HSL, HSV, CMYK, and supported CSS color names and functions. It reports HEX, RGB, HSL, HSV, CMYK, Lab, LCh, Luv, XYZ, Oklab, Oklch, and CSS name values. `--json` emits machine-readable format values. `--plain` requests plain output and `--quiet` suppresses the successful conversion text. `--shell completions [SHELL]` prints a shell completion script; `--shell init [SHELL]` prints an eval-ready initialization command. Supported shells are bash, zsh, fish, PowerShell, and pwsh. POSIX shells without completion support return a usage error for completion generation and a safe no-op for initialization.

The GUI's About window and the TUI's `L` key open the embedded open-source license text. `--licenses` (also `--credits`) prints it in the CLI.

### GUI, TUI, and CLI modes

On a local interactive desktop, the GUI-enabled artifact prefers the GUI when a display session is available. The standard CLI/TUI artifact uses a capable interactive terminal and reports `gui_unavailable` when GUI mode is forced. Both artifacts use the CLI for automation, redirected output, and plain or machine-readable requests. SSH and Mosh sessions do not auto-open a GUI. Use `--ui` to choose a mode explicitly.

The GUI supports X11 and Wayland on Linux and FreeBSD. Wayland is preferred when both display variables are present; X11 remains available as a fallback. The `docker/` documentation describes scoped X11 authorization and Wayland socket forwarding for development runs.

### Languages and formatting

cascolor ships English, Spanish, French, German, Italian, and Arabic catalogs. It selects the first supported language from `LC_ALL`, `LC_MESSAGES`, and `LANG`, then falls back to English. Command help and usage errors use the selected language. Dates use the system time zone. Machine-readable timestamps and color values keep stable machine formats.

## Configuration

Preferences and recent colors are stored in `config.toml` under the platform's per-user configuration directory, in the `casapps/cascolor` subdirectory. A fresh install works without a configuration file.

Example:

```toml
color_history = []
template_version = "0.0.202612301451"

[general]
theme = "dark"
history_size = 20

[ui]
mode = "auto"
default_color_format = "hex"

[terminal]
color = true
emoji = true

[logging]
level = "warn"
rotate = "weekly,50MB"
retention = "0"
compress = true

[logging.app_log]
file = "app.log"

[logging.error_log]
file = "error.log"
```

`template_version` records the AI.md specification version. A missing or older value than the reset cutoff causes the config to be backed up as `config.toml.bak` and recreated with defaults; config migrations are not performed. Unknown config keys are removed on load after a backup, with comments preserved. `general.theme` accepts `dark`, `light`, or `auto`. `ui.mode` accepts `auto`, `gui`, `tui`, or `cli`. Selection precedence is command-line `--ui`, `CASCOLOR_UI`, the config value, then automatic detection. Log files are stored in the platform's per-user log directory; rotated files are placed under `old/`, and rotation supports time and size limits with count or age retention. Color input is validated before conversion or storage. The app does not transmit color history or collect telemetry.

## Development

Docker is required for Rust toolchains and project binaries. Do not run Cargo or a built cascolor binary directly on the host. The Makefile invokes `casjaysdev/rust:latest` and stores caches and output under `${TMPDIR:-$HOME/.local/tmp}/casapps/cascolor/`.

```sh
make build
make docker
```

See [docker/README.md](docker/README.md) for the container setup and X11/Wayland forwarding. The production image is a local convenience image; publication is handled by CI.

### Testing

Run the project quality gate inside Docker:

```sh
make test
```

This checks Rust formatting, Clippy, the workspace test suite, and generated API documentation. Release and CI checks also audit dependencies and licenses, verify attribution drift, check target linkage, and build the supported artifacts. GUI rendering and input can be smoke-tested without a desktop by using Xvfb for X11 and headless Sway with pixman for Wayland. Docker forwarding instructions for interactive X11 and Wayland sessions are in [docker/README.md](docker/README.md).

## License

Source code is MIT licensed. Built binaries and images are GPL-3.0-or-later. Third-party dependency attributions are listed in [LICENSE.md](LICENSE.md).
