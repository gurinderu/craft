use std::fs;

use super::{outside, run};
use crate::cli::{FAILED, PASSED, USAGE};
use crate::scratch::{commit_all, dir, git, put, run as check};

#[test]
fn only_javascript_and_typescript_outside_integrations_is_outside() {
    let tracked = [
        "a.js",
        "b/c.mjs",
        "d.cjs",
        "e.ts",
        "f.mts",
        "g.cts",
        "h.jsx",
        "i.tsx",
        "j.mjsx",
        "integrations/shared/x.mjs",
        "integrationsx/y.js",
        "k.json",
        "l.md",
        "m.cmjs",
        "n.jsxx",
        "o.xjs",
        "p.c",
        "js",
        "q.js/readme",
        "",
    ];
    assert_eq!(
        outside(tracked.into_iter()),
        [
            "a.js",
            "b/c.mjs",
            "d.cjs",
            "e.ts",
            "f.mts",
            "g.cts",
            "h.jsx",
            "i.tsx",
            "j.mjsx",
            "integrationsx/y.js"
        ]
    );
}

#[test]
fn a_tracked_script_outside_integrations_fails_until_its_deletion_is_staged() {
    let root = dir();
    put(root.path(), "integrations/shared/in.mjs", "");
    put(root.path(), "untracked-later.js", "");
    commit_all(root.path());
    git(root.path(), &["rm", "-q", "--cached", "untracked-later.js"]);
    let clean = check(run, root.path(), &[]);
    assert_eq!(
        (clean.code, clean.out.as_str(), clean.err.as_str()),
        (
            PASSED,
            "checked tracked JavaScript/TypeScript boundary\n",
            ""
        )
    );
    put(root.path(), "outside.js", "");
    git(root.path(), &["add", "outside.js"]);
    let red = check(run, root.path(), &[]);
    assert_eq!(
        (red.code, red.out.as_str(), red.err.as_str()),
        (
            FAILED,
            "checked tracked JavaScript/TypeScript boundary\n",
            "outside integrations: outside.js\n"
        )
    );
    fs::remove_file(root.path().join("outside.js")).unwrap();
    assert_eq!(
        check(run, root.path(), &[]).code,
        FAILED,
        "a missing working file is still tracked until its deletion is staged"
    );
    git(root.path(), &["rm", "-q", "--cached", "outside.js"]);
    assert_eq!(check(run, root.path(), &[]).code, PASSED);
}

#[test]
fn outside_a_repository_nothing_is_counted_and_it_fails() {
    let root = dir();
    let r = check(run, root.path(), &[]);
    assert_eq!(
        (r.code, r.out.as_str(), r.err.as_str()),
        (FAILED, "", "cannot enumerate tracked files\n")
    );
}

#[test]
fn it_takes_no_arguments() {
    let root = dir();
    assert_eq!(check(run, root.path(), &["--base", "x"]).code, USAGE);
}

#[test]
fn the_repository_s_own_scripts_stay_under_integrations() {
    let r = check(run, &crate::root(), &[]);
    assert_eq!((r.code, r.err.as_str()), (PASSED, ""));
}
