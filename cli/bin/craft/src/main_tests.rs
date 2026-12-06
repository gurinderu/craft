use std::io;
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use super::finish_with;
use crate::settle::{EXIT, Exit};

/// Refused a thread, `finish` settles on its own and still exits with the outcome's code.
#[tokio::test]
async fn finish_settles_inline_when_the_os_refuses_a_thread() {
    static SPAWNS: AtomicUsize = AtomicUsize::new(0);
    static SETTLED: AtomicUsize = AtomicUsize::new(0);
    let exit = Exit {
        pending: || true,
        settle: || {
            SETTLED.fetch_add(1, Ordering::SeqCst);
        },
        spawn: |_job| {
            SPAWNS.fetch_add(1, Ordering::SeqCst);
            Err(io::Error::from(io::ErrorKind::WouldBlock))
        },
    };
    let code = finish_with(Ok(ExitCode::from(3)), &exit).await;
    assert_eq!(code, ExitCode::from(3));
    assert_eq!(
        (
            SPAWNS.load(Ordering::SeqCst),
            SETTLED.load(Ordering::SeqCst)
        ),
        (1, 1)
    );
}

/// craft's own exit starts the settle on a thread of its own, the one it names.
#[tokio::test]
async fn finish_settles_on_craft_s_own_settle_thread() {
    static ON: Mutex<Option<String>> = Mutex::new(None);
    let exit = Exit {
        pending: || true,
        settle: || *ON.lock().unwrap() = std::thread::current().name().map(str::to_owned),
        spawn: EXIT.spawn,
    };
    let _code = finish_with(Ok(ExitCode::SUCCESS), &exit).await;
    assert_eq!(ON.lock().unwrap().as_deref(), Some("craft-settle"));
}

/// The outcome is reported before the settle, so a settle that panics cannot swallow its error:
/// the error was printed by the time the panic comes.
#[tokio::test]
async fn finish_reports_the_outcome_before_a_settle_that_panics() {
    static TOLD: AtomicBool = AtomicBool::new(false);
    #[derive(Debug)]
    struct Told;
    impl std::fmt::Display for Told {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            TOLD.store(true, Ordering::SeqCst);
            f.write_str("the run's own error")
        }
    }
    impl std::error::Error for Told {}
    let exit = Exit {
        pending: || true,
        settle: || {
            assert!(
                TOLD.load(Ordering::SeqCst),
                "settled before the outcome was told"
            );
            panic!("settle broke");
        },
        spawn: EXIT.spawn,
    };
    let joined =
        tokio::spawn(async move { finish_with(Err(anyhow::Error::new(Told)), &exit).await }).await;
    let panic = joined.unwrap_err().into_panic();
    assert_eq!(panic.downcast_ref::<&str>(), Some(&"settle broke"));
}

/// A refused argument of any kind exits 2 and is printed to a driver; any other error is not one.
#[test]
fn an_argument_any_kind_refuses_is_a_refusal_and_nothing_else_is() {
    use super::refuses_argument;
    assert!(refuses_argument(&anyhow::Error::from(
        craft_triage::TriageError::Refused("no source".into())
    )));
    assert!(refuses_argument(&anyhow::Error::from(
        craft_audit::AuditError::Refused("no path".into())
    )));
    assert!(!refuses_argument(&anyhow::anyhow!("disk full")));
}

/// A step another process held the run from prints its busy line, alone, on stdout — as
/// `content/parity/busy-refusal.json` holds it for the drivers that read it — and exits apart from
/// a failure, for its driver to try again rather than recover it; any other error prints nothing
/// there.
#[test]
fn a_busy_step_prints_its_line_alone_on_stdout_and_exits_75() {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../content/parity/busy-refusal.json");
    let parity: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let run = std::path::Path::new("/tmp/run-r");
    let busy = crate::run::not_held(
        run,
        craft_step::handoff::HandoffError::Busy {
            path: run.join("host-observed.lock"),
            source: std::io::Error::other("another step held it for over 45s"),
        },
    );
    let mut out = Vec::new();
    let code = super::report_to(Err(busy), &mut out);
    assert_eq!(
        code,
        ExitCode::from(u8::try_from(parity["exit"].as_u64().unwrap()).unwrap())
    );
    let printed = String::from_utf8(out).unwrap();
    let lines: Vec<&str> = printed.lines().collect();
    assert!(
        printed.ends_with('\n') && lines.len() == 1,
        "one line alone: {printed:?}"
    );
    let line: serde_json::Value = serde_json::from_str(lines[0]).unwrap();
    assert_eq!(line, parity["printed"], "{printed}");
    for other in [
        anyhow::anyhow!("x"),
        anyhow::anyhow!(std::io::Error::other("y")),
    ] {
        let mut out = Vec::new();
        assert_eq!(super::report_to(Err(other), &mut out), ExitCode::FAILURE);
        assert!(
            out.is_empty(),
            "nothing on stdout: {:?}",
            String::from_utf8_lossy(&out)
        );
    }
}
