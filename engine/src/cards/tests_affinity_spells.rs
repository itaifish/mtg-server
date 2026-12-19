use super::tests_affinity_support::{choose, is_on_battlefield, paid, resolve_all};
use super::tests_support::{
    add_mana, answer, cast, game, graveyard, hand, in_hand, life, object, permanent, player,
    resolve, tokens_named, ALICE, BOB,
};
use crate::engine::actions::{activate_ability, cast_spell_with};
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::mana::ManaType;
use crate::game::stack::StackEntryKind;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};

const STARTING_LIFE: i32 = 20;
const SACRIFICE_ABILITY: usize = 0;

/// Bob is the active player and has priority, so he can cast an artifact.
fn bob_casts(state: &mut GameState) {
    state.active_player_index = 1;
    state.priority_index = 1;
}

fn alice_has_priority(state: &mut GameState) {
    state.priority_index = 0;
}

#[test]
fn sink_into_stupor_returns_an_opponents_spell_to_its_owners_hand() {
    let mut state = game();
    let bolt = in_hand(&mut state, BOB, "Lightning Bolt");
    let sink = in_hand(&mut state, ALICE, "Sink into Stupor");
    add_mana(&mut state, BOB, ManaType::Red, 1);
    add_mana(&mut state, ALICE, ManaType::Blue, 3);
    bob_casts(&mut state);
    cast(&mut state, BOB, bolt, vec![player(ALICE)]).unwrap();
    alice_has_priority(&mut state);

    cast(&mut state, ALICE, sink, vec![object(bolt)]).unwrap();
    resolve_all(&mut state);

    assert!(hand(&state, BOB).contains(&bolt));
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
}

#[test]
fn sink_into_stupor_cannot_target_a_land_or_its_casters_permanent() {
    let mut state = game();
    let land = permanent(&mut state, BOB, "Island");
    let mine = permanent(&mut state, ALICE, "Grizzly Bears");
    let theirs = permanent(&mut state, BOB, "Grizzly Bears");
    let sink = in_hand(&mut state, ALICE, "Sink into Stupor");
    add_mana(&mut state, ALICE, ManaType::Blue, 3);

    assert!(cast(&mut state, ALICE, sink, vec![object(land)]).is_err());
    assert!(cast(&mut state, ALICE, sink, vec![object(mine)]).is_err());
    cast(&mut state, ALICE, sink, vec![object(theirs)]).unwrap();
    resolve(&mut state);
    assert!(hand(&state, BOB).contains(&theirs));
}

/// Puts a Weapons Manufacturing trigger on the stack for Bob.
fn bob_trigger_on_stack(state: &mut GameState) -> ObjectId {
    permanent(state, BOB, "Weapons Manufacturing");
    let crypt = in_hand(state, BOB, "Tormod's Crypt");
    bob_casts(state);
    cast(state, BOB, crypt, vec![]).unwrap();
    resolve(state);
    state
        .stack
        .entries()
        .last()
        .filter(|entry| {
            matches!(
                entry.kind,
                StackEntryKind::Ability {
                    triggered: true,
                    ..
                }
            )
        })
        .map(|entry| entry.id)
        .expect("the Munitions trigger")
}

// CR 701.6a: a countered ability leaves the stack.
#[test]
fn consign_to_memory_counters_a_triggered_ability() {
    let mut state = game();
    let trigger = bob_trigger_on_stack(&mut state);
    let consign = in_hand(&mut state, ALICE, "Consign to Memory");
    add_mana(&mut state, ALICE, ManaType::Blue, 1);
    alice_has_priority(&mut state);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: consign,
            targets: Some(vec![object(trigger)]),
            replicate: Some(0),
            ..Default::default()
        },
    )
    .unwrap();
    resolve_all(&mut state);

    assert!(tokens_named(&state, "Munitions").is_empty());
}

#[test]
fn consign_to_memory_counters_a_colorless_spell_but_not_a_colored_one() {
    let mut state = game();
    let stone = in_hand(&mut state, BOB, "Mind Stone");
    add_mana(&mut state, BOB, ManaType::Colorless, 2);
    bob_casts(&mut state);
    cast(&mut state, BOB, stone, vec![]).unwrap();
    let consign = in_hand(&mut state, ALICE, "Consign to Memory");
    add_mana(&mut state, ALICE, ManaType::Blue, 1);
    alice_has_priority(&mut state);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: consign,
            targets: Some(vec![object(stone)]),
            replicate: Some(0),
            ..Default::default()
        },
    )
    .unwrap();
    resolve_all(&mut state);

    assert!(graveyard(&state, BOB).contains(&stone));
}

// CR 702.56a, 707.10c: each replicate payment makes a copy that may get a
// new target.
#[test]
fn shattering_spree_replicated_once_destroys_two_artifacts() {
    let mut state = game();
    let first = permanent(&mut state, BOB, "Mind Stone");
    let second = permanent(&mut state, BOB, "Tormod's Crypt");
    let spree = in_hand(&mut state, ALICE, "Shattering Spree");
    add_mana(&mut state, ALICE, ManaType::Red, 2);

    cast(&mut state, ALICE, spree, vec![object(first)]).unwrap();
    answer(&mut state, ALICE, DecisionAnswer::Number(1));
    resolve(&mut state);
    let decision = state.pending_decision.as_ref().expect("the copy's target");
    assert!(matches!(decision.kind, DecisionKind::ChooseObjects { .. }));
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(second)]),
    );
    resolve_all(&mut state);

    assert!(graveyard(&state, BOB).contains(&first));
    assert!(graveyard(&state, BOB).contains(&second));
    assert_eq!(graveyard(&state, ALICE), vec![spree]);
    assert!(state.objects.values().all(|card| !card.is_copy));
}

