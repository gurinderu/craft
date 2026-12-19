use serde_json::json;

use crate::plan::Plan;
use crate::prompts::{PromptContext, ReScope};

/// A plan of `intent`, picking `errors`, naming `AGENTS.md` its rule.
fn plan(intent: &str) -> Plan {
    serde_json::from_value(json!({"sizeBucket": "small", "lenses": ["errors"], "maxRounds": 1,
        "verifyVotes": 1, "isLibrary": false, "securitySensitive": false, "intent": intent,
        "spec": "", "churn": [], "repoRules": ["AGENTS.md"], "surfaceDropped": [], "lightSkipped": []}))
    .unwrap()
}

/// A first review's prompt context at craft 1.
fn ctx() -> PromptContext {
    PromptContext {
        repo: "/r".into(),
        base: "origin/main".into(),
        craft_version: Some("1".into()),
        ..PromptContext::default()
    }
}

/// `AGENTS.md` at blob `blob`.
fn rules(blob: &str) -> Vec<(String, String)> {
    vec![("AGENTS.md".into(), blob.into())]
}

/// The digest of `lens` of the Rust profile under `c`, `p` and the rules `r`.
fn digest(c: &PromptContext, lens: &str, p: &Plan, r: &[(String, String)]) -> String {
    let rust = crate::profile::Profile::load("rust").unwrap();
    super::brief_digest(c, (&rust, lens), p, "src", r)
}

/// A judging lens; a metrics lens, whose prompt carries its graph's numbers; negative-space, whose
/// prompt carries the spec; and a lens that reads the external systems' sources.
const LENSES: [&str; 4] = ["errors", "complexity", "negative-space", "concurrency"];

/// A change made to a first review's context, plan or rules.
type Change = fn(&mut PromptContext, &mut Plan, &mut Vec<(String, String)>);

/// Each lens's digest after `change`.
fn after(change: Change) -> [String; 4] {
    let (mut c, mut p, mut r) = (ctx(), plan("i"), rules("b1"));
    change(&mut c, &mut p, &mut r);
    LENSES.map(|l| digest(&c, l, &p, &r))
}

#[test]
fn an_input_its_source_gives_moves_the_brief() {
    let base = after(|_, _, _| {});
    assert!(base.iter().all(|d| d.len() == 64), "{base:?}");
    assert_eq!(base, after(|_, _, _| {}), "stable");
    assert_eq!(digest(&ctx(), "no-such-lens", &plan("i"), &[]), "");
    assert_ne!(
        digest(&ctx(), "tests", &plan("i"), &rules("b1")),
        base[0],
        "another lens"
    );
    let moved: [(&str, Change); 5] = [
        ("craft's version", |c, _, _| {
            c.craft_version = Some("2".into());
        }),
        ("strict", |c, _, _| c.strict = true),
        ("an external system", |c, _, _| {
            c.sources.prepared = vec![system("v2", "/run/a/sources/k")];
        }),
        ("a rule file's blob", |_, _, r| *r = rules("b2")),
        ("another rule file", |_, _, r| {
            r.push(("CLAUDE.md".into(), "b3".into()));
        }),
    ];
    for (what, change) in moved {
        let now = after(change);
        for (l, (a, b)) in LENSES.iter().zip(base.iter().zip(&now)) {
            assert_ne!(a, b, "{what}: {l}");
        }
    }
    let at = |rev: &str| {
        let mut c = ctx();
        c.sources.prepared = vec![system(rev, "/run/a/sources/k")];
        LENSES.map(|l| digest(&c, l, &plan("i"), &rules("b1")))
    };
    assert_ne!(at("v1"), at("v2"), "an external system's revision");
    let mut mutants = ctx();
    mutants.mutants = true;
    let tests = |c: &PromptContext| digest(c, "tests", &plan("i"), &rules("b1"));
    assert_ne!(
        tests(&mutants),
        tests(&ctx()),
        "the mutants run, a run option"
    );
}

