//! One delivery's agents: each `.md` file's body under its name, in the order of the file names, so the walk and
//! every line it prints are the same on every filesystem.

use std::fs;
use std::io;
use std::path::Path;

use crate::js;

/// Agent name → body, ordered by file name in UTF-16 code units, as JavaScript's `sort` orders them.
#[derive(Debug, Default)]
pub struct Agents(Vec<(String, String)>);

impl Agents {
    pub fn get(&self, name: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, b)| b.as_str())
    }

    pub fn has(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|(n, _)| n.as_str())
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().map(|(n, b)| (n.as_str(), b.as_str()))
    }
}

#[cfg(test)]
impl Agents {
    /// These agents with `name`'s body replaced.
    pub fn replaced(&self, name: &str, body: &str) -> Self {
        let swap =
            |(n, b): &(String, String)| (n.clone(), if n == name { body } else { b }.to_owned());
        Self(self.0.iter().map(swap).collect())
    }
}

#[cfg(test)]
impl<const N: usize> From<[(&str, &str); N]> for Agents {
    /// The agents given, in their file names' order.
    fn from(agents: [(&str, &str); N]) -> Self {
        let mut named: Vec<(String, String)> = agents
            .iter()
            .map(|(n, b)| (format!("{n}.md"), (*b).to_owned()))
            .collect();
        named.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
        Self(
            named
                .into_iter()
                .map(|(f, b)| (f.trim_end_matches(".md").to_owned(), b))
                .collect(),
        )
    }
}

/// The agents in `dir`; none when it does not exist. Any other failure to list it, and any `.md` entry that cannot
/// be read, is an error naming the path: read as "no agents", an unreadable directory would misdiagnose as one
/// missing port per agent.
pub fn read_agents(dir: &Path) -> Result<Agents, String> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Agents::default()),
        Err(e) => return Err(format!("could not read {} — {e}", dir.display())),
    };
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| format!("could not read {} — {e}", dir.display()))?;
        files.push(entry.file_name().to_string_lossy().into_owned());
    }
    files.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    let mut out = Vec::new();
    for file in files {
        let Some(name) = file.strip_suffix(".md") else {
            continue;
        };
        let path = dir.join(&file);
        let body =
            js::read(&path).map_err(|e| format!("could not read {} — {e}", path.display()))?;
        out.push((name.to_owned(), body));
    }
    Ok(Agents(out))
}
