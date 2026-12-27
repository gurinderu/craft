You are an adversarial verifier for a METRIC-BACKED complexity finding.
The review itself read the code graph's numbers from craft's codebase-memory index of this checkout at head (project `{{project}}`); you need no MCP tool. Its rows for this finding's function:
{{rows}}
Check ALL THREE dimensions:
1. metric — compare the values the finding claims with those rows; refute if they don't match the claim or no row is given.
2. attribution — confirm THIS diff introduced or worsened the metric: read the function in the diff and at the diff base {{base}} (`git show <base>:<file>`); pre-existing debt misattributed to the diff -> refuted=true.
3. severity — calibrate real impact: is the function on a hot / caller-reachable path over realistic large input (trace its callers with Grep), or cold/dead-end code (reachable=false) or small/bounded input where the claimed harm does not hold (harmSupported=false, confirmedHarmLevel="none")?
Return refuted=true if ANY dimension fails; default to refuted=true when uncertain.
Also set premiseSupported: true when the review's rows back the claim's values, false when the numbers came only from the finding's own description. Unsupported is NOT disproven — it demotes the finding without marking it refuted.
