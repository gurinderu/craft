# The `craft` command line

The reference for running the `craft` binary yourself. Installing craft and running the first review are in the
[README](https://github.com/gurinderu/craft/blob/main/README.md); each host's own route is in its
`integrations/<host>/README.md`; the run records and task ledger the commands read are described in
[observability.md](https://github.com/gurinderu/craft/blob/main/docs/observability.md).

## The binary

A host's plugin downloads the binary of its own version on first use into `~/.craft/bin/<version>/` (with `curl` or
`wget`); `~/.craft/current` links to the newest one run here (not on Windows). `CRAFT_BIN=<path>` runs a local build.

Run by hand, `craft review|triage|audit run` takes craft's agents and skills from a plugin that holds the review's
skills (`skills/review-rules/SKILL.md`): one above the binary when there is one (a checkout's build); with
`--backend opencode`, next from OpenCode's own cached copy of craft's package of the binary's version
(`$XDG_CACHE_HOME/opencode`, else `~/.cache/opencode`) — one OpenCode fetched from craft's own repository at that
release's tag and still keeps, every file of which you own and no other user can write (a group's write bit counts only
for your own private group) — since OpenCode lets craft's agents read the skills only there, and says on stderr why it
passed a copy over; then from Claude Code's installed copy of its own version. Otherwise name the plugin with
`--craft-root <dir>` (an installed plugin's directory or a craft checkout) or `CRAFT_ROOT`. On OpenCode 2.x, a root
whose skills `rust-reviewer` may not read moves that agent's tasks to `review-task`, and the run says so on stderr. A
continuation (`--run`) uses the root its run saved unless named another; when that one is gone or holds none of the
review's skills, it takes one as above and its report notes it. Every run says on stderr which root it uses. The line a
run prints to continue it — in its answer and its report — names the command that last ran it with its `--models`,
`--thinking`, `--host-bin`, `--concurrency` and `--no-preflight`, so it works copied as is.

For Google Antigravity CLI, `craft review|triage|audit run --backend agy` accepts `--models` (slugs from
`agy models`), `--host-bin` and `--concurrency`, defaulting from `CRAFT_AGY_MODELS`, `CRAFT_AGY_BIN` and
`CRAFT_AGY_CONCURRENCY`. Use the [installed wrapper](../integrations/agy/README.md) to select its rubrics
or set `CRAFT_ROOT` to the installed plugin's `craft/` directory. Each attempt sends one user event via
stdin, with a temporary schema file. A successful process must supply a successful result with an object
in `structured_output`; a tool error (other than a recovered missing-path `TOOL_ERROR` on `read_file`,
`view_file` or `list_dir`) or an approval or denial notice leaves the attempt unanswered.

## Rounds of one branch

A review of a branch builds on the branch's newest earlier round whose head is on `HEAD`'s history: its lenses
read the commits since that round's head, and the findings that round left open are judged again where those
commits could have touched them. A finding whose file changed is judged at once, a merged trunk's change and an
uncommitted edit included. When two or more others were checked and stand in files that did not change, one cheap
agent reads the change and names the ones it could have touched; only a finding it plainly calls untouched goes
without a judge. That one stays open as it was, counts in the verdict, and is named in the report and the record
(`reReview.untouched`); a later round that touches it, or reads the whole diff, judges it again. Any doubt — no clear
answer, a change or a finding too long to show whole, a finding its last judge could not settle — sends the findings
to their judges. So does every round the change shown may not tell the whole of: one whose change leaves out what a
merged trunk brought (below), one that moves a submodule, one beside a file git neither tracks nor ignores, one started
below the repository's top, and one after a round that ended INCOMPLETE, read uncommitted edits, had other untracked
files beside it, or does not say what it covered. Uncommitted edits, or a change of the untracked files between rounds,
keep every later round judging all of its open findings, until a round with no uncommitted edits reads the whole diff;
an INCOMPLETE round, or one that does not say what it covered, does so only for the round after it. Every
`--full-every`-th round (default 3) reads the whole diff again instead, and judges every open finding. With `--full-every` of 2 or more, after a
round that finished and with commits since its head, that re-read runs at light depth whatever `--depth` asks, and
when full depth was asked its report and record (`reReview.lightened`) say so. Otherwise the round keeps the depth
asked: with `--full-every 1`, after an unfinished round, over uncommitted edits alone, or with a `--delta` that has
its own `--base` when origin has no default branch to read the whole branch from, which then reads only the fix
commits.

A run with nothing new since that round starts no agent and gives that round's verdict, but at most Warning: it read
nothing, so where that round approved it says Warning, names that Approve and says why, and a Warning or a Block stays
as it was. That round's findings and its own record stay as it left them, and the run files no round of its own, so
the next fix round and the next repeat build on that round and its Approve; `--fresh` reads the whole diff again and
may approve. It does so only when all of this holds:

- that round's run came to its end, and `HEAD` is the very commit it read, with no uncommitted change now, nor at
  that round's start or when it was filed, and beside it the same untracked files and the same tracked ones git is
  told not to watch (`--skip-worktree`, `--assume-unchanged`); a round over fix commits read beside other such files
  than the round before it vouches for neither, and nor does any beside an untracked repository, which git names by
  its directory alone. The tree is compared at those moments only: an edit made and undone in between, while the
  round's lenses read, is not seen. Nor may an edit inside a submodule be: one its `submodule.<name>.ignore` hides, or
  an untracked file in it;
- the branch's rounds read from at least as far back as this run's base, and none left out commits of the trunk
  that this run's base takes in (a delta across a merge does, see below);
- each of those rounds read as closely as this run asks: full depth (which a round the period
  ran light did not), `--strict`, `--all-lenses`, unit mode, the extra and optional lenses named, the gate (red or
  green: one that could not establish some part of the change does not count) and the mutants (cut short or sampled,
  only up to the same budget; none tested where the change has a crate, not at all). A light run asked with
  `--extra-lenses off`, or after a full round, does not discover the repository's own reviewers, which such a round
  did not run either;
- each of them had the source of every integration point the reviewer's profile names, and an answer of the code graph
  where there was something to ask it and there is one to ask now: one the profile records as answering, indexed yet
  or not, or, when it records none, the program a review looks for itself. One that could not fetch a source, or could
  not read the profile, does not count, nor do the fix rounds built on it, nor one whose graph was not ready, failed a
  question or was not there yet; so while a source or the graph stays out of reach every repeat reads the whole diff
  again, until a round gets it. With no graph on the machine nothing is asked of a round. What the graph leaves out of
  every answer on this commit (a file it does not index, a path no question can hold, callers past its row limits)
  makes no difference: that round's report names it. Nor does what its time budget cut, once that answer is kept for
  this commit, as later runs then take it and do not ask again. A round whose answer was cut and not kept does not
  count: it had to index the commit itself or waited for another review's index, the index names no commit or another
  one, or the answer could not be stored. Not compared: an answer cut on an earlier commit and kept for that one still
  counts after a fix round, and one kept for this commit counts after it expired (30 days), the graph's program was
  replaced, or in another checkout, though a fresh reading would ask again and may get more;
- each of them read by the same means: the reviewer's profile's choice of lenses, project properties, integration
  points and code graph, `--lens-agents`, the host, the models named to it (`--models`, `--thinking` or their
  variables; a host left to its own model is not asked which that is, so after changing it, or the models of a Claude
  Code session, `--fresh` reads again), the version and copy of craft, `--no-recall`, `--recall-degraded`;
  a round stopped and resumed counts as read by others, but one another host went on with by plain `submit`s, with no
  stop and no `--resume`, is not told apart;
- each of them was given the same `--prior-decisions`: a record added, edited or withdrawn is a difference, one a round
  recalled for itself is not;
- no finding was edited in that round's link since;
- that round left no open finding with no judgement that stands: one whose adjudicator gave no valid answer or could not
  tell, or whose lower severity no red team verified, is judged again on every repeat until a judgement stands;
- the gate handed to this run (`--gate-from`), when there is one, is green: a red one ends the run in Block, as it does
  under `--fresh`, and one that cannot be used, or could not establish some part of the change, makes it read again;
- no run of the branch on this commit was ended by a red gate since that round started, whatever `--path` it had and
  even inside another workflow (`--nested`) or with the commit checked out by no branch; one whose state cannot be
  read, or is of another format, counts when it may be such a run; one whose gate is still going has filed nothing
  yet, so it is not seen, and a red gate it ends on later counts only for the runs after it. Nor is a gate run alone
  (`craft review gate`) seen: its result names neither the repository nor the branch, so hand it over with
  `--gate-from`;
- no other round of the branch filed its outcome on this commit since that round started, whatever its verdict and
  whatever `--path` either had: one begun earlier and finished later, or stopped and resumed since, may have found
  what that round did not. One whose link cannot be read counts when it may be such a round. So does a run that
  finished on this commit and files no round, inside another workflow (`--nested`) or with the commit checked out by
  no branch: its own state is read, and one of another named branch or of another repository does not count. Each such
  run costs one re-read, not one on every repeat; a re-read is such a round to the others in turn, so rounds over two
  paths repeated by turns on one commit each read again. A round still going has filed nothing yet, so it is not seen,
  and counts only for the runs after it files; one that files no round and was stopped before its end is not seen
  either.

Otherwise the run reads the whole diff again, at the depth asked, and its report says which of these failed. This
holds on the round a `--full-every` of 2 or more falls on too: its re-read waits for a round with something new.
`--full-every 1` always reads the whole diff, at the depth asked, and still judges the open findings. Records added to
the project's memory since that round, or withdrawn from it, make no difference to a run that starts no agent.

A re-review of fix commits is `--base <the last reviewed commit> --delta --full-every 0 --depth light`, with no
`--fresh`.
`--fresh` starts a new chain — unless it comes with `--delta` and the base is the head of a round of the branch:
then the run continues the branch's chain from its newest round, reading from that base, and its report says so. A run that does start a new chain names, in
its report's Re-review section and its record's `reReview.notCarried`, the open findings of the newest round it
did not carry, those at Medium and above by title and file. So does a run, `--fresh` or not, whose branch has no earlier
round on `HEAD`'s history but one off it — the branch was rebased, force-pushed or its name reused, or `HEAD` is checked out
behind that round's head — unless a rebase only moved the commits that round read (below): it names that round's open findings, which it neither judged nor carries, and a run not started
`--fresh` says in its reason that the round's head is not on `HEAD`'s history. Names no finished round has given yet are kept
for the next run: a run that stops INCOMPLETE keeps them in its round link, and a `--fresh` run its red gate ended, which judged
nothing, keeps every name it held in the restart marker it leaves. The next run names them again, judging none — also a
`--fresh --delta` run that joins an older round past that marker. Past a marker a run names, before what the marker kept, the rounds left off `HEAD`'s
history that finished after the red run had started. A report names each round once, with what that round's own record holds
open then, or what was kept of it when that record is gone or of another commit; it does not leave a round out because an earlier run named or
judged it, only when this run judges it. A run that builds on an older round still on `HEAD`'s history, or a `--fresh` run that
sets such a round aside, does not mention a newer round left off it; a restart marker is no such round.

A rebase alone does not lose the chain. A run not started `--fresh` whose branch has no round on `HEAD`'s history builds
on the newest one off it when the rebase only moved the commits that round had read: each stands again, in the same
order, as the first commits of the branch, making the very same patch (`git patch-id --verbatim`; its message may
differ) and the very tree git makes by replaying the old commit there, since a patch id does not say where in its file a
hunk stands. Its lenses then read only the commits after the last of them, every open finding is judged again, and a finding
its author dismissed is checked against the commit the old round really read, so what the new base changed counts as
changed; when that check gets no answer, the next round judges the finding. With nothing after the rebase no lens runs and no gate either, and the verdict is at most Warning (nothing to
review): the old round's verdict is never inherited. Such a run reads the whole diff instead, and says why, when it asks
for a closer reading than the branch's rounds gave: full depth after a light round, `--strict`, `--all-lenses`, unit
mode, an extra or optional lens they did not run, or another choice of lenses in the reviewer's profile. A
round that ends before its scouts, with nothing after the rebase or nothing a lens reads, recalls no memory record
either, so a finding a project rule covered stays covered while its file is unchanged, also when `--prior-decisions`
came to add to the recall, as it does under `--no-recall` with no list, with one that cannot be read, or with
`--recall-degraded`; only a list passed as the whole recall (`--no-recall --prior-decisions`) that no longer holds the
rule lets the cover go. A round that goes on to its lenses always settles covers by the records it has: under
`--no-recall` with no list there are none, so every cover goes and its finding counts again. No lens reads what the new base changed around the branch's
commits, so a round that reads only what came after them gives at most Warning; a whole reading (`--fresh`, or a
`--full-every` re-read) closes that. A re-read of a `--full-every` of 2 or more that falls on a round with nothing after
the rebase is owed to the branch's next round with something new, whatever that round's number, and stays owed until a
round has read the whole diff to its end; a run asked with `--full-every 0` does not do it and leaves it owed. The report says the
chain was carried over a rebase and from which commit, and the record's `reReview.rebased` holds that commit (`from`), the one that took its
place (`to`) and where the branch now leaves its base (`onto`). `--delta --base <the last reviewed commit>` is carried
the same way, reading from the commit that took its place, but only for a branch that leaves origin's default branch: such
a run is given no other base, so over another branch it takes that branch's commits for the first of its own and starts a
new chain (run without `--delta`, with `--base <that branch>`, it can carry the chain if the reviewed commits were only moved). The run starts a new chain, as above, and its reason names
what was not met, when a commit was inserted before the reviewed ones or among them, or one of them was dropped,
squashed, reordered or edited, a changed space or a line moved to another place in its file included; when a merge stands in the old commits or the branch's new ones;
when the old head is gone from the repository; when that round ended INCOMPLETE, or a round of its chain read uncommitted
changes; when a reviewed commit is empty, or its patch holds a NUL byte git reads as text; when git
cannot replay a reviewed commit cleanly, or at all (a git before 2.40 cannot); when a `--fresh` run its red
gate ended had set the chain aside; or when git fails. With `--delta --base <the last reviewed commit>` such a run
reads from the last commit that one and the branch still share, and is refused when that is where the branch leaves the
trunk, or before it: none of the reviewed commits stands on the branch then. The refusal names what was not met too.

A delta round lists the earlier findings still
standing in files it did not read. A run that stops INCOMPLETE leaves its round link with what it has, in a format a craft that predates it skips (it
builds on an older round instead): the next
round builds on it, judges again every finding it carried and every finding its own lenses had found, and reads
from where its lenses started — but for the lenses that round finished (see below). A `--fresh` run that stops so past a round still on `HEAD`'s history carries
that round's open findings, so the next round judges them rather than lose them; on a rewritten branch, where that round
is off the history, it keeps them only by name, and the next round names them again without judging them.

After a round that ended INCOMPLETE, a lens that round finished reads only its files changed since that round's
head, one restored to its base or deleted since among them, and is not sent at all when none changed; under unit mode, the same holds for each slice of a lens. A lens that
gave no answer, did not finish its read or was not planned then reads the whole range. So does the security lens and
each profile's safety lens in every round: neither is ever narrowed. Over several INCOMPLETE rounds
each lens starts at the last commit it was read through. When some lens is narrowed so, a finding that round's
verifiers never judged goes to this round's verifiers, if one of its severity is verified at this run's depth and its
author has not rejected, justified or deferred it since. The report names the lenses not sent, those that read only what changed since, and those that read
the whole range, each with why. Such a round gives at most Warning, since not every lens read the whole change in it;
Block and INCOMPLETE stand, and the next round builds on it as on any finished one, at the weakest depth of the rounds
it leaned on. Its record says `lensScope: "delta"`, so it does not count as a full review of its head.

Every lens reads the whole range again, and the report says why, when:

- that round was stopped (its run can be resumed instead), or was filed by a version that does not say what each lens
  read;
- that round, or one it leaned on, was stopped, resumed and then ended INCOMPLETE;
- it read uncommitted changes or a delta across a merge of the trunk, or its tree moved while it ran;
- this run reads a delta across a merge of the trunk (below), or its tree moved before its lenses were sent;
- that round or this run was started from a directory below the repository's top;
- it refuted a finding on a panel some of whose votes could not be read, or left a question between units unanswered;
- this run asks more or otherwise than that round read: its depth, strict mode, choice of lenses, integration points,
  code graph, project properties, host, models, agent budget (`--lens-agents`), craft's version, whether it recalls
  the project's memory (`--no-recall`, `--recall-degraded`), the memory records given to it, or the untracked files
  beside it;
- `--fresh` was asked, a `--full-every` re-read is due (always with `--full-every 1`), or a release is reviewed.

One lens reads the whole range when what it read does not reach back to this run's base, is not on `HEAD`'s history,
or leaves out a file of its part, when the repository's rules changed since, or when a file of its part is not the
same where this run's range starts as where that reading started: a merge of the trunk changed it, and the branch may
have dropped the trunk's side. The path a file of its part was renamed from counts as such a file too; the lens also
reads the whole range when that path changed since, as the first rename of a file present where the range starts, or its
undoing, does, or when the file is no longer the rename it was read as. A rename nothing changed under since does not
send a lens again; the first rename of a file the branch itself added is sent as what changed since.

## A delta after merging the trunk

A delta round (`--delta --base <the last reviewed commit>`, or a re-review's fix commits) whose range holds a merge
of `origin/main` — a merged parent origin's default branch holds; a branch of the branch's own stays in the delta —
is read from a synthetic base: the reviewed commit with the last merged parent merged in by
`git merge-tree --write-tree`, so the round judges only the branch's own change. A conflict in that merge stays at
the synthetic base with its markers, so the branch's resolution is reviewed. A file both the branch and the merged
side changed is a seam: its lenses read the merged side's change as context only. The report's "Delta base" line
names the synthetic commit, the conflicted files and the seams. A git before 2.38 cannot make it: the round then
reads the whole delta, main's commits included, and the report says so. A delta whose only change is a clean merge
ends at Warning (nothing to review): no lens ran, and it is no approval.

`craft review delta-base --base <commit> [--cwd <dir>]` prints where such a delta starts, as one JSON object
(`base`, `reviewed`, `seams` with the command showing each seam's merged change, and across a merge `merge`,
`parent` and `keep` or `fallback`), so another reviewer reads the same diff:
`git diff "$(craft review delta-base --base <commit> | jq -r .base)" HEAD`. Its `base` is where the lenses start:
the synthetic commit, or else where `<commit>` and `HEAD` meet (`git merge-base`), which after a rebase is not
`<commit>` itself; `reviewed` is `<commit>` as given. It reads no round, so it does not know of a chain carried over a
rebase: there the lenses start at the commit the report names (`reReview.rebased.to`). It reads the checkout it runs in, so run it in the checkout
being judged, or name that checkout with `--cwd`. The synthetic commit is kept under
`refs/craft/delta/<sha>`; a run keeps its own again at each step (making it again if it is gone), and a later write
lets go of such a ref once it is a week old.

## Concurrency and provider limits

`--concurrency` (4 by default) is a ceiling, not a promise:

- **Request rate** (a 429, "too many requests", a rate limit): the run holds that model's next task back — a backoff
  from one second to a minute, or longer when the provider asks: its wait, cut to two minutes, plus up to a quarter
  more, so at most about two and a half minutes — and halves the tasks it keeps in flight for that model, never below
  one; after a run of accepted tasks it adds one back. Each task gets three free asks per round; past them a refused
  task fails as any other does. At one task at a time, eight refusals in a row or ten minutes of holds stop the run
  INCOMPLETE, to continue later. Each change is a progress line (`⏬`, `⏳`, `⏫`).
- **Usage limit, balance or quota** (a 402, `insufficient_quota`, "Insufficient Balance", Codex's `ERROR: Quota
  exceeded.`, OpenCode's account caps and spend limits): the run stops at once, INCOMPLETE with the cause named, to
  continue once the limit resets or the account is paid. A quota message on a 429 that asks for a wait is paced as a
  request-rate refusal instead.
- **Any other host error** for a task that gave no answer is named in that task's failure and the report (`no answer
  came back; its host reported: <line>`), and the task is retried. The sign is read only from what the host itself
  reported, never from the agent's text or a tool's output.

## The model preflight

Before the first task of each model a `review|triage|audit run` uses — each model `--models` maps a task's tier to,
or the host's own when it maps none — the run asks that model for one word, once, through the same host the tasks run
in, with the model and thinking level its tasks are sent: `codex exec`, `agy` and `pi -p` as the tasks run, `opencode run`
on craft's light `review-task` agent, and with `--delegate` a child session of the delegating OpenCode. A round's
models are asked at once, each within two minutes, so a provider that hangs costs one wait, not one per model. A
progress line says what came of each:

- **Refused** — only a clear refusal: a missing login; a 4xx the provider answered, typed or not (but 408, 409, 425,
  429 and 499); with no status, OpenCode's `provider.no-route` (a model it has no route to) or
  `provider.invalid-request` (a price cap among them); the host's own line saying the model is not found or not
  supported. Never on a proxy's page: a body that opens with markup, `<` (Cloudflare's challenge, a gateway's 404) — OpenCode 2.4.3
  keeps it only under the error's body, and the OpenCode plugin marks it `page` on a delegated child — is no word of
  the provider on the model, whatever status or type it carries. A document whose root is `<error>` is read as the
  provider's own answer on OpenCode, its delegated child, Codex and Pi — on Pi not when a comment before the root names
  `<html>` or `<!doctype>`. agy's transport drops a complete markup answer as a page. The run stops there, INCOMPLETE,
  with nothing dispatched; its answer — and a review's record — names the model and the provider's reason
  (`preflight: <model> was refused before any task ran: <reason>`). Choose another model with `--models` and
  continue the run, or start again. OpenCode also says `provider.no-route` when it could not install the provider's
  package, which a rerun may cure; the preflight cannot tell that apart from a model with no route.
- **Balance, quota or usage limit**: the run stops as on that limit (above), with no task dispatched.
- **Request rate**: not a refusal of the model; the run goes on and its pace handles the rate.
- **The delegating OpenCode stopped answering** (`--delegate`): the run stops at start, saying so; no model is named
  refused.
- **Cannot tell** — anything else: a lost connection, a 5xx or overload, an abort, no reply within two minutes, or
  words that name no refusal. The run goes on, and the report carries a degraded note that the model went unchecked.

`--no-preflight` dispatches the tasks without it, and the line to continue such a run carries it. A continuation
(`--run`) without it checks its models again. What a probe spends — one word's reply — is not kept in the run's task
ledger or its cost.

## The repository profile: `craft init`

`craft init` (the `craft:review-init` skill) writes your own profile of a repository to
`~/.craft/projects/<id>/review.toml`, never committed: the external systems your code talks to with the version you
deploy, which CI check runs what, and the lenses held or turned off.

- **Mutants.** On a Rust change whose gate passed, with `cargo mutants` installed, the review runs each changed line's
  mutants against the unit tests of its package (not integration tests), beside the lens rounds, for up to 10
  minutes; when they do not all fit, a sample is tested and the report says how many. When the lens rounds end
  first, the review waits for the mutants until they end or that budget is spent — `craft review run` says so
  (phase `mutants`) and a Ctrl-C stops them; under Claude Code one submit waits at most five minutes of it. The report
  says when the budget, not the wait, cut them short. Ask `craft:review-init` to turn
  them off or give them a budget: it writes only the `[mutants]` section. Do not run `craft init --write --mutants off`
  alone — a write rebuilds the whole profile from its flags and drops the rest.
- **Allowed lenses.** `craft init --write --allow-current` writes every lens the review runs on the repository today as
  the `[allowed]` list; delete a line to turn that lens off. A later release's new lenses and the repository's new
  reviewers are named in the report and cut until `craft init` writes the list again. Like any `--write`, it rebuilds
  the whole profile: the integration points, the CI map, the held lenses, `[mutants]` and `[project]` become only what
  its flags name. To keep them, run `craft init --propose` first and pass each back beside `--allow-current` — every
  integration point `{name, repo, ref}` as `--point <name>=<repo>@<ref>`, each `ci` entry without `unusable` as
  `--ci '<entry JSON>'` (one marked `unusable` is never passed back — the write may refuse it: drop or replace it),
  each of `lenses.held` as `--lens`, and the flags `mutants.flags` and `project.flags` print — or ask
  `craft:review-init`, which does that for you.

The review's gate has five minutes: one clippy run per Cargo workspace, semgrep beside it, and a tool the time did not
let start is named as not started — its signal unknown, never a pass. `--no-gate` (`gate=false`) turns off the gate and
the mutants.

## Triage with the binary

`craft triage run` turns a review report, PR review threads, or both into a fix plan using Codex, pi, Antigravity CLI or OpenCode's
agents:

```sh
craft triage run --backend codex --report review.md
craft triage run --backend pi --pr 123 --cwd /path/to/repo
```

stdout names the plan file (`plan.json`) and summarizes it; the calling session handles the fixes and issues. On Codex
`--pr` gathers nothing (each task is a `codex exec -s read-only`, with no network), so fetch the PR's review threads
into the `--report` file yourself. When the host's agents cannot reach the project's memory store, recall in the
calling session and pass `--no-recall --prior-decisions <file>`, plus `--recall-degraded=<why>` if that recall failed.
On OpenCode the recall of a pinned MCP store runs on craft's `memory-recall` agent (any other backend's on
`review-task`), offered only the session's tools whose names read
(a memory store's search, look, list, get, read and recall tools among them); pi's and
Codex's tasks have none, and agy requests that MCP be denied. When the repository pins an MCP store (`CRAFT_MEMORY`, or a `craft-memory: mcp …` line in
its `AGENTS.md` or `CLAUDE.md`) and the host's recall cannot reach it, `craft review|triage|audit run` refuses a new
run given neither `--prior-decisions` nor `--no-recall` (exit 2, nothing run) and names the fix; a resume whose recall
has not run yet is refused the same way on such a host, and told to resume where the recall reaches the store.
Continue a stopped run with `--run <dir>`; it keeps the recorded repository and sources. An unfinished or stopped run
exits nonzero. A stopped triage or audit — a usage limit, a model the preflight refused, a signal — files one
INCOMPLETE record in the run store naming why, as a stopped review does.

## Audit with the binary

`craft audit run` audits a whole project as it stands — every tracked file, not a diff:

```sh
craft audit run --backend codex
craft audit run --backend pi --cwd /path/to/repo --path src
```

- **Scope:** `--path` (repeatable), `--batch-bytes`, `--lens-agents`; `--models` and `--concurrency` as for the review.
- **Gate:** run once over the audited files before any agent, and like the review's it **builds and runs the project's
  code**; `--no-gate` skips it, `--gate-budget <seconds>` bounds it (900 by default). A red gate is Block with no lens
  run; one that could not be established holds a clean verdict at Warning.
- **Dimensions:** beside the lenses, one agent each over the whole scope — architecture, dead code, duplication, test
  health, and for Rust its security toolchain, Miri, semver, build matrix, dependencies, unused crates, crate
  decomposition, test coverage (coverage, rustdoc, doctests) and the contracts between the workspace's crates. One
  that did not run is NOT RUN and holds a clean verdict at Warning; `--no-dimensions` runs none.
- **Result:** stdout gives the verdict, the path of `report.md` and what was left unread or unjudged; it posts nothing.
  It exits 0 only when every file was read and every Medium-or-above finding judged (or a red gate ended it), 2 on a
  refused argument, 75 when another process holds the run. `--run <dir>` continues a stopped audit or reads what a
  finished one left; it never runs the gate again.

## Live runs and history

```sh
craft tui
craft runs tree [--watch] [--history] [--json]
```

`craft tui` is a live browser — project → run → execution → phase → agent attempt: ↑/↓ or `j`/`k` select, ←/→ fold,
**Enter** shows details, **Tab** switches Active / History / All, `/` searches, `[`/`]` page history, `r` reads a
run's report, `q` closes the viewer while the runs keep working. All views take `--store` (default `~/.craft/runs`),
`--project`, `--active` or `--history`, and `--limit`/`--offset` (100 runs a page). Codex, pi, agy and OpenCode runs show
live; Claude Code's appear once finished.

## What each task cost

```sh
craft runs tasks --project my-repo
craft runs tasks --by-lens --since 2026-12-01
craft runs tasks --run ~/.craft/runs/cli/<run> --json
```

One row per task: its lens and round, host and model, the changed files and lines it was given, the tokens the host
reported, how it ended and the findings it raised and confirmed; `--by-lens` sums them per lens, host and model. A spend
the host did not report shows as `?` (`null` in `--json`), never 0 — Codex, the OpenCode 1.x plugin and Claude Code do
not report it yet.
