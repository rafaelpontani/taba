#!/usr/bin/env bash
# UC-10 — Prometheus Operator: the chart creates a ServiceMonitor when the CRD exists (and not without it).
# The CRD is enough: the test checks the object, the selector and the endpoints, with no need to start the operator.
UC=uc-10-prometheus-operator
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
need curl
cluster_up; trap cleanup EXIT; ns_fresh

CRD_URL="https://raw.githubusercontent.com/prometheus-operator/prometheus-operator/v0.84.0/example/prometheus-operator-crd/monitoring.coreos.com_servicemonitors.yaml"
K delete crd servicemonitors.monitoring.coreos.com --ignore-not-found >/dev/null 2>&1

install "$CI/uc-10-prometheus-operator.yaml" || { fail "helm install without the CRD"; summary; exit 1; }
check "UC-10.1 without the CRD the chart installs and creates no ServiceMonitor" bash -c "! kubectl ${KCTX:+--context $KCTX} -n $NS get servicemonitor 2>/dev/null | grep -q taba"

if ! K apply --server-side -f "$CRD_URL" >/dev/null 2>&1; then
  skip "UC-10.2..5 with the CRD" "could not download the CRD (no network?)"; summary; exit $?
fi
K wait --for condition=established crd/servicemonitors.monitoring.coreos.com --timeout=60s >/dev/null
install "$CI/uc-10-prometheus-operator.yaml" || { fail "helm upgrade with the CRD"; summary; exit 1; }

check "UC-10.2 ServiceMonitor created"               K -n "$NS" get servicemonitor "$(fullname)"
check "UC-10.3 label your Prometheus requires"       test "$(K -n "$NS" get servicemonitor "$(fullname)" -o jsonpath='{.metadata.labels.release}')" = kube-prometheus-stack
check "UC-10.4 interval and 'ops' port"              bash -c "kubectl ${KCTX:+--context $KCTX} -n $NS get servicemonitor $(fullname) -o jsonpath='{.spec.endpoints[0].port}/{.spec.endpoints[0].interval}' | grep -qx 'ops/15s'"
check "UC-10.5 the selector matches the -ops Service" test "$(K -n "$NS" get svc -l app.kubernetes.io/instance=$REL,app.kubernetes.io/service=ops -o name | wc -l)" = 1
check "UC-10.6 nodes ready"                          wait_nodes 3
check "UC-10.6b the -ops Service has 3 endpoints"    test "$(K -n "$NS" get endpoints "$(fullname)-ops" -o jsonpath='{.subsets[0].addresses[*].ip}' | wc -w)" = 3
check "UC-10.7 no prometheus.io annotations on the pods" bash -c "! kubectl ${KCTX:+--context $KCTX} -n $NS get pod $(pod0) -o jsonpath='{.metadata.annotations}' | grep -q prometheus.io"

summary
