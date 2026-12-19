use super::legal_sets::{check_actions, check_state, Mismatch, Tally};
use crate::cards::card_by_name;
use crate::engine::actions::tests_support::{
    creature, in_hand, land, main_phase_game, on_battlefield, ALICE, BOB,
};
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::game::card::{CardDefinition, ObjectId};
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

const BESTOW_CARD: &str = "Detective's Phoenix";
/// Two cards with a total mana value of 6, which the bestow cost exiles.
const EVIDENCE_SIX: [&str; 2] = ["Seasoned Pyromancer", "Seasoned Pyromancer"];
const CREATURES: u64 = 2;

fn card(name: &str) -> CardDefinition {
    card_by_name(name).unwrap().clone()
}

struct Bestow {
    state: GameState,
    phoenix: ObjectId,
    land: ObjectId,
    mine: ObjectId,
}

/// Alice's main phase with the bestow card in her graveyard, the cards
/// its cost exiles, a creature on each side and a land. She has no mana.
fn bestow_from_the_graveyard() -> Bestow {
    let mut state = main_phase_game();
    let phoenix = in_hand(&mut state, ALICE, card(BESTOW_CARD));
    state.move_object(phoenix, ZoneType::Graveyard);
    for name in EVIDENCE_SIX {
        let evidence = in_hand(&mut state, ALICE, card(name));
        state.move_object(evidence, ZoneType::Graveyard);
    }
    let mine = on_battlefield(&mut state, ALICE, creature(2, 2));
    on_battlefield(&mut state, BOB, creature(2, 2));
    let land = on_battlefield(&mut state, ALICE, land());
    Bestow {
        state,
        phoenix,
        land,
        mine,
    }
}

#[test]
fn the_check_casts_the_card_with_bestow_at_each_listed_target() {
    let Bestow { state, .. } = bestow_from_the_graveyard();
    let mut tally = Tally::default();

    let found = check_state(&state, &mut tally);

    assert_eq!(found, vec![]);
    assert_eq!(tally.bestow_casts, 1);
    assert_eq!(tally.listed_targets, CREATURES);
    assert!(tally.unlisted_targets > 0);
    assert_eq!(tally.unsettled, 0, "each listed target was cast at");
}

/// The engine's actions for Alice, with the bestow targets changed.
fn with_bestow_targets(
    state: &GameState,
    phoenix: ObjectId,
    change: impl Fn(&mut Vec<SpellTarget>),
) -> Vec<LegalAction> {
    let mut actions = for_player(state, ALICE);
    for action in &mut actions {
        if let LegalAction::CastSpell {
            object_id,
            bestow_target: Some(requirement),
            ..
        } = action
        {
            assert_eq!(*object_id, phoenix);
            change(&mut requirement.legal_targets);
        }
    }
    actions
}

#[test]
fn the_check_reports_a_listed_bestow_target_that_the_cast_refuses() {
    let Bestow {
        state,
        phoenix,
        land,
        ..
    } = bestow_from_the_graveyard();
    let actions = with_bestow_targets(&state, phoenix, |targets| {
        targets.push(SpellTarget::Object(land));
    });

    let found = check_actions(&state, ALICE, &actions, &mut Tally::default());

    let mismatches: Vec<Mismatch> = found.iter().map(|found| found.mismatch).collect();
    assert_eq!(mismatches, vec![Mismatch::ListedTargetRefused], "{found:?}");
}

#[test]
fn the_check_reports_a_creature_that_is_missing_from_the_bestow_targets() {
    let Bestow {
        state,
        phoenix,
        mine,
        ..
    } = bestow_from_the_graveyard();
    let actions = with_bestow_targets(&state, phoenix, |targets| {
        targets.retain(|target| *target != SpellTarget::Object(mine));
    });

    let found = check_actions(&state, ALICE, &actions, &mut Tally::default());

    let mismatches: Vec<Mismatch> = found.iter().map(|found| found.mismatch).collect();
    assert_eq!(
        mismatches,
        vec![Mismatch::UnlistedTargetAccepted],
        "{found:?}"
    );
}

#[test]
fn the_check_reports_a_bestow_target_of_a_card_that_cannot_be_bestowed() {
    let Bestow { state, phoenix, .. } = bestow_from_the_graveyard();
    let mut without_evidence = state.clone();
    let graveyard = &mut without_evidence
        .player_zones
        .get_mut(ALICE)
        .unwrap()
        .graveyard;
    graveyard.retain(|card| *card == phoenix);
    let actions = for_player(&state, ALICE);

    let found = check_actions(&without_evidence, ALICE, &actions, &mut Tally::default());

    let mismatches: Vec<Mismatch> = found.iter().map(|found| found.mismatch).collect();
    assert_eq!(
        mismatches,
        vec![Mismatch::ListedBestowUnavailable],
        "{found:?}"
    );
}
