//! Operations API (doc 06b): node health, a single node's `/health/cluster`, the drain, the gateways
//! (`/node/gateways`), `/metrics` (`http/metrics`) and `/metrics/topics/*` (`http/topic_stats`).
//!
//! These routes use no token and only accept the IPs of `operations.allowed-ips` (empty list:
//! no restriction). The IP is the resolved client's (`client-ip.*`, doc 12).

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::extract::{ConnectInfo, Query, Request, State};
use axum::http::StatusCode;
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde::Serialize;
use serde_json::{Value, json};
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::common::ApiError;
use super::consolidate::{self, Missing};
use super::openapi::{ClusterStatus, RateLimited};
use super::{AppState, ratelimit};
use crate::cluster::drain::{Cancelled, DrainStatus, Started};
use crate::cluster::health::{self, HealthSignals};
use crate::cluster::members::Member;
use crate::cluster::protocol::{Request as PeerRequest, Response as PeerResponse};
use crate::cluster::service::ClusterService;
use crate::cluster::state::{DrainState, NodeShared, NodeState};
use crate::core::clock::Clock;
use crate::core::error::{ErrorCode, ErrorResponse, TabaError};
use crate::core::time::{format_ms, parse_ms};
use crate::engine::messages::Messages;
use crate::engine::messages::stats::StatsRules;

/// Body of `/health/live` and `/health/ready`. These routes never return an `ErrorResponse`
/// (doc 06b), so the orchestrator can read the reason without handling errors.
#[derive(Debug, Serialize, ToSchema)]
pub struct HealthResponse {
    /// `live`, `ready` or `not-ready`.
    pub health: &'static str,
    /// Only on `not-ready`: `bootstrapping`, `syncing`, `returning`, `draining`, `drained` or `failed`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<&'static str>,
}

/// `DrainStatus` (doc 06b).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = DrainStatus)]
pub(super) struct DrainStatusDto {
    /// `active`, `draining` or `drained`.
    drain_state: &'static str,
    /// What started the drain: `api` or `signal`; `null` when there is none.
    trigger: Option<&'static str>,
    #[schema(format = DateTime)]
    started_at: Option<String>,
    /// Messages still in memory that the drain has to move.
    pending_messages: u64,
}

impl From<DrainStatus> for DrainStatusDto {
    fn from(status: DrainStatus) -> Self {
        Self {
            drain_state: status.state.as_str(),
            trigger: status.trigger.map(|t| t.as_str()),
            started_at: status.started_at.map(|at| format_ms(unix_ms(at))),
            pending_messages: status.pending_messages,
        }
    }
}

