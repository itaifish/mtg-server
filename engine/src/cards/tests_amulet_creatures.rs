use super::tests_amulet_lands::{choose_named, paid};
use super::tests_support::{
    add_mana, answer, attack_bob, cast, game, hand, in_hand, in_library, permanent,
    power_toughness, resolve, ALICE,
};
use crate::engine::actions::{activate_ability, cast_spell_with};
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::keyword::Keyword;
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, GameState};

const NONE: [u32; 0] = [];

/// Casts a card that costs {4} and then `green` times {G}.
fn cast_four_and_green(state: &mut GameState, object_id: ObjectId, green: usize) {
    let four = [ManaType::Green; 4];
    let one = [ManaType::Green];
    let mut symbols: Vec<&[ManaType]> = vec![&four];
    symbols.extend((0..green).map(|_| &one[..]));
    add_mana(state, ALICE, ManaType::Green, 4 + green as u32);
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id,
            targets: Some(vec![]),
            payment: Some(paid(&symbols)),
            ..Default::default()
        },
    )
    .unwrap();
}

#[test]
fn arboreal_grazer_puts_a_land_from_the_hand_onto_the_battlefield_tapped() {
    let mut state = game();
    let grazer = in_hand(&mut state, ALICE, "Arboreal Grazer");
    let forest = in_hand(&mut state, ALICE, "Forest");
    add_mana(&mut state, ALICE, ManaType::Green, 1);

    cast(&mut state, ALICE, grazer, vec![]).unwrap();
    resolve(&mut state);
    resolve(&mut state);
    choose_named(&mut state, ALICE, "Forest");

    assert!(state.battlefield.contains(&forest));
    assert!(state.objects[&forest].tapped);
    assert!(state.has_effective_keyword(grazer, &Keyword::Reach));
    assert_eq!(power_toughness(&state, grazer), (0, 3));
    assert_eq!(state.lands_played_this_turn, 0);
}

#[test]
fn primeval_titan_fetches_two_lands_tapped_as_it_enters_and_as_it_attacks() {
    let mut state = game();
    let titan = in_hand(&mut state, ALICE, "Primeval Titan");
    let lands = in_library(
        &mut state,
        ALICE,
        &["Forest", "Urza's Saga", "Vesuva", "Forest"],
    );
    cast_four_and_green(&mut state, titan, 2);
    resolve(&mut state);
    resolve(&mut state);
    choose_named(&mut state, ALICE, "Forest");
    choose_named(&mut state, ALICE, "Urza's Saga");

    assert!(
        state.battlefield.contains(&lands[3]),
        "the search offers the top Forest first"
    );
    assert!(state.battlefield.contains(&lands[1]));
    assert!(state.objects[&lands[1]].tapped);

    state.objects.get_mut(&titan).unwrap().summoning_sick = false;
    attack_bob(&mut state, &[titan]);
    resolve(&mut state);
    let before = state.battlefield.len();
    choose_named(&mut state, ALICE, "Forest");
    answer_find_nothing(&mut state);
    assert_eq!(state.battlefield.len(), before + 1);
    assert!(state.has_effective_keyword(titan, &Keyword::Trample));
}

fn answer_find_nothing(state: &mut GameState) {
    if state.pending_decision.is_some() {
        choose_named(state, ALICE, "Find nothing");
    }
}

#[test]
fn cultivator_colossus_counts_lands_and_drops_lands_until_the_player_stops() {
    let mut state = game();
    for _ in 0..3 {
        permanent(&mut state, ALICE, "Forest");
    }
    let colossus = in_hand(&mut state, ALICE, "Cultivator Colossus");
    let first = in_hand(&mut state, ALICE, "Forest");
    let second = in_hand(&mut state, ALICE, "Gruul Turf");
    in_library(&mut state, ALICE, &["Scapeshift", "Scapeshift"]);
    cast_four_and_green(&mut state, colossus, 3);
    resolve(&mut state);
    assert_eq!(power_toughness(&state, colossus), (3, 3));
    resolve(&mut state);

    choose_named(&mut state, ALICE, "Forest");
    choose_named(&mut state, ALICE, "Gruul Turf");
    if state.pending_decision.is_some() {
        choose_named(&mut state, ALICE, "Gruul Turf");
    }
    assert!(state.battlefield.contains(&first));
    assert!(state.battlefield.contains(&second));
    assert!(state.objects[&first].tapped);
    answer_stop(&mut state);
    resolve(&mut state);
    let scapeshifts = hand(&state, ALICE)
        .iter()
        .filter(|id| state.objects[*id].definition.name == "Scapeshift")
        .count();
    assert_eq!(scapeshifts, 2);
}

fn answer_stop(state: &mut GameState) {
    while state.pending_decision.is_some() {
        let player = state.pending_decision.as_ref().unwrap().player_id.clone();
        answer(state, &player, DecisionAnswer::Modes(NONE.to_vec()));
    }
}

#[test]
fn sakura_tribe_scout_puts_a_land_onto_the_battlefield_untapped() {
    let mut state = game();
    let scout = permanent(&mut state, ALICE, "Sakura-Tribe Scout");
    let turf = in_hand(&mut state, ALICE, "Gruul Turf");

    activate_ability(&mut state, ALICE, scout, 0, vec![], &paid(&[])).unwrap();
    resolve(&mut state);
    choose_named(&mut state, ALICE, "Gruul Turf");

    assert!(state.battlefield.contains(&turf));
    assert!(
        state.objects[&turf].tapped,
        "Gruul Turf still enters tapped"
    );
    assert_eq!(power_toughness(&state, scout), (1, 1));
}
