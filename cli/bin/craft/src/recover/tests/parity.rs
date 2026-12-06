//! `content/parity/recover-endings.json`: one example of each ending `craft <kind> recover` prints,
//! as it prints it, which the JavaScript drivers (`integrations/shared/cli-step-recover.mjs` and
//! the drivers acting on its endings) are held to by `integrations/shared/cli-step-recover.test.mjs`.
//! Each run is a directory of its own that holds no run, named `/tmp/run-r` (a review) or
//! `/tmp/run-t` (a triage) in the file, and an operating system's error text is said as
//! `<the OS's error>`, so the file is the same on every host. Rewritten with
//! `CRAFT_UPDATE_PARITY=1 cargo test -p craft recover::tests::parity`, otherwise compared.

use std::path::{Path, PathBuf};

use serde_json::json;

mod cases;

/// `text` with `run` named `named`, and each operating system's error said alike.
fn host_free(text: &str, run: &Path, named: &str) -> String {
    let text = text.replace(&run.display().to_string(), named);
    let os = regex::Regex::new(r"[^:—\x22]+ \(os error \d+\)").expect("a valid pattern");
    os.replace_all(&text, " <the OS's error>").into_owned()
}

fn file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/parity/recover-endings.json")
}

#[test]
fn host_free_names_the_run_and_says_any_os_error_alike() {
    let run = Path::new("/tmp/.tmpAbC");
    assert_eq!(
        host_free(
            "the run record — /tmp/.tmpAbC holds no run (no state.json): No such file or directory (os error 2)",
            run,
            "/tmp/run-r",
        ),
        "the run record — /tmp/run-r holds no run (no state.json): <the OS's error>"
    );
    assert_eq!(
        host_free(
            "x: The system cannot find the file specified. (os error 2)",
            run,
            "/r"
        ),
        "x: <the OS's error>"
    );
}

#[test]
fn parity() {
    let got = json!({
        "note": "One example of each ending `craft <kind> recover` prints, as it prints it (cli/bin/craft/src/recover.rs), its run named /tmp/run-r or /tmp/run-t and an operating system's error said alike; a case with an `exit` prints no ending but the busy line a step prints, exiting so (another process held the run's lock past the wait). Written by `CRAFT_UPDATE_PARITY=1 cargo test -p craft recover::tests::parity`; read by integrations/shared/cli-step-recover.test.mjs.",
        "cases": cases::cases(),
    });
    let text = format!("{}\n", serde_json::to_string_pretty(&got).unwrap());
    if std::env::var_os("CRAFT_UPDATE_PARITY").is_some_and(|v| v == "1") {
        std::fs::write(file(), text).unwrap();
        return;
    }
    let held = std::fs::read_to_string(file()).unwrap_or_default();
    assert_eq!(
        held,
        text,
        "{}: regenerate with CRAFT_UPDATE_PARITY=1 cargo test -p craft recover::tests::parity",
        file().display()
    );
}
