//! The command over the matcher: every PR matched and printed, over the runs of the projects that are checkouts of
//! `--repo` (by their git remotes), or of the one `--project` names.

use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::PathBuf;

use super::options::{Opts, USAGE, options};
use super::parse::Options;
use super::patterns::Patterns;
use super::pr::{Input, PrMatch, match_pr, tally, unmatched_decisions};
use super::text::shown;
use super::{Deps, fetch, render, runs};

mod reviewer;

use reviewer::{Chosen, choose};

const TOP: usize = 4;

/// One line for a person to read: what GitHub, the run store or the decisions file put in it is shown with its
/// control characters escaped, so it cannot move the cursor, rewrite the screen or fake another line.
fn say(w: &mut dyn Write, line: &str) -> Result<(), String> {
    writeln!(w, "{}", shown(line)).map_err(|e| e.to_string())
}

/// Every PR matched, its lines written to `out` as they are made.
fn match_all(
    opt: &Opts,
    deps: &Deps<'_>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<(), String> {
    let p = Patterns::new().map_err(|e| e.to_string())?;
    let runs_dir = opt
        .runs_dir
        .as_ref()
        .map(PathBuf::from)
        .or_else(|| (deps.home)().map(|home| home.join(".craft/runs")))
        .ok_or("cannot determine home directory; pass --runs-dir <dir>")?;
    let (records, skipped) = fetch::records(&runs_dir)?;
    if !skipped.records.is_empty() {
        let n = skipped.records.len();
        say(
            err,
            &format!("{n} unreadable record(s) in {} skipped", runs_dir.display()),
        )?;
    }
    let projects = if let Some(project) = opt.project.as_deref().filter(|p| !p.is_empty()) {
        vec![(deps.repo_key)(project)]
    } else {
        let (found, skipped) = runs::projects_of(&records, &opt.repo, deps.remotes_of);
        for s in skipped {
            say(err, &format!("skipped project {s}"))?;
        }
        found
    };
    if projects.is_empty() {
        return Err(format!(
            "no project in {} is a checkout of {} (by its git remotes): name the checkout with --project",
            runs_dir.display(),
            opt.repo
        ));
    }
    say(out, &format!("projects: {}", projects.join(", ")))?;
    let decisions = opt
        .decisions
        .as_deref()
        .filter(|d| !d.is_empty())
        .map(fetch::decisions)
        .transpose()?;
    let mut prs: BTreeMap<u64, PrMatch> = BTreeMap::new();
    for &n in &opt.prs {
        let cache = opt.cache_dir.as_deref().filter(|c| !c.is_empty());
        let mut notes = Vec::new();
        let fetched = fetch::pr(deps, &opt.repo, n, cache, &mut notes);
        for note in notes {
            say(err, &note)?;
        }
        let (comments, pr) = fetched?;
        let Chosen {
            reviewers,
            marked,
            how,
        } = choose(&p, opt.reviewers.as_ref(), &pr, &comments)
            .map_err(|why| format!("PR {n}: no reviewer chosen — {why}"))?;
        // fluence-review's own vocabulary only under its format; its Pre-existing findings (not this PR's defects)
        // set aside unless --exclude-regex names what to drop.
        let options = Options {
            reviewers: &reviewers,
            marked: &marked,
            id_re: opt.id_re.as_ref(),
            ex_re: opt.ex_re.as_ref(),
            sev_re: opt.sev_re.as_ref().unwrap_or(&p.default_severity),
            marked_sev_re: opt.sev_re.as_ref().unwrap_or(&p.fluence_severity),
            aside_pre_existing: !marked.is_empty() && opt.ex_re.is_none(),
        };
        let input = Input {
            repo: &opt.repo,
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
            say(out, &line)?;
        }
        prs.insert(n, matched);
    }
    let unmatched = decisions
        .as_ref()
        .map(|d| unmatched_decisions(d, &prs))
        .unwrap_or_default();
    if decisions.is_some() {
        say(out, "")?;
        say(out, "COUNTS (pr|severity|bucket):")?;
        for (k, v) in tally(&prs) {
            say(out, &format!("{k} {v}"))?;
        }
    }
    for k in &unmatched {
        say(out, &format!("WARNING: decision {k} matches no finding"))?;
    }
    if let Some(json) = opt.json.as_deref().filter(|j| !j.is_empty()) {
        let text = render::result(&projects, &prs, &unmatched).indented(" ");
        fetch::publish(std::path::Path::new(json), &text)?;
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
            writeln!(err, "{why}")?;
            writeln!(err, "{USAGE}")?;
            return Ok(2);
        }
    };
    match match_all(&opt, deps, out, err) {
        Ok(()) => Ok(0),
        Err(why) => writeln!(err, "{}", shown(&why)).map(|()| 1),
    }
}

#[cfg(test)]
mod tests;
