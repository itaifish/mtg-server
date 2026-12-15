use super::tests_affinity_support::{choose, is_on_battlefield, paid, resolve_all};
use super::tests_support::{
    add_mana, answer, cast, game, go_to_end_step, graveyard, hand, in_hand, in_library, life,
    object, permanent, player, resolve, ALICE, BOB,
};
use crate::engine::actions::tests_support::assert_illegal;
use crate::engine::actions::{activate_ability, activate_mana_ability, cast_spell_with};
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::engine::state_based;
use crate::game::casting::CastRequest;
use crate::game::continuous::ACTIVATED_ABILITIES_CANT_BE_ACTIVATED;
use crate::game::counter::CounterType;
use crate::game::mana::{ManaType, SymbolPayment};
use crate::game::phases_and_steps::{BeginningStep, Phase};
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};

const FIRST_ABILITY: usize = 0;
const CHARGE: &str = "charge";
const MOX_BLUE_ABILITY: usize = 1;
const BOLT_DAMAGE: i32 = 3;

fn charge() -> CounterType {
    CounterType::Named(CHARGE.into())
}

#[test]
fn mishras_bauble_shows_the_top_card_and_draws_at_the_next_upkeep() {
    let mut state = game();
    let bauble = permanent(&mut state, ALICE, "Mishra's Bauble");
    let top = in_library(&mut state, BOB, &["Forest"])[0];
    in_library(&mut state, ALICE, &["Island"]);

    activate_ability(
        &mut state,
        ALICE,
        bauble,
        FIRST_ABILITY,
        vec![player(BOB)],
        &[],
    )
    .unwrap();
    resolve(&mut state);
    let decision = state.pending_decision.as_ref().expect("the look");
    let DecisionKind::ChooseObjects {
        legal,
        reveal_hidden,
        ..
    } = &decision.kind
    else {
        panic!("expected the top card, got {:?}", decision.kind);
    };
    assert_eq!(legal, &vec![object(top)]);
    assert!(reveal_hidden);
    answer(&mut state, ALICE, DecisionAnswer::Objects(vec![]));
    let before = hand(&state, ALICE).len();

    go_to_end_step(&mut state);
    let this_turn = state.turn_number;
    while state.turn_number == this_turn {
        resolve(&mut state);
    }
    assert_eq!(state.phase, Phase::Beginning(BeginningStep::Upkeep));
    resolve(&mut state);

    assert_eq!(hand(&state, ALICE).len(), before + 1);
}

// CR 702.44a: sunburst counts the colors of mana spent.
#[test]
fn engineered_explosives_enters_with_a_charge_counter_for_each_color_spent() {
    let mut state = game();
    let explosives = in_hand(&mut state, ALICE, "Engineered Explosives");
    add_mana(&mut state, ALICE, ManaType::Blue, 1);
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: explosives,
            payment: Some(vec![SymbolPayment {
                paid_with: vec![ManaType::Blue, ManaType::Red],
            }]),
            targets: Some(vec![]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);

    assert_eq!(state.objects[&explosives].counter_count(&charge()), 2);
}

#[test]
fn engineered_explosives_destroys_nonland_permanents_with_its_charge_count() {
    let mut state = game();
    let explosives = permanent(&mut state, ALICE, "Engineered Explosives");
    state
        .objects
        .get_mut(&explosives)
        .unwrap()
        .add_counters(charge(), 2);
    let bears = permanent(&mut state, BOB, "Grizzly Bears");
    let stone = permanent(&mut state, BOB, "Mind Stone");
    let mox = permanent(&mut state, BOB, "Mox Opal");
    add_mana(&mut state, ALICE, ManaType::Colorless, 2);

    activate_ability(
        &mut state,
        ALICE,
        explosives,
        FIRST_ABILITY,
        vec![],
        &[paid(ManaType::Colorless, 2)],
    )
    .unwrap();
    resolve(&mut state);

    assert!(graveyard(&state, BOB).contains(&bears));
    assert!(graveyard(&state, BOB).contains(&stone));
    assert!(is_on_battlefield(&state, mox));
}

#[test]
fn claws_of_gix_sacrifices_a_permanent_for_one_life() {
    let mut state = game();
    let claws = permanent(&mut state, ALICE, "Claws of Gix");
    let island = permanent(&mut state, ALICE, "Island");
    add_mana(&mut state, ALICE, ManaType::Colorless, 1);
    let before = life(&state, ALICE);

    activate_ability(
        &mut state,
        ALICE,
        claws,
        FIRST_ABILITY,
        vec![],
        &[paid(ManaType::Colorless, 1)],
    )
    .unwrap();
    choose(&mut state, ALICE, "Island");
    resolve(&mut state);

    assert!(graveyard(&state, ALICE).contains(&island));
    assert_eq!(life(&state, ALICE), before + 1);
}

// CR 701.19a: regeneration replaces destruction. The permanent taps.
#[test]
fn welding_jar_regenerates_an_artifact_that_would_be_destroyed() {
    let mut state = game();
    let jar = permanent(&mut state, ALICE, "Welding Jar");
    let ravager = permanent(&mut state, ALICE, "Arcbound Ravager");
    state
        .objects
        .get_mut(&ravager)
        .unwrap()
        .add_counters(CounterType::plus_one_plus_one(), 1);
    let bolt = in_hand(&mut state, BOB, "Lightning Bolt");
    add_mana(&mut state, BOB, ManaType::Red, 1);

    activate_ability(
        &mut state,
        ALICE,
        jar,
        FIRST_ABILITY,
        vec![object(ravager)],
        &[],
    )
    .unwrap();
    resolve(&mut state);
    state.priority_index = 1;
    cast(&mut state, BOB, bolt, vec![object(ravager)]).unwrap();
    resolve(&mut state);

    assert!(is_on_battlefield(&state, ravager));
    assert!(state.objects[&ravager].tapped);
    assert_eq!(state.objects[&ravager].damage_marked, 0);
}

