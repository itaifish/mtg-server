use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::tests_support::{
    add_mana, answer, cast, game, graveyard, hand, in_graveyard, in_hand, in_library, life, object,
    permanent, player, resolve, ALICE, BOB,
};
use crate::engine::actions::activate::VARIABLE_TARGET_COUNT;
use crate::engine::actions::cast::{INVALID_DISCARD, INVALID_SPLICE};
use crate::engine::actions::{activate_ability, cast_spell_with, ActionError};
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::mana::ManaType;
use crate::game::stack::SpellTarget;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};
use crate::game::zone::ZoneType;

const STARTING_LIFE: i32 = 20;
const RITUAL_MANA: u32 = 3;
/// {1}{R} for Desperate Ritual and {1}{R} for its splice cost.
const RITUAL_WITH_SPLICE: u32 = 4;
/// {2}{R} for Hex Magic and {1}{R} for the splice cost.
const HEX_WITH_SPLICE: u32 = 5;
const RAL_MINUS_TWO: usize = 1;
const RAL_DAMAGE: i32 = 2;
const RAL_STARTING_LOYALTY: u32 = 2;
const COIN_WIN_CHANCE: f64 = 0.5;
const SEEDS_TO_TRY: u64 = 64;

fn red_in_pool(state: &GameState) -> u32 {
    state
        .get_player(ALICE)
        .unwrap()
        .mana_pool
        .available(ManaType::Red)
}

fn cast_request(object_id: ObjectId) -> CastRequest {
    CastRequest {
        object_id,
        targets: Some(vec![]),
        ..Default::default()
    }
}

fn illegal_reason(result: Result<(), ActionError>) -> String {
    match result {
        Err(ActionError::Illegal(reason)) => reason,
        other => panic!("expected an illegal action, got {other:?}"),
    }
}

#[test]
fn desperate_ritual_splices_onto_another_desperate_ritual() {
    let mut state = game();
    let cast_ritual = in_hand(&mut state, ALICE, "Desperate Ritual");
    let spliced = in_hand(&mut state, ALICE, "Desperate Ritual");
    add_mana(&mut state, ALICE, ManaType::Red, RITUAL_WITH_SPLICE);

    cast(&mut state, ALICE, cast_ritual, vec![]).unwrap();
    let decision = state.pending_decision.as_ref().expect("splice is offered");
    let DecisionKind::ChooseObjects {
        min, max, legal, ..
    } = &decision.kind
    else {
        panic!("unexpected decision: {:?}", decision.kind);
    };
    assert_eq!((*min, *max), (0, 1));
    assert_eq!(legal, &vec![object(spliced)]);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(spliced)]),
    );

    assert_eq!(
        state.cast_record(cast_ritual).unwrap().spliced,
        vec![spliced]
    );
    resolve(&mut state);

    // CR 702.47a: the spliced card stays in its owner's hand.
    assert!(hand(&state, ALICE).contains(&spliced));
    assert_eq!(red_in_pool(&state), RITUAL_MANA * 2);
}

#[test]
fn splice_is_not_offered_when_the_pool_cannot_pay_its_cost() {
    let mut state = game();
    let cast_ritual = in_hand(&mut state, ALICE, "Desperate Ritual");
    in_hand(&mut state, ALICE, "Desperate Ritual");
    add_mana(&mut state, ALICE, ManaType::Red, 2);

    cast(&mut state, ALICE, cast_ritual, vec![]).unwrap();

    assert!(state.pending_decision.is_none());
    resolve(&mut state);
    assert_eq!(red_in_pool(&state), RITUAL_MANA);
}

#[test]
fn ruby_medallion_lowers_the_total_cost_with_the_splice_cost() {
    let mut state = game();
    permanent(&mut state, ALICE, "Ruby Medallion");
    let cast_ritual = in_hand(&mut state, ALICE, "Desperate Ritual");
    let spliced = in_hand(&mut state, ALICE, "Desperate Ritual");
    add_mana(&mut state, ALICE, ManaType::Red, RITUAL_WITH_SPLICE - 1);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            spliced: Some(vec![spliced]),
            ..cast_request(cast_ritual)
        },
    )
    .unwrap();
    resolve(&mut state);

    assert_eq!(red_in_pool(&state), RITUAL_MANA * 2);
}

