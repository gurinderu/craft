use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use serde_json::Value;

use super::super::output_tests::{linked, retry, snapshot};
use super::super::{CODEX, run_codex};
use super::lay_developer;
use crate::plugins::DEVELOPER;
use crate::scratch::{self, Ran, commit_all, dir, git, put};
use crate::skills::deliveries::MARKS;
use crate::skills::{CODEX_MANIFEST as MANIFEST, inventory};

fn run(root: &Path, args: &[&str]) -> Ran {
    scratch::run(run_codex, root, args)
}

fn text(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn json(path: &Path) -> Value {
    serde_json::from_str(&text(path)).unwrap()
}

/// The files of `tree`, by relative path.
fn files(tree: &Path) -> Vec<String> {
    let all = snapshot(tree).into_iter().map(|(path, _)| path);
    all.filter(|p| tree.join(p).is_file()).collect()
}

/// A committed checkout with one skill under each mark, the developer one reaching a file through a link.
fn checkout() -> tempfile::TempDir {
    let d = dir();
    for (rel, text) in [
        (
            MARKS,
            r#"{"review": ["craft"], "both": ["a"], "developer": ["d"]}"#,
        ),
        ("skills/a/SKILL.md", "a"),
        ("skills/craft/SKILL.md", "switch"),
        ("skills/d/SKILL.md", "d"),
        (
            MANIFEST,
            r#"{"name": "craft", "version": "1.2.3", "description": "whole", "author": {"name": "n"}, "license": "MIT", "skills": "./skills/", "hooks": "h", "interface": {}}"#,
        ),
        ("README.md", "readme"),
    ] {
        put(d.path(), rel, text);
    }
    symlink("../../README.md", d.path().join("skills/d/more.md")).unwrap();
    commit_all(d.path());
    d
}

/// `tree` holds the skills the checkout marks `group` or `both`, each but the entry skill as the checkout has it.
fn holds_the_skills_of(tree: &Path, group: &str) {
    let root = crate::root();
    let marks = json(&root.join(MARKS));
    let names = [group, "both"].map(|g| marks[g].as_array().unwrap().clone());
    let names = names.concat();
    let mut marked: Vec<&str> = names.iter().map(|n| n.as_str().unwrap()).collect();
    marked.sort_unstable();
    let laid = super::super::inputs::names(&tree.join("skills")).unwrap();
    assert_eq!(laid, marked, "{group}");
    for skill in marked.iter().filter(|s| **s != "craft") {
        let of = |at: &Path| snapshot(&at.join("skills").join(skill));
        assert!(of(tree) == of(&root), "{skill} is the checkout's own");
    }
    for (path, _) in snapshot(tree) {
        assert!(!tree.join(&path).is_symlink(), "{path}");
    }
}

#[test]
fn the_developer_tree_holds_exactly_the_skills_its_marks_give_it() {
    let into = dir();
    let tree = lay_developer(&crate::root(), into.path()).unwrap();
    holds_the_skills_of(&tree, "developer");
}

#[test]
fn the_developer_tree_is_skills_and_a_manifest_of_its_own() {
    let (r, into) = (checkout(), dir());
    let tree = lay_developer(r.path(), into.path()).unwrap();
    let laid = [
        MANIFEST,
        "skills/a/SKILL.md",
        "skills/d/SKILL.md",
        "skills/d/more.md",
    ];
    assert_eq!(files(&tree), laid);
    let linked = tree.join("skills/d/more.md");
    assert!(!linked.is_symlink(), "a link arrives as its file");
    assert_eq!(text(&linked), "readme");
    let mut manifest = json(&tree.join(MANIFEST));
    let description = manifest["description"].take();
    assert_eq!(
        manifest,
        serde_json::json!({
            "name": DEVELOPER, "version": "1.2.3", "description": null,
            "author": {"name": "n"}, "license": "MIT", "skills": "./skills/",
        })
    );
    let description = description.as_str().unwrap();
    for skill in inventory::skills(&crate::root().join("skills")).unwrap() {
        assert!(!description.contains(&skill), "{skill}: {description}");
    }
}

/// `plugin` laid from `root` is refused with `why`, and nothing is left where it was to go.
fn refused(root: &Path, plugin: &str, why: &str) {
    let into = dir();
    let to = into.path().to_str().unwrap();
    let ran = run(root, &["--lay", to, "--plugin", plugin]);
    assert_eq!(ran.code, 1, "{plugin}, {why}: laid {}", ran.out);
    assert!(ran.err.contains(why), "{plugin}, {why}: {}", ran.err);
    assert_eq!(fs::read_dir(to).unwrap().count(), 0, "nothing laid");
}

#[test]
fn an_input_outside_the_checkout_refuses_the_lay() {
    for input in [MARKS, MANIFEST, "skills/a/SKILL.md"] {
        let (r, outside) = (checkout(), dir());
        let (inside, moved) = (r.path().join(input), outside.path().join("moved"));
        fs::copy(&inside, &moved).unwrap();
        fs::remove_file(&inside).unwrap();
        symlink(&moved, &inside).unwrap();
        refused(r.path(), "developer", "outside the checkout");
    }
}

#[test]
fn a_skill_without_a_mark_refuses_the_lay() {
    let r = checkout();
    put(r.path(), "skills/new/SKILL.md", "new");
    refused(
        r.path(),
        "developer",
        "skill `new` carries no delivery mark",
    );
}

#[test]
fn only_a_lay_of_a_named_plugin_is_taken() {
    let (r, into) = (checkout(), dir());
    let to = into.path().to_str().unwrap();
    let refs = git(r.path(), &["for-each-ref"]);
    for bad in [
        &[][..],
        &["--lay", to],
        &["--plugin", "developer"],
        &["--lay", to, "--plugin"],
        &["--lay", to, "--plugin", "craft"],
        &["--lay", to, "--plugin", "review"],
        &["--lay", "", "--plugin", "developer"],
        &["--branch", "b", "--message", "m", "--plugin", "developer"],
        &["--lay", to, "--plugin", "developer", "--branch", "b"],
    ] {
        let ran = run(r.path(), bad);
        assert_eq!(ran.code, 1, "{bad:?}: {}", ran.out);
        let usage = format!("{CODEX}: usage: {CODEX} --lay <dir> --plugin developer ");
        assert!(ran.err.starts_with(&usage), "{bad:?}: {}", ran.err);
    }
    assert_eq!(git(r.path(), &["for-each-ref"]), refs, "no ref moved");
    assert_eq!(fs::read_dir(to).unwrap().count(), 0, "nothing laid");
    let ran = run(r.path(), &["--plugin", "developer", "--lay", to]);
    assert_eq!(ran.code, 0, "{}", ran.err);
    let tree = into.path().join(DEVELOPER);
    assert_eq!(ran.out, format!("{}\n", tree.display()));
    assert!(tree.join(MANIFEST).is_file());
}

#[test]
fn a_failed_lay_leaves_nothing_and_a_linked_destination_is_refused() {
    let r = checkout();
    let lay = |root: &Path, args: &[&str]| run(root, &[args, &["--plugin", "developer"]].concat());
    retry(r.path(), DEVELOPER, "README.md", MANIFEST, lay);
    linked(r.path(), DEVELOPER, lay);
}