/// An external system `k` at `rev`, prepared in `dir`.
fn system(rev: &str, dir: &str) -> crate::sources::Prepared {
    crate::sources::Prepared {
        system: "k".into(),
        rev: rev.into(),
        dir: dir.into(),
    }
}

/// A consumers list cut past its budget — forty lines of one symbol —, kept at `file` and missing
/// the callers `gap` names.
fn cut_list(file: &str, gap: &str) -> crate::consumers::Consumers {
    let sites: Vec<_> = (1..=40)
        .map(|i| json!({"file": format!("src/c{i}.rs"), "line": i, "text": "f()", "from": ["name search"]}))
        .collect();
    serde_json::from_value(json!({"sources": ["name search"], "file": file,
        "symbols": [{"name": "f", "file": "src/a.rs", "line": 1, "sites": sites}],
        "graphUnasked": [gap], "metricsUnread": [format!("src/a.rs ({gap})")]}))
    .unwrap()
}

#[test]
fn this_run_s_own_paths_leave_the_brief_as_it_was() {
    let with = |list: crate::consumers::Consumers, dir: &str| {
        let mut c = ctx();
        c.consumers = list;
        c.sources.prepared = vec![system("v1", dir)];
        LENSES.map(|l| digest(&c, l, &plan("i"), &rules("b1")))
    };
    let gap = "g (not asked: the time bound)";
    let one = cut_list("/runs/r1/consumers.json", gap);
    let block = crate::consumers::lens_block(&one).unwrap();
    assert!(
        block.contains("/runs/r1/consumers.json"),
        "the cut block names its run's file: {block}"
    );
    let two = cut_list("/runs/r2/consumers.json", gap);
    assert_eq!(
        with(one, "/runs/r1/sources/k"),
        with(two, "/runs/r2/sources/k"),
        "the same list, read by two runs"
    );
}

/// An edit of a consumers list.
type Edit = fn(&mut crate::consumers::Consumers);

#[test]
fn a_consumers_list_built_otherwise_at_one_head_moves_the_brief_of_a_lens_it_briefs() {
    let with = |list: crate::consumers::Consumers| {
        let mut c = ctx();
        c.consumers = list;
        LENSES.map(|l| digest(&c, l, &plan("i"), &rules("b1")))
    };
    let whole = || {
        let mut l = cut_list("/runs/r2/consumers.json", "");
        l.graph_unasked.clear();
        l.metrics_unread.clear();
        l.sources = vec!["name search".into(), crate::consumers::GRAPH.into()];
        l
    };
    let full = with(whole());
    let changes: [(&str, Edit); 4] = [
        ("cut by the time bound", |l| {
            l.graph_unasked = vec!["g (not asked: the time bound)".into()];
        }),
        ("built without the graph", |l| {
            l.sources = vec!["name search".into()];
            l.graph_skipped = "the graph's index is older than the base".into();
        }),
        ("a caller line fewer", |l| {
            l.symbols[0].sites.pop();
        }),
        ("capped", |l| l.capped = 3),
    ];
    for (what, change) in changes {
        let mut l = whole();
        change(&mut l);
        let now = with(l);
        for (lens, (a, b)) in LENSES.iter().zip(full.iter().zip(&now)) {
            assert_ne!(a, b, "{what}: {lens}");
        }
    }
    let general = crate::profile::Profile::load("general").unwrap();
    let errors = |list: crate::consumers::Consumers| {
        let mut c = ctx();
        c.consumers = list;
        super::brief_digest(&c, (&general, "errors"), &plan("i"), "src", &rules("b1"))
    };
    let mut cut = whole();
    cut.capped = 3;
    assert_eq!(
        errors(whole()),
        errors(cut),
        "a lens the list does not brief"
    );
}

