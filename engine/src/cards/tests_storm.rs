use super::tests_support::{
    add_mana, answer, cast, game, graveyard, hand, in_graveyard, in_hand, in_library, life, object,
    permanent, player, resolve, ALICE, BOB,
};
use crate::deck::loader::{load_sideboard, DeckEntry};
use crate::engine::actions::{cast_spell_with, play_land};
use crate::game::casting::CastRequest;
use crate::game::mana::{ManaType, SymbolPayment};
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};

const RED_MANA: u32 = 3;
const TWINNED_FROM_GRAVEYARD: u32 = 2;
const GRAPESHOT_WITH_TWO_SPELLS: i32 = 3;
const WARREN_TOKENS_WITH_TWO_SPELLS: usize = 6;
const WISHED_GRAPESHOT_DAMAGE: i32 = 2;
const STORM_LANDS: [&str; 10] = [
    "Arid Mesa",
    "Blood Crypt",
    "Bloodstained Mire",
    "Elegant Parlor",
    "Mountain",
    "Raucous Theater",
    "Sacred Foundry",
    "Scalding Tarn",
    "Valakut Awakening",
    "Wooded Foothills",
];

fn sideboard(state: &mut GameState, player_id: &str, name: &str) {
    load_sideboard(
        state,
        player_id,
        &[DeckEntry {
            card_name: name.into(),
            count: 1,
        }],
    )
    .unwrap();
}

/// Resolves the whole stack, answering each copy's target choice with Bob.
fn resolve_copy_targets(state: &mut GameState) {
    for _ in 0..64 {
        if let Some(decision) = state.pending_decision.as_ref() {
            assert!(
                matches!(decision.kind, DecisionKind::ChooseObjects { .. }),
                "unexpected decision: {:?}",
                decision.kind
            );
            answer(state, ALICE, DecisionAnswer::Objects(vec![player(BOB)]));
            continue;
        }
        if state.stack.is_empty() {
            return;
        }
        resolve(state);
    }
    panic!("the stack did not settle");
}

#[test]
fn every_storm_land_can_be_played_through_the_real_action() {
    for name in STORM_LANDS {
        let mut state = game();
        let land = in_hand(&mut state, ALICE, name);
        play_land(&mut state, ALICE, land).unwrap();
        if state.pending_decision.is_some() {
            answer(&mut state, ALICE, DecisionAnswer::YesNo(false));
        }
        assert!(state.battlefield.contains(&land), "{name}");
    }
}

#[test]
fn pyretic_ritual_adds_three_red_mana() {
    let mut state = game();
    let ritual = in_hand(&mut state, ALICE, "Pyretic Ritual");
    add_mana(&mut state, ALICE, ManaType::Red, 2);

    cast(&mut state, ALICE, ritual, vec![]).unwrap();
    resolve(&mut state);

    assert_eq!(
        state
            .get_player(ALICE)
            .unwrap()
            .mana_pool
            .available(ManaType::Red),
        RED_MANA
    );
    assert!(graveyard(&state, ALICE).contains(&ritual));
}

#[test]
fn desperate_ritual_adds_three_red_mana() {
    let mut state = game();
    let ritual = in_hand(&mut state, ALICE, "Desperate Ritual");
    add_mana(&mut state, ALICE, ManaType::Red, 2);

    cast(&mut state, ALICE, ritual, vec![]).unwrap();
    resolve(&mut state);

    assert_eq!(
        state
            .get_player(ALICE)
            .unwrap()
            .mana_pool
            .available(ManaType::Red),
        RED_MANA
    );
}

#[test]
fn manamorphose_adds_two_colors_and_draws_a_card() {
    let mut state = game();
    let manamorphose = in_hand(&mut state, ALICE, "Manamorphose");
    let island = in_library(&mut state, ALICE, &["Mountain"]);
    add_mana(&mut state, ALICE, ManaType::Red, 2);

    cast(&mut state, ALICE, manamorphose, vec![]).unwrap();
    resolve(&mut state);
    assert!(matches!(
        state.pending_decision.as_ref().unwrap().kind,
        DecisionKind::ChooseMode { .. }
    ));
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![3]));
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![3]));

    assert!(hand(&state, ALICE).contains(&island[0]));
    assert!(
        state
            .get_player(ALICE)
            .unwrap()
            .mana_pool
            .available(ManaType::Red)
            >= 2
    );
}

