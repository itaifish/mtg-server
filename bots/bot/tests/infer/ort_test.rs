//! The service on ONNX Runtime with the fixture model, whose formula
//! `fixtures/make_fixture_model.py` documents.

use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use mtg_bot::infer::config::{defaults, ParityPolicy};
use mtg_bot::infer::error::LoadError;
use mtg_bot::infer::loader::files;
use mtg_bot::infer::parity;
use mtg_bot::infer::sessions::Refresh;
use mtg_bots_contract::collate::{collate, Collated};
use mtg_bots_contract::constants::{cat_slot, CAND_NUM, CAND_REFS, F_CAT, F_NUM, NO_REF};
use mtg_bots_contract::ids::CardId;
use mtg_bots_contract::parts::PartId;
use mtg_bots_contract::sampling::{masked_log_softmax, sample};
use mtg_bots_contract::stamp::Stamp;
use mtg_bots_contract::tensors::{EncodedCandidate, ObsRow, Token, TokenIndex};
use mtg_bots_contract::vocab::{CandKind, TokenType, Vocabulary};
use tokio::task::JoinSet;

use crate::support::{
    acts, checkpoint, config, eventually, limits, request, row, serve, write_parity, CheckpointDir,
};

const KIND_WEIGHT: f32 = 0.25;
const CARD_WEIGHT: f32 = 0.01;
const PART_WEIGHT: f32 = 0.02;
const REF_WEIGHT: f32 = 0.001;
const TOKEN_NUM_WEIGHT: f32 = 0.001;
const TOKEN_CAT_WEIGHT: f32 = 0.0001;
const TOKEN_COUNT_WEIGHT: f32 = 0.01;
/// fp32 sums in another order differ in the last bits.
const TOLERANCE: f32 = 1e-5;
const PERTURBATION: f32 = 1e-2;

const FIRST: u64 = 10;
const SECOND: u64 = 11;
const ROWS: usize = 6;
const PARITY_ROWS: u64 = 16;
const TOKENS: usize = 5;
const CANDIDATES: usize = 4;
const UNIFORM: f64 = 0.6;
const MAX_ROWS: usize = 256;
const WAIT: Duration = Duration::from_millis(2);
const POLL: Duration = Duration::from_millis(50);
const CLIENTS: u64 = 8;
/// Rows get 0 to 2 extra tokens and 0 or 1 extra candidate, so the batch pads.
const EXTRA_TOKEN_CYCLE: usize = 3;
const EXTRA_CANDIDATE_CYCLE: usize = 2;
const TOKEN_NUM_STEP: f32 = 0.1;

/// A row whose candidates name cards and reference tokens, so the shifted
/// references and card ids reach the network.
fn rich_row(seed: usize) -> ObsRow {
    let tokens = TOKENS + seed % EXTRA_TOKEN_CYCLE;
    let token = |position: usize| {
        let mut token = Token {
            cat: [0; F_CAT],
            num: [0.0; F_NUM],
        };
        let kind = if position == 0 {
            TokenType::Global
        } else {
            TokenType::Object
        };
        token.cat[cat_slot::TOKEN_TYPE] = i32::from(kind.code());
        token.cat[cat_slot::LINK] = NO_REF;
        token.cat[cat_slot::LINK_SECOND] = NO_REF;
        token.cat[cat_slot::CARD_ID] = i32::try_from(position + seed).expect("small");
        token.num[position % F_NUM] = (seed + position) as f32 * TOKEN_NUM_STEP;
        token
    };
    let candidate = |position: usize| {
        let mut num = [0.0; CAND_NUM];
        num[0] = position as f32;
        EncodedCandidate {
            kind: CandKind::TargetObject,
            card: Some(CardId(u32::try_from(seed).expect("small"))),
            part: PartId(u32::try_from(position + 2).expect("small")),
            refs: [
                Some(TokenIndex(
                    u16::try_from(1 + position % (tokens - 1)).expect("small"),
                )),
                None,
            ],
            num,
        }
    };
    let mut candidates: Vec<_> = (0..CANDIDATES + seed % EXTRA_CANDIDATE_CYCLE)
        .map(candidate)
        .collect();
    candidates.sort_by(EncodedCandidate::canonical_cmp);
    ObsRow::new((0..tokens).map(token).collect(), candidates).expect("the row is valid")
}

/// The fixture model's outputs, computed from the collated inputs.
fn expected(inputs: &Collated) -> (Vec<f32>, Vec<f32>) {
    let (t, c) = (inputs.tokens, inputs.candidates);
    let logits = (0..inputs.batch * c)
        .map(|position| {
            let num: f32 = inputs.cand_num[position * CAND_NUM..(position + 1) * CAND_NUM]
                .iter()
                .sum();
            let refs: i64 = inputs.cand_ref[position * CAND_REFS..(position + 1) * CAND_REFS]
                .iter()
                .sum();
            KIND_WEIGHT * inputs.cand_kind[position] as f32
                + CARD_WEIGHT * inputs.cand_card[position] as f32
                + PART_WEIGHT * inputs.cand_part[position] as f32
                + num
                + REF_WEIGHT * refs as f32
        })
        .collect();
    let values = (0..inputs.batch)
        .map(|b| {
            let tokens = b * t..(b + 1) * t;
            let num: f32 = inputs.tokens_num[tokens.start * F_NUM..tokens.end * F_NUM]
                .iter()
                .sum();
            let cat: i64 = inputs.tokens_cat[tokens.start * F_CAT..tokens.end * F_CAT]
                .iter()
                .sum();
            let count = inputs.token_mask[tokens]
                .iter()
                .filter(|real| **real)
                .count();
            (TOKEN_NUM_WEIGHT * num
                + TOKEN_CAT_WEIGHT * cat as f32
                + TOKEN_COUNT_WEIGHT * count as f32)
                .tanh()
        })
        .collect();
    (logits, values)
}

