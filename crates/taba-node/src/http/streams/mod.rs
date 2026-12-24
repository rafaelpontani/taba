//! The client API of a stream topic (doc 53): the same routes as a queue's messages, which hand over here when the
//! topic is a stream (`publish`, `publish_batch`, `consume`, `ack`, `ack_batch`), and the routes only a stream has
//! (`POST /topics/{topic}/producers`, `GET /topics/{topic}/partitions`, `PUT /topics/{topic}/offsets`,
//! `DELETE /topics/{topic}/leases/{consumerId}`). Here the request is read and the response built; the rules live in
//! `engine::log`.

mod groups;

use std::collections::{BTreeMap, HashMap};

use axum::Json;
use axum::body::{Body, Bytes};
use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::AppState;
use super::common::ApiError;
use super::openapi::{AuthErrors, RateLimited};
use crate::core::content::{self, ContentType};
use crate::core::error::{ErrorCode, ErrorResponse, TabaError};
use crate::core::time;
use crate::core::validation;
use crate::engine::log::{
    Acks, BATCH_MEDIA_TYPE, Isolation, JsonRecord, Position, ProduceRequest, Produced, ReadRequest,
    StreamRecord, check_header_names, check_record, encode_json_records,
};
use crate::engine::messages::PublishRequest;
use crate::engine::topics::TopicView;
use crate::engine::txn::summary::Origin;

pub use groups::{ack, ack_batch};

/// What only a gateway in the process says of a call (a request extension, which no client can send; a forward to
/// another node takes it along).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GatewayCall {
    /// How long a plain read may wait, in milliseconds, instead of `waitTime` (at most 20 s): the Kafka protocol waits in
    /// milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wait_ms: Option<u64>,
    /// The batches of the read go as they are on disk, with the markers of the transactions, up to the end of this
    /// isolation; the headers `taba-stable-offset` and `taba-aborted` say what the client has to know.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw: Option<Isolation>,
    /// The transaction of the batches published.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transactional_id: Option<String>,
    /// The gateway of the client that sent the transaction (`POST /transactions`).
    #[serde(default, skip_serializing_if = "Origin::is_native")]
    pub origin: Origin,
}

/// The first open transaction of a raw read begins here.
pub const STABLE_HEADER: &str = "taba-stable-offset";
/// The aborted transactions among the batches of a raw read, in JSON.
pub const ABORTED_HEADER: &str = "taba-aborted";

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(new_producer))
        .routes(routes!(partitions))
        .routes(routes!(groups::reset_offsets))
        .routes(routes!(groups::leave))
}

/// The topic's view when it is a stream; `None` for any other type and for a topic that does not exist (the queue
/// path answers those).
pub fn stream_of(state: &AppState, topic: &str) -> Option<TopicView> {
    state
        .topics
        .get(topic)
        .ok()
        .filter(|view| view.definition.stream().is_some())
}

fn partitions_of(view: &TopicView) -> u32 {
    view.definition.stream().map_or(1, |s| s.partitions)
}

fn query_error(field: &str, message: &str) -> TabaError {
    TabaError::new(ErrorCode::ValidationFailed, message).with_detail(
        format!("query.{field}"),
        ErrorCode::ValidationFailed,
        message,
    )
}

fn not_applicable(field: &str) -> TabaError {
    TabaError::new(
        ErrorCode::ValidationNotApplicable,
        format!("`{field}` does not apply to a stream."),
    )
    .with_detail(
        field,
        ErrorCode::ValidationNotApplicable,
        "Not for a stream.",
    )
}

fn number<T: std::str::FromStr>(
    params: &HashMap<String, String>,
    field: &str,
) -> Result<Option<T>, TabaError> {
    params
        .get(field)
        .map(|text| {
            text.parse::<T>()
                .map_err(|_| query_error(field, "Not a valid number."))
        })
        .transpose()
}

/// The record headers of a publication (`headers`, a JSON object of text values; D292). A key with the reserved
/// prefix is refused.
fn record_headers(value: Option<&str>) -> Result<Vec<(String, String)>, TabaError> {
    let Some(text) = value else {
        return Ok(Vec::new());
    };
    let map: BTreeMap<String, String> = serde_json::from_str(text)
        .map_err(|_| query_error("headers", "`headers` is a JSON object of text values."))?;
    check_header_names(map.keys())?;
    Ok(map.into_iter().collect())
}