#[test]
fn reckless_impulse_exiles_two_cards_that_stay_playable() {
    let mut state = game();
    let impulse = in_hand(&mut state, ALICE, "Reckless Impulse");
    let cards = in_library(&mut state, ALICE, &["Mountain", "Pyretic Ritual"]);
    add_mana(&mut state, ALICE, ManaType::Red, 2);

    cast(&mut state, ALICE, impulse, vec![]).unwrap();
    resolve(&mut state);

    for card in cards {
        assert!(state.exile.contains(&card));
        assert!(state.may_play_from_exile(ALICE, card));
    }
}

#[test]
fn wrenns_resolve_exiles_two_cards_that_stay_playable() {
    let mut state = game();
    let resolve_card = in_hand(&mut state, ALICE, "Wrenn's Resolve");
    let cards = in_library(&mut state, ALICE, &["Mountain", "Pyretic Ritual"]);
    add_mana(&mut state, ALICE, ManaType::Red, 2);

    cast(&mut state, ALICE, resolve_card, vec![]).unwrap();
    resolve(&mut state);

    for card in cards {
        assert!(state.exile.contains(&card));
        assert!(state.may_play_from_exile(ALICE, card));
    }
}

#[test]
fn hex_magic_exiles_the_hand_draws_that_many_and_lets_them_be_played() {
    let mut state = game();
    let hex = in_hand(&mut state, ALICE, "Hex Magic");
    in_hand(&mut state, ALICE, "Pyretic Ritual");
    in_hand(&mut state, ALICE, "Desperate Ritual");
    let library = in_library(&mut state, ALICE, &["Mountain", "Mountain"]);
    add_mana(&mut state, ALICE, ManaType::Red, 3);

    cast(&mut state, ALICE, hex, vec![]).unwrap();
    resolve(&mut state);

    assert_eq!(state.exile.len(), 2);
    for card in state.exile.clone() {
        assert!(state.may_play_from_exile(ALICE, card));
    }
    for card in library {
        assert!(hand(&state, ALICE).contains(&card));
    }
}

#[test]
fn past_in_flames_gives_instant_and_sorcery_cards_flashback() {
    let mut state = game();
    let past = in_hand(&mut state, ALICE, "Past in Flames");
    let ritual = in_graveyard(&mut state, ALICE, "Pyretic Ritual");
    add_mana(&mut state, ALICE, ManaType::Red, 4);

    cast(&mut state, ALICE, past, vec![]).unwrap();
    resolve(&mut state);
    assert!(state.has_granted_flashback(ALICE, ritual));

    add_mana(&mut state, ALICE, ManaType::Red, 2);
    cast(&mut state, ALICE, ritual, vec![]).unwrap();
    resolve(&mut state);

    assert!(state.exile.contains(&ritual));
    assert!(!state.player_zones[ALICE].graveyard.contains(&ritual));
}

#[test]
fn past_in_flames_can_be_cast_from_the_graveyard_for_its_flashback_cost() {
    let mut state = game();
    let past = in_graveyard(&mut state, ALICE, "Past in Flames");
    add_mana(&mut state, ALICE, ManaType::Red, 5);

    cast(&mut state, ALICE, past, vec![]).unwrap();
    resolve(&mut state);

    assert!(state.exile.contains(&past));
}

#[test]
fn twinned_vision_draws_one_from_hand_and_two_from_the_graveyard() {
    let mut state = game();
    let vision = in_hand(&mut state, ALICE, "Twinned Vision");
    let library = in_library(&mut state, ALICE, &["Mountain", "Mountain", "Mountain"]);
    add_mana(&mut state, ALICE, ManaType::Blue, 2);

    cast(&mut state, ALICE, vision, vec![]).unwrap();
    resolve(&mut state);
    assert!(hand(&state, ALICE).contains(&library[2]));
    assert!(!hand(&state, ALICE).contains(&library[1]));

    let vision = in_graveyard(&mut state, ALICE, "Twinned Vision");
    let discarded = in_hand(&mut state, ALICE, "Mountain");
    add_mana(&mut state, ALICE, ManaType::Blue, 4);
    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: vision,
            targets: Some(vec![]),
            cost_objects: Some(vec![discarded]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);
    assert!(graveyard(&state, ALICE).contains(&discarded));

    assert_eq!(
        state.player_zones[ALICE]
            .hand
            .iter()
            .filter(|card| library.contains(card))
            .count(),
        TWINNED_FROM_GRAVEYARD as usize + 1
    );
    assert!(state.exile.contains(&vision));
}

