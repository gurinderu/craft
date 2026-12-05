//! A skill's text cut into the commands it names and the prose between them, and each flag held to the command it
//! stands on: another tool's (`gh`, `git`), a `craft` subcommand's as clap defines it, or, in prose, the skill's run.

use std::collections::BTreeSet;

use clap::CommandFactory;

use super::{longs, named};
use crate::Cli;

/// Where a piece of a skill's text belongs: another tool's command (`gh …`, `git …`, by its text), a `craft`
/// command, or prose — whose flags are the skill's `craft <kind> run`'s.
#[derive(Debug, PartialEq)]
pub(super) enum Piece {
    Foreign(String),
    Craft(String),
    Prose(String),
}

/// The words after the craft executable `command` runs: `craft …`, `sh <root>/bin/craft …` (the path quoted or not)
/// or `"$CRAFT_BIN" …`; none when it runs no craft.
fn craft_words(command: &str) -> Option<&str> {
    let c = command.trim_start();
    ["craft ", "\"$CRAFT_BIN\" ", "$CRAFT_BIN "]
        .iter()
        .find_map(|exe| c.strip_prefix(exe))
        .or_else(|| {
            ["bin/craft\" ", "bin/craft "]
                .iter()
                .find_map(|exe| c.split_once(exe).map(|(_, rest)| rest))
        })
}

/// What `command` (an inline code span or one fenced command) is.
fn piece_of(command: &str) -> Piece {
    let c = command.trim_start();
    if c.starts_with("gh ") || c.starts_with("git ") {
        Piece::Foreign(c.to_owned())
    } else if craft_words(c).is_some() {
        Piece::Craft(c.to_owned())
    } else {
        Piece::Prose(command.to_owned())
    }
}

/// Whether `command` is whole: not continued by a trailing backslash, not inside an open single-quoted string.
fn whole(command: &str) -> bool {
    !command.trim_end().ends_with('\\') && command.matches('\'').count().is_multiple_of(2)
}

/// `text` cut into pieces: each fenced block's commands — a line and the lines that continue it (a trailing
/// backslash, an open single quote) —, each inline code span, and the prose between them.
///
/// # Panics
/// When a code fence is never closed: its commands would be read as nothing.
pub(super) fn pieces(text: &str) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut prose = String::new();
    let mut fenced: Option<Vec<String>> = None;
    for line in text.lines() {
        if line.starts_with("```") {
            match fenced.take() {
                Some(cmds) => out.extend(cmds.iter().map(|c| piece_of(c))),
                None => fenced = Some(Vec::new()),
            }
            continue;
        }
        if let Some(cmds) = fenced.as_mut() {
            match cmds.last_mut() {
                Some(last) if !whole(last) => {
                    last.push('\n');
                    last.push_str(line);
                }
                _ => cmds.push(line.to_owned()),
            }
        } else {
            prose.push_str(line);
            prose.push('\n');
        }
    }
    assert!(fenced.is_none(), "a code fence never closed");
    for (i, part) in prose.split('`').enumerate() {
        out.push(if i % 2 == 1 {
            piece_of(part)
        } else {
            Piece::Prose(part.to_owned())
        });
    }
    out
}

/// The `craft` subcommand `words` name (`review gate`, `triage run`, `runs recurring`) and the long flags it takes,
/// as clap defines them; an error when they name none, or a command that has subcommands of its own.
fn craft_command(words: &str) -> Result<(String, BTreeSet<String>), String> {
    let mut command = Cli::command();
    let mut path = Vec::new();
    for word in words.split_whitespace() {
        let Some(sub) = command.find_subcommand(word).cloned() else {
            break;
        };
        path.push(word);
        command = sub;
    }
    if path.is_empty() || command.has_subcommands() {
        let at: String = words.chars().take(40).collect();
        return Err(format!("`craft {at}` names no craft command"));
    }
    Ok((path.join(" "), longs(&command)))
}

