//! `craft review delta-base`: where a delta from the commit `--base` names starts, as the review's
//! lenses read it — the synthetic base of a delta read across a merge of the trunk, or where that
//! commit and `HEAD` meet — and its seam files, printed as one JSON object, so a reviewer's brief
//! diffs exactly what the lenses see (realm @nick/craft, node #923). It reads the checkout `--cwd`
//! names, so it must run in the checkout being judged.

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
    /// The checkout being judged; the current directory when absent.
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
    writeln!(out, "{}", line(&args.base, &diff)?)?;
    Ok(ExitCode::SUCCESS)
}

/// [`said`] as the one line printed: what JSON leaves raw of the refs and paths the repository
/// chose spelled, reading back the same (realm @nick/craft, node #884).
fn line(base: &str, diff: &Diff) -> serde_json::Result<String> {
    crate::printed::json(&said(base, diff))
}

/// What the command prints of `diff`, a delta from `base`: its `base` is where the lenses start
/// it ([`Diff::since`]) — the synthetic base, else the merge-base of `base` and `HEAD`, which a
/// rebase or a trunk that moved on sets apart from `base` itself.
fn said(base: &str, diff: &Diff) -> Value {
    let start = diff.since().rev();
    let Some(a) = &diff.across else {
        return json!({ "base": start, "reviewed": base, "seams": [] });
    };
    let mut out = json!({
        "base": start,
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

#[cfg(test)]
mod tests {
    use craft_review::git::Diff;
    use craft_review::git::across::Across;

    /// A seam path holding a C1 control and a bidirectional override, which JSON leaves raw, is
    /// spelled in the printed line, which reads back as the path itself.
    #[test]
    fn a_seam_path_json_leaves_raw_is_spelled_and_reads_back() {
        let file = "a\u{9b}2J\u{202e}.rs";
        let diff = Diff {
            base: "b".into(),
            merge_base: "b".into(),
            head: "h".into(),
            dirty: false,
            worktree: String::new(),
            files: vec![file.into()],
            stat: String::new(),
            log: String::new(),
            across: Some(Across {
                merge: "m".into(),
                parent: "p".into(),
                synthetic: "s".into(),
                seams: vec![file.into()],
                ..Across::default()
            }),
        };
        let printed = super::line("b", &diff).unwrap();
        assert!(
            printed.contains(r#""file":"a\u009b2J\u202e.rs""#),
            "{printed}"
        );
        assert!(!printed.chars().any(char::is_control), "{printed:?}");
        let back: serde_json::Value = serde_json::from_str(&printed).unwrap();
        assert_eq!(back["seams"][0]["file"], file);
    }
}
