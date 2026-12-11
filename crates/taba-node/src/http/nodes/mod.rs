//! The cluster and the nodes in the client API, for the root token (doc 34, D-TUI-3, D-TUI-4 and D-TUI-9):
//! the operations API's routes, which have no token, reachable with one so that a client with a single URL
//! can use them.
//!
//! | Route | Who | What |
//! |---|---|---|
//! | `GET /nodes` | any valid token | the nodes: id, state, drain state, version (no addresses) |
//! | `GET /cluster/status` | root | the same as `GET /health/cluster` |
//! | `GET /cluster/backup` | root | the S3 backup state of every node, consolidated |
//! | `GET /nodes/{nodeId}/metrics` | root | the node's Prometheus text |
//! | `GET /nodes/{nodeId}/gateways` | root | the gateways of one node: on and off, the port, and what each served |
//! | `GET`, `POST`, `DELETE /nodes/{nodeId}/drain` | root | the drain of one node: status, start, return |
//! | `GET /nodes/{nodeId}/backup`, `POST /nodes/{nodeId}/backup/flush` | root | the S3 backup of one node |
//! | `POST /cluster/backup/flush`, `POST /cluster/stop` | root | the whole cluster |
//! | `POST /cluster/restore/force`, `POST /cluster/nodes/{nodeId}/exclude` | root | the forced restoration and the forced exclusion of a node that does not answer |
//!
//! **The node rule** (the same as for a message): the node that receives `/nodes/{nodeId}/...` compares the
//! `nodeId` with its own. If it is that node, it answers from its own data; if not, it calls the node
//! that has the data **once**, on the cluster port (`Request::NodeCall`, members only), and returns the
//! answer as it came. It never forwards a call that was already forwarded; an unknown `nodeId` is
//! `404 node.not-found`, and a node that does not answer is a failure that names it, with no retry.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::response::Response;
use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{Value, json};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::common::ApiError;
use super::consolidate;
use super::openapi::{AuthErrors, ClusterStatus, NodePage, RateLimited};
use super::operations::{self, DrainStatusDto, NodeGatewaysDto, StatusParts};
use super::{AppState, backup, forward};
use crate::cluster::members::Member;
use crate::cluster::protocol::{ForwardRequest, Request as PeerRequest, Response as PeerResponse};
use crate::cluster::service::ClusterService;
use crate::cluster::transport::CallError;
use crate::core::error::ErrorResponse;
use crate::core::error::{ErrorCode, TabaError};
use crate::core::time::format_ms;

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list))
        .routes(routes!(cluster_status))
        .routes(routes!(cluster_backup))
        .routes(routes!(metrics))
        .routes(routes!(gateways))
        .routes(routes!(drain_status, drain_start, drain_cancel))
        .routes(routes!(backup_status))
        .routes(routes!(backup_flush))
}

/// The routes that apply to the whole cluster and have the same name as the operations API's: here behind a
/// token (`admin`, or the root token for the stop and the forced restoration), there on the operations port with
/// none.
pub fn cluster_wide() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(backup::cluster_flush))
        .routes(routes!(backup::cluster_stop))
        .routes(routes!(super::restore::force))
        .routes(routes!(super::exclusion::exclude))
}

fn node_not_found(node_id: &str) -> TabaError {
    TabaError::new(
        ErrorCode::NodeNotFound,
        format!("The cluster has no node {node_id}."),
    )
}

