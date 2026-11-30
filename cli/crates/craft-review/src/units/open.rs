//! Whether unit mode runs for each profile taking part, and over which slices (#362): the units its
//! profile finds, the ones the change touches, and the batches of the change; else the normal
//! mode's directory slices.

use std::path::Path;

use super::batch::{BATCH_BUDGET, Graph, batch_by_unit};
use super::dirs::slice_count;
use super::scope::{MAX_SLICES, UNIT_MIN_FILES, touched_units};
use super::{UnitTrack, Units, dirs, discover};
use crate::profile::Profile;
use crate::state::Track;

/// Unit mode for the run's `tracks` over the changed `files`, measured against `base` in the
/// repository at `top`; off unless `asked`, the directory slicing then.
#[must_use]
pub fn open(
    asked: bool,
    top: &Path,
    base: &str,
    files: &[String],
    tracks: &[Track],
    profiles: &[Profile],
) -> Units {
    let mut units = Units {
        asked,
        ..Units::default()
    };
    for (p, track) in profiles
        .iter()
        .filter_map(|p| Some((p, tracks.iter().find(|t| t.profile == p.id)?)))
    {
        // A profile owns the part coverage assigned it, never what its detection alone would take:
        // the general profile's covers every code file, the Rust and Nix ones' included.
        let owns = |f: &str| track.files.iter().any(|x| x == f);
        if asked {
            match open_track(top, base, files, p, &owns) {
                Ok(t) => {
                    units.tracks.push(t);
                    continue;
                }
                Err(why) => units.notices.push(format!(
                    "Unit mode {why} — the review ran in the normal mode."
                )),
            }
        }
        // The normal mode: the directory slicing, with the mode off or fallen back. A profile that
        // takes the rest carries no shared rider beyond its own part: project configuration stays
        // out of every code lens, as coverage keeps it, and another profile's manifest is not its
        // to read; the Rust and Nix profiles keep their manifests riding on every slice.
        // Nor does it slice over data: its per-file lenses read no data file (realm @nick/craft,
        // node #625).
        let source: Vec<String> = track
            .files
            .iter()
            .filter(|f| !crate::coverage::is_data(f))
            .cloned()
            .collect();
        let riders = if p.detect.rest { &source } else { files };
        // As many slices as the part's changed lines fill, one per unit batch's budget (realm
        // @nick/craft, nodes #633, #355): a thin edit over many directories is one dispatch per lens.
        // A part sized by its scout, not its lines, keeps the cap.
        let lines = crate::size::told(&p.id, track.changed_lines);
        let most = slice_count(lines, BATCH_BUDGET, MAX_SLICES);
        let slices = if most > 1 {
            dirs::slice_diff(riders, UNIT_MIN_FILES, most, &owns)
        } else {
            Vec::new()
        };
        if !slices.is_empty() {
            units.directory.insert(p.id.clone(), slices);
        }
    }
    units
}

/// One profile's unit track, or why the mode cannot run for it (#362): no units in its profile, a
/// failed discovery, no unit in the change, or a change too small to slice.
fn open_track(
    top: &Path,
    base: &str,
    files: &[String],
    p: &Profile,
    owns: &dyn Fn(&str) -> bool,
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
    let numstat = discover::numstat(top, base).map_err(failed)?;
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
    let slices = batch_by_unit(files, &graph, BATCH_BUDGET, owns);
    if slices.is_empty() {
        let owned = dirs::partition_owned(files, owns).1.len();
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