#[test]
fn a_regeneration_shield_does_not_save_a_creature_with_zero_toughness() {
    let mut state = game();
    let ravager = permanent(&mut state, ALICE, "Arcbound Ravager");
    state.add_regeneration_shield(ravager);

    state_based::check(&mut state);

    assert!(graveyard(&state, ALICE).contains(&ravager));
}

// CR 602.5b: metalcraft is checked as the ability is activated.
#[test]
fn mox_opal_taps_only_with_three_artifacts() {
    let mut state = game();
    let mox = permanent(&mut state, ALICE, "Mox Opal");
    permanent(&mut state, ALICE, "Tormod's Crypt");
    assert!(activate_mana_ability(&mut state, ALICE, mox, MOX_BLUE_ABILITY).is_err());

    permanent(&mut state, ALICE, "Welding Jar");
    activate_mana_ability(&mut state, ALICE, mox, MOX_BLUE_ABILITY).unwrap();

    let pool = &state.get_player(ALICE).unwrap().mana_pool;
    assert_eq!(pool.available(ManaType::Blue), 1);
}

#[test]
fn mox_opal_is_listed_only_with_metalcraft() {
    let mut state = game();
    let mox = permanent(&mut state, ALICE, "Mox Opal");
    let listed = |state: &GameState| {
        for_player(state, ALICE).iter().any(|action| {
            matches!(action, LegalAction::ActivateManaAbility { object_id, .. } if *object_id == mox)
        })
    };
    assert!(!listed(&state));
    permanent(&mut state, ALICE, "Tormod's Crypt");
    permanent(&mut state, ALICE, "Welding Jar");
    assert!(listed(&state));
}

#[test]
fn pithing_needle_stops_activated_abilities_of_the_named_card_but_not_mana_abilities() {
    let mut state = game();
    let needle = in_hand(&mut state, ALICE, "Pithing Needle");
    let crypt = permanent(&mut state, BOB, "Tormod's Crypt");
    let mox = permanent(&mut state, BOB, "Mox Opal");
    permanent(&mut state, BOB, "Welding Jar");
    add_mana(&mut state, ALICE, ManaType::Colorless, 1);

    cast(&mut state, ALICE, needle, vec![]).unwrap();
    resolve(&mut state);
    choose(&mut state, ALICE, "Tormod's Crypt");
    assert!(is_on_battlefield(&state, needle));

    state.priority_index = 1;
    assert_illegal(
        activate_ability(
            &mut state,
            BOB,
            crypt,
            FIRST_ABILITY,
            vec![player(ALICE)],
            &[],
        ),
        ACTIVATED_ABILITIES_CANT_BE_ACTIVATED,
    );
    activate_mana_ability(&mut state, BOB, mox, MOX_BLUE_ABILITY).unwrap();
}

// CR 601.2h: a spell cast with no mana spent is countered.
#[test]
fn vexing_bauble_counters_spells_cast_without_mana() {
    let mut state = game();
    permanent(&mut state, BOB, "Vexing Bauble");
    let crypt = in_hand(&mut state, ALICE, "Tormod's Crypt");
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, crypt, vec![]).unwrap();
    resolve_all(&mut state);
    cast(&mut state, ALICE, bolt, vec![player(BOB)]).unwrap();
    resolve_all(&mut state);

    assert!(graveyard(&state, ALICE).contains(&crypt));
    assert_eq!(life(&state, BOB), life(&game(), BOB) - BOLT_DAMAGE);
}

#[test]
fn vexing_bauble_draws_a_card() {
    let mut state = game();
    let bauble = permanent(&mut state, ALICE, "Vexing Bauble");
    in_library(&mut state, ALICE, &["Island"]);
    add_mana(&mut state, ALICE, ManaType::Colorless, 1);

    activate_ability(
        &mut state,
        ALICE,
        bauble,
        FIRST_ABILITY,
        vec![],
        &[paid(ManaType::Colorless, 1)],
    )
    .unwrap();
    resolve(&mut state);

    assert_eq!(hand(&state, ALICE).len(), 1);
}

// CR 106.12b: a land that would make two or more mana makes one {C}.
#[test]
fn damping_sphere_turns_big_land_mana_into_one_colorless() {
    let mut state = game();
    permanent(&mut state, BOB, "Damping Sphere");
    let tower = permanent(&mut state, ALICE, "Urza's Tower");
    permanent(&mut state, ALICE, "Urza's Mine");
    permanent(&mut state, ALICE, "Urza's Power Plant");

    activate_mana_ability(&mut state, ALICE, tower, FIRST_ABILITY).unwrap();

    let pool = &state.get_player(ALICE).unwrap().mana_pool;
    assert_eq!(pool.available(ManaType::Colorless), 1);
}

// CR 601.2f: the tax counts the other spells the caster cast this turn.
#[test]
fn damping_sphere_taxes_each_spell_after_the_first() {
    let mut state = game();
    permanent(&mut state, BOB, "Damping Sphere");
    let first = in_hand(&mut state, ALICE, "Tormod's Crypt");
    let second = in_hand(&mut state, ALICE, "Welding Jar");

    cast(&mut state, ALICE, first, vec![]).unwrap();
    resolve_all(&mut state);
    assert!(cast(&mut state, ALICE, second, vec![]).is_err());

    add_mana(&mut state, ALICE, ManaType::Colorless, 1);
    cast(&mut state, ALICE, second, vec![]).unwrap();
    resolve_all(&mut state);
    assert!(is_on_battlefield(&state, second));
}
