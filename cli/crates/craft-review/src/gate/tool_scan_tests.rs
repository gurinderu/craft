//! Clean per-file deterministic gate tool scans (`ToolScan`): captured only on clean completion
//! and before `cx.lines.touches` line filtering, so re-reviews never falsely retire priors that
//! still exist on untouched lines.

use std::time::Duration;

use super::alone::Kept;
use super::tests::{git, repo as nix_repo, setup, tool};
use super::{Status, ToolDiag, ToolScan, run};
use crate::state::Track;

/// A Rust repo whose initial commit has `Cargo.toml` + `src/lib.rs` (5 lines), and whose second
/// commit edits ONLY line 5 of `src/lib.rs` (leaving line 1 untouched!).
fn rust_repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    std::fs::create_dir_all(d.join("src")).unwrap();
    git(d, &["init", "-q", "-b", "main"]);
    std::fs::write(
        d.join("Cargo.toml"),
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    std::fs::write(
        d.join("src/lib.rs"),
        "pub fn a() {}\npub fn b() {}\npub fn c() {}\npub fn d() {}\npub fn e() -> u8 { 1 }\n",
    )
    .unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "init"]);
    std::fs::write(
        d.join("src/lib.rs"),
        "pub fn a() {}\npub fn b() {}\npub fn c() {}\npub fn d() {}\npub fn e() -> u8 { 2 }\n",
    )
    .unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "fix: edit line 5 only"]);
    dir
}

fn rust_track(files: &[&str]) -> Vec<Track> {
    vec![Track::new(
        "rust",
        files.iter().map(|s| (*s).to_owned()).collect(),
    )]
}

#[test]
fn clippy_and_pedantic_capture_raw_warnings_on_untouched_lines_before_line_filtering() {
    let (repo, tools, run_dir) = (
        rust_repo(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let warn_line_1 = r#"{"reason":"compiler-message","manifest_path":"Cargo.toml","message":{"level":"warning","code":{"code":"clippy::must_use_candidate"},"message":"this function could have a `#[must_use]` attribute","spans":[{"file_name":"src/lib.rs","line_start":1,"is_primary":true}]}}"#;
    tool(
        tools.path(),
        "cargo",
        &format!(
            r#"case "$*" in
*clippy::pedantic*) printf '%s\n' '{warn_line_1}'; exit 0 ;;
*) exit 0 ;;
esac"#
        ),
    );
    let (gate, seeds) = run(
        repo.path(),
        crate::git::Since::MergeBase("HEAD~1"),
        &rust_track(&["src/lib.rs"]),
        &setup(tools.path(), Duration::from_secs(30)),
        run_dir.path(),
    );
    let t = &gate.tracks[0];
    assert_eq!(t.status, Status::Pass, "{t:?}");
    // Line 1 was NOT touched in HEAD~1..HEAD, so no seed was emitted.
    assert!(seeds.is_empty(), "{seeds:?}");
    assert_eq!(
        t.tool_scans,
        vec![
            ToolScan {
                tool: "clippy".into(),
                files: vec!["src/lib.rs".into()],
                findings: vec![],
            },
            ToolScan {
                tool: "clippy-pedantic".into(),
                files: vec!["src/lib.rs".into()],
                findings: vec![ToolDiag {
                    file: "src/lib.rs".into(),
                    rule: "must_use_candidate".into(),
                    title: "this function could have a `#[must_use]` attribute".into(),
                }],
            },
        ]
    );
}

#[test]
fn failed_or_nonzero_pedantic_records_no_tool_scan_even_when_track_passes() {
    let (repo, tools, run_dir) = (
        rust_repo(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    tool(
        tools.path(),
        "cargo",
        r#"case "$*" in
*clippy::pedantic*) exit 101 ;;
*) exit 0 ;;
esac"#,
    );
    let (gate, _) = run(
        repo.path(),
        crate::git::Since::MergeBase("HEAD~1"),
        &rust_track(&["src/lib.rs"]),
        &setup(tools.path(), Duration::from_secs(30)),
        run_dir.path(),
    );
    let t = &gate.tracks[0];
    assert_eq!(t.status, Status::Pass, "{t:?}");
    assert_eq!(t.tool_scans.len(), 1, "{:?}", t.tool_scans);
    assert_eq!(t.tool_scans[0].tool, "clippy");
}

