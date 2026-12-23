//! A source map's `mappings`, read as version 3 writes them: Base64 VLQ segments, `,` between segments and `;`
//! between generated lines, each field relative to the one before it.

use serde::Deserialize;

use crate::LookupError;

#[cfg(test)]
mod proptests;
#[cfg(test)]
mod tests;

const B64: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

#[derive(Debug, Deserialize)]
pub struct SourceMap {
    pub sources: Vec<Option<String>>,
    pub mappings: String,
    #[serde(rename = "sourceRoot")]
    pub source_root: Option<String>,
}

/// A segment's generated column and, unless it is generated-only, its source index, source line and source column —
/// 0-based.
#[derive(Debug, PartialEq, Eq)]
pub struct Segment {
    pub column: i64,
    pub origin: Option<[i64; 3]>,
}

/// The Base64 VLQ numbers of one segment.
///
/// # Errors
/// Returns [`LookupError`] on an invalid Base64 digit, 64-bit VLQ overflow, or incomplete segment.
pub fn decode_vlq(seg: &str) -> Result<Vec<i64>, LookupError> {
    let mut out = Vec::new();
    let (mut value, mut weight) = (0u64, 1u64);
    for ch in seg.chars() {
        let digit = u8::try_from(ch)
            .ok()
            .and_then(|b| B64.iter().position(|x| *x == b))
            .and_then(|d| u64::try_from(d).ok())
            .ok_or(LookupError::InvalidDigit(ch))?;
        // The groups occupy disjoint bits. Check the group itself fits at this weight.
        value += (digit & 31)
            .checked_mul(weight)
            .ok_or(LookupError::VlqOverflow)?;
        if digit & 32 != 0 {
            weight = weight.checked_mul(32).ok_or(LookupError::VlqOverflow)?;
            continue;
        }
        let magnitude = (value >> 1).cast_signed();
        out.push(if value & 1 == 1 {
            -magnitude
        } else {
            magnitude
        });
        (value, weight) = (0, 1);
    }
    if weight != 1 {
        return Err(LookupError::IncompleteSegment(seg.to_owned()));
    }
    Ok(out)
}

/// Every segment, per generated line, in absolute positions; a generated-only one (a single field) is kept with no
/// origin, as it ends the span of the segment before it. A segment of any other arity than 1, 4 or 5 is refused.
///
/// # Errors
/// Returns [`LookupError`] if any segment fails VLQ decoding, has unsupported arity, or overflows coordinates.
pub fn decode_mappings(mappings: &str) -> Result<Vec<Vec<Segment>>, LookupError> {
    let mut last = [0; 3];
    mappings
        .split(';')
        .map(|text| {
            let mut column = 0;
            let mut segs = Vec::new();
            for seg in text.split(',').filter(|s| !s.is_empty()) {
                let (delta, deltas) = fields(seg)?;
                column = add(column, delta)?;
                let origin = match deltas {
                    Some(deltas) => Some(advance(&mut last, deltas)?),
                    None => None,
                };
                segs.push(Segment { column, origin });
            }
            Ok(segs)
        })
        .collect()
}

/// A segment's generated-column delta and its source deltas, if it has them; the fifth field, a name, is not read.
fn fields(seg: &str) -> Result<(i64, Option<[i64; 3]>), LookupError> {
    match decode_vlq(seg)?.as_slice() {
        [g] => Ok((*g, None)),
        [g, s, l, c] | [g, s, l, c, _] => Ok((*g, Some([*s, *l, *c]))),
        other => Err(LookupError::SegmentArity {
            segment: seg.to_owned(),
            fields: other.len(),
        }),
    }
}

/// `last` moved by `deltas`, each field checked.
fn advance(last: &mut [i64; 3], deltas: [i64; 3]) -> Result<[i64; 3], LookupError> {
    for (at, d) in last.iter_mut().zip(deltas) {
        *at = add(*at, d)?;
    }
    Ok(*last)
}

fn add(position: i64, delta: i64) -> Result<i64, LookupError> {
    position
        .checked_add(delta)
        .ok_or(LookupError::CoordinateOverflow)
}

fn one_based(n: i64) -> Result<usize, LookupError> {
    if n < 0 {
        return Err(LookupError::CoordinateOverflow);
    }
    usize::try_from(add(n, 1)?).map_err(|_out_of_range| LookupError::CoordinateOverflow)
}

/// A place in a source: its name as the map gives it, its 1-based line and column.
#[derive(Debug, PartialEq, Eq)]
pub struct Original {
    pub source: String,
    pub line: usize,
    pub column: usize,
}

/// Where a 1-based line and column of the generated file was written: the last segment at or before it on its
/// line; `None` where nothing is mapped, before the first segment or in the span of a generated-only one.
///
/// # Errors
/// Returns [`LookupError`] if `map.mappings` is malformed or overflows 1-based coordinates.
pub fn original_position(
    map: &SourceMap,
    line: usize,
    column: usize,
) -> Result<Option<Original>, LookupError> {
    let lines = decode_mappings(&map.mappings)?;
    let Some(segs) = line.checked_sub(1).and_then(|i| lines.get(i)) else {
        return Ok(None);
    };
    let Some([index, line, col]) = segs
        .iter()
        .rfind(|s| i128::from(s.column) < column as i128)
        .and_then(|s| s.origin)
    else {
        return Ok(None);
    };
    let source = usize::try_from(index)
        .ok()
        .and_then(|i| map.sources.get(i))
        .cloned()
        .flatten();
    let Some(source) = source else {
        return Ok(None);
    };
    Ok(Some(Original {
        source,
        line: one_based(line)?,
        column: one_based(col)?,
    }))
}

/// `path.posix.normalize`: `.` and empty parts dropped, `..` folded into what precedes it.
#[must_use]
pub fn normalize(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|p| *p != "..") => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    if parts.is_empty() {
        ".".to_owned()
    } else {
        parts.join("/")
    }
}
