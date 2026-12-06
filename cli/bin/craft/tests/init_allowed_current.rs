//! `craft init`'s composition of today (realm @nick/craft, node #899): `--propose` prints the lenses
//! this repository runs without a list as `allowed.current` — every lens of the profiles its tracked
//! files take, the contract lens of one with units, the reviewers discovery picks — and those of
//! them `[lenses]` turns off; `--write --allow-current` writes exactly that list; every list is
//! written with the craft and the roster it was written from, so `--propose` names what craft added
//! since. HOME is a temporary directory.
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the fixture helpers fail the test loudly, like the tests they serve"
)]

use std::path::Path;
use std::process::{Command, Output};

use serde_json::{Value, json};

/// A repository whose index tracks `files`.
fn repo(t: &Path, files: &[&str]) -> String {
    let repo = t.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    let git = |args: &[&str]| {
        let ok = Command::new("git").arg("-C").arg(&repo).args(args).output();
        assert!(ok.unwrap().status.success(), "git {args:?}");
    };
    git(&["init", "-q", "-b", "main"]);
    for f in files {
        let path = repo.join(f);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "x\n").unwrap();
    }
    git(&["add", "."]);
    repo.display().to_string()
}

fn craft(t: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(args)
        .env("HOME", t.join("home"))
        .env("CRAFT_CODE_GRAPH", "")
        .env_remove("CRAFT_ROOT")
        .output()
        .unwrap()
}

fn json_of(out: &Output) -> Value {
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{stderr}");
    serde_json::from_slice(&out.stdout).unwrap()
}

fn allowed(t: &Path, repo: &str) -> Value {
    json_of(&craft(t, &["init", "--propose", "--cwd", repo]))["allowed"].clone()
}

fn write(t: &Path, repo: &str, extra: &[&str]) -> Output {
    craft(
        t,
        &[&["init", "--write", "--cwd", repo][..], extra].concat(),
    )
}

