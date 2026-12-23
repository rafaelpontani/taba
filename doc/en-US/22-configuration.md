---
title: Configuration
summary: How to configure the node (YAML file and TABA_* variables), the precedence, and the complete table of parameters with the effective default and what each one does.
type: reference
status: stable
verified-on: 2026-12-23
sources: [crates/taba-node/src/config/params/mod.rs, crates/taba-node/src/config/mod.rs, crates/taba-node/src/config/source/mod.rs]
---

# Configuration

> Read first: [04-architecture.md](04-architecture.md). The table of keys and defaults in the code is `config/params/mod.rs`; **a test checks that every parameter in the table is read** by `Config`. A new parameter goes in the table **and** in `Config` ([24-conventions.md](24-conventions.md)).

## How to configure

There are **two ways**, which apply to **all** parameters, and can be used together:

1. **`.yml` file**: each dot in the key becomes a nesting level. Suited to the whole configuration (versioned, mounted as a `ConfigMap` or volume).
2. **Environment variables**: each parameter has its own. Suited to what changes per environment or per node, and to secrets.

**Precedence** (highest to lowest): **environment variable** → **`.yml` file** → **default**.

**The file.** The path comes from `--config <path>` or from `TABA_CONFIG_FILE`; the default is `/etc/taba/taba.yml`. Without the file, the node uses only variables and defaults. A **given** path that does not exist **prevents startup**; the absent default does not. **A key that is not a parameter** (typo) **prevents startup**, with the name in the message; a `TABA_*` variable that is not a parameter only produces a warning in the log.

**Variable name.** Prefix `TABA_`, the key in uppercase, with `.` and `-` replaced by `_` (`topics.distributor.max-targets` → `TABA_TOPICS_DISTRIBUTOR_MAX_TARGETS`). The OpenTelemetry `OTEL_*` variables are the exception: they do not go through here ([13-observability.md](13-observability.md)).

**Values.** Lists (`operations.allowed-ips`, `client-ip.headers`, `client-ip.trusted-proxies`, `cluster.advertise-addresses`) are native YAML in the file and **comma-separated text** in the variable. **Every duration takes a unit** (`ms`, `s`, `m`, `h`, `d`; `60` alone is **refused**). Sizes use binary units (`KB`, `MB`, `GB`, `TB`; `5MB` = 5,242,880 bytes; a number alone is bytes).

```yaml
# taba.yml
mode: production
api:
  port: 8080
cluster:
  port: 8081
  entry-address: taba-lb.internal:8081
replication:
  factor: 3
topics:
  distributor:
    max-targets: 50
```

```bash
# the same keys as variables
TABA_API_PORT=8080
TABA_CLUSTER_PORT=8081
TABA_CLUSTER_ENTRY_ADDRESS=taba-lb.internal:8081
TABA_REPLICATION_FACTOR=3
TABA_TOPICS_DISTRIBUTOR_MAX_TARGETS=50
```

## Startup validations

The node **does not start** (message in Portuguese, one per problem) when:

- `storage.dir` does not end in a folder named **`taba`**;
- the three ports repeat ("use the same port; the three ports must be different"), or one is in use;
- `api.pagination.default-limit` is outside 1 up to `api.pagination.max-limit`; `api.batch.max-messages` or `api.batch.max-bytes` is zero;
- `message.max-bytes` is zero; `replication.factor` is less than 1; `write.quorum` is outside 1 up to `replication.factor`;
- in production, `cluster.entry-address` is missing (except on the first node, `cluster.first-node=true`), or it is not `host:port`;
- `cluster.vote.quorum-percent` is outside 1 to 100; `cluster.vote.min-voters`, `cluster.batch.max-items`, `ring.virtual-nodes` or `write.retry.attempts` are less than 1;
- `delivery.visibility-timeout.default` or `delivery.max-messages.default` exceed their `.max`; `delivery.fair.ready-weight` is outside 0 to 1;
- `retention.ttl.default`, `retention.max-deliveries.default` or `topics.volatile.idle-timeout.default` are outside the ranges of [19-errors-and-limits.md](19-errors-and-limits.md);
- a defined `cluster.tls.dir` does not exist, or the folder exists with no valid pair;
- `auth.enabled=true` without a root token; a root token with fewer than 32 characters; a defined `auth.root-token-file` that does not exist;
- `cluster.tls.enabled=false` or `auth.dev-token` with a `replication.factor` other than 1; an `auth.dev-token` shorter than 32 characters or with a dot;
- `operations.allowed-ips` or `client-ip.trusted-proxies` have an invalid entry;
- `backup.s3.access-key` without `backup.s3.secret-key` (or the reverse); `backup.segment.max-bytes` or `backup.segment.max-messages` equal to zero; the rule `backup.disk.evict-to` < `backup.disk.evict-above` < `backup.disk.pause-at` ≤ 100 violated; `backup.dead-after` that does not exceed `backup.heartbeat.interval` (every node would look dead);
- `transactions.max-operations` or `transactions.max-bytes` is zero; `transactions.max-bytes` is set above two thirds of `api.batch.max-bytes`; `transactions.timeout.default` is outside 1 ms up to `transactions.timeout.max`; `transactions.retention` is outside 60 s up to `transactions.producer-id.expiration`.

