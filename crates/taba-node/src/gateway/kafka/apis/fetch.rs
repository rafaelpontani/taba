//! `Fetch` v4 to v11 and `ListOffsets` v1 to v5.
//!
//! A fetch reads each partition from its offset with `GET /topics/{topic}/messages?partition=p&offset=o` and
//! `Accept: application/vnd.taba.batch`: the answer is the batches as they are on disk, which go to the client as they
//! are, and the `taba-start-offset` and `taba-end-offset` headers (the confirmed end is the high watermark). Every
//! partition is read at the same time without waiting; when that brings less than `min_bytes`, they are read again
//! with `max_wait_ms` and the first one that has records ends the wait. Fetch sessions (KIP-227) are not kept: the
//! answer has session `0` and the client sends full fetches.
//!
//! A `read_committed` client is given up to where the first open transaction begins and the list of the aborted ones,
//! which it leaves out by itself; `read_uncommitted` gets everything the quorum has.

use axum::http::{HeaderMap, Method};
use futures_util::StreamExt;
use futures_util::stream::FuturesUnordered;

use super::{Ctx, segment};
use crate::core::time;
use crate::engine::log::BATCH_MEDIA_TYPE;
use crate::engine::log::Isolation;
use crate::gateway::backend::{Call, GatewayCall};
use crate::gateway::kafka::codec::{Reader, Result, Writer};
use crate::gateway::kafka::{code_of, error};
use crate::http::streams::{ABORTED_HEADER, STABLE_HEADER};
use crate::storage::log::producers::Aborted;

/// The most `max_wait_ms` honoured (the client API waits at most 20 s).
const MAX_WAIT_MS: u64 = 20_000;

struct FetchPartition {
    partition: i32,
    offset: i64,
}

struct FetchTopic {
    name: String,
    partitions: Vec<FetchPartition>,
}

/// What one partition read gave.
#[derive(Debug, Clone, Default)]
pub struct PartitionRead {
    pub error: i16,
    pub high_watermark: i64,
    pub log_start: i64,
    /// Where the first open transaction begins.
    pub stable: i64,
    pub aborted: Vec<Aborted>,
    pub records: Vec<u8>,
}

impl PartitionRead {
    fn failed(error: i16) -> Self {
        Self {
            error,
            high_watermark: -1,
            log_start: -1,
            stable: -1,
            ..Self::default()
        }
    }
}

/// The isolation level of a request.
fn isolation_of(level: i8) -> Isolation {
    if level == 1 {
        Isolation::Committed
    } else {
        Isolation::Uncommitted
    }
}

fn header_i64(headers: &HeaderMap, name: &str) -> i64 {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .unwrap_or(-1)
}

/// Reads one partition from `start` (`offset=…`, or `from=earliest|latest|<instant>`), waiting up to `wait_ms`.
pub async fn read_partition(
    ctx: &Ctx<'_>,
    topic: &str,
    partition: i32,
    start: &str,
    wait_ms: u64,
    isolation: Isolation,
) -> PartitionRead {
    let fail = PartitionRead::failed;
    if partition < 0 {
        return fail(error::UNKNOWN_TOPIC_OR_PARTITION);
    }
    let path = format!(
        "/topics/{}/messages?partition={partition}&{start}&maxMessages=10000",
        segment(&ctx.kafka.topic_of(topic))
    );
    let reply = ctx
        .kafka
        .backend
        .request(
            ctx.caller,
            Call {
                method: Method::GET,
                path_and_query: &path,
                content_type: None,
                accept: Some(BATCH_MEDIA_TYPE),
                body: Vec::new(),
                gateway: Some(GatewayCall {
                    wait_ms: Some(wait_ms.min(MAX_WAIT_MS)),
                    raw: Some(isolation),
                    ..GatewayCall::default()
                }),
            },
        )
        .await;
    match reply {
        Ok(reply) if reply.is_success() => PartitionRead {
            error: error::NONE,
            high_watermark: header_i64(&reply.headers, "taba-end-offset"),
            log_start: header_i64(&reply.headers, "taba-start-offset"),
            stable: header_i64(&reply.headers, STABLE_HEADER),
            aborted: reply
                .headers
                .get(ABORTED_HEADER)
                .and_then(|v| serde_json::from_slice(v.as_bytes()).ok())
                .unwrap_or_default(),
            records: reply.body,
        },
        Ok(reply) => {
            let failure = reply.failure();
            if failure.code.starts_with("validation.") && failure.message.contains("partition") {
                return fail(error::UNKNOWN_TOPIC_OR_PARTITION);
            }
            fail(code_of(failure.status, &failure.code, &failure.message))
        }
        Err(failure) => fail(code_of(failure.status, &failure.code, &failure.message)),
    }
}

