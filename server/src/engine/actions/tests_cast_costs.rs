use std::collections::HashMap;

use super::cast::{cost_to_cast, NOT_ENOUGH_MANA};
use super::legality::NOT_ENOUGH_LIFE;
use super::tests_support::{
    assert_illegal, creature, free_spell, graveyard, in_hand, life, main_phase_game,
    on_battlefield, pass_all, ALICE, BOB,
};
use super::{cast_spell, cast_spell_with, resolve_choice, ActionError};
use crate::game::ability::{Abilities, StaticAbility};
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::casting::{CastRequest, CastWay};
use crate::game::continuous::{RuleAbility, SpellFilter};
use crate::game::effect::{ControllerFilter, Effect, PlayerSpec, Value};
use crate::game::mana::{Color, ManaCost, ManaSymbol, ManaType, SymbolPayment};
use crate::game::stack::SpellTarget;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};
use crate::game::zone::ZoneType;

const STARTING_LIFE: i32 = 20;
const RED: ManaSymbol = ManaSymbol::Colored(Color::Red);
const FLOOR: u32 = 3;

fn cost(symbols: &[ManaSymbol]) -> ManaCost {
    ManaCost {
        symbols: symbols.to_vec(),
    }
}

fn paid_with(mana: &[ManaType]) -> SymbolPayment {
    SymbolPayment {
        paid_with: mana.to_vec(),
    }
}

fn add_mana(state: &mut GameState, mana_type: ManaType, amount: u32) {
    state
        .get_player_mut(ALICE)
        .unwrap()
        .mana_pool
        .add(mana_type, amount);
}

fn pool(state: &GameState, mana_type: ManaType) -> u32 {
    state
        .get_player(ALICE)
        .unwrap()
        .mana_pool
        .available(mana_type)
}

fn gain_life() -> Effect {
    Effect::GainLife {
        amount: Value::Constant(1),
        player: PlayerSpec::Controller,
    }
}

fn instant(symbols: &[ManaSymbol]) -> CardDefinition {
    CardDefinition {
        mana_cost: Some(cost(symbols)),
        ..free_spell(CardType::Instant, gain_life())
    }
}

/// "Deal X damage to target player" for {X}{R}.
fn fireball() -> CardDefinition {
    CardDefinition {
        mana_cost: Some(cost(&[ManaSymbol::X, RED])),
        ..free_spell(
            CardType::Instant,
            Effect::LoseLife {
                amount: Value::X,
                player: PlayerSpec::TargetPlayer(0),
            },
        )
    }
}

fn rule(state: &mut GameState, owner: &str, rule: RuleAbility) -> ObjectId {
    let definition = CardDefinition {
        name: "Test Artifact".into(),
        card_types: vec![CardType::Artifact],
        abilities: Abilities {
            static_abilities: HashMap::from([(
                ZoneType::Battlefield,
                vec![StaticAbility::from(rule)],
            )]),
            ..Default::default()
        },
        ..Default::default()
    };
    on_battlefield(state, owner, definition)
}

/// "Noncreature spells cost {1} more to cast."
fn tax(state: &mut GameState) {
    rule(
        state,
        BOB,
        RuleAbility::SpellsCostMore {
            spells: SpellFilter {
                controller: ControllerFilter::Any,
                card_types: vec![],
                excluded_card_types: vec![CardType::Creature],
                colors: vec![],
                colorless: false,
                min_mana_value: None,
            },
            amount: 1,
        },
    );
}

fn discount(state: &mut GameState, amount: u32) {
    rule(
        state,
        ALICE,
        RuleAbility::SpellsCostLess {
            spells: SpellFilter::any(),
            amount,
        },
    );
}

fn floor(state: &mut GameState) {
    rule(
        state,
        BOB,
        RuleAbility::SpellCostFloor {
            minimum: FLOOR,
            while_untapped: true,
        },
    );
}

fn total(state: &GameState, object_id: ObjectId) -> Vec<String> {
    cost_to_cast(state, ALICE, object_id, CastWay::Normal)
        .unwrap()
        .symbol_strings()
}

fn cast_from_pool(state: &mut GameState, object_id: ObjectId) -> Result<(), ActionError> {
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id,
            ..Default::default()
        },
    )
}

#[test]
fn a_cost_increase_goes_after_the_symbols_of_a_cost_with_no_generic_mana() {
    let mut state = main_phase_game();
    tax(&mut state);
    let spell = in_hand(&mut state, ALICE, instant(&[RED]));
    add_mana(&mut state, ManaType::Red, 2);

    assert_eq!(total(&state, spell), ["{R}", "{1}"]);
    let payment = [paid_with(&[ManaType::Red]), paid_with(&[ManaType::Red])];
    cast_spell(&mut state, ALICE, spell, &payment, vec![]).unwrap();

    assert_eq!(pool(&state, ManaType::Red), 0);
}

