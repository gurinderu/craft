//! Each dimension, its model and the agent it runs on: the language-independent ones on the host's
//! task agent, the Rust ones on the agents the retired `rust-audit` workflow gave them where craft ships
//! one (a host lacking it runs the bare prompt and says so, as any task naming an agent).

use craft_review::agent::AgentKind;
use craft_step::Model;

/// One dimension.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dim {
    pub name: &'static str,
    pub model: Model,
    pub agent: Option<AgentKind>,
}

/// The language-independent dimensions, in the order their tasks are handed out.
pub const GENERAL: [&str; 4] = ["architecture", "dead-code", "duplication", "test-health"];

/// The Rust dimensions a Rust track selects, in that order.
pub const RUST: [&str; 9] = [
    "rust-security",
    "rust-miri",
    "rust-semver",
    "rust-build-matrix",
    "rust-deps",
    "rust-unused-crates",
    "rust-crate-decomposition",
    "rust-tests-cov",
    "rust-contracts",
];

/// The dimension whose every finding is a candidate a verifier must judge, whatever its severity.
pub const UNUSED_CRATES: &str = "rust-unused-crates";

const fn dim(name: &'static str, model: Model, agent: Option<AgentKind>) -> Dim {
    Dim { name, model, agent }
}

const ALL: [Dim; 13] = [
    dim("architecture", Model::Opus, None),
    dim("dead-code", Model::Sonnet, None),
    dim("duplication", Model::Sonnet, None),
    dim("test-health", Model::Sonnet, None),
    dim(
        "rust-security",
        Model::Opus,
        Some(AgentKind::RustSecurityScanner),
    ),
    dim("rust-miri", Model::Opus, Some(AgentKind::RustMiri)),
    dim("rust-semver", Model::Sonnet, None),
    dim("rust-build-matrix", Model::Sonnet, None),
    dim("rust-deps", Model::Sonnet, None),
    dim(UNUSED_CRATES, Model::Sonnet, None),
    dim(
        "rust-crate-decomposition",
        Model::Opus,
        Some(AgentKind::RustArchitectureReviewer),
    ),
    dim("rust-tests-cov", Model::Sonnet, None),
    dim("rust-contracts", Model::Opus, Some(AgentKind::RustReviewer)),
];

/// The dimension `name`.
#[must_use]
pub fn spec(name: &str) -> Option<&'static Dim> {
    ALL.iter().find(|d| d.name == name)
}

#[cfg(test)]
mod tests {
    use super::{ALL, GENERAL, RUST, spec};

    #[test]
    fn every_dimension_named_has_one_entry_and_every_entry_is_named() {
        let named: Vec<&str> = GENERAL.iter().chain(RUST.iter()).copied().collect();
        assert_eq!(named.len(), ALL.len());
        for n in named {
            assert_eq!(spec(n).map(|d| d.name), Some(n));
        }
        assert!(spec("unknown-dimension").is_none());
    }

    #[test]
    fn the_rust_tool_dimensions_run_on_the_agents_rust_audit_gives_them() {
        use craft_review::agent::AgentKind;
        let agent = |n: &str| spec(n).and_then(|d| d.agent);
        assert_eq!(agent("rust-security"), Some(AgentKind::RustSecurityScanner));
        assert_eq!(agent("rust-miri"), Some(AgentKind::RustMiri));
        assert_eq!(
            agent("rust-crate-decomposition"),
            Some(AgentKind::RustArchitectureReviewer)
        );
        assert_eq!(agent("architecture"), None);
    }
}
