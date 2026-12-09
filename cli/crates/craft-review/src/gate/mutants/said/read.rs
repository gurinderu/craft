//! The outcomes of every cargo-mutants run of the worker's plan, read together (realm
//! @nick/craft, node #902): a run told to skip its baseline is no failed baseline, and a package
//! whose unit tests ran no test at all is named, so its survivors are not read as more than that.

use std::collections::BTreeSet;
use std::path::Path;

use super::super::narrow::Tests;
use super::super::outcomes::{self, Survivor};
use super::super::plan::Plan;

/// The outcomes of every run of a plan, together.
#[derive(Debug, Default)]
pub(crate) struct Read {
    pub(crate) tested: u32,
    pub(crate) caught: u32,
    pub(crate) timeout: u32,
    pub(crate) unviable: u32,
    pub(crate) missed: Vec<Survivor>,
    /// Whether every run that started wrote its end.
    pub(crate) complete: bool,
    /// The files, relative to the workspace, of the mutants run to an outcome.
    pub(crate) files: BTreeSet<String>,
    /// Each package whose unmutated tree failed, with what its log says and the log's path.
    pub(crate) failed: Vec<(String, String, String)>,
    /// The packages whose unit tests ran no test at all.
    pub(crate) empty: Vec<String>,
}

/// The outcomes the runs of `plan` under `dir` wrote; none when none did. `Err` names a file that
/// does not read.
pub(crate) fn read(plan: &Plan, dir: &Path) -> Result<Option<Read>, String> {
    let mut r = Read {
        complete: true,
        ..Read::default()
    };
    let mut any = false;
    for run in &plan.runs {
        let out = super::super::passes::run_dir(dir, &run.dir).join("mutants.out");
        let Ok(text) = std::fs::read_to_string(out.join("outcomes.json")) else {
            r.complete = false;
            continue;
        };
        any = true;
        let o = outcomes::parse(&text).map_err(|e| format!("run {}: {e}", run.dir))?;
        let log = out.join("log").join("baseline.log");
        if o.baseline_seen && !o.baseline_ok && !r.failed.iter().any(|f| f.0 == run.package) {
            let cause = super::super::baseline::cause(&log);
            r.failed
                .push((run.package.clone(), cause, log.display().to_string()));
        }
        if o.baseline_ok
            && super::super::baseline::tests_run(&log) == Some(0)
            && unit(plan, &run.package)
        {
            r.empty.push(run.package.clone());
        }
        (r.tested, r.caught) = (r.tested + o.tested, r.caught + o.caught);
        (r.timeout, r.unviable) = (r.timeout + o.timeout, r.unviable + o.unviable);
        r.missed.extend(o.missed);
        r.files.extend(o.files);
        r.complete &= o.complete;
    }
    Ok(any.then_some(r))
}

fn unit(plan: &Plan, package: &str) -> bool {
    plan.packages
        .iter()
        .any(|p| p.name == package && matches!(p.tests, Tests::Unit { .. }))
}

#[cfg(test)]
mod tests;
