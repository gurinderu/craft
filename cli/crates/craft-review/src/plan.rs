//! The plan of a profile's review from its scout's answer, as `planFromScout` and
//! `applyLightProfile` in `integrations/shared/review-plan.mjs` build it: rigor by size, the scout's picks, the
//! required lenses, the rigor floors, the surface gate and the light pass, in that order.
//! `content/parity/plan-cases.json` holds both ports to the same plans.

use craft_store::js::JsStr;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::agent::Model;
use crate::optional::admitted;
use crate::paths::{changes_production_code, is_contract_path, is_test_path};
use crate::profile::Profile;

/// At most this many repository rule files reach a lens prompt, as `REPO_RULES_MAX`.
pub(crate) const REPO_RULES_MAX: usize = 5;
/// And at most this many characters of their joined paths, as `REPO_RULES_MAX_CHARS`.
pub(crate) const REPO_RULES_MAX_CHARS: usize = 120;

/// What a profile's review runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub size_bucket: String,
    pub lenses: Vec<String>,
    pub max_rounds: u32,
    pub verify_votes: u32,
    pub is_library: bool,
    pub security_sensitive: bool,
    pub intent: String,
    pub spec: String,
    pub churn: Vec<String>,
    pub repo_rules: Vec<String>,
    /// Lenses the surface gate dropped.
    pub surface_dropped: Vec<String>,
    /// Whole-diff lenses a light pass did not dispatch.
    pub light_skipped: Vec<String>,
    /// The metrics-or-nothing lenses dropped for want of a code-metrics index. Optional, so a
    /// state written before it reads as a plan that dropped none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub metrics_dropped: Vec<String>,
    /// The signal-gated lenses of the roster held back for want of their diff signal (realm
    /// @nick/craft, node #625). Optional, as the two below, so a state written before it reads as a
    /// plan that held none back.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub signal_skipped: Vec<String>,
    /// The per-file lenses held back from a part of nothing but data.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub data_skipped: Vec<String>,
    /// The data files of a part with source beside them, which its per-file lenses do not read.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub data_files: Vec<String>,
    /// The lenses the reviewer's profile turned off ([`crate::composition`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub profile_off: Vec<String>,
    /// What the reviewer's allowed list made of the plan ([`crate::composition::allow`]); `None`
    /// with no list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allowed: Option<crate::composition::allow::PlanCut>,
}

impl Plan {
    /// Whether the reviewer's allowed list left this plan, which had lenses, with none (realm
    /// @nick/craft, node #844): its part is a coverage gap no other agent reads.
    #[must_use]
    pub fn left_with_no_lens(&self) -> bool {
        self.allowed.as_ref().is_some_and(|a| a.emptied)
    }

    /// The model its lenses run on, as the engine's `plan.lensModel`: its first lens's in
    /// `profile`, Opus when it plans none.
    #[must_use]
    pub fn lens_model(&self, profile: &Profile) -> Model {
        self.lenses
            .first()
            .and_then(|l| profile.lens(l))
            .map_or(Model::Opus, |l| l.model)
    }
}