#[test]
fn galvanic_blast_deals_four_with_metalcraft() {
    let mut state = game();
    let blast = in_hand(&mut state, ALICE, "Galvanic Blast");
    add_mana(&mut state, ALICE, ManaType::Red, 1);
    cast(&mut state, ALICE, blast, vec![player(BOB)]).unwrap();
    resolve(&mut state);
    assert_eq!(life(&state, BOB), STARTING_LIFE - 2);

    for _ in 0..3 {
        permanent(&mut state, ALICE, "Tormod's Crypt");
    }
    let second = in_hand(&mut state, ALICE, "Galvanic Blast");
    add_mana(&mut state, ALICE, ManaType::Red, 1);
    cast(&mut state, ALICE, second, vec![player(BOB)]).unwrap();
    resolve(&mut state);
    assert_eq!(life(&state, BOB), STARTING_LIFE - 6);
}

#[test]
fn whipflare_spares_artifact_creatures() {
    let mut state = game();
    let bears = permanent(&mut state, BOB, "Grizzly Bears");
    let emissary = permanent(&mut state, BOB, "Pinnacle Emissary");
    let whipflare = in_hand(&mut state, ALICE, "Whipflare");
    add_mana(&mut state, ALICE, ManaType::Red, 2);

    cast(&mut state, ALICE, whipflare, vec![]).unwrap();
    resolve_all(&mut state);

    assert!(graveyard(&state, BOB).contains(&bears));
    assert!(is_on_battlefield(&state, emissary));
}

// CR 118.12a: the controller of the spell chooses whether to pay.
#[test]
fn metallic_rebuke_counters_unless_the_caster_pays_three() {
    let mut state = game();
    let bears = in_hand(&mut state, BOB, "Grizzly Bears");
    add_mana(&mut state, BOB, ManaType::Green, 2);
    bob_casts(&mut state);
    cast(&mut state, BOB, bears, vec![]).unwrap();
    let crypts: Vec<_> = (0..2)
        .map(|_| permanent(&mut state, ALICE, "Tormod's Crypt"))
        .collect();
    let rebuke = in_hand(&mut state, ALICE, "Metallic Rebuke");
    add_mana(&mut state, ALICE, ManaType::Blue, 1);
    alice_has_priority(&mut state);

    cast(&mut state, ALICE, rebuke, vec![object(bears)]).unwrap();
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(crypts.iter().copied().map(object).collect()),
    );
    resolve(&mut state);

    assert!(graveyard(&state, BOB).contains(&bears));
}

#[test]
fn metallic_rebuke_lets_the_caster_pay_with_untapped_lands() {
    let mut state = game();
    let bears = in_hand(&mut state, BOB, "Grizzly Bears");
    for _ in 0..3 {
        permanent(&mut state, BOB, "Forest");
    }
    add_mana(&mut state, BOB, ManaType::Green, 2);
    bob_casts(&mut state);
    cast(&mut state, BOB, bears, vec![]).unwrap();
    let rebuke = in_hand(&mut state, ALICE, "Metallic Rebuke");
    add_mana(&mut state, ALICE, ManaType::Blue, 3);
    alice_has_priority(&mut state);

    cast(&mut state, ALICE, rebuke, vec![object(bears)]).unwrap();
    resolve(&mut state);
    answer(&mut state, BOB, DecisionAnswer::YesNo(true));
    resolve_all(&mut state);

    assert!(is_on_battlefield(&state, bears));
}

#[test]
fn weapons_manufacturing_makes_munitions_that_shoot_when_they_leave() {
    let mut state = game();
    permanent(&mut state, ALICE, "Weapons Manufacturing");
    permanent(&mut state, ALICE, "Claws of Gix");
    let crypt = in_hand(&mut state, ALICE, "Tormod's Crypt");

    cast(&mut state, ALICE, crypt, vec![]).unwrap();
    resolve_all(&mut state);
    let munitions = tokens_named(&state, "Munitions");
    assert_eq!(munitions.len(), 1);

    let claws = state
        .battlefield
        .iter()
        .copied()
        .find(|id| state.objects[id].definition.name == "Claws of Gix")
        .unwrap();
    add_mana(&mut state, ALICE, ManaType::Colorless, 1);
    activate_ability(
        &mut state,
        ALICE,
        claws,
        SACRIFICE_ABILITY,
        vec![],
        &[paid(ManaType::Colorless, 1)],
    )
    .unwrap();
    choose(&mut state, ALICE, "Munitions");
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![player(BOB)]),
    );
    resolve_all(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - 2);
    assert!(tokens_named(&state, "Munitions").is_empty());
}

#[test]
fn weapons_manufacturing_ignores_tokens() {
    let mut state = game();
    permanent(&mut state, ALICE, "Weapons Manufacturing");
    permanent(&mut state, ALICE, "Pinnacle Emissary");
    let crypt = in_hand(&mut state, ALICE, "Tormod's Crypt");

    cast(&mut state, ALICE, crypt, vec![]).unwrap();
    resolve_all(&mut state);

    assert_eq!(tokens_named(&state, "Drone").len(), 1);
    assert_eq!(tokens_named(&state, "Munitions").len(), 1);
}
