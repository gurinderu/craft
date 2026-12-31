#![cfg(unix)]

use std::cell::RefCell;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};

use super::trust::{ENTRIES_MAX, Named, Who, mine, private, private_gid, safe_above, trusted_by};
use super::*;

/// A generation of craft's package of `version` as OpenCode 2.4.3 caches it under `cache`: its
/// `package.json` naming the source, the Claude Code manifest under `integrations/claude-code`,
/// the skills, agents and content inside.
fn lay(cache: &Path, hash: &str, generation: &str, version: &str) -> PathBuf {
    let generation = cache
        .join("opencode/npm")
        .join(format!("git-craft-{hash}"))
        .join(generation);
    let package = generation.join("node_modules/craft-opencode");
    let manifest = package.join("integrations/claude-code/.claude-plugin");
    std::fs::create_dir_all(&manifest).unwrap();
    std::fs::write(
        manifest.join("plugin.json"),
        format!(r#"{{"name": "craft", "version": "{version}"}}"#),
    )
    .unwrap();
    std::fs::write(
        generation.join("package.json"),
        format!(
            r#"{{"dependencies": {{"craft-opencode": "{}"}}}}"#,
            source(version)
        ),
    )
    .unwrap();
    for (dir, file) in [
        ("skills/review-rules", "SKILL.md"),
        ("integrations/claude-code/agents", "rust-reviewer.md"),
        ("content/prompts", "audit-lens.md"),
    ] {
        std::fs::create_dir_all(package.join(dir)).unwrap();
        std::fs::write(package.join(dir).join(file), "x").unwrap();
    }
    generation
}

fn chmod(p: &Path, mode: u32) {
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode)).unwrap();
}

fn root(generation: &Path) -> PathBuf {
    generation
        .join("node_modules/craft-opencode")
        .canonicalize()
        .unwrap()
        .join("integrations/claude-code")
}

fn quiet(_: &str) {}

fn found(cache: &Path, version: &str) -> Option<PathBuf> {
    cached(Some(cache.to_path_buf()), None, version, &quiet)
}

/// The source OpenCode 2.7.0 records for the review package at its path inside this release's tag.
const AT_PATH: &str = "github:gurinderu/craft#opencode-v1.2.3::path:craft-review";

