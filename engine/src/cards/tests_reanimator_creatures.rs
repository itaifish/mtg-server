use super::tests_affinity_support::plus_one_counters;
use super::tests_control_support::{choose_objects, legal_objects, library};
use super::tests_living_end_support::{choose_named, resolve_top};
use super::tests_rakdos_support::settle;
use super::tests_support::{
    add_mana, answer, cast, game, graveyard, hand, in_graveyard, in_hand, in_library, life,
    permanent, power_toughness, ALICE, BOB,
};
use crate::engine::actions::{activate_ability, check_state_and_triggers};
use crate::game::card::ObjectId;
use crate::game::effect::reanimator::COUNTER_OPTION;
use crate::game::keyword::Keyword;
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, GameState};

const FIRST_ABILITY: usize = 0;
const STARTING_LIFE: i32 = 20;
const GRISELBRAND_LIFE: i32 = 7;
const GRISELBRAND_DRAW: usize = 7;
const SPIDER_MAN: &str = "Superior Spider-Man";

fn on_battlefield(state: &GameState, object_id: ObjectId) -> bool {
    state.battlefield.contains(&object_id)
}

fn pay_for_atraxa(state: &mut GameState) {
    for color in [ManaType::Green, ManaType::White, ManaType::Blue] {
        add_mana(state, ALICE, color, 1);
    }
    add_mana(state, ALICE, ManaType::Black, 4);
}

fn name_of(state: &GameState, object_id: ObjectId) -> String {
    state.objects[&object_id].definition.name.clone()
}

#[test]
fn griselbrand_pays_seven_life_to_draw_seven_cards() {
    let mut state = game();
    let griselbrand = permanent(&mut state, ALICE, "Griselbrand");
    let names = ["Island"; GRISELBRAND_DRAW];
    let drawn = in_library(&mut state, ALICE, &names);
    activate_ability(&mut state, ALICE, griselbrand, FIRST_ABILITY, vec![], &[]).unwrap();
    assert_eq!(life(&state, ALICE), STARTING_LIFE - GRISELBRAND_LIFE);
    settle(&mut state);
    for card in drawn {
        assert!(hand(&state, ALICE).contains(&card));
    }
    for keyword in [Keyword::Flying, Keyword::Lifelink] {
        assert!(state.has_effective_keyword(griselbrand, &keyword));
    }
}

#[test]
fn fallaji_archaeologist_mills_three_and_keeps_a_noncreature_nonland_card() {
    let mut state = game();
    let milled = in_library(
        &mut state,
        ALICE,
        &["Thoughtseize", "Griselbrand", "Plains"],
    );
    let archaeologist = in_hand(&mut state, ALICE, "Fallaji Archaeologist");
    add_mana(&mut state, ALICE, ManaType::Blue, 2);
    cast(&mut state, ALICE, archaeologist, vec![]).unwrap();
    resolve_top(&mut state);
    resolve_top(&mut state);
    choose_named(&mut state, ALICE, "Thoughtseize");
    settle(&mut state);

    assert!(hand(&state, ALICE).contains(&milled[0]));
    assert!(graveyard(&state, ALICE).contains(&milled[1]));
    assert!(graveyard(&state, ALICE).contains(&milled[2]));
    assert_eq!(plus_one_counters(&state, archaeologist), 0);
}

#[test]
fn fallaji_archaeologist_gets_a_counter_when_no_card_is_kept() {
    let mut state = game();
    in_library(
        &mut state,
        ALICE,
        &["Griselbrand", "Plains", "Thoughtseize"],
    );
    let archaeologist = in_hand(&mut state, ALICE, "Fallaji Archaeologist");
    add_mana(&mut state, ALICE, ManaType::Blue, 2);
    cast(&mut state, ALICE, archaeologist, vec![]).unwrap();
    resolve_top(&mut state);
    resolve_top(&mut state);
    choose_named(&mut state, ALICE, COUNTER_OPTION);
    settle(&mut state);
    assert_eq!(plus_one_counters(&state, archaeologist), 1);
    assert_eq!(power_toughness(&state, archaeologist), (1, 4));
}

#[test]
fn fallaji_archaeologist_offers_only_the_counter_when_every_milled_card_is_a_creature_or_land() {
    let mut state = game();
    in_library(&mut state, ALICE, &["Griselbrand", "Plains", "Island"]);
    let archaeologist = in_hand(&mut state, ALICE, "Fallaji Archaeologist");
    add_mana(&mut state, ALICE, ManaType::Blue, 2);
    cast(&mut state, ALICE, archaeologist, vec![]).unwrap();
    resolve_top(&mut state);
    resolve_top(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![0]));
    settle(&mut state);
    assert_eq!(plus_one_counters(&state, archaeologist), 1);
}

