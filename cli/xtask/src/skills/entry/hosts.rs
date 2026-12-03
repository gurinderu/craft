//! The hosts whose body of the entry skill names routes in their own words (`super::routes`): where each body lies,
//! what the host ships for it to route to, and what the host itself has.

use crate::materialize::SKIPPED_SKILLS;

/// What one host ships for its body to route to.
pub struct Host {
    pub body: &'static str,
    /// The host's own skills directory; a bare "`name` skill" is one of these, or of the checkout's when they load.
    pub own_skills: &'static str,
    /// Whether the host loads the checkout's skills as skills (pi reads them as files, by `skills/<name>`).
    pub loads_skills: bool,
    /// The file whose `name: '<tool>'` entries are the tools the host registers.
    pub tools: &'static str,
    /// The host's commands directory, `/name` → `<dir>/name.md`; none where a `/skill:<name>` is the only command.
    pub commands: Option<&'static str>,
    /// The checkout's skills the host's package leaves out.
    pub skipped: &'static [&'static str],
    /// The tools and commands the host itself has, which a body may name beside craft's.
    pub builtin_tools: &'static [&'static str],
    pub builtin_commands: &'static [&'static str],
}

/// OpenCode's own tools: 2.x's as `opencode debug agents` lists their permissions (2.4.3: read, edit, glob, grep,
/// shell, skill, subagent), and 1.x's bash, write and task, which `integrations/opencode/plugin/plugin-content.ts`
/// maps onto them.
const OPENCODE_TOOLS: [&str; 10] = [
    "bash", "edit", "glob", "grep", "read", "shell", "skill", "subagent", "task", "write",
];
/// OpenCode 2.x's own `/review`, beside which craft's command is `/craft-review`.
const OPENCODE_COMMANDS: [&str; 1] = ["review"];

pub const HOSTS: [Host; 2] = [
    Host {
        body: "integrations/opencode/skills/craft/SKILL.md",
        own_skills: "integrations/opencode/skills",
        loads_skills: true,
        tools: "integrations/opencode/plugin/tools.ts",
        commands: Some("integrations/opencode/commands"),
        skipped: &SKIPPED_SKILLS,
        builtin_tools: &OPENCODE_TOOLS,
        builtin_commands: &OPENCODE_COMMANDS,
    },
    Host {
        body: "integrations/pi/skills/craft/SKILL.md",
        own_skills: "integrations/pi/skills",
        loads_skills: false,
        tools: "integrations/pi/pi-extension.mjs",
        commands: None,
        skipped: &[],
        builtin_tools: &[],
        builtin_commands: &[],
    },
];
