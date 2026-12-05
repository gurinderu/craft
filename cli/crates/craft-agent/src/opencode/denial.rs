//! A tool use `opencode run` refused before it ran, as its `tool_use` event tells it (opencode
//! 2.4.3, observed: `part.state.status` `error`, `part.state.error` `Permission denied:
//! <permission>`, the tool's `part.state.input`; realm @nick/craft, nodes #502, #857).

use serde_json::Value;

use super::stream::str_at;

/// A tool use the host refused before it ran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Denial {
    pub tool: String,
    /// The path, command or pattern it was aimed at, "" when its input names none.
    pub target: String,
    /// The permission its error names (`external_directory`), "" when it names none.
    pub permission: String,
}

impl Denial {
    /// The refusal as `Tool(command or path)`, as a reply's denials are listed.
    #[must_use]
    pub fn described(&self) -> String {
        format!("{}({})", self.tool, self.target)
    }

    /// What was refused, in words: `<permission> for <target>`.
    #[must_use]
    pub fn said(&self) -> String {
        let permission = if self.permission.is_empty() {
            "a permission"
        } else {
            &self.permission
        };
        let target = if self.target.is_empty() {
            &self.tool
        } else {
            &self.target
        };
        format!("{permission} for {target}")
    }
}

/// Each refusal of `denials` in words ([`Denial::said`]), a refusal met again named once.
#[must_use]
pub fn said_once(denials: &[Denial]) -> Vec<String> {
    each_once(denials.iter().map(Denial::said))
}

/// `items` in order, one met again left out.
#[must_use]
pub fn each_once<T: PartialEq>(items: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut once: Vec<T> = Vec::new();
    for item in items {
        if !once.contains(&item) {
            once.push(item);
        }
    }
    once
}

/// The words a refused tool use's error opens with.
const DENIED: &str = "Permission denied";

/// The refusal a `tool_use` event's part tells, `None` when its tool use was not refused.
pub(super) fn denial_of(part: &Value) -> Option<Denial> {
    let state = part.get("state")?;
    if str_at(state, "status") != "error" {
        return None;
    }
    let permission = str_at(state, "error").strip_prefix(DENIED)?;
    let input = state.get("input").unwrap_or(&Value::Null);
    let target = ["path", "filePath", "command", "pattern"]
        .into_iter()
        .map(|k| str_at(input, k))
        .find(|t| !t.is_empty())
        .unwrap_or_default();
    Some(Denial {
        tool: str_at(part, "tool").to_owned(),
        target: target.to_owned(),
        permission: permission.trim_start_matches(':').trim().to_owned(),
    })
}
