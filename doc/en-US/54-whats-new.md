---
title: What's new
summary: "What each version of Taba brought, newest first: the main features of every release in a few lines each, with links to the documents that describe them. The section of a version is also the top of its GitHub Release."
type: reference
status: stable
verified-on: 2026-12-31
sources: [.github/scripts/release-notes.sh, .github/workflows/release.yml, .github/workflows/ci.yml, AGENTS.md]
---

# What's new

What each version of Taba brought, newest first. Every version is published at the same time as Docker images, a Helm chart, connector packages and a [GitHub Release](https://github.com/rafaelpontani/taba/releases). The section of a version here is the top of its Release, and the full list of commits comes below it, under **Changelog**. Versions that only fixed bugs or updated dependencies are not listed: their Release has the details.

How this page is kept, and how it reaches the Release: [27-ci-cd.md](27-ci-cd.md#release-notes) (D368).

## Next version

_Nothing yet._

## v0.3.39 (2026-12-31)

### Know how many workers listen to each queue

- **`waitingConsumers` says how many workers are waiting for a message right now**, over the whole cluster: long polling calls and AMQP subscriptions ([13-observability.md](13-observability.md#is-a-worker-listening)).
- **`emptyReceives` counts the reads that came back empty**, like `NumberOfEmptyReceives` of SQS, and `emptyReceiveRate` gives them per second. If it grows, there are workers on the queue and nothing for them to do.
- **Everywhere you already look:** in `GET /stats/topics`, in Prometheus (`taba_topic_waiting_consumers`, `taba_topic_empty_receives_total`) and in OTLP, with an example alert for a queue with no worker.

### Read a long message to the end

- **The body of an open message scrolls**, as sent, formatted or in base64, with the arrows, the pages or the wheel ([20b-cli-ui.md](20b-cli-ui.md#messages-of-a-topic)).
- **`/` finds a text in it**: every match is highlighted as you type, and `n` and `N` go from one to the other.
- **Large JSON is formatted too**: the message keeps up to 1 MiB of the body, not 16 KiB.

### Find a queue among hundreds in `taba-cli tui`

- **`/` filters as you type**, the same way on every tab, and deleting the text shows everything again. The filter stays on while you open a queue, come back or change tabs ([20b-cli-ui.md](20b-cli-ui.md#the-filter)).
- **Long names are readable.** The selected row shows the whole name, in as many lines as it needs, and the others keep the start and the end.
- **One key changed:** in the Transactions tab, `f` opens one by its `id`; `/` is now the filter there too.

## v0.3.38 (2026-12-25)

### Every ready message is found after a network failure

- **No node is left out of the consumption.** After a network failure, a node could go on treating as down another one it was already connected to again. A `GET` on it did not bring the messages of that other node, which only came out through the other addresses of the cluster. Now the connection that is up is the one that counts ([07-cluster.md](07-cluster.md)). No message was lost: they stayed in the queue.

## v0.3.37 (2026-12-25)

### Streams with records are never taken as empty

- **`DELETE ?ifEmpty=true` is safe right after a restart.** A stream whose primary had just restarted could be taken as empty and removed with its records. The check now looks at the log itself, so any record keeps the stream, confirmed or not ([53-streams.md](53-streams.md#deleting-a-stream)).
- **`PUT ?recreate=if-empty` protects streams too.** Changing a field that only comes with a new stream, such as `cleanupPolicy`, now answers `409 topic.not-empty` while the stream retains a record; before, it was recreated and the records were lost ([16-client-api.md](16-client-api.md#create-or-update-a-topic-put-topicstopic)).
- **Upgrade recommended** if you use either option on streams, directly or through the Terraform and Pulumi providers.

## v0.3.36 (2026-12-24)

### Dependencies up to date

- **Images on Alpine 3.25.1.** The images of the node and of `taba-cli` start from the current Alpine base, still pinned by digest.
- **Libraries of the node updated.** The AWS SDK that writes the S3 backup, the gRPC of the telemetry export and the tracing libraries are on their latest compatible versions. Nothing changes in the APIs, in the configuration or on disk: the upgrade is only the new version.

## v0.3.35 (2026-12-24)

### taba-cli on Windows and macOS, with no Docker and no Rust

- **A binary for each system.** Every release now has `taba-cli` for Windows and macOS, x64 and arm64, next to the Linux ones. The installers download it and check its SHA256; on Windows a `.msi` installs it for your user, with no administrator, puts it in your PATH and lists it in "Installed apps" ([20-cli.md](20-cli.md#install-and-upgrade)).
- **Packages for Linux.** Each release has a `.deb` and a `.rpm` of `taba-cli`, for amd64 and arm64, and the installer uses them where the distribution has one of the two.
- **`taba-cli upgrade`.** One command brings the latest release for the system you are on, checks it and runs it once before replacing the current one; if anything fails, what you had stays. `--check` only says if there is a newer one.
- **`subscribe --exec` on Windows takes quotes.** A command with a quoted path or argument now reaches `cmd` as you typed it.

## v0.3.34 (2026-12-23)

### Transactions: all or nothing, from your code, from Kafka and from RabbitMQ

- **Acknowledge and publish in one step.** A program that reads an order, publishes the invoice and acknowledges the order can stop at any point without losing or repeating the invoice: `POST /transactions` applies everything or nothing, over queues, FIFO queues, distributors and streams, whatever node goes down ([55-transactions.md](55-transactions.md)).
- **Nothing to learn in the handler.** In the eight connectors, what a handler publishes with the transaction of its context goes out with the acknowledgement of the message; if it fails, nothing goes out. In `taba-cli`, `transaction commit` and `transaction get` ([21-connectors.md](21-connectors.md#transactions)).
- **Kafka transactions.** The transactional producer, the offsets in the transaction and `read_committed` work with the native clients, changing only the address and the credentials ([39-gateway.md](39-gateway.md#kafka-transactions)).
- **RabbitMQ transactions.** `tx.select`, `tx.commit` and `tx.rollback` work with the native clients, and the commit is atomic across queues, which RabbitMQ does not promise ([39-gateway.md](39-gateway.md#amqp-transactions)).
- **See it and try it on a screen.** In the full-screen interface of `taba-cli`, `T` begins a transaction and the usual keys fill it: nothing happens until you commit, and then everything does. A tab shows the last transactions of the cluster, native, RabbitMQ and Kafka, with how each one ended, and opens each one to show its messages and, if it was aborted, which one did not pass ([20b-cli-ui.md](20b-cli-ui.md#transactions)).
- **Streams charted like queues.** In the list of topics of `taba-cli`, a stream now has its charts under the table too: the lag of the groups, what comes in and what each group processes per second, and the ends of the partitions ([20b-cli-ui.md](20b-cli-ui.md#charts-of-a-stream)).
- **Offsets that do not go back.** The committed offset of a consumer group is confirmed by the quorum: a node that goes down no longer makes a group read again what it had committed ([53-streams.md](53-streams.md#consumer-groups)).
- **An ack that is never stuck.** An acknowledgement interrupted by the loss of a node halfway through no longer keeps the message from being acknowledged again ([12-delivery.md](12-delivery.md)).
- **Updating:** transactions turn on by themselves once every node runs this version. Until then `POST /transactions` answers `409` with `Retry-After`.

## v0.3.33 (2026-12-22)

### Newer SQLite and dependencies under the hood

- **SQLite 3.55.0.** The SQLite bundled in the node moves from 3.54.1 to 3.55.0 (`rusqlite` 0.44). There is nothing to configure ([05-dependencies.md](05-dependencies.md)).
- **Dependencies up to date.** The TLS library (`rustls` 0.23.49, in the node and in the Rust connector: `taba-client`, `taba-cli`), the async runtime (`tokio` 1.54.2) and the AWS SDK used by the S3 backup are updated.

## v0.3.32 (2026-12-15)

### Quantum-ready TLS and a clean dependency audit

- **Post-quantum key exchange in the TLS of Taba.** The cluster channel, the SQS, SNS, AMQP and Kafka gateways, the OTLP export and the Rust connector (`taba-client`, `taba-cli`) now use the `aws-lc-rs` provider of `rustls`, which negotiates the hybrid `X25519MLKEM768` group when the other side offers it ([05-dependencies.md](05-dependencies.md)).
- **Dependencies up to date and clear of known advisories.** `ecdsa` (RUSTSEC-2026-0675) and the crates yanked from crates.io are updated, with the rest of the Dependabot updates of the week; the scans of the dependencies pass with no exception added.

## v0.3.31 (2026-12-12)

### Your RabbitMQ RPC, delayed messages and Kafka Connect, on Taba, unchanged

Milestone 8 brings the features that kept real broker applications from moving to Taba. They are proved the same way as everything else: the native clients of six languages run the same scenarios against Taba and against the real RabbitMQ and Apache Kafka.

- **Delayed messages for RabbitMQ applications.** The `x-delayed-message` exchange of the delayed-message plugin works as it is: `x-delay` holds each publication, stored and replicated by Taba, not kept in memory ([39-gateway.md](39-gateway.md#exchanges-and-bindings)).
- **RPC with direct reply-to.** `amq.rabbitmq.reply-to` works: the answer reaches the channel that asked, from any node of the cluster ([39-gateway.md](39-gateway.md#direct-reply-to)).
- **Kafka Connect and Schema Registry.** A distributed Kafka Connect worker and the Confluent Schema Registry run against the Kafka gateway with no change: connectors start, keep their state and survive a restart ([39-gateway.md](39-gateway.md#kafka-connect-schema-registry-and-kafka-streams)).
- **Compressed Kafka batches.** Producers can keep gzip, snappy, lz4 or zstd turned on; Taba stores the records uncompressed, so any reader gets them.
- **Kafka admin APIs.** `ListGroups`, `DescribeGroups`, `DescribeConfigs`, `AlterConfigs`, `IncrementalAlterConfigs` and `OffsetForLeaderEpoch`: the admin tools and the Kafka UIs see the groups and change the topic configurations.

## v0.3.30 (2026-12-11)

### The operator decides when a node is gone

- **Forced exclusion of a node.** `POST /cluster/nodes/{nodeId}/exclude` takes out of the cluster a node that will not come back, without waiting for the vote ([07-cluster.md](07-cluster.md)).
- **Cluster-wide topic metrics.** The operations port of any node answers the topic metrics consolidated across the cluster ([13-observability.md](13-observability.md)).
- Every version is now validated end to end (three-node cluster, nodes killed, no message lost, S3 backup and restore) on its own images before the tag exists.

## v0.3.28 (2026-12-08)

### A Kafka UI and a gateway dashboard in your terminal

- **Streams in the TUI.** `taba-cli` browses a stream like a Kafka UI: its partitions with their offsets, the lag of each consumer group and the records of a partition ([20b-cli-ui.md](20b-cli-ui.md#partitions-of-a-stream)).
- **Gateways tab.** Connections, requests and errors of the SQS, SNS, AMQP and Kafka gateways, per node and protocol, with charts ([20b-cli-ui.md](20b-cli-ui.md#gateways)).

## v0.3.27 (2026-12-06)

### Streams and Kafka: a log and a queue in the same cluster

- **Stream topics.** A partitioned, replicated log in the style of Kafka, next to the queues, in the same cluster and the same API: offsets, consumer groups, idempotent producers, retention ([53-streams.md](53-streams.md)).
- **Kafka gateway.** Kafka clients (Java, librdkafka, franz-go, kafka-python, kafkajs) produce and consume on Taba streams ([39-gateway.md](39-gateway.md#kafka)).
- **AMQP stream queues.** `x-queue-type: stream` over the AMQP gateway is a Taba stream ([39-gateway.md](39-gateway.md#stream-queues)).
- A distributor copies its publications to streams too, so one publication can feed both queues and logs.
- **Documentation site**, with install guides, an architecture in brief and tutorials in every language of the connectors ([rafaelpontani.github.io/taba](https://rafaelpontani.github.io/taba/)), and a comparative benchmark you can run against Kafka, Redpanda, RabbitMQ and NATS ([38-benchmarks.md](38-benchmarks.md)).

## v0.3.26 (2026-12-03)

### Bring your RabbitMQ applications

- **AMQP 0-9-1 gateway.** RabbitMQ clients connect to Taba with no code change: work queues, `fanout`, `direct`, `topic` and `headers` exchanges, dead-letter and TTL, publisher confirms, `basic.qos`, `basic.get` and `basic.consume` ([39-gateway.md](39-gateway.md#amqp-0-9-1)).
- `taba gateway check-amqp` reads the definitions a RabbitMQ exported and says, before you move, what Taba would refuse ([39-gateway.md](39-gateway.md#before-migrating-check-amqp)).
- How to move, step by step: [52-tutorial-from-sqs-and-rabbitmq.md](52-tutorial-from-sqs-and-rabbitmq.md).

## v0.3.17 to v0.3.21 (2026-11-17 to 2026-11-19)

### Install the connector from your language's registry

- The connectors are published on every version to the registry of each language: npm and PyPI (`taba-client`), the Go module proxy, RubyGems and Maven Central, besides crates.io and nuget.org ([21-connectors.md](21-connectors.md)).
- The Pulumi provider is on npm (`pulumi-taba`), and the OpenMessaging Benchmark driver is attached to every Release.

## v0.3.9 (2026-11-08)

### Pulumi

- **Pulumi provider**, with SDKs for TypeScript, Python, .NET and Go: topics, tokens and streams as code ([41-pulumi.md](41-pulumi.md)).

## v0.3.8 (2026-11-08)

### Terraform and OpenTofu

- **Terraform and OpenTofu provider**, in both registries: topics, distributors and tokens as code ([40-terraform.md](40-terraform.md)).
- `PUT /topics/{topic}` creates or updates a topic in one call, and `DELETE ?ifEmpty=true` deletes it only when it is empty ([16-client-api.md](16-client-api.md)).

## v0.3.7 (2026-11-06)

### Go, PHP and Ruby

- **Go, PHP and Ruby connectors**, with the same operations and the same contract tests as the others ([21-connectors.md](21-connectors.md)).

## v0.3.5 (2026-11-05)

### Bring your AWS SQS and SNS applications

- **SQS and SNS gateway.** Applications that use the AWS SDK talk to Taba by changing only the endpoint: queues, FIFO, batches, visibility, dead-letter, SNS topics and subscriptions ([39-gateway.md](39-gateway.md)).

## v0.3.4 (2026-11-04)

### Delayed publication

- A message can be published with `delaySeconds` and is born invisible until the delay passes ([12-delivery.md](12-delivery.md#delayed-publication)).

## v0.3.3 (2026-11-03)

### Faster clusters

- A three-node cluster consumes as fast as it publishes: the operations between nodes travel in protobuf batches, the bodies live in the topic database with group commit, and the publish path lost locks, thread switches and copies ([38-benchmarks.md](38-benchmarks.md)).
- **OpenMessaging Benchmark driver**, to measure Taba with the same tool as other brokers ([21-connectors.md](21-connectors.md#openmessaging-benchmark-driver-connectorsomb)).

## v0.3.2 (2026-10-28)

### Java, Node.js and Python

- **Java, Node.js and Python connectors**, next to the Rust and C# ones ([21-connectors.md](21-connectors.md)).

## v0.2.0 (2026-10-25)

### A cluster that comes back on its own

- **Cold start and restore.** A cluster that went down entirely comes back by itself, and one that lost its disks comes back from the S3 backup ([07-cluster.md](07-cluster.md#10-resuming-after-a-total-fall), [33-s3-backup.md](33-s3-backup.md)).
- **Rolling upgrade**: a new version replaces the nodes one at a time, with no stop ([23-operations.md](23-operations.md#upgrade-the-version-rolling)).
- **OpenAPI 3.1** documents of the client and monitoring APIs ([15-api-overview.md](15-api-overview.md)).

## v0.1.0 (2026-10-19)

### The first version

- Queues and distributors in the same HTTP API, a replicated cluster with quorum, FIFO, dead-letter, S3 backup, OpenTelemetry, mutual TLS between nodes, the Helm chart, `taba-cli` with its terminal interface, and the Rust and C# connectors ([01-overview.md](01-overview.md)).

## Sources and evidence

- `.github/scripts/release-notes.sh` (the section of a version, for the Release), the `finalize` job of `.github/workflows/release.yml` (writes it at the top of the Release) and the `release-notes` job of `.github/workflows/ci.yml` (a "Release vX.Y.Z" pull request needs its section, in both languages).
- The Releases of every version, with the full list of commits: [github.com/rafaelpontani/taba/releases](https://github.com/rafaelpontani/taba/releases).
