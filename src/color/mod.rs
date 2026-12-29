// Color conversion and manipulation

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ColorFormat {
    Hex,
    Rgb,
    Hsl,
    Hsv,
    Cmyk,
    Lab,
    Lch,
    Luv,
    Xyz,
    Oklab,
    Oklch,
    CssName,
}

impl ColorFormat {
    pub const ALL: [Self; 12] = [
        Self::Hex,
        Self::Rgb,
        Self::Hsl,
        Self::Hsv,
        Self::Cmyk,
        Self::Lab,
        Self::Lch,
        Self::Luv,
        Self::Xyz,
        Self::Oklab,
        Self::Oklch,
        Self::CssName,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Hex => "hex",
            Self::Rgb => "rgb",
            Self::Hsl => "hsl",
            Self::Hsv => "hsv",
            Self::Cmyk => "cmyk",
            Self::Lab => "lab",
            Self::Lch => "lch",
            Self::Luv => "luv",
            Self::Xyz => "xyz",
            Self::Oklab => "oklab",
            Self::Oklch => "oklch",
            Self::CssName => "css_name",
        }
    }
}

impl fmt::Display for ColorFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ColorFormat::Hex => write!(f, "HEX"),
            ColorFormat::Rgb => write!(f, "RGB"),
            ColorFormat::Hsl => write!(f, "HSL"),
            ColorFormat::Hsv => write!(f, "HSV"),
            ColorFormat::Cmyk => write!(f, "CMYK"),
            ColorFormat::Lab => write!(f, "Lab"),
            ColorFormat::Lch => write!(f, "LCh"),
            ColorFormat::Luv => write!(f, "Luv"),
            ColorFormat::Xyz => write!(f, "XYZ"),
            ColorFormat::Oklab => write!(f, "Oklab"),
            ColorFormat::Oklch => write!(f, "Oklch"),
            ColorFormat::CssName => write!(f, "CSS name"),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CasColor {
    r: u8,
    g: u8,
    b: u8,
}

impl CasColor {
    pub fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn from_hex(hex: &str) -> Result<Self, String> {
        let hex = hex.strip_prefix('#').unwrap_or(hex);
        let expanded;
        let hex = if hex.len() == 3 {
            expanded = hex.chars().flat_map(|ch| [ch, ch]).collect::<String>();
            expanded.as_str()
        } else {
            hex
        };
        if hex.len() != 6 || !hex.is_ascii() {
            return Err("Expected a three- or six-digit hexadecimal color".to_owned());
        }

        let r = u8::from_str_radix(&hex[0..2], 16).map_err(|_| "Invalid hex color")?;
        let g = u8::from_str_radix(&hex[2..4], 16).map_err(|_| "Invalid hex color")?;
        let b = u8::from_str_radix(&hex[4..6], 16).map_err(|_| "Invalid hex color")?;

        Ok(Self::from_rgb(r, g, b))
    }

    pub fn from_hsl(h: f32, s: f32, l: f32) -> Self {
        let h = h.rem_euclid(360.0);
        let s = s.clamp(0.0, 1.0);
        let l = l.clamp(0.0, 1.0);
        let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
        let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
        let m = l - c / 2.0;

        let (r, g, b) = match h {
            h if h < 60.0 => (c, x, 0.0),
            h if h < 120.0 => (x, c, 0.0),
            h if h < 180.0 => (0.0, c, x),
            h if h < 240.0 => (0.0, x, c),
            h if h < 300.0 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };

        Self::from_rgb(
            ((r + m) * 255.0).round() as u8,
            ((g + m) * 255.0).round() as u8,
            ((b + m) * 255.0).round() as u8,
        )
    }

    pub fn from_hsv(h: f32, s: f32, v: f32) -> Self {
        let h = h.rem_euclid(360.0);
        let s = s.clamp(0.0, 1.0);
        let v = v.clamp(0.0, 1.0);
        let c = v * s;
        let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
        let m = v - c;

        let (r, g, b) = match h {
            h if h < 60.0 => (c, x, 0.0),
            h if h < 120.0 => (x, c, 0.0),
            h if h < 180.0 => (0.0, c, x),
            h if h < 240.0 => (0.0, x, c),
            h if h < 300.0 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };

        Self::from_rgb(
            ((r + m) * 255.0).round() as u8,
            ((g + m) * 255.0).round() as u8,
            ((b + m) * 255.0).round() as u8,
        )
    }

    pub fn to_rgb(&self) -> (u8, u8, u8) {
        (self.r, self.g, self.b)
    }