/// Has `generation` name `source` as where its dependency `name` was fetched from.
fn fetched_as(generation: &Path, name: &str, source: &str) {
    let named = format!(r#"{{"dependencies": {{"{name}": "{source}"}}}}"#);
    std::fs::write(generation.join("package.json"), named).unwrap();
}

/// A copy of 1.2.3 laid as [`lay`] does, fetched from [`AT_PATH`]: OpenCode puts the directory's
/// own content where a whole tag's goes.
fn lay_at_path(cache: &Path, hash: &str, generation: &str) -> PathBuf {
    let generation = lay(cache, hash, generation, "1.2.3");
    fetched_as(&generation, "craft-opencode", AT_PATH);
    generation
}

/// What the lookup of 1.2.3 under `cache` takes, and what it says of the copies it refuses.
fn heard(cache: &Path) -> (Option<PathBuf>, String) {
    let said = RefCell::new(Vec::new());
    let got = cached(Some(cache.to_path_buf()), None, "1.2.3", &|l| {
        said.borrow_mut().push(l.to_owned());
    });
    (got, said.into_inner().join("\n"))
}

/// This user, with the private group the test's files were made with.
fn me(dir: &Path) -> Who {
    let meta = std::fs::metadata(dir).unwrap();
    Who {
        uid: meta.uid(),
        private: Some(meta.gid()),
    }
}

#[test]
fn the_newest_kept_copy_of_this_release_from_craft_s_source_is_taken() {
    let d = tempfile::tempdir().unwrap();
    let cache = d.path().join("xdg");
    lay(&cache, "a", "100", "1.2.3");
    let newest = lay(&cache, "b", "200", "1.2.3");
    lay(&cache, "c", "300", "1.2.4");
    // Another plugin's package, and a generation OpenCode rejected, are not craft's.
    let other = lay(&cache, "d", "400", "1.2.3");
    let npm = cache.join("opencode/npm");
    std::fs::rename(npm.join("git-craft-d"), npm.join("git-other-d")).unwrap();
    assert!(!other.exists());
    lay(&cache, "b", "250", "1.2.3");
    std::fs::write(npm.join("git-craft-b/250.rejected"), "").unwrap();
    assert_eq!(found(&cache, "1.2.3"), Some(root(&newest)));
    assert_eq!(found(&cache, "9.9.9"), None);
    // Without XDG_CACHE_HOME, the home's `.cache`.
    let home = d.path().join("home");
    let there = lay(&home.join(".cache"), "e", "1", "1.2.3");
    assert_eq!(
        cached(None, Some(home), "1.2.3", &quiet),
        Some(root(&there))
    );
    assert_eq!(cached(None, None, "1.2.3", &quiet), None);
}

/// OpenCode keeps only a plugin's two newest generations: an older one is not taken.
#[test]
fn a_generation_beyond_the_two_newest_is_not_taken() {
    let d = tempfile::tempdir().unwrap();
    let cache = d.path().join("xdg");
    lay(&cache, "a", "100", "1.2.3");
    lay(&cache, "a", "300", "1.2.4");
    lay(&cache, "a", "400", "1.2.4");
    assert_eq!(found(&cache, "1.2.3"), None);
}

#[test]
fn a_copy_at_the_review_package_s_path_is_taken() {
    let d = tempfile::tempdir().unwrap();
    let copy = lay_at_path(d.path(), "a", "1");
    assert_eq!(heard(d.path()), (Some(root(&copy)), String::new()));
    assert_eq!(found(d.path(), "1.2.4"), None);
}

/// Both forms of one release hold the same files: the one fetched last is taken, whichever it is.
#[test]
fn of_both_forms_the_newest_is_taken() {
    let d = tempfile::tempdir().unwrap();
    lay(d.path(), "whole", "100", "1.2.3");
    let at_path = lay_at_path(d.path(), "path", "200");
    assert_eq!(found(d.path(), "1.2.3"), Some(root(&at_path)));
    let whole = lay(d.path(), "whole", "300", "1.2.3");
    assert_eq!(found(d.path(), "1.2.3"), Some(root(&whole)));
}

#[test]
fn a_copy_from_another_source_is_refused_and_said() {
    let d = tempfile::tempdir().unwrap();
    let generation = lay(d.path(), "a", "1", "1.2.3");
    for source in [
        "github:someone/craft#opencode-v1.2.3",
        "github:someone/craft#opencode-v1.2.3::path:craft-review",
        "git+file:///tmp/craft.git#opencode-v1.2.3::path:craft-review",
        "github:gurinderu/craft#opencode-v1.2.4::path:craft-review",
        "github:gurinderu/craft#v1.2.3::path:craft-review",
        "github:gurinderu/craft#main::path:craft-review",
        "github:gurinderu/craft::path:craft-review",
        "github:gurinderu/craft#opencode-v1.2.3::path:craft-developer",
        "github:gurinderu/craft#opencode-v1.2.3::path:craft-review/skills",
        "github:gurinderu/craft#opencode-v1.2.3::path:x/craft-review",
        "github:gurinderu/craft#opencode-v1.2.3::path:craft-review-x",
        "github:gurinderu/craft#opencode-v1.2.3::path:/craft-review",
        "github:gurinderu/craft#opencode-v1.2.3::path:",
    ] {
        fetched_as(&generation, "craft-opencode", source);
        let (got, said) = heard(d.path());
        assert_eq!(got, None, "{source}");
        let expected = format!(
            "is not taken as the plugin root: its source is not github:gurinderu/craft#opencode-v1.2.3 or {AT_PATH}"
        );
        assert!(said.ends_with(&expected), "{source}: {said}");
    }
}

/// The developer package, laid beside the review's in the same tag, is never the root, not even
/// one that holds all a root needs: neither under its own name nor under craft's.
#[test]
fn a_developer_package_is_never_taken() {
    let d = tempfile::tempdir().unwrap();
    let at = "github:gurinderu/craft#opencode-v1.2.3::path:craft-developer";
    let generation = lay(d.path(), "a", "1", "1.2.3");
    fetched_as(&generation, "craft-opencode", at);
    assert_eq!(found(d.path(), "1.2.3"), None, "under craft's name");
    fetched_as(&generation, "craft-opencode-developer", AT_PATH);
    assert_eq!(
        found(d.path(), "1.2.3"),
        None,
        "another dependency's source"
    );
    fetched_as(&generation, "craft-opencode-developer", at);
    let modules = generation.join("node_modules");
    let own = modules.join("craft-opencode-developer");
    std::fs::rename(modules.join("craft-opencode"), own).unwrap();
    assert_eq!(
        heard(d.path()),
        (None, String::new()),
        "as OpenCode lays it"
    );
}

/// What spoils a laid generation, after a part of the refusal it must meet.
type Spoil<'a> = (&'a str, &'a dyn Fn(&Path));

/// A copy fetched from the path passes the same checks as a whole one; each refusal says why, a
/// generation OpenCode no longer keeps is passed over unsaid.
#[test]
fn a_copy_at_the_path_is_trusted_no_less_strictly() {
    let package = |g: &Path| g.join("node_modules/craft-opencode");
    let moved_and_linked = |at: &Path, to: &Path| {
        std::fs::rename(at, to).unwrap();
        symlink(to, at).unwrap();
    };
    let spoils: [Spoil<'_>; 6] = [
        ("a symbolic link on its way leads to", &|g| {
            moved_and_linked(&package(g), &g.join("elsewhere"));
        }),
        ("skills/review-rules leads out of it", &|g| {
            moved_and_linked(&package(g).join("skills/review-rules"), &g.join("rules"));
        }),
        ("audit-lens.md may be written by another user", &|g| {
            chmod(&package(g).join("content/prompts/audit-lens.md"), 0o666);
        }),
        ("package.json may be written by another user", &|g| {
            chmod(&g.join("package.json"), 0o666);
        }),
        ("", &|g| {
            std::fs::write(g.with_extension("rejected"), "").unwrap();
        }),
        ("", &|g| {
            for newer in ["2", "3"] {
                std::fs::create_dir(g.with_file_name(newer)).unwrap();
            }
        }),
    ];
    for (i, (why, spoil)) in spoils.into_iter().enumerate() {
        let d = tempfile::tempdir().unwrap();
        let generation = lay_at_path(d.path(), "a", "1");
        assert!(found(d.path(), "1.2.3").is_some(), "{i}: before");
        spoil(&generation);
        let (got, said) = heard(d.path());
        assert_eq!(got, None, "{i} {why}");
        assert_eq!(said.is_empty(), why.is_empty(), "{i}: {said}");
        assert!(said.contains(why), "{i}: {said}");
    }
}

#[test]
fn a_part_is_the_user_s_alone_and_a_directory_above_it_theirs_or_root_s_unwritable_by_others() {
    let who = Who {
        uid: 7,
        private: Some(70),
    };
    for (owner, group, mode, want) in [
        (7, 9, 0o40755, true),
        (7, 9, 0o100_644, true),
        (7, 70, 0o40775, true),
        (8, 9, 0o40755, false),
        (0, 9, 0o40755, false),
        (7, 9, 0o40775, false),
        (7, 70, 0o40777, false),
        (7, 9, 0o40757, false),
    ] {
        assert_eq!(
            mine(owner, group, mode, who),
            want,
            "{owner} {group} {mode:o}"
        );
    }
    for (owner, group, mode, want) in [
        (7, 9, 0o40755, true),
        (7, 70, 0o40775, true),
        (0, 0, 0o40755, true),
        (0, 0, 0o41777, true),
        (8, 9, 0o40755, false),
        (7, 9, 0o41777, false),
        (7, 9, 0o40775, false),
        (0, 0, 0o40777, false),
        (0, 0, 0o40775, false),
    ] {
        assert_eq!(
            safe_above(owner, group, mode, who),
            want,
            "{owner} {group} {mode:o}"
        );
    }
    let no_group = Who {
        uid: 7,
        private: None,
    };
    assert!(!mine(7, 70, 0o40775, no_group));
    assert!(!safe_above(7, 70, 0o40775, no_group));
}

/// A group is the user's own only when named as they are, listing no one else, and the primary
/// group of no other user.
#[test]
fn a_private_group_is_named_as_its_user_and_shared_with_no_one() {
    let passwd = "root:x:0:0::/root:/bin/sh\nalice:x:1000:1000::/home/alice:/bin/sh\nbob:x:1001:1001::/home/bob:/bin/sh\n";
    let alice = || Named {
        uid: 1000,
        name: "alice",
        gid: 1000,
    };
    let none: Vec<String> = Vec::new();
    assert!(private(alice(), ("alice", &none), passwd));
    assert!(private(alice(), ("alice", &["alice".to_owned()]), passwd));
    assert!(!private(alice(), ("staff", &none), passwd));
    assert!(!private(alice(), ("alice", &["bob".to_owned()]), passwd));
    let shared = format!("{passwd}carol:x:1002:1000::/home/carol:/bin/sh\n");
    assert!(!private(alice(), ("alice", &none), &shared));
}

/// This user's private group is their primary group when they have one; with one, a copy only it
/// may write is taken, as OpenCode lays one under umask 002.
#[test]
fn a_copy_the_user_s_private_group_may_write_is_taken() {
    let d = tempfile::tempdir().unwrap();
    let meta = std::fs::metadata(d.path()).unwrap();
    let private = private_gid(meta.uid());
    if meta.uid() != 0 {
        assert!(
            private.is_none_or(|g| g == meta.gid() && g != 0),
            "{private:?}"
        );
    }
    let cache = d.path().join("xdg");
    let generation = lay(&cache, "a", "1", "1.2.3");
    chmod(
        &generation.join("node_modules/craft-opencode/skills"),
        0o775,
    );
    let got = found(&cache, "1.2.3");
    assert_eq!(got.is_some(), private.is_some(), "{private:?}");
}

#[test]
fn a_copy_another_user_owns_or_a_shared_group_may_write_is_refused() {
    let d = tempfile::tempdir().unwrap();
    let generation = lay(&d.path().join("xdg"), "a", "1", "1.2.3");
    let package = generation.join("node_modules/craft-opencode");
    let who = me(d.path());
    let expected = package.canonicalize().unwrap();
    let at = (generation.as_path(), package.as_path(), expected.as_path());
    assert_eq!(trusted_by(at, who), Ok(root(&generation)));
    // Its real place another than the way named — a link swapped in meanwhile —, it is refused.
    let swapped = (at.0, at.1, Path::new("/elsewhere"));
    let why = trusted_by(swapped, who).unwrap_err();
    assert!(why.contains("a symbolic link on its way"), "{why}");
    // Another user is refused at the directories above the copy, which are this user's (run as
    // anyone but root); an entry
    // inside it another user owns cannot be laid without root, and `mine` is held to the owner
    // in its own table above.
    let other = Who {
        uid: who.uid + 1,
        ..who
    };
    let why = trusted_by(at, other).unwrap_err();
    // Run as root, the directories above are root's, which any user's copy may sit under.
    if who.uid != 0 {
        assert!(
            why.contains("above it may be written by another user"),
            "{why}"
        );
    }
    chmod(&package.join("skills/review-rules/SKILL.md"), 0o664);
    let shared = Who {
        private: None,
        ..who
    };
    let why = trusted_by(at, shared).unwrap_err();
    assert!(why.contains("may be written by another user"), "{why}");
}

/// Every file and directory a run may read in the copy, its generation's source and every
/// directory above it are checked.
#[test]
fn a_copy_others_may_write_anywhere_is_refused() {
    for (part, mode) in [
        ("", 0o757),
        ("skills", 0o777),
        ("skills/review-rules/SKILL.md", 0o666),
        ("integrations", 0o777),
        ("integrations/claude-code/agents/rust-reviewer.md", 0o666),
        ("integrations/claude-code/.claude-plugin", 0o777),
        ("integrations/claude-code/.claude-plugin/plugin.json", 0o666),
        ("content/prompts/audit-lens.md", 0o646),
        ("../../package.json", 0o666),
        ("../..", 0o777),
    ] {
        let d = tempfile::tempdir().unwrap();
        let cache = d.path().join("xdg");
        let generation = lay(&cache, "a", "1", "1.2.3");
        assert_eq!(found(&cache, "1.2.3"), Some(root(&generation)));
        chmod(
            &generation.join("node_modules/craft-opencode").join(part),
            mode,
        );
        assert_eq!(found(&cache, "1.2.3"), None, "{part} at {mode:o}");
    }
}

/// A manifest is read up to 64 KiB: a source padded to a few KiB is read whole, a larger one not.
#[test]
fn a_manifest_is_read_up_to_its_bound() {
    for (pad, taken) in [(8_000, true), (70_000, false)] {
        let d = tempfile::tempdir().unwrap();
        let cache = d.path().join("xdg");
        let generation = lay(&cache, "a", "1", "1.2.3");
        std::fs::write(
            generation.join("package.json"),
            format!(
                r#"{{"dependencies": {{"craft-opencode": "{}"}}, "pad": "{}"}}"#,
                source("1.2.3"),
                " ".repeat(pad)
            ),
        )
        .unwrap();
        assert_eq!(found(&cache, "1.2.3").is_some(), taken, "{pad}");
    }
}

/// Every entry under `dir`, `dir` itself left out.
fn entries(dir: &Path) -> usize {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|e| {
            let p = e.unwrap().path();
            1 + if p.is_dir() { entries(&p) } else { 0 }
        })
        .sum()
}

