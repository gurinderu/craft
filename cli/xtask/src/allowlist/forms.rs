//! The two forms a gate step's line may take, and the one form of `gate`; nothing is parsed beyond them.

use crate::gate::takes_base;
use crate::justfile::Recipe;
use crate::keys::Keys;

/// What a gate line runs.
#[derive(Debug, PartialEq, Eq)]
pub enum Form<'a> {
    /// `npm run --silent <script>`, a `package.json` script.
    Script(&'a str),
    /// `cd cli && cargo xtask <check>`, one of xtask's own checks; `… ${1:+--base "$1"}` for one that takes the base.
    Xtask(&'a str),
    /// `cd cli && cargo xtask gate "$@"`, the gate's runner.
    Gate,
}

/// The recipe `just gate` runs.
pub const ENTRY: &str = "gate";

/// xtask's own checks a gate step may run.
pub const XTASK_CHECKS: [&str; 10] = [
    "gate-steps",
    "check-js-boundary",
    "check-js-scope",
    "check-workflow-size",
    "check-evals",
    "check-mutation-floor",
    "check-skills",
    "check-skill-examples",
    "check-delivery-parity",
    "check-workflows",
];

/// The checks that take the gate's base, each always handed it in the one spelling `{XTASK}<check>{BASE}`.
pub const BASE_CHECKS: [&str; 1] = ["check-mutation-floor"];

const SCRIPT: &str = "npm run --silent ";
const XTASK: &str = "cd cli && cargo xtask ";
/// The base, handed on when the gate gives one.
const BASE: &str = " ${1:+--base \"$1\"}";
const GATE: &str = "cd cli && cargo xtask gate \"$@\"";

/// The form of `recipe`'s one line: `gate`'s own for the recipe `gate`, else one of the two a step may take.
pub fn form<'a>(recipe: &Recipe, line: &'a str, keys: &Keys) -> Result<Form<'a>, String> {
    let line = line.trim();
    if recipe.name == ENTRY {
        let variadic = recipe.param_words.iter().any(|w| w.starts_with(['*', '+']));
        return (line == GATE && variadic)
            .then_some(Form::Gate)
            .ok_or_else(|| format!("`gate` is exactly `{GATE}`, in a recipe taking `*args`"));
    }
    if let Some(script) = line.strip_prefix(SCRIPT).filter(|s| keys.has_script(s)) {
        return hands_on_base(recipe, None).map(|()| Form::Script(script));
    }
    if let Some(rest) = line.strip_prefix(XTASK) {
        let (check, base) = rest.strip_suffix(BASE).map_or((rest, false), |c| (c, true));
        if XTASK_CHECKS.contains(&check) {
            return hands_on_base(recipe, Some((check, base))).map(|()| Form::Xtask(check));
        }
    }
    Err(format!(
        "not one of the two forms: `{SCRIPT}<package.json script>` or `{XTASK}<{}>` (`{XTASK}<{}>{BASE}` to take the base)",
        XTASK_CHECKS.join("|"),
        BASE_CHECKS.join("|")
    ))
}

/// Whether the base goes where it must: a recipe that takes `base` hands it, in the base form, to a check that takes
/// it, and only such a recipe and such a check use the form. `check` is the xtask check and whether its line carries
/// the base form; `None` for a script, which takes no base.
fn hands_on_base(recipe: &Recipe, check: Option<(&str, bool)>) -> Result<(), String> {
    let (name, given) = check.unwrap_or_default();
    let takes = BASE_CHECKS.contains(&name);
    if given && !takes_base(recipe) {
        return Err("the base form in a recipe that takes no `base`".to_owned());
    }
    if given && !takes {
        return Err(format!(
            "the base form for `{name}`, which takes no base — only `{}` does",
            BASE_CHECKS.join("`, `")
        ));
    }
    if takes && !given {
        return Err(format!("`{name}` takes the base: `{XTASK}{name}{BASE}`"));
    }
    if takes_base(recipe) && !given {
        return Err(format!(
            "a recipe that takes `base` hands it on: `{XTASK}<{}>{BASE}`",
            BASE_CHECKS.join("|")
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
