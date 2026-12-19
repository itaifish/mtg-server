//! Joins the requests for one checkpoint into batches and runs them on its
//! network, one batch at a time.

use std::iter;
use std::sync::Arc;

use mtg_bots_contract::collate::collate;
use mtg_bots_contract::tensors::ObsRow;
use thiserror::Error;
use tokio::sync::{mpsc, oneshot};
use tokio::task::spawn_blocking;
use tokio::time::{timeout_at, Instant};

use crate::infer::config::BatchLimits;
use crate::infer::error::ServiceError;
use crate::infer::metrics::Metrics;
use crate::infer::model::{Model, ModelError};
use crate::infer::scoring::{score_row, RowResult, Selection};

/// Requests may wait in the queue while a batch runs. An actor process waits
/// for each reply before it sends again, so the queue stays near the number
/// of actor processes.
const QUEUE_REQUESTS: usize = 4096;

#[derive(Debug, Clone, Error)]
pub enum BatchError {
    #[error("the network failed on this batch: {0}")]
    Model(String),
    #[error("the session stopped serving")]
    Stopped,
}

impl From<ModelError> for BatchError {
    fn from(error: ModelError) -> Self {
        Self::Model(error.to_string())
    }
}

/// The rows of one request and how to pick their actions. A sampled job
/// holds one draw per row.
#[derive(Debug, Clone, PartialEq)]
pub struct Job {
    rows: Vec<ObsRow>,
    selection: Selection,
}

impl Job {
    pub fn new(rows: Vec<ObsRow>, selection: Selection) -> Result<Self, ServiceError> {
        match &selection {
            Selection::Sample(uniforms) if uniforms.len() != rows.len() => {
                Err(ServiceError::UniformCount {
                    rows: rows.len(),
                    uniforms: uniforms.len(),
                })
            }
            _ => Ok(Self { rows, selection }),
        }
    }
}

struct Pending {
    job: Job,
    enqueued: Instant,
    reply: oneshot::Sender<Result<Vec<RowResult>, BatchError>>,
}

#[derive(Clone)]
pub struct Batcher {
    sender: mpsc::Sender<Pending>,
    metrics: Arc<Metrics>,
}

impl Batcher {
    /// Starts the batch loop on the current Tokio runtime. The loop ends
    /// when every clone of the batcher is dropped and its queue is empty.
    pub fn spawn(model: Box<dyn Model>, limits: BatchLimits, metrics: Arc<Metrics>) -> Self {
        let (sender, receiver) = mpsc::channel(QUEUE_REQUESTS);
        tokio::spawn(run(model, receiver, limits, metrics.clone()));
        Self { sender, metrics }
    }

    /// One result per row, in row order.
    pub async fn submit(&self, job: Job) -> Result<Vec<RowResult>, BatchError> {
        if job.rows.is_empty() {
            return Ok(Vec::new());
        }
        let rows = job.rows.len();
        let (reply, response) = oneshot::channel();
        let pending = Pending {
            job,
            enqueued: Instant::now(),
            reply,
        };
        self.metrics.enqueued(rows);
        if self.sender.send(pending).await.is_err() {
            self.metrics.dropped(rows);
            return Err(BatchError::Stopped);
        }
        response.await.map_err(|_| BatchError::Stopped)?
    }
}

/// The requests of one batch. The first request opens the batch, and the
/// batch closes when it is full or when the first request has waited
/// `max_wait`. A request that would overflow the batch opens the next one.
async fn gather(
    first: Pending,
    receiver: &mut mpsc::Receiver<Pending>,
    limits: BatchLimits,
) -> (Vec<Pending>, Option<Pending>) {
    let deadline = first.enqueued + limits.max_wait;
    let mut rows = first.job.rows.len();
    let mut batch = vec![first];
    while rows < limits.max_rows.get() {
        match timeout_at(deadline, receiver.recv()).await {
            Ok(Some(next)) if rows + next.job.rows.len() > limits.max_rows.get() => {
                return (batch, Some(next));
            }
            Ok(Some(next)) => {
                rows += next.job.rows.len();
                batch.push(next);
            }
            Ok(None) | Err(_) => break,
        }
    }
    (batch, None)
}

async fn run(
    mut model: Box<dyn Model>,
    mut receiver: mpsc::Receiver<Pending>,
    limits: BatchLimits,
    metrics: Arc<Metrics>,
) {
    let mut carried = None;
    loop {
        let first = match carried.take() {
            Some(pending) => pending,
            None => match receiver.recv().await {
                Some(pending) => pending,
                None => return,
            },
        };
        let (batch, next) = gather(first, &mut receiver, limits).await;
        carried = next;
        let (jobs, waiting): (Vec<Job>, Vec<_>) = batch
            .into_iter()
            .map(|pending| (pending.job, (pending.enqueued, pending.reply)))
            .unzip();
        metrics.batch_started(jobs.iter().map(|job| job.rows.len()).sum());
        let joined = spawn_blocking(move || {
            let results = run_batch(model.as_mut(), jobs);
            (model, results)
        })
        .await;
        let Ok((returned, results)) = joined else {
            tracing::error!("the network panicked; this session stops serving");
            for (_, reply) in waiting {
                let _ = reply.send(Err(BatchError::Stopped));
            }
            receiver.close();
            for pending in carried
                .into_iter()
                .chain(iter::from_fn(|| receiver.try_recv().ok()))
            {
                metrics.dropped(pending.job.rows.len());
                let _ = pending.reply.send(Err(BatchError::Stopped));
            }
            return;
        };
        model = returned;
        let outcomes: Vec<Result<Vec<RowResult>, BatchError>> = match results {
            Ok(per_job) => per_job.into_iter().map(Ok).collect(),
            Err(error) => {
                let error = BatchError::from(error);
                waiting.iter().map(|_| Err(error.clone())).collect()
            }
        };
        for ((enqueued, reply), outcome) in waiting.into_iter().zip(outcomes) {
            metrics.request_done(enqueued.elapsed());
            let _ = reply.send(outcome);
        }
    }
}

/// Runs one batch and splits its results back into requests.
pub fn run_batch(model: &mut dyn Model, jobs: Vec<Job>) -> Result<Vec<Vec<RowResult>>, ModelError> {
    let sizes: Vec<usize> = jobs.iter().map(|job| job.rows.len()).collect();
    let mut selections = Vec::new();
    let mut rows = Vec::new();
    for job in jobs {
        selections.extend((0..job.rows.len()).map(|row| job.selection.row(row)));
        rows.extend(job.rows);
    }
    let inputs = collate(&rows);
    let output = model.run(&inputs)?;
    output.check(&inputs)?;
    let mut scored = rows
        .iter()
        .zip(selections)
        .enumerate()
        .map(|(b, (row, selection))| {
            let start = b * inputs.candidates;
            let logits = &output.logits[start..start + row.candidates().len()];
            score_row(logits, output.values[b], selection)
        });
    Ok(sizes
        .into_iter()
        .map(|size| scored.by_ref().take(size).collect())
        .collect())
}