/// Who is in the cluster and in what state, without addresses. A node that does not answer shows up with
/// `reachable: false` and the state the member table has; a node that left by drain shows up as `drained`, in the
/// answer of any node. The numbers are consolidated across the cluster (`partial` and `missingNodes` say if some node
/// did not answer within 5 seconds).
///
/// Permission: any valid token.
#[utoipa::path(
    get,
    path = "/nodes",
    tag = "Cluster",
    operation_id = "listNodes",
    responses(
        (status = 200, description = "The nodes.", body = NodePage),
        AuthErrors, RateLimited
    )
)]
async fn list(State(state): State<AppState>) -> Json<Value> {
    let me = state.node.node_id();
    let table = state.cluster.as_ref().and_then(|c| c.membership().table());
    let (reported, missing) = match (&state.cluster, &table) {
        // A node that left the cluster is not in its own table: it answers for itself.
        (Some(cluster), Some(table)) if table.members.iter().any(|m| m.node_id == me) => {
            operations::ask_members(cluster, &table.members).await
        }
        _ => {
            let parts = StatusParts::of(&state);
            (
                vec![(
                    me.clone(),
                    Some(operations::node_status(&parts, state.cluster.as_deref())),
                )],
                Vec::new(),
            )
        }
    };
    let mut items: Vec<Value> = reported
        .into_iter()
        .map(|(node_id, status)| {
            let member_state = table
                .as_ref()
                .and_then(|t| t.members.iter().find(|m| m.node_id == node_id))
                .map(|m| m.state.as_str());
            let field = |name: &str| {
                status
                    .as_ref()
                    .and_then(|s| s.get(name))
                    .cloned()
                    .unwrap_or(Value::Null)
            };
            json!({
                "nodeId": node_id,
                "self": node_id == me,
                "reachable": status.is_some(),
                "state": if status.is_some() { field("state") } else { json!(member_state) },
                "drainState": field("drainState"),
                "version": field("version"),
                "memberState": member_state,
            })
        })
        .collect();
    if let Some(cluster) = &state.cluster {
        let members = table.as_ref().map(|t| t.members.as_slice()).unwrap_or(&[]);
        for left in departed_everywhere(cluster, members).await {
            items.push(json!({
                "nodeId": left.node_id,
                "self": false,
                "reachable": false,
                "state": "drained",
                "drainState": "drained",
                "version": Value::Null,
                "memberState": Value::Null,
            }));
        }
    }
    let mut out = serde_json::Map::new();
    out.insert(
        "collectedAt".into(),
        json!(format_ms(state.clock.now_millis())),
    );
    out.insert(
        "membersVersion".into(),
        json!(table.map_or(0, |t| t.version)),
    );
    consolidate::put_envelope(&mut out, &missing);
    out.insert("items".into(), Value::Array(items));
    Json(Value::Object(out))
}

