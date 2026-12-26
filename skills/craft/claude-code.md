---
name: craft
description: >-
  craft's entry — where each kind of review work goes in this session: the skill, engine or tool that runs it, and what to do where there is none. Load it before the first tool call whenever a request is about a review of a diff, a branch or a PR, review findings or PR comments (triage, fixes, replies), an audit of a whole project, the reviewer profile, project memory of review decisions, or a retro of craft's reviews, and follow the route it names. Triggers: review this branch, is this mergeable, address review comments, fix the findings, triage findings, audit the project, set up my review profile, review retro.
---

# craft — where the work goes in Claude Code

Load the skill the table names with the Skill tool before your first other tool call on the
request; reading the PR with `gh` first does not replace it. craft's engines are workflows: they
run with the Workflow tool, which only the main session has — launch them here, never hand them to
a subagent.

| The work | Where it goes |
|---|---|
| A review of a diff, a branch or a PR, in any language | the `craft:review` workflow — Rust, Nix and SQL under their profiles, other source under its general lenses, in one run. The rubric alone, without the engine: `craft:rust-review`, `craft:nix-review`, `craft:sql-review` |
| Review findings or PR comments — triage, fixes, replies | `craft:addressing-findings`, which recalls memory, launches the triage, has the fixes made and re-reviews the fix commits before any reply |
| A re-review of fix commits | step 7 of `craft:addressing-findings`: it checks for a merge since the reviewed commit before the light run |
| Triage of findings into a fix plan | the `craft:triage-findings` workflow, launched here as `craft:addressing-findings` says ("Who triages") |
| An audit of a whole project as it stands | the `craft:audit` workflow; load the `craft:audit` skill first for its arguments and how to read its report |
| The reviewer profile — integration points, CI map, lenses | `craft:review-init` |
| Project memory — decisions, rules, open questions, lessons | `craft:memory` |
| A retro of craft's reviews in this repository | `craft:retro` |

## The review's arguments

The `craft:review` workflow takes these, all optional; the binary refuses any other, a start
argument beside `run`, or a value it cannot use, before anything runs. The triage's arguments are
in `craft:addressing-findings` ("Who triages"), the audit's in the `craft:audit` skill; every
workflow also takes `craftBin` and `craftRoot`, the absolute paths of a local craft build and
plugin root, for working on craft itself.

