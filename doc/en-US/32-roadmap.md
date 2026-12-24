---
title: Roadmap
summary: "What is left to do, in two parts: what has a release date and what is a wish with no date yet. Each item has a code, a title, an estimated difficulty and value from 0 to 10 and its goal in a few lines."
type: reference
status: partial
verified-on: 2026-12-23
sources: [connectors/README.md, doc/en-US/30-decisions.md]
---

# Roadmap

> Only what is **left**. What has been done and decided is in [30-decisions.md](30-decisions.md), and what each version brought in [54-whats-new.md](54-whats-new.md).
>
> - **Code:** `PRB-…` for a problem or limit with a proposal, `D…` for a design choice still to make. The technical documents cite these codes, and a code is never reused.
> - **Difficulty** (0 to 10): 2 is days in one module, 5 is one to two weeks with the contract tests, 8 is weeks in the engine or the cluster, 10 is months and a new subsystem.
> - **Value** (0 to 10): how much the item weighs for a Taba user or customer (10: without it most do not adopt). Both are estimates and change with what we learn.
> - An item starts with a plan in `doc/plans/` on its working branch. When it is finished it leaves this page in the same commit, and what it decided goes to 30 and to the technical document.

## Suggested order

Every undated item, from the highest value to the lowest; on a tie, the easier one first. An item that depends on another comes right after it ("After" column). It is a suggestion: the real order is decided when an item gets a date.

