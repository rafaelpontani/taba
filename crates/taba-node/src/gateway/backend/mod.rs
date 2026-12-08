//! The only door of the gateway into Taba (doc 39): it builds a call to the **client API** and hands it to the same
//! `Router` the `api.port` serves, in the process and without the network. So the authentication, the permissions and
//! prefixes of the token, the rate limit, the drain (with its forward to another node) and the metrics are the ones of
//! every other client, with no code of their own.
//!
//! The call carries the connection address of whoever called the gateway and the client-IP headers the proxy added,
//! so the rate limit still counts by the real client. To become a separate process one day, only this module changes:
//! the in-process call turns into an HTTP call.
//!
//! It knows no protocol: a failure is a [`Failure`] (the status, the Taba error code and the `Retry-After`), and each
//! protocol turns it into its own error (`aws::errors` for SQS and SNS, `amqp` for the reply codes of AMQP).

use std::net::SocketAddr;
use std::sync::Arc;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, Request, header};
use serde_json::Value;
use tower::ServiceExt;

use crate::gateway::stats::{GatewayStats, Protocol};
pub use crate::http::streams::WaitMillis;

/// The largest answer of the client API the gateway reads (a batch of 1000 messages of 5 MB is out of its reach, but a
/// delivery of 10 messages of 1 MiB is not).
const MAX_REPLY: usize = 64 * 1024 * 1024;

/// A call that did not get an answer of the client API, or an answer that is an error: what every protocol needs to build
/// its own error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    /// The HTTP status of the client API (`500` when the call itself could not be made).
    pub status: u16,
    /// The Taba error code (`topic.not-found`); empty when the answer had none.
    pub code: String,
    pub message: String,
    pub retry_after: Option<u64>,
}

impl Failure {
    /// A failure of the gateway itself, not of the client API.
    pub fn internal(message: impl Into<String>) -> Self {
        Self {
            status: 500,
            code: "internal".to_owned(),
            message: message.into(),
            retry_after: None,
        }
    }
}

/// Who is calling: what the client API needs to know about the caller.
#[derive(Clone)]
pub struct Caller {
    /// The Taba token to present, if the credentials file gave one. `None` when the authentication is off.
    pub token: Option<String>,
    /// The connection the AWS client opened to the gateway.
    pub peer: SocketAddr,
    /// The headers a proxy in front of the gateway added to say who the client is (the client-IP rules read them).
    pub forwarded: Vec<(HeaderName, HeaderValue)>,
}

impl Caller {
    /// The caller of a request that arrived at the gateway: only the headers that say where it came from are kept.
    pub fn of(token: Option<String>, peer: SocketAddr, headers: &HeaderMap) -> Self {
        let forwarded = headers
            .iter()
            .filter(|(name, _)| {
                let name = name.as_str();
                name == "x-forwarded-for" || name == "x-real-ip" || name == "forwarded"
            })
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect();
        Self {
            token,
            peer,
            forwarded,
        }
    }
}

/// What the client API answered.
#[derive(Debug)]
pub struct Reply {
    pub status: u16,
    pub body: Vec<u8>,
    pub retry_after: Option<u64>,
    /// The headers of the answer (a stream read says its offsets in them).
    pub headers: HeaderMap,
}

impl Reply {
    /// The body as JSON; an empty body (a `204`) is `null`.
    pub fn json(&self) -> Value {
        if self.body.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&self.body).unwrap_or(Value::Null)
        }
    }

    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// The `code` of a Taba error answer (`topic.not-found`), if the body is one.
    pub fn error_code(&self) -> Option<String> {
        self.json().get("code")?.as_str().map(str::to_owned)
    }

    /// The answer as a [`Failure`]. Only meaningful when [`Self::is_success`] is false.
    pub fn failure(&self) -> Failure {
        let body = self.json();
        Failure {
            status: self.status,
            code: body
                .get("code")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
            message: body
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("The request could not be completed.")
                .to_owned(),
            retry_after: self.retry_after,
        }
    }
}

/// One call to the client API.
pub struct Call<'a> {
    pub method: Method,
    pub path_and_query: &'a str,
    pub content_type: Option<&'a str>,
    pub accept: Option<&'a str>,
    pub body: Vec<u8>,
    /// How long a read of a stream may wait, in milliseconds: the Kafka protocol waits in milliseconds, the client
    /// API in seconds (`waitTime`). Travels in the request's extensions, which only the process can set.
    pub wait_ms: Option<u64>,
}

