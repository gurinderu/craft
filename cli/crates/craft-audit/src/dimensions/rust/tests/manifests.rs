//! A manifest or source the survey cannot read safely — a symlink, a FIFO, one over its bound — is
//! refused at once, and the dimension it decides stays selected, saying why.

use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use crate::batch::{Batch, Tracked};
use crate::scout::{Part, Scouted};

use super::super::{published_lib, survey};

/// `f`'s value, or a failure when it waits: a regression fails instead of hanging.
fn within<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        tx.send(f()).expect("the test is waiting for it");
    });
    rx.recv_timeout(Duration::from_secs(10))
        .expect("the survey waited on a file instead of refusing it")
}

fn fifo(at: &Path) {
    nix::unistd::mkfifo(at, nix::sys::stat::Mode::S_IRWXU).unwrap();
}

const MEMBER: &str = "[package]\nname = \"a\"\npublish.workspace = true\n[lib]\n";

fn member_of(root_manifest: impl FnOnce(&Path)) -> Option<String> {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("a")).unwrap();
    root_manifest(d.path());
    let root = d.path().to_owned();
    within(move || {
        let got = published_lib(&root, "a/Cargo.toml", MEMBER);
        drop(d);
        got
    })
}

#[test]
fn a_file_at_its_bound_reads_one_byte_past_it_is_refused_a_missing_one_is_none() {
    use super::super::read::bounded;
    let d = tempfile::tempdir().unwrap();
    let at = d.path().join("f");
    std::fs::write(&at, "abcd").unwrap();
    assert_eq!(bounded(&at, 4), Ok(Some("abcd".to_owned())));
    let over = bounded(&at, 3).unwrap_err();
    assert!(over.contains("over 3 bytes"), "{over}");
    assert_eq!(bounded(&d.path().join("none"), 4), Ok(None));
}

#[test]
fn a_workspace_manifest_linked_to_a_fifo_is_refused_and_its_member_may_publish() {
    let got = member_of(|root| {
        fifo(&root.join("pipe"));
        std::os::unix::fs::symlink(root.join("pipe"), root.join("Cargo.toml")).unwrap();
    });
    let got = got.expect("a member of an unread workspace keeps semver selected");
    assert!(got.starts_with("a (a/Cargo.toml"), "{got}");
    assert!(got.contains("Cargo.toml not read"), "{got}");
    assert!(got.contains("may publish"), "{got}");
}

#[test]
fn a_workspace_manifest_over_its_bound_is_refused_and_its_member_may_publish() {
    let got = member_of(|root| {
        let mut text = String::from("[workspace.package]\npublish = false\n");
        text.push_str(&"# padding\n".repeat(200_000));
        std::fs::write(root.join("Cargo.toml"), text).unwrap();
    });
    let got = got.expect("an oversized workspace manifest does not settle publish = false");
    assert!(got.contains("over"), "{got}");
    assert!(got.contains("may publish"), "{got}");
}

#[test]
fn a_member_with_its_own_publish_needs_no_workspace_it_could_not_read() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("a")).unwrap();
    fifo(&d.path().join("Cargo.toml"));
    let root = d.path().to_owned();
    let own = MEMBER.replace("publish.workspace = true", "publish = false");
    let got = within(move || published_lib(&root, "a/Cargo.toml", &own));
    assert_eq!(got, None);
}

#[test]
fn audited_files_linked_to_a_fifo_or_over_their_bound_keep_miri_and_semver_selected() {
    let d = tempfile::tempdir().unwrap();
    let at = |rel: &str| d.path().join(rel);
    fifo(&at("pipe"));
    std::fs::create_dir_all(at("b")).unwrap();
    std::os::unix::fs::symlink(at("pipe"), at("x.rs")).unwrap();
    std::os::unix::fs::symlink(at("pipe"), at("b/Cargo.toml")).unwrap();
    std::fs::write(at("big.rs"), "fn f() {}\n".repeat(1_000_000)).unwrap();
    let file = |p: &str| Tracked {
        path: p.into(),
        bytes: 1,
    };
    let scout = Scouted {
        parts: vec![Part {
            profile: "rust".into(),
            batches: vec![Batch {
                files: vec![file("x.rs"), file("b/Cargo.toml"), file("big.rs")],
            }],
        }],
        ..Scouted::default()
    };
    let root = d.path().to_owned();
    let s = within(move || survey(&root, &scout));
    let names: Vec<&str> = s
        .unsafe_files
        .iter()
        .map(|f| f.split(' ').next().unwrap())
        .collect();
    assert_eq!(names, ["x.rs", "big.rs"], "{s:?}");
    assert!(
        s.unsafe_files.iter().all(|f| f.contains("not read")),
        "{s:?}"
    );
    assert_eq!(s.published.len(), 1, "{s:?}");
    assert!(
        s.published[0].starts_with("b/Cargo.toml (not read"),
        "{s:?}"
    );
    assert!(
        s.select().1.is_empty(),
        "miri and semver both selected: {s:?}"
    );
}

#[test]
fn audited_files_linked_to_a_regular_file_are_not_read_through_the_link() {
    let d = tempfile::tempdir().unwrap();
    let at = |rel: &str| d.path().join(rel);
    std::fs::write(at("safe.txt"), "fn f() {}\n").unwrap();
    std::fs::write(
        at("private.txt"),
        "[package]\nname = \"b\"\npublish = false\n[lib]\n",
    )
    .unwrap();
    std::fs::create_dir_all(at("b")).unwrap();
    std::os::unix::fs::symlink(at("safe.txt"), at("x.rs")).unwrap();
    std::os::unix::fs::symlink(at("private.txt"), at("b/Cargo.toml")).unwrap();
    let file = |p: &str| Tracked {
        path: p.into(),
        bytes: 1,
    };
    let scout = Scouted {
        parts: vec![Part {
            profile: "rust".into(),
            batches: vec![Batch {
                files: vec![file("x.rs"), file("b/Cargo.toml")],
            }],
        }],
        ..Scouted::default()
    };
    let root = d.path().to_owned();
    let s = within(move || survey(&root, &scout));
    assert_eq!(s.unsafe_files.len(), 1, "{s:?}");
    assert!(s.unsafe_files[0].starts_with("x.rs (not read"), "{s:?}");
    assert_eq!(s.published.len(), 1, "{s:?}");
    assert!(
        s.published[0].starts_with("b/Cargo.toml (not read"),
        "{s:?}"
    );
}
