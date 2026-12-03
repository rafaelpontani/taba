---
title: Scale
summary: How many nodes to run, how to add and remove nodes without losing messages (drain), autoscaling with KEDA, upgrading without downtime and what to watch while the cluster changes - with Docker Compose and on Kubernetes.
type: guide
status: stable
verified-on: 2026-12-03 @ a5d95b8
sources: [crates/taba-node/src/cluster, deploy/helm/taba/templates/scaledobject.yaml, docker/cluster.sh]
---

# Scale

Every node is equal and the cluster rebalances by itself: adding capacity is starting another node, and removing it is asking a node to leave. This page is the operator's path; why it works is in [07-cluster.md](07-cluster.md) and [06-ring-and-replication.md](06-ring-and-replication.md).

## How many nodes

| Environment | Nodes | Why |
|---|---|---|
| Development | **1** (`replication.factor=1`) | No copies, no cost ([42-install-local.md](42-install-local.md)) |
| Production | **3 or more** | A vote with one node down still has 2 voters; with 2 nodes, losing one stops the cluster |

With `replication.factor=3` and 3 nodes, **every node keeps a copy of every message**: the memory of each node must hold the topics (or use `memory.limit` to go to disk, [22-configuration.md](22-configuration.md#storage-and-memory)). From the fourth node on, each one holds only its share of the blocks, so more nodes means more room and more throughput.

## Add a node

Start another node with the **same image, the same secrets and the same `cluster.entry-address`**, without `cluster.first-node`. It finds the cluster, joins it, receives the blocks it now owns and only then answers `/health/ready`. Joins happen one at a time.

```bash
docker compose up -d --scale taba=3                 # Compose: a fourth node (taba-0 plus 3 replicas)
kubectl -n taba scale statefulset taba --replicas=4  # Kubernetes (or replicaCount in the values)
```

## Remove a node: drain

Never take a node away by force on purpose. A node that **drains** hands what it holds to the others, leaves the member table and only then stops, so nothing confirmed is lost.

- **Stopping the process with `SIGTERM` drains it** (`docker stop`, `kubectl delete pod`, scaling the StatefulSet down). The stop deadline must be longer than `drain.timeout` (25 s): the repository's Compose uses 40 s, and the chart refuses a `terminationGracePeriodSeconds` that is too short.
- **By hand**, keeping the process up:

```bash
taba-cli node list                          # the ids
taba-cli drain start --node <id>            # draining → drained
taba-cli drain status --node <id>           # pendingMessages falls to 0
```

Remove **one node at a time** and wait for the cluster to be healthy before the next one. Losing two nodes in quick succession can leave the cluster without a quorum ([23-operations.md](23-operations.md#stuck-cluster-quorum-lost)). Do not go below 3 nodes in production.

## Autoscaling on Kubernetes (KEDA)

The chart can scale by the disk usage and by the requests per node. It needs KEDA and a Prometheus that sees the nodes:

```yaml
autoscaling:
  enabled: true
  minReplicas: 3          # never below max(3, replication.factor): the chart refuses
  maxReplicas: 6
  prometheus: { serverAddress: http://prometheus.monitoring:9090 }
  disk:     { enabled: true, threshold: 70 }     # % of the fullest volume
  requests: { enabled: true, perNodeRps: 500 }   # requests per second per node
```

It adds or removes **one node at a time** (a node every 5 minutes up, every 10 down), always removes the highest ordinal (never the first node), drains it before it stops, and does nothing while the cluster has no quorum. The details and the tests: [34-helm-chart.md](34-helm-chart.md#autoscaling-with-keda).

## Upgrade without downtime

Start the new version beside the old one: the nodes of the new version **drain the old ones, one at a time**, as soon as at least 3 nodes stay active.

- **Kubernetes:** `helm upgrade` with the new `--version` (or `image.tag`); the rollout replaces one pod at a time.
- **Compose:** start nodes of the new image (`TABA_VERSION=<new> docker compose up -d`); the old ones are drained and leave.

A version that breaks this path says so in its release notes and in [23-operations.md](23-operations.md#upgrade-the-version-rolling).

## What to watch while the cluster changes

```bash
taba-cli cluster status -o table    # active nodes, membersVersion, conditions
```

| You see | It means |
|---|---|
| `syncing` on a new node, `syncingBlocks` above 0 | It is receiving its blocks; it becomes ready by itself |
| `under-replicated` for a while after a node leaves | Some messages have fewer copies until the blocks move; it clears by itself |
| `upgrade-stalled` | A node did not finish draining: cancel its drain or stop it ([23-operations.md](23-operations.md#upgrade-the-version-rolling)) |
| `quorum-lost` | Too many nodes left at once: [23-operations.md](23-operations.md#stuck-cluster-quorum-lost) |

The metrics of the cluster (`taba_cluster_*`) and of each node are in [13-observability.md](13-observability.md).

## Sources and evidence

- Joining, draining and the member table: `crates/taba-node/src/cluster`; the design in [07-cluster.md](07-cluster.md) (sections 2 and 7) and the runbook in [23-operations.md](23-operations.md#scale).
- Autoscaling: the chart's `ScaledObject` template and its tests in [35-helm-use-cases.md](35-helm-use-cases.md#uc-12).
- `docker/cluster.sh` stops, kills and starts nodes of the repository's Compose; `docker/validate.sh` drains and kills nodes with no message lost.