| # | Code | Item | Area | Value | Difficulty | After |
|---|---|---|---|---|---|---|
| 1 | D354 | Delayed retry with TTL and dead-letter (AMQP) | Gateways | 8 | 6 |  |
| 2 | PRB-087 | Three-node consumption at twice RabbitMQ | Performance | 8 | 7 |  |
| 3 | PRB-123 | AMQP frameworks in the contract suite | Gateways | 7 | 4 |  |
| 4 | PRB-170 | Helm chart validated on a real cluster | Operations and infrastructure as code | 7 | 4 |  |
| 5 | PRB-150 | Stream operations in every connector | Streams | 7 | 5 |  |
| 6 | PRB-082 | `consume` and `ack` not queued behind publications | Performance | 7 | 6 |  |
| 7 | PRB-156 | Three-node stream latency through Kafka | Streams | 7 | 6 |  |
| 8 | PRB-171 | Validate against MinIO and AWS S3 | S3 backup | 6 | 3 |  |
| 9 | PRB-166 | Version policy in the API paths | Connectors and API contract | 6 | 3 |  |
| 10 | PRB-172 | Published benchmark, on one and three nodes | Performance | 6 | 4 |  |
| 11 | PRB-056 | Tombstone and revocation in a durable `outbox` | S3 backup | 6 | 5 |  |
| 12 | PRB-086 | Memory cost per message | Performance | 6 | 6 |  |
| 13 | D356 | Message priorities (AMQP) | Gateways | 6 | 7 |  |
| 14 | D362 | MQTT 3.1.1 and 5.0 gateway | Gateways | 6 | 8 |  |
| 15 | PRB-162 | Messages in the gateways status | Observability and API | 5 | 3 |  |
| 16 | PRB-079 | PHP connector on Packagist | Connectors and API contract | 5 | 3 |  |
| 17 | PRB-183 | `taba-cli` on winget, Scoop and Homebrew | Operations and infrastructure as code | 5 | 3 |  |
| 18 | PRB-138 | Stream statistics of their own | Streams | 5 | 4 |  |
| 19 | PRB-182 | apt and yum repositories of `taba-cli` | Operations and infrastructure as code | 5 | 4 |  |
| 20 | D360 | Several virtual hosts (AMQP) | Gateways | 5 | 5 |  |
| 21 | D359 | Queue length limit (AMQP) | Gateways | 5 | 5 |  |
| 22 | PRB-152 | Do not lead below the end of the bucket | Streams | 5 | 5 |  |
| 23 | PRB-053 | Periodic snapshot of the journal | S3 backup | 5 | 5 |  |
| 24 | PRB-055 | Parallel restore per topic | S3 backup | 5 | 5 |  |
| 25 | PRB-168 | `async` form of the Rust connector | Connectors and API contract | 5 | 5 |  |
| 26 | PRB-173 | Regression benchmark in CI | Tests, CI and security | 5 | 5 |  |
| 27 | PRB-178 | Strict takeover for the data streams | Streams | 5 | 5 |  |
| 28 | PRB-143 | Flexible versions and fetch sessions (Kafka) | Gateways | 5 | 6 |  |
| 29 | PRB-180 | Transactions v2 of Kafka (KIP-890) | Gateways | 5 | 6 | PRB-143 |
| 30 | D353 | Share groups, KIP-932 (Kafka) | Gateways | 5 | 8 | PRB-143 |
| 31 | PRB-145 | `DescribeCluster` and `DeleteRecords` (Kafka) | Gateways | 5 | 5 | PRB-143 |
| 32 | PRB-144 | Kafka heartbeat through any node | Gateways | 5 | 6 |  |
| 33 | PRB-063 | FIFO deduplication on release | Cluster and delivery | 5 | 6 |  |
| 34 | PRB-064 | Safer cold start | Cluster and delivery | 5 | 6 |  |
| 35 | D358 | Single active consumer (AMQP) | Gateways | 5 | 7 |  |
| 36 | PRB-083 | Calls between nodes in protobuf | Performance | 5 | 7 |  |
| 37 | PRB-136 | A new primary leading while it copies | Streams | 5 | 7 |  |
| 38 | PRB-112 | Volume capacity on Kubernetes | Operations and infrastructure as code | 4 | 2 |  |
| 39 | PRB-117 | Replace the AMQPS certificate without a restart | Gateways | 4 | 3 |  |
| 40 | PRB-121 | Calibrate the AMQP gateway ceilings | Gateways | 4 | 3 |  |
| 41 | PRB-025 | `diskBytes` without a query per read | Performance | 4 | 3 |  |
| 42 | PRB-066 | Separate groups that join on their own | Cluster and delivery | 4 | 3 |  |
| 43 | PRB-050 | More `OTEL_*` variables | Observability and API | 4 | 3 |  |
| 44 | PRB-109 | Token administration in every connector | Connectors and API contract | 4 | 3 |  |
| 45 | PRB-167 | Conformance suite fixtures | Connectors and API contract | 4 | 3 |  |
| 46 | PRB-081 | Safe retries on `ECONNRESET` | Connectors and API contract | 4 | 3 |  |
| 47 | PRB-175 | Documentation checks per language in CI | Documentation | 4 | 3 |  |
| 48 | PRB-181 | `atomic=true` on a distributor | Connectors and API contract | 4 | 3 |  |
| 49 | PRB-184 | Signed Windows and macOS binaries | Operations and infrastructure as code | 4 | 3 |  |
| 50 | PRB-155 | Stream mode in the OMB driver | Streams | 4 | 4 |  |
| 51 | PRB-131 | Bandwidth limit for a joining node's copy | Streams | 4 | 4 |  |
| 52 | D352 | SASL/SCRAM, OAUTHBEARER and mTLS (Kafka) | Gateways | 4 | 5 |  |
| 53 | D349.1 | Keep the Kafka batch compressed | Gateways | 4 | 5 |  |
| 54 | PRB-137 | Binary fetch between nodes | Streams | 4 | 5 |  |
| 55 | PRB-151 | Reading the bucket by `Range` | Streams | 4 | 5 |  |
| 56 | PRB-057, PRB-065 | Index of ids per segment | S3 backup | 4 | 5 |  |
| 57 | PRB-147 | Produce to a distributor through Kafka | Gateways | 4 | 6 |  |
| 58 | PRB-148 | Stream session for AMQP consumers | Gateways | 4 | 6 |  |
| 59 | PRB-179 | Consistent backup of the transactions | S3 backup | 4 | 7 |  |
| 60 | PRB-120 | AMQP deliveries as use of a volatile queue | Gateways | 3 | 2 |  |
| 61 | PRB-071 | Each route's permission in OpenAPI | Observability and API | 3 | 2 |  |
| 62 | D224 | Provider on the Pulumi Registry | Operations and infrastructure as code | 3 | 2 |  |
| 63 | PRB-115 | AMQP deliveries in the rate limit | Gateways | 3 | 3 |  |
| 64 | PRB-039 | List the ids of a block without scanning the topic | Performance | 3 | 3 |  |
| 65 | PRB-091 | Benchmark without saturating the host | Performance | 3 | 3 |  |
| 66 | PRB-130 | Measure a node coming back with an empty disk | Streams | 3 | 3 |  |
| 67 | PRB-139 | Clean up streams deleted while the node was down | Streams | 3 | 3 |  |
| 68 | PRB-101 | Invisibility renewal in PHP | Connectors and API contract | 3 | 3 |  |
| 69 | D223 | Java SDK of the Pulumi provider | Operations and infrastructure as code | 3 | 3 |  |
| 70 | PRB-176 | C# connector integration in CI | Tests, CI and security | 3 | 3 |  |
| 71 | PRB-146 | Kafka commit without ending native leases | Gateways | 3 | 4 |  |
| 72 | PRB-093 | Delayed messages counted apart | Performance | 3 | 4 |  |
| 73 | PRB-135 | Balance of primaries with few partitions | Streams | 3 | 4 |  |
| 74 | PRB-024 | Rates per group | Cluster and delivery | 3 | 4 |  |
| 75 | PRB-102 | Whole-call timeout in Ruby | Connectors and API contract | 3 | 4 |  |
| 76 | PRB-110 | Proofs of the Pulumi provider | Operations and infrastructure as code | 3 | 4 |  |
| 77 | PRB-019 | Demote and recheck without scanning the topic | Performance | 3 | 5 |  |
| 78 | PRB-149 | Compact in the bucket too | Streams | 3 | 5 |  |
| 79 | PRB-054 | Recover a former primary's segments earlier | S3 backup | 3 | 5 |  |
| 80 | PRB-080 | Python `asyncio` without threads | Connectors and API contract | 3 | 5 |  |
| 81 | PRB-174 | Catalogue generator | Documentation | 3 | 5 |  |
| 82 | D361 | Shovel and federation (AMQP) | Gateways | 3 | 9 |  |
| 83 | PRB-169 | Examples in the connectors table | Connectors and API contract | 2 | 1 |  |
| 84 | PRB-073 | Drop the `cargo audit` exception | Tests, CI and security | 2 | 1 |  |
| 85 | PRB-125 | VitePress without `overrides` | Documentation | 2 | 1 |  |
| 86 | PRB-157 | Start of the benchmark's measured phase | Streams | 2 | 2 |  |
| 87 | PRB-072 | Schemas of the backup and `signals` in OpenAPI | Observability and API | 2 | 2 |  |
| 88 | PRB-154 | Contract drivers without a fixed wait | Tests, CI and security | 2 | 2 |  |
| 89 | PRB-124 | Use cases of the tutorials | Documentation | 2 | 2 |  |
| 90 | PRB-061 | Remember the nodes that left by drain | Cluster and delivery | 2 | 3 |  |
| 91 | PRB-177 | Other languages in the documentation | Documentation | 2 | 6 |  |

