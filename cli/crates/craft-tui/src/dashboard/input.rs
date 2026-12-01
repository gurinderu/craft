//! Keyboard gestures and bounded, read-only report viewing.

use std::io::Read;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::state::{Browser, Mode, safe_text};

pub(super) fn key(b: &mut Browser, key: KeyEvent) -> bool {
    if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
        return true;
    }
    if b.searching {
        match key.code {
            KeyCode::Esc | KeyCode::Enter => b.searching = false,
            KeyCode::Backspace => {
                b.query.pop();
            }
            KeyCode::Char(c) => b.query.push(c),
            KeyCode::Left
            | KeyCode::Right
            | KeyCode::Up
            | KeyCode::Down
            | KeyCode::Home
            | KeyCode::End
            | KeyCode::PageUp
            | KeyCode::PageDown
            | KeyCode::Tab
            | KeyCode::BackTab
            | KeyCode::Delete
            | KeyCode::Insert
            | KeyCode::F(_)
            | KeyCode::Null
            | KeyCode::CapsLock
            | KeyCode::ScrollLock
            | KeyCode::NumLock
            | KeyCode::PrintScreen
            | KeyCode::Pause
            | KeyCode::Menu
            | KeyCode::KeypadBegin
            | KeyCode::Media(_)
            | KeyCode::Modifier(_) => {}
        }
        b.reselect();
        return false;
    }
    action(b, key.code)
}

fn action(b: &mut Browser, code: KeyCode) -> bool {
    match code {
        KeyCode::Char('q') => return true,
        KeyCode::Char('/') => b.searching = true,
        KeyCode::Char(']') => b.history_page = b.history_page.saturating_add(1),
        KeyCode::Char('[') => b.history_page = b.history_page.saturating_sub(1),
        KeyCode::Esc => {
            b.report_text = None;
            b.details = false;
            b.query.clear();
        }
        KeyCode::Tab => {
            b.mode = match b.mode {
                Mode::Active => Mode::History,
                Mode::History => Mode::All,
                Mode::All => Mode::Active,
            };
            b.reselect();
        }
        KeyCode::Down | KeyCode::Char('j') => move_selection(b, true),
        KeyCode::Up | KeyCode::Char('k') => move_selection(b, false),
        KeyCode::Left | KeyCode::Char('h') => expand(b, false),
        KeyCode::Right | KeyCode::Char('l') => expand(b, true),
        KeyCode::Enter => {
            b.details = !b.details;
            b.report_text = None;
            b.detail_scroll = 0;
        }
        KeyCode::Char('r') => report(b),
        KeyCode::PageDown => b.detail_scroll = b.detail_scroll.saturating_add(10),
        KeyCode::PageUp => b.detail_scroll = b.detail_scroll.saturating_sub(10),
        KeyCode::Backspace
        | KeyCode::Home
        | KeyCode::End
        | KeyCode::BackTab
        | KeyCode::Delete
        | KeyCode::Insert
        | KeyCode::F(_)
        | KeyCode::Char(_)
        | KeyCode::Null
        | KeyCode::CapsLock
        | KeyCode::ScrollLock
        | KeyCode::NumLock
        | KeyCode::PrintScreen
        | KeyCode::Pause
        | KeyCode::Menu
        | KeyCode::KeypadBegin
        | KeyCode::Media(_)
        | KeyCode::Modifier(_) => {}
    }
    false
}

fn move_selection(b: &mut Browser, down: bool) {
    let rows = b.rows();
    let at = rows
        .iter()
        .position(|r| Some(&r.node.key) == b.selected.as_ref())
        .unwrap_or(0);
    let next = if down {
        at.saturating_add(1).min(rows.len().saturating_sub(1))
    } else {
        at.saturating_sub(1)
    };
    b.selected = rows.get(next).map(|r| r.node.key.clone());
    b.report_text = None;
    b.detail_scroll = 0;
}

fn expand(b: &mut Browser, open: bool) {
    let rows = b.rows();
    let Some(row) = rows
        .iter()
        .find(|r| Some(&r.node.key) == b.selected.as_ref())
    else {
        return;
    };
    if open {
        b.collapsed.remove(&row.node.key);
    } else if !row.node.children.is_empty() && row.expanded {
        b.collapsed.insert(row.node.key.clone());
    } else {
        b.selected.clone_from(&row.parent);
    }
}

fn report(b: &mut Browser) {
    let rows = b.rows();
    let Some(path) = rows
        .iter()
        .find(|r| Some(&r.node.key) == b.selected.as_ref())
        .and_then(|r| r.node.report.as_ref())
    else {
        b.warning = "No report recorded for this row".into();
        return;
    };
    let result = std::fs::metadata(path).and_then(|meta| {
        if !meta.is_file() {
            return Err(std::io::Error::other("report is not a regular file"));
        }
        let mut text = String::new();
        std::fs::File::open(path)?
            .take(2 * 1024 * 1024 + 1)
            .read_to_string(&mut text)?;
        if text.len() > 2 * 1024 * 1024 {
            return Err(std::io::Error::other(
                "report exceeds 2 MiB; open it by its path",
            ));
        }
        Ok(safe_text(&text))
    });
    match result {
        Ok(text) => {
            b.report_text = Some(text);
            b.details = true;
            b.detail_scroll = 0;
        }
        Err(e) => b.warning = format!("{}: {e}", path.display()),
    }
}
