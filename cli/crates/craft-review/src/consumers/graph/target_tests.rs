use super::with_causes;
use crate::git::GitError;

#[test]
fn a_git_that_could_not_be_started_keeps_its_cause() {
    let e = GitError::Spawn(std::io::Error::new(
        std::io::ErrorKind::NotFound,
        "No such file or directory",
    ));
    assert_eq!(with_causes(&e), "running git: No such file or directory");
}
