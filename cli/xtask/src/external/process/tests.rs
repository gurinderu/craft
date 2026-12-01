use super::*;
use std::process::Stdio;
use std::time::Instant;

const SHORT: Duration = Duration::from_millis(200);

#[test]
fn interrupted_pipe_reads_retry_but_a_failed_read_is_not_eof() {
    struct FailingPipe(std::array::IntoIter<ErrorKind, 2>);
    impl Read for FailingPipe {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            self.0.next().map_or(Ok(0), |kind| Err(kind.into()))
        }
    }
    let (tx, rx) = mpsc::sync_channel(1);
    let pipe = FailingPipe([ErrorKind::Interrupted, ErrorKind::BrokenPipe].into_iter());
    drain(pipe, Stream::Stdout, tx).unwrap();
    assert_eq!(
        rx.recv().unwrap().err().unwrap().kind(),
        ErrorKind::BrokenPipe
    );
}

#[test]
fn gh_rejects_valid_json_when_the_process_fails() {
    let args = ["view".to_string()];
    for (script, why) in [
        ("printf '[]'; printf denied >&2; exit 3", "denied"),
        ("printf '[]'; exit 3", "exit Some(3)"),
    ] {
        assert_eq!(
            super::super::gh_with(&mut shell(script), &args).unwrap_err(),
            format!("gh view: {why}")
        );
    }
}

fn shell(script: &str) -> Command {
    let mut cmd = Command::new("sh");
    cmd.args(["-c", script]).stderr(Stdio::piped());
    cmd
}

#[test]
fn git_remote_stdout_is_preserved_and_a_failed_lookup_says_why() {
    let dir = tempfile::tempdir().unwrap();
    for args in [
        &["init", "-q", "--bare"][..],
        &["remote", "add", "origin", "fixture:path"],
    ] {
        assert!(
            Command::new("git")
                .current_dir(dir.path())
                .args(args)
                .status()
                .unwrap()
                .success()
        );
    }
    assert_eq!(
        super::super::remotes_of(dir.path().to_str().unwrap()),
        Ok("origin\tfixture:path (fetch)\norigin\tfixture:path (push)\n".to_owned())
    );
    assert_eq!(
        super::super::remotes_of(dir.path().join("absent").to_str().unwrap()),
        Err("the checkout is gone".to_owned())
    );
    let plain = tempfile::tempdir().unwrap();
    let why = super::super::remotes_of(plain.path().to_str().unwrap()).unwrap_err();
    assert!(
        why.starts_with("git remote -v: ") && why.contains("not a git repository"),
        "{why}"
    );
}

#[test]
fn limit_counts_both_pipes_and_allows_the_last_byte() {
    let script = "printf 123; printf 45 >&2";
    let result = output(&mut shell(script), Duration::from_secs(2), 5).unwrap();
    assert!(result.status.success());
    assert_eq!(result.stdout, b"123");
    assert_eq!(result.stderr, b"45");
    for over in [script, "printf 12345", "printf 12345 >&2"] {
        assert_eq!(
            output(&mut shell(over), Duration::from_secs(2), 4)
                .unwrap_err()
                .kind(),
            io::ErrorKind::FileTooLarge
        );
    }
}

#[test]
fn inherited_pipe_does_not_outlive_the_deadline() {
    let start = Instant::now();
    let err = output(&mut shell("sleep 2 & exit 0"), SHORT, 8).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::TimedOut);
    assert!(start.elapsed() < Duration::from_secs(1));
}

#[test]
fn failures_kill_and_reap_the_child_even_after_eof() {
    for (script, kind) in [
        ("exec >&- 2>&-; exec sleep 2", io::ErrorKind::TimedOut),
        ("printf 12345; exec sleep 2", io::ErrorKind::FileTooLarge),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let mut cmd = shell(&format!("echo $$ > pid; {script}"));
        cmd.current_dir(dir.path());
        let start = Instant::now();
        assert_eq!(output(&mut cmd, SHORT, 4).unwrap_err().kind(), kind);
        assert!(start.elapsed() < Duration::from_secs(1));
        let pid = std::fs::read_to_string(dir.path().join("pid")).unwrap();
        assert!(
            !Command::new("kill")
                .args(["-0", pid.trim()])
                .stderr(Stdio::null())
                .status()
                .unwrap()
                .success()
        );
    }
}
