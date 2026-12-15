//! The step protocol (realm @nick/craft, node #453), apart from what any one kind of run does with
//! it: the binary decides what work a run needs and starts no agent; the host runs the tasks each
//! step hands out and submits their answers, and the next step reads them. This crate holds what
//! every kind shares — the task ([`Task`]), its files and how it travels ([`handoff`]), the answer
//! taken back, checked against its schema and asked for again ([`take`], [`validate`]), the notes
//! of a round its host could not submit ([`noted`]), the record of a run the binary never finished
//! ([`unfinished`]), the mark of a stop a recovery ended a run on ([`recovered`]), the pending step
//! ([`wire`]), and the Claude Code Workflow driver's launch plans and observations ([`claude`]) —;
//! a kind (the review, `craft-review`) brings its own phases, its task kinds, agents and fields
//! ([`Kind`]) and its finished step.

mod aside;
pub mod claude;
pub mod handoff;
mod kind;
pub mod ledger;
pub mod left;
pub mod limit;
mod model;
pub mod noted;
pub mod recovered;
pub mod stop;
pub mod take;
mod task;
#[cfg(test)]
mod test_kind;
pub mod unfinished;
pub mod validate;
pub mod wire;

pub use handoff::{Aside, HandoffError, Unmoved};
pub use kind::Kind;
pub use model::Model;
pub use take::Hold;
pub use task::{Counted, MAX_RETRIES, Task, TaskState};
