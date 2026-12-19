use super::mana::{mana_sources, survivable_sources, tapping_order};
use crate::engine::actions::tests_support::{main_phase_game, on_battlefield, registered, ALICE};
use crate::engine::legal_actions::for_player;
use crate::game::card::ObjectId;
use crate::game::mana::{Color, ManaCost, ManaSymbol};

const BARBARIAN_RING: &str = "Barbarian Ring";
const MOUNTAIN: &str = "Mountain";
const FIERY_ISLET: &str = "Fiery Islet";
const STEAM_VENTS: &str = "Steam Vents";

fn first_tapped(painful: &str, painless: &str, symbol: ManaSymbol) -> (ObjectId, ObjectId) {
    let mut state = main_phase_game();
    on_battlefield(&mut state, ALICE, registered(painful));
    let painless_land = on_battlefield(&mut state, ALICE, registered(painless));
    let sources = survivable_sources(&state, ALICE, mana_sources(&for_player(&state, ALICE)));
    let cost = ManaCost {
        symbols: vec![symbol],
    };
    (tapping_order(&sources, &cost)[0].object_id, painless_land)
}

#[test]
fn the_bot_taps_a_mountain_before_an_earlier_barbarian_ring() {
    for symbol in [ManaSymbol::Colored(Color::Red), ManaSymbol::Generic(1)] {
        let (tapped, mountain) = first_tapped(BARBARIAN_RING, MOUNTAIN, symbol);

        assert_eq!(tapped, mountain, "{symbol:?}");
    }
}

#[test]
fn the_bot_taps_steam_vents_before_an_earlier_fiery_islet() {
    for symbol in [
        ManaSymbol::Colored(Color::Blue),
        ManaSymbol::Colored(Color::Red),
        ManaSymbol::Generic(1),
    ] {
        let (tapped, vents) = first_tapped(FIERY_ISLET, STEAM_VENTS, symbol);

        assert_eq!(tapped, vents, "{symbol:?}");
    }
}
