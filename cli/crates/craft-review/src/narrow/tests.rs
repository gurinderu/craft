use std::collections::BTreeMap;
use std::path::Path;

use serde_json::{Value, json};

use super::filed::lost;
use super::start::{Ground, begin};
use super::{LensRead, LensReads, Narrow, Start, lines};
use crate::chain::Depth;
use crate::chain::cover::Given;
use crate::consumers::{Consumers, Listed};
use crate::git::Diff;
use crate::git::across::Across;
use crate::git::tests::git;
use crate::plan::Plan;
use crate::profile::Profile;
use crate::prompts::{PromptContext, ReScope};
use crate::rereview::{Chain, Fate, PriorRun, take_unjudged};
use crate::rounds::Dispatch;
use crate::state::{RunState, STATE_VERSION};
use crate::units::Slice;

fn strings(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| (*s).to_owned()).collect()
}

/// A finished run of round 2 over a clean tree at `head` of `repo`.
fn run(repo: &Path, head: &str) -> RunState {
    let mut run: RunState = serde_json::from_value(json!({
        "version": STATE_VERSION,
        "context": {"repo": repo, "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null},
        "diff": {"base": "origin/main", "mergeBase": "mb", "head": head, "dirty": false,
                 "files": [], "stat": "", "log": ""},
        "tracks": [], "light": false, "phase": "done", "tasks": [],
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [], "settled": [], "notes": [], "notRun": []
    }))
    .unwrap();
    run.chain.round = 2;
    run
}

/// A repository of `a.rs` and `b.rs`, `a.rs` changed by its second commit and `b.rs` by its third;
/// the three commits.
fn repo() -> (tempfile::TempDir, [String; 3]) {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    git(d, &["init", "-q", "-b", "main"]);
    let commits = [("a.rs", "1\n"), ("a.rs", "2\n"), ("b.rs", "2\n")].map(|(file, text)| {
        std::fs::write(d.join(file), text).unwrap();
        git(d, &["add", "."]);
        git(d, &["commit", "-qm", "c"]);
        git(d, &["rev-parse", "HEAD"])
    });
    (t, commits)
}

/// A finding no verifier judged is handed on by its ledger row, which says all a verifier is owed it
/// for: at Low, two lenses agreeing on it and the harm it claims.
#[test]
fn an_unjudged_finding_is_owed_a_verifier_by_its_row_at_this_depth() {
    let finding = |severity: &str, harm: &str| {
        let f = json!({"severity": severity, "title": "t", "file": "a.rs", "line": 1, "why": "w",
                       "source": "errors", "sources": ["errors", "tests"], "tier": "unverified",
                       "harm": "rows lost", "harmLevel": harm});
        crate::rereview::PriorFinding {
            row: crate::ledger::LedgerRow::open(&f),
            fate: Fate::Unverified,
            located: false,
            contradicts: None,
            downgraded_from: None,
        }
    };
    let mut resolved = finding("High", "data-loss");
    resolved.fate = Fate::Resolved;
    let mut chain = Chain {
        priors: vec![
            finding("Low", "data-loss"),
            finding("Low", "self-healing"),
            resolved,
            finding("Medium", "self-healing"),
        ],
        ..Chain::default()
    };
    let (out, note) = take_unjudged(&mut chain, false);
    let severities: Vec<&Value> = out.iter().map(|f| &f["severity"]).collect();
    assert_eq!(severities, ["Low", "Medium"]);
    assert!(note.unwrap().starts_with("2 finding(s)"));
    let fates: Vec<Fate> = chain.priors.iter().map(|p| p.fate).collect();
    let taken = Fate::Reverify;
    assert_eq!(fates, [taken, Fate::Unverified, Fate::Resolved, taken]);
    assert_eq!(take_unjudged(&mut chain, false), (Vec::new(), None));
}

/// What an incomplete round lost beyond a lens and a verifier its ledger names: the round after it
/// may lean on none of its reads.
#[test]
fn what_a_round_lost_holds_the_next() {
    let (t, [.., head]) = repo();
    let clean = || run(t.path(), &head);
    let why = |run: &RunState| lost(run, t.path());
    assert_eq!(why(&clean()), None);

    let mut dirty = clean();
    dirty.diff.dirty = true;
    assert!(
        why(&dirty)
            .unwrap()
            .starts_with("round 2 read uncommitted changes")
    );

    let mut moved = clean();
    moved.diff.head = "0".repeat(40);
    assert!(why(&moved).unwrap().contains("its tree moved"));

    let mut across = clean();
    across.diff.across = Some(Across::default());
    assert_eq!(why(&across), None, "no merge was read across");
    across.diff.across = Some(Across {
        synthetic: "s".into(),
        ..Across::default()
    });
    assert!(why(&across).unwrap().contains("across a merge"));

    let mut thinned = clean();
    let refuted =
        |votes: u64| json!([{"tier": "refuted", "severity": "High", "votesDiscarded": votes}]);
    thinned.settled = serde_json::from_value(refuted(0)).unwrap();
    assert_eq!(why(&thinned), None);
    thinned.settled = serde_json::from_value(refuted(1)).unwrap();
    assert!(
        why(&thinned)
            .unwrap()
            .contains("refuted a finding on a panel")
    );

    let units = |questions: Value, seam: Value| {
        let mut run = clean();
        run.units = serde_json::from_value(json!({"asked": true, "tracks": [{
            "profile": "rust", "slices": [], "units": ["a"], "questions": questions, "seam": seam
        }]}))
        .unwrap();
        run
    };
    let seam = serde_json::to_value(crate::units::Seam::default()).unwrap();
    let open = json!([{"answered": false}]);
    assert!(
        why(&units(open.clone(), Value::Null))
            .unwrap()
            .contains("unanswered")
    );
    assert_eq!(
        why(&units(json!([]), Value::Null)),
        None,
        "nothing was asked"
    );
    assert_eq!(why(&units(json!([{"answered": true}]), Value::Null)), None);
    assert_eq!(why(&units(open, seam)), None, "the coordinator answered");
}

fn plan(rules: &[&str]) -> Plan {
    serde_json::from_value(json!({
        "sizeBucket": "small", "lenses": ["errors"], "maxRounds": 1, "verifyVotes": 1,
        "isLibrary": false, "securitySensitive": false, "intent": "", "spec": "",
        "churn": ["a.rs", "b.rs"], "repoRules": rules, "surfaceDropped": [], "lightSkipped": []
    }))
    .unwrap()
}

/// What the start of `d`, the only dispatch planned, is judged by after round 1.
fn ground<'a>(cwd: &'a Path, range: &'a str, d: &Dispatch<'_>) -> Ground<'a> {
    Ground {
        cwd,
        range,
        round: 1,
        planned: [d.key()].into(),
        touched: BTreeMap::new(),
        moved: BTreeMap::new(),
        renamed: BTreeMap::new(),
    }
}

