use super::{SourceMap, decode_mappings, decode_vlq, original_position};
use crate::{LookupError, locate};

// Thirteen base-32 groups: twelve full groups and four high bits; the low bit is the sign.
const MAX: &str = "+///////////P";
const NEG_MAX: &str = "////////////P";

#[test]
fn field_width_keeps_both_extremes_and_rejects_excess_bits_or_groups() {
    assert_eq!(
        decode_vlq(&format!("{MAX}{NEG_MAX}")).unwrap(),
        [i64::MAX, -i64::MAX]
    );
    for field in ["ggggggggggggQ", "gggggggggggggA"] {
        assert!(
            matches!(decode_vlq(field), Err(LookupError::VlqOverflow)),
            "{field}"
        );
    }
}

fn segment(field: usize, value: &str) -> String {
    let mut fields = ["A"; 4];
    fields[field] = value;
    fields.concat()
}

#[test]
fn every_absolute_field_checks_both_ends_of_its_sum() {
    for field in 0..4 {
        let mappings = |deltas: &[&str]| {
            deltas
                .iter()
                .map(|v| segment(field, v))
                .collect::<Vec<_>>()
                .join(",")
        };
        for (deltas, expected) in [(&[MAX, "A"][..], i64::MAX), (&[NEG_MAX, "D"], i64::MIN)] {
            let decoded = decode_mappings(&mappings(deltas)).unwrap();
            let last = decoded[0].last().unwrap();
            let origin = last.origin.unwrap();
            let fields = [last.column, origin[0], origin[1], origin[2]];
            assert_eq!(fields[field], expected);
        }
        for deltas in [[MAX, "C"], [NEG_MAX, "F"]] {
            assert!(
                matches!(
                    decode_mappings(&mappings(&deltas)),
                    Err(LookupError::CoordinateOverflow)
                ),
                "field {field}, {deltas:?}"
            );
        }
    }
}

#[test]
fn locate_refuses_out_of_range_one_based_lines_and_columns() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("workflows");
    std::fs::create_dir(&dir).unwrap();
    for field in [2, 3] {
        for value in [MAX, "D"] {
            let map = serde_json::json!({"sources": ["a.js"], "mappings": segment(field, value)});
            std::fs::write(dir.join("bad.js.map"), map.to_string()).unwrap();
            assert!(
                matches!(
                    locate(root.path(), "bad", 1, 1),
                    Err(LookupError::CoordinateOverflow)
                ),
                "field {field}, {value}"
            );
        }
    }
}

#[cfg(target_pointer_width = "64")]
#[test]
fn last_generated_column_and_last_one_based_source_position_resolve() {
    let max = usize::try_from(i64::MAX).unwrap();
    // The last segment has generated column MAX and source line and column MAX - 1.
    let map = SourceMap {
        sources: vec![Some("a.js".into())],
        mappings: format!("{MAX}A{MAX}{MAX},AADD"),
        source_root: None,
    };
    let at = original_position(&map, 1, max + 1).unwrap().unwrap();
    assert_eq!((at.line, at.column), (max, max));
}
