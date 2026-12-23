//! The AMQP 0-9-1 gateway (doc 39, "AMQP"): an application written for RabbitMQ points its client at the node's AMQP
//! port and keeps its code. Like SQS and SNS, it is a layer that translates: the durable state is in Taba (queues,
//! distributors with exact targets, tags), every operation goes through the client API in the process (`backend`), and
//! the pushed deliveries come from the stream core (`engine::stream`), with the token's permission checked at the
//! subscription. It runs on the long-connection base (`gateway::connection`).
//!
//! * [`codec`]: frames, methods, field tables, properties.
//! * [`naming`]: queue and exchange names as topics.
//! * [`message`]: an AMQP message as a Taba message and back (the `tabaAmqp` envelope).
//! * [`resources`]: queues, exchanges, bindings and publications as calls to the client API.
//! * [`connection`]: the connection, its channels, consumers, acknowledgements and confirms.

pub mod check;
pub mod codec;
pub mod connection;
pub mod message;
pub mod naming;
pub mod resources;

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::future::BoxFuture;
use tokio::sync::watch;

use crate::engine::stream::Source;
use crate::gateway::backend::Backend;
use crate::gateway::connection::{Io, Protocol};

/// The reply codes of AMQP the gateway uses.
pub mod code {
    pub const REPLY_SUCCESS: u16 = 200;
    pub const NO_ROUTE: u16 = 312;
    pub const CONNECTION_FORCED: u16 = 320;
    pub const ACCESS_REFUSED: u16 = 403;
    pub const NOT_FOUND: u16 = 404;
    pub const PRECONDITION_FAILED: u16 = 406;
    pub const FRAME_ERROR: u16 = 501;
    pub const SYNTAX_ERROR: u16 = 502;
    pub const COMMAND_INVALID: u16 = 503;
    pub const CHANNEL_ERROR: u16 = 504;
    pub const UNEXPECTED_FRAME: u16 = 505;
    pub const RESOURCE_ERROR: u16 = 506;
    pub const NOT_ALLOWED: u16 = 530;
    pub const NOT_IMPLEMENTED: u16 = 540;
    pub const INTERNAL_ERROR: u16 = 541;
}

/// An AMQP error: the reply code and text, and whether it closes the whole connection or only the channel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AmqpError {
    pub code: u16,
    pub text: String,
    pub connection: bool,
}

impl AmqpError {
    pub fn channel(code: u16, text: &str) -> Self {
        Self {
            code,
            text: text.to_owned(),
            connection: false,
        }
    }

    pub fn connection(code: u16, text: &str) -> Self {
        Self {
            code,
            text: text.to_owned(),
            connection: true,
        }
    }
}

/// The settings of the AMQP gateway (`gateway.amqp.*`).
#[derive(Debug, Clone)]
pub struct Settings {
    pub frame_max: u32,
    pub heartbeat: Duration,
    /// The credit of a consumer that asked for `prefetch 0` (no limit).
    pub prefetch_max: u16,
    /// The most deliveries in flight on one connection.
    pub max_inflight: usize,
    /// How long a delivery may stay without acknowledgement before its channel is closed.
    pub consumer_timeout: Duration,
    /// The visibility of each delivery, renewed every third while the client works on it.
    pub visibility: Duration,
    pub dead_letter_suffix: String,
    /// The limits of a channel's transaction and how long its commit is waited for.
    pub transactions: crate::config::TransactionRules,
}

/// The AMQP protocol on the long-connection listener.
pub struct Amqp {
    pub backend: Backend,
    pub source: Arc<dyn Source>,
    pub settings: Settings,
    /// Consumers of each topic on this node, for the `consumer_count` of `queue.declare-ok` (approximate: RMQ-29).
    pub consumers: Mutex<std::collections::HashMap<String, usize>>,
}

impl Amqp {
    pub fn new(backend: Backend, source: Arc<dyn Source>, settings: Settings) -> Self {
        Self {
            backend,
            source,
            settings,
            consumers: Mutex::default(),
        }
    }

    fn count_consumer(&self, topic: &str, delta: isize) {
        let mut map = self.consumers.lock().unwrap_or_else(|e| e.into_inner());
        let entry = map.entry(topic.to_owned()).or_default();
        *entry = entry.saturating_add_signed(delta);
        if *entry == 0 {
            map.remove(topic);
        }
    }

    fn consumers_of(&self, topic: &str) -> u32 {
        let map = self.consumers.lock().unwrap_or_else(|e| e.into_inner());
        map.get(topic)
            .map_or(0, |n| u32::try_from(*n).unwrap_or(u32::MAX))
    }
}

impl Protocol for Amqp {
    fn name(&self) -> &'static str {
        "amqp"
    }

    fn serve(
        self: Arc<Self>,
        io: Box<dyn Io>,
        peer: SocketAddr,
        closing: watch::Receiver<bool>,
    ) -> BoxFuture<'static, ()> {
        Box::pin(connection::run(self, io, peer, closing))
    }

    fn refuse(self: Arc<Self>, io: Box<dyn Io>, reason: &'static str) -> BoxFuture<'static, ()> {
        Box::pin(connection::refuse(io, reason))
    }
}

#[cfg(test)]
mod tests;
