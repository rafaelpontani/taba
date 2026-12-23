//! Transactions of the client API (doc 55): `POST /transactions`, which settles and publishes messages all or nothing in
//! one call, `GET /transactions/{id}`, and `GET /transactions`, the list for `admin`. Here the request is read, the token's permissions are checked topic by topic
//! and the response is built; the rules live in `engine/txn`.

use std::collections::BTreeMap;

use axum::Json;
use axum::body::Body;
use axum::extract::{Extension, Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::AppState;
use super::auth::{Principal, out_of_scope};
use super::common::ApiError;
use super::json;
use super::openapi::{AuthErrors, ClusterUnavailable, RateLimited};
use super::streams::GatewayCall;
use crate::core::content::{self, ContentType, DEFAULT_CONTENT_TYPE};
use crate::core::error::{ErrorCode, ErrorResponse, TabaError};
use crate::core::id;
use crate::core::time::format_ms;
use crate::core::token::Permission;
use crate::engine::log::parse_receipt_token;
use crate::engine::txn::native::{
    Action, Commit, Items, Offset, Outcome, Publish, Settle, Status, View,
};
use crate::engine::txn::summary::{Origin, Summary};
use crate::telemetry::trace;

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(commit, list))
        .routes(routes!(status))
}

/// How far ahead of this node's clock the `id` of a transaction may be.
const AHEAD_MS: u64 = 60_000;

/// What to do with a received message.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
enum SettleAction {
    /// Confirmed: it leaves the queue.
    #[default]
    Ack,
    /// Back to the queue, ready at once.
    Release,
    /// To the queue's dead-letter. Not on a FIFO queue nor on a dead-letter.
    DeadLetter,
}

/// A message this consumer received, as in its ack.
#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TransactionSettle {
    topic: String,
    /// The message `id`.
    id: String,
    /// The `receiptToken` of the last delivery.
    receipt_token: String,
    /// `ack` when it is not given.
    #[serde(default)]
    action: SettleAction,
}

/// A message to publish, as an item of `POST /topics/{topic}/messages/batch` with the `topic`.
#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TransactionPublish {
    /// A queue, a distributor or a stream.
    topic: String,
    /// Native JSON for a JSON `contentType`, a string for `text/*`, and base64 with `bodyEncoding` `base64`.
    #[schema(value_type = serde_json::Value)]
    #[serde(default)]
    body: Option<Box<RawValue>>,
    /// `application/json` when it is not given.
    content_type: Option<String>,
    /// `base64`, when the body is the bytes in base64.
    body_encoding: Option<String>,
    group_id: Option<String>,
    /// FIFO queues only. Without it, two equal bodies in one transaction are two messages.
    deduplication_id: Option<String>,
    delay_seconds: Option<u64>,
    /// Distributors only: what its exact targets read.
    routing_key: Option<String>,
    /// Distributors only: what its targets of `match: headers` read.
    #[serde(default)]
    routing_headers: BTreeMap<String, String>,
    /// Streams only.
    partition: Option<u32>,
    /// Streams only: the record's headers.
    #[serde(default)]
    headers: BTreeMap<String, String>,
    /// Compacted streams only: a record with no value.
    #[serde(default)]
    tombstone: bool,
}

/// Where a consumer group goes on in a partition of a stream.
#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TransactionOffset {
    /// A stream.
    topic: String,
    partition: u32,
    consumer_group: String,
    /// The `receiptToken` of the last record read from the partition.
    receipt_token: String,
    /// The next record to read: the `offset` of the last one processed, plus one.
    offset: u64,
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TransactionRequest {
    /// GUID v7 of the transaction. Send one: only a call with the same `id` can be repeated safely.
    id: Option<String>,
    #[serde(default)]
    settle: Vec<TransactionSettle>,
    #[serde(default)]
    publish: Vec<TransactionPublish>,
    #[serde(default)]
    offsets: Vec<TransactionOffset>,
}

