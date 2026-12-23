//! `JoinGroup` v0 to v5, `SyncGroup` v0 to v3, `Heartbeat` v0 to v3, `LeaveGroup` v0 to v3, `OffsetCommit` v2 to v7
//! and `OffsetFetch` v1 to v7, on the stream engine's groups (the rules are in [`groups`](super::super::groups)).
//! Every topic a request names is read with `GET /topics/{topic}` (the token's prefixes), and the token needs the
//! `consume` permission.

use axum::http::Method;

use super::Ctx;
use crate::core::token::Permission;
use crate::core::validation;
use crate::engine::log::Reset;
use crate::engine::log::groups::share;
use crate::engine::txn::{Pending, Standing};
use crate::gateway::kafka::codec::{Reader, Result, Writer};
use crate::gateway::kafka::groups::{
    Member, TopicRef, assignment, members, shares, subscription_topics, view,
};
use crate::gateway::kafka::{code_of, code_of_failure, error};

/// The stream `name`, for a group operation: `Err` with the Kafka error code.
pub async fn resolve(ctx: &Ctx<'_>, name: &str) -> std::result::Result<TopicRef, i16> {
    if !ctx.principal.allows(Permission::Consume) {
        return Err(error::TOPIC_AUTHORIZATION_FAILED);
    }
    stream(ctx, name).await
}

/// The stream `name`, whatever it is for.
pub async fn stream(ctx: &Ctx<'_>, name: &str) -> std::result::Result<TopicRef, i16> {
    let path = ctx.kafka.topic_path(name);
    match ctx
        .kafka
        .backend
        .ok_json(ctx.caller, Method::GET, &path, None)
        .await
    {
        Ok(topic) if topic["type"] == "stream" => Ok(TopicRef {
            name: name.to_owned(),
            topic: topic["name"].as_str().unwrap_or_default().to_owned(),
            id: topic["id"].as_str().unwrap_or_default().to_owned(),
            partitions: topic["partitions"]
                .as_u64()
                .and_then(|p| u32::try_from(p).ok())
                .unwrap_or(1),
        }),
        Ok(_) => Err(error::UNKNOWN_TOPIC_OR_PARTITION),
        Err(f) => Err(code_of_failure(&f)),
    }
}

pub fn group_ok(group: &str) -> bool {
    validation::message_key("consumerGroup", group).is_ok()
}

/// Registers the member in the group of each topic (re-reading the topics, which may have grown) and returns each
/// topic with its live members.
async fn members_of(
    ctx: &Ctx<'_>,
    group: &str,
    member: &str,
    topics: &[String],
) -> std::result::Result<Vec<(TopicRef, Vec<String>)>, i16> {
    let mut views = Vec::with_capacity(topics.len());
    for name in topics {
        let topic = match resolve(ctx, name).await {
            Ok(topic) => topic,
            // A topic that does not exist (yet) is left out: the leader's metadata will not show it either.
            Err(error::UNKNOWN_TOPIC_OR_PARTITION) => continue,
            Err(code) => return Err(code),
        };
        let members = ctx
            .kafka
            .streams
            .group_join(&topic.topic, &topic.id, group, member)
            .await
            .map_err(|e| code_of(e.status(), e.code.as_str(), &e.message))?;
        views.push((topic, members));
    }
    Ok(views)
}

struct Protocol {
    name: String,
    metadata: Vec<u8>,
}

