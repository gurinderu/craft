use std::path::Path;

use super::own_with;
use crate::git::GitError;

#[test]
fn a_git_that_could_not_be_started_is_named_with_its_cause() {
    let why = own_with(Path::new("/r"), |_| {
        Err(GitError::Spawn(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "No such file or directory",
        )))
    })
    .unwrap_err()
    .to_string();
    assert_eq!(
        why,
        "the repository's shared git directory could not be read: running git: No such file or \
         directory"
    );
}
