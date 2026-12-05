//! What `craft init` asks the code graph and says of it (realm @nick/craft, node #529).

use std::path::Path;

use super::Cbm;

use crate::project::{CodeGraph, GraphState};

/// How a graph newly indexing this repository is recorded so a review asks it: a write keeps
/// only the points, CI entries and lenses it is given.
pub const RECORD: &str = "record it with `craft init --write` and every point, CI entry and lens to \
                          keep (`craft init --propose` lists them)";

/// What `craft init` finds: whether `tool` answers and which project indexes the repository.
///
/// `roots` are the repository's top level and, for a linked worktree, its main checkout; `own` is
/// craft's own project of it, or why it could not be named. A project at a root comes before
/// craft's own.
#[must_use]
pub fn probe(tool: &str, roots: &[String], own: Result<&str, &str>) -> CodeGraph {
    let cbm = Cbm::new(tool);
    let state = match cbm.project_of(roots, own.ok()) {
        Err(why) => GraphState::Unavailable {
            note: why.to_string(),
        },
        Ok(None) => GraphState::Unindexed {
            note: unindexed(roots, own),
        },
        Ok(Some(project)) => GraphState::Indexed { project },
    };
    CodeGraph {
        tool: tool.to_owned(),
        state,
    }
}

/// Why no project of the repository was found: none at its `roots` (or none of them could be
/// read) and none named `own` (or why it could not be named).
fn unindexed(roots: &[String], own: Result<&str, &str>) -> String {
    let at = roots.join(" or ");
    match (at.is_empty(), own) {
        (false, Ok(own)) => format!("no project indexes {at} nor is named {own}"),
        (false, Err(why)) => {
            format!("no project indexes {at}, and craft's own project could not be named ({why})")
        }
        (true, Ok(own)) => {
            format!("no root of this repository could be read, and no project is named {own}")
        }
        (true, Err(why)) => format!(
            "no root of this repository could be read, and craft's own project could not be \
             named ({why})"
        ),
    }
}

/// How long a review waits for a code graph no profile records to answer.
const ANSWERS_WITHIN: std::time::Duration = std::time::Duration::from_secs(5);

/// Whether `tool` answers `list_projects` within a short bound: a review then asks it though no
/// profile records it (realm @nick/craft, node #529).
///
/// # Errors
/// Why it did not answer.
pub fn answers(tool: &str) -> Result<(), super::CbmError> {
    let cbm = Cbm {
        timeout: ANSWERS_WITHIN,
        ..Cbm::new(tool)
    };
    cbm.call(
        "list_projects",
        serde_json::json!({"limit": 1}),
        ANSWERS_WITHIN,
    )
    .map(drop)
}

/// What `tool` says now of the repository at `cwd`, from one look: the graph and its line for
/// the reviewer.
#[must_use]
pub fn look(tool: &str, cwd: &Path) -> (CodeGraph, String) {
    let roots = roots_of(cwd);
    let own = crate::consumers::craft_project(cwd).map_err(|e| e.to_string());
    let own = own.as_deref().map_err(String::as_str);
    let graph = probe(tool, &roots, own);
    let says = said(&graph, own.ok());
    (graph, says)
}

/// The roots the graph may know the repository at `cwd` by: its top level and, for a linked
/// worktree, the main checkout beside the shared git directory.
#[must_use]
pub fn roots_of(cwd: &Path) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(top) = crate::git::toplevel(cwd) {
        out.push(top.display().to_string());
    }
    let main = crate::git::common_dir(cwd).ok().and_then(|c| {
        let p = Path::new(&c);
        (p.file_name()? == ".git").then(|| p.parent().map(|d| d.display().to_string()))?
    });
    out.extend(main.filter(|m| !out.contains(m)));
    out
}

/// What `craft init` says of `g`, a line for the reviewer.
///
/// `own` names craft's own project of the repository. A review indexes the checkout it reads
/// itself, so a graph that indexes no project of the repository yet is asked too.
#[must_use]
pub fn said(g: &CodeGraph, own: Option<&str>) -> String {
    match &g.state {
        GraphState::Indexed { project } if own == Some(project.as_str()) => format!(
            "{} answers and indexes this repository as {project}, craft's own project, which a \
             review moves to the checkout it reads and indexes before it adds its callers to the \
             consumers list",
            g.tool
        ),
        GraphState::Indexed { project } => format!(
            "{} answers and indexes this repository as {project}, which a review leaves alone: it \
             indexes the checkout it reads under craft's own project and adds its callers to the \
             consumers list",
            g.tool
        ),
        GraphState::Unindexed { note } => format!(
            "{} answers and indexes no project of this repository yet ({note}): a review indexes \
             the checkout it reads itself and adds its callers to the consumers list",
            g.tool
        ),
        GraphState::Unavailable { note } => format!(
            "{} is not available ({note}): the consumers list is built from name search alone",
            g.tool
        ),
        GraphState::Unreadable { note } => format!(
            "{} cannot be read from the profile ({note}): the consumers list is built from name \
             search alone",
            g.tool
        ),
    }
}
