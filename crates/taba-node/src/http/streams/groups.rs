//! Consumer groups over HTTP (STR-06, D293, D309): the `GET` of a member, the commit through the queue's ack routes,
//! the reset of a group's offsets and the member leaving.

use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

use axum::Json;
use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::time::Instant;
use utoipa::ToSchema;

use super::{RecordDto, error_item, partitions_of, query_error, read_limits, stream_view};
use crate::core::error::{ErrorCode, ErrorResponse, TabaError};
use crate::core::id;
use crate::core::time;
use crate::core::validation;
use crate::engine::log::groups::share;
use crate::engine::log::{GroupReadRequest, Reset, parse_receipt_token, receipt_token};
use crate::engine::topics::TopicView;
use crate::http::AppState;
use crate::http::common::ApiError;
use crate::http::openapi::{AuthErrors, RateLimited};

/// How often a member's `GET` over several partitions looks again while it waits (`waitTime`).
const POLL: Duration = Duration::from_millis(100);

fn required(params: &HashMap<String, String>, field: &str) -> Result<String, TabaError> {
    let value = params.get(field).cloned().ok_or_else(|| {
        TabaError::new(
            ErrorCode::ValidationRequired,
            format!("`{field}` is required."),
        )
        .with_detail(
            format!("query.{field}"),
            ErrorCode::ValidationRequired,
            "Required.",
        )
    })?;
    validation::message_key(field, &value)?;
    Ok(value)
}

fn reset_of(params: &HashMap<String, String>) -> Result<Reset, TabaError> {
    match params.get("autoOffsetReset").map(String::as_str) {
        None | Some("latest") => Ok(Reset::Latest),
        Some("earliest") => Ok(Reset::Earliest),
        Some(_) => Err(query_error(
            "autoOffsetReset",
            "Use `earliest` or `latest`.",
        )),
    }
}

/// `GET /topics/{topic}/messages?consumerGroup=g&consumerId=c` on a stream.
pub(super) async fn consume(
    state: &AppState,
    view: TopicView,
    params: &HashMap<String, String>,
) -> Result<Response, ApiError> {
    let group = required(params, "consumerGroup")?;
    let member = required(params, "consumerId")?;
    let auto_commit = match params.get("autoCommit").map(String::as_str) {
        None | Some("false") => false,
        Some("true") => true,
        Some(_) => return Err(query_error("autoCommit", "Use `true` or `false`.").into()),
    };
    let reset = reset_of(params)?;
    let isolation = super::isolation_of(params)?;
    let (max, wait_ms) = read_limits(params)?;
    let (topic, topic_id) = (view.definition.name.clone(), view.definition.id.clone());
    let partitions = partitions_of(&view);
    let members = state
        .streams
        .group_join(&topic, &topic_id, &group, &member)
        .await?;
    let mine = share(partitions, &members, &member);
    state
        .streams
        .release_outside_share(&topic, &topic_id, partitions, &group, &member, &mine)
        .await;
    let deadline = Instant::now() + Duration::from_millis(wait_ms);
    let per_partition = max.div_ceil(mine.len().max(1));
    loop {
        // One partition waits on its primary; several are asked again every `POLL`.
        let wait_here = if mine.len() == 1 { wait_ms } else { 0 };
        let reads = mine.iter().map(|&partition| {
            state.streams.group_read(GroupReadRequest {
                topic: topic.clone(),
                topic_id: topic_id.clone(),
                partition,
                group: group.clone(),
                member: member.clone(),
                max_records: per_partition,
                max_bytes: state.streams.rules().fetch_max_bytes,
                auto_commit,
                reset,
                wait_ms: wait_here,
                isolation,
            })
        });
        let mut messages = Vec::new();
        let mut first_error = None;
        for reply in futures_util::future::join_all(reads).await {
            match reply {
                Ok(reply) if reply.count > 0 => {
                    let token = receipt_token(reply.generation, &group);
                    for record in reply.records()? {
                        messages.push(RecordDto::new(record, Some(token.clone())));
                    }
                }
                Ok(_) => {}
                Err(e) => {
                    first_error.get_or_insert(e);
                }
            }
        }
        if messages.is_empty()
            && let Some(error) = first_error
        {
            return Err(error.into());
        }
        if !messages.is_empty() || mine.len() <= 1 || Instant::now() + POLL >= deadline {
            return Ok(Json(json!({
                "messages": messages,
                "partitions": mine,
            }))
            .into_response());
        }
        tokio::time::sleep(POLL).await;
    }
}

