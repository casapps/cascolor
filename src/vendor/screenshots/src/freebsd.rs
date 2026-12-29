use anyhow::Result;
use display_info::DisplayInfo;
use image::RgbaImage;
use libwayshot::region::{Position, Region};
use libwayshot::{LogicalRegion, Size, WayshotConnection};
use std::env::var_os;

#[path = "linux/xorg.rs"]
mod xorg;

fn wayland_detect() -> bool {
    var_os("WAYLAND_DISPLAY").is_some()
}

fn wayland_capture(x: i32, y: i32, width: u32, height: u32) -> Result<RgbaImage> {
    let connection = WayshotConnection::new()?;
    let image = connection
        .screenshot(
            LogicalRegion {
                inner: Region {
                    position: Position { x, y },
                    size: Size { width, height },
                },
            },
            false,
        )?
        .to_rgba8();
    let (width, height) = image.dimensions();
    RgbaImage::from_raw(width, height, image.into_raw())
        .ok_or_else(|| anyhow::anyhow!("could not convert Wayland capture to an RGBA image"))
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
