#!/usr/bin/env bash
# UC-08 — The chart's Prometheus collector: starts a Prometheus that discovers the Taba pods and scrapes /metrics.
UC=uc-08-coletor-prometheus
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
cluster_up; trap cleanup EXIT; ns_fresh
install "$CI/uc-08-coletor-prometheus.yaml" || { fail "helm install"; summary; exit 1; }

PROM="http://$(fullname)-prometheus:9090"
query() { K -n "$NS" exec "$(pod0)" -- wget -qO- "$PROM/api/v1/query?query=$1"; }

check "UC-08.1 nodes ready"                          wait_nodes 3
check "UC-08.2 Prometheus ready"                     K -n "$NS" rollout status "deploy/$(fullname)-prometheus" --timeout=180s
targets_up() { [ "$(query 'up%7Bjob%3D%22taba%22%7D%3D%3D1' | grep -o '"pod"' | wc -l)" -ge 3 ]; }
check "UC-08.3 three targets 'up' (up to 3 min)"     wait_for 180 targets_up
has_metric() { query 'count%28taba_cluster_members%29' | grep -q '"status":"success"' && query 'count%28taba_cluster_members%29' | grep -q '"value"'; }
check "UC-08.4 Taba metrics arrive (taba_cluster_members)"     wait_for 120 has_metric
has_pod_label() { query 'up%7Bjob%3D%22taba%22%7D' | grep -q "\"pod\":\"$(fullname)-0\""; }
check "UC-08.5 namespace/pod labels present"         wait_for 60 has_pod_label
check "UC-08.6 pods annotated for scrape"            bash -c "kubectl ${KCTX:+--context $KCTX} -n $NS get pod $(pod0) -o jsonpath='{.metadata.annotations}' | grep -q 'prometheus.io/scrape'"
check "UC-08.7 the collector's Role is for pods only" bash -c "test \"\$(kubectl ${KCTX:+--context $KCTX} -n $NS get role $(fullname)-prometheus -o jsonpath='{.rules[0].resources[0]}')\" = pods"

summary
