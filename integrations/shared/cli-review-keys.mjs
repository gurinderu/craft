// What the review driver (integrations/shared/cli-review-steps.mjs) reads of the engine's arguments itself before the
// binary judges them whole (integrations/shared/cli-step-args.mjs; realm @nick/craft, node #562): the parent engine
// that launched the run (`_via`), whose run's tokens its own record covers; and a text's control characters, which no
// line the driver hands an agent may carry.

/** The parent engine's name `_via` gives, '' when absent, null when it is no engine name. @param {unknown} v @returns {string | null} */
export const viaName = v => (v == null ? '' : typeof v === 'string' && /^[\w.:-]{0,64}$/.test(v) ? v : null)

/** Whether `s` holds a control character. @param {string} s */
export const hasControl = s => Array.from(s).some(c => c.charCodeAt(0) < 0x20 || c.charCodeAt(0) === 0x7f)
