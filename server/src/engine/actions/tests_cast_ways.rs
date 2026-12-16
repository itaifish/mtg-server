use super::cast::{INVALID_COST_OBJECTS, INVALID_MODES, WAY_NOT_AVAILABLE};
use super::legality::{castable_ways, NOT_IN_HAND, WRONG_CAST_TIME};
use super::tests_support::{
    assert_illegal, creature, free_spell, graveyard, in_hand, life, main_phase_game,
    object_targets, pass_all, with_trigger, ALICE, BOB,
};
use super::{cast_spell, cast_spell_with, pass_priority, resolve_choice, ActionError};
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::casting::{
    AdditionalCost, AlternativeCost, AlternativeCostKind, CastRequest, CastTiming, CastWay,
    CastingRules, Mode, ModeEffect, Modes,
};
use crate::game::continuous::{Duration, RuleEffectKind};
use crate::game::effect::extended::ExtendedEffect;
use crate::game::effect::{Effect, PlayerSpec, Value};
use crate::game::event::TriggerEvent;
use crate::game::mana::{ManaCost, ManaSymbol, ManaType};
use crate::game::phases_and_steps::{CombatStep, EndingStep, Phase};
use crate::game::state::tests_helper::add_object;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};
use crate::game::zone::ZoneType;

const STARTING_LIFE: i32 = 20;
const ALTERNATIVE: CastWay = CastWay::Alternative(0);
const ESCAPE_EXILED_CARDS: u32 = 2;
const EVOKE_LIFE: u32 = 3;

fn generic(amount: u32) -> ManaCost {
    ManaCost {
        symbols: vec![ManaSymbol::Generic(amount)],
    }
}

fn add_mana(state: &mut GameState, player_id: &str, amount: u32) {
    state
        .get_player_mut(player_id)
        .unwrap()
        .mana_pool
        .add(ManaType::Colorless, amount);
}

fn mana(state: &GameState, player_id: &str) -> u32 {
    state
        .get_player(player_id)
        .unwrap()
        .mana_pool
        .available(ManaType::Colorless)
}

fn gain_life(amount: u32) -> Effect {
    Effect::GainLife {
        amount: Value::Constant(amount),
        player: PlayerSpec::Controller,
    }
}

/// A 2/2 for {4} with one alternative cost of {1}.
fn with_alternative(cost: AlternativeCost) -> CardDefinition {
    CardDefinition {
        mana_cost: Some(generic(4)),
        casting: CastingRules {
            alternative_costs: vec![cost],
            ..Default::default()
        },
        ..creature(2, 2)
    }
}

fn in_graveyard(state: &mut GameState, owner: &str, definition: CardDefinition) -> ObjectId {
    let id = add_object(state, owner, definition);
    state
        .player_zones
        .get_mut(owner)
        .unwrap()
        .graveyard
        .push(id);
    id
}

fn cast_way(state: &mut GameState, object_id: ObjectId, way: CastWay) -> Result<(), ActionError> {
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id,
            way: Some(way),
            ..Default::default()
        },
    )
}

fn go_to_end_step(state: &mut GameState) {
    while state.phase != Phase::Ending(EndingStep::End) {
        pass_all(state).unwrap();
    }
}

#[test]
fn an_alternative_cost_is_paid_in_place_of_the_mana_cost() {
    let mut state = main_phase_game();
    let card = in_hand(
        &mut state,
        ALICE,
        with_alternative(AlternativeCost::dash(generic(1))),
    );
    add_mana(&mut state, ALICE, 4);

    cast_way(&mut state, card, ALTERNATIVE).unwrap();

    assert_eq!(mana(&state, ALICE), 3);
    let record = state.cast_record(card).unwrap();
    assert_eq!(record.alternative, Some(AlternativeCostKind::Dash));
}