/// The client API, in the process.
#[derive(Clone)]
pub struct Backend {
    router: Router,
    /// The gateway protocol this backend serves, for the counters.
    protocol: Protocol,
    /// The counters shared by every gateway of the node.
    stats: Arc<GatewayStats>,
}

impl Backend {
    pub fn new(router: Router, protocol: Protocol, stats: Arc<GatewayStats>) -> Self {
        Self {
            router,
            protocol,
            stats,
        }
    }

    /// A backend that does not count, for the tests of the protocols.
    #[cfg(test)]
    pub fn uncounted(router: Router) -> Self {
        Self::new(router, Protocol::Sqs, Arc::new(GatewayStats::default()))
    }

    /// Runs one call. `body` is sent with `content_type` when there is one.
    pub async fn call(
        &self,
        caller: &Caller,
        method: Method,
        path_and_query: &str,
        content_type: Option<&str>,
        body: Vec<u8>,
    ) -> Result<Reply, Failure> {
        self.request(
            caller,
            Call {
                method,
                path_and_query,
                content_type,
                accept: None,
                body,
                wait_ms: None,
            },
        )
        .await
    }

    /// Runs one call with everything a [`Call`] can say.
    pub async fn request(&self, caller: &Caller, call: Call<'_>) -> Result<Reply, Failure> {
        let Call {
            method,
            path_and_query,
            content_type,
            accept,
            body,
            wait_ms,
        } = call;
        // One call to the client API, and a failure when it does not end well (doc 39).
        let counters = self.stats.counters(self.protocol);
        counters.request();
        let mut builder = Request::builder().method(method).uri(path_and_query);
        if let Some(token) = &caller.token {
            builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        if let Some(content_type) = content_type {
            builder = builder.header(header::CONTENT_TYPE, content_type);
        }
        if let Some(accept) = accept {
            builder = builder.header(header::ACCEPT, accept);
        }
        for (name, value) in &caller.forwarded {
            builder = builder.header(name, value);
        }
        let mut request = builder.body(Body::from(body)).map_err(|_| {
            Failure::internal("The gateway could not build a call to the client API.")
        })?;
        request.extensions_mut().insert(ConnectInfo(caller.peer));
        if let Some(ms) = wait_ms {
            request.extensions_mut().insert(WaitMillis(ms));
        }
        let response = match self.router.clone().oneshot(request).await {
            Ok(response) => response,
            Err(never) => match never {},
        };
        let (parts, body) = response.into_parts();
        let body = match to_bytes(body, MAX_REPLY).await {
            Ok(body) => body,
            Err(_) => {
                counters.error();
                return Err(Failure::internal(
                    "The answer of the client API is too large.",
                ));
            }
        };
        let retry_after = parts
            .headers
            .get(header::RETRY_AFTER)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.trim().parse::<u64>().ok());
        let reply = Reply {
            status: parts.status.as_u16(),
            body: body.to_vec(),
            retry_after,
            headers: parts.headers,
        };
        if !reply.is_success() {
            counters.error();
        }
        Ok(reply)
    }

    /// A call with a JSON body (or none).
    pub async fn json(
        &self,
        caller: &Caller,
        method: Method,
        path_and_query: &str,
        body: Option<&Value>,
    ) -> Result<Reply, Failure> {
        match body {
            Some(value) => {
                self.call(
                    caller,
                    method,
                    path_and_query,
                    Some("application/json"),
                    serde_json::to_vec(value).unwrap_or_default(),
                )
                .await
            }
            None => {
                self.call(caller, method, path_and_query, None, Vec::new())
                    .await
            }
        }
    }

    /// Like [`Self::json`], but an answer that is an error becomes its [`Failure`] and a success returns the JSON.
    pub async fn ok_json(
        &self,
        caller: &Caller,
        method: Method,
        path_and_query: &str,
        body: Option<&Value>,
    ) -> Result<Value, Failure> {
        let reply = self.json(caller, method, path_and_query, body).await?;
        if reply.is_success() {
            Ok(reply.json())
        } else {
            Err(reply.failure())
        }
    }
}

#[cfg(test)]
mod tests;
