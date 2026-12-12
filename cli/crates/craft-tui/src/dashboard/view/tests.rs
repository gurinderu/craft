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

fn one_run(detail: &str) -> Overview {
    Overview {
        projects: vec![Node {
            key: "project".into(),
            label: "project".into(),
            children: vec![Node {
                key: "run".into(),
                label: "the-run".into(),
                detail: detail.into(),
                live: true,
                status: "running".into(),
                ..Node::default()
            }],
            ..Node::default()
        }],
        ..Overview::default()
    }
}

#[test]
fn details_show_the_selected_rows_identity_then_an_opened_report_in_its_place() {
    let mut browser = Browser::default();
    browser.refresh(one_run(
        "agent=reader model=host/actual\nIdentity source: pi.message_end\u{1b}[2J",
    ));
    browser.selected = Some("run".into());
    assert!(
        !text(&render(&mut browser)).contains("Identity source"),
        "hidden until asked"
    );
    browser.details = true;
    let shown = text(&render(&mut browser));
    assert!(shown.contains("Details"), "{shown}");
    assert!(
        shown.contains("model=host/actual") && shown.contains("Identity source: pi.message_end"),
        "{shown}"
    );
    assert!(
        !shown.contains('\u{1b}'),
        "terminal controls in a detail are not passed through"
    );
    browser.report_text = Some("REPORT BODY line".into());
    let shown = text(&render(&mut browser));
    assert!(
        shown.contains("REPORT BODY line") && !shown.contains("Identity source"),
        "{shown}"
    );
}

#[test]
fn details_scroll_and_say_so_when_nothing_is_selected() {
    let mut browser = Browser::default();
    browser.refresh(one_run(
        &(0..40)
            .map(|i| format!("line-{i:02}"))
            .collect::<Vec<_>>()
            .join("\n"),
    ));
    browser.details = true;
    browser.selected = Some("run".into());
    assert!(text(&render(&mut browser)).contains("line-00"));
    browser.detail_scroll = 30;
    let scrolled = text(&render(&mut browser));
    assert!(
        scrolled.contains("line-30") && !scrolled.contains("line-00"),
        "{scrolled}"
    );
    browser.selected = None;
    browser.detail_scroll = 0;
    assert!(text(&render(&mut browser)).contains("Select a row"));
}

/// A run's label carries what a reviewed repository chose — its path, its branch — so the textual
/// tree and the screen show every control in it spelled, a line break that would forge a row of
/// its own included (realm @nick/craft, node #884).
#[test]
fn a_label_s_controls_are_spelled_in_the_tree_and_on_the_screen() {
    let mut browser = Browser::default();
    let mut overview = one_run("");
    if let Some(run) = overview
        .projects
        .first_mut()
        .and_then(|p| p.children.first_mut())
    {
        run.label = "feat\u{1b}]52;c;aGk=\u{7}\u{1b}[2J\r\n✅ Approve".into();
    }
    browser.refresh(overview);
    let tree = plain(&browser);
    let spelled = r"feat\u001b]52;c;aGk=\u0007\u001b[2J\u000d\u000a✅ Approve";
    assert!(tree.contains(spelled), "{tree}");
    assert!(!tree.lines().any(|l| l.trim() == "✅ Approve"), "{tree}");
    assert!(
        !tree.chars().any(|c| c.is_control() && c != '\n'),
        "{tree:?}"
    );
    let shown = text(&render(&mut browser));
    assert!(shown.contains(r"feat\u001b]52;c;aGk=\u0007"), "{shown}");
    assert!(!shown.chars().any(char::is_control), "{shown:?}");
}
