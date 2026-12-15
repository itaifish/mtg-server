use super::tests_affinity_support::resolve_all;
use super::tests_support::{answer, definition, game, in_hand, in_library, life, ALICE};
use crate::engine::actions::play_land;
use crate::game::ability::{all_activated, AbilityEffect};
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, DecisionKind};
use crate::game::zone::ZoneType;

const STARTING_LIFE: i32 = 20;
const SHOCK_LANDS: [(&str, [ManaType; 2]); 2] = [
    ("Blood Crypt", [ManaType::Black, ManaType::Red]),
    ("Watery Grave", [ManaType::Blue, ManaType::Black]),
];
const SURVEIL_LANDS: [(&str, [ManaType; 2]); 2] = [
    ("Raucous Theater", [ManaType::Black, ManaType::Red]),
    ("Undercity Sewers", [ManaType::Blue, ManaType::Black]),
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

// CR 305.6: the basic land types give the mana abilities.
#[test]
fn each_rakdos_dual_land_taps_for_its_two_colors() {
    for (name, colors) in SHOCK_LANDS.iter().chain(&SURVEIL_LANDS) {
        let produced = mana_types(name);
        for color in colors {
            assert!(produced.contains(color), "{name} adds {color:?}");
        }
        assert_eq!(produced.len(), colors.len(), "{name}");
    }
}

#[test]
fn a_shock_land_enters_untapped_for_two_life() {
    for (name, _) in SHOCK_LANDS {
        let mut state = game();
        let land = in_hand(&mut state, ALICE, name);

        play_land(&mut state, ALICE, land).unwrap();
        answer(&mut state, ALICE, DecisionAnswer::YesNo(true));

        assert!(!state.objects[&land].tapped, "{name}");
        assert_eq!(life(&state, ALICE), STARTING_LIFE - 2, "{name}");
    }
}

#[test]
fn a_shock_land_enters_tapped_when_the_life_is_not_paid() {
    for (name, _) in SHOCK_LANDS {
        let mut state = game();
        let land = in_hand(&mut state, ALICE, name);

        play_land(&mut state, ALICE, land).unwrap();
        answer(&mut state, ALICE, DecisionAnswer::YesNo(false));

        assert!(state.objects[&land].tapped, "{name}");
        assert_eq!(life(&state, ALICE), STARTING_LIFE, "{name}");
    }
}

#[test]
fn a_surveil_land_enters_tapped_and_surveils_one() {
    for (name, _) in SURVEIL_LANDS {
        let mut state = game();
        let land = in_hand(&mut state, ALICE, name);
        in_library(&mut state, ALICE, &["Swamp"]);

        play_land(&mut state, ALICE, land).unwrap();

        assert!(state.objects[&land].tapped, "{name}");
        resolve_all(&mut state);
        assert!(
            matches!(
                state
                    .pending_decision
                    .as_ref()
                    .map(|decision| &decision.kind),
                Some(DecisionKind::YesNo)
            ),
            "{name} surveils"
        );
    }
}
