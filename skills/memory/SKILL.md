---
name: memory
description: >-
  Memory of the consumer project's own facts — decisions on review findings, project rules (a stance on a class of findings), lessons, open questions (deferred findings too) — kept across sessions in the project's own store (a setting, an MCP server, harness memory with its own craft-memory.md index, .craft/memory). Verbs: recall(topic, scope), record-decision, record-rule, record-lesson, record-question (a scope is a path or component, never a line); the `external` records earlier releases wrote are recalled only for `craft init` to import. Use when such a fact should outlive the session, before working on a path to learn what was decided there, or before a craft review (its engine recalls itself; priorDecisions only adds). Triggers: remember this decision, record why we rejected, make it a project rule, what did we decide about, note this lesson, open question for later, MEMORY.md too long. Not for memory leaks or usage (rust-performance, ownership/borrowing), nor craft's run records and ledger.
---

# Memory — the project's decisions, rules, lessons and questions

Facts about the consumer's project that outlive a session: *why* a finding was rejected, which
whole class of findings the project accepts, what a painful bug taught, what is still open. This skill is an **abstraction** over whatever store the
project already has; it never invents one. craft's machine memory — the run store
(`~/.craft/runs/`), the review ledger, telemetry — is a different thing and is not touched here.

## Verbs

| Verb | Input | Effect |
|---|---|---|
| `recall(topic, scope)` | keywords, a path or component | the **matching active** records (below); for a review, also a short list of the matching inactive ones' ids, only to block them |
| `record-decision` | title, scope, body (the reason), author, decidedBy, commit, links | one `decision` record |
| `record-rule` | title (the rule), scope, body (why), author, links; `lens` to narrow it | one `rule` record |
| `record-lesson` | title, scope, body, links | one `lesson` record |
| `record-question` | title, scope, body (what would answer it), links; author, commit and `deferred: true` for a deferred finding | one `question` record |

A record answered or overturned is not edited away: write the new record with a link to the old
one and set the old one's `status` to `superseded` (or `withdrawn` when it was simply wrong). An
answered question becomes a `decision` that supersedes it.

## Record shape (lowest common denominator)

```
{ id, kind, title, body, scope, status, date, author, decidedBy, commit, deferred, line, lens, toolRule, links[] }
  id      stable hash of kind + title + scope (below) — same fact, same id: re-recording updates it
  kind    decision | rule | lesson | question | external
  title   one line, ≤ 200 chars — the finding title verbatim, the rule's statement, the lesson, the question
  body    the reason / why the rule holds / the lesson / what would answer it — ≤ 1200 chars
  scope   a repo-relative path (file or directory) or a component name; `.` for the whole repo (required on a rule); never a line — the line goes in `line`
  status  active | superseded | withdrawn
  date    YYYY-MM-DD of the last write
  author  who decided — a login or a name, ≤ 120 chars (decisions; optional on the others)
  decidedBy  `human` when a human made or confirmed the call, `agent` when an agent recorded it on its own (decisions; absent on the others) — only a `human` decision sets a High finding aside; a decision without it is not a human's
  commit  the commit the decided code was at, 7–40 hex (decisions and deferred questions on findings; below)
  deferred  `true` on a question that defers a review finding (below); absent on every other record
  line    the finding's line in `scope`'s file (records on review findings; absent when unknown; never on a rule)
  lens    the review lens that raised the finding, as the review names it (absent when unknown); on a rule, the lens it is narrowed to
  toolRule  a gate tool's own rule name the finding fired (a clippy lint, a semgrep rule id, a statix code; deadnix and fmt print none, so theirs carry none), as the review prints it — what tells two gate-tool findings apart; not the catalog ruleId (absent when unknown)
  links   PR / thread / commit / issue URLs, other record ids (`supersedes: <id>`, `answers: <id>`)
  system, repo, versionFrom, versionMatch, version   an `external` record only (below)
```

**An external system** the consumer's code relies on was kept by earlier craft releases as an `external`
record (`title` = `system`, `repo` = the git URL of its source, `versionFrom` with `versionMatch` — the file and
pattern that read the deployed version — or a stated `version`, `scope`, `body`). No new one is written: the
systems a review reads the source of now live in the reviewer's own profile of the repository, written by
`craft init` (`craft:review-init`), which proposes these records as its candidates. Recall them only for
that import — every active `external` record, every scope — and never pass them as `priorDecisions`.

