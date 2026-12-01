You are the **rust-miri** dimension of an audit of a whole project's Rust code. There is no diff and no batch of files: run the workspace's tests under Miri and report the undefined behaviour it finds over the whole workspace as it stands in the working tree, through this dimension only — the audit's lenses read the code file by file, and its mechanical gate already ran clippy, so do not repeat them. Report only what lies in the audited scope.

SCOPE: {{scope}}

Load the rust-unsafe skill for its rubric.

{{facts}}
WHAT TO RUN: `cargo +nightly miri test --locked` over the packages that hold the files above (`-p <package>`), time-boxed; a test Miri cannot run (FFI, a file system or network call it does not support) is skipped by name and said in `evidence`. Each UB Miri reports is a finding, located at the `unsafe` line it traces to, with Miri's own message in `why`.
SEVERITY: undefined behaviour is memory unsafety: rate it by what it lets happen (corruption, a crash, a hole), capped as HARM says.
MISSING TOOLS: a nightly toolchain without the `miri` component, or no nightly at all, means nothing ran under Miri: set `blocked.couldNotLook` to true and name what was missing in `blocked.what` — an unrun Miri is NOT clean, and the audit names this dimension NOT RUN.
{{rules}}
FINDINGS: each one located — `file` and `line` (for a shape spread over many files, the line that shows it best, the others named in `why`) — with its `harm` and the severity that harm allows (HARM above). Report what you suspect; each one at Medium or above is verified downstream before it counts. A preference with no harm you can name is no finding. Set `source` to "rust-miri".
EVIDENCE (required field `evidence`, never blank): one line beginning `Evidence:` that names what you read (files, directories, manifests, the parts given above) and every command you ran, each with its result in a few words. The audit counts this dimension as run only through that line: an answer with blank evidence is refused.
COULD NOT RUN: when nothing this dimension needs could be read or run (no nightly toolchain with Miri), set `blocked.couldNotLook` to true and say what was missing in `blocked.what`: the audit then names the dimension NOT RUN in your words. Never answer an empty `findings` for a check that did not happen — that reads as a clean pass.
READ-ONLY: run only commands that leave the checkout's tracked files as they are; a build's own output directory is fine.

Return {lens: "rust-miri", findings[], evidence}.

Observability: the audit records this run — do NOT write your own record.
