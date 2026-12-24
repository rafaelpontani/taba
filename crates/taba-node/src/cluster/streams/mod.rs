//! The stream engine (`engine::log`, doc 53) on the cluster: where a partition lives is the ring of the member table
//! ([`ClusterPlacement`]), and a call to another node's engine goes through the cluster port
//! ([`ClusterRemote`]: `POST /cluster/streams/call` and `/cluster/streams/fetch`, served by the replication handler).

#[cfg(test)]
mod tests;

use std::sync::{Arc, Weak};
use std::time::Duration;

use futures_util::future::BoxFuture;

use super::protocol::{Request, Response};
use super::service::ClusterService;
use super::transport::CallError;
use crate::core::error::{ErrorCode, TabaError};
use crate::engine::log::{
    FetchReply, FetchRequest, Placement, Remote, StreamCall, StreamReply, Streams,
};

/// The owners of a partition's position on the ring, primary first; the epoch is the table's version.
pub struct ClusterPlacement {
    service: Weak<ClusterService>,
}

impl ClusterPlacement {
    pub fn new(service: &Arc<ClusterService>) -> Self {
        Self {
            service: Arc::downgrade(service),
        }
    }
}

impl Placement for ClusterPlacement {
    fn owners(&self, position: u64) -> Vec<String> {
        self.service
            .upgrade()
            .and_then(|service| service.owners_of(position).ok())
            .map(|members| members.into_iter().map(|m| m.node_id).collect())
            .unwrap_or_default()
    }

    fn epoch(&self) -> u64 {
        self.service
            .upgrade()
            .and_then(|service| service.membership().version())
            .unwrap_or(0)
    }

    fn members(&self) -> Vec<String> {
        self.service
            .upgrade()
            .and_then(|service| service.membership().table())
            .map(|table| table.members.into_iter().map(|m| m.node_id).collect())
            .unwrap_or_default()
    }

    fn quorum(&self) -> usize {
        self.service
            .upgrade()
            .map_or(1, |service| service.rules().quorum.max(1) as usize)
    }
}

/// The calls to another node's stream engine through the cluster port.
pub struct ClusterRemote {
    service: Weak<ClusterService>,
    /// What a call waits for besides its own wait: the quorum of a publication (`write.commit-timeout`).
    commit_timeout: Duration,
}

impl ClusterRemote {
    pub fn new(service: &Arc<ClusterService>, commit_timeout: Duration) -> Self {
        Self {
            service: Arc::downgrade(service),
            commit_timeout,
        }
    }

    async fn send(
        &self,
        node: &str,
        request: Request,
        wait: Duration,
    ) -> Result<Response, TabaError> {
        let service = self.service.upgrade().ok_or_else(unreachable)?;
        let member = service
            .membership()
            .members_of(&[node])
            .and_then(|mut members| members.pop())
            .ok_or_else(unreachable)?;
        let timeout = service.rules().call_timeout + self.commit_timeout + wait;
        service
            .call_peer(&member, request, timeout)
            .await
            .map_err(answer_of)
    }
}

/// What a failed call says to whoever asked. That the other node does not know this one as a member (it was excluded a
/// moment ago, or the change has not arrived there) is between the nodes: for the client, the primary did not answer.
fn answer_of(error: CallError) -> TabaError {
    match error {
        CallError::Remote(error)
            if !matches!(
                error.code,
                ErrorCode::ClusterNotMember | ErrorCode::ClusterWrongNode
            ) =>
        {
            error
        }
        _ => unreachable(),
    }
}

/// The partition's primary did not answer: the client tries again (the ring moves the partition when the node
/// leaves).
fn unreachable() -> TabaError {
    TabaError::new(
        ErrorCode::StreamPrimaryUnavailable,
        "The partition's primary node did not answer; try again.",
    )
    .with_retry_after(1)
}

/// How long the call itself may wait on the other node (a long-polling read).
fn wait_of(call: &StreamCall) -> Duration {
    match call {
        StreamCall::Read(request) => Duration::from_millis(request.wait_ms),
        StreamCall::GroupRead(request) => Duration::from_millis(request.wait_ms),
        StreamCall::Coordinate(request) => request.wait(),
        _ => Duration::ZERO,
    }
}

impl Remote for ClusterRemote {
    fn call(
        &self,
        node: String,
        call: StreamCall,
    ) -> BoxFuture<'_, Result<StreamReply, TabaError>> {
        Box::pin(async move {
            let wait = wait_of(&call);
            let body = serde_json::to_value(&call).map_err(|_| TabaError::internal())?;
            match self.send(&node, Request::StreamCall(body), wait).await? {
                Response::Json(value) => {
                    serde_json::from_value(value).map_err(|_| TabaError::internal())
                }
                _ => Err(TabaError::internal()),
            }
        })
    }

    fn fetch(
        &self,
        node: String,
        request: FetchRequest,
    ) -> BoxFuture<'_, Result<FetchReply, TabaError>> {
        Box::pin(async move {
            let wait = Duration::from_millis(request.wait_ms);
            match self
                .send(&node, Request::StreamFetch(request), wait)
                .await?
            {
                Response::StreamFetched(reply) => Ok(reply),
                _ => Err(TabaError::internal()),
            }
        })
    }
}

/// The node's side of `POST /cluster/streams/call`.
pub async fn serve_call(streams: &Streams, body: serde_json::Value) -> Result<Response, TabaError> {
    let call: StreamCall = serde_json::from_value(body).map_err(|e| {
        TabaError::new(
            ErrorCode::ValidationInvalidBody,
            format!("The stream call cannot be read: {e}"),
        )
    })?;
    let reply = streams.handle(call).await?;
    serde_json::to_value(reply)
        .map(Response::Json)
        .map_err(|_| TabaError::internal())
}

/// Hands the stream engine to the cluster: the placement by the ring, the calls through the cluster port, and the
/// replication handler that serves the other nodes' calls.
pub fn attach(service: &Arc<ClusterService>, streams: &Arc<Streams>, commit_timeout: Duration) {
    streams.attach(
        service.node_id(),
        Arc::new(ClusterPlacement::new(service)),
        Arc::new(ClusterRemote::new(service, commit_timeout)),
    );
    if let Some(replication) = service.replication() {
        replication.set_streams(Arc::clone(streams));
    }
}
