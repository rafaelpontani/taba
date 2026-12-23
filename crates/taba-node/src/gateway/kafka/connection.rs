//! One Kafka connection: reads the frames, handles up to `max-inflight` requests at the same time and writes the
//! answers in the order of the requests, as the protocol requires (a producer pipelines its requests). The SASL
//! requests change who the connection is, so they wait for the requests before them. With the authentication on,
//! a request other than `ApiVersions` and the SASL ones before a successful `SaslAuthenticate` closes the connection,
//! as an unknown API or version, or a malformed request, does.

use std::net::SocketAddr;
use std::sync::Arc;

use bytes::{Buf, BytesMut};
use futures_util::StreamExt;
use futures_util::stream::FuturesOrdered;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::watch;

use super::Kafka;
use super::apis::{self, Ctx, key};
use super::codec::{Reader, RequestHeader, frame_size, response_frame};
use crate::gateway::backend::Caller;
use crate::gateway::connection::{Io, closed};
use crate::http::auth::Principal;

/// The SASL state of a connection.
struct Session {
    caller: Caller,
    /// Who the connection is; `None` until SASL succeeds (with the authentication on).
    principal: Option<Principal>,
    /// A `SaslHandshake` chose a mechanism this gateway accepts.
    handshake: bool,
}

/// A request that was read: its header and body.
struct Request {
    header: RequestHeader,
    body: Vec<u8>,
}

/// What a request gives to write: the frame, or nothing (a `Produce` with `acks=0`); `Err` closes the connection.
type Answer = Result<Option<Vec<u8>>, ()>;

/// Reads the next complete request of `buf`. `Ok(None)` waits for more bytes; `Err` is a stream that cannot be read.
fn next_request(buf: &mut BytesMut, max: usize) -> Result<Option<Request>, ()> {
    let Some(size) = frame_size(buf, max).map_err(|_| ())? else {
        return Ok(None);
    };
    if buf.len() < 4 + size {
        buf.reserve(4 + size - buf.len());
        return Ok(None);
    }
    buf.advance(4);
    let frame = buf.split_to(size);
    let mut r = Reader::new(&frame);
    let header = RequestHeader::read(&mut r, apis::flexible).map_err(|_| ())?;
    let used = frame.len() - r.remaining();
    Ok(Some(Request {
        header,
        body: frame[used..].to_vec(),
    }))
}

fn frame(header: &RequestHeader, body: &[u8]) -> Vec<u8> {
    // The response header of `ApiVersions` is always version 0.
    let flexible =
        header.api_key != key::API_VERSIONS && apis::flexible(header.api_key, header.api_version);
    response_frame(header.correlation_id, flexible, body)
}

async fn answer(
    kafka: Arc<Kafka>,
    caller: Caller,
    principal: Principal,
    request: Request,
) -> Answer {
    let ctx = Ctx {
        kafka: &kafka,
        caller: &caller,
        principal: &principal,
        header: &request.header,
    };
    match apis::handle(&ctx, &request.body).await {
        Ok(Some(body)) => Ok(Some(frame(&request.header, &body))),
        Ok(None) => Ok(None),
        Err(e) => {
            tracing::debug!(api = request.header.api_key, version = request.header.api_version, error = %e, "kafka request refused");
            Err(())
        }
    }
}

/// The SASL requests, which change the session.
fn sasl(kafka: &Kafka, session: &mut Session, request: &Request) -> Answer {
    let header = &request.header;
    match header.api_key {
        key::SASL_HANDSHAKE => {
            let (body, ok) = apis::meta::sasl_handshake(&request.body).map_err(|_| ())?;
            session.handshake = ok;
            Ok(Some(frame(header, &body)))
        }
        _ => {
            if !session.handshake {
                return Err(());
            }
            let (body, found) =
                apis::meta::sasl_authenticate(header.api_version, &request.body, |token| {
                    kafka.auth.principal_for(Some(token))
                })
                .map_err(|_| ())?;
            if let Some((principal, token)) = found {
                session.principal = Some(principal);
                session.caller.token = Some(token);
            }
            Ok(Some(frame(header, &body)))
        }
    }
}

pub async fn run(
    kafka: Arc<Kafka>,
    io: Box<dyn Io>,
    peer: SocketAddr,
    mut closing: watch::Receiver<bool>,
) {
    let (mut reader, mut writer) = tokio::io::split(io);
    let mut session = Session {
        caller: Caller {
            token: None,
            peer,
            forwarded: Vec::new(),
        },
        principal: (!kafka.settings.auth_enabled).then_some(Principal::Open),
        handshake: false,
    };
    let max_request = kafka.settings.max_request_bytes;
    let max_inflight = kafka.settings.max_inflight.max(1);
    let mut buf = BytesMut::with_capacity(64 * 1024);
    let mut inflight = FuturesOrdered::new();
    let mut eof = false;
    'connection: loop {
        // Every complete request already read, while there is room.
        while inflight.len() < max_inflight {
            let request = match next_request(&mut buf, max_request) {
                Ok(Some(request)) => request,
                Ok(None) => break,
                Err(()) => break 'connection,
            };
            let api = request.header.api_key;
            if api != key::API_VERSIONS && !apis::supports(api, request.header.api_version) {
                break 'connection;
            }
            if api == key::SASL_HANDSHAKE || api == key::SASL_AUTHENTICATE {
                // The requests before it are answered first: the answers keep their order.
                while let Some(answer) = inflight.next().await {
                    if !write(&mut writer, answer).await {
                        break 'connection;
                    }
                }
                let answer = sasl(&kafka, &mut session, &request);
                if !write(&mut writer, answer).await {
                    break 'connection;
                }
                continue;
            }
            let Some(principal) = session.principal.clone() else {
                if api == key::API_VERSIONS {
                    let body = apis::meta::api_versions(request.header.api_version);
                    inflight.push_back(futures_util::future::Either::Left(std::future::ready(Ok(
                        Some(frame(&request.header, &body)),
                    ))));
                    continue;
                }
                // Not authenticated: Kafka closes the connection.
                break 'connection;
            };
            inflight.push_back(futures_util::future::Either::Right(Box::pin(answer(
                kafka.clone(),
                session.caller.clone(),
                principal,
                request,
            ))));
        }
        if eof && inflight.is_empty() {
            break;
        }
        let room = inflight.len() < max_inflight && !eof;
        tokio::select! {
            Some(answer) = inflight.next(), if !inflight.is_empty() => {
                if !write(&mut writer, answer).await {
                    break;
                }
            }
            read = reader.read_buf(&mut buf), if room => {
                match read {
                    Ok(0) | Err(_) => eof = true,
                    Ok(_) => {}
                }
            }
            () = closed(&mut closing) => break,
        }
    }
    // The answers of what was already handled still go, then the connection closes.
    while let Some(answer) = inflight.next().await {
        if !write(&mut writer, answer).await {
            break;
        }
    }
    let _ = writer.shutdown().await;
}

/// Writes one answer; `false` when the connection must close.
async fn write<W: tokio::io::AsyncWrite + Unpin>(writer: &mut W, answer: Answer) -> bool {
    match answer {
        Ok(Some(frame)) => writer.write_all(&frame).await.is_ok(),
        Ok(None) => true,
        Err(()) => false,
    }
}
