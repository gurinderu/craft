---
description: craft's review of the current change — the craft binary runs it, each task a child session of this session on craft's read-only agents, the answer is its Verdict block.
---

Run craft's review by invoking the `review` tool.

If the user passed arguments, call the tool with `args` set to them exactly as written (the review's
flags, such as `--base main`, `--depth light`, `--pr 123`, `--run <dir>` to resume a run, or
`--models <provider/model>`; a re-review of fix commits is `--base <the commit the review was made on>
--delta --full-every 0 --depth light --extra-lenses off`, chained to the branch's newest earlier round (no
`--fresh`), whose clean verdict reads Warning, never Approve; `--delta` needs a base
after the merge-base: with the merge-base or an older commit — or no `--base` and no earlier round of the
branch — the binary refuses it before anything runs, since that round would review the whole branch):

`$ARGUMENTS`

Memory: an MCP store the project pins (`CRAFT_MEMORY` or the `craft-memory:` line) the run recalls itself, on craft's `memory-recall` agent, which is offered this session's memory-store tools whose names read (search, look, list, get, read, recall); a backend that is not MCP (harness, repo files or none) it recalls for itself as before: in both cases pass no memory flags. An MCP store found by capability and not pinned is out of the run's own agents' reach: recall with the `memory` skill and pass what you recalled (possibly an empty list, in the `priorDecisions` shape) with `--no-recall --prior-decisions <file>`. Pass `--prior-decisions <file>` (a JSON list of records in the `priorDecisions` shape) only to add records the store may not hold yet, such as rejections just read from a PR thread; `--no-recall` beside it only when you already recalled in this session, and `--recall-degraded=<why>`, quoted as one word, e.g. `'--recall-degraded=iskron_search refused'`, when that recall failed or was cut short. Where this OpenCode lacks the `memory-recall` agent and the project pins an MCP store (`CRAFT_MEMORY` or the `craft-memory:` line), the run refuses to start unless given `--prior-decisions <file>` or `--no-recall`. On a resume (`--run <dir>`) pass no memory flags.
The records go in a JSON list in the `priorDecisions` shape, for example
`[{"kind":"decision","title":"…","scope":"src/a.rs","body":"…","date":"2026-05-01","author":"…","decidedBy":"human","commit":"<sha>","links":["…"]}]`.

With no arguments from the user, call `review` with no arguments, or with those memory flags alone. If the tool says the profile is missing, ask the user whether to
set it up or continue without it. On setup, load `review-init` and run its steps against the repository
path named by the tool, not the session's current directory; complete it with the user, then call `review`
again with the original arguments. On continuing without setup, call `review` with `--without-profile`
and the original arguments. Never select for the user. If the profile check fails, report the error.
The tool may answer only that the run has started (OpenCode 2.x): tell the user so and end your turn, or go on with
work that leaves the files under review as they are. Do not poll, sleep or call the tool again; the `## Verdict` block
arrives by itself as a message headed `<background-result kind="craft-review" …>`, and that message is the answer
meant below. When the user asks how it is going or to stop it, use the `craft-run` tool.
Return the tool's answer verbatim — its `## Verdict` block, or
what stopped the run and how to resume it. Do not edit any code yourself: the review reports, it does not fix.
Never submit a GitHub review verdict (`gh pr review --approve` or `--request-changes`), approve or
merge: the verdict goes to the user only, and findings reach the PR only through `--comment` when the user asked for it.

With `--pr` from a checkout that lacks the PR's head, craft prepares its own worktree of it. The tool's
child sessions stay in the caller's OpenCode directory and are instructed to read that worktree by
absolute path. The terminal path (`craft review run --backend opencode` without `--delegate`) starts
OpenCode in the worktree, loading the PR's own plugins, MCP servers and agents even with `--no-gate`.
For a PR the user does not trust, suggest another host with `--no-gate`; task prompts do not enforce
filesystem isolation.
