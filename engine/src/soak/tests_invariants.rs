use super::failure::{FailureKind, Invariant};
use super::invariants::{check, step_mark, Baseline};
use super::matchup::{new_lobby, FIRST_SEAT, MATCHUPS};
use super::style::Style;
use crate::game::mana::ManaType;
use crate::game::phases_and_steps::Phase;
use crate::game::state::{GameState, GameStatus};

const SEED: u64 = 7;

fn lobby() -> GameState {
    new_lobby(MATCHUPS[0], SEED, Style::Classic).state
}

fn violation(state: &GameState, baseline: &Baseline) -> Option<FailureKind> {
    check(state, baseline, step_mark(state), true)
        .err()
        .map(|failure| failure.kind)
}

#[test]
fn a_freshly_loaded_lobby_breaks_no_invariant() {
    let state = lobby();
    assert_eq!(violation(&state, &Baseline::of(&state)), None);
}

#[test]
fn a_card_in_two_zones_breaks_zone_membership() {
    let mut state = lobby();
    let baseline = Baseline::of(&state);
    let card = *state.player_zones[FIRST_SEAT].library.last().unwrap();
    state.battlefield.insert(card);

    assert_eq!(
        violation(&state, &baseline),
        Some(FailureKind::Invariant(Invariant::ZoneMembership))
    );
}

#[test]
fn a_card_in_no_zone_breaks_zone_membership() {
    let mut state = lobby();
    let baseline = Baseline::of(&state);
    state
        .player_zones
        .get_mut(FIRST_SEAT)
        .unwrap()
        .library
        .pop();

    assert_eq!(
        violation(&state, &baseline),
        Some(FailureKind::Invariant(Invariant::ZoneMembership))
    );
}

#[test]
fn a_vanished_card_changes_the_card_count() {
    let mut state = lobby();
    let baseline = Baseline::of(&state);
    let card = state
        .player_zones
        .get_mut(FIRST_SEAT)
        .unwrap()
        .library
        .pop()
        .unwrap();
    state.objects.remove(&card);

    assert_eq!(
        violation(&state, &baseline),
        Some(FailureKind::Invariant(Invariant::CardCountChanged))
    );
}

#[test]
fn a_player_at_zero_life_with_priority_has_unprocessed_life() {
    let mut state = lobby();
    let baseline = Baseline::of(&state);
    state.status = GameStatus::InProgress;
    state.get_player_mut(FIRST_SEAT).unwrap().life_total = 0;

    assert_eq!(
        violation(&state, &baseline),
        Some(FailureKind::Invariant(Invariant::UnprocessedLife))
    );
}

#[test]
fn mana_left_in_a_pool_after_the_step_changes_is_reported() {
    let mut state = lobby();
    let baseline = Baseline::of(&state);
    let before = step_mark(&state);
    state.phase = Phase::PrecombatMain;
    state
        .get_player_mut(FIRST_SEAT)
        .unwrap()
        .mana_pool
        .add(ManaType::Red, 1);

    let kind = check(&state, &baseline, before, false)
        .err()
        .map(|failure| failure.kind);

    assert_eq!(
        kind,
        Some(FailureKind::Invariant(Invariant::ManaPoolNotEmptied))
    );
}

#[test]
fn mana_in_a_pool_within_one_step_is_fine() {
    let mut state = lobby();
    let baseline = Baseline::of(&state);
    state
        .get_player_mut(FIRST_SEAT)
        .unwrap()
        .mana_pool
        .add(ManaType::Red, 1);

    assert_eq!(violation(&state, &baseline), None);
}

#[test]
fn an_object_stored_under_another_id_is_a_duplicate_id() {
    let mut state = lobby();
    let baseline = Baseline::of(&state);
    let card = *state.player_zones[FIRST_SEAT].library.last().unwrap();
    state.objects.get_mut(&card).unwrap().id = card + 1;

    assert_eq!(
        violation(&state, &baseline),
        Some(FailureKind::Invariant(Invariant::DuplicateId))
    );
}
