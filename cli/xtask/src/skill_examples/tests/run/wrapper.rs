//! Statement blocks through the real wrapper and rustc's own words: an example crate whose one dependency is a
//! stand-in `anyhow`, the shape the wrapper's `anyhow::Result` needs.

use super::super::super::baseline::FILE;
use super::super::super::cargo::CRATE;
use super::check;
use crate::cli::PASSED;
use crate::scratch::{dir, put};

const ANYHOW: &str = "pub struct Error;
impl<E: std::error::Error + Send + Sync + 'static> From<E> for Error {
    fn from(_: E) -> Self { Error }
}
pub type Result<T, E = Error> = std::result::Result<T, E>;
";

const SKILL: &str = "```rust
async fn one() -> u32 { 1 }
let n = one().await;
assert_eq!(n + 1, 2);
```

```rust
let n: u8 = \"s\";
```

```rust
let v: Option<u8> = None;
let w = v?;
```

```rust
let r: Result<u8, String> = Ok(1);
let x = r?;
```

```rust
use std::collections::NoSuchMap;
```
";

const SUSPECT: &str = r#"{"suspects": [{"file": "skills/a.md", "code": "E0308", "line": "let n: u8 = \"s\";", "reason": "a test's"}, {"file": "skills/a.md", "code": "E0432", "line": "use std::collections::NoSuchMap;", "reason": "a name std does not have"}]}"#;

#[test]
fn statements_type_check_in_the_wrapper_and_its_own_question_marks_are_the_extractions() {
    let root = dir();
    let anyhow = root.path().join("anyhow");
    put(
        &anyhow,
        "Cargo.toml",
        "[package]\nname = \"anyhow\"\nversion = \"1.0.0\"\nedition = \"2024\"\n\n[workspace]\n",
    );
    put(&anyhow, "src/lib.rs", ANYHOW);
    let manifest = format!(
        "[package]\nname = \"examples\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\n[workspace]\n\n[lib]\npath = \"lib.rs\"\n\n[dependencies]\nanyhow = {{ path = {:?} }}\n",
        anyhow.display().to_string()
    );
    put(root.path(), &format!("{CRATE}/Cargo.toml"), &manifest);
    let lock = "version = 4\n\n[[package]]\nname = \"anyhow\"\nversion = \"1.0.0\"\n\n[[package]]\nname = \"examples\"\nversion = \"0.0.0\"\ndependencies = [\n \"anyhow\",\n]\n";
    put(root.path(), &format!("{CRATE}/Cargo.lock"), lock);
    put(root.path(), FILE, SUSPECT);
    put(root.path(), "skills/a.md", SKILL);
    let got = check(root.path());
    assert_eq!(got.code, PASSED, "{}{}", got.out, got.err);
    assert!(got.out.contains("passed    1\n"), "{}", got.out);
    assert!(
        got.out.contains("skills/a.md:22: E0432 unresolved import"),
        "{}",
        got.out
    );
    assert!(
        got.out
            .contains("      2  extraction artifact\n      2  SUSPECT\n"),
        "{}",
        got.out
    );
    assert!(got.out.contains("skills/a.md:8: E0308"), "{}", got.out);
    assert!(
        got.out.contains("skills/a.md:13: E0277 the `?` operator"),
        "{}",
        got.out
    );
    assert!(
        got.out
            .contains("skills/a.md:18: E0277 `?` couldn't convert the error"),
        "{}",
        got.out
    );
}
