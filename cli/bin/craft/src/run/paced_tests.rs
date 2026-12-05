use super::*;

#[test]
fn a_kept_pace_is_read_back_held_to_the_ceiling_and_a_run_without_one_starts_at_it() {
    let dir = tempfile::tempdir().unwrap();
    let four = NonZeroUsize::new(4).unwrap();
    let fresh = load(dir.path(), four, &|l| panic!("{l}"));
    assert!(fresh.widths().is_empty());
    assert_eq!(fresh.width("glm"), 4);
    let pace = Pace::resumed(
        NonZeroUsize::new(8).unwrap(),
        [("glm".to_owned(), 2), (String::new(), 6)],
    );
    save(dir.path(), &pace).unwrap();
    let back = load(dir.path(), four, &|l| panic!("{l}"));
    assert_eq!((back.width("glm"), back.width("")), (2, 4));
    assert!(!dir.path().join("host-pace.json.tmp").exists());
}

#[test]
fn an_unreadable_pace_is_said_and_read_as_none() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(file(dir.path()), "{not json").unwrap();
    let said = std::cell::RefCell::new(Vec::new());
    let pace = load(dir.path(), NonZeroUsize::new(3).unwrap(), &|l| {
        said.borrow_mut().push(l.to_owned());
    });
    assert_eq!(pace.width(""), 3);
    let said = said.into_inner();
    assert_eq!(said.len(), 1);
    assert!(said[0].contains("could not be read"), "{said:?}");
}

#[test]
fn a_pace_that_cannot_be_read_for_any_reason_but_its_absence_is_said() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(file(dir.path())).unwrap();
    let said = std::cell::RefCell::new(Vec::new());
    let pace = load(dir.path(), NonZeroUsize::new(2).unwrap(), &|l| {
        said.borrow_mut().push(l.to_owned());
    });
    assert_eq!(pace.width(""), 2);
    assert_eq!(said.into_inner().len(), 1);
}

#[test]
fn the_first_backoff_wait_is_read_in_milliseconds() {
    assert_eq!(backoff_in(Some("1")), Some(Duration::from_millis(1)));
    assert_eq!(
        backoff_in(Some(" 2500 ")),
        Some(Duration::from_millis(2500))
    );
    assert_eq!(backoff_in(Some("soon")), None);
    assert_eq!(backoff_in(None), None);
}

#[test]
fn each_move_is_one_plain_line() {
    let s = Some(Duration::from_millis(2500));
    assert_eq!(
        line(
            Some("glm"),
            (8, 4),
            s,
            Some("429 \u{1b}[31mToo Many\u{1b}[0m\nRequests")
        ),
        "⏬ glm: the provider refused for its request rate (429 Too Many Requests) — 4 task(s) at once now, was 8; its next task starts in 2.5s"
    );
    assert_eq!(
        line(None, (1, 1), s, Some("429")),
        "⏳ the host's model: the provider refused again for its request rate (429) — 1 task(s) at once; its next task starts in 2.5s"
    );
    assert_eq!(
        line(Some("glm"), (2, 3), None, None),
        "⏫ glm: 3 task(s) at once now, was 2"
    );
}

/// Set in the test binary run again by [`again_with_the_variable`]: that run is the probe.
const PROBE: &str = "CRAFT_PACE_PROBE";

/// Runs this test binary's test `name` again, alone, with [`BACKOFF_VAR`] set to `7` — the
/// environment is the process's own, so a test sets it only in a process of its own: whether that
/// run passed with the one test run.
fn again_with_the_variable(name: &str) -> bool {
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([name, "--exact", "--test-threads=1"])
        .env(BACKOFF_VAR, "7")
        .env(PROBE, "1")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    out.status.success() && said.contains("1 passed")
}

#[test]
fn the_first_backoff_wait_is_read_from_the_environment_as_the_build_allows() {
    if std::env::var_os(PROBE).is_some() {
        // A debug build reads the variable as `backoff_in` does; a release build reads none.
        let read = cfg!(debug_assertions)
            .then(|| backoff_in(Some("7")))
            .flatten();
        assert_eq!(backoff_set(), read);
        return;
    }
    assert!(again_with_the_variable(
        "run::paced::tests::the_first_backoff_wait_is_read_from_the_environment_as_the_build_allows"
    ));
}

// Run by CI's `rust` job on `cli/Cargo.toml`'s `nodebug` profile, debug assertions off.
#[cfg(not(debug_assertions))]
#[test]
fn a_release_build_sets_no_first_backoff_wait_with_the_variable_set() {
    if std::env::var_os(PROBE).is_some() {
        assert_eq!(std::env::var(BACKOFF_VAR).as_deref(), Ok("7"));
        assert_eq!(backoff_set(), None);
        return;
    }
    assert!(again_with_the_variable(
        "run::paced::tests::a_release_build_sets_no_first_backoff_wait_with_the_variable_set"
    ));
}

#[cfg(debug_assertions)]
#[test]
fn a_debug_build_sets_the_first_backoff_wait_with_the_variable_set() {
    if std::env::var_os(PROBE).is_some() {
        assert_eq!(backoff_set(), Some(Duration::from_millis(7)));
        return;
    }
    assert!(again_with_the_variable(
        "run::paced::tests::a_debug_build_sets_the_first_backoff_wait_with_the_variable_set"
    ));
}
