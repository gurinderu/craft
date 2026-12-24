# Observability — craft run records

The `craft` binary writes `review` / `audit` / `triage-findings` run records to a global
per-user store so runs can be studied later. A workflow that never obtains its binary files no record and says so explicitly. A `review` run's record is filed by the `craft`
binary the workflow drives, under the name `review` with `driver: 'cli'`; a store also keeps what retired engines filed — the JS `review` (no `driver`),
`cli-review`, `rust-review`, `nix-review`, `adversarial-review`, `rust-audit` — and the readers still read them.

## Store

```
~/.craft/runs/
  index.jsonl              # append-only, one compact JSON line per run — load with jq/pandas
  <ts>-<kind>-<name>.json  # full per-run detail
  executions/<id>.json    # retained native execution snapshots
  README.md                # generated on first run
```

## Live execution snapshots

`craft tui` and `craft runs tree [--watch]` read `executions/` alongside the old
records. Each invocation of the native review/triage/audit driver owns one
atomically replaced file. A resume allocates another execution ID; executions
share the canonical run-directory identity. Finished records join through `cliRun`.
Neither the run directory nor its checkout needs to survive for its saved attempts
to remain visible. Snapshots have no automatic retention limit; the viewer's
`--limit` and `--offset` page history without deleting it.

