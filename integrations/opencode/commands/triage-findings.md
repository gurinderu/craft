---
description: Triage review findings into one ordered, validated fix plan — the craft binary runs it, each task a child session of this session; no edits.
---

Run craft's findings triage by invoking the `triage-findings` tool. Map the arguments below to the tool's
arguments of the same names — `report` (a findings report file; findings pasted here are written to a file
in the session's temporary directory first and that path passed), `pr` (a PR number), `base`, `pr-base`,
`repo`, `prior-ledger`, `prior-decisions`, `run` (a run directory, alone, to resume) — at least one of
`report`, `pr` and `run`:

`$ARGUMENTS`

Return the tool's answer verbatim: the plan file it names, or what stopped the run and how to resume it.
An answer headed INCOMPLETE is not a finished triage: say so. Read the plan from `plan.json`
(`plan_markdown`, `ledger`, `issues`). Do not edit any code yourself — this is triage only.
