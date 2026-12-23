//! The Kafka protocol gateway (doc 39, "Kafka"; doc 53): an application written for Kafka points its client at the
//! node's Kafka port and keeps its code. The topics are Taba's streams; the gateway announces **one broker** (the
//! `advertised-address`, usually the load balancer in front of the nodes) as the leader of every partition, and the
//! node that receives a request hands each partition to its primary (D305).
//!
//! * Produce, Fetch, ListOffsets, Metadata and the topic administration go through the **client API** in the process
//!   ([`Backend`]), with the binary batch format (`application/vnd.taba.batch`): the token, its permissions and
//!   prefixes, the rate limit, the drain and the forwarding between nodes are the ones of every other client, and a
//!   batch travels as the bytes the client wrote.
//! * The consumer groups use the stream engine's groups (D293): a Kafka member is a member of the Taba group of each
//!   topic it subscribes to, the partitions are divided by the same rule as for an HTTP member, and the offsets are
//!   the group's committed offsets ([`groups`]). The token's `consume` permission is checked here.
//! * SASL/PLAIN carries the Taba token as the password; with the authentication on, nothing but `ApiVersions` and the
//!   SASL requests is answered before it.
//!
//! * [`codec`]: the wire format.
//! * [`apis`]: each request and its response, by version.
//! * [`connection`]: a connection, its pipelined requests and the answers in order.

pub mod apis;
pub mod codec;
pub mod connection;
pub mod groups;

use std::net::SocketAddr;
use std::sync::Arc;

use futures_util::future::BoxFuture;
use tokio::sync::watch;

use crate::engine::log::Streams;
use crate::engine::txn::Transactions;
use crate::gateway::amqp::naming;
use crate::gateway::backend::{Backend, Failure};
use crate::gateway::connection::{Io, Protocol};
use crate::http::auth::Auth;

/// The tag that keeps the Kafka name of a topic the gateway created under another name (a name with dots).
pub const NAME_TAG: &str = "kafka.name";

/// The error codes of the Kafka protocol the gateway answers.
pub mod error {
    pub const NONE: i16 = 0;
    pub const UNKNOWN_SERVER_ERROR: i16 = -1;
    pub const OFFSET_OUT_OF_RANGE: i16 = 1;
    pub const CORRUPT_MESSAGE: i16 = 2;
    pub const UNKNOWN_TOPIC_OR_PARTITION: i16 = 3;
    pub const LEADER_NOT_AVAILABLE: i16 = 5;
    pub const NOT_LEADER_OR_FOLLOWER: i16 = 6;
    pub const REQUEST_TIMED_OUT: i16 = 7;
    pub const MESSAGE_TOO_LARGE: i16 = 10;
    pub const COORDINATOR_LOAD_IN_PROGRESS: i16 = 14;
    pub const COORDINATOR_NOT_AVAILABLE: i16 = 15;
    pub const INVALID_TOPIC_EXCEPTION: i16 = 17;
    pub const NOT_ENOUGH_REPLICAS: i16 = 19;
    pub const INVALID_REQUIRED_ACKS: i16 = 21;
    pub const ILLEGAL_GENERATION: i16 = 22;
    pub const INCONSISTENT_GROUP_PROTOCOL: i16 = 23;
    pub const INVALID_GROUP_ID: i16 = 24;
    pub const UNKNOWN_MEMBER_ID: i16 = 25;
    pub const REBALANCE_IN_PROGRESS: i16 = 27;
    pub const TOPIC_AUTHORIZATION_FAILED: i16 = 29;
    pub const GROUP_AUTHORIZATION_FAILED: i16 = 30;
    pub const CLUSTER_AUTHORIZATION_FAILED: i16 = 31;
    pub const UNSUPPORTED_SASL_MECHANISM: i16 = 33;
    pub const ILLEGAL_SASL_STATE: i16 = 34;
    pub const UNSUPPORTED_VERSION: i16 = 35;
    pub const TOPIC_ALREADY_EXISTS: i16 = 36;
    pub const INVALID_PARTITIONS: i16 = 37;
    pub const INVALID_REQUEST: i16 = 42;
    pub const INVALID_CONFIG: i16 = 40;
    pub const OUT_OF_ORDER_SEQUENCE_NUMBER: i16 = 45;
    pub const INVALID_PRODUCER_EPOCH: i16 = 47;
    pub const INVALID_TXN_STATE: i16 = 48;
    pub const INVALID_PRODUCER_ID_MAPPING: i16 = 49;
    pub const INVALID_TRANSACTION_TIMEOUT: i16 = 50;
    pub const CONCURRENT_TRANSACTIONS: i16 = 51;
    pub const TRANSACTIONAL_ID_AUTHORIZATION_FAILED: i16 = 53;
    pub const OPERATION_NOT_ATTEMPTED: i16 = 55;
    pub const SASL_AUTHENTICATION_FAILED: i16 = 58;
    pub const UNSUPPORTED_COMPRESSION_TYPE: i16 = 76;
    pub const INVALID_RECORD: i16 = 87;
    pub const UNSTABLE_OFFSET_COMMIT: i16 = 88;
    pub const THROTTLING_QUOTA_EXCEEDED: i16 = 89;
    pub const PRODUCER_FENCED: i16 = 90;
    pub const TRANSACTIONAL_ID_NOT_FOUND: i16 = 105;
}

