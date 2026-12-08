//! A recovery marks the stop it ends a run on with the cause it files it for, so a native driver's
//! plain submit refused later files that stop again for the same cause — even when the recovery's
//! own filing did not land.

use craft_review::filing::{Call, WriteError, Writer};
use craft_step::recovered::{Recovered, read};
use serde_json::{Value, json};

use super::super::super::stepped_run::{Steps, ended, triage_refile};
use super::args;
use crate::unfinished::Kind;
use crate::unfinished::tests::triage;

/// A writer whose store is down.
struct Down;

impl Writer for Down {
    fn write(&self, _: &Call<'_>) -> Result<Value, WriteError> {
        Err(WriteError::Broken("the store is down".into()))
    }
}

#[test]
fn a_recovery_marks_its_stop_with_the_cause_it_filed_for_whether_or_not_the_filing_landed() {
    let rate = format!("{}: 429", craft_step::stop::RATE_GIVE_UP);
    for (harness, limit, cause) in [
        (false, Some("weekly"), "limit"),
        (false, Some(rate.as_str()), "rate"),
        (true, None, "harness"),
        (false, None, "step"),
    ] {
        let (dir, repo) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        triage(
            dir.path(),
            repo.path(),
            craft_triage::run::Phase::Validate,
            true,
        );
        let k = Steps {
            kind: Kind::Triage,
            status: &crate::triage::status,
            refiles: crate::run::unfiled,
            refile: &triage_refile,
            hold: &|run| Ok(craft_step::claude::lock::hold(run)?),
        };
        let got = ended(&args(dir.path(), harness, limit), &k, &Down, None).unwrap();
        assert_eq!(
            (&got["cause"], &got["filed"]["filed"]),
            (&json!(cause), &json!(false)),
            "{got}"
        );
        assert_eq!(
            read(dir.path()),
            Some(Recovered::Cause(cause.into())),
            "{got}"
        );
    }
}
