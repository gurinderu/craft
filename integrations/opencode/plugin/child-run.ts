// One child session, as the delegated tasks of the binary's runs run it (review-children.ts): `runChildSession` marks
// the child as the engine's while it runs — craft's hook at the moment of work stays silent there (work-hook.ts) — and
// unmarks it when it ends.
import type { ChildRequest, Host } from './host.ts'
import { PROCESS } from './process-wide.ts'

// The sessions this plugin's workflows are running now: craft's hook at the moment of work stays silent there. Kept for
// the whole process: a run outlives a reload of the plugin on 2.x.
export const ENGINE_SESSIONS = PROCESS.engineSessions
// Active child sessions' titles (`craft <kind>: <task.label>`), so light-agent.ts can apply task-specific turn caps.
export const SESSION_TITLES = PROCESS.titles

/** Run one child session to its end, marked as the engine's while it runs. */
export async function runChildSession(host: Host, req: ChildRequest): Promise<string> {
  let id: string | undefined
  try {
    return await host.runChild({
      ...req,
      onSession: session => {
        id = session
        ENGINE_SESSIONS.add(session)
        SESSION_TITLES.set(session, req.title)
        req.onSession?.(session)
      },
    })
  } finally {
    if (id !== undefined) {
      ENGINE_SESSIONS.delete(id)
      SESSION_TITLES.delete(id)
    }
  }
}
