use crate::color::{CasColor, ColorFormat};
use crate::config::{Config, ThemeMode};
use crate::theme::{Color, Theme};
use eframe::egui;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

pub struct ColorPickerApp {
    config: Config,
    context: egui::Context,
    current_color: CasColor,
    hue: f32,
    saturation: f32,
    value: f32,
    color_input: String,
    feedback: Option<(String, bool)>,
    capture_receiver: Option<Receiver<Result<super::eyedropper::CapturedScreen, String>>>,
    screen_preview: Option<ScreenPreview>,
}

struct ScreenPreview {
    texture: egui::TextureHandle,
    width: usize,
    height: usize,
    pixels: Vec<u8>,
}

impl ColorPickerApp {
    pub fn new(config: Config, context: egui::Context) -> Self {
        let initial_color = config
            .color_history
            .first()
            .and_then(|hex| CasColor::from_hex(hex).ok())
            .unwrap_or_else(|| CasColor::from_rgb(255, 90, 90));
        let (hue, saturation, value) = initial_color.to_hsv();
        let app = Self {
            config,
            context,
            current_color: initial_color,
            hue,
            saturation,
            value,
            color_input: initial_color.to_hex(),
            feedback: None,
            capture_receiver: None,
            screen_preview: None,
        };
        app.apply_theme();
        app
    }

    fn apply_theme(&self) {
        let theme = self.resolved_theme();
        self.context.set_theme(if theme == Theme::dark() {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        });
    }

    fn resolved_theme(&self) -> Theme {
        let system_is_dark = self
            .context
            .system_theme()
            .map(|theme| theme == egui::Theme::Dark);
        Theme::resolve(&self.config.general.theme, system_is_dark)
    }

    fn set_color(&mut self, color: CasColor) {
        self.current_color = color;
        (self.hue, self.saturation, self.value) = color.to_hsv();
        self.color_input = color.to_hex();
    }

    fn format_color(&self, format: ColorFormat) -> String {
        self.current_color.format(format)
    }

    fn copy_color(&mut self, format: ColorFormat) {
        let value = self.format_color(format);
        self.feedback = Some(match crate::clipboard::copy_to_clipboard(&value) {
            Ok(()) => (format!("Copied {value} to clipboard."), false),
            Err(error) => (format!("Could not copy color: {error}"), true),
        });
    }

    fn save_color(&mut self) {
        let hex = self.current_color.to_hex();
        self.config.color_history.retain(|saved| saved != &hex);
        self.config.color_history.insert(0, hex.clone());
        self.config
            .color_history
            .truncate(self.config.general.history_size);
        self.feedback = Some(match self.config.save() {
            Ok(()) => (format!("Saved {hex} to recent colors."), false),
            Err(error) => (format!("Could not save color history: {error}"), true),
        });
    }

    fn draw_picker(&mut self, ui: &mut egui::Ui, accent: egui::Color32) {
        let available_width = ui.available_width().min(420.0);
        let height = 220.0;
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(available_width, height),
            egui::Sense::click_and_drag(),
        );
        let painter = ui.painter_at(rect);
        let columns = (available_width / 8.0).ceil() as usize;
        let rows = (height / 8.0).ceil() as usize;

        for row in 0..rows {
            for column in 0..columns {
                let saturation = column as f32 / columns.saturating_sub(1).max(1) as f32;
                let value = 1.0 - row as f32 / rows.saturating_sub(1).max(1) as f32;
                let color = CasColor::from_hsv(self.hue, saturation, value);
                let (r, g, b) = color.to_rgb();
                let cell = egui::Rect::from_min_size(
                    rect.min + egui::vec2(column as f32 * 8.0, row as f32 * 8.0),
                    egui::vec2(8.0, 8.0),
                );
                painter.rect_filled(cell, 0.0, egui::Color32::from_rgb(r, g, b));
            }
        }

