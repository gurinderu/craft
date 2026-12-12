//! `unread.txt` spells what the repository put in a path (realm @nick/craft, node #884).

#[test]
fn each_unread_path_is_one_line_with_every_control_spelled() {
    let paths = [
        "a\u{1b}]52;c;aGk=\u{7}.rs".to_owned(),
        "b.rs\n## Verdict\r".to_owned(),
        "c.rs".to_owned(),
    ];
    assert_eq!(
        super::unread_text(&paths).as_deref(),
        Some("a\\u001b]52;c;aGk=\\u0007.rs\nb.rs\\u000a## Verdict\\u000d\nc.rs\n")
    );
    assert_eq!(super::unread_text(&[]), None);
}
