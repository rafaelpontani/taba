---
title: Observability
summary: How to monitor Taba — OpenTelemetry (OTLP) and Prometheus, node and topic metrics, cluster and topic conditions, health checks, traces, logs and events.
type: reference
status: stable
verified-on: 2026-12-31
sources: [crates/taba-node/src/telemetry, crates/taba-node/src/http/metrics, crates/taba-node/src/http/topic_stats, crates/taba-node/src/http/operations.rs, crates/taba-node/src/cluster/health, crates/taba-node/src/config/otlp.rs]
---

# Observability

> Read first: [04-architecture.md](04-architecture.md). The parameters cited are in [22-configuration.md](22-configuration.md); what to do about each condition, in [23-operations.md](23-operations.md).

## Overview

Taba telemetry is **OpenTelemetry** (metrics, traces and logs). There are two outputs for machines and one reading for people:

| Output | Model | Content | Typical use |
|---|---|---|---|
| **OTLP** | *push*: each node sends what is its own | Metrics, traces and logs | OpenTelemetry Collector or any OTLP backend (Prometheus accepts OTLP) |
| **`GET /metrics`** | *pull*, **this node only** | Metrics only | Prometheus and compatibles, or the Collector with the `prometheus` receiver |
| **`GET /health/cluster`**, **`/metrics/topics/*`** | on demand, JSON | State, conditions and topic metrics | Operator and scripts, diagnosis without a backend |

OTLP and `/metrics` come from the **same instruments**: the metrics are the same, only the names change in the Prometheus format.

**No node queries another to build a metric.** Each node reports its own work and its own view of the cluster; the cluster total is computed by the backend (PromQL or the Collector). There is no central target list or aggregation in the server. (The exception is the JSON of `/health/cluster` and `/metrics/topics`, which query the nodes on demand.)

![Telemetry paths](../diagrams/img/en-US/observability-flow.svg)

Telemetry has **two levels**, treated differently:

| Level | Cardinality | OTLP and `/metrics` | Query routes |
|---|---|---|---|
| **Node and cluster** | Bounded (nodes, peers, routes) | Always | `/health/cluster` |
| **Topic** | **Unbounded** (topics × tag values) | **Opt-in**, with aggregation and ceiling | `/metrics/topics`, `/metrics/topics/{topic}` |

That is why topic metrics live on their own, paginated routes: the telemetry cost must not grow with the number of topics.

## Conventions (OpenTelemetry)

| Rule | How Taba complies |
|---|---|
| Own namespace | What belongs to Taba starts with `taba.` |
| Semantic convention when one exists | `http.server.*`, `process.*`, `messaging.*`. Only what has no standard name is `taba.*` |
| `taba.cluster.*` | The **cluster view** (members, quorum, channels, voting): each node reports its own; in the backend use `max`/`min`, **not** `sum`. The other `taba.*` are node work and **add up** |
| Units (UCUM) | No unit in the name: `s`, `By`, and counts in braces (`{message}`, `{flag}`). `1` only for ratios |
| Instruments | `updowncounter`: goes up and down and adds across nodes; `gauge`: does not add (limit, age, state); `counter`: only grows; `histogram`: distribution |
| Resource | `service.name=taba`, `service.namespace` (cluster name), `service.instance.id` (node ID, new at each start), `service.version`, `deployment.environment.name` |
| Attributes | Bounded cardinality: `http.route` is always the **template** (`/topics/{topic}/messages`), never the path; the **message ID is never a metric attribute** (only of traces and logs) |

## How to connect a collector

Point the node at the OTLP endpoint with the **standard `OTEL_*` variables**. Without `OTEL_EXPORTER_OTLP_ENDPOINT`, OTLP is **off**.

| Variable | What for |
|---|---|
| `OTEL_EXPORTER_OTLP_ENDPOINT` | Collector address (e.g. `http://collector:4317`) |
| `OTEL_EXPORTER_OTLP_PROTOCOL` | `grpc` (default) or `http/protobuf` |
| `OTEL_EXPORTER_OTLP_HEADERS`, `OTEL_EXPORTER_OTLP_CERTIFICATE`… | Authentication and TLS of the backend |
| `OTEL_METRIC_EXPORT_INTERVAL` | Metric send interval, in ms (default 60000) |
| `OTEL_TRACES_SAMPLER`, `OTEL_TRACES_SAMPLER_ARG` | Trace sampling (default `parentbased_traceidratio`, fraction **0.1**, D117) |
| `OTEL_RESOURCE_ATTRIBUTES` | `service.namespace=<cluster>,deployment.environment.name=<environment>` |

**Three ways to use it**, from the simplest to the most manual:

1. **Collector (recommended).** Each node pushes by OTLP; the Collector receives and forwards:

   ```yaml
   receivers:
     otlp:
       protocols: { grpc: {}, http: {} }
   processors:
     batch: {}
   exporters:
     otlphttp: { endpoint: https://backend.example }
   service:
     pipelines:
       metrics: { receivers: [otlp], processors: [batch], exporters: [otlphttp] }
       traces:  { receivers: [otlp], processors: [batch], exporters: [otlphttp] }
       logs:    { receivers: [otlp], processors: [batch], exporters: [otlphttp] }
   ```

2. **Prometheus directly**: receives OTLP (`--web.enable-otlp-receiver`) or scrapes `GET /metrics` of each node.
3. **Only `/health/cluster`**: with nothing installed, the JSON is enough for diagnosis.

> **Limits of the OTLP export (PRB-050):** the node reads only the essentials of the `OTEL_*` variables: the deadline of each send is fixed (10 s) and the per-signal variables (`OTEL_EXPORTER_OTLP_METRICS_ENDPOINT` etc.) may not be read. **OTLP metrics are assembled by hand** (with `opentelemetry-proto`), because the SDK does not accept aggregated data from outside.

## Node metrics

