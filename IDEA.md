## Project description

cascolor is a cross-platform color picker and converter for graphical desktops and terminals, serving designers and developers who need to inspect, choose, and reuse colors.

## Project variables

project_name: cascolor
project_org: casapps
internal_name: cascolor
internal_org: casapps
coverage_minimum: 60

## Business logic

- Provide GUI, TUI, and CLI experiences for selecting and inspecting colors. Prefer the GUI on a local desktop, use the TUI in a capable interactive terminal, and use the CLI for automation and non-interactive input.
- Convert colors among common web, display, and print formats, including HEX, RGB, HSL, HSV, CMYK, Lab, LCh, Luv, XYZ, Oklab, Oklch, and named CSS colors.
- Let users pick colors from the screen, preview colors, copy values, and revisit recent selections.
- Support keyboard navigation and dark, light, and automatic themes.
- Translate the GUI, TUI, CLI, help, and accessibility text into English, Spanish, French, German, Italian, and Arabic, choosing the user's supported system locale and otherwise using English. Display dates and times using the locale and local time zone.
- Store color history and user preferences locally in the user's configuration area. Do not migrate settings; users configure changed preferences themselves. The current one-time reset is destructive and runs without confirmation. It removes configuration, data (including color history and backups), cache, and logs from installations recorded before the reset cutoff when those paths are inside the app-owned directory tree. It preserves existing `ssl/`, `tor/`, and `i2p/` directories and `audit.log`, leaves configured data paths outside that tree untouched and names them in the warning, and preserves an out-of-tree config file except for its updated `spec_version` record. It creates no reset backup and does not repeat after the install records the current `spec_version`. Color input is untrusted and must be validated before conversion or storage.
- Support Linux, Windows, macOS, and FreeBSD. Linux supports GUI, TUI, and CLI modes, with GUI sessions on both X11 and Wayland. Windows and macOS support GUI, TUI, and CLI modes. FreeBSD currently supports TUI and CLI modes.
- The application is a local client only. It does not accept inbound network connections, transmit color history, or collect telemetry.
- No user account or elevated privilege is required for normal use.
- The project vendors `screenshots` 0.8.10, `display-info` 0.4.8, and `libwayshot` 0.10 under `src/vendor/`. Linux and FreeBSD use Rust `x11rb` for X11 capture and display information; Linux builds must not link X11 system libraries. Linux and FreeBSD use `libwayshot` for Wayland capture, with default features disabled to avoid unused GPU/DRM bindings. Its local manifest patch selects the pure-Rust Wayland backend and does not enable `wayland-backend/client_system`. The upstream Apache-2.0 licenses for `screenshots` and `display-info` and the BSD-2-Clause license for `libwayshot` remain recorded.
