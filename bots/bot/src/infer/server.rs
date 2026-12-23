//! The `Policy` gRPC service and the process that hosts it: the listener,
//! the `latest.json` watcher and the metrics reporter.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, Context};
use mtg_bots_contract::episode::CheckpointId;
use mtg_bots_contract::ids::Tables;
use tokio::sync::oneshot;
use tokio::task::{JoinHandle, JoinSet};
use tokio::time::{interval, MissedTickBehavior};
use tonic::transport::server::TcpIncoming;
use tonic::transport::{Error as TransportError, Server};
use tonic::{Request, Response, Status};

use crate::infer::batcher::Job;
use crate::infer::config::InferConfig;
use crate::infer::error::ServiceError;
use crate::infer::loader::CheckpointSource;
use crate::infer::metrics::{emf, Metrics};
use crate::infer::proto::policy_server::{Policy, PolicyServer};
use crate::infer::proto::{self, ActRequest, ActResponse, Empty, SessionList};
use crate::infer::request::decode;
use crate::infer::scoring::{RowResult, Selection};
use crate::infer::sessions::{SessionSettings, Sessions};
use crate::infer::watcher::watch;

/// The names the background tasks return when they end.
mod task {
    pub const WATCHER: &str = "the latest.json watcher";
    pub const REPORTER: &str = "the metrics reporter";
}

pub struct PolicyService {
    sessions: Arc<Sessions>,
    tables: &'static Tables,
    metrics: Arc<Metrics>,
}

fn row_result(result: RowResult) -> proto::RowResult {
    let result = match result {
        Ok(act) => proto::row_result::Result::Act(proto::RowAct {
            action: u32::from(act.action),
            logp: act.logp,
            value: act.value,
        }),
        Err(error) => proto::row_result::Result::Error(error.to_string()),
    };
    proto::RowResult {
        result: Some(result),
    }
}

impl PolicyService {
    pub fn new(sessions: Arc<Sessions>, tables: &'static Tables, metrics: Arc<Metrics>) -> Self {
        Self {
            sessions,
            tables,
            metrics,
        }
    }

    pub async fn act(&self, request: ActRequest) -> Result<ActResponse, ServiceError> {
        let started = Instant::now();
        let response = self.serve(request).await;
        self.metrics.request_served(started.elapsed());
        response
    }

    async fn serve(&self, request: ActRequest) -> Result<ActResponse, ServiceError> {
        let checkpoint: CheckpointId = request
            .checkpoint_id
            .parse()
            .map_err(ServiceError::CheckpointId)?;
        let observations =
            decode(&request.observations, self.tables).map_err(ServiceError::Observations)?;
        let selection = if request.greedy {
            Selection::Greedy
        } else {
            Selection::Sample(request.uniforms)
        };
        let job = Job::new(observations.rows, selection)?;
        let resident = self.sessions.resolve(&checkpoint).await?;
        resident
            .stamp()
            .serves(&observations.stamp, self.tables)
            .map_err(|source| ServiceError::StampDiffers {
                checkpoint: checkpoint.clone(),
                source,
            })?;
        let results = resident.batcher().submit(job).await?;
        Ok(ActResponse {
            results: results.into_iter().map(row_result).collect(),
            policy_version: checkpoint.policy_version(),
        })
    }

    pub fn session_list(&self) -> SessionList {
        SessionList {
            sessions: self
                .sessions
                .list()
                .iter()
                .map(|resident| proto::Session {
                    checkpoint_id: resident.checkpoint().to_string(),
                    policy_version: resident.checkpoint().policy_version(),
                })
                .collect(),
        }
    }
}

#[tonic::async_trait]
impl Policy for PolicyService {
    async fn act(&self, request: Request<ActRequest>) -> Result<Response<ActResponse>, Status> {
        Ok(Response::new(
            PolicyService::act(self, request.into_inner()).await?,
        ))
    }

    async fn sessions(&self, _: Request<Empty>) -> Result<Response<SessionList>, Status> {
        Ok(Response::new(self.session_list()))
    }
}

