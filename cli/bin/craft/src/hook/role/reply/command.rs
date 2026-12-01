//! Whether a shell command publishes to a pull request (realm @nick/craft, node #838):
//! `gh pr comment`, `gh pr review`, or `gh api` posting a review, a review comment, a reply in a
//! review thread or a conversation comment. `craft review post` is none: it publishes a finding of
//! the review that just ran, not a reply after fixes. A command the reading misses runs unchecked.

use std::path::Path;

use super::words::segments;

/// The human's waiver, written in front of the command (realm @nick/craft, node #838).
pub const WAIVER: &str = "CRAFT_REREVIEW_WAIVED=1";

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

/// The publication `command` makes, `None` when it makes none this reading sees.
pub fn recognize(command: &str) -> Option<Publish> {
    let segs = segments(command);
    let waived = segs.iter().flatten().any(|w| w == WAIVER);
    let target = segs.iter().find_map(|seg| {
        seg.iter()
            .enumerate()
            .filter(|(_, w)| Path::new(w.as_str()).file_name().is_some_and(|n| n == "gh"))
            .find_map(|(at, _)| gh(seg.get(at + 1..).unwrap_or_default()))
    })?;
    Some(Publish { target, waived })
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
        let (flag, attached) = match w.split_once('=') {
            Some((f, v)) if f.starts_with("--") => (f, Some(v.to_owned())),
            _ => (w.as_str(), None),
        };
        if !flag.starts_with('-') || flag == "-" {
            target.selector = target.selector.or_else(|| Some(w.clone()));
            continue;
        }
        let value = if VALUED.contains(&flag) && attached.is_none() {
            words.next().cloned()
        } else {
            attached
        };
        if matches!(flag, "-R" | "--repo") {
            target.repo = value;
        }
    }
    target
}

#[cfg(test)]
#[path = "command_tests.rs"]
mod tests;
