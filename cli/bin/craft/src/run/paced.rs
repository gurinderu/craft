//! The pace of a run's tasks against a provider's request-rate refusals (realm @nick/craft, node
//! #889; `craft_agent::pace`): kept in the run's directory once it moves, so a resume starts at
//! the widths the run reached; and each move said as one progress line.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::time::Duration;

use craft_agent::pace::Pace;
use craft_review::plain;
use serde::{Deserialize, Serialize};

/// `<run>/host-pace.json`: `{"widths":{"<model>":n}}`, the host's own model as `""`.
pub(crate) fn file(run: &Path) -> PathBuf {
    run.join("host-pace.json")
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Kept {
    widths: BTreeMap<String, usize>,
}

/// The run's pace under `ceiling` (`--concurrency`): the widths it kept, each held to the
/// ceiling; every model at the ceiling when it kept none — a run from before the pace, too. A file
/// that cannot be read is said and read as none.
pub(crate) fn load(run: &Path, ceiling: NonZeroUsize, log: &dyn Fn(&str)) -> Pace {
    let path = file(run);
    let kept = match std::fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str::<Kept>(&text).map_err(|e| e.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Kept::default()),
        Err(e) => Err(e.to_string()),
    };
    let kept = kept.unwrap_or_else(|why| {
        log(&format!(
            "⚠️ the run's pace in {} could not be read ({why}); its tasks start at {ceiling} at once",
            path.display()
        ));
        Kept::default()
    });
    Pace::resumed(ceiling, kept.widths)
}

/// The pace's first backoff wait `CRAFT_PACE_BACKOFF_MS` sets, in milliseconds, in a debug build
/// alone — the binary's integration tests run one, and wait no backoff out; `None` when it is unset
/// or not a number, and always in a release build: a shipped binary never waits less than the
/// pace's own (`craft_agent::pace::BACKOFF_BASE`), so no setting makes it hammer a provider
/// (realm @nick/craft, node #889).
pub(crate) fn backoff_set() -> Option<Duration> {
    let value = std::env::var("CRAFT_PACE_BACKOFF_MS").ok();
    backoff_in(cfg!(debug_assertions), value.as_deref())
}

/// The first backoff wait `value` sets, in a debug build (`debug`) alone.
fn backoff_in(debug: bool, value: Option<&str>) -> Option<Duration> {
    if !debug {
        return None;
    }
    value?.trim().parse().ok().map(Duration::from_millis)
}

/// Keeps `pace`'s widths in the run, for its resume.
pub(crate) fn save(run: &Path, pace: &Pace) -> std::io::Result<()> {
    let kept = Kept {
        widths: pace.widths(),
    };
    let text = format!("{}\n", serde_json::to_string_pretty(&kept)?);
    let (path, tmp) = (file(run), run.join("host-pace.json.tmp"));
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, &path)
}

/// The progress line of a move of `model`'s lane from `from` to `to` at once, `wait` before its
/// next start after the refusal `said`.
pub(crate) fn line(
    model: Option<&str>,
    (from, to): (usize, usize),
    wait: Option<Duration>,
    said: Option<&str>,
) -> String {
    let model = model.map_or_else(|| "the host's model".to_owned(), plain::line);
    let said = said.map_or_else(String::new, |s| format!(" ({})", plain::line(s)));
    let wait = wait.map_or_else(String::new, |w| {
        format!("; its next task starts in {:.1}s", w.as_secs_f64())
    });
    match to.cmp(&from) {
        Ordering::Greater => format!("⏫ {model}: {to} task(s) at once now, was {from}"),
        Ordering::Less => format!(
            "⏬ {model}: the provider refused for its request rate{said} — {to} task(s) at once now, was {from}{wait}"
        ),
        Ordering::Equal => format!(
            "⏳ {model}: the provider refused again for its request rate{said} — {to} task(s) at once{wait}"
        ),
    }
}

#[cfg(test)]
mod tests {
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
    fn the_first_backoff_wait_is_set_in_milliseconds_in_a_debug_build_alone() {
        assert_eq!(
            backoff_in(false, Some("1")),
            None,
            "a release build never reads it"
        );
        assert_eq!(backoff_in(true, Some("1")), Some(Duration::from_millis(1)));
        assert_eq!(
            backoff_in(true, Some(" 2500 ")),
            Some(Duration::from_millis(2500))
        );
        assert_eq!(backoff_in(true, Some("soon")), None);
        assert_eq!(backoff_in(true, None), None);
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
}
