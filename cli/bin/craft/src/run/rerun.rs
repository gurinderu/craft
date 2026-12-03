//! The command a run `craft <kind> run` drives is resumed by, as its answer, report and state name
//! it (realm @nick/craft, nodes #855, #856).

use clap::ValueEnum;
use craft_step::stop::Driven;

use super::HostArgs;

/// How a run this command drives is resumed: its backend and each flag shaping how its tasks run
/// that the resume reads from its arguments alone, as given (realm @nick/craft, nodes #855, #856).
/// A delegated run's resume is its host tool's, which gives its own.
pub(super) fn driven(args: &HostArgs) -> Driven {
    let backend = args
        .backend
        .to_possible_value()
        .map(|v| v.get_name().to_owned())
        .unwrap_or_default();
    if args.delegate {
        return Driven {
            backend,
            flags: Vec::new(),
        };
    }
    let flags = [
        ("--models", args.models.clone()),
        ("--thinking", args.thinking.clone()),
        (
            "--host-bin",
            args.host_bin.as_ref().map(|p| p.display().to_string()),
        ),
        ("--concurrency", args.concurrency.map(|n| n.to_string())),
    ]
    .into_iter()
    .filter_map(|(flag, value)| Some((flag.to_owned(), value?)))
    .collect();
    Driven { backend, flags }
}
