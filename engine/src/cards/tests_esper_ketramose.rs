use super::tests_esper_support::{alice_has_priority, bob_has_priority, bobs_turn, cards_in_exile};
use super::tests_rakdos_support::settle;
use super::tests_support::{
    add_mana, answer, attack_bob, cast, custom_permanent, game, hand, in_graveyard, in_hand,
    in_library, life, object, permanent, player, resolve, ALICE, BOB,
};
use super::tests_toolbox_support::block;
use super::tokens;
use crate::engine::actions::combat::{declare_attackers, ATTACKER_CANT_ATTACK, BLOCKER_CANT_BLOCK};
use crate::engine::actions::tests_support::assert_illegal;
use crate::engine::actions::{activate_ability, cast_spell_with, check_state_and_triggers};
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::game::card::{CardDefinition, ObjectId};
use crate::game::casting::CastRequest;
use crate::game::keyword::Keyword;
use crate::game::mana::ManaType;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::{AttackTarget, AttackerInfo, DecisionAnswer, DecisionKind, GameState};
use crate::game::zone::ZoneType;

const KETRAMOSE: &str = "Ketramose, the New Dawn";
const BEARS: &str = "Grizzly Bears";
const ENDING: &str = "Prismatic Ending";
const STARTING_LIFE: i32 = 20;
const CLING_LIFE: i32 = 3;
const SIX_CARDS: usize = 6;
const SEVEN_CARDS: usize = 7;
const FROG_FLYING_ABILITY: usize = 1;
const ENDING_X: u32 = 1;
const ENDING_MANA: u32 = 2;

fn alice_has_ketramose(state: &mut GameState) -> ObjectId {
    in_library(state, ALICE, &["Plains", "Island"]);
    permanent(state, ALICE, KETRAMOSE)
}

fn legal_attackers(state: &GameState) -> Vec<ObjectId> {
    for_player(state, ALICE)
        .into_iter()
        .find_map(|action| match action {
            LegalAction::DeclareAttackers { attackers, .. } => Some(attackers),
            _ => None,
        })
        .unwrap_or_default()
}

fn attack_with(state: &mut GameState, attacker: ObjectId) -> Vec<AttackerInfo> {
    state.phase = Phase::Combat(CombatStep::DeclareAttackers);
    vec![AttackerInfo {
        object_id: attacker,
        target: AttackTarget::Player(BOB.into()),
    }]
}

fn exile_with_ending(state: &mut GameState, target: ObjectId) {
    let ending = in_hand(state, ALICE, ENDING);
    add_mana(state, ALICE, ManaType::White, ENDING_MANA);
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: ending,
            targets: Some(vec![object(target)]),
            x: Some(ENDING_X),
            ..Default::default()
        },
    )
    .unwrap();
    settle(state);
}

fn choose_option(state: &mut GameState, player_id: &str, label: &str) {
    let DecisionKind::ChooseMode { options, .. } = &state.pending_decision.as_ref().unwrap().kind
    else {
        panic!("expected a mode choice");
    };
    let index = options
        .iter()
        .position(|option| option == label)
        .unwrap_or_else(|| panic!("{label} is not one of {options:?}")) as u32;
    answer(state, player_id, DecisionAnswer::Modes(vec![index]));
}

#[test]
fn ketramose_has_menace_lifelink_and_indestructible() {
    let mut state = game();
    let ketramose = alice_has_ketramose(&mut state);

    let card = state.effective_card(ketramose).unwrap();
    for keyword in [Keyword::Menace, Keyword::Lifelink, Keyword::Indestructible] {
        assert!(card.has_keyword(&keyword), "{keyword:?}");
    }
    assert_eq!((card.power, card.toughness), (Some(4), Some(4)));
}

#[test]
fn ketramose_cannot_attack_with_six_cards_in_exile() {
    let mut state = game();
    let ketramose = alice_has_ketramose(&mut state);
    let bears = permanent(&mut state, ALICE, BEARS);
    cards_in_exile(&mut state, SIX_CARDS);

    let attackers = attack_with(&mut state, ketramose);

    assert_eq!(legal_attackers(&state), vec![bears]);
    assert_illegal(
        declare_attackers(&mut state, ALICE, attackers),
        ATTACKER_CANT_ATTACK,
    );
}

#[test]
fn ketramose_attacks_with_seven_cards_in_exile() {
    let mut state = game();
    let ketramose = alice_has_ketramose(&mut state);
    cards_in_exile(&mut state, SEVEN_CARDS);

    let attackers = attack_with(&mut state, ketramose);

    assert_eq!(legal_attackers(&state), vec![ketramose]);
    declare_attackers(&mut state, ALICE, attackers).unwrap();
}

#[test]
fn ketramose_cannot_block_with_six_cards_in_exile() {
    let mut state = game();
    let bears = permanent(&mut state, ALICE, BEARS);
    let ketramose = permanent(&mut state, BOB, KETRAMOSE);
    cards_in_exile(&mut state, SIX_CARDS);
    attack_bob(&mut state, &[bears]);

    let result = block(&mut state, BOB, ketramose, bears);

    assert_illegal(result, BLOCKER_CANT_BLOCK);
}

#[test]
fn ketramose_blocks_with_seven_cards_in_exile() {
    let mut state = game();
    let bears = permanent(&mut state, ALICE, BEARS);
    let ketramose = permanent(&mut state, BOB, KETRAMOSE);
    cards_in_exile(&mut state, SEVEN_CARDS);
    attack_bob(&mut state, &[bears]);

    block(&mut state, BOB, ketramose, bears).unwrap();
}

