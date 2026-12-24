//! Merging drops nothing a profile planned (realm @nick/craft, node #845): over a matrix of
//! profiles, plans, slicings and rounds, the checks of a round carry exactly the dispatches each
//! profile's part sends alone, each once, and each check reads every member's files and holds
//! every member's refinement of its lens.

use super::super::super::{Part, Rounds, key_of, round_tasks, tasks};
use super::{first_round, plan_of};
use crate::plan::Plan;
use crate::profile::Profile;
use crate::prompts::PromptContext;
use crate::state::{Task, TaskKind};
use crate::units::Slice;

/// How a part is sliced: not at all, by one directory every profile shares, by a directory of each
/// profile's own, or the first profile's part as a unit batch beside the others' directories.
#[derive(Clone, Copy, Debug)]
enum Slicing {
    None,
    Shared,
    Apart,
    Unit,
}

/// A profile's changed files under `dir`: a source file, and for the general profile, which takes
/// the rest, a data file too.
fn files_of(id: &str, dir: &str) -> Vec<String> {
    let src = match id {
        "rust" => "lib.rs",
        "nix" => "a.nix",
        "sql" => "a.sql",
        _ => "app.ts",
    };
    let mut out = vec![format!("{dir}/{src}")];
    if id == "general" {
        out.push("schemas/a.json".to_owned());
    }
    out
}

/// The lenses `p` plans under the `k`-th pick: all, every other one, or the rest.
fn picked(p: &Profile, k: usize) -> Vec<String> {
    let all = p.lenses.iter().chain(&p.floor_lenses).map(|l| l.id.clone());
    all.enumerate()
        .filter(|(i, _)| k == 0 || i % 2 == k - 1)
        .map(|(_, l)| l)
        .collect()
}

/// A dispatch as `profile lens [slice]`.
fn dispatched(profile: &str, lens: &str, slice: Option<&String>) -> String {
    match slice {
        Some(s) => format!("{profile} {lens} {s}"),
        None => format!("{profile} {lens}"),
    }
}

/// Every dispatch `tasks` carry, as [`dispatched`], sorted.
fn carried(tasks: &[Task]) -> Vec<String> {
    let mut out: Vec<String> = tasks
        .iter()
        .flat_map(|t| {
            let TaskKind::Lens { slice, .. } = &t.kind else {
                return Vec::new();
            };
            let (lens, members) = t.kind.lens_members().unwrap();
            members
                .into_iter()
                .map(|m| dispatched(m, lens, slice.as_ref()))
                .collect()
        })
        .collect();
    out.sort();
    out
}

struct Case {
    profiles: Vec<Profile>,
    plans: Vec<Plan>,
    files: Vec<Vec<String>>,
    slices: Vec<Vec<Slice>>,
}

impl Case {
    fn new(ids: &[&str], pick: usize, slicing: Slicing) -> Self {
        let profiles: Vec<Profile> = ids.iter().map(|id| Profile::load(id).unwrap()).collect();
        let plans = profiles
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let lenses = picked(p, (pick + i) % 3);
                plan_of(&lenses.iter().map(String::as_str).collect::<Vec<_>>())
            })
            .collect();
        let dir = |i: usize, id: &str| match slicing {
            Slicing::None | Slicing::Shared => "src".to_owned(),
            Slicing::Apart | Slicing::Unit => if i == 0 { "src" } else { id }.to_owned(),
        };
        let files: Vec<Vec<String>> = ids
            .iter()
            .enumerate()
            .map(|(i, id)| files_of(id, &dir(i, id)))
            .collect();
        let slices = ids
            .iter()
            .enumerate()
            .map(|(i, id)| {
                let d = dir(i, id);
                let own: Vec<String> = files[i]
                    .iter()
                    .filter(|f| f.starts_with(&format!("{d}/")))
                    .cloned()
                    .collect();
                let mut s = Slice::loose(d.clone(), own);
                match slicing {
                    Slicing::None => return Vec::new(),
                    Slicing::Unit if i == 0 => s.units = vec![d],
                    Slicing::Shared | Slicing::Apart | Slicing::Unit => {}
                }
                vec![s]
            })
            .collect();
        Self {
            profiles,
            plans,
            files,
            slices,
        }
    }

    fn parts(&self) -> Vec<Part<'_>> {
        (0..self.profiles.len())
            .map(|i| {
                (
                    (&self.profiles[i], &self.plans[i]),
                    self.files[i].as_slice(),
                    self.slices[i].as_slice(),
                )
            })
            .collect()
    }

    fn index(&self, id: &str) -> usize {
        self.profiles.iter().position(|p| p.id == id).unwrap()
    }
}

