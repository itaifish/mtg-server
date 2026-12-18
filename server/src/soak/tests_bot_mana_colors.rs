use super::mana::{mana_sources, survivable_sources, tapping_order, ManaSource};
use crate::engine::actions::tests_support::{main_phase_game, on_battlefield, registered, ALICE};
use crate::engine::legal_actions::for_player;
use crate::game::mana::{Color, ManaCost, ManaSymbol, ManaType};
use crate::game::state::GameState;
use crate::store::action::GameAction;

const GRIXIS_RED_SOURCES: [&str; 4] = [
    "Blood Crypt",
    "Steam Vents",
    "Raucous Theater",
    "Thundering Falls",
];
const TWO_TYPE_LAND: &str = "Steam Vents";
const BLACK_RED_LAND: &str = "Blood Crypt";
const PAIN_LAND: &str = "Shivan Reef";
const LETHAL_LIFE: i32 = 1;
const SAFE_LIFE: i32 = 2;

fn cost(symbols: &[ManaSymbol]) -> ManaCost {
    ManaCost {
        symbols: symbols.to_vec(),
    }
}

fn red() -> ManaSymbol {
    ManaSymbol::Colored(Color::Red)
}

fn sources(state: &GameState) -> Vec<ManaSource> {
    survivable_sources(state, ALICE, mana_sources(&for_player(state, ALICE)))
}

fn tap(state: &mut GameState, source: &ManaSource) {
    let tap = GameAction::ActivateManaAbility {
        object_id: source.object_id,
        ability_index: source.ability_index,
        chosen_permanent: None,
        paying_for: None,
    };
    tap.apply(state, ALICE)
        .expect("the listed ability is legal");
}

fn mana_in_pool(state: &GameState, mana_type: ManaType) -> u32 {
    state
        .get_player(ALICE)
        .unwrap()
        .mana_pool
        .available(mana_type)
}

// CR 305.6: a land with two basic land types has the mana ability of each.
#[test]
fn the_bot_taps_a_land_of_two_types_for_the_color_of_the_cost() {
    for land in GRIXIS_RED_SOURCES {
        let mut state = main_phase_game();
        on_battlefield(&mut state, ALICE, registered(land));

        let order = tapping_order(&sources(&state), &cost(&[red()]));
        tap(&mut state, &order[0]);

        assert_eq!(mana_in_pool(&state, ManaType::Red), 1, "{land}");
    }
}

#[test]
fn each_colored_symbol_gets_a_source_when_one_land_makes_both_colors() {
    let blue = ManaSymbol::Colored(Color::Blue);
    for vents_first in [true, false] {
        let mut state = main_phase_game();
        if vents_first {
            on_battlefield(&mut state, ALICE, registered(TWO_TYPE_LAND));
        }
        let island = on_battlefield(&mut state, ALICE, registered("Island"));
        if !vents_first {
            on_battlefield(&mut state, ALICE, registered(TWO_TYPE_LAND));
        }

        let order = tapping_order(&sources(&state), &cost(&[blue, red()]));
        assert_eq!(order[0].object_id, island, "vents first: {vents_first}");
        for source in &order {
            tap(&mut state, source);
        }

        assert_eq!(mana_in_pool(&state, ManaType::Blue), 1);
        assert_eq!(mana_in_pool(&state, ManaType::Red), 1);
    }
}

#[test]
fn the_bot_taps_the_land_of_fewer_types_first() {
    let black = ManaSymbol::Colored(Color::Black);
    for symbol in [black, ManaSymbol::Generic(1)] {
        let mut state = main_phase_game();
        let crypt = on_battlefield(&mut state, ALICE, registered(BLACK_RED_LAND));
        let swamp = on_battlefield(&mut state, ALICE, registered("Swamp"));

        let order: Vec<_> = tapping_order(&sources(&state), &cost(&[symbol]))
            .iter()
            .map(|source| source.object_id)
            .collect();

        assert_eq!(order, vec![swamp, crypt], "{symbol:?}");
    }
}

// CR 704.5a: at 1 life the damage of Shivan Reef's colored mana loses the
// game, so the bot taps it for colorless mana.
#[test]
fn the_bot_taps_a_pain_land_for_a_color_only_when_it_survives() {
    for (life, red_mana, colorless_mana) in [(SAFE_LIFE, 1, 0), (LETHAL_LIFE, 0, 1)] {
        let mut state = main_phase_game();
        on_battlefield(&mut state, ALICE, registered(PAIN_LAND));
        state.get_player_mut(ALICE).unwrap().life_total = life;

        let order = tapping_order(&sources(&state), &cost(&[red()]));
        tap(&mut state, &order[0]);

        assert_eq!(mana_in_pool(&state, ManaType::Red), red_mana, "life {life}");
        assert_eq!(
            mana_in_pool(&state, ManaType::Colorless),
            colorless_mana,
            "life {life}"
        );
        assert!(state.living_turn_order.iter().any(|living| living == ALICE));
    }
}