/// Where a publication went.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
struct TransactionResult {
    topic: String,
    /// The message `id`. It comes when the publication was already applied, or on a queue that is not FIFO.
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    /// FIFO queues only.
    #[serde(skip_serializing_if = "Option::is_none")]
    duplicate: Option<bool>,
    /// Streams only.
    #[serde(skip_serializing_if = "Option::is_none")]
    partition: Option<u32>,
    /// Streams only.
    #[serde(skip_serializing_if = "Option::is_none")]
    offset: Option<u64>,
    /// Distributors only: one per queue and stream the message reached.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<Vec<Object>>)]
    deliveries: Option<Vec<TransactionResult>>,
}

/// Why a transaction was aborted.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
struct TransactionReason {
    /// The item of the request (`settle[0]`).
    item: String,
    #[schema(example = "message.stale-receipt")]
    code: String,
    message: String,
}

/// What became of a transaction.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
struct TransactionResponse {
    id: String,
    /// `committed` (applied), `committing` (decided, being applied) or `aborted`.
    #[schema(example = "committed")]
    status: &'static str,
    /// One per publication, in the order of the request.
    results: Vec<TransactionResult>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<TransactionReason>,
}

/// A message the transaction received.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
struct SettledItem {
    topic: String,
    /// The message `id`.
    id: String,
    action: SettleAction,
}

/// A publication that was asked for.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
struct AskedPublication {
    topic: String,
}

/// Where the transaction takes a consumer group in a partition of a stream.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
struct MovedOffset {
    topic: String,
    partition: u32,
    consumer_group: String,
    /// The next record to read.
    offset: u64,
}

/// What became of a transaction, and what is in it. The contents of the messages are not here.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
struct TransactionDetail {
    #[serde(flatten)]
    outcome: TransactionResponse,
    /// The messages it received, in the order of the request; on an aborted one, what it would have done to them.
    settle: Vec<SettledItem>,
    /// Aborted only: the publications that did not happen, in the order of the request. The others are in `results`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    publish: Vec<AskedPublication>,
    /// The offsets it moved, in the order of the request.
    offsets: Vec<MovedOffset>,
}

impl From<View> for TransactionDetail {
    fn from(mut view: View) -> Self {
        let Items {
            settle,
            publish,
            offsets,
        } = std::mem::take(&mut view.items);
        Self {
            outcome: view.into(),
            settle: settle
                .into_iter()
                .map(|s| SettledItem {
                    topic: s.topic,
                    id: s.id,
                    action: match s.action {
                        Action::Ack => SettleAction::Ack,
                        Action::Release => SettleAction::Release,
                        Action::DeadLetter => SettleAction::DeadLetter,
                    },
                })
                .collect(),
            publish: publish
                .into_iter()
                .map(|topic| AskedPublication { topic })
                .collect(),
            offsets: offsets
                .into_iter()
                .map(|o| MovedOffset {
                    topic: o.topic,
                    partition: o.partition,
                    consumer_group: o.group,
                    offset: o.offset,
                })
                .collect(),
        }
    }
}

impl From<Outcome> for TransactionResult {
    fn from(o: Outcome) -> Self {
        Self {
            topic: o.topic,
            id: o.id,
            duplicate: o.duplicate,
            partition: o.partition,
            offset: o.offset,
            deliveries: o
                .deliveries
                .map(|copies| copies.into_iter().map(Into::into).collect()),
        }
    }
}

impl From<View> for TransactionResponse {
    fn from(view: View) -> Self {
        Self {
            id: view.id,
            status: match view.status {
                Status::Committing => "committing",
                Status::Committed => "committed",
                Status::Aborted => "aborted",
            },
            results: view.results.into_iter().map(Into::into).collect(),
            reason: view.reason.map(|r| TransactionReason {
                item: r.item,
                code: r.code,
                message: r.message,
            }),
        }
    }
}

