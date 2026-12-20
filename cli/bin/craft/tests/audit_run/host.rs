//! The controlled host CLI: which pending task a call is for — the one whose prompt lines (those
//! naming no plugin root, which the host spells) the prompt holds, the most of them winning — and
//! its answer as `MODE` says.

pub const HOST: &str = r#"
import fs from 'node:fs';
const args = process.argv.slice(2);
const at = process.env.FIXTURE;
const mode = process.env.MODE;
const codex = args.includes('exec');
const opencode = args[0] === 'run';
if (args[0] === '--version') { console.log('opencode v2.2.7'); process.exit(0); }
if (args[0] === 'serve') { console.log('server listening on http://127.0.0.1:42441'); await new Promise(() => {}); }
if (args[0] === 'debug') { console.log('[{"id":"review-task"},{"id":"memory-recall"}]'); process.exit(0); }
if (args[0] === 'agent' && args[1] === 'list') { console.log('review-task (primary)'); process.exit(0); }
if (args[0] === 'run' && args[1] === '--help') { console.log('--agent --format --title --model --variant'); process.exit(0); }
const agy = args.includes('--json-schema');
const message = agy ? JSON.parse(fs.readFileSync(0, 'utf8')).message.content
  : codex || opencode ? fs.readFileSync(0, 'utf8') : args.at(-1);
const state = JSON.parse(fs.readFileSync(process.env.RUN_DIR + '/state.json', 'utf8'));
const file = /^Read the file (.+?) and do/ms.exec(message);
// A task on craft's own agent (the memory recall's) carries its prompt in the message, not a file.
const prompt = agy || codex || !file ? message : fs.readFileSync(file[1], 'utf8');
// The pending task whose prompt lines (those naming no plugin root, which the host spells) the
// prompt holds, the most of them winning.
const lines = t => t.prompt.split('\n').filter(l => l.trim() && !l.includes('${'));
const task = state.tasks.filter(t => t.state === 'pending' && lines(t).every(l => prompt.includes(l)))
  .sort((a, b) => lines(b).length - lines(a).length)[0];
// A task's kind is flattened into it.
const kind = typeof task.kind === 'string' ? task : task.kind;
fs.appendFileSync(at + '/calls', JSON.stringify({cwd: process.cwd(), args, id: task.id, kind: kind.kind}) + '\n');
const RUN = process.env.RUN_DIR;
// `LOSE` takes from the binary what its next submit needs, so the step's response is lost: the
// run's lock (`lock`), or the save of its state (`save`); the run as it stands is left readable.
const lose = process.env.LOSE;
if (lose && fs.existsSync(RUN + '/state.json')) {
  if (lose === 'lock') { fs.rmSync(RUN + '/host-observed.lock', {force: true}); fs.mkdirSync(RUN + '/host-observed.lock', {recursive: true}); }
  if (lose === 'save') fs.mkdirSync(RUN + '/state.json.tmp', {recursive: true});
}
if (mode === 'limit') { console.error("You've hit your usage limit. Try again in 3 hours."); process.exit(1); }
if (mode === 'provider-error') { console.error('ERROR: We’re currently experiencing high demand, which may cause temporary errors.'); process.exit(1); }
if (mode === 'hang') {
  fs.writeFileSync(at + '/pid.tmp', String(process.pid));
  fs.renameSync(at + '/pid.tmp', at + '/pid');
  setTimeout(() => {}, 300000);
} else {
  const finding = {severity: 'Medium', title: 'a wrong condition', file: 'tool.py', line: 1, why: 'w', fix: 'f',
    blastRadius: '', source: '', ruleId: '', whereChecked: '', harmLevel: 'outage', harm: 'h'};
  let value;
  // A dimension answers as `DIM` says: `ok` (or unset) clean with its evidence, `die` exits 1,
  // `blocked` says it could not run, `medium` raises one Medium finding of its own.
  const dim = process.env.DIM || 'ok';
  if (kind.kind === 'recall') {
    value = {decisions: [], backend: 'fixture', why: 'empty store'};
  } else if (kind.kind === 'dimension') {
    if (dim === 'die') process.exit(1);
    value = {lens: kind.name, findings: dim === 'medium' && kind.name === 'architecture' ? [{...finding, title: 'a cycle'}] : [],
      evidence: 'Evidence: read the tracked files'};
    if (dim === 'blocked') value.blocked = {couldNotLook: true, what: 'cargo-audit not installed'};
    fs.appendFileSync(at + '/dimension-prompts', JSON.stringify({name: kind.name, agent: task.agentType ?? null, prompt}) + '\n');
  } else if (kind.kind === 'lens') {
    const found = mode === 'medium' || mode === 'unjudged';
    value = {lens: kind.lens, findings: found && !fs.existsSync(at + '/found') ? [finding] : []};
    if (found) fs.writeFileSync(at + '/found', '');
  } else {
    if (mode === 'unjudged') process.exit(1);
    value = {verdicts: kind.findings.map((_, index) => ({index, refuted: false, citedLineMatches: true,
      reachable: true, premiseSupported: true, behaviourIntended: false, narrowEdgeCase: false, testStrengthOnly: false, harmSupported: true,
      confirmedHarmLevel: 'outage', reason: 'observed'}))};
  }
  if (task.rubricFiles) value.rubricRead = task.rubricFiles.map(path => { fs.readFileSync(path, 'utf8'); return path; });
  if (dim === 'partial' && kind.kind === 'dimension' && kind.name === 'architecture') {
    value.findings = [{...finding, severity: 'High'}];
    value.rubricRead = [];
    value.blocked = {couldNotLook: true, what: 'installed rubric unread'};
  }
  const answer = JSON.stringify(value);
  if (agy) {
    if (mode === 'denied') console.error('Tool read_file requires approval. To allow it, add permissions.allow');
    const usage = {input_tokens: 100, output_tokens: 10, cache_read_tokens: 75, thinking_tokens: 8, total_tokens: 110};
    console.log(JSON.stringify({event: 'result', result: {status: 'SUCCESS', structured_output: value, usage}}));
  } else if (codex) fs.writeFileSync(args[args.indexOf('-o') + 1], answer);
  else if (opencode) {
    // `REFUSE`: a read outside the repository the host refused before the answer.
    if (process.env.REFUSE) console.log(JSON.stringify({type: 'tool_use', part: {tool: 'read',
      state: {status: 'error', input: {path: '/elsewhere/x'}, error: 'Permission denied: external_directory'}}}));
    console.log(JSON.stringify({type: 'text', part: {id: 'p', text: '```craft-answer\n' + answer + '\n```'}}));
  }
  else console.log('```craft-answer\n' + answer + '\n```');
}
"#;
