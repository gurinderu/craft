use super::*;
use crate::dashboard::{Mode, Node, Overview};
use ratatui::{Terminal, backend::TestBackend, buffer::Buffer};

fn render(browser: &mut Browser) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(130, 18)).unwrap();
    terminal.draw(|frame| draw(frame, browser)).unwrap();
    terminal.backend().buffer().clone()
}

fn text(buffer: &Buffer) -> String {
    buffer
        .content()
        .iter()
        .map(ratatui::buffer::Cell::symbol)
        .collect()
}

#[test]
fn unreadable_only_snapshot_remains_a_visible_warning_on_an_empty_screen() {
    let mut browser = Browser::default();
    browser.refresh(Overview {
        warnings: vec!["broken.json: invalid snapshot".into()],
        ..Overview::default()
    });
    assert!(text(&render(&mut browser)).contains("broken.json: invalid snapshot"));
}

#[test]
fn selected_run_and_active_filter_are_identifiable_on_screen() {
    let mut browser = Browser::default();
    browser.refresh(Overview {
        projects: vec![Node {
            key: "project".into(),
            label: "project".into(),
            children: vec![Node {
                key: "run".into(),
                label: "selected-run".into(),
                live: true,
                status: "running".into(),
                ..Node::default()
            }],
            ..Node::default()
        }],
        ..Overview::default()
    });
    browser.selected = Some("run".into());
    let buffer = render(&mut browser);
    assert!(text(&buffer).contains("craft runs · Active"));
    let row = buffer
        .content()
        .chunks(130)
        .find(|row| {
            row.iter()
                .map(ratatui::buffer::Cell::symbol)
                .collect::<String>()
                .contains("selected-run")
        })
        .unwrap();
    assert!(row.iter().any(|cell| cell.symbol() == "›"));
    assert!(
        row.iter()
            .any(|cell| cell.fg == Color::Yellow && cell.bg == Color::DarkGray)
    );
    browser.mode = Mode::History;
    let buffer = render(&mut browser);
    assert!(text(&buffer).contains("craft runs · History"));
    assert!(!text(&buffer).contains("selected-run"));
    browser.mode = Mode::All;
    assert!(text(&render(&mut browser)).contains("craft runs · All"));
}
