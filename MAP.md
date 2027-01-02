# craft — collection map

The plan for `craft`: an opinionated set of engineering skills that fully own craft's **Rust** and
**Nix** knowledge and stay **self-contained** — no plugin dependencies, no generic
engineering-process content. It replaces `rust-skills` entirely.

## Principles

1. **Own the domain; leave generic process out.** craft carries only Rust/Nix domain knowledge.
   The language-agnostic *discipline* (the debugging method, verification, how to plan or run a
   development process) is intentionally out of scope — craft names no external process skills and
   declares no plugin dependencies; bring your own. craft ships its own tools for the cycle
   (memory, review, triage, the fix loop — `addressing-findings`), and they yield to the
   consumer's declared process: a role or rule the project declares for a step runs that step.
   The entry skill `craft` routes review work to the skill, engine or tool of the host the session
   runs in. A SessionStart hook (Claude Code and Codex; the OpenCode plugin carries the same work-moment
   line) tells a repo that declares its own roles or work rules to load that entry skill for review
   work, again when a message asks for review work, gives a subagent that work is handed to the line
   for its own brief, and, when the session dispatches the repo's own reviewer agent, points to the
   entry skill for craft's review of the same range; the rules live in the skills, not in the hooks;
   it is silent elsewhere and can be switched off.
   Skills reference *each other* — that cross-linking is the collection's cohesion.
2. **Concrete over Socratic.** Good/Bad code and decision tables, not just "ask yourself…".
   (`rust-skills` is reasoning-first; `craft` is action-first.)
3. **Organized by task, not by error code.** One skill per thing you're *doing*
   (testing, reviewing, handling errors), not per compiler error number. Fewer, fatter skills.
4. **Progressive disclosure.** Lean `SKILL.md` entry + sub-files loaded on demand.
5. **No internal duplication.** Each topic is owned by exactly one skill; others point to it.

## Naming

- Skills: `<lang>-<topic>` (e.g. `rust-testing`). `craft` is multi-language over time —
  the prefix keeps namespaces clean once `go-…`, `ts-…` etc. appear.
- Agents: by role (`rust-reviewer`).
- Cross-cutting/language-agnostic skills (later): bare topic name (e.g. `git-workflow`).

## Conventions

- Crate versions in examples track the latest stable release; `edition = "2024"`.
- Skills reference **each other** (e.g. `rust-cli` points at `rust-errors` for the error strategy): principle 1.
  A skill marked `review` or `both` names no developer-only skill: `rust-review` points at its own topic rubrics
  (`rust-review/testing.md` for how to write missing tests). A lean `SKILL.md` entry plus sub-files loaded on demand: principle 4.

## Rust skill set

Status: ✅ done

| Skill | Status | Scope | Does NOT cover (owner) |
|---|---|---|---|
| `rust-testing` | ✅ | unit/integration/doc, async, rstest, proptest, cargo-fuzz, cargo-mutants, mockall, insta, testcontainers, coverage, runner, CI | benchmarks → `rust-performance` |
| `rust-review` | ✅ | cargo gate, dependency-context step (review against pinned versions), severity checklist + **ID-tagged rule catalog** (`rules.md`), verdict; **exclusion catalog** — false-positive precedents + the `KEEP-*` non-reasons, each demanding a trace (`fp-rules.md`); premise grounding (`whereChecked`); the mirror walk (enforcement asymmetry); measured severity magnitude; **public-API design pass** (Rust API Guidelines checklist → `api-design.md`); requesting a craft review (agent dispatch + crafted brief); the Rust "what proves what" verification table; the nine **topic rubrics** the review, audit and triage load beside it — `architecture.md`, `concurrency.md`, `ecosystem.md` (compile times included), `errors.md`, `idioms.md`, `performance.md`, `testing.md`, `traits.md`, `unsafe.md`, each seeded from the developer skill of its topic | writing the code → the developer skill of the topic (`rust-testing`, `rust-errors`, …) |
| `rust-errors` | ✅ | `Result`/`Option`, `?`, domain failures vs defects (ZIO model), thiserror vs anyhow, library-vs-app design, recovery/retry/circuit-breaker | panics as control flow → `rust-idioms` |
| `rust-ownership` | ✅ | borrowing, lifetimes, `Cow`, smart pointers (`Box`/`Rc`/`Arc`), interior mutability (`Cell`/`RefCell`); fixes for E0382/E0597/E0499/E0502 | cross-thread sharing/`Send`+`Sync` → `rust-concurrency` |
| `rust-concurrency` | ✅ | threads vs async, `Send`/`Sync`, `Arc<Mutex>`, channels, tokio, deadlocks, lock-across-await | single-thread `Rc`/`RefCell` → `rust-ownership` |
| `rust-traits` | ✅ | generics, trait bounds, static vs dynamic vs **enum dispatch**, object safety, type-driven design (newtype, typestate, `PhantomData`, sealed) | lifetimes mechanics → `rust-ownership` |
| `rust-performance` | ✅ | measure-first, criterion/divan benchmarks, profiling, build config (LTO/codegen-units/target-cpu), PGO, heap allocs (arenas, compact strings), hashing, type sizes, iterators, safe SIMD/autovectorization, inlining & code layout (`#[cold]`) | correctness tests → `rust-testing`; `get_unchecked` / arch-specific SIMD intrinsics → `rust-unsafe` |
| `rust-unsafe` | ✅ | `unsafe`, raw pointers, FFI, `// SAFETY:` invariants, `#[repr]` layout, UB, Miri | safe abstractions → `rust-ownership` |
| `rust-idioms` | ✅ | idiomatic style, naming, clippy lints, rustdoc conventions, anti-patterns & common mistakes (catalog of Good/Bad) | the review *process* → `rust-review`; publish-doc/semver → `rust-ecosystem` |
| `rust-ecosystem` | ✅ | crate selection, `Cargo.toml`/deps, features, workspaces, edition/MSRV, project layout, publishing (semver/docs), build.rs, no_std, cross-compilation | build profiles → `rust-performance`; naming → `rust-idioms` |
| `rust-architecture` | ✅ | hexagonal / ports & adapters: domain core, ports as traits, adapters, dependency inversion, domain modeling, module layout, CQRS & event sourcing | dispatch → `rust-traits`; domain errors → `rust-errors`; port mocks → `rust-testing` |
| `rust-architecture-review` | ✅ | architecture-audit rubric: whole-project dependency graph, severity-tiered checklist (cycles, layer leaks, god modules) and over-engineering, Healthy/Concerns/At-risk rating; read by `rust-architecture-reviewer` | the patterns themselves → `rust-review/architecture.md` |
| `rust-security` | ✅ | dependency vulns (cargo-audit/RUSTSEC), supply chain & licenses (cargo-deny), unsafe surface (cargo-geiger), code patterns/taint/custom rules (semgrep) | code-smell review → `rust-review`; unsafe soundness → `rust-review/unsafe.md` |
| `rust-plugins` | ✅ | extensibility: trait-objects vs scripting vs RPC vs WASM vs cdylib, chosen by trust boundary; FFI/abi_stable + wasmtime/extism | FFI mechanics → `rust-unsafe`; dynamic ports ≈ `rust-architecture` |
| `rust-macros` | ✅ | metaprogramming: macro_rules! and procedural macros (derive/attribute/function-like) with syn/quote, cargo-expand, trybuild | "same logic over types" → `rust-traits` first |
| `rust-navigation` | ✅ | LSP navigation via rust-analyzer: go-to-definition, find-references (impact before rename), hover, document/workspace symbols, trait implementors, call hierarchy; text-tool fallbacks when no LSP | onboarding *method* → `codebase-onboarding`; acting on references → `refactoring` |

## Domain skills

| Skill | Status | Scope | Builds on |
|---|---|---|---|
| `rust-web` | ✅ | axum/tokio/tower/sqlx: routing, extractors, state, `IntoResponse` errors, db pool, middleware, graceful shutdown (wiring-only; SIGTERM signal pattern → `rust-cloud-native`), auth (JWT/argon2), OpenAPI (`utoipa`) | `rust-architecture` (inbound adapter), `rust-errors`, `rust-concurrency`, `rust-security` |
| `rust-cli` | ✅ | clap (args/subcommands/config + figment), output & exit-code conventions, and full-screen TUIs with ratatui (`tui.md`) | `rust-errors` (CLI errors), `rust-concurrency` (TUI background work) |
| `rust-fintech` | ✅ | exact decimal (rust_decimal), `Money` type + currency, rounding/allocation, idempotency, double-entry ledgers | `rust-traits` (newtype), `rust-errors`, `rust-testing` (invariants) |
| `rust-cloud-native` | ✅ | gRPC (tonic), observability (tracing + OpenTelemetry), health/readiness, 12-factor config, graceful shutdown, lean containers | `rust-web`, `rust-concurrency`, `rust-errors`, `rust-security` |
| `rust-embedded` | ✅ | bare-metal/MCU no_std: heapless, peripheral-ownership singletons, embedded-hal drivers, ISR-safe sharing (critical-section Mutex), RTIC vs Embassy (`concurrency.md`), defmt/probe-rs | `rust-ecosystem` (no_std/targets), `rust-ownership` (interior mutability), `rust-concurrency` (async model), `rust-errors` |
| `rust-ml` | ✅ | ML/numerics: framework matrix (candle/burn/tch/ort/dfdx/linfa) (`frameworks.md`), tensors & dtypes (f32/f16/bf16), determinism, zero-copy weights (safetensors), model serving (load-once `Arc`, `spawn_blocking`, batching, GPU) (`serving.md`) | `rust-ownership` (tensor copies), `rust-concurrency` (rayon/spawn_blocking), `rust-web` + `rust-cloud-native` (serving), `rust-performance`, `rust-security` (pickle RCE) |

Other domains (IoT, gamedev, …) and live-data tooling (docs lookup, crate research) remain
open backlog.

## Nix skill set

Status: ✅ done

| Skill | Status | Scope | Does NOT cover (owner) |
|---|---|---|---|
| `nix-flakes` | ✅ | flake.nix inputs/outputs schema, pinning with flake.lock, standard outputs (devShells, packages, nixosConfigurations, homeConfigurations), flake-parts / flake-utils structuring | derivation details → `nix-packaging`; dev shell contents → `nix-dev-env`; system configs → `nixos` |
| `nix-packaging` | ✅ | stdenv.mkDerivation + phase model, fixed-output hashes for src fetchers, language-builder hashes (cargoHash, vendorHash, npmDepsHash), lib.fakeHash → real-hash workflow, meta attributes | flake wiring → `nix-flakes`; dev shells → `nix-dev-env` |
| `nix-dev-env` | ✅ | pkgs.mkShell, devShells.default, direnv + use flake, writeShellApplication for lint-checked scripts, Nix formatters (alejandra, nixpkgs-fmt), linters (statix, deadnix), pre-commit-hooks.nix wiring | flake plumbing → `nix-flakes`; packaging derivations → `nix-packaging` |
| `nixos` | ✅ | NixOS/nix-darwin module shape, typed options (lib.mkOption), composing modules, nixosConfigurations, secrets (agenix/sops-nix), cross-platform (nix-darwin + Home Manager), systemd units | flake output wiring → `nix-flakes`; dev environments → `nix-dev-env` |
| `nix-review` | ✅ | Nix code-review rubric: flake quality gate (nix flake check, formatter --check, statix, deadnix, nix build/eval), severity-tiered checklist (purity, reproducibility, injection, packaging, dev-env, modules, maintainability, deps), Approve/Warning/Block verdict, "what proves what" table | *how* to fix → topic skills (`nix-flakes`, `nix-packaging`, `nixos`); running the review agent → `nix-review` workflow |

## Agents

Tool-runner agents (run tools → interpret → report a verdict, in their own context). Each pairs
with a skill for the rubric and degrades gracefully when a tool is absent.

| Agent | Runs | Rubric skill |
|---|---|---|
| `rust-reviewer` | a Rust review by hand (the `review` workflow runs its Rust lenses on `review-task`) = ad-hoc whole-diff review that runs the gate itself (a CI check only informs) and returns a verdict, at most Warning when the gate could not be established | `rust-review` |
| `nix-reviewer` | a Nix review by hand (the `review` workflow runs its Nix lenses on `review-task`) = ad-hoc whole-diff Nix review (nix flake check / statix / deadnix gate + verdict) | `nix-review` |
| `rust-architecture-reviewer` | whole crate/module dependency graph audit | `rust-architecture-review` |
| `rust-security-scanner` | cargo-audit/deny/geiger + semgrep | `rust-security` |
| `rust-miri` | `cargo +nightly miri test` (UB) | `rust-review/unsafe.md` |
| `engine-service` | the engines' service steps (the `review` driver's `craft review` calls and the binary fetch, checkpoints and the run record); defined with `omitClaudeMd: true`, so that it is not handed the project's instructions; not for review judgement | — |
| `review-task` | one task of the `review` driver that names no agent (a general or SQL lens, a scout, the dedup, a verifier, an adjudicator, the critic), read-only with Read, Grep, Glob and Bash; defined with `omitClaudeMd: true` and no Skill or MCP tool, so it is handed neither the project's instructions nor the skill listing; planned by `cli/crates/craft-step/src/claude/plan.rs`, run by `integrations/shared/cli-review-task.mjs`; the memory's recall and the code-graph tasks keep the default type | — |

clippy/test/coverage stay as commands inside `rust-reviewer` / the testing tooling — not separate
agents (would duplicate).

## Workflows

Multi-agent orchestration scripts that compose the agents above (referencing them by `agentType` —
internal to the plugin, no external dependency). They are authored under `integrations/claude-code/src/`; `integrations/claude-code/workflows/` holds the
copies the harness loads, each with its `.js.map`, generated from `integrations/claude-code/src/` without their line comments (`npm run build:engines`) and
committed, never edited by hand. The review's knowledge — lens briefs and prompt templates (`content/prompts/`, `{{name}}`
placeholders filled by the CLI's `cli/crates/craft-review/src/content.rs`), the schemas its agents answer in (`content/schemas/<name>.schema.json`) and the Rust, Nix, SQL, runbook and
general profiles' rosters (`content/profiles/rust.json`, `nix.json`, `sql.json`, `runbook.json`, `general.json`: the
runbook profile's one `runbook` lens (`content/prompts/lens-runbook.md`) over a changed Markdown file whose shell
blocks or numbered steps run commands against external systems; the SQL
profile's `sql-migrations` and `sql-queries`, the latter also held by the Rust and general profiles behind
the embedded-SQL signal; the general lenses, complexity among them behind a code-metrics index and
`design` behind the structure signal or `optional=design`, which
the Rust and Nix profiles `extends`, each lens of their own refining the general one of its id
(`refine`: the general brief kept, theirs added for their own files only, the general lens's settings
kept unless they name their own), replacing it whole only when it says `replace`, or added,
`exclude` leaving out those that do not fit, `securityFloor` naming what the security floor adds —
resolved once at load by
`cli/crates/craft-review/src/profile/inherit.rs`, its lens lists by `inherit/lenses.rs` (one lens over its base's by
`inherit/lenses/onto.rs`), each profile's own lenses checked first by `inherit/own.rs`, a refined lens's
brief told by `profile/refine.rs` through `content/prompts/lens-refinement.md`) — is data under `content/`, beside the parity files shared with the CLI's tests (`content/parity/`), compiled into the binary; an engine may inline a `content/` file through a shared module (none does now), so each content file's base name stays unique;
`triage-findings`' prompts and answer schemas (`content/prompts/triage-*.md`, `content/schemas/triage-*.schema.json`)
are the binary's, as the review's are. Review prompts (`content/prompts/{lens,lens-confined,lens-negative-space,verify,verify-batch,adjudicate}.md`)
order shared cacheable context first (Tier 0 static instructions + compiled-in `review-rules`, Tier 1 profile rubric sliced deterministically from `skills/` via `<!-- lens-rubric:start -->`/`<!-- lens-rubric:end -->` markers in `cli/crates/craft-review/src/rubric_inline.rs` — including `rust-review/api-design.md` and adjudicator `review-rules` — and checked by `cargo xtask check-skills`, Tier 2 wave-shared change context) before the per-task Tier 3 tail; verifiers inline only `fp-rules.md` (never `SKILL.md`), `craft-audit` keeps `installed_only` disk reads, OpenCode shares one fresh nonce per parallel wave in `cli/bin/craft/src/run/{prepare,host}.rs` with framing and schema ahead of the task block, `cli/crates/craft-agent/src/pi.rs` sends prompts above 32 KiB on piped stdin (with concurrent stdin feed and stdout/stderr drain in `subprocess::output`) to avoid `E2BIG`, and `cli/crates/craft-agent/src/agy.rs` omits `--add-dir <skills>` via explicit `AgentRequest.needs_skills` when all rubrics are inlined and no external skill or consumer agent body remains.

