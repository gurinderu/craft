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
fn gate_result_kept_round_trips_tool_scans_and_defaults_old_json_to_empty() {
    let scan = ToolScan {
        tool: "semgrep".into(),
        files: vec!["src/lib.rs".into()],
        findings: vec![ToolDiag {
            file: "src/lib.rs".into(),
            rule: "rust.no-unwrap".into(),
            title: "avoid unwrap".into(),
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
fn exact_changed_normalizes_backslashes_and_never_aliases_a_nested_file() {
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
        assert_eq!(cx.exact_changed(input), expected, "{input}");
    }

    // The top as Windows spells it, and one that ends in a separator.
    for (top, input) in [
        ("/repo/root/", "/repo/root/src/lib.rs"),
        (r"C:\repo\root", r"C:\repo\root\src\lib.rs"),
        (r"C:\repo\root", "C:/repo/root/src/lib.rs"),
        (r"C:\repo\root\", r"C:\repo\root\src\lib.rs"),
    ] {
        let cx = Cx {
            top: Path::new(top),
            ..cx
        };
        assert_eq!(cx.exact_changed(input), Some("src/lib.rs"), "{top}");
        assert_eq!(cx.exact_changed("src/lib.rs"), Some("src/lib.rs"), "{top}");
    }

    // When only nested files exist, none of them is the one named.
    let nested_only = vec!["a/default.nix".to_owned(), "apps/src/lib.rs".to_owned()];
    let cx_nested = Cx {
        files: &nested_only,
        ..cx
    };
    for input in ["default.nix", r"src\lib.rs"] {
        assert_eq!(cx_nested.exact_changed(input), None, "{input}");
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
        downgraded_from: None,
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
    let (gate, seeds) = run(
        repo.path(),
        crate::git::Since::MergeBase("HEAD~1"),
        &rust_track(&["apps/src/lib.rs", "src/lib.rs"]),
        &setup(tools.path(), Duration::from_secs(30)),
        run_dir.path(),
    );
    assert_eq!(seeded(&seeds), ["src/lib.rs"]);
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
    let (gate, seeds) = run(
        repo.path(),
        crate::git::Since::MergeBase("HEAD~1"),
        &rust_track(&["apps/src/lib.rs", "src/lib.rs"]),
        &setup(tools.path(), Duration::from_secs(30)),
        run_dir.path(),
    );
    assert_eq!(seeded(&seeds), ["src/lib.rs"]);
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

/// The file of each of `seeds`.
fn seeded(seeds: &[serde_json::Value]) -> Vec<&str> {
    seeds.iter().map(|s| s["file"].as_str().unwrap()).collect()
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

/// Which of several reports name no changed file: all of them, or one before or after the changed
/// file's own.
const UNPLACED: [[bool; 2]; 3] = [[true, true], [true, false], [false, true]];

#[test]
fn a_deadnix_report_on_no_changed_file_vouches_for_none() {
    let report = |(i, away): (usize, &bool)| {
        let file = if *away { "elsewhere/a.nix" } else { "a.nix" };
        format!(
            r#"{{"file":"{file}","results":[{{"column":1,"line":1,"message":"Unused lambda pattern: b{i}"}}]}}"#
        )
    };
    for reports in [&[true][..], &UNPLACED[0], &UNPLACED[1], &UNPLACED[2]] {
        let printed: Vec<String> = reports.iter().enumerate().map(report).collect();
        let (gate, seeds) = nix_scans(
            "exit 0",
            &format!("printf '%s\\n' '{}'", printed.join("' '")),
        );
        let placed = reports.iter().filter(|away| !**away).count();
        assert_eq!(seeds, placed, "{reports:?}");
        assert_eq!(scan_of(&gate, "deadnix"), (vec![], vec![]), "{reports:?}");
        assert_eq!(scan_of(&gate, "statix").0, ["a.nix"], "{reports:?}");
    }
}

#[test]
fn a_semgrep_result_on_no_changed_file_vouches_for_none() {
    let repo = rust_repo();
    std::fs::create_dir_all(repo.path().join("semgrep")).unwrap();
    let result = |(i, away): (usize, &bool)| {
        let path = if *away {
            "elsewhere/lib.rs"
        } else {
            "src/lib.rs"
        };
        format!(
            r#"{{"path":"{path}","check_id":"r{i}","start":{{"line":1}},"extra":{{"severity":"WARNING","message":"m"}}}}"#
        )
    };
    for results in [&[true][..], &UNPLACED[0], &UNPLACED[1], &UNPLACED[2]] {
        let printed: Vec<String> = results.iter().enumerate().map(result).collect();
        let (tools, run_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        tool(tools.path(), "cargo", "exit 0");
        let answer = format!(r#"{{"results":[{}],"errors":[]}}"#, printed.join(","));
        tool(tools.path(), "semgrep", &format!("printf '%s' '{answer}'"));
        let (gate, seeds) = run(
            repo.path(),
            crate::git::Since::MergeBase("HEAD~1"),
            &rust_track(&["src/lib.rs"]),
            &setup(tools.path(), Duration::from_secs(30)),
            run_dir.path(),
        );
        let placed = results.iter().filter(|away| !**away).count();
        assert_eq!(seeded(&seeds), vec!["src/lib.rs"; placed], "{results:?}");
        assert_eq!(scan_of(&gate, "semgrep"), (vec![], vec![]), "{results:?}");
    }
}
