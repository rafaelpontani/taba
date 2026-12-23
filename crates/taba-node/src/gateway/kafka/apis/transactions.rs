//! The requests of a transactional producer (doc 55): `InitProducerId` v0 to v4, `AddPartitionsToTxn`,
//! `AddOffsetsToTxn` and `EndTxn` v0 to v3 and `TxnOffsetCommit` v0 to v3. The state is of the coordinator of the
//! `transactional.id` ([`crate::engine::txn::open`]); here the request is read, the permissions are checked and the
//! errors get the code the client expects in its version.
//!
//! A token with prefixes only uses the `transactional.id`s that begin with one of them: a producer that starts with
//! somebody else's would fence it.

use super::group::{group_ok, may_commit, resolve};
use super::{Ctx, flexible, key};
use crate::core::error::{ErrorCode, TabaError};
use crate::core::token::Permission;
use crate::engine::txn::open::{GroupMove, Producer, Step, Target};
use crate::gateway::kafka::codec::{Reader, Result, Writer};
use crate::gateway::kafka::error;

/// Whether the connection may produce with this `transactional.id`.
pub fn may_use(ctx: &Ctx<'_>, transactional_id: &str) -> bool {
    !transactional_id.is_empty()
        && ctx.principal.allows(Permission::Publish)
        && ctx.principal.reaches(transactional_id)
}

/// The code of a refusal of the coordinator. `knows_fenced`: the version of the request has `PRODUCER_FENCED`.
fn code_of(e: &TabaError, knows_fenced: bool) -> i16 {
    match e.code {
        ErrorCode::StreamProducerFenced if knows_fenced => error::PRODUCER_FENCED,
        ErrorCode::StreamProducerFenced => error::INVALID_PRODUCER_EPOCH,
        ErrorCode::TransactionInProgress => error::CONCURRENT_TRANSACTIONS,
        ErrorCode::TransactionInvalidState => error::INVALID_TXN_STATE,
        ErrorCode::TransactionNotFound => error::INVALID_PRODUCER_ID_MAPPING,
        // The outcome is not known: the client asks again, and the answer is the one of the first time.
        _ => error::COORDINATOR_NOT_AVAILABLE,
    }
}

pub async fn init_producer_id(ctx: &Ctx<'_>, body: &[u8]) -> Result<Vec<u8>> {
    let v = ctx.version();
    let compact = flexible(key::INIT_PRODUCER_ID, v);
    let mut r = Reader::new(body);
    let transactional = r.nullable_string(compact)?;
    let timeout = r.i32()?;
    let last = if v >= 3 {
        (r.i64()?, r.i16()?)
    } else {
        (-1, -1)
    };
    r.tags_if(compact)?;
    let outcome = match transactional {
        None => Ok((ctx.kafka.streams.new_producer_id(), 0)),
        Some(id) if !may_use(ctx, &id) => Err(error::TRANSACTIONAL_ID_AUTHORIZATION_FAILED),
        Some(id) => {
            let max = ctx.kafka.transactions.rules().timeout_max;
            match u64::try_from(timeout) {
                Ok(ms) if ms > 0 && u128::from(ms) <= max.as_millis() => ctx
                    .kafka
                    .transactions
                    .start_producer(&id, ms, (last.0 >= 0).then_some(last))
                    .await
                    .map_err(|e| code_of(&e, v >= 4)),
                _ => Err(error::INVALID_TRANSACTION_TIMEOUT),
            }
        }
    };
    let (code, (id, epoch)) = match outcome {
        Ok(producer) => (error::NONE, producer),
        Err(code) => (code, (-1, -1)),
    };
    let mut w = Writer::new();
    w.i32(0).i16(code).i64(id).i16(epoch).tags_if(compact);
    Ok(w.buf)
}

fn producer_of(r: &mut Reader<'_>, compact: bool) -> Result<Producer> {
    Ok(Producer {
        transactional_id: r.string(compact)?,
        producer_id: r.i64()?,
        epoch: r.i16()?,
    })
}