| Workflow | Composes | Output |
|---|---|---|
| `review` | the review of a diff in any language, the driver of the Rust CLI's step protocol: the binary decides every step (each changed file to its profile — Rust, Nix, SQL or the general lenses —, the gate, the scouts, the lens rounds until dry or the run's agent budget, verification, memory, re-review rounds chained under `~/.craft/runs/cli`); the protocol was observed end to end in a live session (craft 0.41.0, a Rust diff, finished with Approve), the full-lens review that followed it not yet; by design `engine-service` runs `craft review start`/`submit`, the tasks each step hands out run in parallel, each reading its prompt file and writing its answer file in the run directory, and the engine holds no review logic of its own; the binary files the run's telemetry itself (`--record`: a checkpoint as each phase ends, the record when the run finishes, written by `crates/craft-store`, held to frozen parity data; not yet observed live), and the engine requests `craft review unfinished` for an INCOMPLETE record of a run the binary never finished | a `## Verdict` block with the verdict line the binary printed, and the path of the report it wrote |
| `audit` | the audit of a whole project in any language, the driver of the Rust CLI's audit on the step protocol: the binary decides every step (the scout of the git-tracked files, each to its profile — Rust, Nix, SQL or the general lenses —, batches of whole files under `batchBytes`, the Rust and Nix mechanical gate once over the whole scope unless `gate=false` — red: Block, no lens —, the lens agents a pass buys under `lensAgents`, one agent per dimension over the whole scope unless `dimensions=false`, the verifiers of Medium and above) and files one record per pass itself; `engine-service` runs `craft audit start`/`submit`, the tasks each step hands out run in parallel; `run=` goes on with a stopped run or reads what a pass left unread or unjudged; not yet observed live | an `## Audit` block with the verdict, the path of `report.md` and the counts of unread files, unjudged findings and unverified Low and Info, with `unread.txt` and `unverified.md` beside it; nothing posted |
| `triage-findings` | the driver of the Rust CLI's triage on the step protocol: the binary decides every step (gather → sift by project memory → validate, per finding → plan) and files the run's record itself; `engine-service` runs `craft triage start`/`submit`, the tasks each step hands out run in parallel, each reading its prompt file and writing its answer file in the run directory; not yet observed live | a `## Triage` block naming the plan file (`plan.json`: the ordered fix plan, the triage ledger, the issues to file) and the plan's summary; no edits |

### How each one runs

The `review` workflow's optional arguments: post the findings on the PR (`comment`), resume a run stopped by the
usage limit (`run=`), narrow to a directory (`path=`).

`integrations/claude-code/workflows/review.js` (authored as `integrations/claude-code/src/review.js`, the hottest surface) is the diff review for any language. It drives the `craft` binary (the Rust
CLI in `cli/`, fetched from this version's GitHub release unless `craftBin` names a local build), which
decides every step: each changed file goes to its profile — Rust, Nix, SQL, a Markdown runbook (a file whose
changed lines touch a shell block's or numbered step's command against an external system, walked step by step
as a procedure by the `runbook` lens; not yet observed live), or the general lenses for
source in any other language (correctness, security, money, concurrency, errors, performance, intent,
tests, maintainability, compat, invariants, negative-space, design and, behind a code-metrics index,
complexity — `design` judges the decisions a change makes (a new abstraction, source of truth,
boundary, format, dependency direction or engine) and runs by itself when the diff adds a module,
crate, public type or format, or on `optional=design` (not yet observed live); the Rust and Nix profiles extend them with their own lenses, Nix leaving out those that
do not fit) — the mechanical gate runs, a scout per profile picks lenses, the lenses
loop until dry or until the next round would pass the run's agent budget, the findings are deduplicated and verified, and the binary writes one report with a
verdict; the workflow hands the binary the arguments it was launched with whole (`--engine-args`, which the binary
judges and refuses in `cli/crates/craft-step/src/claude/args.rs` and `args/`, and applies in `cli/bin/craft/src/engine_args.rs`;
`integrations/shared/cli-step-args.mjs` for every kind's driver, which hands them whole on a start's or resume's stdin, `--engine-args -`, and reads back the refusals the binary prints), only runs the agents each step hands out, each by the launch plan the binary gives it — the agent
and model by Claude Code's names, the deadline and the fallback (`cli/crates/craft-step/src/claude/`) — and says what it saw
of each run; the binary derives the degraded notes, the tasks abandoned at their deadline and the agents that could not
launch. A task that ran weaker than asked — on the default agent type in a shipped agent's place, or naming one the plugin
does not ship — is kept in the run the moment it arises, through `craft <kind> note --observed`
(`integrations/shared/cli-step-noted.mjs`, the same for the triage and the audit), so a Workflow cut before the round's
submit still reads as weaker once resumed. A later run of the same branch builds
on the earlier one (reviewing the fix commits, re-judging the findings it left open that those commits could have touched) unless `fresh`.
`craft init` (the `craft:review-init` skill) writes your own profile of the repository, whose
integration points the review fetches and reads at their deployed version, and whose CI map — which
check of the project's CI runs clippy, the tests, fmt or the build, on which command line — the
gate reads for the head when it cannot build the branch itself: a red check blocks, a green one is
reported and never passes the gate.

`integrations/claude-code/workflows/audit.js` drives the craft binary's audit of a whole project (`integrations/shared/cli-audit-*.mjs`
over the driver it shares with the triage, `integrations/shared/cli-step-driver.mjs`): the checkout as it stands, not a diff,
or only the tracked files under `path=`; every file to the profile the review would give it, batches of whole files,
the review's mechanical gate of the Rust and Nix profiles run once over all of them (every line judged as changed; a red
track blocks before any lens, an unknown one holds a clean verdict at Warning; `gate=false` runs none), the lenses that
judge code as it stands over each, and beside them one agent per dimension over the whole scope (architecture, dead
code, duplication and test health, given the code graph's part where `codebase-memory-mcp` answers, and with Rust the
Rust dimensions — security, Miri, semver, build matrix, deps, unused crates, crate decomposition,
coverage/rustdoc/doctests and inter-crate contracts; one not run
holds a clean verdict at Warning until `run=` runs it; `dimensions=false` runs none), the findings at Medium and above
verified, an unused-crate candidate at any severity. No sampling: a batch
the budget did not buy or whose agent died is counted unread (`unread.txt`), the verdict is INCOMPLETE, and `run=`
reads just those. It posts nothing; its findings go to `addressing-findings` by `report.md`. The `audit` skill says
when to launch it and how to read it.
The `rust-tests-cov` (coverage, rustdoc, doctests) and `rust-contracts` (workspace caller/callee boundaries) dimensions are
catalogued in `cli/crates/craft-audit/src/dimensions/catalog.rs`; their briefs live in
`content/prompts/audit-dimension-rust-{tests-cov,contracts}.md`; their prompt and protocol
regressions are `cli/crates/craft-audit/src/{prompts/tests/dimension,step/tests/dimensions}/rust_completeness.rs`.

`integrations/claude-code/workflows/triage-findings.js` drives the craft binary's triage (`integrations/shared/cli-triage-*.mjs`) and returns the answer the binary words on the step it ended with (`cli/crates/craft-triage/src/step/answer.rs`): the
binary gathers findings (craft agents + GitHub PR comments), sifts out what
the project's memory already settled, validates the rest, dedups and conflict-checks them, and
writes one ordered fix plan + a triage ledger to `plan.json`, which the engine names (and the issues to file for findings the PR did not
introduce) — no edits. A finding counts as not introduced by the PR only when it was shown at the
commit the PR forks from: pass that as `prBase` (`git merge-base origin/<trunk> <reviewed head>`)
only when the reviewed head is a branch diverging from trunk, together with `base` = the reviewed
head's SHA, and leave it out on trunk or with no branch (it counts only beside a `base` it differs
from: with no `base`, equal to it, or `HEAD`, it is absent); without it such findings come back as
`needs-decision`. `base` is the ref the findings were generated against — the reviewed head — which
validation pins to.

The workflows and the standalone agents emit a structured run record after each run; see
`docs/observability.md`.

From a session in the repository to audit, run the workflow with the absolute path to the
installed plugin root (replace `<plugin-root>` with that path):

```
Workflow({ scriptPath: "<plugin-root>/workflows/audit.js", args: { craftRoot: "<plugin-root>" } })
```

`args.path` is optional — without it the whole project is audited.

## Hooks

What craft says into a session on its own, and when. The Claude Code hooks file (`integrations/claude-code/hooks/hooks.json`) is also the one the Codex plugin names.

| Hook | What it does |
|---|---|
| `SessionStart` (Claude Code) | When the repo declares its own agents (`.claude/agents/*.md`) or work rules (an `AGENTS.md` / `CLAUDE.md` that names the process: pull request, PR, code review, reviewer, review loop, before merging), adds three lines of context: the repo's roles and rules win on every step they cover, whatever request of the session is about a review, review findings, PR comments or an audit loads the entry skill `craft:craft` before its first tool call and follows it (the cycle a declared role runs with craft's tools is in that skill), and the off switch. Silent otherwise; off with `CRAFT_ROLE_HOOK=0` or a `craft-role-hook: off` line in `AGENTS.md` / `CLAUDE.md`. In any repo, at most once a day, one more line offers a retro (`craft:retro`) when the run store's index holds this repo's review runs of the hook's own craft version since its last `retro` record (`craft runs retro-done`), a rust-audit's per-crate slices aside and each part of a stopped and resumed run counted alone (the index line names no run directory), and they call for one: a finished review of a release-please release PR since the last retro, filed by any craft version (its index line marked `release`), 20 runs, the last 3 without a clean verdict, or 14 days with 5 runs or more; craft's own task subprocesses carry the switch off (`cli/bin/craft/src/hook/role/retro.rs`; the day it last offered, per repo, in `~/.craft/retro-offered.json`); off with `CRAFT_RETRO_HOOK=0`; a run that said only this is logged with `reason: retro-offer`. These hooks, the three below and the OpenCode one are the `craft` binary of the plugin's version (`craft hook …`), run from `~/.craft/bin/<version>/`; a hook never waits for it: where it is not there yet and the repo declares roles or rules (the switch on), the start hook downloads it in the background and says so in one line, the others say so on stderr, and they speak from the next session on; elsewhere they say nothing. Each run appends one line to `~/.craft/hooks.jsonl` (spoke or why silent; rotated past 256 KiB), which `craft runs hooks` reports beside the review runs made after it first spoke in their repo |
| `UserPromptSubmit`, `SubagentStart` (Claude Code) | In the same repos and with the same off switch: on a message that asks for review work — English words such as review, findings, PR comments, pull request, merge request, a PR or MR link, or a comment or fix word beside a PR word ("check the PR for new comments") — adds two lines once per session, one text for every kind of request (again after a compact or clear): if this or any later request of the session is about a review, review findings, PR comments or an audit, load the entry skill `craft:craft` with the Skill tool before the first tool call and follow it; and the off switch. A message written mostly in another script than Latin (Russian, Greek, Chinese…) is covered by the same lines; it gets them when they are not yet in the session's context, and each later such message beside a sign of PR or review work gets the first of them again as a reminder. It answers only a human's word: a subagent's report or a task notification the harness hands back as a prompt gets nothing, except one conditional line (if the report completes the fixes, the re-review comes before any reply: follow `craft:craft`) on the first subagent report in a session that heard the lines, for any kind of request, again only after a compact or clear; a bare English "continue" ("keep going", "finish it") takes the kind of the session's latest prompt (none if that one asked for something else), or, as a session's first prompt, of the repo's latest prompt from another session within 12 hours; prompts it leaves unclassed are logged as `no-kind` for that. The routes, triage, memory, delegation and re-review rules are the skills' (`craft`, `addressing-findings`, `memory`), not the hook's. In that session, a subagent started with the Agent tool gets lines of its own: if its brief is to fix, triage or reply to review findings, the fix-only line (load `craft:addressing-findings`, fix its file group with the verdicts as given, report a planned fix it finds wrong, never re-triage nor write memory; a brief to triage or draft replies reports back to the main session and stops); if its brief is only to review, the review-only line (report findings only, change no code, record nothing, each finding with its severity and file:line); and the off switch — the repo's own reviewer agent (its `.claude/agents` file says review, in its name or its description's first clause, and neither says fix, apply or address) only the review-only line and the off switch, any other agent both (`SubagentStart` carries no brief) (craft's own agents get none: a `craft:` agent, one of craft's shipped agents by its bare name, or the Workflow tool's, none of them logged). Each firing goes to `~/.craft/hooks.jsonl` with its event, counted per event by `craft runs hooks` (the re-review line and the reminder line as rows of their own) (the review-run join stays on SessionStart) |
| `PreToolUse` on the Agent tool (Claude Code) | In the same repos and with the same off switch: when the session dispatches the repo's own reviewer agent (as the line above tells it), says that it and the repo's rules stand and that the same diff range also goes through craft's review in the main session — load `craft:craft` now (in parallel when the reviewer runs in the background) and follow it; how that review runs beside the reviewer is the entry skill's. |
| `PreToolUse` on the Bash tool (Claude Code, Codex; OpenCode 2.x through its plugin) | In the same repos and with the same off switch: refuses a command that publishes to a pull request — `gh pr comment`, `gh pr review`, or `gh api` posting a review, a review comment, a reply in a review thread or a conversation comment (not `craft review post`) — while the PR's head (the one the command names, else the branch's) carries fix commits — no merges, and none of `origin/<base>` where the checkout has it — after the newest commit a review or review comment was made on (the PR author's own reviews and review comments aside) and the run store holds no finished `craft:review` run of that head (any depth or scope, light and delta included; not nested, dirty, partial, INCOMPLETE or PARTIAL COVERAGE, its lenses run). It reads `gh` only in command position — after assignments, the reserved words that open a compound command (`do`, `then`, `if`, `{`, `!` …) and a wrapper with its options (`env`, `sudo`, `timeout`, `nice`, `xargs` …), not in a shell comment, a here-document's body or as another command's argument — and a redirection as no PR. The refusal names the light re-review of the fix commits (`base` the reviewed commit, delta, light, no `fresh`) on a clean tree and the waiver: the human's word, the command repeated with `CRAFT_REREVIEW_WAIVED=1` at the start of the simple command that runs `gh`, in front of `gh` or of its wrapper (or exported earlier in the same command), as the refusal says. It passes when no fix came after the review, when nobody but the author reviewed, and when it could not check (no binary, `gh` missing or failing, the whole check past its 25 s, a commit not in the checkout, an unreadable store or run record) — then with one line for the human (an absent or failing binary once per session; on OpenCode 2.x logged and shown as a toast). Each decision is a line of `~/.craft/hooks.jsonl` (`reason: pr-reply`, the decision in `kind`). It runs the cached `craft` binary of its own version (`craft hook pr-reply`) and never downloads it; OpenCode 1.x is not covered. |
| `PostToolUse` on the Bash tool (Claude Code) | In any repository, with no role test and no switch: when a command said `pr create` or `pr new` and printed a pull request's URL, asks `gh pr view` for the PR's head and base and warns when the run store holds no finished full `craft:review` of that head and the PR's whole change, and says when it could not check. It runs the cached `craft` binary of its own version and never downloads it. |
| `chat.message`, `event` (OpenCode plugin) | The same request classes, repo test and off switch over OpenCode's plugin hooks: on a message asking for review work, adds its lines (on 1.x a synthetic text part of the message; on 2.x the `prompt` hook notes them and the `context` hook adds them, each line once, to the system text of the session's model requests, never to its message) — if the request is about a review, review findings, PR comments or an audit, load the entry skill `craft` with the skill tool before the first tool call and follow it, and the off switch — once per session, one text for every kind of request and for the session's later requests (again after a compaction; a later message in a non-Latin script beside a sign of PR or review work gets the first line again as a reminder); a repo's own `.opencode/agents` count as declared roles, craft's installed links there do not; a subagent session hears its own lines on its first message when its brief asks for review work or its parent heard the prompt lines — the review-only line when the brief carries the pasted "Review only:" line, the fix-only line naming `addressing-findings` when it carries the pasted "Fix only:" line, both otherwise, then the off switch; the sessions the plugin's workflows open and craft's own agents hear nothing (unlogged). Logged to `~/.craft/hooks.jsonl` as `chat.message` and `session.compacted`. OpenCode has no session-start hook here |

## Documentation

