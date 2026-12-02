//! `craft init`'s allowed lenses (realm @nick/craft, node #844): `--propose` prints every lens of
//! every profile and the list held, `--write --allow` replaces the list, `--no-allow` removes it, a
//! write naming neither keeps it, and a name that is no lens refuses the write whole. HOME is a
//! temporary directory.
#![expect(
    clippy::unwrap_used,
    reason = "the fixture helpers fail the test loudly, like the tests they serve"
)]

use std::path::Path;
use std::process::{Command, Output};

use serde_json::{Value, json};

fn repo(t: &Path) -> String {
    let repo = t.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    let ok = Command::new("git")
        .args(["init", "-q", "-b", "main"])
        .arg(&repo)
        .output()
        .unwrap();
    assert!(ok.status.success());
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
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

fn allowed(t: &Path, repo: &str) -> Value {
    json_of(&craft(t, &["init", "--propose", "--cwd", repo]))
        .get("allowed")
        .cloned()
        .unwrap()
}

fn write(t: &Path, repo: &str, extra: &[&str]) -> Output {
    let mut args = vec!["init", "--write", "--cwd", repo];
    args.extend(extra);
    craft(t, &args)
}

#[test]
fn propose_prints_every_lens_of_every_profile_and_no_list_before_one_is_written() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = repo(tmp.path());
    let a = allowed(tmp.path(), &repo);
    assert_eq!(a["held"], Value::Null);
    let rust = a["roster"]["rust"].as_array().unwrap();
    for lens in [
        "rust:tests",
        "rust:money",
        "rust:safety",
        "rust:negative-space",
        "rust:contract",
    ] {
        assert!(rust.contains(&json!(lens)), "{lens}: {a}");
    }
    assert!(
        a["roster"]["general"]
            .as_array()
            .unwrap()
            .contains(&json!("general:security"))
    );
    assert!(
        !a["roster"]["general"]
            .as_array()
            .unwrap()
            .contains(&json!("general:contract")),
        "a profile with no units runs no contract lens"
    );
}

#[test]
fn write_replaces_keeps_and_removes_the_list_and_refuses_a_name_of_no_lens() {
    let tmp = tempfile::tempdir().unwrap();
    let (t, repo) = (tmp.path(), repo(tmp.path()));
    let first = json_of(&write(
        t,
        &repo,
        &["--allow", "rust:tests", "--allow", "rust:correctness"],
    ));
    assert_eq!(first["allowed"], json!(["rust:tests", "rust:correctness"]));
    assert_eq!(
        allowed(t, &repo)["held"],
        json!(["rust:tests", "rust:correctness"])
    );

    json_of(&write(t, &repo, &["--lens", "rust:money=off"]));
    assert_eq!(
        allowed(t, &repo)["held"],
        json!(["rust:tests", "rust:correctness"]),
        "a write naming no list keeps the one held"
    );

    for bad in [
        &["--allow", "tests"][..],
        &["--allow", "rust:nope"],
        &["--allow", "rust:tests", "--allow", "rust:tests"],
    ] {
        let refused = write(t, &repo, bad);
        assert_ne!(refused.status.code(), Some(0), "{bad:?}");
        assert!(
            String::from_utf8_lossy(&refused.stderr).contains("--allow"),
            "{refused:?}"
        );
    }
    assert_eq!(
        allowed(t, &repo)["held"],
        json!(["rust:tests", "rust:correctness"]),
        "a refused write leaves the profile as it was"
    );
    let both = write(t, &repo, &["--allow", "rust:tests", "--no-allow"]);
    assert_ne!(both.status.code(), Some(0));

    json_of(&write(t, &repo, &["--allow", "rust:errors"]));
    assert_eq!(allowed(t, &repo)["held"], json!(["rust:errors"]));
    let removed = json_of(&write(t, &repo, &["--no-allow"]));
    assert_eq!(removed["allowed"], Value::Null);
    assert_eq!(allowed(t, &repo)["held"], Value::Null);
}

#[test]
fn a_write_naming_no_list_over_a_broken_one_keeps_it_and_says_it_could_not_be_read() {
    let tmp = tempfile::tempdir().unwrap();
    let (t, repo) = (tmp.path(), repo(tmp.path()));
    let first = json_of(&write(t, &repo, &["--allow", "rust:tests"]));
    let profile = first["profile"].as_str().unwrap().to_owned();
    let text = std::fs::read_to_string(&profile).unwrap();
    let broken = text.replace("lenses = [\"rust:tests\"]", "lenses = \"rust:tests\"");
    assert_ne!(text, broken, "{text}");
    std::fs::write(&profile, &broken).unwrap();
    let out = json_of(&write(t, &repo, &["--lens", "rust:money=off"]));
    assert_eq!(out["allowed"], Value::Null, "{out}");
    assert!(
        out["allowedUnread"].as_str().unwrap().contains("[allowed]"),
        "{out}"
    );
    assert!(
        std::fs::read_to_string(&profile)
            .unwrap()
            .contains("lenses = \"rust:tests\""),
        "the section is kept as it was"
    );
}
