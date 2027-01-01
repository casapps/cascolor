use crate::image_utils::vec_to_rgba_image;
use anyhow::{anyhow, Result};
use display_info::DisplayInfo;
use image::RgbaImage;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{self as x, ConnectionExt, ImageOrder};

fn get_pixel_rgba(bytes: &[u8], offset: usize, bits_per_pixel: u8, bit_order: ImageOrder) -> Result<[u8; 4]> {
    let pixel = match bits_per_pixel {
        8 => {
            let pixel = *bytes.get(offset).ok_or_else(|| anyhow!("truncated X11 image data"))?;
            let red = f32::from(pixel >> 5) / 7.0 * 255.0;
            let green = f32::from((pixel >> 2) & 7) / 7.0 * 255.0;
            let blue = f32::from(pixel & 3) / 3.0 * 255.0;
            return Ok([red as u8, green as u8, blue as u8, 255]);
        }
        16 => {
            let pair = bytes.get(offset..offset + 2).ok_or_else(|| anyhow!("truncated X11 image data"))?;
            let pixel = if bit_order == ImageOrder::LSB_FIRST {
                u32::from(u16::from_le_bytes([pair[0], pair[1]]))
            } else {
                u32::from(u16::from_be_bytes([pair[0], pair[1]]))
            };
            let red = ((pixel >> 11) & 0x1f) as f32 / 31.0 * 255.0;
            let green = ((pixel >> 5) & 0x3f) as f32 / 63.0 * 255.0;
            let blue = (pixel & 0x1f) as f32 / 31.0 * 255.0;
            return Ok([red as u8, green as u8, blue as u8, 255]);
        }
        24 => {
            let triple = bytes.get(offset..offset + 3).ok_or_else(|| anyhow!("truncated X11 image data"))?;
            if bit_order == ImageOrder::LSB_FIRST {
                u32::from(triple[0]) | (u32::from(triple[1]) << 8) | (u32::from(triple[2]) << 16)
            } else {
                u32::from(triple[0]) << 16 | (u32::from(triple[1]) << 8) | u32::from(triple[2])
            }
        }
        32 => {
            let word = bytes.get(offset..offset + 4).ok_or_else(|| anyhow!("truncated X11 image data"))?;
            if bit_order == ImageOrder::LSB_FIRST {
                u32::from_le_bytes([word[0], word[1], word[2], word[3]])
            } else {
                u32::from_be_bytes([word[0], word[1], word[2], word[3]])
            }
        }
        depth => return Err(anyhow!("unsupported X11 image depth {depth}")),
    };

    let red = ((pixel >> 16) & 0xff) as u8;
    let green = ((pixel >> 8) & 0xff) as u8;
    let blue = (pixel & 0xff) as u8;
    Ok([red, green, blue, 255])
}

fn capture(x: i32, y: i32, width: u32, height: u32) -> Result<RgbaImage> {
    let (connection, screen_index) = x11rb::connect(None)?;
    let setup = connection.setup();
    let screen = setup
        .roots
        .get(screen_index)
        .ok_or_else(|| anyhow!("X11 screen was not found"))?;
    let width = u16::try_from(width).map_err(|_| anyhow!("X11 capture width exceeds protocol limit"))?;
    let height = u16::try_from(height).map_err(|_| anyhow!("X11 capture height exceeds protocol limit"))?;
    let image = connection
        .get_image(
            x::ImageFormat::Z_PIXMAP,
            screen.root,
            i16::try_from(x).map_err(|_| anyhow!("X11 capture x coordinate exceeds protocol limit"))?,
            i16::try_from(y).map_err(|_| anyhow!("X11 capture y coordinate exceeds protocol limit"))?,
            width,
            height,
            u32::MAX,
        )?
        .reply()?;
    let format = setup
        .pixmap_formats
        .iter()
        .find(|format| format.depth == image.depth)
        .ok_or_else(|| anyhow!("X11 pixmap format was not found"))?;
    let bytes_per_pixel = usize::from(format.bits_per_pixel).div_ceil(8);
    let row_size = usize::from(width) * bytes_per_pixel;
    let stride = row_size.div_ceil(usize::from(format.scanline_pad) / 8)
        * (usize::from(format.scanline_pad) / 8);
    let mut rgba = Vec::with_capacity(usize::from(width) * usize::from(height) * 4);
    for row in 0..usize::from(height) {
        for column in 0..usize::from(width) {
            let offset = row * stride + column * bytes_per_pixel;
            rgba.extend_from_slice(&get_pixel_rgba(
                &image.data,
                offset,
                format.bits_per_pixel,
                setup.image_byte_order,
            )?);
        }
    }
    vec_to_rgba_image(u32::from(width), u32::from(height), rgba)
}

pub fn xorg_capture_screen(display_info: &DisplayInfo) -> Result<RgbaImage> {
    capture(
        (display_info.x as f32 * display_info.scale_factor) as i32,
        (display_info.y as f32 * display_info.scale_factor) as i32,
        (display_info.width as f32 * display_info.scale_factor) as u32,
        (display_info.height as f32 * display_info.scale_factor) as u32,
    )
}

pub fn xorg_capture_screen_area(
    display_info: &DisplayInfo,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
) -> Result<RgbaImage> {
    capture(
        ((x + display_info.x) as f32 * display_info.scale_factor) as i32,
        ((y + display_info.y) as f32 * display_info.scale_factor) as i32,
        (width as f32 * display_info.scale_factor) as u32,
        (height as f32 * display_info.scale_factor) as u32,
    )
}