| Argument | What it does |
|---|---|
| `repo` | The absolute path of the checkout to review; default this session's. |
| `base` | Where the diff starts; default its merge-base with origin's default branch. |
| `depth` | `full` (default) or `light`, the default of a `delta` round: the diff-scoped lenses, one round, Medium and above verified. A `full` run after a `light` one reads the whole diff even with nothing new. |
| `fresh` | `true` starts a new chain of rounds, and its report names the open findings of the branch's newest review it did not carry — unless it is a `delta` whose `base` is the head of any non-restart review round of this branch on `HEAD`'s history, which continues the chain from its newest round instead (reading from `base` when it is an earlier round's). Without `fresh` a run builds on the branch's newest earlier review: it reads only the commits since that review's head and judges again each finding it left open that those commits could have touched; the others stay open and count in the verdict. After a rebase that only moved that review's commits — the same changes in the same places, first on the branch and in the same order — it builds on that review still: it reads only the commits after them, judges every open finding again, gives at most Warning on that reading, and its report names the rebase; with nothing after them it starts no lens, unless it asks for more than the branch's reviews gave (`full` after `light`, more lenses), when it reads the whole diff; any other rewrite starts a new chain, and the reason names what differed. After a review that ended INCOMPLETE it reads that review's whole range and judges again every finding it left open, but a lens that review finished reads only its files changed since, or is not sent when none did; the report names each, and such a run gives at most Warning. Every lens reads the whole range again when that review was stopped, read uncommitted changes, or read less closely or otherwise than this run asks. With nothing new since that head, and nothing asked that the branch's reviews did not cover (base, depth, lenses, a gate that answered) or had otherwise (the reviewer's profile, craft's version, `priorDecisions`, the untracked files beside it), no finding that review left open with no judgement that stands (its adjudicator gave no valid answer or could not tell, or no red team verified the lower severity it gave), and since that review started no run of the branch on that commit ended by a red gate and no other review of it finished there, it starts no agent and gives that review's verdict, at most Warning: it read nothing, so where that review approved it says Warning and names that Approve. The next round still builds on that review; `fresh` reads the whole diff again and may approve. A review that could not get an integration point's source, or an answer of a code graph that is there now, does not count: each repeat reads again until one does. |
| `delta` | `true`: only the fix commits since `base`, an earlier review's commit; a clean round over them is Warning, never Approve, and so is one with no commit since an approved review's head. |
| `fullEvery` | Every N-th round reads the whole diff again; `0` never; default 3. With N of 2 or more, after a round that finished and with commits since its head, that re-read runs at light depth whatever `depth` asks; with nothing new, or nothing but a rebase, it waits for a round with something new (`fresh` above says when such a run starts no agent). `1` always reads the whole diff, at the depth asked, and still judges the open findings. The depth asked also stands after an unfinished round, over uncommitted edits alone, and for a `delta` with its own `base` when origin has no default branch, which then reads only the fix commits. |
| `path` | Only the change under this directory or file. |
| `gate` | `false` runs no mechanical gate. The gate builds and runs the branch's code here — clippy with its build scripts, `nix flake check`, cargo-mutants on the tests —, so turn it off for code you do not trust. |
| `gateOnly` | `true`: the gate alone, no lens and no run; beside it only `repo`, `base`, `craftBin`, `craftRoot` and `_via`. |
| `gateFrom` | The absolute directory a `gateOnly` run named: its gate is taken instead of running one; refused beside `gate: false`. |
| `strict` | `true`: a confirmed maintainability finding at Medium or above blocks. |
| `allLenses` | `true`: every lens runs, whatever the reviewer's profile turns off (`craft:review-init`). |
| `optional` | `true`, `all` or a list of lens ids: the optional lenses (the Rust api-idioms and api-boundary, every profile's design). |
| `unitScope` | `true`, experimental: each lens confined to a batch of the Cargo crates the change touches, the seams between them judged after. |
| `extraLenses` | Object argument only: the repository's own reviewing agents to run as extra lenses; `false` or `[]` none. Absent, a light run finds them under `.claude/agents`. |
| `priorDecisions` | Object argument only, a list of memory records added to those the run recalls itself (`craft:memory`). |
| `_recalled`, `_recallDegraded` | `true`: the launcher recalled memory itself and passes it as `priorDecisions`, and the run recalls none; the second names in one line why that recall may be partial. |
| `comment` | `true`: post the defects on the branch's PR when the run finishes; the doubtful ones stay in the report for the human (`craft:addressing-findings`). Never post findings by hand. Beside `run` (a finished run): publish that run's findings after the fact. |
| `pr` | The PR under review. A checkout that does not hold its head reviews it in a worktree of its own under `~/.craft/worktrees`; the gate runs the PR's code there. Beside `run`, only with `comment`. |
| `run` | The absolute path of a run directory, alone: go on with a run the usage limit stopped or that was interrupted, or file again the record of a finished run whose record did not land. |
| `_via` | Set by a parent engine: the run is filed under it and builds on no earlier round. |

The answer is a `## Verdict` block with the verdict line and the report's path — read the report —,
the usage-limit stop and how to resume it when there was one, the report's memory part and a
`## Findings` list. A run that ran weaker than asked says so on its Degraded line.

## Handing work to subagents

Triage, memory writes, filed issues and the re-review stay in this session. Only two kinds of work
go to a subagent, each with its line pasted verbatim into the brief:

- a fixer, once the triage has returned and its dispositions are recorded, with its file group of
  the plan: "Fix only: patch this file group of the triage plan, its verdicts as given; before your
  first tool call, load the craft:addressing-findings skill with the Skill tool for how to fix and
  verify (its steps 5 and 6); report each planned fix you find wrong, with its reason, in your
  result; never re-triage and never write memory: your launcher decides and records it."
- a reviewer agent: "Review only: report findings only, change no code and record nothing; return
  each finding with its severity and file:line." The fix loop stays here.

## Beside the repository's own reviewer

When you dispatch a reviewer agent this repository defines, it and the repository's rules stand,
and the same diff range also goes through the `craft:review` workflow here — at once, in parallel
when the reviewer runs in the background: `{ base: <the same base>, fullEvery: 0 }` at full depth
for the branch's first craft round; once the branch has one, the fix commits since an earlier review
go as a chained delta, `{ base: <that review's commit>, delta: true, fullEvery: 0, depth: 'light' }`
with no `fresh`, so the run judges again the findings the earlier round left open that the fixes could have touched, keeps the others open, and a clean one
does not approve (step 7 of `craft:addressing-findings` first checks for a merge since that review); and `repo: "<absolute path>"` when the branch lives in another checkout or
worktree than this session's directory. When both are back, fold the engine's findings into the
reviewer's verdict under the repository's rules: a Medium-or-higher finding from either side stays
open until it is closed. Once the run has ended, fold its cost into its records as
`craft:addressing-findings` says (`runs enrich-cost`, best-effort).

## A role's cycle

In a repository that declares its own roles or work rules, they win on every step they cover. The
role that develops runs its cycle with craft: recall project memory (`craft:memory`) before the
work; before a PR, craft's review, its findings worked with `craft:addressing-findings` until no
Medium-or-higher finding is open, then one full review, which the repository's own final review
runs beside and never replaces. Only the main session can run craft's workflows (a session started
with `--agent` counts if its tools allow Workflow); a role running as a subagent hands the review
loop back to the main session.
