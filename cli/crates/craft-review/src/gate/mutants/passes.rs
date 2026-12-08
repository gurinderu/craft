//! The worker's runs over the copy (realm @nick/craft, node #902): the change's mutants listed, the
//! workspace's targets read, then per package one cargo-mutants run of its first ones — one mutant
//! of each of its files, after a baseline that runs the same tests its mutants do — and, once every
//! package has had its first, one more run per package of as many of the rest, in turn across its
//! files, as its share of the time left holds at what its first ones cost. That run skips the
//! baseline the first established, with cargo-mutants' own timeout rule applied to it by hand.
//! Each package's mutants run only its own unit tests where they can be told apart ([`narrow`]).

use std::path::{Path, PathBuf};
use std::time::Duration;

use super::listed::{self, Listed};
use super::narrow::{self, Tests};
use super::plan::{self, Plan};
use super::spawn::{self, Clock, Ended};
use super::worker::{Came, Request};
use super::{command, outcomes, sample};
use asked::{came_of, list, metadata};

/// Where the runs go: the mutants' directory, the request, the copy, the budget.
pub(super) struct At<'a> {
    pub dir: &'a Path,
    pub req: &'a Request,
    pub tree: &'a Path,
    pub clock: &'a Clock<'a>,
}

/// A package's mutants in the order they are taken, and how many of them are its first ones.
struct Order<'a> {
    name: String,
    tests: Tests,
    taken: Vec<&'a Listed>,
    first: usize,
}

/// Runs the change's mutants in the copy.
pub(super) fn mutate(at: &At<'_>) -> Came {
    let listed = match list(at) {
        Ok(l) if l.is_empty() => return Came::NoMutants,
        Ok(l) => l,
        Err(came) => return came,
    };
    let names = listed::packages(&listed);
    let read = match metadata(at) {
        Ok(read) => read,
        Err(came) => return came,
    };
    let mut tests = narrow::of(read.as_deref().map_err(String::as_str), &names);
    let mut plan = Plan {
        found: count(listed.len()),
        ..Plan::default()
    };
    let mut orders = Vec::new();
    for name in names {
        let of: Vec<&Listed> = listed.iter().filter(|m| m.package == name).collect();
        let tests = tests.remove(&name).unwrap_or(Tests::Whole {
            why: "its targets were not read".into(),
        });
        plan.packages.push(plan::Package {
            name: name.clone(),
            tests: tests.clone(),
            files: files_of(&of),
            found: count(of.len()),
            each_ms: None,
        });
        orders.push(Order {
            name,
            tests,
            taken: sample::in_turn(&of),
            first: sample::files(&of),
        });
    }
    match ran(at, &mut plan, &orders) {
        Ok(codes) => Came::Exited {
            code: codes.into_iter().max().flatten(),
        },
        Err(came) => came,
    }
}