fn unix_ms(at: SystemTime) -> u64 {
    at.duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// One gateway of a node, in `GET /nodes/{nodeId}/gateways` (doc 39): what the configuration says (`enabled`
/// and `port`) and what the counters (`gateway::stats`) say it served.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = NodeGateway)]
pub(super) struct NodeGatewayDto {
    /// `sqs`, `sns`, `amqp` or `kafka`.
    protocol: &'static str,
    /// `gateway.<protocol>.enabled`. A gateway that is off keeps its counters at zero.
    enabled: bool,
    /// The TCP port it listens on; `null` while it is off (the AWS protocols share one port).
    port: Option<u16>,
    /// Connections open right now (AMQP and Kafka hold a connection; SQS and SNS are one call each).
    connections: i64,
    /// Connections accepted since the node started.
    connections_total: u64,
    /// Connections that ended.
    connections_closed: u64,
    /// Connections refused at a limit (`max-connections` or `accept-rate`).
    connections_refused: u64,
    /// Calls the gateway made to the client API.
    requests: u64,
    /// Calls that ended in a failure (a client error or the gateway's own).
    errors: u64,
}

/// The gateways of one node, in `GET /nodes/{nodeId}/gateways` (doc 39).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = NodeGateways)]
pub(super) struct NodeGatewaysDto {
    /// The node this is about (the one the call was addressed to).
    node_id: String,
    /// When it was read.
    #[schema(format = DateTime)]
    collected_at: String,
    /// One entry per protocol, in the order `sqs`, `sns`, `amqp`, `kafka`.
    gateways: Vec<NodeGatewayDto>,
}

/// What this node's gateways are and what they served (doc 39). Which protocols are on comes from the
/// configuration, because a gateway that is on and was never used has no counter at all; the numbers, from
/// the counters every gateway touches ([`crate::gateway::stats`]).
fn gateways_status(state: &AppState) -> NodeGatewaysDto {
    let gateway = &state.gateway;
    let bound = state.gateway_ports.get();
    let read = |value: &std::sync::atomic::AtomicU64| value.load(Ordering::Relaxed);
    let gateways = crate::gateway::stats::Protocol::ALL
        .into_iter()
        .map(|protocol| {
            let enabled = protocol.enabled(gateway);
            let counters = state.gateway_stats.counters(protocol);
            NodeGatewayDto {
                protocol: protocol.name(),
                enabled,
                // The port only exists while the gateway is on: the one of an off gateway is a number
                // nothing listens on. It is the port the node bound, not the configured one, because a
                // configured `0` means any free port.
                port: enabled.then(|| {
                    bound
                        .and_then(|ports| ports.of(protocol))
                        .unwrap_or_else(|| protocol.port(gateway))
                }),
                connections: counters.connections.load(Ordering::Relaxed),
                connections_total: read(&counters.opened),
                connections_closed: read(&counters.closed),
                connections_refused: read(&counters.refused),
                requests: read(&counters.requests),
                errors: read(&counters.errors),
            }
        })
        .collect();
    NodeGatewaysDto {
        node_id: state.node.node_id(),
        collected_at: format_ms(state.clock.now_millis()),
        gateways,
    }
}

/// `/health/live` and `/health/ready`: what the client port also serves, with no token.
pub fn probe_routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(live))
        .routes(routes!(ready))
}

/// `GET /metrics` alone (nothing if `telemetry.prometheus.enabled` is off): the client port serves it
/// behind a token, the operations port without one.
pub fn metrics_route(prometheus_enabled: bool) -> OpenApiRouter<AppState> {
    let mut routes = OpenApiRouter::new();
    if prometheus_enabled {
        routes = routes.routes(routes!(super::metrics::prometheus));
    }
    routes
}

/// The documented routes of the monitoring API: the probes, `/metrics`, `/health/cluster` and the per-topic metrics.
/// It needs no state, so `taba openapi monitoring` can print the document without starting a node.
pub fn monitoring_api(prometheus_enabled: bool) -> OpenApiRouter<AppState> {
    OpenApiRouter::with_openapi(super::openapi::monitoring_base())
        .merge(probe_routes())
        .merge(metrics_route(prometheus_enabled))
        .routes(routes!(cluster_health))
        .merge(super::topic_stats::routes())
}

/// What the operations port serves and the contract does not publish: the node's drain, its gateways, the S3 backup
/// the forced restoration and the forced exclusion.
fn unpublished_routes() -> Router<AppState> {
    Router::new()
        .route(
            "/node/drain",
            get(drain_status).post(drain_start).delete(drain_cancel),
        )
        .route("/node/gateways", get(gateways))
        .merge(super::backup::routes())
        .merge(super::restore::routes())
        .merge(super::exclusion::routes())
}

/// The operations routes without the IP filter and the rate limit: what a node serves to itself and to
/// the other members (`/nodes/{nodeId}/...` of the client API).
fn bare_routes(state: &AppState) -> Router<AppState> {
    monitoring_api(state.telemetry.prometheus_enabled)
        .split_for_parts()
        .0
        .merge(unpublished_routes())
}

/// The operations routes as a router of their own, with no IP filter or rate limit: the calls that come
/// from another member (`Request::NodeCall`) and the node's own, already authorized by the client API.
pub fn local_router(state: AppState) -> Router {
    super::common::finish(bare_routes(&state), state)
}