- `docs/LESSONS.md` — operational lessons not derivable from the code: stable-numbered evidence entries folded into principles. Add one when something was learned at a cost.
- `docs/cli.md` — the `craft` binary's commands for a human, linked from `README.md`: running it by hand, concurrency and provider limits, the repository profile, triage and audit runs, live runs (`craft tui`, `craft runs tree`) and task cost (`craft runs tasks`).
- `docs/observability.md` — run-record store (`~/.craft/runs/`) emitted by the `review` / `audit` / `triage-findings` workflows (the review's through the craft binary), and the `runtime` field of the native `triage run` and `audit run` records; the records an earlier `rust-audit` filed are still read.
- `README.md` — the human-facing entry point: what craft's review does, installing it on each host, running the first review, what works on which host, the warning that the gate builds and runs the reviewed branch's code, a "More" section of links only (`docs/cli.md`, `MAP.md`, `AGENTS.md`), and the License, nothing more (AGENTS.md, "What to update when").
- `evals/` — the skill-triggering corpus (`evals.json`) and its README.

## Cross-cutting skills (language-agnostic)

| Skill | Status | Scope | Does NOT cover (owner) |
|---|---|---|---|
| `specs` | ✅ | specification by example / BDD / ATDD: requirements → Given/When/Then scenarios, choosing examples, outside-in | *running* scenarios / frameworks → per-language testing skill (`rust-testing` → cucumber) |
| `debugging` | ✅ | **Rust** debugging toolbox: minimal repro, `git bisect`/`cargo bisect-rustc`, `dbg!`/`tracing`/`RUST_BACKTRACE`, Miri/loom heisenbugs, `rust-gdb`/`rr` | Rust specifics → `rust-errors`/`rust-concurrency`/`rust-unsafe` |
| `refactoring` | ✅ | structure-not-behavior in tiny steps under green tests; characterization tests; named transformations | the safety net's tests, the smell catalog → the language's own conventions |
| `codebase-onboarding` | ✅ | understand an unfamiliar repo first: map structure, find entry points/seams, trace one flow, confirm by building | changing it → `refactoring`/`rust-architecture`; bugs → `debugging` |
| `distributed-races` | ✅ | controller / reconcile-loop correctness as questions → answer needed → where to read it (`catalogue.md`, R1–R20): self-triggering writes, wake source per requeue outcome, foreign stale cache, permissions, protection lifetime, migration window, plus create/patch divergence, partial-failure strands, cleanup, status churn, feature gates, 409/404 races, swallowed errors, strict decode on shared streams, webhook failurePolicy, retry bounds lost on error paths, holds only an unwatched object clears, writes without a resourceVersion or UID fence, unchecked claims about external systems; the `reconciler` lens reads its catalogue | R7–R12 as `REC-001`…`REC-006` in `rust-review`; write-pair durability and retry idempotency → the `failure-windows` lens |
| `compatibility` | ✅ | backward compatibility as questions → answer needed → where to read it (`catalogue.md`, C1–C13): old data under the new shape, rolling deploy both directions, read-only alias, migration vs running code, CLI contract, config/env/chart surface, changed defaults, schema fields narrowed, API version lifecycle, IDL breaks, rollout order across components, renamed exported identifiers, regression vs standing state against the last released tag; the `compat` lens reads its catalogue | crate semver (`cargo semver-checks`) → `rust-review/ecosystem.md`; pre-existing objects a controller handles → `distributed-races` R6 |
| `sql-review` | 🧪 new, not yet observed in a live review | SQL code-review rubric (PostgreSQL): the lock each ALTER form takes, what rewrites a table since PG 11, the migrations checklist (locks, rewrites, NOT NULL, CREATE INDEX CONCURRENTLY, backfills, rollout order against the code, reversibility, migration-number conflicts) and the queries checklist (schema match, NULL and joins, transactions and isolation, indexes, N+1, injection), rule catalog `rules.md` (MIG-*, QRY-*) | the review itself → `review` workflow (its SQL profile; `sql-queries` also over Rust and other source whose changed lines hold a query string); Rust around the query → `rust-review` |
| `review-rules` | ✅ | language-independent review rules every lens and verifier reads beside its language rubric: severity capped by the named harm (`severity.md`), finding classes CONV/LIFE/RECOV/EXT/WIRE/RACE/FAIL/TEST/DOCS/MAINT (`classes.md`), search sweeps — sibling sweep, early-exit diff, attribution check, context before judgment, consequence of a false claim (`sweeps.md`), shared exclusions FP-002/KEEP-* (`fp-rules.md`), a Markdown runbook walked as a procedure (`runbooks.md`) | language-specific rules → `rust-review`/`nix-review`/`sql-review`; race and compatibility catalogues → `distributed-races`/`compatibility` |
| `memory` | ✅ | the project's decisions, project rules, lessons and open questions across sessions: one record shape, five verbs, deterministic backend order (explicit setting → memory MCP server by capability → harness project memory → `.craft/memory/` files on existing dir or consent → none), recall by scope + keywords returning only active matches; `backends.md` per store | run records, review ledger, telemetry → `addressing-findings` / `docs/observability.md` |
| `review-init` | ✅ | `craft init`: the reviewer's own profile of a repository, outside it (`~/.craft/projects/<id>/review.toml`) — the integration points (external systems the code talks to) with their source URL and deployed tag or commit; propose (the memory's `external` records with the revision each one's version file names, and manifest discovery) → ask the reviewer → write | library dependencies (a review finds them itself); the project's shared facts → `memory` |
| `retro` | 🧪 new, not yet observed in a live session | a retro of the reviews in one repository: `craft runs retro` over the project's runs (a period, a branch) — runs by kind with minutes, agents and the usable cost, lens yield, what did not run — `runs recurring --unverified` and `init --propose`'s offers, read by the model into observations with their numbers; a profile proposal written through `review-init` on the reviewer's word, and a draft issue about craft itself, sent only on the person's word | the export of a feedback package |
| `craft` | ✅ | the entry skill: where each kind of review work goes on the host the session runs in — a review, review findings and PR comments, the triage, an audit, the reviewer profile, project memory, a retro — and what to do where the host has none; handing fixes and reviews to subagents, craft's review beside the repo's own reviewer, a declared role's cycle. Each host loads only its own body: the checkout's `skills/craft/SKILL.md` is a switch naming `claude-code.md` and `codex.md` beside it (Codex reads it as installed); the Claude Code branch lays `claude-code.md` there as `SKILL.md` (`cargo xtask materialize-claude-code`), OpenCode carries `integrations/opencode/skills/craft/` (linked by `install.sh`, laid by `cargo xtask materialize-opencode`), pi `integrations/pi/skills/craft/`; `cargo xtask check-skills` holds every body to the switch's frontmatter (`cli/xtask/src/skills/entry.rs`) and OpenCode's and pi's bodies to the skills, tools and commands their host ships, the host's own tools and commands allowed and the skills its package leaves out refused (`entry/routes.rs`, each host's in `entry/hosts.rs`) | the work itself → the skills and engines it names |
| `codex-review` | 🧪 new, not yet observed in a real Codex session | Codex only: the review from a Codex session — one command, `bin/craft review run --backend codex`, the `craft` binary's own driver with each task its own `codex exec`; the binary's flags (`--base`, `--depth`, `--run`, `--concurrency`, `--models`, …) | Claude Code (the `review` workflow); a review by hand (`rust-review`, `nix-review`) |
| `codex-triage` | 🧪 new, not yet observed in a real Codex session | Codex only: the triage of findings from a Codex session, the triage step of `addressing-findings` — one command, `bin/craft triage run --backend codex`, each task its own `codex exec`; its sources (`--report`, `--base`, `--pr-base`; a PR's review threads fetched with `gh` by the session into the report file, never `--pr`: Codex's agents have no network), the session's recall passed as `--no-recall --prior-decisions` with an MCP store, `plan.json` read, `--run` to resume | Claude Code (the `triage-findings` workflow); OpenCode (the `triage-findings` tool); a triage by hand when the command cannot run (`addressing-findings`) |
| `codex-audit` | 🧪 new, not yet observed in a real Codex session | Codex only: the audit of a whole project from a Codex session — one command, `bin/craft audit run --backend codex`, each task its own `codex exec`; its scope and budgets (`--path`, `--lens-agents`, `--batch-bytes`, `--no-gate`, `--no-dimensions`), the session's recall passed as `--no-recall --prior-decisions` with an MCP store, `report.md` read, `--run` to go on | Claude Code (the `audit` workflow); OpenCode (`/audit`); a diff → `codex-review` |
| `audit` | 🧪 new, not yet observed in a live session | the audit of a whole project in any language through the `audit` workflow: when to launch it over the checkout or `path=`, its budgets (`batchBytes`, `lensAgents`), reading `report.md`, `unread.txt`, `unverified.md` and the verdict, INCOMPLETE gone on with `run=`; findings handed to `addressing-findings`, nothing posted | a diff or a PR → `review` workflow |
| `addressing-findings` | ✅ | the fix loop for review findings: gather (craft agents + GitHub PR comments) → normalize → triage (accept/reject/defer/needs-decision/conflict) → order → fix → verify → re-review → close the GitHub loop; triage always goes through the `triage-findings` workflow | the review *rubric* → `rust-review`; *running* an audit of the whole project → `audit`; *how* to fix → topic skills |

> **Out of scope:** the generic engineering-process method (systematic debugging, verification,
> requesting/receiving review). craft names no external process skills and keeps only the
> Rust-specific surface — `debugging`'s `techniques.md` toolbox, plus the cargo "what proves what"
> table and craft-agent dispatch in `rust-review`. Bring your own process-discipline skills.

## Build order

1. ✅ `rust-testing`, `rust-review` — the pilot pair (write + judge).
2. ✅ `rust-errors` — foundational, high reuse.
3. ✅ `rust-ownership` — the #1 Rust pain point.
4. ✅ `rust-concurrency`.
5. ✅ `rust-traits`.
6. ✅ `rust-performance`.
7. ✅ `rust-idioms`.
8. ✅ `rust-unsafe`.
9. ✅ `rust-ecosystem` — **core set complete.**

Plus `rust-architecture` (hexagonal) and the cross-cutting `specs`. Beyond the core: domains
(`rust-web`, `rust-cli`, …) and live tooling are open backlog. (Docs conventions live in
`rust-idioms`; publish-doc specifics in `rust-ecosystem` — no separate `rust-docs`.)

## Refactors

- ✅ `rust-review/examples.md` removed; the Good/Bad catalog now lives in `rust-idioms`
  (anti-patterns). `rust-review` keeps the rubric and cites `rust-review/idioms.md`, its own copy, for the fix.
- ✅ Rust API Guidelines gap-fill. Audited the collection against
  [api-guidelines](https://rust-lang.github.io/api-guidelines/) and added the missing items to
  their owning skills: `rust-idioms` (Deref-as-inheritance, out-params, surprising operator
  overloads, `FromIterator`/`Extend`, generic `Read`/`Write` by value, `Hex`/`Octal`/`Binary`,
  Debug-never-empty, iterator-type names, word order), `rust-traits` (`bitflags`,
  no-bounds-on-type-defs, private fields), `rust-ownership` (`Drop` rules: never-panic,
  no-async-in-drop), `rust-concurrency` (explicit `shutdown().await`), `rust-ecosystem` (stable
  public deps, `CHANGELOG`, `#[doc(hidden)]`, feature naming). New `rust-review/api-design.md` is a
  condensed C-guideline checklist that points to each owner — run on public-API diffs.

## Planned cross-links (ideas)

- `rust-concurrency`: a poisoned lock / `PoisonError` is a **defect** (see the failures-vs-defects
  model in `rust-errors`), not a domain failure.
- `rust-review`: add a HIGH item — domain error enum polluted with infrastructure noise that no
  caller branches on (should be opaque/`Internal` or a panic), per `rust-errors`.

## Migration vs rust-skills

`craft` now covers the `rust-skills` surface (core set complete); `rust-skills` can be
uninstalled. Remaining gaps: m14 (a deliberate skip — pedagogical/Socratic, against craft's
action-first stance), `domain-*` beyond web/cli/fintech/cloud-native/embedded/ML (such as IoT), and the
live-data/news tooling (crate/docs/changelog fetchers). LSP navigation is now covered by
`rust-navigation`. Rough mapping:

| rust-skills | craft |
|---|---|
| m01 / m02 / m03 | `rust-ownership` |
| m04 / m05 | `rust-traits` |
| m06 / m13 | `rust-errors` |
| m07 | `rust-concurrency` |
| m10 | `rust-performance` |
| m11 | `rust-ecosystem` |
| m15 + coding-guidelines | `rust-idioms` |
| unsafe-checker | `rust-unsafe` |
| (no equivalent) | `rust-testing`, `rust-review` |
| m09 (domain modeling) | `rust-architecture` |
| m12 (lifecycle: RAII/guards/lazy-init) | `rust-ownership` ([lifecycle.md](skills/rust-ownership/lifecycle.md)); pools → `rust-web` |
| LSP navigation skills (code-navigator/call-graph/symbol/trait-explorer) | `rust-navigation` |
| domain-embedded | `rust-embedded` |
| domain-ml | `rust-ml` |
| m14, other domain-* (e.g. IoT), live-data/news agents | deferred |

## opencode adapter

`integrations/opencode/` is a thin, contained adapter layer that makes the collection usable from opencode
(skills shared verbatim by symlink; 4 translated agent files, `review-task`, the read-only agent of the review's tasks, and `memory-recall`, the read-only agent of a run's memory recall (the paragraph after this one); one TS plugin for OpenCode 1.x and 2.x —
its default export carries both entries, and a host layer (`host.ts`, with `host-v1.ts` and `host-v2.ts`)
(`host-v1-child.ts` owns 1.x child creation, prompting, cancellation and bounded stopping, with lifecycle and review-queue tests beside it)
gives the `review`, `triage-findings` and `audit` tools
(`bin/craft review|triage|audit run --backend opencode --events json` through `integrations/shared/craft-run.mjs` (with `craft-run-events.mjs`, `craft-run-delegation.mjs` and `craft-run-answer.mjs`), one runner for each kind, by `binary-run.ts`, the binary's resume line put in the tool's form by `integrations/shared/craft-run-resume.mjs`, which pi's tools share; `triage-findings.ts` and `audit.ts` declare their
arguments, which `integrations/shared/craft-run-flags.mjs` maps to the binary's flags by name, as for pi's tools; on tiered models derived from the calling session's model and the runtime's listed models (`caller-models.ts`, stripping `#high`/`#xhigh`/`#max` from auto-derived tiers while letting explicit `--models` and `CRAFT_OPENCODE_MODELS` win verbatim), on both lines with `--delegate` and the agents OpenCode lists (`--agents`), each task handed back to the plugin and run as a child
session of the calling session (`review-children.ts`, `child-run.ts`, the binary's `run/delegate.rs` and `run/delegate_read.rs`); the binary files their run records) and craft's work hook (`work-hook.ts`, the cached `craft hook opencode-message | opencode-compacted`) one surface on either runtime — on 1.x a synthetic part of the message, on 2.x never the message: the `prompt` hook notes what was said to the session and the `context` hook adds it as one trailing block to the system text of that session's model requests (`host-v2-work.ts`), kept per session by `work-said.ts` in memory and in a file under `~/.craft/said/` (`work-said-disk.ts`; written atomically, pruned once the hook log no longer holds the session's line, `work-said-prune.ts`; the way to it judged up to the home and a group-writable `~/.craft` from an older craft stripped of its write bits for others, `work-said-dir.ts`) until the session is deleted (`session.deleted`), so it survives a restart; the plugin starts `bin/craft --ensure --background` when the binary is absent and says a failed try once (`--ensure --failure`), that line going to the next request only; craft's own agents, `review-task`, `memory-recall` and the four Rust lenses, hear nothing — a parent's subagent or a session of their own, as a task the binary runs in `opencode run` is: the plugin knows every session's agent (`chat.message`'s on 1.x; on 2.x the session's own, read with `session.get` at the prompt, else `session.created`'s) and never asks for theirs — no binary run, no download line —, the binary answers such a message silent and unlogged all the same, and on 2.x the `context` hook adds nothing to their requests; `review-task` is kept light on both lines — on 2.x `light-agent.ts`, its
`context`, `compaction` and `generate` hooks cutting the repository's instructions and every tool but glob, grep, read and shell out of that agent's
model requests in place — the hooks remove every offer but the four and the texts, which a deny does not, and `turn-budget.ts` enforces per-task soft/hard turn budgets on `review-task` `context` requests; on 1.x `light-agent-v1.ts`, its `experimental.chat.system.transform` hook (registered by `host-v1.ts`) cutting the repository's instructions out of that agent's
system text (`light-agent-shared.ts` is what the two share), and the agent's file denies craft's own `review`, `triage-findings`, `audit` and `craft-run` by name; on 1.x `host-v1-progress.ts` shows the review's, the triage's and the audit's progress in a renewed, finite native TUI notification (the SDK's TUI notification API; its tests beside it);
On 2.x `pr-reply-hook.ts` registers `ctx.tool.hook("execute.before")` (declared in `opencode-v2.d.ts`), which runs `craft hook pr-reply --opencode` on a shell call that may publish to a pull request and throws its refusal (1.x not covered, its `tool.execute.before` unobserved).
The four Rust lens agents use the `review-task` tool restrictions; on 2.x their requests also pass through `light-agent.ts`. On 1.x direct lens sessions try the project skill and then the global install.
`install.sh` renders the checkout's `skills/**` allowance into those four files; `lens-permissions.ts` supplies the package editor's equivalent rule on 2.x.
on 2.x the review's progress also
reaches the TUI's prompt footer through the `craft.review` RPC — `progress-rpc.ts` emits it, `review-footer.mjs` draws it, loaded by the TUI
from `plugin/tui/`, the directory `install.sh` links as `plugins/craft-review-footer`, one line per run;
on 2.x a run outlives its tool call: `background.ts` returns the call once the run has begun — the binary past what it can refuse (its `prepare` phase or `run_identified` event) — and its record is stored, or awaits the end where returning would lose it (a caller that is a child, `opencode run --standalone` as `process-info.ts` tells it, `CRAFT_OPENCODE_WAIT`, a host too old),
`run-delivery.ts` words the end as a `<background-result kind="craft-…">` message, no tag of that name left whole in what it quotes, and puts it into the calling session with bounded retries, `run-records.ts` keeps each run's record in the plugin storage so a later setup reports a lost run (under a message id of its own) or an undelivered end once,
`run-control.ts` is the `craft-run` tool (state and stop), `process-wide.ts` holds the runs on `globalThis` over a reload of the plugin, and `quiet-child.ts` gives a nested child the mark that keeps it from waking its parent;
a symlink `install.sh` that also installs the plugin's locked dependencies; on 2.x the package `opencode plugin add git+https://github.com/gurinderu/craft#opencode-v<version>`
installs, from the `opencode-plugin` branch's `opencode-v<version>` tag, whose plugin (2.x reads no agents, commands or skills folder in a package) registers the agents, commands
(`/craft-review` — 2.x has a built-in `/review` —, `/audit`, `/triage-findings`) and skills itself through `plugin-content.ts` and `frontmatter.ts`).
When the repository pins an MCP store (`CRAFT_MEMORY`, else a `craft-memory:` line, read by `cli/crates/craft-review/src/memory/pin.rs`, which also names the pin in every recall prompt), the memory recall of a review, a triage or an audit runs on `agents/memory-recall.md`, not on `review-task` (any other backend's stays on `review-task`): read-only and offered only the tools whose names read — read, glob, skill and a memory store's search, look, list, get, read and recall tools, every other tool closed by its file's `tools` (last match wins on 2.x, observed on 2.4.3) and cut from its 2.x requests by `light-agent.ts`'s `offers` —, network-shaped (`web`, `fetch`, `http`, `url`, `send`, `post`, `email`, `slack` and the like) and host tools (`opencode_*`, `automation_*`) closed last; it reads nothing outside the repository but craft's skills — `external_directory` denied in its file, the package's `skills/**` opened after it on 2.x by `lens-permissions.ts`, its prompt and schema in its message rather than run files (`own` in `cli/bin/craft/src/run/opencode.rs`), and no skill file named there, wherever the binary found craft: the task carries the memory skill's recall (`RECALL_SKILL` in `cli/bin/craft/src/run/host.rs`); the repository's instructions cut by `light-agent.ts` on 2.x and `light-agent-v1.ts` on 1.x; the binary places it there (`cli/bin/craft/src/run/opencode.rs`), on `review-task` said degraded when the host does not list it; a repository that pins an MCP store on a host whose recall cannot reach it (pi, Codex, agy, an OpenCode without `memory-recall`) has a new run given neither `--prior-decisions` nor `--no-recall` refused before any task, and a resume whose recall is still pending and whose start gave no records refused there too, told to resume where the recall reaches the store (`cli/bin/craft/src/run/pinned.rs` and `pinned/resumed.rs`).
Single source of truth: the skills are not duplicated. The design spec
that shaped this layer has been removed.

## Rust CLI

`craft runs ls | show <id> | stats --by version|name|project | check | retro [<version>] | hooks | round-pairs | tasks [--run <dir>]… [--by-lens]`
(`cli/bin/craft/src/runs.rs`) reads the run store by streaming its files (`src/runs/visit.rs`, the one walk, a resumed run read once) — filters by project,
branch, name, version, time and verdict; a table, or NDJSON with `--json`; an unreadable line or record passed over and counted on
stderr; ties ordered by UTF-16 code units, no locale; `check` exits 1 when it finds anything. `retro` (over `craft-store`'s `retro/`)
takes the same filters and `--engine <key>|latest` and carries every section the retired JavaScript report printed: per workflow its
verdicts, refute basis, thinned panels, the full-plan token pool, real cost by token part and surface gate; the runs by kind — the
workflow, a review's depth and lens scope, with minutes and agents per run and the cost of the runs whose cost is usable, a run filed
in parts priced by its parts' shares summed once, a run whose record carries none priced once from its run directory's task ledger,
by the newest record the retro counts naming it and by none when a counted record naming the directory is priced by its own cost,
decided over the whole store before any filter — the tokens its host said, an unknown spend (a process that said none, an unmatched
`launched` line whose process never recorded its completion, a line that does not read, an ask of a settled task with no attempt
line) leaving it unpriced, and the host's own dollars where it said them for every ledgered process —, the others counted by why; engines and version collisions; what
did not run, the verifications saved, the harm cap, the files no profile covered and the agents not registered; memory, memory
contradictions per chain, sorting, the develop cycles older stores hold (the craft:develop skill is retired) and depth; lenses with
NOISE; and the runs that did not finish, listed by the same slice. `hooks` (`src/runs/hooks.rs`) reads `~/.craft/hooks.jsonl`, or
`--log`, per event against the runs the filters keep; `round-pairs` (`src/runs/pairs.rs` over `craft-store`'s `retro/pairs.rs`) pairs
consecutive review rounds of one branch for the re-review cost, and beside them the sibling runs on one head — two
rounds chained from the same prior round, their findings compared by ledger identity (`src/runs/pairs/siblings.rs` and
`siblings/`, `tests/runs_siblings.rs`); the three held to `content/parity/retro-cases.json` by
`tests/retro_parity.rs`. `tasks` (`src/runs/tasks.rs` and `tasks/`) reads each run's task ledger, one row per task or with `--by-lens`
the sums a lens's price is fitted from. The writes made after a run — `runs enrich-cost | sorting-choice | retro-done` — are
`src/runs/write.rs` over `craft-store` (below).

`craft runs recurring [--project <dir>] [--path <p>]… [--store <dir>] [--unverified]` reads up to 500 newest detail files and
emits one JSON object, regardless of `--json`, of findings confirmed on at least two branches of one repository; with `--unverified` it adds the unverified ones, grouped apart and
each held by `git diff` to its line at the project's `HEAD`. Selection and grouping are in
`cli/crates/craft-review/src/recurring.rs` and `recurring/`, reached by `cli/bin/craft/src/runs.rs` and tested through the
built binary in `cli/bin/craft/tests/recurring.rs` and `cli/bin/craft/tests/recurring/`. The addressing-findings skill resolves
that binary by the package's existing downloader and calls the native command; the skills call it directly
(`"$CRAFT_BIN" runs recurring …`), with no Node adapter, and its tests run in the Rust job. Equal groups use UTF-16 code-unit order,
independent of the host locale.

Manifest discovery and legacy external-record import live in
`cli/crates/craft-review/src/externals.rs` and `externals/`. `craft init`
(`cli/bin/craft/src/init.rs`, `init/memory.rs`, and `init/paths.rs` for its repeatable `--path`,
the manifests read in place of the walk) calls that library. Library coverage is in
`externals/tests/`; binary-boundary coverage is in `cli/bin/craft/tests/externals.rs`
and `externals/`. The embedded regex engine is pinned through `cli/Cargo.lock`.

`craft engine-map <engine> workflow.js:<line>:<column>` (`cli/bin/craft/src/engine_map.rs` over `cli/crates/craft-engine-map`:
the map's segments in `src/vlq.rs`, the harness's line numbering in `src/harness.rs`) reads a position the Workflow tool reports in
a built engine (its line counted with meta cut out; a bare `<line>:<column>` is the shipped file's own) back to its source
line in `integrations/claude-code/src/` or `integrations/shared/`, the plugin root named by `CRAFT_ROOT` as `integrations/shared/craft-cli.sh` sets
it; the skills that run engines tell the agent to run it on a failure. `integrations/shared/engine-locate.mjs` is the gate's own
reader of the same maps, for `built-sandbox-names.mjs`, held to the binary's by that crate's `src/tests.rs`.

`craft memory reindex --dir <memory dir>` (`cli/bin/craft/src/memory.rs`, its pure text work in
`memory/index.rs`, tests in `memory/tests.rs`) rebuilds `craft-memory.md`, craft's own index of
its records in the harness's project memory directory, and moves the per-record lines earlier
releases wrote out of the harness's `MEMORY.md`, leaving one pointer line; the memory skill's
`backends.md` calls it after each record write.

The detached run browser — `craft tui` and `craft runs tree [--watch]`, detached observers — is `cli/bin/craft/src/monitor.rs` and `monitor/`: command
arguments, snapshot/history joining, cached history summaries, tree projection and
plain watch. `cli/crates/craft-tui/src/dashboard.rs` and `dashboard/` own keyed
selection, folding/search, history page input, report viewing and ratatui rendering.
`cli/crates/craft-store/src/monitor.rs` and `monitor/` own the persisted execution
format, atomic publication and process-identity-aware reader; `cli/bin/craft/src/run/monitor.rs`
and `run/monitor/` feed it from the shared native driver before lossy event output.
`integrations/opencode/plugin/child-identity.ts` reads host identity evidence and
`child-spend.ts` a 2.x child's spend from its session's totals (`fixtures/child-2.4.3.json` and
`compacted-2.4.3.json`, real ones); `integrations/shared/craft-run-delegation.mjs` carries both in delegated replies, which
`cli/bin/craft/src/run/delegate_read.rs` and `delegate_spend.rs` read, the line held for both sides'
tests by `integrations/opencode/plugin/reply-line-cases.json`.
`integrations/opencode/plugin/child-failure.ts` words a failed child's error with the
provider's status and its body's codes, which the binary reads a refusal by.
`cli/bin/craft/tests/monitor_tree.rs` exercises the CLI reader; dashboard tests sit
beside its state model. Ordinary tables share comfy-table through
`cli/bin/craft/src/runs/render.rs`, with focused tests in `runs/render/tests.rs`.

In the agent crate, `src/pi.rs` filters proxy pages from stdout before reading events, from
the final assistant text before extracting an answer, and from a failure's own words and stderr
before they enter its error. `src/proxy.rs`
locates standalone pages (`reply`) and applies a single page-or-answer rule to decoded
assistant text (`reply_text`: text opening as a page or a status line is read as raw output;
otherwise a valid `craft-answer` block leaves the model's words unfiltered),
`src/proxy/scan.rs` walks the message to what precedes a page and the comments where one may
begin (`src/proxy/scan/prefix.rs` tracking standalone lines and leading comment chains in one
forward pass), `src/proxy/headers.rs` identifies their headers, `src/proxy/headers/lines.rs` telling
a header field from a diagnostic line, and `src/proxy/markup.rs` finds where the page ends,
`src/proxy/markup/scope.rs` following SVG and MathML content within it,
`src/proxy/markup/raw.rs` where raw text and a script's escaped states end and
`src/proxy/markup/tag.rs` where a tag ends, a quote opening only an attribute value.
`src/proxy/tests.rs` and its modules in `src/proxy/tests/` — `suffix.rs`, `boundary.rs`,
`foreign.rs`, `framing.rs`, `prefix.rs`, `script.rs`, `comment.rs` for every comment ending HTML knows and
`assistant.rs` for `reply_text`'s page-or-answer rule — check those boundaries;
`tests/host_cli_spawn/pi_documents.rs` and its `pi_bodies.rs` check replies, errors and spend
through a stand-in pi process, its `pi_excerpts.rs` an answer after an HTML excerpt and a
response opening as a page or status, `tests/host_cli_spawn/pi_lifecycle.rs` pi's own
lifecycle events alone or beside a page, and `tests/host_cli_spawn/pi_failures.rs` what a failed
run hands on. `cli/bin/craft/src/run/preflight/judge_pi_tests.rs` reads such runs as the probe and
a task do, and `cli/bin/craft/tests/run_pi_pages.rs` checks that no page reaches an event, the
state or a saved attempt.

`cli/` is a Cargo workspace for `craft review`, designed so the binary decides a review's work and
a host (the `review` engine above) runs its agents. The step protocol was observed end to end
in a live session (craft 0.41.0, a Rust diff, finished with Approve); the full-lens review it runs
now is not yet observed live. `bin/craft` (the command: `craft review start | submit | status | note | gate | comment`, the step
protocol the Claude Code engine drives — each pending task a launch plan, a submit's `--observed` taken first
(`src/observed.rs`), `note` (`src/noted.rs`, shared by the triage and the audit) keeping a round's observations and the
degraded notes they give in the run as the engine's driver meets them, for the next submit to take —, with `--paged` writing a step to the run directory and printing it a page at a time, `craft review page` the next (`src/paged.rs`, read by `integrations/shared/cli-review-paged.mjs`); `craft triage run --backend codex|pi|opencode|agy`, which drives triage to a plan through the shared host loop (`src/run/`, its triage adapter in `src/run/triage.rs` and `triage/`), calling the same in-process start and submit as the step commands (`src/triage.rs`, which exposes them); `craft audit run --backend codex|pi|opencode|agy`, which drives the audit of a whole project to its verdict the same way (its adapter in `src/run/audit.rs` and `audit/`, its step commands in `src/audit.rs`; what it shares with the triage's — a stop ends the loop, a lost step's recovery read for an answer that ends in files — in `src/run/stepped.rs`; the INCOMPLETE record of a stop the loop ended either on, filed once as `craft <kind> unfinished --run` files it, in `src/run/stop_filed.rs`, and of a stop the binary keeps on the host's limit, filed by the submit that kept it — either driver's, `submit_abandoning` in `src/triage.rs` and `src/audit.rs` — or by `craft <kind> recover` under its hold of the run's lock when that submit's response was lost, in `src/unfinished/stop.rs`, the line saying what that filing did worded by `craft_step::unfinished::stop_said` and, for the audit's Claude Code answer, `integrations/shared/cli-step-answer.mjs`; a lost step of every kind, a resume included, recovered by `craft <kind> recover`'s own code in this process (`Protocol::recover`), its ending read for the loop in `src/run/recovered.rs`; a step another process's lock kept from running (`Busy` in `src/run/lock.rs`) answered as held, never recovered; each kind's lifecycle the `Lifecycle` trait of `src/run/protocol.rs` (the review's is `Review` there: the step that ends the loop, the resume hint, the answer to how the loop ended and how a lost step's recovery is answered), the run's lock its saving steps hold, and the refusal of a plain submit on a run a recovery marked stopped, in `src/run/lock.rs`; the stop such a refusal files again, once, in case the recovery's own filing did not land — under the same hold of the run's lock and for the cause the recovery's mark names, a review's failed record sent again as a retry under its stop's identity — the segment's own, kept from its opening, and how far it went —, so one that landed is said filed already however late, through `craft-review`'s `src/filing/again.rs` —, in `src/run/refiled.rs`; the command a driven run is resumed by, which its answer, report and state name — kept by the save that commits the resume's step (`craft_step::stop::Told`), a review's told under the run's lock (`submitting_told` in `src/run/lock.rs`) —, and the plugin root a resume runs its tasks in, in `src/run/rerun.rs`; the plugin root an OpenCode run started by hand takes when none is named or found above the binary — OpenCode's own cached copy of craft's package of its version, fetched from craft's repository at that tag and kept by OpenCode, one of the two newest generations OpenCode has not rejected, every file of it the user's and writable by no other, a group's write bit only for the user's private group — never a root an agent's rule names, which the reviewed repository's `.opencode/` config can write —, in `src/run/package.rs` and `package_trust.rs`; and on 2.x an own agent's tasks moved to `review-task` when OpenCode lets that agent read none of the root's skills, judged from `opencode debug agents`' rules with a matcher held to the plugin's (`wildcard.ts`) by `content/parity/wildcard-cases.json`, in `src/run/reads.rs`); `craft review run --backend codex|pi|opencode|agy`, which drives the review protocol itself to the verdict, each task its own
`codex exec`, `pi -p`, `agy` or `opencode run` process — or, with `--delegate`, handed back to the OpenCode plugin that runs it as a child session (`src/run/delegate.rs`) —, its progress as lines or `--events json`; `craft review probe`, one agent end to end; `craft review delta-base`, where a delta from a reviewed commit starts as the lenses read it — the synthetic base of a delta read after a trunk merge, or where that commit and `HEAD` meet — and its seam files, one JSON object for a reviewer's brief (`src/delta_base.rs`, over `craft-review`'s `src/git/across.rs`); `filing_worker.rs` isolates a run-store write in a time-bounded child of the same binary; and `craft runs …`, the run store read (its paragraph at the head of this section)), `crates/craft-agent` (one agent run through a
backend — the `claude`, `codex`, `pi`, `agy` or `opencode` CLI (on direct OpenCode 2.x runs, `src/opencode/server.rs` and `server/read.rs` spawn a dedicated ephemeral `opencode serve --hostname 127.0.0.1 --port 0` with project configuration disabled and a per-run password, passing `--server <url>` to every OpenCode command and stopping its process group on shutdown or drop); the Anthropic API not implemented — and many under a concurrency cap, paced per model against a provider's request-rate refusals, `src/pace.rs`; the host drivers read those refusals in `bin/craft/src/run/rate.rs`, a refusal for the account's balance or quota and any other error a host reported in `run/provider.rs`, and keep the pace a run reached in `run/paced.rs`; each model a run's tasks name is asked for one word before its first task, a round's models at once, only a clear refusal (a login, a lasting 4xx, an opencode refusal type with no status, the host's own line refusing the model — never on a proxy's page, a body opening with `<`, which OpenCode's stream reader marks from the error's body and the plugin's `child-failure.ts` marks `page` on a child) stopping the run, a balance or limit stopping it as the limit does, a rate refusal going on, anything else a degraded note (persisted via `craft_step::noted::set_aside` in `run/drive.rs` before tasks are dispatched, and pre-dispatch `prepare()` degraded notes persisted the same way in `run/round.rs`, so a hard stop after an answer lands still retains both warnings on resume across review, audit and triage), `run/preflight.rs`, `run/preflight/ask.rs` and `run/preflight/judge.rs` with its rows in `judge_rows_tests.rs`, `--no-preflight` turning it off), `crates/craft-review` (the steps — a branch's chain of rounds in `src/chain.rs` and `src/rereview/`: a `fresh` delta from a round's head continuing the branch's newest round (`src/rereview/start/join.rs`), a run starting a new chain naming the open findings it did not carry, and a run, `fresh` or not, whose branch has no round on `HEAD`'s history but one off it (a rebase, a force-push, a reused name, a `HEAD` behind it) naming that round's open findings without judging or carrying them where its chain is not carried over the rebase, an INCOMPLETE link or the restart marker of a `fresh` run its red gate ended keeping the names its run held until a finished round has named them, a marker giving way to every round off the history filed since that run started (`last` in `src/chain.rs`), a run naming those rounds, what they kept and what the marker kept, each once and as its own record has it now (`src/rereview/dropped.rs`, `src/rereview/interrupted.rs`, `src/rereview/start.rs`) — a run, `fresh` or not, building on or setting aside an older round still on the history does not mention a newer one off it —, a chain carried over a rebase that only moved the commits its last round read, each old commit matched with its new one by patch id and by the tree replaying it makes (`src/chain/rebase.rs`, the ids in `src/git/patch.rs`, the replay in `src/git/across.rs`, what the round says and its end with nothing after the rebase in `src/rereview/rebased.rs`, when it reads the whole diff instead in `src/rereview/unchanged.rs`, the period's re-read it owes the next round in `src/rereview/start/join.rs`; end to end in `tests/rounds_rebase_*.rs`), a round that stops INCOMPLETE leaving its link (`src/rereview/interrupted.rs`), a round with nothing changed since the round it builds on, asked nothing the branch's rounds did not cover, handing out no task and filing no link of its own, that round's open findings standing and its verdict given at most Warning (`src/rereview/unchanged.rs`, what it says in `unchanged/said.rs`, the cap in `src/report/reduced_cap.rs`, the rounds filed on the commit since in `unchanged/filed.rs`, the runs no link tells of, red or out of the chain, in `unchanged/unfiled.rs`, both looked for by `unchanged/beside.rs`; what a chain's rounds covered, kept in each link: `src/chain/cover.rs`, how closely they read: `src/chain/depth.rs`), what a round after an INCOMPLETE one need not read again (`src/narrow.rs`: what each lens finished, kept in the incomplete round's link, `narrow/filed.rs`; where each lens of the next round starts and what holds it to the whole range, `narrow/start.rs`; the report's lines, `narrow/said.rs`; end to end in `tests/rounds_after_incomplete*.rs`), what a report names without having judged it — the findings a new chain did not carry, those of a round left off `HEAD`'s history, and the earlier findings outside a delta's diff (`src/report/dropped.rs`); a delta round (`--delta`, or a re-review's fix commits) whose range holds a merge of origin's default branch — a parent that branch holds, or, with none known, one the base is no ancestor of — read from a synthetic base, the reviewed commit with the last merged parent merged in by `git merge-tree --write-tree`, kept under `refs/craft/delta/<sha>` — kept again at each step of its run, made again when gone, one over a week old let go by a later write —, its seam files named to the lenses and in the report and record, a git before 2.38 falling back to the whole delta with a degraded note, a delta holding only that merge ending at Warning (nothing to review), `src/git/across.rs`, every reader starting at `Diff::since`; each changed file to one profile (Rust, Nix, SQL, or the general lenses for source in
any other language, `content/profiles/`; a Rust or general file whose changed lines hold a query string also gets the
`sql-queries` lens, `src/embedded_sql.rs`; a Markdown file whose change touches a step — a shell block's or a
numbered step's command against an external system, added, changed or removed — goes to the runbook profile, read from the working tree,
`src/runbook.rs` and `src/runbook/` (both sides of the diff, the Markdown read by `pulldown-cmark`, pinned in
`cli/Cargo.lock`); any other changed Markdown goes to the general profile as prose (`src/coverage/prose.rs`, routed
by `coverage::assign_change`, which an audit does not take), its per-file lenses leaving it, as they leave data, to
the whole-diff lenses and security, each told by `content/prompts/lens-prose.md` (`src/prompts/prose.rs`) to check
the commands, flags, paths and install lines it states against the code at head; every changed file no profile took
is listed under "Not reviewed (no lens read them)" and is a coverage gap that holds an Approve at Warning
(`capped_of` in `src/step.rs`, `unread` in `src/gaps.rs`), and so is a file of a part no lens its plan kept reads
(`unplanned` in `src/phases.rs`, `Plan::reads`; end to end in `tests/unread.rs`); a part that adds a module, crate, public type or format gets the `design`
lens, seeded with what it adds and, for Rust, the crate graph's new edges and the dev-dependency cycles they close; first round only, `src/design.rs`), the mechanical gate the binary runs itself before any lens (clippy and semgrep
for Rust, nix flake check, statix and deadnix for Nix: a red check blocks, a diagnostic on a changed line is a seed the
lenses and verifiers see, a tool that did not answer is named, and its track stays unknown; the changed packages of one
workspace in one clippy run per pass, `src/gate/workspaces.rs`, the runs by workspace a change and a whole scope share in `src/gate/workspaces/runs.rs`, semgrep beside the clippy runs, `src/gate/rust.rs`, and a
tool the gate's one time budget never let start named so with the runs that spent it, `src/gate/runner.rs`), the change's mutants once the Rust gate's checks passed (`src/gate/mutants.rs`
and `src/gate/mutants/`: `cargo mutants --in-diff --in-place` in a worker process of the same binary, `__craft-mutants` (`worker.rs`, its commands in `command.rs`, each run under the budget in `spawn.rs`), the change's mutants listed first (`listed.rs`) and each package's run on its own unit tests alone, `--lib` and `--bin=<name>` read from `cargo metadata`, or its whole suite with why when they cannot be told apart (`narrow.rs`), one mutant of each changed file first with the package's baseline, then as many of the rest, in turn across the files, as the budget holds at what the first ones cost (`sample.rs`, the runs in `passes.rs` and `passes/asked.rs`, written to `plan.json` by `plan.rs`), over its own copy of the checkout's tracked and unignored files (`tree.rs`; made a git repository of its own in `tree/repo.rs`, every git call there kept to the copy), made under `~/.craft/scratch/mutants`, private to its user, swept once its maker is gone from this host and process namespace (`scratch.rs`, names in `scratch/name.rs`, a copy holding read-only directories removed by a descriptor walk that follows no link and never leaves the copy in `scratch/remove.rs`, its way from `/` checked in `scratch/way.rs`, a directory's POSIX ACL read on Linux in `way/acl.rs` and its extended ACL on macOS in `way/extended.rs`), and every copy left standing named in the report (`left.rs`), that runs beside the
lens rounds within its budget, a failed baseline said with the first error lines of its log (`baseline.rs`) — the reviewer's profile's `[mutants]` section can name it or turn them off (`src/project/mutants.rs`; `craft init` shows it and writes it with `--mutants` and `--mutants-budget`, `cli/bin/craft/src/init/mutants.rs`; and the `[project]` properties, offered from the repository's files by `src/project/properties/propose.rs` and written through `cli/bin/craft/src/init/properties.rs`) —;
joined when the rounds end, waited for until the worker ends or its budget counted from its launch is spent, at most five minutes in one submit of the Claude Code driver, the wait said in `mutants/waiting` and a stop asked of it there (`wait.rs`; `craft review run` reads the line as its `mutants` phase and hands a stopping signal on, `cli/bin/craft/src/run/waits.rs`), each mutant that survived in a function the change touched pooled as a tool's finding worded as one no unit test of its package caught (`findings.rs`), and the report
saying what came of them — how many of how many were tested and how they were chosen, the files left with none tested (`said.rs`, the runs' outcomes read together in `said/read.rs`) — or why they did not run), the reviewer's profile's `[lenses]` composition (`src/composition.rs`, read by `src/project/lenses.rs`: a lens
turned off leaves the plan, one held runs its first round only, the report naming each; never the security or a profile's safety lens,
the concurrency lens at most held; `--all-lenses` sets it aside for the release's full review; `src/composition/candidates.rs` sums each lens's yield over a repository's runs and offers the quiet ones, which `craft init` shows through `cli/bin/craft/src/init/lenses.rs` and writes with `--write --lens`), the reviewer's `[allowed]` list (`src/composition/allow.rs`, read by `src/project/allowed.rs`, taken at start by `src/step/allowed.rs` and applied to each plan by `src/composition/track.rs`: the whole composition of an ordinary review, any lens it does not name cut from the plan, the scout's roster and the critic's candidates — unit mode's contract lens (`rust:contract`) and the repository's own reviewers (`extra:<agent>`, none discovered) too —, a part left with no lens a coverage gap that no scout, critic or seam coordinator reads, an unreadable list allowing nothing; `--all-lenses` names what it would have cut; `craft init` shows the roster and writes it with `--allow` or removes it with `--no-allow`, `cli/bin/craft/src/init/allowed.rs`; the composition a repository runs today — every lens of the profiles its tracked files take, the contract lens and the reviewers discovery picks — is `src/composition/allow/current.rs`, which `craft init --propose` shows and `--allow-current` writes; every list is written with the `[allowed_from]` section, the craft, the roster and the list it was written with — read as no record beside another list or none, which an older craft that keeps the section leaves —, and a review names each lens of its parts craft added since as the list's cut, `src/step/allowed.rs`, and each reviewer the repository added since — the record keeps the reviewers discovery picked then, and the review reads the agent files as discovery does, naming one it could not read, `src/step/allowed/reviewers.rs` over `src/extra/present.rs` and `src/extra/files_read.rs`; `tests/allowed_current.rs` holds a review under that list to the one without it, `tests/allowed_since.rs` the lenses and reviewers new since), a scout per profile whose answer plans its lenses over its own files (the part's size counted by the binary from its changed lines, `src/size.rs`, a runbook's named by its scout; the reviewer's profile's `[project]` properties, `src/project/properties.rs`, taken over its facts and added to its risks), the
consumers list, built at start beside the gate (`src/consumers/`: for each changed Rust symbol the lines outside the diff that name it —
callers, implementors and same-named declarations, places passing it as a value — from a name search, always run
(`names.rs`), a structural search for a name too common to search by text or past the name search's line cap
(`names/structural.rs`, with `structural/files.rs` the files it reads, `structural/reading.rs` one of them read and
`structural/around.rs` a trait's implementors and an enclosing module's re-exports; `names/paths.rs` and `names/paths/`: the paths that reach it — `T::name`,
`Self::name` inside an `impl` of `T`, `<T as Tr>::name`, `Tr::name` or `X::name` for a trait's item with `impl Tr for X`,
`m::name` and a bare `name` called or passed for a free function — each resolved to its full path from the file's module,
its `use` declarations (an alias, `{self as x}`, a glob) and its own crate's dependencies (`paths/resolve.rs`,
`paths/resolve/scope.rs`, `paths/declared.rs` with the standard prelude's names, `paths/imports.rs`, `paths/owner.rs`, `paths/reach.rs`), read from a tree-sitter syntax tree embedded in the binary
(`paths/syntax.rs`), so comments, strings and same-named items of another module or crate never match;
`names/crates.rs` reads each package's manifest, `names/unit.rs` a file's crate and module (`unit/root.rs` where a path's root leads, `unit/files.rs` a module's files); a call through a value is
not read), and,
when the reviewer's profile says codebase-memory answers, or records none and it answers on PATH (`src/consumers/cbm/`,
`graph.rs`, `graph/found.rs`), the checkout the review
reads indexed first within the list's graph budget (`cbm/reindex.rs`, one review at a time per project by a lock under
`~/.craft/cbm-locks/`: `cbm/lock.rs`; an index past the budget left to finish; always one project of craft's own per
repository moved to each checkout reviewed, never the profile's: `graph/target.rs`; nothing indexed when the change has
no symbol), its index checked to be of this very checkout and of a commit holding the base (`fresh.rs`) and read again after the questions (answers dropped
when it moved), the graph's callers merged in (`graph/sites.rs`: none from a checkout nested in this one) and, for the metrics lenses, the
numbers of the functions the change touches read after them within a floor of the budget kept for it (`graph/ask.rs`,
`graph/metrics.rs`, `cbm/functions.rs`), what the two questions came to and whether it lasts (`answer.rs`: an
index that was ready, each question — a later symbol's or file's too — answered, cut by the time or finding the graph
holds no numbers, the index read again after them — after a first question the time cut too (`graph/recheck.rs`) —, a
time cut kept only from a run that found the index ready as it stood rather than indexing it, waiting for another review's
index or finding one indexing when its answers are read; the questions' budget counted from when the index is ready)
kept in `~/.craft/cbm-answers` under a key of craft's own build, the graph's program, the walk's bounds, the checkout, its
head, where the diff starts, its uncommitted changes, changed files and symbols, and whether the numbers were asked —
kept only while the index named that head and the checkout still stands at it with those changes —, one run of a key
asking at a time under the key's lock, the system's own on a file of its name (`kept/lock.rs`), and a run beside it
waiting, as long as a run can hold the graph (both budgets and a margin), to take what it kept, and a later run of that key taking it as it is, partial too,
without asking the graph, the report alone saying so (`kept.rs`, its key in `kept/key.rs`), whether the complexity lens could look decided once (`src/complexity/look.rs`), the report
naming which sources built it and why the graph was not asked; the whole list
saved as `consumers.json` in the run directory, each lens task given its own scope's part of it — a directory slice the symbols its files declare, a unit batch the lines under its units — cut to a budget, the rest left in that file (`src/consumers/scope.rs`), to go through line by line; `craft
init` probes codebase-memory and writes `[code_graph]` into the profile, keeping a usable one it held while the graph
does not answer, a section of a shape it does not read taken as unusable rather than as an unreadable profile), the
lenses round after round until each profile's round finds nothing new or its plan's rounds are spent — the
dispatches profiles make of one lens over one part one task (`src/rounds/merge.rs`, its prompt `src/prompts/merged.rs`), each
finding the profile's whose part holds its file, its path read from the repository's top (`src/rounds/owners.rs`) —, the
floor, roll-up and dedup of their one pool, the mechanical re-anchor step (`src/anchor.rs`: a finding whose line is past
its file's end in the head, naming a symbol the file holds on exactly one line, is moved to that line, the report saying
which line it was corrected from), then verification as the plan buys it — a batch vote per file group of Mediums, one
vote per other finding routed alone, and for a Critical or High a cheap vote plus an authoritative one, the rest of the
plan's panel bought only when those two disagree — each finding's severity capped by the harm it names
(strict mode spares a maintainability finding and blocks on a confirmed one at Medium or above), a finding the project's
memory already rejected or deferred — recalled by one agent beside the scouts, plus the launcher's own records — set aside
under its own section when the code in its record's scope is unchanged since the record's commit — or, for a record
naming no commit, since the merge on the trunk of the pull request its links give and unchanged on the trunk
outside that pull request before its merge too — where its branch lacked a trunk change, and after a date it names (`cli/crates/craft-review/src/memory/anchor/pull.rs`, `pull/outside.rs`), else since the trunk's last commit before its
date (`cli/crates/craft-review/src/memory/anchor.rs`), and on the branch's next round a deferred finding whose
file is unchanged since the same anchor carried without an adjudicator (`cli/crates/craft-review/src/memory/deferral.rs`) — a near miss between a
record and a finding decided by a match judge, then a finding a project rule covers set aside under its own,
decided by a rule judge — past their bounds (60 recalled paths, 100 records, 40 pairs per judge) the paths are
recalled by directory and the records and pairs closest to the reviewed paths kept, by
`cli/crates/craft-review/src/memory/bounds.rs` — and each lens handed the records over its slice as claims to check
(`memory/slot.rs` and `slot/`, rendered by `content/prompts/lens-memory.md`: at most eight, closest first, each with what git shows of its intent — the pull request
its `Links:` names merged or not, the tags holding the merge, its scope since — read by `memory/history.rs`),
answering what it set aside on a ground it checked (`setAside`, `content/schemas/set-aside.schema.json`, required by the review's `rounds::answer_schema`, optional in the file the audit shares) and what it
raised against a record (`againstRecord`, never set aside by the memory: `memory/against.rs`); a set-aside stands
before verification only where the record would set the finding aside without the lens, else it is verified, and an
intent the history cannot show asks the owner (`memory/before/lens.rs` and `lens/`; end to end in `tests/lens_set_aside.rs` over
`tests/common/flag.rs`); what a round's lenses read is filed in its `round.json` (`read`) — each lens task's files with
their blobs at the head, its brief digest over what of its prompt does not follow from the head and range
(`read/digest.rs` over `prompts/briefing.rs`), what answered it as the attempt line whose answer was taken says
(`read/answered.rs`; the host, its version, the agent and where its body came from, from
`cli/bin/craft/src/run/prepare.rs`, and the model, with OpenCode asked what it is as its tasks are run by
`cli/bin/craft/src/run/identity.rs`), the round's whole memory and the records over each file (`read/held.rs`) and
whether it read completely (`read/keep.rs`, `read/filed.rs`) —, and a later round of the branch measures what a
narrowing round would have skipped of it, never acting on it (`read/shadow.rs` and `shadow/`, memory judged by one
rule in `shadow/memory.rs`: the report's "Would narrow (shadow)" and the record's `narrowedShadow`; end to end in
`tests/read_shadow.rs`)
(on a re-review of fix commits each open prior whose file changed is adjudicated at once and one cheap agent says which
of the others the commits could have touched, only one it plainly calls untouched carried open with no adjudicator,
`cli/crates/craft-review/src/rereview/touched.rs`; a red team attacks each Critical or High prior
its adjudicator resolved or lowered in severity first, `rereview/red_team.rs` — when it dies or answers invalidly, a
resolved prior stays resolved with a note, and a lowered one gets its severity back, marked unverified, and is adjudicated
again next round;
the reviewed repository's own reviewing agents run as extra lenses beside the first round — named, or discovered on a light
pass among the session project's `.claude/agents`; on a large or security-sensitive plan a completeness critic names roster
lenses that should have run, which then run and whose findings are verified as a pass of their own; with `--unit-scope`,
off by default, each sliceable lens is confined to a batch of the Cargo crates the change touches, a contract lens runs
on each touched crate, and after the rounds a coordinator answers the questions the confined lenses left in their answers,
decides each finding that depends on one and judges the seam between the crates; with `--comment` the finished run
sorts its findings into defects and doubtful ones and posts the defects on the branch's PR through `gh` itself, never twice,
a line GitHub refuses going on its file; `craft review comment --run <dir>` does the same for a run already finished,
its record amended with what came of it; `craft review post --n <n> --as question|defect` posts one doubtful finding the reviewer chose by the same rules (`src/publish/doubtful.rs`) and records the choice; `craft pr rejections` reads a PR's review threads through `gh api graphql` into the decision records of the author's and maintainers' rejections (`src/rejections/`; it and `review post` reached by the addressing-findings skill through `integrations/shared/craft-cli.sh`) — `content/parity/finding-post-cases.json` and `pr-rejections-cases.json` freeze what the JavaScript `finding-post` and `pr-rejections` they replaced built),
then a Markdown report of the findings by tier (its unverified Low and Info ones counted there and listed in `unverified.md` beside it, `src/report/unverified.rs`; the finished step names them as `unverifiedLow`), the lenses that ran, the rounds and what the CLI does not run — rendered
from `content/`, which it compiles in, its plans, prompts and verification rules pinned by the shared cases in
`content/parity/`, with the run's state in `state.json` of its run directory, each task's prompt and
schema in its `tasks/` and each answer in its `answers/`, so no model copies them; with `start --record` the run files its own telemetry
into the run store through `crates/craft-store`, which writes the checkpoints, the record and its index line with no Node,
held to the retired JavaScript writer's frozen `content/parity/store-cases.json`, keeping what it needs between steps in `filing.json`, including the stopped parts whose
record has not landed — the binary's own end or a driver's stop, kept apart in `stop` (`src/filing/kept.rs`) —, which every `--resume`, and a plain submit that goes on past a driver's stop, files again first (`src/filing/resume.rs`), a resume refused from the segment it opened filing no stop of its own while the run's state still names that segment (`aside`, cleared by the save committing any step that moves the run, `src/step.rs`) — the part it set aside is that stop's one record, filed by that stop when it still waits (`src/filing/unfinished.rs`, end to end in `bin/craft/tests/refused_resume_once.rs`); `craft review status` carries that `filing` — the
record, its file and the step the run ended with — for a host that lost the step that said it), `crates/craft-step` (the step protocol
every kind of run shares — the review, the triage and the audit: the task and its kind, its prompt, schema and answer files, the answer checked against
its schema and asked for again, the notes on a refused answer file left in place (`src/left.rs`), the degraded notes of a round kept in the run for the next submit (`src/noted.rs`), the stop on the account's usage limit (`src/stop.rs`) and the command that resumes a run, the step protocol's or the one that drives it (`src/stop/driven.rs`), the mark of a stop a recovery ended a run on, kept in each kind's state and naming the cause the recovery filed the stop for (`src/recovered.rs`), the pending step and a task's status line, the run's task ledger `tasks.jsonl` (`src/ledger.rs` and `ledger/`: a host driver's durable `launched` marker before each process spawns and its matching `attempt` line written before any recoverable answer lands, with the spend its host said — any unmatched launch identifying an unknown spend across `retro`, `runs tasks` and shadow saving —, the binary's `settled` line per task, written by every kind's submit, a finished review's `verified` tiers, an unknown spend never written as zero; `craft-review`'s `src/task_ledger.rs` adds a lens's files and lines, `bin/craft/src/run/attempt.rs` and `bin/craft/src/run/round_ledger.rs` write the launches and attempts), and the Claude Code Workflow driver's part (`src/claude.rs`, `src/claude/`: each task's launch plan, the driver's observations kept in the run, and the notes, abandoned tasks and retired agents derived from them, `host-plan.json` remembering the retired ones; the engines' arguments judged in `src/claude/args.rs` and `args/` — each kind's, read as JavaScript read them through `craft-store`'s `js`, or every refusal with the class its record files); the review is its first kind, its phases, lenses,
memory and verification its own), `crates/craft-store` (the run store's writer and its streaming reader — a record filed as its
run built it, a triage's (`src/ready.rs`), and the section a run's answer leads with when a telemetry write did not land
(`src/lost.rs`) among them — its output held to the JavaScript writer's by `content/parity/store-cases.json`; and craft's one
cleaner of what it renders, `src/plain.rs` and `plain/` — an agent's or a host's text plain, the reviewed repository's paths and
refs with every control spelled by `visible`, applied where text reaches a terminal or a report, never to stored data — which `craft-review` re-exports as `plain` and the progress view and every printer use; the
Claude Code drivers spell their answers with its JavaScript mirror, `integrations/shared/visible-text.mjs`), `crates/craft-triage` (the triage of findings as the binary
runs it — `craft triage start | submit | status | note` on the step protocol (`src/step.rs`, `src/state.rs`; a submit's `--limit`, `--resume` and `--abandoned` in `src/step/halt.rs`, its `--observed` taken in `bin/craft/src/observed.rs`), its run derived
at every step from its arguments and its agents' answers (`src/run.rs`, `run/`): the gatherers, repeats collapsed, the
batch sifted by the review's memory, the validators, the plan agent, their prompts (`src/prompts.rs`), a prior ledger's
settled verdicts carried, the noise classes and the issue class 1 files, the plan's ledger pinned, the plan's banners and
the run record, which `start --record` files in the run store itself before the plan is built, what it did kept in the
run's `filing.json` (`src/step/filing.rs`) — held to the JavaScript engine it replaced by `content/parity/triage-cases.json`, frozen golden data edited by hand; the Workflow's answer on a step or status of a run it ended (`src/step/answer.rs`) held to the JavaScript that worded it by `content/parity/triage-answer-cases.json`, frozen likewise;
the Claude Code engine drives it, `integrations/shared/cli-triage-steps.mjs` over `cli-step-driver.mjs`; the native `triage run` command uses the shared host driver and returns the plan file and summary, leaving fixes and issue filing to the calling session. Its records name the starting host in `runtime`; a resume preserves it, and older state without it keeps `claude-code`. `bin/craft/tests/triage_run.rs` and `triage_run/` exercise the native driver with controlled host processes; `bin/craft/tests/triage_driver.rs` runs the JavaScript-generated commands — Node renders them, Bash runs them against Cargo's freshly built binary, task files carry the answers — through the real binary to a plan in an isolated HOME, including resume and re-filing; `bin/craft/tests/triage_cut.rs` cuts the JavaScript driver itself, over the real binary, between a round's tasks and its submit after a task ran on a substitute agent, and resumes it, its plan still DEGRADED; `bin/craft/tests/triage_retire.rs` runs the driver with the lean task agent unregistered, the type retired and the next task planned onto the default agent; `bin/craft/tests/review_plan.rs` and `bin/craft/tests/audit/plan.rs` run the real review and audit start and submit: each pending task's plan, a deadline the driver saw abandoning its task, the kept observations forgotten by the submit, and a launch-plan memo that cannot be saved still printing the step; `bin/craft/tests/host_observed.rs` runs `craft triage start | note | submit` over the driver's kept observations: an agent retired in one session tried again once another resumes, a kept deadline abandoned when its round is submitted, a late note of a submitted round changing nothing, and a note whose notes cannot be written keeping no observation (the run's lock on them in `craft-step`'s `src/claude/lock.rs`); `bin/craft/tests/noted.rs` holds `craft review | triage | audit note`; `bin/craft/tests/triage_refused.rs` and `triage_refused/stdin.rs` exercise exit-code boundaries and stdin; these driver tests need Node and Bash and run in the Rust job; a change to the shared host driver (`src/run/`) also runs the existing review-driver and interruption tests), `crates/craft-audit` (the audit of a whole project as the binary runs it — `craft audit start | submit | status` on the step protocol (`src/step.rs`, `src/state.rs`), the third kind beside the review and the triage: its scout lists the git-tracked files (only those under each `--path`), routes each to the Rust, Nix, SQL or general profile as the review would (`src/scout.rs`) and cuts each profile's files into batches of whole files under `--batch-bytes` (`src/batch.rs`); the start runs the mechanical gate of the Rust and Nix profiles once over the whole scope, before any lens (`src/step/gate.rs`, through `craft-review`'s `gate::run_whole` in `src/gate/whole.rs`: the review's own gate, every line of the audited files counted as changed; `--no-gate` runs none and the report names it skipped, `--gate-budget` bounds it; every package holding an audited file is linted, one clippy run over the members `cargo metadata --no-deps` lists per workspace and every other package by its own manifest, in `src/gate/whole_rust.rs`, and one no run selecting it finished clean leaves the track unknown; a stop during the gate ends the start, which no resume goes on with) — a red track is the verdict, Block, with no lens run and each lens named NOT RUN, and no resume runs one over it; an unknown track holds an Approve at Warning with its reason; the tool seeds lead the pool, named to the lenses of their files and, at Medium and above, to a verifier told the gate's provenance; each lens of the profile that judges code as it stands (no optional, conditional, whole-change or metrics lens, `src/lenses.rs`) reads each batch whole, as many of those agents as `--lens-agents` buys in order (`src/plan.rs`), with the prompt `content/prompts/audit-lens.md` (`src/prompts.rs`); the findings at Medium and above are verified by the review's batch verifier and settled by its vote and harm cap, the rest held apart (`src/pool.rs`), a broken form rule of the repository (`repoRule.form`) held at most Medium there and in the verdict (`src/repo_rule.rs`, with the audit's line on it in every judging prompt, `content/prompts/audit-repo-rule.md`); beside the lenses, outside their budget and not over a red gate, one agent per dimension over the whole scope (`src/dimensions.rs` and `dimensions/`: the catalogue of the language-independent ones and the Rust ones a Rust track selects, Miri only with `unsafe` and semver only for a library meant for publishing, in `dimensions/rust.rs`; the code graph's whole-project part for architecture, dead code and test health, read at the start beside the gate through `craft-review`'s `consumers::whole_graph` (`src/consumers/graph/whole.rs` and `cbm/whole.rs`, the review's own client, budget and locks) and bounded in `dimensions/facts/`; what each came to in `dimensions/said.rs`), each with its prompt `content/prompts/audit-dimension-<name>.md` (`src/prompts/dimension.rs`) and an answer that names its `evidence`, an unused-crate candidate verified at any severity with `content/prompts/audit-verify-unused.md`; one that did not run stays NOT RUN with its reason and, unless `--no-dimensions` or a red gate kept it off, holds an Approve at Warning; an explicit unavailable-tool answer is not redispatched on ordinary resume, including when other unfinished tasks resume; interrupted tasks and tasks missing an answer or evidence remain resumable; mandatory rubric failure remains INCOMPLETE; `start --no-dimensions` runs none; `bin/craft/tests/audit_run/dimensions.rs` drives them with a stand-in `codebase-memory-mcp`; the finished pass writes `report.md` with its `## Verdict` block and `## Dimensions` section, `unread.txt` (the files no answered lens read: one the budget did not buy, or whose agent died — the verdict is then INCOMPLETE, and `submit --resume` opens a pass over just those) and `unverified.md` (`src/report.rs`, `src/step/finish.rs`), each finding on a file under none of the `--path`s marked outside the requested scope with why (`src/scope.rs`), and with `start --record` files one record named `audit` per pass (`src/record.rs`, `src/step/filing.rs`); nothing is posted; the Claude Code `audit` engine drives it, `integrations/shared/cli-audit-steps.mjs`; `bin/craft/tests/audit.rs` runs the commands over a scratch repository and an isolated run store; the native `audit run` command uses the shared host driver and returns the verdict and report path, exiting 0 only for a pass that read every file and judged every finding it had to, or that its red gate ended Block before any lens; its records name the starting host in `runtime`, a resume preserves it, and older state without it keeps `claude-code`; `bin/craft/tests/audit_run.rs` and `audit_run/` exercise it with controlled host processes),
`crates/craft-engine-map` (`craft engine-map`'s reading of a built engine's position: its source map, the harness's line numbering, the shipped line of an engine with no map), `crates/craft-kernel` (pure, zero-dependency decision kernels extracted for formal verification and property testing — `pace` for the integer AIMD rate-pacing state machine `craft-agent` delegates to, and `verdict` for the harm-level severity cap, verifier quorum and verdict rules `craft-review` delegates to), and `crates/craft-tui` (progress as a phases → agents tree
on a terminal, one line per event otherwise); standalone outside the workspace members sit `cli/proofs/` (what each kernel rule must answer under `src/specs/`, which `craft-kernel`'s property tests include by path, Kani proof harnesses under `src/proofs/` run by `.github/workflows/formal.yml`, and the same specifications under `cargo test` in `src/tests/`) and `cli/fuzz/` (standalone `cargo-fuzz` targets over `plain::line`, `vlq::decode_mappings`, `rubric_inline` boundaries, and `craft_kernel::pace` sequences); `test-support/` holds the one copy of a helper every crate's tests
include by path (an executable a test writes and runs; a line that parses as an event where none may be, one copy for the review's, the triage's and the audit's; whether a child sits blocked reading its stdin; a child started with SIGINT at its default action, whatever the runner inherited; whether a process a test killed is gone, a zombie counted gone, and the pid it wrote whole; the time a piece of work keeps its thread on a CPU, on Linux; a stderr nobody reads, a child's stream drained and its end awaited within a bound — the last two on Linux; a child's stderr read with a bound on each line, the child killed past it (`lines_within.rs`); a test's own processes told from a reused pid by a mark in their environment, only those ever signalled, on Linux (`ours.rs`); a temporary directory under the build's target directory, off any shared temp directory, for the tests whose directories the mutants' path check reads). In `craft-store`, `js/string.rs` holds lossless JavaScript
strings, `js/coerce.rs` JavaScript's `Number()` and whitespace (the triage reads its values through the same `js`), `filing.rs` replays pending writes through `filing_io.rs`'s publication primitives, and `lock/turn.rs` coordinates local writers
with `lock/ticket.rs` validating immutable names. The writes made after a run — `craft runs enrich-cost` (`cost/`: the harness's per-agent transcripts counted once per message and sliced per record; `cost/problem.rs` and `cost/fold.rs` are the readers' side, which stored costs are usable and what a run filed in parts sums to, which `craft runs retro`'s kinds and workflow costs price by, held to `content/parity/cost-problem-cases.json`; `retro/` holds the retro's sections (`retro/ledger.rs` prices a run whose record carries no cost from its run directory's task ledger, which `cli/bin/craft/src/runs/retro/spent.rs` reads; `retro/develop.rs` and `retro/develop/cycle.rs` read the cycles of the retired craft:develop skill that older stores still hold), `retro/pairs.rs` the round pairs, `retro/unfinished.rs` the listing of the runs that did not finish) and `sorting-choice` (`sorting.rs`), answered in `posthoc.rs` and rewritten under the lock by `amend.rs` — are what the skills and engines run through `integrations/shared/craft-cli.sh`; `content/parity/cost-cases.json` and `posthoc-store-cases.json` freeze what the JavaScript enrich-cost and sorting-choice wrote. `process_identity.rs` and its native modules query boot and process incarnations;
`home_dir.rs` makes `~/.craft` 0700 when craft is the first to make it, every Rust creator of a path under it going through
it (held under umask 002 by `bin/craft/tests/home_private.rs`);
`crates/craft-store/tests/process_identity.rs` exercises live, stable and exited processes across native platforms;
`tests/{lock,filing,process_identity,utf16}.rs` and `cli/bin/craft/tests/runs_utf16.rs` exercise native admission, recovery and
UTF-16 reads; `src/filing_crash.rs` kills a child writer (the test binary run again) after each filing step through a test-only
hook and holds two replays to one record.
The JavaScript writer and its identity helper are retired. `bin/craft/src/unfinished.rs` and its `run.rs`/`send.rs`
file unfinished records for all three kinds through Rust; `integrations/shared/cli-step-unfinished.mjs` is the shared
command adapter for their sandboxed drivers, with `cli-step-record.mjs` and `cli-review-record.mjs` retaining driver state. `bin/craft/src/recover.rs` and `recover/` (`craft <kind> recover`) decide
how a run ended whose step such a driver lost — its status read in-process, a record filed again or filed INCOMPLETE for
the cause the binary chooses from the driver's flags (`--harness`, `--limit`; `unfinished --lost` chooses it the same way,
`unfinished/cause.rs`), a lock on the run another process holds past the wait (`craft-step`'s `claude::lock`, held by a submit
across its step) answered busy as a step is — its busy line, exit 75, nothing read or filed (`recover/lock.rs`) —, a lock that
fails otherwise or a status it cannot read answered `unknown` with nothing filed and which of the two named (`failed`), a run it
ends stopped marked so in its own state before its filing, the mark naming the cause it filed for (`recoveredStop`,
`craft-step`'s `src/recovered.rs`), so a plain submit, the Claude Code driver's or a native driver's, is refused and only
`--resume` goes on until a step that moves the run clears the mark in the save that commits it (`src/observed/fence.rs`) —
and print that ending (the native drivers' `run/recovered.rs` acts on the same ending in-process, under the hold of the run's lock their failed step took — a `run::lock::Failed` carries it from the step to its recovery, the whole recovery shared with the native drivers' own —, `run/one_lock_drive_tests.rs`), which `integrations/shared/cli-step-recover.mjs` reads (a step another process held the run from is no lost step: its busy line, `{"busy":{run, why}}` with exit 75, `content/parity/busy-refusal.json`, is read by `cli-step-busy.mjs` and never recovered), the two held together by
`content/parity/recover-endings.json` (written by `bin/craft/src/recover/tests/parity.rs`); `bin/craft/tests/recover.rs` runs it
through the binary. `bin/craft/tests/start_fold.rs` exercises a stopped review's record
folding into its resumed final record through the actual binary and store.
`craft-store/src/identity.rs` names runs, audit passes and stopped states; a `record` write's `unless` identity (`ready.rs`, `finalize::Asked::unless`) holds the write back, answered `held`, when under the lock, pending intents replayed (`write.rs`'s `recovered_holding`, one step), the index names that identity or an intent retained over a conflicting detail still carries it (`src/filing_held.rs`), the answer then naming that intent in `pending` with the conflict's remedy, which `unfinished` passes on and `integrations/shared/cli-step-unfinished.mjs` notes under `RECORD_WAITS` (`review-coverage.mjs`), neither landed nor lost — `craft-store/src/lost.rs` words the same section as `review-coverage.mjs`, that line's remedy kept whole in both; a write whose own identity waits in such an intent is refused with that conflict, never filed twice — `unfinished` sends its run's own (`own_identity` in the triage and audit filing), so no INCOMPLETE record stands beside a record that landed or was in flight; `ready.rs` and the triage/audit late-filing tests hold a retry after proof expiry and checkout deletion to one original record.
Audit task criteria are bound at dispatch by `cli/crates/craft-audit/src/prompts/rubric.rs`:
installed skill files and their local Markdown dependencies, retained in task marks for prompt
rendering and answer validation. Its tests sit in `prompts/rubric/tests.rs` and `step/tests/rubric.rs`.
Audit decision memory: `cli/crates/craft-audit/src/memory.rs` and `memory/` recall once and carry the saved decision/rule
sift over `craft-review`'s policy — the match and rule handoffs — and the shared report/record result. Saved-step probes live in
`src/step/tests/memory/`, native host probes in `cli/bin/craft/tests/audit_run/memory.rs`, and shell option probes in
`integrations/shared/cli-audit-memory.test.mjs`.
What a run started under another craft planned that this one no longer ships — a profile or lens
(`src/plan/gone.rs`), the findings no verifier of it can judge (`src/pool/waiting.rs`) — is named
NOT RUN or unverifiable in the report and record, holds an Approve at Warning and is never resumed
(`src/report/gone.rs`, `src/record/gone.rs`; tests in `report/tests/gone.rs` and `step/tests/rubric/gone/`).
The toolchain is pinned in `cli/rust-toolchain.toml`;
CI's `rust` job runs `cargo fmt --check`, `cargo clippy` at zero warnings and `cargo test`, and checks that the
parity files the CLI owns (`verify-cases.json`, `plan-cases.json`, `prompt-cases.json`) regenerate unchanged, apart
from `just gate`. The release build for each of the release's five targets, with the native external-discovery
tests on it, is `.github/workflows/native-builds.yml`'s `init-native` job: on each push to main and on a pull request
that touches the build's inputs, not on every pull request. The CLI's version is the plugin's: release-please moves `cli/Cargo.toml` and
`cli/Cargo.lock` with the manifest, and its `cli-binaries` job attaches `craft-<target>.tar.gz` (the
binary at the archive root, `craft.exe` for Windows) and its `.sha256` to each release for Linux and macOS on x64
and arm64 and Windows on x64; `sh integrations/shared/craft-cli.sh --ensure --print-path` fetches the one for this platform and version into
`~/.craft/bin/<version>/` with no Node (`integrations/shared/craft-bin.mjs ensure`, through the REST API,
`integrations/shared/release-asset.mjs`, when the download URL answers 5xx or not at all, is the fallback where there is no sh;
`GITHUB_TOKEN` or `GH_TOKEN`, if set, is sent to the API only),
which the `review` engine runs when no `craftBin` is given. The other hosts reach the same cache through `bin/craft`
at the repository root, forwarding to `integrations/shared/craft-cli.sh`, the POSIX entry carrying the plugin version (release-please moves it): it runs
`~/.craft/bin/<version>/craft`, first downloading the release archive and its `.sha256` with `curl` or `wget` and
checking it with `sha256sum` or `shasum` when the cache lacks it (on Windows only for the sh callers under Git Bash, MSYS and Cygwin, which cache `craft.exe` — not
the hooks, which do not cover Windows; on win32 Node downloads it itself even where Git Bash has sh), `CRAFT_BIN` naming a local build,
and `CRAFT_ROOT` defaulting to the plugin root; both entries are executable. The download itself is `integrations/shared/craft-fetch.sh` with `integrations/shared/craft-fetch-http.sh` — the release URL, the REST API fallback, the SHA-256,
the owner-checked lock and the cache layout in one place —, which also points `~/.craft/current` at the binary of the highest version run or fetched, once it is there (a link relative to `~/.craft`, left alone when it is a person's own; none for a Windows target), which `craft-cli.sh` sources (`--ensure` only fetches, `--ensure --background` at most hourly in the background, `--ensure --failure` saying a failed try once;
`--ensure --print-path` also prints the executable path, used by the `review` engine and by `review-init`, `addressing-findings` and `memory` even in packages without `bin/`) and `integrations/shared/craft-bin.mjs ensure`
runs (its own Node download kept for Windows only). `integrations/shared/craft-hook.sh <name>`
runs the start, prompt, subagent and reviewer-dispatch hooks as `craft hook <name>` from the same cache, never waiting for
a download: while the binary is absent it makes the repo test itself (`integrations/shared/craft-hook-repo.sh`) and, where the repo has
role signs and the switch is on, the start fetches it in the background (`integrations/shared/craft-fetch.sh`, lock `~/.craft/bin/<version>/.lock`; at most once an
hour, its log, try and end beside it as `~/.craft/bin/<version>.{log,attempt,status}`) and says so in one `systemMessage`, a
failed try once, the others on stderr; under Codex it says the sandbox line itself (`integrations/shared/craft-hook-absent.sh`;
release-please moves its version too); a failing binary is one `systemMessage` per session (`~/.craft/hook-failed/<session>`,
pruned after a day). The binary's `src/hook/role/` holds these hooks and the OpenCode work hook 
(`craft hook session-start | user-prompt | subagent-start | reviewer-dispatch | opencode-message | opencode-compacted`) and is the one writer of
`~/.craft/hooks.jsonl`. `integrations/shared/craft-hook.test.mjs` holds the script's `found` to the binary's over every case,
and its repo test and sandbox line to `content/parity/hook-cases.json`, which holds the hooks' texts and the OpenCode work hook's
byte for byte to the Node hooks they replaced — frozen golden data: a change of a text or decision edits that file by hand. The OpenCode work hook runs `craft hook opencode-message` the same way. `integrations/shared/pr-opened-hook.sh`, the PostToolUse hook on the Bash tool (Claude Code;
Codex: unobserved), hands a call that says `pr create` or `pr new` and prints a pull request's numbered URL to `craft hook pr-opened` — the cached binary of
its own version (release-please moves it), never downloaded. When the command said `pr create` or `pr new` and printed
a PR's URL, the binary asks `gh pr view` for the PR's head and base and warns when the run store holds no finished
full `craft:review` of that head and the PR's whole change, and says when it could not check.
`integrations/shared/pr-reply-hook.sh`, the PreToolUse hook on the Bash tool (Claude Code; Codex reads the same file),
hands a call that names `gh` and `pr comment`, `pr review`, `/comments` or `/reviews` to
`craft hook pr-reply` (`src/hook/pr_reply.rs` its entry, `src/hook/role/reply.rs` and `reply/`: the command's words, read by the
crate's shell lexer `src/shell.rs`, which the judgement of a refused tool use reads commands with too, the decision over gh, git
and the run store behind a `World` trait, the refusal and the hook-log line; `--opencode` for the OpenCode plugin) — the cached binary of its own version (release-please moves it), never downloaded —, whose
refusal it prints as the hook's output; when the binary is absent or fails it lets the command run and, where the
repo test speaks, says so in one line, once per session and repo (a marker under `~/.craft/hook-failed/`); `integrations/shared/pr-reply-hook.test.mjs` holds the script. On OpenCode 2.x the plugin's `execute.before` hook (`pr-reply-hook.ts`) asks
the same binary with `--opencode` and throws its refusal; what stopped the check is logged and shown as a toast on
the review footer's channel (`progress-rpc.ts`), an absent or failing binary once per session where the hooks speak.

## Antigravity CLI delivery

`integrations/agy/package.sh` builds a local plugin directory with `plugin.json`, three public skills
(`craft-review`, `craft-triage`, `craft-audit`), `launch.md` and `run.sh`. Its private `craft/` tree
holds the versioned binary wrapper, agents, skills and content. `run.sh` sets that root before calling the
shared native driver with `--backend agy`. For a single bare `--models <slug>` (or `CRAFT_AGY_MODELS`),
`cli/bin/craft/src/run/agy.rs` (`agy/tiers.rs`) queries `agy models` once per run via `craft_agent::agy::models_output`
and derives verified lower `sonnet`/`haiku` tiers within the same Gemini or Claude family (falling back monotonically
`haiku` -> `sonnet` -> anchor when a candidate is absent from the catalog, or to the anchor if `agy models` fails;
each distinct derived slug used by the command is probed up-front by `run/preflight.rs`, which stops the run on a
refusal), while preserving explicit `tier=model` specs and omitted `--models` untouched (`agy_tests.rs`). `cli/bin/craft/src/run/host.rs` derives each `agy` task's trusted per-run `consumers.json` and prepared external source directories from `<run_dir>/state.json` (`context.sources.prepared[].dir`), validated through the shared allowlist `craft_agent::agy::valid_prepared_source_dir` (`host_tests.rs`). `cli/crates/craft-agent/src/agy.rs` (`agy/paths.rs`) sends one user event on stdin
and the schema by file, filters `extra_read_dirs` through `valid_prepared_source_dir` before passing `--add-dir` (strictly allowing only real non-symlink `<sources_root>/<host>/.../<name>.<12-hex>@<rev>` leaves under the resolved `CRAFT_SOURCES_DIR` or `<home>/.craft/sources`, failing closed when unknown), and allows reading the run's trusted regular `consumers.json` without exposing the rest of the run directory (`agy/settings_tests.rs`); `agy/reply.rs` reads the terminal result, tool errors and usage; `agy/watch.rs`
runs an incremental column-0 stderr login-prompt watcher (`agy/watch_tests.rs` exercises it).
`agy/page.rs` filters proxy responses from diagnostics, with `agy::pi_diagnostics` for Pi's narrower page
signatures. `agy/page/markup.rs` finds page boundaries; `agy/page/tests.rs` exercises the filter. Transport tests
live in `cli/crates/craft-agent/tests/agy.rs` and `tests/agy/fixture.rs`; `cli/bin/craft/tests/plugin_layouts.rs` runs the relocated
package. `cli/bin/craft/tests/plugin_layouts/agy.rs` checks the installed instructions and exercises their
PR commands; `agy_package.rs` tests failed copies, interruption and concurrent publication.
[Installation and permissions](integrations/agy/README.md).

## Codex delivery

`.codex-plugin/plugin.json` and the marketplace `.agents/plugins/marketplace.json` deliver the same
`skills/` and hooks file (`integrations/claude-code/hooks/hooks.json`, named by the manifest's `hooks`) to the
Codex CLI. Its plugin root is the repository root: Codex leaves symlinks out of the copy it installs
(`integrations/codex/README.md`). Codex has no Workflow tool, so the `triage-findings` and `audit`
workflows do not run there; the binary drives the same runs. New and not yet observed running in a real Codex session:
the `codex-review` skill has the session run `bin/craft review run --backend codex`, `codex-triage`
`bin/craft triage run --backend codex` and `codex-audit` `bin/craft audit run --backend codex`, each the `craft` binary's own driver, which
runs each task as its own `codex exec --ephemeral -s read-only` process, with the prompt body of the craft agent the
task names (`integrations/claude-code/agents/`) before the task's prompt.

`integrations/moved/codex/` is the plugin to be left behind under the name `craft` once the two plugins are out: a manifest
at the repository's version, with no hooks, and one skill, `review-moved-to-craft-review`. Codex lists a skill by its name
alone and before any trust step, so the name says where the review went; its text gives the commands that install
`craft-review` and `craft-developer`, and for an older copy of the marketplace the tag to add it at, which release-please moves.
Two real files, so the marketplace will name the directory itself and nothing lays or commits it; no marketplace entry names it
yet, so nobody receives it. `integrations/shared/moved-codex.test.mjs` holds it, `install-pin.test.mjs` the tag.

## Gate

`just gate` runs the root `justfile`'s `gate` group, every step in order, a failed one included, and exits non-zero
when any failed. Its runner is `cargo xtask gate` (`cli/xtask`, aliased in `cli/.cargo/config.toml`, a
workspace member the release never builds: it builds `-p craft`, `release-please.yml` and `native-builds.yml`); `cargo xtask gate-steps`, a step of its own, fails
when a check `package.json`, `integrations/shared/check-*.mjs`, CI's `test` job, AGENTS.md "Commands" or the justfile
names is neither a step nor excluded with its reason. Each step is `npm run --silent <package.json script>` or
`cd cli && cargo xtask <check>`, nothing else. The repository's own checks of the JavaScript boundary and scope, workflow size,
eval corpus, mutation floor, skills, the skills' rust examples, delivery parity and workflow scripts are xtask's
(`cli/xtask/src/checks.rs`; the examples compile in a crate of fixed, locked dependencies, `cli/xtask/skill-examples/`,
beside its reviewed baseline of SUSPECT failures); the
checkers left in `integrations/shared/check-*.mjs` wrap JavaScript tools — jscpd (`check-dup`), tsc and ESLint
(`check-workflow-types`), tsc (`check-workflows-tsc`) — and stay scripts, reached through `package.json`: each wraps
JavaScript tools, which is the deliberate final state; gate-steps
refuses any other (`cli/xtask/src/wrappers.rs`). xtask also carries the project's own release and maintenance tools,
which no gate step runs (`cli/xtask/src/tools.rs`): the deliveries' materializers (`src/materialize.rs` and `materialize/`; Codex's lays or commits its two plugins alone, which no release has published yet) and `match-external-findings`
(`src/external.rs` and `external/`), run in `cli/` as
`cargo xtask match-external-findings --repo <owner/name> --pr <n> [--decisions <file>]`, which compares an external reviewer's PR findings with the run store's ledgers on that branch, read
through `craft-store`'s reader (candidates without `--decisions`, buckets and the craft-only side with it; it calls `gh`; its
`--id-regex`, `--exclude-regex` and `--sev-regex` are the `regex` crate's syntax, no lookaround).

The justfile holds `gate` (it calls `cargo xtask gate`) and one recipe per step in the `gate` group, with
`set positional-arguments`; a recipe that takes `base` gets the mutation floor's base. `cli/xtask/src/repo_justfile.rs` runs this
justfile with just (stand-ins for `npm` and `cargo`) to hold that the base reaches `cargo xtask check-mutation-floor` as one
argument and `just gate`'s arguments reach `cargo xtask gate`; CI's `rust` job installs just for it. In `cli/xtask`, `src/cli.rs`
holds both commands over a root and a just program, so their tests run them on a scratch repository with a logging stand-in for
just; `gate` runs the justfile's gate group (`src/gate.rs`, reading the justfile with `src/justfile.rs`); `gate-steps` is the
gate's completeness and its recipes' form (`src/gate_steps.rs`, `src/coverage.rs`, `src/allowlist.rs` with the two forms in
`src/allowlist/forms.rs`, what names a check in `src/sources.rs` and `src/keys.rs`, the exclusions with their reasons in
`src/exclusions.rs`), and holds its reader of the justfile to `just --summary --unsorted`. Each check `src/checks.rs` lists is a
module over the repository root with its tests beside it: `check-js-boundary` and `check-js-scope` ("Deliveries"),
`check-workflow-size` (`src/workflow_size.rs`), `check-evals` (`src/evals.rs`), `check-mutation-floor` (`src/mutation_floor.rs` and `mutation_floor/`: the floor file's form and ratchet in `floor.rs`; `config.rs` imports the Stryker config through a short inline Node script, since the config computes what Stryker reads, and judges the values it prints) `check-skills` (`src/skills.rs` and `skills/`: frontmatter, references with the plugin that ships and carries each in `carriers.rs`, the names kept on purpose in `exceptions.rs`, the plugins' names in `src/plugins.rs`, what each scan must have read in `seen.rs`, prose launch names, an agent's reach to the skills it names, the launch arguments a body names held to `craft-step`'s lists in `args.rs` and `args/`, the delivery marks and the skills the binary loads by name in `deliveries.rs` and `deliveries/`) `check-skill-examples` (`src/skill_examples.rs` and `skill_examples/`: the blocks read from the Markdown in `extract.rs` (comments told from code in `text.rs`), the skips in `skip.rs` and `left_out.rs`, a block shaped into a test target by its tree-sitter syntax tree in `shape.rs`, `roles.rs` and `elide.rs`, the crate laid and checked in `cargo.rs` and cargo's JSON read in `diags.rs`, the classes in `classify.rs` (a name missing from a linked crate in `missing.rs`), the verdict in `judge.rs` and told in `report.rs`, the baseline in `baseline.rs`; the example crate's manifest, lock and baseline in `cli/xtask/skill-examples/`) `check-delivery-parity` (`src/delivery_parity.rs` and `delivery_parity/`: the requirement tables, what a body reaches, the form gate over the tables, the comparison and the sweeps of entries that excuse nothing; its tests hold the verdict words and the evidence phrase to the JavaScript that reads them, through Node) and `check-workflows` (`src/workflows.rs` and `workflows/`: `syntax.rs` compiles each script in the sandbox's wrapper with V8 through a short inline Node script; `version.rs` the stamps, its test holding `integrations/shared/workflow-version.mjs`, the JavaScript tests' copy of the same two readers, to it through Node; `launch.rs` and `launch/` the launch names over each script's tree-sitter syntax tree, a tree with an error refused); `src/js.rs` keeps the JavaScript semantics they relied on (`trim`, UTF-16 length, `\s`, `path.join`).

`check-skills` also compares the Codex plugin name with the Claude Code manifest and holds craft's entries in both marketplaces
to the table of source and name in `cli/xtask/src/skills/manifests.rs`, which has rows for today's one plugin and for the two it
splits into; cases over the table live in `skills/tests/manifests.rs`, complete-checkout probes in
`skills/tests/run/manifests.rs`. A marketplace's own name and entries foreign by name and source are not judged. A rename left half done in
the texts is probed in `skills/tests/run/half_done.rs`: one literal name left behind, or renamed too early, in each class of text, and
the README's install command left behind.

`npm run test:mutation` runs Stryker over `integrations/shared/` (`integrations/shared/config/stryker.config.mjs`; in place, so it
rewrites `integrations/shared/` while it runs — nothing else alongside), and the weekly `mutation` workflow
(`.github/workflows/mutation.yml`, also by hand) runs it on CI and keeps the report as an artifact; below the floor
(`integrations/shared/mutation-floor.json`, the `check-mutation-floor` step) the run turns red and is reported in one open issue
(a new one, or a comment on the one already open) — it blocks nothing.

## Dev shell

`flake.nix` gives `nix develop` (and direnv, through `.envrc`) the CLI's pinned toolchain from
`cli/rust-toolchain.toml` with rust-analyzer, Node 22, a C linker for the build scripts, `cargo mutants`, `just` (the
gate's runner), `jq` and `nixfmt`, its formatter (`nix fmt`). CI installs its own tools and does not read it.

## Layout

```
craft/
├── .claude-plugin/
│   └── marketplace.json   # single-plugin marketplace (source: the claude-code-plugin branch)
├── .codex-plugin/plugin.json      # the Codex plugin manifest (root skills/ and integrations/shared/, the Claude Code hooks file)
├── .agents/plugins/marketplace.json  # the Codex marketplace (source: .)
├── .claude/settings.json  # the repo's hooks (committed); role agents in .claude/agents/ are machine-local projections, not in git
├── .gitattributes         # LF in a clone of this repository, whatever its user's core.autocrlf (integrations/shared/line-endings.test.mjs), and of every delivery tree `cargo xtask materialize-*` lays, each with a copy at its root (cli/xtask/src/materialize/output.rs); the Antigravity package, which no host clones, has none
├── .iskron.yaml           # the repo's binding to its realm (graph, repository, focus holon, agent role), committed; the Iskron delivery reads it
├── integrations/          # one directory per harness craft is delivered to
│   ├── claude-code/       # the Claude Code plugin (what a marketplace install copies)
│   │   ├── .claude-plugin/plugin.json   # plugin metadata
│   │   ├── agents/        # diff/structure review agents and the engines' service agent
│   │   ├── hooks/hooks.json   # SessionStart, UserPromptSubmit, SubagentStart, PreToolUse Agent (integrations/shared/craft-hook.sh: `craft hook <name>`); PreToolUse Bash (integrations/shared/pr-reply-hook.sh); PostToolUse (integrations/shared/pr-opened-hook.sh)
│   │   ├── workflows/     # multi-agent orchestration scripts, generated from integrations/claude-code/src/ (npm run build:engines)
│   │   ├── src/           # authored engines; packaged only at integrations/claude-code/src
│   │   ├── integrations/  # finite projections: shared and claude-code/src
│   │   └── skills, content, README.md -> ../../…   # release branch dereferences these links
│   ├── shared/           # tested helpers and hooks; config/ tools, fixtures/semgrep/ examples
│   ├── opencode/          # the OpenCode adapter layer (agents, commands, plugin, scripts, its own craft entry skill, install.sh)
│   ├── codex/             # where the Codex delivery lives, and why its manifest stays at the root
│   ├── developer/         # the README every host's craft-developer tree is laid with
│   ├── moved/claude-code/ # the plugin to be left under the name craft on Claude Code: a manifest, a hook, one line; no marketplace names it yet
│   ├── moved/codex/       # the same on Codex: a manifest and one skill, whose name says where the review went; no marketplace names it yet
│   ├── agy/               # local Antigravity CLI package and its three entry skills
│   └── pi/                # the pi package's craft-review and craft entry skills; its craft_review, craft_triage and craft_audit tools are integrations/pi/pi-extension.mjs over run-tool.mjs (new)
├── bin/craft              # the sh wrapper Codex, pi, agy and OpenCode run the craft binary of this version through
├── content/               # prompts and schemas the engines and the CLI render
├── cli/                   # the craft Rust CLI (`crates/craft-kernel` pure decision kernels; `xtask`, repo checks, never shipped; standalone `proofs/` Kani specs+harnesses and `fuzz/` cargo-fuzz targets)
├── justfile               # the gate: `just gate` runs its gate group through `cargo xtask gate`
└── skills/                # 44 skills, a directory each with its SKILL.md (abbreviated)
    ├── deliveries.json    # each skill's delivery mark: review, both or developer
    ├── craft/             # the entry skill: SKILL.md switches between claude-code.md and codex.md beside it
    ├── rust-review/
    ├── rust-testing/
    └── …
```

## Deliveries

`integrations/` holds all tracked JavaScript and TypeScript: one directory per harness and `shared/` for cross-host modules.
`integrations/shared/config/` holds the five JS tool configs (ESLint, Vitest, Stryker, Knip and dependency-cruiser; the root package scripts pass their paths explicitly), `fixtures/semgrep/` the rule examples;
`layout-paths.mjs` reconciles known historical paths for quality comparisons, `cargo xtask check-js-boundary`
(`cli/xtask/src/js_boundary.rs`) holds the tracked-file boundary, `cargo xtask check-js-scope` (`cli/xtask/src/js_scope.rs`) holds every
tracked module there to one a host entry loads or an exception `js_scope/policy.rs` lists with its reason — the entries
being the engines, the entries of the OpenCode package and of its developer one, the `pi` manifest's extensions and every direct `integrations/shared/*.mjs`
a host's Markdown names (`skills/`, `content/`, the OpenCode agents and commands, the Claude Code agents, the pi skills;
`js_scope/markdown.rs`), a named script that is an exception, a test or untracked refused, as is any other script name read
there (up to the first whitespace, quote, backtick, parenthesis, bracket or angle bracket) —, walking the imports
`cli/xtask/src/js/imports.rs` reads from each module's tree-sitter syntax tree — each loaded or only resolved by a type checker — by the walk OpenCode packaging shares (`js/imports/reach.rs`), the gate following loads and the package loads and types, and `audit-count.mjs` summarizes CI's development-dependency audit. `integrations/claude-code/` is the Claude Code plugin: its
manifest, `agents/`, `hooks/` and the built `workflows/`, with `skills`, `content` and `README.md` as
symlinks to the shared ones at the root; nested `integrations/shared` and `integrations/claude-code/src`
project the shared modules and authored engines at their canonical paths. The package omits the checkout-only
top-level `src`, so each engine source has one packaged home; a load in place (`--plugin-dir`) follows them into the checkout. The root
marketplace (`.claude-plugin/marketplace.json`) installs it from the `claude-code-plugin` branch (`"source": { "source": "url", "url": "https://github.com/gurinderu/craft.git", "ref": "claude-code-plugin" }`,
no entry version: the version is the one in its `plugin.json`), whose every commit is one release's delivery, rebuilt from this
directory with the links dereferenced into real files (
`cargo xtask materialize-claude-code --branch claude-code-plugin --message <text>`, run in `cli/` with `CARGO_TARGET_DIR` outside the checkout, `cli/xtask/src/materialize.rs`, the entry skill's
`skills/craft/claude-code.md` laid as `skills/craft/SKILL.md` by `materialize/claude_code.rs`: a clean checkout of the tag — an
untracked or ignored file is refused, a build directory inside it included; it commits the branch, and
`.github/workflows/claude-code-plugin.yml`, which release-please calls on each release, validates the committed tree with
`claude plugin validate --strict` and pushes it; a tag from before the move re-publishes with its own JavaScript; the branch is
never edited by hand, and a change to the delivery reaches it only with a release),
so a clone without symlinks installs it whole — a clone of `integrations/claude-code` with `core.symlinks=false`, the Windows
default, would hold one-line text files where the links are, and the harness would cache them as they are; the branch has none: on Linux with `core.symlinks=false` (the Windows default)
the plugin installs with all its files. It has not been observed on Windows, where the hooks are POSIX shell
commands run by Claude Code's shell; the released binary covers x86_64 Windows too
(`craft-x86_64-pc-windows-msvc.tar.gz`, unpacked with the system's `tar.exe`), built by the release but not yet
run there. Working from a checkout, `claude --plugin-dir integrations/claude-code` loads the delivery in place
through its symlinks (Linux, macOS). `integrations/moved/claude-code/` is the plugin to be left behind under the name `craft`
once the two plugins are out: four real files, so the marketplace will name the directory itself and nothing lays or commits
it. Its manifest, at the repository's version (release-please moves it), names `craft-review` and `craft-developer` in
`optionalDependencies`, which an update brings (Claude Code 2.1.331 and later) and whose absence leaves the plugin loading; its SessionStart hook,
`hooks/moved.sh` (`sh`, no network, no Node, no binary), prints `hooks/moved.json`, the line with the install commands, unless
the settings files and the plugin cache show `craft-review` installed or its user turned it off. No marketplace entry names it
yet, so nobody receives it. `validate-plugin.mjs` validates it where it lies, `integrations/shared/moved-claude-code.test.mjs`
runs the hook. `integrations/opencode/` is the OpenCode adapter; on 2.x it
installs as a package from the `opencode-plugin` branch, each release's commit tagged `opencode-v<version>`
(`cargo xtask materialize-opencode`, `cli/xtask/src/materialize/opencode.rs`, lays it out — the checkout's relative layout, OpenCode's own skills (`integrations/opencode/skills/`, the entry skill `craft`)
laid at `skills/<name>/` in place of the checkout's, as `install.sh` links them, its own `package.json` with no
scripts (2.x refuses a git package with a `prepare`), the plugin's two entries, the Claude Code manifest the `craft` binary takes a
root by, and no dependencies — it refuses a shipped module that imports an npm package at run time, the TUI entry's host-supplied
`@opentui/solid` and `solid-js` aside, the imports read from
each module's tree-sitter syntax tree, JavaScript's grammar or TypeScript's, and walked as `check-js-scope` walks them (`cli/xtask/src/js/imports/`) —, commits and tags it, run by `.github/workflows/opencode-plugin.yml`, which release-please
calls on each release, with the same release-tag guard as `claude-code-plugin.yml`, each package's version read back from the commit before the push, and an older release never put over a newer one; the branch is never edited by hand; `integrations/shared/laid-out.mjs` asks the same tool, `--lay`, for the copies the plugin validator and the package
tests read). Each built delivery lays its own host's body of the entry skill as `skills/craft/SKILL.md`: the Claude Code
branch `skills/craft/claude-code.md`, the OpenCode package (and `install.sh`'s link) `integrations/opencode/skills/craft/`; `integrations/codex/` explains the
Codex delivery's place at the root, and `integrations/pi/` holds the pi package's `craft-review` skill and its body of the
entry skill `craft`: the repository is a pi package whose manifest, the root `package.json`'s `pi` key, loads those two
skills and one extension, `integrations/pi/pi-extension.mjs`, whose `craft_review`, `craft_triage` and `craft_audit` tools
run `bin/craft review|triage|audit run --backend pi --events json` (`integrations/pi/run-tool.mjs` over
`integrations/shared/craft-run.mjs`, shared with the OpenCode tools; the triage's and the audit's named arguments read into
the binary's flags by `integrations/shared/craft-run-flags.mjs`, as OpenCode's are), stream their progress and draw the
end — the review's verdict, findings and report, the triage's or the audit's end and answer — new: the review seen
running end to end from a checkout, none yet as an installed pi package.

`integrations/shared/` holds the CI checkers (`check-*.mjs`), the run record's shape as its readers get it (`run-record.mjs`), the
modules the engines import, the engine harness (`engine-harness.mjs`) and the scripted `craft audit` the audit engine's tests drive
through it (`audit-engine-script.mjs`), `craft-bin.mjs` and the fetch scripts ("Rust CLI"), the host runners `craft-run*.mjs`
("opencode adapter"; pi's tools above), the step drivers every kind shares — `cli-step-loop.mjs`, `cli-step-commands.mjs`,
`cli-step-binary.mjs`, `cli-step-service.mjs` and `cli-step-noted.mjs` (the step rounds, the `craft <kind> submit|note|recover`
commands, getting the binary and the plugin root, the service agent with its prompts, and a round's degraded notes kept in the run
as they arise), the review's `cli-review-*.mjs` (its acting on a recovery's ending in `cli-review-recovered.mjs`), `cli-step-busy.mjs`
and `cli-step-recover.mjs` ("Rust CLI"), `cli-step-args.mjs` ("How each one runs"), and `cli-step-driver.mjs` with
`cli-step-rounds.mjs`, `cli-step-read.mjs`, `cli-step-record.mjs`, `cli-step-unfinished.mjs` and `cli-step-answer.mjs` (the whole
driver of a kind that ends in files the session reads, the triage and the audit, each giving only its start, finished step and
answer: `cli-triage-*.mjs`, `cli-audit-*.mjs`; unfinished records requested through the binary), the hooks' entries, `laid-out.mjs`
(above) and `engine-locate.mjs` ("Rust CLI"), and their tests. The run-store report the retired `analyze-runs.mjs` printed is
`craft runs retro | hooks | round-pairs`.

Each skill under `skills/` carries one delivery mark in `skills/deliveries.json` — `review`, `both` or `developer` —
naming which of the two plugins craft is to ship from this one directory carries it, the review's or the developer's.
`cargo xtask materialize-claude-code --lay <dir> --plugin review|developer` (`cli/xtask/src/materialize/claude_code.rs`,
the marks read by `deliveries::carried`, what the hosts' trees share in `materialize/split.rs`) lays Claude Code's two trees by them: `craft-review`, the whole delivery with its
manifest as it is, less the skills marked `developer`, plus the `LICENSE`; `craft-developer`, the skills marked `developer` or `both`, a
manifest of its own with the delivery's version and author, its README (`integrations/developer/README.md`, one for every host) and the `LICENSE`, nothing else but the root `.gitattributes`, which every tree `cargo xtask materialize-*` lays, today's whole ones too, holds at its own root (the package `integrations/agy/package.sh` lays for Antigravity, which is not cloned, does not). `cargo xtask materialize-codex --lay <dir>
--plugin review|developer` (`materialize/codex.rs`) lays Codex's two: `craft-developer` the same way, those skills, that README, the `LICENSE` and a
`.codex-plugin/plugin.json` of its own, with the root one's version, author and license, its own skills directory and no hooks;
`craft-review` the skills marked `review` or `both`, the entry skill holding `skills/craft/codex.md` alone as its
`SKILL.md`, and at the checkout's own paths what the manifest, the hooks and the binary read there — the root manifest as
it is, the root `README.md` and `LICENSE`, `bin/craft`, `content/profiles` and `content/prompts` (which the skills send a session to), and of
`integrations/claude-code/` the manifest the binary knows craft's root by, `agents/` and `hooks/hooks.json`; of
`integrations/shared/` the shell scripts and the modules a carried skill names, with what those import. `cargo xtask
materialize-opencode --lay <dir> --plugin review|developer` (`materialize/opencode.rs`, `opencode/files.rs`) lays OpenCode's
two packages. `craft-review`: the 2.x package described above less the skills marked `developer` and the modules only those name, plus the root `README.md` and `LICENSE`, its `package.json`
under the same name, `craft-opencode`, with a description of its own; the binary looks for it at that directory of a
release's tag. `craft-developer`: the skills marked `developer` or `both`, a `package.json` of its own, `craft-opencode-developer`, that README, the `LICENSE`, and
the entry that registers those skills and nothing else, `integrations/opencode/plugin/developer.ts`, with the modules it
imports; nothing of `integrations/claude-code/`, so the binary never takes it for craft's root. A skill without a mark, a mark without its skill, a
group written twice, the entry skill `craft` marked anything but `review`, `bin/craft` or an `.mjs` or `.sh` of
`integrations/shared/` that a skill of a developer tree names and the tree does not hold, or marks, a manifest or any
other file that resolves outside the checkout refuses the lay. The same tools commit these trees, with `--branch <name>
--message <text>` in place of `--lay <dir>`: Claude Code's `--plugin review|developer` one plugin as the whole tree of its
own branch, Codex's and OpenCode's `--plugin both` the two in one commit, as the directories `craft-review` and
`craft-developer`, tagged `codex-v<version>` or `opencode-v<version>` and refused when the file that
version is read from — Codex's manifest, release-please's `.release-please-manifest.json` for OpenCode — and the Claude
Code manifest are at two versions. The name in the Claude Code manifest decides what may be committed: under `craft` only the
whole deliveries, under `craft-review` only the two plugins, under any other neither; `--lay` does not ask it. Nothing
has published these trees yet. The three release jobs choose by the same name in the release tag: under `craft` Claude Code's and
OpenCode's publish the whole deliveries, and Codex's succeeds and publishes nothing; under `craft-review` `claude-code-plugin.yml` commits Claude Code's two to `claude-code-review` and
`claude-code-developer`, pushed together, and leaves `claude-code-plugin` as it is, `opencode-plugin.yml` commits OpenCode's two
to `opencode-plugin` under the release's one tag, and `.github/workflows/codex-plugin.yml` commits Codex's two to a branch `codex-plugin` of
their own, tagged `codex-v<version>`, and pushes the two refs only after reading in that commit each plugin's name and version in its Codex
manifest, never an older release over a newer one; under any other name they fail before a ref moves. Codex still installs the repository root, and no other delivery is laid out by the marks. `cargo xtask check-skills` (`cli/xtask/src/skills/deliveries.rs` and
`deliveries/`) holds every skill marked once, each group written once, `craft` marked `review`, and every skill the review loads by name marked `review` or `both`: the
review's prompts and profiles, any prompt template, a string of the binary's non-test code, a shipped host script, a
shipped agent body and every Markdown file of a `review` or `both` skill. A prompt names a whole skill ("the rust-review
skill") or one rubric file of it ("the rust-review/unsafe.md rubric"), which `cli/crates/craft-review/src/prompts/skills.rs`
resolves to its path in the plugin, and the check refuses a named file that is not there, in any of these texts but the
profiles. A reference under `craft-review:` or `craft-developer:` is refused while the manifest names `craft`, and after
that held to the plugin the marks give it to (`carriers.rs`). References are read in every skill, the Claude Code agents
and the engines (`scan.rs`), and in the prompt templates, the binary's strings and help text, the host scripts, OpenCode's
agents, commands, entry skill and `install.sh`, the texts of `integrations/agy`, and pi's skills and README
(`deliveries/named.rs`), and, for their references alone, in the root `README.md`, `docs/`, the OpenCode, Codex and
`craft-developer` READMEs, `evals/evals.json` and `evals/README.md`, `content/profiles`, `content/schemas` and the run store's README
(`docs.rs`). Of the binary that is every string of its non-test code, one in an attribute included, and the
doc comments clap prints (`deliveries/binary/above.rs`), no other comment. A prefix with no literal name after
it (`craft:{engine}`) in the same texts is refused under a plugin the manifest does not ship; under one it ships it passes,
since what it names is unknown. A plugin before craft's marketplace in an install command (`craft@craft`) is judged the same way.

The pi package installs at the release tag:

<!-- x-release-please-start-version -->
```sh
pi install git:github.com/gurinderu/craft@v0.73.0
```
<!-- x-release-please-end -->
