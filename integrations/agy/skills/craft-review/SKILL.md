---
name: craft-review
description: Review a branch, diff or pull request with craft in Antigravity CLI. Use for code review or merge readiness, not a whole-project audit.
---

Set `root` from this installed file's absolute path (`$root/skills/craft-review/SKILL.md`), never from the reviewed checkout.
Read `"$root/launch.md"` first for permissions, project memory and recovery.
For a local diff run `sh "$root/run.sh" review --base origin/main` from the reviewed checkout with
the applicable memory flags. Use the requested base instead when given.

For a pull request pass **both** `--pr` and `--base`. Set `pr` to its number and `requested_base`
to the user's explicit base, empty if none. Only when none was requested, resolve the PR's target
branch with `gh pr view "$pr" --json baseRefName --jq .baseRefName` and set `target` to its
freshly fetched remote ref (for example `origin/release`). Stop if the base cannot be resolved;
never substitute the default branch.

```sh
sh "$root/run.sh" review --pr "$pr" --base "${requested_base:-${target:?missing PR target}}" "$@"
```

Show the verdict, findings, coverage gaps and report path. Do not post or edit anything.
