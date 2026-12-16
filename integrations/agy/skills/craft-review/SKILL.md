---
name: craft-review
description: Review a branch, diff or pull request with craft in Antigravity CLI. Use for code review or merge readiness, not a whole-project audit.
---

Set `root` to the absolute directory two levels above this installed SKILL.md, not the reviewed repository.
Read `"$root/launch.md"` first for permissions, project memory and recovery.
From the reviewed checkout run `sh "$root/run.sh" review --base origin/main` with the applicable memory flags.
Use the requested base instead when given, or `--pr <number>` instead of `--base` for a pull request.
Show the verdict, findings, coverage gaps and report path. Do not post or edit anything.
