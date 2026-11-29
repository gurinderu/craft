//! What the work hook says in OpenCode (realm @nick/craft, node #288): the same shape as the
//! Claude Code texts per request kind, in OpenCode's words. It has no Workflow tool and no
//! craft:develop; skills load with its skill tool by directory name, and its review is the
//! rust-review skill with the review agents it dispatches, or the plugin's audit tool for a whole project.

use super::kind::Kind;
use super::text::{
    FOR_FINDINGS, REVIEWER, WHY_FINDINGS, delegate_both, delegate_fixes, fix_brief, if_request,
    launcher, off, re_review_line, recall_line, reminder_line, review_brief, subagent_memory,
    subagent_work,
};

// The OpenCode installer links skills by directory name: the memory skill is `memory`.
const MEMORY: &str = "the memory skill (record-decision, record-rule or record-question), and check the `memory backend:` line it prints";
const RECALL: &str = "load the memory skill with the skill tool and";
// No Workflow tool here: the re-review is the session's own pass over the fix commits, or for
// Rust the rust-review skill.
const RE_REVIEW: &str = "here in this session over git diff <that commit>..HEAD: for Rust code the rust-review skill, otherwise your own review pass";
// The plugin's triage-findings tool is the binary's triage, sift included (realm @nick/craft, node #562 B9); its
// delegated agents cannot read an MCP store, so the session's recall goes in as prior-decisions.
const TRIAGE: &str = "triage the findings here in this session, never in a subagent, whatever their number: call the triage-findings tool (the /triage-findings command), which runs craft triage run and sifts, validates and plans as addressing-findings (\"Who triages\") says, with report = the findings written to a file in the session's temporary directory whenever they live in a review report, and pr = the PR number whenever there is a PR, at least one of the two, pr-base = git merge-base origin/<trunk> <reviewed head> together with base = the reviewed head's SHA only when the reviewed head is a branch diverging from trunk; its delegated agents cannot read an MCP store, so the records you recalled are its memory: always pass prior-decisions = a JSON file, a list of them in the priorDecisions shape ([{\"kind\":\"decision\",\"title\":\"…\",\"scope\":\"src/a.rs\",\"body\":\"…\",\"date\":\"YYYY-MM-DD\",\"author\":\"…\",\"links\":[]}]), and when your recall failed say so rather than launch it on its own; read the plan file it names, and an answer headed INCOMPLETE is no finished triage; right after it returns, record each disposition and file its issues yourself";

// The review tool's tasks run on the same delegated agents, which cannot read an MCP store either: the session's
// recall goes in as --prior-decisions beside --no-recall wherever its backend is an MCP store, a failed one named with
// --recall-degraded; any other backend the run recalls for itself.
const REVIEW_MEMORY: &str = "craft: for craft's review tool (/craft-review): Recall with the memory skill as usual. If its memory backend is an MCP store — pinned by CRAFT_MEMORY or the craft-memory: line, or found by capability — the run's own agents cannot reach it, so always pass --no-recall, write what you recalled (possibly an empty list, in the priorDecisions shape) to a file and pass --prior-decisions <file>; if that recall failed or was cut short, also pass --recall-degraded=<why>, quoted as one word, e.g. '--recall-degraded=iskron_search refused'. If the backend is not MCP (harness, repo files or none), pass no memory flags: the run recalls for itself. On a resume (--run <dir>) pass no memory flags.";

fn memory_launcher() -> String {
    launcher("the memory skill", MEMORY)
}

fn findings_brief() -> String {
    fix_brief("the addressing-findings skill (skill tool)")
}

fn findings() -> String {
    [
        "craft: before your first tool call on this request, make one call: load the addressing-findings skill with the skill tool. Reading the PRs with gh first does not replace it.".to_owned(),
        recall_line(RECALL, "right after loading it"),
        re_review_line(RE_REVIEW),
        WHY_FINDINGS.to_owned(),
        memory_launcher(),
        format!("craft: {TRIAGE}."),
        delegate_fixes(&findings_brief(), "once triage is done and its dispositions are recorded"),
        off(),
    ]
    .join("\n")
}

fn review() -> String {
    [
        "craft: before your first tool call on this request, make one call: for Rust code, load the rust-review skill with the skill tool, or call the audit tool (the /audit command) for a whole project. Reading the PRs with gh first does not replace it.".to_owned(),
        "craft: why: rust-review runs the cargo gate and a severity-tiered checklist to an Approve/Warning/Block verdict and dispatches craft's review agents with a crafted brief; the audit tool reads every tracked file of the project as it stands and verifies each Medium-and-above finding into one report with a verdict.".to_owned(),
        memory_launcher(),
        REVIEW_MEMORY.to_owned(),
        format!(
            "craft: delegating a review to a reviewer agent is fine: paste this line verbatim into its brief: {} Fixing the findings stays here, with addressing-findings.",
            review_brief()
        ),
        off(),
    ]
    .join("\n")
}

fn other_language() -> String {
    [
        if_request(
            "load the addressing-findings skill with the skill tool",
            "for Rust code load the rust-review skill with the skill tool, or call the audit tool (the /audit command) for a whole project",
        ),
        recall_line(RECALL, FOR_FINDINGS),
        re_review_line(RE_REVIEW),
        memory_launcher(),
        REVIEW_MEMORY.to_owned(),
        delegate_both(TRIAGE, &findings_brief()),
        off(),
    ]
    .join("\n")
}

/// The text for a main session's request of `kind`.
pub fn prompt(kind: Kind) -> String {
    match kind {
        Kind::Findings => findings(),
        Kind::Review => review(),
        Kind::OtherLanguage => other_language(),
    }
}

/// The one line a later request in another script hears.
pub fn reminder() -> String {
    reminder_line(
        "load the addressing-findings skill",
        "rust-review or the audit tool",
        "the rust-review skill for Rust code, otherwise your own review pass over them in this session",
    )
}

/// What a subagent session hears on its first message.
pub fn subagent() -> String {
    [
        subagent_work(
            "load addressing-findings with the skill tool",
            "the main session triages, doing the sift itself",
        ),
        subagent_memory(),
        format!("craft: if your brief is only to review: {REVIEWER}."),
        "craft: the re-review loop belongs to the main session: report back and leave it there."
            .to_owned(),
        off(),
    ]
    .join("\n")
}
