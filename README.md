# craft

**AI code review for the change your coding agent just made.**

craft is an AI code review tool that runs inside Claude Code, OpenCode, Codex, pi and Antigravity CLI. It checks code quality before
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
`curl` or `wget`); what else a host needs is said under it.

### Claude Code

```
/plugin marketplace add gurinderu/craft
/plugin install craft@craft
```

### OpenCode

OpenCode 2.x:

<!-- x-release-please-start-version -->
```bash
opencode plugin add git+https://github.com/gurinderu/craft#opencode-v0.71.0
```
<!-- x-release-please-end -->

OpenCode 1.x installs with `integrations/opencode/install.sh` from a checkout of a release tag. Upgrading, the
model strategy and what differs from Claude Code: [integrations/opencode/README.md](https://github.com/gurinderu/craft/blob/main/integrations/opencode/README.md).

### Codex

<!-- x-release-please-start-version -->
```
codex plugin marketplace add gurinderu/craft --ref v0.71.0
codex plugin add craft@craft
```
<!-- x-release-please-end -->

Then open `/hooks` in the Codex TUI and trust craft's hooks: Codex runs a plugin's hooks only once you trust them.

To move to a new release, remove the marketplace first — Codex refuses to add `craft` again from another tag:

<!-- x-release-please-start-version -->
```
codex plugin marketplace remove craft
codex plugin marketplace add gurinderu/craft --ref v0.71.0
codex plugin add craft@craft
```
<!-- x-release-please-end -->

Why the tag is pinned, and the sandbox fix for Ubuntu 24.04:
[integrations/codex/README.md](https://github.com/gurinderu/craft/blob/main/integrations/codex/README.md).

### pi

<!-- x-release-please-start-version -->
```sh
pi install git:github.com/gurinderu/craft@v0.71.0
```
<!-- x-release-please-end -->

The pi package brings the review, the triage and the audit, none of craft's other skills. Details:
[integrations/pi/README.md](https://github.com/gurinderu/craft/blob/main/integrations/pi/README.md).

### Google Antigravity CLI

From a clean checkout of a release that includes `integrations/agy/`, with `agy` on the path:

```sh
sh integrations/agy/package.sh ../craft-agy
agy plugin install ../craft-agy
```

Use a new directory for the package. See [the Antigravity guide](integrations/agy/README.md) for permissions and upgrades.

## Your first review

Ask your agent for a craft review of your branch. This is what runs it on each host:

| Host | The review |
|---|---|
| Claude Code | the `craft:review` workflow — ask Claude to run it on your branch |
| OpenCode | `/craft-review` |
| Codex | the `craft:codex-review` skill |
| pi | `/skill:craft-review`, or just ask |
| Antigravity CLI | ask for the `craft-review` skill |

The skills need no command: the agent loads one when your work matches its description — `rust-testing` when you
write Rust tests, `nix-flakes` when you edit a flake. In Claude Code and Codex they appear as `craft:<name>`.

Optionally, once per repository, `craft:review-init` (`craft init`) records the external systems your code talks to
and which check of your CI runs what; the review then reads those systems' source at the version you deploy.

## What works where

| | Claude Code | OpenCode | Codex | pi | Antigravity CLI |
|---|---|---|---|---|---|
| Skills | all | all but `codex-review`, `codex-triage`, `codex-audit` | all | `craft` and `craft-review` only | the three below |
| Diff review | yes | yes | yes ¹ | yes ² | `craft-review` ¹ |
| Triage of findings | `craft:triage-findings` | `/triage-findings` ¹ | `craft:codex-triage` ¹ | `craft_triage` ¹ | `craft-triage` ¹ |
| Audit of the whole project | `craft:audit` ¹ | `/audit` ¹ | `craft:codex-audit` ¹ | `craft_audit` ¹ | `craft-audit` ¹ |

¹ New, not yet observed in a real session. ² Observed from a checkout, not yet as an installed package.

Linux and macOS. On Windows the binary is built for x86_64, but craft has not been run there.

## Before the first review

The review's mechanical gate **builds and runs the reviewed branch's code on your machine**: clippy runs its build
scripts and proc macros (inside the repository's flake dev shell when it defines one, whose `shellHook` runs too),
and `nix flake check` runs its checks. On a Rust change, where `cargo mutants` is installed, the review also **runs
the branch's unit tests**. For a branch you do not trust, pass `gate=false` (`--no-gate` on the command line): it
turns off both.

On Antigravity CLI use a container or VM as well: `--sandbox` depends on host support and shell permissions.
On pi and OpenCode that is not enough. pi has no sandbox: a review task's shell runs with your permissions, so
review an untrusted branch with `--no-gate` and inside a container or VM. On OpenCode 1.x a `--pr` review loads the
PR's own OpenCode configuration and plugins, so its code runs even with `--no-gate`: review it on another host. See
[integrations/pi/README.md](https://github.com/gurinderu/craft/blob/main/integrations/pi/README.md) and
[integrations/opencode/README.md](https://github.com/gurinderu/craft/blob/main/integrations/opencode/README.md).

## More

Running the `craft` binary yourself — triage and audit, live runs, task cost, the repository profile:
[docs/cli.md](https://github.com/gurinderu/craft/blob/main/docs/cli.md). The catalogue of skills, agents and hooks
and the repository's layout: [MAP.md](https://github.com/gurinderu/craft/blob/main/MAP.md). Working on craft itself:
[AGENTS.md](https://github.com/gurinderu/craft/blob/main/AGENTS.md).

## License

MIT — see [LICENSE](https://github.com/gurinderu/craft/blob/main/LICENSE).
