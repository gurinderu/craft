//! What a record names of what the run planned that this craft cannot run (realm @nick/craft,
//! #714).

use crate::report::Summary;

/// What this craft cannot run of what the run planned: each lens of a profile or lens it no
/// longer ships, a profile none of whose lenses was handed, a profile whose lenses it cannot list,
/// and the findings it cannot judge.
pub(super) fn not_run(sum: &Summary) -> Vec<String> {
    let mut out = Vec::new();
    for g in &sum.gone.lenses {
        if g.lenses.is_empty() {
            out.push(format!("audit:profile-gone:{}", g.profile));
        }
        out.extend(
            g.lenses
                .iter()
                .map(|l| format!("audit:lens-gone:{}:{l}", g.profile)),
        );
    }
    out.extend(
        sum.gone
            .unlisted
            .iter()
            .map(|u| format!("audit:profile-unlisted:{}", u.profile)),
    );
    let n = sum.gone.unverifiable.len();
    if n > 0 {
        out.push(format!("audit:unverifiable-findings:{n}"));
    }
    out
}
