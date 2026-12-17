//! The index read again once the graph's questions are asked (realm @nick/craft, node #533):
//! another run may index the same project meanwhile, and the graph swaps its new index in whole,
//! so answers from before and after the swap would mix. An index that cannot be read again leaves
//! the answers unchecked, which no later run takes (node #89).

use std::time::Instant;

use super::{GraphError, Ready};

/// The index of `r` read again within `until` after `during`; why the answers are not used when it
/// cannot be read ([`GraphError::Unchecked`]) or is another than the one asked
/// ([`GraphError::Moved`]).
///
/// # Errors
/// As above.
pub(super) fn recheck(r: &Ready, until: Instant, during: &'static str) -> Result<(), GraphError> {
    let after = r
        .cbm
        .index(&r.project, until)
        .map_err(|why| GraphError::Unchecked {
            project: r.project.clone(),
            during,
            why,
        })?;
    if (&after.at, &after.root) != (&r.index.at, &r.index.root) {
        return Err(GraphError::Moved {
            project: r.project.clone(),
            during,
        });
    }
    Ok(())
}
