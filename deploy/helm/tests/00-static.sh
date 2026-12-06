#!/usr/bin/env bash
# Static tests of the chart: lint, rendering of each ci/*.yaml, assertions on the manifests and negative
# cases (invalid values the chart must refuse). No cluster needed; without a local `helm` it uses the
# alpine/helm image through Docker.
UC=00-static
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

command -v helm >/dev/null 2>&1 || command -v docker >/dev/null 2>&1 || { skip "$UC" "needs helm or docker"; exit 77; }

CH=$(chart_path)
render() { helm_static template t "$CH" "$@"; }
render_ci() { local f=$1; shift; render -f "$(ci_path "$f")" "$@"; }
has()  { grep -Eq -- "$1"; }
hasnt() { ! grep -Eq -- "$1"; }

# --- lint and rendering ---------------------------------------------------------------------------
check "chart lint" helm_static lint "$CH"
for f in "$CI"/*.yaml; do
  b=$(basename "$f")
  extra=()
  [ "$b" = uc-12-autoscaling-keda.yaml ] && extra=(--api-versions keda.sh/v1alpha1)
  check "renders ci/$b" render_ci "$b" "${extra[@]}"
done

# --- UC-01: default -----------------------------------------------------------------------------
DEF=$(render_ci uc-01-minimo.yaml)
check "UC-01 StatefulSet with 3 replicas"       has 'replicas: 3' <<<"$DEF"
check "UC-01 grace period covers the drain"     has 'terminationGracePeriodSeconds: 120' <<<"$DEF"
check "UC-01 probes on the operations port"     has 'path: /health/ready' <<<"$DEF"
check "UC-01 headless Service publishes not-ready" has 'publishNotReadyAddresses: true' <<<"$DEF"
check "UC-01 pod IP given as advertise-address" has "TABA_CLUSTER_ADVERTISE_ADDRESSES" <<<"$DEF"
check "UC-01 -entry Service only with ready pods" test "$(awk '/name: t-taba-entry/{f=1} f&&/^---/{exit} f' <<<"$DEF" | grep -c publishNotReady)" = 0
check "UC-01 pod IP given as advertise-address" has 'TABA_CLUSTER_ADVERTISE_ADDRESSES' <<<"$DEF"
check "UC-01 entry-address points to the -entry Service (ready only)" has 'entry-address: t-taba-entry\.default\.svc\.cluster\.local:8081' <<<"$DEF"
check "UC-01 PDB maxUnavailable 1"              has 'kind: PodDisruptionBudget' <<<"$DEF"
check "UC-01 pre-install secrets Job"           has 'helm.sh/hook": pre-install,pre-upgrade|helm.sh/hook: pre-install,pre-upgrade' <<<"$DEF"
check "UC-01 no Service link variables (TABA_*)" has 'enableServiceLinks: false' <<<"$DEF"
check "UC-01 no Ingress by default"             hasnt 'kind: Ingress' <<<"$DEF"
check "UC-01 no backup by default"              hasnt 'TABA_BACKUP_S3|bucket:' <<<"$DEF"
check "UC-01 first node only on ordinal 0"      has 'HOSTNAME##\*-.*= "0"' <<<"$DEF"

# --- SQS and SNS gateway (doc 39): one port, each protocol turns on by itself ---------------------
GW=$(render_ci gateway-sqs.yaml)
check "gateway: gateway port in the container"   has 'name: gateway, containerPort: 9324' <<<"$GW"
check "gateway: node port"                       has 'TABA_GATEWAY_AWS_PORT, value: "9324"' <<<"$GW"
check "gateway: node variables"                  has 'TABA_GATEWAY_SQS_ENABLED' <<<"$GW"
check "gateway: public URL passed on"            has 'TABA_GATEWAY_SQS_PUBLIC_URL, value: "http://queues.example.com:9324"' <<<"$GW"
check "gateway: key file mounted from the Secret" has 'secretName: taba-aws-keys' <<<"$GW"
check "gateway: -gateway Service"                has 'name: t-taba-gateway' <<<"$GW"
check "gateway: NetworkPolicy opens the port"    has 'port: 9324, protocol: TCP' <<<"$GW"
check "gateway off by default: no port"          hasnt 'name: gateway|TABA_GATEWAY' <<<"$DEF"
check "gateway sqs on: no SNS"                   hasnt 'TABA_GATEWAY_SNS' <<<"$GW"

SNS=$(render_ci gateway-sns.yaml)
check "gateway sns: gateway port in the container" has 'name: gateway, containerPort: 9324' <<<"$SNS"
check "gateway sns: node variables"              has 'TABA_GATEWAY_SNS_ENABLED' <<<"$SNS"
check "gateway sns: key file mounted from the Secret" has 'secretName: taba-aws-keys' <<<"$SNS"
check "gateway sns: key file on the node"        has 'TABA_GATEWAY_AWS_CREDENTIALS_FILE' <<<"$SNS"
check "gateway sns: -gateway Service"            has 'name: t-taba-gateway' <<<"$SNS"
check "gateway sns: NetworkPolicy opens the port" has 'port: 9324, protocol: TCP' <<<"$SNS"
check "gateway sns on: no SQS"                   hasnt 'TABA_GATEWAY_SQS' <<<"$SNS"

# --- AMQP 0-9-1 gateway (doc 39): its own Service, on the same pods ---------------------------------
AMQP=$(render_ci gateway-amqp.yaml)
check "amqp: port in the container"              has 'name: amqp, containerPort: 5672' <<<"$AMQP"
check "amqp: TLS port with the Secret"           has 'name: amqps, containerPort: 5671' <<<"$AMQP"
check "amqp: node variables"                     has 'TABA_GATEWAY_AMQP_ENABLED, value: "true"' <<<"$AMQP"
check "amqp: TLS files on the node"              has 'TABA_GATEWAY_AMQP_TLS_CERT_FILE, value: /etc/taba/amqp-tls/tls.crt' <<<"$AMQP"
check "amqp: TLS Secret mounted"                 has 'secretName: taba-amqp-tls' <<<"$AMQP"
check "amqp: -amqp Service"                      has 'name: t-taba-amqp' <<<"$AMQP"
check "amqp: Service type of its own"            has 'type: LoadBalancer' <<<"$AMQP"
check "amqp: source ranges of its own"           has '10.0.0.0/8' <<<"$AMQP"
check "amqp: NetworkPolicy opens the port"       has 'port: 5672, protocol: TCP' <<<"$AMQP"
check "amqp: no AWS gateway"                     hasnt 'TABA_GATEWAY_AWS|t-taba-gateway' <<<"$AMQP"
check "amqp off by default"                      hasnt 'TABA_GATEWAY_AMQP|name: amqp' <<<"$DEF"

# --- Kafka gateway (doc 39): its own Service, on the same pods, advertised as the one broker -------------
KAFKA=$(render_ci gateway-kafka.yaml)
check "kafka: port in the container"             has 'name: kafka, containerPort: 9092' <<<"$KAFKA"
check "kafka: TLS port with the Secret"          has 'name: kafkas, containerPort: 9093' <<<"$KAFKA"
check "kafka: node variables"                    has 'TABA_GATEWAY_KAFKA_ENABLED, value: "true"' <<<"$KAFKA"
check "kafka: advertises its Service"            has 'TABA_GATEWAY_KAFKA_ADVERTISED_ADDRESS, value: "t-taba-kafka.default.svc:9092"' <<<"$KAFKA"
check "kafka: TLS advertises the given address"  has 'TABA_GATEWAY_KAFKA_TLS_ADVERTISED_ADDRESS, value: "kafka.example.com:9093"' <<<"$KAFKA"
check "kafka: TLS files on the node"             has 'TABA_GATEWAY_KAFKA_TLS_CERT_FILE, value: /etc/taba/kafka-tls/tls.crt' <<<"$KAFKA"
check "kafka: TLS Secret mounted"                has 'secretName: taba-kafka-tls' <<<"$KAFKA"
check "kafka: -kafka Service"                    has 'name: t-taba-kafka' <<<"$KAFKA"
check "kafka: Service type of its own"           has 'type: LoadBalancer' <<<"$KAFKA"
check "kafka: NetworkPolicy opens the port"      has 'port: 9092, protocol: TCP' <<<"$KAFKA"
check "kafka off by default"                     hasnt 'TABA_GATEWAY_KAFKA|name: kafka' <<<"$DEF"

# --- UC-02: development -------------------------------------------------------------------------
DEV=$(render_ci uc-02-desenvolvimento.yaml)
check "UC-02 1 replica"                         has 'replicas: 1' <<<"$DEV"
check "UC-02 no cluster port"                   hasnt 'name: cluster' <<<"$DEV"
check "UC-02 no mounted Secret and no init Job" hasnt 'secretName:|-init' <<<"$DEV"

# --- UC-03: existing secrets --------------------------------------------------------------------
EX=$(render_ci uc-03-segredos-existentes.yaml)
check "UC-03 uses the given Secret"             has 'secretName: taba-meus-segredos' <<<"$EX"
check "UC-03 does not generate secrets"         hasnt 'kind: Job' <<<"$EX"

# --- UC-04: ingress -----------------------------------------------------------------------------
ING=$(render_ci uc-04-ingress.yaml)
check "UC-04 Ingress rendered"                  has 'kind: Ingress' <<<"$ING"
check "UC-04 className"                         has 'ingressClassName: nginx' <<<"$ING"
check "UC-04 annotations"                       has 'proxy-body-size: 6m' <<<"$ING"
check "UC-04 TLS"                               has 'secretName: taba-tls' <<<"$ING"
ING_ONLY=$(awk '/^kind: Ingress/{f=1} f&&/^---/{exit} f' <<<"$ING")
check "UC-04 only the api port as backend"      has 'name: api' <<<"$ING_ONLY"
check "UC-04 never 8081/9090 in the Ingress"    hasnt '8081|9090|name: (cluster|ops)' <<<"$ING_ONLY"
check "UC-04 no className when empty"           hasnt 'ingressClassName' < <(render --set ingress.enabled=true)

# --- UC-05: embedded SeaweedFS ------------------------------------------------------------------
MIN=$(render_ci uc-05-backup-seaweedfs.yaml)
check "UC-05 SeaweedFS StatefulSet"             has 'name: t-taba-seaweedfs' <<<"$MIN"
check "UC-05 Job creates the bucket"            has 's3.bucket.create -name taba' <<<"$MIN"
check "UC-05 bucket and endpoint in the config" has 'endpoint: http://t-taba-seaweedfs\.default\.svc\.cluster\.local:8333' <<<"$MIN"
check "UC-05 credentials by Secret, not in the config" has 'TABA_BACKUP_S3_SECRET_KEY' <<<"$MIN"
check "UC-05 backup tuning goes to the config"  has 'dead-after: 15s' <<<"$MIN"
check "UC-05 bucket only created if it does not exist" has 's3.bucket.list' <<<"$MIN"

# --- UC-06: external S3 -------------------------------------------------------------------------
S3=$(render_ci uc-06-s3-externo.yaml)
check "UC-06 bucket/endpoint/prefix in the config" has 'prefix: cluster-a' <<<"$S3"
check "UC-06 keys become a Secret"              has 'secretKey: "taba-s3-secret"' <<<"$S3"
CM=$(awk '/^kind: ConfigMap/{f=1} f&&/^---/{exit} f' <<<"$S3")
check "UC-06 keys do NOT appear in the ConfigMap" hasnt 'taba-s3-secret|access-key|secret-key' <<<"$CM"
check "UC-06 does not start SeaweedFS"          hasnt 'name: t-taba-seaweedfs' <<<"$S3"
IRSA=$(render --set backup.s3.bucket=b --set-string 'serviceAccount.annotations.eks\.amazonaws\.com/role-arn=arn:aws:iam::1:role/taba')
check "UC-06 IRSA: annotation on the ServiceAccount" has 'role-arn: arn:aws:iam::1:role/taba' <<<"$IRSA"
check "UC-06 IRSA: no keys and no Secret"       hasnt 'TABA_BACKUP_S3_ACCESS_KEY|name: t-taba-s3' <<<"$IRSA"

# --- UC-08/09/10: collectors --------------------------------------------------------------------
PRO=$(render_ci uc-08-coletor-prometheus.yaml)
check "UC-08 Prometheus Deployment"             has 'image: prom/prometheus' <<<"$PRO"
check "UC-08 pod discovery by the ops port"     has 'regex: ops' <<<"$PRO"
check "UC-08 Role for pods only"                has 'resources: \[pods\]' <<<"$PRO"
check "UC-08 pods annotated for scrape"         has 'prometheus.io/scrape: "true"' <<<"$PRO"
check "UC-08 optional remote_write"             has 'url: https://m/api/v1/push' < <(render_ci uc-08-coletor-prometheus.yaml --set 'collector.prometheus.remoteWrite[0].url=https://m/api/v1/push')
TEL=$(render_ci uc-09-coletor-telegraf.yaml)
check "UC-09 Telegraf Deployment"               has 'image: telegraf:' <<<"$TEL"
check "UC-09 prometheus input by pods"          has 'monitor_kubernetes_pods = true' <<<"$TEL"
check "UC-09 default output prometheus_client"  has 'outputs.prometheus_client' <<<"$TEL"
check "UC-09 outputs can be replaced"           has 'outputs.influxdb_v2' < <(render_ci uc-09-coletor-telegraf.yaml --set-string 'collector.telegraf.outputs=[[outputs.influxdb_v2]]')
OPR=$(render_ci uc-10-prometheus-operator.yaml --api-versions monitoring.coreos.com/v1)
check "UC-10 ServiceMonitor with the CRD present" has 'kind: ServiceMonitor' <<<"$OPR"
check "UC-10 labels of the Prometheus selector" has 'release: kube-prometheus-stack' <<<"$OPR"
check "UC-10 without the CRD it does not render" hasnt 'kind: ServiceMonitor' < <(render_ci uc-10-prometheus-operator.yaml)
check "UC-10 no prometheus.io annotations"      hasnt 'prometheus.io/scrape' <<<"$OPR"

# --- UC-11: OTLP --------------------------------------------------------------------------------
OT=$(render_ci uc-11-otlp.yaml)
check "UC-11 OTEL_EXPORTER_OTLP_ENDPOINT"       has 'OTEL_EXPORTER_OTLP_ENDPOINT, value: "http://otel-collector:4317"' <<<"$OT"
check "UC-11 interval and service name"         has 'OTEL_METRIC_EXPORT_INTERVAL' <<<"$OT"
check "UC-11 headers through a Secret when given" has 'secretKeyRef' < <(render --set otel.endpoint=http://x:4317 --set otel.headersSecret.name=hdrs)
check "UC-11 no OTEL by default"                hasnt 'OTEL_' <<<"$DEF"

# --- UC-12: KEDA autoscaling --------------------------------------------------------------------
KED=$(render_ci uc-12-autoscaling-keda.yaml)
check "UC-12 ScaledObject pointing at the StatefulSet" has 'kind: StatefulSet' <<<"$(awk '/^kind: ScaledObject/{f=1} f' <<<"$KED")"
check "UC-12 StatefulSet without spec.replicas" hasnt 'replicas: 3' <<<"$(awk '/^kind: StatefulSet/{f=1} f&&/podManagementPolicy/{exit} f' <<<"$KED")"
check "UC-12 floor 3 and ceiling"               has 'minReplicaCount: 3' <<<"$KED"
check "UC-12 scale-down of 1 pod per 60s/window 60" has 'stabilizationWindowSeconds: 60' <<<"$KED"
check "UC-12 disk trigger"                      has 'name: disk' <<<"$KED"
check "UC-12 requests trigger"                  has 'name: requests' <<<"$KED"
check "UC-12 quorum guard in the queries"       has 'taba_cluster_quorum_available' <<<"$KED"
check "UC-12 idle is 0, not an error (or vector(0))" has 'or vector.0.' <<<"$KED"
check "UC-12 disk never negative (clamp_min)"   has 'clamp_min' <<<"$KED"
check "UC-12 null query becomes an error (does not scale down)" has 'ignoreNullValues: "false"' <<<"$KED"
check "UC-12 uses the chart's Prometheus"       has 'http://t-taba-prometheus\.default\.svc\.cluster\.local:9090' <<<"$KED"
check "UC-12 pause freezes the replicas"        has 'paused-replicas: "4"' < <(render_ci uc-12-autoscaling-keda.yaml --api-versions keda.sh/v1alpha1 --set autoscaling.paused=true --set autoscaling.pausedReplicas=4)
check "UC-12 disk.source=kubelet uses kubelet_volume_stats" has 'kubelet_volume_stats_capacity_bytes' < <(render_ci uc-12-autoscaling-keda.yaml --set autoscaling.disk.source=kubelet)

# --- UC-14: advanced configuration --------------------------------------------------------------
ADV=$(render_ci uc-14-config-avancada.yaml)
check "UC-14 nested keys in the config"         has 'max-bytes: 1MB' <<<"$ADV"
check "UC-14 trusted-proxies"                   has '10\.0\.0\.0/8' <<<"$ADV"
check "UC-14 extraEnv"                          has 'TABA_API_PAGINATION_MAX_LIMIT' <<<"$ADV"
check "UC-14 a config change changes the checksum" test "$(grep -m1 checksum/config <<<"$DEF")" != "$(grep -m1 checksum/config <<<"$ADV")"

# --- UC-16: no permanent disk (emptyDir) --------------------------------------------------------
EPH=$(render_ci uc-16-sem-disco.yaml)
# taba_sts MANIFESTS → only the StatefulSet of the nodes (SeaweedFS's has another name)
taba_sts() {
  awk 'function out() { if (doc ~ /kind: StatefulSet/ && doc ~ /\n  name: t-taba\n/) printf "%s", doc; doc = "" }
       /^---/ { out(); next } { doc = doc $0 "\n" } END { out() }' <<<"$1"
}
check "UC-16 data volume is an emptyDir with sizeLimit" has 'sizeLimit: 1Gi' < <(taba_sts "$EPH")
check "UC-16 nodes without volumeClaimTemplates" hasnt 'volumeClaimTemplates' < <(taba_sts "$EPH")
check "UC-16 no PVC retention policy"           hasnt 'persistentVolumeClaimRetentionPolicy' < <(taba_sts "$EPH")
check "UC-16 storage.dir is still /var/lib/taba" has 'mountPath: /var/lib/taba' < <(taba_sts "$EPH")
check "UC-16 medium Memory passed on"           has 'medium: Memory' < <(taba_sts "$(render_ci uc-16-sem-disco.yaml --set persistence.emptyDir.medium=Memory)")
check "UC-16 no sizeLimit when empty"           hasnt 'sizeLimit' < <(taba_sts "$(render_ci uc-16-sem-disco.yaml --set persistence.emptyDir.sizeLimit=)")
check "UC-16 default still has a PVC"           has 'volumeClaimTemplates' < <(taba_sts "$DEF")
check "UC-16 default without emptyDir"          hasnt 'emptyDir' < <(taba_sts "$DEF")
check "UC-16 external S3 also counts as backup" render --set persistence.enabled=false --set backup.s3.bucket=b
check "UC-16 no backup only with allowWithoutBackup" render --set persistence.enabled=false --set persistence.allowWithoutBackup=true
check "UC-16 autoscaling with disk.source=app"  render --set persistence.enabled=false --set backup.s3.bucket=b --set autoscaling.enabled=true --set autoscaling.disk.source=app --set autoscaling.disk.capacityBytes=1073741824 --set autoscaling.prometheus.serverAddress=http://p:9090 --api-versions keda.sh/v1alpha1
check_fails "UC-16 refuses emptyDir without backup" render --set persistence.enabled=false
check_fails "UC-16 refuses disk.source=kubelet without a PVC" render --set persistence.enabled=false --set backup.s3.bucket=b --set autoscaling.enabled=true --set autoscaling.prometheus.serverAddress=http://p:9090
check_fails "UC-16 refuses an invalid medium"   render --set persistence.enabled=false --set backup.s3.bucket=b --set persistence.emptyDir.medium=HugePages

# --- UC-15: network and negative validations ----------------------------------------------------
check "UC-15 NetworkPolicy"                     has 'kind: NetworkPolicy' < <(render_ci uc-15-falhas.yaml)
check_fails "UC-15 refuses replicaCount=2"      render --set replicaCount=2
check "UC-15 allows replicaCount=1 with allowFewReplicas" render --set replicaCount=1 --set allowFewReplicas=true
check_fails "UC-15 refuses a short grace period" render --set terminationGracePeriodSeconds=20
check_fails "UC-15 with backup requires a longer grace (25+30+5)" render -f "$(ci_path uc-05-backup-seaweedfs.yaml)" --set terminationGracePeriodSeconds=50
check_fails "UC-15 refuses repeated ports"      render --set ports.cluster=8080
check_fails "UC-15 refuses quorum > factor"     render --set config.write.quorum=5
check_fails "UC-15 refuses evict-to >= evict-above" render --set config.backup.disk.evict-to=90
check_fails "UC-15 refuses SeaweedFS + external S3" render --set seaweedfs.enabled=true --set backup.s3.bucket=b
check_fails "UC-15 refuses accessKey without secretKey" render --set backup.s3.bucket=b --set backup.s3.accessKey=a
check_fails "UC-15 refuses an invalid collector.type" render --set collector.type=grafana
check_fails "UC-15 refuses an invalid mode"     render --set config.mode=staging
check_fails "UC-15 refuses autoscaling below 3" render --set autoscaling.enabled=true --set autoscaling.minReplicas=2 --set autoscaling.prometheus.serverAddress=http://p:9090
check_fails "UC-15 refuses autoscaling without Prometheus" render --set autoscaling.enabled=true
check_fails "UC-15 refuses autoscaling in the one-node profile" render --set autoscaling.enabled=true --set config.replication.factor=1 --set autoscaling.prometheus.serverAddress=http://p:9090
check_fails "UC-15 refuses autoscaling with the old name (mode=development)" render --set autoscaling.enabled=true --set config.mode=development --set autoscaling.prometheus.serverAddress=http://p:9090
check_fails "UC-15 refuses disk.source=app without capacity" render --set autoscaling.enabled=true --set autoscaling.disk.source=app --set autoscaling.prometheus.serverAddress=http://p:9090

summary