/// The nodes that left by drain, **as the whole cluster knows them**: each node only remembers the departures it
/// applied, and a node that returns from a drain comes back as a new node with an empty memory, so the answer would
/// depend on which node received the call. This asks every member (and uses this node's own list), unites them by id
/// and drops the ones that are members now or whose address a member took over (the same machine came back with a
/// new id).
async fn departed_everywhere(cluster: &Arc<ClusterService>, members: &[Member]) -> Vec<Departed> {
    let mut all: Vec<Departed> = cluster
        .membership()
        .departed_members()
        .into_iter()
        .map(|m| Departed {
            node_id: m.node_id,
            addresses: m.addresses,
            port: m.port,
        })
        .collect();
    let others: Vec<Member> = members
        .iter()
        .filter(|m| m.node_id != cluster.node_id())
        .cloned()
        .collect();
    for (_, answer) in consolidate::ask_members(cluster, &others, &PeerRequest::Departed).await {
        if let Ok(PeerResponse::Json(Value::Array(list))) = answer {
            all.extend(
                list.into_iter()
                    .filter_map(|v| serde_json::from_value::<Departed>(v).ok()),
            );
        }
    }
    let mut seen = std::collections::HashSet::new();
    all.retain(|left| {
        let replaced = members.iter().any(|m| {
            m.node_id == left.node_id || (m.addresses == left.addresses && m.port == left.port)
        });
        !replaced && seen.insert(left.node_id.clone())
    });
    all
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Departed {
    node_id: String,
    addresses: Vec<String>,
    port: u16,
}

/// The member the call is for: in the table, or among those that left by drain (to return them).
fn target_of(state: &AppState, node_id: &str) -> Result<Member, TabaError> {
    let cluster = state
        .cluster
        .as_ref()
        .ok_or_else(|| node_not_found(node_id))?;
    let membership = cluster.membership();
    membership
        .table()
        .and_then(|t| t.members.into_iter().find(|m| m.node_id == node_id))
        .or_else(|| {
            membership
                .departed_members()
                .into_iter()
                .find(|m| m.node_id == node_id)
        })
        .ok_or_else(|| node_not_found(node_id))
}

/// Runs the operations route `path_and_query` on node `node_id`: here if it is this node, otherwise once on
/// the node that has it.
async fn on_node(
    state: &AppState,
    node_id: &str,
    method: &str,
    path_and_query: String,
) -> Result<Response, ApiError> {
    let call = ForwardRequest {
        method: method.to_owned(),
        path_and_query,
        headers: Vec::new(),
        body: Vec::new(),
        client_ip: None,
    };
    if node_id == state.node.node_id() {
        let router = operations::local_router(state.clone());
        return Ok(forward::response_of(forward::run(router, call).await?));
    }
    let target = target_of(state, node_id)?;
    let cluster = state
        .cluster
        .as_ref()
        .ok_or_else(|| node_not_found(node_id))?;
    match cluster
        .call_member(&target, PeerRequest::NodeCall(call))
        .await
    {
        Ok(PeerResponse::Forwarded(reply)) => Ok(forward::response_of(reply)),
        Ok(_) => Err(unanswered(node_id, "unexpected response").into()),
        Err(CallError::Remote(error)) => Err(error.into()),
        Err(CallError::Timeout) => Err(TabaError::new(
            ErrorCode::ForwardTimeout,
            format!("Node {node_id} did not answer in time."),
        )
        .into()),
        Err(other) => Err(unanswered(node_id, &other.to_string()).into()),
    }
}

fn unanswered(node_id: &str, why: &str) -> TabaError {
    TabaError::new(
        ErrorCode::ForwardBadGateway,
        format!("Node {node_id} did not answer: {why}."),
    )
}

/// The state and the conditions of the cluster: the `NodeStatus` of every node and the conditions found. It is what
/// `GET /health/cluster` gives on the monitoring port, here behind a token. With `scope=node` only the node that
/// answers is read.
///
/// Permission: `admin`.
#[utoipa::path(
    get,
    path = "/cluster/status",
    tag = "Cluster",
    operation_id = "getClusterStatus",
    params(("scope" = Option<String>, Query, description = "`cluster` (default: asks every node, best-effort) or `node` (the node that answers).")),
    responses(
        (status = 200, description = "The cluster.", body = ClusterStatus),
        (status = 400, description = "`validation.failed`: unknown `scope`.", body = ErrorResponse),
        AuthErrors, RateLimited
    )
)]
async fn cluster_status(
    state: State<AppState>,
    query: Query<HashMap<String, String>>,
) -> Result<Json<Value>, ApiError> {
    operations::cluster_health(state, query).await
}

/// The Prometheus text of one node (what `GET /metrics` gives on that node). The node that receives the call asks the
/// one named, once, on the cluster port.
///
/// Permission: `admin`.
#[utoipa::path(
    get,
    path = "/nodes/{nodeId}/metrics",
    tag = "Cluster",
    operation_id = "getNodeMetrics",
    params(("nodeId" = String, Path, description = "The node `id` (`GET /nodes`).")),
    responses(
        (status = 200, description = "Prometheus text (`text/plain; version=0.0.4`).", body = String, content_type = "text/plain"),
        (status = 404, description = "`node.not-found`, or `route.not-found` with `telemetry.prometheus.enabled` off.", body = ErrorResponse),
        (status = 502, description = "`forward.bad-gateway`: the node did not answer.", body = ErrorResponse),
        (status = 504, description = "`forward.timeout`.", body = ErrorResponse),
        AuthErrors, RateLimited
    )
)]
async fn metrics(
    State(state): State<AppState>,
    Path(node_id): Path<String>,
) -> Result<Response, ApiError> {
    on_node(&state, &node_id, "GET", "/metrics".to_owned()).await
}

