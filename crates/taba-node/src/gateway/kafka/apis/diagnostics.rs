//! `DescribeProducers`, `DescribeTransactions` and `ListTransactions` v0 (KIP-664): what `kafka-transactions.sh` and the
//! admin clients ask to find a transaction that holds a partition back (doc 39). Nothing changes here.
//!
//! The transactions are the ones of Kafka producers, by `transactional.id`: a token only sees the ids its prefixes reach.
//! A native transaction has its own route, `GET /transactions/{id}` (doc 55).

use std::collections::BTreeMap;

use super::Ctx;
use super::group::resolve;
use super::meta::all_streams;
use super::transactions::may_use;
use crate::engine::txn::open::{Record, State};
use crate::gateway::kafka::codec::{Reader, Result, Writer};
use crate::gateway::kafka::{code_of, error};

/// The name Kafka gives the state.
pub fn state_name(state: State) -> &'static str {
    match state {
        State::Empty => "Empty",
        State::Open => "Ongoing",
        State::Committing => "PrepareCommit",
        State::Aborting => "PrepareAbort",
        State::Committed => "CompleteCommit",
        State::Aborted => "CompleteAbort",
    }
}

/// The states Kafka has, to tell a filter it does not know.
const STATES: [&str; 8] = [
    "Empty",
    "Ongoing",
    "PrepareCommit",
    "PrepareAbort",
    "CompleteCommit",
    "CompleteAbort",
    "Dead",
    "PrepareEpochFence",
];

pub async fn describe_producers(ctx: &Ctx<'_>, body: &[u8]) -> Result<Vec<u8>> {
    let mut r = Reader::new(body);
    let topics = r.array(true, |r| {
        let name = r.string(true)?;
        let partitions = r.array(true, Reader::i32)?;
        r.tags_if(true)?;
        Ok((name, partitions))
    })?;
    r.tags_if(true)?;
    let mut answers = Vec::with_capacity(topics.len());
    for (name, partitions) in topics {
        let topic = resolve(ctx, &name).await;
        let mut found = Vec::with_capacity(partitions.len());
        for partition in partitions {
            let producers = match (&topic, u32::try_from(partition)) {
                (Ok(t), Ok(p)) if p < t.partitions => ctx
                    .kafka
                    .streams
                    .partition_producers(&t.topic, &t.id, p)
                    .await
                    .map_err(|e| code_of(e.status(), e.code.as_str(), &e.message)),
                (Ok(_), _) => Err(error::UNKNOWN_TOPIC_OR_PARTITION),
                (Err(code), _) => Err(*code),
            };
            found.push((partition, producers));
        }
        answers.push((name, found));
    }
    let mut w = Writer::new();
    w.i32(0);
    w.array(&answers, true, |w, (name, partitions)| {
        w.string(name, true);
        w.array(partitions, true, |w, (partition, producers)| {
            let code = producers.as_ref().err().copied().unwrap_or(error::NONE);
            w.i32(*partition).i16(code).nullable_string(None, true);
            w.array(
                producers.as_deref().unwrap_or_default(),
                true,
                |w, (id, producer)| {
                    let start = producer
                        .open
                        .and_then(|(first, _)| i64::try_from(first).ok())
                        .unwrap_or(-1);
                    w.i64(*id)
                        .i32(i32::from(producer.epoch))
                        .i32(producer.last_sequence)
                        .i64(i64::try_from(producer.at_ms).unwrap_or(i64::MAX));
                    // The epoch of the coordinator is not kept in the partition.
                    w.i32(-1).i64(start).tags_if(true);
                },
            );
            w.tags_if(true);
        });
        w.tags_if(true);
    });
    w.tags_if(true);
    Ok(w.buf)
}

/// The Kafka name of each stream the token reaches, by its Taba name.
async fn kafka_names(ctx: &Ctx<'_>) -> BTreeMap<String, String> {
    all_streams(ctx)
        .await
        .into_iter()
        .map(|meta| (ctx.kafka.topic_of(&meta.name), meta.name))
        .collect()
}

