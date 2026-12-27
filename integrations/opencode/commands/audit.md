---
description: craft's audit of the whole project as it stands — the craft binary runs it on read-only agents, its memory recalled by craft's own recall agent; the answer is its verdict and report path.
---

Run craft's audit of the whole project by invoking the `audit` tool. Load the `audit` skill first for what
the audit reads, how to size it and how to read its result.

If the user passed arguments, map them to the tool's arguments of the same names — `path` (paths from the
repository root, space-separated), `batch-bytes`, `lens-agents`, `cwd`, `run` (a run directory, alone, to
go on with an audit), `models`, `concurrency`, `dimensions` (`false` runs none of the agents that judge
the whole scope at once) — exactly as written:

`$ARGUMENTS`

Without scope arguments, audit the whole project. An MCP store the project pins (`CRAFT_MEMORY` or the
`craft-memory:` line) the run recalls itself, on craft's `memory-recall` agent, which is offered this session's
memory-store tools whose names read; a backend that is not MCP (harness, repo files or none) it recalls for itself
as before: pass no memory arguments. An MCP store found by capability and not pinned is out of its reach: recall it
in this session and pass the records as below.
Follow the audit skill's Decision memory section only to add records (`prior-decisions=<absolute file
path>`, with `recall="false"` when you already recalled in this session, and `recall-degraded=<reason>`
when that recall failed); where this OpenCode lacks the `memory-recall` agent and the project pins an MCP
store, the run refuses to start without them. A resume takes `run` alone and reuses the saved memory.
The tool may answer only that the run has started (OpenCode 2.x): tell the user so and end your turn, or go on with
work that leaves the files under review as they are. Do not poll, sleep or call the tool again; the verdict
arrives by itself as a message headed `<background-result kind="craft-audit" …>`, and that message is the answer
meant below. When the user asks how it is going or to stop it, use the `craft-run` tool.
Return the tool's answer verbatim — the verdict and the absolute path of `report.md`, what it left unread
or unjudged, or what stopped it and how to go on: the `audit` tool called again with `run` alone, as the
answer says. An answer headed INCOMPLETE is not a clean audit: say so.
Read the report from its file. Do not edit any code yourself and post nothing: the audit reports, it does
not fix. To work its findings, load `addressing-findings` and hand it `report.md` as the triage's `report`.