/// Each flag `text` names where the command it stands on does not take it: on another tool's command a flag
/// `foreign` does not pair with that command, on a `craft` command a flag its subcommand does not take, in prose a
/// flag the skill's run does not take (`takes`); and each `craft` command that names no subcommand.
pub(super) fn misplaced(
    text: &str,
    takes: &BTreeSet<String>,
    foreign: &[(&str, &str)],
) -> Vec<String> {
    let mut wrong = Vec::new();
    for piece in pieces(text) {
        let (on, fits): (&String, BTreeSet<String>) = match &piece {
            Piece::Foreign(c) => (
                c,
                foreign
                    .iter()
                    .filter(|(_, cmd)| c.starts_with(cmd))
                    .map(|(f, _)| (*f).to_owned())
                    .collect(),
            ),
            Piece::Craft(c) => match craft_command(craft_words(c).unwrap_or_default()) {
                Ok((_, flags)) => (c, flags),
                Err(why) => {
                    wrong.push(why);
                    continue;
                }
            },
            Piece::Prose(c) => (c, takes.clone()),
        };
        wrong.extend(
            named(on)
                .into_iter()
                .filter(|f| !fits.contains(f))
                .map(|f| {
                    let at: String = on.trim().chars().take(40).collect();
                    format!("{f} on `{at}`")
                }),
        );
    }
    wrong
}

#[test]
fn a_flag_off_the_command_it_belongs_to_is_misplaced() {
    let takes = super::run_flags("triage");
    let foreign = [("--jq", "gh api")];
    let fine = "Run `sh \"<p>/bin/craft\" triage run --backend codex --report <f>`, then:\n\n```sh\ngh api graphql \\\n  --jq '.x'\n```\n\nThe gate: `sh \"<p>/bin/craft\" review gate --cwd <d> --base main`; the store: `sh <p>/bin/craft runs recurring --path <f>`, `\"$CRAFT_BIN\" runs recurring --path <f>`.\n";
    assert_eq!(misplaced(fine, &takes, &foreign), Vec::<String>::new());
    for (broken, why) in [
        (
            fine.replace("--report <f>", "--report <f> --jq .x"),
            "--jq on the craft run line",
        ),
        (
            fine.replace("gh api graphql", "git log"),
            "--jq on another tool's command",
        ),
        (format!("{fine}Add `--fast`."), "a flag no command takes"),
        (
            fine.replace("--base main", "--base main --depth light"),
            "a run's flag on `review gate`",
        ),
        (
            fine.replace("review gate", "review gaze"),
            "a subcommand craft has not",
        ),
        (
            fine.replace("<p>/bin/craft runs recurring", "<p>/bin/craft runs"),
            "a command with subcommands of its own",
        ),
        (
            fine.replace(
                "\"$CRAFT_BIN\" runs recurring --path",
                "\"$CRAFT_BIN\" runs recurring --depth",
            ),
            "a flag off `\"$CRAFT_BIN\"`'s command",
        ),
    ] {
        assert_eq!(
            misplaced(&broken, &takes, &foreign).len(),
            1,
            "{why}: {broken}"
        );
    }
}

#[test]
fn a_fenced_command_starts_on_any_line_its_previous_one_does_not_continue() {
    let text = "```sh\nCRAFT_BIN=x\n\"$CRAFT_BIN\" runs recurring --path a\ngh api graphql -f q='\nx\n' \\\n  --jq '.y'\n```\n";
    let got = pieces(text);
    assert_eq!(
        got[..3],
        [
            Piece::Prose("CRAFT_BIN=x".to_owned()),
            Piece::Craft("\"$CRAFT_BIN\" runs recurring --path a".to_owned()),
            Piece::Foreign("gh api graphql -f q='\nx\n' \\\n  --jq '.y'".to_owned()),
        ]
    );
}

#[test]
#[should_panic(expected = "a code fence never closed")]
fn a_code_fence_never_closed_fails() {
    let _pieces = pieces("Run:\n\n```sh\ncraft triage run --backend codex --run <d> --no-recall\n");
}