/// What a plan is built from.
#[derive(Debug, Clone, Copy)]
pub struct PlanInput<'a> {
    pub profile: &'a Profile,
    /// The scout's answer; `None` when it gave none, for the conservative plan.
    pub scout: Option<&'a Value>,
    pub changed_files: &'a [String],
    /// The files of the change this profile was assigned ([`crate::coverage::assign`]): what it
    /// reads as its production code.
    pub profile_files: &'a [String],
    /// The paths its lenses read ([`crate::state::Track::read_paths`]): its files and the old paths
    /// of those renamed. The part is data only when every one of them is data, as the rounds and
    /// the critic judge what a lens reads (realm @nick/craft, node #625).
    pub read_paths: &'a [String],
    pub spec: &'a str,
    pub light: bool,
    /// Strict mode: the plan carries `maintainability` whatever the scout picked.
    pub strict: bool,
    /// Whether a code-metrics index covers the repository: without one the metrics-or-nothing
    /// lenses are dropped.
    pub metrics: bool,
    /// The optional lenses the run was asked for (`optional`), qualified by profile
    /// ([`crate::optional`]): each is added to the plan; any other optional lens stays out.
    pub optional: &'a [String],
    /// Whether the profile's changed lines hold a query string ([`crate::embedded_sql`]): the
    /// signal that adds the conditional `sql-queries` lens (realm @nick/craft, node #536).
    pub embedded_sql: bool,
    /// Whether the profile's part of the change adds a module, a crate, a public type or a format
    /// ([`crate::design`]): the signal that adds the `design` lens, optional otherwise (realm
    /// @nick/craft, node #534).
    pub design: bool,
    /// The lens signals the profile's part shows ([`crate::lens_signal`]); `None` when unknown,
    /// which admits every signal-gated lens.
    pub signals: Option<&'a [String]>,
    /// The lines the profile's part changed ([`crate::size`]): its size, unless its profile is
    /// sized by its scout or they could not be counted (`None`), when the scout's answer is.
    pub changed_lines: Option<u64>,
    /// The project's properties the reviewer's profile sets ([`crate::project::properties`]): its
    /// facts taken over the scout's, its risks added to what the scout saw.
    pub project: &'a crate::project::properties::Properties,
}

/// Rounds and verifier votes by size, as `RIGOR_BY_SIZE`.
fn rigor(size: &str) -> (u32, u32) {
    match size {
        "small" => (1, 1),
        "large" => (3, 3),
        _ => (2, 1),
    }
}

fn push_missing(lenses: &mut Vec<String>, l: &str) {
    if !lenses.iter().any(|x| x == l) {
        lenses.push(l.to_owned());
    }
}

/// The roster as a blanket fill takes it: no conditional lens, nothing of the optional pass the
/// run did not ask for.
fn blanket(p: &Profile, optional: &[String]) -> Vec<String> {
    p.lenses
        .iter()
        .filter(|l| !l.conditional && admitted(p, &l.id, optional))
        .map(|l| l.id.clone())
        .collect()
}

/// The security floor's lenses of the roster, as a blanket fill takes them: the profile's
/// `securityFloor` ids (realm @nick/craft, node #552).
fn security_floor(p: &Profile, optional: &[String]) -> Vec<String> {
    let floor = &p.security_floor;
    blanket(p, optional)
        .into_iter()
        .filter(|l| floor.contains(l))
        .collect()
}

/// Whether `own`, the files `p` was assigned, change its production code: by its globs, or, a
/// profile taking the rest with none, any of them that is neither test nor data — what it was
/// assigned already leaves out prose, project configuration, vendored or generated output and other
/// profiles' files.
fn production(p: &Profile, own: &[String]) -> bool {
    if p.diff_globs.is_empty() {
        own.iter()
            .any(|f| !is_test_path(f) && !crate::coverage::is_data(f))
    } else {
        changes_production_code(own, &p.diff_globs)
    }
}

fn scout_str<'a>(scout: Option<&'a Value>, k: &str) -> Option<&'a str> {
    scout.and_then(|s| s.get(k)).and_then(Value::as_str)
}

