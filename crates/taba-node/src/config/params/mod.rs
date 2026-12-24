//! The parameter table: key, environment variable and default (doc 10).
//!
//! It is the single source of accepted keys. A key that is not here is refused in the
//! `.yml` file (a typo does not pass silently), and `Config` only reads
//! keys from here. A `None` default means "no value": either it is optional, or the value is
//! derived from another parameter, or it is still **To be defined** in `10-configuracao.md`.

pub struct Param {
    pub key: &'static str,
    pub default: Option<&'static str>,
}

const fn p(key: &'static str, default: Option<&'static str>) -> Param {
    Param { key, default }
}

/// Keys that no longer exist: a file or an environment that still sets them keeps starting, with a warning, so an
/// upgrade does not break a working configuration. The development mode went away (doc 07, section 8), and three keys
/// never had an effect: the streams between nodes are read whole, one page at a time, bounded by
/// `cluster.sync.stream.max-items` and `.max-bytes` and by the call's timeout, and `/stats/topics` has no cache.
pub const REMOVED: &[&str] = &[
    "mode",
    "development.resume-on-start",
    "cluster.sync.stream.max-line-bytes",
    "cluster.sync.stream.idle-timeout",
    "stats.topics.cache-ttl",
];

/// The removed keys that never had an effect (see [`REMOVED`]).
pub const NEVER_USED: &[&str] = &[
    "cluster.sync.stream.max-line-bytes",
    "cluster.sync.stream.idle-timeout",
    "stats.topics.cache-ttl",
];

/// The environment variable of a key: `TABA_` prefix, uppercase, `.` and `-` become `_`.
pub fn env_name(key: &str) -> String {
    format!("TABA_{}", key.to_ascii_uppercase().replace(['.', '-'], "_"))
}

pub fn find(key: &str) -> Option<&'static Param> {
    PARAMS.iter().find(|p| p.key == key)
}

