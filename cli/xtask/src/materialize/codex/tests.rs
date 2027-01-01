use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::process::{Command, Output};

use craft_review::prompts::skills::{named_skills, rel};
use craft_review::prompts::{holds_skills, plugin_path, plugin_root_at};
use serde_json::Value;

use super::super::output_tests::{RULE, files_in, linked, moved_out, retry, snapshot};
use super::super::{CODEX, run_codex};
use super::{lay_developer, lay_review};
use crate::plugins::{DEVELOPER, REVIEW};
use crate::scratch::{self, Ran, commit_all, dir, git, put};
use crate::skills::deliveries::{MARKS, named_in_string, skill_files};
use crate::skills::{CODEX_MANIFEST as MANIFEST, DEVELOPER_README, inventory};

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

/// A committed checkout with one skill under each mark, the one under both with an executable file, the developer one
/// with an executable file and reaching a file through a link; one file at each place the review tree is laid from, and
/// beside them a schema, a module no skill names and a test, which it leaves out.
pub(in crate::materialize) fn checkout() -> tempfile::TempDir {
    let d = dir();
    for (rel, text) in [
        (
            MARKS,
            r#"{"review": ["craft"], "both": ["a"], "developer": ["d"]}"#,
        ),
        ("skills/a/SKILL.md", "a"),
        ("skills/a/run.sh", "#!/bin/sh\n"),
        ("skills/craft/SKILL.md", "switch"),
        ("skills/craft/codex.md", "codex body"),
        ("skills/d/SKILL.md", "d"),
        ("skills/d/run.sh", "#!/bin/sh\n"),
        (
            MANIFEST,
            r#"{"name": "craft", "version": "1.2.3", "description": "whole", "author": {"name": "n"}, "license": "MIT", "skills": "./skills/", "hooks": "h", "interface": {}}"#,
        ),
        ("README.md", "readme"),
        (".gitattributes", RULE),
        ("LICENSE", "license"),
        (DEVELOPER_README, "developer readme"),
        ("bin/craft", "#!/bin/sh\n"),
        ("content/profiles/rust.json", "{}"),
        ("content/prompts/p.md", "p"),
        ("content/schemas/s.json", "{}"),
        (
            "integrations/claude-code/.claude-plugin/plugin.json",
            r#"{"version": "1.2.3"}"#,
        ),
        ("integrations/claude-code/agents/r.md", "r"),
        ("integrations/claude-code/hooks/hooks.json", "{}"),
        ("integrations/shared/craft-cli.sh", "# cli"),
        ("integrations/shared/lib.mjs", ""),
        ("integrations/shared/other.mjs", ""),
        ("integrations/shared/tool.mjs", "import './lib.mjs'\n"),
        ("integrations/shared/tool.test.mjs", ""),
    ] {
        put(d.path(), rel, text);
    }
    for run in ["skills/a/run.sh", "skills/d/run.sh"] {
        fs::set_permissions(d.path().join(run), fs::Permissions::from_mode(0o755)).unwrap();
    }
    symlink("../../README.md", d.path().join("skills/d/more.md")).unwrap();
    commit_all(d.path());
    d
}

/// The skill under both names a module, which the review tree is laid with.
fn name_a_module(root: &Path) {
    put(
        root,
        "skills/a/SKILL.md",
        "node integrations/shared/tool.mjs",
    );
}

/// `tree` holds the skills `root` marks `group` or `both`, each as `root` has it, executable bits included; the entry
/// skill, in whichever tree, is Codex's body alone.
fn holds_the_skills_of(root: &Path, tree: &Path, group: &str) {
    let marks = json(&root.join(MARKS));
    let names = [group, "both"].map(|g| marks[g].as_array().unwrap().clone());
    let names = names.concat();
    let mut marked: Vec<&str> = names.iter().map(|n| n.as_str().unwrap()).collect();
    marked.sort_unstable();
    let laid = super::super::inputs::names(&tree.join("skills")).unwrap();
    assert_eq!(laid, marked, "{group}");
    for skill in marked {
        let of = |at: &Path| files_in(&at.join("skills").join(skill));
        let mut source = of(root);
        if skill == "craft" {
            source.retain(|(file, ..)| file == "codex.md");
            "SKILL.md".clone_into(&mut source[0].0);
        }
        assert!(of(tree) == source, "{group}: {skill} is the checkout's own");
    }
    for (path, _) in snapshot(tree) {
        assert!(!tree.join(&path).is_symlink(), "{path}");
    }
}

