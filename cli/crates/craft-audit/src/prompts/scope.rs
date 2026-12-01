//! The scope a dimension judges, as its prompt names it: the paths given, the audited files by
//! profile and the directories that hold most of them, bounded.

use std::collections::BTreeMap;

use crate::dimensions::facts::architecture::dir;
use crate::state::AuditState;

/// How many directories the scope names.
const DIRS_MAX: usize = 25;

/// What the dimensions judge: the paths given, the audited files by profile and by directory.
pub(super) fn scope(s: &AuditState) -> String {
    let under = if s.args.paths.is_empty() {
        "the whole project".to_owned()
    } else {
        format!(
            "the paths {}",
            s.args
                .paths
                .iter()
                .map(|p| format!("`{p}`"))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    let by_profile: Vec<String> = s
        .scout
        .parts
        .iter()
        .map(|p| {
            format!(
                "{} {}",
                p.profile,
                p.batches.iter().map(|b| b.files.len()).sum::<usize>()
            )
        })
        .collect();
    let mut dirs: BTreeMap<String, usize> = BTreeMap::new();
    for f in s
        .scout
        .parts
        .iter()
        .flat_map(|p| &p.batches)
        .flat_map(|b| &b.files)
    {
        *dirs.entry(dir(&f.path).to_owned()).or_default() += 1;
    }
    let mut dirs: Vec<(String, usize)> = dirs.into_iter().collect();
    dirs.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let lines: Vec<String> = dirs.iter().map(|(d, n)| format!("`{d}` ({n})")).collect();
    format!(
        "the git-tracked files of {under} that an audit profile takes — {} file(s): {}; {} other \
         tracked file(s) (configuration, prose, images) outside every profile. Their directories, \
         by file count: {}{}. List them yourself with `git ls-files`.",
        s.scout.audited(),
        by_profile.join(", "),
        s.scout.outside.len(),
        lines
            .iter()
            .take(DIRS_MAX)
            .cloned()
            .collect::<Vec<_>>()
            .join(", "),
        if lines.len() > DIRS_MAX {
            format!(" and {} more", lines.len() - DIRS_MAX)
        } else {
            String::new()
        }
    )
}