pub static PARAMS: &[Param] = &[
    // Ports (the doc's suggestions apply as defaults: 8080, 8081 and 9090)
    p("api.port", Some("8080")),
    p("api.pagination.default-limit", Some("100")),
    p("api.pagination.max-limit", Some("1000")),
    p("api.batch.max-messages", Some("1000")),
    p("api.batch.max-bytes", Some("16MB")),
    p("cluster.port", Some("8081")),
    p("operations.port", Some("9090")),
    // Cluster port security
    p("secrets.dir", Some("/etc/taba/secrets")),
    p("cluster.tls.enabled", Some("true")), // `false` only with replication.factor=1
    p("cluster.tls.dir", None),             // derivado: <secrets.dir>/tls
    p("cluster.tls.reload-interval", Some("60s")),
    p("cluster.tls.expiry-warning", Some("30d")),
    // Client API authentication
    p("auth.enabled", Some("auto")),
    p("auth.root-token", None),
    p("auth.root-token-file", None), // derivado: <secrets.dir>/root-token
    p("auth.dev-token", None),       // only with replication.factor=1
    p("health.single-node-condition", Some("true")),
    p("auth.reload-interval", Some("60s")),
    // Stop and drain
    p("drain.on-stop", Some("true")),
    p("drain.timeout", Some("25s")),
    // Storage and memory
    p("memory.limit", None),
    p("memory.rate.window", Some("5m")),
    p("memory.topic.reserve", Some("1000")),
    p("storage.dir", Some("/var/lib/taba")),
    p("storage.db.synchronous", Some("NORMAL")),
    p("storage.body.inline-max", Some("256B")),
    p("storage.excluded.max-size", Some("100MB")),
    p("storage.excluded.max-age", Some("24h")),
    // Messages
    p("message.max-bytes", Some("5MB")),
    p("message.hard-limit", None),
    // Writing and durability
    p("replication.factor", Some("3")),
    p("write.quorum", None), // derivado: floor(replication.factor / 2) + 1
    p("write.retry.attempts", Some("3")),
    p("write.retry.backoff", Some("200ms")),
    p("write.pending.ttl", Some("30s")),
    p("write.commit.timeout", Some("10s")),
    // Cluster
    p("ring.virtual-nodes", Some("128")),
    p("cluster.channel.keepalive.interval", None),
    p("cluster.channel.keepalive.max-topics", None),
    p("cluster.notify.window", Some("100ms")),
    p("cluster.notify.wait", None),
    p("cluster.channel.reconnect.retries", None),
    p("cluster.channel.reconnect.backoff", None),
    p("cluster.channel.queue.max-size", None),
    p("cluster.channel.queue.max-age", None),
    p("cluster.vote.quorum-percent", Some("51")),
    p("cluster.vote.min-voters", Some("2")),
    p("cluster.batch.max-items", Some("1000")),
    p("cluster.batch.max-bytes", Some("8MB")),
    p("cluster.freezing.duration", None),
    p("cluster.entry-address", None),
    p("cluster.advertise-addresses", None),
    p("cluster.outgoing.bind-advertised", Some("true")),
    p("cluster.first-node", Some("false")),
    p("cluster.restore.grace", Some("5m")),
    p("cluster.restore.strict", Some("false")),
    p("cluster.restore.clock-slack", Some("5s")),
    p("cluster.restore.probe.timeout", Some("2h")),
    p("cluster.restore.probe.interval", Some("10s")),
    p("cluster.restore.cold-start.wait", Some("15s")),
    p("cluster.bootstrap.retry.interval", Some("5s")),
    p("cluster.bootstrap.retry.max-attempts", Some("0")),
    p("cluster.message-loss.ttl", None),
    p("cluster.recovery.timeout", None),
    p("cluster.reunion.interval", None),
    p("cluster.sync.stream.max-items", None),
    p("cluster.sync.stream.max-bytes", None),
    p("cluster.sync.range.size", None),
    p("cluster.sync.log.max-bytes", None),
    p("cluster.sync.timeout", None),
    // Message delivery
    p("delivery.visibility-timeout.default", Some("120s")),
    p("delivery.visibility-timeout.max", None),
    p("delivery.ready-list.size", Some("1000")),
    p("delivery.invisible-list.size", None),
    p("delivery.invisible.reload-threshold", None),
    p("delivery.max-messages.default", Some("10")),
    p("delivery.max-messages.max", None),
    p("delivery.get.max-attempts", None),
    p("delivery.fair.ready-weight", Some("0.1")),
    p("delivery.fair.max-groups", Some("100000")),
    p("delivery.fair.normal-every", Some("10")),
    p("delivery.take.max-attempts", None),
    // Retention and dead-letter
    p("retention.ttl.default", Some("14d")),
    p("retention.max-deliveries.default", Some("10")),
    p("topics.dead-letter.suffix", Some("-dead-letter")),
    p("retention.sweep.interval", Some("60s")),
    // Filas FIFO
    p("fifo.dedup.window", Some("300s")),
    p("fifo.dedup.index.max-entries", Some("1000000")),
    p("fifo.forward.max-attempts", None),
    // Volatile topics and distributors
    p("topics.volatile.idle-timeout.default", Some("600s")),
    p("topics.volatile.idle-check.retry-interval", None),
    p("topics.distributor.max-targets", None),
    p("topics.volatile.max-count", None),
    p("topics.volatile.takeover.jitter", None),
    // Observability (the OTEL_* variables do not go through here: they belong to the SDK)
    p("telemetry.prometheus.enabled", Some("true")),
    p("operations.allowed-ips", None),
    p("telemetry.topics.mode", Some("off")),
    p("telemetry.topics.group-by-tags", None),
    p("telemetry.topics.max-topics", None),
    p("telemetry.logs.level", None),
    p("telemetry.logs.format", Some("text")),
    p("telemetry.logs.events", Some("false")),
    p("stats.topics.top-groups", Some("10")),
    p("stats.topics.backlog.depth", Some("10000")),
    p("stats.topics.backlog.age", Some("15m")),
    p("stats.topics.noisy-group-share", Some("50")),
    p("stats.topics.group-stalled-deliveries", Some("5")),
    p("stats.topics.stalled-after", Some("5m")),
    p("stats.topics.idle-after", Some("1h")),
    p("stats.disk.free-min", Some("1GB")),
    // Rate limits
    p("ratelimit.publish.rps", None),
    p("ratelimit.consume.rps", None),
    p("ratelimit.admin.rps", None),
    p("ratelimit.ops.rps", None),
    p("ratelimit.burst", None),
    p("client-ip.headers.enabled", Some("true")),
    p("client-ip.headers", Some("X-Forwarded-For")),
    p("client-ip.trusted-proxies", None),
    // Optional S3 backup (doc 23, "S3 backup"): without `backup.s3.bucket` the feature is off
    p("backup.s3.bucket", None),
    p("backup.s3.region", None),
    p("backup.s3.endpoint", None),
    p("backup.s3.prefix", Some("taba")),
    p("backup.s3.access-key", None),
    p("backup.s3.secret-key", None),
    p("backup.s3.path-style", None), // derived: `true` when there is `backup.s3.endpoint`
    p("backup.delay", Some("60s")),
    p("backup.meta.interval", Some("60s")),
    p("backup.segment.max-bytes", Some("8MB")),
    p("backup.segment.max-messages", Some("5000")),
    p("backup.segment.max-age", Some("60s")),
    p("backup.heartbeat.interval", Some("15s")),
    p("backup.dead-after", Some("60s")),
    p("backup.drain.timeout", Some("30s")),
    p("backup.disk.evict-above", Some("85")),
    p("backup.disk.evict-to", Some("70")),
    p("backup.disk.pause-at", Some("90")),
    p("backup.reconcile.interval", Some("60s")),
    p("backup.restore.lock-ttl", Some("60s")),
    // Gateway for the AWS SDKs (doc 39): one port per protocol, each off by default
    p("gateway.sqs.enabled", Some("false")),
    p("gateway.sqs.public-url", None),
    p("gateway.sns.enabled", Some("false")),
    p("gateway.aws.port", Some("9324")),
    p("gateway.aws.credentials-file", None),
    // Streams (doc 53)
    p("stream.partitions.default", Some("1")),
    p("stream.segment.max-bytes", Some("256MB")),
    p("stream.segment.max-age", Some("7d")),
    p("stream.index.interval-bytes", Some("4KB")),
    p("stream.retention.interval", Some("5m")),
    p("stream.flush.interval", None),
    p("stream.fetch.max-bytes", Some("1MB")),
    p("stream.fetch.wait", Some("500ms")),
    p("stream.replica.lag-max", Some("30s")),
    p("stream.lease.timeout", Some("30s")),
    p("stream.commit.interval", Some("1s")),
    p("stream.group.retention", Some("7d")),
    p("stream.compaction.interval", Some("5m")),
    p("stream.compaction.tombstone-retention", Some("24h")),
    // Transactions (doc 55)
    p("transactions.max-operations", Some("1000")),
    p("transactions.max-bytes", Some("5MB")),
    p("transactions.timeout.default", Some("60s")),
    p("transactions.timeout.max", Some("15m")),
    p("transactions.retention", Some("1h")),
    p("transactions.producer-id.expiration", Some("24h")),
    p("transactions.transactional-id.expiration", Some("7d")),
    p("gateway.amqp.enabled", Some("false")),
    p("gateway.amqp.port", Some("5672")),
    p("gateway.amqp.tls-port", Some("5671")),
    p("gateway.amqp.tls.cert-file", None),
    p("gateway.amqp.tls.key-file", None),
    p("gateway.amqp.max-connections", Some("10000")),
    p("gateway.amqp.accept-rate", Some("200")),
    p("gateway.amqp.frame-max", Some("131072")),
    p("gateway.amqp.heartbeat", Some("60s")),
    p("gateway.amqp.prefetch-max", Some("1000")),
    p("gateway.amqp.max-inflight", Some("10000")),
    p("gateway.amqp.consumer-timeout", Some("30m")),
    p("gateway.kafka.enabled", Some("false")),
    p("gateway.kafka.port", Some("9092")),
    p("gateway.kafka.advertised-address", None),
    p("gateway.kafka.tls-port", Some("9093")),
    p("gateway.kafka.tls.advertised-address", None),
    p("gateway.kafka.tls.cert-file", None),
    p("gateway.kafka.tls.key-file", None),
    p("gateway.kafka.max-connections", Some("10000")),
    p("gateway.kafka.accept-rate", Some("200")),
    p("gateway.kafka.max-request-bytes", Some("100MB")),
    p("gateway.kafka.max-inflight", Some("16")),
    p("gateway.kafka.auto-create-topics", Some("false")),
];

#[cfg(test)]
mod tests;