#[test]
fn a_way_the_card_does_not_have_is_illegal() {
    let mut state = main_phase_game();
    let card = in_hand(
        &mut state,
        ALICE,
        with_alternative(AlternativeCost::dash(generic(1))),
    );
    add_mana(&mut state, ALICE, 4);

    assert_illegal(
        cast_way(&mut state, card, CastWay::Alternative(1)),
        WAY_NOT_AVAILABLE,
    );
    assert_eq!(mana(&state, ALICE), 4);
}

#[test]
fn a_dashed_creature_that_died_is_not_returned_at_the_end_step() {
    let mut state = main_phase_game();
    let card = in_hand(
        &mut state,
        ALICE,
        with_alternative(AlternativeCost::dash(generic(1))),
    );
    add_mana(&mut state, ALICE, 1);
    cast_way(&mut state, card, ALTERNATIVE).unwrap();
    pass_all(&mut state).unwrap();
    assert!(state.has_haste(card));

    state.send_to_graveyard(card);
    go_to_end_step(&mut state);
    pass_all(&mut state).unwrap();

    // CR 400.7: the card in the graveyard is not the permanent that was
    // dashed.
    assert_eq!(graveyard(&state, ALICE), [card]);
}

#[test]
fn a_creature_cast_for_its_mana_cost_gets_nothing_from_its_dash() {
    let mut state = main_phase_game();
    let card = in_hand(
        &mut state,
        ALICE,
        with_alternative(AlternativeCost::dash(generic(1))),
    );
    add_mana(&mut state, ALICE, 4);

    cast_way(&mut state, card, CastWay::Normal).unwrap();
    pass_all(&mut state).unwrap();

    assert!(!state.has_haste(card));
    assert!(state.continuous_effects.delayed_triggers().is_empty());
}

#[test]
fn an_evoked_creature_is_sacrificed_when_it_enters_and_its_enters_ability_still_triggers() {
    let mut state = main_phase_game();
    let enters = TriggerEvent::EntersZone {
        zone: ZoneType::Battlefield,
    };
    let definition = CardDefinition {
        abilities: with_trigger(enters, gain_life(EVOKE_LIFE)).abilities,
        ..with_alternative(AlternativeCost::evoke(generic(1)))
    };
    let card = in_hand(&mut state, ALICE, definition);
    add_mana(&mut state, ALICE, 1);

    cast_way(&mut state, card, ALTERNATIVE).unwrap();
    pass_all(&mut state).unwrap();
    assert_eq!(state.stack.len(), 2);
    pass_all(&mut state).unwrap();
    pass_all(&mut state).unwrap();

    assert_eq!(life(&state, ALICE), STARTING_LIFE + EVOKE_LIFE as i32);
    assert_eq!(graveyard(&state, ALICE), [card]);
}

fn escape_setup(state: &mut GameState, other_cards: usize) -> (ObjectId, Vec<ObjectId>) {
    let escape = AlternativeCost::escape(generic(1), ESCAPE_EXILED_CARDS);
    let others = (0..other_cards)
        .map(|_| in_graveyard(state, ALICE, CardDefinition::default()))
        .collect();
    let card = in_graveyard(state, ALICE, with_alternative(escape));
    add_mana(state, ALICE, 4);
    (card, others)
}

#[test]
fn escape_casts_the_card_from_the_graveyard_by_exiling_other_cards() {
    let mut state = main_phase_game();
    let (card, others) = escape_setup(&mut state, 3);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: card,
            cost_objects: Some(others[..2].to_vec()),
            ..Default::default()
        },
    )
    .unwrap();

    assert!(state.stack.contains(&card));
    assert_eq!(mana(&state, ALICE), 3);
    assert!(others[..2].iter().all(|other| state.exile.contains(other)));
    assert_eq!(graveyard(&state, ALICE), [others[2]]);
    pass_all(&mut state).unwrap();
    let record = state.cast_record(card).unwrap();
    assert_eq!(record.alternative, Some(AlternativeCostKind::Escape));
}

