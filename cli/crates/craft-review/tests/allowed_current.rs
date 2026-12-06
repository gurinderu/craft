//! The composition a repository runs today, written as its allowed list (realm @nick/craft, node
//! #899), runs on a change exactly what the review runs without a list: the same scout prompts, the
//! same tasks to the end and the same plans — over Rust, Nix and mixed repositories, with `[lenses]`
//! states (a lens the run asks for itself that the profile turns off, and a part they would empty,
//! included), the repository's own reviewer on a light pass, and unit mode's contract lens.
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::allowed::{declare_reviewer, state};
use common::workspace::workspace;
use common::{git, ids, lens, prompt_of, scout, submit, verdict};
use craft_review::composition::State;
use craft_review::composition::allow::current;
use craft_review::profile::Profile;
use craft_review::step::{self, StartOptions};
use serde_json::{Map, Value, json};

/// A repository whose `origin/main` is its first commit, with `files` added after it.
fn repo(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    git(d, &["init", "-q", "-b", "main"]);
    std::fs::write(d.join("README.md"), "x\n").unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "init"]);
    git(d, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    for (f, text) in files {
        let path = d.join(f);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "feat: add f, which never fails"]);
    dir
}

/// The answer to each pending task of `s`: a scout picking its profile's first lens, a critic
/// finding coverage complete, and every other task finding nothing.
fn answers(s: &Value) -> Value {
    let all: Map<String, Value> = ids(s)
        .into_iter()
        .map(|id| {
            let a = if let Some(p) = id.strip_prefix("scout-") {
                let roster = Profile::load(p).unwrap().roster();
                scout("small", &[roster[0].as_str()])
            } else if id.starts_with("critic-") {
                json!({"missingLenses": [], "notes": "coverage complete"})
            } else if id.starts_with("dedup-") {
                json!({"groups": []})
            } else if id.starts_with("verify-") {
                verdict(false)
            } else if id.starts_with("seam-") {
                json!({"answered": 0, "findings": [], "dispositions": []})
            } else {
                lens("x", &[])
            };
            (id, a)
        })
        .collect();
    Value::Object(all)
}

