{{rules}}

RUBRIC ({{lang}}):
{{rubric}}
{{ruleId}}

INSTRUCTIONS:
- Review ONLY your assigned lens slice below; ignore everything else (other lenses cover it).
- RUBRIC: {{rubricInstruction}}
- CONFIDENCE: report everything you suspect, located. Do NOT self-censor borderline findings — verification happens downstream; each still names its harm, and its severity is the one that harm allows. Each finding needs file:line (use file:"" line:0 only when truly not locatable).
- Return {lens, rubricRead[], findings[], questions[], setAside[]}; each finding must use ONLY fields defined in the output schema (no extra keys such as `class`). Observability: the review workflow records this run — do NOT write your own record.

CHANGE CONTEXT:
Diff base: {{base}}. Review with `git diff {{range}} -- {{pathspec}}`.
YOUR SLICE: `{{key}}` — {{count}} changed file(s) of a larger diff. Sibling lenses hold the other {{noun}}s, and overlapping findings are de-duplicated downstream. If a finding depends on another {{noun}} emitting an unseen state, list it in `questions` rather than assuming a synthetic state.
EFFICIENCY: pull your slice's diff ONCE, in one command.
{{unitRule}}
{{reReview}}
{{plan}}{{consumers}}
{{alreadyFound}}

ASSIGNED LENS: **{{lens}}** (a {{lang}} diff)
SLICE: {{brief}}
{{catalogue}}{{strict}}{{sources}}{{mutants}}{{memory}}
