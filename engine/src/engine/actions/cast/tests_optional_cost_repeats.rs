use super::{INVALID_OPTIONAL_COST, REPEATED_OPTIONAL_COST};
use crate::engine::actions::tests_support::{
    assert_illegal, in_hand, main_phase_game, registered, ALICE,
};
use crate::engine::actions::{cast_spell_with, ActionError};
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::casting::{AdditionalCost, CastRequest, CastingRules};
use crate::game::mana::{Color, ManaCost, ManaSymbol, ManaType};
use crate::game::state::GameState;

const TRAINER: &str = "Thundertrap Trainer";
const OFFSPRING: u32 = 0;
const FIRST_KICKER: u32 = 0;
const SECOND_KICKER: u32 = 1;
const NO_SUCH_COST: u32 = 2;
/// {1}{U} and offspring {4}.
const MANA_WITH_OFFSPRING: u32 = 6;
/// {W} and two kickers of {W}.
const MANA_WITH_BOTH_KICKERS: u32 = 3;
const MANY_REPEATS: usize = 30_000;

fn white() -> ManaCost {
    ManaCost {
        symbols: vec![ManaSymbol::Colored(Color::White)],
    }
}

/// An instant that costs {W} and has two kicker costs of {W}.
fn twice_kicked_spell() -> CardDefinition {
    CardDefinition {
        name: "Test Two Kickers".into(),
        mana_cost: Some(white()),
        card_types: vec![CardType::Instant],
        casting: CastingRules {
            additional_costs: vec![
                AdditionalCost::kicker(white()),
                AdditionalCost::kicker(white()),
            ],
            ..Default::default()
        },
        ..Default::default()
    }
}

fn add_mana(state: &mut GameState, mana_type: ManaType, amount: u32) {
    let pool = &mut state.get_player_mut(ALICE).unwrap().mana_pool;
    pool.add(mana_type, amount);
}

fn cast_with(
    state: &mut GameState,
    object_id: ObjectId,
    optional_costs: Vec<u32>,
) -> Result<(), ActionError> {
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id,
            targets: Some(vec![]),
            optional_costs: Some(optional_costs),
            ..Default::default()
        },
    )
}

/// Alice has Thundertrap Trainer in hand and the mana for it with
/// offspring in her pool.
fn trainer_with_mana() -> (GameState, ObjectId) {
    let mut state = main_phase_game();
    let trainer = in_hand(&mut state, ALICE, registered(TRAINER));
    add_mana(&mut state, ManaType::Blue, MANA_WITH_OFFSPRING);
    (state, trainer)
}

// CR 601.2b: offspring is announced once.
#[test]
fn an_optional_cost_named_twice_is_refused() {
    let (mut state, trainer) = trainer_with_mana();

    let result = cast_with(&mut state, trainer, vec![OFFSPRING, OFFSPRING]);

    assert_illegal(result, REPEATED_OPTIONAL_COST);
    assert!(state.is_in_hand(ALICE, trainer));
    assert!(state.cast_record(trainer).is_none());
    let pool = &state.get_player(ALICE).unwrap().mana_pool;
    assert_eq!(pool.available(ManaType::Blue), MANA_WITH_OFFSPRING);
}

// CR 601.2b: a list as long as one request can carry is refused, and
// nothing of it is stored.
#[test]
fn a_long_list_of_repeats_is_refused() {
    let (mut state, trainer) = trainer_with_mana();

    let result = cast_with(&mut state, trainer, vec![OFFSPRING; MANY_REPEATS]);

    assert_illegal(result, REPEATED_OPTIONAL_COST);
    assert!(state.stack.is_empty());
}

// CR 601.2b: an index that names no cost is refused as before, with or
// without a repeat beside it.
#[test]
fn an_index_that_names_no_optional_cost_is_refused() {
    let mut state = main_phase_game();
    let spell = in_hand(&mut state, ALICE, twice_kicked_spell());
    add_mana(&mut state, ManaType::White, MANA_WITH_BOTH_KICKERS);

    let result = cast_with(&mut state, spell, vec![NO_SUCH_COST, NO_SUCH_COST]);

    assert_illegal(result, INVALID_OPTIONAL_COST);
}

// CR 601.2b: each cost is paid once, and the cast records the costs in the
// order of the card.
#[test]
fn the_cast_records_each_optional_cost_once_in_the_order_of_the_card() {
    let mut state = main_phase_game();
    let spell = in_hand(&mut state, ALICE, twice_kicked_spell());
    add_mana(&mut state, ManaType::White, MANA_WITH_BOTH_KICKERS);

    cast_with(&mut state, spell, vec![SECOND_KICKER, FIRST_KICKER]).unwrap();

    let record = state.cast_record(spell).unwrap();
    assert_eq!(record.optional_costs, vec![FIRST_KICKER, SECOND_KICKER]);
    assert!(state.get_player(ALICE).unwrap().mana_pool.is_empty());
}
