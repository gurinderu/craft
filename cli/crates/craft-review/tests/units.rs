//! Unit mode end to end (realm @nick/craft, #324, #362): a change across two crates is cut into
//! unit batches, each sliceable lens runs confined to one, the contract lens runs on each crate, and
//! after the round a coordinator answers the lenses' questions — dropping or confirming the findings
//! that depend on them — and reports its own seam findings. A change the mode cannot slice runs in
//! the normal mode with a warning saying why; without the flag a large change is cut by directory as
//! the engine's normal mode cuts it, with no contract lens and no coordinator.

#![expect(
    clippy::unwrap_used,
    reason = "the helpers are steps of the tests, failing loudly like them"
)]

mod common;

use std::fmt::Write as _;
use std::path::Path;

use common::workspace::{body, workspace};
use common::{assert_contains_all, git, ids, lens, opts, prompt_of, scout, submit, verdict};
use craft_review::step::{self, StartOptions};
use serde_json::{Map, Value, json};

fn unit_opts(repo: &Path, out: &Path) -> StartOptions {
    StartOptions {
        unit_scope: true,
        ..opts(repo, out)
    }
}

fn task<'a>(s: &'a Value, id: &str) -> &'a Value {
    s["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == json!(id))
        .unwrap()
}

fn report(s: &Value) -> String {
    std::fs::read_to_string(s["report"].as_str().unwrap()).unwrap()
}

/// A finding of crate b's errors lens at `crates/b/src/f0.rs:<line>`.
fn in_b(title: &str, line: u32) -> Value {
    json!({
        "severity": "High", "title": title, "file": "crates/b/src/f0.rs", "line": line,
        "why": "wrong", "fix": "fix it", "blastRadius": "", "source": "errors", "ruleId": "", "whereChecked": "",
        "harmLevel": "intent-unmet", "harm": "callers break"
    })
}

/// A deferred question about crate a that `title`'s finding depends on.
fn question(title: &str) -> Value {
    json!({"unit": "crates/a", "symbol": "f0", "path": "crates/a/src/f0.rs", "ask": "does f0 close it?",
           "findingTitle": title, "findingFile": "crates/b/src/f0.rs", "blocking": false, "answered": false, "answer": ""})
}

/// Every pending task of `s` answered: a lens with nothing unless `answers` names it.
fn answer_all(s: &Value, answers: &Map<String, Value>) -> Value {
    let all: Map<String, Value> = ids(s)
        .into_iter()
        .map(|id| {
            let a = answers.get(&id).cloned().unwrap_or_else(|| {
                if id.starts_with("dedup-") {
                    json!({"groups": []})
                } else if id.starts_with("verify-") {
                    verdict(false)
                } else {
                    lens("x", &[])
                }
            });
            (id, a)
        })
        .collect();
    Value::Object(all)
}

/// The first round of the two-crate change, large by the lines the binary counts: the scout's pick
/// and the security floor, the sliceable lenses once per crate slice (realm @nick/craft, node #655).
const SLICED: [&str; 19] = [
    "lens-rust-errors-r1-s0",
    "lens-rust-errors-r1-s1",
    "lens-rust-correctness-r1-s0",
    "lens-rust-correctness-r1-s1",
    "lens-rust-intent-r1",
    "lens-rust-tests-r1-s0",
    "lens-rust-tests-r1-s1",
    "lens-rust-design-r1",
    "lens-rust-security-r1-s0",
    "lens-rust-security-r1-s1",
    "lens-rust-concurrency-r1-s0",
    "lens-rust-concurrency-r1-s1",
    "lens-rust-compat-r1",
    "lens-rust-invariants-r1",
    "lens-rust-safety-r1-s0",
    "lens-rust-safety-r1-s1",
    "lens-rust-negative-space-r1",
    "lens-rust-maintainability-r1-s0",
    "lens-rust-maintainability-r1-s1",
];

