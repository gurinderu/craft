use proptest::prelude::*;

use super::{B64, Segment, decode_mappings, decode_vlq};

fn encode_vlq_one(n: i64, out: &mut String) {
    let unsigned = n.unsigned_abs();
    let mut vlq = (unsigned << 1) | u64::from(n < 0);
    loop {
        let mut digit = usize::try_from(vlq & 31).unwrap();
        vlq >>= 5;
        if vlq > 0 {
            digit |= 32;
        }
        out.push(char::from(B64[digit]));
        if vlq == 0 {
            break;
        }
    }
}

fn encode_vlq(nums: &[i64]) -> String {
    let mut out = String::new();
    for &n in nums {
        encode_vlq_one(n, &mut out);
    }
    out
}

/// A segment at any absolute position, generated-only or with an origin.
fn arb_segment() -> impl Strategy<Value = Segment> {
    let position = || 0i64..=100_000;
    let origin = prop::option::of((position(), position(), position()));
    (position(), origin).prop_map(|(column, origin)| Segment {
        column,
        origin: origin.map(|(source, line, col)| [source, line, col]),
    })
}

/// `lines` as version 3 writes them: a column relative to the one before it on its line, an origin
/// to the last one written on any line.
fn encode_mappings(lines: &[Vec<Segment>]) -> String {
    let mut last = [0; 3];
    let mut text = Vec::new();
    for line in lines {
        let mut column = 0;
        let mut segments = Vec::new();
        for segment in line {
            let mut fields = vec![segment.column - column];
            column = segment.column;
            if let Some(origin) = segment.origin {
                fields.extend(origin.iter().zip(last).map(|(at, before)| at - before));
                last = origin;
            }
            segments.push(encode_vlq(&fields));
        }
        text.push(segments.join(","));
    }
    text.join(";")
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn arbitrary_strings_never_panic_or_overflow(input in any::<String>()) {
        let _ok_vlq = decode_vlq(&input).is_ok();
        let _ok_map = decode_mappings(&input).is_ok();
    }

    #[test]
    fn base64_and_delimiters_never_panic(input in "[A-Za-z0-9+/,;]{0,128}") {
        let _ok_vlq = decode_vlq(&input).is_ok();
        let _ok_map = decode_mappings(&input).is_ok();
    }

    #[test]
    fn vlq_encode_decode_round_trips(
        nums in prop::collection::vec(-(i64::MAX / 2)..=(i64::MAX / 2), 0..=16),
    ) {
        let encoded = encode_vlq(&nums);
        let decoded = decode_vlq(&encoded);
        prop_assert_eq!(decoded.ok(), Some(nums));
    }

    #[test]
    fn mappings_decode_to_the_positions_they_were_written_from(
        lines in prop::collection::vec(prop::collection::vec(arb_segment(), 0..=8), 1..=5),
    ) {
        let decoded = decode_mappings(&encode_mappings(&lines));
        prop_assert_eq!(decoded.ok(), Some(lines));
    }
}
