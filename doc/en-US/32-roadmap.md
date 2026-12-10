---
title: Roadmap
summary: What is already ready (version 0.1) and what comes next, in milestones — versioning of the client contract, other connectors, publishing, Kubernetes, operation, the most used RabbitMQ and Kafka features — with the pending items each milestone closes.
type: reference
status: partial
verified-on: 2026-12-08 @ fbafc99
sources: [connectors/README.md, doc/en-US/30-decisions.md, doc/en-US/31-pending-items.md]
---

# Roadmap

> This is the **plan of next steps**, with only what is **open** (what is done is summarized in "Where we are"). The questions and problems cited are in [31-pending-items.md](31-pending-items.md); what has already been decided, in [30-decisions.md](30-decisions.md). Project rule: when closing a pending item, delete the entry and the reference here.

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

> ⚠️ **Caveats of 0.1** (found while documenting, see [31-pending-items.md](31-pending-items.md) "Findings"): stopping the **whole** cluster loses messages and topics; losing **two nodes in a row** locks the cluster; `scope=cluster` of the topic metrics does not aggregate across nodes; seven configuration parameters have no effect.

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

Decisions that must be closed: **D68** (base versions of the languages still to do), **D70.1** and **D70.2** (organization and package names; PHP mirror; independent versions).

### Milestone 3 — Publishing

