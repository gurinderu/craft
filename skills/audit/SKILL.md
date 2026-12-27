---
name: audit
description: >-
  Audit a whole project in any language through `craft:audit`: every tracked file, Rust/Nix gate once (red: Block), language-profile batches and whole-scope dimensions (architecture, dead code, duplication, test health; Rust checks too); Medium and above verified, one report and verdict. Reuses review memory once; OpenCode callers recall first and pass records or a degraded reason. No sampling: unread files and interrupted checks stay INCOMPLETE for run=; unavailable tools stay NOT RUN/Warning without retry. Posts nothing; findings go to addressing-findings. Claude Code: main session's Workflow tool, never a subagent; OpenCode: audit tool (/audit); Codex: codex-audit skill. For code no diff review read — a release, a repo taken over, a part (path=). Triggers: audit the repo, full audit, audit the whole project, audit this codebase, аудит проекта. Not for a diff or PR (review).
---

# audit — the whole project, as it stands

A review reads a diff; the audit reads the code. It asks the craft binary to list the
repository's git-tracked files (or those under the paths you give), hands each to the language
profile the review would (Rust, Nix, SQL, or the general lenses for any other language), cuts
each profile's files into batches of whole files, runs the mechanical gate once over them, and
runs each lens that judges code as it stands over each batch. Every finding at Medium and above is verified before it counts; Low and
Info are held apart, unverified. Severity is held by the finding's harm alone — there is no
"outside the diff" here: every finding is about the code as it is. So a broken form rule the
repository writes down (file or function size, layout, naming, style) is at most Medium in an
audit: no change brought it, and alone it never blocks. Any other written rule is judged as the
review judges it.

## The mechanical gate

