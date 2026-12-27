You are the **rust-contracts** dimension of an audit of a whole project's Rust code. There is no diff and no batch of files: review the call contracts between workspace crates as they stand in the working tree. Read both endpoints of every intra-workspace dependency edge touching the audited scope; do not select only changed crates or sample edges. Report findings at locations inside the audited scope, reading other endpoints as context. The lenses read individual files and the mechanical gate already ran clippy, so do not repeat them.

SCOPE: {{scope}}

Load the rust-review skill (the api-design pass), the rust-review/errors.md rubric (error contracts), and the rust-review/traits.md rubric (trait laws).

BUILD THE EDGE LIST: locate the workspaces owning the audited Rust files, including nested ones. For each, use `cargo metadata --locked --format-version 1`. If that refuses because Cargo.lock is missing or stale, use `cargo metadata --no-deps --format-version 1`; it does not resolve dependencies or rewrite the lockfile. With the latter, a member's dependency whose `path` identifies another member is an edge. Include normal, build and dev dependencies and feature/target-conditioned edges; resolve dependency aliases to the package they name. Never run metadata without one of those two flags. Enumerate every intra-workspace dependency edge as caller → callee, where both ends are workspace members and caller depends on callee. A failed or partial graph is not an empty graph: name any edges or workspaces you could not establish or inspect.

FOR EACH EDGE: does the caller use the callee's PUBLIC API the way its contract intends? Read the declarations and actual call sites on both sides. Check signatures and types at the boundary, error and panic contracts, documented invariants and trait laws, and the semver/breaking-change compatibility of the callee's public surface against the caller's usage. Inspect feature/cfg gates and re-exports that alter that contract. Name caller → callee and the mismatched promise/use in each finding. The rust-semver dimension checks published release baselines; here judge the actual workspace consumer and provider together.

NO EDGES: a successfully read workspace with no intra-workspace edges is a valid empty result; say which manifests and metadata established that. Do not treat missing metadata or unread endpoints as evidence of no edges. If the graph or the endpoint contracts could not be inspected, set `blocked.couldNotLook` to true and explain the missing coverage in `blocked.what`, retaining any findings from the edges you did inspect. Never install a tool.
{{rules}}
FINDINGS: each one located — `file` and `line` of the broken contract or caller misuse, with the other endpoint named in `why` — with its `harm` and the severity that harm allows (HARM above). Report what you suspect; each one at Medium or above is verified downstream before it counts. A preference with no harm you can name is no finding. Set `source` to "rust-contracts".
EVIDENCE (required field `evidence`, never blank): one line beginning `Evidence:` naming every command run and its result, manifests read, and each caller → callee edge checked with the declaration and call-site files inspected. Distinguish a complete empty graph from an unavailable one; name every uninspected edge instead of claiming whole-scope coverage.
COULD NOT RUN: set `blocked.couldNotLook` to true and explain in `blocked.what` when the required graph or contracts could not be inspected; the audit names this dimension NOT RUN, never a clean pass.
READ-ONLY: leave the checkout's tracked files unchanged. Never regenerate Cargo.lock, edit APIs or patch callers during this pass.

Return {lens: "rust-contracts", findings[], evidence}.

Observability: the audit records this run — do NOT write your own record.
