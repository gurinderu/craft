//! Whether a shell command publishes to a pull request (realm @nick/craft, node #838):
//! `gh pr comment`, `gh pr review`, or `gh api` posting a review, a review comment, a reply in a
//! review thread or a conversation comment. `craft review post` is none: it publishes a finding of
//! the review that just ran, not a reply after fixes. A command the reading misses runs unchecked.

use std::path::Path;

use super::words::{flag, segments};

/// The human's waiver, written in front of the command (realm @nick/craft, node #838).
pub const WAIVER: &str = "CRAFT_REREVIEW_WAIVED=1";
/// Commands that run the command after them, which is then in command position too.
const WRAPPERS: [&str; 6] = ["rtk", "env", "command", "exec", "time", "nohup"];

/// The pull request a command names, as `gh pr view` takes it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Target {
    /// A number, a URL or a branch; none for the current branch's PR.
    pub selector: Option<String>,
    /// `<owner>/<repo>` (`--repo`, or the API route's), none for the checkout's own.
    pub repo: Option<String>,
    /// The API host a `gh api --hostname` named.
    pub host: Option<String>,
}

/// A command that publishes to the PR `target`; `waived` when it carries [`WAIVER`].
#[derive(Debug, PartialEq, Eq)]
pub struct Publish {
    pub target: Target,
    pub waived: bool,
}

/// The publication `command` makes, `None` when it makes none this reading sees: `gh` only in
/// command position. The waiver counts as an assignment in front of that `gh` call, or exported
/// by a simple command before it — never as a word anywhere else.
pub fn recognize(command: &str) -> Option<Publish> {
    let segs = segments(command);
    segs.iter().enumerate().find_map(|(at, seg)| {
        let (front, args) = gh_call(seg)?;
        let target = gh(args)?;
        let exported = segs
            .get(..at)
            .unwrap_or_default()
            .iter()
            .any(|s| exports(s));
        let waived = exported || front.iter().any(|w| w == WAIVER);
        Some(Publish { target, waived })
    })
}

/// A simple command whose command is `gh`: the words in front of it (assignments and wrappers),
/// and its arguments.
fn gh_call(seg: &[String]) -> Option<(&[String], &[String])> {
    let at = seg
        .iter()
        .position(|w| !(assignment(w) || WRAPPERS.contains(&w.as_str())))?;
    let (front, call) = seg.split_at(at);
    let (name, args) = call.split_first()?;
    Path::new(name)
        .file_name()
        .is_some_and(|n| n == "gh")
        .then_some((front, args))
}

/// `NAME=value`, a shell variable's assignment.
fn assignment(w: &str) -> bool {
    w.split_once('=').is_some_and(|(name, _)| {
        name.chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

/// `export … CRAFT_REREVIEW_WAIVED=1 …`.
fn exports(seg: &[String]) -> bool {
    matches!(seg.split_first(), Some((e, rest)) if e == "export" && rest.iter().any(|w| w == WAIVER))
}

/// The PR a `gh <args>` call publishes to.
fn gh(args: &[String]) -> Option<Target> {
    match (args.first()?.as_str(), args.get(1).map(String::as_str)) {
        ("pr", Some("comment" | "review")) => Some(pr(args.get(2..).unwrap_or_default())),
        ("api", _) => super::api::api(args.get(1..).unwrap_or_default()),
        _ => None,
    }
}

/// `gh pr comment|review <args>`: its first operand, and its `--repo`.
fn pr(args: &[String]) -> Target {
    const VALUED: [&str; 6] = ["-b", "--body", "-F", "--body-file", "-R", "--repo"];
    let mut target = Target::default();
    let mut words = args.iter();
    while let Some(w) = words.next() {
        if w == "--" {
            target.selector = target.selector.or_else(|| words.next().cloned());
            break;
        }
        if !w.starts_with('-') {
            target.selector = target.selector.or_else(|| Some(w.clone()));
            continue;
        }
        let (name, attached) = flag(w, &VALUED);
        let value = match attached {
            Some(v) => Some(v.to_owned()),
            None if VALUED.contains(&name) => words.next().cloned(),
            None => None,
        };
        if matches!(name, "-R" | "--repo") {
            target.repo = value;
        }
    }
    target
}

#[cfg(test)]
#[path = "command_tests.rs"]
mod tests;
