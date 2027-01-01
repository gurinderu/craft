# craft for opencode

This subtree makes the craft Rust skills, review agents, and audit/triage workflows usable from
[opencode](https://opencode.ai). The Claude Code surface is unchanged — this is a thin, contained
adapter layer.

## Install

### OpenCode 2.x — one command

<!-- x-release-please-start-version -->
```bash
opencode plugin add git+https://github.com/gurinderu/craft#opencode-v0.72.0
```
<!-- x-release-please-end -->

`opencode plugin add` installs the release's package (the `opencode-plugin` branch, tagged
`opencode-v<version>` by each release) — it has no npm dependencies, so nothing else is installed — and writes the spec into the global
`~/.config/opencode/opencode.json` `plugins` list; the same spec as one line of a project's `plugins` works too.
The plugin brings craft's tools, its agents, the `/craft-review`, `/audit` and `/triage-findings` commands,
the skills (all but the Codex-only `codex-review`, `codex-triage` and `codex-audit`) and the review's footer line — 2.x reads no agents, commands
or skills folder inside a package, so the plugin registers them itself. `opencode plugin list --builtin` lists
it as `craft-rust` (a plain `opencode plugin list` does not). The spec names a fixed tag, so `opencode plugin update`
never moves it. To move to a new release, remove the old spec and add the new one — adding the new tag's spec alone
keeps the old one in the list too, and both load:

```bash
opencode plugin remove git+https://github.com/gurinderu/craft#opencode-v<old version>
opencode plugin add git+https://github.com/gurinderu/craft#opencode-v<new version>
```

The review command is `/craft-review`: 2.x has a built-in `/review` of its own.

### OpenCode 1.x — install.sh

Check out a release tag, then, from the project the adapters are for, symlink them into an opencode tree:

<!-- x-release-please-start-version -->
```bash
git clone --branch v0.72.0 https://github.com/gurinderu/craft ~/craft
~/craft/integrations/opencode/install.sh            # project-scoped: ./.opencode  (default)
~/craft/integrations/opencode/install.sh --global   # ~/.config/opencode
```
<!-- x-release-please-end -->

Install from a release tag, not `main`: `bin/craft` runs the `craft` binary of the release version, so a
checkout of `main` would run newer skills and content with an older binary. `install.sh` works on 2.x too (2.x
reads the linked folders itself, and the plugin then registers nothing of its own).

Then restart opencode (or reopen the project) so it rescans `skills/`, `agents/`, `commands/`,
and `plugins/`. A file or a link of your own under one of craft's names is kept and named, never replaced; a rerun
repoints only craft's own links, into this checkout or the one the previous install linked.

### OpenCode 1.x and 2.x

One plugin serves both lines: its default export carries a 1.x entry (`server`) and a 2.x entry
(`setup`), and each runtime reads its own. Both were seen loading it — opencode 1.19.5 and 2.2.7.

### Plugin dependencies

opencode loads the plugin from `plugins/craft-rust.ts`, a link to `plugin/index.ts` (1.x loads only
files from `plugins/`, not directories). opencode 2.x does not install a plugin
directory's dependencies, so `install.sh` runs `npm ci --omit=dev` in `integrations/opencode/plugin`
whenever the dependencies are missing or npm's record of them is older than `package-lock.json` (a tree
with dev packages is reinstalled with them; one another installer laid out is left alone); without npm,
run it there yourself before starting opencode. The 2.x package needs none of them: only the 1.x entry imports
`@opencode-ai/plugin` at run time, and it loads that module only when 1.x calls it.

## Upgrading

On 2.x with the package, run `opencode plugin remove <old spec>`, then `opencode plugin add <new spec>` (above) — adding the new spec alone keeps the old one too, and craft loads twice. With `install.sh`: after checking out the new release tag (`git fetch --tags && git checkout v<version>`), rerun `install.sh` with the same scope, then restart
opencode. The links point into this checkout, but a checkout does not change what is linked:

