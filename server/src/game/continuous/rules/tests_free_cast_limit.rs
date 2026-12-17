use super::{Duration, RuleEffectKind};
use crate::game::effect::blink::BlinkEffect;
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

const LEGACY_ROW: &str = include_str!("../../../store/fixtures/legacy_exile_permissions.json");
const LIMIT_KEY: &str = "mana_value_below";
const LEGACY_FREE_CAST: &str = r#"{"CastExiledFree":{"card_id":1,"targets":[]}}"#;
const PLAYER: &str = "alice";
const CARD: u64 = 1;
const LOWER_LIMIT: u32 = 3;
const HIGHER_LIMIT: u32 = 5;

/// The stored row has card 1 in exile. Its permissions are cleared.
fn exiled_card() -> GameState {
    let mut state: GameState = serde_json::from_str(LEGACY_ROW).unwrap();
    state.continuous_effects.rule_effects.clear();
    state
}

fn grant(state: &mut GameState, mana_value_below: Option<u32>) -> RuleEffectKind {
    let kind = RuleEffectKind::MayCastFree {
        object: state.object_epoch(CARD).unwrap(),
        player: PLAYER.into(),
        mana_value_below,
    };
    state.add_rule_effect(kind.clone(), Duration::UntilEndOfTurn);
    kind
}

#[test]
fn a_stored_free_cast_permission_has_no_mana_value_limit() {
    let state: GameState = serde_json::from_str(LEGACY_ROW).unwrap();

    assert!(state
        .continuous_effects
        .rule_effects
        .iter()
        .any(|effect| matches!(
            effect.kind,
            RuleEffectKind::MayCastFree {
                mana_value_below: None,
                ..
            }
        )));
}

#[test]
fn a_stored_free_cast_effect_has_no_mana_value_limit() {
    let effect: BlinkEffect = serde_json::from_str(LEGACY_FREE_CAST).unwrap();

    assert!(matches!(
        effect,
        BlinkEffect::CastExiledFree {
            mana_value_below: None,
            ..
        }
    ));
}

#[test]
fn the_limit_is_saved_only_when_there_is_one() {
    let mut state = exiled_card();
    let limited = grant(&mut state, Some(LOWER_LIMIT));
    let unlimited = grant(&mut state, None);

    assert!(serde_json::to_string(&limited).unwrap().contains(LIMIT_KEY));
    assert!(!serde_json::to_string(&unlimited)
        .unwrap()
        .contains(LIMIT_KEY));
}

#[test]
fn the_highest_limit_applies_and_a_permission_without_one_lifts_it() {
    let mut state = exiled_card();
    assert_eq!(state.free_cast_mana_value_below(PLAYER, CARD), None);

    grant(&mut state, Some(LOWER_LIMIT));
    grant(&mut state, Some(HIGHER_LIMIT));
    assert_eq!(
        state.free_cast_mana_value_below(PLAYER, CARD),
        Some(HIGHER_LIMIT)
    );

    grant(&mut state, None);
    assert_eq!(state.free_cast_mana_value_below(PLAYER, CARD), None);
}

#[test]
fn the_limit_ends_when_the_card_leaves_exile() {
    let mut state = exiled_card();
    grant(&mut state, Some(LOWER_LIMIT));

    state.move_object(CARD, ZoneType::Graveyard);

    assert_eq!(state.free_cast_mana_value_below(PLAYER, CARD), None);
}