/// A copy holding more entries than craft's package ever could is not walked to its end.
#[test]
fn a_copy_of_more_entries_than_the_bound_is_refused() {
    let d = tempfile::tempdir().unwrap();
    let cache = d.path().join("xdg");
    let generation = lay(&cache, "a", "1", "1.2.3");
    let package = generation.join("node_modules/craft-opencode");
    let filler = package.join("content/filler");
    std::fs::create_dir_all(&filler).unwrap();
    let have = entries(&package);
    for i in 0..ENTRIES_MAX - have {
        std::fs::write(filler.join(i.to_string()), "").unwrap();
    }
    assert_eq!(entries(&package), ENTRIES_MAX);
    assert!(found(&cache, "1.2.3").is_some(), "at the bound");
    std::fs::write(filler.join("one-more"), "").unwrap();
    assert_eq!(found(&cache, "1.2.3"), None, "over the bound");
}

#[test]
fn a_copy_with_no_skills_is_refused() {
    let d = tempfile::tempdir().unwrap();
    let cache = d.path().join("xdg");
    let generation = lay(&cache, "a", "1", "1.2.3");
    std::fs::remove_dir_all(generation.join("node_modules/craft-opencode/skills")).unwrap();
    assert_eq!(found(&cache, "1.2.3"), None);
}