#[test]
fn a_two_crate_change_is_sliced_judged_by_contract_and_seam_and_its_questions_decided() {
    let repo = workspace(7, 120);
    let out = tempfile::tempdir().unwrap();
    let run = out.path().join("run");
    step::start(&unit_opts(repo.path(), out.path())).unwrap();
    let s = submit(&run, json!({"scout-rust": scout("small", &["errors"])}));
    assert_eq!(
        ids(&s),
        [
            SLICED.as_slice(),
            &["lens-rust-contract-r1-u0", "lens-rust-contract-r1-u1"]
        ]
        .concat()
    );
    let state: Value =
        serde_json::from_str(&std::fs::read_to_string(run.join("state.json")).unwrap()).unwrap();
    assert_eq!(
        (&state["rounds"]["first"], &state["rounds"]["sent"]),
        (&json!(9), &json!(19)),
        "every lens dispatch spends the budget, the units' contracts do not; those a later round may send again make the default base (realm @nick/craft, node #634)"
    );
    let confined = task(&s, "lens-rust-errors-r1-s1");
    assert_eq!(
        confined["label"],
        json!("lens:rust:errors r1 unit:crates/b")
    );
    assert_contains_all(
        &prompt_of(confined),
        &[
            "CRATE SCOPE — this OVERRIDES",
            "you judge and READ the crate rooted at `crates/b/`",
            "':(literal)crates/b/src/f0.rs'",
            "Return {lens, rubricRead[], findings[], questions[], setAside[]};",
        ],
    );
    assert!(!prompt_of(confined).contains("BLOCKING QUESTION"));
    assert_contains_all(
        &prompt_of(task(&s, "lens-rust-contract-r1-u0")),
        &[
            "the **contract** lens of a Rust review",
            "the crate at 'crates/a'",
        ],
    );
    assert!(!prompt_of(task(&s, "lens-rust-intent-r1")).contains("SCOPE —"));

    let (dropped, kept) = ("b leaks the handle a closes", "b ignores a's error");
    let mut found = Map::new();
    found.insert(
        "lens-rust-errors-r1-s1".into(),
        json!({"lens": "errors", "findings": [in_b(dropped, 1), in_b(kept, 2)], "questions": [question(dropped), question(kept)], "setAside": []}),
    );
    let mut s = submit(&run, answer_all(&s, &found));
    // A large plan sends the lens that found something round after round first; answered empty.
    while ids(&s).iter().any(|id| id.starts_with("lens-")) {
        s = submit(&run, answer_all(&s, &Map::new()));
    }
    assert_eq!(ids(&s), ["seam-rust"]);
    assert_contains_all(
        &prompt_of(task(&s, "seam-rust")),
        &[
            "SEAM coordinator of a Rust review",
            "Touched crates: `crates/a`, `crates/b`",
            "\"findingTitle\":\"b leaks the handle a closes\"",
        ],
    );

    let mut seam = in_b("b calls a::f0 with a stale signature", 9);
    seam["file"] = json!("crates/b/src/f1.rs");
    let answer = json!({"answered": 2, "findings": [seam], "dispositions": [
        {"lens": "errors", "findingFile": "crates/b/src/f0.rs", "findingTitle": dropped, "action": "drop", "why": "a closes it on drop"},
        {"lens": "errors", "findingFile": "crates/b/src/f0.rs", "findingTitle": kept, "action": "confirm", "why": "a returns the error"}]});
    let mut s = submit(&run, json!({"seam-rust": answer}));
    while s["done"] == json!(false) {
        s = submit(&run, answer_all(&s, &Map::new()));
    }
    let text = report(&s);
    assert_contains_all(
        &text,
        &[
            "## Unit mode (unitScope)",
            "- rust: 2 slice(s): `unit:crates/a`",
            "the coordinator answered 2 question(s) of 2 asked, reported 1 seam finding(s), and of the dependent findings confirmed 1, dropped 1, converted 0",
            "## Set aside by the seam pass (unitScope)",
            "- drop · High · `crates/b/src/f0.rs:1` · errors · b leaks the handle a closes — a closes it on drop",
            "b ignores a's error",
            "b calls a::f0 with a stale signature",
        ],
    );
    assert!(!text.contains("unit slicing and the contract lens"));
}