/// Where the errors lens over `own` starts after `read` was left of it; `blind`, when git could not
/// say what the range's start changed since that reading's (`moved`) or which files that reading's
/// range renamed (`renamed`).
fn started(
    repo: &Path,
    range: &str,
    (own, rules): (&[&str], &[&str]),
    read: &[LensRead],
    blind: &str,
) -> Result<Start, String> {
    let (profile, plan) = (Profile::rust().map_err(|e| e.to_string())?, plan(rules));
    let d = Dispatch {
        profile: &profile,
        plan: &plan,
        lens: "errors",
        own: strings(own),
        slice: None,
        start: None,
    };
    let mut ground = ground(repo, range, &d);
    match blind {
        "moved" => drop(ground.moved.insert(read[0].from.clone(), None)),
        "renamed" => {
            let ends = (read[0].from.clone(), Some(read[0].through.clone()));
            ground.renamed.insert(ends, None);
        }
        _ => {}
    }
    ground.start(&d, read)
}

/// A complete read of the errors lens over `files` in round 1.
fn read(files: &[&str], from: &str, through: &str) -> LensRead {
    LensRead {
        profile: "rust".into(),
        lens: "errors".into(),
        files: strings(files),
        rules: strings(&["b.rs", "RULES"]),
        from: from.into(),
        through: through.into(),
        round: 1,
        ..LensRead::default()
    }
}

