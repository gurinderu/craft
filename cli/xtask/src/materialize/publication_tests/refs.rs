//! The steps that read real refs: the fetch before the commit, and what each job refuses to push. git, tar and jq are
//! the machine's; only the plugin validator is replaced.
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;

use super::super::opencode::PACKAGE_NAME;
use super::wiring::given;
use super::{CLAUDE_CODE, GUARD, MANIFEST, OPENCODE, body, workflow};
use crate::exe::write_executable;
use crate::scratch::{commit_all, dir, git, put};

const REVIEW: &str = "refs/heads/claude-code-review";
const DEVELOPER: &str = "refs/heads/claude-code-developer";
/// What the guard steps hand on under `craft-review`.
const TREES: &[(&str, &str)] = &[(
    "TREES",
    "craft-review=claude-code-review craft-developer=claude-code-developer",
)];
const PACKAGES: &[(&str, &str)] = &[("NAME", "craft-review"), ("TAG", "opencode-v1.2.3")];

/// `reference` of the repository `root` at a commit that holds `files` and, when `linked`, a symlink.
fn commit(root: &Path, reference: &str, files: &[(&str, &str)], linked: bool) {
    let tree = dir();
    for (rel, text) in files {
        put(tree.path(), rel, text);
    }
    if linked {
        symlink("absent", tree.path().join("link")).unwrap();
    }
    commit_all(tree.path());
    let from = tree.path().to_str().unwrap();
    git(root, &["fetch", "-q", from, &format!("+HEAD:{reference}")]);
}

/// The step `name` of the job of `plugin`, run in `root` with what the workflow gives it and `env`: whether it passed,
/// and what it said. The plugin validator only asks that the manifest it is given is there.
fn step(plugin: &str, name: &str, root: &Path, env: &[(&str, &str)]) -> (bool, String) {
    let runner = dir();
    write_executable(&runner.path().join("npx"), "#!/bin/sh\n[ -f \"$5\" ]\n").unwrap();
    let workflow = workflow(plugin);
    let own = [runner.path().to_owned()];
    let path = std::env::var_os("PATH").unwrap();
    let ran = Command::new("bash")
        .args(["-e", "-c", &body(&workflow, name)])
        .current_dir(root)
        .env(
            "PATH",
            std::env::join_paths(own.into_iter().chain(std::env::split_paths(&path))).unwrap(),
        )
        .env("RUNNER_TEMP", runner.path())
        .envs(given(&workflow, name))
        .envs(env.iter().copied())
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&ran.stdout).trim().to_owned();
    (ran.status.success(), said)
}

#[test]
fn a_published_head_is_fetched_and_a_branch_that_only_ends_in_its_name_is_not() {
    let (origin, checkout) = (dir(), dir());
    git(origin.path(), &["init", "-q", "--bare"]);
    commit(origin.path(), REVIEW, &[("a", "")], false);
    let near = "refs/heads/feat/claude-code-developer";
    commit(origin.path(), near, &[("b", "")], false);
    let root = checkout.path();
    git(root, &["init", "-q"]);
    let at = origin.path().to_str().unwrap();
    git(root, &["remote", "add", "origin", at]);
    assert_eq!(
        step("claude-code", "fetch the branch heads", root, TREES),
        (
            true,
            "no claude-code-developer yet: its first commit has no parent".to_owned()
        )
    );
    assert_eq!(
        git(
            root,
            &[
                "for-each-ref",
                "--format=%(objectname) %(refname)",
                "refs/heads"
            ]
        ),
        format!("{} {REVIEW}", git(origin.path(), &["rev-parse", REVIEW]))
    );
}

#[test]
fn claude_codes_two_plugins_are_pushed_only_under_their_names_at_the_tags_version() {
    let repo = dir();
    let root = repo.path();
    git(root, &["init", "-q"]);
    let holds = |reference, name, version, linked| {
        let json = format!("{{\"name\":\"{name}\",\"version\":\"{version}\"}}");
        let files = [(".claude-plugin/plugin.json", json.as_str())];
        commit(root, reference, &files, linked);
        step("claude-code", "validate the committed trees", root, TREES)
    };
    holds(REVIEW, "craft-review", "1.2.3", false);
    let sound = holds(DEVELOPER, "craft-developer", "1.2.3", false);
    assert_eq!(sound, (true, String::new()));
    let other = "::error::claude-code-developer does not hold craft-developer at 1.2.3";
    for (name, version, linked, said) in [
        ("craft-review", "1.2.3", false, other),
        ("craft-developer", "1.2.2", false, other),
        ("craft-developer", "1.2.3", true, "::error::symlinks"),
    ] {
        let (passed, why) = holds(DEVELOPER, name, version, linked);
        assert!(!passed && why.starts_with(said), "{name} {version}: {why}");
    }
}