#[test]
fn the_report_s_word_that_the_graph_s_answer_was_reused_leaves_the_brief_as_it_was() {
    let with = |list: crate::consumers::Consumers| {
        let mut c = ctx();
        c.consumers = list;
        LENSES.map(|l| digest(&c, l, &plan("i"), &rules("b1")))
    };
    let asked = cut_list("/runs/r1/consumers.json", "");
    let mut reused = asked.clone();
    reused.graph_reused = "not asked again: this head's answer was kept at 2026-01-01T00:00:00.000Z, and that answer was taken".into();
    assert_eq!(with(asked), with(reused));
}

#[test]
fn the_framing_and_the_scout_s_own_words_leave_the_brief_as_it_was() {
    let base = after(|_, _, _| {});
    let kept: [(&str, Change); 7] = [
        ("a rescan's framing", |c, _, _| {
            c.re_review = ReScope::Rescan;
        }),
        ("a fix round's framing", |c, _, _| {
            c.re_review = ReScope::Fixes;
        }),
        ("intent", |_, p, _| p.intent = "j".into()),
        ("spec, which follows from the head", |_, p, _| {
            p.spec = "s".into();
        }),
        ("hot files", |_, p, _| p.churn = vec!["src/a.rs".into()]),
        ("the scout's naming of the rules", |_, p, _| {
            p.repo_rules = vec!["docs/RULES.md".into()];
        }),
        ("the base as named", |c, _, _| c.base = "main".into()),
    ];
    for (what, change) in kept {
        assert_eq!(after(change), base, "{what}");
    }
}

#[test]
fn a_judging_lens_is_briefed_by_its_template_and_negative_space_by_its_own() {
    use sha2::{Digest, Sha256};
    let p = crate::profile::Profile::load("general").unwrap();
    let (c, plan, r) = (ctx(), plan("i"), rules("b1"));
    let want = |lens: &str, template: &str| {
        let spec = p.lens(lens).unwrap();
        let t = crate::content::text(template).unwrap();
        let inputs = crate::prompts::briefing(&c, (&p, lens), &plan, "src").unwrap();
        let exact = ("general", false, &r, Vec::<(&str, &str)>::new());
        let rubric = p.rubric_of(lens);
        let briefed = json!([t, spec.brief_text().unwrap(), rubric, "1", exact, inputs]);
        let digest = Sha256::digest(briefed.to_string().as_bytes());
        digest
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    };
    let got = |lens: &str| super::brief_digest(&c, (&p, lens), &plan, "src", &r);
    assert_eq!(got("errors"), want("errors", "lens"));
    assert_eq!(
        got("negative-space"),
        want("negative-space", "lens-negative-space")
    );
}

#[test]
fn brief_digest_hashes_exact_inlined_rubric_bytes_and_changes_on_any_rubric_edit() {
    let rust = crate::profile::Profile::load("rust").unwrap();
    let (c, p, r) = (ctx(), plan("i"), rules("b1"));
    let mut inputs = crate::prompts::briefing(&c, (&rust, "correctness"), &p, "src").unwrap();
    let inlined_rules = inputs.get("rules").expect("inlined review-rules").clone();
    let inlined_rubric = inputs.get("rubric").expect("inlined rust rubric").clone();
    assert!(inlined_rules.contains("=== INLINED RUBRIC: review-rules ==="));
    assert!(inlined_rubric.contains("=== INLINED RUBRIC: rust-review ==="));
    assert!(inlined_rubric.contains("SAF-001"));

    let digest_of = |vars: &crate::content::Vars| {
        let spec = rust.lens("correctness").unwrap();
        let exact = (&rust.id, c.strict, &r, Vec::<(&str, &str)>::new());
        let briefed = vec![
            json!(crate::content::text("lens").unwrap()),
            json!(spec.brief_text().unwrap()),
            json!(rust.rubric_of("correctness")),
            json!("1"),
            json!(exact),
            json!(vars),
            super::consumers_part(&c.consumers),
        ];
        super::hash_briefed(&briefed)
    };

    let original = super::brief_digest(&c, (&rust, "correctness"), &p, "src", &r);
    assert_eq!(original, digest_of(&inputs));

    // Mutating a single byte of the inlined rubric must change the digest.
    let mut mutated_rubric = inlined_rubric;
    mutated_rubric.push('!');
    inputs.insert("rubric".into(), mutated_rubric);
    assert_ne!(
        original,
        digest_of(&inputs),
        "changing inlined rubric bytes must invalidate brief_digest"
    );
}