/// What the matrix met: checks over several profiles, and what a member's own task said.
#[derive(Default)]
struct Seen {
    merged: usize,
    held: usize,
}

/// Holds one round of `case`: its checks carry what each part sends alone, and say every file,
/// pathspec and refinement each member's own task says, counted in `seen`; returns the rerun list that sends every dispatch again.
fn holds(
    ctx: &PromptContext,
    case: &Case,
    rounds: &Rounds,
    at: &str,
    seen: &mut Seen,
) -> Vec<String> {
    let parts = case.parts();
    let alone: Vec<Task> = parts
        .iter()
        .flat_map(|(p, files, slices)| tasks(ctx, *p, files, slices, rounds).unwrap())
        .collect();
    let checks = round_tasks(ctx, &parts, rounds).unwrap();
    assert_eq!(
        carried(&checks),
        carried(&alone),
        "{at}: the checks carry each part's dispatches, each once"
    );
    for t in &checks {
        let TaskKind::Lens { slice, .. } = &t.kind else {
            continue;
        };
        let (lens, members) = t.kind.lens_members().unwrap();
        seen.merged += usize::from(members.len() > 1);
        for m in members {
            let i = case.index(m);
            let p = &case.profiles[i];
            let own = alone
                .iter()
                .find(|a| carried(std::slice::from_ref(a)) == [dispatched(m, lens, slice.as_ref())])
                .unwrap();
            let mut said: Vec<String> = match slice {
                Some(k) => case.slices[i]
                    .iter()
                    .find(|s| &s.key == k)
                    .map_or_else(|| p.reads(lens, &case.files[i]), |s| s.files.clone()),
                None => p.reads(lens, &case.files[i]),
            };
            said.push(ctx.pathspec(p, &p.reads(lens, &case.files[i])));
            for r in &p.lens(lens).unwrap().refinements {
                let brief = crate::content::text(&r.brief).unwrap();
                let line = brief.lines().find(|l| !l.trim().is_empty()).unwrap();
                said.push(line.trim().to_owned());
            }
            for r in said.iter().filter(|r| !r.is_empty()) {
                if own.prompt.contains(r.as_str()) {
                    seen.held += 1;
                    assert!(
                        t.prompt.contains(r.as_str()),
                        "{at}: {m} {lens} alone says {r}, its check does not"
                    );
                }
            }
        }
    }
    alone
        .iter()
        .filter_map(|t| {
            let TaskKind::Lens { lens, slice, .. } = &t.kind else {
                return None;
            };
            let (_, members) = t.kind.lens_members()?;
            let i = case.index(members[0]);
            let s = slice
                .as_ref()
                .and_then(|k| case.slices[i].iter().find(|s| &s.key == k).cloned())
                .or_else(|| slice.as_ref().map(|k| Slice::loose(k.clone(), Vec::new())));
            Some(key_of(members[0], lens, s.as_ref().map(|s| s.key.as_str())))
        })
        .collect()
}

#[test]
fn the_checks_of_a_round_carry_every_dispatch_each_profile_planned_and_read_its_files() {
    let ctx = PromptContext::fixture("/work/repo", "main");
    let sets: [&[&str]; 4] = [
        &["rust", "general"],
        &["nix", "general"],
        &["sql", "general"],
        &["rust", "nix", "sql", "general"],
    ];
    let slicings = [
        Slicing::None,
        Slicing::Shared,
        Slicing::Apart,
        Slicing::Unit,
    ];
    let mut seen = Seen::default();
    for ids in sets {
        for pick in 0..3 {
            for slicing in slicings {
                let case = Case::new(ids, pick, slicing);
                let at = format!("{ids:?} pick {pick} {slicing:?}");
                let rerun = holds(&ctx, &case, &first_round(), &format!("{at} r1"), &mut seen);
                let again = Rounds {
                    round: 2,
                    rerun: Some(rerun),
                    ..Rounds::default()
                };
                holds(&ctx, &case, &again, &format!("{at} r2"), &mut seen);
            }
        }
    }
    assert!(seen.merged > 0, "the matrix merges some checks");
    assert!(seen.held > 0, "the dispatches say what they read");
}