#[test]
fn desperate_ritual_splices_onto_hex_magic_and_adds_mana_after_it() {
    let mut state = game();
    let hex = in_hand(&mut state, ALICE, "Hex Magic");
    let spliced = in_hand(&mut state, ALICE, "Desperate Ritual");
    in_library(&mut state, ALICE, &["Mountain", "Mountain"]);
    add_mana(&mut state, ALICE, ManaType::Red, HEX_WITH_SPLICE);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            spliced: Some(vec![spliced]),
            ..cast_request(hex)
        },
    )
    .unwrap();
    resolve(&mut state);

    assert!(state.exile.contains(&spliced));
    assert_eq!(red_in_pool(&state), RITUAL_MANA);
}

#[test]
fn only_arcane_spells_can_have_desperate_ritual_spliced_onto_them() {
    let mut state = game();
    let pyretic = in_hand(&mut state, ALICE, "Pyretic Ritual");
    let desperate = in_hand(&mut state, ALICE, "Desperate Ritual");
    add_mana(&mut state, ALICE, ManaType::Red, RITUAL_WITH_SPLICE);

    let refused = cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            spliced: Some(vec![desperate]),
            ..cast_request(pyretic)
        },
    );
    assert_eq!(illegal_reason(refused), INVALID_SPLICE);

    cast(&mut state, ALICE, pyretic, vec![]).unwrap();
    assert!(state.pending_decision.is_none());
}

#[test]
fn a_card_is_spliced_at_most_once_and_never_onto_itself() {
    let mut state = game();
    let cast_ritual = in_hand(&mut state, ALICE, "Desperate Ritual");
    let spliced = in_hand(&mut state, ALICE, "Desperate Ritual");
    add_mana(&mut state, ALICE, ManaType::Red, RITUAL_WITH_SPLICE * 2);

    for chosen in [vec![cast_ritual], vec![spliced, spliced]] {
        let refused = cast_spell_with(
            &mut state,
            ALICE,
            CastRequest {
                spliced: Some(chosen),
                ..cast_request(cast_ritual)
            },
        );
        assert_eq!(illegal_reason(refused), INVALID_SPLICE);
    }
}

#[test]
fn twinned_vision_flashback_discards_a_card() {
    let mut state = game();
    let vision = in_graveyard(&mut state, ALICE, "Twinned Vision");
    let discarded = in_hand(&mut state, ALICE, "Mountain");
    in_library(&mut state, ALICE, &["Mountain", "Mountain"]);
    add_mana(&mut state, ALICE, ManaType::Blue, 3);

    cast(&mut state, ALICE, vision, vec![]).unwrap();
    let decision = state
        .pending_decision
        .as_ref()
        .expect("the discard is asked");
    let DecisionKind::ChooseObjects {
        min, max, legal, ..
    } = &decision.kind
    else {
        panic!("unexpected decision: {:?}", decision.kind);
    };
    assert_eq!((*min, *max), (1, 1));
    assert_eq!(legal, &vec![object(discarded)]);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(discarded)]),
    );

    assert!(graveyard(&state, ALICE).contains(&discarded));
    resolve(&mut state);
    assert!(state.exile.contains(&vision));
}

#[test]
fn twinned_vision_flashback_needs_a_card_to_discard() {
    let mut state = game();
    let vision = in_graveyard(&mut state, ALICE, "Twinned Vision");
    add_mana(&mut state, ALICE, ManaType::Blue, 3);

    assert!(cast(&mut state, ALICE, vision, vec![]).is_err());
    assert!(graveyard(&state, ALICE).contains(&vision));
}

#[test]
fn twinned_vision_flashback_refuses_a_card_outside_the_hand() {
    let mut state = game();
    let vision = in_graveyard(&mut state, ALICE, "Twinned Vision");
    in_hand(&mut state, ALICE, "Mountain");
    let elsewhere = in_graveyard(&mut state, ALICE, "Mountain");
    add_mana(&mut state, ALICE, ManaType::Blue, 3);

    let refused = cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            cost_objects: Some(vec![elsewhere]),
            ..cast_request(vision)
        },
    );
    assert_eq!(illegal_reason(refused), INVALID_DISCARD);
}