/// Settles messages that were received and publishes others, **all or nothing**, in one call: consuming from one queue
/// and publishing to another without losing or repeating a message when something fails in between.
///
/// Each `settle` is what the ack of the message would be (or its return to the queue, or its move to the dead-letter);
/// each `publish` is what the publication on that topic would be: a queue, a FIFO queue, a distributor or a stream; each
/// of the `offsets` moves a consumer group on in a partition of a stream, while the lease its records were read in lasts. A
/// refusal of any item refuses everything and nothing happens.
///
/// Repeat a call that failed with a `5xx`, or that got no answer, with the **same `id` and the same content**: the
/// answer is the outcome of the first one, and nothing is published twice. The outcome is remembered for
/// `transactions.retention`.
///
/// Permission: `publish` for the `publish` items and `consume` for the `settle` and `offsets` ones, on every topic.
#[utoipa::path(
    post,
    path = "/transactions",
    tag = "Transactions",
    operation_id = "commitTransaction",
    request_body(content = TransactionRequest, content_type = "application/json"),
    responses(
        (status = 200, description = "Committed and applied.", body = TransactionResponse),
        (status = 202, description = "Committed; the application is taking longer than `write.commit.timeout` and goes on by itself. Not an error: do not send the content again with another `id`.", body = TransactionResponse),
        (status = 400, description = "`transaction.expired` (the `id` is older than `transactions.retention`), `validation.out-of-range` (no items, or more than `transactions.max-operations`) or the error of an item, whose place is in `details`.", body = ErrorResponse),
        (status = 404, description = "`topic.not-found`.", body = ErrorResponse),
        (status = 409, description = "`transaction.aborted` (a message was no longer this consumer's; `details` says which and nothing was applied), `transaction.id-conflict` (the `id` belongs to another content), `topic.wrong-type`, or `cluster.conflict` while a node of a version without transactions is in the cluster.", body = ErrorResponse),
        (status = 413, description = "`message.too-large`: a body above its topic's limit, or all of them above `transactions.max-bytes`.", body = ErrorResponse),
        (status = 415, description = "`media.unsupported`: the request is not `application/json`.", body = ErrorResponse),
        (status = 422, description = "`distributor.too-many-targets`.", body = ErrorResponse),
        AuthErrors, RateLimited, ClusterUnavailable
    )
)]
async fn commit(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    gateway: Option<Extension<GatewayCall>>,
    headers: HeaderMap,
    body: Body,
) -> Result<Response, ApiError> {
    let (_, max_request) = state.messages.batch_limits();
    let bytes = super::messages::read_body(body, max_request).await?;
    let request: TransactionRequest = json::typed(&headers, &bytes)?;
    let mut commit = checked(&state, &principal, request)?;
    commit.origin = gateway.map_or(Origin::Native, |g| g.0.origin);
    trace::batch_count(commit.settle.len() + commit.publish.len() + commit.offsets.len());
    let view = state.transactions.commit(commit).await?;
    Ok(match view.status {
        Status::Committed => Json(TransactionResponse::from(view)).into_response(),
        Status::Committing => {
            (StatusCode::ACCEPTED, Json(TransactionResponse::from(view))).into_response()
        }
        Status::Aborted => return Err(aborted(view).into()),
    })
}

/// `409 transaction.aborted`, with the item that did not pass.
fn aborted(view: View) -> TabaError {
    let error = TabaError::new(
        ErrorCode::TransactionAborted,
        "The transaction was aborted and nothing of it was applied.",
    );
    match view.reason {
        Some(reason) => error.with_detail(
            reason.item,
            ErrorCode::parse(&reason.code).unwrap_or(ErrorCode::TransactionAborted),
            reason.message,
        ),
        None => error,
    }
}

