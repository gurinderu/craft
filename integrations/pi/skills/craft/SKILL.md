---
name: craft
description: >-
  craft's entry — where each kind of review work goes in this session: the skill, engine or tool that runs it, and what to do where there is none. Load it before the first tool call whenever a request is about a review of a diff, a branch or a PR, review findings or PR comments (triage, fixes, replies), an audit of a whole project, the reviewer profile, project memory of review decisions, or a retro of craft's reviews, and follow the route it names. Triggers: review this branch, is this mergeable, address review comments, fix the findings, triage findings, audit the project, set up my review profile, review retro.
---

# craft — where the work goes in pi

This package loads only two of craft's skills, this one and the `craft-review` skill. Every other skill the
table names is a file to read: `<package root>/skills/<name>/SKILL.md`, the package root four
directories above this file's directory (this file is
`<package root>/integrations/pi/skills/craft/SKILL.md`). Read it before your first other tool call
on the request; reading the PR with `gh` first does not replace it. The work stays in this session.

| The work | Where it goes |
|---|---|
| A review of a diff, a branch or a PR, in any language | the `craft_review` tool, as the `craft-review` skill says (`/skill:craft-review`). The rubric alone, without the run: `skills/rust-review`, `skills/nix-review` or `skills/sql-review` |
| Review findings or PR comments — triage, fixes, replies | `skills/addressing-findings` |
| A re-review of fix commits | step 7 of `skills/addressing-findings`: it checks for a merge since the reviewed commit, then calls the `craft_review` tool with the re-review flags the `craft-review` skill lists |
| Triage of findings into a fix plan | no triage engine here yet: this session sifts and triages by hand, as `skills/addressing-findings` says where there is no triage engine ("Who triages": the main session sifts itself) |
| An audit of a whole project as it stands | none here yet: say so plainly, and never present a review of a diff as an audit |
| The reviewer profile — integration points, CI map, lenses | `skills/review-init` |
| Project memory — decisions, rules, open questions, lessons | `skills/memory` |
| A retro of craft's reviews in this repository | `skills/retro` |
