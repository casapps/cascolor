mod app;
mod ui;

pub use app::TuiApp;

use crossterm::{
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{Terminal, backend::CrosstermBackend};
use std::fmt;
use std::io;

use crate::config::Config;

#[derive(Debug)]
pub enum TuiError {
    IoError(io::Error),
    TerminalError(String),
    AppError(String),
}

impl fmt::Display for TuiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TuiError::IoError(error) => write!(
                f,
                "{}",
                crate::i18n::render("errors.tui_io", &[("error", &error.to_string())])
            ),
            TuiError::TerminalError(message) => write!(
                f,
                "{}",
                crate::i18n::render("errors.tui_terminal", &[("error", message)])
            ),
            TuiError::AppError(message) => write!(
                f,
                "{}",
                crate::i18n::render("errors.tui_application", &[("error", message)])
            ),
        }
    }
}

impl std::error::Error for TuiError {}

impl From<io::Error> for TuiError {
    fn from(e: io::Error) -> Self {
        TuiError::IoError(e)
    }
}

pub fn run(config: Config) -> Result<(), TuiError> {
    // Setup terminal
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // Create app
    let mut app = TuiApp::new(config);
    let res = app.run(&mut terminal);

    // Restore terminal (always restore, even on error)
    let cleanup_result = cleanup_terminal(&mut terminal);

    // Return app result first, then cleanup errors
    res?;
    cleanup_result?;

    Ok(())
}

fn cleanup_terminal(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>) -> Result<(), TuiError> {
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    Ok(())
}
