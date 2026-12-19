use super::tests_eldrazi_support::{BEARS, BOLT, ELVES, WAIL};
use super::tests_grixis_support::settle;
use super::tests_ponza_support::{alice_has_priority, bobs_turn};
use super::tests_support::{
    add_mana, cast, game, graveyard, in_hand, object, permanent, player, power_toughness,
    tokens_named, ALICE, BOB,
};
use crate::engine::actions::cast_spell_with;
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::mana::ManaType;
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

const EXILE_MODE: u32 = 0;
const COUNTER_MODE: u32 = 1;
const SCION_MODE: u32 = 2;
const WAIL_MANA: u32 = 2;
const SCION: &str = "Eldrazi Scion";
const SCION_SIZE: i32 = 1;
const RAGAVAN: &str = "Ragavan, Nimble Pilferer";
const THOUGHTSEIZE: &str = "Thoughtseize";

fn cast_wail(state: &mut GameState, mode: u32, targets: Vec<SpellTarget>) -> bool {
    let wail = in_hand(state, ALICE, WAIL);
    add_mana(state, ALICE, ManaType::Colorless, WAIL_MANA);
    let request = CastRequest {
        object_id: wail,
        modes: Some(vec![mode]),
        targets: Some(targets),
        ..Default::default()
    };
    cast_spell_with(state, ALICE, request).is_ok()
}

fn exiles(name: &str) -> bool {
    let mut state = game();
    let creature: ObjectId = permanent(&mut state, BOB, name);
    if !cast_wail(&mut state, EXILE_MODE, vec![object(creature)]) {
        return false;
    }
    settle(&mut state);
    state.exile.contains(&creature)
}

#[test]
fn warping_wail_exiles_a_creature_with_power_or_toughness_one_or_less() {
    assert!(exiles(ELVES), "1/1");
    assert!(exiles(RAGAVAN), "2/1");
    assert!(!exiles(BEARS), "2/2");
}

#[test]
fn warping_wail_counters_a_sorcery_spell() {
    let mut state = game();
    bobs_turn(&mut state);
    let seize = in_hand(&mut state, BOB, THOUGHTSEIZE);
    add_mana(&mut state, BOB, ManaType::Black, 1);
    cast(&mut state, BOB, seize, vec![player(ALICE)]).unwrap();
    alice_has_priority(&mut state);

    assert!(cast_wail(&mut state, COUNTER_MODE, vec![object(seize)]));
    settle(&mut state);

    assert_eq!(graveyard(&state, BOB), [seize]);
}

#[test]
fn warping_wail_cannot_counter_an_instant() {
    let mut state = game();
    bobs_turn(&mut state);
    let bolt = in_hand(&mut state, BOB, BOLT);
    add_mana(&mut state, BOB, ManaType::Red, 1);
    cast(&mut state, BOB, bolt, vec![player(ALICE)]).unwrap();
    alice_has_priority(&mut state);

    assert!(!cast_wail(&mut state, COUNTER_MODE, vec![object(bolt)]));
}

#[test]
fn warping_wail_makes_a_one_one_eldrazi_scion_that_sacrifices_for_colorless() {
    let mut state = game();

    assert!(cast_wail(&mut state, SCION_MODE, vec![]));
    settle(&mut state);

    let scions = tokens_named(&state, SCION);
    assert_eq!(scions.len(), 1);
    assert_eq!(power_toughness(&state, scions[0]), (SCION_SIZE, SCION_SIZE));
    let card = state.effective_card(scions[0]).unwrap();
    assert!(card.colors.is_empty());
    assert_eq!(card.subtypes, ["Eldrazi", "Scion"]);
    assert_eq!(card.abilities.activated[&ZoneType::Battlefield].len(), 1);
}
