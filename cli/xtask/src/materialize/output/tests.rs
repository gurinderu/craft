use std::os::unix::fs::symlink;

use super::*;

#[test]
fn the_writer_uses_a_resolved_path() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join(ATTRIBUTES), "rule").unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let alias = scratch.path().join("alias");
    symlink(scratch.path(), &alias).unwrap();
    lay(root.path(), &alias.join("new"), "test", |path| {
        assert_eq!(path, path.canonicalize().unwrap());
        Ok(())
    })
    .unwrap();
}

#[test]
fn a_write_failure_discards_only_the_staged_tree() {
    let root = tempfile::tempdir().unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let into = scratch.path();
    fs::write(into.join("keep"), "unrelated").unwrap();
    let failed = lay(root.path(), into, "package", |path| {
        let file = path.join("file");
        fs::write(&file, "copied").unwrap();
        fs::write(file.join("child"), "more").map_err(|e| e.to_string())
    });
    failed.unwrap_err();
    assert_eq!(fs::read_to_string(into.join("keep")).unwrap(), "unrelated");
    assert_eq!(fs::read_dir(into).unwrap().count(), 1);
}

#[test]
fn a_destination_holding_the_checkout_is_refused() {
    let scratch = tempfile::tempdir().unwrap();
    for root in [scratch.path().join("pkg"), scratch.path().join("pkg/repo")] {
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("file"), "source").unwrap();
        let why = lay(&root, scratch.path(), "pkg", |_| Ok(())).unwrap_err();
        assert!(why.contains("outside the checkout"), "{why}");
        assert_eq!(fs::read_to_string(root.join("file")).unwrap(), "source");
    }
}

#[test]
fn a_plain_file_destination_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let package = scratch.path().join("pkg");
    fs::write(&package, "keep").unwrap();
    let why = lay(root.path(), scratch.path(), "pkg", |_| panic!("written")).unwrap_err();
    assert!(why.contains("not a directory"), "{why}");
    assert_eq!(fs::read_to_string(package).unwrap(), "keep");
    assert_eq!(fs::read_dir(scratch.path()).unwrap().count(), 1);
}

#[test]
fn only_an_absent_destination_or_an_empty_directory_is_vacant() {
    let scratch = tempfile::tempdir().unwrap();
    let file = scratch.path().join("file");
    fs::write(&file, "keep").unwrap();
    let link = scratch.path().join("link");
    symlink(scratch.path().join("empty"), &link).unwrap();
    let empty = scratch.path().join("empty");
    fs::create_dir(&empty).unwrap();
    vacant(&scratch.path().join("absent")).unwrap();
    vacant(&empty).unwrap();
    for (at, what) in [
        (scratch.path(), "not empty"),
        (link.as_path(), "a symlink"),
        (file.as_path(), "not a directory"),
    ] {
        let why = vacant(at).unwrap_err();
        assert!(why.starts_with(&at.display().to_string()), "{why}");
        assert!(why.contains(what), "{why}");
        assert!(
            why.contains("remove it or choose another directory"),
            "{why}"
        );
    }
    // Unreadable is not absent: a file where a directory should be.
    vacant(&file.join("child")).unwrap_err();
}

/// A stage beside `package` holding a staged package with one file.
fn staged(scratch: &Path) -> (tempfile::TempDir, PathBuf) {
    let stage = tempfile::tempdir_in(scratch).unwrap();
    let staged = stage.path().join("pkg");
    fs::create_dir(&staged).unwrap();
    fs::write(staged.join("new"), "staged").unwrap();
    (stage, staged)
}

#[test]
fn an_empty_directory_that_appeared_meanwhile_is_taken() {
    let scratch = tempfile::tempdir().unwrap();
    let package = scratch.path().join("pkg");
    fs::create_dir(&package).unwrap();
    let (_stage, staged) = staged(scratch.path());
    publish(&staged, &package).unwrap();
    assert_eq!(fs::read_to_string(package.join("new")).unwrap(), "staged");
}

#[test]
fn a_directory_filled_meanwhile_is_not_replaced() {
    let scratch = tempfile::tempdir().unwrap();
    let package = scratch.path().join("pkg");
    fs::create_dir(&package).unwrap();
    fs::write(package.join("theirs"), "work").unwrap();
    let (_stage, staged) = staged(scratch.path());
    let why = publish(&staged, &package).unwrap_err();
    assert!(why.contains("laying the package"), "{why}");
    assert_eq!(fs::read_to_string(package.join("theirs")).unwrap(), "work");
    assert_eq!(fs::read_dir(&package).unwrap().count(), 1);
}

#[test]
fn a_failed_fresh_publish_leaves_nothing_behind() {
    let scratch = tempfile::tempdir().unwrap();
    let package = scratch.path().join("pkg");
    let stage = tempfile::tempdir_in(scratch.path()).unwrap();
    let why = publish(&stage.path().join("never-staged"), &package).unwrap_err();
    drop(stage);
    assert!(why.contains("laying the package"), "{why}");
    assert!(!package.exists(), "the reserved destination is released");
    assert_eq!(fs::read_dir(scratch.path()).unwrap().count(), 0);
}

#[test]
fn a_failed_publish_keeps_the_empty_directory_it_took() {
    let scratch = tempfile::tempdir().unwrap();
    let package = scratch.path().join("pkg");
    fs::create_dir(&package).unwrap();
    let stage = tempfile::tempdir_in(scratch.path()).unwrap();
    publish(&stage.path().join("never-staged"), &package).unwrap_err();
    assert!(package.is_dir(), "not ours to remove");
}

#[test]
fn a_reservation_that_cannot_be_made_is_not_taken_for_one_that_exists() {
    let scratch = tempfile::tempdir().unwrap();
    let (_stage, staged) = staged(scratch.path());
    let package = scratch.path().join("gone/pkg");
    let why = publish(&staged, &package).unwrap_err();
    assert!(why.starts_with("reserving"), "{why}");
}

#[test]
fn a_reservation_someone_filled_keeps_their_file() {
    let scratch = tempfile::tempdir().unwrap();
    let package = scratch.path().join("pkg");
    fs::create_dir(&package).unwrap();
    fs::write(package.join("theirs"), "work").unwrap();
    let (_stage, staged) = staged(scratch.path());
    place(&staged, &package, true).unwrap_err();
    assert_eq!(fs::read_to_string(package.join("theirs")).unwrap(), "work");
}

#[test]
fn a_plain_file_cannot_be_a_prospective_parent() {
    let scratch = tempfile::tempdir().unwrap();
    let file = scratch.path().join("file");
    fs::write(&file, "keep").unwrap();
    assert_eq!(
        prospective_dir(&file.join("child")).unwrap_err().kind(),
        io::ErrorKind::NotADirectory
    );
}
