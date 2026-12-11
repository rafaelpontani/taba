---
title: Roadmap
summary: What is already ready (version 0.1) and what comes next, in milestones — versioning of the client contract, other connectors, publishing, Kubernetes, operation, performance, the most used RabbitMQ and Kafka features — and the open tasks of each area, each with its code.
type: reference
status: partial
verified-on: 2026-12-10
sources: [connectors/README.md, doc/en-US/30-decisions.md]
---

# Roadmap

> This is the **plan of next steps**, with only what is **open** (what is done is summarized in "Where we are"). Each task has a code (`PRB-…` for a problem or limit with a proposal, `D…` for a design choice still to make), which the technical documents cite; what has already been decided is in [30-decisions.md](30-decisions.md). Project rule: a finished task leaves this page in the same commit, and what it decided goes to 30 and to the technical document; a limit that stays is written in the technical document of the feature. A code is never reused.

## Where we are: version 0.1

**0.1 closes** when a person starts a three-node cluster with one command, uses the API through `taba-cli` in a terminal and through a C# console application. The first five steps closed it (a sixth, the OpenAPI contract, came after); all are **done**:

| Step | State |
|---|---|
| 1 — `taba-cli`, the first connector (commands, profiles, TUI, Docker image, binaries for 6 platforms) | ✅ |
| 2 — Docker and Compose (`Dockerfile`, three-node `docker-compose.yml`, sample HAProxy, `taba init`) | ✅ |
| 3 — C# connector (nine operations, `subscribe`, dependency injection, unit and integration tests) | ✅ |
| 4 — C# console example (`examples/csharp-console/`) | ✅ |
| 5 — End-to-end validation (`docker/validate.sh`: cluster, `taba-cli`, nodes going down and coming back, no message loss) | ✅ |
| 6 — OpenAPI contract (client and monitoring APIs), generated from the routes, served by each node with an interface at `/docs`, and published in `openapi/` | ✅ |

The whole **server** is also ready (node, cluster, FIFO, volatile, distributor, tokens, mTLS, observability) and the **CI/CD** with automatic versioning ([27-ci-cd.md](27-ci-cd.md)).

> ⚠️ **Caveats** (found while documenting): losing **two nodes in a row** locks the cluster (the forced exclusion of milestone 4 is the way out); `scope=cluster` of the topic metrics of the operations API does not aggregate across nodes (the aggregation of milestone 4).

## Milestones

The order is a **proposal**; milestones 1 and 2 do not depend on each other.

### Milestone 1 — Client API contract

