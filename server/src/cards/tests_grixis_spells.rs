use super::tests_affinity_support::paid;
use super::tests_control_support::{choose_objects, legal_objects};
use super::tests_grixis_support::{
    minus_counters, settle, ARCHON, BEARS, ELVES, FROG, MASTODON, OCULUS, STARTING_LIFE,
};
use super::tests_support::{
    add_mana, cast, game, graveyard, hand, in_graveyard, in_hand, in_library, life, object,
    permanent, player, power_toughness, ALICE, BOB,
};
use crate::engine::actions::{activate_ability, cast_spell_with};
use crate::game::casting::{CastRequest, CastWay};
use crate::game::mana::ManaType;
use crate::game::zone::ZoneType;

const LOOTING: &str = "Faithless Looting";
const PERSIST: &str = "Persist";
const UNEARTH: &str = "Unearth";
const SCOUR: &str = "Thought Scour";
const PYROCLASM: &str = "Pyroclasm";
const GRISELBRAND: &str = "Griselbrand";
const FLASHBACK: CastWay = CastWay::Alternative(0);
const CYCLING: usize = 0;
const ARCHON_SIZE: i32 = 6;
const PYROCLASM_DAMAGE: u32 = 2;
const SCOUR_MILL: usize = 2;

// CR 702.34a: the flashback cast costs {2}{R} and exiles the card.
#[test]
fn faithless_looting_draws_two_and_discards_two_then_flashes_back_into_exile() {
    let mut state = game();
    let looting = in_hand(&mut state, ALICE, LOOTING);
    let kept = in_hand(&mut state, ALICE, "Swamp");
    let drawn = in_library(&mut state, ALICE, &[ARCHON, ARCHON]);
    add_mana(&mut state, ALICE, ManaType::Red, 1);
    cast(&mut state, ALICE, looting, vec![]).unwrap();
    settle(&mut state);

    assert_eq!(legal_objects(&state).len(), drawn.len() + 1);
    choose_objects(&mut state, ALICE, &drawn);
    settle(&mut state);
    assert_eq!(hand(&state, ALICE), vec![kept]);
    for card in &drawn {
        assert!(graveyard(&state, ALICE).contains(card));
    }
    assert!(graveyard(&state, ALICE).contains(&looting));

    let next = in_library(&mut state, ALICE, &[BEARS, ELVES]);
    add_mana(&mut state, ALICE, ManaType::Red, 3);
    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: looting,
            targets: Some(vec![]),
            way: Some(FLASHBACK),
            ..Default::default()
        },
    )
    .unwrap();
    settle(&mut state);
    choose_objects(&mut state, ALICE, &next);
    settle(&mut state);

    assert!(state.exile.contains(&looting));
    assert_eq!(hand(&state, ALICE), vec![kept]);
    assert!(state.get_player(ALICE).unwrap().mana_pool.is_empty());
}

// CR 614.1c
#[test]
fn persist_returns_a_creature_card_with_a_minus_one_minus_one_counter() {
    let mut state = game();
    let mastodon = in_graveyard(&mut state, ALICE, MASTODON);
    let persist = in_hand(&mut state, ALICE, PERSIST);
    let (power, toughness) = (3, 5);
    add_mana(&mut state, ALICE, ManaType::Black, 2);

    cast(&mut state, ALICE, persist, vec![object(mastodon)]).unwrap();
    settle(&mut state);

    assert!(state.battlefield.contains(&mastodon));
    assert_eq!(state.objects[&mastodon].controller(), ALICE);
    assert_eq!(minus_counters(&state, mastodon), 1);
    assert_eq!(
        power_toughness(&state, mastodon),
        (power - 1, toughness - 1)
    );
    assert!(graveyard(&state, ALICE).contains(&persist));
}

#[test]
fn persist_returns_archon_of_cruelty_as_a_five_five_and_its_enters_ability_triggers() {
    let mut state = game();
    let archon = in_graveyard(&mut state, ALICE, ARCHON);
    let persist = in_hand(&mut state, ALICE, PERSIST);
    in_library(&mut state, ALICE, &["Swamp"]);
    add_mana(&mut state, ALICE, ManaType::Black, 2);

    cast(&mut state, ALICE, persist, vec![object(archon)]).unwrap();
    settle(&mut state);
    settle(&mut state);

    assert_eq!(
        power_toughness(&state, archon),
        (ARCHON_SIZE - 1, ARCHON_SIZE - 1)
    );
    assert_eq!(life(&state, BOB), STARTING_LIFE - 3);
    assert_eq!(life(&state, ALICE), STARTING_LIFE + 3);
}

// CR 704.5f: a 1/1 with a -1/-1 counter has toughness 0 and goes back to
// the graveyard.
#[test]
fn persist_puts_a_one_one_into_the_graveyard_again() {
    let mut state = game();
    let elves = in_graveyard(&mut state, ALICE, ELVES);
    let persist = in_hand(&mut state, ALICE, PERSIST);
    add_mana(&mut state, ALICE, ManaType::Black, 2);

    cast(&mut state, ALICE, persist, vec![object(elves)]).unwrap();
    settle(&mut state);

    assert!(!state.battlefield.contains(&elves));
    assert!(graveyard(&state, ALICE).contains(&elves));
}

