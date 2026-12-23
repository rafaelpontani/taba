---
title: Taba documentation (en-US)
summary: Index of the English documentation, with the reading order for each profile.
type: reference
status: stable
verified-on: 2026-12-23
sources: [README.md, AGENTS.md, crates/taba-node/src/lib.rs]
---

# Taba — documentation (en-US)

Taba is an open-source messaging system, shipped as a single Docker image, that combines **queue** (each message goes to one consumer) and **distribution** (each publication is copied to several queues) in the same HTTP API. This documentation describes **how it is today**, for someone who has never seen the project.

> **How to read the status badges.** Every feature described here carries a mark: ✅ implemented (code **and** test exist), 🟡 partial (the text says what is missing), ⬜ planned (does not exist yet), ⚠️ known limit (described in the document itself; one with a task carries a `PRB-…` code of the [roadmap](32-roadmap.md)).

> **Where this documentation comes from.** The original design documents were written before the code, to guide it, and were removed from the tree (they live in the git history). This folder was written **after** the code, by reading it. When the two disagree, the code wins.

> **Translation of [`../pt-BR/`](../pt-BR/README.md).** This folder mirrors `doc/pt-BR/` file by file: the files keep the same number prefix (`NN-`), only the name is in English. **Every change to one language folder must be applied to all the others** (see [24-conventions.md](24-conventions.md#documentation-in-several-languages)).

## Where to start

| You are… | Read in this order |
|---|---|
| **Someone who will use** Taba in an application | [01](01-overview.md) → [02](02-quick-start.md) → [03](03-concepts.md) → [09](09-topics.md) → [12](12-delivery.md) → [16](16-client-api.md) → [21](21-connectors.md) |
| **Someone who will operate** a cluster | [01](01-overview.md) → [02](02-quick-start.md) → [03](03-concepts.md) → [07](07-cluster.md) → [22](22-configuration.md) → [23](23-operations.md) → [33](33-s3-backup.md) → [34](34-helm-chart.md) → [13](13-observability.md) → [14](14-security.md) |
| **Someone who will contribute** code | [03](03-concepts.md) → [04](04-architecture.md) → [06](06-ring-and-replication.md) → [10](10-publishing.md) → [24](24-conventions.md) → [25](25-testing.md) → [26](26-use-cases.md) |
| **An AI** (agent) that will read or change the project | [llms.txt](llms.txt) → [03](03-concepts.md) → [04](04-architecture.md) → the document of the subject → [24](24-conventions.md) |

## Index

### Guides — install, architecture in brief, tutorials

Task-oriented pages, the same that open the tabs of the [site](https://rafaelpontani.github.io/taba/). The tutorials show programs in curl and in the eight connectors that `connectors/examples/run.sh` runs against a real node.

| File | Content |
|---|---|
| [42-install-local.md](42-install-local.md) | Install locally (developers): one node with Docker, the three-node Compose cluster, from the source, `taba-cli` |
| [43-install-kubernetes.md](43-install-kubernetes.md) | Install on Kubernetes with the Helm chart: install, reach the API, tokens, check, upgrade, uninstall |
| [44-scale.md](44-scale.md) | Scale: how many nodes, add and remove nodes (drain), KEDA, upgrades without downtime |
| [45-configure.md](45-configure.md) | Configure: where the configuration lives, the common keys, recipes (tokens, S3 backup, gateways) |
| [46-architecture-in-brief.md](46-architecture-in-brief.md) | Architecture in brief: Taba on one page |
| [47-tutorial-first-app.md](47-tutorial-first-app.md) | Tutorial: create a queue, publish, consume, ack |
| [48-tutorial-work-queue.md](48-tutorial-work-queue.md) | Tutorial: a work queue (invisibility, redelivery, dead-letter) |
| [49-tutorial-pub-sub.md](49-tutorial-pub-sub.md) | Tutorial: publish once, deliver to many (distributor topic) |
| [50-tutorial-fifo.md](50-tutorial-fifo.md) | Tutorial: order per group and deduplication (FIFO) |
| [51-tutorial-batches.md](51-tutorial-batches.md) | Tutorial: publish and confirm in batches |
| [52-tutorial-from-sqs-and-rabbitmq.md](52-tutorial-from-sqs-and-rabbitmq.md) | Tutorial: run an SQS/SNS or RabbitMQ application on Taba by changing only the endpoint |

### Part A — Understand

| File | Content |
|---|---|
| [01-overview.md](01-overview.md) | What Taba is, for whom, goals and requirements with the state of each one, what it is not |
| [02-quick-start.md](02-quick-start.md) | Start the three-node cluster, publish and consume, bring a node down |
| [03-concepts.md](03-concepts.md) | The mental model on one page: node, cluster, topic, message, block, ring, quorum |
| [54-whats-new.md](54-whats-new.md) | What's new: what each version brought, newest first (the top of each GitHub Release) |

### Part B — How it works inside

| File | Content |
|---|---|
| [04-architecture.md](04-architecture.md) | Node layers, the three ports, composition, module map |
| [05-dependencies.md](05-dependencies.md) | Libraries, tools and system dependencies, and why |
| [06-ring-and-replication.md](06-ring-and-replication.md) | Circular hash, blocks, primary/secondary/tertiary roles |
| [07-cluster.md](07-cluster.md) | Join, failure, voting, freezing, return, drain, synchronization, one-node profile |
| [08-storage.md](08-storage.md) | Memory, disk overflow, SQLite, restart |

### Part C — Functional specification

| File | Content |
|---|---|
| [09-topics.md](09-topics.md) | Queue, distributor, volatile queue, FIFO, dead-letter |
| [53-streams.md](53-streams.md) | Stream topics: the partitioned, replicated log in the style of Kafka, offsets, consumer groups, replication by fetch |
| [55-transactions.md](55-transactions.md) | Transactions: acknowledge and publish all or nothing, by the API, the connectors, Kafka and AMQP |
| [10-publishing.md](10-publishing.md) | The path of a published message |
| [11-durability.md](11-durability.md) | What is guaranteed, what is not, and in which scenario |
| [12-delivery.md](12-delivery.md) | Consumption, long polling, invisibility, ack, delivery limit, groups |
| [13-observability.md](13-observability.md) | Metrics, health, conditions, traces, logs |
| [14-security.md](14-security.md) | Tokens, cluster mutual TLS, rate limit, client IP |

### Part D — Interfaces

| File | Content |
|---|---|
| [15-api-overview.md](15-api-overview.md) | The three APIs and the common conventions |
| [16-client-api.md](16-client-api.md) | Topics, messages and tokens, route by route |
| [17-operations-api.md](17-operations-api.md) | Health, metrics and drain |
| [18-cluster-api.md](18-cluster-api.md) | Node-to-node routes and the permanent channel |
| [19-errors-and-limits.md](19-errors-and-limits.md) | Catalogue of errors and limits |
| [20-cli.md](20-cli.md) | `taba` (server) and `taba-cli` (client) |
| [20b-cli-ui.md](20b-cli-ui.md) | The full-screen interface (`taba-cli tui`): open, configure, screens and keys |
| [21-connectors.md](21-connectors.md) | Client libraries and the common contract |

### Part E — Operate

| File | Content |
|---|---|
| [22-configuration.md](22-configuration.md) | All parameters and defaults |
| [23-operations.md](23-operations.md) | Runbook: start, scale, retire, diagnose, backup, stop and start |
| [33-s3-backup.md](33-s3-backup.md) | Optional S3 backup: what goes to the bucket, restore, eviction, flush, stop |
| [34-helm-chart.md](34-helm-chart.md) | Helm chart: what it creates, every value (Ingress, MinIO/S3, Prometheus/Telegraf collector, OTLP, KEDA) |
| [35-helm-use-cases.md](35-helm-use-cases.md) | Helm chart: operating modes and the bash tests for each |

### Part F — Contribute

| File | Content |
|---|---|
| [24-conventions.md](24-conventions.md) | Code, API, folders, language |
| [25-testing.md](25-testing.md) | Test levels and how to write one |
| [36-known-issues.md](36-known-issues.md) | Index of the known issues: the open ones, where the open and the fixed are, and how a section is written |
| [36a-known-issues.md](36a-known-issues.md) | Known issues still open: intermittent tests (some turned off in CI), cause found so far and next step |
| [36f-known-issues.md](36f-known-issues.md) | Known issues already fixed: cause, fix and verification, kept as history and for when one comes back |
| [37-guarantees.md](37-guarantees.md) | The guarantees as checkable rules (I1 to I6) and the chaos run that checks them |
| [38-benchmarks.md](38-benchmarks.md) | The local comparative benchmark (`bench/run.sh`): fairness rules, durability levels, workloads and the report |
| [39-gateway.md](39-gateway.md) | The gateway for the AWS SDKs: SQS and SNS on ports of the node, the access keys, what is supported and the differences from SQS and SNS |
| [40-terraform.md](40-terraform.md) | The Terraform and OpenTofu provider: queues, distributors and tokens as code, `force_destroy`, `create_or_update`, the token secret in the state, tests and publication |
| [41-pulumi.md](41-pulumi.md) | The Pulumi provider: the Terraform provider bridged to TypeScript, Python, .NET and Go; installation, `createOrUpdate`, replacement and rotation, tests and publication |
| [26-use-cases.md](26-use-cases.md) | The `UC-…` format and the coverage rule |
| [26a-implemented-use-cases.md](26a-implemented-use-cases.md) | Cases with a test |
| [26b-planned-use-cases.md](26b-planned-use-cases.md) | Cases without a test yet |
| [27-ci-cd.md](27-ci-cd.md) | Workflows, images and releases |

### Part G — Reference and project

| File | Content |
|---|---|
| [28-glossary.md](28-glossary.md) | Project terms |
| [29-mind-map.md](29-mind-map.md) | The project on one map |
| [30-decisions.md](30-decisions.md) | Why each thing is the way it is |
| [32-roadmap.md](32-roadmap.md) | What comes next |

## Conventions of this documentation

- Text in US English. Identifiers (routes, configuration keys, fields, error codes) stay in English, in `code`.
- A name such as `05-particionamento-replicacao.md`, with no folder, is a document of the original design (written before the code) that was **removed** from the tree: it is in the git history, in commit `71183b9` and earlier. Where it and the code disagree, the code wins.
- Every file starts with metadata (`summary`, `status`, `verified-on`, `sources`) and ends with **Sources and evidence**: the paths in the code and the `UC-…` use cases that back up what was said.
- The diagrams are SVG images generated from JSON in `doc/diagrams/source/` (the index is in [24-conventions.md](24-conventions.md#diagram-index)); the SVG is the output, the JSON is the source.
- Links between files use the file name; there is no continuous section numbering across files as in the historical documentation.
