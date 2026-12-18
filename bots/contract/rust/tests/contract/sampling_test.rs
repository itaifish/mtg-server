use mtg_bots_contract::sampling::{greedy, masked_log_softmax, sample};
use mtg_bots_contract::view::CandidateIndex;
use serde::Deserialize;

const PROB_VECTORS: &str = include_str!("../../../prob_vectors.json");

#[derive(Deserialize)]
struct Vectors {
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    logits: Vec<f32>,
    legal: Vec<bool>,
    log_probs: Vec<f32>,
    greedy: u16,
    samples: Vec<Sample>,
}

#[derive(Deserialize)]
struct Sample {
    uniform: f64,
    action: u16,
}

fn cases() -> Vec<Case> {
    serde_json::from_str::<Vectors>(PROB_VECTORS)
        .expect("prob_vectors.json parses")
        .cases
}

#[test]
fn log_probs_match_the_shared_vectors() {
    for case in cases() {
        let log_probs = masked_log_softmax(&case.logits, &case.legal).expect("a legal row");
        assert_eq!(log_probs, case.log_probs, "{}", case.name);
    }
}

#[test]
fn actions_match_the_shared_vectors() {
    for case in cases() {
        assert_eq!(
            greedy(&case.log_probs, &case.legal).expect("a legal row"),
            CandidateIndex(case.greedy),
            "{}",
            case.name
        );
        for draw in &case.samples {
            let action = sample(&case.log_probs, &case.legal, draw.uniform).expect("a legal row");
            assert_eq!(
                action,
                CandidateIndex(draw.action),
                "{} at {}",
                case.name,
                draw.uniform
            );
        }
    }
}

#[test]
fn bad_rows_fail() {
    assert!(sample(&[0.0], &[true], 1.0).is_err());
    assert!(sample(&[0.0], &[true], -0.1).is_err());
    assert!(masked_log_softmax(&[0.0, 1.0], &[false, false]).is_err());
    assert!(greedy(&[0.0, 1.0], &[true]).is_err());
}
