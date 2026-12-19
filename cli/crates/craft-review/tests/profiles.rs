//! The profiles of one run: each changed file to one profile (Rust, Nix, SQL, or the general lenses
//! for any other source), a scout and a plan per profile over its own files, the lens rounds shared,
//! and one dedup, one verification and one verdict over every profile's findings.

mod common;

use std::path::Path;

use common::{git, ids, lens, opts, prompt_of, scout, submit, titled, verdict};
use craft_review::step;
use serde_json::{Value, json};

/// A repository whose `origin/main` is its first commit, with `files` added after it.
fn repo_with(files: &[&str]) -> tempfile::TempDir {
    let pairs: Vec<(&str, &str)> = files.iter().map(|f| (*f, "x = 1\n")).collect();
    repo_holding(&pairs)
}

/// A repository whose `origin/main` is its first commit, with each file of `files` added after it
/// holding its text.
#[expect(
    clippy::unwrap_used,
    reason = "a step of the tests, failing loudly like them"
)]
fn repo_holding(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    git(d, &["init", "-q", "-b", "main"]);
    std::fs::write(d.join("README.md"), "x\n").unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "init"]);
    git(d, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    for (f, text) in files {
        let path = d.join(f);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "feat: add f, which never fails"]);
    dir
}

/// The task of `step` with `id`.
#[expect(
    clippy::unwrap_used,
    reason = "a step of the tests, failing loudly like them"
)]
fn task<'a>(step: &'a Value, id: &str) -> &'a Value {
    step["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == json!(id))
        .unwrap()
}

/// Starts a run over `repo` into `out`; its run directory and first step.
#[expect(
    clippy::unwrap_used,
    reason = "a step of the tests, failing loudly like them"
)]
fn start(repo: &Path, out: &Path) -> (std::path::PathBuf, Value) {
    let s = step::start(&opts(repo, out)).unwrap();
    (out.join("run"), s)
}

#[test]
fn a_typescript_only_diff_is_reviewed_by_the_general_lenses() {
    let repo = repo_with(&["web/app.ts"]);
    let out = tempfile::tempdir().unwrap();
    let (run, s) = start(repo.path(), out.path());
    assert_eq!(
        ids(&s),
        ["scout-general"],
        "planned, not INCOMPLETE, and no agent sent to warm the index: {s}"
    );
    let p = prompt_of(task(&s, "scout-general"));
    for want in [
        "You are scouting a source diff",
        "-- ':(literal)web/app.ts'",
        "payments/amounts/ledger → money",
    ] {
        assert!(p.contains(want), "{want}: {p}");
    }

    let s = submit(
        &run,
        json!({"scout-general": scout("small", &["security"])}),
    );
    assert_eq!(
        ids(&s),
        [
            "lens-general-security-r1",
            "lens-general-correctness-r1",
            "lens-general-intent-r1",
            "lens-general-tests-r1",
            "lens-general-design-r1",
            "lens-general-maintainability-r1"
        ]
    );
    assert!(
        task(&s, "lens-general-security-r1")
            .get("agentType")
            .is_none(),
        "the general lenses run on the host's default agent"
    );
    let p = prompt_of(task(&s, "lens-general-security-r1"));
    for want in [
        "RULE ID (required field): this profile has no rule catalog",
        "You are the **security** review lens for a source diff",
        "Load the review-rules skill for the rubric.",
        "SLICE: security: injection, authz/authn gaps",
        "-- ':(literal)web/app.ts'",
    ] {
        assert!(p.contains(want), "{want}: {p}");
    }
    assert!(
        !p.contains("skill's rules.md"),
        "no catalog to hunt in: {p}"
    );

    let mut f = titled("High", 1, "token logged");
    f["file"] = json!("web/app.ts");
    let s = submit(
        &run,
        json!({"lens-general-security-r1": lens("security", &[f]), "lens-general-correctness-r1": lens("correctness", &[]),
               "lens-general-intent-r1": lens("intent", &[]), "lens-general-tests-r1": lens("tests", &[]),
               "lens-general-design-r1": lens("design", &[]), "lens-general-maintainability-r1": lens("maintainability", &[])}),
    );
    assert_eq!(ids(&s), ["verify-0-v0", "verify-0-v1"]);
    let v = prompt_of(task(&s, "verify-0-v0"));
    assert!(
        v.contains("SHARED EXCLUSION CATALOG") && !v.contains("skill's fp-rules.md"),
        "no profile catalogue for a profile that ships none: {v}"
    );
    let s = submit(
        &run,
        json!({"verify-0-v0": verdict(false), "verify-0-v1": verdict(false)}),
    );
    assert_eq!(s["verdict"], json!("Block"));
    assert_eq!(s["uncovered"], json!([]));
    let report = std::fs::read_to_string(s["report"].as_str().unwrap()).unwrap();
    assert!(
        report.contains("1 changed file(s), 1 source.") && report.contains("`web/app.ts:1`"),
        "{report}"
    );
    assert!(
        report.contains("the complexity lens did not run: the codebase-memory index is unavailable (no review profile directory) -> the metrics-or-nothing lenses dropped")
            && !report.contains("the general profile's complexity lens"),
        "a run without the index says so, and complexity is no longer left out by construction: {report}"
    );
}

