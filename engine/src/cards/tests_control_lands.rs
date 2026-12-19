use super::tests_affinity_support::{is_on_battlefield, paid, resolve_all};
use super::tests_control_support::{choose_objects, is_tapped, legal_objects, library};
use super::tests_rakdos_support::settle;
use super::tests_support::{
    add_mana, answer, definition, game, graveyard, hand, in_hand, in_library, life, object,
    permanent, power_toughness, resolve, ALICE, BOB,
};
use crate::engine::actions::combat::declare_attackers;
use crate::engine::actions::{activate_ability, play_land};
use crate::game::ability::{all_activated, AbilityEffect};
use crate::game::card::CardType;
use crate::game::keyword::Keyword;
use crate::game::mana::{Color, ManaType};
use crate::game::phases_and_steps::{CombatStep, EndingStep, Phase};
use crate::game::state::{AttackTarget, AttackerInfo, DecisionAnswer};
use crate::game::zone::ZoneType;

const STARTING_LIFE: i32 = 20;
const SHOCK_LIFE: i32 = 2;
const HENGE_LOOK: usize = 1;
const SANITARIUM_LOOT: usize = 1;
const OTAWARA_CHANNEL: usize = 0;
const COLONNADE_ANIMATE: usize = 2;
const DUAL_LANDS: [(&str, [ManaType; 2]); 4] = [
    ("Hallowed Fountain", [ManaType::White, ManaType::Blue]),
    ("Godless Shrine", [ManaType::White, ManaType::Black]),
    ("Meticulous Archive", [ManaType::White, ManaType::Blue]),
    ("Thundering Falls", [ManaType::Blue, ManaType::Red]),
];
const SHOCK_LANDS: [&str; 2] = ["Hallowed Fountain", "Godless Shrine"];
const SURVEIL_LANDS: [&str; 2] = ["Meticulous Archive", "Thundering Falls"];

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
fn each_control_dual_land_taps_for_its_two_colors() {
    for (name, colors) in DUAL_LANDS {
        assert_eq!(mana_types(name), colors.to_vec(), "{name}");
    }
}

#[test]
fn a_control_shock_land_enters_untapped_for_two_life_or_tapped() {
    for name in SHOCK_LANDS {
        for pays in [true, false] {
            let mut state = game();
            let land = in_hand(&mut state, ALICE, name);

            play_land(&mut state, ALICE, land).unwrap();
            answer(&mut state, ALICE, DecisionAnswer::YesNo(pays));

            assert_eq!(is_tapped(&state, land), !pays, "{name}");
            let paid_life = if pays { SHOCK_LIFE } else { 0 };
            assert_eq!(life(&state, ALICE), STARTING_LIFE - paid_life, "{name}");
        }
    }
}

#[test]
fn a_control_surveil_land_enters_tapped_and_surveils_one() {
    for name in SURVEIL_LANDS {
        let mut state = game();
        let land = in_hand(&mut state, ALICE, name);
        let top = in_library(&mut state, ALICE, &["Plains"])[0];

        play_land(&mut state, ALICE, land).unwrap();
        settle(&mut state);

        assert!(is_tapped(&state, land), "{name}");
        assert!(
            graveyard(&state, ALICE).contains(&top) || library(&state, ALICE).contains(&top),
            "{name}"
        );
        assert!(state.pending_decision.is_none() && state.stack.is_empty());
    }
}

#[test]
fn monumental_henge_enters_tapped_without_a_plains() {
    let mut state = game();
    let henge = in_hand(&mut state, ALICE, "Monumental Henge");
    permanent(&mut state, ALICE, "Island");

    play_land(&mut state, ALICE, henge).unwrap();

    assert!(is_tapped(&state, henge));
}

#[test]
fn monumental_henge_enters_untapped_beside_a_plains_type_land() {
    let mut state = game();
    let henge = in_hand(&mut state, ALICE, "Monumental Henge");
    permanent(&mut state, ALICE, "Hallowed Fountain");

    play_land(&mut state, ALICE, henge).unwrap();

    assert!(!is_tapped(&state, henge));
    assert_eq!(mana_types("Monumental Henge"), vec![ManaType::White]);
}

