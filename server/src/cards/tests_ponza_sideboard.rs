use super::tests_affinity_support::paid;
use super::tests_ponza_support::{
    alice_has_priority, bob_has_priority, bobs_turn, is_on_battlefield, no, yes, zone_of,
};
use super::tests_rakdos_support::settle;
use super::tests_support::{
    add_mana, cast, game, graveyard, in_hand, in_library, life, object, permanent, player, resolve,
    tokens_named, ALICE, BOB,
};
use crate::engine::actions::tests_support::assert_illegal;
use crate::engine::actions::{activate_ability, pass_priority, play_land};
use crate::game::card::ObjectId;
use crate::game::continuous::CANT_CAST_FROM_ZONE;
use crate::game::mana::ManaType;
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

const PRIEST: &str = "Containment Priest";
const MAGISTRATE: &str = "Drannith Magistrate";
const SQUELCHER: &str = "Hexing Squelcher";
const EMPERION: &str = "Platinum Emperion";
const MADCAP: &str = "Madcap Experiment";
const BOLT: &str = "Lightning Bolt";
const BEARS: &str = "Grizzly Bears";
const STARTING_LIFE: i32 = 20;
const WARD_LIFE: i32 = 2;
const SECOND_ABILITY: usize = 1;

/// Bob casts the card at `target` while Alice has a spell on the stack or
/// has passed priority in her main phase.
fn bob_responds(state: &mut GameState, name: &str, mana: ManaType, target: ObjectId) -> ObjectId {
    let spell = in_hand(state, BOB, name);
    let cost = state.objects[&spell]
        .definition
        .mana_cost
        .as_ref()
        .map_or(0, |cost| cost.symbols.len());
    add_mana(state, BOB, mana, u32::try_from(cost).unwrap());
    pass_priority(state, ALICE).unwrap();
    cast(state, BOB, spell, vec![object(target)]).unwrap();
    spell
}

fn madcap(state: &mut GameState, caster: &str) {
    let spell = in_hand(state, caster, MADCAP);
    add_mana(state, caster, ManaType::Red, 4);
    cast(state, caster, spell, vec![]).unwrap();
    resolve(state);
}

#[test]
fn containment_priest_exiles_a_creature_that_an_effect_puts_onto_the_battlefield() {
    let mut state = game();
    permanent(&mut state, ALICE, PRIEST);
    let emperion = in_library(&mut state, ALICE, &[EMPERION])[0];

    madcap(&mut state, ALICE);

    assert_eq!(zone_of(&state, emperion), Some(ZoneType::Exile));
    assert_eq!(life(&state, ALICE), STARTING_LIFE - 1);
}

#[test]
fn containment_priest_exiles_the_creature_of_an_opponent_too() {
    let mut state = game();
    permanent(&mut state, ALICE, PRIEST);
    let emperion = in_library(&mut state, BOB, &[EMPERION])[0];
    bobs_turn(&mut state);

    madcap(&mut state, BOB);

    assert_eq!(zone_of(&state, emperion), Some(ZoneType::Exile));
}

#[test]
fn containment_priest_lets_a_creature_that_was_cast_enter() {
    let mut state = game();
    permanent(&mut state, ALICE, PRIEST);
    let bears = in_hand(&mut state, ALICE, BEARS);
    add_mana(&mut state, ALICE, ManaType::Green, 2);

    cast(&mut state, ALICE, bears, vec![]).unwrap();
    resolve(&mut state);

    assert!(is_on_battlefield(&state, bears));
}

#[test]
fn containment_priest_lets_a_token_and_a_noncreature_artifact_enter() {
    let mut state = game();
    permanent(&mut state, ALICE, PRIEST);
    let castle = permanent(&mut state, ALICE, "Castle Ardenvale");
    let chalice = in_library(&mut state, ALICE, &["Chalice of the Void"])[0];
    add_mana(&mut state, ALICE, ManaType::White, 4);
    let payment = [
        paid(ManaType::White, 2),
        paid(ManaType::White, 1),
        paid(ManaType::White, 1),
    ];

    activate_ability(&mut state, ALICE, castle, SECOND_ABILITY, vec![], &payment).unwrap();
    resolve(&mut state);
    madcap(&mut state, ALICE);

    assert_eq!(tokens_named(&state, "Human").len(), 1);
    assert!(is_on_battlefield(&state, chalice));
}

