# Running craft in Antigravity CLI

Run one command through the installed `run.sh`. It uses this plugin's own binary version and rubrics.
The review and audit gates can execute repository code. For untrusted code use an isolated machine
and `--no-gate`. Headless tasks request a sandbox, which may be unavailable; they inherit the host's
environment and command policy. Never switch on automatic edits or bypass permission checks to retry.

On a new run read `craft/skills/memory/SKILL.md` and `craft/skills/memory/backends.md` under the plugin
root. Check `CRAFT_MEMORY`, the `craft-memory:` pin in AGENTS.md or CLAUDE.md and backend discovery.
For MCP, recall in this session for the diff's paths, the findings' files or the audit scope.
Write the records as a JSON list in the `priorDecisions` shape to a private temporary file, `[]` for none.
Pass `--no-recall --prior-decisions "$file"`; if unavailable or incomplete, also pass
`--recall-degraded="reason"` with the actual cause. Remove the file after the command. Otherwise
let the binary recall. Use `--models <slug>` when requested; `agy models` lists the choices.

Read stdout and report degraded checks verbatim. An incomplete run is not a clean result. To continue,
use `sh "$root/run.sh" <kind> --run "$directory"` with the host flags in the resume hint, without
source, scope or memory flags. Exit 2 means invalid arguments; exit 75 means busy, retry later.
