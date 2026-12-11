//! The gate over a delta read from a synthetic base (realm @nick/craft, node #923): the lines it
//! counts as changed start at that commit itself, not at its merge-base with `HEAD`.

use std::time::Duration;

use super::tests::{git, setup, tool};
use super::{Status, run};
use crate::state::Track;

/// A package whose branch adds `g` and `h` on lines 2 and 3, and a commit no ancestor of `HEAD`
/// that holds `g` already: the delta from it adds line 3 alone. That commit.
fn package_and_synthetic(d: &std::path::Path) -> String {
    git(d, &["init", "-q", "-b", "main"]);
    std::fs::write(d.join("Cargo.toml"), "[package]\n").unwrap();
    std::fs::create_dir_all(d.join("src")).unwrap();
    std::fs::write(d.join("src/lib.rs"), "pub fn f() {}\n").unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "init"]);
    std::fs::write(d.join("src/lib.rs"), "pub fn f() {}\npub fn g() {}\n").unwrap();
    git(d, &["commit", "-qam", "the synthetic side"]);
    let synthetic = std::process::Command::new("git")
        .arg("-C")
        .arg(d)
        .args(["rev-parse", "HEAD"])
        .output()
        .unwrap();
    git(d, &["reset", "-q", "--hard", "HEAD~1"]);
    let lib = "pub fn f() {}\npub fn g() {}\npub fn h() {}\n";
    std::fs::write(d.join("src/lib.rs"), lib).unwrap();
    git(d, &["commit", "-qam", "feat: g and h"]);
    String::from_utf8(synthetic.stdout)
        .unwrap()
        .trim()
        .to_owned()
}

/// The lines of `src/lib.rs` the gate seeded a clippy warning on, the stand-in cargo warning on
/// lines 2 and 3 alike.
fn seeded(d: &std::path::Path, since: crate::git::Since<'_>) -> Vec<u64> {
    let top = crate::git::toplevel(d).unwrap();
    let warn = |line: u32| {
        serde_json::json!({"reason": "compiler-message", "manifest_path": top.join("Cargo.toml"),
            "message": {"level": "warning", "code": {"code": "clippy::x"}, "message": format!("m{line}"),
            "spans": [{"file_name": "src/lib.rs", "line_start": line, "is_primary": true}]}})
    };
    let tools = tempfile::tempdir().unwrap();
    tool(
        tools.path(),
        "cargo",
        &format!(
            "case \"$*\" in *pedantic*) ;; *) printf '%s\\n%s\\n' '{}' '{}' ;; esac",
            warn(2),
            warn(3)
        ),
    );
    let run_dir = tempfile::tempdir().unwrap();
    let (gate, seeds) = run(
        d,
        since,
        &[Track::new("rust", vec!["src/lib.rs".into()])],
        &setup(tools.path(), Duration::from_secs(30)),
        run_dir.path(),
    );
    assert_eq!(gate.tracks[0].status, Status::Pass, "{gate:?}");
    let mut lines: Vec<u64> = seeds.iter().filter_map(|s| s["line"].as_u64()).collect();
    lines.sort_unstable();
    lines
}

#[test]
fn a_synthetic_base_counts_only_the_lines_changed_since_it() {
    let repo = tempfile::tempdir().unwrap();
    let synthetic = package_and_synthetic(repo.path());
    assert_eq!(
        seeded(repo.path(), crate::git::Since::Commit(&synthetic)),
        [3],
        "line 2 is the synthetic base's own"
    );
    assert_eq!(
        seeded(repo.path(), crate::git::Since::MergeBase(&synthetic)),
        [2, 3],
        "from where it meets `HEAD`, both lines are the change's"
    );
}
