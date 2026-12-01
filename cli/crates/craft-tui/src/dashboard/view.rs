//! Two renderers of the same browser rows: plain Unicode and ratatui.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::style::{Color, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, List, ListItem, ListState, Paragraph, Wrap};

use super::state::{Browser, Row, safe_text};

fn label(row: &Row) -> String {
    let branch = if row.node.children.is_empty() {
        "·"
    } else if row.expanded {
        "▾"
    } else {
        "▸"
    };
    format!(
        "{}{} {}",
        "  ".repeat(row.depth),
        branch,
        safe_text(&row.node.label).replace('\n', " ")
    )
}

/// Textual tree, without colors or terminal controls, suitable for a pipe.
#[must_use]
pub fn plain(browser: &Browser) -> String {
    let rows = browser.rows();
    if rows.is_empty() {
        return "No matching runs.\n".into();
    }
    let mut text = rows.iter().map(label).collect::<Vec<_>>().join("\n");
    text.push('\n');
    text
}

/// Draw the selected mode and optional details. Selection is keyed by identity, not row index.
pub fn draw(frame: &mut Frame<'_>, browser: &mut Browser) {
    let [header, body, footer] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Min(1),
        Constraint::Length(3),
    ])
    .areas(frame.area());
    let title = format!(
        " craft runs · {}  /{}{}\n {}",
        browser.mode.name(),
        browser.query,
        if browser.searching { "▏" } else { "" },
        browser.data.history_note
    );
    frame.render_widget(Paragraph::new(safe_text(&title)), header);
    let areas = if browser.details {
        Layout::horizontal([Constraint::Percentage(55), Constraint::Percentage(45)]).split(body)
    } else {
        Layout::horizontal([Constraint::Percentage(100)]).split(body)
    };
    let rows = browser.rows();
    let selected = rows
        .iter()
        .position(|r| Some(&r.node.key) == browser.selected.as_ref());
    let items: Vec<_> = rows
        .iter()
        .map(|r| ListItem::new(label(r)).style(color(&r.node.status)))
        .collect();
    let list = List::new(items)
        .block(Block::bordered().title(" Projects → runs → executions → phases → attempts "))
        .highlight_style(Style::new().bg(Color::DarkGray))
        .highlight_symbol("› ");
    let mut state = ListState::default()
        .with_selected(selected)
        .with_offset(browser.offset);
    if let Some(area) = areas.first() {
        frame.render_stateful_widget(list, *area, &mut state);
    }
    browser.offset = state.offset();
    if let Some(area) = areas.get(1) {
        let detail = browser
            .report_text
            .as_deref()
            .or_else(|| {
                selected
                    .and_then(|i| rows.get(i))
                    .map(|r| r.node.detail.as_str())
            })
            .unwrap_or("Select a row");
        frame.render_widget(
            Paragraph::new(safe_text(detail))
                .block(Block::bordered().title(" Details · r report · PgUp/PgDn scroll "))
                .wrap(Wrap { trim: false })
                .scroll((browser.detail_scroll, 0)),
            *area,
        );
    }
    let message = if rows.is_empty() && browser.warning.is_empty() {
        "No matching runs — Tab switches Active / History / All"
    } else {
        &browser.warning
    };
    let help = vec![
        Line::from(
            " ↑↓/jk select · ←→/hl fold · Enter details · Tab view · / search · [] history page · q close",
        ),
        Line::from(safe_text(message)),
    ];
    frame.render_widget(Paragraph::new(help), footer);
}

fn color(status: &str) -> Style {
    Style::new().fg(match status {
        "running" | "starting" => Color::Yellow,
        "finished" | "done" => Color::Green,
        "failed" | "interrupted" => Color::Red,
        "unknown" => Color::Magenta,
        _ => Color::Reset,
    })
}

#[cfg(test)]
mod tests;
