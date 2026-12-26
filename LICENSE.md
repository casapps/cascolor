MIT License

Copyright (c) 2024 casapps

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

---

## Embedded Dependencies

This project includes direct dependencies under the following licenses in addition to the MIT-licensed project code:

- `anyhow`, `arboard`, `clap`, `clap_complete`, `csscolorparser`, `dirs`, `eframe`, `serde`, `serde_json`, `tempfile`, and `toml`: MIT OR Apache-2.0.
- `crossterm`: MIT.
- `display-info`: Apache-2.0.
- `screenshots`: Apache-2.0.
- `ratatui`: MIT OR Apache-2.0.

The `screenshots` dependency enables desktop capture across X11, Wayland, macOS, Windows, and FreeBSD. Its Rust 1.101 compatibility, XCB dynamic-loading, and FreeBSD Wayland capture changes are maintained in `src/vendor/screenshots`; its upstream Apache-2.0 license is included in that directory. On Linux it uses its vendored D-Bus component and dynamically loads libxcb for X11 capture. FreeBSD uses the patched `display-info` backend and `libwayshot` for Wayland capture without the Linux-only D-Bus C backend.
