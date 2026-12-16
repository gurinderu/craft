//! An event the queue took but the stream never wrote — the line it broke on, one offered while
//! that line was being written, any behind it — is said lost, and none is taken after the break
//! (realm @nick/craft, node #729).

use std::sync::mpsc;

use super::*;

fn cancelled(key: u64) -> Event {
    Event::TaskCancelled { key }
}

/// A sink whose first line waits at `gate` and is then not taken whole, as a stream that broke;
/// the keys of the events it says lost go to the channel returned.
fn breaking(gate: &Arc<super::stream::Gate>) -> (Sink, mpsc::Receiver<u64>) {
    let held = Arc::clone(gate);
    let sink = Sink::with(true, 8, Duration::from_secs(5), move |_| {
        held.reach();
        false
    });
    let (said, lost) = mpsc::channel();
    let said = Mutex::new(said);
    sink.on_lost(move |e| {
        if let Event::TaskCancelled { key } = e {
            let _sent = said.lock().unwrap().send(*key);
        }
    });
    (sink, lost)
}

#[test]
fn an_event_offered_while_the_breaking_line_is_written_is_said_lost_and_none_is_taken_after() {
    let gate = Arc::new(super::stream::Gate::default());
    let (sink, lost) = breaking(&gate);
    assert!(sink.emitted(cancelled(1)), "the queue took the first");
    assert!(
        super::stream::waited_until(|| gate.arrived()),
        "the writer took it off the queue and is writing it"
    );
    // The window: taken off the queue, its line not yet known broken.
    assert!(sink.emitted(cancelled(2)), "the queue has room again");
    gate.open();
    let mut said = Vec::new();
    while let Ok(key) = lost.recv_timeout(Duration::from_secs(5)) {
        said.push(key);
        if said.len() == 2 {
            break;
        }
    }
    assert_eq!(
        said,
        [1, 2],
        "the broken line's event and the one behind it"
    );
    assert!(!sink.emitted(cancelled(3)), "a broken stream takes no more");
    assert!(
        lost.recv_timeout(Duration::from_millis(200)).is_err(),
        "a refused event is not said lost: its offer said so"
    );
}

#[test]
fn a_whole_stream_says_nothing_lost() {
    let sink = Sink::with(true, 8, Duration::from_secs(5), |_| true);
    let (said, lost) = mpsc::channel();
    let said = Mutex::new(said);
    sink.on_lost(move |_| {
        let _sent = said.lock().unwrap().send(());
    });
    for key in 0..4 {
        assert!(sink.emitted(cancelled(key)));
    }
    sink.finish();
    assert!(lost.recv_timeout(Duration::from_millis(200)).is_err());
}
