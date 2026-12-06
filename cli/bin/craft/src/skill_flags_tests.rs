//! The Codex skills run `craft review|triage|audit run --backend codex` by their text alone (realm @nick/craft, nodes
//! #293, #851). What this test holds is the text's structure, read against the binary's own clap definition: every
//! flag on a `craft` command is one its subcommand takes, every flag in prose one the skill's run takes, a `gh` or
//! `git` flag only on its own command; no `craft` command carries `--run` beside a memory flag; every
//! `--recall-degraded` is written `'--recall-degraded=<…>'`; every code fence is closed.
//!
//! It also holds each skill's word for a run another process holds to the binary's own exit for it
//! (`run::BUSY_EXIT`), as the flags are held to clap's.
//!
//! It does NOT check what the prose says about those flags — that the memory flags go only with an MCP store, none
//! without one, none on a resume, or any other condition a sentence states. String matching cannot keep that promise
//! (a sentence can always say the opposite in the words a check looks for); the skills' evals (`evals/evals.json`)
//! and reading them hold it.

use std::collections::BTreeSet;
use std::path::Path;

use clap::CommandFactory;

use crate::Cli;

/// The binary's command tree built, so each subcommand also holds what clap adds at build time: `--help` and the
/// global flags its parents propagate (`runs --store`, `--json`).
fn built() -> clap::Command {
    let mut cli = Cli::command();
    cli.build();
    cli
}

/// The long flags `command` takes, each as `--<name>`.
fn longs(command: &clap::Command) -> BTreeSet<String> {
    command
        .get_arguments()
        .filter_map(clap::Arg::get_long)
        .map(|l| format!("--{l}"))
        .collect()
}

/// The long flags `craft <kind> run` takes.
fn run_flags(kind: &str) -> BTreeSet<String> {
    let cli = built();
    let run = cli
        .find_subcommand(kind)
        .and_then(|c| c.find_subcommand("run"))
        .unwrap_or_else(|| panic!("craft {kind} run"));
    longs(run)
}

/// Every `--name` the text spells: two dashes not after a letter, a digit or a dash, then the name.
fn named(text: &str) -> BTreeSet<String> {
    let b = text.as_bytes();
    let word = |c: &u8| c.is_ascii_alphanumeric() || *c == b'-';
    let mut found = BTreeSet::new();
    let mut at = 0;
    while at + 2 < b.len() {
        let opens = b[at] == b'-' && b[at + 1] == b'-' && b[at + 2].is_ascii_lowercase();
        if !opens || (at > 0 && word(&b[at - 1])) {
            at += 1;
            continue;
        }
        let len = b[at..].iter().take_while(|c| word(c)).count();
        let flag = String::from_utf8_lossy(&b[at..at + len]);
        found.insert(flag.trim_end_matches('-').to_owned());
        at += len;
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

/// A Codex skill and what its text must hold to.
struct Skill {
    name: &'static str,
    /// The kind of run its command starts: `craft <kind> run`.
    kind: &'static str,
    /// The flags it must name for an MCP store.
    memory: &'static [&'static str],
    /// The flags it names that belong to another command, each with that command.
    foreign: &'static [(&'static str, &'static str)],
}

const SKILLS: [Skill; 3] = [
    Skill {
        name: "codex-review",
        kind: "review",
        memory: &["--no-recall", "--prior-decisions", "--recall-degraded"],
        foreign: &[
            ("--approve", "gh pr review"),
            ("--request-changes", "gh pr review"),
            ("--merges", "git rev-list"),
        ],
    },
    Skill {
        name: "codex-triage",
        kind: "triage",
        memory: &["--no-recall", "--prior-decisions", "--recall-degraded"],
        foreign: &[("--paginate", "gh api"), ("--jq", "gh api")],
    },
    Skill {
        name: "codex-audit",
        kind: "audit",
        memory: &["--no-recall", "--prior-decisions", "--recall-degraded"],
        foreign: &[],
    },
];

/// The memory flags: what a run recalls, passed by the session when the run's own agents cannot reach the store.
const MEMORY: [&str; 3] = ["--no-recall", "--prior-decisions", "--recall-degraded"];

#[test]
fn every_flag_a_codex_skill_names_is_one_the_command_it_stands_on_takes() {
    for Skill {
        name,
        kind,
        foreign,
        ..
    } in SKILLS
    {
        let wrong = commands::misplaced(&skill(name), &run_flags(kind), foreign);
        assert!(wrong.is_empty(), "{name}: {wrong:?}");
    }
}

#[test]
fn each_codex_skill_names_its_memory_flags_never_on_a_resume_and_recall_degraded_quoted() {
    for Skill {
        name, kind, memory, ..
    } in SKILLS
    {
        let text = skill(name);
        let said = named(&text);
        for flag in memory {
            assert!(said.contains(*flag), "{name}: names no {flag}");
            assert!(
                run_flags(kind).contains(*flag),
                "`craft {kind} run` takes no {flag}"
            );
        }
        let wrong = commands::memory_wrongs(&text);
        assert!(wrong.is_empty(), "{name}: {wrong:?}");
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

#[path = "skill_flags_pieces_tests.rs"]
mod pieces;

#[path = "skill_flags_commands_tests.rs"]
mod commands;

#[path = "skill_flags_triage_tests.rs"]
mod triage;

/// Each Codex skill names the exit a run another process holds ends with, as the binary defines it:
/// the session told to run it again, not to read it as a failure.
#[test]
fn each_codex_skill_names_the_exit_of_a_run_another_process_holds() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../skills");
    for skill in ["codex-review", "codex-triage", "codex-audit"] {
        let text = std::fs::read_to_string(root.join(skill).join("SKILL.md")).unwrap();
        let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let exit = crate::run::BUSY_EXIT;
        assert!(
            flat.contains(&format!("{exit} when another process held the run")),
            "{skill} names exit {exit}"
        );
    }
}
