use super::*;
use crate::dashboard::{draw, input, plain};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

fn run(id: &str, live: bool) -> Node {
    Node {
        key: id.into(),
        label: format!("run {id}"),
        live,
        children: vec![Node {
            key: format!("{id}/task"),
            label: "agent=review-task model=unknown requested=provider/model".into(),
            ..Node::default()
        }],
        ..Node::default()
    }
}
fn data(runs: Vec<Node>) -> Overview {
    Overview {
        projects: vec![Node {
            key: "project".into(),
            label: "/project".into(),
            children: runs,
            ..Node::default()
        }],
        ..Overview::default()
    }
}

#[test]
fn selection_survives_reordering_and_expansion_survives_refresh() {
    let mut b = Browser::new(Mode::All);
    b.refresh(data(vec![run("a", true), run("b", false)]));
    b.selected = Some("b".into());
    b.collapsed.insert("b".into());
    b.refresh(data(vec![run("b", false), run("a", true)]));
    assert_eq!(b.selected.as_deref(), Some("b"));
    assert!(!b.rows().iter().any(|r| r.node.key == "b/task"));
    assert!(b.rows().iter().any(|r| r.node.key == "a/task"));
}

#[test]
fn mode_and_search_keep_parents_of_matching_agents() {
    let mut b = Browser::new(Mode::Active);
    b.refresh(data(vec![run("a", true), run("b", false)]));
    assert!(!plain(&b).contains("run b"));
    assert!(!input::key(
        &mut b,
        KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE)
    ));
    assert!(plain(&b).contains("run b"));
    assert!(!plain(&b).contains("run a"));
    b.query = "provider/model".into();
    assert!(plain(&b).contains("/project"));
    b.query = "nonexistent".into();
    assert_eq!(plain(&b), "No matching runs.\n");
}

#[test]
fn quit_only_returns_a_view_exit_and_search_can_contain_q() {
    let mut b = Browser::default();
    assert!(!input::key(
        &mut b,
        KeyEvent::new(KeyCode::Char('/'), KeyModifiers::NONE)
    ));
    assert!(!input::key(
        &mut b,
        KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE)
    ));
    assert_eq!(b.query, "q");
    assert!(input::key(
        &mut b,
        KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)
    ));
    assert!(!input::key(
        &mut b,
        KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)
    ));
    assert!(input::key(
        &mut b,
        KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE)
    ));
}

#[test]
fn small_terminal_renders_and_untrusted_controls_are_not_executed() {
    let mut b = Browser::new(Mode::All);
    let mut r = run("a", true);
    r.label = "run\x1b[2J hostile".into();
    b.refresh(data(vec![r]));
    assert!(!plain(&b).contains('\x1b'));
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(30, 8)).unwrap();
    terminal.draw(|f| draw(f, &mut b)).unwrap();
    let screen: String = terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(ratatui::buffer::Cell::symbol)
        .collect();
    assert!(screen.contains("craft runs"));
    assert!(!screen.contains('\x1b'));
}

#[test]
fn history_pages_are_bounded_and_search_does_not_turn_them() {
    let mut b = Browser::default();
    for (key, expected) in [('[', 0), (']', 1), (']', 2), ('[', 1)] {
        input::key(
            &mut b,
            KeyEvent::new(KeyCode::Char(key), KeyModifiers::NONE),
        );
        assert_eq!(b.history_page, expected);
    }
    b.searching = true;
    input::key(
        &mut b,
        KeyEvent::new(KeyCode::Char(']'), KeyModifiers::NONE),
    );
    assert_eq!(b.history_page, 1);
    assert_eq!(b.query, "]");
}
