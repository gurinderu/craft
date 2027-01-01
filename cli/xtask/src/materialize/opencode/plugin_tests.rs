//! The two plugins' packages, `materialize-opencode --lay <dir> --plugin review|developer`: which skills each holds by
//! the marks of `skills/deliveries.json`, what else the review's holds, and what is refused (realm @nick/craft, node
//! #924). What else the developer's holds: `developer_tests`.

use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use craft_review::prompts::{holds_skills, plugin_root_at};
use serde_json::Value;

use super::tests::repo;
use super::{PACKAGE_NAME, module_closure, scripts_named};
use crate::materialize::codex::tests::prompts_name;
use crate::materialize::output_tests::{files_in, linked, moved_out, retry, snapshot};
use crate::materialize::{OPENCODE, run_opencode};
use crate::plugins::{DEVELOPER, REVIEW};
use crate::scratch::{self, Ran, commit_all, dir, git, put};
use crate::skills::DEVELOPER_README;
use crate::skills::deliveries::MARKS;

fn run(root: &Path, args: &[&str]) -> Ran {
    scratch::run(run_opencode, root, args)
}

/// The tree `--plugin <plugin>` lays from `root` under `into`, no link in it.
pub(super) fn laid(root: &Path, into: &Path, plugin: &str) -> PathBuf {
    let to = into.to_str().unwrap();
    let ran = run(root, &["--lay", to, "--plugin", plugin]);
    assert_eq!(ran.code, 0, "{}", ran.err);
    let tree = into.join(format!("craft-{plugin}"));
    assert_eq!(ran.out, format!("{}\n", tree.display()));
    for (path, _) in snapshot(&tree) {
        assert!(!tree.join(&path).is_symlink(), "{path} is a link");
    }
    tree
}

fn review(root: &Path, into: &Path) -> PathBuf {
    laid(root, into, "review")
}

/// A committed checkout with a skill under each mark, the one under both with an executable file; three modules no skill
/// names ([`name_modules`]).
pub(in crate::materialize) fn marked() -> tempfile::TempDir {
    let d = repo("1.2.3");
    let root = d.path();
    let marks = r#"{
        "review": ["codex-audit", "codex-review", "codex-triage", "craft", "rust-review"],
        "both": ["b"], "developer": ["d"]
    }"#;
    for (rel, text) in [
        (MARKS, marks),
        ("skills/b/SKILL.md", "b"),
        ("skills/b/run.sh", "#!/bin/sh\n"),
        ("skills/d/SKILL.md", "d"),
        ("integrations/shared/tool.mjs", "import './lib.mjs'\n"),
        ("integrations/shared/lib.mjs", ""),
        ("integrations/shared/dev.mjs", ""),
        ("integrations/opencode/plugin/developer.ts", ""),
        (DEVELOPER_README, "developer readme"),
        ("README.md", "readme"),
        ("LICENSE", "license"),
    ] {
        put(root, rel, text);
    }
    let script = root.join("skills/b/run.sh");
    fs::set_permissions(script, fs::Permissions::from_mode(0o755)).unwrap();
    symlink("SKILL.md", root.join("skills/b/linked.md")).unwrap();
    commit_all(root);
    d
}

/// The skill under both names a module that imports another, the developer one a module nothing else does.
fn name_modules(root: &Path) {
    put(
        root,
        "skills/b/SKILL.md",
        "node integrations/shared/tool.mjs",
    );
    put(
        root,
        "skills/d/SKILL.md",
        "node integrations/shared/dev.mjs",
    );
}

fn paths(tree: &Path) -> Vec<String> {
    files_in(tree).into_iter().map(|(path, ..)| path).collect()
}

