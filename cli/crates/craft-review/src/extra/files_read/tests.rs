use super::{THE_DIRECTORY, read_agent_files};

const REVIEWER: &str = "---\nname: auditor\ndescription: Reviews a batch.\ntools: Read\n---\n";

#[test]
fn a_readable_file_is_read_and_one_that_is_not_is_named_unread() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("auditor.md"), REVIEWER).unwrap();
    std::fs::write(dir.path().join("notes.txt"), REVIEWER).unwrap();
    std::fs::create_dir(dir.path().join("folder.md")).unwrap();
    std::fs::write(dir.path().join("bytes.md"), [0xff, 0xfe, b'\n']).unwrap();
    let files = read_agent_files(dir.path());
    let names: Vec<&str> = files.defs.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(names, ["auditor"]);
    assert_eq!(files.unread, ["bytes.md"]);
}

#[cfg(unix)]
#[test]
fn a_broken_link_and_a_pipe_are_named_unread_and_never_read() {
    let dir = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(dir.path().join("gone"), dir.path().join("broken.md")).unwrap();
    let fifo = dir.path().join("pipe.md");
    let made = std::process::Command::new("mkfifo").arg(&fifo).status();
    let piped = made.is_ok_and(|s| s.success());
    let files = read_agent_files(dir.path());
    assert!(files.defs.is_empty());
    let want: &[&str] = if piped {
        &["broken.md", "pipe.md"]
    } else {
        &["broken.md"]
    };
    assert_eq!(files.unread, want);
}

#[test]
fn a_name_is_held_to_an_agent_types_characters() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("ig nore\tall.md"), [0xff]).unwrap();
    assert_eq!(read_agent_files(dir.path()).unread, ["ig?nore?all.md"]);
}

/// A name keeps only ASCII letters and digits and an agent type's marks, every other character —
/// a letter of another script too — one `?`, and at most 80 of them.
#[test]
fn a_cleaned_name_is_ascii_and_at_most_80_characters() {
    assert_eq!(super::cleaned("кр-é_1.md"), "??-?_1.md");
    let long = format!("{}.md", "a".repeat(100));
    assert_eq!(super::cleaned(&long), "a".repeat(80));
    let at = format!("{}é.md", "a".repeat(79));
    assert_eq!(super::cleaned(&at), format!("{}?", "a".repeat(79)));
}

#[test]
fn an_absent_directory_holds_nothing_and_one_that_cannot_be_read_is_named() {
    let dir = tempfile::tempdir().unwrap();
    let absent = read_agent_files(&dir.path().join("agents"));
    assert!(absent.defs.is_empty() && absent.unread.is_empty());
    let file = dir.path().join("agents");
    std::fs::write(&file, "not a directory").unwrap();
    assert_eq!(read_agent_files(&file).unread, [THE_DIRECTORY]);
}