Exported by **each node**, always, through OTLP and on `GET /metrics`. The list below is generated from the code registry (`telemetry/metrics/defs.rs`): it is what the node **actually** registers (90 metrics). Usual attributes: `http.route`, `http.request.method`, `http.response.status_code`, `server.port` (which of the three ports) and the `taba.*` ones (`taba.phase`, `taba.outcome`, `taba.peer`…). The descriptions are the ones in the code, translated here.


#### `process.*`

| Metric | Type | Unit | Description |
|---|---|---|---|
| `process.uptime` | gauge | `s` | Time since the process started. |
| `process.cpu.utilization` | gauge | `1` | CPU use of the process, from 0 to 1 of the total cores, since the previous reading. |
| `process.memory.usage` | updowncounter | `By` | Resident memory of the process. |
| `process.thread.count` | updowncounter | `{thread}` | Operating-system threads of the process. |
| `process.open_file_descriptor.count` | updowncounter | `{file}` | Open file descriptors. |

#### `taba.node.*`

| Metric | Type | Unit | Description |
|---|---|---|---|
| `taba.node.connections` | updowncounter | `{connection}` | Open HTTP connections, per port. |
| `taba.node.state` | gauge | `{flag}` | 1 on the current state of the node. |
| `taba.node.drain.state` | gauge | `{flag}` | 1 on the drain state of the node. |
| `taba.node.drain.pending` | updowncounter | `{message}` | Messages still in memory (reaches 0 when the node is drained). |

#### Streams

Only on the node that leads each partition of a stream ([53-streams.md](53-streams.md)), labelled by `messaging.destination.name` and `messaging.destination.partition.id`; the lag also by `messaging.consumer.group.name`.

| Metric | Type | Unit | Description |
|---|---|---|---|
| `taba.stream.partition.end` | gauge | `{offset}` | The offset the next record of the partition gets (its log end). |
| `taba.stream.partition.committed` | gauge | `{offset}` | The confirmed end of the partition: what the quorum has and the consumers read. |
| `taba.stream.group.lag` | gauge | `{record}` | Records of the partition the consumer group has not confirmed yet. |

#### Gateways

The gateways of the node ([39-gateway.md](39-gateway.md)), labelled by `protocol` (`sqs`, `sns`, `amqp`, `kafka`). A protocol that is off stays at its zeros; the counters are **per node** (a client on node A does not show on node B).

| Metric | Type | Unit | Description |
|---|---|---|---|
| `taba.gateway.connections` | gauge | `{connection}` | Connections of the gateway open right now, by protocol. |
| `taba.gateway.connections.opened` | counter | `{connection}` | Connections the gateway accepted and served, by protocol. |
| `taba.gateway.connections.closed` | counter | `{connection}` | Connections of the gateway that ended, by protocol. |
| `taba.gateway.connections.refused` | counter | `{connection}` | Connections the gateway refused at a limit (`max-connections` or `accept-rate`), by protocol. |
| `taba.gateway.requests` | counter | `{call}` | Calls the gateway made to the client API, by protocol. |
| `taba.gateway.errors` | counter | `{call}` | Calls of the gateway that ended in a failure, by protocol. |

#### `taba.storage.*`

| Metric | Type | Unit | Description |
|---|---|---|---|
| `taba.storage.memory.usage` | updowncounter | `By` | Memory occupied by message bodies. |
| `taba.storage.memory.limit` | gauge | `By` | Message memory limit (memory.limit). |
| `taba.storage.memory.messages` | updowncounter | `{message}` | Messages kept in memory. |
| `taba.storage.disk.messages` | updowncounter | `{message}` | Messages on disk. |
| `taba.storage.disk.free` | gauge | `By` | Free space on the storage.dir volume. |
| `taba.storage.overflow` | counter | `{message}` | Messages that went from memory to disk for lack of space. |
| `taba.storage.reads` | counter | `{read}` | Message reads, by where they were served (memory or disk). |
| `taba.storage.disk.errors` | counter | `{error}` | Disk input and output failures. |

#### `http.*`

| Metric | Type | Unit | Description |
|---|---|---|---|
| `http.server.request.duration` | histogram | `s` | Latency of the received requests; the count is the total of requests. |
| `http.server.active_requests` | updowncounter | `{request}` | Requests in progress. |
| `http.server.request.body.size` | histogram | `By` | Size of the request body (when the size is known). |
| `http.server.response.body.size` | histogram | `By` | Size of the response body (when the size is known). |

#### `taba.ratelimit.*`

| Metric | Type | Unit | Description |
|---|---|---|---|
| `taba.ratelimit.rejected` | counter | `{request}` | Requests refused with 429. |

#### `taba.auth.*`

| Metric | Type | Unit | Description |
|---|---|---|---|
| `taba.auth.requests` | counter | `{request}` | Token authentication: accepted, refused with 401 and refused with 403. |
| `taba.auth.tokens` | gauge | `{token}` | Access tokens that this node knows. |

#### `taba.delivery.*`

| Metric | Type | Unit | Description |
|---|---|---|---|
| `taba.delivery.ready` | updowncounter | `{message}` | Messages ready for delivery on this node (all topics). |
| `taba.delivery.fair.wait` | histogram | `s` | Time between publication and first delivery, per group band. |
| `taba.delivery.redeliveries` | counter | `{message}` | Deliveries of messages already delivered before. |
| `taba.delivery.dead_lettered` | counter | `{message}` | Messages sent to the dead-letter for reaching maxDeliveries. |
| `taba.delivery.longpoll.waiting` | updowncounter | `{request}` | Long polling calls waiting on this node. |
| `taba.delivery.longpoll.outcome` | counter | `{request}` | How the long polling calls ended. |
| `taba.delivery.take` | counter | `{request}` | Delivery requests to another owner (take), sent and received. |

#### `taba.retention.*`

| Metric | Type | Unit | Description |
|---|---|---|---|
| `taba.retention.expired` | counter | `{message}` | Messages discarded by ttl. |

#### `taba.fifo.*`

| Metric | Type | Unit | Description |
|---|---|---|---|
| `taba.fifo.deduplicated` | counter | `{message}` | FIFO queue publications discarded by deduplication. |
| `taba.fifo.groups.busy` | updowncounter | `{group}` | FIFO queue groups with a message in flight on this node. |
| `taba.fifo.forward` | counter | `{request}` | FIFO publications forwarded to the group's primary. |

