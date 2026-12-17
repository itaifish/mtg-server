use super::{Duration, RuleEffectKind};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

const LEGACY_ROW: &str = include_str!("../../../store/fixtures/legacy_exile_permissions.json");

#[test]
fn old_exile_permissions_load_with_their_object_id_and_are_expired() {
    let state: GameState = serde_json::from_str(LEGACY_ROW).unwrap();

    let permissions: Vec<&RuleEffectKind> = state
        .continuous_effects
        .rule_effects
        .iter()
        .map(|effect| &effect.kind)
        .collect();
    assert!(
        permissions
            .iter()
            .any(|kind| matches!(kind, RuleEffectKind::MayCast { object, .. } if object.object_id == 1 && object.zone_timestamp == 0)),
        "{permissions:?}"
    );
    assert!(
        permissions
            .iter()
            .any(|kind| matches!(kind, RuleEffectKind::MayPlay { object, .. } if object.object_id == 1 && object.zone_timestamp == 0)),
        "{permissions:?}"
    );
    assert!(!state.may_cast_from_exile("alice", 1));
    assert!(!state.may_play_from_exile("bob", 1));
    assert!(!state.may_cast_free_from_exile("alice", 1));
}

#[test]
fn a_free_cast_permission_expires_when_the_card_leaves_exile() {
    let mut state: GameState = serde_json::from_str(LEGACY_ROW).unwrap();
    state.continuous_effects.rule_effects.clear();
    let object = state.object_epoch(1).unwrap();
    state.add_rule_effect(
        RuleEffectKind::MayCastFree {
            object,
            player: "alice".into(),
            mana_value_below: None,
        },
        Duration::UntilEndOfTurn,
    );
    assert!(state.may_cast_free_from_exile("alice", 1));

    state.move_object(1, ZoneType::Hand);
    state.move_object(1, ZoneType::Exile);

    assert!(!state.may_cast_free_from_exile("alice", 1));
}