/// The Kafka error code of a failure of the client API or of the stream engine (doc 39, the table of errors).
pub fn code_of(status: u16, code: &str, message: &str) -> i16 {
    match code {
        "topic.not-found" | "topic.wrong-type" => error::UNKNOWN_TOPIC_OR_PARTITION,
        "topic.already-exists" => error::TOPIC_ALREADY_EXISTS,
        "stream.offset-out-of-range" => error::OFFSET_OUT_OF_RANGE,
        "stream.out-of-order-sequence" => error::OUT_OF_ORDER_SEQUENCE_NUMBER,
        "stream.producer-fenced" => error::INVALID_PRODUCER_EPOCH,
        "transaction.invalid-state" => error::INVALID_TXN_STATE,
        "transaction.not-found" => error::INVALID_PRODUCER_ID_MAPPING,
        "stream.primary-unavailable" => error::NOT_LEADER_OR_FOLLOWER,
        "cluster.quorum-unavailable" | "cluster.commit-timeout" => error::NOT_ENOUGH_REPLICAS,
        "message.too-large" => error::MESSAGE_TOO_LARGE,
        "validation.invalid-name" | "validation.reserved-name" => error::INVALID_TOPIC_EXCEPTION,
        "auth.unauthorized" | "auth.forbidden" | "auth.out-of-scope" => {
            error::TOPIC_AUTHORIZATION_FAILED
        }
        "rate-limit.exceeded" => error::THROTTLING_QUOTA_EXCEEDED,
        "validation.not-applicable" if message.contains("compressed") => {
            error::UNSUPPORTED_COMPRESSION_TYPE
        }
        "validation.not-applicable"
            if message.contains("transactional") || message.contains("control batch") =>
        {
            error::INVALID_RECORD
        }
        "validation.invalid-body" => error::CORRUPT_MESSAGE,
        "validation.required" if message.contains("compacted") => error::INVALID_RECORD,
        "backup.not-configured" => error::INVALID_CONFIG,
        _ if code.starts_with("validation.") => error::INVALID_REQUEST,
        _ if status == 503 || status == 504 || status == 502 => error::REQUEST_TIMED_OUT,
        _ => error::UNKNOWN_SERVER_ERROR,
    }
}

/// The Kafka error code of a [`Failure`].
pub fn code_of_failure(failure: &Failure) -> i16 {
    code_of(failure.status, &failure.code, &failure.message)
}

/// `host:port` of an advertised address (`[::1]:9092` for IPv6); `None` when it is not one.
pub fn split_address(address: &str) -> Option<(String, u16)> {
    let (host, port) = address.trim().rsplit_once(':')?;
    let port: u16 = port.parse().ok().filter(|p| *p != 0)?;
    let host = host.trim_start_matches('[').trim_end_matches(']');
    (!host.is_empty()).then(|| (host.to_owned(), port))
}

/// The settings of the Kafka gateway (`gateway.kafka.*`).
#[derive(Debug, Clone)]
pub struct Settings {
    /// The host and port every metadata answer gives as the one broker.
    pub advertised_host: String,
    pub advertised_port: u16,
    /// The largest request read (`socket.request.max.bytes` of Kafka).
    pub max_request_bytes: usize,
    /// Requests of one connection handled at the same time (the answers still go in order).
    pub max_inflight: usize,
    /// Whether a Metadata request that allows it creates a missing topic as a stream.
    pub auto_create_topics: bool,
    /// The authentication of the node is on: SASL is required.
    pub auth_enabled: bool,
    /// `topics.dead-letter.suffix`: a topic name may not end with it.
    pub dead_letter_suffix: String,
}

/// The Kafka protocol on the long-connection listener.
pub struct Kafka {
    pub backend: Backend,
    pub streams: Arc<Streams>,
    pub transactions: Arc<Transactions>,
    pub auth: Arc<Auth>,
    pub settings: Settings,
    pub groups: groups::Members,
}

impl Kafka {
    pub fn new(
        backend: Backend,
        streams: Arc<Streams>,
        transactions: Arc<Transactions>,
        auth: Arc<Auth>,
        settings: Settings,
    ) -> Self {
        Self {
            backend,
            streams,
            transactions,
            auth,
            settings,
            groups: groups::Members::default(),
        }
    }

    /// The Taba topic of a Kafka topic name: the same name when it is valid, else with each `.` as `_`, else a derived
    /// name (the rules of the AMQP gateway, doc 39).
    pub fn topic_of(&self, name: &str) -> String {
        naming::queue_topic(name, &self.settings.dead_letter_suffix)
    }

    /// The client API path of a Kafka topic name.
    pub fn topic_path(&self, name: &str) -> String {
        format!("/topics/{}", apis::segment(&self.topic_of(name)))
    }
}

impl Protocol for Kafka {
    fn name(&self) -> &'static str {
        "kafka"
    }

    fn serve(
        self: Arc<Self>,
        io: Box<dyn Io>,
        peer: SocketAddr,
        closing: watch::Receiver<bool>,
    ) -> BoxFuture<'static, ()> {
        Box::pin(connection::run(self, io, peer, closing))
    }

    /// Kafka has no way to refuse a connection: it is closed, and the client tries again.
    fn refuse(self: Arc<Self>, io: Box<dyn Io>, _reason: &'static str) -> BoxFuture<'static, ()> {
        Box::pin(async move {
            drop(io);
        })
    }
}

#[cfg(test)]
mod tests;