- it relinks the plugin as one file, `plugins/craft-rust.ts` — opencode 1.x never loads the older
  directory link, so without the rerun the plugin silently stops loading there;
- it links the footer's directory, `plugins/craft-review-footer` — without it 2.x shows no review
  progress line;
- it renders the four Rust lens agents into the selected scope (`.craft-rendered-*` files beside `agents/`)
  and links each one only where its name in `agents/` is free. A lens link an earlier install made that
  this release would change is kept as it is: the run names it and exits with status 1, so close any
  editor holding it, remove it and rerun. Any other agent link of an earlier install that differs (an agent
  craft no longer ships, `review-task` from another checkout) is kept and named the same way. Your own file or link under a lens's name is never touched;
  to customize a lens, replace its link with your own file;
- it installs the plugin's locked dependencies again (`npm ci --omit=dev`) — opencode 2.x does not;
- it links agents and commands added since the last install (`review-task`, `/craft-review`) — they are
  linked file by file, so a new one is missing until the rerun — and removes its skill, command and plugin
  links whose target is gone or no longer installed (`codex-review`, the old plugin directory link).

`/craft-review` refuses to start when the `review-task` agent is missing and says to add the package (2.x) or rerun `install.sh`.

## The two packages to come

craft is to ship as two plugins, `craft-review` and `craft-developer` with the skills for writing code. For 2.x both can
be laid out from a checkout already, for a look at them: `cargo xtask materialize-opencode --lay <dir> --plugin review`
(or `developer`), run in `cli/`, writes `<dir>/craft-review` (or `<dir>/craft-developer`). The review one is the package
above without the skills marked `developer` in `skills/deliveries.json`, plus the root `README.md` and `LICENSE`, under the
same package name. The developer one is
the skills marked `developer` or `both` and a plugin that registers them, `craft-developer`, with no tool, agent, command
or hook, beside a README of its own and the license. With both installed a skill marked `both` comes from the one loaded
last. With `--branch <name> --message <text> --plugin both` in place of `--lay`, the same tool commits the two to a
branch, once the plugin is renamed `craft-review`; from then on each release publishes them so. None has yet: the command
above installs the whole package.

## Use

- **Skills** — auto-discovered; opencode's `skill` tool lists all of craft's skills and routes by description.
  `install.sh` leaves out `codex-review`, `codex-triage` and `codex-audit`, which drive craft's runs through
  `codex exec`; in OpenCode the review is `/craft-review`, the triage `/triage-findings` and the audit `/audit`. The entry skill `craft`, which says where each kind of review
  work goes in OpenCode, is OpenCode's own (`skills/craft/` here): `install.sh` links it and the 2.x package lays it
  at `skills/craft/` in place of the checkout's, which switches between the other hosts.
