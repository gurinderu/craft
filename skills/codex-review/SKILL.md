---
name: codex-review
description: >-
  Codex only: craft's review of a diff or PR in any language, run from a Codex session — one command, `sh <plugin root>/bin/craft review run --backend codex`, the plugin root two directories above this SKILL.md (`craft` is not on PATH; never run bare `craft`) — the mechanical gate, review lenses per profile, verification, one report and an Approve/Warning/Block verdict, each review agent its own `codex exec` process. Use in Codex whenever the user asks, in whatever language they write, to review a PR, a branch or a diff before commit or merge, to re-review fix commits, or to resume a stopped review: such a request runs this command, never a review by hand instead. Triggers: review this branch, review the diff, is this mergeable, re-review the fixes, resume the review. Not in Claude Code: there the review is the craft:review workflow (Workflow tool), never this skill. Not in OpenCode: there the review is the /craft-review command (the `review` tool), never this skill and never `codex exec`.
---

# codex-review — craft's review from Codex

**In Claude Code, stop here**: launch the `craft:review` workflow with the Workflow tool instead;
this skill is the Codex route to the same review.

In Codex, the review is one command. Its plugin root is two directories above this file's
directory (this file is `<plugin root>/skills/codex-review/SKILL.md`):

```sh
sh "<plugin root>/bin/craft" review run --backend codex [flags ...]
```

`craft` is not on PATH: always name it by that path, never as a bare `craft`.

`bin/craft` runs the craft binary of this plugin version, downloading it from the plugin's GitHub
release into `~/.craft/bin/<version>/` the first time. If it fails with one `craft: …` line (no
download tool, no network, a platform with no released binary), relay that line.

Run it **once, in this session**, never in a subagent, and relay what it prints on stdout — the
`## Verdict` block, the report's path and the `## Findings` list — then read the report file it
names for the details. Do not review the diff yourself beside it.

The review never submits a GitHub review verdict: no `gh pr review --approve` or
`gh pr review --request-changes`, no approving and no merging. Its verdict goes to the user only; findings
reach the PR only through craft's `--comment`, and only when the user asked for that.

It exits 1 when the review's work was cut short (`INCOMPLETE`, `Warning (INCOMPLETE)`, …); that
is still its answer, with its `## Verdict` block: relay it, and its `## What the agents said` section when there is one — the errors the
review agents died on (a model the account does not support, for one, is fixed with `--models`). A run with nothing to review — `INCOMPLETE (empty diff)` or
`INCOMPLETE (no language profile)` — exits 0. It exits 2 when it refused its arguments and ran
nothing; the `## Verdict` block says why. It exits 75 when another process held the run, so its step
did not run: its `## Verdict` block says so; run the same command again once that process is
done.

This route is new and not yet observed running in a real Codex session. If the command cannot
run here, or fails without a `## Verdict` block, say so plainly and review the diff yourself
instead: the checklist of `craft:rust-review` (Rust), `craft:nix-review` (Nix) or
`craft:sql-review` (SQL), otherwise read the diff for defects, and report the findings by severity with file:line.

How to run it:
- It runs long (minutes to an hour on a large diff): give the shell call the longest timeout
  your tool allows.
- It needs to run **outside the sandbox** (ask for escalated permissions the user approves): it
  writes under `~/.craft`, may fetch the craft binary from GitHub, builds and runs the branch's
  code for the mechanical gate — on a Rust change also its test suite, once per mutant of the
  changed lines, up to 10 minutes (`--no-gate` turns both off for a branch you do not trust), and
  starts `codex exec -s read-only` processes that call the model with this session's login and
  need Codex's own sandbox to start. If that sandbox itself cannot start here (every command
  fails, `bwrap: …` errors), tell the user that and stop.
