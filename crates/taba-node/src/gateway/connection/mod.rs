//! What every long connection of a gateway has, without knowing the protocol (doc 39, "The base of long connections"):
//! the TCP listener with its limits and its optional TLS ([`serve`]), the authentication of the connection
//! ([`auth`]) and the deliveries in flight with their visibility ([`session`]). AMQP is the first protocol on top of
//! it; MQTT reuses it as it is.
//!
//! * **Limits per node and protocol:** `max-connections` (above it the protocol refuses in its own way) and
//!   `accept-rate` (new connections per second, against the burst of reconnections after a drain).
//! * **Drain:** when the node drains or stops, the listener stops accepting, tells every connection to say goodbye
//!   (`closing` turns `true`; AMQP sends `connection.close 320`) and waits for them up to `drain.timeout`.
//! * **Events** for the tests and the operators: `taba.gateway.connection.opened`, `.closed` and `.refused`, with the
//!   `protocol`.

pub mod auth;
pub mod session;

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use crate::gateway::stats::GatewayStats;

use futures_util::future::BoxFuture;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;

/// A connection's bytes, plain or under TLS.
pub trait Io: AsyncRead + AsyncWrite + Unpin + Send + 'static {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send + 'static> Io for T {}

/// A protocol served over long connections.
pub trait Protocol: Send + Sync + 'static {
    /// The protocol's name in events, logs and metrics (`amqp`).
    fn name(&self) -> &'static str;
    /// Serves one accepted connection until it ends. `closing` turns `true` when the node drains or stops: the protocol
    /// says goodbye its own way, gives back what is in flight and returns.
    fn serve(
        self: Arc<Self>,
        io: Box<dyn Io>,
        peer: SocketAddr,
        closing: watch::Receiver<bool>,
    ) -> BoxFuture<'static, ()>;
    /// Refuses a connection above the limits, its own way, and closes it.
    fn refuse(self: Arc<Self>, io: Box<dyn Io>, reason: &'static str) -> BoxFuture<'static, ()>;
}

/// Resolves once the connection must close (the node drains or stops). The guard of the watch is dropped right away, so
/// the future stays `Send`.
pub async fn closed(closing: &mut watch::Receiver<bool>) {
    let _ = closing.wait_for(|c| *c).await.is_ok();
}

/// The limits of a listener.
#[derive(Debug, Clone)]
pub struct Limits {
    pub max_connections: usize,
    /// New connections accepted per second; `0` is no limit.
    pub accept_rate: u32,
    /// How long the farewell of the open connections may take, at the drain.
    pub drain_timeout: Duration,
    /// The id of the node, for the diagnostic events.
    pub node: String,
    /// The counters shared by every gateway of the node (doc 39).
    pub stats: Arc<GatewayStats>,
}

/// How often the listener looks at the node's drain flag.
const DRAIN_POLL: Duration = Duration::from_millis(200);