pub async fn fetch(ctx: &Ctx<'_>, body: &[u8]) -> Result<Vec<u8>> {
    let v = ctx.version();
    let mut r = Reader::new(body);
    let _replica = r.i32()?;
    let max_wait_ms = r.i32()?;
    let min_bytes = r.i32()?;
    let max_bytes = r.i32()?;
    let isolation = isolation_of(r.i8()?);
    if v >= 7 {
        let _session_id = r.i32()?;
        let _session_epoch = r.i32()?;
    }
    let topics = r.array(false, |r| {
        let name = r.string(false)?;
        let partitions = r.array(false, |r| {
            let partition = r.i32()?;
            if v >= 9 {
                let _leader_epoch = r.i32()?;
            }
            let offset = r.i64()?;
            if v >= 5 {
                let _log_start = r.i64()?;
            }
            let _partition_max = r.i32()?;
            Ok(FetchPartition { partition, offset })
        })?;
        Ok(FetchTopic { name, partitions })
    })?;
    // The forgotten topics (v7) and the rack (v11) only matter to fetch sessions and replicas.

    let flat: Vec<(usize, &FetchTopic, &FetchPartition)> = topics
        .iter()
        .flat_map(|t| t.partitions.iter().map(move |p| (t, p)))
        .enumerate()
        .map(|(i, (t, p))| (i, t, p))
        .collect();
    let read_all = |wait: u64| {
        flat.iter()
            .map(move |(i, t, p)| async move {
                let start = format!("offset={}", p.offset.max(0));
                let read = if p.offset < 0 {
                    PartitionRead::failed(error::OFFSET_OUT_OF_RANGE)
                } else {
                    read_partition(ctx, &t.name, p.partition, &start, wait, isolation).await
                };
                (*i, read)
            })
            .collect::<FuturesUnordered<_>>()
    };
    let mut results: Vec<PartitionRead> = vec![PartitionRead::default(); flat.len()];
    let mut first = read_all(0);
    while let Some((i, read)) = first.next().await {
        results[i] = read;
    }
    let bytes: usize = results.iter().map(|r| r.records.len()).sum();
    let wait = u64::try_from(max_wait_ms).unwrap_or(0);
    let has_error = results.iter().any(|r| r.error != error::NONE);
    if bytes < usize::try_from(min_bytes.max(1)).unwrap_or(1) && wait > 0 && !has_error {
        let mut waiting = read_all(wait);
        while let Some((i, read)) = waiting.next().await {
            let done = !read.records.is_empty() || read.error != error::NONE;
            results[i] = read;
            if done {
                break;
            }
        }
    }
    // Beyond `max_bytes` the other partitions go without records (the first one may pass it, as in Kafka).
    let budget = usize::try_from(max_bytes).unwrap_or(usize::MAX);
    let mut used = 0usize;
    for read in &mut results {
        if used >= budget {
            read.records.clear();
        }
        used += read.records.len();
    }

    let mut w = Writer::new();
    w.i32(0);
    if v >= 7 {
        w.i16(error::NONE).i32(0);
    }
    let mut position = 0usize;
    w.array_len(topics.len(), false);
    for topic in &topics {
        w.string(&topic.name, false);
        w.array_len(topic.partitions.len(), false);
        for p in &topic.partitions {
            let read = &results[position];
            position += 1;
            w.i32(p.partition)
                .i16(read.error)
                .i64(read.high_watermark)
                .i64(read.stable);
            if v >= 5 {
                w.i64(read.log_start);
            }
            if isolation == Isolation::Committed {
                w.array(&read.aborted, false, |w, a| {
                    w.i64(a.producer_id)
                        .i64(i64::try_from(a.first).unwrap_or(i64::MAX));
                });
            } else {
                w.null_array(false);
            }
            if v >= 11 {
                w.i32(-1);
            }
            w.nullable_bytes(Some(&read.records), false);
        }
    }
    Ok(w.buf)
}

/// The timestamp of `ListOffsets` that means the end of the log.
pub const LATEST: i64 = -1;
/// The timestamp that means the first offset still retained.
pub const EARLIEST: i64 = -2;