**A decision on a review finding** carries all of `author`, `decidedBy`, `commit` and a link to where it was
made (the PR thread, the review comment): the review engine names them when it sets the finding
aside, and it sets a finding aside only while the code in `scope` is unchanged since `commit`. A
record of a finding raised on a pull request carries that pull request's URL in `links`
(`https://github.com/<owner>/<repo>/pull/<N>`, a `#…` or `/files` after it as you found it). A
decision without a `commit` (a store that allows no commit hashes) is anchored, in this order: at the
merge of the first pull request of this repository (the one `origin` names — `https://github.com/`,
`git@github.com:` or `ssh://git@github.com/`, credentials in an `https` URL and a trailing `/` aside)
its `links` give — on the trunk (`origin/HEAD`, else `origin/main`, else `origin/master`), walked
along first parents from its tip, the newest commit whose subject is GitHub's `Merge pull request
#<N> from …`, else the oldest whose subject ends `(#<N>)`, the squash itself and not a later commit
citing it —, so a rejection of a finding in code that pull request itself adds holds once it is
merged and until that code changes. The code in `scope` must also be unchanged on the trunk outside
that pull request before its merge, so another pull request changing it raises the finding: for a
merge commit, the trunk's changes its branch lacked (from where the branch left the trunk, or was last
rebased onto it, to the merge's first parent; a branch a shallow clone cut off raises the finding);
with a `date` beside it, the trunk's changes from that date (its base, as below; none before it — a
shallow clone — raises the finding) to the merge. A squash leaves no branch to read, so there the
`date` is the only bound, and with no `date` none. With no such merge on the trunk (not merged yet, merged
elsewhere, history cut short, a rebase merge, which leaves no `(#<N>)`, a merge or squash subject
edited, an `origin` named by an ssh host alias or `www.github.com`), at its `date`. On a fork whose
trunk carries upstream's merges, a pull request number may name upstream's merge. At a `date`: the code in `scope` unchanged since the last commit on the trunk,
walked the same way, before that day began anywhere (`YYYY-MM-DD`; a timestamp with a zone is taken
as its UTC day). A commit made the same day, every commit of the change under review, and any trunk
commit the checkout lacks count as after it; a date later than today, or a repository with no
`origin/HEAD`, `origin/main` or `origin/master`, checks nothing. With neither a `commit`, a merged
pull request nor a `date`, a review raises its finding again every time.
The title is the finding's title as the review printed it — for a gate tool's finding without `toolRule`, as the report lists it under **Tool finding titles (verbatim)** at its `file:line` (none listed: the review ledger row's title only when it holds exactly one live such row at that `file:line` (live: `disposition` other than `closed` — a `closed` row is a tombstone and does not count), never a pick between several; else the report line, which then goes to the judge each round) — never from a refusal note, which clips it; `line`, `lens` and `toolRule` are the
finding's anchor. The review rewords titles every round, so the engine matches a record to a finding by its
file inside `scope`, its line and its lens: within 3 lines and the same lens it matches outright;
a near miss (within 15 lines, the same lens, or shared title words) goes to a judge, an older record
without `line` and `lens` included. Only when the judge gives no verdict does a near-verbatim title
match on its own; a pair past the judge's bound sets nothing aside, not even by its title — its
finding stays raised unless another of its records answers it, and the report counts those pairs,
their findings and records, naming the first ten pairs and the first ten records. A line counts only
when `scope` is the finding's own file: under a directory or `.` scope only the lens and the title
words count, so give the file as scope whenever the finding has one. A gate tool's finding (lens
`tool` or the tool's name — clippy-pedantic, semgrep, statix…) matches outright only when `toolRule`
is the same as well: a record with another `toolRule` is not a candidate at all (two different lints a
line apart are two findings, even under one catalog ruleId), and one without `toolRule` goes to the judge. With the same `toolRule`, any two tool lenses count as
one, so a record of lens `tool` meets the same rule's finding printed under `clippy-pedantic`.
A gate tool's finding without `toolRule` (deadnix and fmt always) is told apart by its title alone: when
the judge gives no verdict, only a record from a tool lens (or with no lens) with the very
same title (case and spacing aside) in its scope — and, when both lines compare in one file, within 15 lines — sets it aside, never
shared title words. So record such a finding's title verbatim, with its file as scope and its line.

**A project rule covers a class of findings, not one.** When a finding is rejected for a reason that
is a stance of the whole project — "we do not support rollback", "a new API without consumers may
break", "crd-client is released on demand" — and not "this is not a bug here", record a `rule`, on
the human's word: title = the rule as one statement, scope = the folder, component or `.` it holds
for (a rule without a scope is refused), body = why, author, date and links; `lens` (e.g. `compat`)
narrows it to findings of that lens. It carries no `line` and no `commit`: it does not anchor to one
finding, and the code changing under it does not lift it. A review applies it after judging: for a
finding inside the scope (and of the lens, when given) a judge asks whether the concern the finding
raises is exactly what the rule declares acceptable. A covered finding leaves the verdict and the PR
comments and is listed under **Covered by project rules** with the rule's id, its statement and the
judge's why. A finding a judge (the
decisions' or the rules') says goes against an active record is not set aside: it stays in the verdict marked
with the record (`memoryContradicts`), listed under **Contradicts project memory**, and — in `review` with `comment`, the one that posts — goes to the PR as a defect
even when a doubt sign holds; a line there marked `not confirmed` is a doubt to check (verify it before
fixing), not a certain defect, and in `review` with `comment` it is also listed under Doubtful, the record
named first. A Critical finding is raised even under a rule, named there as raised; a finding the
judge gave no verdict on stays in the verdict, named there too. A rule is retired like any record:
`superseded` or `withdrawn`. A stance recorded as a decision on one finding does not cover the next
finding of its class.