/// What a transaction became and what is in it, for `transactions.retention` after it ended. For the token that sent it, or one with the
/// `admin` permission.
#[utoipa::path(
    get,
    path = "/transactions/{id}",
    tag = "Transactions",
    operation_id = "getTransaction",
    params(("id" = String, Path, description = "The transaction `id`.")),
    responses(
        (status = 200, description = "What it is now.", body = TransactionDetail),
        (status = 404, description = "`transaction.not-found`: never sent, not decided, sent by another token or already forgotten.", body = ErrorResponse),
        AuthErrors, RateLimited, ClusterUnavailable
    )
)]
async fn status(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> Result<Json<TransactionDetail>, ApiError> {
    let view = state.transactions.status(&id).await?;
    if view.owner != principal.log_id() && !principal.allows(Permission::Admin) {
        return Err(TabaError::new(
            ErrorCode::TransactionNotFound,
            "No transaction with that `id` is known.",
        )
        .into());
    }
    Ok(Json(view.into()))
}

/// How many transactions the list has, when nobody says, and at most.
const LISTED: (usize, usize) = (50, 200);

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ListQuery {
    /// How many transactions at most, from 1 to 200.
    #[param(default = 50, minimum = 1, maximum = 200)]
    limit: Option<usize>,
}

/// One transaction of the list.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
struct TransactionSummary {
    /// The `id` of the transaction; of a Kafka producer, its `transactional.id`.
    id: String,
    /// `native` (this API and the connectors), `amqp` or `kafka`.
    #[schema(example = "native")]
    origin: &'static str,
    /// `open` (Kafka only), `committing`, `aborting`, `committed` or `aborted`.
    #[schema(example = "committed")]
    status: &'static str,
    started_at: String,
    /// While it is `open`: when it is aborted if nobody ends it.
    #[serde(skip_serializing_if = "Option::is_none")]
    expires_at: Option<String>,
    topics: Vec<String>,
    /// How many messages it received (would have settled, if it was aborted). Not on `kafka`.
    #[serde(skip_serializing_if = "Option::is_none")]
    settled: Option<usize>,
    /// How many publications it has, applied or not. Not on `kafka`.
    #[serde(skip_serializing_if = "Option::is_none")]
    published: Option<usize>,
    /// On an aborted one that is not `kafka`: the code of the error of the item that did not pass.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(example = "message.stale-receipt")]
    reason: Option<String>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
struct TransactionList {
    /// The ones in progress, the oldest first, and then the ones that ended, the newest first.
    items: Vec<TransactionSummary>,
}

impl From<Summary> for TransactionSummary {
    fn from(s: Summary) -> Self {
        Self {
            id: s.id,
            origin: s.origin.as_str(),
            status: s.stage.as_str(),
            started_at: format_ms(s.since_ms),
            expires_at: s.expires_ms.map(format_ms),
            topics: s.topics,
            settled: s.settled,
            published: s.published,
            reason: s.reason,
        }
    }
}

/// The transactions in progress and the last ones that ended, of every client of the cluster: the ones of this API, of
/// the AMQP gateway and of the Kafka producers (one per `transactional.id`). An `open` one that is old holds the readers
/// of the streams it wrote to.
///
/// Permission: `admin`.
#[utoipa::path(
    get,
    path = "/transactions",
    tag = "Transactions",
    operation_id = "listTransactions",
    params(ListQuery),
    responses(
        (status = 200, description = "The transactions.", body = TransactionList),
        (status = 400, description = "`validation.out-of-range`: the `limit`.", body = ErrorResponse),
        AuthErrors, RateLimited, ClusterUnavailable
    )
)]
async fn list(
    State(state): State<AppState>,
    Query(query): Query<ListQuery>,
) -> Result<Json<TransactionList>, ApiError> {
    let limit = query.limit.unwrap_or(LISTED.0);
    if !(1..=LISTED.1).contains(&limit) {
        return Err(out_of_range(
            "query.limit",
            format!("`limit` goes from 1 to {}.", LISTED.1),
        )
        .into());
    }
    let items = state.transactions.recent(limit).await?;
    Ok(Json(TransactionList {
        items: items.into_iter().map(Into::into).collect(),
    }))
}

fn out_of_range(field: &str, message: String) -> TabaError {
    TabaError::new(ErrorCode::ValidationOutOfRange, message.clone()).with_detail(
        field,
        ErrorCode::ValidationOutOfRange,
        message,
    )
}