- It prints `run=<directory>` on stderr as soon as the run starts. If the call is cut off or the
  run stops on the usage limit, resume it with `--run <that directory>` (beside
  `--backend codex`): a stopped run's answer prints that line as `craft review run --backend codex --run '<dir>' …`,
  with the flags that shaped its tasks; run it as printed, `craft` replaced by `sh "<plugin root>/bin/craft"`.
  A call your shell's timeout cut off prints no answer: take the directory from `run=` and add the
  `--models` and `--concurrency` you started it with.
- If it says Codex is not logged in, tell the human to run `codex login`, then resume.

Project memory: recall with `craft:memory` as usual (read its SKILL.md). If its memory backend is
an MCP store — pinned by `CRAFT_MEMORY` or the `craft-memory:` line in AGENTS.md or CLAUDE.md, or
found by capability — the review's own agents (`codex exec`) cannot reach it: recall in this
session for the diff's paths, write the records to a JSON file in the session's temporary
directory (a list in the `priorDecisions` shape, `[]` when there are none) and add
`--no-recall --prior-decisions <file>`; if that recall failed or was cut short, also add
`'--recall-degraded=<why>'`, quoted as one word. If the backend is not MCP (harness memory, repo
files or none), pass no memory flags: the run recalls for itself. On a resume (`--run <dir>`) pass
no memory flags.

Flags:
- `--cwd <repository>` (default: the current directory), `--base <ref>` (default: the
  merge-base with origin's default branch), `--depth light|full`, `--path <directory>`.
- Re-review of fix commits: `--base <the commit the review was made on> --delta --full-every 0 --depth light --extra-lenses off` (no `--fresh`: the run chains to the branch's newest earlier round and judges again the findings it left open that the fixes could have touched, the others staying open and counted; `--delta`: a clean re-review of fix commits reads Warning, never Approve — Approve comes only from a full review). `--delta` needs a base after the merge-base: with the merge-base or an older commit — or no `--base` and no earlier round of the branch — the binary refuses it before anything runs, since that round would review the whole branch. Run it as step 7 of `craft:addressing-findings` says: a merge of origin's default branch since the review keeps this chained delta, the binary reading it from a synthetic base and its report naming the seam files; a merge of any other branch means ask the human first. The whole PR (`--base <trunk> --full-every 1`, without `--delta`, which the binary refuses at that base) only on the human's word.
- `--strict`, `--no-gate`, `--optional all|<lens,...>`, `--pr <number>`, `--comment`
  (post the defects on the PR; doubtful findings stay in the report for the human),
  `--extra-lenses <agent,...>|off`, `--prior-decisions <file>` (a JSON list of the launcher's
  decision, question and rule records).
- `--pr <number>` from a checkout that lacks the PR's head (the trunk, say): craft fetches the
  head and reviews it in its own detached worktree, one per head and never moved,
  `~/.craft/worktrees/<repo>/pr-<number>-<head>` (runs on that head at once share it), and the
  answer names it; your checkout is not touched. The gate builds and runs the PR's code: add
  `--no-gate` for a PR you do not trust (Codex itself, in that untrusted directory, takes only the head's
  `AGENTS.md`, as instructions). If it still refuses (it could not fetch the
  head or lay the worktree), make a detached worktree in a fresh directory of your own
  (`mktemp -d`) as the refusal says and run again with `--cwd <that worktree>` and no `--pr`,
  without asking the human — never reuse a worktree another session or craft made.
- `--run <directory>` resumes a stopped run; with `--comment` it publishes a finished run.
- The mechanical gate alone is another command: `sh "<plugin root>/bin/craft" review gate
  [--cwd …] [--base …]`.
- `CRAFT_BIN=<absolute path>` in the environment runs a local build of the binary.
- `--concurrency <n>` — review agents at once, 1 to 16 (default 4; also
  `CRAFT_CODEX_CONCURRENCY`); `--models <model>` or `--models opus=<model>,sonnet=<model>,haiku=<model>`
  — the Codex model for each tier the review asks for (default: Codex's own configured model;
  also `CRAFT_CODEX_MODELS`).
