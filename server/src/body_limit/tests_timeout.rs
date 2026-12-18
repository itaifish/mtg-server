use std::convert::Infallible;
use std::time::Duration;

use hyper::{Body, Request, Response, StatusCode};
use mtg_server_sdk::server::body::{boxed, BoxBody};
use tokio::time::sleep;
use tower::{service_fn, Layer, ServiceExt};

use super::BodyLimitLayer;

const LIMIT: usize = 16;
const READ_TIMEOUT: Duration = Duration::from_millis(100);
/// Sending `LIMIT` bytes this slowly takes longer than `READ_TIMEOUT`, though
/// each byte arrives well inside it.
const DRIP_INTERVAL: Duration = Duration::from_millis(20);

async fn accept(_: Request<Body>) -> Result<Response<BoxBody>, Infallible> {
    Ok(Response::new(boxed(Body::empty())))
}

async fn status_for(body: Body) -> StatusCode {
    let service = BodyLimitLayer::new(LIMIT, READ_TIMEOUT).layer(service_fn(accept));
    service.oneshot(Request::new(body)).await.unwrap().status()
}

#[tokio::test(start_paused = true)]
async fn a_body_that_stops_arriving_times_out() {
    let (_sender, body) = Body::channel();

    assert_eq!(status_for(body).await, StatusCode::REQUEST_TIMEOUT);
}

#[tokio::test(start_paused = true)]
async fn a_body_that_drips_in_slower_than_the_timeout_times_out() {
    let (mut sender, body) = Body::channel();
    tokio::spawn(async move {
        for _ in 0..LIMIT {
            sleep(DRIP_INTERVAL).await;
            if sender.send_data("x".into()).await.is_err() {
                return;
            }
        }
    });

    assert_eq!(status_for(body).await, StatusCode::REQUEST_TIMEOUT);
}
