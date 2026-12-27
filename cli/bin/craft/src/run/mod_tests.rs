//! How a run ends, refused or driven (realm @nick/craft, node #690): the exit waits for what the
//! run offered, and the result is the last line written.

use std::sync::Arc;
use std::time::Duration;

use super::events::stream::{self, Kept};
use super::events::{Event, Sink};
use super::{ExitCode, ended, say};

#[test]
fn the_run_s_exit_waits_for_what_it_offered_and_writes_the_result_last() {
    let kept = Arc::new(Kept::slow(Duration::from_millis(2)));
    let sink = Sink::with(true, 256, Duration::from_secs(5), stream::writing(&kept));
    for key in 0..64u64 {
        sink.emit(Event::TaskCancelled { key });
    }
    let exit = ended(
        &sink,
        "## Verdict: INCOMPLETE",
        Event::result(None, None, (false, 1)),
        1,
    )
    .unwrap();
    let lines = kept.lines();
    let last = lines
        .last()
        .map(|line| serde_json::from_str::<Event>(line).unwrap());
    assert_eq!(
        lines.len(),
        65,
        "what the run offered was written before the exit"
    );
    assert_eq!(
        last,
        Some(Event::result(None, None, (false, 1))),
        "the result is the last line written"
    );
    assert_eq!(exit, ExitCode::from(1));
}

/// The answer of every run is written plain, line by line, whatever part carried an escape — the
/// memory part's verbatim tool titles included (realm @nick/craft, node #858).
#[test]
fn the_answer_is_written_plain_line_by_line() {
    let mut out = Vec::new();
    say(
        &mut out,
        "## Verdict\n\n\u{1b}]52;c;cHduZWQ=\u{7}Approve\u{1b}[2J\n- `a.rs:1` · \u{1b}[31munused\u{1b}[0m",
    )
    .unwrap();
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "## Verdict\n\nApprove\n- `a.rs:1` · unused\n"
    );
}
