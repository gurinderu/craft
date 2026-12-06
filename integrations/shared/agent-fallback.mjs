// When a craft agent type (craft:rust-reviewer, craft:review-task, …) is not registered in the session —
// typically the craft plugin is not enabled in that project — an engine runs the work on the generic
// subagent instead. That keeps the run going, but without the agent's rubric. This is the ONE way the
// engines recognise that case (realm @nick/craft #113, #116), through integrations/shared/agent-type-fallback.mjs; pure.

// Only an error about the AGENT TYPE counts: a missing model, a file or tool not found inside the agent,
// or an HTTP 404 also say "not found", and an "install the plugin" line for those would send the
// operator to the wrong fix. Observed from the session's Agent tool for an unregistered type:
// "Agent type 'craft:rust-reviewer' not found. Available agents: …" (realm @nick/craft #152); what the
// workflow sandbox's agent() throws for it is not yet observed, so a "not found" this does not match
// still falls back softly rather than killing the work.
/** @param {unknown} msg @param {string} [agentTypeName] */
export function isAgentTypeMissing(msg, agentTypeName) {
  const m = String(msg ?? '')
  return /not found/i.test(m) && (/agent type/i.test(m) || (!!agentTypeName && m.includes(agentTypeName)))
}