/// The operations routes and the interface of their documentation, already with the `operations.allowed-ips`
/// filter (the interface is on the same port, so the same filter protects it).
pub fn routes(state: &AppState) -> Router<AppState> {
    let (published, spec) = monitoring_api(state.telemetry.prometheus_enabled).split_for_parts();
    published
        .merge(unpublished_routes())
        .merge(super::openapi::docs("/openapi/monitoring.json", spec))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            ratelimit::rate_limit,
        ))
        .route_layer(middleware::from_fn_with_state(state.clone(), ip_filter))
}

/// `403 ops.ip-not-allowed` for an IP outside `operations.allowed-ips`. The probes of liveness and readiness pass:
/// the orchestrator and the load balancer call them from IPs the operator rarely lists, and they only say "alive" and
/// "ready" (D76).
async fn ip_filter(State(state): State<AppState>, request: Request, next: Next) -> Response {
    if matches!(request.uri().path(), "/health/live" | "/health/ready") {
        return next.run(request).await;
    }
    let allowed = &state.allowed_ips;
    let ip = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ConnectInfo(peer)| state.client_ip.resolve_for_access(*peer, request.headers()));
    let permitted =
        allowed.is_empty() || ip.is_some_and(|ip| allowed.iter().any(|n| n.contains(&ip)));
    if permitted {
        next.run(request).await
    } else {
        ApiError(TabaError::new(
            ErrorCode::OpsIpNotAllowed,
            "The source IP is not in operations.allowed-ips.",
        ))
        .into_response()
    }
}

/// The process is up and answering. If it fails, the orchestrator restarts the process. It needs no token, on either
/// port, because the probe of an orchestrator cannot send one.
#[utoipa::path(
    get,
    path = "/health/live",
    tag = "Health",
    operation_id = "getHealthLive",
    security(()),
    responses((status = 200, description = "The process is up.", body = HealthResponse))
)]
async fn live() -> Json<HealthResponse> {
    Json(HealthResponse {
        health: "live",
        reason: None,
    })
}

/// The node is **able to receive traffic**: registered, synchronization finished, outside bootstrap and return. In drain
/// it answers `503`. It never answers with an `ErrorResponse`: the body is always a `HealthResponse`, so the
/// orchestrator can read the reason. It needs no token, on either port.
#[utoipa::path(
    get,
    path = "/health/ready",
    tag = "Health",
    operation_id = "getHealthReady",
    security(()),
    responses(
        (status = 200, description = "Ready.", body = HealthResponse),
        (status = 503, description = "Not ready: `reason` says why.", body = HealthResponse)
    )
)]
async fn ready(State(state): State<AppState>) -> (StatusCode, Json<HealthResponse>) {
    match state.node.not_ready_reason() {
        None => (
            StatusCode::OK,
            Json(HealthResponse {
                health: "ready",
                reason: None,
            }),
        ),
        Some(reason) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(HealthResponse {
                health: "not-ready",
                reason: Some(reason),
            }),
        ),
    }
}

/// What the `NodeStatus` reads from the node. Kept apart from `AppState` because the cluster service keeps the
/// source of `GET /cluster/status`, and `AppState` keeps the service: a reference cycle.
#[derive(Clone)]
pub struct StatusParts {
    clock: Arc<dyn Clock>,
    node: Arc<NodeShared>,
    messages: Arc<Messages>,
    stats_rules: Arc<StatsRules>,
    telemetry: Arc<crate::telemetry::Telemetry>,
}

impl StatusParts {
    pub fn of(state: &AppState) -> Self {
        Self {
            clock: state.clock.clone(),
            node: state.node.clone(),
            messages: state.messages.clone(),
            stats_rules: state.stats_rules.clone(),
            telemetry: state.telemetry.clone(),
        }
    }