#[test]
fn containment_priest_has_flash() {
    let mut state = game();
    let priest = in_hand(&mut state, ALICE, PRIEST);
    add_mana(&mut state, ALICE, ManaType::White, 2);
    bobs_turn(&mut state);
    alice_has_priority(&mut state);

    cast(&mut state, ALICE, priest, vec![]).unwrap();
    settle(&mut state);

    assert!(is_on_battlefield(&state, priest));
}

fn bob_exiles_top_card_to_play(state: &mut GameState, name: &str) -> ObjectId {
    let monastery = permanent(state, BOB, "Cori Mountain Monastery");
    let card = in_library(state, BOB, &[name])[0];
    add_mana(state, BOB, ManaType::Red, 4);
    bobs_turn(state);
    let payment = [paid(ManaType::Red, 3), paid(ManaType::Red, 1)];
    activate_ability(state, BOB, monastery, SECOND_ABILITY, vec![], &payment).unwrap();
    resolve(state);
    bob_has_priority(state);
    card
}

#[test]
fn drannith_magistrate_stops_an_opponent_from_casting_a_card_from_exile() {
    let mut state = game();
    permanent(&mut state, ALICE, MAGISTRATE);
    let bolt = bob_exiles_top_card_to_play(&mut state, BOLT);
    add_mana(&mut state, BOB, ManaType::Red, 1);

    assert_illegal(
        cast(&mut state, BOB, bolt, vec![object(bolt)]),
        CANT_CAST_FROM_ZONE,
    );
    assert_eq!(zone_of(&state, bolt), Some(ZoneType::Exile));
}

// CR 305.1: playing a land is not casting a spell.
#[test]
fn drannith_magistrate_lets_an_opponent_play_a_land_from_exile() {
    let mut state = game();
    permanent(&mut state, ALICE, MAGISTRATE);
    let plains = bob_exiles_top_card_to_play(&mut state, "Plains");

    play_land(&mut state, BOB, plains).unwrap();

    assert!(is_on_battlefield(&state, plains));
}

#[test]
fn drannith_magistrate_lets_an_opponent_cast_from_their_hand() {
    let mut state = game();
    let magistrate = permanent(&mut state, ALICE, MAGISTRATE);

    bob_responds(&mut state, BOLT, ManaType::Red, magistrate);
    resolve(&mut state);

    assert_eq!(graveyard(&state, ALICE), [magistrate]);
}

#[test]
fn drannith_magistrate_lets_its_controller_cast_from_exile() {
    let mut state = game();
    let monastery = permanent(&mut state, ALICE, "Cori Mountain Monastery");
    let bolt = in_library(&mut state, ALICE, &[BOLT])[0];
    permanent(&mut state, ALICE, MAGISTRATE);
    add_mana(&mut state, ALICE, ManaType::Red, 5);
    let payment = [paid(ManaType::Red, 3), paid(ManaType::Red, 1)];

    activate_ability(
        &mut state,
        ALICE,
        monastery,
        SECOND_ABILITY,
        vec![],
        &payment,
    )
    .unwrap();
    resolve(&mut state);
    cast(&mut state, ALICE, bolt, vec![player(BOB)]).unwrap();
    resolve(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - 3);
}

// CR 101.2: the spell stays on the stack.
#[test]
fn hexing_squelcher_cannot_be_countered() {
    let mut state = game();
    let squelcher = in_hand(&mut state, ALICE, SQUELCHER);
    add_mana(&mut state, ALICE, ManaType::Red, 2);
    cast(&mut state, ALICE, squelcher, vec![]).unwrap();

    bob_responds(&mut state, "Strix Serenade", ManaType::Blue, squelcher);
    resolve(&mut state);
    assert!(state.stack.contains(&squelcher));
    settle(&mut state);

    assert!(is_on_battlefield(&state, squelcher));
}

