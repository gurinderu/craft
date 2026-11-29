//! The comparison: each paired agent's reach per requirement group in both directions, each agent shipped on one
//! side excused by name (realm @nick/craft, node #57).

use super::agents::Agents;
use super::form::{exemptions_form_problems, requirements_form_problems};
use super::reach::reported;
use super::sweeps::{dead_exemptions, dead_unpaired, orphans};
use super::tables::{Group, Tables, lookup};

use super::{PORT, ROOT};

/// What a run found, and whether a malformed table stopped it before anything was compared.
#[derive(Debug, PartialEq, Eq)]
pub struct Described {
    pub problems: Vec<String>,
    pub malformed: bool,
}

/// The whole comparison; a malformed table is reported alone, since what is read through it cannot be trusted.
pub fn describe(root: &Agents, port: &Agents, t: &Tables<'_>) -> Described {
    let mut malformed = requirements_form_problems(t.requirements);
    malformed.extend(exemptions_form_problems(t.exemptions));
    if !malformed.is_empty() {
        return Described {
            problems: malformed,
            malformed: true,
        };
    }
    let mut problems = dead_unpaired(root, port, t.unpaired);
    problems.extend(dead_exemptions(root, port, t));
    problems.extend(orphans(root, port, t.port_only));
    for (name, body) in root.iter() {
        problems.extend(agent_pair(name, body, port, t));
    }
    Described {
        problems,
        malformed: false,
    }
}

/// One root agent: ported or excused (and the excuse not outliving the port), then each group compared.
fn agent_pair(name: &str, body: &str, port: &Agents, t: &Tables<'_>) -> Vec<String> {
    let excuse = lookup(t.unpaired, name).filter(|e| !e.is_empty());
    let Some(port_body) = port.get(name) else {
        return match excuse {
            Some(_) => Vec::new(),
            None => vec![format!(
                "{ROOT}{name}.md ships only for Claude Code — add {PORT}{name}.md, or record it in UNPAIRED_BY_DESIGN with the reason"
            )],
        };
    };
    let mut problems: Vec<String> = excuse.into_iter().map(|e| {
        format!("{ROOT}{name}.md is listed in UNPAIRED_BY_DESIGN (\"{e}\") but {PORT}{name}.md now exists — drop the entry")
    }).collect();
    let exempted = lookup(t.exemptions, name);
    for (group_name, group) in t.requirements {
        let exemption = exempted.and_then(|e| lookup(e, group_name));
        problems.extend(compare_group(
            name,
            group_name,
            group,
            (body, port_body),
            exemption,
        ));
    }
    problems
}

/// One (agent, group) cell: the keys one side reaches and the other does not, both ways; an exemption silences the
/// whole cell until both sides reach the group identically, when it goes stale itself.
fn compare_group(
    name: &str,
    group_name: &str,
    group: Group<'_>,
    (body, port_body): (&str, &str),
    exemption: Option<&str>,
) -> Vec<String> {
    let (here, there) = (reported(body, group), reported(port_body, group));
    let only_root: Vec<&str> = here
        .iter()
        .filter(|k| !there.contains(k))
        .copied()
        .collect();
    let only_port: Vec<&str> = there
        .iter()
        .filter(|k| !here.contains(k))
        .copied()
        .collect();
    if let Some(reason) = exemption {
        let stale = only_root.is_empty() && only_port.is_empty() && !here.is_empty();
        return if stale {
            vec![format!(
                "{name}: REQUIREMENT_EXEMPTIONS excuses the \"{group_name}\" group (\"{reason}\") but both deliveries now reach its content identically — the entry excuses nothing; drop the entry"
            )]
        } else {
            Vec::new()
        };
    }
    let one_sided = |keys: &[&str], from: &str, to: &str| {
        (!keys.is_empty()).then(|| format!("{name}: {from} can report {} and {to} cannot — the \"{group_name}\" group's content is reachable in one delivery and not the other", keys.join(", ")))
    };
    [
        one_sided(&only_root, ROOT, PORT),
        one_sided(&only_port, PORT, ROOT),
    ]
    .into_iter()
    .flatten()
    .collect()
}