        if (response.dragged() || response.clicked()) && response.interact_pointer_pos().is_some() {
            let position = response.interact_pointer_pos().unwrap_or(rect.center());
            self.saturation = ((position.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
            self.value = (1.0 - (position.y - rect.top()) / rect.height()).clamp(0.0, 1.0);
            self.current_color = CasColor::from_hsv(self.hue, self.saturation, self.value);
            self.color_input = self.current_color.to_hex();
        }

        let marker = egui::pos2(
            rect.left() + self.saturation * rect.width(),
            rect.bottom() - self.value * rect.height(),
        );
        painter.circle_stroke(
            marker,
            8.0,
            egui::Stroke::new(3.0, egui_color(self.resolved_theme().fg_on_accent)),
        );
        painter.circle_stroke(marker, 10.0, egui::Stroke::new(1.5, accent));
    }

    fn show_format(&mut self, ui: &mut egui::Ui, format: ColorFormat) {
        let value = self.format_color(format);
        let response = ui.add_sized(
            [ui.available_width(), 40.0],
            egui::Button::new(egui::RichText::new(format!("{format}:  {value}")).monospace()),
        );
        if response.clicked() {
            self.copy_color(format);
        }
    }
}

fn egui_color(color: Color) -> egui::Color32 {
    egui::Color32::from_rgb(color.red, color.green, color.blue)
}

impl eframe::App for ColorPickerApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let context = ui.ctx().clone();
        self.poll_screen_capture(&context);
        self.apply_theme();
        let theme = self.resolved_theme();
        let window_bg = egui_color(theme.bg);
        let surface = egui_color(theme.bg_elevated);
        let text = egui_color(theme.fg);
        let muted = egui_color(theme.fg_muted);
        let accent = egui_color(theme.accent);
        let border = egui_color(theme.border);
        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(window_bg).inner_margin(24.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.heading("cascolor");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let previous = self.config.general.theme.clone();
                        egui::ComboBox::from_id_salt("theme_mode")
                            .selected_text(format!("Theme: {:?}", self.config.general.theme))
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut self.config.general.theme,
                                    ThemeMode::Dark,
                                    "Dark",
                                );
                                ui.selectable_value(
                                    &mut self.config.general.theme,
                                    ThemeMode::Light,
                                    "Light",
                                );
                                ui.selectable_value(
                                    &mut self.config.general.theme,
                                    ThemeMode::Auto,
                                    "Auto",
                                );
                            });
                        if self.config.general.theme != previous {
                            self.apply_theme();
                            self.feedback = Some(match self.config.save() {
                                Ok(()) => ("Theme preference saved.".to_owned(), false),
                                Err(error) => {
                                    (format!("Could not save theme preference: {error}"), true)
                                }
                            });
                        }
                    });
                });
                ui.add_space(12.0);

                let (r, g, b) = self.current_color.to_rgb();
                let preview = egui::Frame::default()
                    .fill(egui::Color32::from_rgb(r, g, b))
                    .stroke(egui::Stroke::new(1.0, border))
                    .corner_radius(12.0)
                    .inner_margin(16.0);
                preview.show(ui, |ui| {
                    ui.set_min_height(104.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new(self.current_color.to_hex())
                                .size(28.0)
                                .strong(),
                        );
                        ui.label(egui::RichText::new(format!("RGB  {r}, {g}, {b}")).size(14.0));
                    });
                });

                ui.add_space(20.0);
                ui.label(egui::RichText::new("Choose a color").strong().color(text));
                ui.add_space(8.0);
                self.draw_picker(ui, accent);
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Hue").color(muted));
                    if ui
                        .add(egui::Slider::new(&mut self.hue, 0.0..=360.0).suffix("°"))
                        .changed()
                    {
                        self.current_color =
                            CasColor::from_hsv(self.hue, self.saturation, self.value);
                        self.color_input = self.current_color.to_hex();
                    }
                });

                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Color value").color(muted));
                    let input = ui.add_sized(
                        [ui.available_width() - 72.0, 40.0],
                        egui::TextEdit::singleline(&mut self.color_input)
                            .hint_text("#RRGGBB")
                            .font(egui::TextStyle::Monospace),
                    );
                    if (input.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)))
                        || ui.button("Apply").clicked()
                    {
                        match CasColor::from_hex(&self.color_input) {
                            Ok(color) => {
                                self.set_color(color);
                                self.feedback = Some(("Color value applied.".to_owned(), false));
                            }
                            Err(_) => {
                                self.feedback = Some((
                                    "Enter a six-digit HEX value, such as #3A86FF.".to_owned(),
                                    true,
                                ));
                            }
                        }
                    }
                });

                ui.add_space(16.0);
                ui.label(
                    egui::RichText::new("Color formats · select a value to copy")
                        .strong()
                        .color(text),
                );
                ui.add_space(6.0);
                egui::Frame::default()
                    .fill(surface)
                    .corner_radius(10.0)
                    .inner_margin(8.0)
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .max_height(240.0)
                            .show(ui, |ui| {
                                for format in ColorFormat::ALL {
                                    self.show_format(ui, format);
                                }
                            });
                    });

                ui.add_space(16.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Save to recent colors").clicked() {
                        self.save_color();
                    }
                    let pick_label = if self.capture_receiver.is_some() {
                        "Capturing screen…"
                    } else {
                        "Pick from screen"
                    };
                    if ui
                        .add_enabled(
                            self.capture_receiver.is_none(),
                            egui::Button::new(pick_label),
                        )
                        .clicked()
                    {
                        self.start_screen_capture(&context);
                    }
                });

                if self.config.color_history.is_empty() {
                    ui.add_space(12.0);
                    ui.label(
                        egui::RichText::new("No recent colors yet. Save a color to keep it here.")
                            .color(muted),
                    );
                } else {
                    ui.add_space(12.0);
                    ui.label(egui::RichText::new("Recent colors").strong().color(text));
                    ui.horizontal_wrapped(|ui| {
                        for hex in self.config.color_history.clone() {
                            let Ok(color) = CasColor::from_hex(&hex) else {
                                continue;
                            };
                            let (red, green, blue) = color.to_rgb();
                            let button = egui::Button::new(egui::RichText::new(&hex).monospace())
                                .fill(egui::Color32::from_rgb(red, green, blue))
                                .min_size(egui::vec2(72.0, 40.0));
                            if ui.add(button).on_hover_text(format!("Use {hex}")).clicked() {
                                self.set_color(color);
                            }
                        }
                    });
                }

                if let Some((message, is_error)) = &self.feedback {
                    ui.add_space(12.0);
                    let color = if *is_error {
                        egui_color(theme.error.fg)
                    } else {
                        accent
                    };
                    ui.label(egui::RichText::new(message).color(color));
                }
            });
        self.show_screen_capture(&context);
    }
}

