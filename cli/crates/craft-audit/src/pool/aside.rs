//! A finding the decision memory set aside, told apart by what neither settling nor memory
//! rewrites, so the report and the resume agree it needs no verifier.

use serde_json::Value;

use super::Pooled;
use crate::state::AuditState;

/// What tells one finding from another, pooled or settled: settling adds its tier and caps its
/// severity, keeping its lens's as `lensSeverity`, and memory sets findings aside and moves the
/// refuted last, but none rewrites these.
fn identity(f: &Value) -> [Option<&Value>; 5] {
    let lens = f.get("lensSeverity").or_else(|| f.get("severity"));
    [
        f.get("file"),
        f.get("line"),
        f.get("title"),
        f.get("source"),
        lens,
    ]
}

/// Whether `a` and `b` are the same finding, each pooled or settled.
#[must_use]
pub(super) fn same(a: &Value, b: &Value) -> bool {
    identity(a) == identity(b)
}

/// The findings the run's last memory sift set aside, kept until its next sift starts; none
/// without memory. What reads the run as it ended — the report, whether a resume opens a pass —
/// leaves them out of [`super::unjudged`]; a pass's verifiers do not, since that pass's own sift,
/// after them, may not set a finding aside again.
#[must_use]
pub fn set_aside(s: &AuditState) -> &[Value] {
    s.memory.as_ref().map_or(&[], |m| &m.inner.set_aside)
}

/// Where in `list` each of `wanted` stands, each place taken once; one not there is in none.
#[must_use]
fn places<'a>(list: &[Value], wanted: impl IntoIterator<Item = &'a Value>) -> Vec<usize> {
    let mut taken: Vec<usize> = Vec::new();
    for f in wanted {
        let found = (0..list.len())
            .find(|&j| !taken.contains(&j) && list.get(j).is_some_and(|g| same(g, f)));
        taken.extend(found);
    }
    taken
}

/// The settled findings the report reads, and where among them stands each one waiting for a
/// verdict, apart by whether this craft can judge it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reported {
    pub settled: Vec<Value>,
    /// Those a resume hands a verifier ([`super::unjudged`]).
    pub unjudged: Vec<usize>,
    /// Those no verifier of this craft can judge ([`super::unverifiable`]).
    pub unverifiable: Vec<usize>,
}

/// A finding memory kept, as settling would leave it now: one an older binary settled before the
/// form-rule cap ([`crate::repo_rule::cap`]) is lowered, keeping as `lensSeverity` the severity it
/// stood at when no lens severity was kept beside it.
fn kept(f: &Value) -> Value {
    let mut out = crate::repo_rule::cap(f);
    let moved = out.get("severity") != f.get("severity");
    if let Some(o) = out
        .as_object_mut()
        .filter(|o| moved && !o.contains_key("lensSeverity"))
    {
        o.insert(
            "lensSeverity".into(),
            f.get("severity").cloned().unwrap_or(Value::Null),
        );
    }
    out
}

/// The settled findings the report reads, and where among them each unjudged and unverifiable one
/// stands: memory's list once its sift is complete, which leaves out what it set aside and moves
/// the refuted last, each found there as itself and capped as settling caps it now ([`kept`]);
/// else the pool's, which leaves the superseded out, each at its live place.
#[must_use]
pub fn reported(s: &AuditState, pool: &[Pooled]) -> Reported {
    let open = super::unjudged(pool, &s.tasks, set_aside(s));
    let gone = super::unverifiable(pool, &s.tasks, set_aside(s));
    if let Some(m) = s.memory.as_ref().filter(|m| m.complete) {
        let at = |of: &[usize]| {
            let found = of.iter().filter_map(|&i| pool.get(i)).map(|p| &p.finding);
            places(&m.findings, found)
        };
        return Reported {
            settled: m.findings.iter().map(kept).collect(),
            unjudged: at(&open),
            unverifiable: at(&gone),
        };
    }
    let live: Vec<usize> = (0..pool.len())
        .filter(|&i| pool.get(i).is_some_and(|p| !p.superseded))
        .collect();
    let at = |of: Vec<usize>| {
        of.into_iter()
            .filter_map(|i| live.iter().position(|&j| j == i))
            .collect()
    };
    Reported {
        settled: super::settle(pool, &s.tasks),
        unjudged: at(open),
        unverifiable: at(gone),
    }
}
