//! What the retro offer says ([`super`]): the runs that call for it, or the release's review that
//! does, and what the retro is to read of them.

use super::{Row, SWITCH, Since, UNCLEAN, Why};

pub(super) fn text(n: usize, version: &str, since: &Since, why: Why) -> String {
    let retro = since.last_retro.is_some();
    let from = if retro {
        "the last retro"
    } else {
        "the first of them"
    };
    let runs = format!("{n} review run(s) of craft {version} in this repository since {from}");
    let theirs = "where their minutes and tokens went";
    let (what, read) = match why {
        Why::Release(r) => release(&r, retro),
        Why::Runs => (runs, theirs.to_owned()),
        Why::Unclean => (
            format!("{runs}, the last {UNCLEAN} without a clean verdict"),
            theirs.to_owned(),
        ),
        Why::Days(d) => (format!("{runs}, {d} days ago"), theirs.to_owned()),
    };
    format!(
        "craft: {what}. The craft:retro skill reads {read} and what to change in the review profile; it spends tokens, so offer it to the user in one line and run it only if they agree. To silence this offer, set {SWITCH}=0."
    )
}

/// What a release's review offers and what the retro reads of it: the craft version it ran on —
/// the one installed before the release, older than the hook's — which the retro reads by
/// (`--version`), or its runs would be left out (realm @nick/craft, node #763).
fn release(r: &Row, retro: bool) -> (String, String) {
    let since = if retro { " since the last retro" } else { "" };
    let (named, read) = if r.version.is_empty() {
        (String::new(), "the review runs".to_owned())
    } else {
        let v = &r.version;
        (format!("craft {v}"), format!("craft {v}'s review runs"))
    };
    let about: Vec<String> =
        r.pr.map(|n| format!("PR #{n}"))
            .into_iter()
            .chain((!named.is_empty()).then_some(named))
            .collect();
    let about = if about.is_empty() {
        String::new()
    } else {
        format!(" ({})", about.join(", "))
    };
    let flag = if r.version.is_empty() {
        String::new()
    } else {
        format!(" (`--version {}`)", r.version)
    };
    (
        format!("a release's review{about} finished in this repository{since}"),
        format!("where the minutes and tokens of {read} went{flag}"),
    )
}
