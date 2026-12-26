use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

use serde_json::json;

use super::super::{Chain, Fate, PriorFinding, take_ledger, tasks};
use super::{live_repeat, quiet};
use crate::ledger::LedgerRow;

mod look;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

fn write(dir: &Path, file: &str, text: &str) {
    let path = dir.join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// A repository whose `HEAD` holds `src/a.rs`, `src/b.rs`, a crate manifest under `sub/`, a
/// flake's lock and a toolchain pinned under `cli/`.
fn repo() -> (tempfile::TempDir, String) {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    git(d, &["init", "-q", "-b", "main"]);
    for f in [
        "src/a.rs",
        "src/b.rs",
        "sub/Cargo.toml",
        "flake.lock",
        "cli/rust-toolchain.toml",
    ] {
        write(d, f, "0\n");
    }
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "init"]);
    let head = git(d, &["rev-parse", "HEAD"]);
    (t, head)
}

fn covered(file: &str) -> LedgerRow {
    LedgerRow {
        file: file.into(),
        disposition: "covered".into(),
        tier: "confirmed".into(),
        covered_by: "rule-1".into(),
        rule_basis: "digest".into(),
        ..LedgerRow::default()
    }
}

fn quiet_after(change: &dyn Fn(&Path)) -> BTreeSet<usize> {
    let (t, head) = repo();
    change(t.path());
    let old = LedgerRow {
        covered_by: String::new(),
        rule_basis: String::new(),
        ..covered("src/a.rs")
    };
    let rejected = LedgerRow {
        disposition: "rejected".into(),
        ..covered("src/a.rs")
    };
    quiet(t.path(), &head, &[covered("src/a.rs"), old, rejected])
}

#[test]
fn a_cover_is_quiet_only_while_its_file_and_the_lint_configuration_are_unchanged() {
    // A row written before the cover named its rule, and any row not covered, is never quiet.
    assert_eq!(quiet_after(&|d| write(d, "src/b.rs", "1\n")), [0].into());
    assert!(quiet_after(&|d| write(d, "src/a.rs", "1\n")).is_empty());
    assert!(
        quiet_after(&|d| write(d, "sub/Cargo.toml", "[lints]\n")).is_empty(),
        "a manifest's lints"
    );
    for changed in ["flake.lock", "cli/rust-toolchain.toml"] {
        assert!(
            quiet_after(&|d| write(d, changed, "1\n")).is_empty(),
            "{changed}, which pins the Clippy the gate runs"
        );
    }
    for new in [
        "flake.nix",
        "sub/flake.lock",
        "sub/rust-toolchain",
        "clippy.toml",
        "sub/.clippy.toml",
        ".cargo/config.toml",
        "rust-toolchain",
        "rust-toolchain.toml",
    ] {
        assert!(
            quiet_after(&|d| write(d, new, "x\n")).is_empty(),
            "{new}, not tracked yet"
        );
    }
    let (t, head) = repo();
    assert!(
        quiet(t.path(), "-p", &[covered("src/a.rs")]).is_empty(),
        "an option"
    );
    assert!(quiet(t.path(), "", &[covered("src/a.rs")]).is_empty());
    assert!(quiet(t.path(), "deadbeef", &[covered("src/a.rs")]).is_empty());
    assert_eq!(quiet(t.path(), &head, &[covered("")]), [0].into());
    write(t.path(), "README.md", "x\n");
    assert!(
        quiet(t.path(), &head, &[covered("")]).is_empty(),
        "no file: the whole tree"
    );
}

#[test]
fn a_quiet_cover_waits_for_the_recall_with_no_adjudicator() {
    let mut chain = Chain::default();
    let rows = vec![covered("src/a.rs"), covered("src/b.rs")];
    take_ledger(&mut chain, rows, &[0].into());
    let fates: Vec<Fate> = chain.priors.iter().map(|p| p.fate).collect();
    assert_eq!(fates, [Fate::Covered, Fate::Pending]);
    let mut tallied = chain.clone();
    for fate in [Fate::Carried, Fate::Deferred, Fate::SetAside] {
        let mut p = tallied.priors[0].clone();
        p.fate = fate;
        tallied.priors.push(p);
    }
    assert_eq!(tallied.tally()[3], 4, "counted with the carried");
    let ctx = crate::prompts::PromptContext::default();
    let asked: Vec<String> = tasks(&ctx, &chain, &[])
        .unwrap()
        .into_iter()
        .map(|t| t.id)
        .collect();
    assert_eq!(asked, ["adjudicate-1"]);
    let rows = super::super::ledger(&chain, &[]);
    assert_eq!(
        rows.first().map(|r| r.disposition.as_str()),
        Some("covered")
    );
}

#[test]
fn only_a_prior_still_live_holds_a_repeat_back() {
    let f = json!({"file": "src/a.rs", "ruleId": "R1", "title": "t", "line": 3});
    let row = LedgerRow {
        file: "src/a.rs".into(),
        rule_id: "R1".into(),
        title: "t".into(),
        tier: "confirmed".into(),
        ..LedgerRow::default()
    };
    let mut chain = Chain::default();
    chain.priors.push(PriorFinding {
        row,
        fate: Fate::StillOpen,
        located: false,
        contradicts: None,
        downgraded_from: None,
    });
    assert!(live_repeat(&chain, &f));
    for fate in [Fate::SetAside, Fate::Resolved, Fate::Unverified] {
        chain.priors[0].fate = fate;
        assert!(!live_repeat(&chain, &f), "{fate:?}");
    }
    chain.priors[0].fate = Fate::Regressed;
    assert!(live_repeat(&chain, &f));
    chain.priors[0].row.tier = "unverified".into();
    assert!(!live_repeat(&chain, &f), "an unchecked prior gates nothing");
    chain.priors[0].row.tier = "confirmed".into();
    let other = json!({"file": "src/b.rs", "ruleId": "R1", "title": "t", "line": 3});
    assert!(!live_repeat(&chain, &other));
}
