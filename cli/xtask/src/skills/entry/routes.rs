//! The routes a host's body of the entry skill names in that host's own words, beside `craft:<slug>`: OpenCode's
//! and pi's bodies name a skill bare ("the `memory` skill") or by its path (`skills/memory`), a tool ("the `review`
//! tool") and a command (`/audit`), and each must be one the host ships, or a renamed skill leaves a dead route.

use std::collections::BTreeSet;
use std::io;
use std::path::Path;

use regex::Regex;

use super::super::inventory::names;
use super::super::{Report, SKILLS};
use crate::js;

/// What one host ships for its body to route to.
pub struct Host {
    pub body: &'static str,
    /// The host's own skills directory; a bare "`name` skill" is one of these, or of the checkout's when they load.
    own_skills: &'static str,
    /// Whether the host loads the checkout's skills as skills (pi reads them as files, by `skills/<name>`).
    loads_skills: bool,
    /// The file whose `name: '<tool>'` entries are the tools the host registers.
    tools: &'static str,
    /// The host's commands directory, `/name` → `<dir>/name.md`; none where a `/skill:<name>` is the only command.
    commands: Option<&'static str>,
}

pub const HOSTS: [Host; 2] = [
    Host {
        body: "integrations/opencode/skills/craft/SKILL.md",
        own_skills: "integrations/opencode/skills",
        loads_skills: true,
        tools: "integrations/opencode/plugin/tools.ts",
        commands: Some("integrations/opencode/commands"),
    },
    Host {
        body: "integrations/pi/skills/craft/SKILL.md",
        own_skills: "integrations/pi/skills",
        loads_skills: false,
        tools: "integrations/pi/pi-extension.mjs",
        commands: None,
    },
];

pub struct Routes {
    skill_list: Regex,
    ticked: Regex,
    tool: Regex,
    command: Regex,
    pi_skill: Regex,
    path: Regex,
    tool_name: Regex,
}

fn set(re: &Regex, text: &str) -> BTreeSet<String> {
    re.captures_iter(text)
        .filter_map(|m| m.get(1).map(|s| s.as_str().to_owned()))
        .collect()
}

fn subdirs(dir: &Path) -> io::Result<BTreeSet<String>> {
    let all = names(dir, "", false)?;
    Ok(all.into_iter().filter(|d| dir.join(d).is_dir()).collect())
}

impl Routes {
    pub fn new() -> Result<Self, regex::Error> {
        let slug = "[a-z][a-z0-9-]*";
        Ok(Self {
            skill_list: Regex::new(&format!(
                r"((?:`{slug}`(?:, | or | and ))*`{slug}`) skills?(?-u:\b)"
            ))?,
            ticked: Regex::new(&format!("`({slug})`"))?,
            tool: Regex::new(r"`([a-z][a-z0-9_-]*)` tool(?-u:\b)")?,
            command: Regex::new(&format!("`/({slug})`"))?,
            pi_skill: Regex::new(&format!("`/skill:({slug})`"))?,
            path: Regex::new(&format!("`{SKILLS}/({slug})`"))?,
            tool_name: Regex::new(&format!(r"name:{}*'([a-z][a-z0-9_-]*)'", js::SPACE))?,
        })
    }

    /// The bare skill names `src` routes to: each backticked name in a list that ends in "skill".
    fn skills(&self, src: &str) -> BTreeSet<String> {
        let lists = self.skill_list.captures_iter(src).filter_map(|m| m.get(1));
        lists.flat_map(|l| set(&self.ticked, l.as_str())).collect()
    }

    /// Each route of `host`'s body `src` that names nothing the host ships; `checkout` the checkout's skills.
    pub fn dead(
        &self,
        root: &Path,
        host: &Host,
        src: &str,
        checkout: &[String],
        report: &mut Report,
    ) {
        let mut dead = Vec::new();
        let own = subdirs(&root.join(host.own_skills));
        let own = own.unwrap_or_else(|e| {
            report.fail(host.own_skills, [format!("cannot be listed: {e}")]);
            BTreeSet::new()
        });
        let loaded = |s: &String| own.contains(s) || host.loads_skills && checkout.contains(s);
        for s in self.skills(src).iter().filter(|s| !loaded(s)) {
            dead.push(format!(
                "routes to the skill `{s}`, which this host does not load"
            ));
        }
        for s in set(&self.path, src)
            .iter()
            .filter(|s| !checkout.contains(s))
        {
            dead.push(format!("routes to `{SKILLS}/{s}`, which is no skill"));
        }
        let tools = match js::read(&root.join(host.tools)) {
            Ok(text) => set(&self.tool_name, &text),
            Err(e) => {
                report.fail(host.tools, [format!("cannot be read: {e}")]);
                BTreeSet::new()
            }
        };
        for t in set(&self.tool, src).difference(&tools) {
            dead.push(format!(
                "routes to the tool `{t}`, which {} does not register",
                host.tools
            ));
        }
        let commands = set(&self.command, src);
        for c in &commands {
            let file = host.commands.map(|d| root.join(d).join(format!("{c}.md")));
            if !file.is_some_and(|f| f.is_file()) {
                dead.push(format!(
                    "routes to the command `/{c}`, which this host does not ship"
                ));
            }
        }
        for s in set(&self.pi_skill, src)
            .iter()
            .filter(|s| !own.contains(*s))
        {
            dead.push(format!(
                "routes to the command `/skill:{s}`, which this host does not load"
            ));
        }
        report.fail(host.body, dead);
    }
}
