//! Project discovery by git remotes: github.com only as the URL's host (issue #597), and a lookup that failed named
//! rather than read as a checkout with no remotes.

use serde_json::json;

use super::rec;
use crate::external::runs::{projects_of, remote_repos};

fn repos(url: &str) -> Vec<String> {
    remote_repos(&format!("origin\t{url} (fetch)\n"))
        .into_iter()
        .collect()
}

#[test]
fn github_com_names_a_repository_only_as_the_host_of_the_url() {
    for url in [
        "https://evil.example/github.com/example/repo",
        "https://github.com.evil.example/example/repo",
        "https://notgithub.com/example/repo",
        "git@notgithub.com:example/repo.git",
        "ssh://git@evil.example/github.com/example/repo",
        "git@evil.example:github.com/example/repo",
        "file:///srv/github.com/example/repo",
        "/srv/github.com:example/repo",
    ] {
        assert!(repos(url).is_empty(), "{url}: {:?}", repos(url));
    }
}

#[test]
fn https_ssh_and_scp_remotes_on_github_com_name_their_repository() {
    for url in [
        "https://github.com/example/repo",
        "https://user@GitHub.com/Example/Repo.git",
        "https://github.com:443/example/repo.git/",
        "ssh://git@github.com/example/repo.git",
        "ssh://git@github.com:22/example/repo",
        "git@github.com:example/repo.git",
        "github.com:example/repo",
    ] {
        assert_eq!(repos(url), ["example/repo"], "{url}");
    }
}

#[test]
fn a_checkout_whose_remotes_cannot_be_read_is_skipped_and_named_with_why() {
    let records = [
        rec("t", 0, &json!({})),
        rec("t", 0, &json!({ "project": "/gone" })),
        rec("t", 0, &json!({ "project": "/broken" })),
    ];
    let remotes = |d: &str| match d {
        "/work/repo" => Ok("origin\thttps://github.com/example/repo (fetch)\n".to_owned()),
        "/gone" => Err("no such directory".to_owned()),
        _ => Err("fatal: not a git repository".to_owned()),
    };
    let (found, skipped) = projects_of(&records, "example/repo", &remotes);
    assert_eq!(found, ["/work/repo"]);
    assert_eq!(
        skipped,
        [
            "/gone: no such directory",
            "/broken: fatal: not a git repository"
        ]
    );
}
