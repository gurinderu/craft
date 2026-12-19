//! The PROSE FILES block (realm @nick/craft, node #934): a lens of the profile taking the rest that
//! reads changed prose ([`crate::coverage::is_prose`]) is told which files of its pathspec are
//! documentation and to check what they state against the code at head. A lens that reads none
//! — another profile's, or a per-file lens, which leaves prose to the whole-diff lenses and
//! security — carries no block, and its prompt is the one it always was.

use super::PromptContext;
use crate::content::{self, ContentError, vars};
use crate::profile::Profile;

/// The block of `profile`'s `lens` over `pathspec`; empty when it reads no prose there.
///
/// # Errors
/// When its content file is missing.
pub(super) fn block(
    ctx: &PromptContext,
    profile: &Profile,
    lens: &str,
    pathspec: &str,
) -> Result<String, ContentError> {
    if !profile.detect.rest {
        return Ok(String::new());
    }
    let shown: Vec<String> = ctx
        .prose
        .iter()
        .filter(|f| crate::memory::shows(pathspec, f))
        .cloned()
        .collect();
    let read = profile.reads(lens, &shown);
    if read.is_empty() {
        return Ok(String::new());
    }
    let files = read
        .iter()
        .map(|f| format!("`{}`", crate::rubric_inline::defang_fences(f)))
        .collect::<Vec<_>>()
        .join(", ");
    content::prompt("lens-prose", &vars([("files", files)]))
}

#[cfg(test)]
mod tests {
    use super::block;
    use crate::profile::{Profile, literal_pathspec};
    use crate::prompts::PromptContext;

    fn ctx() -> PromptContext {
        PromptContext {
            prose: vec!["README.md".into(), "docs/cli.md".into()],
            ..PromptContext::default()
        }
    }

    #[test]
    fn a_lens_reading_the_prose_of_its_pathspec_is_told_to_check_its_claims() {
        let general = Profile::load("general").unwrap();
        let spec = literal_pathspec(&["README.md".into(), "x.py".into()]);
        let got = block(&ctx(), &general, "intent", &spec).unwrap();
        assert!(
            got.contains("PROSE FILES: `README.md` in your part")
                && got.contains("check every one against the code and files at HEAD")
                && got.contains("the lines the change adds or edits in them")
                && got
                    .contains("A claim on a line the change did not touch is not yours to check."),
            "{got}"
        );
        assert!(!got.contains("docs/cli.md"), "only its pathspec's: {got}");
        let security = block(&ctx(), &general, "security", &spec).unwrap();
        assert!(security.contains("`README.md`"), "{security}");
    }

    #[test]
    fn a_lens_prompt_of_its_own_carries_the_block() {
        let plan: crate::plan::Plan = serde_json::from_value(serde_json::json!({
            "sizeBucket": "small", "lenses": ["intent"], "maxRounds": 1, "verifyVotes": 1,
            "isLibrary": false, "securitySensitive": false, "intent": "", "spec": "", "churn": [],
            "repoRules": [], "surfaceDropped": [], "lightSkipped": []
        }))
        .unwrap();
        let general = Profile::load("general").unwrap();
        let spec = literal_pathspec(&["README.md".into()]);
        let at = crate::prompts::LensIn {
            profile: &general,
            lens: "intent",
            plan: &plan,
            pathspec: &spec,
            prior: "none yet",
        };
        let got = crate::prompts::lens_prompt(&ctx(), &at).unwrap();
        assert!(got.contains("PROSE FILES: `README.md`"), "{got}");
        let none = crate::prompts::lens_prompt(&PromptContext::default(), &at).unwrap();
        assert!(!none.contains("PROSE FILES"), "{none}");
    }

    #[test]
    fn a_per_file_lens_or_another_profiles_carries_no_block() {
        let spec = literal_pathspec(&["README.md".into(), "x.py".into()]);
        let general = Profile::load("general").unwrap();
        assert_eq!(block(&ctx(), &general, "correctness", &spec).unwrap(), "");
        let rust = Profile::load("rust").unwrap();
        assert_eq!(block(&ctx(), &rust, "intent", "'*.rs'").unwrap(), "");
        let none = PromptContext::default();
        assert_eq!(block(&none, &general, "intent", &spec).unwrap(), "");
    }
}
