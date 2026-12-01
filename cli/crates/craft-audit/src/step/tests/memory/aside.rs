//! A finding whose verifier died and that memory then set aside keeps no run open: a resume
//! neither opens a pass for it nor hands it a verifier when a pass opens for other work.

use super::*;
use crate::AuditError;
use crate::step::submit;
use crate::step::tests::RESUME;

/// A run over `tool.py` whose memory holds a human's decision on its Medium finding, its lenses
/// answered — the first with that finding, the last abandoned when `dead_lens` — at its verifiers.
fn at_verify(dead_lens: bool) -> (Scratch, Fake, Value) {
    let (s, commit) = committed(&["tool.py"]);
    let w = Fake::default();
    let mut a = args(None);
    a.prior_decisions = Some(Ok(json!([record("tool.py", "Medium", &commit)])));
    let start = open(&s, a, &w);
    let lens: Vec<String> = ids(&start);
    answer(&s.run, &lens[0], &found(&[finding("Medium", "tool.py")]));
    let last = lens.len() - 1;
    for id in &lens[1..last] {
        answer(&s.run, id, &found(&[]));
    }
    let dead: Vec<String> = if dead_lens {
        vec![lens[last].clone()]
    } else {
        answer(&s.run, &lens[last], &found(&[]));
        Vec::new()
    };
    let step = next(
        &s.run,
        &w,
        &Said {
            abandoned: &dead,
            ..Said::default()
        },
    );
    (s, w, step)
}

/// The verifiers of `step` dead, then memory's judges answered to its end.
fn verifiers_die(s: &Scratch, w: &Fake, step: &Value) -> Value {
    assert_eq!(step["phase"], "verify", "{step}");
    let dead = ids(step);
    let sifted = next(
        &s.run,
        w,
        &Said {
            abandoned: &dead,
            ..Said::default()
        },
    );
    let done = judges(s, w, sifted);
    let m = state::load(&s.run).unwrap().memory.unwrap();
    assert_eq!(m.inner.set_aside.len(), 1, "memory set it aside: {done}");
    done
}

fn verifiers(s: &Scratch) -> Vec<String> {
    state::load(&s.run)
        .unwrap()
        .tasks
        .iter()
        .filter(|t| matches!(t.kind, AuditKind::Verify { .. }))
        .map(|t| t.id.clone())
        .collect()
}

#[test]
fn a_finding_memory_set_aside_after_its_verifier_died_opens_no_resume() {
    let (s, w, step) = at_verify(false);
    let done = verifiers_die(&s, &w, &step);
    assert!(done.get("unjudged").is_none(), "{done}");
    assert!(done.get("resume").is_none(), "{done}");
    let again = submit(&s.run, None, &RESUME, &w);
    assert!(matches!(again, Err(AuditError::Done(_))), "{again:?}");
    assert_eq!(verifiers(&s), ["verify-1-0"]);
    assert_eq!(state::load(&s.run).unwrap().pass, 1);
}

#[test]
fn a_pass_a_resume_opens_for_other_work_hands_a_finding_memory_set_aside_no_verifier() {
    let (s, w, step) = at_verify(true);
    let done = verifiers_die(&s, &w, &step);
    assert!(done["resume"].is_string(), "a lens is left: {done}");
    let again = next(&s.run, &w, &RESUME);
    assert_eq!(again["phase"], "lens", "{again}");
    clean(&s.run, &again);
    let after = next(&s.run, &w, &Said::default());
    assert_eq!(verifiers(&s), ["verify-1-0"], "{after}");
    let end = judges(&s, &w, after);
    assert!(end.get("unjudged").is_none(), "{end}");
}