#[test]
fn ketramose_draws_when_a_permanent_is_exiled_during_your_turn() {
    let mut state = game();
    alice_has_ketramose(&mut state);
    let guide = permanent(&mut state, BOB, "Guide of Souls");

    exile_with_ending(&mut state, guide);

    assert!(state.exile.contains(&guide));
    assert_eq!(hand(&state, ALICE).len(), 1);
    assert_eq!(life(&state, ALICE), STARTING_LIFE - 1);
    assert_eq!(life(&state, BOB), STARTING_LIFE);
}

// CR 603.2c: the three cards are exiled as one cost, so the ability
// triggers once.
#[test]
fn ketramose_draws_once_for_three_cards_exiled_from_a_graveyard_together() {
    let mut state = game();
    alice_has_ketramose(&mut state);
    let frog = permanent(&mut state, ALICE, "Psychic Frog");
    let names = ["Island", "Swamp", "Counterspell"];
    for name in names {
        in_graveyard(&mut state, ALICE, name);
    }

    activate_ability(&mut state, ALICE, frog, FROG_FLYING_ABILITY, vec![], &[]).unwrap();
    for name in names {
        choose_option(&mut state, ALICE, name);
    }
    settle(&mut state);

    assert_eq!(state.exile.len(), names.len());
    assert_eq!(hand(&state, ALICE).len(), 1);
    assert_eq!(life(&state, ALICE), STARTING_LIFE - 1);
}

#[test]
fn ketramose_draws_for_a_card_exiled_from_an_opponents_graveyard() {
    let mut state = game();
    alice_has_ketramose(&mut state);
    let bears = in_graveyard(&mut state, BOB, BEARS);
    let cling = in_hand(&mut state, ALICE, "Cling to Dust");
    add_mana(&mut state, ALICE, ManaType::Black, 1);

    cast(&mut state, ALICE, cling, vec![object(bears)]).unwrap();
    settle(&mut state);

    assert!(state.exile.contains(&bears));
    assert_eq!(hand(&state, ALICE).len(), 1);
    assert_eq!(life(&state, ALICE), STARTING_LIFE + CLING_LIFE - 1);
}

#[test]
fn ketramose_does_not_draw_during_an_opponents_turn() {
    let mut state = game();
    in_library(&mut state, BOB, &["Plains", "Island"]);
    permanent(&mut state, BOB, KETRAMOSE);
    let guide = permanent(&mut state, BOB, "Guide of Souls");

    exile_with_ending(&mut state, guide);

    assert!(state.exile.contains(&guide));
    assert!(hand(&state, BOB).is_empty());
    assert_eq!(life(&state, BOB), STARTING_LIFE);
}

// CR 108.2b: a token is not a card.
#[test]
fn ketramose_does_not_draw_for_an_exiled_token() {
    let mut state = game();
    alice_has_ketramose(&mut state);
    let cat = custom_permanent(&mut state, BOB, CardDefinition::from(tokens::cat()));

    exile_with_ending(&mut state, cat);

    assert!(!state.battlefield.contains(&cat));
    assert!(hand(&state, ALICE).is_empty());
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
}

#[test]
fn ketramose_does_not_draw_for_a_spell_exiled_from_the_stack() {
    let mut state = game();
    alice_has_ketramose(&mut state);
    let bolt = in_hand(&mut state, BOB, "Lightning Bolt");
    let lies = in_hand(&mut state, ALICE, "No More Lies");
    add_mana(&mut state, BOB, ManaType::Red, 1);
    add_mana(&mut state, ALICE, ManaType::White, 1);
    add_mana(&mut state, ALICE, ManaType::Blue, 1);
    bob_has_priority(&mut state);
    cast(&mut state, BOB, bolt, vec![player(ALICE)]).unwrap();
    alice_has_priority(&mut state);

    cast(&mut state, ALICE, lies, vec![object(bolt)]).unwrap();
    settle(&mut state);

    assert!(state.exile.contains(&bolt));
    assert!(hand(&state, ALICE).is_empty());
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
}

#[test]
fn ketramose_does_not_draw_for_a_card_exiled_from_a_hand() {
    let mut state = game();
    alice_has_ketramose(&mut state);
    let silence = in_hand(&mut state, ALICE, "Silence");

    state.move_object(silence, ZoneType::Exile);
    check_state_and_triggers(&mut state);
    settle(&mut state);

    assert!(state.exile.contains(&silence));
    assert!(hand(&state, ALICE).is_empty());
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
}

// CR 603.6c, 603.10a: the exile from the battlefield is a
// leaves-the-battlefield event, so the ability looks back in time and
// triggers even though the creature returns in the same resolution.
#[test]
fn ketramose_draws_when_ephemerate_exiles_a_creature() {
    let mut state = game();
    alice_has_ketramose(&mut state);
    let bears = permanent(&mut state, ALICE, BEARS);
    let ephemerate = in_hand(&mut state, ALICE, "Ephemerate");
    add_mana(&mut state, ALICE, ManaType::White, 1);

    cast(&mut state, ALICE, ephemerate, vec![object(bears)]).unwrap();
    resolve(&mut state);
    settle(&mut state);

    assert!(state.battlefield.contains(&bears));
    assert_eq!(hand(&state, ALICE).len(), 1);
    assert_eq!(life(&state, ALICE), STARTING_LIFE - 1);
}

#[test]
fn ketramose_under_an_opponents_control_draws_on_that_players_turn() {
    let mut state = game();
    in_library(&mut state, BOB, &["Plains", "Island"]);
    permanent(&mut state, BOB, KETRAMOSE);
    let bears = in_graveyard(&mut state, ALICE, BEARS);
    bobs_turn(&mut state);

    state.move_object(bears, ZoneType::Exile);
    check_state_and_triggers(&mut state);
    settle(&mut state);

    assert_eq!(hand(&state, BOB).len(), 1);
    assert_eq!(life(&state, BOB), STARTING_LIFE - 1);
}