#[test]
fn a_change_unit_mode_cannot_slice_runs_in_the_normal_mode_with_its_warning() {
    // The workspace's crates are new, so the design lens joins; the fixture edits an old file.
    for (repo, why, design) in [
        (
            workspace(3, 5),
            "Unit mode skipped, change too small to slice: 6 files — the review ran in the normal mode.",
            true,
        ),
        (
            common::fixture(true),
            "Unit mode found no crate in the Rust change — the review ran in the normal mode.",
            false,
        ),
    ] {
        let out = tempfile::tempdir().unwrap();
        let run = out.path().join("run");
        step::start(&unit_opts(repo.path(), out.path())).unwrap();
        let s = submit(&run, json!({"scout-rust": scout("small", &["errors"])}));
        let mut want = vec![
            "lens-rust-errors-r1",
            "lens-rust-correctness-r1",
            "lens-rust-intent-r1",
            "lens-rust-tests-r1",
        ];
        // A change that adds a crate adds files too: the maintainability lens's signal.
        if design {
            want.extend(["lens-rust-design-r1", "lens-rust-maintainability-r1"]);
        }
        assert_eq!(ids(&s), want);
        let mut s = submit(&run, answer_all(&s, &Map::new()));
        while s["done"] == json!(false) {
            s = submit(&run, answer_all(&s, &Map::new()));
        }
        assert_contains_all(
            &report(&s),
            &["## Unit mode (unitScope)", &format!("⚠️ {why}")],
        );
    }
}

#[test]
fn without_the_flag_a_large_change_is_cut_by_directory_and_a_small_one_not_at_all() {
    let small = workspace(3, 5);
    let out = tempfile::tempdir().unwrap();
    step::start(&opts(small.path(), out.path())).unwrap();
    let s = submit(
        &out.path().join("run"),
        json!({"scout-rust": scout("small", &["errors"])}),
    );
    assert_eq!(
        ids(&s),
        [
            "lens-rust-errors-r1",
            "lens-rust-correctness-r1",
            "lens-rust-intent-r1",
            "lens-rust-tests-r1",
            "lens-rust-design-r1",
            "lens-rust-maintainability-r1"
        ]
    );
    let state: Value =
        serde_json::from_str(&std::fs::read_to_string(out.path().join("run/state.json")).unwrap())
            .unwrap();
    assert_eq!(
        (&state["rounds"]["first"], &state["rounds"]["sent"]),
        (&Value::Null, &json!(6)),
        "every lens dispatch spends the budget; a small plan runs one round, so none of it makes the default base (realm @nick/craft, node #634)"
    );
    let repo = workspace(7, 120);
    let out = tempfile::tempdir().unwrap();
    let run = out.path().join("run");
    step::start(&opts(repo.path(), out.path())).unwrap();
    let s = submit(&run, json!({"scout-rust": scout("small", &["errors"])}));
    // The normal mode's directory slicing: sliceable lenses once per directory slice, the
    // whole-diff ones over everything, no contract lens and no coordinator.
    assert_eq!(ids(&s), SLICED);
    let sliced = prompt_of(task(&s, "lens-rust-errors-r1-s1"));
    assert_contains_all(
        &sliced,
        &[
            "YOUR SLICE: `crates/b` — 7 changed file(s) of a larger diff.",
            "':(literal)crates/b/src/f0.rs'",
        ],
    );
    assert!(!sliced.contains("SCOPE —"));
    let mut s = submit(&run, answer_all(&s, &Map::new()));
    while s["done"] == json!(false) {
        s = submit(&run, answer_all(&s, &Map::new()));
    }
    let text = report(&s);
    assert!(!text.contains("Unit mode"), "{text}");
    assert!(!text.contains("unit mode's choice"), "{text}");
}

