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
- Run on Linux, Windows, macOS, and FreeBSD. Linux GUI sessions support X11 and Wayland.
- Select GUI, TUI, or CLI explicitly, or let cascolor choose an appropriate mode.

## Installation

Download the matching binary from [the latest GitHub release](https://github.com/casapps/cascolor/releases/latest). Each platform has one artifact containing its supported GUI, TUI, and CLI modes.

| Platform | Artifact |
|---|---|
| Linux x86_64 | [cascolor-linux-amd64](https://github.com/casapps/cascolor/releases/latest/download/cascolor-linux-amd64) |
| Linux ARM64 | [cascolor-linux-arm64](https://github.com/casapps/cascolor/releases/latest/download/cascolor-linux-arm64) |
| Windows x86_64 | [cascolor-windows-amd64.exe](https://github.com/casapps/cascolor/releases/latest/download/cascolor-windows-amd64.exe) |
| Windows ARM64 | [cascolor-windows-arm64.exe](https://github.com/casapps/cascolor/releases/latest/download/cascolor-windows-arm64.exe) |
| macOS x86_64 | [cascolor-darwin-amd64](https://github.com/casapps/cascolor/releases/latest/download/cascolor-darwin-amd64) |
| macOS ARM64 | [cascolor-darwin-arm64](https://github.com/casapps/cascolor/releases/latest/download/cascolor-darwin-arm64) |
| FreeBSD x86_64 | [cascolor-freebsd-amd64](https://github.com/casapps/cascolor/releases/latest/download/cascolor-freebsd-amd64) |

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

Docker is required for development toolchains. You can build the production image locally with `make docker`; the same binary provides GUI, TUI, and CLI modes supported by that platform. Use the development Compose services for X11 or Wayland GUI sessions. See [docker/README.md](docker/README.md) for socket forwarding and scoped X11 access.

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

On a local interactive desktop, the platform artifact prefers the GUI when a supported display session is available. The same artifact uses a capable interactive terminal for TUI mode and handles automation, redirected output, and plain or machine-readable requests through the CLI. SSH and Mosh sessions do not auto-open a GUI. Use `--ui` to choose a mode explicitly.

The Linux GUI supports X11 and Wayland. Wayland is preferred when both display variables are present; X11 remains available as a fallback. FreeBSD currently provides TUI and CLI modes. The `docker/` documentation describes scoped X11 authorization and Wayland socket forwarding for development runs.

### Languages and formatting

cascolor ships English, Spanish, French, German, Italian, and Arabic catalogs. It selects the first supported language from `LC_ALL`, `LC_MESSAGES`, and `LANG`, then falls back to English. Command help and usage errors use the selected language. Dates use the system time zone. Machine-readable timestamps and color values keep stable machine formats.

## Configuration

Preferences and recent colors are stored in `config.toml` under the platform's per-user configuration directory, in the `casapps/cascolor` subdirectory. A fresh install works without a configuration file.

Example:

```toml
color_history = []
spec_version = "202612311725"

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

`spec_version` records the effective specification timestamp. A first run records the current AI specification version, raised to a reset cutoff that has taken effect or a configured reset floor. Existing installations receive a new record only when reset. This release does not migrate settings: configure preferences again after updating. An existing installation recorded before `202612311725` is reset once at startup. A missing config file by itself does not make an installation a first run; the app also checks whether its data directory contains previously stored files. `--help`, `--version`, license output, and shell actions do not start reset processing.

The reset runs without confirmation or a backup. It deletes the app-owned configuration, data (including color history and backups), cache, and logs. It keeps existing `ssl/`, `tor/`, and `i2p/` directories and a regular `audit.log`; symbolic links are removed without following them. Configured data paths outside the app-owned directory tree are left untouched and named in one warning. If the config file itself is outside the tree, it remains in place with its contents preserved except for the updated `spec_version` record. The previous updater binary beside the installed one stays in place. The warning records the old version, reset cutoff, and skipped paths. A startup lock prevents two instances from changing state at the same time. Later startups do not repeat a completed reset.

`general.theme` accepts `dark`, `light`, or `auto`. `ui.mode` accepts `auto`, `gui`, `tui`, or `cli`. Selection precedence is command-line `--ui`, `CASCOLOR_UI`, the config value, then automatic detection. Log files are stored in the platform's per-user log directory; rotated files are placed under `old/`, and rotation supports time and size limits with count or age retention. Color input is validated before conversion or storage. The app does not transmit color history or collect telemetry.

### Environment variables

| Variable | Values and effect |
|---|---|
| `CASCOLOR_UI` | `auto`, `gui`, `tui`, or `cli`; `auto` selects automatically, while other values override `ui.mode` unless `--ui` is supplied. |
| `CASCOLOR_THEME` | `dark`, `light`, or `auto`; overrides `general.theme`. |
| `CASCOLOR_COLOR` | `auto` or a recognized true/false value (for example, `yes`/`on`/`true`/`1` or `no`/`off`/`false`/`0`); sets automatic, enabled, or plain color output. |
| `CASCOLOR_HEADLESS` | A recognized true value disables automatic GUI selection. |
| `CASCOLOR_DEBUG` | A recognized true value enables panic backtraces; `--debug` also enables them. |
| `APP_UID`, `APP_GID` | Container-only numeric user and group IDs. Both must be set together when the container starts as root. |

`LC_ALL`, `LC_MESSAGES`, and `LANG` select the first supported language in that order. `NO_COLOR`, `TERM`, `COLORTERM`, `CI`, `DISPLAY`, `WAYLAND_DISPLAY`, and SSH/Mosh session variables affect automatic UI selection and terminal behavior. `SHELL` selects the shell for completion initialization, and `XDG_RUNTIME_DIR` selects the Unix runtime directory when set.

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

This checks Rust formatting, Clippy, the workspace test suite, GUI startup, resize, pointer input and rendering on both X11 and headless Wayland, generated API documentation, dependency advisories, license policy, coverage and attribution drift. Release and CI checks also verify target linkage and build the supported artifacts. Docker forwarding instructions for interactive X11 and Wayland sessions are in [docker/README.md](docker/README.md).

## License

Source code is MIT licensed. Built binaries and images are GPL-3.0-or-later. Third-party dependency attributions are listed in [LICENSE.md](LICENSE.md).
