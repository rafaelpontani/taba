//! The gateway's counters and what the configuration says about each protocol (doc 39): what every protocol
//! served — for the metrics (`taba.gateway.*`) and for the `GET /nodes/{nodeId}/gateways` status — and
//! whether it is on and on which port. One small set of atomics per protocol; the gateway only ever adds to
//! them, and the reads happen in the metrics collector (`http::metrics::collect`) and in the status route
//! (`http::operations`).
//!
//! The counters are cheap on purpose: every connection of AMQP and Kafka and every call of every
//! protocol to the client API touches them, so an atomic add is the whole cost. Messages are **not**
//! counted here yet: that needs a hook in each protocol (PRB-162), and the first version counts the
//! connections (in [`super::connection::serve`]) and the calls (in [`super::backend::Backend`]).

use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};

/// The gateway protocols, in the order the metrics and the status show them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protocol {
    Sqs,
    Sns,
    Amqp,
    Kafka,
}

impl Protocol {
    /// Every protocol, in the order the metrics and the status show them.
    pub const ALL: [Protocol; 4] = [
        Protocol::Sqs,
        Protocol::Sns,
        Protocol::Amqp,
        Protocol::Kafka,
    ];

    /// The name in the metrics, the events and the status (`amqp`).
    pub fn name(self) -> &'static str {
        match self {
            Protocol::Sqs => "sqs",
            Protocol::Sns => "sns",
            Protocol::Amqp => "amqp",
            Protocol::Kafka => "kafka",
        }
    }

    /// The protocol of a name, if it is one.
    pub fn by_name(name: &str) -> Option<Protocol> {
        Protocol::ALL.into_iter().find(|p| p.name() == name)
    }

    /// Whether this protocol's gateway is on (`gateway.<protocol>.enabled`, doc 39).
    pub fn enabled(self, gateway: &crate::config::Gateway) -> bool {
        match self {
            Protocol::Sqs => gateway.sqs.enabled,
            Protocol::Sns => gateway.sns.enabled,
            Protocol::Amqp => gateway.amqp.enabled,
            Protocol::Kafka => gateway.kafka.enabled,
        }
    }

    /// The port it listens on: the AWS protocols share `gateway.aws.port`, the others have their own.
    pub fn port(self, gateway: &crate::config::Gateway) -> u16 {
        match self {
            Protocol::Sqs | Protocol::Sns => gateway.port,
            Protocol::Amqp => gateway.amqp.port,
            Protocol::Kafka => gateway.kafka.port,
        }
    }

    /// The position in [`Protocol::ALL`], for the counter array.
    fn index(self) -> usize {
        match self {
            Protocol::Sqs => 0,
            Protocol::Sns => 1,
            Protocol::Amqp => 2,
            Protocol::Kafka => 3,
        }
    }
}

/// What one protocol did. The gauge is what is open right now; the rest only grows.
#[derive(Debug, Default)]
pub struct Counters {
    /// Connections open right now.
    pub connections: AtomicI64,
    /// Connections accepted and being served.
    pub opened: AtomicU64,
    /// Connections that ended (the client, an error, the drain).
    pub closed: AtomicU64,
    /// Connections refused at a limit (`max-connections` or `accept-rate`).
    pub refused: AtomicU64,
    /// Calls the gateway made to the client API.
    pub requests: AtomicU64,
    /// Calls that ended in a failure (a client error or the gateway's own).
    pub errors: AtomicU64,
}

impl Counters {
    /// A connection was accepted and is being served.
    pub fn connection_opened(&self) {
        self.connections.fetch_add(1, Ordering::Relaxed);
        self.opened.fetch_add(1, Ordering::Relaxed);
    }

    /// A connection that was being served ended.
    pub fn connection_closed(&self) {
        self.connections.fetch_sub(1, Ordering::Relaxed);
        self.closed.fetch_add(1, Ordering::Relaxed);
    }

    /// A connection was refused at a limit, before being served.
    pub fn connection_refused(&self) {
        self.refused.fetch_add(1, Ordering::Relaxed);
    }

    /// One call to the client API.
    pub fn request(&self) {
        self.requests.fetch_add(1, Ordering::Relaxed);
    }

    /// One call that ended in a failure.
    pub fn error(&self) {
        self.errors.fetch_add(1, Ordering::Relaxed);
    }
}

/// The gateway's counters, one entry per protocol. Shared by every gateway of the node.
#[derive(Debug, Default)]
pub struct GatewayStats {
    counters: [Counters; 4],
}

impl GatewayStats {
    /// The counters of a protocol.
    pub fn counters(&self, protocol: Protocol) -> &Counters {
        &self.counters[protocol.index()]
    }

    /// The counters of a protocol given by name, if the name is one.
    pub fn counters_by_name(&self, name: &str) -> Option<&Counters> {
        Protocol::by_name(name).map(|p| self.counters(p))
    }
}

#[cfg(test)]
mod tests;