#[test]
fn a_profile_is_sliced_over_its_own_files_only() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    git(d, &["init", "-q", "-b", "main"]);
    std::fs::write(d.join("README.md"), "x\n").unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "init"]);
    git(d, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    let files: Vec<String> = (0..20)
        .map(|i| format!("{}/m/f{i}.rs", if i % 2 == 0 { "a" } else { "b" }))
        .chain(["tools/x.py".into()])
        .collect();
    // Enough lines that the Rust part is sliced at all (realm @nick/craft, node #633).
    for f in &files {
        let path = d.join(f);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, body(100)).unwrap();
    }
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "feat: x"]);
    let out = tempfile::tempdir().unwrap();
    let run = out.path().join("run");
    step::start(&opts(d, out.path())).unwrap();
    let s = submit(
        &run,
        json!({"scout-rust": scout("small", &["errors"]), "scout-general": scout("small", &["security"])}),
    );
    let all = ids(&s);
    assert!(
        all.contains(&"lens-rust-errors-r1-s0".to_owned()),
        "{all:?}"
    );
    let general: Vec<&String> = all
        .iter()
        .filter(|id| id.starts_with("lens-general-"))
        .collect();
    assert!(
        !general.is_empty() && general.iter().all(|id| !id.contains("-r1-s")),
        "{general:?}"
    );
    for id in general {
        let p = prompt_of(task(&s, id));
        assert!(!p.contains(".rs'"), "{id}: {p}");
    }
}

/// A thin edit over many directories (realm @nick/craft, node #633): 60 files in 20 crates' worth
/// of directories, six lines each, once got the six directory slices a large change gets, one
/// dispatch per sliceable lens each; cut by its 360 lines it gets one dispatch per lens, each over
/// the whole part.
#[test]
fn a_thin_edit_over_many_directories_sends_one_dispatch_per_lens() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    git(d, &["init", "-q", "-b", "main"]);
    std::fs::write(d.join("README.md"), "x\n").unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "init"]);
    git(d, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    let files: Vec<String> = (0..60)
        .map(|i| format!("crates/c{}/src/f{i}.rs", i % 20))
        .collect();
    for f in &files {
        let path = d.join(f);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, body(6)).unwrap();
    }
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "fix: a thin edit everywhere"]);
    let out = tempfile::tempdir().unwrap();
    let run = out.path().join("run");
    step::start(&opts(d, out.path())).unwrap();
    let s = submit(&run, json!({"scout-rust": scout("medium", &["errors"])}));
    let all = ids(&s);
    let lenses: Vec<&String> = all.iter().filter(|id| id.starts_with("lens-")).collect();
    assert!(
        lenses.iter().all(|id| !id.contains("-r1-s")),
        "no slice: {lenses:?}"
    );
    assert_eq!(lenses.len(), LENSES_ONCE, "{lenses:?}");
    let p = prompt_of(task(&s, "lens-rust-errors-r1"));
    assert!(
        !p.contains("YOUR SLICE"),
        "the whole part, not a slice: {p}"
    );
}

/// The lens dispatches of the plan over that thin edit, one per lens.
const LENSES_ONCE: usize = 6;

/// The slices of the Rust part of the change `edit` makes on `before`, as the run's start cut them.
fn slices_of(before: &[(String, String)], edit: impl Fn(&Path)) -> Vec<String> {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    git(d, &["init", "-q", "-b", "main"]);
    // The host's own settings must not do the reader's work: no rename detection unless it asks
    // for it, and paths quoted unless it reads them unquoted.
    git(d, &["config", "diff.renames", "false"]);
    git(d, &["config", "core.quotePath", "true"]);
    std::fs::write(d.join("README.md"), "x\n").unwrap();
    for (f, text) in before {
        let path = d.join(f);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "init"]);
    git(d, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    edit(d);
    git(d, &["add", "-A"]);
    git(d, &["commit", "-qm", "fix: the edit"]);
    let out = tempfile::tempdir().unwrap();
    step::start(&opts(d, out.path())).unwrap();
    craft_review::state::load(&out.path().join("run"))
        .unwrap()
        .units
        .slices("rust")
        .iter()
        .map(|s| s.key.clone())
        .collect()
}