/// The gateways of one node (doc 39): which protocols are on, on which port, and what each one served — the
/// connections open and the ones accepted, closed and refused, the calls to the client API and the failures.
/// The node that receives the call asks the one named, once, on the cluster port.
///
/// Permission: `admin`.
#[utoipa::path(
    get,
    path = "/nodes/{nodeId}/gateways",
    tag = "Cluster",
    operation_id = "getNodeGateways",
    params(("nodeId" = String, Path, description = "The node `id` (`GET /nodes`).")),
    responses(
        (status = 200, description = "The gateways of the node, one entry per protocol.", body = NodeGatewaysDto),
        (status = 404, description = "`node.not-found`.", body = ErrorResponse),
        (status = 502, description = "`forward.bad-gateway`: the node did not answer.", body = ErrorResponse),
        (status = 504, description = "`forward.timeout`.", body = ErrorResponse),
        AuthErrors, RateLimited
    )
)]
async fn gateways(
    State(state): State<AppState>,
    Path(node_id): Path<String>,
) -> Result<Response, ApiError> {
    on_node(&state, &node_id, "GET", "/node/gateways".to_owned()).await
}

/// The S3 backup state of **every** node, each as `GET /nodes/{nodeId}/backup` gives it, with the envelope of the
/// consolidated reads (`partial`, `missingNodes`).
///
/// Permission: `admin`.
#[utoipa::path(
    get,
    path = "/cluster/backup",
    tag = "Cluster",
    operation_id = "getClusterBackup",
    responses(
        (status = 200, description = "`collectedAt`, `partial`, `missingNodes` and `nodes`, one backup state per node.", body = Object),
        (status = 422, description = "`backup.not-configured`.", body = ErrorResponse),
        AuthErrors, RateLimited
    )
)]
async fn cluster_backup(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let backup = state
        .backup
        .as_ref()
        .ok_or_else(crate::cluster::backup::not_configured)?;
    let answers = match consolidate::ask_all(&state, &PeerRequest::BackupStatus).await {
        Some(answers) => answers,
        None => vec![(
            state.node.node_id(),
            Ok(PeerResponse::Backup(backup.status().to_json())),
        )],
    };
    let missing = consolidate::missing_of(&answers);
    let nodes: Vec<Value> = answers
        .into_iter()
        .filter_map(|(node_id, answer)| match answer {
            Ok(PeerResponse::Backup(Value::Object(mut report))) => {
                report.insert("nodeId".into(), json!(node_id));
                Some(Value::Object(report))
            }
            _ => None,
        })
        .collect();
    let mut out = serde_json::Map::new();
    out.insert(
        "collectedAt".into(),
        json!(format_ms(state.clock.now_millis())),
    );
    consolidate::put_envelope(&mut out, &missing);
    out.insert("nodes".into(), Value::Array(nodes));
    Ok(Json(Value::Object(out)))
}

/// The drain progress of one node.
///
/// Permission: `admin`.
#[utoipa::path(
    get,
    path = "/nodes/{nodeId}/drain",
    tag = "Cluster",
    operation_id = "getNodeDrain",
    params(("nodeId" = String, Path, description = "The node `id` (`GET /nodes`).")),
    responses(
        (status = 200, description = "The drain status.", body = DrainStatusDto),
        (status = 404, description = "`node.not-found`.", body = ErrorResponse),
        (status = 502, description = "`forward.bad-gateway`: the node did not answer.", body = ErrorResponse),
        (status = 504, description = "`forward.timeout`.", body = ErrorResponse),
        AuthErrors, RateLimited
    )
)]
async fn drain_status(
    State(state): State<AppState>,
    Path(node_id): Path<String>,
) -> Result<Response, ApiError> {
    on_node(&state, &node_id, "GET", "/node/drain".to_owned()).await
}

