use std::collections::BTreeSet;

use super::tests_control_support::is_tapped;
use super::tests_goryos_support::{ISLAND, PLAINS, SWAMP};
use super::tests_support::{
    answer, definition, game, graveyard, in_hand, in_library, life, permanent, resolve, ALICE,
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
const BREEDING_POOL: &str = "Breeding Pool";
const GODLESS_SHRINE: &str = "Godless Shrine";
const HALLOWED_FOUNTAIN: &str = "Hallowed Fountain";
const METICULOUS_ARCHIVE: &str = "Meticulous Archive";
const SHADOWY_BACKSTREET: &str = "Shadowy Backstreet";
const UNDERCITY_SEWERS: &str = "Undercity Sewers";
const WATERY_GRAVE: &str = "Watery Grave";

/// The deck's lands other than its fetch lands, with the mana each one makes.
const MANA_LANDS: [(&str, &[ManaType]); 10] = [
    (BREEDING_POOL, &[ManaType::Green, ManaType::Blue]),
    (GODLESS_SHRINE, &[ManaType::White, ManaType::Black]),
    (HALLOWED_FOUNTAIN, &[ManaType::White, ManaType::Blue]),
    (ISLAND, &[ManaType::Blue]),
    (METICULOUS_ARCHIVE, &[ManaType::White, ManaType::Blue]),
    (PLAINS, &[ManaType::White]),
    (SHADOWY_BACKSTREET, &[ManaType::White, ManaType::Black]),
    (SWAMP, &[ManaType::Black]),
    (UNDERCITY_SEWERS, &[ManaType::Blue, ManaType::Black]),
    (WATERY_GRAVE, &[ManaType::Blue, ManaType::Black]),
];
const SURVEIL_LANDS: [&str; 3] = [METICULOUS_ARCHIVE, SHADOWY_BACKSTREET, UNDERCITY_SEWERS];
const FLOODED_STRAND: &str = "Flooded Strand";
const MARSH_FLATS: &str = "Marsh Flats";
const POLLUTED_DELTA: &str = "Polluted Delta";
/// CR 701.23a, 305.6: each fetch land finds the lands of the deck that
/// have one of its two basic land types.
const FETCHABLE: [(&str, &[&str]); 3] = [
    (
        FLOODED_STRAND,
        &[
            BREEDING_POOL,
            GODLESS_SHRINE,
            HALLOWED_FOUNTAIN,
            ISLAND,
            METICULOUS_ARCHIVE,
            PLAINS,
            SHADOWY_BACKSTREET,
            UNDERCITY_SEWERS,
            WATERY_GRAVE,
        ],
    ),
    (
        MARSH_FLATS,
        &[
            GODLESS_SHRINE,
            HALLOWED_FOUNTAIN,
            METICULOUS_ARCHIVE,
            PLAINS,
            SHADOWY_BACKSTREET,
            SWAMP,
            UNDERCITY_SEWERS,
            WATERY_GRAVE,
        ],
    ),
    (
        POLLUTED_DELTA,
        &[
            BREEDING_POOL,
            GODLESS_SHRINE,
            HALLOWED_FOUNTAIN,
            ISLAND,
            METICULOUS_ARCHIVE,
            SHADOWY_BACKSTREET,
            SWAMP,
            UNDERCITY_SEWERS,
            WATERY_GRAVE,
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
    fetch_land(&mut state, POLLUTED_DELTA, UNDERCITY_SEWERS);
    let top = surveil_prompt_for_top_card(&mut state);
    let below = library(&state).len() - 1;

    answer(&mut state, ALICE, DecisionAnswer::YesNo(true));

    assert!(is_tapped(&state, fetched(&state, UNDERCITY_SEWERS)));
    assert!(graveyard(&state, ALICE).contains(&top));
    assert_eq!(library(&state).len(), below);
    assert!(
        state.pending_decision.is_none(),
        "surveil 1 looks at one card"
    );
}

#[test]
fn a_fetched_shock_land_enters_untapped_for_two_life() {
    let mut state = game();
    fetch_land(&mut state, MARSH_FLATS, GODLESS_SHRINE);
    answer(&mut state, ALICE, DecisionAnswer::YesNo(true));

    assert!(!is_tapped(&state, fetched(&state, GODLESS_SHRINE)));
    assert_eq!(life(&state, ALICE), STARTING_LIFE - FETCH_LIFE - SHOCK_LIFE);
}

#[test]
fn a_fetched_shock_land_enters_tapped_when_the_life_is_not_paid() {
    let mut state = game();
    fetch_land(&mut state, MARSH_FLATS, GODLESS_SHRINE);
    answer(&mut state, ALICE, DecisionAnswer::YesNo(false));

    assert!(is_tapped(&state, fetched(&state, GODLESS_SHRINE)));
    assert_eq!(life(&state, ALICE), STARTING_LIFE - FETCH_LIFE);
}

/// CR 701.25a: surveil 1 looks at the top card, then puts it into the
/// graveyard or leaves it on top.
#[test]
fn a_played_goryos_surveil_land_enters_tapped_and_surveils_one() {
    for name in SURVEIL_LANDS {
        for to_graveyard in [true, false] {
            let mut state = game();
            let land = in_hand(&mut state, ALICE, name);
            let [bottom, top] = in_library(&mut state, ALICE, &[PLAINS, SWAMP])[..] else {
                unreachable!("two cards were put in the library");
            };

            play_land(&mut state, ALICE, land).unwrap();
            assert_eq!(surveil_prompt_for_top_card(&mut state), top, "{name}");
            answer(&mut state, ALICE, DecisionAnswer::YesNo(to_graveyard));

            assert!(is_tapped(&state, land), "{name}");
            assert!(state.pending_decision.is_none(), "{name} surveils 1");
            let expected = if to_graveyard {
                vec![bottom]
            } else {
                vec![bottom, top]
            };
            assert_eq!(library(&state), expected, "{name}");
            assert_eq!(
                graveyard(&state, ALICE).contains(&top),
                to_graveyard,
                "{name}"
            );
        }
    }
}

fn library(state: &GameState) -> Vec<ObjectId> {
    state.player_zones[ALICE].library.clone()
}

/// Resolves until the surveil question is asked, checks that it names the
/// top card of the library, and returns that card.
fn surveil_prompt_for_top_card(state: &mut GameState) -> ObjectId {
    while state.pending_decision.is_none() && !state.stack.is_empty() {
        resolve(state);
    }
    let top = *library(state).last().expect("the library has a card");
    let name = state.objects[&top].definition.name.clone();
    let decision = state.pending_decision.as_ref().expect("the land surveils");
    assert_eq!(decision.kind, DecisionKind::YesNo);
    assert!(decision.prompt.contains(&name), "{}", decision.prompt);
    top
}
