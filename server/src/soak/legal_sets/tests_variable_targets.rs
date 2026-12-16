use super::super::{check_actions, Tally};
use crate::engine::actions::tests_support::{main_phase_game, on_battlefield, registered, ALICE};
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::game::card::ObjectId;
use crate::game::state::GameState;

const RAL: &str = "Ral, Monsoon Mage";
const RAL_LOYALTY: u32 = 2;

/// Ral, Leyline Prodigy on Alice's battlefield with loyalty for its -2,
/// which deals 2 damage divided among one or two targets.
fn leyline_prodigy(state: &mut GameState) -> ObjectId {
    let ral = on_battlefield(state, ALICE, registered(RAL));
    let card = state.objects.get_mut(&ral).unwrap();
    card.transform();
    card.loyalty_counters = RAL_LOYALTY;
    ral
}

#[test]
fn every_listed_target_of_ral_minus_two_is_settled() {
    let mut state = main_phase_game();
    let ral = leyline_prodigy(&mut state);
    let actions: Vec<LegalAction> = for_player(&state, ALICE)
        .into_iter()
        .filter(|action| {
            matches!(
                action,
                LegalAction::ActivateAbility { object_id, target_requirements, .. }
                    if *object_id == ral && target_requirements.len() > 1
            )
        })
        .collect();
    assert_eq!(actions.len(), 1);
    let mut tally = Tally::default();

    let found = check_actions(&state, ALICE, &actions, &mut tally);

    assert_eq!(found, vec![]);
    assert!(tally.listed_targets > 0);
    assert_eq!(tally.unsettled, 0);
    assert_eq!(tally.unsettled_unlisted, 0);
}