| Item | Detail |
|---|---|
| Packages 🟡 | nuget.org (`Taba.*`), crates.io (`taba-client`, `taba-cli`) npm (`taba-client`, D229), PyPI (`taba-client`, D230) and RubyGems (`taba-client`, D232) automated in `release.yml` by Trusted Publishing, Maven Central (`io.github.rafaelpontani:taba-client`, D242) by a token and a GPG signature, and the Go module by a tag `connectors/go/vX.Y.Z` (D231), turned on by the `PUBLISH_CRATES`, `NUGET_USER`, `CONNECTOR_NPM`, `CONNECTOR_PYPI`, `CONNECTOR_RUBYGEMS`, `CONNECTOR_MAVEN` and `CONNECTOR_GO` variables ([27-ci-cd.md](27-ci-cd.md#publishing-and-metadata)); Packagist (PHP) is missing (PRB-079); meanwhile the files are attached to the Release (D70.3). **They cannot be deleted** |
| Images ✅ | Docker Hub and GHCR, with the same digest on every tag ([27-ci-cd.md](27-ci-cd.md#docker-tags-and-floating-tags)) |
| Public repository ⬜ | Today private; the definitive publication is the owner's decision |

### Milestone 4 — Operation in production

| Item | Detail | Closes |
|---|---|---|
| **Kubernetes** 🟡 | Helm chart done and tested on kind ([34-helm-chart.md](34-helm-chart.md)); missing: validation on a real cluster (probes, stop with drain, internal `Service` of the cluster port) and publishing the chart | RNF-10 |
| **Forced exclusion** ⬜ | A manual exclusion route to unlock a cluster in `quorum-lost` (today the way out is restarting everything; the cluster resume restores what was on disk); see "Future evolution" of the cluster protocol | Finding C |
| **Stable ID between lives** ⬜ | Reuse the ID of a node that comes back to resynchronize only the delta, without bringing back the out-of-date node (D176) | Cluster resume |
| **Write to disk at commit** ⬜ | Write to disk on confirmation, to also preserve what was only in memory in a total fall (D176) | Cluster resume |
| **Backup and restore** 🟡 | ✅ Done: optional S3 backup (segments, journal, definitions, heartbeat, restore, eviction, flush, cluster stop; [33-s3-backup.md](33-s3-backup.md)). ⬜ Missing: compact the journal (PRB-053), recover earlier the segments of a primary that stopped being one (PRB-054), restore without reading whole segments (PRB-055), delete from the bucket definitions removed with the manager down (PRB-056), validate against a real MinIO/AWS (today's test uses a fake S3 over HTTP) and measure publishing latency with and without S3 | Finding J |
| **Aggregation of topic metrics across nodes** ⬜ | The internal route and the `fan-out` (with `stats.topics.cache-ttl`) | Finding A |
| **Benchmarks** 🟡 | ✅ Done: the local comparative script `bench/run.sh` (OMB in Docker against Kafka, Redpanda, RabbitMQ and NATS JetStream; [38-benchmarks.md](38-benchmarks.md)). ⬜ Missing: a published `standard` run, the three-node cluster measurement and the regression benchmark in CI | RNF-02 |

### Milestone 5 — Close the calibration pending items

The "unblocked" pending items of [31-pending-items.md](31-pending-items.md) are, for the most part, **calibration** or small decisions:

| Group | Items |
|---|---|
| Configuration defaults | **D84** (rate limit), **D90** (topic condition thresholds), **D91** (topic metrics in `/metrics`), **D89** (FIFO deduplication ceiling), **D87** (volatile queue ceiling), **D85** |
| Delivery index memory | **D88**, **PRB-020**: the `delivery.fair.max-groups` default and a ceiling for the FIFO queue and the replica table are missing |
| Drain | **D75** (API drain that exceeds the deadline), **D77**, **PRB-005** (refuses the ack in drain) |
| Security | **D76** (IP filter vs. health checks), **PRB-015** (`X-Forwarded-For` forgeable with an empty list), **PRB-017** |
| Cluster | **D93**, **D99**, **D102**, **D104**, **D109**, **D120**, **PRB-051** (outgoing IP) |
| Observability | **D117**, **D118**, **PRB-026** (process metrics only on Linux), **PRB-050** (OTLP limits), **PRB-025**, **PRB-039** |
| Portability | **D80** (Windows reserved names), **PRB-008** |

### Milestone 6 — Documentation and repository

| Item | Detail |
|---|---|
| **Root language** ✅ | `README.md` and `AGENTS.md` in **en-US**, pointing to `doc/README.md` (which lists the documentation of each language) |
| **`uc_coverage` reading the new catalogues** ✅ | It reads the cards of `26a`/`26b`; a generator that maintains them is still missing ([31-pending-items.md](31-pending-items.md), item E) |
| **Diagrams of this documentation** ✅ | The 31 spots are drawn (index in [24-conventions.md](24-conventions.md#diagram-index)); the source is the Archify JSON |
| **Automatic verification** ⬜ | `node doc/pt-BR/scripts/verificar.mjs` and `verificar-idiomas.mjs` in a PR job ([27-ci-cd.md](27-ci-cd.md)) |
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

What an application written for RabbitMQ or Kafka uses most often and the gateways still refuse or do not serve ([39-gateway.md](39-gateway.md#differences-from-rabbitmq), [39-gateway.md](39-gateway.md#differences-from-kafka)), from a survey of 2026-12-08 (RabbitMQ 4.3/4.4, Kafka 4.2). There is no public survey with the use of each feature, so the **value** is a judgement from what frameworks and common tools need by default: **0 to 10** for a Taba user or customer (10: without it most applications of that protocol do not move). The **difficulty** is a first estimate: **low** (days, one module), **medium** (one to two weeks, a few modules and the contract tests), **high** (weeks, the engine or the cluster) or **very high** (months, a new subsystem). Each item becomes a plan in `doc/plans/` on its working branch before it starts; the open question of each one is in [31-pending-items.md](31-pending-items.md).

| # | Item | Protocol | Difficulty | Value | Plan | Closes |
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

## Out of scope (for now)

Administration graphical interface; advanced authentication (OAuth/OIDC, per-operation policy); stream processing (reading history again is what a stream topic does, milestone 7); **multi-region** (and with it shovel and federation, D361); the **C** and **C++** connectors (phase 2 of milestone 2, D68.4). Items out of scope may be reassessed.

## Sources and evidence

- `doc/08c-proximos-passos.md` (the steps of 0.1 and the "later"), `doc/08b-pendencias.md` (the pending items per milestone), `connectors/README.md` (the state of the connectors), `21-pipeline-ci-cd.md` and `.github/` (what is missing in CI).
- The ✅/⬜ states were checked against the repository (existence of folders, workflows, manifests) and against real runs described in [23-operations.md](23-operations.md).