`mode` and `development.resume-on-start` **no longer exist** (the development mode went away, [07-cluster.md](07-cluster.md), section 8): a file or a variable that still sets them keeps starting, with a warning in the log, and they do nothing. To run a single node, use the one-node profile (`replication.factor=1`, and if you want `cluster.tls.enabled=false` and `auth.dev-token`). Three keys that **never had an effect** (the code read them and did not use them) went the same way: `cluster.sync.stream.max-line-bytes` and `cluster.sync.stream.idle-timeout` (the streams between nodes are read whole, one page per call, bounded by `cluster.sync.stream.max-items` and `.max-bytes` and by the call's timeout) and `stats.topics.cache-ttl` (`/stats/topics` has no cache). Whoever still sets them starts with a warning in the log.

## How to read the tables

- **Default in bold** = the effective value. **"(from the code)"** marks a default that the parameter table leaves without a value but the code applies (the original design documents called it "To be defined").
- **No value** = the feature stays off or without a ceiling (the column says which).
- The tables were **assembled** from the code (`config/params/mod.rs`, the defaults and the reading of each field) and from the descriptions of `10-configuracao.md`; the script `doc/pt-BR/scripts/verificar.mjs` ([27-ci-cd.md](27-ci-cd.md)) checks that **every key in the code appears here** and that no documented key stopped existing.

## Run mode

| Key | Variable | Default | What it does |
|---|---|---|---|

## Ports

| Key | Variable | Default | What it does |
|---|---|---|---|
| `api.port` | `TABA_API_PORT` | **8080** | Port of the client API routes (section 8.1), which includes `/health/live` and `/health/ready` (no token) and `/metrics` (any valid token). Answers `404` to `/cluster/*`. |
| `cluster.port` | `TABA_CLUSTER_PORT` | **8081** | Port of the `/cluster/*` routes and the WebSocket channel between nodes. It is the one the member table stores and the one `cluster.entry-address` points to. Only the other nodes should reach it; **do not publish** on the client load balancer. A single node (factor 1) opens it the same way. |
| `operations.port` | `TABA_OPERATIONS_PORT` | **9090** | Port of the operations API (monitoring), **always open**. See the "Observability" section below. |

### Cluster port security

| Key | Variable | Default | What it does |
|---|---|---|---|
| `secrets.dir` | `TABA_SECRETS_DIR` | **/etc/taba/secrets** | Folder the operator creates once with `taba init --out <folder>` and mounts on all nodes, as a platform secret. It has `tls/` (cluster certificates) and `root-token` (root token). The two parameters below derive from it, and whoever wants other paths defines them separately. |
| `cluster.tls.dir` | `TABA_CLUSTER_TLS_DIR` | **<secrets.dir>/tls** (from the code) | Folder with the cluster certificates, in pairs `<name>.crt` (PEM) and `<name>.key`, generated by `taba init` or `taba cert generate`. The node trusts every unexpired certificate in the folder and presents the pair with the most recent start that is already valid. Mutual TLS turns on **by itself** when the folder exists, and the node does not start without at least one valid pair; if it does not exist, the port serves plain HTTP with a warning in the log. A defined value that does not exist prevents startup. |
| `cluster.tls.enabled` | `TABA_CLUSTER_TLS_ENABLED` | **true** | `false` turns the cluster TLS off (no secrets folder). **Only accepted with `replication.factor=1`**: with more than one node the process refuses to start. Part of the one-node profile, for development only ([07-cluster.md](07-cluster.md), section 8). |
| `cluster.tls.reload-interval` | `TABA_CLUSTER_TLS_RELOAD_INTERVAL` | **60s** | How often the folder is checked. Changes apply without restarting the node; an invalid folder keeps the previous set and logs `error`. |
| `cluster.tls.expiry-warning` | `TABA_CLUSTER_TLS_EXPIRY_WARNING` | **30d** | How far in advance the node logs `warn` for the certificate in use that is about to expire. |

## Client API authentication

| Key | Variable | Default | What it does |
|---|---|---|---|
| `auth.enabled` | `TABA_AUTH_ENABLED` | **auto** | `auto`: turns on **by itself** when a root token exists (the `root-token` of the secrets folder, `auth.root-token-file` or `auth.root-token`) and stays off without it. `false` forces off, even with the folder mounted. `true` requires the root token (the node does not start without it). When on, the client routes require `Authorization: Bearer`. |
| `auth.root-token` | `TABA_AUTH_ROOT_TOKEN` | empty | Secret, the same on all nodes, with **full access** to the client API (all permissions and the only one that manages `/tokens`). Created by `taba init` (or standalone, by `taba token generate`); at least 32 characters. The existence of a root token (this one, `auth.root-token-file` or the `root-token` of the secrets folder) is what turns authentication on in `auth.enabled=auto`. |
| `auth.root-token-file` | `TABA_AUTH_ROOT_TOKEN_FILE` | **<secrets.dir>/root-token** (from the code) | Path of a file with the root token, delivered as a platform secret. Accepts **two lines** (the current and the previous), to change the secret without restarting. Takes precedence over `auth.root-token`. |
| `auth.reload-interval` | `TABA_AUTH_RELOAD_INTERVAL` | **60s** | How often `auth.root-token-file` is re-read. |
| `auth.dev-token` | `TABA_AUTH_DEV_TOKEN` | empty | A secret of at least 32 characters (no dot). The start **creates** the work token `dev` (`admin`, `publish` and `consume`; only the hash is stored) and turns authentication on; the client uses `tb_dev.<secret>`. If the secret changed, the start updates it. **Only accepted with `replication.factor=1`**, and for development only: it is not the root token, so it does not stop the cluster or manage other `admin` tokens. |
| `health.single-node-condition` | `TABA_HEALTH_SINGLE_NODE_CONDITION` | **true** | Shows the informative `reduced-profile` condition in `/health/cluster` when the node runs with something relaxed (`replication.factor=1`, `cluster.tls.enabled=false` or `auth.dev-token`). `false` hides it. It does not bring `/health/ready` down. |

## Stop and drain mode

| Key | Variable | Default | What it does |
|---|---|---|---|
| `drain.on-stop` | `TABA_DRAIN_ON_STOP` | **true** | On receiving `SIGTERM` or `SIGINT`, the node enters drain mode (all messages go to disk, the node leaves the rotation) and only then exits. `false` exits immediately, like a crash. |
| `drain.timeout` | `TABA_DRAIN_TIMEOUT` | **25s** | Maximum time of the whole drain: emptying memory to disk and completing the voluntary deregistration. Includes waiting for forwarded calls to finish. When exhausted, the node records what is left and exits (if by signal), and the cluster falls back to the usual detection and vote. Must be **shorter** than the orchestrator's stop deadline (`terminationGracePeriodSeconds`, 30 s by default in Kubernetes). |

## Storage and memory

| Key | Variable | Default | What it does |
|---|---|---|---|
| `memory.limit` | `TABA_MEMORY_LIMIT` | no limit (nothing goes to disk by overflow) | Memory space for messages (e.g. MB/GB). On reaching the limit, the excess messages go to disk (overflow). |
| `memory.rate.window` | `TABA_MEMORY_RATE_WINDOW` | **5m** | Window of the moving average of `consumeRate` and `publishRate`, which decides the division of memory between topics. |
| `memory.topic.reserve` | `TABA_MEMORY_TOPIC_RESERVE` | **1000** | Memory guaranteed to each topic, outside the division by read rate. |
| `storage.dir` | `TABA_STORAGE_DIR` | **/var/lib/taba** | Local root of the node, where the overflow `${topic}/${id}.body` files, the node database `_node.db` (topic definitions, among other tables) and the synchronization event database (`_sync/sync.db`) live. Each node has its own; nothing is shared. The last folder must be named `taba`. If it does not exist, the node **creates it at start**; if it cannot create or write, the node does not start. |

## Pagination

| Key | Variable | Default | What it does |
|---|---|---|---|
| `api.pagination.default-limit` | `TABA_API_PAGINATION_DEFAULT_LIMIT` | **100** | Items per page when the paginated route receives no `limit`. |
| `api.pagination.max-limit` | `TABA_API_PAGINATION_MAX_LIMIT` | **1000** | Largest accepted `limit`; above it, `400` `validation.out-of-range`. The default cannot exceed it. |
| `api.batch.max-messages` | `TABA_API_BATCH_MAX_MESSAGES` | **1000** | Most items of a request of the batch routes (`POST /topics/{topic}/messages/batch`, `/ack`, `/visibility`); above it (or with none), `400` `validation.out-of-range` ([16](16-client-api.md#messages-in-batch-post-messagesbatch-ack-and-visibility)). |
| `api.batch.max-bytes` | `TABA_API_BATCH_MAX_BYTES` | **16MB** | Largest body of a request of the batch routes; above it, `413` `message.too-large`, without reading the rest. Each publication of a batch still has the `maxMessageBytes` of its topic. |

## Messages

| Key | Variable | Default | What it does |
|---|---|---|---|
| `message.max-bytes` | `TABA_MESSAGE_MAX_BYTES` | **5MB** | Maximum size of a published message body, measured in the **bytes sent** (not the base64 form). Applies to every topic that does not define its own `maxMessageBytes`. Above it, `POST /topics/{topic}/messages` answers `413`. |
| `message.hard-limit` | `TABA_MESSAGE_HARD_LIMIT` | no ceiling | Absolute ceiling for the `maxMessageBytes` of any topic, against abuse by whoever configures. The general one (`message.max-bytes`) cannot exceed it either. |

## Write and durability

| Key | Variable | Default | What it does |
|---|---|---|---|
| `replication.factor` | `TABA_REPLICATION_FACTOR` | **3** | Total number of responsible nodes (primary + replicas) that must end up receiving the message — "full" durability, reached in the background when the quorum is smaller than the total. A FIFO queue requires at least **2** (section 16.2 of [09-topics.md](09-topics.md)). |
| `write.quorum` | `TABA_WRITE_QUORUM` | **floor(replication.factor / 2) + 1** (from the code) | Number of confirmations — **always including the block's primary** (never a quorum of only replicas) — enough to decide the commit and answer the client, without waiting for the other replicas. Only applies to **messages** (write, delivery/invisibility, ack); in the FIFO queue it also includes the **secondary** (section 16.5 of [09-topics.md](09-topics.md)); node registration and topic definition keep requiring all nodes, with no reduced quorum. **A single value** for write, delivery and ack. Validation: from 1 up to `replication.factor`; below the majority is accepted, but allows losing data if the primary and the confirmed replica fall together. Without enough nodes answering for the quorum, the operation fails before deciding and the API answers `503` with `Retry-After`. |
| `write.retry.attempts`<br>`write.retry.backoff` | `TABA_WRITE_RETRY_ATTEMPTS`<br>`TABA_WRITE_RETRY_BACKOFF` | **3**<br>**200ms** | Attempts (and interval/backoff) when repeating the call to the node that failed, both in register and in commit. |
| `write.pending.ttl` | `TABA_WRITE_PENDING_TTL` | **30s** | Time after which a register (phase 1) without commit is discarded by itself, if no rollback has arrived. Only applies **before** the quorum decides; after that there is no more discarding. Measured on the node's monotonic clock: a jump of the wall clock (NTP, a virtual machine that resumes) does not make it pass ([D245](30-decisions.md)). |
| `write.commit.timeout` | `TABA_WRITE_COMMIT_TIMEOUT` | **10s** | Maximum time the coordinator insists on the commit **on replicas outside the quorum**, after already answering the client. When the ceiling is exhausted without confirmation on some replica, the coordinator **does not roll back** (the quorum, with the primary, has already made the message effective) and keeps trying in the background — the block stays temporarily below the full replication factor, but never below the quorum. |

## Cluster

| Key | Variable | Default | What it does |
|---|---|---|---|
| `ring.virtual-nodes` | `TABA_RING_VIRTUAL_NODES` | **128** | Number of positions each physical node occupies on the hash ring, to improve block distribution. |
| `cluster.channel.keepalive.interval` | `TABA_CLUSTER_CHANNEL_KEEPALIVE_INTERVAL` | **2s** (from the code) | Periodicity of the heartbeat (its own message with date and time, monitoring summary and ready messages per topic) sent on each node channel, and time without a signal to consider it down. The heartbeat carries the node state and the member table version, so it repeats the state at each interval; `2 ×` this value (at least 500 ms) is also the deadline of a channel call (D109). |
| `cluster.channel.keepalive.max-topics` | `TABA_CLUSTER_CHANNEL_KEEPALIVE_MAX_TOPICS` | **1000** (from the code) | Maximum number of topics, with ready messages, reported in each heartbeat. |
| `cluster.notify.window` | `TABA_CLUSTER_NOTIFY_WINDOW` | **100ms** | Time the topic's notice owner accumulates ready messages before sending a single notice. |
| `cluster.notify.wait` | `TABA_CLUSTER_NOTIFY_WAIT` | **50ms** (from the code) | Time the topic's notice owner waits for the notified node to come fetch the messages (`take`) before moving on to the next node with a listener. |
| `cluster.channel.reconnect.retries`<br>`cluster.channel.reconnect.backoff` | `TABA_CLUSTER_CHANNEL_RECONNECT_RETRIES`<br>`TABA_CLUSTER_CHANNEL_RECONNECT_BACKOFF` | **3** (from the code)<br>**1s** (from the code) | Attempts to reconnect (and interval/backoff) before opening the exclusion vote of a node whose channel dropped. |
| `cluster.channel.queue.max-size`<br>`cluster.channel.queue.max-age` | `TABA_CLUSTER_CHANNEL_QUEUE_MAX_SIZE`<br>`TABA_CLUSTER_CHANNEL_QUEUE_MAX_AGE` | **10000** (from the code)<br>**60s** (from the code) | Maximum size and age of the output queue for a node with a channel down; when exceeded, the node with the channel down is treated as failed and the exclusion vote is opened. |
| `cluster.vote.quorum-percent` | `TABA_CLUSTER_VOTE_QUORUM_PERCENT` | **51** | Percentage of **healthy** nodes (those the voter sees and that answer; the ones down do not vote nor enter the base) that must agree to make the node's exclusion effective: `ceil(S × percentage)`. |
| `cluster.vote.min-voters` | `TABA_CLUSTER_VOTE_MIN_VOTERS` | **2** | Minimum number of healthy nodes for a vote to count; below it, no exclusion takes effect. Prevents an isolated node from excluding all the others. |
| `cluster.batch.max-items` | `TABA_CLUSTER_BATCH_MAX_ITEMS` | **1000** | The most message operations (`register`, `commit`, `rollback` of a write, an invisibility or an ack) one call between two nodes carries, and the most a node accepts in one. A batch closes when a send slot opens, with what is waiting, so with little load it has one item; this is only the ceiling. `1` turns the batch off (each operation goes alone). |
| `cluster.batch.max-bytes` | `TABA_CLUSTER_BATCH_MAX_BYTES` | **8MB** | The soft size limit of the bodies in a batch: the sender stops adding items when it is reached, and an item larger than it goes alone. The receiver accepts this plus one message (`message.max-bytes`), and refuses more with `413 message.too-large`. |
| `cluster.freezing.duration` | `TABA_CLUSTER_FREEZING_DURATION` | **5m** (from the code) | Time during which a node deregistered for failure is prevented from registering again (anti-flapping). During freezing the join request is rejected with `Retry-After`. |
| `cluster.entry-address` | `TABA_CLUSTER_ENTRY_ADDRESS` | required with `replication.factor` above 1 (except the first node) | Address (`host:port`, port from 1 to 65535; an invalid form prevents the node from starting) of the load balancer in front of the cluster, **on the cluster port** (`cluster.port`, not the client API one), used by the node at start to list the members (`GET /cluster/nodes`) and join the cluster. Without it the node does not start, **except the first node and the one-node profile** (`replication.factor=1`), where it is not used. |
| `cluster.advertise-addresses` | `TABA_CLUSTER_ADVERTISE_ADDRESSES` | **detected (interface that goes out to the entry-address)** (from the code) | List of IPs (comma-separated) that the node puts in the `join` and that the member table stores; the other nodes recognize it by the source IP of the connections. Without a value, the node uses the local address of a UDP socket "connected" to `cluster.entry-address` (nothing is sent), that is, the interface that goes out to the cluster. Whoever has NAT, several interfaces or a name that does not resolve to the right interface defines the parameter. |
| `cluster.outgoing.bind-advertised` | `TABA_CLUSTER_OUTGOING_BIND_ADVERTISED` | `true` | The calls to the peers go out from the first IP of `cluster.advertise-addresses` (or the discovered one) when it belongs to this machine, because the peers recognize the node by the source IP: without it, on a node with several interfaces or on loopback, the call may go out from another IP and the peer answers `403 cluster.not-member`. An advertised IP that is not local (behind NAT) leaves the choice to the system. `false` always leaves the choice to the system. |
| `cluster.first-node` | `TABA_CLUSTER_FIRST_NODE` | **false** | Only on the first node of a cluster that **never existed**: if the listing finds no member, it starts the cluster by itself. A node **with a previous life** does not need it: it also looks for the cluster through the IPs of the previous table and, after `cluster.restore.cold-start.wait`, starts alone if it has the lowest old ID among those alive. On the others, a listing with no answer is an error and the node tries again. |
| `cluster.restore.grace` | `TABA_CLUSTER_RESTORE_GRACE` | **5m** | Grace period `G` that the restoration of the previous lives' messages waits for the expected nodes (the members of the biggest old table). After it, the restoration goes on with a warning and the nodes that are present (or stays held, in strict mode). Greater than zero. |
| `cluster.restore.strict` | `TABA_CLUSTER_RESTORE_STRICT` | **false** | Strict mode: after `G` the restoration stays held until the force operation, instead of going on with the nodes that are present. |
| `cluster.restore.clock-slack` | `TABA_CLUSTER_RESTORE_CLOCK_SLACK` | **5s** | Slack when comparing a life's `last_seen` (the clock of the node that wrote it) with the cluster cut-off date (the clocks of other nodes): a life is restored only if seen after the date **plus** the slack. |
| `cluster.restore.probe.timeout` | `TABA_CLUSTER_RESTORE_PROBE_TIMEOUT` | **2h** | Total time the node probes the IPs of the previous life's table that are still missing from the cluster. Not shorter than the interval. |
| `cluster.restore.probe.interval` | `TABA_CLUSTER_RESTORE_PROBE_INTERVAL` | **10s** | Interval between two probes. Greater than zero. |
| `cluster.restore.cold-start.wait` | `TABA_CLUSTER_RESTORE_COLD_START_WAIT` | **15s** | How long a node **with a previous life** looks for the cluster (through the entry address and the IPs of the previous life's table) before it may start alone. After that, the one with the lowest old ID among the nodes alive starts. A node with no previous life never starts alone (only `cluster.first-node`). |
| `cluster.bootstrap.retry.interval` | `TABA_CLUSTER_BOOTSTRAP_RETRY_INTERVAL` | **5s** | Wait between one attempt to join the cluster and the next, after a failure (listing, register, synchronization or exclusion for a register failure). |
| `cluster.bootstrap.retry.max-attempts` | `TABA_CLUSTER_BOOTSTRAP_RETRY_MAX_ATTEMPTS` | **0** | Maximum number of attempts; `0` repeats without stopping. When exhausted, the node exits with an error. |
| `cluster.message-loss.ttl` | `TABA_CLUSTER_MESSAGE_LOSS_TTL` | **14d** (from the code) | Time after which a record in the `losses` table expires; a node that returns after that can no longer recover the message. |
| `cluster.reunion.interval` | `TABA_CLUSTER_REUNION_INTERVAL` | **10 × the heartbeat (20 s), at least 1 s** (from the code) | How often the node that excluded others by vote queries their table, to find out whether the two halves of a symmetric partition met again; the losing side redoes the join (section 6.7). |
| `cluster.recovery.timeout` | `TABA_CLUSTER_RECOVERY_TIMEOUT` | **5m** (from the code) | Maximum time a returning node tries to query all the nodes of the loss list before clearing the local state and redoing the bootstrap. |
| `cluster.sync.stream.max-items` | `TABA_CLUSTER_SYNC_STREAM_MAX_ITEMS` | **500** (from the code) | Items an NDJSON stream between nodes sends before closing with `hasMore: true`. |
| `cluster.sync.stream.max-bytes` | `TABA_CLUSTER_SYNC_STREAM_MAX_BYTES` | **4MiB** (from the code) | Bytes an NDJSON stream between nodes sends before closing with `hasMore: true`. Counts only the body; the first message of a chunk always goes in. |
| `cluster.sync.range.size` | `TABA_CLUSTER_SYNC_RANGE_SIZE` | **200** (from the code) | Size of each ID range requested from a source in the content synchronization of a block; related to `cluster.sync.stream.max-items`. |
| `cluster.sync.log.max-bytes` | `TABA_CLUSTER_SYNC_LOG_MAX_BYTES` | **1GiB** (from the code) | Maximum size, on disk, of the event database (`sync.db`) of a synchronizing node. Past the ceiling, the node goes into failure and the cluster is free to vote its deregistration. |
| `cluster.sync.timeout` | `TABA_CLUSTER_SYNC_TIMEOUT` | **60s** (from the code) | Time the synchronizing node keeps retrying when no node serves a load; when exhausted, it goes into failure as with a full disk. Applies to each call to a source (network, `5xx`, `409`) and to the definition load. |

## Message delivery

| Key | Variable | Default | What it does |
|---|---|---|---|
| `delivery.visibility-timeout.default` | `TABA_DELIVERY_VISIBILITY_TIMEOUT_DEFAULT` | **120s** | Time the delivered message stays invisible to other consumers when the `GET` does not inform `visibilityTimeout`. |
| `delivery.visibility-timeout.max` | `TABA_DELIVERY_VISIBILITY_TIMEOUT_MAX` | no ceiling | Accepted ceiling of `visibilityTimeout` on the `GET` and on `PUT .../visibility`. |
| `delivery.ready-list.size` | `TABA_DELIVERY_READY_LIST_SIZE` | **1000** | Number of ready IDs the thread keeps, per topic, on each node (the list is a window: the counters stay exact and the cursors refill it when room opens). Effective minimum 1. It does not apply to the FIFO queue (the list has one entry per free group). |
| `delivery.invisible-list.size` | `TABA_DELIVERY_INVISIBLE_LIST_SIZE` | — | Maximum number of invisible messages (ID and deadline) the owner keeps in memory, per topic; the excess goes to the `expiry` table of the topic database. Without a value, the list has no ceiling. |
| `delivery.invisible.reload-threshold` | `TABA_DELIVERY_INVISIBLE_RELOAD_THRESHOLD` | — | When the in-memory invisible list falls below this size, the thread reloads it with the next to expire from the `expiry` table. Without a value it is half of `delivery.invisible-list.size` (and `0`, only with the list empty, if that one has no value either). |
| `storage.body.inline-max` | `TABA_STORAGE_BODY_INLINE_MAX` | **256B** | The largest body kept in the row of the `messages` table itself; a larger one goes to the `bodies` table, so the state updates of the row do not rewrite it (`0`: every body in `bodies`). ([08-storage.md](08-storage.md)) |
| `storage.db.synchronous` | `TABA_STORAGE_DB_SYNCHRONOUS` | **NORMAL** | SQLite synchronization mode. Durability comes from replication between nodes, so `NORMAL` is enough. |
| `storage.excluded.max-size` | `TABA_STORAGE_EXCLUDED_MAX_SIZE` | **100MB** | Maximum size of the log of excluded messages (all topics added). Past it, the oldest rows go first and the start of the recording moves forward. Greater than zero. |
| `storage.excluded.max-age` | `TABA_STORAGE_EXCLUDED_MAX_AGE` | **24h** | Maximum age of a row of the log of excluded messages. Greater than zero. |
| `delivery.max-messages.default` | `TABA_DELIVERY_MAX_MESSAGES_DEFAULT` | **10** | Number of messages of the `GET` when the client does not inform `maxMessages`. |
| `delivery.max-messages.max` | `TABA_DELIVERY_MAX_MESSAGES_MAX` | no ceiling | Largest accepted `maxMessages`. Does not apply to the synchronization streams between nodes (`cluster.sync.stream.*`). |
| `delivery.get.max-attempts` | `TABA_DELIVERY_GET_MAX_ATTEMPTS` | **3** (from the code) | How many IDs from the list the `GET` tries when the invisibility register fails; when exhausted, answers `503`. Only on a FIFO queue: on a plain queue the owner delivers alone (D199). |
| `delivery.fair.ready-weight` | `TABA_DELIVERY_FAIR_READY_WEIGHT` | **0.1** | How much each ready message weighs in the group size, against one in processing (`size = in processing + weight × ready`). From `0` to `1`: `0` is equivalent to SQS (only what is in processing), `1` counts the whole backlog. |
| `delivery.fair.max-groups` | `TABA_DELIVERY_FAIR_MAX_GROUPS` | **100000** | Maximum number of message groups each owner tracks, per topic. New groups above it share a single counter (section 12.11). |
| `delivery.fair.normal-every` | `TABA_DELIVERY_FAIR_NORMAL_EVERY` | **10** | Every so many deliveries, one takes the oldest message of the list, from any group, so large groups do not wait without limit. `0` turns the guarantee off. |
| `delivery.take.max-attempts` | `TABA_DELIVERY_TAKE_MAX_ATTEMPTS` | **3** (from the code) | Ceiling of peers queried, one at a time, when the local ready list is empty (each chosen at random among those the table marks as having ready messages). When exhausted, the `GET` becomes a local listener. |

## Retention and dead-letter

| Key | Variable | Default | What it does |
|---|---|---|---|
| `retention.ttl.default` | `TABA_RETENTION_TTL_DEFAULT` | **14d** | `ttl` used by queues that do not define their own. Applies at the time of the check: changing the default affects queues without their own `ttl`. A message older than the TTL is discarded. |
| `retention.max-deliveries.default` | `TABA_RETENTION_MAX_DELIVERIES_DEFAULT` | **10** | `maxDeliveries` used by queues that do not define their own. Reached without an ack, the message goes to the dead-letter. |
| `topics.dead-letter.suffix` | `TABA_TOPICS_DEAD_LETTER_SUFFIX` | **-dead-letter** | Suffix of the dead-letter queue name of each queue. Reserved: a topic with a name ending in it cannot be created (`400`). Changing the suffix with existing queues requires migration; it is worth setting before creating topics. |
| `retention.sweep.interval` | `TABA_RETENTION_SWEEP_INTERVAL` | **60s** | How often each node sweeps its own messages and deletes those expired by `ttl`. The owner no longer delivers an expired message between one sweep and the next. |

## FIFO queues

| Key | Variable | Default | What it does |
|---|---|---|---|
| `fifo.dedup.window` | `TABA_FIFO_DEDUP_WINDOW` | **300s** | Time, from the ID's instant, in which a publication with the same `deduplicationId` (or the same body hash) in the same group is discarded as a duplicate. It is also the `deleteAt` deadline of the confirmed message. |
| `fifo.dedup.index.max-entries` | `TABA_FIFO_DEDUP_INDEX_MAX_ENTRIES` | **1000000** | Maximum number of window keys kept in memory, per topic; the excess is looked up in the topic's messages (memory and database), with no key refused or forgotten (D89). |
| `fifo.forward.max-attempts` | `TABA_FIFO_FORWARD_MAX_ATTEMPTS` | **3** (from the code) | How many times the node that received the publication forwards it again, with the member table updated, when the primary answers `421`. When exhausted, `503` with `Retry-After`. |

## Volatile topics and distributors

| Key | Variable | Default | What it does |
|---|---|---|---|
| `topics.volatile.idle-timeout.default` | `TABA_TOPICS_VOLATILE_IDLE_TIMEOUT_DEFAULT` | **600s** | `idleTimeout` used when the queue is created (by `POST /topics` with `volatile` or by `autoCreate`) without informing the value. |
| `topics.volatile.idle-check.retry-interval` | `TABA_TOPICS_VOLATILE_IDLE_CHECK_RETRY_INTERVAL` | **30s** (from the code) | Interval for the managing node to repeat the final check when some node did not answer. |
| `topics.distributor.max-targets` | `TABA_TOPICS_DISTRIBUTOR_MAX_TARGETS` | no ceiling | Maximum number of queues a publication to a Distributor Topic may match; above it the publication is refused entirely (`422`). |
| `topics.volatile.max-count` | `TABA_TOPICS_VOLATILE_MAX_COUNT` | no ceiling | Maximum number of volatile queues in the cluster; once reached, `autoCreate` is refused (`422`). |
| `topics.volatile.takeover.jitter` | `TABA_TOPICS_VOLATILE_TAKEOVER_JITTER` | **2s** (from the code) | Window in which the node that takes over volatile queues (node join or leave) spreads its first idleness queries. |

## Observability

| Key | Variable | Default | What it does |
|---|---|---|---|
| `telemetry.prometheus.enabled` | `TABA_TELEMETRY_PROMETHEUS_ENABLED` | **true** | Turns `GET /metrics` on/off (Prometheus format, only this node's metrics). |
| `operations.port` | `TABA_OPERATIONS_PORT` | **9090** | Port of the operations API, **no authentication**: `/metrics`, `/metrics/topics/*`, `/health/*`, `/node/drain`, the S3 backup and the cluster-wide routes. It is for the collectors and the orchestrator **inside** the infrastructure (Prometheus, Telegraf, probes), never for people or for `taba-cli`. The node always opens it; it must differ from `api.port` and from `cluster.port`. The client port also serves `/metrics`, **with a token**, and the two probes without one ([16-client-api.md](16-client-api.md)). |
| `operations.allowed-ips` | `TABA_OPERATIONS_ALLOWED_IPS` | no restriction | List of IPs/CIDR ranges with access to the operations port; the others receive `403`. Optional. Without a list, the network is the only protection. `/health/live` and `/health/ready` stay out of the filter, because the orchestrator and the load balancer call them from IPs that are rarely on the list (D76). The IP checked is the connection's; the one in a header (`client-ip.headers`) only counts if the connection comes from a proxy of `client-ip.trusted-proxies` (PRB-015). |
| `telemetry.topics.mode` | `TABA_TELEMETRY_TOPICS_MODE` | **off** | Applies to OTLP and `/metrics`: `off` (only `/metrics/topics` routes), `by-tags` (aggregated by tags) or `per-topic` (one series per topic, with a ceiling). |
| `telemetry.topics.group-by-tags` | `TABA_TELEMETRY_TOPICS_GROUP_BY_TAGS` | empty | Tag keys used to aggregate in `by-tags` mode. |
| `telemetry.topics.max-topics` | `TABA_TELEMETRY_TOPICS_MAX_TOPICS` | **1000** (from the code) | Maximum number of per-topic series in `per-topic` mode; the excess is aggregated in `messaging.destination.name="_other"`. |
| `telemetry.logs.level` | `TABA_TELEMETRY_LOGS_LEVEL` | **info** (from the code) | Minimum level of the structured logs: `trace`, `debug`, `info`, `warn` or `error`. |
| `telemetry.logs.format` | `TABA_TELEMETRY_LOGS_FORMAT` | **text** | Format of the logs on `stdout`: `text` (plain text, no colors), `color` (text with ANSI colors, good for the terminal and `docker compose logs`) or `json` (one JSON line per event, for log collectors). Does not change what OTLP exports. `docker-compose.yml` uses `color`. |
| `telemetry.logs.events` | `TABA_TELEMETRY_LOGS_EVENTS` | **false** | Also writes the diagnostic events (`debug`, target `taba::event`: when the node decided or finished something) whatever `telemetry.logs.level` is, on `stdout` and in OTLP. To investigate a problem without turning on every `debug` line ([13-observability.md](13-observability.md#diagnostic-events)). |
| `stats.topics.top-groups` | `TABA_STATS_TOPICS_TOP_GROUPS` | **10** | How many groups (`topGroups`) `GET /metrics/topics/{topic}` returns. |
| `stats.topics.backlog.depth`<br>`stats.topics.backlog.age` | `TABA_STATS_TOPICS_BACKLOG_DEPTH`<br>`TABA_STATS_TOPICS_BACKLOG_AGE` | **10000**<br>**15m** | `depth` and `oldestAge` above which the topic enters the `backlog` condition. `0` turns it off (D90). |
| `stats.topics.noisy-group-share` | `TABA_STATS_TOPICS_NOISY_GROUP_SHARE` | **50** | Share of the topic's `depth` above which the largest group fires the `noisy-group` condition. |
| `stats.topics.group-stalled-deliveries` | `TABA_STATS_TOPICS_GROUP_STALLED_DELIVERIES` | **5** | Number of deliveries of the head of a FIFO queue group, without ack, above which the `group-stalled` condition fires. `0` turns it off (D90). |
| `stats.topics.stalled-after` | `TABA_STATS_TOPICS_STALLED_AFTER` | **5m** | Time without consumption, with accumulated messages, for the `stalled` condition. `0` turns it off (D90). |
| `stats.topics.idle-after` | `TABA_STATS_TOPICS_IDLE_AFTER` | **1h** | Time without publication or consumption for the `idle` condition. `0` turns it off (D90). |
| `stats.disk.free-min` | `TABA_STATS_DISK_FREE_MIN` | **1GB** | Below this the cluster enters the `storage-pressure` condition. `0` turns it off (D90). |

## Rate limits

| Key | Variable | Default | What it does |
|---|---|---|---|
| `ratelimit.publish.rps` | `TABA_RATELIMIT_PUBLISH_RPS` | no limit | Requests per second, **per token** (or per client IP, without a valid token), for `POST /topics/{topic}/messages` and `POST /topics/{topic}/messages/batch` (a batch counts as one request). |
| `ratelimit.consume.rps` | `TABA_RATELIMIT_CONSUME_RPS` | no limit | Requests per second, per token (or per IP, without a valid token), for `GET /topics/{topic}/messages`, `PUT /topics/{topic}/messages/{id}/visibility` (invisibility) and `DELETE /topics/{topic}/messages/{id}` (ack), and the batches `POST /topics/{topic}/messages/ack` and `/visibility` (one request each). |
| `ratelimit.admin.rps` | `TABA_RATELIMIT_ADMIN_RPS` | no limit | Requests per second, per token (or per IP, without a valid token), for `POST/GET/PATCH/DELETE /topics` and `/topics/{topic}`, and `/tokens`; and, per IP, for `/node/drain`, `/node/backup/flush`, `/cluster/backup/flush` and `/cluster/stop`. |
| `ratelimit.ops.rps` | `TABA_RATELIMIT_OPS_RPS` | no limit | Requests per second, per IP, for `/health/cluster?scope=cluster` and `/metrics/topics`. `/health/live`, `/health/ready`, `/metrics` and `/health/cluster?scope=node` are exempt. |
| `ratelimit.burst` | `TABA_RATELIMIT_BURST` | `ceil(rps)` of each category | Size of the overshoot allowed above the rate (e.g. token bucket), to absorb short peaks without rejecting requests. Applies to each counter, token or IP. |
| `client-ip.headers.enabled` | `TABA_CLIENT_IP_HEADERS_ENABLED` | **true** | Uses the headers below to find the client IP behind a load balancer; `false` uses only the connection address. Only matters for calls counted per IP (without a valid token) and for `operations.allowed-ips`. |
| `client-ip.headers` | `TABA_CLIENT_IP_HEADERS` | **X-Forwarded-For** | List, in order, of headers consulted; the first present applies and, in it, the first address. |
| `client-ip.trusted-proxies` | `TABA_CLIENT_IP_TRUSTED_PROXIES` | empty (header accepted from any origin) | List of IPs/CIDR of the load balancers or proxies whose IP headers are accepted. Empty: accepts from any origin (the service must stay in a secure layer). Applies to the rate limit and to `operations.allowed-ips`. |

## Optional S3 backup

The feature turns on with `backup.s3.bucket`; without it none of this exists. How it works: [33-s3-backup.md](33-s3-backup.md).

| Key | Variable | Default | What it does |
|---|---|---|---|
| `backup.s3.bucket` | `TABA_BACKUP_S3_BUCKET` | no value (**feature off**) | The bucket. When defined, turns the backup on. |
| `backup.s3.region` | `TABA_BACKUP_S3_REGION` | no value | The region. Without it the SDK uses the default AWS chain (`AWS_REGION`, profile); with `backup.s3.endpoint` and no region, `us-east-1` applies. |
| `backup.s3.endpoint` | `TABA_BACKUP_S3_ENDPOINT` | no value (AWS) | The address of a compatible S3 (SeaweedFS, MinIO, Ceph), such as `http://seaweedfs:8333`. |
| `backup.s3.prefix` | `TABA_BACKUP_S3_PREFIX` | **taba** | The base prefix of all objects in the bucket. Several clusters can share a bucket with different prefixes. |
| `backup.s3.access-key` | `TABA_BACKUP_S3_ACCESS_KEY` | no value | The access key. **Optional:** without it (and without the secret one), the default AWS chain applies (IAM, profile, task role). Always goes with the secret one. |
| `backup.s3.secret-key` | `TABA_BACKUP_S3_SECRET_KEY` | no value | The secret key; never appears in a log or in `Debug`. |
| `backup.s3.path-style` | `TABA_BACKUP_S3_PATH_STYLE` | (from the code) **true** with `endpoint`, **false** without | The bucket in the path (`http://host/bucket/key`) instead of in the host name. MinIO requires it. |
| `backup.delay` | `TABA_BACKUP_DELAY` | **60s** | The message only goes to S3 after this time in the outbox: one confirmed and consumed before **never goes**. |
| `backup.meta.interval` | `TABA_BACKUP_META_INTERVAL` | **60s** | How often the mutable state (delivery, invisibility, ack) becomes a journal. It is the lag (RPO) of the state. |
| `backup.segment.max-bytes` | `TABA_BACKUP_SEGMENT_MAX_BYTES` | **8MB** | The segment closes on reaching this size (`MB` is 2²⁰ bytes, as in `message.max-bytes`). |
| `backup.segment.max-messages` | `TABA_BACKUP_SEGMENT_MAX_MESSAGES` | **5000** | The segment closes on reaching this number of messages. |
| `backup.segment.max-age` | `TABA_BACKUP_SEGMENT_MAX_AGE` | **60s** | The segment closes on reaching this age (from the moment the first message entered it). |
| `backup.heartbeat.interval` | `TABA_BACKUP_HEARTBEAT_INTERVAL` | **15s** | How often the node rewrites `nodes/<id>.json` and observes those of the others. |
| `backup.dead-after` | `TABA_BACKUP_DEAD_AFTER` | **60s** | A node is considered dead by whoever observes when its heartbeat does not change for this time. Must be **greater** than `backup.heartbeat.interval` (with room: several heartbeats). It is also the delay of the exclusion of an unreachable node. |
| `backup.drain.timeout` | `TABA_BACKUP_DRAIN_TIMEOUT` | **30s** | How long the drain, the flush and the pause for a full disk wait for the upload to S3. When exceeded, the node proceeds without S3. The orchestrator's stop deadline must be **greater** than `drain.timeout` + this value. |
| `backup.disk.evict-above` | `TABA_BACKUP_DISK_EVICT_ABOVE` | **85** | Disk use (%) above which the node deletes the body of messages already saved to S3. |
| `backup.disk.evict-to` | `TABA_BACKUP_DISK_EVICT_TO` | **70** | Eviction stops when use falls to this value (%). |
| `backup.disk.pause-at` | `TABA_BACKUP_DISK_PAUSE_AT` | **90** | During flush and drain, the move from memory to disk pauses at this use (%) until eviction frees space. |
| `backup.reconcile.interval` | `TABA_BACKUP_RECONCILE_INTERVAL` | **60s** | How often the manager rewrites the definitions that diverge from the bucket, deletes segments expired by `ttl` and the node cleans dead heartbeats. |
| `backup.restore.lock-ttl` | `TABA_BACKUP_RESTORE_LOCK_TTL` | **60s** | Validity of the restore lock: the holder renews it; stopped for this long, another node takes it. |

## Gateway for the AWS SDKs

The SQS and the SNS protocols are served on **one port**, and each is **off by default**; with both keys off the port does not open. How it works and what is supported: [39-gateway.md](39-gateway.md).

| Key | Variable | Default | What it does |
|---|---|---|---|
| `gateway.sqs.enabled` | `TABA_GATEWAY_SQS_ENABLED` | **false** | Turns on the SQS protocol and, with it, the port of the gateway. |
| `gateway.aws.port` | `TABA_GATEWAY_AWS_PORT` | **9324** | The port of the gateway, for SQS and SNS. It must differ from `api.port`, `cluster.port` and `operations.port` (checked when SQS or SNS is on). A call for the protocol that is off answers `404` with the key that turns it on. |
| `gateway.sqs.public-url` | `TABA_GATEWAY_SQS_PUBLIC_URL` | no value (the `Host` of the request) | The address written in the `QueueUrl` the gateway returns, such as `https://queues.example.com`. The node does not know the load balancer, and some SDKs use the `QueueUrl` as the endpoint of the next call, so behind a balancer set it. Must start with `http://` or `https://`. |
| `gateway.sns.enabled` | `TABA_GATEWAY_SNS_ENABLED` | **false** | Turns on the SNS protocol and, with it, the port of the gateway. It is independent of SQS, but the queues a topic publishes to are SQS queues of the gateway (or Taba queues). |
| `gateway.aws.credentials-file` | `TABA_GATEWAY_AWS_CREDENTIALS_FILE` | no value | JSON file with the access keys of the applications: `{"<accessKeyId>": {"secret": "...", "token": "tb_..."}}`. The same file serves the SQS and the SNS gateways. The gateway checks the SigV4 signature with the `secret` and acts with the permissions and prefixes of the Taba `token`. It is read again every `auth.reload-interval`; a file that cannot be read when the node starts stops the start. With the Taba authentication off, no file is needed and no signature is checked. |

## Streams

The `stream` topics ([53-streams.md](53-streams.md)): the partitions' logs, their replication by fetch and the consumer groups.

| Key | Variable | Default | What it does |
|---|---|---|---|
| `stream.partitions.default` | `TABA_STREAM_PARTITIONS_DEFAULT` | **1** | Partitions of a stream created without `partitions`, from 1 to 1000. |
| `stream.segment.max-bytes` | `TABA_STREAM_SEGMENT_MAX_BYTES` | **256MB** | A partition's segment closes at this size (from 4KB to 2GB). |
| `stream.segment.max-age` | `TABA_STREAM_SEGMENT_MAX_AGE` | **7d** | A segment also closes when its first write is this old, so the retention by `ttl` can remove it. |
| `stream.index.interval-bytes` | `TABA_STREAM_INDEX_INTERVAL_BYTES` | **4KB** | Bytes of a segment between two entries of its indexes. |
| `stream.retention.interval` | `TABA_STREAM_RETENTION_INTERVAL` | **5m** | How often `ttl` and `maxBytes` remove the old segments of every partition. |
| `stream.flush.interval` | `TABA_STREAM_FLUSH_INTERVAL` | no value | `fsync` of every partition at this interval. Without it, only when a segment closes and on the drain: the durability comes from the replicas. |
| `stream.fetch.max-bytes` | `TABA_STREAM_FETCH_MAX_BYTES` | **1MB** | Bytes per partition that a read and a replica's fetch bring. |
| `stream.fetch.wait` | `TABA_STREAM_FETCH_WAIT` | **500ms** | How long a primary holds a replica's fetch when nothing is new. |
| `stream.replica.lag-max` | `TABA_STREAM_REPLICA_LAG_MAX` | **30s** | A replica whose last fetch is older than this does not count in the quorum. |
| `stream.lease.timeout` | `TABA_STREAM_LEASE_TIMEOUT` | **30s** | How long a member of a consumer group keeps its partitions (and stays a member) without a `GET`. |
| `stream.commit.interval` | `TABA_STREAM_COMMIT_INTERVAL` | **1s** | How often the primary writes the groups' committed offsets to disk. |
| `stream.group.retention` | `TABA_STREAM_GROUP_RETENTION` | **7d** | A group with no member, no lease and no commit for this long is forgotten. |
| `stream.compaction.interval` | `TABA_STREAM_COMPACTION_INTERVAL` | **5m** | How often each node compacts its copy of the compacted streams ([53](53-streams.md#compaction)). Above zero. |
| `stream.compaction.tombstone-retention` | `TABA_STREAM_COMPACTION_TOMBSTONE_RETENTION` | **24h** | How long a tombstone stays before a later pass removes it. |

## Transactions

The transactions of the client API, of the Kafka producers and of the AMQP channels ([55-transactions.md](55-transactions.md)).

| Key | Variable | Default | What it does |
|---|---|---|---|
| `transactions.max-operations` | `TABA_TRANSACTIONS_MAX_OPERATIONS` | **1000** | Operations of one transaction, from 1. A publication on a distributor counts one per queue and stream it reaches. Through AMQP, the channel closes with `406` at the operation that passed. |
| `transactions.max-bytes` | `TABA_TRANSACTIONS_MAX_BYTES` | **5MB** | The bodies of one transaction together. They go in the record of the decision: at most two thirds of `api.batch.max-bytes`; without a value of its own, it follows a smaller one. |
| `transactions.timeout.default` | `TABA_TRANSACTIONS_TIMEOUT_DEFAULT` | **60s** | How long the commit of an AMQP channel waits for the outcome before the connection closes with `541`. At most `transactions.timeout.max`. |
| `transactions.timeout.max` | `TABA_TRANSACTIONS_TIMEOUT_MAX` | **15m** | The largest `transaction.timeout.ms` a Kafka producer may ask for. An open transaction holds back the readers of its partitions for up to this long. |
| `transactions.retention` | `TABA_TRANSACTIONS_RETENTION` | **1h** | How long the outcome of a transaction is remembered by its `id`; an older `id` is refused. At least 60 s and at most `transactions.producer-id.expiration`. |
| `transactions.producer-id.expiration` | `TABA_TRANSACTIONS_PRODUCER_ID_EXPIRATION` | **24h** | A producer that writes nothing for this long is forgotten by the partition. |
| `transactions.transactional-id.expiration` | `TABA_TRANSACTIONS_TRANSACTIONAL_ID_EXPIRATION` | **7d** | A Kafka `transactional.id` idle for this long is forgotten. |

## AMQP 0-9-1 gateway

The AMQP 0-9-1 protocol of RabbitMQ clients, on its **own port**, **off by default**. The password of a connection is a Taba token. How it works and what is supported: [39-gateway.md](39-gateway.md#amqp-0-9-1).

| Key | Variable | Default | What it does |
|---|---|---|---|
| `gateway.amqp.enabled` | `TABA_GATEWAY_AMQP_ENABLED` | **false** | Turns on the AMQP gateway and opens its port. |
| `gateway.amqp.port` | `TABA_GATEWAY_AMQP_PORT` | **5672** | The AMQP port. It must differ from the other ports of the node (checked when the gateway is on). |
| `gateway.amqp.tls-port` | `TABA_GATEWAY_AMQP_TLS_PORT` | **5671** | The AMQPS port, opened only with the certificate and the key below. |
| `gateway.amqp.tls.cert-file` | `TABA_GATEWAY_AMQP_TLS_CERT_FILE` | no value | PEM certificate (with its chain) of AMQPS on the node. Set together with the key; read when the node starts. The recommended place for TLS is still the load balancer. |
| `gateway.amqp.tls.key-file` | `TABA_GATEWAY_AMQP_TLS_KEY_FILE` | no value | PEM private key of that certificate. |
| `gateway.amqp.max-connections` | `TABA_GATEWAY_AMQP_MAX_CONNECTIONS` | **10000** | The most AMQP connections a node holds; one more is refused. Above 0. |
| `gateway.amqp.accept-rate` | `TABA_GATEWAY_AMQP_ACCEPT_RATE` | **200** | New connections per second a node accepts; a burst above it is refused. |
| `gateway.amqp.frame-max` | `TABA_GATEWAY_AMQP_FRAME_MAX` | **131072** | The largest frame proposed in `connection.tune`, from 4096 to 1048576 (RabbitMQ's default). |
| `gateway.amqp.heartbeat` | `TABA_GATEWAY_AMQP_HEARTBEAT` | **60s** | The heartbeat proposed in `connection.tune`; a connection silent for two of them is closed. A proxy in front needs idle timeouts above it. |
| `gateway.amqp.prefetch-max` | `TABA_GATEWAY_AMQP_PREFETCH_MAX` | **1000** | The credit of a consumer whose `basic.qos` is `0` (unlimited) or above it. Above 0. |
| `gateway.amqp.max-inflight` | `TABA_GATEWAY_AMQP_MAX_INFLIGHT` | **10000** | The most unacknowledged messages one connection holds, over all its channels. |
| `gateway.amqp.consumer-timeout` | `TABA_GATEWAY_AMQP_CONSUMER_TIMEOUT` | **30m** | How long a delivery may stay unacknowledged; then the channel closes with `406` and the message goes back (RabbitMQ's `consumer_timeout`). |

## Kafka gateway

The Kafka protocol, on its **own port**, **off by default**, over the stream topics ([53-streams.md](53-streams.md)). With the authentication on, a client authenticates with SASL/PLAIN and a Taba token as the password. How it works and what is supported: [39-gateway.md](39-gateway.md#kafka).

| Key | Variable | Default | What it does |
|---|---|---|---|
| `gateway.kafka.enabled` | `TABA_GATEWAY_KAFKA_ENABLED` | **false** | Turns on the Kafka gateway and opens its port. |
| `gateway.kafka.port` | `TABA_GATEWAY_KAFKA_PORT` | **9092** | The Kafka port. It must differ from the other ports of the node (checked when the gateway is on). |
| `gateway.kafka.advertised-address` | `TABA_GATEWAY_KAFKA_ADVERTISED_ADDRESS` | no value | `host:port` every node gives in `Metadata` as the one broker, where the clients connect after the bootstrap: the load balancer in front of the nodes. Without it, the address the port was bound to (`localhost` when it is `0.0.0.0`), which only works for one node reached directly. |
| `gateway.kafka.tls-port` | `TABA_GATEWAY_KAFKA_TLS_PORT` | **9093** | The port of Kafka over TLS, opened only with the certificate and the key below. |
| `gateway.kafka.tls.advertised-address` | `TABA_GATEWAY_KAFKA_TLS_ADVERTISED_ADDRESS` | no value | The advertised address of the TLS port, as above. |
| `gateway.kafka.tls.cert-file` | `TABA_GATEWAY_KAFKA_TLS_CERT_FILE` | no value | PEM certificate (with its chain) of the TLS port. Set together with the key; read when the node starts. The recommended place for TLS is still the load balancer. |
| `gateway.kafka.tls.key-file` | `TABA_GATEWAY_KAFKA_TLS_KEY_FILE` | no value | PEM private key of that certificate. |
| `gateway.kafka.max-connections` | `TABA_GATEWAY_KAFKA_MAX_CONNECTIONS` | **10000** | The most Kafka connections a node holds; one more is closed. Above 0. |
| `gateway.kafka.accept-rate` | `TABA_GATEWAY_KAFKA_ACCEPT_RATE` | **200** | New connections per second a node accepts; a burst above it is closed. |
| `gateway.kafka.max-request-bytes` | `TABA_GATEWAY_KAFKA_MAX_REQUEST_BYTES` | **100MB** | The largest request read (Kafka's `socket.request.max.bytes`), from 1MB to 2GB; a larger one closes the connection. |
| `gateway.kafka.max-inflight` | `TABA_GATEWAY_KAFKA_MAX_INFLIGHT` | **16** | Requests of one connection handled at the same time; the answers still go in the order of the requests. Above 0. |
| `gateway.kafka.auto-create-topics` | `TABA_GATEWAY_KAFKA_AUTO_CREATE_TOPICS` | **false** | Whether a `Metadata` request that allows it creates a missing topic as a stream (Kafka's `auto.create.topics.enable`, whose default there is `true`). |

## Fixed limits (not configuration)

The ranges of `ttl`, `maxDeliveries`, `idleTimeout`, names, tags, prefixes and the `waitTime` of 0 to 20 s are **fixed** in the code: see [19-errors-and-limits.md](19-errors-and-limits.md).

## Sources and evidence

- `config/params/mod.rs` (all the keys and the defaults of the table), `config/mod.rs` (the typed `Config` and the validations), `config/source/mod.rs` (precedence and value conversion), `config/otlp.rs` (`OTEL_*`), `cluster/service/mod.rs` and `cluster/sync/mod.rs` (the defaults "from the code"), `http/ratelimit/mod.rs` (the default burst).
- Use cases: UC-CFG (configuration and startup validations); see [26a](26a-implemented-use-cases.md). Tests: `config/tests.rs`, `config/params/tests.rs`, `config/source/tests.rs`, `tests/startup.rs`.
- History: `10-configuracao.md`.