    /// Did the free space in `storage.dir` fall below `stats.disk.free-min`?
    pub fn storage_pressure(&self) -> bool {
        matches!(
            (self.messages.disk_free_bytes(), self.stats_rules.disk_free_min),
            (Some(free), Some(min)) if free < min
        )
    }
}

/// This node's `NodeStatus` (doc 06b), without the metrics. With the member table, the signals come from the
/// cluster; before it (or in development) the node is a cluster of one.
pub fn node_status(parts: &StatusParts, cluster: Option<&ClusterService>) -> Value {
    let node = &parts.node;
    let storage = parts.messages.storage_stats();
    let disk_free = parts.messages.disk_free_bytes();
    let mut storage_json = json!({
        "memoryUsedBytes": storage.memory_bytes,
        "memoryLimitBytes": storage.memory_limit_bytes,
        "memoryMessages": storage.memory_messages,
        "diskMessages": storage.disk_messages,
    });
    if let (Some(free), Some(object)) = (disk_free, storage_json.as_object_mut()) {
        object.insert("diskFreeBytes".into(), json!(free));
    }
    let signals = cluster
        .and_then(health::collect)
        .unwrap_or_else(|| HealthSignals {
            quorum_available: true,
            ..HealthSignals::default()
        });
    let now = format_ms(parts.clock.now_millis());
    json!({
        "nodeId": node.node_id(),
        "version": cluster.map_or(env!("CARGO_PKG_VERSION"), |c| c.program_version()),
        "state": node.state().as_str(),
        "drainState": node.drain_state().as_str(),
        "startedAt": format_ms(unix_ms(node.started_at)),
        "collectedAt": now,
        "excludedSince": format_ms(parts.messages.excluded_since()),
        "storage": storage_json,
        "runtime": runtime_json(&parts.telemetry),
        "signals": signals,
    })
}

/// What the node's registry says about its load, for a client that cannot read the Prometheus text:
/// the requests in progress, the requests refused with `429` since the start, and the worst `p95` of the
/// round trip of its channels to the other nodes (`null` with no observation).
fn runtime_json(telemetry: &crate::telemetry::Telemetry) -> Value {
    use crate::telemetry::metrics::Value as Metric;
    let (mut active, mut rejected, mut rtt) = (0.0_f64, 0.0_f64, None::<f64>);
    for family in telemetry.registry.snapshot() {
        for (_, value) in &family.series {
            match (family.def.name, value) {
                ("http.server.active_requests", Metric::Number(n)) => active += n,
                ("taba.ratelimit.rejected", Metric::Number(n)) => rejected += n,
                ("taba.cluster.channel.rtt", Metric::Histogram(h)) => {
                    rtt = match (rtt, h.percentile(0.95)) {
                        (Some(a), Some(b)) => Some(a.max(b)),
                        (a, b) => a.or(b),
                    };
                }
                _ => {}
            }
        }
    }
    json!({
        "activeRequests": active.max(0.0),
        "rateLimitRejected": rejected,
        "channelRttP95Seconds": rtt,
    })
}

/// A node in the `GET /health/cluster` response: the `NodeStatus`, or `None` if it did not answer.
type Reported = (String, Option<Value>);