#[test]
fn escape_asks_which_cards_to_exile() {
    let mut state = main_phase_game();
    let (card, others) = escape_setup(&mut state, 3);

    cast_spell(&mut state, ALICE, card, &[], vec![]).unwrap();
    let decision = state.pending_decision.as_ref().unwrap();
    assert_eq!(
        decision.kind,
        DecisionKind::ChooseObjects {
            min: ESCAPE_EXILED_CARDS,
            max: ESCAPE_EXILED_CARDS,
            legal: object_targets(&others),
            reveal_hidden: false,
            allow_repeats: false,
        }
    );
    let chosen = DecisionAnswer::Objects(object_targets(&others[1..]));
    resolve_choice(&mut state, ALICE, chosen).unwrap();

    assert!(state.stack.contains(&card));
    assert_eq!(graveyard(&state, ALICE), [others[0]]);
}

#[test]
fn escape_needs_enough_other_cards_in_the_graveyard() {
    let mut state = main_phase_game();
    let (card, _) = escape_setup(&mut state, 1);

    assert_illegal(castable_ways(&state, ALICE, card).map(|_| ()), NOT_IN_HAND);
}

#[test]
fn an_illegal_cast_changes_nothing() {
    let mut state = main_phase_game();
    let (card, others) = escape_setup(&mut state, 2);
    let request = CastRequest {
        object_id: card,
        cost_objects: Some(vec![others[0], card]),
        ..Default::default()
    };

    assert_illegal(
        cast_spell_with(&mut state, ALICE, request),
        INVALID_COST_OBJECTS,
    );

    // CR 730.1
    assert_eq!(mana(&state, ALICE), 4);
    assert_eq!(graveyard(&state, ALICE).len(), 3);
    assert!(state.stack.is_empty() && state.exile.is_empty());
}

#[test]
fn a_card_in_a_graveyard_without_escape_cannot_be_cast() {
    let mut state = main_phase_game();
    let card = in_graveyard(&mut state, ALICE, creature(2, 2));

    assert_illegal(castable_ways(&state, ALICE, card).map(|_| ()), NOT_IN_HAND);
}

fn kicker_spell() -> CardDefinition {
    let effect = Effect::Sequence(vec![
        gain_life(1),
        ExtendedEffect::IfKicked {
            then: gain_life(4),
            otherwise: None,
        }
        .into(),
    ]);
    CardDefinition {
        mana_cost: Some(generic(1)),
        casting: CastingRules {
            additional_costs: vec![AdditionalCost::kicker(generic(2))],
            ..Default::default()
        },
        ..free_spell(CardType::Instant, effect)
    }
}

fn cast_kicker_spell(state: &mut GameState, optional_costs: Vec<u32>) -> ObjectId {
    let card = in_hand(state, ALICE, kicker_spell());
    add_mana(state, ALICE, 3);
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: card,
            optional_costs: Some(optional_costs),
            ..Default::default()
        },
    )
    .unwrap();
    card
}

#[test]
fn a_kicked_spell_costs_more_and_knows_it_was_kicked() {
    let mut state = main_phase_game();

    cast_kicker_spell(&mut state, vec![0]);
    assert_eq!(mana(&state, ALICE), 0);
    pass_all(&mut state).unwrap();

    assert_eq!(life(&state, ALICE), STARTING_LIFE + 5);
}

#[test]
fn a_spell_that_is_not_kicked_pays_its_mana_cost_only() {
    let mut state = main_phase_game();

    cast_kicker_spell(&mut state, vec![]);
    assert_eq!(mana(&state, ALICE), 2);
    pass_all(&mut state).unwrap();

    assert_eq!(life(&state, ALICE), STARTING_LIFE + 1);
}

#[test]
fn a_cast_that_cannot_be_paid_after_a_decision_is_dropped() {
    let mut state = main_phase_game();
    let card = in_hand(&mut state, ALICE, kicker_spell());
    add_mana(&mut state, ALICE, 1);
    cast_spell(&mut state, ALICE, card, &[], vec![]).unwrap();

    // Kicked, the spell costs {1}{2}, and the pool holds one mana.
    resolve_choice(&mut state, ALICE, DecisionAnswer::Modes(vec![0])).unwrap();

    assert!(state.pending_decision.is_none());
    assert!(state.stack.is_empty());
    assert!(state.is_in_hand(ALICE, card));
    assert_eq!(mana(&state, ALICE), 1);
}

