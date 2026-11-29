//! A laid-out tree committed as the next commit of a branch, through its own index and work tree, so the checkout's
//! index and files stay as they are; and a tag set on that commit.

use std::path::Path;
use std::process::Command;

/// The commit the branch is at, and whether this run made it.
pub struct Made {
    pub commit: String,
    pub changed: bool,
}

/// How a layout is laid: the checkout's root and an empty directory; the tree's root.
pub type Lay = dyn Fn(&Path, &Path) -> Result<std::path::PathBuf, String>;

/// git's trimmed stdout, or `git <args>: <stderr>` (`exit <n>` when it said nothing).
fn must(args: &[&str], cwd: &Path, env: &[(&str, &Path)]) -> Result<String, String> {
    let (ok, stdout, stderr, code) = git(args, cwd, env);
    if ok {
        return Ok(stdout.trim().to_owned());
    }
    let why = stderr.trim();
    let why = if why.is_empty() {
        format!("exit {code}")
    } else {
        why.to_owned()
    };
    Err(format!("git {}: {why}", args.join(" ")))
}

/// Whether git succeeded, its stdout and stderr, and its exit code (`null` for a signal, as Node says it).
fn git(args: &[&str], cwd: &Path, env: &[(&str, &Path)]) -> (bool, String, String, String) {
    let mut cmd = Command::new("git");
    cmd.args(args).current_dir(cwd);
    for (k, v) in env {
        cmd.env(k, v);
    }
    match cmd.output() {
        Ok(o) => (
            o.status.success(),
            String::from_utf8_lossy(&o.stdout).into_owned(),
            String::from_utf8_lossy(&o.stderr).into_owned(),
            o.status
                .code()
                .map_or_else(|| "null".to_owned(), |c| c.to_string()),
        ),
        Err(e) => (false, String::new(), e.to_string(), "null".to_owned()),
    }
}

/// The commit `rev` names in `root`, when it names one.
fn commit_of(root: &Path, rev: &str) -> Option<String> {
    let (ok, stdout, _, _) = git(&["rev-parse", "--verify", "--quiet", rev], root, &[]);
    ok.then(|| stdout.trim().to_owned())
}

/// The tree `lay` lays out of `root` committed as the next commit of `branch` in `root`'s repository: its parent the
/// branch's current head, when there is one; nothing committed when the tree is the head's.
pub fn commit_branch(root: &Path, branch: &str, message: &str, lay: &Lay) -> Result<Made, String> {
    // Only what the tag tracks may ship: an untracked or ignored file in the checkout would be copied in too.
    let dirty = must(&["status", "--porcelain", "--ignored"], root, &[])?;
    if !dirty.is_empty() {
        return Err(format!(
            "the checkout is not clean, refusing to materialize it:\n{dirty}"
        ));
    }
    let git_dir = must(&["rev-parse", "--absolute-git-dir"], root, &[])?;
    let reference = format!("refs/heads/{branch}");
    must(&["check-ref-format", &reference], root, &[])?;
    let tmp = tempfile::Builder::new()
        .prefix("craft-cc-branch-")
        .tempdir()
        .map_err(|e| format!("a temporary directory: {e}"))?;
    let copy = lay(root, tmp.path())?;
    let index = tmp.path().join("index");
    let env = [
        ("GIT_DIR", Path::new(&git_dir)),
        ("GIT_WORK_TREE", copy.as_path()),
        ("GIT_INDEX_FILE", index.as_path()),
    ];
    // --force: a global excludes file on the machine must not drop a shipped file.
    must(&["add", "--all", "--force", "."], &copy, &env)?;
    let tree = must(&["write-tree"], &copy, &env)?;
    let parent = commit_of(root, &format!("{reference}^{{commit}}"));
    if let Some(parent) = &parent
        && must(&["rev-parse", &format!("{parent}^{{tree}}")], root, &[])? == tree
    {
        return Ok(Made {
            commit: parent.clone(),
            changed: false,
        });
    }
    let mut args = vec!["commit-tree", tree.as_str()];
    if let Some(parent) = &parent {
        args.extend(["-p", parent.as_str()]);
    }
    args.extend(["-m", message]);
    let commit = must(&args, root, &[])?;
    // The old value guards a branch moved under this run.
    let old = parent.unwrap_or_else(|| "0".repeat(commit.len()));
    must(&["update-ref", &reference, &commit, &old], root, &[])?;
    Ok(Made {
        commit,
        changed: true,
    })
}

/// `tag` set to `commit` in `root`'s repository, or left there when it already is; one elsewhere is refused.
pub fn tag_at(root: &Path, tag: &str, commit: &str) -> Result<(), String> {
    let reference = format!("refs/tags/{tag}");
    if let Some(now) = commit_of(root, &format!("{reference}^{{commit}}")) {
        if now != commit {
            return Err(format!("tag {tag} already names {now}, not {commit}"));
        }
        return Ok(());
    }
    must(
        &["update-ref", &reference, commit, &"0".repeat(commit.len())],
        root,
        &[],
    )
    .map(|_| ())
}