#[test]
fn semgrep_records_scan_only_when_clean_and_respects_paths_scanned_and_exit_code() {
    let repo = rust_repo();
    std::fs::create_dir_all(repo.path().join("semgrep")).unwrap();
    std::fs::write(repo.path().join("src/other.rs"), "pub fn z() {}\n").unwrap();

    // 1. Clean scan with paths.scanned listing src/lib.rs (duplicated) and src/extra.rs, omitting
    // src/other.rs -> records unique scanned files and only results on scanned files.
    std::fs::write(repo.path().join("src/extra.rs"), "pub fn y() {}\n").unwrap();
    let (tools, run_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    tool(tools.path(), "cargo", "exit 0");
    tool(
        tools.path(),
        "semgrep",
        r#"printf '%s' '{"results":[{"path":"src/lib.rs","check_id":"rust.no-unwrap","start":{"line":1},"extra":{"severity":"WARNING","message":"avoid unwrap"}},{"path":"src/other.rs","check_id":"rust.no-unwrap","start":{"line":1},"extra":{"severity":"WARNING","message":"unscanned"}}],"errors":[],"paths":{"scanned":["src/lib.rs","src/lib.rs","src/extra.rs"]}}'"#,
    );
    let (gate, _) = run(
        repo.path(),
        crate::git::Since::MergeBase("HEAD~1"),
        &rust_track(&["src/lib.rs", "src/extra.rs", "src/other.rs"]),
        &setup(tools.path(), Duration::from_secs(30)),
        run_dir.path(),
    );
    let sg = gate.tracks[0]
        .tool_scans
        .iter()
        .find(|s| s.tool == "semgrep")
        .expect("semgrep scan");
    assert_eq!(sg.files, vec!["src/lib.rs", "src/extra.rs"]);
    assert_eq!(
        sg.findings,
        vec![ToolDiag {
            file: "src/lib.rs".into(),
            rule: "rust.no-unwrap".into(),
            title: "avoid unwrap".into(),
        }]
    );

    // 2. Non-empty errors -> NO semgrep ToolScan.
    let (tools, run_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    tool(tools.path(), "cargo", "exit 0");
    tool(
        tools.path(),
        "semgrep",
        r#"printf '%s' '{"results":[],"errors":[{"message":"parse error"}],"paths":{"scanned":["src/lib.rs"]}}'"#,
    );
    let (gate, _) = run(
        repo.path(),
        crate::git::Since::MergeBase("HEAD~1"),
        &rust_track(&["src/lib.rs"]),
        &setup(tools.path(), Duration::from_secs(30)),
        run_dir.path(),
    );
    assert!(
        !gate.tracks[0]
            .tool_scans
            .iter()
            .any(|s| s.tool == "semgrep"),
        "{:?}",
        gate.tracks[0].tool_scans
    );

    // 3. Absent paths.scanned with clean exit 0 -> records files; with non-zero exit -> NO scan.
    for (exit_code, expect_scan) in [(0, true), (2, false)] {
        let (tools, run_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        tool(tools.path(), "cargo", "exit 0");
        tool(
            tools.path(),
            "semgrep",
            &format!(r#"printf '%s' '{{"results":[],"errors":[]}}'; exit {exit_code}"#),
        );
        let (gate, _) = run(
            repo.path(),
            crate::git::Since::MergeBase("HEAD~1"),
            &rust_track(&["src/lib.rs"]),
            &setup(tools.path(), Duration::from_secs(30)),
            run_dir.path(),
        );
        let has = gate.tracks[0]
            .tool_scans
            .iter()
            .any(|s| s.tool == "semgrep");
        assert_eq!(has, expect_scan, "exit {exit_code}");
    }
}

#[test]
fn statix_and_deadnix_capture_raw_untouched_line_diagnostics_and_skip_scans_on_failure() {
    let repo = nix_repo();
    // Second commit touches only line 2 of a.nix, leaving line 1 untouched.
    std::fs::write(
        repo.path().join("a.nix"),
        "{ pkgs, self, ... }:\n{ y = 1; }\n",
    )
    .unwrap();
    git(repo.path(), &["add", "."]);
    git(repo.path(), &["commit", "-qm", "fix: edit line 2"]);

    let (tools, run_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    tool(tools.path(), "nix", "exit 0");
    tool(
        tools.path(),
        "statix",
        r#"printf '%s' '{"file":"a.nix","report":[{"code":3,"severity":"Warn","diagnostics":[{"at":{"from":{"line":1,"column":1}},"message":"use inherit"}]}]}'; exit 1"#,
    );
    tool(
        tools.path(),
        "deadnix",
        r#"printf '%s\n' '{"file":"a.nix","results":[{"column":9,"line":1,"message":"Unused lambda pattern: self"}]}'"#,
    );
    let (gate, seeds) = run(
        repo.path(),
        crate::git::Since::MergeBase("HEAD~1"),
        &[Track::new("nix", vec!["a.nix".into()])],
        &setup(tools.path(), Duration::from_secs(30)),
        run_dir.path(),
    );
    assert!(seeds.is_empty(), "line 1 was untouched: {seeds:?}");
    let t = &gate.tracks[0];
    assert_eq!(t.status, Status::Pass);
    assert_eq!(
        t.tool_scans,
        vec![
            ToolScan {
                tool: "statix".into(),
                files: vec!["a.nix".into()],
                findings: vec![ToolDiag {
                    file: "a.nix".into(),
                    rule: "w03".into(),
                    title: "use inherit".into(),
                }],
            },
            ToolScan {
                tool: "deadnix".into(),
                files: vec!["a.nix".into()],
                findings: vec![ToolDiag {
                    file: "a.nix".into(),
                    rule: String::new(),
                    title: "unused lambda pattern: self".into(),
                }],
            },
        ]
    );

    // Broken statix and deadnix with an unread/parse-error result (no `line`) record NO ToolScans.
    let (tools, run_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    tool(tools.path(), "nix", "exit 0");
    tool(tools.path(), "statix", "echo not-json; exit 2");
    tool(
        tools.path(),
        "deadnix",
        r#"printf '%s\n' '{"file":"a.nix","results":[{"message":"Syntax error: unexpected EOF"}]}'"#,
    );
    let (gate, _) = run(
        repo.path(),
        crate::git::Since::MergeBase("HEAD~1"),
        &[Track::new("nix", vec!["a.nix".into()])],
        &setup(tools.path(), Duration::from_secs(30)),
        run_dir.path(),
    );
    assert!(
        gate.tracks[0].tool_scans.is_empty(),
        "{:?}",
        gate.tracks[0].tool_scans
    );
}

#[test]
fn capped_clippy_packages_get_no_tool_scan_while_uncapped_packages_do() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    git(d, &["init", "-q", "-b", "main"]);
    let mut files = Vec::new();
    for i in 0..7 {
        let sub = format!("crates/p{i}");
        std::fs::create_dir_all(d.join(&sub).join("src")).unwrap();
        std::fs::write(
            d.join(&sub).join("Cargo.toml"),
            format!("[package]\nname = \"p{i}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        )
        .unwrap();
        std::fs::write(d.join(&sub).join("src/lib.rs"), "pub fn f() -> u8 { 1 }\n").unwrap();
        files.push(format!("{sub}/src/lib.rs"));
    }
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "init"]);
    for f in &files {
        std::fs::write(d.join(f), "pub fn f() -> u8 { 2 }\n").unwrap();
    }
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "edit all 7 crates"]);

    let (tools, run_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    tool(tools.path(), "cargo", "exit 0");
    let refs: Vec<&str> = files.iter().map(String::as_str).collect();
    let (gate, _) = run(
        d,
        crate::git::Since::MergeBase("HEAD~1"),
        &rust_track(&refs),
        &setup(tools.path(), Duration::from_secs(30)),
        run_dir.path(),
    );
    let scanned: Vec<&str> = gate.tracks[0]
        .tool_scans
        .iter()
        .filter(|s| s.tool == "clippy")
        .flat_map(|s| s.files.iter().map(String::as_str))
        .collect();
    assert_eq!(scanned.len(), 6, "{scanned:?}");
    assert!(
        !scanned.contains(&"crates/p6/src/lib.rs"),
        "capped 7th crate must not have a ToolScan: {scanned:?}"
    );
}

#[test]
fn gate_result_kept_round_trips_tool_scans_and_defaults_old_json_to_empty() {
    let scan = ToolScan {
        tool: "clippy-pedantic".into(),
        files: vec!["src/lib.rs".into()],
        findings: vec![ToolDiag {
            file: "src/lib.rs".into(),
            rule: "needless_return".into(),
            title: "unneeded `return` statement".into(),
        }],
    };
    let kept = Kept {
        head: "h1".into(),
        merge_base: "mb".into(),
        gate: super::Gate {
            tracks: vec![super::Track {
                profile: "rust".into(),
                status: Status::Pass,
                tool_scans: vec![scan.clone()],
                ..super::Track::default()
            }],
            ..super::Gate::default()
        },
        seeds: vec![],
    };
    let json = serde_json::to_string(&kept).unwrap();
    let back: Kept = serde_json::from_str(&json).unwrap();
    assert_eq!(back.gate.tracks[0].tool_scans, vec![scan]);

    // Old gate-result.json without `toolScans` deserializes cleanly to empty (fail-closed).
    let old = r#"{"head":"h1","mergeBase":"mb","gate":{"tracks":[{"profile":"rust","status":"pass","provenance":"","failedChecks":[],"missing":[],"notes":[],"seeds":0}]},"seeds":[]}"#;
    let old_back: Kept = serde_json::from_str(old).unwrap();
    assert!(old_back.gate.tracks[0].tool_scans.is_empty());
}

#[test]
fn cx_changed_prefers_exact_over_suffix_and_normalizes_backslashes() {
    use std::path::Path;

    use super::check::{Cx, Over};
    use super::lines::Lines;
    use super::runner::Runner;

    let tmp = tempfile::tempdir().unwrap();
    let runner = Runner::new(Duration::from_secs(5), None, tmp.path().to_path_buf());
    let lines = Lines::default();
    let files = vec![
        "a/default.nix".to_owned(),
        "default.nix".to_owned(),
        "apps/src/lib.rs".to_owned(),
        "src/lib.rs".to_owned(),
    ];
    let cx = Cx {
        runner: &runner,
        top: Path::new("/repo/root"),
        files: &files,
        lines: &lines,
        profile: "rust",
        scope: None,
        projects: None,
        locked: false,
        over: Over::Change,
    };

    for (input, expected) in [
        ("default.nix", Some("default.nix")),
        ("src/lib.rs", Some("src/lib.rs")),
        (r"a\default.nix", Some("a/default.nix")),
        (r".\src\lib.rs", Some("src/lib.rs")),
        (r"src\lib.rs", Some("src/lib.rs")),
        ("/repo/root/src/lib.rs", Some("src/lib.rs")),
        ("/repo/root/./a/default.nix", Some("a/default.nix")),
        ("/repo/root2/src/lib.rs", None),
    ] {
        assert_eq!(cx.exact_changed(input), expected, "exact {input}");
        assert_eq!(cx.changed(input), expected, "changed {input}");
    }

    // When only nested files exist, `changed` still supports suffix fallback (for sub-workspace
    // tools) while `exact_changed` never aliases a nested file.
    let nested_only = vec!["a/default.nix".to_owned(), "apps/src/lib.rs".to_owned()];
    let cx_nested = Cx {
        files: &nested_only,
        ..cx
    };
    for (input, suffix_expected) in [
        ("default.nix", Some("a/default.nix")),
        (r"src\lib.rs", Some("apps/src/lib.rs")),
    ] {
        assert_eq!(cx_nested.changed(input), suffix_expected, "suffix {input}");
        assert_eq!(cx_nested.exact_changed(input), None, "exact {input}");
    }
}

#[test]
fn deadnix_exact_path_attribution_and_backslash_normalization_prevent_false_retirement() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    std::fs::create_dir_all(d.join("a")).unwrap();
    git(d, &["init", "-q", "-b", "main"]);
    std::fs::write(d.join("a/default.nix"), "{ pkgs }: { x = 1; }\n").unwrap();
    std::fs::write(d.join("default.nix"), "{ pkgs }: { x = 1; }\n").unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "init"]);
    std::fs::write(d.join("a/default.nix"), "{ pkgs }: { x = 2; }\n").unwrap();
    std::fs::write(d.join("default.nix"), "{ pkgs }: { x = 2; }\n").unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "edit both nix files"]);

    // deadnix emits warning on "default.nix" and a backslash-separated warning on "a\default.nix".
    let (tools, run_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    tool(tools.path(), "nix", "exit 0");
    tool(tools.path(), "statix", "exit 0");
    tool(
        tools.path(),
        "deadnix",
        r#"printf '%s\n%s\n' '{"file":"default.nix","results":[{"column":3,"line":1,"message":"Unused lambda pattern: root_pkgs"}]}' '{"file":"a\\default.nix","results":[{"column":3,"line":1,"message":"Unused lambda pattern: nested_pkgs"}]}'"#,
    );
    let (gate, _) = run(
        d,
        crate::git::Since::MergeBase("HEAD~1"),
        &[Track::new(
            "nix",
            vec!["a/default.nix".into(), "default.nix".into()],
        )],
        &setup(tools.path(), Duration::from_secs(30)),
        run_dir.path(),
    );
    let dn = gate.tracks[0]
        .tool_scans
        .iter()
        .find(|s| s.tool == "deadnix")
        .expect("deadnix scan");
    assert_eq!(dn.files, vec!["a/default.nix", "default.nix"]);
    assert_eq!(
        dn.findings,
        vec![
            ToolDiag {
                file: "default.nix".into(),
                rule: String::new(),
                title: "unused lambda pattern: root_pkgs".into(),
            },
            ToolDiag {
                file: "a/default.nix".into(),
                rule: String::new(),
                title: "unused lambda pattern: nested_pkgs".into(),
            },
        ]
    );

    // Confirm end-to-end with `clear_unverified`: default.nix's live warning is NOT retired.
    let profiles = crate::profile::Profile::all().unwrap();
    let mut state: crate::state::RunState = serde_json::from_value(serde_json::json!({
        "version": crate::state::STATE_VERSION,
        "context": {
            "repo": "/repo", "base": "origin/main", "spec": "",
            "craftRoot": null, "craftVersion": null, "reReview": "fixes"
        },
        "diff": {"base": "origin/main", "mergeBase": "mb", "head": "h2", "dirty": false, "files": ["a/default.nix", "default.nix"], "stat": "", "log": ""},
        "tracks": [], "light": false, "phase": "done", "tasks": [],
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [], "settled": [], "notes": [], "notRun": []
    }))
    .unwrap();
    state.chain.round = 2;
    state.chain.prior = Some(crate::rereview::PriorRun {
        dir: "/r1".into(),
        round: 1,
        head: "h1".into(),
        ..crate::rereview::PriorRun::default()
    });
    state.chain.priors = vec![crate::rereview::PriorFinding {
        row: crate::ledger::LedgerRow {
            file: "default.nix".into(),
            line: 1,
            severity: "Low".into(),
            tier: "unverified".into(),
            disposition: "open".into(),
            source: "deadnix".into(),
            title: "Unused lambda pattern: root_pkgs".into(),
            why: "dead binding".into(),
            ..crate::ledger::LedgerRow::default()
        },
        fate: crate::rereview::Fate::Unverified,
        located: false,
        contradicts: None,
    }];
    state.gate = gate;
    crate::rereview::clear_unverified(&mut state, &profiles, &crate::rereview::Tracked::default());
    assert_eq!(
        state.chain.priors[0].fate,
        crate::rereview::Fate::Unverified
    );
}

