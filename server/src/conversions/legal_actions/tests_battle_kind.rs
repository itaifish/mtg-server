use mtg_server_sdk::model as api;

use crate::game::effect::{TargetKind, ANY_TARGET};

#[test]
fn a_battle_is_its_own_target_kind_on_the_api() {
    assert_eq!(
        api::TargetKind::from(TargetKind::Battle),
        api::TargetKind::Battle
    );
}

#[test]
fn any_target_names_four_distinct_kinds_on_the_api() {
    let kinds: Vec<api::TargetKind> = ANY_TARGET.into_iter().map(Into::into).collect();

    assert_eq!(
        kinds,
        vec![
            api::TargetKind::Player,
            api::TargetKind::Creature,
            api::TargetKind::Planeswalker,
            api::TargetKind::Battle,
        ]
    );
}
