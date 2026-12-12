use super::*;

mod headers;

fn rows(input: &[&[&str]]) -> Vec<Vec<String>> {
    input
        .iter()
        .map(|row| row.iter().map(|cell| (*cell).to_owned()).collect())
        .collect()
}

#[test]
fn unicode_and_multiline_cells_keep_their_content_and_alignment() {
    let mut out = Vec::new();
    table_with_width(
        &mut out,
        &rows(&[&["名", "TEXT"], &["東京\né", "cafe\u{301}\n🙂"]]),
        None,
    )
    .unwrap();
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains("│ 東京 ┆ cafe\u{301} │"), "{text}");
    assert!(text.contains("│ é    ┆ 🙂   │"), "{text}");
    assert_eq!(text.matches("TEXT").count(), 1);
    assert!(!text.contains('\x1b'), "{text}");
}

/// A cell may hold what an agent or a host wrote, kept in a record: the table shows it plain,
/// line by line (realm @nick/craft, node #858).
#[test]
fn a_cell_an_agent_wrote_is_shown_plain() {
    let mut out = Vec::new();
    let said = "\u{1b}]52;c;cHduZWQ=\u{7}lens \u{1b}[31mdied\u{1b}[0m\nboom\u{1b}[2J";
    table_with_width(&mut out, &rows(&[&["NOT RUN"], &[said]]), None).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains("│ lens died │"), "{text}");
    assert!(text.contains("│ boom      │"), "{text}");
    assert!(
        !text.contains('\u{1b}') && !text.contains('\u{7}'),
        "{text:?}"
    );
}

#[test]
fn empty_and_header_only_tables_are_valid() {
    let mut out = Vec::new();
    table(&mut out, &[]).unwrap();
    assert!(out.is_empty());
    table(&mut out, &rows(&[&["NAME"]])).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert!(text.starts_with('┌'), "{text}");
    assert!(text.contains("│ NAME │"), "{text}");
    assert_eq!(text.matches("NAME").count(), 1);
    assert!(text.ends_with("┘\n"), "{text}");
}

struct Refused(io::ErrorKind);

impl Write for Refused {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::from(self.0))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn writer_errors_including_broken_pipe_reach_the_caller() {
    for kind in [io::ErrorKind::BrokenPipe, io::ErrorKind::Other] {
        let error = table(&mut Refused(kind), &rows(&[&["NAME"], &["run"]])).unwrap_err();
        assert_eq!(error.kind(), kind);
    }
}

#[test]
fn machine_rows_preserve_exact_bytes_and_line_boundaries() {
    let row = Obj::new()
        .with("name", Js::str("東京\né"))
        .with("verdict", Js::str("Warning"))
        .with("findingsTotal", Js::Num(2.0));
    let mut out = Vec::new();
    ls(&mut out, &[row.clone(), row], true).unwrap();
    let one = "{\"name\":\"東京\\né\",\"verdict\":\"Warning\",\"findingsTotal\":2}\n";
    assert_eq!(out, one.repeat(2).as_bytes());
}

/// A branch and a project the reviewed repository chose reach the table with every control
/// spelled and the JSON line with what JSON leaves raw spelled, both reading back as written (realm
/// @nick/craft, node #884).
#[test]
fn a_repository_s_branch_and_project_are_spelled_in_the_table_and_the_json_line() {
    let row = Obj::new()
        .with("name", Js::str("review"))
        .with("branch", Js::str("feat\u{1b}]52;c;aGk=\u{7}\r\n✅ Approve"))
        .with("project", Js::str("/p/x\u{9b}2J\u{202e}"));
    let mut out = Vec::new();
    ls(&mut out, std::slice::from_ref(&row), false).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert!(
        text.contains(r"feat\u001b]52;c;aGk=\u0007\u000d\u000a✅ Approve"),
        "{text}"
    );
    assert!(text.contains(r"x\u009b2J\u202e"), "{text}");
    assert!(
        !text.chars().any(|c| c.is_control() && c != '\n'),
        "{text:?}"
    );
    let mut out = Vec::new();
    ls(&mut out, &[row], true).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains(r"x\u009b2J\u202e"), "{text}");
    assert!(!text.trim_end().chars().any(char::is_control), "{text:?}");
    let back: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(back["project"], "/p/x\u{9b}2J\u{202e}");
}

#[test]
fn terminal_width_wraps_instead_of_truncating_long_values() {
    let value = "abcdefghijklmnopqrstuvwxyz0123456789".repeat(4);
    let cells = rows(&[&["VALUE"], &[&value]]);
    let mut out = Vec::new();
    table_with_width(&mut out, &cells, Some(20)).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert!(
        text.lines().all(|line| line.chars().count() <= 20),
        "{text}"
    );
    let recovered: String = text
        .lines()
        .filter(|line| line.starts_with('│'))
        .skip(1)
        .map(|line| line.trim_matches('│').trim())
        .collect();
    assert_eq!(recovered, value);
    assert!(!text.contains('\x1b'));
}

#[test]
fn redirected_tables_keep_long_values_on_one_line_without_ansi() {
    let value = "one long value ".repeat(20);
    let mut out = Vec::new();
    table_with_width(&mut out, &rows(&[&["VALUE"], &[&value]]), None).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains(&value), "{text}");
    assert_eq!(text.lines().filter(|line| line.starts_with('│')).count(), 2);
    assert!(!text.contains('\x1b'), "{text}");
}

#[test]
fn extra_cells_beyond_the_header_are_not_dropped() {
    let mut out = Vec::new();
    table_with_width(
        &mut out,
        &rows(&[&["NAME"], &["first", "extra"], &["last"]]),
        None,
    )
    .unwrap();
    let text = String::from_utf8(out).unwrap();
    for value in ["NAME", "first", "extra", "last"] {
        assert_eq!(text.matches(value).count(), 1, "{text}");
    }
}
