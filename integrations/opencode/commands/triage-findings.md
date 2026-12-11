---
description: Triage review findings into one ordered, validated fix plan — the craft binary runs it, each task a child session of this session; no edits.
---

Run craft's findings triage by invoking the `triage-findings` tool. Map the arguments below to the tool's
arguments of the same names — `report` (a findings report file; findings pasted here are written to a file
in the session's temporary directory first and that path passed), `pr` (a PR number), `base`, `pr-base`,
`repo`, `prior-ledger`, `prior-decisions`, `recall`, `recall-degraded`, `run` (a run directory, alone, to
resume) — at least one of `report`, `pr` and `run`:

`$ARGUMENTS`

The run recalls the project's memory itself, on craft's `memory-recall` agent, which has this session's MCP
and plugin tools: pass no memory arguments. Pass `prior-decisions` only to add records the store may not hold
yet — a JSON file, a list of the records in the `priorDecisions` shape, for example
`[{"kind":"decision","title":"…","scope":"src/a.rs","body":"…","date":"2026-05-01","author":"…","decidedBy":"human","commit":"<sha>","links":["…"]}]`
—, with `recall="false"` only when you already recalled in this session (the `memory` skill), and
`recall-degraded=<reason>` when that recall failed or was cut short: the plan then says its memory may be
incomplete. Where this OpenCode lacks the `memory-recall` agent and the project pins an MCP store, the run
refuses to start without them. A resume takes `run` alone and reuses the saved memory.

Return the tool's answer verbatim: the plan file it names, or what stopped the run and how to resume it —
the tool called again with `run` alone, as the answer says.
An answer headed INCOMPLETE is not a finished triage: say so. Read the plan from `plan.json`
(`plan_markdown`, `ledger`, `issues`). Do not edit any code yourself — this is triage only.
