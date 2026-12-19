use super::tests_affinity_support::{cast_way, resolve_all};
use super::tests_allosaurus_support::{choose_objects, offered, BEARS, FOREST};
use super::tests_ponza_support::{is_on_battlefield, is_tapped, zone_of};
use super::tests_support::{
    add_mana, answer, cast, game, graveyard, hand, in_graveyard, in_hand, in_library, life,
    permanent, power_toughness, resolve, ALICE, BOB,
};
use crate::engine::actions::{cast_spell_with, check_state_and_triggers, play_land};
use crate::game::card::ObjectId;
use crate::game::casting::{CastRequest, CastWay};
use crate::game::keyword::Keyword;
use crate::game::mana::ManaType;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};
use crate::game::zone::ZoneType;

const RIDER: &str = "Allosaurus Rider";
const GHALTA: &str = "Ghalta, Stampede Tyrant";
const DISCIPLE: &str = "Disciple of Freyalise";
const GARDEN: &str = "Garden of Freyalise";
const XENAGOS: &str = "Xenagos, God of Revels";
const URENI: &str = "Ureni, the Song Unending";
const MANDRILLS: &str = "Hooting Mandrills";
const TITAN: &str = "Primeval Titan";
const ELVES: &str = "Llanowar Elves";
const GRISELBRAND: &str = "Griselbrand";
const BOLT: &str = "Lightning Bolt";
const WURM: &str = "Craw Wurm";
const STARTING_LIFE: i32 = 20;
const PITCH: CastWay = CastWay::Alternative(0);
const LANDS: usize = 3;
const RIDER_BONUS: i32 = 1;
const GHALTA_MANA: u32 = 8;
const DISCIPLE_MANA: u32 = 6;
const BEARS_POWER: i32 = 2;
const GARDEN_LIFE: i32 = 3;
const URENI_GENERIC: u32 = 5;
const URENI_LANDS: usize = 4;
const MANDRILLS_DELVED: usize = 5;
const ONE_MANA: u32 = 1;

fn forests(state: &mut GameState, owner: &str, count: usize) {
    for _ in 0..count {
        permanent(state, owner, FOREST);
    }
}

fn is_creature(state: &GameState, object_id: ObjectId) -> bool {
    state
        .effective_card(object_id)
        .is_some_and(|card| card.is_creature())
}

#[test]
fn allosaurus_rider_is_cast_on_its_controllers_turn_by_exiling_two_green_cards() {
    let mut state = game();
    let rider = in_hand(&mut state, ALICE, RIDER);
    let titan = in_hand(&mut state, ALICE, TITAN);
    let griselbrand = in_hand(&mut state, ALICE, GRISELBRAND);
    let elves = in_hand(&mut state, ALICE, ELVES);

    cast_way(&mut state, ALICE, rider, PITCH, vec![]);
    assert_eq!(offered(&state), [titan, elves]);
    choose_objects(&mut state, ALICE, &[titan, elves]);
    resolve(&mut state);

    assert!(is_on_battlefield(&state, rider));
    assert_eq!(zone_of(&state, titan), Some(ZoneType::Exile));
    assert_eq!(zone_of(&state, elves), Some(ZoneType::Exile));
    assert_eq!(hand(&state, ALICE), [griselbrand]);
}

#[test]
fn allosaurus_rider_is_not_cast_for_free_with_one_other_green_card() {
    let mut state = game();
    let rider = in_hand(&mut state, ALICE, RIDER);
    in_hand(&mut state, ALICE, TITAN);
    in_hand(&mut state, ALICE, GRISELBRAND);

    let cast = cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: rider,
            targets: Some(vec![]),
            way: Some(PITCH),
            ..Default::default()
        },
    );

    assert!(cast.is_err());
    assert!(state.is_in_hand(ALICE, rider));
}

#[test]
fn allosaurus_rider_is_one_plus_the_lands_its_controller_has() {
    let mut state = game();
    let rider = permanent(&mut state, ALICE, RIDER);
    forests(&mut state, ALICE, LANDS);
    forests(&mut state, BOB, LANDS);

    let size = LANDS as i32 + RIDER_BONUS;
    assert_eq!(power_toughness(&state, rider), (size, size));
}

#[test]
fn ghalta_puts_the_chosen_creature_cards_from_the_hand_onto_the_battlefield() {
    let mut state = game();
    let ghalta = in_hand(&mut state, ALICE, GHALTA);
    let titan = in_hand(&mut state, ALICE, TITAN);
    let elves = in_hand(&mut state, ALICE, ELVES);
    let bolt = in_hand(&mut state, ALICE, BOLT);
    add_mana(&mut state, ALICE, ManaType::Green, GHALTA_MANA);

    cast(&mut state, ALICE, ghalta, vec![]).unwrap();
    resolve_all(&mut state);
    assert_eq!(offered(&state), [titan, elves]);
    choose_objects(&mut state, ALICE, &[titan]);
    while state.pending_decision.is_some() {
        answer(&mut state, ALICE, DecisionAnswer::Modes(vec![]));
    }

    assert!(is_on_battlefield(&state, ghalta));
    assert!(is_on_battlefield(&state, titan));
    assert_eq!(hand(&state, ALICE), [elves, bolt]);
}

