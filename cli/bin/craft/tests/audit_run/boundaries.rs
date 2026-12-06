//! What `craft audit run` refuses before any host runs or any run state is written: exit 2.
use super::fixture::{Bench, result, stdout};

#[test]
fn start_only_arguments_beside_run_are_refused_before_the_host() {
    for (flag, value) in [
        ("--path", "src"),
        ("--batch-bytes", "5"),
        ("--lens-agents", "2"),
        ("--run-dir", "elsewhere"),
        ("--record", "1.0.0"),
        ("--record-root", "/r"),
    ] {
        let b = Bench::new();
        let out = b
            .command("opencode", "ok")
            .arg("--run")
            .arg(b.path("absent-run"))
            .args([flag, value])
            .output()
            .unwrap();
        b.expect(&out, 2);
        assert!(
            String::from_utf8_lossy(&out.stderr).contains(flag),
            "{flag}"
        );
        assert!(b.calls().is_empty(), "{flag} must precede preflight");
    }
}

#[test]
fn a_start_the_audit_refuses_exits_2_with_nothing_run_or_written() {
    let b = Bench::new();
    let no_root = || {
        let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_craft"));
        c.args([
            "audit",
            "run",
            "--backend",
            "codex",
            "--events",
            "json",
            "--craft-root",
        ])
        .arg(b.path("absent-plugin"))
        .arg("--host-bin")
        .arg(b.path("host"))
        .arg("--cwd")
        .arg(b.path("repo"))
        .arg("--run-dir")
        .arg(b.path("run"))
        .env("HOME", b.path("home"));
        c.output().unwrap()
    };
    for (out, said) in [
        (
            b.start_with("codex", "ok", &["--path", "nowhere"]),
            "\"nowhere\" holds no file",
        ),
        (
            b.start_with("codex", "ok", &["--path", "../x"]),
            "is refused",
        ),
        (no_root(), "no craft plugin root"),
    ] {
        b.expect(&out, 2);
        let text = stdout(&out);
        assert!(text.starts_with("Audit refused: "), "{text}");
        assert!(text.contains(said), "{said}: {text}");
        assert_eq!(result(&out)["exit_code"], 2);
        assert!(!b.path("run").exists(), "{said}");
    }
    assert!(b.calls().is_empty());
}

#[test]
fn a_cwd_outside_git_and_an_absent_run_are_refused_in_their_own_words() {
    let b = Bench::new();
    std::fs::create_dir_all(b.path("plain")).unwrap();
    let plain = b.path("plain").canonicalize().unwrap();
    let out = b
        .command("codex", "ok")
        .arg("--cwd")
        .arg(&plain)
        .arg("--run-dir")
        .arg(b.path("run"))
        .output()
        .unwrap();
    b.expect(&out, 2);
    let said = stdout(&out);
    let words = format!(
        "Audit refused: listing the tracked files of {}",
        plain.display()
    );
    assert!(said.starts_with(&words), "{said}");
    assert!(!b.path("run").exists());
    let absent = b.path("absent-run");
    let out = b
        .command("codex", "ok")
        .arg("--run")
        .arg(&absent)
        .output()
        .unwrap();
    b.expect(&out, 2);
    let said = stdout(&out);
    let words = format!(
        "Audit refused: reading the audit state {}",
        absent.join("state.json").display()
    );
    assert!(said.starts_with(&words), "{said}");
    assert_eq!(result(&out)["exit_code"], 2);
    assert!(!absent.exists(), "a refused resume creates no run");
    assert!(b.calls().is_empty());
}

#[test]
fn a_fresh_start_over_a_run_directory_in_use_is_refused() {
    let b = Bench::new();
    b.expect(&b.start("codex", "limit"), 1);
    let calls = b.calls().len();
    let out = b.start("codex", "ok");
    b.expect(&out, 2);
    assert!(
        stdout(&out).contains(&format!(
            "{} holds an audit already: resume it with `--run`, or start this one in another directory",
            b.path("run").display()
        )),
        "{}",
        stdout(&out)
    );
    assert_eq!(b.calls().len(), calls);
}
