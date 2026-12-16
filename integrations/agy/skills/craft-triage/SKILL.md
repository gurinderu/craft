---
name: craft-triage
description: Triage review or audit findings into a craft fix plan in Antigravity CLI. Use to decide what to fix first.
---

Set `root` to the absolute directory two levels above this installed SKILL.md, not the reviewed repository.
Read `"$root/launch.md"` first for permissions, project memory and recovery.
From the reviewed checkout run `sh "$root/run.sh" triage --report "$report"` with the applicable memory flags.
Use an absolute path readable by headless tasks. For a report outside the workspace check for an explicit
`read_file` permission for that file. For PR comments, gather the threads in this session into a local
report first; do not rely on headless tasks reaching the forge. Return the plan, its path and any missing verification.
Do not post replies or start edits.
