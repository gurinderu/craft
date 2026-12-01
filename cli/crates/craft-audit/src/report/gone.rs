//! What a run started under another craft planned that this one cannot run (realm @nick/craft,
//! #714): its lenses of a profile or lens this craft no longer ships that no task answered, and
//! the findings no verifier of this craft can judge; and a profile it does not ship whose lenses
//! it cannot list. Like a dimension this craft does not ship, each is named with its reason and
//! holds an Approve at Warning, and no resume promises it.

use craft_review::profile::Profile;

use crate::kind::AuditKind;
use crate::plan::{self, Job};
use crate::state::AuditState;

mod unlisted;

pub use unlisted::{Unlisted, unlisted};

/// The lenses of one profile this craft cannot run for one reason, and the files of the batches
/// they were to read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GoneLenses {
    pub profile: String,
    pub why: String,
    /// Their names, in task order; none for batches of a profile this craft does not ship that
    /// no lens was handed.
    pub lenses: Vec<String>,
    pub files: Vec<String>,
}

/// What of a pass this craft cannot run.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Gone {
    /// Where in the settled findings stand those no verifier of this craft can judge.
    pub unverifiable: Vec<usize>,
    /// Profiles' lenses this craft no longer ships, which no task answered.
    pub lenses: Vec<GoneLenses>,
    /// Profiles this craft does not ship whose lenses it cannot list, some of them handed out.
    pub unlisted: Vec<Unlisted>,
}

impl Gone {
    /// Whether something did not run, or may not have, that this craft cannot run: it holds an
    /// Approve at Warning.
    #[must_use]
    pub fn holds(&self) -> bool {
        !self.unverifiable.is_empty() || !self.lenses.is_empty() || !self.unlisted.is_empty()
    }
}

/// Notes `lens`, if any, and `files` under `profile` and `why` in `out`.
fn note(
    out: &mut Vec<GoneLenses>,
    (profile, why): (&str, String),
    lens: Option<&str>,
    files: Vec<String>,
) {
    let mine = |g: &GoneLenses| g.profile == profile && g.why == why;
    if !out.iter().any(mine) {
        out.push(GoneLenses {
            profile: profile.to_owned(),
            why: why.clone(),
            ..GoneLenses::default()
        });
    }
    let Some(e) = out.iter_mut().find(|g| mine(g)) else {
        return;
    };
    add(&mut e.lenses, lens.map(str::to_owned));
    add(&mut e.files, files);
}

fn add<T: PartialEq>(list: &mut Vec<T>, items: impl IntoIterator<Item = T>) {
    for i in items {
        if !list.contains(&i) {
            list.push(i);
        }
    }
}

/// The lens jobs `s` handed out that no task answered and this craft cannot run, then the
/// batches of a profile it does not ship that no lens was handed, by profile and reason.
#[must_use]
pub fn lenses(s: &AuditState, profiles: &[Profile]) -> Vec<GoneLenses> {
    let mut out = Vec::new();
    for t in &s.tasks {
        let AuditKind::Lens {
            profile,
            lens,
            batch,
        } = &t.kind
        else {
            continue;
        };
        let job = Job {
            profile: profile.clone(),
            lens: lens.clone(),
            batch: *batch,
        };
        let Err(why) = plan::resolve(profiles, &s.scout, &job) else {
            continue;
        };
        if plan::answered(&s.tasks, &job) {
            continue;
        }
        let files = plan::batch(&s.scout, &job).map(crate::batch::Batch::paths);
        note(
            &mut out,
            (profile, why),
            Some(lens),
            files.unwrap_or_default(),
        );
    }
    let gone = |p: &&crate::scout::Part| plan::profile(profiles, &p.profile).is_none();
    for part in s.scout.parts.iter().filter(gone) {
        for (at, b) in part.batches.iter().enumerate() {
            let handed = s.tasks.iter().any(|t| {
                matches!(&t.kind, AuditKind::Lens { profile, batch, .. }
                    if *profile == part.profile && *batch == at)
            });
            if !handed {
                let why = plan::no_profile(&part.profile);
                note(&mut out, (&part.profile, why), None, b.paths());
            }
        }
    }
    out
}

/// Whether a lens task of `s` answered: what a craft that ships its profile read, though this one
/// plans no job of it.
#[must_use]
pub fn lensed(s: &AuditState) -> bool {
    s.tasks.iter().any(|t| {
        matches!(t.kind, AuditKind::Lens { .. }) && t.state == craft_step::TaskState::Answered
    })
}

/// The report's lines of what this craft cannot run, each holding an Approve at Warning.
#[must_use]
pub fn lines(gone: &Gone) -> String {
    let mut out = String::new();
    if !gone.unverifiable.is_empty() {
        out.push_str(&format!(
            "- Unverifiable: {} finding(s) at Medium or above no verifier can judge, as this craft no longer ships their profile (each names it); not judged, and no resume will judge them. An Approve is held at Warning.\n",
            gone.unverifiable.len(),
        ));
    }
    for g in &gone.lenses {
        let lenses = if g.lenses.is_empty() {
            "every lens".to_owned()
        } else {
            g.lenses.join(", ")
        };
        out.push_str(&format!(
            "- Lenses of {} NOT RUN ({}, so no resume runs them): {lenses}; {} file(s) left unread by them. An Approve is held at Warning.\n",
            g.profile,
            g.why,
            g.files.len(),
        ));
    }
    out.push_str(&unlisted::lines(&gone.unlisted));
    out
}