Snapshot schema `schema_version: 1` stores `id`, `run`, `repo`, `kind`, `backend`,
owner `pid` and `process_identity`, `started_ms`, `updated_ms`, `finished_ms`,
`phase`, `status`, `verdict`, `report`, and `attempts`. An attempt records its task
ID, label, phase, round and attempt number, requested `agent`, `model`, `tier`,
host-observed `actual_agent`, `actual_models`, `identity_source`, timestamps,
status, failure reason and measured tokens/cost when available. Prompts are not
copied into snapshots. A task the provider refused for its request rate, within its
three free asks of the round, shows as a failed attempt whose reason begins
`refused for its request rate, asked again`, then its next attempt: the native
driver asks it again in the same round, and that refusal spends none of the run's
attempts. Past its free asks the refusal is the task's failure, its reason the
provider's words, and spends an attempt as any failure does. A refusal for the
account's balance or quota stops the run as the usage limit does; any other error
the host reported for a task that gave no answer is named in the binary's failure
of that task and the run's report as `no answer came back; its host reported:
<line>`; its retry's prompt says only that its host reported an error. Delegated OpenCode reports collect model identities across
its internal child retries; those retries belong to the driver's one task attempt.

Publication precedes the bounded progress-event queue, so losing a stderr event
does not erase attempt history. Publication failures are reported separately from
the run's verdict. Readers check native process birth identity: a quiet living
owner stays live, a dead or replaced owner is interrupted, and unavailable identity
stays unknown. For an interrupted execution without a terminal timestamp, elapsed
time ends at its last observation and is labelled accordingly. This is a local
machine/user view, not a monitor of copied stores from other hosts.

Missing stores are empty; corrupt snapshots/records are skipped with warnings;
directory read failures fail the read. The viewer never writes snapshots or sends
signals to their owners. The native drivers publish live snapshots; the separate
Claude Code Workflow driver currently contributes finished records only.

## Record schema (`schemaVersion: 1`)

Common: `ts`, `runtime` (`"claude-code"` | `"codex"` | `"pi"` | `"agy"` | `"opencode"`), `kind` (`workflow`|`agent`; `develop` for a cycle of the retired craft:develop skill, which no release files any more but `craft runs retro` still reads from older stores, and `retro` for the mark `craft runs retro-done` files when a craft:retro ends — neither a run, the session-start hook's retro offer counting a repository's runs anew from the newest `retro`), `name`, `project`, `commit`, `dirty`, `verdict`,
`findings: {total, bySeverity:{Critical,High,Medium,Low,Info}}`, `nested`, `via`.
A review run on a pull request adds `pr` (its number, a whole number up to 2^53-1) — the one given
(`pr=`/`--pr`), or the one whose head a detached `HEAD` is — and, when that PR is a release-please
release PR (gh names its head branch `release-please--branches--…` and says it is the repository's
own, from the PR lookup the chain makes anyway), `release: true`. A checked-out branch reviewed
without `pr=` asks gh nothing, so its record names neither, a release-please branch's included.
Both ride on the record and its `index.jsonl` line, and are absent otherwise: a reader treats a
line without them as a run on no PR. The session-start hook takes a finished (not INCOMPLETE)
`release` run since the last `retro` as an occasion for a retro, whatever craft version filed it —
the release is reviewed by the craft installed before it.

**`branch` and `head` are computed, not carried.** `cli/crates/craft-store` reads them itself
(`git rev-parse --abbrev-ref HEAD` / `git rev-parse HEAD`) off the working copy named by
the writer's repository path, and they overwrite whatever the payload carried — a workflow's own `branch`/`head`
survive only for the fields git could not resolve. They used to arrive exclusively from a model's
structured answer, and of 115 `kind:"workflow"` rows measured on 2026-09-17 only 47 carried a
branch: `findPriorRound` selects on an exact `branch` match, so a row without one did not exist for
the next round and the re-review memory could not start. Two consequences worth knowing: a detached
HEAD yields an **empty** `branch` (git prints the literal `HEAD`, which would pool every detached
run under one key) and the model's value is then the only fallback; and the path read is the working
copy, not the `project` key — `project` deliberately collapses a linked worktree onto its main
checkout so the two share one round chain, and reading the branch from the collapsed key would file
a worktree's run under the main checkout's branch.

**Engine identity** — `craftVersion` (the plugin release, stamped from a `CRAFT_VERSION` const that
`cargo xtask check-workflows` keeps in sync with `integrations/claude-code/.claude-plugin/plugin.json`) and `craftCommit`
(craft's own git HEAD, best-effort via `$CLAUDE_PLUGIN_ROOT`). Distinct from `commit`, which is the
**reviewed project's** HEAD, and from `schemaVersion`, which versions this record format.

Both ride in `index.jsonl` as well as the detail file. Without them, findings-per-run and refute
rates average across every rubric change the store has ever seen, so "did tightening that lens
help?" cannot be answered.

**But a release version does not identify an engine, and that is the whole point of the
`engineRevision` field.** One version can span a behaviour change — the run that made rigor
deterministic shipped under `0.16.0` and no release followed, so records of two different engines
carry the same string and only a timestamp separates them. `engineRevision` is the discriminator:
a hand-bumped integer in `cli/crates/craft-store/src/record.rs`, stamped at the single write point, forming an
engine identity of `runtime + craftVersion + rN`. Bump it in the same commit that changes what the
telemetry means. Nothing can enforce that, and a missed bump asserts sameness — which is why a
record carrying no revision reads as `r?` and is never folded into the current engine.

A bump is cheap for re-review memory: the revision is **not** the finding-fingerprint basis.
The retired JavaScript engine kept that basis in `FP_BASIS_SINCE`; the CLI's round chain and
fingerprints are owned by `cli/crates/craft-review`.
The retired JS review engine decided that comparability itself, with the same table bundled into it — it was the side that computed the fingerprints — so its `review` records and each of their checkpoints also carry `workflowEngineRevision`, the engine's revision, next to the logger's `engineRevision` stamp; the CLI review chains its rounds in the binary, under `~/.craft/runs/cli`. The analyzer's engine identity (`rN`) uses the engine's revision when a record carries it, and the logger's otherwise. The loader prints `priorFpRevisions` together with `priorFpRevisionsCheck` (the same list as a string), and that engine trusted the list only when the two still matched after the model relay; a mismatch is recorded as `reReview.basisMismatch`.

`craft runs retro --engine latest` (or `--engine "claude-code 0.16.0 r2"`) slices to one
engine; `--version` still exists and still filters, but a version slice is not an engine slice.
With no flag the report names the engines it spans **before** any rate, and says so plainly when it
cannot separate them — a caveat under the numbers arrives after they have been read as a
before/after. `engineRevision` is not in `indexProjection`: nothing outside the write script can stamp it, so as
an index column it would only ever be whatever a caller guessed, and the one engine-aware reader
loads the detail files anyway. Every record-filing engine — `review`, `triage-findings` and `audit` —
uses `cli/crates/craft-store` through the `craft` binary. Finished runs file themselves;
the workflow requests `craft <kind> unfinished` for one the binary never finished.
Models transport the command and its answer, never assemble the record. `craft runs retro <version>`
gives a version's per-workflow, per-engine and per-lens numbers, with every section the retired `analyze-runs.mjs --version <version>` printed (its figures frozen in `content/parity/retro-cases.json`);
with `runs ls`'s filters (`--project`, `--branch`, `--since`, `--until`, `--name`, `--verdict`) and no version it sums any
selection, and its runs by kind give each workflow's depth and lens scope with the minutes and agents its records carry, and the cost of
the runs whose cost is usable — the report's rule, a run filed in parts priced by every part's share summed once — the others counted by why.
Records written before these fields carry `null` and are outside any filter.

Workflows add: `scout`, `dimensions[]`, `verification {candidates, judged, confirmed, suspected, refuted, unverified, died, refuteRate}` (`refuteRate` is over what was *judged*. When nothing was, the engines differ: the retired `rust-audit` recorded `null` — a run whose verifiers all died reports no rate rather than a rate of zero — while `review` records `0`, as the retired `adversarial-review` did, and `craft runs retro` averages that `0` into the workflow's `avg refute` as it skips a `null`; `unverified` counts candidates no verifier ever judged — an unchecked Low/Info the engine spends no verifier on — and is reported **beside** `candidates`, not inside it, so it is outside the rate),
`notRun[]`, `outputTokens` (indicative only: the turn's output spend read off `budget.spent()` while
the engine ran — a shared **pool** that includes the main loop and any workflow running at the same
time, **not** the run's own cost, which is `cost` below; null on a nested run, whose parent's record
covers it; never summed across records. A record holding that figure says so with
`outputTokensScope: "turn-delta"`; a record without the marker holds the session's running total
instead and enters no average. `craft runs retro` averages only marked records
with no usable `cost`. Its size tracks run TYPE: a re-review (`round > 1`)
runs an extra Adjudicate phase (and periodically a whole-diff re-scan), so its pool is structurally larger than a
first-pass's. It is therefore not a clean output-cost figure and must not be compared across run
types — `craft runs retro` splits it three ways on the PRESENCE and value of `round`: a
first-pass pool (`round <= 1`), a re-review pool (`round > 1`), and a round-less pool for runs that
carry no `round`. That third pool is keyed on the ABSENCE of the field, not on a cause the analyzer
cannot know: only `review` stamps `round`, so every `triage-findings` run (and a retired
`rust-audit` or `adversarial-review` one) is round-less, and even within `review` the retired JS engine's early-exit
paths wrote `outputTokens` with no `round`. Each pool renders under a neutral, cause-free label —
`(first-pass)`, `(re-review)`, `(round not recorded)` — and prints only when it holds runs, so a
workflow that never stamps `round` shows just the round-less pool). The `scout`
shape is workflow-specific — the retired engines recorded `{baseRef, crateCount, changedCrateCount, edgeCount, hasUnsafe}` (rust-audit), `{size, lenses, model, maxRounds, verifyVotes}` (rust-review) and
`{size, lenses, indexed, batch}` (adversarial-review); see each workflow's `logRun`/record assembly
(the review's: the binary's telemetry) for the exact fields.
When a craft agent type was not registered in the session, the retired `rust-audit` recorded it — as the retired
JS `review` did, the same way: `agentUnavailable[]` (the agent types the run learned are missing, sorted) and
`agentFallbacks` (per agent type, dispatches the generic subagent answered after the agent came back
empty or with an unrecognised "not found"). `rust-audit` also folded in what each nested review said in
its "Reviewer agent unavailable" section. Records written before this by `review` carry
`reviewerAgentUnavailable[]` (profile ids) and `reviewerAgentFallbacks` (per profile id);
`craft runs retro` reads both shapes and ranks the result in its Agent unavailable section.
`triage-findings` is not a review: it carries `verdict: ""` and `findings` summarizing the findings
it *triaged* (total + severity mix of the gathered raw findings, not findings it produced). It adds
`sources[]` (`{source, count}` per gathered source), `triage {gathered, validated, accept,
reject, defer, needs-decision, conflict, sifted, issues}` (disposition tally from the plan ledger, or
the solo validations and the sifted rows when the plan phase produced nothing; `sifted {repeats,
rejectedBefore, deferred, covered, conflict, reraised}` counts what the memory sift settled or raised
again before validation; `issues` the findings deferred to an issue as not the PR's) and `memory`
(where the sift's records came from, as `review` records it); `notRun[]` lists requested sources that
failed to gather. It has no `scout`/`dimensions`/`verification`/`outputTokens`.
Native `craft triage run` keeps this record shape and uses `runtime` to name the starting host:
`codex`, `pi`, `agy` or `opencode`. Continuing a run keeps its recorded runtime, even with a different
backend; the step commands and older state without that field keep `claude-code`.
`craft audit` (with `start --record`) files one record named `audit` per finished pass, `kind:
"workflow"`, `runtime: "claude-code"` (native `craft audit run` names its starting host instead —
`codex`, `pi`, `agy` or `opencode` —, which a continuation keeps even on another backend; older state
without the field keeps `claude-code`): its `verdict` (Approve / Warning / Block, `INCOMPLETE` when a
file went unread or a finding at Medium or above went unjudged; Block when the mechanical gate was red,
Warning at best when it stayed unknown or a dimension did not run though it could, `INCOMPLETE` beside it then), `findings` (total and severity mix of the settled findings,
refuted ones aside, the gate's tool seeds among them), `audit {pass, paths, tracked, audited, outside,
unread, batches, jobs, answered, tiers, heldUnverified, dimensions[{name, status, findings?, why?}]}` (`status`
`ran` with its findings, `not-run` or `not-needed` with why), `gate` (`{status, tracks[{profile, status,
seeds}], skipped?}` — `status` the worst track's, `fail` / `unknown` / `pass` / `nothing`, or `skipped`
for `--no-gate`; `null` when no profile of the audit has a gate) and `notRun[]` (`audit:gate-skipped`,
`audit:dimensions-skipped` for `--no-dimensions`, `audit:dimension:<name>` for each other dimension not run,
`audit:gate-red:<profile>:<lens>` for each lens a red gate kept from running, `audit:unread-files:<n>`,
`audit:unjudged-findings:<n>`). A resumed pass files its own record of the whole audit so far. The Claude Code `audit`
workflow starts it with `--record`, so the binary files these itself; the workflow requests an INCOMPLETE record
through `craft audit unfinished` for a run the binary never finished (a start or step it could not read), named `audit` too,
as `triage-findings` does through `craft triage unfinished`. An argument the binary refused gets a `REFUSED` record;
an argument refused by the workflow before obtaining the binary gets no record and an explicit notice.
A review agent dispatched on its own records nothing. A store may still hold the `kind: "agent"` index
lines such agents once appended themselves (the `rust-security-scanner`'s carried `toolsRun[]`); the
readers list them, and no report is built on them.
Records of the retired rust-review also carry `gate {status, provenance}` (always) and `failedChecks[]`
(gate-fail path only); these summary-only extras are NOT carried into the `index.jsonl` projection.

Records carry a `runtime` field — `"claude-code"` for the Claude Code workflows (and the agent
lines of old stores), and `"codex"`, `"pi"`, `"agy"` or `"opencode"` for native runs on those hosts.
The legacy opencode adapter's records are a deterministic subset: `findings`
is `null` (no structured findings), and there is no `outputTokens` (no token meter) — so
`findingsTotal` is `null` in their index projection.

For the retired rust-review, `dimensions[]` accounts for per-lens findings only — seed/gate findings
(e.g. clippy-pedantic, semver-checks) are included in `findings.total` but are not attributed
to a lens row, so the per-dimension counts may sum to less than `findings.total`.
For the retired adversarial-review the opposite skew applies: a deduped finding corroborated by several lenses
counts in each corroborating lens's row, so per-dimension counts may sum to more than
`findings.total`.

A lens row carries `{dimension, ran, findingCount, bySeverity, confirmedCount, suspectedCount,
refutedCount, unverifiedCount}`. `unverifiedCount` is the per-lens share of the `unverified` tier and
is **excluded** from the per-dimension refute denominator that `craft runs retro` computes
(`refuted / (confirmed + suspected + refuted)`) — the same stance the run-level `candidates` takes.
That stance is newer than `schemaVersion: 1`, though: before the tier existed the same unjudged items
were filed under `suspectedCount` and so sat *inside* that denominator. The records cannot say which
they are, so the report does: each dimension row states a `refuteBasis` of `strict` (every
contributing row carries `unverifiedCount`), `legacy` (none do) or `mixed` (both — the rate is not a
like-for-like comparison), and the rendered line prints a warning for anything but `strict`.

`index.jsonl` carries the summary projection (drops `dimensions`/`scout`/`verification` detail,
adds `findingsTotal`, keeps `pr` and `release` where the record has them).

### Real cost (`cost`) — folded in post-hoc

`outputTokens` is only the turn's indicative output spend (above); the run's real spend — most of it
cache reads and writes — is recorded **only** in the per-agent
transcripts (`<run-dir>/agent-*.jsonl`) the runtime writes outside the workflow sandbox. A workflow
runs sandboxed with no filesystem, so no engine can ever record them from inside a run. They are
summed **after** the run instead, by the party that holds the runId (the launcher):

```bash
craft runs enrich-cost --run-id <wf_…>
```

(The `craft` binary — `cli/crates/craft-store/src/cost/`; a skill reaches it with no Node through
`sh "<plugin root>/integrations/shared/craft-cli.sh" runs enrich-cost …`.)

The launcher reads the run id (`wf_…`) off the Workflow completion and runs this once the run has
ended — the engine skills say so where they launch an engine. It finds the run's transcript directory,
`~/.claude/projects/<project>/<session>/subagents/workflows/<runId>/` (under `$CLAUDE_CONFIG_DIR` when
set, or `--claude-home <dir>`), counting a directory a resumed session links in once, and refuses when
it finds none or two. The records come from the run itself: each logger agent (labelled `log-run` or
`log-run (<n>KB)`) whose command printed `wrote <file>` or `already filed <file>` names one, and a
review's record, which the `craft` binary files with no logger agent, is found through the step that
names it. The agents
are split by engine first: an agent of a nested engine carries the phase `▸ craft:<engine>` (or
`▸ craft:<engine> #<n>` for a further instance — the retired rust-audit nested one review per crate, the
retired rust-review and nix-review entries nested `review`), and an agent without it belongs to the top-level
engine. A nested engine's record must be that engine's (its `name`), or the whole run is refused; a
nested engine that filed no record counts under the top-level engine, with a warning, and the cost it
lands in names it: `absorbed: [{engine, instance, agents}]`. A record path a logger printed outside the
store (`--store`, `~/.craft/runs` by default) refuses the whole run: nothing is written. (finalize's
guard on `--dir` uses the same containment test but refuses only the directory — it still files the
record.) Within one
engine, in the order its records were filed, each record gets the cost of the agents that started
after the previous record's logger, up to and including its own; agents that started after the last
logger (a dead tail) go to the last record. Each cost then carries `source` (the run id) and
`slice: {index, of, tail?}` — record `index` of the `of` the run filed, and `tail`, the agents after
the last logger, present only when there were any. A run that resumed and filed a second record no
longer hands its first record a partial cost that says nothing of it. Every record is measured and read
before any is written, so a refusal leaves them all as they were.

