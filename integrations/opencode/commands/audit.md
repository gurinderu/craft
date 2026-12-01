---
description: craft's audit of the whole project as it stands — recall project memory in this session first, then the craft binary runs it on read-only agents; the answer is its verdict and report path.
---

Run craft's audit of the whole project by invoking the `audit` tool. Load the `audit` skill first for what
the audit reads, how to size it and how to read its result.

If the user passed arguments, map them to the tool's arguments of the same names — `path` (paths from the
repository root, space-separated), `batch-bytes`, `lens-agents`, `cwd`, `run` (a run directory, alone, to
go on with an audit), `models`, `concurrency`, `dimensions` (`false` runs none of the agents that judge
the whole scope at once) — exactly as written:

`$ARGUMENTS`

Without scope arguments, audit the whole project. Before a new audit, follow the audit skill's
Decision memory section: recall with the `memory` skill in this session, write the records as a
JSON list and pass `prior-decisions=<absolute file path>` and `recall="false"`. If the pinned store
could not be read, pass `recall-degraded=<reason>` too; an unread store is not an empty successful
recall. A resume takes `run` alone and reuses the saved memory.
Return the tool's answer verbatim — the verdict and the absolute path of `report.md`, what it left unread
or unjudged, or what stopped it and how to go on: the `audit` tool called again with `run` alone, as the
answer says. An answer headed INCOMPLETE is not a clean audit: say so.
Read the report from its file. Do not edit any code yourself and post nothing: the audit reports, it does
not fix. To work its findings, load `addressing-findings` and hand it `report.md` as the triage's `report`.
