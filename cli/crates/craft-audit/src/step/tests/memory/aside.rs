//! A finding whose verifier died and that memory then set aside keeps no run open: a resume opens
//! no pass for it; a pass opened for other work hands it a verifier, as that pass's own sift may
//! not set it aside again, and ends with nothing unjudged either way.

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

/// The resume of the run `at_verify(true)` left, a pass opened for its lens left unread, that
/// lens answered clean: the step handing out that pass's verifiers.
fn resumed(s: &Scratch, w: &Fake) -> Value {
    let again = next(&s.run, w, &RESUME);
    assert_eq!(again["phase"], "lens", "{again}");
    clean(&s.run, &again);
    let after = next(&s.run, w, &Said::default());
    assert_eq!(verifiers(s), ["verify-1-0", "verify-2-0"], "{after}");
    after
}

#[test]
fn a_pass_a_resume_opens_for_other_work_verifies_a_finding_memory_set_aside_and_sifts_it_again() {
    let (s, w, step) = at_verify(true);
    let done = verifiers_die(&s, &w, &step);
    assert!(done["resume"].is_string(), "a lens is left: {done}");
    let after = resumed(&s, &w);
    let sifted = verify(&s, &w, &after, false);
    let end = judges(&s, &w, sifted);
    assert!(end.get("unjudged").is_none(), "{end}");
    let m = state::load(&s.run).unwrap().memory.unwrap();
    assert_eq!(m.inner.set_aside.len(), 1, "set aside again: {end}");
}

#[test]
fn a_finding_memory_no_longer_sets_aside_is_verified_in_the_pass_a_resume_opens() {
    let (s, w, step) = at_verify(true);
    let done = verifiers_die(&s, &w, &step);
    assert!(done["resume"].is_string(), "a lens is left: {done}");
    // The decision's code changed: this pass's sift raises the finding again.
    std::fs::write(s.repo.join("tool.py"), "x = 2\n").unwrap();
    let after = resumed(&s, &w);
    let sifted = verify(&s, &w, &after, false);
    let end = judges(&s, &w, sifted);
    assert!(end.get("unjudged").is_none(), "{end}");
    let m = state::load(&s.run).unwrap().memory.unwrap();
    assert!(m.inner.set_aside.is_empty(), "raised again: {end}");
    let (report, _) = artifacts(&s);
    assert!(report.contains("Medium in tool.py"), "{report}");
}
