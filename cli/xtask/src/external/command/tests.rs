//! The command with `gh` replaced by fixtures: no network.

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};

use craft_store::js::Js;
use serde_json::{Value, json};

use super::run;
use crate::external::Deps;
use crate::external::fixtures::{comment_json, merged, sha};
use crate::external::options::USAGE;

mod atomic;
mod discovery;
mod input_errors;
mod json_report;
mod pages;
mod reviewers;
mod terminal;

fn pr_view() -> Value {
    json!({
        "author": { "login": "pr-author" },
        "headRefName": "feat/x",
        "headRepository": { "name": "repo" },
        "headRepositoryOwner": { "login": "example" },
        "isCrossRepository": false,
        "commits": [{ "oid": sha(1) }, { "oid": sha(2) }],
        "reviews": [{ "author": { "login": "ext-reviewer" }, "body": "round", "submittedAt": "2026-10-02T12:01:00Z", "commit": { "oid": sha(2) } }],
    })
}

fn at(over: &Value) -> Value {
    merged(
        json!({ "line": 41, "original_commit_id": sha(2), "created_at": "2026-10-02T12:00:00Z", "html_url": null }),
        over,
    )
}

fn comments() -> Value {
    json!([[
        comment_json(
            1,
            "FR-RACE-abc123 must-fix: lock guard dropped before write",
            &at(&json!({}))
        ),
        comment_json(
            2,
            "not a finding",
            &at(&json!({ "user": { "login": "pr-author" }, "line": 1 }))
        ),
    ]])
}

const LEDGER: &str = r#"[{"fp":"fp000001","file":"src/a.rs","line":40,"severity":"High","tier":"confirmed","disposition":"open","title":"lock guard dropped before write","why":""},{"fp":"fp000002","file":"src/z.rs","line":9,"severity":"Medium","tier":"confirmed","disposition":"open","title":"unrelated","why":""}]"#;

/// A store with this repository's run and, on a branch of the same name, another repository's.
fn store(dir: &Path) -> String {
    let runs = dir.join("runs");
    fs::create_dir_all(&runs).unwrap();
    let foreign = r#"[{"fp":"foreign1","file":"src/a.rs","line":40,"severity":"High","tier":"confirmed","title":"lock guard dropped","why":""}]"#;
    let rec = |ts: &str, project: &str, ledger: &str| {
        format!(
            r#"{{"name":"review","ts":"{ts}","project":"{project}","branch":"feat/x","head":"{}","ledger":{ledger}}}"#,
            sha(2)
        )
    };
    fs::write(
        runs.join("2026-10-01T00-00-01Z-review.json"),
        rec("2026-10-01T00-00-01Z", "/work/other", foreign),
    )
    .unwrap();
    fs::write(
        runs.join("2026-10-01T00-00-00Z-review.json"),
        rec("2026-10-01T00-00-00Z", "/work/repo", LEDGER),
    )
    .unwrap();
    runs.display().to_string()
}

fn remotes(d: &str) -> Result<String, String> {
    match d {
        "/work/repo" => Ok("origin\tgit@github.com:example/repo.git (fetch)\n".to_owned()),
        "/work/gone" => Err("the checkout is gone".to_owned()),
        _ => Ok("origin\thttps://github.com/example/other (fetch)\n".to_owned()),
    }
}

struct Ran {
    code: u8,
    out: String,
    err: String,
}

/// The command over `gh` answering `comments` and `view`, the calls it made kept in `calls`.
fn go(
    argv: &[String],
    comments: &Value,
    view: &Value,
    calls: &RefCell<Vec<Vec<String>>>,
    home: &Path,
) -> Ran {
    let gh = |args: &[String]| {
        calls.borrow_mut().push(args.to_vec());
        Ok(Js::from(if args[0] == "api" { comments } else { view }))
    };
    with_gh(argv, &|| Some(home.to_path_buf()), &gh)
}