/// The state of the cluster for people and scripts: the conditions, a summary and the state of each node. It does not
/// repeat the metrics. With `scope=cluster` (the default) it asks all the members for their status and joins the
/// conditions, best-effort: one that does not answer shows up with `reachable: false`. With `scope=node`, or without the
/// member table (a node in development, or one that has not joined yet), the cluster is this node.
///
/// The client API has the same answer at `GET /cluster/status`, behind a token.
#[utoipa::path(
    get,
    path = "/health/cluster",
    tag = "Health",
    operation_id = "getHealthCluster",
    params(("scope" = Option<String>, Query, description = "`cluster` (default: asks every node) or `node` (a local read).")),
    responses(
        (status = 200, description = "The cluster.", body = ClusterStatus),
        (status = 400, description = "`validation.failed`: unknown `scope`.", body = ErrorResponse),
        (status = 403, description = "`ops.ip-not-allowed`: the source IP is not in `operations.allowed-ips`.", body = ErrorResponse),
        RateLimited
    )
)]
pub(super) async fn cluster_health(
    State(state): State<AppState>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<Value>, ApiError> {
    let scope = match query.get("scope").map(String::as_str) {
        None | Some("cluster") => "cluster",
        Some("node") => "node",
        Some(_) => {
            return Err(TabaError::new(
                ErrorCode::ValidationFailed,
                "The request has invalid fields.",
            )
            .with_detail(
                "scope",
                ErrorCode::ValidationFailed,
                "Expected `cluster` or `node`.",
            )
            .into());
        }
    };
    let parts = StatusParts::of(&state);
    let local = node_status(&parts, state.cluster.as_deref());
    let table = state.cluster.as_ref().and_then(|c| c.membership().table());
    let (reported, missing): (Vec<Reported>, Vec<Missing>) = match (&state.cluster, &table) {
        (Some(cluster), Some(table))
            if scope == "cluster"
                && table
                    .members
                    .iter()
                    .any(|m| m.node_id == state.node.node_id()) =>
        {
            ask_members(cluster, &table.members).await
        }
        _ => (
            vec![(state.node.node_id(), Some(local.clone()))],
            Vec::new(),
        ),
    };

    let (members, members_version) = match &table {
        Some(table) => {
            let mut counts = serde_json::Map::new();
            for member in &table.members {
                let entry = counts
                    .entry(member.state.as_str().to_owned())
                    .or_insert(json!(0));
                *entry = json!(entry.as_u64().unwrap_or(0) + 1);
            }
            (Value::Object(counts), table.version)
        }
        None => (
            match (state.node.drain_state(), state.node.state()) {
                (DrainState::Draining, _) => json!({ "draining": 1 }),
                (DrainState::Drained, _) => json!({}),
                (_, NodeState::Active) => json!({ "active": 1 }),
                (_, NodeState::Syncing) => json!({ "syncing": 1 }),
                _ => json!({}),
            },
            0,
        ),
    };

    // The conditions: those of each node that answered, plus those that only appear when comparing the nodes.
    let disk_free_min = state.stats_rules.disk_free_min;
    let unreachable = reported.iter().any(|(_, status)| status.is_none());
    let mut per_node = Vec::new();
    let (mut quorum_available, mut syncing_blocks) = (true, 0u64);
    for (_, status) in &reported {
        let Some(status) = status else { continue };
        let signals = status
            .get("signals")
            .and_then(|s| serde_json::from_value::<HealthSignals>(s.clone()).ok())
            .unwrap_or_else(|| HealthSignals {
                quorum_available: true,
                ..HealthSignals::default()
            });
        let free = status["storage"]["diskFreeBytes"].as_u64();
        let pressure = matches!((free, disk_free_min), (Some(free), Some(min)) if free < min);
        quorum_available &= signals.quorum_available;
        syncing_blocks = syncing_blocks.max(signals.syncing_blocks);
        per_node.push((signals.members_version, signals.conditions(pressure)));
    }
    let conditions = health::merge(per_node, unreachable);
    let worst = conditions.first().map_or("ok", |c| c.as_str());
    let nodes: Vec<Value> = reported
        .iter()
        .map(|(node_id, status)| {
            json!({ "nodeId": node_id, "reachable": status.is_some(), "status": status })
        })
        .collect();
    // Nobody serving: every node that answered is draining, drained, syncing or failed. With S3 the stop list
    // says whether it was a planned stop (`POST /cluster/stop`), so the operator knows why the API refuses.
    let serving = reported
        .iter()
        .filter(|(_, status)| {
            status
                .as_ref()
                .is_some_and(|s| s["state"] == "active" && s["drainState"] == "active")
        })
        .count();
    // Stopped is every node that answered being in drain; a cluster that is only starting up (syncing) is not.
    let answered: Vec<&Value> = reported.iter().filter_map(|(_, s)| s.as_ref()).collect();
    let stopped = !answered.is_empty()
        && answered
            .iter()
            .all(|s| s["drainState"] == "draining" || s["drainState"] == "drained");
    // The cut-off of the excluded log: the most recent start among the active members, because an exclusion
    // older than that may be missing from some of them (doc 07, section 10.3).
    let excluded_cutoff = answered
        .iter()
        .filter(|s| s["state"] == "active")
        .filter_map(|s| s["excludedSince"].as_str().and_then(parse_ms))
        .max();
    let stop_list = match (&state.backup, stopped) {
        (Some(backup), true) => backup.read_stop_list().await,
        _ => None,
    };
    Ok(Json(json!({
        "scope": scope,
        "collectedAt": format_ms(state.clock.now_millis()),
        "partial": unreachable,
        "missingNodes": missing.iter().map(Missing::json).collect::<Vec<_>>(),
        "worstCondition": worst,
        "conditions": conditions.iter().map(|c| c.entry()).collect::<Vec<_>>(),
        "summary": {
            "members": members,
            "membersVersion": members_version,
            "quorumAvailable": quorum_available,
            "syncingBlocks": syncing_blocks,
            "servingNodes": serving,
            "stopped": stopped,
            "plannedStop": stop_list.is_some(),
            "stoppedAt": stop_list.as_ref().map(|l| format_ms(l.at_ms)),
            "excludedCutoff": excluded_cutoff.map(format_ms),
        },
        "nodes": nodes,
    })))
}

/// Asks each member for its `NodeStatus` (itself without the network), all at once, and returns in table
/// order what each said and who did not answer (and why).
pub(super) async fn ask_members(
    cluster: &Arc<ClusterService>,
    members: &[Member],
) -> (Vec<Reported>, Vec<Missing>) {
    let answers = consolidate::ask_members(cluster, members, &PeerRequest::Status).await;
    let mut reported = Vec::with_capacity(answers.len());
    let mut missing = Vec::new();
    for (node_id, answer) in answers {
        match answer {
            Ok(PeerResponse::Status(status)) => reported.push((node_id, Some(status))),
            Ok(_) => {
                missing.push(Missing {
                    node_id: node_id.clone(),
                    reason: "error",
                });
                reported.push((node_id, None));
            }
            Err(reason) => {
                missing.push(Missing {
                    node_id: node_id.clone(),
                    reason,
                });
                reported.push((node_id, None));
            }
        }
    }
    (reported, missing)
}

/// The gateways of **this** node (doc 39): which protocols are on, on which port, and what each one served. The
/// client API has the same answer at `GET /nodes/{nodeId}/gateways`, addressed by node.
///
/// It is not part of the published contract of this port (like the drain and the backup): outside the
/// infrastructure the client API's copy, behind a token, is the way in.
async fn gateways(State(state): State<AppState>) -> Json<NodeGatewaysDto> {
    Json(gateways_status(&state))
}

async fn drain_status(State(state): State<AppState>) -> Json<DrainStatusDto> {
    Json(state.drain.status().into())
}

async fn drain_start(State(state): State<AppState>) -> (StatusCode, Json<DrainStatusDto>) {
    match state.drain.start_api() {
        Started::Started(status) => (StatusCode::ACCEPTED, Json(status.into())),
        Started::AlreadyDraining(status) => (StatusCode::OK, Json(status.into())),
    }
}

async fn drain_cancel(
    State(state): State<AppState>,
) -> Result<(StatusCode, Json<DrainStatusDto>), ApiError> {
    Ok(match state.drain.cancel()? {
        Cancelled::Nothing(status) | Cancelled::Cancelled(status) => {
            (StatusCode::OK, Json(status.into()))
        }
        Cancelled::Returned(status) => (StatusCode::ACCEPTED, Json(status.into())),
    })
}