/// The lines that cut a part are git's own count of the change (realm @nick/craft, node #633): a
/// moved file counts its edit, not its whole text, so twenty files moved across directories with a
/// line changed each are one dispatch per lens; a path git would quote, a non-ASCII one, counts
/// its lines all the same, so a large change in such files is still sliced.
#[test]
fn a_move_counts_its_edit_and_a_quoted_path_its_lines() {
    let old: Vec<(String, String)> = (0..20)
        .map(|i| (format!("old/{}/f{i}.rs", i % 2), body(300)))
        .collect();
    let moved = slices_of(&old, |d| {
        for i in 0..20 {
            let to = d.join(format!("new/{}/f{i}.rs", i % 2));
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            let text = std::fs::read_to_string(d.join(format!("old/{}/f{i}.rs", i % 2))).unwrap();
            std::fs::write(&to, text.replacen("f0()", "g0()", 1)).unwrap();
            std::fs::remove_file(d.join(format!("old/{}/f{i}.rs", i % 2))).unwrap();
        }
    });
    assert!(moved.is_empty(), "a move of 40 changed lines: {moved:?}");
    let named = slices_of(&[], |d| {
        for i in 0..14 {
            let to = d.join(format!("é{}/src/fé{i}.rs", i % 2));
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            std::fs::write(to, body(150)).unwrap();
        }
    });
    assert!(named.len() >= 2, "2100 lines in non-ASCII paths: {named:?}");
}

