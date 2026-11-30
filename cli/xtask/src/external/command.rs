//! The command over the matcher: every PR matched and printed, over the runs of the projects that are checkouts of
//! `--repo` (by their git remotes), or of the one `--project` names.

use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::PathBuf;

use regex::Regex;

use super::github::{Comment, PrView};
use super::options::{Opts, USAGE, options};
use super::parse::{Options, detect_reviewer, posts_marks};
use super::patterns::Patterns;
use super::pr::{Input, PrMatch, match_pr, tally, unmatched_decisions};
use super::{Deps, NAME, fetch, render, runs};

const TOP: usize = 4;

/// The reviewers `--reviewer` named (`how` `None`), else the ones fluence-review's marks show, else every commenter
/// but the PR author and bots.
fn choose(
    p: &Patterns,
    named: Option<&Vec<String>>,
    pr: &PrView,
    comments: &[Comment],
) -> (Vec<String>, bool, Option<&'static str>) {
    if let Some(named) = named {
        return (named.clone(), posts_marks(p, pr, comments, named), None);
    }
    let (reviewers, marked) = detect_reviewer(p, pr, comments);
    let how = if marked {
        "fluence-review marks"
    } else {
        "default: every commenter but the PR author and bots"
    };
    (reviewers, marked, Some(how))
}

/// Every PR matched, its lines written to `out` as they are made.
fn match_all(
    opt: &Opts,
    deps: &Deps<'_>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<(), String> {
    let p = Patterns::new().map_err(|e| e.to_string())?;
    let io = |e: io::Error| e.to_string();
    let runs_dir = opt
        .runs_dir
        .as_ref()
        .map(PathBuf::from)
        .or_else(|| (deps.home)().map(|home| home.join(".craft/runs")))
        .ok_or("cannot determine home directory; pass --runs-dir <dir>")?;
    let (records, skipped) = fetch::records(&runs_dir)?;
    if !skipped.records.is_empty() {
        writeln!(
            err,
            "{} unreadable record(s) in {} skipped",
            skipped.records.len(),
            runs_dir.display()
        )
        .map_err(io)?;
    }
    let projects = match opt.project.as_deref().filter(|p| !p.is_empty()) {
        Some(project) => vec![(deps.repo_key)(project)],
        None => runs::projects_of(&records, &opt.repo, deps.remotes_of),
    };
    if projects.is_empty() {
        return Err(format!(
            "no project in {} is a checkout of {} (by its git remotes): name the checkout with --project",
            runs_dir.display(),
            opt.repo
        ));
    }
    writeln!(out, "projects: {}", projects.join(", ")).map_err(io)?;
    let decisions = opt
        .decisions
        .as_deref()
        .filter(|d| !d.is_empty())
        .map(fetch::decisions)
        .transpose()?;
    let mut prs: BTreeMap<u64, PrMatch> = BTreeMap::new();
    for &n in &opt.prs {
        let cache = opt.cache_dir.as_deref().filter(|c| !c.is_empty());
        let (comments, pr) = fetch::pr(deps, &opt.repo, n, cache)?;
        let (reviewers, marked, how) = choose(&p, opt.reviewers.as_ref(), &pr, &comments);
        // fluence-review's own vocabulary only under its format; its Pre-existing findings (not this PR's defects)
        // set aside unless --exclude-regex names what to drop.
        let fallback: &Regex = if marked {
            &p.fluence_severity
        } else {
            &p.default_severity
        };
        let options = Options {
            reviewers: &reviewers,
            id_re: opt.id_re.as_ref(),
            ex_re: opt.ex_re.as_ref(),
            sev_re: opt.sev_re.as_ref().unwrap_or(fallback),
            marked,
            aside_pre_existing: marked && opt.ex_re.is_none(),
        };
        let input = Input {
            pr: &pr,
            comments: &comments,
            records: &records,
            projects: &projects,
            options: &options,
            decisions: decisions.as_ref(),
            n,
            top: TOP,
        };
        let matched = match_pr(&p, &input);
        let mut lines = Vec::new();
        render::pr_lines(n, &matched, how, &mut lines);
        for line in lines {
            writeln!(out, "{line}").map_err(io)?;
        }
        prs.insert(n, matched);
    }
    let unmatched = decisions
        .as_ref()
        .map(|d| unmatched_decisions(d, &prs))
        .unwrap_or_default();
    if decisions.is_some() {
        writeln!(out, "\nCOUNTS (pr|severity|bucket):").map_err(io)?;
        for (k, v) in tally(&prs) {
            writeln!(out, "{k} {v}").map_err(io)?;
        }
    }
    for k in &unmatched {
        writeln!(out, "WARNING: decision {k} matches no finding").map_err(io)?;
    }
    if let Some(json) = opt.json.as_deref().filter(|j| !j.is_empty()) {
        let text = render::result(&projects, &prs, &unmatched).indented(" ");
        std::fs::write(json, text).map_err(|e| format!("{json}: {e}"))?;
    }
    Ok(())
}

/// The command: 2 on a bad command line (with the usage line), 1 on a failure past it, 0 when every PR was matched.
pub fn run(
    argv: &[String],
    deps: &Deps<'_>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<u8> {
    let opt = match options(argv) {
        Ok(opt) => opt,
        Err(why) => {
            writeln!(err, "{NAME}: {why}")?;
            writeln!(err, "{USAGE}")?;
            return Ok(2);
        }
    };
    match match_all(&opt, deps, out, err) {
        Ok(()) => Ok(0),
        Err(why) => writeln!(err, "{NAME}: {why}").map(|()| 1),
    }
}

#[cfg(test)]
mod tests;
