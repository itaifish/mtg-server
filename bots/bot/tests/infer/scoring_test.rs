use mtg_bot::infer::scoring::{score_row, RowError, RowSelection};
use mtg_bots_contract::sampling::masked_log_softmax;

const LOGITS: [f32; 3] = [0.5, 2.0, -1.0];
const VALUE: f32 = 0.25;

#[test]
fn greedy_picks_the_largest_logit_and_returns_its_log_probability() {
    let act = score_row(&LOGITS, VALUE, RowSelection::Greedy).expect("the row scores");
    let expected =
        masked_log_softmax(&LOGITS, &[true; LOGITS.len()]).expect("the logits are legal");
    assert_eq!(act.action, 1);
    assert_eq!(act.logp, expected[1]);
    assert_eq!(act.value, VALUE);
}

#[test]
fn a_draw_past_the_first_two_probabilities_picks_the_last_candidate() {
    let act = score_row(&LOGITS, VALUE, RowSelection::Sample(0.999)).expect("the row scores");
    assert_eq!(act.action, 2);
}

#[test]
fn a_non_finite_logit_or_value_fails_the_row() {
    let nan_logit = [0.0, f32::NAN];
    assert!(matches!(
        score_row(&nan_logit, VALUE, RowSelection::Greedy),
        Err(RowError::NonFinite)
    ));
    assert!(matches!(
        score_row(&LOGITS, f32::INFINITY, RowSelection::Greedy),
        Err(RowError::NonFinite)
    ));
}

#[test]
fn a_draw_outside_the_unit_interval_fails_the_row() {
    assert!(matches!(
        score_row(&LOGITS, VALUE, RowSelection::Sample(1.0)),
        Err(RowError::Contract(_))
    ));
}