    pub fn to_hex(&self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn to_hsl(&self) -> (f32, f32, f32) {
        let r = self.r as f32 / 255.0;
        let g = self.g as f32 / 255.0;
        let b = self.b as f32 / 255.0;

        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;

        let l = (max + min) / 2.0;

        if delta == 0.0 {
            return (0.0, 0.0, l);
        }

        let s = if l < 0.5 {
            delta / (max + min)
        } else {
            delta / (2.0 - max - min)
        };

        let h = if max == r {
            60.0 * (((g - b) / delta) % 6.0)
        } else if max == g {
            60.0 * (((b - r) / delta) + 2.0)
        } else {
            60.0 * (((r - g) / delta) + 4.0)
        };

        let h = if h < 0.0 { h + 360.0 } else { h };

        (h, s, l)
    }

    pub fn to_hsv(&self) -> (f32, f32, f32) {
        let r = self.r as f32 / 255.0;
        let g = self.g as f32 / 255.0;
        let b = self.b as f32 / 255.0;

        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;

        let v = max;

        if delta == 0.0 {
            return (0.0, 0.0, v);
        }

        let s = delta / max;

        let h = if max == r {
            60.0 * (((g - b) / delta) % 6.0)
        } else if max == g {
            60.0 * (((b - r) / delta) + 2.0)
        } else {
            60.0 * (((r - g) / delta) + 4.0)
        };

        let h = if h < 0.0 { h + 360.0 } else { h };

        (h, s, v)
    }

    pub fn to_cmyk(&self) -> (f32, f32, f32, f32) {
        let r = self.r as f32 / 255.0;
        let g = self.g as f32 / 255.0;
        let b = self.b as f32 / 255.0;

        let k = 1.0 - r.max(g).max(b);

        if k == 1.0 {
            return (0.0, 0.0, 0.0, 1.0);
        }

        let c = (1.0 - r - k) / (1.0 - k);
        let m = (1.0 - g - k) / (1.0 - k);
        let y = (1.0 - b - k) / (1.0 - k);

        (c, m, y, k)
    }

    pub fn parse(value: &str) -> Result<Self, String> {
        let value = value.trim();
        let is_hex = value
            .strip_prefix('#')
            .unwrap_or(value)
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit());
        if value.starts_with('#') || (is_hex && (value.len() == 3 || value.len() == 6)) {
            return Self::from_hex(value);
        }
        let Some((name, body)) = value.split_once('(') else {
            return Self::parse_css_color(value);
        };
        let body = body
            .strip_suffix(')')
            .ok_or_else(|| "Color function must end with ')'".to_owned())?;
        let values: Vec<&str> = body.split(',').map(str::trim).collect();
        match name.trim().to_ascii_lowercase().as_str() {
            "rgb" if values.len() == 3 => {
                let rgb = values
                    .iter()
                    .map(|value| parse_rgb_component(value))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(Self::from_rgb(rgb[0], rgb[1], rgb[2]))
            }
            "cmyk" if values.len() == 4 => {
                let values = values
                    .iter()
                    .map(|value| parse_percentage(value, "CMYK channel"))
                    .collect::<Result<Vec<_>, _>>()?;
                let [cyan, magenta, yellow, black] = values.as_slice() else {
                    return Err("CMYK requires four percentage channels".to_owned());
                };
                let channel = |ink: f32| ((1.0 - ink) * (1.0 - *black) * 255.0).round() as u8;
                Ok(Self::from_rgb(
                    channel(*cyan),
                    channel(*magenta),
                    channel(*yellow),
                ))
            }
            "hsl" | "hsv" if values.len() == 3 => {
                let first = values[0]
                    .trim_end_matches("deg")
                    .parse::<f32>()
                    .map_err(|_| "Hue must be numeric".to_owned())?;
                if !first.is_finite() {
                    return Err("Hue must be finite".to_owned());
                }
                let second = parse_percentage(values[1], "Saturation")?;
                let third = parse_percentage(values[2], "Lightness or value")?;
                if name.trim().eq_ignore_ascii_case("hsl") {
                    Ok(Self::from_hsl(first, second, third))
                } else {
                    Ok(Self::from_hsv(first, second, third))
                }
            }
            _ => Self::parse_css_color(value),
        }
    }

    fn parse_css_color(value: &str) -> Result<Self, String> {
        csscolorparser::Color::from_html(value)
            .map(|color| {
                let [r, g, b, _] = color.to_rgba8();
                Self::from_rgb(r, g, b)
            })
            .map_err(|error| format!("Invalid CSS color: {error}"))
    }