// CR 700.6: a legendary planeswalker, an artifact and a legendary land are
// historic. A sorcery is not.
#[test]
fn monumental_henge_takes_a_historic_card_and_bottoms_the_rest() {
    let mut state = game();
    let henge = permanent(&mut state, ALICE, "Monumental Henge");
    let below = in_library(&mut state, ALICE, &["Island"])[0];
    let looked = in_library(
        &mut state,
        ALICE,
        &[
            "Preordain",
            "Otawara, Soaring City",
            "Isochron Scepter",
            "Plains",
            "Teferi, Time Raveler",
        ],
    );
    let (scepter, teferi, otawara) = (looked[2], looked[4], looked[1]);
    add_mana(&mut state, ALICE, ManaType::White, 4);
    let payment = [
        paid(ManaType::White, 2),
        paid(ManaType::White, 1),
        paid(ManaType::White, 1),
    ];

    activate_ability(&mut state, ALICE, henge, HENGE_LOOK, vec![], &payment).unwrap();
    resolve(&mut state);
    let mut legal = legal_objects(&state);
    legal.sort_unstable();
    let mut historic = vec![scepter, teferi, otawara];
    historic.sort_unstable();
    assert_eq!(legal, historic);
    choose_objects(&mut state, ALICE, &[teferi]);

    assert_eq!(hand(&state, ALICE), vec![teferi]);
    assert!(is_tapped(&state, henge));
    let library = library(&state, ALICE);
    assert_eq!(library.last(), Some(&below), "the sixth card is now on top");
    for card in looked.iter().filter(|card| **card != teferi) {
        assert!(library[..4].contains(card), "the rest are on the bottom");
    }
}

#[test]
fn geier_reach_sanitarium_makes_each_player_draw_then_discard() {
    let mut state = game();
    let sanitarium = permanent(&mut state, ALICE, "Geier Reach Sanitarium");
    let alice_draw = in_library(&mut state, ALICE, &["Plains"])[0];
    let bob_draw = in_library(&mut state, BOB, &["Mountain"])[0];
    let bob_card = in_hand(&mut state, BOB, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Colorless, 2);

    activate_ability(
        &mut state,
        ALICE,
        sanitarium,
        SANITARIUM_LOOT,
        vec![],
        &[paid(ManaType::Colorless, 2)],
    )
    .unwrap();
    resolve(&mut state);
    // A player with one card in hand has no choice to make.
    while let Some(decision) = &state.pending_decision {
        let player_id = decision.player_id.clone();
        let discarded = if player_id == ALICE {
            alice_draw
        } else {
            bob_card
        };
        choose_objects(&mut state, &player_id, &[discarded]);
    }

    assert_eq!(graveyard(&state, ALICE), vec![alice_draw]);
    assert_eq!(graveyard(&state, BOB), vec![bob_card]);
    assert_eq!(hand(&state, BOB), vec![bob_draw]);
    assert_eq!(
        mana_types("Geier Reach Sanitarium"),
        vec![ManaType::Colorless]
    );
}

#[test]
fn otawara_channel_discards_itself_and_bounces_a_planeswalker() {
    let mut state = game();
    let otawara = in_hand(&mut state, ALICE, "Otawara, Soaring City");
    let karn = permanent(&mut state, BOB, "Karn, the Great Creator");
    add_mana(&mut state, ALICE, ManaType::Blue, 4);
    let payment = [paid(ManaType::Blue, 3), paid(ManaType::Blue, 1)];

    activate_ability(
        &mut state,
        ALICE,
        otawara,
        OTAWARA_CHANNEL,
        vec![object(karn)],
        &payment,
    )
    .unwrap();
    assert_eq!(graveyard(&state, ALICE), vec![otawara]);
    resolve(&mut state);

    assert_eq!(hand(&state, BOB), vec![karn]);
}