#[test]
fn a_nix_only_diff_runs_the_nix_lenses_on_the_hosts_task_agent() {
    let repo = repo_with(&["flake.nix"]);
    let out = tempfile::tempdir().unwrap();
    let (run, s) = start(repo.path(), out.path());
    assert_eq!(ids(&s), ["scout-nix"]);
    let s = submit(&run, json!({"scout-nix": scout("small", &["purity"])}));
    // A new .nix file is a module of its own: the design lens joins.
    assert_eq!(
        ids(&s),
        [
            "lens-nix-purity-r1",
            "lens-nix-correctness-r1",
            "lens-nix-intent-r1",
            "lens-nix-design-r1"
        ]
    );
    for id in ids(&s) {
        assert!(
            task(&s, &id).get("agentType").is_none(),
            "{id}: on the host's task agent"
        );
    }
    let p = prompt_of(task(&s, "lens-nix-purity-r1"));
    for want in [
        "for a Nix diff",
        "Load the nix-review skill for the rubric.",
        "the matching catalog ID from the nix-review skill's rules.md",
        "-- '*.nix' 'flake.lock'",
    ] {
        assert!(p.contains(want), "{want}: {p}");
    }
    let s = submit(
        &run,
        json!({"lens-nix-purity-r1": lens("purity", &[]), "lens-nix-correctness-r1": lens("correctness", &[]),
               "lens-nix-intent-r1": lens("intent", &[]),
               "lens-nix-design-r1": lens("design", &[])}),
    );
    assert_eq!(s["verdict"], json!("Approve"));
    let report = std::fs::read_to_string(s["report"].as_str().unwrap()).unwrap();
    assert!(
        report.contains("Plan: small diff, full review, at most 1 round(s). Lenses planned: purity, correctness, intent, design; ran: purity, correctness, intent, design."),
        "{report}"
    );
    assert!(
        !report.contains("complexity"),
        "no general profile, no word of its complexity lens: {report}"
    );
}

/// Every task of `step` answered: each lens with what `found` gives it, nothing for the rest.
fn round(step: &Value, found: &dyn Fn(&str) -> Vec<Value>) -> Value {
    let pairs: serde_json::Map<String, Value> = ids(step)
        .into_iter()
        .map(|id| {
            let a = lens(&id, &found(&id));
            (id, a)
        })
        .collect();
    Value::Object(pairs)
}

/// What the first round of the mixed diff finds: one Rust finding, one general.
fn mixed_found(id: &str) -> Vec<Value> {
    match id {
        "lens-rust-errors-r1" => vec![titled("High", 1, "f returns 1")],
        "lens-general-security-r1" => {
            let mut f = titled("Medium", 1, "token logged");
            if let Some(o) = f.as_object_mut() {
                o.insert("file".into(), json!("web/app.ts"));
            }
            vec![f]
        }
        _ => Vec::new(),
    }
}

/// The first round of the mixed diff: a lens the profiles share is one check over their parts, each
/// refinement for its own files (realm @nick/craft, node #845).
fn shared_checks(s: &Value) {
    let shared = task(s, "lens-rust-intent-r1");
    assert_eq!(shared["label"], json!("lens:rust+nix+general:intent r1"));
    let p = prompt_of(shared);
    assert!(
        p.contains("for a Rust and Nix and source diff")
            && p.contains("-- '*.rs' '*.nix' 'flake.lock' ':(literal)web/app.ts'`")
            && p.contains("Rust REFINEMENT, for files matching `*.rs` only")
            && p.contains("Nix REFINEMENT, for files matching `*.nix`, `flake.lock` only"),
        "one check over the three parts, each refinement for its files: {p}"
    );
    assert_eq!(
        task(s, "lens-rust-tests-r1")["label"],
        json!("lens:rust+general:tests r1"),
        "Nix excludes tests: no check of it over the Nix part"
    );
}

