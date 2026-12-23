//! The authentication of a long connection (doc 39, "Authentication of a long connection"; RMQ-06, RMQ-24): the
//! password the client opens the connection with is a Taba token, checked once at the opening through `GET /auth/me`
//! of the client API, and again from time to time while the connection lives. The calls that go through the client
//! API (publish, ack, declare) carry the token and are checked there; what does not (the deliveries pushed by the stream
//! core) is checked here, against the permissions and the topic prefixes `/auth/me` answered.

use std::net::SocketAddr;

use axum::http::Method;
use serde_json::Value;

use crate::gateway::backend::{Backend, Caller, Failure};

/// Who opened the connection, as the client API sees the token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    /// The token's id, for the logs; `None` for the root token and with the authentication off.
    pub id: Option<String>,
    pub permissions: Vec<String>,
    /// Empty reaches every topic.
    pub prefixes: Vec<String>,
}

impl Identity {
    pub fn allows(&self, permission: &str) -> bool {
        self.permissions.iter().any(|p| p == permission)
    }

    /// The same rule as the client API: a topic is reached when it starts with one of the prefixes.
    pub fn reaches(&self, topic: &str) -> bool {
        self.prefixes.is_empty() || self.prefixes.iter().any(|p| topic.starts_with(p.as_str()))
    }

    /// May the connection receive the messages of `topic` without asking the client API at each delivery?
    pub fn may_consume(&self, topic: &str) -> bool {
        self.allows("consume") && self.reaches(topic)
    }

    pub fn may_publish(&self, topic: &str) -> bool {
        self.allows("publish") && self.reaches(topic)
    }

    fn from_me(body: &Value) -> Self {
        let list = |key: &str| -> Vec<String> {
            body.get(key)
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default()
        };
        Self {
            id: body.get("id").and_then(Value::as_str).map(str::to_owned),
            permissions: list("permissions"),
            prefixes: list("topicPrefixes"),
        }
    }
}

/// The caller every call of the connection is made as.
pub fn caller(token: Option<String>, peer: SocketAddr) -> Caller {
    Caller {
        token,
        peer,
        forwarded: Vec::new(),
    }
}

/// Checks the token of a connection: the identity, or the failure of the client API (`401` for a missing, wrong,
/// revoked or expired token; with the authentication off, any token passes). The token never goes to the logs.
pub async fn authenticate(backend: &Backend, caller: &Caller) -> Result<Identity, Failure> {
    let me = backend
        .ok_json(caller, Method::GET, "/auth/me", None)
        .await?;
    Ok(Identity::from_me(&me))
}

#[cfg(test)]
mod tests;