    pub fn css_name(&self) -> Option<&'static str> {
        let [r, g, b, _] =
            csscolorparser::Color::from_rgba8(self.r, self.g, self.b, 255).to_rgba8();
        csscolorparser::Color::from_rgba8(r, g, b, 255).name()
    }

    pub fn to_rgb_string(&self) -> String {
        let (r, g, b) = self.to_rgb();
        format!("rgb({r}, {g}, {b})")
    }

    pub fn to_hsl_string(&self) -> String {
        let (h, s, l) = self.to_hsl();
        format!("hsl({h:.0}, {:.0}%, {:.0}%)", s * 100.0, l * 100.0)
    }

    pub fn to_lab(&self) -> (f32, f32, f32) {
        let (r, g, b) = self.to_linear_rgb();
        let x = (0.4124564 * r + 0.3575761 * g + 0.1804375 * b) / 0.95047;
        let y = 0.2126729 * r + 0.7151522 * g + 0.0721750 * b;
        let z = (0.0193339 * r + 0.119_192 * g + 0.9503041 * b) / 1.08883;
        let f = |value: f32| {
            if value > 0.008856452 {
                value.cbrt()
            } else {
                7.787037 * value + 16.0 / 116.0
            }
        };
        let (fx, fy, fz) = (f(x), f(y), f(z));
        (116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz))
    }

    pub fn to_xyz(&self) -> (f32, f32, f32) {
        let (r, g, b) = self.to_linear_rgb();
        (
            (0.4124564 * r + 0.3575761 * g + 0.1804375 * b) * 100.0,
            (0.2126729 * r + 0.7151522 * g + 0.0721750 * b) * 100.0,
            (0.0193339 * r + 0.119_192 * g + 0.9503041 * b) * 100.0,
        )
    }

    pub fn to_lch(&self) -> (f32, f32, f32) {
        let (l, a, b) = self.to_lab();
        (l, a.hypot(b), b.atan2(a).to_degrees().rem_euclid(360.0))
    }

    pub fn to_luv(&self) -> (f32, f32, f32) {
        let (r, g, b) = self.to_linear_rgb();
        let x = 0.4124564 * r + 0.3575761 * g + 0.1804375 * b;
        let y = 0.2126729 * r + 0.7151522 * g + 0.0721750 * b;
        let z = 0.0193339 * r + 0.119_192 * g + 0.9503041 * b;
        let denominator = x + 15.0 * y + 3.0 * z;
        let (u_prime, v_prime) = if denominator == 0.0 {
            (0.0, 0.0)
        } else {
            (4.0 * x / denominator, 9.0 * y / denominator)
        };
        let un = 4.0 * 0.95047 / (0.95047 + 15.0 + 3.0 * 1.08883);
        let vn = 9.0 / (0.95047 + 15.0 + 3.0 * 1.08883);
        let yr = y;
        let l = if yr > 0.008856452 {
            116.0 * yr.cbrt() - 16.0
        } else {
            903.3 * yr
        };
        (l, 13.0 * l * (u_prime - un), 13.0 * l * (v_prime - vn))
    }

    pub fn to_oklab(&self) -> (f32, f32, f32) {
        let (r, g, b) = self.to_linear_rgb();
        let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
        let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
        let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
        (
            0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
            1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
            0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
        )
    }

    pub fn to_oklch(&self) -> (f32, f32, f32) {
        let (l, a, b) = self.to_oklab();
        (l, a.hypot(b), b.atan2(a).to_degrees().rem_euclid(360.0))
    }

    pub fn to_all_formats(&self) -> ColorFormats {
        let (vh, vs, v) = self.to_hsv();
        let (c, m, y, k) = self.to_cmyk();
        let (lab_l, lab_a, lab_b) = self.to_lab();
        let (lch_l, lch_c, lch_h) = self.to_lch();
        let (luv_l, luv_u, luv_v) = self.to_luv();
        let (xyz_x, xyz_y, xyz_z) = self.to_xyz();
        let (ok_l, ok_a, ok_b) = self.to_oklab();
        let (oklch_l, oklch_c, oklch_h) = self.to_oklch();
        ColorFormats {
            hex: self.to_hex(),
            rgb: self.to_rgb_string(),
            hsl: self.to_hsl_string(),
            hsv: format!("hsv({vh:.0}, {:.0}%, {:.0}%)", vs * 100.0, v * 100.0),
            cmyk: format!(
                "cmyk({:.0}%, {:.0}%, {:.0}%, {:.0}%)",
                c * 100.0,
                m * 100.0,
                y * 100.0,
                k * 100.0
            ),
            lab: format!("lab({lab_l:.2}% {lab_a:.2} {lab_b:.2})"),
            lch: format!("lch({lch_l:.2}% {lch_c:.2} {lch_h:.2})"),
            luv: format!("luv({luv_l:.2}% {luv_u:.2} {luv_v:.2})"),
            xyz: format!("xyz({xyz_x:.2} {xyz_y:.2} {xyz_z:.2})"),
            oklab: format!("oklab({ok_l:.4} {ok_a:.4} {ok_b:.4})"),
            oklch: format!("oklch({oklch_l:.4} {oklch_c:.4} {oklch_h:.2})"),
            css_name: self.css_name().unwrap_or("—").to_owned(),
        }
    }

    pub fn format(&self, format: ColorFormat) -> String {
        let values = self.to_all_formats();
        match format {
            ColorFormat::Hex => values.hex,
            ColorFormat::Rgb => values.rgb,
            ColorFormat::Hsl => values.hsl,
            ColorFormat::Hsv => values.hsv,
            ColorFormat::Cmyk => values.cmyk,
            ColorFormat::Lab => values.lab,
            ColorFormat::Lch => values.lch,
            ColorFormat::Luv => values.luv,
            ColorFormat::Xyz => values.xyz,
            ColorFormat::Oklab => values.oklab,
            ColorFormat::Oklch => values.oklch,
            ColorFormat::CssName => values.css_name,
        }
    }

    fn to_linear_rgb(self) -> (f32, f32, f32) {
        let linear = |channel: u8| {
            let value = channel as f32 / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        (linear(self.r), linear(self.g), linear(self.b))
    }
}

