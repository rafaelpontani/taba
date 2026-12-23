//! The requests of the Kafka protocol the gateway answers, each in the versions of [`SUPPORTED`] (doc 39, "Kafka"):
//! the versions before the "flexible" encoding of each API, which every client in the suite still speaks, plus
//! `ApiVersions` v3 and the ones a transactional client cannot do without. A request is read field by field with [`Reader`](super::codec::Reader), gated by its version, and
//! its response written the same way.
//!
//! * [`meta`]: `ApiVersions`, `Metadata`, `FindCoordinator` and the SASL requests.
//! * [`transactions`]: `InitProducerId` and the requests of a transactional producer.
//! * [`produce`]: the `Produce` request.
//! * [`fetch`]: `Fetch`, `ListOffsets` and `OffsetForLeaderEpoch`.
//! * [`group`]: `JoinGroup`, `SyncGroup`, `Heartbeat`, `LeaveGroup`, `OffsetCommit` and `OffsetFetch`.
//! * [`coordinated`]: the same requests for a group whose protocol type is not `consumer` (Kafka Connect, Schema
//!   Registry).
//! * [`admin`]: `CreateTopics`, `DeleteTopics` and `CreatePartitions`.
//! * [`configs`]: `DescribeConfigs`, `AlterConfigs` and `IncrementalAlterConfigs`.
//! * [`describe`]: `ListGroups` and `DescribeGroups`.
//! * [`transactions`]: the requests of a transactional producer; [`diagnostics`]: `DescribeProducers`,
//!   `DescribeTransactions` and `ListTransactions`.

pub mod admin;
pub mod configs;
pub mod coordinated;
pub mod describe;
pub mod diagnostics;
pub mod fetch;
pub mod group;
pub mod meta;
pub mod produce;
pub mod transactions;

use super::Kafka;
use super::codec::{CodecError, RequestHeader};
use crate::gateway::backend::Caller;
use crate::http::auth::Principal;

/// The API keys.
pub mod key {
    pub const PRODUCE: i16 = 0;
    pub const FETCH: i16 = 1;
    pub const LIST_OFFSETS: i16 = 2;
    pub const METADATA: i16 = 3;
    pub const OFFSET_COMMIT: i16 = 8;
    pub const OFFSET_FETCH: i16 = 9;
    pub const FIND_COORDINATOR: i16 = 10;
    pub const JOIN_GROUP: i16 = 11;
    pub const HEARTBEAT: i16 = 12;
    pub const LEAVE_GROUP: i16 = 13;
    pub const SYNC_GROUP: i16 = 14;
    pub const DESCRIBE_GROUPS: i16 = 15;
    pub const LIST_GROUPS: i16 = 16;
    pub const SASL_HANDSHAKE: i16 = 17;
    pub const API_VERSIONS: i16 = 18;
    pub const CREATE_TOPICS: i16 = 19;
    pub const DELETE_TOPICS: i16 = 20;
    pub const INIT_PRODUCER_ID: i16 = 22;
    pub const OFFSET_FOR_LEADER_EPOCH: i16 = 23;
    pub const ADD_PARTITIONS_TO_TXN: i16 = 24;
    pub const ADD_OFFSETS_TO_TXN: i16 = 25;
    pub const END_TXN: i16 = 26;
    pub const TXN_OFFSET_COMMIT: i16 = 28;
    pub const DESCRIBE_CONFIGS: i16 = 32;
    pub const ALTER_CONFIGS: i16 = 33;
    pub const SASL_AUTHENTICATE: i16 = 36;
    pub const CREATE_PARTITIONS: i16 = 37;
    pub const INCREMENTAL_ALTER_CONFIGS: i16 = 44;
    pub const DESCRIBE_PRODUCERS: i16 = 61;
    pub const DESCRIBE_TRANSACTIONS: i16 = 65;
    pub const LIST_TRANSACTIONS: i16 = 66;
}

/// Each API the gateway answers, with its lowest and highest version.
pub const SUPPORTED: &[(i16, i16, i16)] = &[
    (key::PRODUCE, 3, 8),
    (key::FETCH, 4, 11),
    (key::LIST_OFFSETS, 1, 5),
    (key::METADATA, 0, 8),
    (key::OFFSET_COMMIT, 2, 7),
    (key::OFFSET_FETCH, 1, 7),
    (key::FIND_COORDINATOR, 0, 2),
    (key::JOIN_GROUP, 0, 5),
    (key::HEARTBEAT, 0, 3),
    (key::LEAVE_GROUP, 0, 3),
    (key::SYNC_GROUP, 0, 3),
    (key::DESCRIBE_GROUPS, 0, 4),
    (key::LIST_GROUPS, 0, 2),
    (key::SASL_HANDSHAKE, 1, 1),
    (key::API_VERSIONS, 0, 3),
    (key::CREATE_TOPICS, 0, 4),
    (key::DELETE_TOPICS, 0, 3),
    (key::INIT_PRODUCER_ID, 0, 4),
    (key::OFFSET_FOR_LEADER_EPOCH, 0, 3),
    (key::ADD_PARTITIONS_TO_TXN, 0, 3),
    (key::ADD_OFFSETS_TO_TXN, 0, 3),
    (key::END_TXN, 0, 3),
    (key::TXN_OFFSET_COMMIT, 0, 3),
    (key::DESCRIBE_CONFIGS, 0, 3),
    (key::ALTER_CONFIGS, 0, 1),
    (key::SASL_AUTHENTICATE, 0, 1),
    (key::CREATE_PARTITIONS, 0, 1),
    (key::INCREMENTAL_ALTER_CONFIGS, 0, 0),
    (key::DESCRIBE_PRODUCERS, 0, 0),
    (key::DESCRIBE_TRANSACTIONS, 0, 0),
    (key::LIST_TRANSACTIONS, 0, 0),
];