fn rust_repo_with_nested_app() -> tempfile::TempDir {
    let repo = rust_repo();
    std::fs::create_dir_all(repo.path().join("semgrep")).unwrap();
    std::fs::create_dir_all(repo.path().join("apps/src")).unwrap();
    std::fs::write(repo.path().join("apps/src/lib.rs"), "pub fn app() {}\n").unwrap();
    git(repo.path(), &["add", "."]);
    git(repo.path(), &["commit", "-qm", "add apps/src/lib.rs"]);
    repo
}

#[test]
fn semgrep_exact_paths_prevent_suffix_aliasing_for_scanned_and_findings() {
    let repo = rust_repo_with_nested_app();

    // 1. With ["apps/src/lib.rs", "src/lib.rs"], paths.scanned only includes ["src/lib.rs"]
    // (apps/src/lib.rs ignored): apps/src/lib.rs MUST NOT appear in ToolScan.files.
    let (tools, run_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    tool(tools.path(), "cargo", "exit 0");
    tool(
        tools.path(),
        "semgrep",
        r#"printf '%s' '{"results":[],"errors":[],"paths":{"scanned":["src/lib.rs"]}}'"#,
    );
    let (gate, _) = run(
        repo.path(),
        crate::git::Since::MergeBase("HEAD~1"),
        &rust_track(&["apps/src/lib.rs", "src/lib.rs"]),
        &setup(tools.path(), Duration::from_secs(30)),
        run_dir.path(),
    );
    let sg = gate.tracks[0]
        .tool_scans
        .iter()
        .find(|s| s.tool == "semgrep")
        .expect("semgrep scan");
    assert_eq!(sg.files, vec!["src/lib.rs"]);

    // 2. When paths.scanned is absent (exit 0) and a finding is reported on "src/lib.rs", the
    // finding stays attributed to "src/lib.rs" (NOT "apps/src/lib.rs").
    let (tools, run_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    tool(tools.path(), "cargo", "exit 0");
    tool(
        tools.path(),
        "semgrep",
        r#"printf '%s' '{"results":[{"path":"src/lib.rs","check_id":"rust.no-unwrap","start":{"line":1},"extra":{"severity":"WARNING","message":"avoid unwrap"}}],"errors":[]}'"#,
    );
    let (gate, _) = run(
        repo.path(),
        crate::git::Since::MergeBase("HEAD~1"),
        &rust_track(&["apps/src/lib.rs", "src/lib.rs"]),
        &setup(tools.path(), Duration::from_secs(30)),
        run_dir.path(),
    );
    let sg = gate.tracks[0]
        .tool_scans
        .iter()
        .find(|s| s.tool == "semgrep")
        .expect("semgrep scan");
    assert_eq!(sg.files, vec!["apps/src/lib.rs", "src/lib.rs"]);
    assert_eq!(
        sg.findings,
        vec![ToolDiag {
            file: "src/lib.rs".into(),
            rule: "rust.no-unwrap".into(),
            title: "avoid unwrap".into(),
        }]
    );
}

#[test]
fn semgrep_normalizes_backslash_paths_and_refuses_unmatched_suffix_alias() {
    let repo = rust_repo_with_nested_app();

    // 1. Backslash-separated semgrep paths normalize cleanly to `/`.
    let (tools, run_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    tool(tools.path(), "cargo", "exit 0");
    tool(
        tools.path(),
        "semgrep",
        r#"printf '%s' '{"results":[{"path":"src\\lib.rs","check_id":"rust.no-unwrap","start":{"line":1},"extra":{"severity":"WARNING","message":"avoid unwrap"}}],"errors":[],"paths":{"scanned":["src\\lib.rs"]}}'"#,
    );
    let (gate, _) = run(
        repo.path(),
        crate::git::Since::MergeBase("HEAD~1"),
        &rust_track(&["apps/src/lib.rs", "src/lib.rs"]),
        &setup(tools.path(), Duration::from_secs(30)),
        run_dir.path(),
    );
    let sg = gate.tracks[0]
        .tool_scans
        .iter()
        .find(|s| s.tool == "semgrep")
        .expect("semgrep scan");
    assert_eq!(sg.files, vec!["src/lib.rs"]);
    assert_eq!(
        sg.findings,
        vec![ToolDiag {
            file: "src/lib.rs".into(),
            rule: "rust.no-unwrap".into(),
            title: "avoid unwrap".into(),
        }]
    );

    // 2. When only ["apps/src/lib.rs"] is in the track and semgrep reports scanned ["src/lib.rs"],
    // exact resolution refuses to alias it onto "apps/src/lib.rs" (no ToolScan recorded).
    let (tools, run_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    tool(tools.path(), "cargo", "exit 0");
    tool(
        tools.path(),
        "semgrep",
        r#"printf '%s' '{"results":[],"errors":[],"paths":{"scanned":["src/lib.rs"]}}'"#,
    );
    let (gate, _) = run(
        repo.path(),
        crate::git::Since::MergeBase("HEAD~1"),
        &rust_track(&["apps/src/lib.rs"]),
        &setup(tools.path(), Duration::from_secs(30)),
        run_dir.path(),
    );
    assert!(
        !gate.tracks[0]
            .tool_scans
            .iter()
            .any(|s| s.tool == "semgrep"),
        "{:?}",
        gate.tracks[0].tool_scans
    );
}

#[test]
fn clippy_place_does_not_alias_untracked_package_onto_changed_package() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    git(d, &["init", "-q", "-b", "main"]);
    for pkg in ["", "a/", "b/"] {
        std::fs::create_dir_all(d.join(format!("{pkg}src"))).unwrap();
        std::fs::write(
            d.join(format!("{pkg}Cargo.toml")),
            "[package]\nname = \"p\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        )
        .unwrap();
        std::fs::write(
            d.join(format!("{pkg}src/lib.rs")),
            "pub fn f() -> u8 { 1 }\n",
        )
        .unwrap();
    }
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "init"]);
    // Touch root `src/lib.rs` and `a/src/lib.rs`, leaving `b/src/lib.rs` untouched.
    std::fs::write(d.join("src/lib.rs"), "pub fn f() -> u8 { 2 }\n").unwrap();
    std::fs::write(d.join("a/src/lib.rs"), "pub fn f() -> u8 { 2 }\n").unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "edit root and a"]);

    let top = crate::git::toplevel(d).unwrap();
    let b_warn = serde_json::json!({
        "reason": "compiler-message",
        "manifest_path": top.join("b/Cargo.toml"),
        "message": {
            "level": "warning",
            "code": {"code": "clippy::must_use_candidate"},
            "message": "from package b",
            "spans": [{"file_name": "src/lib.rs", "line_start": 1, "is_primary": true}]
        }
    });

    // 1. Warning from `b/Cargo.toml` on `src/lib.rs` (not in track) MUST NOT suffix-alias onto
    // `a/src/lib.rs` (which IS in track).
    let (tools, run_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    tool(
        tools.path(),
        "cargo",
        &format!("printf '%s\\n' '{b_warn}'; exit 0"),
    );
    let (gate, seeds) = run(
        d,
        crate::git::Since::MergeBase("HEAD~1"),
        &rust_track(&["a/src/lib.rs"]),
        &setup(tools.path(), Duration::from_secs(30)),
        run_dir.path(),
    );
    assert_eq!(gate.tracks[0].status, Status::Pass);
    assert!(seeds.is_empty(), "{seeds:?}");
    let cp = gate.tracks[0]
        .tool_scans
        .iter()
        .find(|s| s.tool == "clippy")
        .expect("clippy scan");
    assert_eq!(cp.files, vec!["a/src/lib.rs"]);
    assert!(cp.findings.is_empty(), "{:?}", cp.findings);

    // 2. Warning from `b/Cargo.toml` on `src/lib.rs` (which exists on disk in `b/`) MUST NOT climb
    // to repo root and be reported on root `src/lib.rs`.
    let run_dir = tempfile::tempdir().unwrap();
    let (gate, seeds) = run(
        d,
        crate::git::Since::MergeBase("HEAD~1"),
        &rust_track(&["src/lib.rs"]),
        &setup(tools.path(), Duration::from_secs(30)),
        run_dir.path(),
    );
    assert_eq!(gate.tracks[0].status, Status::Pass);
    assert!(seeds.is_empty(), "{seeds:?}");
    // Both `b/` and the top hold that name, so the top's file is not vouched for either.
    assert_eq!(scan_of(&gate, "clippy").0, Vec::<String>::new());

    // 3. Without a manifest (`manifest_path: ""`), `place` falls back to `Cx::changed`.
    let no_manifest_warn = serde_json::json!({
        "reason": "compiler-message",
        "manifest_path": "",
        "message": {
            "level": "warning",
            "code": {"code": "clippy::must_use_candidate"},
            "message": "no manifest",
            "spans": [{"file_name": "src/lib.rs", "line_start": 1, "is_primary": true}]
        }
    });
    let (tools, run_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    tool(
        tools.path(),
        "cargo",
        &format!("printf '%s\\n' '{no_manifest_warn}'; exit 0"),
    );
    let (gate, seeds) = run(
        d,
        crate::git::Since::MergeBase("HEAD~1"),
        &rust_track(&["a/src/lib.rs"]),
        &setup(tools.path(), Duration::from_secs(30)),
        run_dir.path(),
    );
    assert_eq!(gate.tracks[0].status, Status::Pass);
    assert_eq!(seeds.len(), 1, "{seeds:?}");
    assert_eq!(seeds[0]["file"], "a/src/lib.rs");
}

/// The files `tool` vouched for over `gate`'s tracks, and the diagnostics it kept.
fn scan_of(gate: &super::Gate, tool: &str) -> (Vec<String>, Vec<ToolDiag>) {
    let scans = || {
        gate.tracks
            .iter()
            .flat_map(|t| &t.tool_scans)
            .filter(|s| s.tool == tool)
    };
    (
        scans().flat_map(|s| s.files.clone()).collect(),
        scans().flat_map(|s| s.findings.clone()).collect(),
    )
}

/// The diagnostic that vouches for nothing in `file`: a warning the gate could not place.
fn unplaced(file: &str) -> ToolDiag {
    ToolDiag {
        file: file.into(),
        rule: String::new(),
        title: String::new(),
    }
}

/// The diagnostic of [`clippy_on`]'s warning, placed at `file`.
fn placed(file: &str) -> ToolDiag {
    ToolDiag {
        file: file.into(),
        rule: "x".into(),
        title: "m".into(),
    }
}

/// The gate over `changed`, each added in the last commit beside `others`, both `(path, text)`,
/// clippy warning at line 1 of `file_name` in the package at `manifest`: the files it vouched for,
/// the diagnostics it kept and the files it seeded.
fn clippy_on(
    others: &[(&str, &str)],
    changed: &[&str],
    (manifest, file_name): (&str, &str),
) -> (Vec<String>, Vec<ToolDiag>, Vec<String>) {
    let dir = tempfile::tempdir().unwrap();
    clippy_in(dir.path(), others, changed, (manifest, file_name))
}

/// [`clippy_on`] in a repository made at `d`.
fn clippy_in(
    d: &std::path::Path,
    others: &[(&str, &str)],
    changed: &[&str],
    (manifest, file_name): (&str, &str),
) -> (Vec<String>, Vec<ToolDiag>, Vec<String>) {
    let write = |p: &str, text: &str| {
        std::fs::create_dir_all(d.join(p).parent().unwrap()).unwrap();
        std::fs::write(d.join(p), text).unwrap();
    };
    git(d, &["init", "-q", "-b", "main"]);
    for (p, text) in others {
        write(p, text);
    }
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "init"]);
    for p in changed {
        write(p, "pub fn f() {}\n");
    }
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "feat: files"]);
    let top = crate::git::toplevel(d).unwrap();
    // Only the run over that package prints it.
    let of = format!("*{manifest}*pedantic*) ;; *{manifest}*");
    let manifest = if manifest.is_empty() {
        String::new()
    } else {
        top.join(manifest).display().to_string()
    };
    let file_name = file_name.replace("$TOP", &top.display().to_string());
    let warn = serde_json::json!({"reason": "compiler-message", "manifest_path": manifest,
        "message": {"level": "warning", "code": {"code": "clippy::x"}, "message": "m",
        "spans": [{"file_name": file_name, "line_start": 1, "is_primary": true}]}});
    let (tools, run_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    tool(
        tools.path(),
        "cargo",
        &format!("case \"$*\" in {of}) printf '%s\\n' '{warn}' ;; esac"),
    );
    let (gate, seeds) = run(
        d,
        crate::git::Since::MergeBase("HEAD~1"),
        &rust_track(changed),
        &setup(tools.path(), Duration::from_secs(30)),
        run_dir.path(),
    );
    assert_eq!(gate.tracks[0].status, Status::Pass, "{gate:?}");
    let (files, findings) = scan_of(&gate, "clippy");
    let seeded = seeds
        .iter()
        .map(|s| s["file"].as_str().unwrap().to_owned())
        .collect();
    (files, findings, seeded)
}