pub async fn join(ctx: &Ctx<'_>, body: &[u8]) -> Result<Vec<u8>> {
    let v = ctx.version();
    let mut r = Reader::new(body);
    let group = r.string(false)?;
    let session_timeout = r.i32()?;
    if v >= 1 {
        let _rebalance_timeout = r.i32()?;
    }
    let requested_member = r.string(false)?;
    if v >= 5 {
        let _instance = r.nullable_string(false)?;
    }
    let protocol_type = r.string(false)?;
    let protocols = r.array(false, |r| {
        Ok(Protocol {
            name: r.string(false)?,
            metadata: r.bytes(false)?.to_vec(),
        })
    })?;
    let member = if requested_member.is_empty() {
        format!(
            "{}-{}",
            ctx.header.client_id.as_deref().unwrap_or("kafka"),
            uuid::Uuid::from_u128(rand::random::<u128>())
        )
    } else {
        requested_member
    };
    // Another protocol type (Kafka Connect, Schema Registry) or a consumer whose assignors are all its own (Kafka
    // Streams): a group led by a member (D367).
    let shared = protocols.iter().position(|p| shares(&p.name));
    let led = protocol_type != "consumer" || (shared.is_none() && !protocols.is_empty());
    if led && group_ok(&group) {
        let mut w = Writer::new();
        if v >= 2 {
            w.i32(0);
        }
        let protocols = protocols
            .into_iter()
            .map(|p| (p.name, p.metadata))
            .collect();
        super::coordinated::join(
            ctx,
            v,
            &group,
            &member,
            &protocol_type,
            protocols,
            session_timeout,
            &mut w,
        )
        .await;
        return Ok(w.buf);
    }
    let outcome = async {
        if !group_ok(&group) {
            return Err(error::INVALID_GROUP_ID);
        }
        if protocol_type != "consumer" {
            return Err(error::INCONSISTENT_GROUP_PROTOCOL);
        }
        let chosen = shared
            .and_then(|at| protocols.get(at))
            .ok_or(error::INCONSISTENT_GROUP_PROTOCOL)?;
        let topics = subscription_topics(&chosen.metadata)
            .map_err(|_| error::INCONSISTENT_GROUP_PROTOCOL)?;
        let views = members_of(ctx, &group, &member, &topics).await?;
        let view = view(&views);
        let generation = if ctx.kafka.transactions.ready().await {
            ctx.kafka
                .transactions
                .group_enter(&group, format!("shared:{view}"), members(&views))
                .await
                .map_err(|_| error::COORDINATOR_NOT_AVAILABLE)?
        } else {
            view
        };
        ctx.kafka.groups.put(
            &group,
            &member,
            Member {
                topics: views.into_iter().map(|(t, _)| t).collect(),
                view,
                generation,
                protocol: chosen.name.clone(),
            },
        );
        Ok((generation, chosen))
    }
    .await;
    let mut w = Writer::new();
    if v >= 2 {
        w.i32(0);
    }
    match outcome {
        Ok((generation, chosen)) => {
            w.i16(error::NONE)
                .i32(generation)
                .string(&chosen.name, false)
                .string(&member, false)
                .string(&member, false);
            w.array_len(1, false);
            w.string(&member, false);
            if v >= 5 {
                w.nullable_string(None, false);
            }
            w.bytes(&chosen.metadata, false);
        }
        Err(code) => {
            w.i16(code)
                .i32(-1)
                .string("", false)
                .string("", false)
                .string(&member, false);
            w.array_len(0, false);
        }
    }
    Ok(w.buf)
}

/// The member's generation now: `Err(UNKNOWN_MEMBER_ID)` when this node does not know it, `Err(REBALANCE_IN_PROGRESS)`
/// when the member lists changed since it joined.
async fn current(
    ctx: &Ctx<'_>,
    group: &str,
    member: &str,
    generation_id: i32,
) -> std::result::Result<(Member, Vec<(TopicRef, Vec<String>)>), i16> {
    let known = ctx
        .kafka
        .groups
        .get(group, member)
        .ok_or(error::UNKNOWN_MEMBER_ID)?;
    let names: Vec<String> = known.topics.iter().map(|t| t.name.clone()).collect();
    let views = members_of(ctx, group, member, &names).await?;
    if view(&views) != known.view || generation_id != known.generation {
        return Err(error::REBALANCE_IN_PROGRESS);
    }
    // The members may have changed and be again what they were.
    if ctx.kafka.transactions.ready().await
        && standing(ctx, group, member, generation_id).await? != Standing::Current
    {
        return Err(error::REBALANCE_IN_PROGRESS);
    }
    Ok((known, views))
}

