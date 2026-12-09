//! Over cargo-mutants itself, where the cargo on the PATH has it (realm @nick/craft, node #902): a
//! mutant only an integration test would catch survives a run of the package's unit tests alone,
//! the baseline runs those same unit tests, and the survivor is worded as one no unit test caught.

use super::super::outside_tests::run;
use super::git;

/// A checkout whose workspace `ws/` is the library `fx`: its unit test holds `big(11)`, its
/// integration test holds `big(10)` and not `big(9)`; the branch under review changes `big`.
fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    git(d, &["init", "-q", "-b", "main"]);
    std::fs::create_dir_all(d.join("ws/src")).unwrap();
    std::fs::create_dir_all(d.join("ws/tests")).unwrap();
    std::fs::write(d.join(".gitignore"), "target\n").unwrap();
    std::fs::write(
        d.join("ws/Cargo.toml"),
        "[package]\nname = \"fx\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .unwrap();
    let lib = |cmp: &str| {
        format!(
            "pub fn big(x: i32) -> bool {{ x {cmp} 10 }}\n#[cfg(test)]\nmod t {{\n    #[test]\n    fn eleven() {{\n        assert!(super::big(11));\n    }}\n}}\n"
        )
    };
    std::fs::write(d.join("ws/src/lib.rs"), lib(">")).unwrap();
    std::fs::write(
        d.join("ws/tests/edge.rs"),
        "#[test]\nfn edge() {\n    assert!(fx::big(10));\n    assert!(!fx::big(9));\n}\n",
    )
    .unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "init"]);
    git(d, &["checkout", "-q", "-b", "change"]);
    std::fs::write(d.join("ws/src/lib.rs"), lib(">=")).unwrap();
    git(d, &["commit", "-qam", "feat: big"]);
    dir
}

fn installed() -> bool {
    std::process::Command::new("cargo")
        .args(["mutants", "--version"])
        .output()
        .is_ok_and(|o| o.status.success())
}

#[test]
fn cargo_mutants_itself_runs_each_mutant_against_its_package_s_unit_tests_alone() {
    if !installed() {
        // As the real run of the outside workspace says it was skipped, on the process's stderr.
        drop(std::io::Write::write_all(
            &mut std::io::stderr(),
            b"skipped: cargo-mutants is not installed where this test's cargo runs, so the real run of a package's unit tests alone was not made\n",
        ));
        return;
    }
    let (top, dir) = (repo(), crate::gate::tests::private_tmp::tempdir().unwrap());
    let (came, found, line) = run(top.path(), dir.path(), "cargo");
    assert!(
        matches!(came, super::Came::Exited { .. }),
        "{came:?}: {line}"
    );
    let survived: Vec<&str> = found.iter().filter_map(|f| f["title"].as_str()).collect();
    assert!(
        survived
            .iter()
            .any(|t| t.ends_with("replace big -> bool with true")),
        "only the integration test catches it, and it was not run: {survived:?} {line}"
    );
    assert!(
        survived
            .iter()
            .all(|t| t.starts_with("A mutant of the change survives its package's unit tests")),
        "{survived:?}"
    );
    assert!(line.contains("(`fx` --lib)"), "{line}");
    let log = std::fs::read_to_string(
        dir.path()
            .join("mutants/runs/1/mutants.out/log/baseline.log"),
    )
    .unwrap();
    assert!(
        log.lines().any(|l| l.starts_with("*** ")
            && l.contains(" test ")
            && !l.contains("--no-run")
            && l.ends_with("--lib")),
        "the baseline runs the unit tests its mutants run: {log}"
    );
    assert!(!log.contains("Running tests/edge.rs"), "{log}");
}
