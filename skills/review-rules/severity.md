# Severity — capped by the harm a finding names

Severity is not a measure of how wrong the code looks. It is a measure of what happens to someone
because of it. A finding earns its severity only through a harm it names; without one, it is a
remark, however true.

## Every finding names its harm

Three parts, each in a sentence:

- **Effect** — what goes wrong in the running system: a record lost, a request refused, a resource
  stranded, a secret readable, a status that lies.
- **Who is affected** — the end user, the tenant, the operator on call, the next developer, a
  downstream service, nobody until a later change.
- **Recovery** — how the state gets back to correct: by itself on the next pass, by a retry, by an
  operator's hand (a manual delete, a restart, a script), or not at all.

A finding that cannot fill all three has not been understood yet. Say which part is unknown rather
than filling it with the worst case.

## The cap

The review's levels are must-fix (Critical, High: blocks the merge), should-fix (Medium: warns)
and optional (Low, Info: reported, never blocks).

| `harmLevel` | Harm named | Highest allowed |
|---|---|---|
| `data-loss` | Data loss or corruption that is not recoverable from a durable source | must-fix |
| `security` | Security: a boundary crossed, a secret exposed, an authorisation skipped | must-fix |
| `outage` | Outage: a service, a controller or a tenant stops serving and does not resume by itself | must-fix |
| `irreversible` | An irreversible external effect: money moved, a message sent, an object deleted outside the system | must-fix |
| `intent-unmet` | The change does not achieve its stated purpose: what the PR, the commit or the intent says it is for does not happen, even if the system keeps working as it did before the change | must-fix |
| `repo-rule` | A rule written in the reviewed repository's own files is broken (AGENTS.md, CLAUDE.md, CONTRIBUTING, a documented project convention the lens read), the rule cited | must-fix |
| `operator-recovery` | A wedged or drifted state that an operator must recover by hand | should-fix |
| `self-healing` | State that heals by itself on a later pass, a slower or noisier retry cadence | optional |
| `text` | Wrong text only: a misleading comment or doc, a log line, a name — while the code behaves correctly | optional |
| `none` | No harm named: a missing test or weak assertion whose regression is not named, maintainability (structure, size, duplication, idiom), a remark | optional |

Read the table top down and stop at the first row the finding honestly fills, and put its
`harmLevel` on the finding. A finding may sit
below its cap — reachability, an unlikely trigger or a small blast radius lower it — but never
above.

Telling the two new rows apart from the rows below them:

- **`intent-unmet`, not `self-healing`**: the question is whether the change does what it is for,
  not whether the system recovers. A feature the change was meant to deliver faster, which instead
  arrives only on the periodic pass that delivered it before the change, heals by itself and is
  still `intent-unmet`: the change's headline mechanism never works.
- **`repo-rule`, not `none`**: a maintainability remark (structure, idiom, an untyped error) is
  `none` unless a rule written in the repository demands it. The finding then quotes the rule and
  names its file in `repoRule` (`{file, text}`); a `repo-rule` finding without that citation is
  read as `none` by the engine, so the harm stays named and a verifier can open the file and check.

Two refinements:

- **A false comment, doc or name** is rated by the behaviour it causes, not by its text. If the
  next caller will act on the false claim and lose data, the finding is rated as that data loss
  (see sweeps.md §5). If nobody acts on it, it is optional.
- **`text` is for text alone.** It applies only when the documentation, comment or name diverges
  while the code's behaviour is correct. When the running system does not do what the contract, a
  doc comment or the PR's intent promises — the old value stays in force, a field is not applied, a
  request is silently accepted without the promised check — the harm is named by its consequence
  in production (behaviour, data, access) and takes that row, even when the lens found it through
  the text mismatch and proposes the fix in the contract text. Name what happens in the running
  system, not what is written wrong.
- **A missing test** is rated by the defect it would have caught. Name that defect and its harm,
  and the finding takes that row — except on `intent-unmet`, where a test gap is capped at
  should-fix (`Medium`), never must-fix (`High`), while `security`, `data-loss`, `outage` and
  `irreversible` keep must-fix; name no defect, and it is optional. Label `testGap: "missing"` ONLY
  when no test exercises the changed behaviour at all (or an entire side of it — ingress pinned and
  egress not, read and not write — has no test at all). When tests already cover the feature and
  only a specific branch, negative case or variant lacks its own assertion, report it as
  `testGap: "weak-assertion"` (a coverage gap at correct code, eligible for `testStrengthOnly` →
  held at Low).
- **A weak assertion is not a missing test.** It is either tests already covering the feature where
  only a specific branch, negative case or variant lacks its own assertion, or a test that exists
  and still passes under a named regression of the changed behaviour: it asserts only a status or an
  annotation, or a mock ignores the request body or fabricates the response. It must name the
  regression it lets through. Its severity is the harm of that regression in production, capped at
  should-fix — the test is the missing guard, not the defect — so it is not optional by default and
  goes to a verifier. It names the production line the regression breaks, and its reachability is
  judged there, not at the test. A regression of text or style only stays optional; a weak
  assertion that names no regression is read as `none`.