fn limit_of(view: &TopicView, state: &AppState) -> u64 {
    view.max_message_bytes()
        .unwrap_or(state.streams.rules().max_message_bytes_default)
}

/// The `Content-Type` is the binary batch format.
fn is_batch(headers: &HeaderMap) -> bool {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| {
            v.split(';')
                .next()
                .unwrap_or_default()
                .trim()
                .eq_ignore_ascii_case(BATCH_MEDIA_TYPE)
        })
}

/// The `Accept` asks for the binary batch format.
fn wants_batches(headers: &HeaderMap) -> bool {
    headers
        .get(header::ACCEPT)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.contains(BATCH_MEDIA_TYPE))
}

async fn read_body(body: Body, limit: usize) -> Result<Bytes, TabaError> {
    axum::body::to_bytes(body, limit).await.map_err(|_| {
        TabaError::new(
            ErrorCode::MessageTooLarge,
            format!("The body exceeds the limit of {limit} bytes."),
        )
    })
}

/// `POST /topics/{topic}/messages` on a stream: one record (the body, as on a queue) or, with
/// `Content-Type: application/vnd.taba.batch`, RecordBatch v2 bytes (STR-03).
pub async fn publish(
    state: &AppState,
    view: TopicView,
    params: &HashMap<String, String>,
    headers: &HeaderMap,
    body: Body,
    gateway: Option<GatewayCall>,
) -> Result<Response, ApiError> {
    for field in ["deduplicationId", "delaySeconds"] {
        if params.contains_key(field) {
            return Err(not_applicable(field).into());
        }
    }
    let acks = Acks::parse(params.get("acks").map(String::as_str))?;
    let explicit = number::<u32>(params, "partition")?;
    let partitions = partitions_of(&view);
    if is_batch(headers) {
        let bytes = read_body(body, state.streams.rules().max_batch_bytes).await?;
        let key = first_key(&bytes);
        let partition = state
            .streams
            .choose_partition(partitions, explicit, key.as_deref())?;
        let transactional_id = gateway.and_then(|g| g.transactional_id);
        let produced = produce(
            state,
            &view,
            partition,
            bytes.to_vec(),
            acks,
            transactional_id,
        )
        .await?;
        return Ok(produced_response(&produced, acks, None));
    }
    let limit = limit_of(&view, state);
    let tombstone = tombstone(params, &view)?;
    let bytes = read_body(body, usize::try_from(limit).unwrap_or(usize::MAX)).await?;
    let record = JsonRecord {
        body: bytes.to_vec(),
        content_type: (!tombstone)
            .then(|| headers.get(header::CONTENT_TYPE))
            .flatten()
            .map(|v| {
                v.to_str()
                    .map_or_else(|_| "\u{fffd}".to_owned(), str::to_owned)
            }),
        group_id: params.get("groupId").cloned(),
        headers: record_headers(params.get("headers").map(String::as_str))?,
        tombstone,
    };
    if tombstone {
        if !record.body.is_empty() {
            return Err(query_error("tombstone", "A tombstone has no body.").into());
        }
        if let Some(group) = &record.group_id {
            validation::message_key("groupId", group)?;
        }
    } else {
        check_record(&record, limit)?;
    }
    let partition = state.streams.choose_partition(
        partitions,
        explicit,
        record.group_id.as_deref().map(str::as_bytes),
    )?;
    let now = state.clock.now_millis() as i64;
    let produced = produce(
        state,
        &view,
        partition,
        encode_json_records(&[record], now),
        acks,
        None,
    )
    .await?;
    Ok(produced_response(&produced, acks, Some(now)))
}

/// `tombstone=true`: a record with no value, which removes its `groupId` from a compacted stream.
fn tombstone(params: &HashMap<String, String>, view: &TopicView) -> Result<bool, TabaError> {
    match params.get("tombstone").map(String::as_str) {
        None | Some("false") => Ok(false),
        Some("true") if compacts(view) => Ok(true),
        Some("true") => Err(not_applicable("tombstone")),
        Some(_) => Err(query_error("tombstone", "Use `true` or `false`.")),
    }
}

fn compacts(view: &TopicView) -> bool {
    view.definition
        .stream()
        .is_some_and(|s| s.cleanup.compacts())
}

