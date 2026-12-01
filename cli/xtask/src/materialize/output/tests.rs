use std::os::unix::fs::symlink;

use super::*;

const MARK: Mark<'static> = Mark {
    file: "dir/manifest.json",
    name: "test",
};

#[test]
fn the_writer_uses_a_resolved_path() {
    let root = tempfile::tempdir().unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let alias = scratch.path().join("alias");
    symlink(scratch.path(), &alias).unwrap();
    lay(root.path(), &alias.join("new"), "test", &MARK, |path| {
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
    let failed = lay(root.path(), into, "package", &MARK, |path| {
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
        let why = lay(&root, scratch.path(), "pkg", &MARK, |_| Ok(())).unwrap_err();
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
    let why = lay(root.path(), scratch.path(), "pkg", &MARK, |_| {
        panic!("written")
    })
    .unwrap_err();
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
    let empty = scratch.path().join("empty");
    fs::create_dir(&empty).unwrap();
    let laid = scratch.path().join("laid");
    fs::create_dir_all(laid.join("dir")).unwrap();
    fs::write(laid.join(MARK.file), r#"{"name":"test"}"#).unwrap();
    assert!(!previous(&scratch.path().join("absent"), &MARK).unwrap());
    assert!(previous(&empty, &MARK).unwrap());
    assert!(previous(&laid, &MARK).unwrap());
    let why = previous(scratch.path(), &MARK).unwrap_err();
    assert!(why.contains("not a layout this tool laid"), "{why}");
    assert!(why.contains(&scratch.path().display().to_string()), "{why}");
    assert!(previous(&link, &MARK).unwrap_err().contains("a symlink"));
    assert!(
        previous(&file, &MARK)
            .unwrap_err()
            .contains("not a directory")
    );
    // Unreadable is not absent: a file where a directory should be.
    previous(&file.join("child"), &MARK).unwrap_err();
}

#[test]
fn a_git_entry_that_cannot_be_looked_up_is_not_taken_for_absent() {
    use std::os::unix::fs::PermissionsExt;
    let scratch = tempfile::tempdir().unwrap();
    let laid = scratch.path().join("laid");
    fs::create_dir_all(laid.join("dir")).unwrap();
    fs::write(laid.join(MARK.file), r#"{"name":"test"}"#).unwrap();
    // Listable, not searchable: its entries can be named but not looked up.
    fs::set_permissions(&laid, fs::Permissions::from_mode(0o400)).unwrap();
    let enforced = fs::symlink_metadata(laid.join("dir")).is_err();
    let why = previous(&laid, &MARK);
    fs::set_permissions(&laid, fs::Permissions::from_mode(0o700)).unwrap();
    if !enforced {
        // Permissions are not enforced for this user (root): nothing here can fail a lookup.
        return;
    }
    let why = why.unwrap_err();
    assert!(
        why.starts_with(&laid.join(".git").display().to_string()),
        "{why}"
    );
}

#[test]
fn a_manifest_is_read_only_as_a_plain_file_naming_a_string() {
    let scratch = tempfile::tempdir().unwrap();
    let at = |name: &str, text: &str| {
        let file = scratch.path().join(name);
        fs::write(&file, text).unwrap();
        file
    };
    assert_eq!(
        manifest_name(&at("ok", r#"{"name":"test"}"#)).as_deref(),
        Some("test")
    );
    assert_eq!(manifest_name(&at("number", r#"{"name":1}"#)), None);
    assert_eq!(manifest_name(&at("nameless", "{}")), None);
    assert_eq!(manifest_name(&at("text", "not json")), None);
    assert_eq!(manifest_name(&scratch.path().join("absent")), None);
    let link = scratch.path().join("link");
    symlink(scratch.path().join("ok"), &link).unwrap();
    assert_eq!(manifest_name(&link), None);
    assert_eq!(manifest_name(scratch.path()), None);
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
fn a_failed_fresh_publish_leaves_nothing_behind() {
    let scratch = tempfile::tempdir().unwrap();
    let package = scratch.path().join("pkg");
    let stage = tempfile::tempdir_in(scratch.path()).unwrap();
    let missing = stage.path().join("never-staged");
    let why = publish(stage, &missing, &package, false).unwrap_err();
    assert!(why.contains("laying the package"), "{why}");
    assert!(!package.exists(), "the reserved destination is released");
    assert_eq!(fs::read_dir(scratch.path()).unwrap().count(), 0);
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