#[test]
fn a_dispatch_starts_where_it_was_read_through_only_when_nothing_goes_unread() {
    let (t, [first, second, third]) = repo();
    let start = |own: &[&str], rules: &[&str], r: &LensRead, range: &str| {
        started(t.path(), range, (own, rules), std::slice::from_ref(r), "")
    };
    // `b.rs` came after what was read, and no commit of the range before touched it.
    let s = start(
        &["a.rs", "b.rs"],
        &["RULES"],
        &read(&["a.rs"], &first, &second),
        &first,
    );
    let s = s.unwrap();
    assert_eq!((s.commit.as_str(), s.round), (second.as_str(), 1));
    assert_eq!(s.files, ["b.rs"]);
    // Nothing of its part changed since.
    let s = start(&["a.rs"], &[], &read(&["a.rs"], &first, &second), &first).unwrap();
    assert!(s.files.is_empty());
    // Read from further back than this range, which starts at the same text of it.
    let far = read(&["b.rs"], &first, &third);
    start(&["b.rs"], &[], &far, &second).unwrap();

    let whole = |r: Result<Start, String>, why: &str| {
        let got = r.unwrap_err();
        assert!(got.contains(why), "{why}: {got}");
    };
    let all = read(&["a.rs", "b.rs"], &first, &third);
    whole(
        start(&["a.rs", "c.rs"], &[], &all, &first),
        "`c.rs` was in the range",
    );
    let less = read(&["b.rs"], &first, &second);
    whole(
        start(&["a.rs", "b.rs"], &[], &less, &first),
        "`a.rs` was in the range",
    );
    whole(
        start(&["a.rs"], &[], &read(&["a.rs"], &second, &third), &first),
        "as far back",
    );
    whole(
        start(
            &["a.rs"],
            &["b.rs"],
            &read(&["a.rs"], &first, &second),
            &first,
        ),
        "rules `b.rs` as they stand",
    );
    whole(
        start(&["a.rs"], &["NEW"], &all, &first),
        "rules `NEW` as they stand",
    );
    let other = LensRead {
        lens: "tests".into(),
        ..all.clone()
    };
    whole(start(&["a.rs"], &[], &other, &first), "no complete read");
    // Where the range starts now, `a.rs` is not what it was where the reading started.
    let early = read(&["a.rs"], &first, &third);
    whole(start(&["a.rs"], &[], &early, &second), "`a.rs` is not");
    let near = read(&["a.rs"], &first, &second);
    let blind = |to: &str| {
        started(
            t.path(),
            &first,
            (&["a.rs"], &[]),
            std::slice::from_ref(&near),
            to,
        )
    };
    whole(blind("moved"), "git could not say what changed under it");
    whole(
        blind("renamed"),
        "git could not say which files were renamed",
    );
    // Changed in the range before what was read ended, and again since: its first change was not read.
    std::fs::write(t.path().join("a.rs"), "3\n").unwrap();
    whole(
        start(&["a.rs", "b.rs"], &[], &less, &first),
        "`a.rs` was in the range",
    );
    // An edit no commit holds yet is a change since as any other.
    let s = start(&["a.rs"], &[], &read(&["a.rs"], &first, &third), &first);
    assert_eq!(s.unwrap().files, ["a.rs"]);
    // Read through a commit a rewrite left behind.
    git(t.path(), &["reset", "-q", "--hard", &second]);
    whole(start(&["a.rs"], &[], &all, &first), "not on HEAD's history");
}

#[test]
fn a_file_that_left_the_range_since_it_was_read_is_read_again() {
    let (t, [first, second, _]) = repo();
    // It left the range since: restored to its base, or deleted.
    let had = read(&["a.rs", "b.rs"], &first, &second);
    let s = started(t.path(), &first, (&["a.rs"], &[]), &[had], "").unwrap();
    assert_eq!(s.files, ["b.rs"]);
    // So did the whole slice that held it; one of another lens is that lens's own.
    let mine = read(&["a.rs"], &first, &second);
    for (lens, files) in [("errors", strings(&["b.rs"])), ("tests", Vec::new())] {
        let gone = LensRead {
            lens: lens.into(),
            slice: "gone".into(),
            ..read(&["b.rs"], &first, &second)
        };
        let s = started(
            t.path(),
            &first,
            (&["a.rs"], &[]),
            &[mine.clone(), gone],
            "",
        )
        .unwrap();
        assert_eq!(s.files, files, "{lens}");
    }
}

