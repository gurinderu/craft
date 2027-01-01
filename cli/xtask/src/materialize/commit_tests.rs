//! The two plugins' trees committed, `--branch <name> --message <text> --plugin …`, on every host: what the commit
//! holds and its tag, and what refuses it, every ref then where it was (realm @nick/craft, nodes #924, #1112). The
//! fixtures' manifests name `craft`, as this checkout's does; [`Form::released`] renames one.

use std::fs;
use std::path::Path;

use serde_json::Value;

use super::output_tests::{files_in, moved_out};
use super::{CLAUDE_CODE, CODEX, OPENCODE, run_claude_code, run_codex, run_opencode};
use crate::checks::Run;
use crate::scratch::{self, dir, git, put};
use crate::skills::{CODEX_MANIFEST, DEVELOPER_README, MANIFEST};

const RELEASED: &str = ".release-please-manifest.json";
/// The manifests a checkout may hold, and where each gives the version.
const VERSIONED: [(&str, &str); 3] = [
    (MANIFEST, "version"),
    (CODEX_MANIFEST, "version"),
    (RELEASED, "."),
];

/// A command that commits plugins' trees, a checkout for it, what its `--plugin` takes and its tag before the version.
struct Form(
    &'static str,
    Run,
    fn() -> tempfile::TempDir,
    &'static str,
    Option<&'static str>,
);

const CLAUDE_CHECKOUT: fn() -> tempfile::TempDir = super::tests::plugins::marked;
const FORMS: [Form; 4] = [
    Form(
        CLAUDE_CODE,
        run_claude_code,
        CLAUDE_CHECKOUT,
        "review",
        None,
    ),
    Form(
        CLAUDE_CODE,
        run_claude_code,
        CLAUDE_CHECKOUT,
        "developer",
        None,
    ),
    Form(
        CODEX,
        run_codex,
        super::codex::tests::checkout,
        "both",
        Some("codex-v"),
    ),
    Form(
        OPENCODE,
        run_opencode,
        super::opencode::plugin_tests::marked,
        "both",
        Some("opencode-v"),
    ),
];

impl Form {
    /// Its checkout as a release after the rename has it, at version 1.2.3.
    fn released(&self) -> tempfile::TempDir {
        let r = self.2();
        git(r.path(), &["config", "user.name", "t"]);
        git(r.path(), &["config", "user.email", "t@t"]);
        git(r.path(), &["config", "commit.gpgsign", "false"]);
        set(r.path(), MANIFEST, "name", "craft-review");
        at_version(r.path(), "1.2.3");
        r
    }

    /// Commits on `b`, which now is at the commit said, in `state`, and tagged at `version`; that commit.
    fn commits(&self, root: &Path, state: &str, version: &str) -> String {
        let args = ["--branch", "b", "--message", "m", "--plugin", self.3];
        let ran = scratch::run(self.1, root, &args);
        assert_eq!(ran.code, 0, "{}: {}", self.0, ran.err);
        let head = git(root, &["rev-parse", "b"]);
        let mut said = format!("{}: b {state} {head}", self.0);
        if let Some(tag) = self.4 {
            said += &format!(", tagged {tag}{version}");
            assert_eq!(git(root, &["rev-parse", &format!("{tag}{version}")]), head);
        }
        assert_eq!(ran.out, format!("{said}\n"));
        head
    }

    /// What a commit with `with` is refused with after the command's name; no ref moved.
    fn refused(&self, root: &Path, with: &[&str]) -> String {
        let refs = git(root, &["for-each-ref"]);
        let args = [&["--branch", "b", "--message", "m"], with].concat();
        let ran = scratch::run(self.1, root, &args);
        assert_eq!((ran.code, ran.out.as_str()), (1, ""), "{args:?}");
        assert_eq!(git(root, &["for-each-ref"]), refs, "{args:?}: a ref moved");
        ran.err
            .strip_prefix(&format!("{}: ", self.0))
            .unwrap()
            .to_owned()
    }
}

/// `root`'s JSON file `rel` with `key` at `value`, committed.
fn set(root: &Path, rel: &str, key: &str, value: &str) {
    let text = fs::read_to_string(root.join(rel)).unwrap();
    let mut json: Value = serde_json::from_str(&text).unwrap();
    json[key] = value.into();
    save(root, rel, &json.to_string());
}

fn save(root: &Path, rel: &str, text: &str) {
    put(root, rel, text);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "--allow-empty", "-m", "next"]);
}

fn at_version(root: &Path, version: &str) {
    for (rel, key) in VERSIONED.iter().filter(|(rel, _)| root.join(rel).exists()) {
        set(root, rel, key, version);
    }
}