/// Accepts connections until `cancel` or until `draining()` turns true, and serves each one with the protocol. With
/// `tls`, every connection goes through the TLS handshake first.
pub async fn serve(
    listener: TcpListener,
    protocol: Arc<dyn Protocol>,
    limits: Limits,
    tls: Option<tokio_rustls::TlsAcceptor>,
    draining: Arc<dyn Fn() -> bool + Send + Sync>,
    cancel: CancellationToken,
) {
    let name = protocol.name();
    let open = Arc::new(AtomicUsize::new(0));
    let (closing_tx, closing) = watch::channel(false);
    let mut tasks = JoinSet::new();
    let mut window = tokio::time::Instant::now();
    let mut accepted_in_window = 0u32;
    loop {
        let accepted = tokio::select! {
            () = cancel.cancelled() => break,
            () = tokio::time::sleep(DRAIN_POLL) => {
                if draining() { break; }
                continue;
            }
            accepted = listener.accept() => accepted,
        };
        while tasks.try_join_next().is_some() {}
        let Ok((stream, peer)) = accepted else {
            continue;
        };
        let _ = stream.set_nodelay(true);
        let now = tokio::time::Instant::now();
        if now.duration_since(window) >= Duration::from_secs(1) {
            window = now;
            accepted_in_window = 0;
        }
        accepted_in_window += 1;
        let refusal = if open.load(Ordering::SeqCst) >= limits.max_connections {
            Some("max-connections")
        } else if limits.accept_rate > 0 && accepted_in_window > limits.accept_rate {
            Some("accept-rate")
        } else {
            None
        };
        let (protocol, tls, open, closing, node, stats) = (
            protocol.clone(),
            tls.clone(),
            open.clone(),
            closing.clone(),
            limits.node.clone(),
            limits.stats.clone(),
        );
        tasks.spawn(async move {
            let Some(io) = wrap(stream, tls).await else {
                return;
            };
            if let Some(reason) = refusal {
                if let Some(counters) = stats.counters_by_name(name) {
                    counters.connection_refused();
                }
                tracing::info!(protocol = name, %peer, reason, "gateway connection refused");
                tracing::debug!(target: crate::telemetry::EVENT_TARGET, {
                    "event.name" = "taba.gateway.connection.refused",
                    node = %node,
                    protocol = name,
                    peer = %peer,
                    reason,
                }, "connection refused");
                protocol.refuse(io, reason).await;
                return;
            }
            open.fetch_add(1, Ordering::SeqCst);
            if let Some(counters) = stats.counters_by_name(name) {
                counters.connection_opened();
            }
            tracing::debug!(target: crate::telemetry::EVENT_TARGET, {
                "event.name" = "taba.gateway.connection.opened",
                node = %node,
                protocol = name,
                peer = %peer,
            }, "connection opened");
            protocol.serve(io, peer, closing).await;
            open.fetch_sub(1, Ordering::SeqCst);
            if let Some(counters) = stats.counters_by_name(name) {
                counters.connection_closed();
            }
            tracing::debug!(target: crate::telemetry::EVENT_TARGET, {
                "event.name" = "taba.gateway.connection.closed",
                node = %node,
                protocol = name,
                peer = %peer,
            }, "connection closed");
        });
    }
    drop(listener);
    let _ = closing_tx.send(true);
    // The connections say goodbye; whatever is still open at the end of the drain is cut.
    let _ = tokio::time::timeout(limits.drain_timeout, async {
        while tasks.join_next().await.is_some() {}
    })
    .await;
    tasks.abort_all();
}

async fn wrap(stream: TcpStream, tls: Option<tokio_rustls::TlsAcceptor>) -> Option<Box<dyn Io>> {
    match tls {
        None => Some(Box::new(stream)),
        Some(acceptor) => {
            match tokio::time::timeout(Duration::from_secs(10), acceptor.accept(stream)).await {
                Ok(Ok(tls)) => Some(Box::new(tls)),
                _ => None,
            }
        }
    }
}

/// The TLS of a gateway port, from a certificate chain and a key in PEM (RMQ-22).
pub fn tls_acceptor(cert_file: &str, key_file: &str) -> Result<tokio_rustls::TlsAcceptor, String> {
    use rustls::pki_types::pem::PemObject;
    use rustls::pki_types::{CertificateDer, PrivateKeyDer};
    let certs: Vec<CertificateDer<'static>> = CertificateDer::pem_file_iter(cert_file)
        .and_then(|i| i.collect())
        .map_err(|e| format!("{cert_file}: {e}"))?;
    if certs.is_empty() {
        return Err(format!("{cert_file}: no certificate"));
    }
    let key = PrivateKeyDer::from_pem_file(key_file).map_err(|e| format!("{key_file}: {e}"))?;
    // rustls 0.23.48 deprecates the `ring` provider (no post-quantum key exchange); `aws-lc-rs` is the
    // way out and needs a C toolchain, so it is a roadmap item, not part of a dependency bump.
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    let config = rustls::ServerConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .with_no_client_auth()
        .with_single_cert(certs, key)
        .map_err(|e| e.to_string())?;
    Ok(tokio_rustls::TlsAcceptor::from(Arc::new(config)))
}

#[cfg(test)]
mod tests;
