//! CR 702.49a with CR 616.1: a ninjutsu card whose entry waits on a
//! replacement choice.

use super::tests_affinity_support::{is_on_battlefield, paid, resolve_all};
use super::tests_support::{add_mana, answer, attack_bob, game, in_hand, permanent, ALICE, BOB};
use crate::engine::actions::activate_ability;
use crate::engine::actions::combat::declare_blockers;
use crate::game::card::ObjectId;
use crate::game::mana::ManaType;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::tests_helper::add_redirect;
use crate::game::state::{AnswerContinuation, DecisionAnswer, GameState};
use crate::game::zone::ZoneType;

const NINJUTSU: usize = 0;
const FIRST_ATTACKER: u32 = 0;
const FIRST_OPTION: u32 = 0;

/// Kaito's ninjutsu ability is on the stack, and two effects replace an
/// entry to the battlefield and name different zones.
fn ninjutsu_on_the_stack() -> (GameState, ObjectId) {
    let mut state = game();
    let kaito = in_hand(&mut state, ALICE, "Kaito, Bane of Nightmares");
    let bears = permanent(&mut state, ALICE, "Grizzly Bears");
    attack_bob(&mut state, &[bears]);
    state.phase = Phase::Combat(CombatStep::DeclareBlockers);
    declare_blockers(&mut state, BOB, vec![]).unwrap();
    add_mana(&mut state, ALICE, ManaType::Colorless, 1);
    add_mana(&mut state, ALICE, ManaType::Blue, 1);
    add_mana(&mut state, ALICE, ManaType::Black, 1);
    let payment = [
        paid(ManaType::Colorless, 1),
        paid(ManaType::Blue, 1),
        paid(ManaType::Black, 1),
    ];
    activate_ability(&mut state, ALICE, kaito, NINJUTSU, vec![], &payment).unwrap();
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Modes(vec![FIRST_ATTACKER]),
    );
    add_redirect(&mut state, BOB, ZoneType::Battlefield, ZoneType::Exile);
    add_redirect(&mut state, BOB, ZoneType::Battlefield, ZoneType::Graveyard);
    (state, kaito)
}

fn is_attacking(state: &GameState, object_id: ObjectId) -> bool {
    state.combat.as_ref().is_some_and(|combat| {
        combat
            .attackers
            .iter()
            .any(|attacker| attacker.object_id == object_id)
    })
}

fn remembers_an_attack_for(state: &GameState, object_id: ObjectId) -> bool {
    state
        .combat
        .as_ref()
        .is_some_and(|combat| combat.ninjutsu_targets.contains_key(&object_id))
}

#[test]
fn a_ninjutsu_card_that_waits_on_a_choice_is_asked_about_and_does_not_attack() {
    let (mut state, kaito) = ninjutsu_on_the_stack();

    resolve_all(&mut state);

    assert!(state.is_in_hand(ALICE, kaito));
    assert!(!is_attacking(&state, kaito));
    assert!(!remembers_an_attack_for(&state, kaito));
    let decision = state.pending_decision.as_ref().expect("a decision");
    assert_eq!(decision.player_id, ALICE);
    assert!(matches!(
        &decision.continuation.answer,
        AnswerContinuation::ZoneReplacement { change, .. } if change.object_id == kaito
    ));
}

#[test]
fn the_ninjutsu_card_goes_where_the_chosen_effect_puts_it() {
    let (mut state, kaito) = ninjutsu_on_the_stack();
    resolve_all(&mut state);

    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![FIRST_OPTION]));

    assert!(!is_on_battlefield(&state, kaito));
    assert!(!state.is_in_hand(ALICE, kaito));
    assert!(!is_attacking(&state, kaito));
}
