//! The gate scoped to the one path an audit is given, and a stop during it: no lens pass opens, and
//! no resume goes on with the run.

use craft_review::gate::GateSetup;

use super::super::scope;
use super::{NIX, nix, read, setup, tool};
use crate::AuditError;
use crate::step::tests::{Fake, RESUME, args, scratch};
use crate::step::{StartOptions, report_path, start, submit};

#[test]
fn an_audit_of_one_packages_path_lints_that_package_alone_by_name_held_to_its_lockfile() {
    let (s, tools) = (
        scratch(&["crates/a/Cargo.toml", "crates/a/src/lib.rs"]),
        tempfile::tempdir().unwrap(),
    );
    std::fs::write(
        s.repo.join("crates/a/Cargo.toml"),
        "[package]\nname = \"a\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    // The audit writes no tracked file of the checkout: cargo is held to the lockfile there is.
    std::fs::write(s.repo.join("crates/a/Cargo.lock"), "pinned\n").unwrap();
    let log = tools.path().join("cargo.log");
    tool(
        tools.path(),
        "cargo",
        &format!("echo \"$*\" >> '{}'", log.display()),
    );
    let opts = StartOptions {
        dimensions: None,
        cwd: s.repo.clone(),
        run_dir: s.run,
        args: crate::state::Args {
            paths: vec!["crates/a".into()],
            ..args(None)
        },
        gate: Some(setup(tools.path())),
    };
    start(&opts, &Fake::default()).unwrap();
    let ran = read(&log);
    let first = ran.lines().next().unwrap_or_default();
    assert!(
        first.starts_with("clippy --manifest-path crates/a/Cargo.toml -p a ")
            && first.contains(" --locked"),
        "{ran}"
    );
}

/// The first clippy run an audit of a two-crate workspace over `paths` makes.
fn first_run(paths: &[&str]) -> String {
    let (s, tools) = (
        scratch(&["Cargo.toml", "crates/a/Cargo.toml", "crates/b/Cargo.toml"]),
        tempfile::tempdir().unwrap(),
    );
    std::fs::write(
        s.repo.join("Cargo.toml"),
        "[workspace]\nmembers = [\"crates/*\"]\n",
    )
    .unwrap();
    for c in ["a", "b"] {
        let at = s.repo.join(format!("crates/{c}/Cargo.toml"));
        std::fs::write(at, format!("[package]\nname = \"{c}\"\n")).unwrap();
    }
    let log = tools.path().join("cargo.log");
    // cargo lists the workspace's two members as `cargo metadata --no-deps` does.
    let top = s.repo.canonicalize().unwrap();
    let packages: Vec<serde_json::Value> = ["a", "b"]
        .iter()
        .map(|c| serde_json::json!({"id": c, "name": c, "manifest_path": top.join(format!("crates/{c}/Cargo.toml"))}))
        .collect();
    let meta = serde_json::json!({"packages": packages, "workspace_members": ["a", "b"]});
    tool(
        tools.path(),
        "cargo",
        &format!(
            "echo \"$*\" >> '{}'\n[ \"$1\" = metadata ] && printf '%s' '{meta}'\nexit 0",
            log.display()
        ),
    );
    let opts = StartOptions {
        dimensions: None,
        cwd: s.repo.clone(),
        run_dir: s.run,
        args: crate::state::Args {
            paths: paths.iter().map(|&p| p.to_owned()).collect(),
            ..args(None)
        },
        gate: Some(setup(tools.path())),
    };
    start(&opts, &Fake::default()).unwrap();
    let ran = read(&log);
    let clippy = ran.lines().find(|l| l.starts_with("clippy"));
    clippy.unwrap_or_default().to_owned()
}

#[test]
fn a_whole_project_lints_its_workspace_whole_and_an_audit_of_several_paths_names_their_packages() {
    let whole = first_run(&[]);
    assert!(
        whole.starts_with("clippy --manifest-path Cargo.toml --workspace "),
        "{whole}"
    );
    let paths = first_run(&["crates/a", "crates/b"]);
    assert!(
        paths.starts_with("clippy --manifest-path Cargo.toml -p a -p b "),
        "{paths}"
    );
}

#[test]
fn the_gate_is_scoped_to_the_one_path_an_audit_is_given_and_to_none_of_several() {
    assert_eq!(scope(&["cli/".into()]).as_deref(), Some("cli"));
    assert_eq!(scope(&[]), None);
    assert_eq!(scope(&["a".into(), "b".into()]), None);
}

#[test]
fn a_stop_during_the_gate_opens_no_lens_pass_and_no_resume_goes_on_with_the_run() {
    let (s, tools) = (scratch(&NIX), tempfile::tempdir().unwrap());
    nix(tools.path(), "exit 0", "exit 0");
    let stopped = GateSetup {
        cancel: craft_review::cancel::Cancel::default(),
        ..setup(tools.path())
    };
    stopped.cancel.cancel();
    let opts = StartOptions {
        dimensions: None,
        cwd: s.repo.clone(),
        run_dir: s.run.clone(),
        args: args(None),
        gate: Some(stopped),
    };
    let cut = start(&opts, &Fake::default()).unwrap_err();
    assert!(matches!(cut, AuditError::GateCut(_)), "{cut}");
    assert!(cut.to_string().contains("start a new audit"), "{cut}");
    assert!(
        !tools.path().join("nix.log").exists(),
        "no gate tool started"
    );
    let state = crate::state::load(&s.run).unwrap();
    assert!(state.gate_cut && state.tasks.is_empty(), "{state:?}");
    assert!(state.seeds.is_empty());
    assert!(!report_path(&s.run).exists());
    let again = submit(&s.run, None, &RESUME, &Fake::default()).unwrap_err();
    assert!(matches!(again, AuditError::GateCut(_)), "{again}");
    let st = crate::step::status(&s.run).unwrap();
    assert_eq!(st["gateCut"], true, "{st}");
    assert!(st.get("resume").is_none(), "{st}");
}
