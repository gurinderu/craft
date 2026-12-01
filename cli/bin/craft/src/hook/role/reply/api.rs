//! `gh api` as a publication to a pull request (realm @nick/craft, node #838): a POST — `-X POST`,
//! or a field or an input with no method named, as gh sends one — to a PR's reviews
//! (`pulls/<n>/reviews`, a pending review's submission under it), its review comments
//! (`pulls/<n>/comments`, a reply in a thread `pulls/<n>/comments/<id>/replies`) or its
//! conversation (`issues/<n>/comments`). A GraphQL mutation is not read.

use super::command::Target;

/// The flags of `gh api` that take a value.
const VALUED: [&str; 17] = [
    "-X",
    "--method",
    "-f",
    "--raw-field",
    "-F",
    "--field",
    "-H",
    "--header",
    "--input",
    "-q",
    "--jq",
    "-t",
    "--template",
    "--hostname",
    "--cache",
    "-p",
    "--preview",
];
/// Those that make gh send a body, and so POST when no method is named.
const BODY: [&str; 5] = ["-f", "--raw-field", "-F", "--field", "--input"];

#[derive(Default)]
struct Call {
    method: Option<String>,
    body: bool,
    host: Option<String>,
    route: Option<String>,
}

/// The PR a `gh api <args>` call publishes to.
pub fn api(args: &[String]) -> Option<Target> {
    let call = read(args);
    let post = match &call.method {
        Some(m) => m.eq_ignore_ascii_case("POST"),
        None => call.body,
    };
    if !post {
        return None;
    }
    let (repo, number) = route(call.route.as_deref()?)?;
    Some(Target {
        selector: Some(number),
        repo,
        host: call.host,
    })
}

fn read(args: &[String]) -> Call {
    let mut call = Call::default();
    let mut words = args.iter();
    while let Some(w) = words.next() {
        let (flag, attached) = split(w);
        if !flag.starts_with('-') || flag == "-" {
            call.route = call.route.or_else(|| Some(w.clone()));
            continue;
        }
        let value = match attached {
            Some(v) => Some(v),
            None if VALUED.contains(&flag) => words.next().cloned(),
            None => None,
        };
        call.body |= BODY.contains(&flag);
        match flag {
            "-X" | "--method" => call.method = value,
            "--hostname" => call.host = value,
            _ => {}
        }
    }
    call
}

/// A flag and the value written into it: `--name=value`, or a short flag's `-Xvalue`.
fn split(w: &str) -> (&str, Option<String>) {
    if let Some((flag, value)) = w.split_once('=')
        && flag.starts_with("--")
    {
        return (flag, Some(value.to_owned()));
    }
    let short = w.get(..2).filter(|f| VALUED.contains(f) && w.len() > 2);
    match short {
        Some(flag) => (flag, w.get(2..).map(str::to_owned)),
        None => (w, None),
    }
}

/// The repository (none for gh's `{owner}`/`{repo}` placeholders) and the PR's number of a route
/// that publishes to a PR.
fn route(route: &str) -> Option<(Option<String>, String)> {
    let path = route.split(['?', '#']).next().unwrap_or_default();
    let path = path.strip_prefix("https://api.github.com").unwrap_or(path);
    let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
    let ["repos", owner, repo, kind, number, tail @ ..] = parts.as_slice() else {
        return None;
    };
    let publishes = matches!(
        (*kind, tail),
        (
            "pulls",
            ["comments"] | ["comments", _, "replies"] | ["reviews", ..]
        ) | ("issues", ["comments"])
    );
    if !publishes || number.is_empty() || !number.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let placeholder = owner.starts_with('{') || repo.starts_with('{');
    let repo = (!placeholder).then(|| format!("{owner}/{repo}"));
    Some((repo, (*number).to_owned()))
}
