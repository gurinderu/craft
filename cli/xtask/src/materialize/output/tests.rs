use std::os::unix::fs::symlink;

use super::*;

#[test]
fn the_writer_uses_a_resolved_path() {
    let root = tempfile::tempdir().unwrap();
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
fn a_previous_package_is_named_for_what_it_is() {
    let scratch = tempfile::tempdir().unwrap();
    let file = scratch.path().join("file");
    fs::write(&file, "keep").unwrap();
    let link = scratch.path().join("link");
    symlink(scratch.path(), &link).unwrap();
    assert!(!previous(&scratch.path().join("absent")).unwrap());
    assert!(previous(scratch.path()).unwrap());
    assert!(previous(&link).unwrap_err().contains("a symlink"));
    assert!(previous(&file).unwrap_err().contains("not a directory"));
    // Unreadable is not absent: a file where a directory should be.
    previous(&file.join("child")).unwrap_err();
}

#[test]
fn a_failed_swap_restores_the_previous_package() {
    let scratch = tempfile::tempdir().unwrap();
    let package = scratch.path().join("pkg");
    fs::create_dir(&package).unwrap();
    fs::write(package.join("old"), "previous").unwrap();
    let stage = tempfile::tempdir_in(scratch.path()).unwrap();
    let missing = stage.path().join("never-staged");
    let why = publish(stage, &missing, &package, true).unwrap_err();
    assert!(why.contains("laying the package"), "{why}");
    assert!(!why.contains("kept at"), "{why}");
    assert_eq!(fs::read_to_string(package.join("old")).unwrap(), "previous");
    assert_eq!(fs::read_dir(scratch.path()).unwrap().count(), 1);
}

#[test]
fn a_fresh_publish_replaces_nothing_that_appeared_meanwhile() {
    let scratch = tempfile::tempdir().unwrap();
    let package = scratch.path().join("pkg");
    fs::create_dir(&package).unwrap();
    let stage = tempfile::tempdir_in(scratch.path()).unwrap();
    let staged = stage.path().join("pkg");
    fs::create_dir(&staged).unwrap();
    fs::write(staged.join("new"), "staged").unwrap();
    publish(stage, &staged, &package, false).unwrap_err();
    assert_eq!(fs::read_dir(&package).unwrap().count(), 0);
    assert_eq!(fs::read_dir(scratch.path()).unwrap().count(), 1);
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