#[test]
fn a_mixed_diff_plans_each_profile_over_its_own_files_and_settles_one_pool() {
    let repo = repo_with(&[
        "src/lib.rs",
        "flake.nix",
        "web/app.ts",
        "Makefile",
        "web/package.json",
    ]);
    let out = tempfile::tempdir().unwrap();
    common::sized(repo.path(), "medium");
    let (run, s) = start(repo.path(), out.path());
    assert_eq!(ids(&s), ["scout-rust", "scout-nix", "scout-general"]);
    let general = prompt_of(task(&s, "scout-general"));
    assert!(
        general.contains("-- ':(literal)web/app.ts'") && !general.contains("lib.rs"),
        "the general scout reads only its own files: {general}"
    );

    // Rust plans two rounds, Nix and general one: round 2 is Rust's alone. A lens the profiles
    // share runs once over all their parts (realm @nick/craft, node #845).
    let s = submit(
        &run,
        json!({"scout-rust": scout("medium", &["errors"]), "scout-nix": scout("small", &["purity"]),
               "scout-general": scout("small", &["security"])}),
    );
    assert_eq!(
        ids(&s),
        [
            "lens-rust-errors-r1",
            "lens-rust-correctness-r1",
            "lens-rust-intent-r1",
            "lens-rust-tests-r1",
            "lens-rust-design-r1",
            "lens-rust-maintainability-r1",
            "lens-nix-purity-r1",
            "lens-general-security-r1",
        ]
    );
    shared_checks(&s);
    let s = submit(&run, round(&s, &mixed_found));
    assert_eq!(
        ids(&s),
        ["lens-rust-errors-r2"],
        "only the profile with rounds left and new findings runs again, and of it only the lens \
         that found something"
    );
    let s = submit(&run, round(&s, &|_| Vec::new()));
    assert_eq!(
        ids(&s),
        ["dedup-rust-nix-general"],
        "one dedup over every profile's findings"
    );

    let s = submit(&run, json!({"dedup-rust-nix-general": {"groups": []}}));
    assert_eq!(ids(&s), ["verify-0-v0", "verify-0-v1", "verify-batch-0"]);
    let rust = prompt_of(task(&s, "verify-0-v0"));
    assert!(rust.contains("rust-review skill's fp-rules.md"), "{rust}");
    let batch = prompt_of(task(&s, "verify-batch-0"));
    assert!(
        batch.contains("INDEPENDENT source review findings"),
        "{batch}"
    );

    let s = submit(
        &run,
        json!({"verify-0-v0": verdict(false), "verify-0-v1": verdict(false),
               "verify-batch-0": {"verdicts": [{"index": 0, "refuted": false, "citedLineMatches": true, "reachable": true, "premiseSupported": true, "behaviourIntended": false, "narrowEdgeCase": false, "testStrengthOnly": false, "harmSupported": false, "confirmedHarmLevel": "none", "reason": "seen"}]}}),
    );
    assert_eq!(
        s["verdict"],
        json!("Block (PARTIAL COVERAGE)"),
        "one verdict over every profile, marked for the manifest no lens read"
    );
    assert_eq!(
        s["uncovered"],
        json!(["Makefile", "web/package.json"]),
        "project configuration goes to no profile"
    );
    let report = std::fs::read_to_string(s["report"].as_str().unwrap()).unwrap();
    for want in [
        "5 changed file(s), 1 Rust, 1 Nix, 1 source.",
        "Plan (rust): medium diff",
        "Plan (nix): small diff",
        "Plan (general): small diff",
        "`src/lib.rs:1`",
        "`web/app.ts:1`",
    ] {
        assert!(report.contains(want), "{want}: {report}");
    }
}

