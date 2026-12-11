//! The groups whose protocol type is not `consumer` (D367): Kafka Connect's workers (`connect`), Schema Registry's
//! leader election (`sr`) and any other client of Kafka's classic group protocol. Unlike a consumer group, which is the
//! stream's groups ([`groups`](super::super::groups)), such a group is kept by the stream engine's coordinated groups
//! ([`crate::engine::log::coordinated`]): the leader member computes the assignment and each member gets the part the
//! leader gave it. The gateway only translates the requests; a member's protocol type is fixed by its `JoinGroup`, and
//! the `SyncGroup`, `Heartbeat` and `LeaveGroup` of a member this node does not know as a consumer go here.

use crate::core::token::Permission;
use crate::engine::log::coordinated::{Assignment, CoordinateReply, CoordinateRequest, Protocol};
use crate::gateway::kafka::codec::Writer;
use crate::gateway::kafka::error;

use super::Ctx;

/// How long a follower's `SyncGroup` waits for the leader's assignments before it is told to join again.
const SYNC_WAIT_MS: u64 = 10_000;

/// The Kafka error code of an answer that is not a success.
fn code(reply: &CoordinateReply) -> i16 {
    match reply {
        CoordinateReply::UnknownMember => error::UNKNOWN_MEMBER_ID,
        CoordinateReply::Rebalance => error::REBALANCE_IN_PROGRESS,
        CoordinateReply::InconsistentProtocol => error::INCONSISTENT_GROUP_PROTOCOL,
        CoordinateReply::Joined { .. } | CoordinateReply::Synced { .. } | CoordinateReply::Done => {
            error::NONE
        }
    }
}

/// The Kafka error code of the call itself: a node that does not answer is `COORDINATOR_NOT_AVAILABLE`, which the
/// client retries.
async fn call_or_unavailable(
    ctx: &Ctx<'_>,
    request: CoordinateRequest,
) -> std::result::Result<CoordinateReply, i16> {
    ctx.kafka
        .streams
        .coordinate(request)
        .await
        .map_err(|_| error::COORDINATOR_NOT_AVAILABLE)
}

/// The body of a `JoinGroup` answer (after the throttle time), for version `v`.
#[allow(clippy::too_many_arguments)]
pub async fn join(
    ctx: &Ctx<'_>,
    v: i16,
    group: &str,
    member: &str,
    protocol_type: &str,
    protocols: Vec<(String, Vec<u8>)>,
    session_ms: i32,
    w: &mut Writer,
) {
    // As for a consumer group, the token needs the `consume` permission.
    if !ctx.principal.allows(Permission::Consume) {
        w.i16(error::GROUP_AUTHORIZATION_FAILED)
            .i32(-1)
            .string("", false)
            .string("", false)
            .string(member, false);
        w.array_len(0, false);
        return;
    }
    let request = CoordinateRequest::Join {
        group: group.to_owned(),
        member: member.to_owned(),
        protocol_type: protocol_type.to_owned(),
        protocols: protocols
            .into_iter()
            .map(|(name, metadata)| Protocol { name, metadata })
            .collect(),
        session_ms: u64::try_from(session_ms).unwrap_or(10_000),
    };
    match call_or_unavailable(ctx, request).await {
        Ok(CoordinateReply::Joined {
            generation,
            protocol,
            leader,
            members,
        }) => {
            w.i16(error::NONE)
                .i32(generation)
                .string(&protocol, false)
                .string(&leader, false)
                .string(member, false);
            w.array_len(members.len(), false);
            for m in &members {
                w.string(&m.name, false);
                if v >= 5 {
                    w.nullable_string(None, false);
                }
                w.bytes(&m.metadata, false);
            }
        }
        outcome => {
            let code = match outcome {
                Ok(reply) => code(&reply),
                Err(code) => code,
            };
            w.i16(code)
                .i32(-1)
                .string("", false)
                .string("", false)
                .string(member, false);
            w.array_len(0, false);
        }
    }
}

/// `SyncGroup`: the error code and the member's assignment.
pub async fn sync(
    ctx: &Ctx<'_>,
    group: &str,
    member: &str,
    generation: i32,
    assignments: Vec<(String, Vec<u8>)>,
) -> (i16, Vec<u8>) {
    let request = CoordinateRequest::Sync {
        group: group.to_owned(),
        member: member.to_owned(),
        generation,
        assignments: assignments
            .into_iter()
            .map(|(member, assignment)| Assignment { member, assignment })
            .collect(),
        wait_ms: SYNC_WAIT_MS,
    };
    match call_or_unavailable(ctx, request).await {
        Ok(CoordinateReply::Synced { assignment }) => (error::NONE, assignment),
        Ok(reply) => (code(&reply), Vec::new()),
        Err(code) => (code, Vec::new()),
    }
}

/// `Heartbeat`: the error code.
pub async fn heartbeat(ctx: &Ctx<'_>, group: &str, member: &str, generation: i32) -> i16 {
    let request = CoordinateRequest::Heartbeat {
        group: group.to_owned(),
        member: member.to_owned(),
        generation,
    };
    match call_or_unavailable(ctx, request).await {
        Ok(reply) => code(&reply),
        Err(code) => code,
    }
}

/// `LeaveGroup` of one member: the error code.
pub async fn leave(ctx: &Ctx<'_>, group: &str, member: &str) -> i16 {
    let request = CoordinateRequest::Leave {
        group: group.to_owned(),
        member: member.to_owned(),
    };
    match call_or_unavailable(ctx, request).await {
        Ok(reply) => code(&reply),
        Err(code) => code,
    }
}
