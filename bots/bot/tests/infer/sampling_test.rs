use std::time::Duration;

use mtg_bot::infer::config::ParityPolicy;
use mtg_bots_contract::collate::collate;
use mtg_bots_contract::sampling::{greedy, masked_log_softmax, policy_uniform};
use mtg_bots_contract::vocab::Seat;

use crate::support::{
    acts, config, fake_outputs, limits, request, row, serve, FakeCheckpoint, FakeSource,
};

const LATEST: u64 = 2;
const POLICY_SEED: u64 = 0x5eed;
const ROWS: u32 = 12;
const TOKENS: usize = 3;
const CANDIDATES: usize = 9;
const MAX_ROWS: usize = 64;
const WAIT: Duration = Duration::from_millis(1);
/// Another request with other rows and more candidates, so the shared batch
/// pads the first request differently.
const NOISE_SEED_OFFSET: u64 = 100;
const NOISE_EXTRA_CANDIDATES: usize = 3;
const NOISE_UNIFORM: f64 = 0.5;

#[tokio::test]
async fn the_same_draws_give_the_same_actions_alone_and_in_a_shared_batch() {
    let (server, mut client) = serve(
        &config(limits(MAX_ROWS, WAIT), ParityPolicy::IfPresent),
        FakeSource::with([(LATEST, FakeCheckpoint::default())], Some(LATEST)),
    )
    .await;
    let rows: Vec<_> = (0..ROWS)
        .map(|step| row(u64::from(step), TOKENS, CANDIDATES))
        .collect();
    let uniforms: Vec<f64> = (0..ROWS)
        .map(|step| policy_uniform(POLICY_SEED, Seat::Draw, step))
        .collect();
    let first = acts(
        &client
            .act(request(LATEST, &rows, uniforms.clone()))
            .await
            .expect("the request succeeds")
            .into_inner(),
    );
    let mut other = client.clone();
    let noise_rows: Vec<_> = (0..ROWS)
        .map(|seed| {
            row(
                u64::from(seed) + NOISE_SEED_OFFSET,
                TOKENS,
                CANDIDATES + NOISE_EXTRA_CANDIDATES,
            )
        })
        .collect();
    let noise = other.act(request(
        LATEST,
        &noise_rows,
        vec![NOISE_UNIFORM; noise_rows.len()],
    ));
    let again = client.act(request(LATEST, &rows, uniforms));
    let (noise, again) = tokio::join!(noise, again);
    noise.expect("the other request succeeds");
    assert_eq!(
        acts(&again.expect("the request succeeds").into_inner()),
        first
    );
    server.shutdown().await.expect("the server stops");
}

#[tokio::test]
async fn greedy_ignores_the_draws_and_picks_the_contract_greedy_action() {
    let (server, mut client) = serve(
        &config(limits(MAX_ROWS, WAIT), ParityPolicy::IfPresent),
        FakeSource::with([(LATEST, FakeCheckpoint::default())], Some(LATEST)),
    )
    .await;
    let rows: Vec<_> = (0..ROWS)
        .map(|step| row(u64::from(step), TOKENS, CANDIDATES))
        .collect();
    let mut greedy_request = request(LATEST, &rows, Vec::new());
    greedy_request.greedy = true;
    let response = client
        .act(greedy_request)
        .await
        .expect("the request succeeds")
        .into_inner();
    let inputs = collate(&rows);
    let expected = fake_outputs(&inputs, LATEST);
    for (b, act) in acts(&response).into_iter().enumerate() {
        let start = b * inputs.candidates;
        let logits = &expected.logits[start..start + CANDIDATES];
        let legal = [true; CANDIDATES];
        let log_probs = masked_log_softmax(logits, &legal).expect("the logits are legal");
        let action = greedy(&log_probs, &legal).expect("a candidate is legal");
        assert_eq!(act.action, u32::from(action.0));
    }
    server.shutdown().await.expect("the server stops");
}
