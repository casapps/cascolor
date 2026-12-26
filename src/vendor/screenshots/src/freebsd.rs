use anyhow::Result;
use display_info::DisplayInfo;
use image::RgbaImage;
use libwayshot::{CaptureRegion, WayshotConnection};
use std::env::var_os;

#[path = "linux/xorg.rs"]
mod xorg;

fn wayland_detect() -> bool {
    var_os("WAYLAND_DISPLAY").is_some()
}

fn wayland_capture(x: i32, y: i32, width: u32, height: u32) -> Result<RgbaImage> {
    let connection = WayshotConnection::new()?;
    connection
        .screenshot(
            CaptureRegion {
                x_coordinate: x,
                y_coordinate: y,
                width: width as i32,
                height: height as i32,
            },
            false,
        )
        .map_err(Into::into)
}

pub fn capture_screen(display_info: &DisplayInfo) -> Result<RgbaImage> {
    if wayland_detect() {
        wayland_capture(
            display_info.x,
            display_info.y,
            display_info.width,
            display_info.height,
        )
    } else {
        xorg::xorg_capture_screen(display_info)
    }
}

pub fn capture_screen_area(
    display_info: &DisplayInfo,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
) -> Result<RgbaImage> {
    if wayland_detect() {
        wayland_capture(display_info.x + x, display_info.y + y, width, height)
    } else {
        xorg::xorg_capture_screen_area(display_info, x, y, width, height)
    }
}
