use super::tests_allosaurus_support::choose_objects;
use super::tests_eldrazi_support::{
    bob_targets, BATTLEMAGE, BEARS, BOLT, HERALD, LINEBREAKER, SEER, SIRE, STARTING_LIFE,
};
use super::tests_grixis_support::settle;
use super::tests_ponza_support::{is_on_battlefield, no, yes};
use super::tests_support::{
    add_mana, answer, cast, game, graveyard, hand, in_hand, life, permanent, power_toughness,
    resolve, ALICE, BOB,
};
use crate::engine::actions::cast_spell_with;
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::keyword::Keyword;
use crate::game::mana::ManaType;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};

const DEVOURER: &str = "Devourer of Destiny";
const FLESHRAKER: &str = "Glaring Fleshraker";
const ARCHON: &str = "Archon of Cruelty";
const BAUBLE: &str = "Vexing Bauble";
const DEVOURER_WITH_HERALD: u32 = 6;
const FLESHRAKER_WITH_HERALD: u32 = 2;
const ARCHON_WITH_HERALD: u32 = 7;
const SEER_SIZE: i32 = 4;
const HERALD_SIZE: i32 = 2;
const BEARS_SIZE: i32 = 2;
const GREEN_KICKER: u32 = 0;
const BLUE_KICKER: u32 = 1;
const SIRE_WARD_LIFE: i32 = 7;
const SIRE_SIZE: i32 = 7;
const BOLT_DAMAGE: u32 = 3;
const ELDRAZI_COUNT: i32 = 2;
const FIRST_TRIGGER: u32 = 0;

fn castable_with(name: &str, mana: ManaType, amount: u32, herald: bool) -> bool {
    let mut state = game();
    if herald {
        permanent(&mut state, ALICE, HERALD);
    }
    let spell = in_hand(&mut state, ALICE, name);
    add_mana(&mut state, ALICE, mana, amount);
    cast(&mut state, ALICE, spell, vec![]).is_ok()
}

// CR 601.2f
#[test]
fn it_that_heralds_the_end_makes_colorless_spells_of_mana_value_seven_or_more_cost_one_less() {
    assert!(castable_with(
        DEVOURER,
        ManaType::Colorless,
        DEVOURER_WITH_HERALD,
        true
    ));
    assert!(!castable_with(
        DEVOURER,
        ManaType::Colorless,
        DEVOURER_WITH_HERALD,
        false
    ));
}

#[test]
fn it_that_heralds_the_end_leaves_smaller_and_colored_spells_at_full_cost() {
    assert!(!castable_with(
        FLESHRAKER,
        ManaType::Colorless,
        FLESHRAKER_WITH_HERALD,
        true
    ));
    assert!(!castable_with(
        ARCHON,
        ManaType::Black,
        ARCHON_WITH_HERALD,
        true
    ));
}

// CR 613.4c
#[test]
fn it_that_heralds_the_end_pumps_the_other_colorless_creatures_of_its_controller() {
    let mut state = game();
    let herald = permanent(&mut state, ALICE, HERALD);
    let seer = permanent(&mut state, ALICE, SEER);
    let bears = permanent(&mut state, ALICE, BEARS);
    let theirs = permanent(&mut state, BOB, SEER);

    assert_eq!(
        power_toughness(&state, seer),
        (SEER_SIZE + 1, SEER_SIZE + 1)
    );
    assert_eq!(power_toughness(&state, herald), (HERALD_SIZE, HERALD_SIZE));
    assert_eq!(power_toughness(&state, bears), (BEARS_SIZE, BEARS_SIZE));
    assert_eq!(power_toughness(&state, theirs), (SEER_SIZE, SEER_SIZE));
}

fn cast_battlemage(state: &mut GameState, kickers: Vec<u32>) -> ObjectId {
    let battlemage = in_hand(state, ALICE, BATTLEMAGE);
    add_mana(state, ALICE, ManaType::Colorless, 2);
    if kickers.contains(&GREEN_KICKER) {
        add_mana(state, ALICE, ManaType::Green, 1);
    }
    if kickers.contains(&BLUE_KICKER) {
        add_mana(state, ALICE, ManaType::Colorless, 1);
        add_mana(state, ALICE, ManaType::Blue, 1);
    }
    let request = CastRequest {
        object_id: battlemage,
        targets: Some(vec![]),
        optional_costs: Some(kickers),
        ..Default::default()
    };
    cast_spell_with(state, ALICE, request).unwrap();
    battlemage
}

