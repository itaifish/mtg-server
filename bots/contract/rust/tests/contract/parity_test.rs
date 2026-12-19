use mtg_bots_contract::parity::{compare_row, Tolerance};

const LOGITS: [f32; 4] = [1.0, 0.5, -2.0, 3.0];

#[test]
fn identical_outputs_pass() {
    let tolerance = Tolerance::from_spec();
    let row = compare_row(&LOGITS, &LOGITS, 0.25, 0.25, &tolerance).expect("same length");
    assert_eq!(row.max_abs_diff, 0.0);
    assert!(tolerance.passes(&row));
}

#[test]
fn a_shift_of_every_logit_passes_because_log_probs_are_compared() {
    let tolerance = Tolerance::from_spec();
    let shifted = LOGITS.map(|logit| logit + 7.0);
    assert!(tolerance
        .passes(&compare_row(&LOGITS, &shifted, 0.25, 0.25, &tolerance).expect("same length")));
}

#[test]
fn a_perturbed_weight_fails() {
    let tolerance = Tolerance::from_spec();
    let mut perturbed = LOGITS;
    perturbed[1] += 1e-2;
    assert!(!tolerance
        .passes(&compare_row(&LOGITS, &perturbed, 0.25, 0.25, &tolerance).expect("same length")));
    assert!(!tolerance
        .passes(&compare_row(&LOGITS, &LOGITS, 0.25, 0.2502, &tolerance).expect("same length")));
}

#[test]
fn a_changed_top_action_fails_unless_the_top_two_are_close() {
    let tolerance = Tolerance {
        max_abs_diff: f64::INFINITY,
        max_kl: f64::INFINITY,
        top_gap: 1e-3,
    };
    let swapped = [1.0, 0.5, -2.0, 0.9];
    assert!(
        !compare_row(&LOGITS, &swapped, 0.0, 0.0, &tolerance)
            .expect("same length")
            .top_agrees
    );
    let close = [1.0, 1.0005, -2.0, 0.0];
    let flipped = [1.0005, 1.0, -2.0, 0.0];
    assert!(
        compare_row(&close, &flipped, 0.0, 0.0, &tolerance)
            .expect("same length")
            .top_agrees
    );
}

#[test]
fn rows_of_different_lengths_fail() {
    assert!(compare_row(&LOGITS, &LOGITS[..3], 0.0, 0.0, &Tolerance::from_spec()).is_err());
}