/// Where the member stands in the group, from the group's coordinator.
pub async fn standing(
    ctx: &Ctx<'_>,
    group: &str,
    member: &str,
    generation: i32,
) -> std::result::Result<Standing, i16> {
    ctx.kafka
        .transactions
        .group_check(group, member, generation)
        .await
        .map_err(|_| error::COORDINATOR_NOT_AVAILABLE)
}

/// Whether a member may move the group's offsets: one of the current generation, or one that is in no group (a
/// consumer that chose its partitions says generation -1).
pub async fn may_commit(
    ctx: &Ctx<'_>,
    group: &str,
    member: &str,
    generation: i32,
) -> std::result::Result<(), i16> {
    if generation < 0 || !ctx.kafka.transactions.ready().await {
        return Ok(());
    }
    match standing(ctx, group, member, generation).await? {
        Standing::Current => Ok(()),
        Standing::Illegal => Err(error::ILLEGAL_GENERATION),
        Standing::Unknown => Err(error::UNKNOWN_MEMBER_ID),
    }
}

pub async fn sync(ctx: &Ctx<'_>, body: &[u8]) -> Result<Vec<u8>> {
    let v = ctx.version();
    let mut r = Reader::new(body);
    let group = r.string(false)?;
    let generation_id = r.i32()?;
    let member = r.string(false)?;
    if v >= 3 {
        let _instance = r.nullable_string(false)?;
    }
    let assignments = r.array(false, |r| Ok((r.string(false)?, r.bytes(false)?.to_vec())))?;
    let mut w = Writer::new();
    if v >= 1 {
        w.i32(0);
    }
    // A member this node does not know as a consumer is one of a group led by a member (D367).
    if ctx.kafka.groups.get(&group, &member).is_none() {
        let (code, assignment) =
            super::coordinated::sync(ctx, &group, &member, generation_id, assignments).await;
        w.i16(code).bytes(&assignment, false);
        return Ok(w.buf);
    }
    // In a consumer group, what the "leader" computed is not used: each member gets its share (`groups`).
    let outcome = current(ctx, &group, &member, generation_id).await;
    match outcome {
        Ok((_, views)) => {
            let shares: Vec<(String, Vec<u32>)> = views
                .iter()
                .map(|(topic, members)| {
                    (
                        topic.name.clone(),
                        share(topic.partitions, members, &member),
                    )
                })
                .collect();
            w.i16(error::NONE).bytes(&assignment(&shares), false);
        }
        Err(code) => {
            w.i16(code).bytes(&[], false);
        }
    }
    Ok(w.buf)
}

pub async fn heartbeat(ctx: &Ctx<'_>, body: &[u8]) -> Result<Vec<u8>> {
    let v = ctx.version();
    let mut r = Reader::new(body);
    let group = r.string(false)?;
    let generation_id = r.i32()?;
    let member = r.string(false)?;
    if v >= 3 {
        let _instance = r.nullable_string(false)?;
    }
    let code = if ctx.kafka.groups.get(&group, &member).is_none() {
        super::coordinated::heartbeat(ctx, &group, &member, generation_id).await
    } else {
        match current(ctx, &group, &member, generation_id).await {
            Ok(_) => error::NONE,
            Err(code) => code,
        }
    };
    let mut w = Writer::new();
    if v >= 1 {
        w.i32(0);
    }
    w.i16(code);
    Ok(w.buf)
}

/// The member leaves the group of each of its topics (its partitions go to the others at once).
async fn leave_one(ctx: &Ctx<'_>, group: &str, member: &str) -> i16 {
    let Some(known) = ctx.kafka.groups.remove(group, member) else {
        // Not a consumer this node knows: a member of a group led by a member (D367).
        return super::coordinated::leave(ctx, group, member).await;
    };
    for topic in &known.topics {
        if let Err(e) = ctx
            .kafka
            .streams
            .group_leave(&topic.topic, &topic.id, topic.partitions, group, member)
            .await
        {
            return code_of(e.status(), e.code.as_str(), &e.message);
        }
    }
    error::NONE
}

