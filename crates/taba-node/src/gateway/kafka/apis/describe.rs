//! `ListGroups` v0 to v2 and `DescribeGroups` v0 to v4: what the stream engine knows of the groups (PRB-145, D366).
//!
//! A Kafka group is a Taba group of each topic its members subscribe to ([`groups`](super::super::groups)), so a group
//! exists where it has a committed offset (any partition) or a live member (the list partition 0's primary keeps).
//! Both requests read the partitions of every stream the token reaches, with `Info` from each primary: the group
//! list is the union of what they say, and a group's members are the live members of the topics where it has any.
//! A member's assignment is its share (the same rule a `SyncGroup` answers), its metadata a subscription to those
//! topics. The token needs the `consume` permission, as for the other group requests.

use super::Ctx;
use super::group::{group_ok, resolve};
use super::meta::{OPERATIONS_UNKNOWN, all_streams};
use crate::core::token::Permission;
use crate::engine::log::PartitionInfo;
use crate::engine::log::groups::share;
use crate::gateway::kafka::codec::{Reader, Result, Writer};
use crate::gateway::kafka::error;
use crate::gateway::kafka::groups::{TopicRef, assignment};

/// The protocol type every group is described with.
const CONSUMER: &str = "consumer";

/// Every stream the token reaches and what each partition's primary says of it. A partition whose primary does not
/// answer is left out.
async fn every_partition(ctx: &Ctx<'_>) -> Vec<(TopicRef, Vec<(u32, PartitionInfo)>)> {
    let streams = all_streams(ctx).await;
    let reads = streams.iter().map(|meta| async move {
        let topic = resolve(ctx, &meta.name).await.ok()?;
        let infos = futures_util::future::join_all((0..topic.partitions).map(|p| {
            let topic = &topic;
            async move {
                ctx.kafka
                    .streams
                    .partition_info(&topic.topic, &topic.id, p)
                    .await
                    .ok()
                    .map(|info| (p, info))
            }
        }))
        .await;
        Some((topic, infos.into_iter().flatten().collect::<Vec<_>>()))
    });
    futures_util::future::join_all(reads)
        .await
        .into_iter()
        .flatten()
        .collect()
}

/// The names of the groups the partitions know, sorted.
pub fn group_names(views: &[(TopicRef, Vec<(u32, PartitionInfo)>)]) -> Vec<String> {
    let mut names: Vec<String> = views
        .iter()
        .flat_map(|(_, infos)| infos.iter())
        .flat_map(|(_, info)| {
            info.groups
                .iter()
                .map(|(g, _)| g.clone())
                .chain(info.members.iter().map(|(g, _)| g.clone()))
        })
        .collect();
    names.sort();
    names.dedup();
    names
}

/// A member of a group and, for each topic it is a member of (by its Kafka name), its share of the partitions.
pub type MemberShares = (String, Vec<(String, Vec<u32>)>);

/// A group as `DescribeGroups` describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupView {
    /// `Stable` with live members, `Empty` with only committed offsets, `Dead` when no partition knows it.
    pub state: &'static str,
    /// Each member with the topics it is a member of (the Kafka name and the partition count) and its share of each.
    pub members: Vec<MemberShares>,
}

/// What the partitions say of `group`.
pub fn group_view(views: &[(TopicRef, Vec<(u32, PartitionInfo)>)], group: &str) -> GroupView {
    let mut members: Vec<MemberShares> = Vec::new();
    let mut committed = false;
    for (topic, infos) in views {
        for (partition, info) in infos {
            committed |= info.groups.iter().any(|(g, _)| g == group);
            if *partition != 0 {
                continue;
            }
            let Some((_, live)) = info.members.iter().find(|(g, _)| g == group) else {
                continue;
            };
            for member in live {
                let shares = share(topic.partitions, live, member);
                match members.iter_mut().find(|(m, _)| m == member) {
                    Some((_, topics)) => topics.push((topic.name.clone(), shares)),
                    None => members.push((member.clone(), vec![(topic.name.clone(), shares)])),
                }
            }
        }
    }
    members.sort();
    let state = if !members.is_empty() {
        "Stable"
    } else if committed {
        "Empty"
    } else {
        "Dead"
    };
    GroupView { state, members }
}

/// The client id in a member id the gateway generated (`{client.id}-{uuid}`); the whole id otherwise.
pub fn client_of(member: &str) -> &str {
    match member.len().checked_sub(37) {
        Some(at)
            if member.is_char_boundary(at)
                && member[at..].starts_with('-')
                && uuid::Uuid::parse_str(&member[at + 1..]).is_ok() =>
        {
            &member[..at]
        }
        _ => member,
    }
}

/// A `ConsumerProtocolSubscription` v0 to `topics`.
pub fn subscription(topics: &[String]) -> Vec<u8> {
    let mut w = Writer::new();
    w.i16(0);
    w.array(topics, false, |w, t| {
        w.string(t, false);
    });
    w.nullable_bytes(None, false);
    w.buf
}

pub async fn list_groups(ctx: &Ctx<'_>, _body: &[u8]) -> Result<Vec<u8>> {
    let v = ctx.version();
    let names = if ctx.principal.allows(Permission::Consume) {
        group_names(&every_partition(ctx).await)
    } else {
        Vec::new()
    };
    let mut w = Writer::new();
    if v >= 1 {
        w.i32(0);
    }
    w.i16(error::NONE);
    w.array(&names, false, |w, name| {
        w.string(name, false).string(CONSUMER, false);
    });
    Ok(w.buf)
}

pub async fn describe_groups(ctx: &Ctx<'_>, body: &[u8]) -> Result<Vec<u8>> {
    let v = ctx.version();
    let mut r = Reader::new(body);
    let groups = r.array(false, |r| r.string(false))?;
    if v >= 3 {
        let _include_operations = r.bool()?;
    }
    let allowed = ctx.principal.allows(Permission::Consume);
    let views = if allowed && !groups.is_empty() {
        every_partition(ctx).await
    } else {
        Vec::new()
    };
    let mut w = Writer::new();
    if v >= 1 {
        w.i32(0);
    }
    w.array_len(groups.len(), false);
    for group in &groups {
        let code = if !allowed {
            error::GROUP_AUTHORIZATION_FAILED
        } else if !group_ok(group) {
            error::INVALID_GROUP_ID
        } else {
            error::NONE
        };
        let view = if code == error::NONE {
            group_view(&views, group)
        } else {
            GroupView {
                state: "Dead",
                members: Vec::new(),
            }
        };
        let protocol = view
            .members
            .iter()
            .find_map(|(m, _)| ctx.kafka.groups.get(group, m).map(|known| known.protocol))
            .unwrap_or_default();
        w.i16(code).string(group, false).string(view.state, false);
        w.string(if view.state == "Dead" { "" } else { CONSUMER }, false)
            .string(&protocol, false);
        w.array_len(view.members.len(), false);
        for (member, topics) in &view.members {
            w.string(member, false);
            if v >= 4 {
                w.nullable_string(None, false);
            }
            let names: Vec<String> = topics.iter().map(|(t, _)| t.clone()).collect();
            w.string(client_of(member), false)
                .string("", false)
                .bytes(&subscription(&names), false)
                .bytes(&assignment(topics), false);
        }
        if v >= 3 {
            w.i32(OPERATIONS_UNKNOWN);
        }
    }
    Ok(w.buf)
}