#[test]
fn persist_cannot_target_a_legendary_card_a_noncreature_card_or_an_opponents_card() {
    let mut state = game();
    let legendary = in_graveyard(&mut state, ALICE, GRISELBRAND);
    let noncreature = in_graveyard(&mut state, ALICE, UNEARTH);
    let theirs = in_graveyard(&mut state, BOB, MASTODON);
    let persist = in_hand(&mut state, ALICE, PERSIST);
    add_mana(&mut state, ALICE, ManaType::Black, 2);

    for target in [legendary, noncreature, theirs] {
        assert!(cast(&mut state, ALICE, persist, vec![object(target)]).is_err());
    }
}

// CR 608.2b
#[test]
fn persist_does_nothing_when_its_target_left_the_graveyard() {
    let mut state = game();
    let mastodon = in_graveyard(&mut state, ALICE, MASTODON);
    let persist = in_hand(&mut state, ALICE, PERSIST);
    add_mana(&mut state, ALICE, ManaType::Black, 2);
    cast(&mut state, ALICE, persist, vec![object(mastodon)]).unwrap();

    state.move_object(mastodon, ZoneType::Exile);
    settle(&mut state);

    assert!(state.exile.contains(&mastodon));
    assert!(!state.battlefield.contains(&mastodon));
    assert_eq!(minus_counters(&state, mastodon), 0);
}

#[test]
fn unearth_returns_a_creature_card_with_mana_value_three_or_less_and_no_counter() {
    let mut state = game();
    let oculus = in_graveyard(&mut state, ALICE, OCULUS);
    let unearth = in_hand(&mut state, ALICE, UNEARTH);
    add_mana(&mut state, ALICE, ManaType::Black, 1);

    cast(&mut state, ALICE, unearth, vec![object(oculus)]).unwrap();
    settle(&mut state);

    assert!(state.battlefield.contains(&oculus));
    assert_eq!(state.objects[&oculus].controller(), ALICE);
    assert_eq!(minus_counters(&state, oculus), 0);
    assert_eq!(power_toughness(&state, oculus), (5, 5));
}

#[test]
fn unearth_cannot_target_a_card_with_mana_value_four_or_more_or_an_opponents_card() {
    let mut state = game();
    let archon = in_graveyard(&mut state, ALICE, ARCHON);
    let mastodon = in_graveyard(&mut state, ALICE, MASTODON);
    let theirs = in_graveyard(&mut state, BOB, FROG);
    let unearth = in_hand(&mut state, ALICE, UNEARTH);
    add_mana(&mut state, ALICE, ManaType::Black, 1);

    for target in [archon, mastodon, theirs] {
        assert!(cast(&mut state, ALICE, unearth, vec![object(target)]).is_err());
    }
}

// CR 702.29a
#[test]
fn unearth_cycles_for_two_mana_and_draws_a_card() {
    let mut state = game();
    let unearth = in_hand(&mut state, ALICE, UNEARTH);
    let top = in_library(&mut state, ALICE, &["Swamp"])[0];
    add_mana(&mut state, ALICE, ManaType::Blue, 2);

    let payment = [paid(ManaType::Blue, 2)];
    activate_ability(&mut state, ALICE, unearth, CYCLING, vec![], &payment).unwrap();
    assert_eq!(graveyard(&state, ALICE), vec![unearth]);
    settle(&mut state);

    assert_eq!(hand(&state, ALICE), vec![top]);
}

// CR 701.17a
#[test]
fn thought_scour_mills_two_cards_of_the_target_player_and_its_caster_draws() {
    for milled_player in [ALICE, BOB] {
        let mut state = game();
        let scour = in_hand(&mut state, ALICE, SCOUR);
        let drawn = in_library(&mut state, ALICE, &["Island"])[0];
        let milled = in_library(&mut state, milled_player, &[BEARS, ARCHON, FROG]);
        add_mana(&mut state, ALICE, ManaType::Blue, 1);

        cast(&mut state, ALICE, scour, vec![player(milled_player)]).unwrap();
        settle(&mut state);

        let top_two = &milled[milled.len() - SCOUR_MILL..];
        for card in top_two {
            assert!(
                graveyard(&state, milled_player).contains(card),
                "{milled_player}"
            );
        }
        let expected = if milled_player == ALICE {
            milled[0]
        } else {
            drawn
        };
        assert_eq!(hand(&state, ALICE), vec![expected], "{milled_player}");
    }
}

#[test]
fn thought_scour_needs_a_target_player() {
    let mut state = game();
    let scour = in_hand(&mut state, ALICE, SCOUR);
    let bears = permanent(&mut state, BOB, BEARS);
    add_mana(&mut state, ALICE, ManaType::Blue, 1);

    assert!(cast(&mut state, ALICE, scour, vec![object(bears)]).is_err());
}

#[test]
fn pyroclasm_deals_two_damage_to_each_creature_of_each_player() {
    let mut state = game();
    let pyroclasm = in_hand(&mut state, ALICE, PYROCLASM);
    let mine = permanent(&mut state, ALICE, BEARS);
    let theirs = permanent(&mut state, BOB, BEARS);
    let mastodon = permanent(&mut state, BOB, MASTODON);
    add_mana(&mut state, ALICE, ManaType::Red, 2);

    cast(&mut state, ALICE, pyroclasm, vec![]).unwrap();
    settle(&mut state);

    assert!(graveyard(&state, ALICE).contains(&mine));
    assert!(graveyard(&state, BOB).contains(&theirs));
    assert!(state.battlefield.contains(&mastodon));
    assert_eq!(state.objects[&mastodon].damage_marked, PYROCLASM_DAMAGE);
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
    assert_eq!(life(&state, BOB), STARTING_LIFE);
}