The older form names the directory and one record by hand and sums every transcript into it, for
a record whose run cannot be sliced (one an older engine filed, whose logger output the patterns
above do not read):

```bash
craft runs enrich-cost --run-dir <run-dir> --record <detail-record.json>
```

Each slice, or that directory, sums its `agent-*.jsonl` transcripts over the `type:"assistant"` records'
`.message.usage`, counting each model message once: the runtime writes one message as several lines
sharing `message.id`, so the lines of one id count as one (the largest value of each token kind they
carry), and a line without an id counts alone — then the cost is named `rule: "per-line"` instead,
with a warning, since the sum may be overstated again. It folds a `cost` object into the record:
`cost: {output, input, cacheRead, cacheWrite, total, agents, source, rule}` — `total` is the four
token sums, `agents` the transcript count, `rule: "per-message"` the counting rule — plus an optional `skipped`, present only when some matching transcript
could not be read (>0). The write is atomic (temp file + rename) and **idempotent**: `cost`
is replaced on every run, never appended, so re-running after more transcripts land simply re-sums.
It exits non-zero if the run directory is missing, holds no `agent-*.jsonl`, has every matching
transcript of a slice unreadable, or a record is missing/unparseable. In the store the records are
rewritten under the index lock, after any pending filing is replayed. `cost` is **optional** — absent until a
run is enriched — and it does not enter the `index.jsonl` projection.