/// One step of the transaction, and the code of its refusal.
async fn step(ctx: &Ctx<'_>, producer: Producer, step: Step) -> std::result::Result<(), i16> {
    if !may_use(ctx, &producer.transactional_id) {
        return Err(error::TRANSACTIONAL_ID_AUTHORIZATION_FAILED);
    }
    ctx.kafka
        .transactions
        .step(producer, step)
        .await
        .map_err(|e| code_of(&e, ctx.version() >= 2))
}

/// The topics of an answer with one code per partition.
fn write_topics(w: &mut Writer, topics: &[(String, Vec<(i32, i16)>)], compact: bool) {
    w.array(topics, compact, |w, (name, partitions)| {
        w.string(name, compact);
        w.array(partitions, compact, |w, (partition, code)| {
            w.i32(*partition).i16(*code).tags_if(compact);
        });
        w.tags_if(compact);
    });
}

pub async fn add_partitions(ctx: &Ctx<'_>, body: &[u8]) -> Result<Vec<u8>> {
    let compact = flexible(key::ADD_PARTITIONS_TO_TXN, ctx.version());
    let mut r = Reader::new(body);
    let producer = producer_of(&mut r, compact)?;
    let topics = r.array(compact, |r| {
        let name = r.string(compact)?;
        let partitions = r.array(compact, Reader::i32)?;
        r.tags_if(compact)?;
        Ok((name, partitions))
    })?;
    r.tags_if(compact)?;
    let mut targets = Vec::new();
    let mut results: Vec<(String, Vec<(i32, i16)>)> = Vec::with_capacity(topics.len());
    let mut refused = false;
    for (name, partitions) in topics {
        let topic = if ctx.principal.allows(Permission::Publish) {
            super::group::stream(ctx, &name).await
        } else {
            Err(error::TOPIC_AUTHORIZATION_FAILED)
        };
        let mut codes = Vec::with_capacity(partitions.len());
        for partition in partitions {
            let code = match (&topic, u32::try_from(partition)) {
                (Ok(t), Ok(p)) if p < t.partitions => {
                    targets.push(Target {
                        topic: t.topic.clone(),
                        topic_id: t.id.clone(),
                        partition: p,
                    });
                    error::NONE
                }
                (Ok(_), _) => error::UNKNOWN_TOPIC_OR_PARTITION,
                (Err(code), _) => *code,
            };
            refused |= code != error::NONE;
            codes.push((partition, code));
        }
        results.push((name, codes));
    }
    // One partition that cannot be leaves all of them out.
    let rest = if refused {
        error::OPERATION_NOT_ATTEMPTED
    } else {
        match step(ctx, producer, Step::Partitions { targets }).await {
            Ok(()) => error::NONE,
            Err(code) => code,
        }
    };
    for (_, code) in results.iter_mut().flat_map(|(_, codes)| codes) {
        if *code == error::NONE {
            *code = rest;
        }
    }
    let mut w = Writer::new();
    w.i32(0);
    write_topics(&mut w, &results, compact);
    w.tags_if(compact);
    Ok(w.buf)
}

/// Whether the connection may move the offsets of the group.
fn group_allowed(ctx: &Ctx<'_>, group: &str) -> std::result::Result<(), i16> {
    if !group_ok(group) {
        return Err(error::INVALID_GROUP_ID);
    }
    if !ctx.principal.allows(Permission::Consume) {
        return Err(error::GROUP_AUTHORIZATION_FAILED);
    }
    Ok(())
}

pub async fn add_offsets(ctx: &Ctx<'_>, body: &[u8]) -> Result<Vec<u8>> {
    let compact = flexible(key::ADD_OFFSETS_TO_TXN, ctx.version());
    let mut r = Reader::new(body);
    let producer = producer_of(&mut r, compact)?;
    let group = r.string(compact)?;
    r.tags_if(compact)?;
    let code = match group_allowed(ctx, &group) {
        Ok(()) => step(ctx, producer, Step::Group { group }).await.err(),
        Err(code) => Some(code),
    };
    let mut w = Writer::new();
    w.i32(0).i16(code.unwrap_or(error::NONE)).tags_if(compact);
    Ok(w.buf)
}