**A deferred finding is an open question, not a decision**: valid, but not answered now. It is a
`question` record with the same anchors — title = the finding's title (from the same source as a decision's), scope = its file, body = what
would answer it, `author`, `commit`, `line`, `lens` and `toolRule` = the finding's, links = the PR and the comment — and `deferred: true`, the field
that makes it a deferral. A question without `deferred: true` (a needs-decision question) is context
only: a review sets nothing aside by it. A deferral without a `commit`, a pull request in its `links`
or a `date` sets nothing aside either —
its finding is raised again and the review names why. A review lists its finding under
**Known and deferred** by the same rules as a decision (below); an answer later becomes a `decision`
that supersedes it. A deferral recorded earlier as a `decision` keeps working as a decision.

**id** = `<kind>-` + the first 10 hex chars of `sha256("<kind>\n<title>\n<scope>")`, with `title`
trimmed, inner whitespace collapsed and lower-cased, and `scope` without a leading `./` or a
trailing `/` (e.g. `printf '%s\n%s\n%s' decision 'unwrap in parser is fine' src/parse.rs |
sha256sum | cut -c1-10`). Re-recording the same kind + title + scope **updates** that record
(body, date, links) instead of adding a duplicate.

**The scope never carries a line.** A record verb given a scope of the form `path:N` or
`path:N-M` does not write it: it refuses and names the corrected form — scope = `path`,
line = `N` (the start line). Earlier runs wrote such scopes; a reader takes them as that path and
line `N` for matching (a `line` the record carries itself wins), while their id stays the hash of
the scope as written, so two old records of one title at two ranges stay two records.
Re-recording such an old record writes scope = `path` and its `line` under the id of the path,
sets the old record `superseded` and links `supersedes: <old id>` — unless an active record of the
same kind and title already holds that path: then the id rule above would make them one record,
so the old one is left as it is written, and the reader keeps applying it at its own line.

**Bounds — what happens when one is reached.** These are refusals, never silent truncation:

- `title` over 200 chars → shorten it to the claim yourself before writing; a title cut mid-word
  by a tool is a different id on the next run.
- `body` over 1200 chars → **do not write**. Summarise the reason to the limit and put the long
  form where it already lives (the PR thread, the commit) into `links`. A record that would not
  fit is reported to the caller as not written, with why.
- Index line over 150 chars (harness project memory, below) → the index line shortens its title
  with `…`; the record file keeps the full title, so nothing is lost and the id is unchanged.
- The harness's own `MEMORY.md` is loaded every session and truncated past its load limit, so
  craft never puts a line per record there: its records are indexed in its own
  `craft-memory.md` beside it, and `MEMORY.md` carries one pointer line to it; craft lines an
  earlier release left in `MEMORY.md` are moved over by the migration in
  [backends.md](backends.md), which never touches a line that is not craft's.
- `recall` over 10 matches → return the 10 most specific (exact path before directory before
  component, newer before older) and say `N more — narrow the scope or the topic`; never drop the
  rest silently.

## Choosing the backend

Run once per session, before the first verb; print the result as **one line**:
`memory backend: <X> (<why>)`. The order is fixed — the first rule that applies wins, and the
reason names the rule.