fn names(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn propose_prints_the_profiles_the_tracked_files_take_and_what_lenses_turns_off() {
    let tmp = tempfile::tempdir().unwrap();
    let (t, repo) = (tmp.path(), repo(tmp.path(), &["src/lib.rs", "flake.nix"]));
    let a = allowed(t, &repo);
    let current = names(&a["current"]);
    let mut want = names(&a["roster"]["rust"]);
    want.extend(names(&a["roster"]["nix"]));
    assert_eq!(current, want, "{a}");
    assert!(current.contains(&"rust:contract".to_owned()));
    assert_eq!(a["currentOff"], json!([]));
    assert_eq!(a["currentUnread"], Value::Null);
    assert!(a.get("newSince").is_none(), "no list held: {a}");

    json_of(&write(t, &repo, &["--lens", "rust:money=off"]));
    assert_eq!(allowed(t, &repo)["currentOff"], json!(["rust:money"]));

    let empty = tempfile::tempdir().unwrap();
    assert_eq!(
        allowed(empty.path(), &self::repo(empty.path(), &[]))["current"],
        json!([])
    );
}

/// A reviewer named `name` under the repository's `.claude/agents`, which discovery picks.
fn reviewer(repo: &str, name: &str) {
    let agents = Path::new(repo).join(".claude/agents");
    std::fs::create_dir_all(&agents).unwrap();
    std::fs::write(
        agents.join(format!("{name}.md")),
        format!("---\nname: {name}\ndescription: Cold review of a finished batch.\ntools: Read, Grep\n---\nBody.\n"),
    )
    .unwrap();
}

#[test]
fn the_repositorys_own_reviewer_is_in_the_composition_and_new_since_only_when_added_after() {
    let tmp = tempfile::tempdir().unwrap();
    let (t, repo) = (tmp.path(), repo(tmp.path(), &["src/lib.rs"]));
    reviewer(&repo, "auditor");
    let a = allowed(t, &repo);
    assert_eq!(names(&a["current"]).last().unwrap(), "extra:auditor", "{a}");
    let out = json_of(&write(t, &repo, &["--allow", "rust:tests"]));
    assert_eq!(out["allowedFrom"]["reviewers"], json!(["extra:auditor"]));
    let a = allowed(t, &repo);
    assert_eq!(a["newSince"], json!([]), "left out on purpose: {a}");
    assert_eq!(a["newSinceUnread"], json!([]));
    // One added after the list was written: the list cuts it, and --propose offers it.
    reviewer(&repo, "critic");
    std::fs::write(Path::new(&repo).join(".claude/agents/ghost.md"), [0xff]).unwrap();
    let a = allowed(t, &repo);
    assert_eq!(a["newSince"], json!(["extra:critic"]), "{a}");
    assert_eq!(a["newSinceUnread"], json!(["ghost.md"]), "{a}");
}

#[test]
fn a_list_whose_record_does_not_say_which_reviewers_it_had_offers_each_it_does_not_name() {
    let tmp = tempfile::tempdir().unwrap();
    let (t, repo) = (tmp.path(), repo(tmp.path(), &["src/lib.rs"]));
    reviewer(&repo, "auditor");
    reviewer(&repo, "critic");
    let out = json_of(&write(
        t,
        &repo,
        &["--allow", "rust:tests", "--allow", "extra:critic"],
    ));
    let profile = out["profile"].as_str().unwrap();
    // As the craft before this one wrote it: no reviewers in the record.
    let text = std::fs::read_to_string(profile).unwrap();
    let older: String = text
        .lines()
        .filter(|l| !l.starts_with("reviewers ="))
        .map(|l| format!("{l}\n"))
        .collect();
    assert_ne!(text, older);
    std::fs::write(profile, older).unwrap();
    let a = allowed(t, &repo);
    assert_eq!(a["newSince"], json!(["extra:auditor"]), "{a}");
}

#[test]
fn allow_current_writes_the_composition_and_what_it_was_written_from() {
    let tmp = tempfile::tempdir().unwrap();
    let (t, repo) = (tmp.path(), repo(tmp.path(), &["src/lib.rs"]));
    let current = allowed(t, &repo)["current"].clone();
    let out = json_of(&write(t, &repo, &["--allow-current"]));
    assert_eq!(out["allowed"], current);
    assert_eq!(
        out["allowedFrom"]["craft"],
        json!(env!("CARGO_PKG_VERSION"))
    );
    let roster = names(&out["allowedFrom"]["roster"]);
    assert!(
        roster.contains(&"nix:purity".to_owned()),
        "every profile's: {out}"
    );
    let a = allowed(t, &repo);
    assert_eq!(a["held"], current);
    assert_eq!(a["writtenFrom"], json!(env!("CARGO_PKG_VERSION")));
    assert_eq!(a["newSince"], json!([]));
    // A list confirmed name by name is written from the roster too.
    let named = json_of(&write(t, &repo, &["--allow", "rust:tests"]));
    assert_eq!(names(&named["allowedFrom"]["roster"]), roster);
}

#[test]
fn propose_names_the_lenses_craft_added_since_the_list_was_written() {
    let tmp = tempfile::tempdir().unwrap();
    let (t, repo) = (tmp.path(), repo(tmp.path(), &["src/lib.rs"]));
    let out = json_of(&write(t, &repo, &["--allow-current"]));
    let profile = out["profile"].as_str().unwrap();
    // As if failure-windows came after: neither the roster written nor the list holds it.
    let text = std::fs::read_to_string(profile).unwrap();
    let older = text.replace("\"rust:failure-windows\", ", "");
    assert_eq!(older.matches("rust:failure-windows").count(), 0, "{text}");
    let older = older.replace(
        &format!("craft = \"{}\"", env!("CARGO_PKG_VERSION")),
        "craft = \"0.1.0\"",
    );
    std::fs::write(profile, older).unwrap();
    let a = allowed(t, &repo);
    assert_eq!(a["writtenFrom"], json!("0.1.0"));
    assert_eq!(a["newSince"], json!(["rust:failure-windows"]), "{a}");
}

#[test]
fn a_list_that_does_not_say_what_it_was_written_from_tells_nothing_new() {
    let tmp = tempfile::tempdir().unwrap();
    let (t, repo) = (tmp.path(), repo(tmp.path(), &["src/lib.rs"]));
    let out = json_of(&write(t, &repo, &["--allow", "rust:tests"]));
    let profile = out["profile"].as_str().unwrap();
    let text = std::fs::read_to_string(profile).unwrap();
    assert!(text.contains("[allowed_from]"), "{text}");
    let kept: Vec<&str> = text
        .split("\n\n")
        .filter(|block| !block.starts_with("[allowed_from]"))
        .collect();
    std::fs::write(profile, kept.join("\n\n")).unwrap();
    let a = allowed(t, &repo);
    assert_eq!(a["held"], json!(["rust:tests"]));
    assert_eq!(a["writtenFrom"], Value::Null);
    assert_eq!(a["newSince"], Value::Null, "{a}");
}

#[test]
fn allow_current_goes_with_no_other_list_flag_nor_with_propose() {
    let tmp = tempfile::tempdir().unwrap();
    let (t, repo) = (tmp.path(), repo(tmp.path(), &["src/lib.rs"]));
    for bad in [
        &[
            "init",
            "--write",
            "--allow-current",
            "--allow",
            "rust:tests",
        ][..],
        &["init", "--write", "--allow-current", "--no-allow"],
        &["init", "--propose", "--allow-current"],
    ] {
        let out = craft(t, &[bad, &["--cwd", &repo]].concat());
        assert_eq!(out.status.code(), Some(2), "{bad:?}: {out:?}");
    }
    assert_eq!(allowed(t, &repo)["held"], Value::Null);
}

#[test]
fn allow_current_writes_no_empty_list() {
    let tmp = tempfile::tempdir().unwrap();
    let (t, repo) = (tmp.path(), repo(tmp.path(), &[]));
    let out = write(t, &repo, &["--allow-current"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("would allow nothing — nothing written"),
        "{out:?}"
    );
    assert_eq!(allowed(t, &repo)["held"], Value::Null);
}

#[test]
fn a_stamp_beside_a_list_it_does_not_describe_tells_nothing_new() {
    let tmp = tempfile::tempdir().unwrap();
    let (t, repo) = (tmp.path(), repo(tmp.path(), &["src/lib.rs"]));
    let out = json_of(&write(t, &repo, &["--allow", "rust:tests"]));
    let profile = out["profile"].as_str().unwrap();
    let text = std::fs::read_to_string(profile).unwrap();
    // An older craft's `--write --allow rust:errors`: its list, the stamp it does not know kept,
    // whose roster lacks a lens that older craft never knew.
    let older = text
        .replace("lenses = [\"rust:tests\"]", "lenses = [\"rust:errors\"]")
        .replace("\"rust:failure-windows\", ", "");
    assert_ne!(text, older);
    std::fs::write(profile, &older).unwrap();
    let a = allowed(t, &repo);
    assert_eq!(a["held"], json!(["rust:errors"]));
    assert_eq!(a["writtenFrom"], Value::Null, "{a}");
    assert_eq!(a["newSince"], Value::Null, "{a}");
}