#[test]
fn a_cost_increase_joins_the_generic_mana_of_the_cost() {
    let mut state = main_phase_game();
    tax(&mut state);
    let spell = in_hand(&mut state, ALICE, instant(&[ManaSymbol::Generic(1), RED]));

    assert_eq!(total(&state, spell), ["{2}", "{R}"]);
}

#[test]
fn a_spell_the_filter_leaves_out_keeps_its_cost() {
    let mut state = main_phase_game();
    tax(&mut state);
    let definition = CardDefinition {
        mana_cost: Some(cost(&[RED])),
        ..creature(1, 1)
    };
    let spell = in_hand(&mut state, ALICE, definition);

    assert_eq!(total(&state, spell), ["{R}"]);
}

#[test]
fn a_cost_reduction_lowers_generic_mana_only() {
    let mut state = main_phase_game();
    discount(&mut state, 2);
    let spell = in_hand(&mut state, ALICE, instant(&[ManaSymbol::Generic(1), RED]));
    add_mana(&mut state, ManaType::Red, 1);

    // CR 118.7c: the {R} stays, and the generic symbol keeps its place.
    assert_eq!(total(&state, spell), ["{0}", "{R}"]);
    let payment = [paid_with(&[]), paid_with(&[ManaType::Red])];
    cast_spell(&mut state, ALICE, spell, &payment, vec![]).unwrap();
}

#[test]
fn a_cost_floor_applies_after_the_reductions() {
    let mut state = main_phase_game();
    discount(&mut state, 2);
    floor(&mut state);
    let spell = in_hand(&mut state, ALICE, instant(&[ManaSymbol::Generic(2), RED]));

    // CR 601.2f: {2}{R} is reduced to {R}, then raised to three mana.
    assert_eq!(total(&state, spell), ["{2}", "{R}"]);
}

#[test]
fn a_cost_floor_leaves_a_spell_that_costs_enough() {
    let mut state = main_phase_game();
    floor(&mut state);
    let spell = in_hand(&mut state, ALICE, instant(&[ManaSymbol::Generic(3), RED]));

    assert_eq!(total(&state, spell), ["{3}", "{R}"]);
}

#[test]
fn a_cost_floor_counts_the_mana_paid_for_x() {
    for (x, mana_paid) in [(0, 3), (1, 3), (2, 3), (3, 4)] {
        let mut state = main_phase_game();
        floor(&mut state);
        let spell = in_hand(&mut state, ALICE, fireball());
        add_mana(&mut state, ManaType::Red, 5);
        let request = CastRequest {
            object_id: spell,
            targets: Some(vec![SpellTarget::Player(BOB.into())]),
            x: Some(x),
            ..Default::default()
        };

        cast_spell_with(&mut state, ALICE, request).unwrap();

        assert_eq!(pool(&state, ManaType::Red), 5 - mana_paid, "x: {x}");
    }
}

#[test]
fn x_is_asked_when_the_payment_does_not_say_it() {
    let mut state = main_phase_game();
    let spell = in_hand(&mut state, ALICE, fireball());
    add_mana(&mut state, ManaType::Red, 4);
    let request = CastRequest {
        object_id: spell,
        targets: Some(vec![SpellTarget::Player(BOB.into())]),
        ..Default::default()
    };

    cast_spell_with(&mut state, ALICE, request).unwrap();
    assert_eq!(
        state.pending_decision.as_ref().unwrap().kind,
        DecisionKind::ChooseNumber { min: 0, max: 4 }
    );
    resolve_choice(&mut state, ALICE, DecisionAnswer::Number(3)).unwrap();

    // CR 202.3e: on the stack, X counts for the mana value.
    assert_eq!(state.mana_value(spell), 4);
    assert_eq!(pool(&state, ManaType::Red), 0);
    pass_all(&mut state).unwrap();
    assert_eq!(life(&state, BOB), STARTING_LIFE - 3);
    assert_eq!(state.mana_value(spell), 1);
}

#[test]
fn x_is_read_from_a_payment_per_symbol() {
    let mut state = main_phase_game();
    let spell = in_hand(&mut state, ALICE, fireball());
    add_mana(&mut state, ManaType::Red, 3);
    let payment = [
        paid_with(&[ManaType::Red, ManaType::Red]),
        paid_with(&[ManaType::Red]),
    ];

    let targets = vec![SpellTarget::Player(BOB.into())];
    cast_spell(&mut state, ALICE, spell, &payment, targets).unwrap();
    pass_all(&mut state).unwrap();

    assert_eq!(life(&state, BOB), STARTING_LIFE - 2);
}