fn scout_strings(scout: Option<&Value>, k: &str) -> Vec<String> {
    scout
        .and_then(|s| s.get(k))
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// The scout's rule-file paths as the engine keeps them, as `repoRulePaths`.
pub(crate) fn repo_rule_paths(raw: &[String]) -> Vec<String> {
    let safe = |s: &str| {
        (1..=100).contains(&s.len())
            && !s.starts_with('/')
            && !s.split('/').any(|seg| seg == "..")
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-' | b'/'))
    };
    let mut out: Vec<String> = Vec::new();
    let mut chars = 0;
    for p in raw {
        let s = p.js_trim();
        let s = s.strip_prefix("./").unwrap_or(s);
        if !safe(s) || out.iter().any(|o| o == s) || chars + s.len() > REPO_RULES_MAX_CHARS {
            continue;
        }
        out.push(s.to_owned());
        chars += s.len();
        if out.len() == REPO_RULES_MAX {
            break;
        }
    }
    out
}

/// Whether the scout, having read the diff, chose `reconciler`: the controller-code signal.
fn chose_reconciler(scout: Option<&Value>) -> bool {
    chose(scout, "reconciler")
}

/// Whether the scout, having read the diff, chose the lens `id`.
fn chose(scout: Option<&Value>, id: &str) -> bool {
    scout_strings(scout, "lenses").iter().any(|l| l == id)
}

/// The plan for `input`.
#[must_use]
pub fn plan(input: PlanInput<'_>) -> Plan {
    let PlanInput {
        profile: p,
        scout,
        changed_files: files,
        ..
    } = input;
    let counted = crate::size::told(&p.id, input.changed_lines).map(crate::size::bucket);
    let size = counted
        .or_else(|| {
            scout_str(scout, "sizeBucket").filter(|s| matches!(*s, "small" | "medium" | "large"))
        })
        .unwrap_or("medium");
    let (max_rounds, verify_votes) = rigor(size);
    let picked = scout_strings(scout, "lenses");
    let mut lenses: Vec<String> = Vec::new();
    for l in picked
        .iter()
        .filter(|l| p.lens(l).is_some() && p.offers(l) && admitted(p, l, input.optional))
    {
        push_missing(&mut lenses, l);
    }
    if lenses.is_empty() {
        lenses = security_floor(p, input.optional);
    }
    let mut plan = Plan {
        size_bucket: size.to_owned(),
        lenses,
        max_rounds,
        verify_votes,
        is_library: p.uses_library
            && input.project.library.unwrap_or_else(|| {
                scout
                    .and_then(|s| s.get("isLibrary"))
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
            }),
        security_sensitive: scout
            .and_then(|s| s.get("securitySensitive"))
            .and_then(Value::as_bool)
            .unwrap_or(true)
            || input.read_paths.iter().any(|f| input.project.security(f)),
        intent: scout_str(scout, "intent").unwrap_or("").to_owned(),
        spec: input.spec.to_owned(),
        churn: scout_strings(scout, "churn"),
        repo_rules: repo_rule_paths(
            input
                .project
                .rules
                .as_deref()
                .unwrap_or(&scout_strings(scout, "repoRules")),
        ),
        surface_dropped: Vec::new(),
        light_skipped: Vec::new(),
        metrics_dropped: Vec::new(),
        signal_skipped: Vec::new(),
        profile_off: Vec::new(),
        allowed: None,
        data_skipped: Vec::new(),
        data_files: Vec::new(),
    };
    let controllers = chose_reconciler(scout) || input.project.controllers;
    let contract = files
        .iter()
        .any(|f| is_contract_path(f) || input.project.contract(f));
    required(
        p,
        (controllers, input.embedded_sql, input.design),
        input.profile_files,
        &mut plan,
    );
    if input.strict && p.offers("maintainability") {
        push_missing(&mut plan.lenses, "maintainability");
    }
    floors(p, contract, input.optional, &mut plan);
    // A request adds the lens, not merely permits it, as `optionalRequested` does in the engine.
    for l in crate::optional::bought(p, input.optional) {
        push_missing(&mut plan.lenses, &l);
    }
    surface_gate(p, scout, contract, &mut plan);
    if !input.metrics {
        let metrics = p.flagged(|l| l.metrics);
        let (dropped, kept) = plan.lenses.drain(..).partition(|l| metrics.contains(l));
        plan.lenses = kept;
        plan.metrics_dropped = dropped;
    }
    if input.light {
        light(
            (p, input.optional, input.metrics),
            (scout, controllers),
            (contract, input.profile_files),
            &mut plan,
        );
    }
    gate::signals(p, (input.signals, input.strict), &mut plan);
    gate::data(p, (input.profile_files, input.read_paths), &mut plan);
    plan
}

/// The lenses the plan carries whatever the scout picked: the always set, `tests` on a change to
/// production code, `reconciler` and `failure-windows` on controller code (the scout's pick or the
/// reviewer's profile's `controllers`), `sql-queries` on embedded SQL, `design`
/// on new structure — the signal buys it though it is optional.
fn required(
    p: &Profile,
    (controllers, embedded_sql, design): (bool, bool, bool),
    own: &[String],
    plan: &mut Plan,
) {
    let mut offer = |l: &str| {
        if p.offers(l) {
            push_missing(&mut plan.lenses, l);
        }
    };
    for l in &p.always_lenses {
        offer(l);
    }
    if production(p, own) {
        offer("tests");
    }
    if controllers {
        offer("reconciler");
        offer("failure-windows");
    }
    if embedded_sql {
        offer("sql-queries");
    }
    if design {
        offer(crate::design::LENS);
    }
}

/// The security floor on a security-sensitive or large plan, negative-space where new surface
/// appears (on a profile that has the lens), and compat on large diffs and contract paths.
fn floors(p: &Profile, contract: bool, optional: &[String], plan: &mut Plan) {
    let large = plan.size_bucket == "large";
    if plan.security_sensitive || large {
        for l in security_floor(p, optional) {
            push_missing(&mut plan.lenses, &l);
        }
    }
    if plan.security_sensitive {
        plan.verify_votes = plan.verify_votes.max(3);
        plan.max_rounds = plan.max_rounds.max(2);
    }
    if (plan.security_sensitive || large) && p.lens("negative-space").is_some() {
        push_missing(&mut plan.lenses, "negative-space");
    }
    if (large || contract) && p.offers("compat") {
        push_missing(&mut plan.lenses, "compat");
    }
}

/// Drops each surface-gated lens whose surface the scout said, in so many words, is absent.
fn surface_gate(p: &Profile, scout: Option<&Value>, forced: bool, plan: &mut Plan) {
    let surfaces = scout.and_then(|s| s.get("surfaces"));
    let absent = |need: &str| {
        let on = forced && matches!(need, "crossBoundarySymbol" | "wireForm");
        !on && surfaces.and_then(|s| s.get(need)) == Some(&Value::Bool(false))
    };
    let (kept, dropped): (Vec<String>, Vec<String>) = plan.lenses.drain(..).partition(|l| {
        p.lens(l)
            .and_then(|x| x.surface.as_deref())
            .is_none_or(|need| !absent(need))
    });
    plan.lenses = kept;
    plan.surface_dropped = dropped;
}

/// The light pass: the diff-scoped lenses and those the diff calls for, one round.
fn light(
    (p, optional, metrics): (&Profile, &[String], bool),
    (scout, controllers): (Option<&Value>, bool),
    (contract, own): (bool, &[String]),
    plan: &mut Plan,
) {
    let in_roster = |ls: &[&str]| -> Vec<String> {
        ls.iter()
            .filter(|l| p.offers(l))
            .map(|l| (*l).to_owned())
            .collect()
    };
    let mut forced = Vec::new();
    if production(p, own) {
        forced.extend(in_roster(&["tests", "intent"]));
    }
    if controllers {
        forced.extend(in_roster(&["reconciler", "failure-windows"]));
    } else if chose(scout, "failure-windows") {
        // A failure window the scout saw outside a controller: a write pair, a retry, a resume.
        forced.extend(in_roster(&["failure-windows"]));
    }
    if contract {
        forced.extend(in_roster(&["compat"]));
    }
    let whole = p.flagged(|l| l.whole_diff);
    let scoped = |l: &String| !whole.contains(l) || forced.contains(l);
    // The roster leaves out what the plan dropped for want of a code-metrics index.
    let unindexed = if metrics {
        Vec::new()
    } else {
        p.flagged(|l| l.metrics)
    };
    let mut kept: Vec<String> = plan.lenses.iter().filter(|l| scoped(l)).cloned().collect();
    // Nothing chosen for the change itself beyond the lenses every plan carries: the scoped
    // roster, joined to them.
    if kept.iter().all(|l| p.always_lenses.contains(l)) {
        for l in blanket(p, optional)
            .into_iter()
            .filter(|l| scoped(l) && !unindexed.contains(l))
        {
            push_missing(&mut kept, &l);
        }
    }
    let mut out = Vec::new();
    for l in kept.iter().chain(&forced) {
        push_missing(&mut out, l);
    }
    plan.light_skipped = plan.lenses.iter().filter(|l| !scoped(l)).cloned().collect();
    plan.lenses = out;
    plan.max_rounds = 1;
}

#[cfg(test)]
mod always_tests;
mod gate;
#[cfg(test)]
mod gate_tests;
#[cfg(test)]
mod parity;
#[cfg(test)]
mod tests;
