use std::convert::Infallible;
use std::future::Future;
use std::mem;
use std::pin::Pin;
use std::task::{Context, Poll};

use hyper::body::HttpBody;
use hyper::header::CONTENT_LENGTH;
use hyper::{Body, Request, Response, StatusCode};
use mtg_server_sdk::server::body::{boxed, BoxBody};
use tower::{Layer, Service};

/// The largest request the server reads. A CreateGame request with the
/// largest decklist and sideboard the model allows is about 50 KiB.
pub const MAX_REQUEST_BODY_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RejectedBody {
    TooLarge,
    Unreadable,
}

impl RejectedBody {
    fn response(self) -> Response<BoxBody> {
        let (status, message) = match self {
            Self::TooLarge => (StatusCode::PAYLOAD_TOO_LARGE, "request body is too large"),
            Self::Unreadable => (StatusCode::BAD_REQUEST, "request body could not be read"),
        };
        let mut response = Response::new(boxed(Body::from(message)));
        *response.status_mut() = status;
        response
    }
}

/// Reads each request body into memory, up to a size limit, before the
/// service sees it. A larger body gets a 413 response.
#[derive(Debug, Clone, Copy)]
pub struct BodyLimitLayer {
    max_bytes: usize,
}

impl BodyLimitLayer {
    pub fn new(max_bytes: usize) -> Self {
        Self { max_bytes }
    }
}

impl<S> Layer<S> for BodyLimitLayer {
    type Service = BodyLimit<S>;

    fn layer(&self, inner: S) -> Self::Service {
        BodyLimit {
            inner,
            max_bytes: self.max_bytes,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BodyLimit<S> {
    inner: S,
    max_bytes: usize,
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
        Box::pin(async move {
            match read_limited(request, max_bytes).await {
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
) -> Result<Request<Body>, RejectedBody> {
    if declared_length(&request).is_some_and(|length| length > max_bytes) {
        return Err(RejectedBody::TooLarge);
    }

    let (parts, mut body) = request.into_parts();
    let mut bytes = Vec::new();
    while let Some(chunk) = body.data().await {
        let chunk = chunk.map_err(|_| RejectedBody::Unreadable)?;
        if bytes.len() + chunk.len() > max_bytes {
            return Err(RejectedBody::TooLarge);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(Request::from_parts(parts, Body::from(bytes)))
}

#[cfg(test)]
mod tests;
