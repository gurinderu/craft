//! The posts of one finding id joined: the round it was first raised in, how many rounds raised it, and the post it
//! is read from (issue #589).

use super::{Finding, Round};
use crate::external::text::date_ms;

/// A finding as one post reads, before the posts of its id are joined: `thread` when it is an inline root comment.
pub struct Raw {
    pub f: Finding,
    pub thread: bool,
}

/// The earlier of two by round, the first on a tie.
fn earlier<'a>(a: &'a Raw, b: &'a Raw) -> &'a Raw {
    if date_ms(&b.f.round.at) < date_ms(&a.f.round.at) {
        b
    } else {
        a
    }
}

/// The posts of one id as one finding: at its earliest round, counting its distinct rounds (an inline comment and a
/// review-body bullet of one review are one), read from its earliest thread — whose anchor, severity and replies
/// are the finding's — else from its earliest review-body bullet.
fn join(group: &[Raw]) -> Option<Finding> {
    let mut rounds: Vec<&Round> = Vec::new();
    for r in group {
        if !rounds.contains(&&r.f.round) {
            rounds.push(&r.f.round);
        }
    }
    let first = group.iter().reduce(earlier)?.f.round.clone();
    let from = group
        .iter()
        .filter(|r| r.thread)
        .reduce(earlier)
        .or_else(|| group.iter().reduce(earlier))?;
    let mut f = from.f.clone();
    f.round = first;
    f.rounds = u32::try_from(rounds.len()).unwrap_or(u32::MAX);
    Some(f)
}

/// The findings, one per id in the order the ids first appear.
pub fn joined(raws: Vec<Raw>) -> Vec<Finding> {
    let mut groups: Vec<(String, Vec<Raw>)> = Vec::new();
    for r in raws {
        match groups.iter_mut().find(|(id, _)| *id == r.f.id) {
            Some((_, g)) => g.push(r),
            None => groups.push((r.f.id.clone(), vec![r])),
        }
    }
    groups.iter().filter_map(|(_, g)| join(g)).collect()
}