Before any lens, the binary runs the gate of each profile that has one, once over the whole
audited scope — the review's own gate: for Rust, clippy with the project's lint levels, a
pedantic and nursery pass, and semgrep with the repository's own rules (`semgrep/` or
`.semgrep/`); for Nix, `nix flake check`, statix and deadnix. There is no change to measure
against, so every line of every audited file counts as changed, and clippy lints every package
holding an audited file — one run over the members `cargo metadata` lists for each workspace
(`--workspace` for a whole project's top-level workspace), every other package by its own
manifest, with no cap on how many packages:

- **Red** — a compile error, a lint the project denies, or a red flake check in any of them: the
  verdict is Block and no lens runs. The report names the gate's failed checks and each lens
  NOT RUN (gate red). Fix the gate and start a new audit; a `run=` resume runs no lens over it.
- **Unknown** — a seed tool missing, past the budget or silent, a package clippy did not lint
  (named in the verdict's line), a stale `Cargo.lock` (the gate runs `--locked`: the audit writes
  no tracked file of the checkout), or a build this machine could not make: a clean verdict is held at
  Warning, and the report says why. A green CI check is reported
  beside it, never counted for it.
- **Pass** or **nothing to gate** caps nothing.

Each tool diagnostic is a finding of its profile: the lenses of its files are told it is already
found, and one at Medium and above (semgrep's WARNING or ERROR) goes to a verifier told how the
gate ran the tool, which repeats it. The gate runs inside the start, within 540 seconds in the
workflow (what one Bash call leaves it; the binary's own `craft audit run` gives it 900). A resume
never runs the gate again; a start stopped during the gate opens no lens, and is gone on with only
by a new audit — `run=` on it says so instead of resuming.

## The dimensions

Beside the lenses, outside the `lensAgents` budget and after the gate (none over a red one), the
audit hands out one agent per **dimension**, each over the whole audited scope at once:

- in any language: **architecture** (cycles between directories, layer leaks, god modules),
  **dead-code**, **duplication** and **test-health**. When `codebase-memory-mcp` answers, the
  binary indexes the checkout as the review does and gives architecture the calls between
  directories and their cycles, dead-code the functions no caller outside a test file calls, and
  test-health those no test file calls — counts and short lists, leads to confirm in the code;
  without it, the prompt says so and the agent builds its picture itself;
- with Rust: **rust-security** (cargo-audit, cargo-deny, cargo-geiger, on
  the `craft:rust-security-scanner` agent), **rust-miri** (only when an audited file holds `unsafe`, on
  `craft:rust-miri`), **rust-semver** (only for a library crate meant for publishing),
  **rust-build-matrix**, **rust-deps**, **rust-unused-crates** (each candidate goes to a verifier
  told to prove it used), **rust-crate-decomposition** (on `craft:rust-architecture-reviewer`),
  **rust-tests-cov** (coverage with cargo-llvm-cov when installed, rustdoc and doctests), and
  **rust-contracts** (on `craft:rust-reviewer`, every intra-workspace dependency edge touching the
  scope, reading the caller and callee together). A host without one of those agents runs the
  bare prompt and says so. Tests/coverage names every unavailable check and runs the others;
  it runs no mutation testing. Contracts names each edge inspected and any uninspected endpoint.

Each answers with what it read and ran (`evidence`); its findings are verified from Medium up as
a lens's are. One that did not run is **NOT RUN** with its reason and holds a clean verdict at
Warning. Interrupted execution or missing evidence leaves the pass INCOMPLETE and `run=` retries
it. An explicit unavailable-tool answer is not retried: start a new audit after the environment
changes. Missing mandatory installed criteria stays INCOMPLETE. Miri and semver where the project does not need them are
named "not needed". `dimensions=false` runs none, and the report names them skipped.

## Decision memory

The audit recalls the project's decision memory once for the audited paths, including unchanged
files, and merges it with `priorDecisions`. After verification it uses the review's decision and
rule policy: applied decisions, deferrals, rule coverage, re-raised findings and memory provenance
stay visible in the report and record. A resume reuses the saved recall and pending judge work.
Runs saved before memory was introduced continue without adding a recall.

**OpenCode:** with an MCP store the project pins, the audit's recall runs on craft's `memory-recall` agent, offered
the session's tools whose names read, so it reads that store itself; pass records as below only to add them. With
a backend that is not MCP it recalls on `review-task` as before; an MCP store found by capability and not pinned is
out of its reach, so recall it in the calling session as for pi below. Where the OpenCode does not list
that agent and the project pins an MCP store, the binary refuses a new audit given no memory.

**pi:** `pi -p` tasks cannot read an MCP store. Before a new audit, use `craft:memory`
in the calling session to recall records for the whole audited scope. Write the records as a JSON
list in the session's scratch directory and pass its absolute path as `prior-decisions`, with
`recall="false"`. Preserve the memory record fields, including scope, date, author, `decidedBy`,
commit and links when present. An empty successful recall is `[]`; if the pinned store cannot be
read, also pass `recall-degraded` with that reason. Do not fall back to another store. The report
then says memory was not read rather than presenting an empty recall as success. On `run=`, pass
only the run directory; do not recall again.

The direct native CLI accepts the same input as `--no-recall --prior-decisions <file>` and
`--recall-degraded=<reason>`. Without `--no-recall` it asks the selected host to recall: access to
the configured store depends on that host — OpenCode's `memory-recall` agent reaches it, pi's and
Codex's tasks do not. With a pinned MCP store, a host that cannot reach it and neither flag given, it
refuses to start and names the fix.

## When to use

- The whole project, or a part of it, was never read by a review — a repository you take over,
  code before a release, a module nobody has looked at in a long time.
- Any language: one audit covers every profile the project's files fall under, in one run.
- **Not** for a change: a branch or a PR goes to the `craft:review` workflow, which reads the
  diff and builds on earlier rounds.

## Launch

In Claude Code the main session launches the `craft:audit` workflow: it needs the Workflow tool, which a
subagent does not have. In Codex the `craft:codex-audit` skill runs the same audit through the craft binary
(`craft audit run --backend codex`), each task its own `codex exec`, with the binary's flags and memory as that
skill says. In OpenCode the `audit` tool (`/audit`) runs the same audit through the
craft binary (`craft audit run --backend opencode`), each task a child session of the calling session;
its arguments are the binary's flags by name — `path` (space-separated), `batch-bytes`, `lens-agents`,
`cwd`, `run`, and `dimensions` (`false` for `--no-dimensions`) — and it answers with the binary's own lines (below).
On OpenCode 2.x the call may say only that the run started: the answer then arrives by itself as a
`<background-result kind="craft-audit" …>` message — do not poll or call again, and leave the audited files as they
are until it is there.
In pi the `craft_audit` tool runs it the same way (`craft audit run --backend pi`), each task its own `pi -p`
process, with the same arguments and pi's own `thinking`. The workflow's arguments, all optional:

| Argument | What it does |
|---|---|
| `path` | One path from the repository root, or a list (`path=["src","lib"]`): only the tracked files under them. Literal, no glob, no `..`. A path that holds no tracked file is refused, so a typo never reads as a clean audit. Absent: the whole project. |
| `batchBytes` | The bytes of whole files one lens agent reads at most (default 150000); a larger file is read alone. |
| `lensAgents` | The lens agents one pass buys at most, in order. Absent: one of each lens over each batch. The rest is counted unread, never sampled away. |
| `gate` | `false` skips only the mechanical gate. Dimensions and agents can still run project code, including builds and tests; this flag does not make an untrusted checkout safe to audit. Run such an audit only in a suitably isolated environment. The report names the gate as skipped. Default `true`. |
| `dimensions` | `false` runs no dimension (above); the report names them skipped. Default `true`. |
| `priorDecisions` | A list of memory records to merge with recall. |
| `_recalled`, `_recallDegraded` | Launcher input: `true` skips recall after the caller read memory; a nonblank single-line reason preserves a failed recall. Use with `priorDecisions`. |
| `repo` | The absolute path of the checkout to audit; default the session's. |
| `run` | The absolute path of a run directory, alone: goes on with that audit (see below). |
| `craftBin`, `craftRoot` | A local craft build and plugin root, for working on craft itself. |

An argument it does not take, a start argument beside `run` (`gate` and `dimensions` included), a
budget that is not a positive whole number, or a `gate` or `dimensions` that is not `true` or
`false` is refused before anything runs. On a large project, set `lensAgents` to what you
are willing to spend on one pass: the audit reads what it bought, names the rest, and the next
pass reads it.

## Reading the result

The workflow returns an `## Audit` block (the OpenCode and pi tools, the same facts as lines, headed INCOMPLETE
when the binary exited non-zero) — the verdict, the absolute path of `report.md`, and the
counts: `unread` (files no answered lens read), `unjudged` (findings whose verifier died) and
`unverifiedLow` (Low and Info findings held apart). Read the report from its file; never ask the
workflow to copy it. Beside it, in the run directory:

- `report.md` — the `## Verdict` block (with the gate's line when it is red or unknown), the
  `## Gate` section, the `## Dimensions` section (each dimension ran with its findings, not
  needed, or NOT RUN with why), the findings by severity, and per profile the lenses the audit did
  not run. A finding a dimension or a lens placed on a file under none of the paths given stays,
  marked "Outside the requested scope" with why it is there, and is judged as one inside them:
  Medium and above verified, all counted in the verdict as usual.
- `unread.txt` — the files left unread, one a line, present only when there are any.
- `unverified.md` — the Low and Info findings no verifier checked.

The verdict is Block on a red gate or a confirmed Critical or High, Warning on a confirmed Medium,
an unknown gate or a dimension NOT RUN, Approve otherwise — and **INCOMPLETE** in place of Approve
(or beside a verdict) while any file is unread, any finding unjudged or any dimension NOT RUN that
could have run. The answer names the dimensions NOT RUN. An INCOMPLETE audit is not a clean one: say so, and go on with it.

## Going on with a run

Launch the `craft:audit` workflow with `run=<the run directory>` and nothing else (in OpenCode, the `audit` tool with
`run` alone; in pi, the `craft_audit` tool with `run` and the arguments its answer names beside it). It does what the run needs:

- a run stopped on the account's usage limit, or interrupted, goes on where it stood;
- a finished pass that left files unread, findings unjudged or dimensions NOT RUN opens a new pass
  over just those;
- a finished pass whose record did not land files it again.

Each finished pass files one run record of the whole audit at that point.

## The findings

The audit posts nothing — no PR comment, no issue. To work its findings, load
`craft:addressing-findings` and hand it `report.md` as the triage's `report`. There is no PR, so
leave `pr` and `prBase` out: no audit finding belongs to a PR, and whether each accepted one becomes
an issue or a fix in a branch of its own is decided there, with you.

In Claude Code, once the workflow run has ended (completed, failed or stopped — not while you may still
resume it), fold its real cost into the records it filed:
`sh "<this skill's base directory>/../../integrations/shared/craft-cli.sh" runs enrich-cost --run-id <wf_…>`,
with the run id the Workflow completion names. Best-effort: if it fails, say so in one line and go
on. If the workflow fails with `at workflow.js:<line>:<column>`, that place is in the bundled
engine: `sh "<this skill's base directory>/../../integrations/shared/craft-cli.sh" engine-map audit workflow.js:<line>:<column>`
gives it in the plugin's source.
