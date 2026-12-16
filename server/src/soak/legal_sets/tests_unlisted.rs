use super::{check_actions, Mismatch, Tally};
use crate::engine::actions::tests_support::{
    chosen, free_spell, in_hand, main_phase_game, registered, ALICE,
};
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::game::card::{CardType, ObjectId};
use crate::game::effect::{Effect, TargetKind};
use crate::game::state::GameState;

const FORCE: &str = "Force of Vigor";
/// On the caster's turn a spell with a pitch cost such as Force of Vigor
/// has only its mana cost.
const ONE_WAY: u64 = 1;

fn is_cast_of(action: &LegalAction, spell: ObjectId) -> bool {
    matches!(action, LegalAction::CastSpell { object_id, .. } if *object_id == spell)
}

fn mismatches(state: &GameState, actions: &[LegalAction], tally: &mut Tally) -> Vec<Mismatch> {
    check_actions(state, ALICE, actions, tally)
        .into_iter()
        .map(|found| found.mismatch)
        .collect()
}

#[test]
fn force_of_vigor_with_nothing_to_target_is_listed_and_checked() {
    let mut state = main_phase_game();
    let force = in_hand(&mut state, ALICE, registered(FORCE));
    let actions = for_player(&state, ALICE);
    let mut tally = Tally::default();

    assert!(actions.iter().any(|action| is_cast_of(action, force)));
    assert_eq!(mismatches(&state, &actions, &mut tally), vec![]);
    assert_eq!(tally.unlisted_spells, 0);
    assert_eq!(tally.target_counts, ONE_WAY);
}

#[test]
fn an_unlisted_spell_that_takes_no_target_is_reported() {
    let mut state = main_phase_game();
    let force = in_hand(&mut state, ALICE, registered(FORCE));
    let actions: Vec<LegalAction> = for_player(&state, ALICE)
        .into_iter()
        .filter(|action| !is_cast_of(action, force))
        .collect();
    let mut tally = Tally::default();

    let found = mismatches(&state, &actions, &mut tally);

    assert!(
        found.contains(&Mismatch::UnlistedSpellAccepted),
        "{found:?}"
    );
    assert_eq!(tally.unlisted_spells, ONE_WAY);
}

#[test]
fn an_unlisted_spell_with_no_legal_target_it_needs_is_not_reported() {
    let mut state = main_phase_game();
    let destroy_artifact = Effect::Destroy {
        target: chosen(0, TargetKind::Artifact),
    };
    let spell = in_hand(
        &mut state,
        ALICE,
        free_spell(CardType::Sorcery, destroy_artifact),
    );
    let actions = for_player(&state, ALICE);
    let mut tally = Tally::default();

    assert!(!actions.iter().any(|action| is_cast_of(action, spell)));
    assert_eq!(mismatches(&state, &actions, &mut tally), vec![]);
    assert_eq!(tally.unlisted_spells, ONE_WAY);
}