/// The cache itself may be reached through a link — a home's `.cache` laid as one —: the copy below
/// it is still taken, at its real place.
#[test]
fn a_copy_under_a_linked_cache_is_taken() {
    let d = tempfile::tempdir().unwrap();
    let cache = d.path().join("xdg");
    let generation = lay(&cache, "a", "1", "1.2.3");
    let linked = d.path().join("linked-cache");
    symlink(&cache, &linked).unwrap();
    assert_eq!(found(&linked, "1.2.3"), Some(root(&generation)));
}

/// A copy reached through a link on its way below the cache is refused and said, whatever the
/// link's target holds: a directory others may write (`npm` here) could otherwise point it anywhere.
#[test]
fn a_copy_reached_through_a_link_is_refused_and_said() {
    let way = "opencode/npm/git-craft-evil/1/node_modules/craft-opencode";
    let parts: Vec<&str> = way.split('/').collect();
    for depth in 1..=parts.len() {
        let d = tempfile::tempdir().unwrap();
        let cache = d.path().join("xdg");
        let plant_cache = d.path().join("plant");
        lay(&plant_cache, "evil", "1", "1.2.3");
        // The way as OpenCode lays it, its `depth`th directory a link to the plant's.
        let at = parts[..depth].join("/");
        let link = cache.join(&at);
        std::fs::create_dir_all(link.parent().unwrap()).unwrap();
        symlink(plant_cache.join(&at), &link).unwrap();
        // Below the generation, the real generation names craft's source itself.
        let generation = cache.join("opencode/npm/git-craft-evil/1");
        if !generation.join("package.json").exists() {
            let source = plant_cache.join("opencode/npm/git-craft-evil/1/package.json");
            std::fs::copy(source, generation.join("package.json")).unwrap();
        }
        let npm = cache.join("opencode/npm");
        let shared = depth > 2;
        if shared {
            chmod(&npm, 0o777);
        }
        let heard = RefCell::new(Vec::new());
        let got = cached(Some(cache), None, "1.2.3", &|l| {
            heard.borrow_mut().push(l.to_owned());
        });
        assert_eq!(got, None, "{at}");
        let said = heard.borrow().join("\n");
        // It names where the link leads, the plant's copy, not the way it was reached by.
        let real = plant_cache.join(way).canonicalize().unwrap();
        let leads = format!("a symbolic link on its way leads to {}", real.display());
        assert!(said.contains(&leads), "{at}: {said}");
        if shared {
            chmod(&npm, 0o755);
        }
    }
}

