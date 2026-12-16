//! Whose a run directory's task ledger is, decided over every record read before any version or
//! filter (realm @nick/craft, node #966). First, which record the retro counts for each run, as the
//! store's walk counts it with no filter: a stopped part folds into its run's finished record, or
//! stands for a run whose every part stopped as its newest ([`Parts::standing`]), folded by no fold
//! key; any other record with a fold key stands only as the copy [`Refiled`] counts; every other
//! record stands. Then, of the counted records naming the directory: when one is priced by its own
//! cost — or its parts' summed — the directory has no owner, since that cost covers part of what
//! its ledger holds; else its owner is the newest of them, the first read on a tie, as the fold
//! decides. A view prices a directory's ledger only through that owner, so a filter shows or hides
//! the record it prices, never hands the ledger to another.

use super::{Parts, part_key, stopped};
use crate::cost::problem;
use crate::js::{Js, JsString, Obj};
use crate::refiled::Refiled;

/// A record naming a run directory, as [`Parts::note`] saw it.
#[derive(Debug)]
pub(super) struct Naming {
    id: String,
    /// Its place among the records read: the tie-break the fold uses.
    read: usize,
    ts: JsString,
    /// Its run's key when it was filed in parts ([`part_key`]).
    key: Option<String>,
    stopped: bool,
    /// The key a re-filed copy folds by ([`crate::retro::run_key`]).
    refiled: Option<String>,
    cost: Option<Js>,
}

/// What [`Parts`] keeps to decide each directory's owner.
#[derive(Debug, Default)]
pub(super) struct Dirs {
    named: std::collections::BTreeMap<String, Vec<Naming>>,
    /// The copy each re-filed run is counted by, over every record no stopped part holds.
    refiled: Refiled<String>,
    read: usize,
}

impl Parts {
    /// Notes `r`, read as `id`: its fold key, and the run directory it names.
    pub(super) fn note_dir(&mut self, id: &str, r: &Obj) {
        let dirs = &mut self.dirs;
        dirs.read += 1;
        let key = part_key(r);
        let stopped = stopped(r);
        let refiled = crate::retro::run_key(r);
        // A stopped part filed in parts is held for its run, never folded by a fold key: only any
        // other copy is offered, as the store's walk offers it.
        if let Some(k) = refiled.clone().filter(|_| !(stopped && key.is_some())) {
            dirs.refiled.offer(k, r.text_units("ts"), id.to_owned());
        }
        let run = crate::parts::cli_run(r).to_utf8_lossy();
        if run.is_empty() || !crate::retro::is_run(r) {
            return;
        }
        let read = dirs.read;
        dirs.named.entry(run).or_default().push(Naming {
            id: id.to_owned(),
            read,
            ts: r.text_units("ts"),
            key,
            stopped,
            refiled,
            cost: r.get("cost").cloned(),
        });
    }

    /// Whether the retro, reading every record, counts `n` for its run.
    fn counted(&self, n: &Naming) -> bool {
        match (&n.key, &n.refiled) {
            (Some(key), _) if n.stopped => {
                !self.finished.contains(key) && self.held.get(key).is_some_and(|h| h.name == n.id)
            }
            (_, Some(refiled)) => self
                .dirs
                .refiled
                .kept(refiled)
                .is_some_and(|(_, id)| *id == n.id),
            _ => true,
        }
    }

    /// The id of the record whose ledger the run directory `run` is, over every record read:
    /// `None` when no counted record names it, or one priced by its own cost does.
    #[must_use]
    pub fn owner(&self, run: &str) -> Option<&str> {
        let mut owner: Option<&Naming> = None;
        for n in self.dirs.named.get(run)?.iter().filter(|n| self.counted(n)) {
            let cost = self.cost_for(n.key.as_deref(), &n.id, n.cost.clone());
            // One priced by its own cost — a cost with no problem — leaves the directory unowned.
            problem::problem(cost.as_ref())?;
            if owner.is_none_or(|o| {
                (&n.ts, std::cmp::Reverse(n.read)) > (&o.ts, std::cmp::Reverse(o.read))
            }) {
                owner = Some(n);
            }
        }
        owner.map(|n| n.id.as_str())
    }
}