// CR 702.33b, 702.33f
#[test]
fn wastescape_battlemage_kicked_with_green_exiles_an_artifact_of_an_opponent() {
    let mut state = game();
    let bauble = permanent(&mut state, BOB, BAUBLE);

    let battlemage = cast_battlemage(&mut state, vec![GREEN_KICKER]);
    assert_eq!(state.stack.len(), 2);
    settle(&mut state);

    assert!(state.exile.contains(&bauble));
    assert!(is_on_battlefield(&state, battlemage));
}

#[test]
fn wastescape_battlemage_kicked_with_blue_returns_a_creature_of_an_opponent() {
    let mut state = game();
    let bears = permanent(&mut state, BOB, BEARS);

    cast_battlemage(&mut state, vec![BLUE_KICKER]);
    settle(&mut state);

    assert_eq!(hand(&state, BOB), [bears]);
}

#[test]
fn wastescape_battlemage_kicked_twice_triggers_twice() {
    let mut state = game();
    let bauble = permanent(&mut state, BOB, BAUBLE);
    let bears = permanent(&mut state, BOB, BEARS);

    cast_battlemage(&mut state, vec![GREEN_KICKER, BLUE_KICKER]);
    // CR 603.3b
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Modes(vec![FIRST_TRIGGER]),
    );
    assert_eq!(state.stack.len(), 3);
    settle(&mut state);

    assert!(state.exile.contains(&bauble));
    assert_eq!(hand(&state, BOB), [bears]);
}

#[test]
fn wastescape_battlemage_cast_without_a_kicker_triggers_nothing() {
    let mut state = game();
    permanent(&mut state, BOB, BAUBLE);

    cast_battlemage(&mut state, vec![]);

    assert_eq!(state.stack.len(), 1);
}

// CR 702.114a, 608.2h
#[test]
fn eldrazi_linebreaker_is_colorless_and_gives_haste_and_power_per_eldrazi_at_combat() {
    let mut state = game();
    let linebreaker = permanent(&mut state, ALICE, LINEBREAKER);
    permanent(&mut state, ALICE, SEER);
    let bears = permanent(&mut state, ALICE, BEARS);
    state.objects.get_mut(&bears).unwrap().summoning_sick = true;
    assert!(state.effective_card(linebreaker).unwrap().colors.is_empty());
    assert!(state.has_effective_keyword(linebreaker, &Keyword::Trample));

    resolve(&mut state);
    assert_eq!(state.phase, Phase::Combat(CombatStep::BeginningOfCombat));
    if let Some(DecisionKind::ChooseObjects { .. }) = state
        .pending_decision
        .as_ref()
        .map(|decision| &decision.kind)
    {
        choose_objects(&mut state, ALICE, &[bears]);
    }
    resolve(&mut state);

    assert_eq!(
        power_toughness(&state, bears),
        (BEARS_SIZE + ELDRAZI_COUNT, BEARS_SIZE)
    );
    assert!(state.has_effective_keyword(bears, &Keyword::Haste));
}

#[test]
fn sire_of_seven_deaths_has_six_keywords() {
    let mut state = game();
    let sire = permanent(&mut state, ALICE, SIRE);

    for keyword in [
        Keyword::Reach,
        Keyword::FirstStrike,
        Keyword::Vigilance,
        Keyword::Menace,
        Keyword::Trample,
        Keyword::Lifelink,
    ] {
        assert!(state.has_effective_keyword(sire, &keyword), "{keyword:?}");
    }
    assert_eq!(power_toughness(&state, sire), (SIRE_SIZE, SIRE_SIZE));
}

// CR 702.21a
#[test]
fn the_ward_of_sire_of_seven_deaths_counters_a_spell_whose_controller_does_not_pay_seven_life() {
    let mut state = game();
    let sire = permanent(&mut state, ALICE, SIRE);

    let bolt = bob_targets(&mut state, BOLT, ManaType::Red, sire);
    resolve(&mut state);
    no(&mut state, BOB);
    settle(&mut state);

    assert_eq!(graveyard(&state, BOB), [bolt]);
    assert_eq!(life(&state, BOB), STARTING_LIFE);
    assert_eq!(state.objects[&sire].damage_marked, 0);
}

#[test]
fn a_spell_whose_controller_pays_seven_life_gets_past_the_ward_of_sire_of_seven_deaths() {
    let mut state = game();
    let sire = permanent(&mut state, ALICE, SIRE);

    bob_targets(&mut state, BOLT, ManaType::Red, sire);
    resolve(&mut state);
    yes(&mut state, BOB);
    settle(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - SIRE_WARD_LIFE);
    assert_eq!(state.objects[&sire].damage_marked, BOLT_DAMAGE);
}