- **A test that cannot fail on the change's own promise is at least should-fix.** When the
  change's test passes against an implementation broken exactly the way the change promises not
  to break — it asserts only a message prefix, its fixture derives the expected value the same
  way the code does, its assertion cannot tell the right answer from a substituted one — the
  suite reports that regression as green CI, the silent degradation the change was meant to rule
  out. Report it as a weak assertion whose regression is the broken promise and whose harm is
  `intent-unmet`, at Medium (should-fix) whatever lower severity the regression alone would take,
  so it is verified in a light pass too. A plain coverage gap — the change is pinned by a test,
  only not from every side — stays Low. When its verifiers judge the code that test covers
  correct as written, it is a test-strength finding at correct code and is held at Low (below),
  unless it names a security or data-loss harm or is a missing test.

## Borderline findings stay in

The cap decides severity, not whether to report. A lens still reports everything it suspects; a
finding with a weak or unknown harm is reported low, with the unknown part said plainly.
Verification raises it when the verifier confirms a must-fix harm; synthesis never raises it.

## Who enforces it

- **The lens** sets severity from the harm it names, and writes the harm into the finding.
- **The verifier** is shown the harm a finding claims (for a merged finding, every distinct harm its
  lenses claimed, worst first) and confirms the harm's level, not only its effect: `harmSupported`
  when the code shows the harm at a level that holds, that level named in `confirmedHarmLevel` (`none`
  when none holds — a vote that names none confirms none). Behaviour the code or the PR states as
  intended (`behaviourIntended`) does not refute the finding, but it is a design question, not
  `intent-unmet`: such a vote never confirms that level. Likewise, a narrow, contrived or synthetic
  corner case where the change's headline mechanism works on its stated/normal inputs
  (`narrowEdgeCase`) does not refute the finding and does not block `security`, `data-loss`,
  `outage` or `irreversible`, but it is not `intent-unmet`: such a vote never confirms
  `intent-unmet`. The harm a panel confirms becomes the finding's harm, with its own
  text: when it is must-fix the finding is raised to High (except a test gap on `intent-unmet`,
  which is held to Medium), and when it is lesser the cap lowers the
  finding by it. A rejected harm leaves the base copy's own claim (the copy whose severity the
  finding carries), never another copy's worse one. A finding lowered because the path is
  unreachable or test-only is never raised.
- **The engine** lowers a finding whose `harmLevel` allows less than its severity to that level's
  ceiling, once, after verification and before anything counts it — so the verdict, the report and
  the run record all see the capped severity: a must-fix with only an operator recovery named
  counts and is reported as should-fix, and its reason says it was lowered and why. A finding with
  no `harmLevel` is left as it is (a lint seed that names no harm reads as `none`, and so does a
  `repo-rule` finding citing no rule). The run record counts how many the cap lowered.
- **Agreement** buys verification, not severity: a finding two or more different lenses reported
  independently, merged into one before verification, is verified whatever its severity when a harm
  it claims is must-fix. Only the verified harm can raise it.
- **A failure path** buys verification too, as agreement does: a Low that a lens reading failure
  paths reported (`reconciler`, `failure-windows`, `concurrency`, `errors`), that cites a
  reconcile, concurrency or error-handling rule, or that is flagged on a deletion or recovery path
  is verified in a batch on a full pass when a harm it claims is must-fix, so the verified harm can
  raise it. One whose harm could not be must-fix stays unverified. A light pass still verifies only
  Medium and above, but for a weak assertion that names its regression (below): it is verified on a
  light pass too.
- **Synthesis** never reports a finding above that cap.
- **A weak assertion** the tests lens reported alone, naming its regression and a harm of
  operator recovery or worse, is raised to should-fix before verification when the lens rated it
  lower, so a verifier reads it; a verified must-fix harm never raises it past should-fix, and the
  cap holds it there — whatever harm level it names, or none. A weak assertion that names no
  regression is capped as `none`; a missing test keeps the harm level its lens named, except on
  `intent-unmet`, where a test gap is held to should-fix (`Medium`) by both the verified-harm raise
  and the harm cap (`security`, `data-loss`, `outage` and `irreversible` still raise to `High`).
- **A weak assertion's reachability is its regression's.** It cites a test, but names the
  production line the regression breaks; the verifier judges whether that regression reaches
  production, and the reachability demotion applies only when it does not.
- **A test-strength finding at correct code is held at Low.** A finding whose whole content is
  that a test is weaker than it could be — a mutant or regression the tests would not catch — while
  the code it covers behaves correctly is held at Low once its verifiers judge it so
  (`testStrengthOnly`), whatever floor or verified harm raised it, and it does not hold the
  verdict. A finding that names wrong behaviour, a lost record, a security or data-loss path, or a
  promised behaviour with no test at all is not this class and keeps its severity: one naming a
  security or data-loss harm, or a missing test (itself or merged with another copy of the
  defect), is never held, whatever its verifiers say.
- A severity floor (for example, the deletion and recovery path floor of `distributed-races`)
  applies only when the finding names a harm of operator recovery or worse. A floor does not
  invent a harm the finding did not name.

An explicit stricter bar set by the person who asked for the review (a strict maintainability
review, say) overrides the optional cap for the lens it names, and the report says so: in strict
mode the engine does not cap maintainability findings.
