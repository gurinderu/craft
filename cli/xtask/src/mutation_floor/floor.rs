//! The form of integrations/shared/mutation-floor.json — the weekly Stryker run's floor (`break`) and what it is
//! measured over (`mutate`) — and what lowers it against the base. The same form as
//! integrations/shared/mutation-floor.mjs reads for the Stryker config, which stays there: the config imports it.

use serde_json::Value;

pub const FILE: &str = "integrations/shared/mutation-floor.json";

#[derive(Debug, Clone, PartialEq)]
pub struct Floor {
    pub score: f64,
    pub mutate: Vec<String>,
}

fn is_exclusion(glob: &str) -> bool {
    glob.starts_with('!')
}

/// Stryker applies `mutate` in order: an exclusion unmarks the files marked before it, and an include after it
/// marks them again. So the includes come first and every exclusion after them — then the measured set is the
/// includes minus the exclusions whatever their order, and comparing the globs as sets is sound.
fn mutate(v: Option<&Value>) -> Option<Vec<String>> {
    let globs: Vec<String> = v?
        .as_array()?
        .iter()
        .map(|g| g.as_str().filter(|g| !g.is_empty()).map(str::to_owned))
        .collect::<Option<_>>()?;
    let last_include = globs.iter().rposition(|g| !is_exclusion(g))?;
    let before = globs.get(..last_include).unwrap_or_default();
    (!before.iter().any(|g| is_exclusion(g))).then_some(globs)
}

/// The floor file's contents as a floor, or why not: `{ "break": <0..100>, "mutate": [<include>, …, <!exclusion>, …] }`.
pub fn parse(text: &str) -> Result<Floor, String> {
    let object = serde_json::from_str::<Value>(text).ok();
    let object = object.as_ref().and_then(Value::as_object);
    let score = object
        .and_then(|o| o.get("break"))
        .and_then(Value::as_f64)
        .filter(|b| (0.0..=100.0).contains(b));
    let globs = mutate(object.and_then(|o| o.get("mutate")));
    match (score, globs) {
        (Some(score), Some(mutate)) => Ok(Floor { score, mutate }),
        _ => Err(format!(
            "{FILE} must be {{ \"break\": <a percentage, 0 to 100>, \"mutate\": [<a glob to include>, …, <a \"!\" exclusion after them all>, …] }}"
        )),
    }
}

/// A base's `mutate` in the current layout: before the move into integrations/, the one broad include `lib/**/*.mjs`
/// also covered pi, and every other glob named lib/ for integrations/shared/ (realm @nick/craft, nodes #562, #167).
pub fn scope(globs: &[String]) -> Vec<String> {
    globs
        .iter()
        .flat_map(|g| {
            if g == "lib/**/*.mjs" {
                return [
                    "integrations/shared/**/*.mjs",
                    "integrations/pi/pi-extension.mjs",
                    "!integrations/shared/config/**",
                    "!integrations/shared/fixtures/**",
                ]
                .map(str::to_owned)
                .to_vec();
            }
            let (bang, rest) = g.strip_prefix('!').map_or(("", g.as_str()), |r| ("!", r));
            vec![
                rest.strip_prefix("lib/")
                    .map_or_else(|| g.clone(), |r| format!("{bang}integrations/shared/{r}")),
            ]
        })
        .collect()
}

/// What lowers the floor in `head` against `base` (none when the base has no floor file): a lower score, an
/// include dropped from `mutate`, an exclusion added to it.
pub fn problems(head: &Floor, base: Option<&Floor>) -> Vec<String> {
    let Some(base) = base else {
        return Vec::new();
    };
    let base_mutate = scope(&base.mutate);
    let mut out = Vec::new();
    if head.score < base.score {
        out.push(format!(
            "{FILE} lowers the mutation floor from {} to {} — it may only rise: raise the score instead",
            base.score, head.score
        ));
    }
    for g in base_mutate
        .iter()
        .filter(|g| !is_exclusion(g) && !head.mutate.contains(g))
    {
        out.push(format!(
            "{FILE} drops {g} from `mutate` — what the floor is measured over may only widen"
        ));
    }
    for g in head
        .mutate
        .iter()
        .filter(|g| is_exclusion(g) && !base_mutate.contains(g))
    {
        out.push(format!(
            "{FILE} adds the exclusion {g} to `mutate` — what the floor is measured over may only widen"
        ));
    }
    out
}
