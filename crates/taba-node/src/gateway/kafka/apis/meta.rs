//! `ApiVersions`, `Metadata`, `FindCoordinator`, `InitProducerId` and the SASL requests.
//!
//! The cluster a Kafka client sees has one broker, id `0`, at `gateway.kafka.advertised-address`, which leads every
//! partition and coordinates every group (D305): the node that receives a request finds the primary itself.

use axum::http::Method;
use serde_json::{Value, json};

use super::{Ctx, SUPPORTED, segment};
use crate::gateway::amqp::naming;
use crate::gateway::kafka::codec::{Reader, Result, Writer};
use crate::gateway::kafka::{NAME_TAG, code_of_failure, error};
use crate::http::auth::Principal;

/// The id of the one broker.
pub const BROKER_ID: i32 = 0;
/// The `cluster_id` of the metadata.
pub const CLUSTER_ID: &str = "taba";
/// "Not requested" in the authorized operations of the metadata.
pub const OPERATIONS_UNKNOWN: i32 = i32::MIN;

/// The response of `ApiVersions`: every API of [`SUPPORTED`]. A version the gateway does not know is answered in v0
/// with `UNSUPPORTED_VERSION`, as Kafka does, so the client can ask again with one it does.
pub fn api_versions(version: i16) -> Vec<u8> {
    let supported = (0..=3).contains(&version);
    let flexible = version >= 3 && supported;
    let mut w = Writer::new();
    w.i16(if supported {
        error::NONE
    } else {
        error::UNSUPPORTED_VERSION
    });
    w.array(SUPPORTED, flexible, |w, (key, min, max)| {
        w.i16(*key).i16(*min).i16(*max).tags_if(flexible);
    });
    if version >= 1 && supported {
        w.i32(0);
    }
    w.tags_if(flexible);
    w.buf
}

/// A topic as the metadata describes it.
#[derive(Debug, Clone)]
pub struct TopicMeta {
    pub name: String,
    pub error: i16,
    pub partitions: u32,
}

/// The streams of the cluster the caller reaches, every page of `GET /topics`.
pub async fn all_streams(ctx: &Ctx<'_>) -> Vec<TopicMeta> {
    let mut out = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let path = match &cursor {
            Some(c) => format!("/topics?limit=100&cursor={}", segment(c)),
            None => "/topics?limit=100".to_owned(),
        };
        let Ok(page) = ctx
            .kafka
            .backend
            .ok_json(ctx.caller, Method::GET, &path, None)
            .await
        else {
            return out;
        };
        for item in page["items"].as_array().into_iter().flatten() {
            if let Some(meta) = stream_meta(item) {
                out.push(meta);
            }
        }
        match page["nextCursor"].as_str() {
            Some(next) => cursor = Some(next.to_owned()),
            None => return out,
        }
    }
}

fn stream_meta(topic: &Value) -> Option<TopicMeta> {
    (topic["type"] == "stream").then(|| TopicMeta {
        // A topic the gateway created from a Kafka name with dots: the client knows it by that name.
        name: topic["tags"][NAME_TAG]
            .as_str()
            .and_then(naming::name_from_tag)
            .or_else(|| topic["name"].as_str())
            .unwrap_or_default()
            .to_owned(),
        error: error::NONE,
        partitions: topic["partitions"]
            .as_u64()
            .and_then(|p| u32::try_from(p).ok())
            .unwrap_or(1),
    })
}

/// One topic by name; with `create`, a missing one is created as a stream (`gateway.kafka.auto-create-topics`).
pub async fn one_stream(ctx: &Ctx<'_>, name: &str, create: bool) -> TopicMeta {
    let path = ctx.kafka.topic_path(name);
    let missing = |error| TopicMeta {
        name: name.to_owned(),
        error,
        partitions: 0,
    };
    match ctx
        .kafka
        .backend
        .ok_json(ctx.caller, Method::GET, &path, None)
        .await
    {
        Ok(topic) => stream_meta(&topic)
            .map(|meta| TopicMeta {
                name: name.to_owned(),
                ..meta
            })
            .unwrap_or_else(|| missing(error::UNKNOWN_TOPIC_OR_PARTITION)),
        Err(f) if f.code == "topic.not-found" && create => {
            let body = super::admin::named(ctx, name, json!({ "name": name, "type": "stream" }));
            match ctx
                .kafka
                .backend
                .ok_json(ctx.caller, Method::POST, "/topics", Some(&body))
                .await
            {
                Ok(topic) => stream_meta(&topic)
                    .map(|meta| TopicMeta {
                        name: name.to_owned(),
                        ..meta
                    })
                    .unwrap_or_else(|| missing(error::UNKNOWN_TOPIC_OR_PARTITION)),
                Err(f) if f.code == "topic.already-exists" => {
                    Box::pin(one_stream(ctx, name, false)).await
                }
                Err(f) => missing(code_of_failure(&f)),
            }
        }
        Err(f) => missing(code_of_failure(&f)),
    }
}

/// `Metadata` v0 to v8.
pub async fn metadata(ctx: &Ctx<'_>, body: &[u8]) -> Result<Vec<u8>> {
    let v = ctx.version();
    let mut r = Reader::new(body);
    // v0: an empty list is every topic; v1 and later: null is every topic and empty is none.
    let names = match r.array_len(false)? {
        None => None,
        Some(0) if v == 0 => None,
        Some(n) => {
            let mut names = Vec::with_capacity(n);
            for _ in 0..n {
                names.push(r.string(false)?);
            }
            Some(names)
        }
    };
    let allow_create = if v >= 4 { r.bool()? } else { true };
    let create = allow_create && ctx.kafka.settings.auto_create_topics;
    let topics = match names {
        None => all_streams(ctx).await,
        Some(names) => {
            futures_util::future::join_all(names.iter().map(|n| one_stream(ctx, n, create))).await
        }
    };
    Ok(write_metadata(ctx, v, &topics))
}

