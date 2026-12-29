use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::{Terminal, backend::Backend};
use std::io;
use std::time::Duration;

use crate::color::{CasColor, ColorFormat};
use crate::config::Config;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InputMode {
    Normal,
    Editing,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ActivePanel {
    Palette,    // Color palette grid (left)
    Gradient,   // Gradient picker (right top)
    FormatList, // Format list (right bottom)
}

pub struct TuiApp {
    pub config: Config,
    pub current_color: CasColor,
    pub input_mode: InputMode,
    pub input_text: String,
    pub status_message: String,
    pub should_quit: bool,
    pub show_licenses: bool,
    pub license_scroll: u16,
    pub active_panel: ActivePanel,
    // Palette navigation (10 cols × 30 rows)
    pub palette_col: usize,
    pub palette_row: usize,
    // Gradient navigation (saturation × lightness)
    pub gradient_x: f32, // 0.0 to 1.0 (saturation)
    pub gradient_y: f32, // 0.0 to 1.0 (lightness/value)
    // Format list selection
    pub format_index: usize,
}

impl TuiApp {
    pub fn new(config: Config) -> Self {
        let current_color = config
            .color_history
            .first()
            .and_then(|saved| CasColor::parse(saved).ok())
            .unwrap_or_else(|| CasColor::from_rgb(128, 128, 200));
        let format_index = ColorFormat::ALL
            .iter()
            .position(|format| format.key() == config.ui.default_color_format)
            .unwrap_or(0);

        Self {
            config,
            current_color,
            input_mode: InputMode::Normal,
            input_text: String::new(),
            status_message: crate::i18n::text("tui.title").to_owned(),
            should_quit: false,
            show_licenses: false,
            license_scroll: 0,
            active_panel: ActivePanel::Gradient,
            palette_col: 5,
            palette_row: 15,
            gradient_x: 0.5,
            gradient_y: 0.5,
            format_index,
        }
    }

    pub fn run<B: Backend>(&mut self, terminal: &mut Terminal<B>) -> io::Result<()> {
        loop {
            if crate::lifecycle::shutdown_requested() {
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    crate::i18n::text("cli.interrupted"),
                ));
            }
            terminal
                .draw(|f| super::ui::draw(f, self))
                .map_err(|error| io::Error::other(error.to_string()))?;

            if event::poll(Duration::from_millis(50))? {
                match event::read()? {
                    Event::Key(key) => {
                        if key.kind == KeyEventKind::Press {
                            self.handle_key_event(key.code, key.modifiers);
                        }
                    }
                    Event::Resize(_width, _height) => {
                        // Terminal was resized (SIGWINCH on *nix)
                        // Ratatui automatically handles this, just redraw
                    }
                    _ => {}
                }
            }

            if self.should_quit {
                return Ok(());
            }
        }
    }

    fn handle_key_event(&mut self, key: KeyCode, modifiers: KeyModifiers) {
        if self.show_licenses {
            match key {
                KeyCode::Esc | KeyCode::Char('L') => self.show_licenses = false,
                KeyCode::Up | KeyCode::Char('k') => {
                    self.license_scroll = self.license_scroll.saturating_sub(1);
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    self.license_scroll = self.license_scroll.saturating_add(1);
                }
                KeyCode::PageUp => self.license_scroll = self.license_scroll.saturating_sub(10),
                KeyCode::PageDown => self.license_scroll = self.license_scroll.saturating_add(10),
                _ => {}
            }
            return;
        }
        if self.input_mode == InputMode::Editing {
            match key {
                KeyCode::Enter => {
                    // Try to parse input as color
                    if let Some(color) = self.parse_color_input(&self.input_text) {
                        self.current_color = color;
                        self.status_message =
                            crate::i18n::render("tui.color_set", &[("value", &self.input_text)]);
                    } else {
                        self.status_message = crate::i18n::render(
                            "tui.invalid_color",
                            &[("value", &self.input_text)],
                        );
                    }
                    self.input_text.clear();
                    self.input_mode = InputMode::Normal;
                }
                KeyCode::Esc => {
                    self.input_text.clear();
                    self.input_mode = InputMode::Normal;
                    self.status_message = crate::i18n::text("tui.input_cancelled").to_owned();
                }
                KeyCode::Backspace => {
                    self.input_text.pop();
                }
                KeyCode::Char(c) => {
                    self.input_text.push(c);
                }
                _ => {}
            }
            return;
        }

        // Normal mode key handling
        match key {
            KeyCode::Char('q') | KeyCode::Esc if modifiers.contains(KeyModifiers::NONE) => {
                self.should_quit = true;
            }
            KeyCode::Char('c') if modifiers.contains(KeyModifiers::CONTROL) => {
                self.should_quit = true;
            }
            KeyCode::Tab => {
                self.active_panel = match self.active_panel {
                    ActivePanel::Palette => ActivePanel::Gradient,
                    ActivePanel::Gradient => ActivePanel::FormatList,
                    ActivePanel::FormatList => ActivePanel::Palette,
                };
                let panel = match self.active_panel {
                    ActivePanel::Palette => crate::i18n::text("tui.panels.palette"),
                    ActivePanel::Gradient => crate::i18n::text("tui.panels.gradient"),
                    ActivePanel::FormatList => crate::i18n::text("tui.panels.formats"),
                };
                self.status_message = crate::i18n::render("tui.panel", &[("value", panel)]);
            }
            KeyCode::Char('i') => {
                self.input_mode = InputMode::Editing;
                self.status_message = crate::i18n::text("tui.input_help").to_owned();
            }
            KeyCode::Char('t') => {
                self.toggle_theme();
            }
            KeyCode::Char('c') => {
                self.copy_current_format();
            }
            KeyCode::Char('s') => self.save_color(),
            KeyCode::Char('L') => {
                self.show_licenses = true;
                self.license_scroll = 0;
            }
            // Vim navigation
            KeyCode::Char('h') | KeyCode::Left => self.move_left(),
            KeyCode::Char('j') | KeyCode::Down => self.move_down(),
            KeyCode::Char('k') | KeyCode::Up => self.move_up(),
            KeyCode::Char('l') | KeyCode::Right => self.move_right(),
            // Quick copy shortcuts
            KeyCode::Char('1') => self.copy_format(ColorFormat::Hex),
            KeyCode::Char('2') => self.copy_format(ColorFormat::Rgb),
            KeyCode::Char('3') => self.copy_format(ColorFormat::Hsl),
            KeyCode::Char('4') => self.copy_format(ColorFormat::Hsv),
            KeyCode::Char('5') => self.copy_format(ColorFormat::Cmyk),
            _ => {}
        }
    }

    fn move_left(&mut self) {
        match self.active_panel {
            ActivePanel::Palette => {
                if self.palette_col > 0 {
                    self.palette_col -= 1;
                    self.update_color_from_palette();
                }
            }
            ActivePanel::Gradient => {
                self.gradient_x = (self.gradient_x - 0.05).max(0.0);
                self.update_color_from_gradient();
            }
            ActivePanel::FormatList => {}
        }
    }

    fn move_right(&mut self) {
        match self.active_panel {
            ActivePanel::Palette => {
                if self.palette_col < 9 {
                    self.palette_col += 1;
                    self.update_color_from_palette();
                }
            }
            ActivePanel::Gradient => {
                self.gradient_x = (self.gradient_x + 0.05).min(1.0);
                self.update_color_from_gradient();
            }
            ActivePanel::FormatList => {}
        }
    }

    fn move_up(&mut self) {
        match self.active_panel {
            ActivePanel::Palette => {
                if self.palette_row > 0 {
                    self.palette_row -= 1;
                    self.update_color_from_palette();
                }
            }
            ActivePanel::Gradient => {
                self.gradient_y = (self.gradient_y - 0.05).max(0.0);
                self.update_color_from_gradient();
            }
            ActivePanel::FormatList => {
                if self.format_index > 0 {
                    self.format_index -= 1;
                }
            }
        }
    }

    fn move_down(&mut self) {
        match self.active_panel {
            ActivePanel::Palette => {
                if self.palette_row < 29 {
                    self.palette_row += 1;
                    self.update_color_from_palette();
                }
            }
            ActivePanel::Gradient => {
                self.gradient_y = (self.gradient_y + 0.05).min(1.0);
                self.update_color_from_gradient();
            }
            ActivePanel::FormatList => {
                if self.format_index + 1 < ColorFormat::ALL.len() {
                    self.format_index += 1;
                }
            }
        }
    }

    fn update_color_from_palette(&mut self) {
        // Generate color from palette position
        let hue = (self.palette_row as f32 / 30.0) * 360.0;
        let lightness = 0.2 + (self.palette_col as f32 / 10.0) * 0.6;
        let saturation = 0.8;

        self.current_color = CasColor::from_hsl(hue, saturation, lightness);
        self.status_message = crate::i18n::render(
            "tui.palette",
            &[
                (
                    "column",
                    &crate::i18n::grouped_count(self.palette_col as u64),
                ),
                ("row", &crate::i18n::grouped_count(self.palette_row as u64)),
            ],
        );
    }

    fn update_color_from_gradient(&mut self) {
        // Get current hue from color
        let (h, _, _) = self.current_color.to_hsl();

        // Update with new saturation and lightness
        let saturation = self.gradient_x;
        let lightness = 1.0 - self.gradient_y; // Invert Y for natural feel

        self.current_color = CasColor::from_hsl(h, saturation, lightness);
        self.status_message = crate::i18n::render(
            "tui.gradient",
            &[
                ("saturation", &format!("{:.0}%", saturation * 100.0)),
                ("lightness", &format!("{:.0}%", lightness * 100.0)),
            ],
        );
    }

    fn toggle_theme(&mut self) {
        use crate::config::ThemeMode;
        self.config.general.theme = match self.config.general.theme {
            ThemeMode::Dark => ThemeMode::Light,
            ThemeMode::Light => ThemeMode::Auto,
            ThemeMode::Auto => ThemeMode::Dark,
        };
        self.status_message = match self.config.save() {
            Ok(()) => {
                crate::logging::record("config.saved", "info", "configuration saved");
                crate::i18n::render(
                    "tui.theme_saved",
                    &[(
                        "value",
                        crate::i18n::theme_name(&format!("{:?}", self.config.general.theme)),
                    )],
                )
            }
            Err(error) => {
                crate::logging::record("config.save_failed", "error", "configuration save failed");
                crate::i18n::render("tui.theme_failed", &[("error", &error.to_string())])
            }
        };
    }

    fn save_color(&mut self) {
        let hex = self.current_color.to_hex();
        self.config.color_history.retain(|saved| saved != &hex);
        self.config.color_history.insert(0, hex.clone());
        self.config
            .color_history
            .truncate(self.config.general.history_size);
        self.status_message = match self.config.save() {
            Ok(()) => {
                crate::logging::record("state.color_saved", "info", "recent color saved");
                crate::i18n::render("tui.history_saved", &[("value", &hex)])
            }
            Err(error) => {
                crate::logging::record(
                    "state.color_save_failed",
                    "error",
                    "recent color save failed",
                );
                crate::i18n::render("tui.history_failed", &[("error", &error.to_string())])
            }
        };
    }

    fn copy_current_format(&mut self) {
        if let Some(format) = ColorFormat::ALL.get(self.format_index) {
            self.copy_format(*format);
        }
    }

    fn copy_format(&mut self, format: ColorFormat) {
        let text = self.current_color.format(format);

        if let Err(e) = crate::clipboard::copy_to_clipboard(&text) {
            self.status_message =
                crate::i18n::render("tui.copy_failed", &[("error", &e.to_string())]);
        } else {
            self.status_message = crate::i18n::render(
                "tui.copied",
                &[("format", &format.to_string()), ("value", &text)],
            );
        }
    }

    fn parse_color_input(&self, input: &str) -> Option<CasColor> {
        CasColor::parse(input).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn licenses_view_opens_scrolls_and_closes() {
        let mut app = TuiApp::new(Config::default());
        app.handle_key_event(KeyCode::Char('L'), KeyModifiers::NONE);
        assert!(app.show_licenses);
        app.handle_key_event(KeyCode::Down, KeyModifiers::NONE);
        assert_eq!(app.license_scroll, 1);
        app.handle_key_event(KeyCode::Esc, KeyModifiers::NONE);
        assert!(!app.show_licenses);
    }
}