/// Whether the gateway answers this version of this API.
pub fn supports(api_key: i16, version: i16) -> bool {
    SUPPORTED
        .iter()
        .any(|(k, min, max)| *k == api_key && (*min..=*max).contains(&version))
}

/// Whether a request uses the flexible encoding (request header v2, compact types, tagged fields).
pub fn flexible(api_key: i16, version: i16) -> bool {
    match api_key {
        key::API_VERSIONS
        | key::ADD_PARTITIONS_TO_TXN
        | key::ADD_OFFSETS_TO_TXN
        | key::END_TXN
        | key::TXN_OFFSET_COMMIT => version >= 3,
        key::INIT_PRODUCER_ID => version >= 2,
        key::OFFSET_FETCH => version >= 6,
        key::DESCRIBE_PRODUCERS | key::DESCRIBE_TRANSACTIONS | key::LIST_TRANSACTIONS => true,
        _ => false,
    }
}

/// What a request needs to know about its connection.
pub struct Ctx<'a> {
    pub kafka: &'a Kafka,
    pub caller: &'a Caller,
    /// Who the connection authenticated as (with the authentication off, `Open`).
    pub principal: &'a Principal,
    pub header: &'a RequestHeader,
}

impl Ctx<'_> {
    pub fn version(&self) -> i16 {
        self.header.api_version
    }
}

/// Answers one request that is not SASL (the connection answers those): the body of the response, or `None` when the
/// request has none (a `Produce` with `acks=0`).
pub async fn handle(ctx: &Ctx<'_>, body: &[u8]) -> Result<Option<Vec<u8>>, CodecError> {
    let response = match ctx.header.api_key {
        key::API_VERSIONS => meta::api_versions(ctx.version()),
        key::METADATA => meta::metadata(ctx, body).await?,
        key::FIND_COORDINATOR => meta::find_coordinator(ctx, body)?,
        key::INIT_PRODUCER_ID => transactions::init_producer_id(ctx, body).await?,
        key::ADD_PARTITIONS_TO_TXN => transactions::add_partitions(ctx, body).await?,
        key::ADD_OFFSETS_TO_TXN => transactions::add_offsets(ctx, body).await?,
        key::END_TXN => transactions::end(ctx, body).await?,
        key::TXN_OFFSET_COMMIT => transactions::offset_commit(ctx, body).await?,
        key::PRODUCE => return produce::produce(ctx, body).await,
        key::FETCH => fetch::fetch(ctx, body).await?,
        key::LIST_OFFSETS => fetch::list_offsets(ctx, body).await?,
        key::JOIN_GROUP => group::join(ctx, body).await?,
        key::SYNC_GROUP => group::sync(ctx, body).await?,
        key::HEARTBEAT => group::heartbeat(ctx, body).await?,
        key::LEAVE_GROUP => group::leave(ctx, body).await?,
        key::OFFSET_COMMIT => group::offset_commit(ctx, body).await?,
        key::OFFSET_FETCH => group::offset_fetch(ctx, body).await?,
        key::CREATE_TOPICS => admin::create_topics(ctx, body).await?,
        key::DELETE_TOPICS => admin::delete_topics(ctx, body).await?,
        key::CREATE_PARTITIONS => admin::create_partitions(ctx, body).await?,
        key::LIST_GROUPS => describe::list_groups(ctx, body).await?,
        key::DESCRIBE_GROUPS => describe::describe_groups(ctx, body).await?,
        key::DESCRIBE_CONFIGS => configs::describe_configs(ctx, body).await?,
        key::ALTER_CONFIGS => configs::alter_configs(ctx, body).await?,
        key::INCREMENTAL_ALTER_CONFIGS => configs::incremental_alter_configs(ctx, body).await?,
        key::OFFSET_FOR_LEADER_EPOCH => fetch::offset_for_leader_epoch(ctx, body).await?,
        key::DESCRIBE_PRODUCERS => diagnostics::describe_producers(ctx, body).await?,
        key::DESCRIBE_TRANSACTIONS => diagnostics::describe_transactions(ctx, body).await?,
        key::LIST_TRANSACTIONS => diagnostics::list_transactions(ctx, body).await?,
        _ => return Err(CodecError::Invalid("api key")),
    };
    Ok(Some(response))
}

/// A path segment of the client API: a topic or group name as the gateway received it (the client API refuses what
/// is not a valid name).
pub fn segment(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for byte in name.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests;
