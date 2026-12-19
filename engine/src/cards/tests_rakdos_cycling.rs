use super::tests_affinity_support::paid;
use super::tests_rakdos_support::settle;
use super::tests_support::{
    add_mana, attack_bob, game, graveyard, hand, in_hand, in_library, life, permanent, ALICE, BOB,
};
use crate::engine::actions::activate_ability;
use crate::engine::actions::combat::{declare_blockers, ATTACKER_HAS_LANDWALK, TOO_FEW_BLOCKERS};
use crate::engine::actions::tests_support::assert_illegal;
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::game::card::ObjectId;
use crate::game::mana::ManaType;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::{BlockerInfo, GameState};

const CYCLING: usize = 0;
const STARTING_LIFE: i32 = 20;

fn blocks(blockers: &[ObjectId], attacker: ObjectId) -> Vec<BlockerInfo> {
    blockers
        .iter()
        .map(|object_id| BlockerInfo {
            object_id: *object_id,
            blocking: attacker,
            removed: false,
        })
        .collect()
}

fn attack_and_wait_for_blocks(state: &mut GameState, attacker: ObjectId) {
    attack_bob(state, &[attacker]);
    state.phase = Phase::Combat(CombatStep::DeclareBlockers);
}

// CR 702.29a
#[test]
fn street_wraith_cycles_for_two_life() {
    let mut state = game();
    let wraith = in_hand(&mut state, ALICE, "Street Wraith");
    let top = in_library(&mut state, ALICE, &["Swamp"])[0];

    activate_ability(&mut state, ALICE, wraith, CYCLING, vec![], &[]).unwrap();
    assert_eq!(graveyard(&state, ALICE), vec![wraith]);
    assert_eq!(life(&state, ALICE), STARTING_LIFE - 2);
    settle(&mut state);

    assert_eq!(hand(&state, ALICE), vec![top]);
}

#[test]
fn cycling_is_a_legal_action_only_from_the_hand() {
    let mut state = game();
    let in_play = permanent(&mut state, ALICE, "Street Wraith");
    let held = in_hand(&mut state, ALICE, "Street Wraith");

    let cyclers: Vec<ObjectId> = for_player(&state, ALICE)
        .into_iter()
        .filter_map(|action| match action {
            LegalAction::ActivateAbility { object_id, .. } => Some(object_id),
            _ => None,
        })
        .collect();

    assert_eq!(cyclers, vec![held]);
    assert!(activate_ability(&mut state, ALICE, in_play, CYCLING, vec![], &[]).is_err());
}

// CR 702.14c
#[test]
fn street_wraith_cannot_be_blocked_by_a_player_who_controls_a_swamp() {
    let mut state = game();
    let wraith = permanent(&mut state, ALICE, "Street Wraith");
    let bears = permanent(&mut state, BOB, "Grizzly Bears");
    permanent(&mut state, BOB, "Blood Crypt");

    attack_and_wait_for_blocks(&mut state, wraith);

    assert_illegal(
        declare_blockers(&mut state, BOB, blocks(&[bears], wraith)),
        ATTACKER_HAS_LANDWALK,
    );
}

#[test]
fn street_wraith_can_be_blocked_by_a_player_with_no_swamp() {
    let mut state = game();
    let wraith = permanent(&mut state, ALICE, "Street Wraith");
    let bears = permanent(&mut state, BOB, "Grizzly Bears");
    permanent(&mut state, BOB, "Plains");
    permanent(&mut state, ALICE, "Swamp");

    attack_and_wait_for_blocks(&mut state, wraith);

    declare_blockers(&mut state, BOB, blocks(&[bears], wraith)).unwrap();
}

// CR 509.1b
#[test]
fn troll_of_khazad_dum_cannot_be_blocked_by_two_creatures() {
    let mut state = game();
    let troll = permanent(&mut state, ALICE, "Troll of Khazad-dûm");
    let first = permanent(&mut state, BOB, "Grizzly Bears");
    let second = permanent(&mut state, BOB, "Grizzly Bears");

    attack_and_wait_for_blocks(&mut state, troll);

    assert_illegal(
        declare_blockers(&mut state, BOB, blocks(&[first, second], troll)),
        TOO_FEW_BLOCKERS,
    );
}

#[test]
fn troll_of_khazad_dum_can_be_blocked_by_three_creatures() {
    let mut state = game();
    let troll = permanent(&mut state, ALICE, "Troll of Khazad-dûm");
    let blockers: Vec<ObjectId> = (0..3)
        .map(|_| permanent(&mut state, BOB, "Grizzly Bears"))
        .collect();

    attack_and_wait_for_blocks(&mut state, troll);

    declare_blockers(&mut state, BOB, blocks(&blockers, troll)).unwrap();
}

// CR 702.29e: a Blood Crypt is a Swamp card.
#[test]
fn troll_of_khazad_dum_swampcycles_for_a_swamp_card() {
    let mut state = game();
    let troll = in_hand(&mut state, ALICE, "Troll of Khazad-dûm");
    let found = in_library(&mut state, ALICE, &["Plains", "Blood Crypt", "Island"])[1];
    add_mana(&mut state, ALICE, ManaType::Black, 1);

    let payment = [paid(ManaType::Black, 1)];
    activate_ability(&mut state, ALICE, troll, CYCLING, vec![], &payment).unwrap();
    assert_eq!(graveyard(&state, ALICE), vec![troll]);
    settle(&mut state);

    assert_eq!(hand(&state, ALICE), vec![found]);
}