#[test]
fn under_craft_claude_codes_delivery_is_pushed_only_with_its_manifest_and_no_symlink() {
    let repo = dir();
    let root = repo.path();
    git(root, &["init", "-q"]);
    let holds = |file, linked| {
        let branch = "refs/heads/claude-code-plugin";
        commit(root, branch, &[(file, "{}")], linked);
        let trees = [("TREES", "craft=claude-code-plugin")];
        step("claude-code", "validate the committed trees", root, &trees)
    };
    let own = ".claude-plugin/plugin.json";
    assert_eq!(holds(own, false), (true, String::new()));
    assert_eq!(holds("plugin.json", false), (false, String::new()));
    let (passed, why) = holds(own, true);
    assert!(!passed && why.starts_with("::error::symlinks"), "{why}");
}

/// A package.json of OpenCode's at the tag's version, unless what else it `says` gives another.
fn package(name: &str, says: &str) -> String {
    format!(
        "{{\"name\":\"{name}\",\"version\":\"1.2.3\",\"exports\":{{\"./server\":\"./a\"}}{says}}}"
    )
}

#[test]
fn under_craft_opencodes_one_package_is_pushed_only_whole_and_at_the_tags_version() {
    let repo = dir();
    let root = repo.path();
    git(root, &["init", "-q"]);
    let holds = |says: &str, entry, linked| {
        let files = [("package.json", &*package(PACKAGE_NAME, says)), (entry, "")];
        commit(root, "refs/tags/opencode-v1.2.3", &files, linked);
        let env = [("NAME", "craft"), ("TAG", "opencode-v1.2.3")];
        step("opencode", "validate the committed tree", root, &env)
    };
    assert_eq!(holds("", "a", false), (true, "true".to_owned()));
    let at = |version| {
        format!("::error::the package 'craft-opencode' is at version '{version}', not '1.2.3'")
    };
    let link = "::error::symlinks in the materialized tree:";
    for (says, entry, linked, said) in [
        (",\"version\":\"1.2.2\"", "a", false, &*at("1.2.2")),
        (",\"version\":null", "a", false, &*at("null")),
        (",\"scripts\":{}", "a", false, "false"),
        (",\"exports\":null", "a", false, "false"),
        ("", "b", false, "::error::no ./a"),
        ("", "a", true, link),
    ] {
        let (passed, why) = holds(says, entry, linked);
        assert!(!passed && why.contains(said), "{said}: {why}");
    }
}

#[test]
fn opencodes_commit_is_pushed_only_with_its_two_packages_and_nothing_beside_them() {
    let repo = dir();
    let root = repo.path();
    git(root, &["init", "-q"]);
    // The developer package's name, what else each package.json says, and the one file more in the tree.
    let holds = |name: &str, [review, developer]: [&str; 2], more: &str, linked| {
        let files = [
            ("craft-review/package.json", &*package(PACKAGE_NAME, review)),
            ("craft-review/a", ""),
            ("craft-developer/package.json", &*package(name, developer)),
            ("craft-developer/b", ""),
            (more, ""),
        ];
        commit(root, "refs/tags/opencode-v1.2.3", &files, linked);
        step("opencode", "validate the committed tree", root, PACKAGES)
    };
    let (own, entry) = ("craft-opencode-developer", "craft-developer/a");
    assert_eq!(
        holds(own, ["", ""], entry, false),
        (true, "true\ntrue".to_owned())
    );
    for (name, says, more, linked, said) in [
        (
            PACKAGE_NAME,
            ["", ""],
            entry,
            false,
            "craft-developer holds the package 'craft-opencode', not craft-opencode-developer",
        ),
        (
            own,
            [",\"version\":\"1.2.2\"", ""],
            entry,
            false,
            "::error::the package 'craft-opencode' is at version '1.2.2', not '1.2.3'",
        ),
        (
            own,
            ["", ",\"version\":\"1.2.2\""],
            entry,
            false,
            "::error::the package 'craft-opencode-developer' is at version '1.2.2', not '1.2.3'",
        ),
        (own, ["", ",\"scripts\":{}"], entry, false, "false"),
        (own, ["", ""], "craft-developer/c", false, "::error::no ./a"),
        (
            own,
            ["", ""],
            "package.json",
            false,
            "::error::the commit's root holds: craft-developer craft-review package.json",
        ),
        (
            own,
            ["", ""],
            entry,
            true,
            "::error::symlinks in the materialized tree:",
        ),
    ] {
        let (passed, why) = holds(name, says, more, linked);
        assert!(!passed && why.contains(said), "{said}: {why}");
    }
}

