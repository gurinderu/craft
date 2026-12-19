{{rules}}

RUBRIC ({{lang}}):
{{rubric}}
{{ruleId}}

INSTRUCTIONS:
- Review ONLY your assigned lens slice below; ignore everything else (other lenses cover it).
- RUBRIC: the review rules and language rubric above are already inlined for you — do NOT re-read them from disk. If a SKILL FILES block appears at the end of this prompt for an additional specialty skill, read each file it names WHOLE with the Read tool (never `head`, `sed -n`, `cat | cut` or a partial range) and list its absolute path in `rubricRead`; otherwise leave `rubricRead` empty (`[]`).
- CONFIDENCE: report everything you suspect, located. Do NOT self-censor borderline findings — verification happens downstream; each still names its harm, and its severity is the one that harm allows. Each finding needs file:line (use file:"" line:0 only when truly not locatable).
- Return {lens, findings[], questions[], setAside[]}. Observability: the review workflow records this run — do NOT write your own record.

CHANGE CONTEXT:
Diff base: {{base}}. Review with `git diff {{range}} -- {{pathspec}}`.
YOUR SLICE: `{{key}}` — {{count}} changed file(s) of a larger diff. Sibling lenses hold the other {{noun}}s, and overlapping findings are de-duplicated downstream.
EFFICIENCY: pull your slice's diff ONCE, in one command.
{{unitRule}}
{{reReview}}
{{plan}}{{consumers}}
{{alreadyFound}}

ASSIGNED LENS: **{{lens}}** (a {{lang}} diff)
SLICE: {{brief}}
{{catalogue}}{{strict}}{{sources}}{{mutants}}{{memory}}
