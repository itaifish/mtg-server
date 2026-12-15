use std::convert::Infallible;
use std::future::Future;
use std::mem;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use hyper::{Request, Response, StatusCode};
use mtg_server_sdk::server::extension::{
    ModeledErrorExtension, OperationExtension, RuntimeErrorExtension,
};
use tower::{Layer, Service};
use tracing::{info, info_span, Instrument};
use uuid::Uuid;

use super::emf::MetricRecord;
use super::game_id::game_id_from_path;
use super::metrics::{
    FAULTS, LATENCY, OPERATION_DIMENSION, REQUESTS, REQUEST_DIMENSION_SETS, STAGE_DIMENSION,
    STATUS_DIMENSION,
};
use super::signals::{collect, SignalCounts};
use super::Telemetry;

pub const REQUEST_SPAN: &str = "request";
pub const REQUEST_COMPLETED_MESSAGE: &str = "request completed";
/// The operation of a request that matched no route, or that the body limit
/// rejected before routing.
pub const UNKNOWN_OPERATION: &str = "Unknown";
pub const REQUEST_ID_PROPERTY: &str = "RequestId";
const MILLIS_PER_SECOND: f64 = 1000.0;

/// What one request did, read from the response the service returned.
#[derive(Debug, Clone)]
pub struct RequestOutcome {
    pub request_id: Uuid,
    pub game_id: Option<Uuid>,
    pub operation: &'static str,
    pub status: StatusCode,
    pub error: Option<String>,
    pub latency: Duration,
    pub signals: SignalCounts,
}

impl RequestOutcome {
    fn latency_millis(&self) -> f64 {
        self.latency.as_secs_f64() * MILLIS_PER_SECOND
    }

    pub fn metric_record(&self, stage: &str) -> MetricRecord {
        let fault = if self.status.is_server_error() {
            1.0
        } else {
            0.0
        };
        let mut record = MetricRecord::new(REQUEST_DIMENSION_SETS)
            .dimension(STAGE_DIMENSION, stage)
            .dimension(OPERATION_DIMENSION, self.operation)
            .dimension(STATUS_DIMENSION, self.status.as_str())
            .property(REQUEST_ID_PROPERTY, self.request_id.to_string())
            .value(REQUESTS, 1.0)
            .value(FAULTS, fault)
            .value(LATENCY, self.latency_millis());
        for (metric, count) in self.signals.metric_values() {
            record = record.value(metric, f64::from(count));
        }
        record
    }

    fn log(&self) {
        info!(
            operation = self.operation,
            status = self.status.as_u16(),
            latency_ms = self.latency_millis(),
            error = self.error.as_deref(),
            "{REQUEST_COMPLETED_MESSAGE}"
        );
    }
}

fn read_outcome<B>(
    response: &Response<B>,
    request_id: Uuid,
    game_id: Option<Uuid>,
    latency: Duration,
    signals: SignalCounts,
) -> RequestOutcome {
    let extensions = response.extensions();
    let operation = extensions
        .get::<OperationExtension>()
        .map_or(UNKNOWN_OPERATION, |operation| operation.0.name());
    let error = extensions
        .get::<ModeledErrorExtension>()
        .map(|error| (**error).to_string())
        .or_else(|| {
            extensions
                .get::<RuntimeErrorExtension>()
                .map(|error| (**error).clone())
        });
    RequestOutcome {
        request_id,
        game_id,
        operation,
        status: response.status(),
        error,
        latency,
        signals,
    }
}

/// Gives each request an id and a span, then logs and emits metrics for it
/// once the response is ready.
#[derive(Clone)]
pub struct TelemetryLayer {
    telemetry: Arc<Telemetry>,
}

impl TelemetryLayer {
    pub fn new(telemetry: Arc<Telemetry>) -> Self {
        Self { telemetry }
    }
}

impl<S> Layer<S> for TelemetryLayer {
    type Service = TelemetryService<S>;

    fn layer(&self, inner: S) -> Self::Service {
        TelemetryService {
            inner,
            telemetry: self.telemetry.clone(),
        }
    }
}

#[derive(Clone)]
pub struct TelemetryService<S> {
    inner: S,
    telemetry: Arc<Telemetry>,
}

type ResponseFuture<B> = Pin<Box<dyn Future<Output = Result<Response<B>, Infallible>> + Send>>;

impl<S, ReqBody, ResBody> Service<Request<ReqBody>> for TelemetryService<S>
where
    S: Service<Request<ReqBody>, Response = Response<ResBody>, Error = Infallible>
        + Clone
        + Send
        + 'static,
    S::Future: Send,
    ReqBody: Send + 'static,
    ResBody: Send + 'static,
{
    type Response = Response<ResBody>;
    type Error = Infallible;
    type Future = ResponseFuture<ResBody>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, request: Request<ReqBody>) -> Self::Future {
        // The clone has not been polled for readiness, so the ready service
        // handles this request and the clone stays for the next one.
        let clone = self.inner.clone();
        let mut inner = mem::replace(&mut self.inner, clone);
        let telemetry = self.telemetry.clone();
        let request_id = Uuid::new_v4();
        let game_id = game_id_from_path(request.uri().path());
        let span = info_span!(
            REQUEST_SPAN,
            request_id = %request_id,
            game_id = game_id.map(display)
        );
        let started = Instant::now();
        Box::pin(async move {
            let (result, signals) = collect(inner.call(request).instrument(span.clone())).await;
            let response = match result {
                Ok(response) => response,
                Err(never) => match never {},
            };
            let outcome = read_outcome(&response, request_id, game_id, started.elapsed(), signals);
            span.in_scope(|| outcome.log());
            telemetry.record_request(&outcome, Instant::now());
            Ok(response)
        })
    }
}