const PACKAGE: &str = "[package]\nname = \"p\"\n";
const FOO_WORKSPACE: &str = "[workspace]\nmembers = [\"foo\"]\n";

/// cargo names a member's file from the workspace root, whatever the package holds of its own under
/// the same name.
#[test]
fn a_members_warning_is_placed_from_its_workspaces_root_past_a_nested_same_named_directory() {
    for ws in ["", "ws/"] {
        let at = |p: &str| format!("{ws}{p}");
        let (root, manifest) = (at("Cargo.toml"), at("foo/Cargo.toml"));
        let (lib, nested) = (at("foo/src/lib.rs"), at("foo/foo/src/lib.rs"));
        // The nested file changed beside the real one, unchanged, and absent.
        for (kept, changed) in [
            (None, vec![lib.as_str(), &nested]),
            (Some(nested.as_str()), vec![lib.as_str()]),
            (None, vec![lib.as_str()]),
        ] {
            let mut others = vec![(root.as_str(), FOO_WORKSPACE), (&manifest, PACKAGE)];
            others.extend(kept.map(|n| (n, "pub fn n() {}\n")));
            let (files, findings, seeded) =
                clippy_on(&others, &changed, (&manifest, "foo/src/lib.rs"));
            assert_eq!(seeded, [lib.as_str()], "{ws:?} {changed:?}");
            assert_eq!(findings, [placed(&lib)], "{ws:?} {changed:?}");
            assert_eq!(files, changed, "{ws:?} {changed:?}");
        }
    }
}