impl ColorPickerApp {
    fn start_screen_capture(&mut self, context: &egui::Context) {
        if self.capture_receiver.is_some() {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        self.capture_receiver = Some(receiver);
        context.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        let spawn_result = std::thread::Builder::new()
            .name("cascolor-screen-capture".to_owned())
            .spawn(move || {
                std::thread::sleep(Duration::from_millis(350));
                let captured =
                    super::eyedropper::capture_screen().map_err(|error| error.to_string());
                let _ = sender.send(captured);
            });
        if let Err(error) = spawn_result {
            self.capture_receiver = None;
            context.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            self.feedback = Some((format!("Could not start screen capture: {error}"), true));
        }
    }

    fn poll_screen_capture(&mut self, context: &egui::Context) {
        let result = match self.capture_receiver.as_ref().map(Receiver::try_recv) {
            Some(Ok(result)) => Some(result),
            Some(Err(TryRecvError::Disconnected)) => {
                Some(Err("capture worker stopped unexpectedly".to_owned()))
            }
            Some(Err(TryRecvError::Empty)) => {
                context.request_repaint_after(Duration::from_millis(50));
                None
            }
            None => None,
        };
        let Some(result) = result else {
            return;
        };
        self.capture_receiver = None;
        context.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        match result {
            Ok(captured) => {
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [captured.width, captured.height],
                    &captured.pixels,
                );
                let texture = context.load_texture(
                    "screen-color-picker",
                    image,
                    egui::TextureOptions::LINEAR,
                );
                self.screen_preview = Some(ScreenPreview {
                    texture,
                    width: captured.width,
                    height: captured.height,
                    pixels: captured.pixels,
                });
                self.feedback = Some((
                    "Select a pixel in the captured screen image.".to_owned(),
                    false,
                ));
            }
            Err(error) => self.feedback = Some((format!("Screen capture failed: {error}"), true)),
        }
    }

    fn show_screen_capture(&mut self, context: &egui::Context) {
        let Some(preview) = self.screen_preview.as_ref() else {
            return;
        };
        let mut open = true;
        let mut cancel = false;
        let mut selected = None;
        egui::Window::new("Pick a screen color")
            .open(&mut open)
            .resizable(true)
            .show(context, |ui| {
                let available = ui.available_size();
                let scale = (available.x / preview.width as f32)
                    .min((available.y - 32.0).max(1.0) / preview.height as f32)
                    .min(1.0);
                let size = egui::vec2(preview.width as f32 * scale, preview.height as f32 * scale);
                let image = egui::Image::from_texture((preview.texture.id(), size))
                    .sense(egui::Sense::click());
                let response = ui.add(image);
                if let Some(position) = response
                    .interact_pointer_pos()
                    .filter(|_| response.clicked())
                {
                    let x = (((position.x - response.rect.left()) / response.rect.width())
                        * preview.width as f32)
                        .floor()
                        .clamp(0.0, preview.width.saturating_sub(1) as f32)
                        as usize;
                    let y = (((position.y - response.rect.top()) / response.rect.height())
                        * preview.height as f32)
                        .floor()
                        .clamp(0.0, preview.height.saturating_sub(1) as f32)
                        as usize;
                    let offset = (y * preview.width + x) * 4;
                    if let Some(pixel) = preview.pixels.get(offset..offset + 3) {
                        selected = Some(CasColor::from_rgb(pixel[0], pixel[1], pixel[2]));
                    }
                }
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
            });
        if let Some(color) = selected {
            self.set_color(color);
            self.feedback = Some((format!("Screen color selected: {}", color.to_hex()), false));
            self.screen_preview = None;
        } else if !open || cancel {
            self.screen_preview = None;
        }
    }
}
