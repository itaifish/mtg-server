use std::collections::BTreeMap;

use super::tests_support::{
    creature, in_hand, main_phase_game, on_battlefield, pass_all, registered, ALICE, BOB,
};
use super::{activate_ability, cast_spell};
use crate::game::card::{CardType, ObjectId};
use crate::game::continuous::{AffectedSelector, ContinuousEffect, Duration, Layer, Modification};
use crate::game::keyword::Keyword;
use crate::game::mana::{ManaType, SymbolPayment};
use crate::game::stack::{SpellTarget, StackEntryKind};
use crate::game::state::GameState;

const WARD_COST: u32 = 2;
const TAP_ABILITY: usize = 0;

fn ward_creature(state: &mut GameState, owner: &str) -> ObjectId {
    let mut definition = creature(2, 2);
    definition.keywords = BTreeMap::from([(Keyword::Ward(WARD_COST), 1)]);
    on_battlefield(state, owner, definition)
}

fn give_bob_priority(state: &mut GameState) {
    state.priority_index = 1;
}

// CR 702.21a: ward counters an ability as well as a spell.
#[test]
fn ward_counters_an_opponents_ability_that_cannot_pay() {
    let mut state = main_phase_game();
    let warded = ward_creature(&mut state, ALICE);
    let coating = on_battlefield(&mut state, BOB, registered("Liquimetal Coating"));
    give_bob_priority(&mut state);

    activate_ability(
        &mut state,
        BOB,
        coating,
        TAP_ABILITY,
        vec![SpellTarget::Object(warded)],
        &[],
    )
    .unwrap();
    assert_eq!(state.stack.len(), 2);
    pass_all(&mut state).unwrap();

    assert!(state.stack.is_empty());
    assert!(!state
        .effective_card(warded)
        .unwrap()
        .card_types
        .contains(&CardType::Artifact));
}

#[test]
fn a_ward_keyword_granted_by_an_effect_triggers_too() {
    let mut state = main_phase_game();
    let bear = on_battlefield(&mut state, ALICE, creature(2, 2));
    state.add_continuous_effect(ContinuousEffect::new(
        bear,
        Layer::Ability,
        Duration::UntilEndOfTurn,
        AffectedSelector::Object(bear),
        Modification::AddKeyword(Keyword::Ward(WARD_COST)),
    ));
    let bolt = in_hand(&mut state, BOB, registered("Lightning Bolt"));
    state
        .get_player_mut(BOB)
        .unwrap()
        .mana_pool
        .add(ManaType::Red, 1);
    give_bob_priority(&mut state);

    let payment = [SymbolPayment {
        paid_with: vec![ManaType::Red],
    }];
    cast_spell(
        &mut state,
        BOB,
        bolt,
        &payment,
        vec![SpellTarget::Object(bear)],
    )
    .unwrap();

    let top = state.stack.entries().last().unwrap();
    assert!(matches!(
        top.kind,
        StackEntryKind::Ability {
            triggered: true,
            ..
        }
    ));
}