1. **Explicit setting.** Env `CRAFT_MEMORY`, else a line `craft-memory: <value>` in the consumer's
   `AGENTS.md` or `CLAUDE.md` (repo root). Values: `mcp` (optionally `mcp <server>` or
   `mcp <server> <store>`), `harness`, `repo`, `none`. The store is the address of a graph, project
   or workspace on that server: what its tools take as their scope parameter, whatever it is called
   there; when the server ships its own skill, hand the store to that skill as its scope. Every
   recall and record then uses that store and no other, even when the consumer's instructions name
   another store of the same server for the rest of its work. The setting **pins** the backend: if
   the pinned one is unavailable (the server missing, or the store refused or unknown to it), the
   result is `none` with that reason, never a silent fall-through to another store or to rule 2.
   `<server>` matches a connected server by its own name as its tools are prefixed, ignoring case
   (it is enough that it appears in the tool prefix, such as `mcp__<...>__`). The line names the
   store: `memory backend: mcp <server> <store> (craft-memory in AGENTS.md)`. An unknown value,
   including one with more words than `mcp <server> <store>`, gives `none (CRAFT_MEMORY=<v> is not mcp|harness|repo|none)`. A
   consumer sets it with one line in its `AGENTS.md`: `craft-memory: mcp <server> <store>`.
2. **A connected memory / knowledge-graph MCP server, found by capability.** Look at the tools the
   session actually has (deferred ones included). A server qualifies when its own tool set offers
   **both** a text or semantic *search* over stored items **and** a *create/record* of a new item
   (an entity, node, note, observation, memory). Judge by what the tools do — their descriptions
   and parameters — never by a server or tool name; a search-only or write-only server does not
   qualify. Several qualify → the one whose store is scoped to this project (a project, workspace
   or graph parameter that names this repo); still a tie → the first by server name, and the line
   lists the others. **If that server ships its own skill or writing instructions, follow them**
   for how a decision, lesson or question becomes an item there — do not map the fields above
   yourself; the record shape is then only what you hand it.
3. **The harness's project memory — the default.** In Claude Code: the project memory directory
   the harness names in this session's instructions; an agent without it in context (a workflow's
   agent, a subagent) derives it from the repository's main checkout root, never a worktree or
   subdirectory — path rule in
   [backends.md](backends.md). Written without asking (it is private to the
   user and tied to this project); craft's records are indexed in its own `craft-memory.md`
   there, with one pointer line in the harness's `MEMORY.md`, rebuilt after each `record-*`, when
   the craft lines an earlier release wrote into `MEMORY.md` are moved over too (migration in
   [backends.md](backends.md)); a recall writes nothing and also finds the records the index missed. A refused write — a `PreToolUse` guard, a permission denial,
   the consumer's instructions forbidding that directory — means **unavailable**: go to 4. Format
   → [backends.md](backends.md).
4. **Files in the consumer repo**, `.craft/memory/<kind>/<id>.md` — only when `.craft/memory/`
   already exists, or a decisions/ADR directory exists (`docs/adr/`, `docs/decisions/`, `adr/`,
   `doc/adr/`, `decisions/`), or the user says yes. Ask **once**, saying the files will be
   committed and visible to everyone with the repo: yes → create `.craft/memory/` (its existence
   is the remembered yes); no → `none` for this session, and offer the line
   `craft-memory: none` for `AGENTS.md` so later sessions do not ask again (written only on their
   word).
5. **None.** Write nothing, say so in the line, and offer to set one up (rule 1 or 4).

**Privacy.** A consumer's facts go only to a store tied to this project. An MCP server whose store
is global or shared across projects (no project scoping visible in its tools) needs the user's
consent before the first write — without it, treat the server as not qualifying and continue at
rule 3. Never put secrets, credentials or personal data in a record, whatever the backend.

## recall

1. **Scope match.** A record matches a touched path when its `scope` equals the path, is a
   directory containing it, or names the component the path belongs to; `.` matches everything
   and ranks last. An old scope `path:N` or `path:N-M` matches as `path`.
2. **Keyword match.** `topic` keywords against `title` and `body`; with both scope and topic,
   a record must match the scope and at least one keyword.
