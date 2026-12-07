//! The gateways (doc 39): an application that already uses SQS, SNS, RabbitMQ or Kafka points its client at a port of the Taba
//! node and keeps its code. SQS and SNS are two modules behind one HTTP port ([`dispatch`]); AMQP and Kafka have their own TCP ports;
//! each is off by default, and `node.rs` is the only caller.
//!
//! The gateway keeps no state. It translates a call of the foreign protocol into calls to the **client API**, in the process
//! ([`backend`]), so authentication, permissions, rate limit, drain and forwarding between nodes are the ones of every other
//! client. The shape of the code, and what each part tests, is in the plan of doc 39.
//!
//! * [`aws`]: what SQS and SNS share (signature, credentials, errors, XML, form, the envelope of the message
//!   attributes, queue names, URLs and ARNs).
//! * [`backend`]: the only door into Taba.
//! * [`dispatch`]: the one port; it hands each request to the service it is for.
//! * [`sqs`]: the SQS protocols and actions.
//! * [`sns`]: the SNS protocol and actions, over the distributor of Taba.
//! * [`connection`]: what every long connection has (listener, limits, TLS, drain, authentication, deliveries in
//!   flight); AMQP is its first protocol and MQTT will be the next.
//! * [`amqp`]: the AMQP 0-9-1 protocol, on its own port, for the RabbitMQ clients.
//! * [`kafka`]: the Kafka protocol, on its own port, for the Kafka clients; its topics are the streams (doc 53).
//! * [`kafka`]: the Kafka protocol, on its own port, for the Kafka clients; its topics are the streams (doc 53).
//! * [`routing`]: the routing patterns of each protocol in the canonical syntax of the server.

pub mod amqp;
pub mod aws;
pub mod backend;
pub mod connection;
pub mod dispatch;
pub mod kafka;
pub mod routing;
pub mod sns;
pub mod sqs;
pub mod stats;

use std::sync::Arc;

use axum::Router;

use crate::config::Config;
use crate::core::clock::Clock;
use aws::credentials::Credentials;
use backend::Backend;
use stats::{GatewayStats, Protocol};

/// Opens the credentials file of the AWS protocols (`gateway.aws.credentials-file`). A file that cannot be read or is not valid
/// is an error at the start: a silent empty set would refuse every call without saying why.
pub fn open_credentials(config: &Config) -> Result<Arc<Credentials>, String> {
    match &config.gateway.credentials_file {
        Some(path) => Credentials::open(path).map(Arc::new),
        None => Ok(Arc::new(Credentials::none())),
    }
}

/// The TCP ports the gateways of this node are **listening on**, by protocol. The configuration asks for a
/// port, but `gateway.aws.port: 0` (and the AMQP and Kafka ones) asks for any free port: the node records
/// here the one it got, so `GET /nodes/{nodeId}/gateways` answers a port a client can connect to instead of
/// the zero it asked for. `None` for a gateway that is off.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GatewayPorts {
    pub sqs: Option<u16>,
    pub sns: Option<u16>,
    pub amqp: Option<u16>,
    pub kafka: Option<u16>,
}

impl GatewayPorts {
    /// The port of a protocol, as the node bound it.
    pub fn of(&self, protocol: Protocol) -> Option<u16> {
        match protocol {
            Protocol::Sqs => self.sqs,
            Protocol::Sns => self.sns,
            Protocol::Amqp => self.amqp,
            Protocol::Kafka => self.kafka,
        }
    }
}

/// The router of the port of the gateway: the SQS and the SNS protocols behind one address, each only when its key is on.
/// `client` is the router of the client API the calls are made against.
pub fn aws_router(
    config: &Config,
    client: Router,
    credentials: Arc<Credentials>,
    auth_enabled: bool,
    clock: Arc<dyn Clock>,
    stats: Arc<GatewayStats>,
) -> Router {
    let (sqs_on, sns_on) = (config.gateway.sqs.enabled, config.gateway.sns.enabled);
    if auth_enabled && credentials.is_empty() {
        tracing::warn!(
            "gateway is on with the Taba authentication, but gateway.aws.credentials-file has no keys: every call will be refused"
        );
    }
    if !auth_enabled {
        tracing::warn!(
            "gateway is on without authentication: any credential is accepted and the signature is not checked"
        );
    }
    let max_body = usize::try_from(config.batch.max_bytes).unwrap_or(usize::MAX);
    let sqs = sqs_on.then(|| {
        sqs::router(Arc::new(sqs::SqsState::new(
            Backend::new(client.clone(), Protocol::Sqs, stats.clone()),
            credentials.clone(),
            auth_enabled,
            config.gateway.sqs.public_url.clone(),
            clock.clone(),
            max_body,
        )))
    });
    let sns = sns_on.then(|| {
        sns::router(Arc::new(sns::SnsState {
            backend: Backend::new(client.clone(), Protocol::Sns, stats.clone()),
            credentials: credentials.clone(),
            auth_enabled,
            clock: clock.clone(),
            max_body,
        }))
    });
    dispatch::router(sqs, sns, max_body)
}

#[cfg(test)]
mod tests;
