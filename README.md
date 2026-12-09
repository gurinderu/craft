# craft

**AI code review for the change your coding agent just made.**

craft is an AI code review tool that runs inside Claude Code, OpenCode, Codex and pi. It checks code quality before
the pull request is opened: point it at a branch and it comes back with one report and a verdict — Approve, Warning
or Block.

- **Many narrow passes instead of one general one.** Each changed file goes to the lenses of its language — Rust,
  Nix, SQL, or general lenses for everything else — and each lens looks for one kind of defect: correctness,
  security, concurrency, error handling, tests, backward compatibility, broken invariants.
- **Findings are checked before you read them.** A finding that can decide the verdict is verified against the code
  by a separate pass: one that does not hold is listed apart as refuted, and one that was not checked is marked so.
  Each finding names the harm — who is hurt and how they recover — and its severity is capped by that harm.
- **Real tools come first.** For Rust and Nix, clippy, semgrep, `nix flake check`, statix and deadnix run before any
  lens does; a red check blocks.
- **It learns your project.** A finding you already decided on is set aside while the code it concerns stays
  unchanged; the systems your code talks to, once you name them, are read at the version you deploy; a second review
  of a branch reads only the fix commits.
- **It says what it did not review.** When part of a change could not be reviewed, the verdict says so instead of
  showing a green one.
- **It runs where you already work** — in your agent's own session, with your own login. There is no service to
  sign up for, and craft declares no plugin dependencies.

craft also carries the knowledge its review judges by as **skills** your agent loads while it writes code: Rust and
Nix in full — testing, errors, ownership, concurrency, unsafe, flakes, packaging and more.

## Install

Pick your host. The `craft` binary the review runs is downloaded on first use into `~/.craft/bin/<version>/` (with
`curl` or `wget`); `~/.craft/current` links to the newest one run here, for running `craft` by hand (not on Windows). What
else a host needs is said under it.