fn parse_percentage(value: &str, label: &str) -> Result<f32, String> {
    let number = value
        .trim_end_matches('%')
        .parse::<f32>()
        .map_err(|_| format!("{label} must be numeric"))?;
    if !number.is_finite() || !(0.0..=100.0).contains(&number) {
        return Err(format!("{label} must be between 0 and 100 percent"));
    }
    Ok(number / 100.0)
}

fn parse_rgb_component(value: &str) -> Result<u8, String> {
    if value.trim().ends_with('%') {
        return parse_percentage(value, "RGB channel")
            .map(|channel| (channel * 255.0).round() as u8);
    }
    value
        .parse::<u8>()
        .map_err(|_| "RGB channels must be integers from 0 to 255 or percentages".to_owned())
}

impl Default for CasColor {
    fn default() -> Self {
        Self::from_rgb(0, 0, 0)
    }
}

impl fmt::Display for CasColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

pub type Color = CasColor;

pub struct ColorFormats {
    pub hex: String,
    pub rgb: String,
    pub hsl: String,
    pub hsv: String,
    pub cmyk: String,
    pub lab: String,
    pub lch: String,
    pub luv: String,
    pub xyz: String,
    pub oklab: String,
    pub oklch: String,
    pub css_name: String,
}

impl fmt::Display for ColorFormats {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "HEX   {}", self.hex)?;
        writeln!(f, "RGB   {}", self.rgb)?;
        writeln!(f, "HSL   {}", self.hsl)?;
        writeln!(f, "HSV   {}", self.hsv)?;
        writeln!(f, "CMYK  {}", self.cmyk)?;
        writeln!(f, "Lab   {}", self.lab)?;
        writeln!(f, "LCh   {}", self.lch)?;
        writeln!(f, "Luv   {}", self.luv)?;
        writeln!(f, "XYZ   {}", self.xyz)?;
        writeln!(f, "Oklab {}", self.oklab)?;
        writeln!(f, "CSS   {}", self.css_name)?;
        write!(f, "Oklch {}", self.oklch)
    }
}

#[cfg(test)]
mod tests {
    use super::CasColor;

    #[test]
    fn short_css_names_are_not_misread_as_hex() {
        assert_eq!(
            CasColor::parse("red").map(|color| color.to_hex()),
            Ok("#FF0000".to_owned())
        );
        assert_eq!(
            CasColor::parse("tan").map(|color| color.to_hex()),
            Ok("#D2B48C".to_owned())
        );
    }

    #[test]
    fn cmyk_input_is_converted_and_out_of_range_values_are_rejected() {
        assert_eq!(
            CasColor::parse("cmyk(0%, 100%, 100%, 0%)").map(|color| color.to_hex()),
            Ok("#FF0000".to_owned())
        );
        assert!(CasColor::parse("cmyk(0%, 100%, 100%, 101%)").is_err());
        assert!(CasColor::parse("hsl(NaN, 50%, 50%)").is_err());
        assert_eq!(
            CasColor::parse("rgb(100%, 0%, 0%)").unwrap().to_hex(),
            "#FF0000"
        );
    }
}