/// The partition, offset, generation and group of a stream ack.
fn parse_ack(id: &str, receipt: Option<&str>) -> Result<(u32, u64, u64, String), TabaError> {
    let receipt = receipt.ok_or_else(|| {
        TabaError::new(ErrorCode::ValidationRequired, "`receiptToken` is required.").with_detail(
            "query.receiptToken",
            ErrorCode::ValidationRequired,
            "Required.",
        )
    })?;
    let (partition, offset) = id::parse_record_id(id).ok_or_else(|| {
        TabaError::new(
            ErrorCode::MessageNotFound,
            "The id is not a record of this stream.",
        )
    })?;
    let (generation, group) = parse_receipt_token(receipt).ok_or_else(|| {
        TabaError::new(
            ErrorCode::MessageStaleReceipt,
            "The receiptToken is not a stream's.",
        )
    })?;
    Ok((partition, offset, generation, group))
}

/// `DELETE /topics/{topic}/messages/{id}?receiptToken=…` on a stream (D309): nothing is deleted; the group's position
/// in the record's partition moves past it, and the records before it are confirmed too (cumulative).
pub async fn ack(
    state: &AppState,
    view: TopicView,
    id: &str,
    receipt: Option<&str>,
) -> Result<StatusCode, ApiError> {
    let (partition, offset, generation, group) = parse_ack(id, receipt)?;
    if partition >= partitions_of(&view) {
        return Err(TabaError::new(
            ErrorCode::MessageNotFound,
            "The id is not a record of this stream.",
        )
        .into());
    }
    state
        .streams
        .group_commit(
            &view.definition.name,
            &view.definition.id,
            partition,
            &group,
            generation,
            offset + 1,
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AckItem {
    id: String,
    receipt_token: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AckBody {
    messages: Vec<AckItem>,
}

/// `POST /topics/{topic}/messages/ack` on a stream: the items of each (partition, group, lease) become one commit of
/// the largest offset among them. Each item has its own result.
pub async fn ack_batch(
    state: &AppState,
    view: TopicView,
    headers: &HeaderMap,
    body: Body,
) -> Result<Response, ApiError> {
    let (max_items, max_bytes) = state.messages.batch_limits();
    let bytes = axum::body::to_bytes(body, usize::try_from(max_bytes).unwrap_or(usize::MAX))
        .await
        .map_err(|_| TabaError::new(ErrorCode::MessageTooLarge, "The body is too large."))?;
    let request: AckBody = crate::http::json::typed(headers, &bytes)?;
    if request.messages.is_empty() || request.messages.len() > max_items {
        return Err(TabaError::new(
            ErrorCode::ValidationOutOfRange,
            format!("A batch has from 1 to {max_items} messages."),
        )
        .into());
    }
    let mut results: Vec<Value> = vec![Value::Null; request.messages.len()];
    let mut commits: BTreeMap<(u32, String, u64), (u64, Vec<usize>)> = BTreeMap::new();
    for (i, item) in request.messages.iter().enumerate() {
        match parse_ack(&item.id, item.receipt_token.as_deref()) {
            Ok((partition, offset, generation, group)) if partition < partitions_of(&view) => {
                let entry = commits
                    .entry((partition, group, generation))
                    .or_insert((0, Vec::new()));
                entry.0 = entry.0.max(offset + 1);
                entry.1.push(i);
            }
            Ok(_) => {
                results[i] = error_item(&TabaError::new(
                    ErrorCode::MessageNotFound,
                    "Not a record of this stream.",
                ))
            }
            Err(e) => results[i] = error_item(&e),
        }
    }
    let calls = commits
        .into_iter()
        .map(|((partition, group, generation), (offset, positions))| {
            let view = &view;
            async move {
                let outcome = state
                    .streams
                    .group_commit(
                        &view.definition.name,
                        &view.definition.id,
                        partition,
                        &group,
                        generation,
                        offset,
                    )
                    .await;
                (positions, outcome)
            }
        });
    for (positions, outcome) in futures_util::future::join_all(calls).await {
        for i in positions {
            results[i] = match &outcome {
                Ok(()) => json!({ "status": 204, "id": request.messages[i].id }),
                Err(e) => error_item(e),
            };
        }
    }
    Ok(Json(json!({ "results": results })).into_response())
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ResetRequest {
    consumer_group: String,
    /// `earliest`, `latest` or an RFC 3339 instant, for every partition.
    #[serde(default)]
    to: Option<String>,
    /// An offset per partition (`{"0": 120, "3": 0}`); the partitions not listed do not move.
    #[serde(default)]
    offsets: Option<BTreeMap<u32, u64>>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct ResetResponse {
    /// Where the group is now in each partition that moved.
    offsets: BTreeMap<u32, u64>,
}

/// Moves a consumer group to `earliest`, `latest`, an instant, or an offset per partition (also backwards). The
/// group's leases end: its members are given the records from the new position at their next `GET`.
///
/// Permission: `manage`.
#[utoipa::path(
    put,
    path = "/topics/{topic}/offsets",
    tag = "Streams",
    operation_id = "resetOffsets",
    params(("topic" = String, Path, description = "The stream name.")),
    request_body = ResetRequest,
    responses(
        (status = 200, description = "The group's new offsets.", body = ResetResponse),
        (status = 400, description = "`validation.failed`: neither `to` nor `offsets`, or both.", body = ErrorResponse),
        (status = 404, description = "`topic.not-found`.", body = ErrorResponse),
        (status = 409, description = "`topic.wrong-type`: not a stream.", body = ErrorResponse),
        AuthErrors, RateLimited
    )
)]
pub(super) async fn reset_offsets(
    State(state): State<AppState>,
    Path(topic): Path<String>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Result<Json<ResetResponse>, ApiError> {
    let view = stream_view(&state, &topic)?;
    let request: ResetRequest = crate::http::json::typed(&headers, &body)?;
    validation::message_key("consumerGroup", &request.consumer_group)?;
    let partitions = partitions_of(&view);
    let targets: Vec<(u32, Reset)> = match (&request.to, &request.offsets) {
        (Some(to), None) => {
            let reset = match to.as_str() {
                "earliest" => Reset::Earliest,
                "latest" => Reset::Latest,
                instant => Reset::Time(time::parse_ms(instant).ok_or_else(|| {
                    field_error("to", "Use `earliest`, `latest` or an RFC 3339 instant.")
                })? as i64),
            };
            (0..partitions).map(|p| (p, reset)).collect()
        }
        (None, Some(offsets)) => {
            if let Some(p) = offsets.keys().find(|p| **p >= partitions) {
                return Err(
                    field_error("offsets", &format!("The stream has no partition {p}.")).into(),
                );
            }
            offsets
                .iter()
                .map(|(p, o)| (*p, Reset::Offset(*o)))
                .collect()
        }
        _ => return Err(field_error("to", "Give `to` or `offsets`.").into()),
    };
    let calls = targets.into_iter().map(|(partition, to)| {
        let (state, view, group) = (&state, &view, &request.consumer_group);
        async move {
            let offset = state
                .streams
                .group_reset(
                    &view.definition.name,
                    &view.definition.id,
                    partition,
                    group,
                    to,
                )
                .await?;
            Ok::<_, TabaError>((partition, offset))
        }
    });
    let mut offsets = BTreeMap::new();
    for result in futures_util::future::join_all(calls).await {
        let (partition, offset) = result?;
        offsets.insert(partition, offset);
    }
    Ok(Json(ResetResponse { offsets }))
}

fn field_error(field: &str, message: &str) -> TabaError {
    TabaError::new(ErrorCode::ValidationFailed, message).with_detail(
        field,
        ErrorCode::ValidationFailed,
        message,
    )
}

/// The member leaves its group: its partitions go to the other members at once instead of when the lease expires.
///
/// Permission: `consume`.
#[utoipa::path(
    delete,
    path = "/topics/{topic}/leases/{consumerId}",
    tag = "Streams",
    operation_id = "leaveGroup",
    params(
        ("topic" = String, Path, description = "The stream name."),
        ("consumerId" = String, Path, description = "The member."),
        ("consumerGroup" = String, Query, description = "The group.")
    ),
    responses(
        (status = 204, description = "The member's leases were given back."),
        (status = 404, description = "`topic.not-found`.", body = ErrorResponse),
        (status = 409, description = "`topic.wrong-type`: not a stream.", body = ErrorResponse),
        AuthErrors, RateLimited
    )
)]
pub(super) async fn leave(
    State(state): State<AppState>,
    Path((topic, member)): Path<(String, String)>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<StatusCode, ApiError> {
    let view = stream_view(&state, &topic)?;
    let group = required(&params, "consumerGroup")?;
    validation::message_key("consumerId", &member)?;
    state
        .streams
        .group_leave(
            &view.definition.name,
            &view.definition.id,
            partitions_of(&view),
            &group,
            &member,
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
