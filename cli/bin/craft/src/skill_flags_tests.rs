//! The Codex skills run `craft review|triage|audit run --backend codex` by their text alone (realm @nick/craft, nodes
//! #293, #851): every flag a skill names is one its command takes, and each names the memory flags its run takes when
//! the project's store is one its `codex exec` agents cannot reach.

use std::collections::BTreeSet;
use std::path::Path;

use clap::CommandFactory;

use crate::Cli;

/// The long flags `craft <kind> run` takes, each as `--<name>`.
fn run_flags(kind: &str) -> BTreeSet<String> {
    let cli = Cli::command();
    let run = cli
        .find_subcommand(kind)
        .and_then(|c| c.find_subcommand("run"))
        .unwrap_or_else(|| panic!("craft {kind} run"));
    run.get_arguments()
        .filter_map(clap::Arg::get_long)
        .map(|l| format!("--{l}"))
        .collect()
}

/// Every `--name` the text spells: two dashes not after a letter, a digit or a dash, then the name.
fn named(text: &str) -> BTreeSet<String> {
    let b = text.as_bytes();
    let word = |c: u8| c.is_ascii_alphanumeric() || c == b'-';
    let mut found = BTreeSet::new();
    let mut i = 0;
    while let Some(at) = text[i..].find("--").map(|k| i + k) {
        let mut end = at + 2;
        while end < b.len() && word(b[end]) {
            end += 1;
        }
        let starts = b.get(at + 2).is_some_and(u8::is_ascii_lowercase);
        if (at == 0 || !word(b[at - 1])) && end > at + 2 && starts {
            found.insert(text[at..end].trim_end_matches('-').to_owned());
        }
        i = end.max(at + 2);
    }
    found
}

fn skill(name: &str) -> String {
    let at = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../skills")
        .join(name)
        .join("SKILL.md");
    std::fs::read_to_string(&at).unwrap_or_else(|e| panic!("{}: {e}", at.display()))
}

/// Each Codex skill, the kind its command runs, the flags it must name for an MCP store, and the flags it names that
/// belong to another command, each with that command.
const SKILLS: [(&str, &str, &[&str], &[(&str, &str)]); 3] = [
    (
        "codex-review",
        "review",
        &["--no-recall", "--prior-decisions", "--recall-degraded"],
        &[
            ("--approve", "gh pr review"),
            ("--request-changes", "gh pr review"),
            ("--merges", "git rev-list"),
        ],
    ),
    ("codex-triage", "triage", &["--prior-decisions"], &[]),
    (
        "codex-audit",
        "audit",
        &["--no-recall", "--prior-decisions", "--recall-degraded"],
        &[],
    ),
];

#[test]
fn every_flag_a_codex_skill_names_is_one_its_run_takes() {
    for (name, kind, _, foreign) in SKILLS {
        let takes = run_flags(kind);
        let elsewhere: BTreeSet<&str> = foreign.iter().map(|(f, _)| *f).collect();
        let unknown: Vec<String> = named(&skill(name))
            .into_iter()
            .filter(|f| !takes.contains(f) && !elsewhere.contains(f.as_str()))
            .collect();
        assert!(
            unknown.is_empty(),
            "{name}: `craft {kind} run` takes none of {unknown:?}"
        );
    }
}

#[test]
fn each_codex_skill_names_the_memory_flags_its_run_takes_for_an_mcp_store() {
    for (name, kind, memory, _) in SKILLS {
        let text = skill(name);
        let said = named(&text);
        for flag in memory {
            assert!(said.contains(*flag), "{name}: names no {flag}");
        }
        assert!(text.contains("MCP store"), "{name}: says when to pass them");
        // `--recall-degraded` takes its text only after `=`, quoted as one shell word.
        if said.contains("--recall-degraded") {
            assert!(text.contains("'--recall-degraded=<why>'"), "{name}");
        }
        assert!(run_flags(kind).contains("--prior-decisions"), "{kind}");
    }
}

#[test]
fn named_reads_flags_and_leaves_dashes_inside_words() {
    let got =
        named("run `--run <dir>` with '--recall-degraded=x', a re-review, a--b and -- alone, --X");
    assert_eq!(
        got,
        BTreeSet::from(["--recall-degraded".to_owned(), "--run".to_owned()])
    );
}
