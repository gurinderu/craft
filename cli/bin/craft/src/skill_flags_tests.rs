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

/// Where a piece of a skill's text belongs: another tool's command (`gh …`, `git …`, by its text), the skill's own
/// `craft` command, or prose — whose flags are the `craft` command's too.
#[derive(Debug, PartialEq)]
enum Piece {
    Foreign(String),
    Craft(String),
    Prose(String),
}

/// What `command` (an inline code span or the lines of one fenced command) is.
fn piece_of(command: &str) -> Piece {
    let c = command.trim_start();
    if c.starts_with("gh ") || c.starts_with("git ") {
        Piece::Foreign(c.to_owned())
    } else if c.starts_with("craft ") || c.contains("bin/craft\" ") {
        Piece::Craft(c.to_owned())
    } else {
        Piece::Prose(command.to_owned())
    }
}

/// `text` cut into pieces: each fenced block's commands — a line at its left edge opening with `gh`, `git`, `sh` or
/// `craft` and every line after it up to the next such line —, each inline code span, and the prose between them.
fn pieces(text: &str) -> Vec<Piece> {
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
        match fenced.as_mut() {
            Some(cmds) => {
                let opens = ["gh ", "git ", "sh ", "craft "]
                    .iter()
                    .any(|w| line.starts_with(w));
                match cmds.last_mut() {
                    Some(last) if !opens => last.push_str(&format!("\n{line}")),
                    _ => cmds.push(line.to_owned()),
                }
            }
            None => prose.push_str(&format!("{line}\n")),
        }
    }
    for (i, part) in prose.split('`').enumerate() {
        out.push(if i % 2 == 1 {
            piece_of(part)
        } else {
            Piece::Prose(part.to_owned())
        });
    }
    out
}

/// Each flag `text` names where the command it stands on does not take it: on another tool's command a flag
/// `foreign` does not pair with that command, anywhere else a flag `craft <kind> run` does not take (`takes`).
fn misplaced(text: &str, takes: &BTreeSet<String>, foreign: &[(&str, &str)]) -> Vec<String> {
    let mut wrong = Vec::new();
    for piece in pieces(text) {
        let (Piece::Foreign(on) | Piece::Craft(on) | Piece::Prose(on)) = &piece;
        let fits = |f: &str| match &piece {
            Piece::Foreign(c) => foreign
                .iter()
                .any(|(ff, cmd)| *ff == f && c.starts_with(cmd)),
            Piece::Craft(_) | Piece::Prose(_) => takes.contains(f),
        };
        wrong.extend(named(on).into_iter().filter(|f| !fits(f)).map(|f| {
            let at: String = on.trim().chars().take(40).collect();
            format!("{f} on `{at}`")
        }));
    }
    wrong
}

#[test]
fn every_flag_a_codex_skill_names_is_one_the_command_it_stands_on_takes() {
    for Skill {
        name,
        kind,
        foreign,
        ..
    } in SKILLS
    {
        let wrong = misplaced(&skill(name), &run_flags(kind), foreign);
        assert!(wrong.is_empty(), "{name}: {wrong:?}");
    }
}

#[test]
fn a_flag_off_the_command_it_belongs_to_is_misplaced() {
    let takes = run_flags("triage");
    let foreign = [("--jq", "gh api")];
    let fine = "Run `sh \"<p>/bin/craft\" triage run --backend codex --report <f>`, then:\n\n```sh\ngh api graphql \\\n  --jq '.x'\n```\n";
    assert_eq!(misplaced(fine, &takes, &foreign), Vec::<String>::new());
    let on_craft = fine.replace("--report <f>", "--report <f> --jq .x");
    assert_eq!(
        misplaced(&on_craft, &takes, &foreign).len(),
        1,
        "--jq on the craft run line"
    );
    let on_git = fine.replace("gh api graphql", "git log");
    assert_eq!(
        misplaced(&on_git, &takes, &foreign).len(),
        1,
        "--jq on another tool's command"
    );
    let unknown = format!("{fine}Add `--fast`.");
    assert_eq!(
        misplaced(&unknown, &takes, &foreign).len(),
        1,
        "a flag no command takes"
    );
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

const MEMORY: [&str; 3] = ["--no-recall", "--prior-decisions", "--recall-degraded"];

/// What is wrong with where `text` says the memory flags go: each paragraph naming `--no-recall` or
/// `--recall-degraded` holds the MCP-store branch they belong to, says to pass no memory flags without one and on a
/// resume; `--recall-degraded` takes its text only after `=`, quoted as one shell word; and no resume command carries
/// a memory flag.
fn memory_wrongs(text: &str) -> Vec<String> {
    let mut wrong = Vec::new();
    let paras = text
        .split("\n\n")
        .map(|p| p.split_whitespace().collect::<Vec<_>>().join(" "));
    let memory: Vec<String> = paras
        .filter(|p| p.contains("--no-recall") || p.contains("--recall-degraded"))
        .collect();
    if memory.is_empty() {
        wrong.push("no paragraph names the memory flags".to_owned());
    }
    for p in &memory {
        let resume = p
            .split("On a resume (`--run <dir>`) pass no")
            .nth(1)
            .and_then(|rest| rest.split('.').next());
        let held = [
            ("the MCP-store branch", p.contains("is an MCP store")),
            (
                "no memory flags without one",
                p.contains("is not MCP") && p.contains("pass no memory flags"),
            ),
            (
                "no memory flags on a resume",
                resume.is_some_and(|r| r.contains("memory flags")),
            ),
        ];
        wrong.extend(
            held.iter()
                .filter(|(_, ok)| !ok)
                .map(|(what, _)| format!("says not {what}")),
        );
    }
    let spaced = text
        .split("--recall-degraded")
        .skip(1)
        .filter(|rest| rest.starts_with(char::is_whitespace));
    wrong.extend(spaced.map(|_| "`--recall-degraded` given its text after a space".to_owned()));
    if text.contains("--recall-degraded") && !text.contains("'--recall-degraded=<why>'") {
        wrong.push("`--recall-degraded` never quoted as one word".to_owned());
    }
    wrong.extend(
        resumed_with_memory(text)
            .into_iter()
            .map(|c| format!("a resume with a memory flag: {c}")),
    );
    wrong
}

#[test]
fn each_codex_skill_names_the_memory_flags_for_an_mcp_store_and_never_on_a_resume() {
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
        let wrong = memory_wrongs(&text);
        assert!(wrong.is_empty(), "{name}: {wrong:?}");
    }
}