fn modal_spell() -> CardDefinition {
    let mode = |label: &str, amount: u32| Mode {
        label: label.into(),
        effect: ModeEffect::Fixed(gain_life(amount)),
    };
    CardDefinition {
        spell_effect: None,
        casting: CastingRules {
            modes: Some(Modes {
                min: 1,
                max: 2,
                options: vec![mode("one", 1), mode("two", 2), mode("four", 4)],
            }),
            ..Default::default()
        },
        ..free_spell(CardType::Instant, gain_life(0))
    }
}

fn cast_modes(state: &mut GameState, modes: Vec<u32>) -> Result<(), ActionError> {
    let card = in_hand(state, ALICE, modal_spell());
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: card,
            modes: Some(modes),
            ..Default::default()
        },
    )
}

#[test]
fn a_modal_spell_resolves_its_chosen_modes_in_printed_order() {
    let mut state = main_phase_game();

    cast_modes(&mut state, vec![2, 0]).unwrap();
    assert_eq!(state.stack.entries()[0].mode_choices, [0, 2]);
    pass_all(&mut state).unwrap();

    assert_eq!(life(&state, ALICE), STARTING_LIFE + 5);
}

#[test]
fn the_modes_of_a_spell_must_be_a_legal_choice() {
    for modes in [vec![], vec![0, 1, 2], vec![1, 1], vec![3]] {
        let mut state = main_phase_game();

        assert_illegal(cast_modes(&mut state, modes), INVALID_MODES);
    }
}

#[test]
fn a_card_with_a_cast_time_can_be_cast_only_then() {
    let mut state = main_phase_game();
    let definition = CardDefinition {
        casting: CastingRules {
            timing: Some(CastTiming::Combat),
            ..Default::default()
        },
        ..free_spell(CardType::Instant, gain_life(1))
    };
    let card = in_hand(&mut state, ALICE, definition);

    assert_illegal(
        cast_spell(&mut state, ALICE, card, &[], vec![]),
        WRONG_CAST_TIME,
    );

    state.phase = Phase::Combat(CombatStep::BeginningOfCombat);
    cast_spell(&mut state, ALICE, card, &[], vec![]).unwrap();
}

#[test]
fn a_spell_for_an_opponents_turn_cannot_be_cast_on_your_turn() {
    let mut state = main_phase_game();
    let definition = CardDefinition {
        casting: CastingRules {
            timing: Some(CastTiming::OpponentsTurn),
            ..Default::default()
        },
        ..free_spell(CardType::Instant, gain_life(1))
    };
    let hers = in_hand(&mut state, ALICE, definition.clone());
    let his = in_hand(&mut state, BOB, definition);

    assert_illegal(
        cast_spell(&mut state, ALICE, hers, &[], vec![]),
        WRONG_CAST_TIME,
    );
    pass_priority(&mut state, ALICE).unwrap();
    cast_spell(&mut state, BOB, his, &[], vec![]).unwrap();
}

#[test]
fn a_card_in_exile_is_cast_only_by_the_player_an_effect_allows() {
    let mut state = main_phase_game();
    let card = add_object(&mut state, BOB, free_spell(CardType::Instant, gain_life(1)));
    state.exile.insert(card);
    assert_illegal(
        cast_spell(&mut state, ALICE, card, &[], vec![]),
        NOT_IN_HAND,
    );

    state.add_rule_effect(
        RuleEffectKind::MayCast {
            object: state.object_epoch(card).unwrap(),
            player: ALICE.into(),
        },
        Duration::UntilEndOfTurn,
    );
    cast_spell(&mut state, ALICE, card, &[], vec![]).unwrap();
    pass_all(&mut state).unwrap();

    // CR 400.3: the card goes to the graveyard of its owner.
    assert_eq!(life(&state, ALICE), STARTING_LIFE + 1);
    assert_eq!(graveyard(&state, BOB), [card]);
}
