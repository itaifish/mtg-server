use super::tests_affinity_support::{is_on_battlefield, paid, resolve_all};
use super::tests_support::{
    add_mana, answer, attack_bob, game, graveyard, in_hand, permanent, ALICE, BOB,
};
use crate::engine::actions::activate_ability;
use crate::engine::actions::combat::declare_blockers;
use crate::game::mana::ManaType;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::DecisionAnswer;
use crate::game::zone::ZoneType;

const NINJUTSU: usize = 0;
const FIRST_ATTACKER: u32 = 0;

// CR 702.49a: "Put this card onto the battlefield from your hand". Kaito that
// leaves the hand while the ability waits stays where it went.
#[test]
fn ninjutsu_does_nothing_when_kaito_left_the_hand_in_response() {
    let mut state = game();
    let kaito = in_hand(&mut state, ALICE, "Kaito, Bane of Nightmares");
    let bears = permanent(&mut state, ALICE, "Grizzly Bears");
    permanent(&mut state, BOB, "Grizzly Bears");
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

    state.move_object(kaito, ZoneType::Graveyard);
    resolve_all(&mut state);

    assert!(!is_on_battlefield(&state, kaito));
    assert!(graveyard(&state, ALICE).contains(&kaito));
    assert!(!state.combat.as_ref().is_some_and(|combat| combat
        .attackers
        .iter()
        .any(|attacker| attacker.object_id == kaito)));
}