#[test]
fn memory_wrongs_reads_each_condition() {
    let fine = "If its memory backend is an MCP store, add `--no-recall --prior-decisions <f>` and \
                `'--recall-degraded=<why>'`. If the backend is not MCP, pass no memory flags. On a resume\n\
                (`--run <dir>`) pass no source or memory flags. Resume: `craft audit run --backend codex --run <d>`.\n";
    assert_eq!(memory_wrongs(fine), Vec::<String>::new());
    for (broken, why) in [
        (fine.replace("is an MCP store", "is a store"), "the branch"),
        (
            fine.replace("If the backend is not MCP, pass no memory flags. ", ""),
            "not MCP",
        ),
        (
            fine.replace(
                " On a resume\n(`--run <dir>`) pass no source or memory flags.",
                "",
            ),
            "resume",
        ),
        (
            fine.replace("--run <d>`", "--run <d> --no-recall`"),
            "memory on a resume",
        ),
        (
            format!("{fine}Or `--recall-degraded <why>`.\n"),
            "a spaced value",
        ),
    ] {
        assert_eq!(memory_wrongs(&broken).len(), 1, "{why}: {broken}");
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

/// Each place `text` spells `--pr` as a flag given a value — `--pr` then whitespace or `=`, whatever follows (`<n>`,
/// `42`, `$PR`, `{number}`, a quoted value, a URL) — never `--pr-base`, nor the word in a sentence that says not to
/// use it.
fn pr_flags(text: &str) -> Vec<String> {
    let b = text.as_bytes();
    text.match_indices("--pr")
        .filter(|&(at, _)| {
            let given = b
                .get(at + 4)
                .is_some_and(|&c| c == b'=' || c.is_ascii_whitespace());
            given && (at == 0 || b[at - 1] != b'-')
        })
        .map(|(at, _)| String::from_utf8_lossy(&b[at..(at + 12).min(b.len())]).into_owned())
        .collect()
}

/// The `gh api` commands `text` runs, each whole: a line continued by a trailing backslash joined to the next.
fn gh_commands(text: &str) -> Vec<String> {
    text.replace("\\\n", " ")
        .lines()
        .filter(|l| l.contains("gh api"))
        .map(str::to_owned)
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
    let got = pr_flags(
        "`--pr <number>`, --pr 42, --pr=42, --pr $PR, --pr {number}, --pr '42', --pr https://x/pull/1; \
         never `--pr` here; --pr-base <sha>",
    );
    assert_eq!(got.len(), 7, "{got:?}");
}

/// The session's own fetch: GraphQL review threads, the resolved and outdated ones dropped, a thread with no comment
/// skipped, each thread its own finding by its id, and a severity the session sets on each line — never the REST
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
        "its stable id ends with `::<thread_id>`",
        "if ($l | startswith(\"\\u0060\\u0060\\u0060\")) then {fenced: (.fenced | not), out: null}",
        "elif .fenced or $l == \"\" then {fenced: .fenced, out: null}",
        "// \"review thread\") as $t",
        "Then set each line's `severity` yourself",
    ] {
        assert!(flat.contains(pinned), "codex-triage: {pinned}");
    }
    let rest: Vec<String> = gh_commands(&text)
        .into_iter()
        .filter(|c| c.contains("/pulls/") && c.contains("/comments"))
        .collect();
    assert!(
        rest.is_empty(),
        "codex-triage runs the REST comments: {rest:?}"
    );
}