#[test]
fn valakut_awakening_bottoms_cards_and_draws_one_more() {
    let mut state = game();
    let awakening = in_hand(&mut state, ALICE, "Valakut Awakening");
    let bottomed = in_hand(&mut state, ALICE, "Pyretic Ritual");
    let kept = in_hand(&mut state, ALICE, "Desperate Ritual");
    let library = in_library(&mut state, ALICE, &["Mountain", "Mountain", "Mountain"]);
    add_mana(&mut state, ALICE, ManaType::Red, 3);

    cast(&mut state, ALICE, awakening, vec![]).unwrap();
    resolve(&mut state);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(bottomed)]),
    );

    assert!(hand(&state, ALICE).contains(&kept));
    assert!(!hand(&state, ALICE).contains(&bottomed));
    assert!(state.player_zones[ALICE].library.contains(&bottomed));
    assert_eq!(
        state.player_zones[ALICE]
            .hand
            .iter()
            .filter(|card| library.contains(card))
            .count(),
        2
    );
}

#[test]
fn wish_brings_a_card_from_the_sideboard_into_exile_to_be_played() {
    let mut state = game();
    let wish = in_hand(&mut state, ALICE, "Wish");
    sideboard(&mut state, ALICE, "Grapeshot");
    add_mana(&mut state, ALICE, ManaType::Red, 3);

    cast(&mut state, ALICE, wish, vec![]).unwrap();
    resolve(&mut state);
    let DecisionKind::ChooseMode { options, .. } = &state.pending_decision.as_ref().unwrap().kind
    else {
        panic!("Wish should ask for a card name");
    };
    let index = options.iter().position(|name| name == "Grapeshot").unwrap() as u32;
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![index]));

    let grapeshot = state
        .exile
        .iter()
        .copied()
        .find(|id| state.objects[id].definition.name == "Grapeshot")
        .unwrap();
    assert!(state.may_play_from_exile(ALICE, grapeshot));
    add_mana(&mut state, ALICE, ManaType::Red, 2);
    cast(&mut state, ALICE, grapeshot, vec![player(BOB)]).unwrap();
    resolve_copy_targets(&mut state);

    assert_eq!(life(&state, BOB), 20 - WISHED_GRAPESHOT_DAMAGE);
}

#[test]
fn grapeshot_copies_once_for_each_spell_cast_before_it() {
    let mut state = game();
    let first = in_hand(&mut state, ALICE, "Pyretic Ritual");
    let second = in_hand(&mut state, ALICE, "Desperate Ritual");
    let grapeshot = in_hand(&mut state, ALICE, "Grapeshot");
    add_mana(&mut state, ALICE, ManaType::Red, 6);

    cast(&mut state, ALICE, first, vec![]).unwrap();
    resolve(&mut state);
    cast(&mut state, ALICE, second, vec![]).unwrap();
    resolve(&mut state);
    cast(&mut state, ALICE, grapeshot, vec![player(BOB)]).unwrap();
    assert_eq!(state.turn_trackers.storm_counts, vec![2]);
    resolve_copy_targets(&mut state);

    assert_eq!(life(&state, BOB), 20 - GRAPESHOT_WITH_TWO_SPELLS);
}

