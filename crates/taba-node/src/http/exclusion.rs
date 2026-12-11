//! The operator's forced exclusion of a node (doc 07, "Losing two nodes in a row"), on the operations API (no
//! token, only the IPs of `operations.allowed-ips`, `admin` category of the rate limit) and, for the root token,
//! on the client API (`http::nodes`).
//!
//! | Route | What it does |
//! |---|---|
//! | `POST /cluster/nodes/{nodeId}/exclude` | Takes a node that does not answer out of the member table without the vote, which cannot close below `cluster.vote.min-voters` healthy nodes (`quorum-lost`). Refused if the node answers |

use axum::extract::{Path, State};
use axum::routing::post;
use axum::{Json, Router};
use serde_json::{Value, json};

use super::AppState;
use super::common::ApiError;
use super::openapi::{AuthErrors, ForcedExclusion, RateLimited};
use crate::core::error::{ErrorCode, ErrorResponse, TabaError};

pub fn routes() -> Router<AppState> {
    Router::new().route("/cluster/nodes/{nodeId}/exclude", post(exclude))
}

/// Takes a node that does not answer out of the cluster **without the vote**: what releases a cluster that lost
/// two nodes in a row and is left with fewer healthy nodes than `cluster.vote.min-voters` (`quorum-lost`), where no
/// exclusion takes effect and the restarted nodes cannot join. The excluded node gets freezing, like one excluded
/// by vote, and its blocks pass to the next nodes of the ring. Refused (`409 cluster.conflict`) when the node that
/// receives the call still reaches the candidate, when the candidate is that node itself, and, with the S3 backup,
/// when the candidate's heartbeat is fresh. **If the node is alive in another partition, both sides go on alone**
/// until they meet again (the reunion, D101).
///
/// Permission: **the root token** only.
#[utoipa::path(
    post,
    path = "/cluster/nodes/{nodeId}/exclude",
    tag = "Cluster",
    operation_id = "forceExcludeNode",
    params(("nodeId" = String, Path, description = "The node `id` (`GET /nodes`).")),
    responses(
        (status = 200, description = "The node is out of the member table.", body = ForcedExclusion),
        (status = 404, description = "`node.not-found`.", body = ErrorResponse),
        (status = 409, description = "`cluster.conflict`: the node answers, is the one called, its S3 heartbeat is fresh, or another member change is under way.", body = ErrorResponse),
        (status = 503, description = "`cluster.node-syncing`, `cluster.registration-failed` or `cluster.commit-timeout`.", body = ErrorResponse),
        AuthErrors, RateLimited
    )
)]
pub(super) async fn exclude(
    State(state): State<AppState>,
    Path(node_id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let Some(replication) = state
        .cluster
        .as_ref()
        .and_then(|cluster| cluster.replication().cloned())
    else {
        return Err(ApiError(TabaError::new(
            ErrorCode::NodeNotFound,
            format!("The cluster has no node {node_id}."),
        )));
    };
    let version = replication.voting.force_exclude(&node_id).await?;
    Ok(Json(
        json!({ "nodeId": node_id, "excluded": true, "tableVersion": version }),
    ))
}
