//! A recall that may not have read the project's memory store (realm @nick/craft, node #203): its
//! backend query failed (`queryError`) or its agent gave no answer, it read only part of what the
//! backend held (`truncated`), or the launcher's own recall was such (`--recall-degraded`). Each is
//! a bounded one-line note and makes the run's memory degraded, never read as the project having
//! none, as `recall-degraded.mjs` (the JavaScript the binary replaced) words it.

use super::MemorySource;
use super::judge::clip;

/// The most UTF-16 units of a recall's note the run keeps, its `…` included.
pub(super) const RECALL_NOTE_MAX: usize = 300;

/// A recall's note as one line: control characters dropped, whitespace collapsed, cut to
/// [`RECALL_NOTE_MAX`]; `None` when blank.
pub(super) fn bounded(note: &str) -> Option<String> {
    let plain: String = note
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let whole = clip(&plain, RECALL_NOTE_MAX);
    let kept = if whole.ends_with('…') && whole.encode_utf16().count() > RECALL_NOTE_MAX {
        clip(&plain, RECALL_NOTE_MAX - 1)
    } else {
        whole
    };
    Some(kept).filter(|n| !n.is_empty())
}

/// How a recall agent's `why` opens when the pinned backend or store was unavailable to it, as
/// the recall prompt asks it to say (`content/prompts/memory-recall.md`; a test holds the two).
pub(super) const PINNED_UNAVAILABLE: &str = "pinned backend unavailable";

/// The leads an agent may put before it, naming the backend it ended with.
const NONE_LEADS: [&str; 2] = ["backend none", "none"];

/// `s` past a lead of `none` (or `backend none`) and the dash or colon after it, if it has one.
fn past_none(s: &str) -> &str {
    let Some(rest) = NONE_LEADS.iter().find_map(|l| s.strip_prefix(l)) else {
        return s;
    };
    let rest = rest.trim_start();
    rest.strip_prefix(['—', '–', '-', ':'])
        .map_or(rest, str::trim_start)
}

/// The agent's `why` as a note when it says the pinned backend was unavailable to it: trimmed,
/// in any case, also after a lead of `none —` or `backend none —`.
pub(super) fn pinned_unavailable(why: &str) -> Option<String> {
    let said = why.trim().to_lowercase();
    past_none(&said)
        .starts_with(PINNED_UNAVAILABLE)
        .then(|| bounded(why))
        .flatten()
}

/// The `why` of a recall whose backend query `q` may have failed; `found` when it still returned
/// records.
pub(super) fn failed_why(why: &str, q: &str, found: bool) -> String {
    let lead = if found {
        "recall partly failed"
    } else {
        "recall found nothing"
    };
    format!("{why}; {lead} — backend query may have failed: {q}")
}

impl MemorySource {
    /// Whether a recall that found nothing read none of the store it meant to: its query failed,
    /// its answer was truncated (nothing of what the backend held was read), its agent gave none,
    /// could not reach the pinned backend, or its launcher's recall was degraded. Its memory line then leads `not read`; a recall that
    /// returned records leads with what it recalled, its degraded notes saying what was missed.
    pub(super) fn not_read(&self) -> bool {
        self.query_error.is_some()
            || self.truncated.is_some()
            || self.recall_died.is_some()
            || self.recall_degraded.is_some()
            || self.pinned_unavailable.is_some()
    }

    /// The degraded notes of a recall that may not have read the store: whose backend query may
    /// have failed (all of it, or part, what it returned applied), whose agent gave no answer or
    /// could not reach the pinned backend, that read only part of what the backend held, or whose
    /// launcher's recall was so.
    #[must_use]
    pub fn degraded_notes(&self) -> Vec<String> {
        let recalled = self.source == "recalled";
        let failed = self.query_error.as_ref().map(|q| {
            if recalled {
                format!(
                    "memory: recall partly failed — backend query may have failed: {q}; {}, others may be missing",
                    self.returned()
                )
            } else {
                format!(
                    "memory: not read — recall found nothing, backend query may have failed: {q}; {}",
                    self.applied()
                )
            }
        });
        let died = self
            .recall_died
            .as_ref()
            .map(|d| format!("memory: not read — {d}; {}", self.applied()));
        let truncated = self.truncated.as_ref().map(|t| {
            format!("memory: recall read only part of the backend's answer ({t}): the records past it were not applied")
        });
        let unreachable = self.pinned_unavailable.as_ref().map(|p| {
            format!(
                "memory: not read — the recall agent could not reach the pinned backend ({p}); {}",
                self.given()
            )
        });
        let upstream = self.recall_degraded.as_ref().map(|d| {
            format!("memory: the launcher's recall may not have read the whole store ({d}): only the records it handed on were applied")
        });
        failed
            .into_iter()
            .chain(died)
            .chain(unreachable)
            .chain(truncated)
            .chain(upstream)
            .collect()
    }

    /// What a partly failed recall returned and applied.
    fn returned(&self) -> String {
        match (self.count, self.externals.unwrap_or(0)) {
            (0, e) if e > 0 => format!("the {e} external system(s) it returned were read"),
            (n, _) => format!("the {n} record(s) it returned were applied"),
        }
    }

    /// What the launcher gave in place of a recall that could not reach the store: its records
    /// (`prior-decisions`) counted, none named as none (`passed` is set only when it gave some).
    fn given(&self) -> String {
        match self.passed {
            Some(p) => format!(
                "only the {p} record(s) the launcher passed (prior decisions) were applied, less any the store's inactive records held back"
            ),
            None => "the launcher passed no records (prior decisions: 0), so none of the project's decisions or rules were applied".into(),
        }
    }

    /// What applied in place of a recall that read nothing.
    fn applied(&self) -> String {
        match self.passed {
            Some(p) if p > 0 => format!(
                "only the launcher's own records were applied ({p} accepted, less any the store's inactive records held back)"
            ),
            _ => "none of the project's decisions or rules were applied".into(),
        }
    }
}