`craft runs retro` surfaces it per workflow beside the three-state pool, leading with
`cacheRead` because that IS the spend. A record with no `cost` was never enriched: it contributes
nothing to the cost average and is **not** read as a zero-cost run (`costRuns` counts the usable
enriched runs apart), the same "not measured is not zero" stance the pool split takes for a missing
`round`. A cost is judged by one rule shared with `craft runs round-pairs` (`problem` in
`cli/crates/craft-store/src/cost/problem.rs`), which follows what enrich-cost writes — all four token parts, `agents`, a
`total` equal to their sum, a `source`: **missing** means never enriched; **malformed** means not an
object, none of the measured fields, a field that is not a non-negative number, a `source` that is not
a string, a `slice` that is not `{index, of, tail?}` with `1 ≤ index ≤ of`, or a `total` that is not the sum of its parts; **empty** means written but measured nothing
(enrich-cost's flag for transcripts that parse yet carry no usage, realm #98 — even when some were
skipped); **overcounted** means no `rule` (an older enrich-cost, which counted a message once per
line and overstated the run about 1.8x; re-running enrich-cost on the record recounts it while its
transcripts still exist) or `rule: "per-line"`; **unknown-rule** means a rule this reader does not
know; **partial** means `skipped > 0`, a lower
bound. Malformed, empty, overcounted, unknown-rule and partial costs stay out of the per-run averages and
are counted in `costMalformedRuns` / `costEmptyRuns` / `costOvercountedRuns` / `costUnknownRuleRuns` /
`costPartialRuns`, named on the report line. A record with no `total` uses the sum of its four token parts.

