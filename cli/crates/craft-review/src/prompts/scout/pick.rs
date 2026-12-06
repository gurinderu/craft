//! What the scout is told a small change's pick must hold (realm @nick/craft, node #844).

use crate::content::{self, ContentError, vars};
use crate::profile::Profile;
use crate::prompts::PromptContext;

/// What a small change's pick holds at least, of `listed` lenses the scout is shown, and the
/// instruction to include the profile's safety lens: two and the lens, unless the reviewer's
/// allowed list (realm @nick/craft, node #844) holds fewer or does not name it. A list that hides
/// none of the roster tells the scout what no list tells it (node #899).
pub(super) fn small_pick(
    ctx: &PromptContext,
    profile: &Profile,
    listed: usize,
) -> Result<(String, String), ContentError> {
    let applied = ctx.allowed.as_ref().filter(|a| !a.widened);
    let cuts = applied.filter(|_| listed < profile.lenses.len());
    let minimum = cuts.map_or(2, |_| listed.min(2));
    let safety = applied.is_none_or(|a| a.names(&profile.id, &profile.safety_lens));
    let pick = if safety {
        content::prompt(
            "scout-safety-pick",
            &vars([
                ("safetyLens", profile.safety_lens.clone()),
                ("securityHints", profile.security_hints.clone()),
            ]),
        )?
    } else {
        String::new()
    };
    Ok((minimum.to_string(), pick))
}
