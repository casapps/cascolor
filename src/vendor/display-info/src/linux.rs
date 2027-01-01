use crate::DisplayInfo;
use anyhow::{anyhow, Result};
use std::str;
use x11rb::connection::Connection;
use x11rb::protocol::randr::{self, ConnectionExt as RandrConnectionExt, ModeFlag, Rotation};
use x11rb::protocol::xproto::{self as x, ConnectionExt as XConnectionExt};

pub type ScreenRawHandle = u32;

fn scale_factor<C: Connection + XConnectionExt>(connection: &C, root: x::Window) -> Result<f32> {
    let bytes = connection
        .get_property(
            false,
            root,
            x::AtomEnum::RESOURCE_MANAGER,
            x::AtomEnum::STRING,
            0,
            60,
        )?
        .reply()?
        .value;
    let resources = str::from_utf8(&bytes)?;
    let dpi = resources
        .lines()
        .find_map(|line| line.trim_start().strip_prefix("Xft.dpi:").map(str::trim))
        .and_then(|value| value.parse::<f32>().ok())
        .filter(|dpi| *dpi > 0.0)
        .unwrap_or(96.0);
    Ok(dpi / 96.0)
}

fn refresh_rate(mode: Option<&randr::ModeInfo>) -> f32 {
    let Some(mode) = mode else {
        return 0.0;
    };
    let mut vertical_total = f32::from(mode.vtotal);
    if mode.mode_flags.contains(ModeFlag::DOUBLE_SCAN) {
        vertical_total *= 2.0;
    }
    if mode.mode_flags.contains(ModeFlag::INTERLACE) {
        vertical_total /= 2.0;
    }
    let horizontal_total = f32::from(mode.htotal);
    if vertical_total > 0.0 && horizontal_total > 0.0 {
        mode.dot_clock as f32 / (vertical_total * horizontal_total)
    } else {
        0.0
    }
}

fn rotation_and_frequency<C: Connection + RandrConnectionExt>(
    connection: &C,
    output: randr::Output,
    modes: &[randr::ModeInfo],
) -> Result<(f32, f32)> {
    let output_info = connection
        .randr_get_output_info(output, 0)?
        .reply()?;
    if output_info.crtc == 0 {
        return Ok((0.0, 0.0));
    }
    let crtc = connection
        .randr_get_crtc_info(output_info.crtc, 0)?
        .reply()?;
    let rotation = if crtc.rotation.contains(Rotation::ROTATE90) {
        90.0
    } else if crtc.rotation.contains(Rotation::ROTATE180) {
        180.0
    } else if crtc.rotation.contains(Rotation::ROTATE270) {
        270.0
    } else {
        0.0
    };
    let mode = modes.iter().find(|mode| mode.id == crtc.mode);
    Ok((rotation, refresh_rate(mode)))
}

fn from_monitor<C: Connection + RandrConnectionExt>(
    connection: &C,
    monitor: &randr::MonitorInfo,
    modes: &[randr::ModeInfo],
    scale: f32,
) -> Result<DisplayInfo> {
    let output = *monitor
        .outputs
        .first()
        .ok_or_else(|| anyhow!("X11 monitor has no output"))?;
    let (rotation, frequency) = rotation_and_frequency(connection, output, modes)?;
    Ok(DisplayInfo {
        id: output,
        raw_handle: output,
        x: (f32::from(monitor.x) / scale) as i32,
        y: (f32::from(monitor.y) / scale) as i32,
        width: (f32::from(monitor.width) / scale) as u32,
        height: (f32::from(monitor.height) / scale) as u32,
        rotation,
        scale_factor: scale,
        frequency,
        is_primary: monitor.primary,
    })
}

pub fn get_all() -> Result<Vec<DisplayInfo>> {
    let (connection, screen_index) = x11rb::connect(None)?;
    let screen = connection
        .setup()
        .roots
        .get(screen_index)
        .ok_or_else(|| anyhow!("X11 screen was not found"))?;
    let root = screen.root;
    let scale = scale_factor(&connection, root).unwrap_or(1.0);
    let monitors = connection
        .randr_get_monitors(root, true)?
        .reply()?
        .monitors;
    let modes = connection
        .randr_get_screen_resources_current(root)?
        .reply()?
        .modes;
    monitors
        .iter()
        .map(|monitor| from_monitor(&connection, monitor, &modes, scale))
        .collect()
}

pub fn get_from_point(x: i32, y: i32) -> Result<DisplayInfo> {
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