#[test]
fn each_tree_holds_exactly_the_skills_its_marks_give_it() {
    let r = checkout();
    // The fixture beside this checkout: none of this checkout's skill files is executable.
    for root in [&crate::root(), r.path()] {
        let into = dir();
        let review = lay_review(root, into.path()).unwrap();
        holds_the_skills_of(root, &review, "review");
        let developer = lay_developer(root, into.path()).unwrap();
        holds_the_skills_of(root, &developer, "developer");
    }
}

#[test]
fn the_review_tree_holds_nothing_beside_what_it_is_laid_from() {
    let (r, into) = (checkout(), dir());
    name_a_module(r.path());
    let laid = [
        MANIFEST,
        ".gitattributes",
        "LICENSE",
        "README.md",
        "bin/craft",
        "content/profiles/rust.json",
        "content/prompts/p.md",
        "integrations/claude-code/.claude-plugin/plugin.json",
        "integrations/claude-code/agents/r.md",
        "integrations/claude-code/hooks/hooks.json",
        "integrations/shared/craft-cli.sh",
        "integrations/shared/lib.mjs",
        "integrations/shared/tool.mjs",
        "skills/a/SKILL.md",
        "skills/a/run.sh",
        "skills/craft/SKILL.md",
    ];
    let tree = lay_review(r.path(), into.path()).unwrap();
    assert_eq!(files(&tree), laid);
    assert_eq!(text(&tree.join("README.md")), "readme");
    assert_eq!(text(&tree.join("LICENSE")), "license");
}

#[test]
fn the_review_manifest_and_every_path_it_and_its_hooks_name_are_there() {
    let (root, into) = (crate::root(), dir());
    let tree = lay_review(&root, into.path()).unwrap();
    assert_eq!(text(&tree.join(MANIFEST)), text(&root.join(MANIFEST)));
    let manifest = json(&tree.join(MANIFEST));
    assert!(tree.join(manifest["skills"].as_str().unwrap()).is_dir());
    let hooks = text(&tree.join(manifest["hooks"].as_str().unwrap()));
    let named = regex::Regex::new(r"\$\{CLAUDE_PLUGIN_ROOT\}/([\w./-]+)").unwrap();
    let scripts: BTreeSet<&str> = named
        .captures_iter(&hooks)
        .map(|c| c.get(1).unwrap().as_str())
        .collect();
    assert!(scripts.len() >= 3, "{scripts:?}");
    for script in scripts {
        assert!(tree.join(script).is_file(), "{script} is not in the tree");
    }
}

/// `args` run in `cwd` with `input` on stdin and only PATH and `env` set.
fn ran(args: &[&str], cwd: &Path, env: &[(&str, &Path)], input: &str) -> Output {
    put(cwd, "input.json", input);
    Command::new(args[0])
        .args(&args[1..])
        .current_dir(cwd)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap())
        .envs(env.iter().copied())
        .stdin(fs::File::open(cwd.join("input.json")).unwrap())
        .output()
        .unwrap()
}

