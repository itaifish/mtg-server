use super::tests_affinity_support::{is_on_battlefield, paid, resolve_all};
use super::tests_rakdos_support::settle;
use super::tests_support::{
    add_mana, answer, attack_bob, game, hand, in_hand, in_library, object, permanent, resolve,
    ALICE, BOB,
};
use crate::engine::actions::activate_ability;
use crate::engine::actions::combat::declare_blockers;
use crate::game::card::{CardType, ObjectId};
use crate::game::counter::CounterType;
use crate::game::keyword::Keyword;
use crate::game::mana::ManaType;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::{DecisionAnswer, GameState};

const NINJUTSU: usize = 0;
const KAITO_PLUS_ONE: usize = 0;
const KAITO_ZERO: usize = 1;
const KAITO_MINUS_TWO: usize = 2;

fn cast_kaito(state: &mut GameState) -> ObjectId {
    let kaito = in_hand(state, ALICE, "Kaito, Bane of Nightmares");
    add_mana(state, ALICE, ManaType::Black, 2);
    add_mana(state, ALICE, ManaType::Blue, 2);
    super::tests_support::cast(state, ALICE, kaito, vec![]).unwrap();
    resolve(state);
    kaito
}

fn ninjutsu_payment() -> Vec<crate::game::mana::SymbolPayment> {
    vec![
        paid(ManaType::Colorless, 1),
        paid(ManaType::Blue, 1),
        paid(ManaType::Black, 1),
    ]
}

// CR 702.49
#[test]
fn ninjutsu_returns_an_unblocked_attacker_and_puts_kaito_into_combat() {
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

    activate_ability(
        &mut state,
        ALICE,
        kaito,
        NINJUTSU,
        vec![],
        &ninjutsu_payment(),
    )
    .unwrap();
    assert_eq!(
        state.pending_decision.as_ref().unwrap().player_id,
        ALICE,
        "the returned attacker is a choice"
    );
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![0]));
    resolve_all(&mut state);

    assert!(is_on_battlefield(&state, kaito));
    assert!(state.objects[&kaito].tapped);
    assert_eq!(hand(&state, ALICE), vec![bears]);
    let combat = state.combat.as_ref().unwrap();
    assert!(combat
        .attackers
        .iter()
        .any(|attacker| attacker.object_id == kaito));
    assert!(!combat
        .attackers
        .iter()
        .any(|attacker| attacker.object_id == bears));
}

#[test]
fn ninjutsu_cannot_be_used_without_an_unblocked_attacker() {
    let mut state = game();
    let kaito = in_hand(&mut state, ALICE, "Kaito, Bane of Nightmares");
    let bears = permanent(&mut state, ALICE, "Grizzly Bears");
    let blocker = permanent(&mut state, BOB, "Grizzly Bears");
    attack_bob(&mut state, &[bears]);
    state.phase = Phase::Combat(CombatStep::DeclareBlockers);
    declare_blockers(
        &mut state,
        BOB,
        vec![crate::game::state::BlockerInfo {
            object_id: blocker,
            blocking: bears,
            removed: false,
        }],
    )
    .unwrap();
    add_mana(&mut state, ALICE, ManaType::Colorless, 1);
    add_mana(&mut state, ALICE, ManaType::Blue, 1);
    add_mana(&mut state, ALICE, ManaType::Black, 1);

    assert!(activate_ability(
        &mut state,
        ALICE,
        kaito,
        NINJUTSU,
        vec![],
        &ninjutsu_payment()
    )
    .is_err());
}

#[test]
fn kaito_is_a_hexproof_ninja_creature_during_his_controllers_turn() {
    let mut state = game();
    let kaito = cast_kaito(&mut state);

    let card = state.effective_card(kaito).unwrap();
    assert!(card.card_types.contains(&CardType::Planeswalker));
    assert!(card.card_types.contains(&CardType::Creature));
    assert!(card.subtypes.contains(&"Ninja".to_string()));
    assert_eq!((card.power, card.toughness), (Some(3), Some(4)));
    assert!(card.has_keyword(&Keyword::Hexproof));

    state.objects.get_mut(&kaito).unwrap().remove_loyalty(4);
    let card = state.effective_card(kaito).unwrap();
    assert!(!card.card_types.contains(&CardType::Creature));
}