#[test]
fn a_sql_diff_runs_both_sql_lenses_on_the_default_agent() {
    let repo = repo_with(&["db/migrations/0002_add.sql"]);
    let out = tempfile::tempdir().unwrap();
    let (run, s) = start(repo.path(), out.path());
    assert_eq!(ids(&s), ["scout-sql"]);
    assert!(prompt_of(task(&s, "scout-sql")).contains("You are scouting a SQL diff"));
    let s = submit(&run, json!({"scout-sql": scout("small", &["sql-queries"])}));
    assert_eq!(
        ids(&s),
        ["lens-sql-sql-queries-r1", "lens-sql-sql-migrations-r1"]
    );
    for id in ids(&s) {
        assert!(
            task(&s, &id).get("agentType").is_none(),
            "{id}: the default agent"
        );
    }
    let p = prompt_of(task(&s, "lens-sql-sql-migrations-r1"));
    for want in [
        "for a SQL diff",
        "Load the sql-review skill for the rubric.",
        "the matching catalog ID from the sql-review skill's rules.md",
        "CREATE INDEX takes SHARE",
        "-- '*.sql'",
    ] {
        assert!(p.contains(want), "{want}: {p}");
    }
}

#[test]
fn a_query_string_on_a_changed_rust_line_adds_the_queries_lens() {
    let repo = repo_holding(&[(
        "src/db.rs",
        "pub async fn n(p: &sqlx::PgPool) {\n    sqlx::query(\"SELECT count(*) FROM jobs\").execute(p).await.ok();\n}\n",
    )]);
    let out = tempfile::tempdir().unwrap();
    let (run, _) = start(repo.path(), out.path());
    let s = submit(&run, json!({"scout-rust": scout("small", &["errors"])}));
    assert!(
        ids(&s).contains(&"lens-rust-sql-queries-r1".to_owned()),
        "{:?}",
        ids(&s)
    );
    let p = prompt_of(task(&s, "lens-rust-sql-queries-r1"));
    for want in [
        "Load the sql-review skill for the rubric",
        "the matching catalog ID from the sql-review skill's rules.md",
    ] {
        assert!(p.contains(want), "{want}: {p}");
    }
    assert!(!p.contains("rust-review"), "not its host's rubric: {p}");
    let mut f = titled("High", 2, "count read outside the transaction");
    f["file"] = json!("src/db.rs");
    let found = move |id: &str| {
        if id == "lens-rust-sql-queries-r1" {
            vec![f.clone()]
        } else {
            Vec::new()
        }
    };
    let s = submit(&run, round(&s, &found));
    let v = prompt_of(task(&s, "verify-0-v0"));
    assert!(
        v.contains("SHARED EXCLUSION CATALOG") && !v.contains("rust-review skill's fp-rules.md"),
        "its verifier reads no Rust exclusions: {v}"
    );

    let plain = repo_with(&["src/lib.rs"]);
    let out = tempfile::tempdir().unwrap();
    let (run, _) = start(plain.path(), out.path());
    let s = submit(&run, json!({"scout-rust": scout("small", &["errors"])}));
    assert!(!ids(&s).iter().any(|i| i.contains("sql")), "{:?}", ids(&s));
}

/// A profile whose lens only repeated, in the same round, what another profile's lens found first
/// added nothing new: it goes dry though its lens is marked to run again (realm @nick/craft, node
/// #625).
#[test]
fn a_profile_that_only_repeated_another_profiles_finding_goes_dry() {
    // Both parts medium by the lines the binary counts, so each plans a second round (node #655).
    let medium = "// note\n".repeat(100);
    let repo = repo_holding(&[("src/lib.rs", &medium), ("web/app.ts", &medium)]);
    let out = tempfile::tempdir().unwrap();
    let (run, _) = start(repo.path(), out.path());
    let s = submit(
        &run,
        json!({"scout-rust": scout("medium", &["errors"]), "scout-general": scout("medium", &["security"])}),
    );
    let state: Value =
        serde_json::from_str(&std::fs::read_to_string(run.join("state.json")).unwrap()).unwrap();
    for t in state["tracks"].as_array().unwrap() {
        assert_eq!(
            t["plan"]["maxRounds"],
            json!(2),
            "{}: a second round allowed",
            t["profile"]
        );
    }
    let same = |id: &str| match id {
        "lens-rust-errors-r1" | "lens-general-correctness-r1" => {
            vec![titled("High", 1, "f returns 1")]
        }
        _ => Vec::new(),
    };
    let s = submit(&run, round(&s, &same));
    assert_eq!(
        ids(&s),
        ["lens-rust-errors-r2"],
        "the general profile found nothing new to it: no round 2 of its own"
    );
}
