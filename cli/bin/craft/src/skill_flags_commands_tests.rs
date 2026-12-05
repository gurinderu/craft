//! Each flag held to the command it stands on — another tool's (`gh`, `git`), a `craft` subcommand's as clap
//! builds it, or, in prose, the skill's run — and the memory flags' form: never beside `--run` on one command, and
//! `--recall-degraded` only as one quoted word.

use std::collections::BTreeSet;

use super::pieces::{Piece, craft_words, pieces};
use super::{MEMORY, built, longs, named};

/// What is wrong with the flags `words` (a `craft` command after its executable) give: each one the subcommand it
/// stands after does not take — its own arguments, `--help`, and the globals its parents propagate — or, alone, that
/// it names no craft subcommand, or one that has subcommands of its own.
fn craft_wrongs(words: &str) -> Vec<String> {
    let mut command = built();
    let mut path: Vec<&str> = Vec::new();
    let mut wrong = Vec::new();
    for word in words.split_whitespace() {
        let flags = named(word);
        if flags.is_empty() {
            if let Some(sub) = command.find_subcommand(word).cloned() {
                path.push(word);
                command = sub;
            }
            continue;
        }
        let takes = longs(&command);
        let at = path.join(" ");
        wrong.extend(
            flags
                .into_iter()
                .filter(|f| !takes.contains(f))
                .map(|f| format!("{f} on `craft {at}`")),
        );
    }
    if path.is_empty() || command.has_subcommands() {
        let at: String = words.chars().take(40).collect();
        return vec![format!("`craft {at}` names no craft command")];
    }
    wrong
}

/// Each flag `text` names where the command it stands on does not take it — on another tool's command a flag
/// `foreign` does not pair with that command, on a `craft` command one its subcommand does not take, in prose one
/// the skill's run does not take (`takes`) — and what kept the text from being read whole.
pub(super) fn misplaced(
    text: &str,
    takes: &BTreeSet<String>,
    foreign: &[(&str, &str)],
) -> Vec<String> {
    let (all, mut wrong) = pieces(text);
    for piece in all {
        let (on, fits): (String, BTreeSet<String>) = match piece {
            Piece::Craft(c) => {
                wrong.extend(craft_wrongs(craft_words(&c).unwrap_or_default()));
                continue;
            }
            Piece::Foreign(c) => {
                let fits = foreign
                    .iter()
                    .filter(|(_, cmd)| c.starts_with(cmd))
                    .map(|(f, _)| (*f).to_owned())
                    .collect();
                (c, fits)
            }
            Piece::Prose(c) => (c, takes.clone()),
        };
        wrong.extend(
            named(&on)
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

/// What is wrong with the memory flags' form in `text`: a `craft` command carrying `--run` beside one (a resume takes
/// none: clap refuses them), and each `--recall-degraded` not written as one quoted word, `'--recall-degraded=<…>'`
/// or `"--recall-degraded=<…>"`, its closing quote on the same line right after its value.
pub(super) fn memory_wrongs(text: &str) -> Vec<String> {
    let (all, mut wrong) = pieces(text);
    for piece in all {
        let Piece::Craft(c) = piece else { continue };
        let said = named(&c);
        if said.contains("--run") && MEMORY.iter().any(|m| said.contains(*m)) {
            wrong.push(format!("a resume with a memory flag: {c}"));
        }
    }
    let parts: Vec<&str> = text.split("--recall-degraded").collect();
    for w in parts.windows(2) {
        let [before, after] = w else { continue };
        let quote = before.chars().last().filter(|q| matches!(q, '\'' | '"'));
        let value = after.strip_prefix('=').and_then(|v| v.lines().next());
        let quoted = quote.zip(value).is_some_and(|(q, v)| {
            v.split_once(q)
                .is_some_and(|(value, _)| !value.trim().is_empty())
        });
        if !quoted {
            let at: String = after.chars().take(20).collect();
            wrong.push(format!(
                "`--recall-degraded{at}` is not one quoted word `'--recall-degraded=<…>'`"
            ));
        }
    }
    wrong
}

#[test]
fn a_flag_off_the_command_it_belongs_to_is_misplaced() {
    let takes = super::run_flags("triage");
    let foreign = [("--jq", "gh api")];
    let fine = "Run `sh \"<p>/bin/craft\" triage run --backend codex --report <f>`, then:\n\n```sh\ngh api graphql \\\n  --jq '.x'\n```\n\nThe gate: `sh \"<p>/bin/craft\" review gate --cwd <d> --base main`; help: `craft triage run --help`; the store: `sh <p>/bin/craft runs --store <s> recurring --path <f> --json`, `\"$CRAFT_BIN\" runs recurring --store <s>`.\n";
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
            fine.replace("<p>/bin/craft runs --store", "<p>/bin/craft runs --stor"),
            "a flag `runs` has not",
        ),
        (
            fine.replace("recurring --store <s>", "--store <s>"),
            "a command with subcommands of its own",
        ),
        (
            format!("{fine}\n```sh\ncraft triage run --backend codex\n"),
            "a code fence never closed",
        ),
    ] {
        let got = misplaced(&broken, &takes, &foreign);
        assert_eq!(got.len(), 1, "{why}: {got:?}");
    }
}

#[test]
fn memory_wrongs_reads_a_resume_with_memory_and_each_recall_degraded() {
    let fine = "Add `--no-recall --prior-decisions <f>` and `'--recall-degraded=<why>'`, or `\"--recall-degraded=x y\"`.\n\n```sh\n# don't\ncraft audit run --backend codex --run <d>\n```\n";
    assert_eq!(memory_wrongs(fine), Vec::<String>::new());
    let resume = "craft audit run --backend codex --run <d>";
    for (broken, why) in [
        (
            fine.replace(resume, &format!("{resume} --no-recall")),
            "memory on a `craft` resume",
        ),
        (
            fine.replace(
                resume,
                "sh <p>/bin/craft audit run --run <d> --prior-decisions f",
            ),
            "an unquoted `sh` resume",
        ),
        (
            fine.replace(resume, "\"$CRAFT_BIN\" audit run --run <d> --no-recall"),
            "a `$CRAFT_BIN` resume",
        ),
        (
            fine.replace("`'--recall-degraded=<why>'`", "`--recall-degraded <why>`"),
            "its text after a space",
        ),
        (
            fine.replace("`'--recall-degraded=<why>'`", "`--recall-degraded=<why>`"),
            "not quoted",
        ),
        (
            fine.replace("`'--recall-degraded=<why>'`", "`--recall-degraded`"),
            "no `=<…>`",
        ),
        (
            fine.replace("`'--recall-degraded=<why>'`", "`'--recall-degraded=<why>`"),
            "no closing quote",
        ),
        (
            fine.replace("`'--recall-degraded=<why>'`", "`'--recall-degraded='`"),
            "no value",
        ),
    ] {
        let got = memory_wrongs(&broken);
        assert_eq!(got.len(), 1, "{why}: {got:?}");
    }
}