## With a release date

_Nothing has a date for now._ An item comes here when it gets a version and a date, and leaves "No date".

## No date

What we want to do and has no date yet, by area. Inside each area, the order is by value.

### Gateways

#### D354 — Delayed retry with TTL and dead-letter (AMQP)

**Difficulty:** 6/10 · **Value:** 8/10

Serve RabbitMQ's classic retry pattern: `x-message-ttl` below 60 s, the per-message `expiration`, and an expired message going to the dead-letter queue instead of being deleted. It needs a real move of the message to its target (`deadLetterTarget`, `deadLetterOnExpiry`), because today's dead-letter alias only reads.

#### PRB-123 — AMQP frameworks in the contract suite

**Difficulty:** 4/10 · **Value:** 7/10

Prove that Spring AMQP, MassTransit and Celery work on the gateway: `frameworks/amqp/` in `connectors/gateway-contract-broker`, with one short test per framework, run on RabbitMQ and on Taba.

#### D356 — Message priorities (AMQP)

**Difficulty:** 7/10 · **Value:** 6/10

`x-max-priority` with up to 32 levels: on every owner, the delivery index ordered by priority and then by age. Each owner delivers its own highest-priority message first, not the cluster's. Not for FIFO.

#### D362 — MQTT 3.1.1 and 5.0 gateway

**Difficulty:** 8/10 · **Value:** 6/10

An MQTT gateway on the same base as the AMQP one (D250): sessions, QoS 0 and 1, retained messages and wildcards over distributors.

#### PRB-145 — `DescribeCluster` and `DeleteRecords` (Kafka)

**Difficulty:** 5/10 · **Value:** 5/10

Close the missing admin APIs. `DescribeCluster` only exists in flexible versions (depends on PRB-143). `DeleteRecords` needs a logical start offset in the engine, above the first segment kept.

#### PRB-143 — Flexible versions and fetch sessions (Kafka)

**Difficulty:** 6/10 · **Value:** 5/10

The flexible encoding (KIP-482) for every API served and fetch sessions (KIP-227). A prerequisite for PRB-145 and D353, and protection against clients that drop the old versions.

#### D360 — Several virtual hosts (AMQP)

**Difficulty:** 5/10 · **Value:** 5/10

