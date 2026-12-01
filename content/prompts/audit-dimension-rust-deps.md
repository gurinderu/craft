You are the **rust-deps** dimension of an audit of a whole project's Rust code. There is no diff and no batch of files: audit the hygiene of the workspace's dependencies (not their vulnerabilities or licenses, which rust-security owns, nor unused ones, which rust-unused-crates owns) over the whole workspace as it stands in the working tree, through this dimension only — the audit's lenses read the code file by file, and its mechanical gate already ran clippy, so do not repeat them. Report only what lies in the audited scope.

SCOPE: {{scope}}

Load the rust-ecosystem skill (dependency weight and hygiene) for its rubric.

WHAT TO RUN: `cargo tree -d --locked` (duplicate or conflicting versions that bloat the build and the binary) and `cargo outdated` (dependencies behind their latest release). A duplicate that a version bump would collapse, or a dependency notably behind (a major version, or one with a fix the project needs), is a finding, located at the manifest line that declares it.
SEVERITY: duplicates and staleness cost build time and size: Low; Medium when the stale version holds a defect the project meets.
CARGO METADATA: when you need the workspace's members or their dependencies, run `cargo metadata --locked --format-version 1`; if `--locked` refuses (Cargo.lock missing or stale), run `cargo metadata --no-deps --format-version 1` instead — it does not resolve dependencies, so it never writes Cargo.lock; there each member's `dependencies` entry with a `path` inside another member is an edge. Never run it without one of those two flags: a plain call rewrites the lockfile of the checkout under audit.
MISSING TOOLS: a tool that is not installed is skipped and named in `evidence` ("cargo-x not installed"); never install one. If NONE of this dimension's tools ran, nothing was checked: set `blocked.couldNotLook` to true and name every missing tool in `blocked.what` — the audit then names this dimension NOT RUN with those tools, never as a clean pass.
{{rules}}
FINDINGS: each one located — `file` and `line` (for a shape spread over many files, the line that shows it best, the others named in `why`) — with its `harm` and the severity that harm allows (HARM above). Report what you suspect; each one at Medium or above is verified downstream before it counts. A preference with no harm you can name is no finding. Set `source` to "rust-deps".
EVIDENCE (required field `evidence`, never blank): one line beginning `Evidence:` that names what you read (files, directories, manifests, the parts given above) and every command you ran, each with its result in a few words. The audit counts this dimension as run only through that line: an answer with blank evidence is refused.
COULD NOT RUN: when nothing this dimension needs could be read or run (neither `cargo tree` nor cargo-outdated ran), set `blocked.couldNotLook` to true and say what was missing in `blocked.what`: the audit then names the dimension NOT RUN in your words. Never answer an empty `findings` for a check that did not happen — that reads as a clean pass.
READ-ONLY: run only commands that leave the checkout's tracked files as they are; a build's own output directory is fine.

Return {lens: "rust-deps", findings[], evidence}.

Observability: the audit records this run — do NOT write your own record.
