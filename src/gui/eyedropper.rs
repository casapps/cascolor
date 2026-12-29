use screenshots::Screen;
use std::fmt;

#[derive(Debug)]
pub enum EyedropperError {
    Capture(String),
    NoScreen,
}

impl fmt::Display for EyedropperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Capture(error) => write!(
                f,
                "{}",
                crate::i18n::render("errors.capture_failed", &[("error", error)])
            ),
            Self::NoScreen => f.write_str(crate::i18n::text("errors.capture_no_screen")),
        }
    }
}

impl std::error::Error for EyedropperError {}

pub struct CapturedScreen {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}

pub fn capture_screen() -> Result<CapturedScreen, EyedropperError> {
    let screen = Screen::all()
        .map_err(|error| EyedropperError::Capture(error.to_string()))?
        .into_iter()
        .next()
        .ok_or(EyedropperError::NoScreen)?;
    let image = screen
        .capture()
        .map_err(|error| EyedropperError::Capture(error.to_string()))?;
    Ok(CapturedScreen {
        width: image.width() as usize,
        height: image.height() as usize,
        pixels: image.into_raw(),
    })
}
