//! `codex-triage`'s own promises: no `--pr` (Codex's agents have no network) and the session's GraphQL fetch of a
//! PR's open review threads.

use super::skill;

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