#[test]
fn storm_copies_can_choose_new_targets() {
    let mut state = game();
    let first = in_hand(&mut state, ALICE, "Pyretic Ritual");
    let second = in_hand(&mut state, ALICE, "Desperate Ritual");
    let grapeshot = in_hand(&mut state, ALICE, "Grapeshot");
    let bears = permanent(&mut state, BOB, "Grizzly Bears");
    add_mana(&mut state, ALICE, ManaType::Red, 6);

    cast(&mut state, ALICE, first, vec![]).unwrap();
    resolve(&mut state);
    cast(&mut state, ALICE, second, vec![]).unwrap();
    resolve(&mut state);
    cast(&mut state, ALICE, grapeshot, vec![player(BOB)]).unwrap();
    resolve(&mut state);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(bears)]),
    );
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(bears)]),
    );
    resolve(&mut state);
    resolve(&mut state);
    resolve(&mut state);

    assert!(state.player_zones[BOB].graveyard.contains(&bears));
    assert_eq!(life(&state, BOB), 19);
}

#[test]
fn empty_the_warrens_copies_its_token_effect() {
    let mut state = game();
    let first = in_hand(&mut state, ALICE, "Pyretic Ritual");
    let second = in_hand(&mut state, ALICE, "Desperate Ritual");
    let warrens = in_hand(&mut state, ALICE, "Empty the Warrens");
    add_mana(&mut state, ALICE, ManaType::Red, 8);

    cast(&mut state, ALICE, first, vec![]).unwrap();
    resolve(&mut state);
    cast(&mut state, ALICE, second, vec![]).unwrap();
    resolve(&mut state);
    cast(&mut state, ALICE, warrens, vec![]).unwrap();
    resolve_copy_targets(&mut state);

    assert_eq!(
        super::tests_support::tokens_named(&state, "Goblin").len(),
        WARREN_TOKENS_WITH_TWO_SPELLS
    );
}

#[test]
fn brotherhoods_end_can_damage_creatures_or_destroy_artifacts() {
    let mut state = game();
    let end = in_hand(&mut state, ALICE, "Brotherhood's End");
    let artifact = permanent(&mut state, BOB, "Ruby Medallion");
    add_mana(&mut state, ALICE, ManaType::Red, 3);

    cast(&mut state, ALICE, end, vec![]).unwrap();
    resolve(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![1]));
    resolve(&mut state);

    assert!(state
        .player_zones
        .values()
        .any(|zones| zones.graveyard.contains(&artifact)));

    let mut state = game();
    let end = in_hand(&mut state, ALICE, "Brotherhood's End");
    let goyf = permanent(&mut state, BOB, "Grizzly Bears");
    add_mana(&mut state, ALICE, ManaType::Red, 3);

    cast(&mut state, ALICE, end, vec![]).unwrap();
    resolve(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![0]));
    resolve(&mut state);

    assert!(state
        .player_zones
        .values()
        .any(|zones| zones.graveyard.contains(&goyf)));
}

#[test]
fn artists_talent_levels_and_reduces_noncreature_spells() {
    let mut state = game();
    let talent = in_hand(&mut state, ALICE, "Artist's Talent");
    let ritual = in_hand(&mut state, ALICE, "Pyretic Ritual");
    add_mana(&mut state, ALICE, ManaType::Red, 2);

    cast(&mut state, ALICE, talent, vec![]).unwrap();
    resolve(&mut state);

    add_mana(&mut state, ALICE, ManaType::Red, 3);
    activate_level(&mut state, talent, 0);
    resolve(&mut state);
    assert_eq!(state.class_level(talent), 2);

    add_mana(&mut state, ALICE, ManaType::Red, 1);
    cast(&mut state, ALICE, ritual, vec![]).unwrap();
    resolve(&mut state);
    if state.pending_decision.is_some() {
        // The Talent's loot is optional.
        answer(&mut state, ALICE, DecisionAnswer::YesNo(false));
    }
    resolve(&mut state);
    assert!(
        state
            .get_player(ALICE)
            .unwrap()
            .mana_pool
            .available(ManaType::Red)
            >= 3
    );
}

fn activate_level(state: &mut GameState, source: crate::game::card::ObjectId, index: usize) {
    let payment = [
        SymbolPayment {
            paid_with: vec![ManaType::Red, ManaType::Red],
        },
        SymbolPayment {
            paid_with: vec![ManaType::Red],
        },
    ];
    crate::engine::actions::activate_ability(state, ALICE, source, index, vec![], &payment)
        .unwrap();
}
