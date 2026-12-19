use super::tests_affinity_support::choose;
use super::tests_grixis_support::{settle, ARCHON, BEARS, MASTODON, STARTING_LIFE};
use super::tests_support::{
    add_mana, attack_bob, cast, game, graveyard, hand, in_hand, in_library, life, object,
    permanent, player, ALICE, BOB,
};
use crate::engine::actions::legality::legal_targets_from;
use crate::game::card::ObjectId;
use crate::game::effect::target_requirements;
use crate::game::keyword::Keyword;
use crate::game::mana::ManaType;
use crate::game::stack::SpellTarget;
use crate::game::state::{DecisionKind, GameState};
use crate::game::zone::ZoneType;

const ARCHON_MANA: u32 = 8;
const ARCHON_LIFE: i32 = 3;
const ENTERS: usize = 0;
const TEFERI: &str = "Teferi, Time Raveler";

fn cast_archon(state: &mut GameState) -> ObjectId {
    let archon = in_hand(state, ALICE, ARCHON);
    add_mana(state, ALICE, ManaType::Black, ARCHON_MANA);
    cast(state, ALICE, archon, vec![]).unwrap();
    settle(state);
    archon
}

fn sacrifice_options(state: &GameState) -> Vec<SpellTarget> {
    match &state.pending_decision.as_ref().expect("a decision").kind {
        DecisionKind::ChooseObjects { legal, .. } => legal.clone(),
        other => panic!("expected a choice of a permanent, got {other:?}"),
    }
}

#[test]
fn archon_of_cruelty_is_a_six_six_flier_for_eight_mana() {
    let mut state = game();
    let archon = permanent(&mut state, ALICE, ARCHON);
    let card = state.effective_card(archon).unwrap();

    assert_eq!((card.power, card.toughness), (Some(6), Some(6)));
    assert!(state.has_effective_keyword(archon, &Keyword::Flying));
    let mana_cost = state.objects[&archon].definition.mana_cost.clone().unwrap();
    assert_eq!(mana_cost.mana_value(), ARCHON_MANA);
}

// CR 701.21a, 608.2c
#[test]
fn archon_entering_makes_the_opponent_sacrifice_discard_and_lose_three_while_you_draw_and_gain() {
    let mut state = game();
    let bears = permanent(&mut state, BOB, BEARS);
    let mastodon = permanent(&mut state, BOB, MASTODON);
    let discarded = in_hand(&mut state, BOB, "Swamp");
    let drawn = in_library(&mut state, ALICE, &["Island"])[0];

    let archon = cast_archon(&mut state);
    settle(&mut state);
    assert_eq!(
        sacrifice_options(&state),
        vec![object(bears), object(mastodon)]
    );
    assert_eq!(state.pending_decision.as_ref().unwrap().player_id, BOB);
    choose(&mut state, BOB, MASTODON);
    settle(&mut state);

    assert!(state.battlefield.contains(&archon));
    assert!(state.battlefield.contains(&bears));
    assert!(graveyard(&state, BOB).contains(&mastodon));
    assert!(graveyard(&state, BOB).contains(&discarded));
    assert_eq!(life(&state, BOB), STARTING_LIFE - ARCHON_LIFE);
    assert_eq!(life(&state, ALICE), STARTING_LIFE + ARCHON_LIFE);
    assert_eq!(hand(&state, ALICE), vec![drawn]);
}

#[test]
fn archon_attacking_drains_the_opponent_again() {
    let mut state = game();
    let archon = permanent(&mut state, ALICE, ARCHON);
    let bears = permanent(&mut state, BOB, BEARS);
    let drawn = in_library(&mut state, ALICE, &["Island"])[0];

    attack_bob(&mut state, &[archon]);
    settle(&mut state);

    assert!(graveyard(&state, BOB).contains(&bears));
    assert_eq!(life(&state, BOB), STARTING_LIFE - ARCHON_LIFE);
    assert_eq!(life(&state, ALICE), STARTING_LIFE + ARCHON_LIFE);
    assert_eq!(hand(&state, ALICE), vec![drawn]);
}

#[test]
fn the_opponent_may_sacrifice_a_planeswalker_to_archon() {
    let mut state = game();
    let bears = permanent(&mut state, BOB, BEARS);
    let teferi = permanent(&mut state, BOB, TEFERI);
    permanent(&mut state, BOB, "Island");

    cast_archon(&mut state);
    settle(&mut state);
    assert_eq!(
        sacrifice_options(&state),
        vec![object(bears), object(teferi)]
    );
    choose(&mut state, BOB, TEFERI);
    settle(&mut state);

    assert!(graveyard(&state, BOB).contains(&teferi));
    assert!(state.battlefield.contains(&bears));
}

// CR 608.2c: an opponent with no creature, planeswalker or card in hand
// still loses the life.
#[test]
fn archon_drains_an_opponent_who_has_nothing_to_sacrifice_or_discard() {
    let mut state = game();

    cast_archon(&mut state);
    settle(&mut state);

    assert!(state.pending_decision.is_none());
    assert_eq!(life(&state, BOB), STARTING_LIFE - ARCHON_LIFE);
    assert_eq!(life(&state, ALICE), STARTING_LIFE + ARCHON_LIFE);
}

// CR 115.1: "target opponent" never offers the controller.
#[test]
fn archon_targets_an_opponent_only() {
    let mut state = game();
    let archon = permanent(&mut state, ALICE, ARCHON);
    let ability = &state.objects[&archon].definition.abilities.triggered[&ZoneType::Battlefield]
        [ENTERS]
        .clone();
    let requirements = target_requirements(&ability.effect);

    assert_eq!(requirements.len(), 1);
    let legal = legal_targets_from(&state, ALICE, Some(archon), &requirements[0]);
    assert_eq!(legal, vec![player(BOB)]);
    assert!(!legal.contains(&SpellTarget::Player(ALICE.into())));
}
