use super::tests_spells::paid_with;
use super::tests_support::{
    add_mana, answer, cast, game, graveyard, in_graveyard, in_hand, object, permanent, player,
    resolve, ALICE, BOB,
};
use crate::engine::actions::combat::{declare_attackers, CREATURES_CANT_ATTACK};
use crate::engine::actions::legality::ILLEGAL_TARGET;
use crate::engine::actions::tests_support::assert_illegal;
use crate::engine::actions::{cast_spell_with, pass_priority, ActionError};
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::continuous::{CANT_CAST_SPELLS, SPELL_LIMIT_REACHED};
use crate::game::mana::ManaType;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::{AttackTarget, AttackerInfo, DecisionAnswer, DecisionKind, GameState};

fn cast_rest_in_peace(state: &mut GameState) -> ObjectId {
    let rest = in_hand(state, ALICE, "Rest in Peace");
    add_mana(state, ALICE, ManaType::White, 2);
    cast(state, ALICE, rest, vec![]).unwrap();
    resolve(state);
    rest
}

#[test]
fn rest_in_peace_exiles_all_graveyards_when_it_enters() {
    let mut state = game();
    let hers = in_graveyard(&mut state, ALICE, "Plains");
    let his = in_graveyard(&mut state, BOB, "Forest");

    cast_rest_in_peace(&mut state);
    resolve(&mut state);

    assert!(state.exile.contains(&hers) && state.exile.contains(&his));
}

#[test]
fn rest_in_peace_exiles_a_card_that_would_go_to_a_graveyard() {
    let mut state = game();
    cast_rest_in_peace(&mut state);
    resolve(&mut state);
    let lions = permanent(&mut state, BOB, "Savannah Lions");
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, bolt, vec![object(lions)]).unwrap();
    resolve(&mut state);

    assert!(state.exile.contains(&lions));
    assert!(state.exile.contains(&bolt));
    assert!(graveyard(&state, ALICE).is_empty() && graveyard(&state, BOB).is_empty());
}

#[test]
fn celestial_purge_exiles_a_red_permanent_and_cannot_target_a_white_one() {
    let mut state = game();
    let moon = permanent(&mut state, BOB, "Blood Moon");
    let lions = permanent(&mut state, BOB, "Savannah Lions");
    let purge = in_hand(&mut state, ALICE, "Celestial Purge");
    add_mana(&mut state, ALICE, ManaType::White, 2);

    assert_illegal(
        cast(&mut state, ALICE, purge, vec![object(lions)]),
        ILLEGAL_TARGET,
    );
    cast(&mut state, ALICE, purge, vec![object(moon)]).unwrap();
    resolve(&mut state);

    assert!(state.exile.contains(&moon));
}

fn cast_prismatic_ending(state: &mut GameState, for_x: &[ManaType], target: ObjectId) {
    let ending = in_hand(state, ALICE, "Prismatic Ending");
    add_mana(state, ALICE, ManaType::White, 1);
    for mana_type in for_x {
        add_mana(state, ALICE, *mana_type, 1);
    }
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: ending,
            payment: (!for_x.is_empty())
                .then(|| vec![paid_with(for_x), paid_with(&[ManaType::White])]),
            targets: Some(vec![object(target)]),
            x: Some(for_x.len() as u32),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(state);
}

#[test]
fn prismatic_ending_exiles_a_permanent_with_mana_value_up_to_the_colors_spent() {
    let mut state = game();
    let bears = permanent(&mut state, BOB, "Grizzly Bears");

    cast_prismatic_ending(&mut state, &[ManaType::Red], bears);

    assert!(state.exile.contains(&bears));
}

#[test]
fn prismatic_ending_with_one_color_leaves_a_two_mana_permanent() {
    let mut state = game();
    let bears = permanent(&mut state, BOB, "Grizzly Bears");

    cast_prismatic_ending(&mut state, &[], bears);

    assert!(state.battlefield.contains(&bears));
}

