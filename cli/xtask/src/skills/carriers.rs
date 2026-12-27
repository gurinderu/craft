//! Which plugin carries the thing a reference names (realm @nick/craft, node #924): a workflow or an agent is
//! `craft-review`'s, a skill its delivery mark's. A name both a workflow or agent and a skill carry is held as the
//! former, so such a clash is refused under `craft-developer:` rather than passed.

use super::deliveries::{MARKS, Marks, plugins_of};
use super::launch::Known;
use super::refs::Ref;
use crate::plugins::{REVIEW, WHOLE};

pub struct Carriers<'a> {
    pub launch: &'a Known,
    pub skills: &'a [String],
    pub marks: &'a Marks,
}

impl Carriers<'_> {
    /// Why `r` names nothing craft ships under that prefix, `None` when it does. A skill with no mark is held to no
    /// plugin here: the marks' own check refuses it.
    pub fn problem(&self, r: &Ref) -> Option<String> {
        let launched =
            self.launch.workflows.contains(&r.slug) || self.launch.agents.contains(&r.slug);
        if !launched && !self.skills.contains(&r.slug) {
            return Some(format!("dangling {r}"));
        }
        if r.plugin == WHOLE {
            return (self.launch.plugin == REVIEW).then(|| {
                format!(
                    "{r} is written under the plugin's old name — this checkout ships `{REVIEW}`"
                )
            });
        }
        if launched {
            return (r.plugin != REVIEW).then(|| {
                format!("{r} names the wrong plugin — `{REVIEW}` carries every workflow and agent")
            });
        }
        let carriers = plugins_of(self.marks.get(&r.slug)?);
        (!carriers.contains(&r.plugin.as_str())).then(|| {
            format!(
                "{r} names the wrong plugin — {MARKS} gives the skill to `{}`",
                carriers.join("`, `")
            )
        })
    }
}