- **Agents** — `rust-reviewer`, `rust-architecture-reviewer`, `rust-security-scanner` and `rust-miri`
  are hidden subagents (they don't clutter `@`-autocomplete). `/audit` runs its `rust-contracts` dimension on
  `rust-reviewer` and its other Rust dimensions on `review-task`; the other three are dispatched by hand, by the
  skills that name them (`rust-review`, `rust-security`, `rust-architecture-review`, `debugging`). Their
  external-directory allowance covers the installed craft `skills/` tree only. `install.sh` writes the
  path into the linked lens files; the 2.x package plugin sets it when registering the agents. Other
  external directories follow OpenCode's ordinary policy. If the installation path cannot be used as
  a literal pattern (for example, it contains `*`), craft omits the allowance.
  `review-task` exists only for the tasks of `/craft-review`, `/audit` and `/triage-findings`: hidden too, but `mode: all`, because the binary's own
  terminal path starts it with `opencode run --agent review-task`, which opencode 1.19.5 refuses for a
  subagent (it falls back to the default agent); `hidden` keeps it out of the agent picker. It may read
  outside the reviewed repository (`external_directory: allow`): its task's prompt file is in the
  run directory under `~/.craft`, and 1.19.5's `run` stops on the permission question otherwise.
- **Workflows** — `/craft-review [flags ...]`, `/audit [path ...]` and `/triage-findings <report or PR>`.
  Each workflow's child sessions nest under the session that called it. On 2.x the answer comes later, as a message.

## Review

`/craft-review` runs craft's review through the `review` tool, which runs the `craft` binary's own driver:
`<checkout>/bin/craft review run --backend opencode --events json`. `bin/craft` runs the binary of this
plugin's version, downloaded from its GitHub release into `~/.craft/bin/<version>/` the first time
(`CRAFT_BIN=<path>` runs a local build). The binary decides every step — the gate, the scouts, the
lenses round after round, verification, the verdict. On both lines it hands each task back to the plugin
(`--delegate`), which runs it as a child session of the calling session. On 1.19.6, `Ctrl+X ↓` opens a
review child and `Up` returns to its parent. The running tool row does not display its progress title;
craft shows the phase and task counts in a native TUI notification instead. It renews the notification
while the review runs and briefly shows the result or interruption at the end. This notification is
shared by the TUI, so it remains visible when navigating to a child or another session. Each notice
expires after ten seconds without renewal; a failed notification is logged and does not stop the review.
The answer is the binary's `## Verdict`
block and findings, as markdown. The binary's own 1.19.5 path (`opencode run`, from a terminal) was seen
reaching the model as `review-task`. Child navigation and ordinary cancellation were also observed
in a real 1.19.6 TUI with the branch-built binary and a scripted provider. That trial does not establish
review quality or acceptance of the released plugin in a consumer's repository.

On both lines each child session is bounded by its task's deadline (15 minutes for a scout, 90 for a lens, 30
for the rest): past it the binary abandons the task and the plugin interrupts its session. At most
`--concurrency` children run at once (else `CRAFT_OPENCODE_CONCURRENCY`, else 4), and a child that gave
nothing back, or broke before its run ended, is asked to stop and tried once more alone. The plugin waits
at most ten seconds for the stop; a failed or unconfirmed stop is logged, and that child may still run
beside the retry. Other tasks wait until the retry ends; it is given up with its task's deadline. If the plugin stops answering
the binary — its input ends, or a task cannot be handed to it — the run stops INCOMPLETE with how to
resume it. Only a child whose run succeeded gives a reply: one that failed is reported by
the error OpenCode gives (its type and message, such as 2.x's `provider.no-route` or 1.x's `APIError`), one
interrupted (2.x) by that outcome, in the run's log and, when every task of a round fails, in the answer; a usage limit in it
stops the run INCOMPLETE with how to resume it. The plugin hands the binary the agents OpenCode lists:
when they cannot be listed or `review-task` is not among them, the review refuses before anything runs;
a task whose own agent is missing runs on `review-task`, and the report says the run was degraded.
On 1.x agents with `mode: subagent` are left out of that list, preserving their placement on
`review-task` with their own prompts. A failed listing now refuses the review on 1.x too; the former
terminal path fell back to `review-task` when it could not list agents.
A child session is made where its parent is: 2.x gives it no directory of its own, and on 1.x using
the caller's directory keeps project-installed agents available. Thus
each task's prompt names the repository it reviews by its absolute path — with `--pr`, craft's own
worktree of the PR — and asks the agent to use absolute paths under it. That is an instruction to the
model, not an enforced directory.

On 2.x a run does not hold the session: see "Runs in the background" below. It shows its progress as a line in the
TUI's prompt footer of the session that runs it — the text shown in the TUI notification on 1.x, and how long the run
has gone, said again every ten seconds —, one line per run, and on the end clears it and shows the verdict as a toast;
nothing of it reaches the model. The footer is a TUI plugin of its own: `install.sh` links the directory
`plugin/tui/` as `plugins/craft-review-footer` (2.x loads a TUI plugin only from a directory; 1.x ignores
directories there). Without that link, or on a 2.x that lacks the plugin RPC, the review runs as before
with no footer line.

