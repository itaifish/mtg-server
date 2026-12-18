use std::collections::BTreeSet;

use super::tests_control_support::is_tapped;
use super::tests_support::{
    answer, definition, game, in_hand, in_library, life, permanent, resolve, ALICE,
};
use crate::engine::actions::{activate_ability, play_land};
use crate::game::ability::{all_activated, AbilityEffect};
use crate::game::card::ObjectId;
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};
use crate::game::zone::ZoneType;

const STARTING_LIFE: i32 = 20;
const FETCH_LIFE: i32 = 1;
const SHOCK_LIFE: i32 = 2;
const FETCH_ABILITY: usize = 0;

/// The deck's lands other than its fetch lands, with the mana each one makes.
const MANA_LANDS: [(&str, &[ManaType]); 10] = [
    ("Breeding Pool", &[ManaType::Green, ManaType::Blue]),
    ("Godless Shrine", &[ManaType::White, ManaType::Black]),
    ("Hallowed Fountain", &[ManaType::White, ManaType::Blue]),
    ("Island", &[ManaType::Blue]),
    ("Meticulous Archive", &[ManaType::White, ManaType::Blue]),
    ("Plains", &[ManaType::White]),
    ("Shadowy Backstreet", &[ManaType::White, ManaType::Black]),
    ("Swamp", &[ManaType::Black]),
    ("Undercity Sewers", &[ManaType::Blue, ManaType::Black]),
    ("Watery Grave", &[ManaType::Blue, ManaType::Black]),
];
const SURVEIL_LANDS: [&str; 3] = [
    "Meticulous Archive",
    "Shadowy Backstreet",
    "Undercity Sewers",
];
const FLOODED_STRAND: &str = "Flooded Strand";
const MARSH_FLATS: &str = "Marsh Flats";
const POLLUTED_DELTA: &str = "Polluted Delta";
/// CR 701.23a, 305.6: each fetch land finds the lands of the deck that
/// have one of its two basic land types.
const FETCHABLE: [(&str, &[&str]); 3] = [
    (
        FLOODED_STRAND,
        &[
            "Breeding Pool",
            "Godless Shrine",
            "Hallowed Fountain",
            "Island",
            "Meticulous Archive",
            "Plains",
            "Shadowy Backstreet",
            "Undercity Sewers",
            "Watery Grave",
        ],
    ),
    (
        MARSH_FLATS,
        &[
            "Godless Shrine",
            "Hallowed Fountain",
            "Meticulous Archive",
            "Plains",
            "Shadowy Backstreet",
            "Swamp",
            "Undercity Sewers",
            "Watery Grave",
        ],
    ),
    (
        POLLUTED_DELTA,
        &[
            "Breeding Pool",
            "Godless Shrine",
            "Hallowed Fountain",
            "Island",
            "Meticulous Archive",
            "Shadowy Backstreet",
            "Swamp",
            "Undercity Sewers",
            "Watery Grave",
        ],
    ),
];

fn mana_types(name: &str) -> Vec<ManaType> {
    all_activated(&definition(name), ZoneType::Battlefield)
        .iter()
        .flat_map(|ability| match &ability.effect {
            AbilityEffect::AddMana(produced) => produced.clone(),
            _ => vec![],
        })
        .map(|production| production.mana_type)
        .collect()
}

fn library_names(state: &GameState) -> BTreeSet<String> {
    state.player_zones[ALICE]
        .library
        .iter()
        .map(|id| state.objects[id].definition.name.clone())
        .collect()
}

/// Cracks `fetch` with every non-fetch land of the deck in the library and
/// returns the names the search offers.
fn search_options(state: &mut GameState, fetch: &str) -> Vec<String> {
    let names: Vec<&str> = MANA_LANDS.iter().map(|(name, _)| *name).collect();
    in_library(state, ALICE, &names);
    let fetch = permanent(state, ALICE, fetch);
    activate_ability(state, ALICE, fetch, FETCH_ABILITY, vec![], &[]).unwrap();
    assert_eq!(life(state, ALICE), STARTING_LIFE - FETCH_LIFE);
    resolve(state);
    let Some(DecisionKind::ChooseMode { options, .. }) = state
        .pending_decision
        .as_ref()
        .map(|decision| &decision.kind)
    else {
        panic!("the search asks for a card");
    };
    options.clone()
}

/// Cracks `fetch` and takes `found`.
fn fetch_land(state: &mut GameState, fetch: &str, found: &str) {
    let options = search_options(state, fetch);
    let index = options
        .iter()
        .position(|option| option == found)
        .unwrap_or_else(|| panic!("{fetch} offers no {found} among {options:?}"));
    answer(
        state,
        ALICE,
        DecisionAnswer::Modes(vec![u32::try_from(index).unwrap()]),
    );
}

fn fetched(state: &GameState, name: &str) -> ObjectId {
    *state
        .battlefield
        .iter()
        .find(|id| state.objects[id].definition.name == name)
        .unwrap_or_else(|| panic!("{name} is on the battlefield"))
}

#[test]
fn each_goryos_land_taps_for_its_colors() {
    for (name, colors) in MANA_LANDS {
        assert_eq!(mana_types(name), colors.to_vec(), "{name}");
    }
}

#[test]
fn each_goryos_fetch_land_offers_the_lands_with_its_basic_types() {
    for (fetch, expected) in FETCHABLE {
        let mut state = game();
        let options: BTreeSet<String> = search_options(&mut state, fetch).into_iter().collect();
        let offered: BTreeSet<String> = expected.iter().map(|name| (*name).into()).collect();
        assert!(offered.is_subset(&options), "{fetch}: {options:?}");
        let refused: BTreeSet<String> = library_names(&state)
            .difference(&offered)
            .cloned()
            .collect();
        assert!(options.is_disjoint(&refused), "{fetch}: {options:?}");
    }
}

#[test]
fn a_fetched_surveil_land_enters_tapped_and_surveils_one() {
    let mut state = game();
    fetch_land(&mut state, POLLUTED_DELTA, "Undercity Sewers");
    while state.pending_decision.is_none() && !state.stack.is_empty() {
        resolve(&mut state);
    }

    assert!(is_tapped(&state, fetched(&state, "Undercity Sewers")));
    assert_eq!(
        state
            .pending_decision
            .as_ref()
            .map(|decision| &decision.kind),
        Some(&DecisionKind::YesNo)
    );
}

#[test]
fn a_fetched_shock_land_enters_untapped_for_two_life() {
    let mut state = game();
    fetch_land(&mut state, MARSH_FLATS, "Godless Shrine");
    answer(&mut state, ALICE, DecisionAnswer::YesNo(true));

    assert!(!is_tapped(&state, fetched(&state, "Godless Shrine")));
    assert_eq!(life(&state, ALICE), STARTING_LIFE - FETCH_LIFE - SHOCK_LIFE);
}

#[test]
fn a_played_goryos_surveil_land_enters_tapped_and_surveils_one() {
    for name in SURVEIL_LANDS {
        let mut state = game();
        let land = in_hand(&mut state, ALICE, name);
        in_library(&mut state, ALICE, &["Swamp"]);

        play_land(&mut state, ALICE, land).unwrap();
        while state.pending_decision.is_none() && !state.stack.is_empty() {
            resolve(&mut state);
        }

        assert!(is_tapped(&state, land), "{name}");
        assert_eq!(
            state
                .pending_decision
                .as_ref()
                .map(|decision| &decision.kind),
            Some(&DecisionKind::YesNo),
            "{name} surveils"
        );
    }
}