#[test]
fn spells_of_the_controller_of_hexing_squelcher_cannot_be_countered() {
    let mut state = game();
    permanent(&mut state, ALICE, SQUELCHER);
    let bears = in_hand(&mut state, ALICE, BEARS);
    add_mana(&mut state, ALICE, ManaType::Green, 2);
    cast(&mut state, ALICE, bears, vec![]).unwrap();

    bob_responds(&mut state, "Counterspell", ManaType::Blue, bears);
    settle(&mut state);

    assert!(is_on_battlefield(&state, bears));
}

#[test]
fn spells_of_an_opponent_of_hexing_squelcher_are_countered() {
    let mut state = game();
    permanent(&mut state, BOB, SQUELCHER);
    let bears = in_hand(&mut state, ALICE, BEARS);
    add_mana(&mut state, ALICE, ManaType::Green, 2);
    cast(&mut state, ALICE, bears, vec![]).unwrap();

    bob_responds(&mut state, "Counterspell", ManaType::Blue, bears);
    settle(&mut state);

    assert_eq!(graveyard(&state, ALICE), [bears]);
}

#[test]
fn the_ward_of_hexing_squelcher_counters_a_spell_whose_controller_does_not_pay_two_life() {
    let mut state = game();
    let squelcher = permanent(&mut state, ALICE, SQUELCHER);

    let bolt = bob_responds(&mut state, BOLT, ManaType::Red, squelcher);
    resolve(&mut state);
    no(&mut state, BOB);
    settle(&mut state);

    assert!(is_on_battlefield(&state, squelcher));
    assert_eq!(graveyard(&state, BOB), [bolt]);
    assert_eq!(life(&state, BOB), STARTING_LIFE);
}

#[test]
fn a_spell_whose_controller_pays_two_life_gets_past_the_ward_of_hexing_squelcher() {
    let mut state = game();
    let squelcher = permanent(&mut state, ALICE, SQUELCHER);

    bob_responds(&mut state, BOLT, ManaType::Red, squelcher);
    resolve(&mut state);
    yes(&mut state, BOB);
    settle(&mut state);

    assert_eq!(graveyard(&state, ALICE), [squelcher]);
    assert_eq!(life(&state, BOB), STARTING_LIFE - WARD_LIFE);
}

#[test]
fn hexing_squelcher_gives_the_ward_to_the_other_creatures_of_its_controller() {
    let mut state = game();
    permanent(&mut state, ALICE, SQUELCHER);
    let bears = permanent(&mut state, ALICE, BEARS);
    let theirs = permanent(&mut state, BOB, "Savannah Lions");

    let bolt = bob_responds(&mut state, BOLT, ManaType::Red, bears);
    resolve(&mut state);
    no(&mut state, BOB);
    settle(&mut state);

    assert!(is_on_battlefield(&state, bears));
    assert_eq!(graveyard(&state, BOB), [bolt]);

    alice_has_priority(&mut state);
    let second = in_hand(&mut state, ALICE, BOLT);
    add_mana(&mut state, ALICE, ManaType::Red, 1);
    cast(&mut state, ALICE, second, vec![object(theirs)]).unwrap();
    settle(&mut state);
    assert!(
        graveyard(&state, BOB).contains(&theirs),
        "Bob's creature has no ward"
    );
}

#[test]
fn the_ward_does_not_trigger_for_a_spell_of_the_controller_of_hexing_squelcher() {
    let mut state = game();
    let squelcher = permanent(&mut state, ALICE, SQUELCHER);
    let bolt = in_hand(&mut state, ALICE, BOLT);
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, bolt, vec![object(squelcher)]).unwrap();
    resolve(&mut state);

    assert!(state.pending_decision.is_none());
    assert_eq!(graveyard(&state, ALICE), [bolt, squelcher]);
}

// CR 119.8
#[test]
fn a_player_whose_life_total_cannot_change_cannot_pay_for_the_ward() {
    let mut state = game();
    let squelcher = permanent(&mut state, ALICE, SQUELCHER);
    permanent(&mut state, BOB, EMPERION);

    let bolt = bob_responds(&mut state, BOLT, ManaType::Red, squelcher);
    resolve(&mut state);

    assert!(state.pending_decision.is_none());
    assert_eq!(graveyard(&state, BOB), [bolt]);
    assert!(is_on_battlefield(&state, squelcher));
}
