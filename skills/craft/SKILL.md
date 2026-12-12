---
name: craft
description: >-
  craft's entry — where each kind of review work goes in this session: the skill, engine or tool that runs it, and what to do where there is none. Load it before the first tool call whenever a request is about a review of a diff, a branch or a PR, review findings or PR comments (triage, fixes, replies), an audit of a whole project, the reviewer profile, project memory of review decisions, or a retro of craft's reviews, and follow the route it names. Triggers: review this branch, is this mergeable, address review comments, fix the findings, triage findings, audit the project, set up my review profile, review retro.
---

# craft — where the work goes in OpenCode

Load the skill the table names with the skill tool, or call the tool it names, before your first
other tool call on the request; reading the PR with `gh` first does not replace it. craft's runs
are the plugin's tools, each with a command of its own; call them in this session.

| The work | Where it goes |
|---|---|
| A review of a diff, a branch or a PR, in any language | the `review` tool (`/craft-review`), the review's flags in its `args`; it recalls a pinned MCP store itself, on craft's `memory-recall` agent, and any other backend as before; its description says when memory flags are passed. The rubric alone, without the run: the `rust-review`, `nix-review` or `sql-review` skill |
| Review findings or PR comments — triage, fixes, replies | the `addressing-findings` skill |
| A re-review of fix commits | step 7 of the `addressing-findings` skill: it checks for a merge since the reviewed commit, then calls the `review` tool with the re-review flags |
| Triage of findings into a fix plan | the `triage-findings` tool (`/triage-findings`), called in this session as the `addressing-findings` skill says ("Who triages"); it recalls a pinned MCP store itself, on craft's `memory-recall` agent, and takes records you already recalled as `prior-decisions` with `recall` "false" (and `recall-degraded` when that recall failed or was cut short) |
| An audit of a whole project as it stands | the `audit` tool (`/audit`); load the `audit` skill first for its arguments and how to read its report |
| The reviewer profile — integration points, CI map, lenses | the `review-init` skill |
| Project memory — decisions, rules, open questions, lessons | the `memory` skill |
| A retro of craft's reviews in this repository | the `retro` skill |

## Handing work to subagents

Triage, memory writes, filed issues and the re-review stay in this session. Only two kinds of work
go to a subagent, each with its line pasted verbatim into the brief:

- a fixer, once triage is done and its dispositions are recorded, with its file group of the plan:
  "Fix only: patch this file group of the triage plan, its verdicts as given; before your first
  tool call, load the addressing-findings skill with the skill tool for how to fix and verify (its
  steps 5 and 6); report each planned fix you find wrong, with its reason, in your result; never
  re-triage and never write memory: your launcher decides and records it."
- a reviewer agent: "Review only: report findings only, change no code and record nothing; return
  each finding with its severity and file:line." Fixing the findings stays here, with
  the `addressing-findings` skill.

## A role's cycle

In a repository that declares its own roles or work rules, they win on every step they cover. The
role that develops runs its cycle with craft: recall project memory (the `memory` skill) before the
work; before a PR, craft's review, its findings worked with the `addressing-findings` skill until no
Medium-or-higher finding is open. A role running as a subagent hands the review loop back to the
main session.