/// The key of the first record of a batch body, to choose the partition when the request does not say.
fn first_key(bytes: &[u8]) -> Option<Vec<u8>> {
    let (_, batch) = crate::storage::log::batch::Batches::new(bytes)
        .next()?
        .ok()?;
    let record = crate::storage::log::batch::Records::of_batch(batch)
        .next()?
        .ok()?;
    record.key.map(<[u8]>::to_vec)
}

async fn produce(
    state: &AppState,
    view: &TopicView,
    partition: u32,
    batches: Vec<u8>,
    acks: Acks,
    transactional_id: Option<String>,
) -> Result<Produced, TabaError> {
    state
        .streams
        .produce(ProduceRequest {
            topic: view.definition.name.clone(),
            topic_id: view.definition.id.clone(),
            partition,
            batches,
            acks,
            require_key: compacts(view),
            transactional_id,
            find_from_ms: None,
        })
        .await
}

fn produced_response(produced: &Produced, acks: Acks, timestamp: Option<i64>) -> Response {
    if acks == Acks::None {
        return (
            StatusCode::ACCEPTED,
            Json(json!({ "partition": produced.partition })),
        )
            .into_response();
    }
    let status = if produced.duplicate {
        StatusCode::OK
    } else {
        StatusCode::CREATED
    };
    match (timestamp, produced.offsets.as_slice()) {
        // One JSON record: its id and offset.
        (Some(ts), [(offset, _)]) => (
            status,
            Json(json!({
                "id": crate::core::id::record_id(u64::try_from(ts).unwrap_or(0), produced.partition, *offset),
                "partition": produced.partition,
                "offset": offset,
            })),
        )
            .into_response(),
        _ => {
            let mut body = json!({
                "partition": produced.partition,
                "offsets": produced.offsets.iter().map(|(base, last)| json!({ "base": base, "last": last })).collect::<Vec<_>>(),
            });
            if produced.duplicate {
                body["duplicate"] = json!(true);
            }
            (status, Json(body)).into_response()
        }
    }
}

/// An item of a stream's `POST .../messages/batch`: the queue's item plus the record `headers` and an explicit
/// `partition`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct BatchItem {
    body: Box<serde_json::value::RawValue>,
    content_type: Option<String>,
    body_encoding: Option<String>,
    group_id: Option<String>,
    #[serde(default)]
    headers: BTreeMap<String, String>,
    partition: Option<u32>,
    // Accepted to refuse them with the stream's error.
    deduplication_id: Option<String>,
    delay_seconds: Option<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BatchBody {
    messages: Vec<BatchItem>,
}

/// `POST /topics/{topic}/messages/batch` on a stream: the items of each partition go in one batch, to each partition's
/// primary at the same time. Each item has its own result, in order.
pub async fn publish_batch(
    state: &AppState,
    view: TopicView,
    params: &HashMap<String, String>,
    headers: &HeaderMap,
    body: Body,
) -> Result<Response, ApiError> {
    let acks = Acks::parse(params.get("acks").map(String::as_str))?;
    let (max_items, max_bytes) = state.messages.batch_limits();
    let bytes = read_body(body, usize::try_from(max_bytes).unwrap_or(usize::MAX)).await?;
    let request: BatchBody = super::json::typed(headers, &bytes)?;
    if request.messages.is_empty() || request.messages.len() > max_items {
        return Err(TabaError::new(
            ErrorCode::ValidationOutOfRange,
            format!("A batch has from 1 to {max_items} messages."),
        )
        .with_detail(
            "messages",
            ErrorCode::ValidationOutOfRange,
            "Outside the range.",
        )
        .into());
    }
    let limit = limit_of(&view, state);
    let partitions = partitions_of(&view);
    let now = state.clock.now_millis() as i64;
    let mut results: Vec<Option<Value>> = vec![None; request.messages.len()];
    // partition -> (item positions, records)
    let mut lanes: BTreeMap<u32, (Vec<usize>, Vec<JsonRecord>)> = BTreeMap::new();
    for (i, item) in request.messages.into_iter().enumerate() {
        match batch_record(state, item, limit, partitions) {
            Ok((partition, record)) => {
                let lane = lanes.entry(partition).or_default();
                lane.0.push(i);
                lane.1.push(record);
            }
            Err(e) => results[i] = Some(error_item(&e)),
        }
    }
    let calls = lanes.into_iter().map(|(partition, (positions, records))| {
        let batch = encode_json_records(&records, now);
        let view = view.clone();
        async move {
            (
                positions,
                produce(state, &view, partition, batch, acks, None).await,
            )
        }
    });
    for (positions, outcome) in futures_util::future::join_all(calls).await {
        match outcome {
            Ok(produced) => {
                let base = produced.offsets.first().map(|(b, _)| *b);
                for (k, position) in positions.iter().enumerate() {
                    results[*position] = Some(match base {
                        Some(base) => {
                            let offset = base + k as u64;
                            json!({
                                "status": if produced.duplicate { 200 } else { 201 },
                                "id": crate::core::id::record_id(u64::try_from(now).unwrap_or(0), produced.partition, offset),
                                "partition": produced.partition,
                                "offset": offset,
                            })
                        }
                        None => json!({ "status": 202, "partition": produced.partition }),
                    });
                }
            }
            Err(e) => {
                for position in positions {
                    results[position] = Some(error_item(&e));
                }
            }
        }
    }
    Ok(Json(json!({ "results": results.into_iter().map(Option::unwrap_or_default).collect::<Vec<_>>() })).into_response())
}

