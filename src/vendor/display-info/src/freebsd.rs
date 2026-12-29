use crate::DisplayInfo;
use anyhow::{anyhow, Result};
use libwayshot::WayshotConnection;
use std::env::var_os;
use xcb::{randr::Output, Xid};

#[path = "linux.rs"]
mod x11;
pub use x11::ScreenRawHandle;

fn wayland_detect() -> bool {
    var_os("WAYLAND_DISPLAY").is_some()
}

fn get_wayland_outputs() -> Result<Vec<DisplayInfo>> {
    let connection = WayshotConnection::new()?;
    Ok(connection
        .get_all_outputs()
        .into_iter()
        .enumerate()
        .map(|(index, output)| DisplayInfo {
            id: index as u32 + 1,
            raw_handle: Output::none(),
            x: output.logical_region.inner.position.x,
            y: output.logical_region.inner.position.y,
            width: output.logical_region.inner.size.width,
            height: output.logical_region.inner.size.height,
            rotation: 0.0,
            scale_factor: 1.0,
            frequency: 0.0,
            is_primary: index == 0,
        })
        .collect())
}

pub fn get_all() -> Result<Vec<DisplayInfo>> {
    if wayland_detect() {
        get_wayland_outputs()
    } else {
        x11::get_all()
    }
}

pub fn get_from_point(x: i32, y: i32) -> Result<DisplayInfo> {
    if !wayland_detect() {
        return x11::get_from_point(x, y);
    }
    get_all()?
        .into_iter()
        .find(|display| {
            x >= display.x
                && x < display.x + display.width as i32
                && y >= display.y
                && y < display.y + display.height as i32
        })
        .ok_or_else(|| anyhow!("Get display info failed"))
}
