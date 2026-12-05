//! Why the unmutated tree failed, as its log says it (realm @nick/craft, node #653): a report that
//! says only that the baseline did not build or pass leaves its reader to open a log of thousands
//! of lines, so it quotes the first lines that name the failure — a compiler's `error` lines, a
//! test's panic or `FAILED` line — each plain ([`crate::plain`]) and cut short.

use std::path::Path;

/// How many of the failure's lines are quoted.
const QUOTED: usize = 3;
/// How long a quoted line may be, in characters.
const WIDTH: usize = 200;

/// The cause `log` (cargo-mutants' `baseline.log`) gives of the failure.
pub(super) fn cause(log: &Path) -> String {
    match std::fs::read(log) {
        Ok(bytes) => of(&String::from_utf8_lossy(&bytes)),
        Err(e) => format!("its log could not be read: {e}"),
    }
}

/// The first lines of `text` that name the failure, or its last line when none does.
fn of(text: &str) -> String {
    let mut said: Vec<String> = Vec::new();
    for line in crate::plain::lines(text).filter(|l| names_failure(l)) {
        let line: String = line.chars().take(WIDTH).collect();
        if !said.contains(&line) {
            said.push(line);
        }
        if said.len() == QUOTED {
            break;
        }
    }
    if said.is_empty() {
        let last = crate::plain::lines(text).rfind(|l| !l.is_empty());
        return last.map_or_else(
            || "its log is empty".to_owned(),
            |l| l.chars().take(WIDTH).collect(),
        );
    }
    said.join("; ")
}

/// A compiler's error — not its closing `could not compile`, which names no cause — or a failed
/// test.
fn names_failure(line: &str) -> bool {
    (line.starts_with("error") && !line.starts_with("error: could not compile"))
        || line.contains("panicked at")
        || line.ends_with("FAILED")
}

#[cfg(test)]
mod tests {
    use super::{cause, of};

    #[test]
    fn a_build_that_could_not_read_a_file_is_quoted_by_its_first_errors() {
        let log = "\n*** baseline\n   Compiling p v0.1.0\n\u{1b}[1m\u{1b}[31merror\u{1b}[0m: couldn't read `/tmp/x/crates/r/../../../content/a.json`: No such file or directory (os error 2)\n --> src/content.rs:9:5\nerror: couldn't read `b.md`: No such file or directory (os error 2)\nerror: couldn't read `b.md`: No such file or directory (os error 2)\nerror: couldn't read `c.md`: x\nerror: couldn't read `d.md`: x\nerror: could not compile `r` (lib test) due to 4 previous errors\n*** result: Failure(101)\n";
        assert_eq!(
            of(log),
            "error: couldn't read `/tmp/x/crates/r/../../../content/a.json`: No such file or directory (os error 2); error: couldn't read `b.md`: No such file or directory (os error 2); error: couldn't read `c.md`: x"
        );
    }

    #[test]
    fn the_closing_could_not_compile_line_names_no_cause_and_is_not_quoted() {
        let log = "error: could not compile `r` (lib test) due to 1 previous error\nerror[E0425]: cannot find value `x` in this scope\n";
        assert_eq!(of(log), "error[E0425]: cannot find value `x` in this scope");
    }

    #[test]
    fn a_test_that_failed_is_quoted_by_its_panic_and_its_name() {
        let log = "running 2 tests\ntest t::d ... FAILED\ntest t::e ... ok\n\nthread 't::d' panicked at src/lib.rs:4:9:\nassertion failed\ntest result: FAILED. 1 passed; 1 failed\n";
        assert_eq!(
            of(log),
            "test t::d ... FAILED; thread 't::d' panicked at src/lib.rs:4:9:"
        );
    }

    #[test]
    fn a_log_naming_no_failure_gives_its_last_line_and_an_empty_one_says_so() {
        assert_eq!(of("one\nthe build was killed\n\n"), "the build was killed");
        assert_eq!(of("\n \n"), "its log is empty");
    }

    #[test]
    fn a_long_line_is_cut_and_a_missing_log_is_named() {
        assert_eq!(
            of(&format!("error: {}", "x".repeat(400))).chars().count(),
            200
        );
        let dir = tempfile::tempdir().unwrap();
        assert!(cause(&dir.path().join("baseline.log")).starts_with("its log could not be read"));
    }
}
