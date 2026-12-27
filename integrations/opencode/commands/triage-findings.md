---
description: Triage review findings into one ordered, validated fix plan — the craft binary runs it, each task a child session of this session; no edits.
---

Run craft's findings triage by invoking the `triage-findings` tool. Map the arguments below to the tool's
arguments of the same names — `report` (a findings report file; findings pasted here are written to a file
in the session's temporary directory first and that path passed), `pr` (a PR number), `base`, `pr-base`,
`repo`, `prior-ledger`, `prior-decisions`, `recall`, `recall-degraded`, `run` (a run directory, alone, to
resume) — at least one of `report`, `pr` and `run`:

`$ARGUMENTS`

An MCP store the project pins (`CRAFT_MEMORY` or the `craft-memory:` line) the run recalls itself, on craft's
`memory-recall` agent, which is offered this session's memory-store tools whose names read; a backend that is not
MCP (harness, repo files or none) it recalls for itself as before: pass no memory arguments. An MCP store found by
capability and not pinned is out of the run's reach: recall it with the `memory` skill and pass the records as below. Pass `prior-decisions` only to add records the store may not hold
yet — a JSON file, a list of the records in the `priorDecisions` shape, for example
`[{"kind":"decision","title":"…","scope":"src/a.rs","body":"…","date":"2026-05-01","author":"…","decidedBy":"human","commit":"<sha>","links":["…"]}]`
—, with `recall="false"` only when you already recalled in this session (the `memory` skill), and
`recall-degraded=<reason>` when that recall failed or was cut short: the plan then says its memory may be
incomplete. Where this OpenCode lacks the `memory-recall` agent and the project pins an MCP store, the run
refuses to start without them. A resume takes `run` alone and reuses the saved memory.

The tool may answer only that the run has started (OpenCode 2.x): tell the user so and end your turn, or go on with
work that leaves the files under review as they are. Do not poll, sleep or call the tool again; the plan
arrives by itself as a message headed `<background-result kind="craft-triage-findings" …>`, and that message is the answer
meant below. When the user asks how it is going or to stop it, use the `craft-run` tool.
Return the tool's answer verbatim: the plan file it names, or what stopped the run and how to resume it —
the tool called again with `run` alone, as the answer says.
An answer headed INCOMPLETE is not a finished triage: say so. Read the plan from `plan.json`
(`plan_markdown`, `ledger`, `issues`). Do not edit any code yourself — this is triage only.
