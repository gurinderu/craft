//! `craft review delta-base`: where a delta from the commit `--base` names starts, as the review's
//! lenses read it — the synthetic base of a delta read across a merge of the trunk, or the commit
//! itself — and its seam files, printed as one JSON object, so a reviewer's brief diffs exactly
//! what the lenses see (realm @nick/craft, node #923).

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Result;
use craft_review::git::{self, Diff};
use serde_json::{Value, json};

#[derive(Debug, clap::Args)]
pub struct DeltaBaseArgs {
    /// The commit the last review read.
    #[arg(long)]
    pub base: String,
    /// The repository; the current directory when absent.
    #[arg(long, default_value = ".")]
    pub cwd: PathBuf,
}

/// Prints the delta's base: `{ base, reviewed, seams }`, and, across a merge, the merge, its
/// parent and the ref that keeps the synthetic base reachable, or why none could be made.
///
/// # Errors
/// When the repository or the base cannot be read.
pub fn delta_base(args: &DeltaBaseArgs) -> Result<ExitCode> {
    let diff = git::read_diff(&args.cwd, Some(&args.base), None)?;
    let diff = git::across::read(&args.cwd, diff, None)?;
    let mut out = std::io::stdout().lock();
    writeln!(out, "{}", said(&args.base, &diff))?;
    Ok(ExitCode::SUCCESS)
}

/// What the command prints of `diff`, a delta from `base`.
fn said(base: &str, diff: &Diff) -> Value {
    let Some(a) = &diff.across else {
        return json!({ "base": base, "reviewed": base, "seams": [] });
    };
    let mut out = json!({
        "base": if a.synthetic.is_empty() { base } else { &a.synthetic },
        "reviewed": base, "merge": a.merge, "parent": a.parent, "trunk": a.trunk,
        "seams": a.seams.iter().map(|f| json!({ "file": f, "context": a.main_change(base, f) })).collect::<Vec<_>>(),
    });
    if let Some(o) = out.as_object_mut() {
        if a.synthetic.is_empty() {
            o.insert("fallback".into(), json!(a.fallback));
        } else {
            o.insert("keep".into(), json!(a.keep));
            o.insert("conflicted".into(), json!(a.conflicted));
        }
    }
    out
}
