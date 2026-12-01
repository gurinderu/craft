//! The report and the PR cache are published whole, through a temporary file renamed over the old one, and a cache
//! entry that does not read is fetched again (issue #591).

use std::cell::RefCell;
use std::fs;
use std::path::Path;

use super::{args, base, comments, go, pr_view, store};

/// A hard link to `file`: an in-place write shows through it, a rename over `file` does not.
fn witness(file: &Path) -> std::path::PathBuf {
    let link = file.with_extension("witness");
    fs::hard_link(file, &link).unwrap();
    link
}

#[test]
fn the_report_replaces_the_old_file_whole_by_rename() {
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("report.json");
    fs::write(&output, "old report").unwrap();
    let old = witness(&output);
    let mut argv = base(&store(dir.path()));
    argv.extend(args(&["--json", output.to_str().unwrap()]));
    let r = go(
        &argv,
        &comments(),
        &pr_view(),
        &RefCell::default(),
        dir.path(),
    );
    assert_eq!(r.code, 0, "{}", r.err);
    assert_eq!(fs::read_to_string(&old).unwrap(), "old report");
    assert!(fs::read_to_string(&output).unwrap().starts_with("{\n"));
    let left: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.ends_with(".tmp"))
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

#[cfg(unix)]
#[test]
fn a_report_that_cannot_be_published_leaves_the_old_one_in_place() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let runs = store(dir.path());
    let out_dir = dir.path().join("out");
    fs::create_dir(&out_dir).unwrap();
    let output = out_dir.join("report.json");
    fs::write(&output, "old report").unwrap();
    fs::set_permissions(&out_dir, fs::Permissions::from_mode(0o555)).unwrap();
    let mut argv = base(&runs);
    argv.extend(args(&["--json", output.to_str().unwrap()]));
    let r = go(
        &argv,
        &comments(),
        &pr_view(),
        &RefCell::default(),
        dir.path(),
    );
    fs::set_permissions(&out_dir, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(r.code, 1, "{}", r.out);
    assert_eq!(fs::read_to_string(&output).unwrap(), "old report");
    assert!(r.err.contains(&output.display().to_string()), "{}", r.err);
}

#[test]
fn a_cache_entry_that_does_not_read_is_fetched_again_and_replaced_whole() {
    for (kind, bad, why) in [
        ("comments", "[{\"id\":1", "at position"),
        ("pr", "{\"author\":", "at position"),
        ("comments", "{}", "expected an array of comments"),
        ("comments", "[[{}]]", "expected a comment object"),
        ("pr", "[]", "expected a PR object"),
        (
            "pr",
            r#"{"author":{"login":"pr-author"},"headRefName":"feat/x","commits":[],"reviews":[]}"#,
            "no head repository",
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let mut argv = base(&store(dir.path()));
        argv.extend(args(&["--cache-dir", dir.path().to_str().unwrap()]));
        let file = dir.path().join(format!("example_repo-7.{kind}.json"));
        fs::write(&file, bad).unwrap();
        let old = witness(&file);
        let calls = RefCell::new(Vec::new());
        let r = go(&argv, &comments(), &pr_view(), &calls, dir.path());
        assert_eq!(r.code, 0, "{kind} {bad}: {}", r.err);
        assert!(r.out.contains("## PR 7 "), "{}", r.out);
        let note = format!("{}: ", file.display());
        assert!(
            r.err.contains(&note) && r.err.contains(why) && r.err.contains("fetched again"),
            "{kind} {bad}: {}",
            r.err
        );
        assert_eq!(calls.borrow().len(), 2, "{kind} {bad}");
        assert_eq!(fs::read_to_string(&old).unwrap(), bad);
        let cached = fs::read_to_string(&file).unwrap();
        assert!(craft_store::js::parse(&cached).is_ok(), "{cached}");
        let again = go(
            &argv,
            &comments(),
            &pr_view(),
            &RefCell::default(),
            dir.path(),
        );
        assert_eq!((again.code, again.err.as_str()), (0, ""), "{kind} {bad}");
    }
}

#[test]
fn a_cache_entry_that_is_not_utf8_is_fetched_again_with_a_note() {
    let dir = tempfile::tempdir().unwrap();
    let mut argv = base(&store(dir.path()));
    argv.extend(args(&["--cache-dir", dir.path().to_str().unwrap()]));
    let file = dir.path().join("example_repo-7.pr.json");
    fs::write(&file, b"{\"author\":\xff").unwrap();
    let calls = RefCell::new(Vec::new());
    let r = go(&argv, &comments(), &pr_view(), &calls, dir.path());
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(
        r.err.starts_with(&format!("{}: ", file.display())) && r.err.contains("fetched again"),
        "{}",
        r.err
    );
    assert_eq!(calls.borrow().len(), 2);
    craft_store::js::parse(&fs::read_to_string(&file).unwrap()).unwrap();
}

#[test]
fn a_cache_entry_that_cannot_be_read_at_all_fails_naming_it_and_fetches_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut argv = base(&store(dir.path()));
    argv.extend(args(&["--cache-dir", dir.path().to_str().unwrap()]));
    let file = dir.path().join("example_repo-7.comments.json");
    fs::create_dir(&file).unwrap();
    let calls = RefCell::new(Vec::new());
    let r = go(&argv, &comments(), &pr_view(), &calls, dir.path());
    assert_eq!(r.code, 1, "{}", r.out);
    assert!(
        r.err.starts_with(&format!("{}: ", file.display())) && !r.err.contains("fetched again"),
        "{}",
        r.err
    );
    assert!(calls.borrow().is_empty(), "{:?}", calls.borrow());
}
