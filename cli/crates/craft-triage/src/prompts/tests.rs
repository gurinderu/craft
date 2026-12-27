use super::VALIDATE;

/// The triage takes Nix, SQL and any language's findings beside Rust's: the owning skill a
/// validator names is not looked for among the Rust skills alone.
#[test]
fn the_fix_pointer_is_looked_for_in_every_language_the_triage_takes() {
    for want in [
        "Rust: rust-security, or rust-review/errors.md",
        "Nix: nix-review",
        "SQL: sql-review",
        "any language: compatibility/",
        "the fix direction alone when none fits",
    ] {
        assert!(VALIDATE.contains(want), "{want}");
    }
}
