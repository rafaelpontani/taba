#!/usr/bin/env bash
# The Kafka ecosystem against the Kafka gateway (D351, connectors/gateway-contract-broker/README.md): a Kafka Connect
# cluster in distributed mode and a Confluent Schema Registry whose only Kafka is the target, doing what an operator does
# with them. Connect keeps its configurations, offsets and status in compacted topics and divides the work through a group
# of protocol type `connect`; Schema Registry keeps the schemas in a compacted topic and elects its leader through a group
# of protocol type `sr` (D367). And a Kafka Streams application, killed and started again, with at_least_once and with
# exactly_once_v2, which commits its input, its state and its output in one transaction (D350).
#
#   connectors/gateway-contract-broker/ecosystem.sh                       # against one Taba node with gateway.kafka on
#   connectors/gateway-contract-broker/ecosystem.sh --target reference    # against Apache Kafka 4.1: proves the checks right
#   connectors/gateway-contract-broker/ecosystem.sh --keep                # leave the containers running at the end
#   TABA_IMAGE=rafaelpontani/taba:latest connectors/gateway-contract-broker/ecosystem.sh
#
# Needs Docker. Every check must pass on both targets.
set -uo pipefail

TARGET=taba
while [ $# -gt 0 ]; do
  case "$1" in
    --target) shift; TARGET="${1:-}" ;;
    --keep) export GW_KEEP=1 ;;
    -h|--help) sed -n '2,13p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "unknown argument: $1 (see --help)" >&2; exit 2 ;;
  esac
  shift
done
export GW_PROTOCOL=kafka
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
[ "$TARGET" = taba ] || [ "$TARGET" = reference ] || gw_die "--target is taba or reference"

# The worker is Apache Kafka's own Connect (the image of the reference, with the file connectors of its libs); the
# registry, Confluent's. Both pinned by digest (D226).
CONNECT_IMAGE="$(gw_reference_image 4.1)"
CONNECT_FILE_JAR=/opt/kafka/libs/connect-file-4.1.1.jar
# Runs Streams.java with the libraries of the Kafka image, which has no compiler (the image of the Java drivers).
JDK_IMAGE="maven:3.9-eclipse-temurin-17@sha256:1a352420f7aba21f5ad08df31bab55f74c013fb491f1ae8ab1dd7ff9ed698584"
REGISTRY_IMAGE="confluentinc/cp-schema-registry:8.1.1@sha256:ba3353d723c3f0b5c5d84d63b5dfd864e2b6b271dd34d569aae7f6e7beaf84c7"

gw_require_docker
gw_network_up
trap 'gw_down $?' EXIT

if [ "$TARGET" = taba ]; then gw_target_taba_up; else gw_target_reference_up 4.1; fi
BOOTSTRAP="${GW_URI#kafka://}"
CRED="${GW_CREDS[0]#ok=}"
USER_NAME="${CRED%%:*}"
PASSWORD="${CRED#*:}"
JAAS="org.apache.kafka.common.security.plain.PlainLoginModule required username=\"$USER_NAME\" password=\"$PASSWORD\";"