On OpenCode 2.x `/craft-review`, `/audit` and `/triage-findings` run on the binary, their child sessions
read by the reply reader (it reads past the session's `idle` entry and takes only a succeeded run's reply);
the audit's and the triage's runs on it are tested against fake hosts only, not yet seen in a real OpenCode
2.x.

- Every task is read-only: on 2.x one that names `rust-reviewer` runs on the hidden `rust-reviewer` agent;
  on 1.x it runs on `review-task`. Other built-in tasks run on `review-task` (both have write and edit off), with the matching Claude Code agent's
  prompt (or the reviewed repository's own `.claude/agents/<name>.md`) before the task. A task still
  runs read-only commands (git, grep, the build's own checks) through bash.
- `review-task` is kept light on both lines, each by the hooks its host has. On 2.x the plugin's
  `context`, `compaction` and `generate` hooks — a step's request, the compaction's, one the host asks the
  session outside its steps — edit that agent's model requests in place, leaving out the repository's
  instructions however they reach the context (its rule files, one loaded on the way by a read, a change's
  notice) and every tool but glob, grep, read and shell (`light-agent.ts`); a compaction's summary passes
  as the summarizer wrote it. On 1.x the plugin's `experimental.chat.system.transform` hook edits the
  system text of that agent's requests in place (`light-agent-v1.ts`). The host calls it on every request
  of every session and names no agent, so a request is the agent's when its system text opens with the
  first sentence of the agent's file; there, in each string of the system text, everything from the first
  line that begins `Instructions from: ` to the string's end is cut, and the agent's prompt, the host's
  model line and the environment stay. That hook can change the system text only — it is shown no tool
  list and no tool result: on 1.19.5 a subdirectory's rule file still reaches the agent inside the result
  of a `read` under it. The agent's file denies the calls of the tools it names, craft's own `review`,
  `triage-findings`, `audit` and `craft-run` among them — its `"*_*"` reaches a name with an underscore only, so
  they are named — and on 2.x the hooks remove every offer but the four, and the texts, which a deny does
  not; on 1.19.5 the agent's requests carry five tools: bash, glob, grep, read and todowrite.
- Models: every tier runs on the calling session's model — the one that session recorded: on 1.x its
  newest message's, on 2.x the model set on the session; when it recorded none, OpenCode's default —
  unless the flags name `--models`: one `provider/model` for all, or
  `opus=provider/model,haiku=provider/model` (env `CRAFT_OPENCODE_MODELS`). `--concurrency <n>` caps
  the tasks at once (default 4, env `CRAFT_OPENCODE_CONCURRENCY`).
- The flags are the binary's: `--base`, `--depth light|full`, `--fresh`, `--delta` (a re-review of fix
  commits, which never approves), `--pr`, `--comment`, `--path`,
  `--run <dir>` to resume a stopped run, `--no-gate`, …. `--delta` needs a base after the merge-base:
  with the merge-base or an older commit — or no `--base` and no earlier round of the branch — the
  binary refuses it before anything runs, since that round would review the whole branch.
- `--pr <n>` from a checkout that lacks the PR's head (the trunk, say) reviews it in craft's own
  detached worktree, `~/.craft/worktrees/<repo>/pr-<n>-<head>`, one per head, shared by runs at once
  and never moved; your checkout is not touched. From the `review` tool the tasks are child sessions
  of your session, in your checkout's OpenCode, and read the worktree by its absolute path. When the
  binary runs its own `opencode run` (`craft review run --backend opencode` from a terminal), every
  task — and the agent check before them — runs there, so OpenCode loads the PR head's own
  `opencode.json`, `.opencode/` plugins, MCP servers and agent overrides: the PR's code runs even with
  `--no-gate`. Review a PR you do not trust on another host, with `--no-gate`. Project-installed craft
  agents are not in that worktree: install them globally (`install.sh --global`) or, on 2.x, add the package.
- A failed task is handed out again by the binary; the first usage-limit error stops new tasks and
  ends the run INCOMPLETE with how to resume it.
- If this OpenCode has no `review-task` agent (an install from before it), the review refuses to
  start, INCOMPLETE, and says to add the package (2.x) or rerun `install.sh`; it never runs a task on another, writable agent.
- If this OpenCode has no `rust-reviewer` agent, its tasks run on `review-task` with the
  rust-reviewer prompt, and the run is reported as degraded.

## Runs in the background (2.x)

On OpenCode 2.x `review`, `audit` and `triage-findings` return once the run has really started — the binary has taken
the arguments and begun its gate, or named the run directory — so you can go on talking to the model. What stops a run
before that is still the call's own answer: a wrong argument, a missing profile or agent, a refusal of the binary; the
first call after an upgrade also waits for the binary's download. The rest comes by itself:

- the answer arrives as a message in the session that started the run, headed `<background-result
  kind="craft-review" run="…" state="completed">` (`failed`, `stopped` or `lost` for a run cut short, with how to go on
  with it), and wakes the session. It says first that it is a tool's output; a file name or a title in it that spells the
  wrapper's own tag is shown with `&lt;`. A delivery OpenCode refuses is tried again for about a minute and a half, then
  logged and kept for the next time the project is used;
- ask the model how the run is going, or to stop it: the `craft-run` tool gives the runs' latest progress, age and run
  directory (`action` `status`) and stops one (`action` `stop`, `id` when the session has several). A stopped run files
  what it has and says how to go on: its resume, or a fresh start for one stopped during its gate or already over. Interrupting the session (Esc) no longer stops a run whose call has returned;
- leave the files under review as they are until the answer is there: the run reads your checkout as it goes (with
  `--pr` from a checkout without the PR's head, craft's own worktree);
- the run's tasks still nest under your session, and a permission question of one is shown in its prompt, but they no
  longer send it a message each. OpenCode offers no setting for that: craft marks them as OpenCode's own Code Mode marks
  the agents a script awaits, which 2.5.1, 2.6.3 and 2.6.6 were seen to keep quiet and 2.4.3 not;
- stopping or restarting OpenCode ends the run, as before. The next use of the project says so in that session, once,
  with the call that resumes it. A reload of the configuration does not touch a run.

The call waits for the end, as it did before, on OpenCode 1.x and on a 2.x before 2.5.1 or without the calls this needs;
when a subagent makes it, whose "started" its parent would take for the result; and under `opencode run --standalone`,
whose server ends with its turn. An `opencode run` against the background service cannot be told from the TUI: it prints
that the run started, and the answer lands in its session (`opencode run --session <id>` reads on there). For a script
that needs the answer, run it with `CRAFT_OPENCODE_WAIT=1` set for the server: `CRAFT_OPENCODE_WAIT=1 opencode run
--standalone …`, or in the service's own environment, where it holds for every session.

## Audit and triage

`/audit` and `/triage-findings` run the binary's own drivers the same way as the review:
`<checkout>/bin/craft audit run --backend opencode --events json --delegate` and
`… triage run …`, through the `audit` and `triage-findings` tools, each task a child session of the
calling session on the agent and model the binary names, the agents OpenCode lists handed to it, the
calling session's model unless `models` or `CRAFT_OPENCODE_MODELS` names one, at most `concurrency`
children at once; on 1.x a native TUI notification shows their progress, on 2.x the footer line. The
tools' arguments are the binary's flags by name: the audit's `path` (space-separated, one `--path` each),
`batch-bytes`, `lens-agents`, `cwd`, `run` and `dimensions` (`false`: `--no-dimensions`); the triage's `report`, `pr`, `base`, `pr-base`, `repo`,
`prior-ledger`, `prior-decisions` (files: `-` is refused, the binary's stdin carries the replies),
`recall` (`false`: `--no-recall`), `recall-degraded` (`--recall-degraded=<why>`) and `run`. The binary files each run's record. The answer is the binary's — the audit's verdict and report
path, the triage's plan file — and a run that did not finish is titled `stopped` or `INCOMPLETE` and
headed INCOMPLETE; the binary's line for going on (`craft … run --backend opencode --run '<dir>'`) is
rewritten into the call that does it, the tool again with `run` alone (the review's: `args` = `--run '<dir>'`).
When the project pins an MCP store (`CRAFT_MEMORY` or the `craft-memory:` line), the memory recall of a review, a triage or an audit runs on craft's `memory-recall` agent, not on `review-task` (any other backend's recall stays on `review-task`, as before; an MCP store found by capability and not pinned is out of its reach, so the session recalls it and passes the records):
read-only too, offered only the tools whose names read — read, glob, skill and a memory store's search, look,
list, get, read and recall tools, never a network-shaped or host tool — and none of the repository's instructions; it reads
nothing outside the repository but craft's own skills (on 1.x not even those), and its task sends it to none: the
memory skill's recall for the store is written into the task, wherever the binary found craft; it reaches the project's memory store itself and
the session passes no memory arguments. A session that already recalled may pass its records as
`prior-decisions` (a JSON list in the `priorDecisions` shape) with `recall` "false" (the review's
`--prior-decisions <file> --no-recall`), and `recall-degraded` when that recall failed or was cut short;
on a resume, `run` alone. Where the OpenCode does not list `memory-recall` (an older package or install), the
recall runs on `review-task`, which cannot reach an MCP store, and the run says so as degraded; when the project
pins an MCP store (`CRAFT_MEMORY` or the `craft-memory:` line), the binary refuses such a start unless given
`prior-decisions` or `recall` "false".
Neither the triage's nor the audit's run has been seen in a real OpenCode session yet.

## Model strategy

opencode is provider-agnostic, so the agents **inherit your configured session model** (none pin
a model). Tune by task — strongest model + high effort where reasoning is heaviest:

| Component | Suggested tier | Effort |
|---|---|---|
| architecture audit | strongest (e.g. Opus-tier) | high/xhigh |
| diff review | mid (e.g. Sonnet-tier); strongest when bug-finding is critical | high |
| security scan | mid | medium |
| Miri | mid | medium |
| (workflow scouting/synthesis) | cheap/mid | low/medium |

## Containment

The plugin registers the workflow tools, on 2.x `craft-run` beside them, and narrow hooks: craft's hook at the moment of work, and
the hooks that edit a light agent's model requests in place — `review-task`'s, and on 2.x the four
Rust review-lens agents': on 2.x `context`, `compaction` and `generate` (`light-agent.ts`), on 1.x
`experimental.chat.system.transform` (`light-agent-v1.ts`). These light-agent hooks touch no other agent's
request; the work hook, on 2.x, adds its block to the system text of the sessions it has told (below).
When you invoke a lens directly without a rubric path, it tries the project's copy first, then the `--global` skill
directory.
The work hook only remembers each session's parent and agent and notes compactions; craft's own agents
(`review-task` and the four Rust lenses) hear nothing from it, whether a subagent or a review task craft runs as a
session of its own. It adds two short lines
to a message asking for review work (findings, PR comments, a review), in a repo that declares its
own agents or work rules, once per session until a compaction — one text for every kind of request, which speaks
for the session's later requests too: load the `craft` skill and follow it, and the off switch; a later request in
another script hears a one-line reminder only beside a sign of PR or review work. A subagent's first message gets
the review-only line when its brief is a review (the pasted "Review only:" line, or a review request that names no
findings), the fix-only line when it carries the pasted "Fix only:" line, and both, each conditional, otherwise. On 1.x the lines
arrive as a synthetic part after the message (`chat.message`), which the TUI does not show. On 2.x your
message is left as you wrote it: the session `prompt` hook only notes what was said to that session, and
the `context` hook adds it as one block at the end of the system text of each of that session's model
requests — each line once, in the order first said, until the session is deleted — so nothing appears in
the transcript or the history, and a compaction does not erase it. What a session was told is also kept in
one small file per session under `~/.craft/said/`, so a restarted OpenCode keeps telling it; a file goes
when its session is deleted, or once craft's hook log no longer holds the session's line. A `~/.craft`
an older craft left group-writable has its write bits for others dropped (0775 becomes 0755); where the directory cannot be trusted (a link, another
user's, or a home others may write), the session is told from memory only and the model is told once, so it
can tell you. The plugin's own line about a failed download of the binary goes into the next request only. Silent everywhere else, off with `CRAFT_ROLE_HOOK=0` or a `craft-role-hook: off` line in
`AGENTS.md` / `CLAUDE.md`. Each firing appends one line to `~/.craft/hooks.jsonl`. A run in the background keeps one record in OpenCode's plugin storage until its answer is delivered. No permission
interception, and one tool-call interception, on 2.x only: in the same repos and with the same switch, a shell
call that replies on a pull request (`gh pr comment`, `gh pr review`, a `gh api` comment or review) is refused
through the plugin's `execute.before` hook — the call does not run — while the PR's head carries fixes after its
last review that no craft review has read; the refusal names the light re-review to run on a clean tree, and a
command repeated with `CRAFT_REREVIEW_WAIVED=1` in front of `gh` (your waiver) passes. `CRAFT_ROLE_HOOK=0` turns
it off for you, a `craft-role-hook: off` line in AGENTS.md or CLAUDE.md for the repository. It asks the cached
binary (`craft hook pr-reply`), which asks GitHub through your `gh`; with no binary, or when it cannot check, the
call runs, and the plugin logs why and shows it as a toast through the review footer's TUI plugin (an absent or
failing binary once per session, where the hooks speak). **1.x is not covered**: its
`tool.execute.before` hook was never observed refusing a call, so the plugin adds none there. It talks only to
the local opencode server and opens no ports. Its decision
is the `craft` binary of the plugin's version (`craft hook opencode-message`), run from
`~/.craft/bin/<version>/`; when that is not there yet and the repo declares roles or rules (the switch
on), the hook starts its download in the background, at most once an hour (`bin/craft --ensure
--background`, from the GitHub release, its SHA-256 checked) — its one outbound call; a failed
download is said once, as a line in the message part asking the model to tell you (a plugin has no
line of its own in OpenCode), with its log `~/.craft/bin/<version>.log`. Installed project-scoped by default. If the binary fails, the hook
is silent and the tools still work.

## Parity caveats

- Skill sub-files aren't first-class bundled in opencode — the agent reads them by path on demand.
- `craft:` namespace prefixes in skill bodies are cosmetic here (skill name = bare dir); the model
  still resolves them.
- Workflow determinism rides on opencode's child-session API; the plugin retries sequentially and
  surfaces a clear error if a child session is stuck (opencode #8528 / #6573).
- **On 2.x the child-session reply is read as a probe saw it, not yet in a review.** The plugin admits
  the prompt and reads the session's context until it ends with an `idle` entry; the reply is the last
  assistant message before it when its outcome is `succeeded`, and any other outcome is the child's
  error. That shape
  was seen on opencode 2.2.7 by a probe; a craft review's child sessions have not been seen yet.
- **Observability.** The review's, the audit's and the triage's records in the shared `~/.craft/runs/` store
  are the binary's own, as on every host. The hidden review agents do not self-log, so a standalone
  hidden-agent invocation is not recorded.