#### `taba.cluster.*`

| Metric | Type | Unit | Description |
|---|---|---|---|
| `taba.cluster.members` | gauge | `{node}` | Members in this node's table, per state. |
| `taba.cluster.members.version` | gauge | `{version}` | Version (epoch) of the member table; divergence between nodes indicates incomplete propagation. |
| `taba.cluster.membership.changes` | counter | `{change}` | Node registrations and deregistrations, per phase. |
| `taba.cluster.bootstrap.failures` | counter | `{failure}` | Bootstrap failures of this node, per reason. |
| `taba.cluster.channel.notifications` | counter | `{message}` | New-message notices sent and received. |
| `taba.cluster.forwarded` | counter | `{request}` | Client calls forwarded to another node (drain), per result. |
| `taba.cluster.channel.connections` | updowncounter | `{connection}` | Channels open with other nodes (expected: cluster nodes − 1). |
| `taba.cluster.channel.state` | gauge | `{flag}` | 1 if the channel with the peer is connected, 0 if down. |
| `taba.cluster.channel.rtt` | histogram | `s` | Latency of the channel call (heartbeat and frames), per peer. |
| `taba.cluster.channel.reconnects` | counter | `{attempt}` | Channel reconnection attempts and result. |
| `taba.cluster.channel.queue.out` | updowncounter | `{signal}` | Frames in the output queue to the peer. |
| `taba.cluster.channel.queue.in` | updowncounter | `{batch}` | Messages from the peer read from the channel and not yet processed (input queue). |
| `taba.cluster.channel.queue.dropped` | counter | `{signal}` | Frames replaced, discarded by age or by output queue overflow. |
| `taba.cluster.definitions.conflicts` | counter | `{conflict}` | Topic or token definitions received with the same version and content different from what the node has. |
| `taba.cluster.vote` | counter | `{vote}` | Exclusion votes opened or cast and the result; `taba.role="forced"` counts the exclusions forced by the operator (`POST /cluster/nodes/{nodeId}/exclude`). |
| `taba.cluster.freezing` | gauge | `{node}` | Nodes currently in a freezing period. |
| `taba.cluster.tls.expires_in` | gauge | `s` | Time until expiry (notAfter) of the cluster certificate in use. |
| `taba.cluster.quorum.available` | gauge | `{flag}` | 1 if there are enough healthy nodes to vote (cluster.vote.min-voters). |
| `taba.cluster.condition` | gauge | `{flag}` | 1 for each current cluster condition. |
| `taba.cluster.recover` | counter | `{message}` | Messages recovered when a node returns, per direction. |

#### `taba.ring.*`

| Metric | Type | Unit | Description |
|---|---|---|---|
| `taba.ring.virtual_nodes` | gauge | `{vnode}` | Virtual nodes of this node on the ring (ring.virtual-nodes). |
| `taba.ring.blocks` | updowncounter | `{block}` | Blocks the node serves, per role and integrity. |

#### `taba.write.*`