fn manifest(name: &str, version: &str) -> String {
    format!("{{\"name\":\"{name}\",\"version\":\"{version}\"}}")
}

/// The guard of `plugin` asked for `reference` once `tag` is set at a new commit of `root`, a repository that is its own
/// origin, with `file` in it: whether it passed, and what it said and handed on.
fn guard(
    root: &Path,
    plugin: &str,
    file: (&str, &str),
    tag: &str,
    reference: &str,
) -> (bool, String) {
    let handed = dir();
    let handed = handed.path().join("env");
    put(root, file.0, file.1);
    commit_all(root);
    git(root, &["config", "remote.origin.url", "."]);
    git(root, &["tag", "-f", tag]);
    fs::write(&handed, "").unwrap();
    let env = [("REF", reference), ("GITHUB_ENV", handed.to_str().unwrap())];
    let (passed, said) = step(plugin, GUARD, root, &env);
    let handed = fs::read_to_string(&handed).unwrap();
    (passed, [said, handed].concat())
}

#[test]
fn a_tag_whose_manifest_is_at_another_version_is_refused() {
    for ([plugin, _, materializer, _], file, key, says) in [
        (CLAUDE_CODE, MANIFEST, "version", "plugin.json"),
        (OPENCODE, ".release-please-manifest.json", ".", "manifest"),
    ] {
        let repo = dir();
        put(repo.path(), materializer, "");
        put(repo.path(), MANIFEST, &manifest("craft", "1.2.3"));
        let at = |version| {
            let holds = format!("{{\"name\":\"craft\",\"{key}\":\"{version}\"}}");
            guard(repo.path(), plugin, (file, &holds), "v1.2.3", "v1.2.3")
        };
        assert!(at("1.2.3").0, "{plugin}");
        let why = format!("::error::tag 'v1.2.3' carries {says} version '1.2.2', not '1.2.3'");
        let (passed, said) = at("1.2.2");
        assert!(!passed && said.starts_with(&why), "{said}");
    }
}

#[test]
fn codexs_guard_takes_a_release_tag_on_origin_at_this_commit_and_at_its_version() {
    let bare = dir();
    let none = format!("::error::tag 'v1.2.3' has no {MANIFEST}");
    let without = guard(bare.path(), "codex", ("a", ""), "v1.2.3", "v1.2.3");
    assert_eq!(without, (false, none));
    let repo = dir();
    let guard = |name, version, tag, reference| {
        let holds = manifest(name, version);
        guard(repo.path(), "codex", (MANIFEST, &holds), tag, reference)
    };
    let two = "NAME=craft-review\nTAG=codex-v1.2.3\n".to_owned();
    assert_eq!(
        guard("craft-review", "1.2.3", "v1.2.3", "v1.2.3"),
        (true, two)
    );
    let none = "tag 'v1.2.3' names the plugin 'craft': nothing to publish for Codex".to_owned();
    assert_eq!(guard("craft", "1.2.3", "v1.2.3", "v1.2.3"), (true, none));
    let other = "::error::tag 'v1.2.3' carries plugin.json version '1.2.2', not '1.2.3'";
    for (version, tag, reference, why) in [
        ("1.2.2", "v1.2.3", "v1.2.3", other),
        (
            "1.2.3",
            "v1.2.3-rc",
            "v1.2.3-rc",
            "::error::ref 'v1.2.3-rc' is not",
        ),
        (
            "1.2.3",
            "v1.2.3",
            "v1.2.4",
            "::error::no tag 'v1.2.4' on origin",
        ),
        ("1.2.3 ", "later", "v1.2.3", "::error::tag 'v1.2.3' ("),
    ] {
        let (passed, said) = guard("craft-review", version, tag, reference);
        assert!(!passed && said.starts_with(why), "{why}: {said}");
    }
}

const FETCH: &str = "fetch the branch head and the package tag";

