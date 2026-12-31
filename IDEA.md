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
- Store color history and user preferences locally in the user's configuration area. When saved preferences predate the reset cutoff, restore defaults and keep a backup. Color input is untrusted and must be validated before conversion or storage.
- Support Linux, Windows, macOS, and FreeBSD. On Linux and BSD, graphical operation supports both X11 and Wayland.
- The application is a local client only. It does not accept inbound network connections, transmit color history, or collect telemetry.
- No user account or elevated privilege is required for normal use.
- The `screenshots` crate may statically bundle its D-Bus C component for desktop capture because screen picking must work across X11, Wayland, macOS, and Windows, and available pure-Rust capture alternatives do not support the full required display matrix. Its Linux XCB binding loads libxcb dynamically for X11 capture.
- The project vendors `screenshots` 0.8.10 and `display-info` 0.4.8 under `src/vendor/`. It patches `screenshots` Wayland D-Bus response types for Rust 1.101 and enables XCB's `dl` feature to avoid link-time libxcb. Linux and FreeBSD use `libwayshot` 0.10 for Wayland capture, with default features disabled to avoid unused GPU/DRM bindings; FreeBSD uses XCB for X11 and omits the Linux-only D-Bus C backend. Both upstream Apache-2.0 licenses remain with their sources.