3. **Only matches come back.** Use the backend's search (the MCP search tool's attribute filter on each exact `craft_kind`, every page read, a text search on each kind name beside it, merged by id, then narrowed by scope — [backends.md](backends.md) —, `grep -l` over the
   memory files, craft's harness index `craft-memory.md` and any craft lines not yet moved out of
   `MEMORY.md`, then the record files neither lists, found by their `craft_kind` frontmatter; only an active one
   among them makes the index stale) —
   never load the whole store into context. A recall writes nothing. A recall a call of which
   errored says so beside what it found (`recall partly failed — …`); an empty one whose query
   errored, or whose listing by `craft_kind` came back empty where the store shows craft records, says `recall found nothing —
   backend query may have failed: <the query and its error>`, never "no memory".
4. **Active only by default.** `superseded` and `withdrawn` stay hidden unless the caller asks for
   history; a superseded record shown on request carries its successor's id. A review engine's
   recall also returns the matching `superseded` and `withdrawn` records apart, in an `inactive`
   list of `{id, storeId, kind, title, scope, status, date}` (`date` the store's last write of that
   record) — read only, never applied: the engine holds back any record handed to it that one of them
   names (by `id`, the store's own id, or kind + title + scope) and says so once — unless the handed
   record's `date` is later than the inactive one's and than every active recalled record whose
   `supersedes:`/`answers:` link names it: that newer record is applied (the successor's link no
   longer drops it) and the override named once. Same day, older, or a date missing or malformed on
   either side: held back, named — "held by <id>" when an active successor holds it. A timestamp
   without a zone is UTC; a date against a timestamp compares by the timestamp's UTC day.
5. **A recalled decision is context, not a verdict.** Check it still holds against the code as it
   is now: the reason was "the input is always validated upstream" and the validation is gone →
   say so, and supersede the decision instead of applying it. Recall inside a review engine is
   read-only: its agent supersedes nothing — it returns such a decision in a `stale` list with the
   reason, the report names it on the `memory:` line, and superseding stays with
   `craft:addressing-findings`.

## Before a review — `priorDecisions`

A craft review workflow (`review`) **always recalls
itself**: one read-only agent runs this recall (or, if the skill is unavailable, the backend order
above) on every launch. Passing `priorDecisions` never replaces that recall — the passed records
are **added** to the recalled ones (one per `id`; on a clash the recalled record wins, being the
store's current state; a passed record the store withdrew or superseded is held back and named, unless it is dated later), and the report's `memory:` line names both parts. A session recalls for its own work as below; it passes records only when it
holds some the store may not — rejections just read from PR threads, say — and never relies on
passing to stand in for the engine's recall. Where the recall agent runs, by host — the review, the triage and the
audit alike:
- **Claude Code:** on the session's default agent type, with its MCP servers and this skill.
- **OpenCode:** with an MCP store the project pins (rule 1), on craft's `memory-recall` agent (another backend's
  recall stays on `review-task`; an MCP store found by capability and not pinned is out of its reach — recall it and
  pass the records, as for pi below), read-only, offered only tools whose names read (read, glob, skill, a store's search, look, list, get, read and
  recall tools) and none of the repository's instructions, so it reads
  an MCP store itself; pass records only to add them, as above. An OpenCode that does not list that agent (an older
  package or install) runs the recall on `review-task`, which cannot reach an MCP store, and the run says so.
- **pi and Codex, with an MCP store:** each task is a `pi -p` with no MCP server or a `codex exec` not known to reach
  one, so the session recalls itself and always passes what it recalled — pi's `craft_review`, `craft_triage` and
  `craft_audit` take it as the `prior-decisions` file (a JSON list of the records in the shape below, e.g.
  `[{"kind":"rule","title":"…","scope":".","body":"…","date":"2026-05-01","author":"…","links":[]}]`) with `recall`
  "false", the Codex skills' commands as `--no-recall --prior-decisions <file>` — and `recall-degraded`
  (`--recall-degraded=<why>`) when that recall failed or was cut short.

When the project pins an MCP store (rule 1) and the host's recall cannot reach it — pi, Codex, an OpenCode without
`memory-recall` — the `craft` binary refuses a new run given neither `--prior-decisions` nor `--no-recall` and names
the fix: it never judges silently without the project's memory.

1. `recall(<no topic>, <each path of the diff>)` — `git diff --name-only <base>...HEAD`. Decisions
   and questions (`kind: decision`, `kind: question`) for those paths, and every project rule
   (`kind: rule`) whatever its scope — a project holds few, and the engine matches a rule's scope to
   each finding itself; **active** only; never lessons.
2. To add records, pass them to the workflow as the argument `priorDecisions` — **only in an object argument**,
   `{ …, priorDecisions: [<records>] }`: a list of the records in the shape above, as recalled —
   `id`, `kind`, `title`, `scope`, `body`, `date`, `author`, `decidedBy`, `commit`, `deferred`, `lens`, `links` — nothing rewritten,
   nothing summarised; `kind` on every record, or a question or a rule passed without it is read by its id
   (`question-…`, `rule-…`), and anything else as a decision. A record built by hand may leave `id` out when
   it carries `kind`, `title` and `scope`: the engine derives the id by the rule above and its
   `memory:` line says for how many records it did. Never as a string: a `key=value` line cannot delimit the value (a reason holding
   `comment=true` would become an option), so the engine refuses any string and applies nothing.
   Nothing to add → pass nothing (an empty list adds nothing and skips nothing).
3. The engine never drops a finding silently: one a decision answers is listed under **Rejected
   before** with the decision's reason, author, date and link, outside the verdict; one an open
   question answers, under **Known and deferred** with what would answer it, the author, date and
   link, also outside the verdict (the review ledger keeps it `deferred`, and a re-review carries it
   like a rejection); one a project rule covers, under **Covered by project rules** (above). A question without `deferred: true` records no deferral: it sets nothing aside
   and labels nothing; a deferral without a `commit`, a pull request it links or a `date` is raised again and named. Either is raised
   again as a normal finding when it is Critical, when it is High and its record is not a human's
   decision (`decidedBy: "human"` on a decision that records no deferral; an `agent` decision, one
   without the field — every record written before it — and a deferral never set a High aside) or a
   project rule (above), when the code in
   the decision's scope changed since its `commit` (with no `commit`, since the merge of the pull
   request its `links` give, or on the trunk outside that pull request before its merge, else since the trunk's last commit
   before its `date`), when the decision
   has none of them, or when the repository does not know that `commit` (a squash-merged branch,
   another clone), holds no trunk commit before that `date`, has no `origin/HEAD`, `origin/main` or
   `origin/master`, or the `date` is later than today — each named
   under **Prior decisions not applied**. A High a human's decision sets aside, its code unchanged since
   that `commit`, is listed under its own **High rejected by a human** section with who, when, why
   and the link, outside the verdict.
   More than 100 decisions keep the 100 closest to the reviewed paths (a scope naming a changed file,
   then a directory holding one, deeper before shallower, newer before older; on a re-review, the
   delta's paths and the prior findings it re-adjudicates), the rest named; project rules are counted
   apart, up to 100 of their own, so the decisions never push a rule out. Past 60 changed paths the
   recall lists them by directory; past a judge's bound (40 pairs for the match judge, 400 over
   several prompts for the rule judge) it sees those of the reviewed paths first, each finding's
   closest record before any finding's second; a pair past the match judge's bound sets nothing
   aside, the pairs and their records counted and the first ten named. Record a decision with the finding's file, line and
   lens so it matches without the judge. A record that does not fit (a missing title or reason, no `id` and
   no `kind` or `scope` to derive one from, a field past
   its bound — the title has none on reading: a longer one is applied whole and shown clipped, its judges read it whole up to 1200 chars, and a lens, shown it cut at 200, sets nothing aside on it; past 1200 no judge is handed it, so it sets aside only what it answers outright and the report names its pairs and rules; nor has the reason: a longer one is applied whole, no judge reads it, a lens, shown it cut at 600, sets nothing aside on it, and the mark of a finding it sets aside carries it cut to 1200 chars, the cut said —, a control character in `id`, `scope` or `commit`, a scope outside the repo or holding
   characters other than letters, digits and `._@+/ -` — a scope `path:N` or `path:N-M` is read as
   `path` and line `N` instead),
   is refused and named — the report's **Prior decisions not applied** section — narrow the recall.

## Subagents

Subagents usually lack the MCP tools (`tools:` in their frontmatter) and the harness memory, so
they cannot `recall` themselves. **Known limit:** the launcher recalls and puts the matching
records, verbatim with their ids, into the subagent's brief; a subagent that reaches a decision
returns it in its result and the launcher records it.

## Boundaries

- The run store, the review ledger's `disposition` field and telemetry → `addressing-findings`
  ("Writing dispositions to the review ledger") and craft's run records; this skill does not read
  or write them.
- A decision that needs a product/spec call to be made at all → the project's product/spec
  process; this skill only keeps the open question and, later, the answer.
- Per-backend mechanics (file formats, the index line, the MCP field hand-off) →
  [backends.md](backends.md).