| Metric | Type | Unit | Description |
|---|---|---|---|
| `taba.write.coordinated` | counter | `{message}` | Message operations coordinated by this node (publishing, invisibility, ack, dead-letter), also those it applies alone as the only responsible node ([D191](30-decisions.md)). |
| `taba.transactions` | counter | `{transaction}` | Transactions this node decided as their coordinator, by `taba.outcome` ([55-transactions.md](55-transactions.md)). |
| `taba.write.retries` | counter | `{retry}` | Retries per phase and per destination node. |
| `taba.write.rollbacks` | counter | `{rollback}` | Rollbacks sent for failing to close the quorum (phase 1). |
| `taba.write.commit_timeouts` | counter | `{timeout}` | Times write.commit.timeout ran out without a confirmed commit on a replica. |
| `taba.cluster.batch.items` | histogram | `{item}` | Operations in each batch sent to another node. |
| `taba.cluster.batch.bytes` | histogram | `By` | Size of the bodies in each batch sent to another node (the messages' bodies, not the envelope). |
| `taba.cluster.batch.wait` | histogram | `s` | How long an operation waited in the queue of a node before its batch left. |
| `taba.write.received` | counter | `{message}` | Registers, commits and rollbacks received (an operation the node applies alone has none, [D191](30-decisions.md)). |
| `taba.write.pending` | updowncounter | `{message}` | Pending registers (without commit). |
| `taba.write.pending.expired` | counter | `{message}` | Registers discarded by expiry (without commit or rollback). |

#### `taba.sync.*`

| Metric | Type | Unit | Description |
|---|---|---|---|
| `taba.sync.blocks.active` | updowncounter | `{block}` | Blocks synchronizing now (delivery suspended on those blocks). |
| `taba.sync.duration` | histogram | `s` | Time to make a block healthy. |
| `taba.sync.ids.listed` | counter | `{id}` | IDs consolidated (union) in the source lists. |
| `taba.sync.messages.pulled` | counter | `{message}` | Messages obtained per source node. |
| `taba.sync.bytes` | counter | `By` | Body volume transferred in synchronization. |
| `taba.sync.log.events` | updowncounter | `{event}` | Events in the event database (sync.db) still to process. |
| `taba.sync.log.bytes` | gauge | `By` | Size of the event database on disk. |
| `taba.sync.phase` | gauge | `{flag}` | 1 on the current synchronization phase of the node. |
| `taba.sync.failures` | counter | `{failure}` | Synchronization failures. |

#### `taba.recover.*`

| Metric | Type | Unit | Description |
|---|---|---|---|
| `taba.recover.messages` | counter | `{message}` | Messages sent, applied or ignored by the recovery of the returning node. |

#### `taba.topic.*`

| Metric | Type | Unit | Description |
|---|---|---|---|
| `taba.topic.published` | counter | `{message}` | Messages published to the topic. |
| `taba.topic.consumed` | counter | `{message}` | Messages delivered on GET. |
| `taba.topic.empty_receives` | counter | `{request}` | Consume calls answered without a message ([how to read it](#is-a-worker-listening)). |
| `taba.topic.waiting_consumers` | updowncounter | `{consumer}` | Consumers waiting on this node for a message of the topic. |
| `taba.topic.acked` | counter | `{message}` | Acks of the topic. |
| `taba.topic.visible` | updowncounter | `{message}` | Messages ready for delivery. |
| `taba.topic.invisible` | updowncounter | `{message}` | Messages in processing. |
| `taba.topic.depth` | updowncounter | `{message}` | Messages not yet confirmed. |
| `taba.topic.oldest_timestamp` | gauge | `s` | Unix seconds of the oldest unconfirmed message. |
| `taba.topic.memory_bytes` | updowncounter | `By` | Bytes of the topic in memory. |
| `taba.topic.disk_bytes` | updowncounter | `By` | Bytes of the topic on disk. |
| `taba.topic.condition` | gauge | `{flag}` | 1 for each current topic condition. |


#### Is a worker listening?

Two metrics of the queue answer it, like `NumberOfEmptyReceives` of SQS (D396):

- **`taba.topic.waiting_consumers` is how many workers are listening right now**: each `GET` in long polling is one, and so is each subscription of the AMQP gateway, for as long as it exists. Add the nodes: `sum by (messaging_destination_name) (taba_topic_waiting_consumers)`.
- **`taba.topic.empty_receives` counts the calls that came back with no message**, with or without `waitTime`. While it grows, somebody is asking and the queue has nothing to give. On an idle queue each worker makes one call per `waitTime`, so its rate times the `waitTime` is about the number of workers.

A worker that calls `GET` **does not wait while it processes a message**, so on a busy queue `waiting_consumers` can be 0 with every worker alive: look at the consumption too, as the alert below does. A call whose client went away before the answer, a refused one and a `503` are not empty receives. Streams have neither metric: their workers show in the lag of the group.

The three numbers are also in `GET /stats/topics` (`emptyReceives`, `emptyReceiveRate` and `waitingConsumers`), already added up over the cluster and with no need to turn on `telemetry.topics.mode`.

> **Linux only:** `process.memory.usage`, `process.thread.count`, `process.open_file_descriptor.count` and `process.cpu.utilization` read `/proc` (PRB-026).

### Names in Prometheus

| Rule | Example |
|---|---|
| Dots become `_` | `taba.storage.memory.limit` → `taba_storage_memory_limit_bytes` |
| Unit becomes a suffix | `s` → `_seconds`; `By` → `_bytes`; `1` → `_ratio` |
| Unit in braces disappears | `taba.cluster.quorum.available` → `taba_cluster_quorum_available` |
| Counters gain `_total` | `taba.write.retries` → `taba_write_retries_total` |
| Histograms become `_bucket`/`_sum`/`_count` | `http.server.request.duration` → `http_server_request_duration_seconds_bucket` |
| Resource becomes `job`, `instance`, `target_info` | `service.instance.id` → `instance` |

One target per node: Prometheus keeps one series per node. The total comes from aggregation (`sum(rate(taba_write_coordinated_total[5m]))` adds work; `max(taba_cluster_members)` takes the cluster view). Adding on the server would break the counters.

### Alert examples (PromQL), to be calibrated

| Alert | Expression |
|---|---|
| Node down | `up{job="taba"} == 0` |
| Cluster without quorum | `min(taba_cluster_quorum_available) == 0` |
| Diverging member tables | `max(taba_cluster_members_version) != min(taba_cluster_members_version)` |
| Memory near the limit | `taba_storage_memory_usage_bytes / taba_storage_memory_limit_bytes > 0.9` |
| Write failures | `sum(rate(taba_write_coordinated_total{taba_outcome="failed"}[5m])) > 0` |
| Cluster certificate near expiry | `min(taba_cluster_tls_expires_in_seconds) < 30 * 86400` |
| Queue with no worker | `sum by (messaging_destination_name) (taba_topic_waiting_consumers) == 0 and sum by (messaging_destination_name) (rate(taba_topic_consumed_total[5m]) + rate(taba_topic_empty_receives_total[5m])) == 0` |

## Cluster conditions

`GET /health/cluster` returns a **list of conditions** (not a single state), derived from the signals of each node. It also exists as the `taba.cluster.condition` metric.

| Condition | Severity | When |
|---|---|---|
| `ok` | — | None of the below |
| `member-unreachable` | warning | Channel with some node down or reconnecting, still before the vote |
| `node-frozen` | warning | Node(s) in a freezing period |
| `syncing` | warning | Blocks synchronizing; delivery is suspended on them |
| `under-replicated` | warning | Blocks with fewer healthy replicas than `replication.factor`, but **at or above** `write.quorum` — transient and normal |
| `write-quorum-at-risk` | **critical** | Blocks with healthy replicas **below** `write.quorum`, or with the **primary** down and still in the table: writes may fail until the node is excluded |
| `quorum-lost` | **critical** | Fewer healthy nodes than `cluster.vote.min-voters`: no exclusion takes effect. It is **not** about message durability |
| `membership-divergent` | **critical** | Member tables with **different versions** between nodes |
| `storage-pressure` | warning | Free space of `storage.dir` below `stats.disk.free-min` (default 1 GB; `0` turns it off) |
| `upgrade-stalled` | warning | The upgrade that retires earlier versions stopped on a node that did not finish draining within `drain.timeout` plus 30 s |
| `members-missing` | warning | The time of the probe of the old IPs (`cluster.restore.probe.timeout`) ended and the cluster has fewer active members than the previous life's table. Goes away when the table completes |
| `reduced-profile` | warning | The node runs the one-node profile with something relaxed (`replication.factor=1`, `cluster.tls.enabled=false` or `auth.dev-token`). Informative: it does not bring `/health/ready` down; `health.single-node-condition=false` hides it |
| `previous-life-pending` | warning | The cluster is still being restored from the previous lives (the vote has not closed): the FIFO queues receive and do not deliver. Goes away when the vote closes or the operator forces it |

> **How the node computes it (D102–D104).** *Healthy* is this node plus the peers with a connected channel. `quorum-lost` holds when the healthy ones do not reach `min(cluster.vote.min-voters, members)` (with a single node there is no one to exclude). A replica is *healthy* when the block's owner is `active` in the table and the channel with it is up. `under-replicated` appears when there are more blocks below replication than below the quorum; `syncing` when some block owner is `syncing`. `membership-divergent` compares the table version of each node.

Replication degradation is a property of the **cluster**, not of the topic: since the blocks come from the message ID, the messages of a topic spread over all the blocks.

### State and response of `/health/cluster`

```bash
curl -s localhost:9090/health/cluster
# {"collectedAt":"…","conditions":[],"nodes":[{"nodeId":"…","reachable":true,"status":{
#    "drainState":"active","state":"active","version":"0.1.0",
#    "signals":{"blocksBelowQuorum":0,"blocksBelowReplication":0,"quorumAvailable":true,…},
#    "storage":{"diskFreeBytes":9322598400,"diskMessages":0,"memoryMessages":0,…}}}],
#  "partial":false,"scope":"cluster","summary":{"members":{"active":1},"membersVersion":0,
#  "quorumAvailable":true,"syncingBlocks":0},"worstCondition":"ok"}
```

- **`scope=cluster`** (default): queries **all the nodes** (`GET /cluster/status`) and returns the state of each, a summary and the conditions. A node that does not answer appears with `reachable: false` (*best-effort*).
- **`scope=node`:** only the node that serves, without querying others.
- `worstCondition` is the one of highest severity; `partial` indicates nodes that did not answer.

## Topic metrics

They stay **outside** the default export and are read through dedicated routes ([17-operations-api.md](17-operations-api.md)):

| Route | Description |
|---|---|
| `GET /metrics/topics` | **Paginated** list with the summary metrics of each topic |
| `GET /metrics/topics/{topic}` | Detail of **one** topic, with the largest groups |
| `GET /metrics/topics/{topic}/groups` | One group per line |

Example (a single node):

```bash
curl -s localhost:9090/metrics/topics/pedidos
# {"ackRate":0.0033,"acked":1,"consumed":1,"depth":0,"invisibleMessages":0,"visibleMessages":0,
#  "memoryMessages":0,"diskMessages":0,"published":1,"publishedBytes":15,
#  "publishLatency":{"p50":0.01,"p95":0.01,"p99":0.01},"consumeLatency":{…},
#  "groups":0,"topGroups":[],"noisyShare":0.0,"conditions":[],"worstCondition":"ok",…}
```

### Node view and cluster view

| Value | **Node** view | **Cluster** view |
|---|---|---|
| `visibleMessages`, `invisibleMessages`, `depth` | Only of the messages of which **this node is the primary** | **Sum** of all nodes |
| `oldestMessageAt` | The oldest among those of which this node is primary | **The oldest** among all (a node without messages of the topic does not count; absent, never zero) |

**Only the primary counts**: otherwise the sum would be multiplied by the replication factor. The default is the **cluster** view; `scope=node` gives the node's. A node that does not answer is left out and the result is marked `partial` (the sums become a **floor**). The values are an **approximate snapshot**, not a transactional value. With **a single node**, `scope=cluster` and `scope=node` coincide and the result is never `partial`.

The operations port (`/metrics/topics*`) and the client API (`/stats/topics*`) answer the same: the node that receives asks every member (`GET /cluster/stats/topics`) and joins the numbers as the table of [16-client-api.md](16-client-api.md#consolidated-reads-partial-and-missingnodes) says; the latency percentiles come from the **sum of the nodes' histograms**. The counters (`published`, `consumed`, `acked`) are **per node, since the process started**, so the cluster sum partly restarts when a node restarts. **Limit:** in the **list**, `groups` and `noisyShare` are a **lower bound** (the maximum of the nodes': a group has messages on several nodes, and joining the group lists of every topic would be too heavy, up to `delivery.fair.max-groups` groups per topic); the **detail** of one topic joins the group lists of every node and gives both exactly, with the `noisy-group` condition evaluated on them. With a node of an older version in the cluster (a rolling upgrade), the percentiles go back to the maximum of the nodes'.

### Topic conditions

Also a **list**, with `worstCondition`. The limits come from `stats.topics.*`; **a limit without a value turns off the condition that depends on it**.

| Condition | Severity | When |
|---|---|---|
| `ok` | — | None of the below |
| `idle` | info | No publishing or consumption for `stats.topics.idle-after` |
| `backlog` | warning | `depth` > `stats.topics.backlog.depth` **or** `oldestAge` > `stats.topics.backlog.age` |
| `stalled` | warning | There are messages (`depth > 0`) but **no consumption** for `stats.topics.stalled-after`: consumer stopped or absent |
| `noisy-group` | info | Two or more groups and the largest occupies more than `stats.topics.noisy-group-share` of `depth` (default 50%). In FIFO it indicates the **hot group** |
| `group-stalled` | warning | FIFO only: the head of some group was delivered more than `stats.topics.group-stalled-deliveries` times without an ack |
| `memory-pressure` | info | Most of the topic's messages are on disk (`diskMessages` > `memoryMessages`) |

### Export of topic metrics (OTLP and Prometheus)

Opt-in through `telemetry.topics.mode`, with the **same effect** on OTLP and `/metrics`:

| Mode | Default | What it exports | Cardinality |
|---|---|---|---|
| `off` | ✔ | Nothing per topic | None |
| `by-tags` | | Metrics aggregated **by combination of tags** chosen in `telemetry.topics.group-by-tags`, in the attribute `taba.topic.tag.<key>` | By the tag values |
| `per-topic` | | One series per topic (`messaging.destination.name`), up to `telemetry.topics.max-topics` (1000 if absent); the excess becomes `_other` | By the ceiling |

Metrics exported in these modes: `taba.topic.published`, `consumed`, `acked` (counters), `visible`, `invisible`, `depth`, `memory_bytes`, `disk_bytes` (updowncounters), `oldest_timestamp` (gauge, Unix seconds; no series on a node that has no messages) and the `taba.topic.condition` condition. The SDK still limits the cardinality of any metric and marks the excess with `otel.metric.overflow`.

**Topic tags** are key/value pairs (`POST /topics`, `PATCH`). In **traces and logs** they become `taba.topic.tag.<key>` attributes; in metrics, only in the topic ones according to the mode; **never** in node metrics. They do not affect message behavior.

## Health checks

Light routes for orchestrators and load balancers, **without** fan-out:

| Route | Means | Failure → |
|---|---|---|
| `GET /health/live` | The process is up and answering | Restart the process |
| `GET /health/ready` | The node is **able to receive traffic**: registered, **synchronization finished**, outside bootstrap and return; **in drain it answers `503`** | Take the node out of rotation |

`/health/ready` only answers `200` when the whole synchronization finishes ([07-cluster.md](07-cluster.md)). While synchronizing, the node forwards client calls to another node, but it should still stay out of the load balancer's rotation.

## Access to the operations routes

The operations routes are `/metrics`, `/metrics/topics/*`, `/health/*` and `/node/drain`. They live on the **operations port** (`operations.port`, default 9090, always open) and have **no authentication** there (decisions D63 and D177): whoever installs the node protects the port with the network. One optional restriction on top of it:

| Parameter | Effect |
|---|---|
| `operations.allowed-ips` | List of authorized IPs and CIDR ranges. From outside the list: `403 ops.ip-not-allowed`. Applies to the operations port |

| Configuration | Behavior |
|---|---|
| Default | The operations port answers whoever reaches it: the network is the only protection |
| With `operations.allowed-ips` | Only the listed IPs access the operations port |

**Scraping the metrics: which port, with or without a token.**

| Where the collector runs | Port | Authentication |
|---|---|---|
| Inside the infrastructure (Prometheus, Telegraf, OpenTelemetry Collector) | `operations.port` (9090), `GET /metrics` | **None**: this is the door for collectors |
| Outside, or any place that only reaches the client port | `api.port` (8080), `GET /metrics` | **`Authorization: Bearer <token>`** with **any** valid token (no particular permission) |

The probes `GET /health/live` and `GET /health/ready` need no token on either port, because an orchestrator's probe cannot send one. The other operations routes (`/health/cluster`, `/metrics/topics/*`, `/node/drain`, backup) exist only on the operations port; outside, the client API has their equivalents behind a token (`GET /cluster/status`, `/stats/topics*`, `/nodes/{nodeId}/…`).

- **Production:** use the IP list (Prometheus, load balancer, operators) and keep the operations port out of any public network or ingress: `/metrics` exposes topic names and tags and `/health/cluster` exposes the topology.
- The list must include the **load balancer** that calls `/health/ready` and the **Prometheus or Collector** that scrapes.
- The IP evaluated is the **client IP resolved** by the same rule as the rate limit: the connection's or, with `client-ip.headers.enabled`, the header's (`X-Forwarded-For`), accepted only from `client-ip.trusted-proxies`. **With an empty proxy list, any client forges the header** and bypasses the IP list (PRB-015).
- OTLP sending is an **outgoing** connection and does not go through these restrictions. The `/cluster/*` routes stay on the cluster port and are not affected.
- The node **does not start** if one of the three ports is in use or repeated, or if the list has an invalid entry.
- **D76:** `/health/live` and `/health/ready` stay outside the list, because `kubelet` and the load balancer call them from IPs that are rarely in it.

## Traces

One trace per client operation, with internal spans per step. HTTP spans follow the convention (`{method} {route}`, `http.*`); messaging ones carry `messaging.system=taba`, `messaging.destination.name` (the topic), `messaging.operation.type` (`send`, `receive`, `settle`) and `messaging.message.id`.

| Operation | Trace structure |
|---|---|
| **Publishing** | Root `POST /topics/{topic}/messages` → `taba.write.register` (one per destination node) → `taba.write.commit` → `taba.write.rollback` if the quorum did not close. The root **ends successfully when the quorum confirms the commit**, without waiting for the other replicas |
| **Consumption and ack** | Request root → read from memory or disk |
| **Synchronization** | One trace per block (`taba.sync.block`, `taba.block.id`), with `taba.sync.fetch` per call to a source |
| **Join, leave and voting** | `taba.cluster.join`, `taba.cluster.unregister` and `taba.vote.open` as root, with a span per node queried |

- Context is propagated between nodes by the W3C `traceparent` header: the complete write appears in a single trace even passing through several nodes (D119).
- Attributes: `taba.topic.tag.<key>`, `messaging.message.id` (**high cardinality: only in traces and logs**), `taba.block.id`, `taba.node.id`, `taba.peer.id`, `taba.attempt`. The span that fails carries `otel.status_code=ERROR`.
- The `/health`, `/metrics`, `/node` and `/cluster` routes generate no trace; the channel heartbeat does not either.
- **Tail sampling:** the SDK samples by fraction, at the start. To **always keep** traces with a failure or durability event (error to the client, rollback, commit ceiling, message loss), the node marks those spans with `taba.durability_event=true` and the **Collector** applies `tail_sampling`.

## Logs

**Structured** logs: on `stdout` with `telemetry.logs.format` (`text`, default, `color` or `json`) and, with OTLP, as *log records* with `trace_id` and `span_id`. The level is `telemetry.logs.level` (`trace`, `debug`, `info`, `warn`, `error`; `info` if absent). Per-message logs on the hot path stay at `debug`. `telemetry.logs.events=true` adds the [diagnostic events](#diagnostic-events) whatever the level is.

> The `stdout` log **does not yet carry `trace_id`/`span_id`** (PRB-050); only OTLP does.

The node's spans (request, call to a node, cluster operation) exist for OTLP only: without an attached OTLP pipeline they are not even created, and the `stdout` lines do not carry their fields. The metrics registry is on the path of every request: an existing series is updated under read locks and atomics, and only a series seen for the first time takes the write lock.

| Event | Level |
|---|---|
| Message register/commit failure (per attempt) | `warn` |
| Write aborted with rollback (quorum did not close) | `error` |
| Pending register expired; commit ceiling exhausted on a replica | `warn` |
| Channel dropped/reconnected/exhausted; vote opened, cast and result | `warn` / `info` |
| Node registered, deregistered, rejected (freezing) | `info` |
| Token created, changed or revoked (with `id`, **never** the secret) | `info` |
| `401`/`403` (with the token `id`, if any; sampled at volume) | `warn` / `debug` |
| Drain started, finished, canceled, node returning as new | `info` |
| Drain that exceeded `drain.timeout` or had an I/O error | `error` |
| Start with the previous life's disk: set aside and restoration | `info` / `warn` |
| Bootstrap failure | `error` |
| Start and end of block synchronization | `info` |
| **Message loss** (ID, block, nodes queried) | `error` |
| Node return and recovered messages | `info` |
| Overflow summary (`taba.storage.overflow`, every 60 s, only if there was one; D118) | `info` |
| Disk I/O error | `error` |

## Events

Point-in-time events (**not** health conditions), emitted as *log records* with `event.name`. They always carry the topic in `messaging.destination.name`.

| `event.name` | When | Level |
|---|---|---|
| `taba.distributor.no_target` | Publishing to a distributor with no queue matching | `info` |
| `taba.distributor.partial` | At least one copy on a distributor failed | `warn` |
| `taba.volatile.deleted` | Volatile queue deleted for idleness | `info` |
| `taba.volatile.check_blocked` | The manager did not complete the final check: some node did not answer | `warn` |
| `taba.message.dead_lettered` | Message sent to the dead-letter on reaching `maxDeliveries` | `warn` |
| `taba.message.deduplicated` | FIFO publication discarded by deduplication (at volume, use `taba.fifo.deduplicated`) | `debug` |
| `taba.message.expired` | Message discarded by `ttl` (at volume, use `taba.retention.expired`) | `info` |
| `taba.message.lost` | **Message loss** in synchronization. There is no metric or health condition: whoever wants to alert uses the event in the log backend | `error` |
| `taba.message.recovered` | Message returned by a node that came back | `info` |
| `taba.message.restored_from_backup` | In synchronization, no live node had the message and it was read back from the S3 backup | `warn` |

The system **does not send notifications on its own**: alerts belong to the backend.

## Diagnostic events

Records that say when a node **decided or finished** something (a vote closed, a sweep ended, a request started waiting). They have two readers: the operator investigating a problem in production and the tests, which wait for them instead of sleeping ([25-testing.md](25-testing.md#waiting-for-a-signal-not-for-a-time)).

- Level `debug`, target `taba::event`. `telemetry.logs.events=true` turns them on (on `stdout` and in OTLP) without the rest of the `debug` lines, whatever `telemetry.logs.level` is.
- `event.name` in the form `taba.<area>.<event>`, in English. The names are a contract: the tests cite them, and `tests/events.rs` fails if a test waits for a name the node does not emit or that is missing from this page.
- Every one carries `node`, the id of the node that emitted it: several nodes share a process in the tests and a log backend in production.
- Only the fields mean something; the text of the message may change.

An event enters the table below together with the test that waits for it; none is created in advance.

| `event.name` | When | Fields |
|---|---|---|
| `taba.backup.disk_pause` | The memory-to-disk pass (drain, flush) stopped before writing: the disk is at `backup.disk.pause-at` or more, and it waits for the eviction to free space | `node`, `usage` |
| `taba.backup.exclusion_held` | An exclusion vote waits: the candidate does not answer, but its heartbeat in S3 is fresh (alive in another partition?) | `node`, `candidate` |
| `taba.backup.exclusion_released` | The exclusion that waited goes on: the candidate's heartbeat in S3 expired, or S3 does not answer | `node`, `candidate`, `liveness` (`dead`, `unknown`) |
| `taba.backup.segment_sent` | The node sent (or tried to send) a segment of messages to S3 | `node`, `messaging.destination.name`, `messages`, `outcome` (`ok`, `failed`) |
| `taba.backup.stream_segment_sent` | The primary of a stream partition sent a piece of its log to S3 | `node`, `messaging.destination.name`, `messaging.destination.partition.id`, `last` |
| `taba.backup.stream_segments_evicted` | An eviction pass on a full disk took stream segments the bucket has off the disk | `node`, `bytes` |
| `taba.bootstrap.retry` | An attempt to join the cluster failed and the node tries again after `cluster.bootstrap.retry.interval` (the cause is in the `bootstrap failure` error line of the same attempt) | `node`, `attempt`, `reason` (`list`, `join`, `sync`, `phase2`, `excluded`, `config`), `elapsed_ms` (since the first attempt) |
| `taba.dead_letter.move_ended` | The owner's move of a message to the dead-letter ended: `moved`, or `failed` (another operation holds it, a node did not confirm: it is tried again later) | `node`, `messaging.destination.name`, `message.id`, `outcome` |
| `taba.drain.leaving` | The drain has all the memory on disk (and sent to S3, with a backup) and the node asks to leave the cluster; the leave may still wait for another member change | `node` |
| `taba.gateway.connection.closed` | A connection of a long-lived gateway (AMQP) ended: closed by the client, by an error, by the drain or by the server | `node`, `protocol`, `peer` |
| `taba.gateway.connection.opened` | A long-lived gateway accepted a connection (before its handshake) | `node`, `protocol`, `peer` |
| `taba.gateway.connection.refused` | A long-lived gateway refused a connection: `max-connections` or `accept-rate` (also an `info` line) | `node`, `protocol`, `peer`, `reason` |
| `taba.members.changed` | The node applied a change to its member table (its commit, or the change told by the channel) | `node`, `version`, `change` (`add`, `remove`, `exclude`), `member`, `members` (the IDs after the change, separated by commas) |
| `taba.members.diverged` | A `membership` frame showed that the node's table diverged from the peers': a change at a version the table has that the node never applied, or one that does not fit the table (D244) | `node`, `operation_id`, `version`, `reason` (`unknown-change`, `does-not-fit`) |
| `taba.members.repaired` | The node replaced its diverged table with a peer's | `node`, `from_version`, `version` |
| `taba.members.commit_handled` | The node handled the commit of a member change; `pending=false` when it had already applied it through the channel | `node`, `operation_id`, `pending`, `outcome` (`ok`, `failed`) |
| `taba.members.join_waiting` | The coordinator of a join holds the request: a node is syncing or an exclusion vote is open (one member change at a time); it says so once per request | `node`, `member` (the node that asked to join) |
| `taba.notify.cycle_ended` | An owner's cycle of new-message notices ended: no ready message left (`empty`) or no node left to notify (`no_listener`) | `node`, `messaging.destination.name`, `notices`, `reason` |
| `taba.notify.sent` | An owner sent a new-message notice to a node with a listener | `node`, `messaging.destination.name`, `to`, `count`, `after_ms` (since the previous notice of the cycle; `0` for the first) |
| `taba.restore.life_removal_retry` | The folder of a restored life could not be deleted yet (on Windows, a file another handle still holds) and the node tries again after `wait_ms` | `node`, `life`, `tries` (attempts so far), `wait_ms` |
| `taba.restore.lives_dropped` | The node handled the folders of its previous lives at the end of the restoration ([doc 37](37-guarantees.md)): `deleted`, `failed` (a folder could not be deleted) or `kept` (the restoration did not resolve everything, or the cluster is still restoring: they stay for the next start) | `node`, `outcome`, `lives`; `failed` when deleted or failed; `sent`, `resolved`, `done`, `restoring` when kept |
| `taba.restore.round` | A round of the restoration with the vote polled the other nodes and decided whether to send the previous lives: `go`, `go_with_missing` (`G` passed without some expected nodes), `wait` (expected nodes missing) or `held` (strict mode after `G`, waiting for the operator) | `node`, `decision`, `missing` (how many expected nodes are missing) |
| `taba.restore.scan_started` | The scan of S3 at the start began, the last step of the restoration pass with a backup ([doc 33](33-s3-backup.md)): until it ends the node has not finished the pass and the vote does not close | `node`, `topics` (how many topics it goes through) |
| `taba.retention.swept` | A pass of the sweep (`ttl`, invisibility that expired, dead-letter) ended; `now` is the instant of the node's clock read before the pass, which the pass saw or passed | `node`, `now` (milliseconds since the epoch) |
| `taba.sync.cleanup` | The cleanup of the copies of the blocks the node stopped owning: `wait` while a member is not active or a member change is pending (it says so on every check), `cleaned` once per table version | `node`, `version` (of the member table), `outcome`, `removed` |
| `taba.sync.prune_applied` | At the end of the synchronization, the node applied again a prune that arrived while it synchronized, to what is from before it (PRB-058) | `node`, `messaging.destination.name`, `prune_id`, `removed` |
| `taba.tls.reloaded` | The periodic reload of the cluster certificates folder (`cluster.tls.reload-interval`) ended: `applied` (the new set is in force) or `refused` (the folder is not entirely valid and the previous set applies) | `node`, `outcome`; `pairs` (complete pairs in the new set) when applied |
| `taba.transaction.abandoned` | The primary of a partition ended a transaction that stayed open there and no coordinator knew | `node`, `topic`, `partition`, `producer`, `offset`, `done` |
| `taba.transaction.aborted` | A transaction was aborted, and why | `node`, `transaction` or `producer`, `reason` |
| `taba.transaction.applied` | Everything a decided transaction had to do is done | `node`, `transaction` or `producer` |
| `taba.transaction.decided` | The decision of a transaction is in the quorum: it is committed (or, of a Kafka producer, ends as `commit` says) | `node`, `transaction` or `producer`, `commit`, `settle`, `writes`, `partitions`, `offsets` |
| `taba.transaction.enabled` | The internal stream of the coordinators was turned on, at the first use | `node` |
| `taba.transaction.message_resolved` | The owner of a held message whose deadline passed got the outcome of its transaction | `node`, `transaction` |
| `taba.transaction.recovered` | A new coordinator found a decided transaction and goes on applying it | `node`, `transaction` |
| `taba.transaction.state_read` | The new primary of a coordinator partition read its whole state | `node`, `partition`, `keys` |
| `taba.transaction.takeover_waits` | A node that will lead a coordinator partition waits for a member that did not answer where its log is | `node`, `partition`, `member` |
| `taba.transaction.timed_out` | A transaction was open for longer than its timeout | `node`, `producer` |
| `taba.upgrade.decided` | A round of the version upgrade decided: `idle` (nothing to retire), `wait` (`detail` says why: `not-ready`, `syncing`, `unknown-version`, `not-actor`, `draining`, `min-active`), `drain` or `stalled` (`detail` is the member) | `node`, `outcome`, `detail` |
| `taba.volatile.swept` | A round of the manager of the volatile queues ended, together with the checks it started: what was due at `now` was deleted or kept by then | `node`, `now` (milliseconds since the epoch), `checked` (how many checks the round started) |

## Tasks in this area

In the [roadmap](32-roadmap.md): reading the missing `OTEL_*` variables, with the trace ids in the JSON log (PRB-050).

## Sources and evidence

- `telemetry/metrics/defs.rs` (the metrics table above is generated from here), `telemetry/otlp`, `telemetry/prometheus`, `telemetry/trace`, `telemetry/process`, `http/metrics`, `http/topic_stats`, `http/operations.rs`, `cluster/health/mod.rs` (the 8 conditions and the severity), `engine/messages/stats`.
- Examples of `/health/cluster` and `/metrics/topics/{topic}` copied from a real node.
- Use cases: UC-OPS (observability, statistics, metrics and health), UC-CFG; see [26a](26a-implemented-use-cases.md). Tests: `tests/metrics.rs`, `topic_stats.rs`, `otlp.rs`, `operations.rs`, `events.rs` (the diagnostic events and their names).
- History: `11-observabilidade.md`, `06b-api-operacao.md`.