pub(super) fn json(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

/// The skills `group` lists in `root`'s marks, read apart from the code under test.
fn listed(root: &Path, group: &str) -> BTreeSet<String> {
    let marks = json(&root.join(MARKS));
    let names = marks[group].as_array().unwrap().iter();
    names.map(|n| n.as_str().unwrap().to_owned()).collect()
}

#[test]
fn each_tree_holds_exactly_the_skills_its_marks_give_it_each_as_its_source_has_it() {
    let r = marked();
    // The fixture beside this checkout: none of this checkout's skill files is executable.
    for root in [crate::root(), r.path().to_owned()] {
        for group in ["review", "developer"] {
            holds_the_skills_of(&root, group);
        }
    }
}

/// The tree `--plugin <group>` lays from `root` holds the skills marked `group` or `both`, each as its source has it.
fn holds_the_skills_of(root: &Path, group: &str) {
    let into = dir();
    let tree = laid(root, into.path(), group);
    let mut skills = &listed(root, group) | &listed(root, "both");
    // They drive craft's runs through `codex exec`, and today's package has none of them either.
    for codex_only in ["codex-review", "codex-triage", "codex-audit"] {
        assert_eq!(skills.remove(codex_only), group == "review", "{codex_only}");
    }
    let laid = crate::materialize::inputs::names(&tree.join("skills")).unwrap();
    assert_eq!(laid, Vec::from_iter(skills));
    for skill in laid {
        // The entry skill is OpenCode's own body, not the checkout's switch between hosts.
        let from = match skill.as_str() {
            "craft" => "integrations/opencode/skills/craft".to_owned(),
            _ => format!("skills/{skill}"),
        };
        let source = files_in(&root.join(&from));
        assert!(!source.is_empty(), "{from}: no file read");
        let same = files_in(&tree.join("skills").join(&skill)) == source;
        assert!(same, "{skill}: laid otherwise than {from} holds it");
    }
}

#[test]
fn the_review_tree_is_the_package_less_what_only_developer_skills_bring_plus_the_docs() {
    let (r, into) = (marked(), dir());
    name_modules(r.path());
    let laid = [
        ".gitattributes",
        "LICENSE",
        "README.md",
        "bin/craft",
        "content/profiles/rust.json",
        "integrations/claude-code/.claude-plugin/plugin.json",
        "integrations/claude-code/agents/rust-reviewer.md",
        "integrations/opencode/agents/a.md",
        "integrations/opencode/commands/craft-review.md",
        "integrations/opencode/plugin/index.ts",
        "integrations/opencode/plugin/tui/tui.mjs",
        "integrations/opencode/plugin/x.ts",
        "integrations/shared/craft-cli.sh",
        "integrations/shared/craft-fetch-http.sh",
        "integrations/shared/craft-fetch.sh",
        "integrations/shared/craft-hook-repo.sh",
        "integrations/shared/lib.mjs",
        "integrations/shared/run.mjs",
        "integrations/shared/tool.mjs",
        "package.json",
        "skills/b/SKILL.md",
        "skills/b/linked.md",
        "skills/b/run.sh",
        "skills/craft/SKILL.md",
        "skills/rust-review/SKILL.md",
    ];
    assert_eq!(paths(&review(r.path(), into.path())), laid);

    let (root, into) = (crate::root(), dir());
    let ran = run(&root, &["--lay", into.path().to_str().unwrap()]);
    assert_eq!(ran.code, 0, "{}", ran.err);
    let but_package_json = |tree: &Path| -> BTreeSet<_> {
        let all = files_in(tree).into_iter();
        all.filter(|(path, ..)| path != "package.json").collect()
    };
    let whole = but_package_json(&into.path().join("opencode"));
    let tree = but_package_json(&review(&root, into.path()));
    let new: Vec<_> = tree.difference(&whole).cloned().collect();
    let docs = ["LICENSE", "README.md"].map(|f| (f.to_owned(), fs::read(root.join(f)).unwrap(), 0));
    assert!(new == docs, "not the root's license and README alone");
    let developer = listed(&root, "developer");
    let mut gone = BTreeSet::new();
    for (path, ..) in whole.difference(&tree) {
        let skill = path
            .strip_prefix("skills/")
            .and_then(|p| p.split('/').next());
        assert!(skill.is_some_and(|s| developer.contains(s)), "no {path}");
        gone.extend(skill.map(str::to_owned));
    }
    assert_eq!(gone, developer, "today's package has every developer skill");
}

#[test]
fn the_exports_and_every_import_resolve_in_the_tree_and_the_binary_takes_it_for_its_root() {
    let into = dir();
    let tree = review(&crate::root(), into.path());
    let exports = json(&tree.join("package.json"))["exports"].clone();
    let mut entries: Vec<String> = ["./server", "./tui"]
        .iter()
        .map(|e| exports[e].as_str().unwrap().replacen("./", "", 1))
        .collect();
    assert_eq!(exports.as_object().unwrap().len(), entries.len());
    let named = scripts_named(&tree, &paths(&tree)).unwrap();
    assert!(!named.is_empty(), "no skill names a script");
    entries.extend(named);
    // Walked in the tree itself: an import of what is not there is refused.
    let reached = module_closure(&tree, &entries).unwrap();
    assert!(reached.len() > entries.len(), "{reached:?}");
    for file in &reached {
        assert!(tree.join(file).is_file(), "{file}");
    }
    assert!(holds_skills(&plugin_root_at(&tree).expect("a plugin root")));
}

#[test]
fn every_file_a_prompt_names_is_in_the_review_tree() {
    let (root, into) = (crate::root(), dir());
    let tree = review(&root, into.path());
    let named = prompts_name(&root);
    let absent: Vec<_> = named.iter().filter(|f| !tree.join(f).is_file()).collect();
    assert!(absent.is_empty(), "named and not in the tree: {absent:?}");
}

#[test]
fn the_review_package_keeps_the_name_and_promises_what_it_holds() {
    let (r, into) = (marked(), dir());
    let package = json(&review(r.path(), into.path()).join("package.json"));
    assert_eq!(
        package,
        serde_json::json!({
            "name": PACKAGE_NAME,
            "version": "1.2.3",
            "description": "craft for OpenCode 2.x: AI code review, triage of review findings and audit of a whole project.",
            "license": "MIT",
            "type": "module",
            "exports": {
                "./server": "./integrations/opencode/plugin/index.ts",
                "./tui": "./integrations/opencode/plugin/tui/tui.mjs",
            },
            "files": ["bin", "content", "integrations", "skills"],
        })
    );
}

/// The binary looks for the review package at this directory of a release's tag, and holds the name itself: xtask
/// is no dependency of what ships.
#[test]
fn the_tree_lies_where_the_binary_looks_for_it() {
    let file = "cli/bin/craft/src/run/package.rs";
    let text = fs::read_to_string(crate::root().join(file)).unwrap();
    let path = regex::Regex::new(r#"(?m)^const REVIEW_PATH: &str = "([^"]*)";$"#).unwrap();
    let path = path
        .captures(&text)
        .unwrap_or_else(|| panic!("no REVIEW_PATH in {file}"));
    assert_eq!(&path[1], REVIEW);
}

/// What `args` over `root` are refused with, no ref moved and nothing left in the empty `into`.
fn refused(root: &Path, into: &Path, args: &[&str]) -> String {
    let refs = git(root, &["for-each-ref"]);
    let ran = run(root, args);
    assert_eq!(
        (ran.code, ran.out.as_str()),
        (1, ""),
        "{args:?}: {}",
        ran.err
    );
    assert_eq!(git(root, &["for-each-ref"]), refs, "{args:?}: a ref moved");
    assert_eq!(fs::read_dir(into).unwrap().count(), 0, "{args:?}: laid");
    ran.err
}

#[test]
fn only_a_lay_of_one_of_the_two_plugins_or_a_commit_of_both_is_taken() {
    let (r, into) = (marked(), dir());
    let to = into.path().to_str().unwrap();
    let usage = format!(
        "{OPENCODE}: usage: {OPENCODE} --branch <name> --message <text> [--plugin both]   (or {OPENCODE} --lay <dir> [--plugin review|developer])\n"
    );
    let committed = format!("{OPENCODE}: --plugin takes both with --branch\n");
    let named = format!("{OPENCODE}: --plugin takes review or developer\n");
    for (args, why) in [
        (&["--lay", to, "--plugin", "craft"][..], named.as_str()),
        (&["--lay", to, "--plugin"], &named),
        (&["--lay", to, "--plugin", "both"], &named),
        (&["--plugin", "review"], &usage),
        (
            &["--lay", to, "--plugin", "review", "--plugin", "review"],
            &usage,
        ),
        (
            &["--lay", to, "--plugin", "review", "--plugin", "developer"],
            &usage,
        ),
        (
            &["--lay", to, "--plugin", "review", "--message", "m"],
            &usage,
        ),
        (
            &["--branch", "b", "--message", "m", "--plugin", "review"],
            &committed,
        ),
        (
            &["--plugin", "developer", "--branch", "b", "--message", "m"],
            &committed,
        ),
    ] {
        assert_eq!(refused(r.path(), into.path(), args), why, "{args:?}");
    }
}

#[test]
fn an_input_outside_the_checkout_or_an_unmarked_skill_refuses_the_lay() {
    let into = dir();
    let to = into.path().to_str().unwrap();
    let both = &["review", "developer"][..];
    let review = &["review"][..];
    let developer = &["developer"][..];
    for (input, plugins) in [
        (MARKS, both),
        (".release-please-manifest.json", both),
        ("skills/b/SKILL.md", both),
        ("integrations/opencode/plugin/developer.ts", developer),
        (DEVELOPER_README, developer),
        ("LICENSE", both),
        ("README.md", review),
        ("integrations/opencode/skills/craft/SKILL.md", review),
        ("bin/craft", review),
    ] {
        let r = marked();
        let _outside = moved_out(r.path(), input);
        for plugin in plugins {
            let args = ["--lay", to, "--plugin", plugin];
            let err = refused(r.path(), into.path(), &args);
            assert!(
                err.contains("outside the checkout"),
                "{input}, {plugin}: {err}"
            );
        }
    }
    let r = marked();
    put(r.path(), "skills/new/SKILL.md", "new");
    let why = "skill `new` carries no delivery mark";
    for plugin in both {
        let args = ["--lay", to, "--plugin", plugin];
        let err = refused(r.path(), into.path(), &args);
        assert!(err.contains(why), "{plugin}: {err}");
    }
}

#[test]
fn a_script_a_developer_skill_names_and_the_tree_lacks_refuses_the_lay() {
    let (r, into) = (marked(), dir());
    name_modules(r.path());
    let args = [
        "--lay",
        into.path().to_str().unwrap(),
        "--plugin",
        "developer",
    ];
    let lacks = "which the craft-developer tree does not hold";
    assert_eq!(
        refused(r.path(), into.path(), &args),
        format!(
            "{OPENCODE}: skill `b` names integrations/shared/tool.mjs, {lacks}; skill `d` names integrations/shared/dev.mjs, {lacks}\n"
        )
    );
}

#[test]
fn a_failed_lay_leaves_nothing_and_a_linked_destination_is_refused() {
    let r = marked();
    let review = |root: &Path, args: &[&str]| run(root, &[args, &["--plugin", "review"]].concat());
    for needed in ["bin/craft", "README.md", "LICENSE"] {
        retry(r.path(), REVIEW, needed, "package.json", review);
    }
    linked(r.path(), REVIEW, review);
    let developer =
        |root: &Path, args: &[&str]| run(root, &[args, &["--plugin", "developer"]].concat());
    for needed in [".release-please-manifest.json", DEVELOPER_README, "LICENSE"] {
        retry(r.path(), DEVELOPER, needed, "package.json", developer);
    }
    linked(r.path(), DEVELOPER, developer);
}
