// The developer plugin's entry on OpenCode 2.x: it registers the skills laid beside it, and nothing else — no tool,
// agent, command, hook or event (realm @nick/craft, node #924). 2.x reads no skills folder inside a package (#514), so
// a package of skills needs a plugin to hand them over. `cargo xtask materialize-opencode --plugin developer` lays it
// with the skills marked for the developer plugin (cli/xtask/src/materialize/opencode.rs); no release publishes that
// package yet. Nothing is caught here: OpenCode itself lists a plugin as failed, with why, when its setup throws and
// when the editor refuses a skill after the setup is done (both seen on 2.7.0).
import { INSTALL_ROOT } from './lens-permissions.ts'
import { skillsUnder } from './plugin-content.ts'
import type { V2Context } from './opencode-v2.js'

export default {
  // Not the review plugin's (index.ts): OpenCode tells plugins apart by it.
  id: 'craft-developer',
  setup: async (ctx: Pick<V2Context, 'skill'>): Promise<() => Promise<void>> => {
    const skills = skillsUnder(INSTALL_ROOT)
    const registration = await ctx.skill.transform(editor => {
      for (const skill of skills) editor.add(skill)
    })
    return () => registration.dispose()
  },
}
