use std::convert::Infallible;
use std::time::Duration;

use hyper::body::to_bytes;
use hyper::header::CONTENT_LENGTH;
use hyper::{Body, Request, Response, StatusCode};
use mtg_server_sdk::server::body::{boxed, BoxBody};
use tower::{service_fn, Layer, ServiceExt};

use super::BodyLimitLayer;

const LIMIT: usize = 16;
/// Long enough that no test here times out.
const READ_TIMEOUT: Duration = Duration::from_secs(10);

/// Answers with the number of body bytes it received.
async fn echo_length(request: Request<Body>) -> Result<Response<BoxBody>, Infallible> {
    let bytes = to_bytes(request.into_body()).await.unwrap();
    Ok(Response::new(boxed(Body::from(bytes.len().to_string()))))
}

async fn send(request: Request<Body>) -> (StatusCode, String) {
    let service = BodyLimitLayer::new(LIMIT, READ_TIMEOUT).layer(service_fn(echo_length));
    let response = service.oneshot(request).await.unwrap();
    let status = response.status();
    let body = to_bytes(response.into_body()).await.unwrap();
    (status, String::from_utf8(body.to_vec()).unwrap())
}

fn request_with(body: Body) -> Request<Body> {
    Request::new(body)
}

#[tokio::test]
async fn a_body_at_the_limit_reaches_the_service_intact() {
    let (status, body) = send(request_with(Body::from(vec![b'x'; LIMIT]))).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, LIMIT.to_string());
}

#[tokio::test]
async fn a_body_over_the_limit_is_rejected() {
    let (status, _) = send(request_with(Body::from(vec![b'x'; LIMIT + 1]))).await;

    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn a_declared_length_over_the_limit_is_rejected_without_reading() {
    let mut request = request_with(Body::empty());
    request
        .headers_mut()
        .insert(CONTENT_LENGTH, (LIMIT + 1).to_string().parse().unwrap());

    let (status, _) = send(request).await;

    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn a_chunked_body_over_the_limit_is_rejected() {
    let (mut sender, body) = Body::channel();
    tokio::spawn(async move {
        for _ in 0..=LIMIT {
            if sender.send_data("x".into()).await.is_err() {
                return;
            }
        }
    });

    let (status, _) = send(request_with(body)).await;

    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn an_aborted_body_is_a_bad_request() {
    let (sender, body) = Body::channel();
    sender.abort();

    let (status, _) = send(request_with(body)).await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
}