#[test]
fn a_rule_file_is_named_by_its_blob_at_the_head_else_by_its_content() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let git = |args: &[&str]| {
        let ok = std::process::Command::new("git")
            .arg("-C")
            .arg(d)
            .args(args)
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@x")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@x")
            .output()
            .unwrap();
        assert!(ok.status.success(), "git {args:?}");
        String::from_utf8(ok.stdout).unwrap().trim().to_owned()
    };
    git(&["init", "-q", "-b", "main"]);
    std::fs::write(d.join("AGENTS.md"), "one\n").unwrap();
    git(&["add", "."]);
    git(&["commit", "-qm", "one"]);
    let h1 = git(&["rev-parse", "HEAD"]);
    std::fs::write(d.join("AGENTS.md"), "two\n").unwrap();
    git(&["commit", "-qam", "two"]);
    let h2 = git(&["rev-parse", "HEAD"]);
    std::fs::write(d.join("LOCAL.md"), "x\n").unwrap();
    let names = vec!["LOCAL.md".to_owned(), "AGENTS.md".to_owned()];
    let at = |h: &str| super::rule_sources(d, h, &names);
    let (one, two) = (at(&h1), at(&h2));
    assert_eq!(one.len(), 2);
    assert_eq!(one[0].0, "AGENTS.md", "sorted by path");
    assert_eq!(one[0].1.len(), 40, "a blob: {one:?}");
    assert_ne!(one[0], two[0], "the rule file's blob moved");
    assert!(
        one[1].1.starts_with("file:"),
        "untracked, by content: {one:?}"
    );
    assert_eq!(one[1], two[1]);
    // A lens's read at each head is briefed by the rule file's blob there.
    let read_at = |h: &str, intent: &str| {
        let mut r = kept_run(d, h, intent);
        crate::read::keep(d, &mut r, &["t".to_owned()]);
        r.read.entries[0].brief.clone()
    };
    assert_ne!(read_at(&h1, "i"), read_at(&h2, "i"), "a changed rule file");
    assert_eq!(
        read_at(&h1, "i"),
        read_at(&h1, "j"),
        "the scout's intent alone"
    );
}

/// A run over the repository at `repo`, read at `head`, whose one answered lens task reads
/// `src/a.rs` under a plan of `intent` naming `AGENTS.md` its rule.
fn kept_run(repo: &std::path::Path, head: &str, intent: &str) -> crate::state::RunState {
    use crate::state::{STATE_VERSION, Task, TaskKind, TaskState};
    let mut r: crate::state::RunState = serde_json::from_value(json!({
        "version": STATE_VERSION,
        "context": {"repo": repo, "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": "1"},
        "diff": {"base": "origin/main", "mergeBase": "m", "head": head, "dirty": false,
                 "files": ["src/a.rs"], "stat": "", "log": ""},
        "tracks": [{"profile": "rust", "files": ["src/a.rs"], "plan": plan(intent)}],
        "uncovered": [], "light": false, "phase": "lenses", "tasks": [],
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [], "settled": [], "notes": [], "notRun": []
    }))
    .unwrap();
    let kind = TaskKind::Lens {
        profile: "rust".into(),
        lens: "errors".into(),
        round: 1,
        slice: None,
        with: Vec::new(),
    };
    let mut t = Task::new(
        "t".into(),
        "t".into(),
        "p".into(),
        craft_step::Model::Opus,
        json!({}),
        kind,
    );
    t.state = TaskState::Answered;
    r.tasks = vec![t];
    r
}
