//! Whose a run directory's task ledger is, decided over every record read before any version or
//! filter, as the parts fold is (realm @nick/craft, node #966): a filter only shows or hides the
//! record the ledger prices, never hands the ledger to another. A directory a record naming it is
//! priced by its own cost — or its parts' summed — is held: its ledger prices no record, since
//! that cost covers part of what it holds. Any other goes to the newest record naming it. A stopped
//! part that folds into its run's standing record is that record's, and an older copy of a
//! re-filed run its newest copy's ([`crate::retro::run_key`]): neither is a claimant of its own.

use super::{Parts, part_key, stopped};
use crate::cost::problem;
use crate::js::{Js, Obj};

/// A record naming a run directory, as [`Parts::note`] saw it.
#[derive(Debug)]
pub(super) struct Naming {
    id: String,
    ts: String,
    key: Option<String>,
    /// A stopped part: it folds into its run's standing record unless it is that record.
    stopped: bool,
    /// The key a re-filed record folds into its newest copy by ([`crate::retro::run_key`]).
    refiled: Option<String>,
    cost: Option<Js>,
}

/// What every record read says of one run directory's ledger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owner {
    /// A record naming it is priced by its own cost: its ledger prices none.
    pub held: bool,
    /// The time of the newest record naming it, which alone may take its ledger.
    pub newest: String,
}

impl Parts {
    /// Notes `r`, read as `id`, when it names a run directory.
    pub(super) fn note_dir(&mut self, id: &str, r: &Obj) {
        let refiled = crate::retro::run_key(r);
        // The copy a re-filed run is counted by: its newest, the first of them on a tie, as the
        // retro's fold keeps it.
        if let Some(key) = &refiled {
            let ts = r.text_units("ts").to_utf8_lossy();
            match self.refiled.get(key) {
                Some((seen, _)) if ts <= *seen => {}
                _ => {
                    self.refiled.insert(key.clone(), (ts, id.to_owned()));
                }
            }
        }
        let run = r.text_units("cliRun").to_utf8_lossy();
        if run.is_empty() || !crate::retro::is_run(r) {
            return;
        }
        self.dirs.entry(run).or_default().push(Naming {
            id: id.to_owned(),
            ts: r.text_units("ts").to_utf8_lossy(),
            key: part_key(r),
            stopped: stopped(r),
            refiled,
            cost: r.get("cost").cloned(),
        });
    }

    /// Who the ledger of the run directory `run` is, over every record read; `None` when no
    /// record read names it.
    #[must_use]
    pub fn owner(&self, run: &str) -> Option<Owner> {
        let mut owner: Option<Owner> = None;
        for n in self.dirs.get(run)? {
            // A stopped part folded into another is its standing record's: its cost is summed
            // there. Any other record — an older finished one of the same run among them — is
            // judged by its own.
            if n.stopped && n.key.as_deref().is_some_and(|k| !self.stands(k, &n.id)) {
                continue;
            }
            // An older copy of a re-filed run is priced by nothing: its newest copy stands for it.
            if n.refiled
                .as_ref()
                .and_then(|k| self.refiled.get(k))
                .is_some_and(|(_, kept)| *kept != n.id)
            {
                continue;
            }
            let cost = self.cost_for(n.key.as_deref(), &n.id, n.cost.clone());
            let held = problem::problem(cost.as_ref()).is_none();
            let o = owner.get_or_insert_with(|| Owner {
                held: false,
                newest: n.ts.clone(),
            });
            o.held |= held;
            if n.ts > o.newest {
                o.newest.clone_from(&n.ts);
            }
        }
        owner
    }
}
