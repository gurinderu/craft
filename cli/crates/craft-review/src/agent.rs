//! What a task asks of the host's agent, in host-neutral tokens: which agent kind it runs on and
//! which model. Each host maps a token to its own name (for the Claude Code driver the binary
//! plans it, `craft_step::claude::plan`: `rust-reviewer` is `craft:rust-reviewer`, `nix-reviewer` is
//! `craft:nix-reviewer`); a profile naming a token this enum lacks is refused when it is read.

use serde::{Deserialize, Serialize};

/// The agent a task runs on, when not the host's default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AgentKind {
    /// The Rust reviewer, for a profile that names it as its lens agent: no shipped profile does,
    /// its lenses run on the host's task agent.
    RustReviewer,
    /// The Nix reviewer, for a profile that names it as its lens agent: no shipped profile does.
    NixReviewer,
    /// The Rust security scanner an audit's `rust-security` dimension runs on (realm @nick/craft,
    /// node #774).
    RustSecurityScanner,
    /// The Miri runner of an audit's `rust-miri` dimension.
    RustMiri,
    /// The Rust architecture reviewer of an audit's `rust-crate-decomposition` dimension.
    RustArchitectureReviewer,
}

/// The model a task runs on, a token every kind of run shares.
pub use craft_step::Model;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_tokens_are_host_neutral_and_unknown_ones_are_refused() {
        assert_eq!(json!(AgentKind::RustReviewer), json!("rust-reviewer"));
        assert_eq!(json!(AgentKind::NixReviewer), json!("nix-reviewer"));
        assert_eq!(
            json!(AgentKind::RustSecurityScanner),
            json!("rust-security-scanner")
        );
        assert_eq!(json!(AgentKind::RustMiri), json!("rust-miri"));
        assert_eq!(
            json!(AgentKind::RustArchitectureReviewer),
            json!("rust-architecture-reviewer")
        );
        assert_eq!(json!(Model::Opus), json!("opus"));
        serde_json::from_value::<AgentKind>(json!("craft:rust-reviewer")).unwrap_err();
        serde_json::from_value::<Model>(json!("gpt")).unwrap_err();
    }

    /// Each kind with the Claude Code agent it must launch as, from one list of arms: the match it
    /// makes has no wildcard, so a variant added to the enum fails to compile until it is named
    /// here, and naming it puts it in `EVERY` too.
    macro_rules! every_kind {
        ($($kind:ident => $name:literal),+ $(,)?) => {
            fn claude_code_name(kind: AgentKind) -> &'static str {
                match kind {
                    $(AgentKind::$kind => $name),+
                }
            }

            const EVERY: &[AgentKind] = &[$(AgentKind::$kind),+];
        };
    }

    every_kind! {
        RustReviewer => "craft:rust-reviewer",
        NixReviewer => "craft:nix-reviewer",
        RustSecurityScanner => "craft:rust-security-scanner",
        RustMiri => "craft:rust-miri",
        RustArchitectureReviewer => "craft:rust-architecture-reviewer",
    }

    #[test]
    fn every_agent_kind_is_planned_on_its_own_craft_agent_in_claude_code() {
        use craft_step::claude::plan::{Fallback, is_shipped, plan, shipped};
        let named: std::collections::BTreeSet<_> =
            EVERY.iter().copied().map(claude_code_name).collect();
        assert_eq!(named.len(), EVERY.len(), "each kind listed once");
        for &kind in EVERY {
            let token = json!(kind);
            let token = token.as_str().unwrap();
            let name = claude_code_name(kind);
            assert_eq!(shipped(token), Some(name), "{token}");
            assert!(is_shipped(name), "{name}");
            let p = plan(
                &json!({"kind": "dimension", "model": "opus", "agentType": token}),
                |_| false,
            );
            assert_eq!(p.agent.as_deref(), Some(name), "{token}");
            assert_eq!(
                (p.fallback, p.instead_of),
                (Fallback::DefaultDegraded, None),
                "{token}"
            );
        }
    }
}
