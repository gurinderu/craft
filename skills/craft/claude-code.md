---
name: craft
description: >-
  craft's entry — where each kind of review work goes in this session: the skill, engine or tool that runs it, and what to do where there is none. Load it before the first tool call whenever a request is about a review of a diff, a branch or a PR, review findings or PR comments (triage, fixes, replies), an audit of a whole project, the reviewer profile, project memory of review decisions, or a retro of craft's reviews, and follow the route it names. Triggers: review this branch, is this mergeable, address review comments, fix the findings, triage findings, audit the project, set up my review profile, review retro.
---

# craft — where the work goes in Claude Code

Load the skill the table names with the Skill tool before your first other tool call on the
request; reading the PR with `gh` first does not replace it. craft's engines are workflows: they
run with the Workflow tool, which only the main session has — launch them here, never hand them to
a subagent.

| The work | Where it goes |
|---|---|
| A review of a diff, a branch or a PR, in any language | the `craft:review` workflow — Rust, Nix and SQL under their profiles, other source under its general lenses, in one run. The rubric alone, without the engine: `craft:rust-review`, `craft:nix-review`, `craft:sql-review` |
| Review findings or PR comments — triage, fixes, replies | `craft:addressing-findings`, which recalls memory, launches the triage, has the fixes made and re-reviews the fix commits before any reply |
| A re-review of fix commits | step 7 of `craft:addressing-findings`: it checks for a merge since the reviewed commit before the light run |
| Triage of findings into a fix plan | the `craft:triage-findings` workflow, launched here as `craft:addressing-findings` says ("Who triages") |
| An audit of a whole project as it stands | the `craft:audit` workflow; load the `craft:audit` skill first for its arguments and how to read its report |
| The reviewer profile — integration points, CI map, lenses | `craft:review-init` |
| Project memory — decisions, rules, open questions, lessons | `craft:memory` |
| A retro of craft's reviews in this repository | `craft:retro` |

## Handing work to subagents

Triage, memory writes, filed issues and the re-review stay in this session. Only two kinds of work
go to a subagent, each with its line pasted verbatim into the brief:

- a fixer, once the triage has returned and its dispositions are recorded, with its file group of
  the plan: "Fix only: patch this file group of the triage plan, its verdicts as given; before your
  first tool call, load the craft:addressing-findings skill with the Skill tool for how to fix and
  verify (its steps 5 and 6); report each planned fix you find wrong, with its reason, in your
  result; never re-triage and never write memory: your launcher decides and records it."
- a reviewer agent: "Review only: report findings only, change no code and record nothing; return
  each finding with its severity and file:line." The fix loop stays here.

## Beside the repository's own reviewer

When you dispatch a reviewer agent this repository defines, it and the repository's rules stand,
and the same diff range also goes through the `craft:review` workflow here — at once, in parallel
when the reviewer runs in the background: `{ base: <the same base>, fresh: true, fullEvery: 0 }`,
with `delta: true` when that range is only the fix commits since an earlier review (so a clean run
does not approve; step 7 of `craft:addressing-findings` first checks for a merge since that review), and `repo: "<absolute path>"` when the branch lives in another checkout or
worktree than this session's directory. When both are back, fold the engine's findings into the
reviewer's verdict under the repository's rules: a Medium-or-higher finding from either side stays
open until it is closed. Once the run has ended, fold its cost into its records as
`craft:addressing-findings` says (`runs enrich-cost`, best-effort).

## A role's cycle

In a repository that declares its own roles or work rules, they win on every step they cover. The
role that develops runs its cycle with craft: recall project memory (`craft:memory`) before the
work; before a PR, craft's review, its findings worked with `craft:addressing-findings` until no
Medium-or-higher finding is open, then one full review, which the repository's own final review
runs beside and never replaces. Only the main session can run craft's workflows (a session started
with `--agent` counts if its tools allow Workflow); a role running as a subagent hands the review
loop back to the main session.
