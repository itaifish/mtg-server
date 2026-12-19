use super::tests_affinity_support::choose;
use super::tests_control_support::choose_objects;
use super::tests_rakdos_support::settle;
use super::tests_support::{
    add_mana, answer, attack_bob, cast, game, graveyard, hand, in_graveyard, in_hand, in_library,
    object, permanent, power_toughness, resolve, ALICE, BOB,
};
use crate::engine::actions::check_state_and_triggers;
use crate::game::keyword::Keyword;
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, GameState};

const KAVU: &str = "Territorial Kavu";
const SCION: &str = "Scion of Draco";
const GUILDPACT: &str = "Leyline of the Guildpact";
const LOOT: &str = "Discard a card. If you do, draw a card.";
const EXILE: &str = "Exile up to one target card from a graveyard.";
const SCION_PRINTED_COST: u32 = 12;
const SCION_COST_WITH_THREE_TYPES: u32 = 6;
const SCION_COST_WITH_FIVE_TYPES: u32 = 2;
const SCION_KEYWORDS: [Keyword; 5] = [
    Keyword::Vigilance,
    Keyword::Hexproof,
    Keyword::Lifelink,
    Keyword::FirstStrike,
    Keyword::Trample,
];

fn three_basic_types(state: &mut GameState) {
    permanent(state, ALICE, "Plains");
    // Island and Mountain.
    permanent(state, ALICE, "Steam Vents");
}

// CR 604.3, 207.2c
#[test]
fn territorial_kavu_is_as_big_as_the_basic_land_types_among_your_lands() {
    let mut state = game();
    three_basic_types(&mut state);
    permanent(&mut state, ALICE, "Plains");
    permanent(&mut state, BOB, "Forest");
    let kavu = permanent(&mut state, ALICE, KAVU);
    assert_eq!(power_toughness(&state, kavu), (3, 3));

    permanent(&mut state, ALICE, GUILDPACT);
    assert_eq!(power_toughness(&state, kavu), (5, 5));
}

// CR 704.5f
#[test]
fn territorial_kavu_dies_when_you_control_no_basic_land_type() {
    let mut state = game();
    permanent(&mut state, ALICE, "Urza's Tower");
    let kavu = permanent(&mut state, ALICE, KAVU);
    check_state_and_triggers(&mut state);
    assert_eq!(graveyard(&state, ALICE), vec![kavu]);
}

#[test]
fn territorial_kavu_attacks_and_discards_a_card_to_draw_a_card() {
    let mut state = game();
    three_basic_types(&mut state);
    let kavu = permanent(&mut state, ALICE, KAVU);
    let discarded = in_hand(&mut state, ALICE, "Lightning Bolt");
    let top = in_library(&mut state, ALICE, &["Plains"])[0];

    attack_bob(&mut state, &[kavu]);
    choose(&mut state, ALICE, LOOT);
    settle(&mut state);

    assert_eq!(graveyard(&state, ALICE), vec![discarded]);
    assert_eq!(hand(&state, ALICE), vec![top]);
}

#[test]
fn territorial_kavu_lets_its_controller_choose_the_card_to_discard() {
    let mut state = game();
    three_basic_types(&mut state);
    let kavu = permanent(&mut state, ALICE, KAVU);
    let kept = in_hand(&mut state, ALICE, "Lightning Bolt");
    let discarded = in_hand(&mut state, ALICE, "Stubborn Denial");
    let top = in_library(&mut state, ALICE, &["Plains"])[0];

    attack_bob(&mut state, &[kavu]);
    choose(&mut state, ALICE, LOOT);
    // CR 601.2c: the chosen mode has no target, so no target is asked for.
    assert!(state.pending_decision.is_none());
    resolve(&mut state);
    choose_objects(&mut state, ALICE, &[discarded]);

    assert_eq!(graveyard(&state, ALICE), vec![discarded]);
    assert_eq!(hand(&state, ALICE), vec![kept, top]);
}

// "If you do": with no card to discard there is no draw.
#[test]
fn territorial_kavu_draws_nothing_when_the_hand_is_empty() {
    let mut state = game();
    three_basic_types(&mut state);
    let kavu = permanent(&mut state, ALICE, KAVU);
    in_library(&mut state, ALICE, &["Plains"]);

    attack_bob(&mut state, &[kavu]);
    choose(&mut state, ALICE, LOOT);
    settle(&mut state);

    assert!(hand(&state, ALICE).is_empty());
    assert!(graveyard(&state, ALICE).is_empty());
}