/// A game whose next coin flip has `won` as its result.
fn game_with_flip(won: bool) -> GameState {
    let mut state = game();
    let seed = (0..SEEDS_TO_TRY)
        .find(|seed| ChaCha8Rng::seed_from_u64(*seed).gen_bool(COIN_WIN_CHANCE) == won)
        .expect("a seed gives that flip");
    state.rng = ChaCha8Rng::seed_from_u64(seed);
    state
}

/// Casts Pyretic Ritual under Ral, Monsoon Mage, and resolves Ral's
/// trigger. Returns Ral.
fn flip_with_ral(state: &mut GameState) -> ObjectId {
    let ral = permanent(state, ALICE, "Ral, Monsoon Mage");
    let ritual = in_hand(state, ALICE, "Pyretic Ritual");
    add_mana(state, ALICE, ManaType::Red, 1);
    cast(state, ALICE, ritual, vec![]).unwrap();
    resolve(state);
    ral
}

#[test]
fn ral_asks_whether_to_transform_after_a_won_flip() {
    for transform in [true, false] {
        let mut state = game_with_flip(true);
        flip_with_ral(&mut state);

        let decision = state.pending_decision.as_ref().expect("the may is asked");
        assert_eq!(decision.kind, DecisionKind::YesNo);
        answer(&mut state, ALICE, DecisionAnswer::YesNo(transform));

        let transformed = state
            .battlefield
            .iter()
            .any(|permanent| state.objects[permanent].transformed);
        assert_eq!(transformed, transform);
        assert_eq!(life(&state, ALICE), STARTING_LIFE);
    }
}

#[test]
fn ral_deals_one_damage_to_its_controller_after_a_lost_flip() {
    let mut state = game_with_flip(false);
    let ral = flip_with_ral(&mut state);

    assert!(state.pending_decision.is_none());
    assert!(!state.objects[&ral].transformed);
    assert_eq!(life(&state, ALICE), STARTING_LIFE - 1);
}

fn leyline_prodigy(state: &mut GameState) -> ObjectId {
    let ral = permanent(state, ALICE, "Ral, Monsoon Mage");
    let card = state.objects.get_mut(&ral).unwrap();
    card.transform();
    card.loyalty_counters = RAL_STARTING_LOYALTY;
    ral
}

fn minus_two(
    state: &mut GameState,
    ral: ObjectId,
    targets: Vec<SpellTarget>,
) -> Result<(), ActionError> {
    activate_ability(state, ALICE, ral, RAL_MINUS_TWO, targets, &[])
}

#[test]
fn ral_minus_two_deals_both_damage_to_one_target() {
    let mut state = game();
    let ral = leyline_prodigy(&mut state);

    minus_two(&mut state, ral, vec![player(BOB)]).unwrap();
    resolve(&mut state);

    assert!(state.pending_decision.is_none());
    assert_eq!(life(&state, BOB), STARTING_LIFE - RAL_DAMAGE);
}

#[test]
fn ral_minus_two_divides_the_damage_between_two_targets() {
    let mut state = game();
    let ral = leyline_prodigy(&mut state);

    minus_two(&mut state, ral, vec![player(BOB), player(ALICE)]).unwrap();
    resolve(&mut state);

    assert!(state.pending_decision.is_none());
    assert_eq!(life(&state, BOB), STARTING_LIFE - 1);
    assert_eq!(life(&state, ALICE), STARTING_LIFE - 1);
}

#[test]
fn ral_minus_two_chooses_its_targets_as_it_is_activated() {
    let refusals = [
        vec![],
        vec![player(BOB), player(BOB)],
        vec![player(BOB), player(ALICE), player(BOB)],
    ];
    for targets in refusals {
        let mut state = game();
        let ral = leyline_prodigy(&mut state);
        let refused = minus_two(&mut state, ral, targets);
        assert_eq!(illegal_reason(refused), VARIABLE_TARGET_COUNT);
    }
}

#[test]
fn ral_minus_two_keeps_the_division_when_a_target_becomes_illegal() {
    let mut state = game();
    let ral = leyline_prodigy(&mut state);
    let creature = permanent(&mut state, BOB, "Ral, Monsoon Mage");

    minus_two(&mut state, ral, vec![object(creature), player(BOB)]).unwrap();
    state.move_object(creature, ZoneType::Graveyard);
    resolve(&mut state);

    // CR 608.2b: the illegal target gets no damage, and its share is not
    // given to the other target.
    assert_eq!(life(&state, BOB), STARTING_LIFE - 1);
}