/// Unit mode weighs its batches by the same count (realm @nick/craft, node #829): files moved
/// inside two crates with a line changed each are one batch's worth, not their whole text.
#[test]
fn unit_mode_weighs_a_move_by_its_edit() {
    let dir = workspace(7, 1);
    let d = dir.path();
    git(d, &["config", "diff.renames", "false"]);
    // 300 lines a file, none a public signature, so only the change's lines weigh.
    let text: String = (0..300).map(|i| format!("// line {i}\n")).collect();
    for c in ["a", "b"] {
        for i in 0..7 {
            std::fs::write(d.join(format!("crates/{c}/src/f{i}.rs")), &text).unwrap();
        }
    }
    git(d, &["commit", "-qam", "chore: bodies"]);
    git(d, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    for c in ["a", "b"] {
        for i in 0..7 {
            let from = d.join(format!("crates/{c}/src/f{i}.rs"));
            let to = d.join(format!("crates/{c}/src/moved/f{i}.rs"));
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            let text = std::fs::read_to_string(&from).unwrap();
            std::fs::write(&to, text.replacen("line 0", "first line", 1)).unwrap();
            std::fs::remove_file(from).unwrap();
        }
    }
    git(d, &["add", "-A"]);
    git(d, &["commit", "-qm", "refactor: move"]);
    let out = tempfile::tempdir().unwrap();
    step::start(&unit_opts(d, out.path())).unwrap();
    let units = craft_review::state::load(&out.path().join("run"))
        .unwrap()
        .units;
    let batches = units.slices("rust").len();
    assert!(batches <= 1, "{batches} batches: {units:?}");
}

/// `n` lines, the first `edited` of them changed from the base's, none a public signature.
fn text(n: usize, edited: usize) -> String {
    let mut s = String::new();
    for i in 0..n {
        let word = if i < edited { "edit" } else { "line" };
        writeln!(s, "// {word} {i}").unwrap();
    }
    s
}

/// The unit batches of a change that edits six files in each crate (realm @nick/craft, node #829):
/// crate a's plain ones by 75 lines each (900 changed), crate b's — named by `name` — by 55 each
/// (660 changed), in two modules. All are 300-line files from before the base, so b's edit (660)
/// and its whole text differ: weighed by its 1800 lines b is over the budget alone and split by
/// module. By their edits the two crates are 1560 lines, over the 1500 budget, so two batches,
/// each holding its own crate's files; were b's six to fall back to the 60 lines a file the count
/// missed gets, they would weigh 360 and both crates would pack into one batch.
fn batches_with_b_named(name: fn(usize) -> String) {
    let dir = workspace(7, 1);
    let d = dir.path();
    git(d, &["config", "core.quotePath", "true"]);
    let a = |i: usize| format!("crates/a/src/f{i}.rs");
    // Two modules, so b weighed by its whole text would be split between them.
    let b = |i: usize| format!("crates/b/src/m{}/{}", i % 2, name(i));
    // No public signature anywhere, so only the change's lines weigh.
    for i in 0..7 {
        std::fs::write(d.join(a(i)), text(300, 0)).unwrap();
        std::fs::write(d.join(format!("crates/b/src/f{i}.rs")), text(300, 0)).unwrap();
    }
    for i in 0..6 {
        let path = d.join(b(i));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text(300, 0)).unwrap();
    }
    git(d, &["add", "-A"]);
    git(d, &["commit", "-qm", "chore: bodies"]);
    git(d, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    for i in 0..6 {
        std::fs::write(d.join(a(i)), text(300, 75)).unwrap();
        std::fs::write(d.join(b(i)), text(300, 55)).unwrap();
    }
    git(d, &["commit", "-qam", "fix: the edit"]);
    let out = tempfile::tempdir().unwrap();
    step::start(&unit_opts(d, out.path())).unwrap();
    let units = craft_review::state::load(&out.path().join("run"))
        .unwrap()
        .units;
    let slices = units.slices("rust");
    let keys: Vec<&str> = slices.iter().map(|s| s.key.as_str()).collect();
    assert_eq!(keys, ["unit:crates/a", "unit:crates/b"], "{units:?}");
    let own: [Vec<String>; 2] = [(0..6).map(a).collect(), (0..6).map(b).collect()];
    for (s, files) in slices.iter().zip(&own) {
        for f in files {
            assert!(s.files.contains(f), "{f} in {}: {:?}", s.key, s.files);
        }
    }
}

/// A non-ASCII path, which git quotes in a plain numstat, weighs its own edit in unit mode.
#[test]
fn unit_mode_weighs_a_non_ascii_path_by_its_edit() {
    batches_with_b_named(|i| format!("ünï{i}.rs"));
}

/// A path holding a `"`, which git quotes, weighs its own edit; Windows forbids the name.
#[cfg(unix)]
#[test]
fn unit_mode_weighs_a_path_with_a_double_quote_by_its_edit() {
    batches_with_b_named(|i| format!("say\"hi\"{i}.rs"));
}

/// A path holding a `\`, which git quotes, weighs its own edit; on Windows it is a separator.
#[cfg(unix)]
#[test]
fn unit_mode_weighs_a_path_with_a_backslash_by_its_edit() {
    batches_with_b_named(|i| format!("back\\slash{i}.rs"));
}

/// Data another profile's part holds rides on no unit batch, as that profile's lenses read it; a
/// toolchain file no profile takes still rides on every one (realm @nick/craft, node #891).
#[test]
fn unit_batches_carry_no_data_another_profile_reads_and_keep_what_no_profile_takes() {
    let dir = workspace(7, 120);
    let d = dir.path();
    std::fs::create_dir_all(d.join("content")).unwrap();
    std::fs::write(d.join("content/cases.json"), "{\"a\": 1}\n").unwrap();
    std::fs::write(d.join("rust-toolchain.toml"), "[toolchain]\n").unwrap();
    git(d, &["add", "-A"]);
    git(d, &["commit", "-qm", "chore: data and toolchain"]);
    let out = tempfile::tempdir().unwrap();
    step::start(&unit_opts(d, out.path())).unwrap();
    let state = craft_review::state::load(&out.path().join("run")).unwrap();
    let general = state
        .tracks
        .iter()
        .find(|t| t.profile == "general")
        .unwrap();
    assert!(general.files.contains(&"content/cases.json".to_owned()));
    let slices = state.units.slices("rust");
    assert_eq!(slices.len(), 2, "{slices:?}");
    for s in slices {
        assert!(!s.files.contains(&"content/cases.json".to_owned()), "{s:?}");
        assert!(s.files.contains(&"rust-toolchain.toml".to_owned()), "{s:?}");
    }
}

/// Shared files no profile takes, ten of them, a CI workflow two directories down among them: more
/// than the eight that ride on a slice.
const UNTAKEN: [&str; 10] = [
    "Cargo.lock",
    "clippy.toml",
    "codecov.yml",
    "deny.toml",
    "renovate.json",
    "rust-toolchain.toml",
    "rustfmt.toml",
    ".github/dependabot.yml",
    ".github/workflows/ci.yml",
    ".github/workflows/x.yml",
];

/// `workspace(per_crate, lines)` with `extra` files added in one more commit of the change.
fn workspace_with(per_crate: usize, lines: usize, extra: &[&str]) -> tempfile::TempDir {
    let dir = workspace(per_crate, lines);
    let d = dir.path();
    for f in extra {
        let path = d.join(f);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, format!("# {f}\n")).unwrap();
    }
    git(d, &["add", "-A"]);
    git(d, &["commit", "-qm", "chore: shared files"]);
    dir
}