/// A checkout that is itself a member of a workspace above it: the name starts above its top.
#[test]
fn a_warning_named_from_a_workspace_above_the_checkout_is_placed_in_it() {
    let (lib, nested) = ("src/lib.rs", "foo/src/lib.rs");
    for changed in [vec![lib, nested], vec![lib]] {
        let outer = tempfile::tempdir().unwrap();
        std::fs::write(outer.path().join("Cargo.toml"), FOO_WORKSPACE).unwrap();
        let top = outer.path().join("foo");
        std::fs::create_dir(&top).unwrap();
        let others = [("Cargo.toml", PACKAGE)];
        let (files, findings, seeded) =
            clippy_in(&top, &others, &changed, ("Cargo.toml", "foo/src/lib.rs"));
        assert_eq!(seeded, [lib], "{changed:?}");
        assert_eq!(findings, [placed(lib)], "{changed:?}");
        assert_eq!(files, changed);
    }
}

/// rustc prints a `#[path]` module's place as its attribute spells it, `.` and `..` included.
#[test]
fn a_warning_named_through_dot_components_is_placed_at_the_file_it_names() {
    let others = [
        ("Cargo.toml", FOO_WORKSPACE),
        ("foo/Cargo.toml", PACKAGE),
        ("foo/src/sub/mod.rs", ""),
    ];
    for name in [
        "foo/src/./m.rs",
        "./foo/src/m.rs",
        "foo/src/sub/../m.rs",
        "foo/src/sub/../../src/./m.rs",
        "$TOP/foo/src/../src/m.rs",
    ] {
        let (files, findings, seeded) =
            clippy_on(&others, &["foo/src/m.rs"], ("foo/Cargo.toml", name));
        assert_eq!(seeded, ["foo/src/m.rs"], "{name}");
        assert_eq!(findings, [placed("foo/src/m.rs")], "{name}");
        assert_eq!(files, ["foo/src/m.rs"], "{name}");
    }
}