#[test]
fn a_phyrexian_symbol_with_no_mana_is_paid_with_two_life() {
    let mut state = main_phase_game();
    let phyrexian = ManaSymbol::Phyrexian(Color::Black);
    let spell = in_hand(&mut state, ALICE, instant(&[phyrexian, phyrexian]));
    add_mana(&mut state, ManaType::Black, 1);
    let payment = [paid_with(&[ManaType::Black]), paid_with(&[])];

    cast_spell(&mut state, ALICE, spell, &payment, vec![]).unwrap();

    // CR 107.4f, 119.4
    assert_eq!(life(&state, ALICE), STARTING_LIFE - 2);
    assert_eq!(pool(&state, ManaType::Black), 0);
}

#[test]
fn a_player_with_too_little_life_cannot_pay_a_phyrexian_symbol_with_life() {
    let mut state = main_phase_game();
    state.get_player_mut(ALICE).unwrap().life_total = 1;
    let spell = in_hand(
        &mut state,
        ALICE,
        instant(&[ManaSymbol::Phyrexian(Color::Black)]),
    );

    assert_illegal(cast_from_pool(&mut state, spell), NOT_ENOUGH_LIFE);
    assert!(state.is_in_hand(ALICE, spell));
}

#[test]
fn life_paid_in_place_of_mana_does_not_count_for_a_cost_floor() {
    let mut state = main_phase_game();
    floor(&mut state);
    let spell = in_hand(
        &mut state,
        ALICE,
        instant(&[ManaSymbol::Phyrexian(Color::Black)]),
    );
    add_mana(&mut state, ManaType::Colorless, 3);

    cast_from_pool(&mut state, spell).unwrap();

    assert_eq!(life(&state, ALICE), STARTING_LIFE - 2);
    assert_eq!(pool(&state, ManaType::Colorless), 0);
}

#[test]
fn the_pool_pays_colored_symbols_first_and_generic_mana_with_colorless_mana() {
    let mut state = main_phase_game();
    let spell = in_hand(&mut state, ALICE, instant(&[ManaSymbol::Generic(1), RED]));
    add_mana(&mut state, ManaType::Red, 2);
    add_mana(&mut state, ManaType::Colorless, 1);

    cast_from_pool(&mut state, spell).unwrap();

    assert_eq!(pool(&state, ManaType::Red), 1);
    assert_eq!(pool(&state, ManaType::Colorless), 0);
}

#[test]
fn the_pool_pays_a_hybrid_symbol_with_the_color_it_has() {
    let mut state = main_phase_game();
    let hybrid = ManaSymbol::Hybrid(Color::White, Color::Red);
    let spell = in_hand(&mut state, ALICE, instant(&[hybrid]));
    add_mana(&mut state, ManaType::Red, 1);

    cast_from_pool(&mut state, spell).unwrap();

    assert_eq!(pool(&state, ManaType::Red), 0);
}

#[test]
fn a_pool_with_too_little_mana_cannot_pay() {
    let mut state = main_phase_game();
    let spell = in_hand(&mut state, ALICE, instant(&[ManaSymbol::Generic(2), RED]));
    add_mana(&mut state, ManaType::Red, 2);

    assert_illegal(cast_from_pool(&mut state, spell), NOT_ENOUGH_MANA);
    assert_eq!(pool(&state, ManaType::Red), 2);
}

#[test]
fn the_colors_of_the_mana_spent_are_recorded_with_the_spell() {
    let mut state = main_phase_game();
    let spell = in_hand(&mut state, ALICE, instant(&[ManaSymbol::Generic(2), RED]));
    add_mana(&mut state, ManaType::Red, 1);
    add_mana(&mut state, ManaType::Green, 1);
    add_mana(&mut state, ManaType::Colorless, 1);

    cast_from_pool(&mut state, spell).unwrap();

    let record = state.cast_record(spell).unwrap();
    assert_eq!(record.colors_spent, [Color::Red, Color::Green]);

    // CR 400.7: the record is for the spell, not for the card it becomes.
    pass_all(&mut state).unwrap();
    assert_eq!(graveyard(&state, ALICE), [spell]);
    assert!(state.cast_record(spell).is_none());
}

#[test]
fn the_record_of_a_spell_that_resolved_is_dropped_when_the_next_spell_is_cast() {
    let mut state = main_phase_game();
    let first = in_hand(&mut state, ALICE, instant(&[]));
    let second = in_hand(&mut state, ALICE, instant(&[]));
    cast_from_pool(&mut state, first).unwrap();
    pass_all(&mut state).unwrap();

    cast_from_pool(&mut state, second).unwrap();

    let stored: serde_json::Value = serde_json::to_value(&state.continuous_effects).unwrap();
    let records = stored["cast_records"].as_object().unwrap();
    assert_eq!(records.keys().collect::<Vec<_>>(), [&second.to_string()]);
}