| Item | Detail | Closes |
|---|---|---|
| **Versioning policy in the paths** ⬜ | The OpenAPI documents exist ([15](15-api-overview.md)); what is left is deciding the policy of the prefix (today there is no `/v1`) **before** the other connectors fix the paths | RF-22 |
| **Conformance suite** 🟡 | `connectors/contract/` ✅: the scenarios (`core.scn` and the cross-language ones), the drivers of the eight connectors and a one-node Taba in Docker ([21-connectors.md](21-connectors.md#the-contract-tests), D183). Missing ⬜: the fixtures (request/response pairs) and the JSON reader test documents | UC-CNT (level `K`) |

### Milestone 2 — The other connectors

In phases ([21-connectors.md](21-connectors.md)); phases 2, 3 and 4 **do not depend on each other**, only on 1:

| Phase | Languages | Note |
|---|---|---|
| 1 — Reference | **Python** (the most readable) and **Java** (the oldest base) ✅ | Stress the design at both ends. Ready (D68.2) with the contract tests (D183); published on PyPI (D230) and Maven Central (D242) |
| 2 — C core | **C** (`libtaba`) and **C++** (C++03 header over `libtaba`) ⏸ | Deferred with no date (D68.4); see "Out of scope (for now)" |
| 3 — Platforms | **Node.js** ✅ and **Go** ✅ | Node.js ready (D68.2); Go ready (D68.3) |
| 4 — Remaining | **PHP** ✅ and **Ruby** ✅; in **Rust**, the `async` form | PHP and Ruby ready (D68.3); publishing missing (PRB-079) |
| 5 — Integration | The scenarios pass on **all** against the real Taba ✅ (`connectors/contract/run.sh`, D183); usage examples fill the README table ⬜ | Depends on milestone 1 |

When phase 2 resumes: confirm the base versions the rule of [21-connectors.md](21-connectors.md) gives for C (C89 with `libcurl` 7.34) and C++ (C++03), and settle in the prototype the one of `async` Rust (1.70 is an estimate) (D68).

### Milestone 3 — Publishing

| Item | Detail |
|---|---|
| Packages 🟡 (PRB-079) | nuget.org (`Taba.*`), crates.io (`taba-client`, `taba-cli`) npm (`taba-client`, D229), PyPI (`taba-client`, D230) and RubyGems (`taba-client`, D232) automated in `release.yml` by Trusted Publishing, Maven Central (`io.github.rafaelpontani:taba-client`, D242) by a token and a GPG signature, and the Go module by a tag `connectors/go/vX.Y.Z` (D231), turned on by the `PUBLISH_CRATES`, `NUGET_USER`, `CONNECTOR_NPM`, `CONNECTOR_PYPI`, `CONNECTOR_RUBYGEMS`, `CONNECTOR_MAVEN` and `CONNECTOR_GO` variables ([27-ci-cd.md](27-ci-cd.md#publishing-and-metadata)); Packagist (PHP) is missing (PHP, `taba/client`): a read-only mirror repository with `composer.json` at the root, made by `git subtree split` at each Release, and the package with the Release version, like the others (D70.1, D70.2); creating the mirror and the package is the owner's job; meanwhile the files are attached to the Release (D70.3). **They cannot be deleted** |
| Images ✅ | Docker Hub and GHCR, with the same digest on every tag ([27-ci-cd.md](27-ci-cd.md#docker-tags-and-floating-tags)) |
| Public repository ⬜ | Today private; the definitive publication is the owner's decision |

### Milestone 4 — Operation in production

| Item | Detail | Closes |
|---|---|---|
| **Kubernetes** 🟡 | Helm chart done and tested on kind ([34-helm-chart.md](34-helm-chart.md)); missing: validation on a real cluster (probes, stop with drain, internal `Service` of the cluster port) and publishing the chart | RNF-10 |
| **Forced exclusion** ⬜ | Losing two nodes in a row locks the cluster (`quorum-lost`): one node is left, the exclusion of the second does not take effect and the restarted ones do not join again. A manual exclusion route to unlock it (today the way out is restarting everything; the cluster resume restores what was on disk), or a table per epoch; see "Future evolution" of the cluster protocol | C |
| **Stable ID between lives** ⬜ | Reuse the ID of a node that comes back to resynchronize only the delta, without bringing back the out-of-date node (D176) | Cluster resume |
| **Write to disk at commit** ⬜ | Write to disk on confirmation, to also preserve what was only in memory in a total fall (D176) | Cluster resume |
| **Backup and restore** 🟡 | ✅ Done: optional S3 backup (segments, journal, definitions, heartbeat, restore, eviction, flush, cluster stop; [33-s3-backup.md](33-s3-backup.md)). ⬜ Missing: compact the journal with a periodic *snapshot* per topic (PRB-053), recover earlier the segments of a primary that stopped being one, computing their life from the footers and journals (PRB-054), restore per topic in parallel, filtering by the ring while reading (PRB-055), write the tombstone and the revocation to a durable `outbox` so that definitions removed with the manager down do not come back (PRB-056), a light index of ids per segment for the search after an exclusion by death and for the scan at start, which today read the whole bucket of the topic (PRB-057, PRB-065), validate against a real MinIO/AWS (today's test uses a fake S3 over HTTP) and measure publishing latency with and without S3 | Finding J |
| **Aggregation of topic metrics across nodes** ⬜ | The client API's `/stats/topics…` already joins the cluster (D156), but the operations API's `/metrics/topics*` with `scope=cluster` is still the view of one node; and the latency percentiles and the largest group of the consolidated view are the maximum of the nodes. The internal route and the `fan-out`, with the histograms and the group lists across nodes | A, PRB-059 |
| **Benchmarks** 🟡 | ✅ Done: the local comparative script `bench/run.sh` (OMB in Docker against Kafka, Redpanda, RabbitMQ and NATS JetStream; [38-benchmarks.md](38-benchmarks.md)). ⬜ Missing: a published `standard` run, the three-node cluster measurement and the regression benchmark in CI | RNF-02 |

### Milestone 5 — Performance and cost per message

The goal is twice the throughput of the brokers of the same class (RabbitMQ, NATS) on the same machine, with Kafka only as a reference (D195); measured with `bench/run.sh` ([38-benchmarks.md](38-benchmarks.md)). Each item is measured before and after:

| Code | Task |
|---|---|
| **PRB-087** | On three nodes Taba consumes 1.8 times RabbitMQ (goal: 2 times; on one node it already does). Profile the CPU per message on a node of a cluster; make delivery cheaper (choose, apply and count a `GET` in a single take of the topic; the log of deleted messages without a random index per row); then the `backlog-1kb` and `failover-1kb` workloads against RabbitMQ, and NATS on a machine whose disk makes fsync cheap |
| **PRB-082** | On a saturated node, `consume` and `ack` wait behind the publications (each message costs three HTTP requests, one `ack` per message). Measure, one at a time: an `ack` of several messages in one request (additive), batch publishing, and precedence of `consume`/`ack` over publications when the node saturates (`bench/run.sh --systems taba --workloads simple-1kb`) |
| **PRB-086** | A 1 KB message costs 900 to 1,060 bytes beyond the body (`tests/memory_cost.rs`), and `memory.limit` counts only the body. A single copy of the id shared by the maps, the content type interned, the rarely used fields of `MessageMeta` out of the hot record, a map with fuller leaves; `memory.limit` counting the whole cost; run the `consume` profile again (a backlog of one million messages) |
| **PRB-083** | The calls between nodes that are not message operations are still JSON (forwarding of calls, sync, recovery and restore lists in NDJSON with base64, control routes, the channel). Move them to protobuf (decided, D186), the lists first, the channel last |
| **PRB-091** | On a small machine, three nodes at the maximum rate take the host to its limit and the Docker virtual machine stops for a second. Leave cores to the host in the plan of `bench/run.sh` (at most the physical cores minus one, or a warning); find the write burst around 140 s (suspect: the WAL checkpoint of the topic database) |
| **PRB-019** | Demoting the middle message (`nth(len/2)`) and checking the ready ones when `maxDeliveries` changes scan the topic's memory with the lock held: an ordered structure with position |
| **PRB-025** | `diskBytes` adds up the bodies with one query per topic at each read of `/metrics/topics*` (and at each scrape in `by-tags` and `per-topic` mode): the sum in memory per topic, updated on write and removal; then `taba.storage.disk.usage` |
| **PRB-039** | Listing the ids of a block scans the in-memory map of the whole topic at each slice: an index by position in memory |
| **PRB-093** | A delayed message counts as in flight until it is released (it weighs in fair delivery and is missing from `visibleMessages`): count it apart in the index and the statistics, like SQS's `ApproximateNumberOfMessagesDelayed`, when a real load publishes many delayed messages |

### Milestone 6 — Documentation and repository

| Item | Detail |
|---|---|
| **Root language** ✅ | `README.md` and `AGENTS.md` in **en-US**, pointing to `doc/README.md` (which lists the documentation of each language) |
| **`uc_coverage` reading the new catalogues** ✅ | It reads the cards of `26a`/`26b` |
| **Catalogue generator** ⬜ (E) | The use case catalogues (26a/26b) and the decisions (30) are maintained by hand, and the scoreboard only changes when someone updates it: a generator that reads the cards and the `/// UC:` lines and regenerates both catalogues in both languages |
| **Use cases of the tutorials** ⬜ (PRB-124) | The programs of tutorials 47 to 51 run against a node, but no card describes them: one card per tutorial, in a new area, cited by a line of `connectors/examples/run.sh`, with `uc_coverage` reading the `.sh` files of `connectors/examples/` |
| **VitePress without `overrides`** ⬜ (PRB-125) | The site forces Vite 6.4.6 under VitePress 1.6.4 (Vite 5 has open advisories): remove the `overrides` when a final VitePress 2 is out and check the build, the language switch and the code tabs in the browser |
| **Diagrams of this documentation** ✅ | The 31 spots are drawn (index in [24-conventions.md](24-conventions.md#diagram-index)); the source is the Archify JSON |
| **Automatic verification** ⬜ (F) | `verificar.mjs` only knows `doc/pt-BR/` (routes, keys and codes cited only in the en-US text are not checked): run it per language and put both checkers in a PR job ([27-ci-cd.md](27-ci-cd.md)) |
| **Integration job in CI** 🟡 | The contract tests of the connectors run in `ci.yml` on every pull request to `release` ✅; `connectors/csharp/scripts/integration.sh` and `validate.sh` are still only by hand ⬜ |
| **Translations** 🟡 | ✅ `doc/en-US/` mirrors `doc/pt-BR/`. ⬜ Other language folders next to them; every change goes to all ([24-conventions.md](24-conventions.md#documentation-in-several-languages)) |

### Milestone 7 — Stream topics

The stream type ([53-streams.md](53-streams.md), D287 to D309). Phases 1 to 5 are done in the server ✅: the partition log on disk, publication and reading by offset on one node and through a distributor, replication by fetch with the quorum, the ring (joins, drain, restart) and the consumer groups. Phases 6 to 9 are done ✅: the Rust and C# connectors and the tools, the Kafka gateway ([39-gateway.md](39-gateway.md#kafka), D321 to D325) and the RabbitMQ stream queues ([39-gateway.md](39-gateway.md#stream-queues), D326). What is left, in order:

| Phase | Detail | Closes |
|---|---|---|
| 6 — Connectors and tools ✅ | Rust and C# connectors (D294), `taba-cli`, Terraform, Pulumi, the Helm chart and `validate.sh` | — |
| 7 — Kafka gateway ✅ | The Kafka protocol on a port of the node, with the contract of six languages run against Kafka 3.9 and 4.1 and against Taba; producing to a distributor stays open (D303, PRB-147) | — |
| 8 — RabbitMQ streams ✅ | `x-queue-type: stream` in the AMQP gateway (D302, D326), with `streams.scn` in the contract of the six languages | PRB-148 |
| 9 — S3 backup and tiered storage ✅ | The streams in the backup, tiered storage and compaction by key (D327 to D330) | PRB-149, PRB-150, PRB-151, PRB-152 |
| 10 — Final benchmark 🟡 | ✅ The OMB against the Kafka gateway and against Kafka, on one and three nodes ([38-benchmarks.md](38-benchmarks.md)). ⬜ The Taba OMB driver in stream mode and the stream operations of the other six connectors | PRB-131, PRB-135, PRB-136, PRB-137, PRB-155 |

### Milestone 8 — The most used RabbitMQ and Kafka features

What an application written for RabbitMQ or Kafka uses most often and the gateways still refuse or do not serve ([39-gateway.md](39-gateway.md#differences-from-rabbitmq), [39-gateway.md](39-gateway.md#differences-from-kafka)), from a survey of 2026-12-08 (RabbitMQ 4.3/4.4, Kafka 4.2). There is no public survey with the use of each feature, so the **value** is a judgement from what frameworks and common tools need by default: **0 to 10** for a Taba user or customer (10: without it most applications of that protocol do not move). The **difficulty** is a first estimate: **low** (days, one module), **medium** (one to two weeks, a few modules and the contract tests), **high** (weeks, the engine or the cluster) or **very high** (months, a new subsystem). Each item becomes a plan in `doc/plans/` on its working branch before it starts; the "Code" column is the identifier of the item, and what is still open in each one is [below the table](#still-open-in-the-items-of-milestone-8).

| # | Item | Protocol | Difficulty | Value | Plan | Code |
|---|---|---|---|---|---|---|
| 1 | **`x-delayed-message` exchange** ⬜ | AMQP | Low | 7 | The header `x-delay` (ms) becomes the `delaySeconds` of the publication ([12-delivery.md](12-delivery.md#delayed-publication)), rounded up; the exchange is a distributor with the type of `x-delayed-type`; `check-amqp` stops refusing it; a scenario in `reference/` and `taba/` for the six drivers | D355 |
| 2 | **Batch compression** ⬜ | Kafka | Medium | 9 | Decompress gzip, snappy, lz4 and zstd on `Produce`, check and store the records uncompressed (the format on disk does not change, D291); later, keep the compressed batch and decompress only for the JSON API and the compaction; the OMB with `compression.type=lz4` and `zstd` | D349 (D307) |
| 3 | **Administration APIs of groups and configurations** ⬜ | Kafka | Medium | 8 | `ListGroups`, `DescribeGroups`, `DescribeConfigs` and `OffsetForLeaderEpoch` from what `partitions` and the topic already have; then `DeleteRecords`, `AlterConfigs` and `DescribeCluster`; `kafka-consumer-groups.sh`, Kafka UI and a lag exporter in the contract | PRB-145 |
| 4 | **Delayed retry with TTL and dead-letter** ⬜ | AMQP | Medium | 8 | `x-message-ttl` below 60 s and the per-message `expiration`; an expired message goes to the dead-letter queue (`x-dead-letter-exchange` on expiry) instead of being deleted; the classic "wait queue" pattern as a scenario | D354 |
| 5 | **Kafka Connect and Schema Registry on Taba** ⬜ | Kafka | Medium | 7 | A contract test that runs Kafka Connect (distributed mode, internal compacted topics) and a schema registry (Confluent, Karapace or Apicurio) against the gateway; fix what they need, starting with item 3 | D351 |
| 6 | **Direct reply-to** ⬜ | AMQP | Medium | 6 | `amq.rabbitmq.reply-to` as a volatile queue of the connection, reached from any node; a reply to a connection that closed is dropped, as in RabbitMQ; RPC scenarios of MassTransit, NServiceBus and Celery | D357 |
| 7 | **Several virtual hosts** ⬜ | AMQP | Medium | 5 | A vhost becomes a prefix of the topic names (`<vhost>.` with the rule of [names](39-gateway.md#names)), and a token reaches only the vhosts its prefixes allow; `/` stays without a prefix | D360 |
| 8 | **Queue length limit** (`x-max-length`, `x-max-length-bytes`, `x-overflow`) ⬜ | AMQP | Medium | 5 | The count of the queue (approximate in a cluster) checked at publication: `reject-publish` refuses (`basic.nack`), `drop-head` removes the oldest; the tolerance of the count written down | D359 |
| 9 | **SASL/SCRAM, OAUTHBEARER and mTLS** ⬜ | Kafka | Medium | 4 | SCRAM-SHA-256/512 with keys derived from the token when it is created (only new tokens); mTLS mapping a certificate to a token; OAUTHBEARER together with OIDC (out of scope today) | D352 |
| 10 | **Flexible versions and fetch sessions** ⬜ | Kafka | Medium | 5 | The flexible encoding (KIP-482) for every API served and fetch sessions (KIP-227); a prerequisite for item 12 and protection against clients that drop the old versions | PRB-143 |
| 11 | **Single active consumer** ⬜ | AMQP | High | 5 | A lease per queue in the cluster: one consumer receives, the others wait and take over when it leaves | D358 |
| 12 | **Share groups (KIP-932)** ⬜ | Kafka | High | 5 | `ShareGroupHeartbeat`, `ShareFetch` and `ShareAcknowledge` over a stream, with an acquisition lock per offset and the count of attempts; after item 10 | D353 |
| 13 | **Message priorities** ⬜ | AMQP | High | 6 | `x-max-priority` up to 32 levels (as quorum queues in RabbitMQ 4.3): the delivery index ordered by priority and then by age, on every owner; not on FIFO | D356 |
| 14 | **MQTT 3.1.1 and 5.0** ⬜ | MQTT | High | 6 | A gateway on the base of the AMQP one (D250): sessions, QoS 0 and 1, retained messages, wildcards over distributors | D362 |
| 15 | **Transactions and exactly-once** ⬜ | Kafka | Very high | 7 | Transaction coordinator, control batches, `read_committed`, transactional offset commit; Kafka Streams `exactly_once_v2`, Flink and Debezium in the contract | D350 (D295) |
| 16 | **Shovel and federation** | AMQP | Very high | 3 | Depends on multi-region (out of scope below) | D361 |

Suggested order: 1, 2, 3 and 4 first (the most value per effort: the delayed retry of RabbitMQ, which most applications use, and what stops a Kafka application or its operators on the first day), then 5 to 10, then the items that change the engine (11 to 15).

#### Still open in the items of milestone 8

- **1 (D355):** the plugin delays the routing and Taba delays the delivery, so a binding made during the wait is not reached; a FIFO destination refuses the delay.
- **2 (D349):** first decompress in `Produce` (`flate2`, `snap`, `lz4_flex` and a zstd decoder), spending CPU and disk; keep the batch compressed only if disk weighs more than CPU in the OMB measurement.
- **4 (D354):** a new `deadLetterOnExpiry` of the topic, on by default only in queues declared through AMQP; the cost of the expiry sweep with short TTLs is open.
- **5 (D351):** depends on item 3 (Connect reads the configuration of its internal topics with `DescribeConfigs`).
- **6 (D357):** the queue name encodes the node and the connection, so that a reply published on any node reaches it.
- **9 (D352):** SCRAM only for tokens created afterwards (the keys derive from the token at creation); OAUTHBEARER waits for OIDC.
- **11 (D358):** how a lease per queue fits with the delivery of a queue spread over several owners.
- **12 (D353):** the share APIs only exist in flexible versions (item 10).
- **13 (D356):** each owner delivers its highest priority message first, not the cluster's (the same approximation as the order of a queue).
- **15 (D350):** a plan of its own; transactional producers usually compress (item 2).
- **16 (D361):** decided together with multi-region; until then, a consumer that republishes to another cluster does the same.

## Open tasks by area

What is not in a milestone. Every limit a task would solve is already described in the technical document of the feature.

### Cluster and delivery

| Code | Task |
|---|---|
| **PRB-061** | A node that left by drain is only listed and addressable while the receiving node remembers it (up to 64, in memory): keep them in the node's database, or derive them from the stop list and the S3 heartbeats, so that it can be brought back through the API after a restart |
| **PRB-063** | FIFO deduplication on release ([07-cluster.md](07-cluster.md), section 10.9): (a) widen `fifo.dedup.window` while the cluster restores, or restore the lives before the end of the window; (b) rebuild the provisional list from the messages above the watermark when a new primary takes over the group; (c) hold the FIFO publications until the first query answers |
| **PRB-064** | Cold start ([07-cluster.md](07-cluster.md), section 10.5): (a) the tie-break of the regrouping when two nodes start alone; (b) check the `last_seen` of the lives of the present nodes before moving back the date of the deleted log; (c) keep the tombstones longer than the expected absence of a node |
| **PRB-066** | Probing the old IPs ([07-cluster.md](07-cluster.md), section 10.11): keep probing at a longer interval after `cluster.restore.probe.timeout`, so that two groups that meet later join by themselves |
| **PRB-024** | Rates per group (`publishRate`, `consumeRate`, `ackRate` in `GroupStats`): a window only for the `stats.topics.top-groups` largest groups of each topic, recomputed on the read of `/groups?top=N`, and the rates absent in the others (D92) |

### Observability and API

| Code | Task |
|---|---|
| **PRB-050** | The OTLP export reads only the essentials of the `OTEL_*` variables: read `OTEL_EXPORTER_OTLP_TIMEOUT` and `OTEL_EXPORTER_OTLP_COMPRESSION` in `config/otlp`, the per-signal variables for metrics, and put `trace_id` and `span_id` in the JSON log when the span is sampled |
| **PRB-071** | The permission of each route is only in the OpenAPI description: an `x-required-permission` extension on each operation, with a test that checks it against `need()` in `http/auth` |
| **PRB-072** | The S3 backup reports and the `signals` of a node's status are `object` with no fields in OpenAPI: a `struct` (or a twin in `http/openapi/schemas.rs`) for each |
| **PRB-162** | The status of the gateways does not count messages, only connections and calls: count them where the hook of each protocol is cheap and add `messagesIn`/`messagesOut` to `GET /nodes/{nodeId}/gateways` |

### Connectors and tools

| Code | Task |
|---|---|
| **PRB-080** | The Python `asyncio` client runs the transport on worker threads: measure with many concurrent long pollings; if it matters, an HTTP/1.1 of its own over `asyncio` *streams* |
| **PRB-081** | Node.js and Python retry a call that failed with `ECONNRESET` on a pooled connection the server closed, so a non-FIFO publication already applied could be delivered twice: measure how often; if it matters, `Connection: close` on publications without `deduplicationId`, or retry only idempotent verbs |
| **PRB-101** | The PHP connector does not renew the invisibility while a handler runs (a single thread): an optional renewal by `pcntl_alarm` with `pcntl_async_signals` (PHP 7.1+, not on Windows) |
| **PRB-102** | Ruby's `request_timeout` limits each wait for the response, not the whole call: an HTTP/1.1 of its own over `TCPSocket`, like the Rust connector has |
| **PRB-109** | Only the Go connector administers tokens: the five `/tokens` calls in every connector and a contract scenario with authentication on, when a second connector needs it |
| **PRB-110** | Part of the Pulumi provider is not proven by a program: a minimal program in .NET and in Go in `examples/`, a step in `verify` that installs the published packages (npm, PyPI, NuGet) and runs `pulumi preview`, and the scenarios in a runner that `uc_coverage` reads (UC-IAC-025, 026, 030 to 034) |
| **D223** | The Java SDK of the Pulumi provider, on the first request: `java` in `generate.sh` and `package.sh`, a publishing job to Maven Central (the account and the namespace already exist, D242) and the configuration in [27-ci-cd.md](27-ci-cd.md#pulumi-provider) |
| **D224** | The listing in the Pulumi Registry, after the first final version is published and checked: `docs/_index.md` and `docs/installation-configuration.md` in the mirror and the pull request to `pulumi/registry` |
| **PRB-112** | With `emptyDir`, the node measures the machine's disk, not the volume limit: a key with the volume capacity (for example `storage.capacity`), which the chart would fill with the `sizeLimit` |

### Gateways

| Code | Task |
|---|---|
| **PRB-115** | AMQP pushed deliveries (`basic.consume`) do not count in the rate limit: count each delivery in the token's bucket, with the credit waiting for tokens |
| **PRB-117** | The AMQPS certificate is read only at start: watch the files and swap the acceptor |
| **PRB-120** | The deliveries of an AMQP consumer do not count as use of a volatile queue: the stream core touches the queue at each take |
| **PRB-121** | The `gateway.amqp.*` ceilings are initial values: measure with the `taba-amqp` system of the benchmark and adjust the defaults |
| **PRB-123** | The frameworks over the AMQP clients (Spring AMQP, MassTransit, Celery) are out of the broker suite: `frameworks/amqp/` in `connectors/gateway-contract-broker`, a short test per framework, on RabbitMQ and on Taba |
| **PRB-144** | A Kafka heartbeat through another node is a rebalance: keep the Kafka members in the group of the stream engine (on the primary of partition 0), so that any node answers |
| **PRB-146** | A commit by a Kafka member ends the leases of the native members of the same group: a commit route of the engine that moves the committed offset without ending the leases |
| **PRB-147** | A Kafka client does not produce to a distributor: show a distributor whose targets are all streams as a topic with the partitions of one target, and send the batch to each target |
| **PRB-148** | Each AMQP consumer of a stream queue is a reader of its own of the client API: a session of the stream engine with pushed delivery, like the queues', and the records counted in `queue.declare-ok` |

### Streams

| Code | Task |
|---|---|
| **PRB-136** | A new primary copies before leading, so the writes of its partitions wait for the copy (D290 planned the previous owner leading until the new one caught up). Decide with the benchmark of a join under load: a "leader until ready" step per partition in the ring, or keep the copy and make it fast (PRB-130, PRB-131) |
| **PRB-130** | A node that comes back with an empty disk copies again every partition it owns, all at once: a measured test with a 1 GB log of what travels between the nodes |
| **PRB-131** | The copy of a joining node competes for disk and network with the clients: a copy limit (`stream.replica.catch-up.*`), measured with the benchmark |
| **PRB-135** | With few partitions, one node may lead more than the others: measure in the benchmark and review the choice of primaries if it is the bottleneck |
| **PRB-137** | The fetch between nodes travels as JSON with base64: a binary body with the batches as they are on disk |
| **PRB-138** | `/stats/topics` and the topic metrics see a stream as a distributor: the stream counters (end, committed, group lag) and an answer of its own on the groups route |
| **PRB-139** | The folders of a stream deleted while a node was away stay on its disk: clean them at start and a cold start test with streams in `tests/stream_cluster.rs` |
| **PRB-149** | The bucket of a compacted stream keeps every version: compact in the bucket too, rewriting the old objects from the compacted segments |
| **PRB-151** | A read from the bucket downloads the whole object and the node keeps only the last four: reads by `Range` with a small index per object, or a cache with a size in the configuration |
| **PRB-152** | A partition written again with S3 down, after every copy was lost, stays below the end of the bucket: keep the end of the bucket in the cluster and refuse to lead below it while S3 does not answer |
| **PRB-150**, **PRB-155** | The stream operations (read by offset, groups, `cleanupPolicy`, `localTtl`, `localMaxBytes`, tombstone by name) in the Java, Node.js, Python, Go, PHP and Ruby connectors, in Terraform and in Pulumi, on `connectors/contract/scenarios/stream.scn`; then the stream mode of the driver in `connectors/omb` (milestone 7, phase 10) |
| **PRB-156** | The latency of a stream on three nodes through the Kafka gateway is high (p50 121 ms against 10 ms for Kafka at 10,000 msg/s), with the cause not identified: measure with `bench/profile.sh` on a cluster and repeat with three rounds before changing anything |
| **PRB-157** | The benchmark sometimes does not record the start of the measured phase (`raw/<cell>.t0` empty): find in `bench_wait_measure_start` (`bench/lib.sh`) why the marker is not found |

### Tests, CI and security

| Code | Task |
|---|---|
| **PRB-154** | The AMQP contract drivers in Go and C# sleep 50 ms after a broker error before asking the library whether the channel or the connection closed: wait for the library's close notice in each driver, checked with the broker suites against RabbitMQ and Taba ([KI-046](36f-known-issues.md#ki-046-tests-that-still-depended-on-time)) |
| **PRB-073** | `cargo audit` ignores `RUSTSEC-2026-0387` (`crypto-bigint` 0.5.5, which only SigV4a reaches; the backup signs with SigV4): when `aws-sigv4` depends on `crypto-bigint` >= 0.7.6, `cargo update -p aws-sigv4` and delete the line of `.cargo/audit.toml` |

## Out of scope (for now)

Administration graphical interface; advanced authentication (OAuth/OIDC, per-operation policy); stream processing (reading history again is what a stream topic does, milestone 7); **multi-region** (and with it shovel and federation, D361); the **C** and **C++** connectors (phase 2 of milestone 2, D68.4). Items out of scope may be reassessed.

## Sources and evidence

- `doc/08c-proximos-passos.md` (the steps of 0.1 and the "later"), `doc/08b-pendencias.md` (the pending items per milestone), `connectors/README.md` (the state of the connectors), `21-pipeline-ci-cd.md` and `.github/` (what is missing in CI).
- The ✅/⬜ states were checked against the repository (existence of folders, workflows, manifests) and against real runs described in [23-operations.md](23-operations.md).