fn cast_disciple(state: &mut GameState) -> ObjectId {
    let disciple = in_hand(state, ALICE, DISCIPLE);
    add_mana(state, ALICE, ManaType::Green, DISCIPLE_MANA);
    cast(state, ALICE, disciple, vec![]).unwrap();
    resolve_all(state);
    disciple
}

#[test]
fn disciple_of_freyalise_sacrifices_another_creature_for_life_and_cards() {
    let mut state = game();
    let bears = permanent(&mut state, ALICE, BEARS);
    in_library(&mut state, ALICE, &[FOREST, FOREST, FOREST]);

    let disciple = cast_disciple(&mut state);
    assert_eq!(offered(&state), [bears]);
    choose_objects(&mut state, ALICE, &[bears]);

    assert!(is_on_battlefield(&state, disciple));
    assert_eq!(graveyard(&state, ALICE), [bears]);
    assert_eq!(life(&state, ALICE), STARTING_LIFE + BEARS_POWER);
    assert_eq!(hand(&state, ALICE).len(), BEARS_POWER as usize);
}

#[test]
fn disciple_of_freyalise_does_nothing_when_nothing_is_sacrificed() {
    let mut state = game();
    let bears = permanent(&mut state, ALICE, BEARS);

    cast_disciple(&mut state);
    choose_objects(&mut state, ALICE, &[]);

    assert!(is_on_battlefield(&state, bears));
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
    assert!(hand(&state, ALICE).is_empty());
}

#[test]
fn disciple_of_freyalise_is_played_as_garden_of_freyalise() {
    let mut state = game();
    let disciple = in_hand(&mut state, ALICE, DISCIPLE);

    play_land(&mut state, ALICE, disciple).unwrap();
    answer(&mut state, ALICE, DecisionAnswer::YesNo(true));

    assert!(is_on_battlefield(&state, disciple));
    assert_eq!(state.objects[&disciple].definition.name, GARDEN);
    assert!(!is_tapped(&state, disciple));
    assert_eq!(life(&state, ALICE), STARTING_LIFE - GARDEN_LIFE);
}

#[test]
fn xenagos_is_a_creature_only_with_seven_devotion_to_red_and_green() {
    let mut state = game();
    let xenagos = permanent(&mut state, ALICE, XENAGOS);
    assert!(!is_creature(&state, xenagos));

    permanent(&mut state, ALICE, "Ghalta, Stampede Tyrant");
    permanent(&mut state, ALICE, ELVES);
    assert!(!is_creature(&state, xenagos), "six symbols");

    permanent(&mut state, ALICE, ELVES);
    assert!(is_creature(&state, xenagos), "seven symbols");
}

#[test]
fn xenagos_gives_another_creature_haste_and_doubles_its_power_at_combat() {
    let mut state = game();
    permanent(&mut state, ALICE, XENAGOS);
    let bears = permanent(&mut state, ALICE, BEARS);
    state.objects.get_mut(&bears).unwrap().summoning_sick = true;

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

    let doubled = BEARS_POWER * 2;
    assert_eq!(power_toughness(&state, bears), (doubled, doubled));
    assert!(state.has_effective_keyword(bears, &Keyword::Haste));
}

#[test]
fn ureni_divides_damage_equal_to_its_controllers_lands_among_opposing_creatures() {
    let mut state = game();
    forests(&mut state, ALICE, URENI_LANDS);
    let wurm = permanent(&mut state, BOB, WURM);
    let bears = permanent(&mut state, BOB, BEARS);
    let mine = permanent(&mut state, ALICE, BEARS);
    let ureni = in_hand(&mut state, ALICE, URENI);
    add_mana(&mut state, ALICE, ManaType::Green, ONE_MANA);
    add_mana(&mut state, ALICE, ManaType::Blue, ONE_MANA);
    add_mana(&mut state, ALICE, ManaType::Red, ONE_MANA);
    add_mana(&mut state, ALICE, ManaType::Colorless, URENI_GENERIC);

    cast(&mut state, ALICE, ureni, vec![]).unwrap();
    resolve(&mut state);
    check_state_and_triggers(&mut state);
    let legal = offered(&state);
    assert!(legal.contains(&wurm) && legal.contains(&bears));
    assert!(!legal.contains(&mine));
    choose_objects(&mut state, ALICE, &[wurm, bears]);
    resolve(&mut state);

    assert_eq!(graveyard(&state, BOB), [bears]);
    assert_eq!(state.objects[&wurm].damage_marked, (URENI_LANDS / 2) as u32);
    assert!(is_on_battlefield(&state, mine));
}

#[test]
fn hooting_mandrills_is_cast_for_one_green_with_five_cards_delved() {
    let mut state = game();
    let mandrills = in_hand(&mut state, ALICE, MANDRILLS);
    let delved: Vec<ObjectId> = (0..MANDRILLS_DELVED)
        .map(|_| in_graveyard(&mut state, ALICE, BOLT))
        .collect();
    add_mana(&mut state, ALICE, ManaType::Green, ONE_MANA);

    cast(&mut state, ALICE, mandrills, vec![]).unwrap();
    if state.pending_decision.is_some() {
        choose_objects(&mut state, ALICE, &delved);
    }
    resolve(&mut state);

    assert!(is_on_battlefield(&state, mandrills));
    assert!(graveyard(&state, ALICE).is_empty());
    assert!(state.has_effective_keyword(mandrills, &Keyword::Trample));
}
