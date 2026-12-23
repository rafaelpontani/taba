#!/usr/bin/env bash
# The reference of the Kafka protocol: Apache Kafka itself (KRaft, one node), in the last 3.x series and the newest one.
# Both with SASL/PLAIN, as the drivers always authenticate (on Taba the password is a token), and without the automatic
# creation of topics (Taba's default). A line of scenarios/kafka/reference/ must pass on both, with no line skipped.
#
# For `source` from lib.sh.

# version -> image, pinned by digest (D226).
gw_reference_image() {
  case "$1" in
    3.9) echo "apache/kafka:3.9.1@sha256:4ceccc577f03f51f6af8dbfda55194d0d892f4fa7913ffbded567ce3895622ed" ;;
    4.1) echo "apache/kafka:4.1.1@sha256:0bc1bb2478f45b6cea78864df86acdc11e8df2c5172477819a4d12942cbe5d40" ;;
    *) gw_die "unknown Kafka version: $1 (3.9 or 4.1)" ;;
  esac
}
gw_reference_versions() { echo "3.9 4.1"; }

GW_REFERENCE=""

# The image checks that KAFKA_OPTS is set when SASL is on (it expects a JAAS file there); the JAAS configuration goes in
# the listener property instead, so any value does.
# Starts Kafka <version> with one SASL/PLAIN user.
gw_target_reference_up() {
  local version="$1" image
  image="$(gw_reference_image "$version")"
  GW_REFERENCE="gb-kafka-${version//./}-$$"
  GW_CONTAINERS+=("$GW_REFERENCE")
  gw_step "Starting Kafka $version ($image)"
  docker run -d --name "$GW_REFERENCE" --network "$GW_NETWORK" \
    -e KAFKA_NODE_ID=1 -e KAFKA_PROCESS_ROLES=broker,controller \
    -e KAFKA_LISTENERS=SASL_PLAINTEXT://:9092,CONTROLLER://:9093 \
    -e KAFKA_ADVERTISED_LISTENERS="SASL_PLAINTEXT://$GW_REFERENCE:9092" \
    -e KAFKA_CONTROLLER_LISTENER_NAMES=CONTROLLER \
    -e KAFKA_LISTENER_SECURITY_PROTOCOL_MAP=CONTROLLER:PLAINTEXT,SASL_PLAINTEXT:SASL_PLAINTEXT \
    -e KAFKA_INTER_BROKER_LISTENER_NAME=SASL_PLAINTEXT \
    -e KAFKA_CONTROLLER_QUORUM_VOTERS="1@$GW_REFERENCE:9093" \
    -e KAFKA_SASL_ENABLED_MECHANISMS=PLAIN -e KAFKA_SASL_MECHANISM_INTER_BROKER_PROTOCOL=PLAIN \
    -e KAFKA_LISTENER_NAME_SASL__PLAINTEXT_PLAIN_SASL_JAAS_CONFIG='org.apache.kafka.common.security.plain.PlainLoginModule required username="gb" password="gbsecret" user_gb="gbsecret";' \
    -e KAFKA_OPTS=-Dtaba.contract=kafka -e KAFKA_AUTO_CREATE_TOPICS_ENABLE=false \
    -e KAFKA_OFFSETS_TOPIC_REPLICATION_FACTOR=1 -e KAFKA_TRANSACTION_STATE_LOG_REPLICATION_FACTOR=1 \
    -e KAFKA_TRANSACTION_ABORT_TIMED_OUT_TRANSACTION_CLEANUP_INTERVAL_MS=1000 \
    -e KAFKA_TRANSACTION_STATE_LOG_MIN_ISR=1 -e KAFKA_GROUP_INITIAL_REBALANCE_DELAY_MS=0 \
    "$image" >/dev/null
  local deadline=$((SECONDS + 240))
  until docker logs "$GW_REFERENCE" 2>&1 | grep -q "Kafka Server started"; do
    [ "$SECONDS" -lt "$deadline" ] || { docker logs --tail 30 "$GW_REFERENCE" >&2; gw_die "Kafka $version did not start"; }
    sleep 2
  done
  GW_RUN_ID="${GW_RUN_ID:-$(date +%m%d%H%M%S)}"
  GW_URI="kafka://$GW_REFERENCE:9092"
  GW_CREDS=("ok=gb:gbsecret")
}
