//! Whether unit mode runs for each profile taking part, and over which slices (#362): the units its
//! profile finds, the ones the change touches, and the batches of the change; else the normal
//! mode's directory slices.

use std::collections::BTreeMap;
use std::path::Path;

use super::batch::{BATCH_BUDGET, Graph, batch_by_unit};
use super::dirs::{Parts, slice_count};
use super::scope::{MAX_SLICES, UNIT_MIN_FILES, touched_units};
use super::{Slice, UnitTrack, Units, dirs, discover};
use crate::profile::Profile;
use crate::state::Track;

/// Unit mode for the run's `tracks` over the changed `files`, measured since `since` in the
/// repository at `top`; off unless `asked`, the directory slicing then.
#[must_use]
pub fn open(
    asked: bool,
    top: &Path,
    since: crate::git::Since<'_>,
    files: &[String],
    tracks: &[Track],
    profiles: &[Profile],
) -> Units {
    let mut units = Units {
        asked,
        ..Units::default()
    };
    // Each changed file's lines, which set how many directory slices a part is cut into; `None`
    // when git cannot count them, and the parts keep the cap.
    let by_file = crate::size::lines_by_file(top, since).ok();
    for (p, track) in profiles
        .iter()
        .filter_map(|p| Some((p, tracks.iter().find(|t| t.profile == p.id)?)))
    {
        // A profile owns the part coverage assigned it, never what its detection alone would take:
        // the general profile's covers every code file, the Rust and Nix ones' included.
        let owns = |f: &str| track.files.iter().any(|x| x == f);
        let elsewhere = |f: &str| {
            tracks
                .iter()
                .any(|t| t.profile != p.id && t.files.iter().any(|x| x == f))
        };
        let parts = Parts {
            owns: &owns,
            elsewhere: &elsewhere,
        };
        if asked {
            match open_track(top, since, files, p, parts) {
                Ok(t) => {
                    units.tracks.push(t);
                    continue;
                }
                Err(why) => units.notices.push(format!(
                    "Unit mode {why} — the review ran in the normal mode."
                )),
            }
        }
        let slices = normal_slices(p, track, &elsewhere, files, by_file.as_ref());
        if !slices.is_empty() {
            units.directory.insert(p.id.clone(), slices);
        }
    }
    units
}

/// The normal mode's directory slices of `p`'s part: the mode off or fallen back. A profile that
/// takes the rest carries no shared rider beyond its own part: project configuration stays out of
/// every code lens, as coverage keeps it, and another profile's manifest is not its to read; the
/// Rust and Nix profiles keep their manifests riding on every slice. Nor does it slice over data or
/// prose: its per-file lenses read neither (realm @nick/craft, nodes #625, #934).
///
/// It is cut into as many slices as the lines of the files it partitions fill, one per unit
/// batch's budget (realm @nick/craft, nodes #633, #355): a thin edit over many directories is one
/// dispatch per lens, and a regenerated lockfile or data file riding beside it adds no slice.
pub(super) fn normal_slices(
    p: &Profile,
    track: &Track,
    elsewhere: &dyn Fn(&str) -> bool,
    files: &[String],
    by_file: Option<&BTreeMap<String, u64>>,
) -> Vec<Slice> {
    let owns = |f: &str| track.files.iter().any(|x| x == f);
    let parts = Parts {
        owns: &owns,
        elsewhere,
    };
    let source: Vec<String> = track
        .files
        .iter()
        .filter(|f| !crate::coverage::whole_only(f))
        .cloned()
        .collect();
    let riders = if p.detect.rest { &source } else { files };
    let lines = sliced_lines(p, riders, parts, by_file);
    let most = slice_count(lines, BATCH_BUDGET, MAX_SLICES);
    if most > 1 {
        dirs::slice_diff(riders, UNIT_MIN_FILES, most, parts)
    } else {
        Vec::new()
    }
}

/// The changed lines of the files `riders` partitions into slices — owned, not riding on every
/// slice — or `None`: git could not count them, or the part is sized by its scout, not its lines.
fn sliced_lines(
    p: &Profile,
    riders: &[String],
    parts: Parts<'_>,
    by_file: Option<&BTreeMap<String, u64>>,
) -> Option<u64> {
    if !crate::size::counted(&p.id) {
        return None;
    }
    let by_file = by_file?;
    let (_, owned) = dirs::partition_owned(riders, parts);
    Some(owned.iter().filter_map(|f| by_file.get(f)).sum())
}

/// One profile's unit track, or why the mode cannot run for it (#362): no units in its profile, a
/// failed discovery, no unit in the change, or a change too small to slice.
fn open_track(
    top: &Path,
    since: crate::git::Since<'_>,
    files: &[String],
    p: &Profile,
    parts: Parts<'_>,
) -> Result<UnitTrack, String> {
    let Some(words) = &p.units else {
        return Err(format!(
            "not available for {}: its profile finds no units",
            p.lang
        ));
    };
    let failed = |e: String| {
        format!(
            "skipped, the {} probe failed on the {} change ({e})",
            words.noun, p.lang
        )
    };
    let packages = discover::cargo(top).map_err(failed)?;
    // The one count of the change's lines, renames followed and paths unquoted (realm @nick/craft,
    // nodes #633, #829).
    let numstat = crate::size::lines_by_file(top, since).map_err(|e| failed(e.to_string()))?;
    let roots: Vec<String> = packages.iter().map(|x| x.root.clone()).collect();
    let units = touched_units(files, &roots);
    if units.is_empty() {
        return Err(format!("found no {} in the {} change", words.noun, p.lang));
    }
    let graph = Graph {
        roots: &roots,
        packages: &packages,
        numstat: &numstat,
    };
    let slices = batch_by_unit(files, &graph, BATCH_BUDGET, parts);
    if slices.is_empty() {
        // Counted as the batching counted them.
        let owned = super::batch::riders(files, parts).1.len();
        return Err(format!("skipped, change too small to slice: {owned} files"));
    }
    Ok(UnitTrack {
        profile: p.id.clone(),
        slices,
        units,
        questions: Vec::new(),
        seam: None,
    })
}