fn batch_record(
    state: &AppState,
    item: BatchItem,
    limit: u64,
    partitions: u32,
) -> Result<(u32, JsonRecord), TabaError> {
    if item.deduplication_id.is_some() {
        return Err(not_applicable("deduplicationId"));
    }
    if item.delay_seconds.is_some() {
        return Err(not_applicable("delaySeconds"));
    }
    check_header_names(item.headers.keys())?;
    let content_type = ContentType::parse(
        item.content_type
            .as_deref()
            .unwrap_or(content::DEFAULT_CONTENT_TYPE),
    )?;
    let body = content::Body::decode(&content_type, &item.body, item.body_encoding.as_deref())?;
    let record = JsonRecord {
        body,
        content_type: item.content_type,
        group_id: item.group_id,
        headers: item.headers.into_iter().collect(),
        tombstone: false,
    };
    check_record(&record, limit)?;
    let partition = state.streams.choose_partition(
        partitions,
        item.partition,
        record.group_id.as_deref().map(str::as_bytes),
    )?;
    Ok((partition, record))
}

pub(crate) fn error_item(e: &TabaError) -> Value {
    json!({ "status": e.status(), "error": { "code": e.code.as_str(), "message": e.message } })
}

/// A record as the API delivers it (doc 53): the queue's `Message` fields that apply, plus `partition`, `offset` and
/// `headers`.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = StreamRecord)]
pub(crate) struct RecordDto {
    /// Derived from the timestamp, the partition and the offset (D291).
    id: String,
    #[schema(value_type = serde_json::Value)]
    body: content::Body,
    content_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    body_encoding: Option<&'static str>,
    #[schema(format = DateTime)]
    published_at: String,
    /// The record's key.
    #[serde(skip_serializing_if = "Option::is_none")]
    group_id: Option<String>,
    partition: u32,
    offset: u64,
    headers: BTreeMap<String, Option<String>>,
    /// Only when read by a consumer group: confirms the record (and the ones before it) with the ack routes.
    #[serde(skip_serializing_if = "Option::is_none")]
    receipt_token: Option<String>,
    /// Only on a record with no value, which removes its key from a compacted stream.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    tombstone: bool,
}

impl RecordDto {
    pub(crate) fn new(record: StreamRecord, receipt_token: Option<String>) -> Self {
        let id = record.id();
        let body = match ContentType::parse(&record.content_type) {
            Ok(ct) => content::Body::render(&ct, &record.value),
            Err(_) => content::Body::render(
                &ContentType::parse("application/octet-stream").expect("a valid media type"),
                &record.value,
            ),
        };
        Self {
            id,
            body_encoding: body.encoding(),
            body,
            content_type: record.content_type,
            published_at: time::format_ms(u64::try_from(record.timestamp).unwrap_or(0)),
            group_id: record.key.map(|k| String::from_utf8_lossy(&k).into_owned()),
            partition: record.partition,
            offset: record.offset,
            headers: record.headers.into_iter().collect(),
            receipt_token,
            tombstone: record.tombstone,
        }
    }
}

/// Where a read without a group starts: `offset`, or `from` (`earliest`, `latest` or an instant).
fn position(params: &HashMap<String, String>) -> Result<Position, TabaError> {
    if let Some(offset) = number::<u64>(params, "offset")? {
        if params.contains_key("from") {
            return Err(query_error("from", "Use `offset` or `from`, not both."));
        }
        return Ok(Position::Offset(offset));
    }
    match params.get("from").map(String::as_str) {
        None | Some("earliest") => Ok(Position::Earliest),
        Some("latest") => Ok(Position::Latest),
        Some(instant) => time::parse_ms(instant)
            .map(|ms| Position::Time(ms as i64))
            .ok_or_else(|| query_error("from", "Use `earliest`, `latest` or an RFC 3339 instant.")),
    }
}

