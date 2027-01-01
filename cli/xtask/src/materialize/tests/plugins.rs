//! The two plugins' trees, `--lay <dir> --plugin review|developer`: which skills each holds by the marks of
//! `skills/deliveries.json`, what else it holds, and what is refused (realm @nick/craft, node #924).

use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use craft_review::prompts::skills::{named_skills, rel};
use serde_json::Value;

use super::super::claude_code::{lay, lay_developer, lay_review};
use super::super::output_tests::{files_in, moved_out, retry, snapshot};
use super::super::split::holds_named_scripts;
use super::{repo, run};
use crate::materialize::CLAUDE_CODE;
use crate::plugins::{DEVELOPER, REVIEW};
use crate::scratch::{dir, git, put};
use crate::skills::deliveries::{MARKS, carried, named_in_string, skill_files};
use crate::skills::{DEVELOPER_README, inventory};

const FIXTURE_MARKS: &str = r#"{"review": ["craft"], "both": ["a"], "developer": ["d"]}"#;
const SOURCE: &str = "integrations/claude-code/.claude-plugin/plugin.json";

/// A committed checkout with one skill under each mark, the one under both and the developer one each with an
/// executable file and a file reached through a link, the one under both with a directory reached through a link too.
pub(in crate::materialize) fn marked() -> tempfile::TempDir {
    let d = repo();
    let root = d.path();
    put(root, "skills/d/SKILL.md", "developer body");
    symlink("../../integrations/shared", root.join("skills/a/shared")).unwrap();
    for skill in ["skills/a", "skills/d"] {
        symlink("../../README.md", root.join(skill).join("more.md")).unwrap();
        put(root, &format!("{skill}/run.sh"), "#!/bin/sh\n");
        let run = root.join(skill).join("run.sh");
        fs::set_permissions(run, fs::Permissions::from_mode(0o755)).unwrap();
    }
    put(root, MARKS, FIXTURE_MARKS);
    put(root, DEVELOPER_README, "developer readme");
    put(root, "LICENSE", "license");
    put(
        root,
        SOURCE,
        r#"{"$schema": "s", "name": "craft", "version": "1.2.3", "author": {"name": "n", "email": "e"}, "license": "MIT", "hooks": "h"}"#,
    );
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "marks"]);
    d
}

type Lay = fn(&Path, &Path) -> Result<PathBuf, String>;

/// The directories of `copy`'s skills.
fn skills_in(copy: &Path) -> BTreeSet<String> {
    let entries = fs::read_dir(copy.join("skills"))
        .unwrap()
        .map(Result::unwrap);
    entries
        .filter(|e| e.file_type().unwrap().is_dir())
        .map(|e| e.file_name().into_string().unwrap())
        .collect()
}

/// The skills `groups` list in the checkout's marks, read apart from the code under test.
fn listed(root: &Path, groups: [&str; 2]) -> BTreeSet<String> {
    let marks: Value =
        serde_json::from_str(&fs::read_to_string(root.join(MARKS)).unwrap()).unwrap();
    let names = groups.iter().flat_map(|g| marks[*g].as_array().unwrap());
    names.map(|n| n.as_str().unwrap().to_owned()).collect()
}

