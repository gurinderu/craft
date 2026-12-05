---
name: codex-triage
description: >-
  Codex only: craft's triage of review findings into one fix plan, run from a Codex session — one command, `sh <plugin root>/bin/craft triage run --backend codex`, the plugin root two directories above this SKILL.md (`craft` is not on PATH; never run bare `craft`) — gathers the findings of a report file (a PR's review threads the session fetches into one: Codex's agents have no network), sifts out what project memory settled, validates each and writes `plan.json`, no edits; each agent its own `codex exec`. It is the triage step of craft:addressing-findings: run by the main session, never a subagent or by hand. Use in Codex whenever findings or PR comments are to be triaged into a fix plan, or to resume a stopped triage. Triggers: triage the findings, triage the review comments, make a fix plan from the report, resume the triage. Not in Claude Code: there it is the craft:triage-findings workflow. Not in OpenCode: there it is the triage-findings tool, never this skill and never `codex exec`.
---

# codex-triage — craft's triage from Codex

**In Claude Code, stop here**: launch the `craft:triage-findings` workflow with the Workflow tool
instead; this skill is the Codex route to the same triage.

This is steps 2–4 of `craft:addressing-findings` (read its SKILL.md first: recall, what to do with
the plan, the fixes). In Codex the triage is one command. Its plugin root is two directories above
this file's directory (this file is `<plugin root>/skills/codex-triage/SKILL.md`):

```sh
sh "<plugin root>/bin/craft" triage run --backend codex --report <file> [flags ...]
```

`craft` is not on PATH: always name it by that path, never as a bare `craft`.

`bin/craft` runs the craft binary of this plugin version, downloading it from the plugin's GitHub
release into `~/.craft/bin/<version>/` the first time. If it fails with one `craft: …` line (no
download tool, no network, a platform with no released binary), relay that line.

Run it **once, in this session**, never in a subagent; do not validate the findings yourself beside
it. It makes no edit and posts nothing.

## Sources and flags

