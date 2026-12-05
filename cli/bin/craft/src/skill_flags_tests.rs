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
        memory: &["--prior-decisions"],
        foreign: &[("--paginate", "gh api"), ("--jq", "gh api")],
    },
    Skill {
        name: "codex-audit",
        kind: "audit",
        memory: &["--no-recall", "--prior-decisions", "--recall-degraded"],
        foreign: &[],
    },
];

#[test]
fn every_flag_a_codex_skill_names_is_one_its_run_takes() {
    for Skill {
        name,
        kind,
        foreign,
        ..
    } in SKILLS
    {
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
    for Skill {
        name, kind, memory, ..
    } in SKILLS
    {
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

/// Each place `text` spells `--pr` as a flag given a value: `--pr <…>`, `--pr 4…` or `--pr=…` (never `--pr-base`, nor
/// the word in a sentence that says not to use it).
fn pr_flags(text: &str) -> Vec<String> {
    let b = text.as_bytes();
    text.match_indices("--pr")
        .filter(|&(at, _)| {
            let rest = &b[at + 4..];
            let given = matches!(rest, [b'=', ..] | [b' ', b'<', ..])
                || matches!(rest, [b' ', d, ..] if d.is_ascii_digit());
            given && (at == 0 || b[at - 1] != b'-')
        })
        .map(|(at, _)| String::from_utf8_lossy(&b[at..(at + 12).min(b.len())]).into_owned())
        .collect()
}

/// On Codex every agent is a `codex exec -s read-only`, which has no network, so the triage's PR gatherer (an agent told
/// to run `gh api`) would gather nothing: `codex-triage` never offers `--pr`, anywhere in it, and says why.
#[test]
fn codex_triage_offers_no_pr_flag_anywhere_and_says_why() {
    let text = skill("codex-triage");
    assert_eq!(
        pr_flags(&text),
        Vec::<String>::new(),
        "codex-triage offers --pr"
    );
    assert!(text.contains("no network"), "codex-triage: why not --pr");
}

#[test]
fn pr_flags_reads_a_given_pr_and_leaves_the_rest() {
    let got = pr_flags("`--pr <number>`, --pr 42, --pr=42; never `--pr` here; --pr-base <sha>");
    assert_eq!(got.len(), 3, "{got:?}");
}

/// The session's own fetch: GraphQL review threads, the resolved and outdated ones dropped, a thread with no comment
/// skipped, each title made unique by its thread, and a severity the session sets on each line — never the REST
/// comments, which cannot tell a resolved thread.
#[test]
fn codex_triage_fetches_open_threads_by_graphql_and_the_session_sets_each_severity() {
    let text = skill("codex-triage");
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    for pinned in [
        "gh api graphql",
        "reviewThreads(first:100, after:$endCursor)",
        "select((.isResolved or .isOutdated) | not)",
        "(.comments.nodes[0] // empty) as $c",
        "(thread …\\(.id[-6:]))",
        "Then set each line's `severity` yourself",
    ] {
        assert!(flat.contains(pinned), "codex-triage: {pinned}");
    }
    let rest = text
        .lines()
        .find(|l| l.contains("gh api") && l.contains("/comments"));
    assert!(
        rest.is_none(),
        "codex-triage runs the REST comments: {rest:?}"
    );
}
