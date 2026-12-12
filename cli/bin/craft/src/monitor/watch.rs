//! Text watch has terminal ownership only; closing it cannot signal observed executions.

use std::io::{self, IsTerminal, Write};
use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use craft_tui::dashboard::{Browser, Mode, plain, safe_text};
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::terminal::{self, EnterAlternateScreen, LeaveAlternateScreen};
use crossterm::{cursor, execute};

use super::reader::Reader;

pub(super) fn run(reader: &mut Reader, mode: Mode) -> Result<()> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        bail!("--watch needs a terminal; omit --watch for a pipe or file");
    }
    let mut browser = Browser::new(mode);
    browser.refresh(reader.load()?.overview());
    let mut out = io::stdout().lock();
    terminal::enable_raw_mode()?;
    let _screen = Screen;
    execute!(out, EnterAlternateScreen, cursor::Hide)?;
    let mut next = Instant::now();
    loop {
        if Instant::now() >= next {
            match reader.load() {
                Ok(data) => browser.refresh(data.overview()),
                Err(e) => browser.warning = format!("refresh failed (previous data): {e}"),
            }
            execute!(
                out,
                cursor::MoveTo(0, 0),
                terminal::Clear(terminal::ClearType::All)
            )?;
            let (_, height) = terminal::size()?;
            let text = plain(&browser);
            for line in text.lines().take(usize::from(height.saturating_sub(3))) {
                write!(out, "{line}\r\n")?;
            }
            write!(
                out,
                "q/Ctrl-C close viewer · craft tui for scrolling/details\r\n{}\r\n{}",
                safe_text(&browser.data.history_note),
                safe_text(&browser.warning)
            )?;
            out.flush()?;
            next = Instant::now() + Duration::from_millis(500);
        }
        if event::poll(Duration::from_millis(100))?
            && let Event::Key(key) = event::read()?
        {
            let quit = key.code == KeyCode::Char('q')
                || (key.code == KeyCode::Char('c')
                    && key.modifiers.contains(KeyModifiers::CONTROL));
            if key.kind == KeyEventKind::Press && quit {
                return Ok(());
            }
        }
    }
}

struct Screen;
impl Drop for Screen {
    fn drop(&mut self) {
        let _left = execute!(io::stdout(), cursor::Show, LeaveAlternateScreen);
        let _cooked = terminal::disable_raw_mode();
    }
}