/// Where the workspace is not known — here the package names it itself — a name two directories
/// hold is no place, and neither file is vouched for; a third file of the package still is.
#[test]
fn a_warning_two_directories_could_hold_vouches_for_neither_file() {
    let own = "[package]\nname = \"p\"\nworkspace = \"../..\"\n";
    let others = [
        ("Cargo.toml", "[workspace]\nmembers = [\"mid/p\"]\n"),
        ("mid/Cargo.toml", "[workspace]\n"),
        ("mid/p/Cargo.toml", own),
    ];
    let (lib, nested, third) = (
        "mid/p/src/lib.rs",
        "mid/p/mid/p/src/lib.rs",
        "mid/p/src/a.rs",
    );
    let warn = ("mid/p/Cargo.toml", "mid/p/src/lib.rs");
    let (files, findings, seeded) = clippy_on(&others, &[lib, nested, third], warn);
    assert_eq!(seeded, Vec::<String>::new());
    assert_eq!(files, [third]);
    assert_eq!(findings, [unplaced(nested), unplaced(lib)]);

    // Held by one directory alone, it is that file.
    let (files, findings, seeded) = clippy_on(&others, &[lib, third], warn);
    assert_eq!(seeded, [lib]);
    assert_eq!(files, [lib, third]);
    assert_eq!(findings, [placed(lib)]);
}