#[test]
fn the_commit_holds_what_lay_lays_and_nothing_beside_it() {
    for form in &FORMS {
        let (r, into) = (form.released(), dir());
        let root = r.path();
        form.commits(root, "at", "1.2.3");
        // One plugin is the commit's whole tree; two are its top directories.
        let (plugins, laid) = match form.3 {
            "both" => (&["review", "developer"][..], into.path().to_owned()),
            one => (&[one][..], into.path().join(format!("craft-{one}"))),
        };
        for plugin in plugins {
            let args = ["--lay", into.path().to_str().unwrap(), "--plugin", plugin];
            assert_eq!(scratch::run(form.1, root, &args).code, 0);
        }
        let listed = files_in(&laid).into_iter().map(|(path, _, bits)| {
            let mode = if bits == 0 { "100644" } else { "100755" };
            let blob = git(root, &["hash-object", laid.join(&path).to_str().unwrap()]);
            format!("{mode} blob {blob}\t{path}")
        });
        let listed = Vec::from_iter(listed);
        assert!(listed.iter().any(|l| l.starts_with("100755")));
        assert_eq!(git(root, &["ls-tree", "-r", "b"]), listed.join("\n"));
        assert_eq!(git(root, &["log", "--format=%P%B", "b"]), "m");
        assert_eq!(git(root, &["status", "--porcelain", "--ignored"]), "");
    }
}

#[test]
fn a_release_follows_the_last_an_unchanged_tree_commits_nothing_and_a_tag_stays() {
    for form in &FORMS {
        let r = form.released();
        let root = r.path();
        let first = form.commits(root, "at", "1.2.3");
        assert_eq!(form.commits(root, "unchanged at", "1.2.3"), first);
        if let Some(tag) = form.4 {
            let refs = git(root, &["for-each-ref"]);
            git(root, &["tag", "-d", &format!("{tag}1.2.3")]);
            form.commits(root, "unchanged at", "1.2.3");
            assert_eq!(git(root, &["for-each-ref"]), refs, "the tag alone is back");
        }
        at_version(root, "1.2.4");
        let next = form.commits(root, "at", "1.2.4");
        assert_eq!(git(root, &["rev-parse", "b^"]), first);
        if let Some(tag) = form.4 {
            assert_eq!(git(root, &["rev-parse", &format!("{tag}1.2.3")]), first);
            save(root, DEVELOPER_README, "changed under the same version");
            let said = form.refused(root, &["--plugin", form.3]);
            let why = format!("tag {tag}1.2.4 already names {next}, not ");
            assert!(said.starts_with(&why), "{said}");
        }
    }
}

#[test]
fn the_claude_code_manifests_name_decides_which_delivery_is_committed() {
    let neither = "nothing is committed unless it names `craft` or `craft-review`";
    let early = "the two plugins' trees are committed only once it names `craft-review`";
    let late = "the whole delivery is committed only while it names `craft`";
    for form in &FORMS {
        let (r, to) = (form.released(), dir());
        let root = r.path();
        let said = |name, why| format!("{MANIFEST} names the plugin `{name}`: {why}\n");
        let plugin = ["--plugin", form.3];
        for (name, plugins, whole) in [
            ("craft", early, ""),
            ("craft-review", "", late),
            ("craft-developer", neither, neither),
        ] {
            set(root, MANIFEST, "name", name);
            for (why, with) in [(plugins, &plugin[..]), (whole, &[])] {
                // Codex has no whole delivery.
                if !why.is_empty() && (form.0 != CODEX || !with.is_empty()) {
                    assert_eq!(form.refused(root, with), said(name, why), "{with:?}");
                }
            }
            let into = to.path().join(name);
            let lay = ["--lay", into.to_str().unwrap(), "--plugin", "review"];
            assert_eq!(scratch::run(form.1, root, &lay).code, 0, "laid as {name}");
        }
        save(root, MANIFEST, "no JSON");
        assert_eq!(form.refused(root, &plugin), said("", neither));
    }
}

#[test]
fn plugins_at_two_versions_or_at_one_no_tag_can_carry_are_refused() {
    for (form, (from, key)) in FORMS[2..].iter().zip(&VERSIONED[1..]) {
        let (r, plugin) = (form.released(), ["--plugin", form.3]);
        let root = r.path();
        set(root, from, key, "1.2.4");
        let two = format!(
            "{from} is at version 1.2.4 and {MANIFEST} at 1.2.3: the two plugins are tagged at one version\n"
        );
        assert_eq!(form.refused(root, &plugin), two);
        set(root, MANIFEST, "version", "");
        let none = format!("{MANIFEST}: no `version`\n");
        assert_eq!(form.refused(root, &plugin), none);
        at_version(root, "1..2");
        let said = form.refused(root, &plugin);
        let tag = format!("git check-ref-format refs/tags/{}1..2: ", form.4.unwrap());
        assert!(said.starts_with(&tag), "{said}");
    }
}

#[test]
fn what_refuses_the_whole_deliverys_commit_refuses_the_plugins() {
    for form in &FORMS {
        let (r, plugin, wt) = (form.released(), ["--plugin", form.3], dir());
        let root = r.path();
        let refused = |why: &str| {
            let said = form.refused(root, &plugin);
            assert!(said.contains(why), "{said}");
        };
        put(root, "stray", "x");
        refused("the checkout is not clean");
        fs::remove_file(root.join("stray")).unwrap();
        let at = wt.path().join("wt");
        git(root, &["worktree", "add", "-qb", "b", at.to_str().unwrap()]);
        refused("refs/heads/b is checked out");
        // Of two trees a file of the one laid last.
        let input = match form.3 {
            "review" => "skills/a/SKILL.md",
            _ => DEVELOPER_README,
        };
        let _outside = moved_out(root, input);
        save(root, "next", "");
        refused("outside the checkout");
    }
}
