//! The command line, read as Node's `util.parseArgs` read it in strict mode: `--name value` or `--name=value`,
//! a lone `-` value allowed in either form, longer dash-prefixed values only inline, no positional argument,
//! `--pr` and `--reviewer` repeatable, any other option's last value kept.

use regex::Regex;

use super::patterns::operator;

#[cfg(test)]
mod tests;

pub const USAGE: &str = "usage: cargo xtask match-external-findings --repo <owner/name> --pr <n> [--pr <n>…] \
[--reviewer <login>[,<login>…]] [--id-regex <re>] [--exclude-regex <re>] [--sev-regex <re>] [--runs-dir <dir>] \
[--project <checkout>] [--cache-dir <dir>] [--decisions <file>] [--json <file>]";

const NAMES: [&str; 11] = [
    "repo",
    "pr",
    "reviewer",
    "id-regex",
    "exclude-regex",
    "sev-regex",
    "runs-dir",
    "project",
    "cache-dir",
    "decisions",
    "json",
];

#[derive(Debug)]
pub struct Opts {
    pub repo: String,
    pub prs: Vec<u64>,
    /// `None`: not named, so chosen per PR.
    pub reviewers: Option<Vec<String>>,
    pub id_re: Option<Regex>,
    pub ex_re: Option<Regex>,
    pub sev_re: Option<Regex>,
    pub runs_dir: Option<String>,
    pub project: Option<String>,
    pub cache_dir: Option<String>,
    pub decisions: Option<String>,
    pub json: Option<String>,
}

fn unexpected_positional(arg: &str) -> String {
    format!("Unexpected argument '{arg}'. This command does not take positional arguments")
}

/// Each option and its values, in the order given.
fn pairs(argv: &[String]) -> Result<Vec<(&'static str, String)>, String> {
    let mut out = Vec::new();
    let mut it = argv.iter();
    while let Some(arg) = it.next() {
        let opt = match arg.strip_prefix("--") {
            Some("") => match it.next() {
                Some(first) => return Err(unexpected_positional(first)),
                None => break,
            },
            Some(opt) => opt,
            None => return Err(unexpected_positional(arg)),
        };
        let (name, inline) = match opt.split_once('=') {
            Some((n, v)) => (n, Some(v.to_owned())),
            None => (opt, None),
        };
        let Some(name) = NAMES.iter().copied().find(|n| *n == name) else {
            return Err(format!("Unknown option '--{name}'"));
        };
        let value = match inline {
            Some(v) => v,
            None => match it.next() {
                Some(v) if v == "-" || !v.starts_with('-') => v.clone(),
                Some(_) => {
                    return Err(format!(
                        "Option '--{name} <value>' argument is ambiguous: give it as --{name}=<value>"
                    ));
                }
                None => return Err(format!("Option '--{name} <value>' argument missing")),
            },
        };
        out.push((name, value));
    }
    Ok(out)
}

/// A pattern given, `None` when absent or empty.
fn pattern(v: Option<String>, case_insensitive: bool) -> Result<Option<Regex>, String> {
    v.filter(|s| !s.is_empty())
        .map(|s| operator(&s, case_insensitive))
        .transpose()
}

/// The options, or why the command line is refused.
pub fn options(argv: &[String]) -> Result<Opts, String> {
    let given = pairs(argv)?;
    let last = |k: &str| {
        given
            .iter()
            .rev()
            .find(|(n, _)| *n == k)
            .map(|(_, v)| v.clone())
    };
    let all = |k: &str| {
        given
            .iter()
            .filter(|(n, _)| *n == k)
            .map(|(_, v)| v.clone())
            .collect::<Vec<_>>()
    };
    let repo = last("repo").unwrap_or_default();
    let shape = Regex::new(r"^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$").map_err(|e| e.to_string())?;
    if !shape.is_match(&repo) {
        return Err("--repo <owner/name> is required".to_owned());
    }
    let number = Regex::new(r"^[1-9][0-9]*$").map_err(|e| e.to_string())?;
    let prs = all("pr")
        .into_iter()
        .map(|p| {
            number
                .is_match(&p)
                .then(|| p.parse::<u64>().ok())
                .flatten()
                .ok_or(format!("--pr {p}: not a PR number"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    if prs.is_empty() {
        return Err("at least one --pr <n> is required".to_owned());
    }
    let reviewers: Vec<String> = all("reviewer")
        .iter()
        .flat_map(|r| r.split(','))
        .filter(|r| !r.is_empty())
        .map(str::to_owned)
        .collect();
    Ok(Opts {
        repo,
        prs,
        reviewers: (!reviewers.is_empty()).then_some(reviewers),
        id_re: pattern(last("id-regex"), false)?,
        ex_re: pattern(last("exclude-regex"), true)?,
        sev_re: pattern(last("sev-regex"), true)?,
        runs_dir: last("runs-dir"),
        project: last("project"),
        cache_dir: last("cache-dir"),
        decisions: last("decisions"),
        json: last("json"),
    })
}