fn cast_orims_chant(state: &mut GameState, kicked: bool) {
    let chant = in_hand(state, ALICE, "Orim's Chant");
    add_mana(state, ALICE, ManaType::White, 2);
    cast(state, ALICE, chant, vec![player(BOB)]).unwrap();
    let decision = state.pending_decision.as_ref().unwrap();
    assert!(matches!(
        decision.kind,
        DecisionKind::ChooseMode { min: 0, max: 1, .. }
    ));
    let kicker = if kicked { vec![0] } else { vec![] };
    answer(state, ALICE, DecisionAnswer::Modes(kicker));
    resolve(state);
}

fn alice_attacks_with(state: &mut GameState, attacker: ObjectId) -> Result<(), ActionError> {
    state.phase = Phase::Combat(CombatStep::DeclareAttackers);
    let attackers = vec![AttackerInfo {
        object_id: attacker,
        target: AttackTarget::Player(BOB.into()),
    }];
    declare_attackers(state, ALICE, attackers)
}

#[test]
fn orims_chant_stops_the_target_player_from_casting_spells_this_turn() {
    let mut state = game();
    let lions = permanent(&mut state, ALICE, "Savannah Lions");
    cast_orims_chant(&mut state, false);
    assert_eq!(
        state
            .get_player(ALICE)
            .unwrap()
            .mana_pool
            .available(ManaType::White),
        1
    );

    let bolt = in_hand(&mut state, BOB, "Lightning Bolt");
    add_mana(&mut state, BOB, ManaType::Red, 1);
    pass_priority(&mut state, ALICE).unwrap();
    assert_illegal(
        cast(&mut state, BOB, bolt, vec![player(ALICE)]),
        CANT_CAST_SPELLS,
    );

    pass_priority(&mut state, BOB).unwrap();
    alice_attacks_with(&mut state, lions).unwrap();
}

#[test]
fn a_kicked_orims_chant_also_stops_creatures_from_attacking() {
    let mut state = game();
    let lions = permanent(&mut state, ALICE, "Savannah Lions");
    cast_orims_chant(&mut state, true);
    assert!(state.get_player(ALICE).unwrap().mana_pool.is_empty());

    assert_illegal(alice_attacks_with(&mut state, lions), CREATURES_CANT_ATTACK);
}

#[test]
fn high_noon_lets_each_player_cast_one_spell_each_turn() {
    let mut state = game();
    permanent(&mut state, BOB, "High Noon");
    let first = in_hand(&mut state, ALICE, "Lightning Bolt");
    let second = in_hand(&mut state, ALICE, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Red, 2);

    cast(&mut state, ALICE, first, vec![player(BOB)]).unwrap();

    assert_illegal(
        cast(&mut state, ALICE, second, vec![player(BOB)]),
        SPELL_LIMIT_REACHED,
    );
}

#[test]
fn torpor_orb_stops_a_creature_that_enters_from_causing_triggers() {
    for with_orb in [false, true] {
        let mut state = game();
        permanent(&mut state, ALICE, "Soul Warden");
        if with_orb {
            permanent(&mut state, BOB, "Torpor Orb");
        }
        let lions = in_hand(&mut state, ALICE, "Savannah Lions");
        add_mana(&mut state, ALICE, ManaType::White, 1);

        cast(&mut state, ALICE, lions, vec![]).unwrap();
        resolve(&mut state);

        assert!(state.battlefield.contains(&lions));
        assert_eq!(state.stack.is_empty(), with_orb, "with_orb: {with_orb}");
    }
}

#[test]
fn a_game_saved_while_its_caster_chooses_a_mode_resumes_the_cast() {
    let mut state = game();
    let moon = permanent(&mut state, BOB, "Blood Moon");
    let charm = in_hand(&mut state, ALICE, "Thraben Charm");
    add_mana(&mut state, ALICE, ManaType::White, 2);
    cast(&mut state, ALICE, charm, vec![]).unwrap();

    let saved = serde_json::to_string(&state).unwrap();
    let mut state: GameState = serde_json::from_str(&saved).unwrap();
    // CR 700.2a: with no creature to target, the enchantment mode is the
    // first one offered.
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![0]));
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(moon)]),
    );
    resolve(&mut state);

    assert_eq!(graveyard(&state, BOB), [moon]);
}
