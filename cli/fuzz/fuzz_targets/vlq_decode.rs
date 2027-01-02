#![no_main]

//! Mappings held to numbers this file works out its own way: read back from a number's last digit
//! in a wider type, and written by an encoder from numbers known beforehand.

use craft_engine_map::vlq::{decode_mappings, decode_vlq};
use libfuzzer_sys::fuzz_target;

const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// What `c` counts for as a digit, its top bit saying that the number goes on.
fn digit(c: char) -> Option<u8> {
    let at = |first: char, counts: u8| Some(c as u8 - first as u8 + counts);
    match c {
        'A'..='Z' => at('A', 0),
        'a'..='z' => at('a', 26),
        '0'..='9' => at('0', 52),
        '+' => Some(62),
        '/' => Some(63),
        _ => None,
    }
}

/// The base-32 digits of 64 bits, the most a number may take.
const LONGEST: usize = 13;

/// A generated column and, unless the segment has none, its source, line and column.
type Place = (i64, Option<[i64; 3]>);

/// The numbers `segment` spells; none where a character is no digit, the last number is cut short
/// or one takes more than 64 bits.
fn numbers(segment: &str) -> Option<Vec<i64>> {
    let digits = segment.chars().map(digit).collect::<Option<Vec<_>>>()?;
    if digits.last().is_some_and(|d| *d >= 32) {
        return None;
    }
    digits
        .split_inclusive(|d| *d < 32)
        .map(|number| {
            let bits = number
                .iter()
                .rev()
                .fold(0, |high: u128, d| (high << 5) | u128::from(d % 32));
            let size = i64::try_from(bits / 2).ok()?;
            (number.len() <= LONGEST).then_some(if bits % 2 == 1 { -size } else { size })
        })
        .collect()
}

/// `number` as a mapping spells it: its sign in the lowest bit, its low digits first.
fn spelled(number: i64) -> String {
    let mut bits = u128::from(number.unsigned_abs()) * 2 + u128::from(number < 0);
    let mut out = String::new();
    loop {
        let more = if bits >= 32 { 32 } else { 0 };
        out.push(char::from(DIGITS[(bits % 32) as usize + more]));
        bits /= 32;
        if bits == 0 {
            return out;
        }
    }
}

/// Every segment of `mappings` where its fields sum to; none where one does not read or has no
/// known count of fields, or a sum leaves 64 bits.
fn places(mappings: &str) -> Option<Vec<Vec<Place>>> {
    // The generated column starts each line over; the source's three run through all of them.
    let mut source = [0i128; 3];
    let mut lines = Vec::new();
    for line in mappings.split(';') {
        let mut column = 0i128;
        let mut read = Vec::new();
        for segment in line.split(',').filter(|s| !s.is_empty()) {
            let fields = numbers(segment)?;
            column += i128::from(fields[0]);
            let origin = match fields.len() {
                1 => None,
                4 | 5 => {
                    for (sum, field) in source.iter_mut().zip(&fields[1..]) {
                        *sum += i128::from(*field);
                    }
                    let [index, line, column] = source.map(i64::try_from);
                    Some([index.ok()?, line.ok()?, column.ok()?])
                }
                _ => return None,
            };
            read.push((i64::try_from(column).ok()?, origin));
        }
        lines.push(read);
    }
    Some(lines)
}

fn maps(mappings: &str) {
    let decoded = decode_mappings(mappings).ok().map(|lines| {
        let place = |s: craft_engine_map::vlq::Segment| (s.column, s.origin);
        let read = |line: Vec<_>| line.into_iter().map(place).collect::<Vec<_>>();
        lines.into_iter().map(read).collect::<Vec<_>>()
    });
    assert_eq!(decoded, places(mappings), "{mappings:?}");
}

/// Numbers of every size and either sign, three of the input's first bytes to each.
fn sizes(text: &str) -> Vec<i64> {
    text.as_bytes()
        .as_chunks::<3>()
        .0
        .iter()
        .take(64)
        .map(|[width, low, high]| {
            let bits = u64::from(u16::from_le_bytes([*low, *high])) * 0x0001_0001_0001_0001;
            let size = (bits >> (1 + width % 63)).cast_signed();
            if width & 64 == 0 { size } else { -size }
        })
        .collect()
}

/// `numbers` as mappings: segments of each count of fields in turn, over several lines.
fn mappings(numbers: &[i64]) -> String {
    let mut out = String::new();
    let mut left = numbers;
    for count in [4, 1, 5, 4].into_iter().cycle() {
        let Some((fields, rest)) = left.split_at_checked(count) else {
            return out;
        };
        out.extend(fields.iter().map(|n| spelled(*n)));
        out.push(if fields[0] % 3 == 0 { ';' } else { ',' });
        left = rest;
    }
    out
}

fuzz_target!(|text: &str| {
    assert_eq!(decode_vlq(text).ok(), numbers(text), "{text:?}");
    maps(text);

    let known = sizes(text);
    let segment: String = known.iter().map(|n| spelled(*n)).collect();
    assert_eq!(decode_vlq(&segment).ok(), Some(known.clone()));
    maps(&mappings(&known));
});
