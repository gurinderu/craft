//! Every coverage gap the review files into `capped`, each written here through
//! [`craft_store::gap::entry`]: its key — the lens and the kind of gap, the same every run — then
//! its run's detail. The rankers across runs read the key back ([`craft_store::gap::key`]).

use craft_store::gap::entry;

/// A metrics lens that could not look, and why (files, errors).
#[must_use]
pub fn could_not_look(lens: &str, why: &str) -> String {
    entry(&format!("metrics-only lens {lens} could not look"), why)
}

/// `profile`'s metrics-only lenses that never returned, each hole as the rounds name it.
#[must_use]
pub fn never_returned(profile: &str, holes: &[String]) -> String {
    entry(
        &format!("{profile} metrics-only lenses that never returned"),
        &holes.join(" · "),
    )
}

/// `profile`'s critic follow-up `lens` that gave no findings.
#[must_use]
pub fn critic_dead(profile: &str, lens: &str) -> String {
    entry(
        &format!("{profile} critic follow-up lens {lens}"),
        CRITIC_DEAD,
    )
}

/// A changed Markdown file, `named`, the runbook signal could not read, and why: whether its change
/// touches a step is unknown, so the runbook lens may have missed it (realm @nick/craft, node #620).
#[must_use]
pub fn runbook_unread(named: &str, why: &str) -> String {
    entry(
        "runbook signal could not read a changed Markdown file",
        &format!(
            "{} could not be read ({why}): whether its change touches a runbook step is \
             unknown, and it was NOT reviewed by the runbook lens",
            crate::plain::visible(named)
        ),
    )
}

/// The repository's own reviewer `agent`, which the reviewer's allowed list names, that did not run,
/// and why (realm @nick/craft, node #844).
#[must_use]
pub fn listed_reviewer(agent: &str, why: &str) -> String {
    entry(
        &format!("extra lens {agent} the reviewer's allowed list names"),
        &format!("{why}; its review did not happen"),
    )
}

/// At most this many of a part's files a gap names, the rest counted.
const FILES_NAMED: usize = 10;

/// `profile`'s part, `files`, which the reviewer's allowed list left with no lens (realm
/// @nick/craft, node #844): no lens read it.
#[must_use]
pub fn none_allowed(profile: &str, files: &[String]) -> String {
    entry(
        &format!("{profile} part the reviewer's allowed list left with no lens"),
        &format!("NOT reviewed by any lens: {}", named(files)),
    )
}

/// The changed `files` no profile took, whatever they hold (realm @nick/craft, node #934): no lens
/// read them.
#[must_use]
pub fn unread(files: &[String]) -> String {
    entry(
        "changed files no profile took",
        &format!("NOT reviewed by any lens: {}", named(files)),
    )
}

/// `profile`'s files no lens its plan kept reads (realm @nick/craft, node #934): prose or data
/// whose whole-diff lenses and security the plan cut, say.
#[must_use]
pub fn unplanned(profile: &str, files: &[String]) -> String {
    entry(
        &format!("{profile} part's files no lens of its plan reads"),
        &format!("NOT reviewed by any lens: {}", named(files)),
    )
}

/// The first [`FILES_NAMED`] of `files`, the rest counted; each as the repository spells it, every
/// control shown, so two paths that differ by one read apart in "Not run" and the verdict line
/// (realm @nick/craft, node #884).
fn named(files: &[String]) -> String {
    let mut named = files
        .iter()
        .take(FILES_NAMED)
        .map(|f| crate::plain::visible(f))
        .collect::<Vec<_>>()
        .join(", ");
    if files.len() > FILES_NAMED {
        named.push_str(&format!(" and {} more", files.len() - FILES_NAMED));
    }
    named
}

/// `profile`'s contract lens, which the reviewer's allowed list names, on a part it left with no
/// other lens (realm @nick/craft, node #844): it runs beside a part's lenses, never alone.
#[must_use]
pub fn contract_alone(profile: &str) -> String {
    entry(
        &format!("{profile} contract lens the reviewer's allowed list names"),
        "not run: no ordinary lens runs on this part, and the contract lens runs only beside them",
    )
}

/// Why a critic follow-up lens is named as not having answered.
pub(crate) const CRITIC_DEAD: &str =
    "dispatched and returned no findings (died, or answered off-schema)";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_left_with_no_lens_names_ten_files_and_counts_the_rest() {
        let files = |n: usize| (0..n).map(|i| format!("f{i}.rs")).collect::<Vec<_>>();
        let ten = none_allowed("rust", &files(10));
        assert!(ten.ends_with("f8.rs, f9.rs"), "{ten}");
        let eleven = none_allowed("rust", &files(11));
        assert!(eleven.ends_with("f9.rs and 1 more"), "{eleven}");
        assert!(!eleven.contains("f10.rs"));
        assert!(none_allowed("rust", &files(1)).contains("NOT reviewed by any lens: f0.rs"));
    }
}