#[test]
fn kaito_is_not_a_creature_during_an_opponents_turn() {
    let mut state = game();
    let kaito = cast_kaito(&mut state);
    state.active_player_index = 1;

    let card = state.effective_card(kaito).unwrap();
    assert!(!card.card_types.contains(&CardType::Creature));
}

#[test]
fn kaito_plus_one_gives_an_emblem_that_pumps_ninjas() {
    let mut state = game();
    let kaito = cast_kaito(&mut state);

    activate_ability(&mut state, ALICE, kaito, KAITO_PLUS_ONE, vec![], &[]).unwrap();
    resolve(&mut state);

    let emblem = state
        .command
        .iter()
        .copied()
        .find(|id| state.objects[id].definition.name == "Emblem")
        .expect("an emblem in the command zone");
    assert_eq!(state.objects[&emblem].controller(), ALICE);
    let card = state.effective_card(kaito).unwrap();
    assert_eq!((card.power, card.toughness), (Some(4), Some(5)));
}

#[test]
fn kaito_zero_surveils_and_draws_for_an_opponent_who_lost_life() {
    let mut state = game();
    let kaito = cast_kaito(&mut state);
    in_library(&mut state, ALICE, &["Swamp"; 3]);
    state.lose_life(BOB, 3);
    assert_eq!(state.opponents_who_lost_life_this_turn(ALICE), 1);

    activate_ability(&mut state, ALICE, kaito, KAITO_ZERO, vec![], &[]).unwrap();
    settle(&mut state);

    assert_eq!(hand(&state, ALICE).len(), 1);
    assert_eq!(state.player_zones[ALICE].graveyard.len(), 2);
}

#[test]
fn kaito_zero_draws_nothing_when_no_opponent_lost_life() {
    let mut state = game();
    let kaito = cast_kaito(&mut state);
    in_library(&mut state, ALICE, &["Swamp", "Lightning Bolt"]);

    activate_ability(&mut state, ALICE, kaito, KAITO_ZERO, vec![], &[]).unwrap();
    settle(&mut state);

    assert!(hand(&state, ALICE).is_empty());
}

// CR 122.1d: each untap removes one stun counter instead.
#[test]
fn kaito_minus_two_taps_and_puts_two_stun_counters_on_a_creature() {
    let mut state = game();
    let kaito = cast_kaito(&mut state);
    let bears = permanent(&mut state, BOB, "Grizzly Bears");

    activate_ability(
        &mut state,
        ALICE,
        kaito,
        KAITO_MINUS_TWO,
        vec![object(bears)],
        &[],
    )
    .unwrap();
    resolve(&mut state);

    assert!(state.objects[&bears].tapped);
    assert_eq!(state.objects[&bears].counter_count(&CounterType::Stun), 2);
    state.untap_permanent(bears);
    assert!(state.objects[&bears].tapped);
    assert_eq!(state.objects[&bears].counter_count(&CounterType::Stun), 1);
    state.untap_permanent(bears);
    assert!(state.objects[&bears].tapped);
    assert_eq!(state.objects[&bears].counter_count(&CounterType::Stun), 0);
    state.untap_permanent(bears);
    assert!(!state.objects[&bears].tapped);
}

#[test]
fn kaito_ninjutsu_is_not_offered_outside_combat() {
    let mut state = game();
    let kaito = in_hand(&mut state, ALICE, "Kaito, Bane of Nightmares");
    add_mana(&mut state, ALICE, ManaType::Colorless, 1);
    add_mana(&mut state, ALICE, ManaType::Blue, 1);
    add_mana(&mut state, ALICE, ManaType::Black, 1);

    let actions = crate::engine::legal_actions::for_player(&state, ALICE);
    assert!(!actions.iter().any(|action| matches!(
        action,
        crate::engine::legal_actions::LegalAction::ActivateAbility { object_id, ability_index, .. } if *object_id == kaito && *ability_index == NINJUTSU
    )));
}
