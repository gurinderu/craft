---
name: craft-audit
description: Audit a whole project or a directory as it stands with craft in Antigravity CLI. Use for repository audits without a diff.
---

Set `root` to the absolute directory two levels above this installed SKILL.md, not the audited repository.
Read `"$root/launch.md"` first for permissions, project memory and recovery.
From the audited checkout run `sh "$root/run.sh" audit` with the applicable memory flags.
Add `--path <path>` for each requested scope. Return the verdict, report path, unread files, unverified
findings and dimensions that did not run. Do not post or edit anything.