/// Two standalone packages, one inside the other: the inner's run names its file from the inner's
/// own directory, where the outer has a file of the same name.
#[test]
fn a_nested_standalone_packages_warning_is_placed_in_that_package() {
    let others = [("Cargo.toml", PACKAGE), ("in/Cargo.toml", PACKAGE)];
    let (top, inner) = ("src/lib.rs", "in/src/lib.rs");
    let (files, findings, seeded) =
        clippy_on(&others, &[inner, top], ("in/Cargo.toml", "src/lib.rs"));
    assert_eq!(seeded, [inner]);
    assert_eq!(files, [inner, top]);
    assert_eq!(findings, [placed(inner)]);
}

/// A warning no file on disk answers to, or cargo named no package of, could be in any of them; one
/// at a file outside the checkout is in none.
#[test]
fn a_warning_that_cannot_be_placed_vouches_for_no_file() {
    let others = [("Cargo.toml", FOO_WORKSPACE), ("foo/Cargo.toml", PACKAGE)];
    let lib = "foo/src/lib.rs";
    for (manifest, name, seeds) in [
        ("foo/Cargo.toml", "src/gone.rs", 0),
        ("foo/Cargo.toml", "<generated>", 0),
        ("", "src/lib.rs", 1),
    ] {
        let (files, findings, seeded) = clippy_on(&others, &[lib], (manifest, name));
        assert_eq!(seeded.len(), seeds, "{manifest:?} {name}");
        assert_eq!(files, Vec::<String>::new(), "{manifest:?} {name}");
        assert_eq!(findings, [unplaced(lib)], "{manifest:?} {name}");
    }
    let outside = "/rustc/0/library/core/src/lib.rs";
    let (files, findings, seeded) = clippy_on(&others, &[lib], ("foo/Cargo.toml", outside));
    assert_eq!((seeded.len(), findings.len()), (0, 0));
    assert_eq!(files, [lib]);
}

