use super::tests_affinity_support::choose;
use super::tests_decklists::{entries, GRIXIS_MAIN, GRIXIS_SIDEBOARD};
use super::tests_grixis_support::settle;
use super::tests_support::{definition, game, in_library, permanent, ALICE};
use super::tests_toolbox_support::pool;
use crate::deck::format::Format;
use crate::deck::loader::DeckEntry;
use crate::deck::validation::validate_deck;
use crate::engine::actions::{activate_ability, activate_mana_ability};
use crate::game::card::{CardType, Supertype};
use crate::game::mana::ManaType;

const SNOW_ISLAND: &str = "Snow-Covered Island";
const SNOW_SWAMP: &str = "Snow-Covered Swamp";
const DELTA: &str = "Polluted Delta";
const TAP_FOR_MANA: usize = 0;
const FETCH: usize = 0;
const MANY_COPIES: u32 = 12;

// CR 205.4g, 305.6
#[test]
fn the_snow_basics_are_basic_snow_lands_of_their_land_type() {
    for (name, land_type) in [(SNOW_ISLAND, "Island"), (SNOW_SWAMP, "Swamp")] {
        let card = definition(name);
        assert_eq!(card.card_types, vec![CardType::Land], "{name}");
        assert_eq!(
            card.supertypes,
            vec![Supertype::Basic, Supertype::Snow],
            "{name}"
        );
        assert_eq!(card.subtypes, vec![land_type.to_string()], "{name}");
        assert!(card.mana_cost.is_none(), "{name}");
    }
}

#[test]
fn the_snow_basics_tap_for_the_mana_of_their_land_type() {
    for (name, mana) in [(SNOW_ISLAND, ManaType::Blue), (SNOW_SWAMP, ManaType::Black)] {
        let mut state = game();
        let land = permanent(&mut state, ALICE, name);

        activate_mana_ability(&mut state, ALICE, land, TAP_FOR_MANA).unwrap();

        assert_eq!(pool(&state, ALICE, mana), 1, "{name}");
        assert!(state.objects[&land].tapped, "{name}");
    }
}

// CR 305.6: a fetch land finds a card by its land type, snow or not.
#[test]
fn polluted_delta_finds_each_snow_basic() {
    for name in [SNOW_ISLAND, SNOW_SWAMP] {
        let mut state = game();
        let delta = permanent(&mut state, ALICE, DELTA);
        in_library(&mut state, ALICE, &["Mountain"]);
        let snow = in_library(&mut state, ALICE, &[name])[0];

        activate_ability(&mut state, ALICE, delta, FETCH, vec![], &[]).unwrap();
        settle(&mut state);
        choose(&mut state, ALICE, name);
        settle(&mut state);

        assert!(state.battlefield.contains(&snow), "{name}");
    }
}

// CR 100.2a: a deck may hold any number of a basic land card.
#[test]
fn a_modern_deck_may_hold_more_than_four_of_a_snow_basic() {
    let mut main = entries(&GRIXIS_MAIN);
    main.push(DeckEntry {
        card_name: SNOW_SWAMP.into(),
        count: MANY_COPIES,
    });

    assert_eq!(
        validate_deck(Format::Modern, &main, &entries(&GRIXIS_SIDEBOARD)),
        Ok(())
    );
}
