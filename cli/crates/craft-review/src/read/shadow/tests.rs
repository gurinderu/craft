use serde_json::json;

use super::{Found, Pair, PriorRead, Shadow, Start, begin, judge, section, step_field};
use crate::read::{Read, ReadEntry, ReadFile};
use crate::state::{RunState, STATE_VERSION};

fn file(path: &str, blob: &str) -> ReadFile {
    ReadFile {
        path: path.into(),
        blob: blob.into(),
        memory: String::new(),
        records: Vec::new(),
    }
}

fn entry(lens: &str, files: Vec<ReadFile>) -> ReadEntry {
    ReadEntry {
        profile: "rust".into(),
        lens: lens.into(),
        task: format!("lens-rust-{lens}-r1"),
        round: 1,
        files,
        brief: "b".into(),
        model: "opus".into(),
        answered: Some(by("m1")),
        complete: true,
        ..ReadEntry::default()
    }
}

/// Answered by OpenCode 2.5.1 at its default `m`, asked for no model, on `review-task` with the
/// Claude Code `rust-reviewer`'s body.
fn by(m: &str) -> crate::read::Answered {
    crate::read::Answered {
        backend: "opencode".into(),
        host_version: "opencode v2.5.1".into(),
        default_model: m.into(),
        agent: "review-task".into(),
        body: "claude-code:rust-reviewer".into(),
        ..crate::read::Answered::default()
    }
}

fn read(head: &str, entries: Vec<ReadEntry>) -> Read {
    Read {
        head: head.into(),
        since: "mb".into(),
        entries,
        ..Read::default()
    }
}

fn prior(r: Read) -> PriorRead {
    PriorRead {
        round: 1,
        head: r.head.clone(),
        read: Some(r),
    }
}