/// A file renamed in the part of a slice no dispatch has now was read with its old path, which has
/// changed since: whoever takes the slice over reads the whole range.
#[test]
fn a_change_under_a_file_a_gone_slice_read_as_renamed_is_read_whole() {
    let (t, [.., range]) = repo();
    let d = t.path();
    let commit = |args: &[&str]| {
        git(d, args);
        git(d, &["commit", "-qam", "c"]);
        git(d, &["rev-parse", "HEAD"])
    };
    let renamed = commit(&["mv", "b.rs", "sub.rs"]);
    let mine = read(&["a.rs"], &range, &renamed);
    let gone = LensRead {
        slice: "gone".into(),
        ..read(&["sub.rs"], &range, &renamed)
    };
    let start = || {
        started(
            d,
            &range,
            (&["a.rs"], &[]),
            &[mine.clone(), gone.clone()],
            "",
        )
    };
    assert!(start().unwrap().files.is_empty(), "nothing changed since");
    commit(&["mv", "sub.rs", "b.rs"]);
    let why = start().unwrap_err();
    assert!(
        why.contains("`b.rs`, which a file of its part was renamed from"),
        "{why}"
    );
}

fn listed(file: &str) -> Listed {
    Listed {
        name: file.into(),
        file: file.into(),
        line: 1,
        sites: vec![crate::consumers::Site {
            file: format!("use/{file}"),
            line: 1,
            text: String::new(),
            from: Vec::new(),
            kind: String::new(),
        }],
    }
}

fn narrow(whole: &[&str], files: &[&str]) -> Narrow {
    let start = Start {
        commit: "c1".into(),
        round: 1,
        files: strings(files),
    };
    Narrow {
        prior: Some(LensReads::default()),
        starts: [("rust:errors".to_owned(), start)].into(),
        whole: whole
            .iter()
            .map(|k| ((*k).to_owned(), "why".to_owned()))
            .collect(),
        touched: [("c1".to_owned(), strings(&["b.rs", "c.rs"]))].into(),
        ..Narrow::default()
    }
}

/// The consumers the lenses of a round were owed: the whole list when one reads the whole range.
#[test]
fn a_round_owes_its_lenses_the_consumers_of_what_they_read() {
    let all = Consumers {
        symbols: vec![listed("a.rs"), listed("b.rs")],
        ..Consumers::default()
    };
    let owed = |n: &Narrow| n.owed(&all).sites();
    assert_eq!(owed(&Narrow::default()), ["use/a.rs:1", "use/b.rs:1"]);
    assert_eq!(owed(&narrow(&["rust:tests"], &["b.rs"])).len(), 2);
    assert_eq!(owed(&narrow(&[], &["b.rs"])), ["use/b.rs:1"]);
    assert!(owed(&narrow(&[], &[])).is_empty(), "no lens was sent");
    // The list is of Rust symbols: another profile's lens is shown none of it.
    assert_eq!(
        owed(&narrow(&["general:intent"], &["b.rs"])),
        ["use/b.rs:1"]
    );
    let mut n = narrow(&[], &[]);
    let other = Start {
        files: strings(&["b.rs"]),
        commit: "c1".into(),
        ..Start::default()
    };
    n.starts.insert("general:intent".into(), other);
    assert!(owed(&n).is_empty());
}

/// A lens that starts later is told of the commits since, their consumers and its own files alone.
#[test]
fn a_dispatch_that_starts_later_is_cut_to_what_changed_since() {
    let (profile, plan) = (Profile::rust().unwrap(), plan(&[]));
    let d = |slice: Option<Slice>| Dispatch {
        profile: &profile,
        plan: &plan,
        lens: "errors",
        own: strings(&["a.rs", "b.rs"]),
        slice: slice.map(|s| (0, s)),
        start: None,
    };
    let n = narrow(&[], &["b.rs"]);
    let cut = n.cut(d(None)).unwrap();
    assert_eq!((cut.files(), cut.own.len()), (&strings(&["b.rs"])[..], 1));
    assert_eq!(n.cut(d(None)).unwrap().start.unwrap().commit, "c1");
    assert!(
        narrow(&[], &[]).cut(d(None)).is_none(),
        "nothing is left to read"
    );
    // Another slice of the lens is another dispatch.
    let slice = Slice::loose("src".into(), strings(&["a.rs"]));
    let other = n.cut(d(Some(slice))).unwrap();
    assert!(other.start.is_none());
    assert_eq!(other.files(), ["a.rs"]);

    let ctx = PromptContext {
        across: Some(Across::default()),
        consumers: Consumers {
            symbols: vec![listed("a.rs"), listed("b.rs")],
            ..Consumers::default()
        },
        ..PromptContext::fixture("/r", "main")
    };
    let told = n.context(&ctx, cut.start.as_ref());
    assert_eq!((told.base.as_str(), told.re_review), ("c1", ReScope::Fixes));
    assert!(told.across.is_none());
    assert_eq!(told.consumers.sites(), ["use/b.rs:1"]);
    assert_eq!(*n.context(&ctx, None), ctx);
    let hot = super::plan_over(&plan, Some(cut.files()));
    assert_eq!(hot.churn, ["b.rs"]);
    assert_eq!(super::plan_over(&plan, None).churn.len(), 2);
}