pub async fn leave(ctx: &Ctx<'_>, body: &[u8]) -> Result<Vec<u8>> {
    let v = ctx.version();
    let mut r = Reader::new(body);
    let group = r.string(false)?;
    let mut w = Writer::new();
    if v >= 1 {
        w.i32(0);
    }
    if v >= 3 {
        let members = r.array(false, |r| Ok((r.string(false)?, r.nullable_string(false)?)))?;
        let mut results = Vec::with_capacity(members.len());
        for (member, instance) in members {
            let code = leave_one(ctx, &group, &member).await;
            results.push((member, instance, code));
        }
        w.i16(error::NONE);
        w.array(&results, false, |w, (member, instance, code)| {
            w.string(member, false)
                .nullable_string(instance.as_deref(), false)
                .i16(*code);
        });
    } else {
        let member = r.string(false)?;
        let code = leave_one(ctx, &group, &member).await;
        w.i16(code);
    }
    Ok(w.buf)
}

pub async fn offset_commit(ctx: &Ctx<'_>, body: &[u8]) -> Result<Vec<u8>> {
    let v = ctx.version();
    let mut r = Reader::new(body);
    let group = r.string(false)?;
    let generation = r.i32()?;
    let member = r.string(false)?;
    if v >= 7 {
        let _instance = r.nullable_string(false)?;
    }
    if (2..=4).contains(&v) {
        let _retention = r.i64()?;
    }
    let topics = r.array(false, |r| {
        let name = r.string(false)?;
        let partitions = r.array(false, |r| {
            let partition = r.i32()?;
            let offset = r.i64()?;
            if v >= 6 {
                let _leader_epoch = r.i32()?;
            }
            let _metadata = r.nullable_string(false)?;
            Ok((partition, offset))
        })?;
        Ok((name, partitions))
    })?;
    let allowed = if group_ok(&group) {
        may_commit(ctx, &group, &member, generation).await
    } else {
        Err(error::INVALID_GROUP_ID)
    };
    let mut results = Vec::with_capacity(topics.len());
    for (name, partitions) in &topics {
        let topic = match allowed {
            Ok(()) => resolve(ctx, name).await,
            Err(code) => Err(code),
        };
        let commits = partitions.iter().map(|(partition, offset)| {
            let (topic, group) = (&topic, &group);
            async move {
                let code = match topic {
                    Err(code) => *code,
                    Ok(_) if *partition < 0 || *offset < 0 => error::INVALID_REQUEST,
                    Ok(t) if u32::try_from(*partition).is_ok_and(|p| p >= t.partitions) => {
                        error::UNKNOWN_TOPIC_OR_PARTITION
                    }
                    Ok(t) => match ctx
                        .kafka
                        .streams
                        .group_reset(
                            &t.topic,
                            &t.id,
                            u32::try_from(*partition).unwrap_or(0),
                            group,
                            Reset::Offset(u64::try_from(*offset).unwrap_or(0)),
                        )
                        .await
                    {
                        Ok(_) => error::NONE,
                        Err(e) => code_of(e.status(), e.code.as_str(), &e.message),
                    },
                };
                (*partition, code)
            }
        });
        results.push((name.clone(), futures_util::future::join_all(commits).await));
    }
    let mut w = Writer::new();
    if v >= 3 {
        w.i32(0);
    }
    w.array(&results, false, |w, (name, partitions)| {
        w.string(name, false);
        w.array(partitions, false, |w, (partition, code)| {
            w.i32(*partition).i16(*code);
        });
    });
    Ok(w.buf)
}

