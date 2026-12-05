//! Where a Codex skill says the memory flags go: only in the sentence that holds the MCP-store branch, never with
//! "always", never on a resume, and `--recall-degraded` only as one quoted word with its text after `=`.

use super::pieces::{Piece, pieces};
use super::{MEMORY, named};

/// The memory flags whose use is conditional: they turn the run's own recall off or qualify it.
const SWITCHES: [&str; 2] = ["--no-recall", "--recall-degraded"];

/// The sentences of `text` outside its code fences: each paragraph and list item cut at its full stops, its
/// whitespace flattened.
fn sentences(text: &str) -> Vec<String> {
    let mut units: Vec<String> = Vec::new();
    let mut unit = String::new();
    let mut fenced = false;
    for line in text.lines() {
        if line.starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        if line.trim().is_empty() || line.trim_start().starts_with("- ") {
            units.push(std::mem::take(&mut unit));
        }
        unit.push_str(line);
        unit.push(' ');
    }
    units.push(unit);
    units
        .iter()
        .map(|u| u.split_whitespace().collect::<Vec<_>>().join(" "))
        .flat_map(|u| u.split(". ").map(str::to_owned).collect::<Vec<_>>())
        .filter(|s| !s.is_empty())
        .collect()
}

/// The skill's `craft` commands that carry `--run` beside a memory flag: a resume takes none (clap refuses them).
fn resumed_with_memory(text: &str) -> Vec<String> {
    pieces(text)
        .into_iter()
        .filter_map(|p| match p {
            Piece::Craft(c) => Some(c),
            Piece::Foreign(_) | Piece::Prose(_) => None,
        })
        .filter(|c| {
            let said = named(c);
            said.contains("--run") && MEMORY.iter().any(|m| said.contains(*m))
        })
        .collect()
}

/// What each `--recall-degraded` in `text` gets wrong: its text after a space, no `=<why>`, or the flag and its text
/// not one single-quoted word.
fn degraded_wrongs(text: &str) -> Vec<String> {
    let parts: Vec<&str> = text.split("--recall-degraded").collect();
    parts
        .windows(2)
        .filter_map(|w| {
            let [before, after] = w else {
                return None;
            };
            if after.starts_with(char::is_whitespace) {
                Some("`--recall-degraded` given its text after a space")
            } else if !after.starts_with('=') {
                Some("`--recall-degraded` named without its `=<why>`")
            } else if !before.ends_with('\'') || !after.contains('\'') {
                Some("`--recall-degraded=` not quoted as one shell word")
            } else {
                None
            }
        })
        .map(str::to_owned)
        .collect()
}

/// What is wrong with where `text` says the memory flags go: each sentence naming `--no-recall` or
/// `--recall-degraded` holds the MCP-store branch and never says "always"; one sentence says to pass no memory flags
/// when the backend is not MCP, another on a resume; each `--recall-degraded` is one quoted word with its text after
/// `=`; and no resume command carries a memory flag.
pub(super) fn memory_wrongs(text: &str) -> Vec<String> {
    let all = sentences(text);
    let said: Vec<&String> = all
        .iter()
        .filter(|s| SWITCHES.iter().any(|f| s.contains(f)))
        .collect();
    let mut wrong = Vec::new();
    if said.is_empty() {
        wrong.push("no sentence names the memory flags".to_owned());
    }
    for s in said {
        if !s.contains("an MCP store") {
            wrong.push(format!("a memory flag outside the MCP-store branch: {s}"));
        } else if s.to_lowercase().contains("always") {
            wrong.push(format!("a memory flag \"always\": {s}"));
        }
    }
    let not_mcp = all
        .iter()
        .any(|s| s.contains("is not MCP") && s.contains("pass no memory flags"));
    if !not_mcp {
        wrong.push(
            "no sentence says to pass no memory flags when the backend is not MCP".to_owned(),
        );
    }
    let resume = all.iter().any(|s| {
        s.starts_with("On a resume (`--run <dir>`) pass no") && s.contains("memory flags")
    });
    if !resume {
        wrong.push("no sentence says to pass no memory flags on a resume".to_owned());
    }
    wrong.extend(degraded_wrongs(text));
    wrong.extend(
        resumed_with_memory(text)
            .into_iter()
            .map(|c| format!("a resume with a memory flag: {c}")),
    );
    wrong
}

const FINE: &str = "Project memory: recall as usual. If its memory backend is an MCP store, add \
`--no-recall --prior-decisions <f>` and `'--recall-degraded=<why>'`. If the backend is not MCP, pass no memory \
flags. On a resume\n(`--run <dir>`) pass no source or memory flags.\n\n```sh\ncraft audit run --backend codex --run <d>\n```\n";

#[test]
fn memory_wrongs_reads_each_condition() {
    assert_eq!(memory_wrongs(FINE), Vec::<String>::new());
    let resume = "craft audit run --backend codex --run <d>";
    for (broken, why) in [
        (
            FINE.replace("If its memory backend is an MCP store, add", "Add"),
            "outside the branch",
        ),
        (
            format!("{FINE}\nAlways pass `--no-recall`.\n"),
            "an \"always pass --no-recall\" paragraph",
        ),
        (
            FINE.replace("is an MCP store, add", "is an MCP store, always add"),
            "\"always\" in the branch",
        ),
        (
            FINE.replace("If the backend is not MCP, pass no memory flags. ", ""),
            "not MCP",
        ),
        (
            FINE.replace(
                "If the backend is not MCP, pass no memory flags.",
                "If the backend is not MCP, pass them too.",
            ),
            "not MCP said otherwise",
        ),
        (
            FINE.replace(
                " On a resume\n(`--run <dir>`) pass no source or memory flags.",
                "",
            ),
            "resume",
        ),
        (
            FINE.replace(
                "`--no-recall --prior-decisions <f>` and `'--recall-degraded=<why>'`",
                "`--prior-decisions <f>`",
            ),
            "no sentence names them",
        ),
        (
            format!("{FINE}\nWith an MCP store: `--recall-degraded <why>`.\n"),
            "a spaced value",
        ),
        (
            FINE.replace("`'--recall-degraded=<why>'`", "`--recall-degraded=<why>`"),
            "not one quoted word",
        ),
        (
            FINE.replace("`'--recall-degraded=<why>'`", "`--recall-degraded`"),
            "no `=<why>`",
        ),
        (
            FINE.replace(resume, &format!("{resume} --no-recall")),
            "memory on a `craft` resume",
        ),
        (
            FINE.replace(
                resume,
                "sh <p>/bin/craft audit run --run <d> --prior-decisions f",
            ),
            "memory on an unquoted `sh` resume",
        ),
        (
            FINE.replace(resume, "\"$CRAFT_BIN\" audit run --run <d> --no-recall"),
            "memory on a `$CRAFT_BIN` resume",
        ),
        (
            FINE.replace(
                resume,
                "CRAFT_BIN=x\n\"$CRAFT_BIN\" audit run --run <d> --no-recall",
            ),
            "a resume after a line that opens no command",
        ),
    ] {
        let got = memory_wrongs(&broken);
        assert_eq!(got.len(), 1, "{why}: {got:?}\n{broken}");
    }
}