/// `isolation`: only what was committed (the default) or everything the quorum has.
fn isolation_of(params: &HashMap<String, String>) -> Result<Isolation, TabaError> {
    match params.get("isolation").map(String::as_str) {
        None | Some("committed") => Ok(Isolation::Committed),
        Some("uncommitted") => Ok(Isolation::Uncommitted),
        Some(_) => Err(query_error(
            "isolation",
            "Use `committed` or `uncommitted`.",
        )),
    }
}

/// `maxMessages` (1 to 10000, default 10) and `waitTime` (0 to 20 s).
fn read_limits(params: &HashMap<String, String>) -> Result<(usize, u64), TabaError> {
    let max = number::<u64>(params, "maxMessages")?.unwrap_or(10);
    validation::in_range("maxMessages", max, (1, 10_000)).map_err(|e| {
        e.with_detail(
            "query.maxMessages",
            ErrorCode::ValidationOutOfRange,
            "1 to 10000.",
        )
    })?;
    let wait = number::<u64>(params, "waitTime")?.unwrap_or(0);
    validation::in_range("waitTime", wait, (0, 20)).map_err(|e| {
        e.with_detail(
            "query.waitTime",
            ErrorCode::ValidationOutOfRange,
            "0 to 20.",
        )
    })?;
    Ok((max as usize, wait * 1000))
}

/// `GET /topics/{topic}/messages` on a stream: with `consumerGroup`, the records of the member's partitions
/// (`groups.rs`); without it, the records of one `partition` from `offset` or `from`.
pub async fn consume(
    state: &AppState,
    view: TopicView,
    params: &HashMap<String, String>,
    headers: &HeaderMap,
    gateway: Option<GatewayCall>,
) -> Result<Response, ApiError> {
    for field in ["visibilityTimeout", "autoCreate"] {
        if params.contains_key(field) {
            return Err(not_applicable(field).into());
        }
    }
    if params.contains_key("consumerGroup") {
        return groups::consume(state, view, params).await;
    }
    let partitions = partitions_of(&view);
    let partition = match number::<u32>(params, "partition")? {
        Some(p) if p < partitions => p,
        Some(_) => return Err(query_error("partition", "Outside the stream's partitions.").into()),
        None if partitions == 1 => 0,
        None => {
            return Err(TabaError::new(
                ErrorCode::ValidationRequired,
                "A stream with more than one partition is read with `partition` or with `consumerGroup`.",
            )
            .with_detail("query.partition", ErrorCode::ValidationRequired, "Required.")
            .into());
        }
    };
    let (max, wait_ms) = read_limits(params)?;
    let gateway = gateway.unwrap_or_default();
    let wait_ms = gateway.wait_ms.map_or(wait_ms, |ms| ms.min(20_000));
    let isolation = match gateway.raw {
        Some(isolation) => isolation,
        None => isolation_of(params)?,
    };
    let reply = state
        .streams
        .read(ReadRequest {
            topic: view.definition.name.clone(),
            topic_id: view.definition.id.clone(),
            partition,
            position: position(params)?,
            max_records: max,
            max_bytes: state.streams.rules().fetch_max_bytes,
            wait_ms,
            isolation,
            raw: gateway.raw.is_some(),
        })
        .await?;
    let headers_out = |response: &mut Response, next: u64| {
        let h = response.headers_mut();
        for (name, value) in [
            ("taba-partition", u64::from(reply.partition)),
            ("taba-next-offset", next),
            ("taba-start-offset", reply.start_offset),
            ("taba-end-offset", reply.end_offset),
        ] {
            h.insert(name, HeaderValue::from(value));
        }
        if let Some(stable) = reply.stable_offset {
            h.insert(STABLE_HEADER, HeaderValue::from(stable));
        }
        if let Some(aborted) = (!reply.aborted.is_empty())
            .then(|| serde_json::to_string(&reply.aborted).ok())
            .flatten()
            .and_then(|text| HeaderValue::from_str(&text).ok())
        {
            h.insert(ABORTED_HEADER, aborted);
        }
    };
    if wants_batches(headers) {
        let mut response = Response::new(Body::from(reply.batches.clone()));
        response.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static(BATCH_MEDIA_TYPE),
        );
        headers_out(&mut response, reply.next_offset);
        return Ok(response);
    }
    let records = reply.records(max)?;
    // Cut at `maxMessages`: the next read starts after the last one. Else after everything read.
    let next = match records.last() {
        Some(last) if records.len() == max => last.offset + 1,
        _ => reply.next_offset,
    };
    let mut response = Json(json!({
        "messages": records.into_iter().map(|r| RecordDto::new(r, None)).collect::<Vec<_>>(),
        "partition": reply.partition,
        "nextOffset": next,
    }))
    .into_response();
    headers_out(&mut response, next);
    Ok(response)
}

