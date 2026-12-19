use super::tests_allosaurus_support::BEARS;
use super::tests_ponza_support::bob_has_priority;
use super::tests_support::{add_mana, cast, game, in_hand, object, permanent, resolve, ALICE, BOB};
use crate::game::continuous::RuleEffectKind;
use crate::game::mana::{Color, ManaType};
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

const VEIL: &str = "Veil of Summer";
const PUSH: &str = "Fatal Push";
const ONE_MANA: u32 = 1;
const STORED_WITHOUT_PERMANENTS: &str =
    r#"{"HexproofFromColors":{"player":"alice","colors":["Blue","Black"]}}"#;

fn resolve_veil(state: &mut GameState) {
    let veil = in_hand(state, ALICE, VEIL);
    add_mana(state, ALICE, ManaType::Green, ONE_MANA);
    cast(state, ALICE, veil, vec![]).unwrap();
    resolve(state);
}

fn bob_casts_push(state: &mut GameState, target: SpellTarget) -> bool {
    let push = in_hand(state, BOB, PUSH);
    bob_has_priority(state);
    add_mana(state, BOB, ManaType::Black, ONE_MANA);
    cast(state, BOB, push, vec![target]).is_ok()
}

#[test]
fn a_permanent_there_as_veil_resolves_has_hexproof_from_black() {
    let mut state = game();
    let bears = permanent(&mut state, ALICE, BEARS);
    resolve_veil(&mut state);

    assert!(!bob_casts_push(&mut state, object(bears)));
}

#[test]
fn a_permanent_that_enters_after_veil_resolves_can_be_targeted() {
    let mut state = game();
    resolve_veil(&mut state);
    let bears = permanent(&mut state, ALICE, BEARS);

    assert!(bob_casts_push(&mut state, object(bears)));
}

#[test]
fn a_permanent_that_leaves_and_returns_after_veil_resolves_can_be_targeted() {
    let mut state = game();
    let bears = permanent(&mut state, ALICE, BEARS);
    resolve_veil(&mut state);
    state.move_object(bears, ZoneType::Exile);
    state.move_onto_battlefield(bears, &ALICE.to_string());

    assert!(bob_casts_push(&mut state, object(bears)));
}

#[test]
fn the_player_keeps_hexproof_from_black_after_veil_resolves() {
    let mut state = game();
    resolve_veil(&mut state);
    let push = in_hand(&mut state, BOB, PUSH);

    assert!(state.has_hexproof_from_source(&ALICE.to_string(), BOB, Some(push)));
}

#[test]
fn a_stored_veil_effect_without_locked_permanents_still_loads() {
    let kind: RuleEffectKind = serde_json::from_str(STORED_WITHOUT_PERMANENTS).unwrap();

    let RuleEffectKind::HexproofFromColors {
        player,
        colors,
        permanents,
    } = kind
    else {
        panic!("expected HexproofFromColors, got {kind:?}");
    };
    assert_eq!(player, ALICE);
    assert_eq!(colors, [Color::Blue, Color::Black]);
    assert!(permanents.is_empty());
}