## How it is produced

Workflow scripts are sandboxed (no filesystem, no clock). Their service agents run the
`craft` binary, which files finished records and checkpoints through `cli/crates/craft-store`.
The store computes `ts`/`project`/`commit`/`dirty`/`engineRevision`/`craftCommit`, publishes the detail
and index, and verifies readback. `content/parity/store-cases.json` is frozen evidence from the retired
JavaScript writer, read by Rust parity tests; it is edited by hand, not regenerated by JavaScript.

For a run the binary never finished, `integrations/shared/cli-step-unfinished.mjs` asks a service
agent to run `craft review|triage|audit unfinished`. With `--run`, the binary reads the run's stored
provenance; without a run directory, it keys the record to `--cwd`. It returns `{filed, lost, why?}`,
and the workflow puts every loss in its report. An explicit skip names why no write was needed.
A missing binary or an argument refused before obtaining it produces a “No run record was filed” notice.
When the workflow lost a step of a run it started (a submit or resume it could not read), it runs
`craft review|triage|audit recover` instead, telling it only whether the harness refused that step
(`--harness`) and the usage limit it saw (`--limit`). The binary takes the run's step lock first,
waiting for a submit still running on that step, and reads the run's status itself: a run it finished
ends as it left it, its record filed again when that did not land (a refile that fails is one line of
the step's `filing.lost`); a run it did not finish is filed INCOMPLETE there, the cause chosen from
those flags; a lock it cannot take in time or a status it cannot read leaves the run's completion
unknown and files nothing. Its `filed` answer is the `unfinished` one.
The removed JavaScript logger, transcript relay and record-parts fallback are no longer entry points.
A review agent dispatched on its own writes nothing to the store.

Triage and audit keep a filing identity from their start. Re-filing finds the original record even
after short-lived proofs expire or the checkout disappears; an audit pass has its own identity.
An unfinished review is folded through its checkpoints when resumed; `cli/bin/craft/tests/start_fold.rs`
exercises this using the real binary and store.

Concurrent writers use `.index-writers/` admission before `index.jsonl.lock`. They must share
one local filesystem and process namespace; a live process is never displaced merely because
its write is slow. Upgrade every writer sharing a store before relying on this protection:
older releases ignore admission and can still take a live writer's legacy lock by age. The
legacy lock remains for ordinary coexistence, not as a cure for the older writer's race.

### When a record is missing

The write can fail while the review itself is fine — a `craftRoot` that has moved, a dead service
agent, a damaged store. So an absent record is **not** evidence that a review never ran. The engines
report it instead of dying: every report it returns **leads** with a telemetry section naming
each write that did not land and why, and that section stays absent on a healthy run. It leads rather
than trails so a consumer that truncates cannot clip it. Read the report, not the store's silence.

The heading says which of two things happened, and they are not the same fact: `⚠️ Telemetry lost`
means a record nobody can find; `⚠️ Telemetry incomplete` means the record is in the store but a run
directory could not be folded into it. A run with both keeps the louder heading. Grepping for one
fixed string will therefore miss the other.

`review.js`, `triage-findings.js` and `audit.js` render that section (from `telemetryLostSection` in
`integrations/shared/review-coverage.mjs`, bundled into each).

### Launching an engine from a checkout

Installed as a plugin, `CLAUDE_PLUGIN_ROOT` identifies its root. When launched by `scriptPath`
from a checkout, pass `craftRoot` (the craft checkout) in the workflow args, and `repo` when
the engine's agents target a different checkout than the session's cwd. The service needs the root
to obtain the matching binary; inability to obtain it stops the run and explicitly leaves no record.
The root is never guessed from the working directory: that directory is the repository under review.

## Studying the data

```bash
# runs per handler
jq -s 'group_by(.name)[] | {name: .[0].name, runs: length}' ~/.craft/runs/index.jsonl
# everything that blocked
jq 'select(.verdict | test("Block"))' ~/.craft/runs/index.jsonl
# verification refute rate over review runs (from detail files)
jq -s '[.[] | select(.name=="review") | .verification | select(.!=null)]' ~/.craft/runs/*-workflow-review.json
```

Design rationale and accepted limitations were written up in a removed design spec. The current
constraints are recorded on this page.

## Out of scope (v1)

Per-agent **timing** (wall clock / stalls are read only from the workflow journal, not tallied per
agent) and any analysis UI. Per-agent **token cost** is no longer out of scope: it is summed from the
`agent-*.jsonl` transcripts by `enrich-cost` (see "Real cost" above), post-hoc rather than during the
run, because the transcripts are outside the workflow sandbox's reach.

## Three edits that deliberately did not refactor their host

The retired `analyze-runs.mjs`'s aggregation loop, the retired `craft-log-run.mjs`'s
`finalizeRun`, and the retired JS review engine's `verifyPool` (gone with it) were each long and each
mixed concerns. Fixes landed inside all three anyway, without extraction, and
that was a decision rather than an oversight: refactoring the hot review engine
was ruled out of the branch that carried these fixes, because a restructuring of
`verifyPool` and a correctness change to the same lines cannot be reviewed apart
once they are in one diff — and the correctness change is the one that had to
ship. All three JavaScript implementations have since been retired; their compatibility
evidence remains in the frozen parity corpus.

## What each task cost — the task ledger

Every CLI run directory (`~/.craft/runs/cli/<run>/`) keeps `tasks.jsonl`, appended and never
rewritten, one JSON object per line with a `type`; a run from before it has no file and reads as
having no task. Unknown is `null` (or absent), never `0`.

- `launched` — written by a native driver (`craft <kind> run --backend …`) before spawning each
  process, carrying `attemptId`, `id`, `label`, `backend`, `tier`, `model`, and `atMs`. Any
  `launched` line with no matching `attempt` for the same `(id, attemptId)` (an interrupted
  process or a lost completion append) counts as an attempt with unknown spend rather than zero.
- `attempt` — one process a native driver (`craft <kind> run --backend …`) ran for a task:
  optional `attemptId` (pairing with its `launched` line; absent in older ledgers), `id`,
  `label`, `backend` (`opencode`, `opencode-delegated`, `codex`, `pi`, `agy`), `tier`, the `model` asked
  for, the `models` the host said answered, `tokens {input, output, cacheRead, cacheWrite, total}`
  and `costUsd` as the host reported them, `got` (`answered`, `blocked`, `unanswered`, `abandoned`,
  `limit`, `login`, `gone`, or `refused` — refused for its request rate and asked again, a line of
  its own before its task's next), `atMs`. opencode's `run --format json` step spends and pi's assistant
  messages are summed; agy uses only the final result's usage, keeping uncached `input_tokens` separate from
  `cache_read_tokens` and counting thinking within `output_tokens`, with no dollar price; a task the OpenCode 2.x plugin ran as a child session (`--delegate`) carries
  its child session's own totals in its reply line (`tokens {input, output, cache_read,
  cache_write}` and `cost_usd`, reasoning counted as output, every step and compaction counted; a
  task retried after a child that broke reports none). A process that gave no answer or failed after its
  host said what it spent (a failed exit, an error event, a refusal of its tool uses or of its
  request rate) keeps that spend. `codex exec`, the 1.x plugin, an older plugin and a failure whose
  host said nothing (a timeout, a delegated child's failed turn) report none, so their `tokens` is
  `null`. A step or message whose tokens are no object, or whose price is negative or not a number,
  says none; a count that is no whole number of tokens leaves `tokens` `null`; a failed pi message that counted nothing and named no price — pi's placeholder, not a
  provider's reading — says none; counts summed past what a count holds leave `tokens` `null`. A
  stopping signal writes an attempt only for a process it cut off, none for a task still waiting.
  The Claude Code
  Workflow driver writes no attempt: its per-task spend never reaches the binary (`craft runs
  enrich-cost` folds only the run's total).
- `settled` — one task as a submit took it out of the pending set, under every driver and for a
  review, a triage and an audit: `id`, `label`, `task` (its kind and the kind's own fields — a
  review lens's `profile`, `lens`, `round`, `slice`), `tier`, `outcome` (`answered`, `retried`,
  `died`, `abandoned`), `retries`, `promptBytes`, `size {files, lines}` (a review lens: its own
  changed files and their added and removed lines as `git diff --numstat` counts them; `lines` null
  when git could not count), `findings {bySeverity, keys}` (what its answer raised, keyed as the
  review keys a finding: file, line and folded title), `atMs`.
- `verified` — once a review is done, `tiers`: each settled finding's tier by its key, by the key
  it had before it was moved to its symbol's line, and by the key of each finding a dedup merged
  or a rule flood's roll-up folded into it. A task's confirmed findings are its raised keys whose
  tier is `confirmed`.

`craft runs tasks [filters] [--run <dir>]… [--by-lens] [--json]` reads the ledgers of the runs the
filters keep (through each record's `cliRun`) or of the run directories named: one row per task —
its attempts' tokens summed only when every attempt reported one —, or per lens, host and model the
task count, `n` (the tasks whose tokens are known), the median tokens and lines, the tokens per
thousand changed lines over the tasks with both known, and the findings raised and confirmed. A
sum past what a count holds, or a price past a finite number, is unknown, never a wrapped number.

## Does a re-review get cheaper? — the round-pair measurement

`craft runs round-pairs [--store <dir>]` pairs consecutive top-level `review` rounds of one
project and branch (round n+1 with the newest round n before it) and compares them **only** when
nothing but re-review memory differs between them. Each pair that fails a condition is listed with the
reason and no numbers: a round whose engine is unknown, or a different engine; a moved `head`; a dirty
working tree on either side; a round that did not run in full (gate failed, lenses not run, no
verification); a round that scanned only a delta (`lensScope: 'delta'` — on an unchanged head that is an
empty diff; also a round after an INCOMPLETE one some of whose lenses did not read the whole range); a round that does not record the digest of its `intent` or of the author's description (an
older record — an unknown input is not the same input); a different configuration (languages, lenses, optional pass, `strict`, the intent and description digests); a later round whose
memory was not in full effect (`reReview` not chained, its prior ledger degraded or rebuilt from a stalled
run, fingerprints not comparable, tombstones dropped); a later round whose recorded prior (`reReview.priorRound`
/ `priorHead`) is not this round; a different head, base or path; and no real `cost` (from
`craft runs enrich-cost`) on both, or a cost that is malformed, empty (measured nothing — usage missing from the transcripts, realm #98), overcounted (summed per line: no `cost.rule`, or `per-line`), counted by an unknown rule, or partial (`cost.skipped`), or a malformed candidate, finding or lens-dispatch count. A cost with no `total` is compared on the sum of its four token parts. The totals are an unweighted sum
of token kinds, so the report also prints output, input and cache-read deltas — read those as money, not
the ratio alone. A record of the wrong shape is judged or named, never crashes the report. The
configuration compared includes the lenses the completeness critic added and a digest of the `intent`
text.

Known limits, by construction: `head` is read when the record is written, after the run, so the tree must
stay untouched during and between the rounds (a clean tree on both is checked; an edit made and undone
inside a run is not); and the later round's prior is confirmed by its round number and head, not by
the identity of the record it read, so two round-n records at the same head cannot be told apart.
And a later round run soon after the first reads a prompt cache the first one warmed: the report prints
how many minutes apart the rounds were next to the per-kind deltas, so read input and cache-write
deltas with that in mind. `enrich-cost` records the run directory it summed (`cost.source`), and a pair
whose two costs come from the same directory, or do not say, is not compared — unless they are two
different slices of one run (`cost.slice`), which are disjoint sets of its transcripts.

To take the measurement: on a clean working tree, run a review on a branch; then, **without committing
or editing anything**, run it again with `fullEvery=1` so the second round scans the full diff too;
enrich both records with `enrich-cost --run-id <each run's wf_ id>`; and run `craft runs round-pairs`.

Sibling runs: two rounds of one branch on the same `head` that chained from the same prior round
(`reReview.priorRun`) — a full repeat beside a narrowed one — are listed apart (`siblingPair` in
NDJSON), their findings compared by the ledger's identity of a finding (file and rule, the exact
matcher without a rule), never by wording: how many both found and how many each found alone, beside
each one's cost where it is usable (a partial cost, a lower bound only, is unknown). A row the shared prior round's record already held is carried by
both whatever they read, so it is counted apart (`carried`), `null` when that record is not in the
store and every row was compared.

