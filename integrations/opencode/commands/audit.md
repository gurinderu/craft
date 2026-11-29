---
description: craft's audit of the whole project as it stands — the craft binary runs it, each task a child session of this session on craft's read-only agents; the answer is its verdict and report path.
---

Run craft's audit of the whole project by invoking the `audit` tool. Load the `audit` skill first for what
the audit reads, how to size it and how to read its result.

If the user passed arguments, map them to the tool's arguments of the same names — `path` (paths from the
repository root, space-separated), `batch-bytes`, `lens-agents`, `cwd`, `run` (a run directory, alone, to
go on with an audit), `models`, `concurrency`, `dimensions` (`false` runs none of the agents that judge
the whole scope at once) — exactly as written:

`$ARGUMENTS`

Otherwise call `audit` with no arguments: the whole project.
Return the tool's answer verbatim — the verdict and the absolute path of `report.md`, what it left unread
or unjudged, or what stopped it and how to go on: the `audit` tool called again with `run` alone, as the
answer says. An answer headed INCOMPLETE is not a clean audit: say so.
Read the report from its file. Do not edit any code yourself and post nothing: the audit reports, it does
not fix. To work its findings, load `addressing-findings` and hand it `report.md` as the triage's `report`.