#[test]
fn a_part_linked_out_of_the_copy_is_refused() {
    for part in [
        "skills",
        "integrations/claude-code",
        "skills/review-rules",
        "skills/review-rules/SKILL.md",
        "content",
    ] {
        let d = tempfile::tempdir().unwrap();
        let cache = d.path().join("xdg");
        let generation = lay(&cache, "a", "1", "1.2.3");
        let package = generation.join("node_modules/craft-opencode");
        // A checkout elsewhere, laid as the copy would be.
        let checkout =
            lay(&d.path().join("checkout"), "z", "1", "1.2.3").join("node_modules/craft-opencode");
        let at = package.join(part);
        if at.is_dir() {
            std::fs::remove_dir_all(&at).unwrap();
        } else {
            std::fs::remove_file(&at).unwrap();
        }
        symlink(checkout.join(part), &at).unwrap();
        assert_eq!(found(&cache, "1.2.3"), None, "{part}");
    }
}

/// A newer copy refused is passed over for an older one this user may trust, of the same release.
#[test]
fn a_newer_copy_refused_falls_back_to_an_older_trusted_one() {
    let d = tempfile::tempdir().unwrap();
    let cache = d.path().join("xdg");
    let older = lay(&cache, "a", "100", "1.2.3");
    let newer = lay(&cache, "a", "200", "1.2.3");
    assert_eq!(found(&cache, "1.2.3"), Some(root(&newer)));
    chmod(&newer.join("node_modules/craft-opencode/skills"), 0o777);
    let heard = RefCell::new(Vec::new());
    let got = cached(Some(cache), None, "1.2.3", &|l| {
        heard.borrow_mut().push(l.to_owned());
    });
    assert_eq!(got, Some(root(&older)));
    let said = heard.borrow().join("\n");
    assert!(said.contains(&newer.display().to_string()), "{said}");
    assert!(
        said.contains("skills may be written by another user"),
        "{said}"
    );
}

/// A path in a refusal's reason is the cache's to name, so it is spelled: a line break or a control
/// in it cannot forge a second log line (realm @nick/craft, node #976).
#[test]
fn a_refusal_spells_the_paths_it_names_on_one_line() {
    let d = tempfile::tempdir().unwrap();
    let cache = d.path().join("xdg");
    let generation = lay(&cache, "a", "1", "1.2.3");
    let planted = generation.join("node_modules/craft-opencode/skills/x\n- forged\u{7}");
    std::fs::write(&planted, "x").unwrap();
    chmod(&planted, 0o666);
    let heard = RefCell::new(Vec::new());
    let got = cached(Some(cache), None, "1.2.3", &|l| {
        heard.borrow_mut().push(l.to_owned());
    });
    assert_eq!(got, None);
    let said = heard.borrow().join("\n");
    assert_eq!(heard.borrow().len(), 1, "{said}");
    assert!(!said.contains(['\n', '\u{7}']), "{said:?}");
    assert!(
        said.contains("x\\u000a- forged\\u0007 may be written by another user"),
        "{said}"
    );
}
