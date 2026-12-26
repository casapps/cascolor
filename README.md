# cascolor

cascolor is a cross-platform color picker and converter for graphical desktops and terminals. It provides a native GUI, an interactive terminal interface, and a command line for color conversion.

## Features

- Choose colors with the GUI picker or terminal palette and gradient controls.
- Inspect HEX, RGB, HSL, HSV, CMYK, Lab, LCh, Luv, XYZ, Oklab, Oklch, and named CSS colors.
- Copy values to the clipboard and save recent colors locally.
- Use dark, light, or automatic theme preferences.
- Select GUI, TUI, or CLI mode automatically or with `--ui`.
- Run on Linux, Windows, macOS, and FreeBSD; Linux and FreeBSD GUI sessions support X11 and Wayland.

## Install

Download the matching static binary from the [GitHub releases](https://github.com/casapps/cascolor/releases):

- Linux x86_64: `cascolor-linux-amd64`
- Linux ARM64: `cascolor-linux-arm64`
- Windows x86_64: `cascolor-windows-amd64.exe`
- Windows ARM64: `cascolor-windows-arm64.exe`
- macOS x86_64: `cascolor-darwin-amd64`
- macOS ARM64: `cascolor-darwin-arm64`
- FreeBSD x86_64: `cascolor-freebsd-amd64`

Place the binary in a directory on your user `PATH`. System-wide installation is not required.

## Use

```text
cascolor
cascolor --ui gui
cascolor --ui tui
cascolor --ui cli
cascolor convert '#FF5733'
cascolor --shell completions bash
cascolor --shell init
```

The UI mode can also be set in the config file with `ui.mode = "gui"`, `"tui"`, or `"cli"`, or through `CASCOLOR_UI`. Command-line selection takes precedence, then config, then the environment, then automatic detection.

Configuration and recent colors are stored under the platform's per-user config directory at `casapps/cascolor/config.toml`.

## Build and verify

Docker is required for Rust toolchain use. The Makefile runs cargo only in `casjaysdev/rust:latest` and places Cargo caches, binaries, and release artifacts under `${TMPDIR:-$HOME/.local/tmp}/casapps/cascolor/`.

```sh
make test
make build
make release
make docker
```

See [docker/README.md](docker/README.md) for container and display forwarding details. `make release` builds the supported Linux, Windows, macOS, and FreeBSD targets and writes the CycloneDX SBOM plus aggregate SHA-256 and SHA-512 manifests with them.

## License

MIT. See [LICENSE.md](LICENSE.md).
