use super::tests_support::{
    add_mana, answer, cast, game, in_hand, life, object, permanent, player, resolve, ALICE, BOB,
};
use crate::engine::actions::{activate_ability, pass_priority};
use crate::game::card::{CardType, ObjectId};
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};

const STARTING_LIFE: i32 = 20;
const GRAPESHOT_MANA: u32 = 2;
const RITUAL_MANA: u32 = 2;
const BOLT_MANA: u32 = 1;
const COUNTERSPELL_MANA: u32 = 2;
const MANAMORPHOSE_MANA: u32 = 2;
const RAL_MINUS_TWO: usize = 1;
const RAL_LOYALTY: u32 = 2;
const MAX_STEPS: usize = 64;
const MANA_COLORS: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

/// Resolves the whole stack, aiming each storm copy at Bob.
fn settle(state: &mut GameState) {
    for _ in 0..MAX_STEPS {
        if let Some(decision) = state.pending_decision.as_ref() {
            assert!(
                matches!(decision.kind, DecisionKind::ChooseObjects { .. }),
                "unexpected decision: {:?}",
                decision.kind
            );
            answer(state, ALICE, DecisionAnswer::Objects(vec![player(BOB)]));
            continue;
        }
        if state.stack.is_empty() {
            return;
        }
        resolve(state);
    }
    panic!("the stack did not settle");
}

fn grapeshot_at_bob(state: &mut GameState) -> ObjectId {
    let grapeshot = in_hand(state, ALICE, "Grapeshot");
    add_mana(state, ALICE, ManaType::Red, GRAPESHOT_MANA);
    cast(state, ALICE, grapeshot, vec![player(BOB)]).unwrap();
    grapeshot
}

#[test]
fn an_opponents_spell_counts_toward_storm() {
    let mut state = game();
    pass_priority(&mut state, ALICE).unwrap();
    let bolt = in_hand(&mut state, BOB, "Lightning Bolt");
    add_mana(&mut state, BOB, ManaType::Red, BOLT_MANA);
    cast(&mut state, BOB, bolt, vec![player(ALICE)]).unwrap();
    settle(&mut state);

    grapeshot_at_bob(&mut state);
    settle(&mut state);

    // CR 702.40a: one spell was cast before Grapeshot, so one copy.
    assert_eq!(state.turn_trackers.storm_counts, vec![1]);
    assert_eq!(life(&state, BOB), STARTING_LIFE - 2);
}

#[test]
fn a_countered_storm_spell_still_copies() {
    let mut state = game();
    let ritual = in_hand(&mut state, ALICE, "Pyretic Ritual");
    add_mana(&mut state, ALICE, ManaType::Red, RITUAL_MANA);
    cast(&mut state, ALICE, ritual, vec![]).unwrap();
    settle(&mut state);
    let grapeshot = grapeshot_at_bob(&mut state);

    // CR 702.40a: storm triggers on cast, so its copies do not need the
    // original to resolve.
    pass_priority(&mut state, ALICE).unwrap();
    let counterspell = in_hand(&mut state, BOB, "Counterspell");
    add_mana(&mut state, BOB, ManaType::Blue, COUNTERSPELL_MANA);
    cast(&mut state, BOB, counterspell, vec![object(grapeshot)]).unwrap();
    settle(&mut state);

    assert!(state.player_zones[ALICE].graveyard.contains(&grapeshot));
    assert_eq!(life(&state, BOB), STARTING_LIFE - 1);
}

#[test]
fn storm_copies_do_not_count_toward_a_later_storm_spell() {
    let mut state = game();
    let ritual = in_hand(&mut state, ALICE, "Pyretic Ritual");
    add_mana(&mut state, ALICE, ManaType::Red, RITUAL_MANA);
    cast(&mut state, ALICE, ritual, vec![]).unwrap();
    settle(&mut state);
    grapeshot_at_bob(&mut state);
    settle(&mut state);

    grapeshot_at_bob(&mut state);
    settle(&mut state);

    // CR 702.40a, 707.10: copies are not cast, so the second Grapeshot
    // counts the ritual and the first Grapeshot only.
    assert_eq!(state.turn_trackers.storm_counts, vec![1, 2]);
    assert_eq!(life(&state, BOB), STARTING_LIFE - 5);
}

#[test]
fn manamorphose_offers_only_the_five_colors() {
    let mut state = game();
    let manamorphose = in_hand(&mut state, ALICE, "Manamorphose");
    add_mana(&mut state, ALICE, ManaType::Red, MANAMORPHOSE_MANA);
    cast(&mut state, ALICE, manamorphose, vec![]).unwrap();
    resolve(&mut state);

    let decision = state.pending_decision.as_ref().unwrap();
    let DecisionKind::ChooseMode { options, .. } = &decision.kind else {
        panic!("unexpected decision: {:?}", decision.kind);
    };
    assert_eq!(options, &MANA_COLORS.map(String::from).to_vec());
}

fn leyline_prodigy(state: &mut GameState) -> ObjectId {
    let ral = permanent(state, ALICE, "Ral, Monsoon Mage");
    let card = state.objects.get_mut(&ral).unwrap();
    card.transform();
    card.loyalty_counters = RAL_LOYALTY;
    ral
}

#[test]
fn ral_minus_two_triggers_ward_as_it_is_activated() {
    let mut state = game();
    let ral = leyline_prodigy(&mut state);
    let kappa = permanent(&mut state, BOB, "Kappa Cannoneer");

    activate_ability(
        &mut state,
        ALICE,
        ral,
        RAL_MINUS_TWO,
        vec![object(kappa)],
        &[],
    )
    .unwrap();

    // CR 702.21a: ward triggers when the ability goes on the stack.
    assert_eq!(state.stack.len(), 2);
    settle(&mut state);
    assert_eq!(state.objects[&kappa].damage_marked, 0);
}

#[test]
fn ral_minus_two_can_target_a_battle() {
    let mut state = game();
    let ral = leyline_prodigy(&mut state);
    let battle = permanent(&mut state, BOB, "Ruby Medallion");
    let card = state.objects.get_mut(&battle).unwrap();
    card.definition.card_types = vec![CardType::Battle];

    activate_ability(
        &mut state,
        ALICE,
        ral,
        RAL_MINUS_TWO,
        vec![object(battle)],
        &[],
    )
    .unwrap();
}