/// Two standalone packages, `b` compiling a file of `a` through `#[path]`: what `b`'s run says of
/// that file is kept beside `a`'s clean scan of it.
#[test]
fn a_warning_on_another_packages_file_is_kept_by_the_run_that_reported_it() {
    let others = [("a/Cargo.toml", PACKAGE), ("b/Cargo.toml", PACKAGE)];
    let (files, findings, _) = clippy_on(
        &others,
        &["a/src/x.rs", "b/src/lib.rs"],
        ("b/Cargo.toml", "$TOP/b/src/../../a/src/x.rs"),
    );
    assert_eq!(files, ["a/src/x.rs", "b/src/lib.rs"]);
    assert!(findings.contains(&placed("a/src/x.rs")), "{findings:?}");
}

/// The Nix gate's scans over changed `a.nix`, `statix` and `deadnix` running these scripts, and
/// how many seeds they gave.
fn nix_scans(statix: &str, deadnix: &str) -> (super::Gate, usize) {
    let (repo, tools, run_dir) = (
        nix_repo(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    tool(tools.path(), "nix", "exit 0");
    tool(tools.path(), "statix", statix);
    tool(tools.path(), "deadnix", deadnix);
    let (gate, seeds) = run(
        repo.path(),
        crate::git::Since::MergeBase("HEAD~1"),
        &[Track::new("nix", vec!["a.nix".into()])],
        &setup(tools.path(), Duration::from_secs(30)),
        run_dir.path(),
    );
    assert_eq!(gate.tracks[0].status, Status::Pass, "{gate:?}");
    (gate, seeds.len())
}

/// statix 0.6.0's answer on a file it could not parse: exit 1 and a lint of code 0.
#[test]
fn a_file_statix_could_not_parse_is_seeded_but_not_vouched_for() {
    let (gate, seeds) = nix_scans(
        r#"printf '%s' '{"file":"a.nix","report":[{"name":"syntax_error","note":"Syntax error","code":0,"severity":"Error","diagnostics":[{"at":{"from":{"line":1,"column":7}},"message":"Unexpected end of file"}]}]}'; exit 1"#,
        "exit 0",
    );
    assert_eq!(seeds, 1);
    assert_eq!(scan_of(&gate, "statix"), (vec![], vec![]));
    assert_eq!(scan_of(&gate, "deadnix").0, ["a.nix"]);
}

#[test]
fn a_deadnix_report_on_no_changed_file_vouches_for_none() {
    let (gate, seeds) = nix_scans(
        "exit 0",
        r#"printf '%s\n' '{"file":"elsewhere/a.nix","results":[{"column":1,"line":1,"message":"Unused lambda pattern: self"}]}'"#,
    );
    assert_eq!(seeds, 0);
    assert_eq!(scan_of(&gate, "deadnix"), (vec![], vec![]));
    assert_eq!(scan_of(&gate, "statix").0, ["a.nix"]);
}

#[test]
fn a_semgrep_result_on_no_changed_file_vouches_for_none() {
    let repo = rust_repo();
    std::fs::create_dir_all(repo.path().join("semgrep")).unwrap();
    let (tools, run_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    tool(tools.path(), "cargo", "exit 0");
    tool(
        tools.path(),
        "semgrep",
        r#"printf '%s' '{"results":[{"path":"elsewhere/lib.rs","check_id":"r","start":{"line":1},"extra":{"severity":"WARNING","message":"m"}}],"errors":[]}'"#,
    );
    let (gate, _) = run(
        repo.path(),
        crate::git::Since::MergeBase("HEAD~1"),
        &rust_track(&["src/lib.rs"]),
        &setup(tools.path(), Duration::from_secs(30)),
        run_dir.path(),
    );
    assert_eq!(scan_of(&gate, "semgrep"), (vec![], vec![]));
}
