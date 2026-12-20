use std::time::Duration;

use mtg_bot::infer::config::ParityPolicy;
use mtg_bot::infer::proto::{row_result, Empty};
use mtg_bots_contract::collate::collate;
use mtg_bots_contract::constants::cat_slot;
use mtg_bots_contract::ids::CardId;
use mtg_bots_contract::sampling::{masked_log_softmax, sample};
use mtg_bots_contract::tensors::ObsRow;
use tonic::Code;

use crate::support::{
    acts, checkpoint, config, fake_outputs, limits, request, row, serve, FakeCheckpoint, FakeSource,
};

/// A card no test row's global token names.
const POISON_CARD: CardId = CardId(7);
const LATEST: u64 = 7;
const PAST: u64 = 3;
const MISSING: u64 = 99;
const ROWS: u64 = 5;
const TOKENS: usize = 4;
const CANDIDATES: usize = 6;
const UNIFORM: f64 = 0.37;
const MAX_ROWS: usize = 64;
const WAIT: Duration = Duration::from_millis(1);
const POISON_CASE_ROWS: usize = 3;

fn fakes() -> [(u64, FakeCheckpoint); 2] {
    [
        (LATEST, FakeCheckpoint::default()),
        (PAST, FakeCheckpoint::default()),
    ]
}

#[tokio::test]
async fn act_returns_the_contract_sample_logp_value_and_policy_version() {
    let (server, mut client) = serve(
        &config(limits(MAX_ROWS, WAIT), ParityPolicy::IfPresent),
        FakeSource::with(fakes(), Some(LATEST)),
    )
    .await;
    let rows: Vec<_> = (0..ROWS)
        .map(|seed| row(seed, TOKENS, CANDIDATES + seed as usize))
        .collect();
    let uniforms = vec![UNIFORM; rows.len()];
    let response = client
        .act(request(LATEST, &rows, uniforms))
        .await
        .expect("the request succeeds")
        .into_inner();
    assert_eq!(response.policy_version, LATEST);
    let inputs = collate(&rows);
    let expected = fake_outputs(&inputs, LATEST);
    for (b, (row, act)) in rows.iter().zip(acts(&response)).enumerate() {
        let start = b * inputs.candidates;
        let logits = &expected.logits[start..start + row.candidates().len()];
        let legal = vec![true; logits.len()];
        let log_probs = masked_log_softmax(logits, &legal).expect("the logits are legal");
        let action = sample(&log_probs, &legal, UNIFORM).expect("the draw is in range");
        assert_eq!(act.action, u32::from(action.0));
        assert_eq!(act.logp, log_probs[usize::from(action.0)]);
        assert_eq!(act.value, expected.values[b]);
    }
    server.shutdown().await.expect("the server stops");
}

#[tokio::test]
async fn a_past_checkpoint_loads_on_request_and_sessions_lists_the_latest_first() {
    let source = FakeSource::with(fakes(), Some(LATEST));
    let (server, mut client) = serve(
        &config(limits(MAX_ROWS, WAIT), ParityPolicy::IfPresent),
        source.clone(),
    )
    .await;
    let rows = [row(1, TOKENS, CANDIDATES)];
    let response = client
        .act(request(PAST, &rows, vec![UNIFORM]))
        .await
        .expect("the past checkpoint serves")
        .into_inner();
    assert_eq!(response.policy_version, PAST);
    let sessions = client
        .sessions(Empty {})
        .await
        .expect("sessions answers")
        .into_inner();
    let listed: Vec<String> = sessions
        .sessions
        .iter()
        .map(|session| session.checkpoint_id.clone())
        .collect();
    assert_eq!(
        listed,
        [checkpoint(LATEST).to_string(), checkpoint(PAST).to_string()]
    );
    server.shutdown().await.expect("the server stops");
}

#[tokio::test]
async fn a_row_the_network_cannot_score_fails_alone() {
    let poisoned = POISON_CARD;
    let fake = FakeCheckpoint {
        poison: Some(poisoned),
        ..FakeCheckpoint::default()
    };
    let (server, mut client) = serve(
        &config(limits(MAX_ROWS, WAIT), ParityPolicy::IfPresent),
        FakeSource::with([(LATEST, fake)], Some(LATEST)),
    )
    .await;
    let good = row(1, TOKENS, CANDIDATES);
    let mut tokens = good.tokens().to_vec();
    tokens[0].cat[cat_slot::CARD_ID] = i32::try_from(poisoned.0).expect("small");
    let bad = ObsRow::new(tokens, good.candidates().to_vec()).expect("the row is valid");
    let response = client
        .act(request(
            LATEST,
            &[good.clone(), bad, good],
            vec![UNIFORM; POISON_CASE_ROWS],
        ))
        .await
        .expect("the request succeeds")
        .into_inner();
    let kinds: Vec<bool> = response
        .results
        .iter()
        .map(|result| matches!(result.result, Some(row_result::Result::Error(_))))
        .collect();
    assert_eq!(kinds, [false, true, false]);
    server.shutdown().await.expect("the server stops");
}

#[tokio::test]
async fn bad_requests_get_their_status_codes() {
    let (server, mut client) = serve(
        &config(limits(MAX_ROWS, WAIT), ParityPolicy::IfPresent),
        FakeSource::with(fakes(), Some(LATEST)),
    )
    .await;
    let rows = [row(1, TOKENS, CANDIDATES)];
    let mut bad_id = request(LATEST, &rows, vec![UNIFORM]);
    bad_id.checkpoint_id = "no-update-number".to_owned();
    let mut garbage = request(LATEST, &rows, vec![UNIFORM]);
    garbage.observations = b"not an arrow stream".to_vec();
    let cases = [
        (bad_id, Code::InvalidArgument),
        (garbage, Code::InvalidArgument),
        (request(LATEST, &rows, Vec::new()), Code::InvalidArgument),
        (request(MISSING, &rows, vec![UNIFORM]), Code::NotFound),
    ];
    for (request, code) in cases {
        let status = client.act(request).await.expect_err("the request fails");
        assert_eq!(status.code(), code, "{status:?}");
    }
    server.shutdown().await.expect("the server stops");
}

#[tokio::test]
async fn an_empty_request_returns_no_rows() {
    let (server, mut client) = serve(
        &config(limits(MAX_ROWS, WAIT), ParityPolicy::IfPresent),
        FakeSource::with(fakes(), Some(LATEST)),
    )
    .await;
    let response = client
        .act(request(LATEST, &[], Vec::new()))
        .await
        .expect("the request succeeds")
        .into_inner();
    assert!(response.results.is_empty());
    assert_eq!(response.policy_version, LATEST);
    server.shutdown().await.expect("the server stops");
}