/// With no binary in HOME each hook script sources all it has, and says the binary is absent; no such hook but the
/// session's start downloads one, and that hook is not run here.
#[test]
fn the_trees_scripts_run_from_it() {
    let (into, repo) = (dir(), dir());
    let tree = lay_review(&crate::root(), into.path()).unwrap();
    put(
        repo.path(),
        "AGENTS.md",
        "Before a pull request: a code review.",
    );
    commit_all(repo.path());
    let shared = |script: &str| {
        let at = tree.join("integrations/shared").join(script);
        at.to_str().unwrap().to_owned()
    };
    let home = [("HOME", repo.path())];
    let reply = r#"{"session_id": "s", "cwd": ".", "command": "gh pr comment 1"}"#;
    let opened = r#"{"command": "gh pr create", "out": "https://github.com/o/r/pull/1"}"#;
    for (script, hook, input) in [
        ("craft-hook.sh", "user-prompt", "{}"),
        ("pr-reply-hook.sh", "", reply),
        ("pr-opened-hook.sh", "", opened),
    ] {
        let ran = ran(&["sh", &shared(script), hook], repo.path(), &home, input);
        let said = format!("{ran:?}");
        assert!(ran.status.success(), "{script}: {said}");
        assert!(said.contains("is not on this machine yet"), "{said}");
        assert!(!said.contains("No such file"), "{script}: {said}");
    }
    let node = ran(&["node", &shared("craft-bin.mjs")], repo.path(), &home, "");
    let said = String::from_utf8(node.stderr).unwrap();
    assert!(said.contains("usage: craft-bin ensure"), "{said}");

    put(repo.path(), "bin", "#!/bin/sh\nprintf %s \"$CRAFT_ROOT\"\n");
    let bin = repo.path().join("bin");
    fs::set_permissions(&bin, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let craft = tree.join("bin/craft");
    let env = [("CRAFT_BIN", bin.as_path())];
    let ran = ran(&[craft.to_str().unwrap(), "review"], repo.path(), &env, "");
    assert_eq!(
        String::from_utf8(ran.stdout).unwrap(),
        tree.canonicalize().unwrap().display().to_string(),
        "bin/craft hands the binary the tree as its root"
    );
}

#[test]
fn the_binary_takes_the_review_tree_for_its_root() {
    let (checkout, into) = (crate::root(), dir());
    let tree = lay_review(&checkout, into.path()).unwrap();
    let root = plugin_root_at(&tree).expect("a plugin root");
    assert!(holds_skills(&root));
    let agents = "integrations/claude-code/agents";
    assert_eq!(plugin_path(&root, "agents"), tree.join(agents));
    assert_eq!(files(&tree.join(agents)), files(&checkout.join(agents)));
}

/// Every file the review's, the triage's and the audit's prompts name in the checkout at `root`: a profile names files
/// only by path.
pub(in crate::materialize) fn prompts_name(root: &Path) -> BTreeSet<String> {
    let skills = inventory::skills(&root.join("skills")).unwrap();
    let mut named: BTreeSet<String> = named_skills().unwrap().iter().map(|n| rel(n)).collect();
    for (of, whole) in [("content/prompts", true), ("content/profiles", false)] {
        for file in files(&root.join(of)) {
            let text = text(&root.join(of).join(file));
            named.extend(skill_files(&text, &skills).iter().map(|f| rel(f)));
            if whole {
                named.extend(named_in_string(&text, &skills).iter().map(|n| rel(n)));
            }
        }
    }
    named
}

#[test]
fn every_file_a_prompt_or_a_skill_names_is_in_the_review_tree() {
    let (root, into) = (crate::root(), dir());
    let tree = lay_review(&root, into.path()).unwrap();
    let mut named = prompts_name(&root);
    // What a carried skill sends the session to in `content/`.
    let content = regex::Regex::new(r"content/[\w./-]+\.(?:md|json)").unwrap();
    for file in files(&tree.join("skills")) {
        let text = text(&tree.join("skills").join(file));
        named.extend(content.find_iter(&text).map(|m| m.as_str().to_owned()));
    }
    for known in [
        "skills/rust-review/unsafe.md",
        "skills/review-rules/SKILL.md",
        "content/prompts/triage-gather-pr.md",
        "content/profiles/rust.json",
    ] {
        assert!(named.contains(known), "{known} is not among {named:?}");
    }
    let absent: Vec<_> = named.iter().filter(|f| !tree.join(f).is_file()).collect();
    assert!(absent.is_empty(), "named and not in the tree: {absent:?}");
}

#[test]
fn the_review_tree_holds_nothing_a_session_would_wrongly_list() {
    let into = dir();
    let tree = lay_review(&crate::root(), into.path()).unwrap();
    let names = |at: &str| super::super::inputs::names(&tree.join(at)).unwrap();
    let top = ".codex-plugin .gitattributes LICENSE README.md bin content integrations skills";
    assert_eq!(names("").join(" "), top);
    assert_eq!(names("integrations"), ["claude-code", "shared"]);
    let claude = [".claude-plugin", "agents", "hooks"];
    assert_eq!(names("integrations/claude-code"), claude);
    for file in files(&tree) {
        let skill = file.ends_with("SKILL.md") && !file.starts_with("skills/");
        assert!(!skill && !file.contains(".test."), "{file}");
    }
}

#[test]
fn the_developer_tree_is_skills_a_manifest_a_readme_and_the_license() {
    let (r, into) = (checkout(), dir());
    let tree = lay_developer(r.path(), into.path()).unwrap();
    let laid = [
        MANIFEST,
        ".gitattributes",
        "LICENSE",
        "README.md",
        "skills/a/SKILL.md",
        "skills/a/run.sh",
        "skills/d/SKILL.md",
        "skills/d/more.md",
        "skills/d/run.sh",
    ];
    assert_eq!(files(&tree), laid);
    assert_eq!(text(&tree.join("README.md")), "developer readme");
    assert_eq!(text(&tree.join("LICENSE")), "license");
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

#[test]
fn the_developer_manifest_names_the_skills_directory_of_its_own_tree() {
    let r = checkout();
    let shared = r#""version": "1.2.3", "author": {}, "license": "MIT""#;
    for skills in [r#", "skills": "./elsewhere/""#, ""] {
        put(r.path(), MANIFEST, &format!("{{{shared}{skills}}}"));
        let into = dir();
        let tree = lay_developer(r.path(), into.path()).unwrap();
        assert_eq!(json(&tree.join(MANIFEST))["skills"], "./skills/");
        assert!(tree.join("./skills/").is_dir());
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
    let both = &["review", "developer"][..];
    let review = &["review"][..];
    let developer = &["developer"][..];
    for (input, plugins) in [
        (MARKS, both),
        (MANIFEST, both),
        ("skills/a/SKILL.md", both),
        ("skills/craft/codex.md", review),
        ("bin/craft", review),
        ("README.md", review),
        ("LICENSE", both),
        (DEVELOPER_README, developer),
        ("integrations/claude-code/hooks/hooks.json", review),
        ("integrations/shared/craft-cli.sh", review),
    ] {
        let r = checkout();
        let _outside = moved_out(r.path(), input);
        for plugin in plugins {
            refused(r.path(), plugin, "outside the checkout");
        }
    }
}

#[test]
fn a_skill_without_a_mark_refuses_the_lay() {
    let r = checkout();
    put(r.path(), "skills/new/SKILL.md", "new");
    for plugin in ["review", "developer"] {
        refused(r.path(), plugin, "skill `new` carries no delivery mark");
    }
}

#[test]
fn a_script_a_developer_skill_names_and_the_tree_lacks_refuses_the_lay() {
    let r = checkout();
    name_a_module(r.path());
    refused(
        r.path(),
        "developer",
        "skill `a` names integrations/shared/tool.mjs, which the craft-developer tree does not hold\n",
    );
}

#[test]
fn only_a_lay_of_a_named_plugin_or_a_commit_of_both_is_taken() {
    let (r, into) = (checkout(), dir());
    let to = into.path().to_str().unwrap();
    let refs = git(r.path(), &["for-each-ref"]);
    let usage = format!(
        "{CODEX}: usage: {CODEX} --branch <name> --message <text> --plugin both   (or {CODEX} --lay <dir> --plugin review|developer)\n"
    );
    let named = format!("{CODEX}: --plugin takes review or developer\n");
    let committed = format!("{CODEX}: --plugin takes both with --branch\n");
    for (bad, why) in [
        (&[][..], &usage),
        (&["--lay", to], &usage),
        (&["--branch", "b", "--message", "m"], &usage),
        (&["--plugin", "review"], &usage),
        (&["--lay", to, "--plugin"], &named),
        (&["--lay", to, "--plugin", "craft"], &named),
        (&["--lay", to, "--plugin", "both"], &named),
        (&["--lay", "", "--plugin", "review"], &usage),
        (
            &["--branch", "b", "--message", "m", "--plugin", "review"],
            &committed,
        ),
        (&["--lay", to, "--plugin", "both", "--branch", "b"], &usage),
        // `--branch` as a value is no option.
        (&["--lay", "--branch", "--plugin", "craft"], &named),
        (&["--message", "--branch", "--plugin", "review"], &usage),
    ] {
        let ran = run(r.path(), bad);
        assert_eq!(ran.code, 1, "{bad:?}: {}", ran.out);
        assert_eq!(&ran.err, why, "{bad:?}");
    }
    assert_eq!(fs::read_dir(to).unwrap().count(), 0, "nothing laid");
    for (args, name) in [
        (["--lay", to, "--plugin", "review"], REVIEW),
        (["--plugin", "developer", "--lay", to], DEVELOPER),
    ] {
        let ran = run(r.path(), &args);
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert_eq!(ran.out, format!("{}\n", into.path().join(name).display()));
        assert!(into.path().join(name).join(MANIFEST).is_file());
    }
    assert_eq!(git(r.path(), &["for-each-ref"]), refs, "no ref moved");
}

#[test]
fn a_failed_lay_leaves_nothing_and_a_linked_destination_is_refused() {
    let r = checkout();
    let review = |root: &Path, args: &[&str]| run(root, &[args, &["--plugin", "review"]].concat());
    for needed in ["bin/craft", "README.md", "LICENSE"] {
        retry(r.path(), REVIEW, needed, MANIFEST, review);
    }
    linked(r.path(), REVIEW, review);
    let developer =
        |root: &Path, args: &[&str]| run(root, &[args, &["--plugin", "developer"]].concat());
    // The first is the file the developer skill links to: the lay stops at it, one skill already copied.
    for needed in ["README.md", DEVELOPER_README, "LICENSE"] {
        retry(r.path(), DEVELOPER, needed, MANIFEST, developer);
    }
    linked(r.path(), DEVELOPER, developer);
}
