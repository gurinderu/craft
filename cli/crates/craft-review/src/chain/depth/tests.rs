use std::collections::BTreeMap;

use serde_json::json;

use super::{Depth, LENSES, MIXED, lens_choice};
use crate::chain::hash;
use crate::composition::State;
use crate::gate::mutants::Answer;
use crate::gate::{Status, Track};
use crate::state::{RunState, STATE_VERSION};

/// A round that read everything a run can ask.
pub(in crate::chain) fn deepest() -> Depth {
    Depth {
        light: false,
        strict: true,
        all_lenses: true,
        unit_scope: true,
        extra: vec!["a".into(), "b".into()],
        optional: vec!["o".into(), "p".into()],
        gate: true,
        mutants: 600,
        sources: true,
        graph: true,
        resumed: false,
        same: same(&[(LENSES, "c"), ("on another host", "h")]),
    }
}

fn same(of: &[(&str, &str)]) -> BTreeMap<String, String> {
    let own = |(how, by): &(&str, &str)| ((*how).to_owned(), (*by).to_owned());
    of.iter().map(own).collect()
}

/// A finished run over `m..h` asked [`deepest`], whose gate had no part to judge.
pub(in crate::chain) fn run() -> RunState {
    let mut s: RunState = serde_json::from_value(json!({
        "version": STATE_VERSION,
        "context": {"repo": "/r", "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null},
        "diff": {"base": "origin/main", "mergeBase": "m", "head": "h", "dirty": false,
                 "files": ["a.rs"], "stat": "", "log": ""},
        "tracks": [], "light": false, "phase": "done", "tasks": [],
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [], "settled": [], "notes": [], "notRun": []
    }))
    .unwrap();
    s.chain.depth = Some(deepest());
    s
}

#[test]
fn each_ask_a_depth_did_not_reach_is_named_and_a_deeper_one_meets_them_all() {
    let deep = deepest();
    assert_eq!(deep.short_of(&deep), None);
    let cases: [(Depth, &str); 11] = [
        (
            Depth {
                sources: false,
                ..deepest()
            },
            "without the sources of an integration point it asked for",
        ),
        (
            Depth {
                graph: false,
                ..deepest()
            },
            "without an answer of the code graph",
        ),
        (
            Depth {
                light: true,
                ..deepest()
            },
            "at light depth",
        ),
        (
            Depth {
                strict: false,
                ..deepest()
            },
            "without strict mode",
        ),
        (
            Depth {
                all_lenses: false,
                ..deepest()
            },
            "without every lens",
        ),
        (
            Depth {
                unit_scope: false,
                ..deepest()
            },
            "outside unit mode",
        ),
        (
            Depth {
                gate: false,
                ..deepest()
            },
            "without the mechanical gate, or with one that established nothing",
        ),
        (
            Depth {
                mutants: 0,
                ..deepest()
            },
            "without the mutants",
        ),
        (
            Depth {
                mutants: 599,
                ..deepest()
            },
            "with mutants cut short on a smaller budget",
        ),
        (
            Depth {
                extra: vec!["a".into()],
                ..deepest()
            },
            "without the extra lens `b`",
        ),
        (
            Depth {
                optional: vec!["p".into()],
                ..deepest()
            },
            "without the optional lens `o`",
        ),
    ];
    for (read, why) in cases {
        let asked = Depth {
            all_lenses: why == "without every lens",
            ..deepest()
        };
        assert_eq!(read.short_of(&asked).as_deref(), Some(why));
        assert_eq!(deepest().short_of(&read), None, "deeper than asked: {why}");
    }
}

#[test]
fn what_must_be_the_same_is_named_when_a_round_had_another_or_said_none() {
    let deep = deepest();
    assert_eq!(deep.unlike(&deep), None);
    let asked = |lenses: &str, host: &str| Depth {
        same: same(&[(LENSES, lenses), ("on another host", host)]),
        ..Depth::default()
    };
    // Every lens ran: whatever choice of them is asked was met, and nothing else with it.
    assert_eq!(deep.unlike(&asked("other", "h")), None);
    assert_eq!(deep.unlike(&asked("other", "x")), Some("on another host"));
    let chosen = Depth {
        all_lenses: false,
        ..deepest()
    };
    assert_eq!(chosen.unlike(&asked("c", "h")), None);
    assert_eq!(chosen.unlike(&asked("other", "h")), Some(LENSES));
    // A link that says nothing of it did not share it.
    assert_eq!(Depth::default().unlike(&deep), Some("on another host"));
}

#[test]
fn rounds_together_read_as_closely_as_the_shallowest() {
    let other = Depth {
        light: true,
        same: same(&[(LENSES, "d"), ("on another host", "h")]),
        extra: vec!["b".into()],
        optional: vec!["p".into()],
        ..Depth::default()
    };
    let want = Depth {
        light: true,
        same: same(&[(LENSES, MIXED), ("on another host", "h")]),
        extra: vec!["b".into()],
        optional: vec!["p".into()],
        ..Depth::default()
    };
    assert_eq!(deepest().weakest(&other), want);
    assert_eq!(other.weakest(&deepest()), want);
    assert_eq!(deepest().weakest(&deepest()), deepest());
}

#[test]
fn a_round_reached_what_ran_of_what_it_was_asked() {
    let mut s = run();
    s.extra.ran = vec!["a".into(), "found".into()];
    s.extra.failed = vec![crate::extra::Failed {
        agent: "b".into(),
        why: "died".into(),
    }];
    let reached = Depth::reached(&s).unwrap();
    assert_eq!(reached.extra, ["a", "found"]);
    assert!(!reached.light, "neither asked light nor lowered");
    assert!(reached.gate);
    assert_eq!(reached.mutants, 0, "never launched, or abandoned");
    assert!(reached.sources && reached.graph, "nothing to obtain");
    s.light = true;
    let lowered = Depth::reached(&s).unwrap();
    assert!(lowered.light, "lowered by the period");
    s.gate.mutants.answer = Answer::Whole;
    let whole = Depth::reached(&s).unwrap().mutants;
    assert_eq!(whole, u64::MAX, "a whole answer meets any budget");
    s.gate.mutants.answer = Answer::Part;
    assert_eq!(Depth::reached(&s).unwrap().mutants, 600);
    if let Some(d) = &mut s.chain.depth {
        d.mutants = 0;
    }
    s.gate.mutants.answer = Answer::Whole;
    assert_eq!(Depth::reached(&s).unwrap().mutants, 0, "not asked for");
    s.gate = crate::gate::Gate::not_asked();
    assert!(!Depth::reached(&s).unwrap().gate);
}

/// No named lens and no check of it ran; the graph was asked before it ended.
#[test]
fn a_round_ended_before_its_lenses_reached_what_ran_before_them() {
    let mut s = run();
    s.exit = Some(crate::coverage::Exit {
        verdict: crate::coverage::NOTHING_TO_REVIEW.into(),
        line: String::new(),
        not_run: None,
        listed: None,
    });
    let reached = Depth::reached(&s).unwrap();
    assert!(reached.extra.is_empty() && reached.optional.is_empty());
    assert!(!reached.gate && reached.mutants == 0);
    assert!(reached.graph);
    s.context.consumers.graph_again = true;
    assert!(!Depth::reached(&s).unwrap().graph);
    // A run started before its ask was kept says nothing.
    s.chain.depth = None;
    assert_eq!(Depth::reached(&s), None);
}

/// What a round asked for and did not get it judged without: a source of any point, a profile that
/// may name some, and a graph that a later run would ask again, whether or not there was one to ask
/// then, but not one that says no more of this head.
#[test]
fn a_round_that_did_not_get_what_it_asked_for_did_not_read_with_it() {
    let got = |edit: fn(&mut RunState)| {
        let mut s = run();
        edit(&mut s);
        let d = Depth::reached(&s).unwrap();
        (d.sources, d.graph)
    };
    let point = |s: &mut RunState| s.context.sources.systems = vec!["sys".into()];
    let unread = |s: &mut RunState| s.context.sources.skipped = "not TOML".into();
    let again = |s: &mut RunState| s.context.consumers.graph_again = true;
    let unlisted = |s: &mut RunState| s.context.consumers.failed = "no diff".into();
    let left_out = |s: &mut RunState| {
        let c = &mut s.context.consumers;
        (c.graph_skipped, c.metrics_failed) = ("nothing to ask".into(), "no numbers".into());
        (c.graph_unasked, c.metrics_unread) = (vec!["f (why)".into()], vec!["a.rs (why)".into()]);
    };
    let none = |s: &mut RunState| {
        s.context.consumers.graph_again = true;
        if let Some(d) = &mut s.chain.depth {
            d.graph = false;
        }
    };
    assert_eq!([got(point), got(unread)], [(false, true); 2]);
    assert_eq!([got(again), got(unlisted), got(none)], [(true, false); 3]);
    assert_eq!(got(left_out), (true, true));
}

#[test]
fn a_gate_with_a_track_left_unknown_established_nothing() {
    let mut s = run();
    let track = |status| Track {
        status,
        ..Track::default()
    };
    s.gate.tracks = vec![
        track(Status::Pass),
        track(Status::Fail),
        track(Status::Nothing),
    ];
    assert!(Depth::reached(&s).unwrap().gate);
    s.gate.tracks.push(track(Status::Unknown));
    assert!(!Depth::reached(&s).unwrap().gate);
}

#[test]
fn a_choice_of_lenses_is_the_same_whatever_its_order() {
    let lens = |n: &str, s| (n.to_owned(), s);
    let one = [lens("a", State::Off), lens("b", State::FirstRound)];
    let two = [lens("b", State::FirstRound), lens("a", State::Off)];
    let names = |n: &[&str]| n.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    let of =
        |l: &[(String, State)], a: Option<&[&str]>| hash(&lens_choice(l, a.map(names).as_deref()));
    assert_eq!(of(&one, Some(&["x", "y"])), of(&two, Some(&["y", "x"])));
    assert_ne!(of(&one, None), of(&one, Some(&[])));
    assert_ne!(of(&one, None), of(&[lens("a", State::Off)], None));
    assert_ne!(
        of(&one, None),
        of(&[lens("a", State::Off), lens("b", State::Off)], None)
    );
}

/// What a round with nothing but a rebase cannot have, or an earlier one could not get, is no
/// closer reading asked (realm @nick/craft, node #1059).
#[test]
fn a_reading_is_asked_by_its_closeness_and_its_lenses_alone() {
    let asked = deepest().of_reading();
    let lenses_alone = Depth {
        gate: false,
        mutants: 0,
        sources: false,
        graph: false,
        resumed: true,
        same: same(&[(LENSES, "c"), ("on another host", "other")]),
        ..deepest()
    };
    let missed = |d: &Depth| d.short_of(&asked).or(d.unlike(&asked).map(str::to_owned));
    assert_eq!(missed(&lenses_alone), None);
    for short in [
        Depth {
            light: true,
            ..lenses_alone.clone()
        },
        Depth {
            extra: Vec::new(),
            ..lenses_alone.clone()
        },
        Depth {
            all_lenses: false,
            same: same(&[(LENSES, "d")]),
            ..lenses_alone
        },
    ] {
        assert!(missed(&short).is_some(), "{short:?}");
    }
}
