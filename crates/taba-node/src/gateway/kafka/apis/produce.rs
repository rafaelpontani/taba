//! `Produce` v3 to v8: the record batches of each partition go, as the client wrote them, to
//! `POST /topics/{topic}/messages?partition=p&acks=…` with `Content-Type: application/vnd.taba.batch`, every partition at
//! the same time. The client's `acks` is the stream's: `-1` (all) is `quorum`, `1` is `leader` and `0` is `none`, which
//! Kafka answers with nothing at all (D299).
//! The `transactional.id` goes along: the partition checks the first batch of a transaction with its coordinator.

use axum::http::Method;

use super::{Ctx, segment};
use crate::engine::log::BATCH_MEDIA_TYPE;
use crate::gateway::backend::{Call, GatewayCall};
use crate::gateway::kafka::codec::{Reader, Result, Writer};
use crate::gateway::kafka::{code_of_failure, error};

struct PartitionData<'a> {
    index: i32,
    records: Option<&'a [u8]>,
}

struct TopicData<'a> {
    name: String,
    partitions: Vec<PartitionData<'a>>,
}

/// The outcome of one partition.
struct Outcome {
    index: i32,
    error: i16,
    base_offset: i64,
    message: Option<String>,
}

fn acks_of(acks: i16) -> Option<&'static str> {
    match acks {
        -1 => Some("quorum"),
        1 => Some("leader"),
        0 => Some("none"),
        _ => None,
    }
}

pub async fn produce(ctx: &Ctx<'_>, body: &[u8]) -> Result<Option<Vec<u8>>> {
    let v = ctx.version();
    let mut r = Reader::new(body);
    let transactional = r.nullable_string(false)?;
    let acks = r.i16()?;
    let _timeout = r.i32()?;
    let topics = r.array(false, |r| {
        let name = r.string(false)?;
        let partitions = r.array(false, |r| {
            Ok(PartitionData {
                index: r.i32()?,
                records: r.nullable_bytes(false)?,
            })
        })?;
        Ok(TopicData { name, partitions })
    })?;
    let transactional = transactional.as_deref();
    let refused = if transactional.is_some_and(|id| !super::transactions::may_use(ctx, id)) {
        Some(error::TRANSACTIONAL_ID_AUTHORIZATION_FAILED)
    } else if acks_of(acks).is_none() {
        Some(error::INVALID_REQUIRED_ACKS)
    } else {
        None
    };
    let acks_name = acks_of(acks).unwrap_or("quorum");
    let calls = topics.iter().map(|topic| async move {
        let partitions = topic.partitions.iter().map(|p| async move {
            if let Some(code) = refused {
                return Outcome {
                    index: p.index,
                    error: code,
                    base_offset: -1,
                    message: None,
                };
            }
            produce_partition(ctx, &topic.name, p, acks_name, transactional).await
        });
        (
            topic.name.as_str(),
            futures_util::future::join_all(partitions).await,
        )
    });
    let results = futures_util::future::join_all(calls).await;
    if acks == 0 {
        return Ok(None);
    }
    let mut w = Writer::new();
    w.array(&results, false, |w, (name, outcomes)| {
        w.string(name, false);
        w.array(outcomes, false, |w, o| {
            w.i32(o.index).i16(o.error).i64(o.base_offset);
            w.i64(-1);
            if v >= 5 {
                w.i64(-1);
            }
            if v >= 8 {
                w.array_len(0, false);
                w.nullable_string(o.message.as_deref(), false);
            }
        });
    });
    w.i32(0);
    Ok(Some(w.buf))
}

async fn produce_partition(
    ctx: &Ctx<'_>,
    topic: &str,
    p: &PartitionData<'_>,
    acks: &str,
    transactional: Option<&str>,
) -> Outcome {
    let fail = |error: i16, message: Option<String>| Outcome {
        index: p.index,
        error,
        base_offset: -1,
        message,
    };
    let Some(records) = p.records.filter(|r| !r.is_empty()) else {
        return fail(error::CORRUPT_MESSAGE, Some("No records.".to_owned()));
    };
    let Ok(partition) = u32::try_from(p.index) else {
        return fail(error::UNKNOWN_TOPIC_OR_PARTITION, None);
    };
    let path = format!(
        "/topics/{}/messages?partition={partition}&acks={acks}",
        segment(&ctx.kafka.topic_of(topic))
    );
    let reply = ctx
        .kafka
        .backend
        .request(
            ctx.caller,
            Call {
                method: Method::POST,
                path_and_query: &path,
                content_type: Some(BATCH_MEDIA_TYPE),
                accept: None,
                body: records.to_vec(),
                gateway: transactional.map(|id| GatewayCall {
                    transactional_id: Some(id.to_owned()),
                    ..GatewayCall::default()
                }),
            },
        )
        .await;
    match reply {
        Ok(reply) if reply.is_success() => {
            let body = reply.json();
            Outcome {
                index: p.index,
                error: error::NONE,
                base_offset: body["offsets"][0]["base"]
                    .as_i64()
                    .or_else(|| body["offset"].as_i64())
                    .unwrap_or(-1),
                message: None,
            }
        }
        Ok(reply) => {
            let failure = reply.failure();
            // A partition the stream does not have is the client's stale metadata.
            let code = if failure.code == "validation.out-of-range"
                && failure.message.contains("partitions")
            {
                error::UNKNOWN_TOPIC_OR_PARTITION
            } else {
                code_of_failure(&failure)
            };
            fail(code, Some(failure.message))
        }
        Err(failure) => fail(code_of_failure(&failure), Some(failure.message)),
    }
}
