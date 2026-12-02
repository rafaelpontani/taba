#!/usr/bin/env bash
# UC-12 — Autoscaling with KEDA: starts KEDA, installs the chart with the chart's Prometheus and proves
#   (a) scale-up by request volume,
#   (b) scale-down of ONE node at a time, with the node draining before it leaves (no message lost),
#   (c) a floor of 3 nodes and a healthy cluster afterwards.
# Takes: ~15 min (real stabilization windows, only shortened by ci/uc-12).
UC=uc-12-autoscaling-keda
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
cluster_up; trap cleanup EXIT; ns_fresh

KEDA_VERSION=${TABA_TEST_KEDA_VERSION:-2.17.2}
if ! H status keda -n keda >/dev/null 2>&1; then
  log "installing KEDA $KEDA_VERSION"
  H repo add kedacore https://kedacore.github.io/charts >/dev/null 2>&1
  H repo update kedacore >/dev/null 2>&1
  H upgrade --install keda kedacore/keda -n keda --create-namespace --version "$KEDA_VERSION" --wait --timeout 5m >&2 \
    || { skip "UC-12" "could not install KEDA (no network?)"; exit 77; }
fi

install "$CI/uc-12-autoscaling-keda.yaml" || { fail "helm install"; summary; exit 1; }
SO=$(fullname)

check "UC-12.1 nodes ready (floor 3)"                wait_nodes 3
check "UC-12.2 ScaledObject Ready"                   wait_for 120 bash -c "kubectl ${KCTX:+--context $KCTX} -n $NS get scaledobject $SO -o jsonpath='{.status.conditions[?(@.type==\"Ready\")].status}' | grep -q True"
check "UC-12.3 KEDA created the StatefulSet's HPA"   K -n "$NS" get hpa "keda-hpa-$SO"
check "UC-12.4 HPA with a scale-down of 1 pod"       bash -c "kubectl ${KCTX:+--context $KCTX} -n $NS get hpa keda-hpa-$SO -o jsonpath='{.spec.behavior.scaleDown.policies[0].value}' | grep -qx 1"
check "UC-12.5 cluster healthy"                      wait_healthy 300
tcli_up
topic_create uc12

# --- (a) scale-up: a req/s target per node near zero + traffic → the HPA asks for the maximum (4) ----
log "forcing a scale-up (perNodeRps=0.05) and generating traffic"
H upgrade "$REL" "$CHART" -n "$NS" -f "$CI/uc-12-autoscaling-keda.yaml" --set "image.tag=$TAG" --set autoscaling.requests.perNodeRps=0.05 --wait --timeout 5m >/dev/null 2>&1
( for i in $(seq 1 600); do printf '{"n":%d}\n' "$i" | tcli publish uc12 --stdin >/dev/null 2>&1; sleep 0.5; done ) &
LOAD=$!
check "UC-12.6 scale-up to 4 nodes (up to 8 min)"   wait_for 480 ready_is 4
kill "$LOAD" 2>/dev/null; wait "$LOAD" 2>/dev/null
check "UC-12.7 cluster healthy with 4 nodes"         wait_healthy 300

# --- (b) safe scale-down -------------------------------------------------------------------------------
consume_count uc12 100000 >/dev/null 2>&1 || true   # empties what the load generator published
topic_create uc12b
publish_n uc12b 20
log "back to a target of 1000 req/s per node: the HPA must remove 1 node at a time"
# Every replica count the StatefulSet goes through, from a watch (samples could miss a brief drop below the floor).
SEEN="${TMPDIR:-/tmp}/uc12-replicas.$$"
watch_sts replicas "$SEEN" &
WATCH=$!
H upgrade "$REL" "$CHART" -n "$NS" -f "$CI/uc-12-autoscaling-keda.yaml" --set "image.tag=$TAG" --wait --timeout 5m >/dev/null 2>&1
replicas_is() { [ "$(K -n "$NS" get sts "$SO" -o jsonpath='{.status.replicas}')" = "$1" ]; }
check "UC-12.8 scaled down to the floor of 3 nodes"  wait_for 450 replicas_is 3
kill "$WATCH" 2>/dev/null; wait "$WATCH" 2>/dev/null
MIN_SEEN=$(grep -E '^[0-9]+$' "$SEEN" | sort -n | head -n1); rm -f "$SEEN"
check "UC-12.9 never below 3"                        test "${MIN_SEEN:-0}" -ge 3
check "UC-12.10 cluster healthy after the scale-down"  wait_healthy 300
check "UC-12.11 the 20 messages survived (drained to another node)"    test "$(consume_count uc12b 20)" = 20
check "UC-12.12 the removed node's PVC was deleted (whenScaled=Delete)" bash -c "test -z \"\$(kubectl ${KCTX:+--context $KCTX} -n $NS get pvc -o name | grep 'data-$SO-3')\""

# --- (c) pause -------------------------------------------------------------------------------------------
H upgrade "$REL" "$CHART" -n "$NS" -f "$CI/uc-12-autoscaling-keda.yaml" --set "image.tag=$TAG" --set autoscaling.paused=true --set autoscaling.pausedReplicas=3 --wait --timeout 5m >/dev/null 2>&1
check "UC-12.13 pause annotation applied"            bash -c "kubectl ${KCTX:+--context $KCTX} -n $NS get scaledobject $SO -o jsonpath='{.metadata.annotations}' | grep -q paused-replicas"

summary
