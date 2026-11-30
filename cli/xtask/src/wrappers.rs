//! The integrations/shared/check-*.mjs that stay scripts, each with the JavaScript tools it wraps: a check of the
//! repository's own is a cargo xtask check (`crate::checks`), a wrapper of JavaScript tools a `package.json` script —
//! the final state of moving the checks out of JavaScript (realm @nick/craft, #562). gate-steps refuses any other
//! check-*.mjs, and an entry here whose file is gone.

/// `(file, the tools it wraps)`.
pub const WRAPPERS: &[(&str, &str)] = &[
    (
        "integrations/shared/check-dup.mjs",
        "jscpd, with the baseline of accepted copies and the ceiling their count is held to",
    ),
    (
        "integrations/shared/check-workflow-types.mjs",
        "tsc and ESLint over the engines' own code, with each engine's `any` ceiling",
    ),
    (
        "integrations/shared/check-workflows-tsc.mjs",
        "tsc over the shipped engines against the sandbox's names, and over the modules they bundle",
    ),
];

/// Each check file no wrapper entry names, and each entry naming no check file.
pub fn problems(check_files: &[String], wrappers: &[(&str, &str)]) -> Vec<String> {
    let listed = |f: &str| wrappers.iter().any(|(w, _)| *w == f);
    let foreign = check_files.iter().filter(|f| !listed(f)).map(|f| {
        format!("{f} is a check written in JavaScript: a check of the repository's own is a cargo xtask check (cli/xtask/src/checks.rs), and only a wrapper of JavaScript tools stays a script, listed with its tools in cli/xtask/src/wrappers.rs")
    });
    let gone = wrappers
        .iter()
        .filter(|(w, _)| !check_files.iter().any(|f| f == w))
        .map(|(w, _)| format!("{w} is listed as a wrapper of JavaScript tools but is not there — drop it from cli/xtask/src/wrappers.rs"));
    foreign.chain(gone).collect()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{WRAPPERS, problems};
    use crate::sources::Repo;

    fn files(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| (*n).to_owned()).collect()
    }

    #[test]
    fn a_listed_wrapper_passes_an_unlisted_check_and_a_gone_entry_are_refused() {
        let wrappers = [("integrations/shared/check-a.mjs", "a tool")];
        assert!(problems(&files(&["integrations/shared/check-a.mjs"]), &wrappers).is_empty());
        let both = problems(&files(&["integrations/shared/check-b.mjs"]), &wrappers);
        assert_eq!(both.len(), 2, "{both:?}");
        assert!(
            both[0]
                .starts_with("integrations/shared/check-b.mjs is a check written in JavaScript: ")
        );
        assert!(both[1].starts_with("integrations/shared/check-a.mjs is listed as a wrapper of JavaScript tools but is not there"));
    }

    #[test]
    fn the_repository_holds_exactly_its_wrappers() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let repo = Repo::read(&root, &[]).unwrap();
        assert_eq!(problems(&repo.check_files, WRAPPERS), Vec::<String>::new());
        assert_eq!(repo.check_files.len(), WRAPPERS.len());
    }
}
