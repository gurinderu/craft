//! A detached run browser (realm @nick/craft, node #820). Its exit never cancels work.

mod input;
mod state;
mod view;

pub use state::{Browser, Mode, Node, Overview, Row, safe_text};
pub use view::{draw, plain};

use std::io::{self, IsTerminal};
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyEventKind};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;

/// Browse snapshots supplied by the caller. Polling reads data; it never drives execution.
///
/// # Errors
/// Refuses a non-terminal, or returns a terminal/read failure after restoring the screen.
pub fn run(mut load: impl FnMut(usize) -> io::Result<Overview>, mode: Mode) -> io::Result<()> {
    if !io::stdin().is_terminal() || !io::stderr().is_terminal() {
        return Err(io::Error::other(
            "craft tui needs a terminal; use craft runs tree",
        ));
    }
    let first = load(0)?;
    let _screen = crate::Screen::enter()?;
    let mut terminal = Terminal::new(CrosstermBackend::new(io::stderr()))?;
    let mut browser = Browser::new(mode);
    browser.refresh(first);
    let mut next = Instant::now() + Duration::from_millis(500);
    let mut page = 0;
    loop {
        terminal.draw(|f| draw(f, &mut browser))?;
        if event::poll(Duration::from_millis(100))?
            && let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
            && input::key(&mut browser, key)
        {
            return Ok(());
        }
        if Instant::now() >= next || page != browser.history_page {
            page = browser.history_page;
            match load(page) {
                Ok(data) => browser.refresh(data),
                Err(e) => browser.warning = format!("refresh failed (showing previous data): {e}"),
            }
            next = Instant::now() + Duration::from_millis(500);
        }
    }
}