Run by hand, `craft review|triage|audit run` has no plugin above the binary to read craft's agents and skills from. It
takes Claude Code's installed copy of its own version when there is one; otherwise name the plugin with
`--craft-root <dir>` (an installed plugin's directory or a craft checkout) or `CRAFT_ROOT`. A continuation (`--run`) uses
the root its run saved unless named another; one no longer there is passed over for the one found as above, and
the run notes it. Every run says on stderr which root it uses. The line a run prints to continue it — in its answer and its
report (an audit's `finished.json` too) — names the command that last ran it, with the flags that shaped how its tasks ran
(`--models`, `--thinking`, `--host-bin`, `--concurrency`), so it works copied as it is.

`--concurrency` is a ceiling, not a promise. When the provider refuses a task for its request rate (a 429, "too many
requests", a rate limit), the run holds that model's next task back — a backoff from one second to a minute, or as
long as the provider asked when that is longer, up to two minutes, with some jitter — and every refusal does so, a
longer hold already set kept. In each round a task is asked again after a refusal without spending an attempt; three
such refusals per task are free, and a refusal of a task already in flight when the model last slowed uses none of
them. A refusal within those three that is not one already in flight when the model last slowed also halves the tasks
the run keeps in flight for that model, never below one. Past those three, a task the provider still refuses only
holds its model back and fails as any other does. Tasks already running are left to finish. After a run of tasks the
provider accepts, it adds one back, never above `--concurrency`. Each change is one progress line (`⏬`, `⏳`, `⏫`),
with the hold in force. The width reached is kept in the run, so a continuation starts there. At one task at a time,
the refusals within free asks that are not ones already in flight when the model last slowed count toward stopping the
run: eight in a row, or ten minutes of the holds they waited, stop it INCOMPLETE with that cause, to continue later;
the counts are each model's and each round's own, and any task of that model the provider takes ends them. So a task
the provider refuses for itself — alone or among tasks it takes — fails as a task and never stops the run; three or
more tasks of one model refused for everything in a round stop it, while tasks of different models are counted apart,
so fewer per model fail as tasks; two of one model refused for everything stop it only if the holds they waited reach
ten minutes (long provider hints), and else fail as tasks. An account's usage limit still stops the run at once.

A refusal for the account's balance or quota stops the run at once too, INCOMPLETE as on the usage limit, naming the
cause as `the provider refused for its account's balance or quota: <the host's line>`, to continue once the account is
paid; no other task is started. Only a sign that names the balance stops it: a 402, an `insufficient_quota` or
`insufficient_balance_error` code, the words "Insufficient Balance", Codex's own `ERROR: Quota exceeded.` line, or one of
the account caps OpenCode names that no wait cures — the codes `CreditLimitExceeded`, `billing_error` and
`usage_not_included`, or the words "package has expired" or "plan does not yet include". The usage limits of OpenCode's
own service reset instead — its free usage limit, a workspace's budget, a model's spend limit ("You've reached the spend
limit for this model") and OpenCode Go's usage limit — so they stop the run as the account's usage limit does, named so,
to continue once the limit resets. The words "exceeded your current quota" or "check your plan and billing details"
alone, a budget "exceeded" on a 429, and OpenCode's `provider.quota` type alone stop nothing: a free tier's per-minute
quota says them on a 429 that asks for a wait, so such a 429 is paced as a refusal for the request rate, and stops the
run only as the pace's bound does. The sign is read only from what the host itself reported, never from the agent's text or a tool's
output: OpenCode's error events (their words, their status, their type and a balance code in the provider's body);
Codex's own error lines on stderr in the shapes it gives a provider's refusal (`ERROR: unexpected status …`,
`ERROR: exceeded retry limit, last status: …`, `ERROR: rate limit exceeded: …`, `ERROR: Quota exceeded. …`,
`ERROR: We’re currently experiencing high demand…`); pi's failed
final message — or, on a failed exit with no event, what it printed — and its stderr; and a delegated task's runtime
error, which the OpenCode plugin words with the provider's status and its body's codes beside the error's type
(`the child session failed (provider.quota; status 402; insufficient_quota): …`). A plugin older than the binary words
neither: a delegated 402 or `insufficient_quota` whose words name no balance is then paced, not stopped, until the
plugin is updated. Any other error the host reported for a task that gave no answer is named in that task's failure and
the report (`no answer came back; its host reported: <line>`), rather than only that no answer came back; such a task
is retried as before, its retry's prompt saying only that its host reported an error, never the error's words, which may
quote the provider or the reviewed repository. That line is OpenCode's last error event, pi's failed final message,
Codex's last line on stderr when it is one of Codex's own error lines above (any other `ERROR:` line may be a command's
output, and names nothing), or a delegated task's runtime error.

### Claude Code

```
/plugin marketplace add gurinderu/craft
/plugin install craft@craft
```

### OpenCode

OpenCode 2.x:

<!-- x-release-please-start-version -->
```bash
opencode plugin add git+https://github.com/gurinderu/craft#opencode-v0.63.0
```
<!-- x-release-please-end -->

OpenCode 1.x installs with `integrations/opencode/install.sh` from a checkout of a release tag. Upgrading, the
model strategy and what differs from Claude Code: [integrations/opencode/README.md](https://github.com/gurinderu/craft/blob/main/integrations/opencode/README.md).

### Codex

<!-- x-release-please-start-version -->
```
codex plugin marketplace add gurinderu/craft --ref v0.63.0
codex plugin add craft@craft
```
<!-- x-release-please-end -->

Then open `/hooks` in the Codex TUI and trust craft's hooks: Codex runs a plugin's hooks only once you trust them.

To move to a new release, remove the marketplace first — Codex refuses to add `craft` again from another tag:

<!-- x-release-please-start-version -->
```
codex plugin marketplace remove craft
codex plugin marketplace add gurinderu/craft --ref v0.63.0
codex plugin add craft@craft
```
<!-- x-release-please-end -->

Why the tag is pinned, and the sandbox fix for Ubuntu 24.04:
[integrations/codex/README.md](https://github.com/gurinderu/craft/blob/main/integrations/codex/README.md).

### pi

<!-- x-release-please-start-version -->
```sh
pi install git:github.com/gurinderu/craft@v0.63.0
```
<!-- x-release-please-end -->

The pi package brings the review only, none of craft's other skills. Details:
[integrations/pi/README.md](https://github.com/gurinderu/craft/blob/main/integrations/pi/README.md).

## Use

Ask your agent for a craft review of your branch. This is what runs it on each host:

| Host | The review |
|---|---|
| Claude Code | the `craft:review` workflow — ask Claude to run it on your branch |
| OpenCode | `/craft-review` |
| Codex | the `craft:codex-review` skill |
| pi | `/skill:craft-review`, or just ask |

The skills need no command: the agent loads one when your work matches its description — `rust-testing` when you
write Rust tests, `nix-flakes` when you edit a flake. In Claude Code and Codex they appear as `craft:<name>`.

Once per repository, `craft:review-init` (`craft init`) can record the external systems your code talks to and
which check of your CI runs what. The review then reads those systems' source at the version you deploy. It is
optional.

When a craft workflow fails in Claude Code with `at workflow.js:<line>:<column>`, that place is in the bundled
engine. From the root of the craft plugin that ran it, use
`sh integrations/shared/craft-cli.sh engine-map <engine> workflow.js:<line>:<column>` to find the line in craft's
source. The workflow skills tell the agent to run this command.

After a while of reviews, `craft:retro` reads your runs in that repository — where the minutes and tokens went,
which lenses found nothing, what did not run — and proposes changes to that profile, written only on your word,
and a draft issue about craft itself, sent only if you choose.

### What works where

| | Claude Code | OpenCode | Codex | pi |
|---|---|---|---|---|
| Skills | all | all but `codex-review`, `codex-triage`, `codex-audit` | all | `craft` and `craft-review` only |
| Entry skill `craft` — where each kind of review work goes | Claude Code's routes | OpenCode's routes | Codex's routes | pi's routes |
| Diff review | yes | yes | yes — new, not yet observed in a real session | yes — observed from a checkout, not yet as an installed package |
| `triage-findings` workflow | yes | yes (`/triage-findings`, the binary's) — new, not yet observed in a real session | yes (the `craft:codex-triage` skill, the binary's) — new, not yet observed in a real session | no |
| `audit` workflow (the whole project) | yes — new, not yet observed in a real session | yes (`/audit`, the binary's) — new, not yet observed in a real session | yes (the `craft:codex-audit` skill, the binary's) — new, not yet observed in a real session | no |

Linux and macOS. On Windows the binary is built for x86_64, but craft has not been run there.

### Live runs and history

```sh
craft tui
craft runs tree
craft runs tree --watch
craft runs tree --history --project /path/to/repo
craft runs tree --json
```

`craft tui` opens a live browser: project → run → execution → phase → agent attempt.
Use ↑/↓ (or `j`/`k`) to select, ←/→ to fold, **Enter** for details, **Tab** for
Active / History / All, `/` to search, `[`/`]` for history pages, and `r` to read a
selected run's report. PgUp/PgDn scroll details; `q` or Ctrl-C closes the viewer
while the runs keep working. Refresh is every half second; a viewer can attach after
a run has started. `--watch` is a simpler refreshing tree; redirected output uses
the static tree or NDJSON. Ordinary `runs` tables use comfy-table.

All three views accept `--store`, `--project`, `--active` or `--history`, and
`--limit` / `--offset` for history (100 runs per page by default). Live runs are
never removed by the history limit. The store defaults to `~/.craft/runs`.

### What each task cost

```sh
craft runs tasks --project my-repo
craft runs tasks --by-lens --since 2026-12-01
craft runs tasks --run ~/.craft/runs/cli/<run> --json
```

`craft runs tasks` prints one row per task of the runs the filters keep: its lens
and round, the host and model, the changed files and lines it was given, the
tokens the host reported, how it ended (answered, retried, died or abandoned), the
findings it raised and how many were confirmed. `--by-lens` sums them per lens,
host and model: the task count, the median tokens and lines, and the tokens per
thousand changed lines. A spend the host did not report shows as `?` (`null` in
`--json`), never 0: opencode and pi report it, and so does a task the OpenCode
2.x plugin runs as a child session; Codex and the OpenCode 1.x plugin do not yet,
and under Claude Code the per-task spend is not reported to the binary. Runs
from before this release have no per-task data.

Live snapshots cover native `review run`, `triage run` and `audit run` on Codex,
pi and OpenCode, including the OpenCode plugin's delegated children. Claude Code's
Workflow-driven runs appear through their finished records; they do not publish
these live snapshots. Old records remain browsable with **agents / models: not
recorded**. New attempts show requested agent/model separately from host-reported
identity; an unreported identity says **unknown**, including Codex outputs that do
not name a model. OpenCode 2.x identity names the model request observed by the
host, not an independent attestation from the provider.

### Triage with the binary

`craft triage run` turns a review report, PR review threads, or both into a fix plan using Codex,
pi or OpenCode's agents:

```sh
craft triage run --backend codex --report review.md
craft triage run --backend pi --pr 123 --cwd /path/to/repo
```

Use `--backend opencode` for OpenCode. On Codex `--pr` gathers nothing — each task is a `codex exec -s read-only`,
which has no network — so fetch the PR's review threads into the `--report` file yourself, as the `craft:codex-triage`
skill says. `--models` and `--concurrency` configure the host just as
for `craft review run`; `--help` lists the other options. Progress goes to stderr; stdout names
the plan file and summarizes the outcome. The calling session reads `plan.json` and handles the
fixes and issues. The command itself gathers and checks findings, then writes the plan and its
run record. Relative report paths start at the calling directory, even when `--cwd` or `--repo`
points at another repository.

Continue a stopped run with `craft triage run --backend codex --run /path/to/run`. A continuation
keeps the recorded repository and sources; new `--report`, `--pr`, `--base`, `--pr-base`,
`--prior-ledger`, `--prior-decisions`, `--no-recall` and `--recall-degraded` arguments are refused.
An unfinished or stopped run exits nonzero. Host tool permissions stay the same as for review;
unavailable project memory is reported as degraded. When the host's agents cannot reach the
project's memory store (an MCP store), recall in the calling session and pass
`--no-recall --prior-decisions <file>`: the run asks no recall of its own and applies only those
records; add `--recall-degraded=<why>` if that recall failed or was cut short, and the plan says so. OpenCode's `/triage-findings` runs this command with `--delegate`, each task a
child session of the calling session; installed-host behavior has not yet been observed.

### Audit with the binary

`craft audit run` audits a whole project as it stands — every tracked file, not a diff — using
Codex, pi or OpenCode's agents:

```sh
craft audit run --backend codex
craft audit run --backend pi --cwd /path/to/repo --path src
```

`--path` (repeatable), `--batch-bytes` and `--lens-agents` scope the audit; `--models`,
`--concurrency` and the other host options are those of `craft review run`. Before any agent, the
audit runs the review's mechanical gate once over the audited files, every line counted as changed:
clippy and semgrep with the repository's rules for Rust, `nix flake check`, statix and deadnix for Nix.
Like the review's, it **builds and runs the project's code on your machine**; `--no-gate` skips it and
the report says so, and `--gate-budget <seconds>` bounds it (900 by default). clippy lints every
package holding an audited file — a package it did not lint leaves the gate unknown, never a pass —
and runs `--locked`, writing no tracked file of your checkout (its build output still goes to `target/`). A red gate is the verdict, Block, and no lens runs — the report names the lenses
not run; a gate that could not be established holds a clean verdict at Warning. Beside the lenses,
outside the `--lens-agents` budget, each **dimension** is one agent over the whole audited scope:
architecture, dead code, duplication and test health in any language, and when the project has Rust,
its security toolchain (cargo-audit, cargo-deny, cargo-geiger), Miri (only with `unsafe`), semver (only
for a library meant for publishing), the build matrix, dependency hygiene, unused crates (each candidate
verified) and crate decomposition. Three of them are given what `codebase-memory-mcp` says of the whole
project when it answers, indexed as the review indexes it. A dimension that did not run — a tool it needs
missing, an answer naming no evidence, an agent that died — is named NOT RUN in the report and holds a
clean verdict at Warning until a continuation runs it; `--no-dimensions` runs none and the report names
them skipped. A finding resting only on a broken form rule the repository writes down (file or
function size, layout, naming, style) is at most Medium — no change brought it — so alone it never
blocks; any other written rule is judged as the review judges it. A finding placed on a file under
none of the `--path`s stays in the report, marked outside the requested scope with why, and is
judged as one inside them: Medium and above verified, all counted in the verdict as usual. Progress goes to
stderr; stdout gives the verdict, the path of `report.md` and the counts of files left unread,
findings left unjudged and unverified Low and Info findings. The command writes the report and
its run record; it posts nothing. It exits 0 only when the audit read every file and judged
every finding at Medium or above, or ended Block on a red gate before any lens; an INCOMPLETE,
stopped or unfinished audit exits nonzero, a refused argument exits 2 before anything runs, and a
run another process holds exits 75, its step not run: run the same command again once it is
done.

Continue with `craft audit run --backend codex --run /path/to/run`: a stopped audit goes on, and
a finished one reads what it left unread or unjudged. A continuation keeps the recorded repository
and scope, and never runs the gate again; new `--path`, `--batch-bytes`, `--lens-agents`,
`--no-gate`, `--gate-budget`, `--no-dimensions`, `--run-dir`, `--record` and `--record-root` arguments are refused, a
resume of an audit its red gate ended runs no lens, and an audit a signal stopped during its gate
is gone on with only by a new one. OpenCode's `/audit` runs this command with `--delegate`, each
task a child session of the calling session. Installed-host behavior has not yet been observed.

## Before the first review

The review's mechanical gate **builds and runs the reviewed branch's code on your machine**: clippy runs its build
scripts and proc macros (inside the repository's flake dev shell when it defines one, whose `shellHook` runs too),
and `nix flake check` runs its checks. The gate has five minutes: the changed packages of one Cargo workspace go to
one clippy run (and one pedantic pass), semgrep runs beside them from the start, and a tool the time did not let
start is named as not started, with the runs that took the time — its signal unknown, never a pass. On a Rust change whose gate's checks passed (a seed tool that did not
answer leaves its track unknown and does not stop them), and where `cargo mutants` is installed,
the review also **runs the branch's unit tests**: cargo-mutants runs, once per mutant of the changed lines, the unit
tests of the mutant's own package (its library's and binaries', not its integration tests — a package whose targets
cannot be told apart runs its whole suite, and the report says so), beside the lens rounds, for up to 10 minutes. A
survivor is reported as a mutant no unit test of its package caught, not as a missing test. When the mutants do not
all fit, a sample is tested — one of each changed file first, then the rest in turn as the budget allows — and the
report says how many of how many and names a file none of whose mutants was tested. Unit tests with side effects (a
database, the network) or heavy ones run then too. The reviewer's profile turns this off or bounds it: ask the `craft:review-init` skill to turn the mutants
off or give them a budget, and it writes the `[mutants]` section of `~/.craft/projects/<id>/review.toml` while
keeping the rest. Do not run `craft init --write --mutants off` alone: a write rebuilds the whole profile from the
flags it is given, so it would drop your integration points, CI map and lenses (an allowed list of lenses, the
`[allowed]` section, is the one part a write keeps unless it names it; a craft binary older than the release that
brought the list ignores it and chooses the lenses as without one). `craft init --write --allow-current` writes as that
list every lens the review runs on the repository today, so you turn one off by deleting its line; every list records
the craft, the lenses and the repository's own reviewers (`.claude/agents`) it was written from, and a review under it
names each lens a later release adds and each reviewer the repository adds after it, which the list cuts until
`craft init` writes it again. For a branch you do not trust, pass `gate=false`
(`--no-gate` on the command line): it turns off both.

On pi and OpenCode that is not enough. pi has no sandbox: a review task's shell runs with your permissions, so
review an untrusted branch with `--no-gate` and inside a container or VM. On OpenCode 1.x a `--pr` review loads the
PR's own OpenCode configuration and plugins, so its code runs even with `--no-gate`: review it on another host. See
[integrations/pi/README.md](https://github.com/gurinderu/craft/blob/main/integrations/pi/README.md) and
[integrations/opencode/README.md](https://github.com/gurinderu/craft/blob/main/integrations/opencode/README.md).

## What is inside

- **The review** — `review`, the diff review; beside it `audit`, the audit of a whole project in any language — every
  tracked file as it stands, not a diff —, and `triage-findings`, which turns review findings and PR comments into one ordered fix plan.
- **Skills** — Rust (testing, errors, ownership, concurrency, traits, performance, unsafe, architecture, security
  and the domains: web, CLI, fintech, cloud-native, embedded, ML), Nix (flakes, packaging, dev shells, NixOS), the
  review rubrics and rules, backward compatibility, controller races, project memory.
- **Hooks** — in a repository that declares its own agent roles or review rules, craft tells the session to load its
  entry skill, `craft`, for a review, review findings, PR comments or an audit, and gives a subagent the line for its
  own brief; the rules themselves live in the skills. These are silent elsewhere and off with `CRAFT_ROLE_HOOK=0`. One more hook speaks in any
  repository and has no switch: after `gh pr create` in Claude Code it warns when the new PR has no finished full
  craft review. In a repository with roles or rules, a hook refuses — the command does not run — a command that
  replies on a pull request (`gh pr comment`, `gh pr review`, a `gh api` comment or review) while the PR's head
  carries fixes after its last review that no craft review has read (Claude Code, Codex and OpenCode 2.x; not
  OpenCode 1.x). Run the light re-review it names on a clean tree; or, when you have waived the re-review, repeat
  the command with `CRAFT_REREVIEW_WAIVED=1` in front of `gh`. It has the same switch as the role hooks:
  `CRAFT_ROLE_HOOK=0` turns it off for you, a `craft-role-hook: off` line in AGENTS.md or CLAUDE.md for the
  repository. And in any repository where a release's review has finished (a review of a release-please release
  PR) or your reviews have piled up — 20 runs, the last 3 without a clean verdict, or two weeks and 5 runs since
  the last retro — the session start offers `craft:retro`, at most once a day; it never runs it for you, and `CRAFT_RETRO_HOOK=0` turns the offer off.

The full catalogue, what each hook says and when, how the workflows run and how the repository is laid out:
[MAP.md](https://github.com/gurinderu/craft/blob/main/MAP.md). The run records the workflows write: [docs/observability.md](https://github.com/gurinderu/craft/blob/main/docs/observability.md). Working on
craft itself: [AGENTS.md](https://github.com/gurinderu/craft/blob/main/AGENTS.md).

## License

MIT — see [LICENSE](https://github.com/gurinderu/craft/blob/main/LICENSE).
