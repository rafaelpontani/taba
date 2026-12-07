---
title: Configure
summary: Where the configuration of a node lives (file, environment variables, the chart's config), the keys almost everyone sets, and short recipes - tokens, the S3 backup, the SQS/SNS, AMQP and Kafka gateways and OTLP metrics.
type: guide
status: stable
verified-on: 2026-12-07 @ feed895
sources: [crates/taba-node/src/config/params/mod.rs, crates/taba-node/src/config/mod.rs, deploy/helm/taba/values.yaml]
---

# Configure

A node works with no configuration at all: every key has a default. This page shows where to set what you change and the keys almost everyone sets; the complete table, with every default and every startup check, is [22-configuration.md](22-configuration.md).

## Where the configuration lives

The same keys, in three places. The highest wins: **environment variable** → **file** → **default**.

| Where | How | Good for |
|---|---|---|
| `taba.yml` file | Each dot of the key is a level (`cluster.entry-address` → `cluster:` / `entry-address:`). Path: `--config <file>` or `TABA_CONFIG_FILE`; default `/etc/taba/taba.yml` | The whole configuration, versioned |
| Environment variable | `TABA_` + the key in uppercase, `.` and `-` become `_` (`cluster.entry-address` → `TABA_CLUSTER_ENTRY_ADDRESS`) | What changes per environment, and secrets |
| Helm chart | Under `config` in the values (`config.message.max-bytes`), written to the node's `taba.yml` | Kubernetes ([34-helm-chart.md](34-helm-chart.md#node-configuration-config)) |

```yaml
# taba.yml
cluster:
  entry-address: taba-lb.internal:8081
message:
  max-bytes: 1MB
retention:
  ttl:
    default: 7d
```

```bash
TABA_CLUSTER_ENTRY_ADDRESS=taba-lb.internal:8081 TABA_MESSAGE_MAX_BYTES=1MB TABA_RETENTION_TTL_DEFAULT=7d taba
```

Every duration takes a unit (`30s`, `7d`; a bare `60` is refused) and sizes use `KB`, `MB`, `GB`. A key that does not exist in the file **stops the start**, with its name in the message, so a typo never goes unnoticed.

## The keys almost everyone sets

| Key | Default | What for |
|---|---|---|
| `api.port`, `operations.port`, `cluster.port` | `8080`, `9090`, `8081` | The client API, the operations API (health, metrics) and the channel between nodes |
| `storage.dir` | `/var/lib/taba` | The node's disk |
| `memory.limit` | none | Above it, messages wait on disk instead of memory |
| `replication.factor` | `3` | Copies of each message; `1` is the development profile |
| `cluster.entry-address` | none | The address any node of the cluster answers on (a load balancer on the cluster port) |
| `message.max-bytes` | `5MB` | The largest body |
| `delivery.visibility-timeout.default` | `120s` | How long a consumed message stays hidden before it comes back |
| `retention.ttl.default`, `retention.max-deliveries.default` | `14d`, `10` | How long a message lives, and how many deliveries before the dead-letter queue |
| `drain.timeout` | `25s` | How long a stopping node has to hand its messages over |

Topics can override the retention, the deliveries and the body size one by one ([09-topics.md](09-topics.md)).

## Recipes

### Tokens

Authentication turns on by itself when the node has a root token (`auth.enabled: auto`): the cluster created by `taba init`, Compose and the chart all have one. The root token creates `admin` tokens, and those create the applications' tokens, each with its permissions and its name prefixes ([14-security.md](14-security.md#token-authentication-client-api)):

```bash
taba-cli token create --name orders-app --permission publish,consume --prefix orders- --token-only
```

### The S3 backup

Continuous backup of every message and definition to a bucket (AWS S3, SeaweedFS, MinIO, Ceph...). It is what makes stopping the whole cluster, or running without a permanent disk, safe ([33-s3-backup.md](33-s3-backup.md#configuration)):

```yaml
backup:
  s3:
    bucket: taba-backup
    region: us-east-1
```

On AWS the credentials come from the default chain (variables, profile, role). With SeaweedFS, MinIO or another compatible S3, add `backup.s3.endpoint`, `access-key` and `secret-key`. The S3 must honor conditional writes (Garage does not). On Kubernetes, `backup.s3.*` in the chart ([34-helm-chart.md](34-helm-chart.md#s3-backup-doc-33)).

### Applications written for SQS, SNS, RabbitMQ or Kafka

The gateways serve the AWS SDKs (SQS and SNS, port 9324), the RabbitMQ clients (AMQP 0-9-1, port 5672) and the Kafka clients (port 9092, over [stream topics](53-streams.md)) on the same messages ([39-gateway.md](39-gateway.md)):

```bash
TABA_GATEWAY_SQS_ENABLED=true TABA_GATEWAY_SNS_ENABLED=true TABA_GATEWAY_AMQP_ENABLED=true taba
```

The Kafka gateway also needs the address the clients reach (the load balancer in front of the nodes), because every node gives it as the one broker; the client authenticates with SASL/PLAIN and a Taba token ([39-gateway.md](39-gateway.md#kafka)):

```bash
TABA_GATEWAY_KAFKA_ENABLED=true TABA_GATEWAY_KAFKA_ADVERTISED_ADDRESS=taba.example.com:9092 taba
```

The tutorial [From SQS and RabbitMQ](52-tutorial-from-sqs-and-rabbitmq.md) shows the change on the application's side.

### Metrics

Prometheus reads `GET /metrics` on the operations port; OTLP (metrics, traces and logs) turns on with the standard variables ([13-observability.md](13-observability.md)):

```bash
OTEL_EXPORTER_OTLP_ENDPOINT=http://collector:4317 taba
```

## Sources and evidence

- `crates/taba-node/src/config/params/mod.rs` is the table of keys and defaults; `crates/taba-node/src/config/mod.rs` reads the file and the variables and refuses unknown keys. A test checks that every key of the table is read.
- The chart writes `config` to the node's `taba.yml` (`deploy/helm/taba/values.yaml`, [34-helm-chart.md](34-helm-chart.md)).
