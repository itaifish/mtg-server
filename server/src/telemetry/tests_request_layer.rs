use std::convert::Infallible;
use std::sync::Arc;
use std::time::Instant;

use hyper::{Body, Request, Response, StatusCode};
use mtg_server_sdk::server::extension::{ModeledErrorExtension, OperationExtension};
use mtg_server_sdk::server::shape_id::ShapeId;
use serde_json::Value;
use tower::{service_fn, Layer, ServiceExt};
use tracing::{error, subscriber};

use super::metrics::{
    ACTIVE_GAMES, DATABASE_ERRORS, FAULTS, LATENCY, REQUESTS, REQUEST_DIMENSION_SETS,
    UNIMPLEMENTED_HITS, VERSION_CONFLICT_RETRIES,
};
use super::request_layer::{TelemetryLayer, REQUEST_ID_PROPERTY, UNKNOWN_OPERATION};
use super::test_support::{capturing_telemetry, signal_subscriber, CapturingSink, TEST_STAGE};
use super::Telemetry;

const GAME_ID: &str = "0b6f1d5c-8f1e-4c35-9a59-4b8a0d6d1a2e";
const SUBMIT_ACTION: ShapeId = ShapeId::new("mtg#SubmitAction", "mtg", "SubmitAction");
const SERVER_ERROR: &str = "ServerError";

fn response(status: StatusCode, operation: Option<ShapeId>) -> Response<Body> {
    let mut response = Response::new(Body::empty());
    *response.status_mut() = status;
    if let Some(operation) = operation {
        response
            .extensions_mut()
            .insert(OperationExtension(operation));
    }
    if status.is_server_error() {
        response
            .extensions_mut()
            .insert(ModeledErrorExtension::new(SERVER_ERROR));
    }
    response
}

async fn send(
    telemetry: Arc<Telemetry>,
    path: &str,
    status: StatusCode,
    operation: Option<ShapeId>,
) -> StatusCode {
    let service = TelemetryLayer::new(telemetry).layer(service_fn(move |_: Request<Body>| {
        let operation = operation.clone();
        async move { Ok::<_, Infallible>(response(status, operation)) }
    }));
    let request = Request::builder().uri(path).body(Body::empty()).unwrap();
    service.oneshot(request).await.unwrap().status()
}

fn only_record(sink: &CapturingSink) -> Value {
    let records = sink.records();
    assert_eq!(records.len(), 1, "{records:?}");
    records.into_iter().next().unwrap()
}

#[tokio::test]
async fn a_server_error_counts_as_a_fault_of_its_operation() {
    let (telemetry, sink) = capturing_telemetry();

    let status = send(
        telemetry,
        &format!("/games/{GAME_ID}/actions"),
        StatusCode::INTERNAL_SERVER_ERROR,
        Some(SUBMIT_ACTION),
    )
    .await;

    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    let record = only_record(&sink);
    assert_eq!(record["Stage"], TEST_STAGE);
    assert_eq!(record["Operation"], "SubmitAction");
    assert_eq!(record["Status"], "500");
    assert_eq!(record[REQUESTS.name], 1.0);
    assert_eq!(record[FAULTS.name], 1.0);
    assert!(record[LATENCY.name].as_f64().unwrap() >= 0.0);
    for metric in [
        VERSION_CONFLICT_RETRIES,
        UNIMPLEMENTED_HITS,
        DATABASE_ERRORS,
    ] {
        assert_eq!(record[metric.name], 0.0, "{}", metric.name);
    }
    assert!(record[REQUEST_ID_PROPERTY].is_string());
}

#[tokio::test]
async fn a_success_is_not_a_fault() {
    let (telemetry, sink) = capturing_telemetry();

    send(telemetry, "/ping", StatusCode::OK, Some(SUBMIT_ACTION)).await;

    assert_eq!(only_record(&sink)[FAULTS.name], 0.0);
}

#[tokio::test]
async fn a_request_with_no_operation_is_unknown() {
    let (telemetry, sink) = capturing_telemetry();

    send(telemetry, "/nowhere", StatusCode::NOT_FOUND, None).await;

    assert_eq!(only_record(&sink)["Operation"], UNKNOWN_OPERATION);
}

#[tokio::test]
async fn the_record_has_a_value_for_every_dimension_it_declares() {
    let (telemetry, sink) = capturing_telemetry();

    send(telemetry, "/ping", StatusCode::OK, Some(SUBMIT_ACTION)).await;

    let record = only_record(&sink);
    for dimension in REQUEST_DIMENSION_SETS.iter().flat_map(|set| set.iter()) {
        assert!(record[*dimension].is_string(), "{dimension}");
    }
}

#[tokio::test]
async fn signals_logged_by_the_service_land_on_its_record() {
    let (telemetry, sink) = capturing_telemetry();
    let _guard = subscriber::set_default(signal_subscriber(Arc::new(CapturingSink::default())));
    let service = TelemetryLayer::new(telemetry).layer(service_fn(|_: Request<Body>| async {
        error!(error = "the cost X", "action reached an unimplemented path");
        Ok::<_, Infallible>(response(
            StatusCode::INTERNAL_SERVER_ERROR,
            Some(SUBMIT_ACTION),
        ))
    }));

    service.oneshot(Request::new(Body::empty())).await.unwrap();

    assert_eq!(only_record(&sink)[UNIMPLEMENTED_HITS.name], 1.0);
}

#[tokio::test]
async fn only_successful_game_requests_count_as_active_games() {
    let (telemetry, sink) = capturing_telemetry();
    let other_game = "1c0e2f3a-9b8d-4e7f-8a6b-5c4d3e2f1a0b";

    send(
        telemetry.clone(),
        &format!("/games/{GAME_ID}"),
        StatusCode::OK,
        Some(SUBMIT_ACTION),
    )
    .await;
    send(
        telemetry.clone(),
        &format!("/games/{other_game}"),
        StatusCode::NOT_FOUND,
        Some(SUBMIT_ACTION),
    )
    .await;
    send(
        telemetry.clone(),
        "/games",
        StatusCode::OK,
        Some(SUBMIT_ACTION),
    )
    .await;
    telemetry.report_active_games_once(Instant::now());

    let records = sink.records();
    let active = records.last().unwrap();
    assert_eq!(active[ACTIVE_GAMES.name], 1.0);
    assert_eq!(active["Stage"], TEST_STAGE);
}
