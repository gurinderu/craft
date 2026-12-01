// Identity carried by the host, never inferred from create/prompt settings (realm @nick/craft, #825).
import type { ChildRequest } from './host.ts'
import type { V2Context } from './opencode-v2.js'
import { field } from './host-v1-read.ts'

const named = (value: unknown): value is string => typeof value === 'string' && value.length > 0

/** Observe only this child's step requests, on the pinned context hook (#697). */
export async function observeIdentity(ctx: V2Context, id: string, notify: ChildRequest['onIdentity']): Promise<() => Promise<void>> {
  if (!notify) return async () => {}
  try {
    const registration = await ctx.session.hook('context', input => {
      if (input.sessionID !== id) return
      try {
        const { model, agent } = input
        if (!model.providerID || !model.id) return
        notify({
          ...(agent ? { actual_agent: agent } : {}),
          actual_models: [`${model.providerID}/${model.id}${model.variant ? `#${model.variant}` : ''}`],
          identity_source: 'opencode context request',
        })
      } catch {
        // Observation must never fail a model request; absent evidence stays unknown.
      }
    })
    return async () => {
      await registration.dispose().catch(() => undefined)
    }
  } catch {
    return async () => {}
  }
}

/** The 1.x prompt's assistant response, not its user's model selection (#719). */
export function responseIdentity(response: unknown, notify: ChildRequest['onIdentity']): void {
  const root: unknown = Array.isArray(response) ? response.at(-1) : response
  const info = field(field(root, 'data') ?? root, 'info')
  if (field(info, 'role') !== 'assistant') return
  const provider = field(info, 'providerID')
  const model = field(info, 'modelID')
  const agent = field(info, 'agent')
  if (!named(provider) || !named(model)) return
  notify?.({
    ...(named(agent) ? { actual_agent: agent } : {}),
    actual_models: [`${provider}/${model}`],
    identity_source: 'opencode assistant response',
  })
}