#[test]
fn territorial_kavu_attacks_and_exiles_a_card_from_a_graveyard() {
    let mut state = game();
    three_basic_types(&mut state);
    let kavu = permanent(&mut state, ALICE, KAVU);
    let dead = in_graveyard(&mut state, BOB, "Griselbrand");

    attack_bob(&mut state, &[kavu]);
    choose(&mut state, ALICE, EXILE);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(dead)]),
    );
    settle(&mut state);

    assert!(state.exile.contains(&dead));
    assert!(graveyard(&state, BOB).is_empty());
}

// CR 601.2c: "up to one target" is a variable number of targets, and the
// controller may choose none.
#[test]
fn territorial_kavu_may_exile_no_card() {
    let mut state = game();
    three_basic_types(&mut state);
    let kavu = permanent(&mut state, ALICE, KAVU);
    let dead = in_graveyard(&mut state, BOB, "Griselbrand");

    attack_bob(&mut state, &[kavu]);
    choose(&mut state, ALICE, EXILE);
    answer(&mut state, ALICE, DecisionAnswer::Objects(vec![]));
    settle(&mut state);

    assert_eq!(graveyard(&state, BOB), vec![dead]);
}

// CR 207.2c, 601.2f: {2} less for each basic land type.
#[test]
fn scion_of_draco_costs_two_less_for_each_basic_land_type() {
    let mut state = game();
    let scion = in_hand(&mut state, ALICE, SCION);
    add_mana(
        &mut state,
        ALICE,
        ManaType::Colorless,
        SCION_PRINTED_COST - 1,
    );
    assert!(cast(&mut state, ALICE, scion, vec![]).is_err());

    let mut state = game();
    let scion = in_hand(&mut state, ALICE, SCION);
    three_basic_types(&mut state);
    add_mana(
        &mut state,
        ALICE,
        ManaType::Red,
        SCION_COST_WITH_THREE_TYPES - 1,
    );
    assert!(cast(&mut state, ALICE, scion, vec![]).is_err());
    add_mana(&mut state, ALICE, ManaType::Red, 1);
    cast(&mut state, ALICE, scion, vec![]).unwrap();
    resolve(&mut state);
    assert!(state.battlefield.contains(&scion));
    assert_eq!(power_toughness(&state, scion), (4, 4));
    assert!(state.has_effective_keyword(scion, &Keyword::Flying));
}

#[test]
fn scion_of_draco_costs_two_with_the_leyline_and_one_land() {
    let mut state = game();
    let scion = in_hand(&mut state, ALICE, SCION);
    permanent(&mut state, ALICE, "Plains");
    permanent(&mut state, ALICE, GUILDPACT);
    add_mana(
        &mut state,
        ALICE,
        ManaType::White,
        SCION_COST_WITH_FIVE_TYPES,
    );

    cast(&mut state, ALICE, scion, vec![]).unwrap();
    resolve(&mut state);

    assert!(state.battlefield.contains(&scion));
}

// CR 613.1f
#[test]
fn scion_of_draco_gives_each_of_your_creatures_the_keyword_of_its_colors() {
    let mut state = game();
    let scion = permanent(&mut state, ALICE, SCION);
    let ragavan = permanent(&mut state, ALICE, "Ragavan, Nimble Pilferer");
    let kavu = permanent(&mut state, ALICE, KAVU);
    let phelia = permanent(&mut state, ALICE, "Phelia, Exuberant Shepherd");
    let riddler = permanent(&mut state, ALICE, "Quantum Riddler");
    let other = permanent(&mut state, BOB, "Ragavan, Nimble Pilferer");
    let has = |object_id, keyword: &Keyword| state.has_effective_keyword(object_id, keyword);

    assert!(has(ragavan, &Keyword::FirstStrike));
    assert!(!has(ragavan, &Keyword::Trample));
    assert!(has(kavu, &Keyword::FirstStrike));
    assert!(has(kavu, &Keyword::Trample));
    assert!(has(phelia, &Keyword::Vigilance));
    assert!(has(riddler, &Keyword::Hexproof));
    assert!(!has(other, &Keyword::FirstStrike));
    for keyword in &SCION_KEYWORDS {
        assert!(!has(scion, keyword), "{keyword:?}");
    }
}

// CR 613.1e, 613.1f: the Leyline's colors are set before the keywords are
// given.
#[test]
fn scion_of_draco_gives_every_keyword_to_creatures_that_are_all_colors() {
    let mut state = game();
    let scion = permanent(&mut state, ALICE, SCION);
    let ragavan = permanent(&mut state, ALICE, "Ragavan, Nimble Pilferer");
    permanent(&mut state, ALICE, GUILDPACT);

    for keyword in &SCION_KEYWORDS {
        assert!(state.has_effective_keyword(scion, keyword), "{keyword:?}");
        assert!(state.has_effective_keyword(ragavan, keyword), "{keyword:?}");
    }
}