fn run(shadow: Shadow) -> RunState {
    let mut r: RunState = serde_json::from_value(json!({
        "version": STATE_VERSION,
        "context": {"repo": "/nowhere", "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null},
        "diff": {"base": "origin/main", "mergeBase": "mb", "head": "h", "dirty": false,
                 "files": [], "stat": "", "log": ""},
        "tracks": [], "uncovered": [], "light": false, "phase": "done", "tasks": [],
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [], "settled": [], "notes": [], "notRun": []
    }))
    .unwrap();
    r.read.shadow = shadow;
    r
}

/// The shadow of `now` against `before`, with `delta` changed since the prior head.
fn found(before: Read, now: &Read, delta: &[&str]) -> Found {
    let delta: Vec<String> = delta.iter().map(|s| (*s).to_owned()).collect();
    let mut r = run(begin(
        Some(prior(before)),
        &Start {
            delta: &delta,
            ..Start::default()
        },
    ));
    let dir = tempfile::tempdir().unwrap();
    judge(dir.path(), &mut r, now);
    r.read.shadow.found.unwrap()
}

fn skipped(f: &Found) -> Vec<(String, Vec<String>)> {
    f.pairs
        .iter()
        .map(|p| (p.lens.clone(), p.files.clone()))
        .collect()
}

#[test]
fn nothing_to_compare_with_is_no_shadow_and_each_hold_is_said() {
    assert!(begin(None, &Start::default()).is_empty());
    let none = PriorRead {
        round: 3,
        head: "h".into(),
        read: None,
    };
    let s = begin(
        Some(none),
        &Start {
            release: true,
            periodic: true,
            dirty: true,
            rebased: true,
            delta: &[],
        },
    );
    let held = s.held.join(" | ");
    for want in [
        "round 3 filed no read",
        "release",
        "fullEvery",
        "uncommitted",
        "carried over a rebase",
    ] {
        assert!(held.contains(want), "{want}: {held}");
    }
    let mut dirty = read("h", Vec::new());
    dirty.dirty = true;
    let s = begin(Some(prior(dirty)), &Start::default());
    assert!(
        s.held[0].contains("read uncommitted changes"),
        "{:?}",
        s.held
    );
}

#[test]
fn a_same_head_repeat_skips_what_was_read_completely_and_never_security() {
    let before = read(
        "h",
        vec![
            entry("errors", vec![file("a.rs", "1"), file("b.rs", "2")]),
            entry("security", vec![file("a.rs", "1")]),
        ],
    );
    let now = read(
        "h",
        vec![
            entry(
                "errors",
                vec![file("a.rs", "1"), file("b.rs", "2"), file("c.rs", "3")],
            ),
            entry("security", vec![file("a.rs", "1")]),
        ],
    );
    let f = found(before, &now, &[]);
    assert_eq!(
        skipped(&f),
        [(
            "errors".to_owned(),
            vec!["a.rs".to_owned(), "b.rs".to_owned()]
        )]
    );
    assert_eq!(
        f.pairs[0].reason,
        "same head as round 1, read completely there"
    );
    assert_eq!(
        f.kept
            .get("the security floor (security and the profile's safety lens) is never narrowed"),
        Some(&1)
    );
    assert_eq!(f.saving_usd, None);
}

/// Why a file the prior round's head held no blob of is kept.
const NEW: &str = "no blob at the prior head: a new file, or git named none";

/// A change made to this round's read of one file.
type Change<'a> = &'a dyn Fn(&mut ReadEntry);

#[test]
fn each_difference_from_the_prior_read_keeps_the_read() {
    let base = |change: &dyn Fn(&mut ReadEntry)| {
        let mut e = entry("errors", vec![file("a.rs", "1")]);
        change(&mut e);
        e
    };
    let cases: [(&str, Change<'_>); 8] = [
        ("changed since the prior read", &|e| {
            e.files[0].blob = "9".into();
        }),
        ("the memory records over it changed", &|e| {
            e.files[0].memory = "m".into();
        }),
        (
            "the lens's brief changed: craft's version or an input of its prompt",
            &|e| {
                e.brief = "other".into();
            },
        ),
        ("the lens's model changed", &|e| {
            e.model = "haiku".into();
        }),
        ("what answered it is not known", &|e| {
            e.answered = None;
        }),
        ("the prior read was incomplete", &|_| {}),
        (NEW, &|_| {}),
        (
            "no blob at this head: a deleted file, or git named none",
            &|e| {
                e.files[0].blob = String::new();
            },
        ),
    ];
    for (why, change) in cases {
        let mut prior_entry = entry("errors", vec![file("a.rs", "1")]);
        if why == "the prior read was incomplete" {
            prior_entry.complete = false;
        }
        if why == NEW {
            prior_entry.files[0].blob = String::new();
        }
        let f = found(
            read("h", vec![prior_entry]),
            &read("h", vec![base(change)]),
            &[],
        );
        assert!(f.pairs.is_empty(), "{why}: {:?}", f.pairs);
        assert_eq!(f.kept.get(why), Some(&1), "{why}: {:?}", f.kept);
    }
}

#[test]
fn a_whole_change_lens_is_kept_once_the_change_moved_and_skipped_when_not() {
    let before = read("h", vec![entry("intent", vec![file("a.rs", "1")])]);
    let same = found(
        before.clone(),
        &read("h", vec![entry("intent", vec![file("a.rs", "1")])]),
        &[],
    );
    assert_eq!(same.pairs.len(), 1, "an unmoved change: {:?}", same.kept);
    let mut moved = read("h", vec![entry("intent", vec![file("a.rs", "1")])]);
    moved.since = "other".into();
    let f = found(before, &moved, &[]);
    assert!(f.pairs.is_empty());
    assert_eq!(
        f.kept.get("a whole-change lens once the change moved"),
        Some(&1)
    );
}

/// The shadow of a same-head repeat of `a.rs` whose prior finding there fared `fate`, reopened
/// this round or not.
fn with_prior_finding(fate: crate::rereview::Fate, reopened: bool) -> Found {
    let before = read("h", vec![entry("errors", vec![file("a.rs", "1")])]);
    let mut r = run(begin(Some(prior(before.clone())), &Start::default()));
    r.chain.priors.push(crate::rereview::PriorFinding {
        row: crate::ledger::LedgerRow {
            file: "a.rs".into(),
            disposition: "open".into(),
            ..crate::ledger::LedgerRow::default()
        },
        fate,
        located: false,
        contradicts: None,
        downgraded_from: None,
    });
    if reopened {
        r.chain.reopened.push(0);
    }
    judge(tempfile::tempdir().unwrap().path(), &mut r, &before);
    r.read.shadow.found.unwrap()
}

#[test]
fn a_regressed_or_reopened_prior_finding_keeps_its_file() {
    use crate::rereview::Fate;
    let why = "a prior finding there regressed or was reopened";
    for (fate, reopened) in [
        (Fate::Regressed, false),
        (Fate::Reverify, false),
        (Fate::StillOpen, true),
    ] {
        let f = with_prior_finding(fate, reopened);
        assert!(f.pairs.is_empty(), "{fate:?}");
        assert_eq!(f.kept.get(why), Some(&1), "{fate:?}");
    }
    // A finding merely still open, never reopened, leaves its file's read a repeat.
    assert_eq!(with_prior_finding(Fate::StillOpen, false).pairs.len(), 1);
}

/// A whole-branch round after fix commits, in the prior round's range: every read kept, a code
/// graph naming the callers or not.
#[test]
fn fix_commits_keep_every_read() {
    let before = read(
        "h1",
        vec![entry("errors", vec![file("a.rs", "1"), file("b.rs", "2")])],
    );
    let now = read(
        "h2",
        vec![entry("errors", vec![file("a.rs", "1"), file("b.rs", "2")])],
    );
    let mut r = run(begin(
        Some(prior(before)),
        &Start {
            delta: &["c.rs".to_owned()],
            ..Start::default()
        },
    ));
    r.context.consumers = serde_json::from_value(json!({
        "sources": [crate::consumers::GRAPH],
        "symbols": [{"name": "f", "file": "c.rs", "line": 1,
                     "sites": [{"file": "b.rs", "line": 3, "text": "f()", "from": []}]}]
    }))
    .unwrap();
    judge(tempfile::tempdir().unwrap().path(), &mut r, &now);
    let f = r.read.shadow.found.unwrap();
    assert!(f.pairs.is_empty(), "{:?}", f.pairs);
    assert_eq!(f.kept.get("fix commits since the prior head"), Some(&2));
}

#[test]
fn the_security_floor_of_every_profile_is_never_narrowed_nor_a_lens_of_no_known_profile() {
    let floor = "the security floor (security and the profile's safety lens) is never narrowed";
    for (profile, lens, why) in [
        ("general", "security", floor),
        ("rust", "security", floor),
        ("rust", "safety", floor),
        ("nix", "injection", floor),
        ("sql", "sql-queries", floor),
        ("runbook", "runbook", floor),
        ("cobol", "errors", "its profile is not one craft knows"),
    ] {
        let at = |e: ReadEntry| ReadEntry {
            profile: profile.into(),
            lens: lens.into(),
            ..e
        };
        let before = read("h", vec![at(entry(lens, vec![file("a", "1")]))]);
        let f = found(before.clone(), &before, &[]);
        assert!(f.pairs.is_empty(), "{profile}:{lens}: {:?}", f.pairs);
        assert_eq!(f.kept.get(why), Some(&1), "{profile}:{lens}: {:?}", f.kept);
    }
    // A lens of no floor at the same head repeats.
    let before = read("h", vec![entry("errors", vec![file("a", "1")])]);
    assert_eq!(found(before.clone(), &before, &[]).pairs.len(), 1);
}

/// A change made to what answered this round's read.
type Answer = fn(&mut crate::read::Answered);

#[test]
fn a_read_repeats_only_what_was_asked_of_the_same_host() {
    let cases: [(&str, Answer); 10] = [
        ("it ran on another agent of the host", |a| {
            a.agent = "rust-reviewer".into();
        }),
        ("its prompt's body came from elsewhere", |a| {
            a.body = "own".into();
        }),
        ("where it ran on the host is not known", |a| {
            a.body = String::new();
        }),
        ("another host ran it", |a| {
            a.backend = "pi".into();
        }),
        ("another version of the host ran it", |a| {
            a.host_version = "opencode v2.6.0".into();
        }),
        ("the host's version is not known", |a| {
            a.host_version = String::new();
        }),
        ("another model was asked for", |a| {
            a.model = "p/explicit".into();
        }),
        ("the host's default model changed", |a| {
            a.default_model = "m2".into();
        }),
        ("the host's default model is not known", |a| {
            a.default_model = String::new();
        }),
        ("another model answered", |a| {
            a.models = vec!["m9".into()];
        }),
    ];
    for (why, change) in cases {
        let mut e = entry("errors", vec![file("a.rs", "1")]);
        let mut a = by("m1");
        change(&mut a);
        e.answered = Some(a);
        let f = found(
            read("h", vec![entry("errors", vec![file("a.rs", "1")])]),
            &read("h", vec![e]),
            &[],
        );
        assert!(f.pairs.is_empty(), "{why}: {:?}", f.pairs);
        assert_eq!(f.kept.get(why), Some(&1), "{why}: {:?}", f.kept);
    }
    // The same host, version and request — an explicit model too — repeats.
    let explicit = |e: &mut ReadEntry| {
        e.answered = Some(crate::read::Answered {
            model: "p/explicit".into(),
            default_model: String::new(),
            ..by("")
        });
    };
    let (mut before, mut now) = (
        entry("errors", vec![file("a.rs", "1")]),
        entry("errors", vec![file("a.rs", "1")]),
    );
    explicit(&mut before);
    explicit(&mut now);
    assert_eq!(
        found(read("h", vec![before]), &read("h", vec![now]), &[])
            .pairs
            .len(),
        1
    );
}

/// A read of `a.rs` under the decision `#1` (label `decision-1`), its round's memory holding it.
fn holding_one() -> Read {
    let held = crate::read::Held {
        id: "decision-1".into(),
        stores: vec!["#1".into()],
        when: "2026-01-01".into(),
        kind: "decision".into(),
        scope: ".".into(),
        ..crate::read::Held::default()
    };
    let mut e = entry("errors", vec![file("a.rs", "1")]);
    e.files[0].records = vec![held.clone()];
    let mut r = read("h", vec![e]);
    r.at = "2026-12-10".into();
    r.memory = Some(vec![held]);
    r
}

/// The shadow of a read no longer under `#1` against one under it, this round's recall holding
/// `recalled` and naming `out` out of force.
fn without_one(recalled: Vec<crate::memory::PriorDecision>, out: &[&str]) -> Found {
    let mut now = holding_one();
    now.entries[0].files[0].records.clear();
    now.memory = Some(Vec::new());
    let mut r = run(begin(Some(prior(holding_one())), &Start::default()));
    r.memory.decisions = recalled;
    r.memory.out_of_force = out.iter().map(|s| (*s).to_owned()).collect();
    judge(tempfile::tempdir().unwrap().path(), &mut r, &now);
    r.read.shadow.found.unwrap()
}

#[test]
fn the_recall_s_out_of_force_ids_and_what_its_records_supersede_reach_the_judgement() {
    let gone = "memory record #1 is out of force now";
    let superseding = crate::memory::PriorDecision {
        id: "decision-2".into(),
        supersedes: vec!["#1".into()],
        ..crate::memory::PriorDecision::default()
    };
    for (what, f) in [
        ("named stale or inactive", without_one(Vec::new(), &["#1"])),
        (
            "superseded by a record recalled now",
            without_one(vec![superseding], &[]),
        ),
    ] {
        assert!(f.pairs.is_empty(), "{what}: {:?}", f.pairs);
        assert_eq!(f.kept.get(gone), Some(&1), "{what}: {:?}", f.kept);
    }
    let missed = without_one(Vec::new(), &[]);
    assert_eq!(
        missed.pairs.len(),
        1,
        "a recall's miss narrows: {:?}",
        missed.kept
    );
}

#[test]
fn a_prior_round_at_another_head_is_no_complete_read() {
    let before = read("h0", vec![entry("errors", vec![file("a.rs", "1")])]);
    let f = found(
        before,
        &read("h", vec![entry("errors", vec![file("a.rs", "1")])]),
        &[],
    );
    assert!(f.pairs.is_empty(), "{:?}", f.pairs);
    assert_eq!(f.kept.get("the prior round read another head"), Some(&1));
}

#[test]
fn profiles_that_do_not_load_hold_the_round_full_and_say_so() {
    let before = read("h", vec![entry("errors", vec![file("a.rs", "1")])]);
    let mut r = run(begin(Some(prior(before.clone())), &Start::default()));
    let failed = Err(crate::content::ContentError::UnknownFile(
        "profiles/x.json".into(),
    ));
    super::judge::judge_with(tempfile::tempdir().unwrap().path(), &mut r, &before, failed);
    let f = r.read.shadow.found.as_ref().unwrap();
    assert!(f.pairs.is_empty() && f.kept.is_empty(), "{f:?}");
    assert!(
        r.read.shadow.held[0].contains("profiles did not load"),
        "{:?}",
        r.read.shadow.held
    );
    assert!(
        r.degraded.iter().any(|d| d.contains("holds every read")),
        "{:?}",
        r.degraded
    );
}

#[test]
fn a_prior_round_that_read_another_range_of_the_change_is_no_complete_read() {
    // A fix round read only the fixes, from the head before it; this round reads the branch.
    let mut before = read("h", vec![entry("errors", vec![file("a.rs", "1")])]);
    before.since = "h0".into();
    let f = found(
        before,
        &read("h", vec![entry("errors", vec![file("a.rs", "1")])]),
        &[],
    );
    assert!(f.pairs.is_empty(), "{:?}", f.pairs);
    assert_eq!(
        f.kept
            .get("the prior round read another range of the change"),
        Some(&1)
    );
}

/// A read that started later than its round is one of its own range, whichever round made it (realm
/// @nick/craft, node #1058).
#[test]
fn a_read_that_started_later_than_its_round_repeats_only_one_of_the_same_range() {
    let since = |commit: &str| {
        let mut e = entry("errors", vec![file("a.rs", "1")]);
        e.since = commit.into();
        read("h", vec![e])
    };
    for (before, now, again) in [
        (since(""), since("h0"), false),
        (since("h0"), since(""), false),
        (since("h0"), since("h0"), true),
        (since(""), since("mb"), true),
    ] {
        let f = found(before, &now, &[]);
        assert_eq!(!f.pairs.is_empty(), again, "{f:?}");
    }
}

#[test]
fn a_narrowed_round_s_shadow_does_not_say_every_lens_ran() {
    let mut s = said(Found::default());
    assert!(section(&s).contains("this round ran every lens"));
    s.found.as_mut().unwrap().narrowed = true;
    let text = section(&s);
    assert!(!text.contains("ran every lens"), "{text}");
    assert!(
        text.contains("would have skipped; of what this round read."),
        "{text}"
    );
}

#[test]
fn a_held_shadow_finds_nothing_and_says_why() {
    let before = read("h", vec![entry("errors", vec![file("a.rs", "1")])]);
    let mut r = run(begin(
        Some(prior(before.clone())),
        &Start {
            release: true,
            ..Start::default()
        },
    ));
    judge(tempfile::tempdir().unwrap().path(), &mut r, &before);
    let f = r.read.shadow.found.as_ref().unwrap();
    assert!(f.pairs.is_empty() && f.kept.is_empty());
    let text = section(&r.read.shadow);
    assert!(
        text.contains("Nothing would narrow against round 1: a release review"),
        "{text}"
    );
    let field = step_field(&r.read.shadow).unwrap();
    assert_eq!(
        (field["pairs"].clone(), field["savingUsd"].clone()),
        (json!(0), json!(null))
    );
}

#[test]
fn the_saving_is_shared_out_from_the_ledger_and_unknown_is_never_zero() {
    let dir = tempfile::tempdir().unwrap();
    let attempt = |id: &str, got: &str, cost: Option<f64>| {
        json!({"type": "attempt", "id": id, "label": id, "backend": "opencode", "tier": "opus",
               "got": got, "costUsd": cost})
    };
    let lines = [
        attempt("t1", "answered", Some(1.0)),
        attempt("t1", "refused", None),
        attempt("t1", "answered", Some(1.0)),
        attempt("t3", "answered", Some(1.0)),
        attempt("t3", "answered", None),
        attempt("t4", "answered", None),
        attempt("t4", "answered", Some(1.0)),
    ];
    let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
    std::fs::write(craft_step::ledger::file(dir.path()), text).unwrap();
    let mut e = entry(
        "errors",
        vec![
            file("a.rs", "1"),
            file("b.rs", "2"),
            file("c.rs", "3"),
            file("d.rs", "4"),
        ],
    );
    e.task = "t1".into();
    let pair = |task: &str| Pair {
        task: task.into(),
        files: vec!["a.rs".into()],
        ..Pair::default()
    };
    let (usd, why) = super::saving::estimate(dir.path(), &[pair("t1")], std::slice::from_ref(&e));
    assert_eq!((usd, why.as_str()), (Some(0.5), ""));
    let (usd, why) = super::saving::estimate(dir.path(), &[pair("t2")], std::slice::from_ref(&e));
    assert_eq!(usd, None);
    assert!(why.contains("t2"), "{why}");
    // An answered attempt the host priced nothing for leaves its task unknown, not cheaper.
    let mut e3 = e.clone();
    e3.task = "t3".into();
    let (usd, why) = super::saving::estimate(dir.path(), &[pair("t3")], &[e3]);
    assert_eq!(usd, None);
    assert!(why.contains("t3"), "{why}");
    // Unpriced before priced: still unknown, not the later price alone.
    let mut e4 = e.clone();
    e4.task = "t4".into();
    let (usd, _) = super::saving::estimate(dir.path(), &[pair("t4")], &[e4]);
    assert_eq!(usd, None);
    // A line that does not read may be a price: unknown.
    let torn = format!(
        "{}{{\"type\": \"attempt\", \"id\n",
        std::fs::read_to_string(craft_step::ledger::file(dir.path())).unwrap()
    );
    std::fs::write(craft_step::ledger::file(dir.path()), torn).unwrap();
    let (usd, why) = super::saving::estimate(dir.path(), &[pair("t1")], &[e]);
    assert_eq!(usd, None);
    assert!(why.contains("1 task ledger line(s) do not read"), "{why}");
    assert_eq!(
        super::saving::estimate(dir.path(), &[], &[]),
        (None, String::new())
    );
}

#[test]
fn a_priced_task_given_no_file_is_no_share_of_its_price() {
    let dir = tempfile::tempdir().unwrap();
    let line = json!({"type": "attempt", "id": "t1", "label": "t1", "backend": "opencode",
                      "tier": "opus", "got": "answered", "costUsd": 1.0});
    std::fs::write(craft_step::ledger::file(dir.path()), format!("{line}\n")).unwrap();
    let mut e = entry("errors", Vec::new());
    e.task = "t1".into();
    let pair = Pair {
        task: "t1".into(),
        files: vec!["a.rs".into()],
        ..Pair::default()
    };
    let (usd, why) = super::saving::estimate(dir.path(), &[pair], &[e]);
    assert_eq!(usd, None);
    assert!(why.contains("t1"), "{why}");
}

#[test]
fn an_unmatched_launch_leaves_the_tasks_saving_estimate_unknown_even_after_a_priced_retry() {
    let dir = tempfile::tempdir().unwrap();
    let lines = [
        json!({"type": "launched", "attemptId": "a1", "id": "t1", "label": "t1", "backend": "opencode", "tier": "opus"}),
        json!({"type": "launched", "attemptId": "a2", "id": "t1", "label": "t1", "backend": "opencode", "tier": "opus"}),
        json!({"type": "attempt", "attemptId": "a2", "id": "t1", "label": "t1", "backend": "opencode", "tier": "opus", "got": "answered", "costUsd": 1.0}),
        json!({"type": "launched", "attemptId": "b1", "id": "t2", "label": "t2", "backend": "opencode", "tier": "opus"}),
        json!({"type": "attempt", "attemptId": "b1", "id": "t2", "label": "t2", "backend": "opencode", "tier": "opus", "got": "answered", "costUsd": 2.0}),
    ];
    let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
    std::fs::write(craft_step::ledger::file(dir.path()), text).unwrap();
    let make = |task: &str| {
        let mut e = entry("errors", vec![file("a.rs", "1"), file("b.rs", "2")]);
        e.task = task.into();
        e
    };
    let pair = |task: &str| Pair {
        task: task.into(),
        files: vec!["a.rs".into()],
        ..Pair::default()
    };
    let (usd, why) = super::saving::estimate(dir.path(), &[pair("t1")], &[make("t1")]);
    assert_eq!(usd, None);
    assert!(why.contains("t1"), "{why}");
    let (usd, why) = super::saving::estimate(dir.path(), &[pair("t2")], &[make("t2")]);
    assert_eq!((usd, why.as_str()), (Some(1.0), ""));
}

/// A shadow against round 1 that found `found`.
fn said(found: Found) -> Shadow {
    Shadow {
        prior: Some(PriorRead {
            round: 1,
            head: "h".into(),
            read: Some(Read::default()),
        }),
        found: Some(found),
        ..Shadow::default()
    }
}

#[test]
fn the_section_counts_files_past_its_list_and_says_what_it_kept_and_saved() {
    let files = |n: usize| (0..n).map(|i| format!("f{i}.rs")).collect::<Vec<_>>();
    let pair = |n: usize| Pair {
        profile: "rust".into(),
        lens: "errors".into(),
        files: files(n),
        round: 1,
        head: "h".into(),
        reason: "r".into(),
        ..Pair::default()
    };
    let text = section(&said(Found {
        pairs: vec![pair(9)],
        kept: [("a new file".to_owned(), 2)].into_iter().collect(),
        saving_usd: Some(1.25),
        ..Found::default()
    }));
    assert!(text.contains("`f7.rs` … and 1 more —"), "{text}");
    assert!(
        text.contains("File reads it would still run: 2 a new file."),
        "{text}"
    );
    assert!(text.contains("Estimated saving: $1.25"), "{text}");
    let text = section(&said(Found {
        pairs: vec![pair(8)],
        saving_unknown: "1 task(s) carry no price".into(),
        ..Found::default()
    }));
    assert!(!text.contains("more"), "{text}");
    assert!(!text.contains("File reads it would still run"), "{text}");
    assert!(
        text.contains("Saving unknown: 1 task(s) carry no price."),
        "{text}"
    );
    let text = section(&said(Found {
        pairs: vec![pair(1)],
        ..Found::default()
    }));
    assert!(
        !text.contains("saving") && !text.contains("Saving"),
        "{text}"
    );
}

#[test]
fn the_section_and_the_field_name_each_pair_and_a_run_chained_onto_nothing_says_neither() {
    assert!(section(&Shadow::default()).is_empty());
    assert!(step_field(&Shadow::default()).is_none());
    let before = read(
        "0123456789abcdef",
        vec![entry("errors", vec![file("a.rs", "1")])],
    );
    let mut r = run(begin(Some(prior(before.clone())), &Start::default()));
    judge(tempfile::tempdir().unwrap().path(), &mut r, &before);
    let text = section(&r.read.shadow);
    assert!(
        text.contains(
            "- `rust:errors` — `a.rs` — read in round 1 at `0123456789ab` — same head as round 1"
        ),
        "{text}"
    );
    let field = step_field(&r.read.shadow).unwrap();
    assert_eq!(field["pairs"], 1);
    assert_eq!(field["files"], 1);
    assert_eq!(
        field["reasons"]["same head as round 1, read completely there"],
        1
    );
    assert_eq!(field["savingUsd"], json!(null));
    assert!(
        field["savingUnknown"]
            .as_str()
            .unwrap()
            .contains("no price"),
        "{field}"
    );
}
