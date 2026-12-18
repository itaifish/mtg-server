use super::tests_eldrazi_support::{
    eldrazi_land, play, CAVERN, COURTYARD, ELDRAZI, ELVES, HERALD, SEER, TERRITORY,
};
use super::tests_ponza_support::{is_on_battlefield, is_tapped};
use super::tests_support::{add_mana, cast, game, in_hand, ALICE};
use super::tests_toolbox_support::pool;
use crate::engine::actions::activate_mana_ability;
use crate::game::ability::chosen_creature_type_counter;
use crate::game::mana::{ChosenTypeRider, ManaRestriction, ManaType};
use crate::game::state::{DecisionKind, GameState};

const COLORLESS_ABILITY: usize = 0;
const RED_ABILITY: usize = 4;
const GREEN_ABILITY: usize = 5;

fn restricted_mana(state: &GameState) -> Vec<ManaRestriction> {
    let pool = &state.get_player(ALICE).unwrap().mana_pool;
    [&pool.red, &pool.green]
        .into_iter()
        .flat_map(|slot| &slot.restricted)
        .filter(|restricted| restricted.amount > 0)
        .map(|restricted| restricted.restriction.clone())
        .collect()
}

fn eldrazi_mana(rider: ChosenTypeRider) -> ManaRestriction {
    ManaRestriction::CreatureOfChosenType {
        creature_type: Some(ELDRAZI.into()),
        rider,
    }
}

// CR 614.1c, 205.3m
#[test]
fn the_land_offers_the_creature_types_of_the_creatures_its_controller_owns_most_common_first() {
    let mut state = game();
    in_hand(&mut state, ALICE, SEER);
    in_hand(&mut state, ALICE, SEER);
    in_hand(&mut state, ALICE, ELVES);

    let cavern = play(&mut state, CAVERN);

    let decision = state
        .pending_decision
        .as_ref()
        .expect("a creature type choice");
    assert_eq!(decision.player_id, ALICE);
    assert_eq!(
        decision.kind,
        DecisionKind::ChooseMode {
            min: 1,
            max: 1,
            options: [ELDRAZI, "Druid", "Elf"].map(String::from).to_vec(),
        }
    );
    assert!(!is_on_battlefield(&state, cavern));
}

#[test]
fn the_chosen_creature_type_is_recorded_on_the_land_and_it_enters_untapped() {
    let mut state = game();

    let territory = eldrazi_land(&mut state, TERRITORY);

    assert!(is_on_battlefield(&state, territory));
    assert!(!is_tapped(&state, territory));
    assert_eq!(
        state.objects[&territory].counter_count(&chosen_creature_type_counter(ELDRAZI)),
        1
    );
}

#[test]
fn a_player_who_owns_no_creature_card_is_not_asked_for_a_type() {
    let mut state = game();

    let cavern = play(&mut state, CAVERN);

    assert!(state.pending_decision.is_none());
    assert!(is_on_battlefield(&state, cavern));
}

#[test]
fn each_land_taps_for_colorless_without_a_restriction() {
    for land in [CAVERN, TERRITORY, COURTYARD] {
        let mut state = game();
        let land = eldrazi_land(&mut state, land);

        activate_mana_ability(&mut state, ALICE, land, COLORLESS_ABILITY).unwrap();

        assert_eq!(pool(&state, ALICE, ManaType::Colorless), 1);
    }
}

// CR 106.6
#[test]
fn the_colored_mana_names_the_type_chosen_and_the_rider_of_the_land() {
    let cases = [
        (TERRITORY, ChosenTypeRider::None),
        (CAVERN, ChosenTypeRider::CantBeCountered),
        (COURTYARD, ChosenTypeRider::OrCreatureAbility),
    ];
    for (land, rider) in cases {
        let mut state = game();
        let land = eldrazi_land(&mut state, land);

        activate_mana_ability(&mut state, ALICE, land, GREEN_ABILITY).unwrap();

        assert_eq!(pool(&state, ALICE, ManaType::Green), 0, "restricted");
        assert_eq!(restricted_mana(&state), [eldrazi_mana(rider)]);
    }
}

#[test]
fn the_restricted_mana_pays_for_a_creature_spell_of_the_chosen_type() {
    let mut state = game();
    let territory = eldrazi_land(&mut state, TERRITORY);
    let herald = in_hand(&mut state, ALICE, HERALD);
    add_mana(&mut state, ALICE, ManaType::Colorless, 1);

    activate_mana_ability(&mut state, ALICE, territory, RED_ABILITY).unwrap();
    cast(&mut state, ALICE, herald, vec![]).unwrap();

    assert!(state.stack.contains(&herald));
    assert!(restricted_mana(&state).is_empty());
}

#[test]
fn the_restricted_mana_does_not_pay_for_a_creature_of_another_type() {
    let mut state = game();
    let territory = eldrazi_land(&mut state, TERRITORY);
    let elves = in_hand(&mut state, ALICE, ELVES);

    activate_mana_ability(&mut state, ALICE, territory, GREEN_ABILITY).unwrap();

    assert!(cast(&mut state, ALICE, elves, vec![]).is_err());
}

// CR 106.6
#[test]
fn a_spell_paid_with_mana_from_cavern_of_souls_cannot_be_countered() {
    for (land, uncounterable) in [(CAVERN, true), (TERRITORY, false)] {
        let mut state = game();
        let land = eldrazi_land(&mut state, land);
        let herald = in_hand(&mut state, ALICE, HERALD);
        add_mana(&mut state, ALICE, ManaType::Colorless, 1);

        activate_mana_ability(&mut state, ALICE, land, RED_ABILITY).unwrap();
        cast(&mut state, ALICE, herald, vec![]).unwrap();

        let record = state.cast_record(herald).expect("a cast record");
        assert_eq!(record.cant_be_countered, uncounterable);
    }
}
