//! CR 601.2c, 608.2g: Searing Blaze cast while an ability resolves takes
//! its targets one at a time. The second is a creature that the first
//! target's player controls.

use super::tests_affinity_support::{choose, paid};
use super::tests_burn_support::{damage_marked, MASTODON, MOUNTAIN, STARTING_LIFE};
use super::tests_support::{
    add_mana, answer, cast, game, in_hand, life, object, permanent, player, resolve, ALICE, BOB,
};
use crate::engine::actions::legality::ILLEGAL_TARGET;
use crate::engine::actions::tests_support::{assert_illegal, push_ability};
use crate::engine::actions::{activate_ability, resolve_choice, ActionError};
use crate::game::card::ObjectId;
use crate::game::effect::blink::BlinkEffect;
use crate::game::effect::ponza::PonzaEffect;
use crate::game::effect::Effect;
use crate::game::mana::ManaType;
use crate::game::stack::SpellTarget;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};
use crate::game::zone::ZoneType;

const BLAZE: &str = "Searing Blaze";
const SCEPTER: &str = "Isochron Scepter";
const SCEPTER_COPY: usize = 0;
const SCEPTER_MANA: u32 = 2;
const BLAZE_MANA: u32 = 2;
const BLAZE_DAMAGE: u32 = 1;

/// Alice casts Isochron Scepter and exiles Searing Blaze with it.
fn scepter_with_blaze(state: &mut GameState) -> ObjectId {
    let scepter = in_hand(state, ALICE, SCEPTER);
    in_hand(state, ALICE, BLAZE);
    add_mana(state, ALICE, ManaType::Colorless, SCEPTER_MANA);
    cast(state, ALICE, scepter, vec![]).unwrap();
    resolve(state);
    resolve(state);
    answer(state, ALICE, DecisionAnswer::YesNo(true));
    choose(state, ALICE, BLAZE);
    scepter
}

/// Alice activates the Scepter and chooses to cast the copy.
fn activate_scepter(state: &mut GameState, scepter: ObjectId) {
    add_mana(state, ALICE, ManaType::Colorless, SCEPTER_MANA);
    let payment = [paid(ManaType::Colorless, SCEPTER_MANA)];
    activate_ability(state, ALICE, scepter, SCEPTER_COPY, vec![], &payment).unwrap();
    resolve(state);
    answer(state, ALICE, DecisionAnswer::YesNo(true));
}

fn exiled_blaze(state: &mut GameState) -> ObjectId {
    let blaze = in_hand(state, ALICE, BLAZE);
    state.move_object(blaze, ZoneType::Exile);
    blaze
}

/// An ability of Alice's with the effect resolves.
fn resolve_ability(state: &mut GameState, effect: Effect) {
    let source = permanent(state, ALICE, MOUNTAIN);
    push_ability(state, ALICE, source, effect, vec![]);
    resolve(state);
}

fn offered(state: &GameState) -> Vec<SpellTarget> {
    match &state.pending_decision.as_ref().expect("a choice").kind {
        DecisionKind::ChooseObjects { legal, .. } => legal.clone(),
        other => panic!("not a choice of a target: {other:?}"),
    }
}

fn choose_target(state: &mut GameState, target: SpellTarget) -> Result<(), ActionError> {
    resolve_choice(state, ALICE, DecisionAnswer::Objects(vec![target]))
}

/// Alice chooses Bob. Her creature is then refused and the choice waits
/// as it was, and Bob's creature is accepted.
fn choose_bob_and_a_creature(state: &mut GameState, alices: ObjectId, bobs: ObjectId) {
    assert_eq!(offered(state), vec![player(ALICE), player(BOB)]);
    choose_target(state, player(BOB)).unwrap();
    assert_eq!(offered(state), vec![object(bobs)]);

    let waiting = serde_json::to_value(&*state).unwrap();
    assert_illegal(choose_target(state, object(alices)), ILLEGAL_TARGET);
    assert_eq!(serde_json::to_value(&*state).unwrap(), waiting);

    choose_target(state, object(bobs)).unwrap();
    assert!(state.pending_decision.is_none());
    let spell = state.stack.entries().last().expect("the spell");
    assert_eq!(spell.targets, vec![player(BOB), object(bobs)]);
}