fn timestamp_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
        })
}

async fn report(metrics: Arc<Metrics>, every: Duration) {
    let mut ticks = interval(every);
    ticks.set_missed_tick_behavior(MissedTickBehavior::Skip);
    ticks.tick().await;
    loop {
        ticks.tick().await;
        println!("{}", emf(&metrics.take(), timestamp_ms()));
    }
}

/// Waits for the first of `tasks` to end, and says which one ended or how.
/// The background tasks loop until the service stops, so any end is a
/// failure. A panic ends only the task it happens in, and without this the
/// process would go on serving with no watcher or no metrics.
pub async fn first_ended(tasks: &mut JoinSet<&'static str>) -> anyhow::Error {
    match tasks.join_next().await {
        Some(Ok(name)) => anyhow!("{name} stopped"),
        Some(Err(error)) => anyhow!("a background task failed: {error}"),
        None => anyhow!("the service has no background tasks"),
    }
}

/// A started service. Dropping it does not stop the listener; call
/// `shutdown`.
pub struct RunningServer {
    local_addr: SocketAddr,
    metrics: Arc<Metrics>,
    sessions: Arc<Sessions>,
    stop: oneshot::Sender<()>,
    server: JoinHandle<Result<(), TransportError>>,
    background: JoinSet<&'static str>,
}

impl RunningServer {
    pub fn local_addr(&self) -> SocketAddr {
        self.local_addr
    }

    pub fn metrics(&self) -> &Arc<Metrics> {
        &self.metrics
    }

    pub fn sessions(&self) -> &Arc<Sessions> {
        &self.sessions
    }

    /// The error that ends the service when the watcher or the reporter
    /// stops.
    pub async fn failed(&mut self) -> anyhow::Error {
        first_ended(&mut self.background).await
    }

    /// Stops accepting requests, waits for the ones in flight and stops the
    /// watcher and the reporter.
    pub async fn shutdown(mut self) -> anyhow::Result<()> {
        let _ = self.stop.send(());
        self.background.abort_all();
        self.server
            .await
            .context("the gRPC server task panicked")??;
        Ok(())
    }
}

/// Loads the latest checkpoint, if there is one, and starts listening.
pub async fn start(
    config: &InferConfig,
    source: Arc<dyn CheckpointSource>,
) -> anyhow::Result<RunningServer> {
    let tables = Tables::embedded();
    let metrics = Arc::new(Metrics::default());
    let settings = SessionSettings {
        batch: config.batch,
        resident: config.resident_sessions,
        parity: config.parity,
    };
    let sessions = Arc::new(Sessions::new(source, tables, settings, metrics.clone()));
    if let Err(error) = sessions.refresh().await {
        tracing::error!(%error, "the latest checkpoint was rejected at start");
    }
    let incoming = TcpIncoming::bind(config.bind.get())
        .with_context(|| format!("cannot listen on {}", config.bind.get()))?
        .with_nodelay(Some(true));
    let local_addr = incoming.local_addr()?;
    let service = PolicyServer::new(PolicyService::new(
        sessions.clone(),
        tables,
        metrics.clone(),
    ))
    .max_decoding_message_size(config.max_message_bytes)
    .max_encoding_message_size(config.max_message_bytes);
    let (stop, stopped) = oneshot::channel::<()>();
    let server = tokio::spawn(
        Server::builder()
            .add_service(service)
            .serve_with_incoming_shutdown(incoming, async {
                let _ = stopped.await;
            }),
    );
    let mut background = JoinSet::new();
    let (watched, poll) = (sessions.clone(), config.poll_interval);
    background.spawn(async move {
        watch(watched, poll).await;
        task::WATCHER
    });
    let (reported, every) = (metrics.clone(), config.metrics_interval);
    background.spawn(async move {
        report(reported, every).await;
        task::REPORTER
    });
    tracing::info!(%local_addr, "the policy service is listening");
    Ok(RunningServer {
        local_addr,
        metrics,
        sessions,
        stop,
        server,
        background,
    })
}
