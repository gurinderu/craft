---
name: craft
description: >-
  craft's entry — where each kind of review work goes in this session: the skill, engine or tool that runs it, and what to do where there is none. Load it before the first tool call whenever a request is about a review of a diff, a branch or a PR, review findings or PR comments (triage, fixes, replies), an audit of a whole project, the reviewer profile, project memory of review decisions, or a retro of craft's reviews, and follow the route it names. Triggers: review this branch, is this mergeable, address review comments, fix the findings, triage findings, audit the project, set up my review profile, review retro.
---

# craft — where the work goes in Codex

Read the SKILL.md of the skill the table names, from the path your skill list gives for it, before
your first other tool call on the request; reading the PR with `gh` first does not replace it.

| The work | Where it goes |
|---|---|
| A review of a diff, a branch or a PR, in any language | `craft:codex-review`: one command, run in this session, never in a subagent. When the command cannot run or fails, review the diff yourself with the checklist of `craft:rust-review`, `craft:nix-review` or `craft:sql-review` |
| Review findings or PR comments — triage, fixes, replies | `craft:addressing-findings` |
| A re-review of fix commits | step 7 of `craft:addressing-findings`: it checks for a merge since the reviewed commit, then runs `craft:codex-review`'s command with its re-review flags |
| Triage of findings into a fix plan | `craft:codex-triage`: one command, run in this session, never in a subagent — the triage step of `craft:addressing-findings` ("Who triages"). A PR's review threads go in as a file this session fetches with `gh`, never as `--pr`: Codex's agents have no network. When the command cannot run or fails, this session sifts and triages by hand as that section says |
| An audit of a whole project as it stands | `craft:codex-audit`: one command, run in this session, never in a subagent; its findings go to `craft:addressing-findings` with its `report.md`. When the command cannot run, say so plainly, and never present a review of a diff as an audit |
| The reviewer profile — integration points, CI map, lenses | `craft:review-init` |
| Project memory — decisions, rules, open questions, lessons | `craft:memory`; record each finding you reject or defer as `craft:addressing-findings` says |
| A retro of craft's reviews in this repository | `craft:retro` |

## Handing work to subagents

Triage, memory writes, filed issues, the review, the re-review and the audit stay in this session. Only the
fixes may go to a subagent, once triage is done and its dispositions are recorded: brief it with its
file group of the plan, the verdicts and the records `craft:memory` recalled, and this line
verbatim: "Fix only: patch this file group of the triage plan, its verdicts as given; before your
first tool call, read craft:addressing-findings' SKILL.md (its path is listed among your skills)
for how to fix and verify (its steps 5 and 6); report each planned fix you find wrong, with its
reason, in your result; never re-triage and never write memory: your launcher decides and records
it." Re-decide and record each fix it reports wrong.

## A role's cycle

In a repository that declares its own roles or work rules, they win on every step they cover. The
role that develops runs its cycle with craft's skills: recall project memory (`craft:memory`)
before the work; before a PR, a review, its findings worked with `craft:addressing-findings` until
no Medium-or-higher finding is open.
