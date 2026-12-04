---
title: Install on Kubernetes
summary: Run a Taba cluster on Kubernetes with the Helm chart - prerequisites, install, reach the API, get the root token and an admin token, check the cluster, upgrade and uninstall.
type: guide
status: stable
verified-on: 2026-12-03 @ a5d95b8
sources: [deploy/helm/taba/Chart.yaml, deploy/helm/taba/values.yaml, deploy/helm/tests/run.sh, README.md]
---

# Install on Kubernetes

The Helm chart starts a cluster of three nodes (a `StatefulSet`) with everything a cluster needs: the certificate between the nodes and the root token (generated once, as a `Secret`), the Services, the probes and the disruption budget. This page is the short path; every value is in [34-helm-chart.md](34-helm-chart.md), and the operating modes, each with its test, in [35-helm-use-cases.md](35-helm-use-cases.md).

## Prerequisites

- Kubernetes **1.27** or later and `helm` 3.
- A default `StorageClass` (each node has its own volume), or no disk at all with the S3 backup (below).
- Optional, only for the feature that needs it: an Ingress controller, KEDA, the Prometheus Operator.

## Install

```bash
helm install taba oci://ghcr.io/rafaelpontani/charts/taba -n taba --create-namespace
kubectl -n taba get pods -w          # a node is "ready" after it joins the cluster and synchronizes
helm test taba -n taba               # /health/ready of a node and /metrics through the operations Service
```

Each Taba release publishes the chart with the same version (`--version 0.3.24`, for example); without `--version` Helm takes the latest final one. From a clone of the repository: `helm install taba deploy/helm/taba -n taba --create-namespace`.

## Reach the API

The `taba` Service is the **client API** (port 8080). From your machine, for a first look:

```bash
kubectl -n taba port-forward svc/taba 8080:8080     # the API at http://localhost:8080
```

For applications outside the cluster, turn on the Ingress (`ingress.enabled`, [34-helm-chart.md](34-helm-chart.md#service-and-ingress)). The operations port (9090) has no authentication and must not leave the cluster.

## Tokens

With the chart, authentication is **on**. The root token is in the `taba-secrets` Secret; use it once to create an `admin` token, and keep it in a vault:

```bash
ROOT=$(kubectl -n taba get secret taba-secrets -o jsonpath='{.data.root-token}' | base64 -d | tr -d '\n')

kubectl -n taba run taba-cli --rm -i --restart=Never --image=rafaelpontani/taba-cli:latest \
  --env TABA_CLI_URL=http://taba:8080 --env TABA_CLI_TOKEN="$ROOT" \
  -- token create --name ci-admin --permission admin --token-only
```

The secret of a new token is shown only once. Applications get narrower tokens (`--permission publish,consume --prefix orders-`); the permissions are in [14-security.md](14-security.md).

## Check the cluster

```bash
kubectl -n taba run taba-cli --rm -i --restart=Never --image=rafaelpontani/taba-cli:latest \
  --env TABA_CLI_URL=http://taba:8080 --env TABA_CLI_TOKEN="$ROOT" -- cluster status -o table
```

Healthy is three active nodes and no conditions (`worstCondition: ok`). What each condition means and what to do: [23-operations.md](23-operations.md#what-each-condition-means-and-what-to-do).

## Common setups

All optional, in a values file or with `--set`:

| You want | Values | More |
|---|---|---|
| One node for development | `config.replication.factor=1` | [35](35-helm-use-cases.md) |
| No permanent disk, the S3 backup instead | `persistence.enabled=false` and `backup.s3.*` | [34](34-helm-chart.md#no-permanent-disk), [33](33-s3-backup.md) |
| An S3 for tests inside the cluster | `seaweedfs.enabled=true` | [34](34-helm-chart.md#s3-backup-doc-33) |
| Metrics | `collector.type=prometheus`, `servicemonitor` or `telegraf`; or `otel.endpoint` | [34](34-helm-chart.md#metrics-collector-collectortype), [13](13-observability.md) |
| SQS/SNS or AMQP applications | `gateway.sqs.enabled`, `gateway.amqp.enabled` | [39](39-gateway.md) |
| Autoscaling | `autoscaling.enabled=true` (needs KEDA) | [44-scale.md](44-scale.md) |
| Any node setting | under `config` (`config.message.max-bytes`...) | [45-configure.md](45-configure.md) |

## Upgrade and uninstall

```bash
helm upgrade taba oci://ghcr.io/rafaelpontani/charts/taba -n taba --reuse-values --version <new>
helm uninstall taba -n taba          # keeps the taba-secrets Secret and the volumes
```

The upgrade replaces the nodes one at a time and drains each one before it stops, so no confirmed message is lost ([44-scale.md](44-scale.md#upgrade-without-downtime)). To delete everything, data and secrets included: `kubectl -n taba delete secret taba-secrets` and `kubectl -n taba delete pvc -l app.kubernetes.io/instance=taba` after the uninstall.

## Sources and evidence

- The chart (`deploy/helm/taba/`): `Chart.yaml`, `values.yaml` and the templates; what it creates and every value: [34-helm-chart.md](34-helm-chart.md).
- `deploy/helm/tests/run.sh` installs the chart on a kind cluster, one script per use case ([35-helm-use-cases.md](35-helm-use-cases.md)); the commands of this page are the ones of the README's "Run it on Kubernetes".
