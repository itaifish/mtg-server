use super::test_shape::write_as;
use super::{omits_defaults, write_shape, WriteShape};

#[test]
fn an_unset_switch_writes_the_embedded_shape() {
    assert_eq!(WriteShape::parse(None), Ok(WriteShape::Embedded));
}

#[test]
fn the_switch_reads_true_and_false() {
    assert_eq!(WriteShape::parse(Some("true")), Ok(WriteShape::ByName));
    assert_eq!(WriteShape::parse(Some("false")), Ok(WriteShape::Embedded));
}

#[test]
fn surrounding_whitespace_is_ignored() {
    assert_eq!(WriteShape::parse(Some(" true\n")), Ok(WriteShape::ByName));
}

#[test]
fn any_other_value_is_an_error() {
    for invalid in ["", "1", "yes", "TRUE", "by-name"] {
        let error = WriteShape::parse(Some(invalid)).expect_err(invalid);
        assert!(error.to_string().contains(invalid), "{error}");
    }
}

#[test]
fn a_process_that_set_no_shape_writes_the_embedded_shape() {
    assert_eq!(write_shape(), WriteShape::Embedded);
    assert!(!omits_defaults());
}

#[test]
fn a_test_writes_its_shape_until_the_guard_drops() {
    {
        let _by_name = write_as(WriteShape::ByName);
        assert_eq!(write_shape(), WriteShape::ByName);
        assert!(omits_defaults());
    }

    assert_eq!(write_shape(), WriteShape::Embedded);
}
