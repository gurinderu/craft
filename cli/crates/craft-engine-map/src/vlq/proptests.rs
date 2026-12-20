use proptest::prelude::*;

use super::{B64, decode_mappings, decode_vlq};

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
    fn valid_mappings_round_trip_without_error(
        deltas in prop::collection::vec(
            (0i64..=1_000, -100i64..=100, -100i64..=100, -100i64..=100),
            0..=12,
        ),
    ) {
        let segs: Vec<String> = deltas
            .iter()
            .map(|&(g, s, l, c)| encode_vlq(&[g, s, l, c]))
            .collect();
        let mappings = segs.join(",");
        let decoded = decode_mappings(&mappings);
        prop_assert!(decoded.is_ok(), "valid mappings failed: {mappings:?}");
        if let Ok(lines) = decoded {
            prop_assert_eq!(lines.len(), 1);
            prop_assert_eq!(lines[0].len(), deltas.len());
        }
    }
}