/// The lenses read at the weaker depth of the rounds that read them; the gate ran whole beside.
#[test]
fn a_round_leaning_on_another_read_at_the_weaker_depth() {
    let own = Depth {
        strict: true,
        all_lenses: true,
        gate: true,
        mutants: 60,
        extra: strings(&["reviewer"]),
        graph: true,
        ..Depth::default()
    };
    let mut n = narrow(&[], &[]);
    let read = n.depth(own.clone());
    assert_eq!(
        read,
        Depth {
            strict: false,
            all_lenses: false,
            graph: false,
            ..own.clone()
        }
    );
    n.starts.clear();
    assert_eq!(n.depth(own.clone()), own, "it leaned on nothing");
}

#[test]
fn the_report_names_the_lenses_of_the_profile_alone() {
    let mut n = narrow(&["rust:tests :: src", "nix:errors"], &["b.rs"]);
    assert_eq!(
        lines(&n, "rust", " (rust)"),
        "Read only what changed since `c1` (rust), the rest already read in round 1: errors.\n\
         Read the whole range (rust), as why: tests :: src.\n"
    );
    assert_eq!(
        lines(&n, "nix", ""),
        "Read the whole range, as why: errors.\n"
    );
    n.starts.clear();
    assert_eq!(
        lines(&n, "rust", ""),
        "Read the whole range, as why: tests :: src.\n",
        "each lens held for its own reason"
    );
    assert_eq!(lines(&Narrow::default(), "rust", ""), "");
}

/// One change to what a run starts from.
type Edit = fn(&mut Chain, &mut Diff);

/// What holds every lens of a round after an incomplete one to the whole range, whatever each read.
#[test]
fn a_round_leans_on_the_incomplete_one_before_only_when_nothing_holds_it() {
    let chain = || Chain {
        prior: Some(PriorRun {
            round: 1,
            incomplete: true,
            ..PriorRun::default()
        }),
        untracked: "u".into(),
        given: Some(Given::default()),
        prior_lens_reads: Some(LensReads {
            untracked: "u".into(),
            given: Some(Given::default()),
            ..LensReads::default()
        }),
        ..Chain::default()
    };
    let begun = |edit: &dyn Fn(&mut Chain, &mut Diff)| {
        let (mut chain, mut diff) = (chain(), run(Path::new("/r"), "h").diff);
        edit(&mut chain, &mut diff);
        begin(&mut chain, &diff)
    };
    let free = begun(&|_, _| ());
    assert_eq!((free.held(), free.prior.is_some()), (None, true));
    let finished = begun(&|c, _| c.prior.as_mut().unwrap().incomplete = false);
    assert!(
        finished.is_empty(),
        "a finished round leaves nothing to lean on"
    );

    let holds: [(Edit, &str); 8] = [
        (|c, _| c.prior_lens_reads = None, "round 1 was stopped"),
        (
            |c, _| c.prior.as_mut().unwrap().joined = true,
            "`fresh` was asked",
        ),
        (|c, _| c.period = 3, "is due (fullEvery=3)"),
        (|c, _| c.release = true, "a release is reviewed whole"),
        (
            |_, d| {
                d.across = Some(Across {
                    synthetic: "s".into(),
                    ..Across::default()
                });
            },
            "across a merge of the trunk",
        ),
        (
            |c, _| c.prior_lens_reads.as_mut().unwrap().depth.resumed = true,
            "stopped and resumed",
        ),
        (|c, _| c.untracked = "v".into(), "the untracked files"),
        (
            |c, _| {
                c.untracked.clear();
                c.prior_lens_reads.as_mut().unwrap().untracked.clear();
            },
            "the untracked files",
        ),
    ];
    for (edit, why) in holds {
        let n = begun(&edit);
        assert!(n.held().is_some_and(|h| h.contains(why)), "{why}: {n:?}");
        assert!(n.prior.is_none(), "{why}");
    }
}
