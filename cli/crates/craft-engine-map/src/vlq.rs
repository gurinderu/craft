//! A source map's `mappings`, read as version 3 writes them: Base64 VLQ segments, `,` between segments and `;`
//! between generated lines, each field relative to the one before it.

use serde::Deserialize;

use crate::LookupError;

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

/// Generated column, source index, source line, source column — 0-based.
pub type Segment = [i64; 4];

/// The Base64 VLQ numbers of one segment.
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

/// Every mapped segment, per generated line, in absolute positions; a segment without a source is left out.
pub fn decode_mappings(mappings: &str) -> Result<Vec<Vec<Segment>>, LookupError> {
    let (mut src, mut line, mut col) = (0, 0, 0);
    mappings
        .split(';')
        .map(|text| {
            let mut gen_col = 0;
            let mut segs = Vec::new();
            for seg in text.split(',').filter(|s| !s.is_empty()) {
                let v = decode_vlq(seg)?;
                gen_col = add(gen_col, v.first().copied().unwrap_or(0))?;
                let [_, s, l, c, ..] = v.as_slice() else {
                    continue;
                };
                src = add(src, *s)?;
                line = add(line, *l)?;
                col = add(col, *c)?;
                segs.push([gen_col, src, line, col]);
            }
            Ok(segs)
        })
        .collect()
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
/// line; `None` where nothing is mapped.
pub fn original_position(
    map: &SourceMap,
    line: usize,
    column: usize,
) -> Result<Option<Original>, LookupError> {
    let lines = decode_mappings(&map.mappings)?;
    let Some(segs) = line.checked_sub(1).and_then(|i| lines.get(i)) else {
        return Ok(None);
    };
    let Some(at) = segs.iter().rfind(|s| i128::from(s[0]) < column as i128) else {
        return Ok(None);
    };
    let source = usize::try_from(at[1])
        .ok()
        .and_then(|i| map.sources.get(i))
        .cloned()
        .flatten();
    let Some(source) = source else {
        return Ok(None);
    };
    Ok(Some(Original {
        source,
        line: one_based(at[2])?,
        column: one_based(at[3])?,
    }))
}

/// `path.posix.normalize`: `.` and empty parts dropped, `..` folded into what precedes it.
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
