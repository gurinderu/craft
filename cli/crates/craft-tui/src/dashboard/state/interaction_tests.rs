use super::*;
use crate::dashboard::input;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

fn press(browser: &mut Browser, code: KeyCode) -> bool {
    input::key(browser, KeyEvent::new(code, KeyModifiers::NONE))
}

fn browser() -> Browser {
    let mut b = Browser::new(Mode::All);
    b.refresh(Overview {
        projects: vec![Node {
            key: "p".into(),
            label: "project".into(),
            children: vec![Node {
                key: "r".into(),
                label: "run".into(),
                live: true,
                children: vec![Node {
                    key: "a".into(),
                    label: "agent".into(),
                    ..Node::default()
                }],
                ..Node::default()
            }],
            ..Node::default()
        }],
        ..Overview::default()
    });
    b
}

#[test]
fn navigation_and_refresh_follow_identity_with_parent_folding() {
    let mut b = browser();
    assert_eq!(b.selected.as_deref(), Some("p"));
    assert_eq!(b.rows().last().unwrap().depth, 2);
    press(&mut b, KeyCode::Up);
    assert_eq!(b.selected.as_deref(), Some("p"));
    press(&mut b, KeyCode::Down);
    assert_eq!(b.selected.as_deref(), Some("r"));
    press(&mut b, KeyCode::Enter);
    assert!(b.details);
    press(&mut b, KeyCode::Enter);
    assert!(!b.details);
    press(&mut b, KeyCode::Left);
    assert_eq!(b.rows().len(), 2);
    assert_eq!(b.selected.as_deref(), Some("r"));
    press(&mut b, KeyCode::Right);
    assert_eq!(b.rows().len(), 3);
    press(&mut b, KeyCode::Down);
    press(&mut b, KeyCode::Down);
    assert_eq!(b.selected.as_deref(), Some("a"));
    press(&mut b, KeyCode::Left);
    assert_eq!(b.selected.as_deref(), Some("r"));
    b.refresh(Overview::default());
    assert_eq!(b.selected, None);
}

#[test]
fn search_reads_labels_details_and_children_and_preserves_multiline_text() {
    let mut b = browser();
    for query in ["run", "agent", "RUN"] {
        b.query = query.into();
        assert_eq!(b.rows().len(), 3);
    }
    assert_eq!(
        safe_text("normal\nnext\ttab\x1b]52;c;aGk=\x07\r\u{202e}"),
        r"normal
next\u0009tab\u001b]52;c;aGk=\u0007\u000d\u202e"
    );
    assert!(!press(&mut b, KeyCode::Char('c')), "plain c does not quit");
}

#[test]
fn reports_open_only_bounded_regular_files_and_escape_closes_details() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("report.md");
    std::fs::write(&path, "saved\nreport").unwrap();
    let mut b = browser();
    b.data.projects.first_mut().unwrap().report = Some(path.clone());
    press(&mut b, KeyCode::Char('r'));
    assert_eq!(b.report_text.as_deref(), Some("saved\nreport"));
    assert!(b.details);
    press(&mut b, KeyCode::Esc);
    assert_eq!(b.report_text, None);
    assert!(!b.details);
    std::fs::write(&path, "x".repeat(2 * 1024 * 1024)).unwrap();
    press(&mut b, KeyCode::Char('r'));
    assert_eq!(b.report_text.as_ref().unwrap().len(), 2 * 1024 * 1024);
    press(&mut b, KeyCode::Esc);
    std::fs::write(&path, "x".repeat(2 * 1024 * 1024 + 1)).unwrap();
    press(&mut b, KeyCode::Char('r'));
    assert!(b.warning.contains("exceeds 2 MiB"));
    assert_eq!(b.report_text, None);
    b.data.projects.first_mut().unwrap().report = Some(d.path().to_path_buf());
    press(&mut b, KeyCode::Char('r'));
    assert!(b.warning.contains("not a regular file"));
}