/// The copies of a distributor publication that go to streams (STR-07): one record each, in the partition of the
/// `groupId` (or the next in turn), with the quorum. `deduplicationId` is ignored; `delaySeconds` fails only these
/// items.
pub async fn distribute(
    state: &AppState,
    distributor: &TopicView,
    request: &PublishRequest,
) -> Vec<Value> {
    distribute_many(state, distributor, &[request])
        .await
        .pop()
        .unwrap_or_default()
}

/// The copies of many publications on a distributor: the records of each stream partition go in one batch, in the
/// order of the publications, to each partition's primary at the same time. One list of deliveries per publication.
pub async fn distribute_many(
    state: &AppState,
    distributor: &TopicView,
    requests: &[&PublishRequest],
) -> Vec<Vec<Value>> {
    /// The records of one partition and, for each, the publication and the place of its delivery.
    struct Lane {
        view: TopicView,
        places: Vec<(usize, usize)>,
        records: Vec<JsonRecord>,
    }
    let now = state.clock.now_millis() as i64;
    let mut deliveries: Vec<Vec<Value>> = Vec::with_capacity(requests.len());
    let mut lanes: BTreeMap<(String, u32), Lane> = BTreeMap::new();
    for (i, request) in requests.iter().enumerate() {
        let streams = state
            .topics
            .distribution_streams(&distributor.definition, &request.routing);
        let mut own = Vec::with_capacity(streams.len());
        for view in streams {
            let drafted = (|| {
                if request.delay_secs.is_some() {
                    return Err(not_applicable("delaySeconds"));
                }
                let record = JsonRecord {
                    body: request.body.to_vec(),
                    content_type: request.content_type.clone(),
                    group_id: request.group_id.clone(),
                    headers: Vec::new(),
                    tombstone: false,
                };
                check_record(&record, limit_of(&view, state))?;
                let partition = state.streams.choose_partition(
                    partitions_of(&view),
                    None,
                    record.group_id.as_deref().map(str::as_bytes),
                )?;
                Ok((partition, record))
            })();
            match drafted {
                Ok((partition, record)) => {
                    let lane = lanes
                        .entry((view.definition.name.clone(), partition))
                        .or_insert_with(|| Lane {
                            view,
                            places: Vec::new(),
                            records: Vec::new(),
                        });
                    lane.places.push((i, own.len()));
                    lane.records.push(record);
                    own.push(Value::Null);
                }
                Err(e) => own.push(failed_copy(&view.definition.name, &e)),
            }
        }
        deliveries.push(own);
    }
    let calls = lanes
        .into_iter()
        .map(|((name, partition), lane)| async move {
            let batch = encode_json_records(&lane.records, now);
            let outcome = produce(state, &lane.view, partition, batch, Acks::Quorum, None).await;
            (name, partition, lane.places, outcome)
        });
    for (name, partition, places, outcome) in futures_util::future::join_all(calls).await {
        for (k, (i, place)) in places.into_iter().enumerate() {
            deliveries[i][place] = match &outcome {
                Ok(produced) => {
                    let offset = produced.offsets.first().map_or(0, |(b, _)| *b) + k as u64;
                    json!({
                        "topic": name,
                        "id": crate::core::id::record_id(u64::try_from(now).unwrap_or(0), partition, offset),
                        "partition": partition,
                        "offset": offset,
                    })
                }
                Err(e) => failed_copy(&name, e),
            };
        }
    }
    deliveries
}

fn failed_copy(topic: &str, e: &TabaError) -> Value {
    json!({ "topic": topic, "error": { "code": e.code.as_str(), "message": e.message } })
}