/// No shared file is read by no lens in unit mode: past the eight that ride on every batch, one no
/// profile takes is partitioned into a slice of its own, and its lens task names it (realm
/// @nick/craft, node #891).
#[test]
fn every_shared_file_no_profile_takes_is_read_by_a_unit_mode_lens() {
    let repo = workspace_with(7, 120, &UNTAKEN);
    let out = tempfile::tempdir().unwrap();
    let run = out.path().join("run");
    step::start(&unit_opts(repo.path(), out.path())).unwrap();
    let s = submit(&run, json!({"scout-rust": scout("small", &["errors"])}));
    let sliced: Vec<String> = s["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|t| {
            t["id"]
                .as_str()
                .unwrap()
                .starts_with("lens-rust-errors-r1-s")
        })
        .map(prompt_of)
        .collect();
    assert!(sliced.len() > 2, "{:?}", ids(&s));
    for f in UNTAKEN {
        let spec = format!("':(literal){f}'");
        assert!(
            sliced.iter().any(|p| p.contains(&spec)),
            "{f} read by no lens task"
        );
    }
    let state = craft_review::state::load(&run).unwrap();
    assert!(craft_review::coverage::gap(&state.uncovered).is_empty());
}

/// The "too small to slice" notice counts the files as the batching counted them: a data file the
/// general profile holds rides on no batch, so one shared file fewer is past the riders' cap.
#[test]
fn a_change_too_small_to_slice_is_counted_as_the_batching_counts_it() {
    let extra: Vec<&str> = UNTAKEN.iter().copied().chain(["a.json"]).collect();
    let repo = workspace_with(3, 5, &extra);
    let out = tempfile::tempdir().unwrap();
    step::start(&unit_opts(repo.path(), out.path())).unwrap();
    let state = craft_review::state::load(&out.path().join("run")).unwrap();
    assert_eq!(
        state.units.notices[0],
        "Unit mode skipped, change too small to slice: 8 files — the review ran in the normal mode.",
        "6 source files and the 2 CI files past the cap"
    );
}