pub async fn end(ctx: &Ctx<'_>, body: &[u8]) -> Result<Vec<u8>> {
    let compact = flexible(key::END_TXN, ctx.version());
    let mut r = Reader::new(body);
    let producer = producer_of(&mut r, compact)?;
    let commit = r.bool()?;
    r.tags_if(compact)?;
    let code = step(ctx, producer, Step::End { commit }).await.err();
    let mut w = Writer::new();
    w.i32(0).i16(code.unwrap_or(error::NONE)).tags_if(compact);
    Ok(w.buf)
}

/// The offsets wait in the transaction. The member and its generation are checked **after** the transaction has the group
/// (`AddOffsetsToTxn`): whoever takes the partitions over either refuses this member here or finds the group pending.
pub async fn offset_commit(ctx: &Ctx<'_>, body: &[u8]) -> Result<Vec<u8>> {
    let v = ctx.version();
    let compact = flexible(key::TXN_OFFSET_COMMIT, v);
    let mut r = Reader::new(body);
    let transactional_id = r.string(compact)?;
    let group = r.string(compact)?;
    let producer = Producer {
        transactional_id,
        producer_id: r.i64()?,
        epoch: r.i16()?,
    };
    let (generation, member) = if v >= 3 {
        let generation = r.i32()?;
        let member = r.string(compact)?;
        let _instance = r.nullable_string(compact)?;
        (generation, member)
    } else {
        (-1, String::new())
    };
    let topics = r.array(compact, |r| {
        let name = r.string(compact)?;
        let partitions = r.array(compact, |r| {
            let partition = r.i32()?;
            let offset = r.i64()?;
            if v >= 2 {
                let _leader_epoch = r.i32()?;
            }
            let _metadata = r.nullable_string(compact)?;
            r.tags_if(compact)?;
            Ok((partition, offset))
        })?;
        r.tags_if(compact)?;
        Ok((name, partitions))
    })?;
    r.tags_if(compact)?;
    let allowed = match group_allowed(ctx, &group) {
        Ok(()) => may_commit(ctx, &group, &member, generation).await,
        Err(code) => Err(code),
    };
    let mut moves = Vec::new();
    let mut results: Vec<(String, Vec<(i32, i16)>)> = Vec::with_capacity(topics.len());
    for (name, partitions) in topics {
        let topic = match allowed {
            Ok(()) => resolve(ctx, &name).await,
            Err(code) => Err(code),
        };
        let codes = partitions
            .into_iter()
            .map(|(partition, offset)| {
                let code = match (&topic, u32::try_from(partition), u64::try_from(offset)) {
                    (Err(code), ..) => *code,
                    (Ok(t), Ok(p), Ok(offset)) if p < t.partitions => {
                        moves.push(GroupMove {
                            group: group.clone(),
                            target: Target {
                                topic: t.topic.clone(),
                                topic_id: t.id.clone(),
                                partition: p,
                            },
                            offset,
                        });
                        error::NONE
                    }
                    (Ok(_), _, Err(_)) => error::INVALID_REQUEST,
                    (Ok(_), ..) => error::UNKNOWN_TOPIC_OR_PARTITION,
                };
                (partition, code)
            })
            .collect();
        results.push((name, codes));
    }
    if !moves.is_empty() {
        let step = Step::Offsets {
            group: group.clone(),
            moves,
        };
        let refused = if may_use(ctx, &producer.transactional_id) {
            let done = ctx.kafka.transactions.step(producer, step).await;
            // This request of the client knows neither of the codes the others have for these.
            done.err().map(|e| match code_of(&e, false) {
                error::CONCURRENT_TRANSACTIONS => error::COORDINATOR_LOAD_IN_PROGRESS,
                code => code,
            })
        } else {
            Some(error::TRANSACTIONAL_ID_AUTHORIZATION_FAILED)
        };
        if let Some(code) = refused {
            for (_, own) in results.iter_mut().flat_map(|(_, codes)| codes) {
                if *own == error::NONE {
                    *own = code;
                }
            }
        }
    }
    let mut w = Writer::new();
    w.i32(0);
    write_topics(&mut w, &results, compact);
    w.tags_if(compact);
    Ok(w.buf)
}
