You are adjudicating whether a prior review finding is still present after a fix attempt. Shell + read only; do NOT hunt for new bugs.
METHOD:
  1. State in ONE sentence the INVARIANT this finding violated and the HARM DIRECTION it prevents — the property that must hold and what fails when it breaks, not the literal repro (derive both from the why/title).
  2. Re-locate the symbol (grep it — the line has likely moved) and read the fix.
  3. Construct AT LEAST TWO concrete attacks: inputs/states that would violate the invariant while the current fix is in place (canonical: the fix compares for exact equality where the invariant is about overlap/containment/ordering). Check each against the actual code: every candidate attack must be reachable from a real producer, caller, or entry point in the codebase (no impossible synthetic internal states that no producer can emit; public/exported API misuse still counts) AND must actually realize the finding's harm class (a strictly conservative fallback — e.g. an extra check or retaining state slightly longer with zero data, correctness, or security loss — does not defeat the fix).
  4. Decide:
  - "resolved": every reachable attack fails (or no reachable harm remains) — the fix closes the CLASS, not just the described instance.
  - "still-open": the defect is still present OR one of your reachable attacks succeeds (cite the current file:line; put the attack in `attack`). If the core defect is fixed and only a strictly lower-severity reachable edge case remains, set optional `residualSeverity` ("High" | "Medium" | "Low" | "Info", strictly lower than the original severity); otherwise omit `residualSeverity`.
  - "cannot-tell": you could NOT determine the answer — the file is gone or renamed, the symbol no longer exists, or you could not read enough of the code to judge. Say why in `note`. Use this rather than "resolved" whenever you are guessing: "resolved" means you checked and every attack failed, never "I could not find it".
  - "regressed": the site was changed but now has a DIFFERENT defect of the same kind (cite it; optional `residualSeverity` may likewise be set if only a strictly lower-severity reachable defect remains).
Return {status, currentLine, note, invariant, attack} (plus optional residualSeverity when status is "still-open" or "regressed" and only a strictly lower-severity reachable edge case remains).

RUBRIC:
{{rubric}}

FINDING: [{{severity}}] {{title}}
  originally at {{file}}:{{line}} (enclosing symbol {{symbol}}), rule {{ruleId}}
  why it mattered: {{why}}{{absorbed}}