A round chained onto a prior round that filed its read carries `narrowedShadow`: what a round reading
only what the prior round did not read completely would have skipped — `pairs` (lens tasks), `files`,
`reasons` by count, `kept` (file reads it would still run, by why), `held` (why nothing narrows at
all: a release, a scheduled full rescan, a dirty tree, a chain carried over a rebase, a prior round with no read), and `savingUsd`,
each task's price from its task ledger shared out over its files — `null` with `savingUnknown` when
any task carries no price, never zero. The report says the same in "Would narrow (shadow)". The shadow
skips nothing: every lens still runs, but for those a round after an INCOMPLETE one does not send
again or sends over what changed since: what they did not read again is no part of the
count, and a read that started later than its round repeats only one of the same start. A read repeats one only at the same head and range, by the same
model tier, asked of the same host in the same way: no host says which model answered, so the
attempt line whose answer was taken (the one answered since the task was last asked) names the
host, its version, the host's agent the task ran on and where its prompt's body came from (`own`,
craft's own agent; `claude-code:<agent>`, that Claude Code agent's body in the message on
`review-task`; `bare`, none), the model the request named or, naming none, the model the host runs
that agent on, and the models a host says answered where one does; any of them unknown or another
keeps the read.
Only OpenCode 2.x is asked, once per run, after the run's start: its version as its preflight
reads it, and the models its tasks run on — each agent's own (`opencode debug agents`, an agent
configured with a `model` of its own) and, for an agent without one, the configuration's
(`opencode debug config`). Both are asked exactly as each task's `opencode run` is run: the same
CLI, environment and directory, no flag of their own — so they reach the server a task reaches:
a running one, or, with none running, the persistent OpenCode service they start themselves
(`debug config` and `debug agents` resolve a server with autostart, as `session delete` after a
task does; `opencode run` does not), which the run's tasks then attach to —, bounded in time and
stopped with the run, a failure noted once. A task run any other way than the host was asked (another CLI, environment
or directory) may have reached another server, so its model is unknown; so is the model of an
agent the list does not name, or of every agent when the list could not be read. The version is
the CLI's own (`--version` asks no server). A 1.x OpenCode and a delegated one are asked nothing; Codex and pi are asked nothing
beyond their tasks; and the Claude Code workflow writes no attempt lines, so there every read is
kept and the shadow measures nothing. The instructions must match too: craft's content and
version, the run's options, the profile, the repository rules by each file's blob, each external
system at its revision, and for a lens briefed by the consumers list (the Rust profile's) or its
metrics table, the list itself — whether the code graph answered and why not, what it cut and its
lines, all but the run directory's file it is kept in: the graph may answer one round and not the
next, and a time bound cuts a list. A task over several profiles is one prompt: each member's
read is briefed by all of it. A lens that left lines of its consumers list unmarked did not
read completely. What follows from the head and range alone (design seed, prose, spec), this run's
model text (the scout's intent, hot files and wording of the rules) and the re-review framing are
not compared.

Memory is compared by one rule over every record either round's memory held — each round's read
keeps them all (`read.memory`), recalled or passed, and the records over each file —, a record
known from round to round by the store's own ids, a derived id being only a label. A record out
of force now (this round's recall names it stale or inactive, or a record it holds supersedes or
answers it) keeps every read; so does one both rounds held whose kind, scope, lenses, deferral or
text changed, or whose date moved to on or after the prior round's day (or to none); one the
launcher passed (`priorDecisions`) in one round and not the other, a list no model wrote; and one
only this round holds, dated on or after that day or naming none, which may be new. One both
rounds held keeps the read of a file it reached in one round and not the other. A round whose
recall did not read the store (it died, a query failed, the store was cut short or out of reach;
`read.memoryUnread`) keeps every read: its memory is unknown, not empty. Only a record
recalled in one round and simply absent from the other's recall, unchanged wherever it appears,
or dated before that day in its copy, is recall noise. A text edit keeps the read though a lens
judges by a record's scope: its title and reason are what the lens weighs a set-aside against, and
the recall copies them verbatim. The security floor — security and each profile's safety lens — is
never narrowed, and a round after fix commits keeps every read.

Known gap: `enrich-cost` sums `agent-*.jsonl` transcripts in the workflow run directory. Claude Code
2.1.286 on Linux was observed to write only `agent-*.meta.json` and `journal.jsonl` there, so no record
can be enriched on that harness yet, and every pair reads `no real cost`.
