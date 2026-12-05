# craft run records

- `index.jsonl` — one compact JSON line per run; load with `jq -s`.
- `<ts>-<kind>-<name>.json` — full per-run detail.
- `.partial/<run>/` — phase checkpoints of a run still in flight. Resume its CLI run to retry filing,
  by the command its report and its last answer name: `craft <kind> run --backend <host> --run
  <run-directory>` with its flags for a run the binary drives itself, `craft review submit --run
  <run-directory> --resume` for one a workflow drives; the CLI run directory is distinct from this
  checkpoint directory. `craft review unfinished --run <run-directory> --cause start`
  files an INCOMPLETE record when the driver could not finish the run.
- `.filing-intents/<detail>.json` — a write in flight; every write replays these first. One whose detail
  was rewritten since (a crash, then another writer) is a `filing conflict`: the intent stays, the newer
  detail is never overwritten, writes to other records go on, a write to that record refuses, and the
  warning names both files. The intent's `record` may be the run's only copy: never just delete it.
  To keep it, move the detail aside and `jq -j .record <intent> > <detail>`; the next write completes
  the intent. To keep the detail, save that record elsewhere, then delete the intent.

Common fields: schemaVersion, engineRevision, ts, kind (workflow|agent), name, project, commit, dirty, verdict,
findings{total,bySeverity}, nested, via. Workflows add scout/dimensions/verification/notRun/outputTokens;
agents add toolsRun. A record with `partial: true` did NOT finish — never average it in with complete runs.
On such a record `engineRevision` is the RECOVERING craft's; `runEngineRevision`, when present, is the
revision the stopped run's own checkpoints attest to (the highest of one fingerprint basis).
Legacy records may carry `workflowEngineRevision`, the revision of the engine that computed the
fingerprints, or `workflowEngineRevisionDisputed` when its two supplied revisions disagreed.
`engineRevision` is the store writer's revision.

An optional `cost{output,input,cacheRead,cacheWrite,total,agents,source,rule}` (with a `skipped` count
added only when a transcript could not be read, and `slice{index,of,tail?}` when the record is one of
several a run filed) is folded in AFTER the run by
`craft runs enrich-cost --run-id <wf_id>` (or `--run-dir <d> --record <f>`) — the REAL per-agent spend summed
from the run's agent-*.jsonl transcripts (cacheRead is ~99% of it); absent until a run is enriched. It is
the run's real cost. `outputTokens` above is only indicative: the turn's output spend while this engine
ran, read off the Workflow budget — a shared pool, which includes the main loop and any workflow running at
the same time; null on a nested run (its parent's covers it). Never sum it across records. Such a record
says so with `outputTokensScope: "turn-delta"`; a record without that marker holds the session's running
total there instead. A cost without `rule: "per-message"`
was summed per transcript line and overstates the run ~1.8x: re-run enrich-cost on it while its transcripts exist.

    jq -s 'group_by(.name)[]|{name:.[0].name,runs:length}' index.jsonl
    jq 'select(.verdict|test("Block"))' index.jsonl
