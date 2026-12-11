//! Identity-based selection and expansion, independent of terminal geometry.

use std::collections::HashSet;
use std::path::PathBuf;

/// A run, project, phase or attempt. Keys survive refresh and reorder.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Node {
    pub key: String,
    pub label: String,
    pub detail: String,
    pub status: String,
    pub live: bool,
    pub report: Option<PathBuf>,
    pub children: Vec<Self>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Overview {
    pub projects: Vec<Node>,
    pub warnings: Vec<String>,
    pub history_note: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Active,
    History,
    All,
}

impl Mode {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Active => "Active",
            Self::History => "History",
            Self::All => "All",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub node: Node,
    pub depth: usize,
    pub parent: Option<String>,
    pub expanded: bool,
}

/// View-only state. There is deliberately no execution handle here.
#[derive(Debug, Default)]
pub struct Browser {
    pub data: Overview,
    pub mode: Mode,
    pub query: String,
    pub searching: bool,
    pub selected: Option<String>,
    pub collapsed: HashSet<String>,
    pub details: bool,
    pub detail_scroll: u16,
    pub report_text: Option<String>,
    pub warning: String,
    pub offset: usize,
    pub history_page: usize,
}

impl Browser {
    #[must_use]
    pub fn new(mode: Mode) -> Self {
        Self {
            mode,
            ..Self::default()
        }
    }

    pub fn refresh(&mut self, data: Overview) {
        self.warning = data.warnings.join(" | ");
        self.data = data;
        self.reselect();
    }

    pub(super) fn reselect(&mut self) {
        let rows = self.rows();
        if !rows
            .iter()
            .any(|r| Some(&r.node.key) == self.selected.as_ref())
        {
            self.selected = rows.first().map(|r| r.node.key.clone());
            self.report_text = None;
        }
    }

    #[must_use]
    pub fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        let query = self.query.to_lowercase();
        for project in &self.data.projects {
            let mut p = project.clone();
            p.children.retain(|r| self.keeps(r, &query));
            if !p.children.is_empty() {
                self.flatten(&p, 0, None, &mut rows);
            }
        }
        rows
    }

    fn keeps(&self, run: &Node, query: &str) -> bool {
        let mode = match self.mode {
            Mode::Active => run.live,
            Mode::History => !run.live,
            Mode::All => true,
        };
        mode && contains(run, query)
    }

    fn flatten(&self, node: &Node, depth: usize, parent: Option<String>, rows: &mut Vec<Row>) {
        let expanded = !self.collapsed.contains(&node.key);
        rows.push(Row {
            node: node.clone(),
            depth,
            parent,
            expanded,
        });
        if expanded {
            for child in &node.children {
                self.flatten(child, depth + 1, Some(node.key.clone()), rows);
            }
        }
    }
}

fn contains(node: &Node, query: &str) -> bool {
    node.label.to_lowercase().contains(query)
        || node.detail.to_lowercase().contains(query)
        || node.children.iter().any(|n| contains(n, query))
}

/// Stored output is data, never terminal control sequences: line by line, every control character
/// and invisible format character spelled as `\uXXXX` by craft's one cleaner
/// ([`craft_store::plain::visible_lines`]), so a path or a branch a reviewed repository chose is
/// read, not obeyed (realm @nick/craft, node #884).
#[must_use]
pub fn safe_text(text: &str) -> String {
    craft_store::plain::visible_lines(text)
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

#[cfg(test)]
mod interaction_tests;
