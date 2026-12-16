use super::tests_support::{
    add_mana, answer, cast, game, in_hand, life, object, permanent, player, resolve, ALICE, BOB,
};
use crate::engine::actions::cast_spell_with;
use crate::game::casting::CastRequest;
use crate::game::mana::{ManaType, SymbolPayment};
use crate::game::state::{DecisionAnswer, GameState};

const GRAPESHOT_WITH_DAMAGE_BONUS: i32 = 17;

fn ritual_costs_one_red_with_a_cost_reducer() {
    let mut state = game();
    permanent(&mut state, ALICE, "Ruby Medallion");
    let ritual = in_hand(&mut state, ALICE, "Pyretic Ritual");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, ritual, vec![]).unwrap();
    resolve(&mut state);

    assert_eq!(
        state
            .get_player(ALICE)
            .unwrap()
            .mana_pool
            .available(ManaType::Red),
        3
    );
}

#[test]
fn ral_leyline_prodigy_loyalty_abilities_work() {
    let mut state = game();
    let ral = permanent(&mut state, ALICE, "Ral, Monsoon Mage");
    state.objects.get_mut(&ral).unwrap().transform();
    state.objects.get_mut(&ral).unwrap().loyalty_counters = 2;

    crate::engine::actions::activate_ability(&mut state, ALICE, ral, 1, vec![player(BOB)], &[])
        .unwrap();
    resolve(&mut state);
    assert_eq!(life(&state, BOB), 18);

    let mut state = game();
    let ral = permanent(&mut state, ALICE, "Ral, Monsoon Mage");
    state.objects.get_mut(&ral).unwrap().transform();
    state.objects.get_mut(&ral).unwrap().loyalty_counters = 8;
    let exiled = crate::cards::tests_support::in_library(
        &mut state,
        ALICE,
        &["Pyretic Ritual", "Desperate Ritual"],
    );

    crate::engine::actions::activate_ability(&mut state, ALICE, ral, 2, vec![], &[]).unwrap();
    resolve(&mut state);

    for card in exiled {
        assert!(state.may_cast_free_from_exile(ALICE, card));
    }
}

#[test]
fn ruby_medallion_reduces_red_spells_by_one_generic_mana() {
    ritual_costs_one_red_with_a_cost_reducer();
}

#[test]
fn ral_reduces_instants_and_sorceries_and_flips_on_cast() {
    let mut state = game();
    let ral = permanent(&mut state, ALICE, "Ral, Monsoon Mage");
    let ritual = in_hand(&mut state, ALICE, "Pyretic Ritual");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, ritual, vec![]).unwrap();
    resolve(&mut state);
    if state.pending_decision.is_some() {
        answer(&mut state, ALICE, DecisionAnswer::YesNo(true));
    }

    let flipped = state.objects[&ral].transformed || life(&state, ALICE) == 19;
    assert!(flipped, "the coin flip did not have either result");
    resolve(&mut state);
}

fn resolve_stack_answers(state: &mut GameState) {
    for _ in 0..16 {
        let Some(decision) = state.pending_decision.as_ref() else {
            if state.stack.is_empty() {
                return;
            }
            resolve(state);
            continue;
        };
        match decision.kind {
            crate::game::state::DecisionKind::YesNo => {
                answer(state, ALICE, DecisionAnswer::YesNo(false));
            }
            crate::game::state::DecisionKind::ChooseObjects { .. } => {
                answer(state, ALICE, DecisionAnswer::Objects(vec![player(BOB)]));
            }
            _ => panic!("unexpected decision: {:?}", decision.kind),
        }
    }
    panic!("the stack did not settle");
}

fn activate(state: &mut GameState, source: crate::game::card::ObjectId, index: usize) {
    let payment = [
        SymbolPayment {
            paid_with: vec![ManaType::Red, ManaType::Red],
        },
        SymbolPayment {
            paid_with: vec![ManaType::Red],
        },
    ];
    crate::engine::actions::activate_ability(state, ALICE, source, index, vec![], &payment)
        .unwrap();
}

#[test]
fn artist_talents_third_level_adds_two_to_noncombat_damage() {
    let mut state = game();
    let talent = permanent(&mut state, ALICE, "Artist's Talent");
    add_mana(&mut state, ALICE, ManaType::Red, 6);

    activate(&mut state, talent, 0);
    resolve(&mut state);
    activate(&mut state, talent, 1);
    resolve(&mut state);
    assert_eq!(state.class_level(talent), 3);

    let grapeshot = in_hand(&mut state, ALICE, "Grapeshot");
    add_mana(&mut state, ALICE, ManaType::Red, 2);
    cast(&mut state, ALICE, grapeshot, vec![player(BOB)]).unwrap();
    resolve_stack_answers(&mut state);

    assert_eq!(life(&state, BOB), GRAPESHOT_WITH_DAMAGE_BONUS);
}

#[test]
fn prismatic_ending_exiles_a_nonland_permanent() {
    let mut state = game();
    let ending = in_hand(&mut state, ALICE, "Prismatic Ending");
    let bears = permanent(&mut state, BOB, "Mox Opal");
    add_mana(&mut state, ALICE, ManaType::White, 2);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: ending,
            targets: Some(vec![object(bears)]),
            x: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);

    assert!(state.exile.contains(&bears));
}

#[test]
fn wear_destroys_an_artifact() {
    let mut state = game();
    let wear_tear = in_hand(&mut state, ALICE, "Wear // Tear");
    let artifact = permanent(&mut state, BOB, "Ruby Medallion");
    add_mana(&mut state, ALICE, ManaType::Red, 2);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: wear_tear,
            targets: Some(vec![object(artifact)]),
            modes: Some(vec![0]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);

    assert!(state
        .player_zones
        .values()
        .any(|zones| zones.graveyard.contains(&artifact)));
}

#[test]
fn thoughtseize_takes_a_nonland_card_and_costs_two_life() {
    let mut state = game();
    let thoughtseize = in_hand(&mut state, ALICE, "Thoughtseize");
    let ritual = in_hand(&mut state, BOB, "Pyretic Ritual");
    add_mana(&mut state, ALICE, ManaType::Black, 1);

    cast(&mut state, ALICE, thoughtseize, vec![player(BOB)]).unwrap();
    resolve(&mut state);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(ritual)]),
    );
    resolve(&mut state);

    assert!(state.player_zones[BOB].graveyard.contains(&ritual));
    assert_eq!(life(&state, ALICE), 18);
}
