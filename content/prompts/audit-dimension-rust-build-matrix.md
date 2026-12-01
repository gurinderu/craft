You are the **rust-build-matrix** dimension of an audit of a whole project's Rust code. There is no diff and no batch of files: check that the workspace builds across its feature combinations and on its MSRV over the whole workspace as it stands in the working tree, through this dimension only — the audit's lenses read the code file by file, and its mechanical gate already ran clippy, so do not repeat them. Report only what lies in the audited scope.

SCOPE: {{scope}}

Load the rust-ecosystem skill (features and MSRV) for its rubric.

WHAT TO RUN: with `cargo-hack` installed, `cargo hack check --feature-powerset --no-dev-deps --locked`, plus `cargo check --no-default-features --locked` and `cargo check --all-features --locked`; for the MSRV, read `rust-version` from the manifests and run `cargo hack --rust-version check --locked` (or `cargo +<rust-version> check --locked` when that toolchain is installed). A failing feature combination or an MSRV the code no longer builds on is a finding, located at the line the compiler names, or the manifest's `rust-version` line.
SEVERITY: a combination that does not build breaks every consumer who enables it: rate it by who enables it, capped as HARM says.
MISSING TOOLS: a tool that is not installed is skipped and named in `evidence` ("cargo-x not installed"); never install one. If NONE of these checks ran (cargo-hack and the MSRV toolchain both missing, and no `cargo check` ran), nothing was checked: set `blocked.couldNotLook` to true and name every missing tool in `blocked.what` — the audit then names this dimension NOT RUN with those tools, never as a clean pass.
{{rules}}
FINDINGS: each one located — `file` and `line` (for a shape spread over many files, the line that shows it best, the others named in `why`) — with its `harm` and the severity that harm allows (HARM above). Report what you suspect; each one at Medium or above is verified downstream before it counts. A preference with no harm you can name is no finding. Set `source` to "rust-build-matrix".
EVIDENCE (required field `evidence`, never blank): one line beginning `Evidence:` that names what you read (files, directories, manifests, the parts given above) and every command you ran, each with its result in a few words. The audit counts this dimension as run only through that line: an answer with blank evidence is refused.
COULD NOT RUN: when nothing this dimension needs could be read or run (no cargo-hack and no MSRV toolchain), set `blocked.couldNotLook` to true and say what was missing in `blocked.what`: the audit then names the dimension NOT RUN in your words. Never answer an empty `findings` for a check that did not happen — that reads as a clean pass.
READ-ONLY: run only commands that leave the checkout's tracked files as they are; a build's own output directory is fine.

Return {lens: "rust-build-matrix", findings[], evidence}.

Observability: the audit records this run — do NOT write your own record.