pub async fn list_offsets(ctx: &Ctx<'_>, body: &[u8]) -> Result<Vec<u8>> {
    let v = ctx.version();
    let mut r = Reader::new(body);
    let _replica = r.i32()?;
    // A request without it (v1) is of a client that knows no transactions.
    let isolation = isolation_of(if v >= 2 { r.i8()? } else { 0 });
    let topics = r.array(false, |r| {
        let name = r.string(false)?;
        let partitions = r.array(false, |r| {
            let partition = r.i32()?;
            if v >= 4 {
                let _leader_epoch = r.i32()?;
            }
            Ok((partition, r.i64()?))
        })?;
        Ok((name, partitions))
    })?;
    let calls = topics.iter().map(|(name, partitions)| async move {
        let offsets = partitions.iter().map(|(partition, timestamp)| async move {
            (
                *partition,
                *timestamp,
                offset_for(ctx, name, *partition, *timestamp, isolation).await,
            )
        });
        (name, futures_util::future::join_all(offsets).await)
    });
    let results = futures_util::future::join_all(calls).await;
    let mut w = Writer::new();
    if v >= 2 {
        w.i32(0);
    }
    w.array(&results, false, |w, (name, partitions)| {
        w.string(name, false);
        w.array(
            partitions,
            false,
            |w, (partition, timestamp, (code, offset))| {
                w.i32(*partition).i16(*code);
                let ts = if *timestamp >= 0 && *offset >= 0 {
                    *timestamp
                } else {
                    -1
                };
                w.i64(ts).i64(*offset);
                if v >= 4 {
                    w.i32(0);
                }
            },
        );
    });
    Ok(w.buf)
}

/// The offset of a `ListOffsets` timestamp: the end, the start, or the first record at or after the instant (`-1`
/// when there is none).
async fn offset_for(
    ctx: &Ctx<'_>,
    topic: &str,
    partition: i32,
    timestamp: i64,
    isolation: Isolation,
) -> (i16, i64) {
    let start = match timestamp {
        LATEST => "from=latest".to_owned(),
        EARLIEST => "from=earliest".to_owned(),
        t if t >= 0 => format!(
            "from={}",
            segment(&time::format_ms(u64::try_from(t).unwrap_or(0)))
        ),
        _ => return (error::INVALID_REQUEST, -1),
    };
    let read = read_partition(ctx, topic, partition, &start, 0, isolation).await;
    if read.error != error::NONE {
        return (read.error, -1);
    }
    match timestamp {
        LATEST if isolation == Isolation::Committed => (error::NONE, read.stable),
        LATEST => (error::NONE, read.high_watermark),
        EARLIEST => (error::NONE, read.log_start),
        _ => (error::NONE, first_offset_at(&read.records, timestamp)),
    }
}

/// The offset of the first record of `batches` whose timestamp is at or after `timestamp`; `-1` when none is.
pub fn first_offset_at(batches: &[u8], timestamp: i64) -> i64 {
    use crate::storage::log::batch::{Batches, Records};
    for (header, batch) in Batches::new(batches).flatten() {
        if header.max_timestamp < timestamp {
            continue;
        }
        for record in Records::of_batch(batch).flatten() {
            if header.record_timestamp(record.timestamp_delta) >= timestamp {
                return header
                    .base_offset
                    .saturating_add(i64::from(record.offset_delta));
            }
        }
    }
    -1
}

/// `OffsetForLeaderEpoch` v0 to v3: the end of each partition. The metadata gives every partition the leader epoch
/// `0`, so the end of the epoch a client asks about is the end of the partition (the committed offset), and a client
/// that checks its position after a change of leader finds no truncation (PRB-145, D366).
pub async fn offset_for_leader_epoch(ctx: &Ctx<'_>, body: &[u8]) -> Result<Vec<u8>> {
    let v = ctx.version();
    let mut r = Reader::new(body);
    if v >= 3 {
        let _replica = r.i32()?;
    }
    let topics = r.array(false, |r| {
        let name = r.string(false)?;
        let partitions = r.array(false, |r| {
            let partition = r.i32()?;
            if v >= 2 {
                let _current_leader_epoch = r.i32()?;
            }
            let _leader_epoch = r.i32()?;
            Ok(partition)
        })?;
        Ok((name, partitions))
    })?;
    let calls = topics.iter().map(|(name, partitions)| async move {
        let ends = partitions.iter().map(|partition| async move {
            (
                *partition,
                offset_for(ctx, name, *partition, LATEST, Isolation::Uncommitted).await,
            )
        });
        (name, futures_util::future::join_all(ends).await)
    });
    let results = futures_util::future::join_all(calls).await;
    let mut w = Writer::new();
    if v >= 2 {
        w.i32(0);
    }
    w.array(&results, false, |w, (name, partitions)| {
        w.string(name, false);
        w.array(partitions, false, |w, (partition, (code, offset))| {
            w.i16(*code).i32(*partition);
            if v >= 1 {
                w.i32(if *code == error::NONE { 0 } else { -1 });
            }
            w.i64(*offset);
        });
    });
    Ok(w.buf)
}
