use cascolor::color::CasColor;

#[test]
fn parses_and_formats_short_and_full_hex() {
    assert_eq!(CasColor::from_hex("#F53").unwrap().to_hex(), "#FF5533");
    assert_eq!(CasColor::parse("FF5733").unwrap().to_hex(), "#FF5733");
    assert!(CasColor::from_hex("#12345").is_err());
    assert!(CasColor::from_hex("#ZZZZZZ").is_err());
}

#[test]
fn parses_rgb_hsl_and_hsv_values() {
    assert_eq!(
        CasColor::parse("rgb(255, 87, 51)").unwrap().to_hex(),
        "#FF5733"
    );
    assert_eq!(
        CasColor::parse("hsl(10, 100%, 60%)").unwrap().to_hex(),
        "#FF5533"
    );
    assert_eq!(
        CasColor::parse("hsv(10, 80%, 100%)").unwrap().to_hex(),
        "#FF5533"
    );
}

#[test]
fn parses_css_named_colors_and_modern_css_syntax() {
    let named = CasColor::parse("rebeccapurple").unwrap();
    assert_eq!(named.to_hex(), "#663399");
    assert_eq!(CasColor::parse("rgb(255 0 0)").unwrap().to_hex(), "#FF0000");
    assert_eq!(CasColor::from_rgb(255, 0, 0).css_name(), Some("red"));
}

#[test]
fn rgb_hsl_round_trip_stays_within_quantization_error() {
    let original = CasColor::from_rgb(200, 100, 50);
    let (h, s, l) = original.to_hsl();
    let round_trip = CasColor::from_hsl(h, s, l).to_rgb();
    let source = original.to_rgb();
    assert!((source.0 as i16 - round_trip.0 as i16).abs() <= 1);
    assert!((source.1 as i16 - round_trip.1 as i16).abs() <= 1);
    assert!((source.2 as i16 - round_trip.2 as i16).abs() <= 1);
}

#[test]
fn generates_every_declared_color_format() {
    let formats = CasColor::from_hex("#FF5733").unwrap().to_all_formats();
    assert_eq!(formats.hex, "#FF5733");
    assert!(formats.rgb.starts_with("rgb("));
    assert!(formats.hsl.starts_with("hsl("));
    assert!(formats.hsv.starts_with("hsv("));
    assert!(formats.cmyk.starts_with("cmyk("));
    assert!(formats.lab.starts_with("lab("));
    assert!(formats.lch.starts_with("lch("));
    assert!(formats.luv.starts_with("luv("));
    assert!(formats.xyz.starts_with("xyz("));
    assert!(formats.oklab.starts_with("oklab("));
    assert!(formats.oklch.starts_with("oklch("));
}

#[test]
fn black_and_white_convert_without_nan() {
    let black = CasColor::from_rgb(0, 0, 0);
    assert_eq!(black.to_cmyk(), (0.0, 0.0, 0.0, 1.0));
    let white = CasColor::from_rgb(255, 255, 255);
    assert!(white.to_lab().0 > 99.9);
    assert!(white.to_oklab().0 > 0.99);
}
