//! The hand-authored tables the check is configured by: the requirement groups both deliveries are held to, the
//! agents each ships alone by design, and the (agent, group) exemptions — each entry a reason, not a silence, and
//! each one swept once it excuses nothing (realm @nick/craft, node #57).

/// A requirement group: each requirement key with the rubric phrases that can name it.
pub type Group<'a> = &'a [(&'a str, &'a [&'a str])];
/// The groups by name.
pub type Registry<'a> = &'a [(&'a str, Group<'a>)];
/// An agent's exemptions: group name → reason.
pub type Exempted<'a> = &'a [(&'a str, &'a str)];
/// The exemptions by agent.
pub type Exemptions<'a> = &'a [(&'a str, Exempted<'a>)];
/// Agents shipped on one side only: name → reason.
pub type Excuses<'a> = &'a [(&'a str, &'a str)];

/// What the check compares by.
#[derive(Clone, Copy)]
pub struct Tables<'a> {
    pub unpaired: Excuses<'a>,
    pub port_only: Excuses<'a>,
    pub requirements: Registry<'a>,
    pub exemptions: Exemptions<'a>,
}

/// The outcomes an agent can reach, in its rubric's words: the uppercase tokens of OpenCode's machine-read
/// `VERDICT: X` line are left out on purpose — the line enumerates all four, so counting a token would call a port
/// that lost the outcome covered. `incomplete` is the rubric phrase that names the outcome.
pub const OUTCOMES: Group<'static> = &[
    ("ok", &["Approve", "Clean", "Healthy"]),
    ("concern", &["Warning", "Concerns"]),
    ("bad", &["Block", "At-risk", "UB-found"]),
    ("incomplete", &["INCOMPLETE (not run)"]),
];

/// The work-evidence line a review agent shows before a passing verdict (invariant #53): one fixed phrase.
pub const EVIDENCE: Group<'static> = &[("field", &["Evidence:"])];

/// The groups both deliveries are held to; a new required piece of content is a sibling entry here, landed with its
/// prose in both bodies.
pub const REQUIREMENTS: Registry<'static> = &[("verdict", OUTCOMES), ("evidence", EVIDENCE)];

/// Agents shipped for Claude Code only, each with why; an entry goes stale once its port exists or its file is gone.
pub const UNPAIRED_BY_DESIGN: Excuses<'static> = &[
    (
        "nix-reviewer",
        "the OpenCode delivery ships no Nix profile — there is no nix-review command to call it",
    ),
    (
        "engine-service",
        "a service agent the review engines launch by agentType from the Workflow sandbox — the OpenCode delivery ports none of them, so nothing there would launch it",
    ),
];

/// Agents shipped for OpenCode only, the mirror of [`UNPAIRED_BY_DESIGN`].
pub const PORT_ONLY_BY_DESIGN: Excuses<'static> = &[(
    "memory-recall",
    "the memory recall's OpenCode agent, read-only with the memory store's tools that review-task cuts — Claude Code runs the recall on its default agent, which has them, so it ships no agent for it",
)];

/// (agent, group) exemptions; one goes stale once the pair reaches the group's content identically.
pub const REQUIREMENT_EXEMPTIONS: Exemptions<'static> = &[];

/// The tables the repository's check runs with.
pub const REAL: Tables<'static> = Tables {
    unpaired: UNPAIRED_BY_DESIGN,
    port_only: PORT_ONLY_BY_DESIGN,
    requirements: REQUIREMENTS,
    exemptions: REQUIREMENT_EXEMPTIONS,
};

/// The value `name` maps to in `table`, its first entry.
pub fn lookup<T: Copy>(table: &[(&str, T)], name: &str) -> Option<T> {
    table.iter().find(|(n, _)| *n == name).map(|(_, v)| *v)
}