#[test]
fn a_published_head_and_tag_are_fetched_and_a_head_newer_than_the_tag_is_refused() {
    let codex = "fetch the branch head and the tag";
    // The file that gives the version of the branch's head.
    for (plugin, name, file) in [
        ("codex", codex, "craft-review/.codex-plugin/plugin.json"),
        ("opencode", FETCH, "package.json"),
        ("opencode", FETCH, "craft-review/package.json"),
    ] {
        let (origin, checkout) = (dir(), dir());
        let (from, root) = (origin.path(), checkout.path());
        git(from, &["init", "-q", "--bare"]);
        git(root, &["init", "-q"]);
        let at = |url| git(root, &["config", "remote.origin.url", url]);
        at(from.to_str().unwrap());
        let tag = format!("{plugin}-v1.2.3");
        let fetch = || step(plugin, name, root, &[("TAG", &tag)]);
        let branch = format!("refs/heads/{plugin}-plugin");
        let near = format!("refs/heads/feat/{plugin}-plugin");
        commit(from, &near, &[("b", "")], false);
        let none = format!("no {plugin}-plugin yet: its first commit has no parent");
        assert_eq!(fetch(), (true, none));
        git(from, &["update-ref", "-d", &near]);
        let head = |version| {
            let says = manifest("craft-review", version);
            commit(from, &branch, &[(file, &says)], false);
        };
        commit(from, &format!("refs/tags/{tag}"), &[("a", "")], false);
        // The newest release run again finds the head at its own version.
        for version in ["1.2.2", "1.2.3"] {
            head(version);
            assert_eq!(fetch(), (true, String::new()), "{file} {version}");
            assert_eq!(git(root, &["show-ref"]), git(from, &["show-ref"]));
            git(root, &["update-ref", "-d", &branch]);
        }
        head("1.10.0");
        let newer = format!(
            "::error::{plugin}-plugin is already at 1.10.0, newer than {tag}: nothing is published"
        );
        assert_eq!(fetch(), (false, newer));
        // A remote that cannot be asked is not one with no branch.
        at("absent");
        assert_eq!(fetch(), (false, String::new()));
    }
}

#[test]
fn an_opencode_head_whose_version_cannot_be_read_is_refused() {
    let (origin, checkout) = (dir(), dir());
    let (from, root) = (origin.path(), checkout.path());
    git(from, &["init", "-q", "--bare"]);
    git(root, &["init", "-q"]);
    let at = from.to_str().unwrap();
    git(root, &["config", "remote.origin.url", at]);
    for (file, text, read) in [
        ("a", "", ""),
        ("package.json", "not JSON", ""),
        ("package.json", "{}", "null"),
        ("craft-review/package.json", "{\"version\":\"1\"}", "1"),
    ] {
        commit(from, "refs/heads/opencode-plugin", &[(file, text)], false);
        let why = format!(
            "::error::the head of opencode-plugin gives no version X.Y.Z in a package.json but '{read}': nothing is published"
        );
        let env = [("TAG", "opencode-v1.2.3")];
        assert_eq!(step("opencode", FETCH, root, &env), (false, why));
        git(root, &["update-ref", "-d", "refs/heads/opencode-plugin"]);
    }
}

#[test]
fn codexs_commit_is_pushed_only_with_its_two_plugins_under_their_names_at_the_tags_version() {
    let repo = dir();
    let root = repo.path();
    git(root, &["init", "-q"]);
    // The `<name> <version>` of each manifest, and the one file more in the tree.
    let holds = |plugins: [&str; 2], more, linked| {
        let [review, developer] = plugins.map(|says| {
            let (name, version) = says.split_once(' ').unwrap();
            manifest(name, version)
        });
        let files = [
            ("craft-review/.codex-plugin/plugin.json", &*review),
            ("craft-developer/.codex-plugin/plugin.json", &*developer),
            (more, ""),
        ];
        commit(root, "refs/tags/codex-v1.2.3", &files, linked);
        let tag = [("TAG", "codex-v1.2.3")];
        step("codex", "validate the committed tree", root, &tag)
    };
    let (own, more) = (
        ["craft-review 1.2.3", "craft-developer 1.2.3"],
        "craft-review/a",
    );
    assert_eq!(holds(own, more, false), (true, String::new()));
    let refused = |(passed, said): (bool, String), why: &str| {
        assert!(!passed && said.contains(why), "{why}: {said}");
    };
    refused(holds(own, more, true), "link\n::error::not a regular file");
    refused(
        holds(own, "a", false),
        "::error::the commit's root holds: a craft-developer craft-review",
    );
    for (at, says) in [
        (0, "craft 1.2.3"),
        (0, "craft-review 1.2.2"),
        (1, "craft-review 1.2.3"),
        (1, "craft-developer 1.2.2"),
    ] {
        let mut plugins = own;
        plugins[at] = says;
        let why = format!("says '{says}', not '{}'", own[at]);
        refused(holds(plugins, more, false), &why);
    }
}
