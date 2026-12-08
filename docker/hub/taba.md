# Taba: queues, FIFO, pub/sub and Kafka-style streams in one cluster

**Taba** is a self-hosted, horizontally scalable messaging cluster written in Rust. One HTTP API serves four kinds of topic:

- **queues**, like Amazon SQS;
- **FIFO queues**, with order per group and deduplication;
- **pub/sub** distributors, like Amazon SNS;
- **streams**: partitioned, replicated logs read by offset, with consumer groups, in the style of Kafka.

All of it ships in this one image, with no external dependencies: no coordinator, no database, no separate broker.

**Bring the code you already have.** Applications written for the **AWS SDK (SQS and SNS)**, for a **RabbitMQ client (AMQP 0-9-1, stream queues included)** or for a **Kafka client** connect through gateways inside the node. Only the address and the connection settings change, not the code.

- **Cluster:** three or more identical nodes, with no coordinator and no single point of failure. A failed node is voted out, and it rejoins by itself when it recovers.
- **Scaling, in both directions:** a new node takes its share of the topics. A node that leaves drains first, with no downtime.
- **Durability:** every message is confirmed by a quorum of nodes and kept in memory. An optional continuous backup goes to S3 (AWS, SeaweedFS, MinIO, Ceph).
- **Operation:** a Helm chart, Prometheus and OpenTelemetry metrics, and [`taba-cli`](https://hub.docker.com/r/rafaelpontani/taba-cli). `taba-cli` is a command line with a full-screen terminal UI, where streams are browsed like in a Kafka UI, with the lag of each consumer group.

## Try it on one node

This is for development only. A one-node cluster has **no authentication**, so it must never face a network.

```bash
docker run -d --name taba-dev -p 8080:8080 -e TABA_REPLICATION_FACTOR=1 rafaelpontani/taba
```

To turn on the gateways, add their ports and settings:

| Clients | Ports | Settings |
|---|---|---|
| SQS and SNS | `-p 9324:9324` | `-e TABA_GATEWAY_SQS_ENABLED=true -e TABA_GATEWAY_SNS_ENABLED=true` |
| RabbitMQ (AMQP 0-9-1) | `-p 5672:5672` | `-e TABA_GATEWAY_AMQP_ENABLED=true` |
| Kafka | `-p 9092:9092` | `-e TABA_GATEWAY_KAFKA_ENABLED=true -e TABA_GATEWAY_KAFKA_ADVERTISED_ADDRESS=localhost:9092` |

For a three-node cluster, use the Docker Compose file of the repository. With `docker compose up -d` it starts three nodes behind HAProxy, with the S3 backup and every gateway on. On Kubernetes, use the Helm chart at `oci://ghcr.io/rafaelpontani/charts/taba`.

## Tags

- `X.Y.Z`: a final version.
- `X.Y`, `X` and `latest`: they follow the latest final.
- `X.Y.Z-rc.N`: a release candidate.

Every image is built for `linux/amd64` and `linux/arm64`, signed with cosign (keyless) and carries SLSA provenance and an SBOM.

## Links

- Documentation: https://rafaelpontani.github.io/taba/
- Source, README and quick start: https://github.com/rafaelpontani/taba
- Streams: https://github.com/rafaelpontani/taba/blob/main/doc/en-US/53-streams.md
- Gateways (SQS, SNS, AMQP 0-9-1, Kafka): https://github.com/rafaelpontani/taba/blob/main/doc/en-US/39-gateway.md
- Limits: https://github.com/rafaelpontani/taba/blob/main/README.md#limits

The server is under AGPLv3 and the connectors under Apache-2.0.