/// Puts one node into drain: it stops receiving client calls (it forwards them to another node), moves its messages
/// from memory to disk and leaves the cluster. The node **stays up** until the process is stopped.
///
/// Permission: `admin`.
#[utoipa::path(
    post,
    path = "/nodes/{nodeId}/drain",
    tag = "Cluster",
    operation_id = "startNodeDrain",
    params(("nodeId" = String, Path, description = "The node `id` (`GET /nodes`).")),
    responses(
        (status = 202, description = "The drain started.", body = DrainStatusDto),
        (status = 200, description = "The node was already in drain.", body = DrainStatusDto),
        (status = 404, description = "`node.not-found`.", body = ErrorResponse),
        (status = 502, description = "`forward.bad-gateway`: the node did not answer.", body = ErrorResponse),
        (status = 504, description = "`forward.timeout`.", body = ErrorResponse),
        AuthErrors, RateLimited
    )
)]
async fn drain_start(
    State(state): State<AppState>,
    Path(node_id): Path<String>,
) -> Result<Response, ApiError> {
    on_node(&state, &node_id, "POST", "/node/drain".to_owned()).await
}

/// Cancels the drain of one node, or makes a node that already left come back **as a new node** (a new `id`).
///
/// Permission: `admin`.
#[utoipa::path(
    delete,
    path = "/nodes/{nodeId}/drain",
    tag = "Cluster",
    operation_id = "cancelNodeDrain",
    params(("nodeId" = String, Path, description = "The node `id` (`GET /nodes`).")),
    responses(
        (status = 200, description = "Nothing to cancel, or the drain was cancelled.", body = DrainStatusDto),
        (status = 202, description = "The node is coming back as a new node.", body = DrainStatusDto),
        (status = 404, description = "`node.not-found`.", body = ErrorResponse),
        (status = 409, description = "`drain.conflict`.", body = ErrorResponse),
        (status = 502, description = "`forward.bad-gateway`: the node did not answer.", body = ErrorResponse),
        (status = 504, description = "`forward.timeout`.", body = ErrorResponse),
        AuthErrors, RateLimited
    )
)]
async fn drain_cancel(
    State(state): State<AppState>,
    Path(node_id): Path<String>,
) -> Result<Response, ApiError> {
    on_node(&state, &node_id, "DELETE", "/node/drain".to_owned()).await
}

/// The S3 backup state of one node.
///
/// Permission: `admin`.
#[utoipa::path(
    get,
    path = "/nodes/{nodeId}/backup",
    tag = "Cluster",
    operation_id = "getNodeBackup",
    params(("nodeId" = String, Path, description = "The node `id` (`GET /nodes`).")),
    responses(
        (status = 200, description = "The backup state of the node.", body = Object),
        (status = 404, description = "`node.not-found`.", body = ErrorResponse),
        (status = 422, description = "`backup.not-configured`.", body = ErrorResponse),
        AuthErrors, RateLimited
    )
)]
async fn backup_status(
    State(state): State<AppState>,
    Path(node_id): Path<String>,
) -> Result<Response, ApiError> {
    on_node(&state, &node_id, "GET", "/node/backup".to_owned()).await
}

/// Sends the memory and the disk of one node to the S3 bucket, without stopping anything.
///
/// Permission: `admin`.
#[utoipa::path(
    post,
    path = "/nodes/{nodeId}/backup/flush",
    tag = "Cluster",
    operation_id = "flushNodeBackup",
    params(("nodeId" = String, Path, description = "The node `id` (`GET /nodes`).")),
    responses(
        (status = 200, description = "The report of the flush: `complete` says if nothing was left pending.", body = Object),
        (status = 404, description = "`node.not-found`.", body = ErrorResponse),
        (status = 422, description = "`backup.not-configured`.", body = ErrorResponse),
        AuthErrors, RateLimited
    )
)]
async fn backup_flush(
    State(state): State<AppState>,
    Path(node_id): Path<String>,
) -> Result<Response, ApiError> {
    on_node(&state, &node_id, "POST", "/node/backup/flush".to_owned()).await
}
