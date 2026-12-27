---
name: addressing-findings
description: >-
  Fix loop for review findings — gather them from craft reviews, audit reports and PR comments of any reviewer; triage always through the triage-findings workflow launched by the main session, never a subagent (it sifts out what project memory settled, files a finding the PR did not introduce as an issue); write each rejection or justification (PR-thread rejections included) as a decision (a project-wide stance, on the human's word, as a project rule) and each deferral as an open question at once, without asking; let the human post or record each doubtful finding a review held back; offer a lesson per finding recurring across branches; subagents only fix the plan's file groups; verify, re-review the fix commits until green before any reply is posted. OpenCode: the triage-findings tool; Codex: the codex-triage skill's command. Use after a review or audit, on PR comments, or to decide what to fix first. Triggers: address review comments, fix the findings, triage findings, what to fix first.
---

# Addressing Findings

The fix counterpart to `rust-review`: take a set of review findings and work them to green —
gather, normalize, triage, order, fix, verify, re-review, close the loop. This skill owns the
concrete, Rust-aware process and points at the topic skills for *how* to fix each thing.

## When to use

- After a review / `craft:audit` produces findings, or you're working through PR comments.
- Deciding what to fix first and proving each fix landed.
- **Not** for *doing* the review (→ `rust-review`) or *running* an audit of the whole project (→ `audit`).

## The fix loop

`⫲` marks a step that **fans out across subagents** (→ "Parallelism via subagents"). Triage is
not one of them: it is the main session's (→ "Who triages").

```
0. Recall    — mandatory, before any triage, also when subagents fix:
               the author's PR-thread rejections recorded first (→ pr-rejections.md),
               then `memory` recall(topic, scope) for every path the findings touch, for this
               skill's own triage — the review engines recall for themselves (→ below),
               then findings that recur across branches shown, a lesson offered per group (→ below);
               a recall that fails or errors here is one line (`memory: recall failed — <why>`),
               never a reason to skip or replace the triage workflow, which recalls for itself
1. Gather    — name the sources for the triage workflow, which reads them itself; at least one:
               • a report: a review engine's report, an audit report, a rust-reviewer
                 verdict → whenever the findings live in one, written to a file in the
                 session's temporary directory if it lives only in the session, passed as
                 `report`
               • GitHub: whenever there is a PR, its number, passed as `pr` (it reads the
                 inline thread comments only; → github.md)
               the PR-thread rejections are read here too (step 0). Only with no triage engine
               does the session collect the findings itself, a subagent per source if many
   Steps 2–4 are the `craft:triage-findings` workflow, launched by the main session
   (→ "Who triages"); the lines below say what it does, and what the main session does
   itself only when no triage engine runs.
2. Normalize — to the unified schema; tag source; compute stable_id        (→ schema.md)
2b. Sift     — before any validator: repeats in the batch collapse onto one; a finding an
               active decision, deferred question or project rule (step 0) already answers is
               settled from memory — rejected / deferred, citing who, when and the link; a
               Critical one, a High that neither a human's decision (`decidedBy: "human"`) nor a
               project rule answers,
               or one whose record's code changed since its commit, goes on to triage; one that goes against a record is a `conflict` for the human
               (→ "The sift before triage")
3. Triage    — per finding, validated against a pinned ref (the workflow fans out its own
               validators — never one subagent per finding of yours):
               accept / reject / defer / needs-decision / conflict (+ reasoning),
               and its noise class (→ "Noise classes"); a finding the PR did not
               introduce → an issue, no question asked (→ "Not this PR's — an issue")
4. Order     — accepted only: blocking → simple → complex; group by file to cut churn
               (the grouping is what makes step 5 parallelisable — independent groups)
5. Fix     ⫲ — list every place the violated property lives, then patch them  (→ below)
               independent file-groups of the workflow's plan fixed concurrently, one subagent
               per group, briefed with the plan's verdicts — it fixes, never re-triages, never
               writes memory (worktree isolation when groups could touch shared files). Within a
               group, serial. "How to fix" → topic skills; a bug → regression test
               first, RED→GREEN                                                (→ rust.md)
6. Verify    — per fix: every facet · your own check · sibling sweep ·
               falsify per element · bounds reached                           (→ below, rust.md)
7. Re-review — a gate, in the main session, once every fix has landed (each fixer's fix committed —
               pushed where there is a PR). Light by default: it reviews only the fix commits, from
               the commit the addressed review was made on to HEAD: an earlier engine run's HEAD, or
               a GitHub PR review's `commit_id` (`gh api repos/<owner>/<repo>/pulls/<N>/reviews` →
               `.commit_id`; inline comments `.../pulls/<N>/comments` → `original_commit_id`, else
               `commit_id`; several → oldest). If `git merge-base --is-ancestor <that commit> HEAD` fails: when `git range-diff origin/<trunk> <that commit> HEAD`
               marks each commit an earlier engine run read `=`, first and in order, a rebase only moved them: skip the merge check and run the chained light delta below, which
               carries its chain over it. Any other rewrite, a run refused or one whose report says it was not carried, the commit missing: say so and ask the human — the whole
               PR only on their word. `git rev-list --merges --parents <that commit>..HEAD` lists merges; with one, run the binary's test (origin's default branch read locally):
               `sh "<this skill's base directory>/../../integrations/shared/craft-cli.sh" review delta-base --base <that commit>`.
               Only if its answer names a non-empty `trunk`, a `parent`, no `fallback`, and
               `git merge-base --is-ancestor <it> <that parent>` passes for every non-first parent
               of each listed merge, is it a merge of trunk: no question to the human, run the
               chained light delta below (read from its synthetic base, the report naming the seam
               files). Anything else — a parent failing that check, no `parent`, an empty `trunk`
               (none resolved: the binary took any parent the reviewed commit is not an ancestor
               of), a `fallback` (git older than 2.38, or another `merge-tree` or `commit-tree`
               failure: the delta then holds every commit the merge brought), the command failing —
               is a merge of any other branch, left in the diff: say so and ask the human: the fix
               commits named, or a post-merge base (a chained delta still reads from the head of any
               non-restart round; a new chain with `fresh` there drops its open findings, naming
               them unjudged). The whole PR (`base: <trunk>`, `fullEvery: 1`: still chained, lenses
               read the whole diff without `delta`) only on the human's word, or as the final pass
               the repo's rules ask for. Both checks come first on every host. In Claude Code run
               the `craft:review` workflow — any language, each file under its profile — with
               `{ base: <that commit>, delta: true, fullEvery: 0, depth: 'light', extraLenses: [] }`
               — no `fresh`: when the branch has an earlier `craft:review` round on its history the
               run chains to the newest one, reads from its head and judges again its open
               findings the fixes could have touched, keeping the rest open (`fresh` drops all);
               with none, it reads from `<that commit>`. `depth: 'light'` runs the diff-scoped lenses once and verifies Medium and above,
               `extraLenses: []` keeps the repository's own reviewers off, and `delta` marks a
               fix-commits run, so a clean one reads Warning, never Approve. `delta` needs a base
               past where the branch leaves trunk (or, with no base, an earlier round), or a carried rebase: the binary
               refuses it before anything runs otherwise. `{ …, repo: <its absolute path> }` for
               another checkout. One run per PR; full depth only for a branch's first round. Never
               handed to a subagent. On the other hosts the same run takes `--base <that commit>`
               and `--delta --full-every 0 --depth light --extra-lenses off`: in OpenCode the
               `review` tool, the flags in its `args` (on 2.x it may say only that the run started: the verdict then arrives by itself as a `<background-result kind="craft-review" …>` message, and until then no polling, second call, edit of the files under review, switch of branch, pull or commit: the run reads the checkout as it goes. One whose `state` is `failed`, `stopped` or `lost` holds no verdict: say so, with the way it names to go on); in Codex the `craft:codex-review` command; in
               pi the `craft_review` tool (its `craft-review` skill). OpenCode's run recalls a
               pinned MCP store on its `memory-recall` agent; pi's and Codex's agents cannot: with
               one there, write your recall for the fix commits' paths to a file (`[]` if none,
               `priorDecisions` shape), add `--no-recall --prior-decisions <file>`, and
               `--recall-degraded=<why>` if it failed or was cut short; else no memory flags. Only
               when that run cannot start or fails, say so and review `git diff <that commit>..HEAD`
               in this session, with the `rust-review` or `nix-review` rubric where it applies. Once
               the `craft:review` run has ended (completed, failed or stopped — not while you may
               still resume it), fold its real cost into the records it filed:
               `sh "<this skill's base directory>/../../integrations/shared/craft-cli.sh" runs enrich-cost --run-id <wf_…>`,
               with the run id the Workflow completion names. Best-effort: if it fails, say so in
               one line and go on. PR-thread rejections recorded again; `priorDecisions` only ADDS
               records to the workflow's own recall, never replaces it (→ `memory`, "Before a
               review"); new findings go back through the triage workflow (steps 2–4), then 5–6; the
               ledger dedups; repeat until no Medium-or-higher finding is open (→ rust.md)
8. Close loop— (GitHub) draft replies (what was fixed / why rejected + commit); drafts may be
               written during step 7, but none is posted before the re-review is green (or
               the human waives it), and a reply may cite that run. Post & resolve ONLY after
               explicit user OK; map reply→thread via thread_id (→ github.md)
```

## Who triages

**The main session, through the `craft:triage-findings` workflow — whatever the batch size**, one
finding or a fat `craft:audit` report. The sift, the noise classes and the not-this-PR issue list
live in that workflow; triage done anywhere else skips them, and project memory then never fills.
A subagent launched with the Agent tool has no Workflow tool, so triage is **never handed to a
subagent** — not "triage and fix the review", not "triage these findings": the main session runs
the workflow, then briefs subagents with the fix work only (step 5); a subagent asked to triage reports that back and stops.
If `craft:triage-findings` or `craft:review` fails with `at workflow.js:<line>:<column>`, that place is in the bundled engine:
`sh "<this skill's base directory>/../../integrations/shared/craft-cli.sh" engine-map <engine> workflow.js:<line>:<column>`
gives it in the plugin's source.
Once a run of either has ended (completed, failed or stopped — not while you may still resume it),
fold its real cost into the records it filed:
`sh "<this skill's base directory>/../../integrations/shared/craft-cli.sh" runs enrich-cost --run-id <wf_…>`, with the
run id the Workflow completion names. Best-effort: if it fails, say so in one line and go on.

Launch it with its sources — `report` = a path to the findings whenever they live in a report (one
that lives only in the session is written to a file in the session's temporary directory first),
and `pr` = the PR number whenever there is a PR (it reads only the PR's inline threads, so a
report's findings reach triage only through `report`); at least one — the workflow refuses to run
with neither — and `prBase` = the output of `git merge-base origin/<trunk> <reviewed head>` (the commit
the PR forks from), only when the reviewed head is a branch diverging from trunk (that merge-base
differs from the head), and with it `base` = the reviewed head's SHA: only there can a finding be
shown not to be this PR's. On trunk or with no branch (a `craft:audit` of trunk) leave `prBase` out —
the workflow counts it only beside a `base` it differs from, so one with no `base`, one equal to
`base`, or `HEAD` is absent — and every such finding goes to you as `needs-decision`. `base` keeps
its meaning — the ref the findings were generated against, the reviewed head, which validation pins to. When the
findings are in another repository than the session's, add `repo` = its absolute path, as for the review. When the same findings are triaged again, `priorLedger` = the earlier run's ledger rows (a list of `{stable_id, verdict, reason}`) makes the re-run idempotent: a finding that ledger settled as `reject`, `defer` or `needs-decision` — judged, not sifted — keeps that verdict, not validated again; the rest are validated anew. A `repo` that is not an absolute path (or is
blank, or holds a control character), or an argument the workflow does not take, is refused — it files an
INCOMPLETE run record with only the logger run, no work agent. The workflow sifts by memory itself — it recalls the
project's records for the findings' paths and merges in what `priorDecisions` (an object argument,
the step-0 records) adds; its ledger rows with `sifted: true` (their reason opens with `SIFTED
BEFORE VALIDATION`) were settled by the sift — a repeat or a record's answer — not judged on the
code. It names the plan file it wrote — read that `plan.json`: `plan_markdown` (the plan), `ledger` and `issues` (title, body)
for the findings that are not this PR's; a run stopped on the usage limit says how to resume it (`run=` alone, which also files again the record of a finished run whose record did not land). A failed recall in this session (step 0) does not mean the
workflow has no memory: say it in one line and launch the workflow anyway (not in OpenCode, pi or Codex, below).

**Right after it returns, the main session** — not a subagent — writes every disposition to memory
(each `reject` as a decision, each `defer` and `needs-decision` as a question, the PR-thread
rejections as decisions, `sifted` rows excepted; → "Project memory"; a finding kept but justified in
the PR body is recorded as a decision later, when that is written), files the `issues`
(→ "Not this PR's — an issue"), and only then hands the plan's file groups to fixers.

**Entered with a plan already made** — when the caller has already run the workflow, recorded its
dispositions and filed its issues, this skill is
entered at step 5 with the plan in hand: steps 0–4 are skipped — no second recall, sift, triage or
memory write, since a second sift would see the first's fresh records and set its own findings
aside — and steps 5–8 run as usual. A disposition that changes while
fixing (a planned fix turns out wrong) is re-decided and recorded then, once.

**In OpenCode** the main session runs the same triage, sift included, as its `triage-findings` tool (`craft triage run --backend opencode`, each task a child session), **in pi** as its `craft_triage` tool
(`craft triage run --backend pi`, each task its own `pi -p` process): the arguments above by the binary's flag names (`pr-base`, `prior-decisions`), its answer the `plan.json` to read; INCOMPLETE is unfinished. On OpenCode 2.x the tool may say only that the run started: the answer then arrives by itself as a `<background-result kind="craft-triage-findings" …>` message — no polling, no second call, no switch of branch, pull or commit, and no fix or memory write of steps 3–5 before it; one whose `state` is `failed`, `stopped` or `lost` holds no plan: say so, with the way it names to go on. OpenCode's
triage recalls a pinned MCP store on its `memory-recall` agent; pi's tasks cannot, so there the session's own recall (step 0) is the triage's memory: write
its records to a JSON file, a list in the `priorDecisions` shape — `[{"kind":"decision","title":"…","scope":"src/a.rs","body":"…","date":"2026-05-01","author":"…","decidedBy":"human","commit":"<sha>","links":["…"]}]` — passed as `prior-decisions` with `recall` "false" (`--no-recall`: the run asks no recall of its own); a recall that failed or was cut short there is never "launch anyway" unsaid: pass `recall-degraded` (`--recall-degraded=<why>`) too, and the plan says its memory may be incomplete.
**In Codex** the main session runs the same triage as the `craft:codex-triage` command (`craft triage run --backend codex`, each task its own `codex exec`), with the same memory flags, but never `--pr`: Codex's agents have no network, so the session fetches the PR's review threads itself into the `--report` file, as that skill says.
**When no triage engine runs** (the Codex command cannot start or fails) the main session — never a subagent — sifts itself from this text first: recall for every touched path (step 0); set aside a finding an active decision, deferred question or project rule
answers, citing it; raise again every Critical one, every High that neither a human's decision nor a project rule answers, and every one whose record's code changed since its commit; collapse repeats.
Then it validates the rest inline, names each noise class and turns a finding the PR did not introduce into an issue; it says in one line that the sift ran by hand because no triage engine ran.

## The sift before triage (step 2b)

Before a single finding is validated, memory answers what it already settled — so a finding
decided in another PR is not decided again, and the opposite way:

- **Repeats** — the same finding under another id in the batch (same thread, or same file within a
  few lines and title words; two threads never, a thread-less finding joins one at most) is one
  finding: the most severe copy goes on, the rest are rejected as its repeats, each naming it in
  `repeat_of` — in the review ledger a repeat takes its copy's disposition, not its own `reject` (below).
- **Answered by memory** — a finding an active decision answers is `reject`, one a deferred
  question answers `defer`, one a project rule covers `reject`; the ledger reason cites the
  record (who, when, link) and how it matched. Matching is the review engine's own: the anchor or
  title in the record's scope, and a judge for the doubtful pairs — never a guess by topic.
- **Raised again** — a Critical finding is never settled from memory; a High only by a project
  rule or a human's decision (`decidedBy: "human"`) whose code is unchanged since its commit —
  never by an agent's decision, a decision not saying who decided, or a deferral; nor is one whose record's code changed since the record's commit (or that has no
  commit): it goes to triage with the record cited.
- **Against a record** — a finding that shows the code going against what a record settled is a
  `conflict`: the human decides whether the record still stands.

## Noise classes

Triage names, besides the verdict, why a finding is noise rather than a defect of this change —
judged on the code, never on the reviewer's own label:

| Class | What | Verdict |
|---|---|---|
| 1 | not this PR's — the problem stands at the base (the diff did not bring it), or lies outside the PR's task | a real problem: `defer`, carried by an issue (below) — checked at the PR's fork point the triage was given as `prBase` and no other ref (`git show <prBase>:<path>` named in the premise; HEAD, the validation `base`, another branch or the bare word merge-base shows nothing, and with no `prBase` given a human decides), never on the reviewer's "pre-existing"; not a real problem: `reject`, no issue |
| 2 | inflated severity — the harm is unreachable or heals itself (a default requeue, only a metric) | judged on the merits, severity lowered |
| 3 | a repeat — the same finding under a new id, or decided in another PR | settled by the sift |
| 4 | a deliberate trade-off written in the project's docs or rules | `reject`, naming where it is written |
| 5 | not decidable from the code — a rollout step, an unverifiable version | `needs-decision`, not a fix |
| 6 | an optional nicety in tests or comments | planned apart from the defects |

## Not this PR's — an issue

A real class-1 finding is not fixed in this branch and not asked about: it goes to an issue on the
project's forge, filed by this loop without a question (the human closes what is not needed).
Search the open issues first (`gh issue list --state open --search "<title words> in:title,body"`);
one about the same concern → comment the finding there (`gh issue comment <n> --body …`), else
`gh issue create --title … --body …` (the workflow's `issues` carry both). Then record the
deferral in memory at once — `record-question`, `deferred: true`, links = the issue URL first, then
the PR thread — and draft the thread's reply with the issue link: like every reply, it is posted
only on the human's explicit OK (step 8). No `gh` or no forge → record the deferral, say in one
line that no issue was filed and why.

## Triage outcomes

Validate each finding against the code (pinned to the ref it was generated against), then:

| Verdict | Meaning | Where it goes |
|---|---|---|
| `accept` | real, in scope | into the plan |
| `reject` | wrong / not a real problem | ledger + drafted pushback + a decision in `memory` |
| `defer` | valid but out of scope now | ledger (stays deferred across runs) + an open question in `memory`; not this PR's → also an issue |
| `needs-decision` | valid but needs a product/spec call, **or** has no resolvable location | open question in `memory` for a product/spec call |
| `conflict` | contradicts another finding, or goes against a record in memory | surfaced for a human; never silently pick one |

**Locationless findings** (file- or PR-level comments) get an explicit lane: resolve a concrete
location during triage, else route to `needs-decision` — never drop them silently.

`reject` → `rejected` and `defer` → `deferred` are also written back to the **review ledger** so
the next re-review carries them forward (→ "Writing dispositions to the review ledger").

## Project memory — recall before, record after

The review ledger is per branch and machine-local; the *reason* a finding was dismissed is a fact
about the project that should outlive the branch. The `memory` skill keeps it (whatever backend
the project has; it prints `memory backend: …` once).

**Write a disposition the moment it is made — never ask whether to.** The author's reject,
justify or defer *is* the decision; recording it is bookkeeping, not a second question. Invoke the
`craft:memory` skill with the verb below, then print one line per write:
`memory backend: <X> — recorded <kind> <id> (<title>)`. No backend available (the skill says
`none`) → one line `memory: no backend available — <why>; not recorded` and carry on with the
loop; a refused or failed write is named the same way. Every record carries `kind`, `title` and
`scope` — the id is derived from them (the `memory` skill's rule; a review engine derives a missing
one itself). Only a **lesson** waits for the author's yes (below).

- **Before triage (step 0)** — `recall(<finding keywords>, <path>)` for every touched path. A
  matching **active** decision is known context: a finding it already answers is triaged with that
  reason cited (and its id), not re-litigated — unless the code the decision relied on has changed,
  in which case say so and supersede the decision instead of applying it. A matching **active
  question** on the finding's title means it was deferred before: cite it, and either keep it
  deferred or answer it (a decision that supersedes it).
- **No record for a row the sift set aside** — a ledger row with `sifted: true` gets neither
  `record-decision` nor `record-question`, whatever its verdict (`reject` or `defer`). A row set aside
  by a record (rejected or deferred before, under a project rule) is already answered by that record,
  and a new one at HEAD would renew the stale record's commit and blind the next sift's check that the
  scope changed since it. A row that repeats another finding of this batch is settled by the record
  written for the finding it repeats (its reason names that id); a record of its own would duplicate
  that one. Tell such rows apart by the field, never by the reason's wording. Recording one is right
  only when the human re-decides it.
- **On a disposition** — `record-decision` with title = the finding's title (for a gate tool's finding without toolRule, the title the report lists for its `file:line` under **Tool finding titles (verbatim)** — the one equal to the report line's text, or the only one listed there; when several are listed and none is equal, the report line's text, never a guess between them, and the finding then goes to the judge each round; when none is listed there (a PR thread, an older report), the review ledger row's `title` only when the ledger holds exactly one live gate-tool row without toolRule at that `file:line` (live: `disposition` other than `closed` — a `closed` row is a tombstone, not a row of a finding) — several there (two deadnix bindings on one line) is no source: never pick between them — else the report line's text, which then goes to the judge each round; any other finding's title as the report printed it; never from a refusal note, which clips titles), scope = its file path
  (the component, or `.`, for a locationless finding), body = the reason, author = who decided
  (the user, or the PR author whose reply it was), decidedBy = `"human"` only when a human made or
  confirmed the call (the user's own reject or justification, a PR-thread rejection by the PR author
  or a maintainer — `craft pr rejections` writes it so), `"agent"` for a validator's reject recorded
  without the human's word — only a `"human"` decision sets a High aside in the next review, commit = `git rev-parse HEAD` at triage, line =
  the finding's line, lens = the lens that raised it (the review ledger row's `source` / `sources` — the engine's lens names; the record's `lens` comes from the finding's lens, never from the normalized finding's `source`, which names only where it came from: `review`, `audit`, `adversarial-review`, `rust-audit` (a report of the retired Rust audit), `rust-reviewer`, `nix-review`, `report` or `github-pr`; or
  adversarial-review's `lens`; leave either out when the finding has none), toolRule = the gate
  tool's own rule name — a clippy lint, a semgrep rule id, a statix code — read, like the lens, from
  the review ledger row's `toolRule` (else from the report's brackets — only the part labelled `tool:`,
  as in `[MNT-001 · tool: W04]` or `[tool: W04]`; a bracket without `tool:` is a catalog ruleId, never a
  toolRule — or the PR comment's `craft-tool-rule` line), copied as it stands; a tool's finding
  matches a record outright only on the same toolRule; leave it out when none of these names one,
  never fill it from memory. A gate tool's finding without toolRule — deadnix and fmt always, any lint
  the review printed without a `tool:` rule — is told apart by its title alone: copy the title exactly
  as that source carries it, never reworded, since only the same title sets it aside when the judge
  gives no verdict (deadnix names the binding there)), links = PR / thread / commit. Triggered by triage `reject` and a finding kept but `justified` in the PR
  body — written right then, without asking. The PR-thread rejections `craft pr rejections` prints
  (→ pr-rejections.md) are written the same way, each as it is.
- **A stance is a project rule, not a decision** — when the reason for a reject is a stance of the
  whole project rather than "this is not a bug here" ("we do not support rollback", "a new API
  without consumers may break", "this crate is released on demand"), it covers every finding of
  its class, and a decision on one finding would not: `record-rule` with title = the stance as one
  statement, scope = the folder, component or `.` it holds for, body = why, author = who said it,
  links = where; `lens` only to narrow it to one lens's findings (e.g. `compat`). The rule needs
  the human's word that it is a stance — ask in words when the reason reads like one and they did
  not say so; without it, record the decision as above. The finding at hand still gets its
  decision; the next review lists the rest of the class under **Covered by project rules**.
- **A deferral is an open question, not a decision** — triage `defer` becomes `record-question`
  with title = the finding's title (from the same source as a decision's), scope = its file path, body = what would answer it (the event,
  the change or the call that would settle it), author = who deferred, commit = `git rev-parse
  HEAD` at triage, line, lens and toolRule = the finding's (as for a decision), links = the PR and the comment
  URL, and `deferred: true` — the field that makes
  the question a deferral (a question without it is context only and sets nothing aside) —
  written right then, without asking. The next review lists that finding under
  **Known and deferred** instead of raising it as new — until it turns Critical/High or its file
  changes. A deferral recorded earlier as a decision stays a decision; when a question is answered,
  the decision supersedes it.
- A `needs-decision` becomes `record-question` too (body = what decision is needed, from whom);
  when it is decided, the decision supersedes the question.
- **Recurring findings — a lesson only on the author's yes (step 0, after recall).** A finding that
  keeps coming back on different branches is a pattern, not a one-off. Read craft's run store for
  the touched paths:

  ```bash
  CRAFT_BIN="$(sh "<this skill's base directory>/../../integrations/shared/craft-cli.sh" --ensure --print-path)" || exit $?
  "$CRAFT_BIN" runs recurring --path <path> [--path <path> …]
  ```

  Getting the binary needs no Node; under Git Bash on Windows the script caches `craft.exe` (not
  observed on a Windows host). Only on native Windows
  without `sh`, fall back to `node "<this skill's base directory>/../../integrations/shared/craft-bin.mjs" ensure`
  for `CRAFT_BIN`.

  It prints one JSON object: `groups` of `{file, titles, branches, runs, severities, lastSeen}` —
  the same finding (same file, overlapping title) in the review ledgers of at least two different
  branches of this project; the same branch reviewed twice is not a recurrence, another project's
  runs never count, and only findings verified real and not already settled do — a row rejected as
  wrong, a refuted one, a justified or dismissed one, one a project rule covered, a deferred one (a known defect carried under
  an open question) and one no verifier confirmed (unverified or suspected) are left out (the `note`
  says so). `--store <dir>` reads another store (default `~/.craft/runs`), `--project
  <dir>` another checkout. Its `note` names every bound it reached (the newest 500 runs read, 20
  groups listed) — repeat that line, never present a cut list as whole. This command always emits
  JSON; `--json` is optional. Ties use UTF-16 code-unit order, independent of the machine's locale.
  Show each group (file, titles, branches, when last seen) and **ask the author, per group**,
  whether to record a lesson. Yes → `record-lesson` with scope = the file, title = the pattern in one
  line, body = the pattern and what avoids it (in the author's words), links = the runs or PRs.
  No answer or no → write nothing. No run store, or no group → say so in one line
  (`recurring findings: none — <the note>`) and continue. A non-zero exit is not "no group": the
  store exists but could not be read (a directory you cannot search, a path that is not a
  directory) — tell the human its stderr in one line (`recurring findings: not read — <stderr>`),
  never `none`, and continue.
- **Subagents** (fix only — triage is never theirs) lack the memory tools and never write memory:
  the launcher puts the matching records, verbatim with ids, and the plan's verdicts into each
  brief. Every disposition is written by the main session right after the triage workflow returns;
  a fixer that finds a planned fix wrong reports it back, and the main session re-decides and
  records it. Known limit, not a gap to route around.

## Fix the property, not the example (step 5)

A finding names one instance; the defect is the property that instance violates. Before patching,
find every place that property lives **by code structure** — the shape of the call, the field, the
guard — not by the name in the finding: a name match misses the wrapper under another name and
breaks on the next rename. Write the list down, then patch every entry. Fixing only the named place
lets the same property fail next door, in the spot the reviewer did not point at.

## When a fix is done (step 6)

The proof table in `rust-review` says how to prove *a* claim. These checks say when the fix
itself is finished. Each exists because a fix that passed the obvious check still shipped broken.

**Every facet, not the loudest one.** A bug with more than one observable effect — a panic *and*
silent corruption, two build profiles, two entry points, two callers — is not fixed until the case
for **each** is re-run green. A plausible, idiomatic, symmetric one-liner can silence the symptom
that fired first and leave the other alive: saturating arithmetic removes the panic while every
saturated value still collapses to the same bucket downstream, so the misresolution it caused
persists. Enumerate the facets from the finding before you accept the fix, and re-run all of them.

**Your own check, not the fixer's.** When a subagent or another author reports "fixed, tests pass",
that is a claim, not evidence — its test can construct the broken state differently from the real
entry point, or assert something subtly weaker than the contract. Verify against the fix as an
outsider would: exercise it through the real entry point, and re-run the full suite yourself. A
green suite written by whoever wrote the fix proves the two agree, not that the bug is gone.

**Sibling sweep.** Bugs travel in packs. Before closing, grep for the same pattern elsewhere — the
adjacent method, the other call site, the mirror path (`rust-review` → *The mirror walk*). A fix
can close the one reported instance and leave an identical sibling untouched, invisible to the one
case that was tested. Findings in the same file/pattern group can be swept together in one pass.

**Falsify per element.** A green test after the fix proves the tests agree with the fix, not that
they guard it. A fix touching N places is proven by breaking each place separately and seeing N
red tests, each naming the place it broke. One break per loop proves one element, not the loop. A
falsifier that stays green is not yet evidence the test is strong — it may be a weak falsifier
(the break still lands on the guarded side, or is caught for an unrelated reason); say which.

**Bounds the fix introduces.** Coverage built from past bugs cannot see limits the fix itself
adds — a limit, timeout, size, depth, retry count. For each one, write a case where it is reached,
built by the failure mechanism (a route that exits and comes back, not one that stays inside).
On exhaustion the code must refuse, not continue on the unfinished state: a bound that fails open
is not a bound.

Fixed-and-verified findings become `closed` in the review ledger (above); a sibling found during
the sweep is a **new** finding — give it its own stable id rather than folding it into the one
being closed, or the ledger will report a defect as resolved while an instance of it still ships.

## Stable id & the triage ledger

Every finding gets a **stable id** = `source::location::title`, plus `::thread_id` for a PR review
thread (a composite key — deterministic, readable). A **triage ledger** records the verdict +
reason for each finding keyed by stable id. This one mechanism gives: **idempotent re-runs**
(already-`reject`/`defer`/`needs-decision` findings aren't re-litigated), **re-review identity**
(tell "same finding" from "new" so "loop until green" measures progress, not churn), and
**deferred tracking** (deferred findings stay visible). Schema details → [schema.md](schema.md).

## Writing dispositions to the review ledger

Distinct from the triage ledger above: the **review ledger** is the `craft:review` workflow's per-run
record — `~/.craft/runs/<ts>-workflow-review.json`, keyed by `project + branch`, holding a `ledger`
array keyed by each finding's `fp`. The triage ledger (above) is *your* artifact keyed by
`stable_id`; the review ledger is the *engine's* artifact keyed by `fp` — do not conflate them.
The engine writes `disposition: 'open'` for everything it surfaces; the **human-sourced**
dispositions can only come from this fix loop. Record contract → [schema.md](schema.md).

After **Triage (step 3)** and again after **Verify (step 6)**, write dispositions back:

1. Find the newest `~/.craft/runs/<ts>-workflow-review.json` whose top-level `branch` matches the
   current branch. If none exists, skip — this is best-effort bookkeeping, never a fix-loop failure.
2. For each fix-loop finding, set its `disposition` in that record's `ledger` array
   (vocabulary `open | closed | rejected | justified | deferred`):
   - triage `reject` → `rejected`
   - triage `defer` → `deferred`
   - a fix that landed **and** was verified → `closed`
   - a finding kept (not fixed) but explicitly justified in the PR body → `justified`
   - triage `accept` (not yet fixed), `needs-decision`, `conflict` → leave `open`
   - a `sifted` row is **never** mapped by its own `reject`: no one judged it on the code.
     A repeat (`repeat_of` names its twin) takes its twin's disposition as the twin's row maps
     — `closed` when the twin's fix landed and was verified **and** reached the repeat's line too
     (else leave `open`), `deferred` when the twin is deferred, `rejected` only when the twin is
     rejected. Any other sifted `reject` (a record's answer) → leave `open`: the next review sets
     it aside again from the recalled record, and drops that once the record is withdrawn.
3. **Match** a fix-loop finding to a review-ledger entry by `fp` when the finding carries one;
   otherwise by `file` + `ruleId` + a title match. If no entry matches, skip that finding silently.
4. **Why:** this is exactly what lets the next round-aware re-review's *adjudicate track* **carry**
   dismissed (`rejected` / `justified`) findings forward instead of re-raising them, and treat
   `closed` ones as resolved (→ Re-review, step 7; the round-aware `craft:review` workflow).

## Parallelism via subagents

Where craft's fix loop fans out across subagents:

- **Gather (1)** — not a fan-out where the Workflow tool exists: the triage workflow reads `pr` and
  `report` itself, as OpenCode's `triage-findings` tool does; Codex's `craft:codex-triage` reads `report` only, the PR's
  threads fetched into it by the session. Only with no triage engine may sources go one subagent each.
- **Triage (2–4)** — not a fan-out of yours: the main session launches the `craft:triage-findings`
  workflow, which fans its own validators out (→ "Who triages").
- **Fix (5)** — the workflow's plan is grouped by file so **independent groups run concurrently**,
  one subagent per group, each briefed with its group's verdicts and recalled records; worktree isolation only when groups could touch shared files. Within a group, serial.
- **Re-review (7)** — not a fan-out of yours: the main session launches the review workflow, which
  fans its own lenses out.

## Rust wiring

Which agents to re-dispatch, the fix-to-skill routing, and the "what proves what" proof table → [rust.md](rust.md).

## Doubtful findings a review held back

A review run with `comment` posts only defects; its **Doubtful — for the reviewer, not posted**
list goes to the human, who chooses for each: ask the author, post it as a defect, or do not post
it. A chosen one is posted only through `craft review post`, with the marker; a "do not post" is
written to memory at once (a decision, or a project rule when the reason is a stance); the author's
answer on a question thread is read by the thread rules → [doubtful.md](doubtful.md).

A finding listed under **Contradicts project memory** goes against an active decision or project rule:
it is a defect, never a doubt — unless its line is marked `not confirmed`: then it is a doubt to check
(verify it before fixing), and in `review` with `comment` it is also listed under Doubtful, the record
named first. Fix it, or — on the human's word — supersede the record it breaks; do not
reject it on the record's own authority.

## The author's rejections on the PR

Before the loop works the findings, what was already rejected on the PR — a reply that opens with
"not a bug" / "by design" / "won't fix" … — is recorded as decisions with the author, the comment
URL and the commit, without asking. That holds for a craft finding's thread and for any other
reviewer's — a person's remark or their own tool's — so the same remark in the next PR is sifted
out. Conservative: only when that explicit reply is the last word, from an owner, member or
collaborator of the repository — or, in a craft finding's thread only, from the PR author; in
another reviewer's thread a PR author without that association never settles the remark. A thread
resolved without a reply is never a rejection.
The rule and the command → [pr-rejections.md](pr-rejections.md).

## Closing the loop on GitHub

Reading PR threads, and drafting/posting/resolving replies (only after explicit user OK) → [github.md](github.md).

## Boundaries

- *How* to fix a specific problem → the topic rubrics (`rust-review/errors.md`, `rust-review/concurrency.md`,
  `rust-security`, …) and the language's ownership, borrowing, and domain conventions.
- *How* to write the missing test → `rust-review/testing.md`.
- Findings needing product/spec input → product/spec decision (open question in `memory`).
- This skill does **not** rewrite for the reviewer and does **not** duplicate the `rust-review`
  rubric or its proof table — it cites them.