fn json(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

/// The checkout's own two trees and its whole delivery: review, developer, whole.
fn laid(into: &Path) -> [PathBuf; 3] {
    let root = crate::root();
    [lay_review, lay_developer, lay].map(|lay| lay(&root, into).unwrap())
}

#[test]
fn each_tree_holds_exactly_the_skills_its_marks_give_it() {
    let into = dir();
    let [review, developer, whole] = laid(into.path());
    let root = crate::root();
    assert_eq!(skills_in(&review), listed(&root, ["review", "both"]));
    assert_eq!(skills_in(&developer), listed(&root, ["developer", "both"]));
    let only_developer = listed(&root, ["developer", "developer"]);
    let mut less: Vec<_> = files_in(&whole)
        .into_iter()
        .filter(|(path, ..)| {
            let skill = path
                .strip_prefix("skills/")
                .and_then(|p| p.split('/').next());
            skill.is_none_or(|s| !only_developer.contains(s))
        })
        .collect();
    less.push((
        "LICENSE".to_owned(),
        fs::read(root.join("LICENSE")).unwrap(),
        0,
    ));
    less.sort();
    assert!(
        files_in(&review) == less,
        "the review tree is the whole delivery less the developer skills, plus the license: bytes and executable bits"
    );
}

#[test]
fn every_rubric_file_a_prompt_names_is_in_the_review_tree() {
    let into = dir();
    let copy = lay_review(&crate::root(), into.path()).unwrap();
    let skills = inventory::skills(&crate::root().join("skills")).unwrap();
    let mut files: BTreeSet<String> = named_skills().unwrap().iter().map(|n| rel(n)).collect();
    // Beside the review's own list: what the templates name, the triage's and the audit's among them, and the files the
    // profiles name by path (a lens brief `lens-briefs/rust-errors` there is no skill).
    for (_, bytes) in snapshot(&copy.join("content/prompts")) {
        let text = String::from_utf8(bytes).unwrap();
        files.extend(named_in_string(&text, &skills).iter().map(|n| rel(n)));
        files.extend(skill_files(&text, &skills).iter().map(|f| rel(f)));
    }
    for (_, bytes) in snapshot(&copy.join("content/profiles")) {
        let text = String::from_utf8(bytes).unwrap();
        files.extend(skill_files(&text, &skills).iter().map(|f| rel(f)));
    }
    for known in [
        "rust-review/unsafe.md",
        "review-rules",
        "refactoring",
        "compatibility/catalogue.md",
    ] {
        assert!(
            files.contains(&rel(known)),
            "{known} is not among {files:?}"
        );
    }
    let absent: Vec<_> = files.iter().filter(|f| !copy.join(f).is_file()).collect();
    assert!(
        absent.is_empty(),
        "named and not in the review tree: {absent:?}"
    );
}

#[test]
fn the_developer_tree_is_skills_a_manifest_a_readme_and_the_license() {
    let r = marked();
    let into = dir();
    let copy = lay_developer(r.path(), into.path()).unwrap();
    assert_eq!(copy, into.path().join(DEVELOPER));
    let files: Vec<String> = snapshot(&copy)
        .into_iter()
        .map(|(path, _)| path)
        .filter(|p| copy.join(p).is_file())
        .collect();
    assert_eq!(
        files,
        [
            ".claude-plugin/plugin.json",
            ".gitattributes",
            "LICENSE",
            "README.md",
            "skills/a/SKILL.md",
            "skills/a/more.md",
            "skills/a/run.sh",
            "skills/a/shared/hook.mjs",
            "skills/d/SKILL.md",
            "skills/d/more.md",
            "skills/d/run.sh"
        ]
    );
    let text = |file: &str| fs::read_to_string(copy.join(file)).unwrap();
    assert_eq!(text("README.md"), "developer readme", "not the root one");
    assert_eq!(text("LICENSE"), "license");
    let manifest = json(&copy.join(".claude-plugin/plugin.json"));
    let keys: Vec<&String> = manifest.as_object().unwrap().keys().collect();
    assert_eq!(
        keys,
        [
            "$schema",
            "author",
            "description",
            "license",
            "name",
            "version"
        ]
    );
    assert_eq!(manifest["name"], DEVELOPER);
    assert_eq!(manifest["version"], "1.2.3");
    assert_eq!(
        manifest["author"],
        serde_json::json!({"name": "n", "email": "e"})
    );
    let description = manifest["description"].as_str().unwrap();
    for skill in inventory::skills(&crate::root().join("skills")).unwrap() {
        assert!(
            !description.contains(&skill),
            "the description names {skill}"
        );
    }
}

/// They are to change (realm @nick/craft, node #924).
#[test]
fn the_developer_readme_names_none_of_its_skills() {
    let root = crate::root();
    let readme = fs::read_to_string(root.join(DEVELOPER_README)).unwrap();
    for skill in carried(&root, DEVELOPER).unwrap() {
        assert!(!readme.contains(&skill), "the README names {skill}");
    }
}

#[test]
fn each_trees_skills_are_the_checkouts_with_their_executable_bits() {
    let r = marked();
    // The fixture beside this checkout: none of this checkout's skill files is executable.
    for root in [crate::root(), r.path().to_owned()] {
        let into = dir();
        for (lay, group) in [(lay_review as Lay, "review"), (lay_developer, "developer")] {
            let copy = lay(&root, into.path()).unwrap();
            // The entry skill is one host's body: tests/entry.rs holds the whole delivery's, which the review tree equals.
            for skill in listed(&root, [group, "both"])
                .iter()
                .filter(|s| *s != "craft")
            {
                let rel = Path::new("skills").join(skill);
                let source = files_in(&root.join(&rel));
                assert!(!source.is_empty(), "{skill}: no file read");
                assert!(
                    files_in(&copy.join(&rel)) == source,
                    "{group}: {skill}: laid otherwise than {} holds it",
                    root.display()
                );
            }
        }
    }
}

#[test]
fn the_trees_hold_no_symlink() {
    let r = marked();
    let into = dir();
    for lay in [lay_review, lay_developer] {
        let copy = lay(r.path(), into.path()).unwrap();
        for (path, _) in snapshot(&copy) {
            assert!(
                !copy.join(&path).is_symlink(),
                "{path} in {}",
                copy.display()
            );
        }
    }
    let more = into.path().join(DEVELOPER).join("skills/a/more.md");
    assert_eq!(fs::read_to_string(more).unwrap(), "readme");
}

#[test]
fn a_skill_and_its_mark_that_do_not_answer_each_other_refuse_the_lay() {
    type Break = fn(&Path);
    let cases: [(Break, &str); 6] = [
        (
            |r| put(r, "skills/new/SKILL.md", "b"),
            "skill `new` carries no delivery mark",
        ),
        (
            |r| fs::remove_dir_all(r.join("skills/d")).unwrap(),
            "`d` is marked, but skills/d holds no SKILL.md",
        ),
        (
            |r| put(r, MARKS, r#"{"review": ["craft"], "both": ["a", "d"]}"#),
            "no list `developer`",
        ),
        (|r| fs::remove_file(r.join(MARKS)).unwrap(), MARKS),
        (
            |r| {
                put(
                    r,
                    MARKS,
                    r#"{"review": [], "both": ["a", "craft"], "developer": ["d"]}"#,
                );
            },
            "the entry skill `craft` is marked both — it goes with the review plugin alone, so it is marked review",
        ),
        (
            |r| {
                put(
                    r,
                    MARKS,
                    r#"{"review": ["d"], "both": ["a"], "developer": ["d"], "review": ["craft"]}"#,
                );
            },
            "group `review` is written 2 times — each group is written once",
        ),
    ];
    for (spoil, why) in cases {
        for plugin in ["review", "developer"] {
            let r = marked();
            spoil(r.path());
            let into = dir();
            let ran = run(
                r.path(),
                &["--lay", into.path().to_str().unwrap(), "--plugin", plugin],
            );
            assert_eq!(ran.code, 1, "{plugin}: {why}: {}", ran.out);
            assert!(ran.err.contains(why), "{plugin}: {}", ran.err);
            assert_eq!(
                fs::read_dir(into.path()).unwrap().count(),
                0,
                "nothing laid"
            );
        }
    }
}

#[test]
fn a_script_a_developer_skill_names_and_the_tree_lacks_refuses_that_tree_alone() {
    let r = marked();
    let text = "node integrations/shared/hook.mjs";
    put(r.path(), "skills/d/SKILL.md", text);
    let into = dir();
    let to = into.path().to_str().unwrap();
    let ran = run(r.path(), &["--lay", to, "--plugin", "developer"]);
    assert_eq!(ran.code, 1, "laid {}", ran.out);
    assert_eq!(
        ran.err,
        format!(
            "{CLAUDE_CODE}: skill `d` names integrations/shared/hook.mjs, which the {DEVELOPER} tree does not hold\n"
        )
    );
    assert_eq!(fs::read_dir(to).unwrap().count(), 0, "nothing laid");
    lay_review(r.path(), into.path()).unwrap();
}

#[test]
fn only_the_named_scripts_a_tree_lacks_are_refused_each_with_its_skill() {
    let tree = dir();
    let shared = |name: &str| format!("integrations/shared/{name}.mjs");
    put(tree.path(), &shared("held"), "");
    let (one, two) = (shared("one"), shared("two"));
    let text = format!("node {} then {two} and {one}", shared("held"));
    put(tree.path(), "skills/a/more/topic.md", &text);
    put(tree.path(), "skills/b/SKILL.md", &two);
    let lacks = |skill: &str, script: &str| {
        format!("skill `{skill}` names {script}, which the {DEVELOPER} tree does not hold")
    };
    assert_eq!(
        holds_named_scripts(tree.path()).unwrap_err(),
        [lacks("a", &one), lacks("a", &two), lacks("b", &two)].join("; ")
    );
    put(tree.path(), &one, "");
    put(tree.path(), &two, "");
    assert_eq!(holds_named_scripts(tree.path()), Ok(()));
}

#[test]
fn the_launcher_and_a_shell_script_are_refused_under_their_own_names_alone() {
    let (launcher, shell) = ("bin/craft", "integrations/shared/run-it.sh");
    for (text, named) in [
        ("bin/craft", launcher),
        ("sh \"$ROOT/bin/craft\" review", launcher),
        ("run `./bin/craft`", launcher),
        ("bin/crafty, then\nbin/craft.", launcher),
        ("Run bin/craft. Then stop.", launcher),
        ("sh <root>/integrations/shared/run-it.sh --all", shell),
        ("See integrations/shared/run-it.sh.", shell),
        ("bin/crafty my-bin/craft .bin/craft xbin/craft", ""),
        ("bin/craft-cli bin/craft.exe bin/craft_x bin/craft/src", ""),
        ("integrations/shared/foo.shx integrations/shared/.sh", ""),
        ("xintegrations/shared/foo.sh other/foo.sh", ""),
    ] {
        let tree = dir();
        put(tree.path(), "skills/a/SKILL.md", text);
        let held = holds_named_scripts(tree.path());
        if named.is_empty() {
            assert_eq!(held, Ok(()), "{text}");
            continue;
        }
        let why = format!("skill `a` names {named}, which the {DEVELOPER} tree does not hold");
        assert_eq!(held, Err(why), "{text}");
        put(tree.path(), named, "");
        assert_eq!(holds_named_scripts(tree.path()), Ok(()), "{text}");
    }
}

#[test]
fn an_input_from_outside_the_checkout_refuses_the_lay() {
    let both = &["review", "developer"][..];
    let developer = &["developer"][..];
    for (input, plugins) in [
        (MARKS, both),
        (SOURCE, both),
        (DEVELOPER_README, developer),
        ("LICENSE", both),
    ] {
        let r = marked();
        let _outside = moved_out(r.path(), input);
        for plugin in plugins {
            let into = dir();
            let to = into.path().to_str().unwrap();
            let ran = run(r.path(), &["--lay", to, "--plugin", plugin]);
            assert_eq!(ran.code, 1, "{plugin}, {input}: laid {}", ran.out);
            assert!(ran.err.contains("outside the checkout"), "{}", ran.err);
            assert_eq!(fs::read_dir(to).unwrap().count(), 0, "nothing laid");
        }
    }
}

#[test]
fn a_checkout_without_a_trees_readme_or_license_lays_no_such_tree() {
    let r = marked();
    let review = |root: &Path, args: &[&str]| run(root, &[args, &["--plugin", "review"]].concat());
    retry(r.path(), REVIEW, "LICENSE", "LICENSE", review);
    let developer =
        |root: &Path, args: &[&str]| run(root, &[args, &["--plugin", "developer"]].concat());
    for (needed, laid) in [(DEVELOPER_README, "README.md"), ("LICENSE", "LICENSE")] {
        retry(r.path(), DEVELOPER, needed, laid, developer);
    }
}

#[test]
fn a_source_manifest_without_a_version_or_an_author_is_refused() {
    for (text, field) in [
        (
            r#"{"$schema": "s", "author": {}, "license": "MIT"}"#,
            "version",
        ),
        (
            r#"{"$schema": "s", "version": "1.2.3", "license": "MIT"}"#,
            "author",
        ),
    ] {
        let r = marked();
        put(r.path(), SOURCE, text);
        let err = lay_developer(r.path(), dir().path()).unwrap_err();
        assert!(err.contains(&format!("no `{field}`")), "{err}");
    }
}

#[test]
fn the_command_lays_each_plugin_under_its_own_name() {
    let r = marked();
    let into = dir();
    let to = into.path().to_str().unwrap();
    for (args, name) in [
        (["--lay", to, "--plugin", "review"], REVIEW),
        (["--plugin", "developer", "--lay", to], DEVELOPER),
    ] {
        let ran = run(r.path(), &args);
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert_eq!(ran.out, format!("{}\n", into.path().join(name).display()));
    }
    assert_eq!(
        skills_in(&into.path().join(REVIEW)),
        ["a", "craft"].map(str::to_owned).into()
    );
    let commit = ["--branch", "b", "--message", "m", "--plugin"];
    for (bad, with) in [
        (vec!["--lay", to, "--plugin", "craft"], ""),
        (vec!["--lay", to, "--plugin"], ""),
        ([&commit[..], &["both"]].concat(), " with --branch"),
        ([&commit[..], &["craft"]].concat(), " with --branch"),
    ] {
        let ran = run(r.path(), &bad);
        assert_eq!(ran.code, 1, "{bad:?}: {}", ran.out);
        assert_eq!(
            ran.err,
            format!("{CLAUDE_CODE}: --plugin takes review or developer{with}\n")
        );
    }
    assert_eq!(git(r.path(), &["branch", "--list", "b"]), "", "no branch");
}

#[test]
fn a_repeated_plugin_or_one_without_lay_is_refused_and_lays_nothing() {
    let r = marked();
    let into = dir();
    let to = into.path().to_str().unwrap();
    for bad in [
        &["--lay", to, "--plugin", "review", "--plugin", "developer"][..],
        &["--plugin", "review", "--plugin", "review", "--lay", to],
        &["--plugin", "review"],
        &["--plugin", "developer"],
    ] {
        let ran = run(r.path(), bad);
        // A lay prints its root, wherever it is: without `--lay` there is no directory to look in.
        assert_eq!((ran.code, ran.out.as_str()), (1, ""), "{bad:?}");
        assert!(
            ran.err.starts_with(&format!("{CLAUDE_CODE}: usage: ")),
            "{bad:?}: {}",
            ran.err
        );
        assert_eq!(
            fs::read_dir(into.path()).unwrap().count(),
            0,
            "{bad:?}: nothing laid"
        );
    }
}