/// Every package's first ones, then the rest of each as its share of the time left holds; their
/// exits, or what ended the worker.
fn ran(at: &At<'_>, plan: &mut Plan, orders: &[Order<'_>]) -> Result<Vec<Option<i32>>, Came> {
    let mut codes = Vec::new();
    let mut firsts = Vec::new();
    for o in orders {
        let (code, first) = one(at, plan, o, (o.taken.iter().take(o.first), &[]))?;
        codes.push(code);
        firsts.push(first);
    }
    let wanted: Vec<(&Order<'_>, outcomes::Outcomes)> = orders
        .iter()
        .zip(firsts)
        .filter(|(o, first)| o.taken.len() > o.first && first.baseline_ok)
        .collect();
    let mut left = wanted.len();
    for (o, first) in &wanted {
        let share = at.clock.left() / u32::try_from(left).unwrap_or(u32::MAX);
        left -= 1;
        let Some(each) = sample::estimate(&first.mutant_ms) else {
            continue;
        };
        if let Some(p) = plan.packages.iter_mut().find(|p| p.name == o.name) {
            p.each_ms = Some(u64::try_from(each.as_millis()).unwrap_or(u64::MAX));
        }
        let k = sample::fit(share, each);
        if k == 0 {
            continue;
        }
        let timeout = sample::timeout(Duration::from_millis(first.baseline_test_ms));
        let skip = ["--baseline", "skip", "--timeout", &timeout.to_string()].map(String::from);
        let rest = o.taken.iter().skip(o.first).take(k);
        codes.push(one(at, plan, o, (rest, &skip))?.0);
    }
    write(plan, at.dir).map_err(|message| Came::Broken { message })?;
    Ok(codes)
}

/// The outcomes a run in `dir` wrote, as far as they read.
fn outcomes_in(dir: &Path) -> outcomes::Outcomes {
    std::fs::read_to_string(dir.join("mutants.out").join("outcomes.json"))
        .ok()
        .and_then(|t| outcomes::parse(&t).ok())
        .unwrap_or_default()
}

/// One cargo-mutants run over `o`'s `chosen` mutants, `then` after the rest of its arguments; its
/// exit and its outcomes, or what ended the worker. A run that exited without writing its end may
/// have left its mutant in the copy, which it mutates in place: no further run is made on it.
fn one<'a>(
    at: &At<'_>,
    plan: &mut Plan,
    o: &Order<'_>,
    (chosen, then): (impl Iterator<Item = &'a &'a Listed>, &[String]),
) -> Result<(Option<i32>, outcomes::Outcomes), Came> {
    let mut args = vec!["-p".to_owned(), o.name.clone()];
    if let Tests::Unit { args: unit } = &o.tests {
        args.extend(unit.iter().map(|a| format!("--cargo-arg={a}")));
    }
    let mut n = 0;
    for m in chosen {
        args.extend(["-F".to_owned(), format!("^{}$", regex::escape(&m.name))]);
        n += 1;
    }
    args.extend(then.iter().cloned());
    let name = (plan.runs.len() + 1).to_string();
    plan.runs.push(plan::Run {
        package: o.name.clone(),
        dir: name.clone(),
        chosen: n,
    });
    let broken = |message| Came::Broken { message };
    write(plan, at.dir).map_err(broken)?;
    let dir = run_dir(at.dir, &name);
    std::fs::create_dir_all(&dir).map_err(|e| broken(format!("{}: {e}", dir.display())))?;
    let (program, cmd) = command::mutants(at.req, (at.dir, at.tree, &dir), &args);
    let logs = (dir.join("cargo-mutants.out"), dir.join("cargo-mutants.err"));
    let code = match spawn::run(cmd, &program, (&logs.0, &logs.1), at.clock) {
        Ended::Exited(code) => match super::worker::exited(code, &dir) {
            Came::Exited { code } => code,
            Came::NoMutants => {
                return Err(broken(
                    "cargo-mutants matched none of the mutants it had listed".into(),
                ));
            }
            came
            @ (Came::Missing | Came::TimedOut { .. } | Came::Stopped | Came::Broken { .. }) => {
                return Err(came);
            }
        },
        ended @ (Ended::Missing | Ended::TimedOut(_) | Ended::Stopped | Ended::Broken(_)) => {
            return Err(came_of(ended));
        }
    };
    let ran = outcomes_in(&dir);
    if !ran.complete {
        return Err(broken(format!(
            "cargo-mutants exited ({code:?}) before its run was through, so the copy may still hold one of its mutants: no further run was made on it"
        )));
    }
    Ok((code, ran))
}

fn write(plan: &Plan, dir: &Path) -> Result<(), String> {
    plan.write(dir)
        .map_err(|e| format!("the mutants' plan could not be written: {e}"))
}

/// The directory of the run named `name` under the mutants' directory `dir`.
pub(super) fn run_dir(dir: &Path, name: &str) -> PathBuf {
    dir.join(plan::RUNS).join(name)
}

fn files_of(of: &[&Listed]) -> Vec<String> {
    let mut files: Vec<String> = Vec::new();
    for m in of {
        if !files.contains(&m.file) {
            files.push(m.file.clone());
        }
    }
    files
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

mod asked;