CONNECT="gb-connect-$$"
REGISTRY="gb-registry-$$"
TOPIC="gb-eco-lines"
WORK="$GW_TMP/connect"
mkdir -p "$WORK"
printf 'first line\nsecond line\nthird line\n' >"$WORK/input.txt"
{
  echo "bootstrap.servers=$BOOTSTRAP"
  echo "group.id=gb-connect"
  echo "key.converter=org.apache.kafka.connect.storage.StringConverter"
  echo "value.converter=org.apache.kafka.connect.storage.StringConverter"
  echo "config.storage.topic=gb-connect-configs"
  echo "offset.storage.topic=gb-connect-offsets"
  echo "status.storage.topic=gb-connect-status"
  echo "config.storage.replication.factor=1"
  echo "offset.storage.replication.factor=1"
  echo "status.storage.replication.factor=1"
  echo "offset.flush.interval.ms=1000"
  echo "listeners=http://0.0.0.0:8083"
  echo "rest.advertised.host.name=$CONNECT"
  echo "plugin.path=$CONNECT_FILE_JAR"
  for prefix in "" "producer." "consumer." "admin."; do
    echo "${prefix}security.protocol=SASL_PLAINTEXT"
    echo "${prefix}sasl.mechanism=PLAIN"
    echo "${prefix}sasl.jaas.config=$JAAS"
  done
} >"$WORK/worker.properties"
chmod 755 "$WORK" && chmod 644 "$WORK"/*

gw_step "Starting Schema Registry and a Kafka Connect worker against $BOOTSTRAP"
GW_CONTAINERS+=("$REGISTRY" "$CONNECT")
docker run -d --name "$REGISTRY" --network "$GW_NETWORK" \
  -e SCHEMA_REGISTRY_HOST_NAME="$REGISTRY" -e SCHEMA_REGISTRY_LISTENERS=http://0.0.0.0:8081 \
  -e SCHEMA_REGISTRY_KAFKASTORE_BOOTSTRAP_SERVERS="SASL_PLAINTEXT://$BOOTSTRAP" \
  -e SCHEMA_REGISTRY_KAFKASTORE_SECURITY_PROTOCOL=SASL_PLAINTEXT -e SCHEMA_REGISTRY_KAFKASTORE_SASL_MECHANISM=PLAIN \
  -e SCHEMA_REGISTRY_KAFKASTORE_SASL_JAAS_CONFIG="$JAAS" -e SCHEMA_REGISTRY_KAFKASTORE_TOPIC=gb-schemas \
  -e SCHEMA_REGISTRY_KAFKASTORE_TOPIC_REPLICATION_FACTOR=1 -e SCHEMA_REGISTRY_SCHEMA_REGISTRY_GROUP_ID=gb-registry \
  "$REGISTRY_IMAGE" >/dev/null
docker run -d --name "$CONNECT" --network "$GW_NETWORK" -v "$(gw_hostpath "$WORK"):/tmp/gb:ro" \
  --entrypoint /opt/kafka/bin/connect-distributed.sh "$CONNECT_IMAGE" /tmp/gb/worker.properties >/dev/null

PASS=0
FAIL=0
LOG="$GW_TMP/ecosystem.log"
check() { # check <phase>: the REST checks of check.js
  docker run --rm --network "$GW_NETWORK" -v "$(gw_hostpath "$REPO_ROOT"):/repo:ro" \
    -e SR_URL="http://$REGISTRY:8081" -e CONNECT_URL="http://$CONNECT:8083" -e TOPIC="$TOPIC" \
    -e INPUT=/tmp/gb/input.txt -e OUTPUT=/tmp/gb-output.txt \
    "$GW_NODE_IMAGE" node /repo/connectors/gateway-contract-broker/ecosystem/check.js "$1" | tee -a "$LOG"
}
line() { # line <ok 0|1> <name> [detail]
  if [ "$1" -eq 0 ]; then echo "RESULT PASS ecosystem $2" | tee -a "$LOG"; else echo "RESULT FAIL ecosystem $2 :: ${3:-}" | tee -a "$LOG"; fi
}

check registry
check connect

# The sink writes what the source read, through the topic: the three lines, in order.
deadline=$((SECONDS + 180))
until [ "$(docker exec "$CONNECT" cat /tmp/gb-output.txt 2>/dev/null)" = "$(cat "$WORK/input.txt")" ]; do
  [ "$SECONDS" -lt "$deadline" ] || break
  sleep 1
done
got="$(docker exec "$CONNECT" cat /tmp/gb-output.txt 2>/dev/null)"
[ "$got" = "$(cat "$WORK/input.txt")" ]; line $? connect-source-to-sink "the sink wrote: ${got:0:200}"

# A restart of the worker: it reads back its compacted topics and runs the same connectors.
docker restart "$CONNECT" >/dev/null
check connect-again

# Kafka Streams: the jars of the Kafka image, the application compiled when it starts.
LIBS="$GW_TMP/streams"
mkdir -p "$LIBS"
libs="$(docker create "$CONNECT_IMAGE")"
GW_CONTAINERS+=("$libs")
docker cp "$libs:/opt/kafka/libs/." - | tar -xf - -C "$LIBS" --wildcards \
  '*kafka-clients-*' '*kafka-streams-4*' '*rocksdbjni-*' '*slf4j-api-*' '*jackson-*' '*lz4*' '*snappy*' '*zstd*'
for guarantee in at_least_once exactly_once_v2; do
  gw_step "Kafka Streams with $guarantee"
  docker run --rm --network "$GW_NETWORK" -v "$(gw_hostpath "$REPO_ROOT"):/repo:ro" -v "$(gw_hostpath "$LIBS"):/libs:ro" \
    -e BOOTSTRAP="$BOOTSTRAP" -e JAAS="$JAAS" -e SOURCE=/repo/connectors/gateway-contract-broker/ecosystem/Streams.java \
    "$JDK_IMAGE" sh -c 'exec java -cp "/libs/*" "$SOURCE" check "$1"' check "$guarantee" 2>"$GW_TMP/streams-$guarantee.log" | tee -a "$LOG"
  [ "$(grep -c "ecosystem streams-$guarantee" "$LOG")" -ge 2 ] || line 1 "streams-$guarantee" "$(tail -5 "$GW_TMP/streams-$guarantee.log")"
done

PASS="$(grep -c '^RESULT PASS ' "$LOG" || true)"
FAIL="$(grep -c '^RESULT FAIL ' "$LOG" || true)"
echo
echo "ecosystem on $TARGET: $PASS passed, $FAIL failed"
if [ "$FAIL" -ne 0 ] || [ "$PASS" -eq 0 ]; then
  echo "--- the last lines of Connect and Schema Registry"
  docker logs --tail 40 "$CONNECT" 2>&1 | sed 's/^/  connect: /'
  docker logs --tail 40 "$REGISTRY" 2>&1 | sed 's/^/  registry: /'
  exit 1
fi