A vhost becomes a prefix of the topic names (`<vhost>.`, with the rule of [names](39-gateway.md#names)), and a token reaches only the vhosts its prefixes allow. The `/` vhost stays without a prefix.

#### D359 — Queue length limit (AMQP)

**Difficulty:** 5/10 · **Value:** 5/10

Serve `x-max-length`, `x-max-length-bytes` and `x-overflow`, checking the queue count at publication: `reject-publish` refuses with `basic.nack`, and `drop-head` removes the oldest. In a cluster the count is approximate, and that tolerance is written down.

#### D358 — Single active consumer (AMQP)

**Difficulty:** 7/10 · **Value:** 5/10

A lease per queue in the cluster: one consumer receives, the others wait and take over when it leaves. Still to define: how this fits a queue spread over several owners.

#### D353 — Share groups, KIP-932 (Kafka)

**Difficulty:** 8/10 · **Value:** 5/10

`ShareGroupHeartbeat`, `ShareFetch` and `ShareAcknowledge` over a stream, with an acquisition lock per offset and the count of attempts. It comes after PRB-143.

#### PRB-144 — Kafka heartbeat through any node

**Difficulty:** 6/10 · **Value:** 5/10

Today a heartbeat that arrives through another node is a rebalance. The goal is to keep the Kafka members in the stream engine's group (on the primary of partition 0), so any node can answer.

#### PRB-180 — Transactions v2 of Kafka (KIP-890)

**Difficulty:** 6/10 · **Value:** 5/10

Announce `transaction.version` 2 and serve `AddPartitionsToTxn` v4, `EndTxn` v5 and `Produce` v12, in which the server adds the partition by itself and every transaction has its own epoch. Today the clients use the protocol before it, which the coordinator serves whole. It needs the flexible versions of `Produce` and `Fetch` (PRB-143).

#### D352 — SASL/SCRAM, OAUTHBEARER and mTLS (Kafka)

**Difficulty:** 5/10 · **Value:** 4/10

SCRAM-SHA-256/512, with keys derived from the token when it is created (only new tokens), and mTLS mapping a certificate to a token. OAUTHBEARER waits for OIDC, out of scope today.

#### D349.1 — Keep the Kafka batch compressed

**Difficulty:** 5/10 · **Value:** 4/10

Keep the batch compressed and decompress only for the JSON API and the compaction. Only worth it if the OMB with `compression.type=lz4` and `zstd` shows the disk weighs more than the CPU (D349).

#### PRB-147 — Produce to a distributor through Kafka

**Difficulty:** 6/10 · **Value:** 4/10

Show the Kafka client a distributor whose targets are all streams as a topic with the partitions of one target, and send each batch to every target (D303).

#### PRB-148 — Stream session for AMQP consumers

**Difficulty:** 6/10 · **Value:** 4/10

Today each AMQP consumer of a stream queue is a reader of its own on the client API. The goal is a stream engine session with pushed delivery, like the queues have, and the records counted in `queue.declare-ok`.

#### PRB-117 — Replace the AMQPS certificate without a restart

**Difficulty:** 3/10 · **Value:** 4/10

Watch the certificate files and replace the acceptor when they change. Today the certificate is only read at start.

#### PRB-121 — Calibrate the AMQP gateway ceilings

**Difficulty:** 3/10 · **Value:** 4/10

Measure with the benchmark's `taba-amqp` system and adjust the defaults of `gateway.amqp.*`, which today are initial values.

#### PRB-115 — AMQP deliveries in the rate limit

**Difficulty:** 3/10 · **Value:** 3/10

Count each pushed delivery (`basic.consume`) in the token's bucket, with the credit waiting for tokens.

#### PRB-120 — AMQP deliveries as use of a volatile queue

**Difficulty:** 2/10 · **Value:** 3/10

Make the stream core touch the volatile queue on every take, so an AMQP consumer counts as using it.

#### PRB-146 — Kafka commit without ending native leases

**Difficulty:** 4/10 · **Value:** 3/10

A commit route of the engine that moves the committed offset without ending the leases of the native members of the same group.

#### D361 — Shovel and federation (AMQP)

**Difficulty:** 9/10 · **Value:** 3/10

Decided together with multi-region, which is out of scope. Until then, a consumer that republishes to another cluster does the same job.

### Performance

The goal is twice the throughput of the brokers of the same class (RabbitMQ, NATS) on the same machine, with Kafka only as a reference (D195), measured with `bench/run.sh` ([38-benchmarks.md](38-benchmarks.md)) before and after each item.

#### PRB-087 — Three-node consumption at twice RabbitMQ

**Difficulty:** 7/10 · **Value:** 8/10

On three nodes Taba consumes 1.8 times RabbitMQ; the goal is 2 times (on one node it already does). Profile the CPU per message, make delivery cheaper (choose, apply and count a `GET` in a single take of the topic) and then measure `backlog-1kb` and `failover-1kb`.

#### PRB-082 — `consume` and `ack` not queued behind publications

**Difficulty:** 6/10 · **Value:** 7/10

On a saturated node, consumption waits behind the publications. Measure, one at a time: an `ack` of several messages in one request, batch publishing, and precedence of `consume`/`ack` when the node saturates.

#### PRB-086 — Memory cost per message

**Difficulty:** 6/10 · **Value:** 6/10

A 1 KB message costs 900 to 1,060 bytes beyond the body, and `memory.limit` counts only the body. Shrink the in-memory record (a shared id, rare fields out of the hot record) and make `memory.limit` count the whole cost.

#### PRB-172 — Published benchmark, on one and three nodes

**Difficulty:** 4/10 · **Value:** 6/10

A `standard` run of `bench/run.sh` published in [38-benchmarks.md](38-benchmarks.md), with the three-node cluster measured against the other brokers.

#### PRB-083 — Calls between nodes in protobuf

**Difficulty:** 7/10 · **Value:** 5/10

Move to protobuf the calls between nodes that are still JSON (forwarding, sync lists, recovery and restore, control routes, the channel), as decided in D186: the lists first, the channel last.

#### PRB-025 — `diskBytes` without a query per read

**Difficulty:** 3/10 · **Value:** 4/10

Keep in memory the sum of the bodies of each topic, updated on write and removal, instead of one query per topic at each read of `/metrics/topics*`. Then `taba.storage.disk.usage`.

#### PRB-019 — Demote and recheck without scanning the topic

**Difficulty:** 5/10 · **Value:** 3/10

An ordered structure with position, so that demoting the middle message and rechecking the ready ones when `maxDeliveries` changes do not scan the topic's memory with the lock held.

#### PRB-039 — List the ids of a block without scanning the topic

**Difficulty:** 3/10 · **Value:** 3/10

An index by position in memory, so listing the ids of a block does not scan the whole topic's map at each slice.

#### PRB-093 — Delayed messages counted apart

**Difficulty:** 4/10 · **Value:** 3/10

Count delayed messages apart in the index and the statistics (like SQS's `ApproximateNumberOfMessagesDelayed`), so they do not weigh in fair delivery or go missing from `visibleMessages`. When a real load publishes many of them.

#### PRB-091 — Benchmark without saturating the host

**Difficulty:** 3/10 · **Value:** 3/10

Leave cores to the host in the plan of `bench/run.sh` (at most the physical cores minus one, or a warning) and find the write burst around 140 s (suspect: the WAL checkpoint).

### Streams

#### PRB-150 — Stream operations in every connector

**Difficulty:** 5/10 · **Value:** 7/10

Reading by offset, groups, `cleanupPolicy`, `localTtl`, `localMaxBytes` and tombstone by name in the Java, Node.js, Python, Go, PHP and Ruby connectors, in Terraform and in Pulumi, on `connectors/contract/scenarios/stream.scn`.

#### PRB-156 — Three-node stream latency through Kafka

**Difficulty:** 6/10 · **Value:** 7/10

The p50 on three nodes through the Kafka gateway is 121 ms against Kafka's 10 ms, at 10,000 msg/s, with no cause identified. Measure with `bench/profile.sh` on a cluster, with three runs, before changing anything.

#### PRB-136 — A new primary leading while it copies

**Difficulty:** 7/10 · **Value:** 5/10

Today a new primary copies before it leads, and the writes of its partitions wait (D290 had the previous owner leading until the new one caught up). Decide with the benchmark of a join under load: a "leader until ready" step in the ring, or a fast copy (PRB-130, PRB-131).

#### PRB-152 — Do not lead below the end of the bucket

**Difficulty:** 5/10 · **Value:** 5/10

Keep in the cluster the end of each partition in the bucket and refuse to lead below it while S3 does not answer, so a partition written again after all copies were lost does not fall behind the backup.

#### PRB-138 — Stream statistics of their own

**Difficulty:** 4/10 · **Value:** 5/10

`/stats/topics` and the topic metrics show the stream counters (end, committed, group lag), and the groups route gets a response of its own, instead of treating the stream as a distributor.

#### PRB-178 — Strict takeover for the data streams

**Difficulty:** 5/10 · **Value:** 5/10

A partition of the coordinator is led only after every member says where its copy ends (D384); a partition of a data stream takes the longest of the ones that answered, and with a node out of reach that may not be the one with the last confirmed records. Decide when waiting is worth it (it costs availability) and offer it, per stream or as a key.

#### PRB-155 — Stream mode in the OMB driver

**Difficulty:** 4/10 · **Value:** 4/10

Stream mode in the `connectors/omb` driver, to compare Taba with Kafka through the native API and not only through the gateway.

#### PRB-131 — Bandwidth limit for a joining node's copy

**Difficulty:** 4/10 · **Value:** 4/10

A copy limit (`stream.replica.catch-up.*`), measured with the benchmark, so the copy of a joining node does not compete with the clients for disk and network.

#### PRB-137 — Binary fetch between nodes

**Difficulty:** 5/10 · **Value:** 4/10

Replace the JSON with base64 of the fetch between nodes with a binary body holding the batches as they are on disk.

#### PRB-151 — Reading the bucket by `Range`

**Difficulty:** 5/10 · **Value:** 4/10

Read from the bucket only the slice asked for (`Range` with a small index per object), or a cache with its size in the configuration, instead of downloading the whole object and keeping only the last four.

#### PRB-130 — Measure a node coming back with an empty disk

**Difficulty:** 3/10 · **Value:** 3/10

A measured test, with a 1 GB log, of what travels between the nodes when a node comes back with no disk and copies all its partitions at once.

#### PRB-135 — Balance of primaries with few partitions

**Difficulty:** 4/10 · **Value:** 3/10

Measure in the benchmark whether a node that leads more partitions than the others becomes the bottleneck and, if so, revise the choice of primaries.

#### PRB-139 — Clean up streams deleted while the node was down

**Difficulty:** 3/10 · **Value:** 3/10

Delete at start the folders of a stream removed while the node was down, with a cold-start test in `tests/stream_cluster.rs`.

#### PRB-149 — Compact in the bucket too

**Difficulty:** 5/10 · **Value:** 3/10

Rewrite the old objects of the bucket from the compacted segments, so a compacted stream does not keep every version in S3.

#### PRB-157 — Start of the benchmark's measured phase

**Difficulty:** 2/10 · **Value:** 2/10

Find out why `bench_wait_measure_start` (`bench/lib.sh`) sometimes does not find the marker and leaves `raw/<cell>.t0` empty.

### S3 backup

#### PRB-056 — Tombstone and revocation in a durable `outbox`

**Difficulty:** 5/10 · **Value:** 6/10

Write the tombstone and the revocation to a durable `outbox`, so a definition removed with the manager down does not come back on a restore.

#### PRB-171 — Validate against MinIO and AWS S3

**Difficulty:** 3/10 · **Value:** 6/10

Run backup and restore against a real MinIO and a real AWS S3 (today only SeaweedFS is validated) and measure publishing latency with and without S3.

#### PRB-053 — Periodic snapshot of the journal

**Difficulty:** 5/10 · **Value:** 5/10

Compact the journal of each topic with a periodic *snapshot*, so a restore does not read the whole history again.

#### PRB-055 — Parallel restore per topic

**Difficulty:** 5/10 · **Value:** 5/10

Restore the topics in parallel, filtering by the ring while reading, to cut the time a cluster takes to come back.

#### PRB-057, PRB-065 — Index of ids per segment

**Difficulty:** 5/10 · **Value:** 4/10

A light index of ids per segment in the bucket, so the search after an exclusion by death and the scan at start do not read the whole bucket of the topic.

#### PRB-179 — Consistent backup of the transactions

**Difficulty:** 7/10 · **Value:** 4/10

After a total loss, each queue and each stream goes back to the last thing the bucket has of it, so a transaction may come back with one part and not the other. Record in the bucket a point that every topic of a transaction reached, and restore up to it.

#### PRB-054 — Recover a former primary's segments earlier

**Difficulty:** 5/10 · **Value:** 3/10

Compute the life of the segments of a primary that stopped being one from the footers and journals, to recover them before the `ttl`.

### Cluster and delivery

#### PRB-063 — FIFO deduplication on release

**Difficulty:** 6/10 · **Value:** 5/10

Close the gaps of FIFO deduplication during restore and a change of primary ([07-cluster.md](07-cluster.md), section 10.9): widen the window while the cluster restores, rebuild the provisional list on a new primary and hold FIFO publications until the first query answers.

#### PRB-064 — Safer cold start

**Difficulty:** 6/10 · **Value:** 5/10

Solve the cold-start cases ([07-cluster.md](07-cluster.md), section 10.5): the tie-break when two nodes start alone, checking `last_seen` before moving the deleted log back, and keeping tombstones longer than a node's expected absence.

#### PRB-066 — Separate groups that join on their own

**Difficulty:** 3/10 · **Value:** 4/10

Keep probing the old IPs at a longer interval after `cluster.restore.probe.timeout`, so two groups that meet later join on their own ([07-cluster.md](07-cluster.md), section 10.11).

#### PRB-024 — Rates per group

**Difficulty:** 4/10 · **Value:** 3/10

`publishRate`, `consumeRate` and `ackRate` in `GroupStats`, with a window only for the `stats.topics.top-groups` largest groups of each topic (D92).

#### PRB-061 — Remember the nodes that left by drain

**Difficulty:** 3/10 · **Value:** 2/10

Keep in the node's database (or derive from the stop list and the S3 heartbeats) the nodes that left by drain, so the API keeps showing them after a restart.

### Observability and API

#### PRB-162 — Messages in the gateways status

**Difficulty:** 3/10 · **Value:** 5/10

Count messages where each protocol's hook is cheap and add `messagesIn`/`messagesOut` to `GET /nodes/{nodeId}/gateways`.

#### PRB-050 — More `OTEL_*` variables

**Difficulty:** 3/10 · **Value:** 4/10

Read `OTEL_EXPORTER_OTLP_TIMEOUT`, `OTEL_EXPORTER_OTLP_COMPRESSION` and the per-signal variables, and put `trace_id` and `span_id` in the JSON log when the span is sampled.

#### PRB-071 — Each route's permission in OpenAPI

**Difficulty:** 2/10 · **Value:** 3/10

An `x-required-permission` extension on every operation, with a test that checks it against `need()` in `http/auth`.

#### PRB-072 — Schemas of the backup and `signals` in OpenAPI

**Difficulty:** 2/10 · **Value:** 2/10

A `struct` (or a twin in `http/openapi/schemas.rs`) for the S3 backup reports and the `signals` of a node's status, which today are `object` with no fields.

### Connectors and API contract

#### PRB-166 — Version policy in the API paths

**Difficulty:** 3/10 · **Value:** 6/10

Decide whether the API gets a version prefix (`/v1`) and how a new version lives next to the old one, before more connectors fix the paths.

#### PRB-168 — `async` form of the Rust connector

**Difficulty:** 5/10 · **Value:** 5/10

The `async` *feature* (`tokio`) of `taba-client`, with the nine operations and `subscribe` (D135), and the minimum Rust version settled in the prototype (1.70 is an estimate, D68).

#### PRB-079 — PHP connector on Packagist

**Difficulty:** 3/10 · **Value:** 5/10

Publish `taba/client` on Packagist through a read-only mirror repository, with `composer.json` at the root, made by `git subtree split` at each Release (D70.1, D70.2). Creating the mirror and the package is the owner's job; until then the files are attached to the Release (D70.3). A published version cannot be deleted.

#### PRB-109 — Token administration in every connector

**Difficulty:** 3/10 · **Value:** 4/10

The five `/tokens` calls in every connector (today only Go has them) and a contract scenario with authentication on.

#### PRB-167 — Conformance suite fixtures

**Difficulty:** 3/10 · **Value:** 4/10

Request/response pairs and JSON reader test documents, next to the scenarios of `connectors/contract/` (D183), so each connector checks the format without a node.

#### PRB-081 — Safe retries on `ECONNRESET`

**Difficulty:** 3/10 · **Value:** 4/10

Measure how often Node.js and Python repeat an already applied publication after an `ECONNRESET`; if it matters, `Connection: close` on publications with no `deduplicationId`, or retry only idempotent verbs.

#### PRB-181 — `atomic=true` on a distributor

**Difficulty:** 3/10 · **Value:** 4/10

A publication on a distributor writes to each queue on its own, and one of them can fail (`status` per target). With `?atomic=true` it would be a transaction of one publication: every queue gets it or none does.

#### PRB-080 — Python `asyncio` without threads

**Difficulty:** 5/10 · **Value:** 3/10

Measure the `asyncio` client with many concurrent long pollings; if the worker threads weigh, an HTTP/1.1 of its own over `asyncio` *streams*.

#### PRB-101 — Invisibility renewal in PHP

**Difficulty:** 3/10 · **Value:** 3/10

An optional renewal by `pcntl_alarm` with `pcntl_async_signals` (PHP 7.1+, not on Windows) while a handler runs.

#### PRB-102 — Whole-call timeout in Ruby

**Difficulty:** 4/10 · **Value:** 3/10

An HTTP/1.1 of its own over `TCPSocket`, like the Rust connector's, so `request_timeout` limits the whole call and not each wait.

#### PRB-169 — Examples in the connectors table

**Difficulty:** 1/10 · **Value:** 2/10

A link to each language's example in the table of `connectors/README.md`, as C# already has.

### Operations and infrastructure as code

#### PRB-170 — Helm chart validated on a real cluster

**Difficulty:** 4/10 · **Value:** 7/10

Validate the chart ([34-helm-chart.md](34-helm-chart.md)) on a managed Kubernetes, not only on kind: probes, stop with drain and the internal `Service` of the cluster port.

#### PRB-183 — `taba-cli` on winget, Scoop and Homebrew

**Difficulty:** 3/10 · **Value:** 5/10

A manifest per version for each one, written by the release from `SHA256SUMS`: a pull request to `microsoft/winget-pkgs`, a Scoop bucket and a Homebrew tap. `upgrade` then also leaves to them what they installed.

#### PRB-182 — apt and yum repositories of `taba-cli`

**Difficulty:** 4/10 · **Value:** 5/10

Publish the `.deb` and `.rpm` that each release already has ([D392](30-decisions.md)) in a signed repository, so `apt upgrade` and `dnf upgrade` update the program: a repository of its own on GitHub Pages, a GPG key for the packages, and only final versions.

#### PRB-112 — Volume capacity on Kubernetes

**Difficulty:** 2/10 · **Value:** 4/10

A key with the volume's capacity (for example `storage.capacity`), filled by the chart from `sizeLimit`, because with `emptyDir` the node measures the machine's disk.

#### PRB-184 — Signed Windows and macOS binaries

**Difficulty:** 3/10 · **Value:** 4/10

A publisher certificate for the Windows binary (SmartScreen) and the notarization of the macOS one (Gatekeeper), so a file downloaded by the browser opens without a warning.

#### PRB-110 — Proofs of the Pulumi provider

**Difficulty:** 4/10 · **Value:** 3/10

A minimal .NET and Go program in `examples/`, a step in `verify` that installs the published packages and runs `pulumi preview`, and the scenarios in a runner `uc_coverage` reads (UC-IAC-025, 026, 030 to 034).

#### D223 — Java SDK of the Pulumi provider

**Difficulty:** 3/10 · **Value:** 3/10

On the first request: `java` in `generate.sh` and `package.sh`, a publishing job to Maven Central (the account already exists, D242) and the configuration in [27-ci-cd.md](27-ci-cd.md#pulumi-provider).

#### D224 — Provider on the Pulumi Registry

**Difficulty:** 2/10 · **Value:** 3/10

After the first final version is checked: `docs/_index.md` and `docs/installation-configuration.md` in the mirror and the pull request to `pulumi/registry`.

### Tests, CI and security

#### PRB-173 — Regression benchmark in CI

**Difficulty:** 5/10 · **Value:** 5/10

A short, stable benchmark in CI that flags a drop in throughput or latency before a merge.

#### PRB-176 — C# connector integration in CI

**Difficulty:** 3/10 · **Value:** 3/10

Run `connectors/csharp/scripts/integration.sh` in CI, as the contract tests and `validate.sh` already run (D365).

#### PRB-154 — Contract drivers without a fixed wait

**Difficulty:** 2/10 · **Value:** 2/10

In the scenario `kafka/reference/transactions.scn`, the reader of an open transaction waits 4 s to show that nothing else arrives: read the stable end of the partition instead, once every driver can ask for it. In the Go and C# AMQP contract drivers, replace the 50 ms wait after a broker error with the library's close notice ([KI-046](36f-known-issues.md#ki-046-tests-that-still-depended-on-time)).

#### PRB-073 — Drop the `cargo audit` exception

**Difficulty:** 1/10 · **Value:** 2/10

When `aws-sigv4` depends on `crypto-bigint` >= 0.7.6: `cargo update -p aws-sigv4` and delete `RUSTSEC-2026-0387` from `.cargo/audit.toml`.

### Documentation

#### PRB-175 — Documentation checks per language in CI

**Difficulty:** 3/10 · **Value:** 4/10

Run `verificar.mjs` on every language folder (today it only reads `doc/pt-BR/`) and put both checkers in a pull request job ([27-ci-cd.md](27-ci-cd.md)).

#### PRB-174 — Catalogue generator

**Difficulty:** 5/10 · **Value:** 3/10

A generator that reads the cards and the `/// UC:` lines and regenerates the use case catalogues (26a/26b) in both languages, instead of maintaining them by hand.

#### PRB-124 — Use cases of the tutorials

**Difficulty:** 2/10 · **Value:** 2/10

One card per tutorial (47 to 51), in a new area, cited by a line of `connectors/examples/run.sh`, with `uc_coverage` reading the `.sh` files of `connectors/examples/`.

#### PRB-125 — VitePress without `overrides`

**Difficulty:** 1/10 · **Value:** 2/10

Remove the `overrides` that forces Vite 6.4.6 when a final VitePress 2 is out, and check the build, the language switch and the code tabs in the browser.

#### PRB-177 — Other languages in the documentation

**Difficulty:** 6/10 · **Value:** 2/10

New language folders next to `doc/pt-BR/` and `doc/en-US/`, following the rule that every change goes to all ([24-conventions.md](24-conventions.md#documentation-in-several-languages)).

## Out of scope (for now)

Graphical administration interface; advanced authentication (OAuth/OIDC, per-operation policy); stream processing (reading the history again is what a stream topic does, [53-streams.md](53-streams.md), D287 to D309, D321 to D330); **multi-region** (and with it shovel and federation, D361); the **C** and **C++** connectors (D68.4; their base versions, C89 with `libcurl` 7.34 and C++03, are confirmed when they are resumed); the **stable ID across lives** and **writing to disk on commit**, discarded in the cluster resumption (D176): the first would bring back the outdated node that reappears, and the second would cost a disk write per confirmation, when the S3 backup already covers the total loss. Out-of-scope items can be reassessed.

## Sources and evidence

- `doc/08c-proximos-passos.md` (the 0.1 steps and the "after"), `doc/08b-pendencias.md` (the pending items per milestone), `connectors/README.md` (the state of the connectors), `21-pipeline-ci-cd.md` and `.github/` (what is missing in CI).
- What is open was checked against the repository (code, workflows, manifests) and against real runs described in [23-operation.md](23-operations.md).