pub async fn offset_fetch(ctx: &Ctx<'_>, body: &[u8]) -> Result<Vec<u8>> {
    let v = ctx.version();
    let compact = super::flexible(super::key::OFFSET_FETCH, v);
    let mut r = Reader::new(body);
    let group = r.string(compact)?;
    let requested: Option<Vec<(String, Vec<i32>)>> = match r.array_len(compact)? {
        None => None,
        Some(n) => {
            let mut topics = Vec::with_capacity(n);
            for _ in 0..n {
                let name = r.string(compact)?;
                let partitions = r.array(compact, Reader::i32)?;
                r.tags_if(compact)?;
                topics.push((name, partitions));
            }
            Some(topics)
        }
    };
    let stable = v >= 7 && r.bool()?;
    r.tags_if(compact)?;
    // Before the offsets are read: a transaction that ends in between has already moved them.
    let pending = if stable {
        ctx.kafka.transactions.pending_offsets(&group).await
    } else {
        Ok(Pending::default())
    };
    let pending = &pending;
    // Every topic (a null list, from v2): Kafka answers the partitions where the group has an offset. The group may
    // have no member now, so every stream the token reaches is read, and only what the group committed is kept.
    let every = requested.is_none();
    let wanted: Vec<(String, Option<Vec<i32>>)> = match requested {
        Some(topics) => topics.into_iter().map(|(n, p)| (n, Some(p))).collect(),
        None => super::meta::all_streams(ctx)
            .await
            .into_iter()
            .map(|t| (t.name, None))
            .collect(),
    };
    let mut results = Vec::with_capacity(wanted.len());
    for (name, partitions) in &wanted {
        let topic = resolve(ctx, name).await;
        let list: Vec<i32> = match (partitions, &topic) {
            (Some(list), _) => list.clone(),
            (None, Ok(t)) => (0..t.partitions)
                .map(|p| i32::try_from(p).unwrap_or(i32::MAX))
                .collect(),
            (None, Err(_)) => Vec::new(),
        };
        let reads = list.iter().map(|partition| {
            let (topic, group) = (&topic, &group);
            async move {
                match topic {
                    Err(code) => (*partition, -1, *code),
                    Ok(t)
                        if *partition < 0
                            || u32::try_from(*partition).is_ok_and(|p| p >= t.partitions) =>
                    {
                        (*partition, -1, error::UNKNOWN_TOPIC_OR_PARTITION)
                    }
                    // The client asks again.
                    Ok(t)
                        if pending.as_ref().map_or(true, |p| {
                            p.has(&t.id, u32::try_from(*partition).unwrap_or(0))
                        }) =>
                    {
                        (*partition, -1, error::UNSTABLE_OFFSET_COMMIT)
                    }
                    Ok(t) => match ctx
                        .kafka
                        .streams
                        .partition_info(&t.topic, &t.id, u32::try_from(*partition).unwrap_or(0))
                        .await
                    {
                        Ok(info) => {
                            let committed = info
                                .groups
                                .iter()
                                .find(|(g, _)| g == group)
                                .map_or(-1, |(_, o)| i64::try_from(*o).unwrap_or(-1));
                            (*partition, committed, error::NONE)
                        }
                        Err(e) => (
                            *partition,
                            -1,
                            code_of(e.status(), e.code.as_str(), &e.message),
                        ),
                    },
                }
            }
        });
        let mut read = futures_util::future::join_all(reads).await;
        if every {
            read.retain(|(_, committed, code)| {
                *committed >= 0 || *code == error::UNSTABLE_OFFSET_COMMIT
            });
            if read.is_empty() {
                continue;
            }
        }
        results.push((name.clone(), read));
    }
    let mut w = Writer::new();
    if v >= 3 {
        w.i32(0);
    }
    w.array(&results, compact, |w, (name, partitions)| {
        w.string(name, compact);
        w.array(partitions, compact, |w, (partition, offset, code)| {
            w.i32(*partition).i64(*offset);
            if v >= 5 {
                w.i32(-1);
            }
            w.nullable_string(None, compact).i16(*code).tags_if(compact);
        });
        w.tags_if(compact);
    });
    if v >= 2 {
        w.i16(if group_ok(&group) {
            error::NONE
        } else {
            error::INVALID_GROUP_ID
        });
    }
    w.tags_if(compact);
    Ok(w.buf)
}