fn parity_rows() -> Vec<ObsRow> {
    (0..PARITY_ROWS)
        .map(|seed| row(seed, TOKENS, CANDIDATES))
        .collect()
}

#[tokio::test]
async fn the_fixture_model_serves_the_contract_outputs_after_parity() {
    let dir = CheckpointDir::new();
    dir.add(FIRST, &Stamp::local().pairs(), Some(parity_rows()));
    dir.point_at(FIRST);
    let (server, mut client) = serve(
        &config(limits(MAX_ROWS, WAIT), ParityPolicy::Required),
        dir.source(),
    )
    .await;
    let rows: Vec<_> = (0..ROWS).map(rich_row).collect();
    let response = client
        .act(request(FIRST, &rows, vec![UNIFORM; ROWS]))
        .await
        .expect("the request succeeds")
        .into_inner();
    assert_eq!(response.policy_version, FIRST);
    let inputs = collate(&rows);
    let (logits, values) = expected(&inputs);
    for (b, (row, act)) in rows.iter().zip(acts(&response)).enumerate() {
        let start = b * inputs.candidates;
        let legal = vec![true; row.candidates().len()];
        let log_probs =
            masked_log_softmax(&logits[start..start + legal.len()], &legal).expect("legal");
        let action = sample(&log_probs, &legal, UNIFORM).expect("in range");
        assert_eq!(act.action, u32::from(action.0));
        assert!(
            (act.logp - log_probs[usize::from(action.0)]).abs() < TOLERANCE,
            "{act:?}"
        );
        assert!((act.value - values[b]).abs() < TOLERANCE, "{act:?}");
    }
    server.shutdown().await.expect("the server stops");
}

#[tokio::test]
async fn a_perturbed_parity_file_rejects_the_checkpoint() {
    let dir = CheckpointDir::new();
    let checkpoint_dir = dir.add(FIRST, &Stamp::local().pairs(), Some(parity_rows()));
    let path = checkpoint_dir.join(files::PARITY);
    let mut set = parity::read(&path).expect("the parity file reads");
    set.logits[0][0] += PERTURBATION;
    fs::remove_file(&path).expect("the old parity file is removed");
    write_parity(&path, &set);
    dir.point_at(FIRST);
    let (server, _client) = serve(
        &config(limits(MAX_ROWS, WAIT), ParityPolicy::Required),
        dir.source(),
    )
    .await;
    assert!(server.sessions().latest().is_none());
    assert_eq!(server.metrics().snapshot().parity_failures, 1);
    let error = server.sessions().resolve(&checkpoint(FIRST)).await.err();
    assert!(
        matches!(error, Some(LoadError::Parity { ref report, .. }) if report.failures == 1),
        "{error:?}"
    );
    server.shutdown().await.expect("the server stops");
}

#[tokio::test]
async fn the_watcher_swaps_to_the_checkpoint_latest_json_names_while_serving() {
    let dir = CheckpointDir::new();
    dir.add(FIRST, &Stamp::local().pairs(), Some(parity_rows()));
    dir.point_at(FIRST);
    let mut settings = config(limits(MAX_ROWS, WAIT), ParityPolicy::Required);
    settings.poll_interval = POLL;
    let (server, client) = serve(&settings, dir.source()).await;
    let stop = Arc::new(AtomicBool::new(false));
    let mut clients = JoinSet::new();
    for seed in 0..CLIENTS {
        let (mut client, stop) = (client.clone(), stop.clone());
        clients.spawn(async move {
            let mut requests = 0;
            while !stop.load(Ordering::SeqCst) {
                client
                    .act(request(
                        FIRST,
                        &[row(seed, TOKENS, CANDIDATES)],
                        vec![UNIFORM],
                    ))
                    .await
                    .expect("no request fails during the swap");
                requests += 1;
            }
            requests
        });
    }
    dir.add(SECOND, &Stamp::local().pairs(), Some(parity_rows()));
    dir.point_at(SECOND);
    let sessions = server.sessions().clone();
    eventually(|| {
        sessions
            .latest()
            .is_some_and(|latest| latest.checkpoint() == &checkpoint(SECOND))
    })
    .await;
    stop.store(true, Ordering::SeqCst);
    while let Some(joined) = clients.join_next().await {
        assert!(joined.expect("no client task panics") > 0);
    }
    assert_eq!(
        server
            .sessions()
            .refresh()
            .await
            .expect("the pointer reads"),
        Refresh::Unchanged
    );
    assert!(server.sessions().list().len() <= defaults::RESIDENT_SESSIONS);
    assert_eq!(server.metrics().snapshot().swaps, 2);
    server.shutdown().await.expect("the server stops");
}