fn with_gh(
    argv: &[String],
    home: &dyn Fn() -> Option<PathBuf>,
    gh: &dyn Fn(&[String]) -> Result<Js, String>,
) -> Ran {
    let deps = Deps {
        gh,
        remotes_of: &remotes,
        repo_key: &|d| d.trim_end_matches('/').to_owned(),
        home,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(argv, &deps, &mut out, &mut err).unwrap();
    Ran {
        code,
        out: String::from_utf8(out).unwrap(),
        err: String::from_utf8(err).unwrap(),
    }
}

fn args(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| (*s).to_owned()).collect()
}

fn base(runs: &str) -> Vec<String> {
    args(&["--repo", "example/repo", "--pr", "7", "--runs-dir", runs])
}

#[test]
fn missing_home_requires_an_explicit_runs_dir() {
    let r = with_gh(
        &args(&["--repo", "example/repo", "--pr", "7"]),
        &|| None,
        &|_| panic!("called gh without a store"),
    );
    assert_eq!(r.code, 1);
    assert!(r.out.is_empty());
    assert_eq!(
        r.err,
        "cannot determine home directory; pass --runs-dir <dir>\n"
    );
}

#[test]
fn a_bad_command_line_is_a_usage_error_exit_2_and_gh_is_never_called() {
    let repo_required = "--repo <owner/name> is required";
    for (argv, why) in [
        (&[][..], repo_required),
        (&["--pr", "7"], repo_required),
        (
            &["--repo", "example/repo"],
            "at least one --pr <n> is required",
        ),
        (
            &["--repo", "example/repo", "--pr", "x"],
            "--pr x: not a PR number",
        ),
        (
            &["--repo", "example/repo", "--pr", "07"],
            "--pr 07: not a PR number",
        ),
        (&["--repo", "not a repo", "--pr", "7"], repo_required),
        (
            &["--repo", "example/repo", "--pr", "7", "--bogus"],
            "Unknown option '--bogus'",
        ),
        (
            &["--repo", "example/repo", "--pr", "7", "stray"],
            "Unexpected argument 'stray'. This command does not take positional arguments",
        ),
        (
            &["--repo", "example/repo", "--pr"],
            "Option '--pr <value>' argument missing",
        ),
        (
            &["--repo", "example/repo", "--pr", "--bogus"],
            "Option '--pr <value>' argument is ambiguous: give it as --pr=<value>",
        ),
        (
            &["--repo", "example/repo", "--pr", "7", "--id-regex", "("],
            "(: regex parse error:\n    (\n    ^\nerror: unclosed group",
        ),
    ] {
        let r = with_gh(
            &args(argv),
            &|| panic!("looked up home before parsing"),
            &|_| panic!("called gh before parsing"),
        );
        assert_eq!(r.code, 2, "{argv:?}: {}", r.err);
        assert!(r.out.is_empty(), "{argv:?}: {}", r.out);
        assert_eq!(r.err, format!("{why}\n{USAGE}\n"), "{argv:?}");
    }
    let r = with_gh(
        &args(&[
            "--repo=example/repo",
            "--pr=7",
            "--pr",
            "8",
            "--runs-dir=/none",
        ]),
        &|| None,
        &|_| panic!("called gh without a store"),
    );
    assert_eq!(
        (r.code, r.err.as_str()),
        (1, "no run store at /none\n"),
        "the = form reads as the spaced one"
    );
}

#[test]
fn without_decisions_each_finding_lists_its_ranked_candidates() {
    let dir = tempfile::tempdir().unwrap();
    let runs = store(dir.path());
    let calls = RefCell::new(Vec::new());
    let mut argv = base(&runs);
    argv.extend(args(&["--id-regex", "FR-[A-Z]+-[0-9a-f]{6}"]));
    let r = go(&argv, &comments(), &pr_view(), &calls, dir.path());
    assert_eq!(r.code, 0, "{}", r.err);
    assert_eq!(
        *calls.borrow(),
        [
            args(&[
                "api",
                "repos/example/repo/pulls/7/comments",
                "--paginate",
                "--slurp"
            ]),
            args(&[
                "pr",
                "view",
                "7",
                "--repo",
                "example/repo",
                "--json",
                "reviews,headRefName,commits,author,headRepository,headRepositoryOwner,isCrossRepository"
            ]),
        ]
    );
    let expected = format!(
        "projects: /work/repo\n\n## PR 7 feat/x reviewers=ext-reviewer findings=1 excluded=0 skippedNoId=0 runs=1\n\
         reviewer: ext-reviewer (default: every commenter but the PR author and bots), format generic: 1 finding(s) parsed, 1 with a severity\n\
         delta runs: 0 (not counted as coverage)\n\
         FR-RACE-abc123 [must-fix] src/a.rs:41 — 1 candidate(s)\n  0.625 2026-10-01T00-00-00Z {} fp000001 src/a.rs:40 High/confirmed lock guard dropped before write\n",
        sha(2).get(..8).unwrap()
    );
    assert_eq!(r.out, expected);
}

