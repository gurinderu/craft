//! The scan itself: each skill with every Markdown file under it, each agent, each authored engine, and the prose
//! docs and manifests the decoupling from other plugins covers.

use std::collections::{BTreeSet, VecDeque};
use std::io;
use std::path::{Path, PathBuf};

use super::frontmatter::{BODY_MAX_LINES, lint_agent, lint_skill};
use super::inventory::names;
use super::launch::{Known, prose_sites};
use super::refs::{FOREIGN, unresolved};
use super::{AGENTS, Patterns, Report, SKILLS};
use crate::js;

const ENGINES: &str = "integrations/claude-code/src";

pub struct Scan<'a> {
    pub root: &'a Path,
    pub patterns: &'a Patterns,
    pub known: &'a BTreeSet<String>,
    pub launch: &'a Known,
    pub skills: &'a [String],
}

/// Every `.md` path under `dir`, relative to it, as Node's recursive `readdirSync` walks: breadth first, each
/// directory's entries by name, a symlinked directory followed.
pub fn md_files(dir: &Path) -> io::Result<Vec<String>> {
    let mut out = Vec::new();
    let mut queue = VecDeque::from([PathBuf::new()]);
    while let Some(rel) = queue.pop_front() {
        for name in names(&dir.join(&rel), "", false)? {
            let child = rel.join(&name);
            if name.ends_with(".md") {
                out.push(child.to_string_lossy().into_owned());
            }
            if dir.join(&child).is_dir() {
                queue.push_back(child);
            }
        }
    }
    Ok(out)
}

impl Scan<'_> {
    pub fn all(&self, agents: &[String], report: &mut Report) {
        for s in self.skills {
            self.skill(s, report);
        }
        for a in agents {
            self.agent(a, report);
        }
        self.engines(report);
        super::docs::check(self, report);
        super::entry::check(self, report);
        super::deliveries::check(self, report);
    }

    /// `rel`'s text, or `None` with the reason it could not be read reported at `place`.
    pub fn read(&self, rel: &Path, place: &str, report: &mut Report) -> Option<String> {
        js::read(&self.root.join(rel))
            .map_err(|e| report.fail(place, [format!("cannot be read: {e}")]))
            .ok()
    }

    pub fn dangling(&self, src: &str) -> Vec<String> {
        let refs = self.patterns.refs.craft(src);
        unresolved(&refs, self.known)
            .into_iter()
            .map(|r| format!("dangling craft:{r}"))
            .collect()
    }

    pub fn foreign(&self, src: &str) -> Vec<String> {
        let found = self.patterns.refs.foreign(src, &FOREIGN);
        found
            .into_iter()
            .map(|r| format!("foreign plugin ref {r} (craft is self-contained)"))
            .collect()
    }

    /// A workflow or agent a body tells the model to launch carries the plugin prefix (realm @nick/craft, #83).
    fn bare_launches(&self, src: &str) -> Vec<String> {
        let sites = prose_sites(&self.patterns.prose, src, self.launch);
        sites
            .into_iter()
            .filter_map(|s| s.problem.map(|p| format!("line {}: {p}", s.line)))
            .collect()
    }

    fn skill(&self, s: &str, report: &mut Report) {
        let place = format!("{SKILLS}/{s}");
        let dir = Path::new(SKILLS).join(s);
        let Some(src) = self.read(&dir.join("SKILL.md"), &place, report) else {
            return;
        };
        let keys = self.patterns.frontmatter.parse(&src);
        report.fail(&place, lint_skill(s, keys.as_ref()));
        if craft_review::rubric_inline::MARKED_SKILLS.contains(&s)
            && let Err(e) = craft_review::rubric_inline::extract_marked(&src, s)
        {
            report.fail(&place, [format!("broken lens-rubric markers: {e}")]);
        }
        let lines = src.split('\n').count();
        if lines > BODY_MAX_LINES {
            report.fail(&place, [format!("SKILL.md too long ({lines} > {BODY_MAX_LINES} lines — keep the body lean, split into sub-files)")]);
        }
        report.fail(&place, self.dangling(&src));
        // Every Markdown file of the skill, nested ones included: no foreign ref, no bare launch, no dead link.
        let mds = md_files(&self.root.join(&dir));
        let mds = mds.map_err(|e| report.fail(&place, [format!("cannot be walked: {e}")]));
        for md in mds.unwrap_or_default() {
            let place = format!("{place}/{md}");
            let file = dir.join(&md);
            let Some(body) = self.read(&file, &place, report) else {
                continue;
            };
            report.fail(&place, self.foreign(&body));
            report.fail(&place, self.bare_launches(&body));
            report.fail(&place, self.patterns.args.problems(&body));
            let parent = self.root.join(&file);
            let parent = parent.parent().unwrap_or(self.root);
            let dead = self.patterns.refs.md_links(&body).into_iter();
            let dead = dead.filter(|link| !js::join(parent, link).exists());
            report.fail(&place, dead.map(|link| format!("dead link → {link}")));
        }
    }

    fn agent(&self, a: &str, report: &mut Report) {
        let place = format!("{AGENTS}/{a}");
        let Some(src) = self.read(&Path::new(AGENTS).join(format!("{a}.md")), &place, report)
        else {
            return;
        };
        let keys = self.patterns.frontmatter.parse(&src);
        report.fail(&place, lint_agent(a, keys.as_ref()));
        let body = self.patterns.strip.replace(&src, "");
        let tools = keys
            .as_ref()
            .and_then(|k| k.get("tools"))
            .map_or("", String::as_str);
        let delivery = self.root.join("integrations/claude-code");
        let access =
            self.patterns
                .access
                .problems(&body, tools, self.skills, &[&delivery, self.root]);
        report.fail(&place, access);
        report.fail(&place, self.dangling(&src));
        report.fail(&place, self.foreign(&src));
        report.fail(&place, self.bare_launches(&src));
        report.fail(&place, self.patterns.args.problems(&src));
    }

    /// The engines as authored: their comments are read too, which the shipped workflows no longer carry.
    fn engines(&self, report: &mut Report) {
        let dir = self.root.join(ENGINES);
        if !dir.exists() {
            return;
        }
        let engines = names(&dir, ".js", false);
        let engines = engines
            .map_err(|e| report.fail(&format!("{ENGINES}/"), [format!("cannot be read: {e}")]));
        for f in engines.unwrap_or_default() {
            let place = format!("{ENGINES}/{f}");
            let Some(src) = self.read(&Path::new(ENGINES).join(&f), &place, report) else {
                continue;
            };
            report.fail(&place, self.dangling(&src));
            report.fail(&place, self.foreign(&src));
        }
    }
}