/// How many streams a distributor publication reaches (they count in `topics.distributor.max-targets`).
pub fn distribution_count(
    state: &AppState,
    distributor: &TopicView,
    request: &PublishRequest,
) -> usize {
    state
        .topics
        .distribution_streams(&distributor.definition, &request.routing)
        .len()
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
struct ProducerDto {
    /// Goes in the header of every batch of this producer (`producerId`), with a sequence per partition starting at 0.
    producer_id: i64,
    producer_epoch: i16,
}

/// A new idempotent producer (D298): the connector asks once and numbers its batches per partition. A repeated batch
/// is then written once, and the forward of a publication can be repeated safely.
///
/// Permission: `publish`.
#[utoipa::path(
    post,
    path = "/topics/{topic}/producers",
    tag = "Streams",
    operation_id = "newProducer",
    params(("topic" = String, Path, description = "The stream name.")),
    responses(
        (status = 201, description = "The producer.", body = ProducerDto),
        (status = 404, description = "`topic.not-found`.", body = ErrorResponse),
        (status = 409, description = "`topic.wrong-type`: not a stream.", body = ErrorResponse),
        AuthErrors, RateLimited
    )
)]
async fn new_producer(
    State(state): State<AppState>,
    Path(topic): Path<String>,
) -> Result<(StatusCode, Json<ProducerDto>), ApiError> {
    stream_view(&state, &topic)?;
    Ok((
        StatusCode::CREATED,
        Json(ProducerDto {
            producer_id: state.streams.new_producer_id(),
            producer_epoch: 0,
        }),
    ))
}

/// The topic, which must be a stream: `404` if it does not exist, `409 topic.wrong-type` otherwise.
pub(crate) fn stream_view(state: &AppState, topic: &str) -> Result<TopicView, TabaError> {
    let view = state.topics.get(topic)?;
    if view.definition.stream().is_none() {
        return Err(TabaError::new(
            ErrorCode::TopicWrongType,
            "The topic is not a stream.",
        ));
    }
    Ok(view)
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
struct PartitionDto {
    partition: u32,
    /// The node that is the partition's primary.
    primary: Option<String>,
    replicas: Vec<String>,
    /// The first offset still retained.
    start_offset: Option<u64>,
    /// The confirmed end.
    end_offset: Option<u64>,
    /// Per consumer group: its committed offset and how many records it is behind.
    groups: BTreeMap<String, GroupLagDto>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
struct GroupLagDto {
    committed: u64,
    lag: u64,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
struct PartitionsDto {
    partitions: Vec<PartitionDto>,
}

/// The partitions of a stream: who leads and replicates each, its first retained offset, its confirmed end and the
/// lag of each consumer group. The offsets come from the partition's primary.
///
/// Permission: any valid token within its prefixes.
#[utoipa::path(
    get,
    path = "/topics/{topic}/partitions",
    tag = "Streams",
    operation_id = "listPartitions",
    params(("topic" = String, Path, description = "The stream name.")),
    responses(
        (status = 200, description = "One entry per partition.", body = PartitionsDto),
        (status = 404, description = "`topic.not-found`.", body = ErrorResponse),
        (status = 409, description = "`topic.wrong-type`: not a stream.", body = ErrorResponse),
        AuthErrors, RateLimited
    )
)]
async fn partitions(
    State(state): State<AppState>,
    Path(topic): Path<String>,
) -> Result<Json<PartitionsDto>, ApiError> {
    let view = stream_view(&state, &topic)?;
    let mut out = Vec::new();
    for partition in 0..partitions_of(&view) {
        let owners = state.streams.owners(&view.definition.id, partition);
        let info = state
            .streams
            .partition_info(&view.definition.name, &view.definition.id, partition)
            .await
            .ok();
        out.push(PartitionDto {
            partition,
            primary: owners.first().cloned(),
            replicas: owners.iter().skip(1).cloned().collect(),
            start_offset: info.as_ref().map(|i| i.start_offset),
            end_offset: info.as_ref().map(|i| i.end_offset),
            groups: info
                .map(|i| {
                    i.groups
                        .into_iter()
                        .map(|(g, committed)| {
                            (
                                g,
                                GroupLagDto {
                                    committed,
                                    lag: i.end_offset.saturating_sub(committed),
                                },
                            )
                        })
                        .collect()
                })
                .unwrap_or_default(),
        });
    }
    Ok(Json(PartitionsDto { partitions: out }))
}
