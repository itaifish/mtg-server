use std::convert::Infallible;
use std::future::Future;
use std::mem;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use hyper::body::HttpBody;
use hyper::header::CONTENT_LENGTH;
use hyper::{Body, Request, Response, StatusCode};
use mtg_server_sdk::server::body::{boxed, BoxBody};
use tokio::time::timeout;
use tower::{Layer, Service};

/// The largest request the server reads. A CreateGame request with the
/// largest decklist and sideboard the model allows is about 50 KiB.
pub const MAX_REQUEST_BODY_BYTES: usize = 64 * 1024;

/// The longest the server waits for a whole request body. A client that
/// sends slower than this holds a task for nothing.
pub const BODY_READ_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RejectedBody {
    TooLarge,
    Unreadable,
    TimedOut,
}

impl RejectedBody {
    fn response(self) -> Response<BoxBody> {
        let (status, message) = match self {
            Self::TooLarge => (StatusCode::PAYLOAD_TOO_LARGE, "request body is too large"),
            Self::Unreadable => (StatusCode::BAD_REQUEST, "request body could not be read"),
            Self::TimedOut => (
                StatusCode::REQUEST_TIMEOUT,
                "request body was not sent in time",
            ),
        };
        let mut response = Response::new(boxed(Body::from(message)));
        *response.status_mut() = status;
        response
    }
}

/// Reads each request body into memory, up to a size limit and a time
/// limit, before the service sees it. A larger body gets a 413 response and
/// a slower one gets a 408 response.
#[derive(Debug, Clone, Copy)]
pub struct BodyLimitLayer {
    max_bytes: usize,
    read_timeout: Duration,
}

impl BodyLimitLayer {
    pub fn new(max_bytes: usize, read_timeout: Duration) -> Self {
        Self {
            max_bytes,
            read_timeout,
        }
    }
}

impl<S> Layer<S> for BodyLimitLayer {
    type Service = BodyLimit<S>;

    fn layer(&self, inner: S) -> Self::Service {
        BodyLimit {
            inner,
            max_bytes: self.max_bytes,
            read_timeout: self.read_timeout,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BodyLimit<S> {
    inner: S,
    max_bytes: usize,
    read_timeout: Duration,
}

type ResponseFuture = Pin<Box<dyn Future<Output = Result<Response<BoxBody>, Infallible>> + Send>>;

impl<S> Service<Request<Body>> for BodyLimit<S>
where
    S: Service<Request<Body>, Response = Response<BoxBody>, Error = Infallible>
        + Clone
        + Send
        + 'static,
    S::Future: Send,
{
    type Response = Response<BoxBody>;
    type Error = Infallible;
    type Future = ResponseFuture;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, request: Request<Body>) -> Self::Future {
        // The clone has not been polled for readiness, so the ready service
        // handles this request and the clone stays for the next one.
        let clone = self.inner.clone();
        let mut inner = mem::replace(&mut self.inner, clone);
        let max_bytes = self.max_bytes;
        let read_timeout = self.read_timeout;
        Box::pin(async move {
            match read_limited(request, max_bytes, read_timeout).await {
                Ok(request) => inner.call(request).await,
                Err(rejected) => Ok(rejected.response()),
            }
        })
    }
}

fn declared_length(request: &Request<Body>) -> Option<usize> {
    request
        .headers()
        .get(CONTENT_LENGTH)?
        .to_str()
        .ok()?
        .parse()
        .ok()
}

async fn read_limited(
    request: Request<Body>,
    max_bytes: usize,
    read_timeout: Duration,
) -> Result<Request<Body>, RejectedBody> {
    if declared_length(&request).is_some_and(|length| length > max_bytes) {
        return Err(RejectedBody::TooLarge);
    }

    let (parts, body) = request.into_parts();
    let bytes = timeout(read_timeout, read_body(body, max_bytes))
        .await
        .map_err(|_| RejectedBody::TimedOut)??;
    Ok(Request::from_parts(parts, Body::from(bytes)))
}

async fn read_body(mut body: Body, max_bytes: usize) -> Result<Vec<u8>, RejectedBody> {
    let mut bytes = Vec::new();
    while let Some(chunk) = body.data().await {
        let chunk = chunk.map_err(|_| RejectedBody::Unreadable)?;
        if bytes.len() + chunk.len() > max_bytes {
            return Err(RejectedBody::TooLarge);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_timeout;