/// What a run over `repo` ran, started as `with` says and with `allowed`: its scout prompts (the
/// run's directory named alike), every task id handed out, and each part's plan.
fn ran(
    repo: &Path,
    allowed: Option<Vec<String>>,
    with: &dyn Fn(StartOptions) -> StartOptions,
) -> (Vec<String>, Vec<String>, Vec<Value>) {
    let out = tempfile::tempdir().unwrap();
    let run = out.path().join("run");
    let mut s = step::start(&with(StartOptions {
        allowed,
        ..common::opts(repo, out.path())
    }))
    .unwrap();
    let here = out.path().display().to_string();
    let scouts = s["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|t| t["id"].as_str().unwrap().starts_with("scout-"))
        .map(|t| prompt_of(t).replace(&here, "<out>"))
        .collect();
    let mut seen = Vec::new();
    while s.get("done") == Some(&json!(false)) {
        seen.extend(ids(&s));
        s = submit(&run, answers(&s));
    }
    let plans = state(&run)["tracks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| json!([t["profile"], t["plan"]["lenses"], t["plan"]["profileOff"]]))
        .collect();
    (scouts, seen, plans)
}

/// The composition `repo` runs today, written as its list, runs what the review runs without it.
fn same(repo: &Path, with: &dyn Fn(StartOptions) -> StartOptions) -> Vec<String> {
    let list = current::of_repo(repo, &Profile::all().unwrap()).unwrap();
    let (scouts, seen, plans) = ran(repo, None, with);
    assert!(!seen.is_empty() && !plans.is_empty());
    let (scouts_l, seen_l, plans_l) = ran(repo, Some(list.clone()), with);
    assert_eq!(scouts, scouts_l, "the scouts are told alike");
    assert_eq!(seen, seen_l, "the same tasks to the end");
    assert_eq!(plans, plans_l, "the same plans");
    list
}

fn as_is(o: StartOptions) -> StartOptions {
    o
}

const RUST: (&str, &str) = (
    "src/lib.rs",
    "pub fn price(amount: u64) -> u64 { amount }\n",
);
const NIX: (&str, &str) = ("flake.nix", "{ outputs = { self }: { }; }\n");
const STEPS: &str = "# Recover\n\n```sh\nkubectl -n kube-system delete pod ovn-central-0\n```\n";

#[test]
fn a_rust_repository_runs_the_same_its_run_asking_for_lenses_itself() {
    let repo = repo(&[RUST]);
    let list = same(repo.path(), &|o| StartOptions {
        strict: true,
        optional: Some("api-idioms".into()),
        ..o
    });
    assert!(list.contains(&"rust:contract".to_owned()), "{list:?}");
    assert!(!list.iter().any(|l| l.starts_with("nix:")), "{list:?}");
}

#[test]
fn a_nix_repository_and_a_mixed_one_run_the_same() {
    let nix = repo(&[NIX]);
    same(nix.path(), &as_is);
    let mixed = repo(&[RUST, NIX, ("tool.py", "print(1)\n"), ("OPS.md", STEPS)]);
    let list = same(mixed.path(), &as_is);
    for p in ["rust:", "nix:", "general:", "runbook:"] {
        assert!(list.iter().any(|l| l.starts_with(p)), "{p} {list:?}");
    }
}

#[test]
fn the_lenses_states_hold_as_without_a_list_the_ones_it_turns_off_listed() {
    let repo = repo(&[RUST]);
    let states = |lenses: &[(&str, State)]| {
        let lenses: Vec<(String, State)> =
            lenses.iter().map(|(l, s)| ((*l).to_owned(), *s)).collect();
        move |o: StartOptions| StartOptions {
            lenses: lenses.clone(),
            strict: true,
            ..o
        }
    };
    // Money turned off, maintainability turned off yet asked for by strict mode, errors held.
    same(
        repo.path(),
        &states(&[
            ("rust:money", State::Off),
            ("rust:maintainability", State::Off),
            ("rust:errors", State::FirstRound),
        ]),
    );
    // Every lens the plan holds turned off: they all run, as without a list.
    let (_, _, plans) = ran(repo.path(), None, &states(&[]));
    let every: Vec<String> = plans[0][1]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| format!("rust:{}", l.as_str().unwrap()))
        .collect();
    let off: Vec<(&str, State)> = every.iter().map(|l| (l.as_str(), State::Off)).collect();
    same(repo.path(), &states(&off));
}

#[test]
fn the_repositorys_own_reviewer_runs_on_a_light_pass_as_discovered() {
    let repo = repo(&[RUST]);
    declare_reviewer(repo.path());
    let light = |o| StartOptions { light: true, ..o };
    let list = same(repo.path(), &light);
    assert!(list.contains(&"extra:reviewer".to_owned()), "{list:?}");
    let (_, seen, _) = ran(repo.path(), None, &light);
    assert!(seen.iter().any(|id| id.starts_with("extra-")), "{seen:?}");
}

#[test]
fn unit_mode_runs_the_contract_lens_and_the_seam_pass_the_same() {
    let repo = workspace(7, 120);
    let unit = |o| StartOptions {
        unit_scope: true,
        ..o
    };
    same(repo.path(), &unit);
    let (_, seen, _) = ran(repo.path(), None, &unit);
    assert!(seen.iter().any(|id| id.contains("-contract-")), "{seen:?}");
    assert!(seen.iter().any(|id| id.starts_with("seam-")), "{seen:?}");
}

#[test]
fn on_a_full_pass_the_listed_reviewer_runs_where_without_a_list_none_is_discovered() {
    // The one way the list differs: it widens, never cuts. A reviewer the list names runs on every
    // pass; without a list one is discovered on a light pass only.
    let repo = repo(&[RUST]);
    declare_reviewer(repo.path());
    let list = current::of_repo(repo.path(), &Profile::all().unwrap()).unwrap();
    let extras = |seen: Vec<String>| -> Vec<String> {
        seen.into_iter()
            .filter(|id| id.starts_with("extra-"))
            .collect()
    };
    let (_, without, _) = ran(repo.path(), None, &as_is);
    let (_, under, _) = ran(repo.path(), Some(list), &as_is);
    assert!(extras(without).is_empty());
    assert_eq!(extras(under), ["extra-0-reviewer"]);
}