- `--report <file>` — a report of any review engine (a craft review's or audit's `report.md`,
  another reviewer's findings); findings that live only in this session are written to a file in
  the session's temporary directory first. A relative path starts at the calling directory.
- Never `--pr` here: the binary hands it to a gatherer agent told to run `gh api`, and on Codex
  every agent is a `codex exec -s read-only`, which has no network, so it would gather nothing. A
  PR's review threads reach the triage only through `--report`, fetched by this session (below).
- `--base <sha>` — the reviewed head the findings were generated against; the validators read it.
- `--pr-base <sha>` — `git merge-base origin/<trunk> <reviewed head>`, only beside `--base` and only
  when the reviewed head is a branch diverging from trunk: only there can a finding be shown not to
  be this PR's. On trunk, or with no branch (an audit of trunk), leave it out.
- `--repo <absolute path>` — when the findings are in another repository than `--cwd` (default the
  current directory).
- `--prior-ledger <file>` — a prior triage ledger (a JSON list of `{stable_id, verdict, reason}`).
- `--run <directory>` — resume that triage (below); beside it no source or memory flag.
- `--concurrency <n>` (1 to 16, default 4; also `CRAFT_CODEX_CONCURRENCY`), `--models <model>` or
  `--models opus=<model>,sonnet=<model>,haiku=<model>` (default Codex's own configured model; also
  `CRAFT_CODEX_MODELS`); `CRAFT_BIN=<absolute path>` runs a local build of the binary.

## A PR's review threads

Codex's agents have no network, so this session fetches the PR's review threads itself, outside the
sandbox, in the repository (`gh` fills `{owner}` and `{repo}` from it). It reads them as
`craft:addressing-findings`' `github.md` does — GraphQL `reviewThreads`, not the REST
`pulls/<number>/comments` the binary's PR gatherer reads, which cannot tell a resolved thread — and
keeps each thread neither resolved nor outdated, file-level ones included, as one JSON object a line:

```sh
gh api graphql --paginate -f query='
query($owner:String!, $name:String!, $pr:Int!, $endCursor:String) {
  repository(owner:$owner, name:$name) {
    pullRequest(number:$pr) {
      reviewThreads(first:100, after:$endCursor) {
        pageInfo { hasNextPage endCursor }
        nodes { id isResolved isOutdated path line comments(first:1) { nodes { databaseId body } } }
      }
    }
  }
}' -F owner='{owner}' -F name='{repo}' -F pr=<number> \
  --jq '.data.repository.pullRequest.reviewThreads.nodes[] | select((.isResolved or .isOutdated) | not) | (.comments.nodes[0] // empty) as $c | ($c.body // "") as $b | ([foreach ($b | split("\n")[] | gsub("^\\s+|\\s+$"; "")) as $l ({fenced: false, out: null}; if ($l | startswith("\u0060\u0060\u0060")) then {fenced: (.fenced | not), out: null} elif .fenced or $l == "" then {fenced: .fenced, out: null} else {fenced: .fenced, out: $l} end; .out | select(. != null))][0] // "review thread") as $t | {thread_id: .id, comment_id: $c.databaseId, location: (if .line then "\(.path):\(.line)" else .path end), title: "\($t) (thread …\(.id[-6:]))", detail: $b, severity: null}' \
  > "<session temp dir>/pr-<number>-threads.jsonl"
```

Each line carries `thread_id` (the thread's node id, which resolving it needs), `comment_id` (the
first comment's `databaseId`, which a reply answers), `location` (`path:line`, or the path alone for
a file-level thread), `title` and `detail` (the first comment's body). The title is the body's first
non-empty line outside a code fence (a `suggestion` block skipped), `review thread` when there is
none, followed by the end of the thread's id, so each thread's stable id (source, location and
title) stays its own. The triage's repeat check may still fold two threads at one site into one
finding: it does when their titles share at least 60% of their words, and the tails count among
those words, so whether two near-same threads — or two suggestion-only ones, both titled `review
thread (thread …)` — fold depends on their tails. Never assume either way: read the plan's
`repeat_of` rows. A folded thread stays in the plan's `ledger` as a
row with `sifted: true` and `repeat_of` naming the finding it was folded into, judged only there —
so before replying, read those repeat rows and answer each folded thread too, as its twin's verdict
says. A thread with no comment is skipped. The plan's `ledger` keys each finding by `stable_id`,
which ends with its title and so with that `(thread …<tail>)`: look the line up in this file by the
tail to get its `thread_id` (to resolve it) and `comment_id` (to reply). Then set each
line's `severity` yourself, by the rule the binary's PR gatherer gives its agent
(`content/prompts/triage-gather-pr.md`): "severity = your best estimate
(Critical|High|Medium|Low|Info)" — read from the comment, never left null: the triage's report
gatherer copies severity, title, location and detail as given, and the memory sift never settles a
Critical finding, nor a High one without a human's decision or a project rule.

Pass that file as `--report`, with `--base` and `--pr-base` as above. When the findings also live in
a review report, write one file — the report, then a `## Review threads of PR #<number>` heading and
those lines — and pass it. If `gh` fails (not logged in, no such PR), say so and run the triage on
the report alone, or ask the human.

## Project memory

The triage recalls the project's records for the findings' files through its own agent. If the
memory backend is an MCP store — pinned by `CRAFT_MEMORY` or the `craft-memory:` line in AGENTS.md
or CLAUDE.md, or found by capability — that agent (`codex exec`) cannot reach it: the triage's
memory is then the recall this session made (step 0 of `craft:addressing-findings`). Write its
records to a JSON file in the session's temporary directory (a list in the `priorDecisions`
shape, `[]` when there are none) and add `--prior-decisions <file>`. The triage has no
switch that turns its own recall off: that recall still runs and its plan may name memory as not
read; the records you passed apply all the same. If this session's recall failed, say so in one line and ask the human
before running the triage without project memory: it would settle nothing from memory. If the
backend is not MCP (harness memory, repo files or none), pass no memory flags. On a resume
(`--run <dir>`) pass no source or memory flags.

## How to run it

- It runs long (minutes on a large batch): give the shell call the longest timeout your tool allows.
- It needs to run **outside the sandbox** (ask for escalated permissions the user approves): it
  writes under `~/.craft`, may fetch the craft binary from GitHub, and starts `codex exec -s
  read-only` processes that call the model with this session's login and need Codex's own sandbox
  to start. If that sandbox itself cannot start here (every command fails, `bwrap: …` errors), tell
  the user that and stop.
- It prints `run=<directory>` on stderr as soon as the run starts. If the run stops (on the
  account's usage limit, for one), its stdout says `Triage stopped: <why>` and names the resume
  command, `craft triage run --backend codex --run '<dir>'` with the flags that shaped its tasks: run
  it as printed, `craft` replaced by `sh "<plugin root>/bin/craft"`. A call your shell's timeout cut
  off prints no such line: take the directory from that `run=<directory>` and resume with
  `sh "<plugin root>/bin/craft" triage run --backend codex --run <directory>`, adding the
  `--models` and `--concurrency` you started it with. A stopped or unfinished run exits non-zero;
  it exits 2 when it refused its arguments and ran nothing.
- If it says Codex is not logged in, tell the human to run `codex login`, then resume.

## The plan

Its stdout names the plan file and summarizes the outcome. Read that `plan.json`: `plan_markdown`
(the ordered plan by file group), `ledger` (each finding's verdict and reason; rows with
`sifted: true` were settled by the sift — a repeat or a memory record — not judged on the code) and
`issues` (title and body of each finding the PR did not introduce). Then, in this session, carry on
with `craft:addressing-findings` "Right after it returns": every disposition written to memory,
the issues filed, and only then the plan's file groups handed to fixers.

This route is new and not yet observed in a real Codex session. If the command cannot run here, or
fails without naming a plan or a resume, say so plainly and triage by hand as
`craft:addressing-findings` says under "When no triage engine runs" — the sift first, in this
session.