fn assert_blaze_hit_bob_and(state: &GameState, alices: ObjectId, bobs: ObjectId) {
    assert_eq!(life(state, BOB), STARTING_LIFE - BLAZE_DAMAGE as i32);
    assert_eq!(life(state, ALICE), STARTING_LIFE);
    assert_eq!(damage_marked(state, bobs), BLAZE_DAMAGE);
    assert_eq!(damage_marked(state, alices), 0);
}

#[test]
fn isochron_scepter_casts_searing_blaze_only_at_a_player_and_a_creature_they_control() {
    let mut state = game();
    let scepter = scepter_with_blaze(&mut state);
    let alices = permanent(&mut state, ALICE, MASTODON);
    let bobs = permanent(&mut state, BOB, MASTODON);

    activate_scepter(&mut state, scepter);
    choose_bob_and_a_creature(&mut state, alices, bobs);
    resolve(&mut state);

    assert_blaze_hit_bob_and(&state, alices, bobs);
    assert!(state.stack.is_empty());
}

#[test]
fn isochron_scepter_offers_no_player_who_controls_no_creature_for_searing_blaze() {
    let mut state = game();
    let scepter = scepter_with_blaze(&mut state);
    let alices = permanent(&mut state, ALICE, MASTODON);

    activate_scepter(&mut state, scepter);

    assert_eq!(offered(&state), vec![player(ALICE)]);
    assert_illegal(choose_target(&mut state, player(BOB)), ILLEGAL_TARGET);
    choose_target(&mut state, player(ALICE)).unwrap();
    assert_eq!(offered(&state), vec![object(alices)]);
}

// CR 601.2c: the copy needs both targets, so it can't be cast.
#[test]
fn isochron_scepter_asks_for_no_target_of_searing_blaze_when_no_player_controls_a_creature() {
    let mut state = game();
    let scepter = scepter_with_blaze(&mut state);

    activate_scepter(&mut state, scepter);

    assert!(state.pending_decision.is_none());
    assert!(state.stack.is_empty());
    assert!(state.objects.values().all(|card| !card.is_copy));
}

#[test]
fn a_card_cast_from_exile_for_free_takes_only_a_related_second_target() {
    let mut state = game();
    let blaze = exiled_blaze(&mut state);
    let alices = permanent(&mut state, ALICE, MASTODON);
    let bobs = permanent(&mut state, BOB, MASTODON);
    let cast_free = BlinkEffect::CastExiledFree {
        card_id: blaze,
        targets: vec![],
        mana_value_below: None,
    };

    resolve_ability(&mut state, cast_free.into());
    choose_bob_and_a_creature(&mut state, alices, bobs);
    resolve(&mut state);

    assert_blaze_hit_bob_and(&state, alices, bobs);
}

#[test]
fn a_copy_cast_for_its_cost_takes_only_a_related_second_target() {
    let mut state = game();
    let blaze = exiled_blaze(&mut state);
    let alices = permanent(&mut state, ALICE, MASTODON);
    let bobs = permanent(&mut state, BOB, MASTODON);
    add_mana(&mut state, ALICE, ManaType::Red, BLAZE_MANA);
    let cast_copy = PonzaEffect::CastCopyOf {
        card: state.object_epoch(blaze).unwrap(),
        targets: vec![],
    };

    resolve_ability(&mut state, cast_copy.into());
    choose_bob_and_a_creature(&mut state, alices, bobs);
    resolve(&mut state);

    assert_blaze_hit_bob_and(&state, alices, bobs);
}