/// Reads the request: its limits, the permissions on every topic and the bodies.
fn checked(
    state: &AppState,
    principal: &Principal,
    request: TransactionRequest,
) -> Result<Commit, TabaError> {
    let rules = state.transactions.rules();
    let operations = request.settle.len() + request.publish.len() + request.offsets.len();
    if operations == 0 || operations > rules.max_operations {
        return Err(out_of_range(
            "publish",
            format!(
                "A transaction has from 1 to {} operations.",
                rules.max_operations
            ),
        ));
    }
    let now = state.clock.now_millis();
    let id = match request.id {
        None => id::new_at(now),
        Some(id) => {
            if !id::is_guid_v7(&id) {
                return Err(
                    TabaError::new(ErrorCode::ValidationFailed, "`id` must be a GUID v7.")
                        .with_detail("id", ErrorCode::ValidationFailed, "Must be a GUID v7."),
                );
            }
            if id::unix_millis_of(&id).is_none_or(|at| at > now + AHEAD_MS) {
                return Err(out_of_range(
                    "id",
                    "The instant in the `id` is in the future.".into(),
                ));
            }
            id.to_ascii_lowercase()
        }
    };
    let topics = [
        (
            Permission::Consume,
            request
                .settle
                .iter()
                .map(|s| &s.topic)
                .chain(request.offsets.iter().map(|o| &o.topic))
                .collect::<Vec<_>>(),
        ),
        (
            Permission::Publish,
            request.publish.iter().map(|p| &p.topic).collect(),
        ),
    ];
    for (permission, names) in topics {
        if !names.is_empty() && !principal.allows(permission) {
            return Err(TabaError::new(
                ErrorCode::AuthForbidden,
                "The token does not have the permission this route requires.",
            )
            .with_required(permission.as_str()));
        }
        if names.iter().any(|name| !principal.reaches(name)) {
            return Err(out_of_scope());
        }
    }
    let mut offsets = Vec::with_capacity(request.offsets.len());
    for (i, item) in request.offsets.into_iter().enumerate() {
        let lease = parse_receipt_token(&item.receipt_token)
            .filter(|(_, group)| *group == item.consumer_group);
        let Some((generation, group)) = lease else {
            return Err(TabaError::new(
                ErrorCode::ValidationFailed,
                "The `receiptToken` is not one of the consumer group in a stream.",
            )
            .with_detail(
                format!("offsets[{i}].receiptToken"),
                ErrorCode::ValidationFailed,
                "Not a receipt of the consumer group.",
            ));
        };
        offsets.push(Offset {
            topic: item.topic,
            partition: item.partition,
            group,
            generation,
            offset: item.offset,
        });
    }
    let mut size = 0u64;
    let mut publish = Vec::with_capacity(request.publish.len());
    for (i, item) in request.publish.into_iter().enumerate() {
        let body = body_of(&item).map_err(|e| {
            let (code, message) = (e.code, e.message.clone());
            e.with_detail(format!("publish[{i}].body"), code, message)
        })?;
        size += body.len() as u64;
        if size > rules.max_bytes {
            return Err(TabaError::new(
                ErrorCode::MessageTooLarge,
                format!(
                    "The bodies of a transaction have at most {} bytes together.",
                    rules.max_bytes
                ),
            ));
        }
        let routing = super::messages::routing(item.routing_key, item.routing_headers)?;
        publish.push(Publish {
            topic: item.topic,
            body,
            content_type: item.content_type,
            group_id: item.group_id,
            deduplication_id: item.deduplication_id,
            delay_secs: item.delay_seconds,
            routing_key: routing.key,
            routing_headers: routing.headers,
            partition: item.partition,
            headers: item.headers,
            tombstone: item.tombstone,
        });
    }
    Ok(Commit {
        id,
        owner: principal.log_id().to_owned(),
        origin: Origin::Native,
        settle: request
            .settle
            .into_iter()
            .map(|item| Settle {
                topic: item.topic,
                id: item.id,
                receipt_token: item.receipt_token,
                action: match item.action {
                    SettleAction::Ack => Action::Ack,
                    SettleAction::Release => Action::Release,
                    SettleAction::DeadLetter => Action::DeadLetter,
                },
            })
            .collect(),
        publish,
        offsets,
    })
}

fn body_of(item: &TransactionPublish) -> Result<Vec<u8>, TabaError> {
    let Some(body) = &item.body else {
        if item.tombstone {
            return Ok(Vec::new());
        }
        return Err(TabaError::new(
            ErrorCode::ValidationRequired,
            "`body` is required.",
        ));
    };
    let content_type =
        ContentType::parse(item.content_type.as_deref().unwrap_or(DEFAULT_CONTENT_TYPE))?;
    content::Body::decode(&content_type, body, item.body_encoding.as_deref())
}