pub async fn describe_transactions(ctx: &Ctx<'_>, body: &[u8]) -> Result<Vec<u8>> {
    let mut r = Reader::new(body);
    let ids = r.array(true, |r| r.string(true))?;
    r.tags_if(true)?;
    let mut answers: Vec<(String, std::result::Result<Record, i16>)> =
        Vec::with_capacity(ids.len());
    for id in ids {
        let found = if may_use(ctx, &id) {
            match ctx.kafka.transactions.describe(&id).await {
                Ok(Some(record)) => Ok(record),
                Ok(None) => Err(error::TRANSACTIONAL_ID_NOT_FOUND),
                Err(_) => Err(error::COORDINATOR_NOT_AVAILABLE),
            }
        } else {
            Err(error::TRANSACTIONAL_ID_AUTHORIZATION_FAILED)
        };
        answers.push((id, found));
    }
    let names = if answers
        .iter()
        .any(|(_, found)| found.as_ref().is_ok_and(|r| !r.partitions.is_empty()))
    {
        kafka_names(ctx).await
    } else {
        BTreeMap::new()
    };
    let mut w = Writer::new();
    w.i32(0);
    w.array(&answers, true, |w, (id, found)| {
        let record = found.as_ref().ok();
        w.i16(found.as_ref().err().copied().unwrap_or(error::NONE))
            .string(id, true)
            .string(record.map_or("", |r| state_name(r.state)), true)
            .i32(record.map_or(0, |r| i32::try_from(r.timeout_ms).unwrap_or(i32::MAX)))
            .i64(match record {
                Some(r) if r.state != State::Empty => i64::try_from(r.since_ms).unwrap_or(i64::MAX),
                _ => -1,
            })
            .i64(record.map_or(-1, |r| r.producer_id))
            .i16(record.map_or(-1, |r| r.epoch));
        // The partitions of the topics the token reaches.
        let mut topics: BTreeMap<&str, Vec<i32>> = BTreeMap::new();
        for target in record.map_or(&[][..], |r| &r.partitions[..]) {
            if let (Some(name), Ok(p)) = (names.get(&target.topic), i32::try_from(target.partition))
            {
                topics.entry(name).or_default().push(p);
            }
        }
        let topics: Vec<_> = topics.into_iter().collect();
        w.array(&topics, true, |w, (name, partitions)| {
            w.string(name, true);
            w.array(partitions, true, |w, p| {
                w.i32(*p);
            });
            w.tags_if(true);
        });
        w.tags_if(true);
    });
    w.tags_if(true);
    Ok(w.buf)
}

pub async fn list_transactions(ctx: &Ctx<'_>, body: &[u8]) -> Result<Vec<u8>> {
    let mut r = Reader::new(body);
    let states = r.array(true, |r| r.string(true))?;
    let producers = r.array(true, Reader::i64)?;
    r.tags_if(true)?;
    let unknown: Vec<&String> = states
        .iter()
        .filter(|s| !STATES.contains(&s.as_str()))
        .collect();
    let (code, mut found) = match ctx.kafka.transactions.list().await {
        Ok(found) => (error::NONE, found),
        Err(_) => (error::COORDINATOR_NOT_AVAILABLE, Vec::new()),
    };
    found.retain(|(id, record)| {
        may_use(ctx, id)
            && (states.is_empty() || states.iter().any(|s| s == state_name(record.state)))
            && (producers.is_empty() || producers.contains(&record.producer_id))
    });
    let mut w = Writer::new();
    w.i32(0).i16(code);
    w.array(&unknown, true, |w, state| {
        w.string(state, true);
    });
    w.array(&found, true, |w, (id, record)| {
        w.string(id, true)
            .i64(record.producer_id)
            .string(state_name(record.state), true)
            .tags_if(true);
    });
    w.tags_if(true);
    Ok(w.buf)
}
