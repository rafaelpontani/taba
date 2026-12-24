<p align="center">
  <img src="doc/diagrams/img/en-US/hero.gif" width="100%" alt="Taba: efficient open-source messaging (queues, FIFO, pub/sub and streams) that scales and manages itself, from a single Docker image. Animation: 3 nodes, each drawn as a 3-story building. Several producers come and go and publish messages; each message has a primary node, which replicates it to the other two, and every node is the primary of some of them. Consumers arrive later, read asynchronously and confirm with an ack.">
</p>

🇺🇸 **English** | 🇧🇷 [Português (Brasil)](README-pt-BR.md)

> 📖 **Official documentation: [rafaelpontani.github.io/taba](https://rafaelpontani.github.io/taba/)**: install, architecture, tutorials in nine languages, the full documentation and the API reference.
>
> 🆕 **[What's new](doc/en-US/54-whats-new.md)**: what each version brought, newest first.

[![Release](https://github.com/rafaelpontani/taba/actions/workflows/release.yml/badge.svg?branch=main)](https://github.com/rafaelpontani/taba/actions/workflows/release.yml) [![OpenSSF Scorecard](https://api.scorecard.dev/projects/github.com/rafaelpontani/taba/badge)](https://scorecard.dev/viewer/?uri=github.com/rafaelpontani/taba) [![OpenSSF Best Practices](https://www.bestpractices.dev/projects/16831/badge)](https://www.bestpractices.dev/projects/16831) [![SLSA provenance](https://img.shields.io/badge/SLSA-provenance-blue)](#verifying-a-release)

**Taba** is a **messaging suite built for efficiency**: queues (like SQS), FIFO queues, pub/sub (like SNS) and streams (like Kafka) behind one HTTP API, from **a single Docker image** and with **no external dependencies** (no coordinator, no database, no separate broker). It **manages itself**: add a node and the cluster rebalances; remove one and it hands its work over before leaving, with no downtime; a node that fails is voted out and rejoins by itself. Every message is replicated across nodes and kept in memory, with a **continuous backup to S3**. A **Helm chart**, a **terminal UI** and published packages come with it.

**Bring the code you already have.** An application written for the **AWS SDK (SQS and SNS)**, for a **RabbitMQ client (AMQP 0-9-1)** or for a **Kafka client** runs on Taba **without changing its code**: you change the address and the settings of the connection ([how](#keep-your-code-sqs-sns-rabbitmq-and-kafka-clients)).

Its goal is to do the work of a message broker with **few resources**: little CPU and memory per message, few machines, and little time spent operating it. If you want to get away from per-message billing, from a cluster of brokers to operate, or from depending on a cloud, Taba is for you.

## Queues and streams

Taba is first a **message broker** (queues, FIFO and pub/sub), and it also has **streams**: partitioned, replicated logs with offsets and consumer groups, in the same cluster, with the same API and the same tokens ([stream topics](doc/en-US/53-streams.md)). They are for different jobs:

- **A queue** does the work around each message in the broker: it records the delivery, waits for the ack, redelivers on the deadline, counts the attempts and moves the message to a dead-letter queue.
- **A stream** only appends and reads in sequence. A record stays after it is read, each reader keeps its position (an offset), so the history can be read again, by as many consumer groups as needed. Confirming and retrying are the application's job.

Use the streams from the native API, from **Kafka clients** (through the [Kafka gateway](doc/en-US/39-gateway.md#kafka)) or as **RabbitMQ stream queues** over AMQP 0-9-1 ([how](doc/en-US/39-gateway.md#stream-queues)). They are new, with limits: no stream processing of their own, and stream operations in only part of the connectors ([the limits](doc/en-US/53-streams.md#limits-and-what-is-not-done-yet)).

The [Performance](#performance) numbers are of streams, through the Kafka gateway; queues against RabbitMQ and NATS, and three-node clusters, are in the [benchmark guide](doc/en-US/38-benchmarks.md#results).

## At a glance

| | |
|---|---|
| **Topics** | Queues (one consumer per message, redelivery when not confirmed, dead-letter), **FIFO** queues (order per group and deduplication), distributors (pub/sub by name prefix) and **streams** (partitioned logs read by offset) |
| **Cluster** | 3 or more identical nodes, **no coordinator and no single point of failure**. A node that fails is voted out; when it recovers it rejoins by itself |
| **Scaling** | **Horizontal**, in both directions: a new node takes its share of the topics; a leaving node drains first. Autoscaling with KEDA on Kubernetes |
| **Durability** | Each message is confirmed by a **quorum** of nodes (3 copies by default) and backed up **continuously to S3** (AWS, SeaweedFS, MinIO, Ceph...) |
| **Deployment** | One Docker image (58 MB), Docker Compose, or the **Helm chart** at `oci://ghcr.io/rafaelpontani/charts/taba` |
| **Operation** | `taba-cli`, a command line with a **full-screen terminal UI** (cluster health, topics, queue charts, streams browsed like in a Kafka UI with the lag of each consumer group, the gateways of each node), plus Prometheus and OpenTelemetry metrics |
| **Compatibility** | Applications written for the **AWS SDK (SQS and SNS)**, for a **RabbitMQ client (AMQP 0-9-1)** or for a **Kafka client** connect with no code change ([SQS and SNS](#use-the-aws-sdk-without-changing-your-code), [AMQP 0-9-1](#use-a-rabbitmq-client-amqp-0-9-1), [Kafka](#use-a-kafka-client)) |
| **Clients** | Plain HTTP from any language; ready connectors for **Java, C#/.NET, Python, PHP, Ruby, Node.js, Go and Rust** (published on crates.io, nuget.org, npm, PyPI, RubyGems, Maven Central and the Go module proxy: [official packages](#official-packages)), all with no dependencies, plus a driver for the [OpenMessaging Benchmark](connectors/omb/README.md) |
| **License** | Server AGPLv3, connectors Apache-2.0 |

## Keep your code: SQS, SNS, RabbitMQ and Kafka clients

Moving to another broker usually means rewriting every producer and every consumer. Moving to Taba does not: the node speaks the wire protocols your applications already use, and every queue or stream they create is an ordinary Taba topic, replicated by quorum and backed up to S3.

| Your application uses | Point it at Taba | What changes |
|---|---|---|
| **Amazon SQS and SNS**, through the AWS SDK (C#, Java, Python, Node.js, Go, Rust) | `AWS_ENDPOINT_URL_SQS=http://taba:9324` | The endpoint and the access key ([how](#use-the-aws-sdk-without-changing-your-code)) |
| **RabbitMQ**, through an AMQP 0-9-1 client (`RabbitMQ.Client`, `amqp-client`, `pika`, `amqplib`, `amqp091-go`, `lapin`) | `amqp://any-user:<token>@taba:5672/` | The URI; the password is a Taba token ([how](#use-a-rabbitmq-client-amqp-0-9-1)) |
| **Kafka**, through its native clients | `bootstrap.servers=taba:9092` | The address, SASL/PLAIN with a Taba token ([how](#use-a-kafka-client)) |
| Nothing yet | `http://taba:8080`, or a connector in eight languages | You start with the native API ([how](#try-it-in-a-minute)) |

- **Faster than the broker it replaces.** On the same 4 cores, a RabbitMQ application publishing through the AMQP gateway of Taba reached **21,000 messages per second, 1.5 times RabbitMQ itself** (13,900), with a lower p99 latency at 10,000 per second ([the run](doc/en-US/38-benchmarks.md#through-the-amqp-gateway)).
- **Proven against the original.** The same scenarios run with the native client of each language against Taba and against the reference: RabbitMQ 3.13 and 4.4 for AMQP, the ElasticMQ and moto emulators for SQS and SNS. Every line has to pass on both ([AMQP](connectors/gateway-contract-broker/README.md), [SQS and SNS](connectors/gateway-contract/README.md)).
- **No surprise in production.** What has no faithful translation (a FIFO SNS topic, a RabbitMQ priority queue) is **refused with an explicit error** when it is declared, never accepted and quietly degraded. Before migrating from RabbitMQ, `taba gateway check-amqp` reads the definitions you exported and lists what would be refused.
- **Nothing more to run.** The gateways are inside every node, in the same image: no sidecar, no proxy, no state of their own. Any node serves any connection.
- **One system, several doors.** The queues an SDK or a RabbitMQ client creates are seen by `taba-cli`, the terminal UI, the metrics and the native connectors, so you can migrate one service at a time.

Amazon SQS, Amazon SNS and RabbitMQ are trademarks of their owners; Taba is not affiliated with them.

## Why Taba

**Fast by default.** Messages are written to and served from **memory**, replicated across the nodes; the disk only comes in when memory fills up. Consumers read what is already in RAM, with no tuning and no extra configuration. Memory is not split equally: topics with the most reads keep the most messages hot.

**Low operating cost.**
- **Nothing billed per message:** you pay for the machines, nothing else.
- **Little to run:** no broker cluster, no coordinator (ZooKeeper, etcd), no external database. Each node uses about **35 MiB of RAM** while serving the demo load shown below.
- **No one rebalances by hand:** scale out or in and the cluster moves the blocks of topics between nodes by itself, without stopping. Scaling down drains the leaving node first, one node at a time.
- **Backup with almost no S3 cost:** a message consumed before the backup window closes (60 s by default) **never goes to S3**, so fast traffic generates almost no requests to the bucket. What stays is sent in segments.

**Reliable.**
- A write is only confirmed after a **quorum** of nodes holds it in memory.
- Nodes **monitor each other** and vote out the one that fails; it **rejoins by itself** when it comes back.
- The **S3 backup never delays a write** and lets a whole cluster that went down **restore itself** at start (only the last backup window is at risk).
- Every version is validated end to end by the release pipeline before it is published: a three-node cluster with nodes crashing, draining and returning, **with no loss of confirmed messages**, plus S3 backup and restore ([docker/validate.sh](docker/validate.sh)).

## Performance

Taba (streams, through the Kafka gateway) against Kafka 3.8 and RabbitMQ 3.13, measured with the [OpenMessaging Benchmark](https://github.com/openmessaging/benchmark): one node with 4 cores and 3 GB, the same limits for all, 1 KB messages.

![Taba, Kafka and RabbitMQ on one node. Maximum throughput: 141 thousand, 182 thousand and 13.9 thousand messages per second. At 10,000 messages per second: latency (p50) 1 ms, 2 ms and 612 ms; CPU 0.43, 1.48 and 2.50 cores; peak memory 135 MB, 1,323 MB and 958 MB. Memory at rest: 22 MB, 271 MB and 199 MB. Startup of a node: 3 s, 19 s and 13 s. Highlights: 3 to 6 times less CPU, 7 to 10 times less peak memory, 3 s to start a node, 10 times the throughput of RabbitMQ](doc/diagrams/img/en-US/bench-overview.svg)

One run on a laptop, with the same limits for all: it shows the order of magnitude. [Full numbers, limits and how to reproduce →](doc/en-US/38-benchmarks.md#results)

## See it running

The `taba-cli` terminal UI (`taba-cli tui`) on the Compose cluster, under a demo load ([doc/diagrams/scripts/capture-tui.sh](doc/diagrams/scripts/capture-tui.sh)):

| Cluster health | Topics, with the charts of the selected queue |
|---|---|
| ![Cluster tab: conditions, the nodes and the charts of the selected node](doc/diagrams/img/en-US/tui-cluster.png) | ![Topics tab: queues, a distributor and a FIFO queue, with depth and publish and consume rates](doc/diagrams/img/en-US/tui-topics.png) |
| **Publish and consume flow of a queue** | **A node in detail, with its S3 backup** |
| ![Flow chart of the orders queue: messages in, out and acknowledged per second](doc/diagrams/img/en-US/tui-queue-chart.png) | ![Node detail: storage, quorum and channel signals and the S3 backup state](doc/diagrams/img/en-US/tui-node.png) |
| **A stream browsed like in a Kafka UI: newest first, live, with a consumer group as a reference** | **The partitions of a stream and the lag of each consumer group** |
| ![Messages of the clicks stream: the partitions with the lag of the analytics group, the records newest first with the time they were published, their key and headers, and pending for what the group has not processed yet](doc/diagrams/img/en-US/tui-stream.png) | ![Partitions of the clicks stream: primary, replicas, first and last offset of each partition, and the total lag and committed offset of each consumer group](doc/diagrams/img/en-US/tui-stream-partitions.png) |
| **The lag of the consumer groups over time** | **The gateways (SQS, SNS, AMQP, Kafka) of each node** |
| ![Chart of the lag of the consumer groups of the clicks stream over the last five minutes](doc/diagrams/img/en-US/tui-stream-charts.png) | ![Gateways tab: per node and protocol, the state, the port, the connections, the requests and the errors](doc/diagrams/img/en-US/tui-gateways.png) |
| **The transactions of the cluster: native, RabbitMQ and Kafka** | **A transaction put together by hand, before the commit** |
| ![Transactions tab: committed and aborted, the chart per second and the last transactions](doc/diagrams/img/en-US/tui-transactions.png) | ![Review of a transaction: the message to acknowledge and the publications](doc/diagrams/img/en-US/tui-transaction-review.png) |

Everything the interface does can also be done with one-line commands ([doc/en-US/20b-cli-ui.md](doc/en-US/20b-cli-ui.md)).

## Try it in a minute

With Docker, a three-node cluster (behind an example HAProxy) starts with one command. An init container creates the cluster certificate and the root token, the first node forms the cluster and the other two join:

```bash
docker compose up -d              # three "healthy" nodes in about a minute (public images from Docker Hub)
```

To build the images from this repository instead (for development): `docker compose -f docker-compose.yml -f docker-compose.dev.yml up --build -d`.

Then, with the [`taba-cli`](doc/en-US/20-cli.md), which already ships in the Compose file pointed at the cluster (and with the root token):

```bash
docker compose run --rm taba-cli cluster status -o table             # the three nodes, no conditions
docker compose run --rm taba-cli topic create orders --type queue
echo '{"order": 9001}' | docker compose run --rm -T taba-cli publish orders --stdin
docker compose run --rm taba-cli consume orders --wait 5 --ack      # receive and confirm
```


The client API is also at `http://localhost:8080` for any HTTP client (with `Authorization: Bearer <root token>`; the token is in the `secrets` volume: `docker compose run --rm --entrypoint cat taba-cli /secrets/root-token`; on Windows Git Bash prefix the command with `MSYS_NO_PATHCONV=1`). The Compose file already starts the S3 backup, in a SeaweedFS next to the cluster. `docker compose down -v` deletes everything. HAProxy is just an example: any load balancer works. For a single node, with no cluster, see [Develop on one node](#develop-on-one-node).

**Want a populated cluster to test with?** `docker/seed-demo.sh` deletes everything, starts the cluster, creates a local **`admin` token** (`local-admin`, the way to use Taba: the root token only bootstraps it and is not used outside the containers) and writes it to `docker/.local/admin-token` (ignored by git), points the `local_admin` profile of the `taba-cli` installed on your machine to `http://localhost:8080` and that token (it updates the profile if it exists, otherwise creates it as the default; `--no-profile` skips it), and fills the cluster with queues (balanced, noisy and FIFO) and distributors, 100,000 messages each. Then `taba-cli topic list` just works. Details in [Demo data](doc/en-US/25-testing.md#demo-data-dockerseed-demosh).

> **Careful in production:** stop and update nodes **one at a time** (`docker compose stop` sends `SIGTERM`, which triggers a graceful *drain*). Losing **two nodes in a row** locks a 3-node cluster. Stopping **all** nodes at once loses the messages and topics, unless the S3 backup is on: then the cluster restores itself at start, except for the last backup window. See the [operations guide](doc/en-US/23-operations.md).

## Taba vs. the alternatives

Systems of the same class, the message brokers (streams are [another job](#queues-and-streams)):

| | **Taba** | SQS + SNS | RabbitMQ | NATS JetStream |
|---|---|---|---|---|
| **Where it runs** | Anywhere: machine, VM, Docker, Kubernetes | AWS only | Wherever you host it, or as a managed service | Wherever you host it, or as a managed service |
| **What to run** | The same image on 3 nodes (1 for dev) | Nothing (managed) | A broker (more nodes for high availability) | A server (3 or more for replicated streams) |
| **Queue and pub/sub** | In the same HTTP API | Two separate services | Queues and exchanges | Subjects, streams and consumers |
| **Protocols your code already speaks** | HTTP, **SQS and SNS** (AWS SDK), **AMQP 0-9-1** (RabbitMQ clients) and **Kafka** | SQS and SNS | AMQP 0-9-1, and others by plugin (MQTT, STOMP, AMQP 1.0) | NATS, and MQTT |
| **Work per message** | Ack, redelivery, dead-letter and expiry per message, in the broker | Per message, in the service | Ack, redelivery and dead-letter per message, in the broker | Ack and redelivery per message; no dead-letter queue (an advisory when the attempts run out) |
| **High availability** | Built in: replication by quorum, vote and automatic rejoin | Managed by AWS | Quorum queues on a cluster | Streams replicated by Raft |
| **Scaling** | Add or remove a node: it rebalances by itself | Automatic (managed) | Nodes in the cluster; queue leaders rebalanced by command | Servers in the cluster; streams placed when created and moved by command |
| **Backup** | Continuous to S3, restored at start | Managed by AWS | Definitions export; messages with external tools | Stream snapshots by command |
| **Local development** | The same image as production | An emulator (LocalStack) or an AWS account | The same software | The same software |
| **Billing** | No per-message billing: infrastructure only | Per request | Infrastructure, or a managed plan | Infrastructure, or a managed plan |

## Common questions

**Is Taba a single server?** No. It is a cluster of identical nodes with no coordinator. Three nodes are the recommended minimum for production; one node is the one-node profile, for development.

**Does it scale horizontally?** Yes. The topics are split into blocks on a consistent-hash ring; a new node takes over its share and a node that leaves hands its share over first. On Kubernetes the chart can scale with KEDA.

**What happens if a node goes down?** The others detect it, vote it out and keep serving from the replicas. When it comes back it is re-admitted and synchronized. With 3 nodes the cluster survives one node at a time.

**Does it support S3?** Yes, as a continuous backup of messages, topics and tokens to any S3 that honors conditional writes (AWS S3, SeaweedFS, MinIO, Ceph). The Compose file already starts with it on, in a SeaweedFS. Details in [doc/en-US/33-s3-backup.md](doc/en-US/33-s3-backup.md).

**Is there a Helm chart?** Yes: `oci://ghcr.io/rafaelpontani/charts/taba`, with the S3 backup, Ingress, Prometheus, OpenTelemetry and KEDA autoscaling as options ([Run it on Kubernetes](#run-it-on-kubernetes-helm)).

**Is there a user interface?** Yes, in the terminal: `taba-cli tui` ([See it running](#see-it-running)). There is no web dashboard; for long-term charts, use the Prometheus metrics.

**Can my application that uses Amazon SQS or SNS use Taba?** Yes, with the gateway of the node: you change the endpoint of the SDK and keep the code ([how, with examples in six languages](#use-the-aws-sdk-without-changing-your-code)). It covers SQS (standard and FIFO) and SNS topics that publish to those queues; what is not covered is listed there.

**Can my RabbitMQ application use Taba?** Yes, with the AMQP 0-9-1 gateway of the node: you point the connection URI at Taba, with a Taba token as the password, and keep the code ([how, with examples in six languages](#use-a-rabbitmq-client-amqp-0-9-1)). It covers work queues, `direct`, `fanout`, `topic` and `headers` exchanges, publisher confirms, dead-letter and TTL. A Taba queue does not keep the order of a RabbitMQ queue, and priorities are refused; the transactions of a channel (`tx.select`) work; stream queues are Taba streams of one partition. `taba gateway check-amqp` tells you before you migrate.

**Can my Kafka application use Taba?** Yes, with the Kafka gateway of the node, over the stream topics: you point `bootstrap.servers` at Taba, with a Taba token as the SASL/PLAIN password ([how, with examples](#use-a-kafka-client)). The transactional producer and `read_committed` work ([doc 55](doc/en-US/55-transactions.md)); what is served is listed in [doc 39](doc/en-US/39-gateway.md#kafka).

**Is it in production?** Yes. Every version is published to Docker Hub, GHCR, crates.io, nuget.org, npm, PyPI, RubyGems, Maven Central, the Go module proxy, the Terraform and OpenTofu registries and GitHub Releases ([official packages](#official-packages)), signed and with provenance ([Verifying a release](#verifying-a-release)).

## Limits

What limits a Taba cluster is the hardware you give it, not a fixed number:

- **How many nodes:** the code has no maximum. Each node takes a share of the hash ring (128 virtual positions per node). The automated tests run clusters of up to 5 nodes, and every candidate release is validated end to end on Compose.
- **How much data:** each message is kept on 3 nodes (`replication.factor`), so the cluster holds about the sum of the nodes' memory and disk divided by 3. Memory can be capped per node (`memory.limit`); above it, messages overflow to the local disk.
- **Message size:** 5 MB by default, configurable per topic.
- **Minimum for production:** 3 nodes. Losing **two nodes in a row** in a 3-node cluster locks the cluster (there is no quorum), and nodes must be stopped and updated **one at a time**.

What Taba does not do:

- **Not every protocol:** Taba speaks HTTP, **SQS and SNS** ([below](#use-the-aws-sdk-without-changing-your-code)), **AMQP 0-9-1** ([below](#use-a-rabbitmq-client-amqp-0-9-1)) and **Kafka** ([below](#use-a-kafka-client)), each gateway with its limits. MQTT, STOMP, AMQP 1.0 and the RabbitMQ Stream protocol are not served.
- **Not a stream processing platform:** the streams keep and replay records ([Queues and streams](#queues-and-streams)), but there is no processing of the records in the server.
- **Out of scope for now:** a web interface, advanced authentication (OAuth/OIDC) and multi-region.
- **Still to come:** the PHP connector on Packagist (today its package is attached to each [Release](https://github.com/rafaelpontani/taba/releases)). See the [roadmap](doc/en-US/32-roadmap.md) and the [known issues](doc/en-US/36-known-issues.md).

## Develop on one node

For development, one container is enough (a cluster of one, data inside the container, **no authentication and no root token**, so it must never face a network):

```bash
docker run -d --name taba-dev -p 8080:8080 -e TABA_REPLICATION_FACTOR=1 rafaelpontani/taba

# the taba-cli (Linux, macOS, Git Bash; on PowerShell: scripts/install-cli.ps1). It uses http://127.0.0.1:8080 with no token by default
curl -fsSL https://raw.githubusercontent.com/rafaelpontani/taba/main/scripts/install-cli.sh | sh

taba-cli topic create orders --type queue
echo '{"order": 9001}' | taba-cli publish orders --stdin
taba-cli consume orders --wait 5 --ack
docker rm -f taba-dev                  # deletes the node and its data
```

[`scripts/install-cli.sh`](scripts/install-cli.sh) downloads the binary of the latest final Release for your system (Linux, macOS or Windows, x64 or arm64), checks its SHA256 against `SHA256SUMS` and puts it in `~/.local/bin` (on Debian, Ubuntu, Fedora, RHEL and the like it installs the `.deb` or `.rpm` with `sudo`; `TABA_CLI_PACKAGE=0` keeps to the binary); [`scripts/install-cli.ps1`](scripts/install-cli.ps1) does it on PowerShell, with a `.msi` for your user (no administrator) that adds it to your PATH (`TABA_CLI_VERSION=0.1.1` picks a version, `TABA_CLI_DIR=/usr/local/bin` the folder). Later, `taba-cli upgrade` brings the latest release ([how](doc/en-US/20-cli.md#install-and-upgrade)). Without installing anything, the image works too: `docker run --rm -e TABA_CLI_URL=http://host.docker.internal:8080 rafaelpontani/taba-cli topic list`. Tokens (root and `admin`) exist only with authentication, that is, in the cluster: Compose above or [Helm](#run-it-on-kubernetes-helm) below.

## Run it on Kubernetes (Helm)

The Helm chart is in [deploy/helm/taba/](deploy/helm/taba/). It needs Kubernetes 1.27+ and a default `StorageClass`.

```bash
# a 3-node cluster (the cluster certificate and the root token are generated once, as a Secret)
helm install taba oci://ghcr.io/rafaelpontani/charts/taba -n taba --create-namespace
# or, from a clone of this repository: helm install taba deploy/helm/taba -n taba --create-namespace
helm test taba -n taba
kubectl -n taba get secret taba-secrets -o jsonpath='{.data.root-token}' | base64 -d     # the root token
kubectl -n taba port-forward svc/taba 8080:8080                                          # the API at http://localhost:8080
```

Common setups (all optional, combine as needed):

```bash
# one single node for development (replication.factor=1: no auth, no cluster TLS)
helm install taba deploy/helm/taba -n taba --create-namespace --set config.replication.factor=1

# expose the API through an Ingress (use any maintained Ingress controller)
helm upgrade --install taba deploy/helm/taba -n taba \
  --set ingress.enabled=true --set ingress.className=nginx --set 'ingress.hosts[0].host=taba.example.com' \
  --set 'ingress.hosts[0].paths[0].path=/' --set 'ingress.hosts[0].paths[0].pathType=Prefix'

# S3 backup: a built-in SeaweedFS (testing) or your own bucket (AWS, Ceph, ...)
helm upgrade --install taba deploy/helm/taba -n taba --set seaweedfs.enabled=true
helm upgrade --install taba deploy/helm/taba -n taba --set backup.s3.bucket=my-bucket --set backup.s3.region=us-east-1

# metrics: a ServiceMonitor, a Prometheus or a Telegraf of its own, or OTLP push
helm upgrade --install taba deploy/helm/taba -n taba --set collector.type=prometheus
helm upgrade --install taba deploy/helm/taba -n taba --set otel.endpoint=http://otel-collector:4317

# autoscaling with KEDA (needs KEDA and a Prometheus; never below 3 nodes, scales down one node at a time)
helm upgrade --install taba deploy/helm/taba -n taba \
  --set autoscaling.enabled=true --set autoscaling.prometheus.serverAddress=http://prometheus:9090
```

Get the root token and create an `admin` token with the `taba-cli` (no local install: it runs as a throwaway pod):

```bash
ROOT=$(kubectl -n taba get secret taba-secrets -o jsonpath='{.data.root-token}' | base64 -d | tr -d '\n')

kubectl -n taba run taba-cli --rm -i --restart=Never --image=rafaelpontani/taba-cli:latest \
  --env TABA_CLI_URL=http://taba:8080 --env TABA_CLI_TOKEN="$ROOT" \
  -- token create --name ci-admin --permission admin --token-only
# prints tb_<id>.<secret>: the secret is shown only once, so store it (the cluster keeps just its hash)
```

Only the root token creates, changes or revokes `admin` tokens and stops the cluster; keep it in a vault and use the `admin` (or a narrower one, like `--permission publish,consume --prefix orders-`) day to day. More in [doc/en-US/20-cli.md](doc/en-US/20-cli.md) and [doc/en-US/14-security.md](doc/en-US/14-security.md).

Any node setting goes under `config` in a values file (for example `config.message.max-bytes`). Every value, what the chart creates, the validations it enforces and the safety rules of the autoscaling are in [doc/en-US/34-helm-chart.md](doc/en-US/34-helm-chart.md); the operating modes, each with its bash tests, are in [doc/en-US/35-helm-use-cases.md](doc/en-US/35-helm-use-cases.md).

## The API in four calls

Everything is HTTP. The formal contract is the OpenAPI document [openapi/client.json](openapi/client.json), generated from the routes and browsable on the [site](https://rafaelpontani.github.io/taba/api/client); the calls below are described in the [client API reference](doc/en-US/16-client-api.md).

| What you want | Call |
|---|---|
| Create a topic (Queue, Distributor or Stream) | `POST /topics` |
| Publish a message | `POST /topics/{topic}/messages` |
| Receive messages (long polling of up to 20 s) | `GET /topics/{topic}/messages` |
| Confirm consumption (ack) | `DELETE /topics/{topic}/messages/{id}` |

If the consumer does not confirm in time, the message becomes available again and is redelivered, as in SQS (the default invisibility is 120 s and can be adjusted).

## Connectors

The API is HTTP, so any language can already talk to Taba with the HTTP client it has. On top of that, the project provides **easy-to-use connectors** for the main languages, so you can publish and consume messages in a few lines. They have no external dependencies and run on old versions, up to 15 years old, as long as the platform speaks **TLS 1.2 or higher** (see each one's [base version](doc/en-US/21-connectors.md)):

| Language | Folder | Base version | State | Usage example |
|---|---|---|---|---|
| Java | `connectors/java/` | Java 11 | [ready](connectors/java/README.md) (nine blocking and `CompletableFuture` operations, `subscribe`) | [README](connectors/java/README.md) |
| C# | `connectors/csharp/` | .NET Framework 4.6.1 and .NET 5, 6, 8 and 10 | [ready](connectors/csharp/README.md) (nine async and sync operations, `subscribe`) | [README](connectors/csharp/README.md) |
| Python | `connectors/python/` | 3.9 | [ready](connectors/python/README.md) (synchronous and `asyncio` clients, `subscribe`) | [README](connectors/python/README.md) |
| PHP | `connectors/php/` | 5.6 | [ready](connectors/php/README.md) (nine operations, `subscribe`, consuming with a handler; one thread, so no automatic renewal of the invisibility) | [README](connectors/php/README.md) |
| Ruby | `connectors/ruby/` | 2.1 | [ready](connectors/ruby/README.md) (nine operations, blocks, `subscribe`, `CancelToken`) | [README](connectors/ruby/README.md) |
| Node.js | `connectors/node/` | 18 | [ready](connectors/node/README.md) (nine `Promise` operations, `subscribe`, types included) | [README](connectors/node/README.md) |
| Go | `connectors/go/` | 1.7 | [ready](connectors/go/README.md) (nine operations with `context.Context`, `Subscribe`) | [README](connectors/go/README.md) |
| Rust | `connectors/rust/client/` | 1.70 | synchronous ready ([README](connectors/rust/client/README.md)) | [example](connectors/rust/client/README.md) |

The eight ready connectors (Java, C#, Python, PHP, Ruby, Node.js, Go and Rust) have the same operations, the same defaults and the same errors: the [contract tests](connectors/contract/README.md) run one scenario through each of them against a real node, each in its oldest supported runtime, and then make them read each other's messages (PHP is the one difference: it runs one thread, so it cannot renew the invisibility while a handler runs). Publishing and consuming with an automatic ack (the message is deleted only if the handler does not fail):

```java
// Java
try (TabaClient client = new TabaClient(TabaConfig.of("http://localhost:8080").token(token))) {
    client.publishText("orders", "hello");
    client.consume("orders", new ConsumeOptions().waitTime(20), ctx -> System.out.println(ctx.getMessage().getBodyText()));
}
```

```csharp
// C#
using (var client = new TabaClient(new TabaConfig("http://localhost:8080") { Token = token }))
{
    await client.PublishJsonAsync("orders", new { order = 9001 });
    await client.ConsumeAsync<Order>("orders", async ctx => await ProcessAsync(ctx.Body));
}
```

```python
# Python
with Client("http://localhost:8080", token=token) as client:
    client.publish_json("orders", {"order": 9001})
    client.consume_with("orders", lambda ctx: print(ctx.message.body_text), wait_time=20)
```

```js
// Node.js
const client = new TabaClient({ baseUrl: 'http://localhost:8080', token });
await client.publishJson('orders', { order: 9001 });
await client.consumeWith('orders', { waitTime: 20 }, async ({ message }) => console.log(message.bodyText));
```

```go
// Go
client, _ := taba.NewClient(taba.Config{BaseURL: "http://localhost:8080", Token: token})
client.PublishJSON(ctx, "orders", map[string]int{"order": 9001})
client.ConsumeWith(ctx, "orders", &taba.ConsumeOptions{WaitTime: taba.Int(20)}, func(c *taba.MessageContext) error {
    fmt.Println(c.Message.BodyText())
    return nil // the message is deleted; returning an error keeps it
})
```

```php
// PHP
$client = new TabaClient(new TabaConfig('http://localhost:8080', $token));
$client->publishJson('orders', array('order' => 9001));
$client->consumeWith('orders', function ($context) { echo $context->message->bodyText(); }, array('waitTime' => 20));
```

```ruby
# Ruby
client = Taba::Client.new('http://localhost:8080', token: token)
client.publish_json('orders', order: 9001)
client.consume_with('orders', wait_time: 20) { |context| puts context.message.body_text }
```

```rust
// Rust (feature "serde")
client.publish_object("orders", &Order { number: 9001 })?;
client.consume_typed::<Order, _>("orders", &ConsumeOptions::default(), |d| {
    process_order(&d.body)?;
    Ok(())
})?;
```

Each one also has `subscribe` (the whole consume loop, until it is cancelled) and batch calls (`publishBatch`, `ackBatch`, `changeVisibilityBatch`); see its README.

The `taba-cli`, the client command line ([connectors/rust/cli](connectors/rust/cli/README.md)), is ready and is the shortest way to try a cluster.

**OpenMessaging Benchmark driver.** [`connectors/omb`](connectors/omb/README.md) is a driver for the [OpenMessaging Benchmark](https://github.com/openmessaging/benchmark), written on the Java connector, so Taba can be measured with the same tool and the same workloads as RabbitMQ and NATS. It is what the [benchmark](#performance) uses.

**Terraform and OpenTofu provider.** [`connectors/terraform`](connectors/terraform/README.md) manages queues, distributors and access tokens as code (`rafaelpontani/taba`), with plan, drift detection, import, a guard against removing a queue that still holds messages (`force_destroy`) and an optional `create_or_update` that takes over what already exists. It is on the [Terraform Registry](https://registry.terraform.io/providers/rafaelpontani/taba) and on the [OpenTofu Registry](https://search.opentofu.org/provider/rafaelpontani/taba) ([documentation](https://registry.terraform.io/providers/rafaelpontani/taba/latest/docs)), and its zips also come with each [Release](https://github.com/rafaelpontani/taba/releases) ([the guide](doc/en-US/40-terraform.md)).

```hcl
terraform {
  required_providers {
    taba = { source = "rafaelpontani/taba" }
  }
}

provider "taba" {
  endpoint = "https://taba.example.com:8080" # or TABA_URL
  token    = var.taba_token                  # or TABA_TOKEN
}

resource "taba_queue" "orders" {
  name           = "orders"
  ttl            = 86400
  max_deliveries = 5
}

resource "taba_token" "orders_app" {
  name           = "orders-app"
  permissions    = ["publish", "consume"]
  topic_prefixes = ["orders"]
  lifecycle { create_before_destroy = true }
}
```

**Pulumi provider.** [`connectors/pulumi`](connectors/pulumi/README.md) is the same provider for Pulumi, with SDKs for TypeScript/JavaScript, Python, .NET and Go (`pulumi-taba`, `pulumi-taba`, `Taba.Pulumi` and a Go module): queues, distributors and access tokens as code, with `preview`, drift detection, import and the same `forceDestroy` and `createOrUpdate`. It is published on npm, PyPI, nuget.org and the Go module proxy and packaged with each [Release](https://github.com/rafaelpontani/taba/releases) ([the guide](doc/en-US/41-pulumi.md)).

Other languages (C and C++ are deferred, with no date) use their own HTTP client. The design is in [the connectors guide](doc/en-US/21-connectors.md).

## Use the AWS SDK without changing your code

An application that already sends to **Amazon SQS** or publishes to **Amazon SNS** topics that feed SQS queues can run on Taba by **changing only the endpoint**. The node has a gateway that speaks the SQS and SNS wire protocols (the JSON and Query protocols, SigV4) and turns each call into a call to the client API, so the queues are ordinary Taba queues: replicated by quorum, backed up to S3 and reachable by the native API and the connectors as well. It is part of the node and of the image, **off by default**, and SQS and SNS are served on **one port**, `9324`.

**Advantages**
- **No code change, no new client:** the SDK you already use (C#, Java, Rust, Go, Python, Node.js, in current and in older versions) keeps working. The same scenarios run against the native SDK of each language in [the gateway contract tests](connectors/gateway-contract/README.md), and against ElasticMQ and moto to show that the tests are right.
- **Leave AWS without rewriting:** no billing per request, and the same queues run on your machine, on a VM or on Kubernetes. The local development is the same image as production, with no emulator.
- **Nothing more to run:** the gateway is inside every node. There is no extra service, no state of its own, and any node serves any call.
- **One system, two doors:** a message sent through the SDK is read by a native connector, and the other way around. Standard and **FIFO** queues, delay, dead-letter, message attributes, long polling and the AWS error codes are supported ([the full list](doc/en-US/39-gateway.md#what-is-supported)).

**Limitations** (each one is an explicit error, never silently ignored; all of them in [doc 39](doc/en-US/39-gateway.md#differences-from-sqs))
- SQS and SNS only. Amazon SNS delivers to **SQS queues only**: no HTTP, e-mail, SMS or Lambda subscribers.
- `RawMessageDelivery=true` and `FilterPolicy` on a subscription are **refused**, FIFO **topics** are refused, and a topic holds up to 20 subscriptions. The notification is not signed, so an application that verifies the SNS signature fails.
- A topic and a queue cannot share a name.
- The access keys are static and listed in a file (`gateway.aws.credentials-file`); temporary IAM role credentials are not accepted.
- There is no IAM, KMS or CloudWatch here: the queue policy and the encryption attributes are accepted and ignored.

### Run it

With the [Docker Compose cluster](#try-it-in-a-minute) the gateway is **already on** (SQS and SNS on `localhost:9324`), with a demo access key you can use right away:

```bash
docker compose up -d
export AWS_ENDPOINT_URL_SQS=http://localhost:9324 AWS_ENDPOINT_URL_SNS=http://localhost:9324
export AWS_ACCESS_KEY_ID=taba AWS_SECRET_ACCESS_KEY=taba-secret AWS_REGION=us-east-1
```

That key acts with the root token and is only for trying Taba (see [the access keys](doc/en-US/39-gateway.md#the-access-keys)). Or one node for development (no authentication, so any access key is accepted; it must never face a network):

```bash
docker run -d --name taba-dev -p 8080:8080 -p 9324:9324 \
  -e TABA_REPLICATION_FACTOR=1 -e TABA_GATEWAY_SQS_ENABLED=true -e TABA_GATEWAY_SNS_ENABLED=true \
  rafaelpontani/taba
```

Point the SDK at it. Current SDKs read the endpoint from the environment, so **the code does not change at all**:

```bash
export AWS_ENDPOINT_URL_SQS=http://localhost:9324
export AWS_ENDPOINT_URL_SNS=http://localhost:9324
export AWS_ACCESS_KEY_ID=test AWS_SECRET_ACCESS_KEY=test AWS_REGION=us-east-1   # any value while the authentication is off
```

Older SDK versions (before the endpoint variable) take it in the code, as every example below does. In a cluster the authentication is on: each application gets an access key that maps to a Taba token (its permissions and topic prefixes) in a credentials file mounted on the nodes. With the [Helm chart](#run-it-on-kubernetes-helm): `kubectl create secret generic aws-keys --from-file=credentials.json` and `helm install taba oci://ghcr.io/rafaelpontani/charts/taba --set gateway.sqs.enabled=true --set gateway.sns.enabled=true --set gateway.credentialsSecret.name=aws-keys --set gateway.sqs.publicUrl=https://queues.example.com`. The file format, the permissions and the settings are in [the gateway guide](doc/en-US/39-gateway.md#the-access-keys) and [the configuration](doc/en-US/22-configuration.md#gateway-for-the-aws-sdks).

### Connect

In every example the queue is called `orders`: that is the SQS queue name and also the name of the Taba topic (queue), so `taba-cli consume orders` reads the same messages. SQS does not use the name in the message calls, it uses the **queue URL** (`QueueUrl`). You get it from the name: `CreateQueue` (creates the queue, or returns the one that exists) or `GetQueueUrl` return `http://localhost:9324/000000000000/orders`, and that URL is what goes in `SendMessage`, `ReceiveMessage` and `DeleteMessage`. The `QueueArn` (`arn:aws:sqs:us-east-1:000000000000:orders`) is the identification of the queue that SNS uses in the subscription.

```python
# Python (boto3): create a queue, send, receive and delete
import boto3

sqs = boto3.client("sqs", region_name="us-east-1", endpoint_url="http://localhost:9324")
url = sqs.create_queue(QueueName="orders")["QueueUrl"]   # CreateQueue takes the NAME and returns the URL; the other calls use the URL
sqs.send_message(QueueUrl=url, MessageBody='{"order": 9001}')
for m in sqs.receive_message(QueueUrl=url, WaitTimeSeconds=5).get("Messages", []):
    print(m["Body"])
    sqs.delete_message(QueueUrl=url, ReceiptHandle=m["ReceiptHandle"])
```

SNS publishing to the same queue:

```python
sns = boto3.client("sns", region_name="us-east-1", endpoint_url="http://localhost:9324")
topic = sns.create_topic(Name="events")["TopicArn"]
queue_arn = sqs.get_queue_attributes(QueueUrl=url, AttributeNames=["QueueArn"])["Attributes"]["QueueArn"]   # arn:aws:sqs:us-east-1:000000000000:orders
sns.subscribe(TopicArn=topic, Protocol="sqs", Endpoint=queue_arn)   # the queue "orders" now gets every publication
sns.publish(TopicArn=topic, Message="hello", Subject="greeting")
```

```js
// Node.js (AWS SDK v3)
import { SQSClient, CreateQueueCommand, SendMessageCommand, ReceiveMessageCommand } from "@aws-sdk/client-sqs";

const sqs = new SQSClient({ region: "us-east-1", endpoint: "http://localhost:9324" });
const { QueueUrl } = await sqs.send(new CreateQueueCommand({ QueueName: "orders" }));   // the name goes in, the URL comes out
await sqs.send(new SendMessageCommand({ QueueUrl, MessageBody: "hello" }));
const { Messages } = await sqs.send(new ReceiveMessageCommand({ QueueUrl, WaitTimeSeconds: 5 }));
```

```java
// Java (AWS SDK v2)
SqsClient sqs = SqsClient.builder()
    .region(Region.US_EAST_1)
    .endpointOverride(URI.create("http://localhost:9324"))
    .build();
String url = sqs.createQueue(r -> r.queueName("orders")).queueUrl();   // the name goes in, the URL comes out
sqs.sendMessage(r -> r.queueUrl(url).messageBody("hello"));
```

```csharp
// C# (AWSSDK.SQS)
var sqs = new AmazonSQSClient(new AmazonSQSConfig { ServiceURL = "http://localhost:9324", AuthenticationRegion = "us-east-1" });
var url = (await sqs.CreateQueueAsync("orders")).QueueUrl;   // the name goes in, the URL comes out
await sqs.SendMessageAsync(new SendMessageRequest { QueueUrl = url, MessageBody = "hello" });
```

```go
// Go (aws-sdk-go-v2)
cfg, _ := config.LoadDefaultConfig(ctx, config.WithRegion("us-east-1"))
client := sqs.NewFromConfig(cfg, func(o *sqs.Options) { o.BaseEndpoint = aws.String("http://localhost:9324") })
created, _ := client.CreateQueue(ctx, &sqs.CreateQueueInput{QueueName: aws.String("orders")})   // the name goes in, the URL comes out
client.SendMessage(ctx, &sqs.SendMessageInput{QueueUrl: created.QueueUrl, MessageBody: aws.String("hello")})
```

```rust
// Rust (aws-sdk-sqs)
let shared = aws_config::defaults(BehaviorVersion::latest()).region("us-east-1").load().await;
let conf = aws_sdk_sqs::config::Builder::from(&shared).endpoint_url("http://localhost:9324").build();
let client = aws_sdk_sqs::Client::from_conf(conf);
let url = client.create_queue().queue_name("orders").send().await?.queue_url().unwrap().to_string();   // the name goes in, the URL comes out
client.send_message().queue_url(&url).message_body("hello").send().await?;
```

And the same message with no SDK at all, through the native API (the body of a message sent without attributes is stored as it is):

```bash
taba-cli consume orders --wait 5 --ack
```

## Use a RabbitMQ client (AMQP 0-9-1)

An application written for **RabbitMQ** can run on Taba by **changing only the connection URI**. The node has a gateway that speaks AMQP 0-9-1, the protocol of every RabbitMQ client, and turns each method into a call to the client API: a queue is a Taba queue, an exchange is a distributor, a binding is a target of that distributor. They are replicated by quorum, backed up to S3 and reachable by the native API and the connectors as well. The gateway is part of the node and of the image, **off by default** (`gateway.amqp.enabled`), on port `5672`, and the password is a **Taba token**:

```
amqp://any-user:<Taba token>@taba.example.com:5672/
```

**Advantages**
- **No code change, no new client:** the client you already use keeps working: `RabbitMQ.Client` (C#), `amqp-client` (Java), `pika` (Python), `amqplib` (Node.js), `amqp091-go` and the older `streadway/amqp` (Go) and `lapin` (Rust), in current and older versions. The same scenarios run with each of them against Taba and against RabbitMQ 3.13 and 4.4 in [the broker contract tests](connectors/gateway-contract-broker/README.md), with no line skipped.
- **More throughput on the same machine:** on 4 cores and 3 GB, one connection publishing with confirms reached **21,017 messages per second through Taba, against 13,936 on RabbitMQ** with quorum queues; at 10,000 per second both keep up, with a p99 of 1.2 s against 2.2 s ([the run](doc/en-US/38-benchmarks.md#through-the-amqp-gateway)).
- **A cluster that runs itself:** no Erlang cluster to operate, no queue leaders to rebalance by command, no mirrored or quorum queue to tune. Add a node and it takes its share; remove one and it drains first; the messages go to S3 continuously.
- **Work queues, pub/sub and routing:** the default exchange, `direct`, `fanout`, `topic` and `headers` exchanges, `exchange.bind`, publisher confirms, `basic.qos`, `basic.consume` and `basic.get`, `mandatory` with `basic.return`, requeue, dead-letter (`x-dead-letter-routing-key`, with the `x-death` header), `x-message-ttl`, `x-delivery-limit`, per-message `expiration`, and server-named queues and direct reply-to (`amq.rabbitmq.reply-to`) for RPC.
- **Know before you migrate:** `taba gateway check-amqp <definitions.json>` reads what your RabbitMQ exported (`rabbitmqctl export_definitions`) and prints as errors what Taba would refuse and as warnings what works differently. It needs no node.

**Limitations** (each refusal is an explicit error that names the argument, never silently ignored; all of them in [doc 39](doc/en-US/39-gateway.md#differences-from-rabbitmq))
- **A Taba queue does not keep the order of a RabbitMQ queue**: the messages are spread over the cluster. An application that depends on order (one consumer with `prefetch 1` is the usual sign) processes in another order without any error. A FIFO queue keeps the order per group, but cannot be declared through AMQP.
- Priorities (`x-max-priority`), length limits (`x-max-length`), `x-single-active-consumer`, plugin exchange types and `alternate-exchange` are **refused**. [Stream queues](doc/en-US/39-gateway.md#stream-queues) (`x-queue-type: stream`) are served, with one partition and a required prefetch.
- The dead-letter goes to one queue through the default exchange (`x-dead-letter-exchange: ""`), declared before its source; an expired message is deleted, not dead-lettered. `x-message-ttl` starts at 60 s, and a queue without `x-delivery-limit` takes 1000 deliveries (RabbitMQ 4 takes 20).
- There are no users and no virtual hosts: the password is a token, with its permissions and topic prefixes, and the only vhost is `/`. Policies are not read: declare the arguments.

### Run it with AMQP

With the [Docker Compose cluster](#try-it-in-a-minute) the gateway is **already on**, on `localhost:5672` (HAProxy in front of the three nodes), with the root token as the password. It is only for trying Taba:

```bash
docker compose up -d
TOKEN=$(docker compose run --rm --entrypoint cat taba-cli /secrets/root-token)   # Git Bash: prefix MSYS_NO_PATHCONV=1
export AMQP_URL="amqp://taba:$TOKEN@localhost:5672/"
```

Or one node for development (no authentication, so any user and password are accepted, `guest:guest` included; it must never face a network):

```bash
docker run -d --name taba-dev -p 8080:8080 -p 5672:5672 \
  -e TABA_REPLICATION_FACTOR=1 -e TABA_GATEWAY_AMQP_ENABLED=true \
  rafaelpontani/taba
export AMQP_URL="amqp://guest:guest@localhost:5672/"
```

With the [Helm chart](#run-it-on-kubernetes-helm), `--set gateway.amqp.enabled=true` opens the port on the pods and creates the Service `<release>-amqp` (AMQP is long-lived TCP, so it does not go through the Ingress; `--set gateway.amqp.service.type=LoadBalancer` exposes it alone, without the API). TLS is best ended at the load balancer; `gateway.amqp.tls.secretName` serves AMQPS on the node itself, on `5671`. Every key is in [the configuration](doc/en-US/22-configuration.md#amqp-0-9-1-gateway) and [the chart](doc/en-US/34-helm-chart.md).

### Connect a RabbitMQ client

In every example the queue is called `orders`: that is the AMQP queue name and also the name of the Taba queue, so `taba-cli consume orders` reads the same messages. A message published to the default exchange with no properties and no headers is stored exactly as it was sent; any other keeps its properties and headers in an envelope that the AMQP clients get back intact ([how](doc/en-US/39-gateway.md#messages)).

```python
# Python (pika)
import os, pika
conn = pika.BlockingConnection(pika.URLParameters(os.environ["AMQP_URL"]))
ch = conn.channel()
ch.confirm_delivery()                                        # publisher confirms: the publish returns once the cluster stored it
ch.queue_declare(queue="orders", durable=True)
ch.basic_publish(exchange="", routing_key="orders", body=b'{"order": 9001}')
method, props, body = ch.basic_get(queue="orders")
ch.basic_ack(method.delivery_tag)

# pub/sub: a fanout exchange copies each publication to every bound queue
ch.exchange_declare(exchange="events", exchange_type="fanout")
ch.queue_declare(queue="audit", durable=True)
ch.queue_bind(queue="audit", exchange="events")
ch.basic_publish(exchange="events", routing_key="", body=b"order created")
```

```javascript
// Node.js (amqplib)
import amqp from "amqplib";
const conn = await amqp.connect(process.env.AMQP_URL);
const ch = await conn.createConfirmChannel();
await ch.assertQueue("orders", { durable: true });
ch.sendToQueue("orders", Buffer.from("hello"));
await ch.waitForConfirms();
await ch.consume("orders", (m) => { console.log(m.content.toString()); ch.ack(m); });
```

```java
// Java (com.rabbitmq:amqp-client)
ConnectionFactory factory = new ConnectionFactory();
factory.setUri(System.getenv("AMQP_URL"));
try (Connection conn = factory.newConnection(); Channel ch = conn.createChannel()) {
    ch.queueDeclare("orders", true, false, false, null);
    ch.basicPublish("", "orders", null, "hello".getBytes(StandardCharsets.UTF_8));
    GetResponse m = ch.basicGet("orders", false);
    ch.basicAck(m.getEnvelope().getDeliveryTag(), false);
}
```

```csharp
// C# (RabbitMQ.Client 7)
var factory = new ConnectionFactory { Uri = new Uri(Environment.GetEnvironmentVariable("AMQP_URL")) };
await using var conn = await factory.CreateConnectionAsync();
await using var ch = await conn.CreateChannelAsync();
await ch.QueueDeclareAsync("orders", durable: true, exclusive: false, autoDelete: false);
await ch.BasicPublishAsync("", "orders", Encoding.UTF8.GetBytes("hello"));
```

```go
// Go (github.com/rabbitmq/amqp091-go)
conn, _ := amqp.Dial(os.Getenv("AMQP_URL"))
ch, _ := conn.Channel()
ch.QueueDeclare("orders", true, false, false, false, nil)
ch.PublishWithContext(ctx, "", "orders", false, false, amqp.Publishing{Body: []byte("hello")})
```

```rust
// Rust (lapin)
let conn = Connection::connect(&std::env::var("AMQP_URL")?, ConnectionProperties::default()).await?;
let ch = conn.create_channel().await?;
ch.queue_declare("orders".into(), QueueDeclareOptions { durable: true, ..Default::default() }, FieldTable::default()).await?;
ch.basic_publish("".into(), "orders".into(), BasicPublishOptions::default(), b"hello", BasicProperties::default()).await?.await?;
```

And the same queue with no AMQP client at all, through the native API:

```bash
taba-cli consume orders --wait 5 --ack
```

Before moving a RabbitMQ that already runs, check its definitions:

```bash
rabbitmqctl export_definitions /tmp/definitions.json
docker run --rm -v /tmp/definitions.json:/definitions.json rafaelpontani/taba gateway check-amqp /definitions.json
```

## Use a Kafka client

An application written for **Kafka** can run on Taba by **changing only the connection settings**. The node has a gateway that speaks the Kafka protocol over the [stream topics](doc/en-US/53-streams.md): a Kafka topic is a Taba stream, partitioned, replicated by quorum, read by offset or by consumer groups and backed up to S3. A record produced by a Kafka client is read by a native consumer of the stream, and the other way round, because the stream keeps the batch byte for byte. The gateway is part of the node and of the image, **off by default** (`gateway.kafka.enabled`), on port `9092`, and the password is a **Taba token**:

```
bootstrap.servers=taba.example.com:9092
security.protocol=SASL_PLAINTEXT          # SASL_SSL through a balancer with TLS
sasl.mechanism=PLAIN
sasl.jaas.config=... username="any" password="<Taba token>";
```

**Advantages**
- **No code change, no new client:** `kafka-clients` 3.x and 4.x (Java), `Confluent.Kafka` (C#), `rdkafka` (Rust), `franz-go` (Go), `kafka-python` and `kafkajs` (Node.js) run the same scenarios against Taba and against Apache Kafka 3.9 and 4.1 in [the broker contract tests](connectors/gateway-contract-broker/README.md).
- **Few resources:** on one node with 4 cores and 3 GB, Taba uses **2.7 times less CPU** than Kafka for close to its throughput, **22 MB of memory at rest against 271 MB**, and a node is ready in **3 s against 19 s** ([Performance](#performance)).
- **No broker to operate:** no controllers and no partition leaders to move by command. The partitions of a stream are placed on the hash ring like any topic, and the cluster moves them when a node joins or leaves.
- **Queues and streams in one cluster:** the same tokens, the same `taba-cli`, the same metrics and the same S3 backup for both.
- **Kafka Connect and Schema Registry:** a Connect cluster in distributed mode and the Confluent Schema Registry run with Taba as their only Kafka ([how it is checked](doc/en-US/39-gateway.md#kafka-connect-schema-registry-and-kafka-streams)).

**Limitations** (all of them in [doc 39](doc/en-US/39-gateway.md#differences-from-kafka))
- **Transactions:** the idempotent and the transactional producer work, and a consumer with `isolation.level=read_committed` sees only what was committed ([doc 39](doc/en-US/39-gateway.md#kafka-transactions)).
- A compressed batch (gzip, snappy, lz4, zstd) is accepted and stored uncompressed.
- **One broker in the metadata:** every node advertises the address of the load balancer (`gateway.kafka.advertised-address`), and any node serves any partition.
- **The assignment of a consumer group is Taba's** (partition `p` to member `p % n`): the client's assignor does not choose. The groups of Connect and of the schema registries are led by their member, as in Kafka.
- `DescribeCluster`, `DeleteRecords` and the ACL and quota APIs are not served; `kafka-consumer-groups.sh` lists and describes the groups, and a topic's configurations are six fields of the stream. A topic is created automatically only with `gateway.kafka.auto-create-topics`.
- Only a stream is a Kafka topic: the queues and the distributors are not seen through this port.

### Run it with Kafka

With the [Docker Compose cluster](#try-it-in-a-minute) the gateway is **already on**, on `localhost:9092` (HAProxy in front of the three nodes), with the root token as the password. It is only for trying Taba:

```bash
docker compose up -d
export TOKEN=$(docker compose run --rm --entrypoint cat taba-cli /secrets/root-token)   # Git Bash: prefix MSYS_NO_PATHCONV=1
docker compose run --rm taba-cli topic create orders --type stream --partitions 3
```

Or one node for development (no authentication, so no SASL settings; it must never face a network):

```bash
docker run -d --name taba-dev -p 8080:8080 -p 9092:9092 \
  -e TABA_REPLICATION_FACTOR=1 -e TABA_GATEWAY_KAFKA_ENABLED=true -e TABA_GATEWAY_KAFKA_ADVERTISED_ADDRESS=localhost:9092 \
  rafaelpontani/taba
```

With the [Helm chart](#run-it-on-kubernetes-helm), `--set gateway.kafka.enabled=true` opens the port on the pods and creates the Service `<release>-kafka`, which the nodes advertise; `gateway.kafka.advertisedAddress` gives the external address of a `LoadBalancer` instead. Every key is in [the configuration](doc/en-US/22-configuration.md) and [the chart](doc/en-US/34-helm-chart.md).

### Connect a Kafka client

In every example the topic is called `orders`: that is the Kafka topic and also the name of the Taba stream, created above.

```python
# Python (confluent-kafka)
import os
from confluent_kafka import Consumer, Producer

conf = {"bootstrap.servers": "localhost:9092", "security.protocol": "SASL_PLAINTEXT",
        "sasl.mechanism": "PLAIN", "sasl.username": "taba", "sasl.password": os.environ["TOKEN"]}
producer = Producer(conf)
producer.produce("orders", key=b"customer-42", value=b'{"order": 9001}')
producer.flush()

consumer = Consumer({**conf, "group.id": "billing", "auto.offset.reset": "earliest"})
consumer.subscribe(["orders"])
record = consumer.poll(10)
print(record.value())
consumer.close()                                             # commits the offset of the group
```

```java
// Java (org.apache.kafka:kafka-clients)
Properties props = new Properties();
props.put("bootstrap.servers", "localhost:9092");
props.put("security.protocol", "SASL_PLAINTEXT");
props.put("sasl.mechanism", "PLAIN");
props.put("sasl.jaas.config", "org.apache.kafka.common.security.plain.PlainLoginModule required username=\"taba\" password=\"" + System.getenv("TOKEN") + "\";");
try (Producer<String, String> producer = new KafkaProducer<>(props, new StringSerializer(), new StringSerializer())) {
    producer.send(new ProducerRecord<>("orders", "customer-42", "hello")).get();
}
```

```javascript
// Node.js (kafkajs)
import { Kafka } from "kafkajs";
const kafka = new Kafka({ brokers: ["localhost:9092"], sasl: { mechanism: "plain", username: "taba", password: process.env.TOKEN } });
const producer = kafka.producer();
await producer.connect();
await producer.send({ topic: "orders", messages: [{ key: "customer-42", value: "hello" }] });
```

And the same records with no Kafka client at all, through the native API (reading a partition moves no offset):

```bash
taba-cli consume orders --partition 0 --from earliest
```

## How it works inside

**Taba** comes from **T**opics, **A**synchronous, **B**alanced and **A**utonomous (in Portuguese: **T**ópicos **A**ssíncronos **B**alanceados e **A**utogeridos). In Tupi, *taba* is the **village**: each node is a hut, the cluster is the village, and messages move between them without you having to take care of it.

![C4 level 0: Taba context](doc/diagrams/img/en-US/c4-level0-context.svg)

| Letter | Promise | How Taba delivers |
|---|---|---|
| **T**opics | A lean API, with queue (single delivery) and prefix-based distribution in one place. | You send to a topic with HTTP verbs and choose the type: Queue Topic or Distributor Topic. |
| **A**synchronous | The producer sends and moves on. | A write is confirmed in memory by a configurable number of nodes; the disk only comes in on overflow. |
| **B**alanced | No node carries everything alone. | A consistent-hash ring splits topics into blocks and replicates them across several nodes. |
| **A**utonomous | No coordinator and no manual operation. | Nodes discover each other, monitor each other and vote out whoever fails. When the node returns, it is re-admitted. |

![Hash ring: blocks and roles](doc/diagrams/img/en-US/ring-hash.svg)

*The hash ring splits the work among the nodes.*

![Spread, redundant topic](doc/diagrams/img/en-US/spread-topic.svg)

*A topic spread across the cluster and replicated: if a node goes down, the village stays up.*

## Official packages

Every Taba version is published by the [release workflow](doc/en-US/27-ci-cd.md#publishing-and-metadata) of this repository, with the same version number everywhere; these are the only official names. A release candidate (`-rc.N`) is published as a pre-release, which the package managers only install when asked.

| What | Package | Where | Install |
|---|---|---|---|
| Server (image) | `rafaelpontani/taba` | [Docker Hub](https://hub.docker.com/r/rafaelpontani/taba), GHCR (`ghcr.io/rafaelpontani/taba`) | `docker pull rafaelpontani/taba` |
| `taba-cli` (image) | `rafaelpontani/taba-cli` | [Docker Hub](https://hub.docker.com/r/rafaelpontani/taba-cli), GHCR (`ghcr.io/rafaelpontani/taba-cli`) | `docker pull rafaelpontani/taba-cli` |
| `taba-cli` (binary) | `taba-cli` | [crates.io](https://crates.io/crates/taba-cli), [GitHub Releases](https://github.com/rafaelpontani/taba/releases) | `cargo install taba-cli` |
| Helm chart | `taba` | GHCR (`oci://ghcr.io/rafaelpontani/charts/taba`) | `helm install taba oci://ghcr.io/rafaelpontani/charts/taba` |
| Rust connector | `taba-client` | [crates.io](https://crates.io/crates/taba-client) | `cargo add taba-client` |
| C# connector | `Taba.Client`, `Taba.Client.Abstractions`, `Taba.Client.Extensions.DependencyInjection` | [nuget.org](https://www.nuget.org/packages/Taba.Client) | `dotnet add package Taba.Client` |
| Node.js connector | `taba-client` | [npm](https://www.npmjs.com/package/taba-client) | `npm install taba-client` |
| Python connector | `taba-client` (import `taba`) | [PyPI](https://pypi.org/project/taba-client/) | `pip install taba-client` |
| Ruby connector | `taba-client` (require `taba`) | [RubyGems](https://rubygems.org/gems/taba-client) | `gem install taba-client` |
| Go connector | `github.com/rafaelpontani/taba/connectors/go` | [Go module proxy](https://pkg.go.dev/github.com/rafaelpontani/taba/connectors/go) | `go get github.com/rafaelpontani/taba/connectors/go` |
| Java connector | `io.github.rafaelpontani:taba-client` | [Maven Central](https://central.sonatype.com/artifact/io.github.rafaelpontani/taba-client) | Maven/Gradle dependency `io.github.rafaelpontani:taba-client` ([README](connectors/java/README.md)) |
| PHP connector | `taba/client` | Not on Packagist yet: the package is attached to each [Release](https://github.com/rafaelpontani/taba/releases) | [README](connectors/php/README.md) |
| OpenMessaging Benchmark driver | `omb-driver-taba-<version>-all.jar` | [GitHub Releases](https://github.com/rafaelpontani/taba/releases) (not on Maven Central: the OMB `driver-api` is not there) | copy to the `lib/` of the OMB ([README](connectors/omb/README.md)) |
| Terraform / OpenTofu provider | `rafaelpontani/taba` | [Terraform Registry](https://registry.terraform.io/providers/rafaelpontani/taba), [OpenTofu Registry](https://search.opentofu.org/provider/rafaelpontani/taba) | `source = "rafaelpontani/taba"` |
| Pulumi provider | `pulumi-taba` (npm and PyPI), `Taba.Pulumi` (.NET), `github.com/rafaelpontani/pulumi-taba/sdk` (Go) | [npm](https://www.npmjs.com/package/pulumi-taba), [PyPI](https://pypi.org/project/pulumi-taba/), [nuget.org](https://www.nuget.org/packages/Taba.Pulumi), [Go module proxy](https://pkg.go.dev/github.com/rafaelpontani/pulumi-taba/sdk) | `npm install pulumi-taba` ([README](connectors/pulumi/README.md)) |

Each [GitHub Release](https://github.com/rafaelpontani/taba/releases) also carries the binaries and the files of every package, with their checksums and provenance ([Verifying a release](#verifying-a-release)).

## Verifying a release

Every version is built and published only by the [release workflow](.github/workflows/release.yml), from the commit of its tag, after every test passes. Each artifact can be checked independently, with no trust in this repository's word:

| Artifact | Where | Proof |
|---|---|---|
| Images `taba` and `taba-cli` | Docker Hub (`rafaelpontani/…`) and GHCR (`ghcr.io/rafaelpontani/…`) | SLSA provenance, SBOM, cosign signature; label `org.opencontainers.image.revision` = commit |
| Binaries, NuGet packages, chart | [GitHub Releases](https://github.com/rafaelpontani/taba/releases) (immutable) | `SHA256SUMS` and an attestation for each file |
| Crates `taba-client`, `taba-cli` | crates.io | Trusted Publishing from the workflow; `.cargo_vcs_info.json` with the commit |
| Packages `Taba.Client*` | nuget.org | Trusted Publishing; `<repository commit>` and the Release link in the `.nuspec`; SourceLink |
| Helm chart | `oci://ghcr.io/rafaelpontani/charts/taba` | cosign signature and attestation; `appVersion` = the version |

```bash
# images (any tag: 0.1.0, 0.1, 0, latest... all point to the same digest)
gh attestation verify oci://ghcr.io/rafaelpontani/taba:latest -R rafaelpontani/taba
cosign verify ghcr.io/rafaelpontani/taba:latest \
  --certificate-identity-regexp '^https://github.com/rafaelpontani/taba/.github/workflows/release.yml@refs/heads/(main|release)$' \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com

# files of a Release
VERSION=0.1.1
gh release download "v$VERSION" -R rafaelpontani/taba && sha256sum -c SHA256SUMS
gh attestation verify "taba-$VERSION-x86_64-unknown-linux-musl" -R rafaelpontani/taba

# the commit inside the binary
docker run --rm rafaelpontani/taba:latest --version     # taba 0.1.1 (commit <sha>)
```

Versions: `main` publishes finals (`v0.1.0`) and `release` publishes candidates (`v0.1.0-rc.N`). The floating tags (`v0.1`, `v0`, `latest`, `0.1-rc`, `rc`...) only move to the highest version of their line. The full flow is in [CI/CD and releases](doc/en-US/27-ci-cd.md); to report a vulnerability, see [SECURITY.md](SECURITY.md).

## Documentation

The documentation is published at **[rafaelpontani.github.io/taba](https://rafaelpontani.github.io/taba/)**, built from `doc/` on every change to `main` ([site/](site/README.md)). It lives in [doc/](doc/README.md), one folder per language: start at [doc/en-US/README.md](doc/en-US/README.md) for English (AI-friendly summaries are in [llms.txt](llms.txt) and [doc/en-US/llms.txt](doc/en-US/llms.txt)) or at [doc/pt-BR/README.md](doc/pt-BR/README.md) for Brazilian Portuguese. Both folders have the same content and every change goes to all of them. Other languages will be added as sibling folders. The code, identifiers, routes, configuration keys and error codes are in English.

## License

- **Server** (`crates/`, the `taba` image, the Helm chart and the rest of the repository): [GNU AGPLv3](LICENSE).
- **Connectors** (`connectors/`: `taba-client`, `taba-cli` and the `Taba.Client*` packages): [Apache-2.0](connectors/LICENSE).

Contributions are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md). A pull request is merged after its author signs the [CLA](CLA.md), once.
