//! The built driver publishes an independently readable retained history (#818, #819).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "fixture failures must fail their owning test"
)]
#[expect(
    dead_code,
    unused_imports,
    reason = "reuse the native audit carrier's fixtures"
)]
#[path = "audit_run/fixture.rs"]
mod audit_fixture;
mod common;
#[path = "monitor/endings.rs"]
mod endings;
#[path = "monitor/grouping.rs"]
mod grouping;
#[path = "audit_run/host.rs"]
mod host;
#[expect(
    dead_code,
    reason = "the native carriers' output readers read the last event through it"
)]
#[path = "../../../test-support/last_event.rs"]
mod last_event;
#[cfg(target_os = "linux")]
#[path = "monitor/live.rs"]
mod live;
#[path = "monitor/native.rs"]
mod native;
#[cfg(target_os = "linux")]
#[expect(
    dead_code,
    reason = "the review fixture marks its processes through it"
)]
#[path = "../../../test-support/ours.rs"]
mod ours;
#[expect(dead_code, reason = "reuse the native audit carrier's output readers")]
#[path = "audit_run/output.rs"]
mod output;
#[path = "../../../test-support/stream.rs"]
mod stream;
#[expect(dead_code, reason = "reuse the native triage carrier's fixtures")]
#[path = "triage_run/fixture.rs"]
mod triage_fixture;

use craft_store::monitor::{Observed, read};
use std::path::Path;

fn executions(store: &Path) -> Vec<Observed> {
    let (found, warnings) = read(store).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    found
}
