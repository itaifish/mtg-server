use super::write::{judge_write, Base, ReadBack, WriteId};

const READ_AT: i64 = 4;
const WRITTEN: i64 = READ_AT + 1;
const WRITTEN_AGAIN: i64 = READ_AT + 2;

fn row(write_id: &WriteId, version: i64) -> Option<(Option<String>, i64)> {
    Some((Some(write_id.as_str().to_string()), version))
}

#[test]
fn the_row_carrying_the_write_id_shows_the_write_landed() {
    let write_id = WriteId::new();

    for base in [Base::Absent, Base::Version(READ_AT)] {
        assert_eq!(
            judge_write(row(&write_id, WRITTEN), &write_id, base),
            ReadBack::Landed
        );
    }
}

#[test]
fn an_unchanged_version_shows_the_write_did_not_land() {
    let write_id = WriteId::new();

    assert_eq!(
        judge_write(
            row(&WriteId::new(), READ_AT),
            &write_id,
            Base::Version(READ_AT)
        ),
        ReadBack::NotLanded
    );
}

#[test]
fn a_missing_row_shows_the_write_did_not_land() {
    for base in [Base::Absent, Base::Version(READ_AT)] {
        assert_eq!(
            judge_write(None, &WriteId::new(), base),
            ReadBack::NotLanded
        );
    }
}

#[test]
fn one_version_later_with_another_write_id_shows_the_write_did_not_land() {
    let write_id = WriteId::new();

    assert_eq!(
        judge_write(
            row(&WriteId::new(), WRITTEN),
            &write_id,
            Base::Version(READ_AT)
        ),
        ReadBack::NotLanded
    );
}

#[test]
fn two_versions_later_with_another_write_id_leaves_the_outcome_unknown() {
    let write_id = WriteId::new();

    assert_eq!(
        judge_write(
            row(&WriteId::new(), WRITTEN_AGAIN),
            &write_id,
            Base::Version(READ_AT)
        ),
        ReadBack::Unknown
    );
}

#[test]
fn an_inserted_row_with_another_write_id_leaves_the_outcome_unknown() {
    assert_eq!(
        judge_write(row(&WriteId::new(), WRITTEN), &WriteId::new(), Base::Absent),
        ReadBack::Unknown
    );
}

#[test]
fn a_row_one_version_later_without_a_write_id_shows_the_write_did_not_land() {
    assert_eq!(
        judge_write(
            Some((None, WRITTEN)),
            &WriteId::new(),
            Base::Version(READ_AT)
        ),
        ReadBack::NotLanded
    );
}

#[test]
fn a_row_two_versions_later_without_a_write_id_leaves_the_outcome_unknown() {
    assert_eq!(
        judge_write(
            Some((None, WRITTEN_AGAIN)),
            &WriteId::new(),
            Base::Version(READ_AT)
        ),
        ReadBack::Unknown
    );
}