fn write_metadata(ctx: &Ctx<'_>, v: i16, topics: &[TopicMeta]) -> Vec<u8> {
    let settings = &ctx.kafka.settings;
    let mut w = Writer::new();
    if v >= 3 {
        w.i32(0);
    }
    w.array_len(1, false);
    w.i32(BROKER_ID)
        .string(&settings.advertised_host, false)
        .i32(i32::from(settings.advertised_port));
    if v >= 1 {
        w.nullable_string(None, false);
    }
    if v >= 2 {
        w.nullable_string(Some(CLUSTER_ID), false);
    }
    if v >= 1 {
        w.i32(BROKER_ID);
    }
    w.array(topics, false, |w, topic| {
        w.i16(topic.error).string(&topic.name, false);
        if v >= 1 {
            w.bool(false);
        }
        let partitions: Vec<u32> = (0..topic.partitions).collect();
        w.array(&partitions, false, |w, p| {
            w.i16(error::NONE)
                .i32(i32::try_from(*p).unwrap_or(i32::MAX))
                .i32(BROKER_ID);
            if v >= 7 {
                w.i32(0);
            }
            w.array_len(1, false).i32(BROKER_ID);
            w.array_len(1, false).i32(BROKER_ID);
            if v >= 5 {
                w.array_len(0, false);
            }
        });
        if v >= 8 {
            w.i32(OPERATIONS_UNKNOWN);
        }
    });
    if v >= 8 {
        w.i32(OPERATIONS_UNKNOWN);
    }
    w.buf
}

/// `FindCoordinator` v0 to v2: the one broker coordinates every group. Transactions are not supported (D295).
pub fn find_coordinator(ctx: &Ctx<'_>, body: &[u8]) -> Result<Vec<u8>> {
    let v = ctx.version();
    let mut r = Reader::new(body);
    let _key = r.string(false)?;
    let key_type = if v >= 1 { r.i8()? } else { 0 };
    let settings = &ctx.kafka.settings;
    let (code, message) = if key_type == 0 {
        (error::NONE, None)
    } else {
        (
            error::COORDINATOR_NOT_AVAILABLE,
            Some("Taba does not support Kafka transactions."),
        )
    };
    let mut w = Writer::new();
    if v >= 1 {
        w.i32(0);
    }
    w.i16(code);
    if v >= 1 {
        w.nullable_string(message, false);
    }
    w.i32(BROKER_ID)
        .string(&settings.advertised_host, false)
        .i32(i32::from(settings.advertised_port));
    Ok(w.buf)
}

/// `InitProducerId` v0 and v1: a new idempotent producer (D298). A transactional id is refused (D295).
pub fn init_producer_id(ctx: &Ctx<'_>, body: &[u8]) -> Result<Vec<u8>> {
    let mut r = Reader::new(body);
    let transactional = r.nullable_string(false)?;
    let _timeout = r.i32()?;
    let mut w = Writer::new();
    w.i32(0);
    if transactional.is_some() {
        w.i16(error::TRANSACTIONAL_ID_AUTHORIZATION_FAILED)
            .i64(-1)
            .i16(-1);
    } else {
        w.i16(error::NONE)
            .i64(ctx.kafka.streams.new_producer_id())
            .i16(0);
    }
    Ok(w.buf)
}

/// The SASL mechanisms the gateway accepts.
pub const MECHANISMS: &[&str] = &["PLAIN"];

/// `SaslHandshake` v1: the response, and whether the mechanism is accepted.
pub fn sasl_handshake(body: &[u8]) -> Result<(Vec<u8>, bool)> {
    let mechanism = Reader::new(body).string(false)?;
    let ok = MECHANISMS.contains(&mechanism.as_str());
    let mut w = Writer::new();
    w.i16(if ok {
        error::NONE
    } else {
        error::UNSUPPORTED_SASL_MECHANISM
    });
    w.array(MECHANISMS, false, |w, m| {
        w.string(m, false);
    });
    Ok((w.buf, ok))
}

/// The password of a SASL/PLAIN message (`authzid NUL authcid NUL password`): the Taba token.
pub fn plain_password(auth_bytes: &[u8]) -> Option<String> {
    let mut parts = auth_bytes.split(|b| *b == 0);
    let _authzid = parts.next()?;
    let _authcid = parts.next()?;
    let password = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    String::from_utf8(password.to_vec()).ok()
}

/// Who a SASL exchange authenticated, and the token it presented.
pub type Authenticated = (Principal, String);

/// `SaslAuthenticate` v0 and v1: the response, and who authenticated (`None` when the token is not valid). `verify`
/// says who a token is.
pub fn sasl_authenticate(
    version: i16,
    body: &[u8],
    verify: impl Fn(&str) -> Option<Principal>,
) -> Result<(Vec<u8>, Option<Authenticated>)> {
    let auth_bytes = Reader::new(body).bytes(false)?;
    let found = plain_password(auth_bytes)
        .and_then(|token| verify(&token).map(|principal| (principal, token)));
    let mut w = Writer::new();
    match &found {
        Some(_) => w.i16(error::NONE).nullable_string(None, false),
        None => w.i16(error::SASL_AUTHENTICATION_FAILED).nullable_string(
            Some("Invalid token (the SASL/PLAIN password is a Taba token)."),
            false,
        ),
    };
    w.bytes(&[], false);
    if version >= 1 {
        w.i64(0);
    }
    Ok((w.buf, found))
}