#[test]
fn atraxa_keeps_one_card_of_each_type_and_bottoms_the_rest() {
    let mut state = game();
    let deeper = in_library(&mut state, ALICE, &["Swamp"])[0];
    let revealed = in_library(
        &mut state,
        ALICE,
        &[
            "Thoughtseize",
            "Plains",
            "Island",
            "Griselbrand",
            "Ephemerate",
            "Teferi, Time Raveler",
            "Psychic Frog",
            "Goryo's Vengeance",
            "Prismatic Ending",
            "Swamp",
        ],
    );
    let atraxa = in_hand(&mut state, ALICE, "Atraxa, Grand Unifier");
    pay_for_atraxa(&mut state);
    cast(&mut state, ALICE, atraxa, vec![]).unwrap();
    resolve_top(&mut state);
    resolve_top(&mut state);

    let mut kept = vec![];
    while state.pending_decision.is_some() {
        let first = legal_objects(&state)[0];
        kept.push(first);
        choose_objects(&mut state, ALICE, &[first]);
    }
    settle(&mut state);

    // Creature, instant, land, planeswalker and sorcery: five types.
    assert_eq!(kept.len(), 5);
    for card in &kept {
        assert!(hand(&state, ALICE).contains(card));
    }
    let library = library(&state, ALICE);
    let rest = revealed.len() - kept.len();
    assert_eq!(library.len(), rest + 1);
    assert_eq!(library.last(), Some(&deeper));
    assert!(on_battlefield(&state, atraxa));
    for keyword in [
        Keyword::Flying,
        Keyword::Vigilance,
        Keyword::Deathtouch,
        Keyword::Lifelink,
    ] {
        assert!(state.has_effective_keyword(atraxa, &keyword));
    }
}

#[test]
fn atraxa_may_keep_nothing() {
    let mut state = game();
    in_library(&mut state, ALICE, &["Griselbrand", "Plains"]);
    let atraxa = in_hand(&mut state, ALICE, "Atraxa, Grand Unifier");
    pay_for_atraxa(&mut state);
    cast(&mut state, ALICE, atraxa, vec![]).unwrap();
    resolve_top(&mut state);
    resolve_top(&mut state);
    while state.pending_decision.is_some() {
        choose_objects(&mut state, ALICE, &[]);
    }
    settle(&mut state);
    assert!(hand(&state, ALICE).is_empty());
    assert_eq!(library(&state, ALICE).len(), 2);
}

#[test]
fn superior_spider_man_copies_a_graveyard_creature_as_a_four_four_and_exiles_it() {
    let mut state = game();
    let atraxa = in_graveyard(&mut state, BOB, "Atraxa, Grand Unifier");
    let spider = in_hand(&mut state, ALICE, SPIDER_MAN);
    add_mana(&mut state, ALICE, ManaType::Blue, 1);
    add_mana(&mut state, ALICE, ManaType::Black, 3);
    cast(&mut state, ALICE, spider, vec![]).unwrap();
    resolve_top(&mut state);
    choose_named(&mut state, ALICE, "Atraxa, Grand Unifier");
    check_state_and_triggers(&mut state);
    settle(&mut state);

    assert!(on_battlefield(&state, spider));
    assert_eq!(name_of(&state, spider), SPIDER_MAN);
    assert_eq!(power_toughness(&state, spider), (4, 4));
    assert!(state.has_effective_keyword(spider, &Keyword::Lifelink));
    let card = state.effective_card(spider).unwrap();
    for subtype in ["Phyrexian", "Angel", "Spider", "Human", "Hero"] {
        assert!(
            card.subtypes.iter().any(|listed| listed == subtype),
            "{subtype}"
        );
    }
    assert!(state.exile.contains(&atraxa));
}

#[test]
fn superior_spider_man_may_enter_as_itself() {
    let mut state = game();
    let griselbrand = in_graveyard(&mut state, ALICE, "Griselbrand");
    let spider = in_hand(&mut state, ALICE, SPIDER_MAN);
    add_mana(&mut state, ALICE, ManaType::Blue, 1);
    add_mana(&mut state, ALICE, ManaType::Black, 3);
    cast(&mut state, ALICE, spider, vec![]).unwrap();
    resolve_top(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![]));
    settle(&mut state);

    assert!(on_battlefield(&state, spider));
    assert!(!state.has_effective_keyword(spider, &Keyword::Flying));
    assert!(graveyard(&state, ALICE).contains(&griselbrand));
}

#[test]
fn superior_spider_man_enters_as_itself_with_no_creature_card_in_a_graveyard() {
    let mut state = game();
    in_graveyard(&mut state, ALICE, "Thoughtseize");
    let spider = in_hand(&mut state, ALICE, SPIDER_MAN);
    add_mana(&mut state, ALICE, ManaType::Blue, 1);
    add_mana(&mut state, ALICE, ManaType::Black, 3);
    cast(&mut state, ALICE, spider, vec![]).unwrap();
    resolve_top(&mut state);
    assert!(state.pending_decision.is_none());
    assert!(on_battlefield(&state, spider));
    assert_eq!(power_toughness(&state, spider), (4, 4));
}