#[test]
fn otawara_channel_costs_one_less_for_each_legendary_creature_you_control() {
    let mut state = game();
    let otawara = in_hand(&mut state, ALICE, "Otawara, Soaring City");
    permanent(&mut state, ALICE, "Ragavan, Nimble Pilferer");
    permanent(&mut state, BOB, "Emry, Lurker of the Loch");
    let guide = permanent(&mut state, BOB, "Guide of Souls");
    add_mana(&mut state, ALICE, ManaType::Blue, 3);
    let payment = [paid(ManaType::Blue, 2), paid(ManaType::Blue, 1)];

    activate_ability(
        &mut state,
        ALICE,
        otawara,
        OTAWARA_CHANNEL,
        vec![object(guide)],
        &payment,
    )
    .unwrap();
    resolve(&mut state);

    assert_eq!(hand(&state, BOB), vec![guide]);
}

#[test]
fn otawara_on_the_battlefield_taps_for_blue_and_cannot_channel() {
    let mut state = game();
    let otawara = permanent(&mut state, ALICE, "Otawara, Soaring City");
    let guide = permanent(&mut state, BOB, "Guide of Souls");
    add_mana(&mut state, ALICE, ManaType::Blue, 4);

    let channel = activate_ability(&mut state, ALICE, otawara, 1, vec![object(guide)], &[]);

    assert!(channel.is_err());
    assert_eq!(mana_types("Otawara, Soaring City"), vec![ManaType::Blue]);
}

#[test]
fn celestial_colonnade_enters_tapped_and_taps_for_white_or_blue() {
    let mut state = game();
    let colonnade = in_hand(&mut state, ALICE, "Celestial Colonnade");

    play_land(&mut state, ALICE, colonnade).unwrap();

    assert!(is_tapped(&state, colonnade));
    assert_eq!(
        mana_types("Celestial Colonnade"),
        vec![ManaType::White, ManaType::Blue]
    );
}

#[test]
fn celestial_colonnade_becomes_a_flying_vigilant_creature_until_end_of_turn() {
    let mut state = game();
    let colonnade = permanent(&mut state, ALICE, "Celestial Colonnade");
    add_mana(&mut state, ALICE, ManaType::White, 4);
    add_mana(&mut state, ALICE, ManaType::Blue, 1);
    let payment = [
        paid(ManaType::White, 3),
        paid(ManaType::White, 1),
        paid(ManaType::Blue, 1),
    ];

    activate_ability(
        &mut state,
        ALICE,
        colonnade,
        COLONNADE_ANIMATE,
        vec![],
        &payment,
    )
    .unwrap();
    resolve_all(&mut state);

    let card = state.effective_card(colonnade).unwrap();
    assert_eq!(power_toughness(&state, colonnade), (4, 4));
    assert!(card.card_types.contains(&CardType::Creature));
    assert!(card.card_types.contains(&CardType::Land));
    assert!(card.subtypes.contains(&"Elemental".to_string()));
    assert_eq!(card.colors, vec![Color::White, Color::Blue]);
    assert!(card.has_keyword(&Keyword::Flying));
    assert!(card.has_keyword(&Keyword::Vigilance));

    state.phase = Phase::Combat(CombatStep::DeclareAttackers);
    let attack = vec![AttackerInfo {
        object_id: colonnade,
        target: AttackTarget::Player(BOB.into()),
    }];
    declare_attackers(&mut state, ALICE, attack).unwrap();
    assert!(!is_tapped(&state, colonnade), "vigilance");

    state.combat = None;
    state.phase = Phase::Ending(EndingStep::End);
    resolve(&mut state);
    assert_eq!(state.active_player().id, BOB);
    assert!(is_on_battlefield(&state, colonnade));
    let card = state.effective_card(colonnade).unwrap();
    assert!(!card.card_types.contains(&CardType::Creature));
}
