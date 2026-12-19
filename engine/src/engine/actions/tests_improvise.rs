use super::cast::INVALID_IMPROVISE;
use super::cast_spell_with;
use super::tests_support::{
    assert_illegal, in_hand, main_phase_game, on_battlefield, registered, ALICE,
};
use super::ActionError;
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::mana::ManaType;
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;

/// Kappa Cannoneer costs {5}{U} and has improvise and no target.
const KAPPA_GENERIC: usize = 5;

fn kappa_in_hand(state: &mut GameState) -> ObjectId {
    in_hand(state, ALICE, registered("Kappa Cannoneer"))
}

fn rebuke_in_hand(state: &mut GameState) -> ObjectId {
    in_hand(state, ALICE, registered("Metallic Rebuke"))
}

fn cast_with_improvise(
    state: &mut GameState,
    spell: ObjectId,
    tapped: Vec<ObjectId>,
) -> Result<(), ActionError> {
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: spell,
            targets: Some(vec![]),
            improvise: Some(tapped),
            ..Default::default()
        },
    )
}

// CR 702.126a: each tapped artifact pays for {1} of the generic cost, and
// improvise pays nothing else.
#[test]
fn improvise_taps_no_more_artifacts_than_the_generic_cost() {
    let mut state = main_phase_game();
    let artifacts: Vec<ObjectId> = (0..=KAPPA_GENERIC)
        .map(|_| on_battlefield(&mut state, ALICE, registered("Tormod's Crypt")))
        .collect();
    let spell = kappa_in_hand(&mut state);

    assert_illegal(
        cast_with_improvise(&mut state, spell, artifacts),
        INVALID_IMPROVISE,
    );
}

#[test]
fn improvise_taps_only_untapped_artifacts_the_caster_controls() {
    let mut state = main_phase_game();
    let land = on_battlefield(&mut state, ALICE, registered("Island"));
    let tapped = on_battlefield(&mut state, ALICE, registered("Tormod's Crypt"));
    state.objects.get_mut(&tapped).unwrap().tapped = true;
    let spell = kappa_in_hand(&mut state);

    assert_illegal(
        cast_with_improvise(&mut state, spell, vec![land]),
        INVALID_IMPROVISE,
    );
    assert_illegal(
        cast_with_improvise(&mut state, spell, vec![tapped]),
        INVALID_IMPROVISE,
    );
}

// Two artifacts and {U} pay for {2}{U}, and only the {U} is mana spent.
#[test]
fn improvise_and_blue_mana_pay_for_metallic_rebuke() {
    let mut state = main_phase_game();
    let artifacts: Vec<ObjectId> = (0..2)
        .map(|_| on_battlefield(&mut state, ALICE, registered("Tormod's Crypt")))
        .collect();
    let target = in_hand(&mut state, ALICE, registered("Mind Stone"));
    state
        .get_player_mut(ALICE)
        .unwrap()
        .mana_pool
        .add(ManaType::Colorless, 2);
    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: target,
            targets: Some(vec![]),
            ..Default::default()
        },
    )
    .unwrap();
    let spell = rebuke_in_hand(&mut state);
    state
        .get_player_mut(ALICE)
        .unwrap()
        .mana_pool
        .add(ManaType::Blue, 1);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: spell,
            targets: Some(vec![SpellTarget::Object(target)]),
            improvise: Some(artifacts.clone()),
            ..Default::default()
        },
    )
    .unwrap();

    assert!(state.stack.contains(&spell));
    assert!(artifacts.iter().all(|id| state.objects[id].tapped));
    let mana_spent = state.cast_record(spell).unwrap().mana_spent;
    assert_eq!(mana_spent, 1);
}
