//! The developer plugin's package, `materialize-opencode --lay <dir> --plugin developer`: what it holds beside its
//! skills. Which skills, and what is refused: `plugin_tests`; what its entry registers:
//! integrations/opencode/plugin/developer.test.mjs.

use craft_review::prompts::plugin_root_at;

use super::module_closure;
use super::plugin_tests::{json, laid, marked};
use crate::materialize::output_tests::files_in;
use crate::scratch::dir;
use crate::skills::DEVELOPER_README;

const ENTRY: &str = "integrations/opencode/plugin/developer.ts";

#[test]
fn the_developer_tree_is_skills_docs_its_entry_and_what_that_imports() {
    let (root, into) = (crate::root(), dir());
    let tree = laid(&root, into.path(), "developer");
    let mut beside = files_in(&tree);
    beside.retain(|(path, ..)| !path.starts_with("skills/") && path != "package.json");
    let names: Vec<&str> = beside.iter().map(|(path, ..)| path.as_str()).collect();
    assert_eq!(
        names,
        [
            ".gitattributes",
            "LICENSE",
            "README.md",
            ENTRY,
            "integrations/opencode/plugin/frontmatter.ts",
            "integrations/opencode/plugin/lens-permissions.ts",
            "integrations/opencode/plugin/plugin-content.ts",
        ]
    );
    for (path, bytes, _) in &beside {
        let source = match path.as_str() {
            "README.md" => DEVELOPER_README,
            own => own,
        };
        let source = std::fs::read(root.join(source)).unwrap();
        assert!(*bytes == source, "{path} is not its source's copy");
    }
    // Walked in the tree itself: an import of what is not there is refused.
    let modules = module_closure(&tree, &[ENTRY.to_owned()]).unwrap();
    assert_eq!(modules, names[3..]);
    // The binary knows craft's root by the Claude Code manifest: a tree without one is never taken for it.
    assert_eq!(plugin_root_at(&tree), None);
}

#[test]
fn the_developer_package_has_a_name_and_an_entry_of_its_own_and_the_releases_version() {
    let (r, into) = (marked(), dir());
    let package = json(&laid(r.path(), into.path(), "developer").join("package.json"));
    let description = "Skills for writing code: the Rust language and its ecosystem, Nix, and engineering practice in any language. Skills only — no agents, hooks or workflows.";
    assert_eq!(
        package,
        serde_json::json!({
            "name": "craft-opencode-developer",
            "version": "1.2.3",
            "description": description,
            "license": "MIT",
            "type": "module",
            "exports": {"./server": format!("./{ENTRY}")},
            "files": ["integrations", "skills"],
        })
    );
    let skills = crate::skills::inventory::skills(&crate::root().join("skills")).unwrap();
    for skill in skills {
        assert!(!description.contains(&skill), "{skill}: {description}");
    }
}
