use super::tests_affinity_support::is_on_battlefield;
use super::tests_support::{
    add_mana, answer, cast, game, graveyard, in_hand, object, permanent, player, resolve, ALICE,
    BOB,
};
use crate::engine::actions::activate_ability;
use crate::engine::state_based;
use crate::game::card::ObjectId;
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::mana::ManaType;
use crate::game::stack::StackEntryKind;
use crate::game::state::tests_helper::{add_watcher, triggers_from};
use crate::game::state::{lore_counter, DecisionAnswer, GameState};

const LILIANA_MINUS_SIX: usize = 2;
const LILIANA_ULTIMATE_LOYALTY: u32 = 6;
const URZAS_SAGA_FINAL_CHAPTER: u32 = 3;
const SECOND_PILE: u32 = 1;

fn sacrifice_watcher(state: &mut GameState, owner: &str, whose: TriggerPlayerRef) -> ObjectId {
    add_watcher(
        state,
        owner,
        TriggerEvent::Sacrifices,
        vec![TriggerFilter::ControlledBy(whose)],
    )
}

// CR 701.21a: "That player sacrifices all permanents in the pile of their
// choice."
#[test]
fn liliana_minus_six_makes_the_target_player_sacrifice_the_chosen_pile() {
    let mut state = game();
    let liliana = in_hand(&mut state, ALICE, "Liliana of the Veil");
    add_mana(&mut state, ALICE, ManaType::Black, 3);
    cast(&mut state, ALICE, liliana, vec![]).unwrap();
    resolve(&mut state);
    state.objects.get_mut(&liliana).unwrap().loyalty_counters = LILIANA_ULTIMATE_LOYALTY;
    let kept = permanent(&mut state, BOB, "Grizzly Bears");
    let sacrificed = permanent(&mut state, BOB, "Swamp");
    let watcher = sacrifice_watcher(&mut state, ALICE, TriggerPlayerRef::Opponent);

    activate_ability(
        &mut state,
        ALICE,
        liliana,
        LILIANA_MINUS_SIX,
        vec![player(BOB)],
        &[],
    )
    .unwrap();
    resolve(&mut state);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(kept)]),
    );
    answer(&mut state, BOB, DecisionAnswer::Modes(vec![SECOND_PILE]));

    assert!(is_on_battlefield(&state, kept));
    assert!(graveyard(&state, BOB).contains(&sacrificed));
    let sacrifice_triggers = triggers_from(&state, watcher)
        + state
            .stack
            .entries()
            .iter()
            .filter(|entry| {
                matches!(entry.kind, StackEntryKind::Ability { source_id, .. } if source_id == watcher)
            })
            .count();
    assert_eq!(sacrifice_triggers, 1);
}

// CR 714.4: the Saga's controller sacrifices it after the final chapter.
#[test]
fn a_finished_saga_is_sacrificed_by_its_controller() {
    let mut state = game();
    let saga = permanent(&mut state, ALICE, "Urza's Saga");
    state
        .objects
        .get_mut(&saga)
        .unwrap()
        .add_counters(lore_counter(), URZAS_SAGA_FINAL_CHAPTER);
    let watcher = sacrifice_watcher(&mut state, ALICE, TriggerPlayerRef::You);

    state_based::check(&mut state);

    assert!(graveyard(&state, ALICE).contains(&saga));
    assert_eq!(triggers_from(&state, watcher), 1);
}
