use super::super::classify::{Class, Kind, class};

#[test]
fn a_block_is_classed_by_its_worst_error() {
    assert_eq!(class(&[]), None);
    assert_eq!(class(&[Kind::Ignored]), None);
    assert_eq!(class(&[Kind::Annotation]), Some(Class::Annotation));
    assert_eq!(
        class(&[Kind::Annotation, Kind::Name]),
        Some(Class::Fragment)
    );
    assert_eq!(class(&[Kind::Name, Kind::Artifact]), Some(Class::Artifact));
    assert_eq!(
        class(&[Kind::Suspect, Kind::Artifact, Kind::Name]),
        Some(Class::Suspect)
    );
    assert_eq!(Class::Annotation.label(), "type-annotation only");
    assert_eq!(Class::Suspect.label(), "SUSPECT");
}
