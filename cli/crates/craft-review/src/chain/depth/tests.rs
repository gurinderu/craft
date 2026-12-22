use serde_json::json;

use super::{Depth, MIXED, composition};
use crate::composition::State;
use crate::gate::mutants::Answer;
use crate::state::{RunState, STATE_VERSION};

/// A round that read everything a run can ask.
pub(in crate::chain) fn deepest() -> Depth {
    Depth {
        light: false,
        strict: true,
        all_lenses: true,
        unit_scope: true,
        composition: "c".into(),
        extra: vec!["a".into(), "b".into()],
        optional: vec!["o".into(), "p".into()],
        gate: true,
        mutants: 600,
    }
}

/// A finished run over `m..h` asked [`deepest`], whose gate ran and came out unknown.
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
    // Every lens ran: whatever choice of them is asked was met.
    let asked = Depth {
        composition: "other".into(),
        ..Depth::default()
    };
    assert_eq!(deep.short_of(&asked), None);
    let cases: [(Depth, &str); 10] = [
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
            "without the mechanical gate",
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
        (
            Depth {
                all_lenses: false,
                composition: "x".into(),
                ..deepest()
            },
            "with another choice of lenses",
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
fn rounds_together_read_as_closely_as_the_shallowest() {
    let other = Depth {
        light: true,
        composition: "d".into(),
        extra: vec!["b".into()],
        optional: vec!["p".into()],
        ..Depth::default()
    };
    let want = Depth {
        light: true,
        composition: MIXED.into(),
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
    // Ended before its lenses: no named lens and no check of it ran.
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
    // A run started before its ask was kept says nothing.
    s.chain.depth = None;
    assert_eq!(Depth::reached(&s), None);
}

#[test]
fn a_choice_of_lenses_is_the_same_whatever_its_order() {
    let lens = |n: &str, s| (n.to_owned(), s);
    let one = [lens("a", State::Off), lens("b", State::FirstRound)];
    let two = [lens("b", State::FirstRound), lens("a", State::Off)];
    let names = |n: &[&str]| n.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    let of = |l: &[(String, State)], a: Option<&[&str]>| composition(l, a.map(names).as_deref());
    assert_eq!(of(&one, Some(&["x", "y"])), of(&two, Some(&["y", "x"])));
    assert_ne!(of(&one, None), of(&one, Some(&[])));
    assert_ne!(of(&one, None), of(&[lens("a", State::Off)], None));
    assert_ne!(
        of(&one, None),
        of(&[lens("a", State::Off), lens("b", State::Off)], None)
    );
}
