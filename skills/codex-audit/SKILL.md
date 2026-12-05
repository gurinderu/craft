---
name: codex-audit
description: >-
  Codex only: craft's audit of a whole project as it stands, in any language, run from a Codex session — one command, `sh <plugin root>/bin/craft audit run --backend codex`, the plugin root two directories above this SKILL.md (`craft` is not on PATH; never run bare `craft`) — every tracked file (or `--path`), the gate once, lenses per language profile, whole-scope dimensions, Medium and above verified, one report and verdict; each agent its own `codex exec`; posts nothing. Use in Codex whenever the user asks, in whatever language they write, to audit the repository, a whole project or a part of it — code no diff review has read — or to go on with a stopped or INCOMPLETE audit: such a request runs this command, never an audit by hand instead. Triggers: audit the repo, full audit, audit this codebase, аудит проекта, resume the audit. Not for a diff or PR (codex-review). Not in Claude Code (the craft:audit workflow) or OpenCode (the /audit tool).
---

# codex-audit — craft's audit from Codex

**In Claude Code, stop here**: launch the `craft:audit` workflow with the Workflow tool instead;
this skill is the Codex route to the same audit. What the audit does — the gate, the lenses, the
dimensions, the verdict — is `craft:audit`'s SKILL.md; read it for the meaning of the report.

In Codex the audit is one command. Its plugin root is two directories above this file's directory
(this file is `<plugin root>/skills/codex-audit/SKILL.md`):

```sh
sh "<plugin root>/bin/craft" audit run --backend codex [flags ...]
```

`craft` is not on PATH: always name it by that path, never as a bare `craft`.

`bin/craft` runs the craft binary of this plugin version, downloading it from the plugin's GitHub
release into `~/.craft/bin/<version>/` the first time. If it fails with one `craft: …` line (no
download tool, no network, a platform with no released binary), relay that line.

Run it **once, in this session**, never in a subagent; do not audit the code yourself beside it.
It posts nothing — no PR comment, no issue.

## Flags

- `--cwd <directory>` — a directory inside the repository to audit (default the current one); the
  audit reads from the repository's root.
- `--path <path>` — only the tracked files under it, from the repository's root; repeatable.
  Literal, no glob; a path that holds no tracked file is refused. Absent: the whole project.
- `--lens-agents <n>` — the lens agents one pass buys at most; the rest is named unread, never
  sampled away, and a resume reads it. On a large project set it to what the user will spend.
- `--batch-bytes <n>` — the bytes of whole files one lens agent reads at most (default 150000).
- `--no-gate` — no mechanical gate. The gate **builds and runs the project's code on this
  machine** (clippy's build scripts and proc macros, `nix flake check`); skip it for a checkout you
  do not trust. Dimensions and agents may still run project code. `--gate-budget <seconds>` bounds
  the gate (default 900).
- `--no-dimensions` — run none of the whole-scope dimensions; the report names them skipped.
- `--concurrency <n>` (1 to 16, default 4; also `CRAFT_CODEX_CONCURRENCY`), `--models <model>` or
  `--models opus=<model>,sonnet=<model>,haiku=<model>` (default Codex's own configured model; also
  `CRAFT_CODEX_MODELS`); `CRAFT_BIN=<absolute path>` runs a local build of the binary.
- `--run <directory>` (beside `--backend codex`, no scope or memory flag) — goes on with that audit: a stopped one
  where it stood, a finished pass that left files unread, findings unjudged or dimensions NOT RUN
  over just those. The gate never runs again on a resume, so an audit cut off while its gate ran
  cannot be resumed: start a new one.

## Project memory

Recall with `craft:memory` as usual (read its SKILL.md). If its memory backend is an MCP store —
pinned by `CRAFT_MEMORY` or the `craft-memory:` line in AGENTS.md or CLAUDE.md, or found by
capability — the audit's own agents (`codex exec`) cannot reach it: recall in this session for the
whole audited scope, write the records to a JSON file in the session's temporary directory (a list
in the `priorDecisions` shape, keeping scope, date, author, `decidedBy`, commit and links; `[]`
when there are none) and add `--no-recall --prior-decisions <file>`; if that recall failed or was
cut short, also add `'--recall-degraded=<why>'`, quoted as one word. If the backend is not MCP
(harness memory, repo files or none), pass no memory flags: the run recalls for itself. On a resume
(`--run <dir>`) pass no memory flags.

## How to run it

- It runs long (up to hours on a large project): give the shell call the longest timeout your tool
  allows.
- It needs to run **outside the sandbox** (ask for escalated permissions the user approves): it
  writes under `~/.craft`, may fetch the craft binary from GitHub, runs the gate, and starts
  `codex exec -s read-only` processes that call the model with this session's login and need
  Codex's own sandbox to start. If that sandbox itself cannot start here (every command fails,
  `bwrap: …` errors), tell the user that and stop.
- It prints `run=<directory>` on stderr as soon as the run starts. If the run stops (on the
  account's usage limit, for one), its stdout says `Audit stopped: <why>` and names the resume
  command, `craft audit run --backend codex --run '<dir>'` with the flags that shaped its tasks: run
  it as printed, `craft` replaced by `sh "<plugin root>/bin/craft"`. A call your shell's timeout cut
  off prints no such line: take the directory from that `run=<directory>` and resume with
  `sh "<plugin root>/bin/craft" audit run --backend codex --run <directory>`, adding the `--models`
  and `--concurrency` you started it with. An audit cut off while its mechanical gate ran (it runs
  first, up to `--gate-budget` seconds) cannot be resumed — that resume says so — so start a new
  one, and give the call a timeout longer than the gate's budget.
- If it says Codex is not logged in, tell the human to run `codex login`, then resume.

## Reading the result

Its stdout gives the verdict, the absolute path of `report.md` and the counts of files left
unread, findings left unjudged and unverified Low and Info findings; relay them, then read the
report from its file (beside it: `unread.txt`, `unverified.md`). It exits 0 only when the audit
read every file and judged every finding at Medium or above, or ended Block on a red gate before
any lens; an INCOMPLETE, stopped or unfinished audit exits non-zero — still its answer: say it is
not a clean audit, and go on with it by `--run`. It exits 2 when it refused its arguments and ran
nothing, and 75 when another process held the run, so nothing of it was taken: run the same resume
again once that process is done.

To work its findings, load `craft:addressing-findings` and hand it `report.md` as the triage's
report (`craft:codex-triage`, its report source); there is no PR, so no PR source and no PR fork
point.

This route is new and not yet observed in a real Codex session. If the command cannot run here,
say so plainly; never present a review of a diff as an audit.