#[test]
fn with_decisions_buckets_counts_and_the_precision_side_and_json_and_the_cache_spares_gh() {
    let dir = tempfile::tempdir().unwrap();
    let runs = store(dir.path());
    let decisions = dir.path().join("decisions.json");
    fs::write(&decisions, r#"{"7:FR-RACE-abc123":{"matches":[{"rec":"2026-10-01","fp":"fp000001","reason":"same guard"}],"note":"n1"},"7:FR-GONE-000000":{}}"#).unwrap();
    let json_out = dir.path().join("out.json");
    let cache = dir.path().join("cache");
    let mut argv = base(&runs);
    for (k, v) in [
        ("--reviewer", "ext-reviewer"),
        ("--id-regex", "FR-[A-Z]+-[0-9a-f]{6}"),
    ] {
        argv.extend(args(&[k, v]));
    }
    argv.extend(args(&[
        "--decisions",
        decisions.to_str().unwrap(),
        "--json",
        json_out.to_str().unwrap(),
        "--cache-dir",
        cache.to_str().unwrap(),
    ]));
    let calls = RefCell::new(Vec::new());
    let r = go(&argv, &comments(), &pr_view(), &calls, dir.path());
    assert_eq!(r.code, 0, "{}", r.err);
    for line in [
        "FR-RACE-abc123 [must-fix] src/a.rs:41 -> SEEN_CONFIRMED (n1)",
        "craft confirmed Medium+ the reviewer never raised: 1\n  fp000002 [Medium] src/z.rs:9 unrelated (first 2026-10-01T00-00-00Z)",
        "\nCOUNTS (pr|severity|bucket):\n7|must-fix|SEEN_CONFIRMED 1\nALL|must-fix|SEEN_CONFIRMED 1\nWARNING: decision 7:FR-GONE-000000 matches no finding\n",
    ] {
        assert!(r.out.contains(line), "{line}\n--\n{}", r.out);
    }
    let saved = fs::read_to_string(&json_out).unwrap();
    assert!(saved.starts_with("{\n \"projects\": [\n  \"/work/repo\"\n ],\n \"prs\": {\n  \"7\": {\n   \"head\": \"feat/x\","), "{saved}");
    let saved: Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(
        saved["prs"]["7"]["craftOnly"],
        json!([{
            "fp": "fp000002", "file": "src/z.rs", "line": 9, "sev": "Medium",
            "disp": "open", "title": "unrelated", "firstRun": "2026-10-01T00-00-00Z"
        }])
    );
    assert_eq!(
        saved["prs"]["7"]["results"][0]["matches"][0]["reason"],
        "same guard"
    );
    assert_eq!(saved["unmatchedDecisions"], json!(["7:FR-GONE-000000"]));
    assert_eq!(calls.borrow().len(), 2);
    let cached = fs::read_to_string(cache.join("example_repo-7.comments.json")).unwrap();
    assert!(
        cached.starts_with("[{") && cached.contains(r#""id":2,"#),
        "the pages flattened, compact: {cached}"
    );
    let again = with_gh(
        &argv,
        &|| panic!("looked up home despite --runs-dir"),
        &|args| panic!("warm cache called gh {args:?}"),
    );
    assert_eq!(again.code, 0, "{}", again.err);
    assert_eq!(again.out, r.out);
}

#[test]
fn a_missing_decisions_file_a_bucket_that_is_not_one_or_no_run_store_fail_with_exit_1() {
    let dir = tempfile::tempdir().unwrap();
    let runs = store(dir.path());
    let bad = dir.path().join("bad.json");
    fs::write(&bad, r#"{"7:x":{"bucket":"SEEN"}}"#).unwrap();
    let none = dir.path().join("none.json");
    let list = dir.path().join("list.json");
    fs::write(&list, "[]").unwrap();
    for (file, msg) in [
        (&none, "No such file"),
        (&bad, "7:x: bucket \"SEEN\" is not one of SEEN_CONFIRMED, "),
        (&list, "not an object of \"<pr>:<id>\" decisions"),
    ] {
        let mut argv = base(&runs);
        argv.extend(args(&["--decisions", file.to_str().unwrap()]));
        let r = go(
            &argv,
            &comments(),
            &pr_view(),
            &RefCell::new(Vec::new()),
            dir.path(),
        );
        assert_eq!(r.code, 1);
        assert!(r.err.contains(msg), "{}", r.err);
    }
    let r = go(
        &args(&["--repo", "example/repo", "--pr", "7"]),
        &comments(),
        &pr_view(),
        &RefCell::new(Vec::new()),
        dir.path(),
    );
    assert_eq!(r.code, 1);
    assert_eq!(
        r.err,
        format!(
            "no run store at {}\n",
            dir.path().join(".craft/runs").display()
        )
    );
}

#[test]
fn an_unreadable_record_is_counted_on_stderr_and_project_names_the_checkout() {
    let dir = tempfile::tempdir().unwrap();
    let runs = store(dir.path());
    fs::write(
        Path::new(&runs).join("2026-10-09T00-00-00Z-review.json"),
        "{",
    )
    .unwrap();
    let mut argv = base(&runs);
    argv.extend(args(&["--project", "/elsewhere"]));
    let r = go(
        &argv,
        &comments(),
        &pr_view(),
        &RefCell::new(Vec::new()),
        dir.path(),
    );
    assert_eq!(r.code, 0, "{}", r.err);
    assert_eq!(r.err, format!("1 unreadable record(s) in {runs} skipped\n"));
    assert!(r.out.starts_with("projects: /elsewhere\n"), "{}", r.out);
    assert!(
        r.out.contains(" runs=0\n"),
        "the store holds no run of that checkout: {}",
        r.out
    );
}

#[test]
fn project_uses_the_normalized_key_to_select_the_stored_run() {
    let dir = tempfile::tempdir().unwrap();
    let mut argv = base(&store(dir.path()));
    argv.extend(args(&["--project", "/work/other/"]));
    let r = go(
        &argv,
        &comments(),
        &pr_view(),
        &RefCell::default(),
        dir.path(),
    );
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(r.out.starts_with("projects: /work/other\n"), "{}", r.out);
    assert!(r.out.contains(" foreign1 "), "{}", r.out);
    assert!(!r.out.contains(" fp000001 "), "{}", r.out);
}

#[test]
fn no_recorded_project_is_a_checkout_of_the_repo_exit_1_naming_project() {
    let dir = tempfile::tempdir().unwrap();
    let runs = store(dir.path());
    let mut argv = args(&["--repo", "example/nothing", "--pr", "7", "--runs-dir"]);
    argv.push(runs.clone());
    let r = go(
        &argv,
        &comments(),
        &pr_view(),
        &RefCell::new(Vec::new()),
        dir.path(),
    );
    assert_eq!(r.code, 1);
    assert_eq!(
        r.err,
        format!(
            "no project in {runs} is a checkout of example/nothing (by its git remotes): name the checkout with --project\n"
        )
    );
}

#[test]
fn no_external_finding_is_never_silent() {
    let dir = tempfile::tempdir().unwrap();
    let runs = store(dir.path());
    let mut view = pr_view();
    view["reviews"] = json!([]);
    let mut cached = base(&runs);
    cached.extend(args(&["--cache-dir", dir.path().to_str().unwrap()]));
    let r = go(
        &cached,
        &json!([[]]),
        &view,
        &RefCell::new(Vec::new()),
        dir.path(),
    );
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(r.out.contains("\nWARNING: reviewer: none found (default: every commenter but the PR author and bots), format generic: 0 finding(s) parsed, 0 with a severity\n"), "{}", r.out);
    let calls = RefCell::default();
    let again = go(&cached, &Value::Null, &Value::Null, &calls, dir.path());
    assert_eq!(again.code, 0, "{}", again.err);
    assert_eq!(again.out, r.out);
    assert!(calls.borrow().is_empty());
    let mut named = base(&runs);
    named.extend(args(&[
        "--reviewer",
        "ext-reviewer",
        "--id-regex",
        "FR-[A-Z]+-[0-9a-f]{6}",
    ]));
    let r = go(
        &named,
        &comments(),
        &pr_view(),
        &RefCell::new(Vec::new()),
        dir.path(),
    );
    assert!(
        !r.out.contains("reviewer: "),
        "a named reviewer with findings needs no line: {}",
        r.out
    );
}

/// fluence-review posting from the PR author's own account: measured only when --reviewer names that account.
#[test]
fn fluence_reviews_marks_from_the_authors_account_need_reviewer_and_set_pre_existing_aside() {
    let dir = tempfile::tempdir().unwrap();
    let runs = store(dir.path());
    let author = |id, body: &str, over: Value| {
        comment_json(
            id,
            body,
            &at(&merged(json!({ "user": { "login": "pr-author" } }), &over)),
        )
    };
    let fluence = json!([[
        author(
            11,
            "Important: lock guard dropped before write\n\nTrigger: An equal-revision mismatch returns another 409.\n\n<!-- review:request-118fe7079f10b18136ead8b0b3b4d642b9a034574e0ec80aad964d45762b9ec7:1 -->",
            json!({})
        ),
        comment_json(
            12,
            "looks fine to me",
            &at(&json!({ "user": { "login": "second-reviewer" }, "line": 1 }))
        ),
        author(
            13,
            "Pre-existing: Legacy wiring loses its report\n\n<!-- review:request-1e99bd751a66fcb4cccbccef881f6a993f16493d86272a0b2ab6cfe801bf6fc3:1 -->",
            json!({ "path": "src/b.rs", "line": 9 })
        ),
        author(
            14,
            "Fixed in b743def6: the guard now spans the write.",
            json!({ "in_reply_to_id": 11, "created_at": "2026-10-02T12:03:00Z" })
        ),
    ]]);
    let unnamed = go(
        &base(&runs),
        &fluence,
        &pr_view(),
        &RefCell::new(Vec::new()),
        dir.path(),
    );
    assert_eq!(unnamed.code, 1, "{}", unnamed.out);
    assert_eq!(
        unnamed.err,
        "PR 7: no reviewer chosen — fluence-review marks posted only by the PR author pr-author: pass --reviewer pr-author to measure them\n"
    );
    let mut own = base(&runs);
    own.extend(args(&["--reviewer", "pr-author"]));
    let r = go(
        &own,
        &fluence,
        &pr_view(),
        &RefCell::new(Vec::new()),
        dir.path(),
    );
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(
        r.out
            .contains("## PR 7 feat/x reviewers=pr-author findings=1 "),
        "{}",
        r.out
    );
    assert!(r.out.contains("\nreviewer: pr-author (--reviewer), format fluence-review: 1 finding(s) parsed, 1 with a severity, 1 pre-existing set aside\n"), "{}", r.out);
    assert!(
        r.out
            .contains("r11 [important(should-fix)] src/a.rs:41 — 1 candidate(s)"),
        "{}",
        r.out
    );
    assert!(
        !r.out.contains("r13") && !r.out.contains("r14"),
        "{}",
        r.out
    );
    own.extend(args(&["--exclude-regex", "lock guard"]));
    let r = go(
        &own,
        &fluence,
        &pr_view(),
        &RefCell::new(Vec::new()),
        dir.path(),
    );
    assert!(r.out.contains("findings=1 excluded=1 "), "{}", r.out);
    assert!(r.out.contains("r13 [pre-existing] src/b.rs:9"), "{}", r.out);
    assert!(!r.out.contains("set aside"), "{}", r.out);
}
