#!/usr/bin/env bash
# UC-09 — The chart's Telegraf collector: reads /metrics of the pods (prometheus.io/* annotations) and re-exposes it on :9273.
UC=uc-09-coletor-telegraf
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
cluster_up; trap cleanup EXIT; ns_fresh
install "$CI/uc-09-coletor-telegraf.yaml" || { fail "helm install"; summary; exit 1; }

TEL="http://$(fullname)-telegraf:9273/metrics"
scrape() { K -n "$NS" exec "$(pod0)" -- wget -qO- "$TEL"; }

check "UC-09.1 nodes ready"                          wait_nodes 3
check "UC-09.2 Telegraf ready"                       K -n "$NS" rollout status "deploy/$(fullname)-telegraf" --timeout=180s
has_taba() { scrape | grep -q 'taba'; }
check "UC-09.3 Taba metrics come out on :9273 (up to 3 min)" wait_for 180 has_taba
three_pods() { [ "$(scrape | grep -o 'pod_name="[^"]*"\|pod="[^"]*"' | sort -u | wc -l)" -ge 3 ]; }
check "UC-09.4 one series per node (3 distinct pods)" wait_for 120 three_pods
check "UC-09.5 no permission error in the logs"      bash -c "! kubectl ${KCTX:+--context $KCTX} -n $NS logs deploy/$(fullname)-telegraf | grep -Ei 'forbidden|unauthorized'"

# Replacing the outputs: Telegraf must start with the new TOML (here, only a 'file' to stdout).
H upgrade "$REL" "$CHART" -n "$NS" -f "$CI/uc-09-coletor-telegraf.yaml" --set "image.tag=$TAG" --reuse-values \
  --set-string 'collector.telegraf.outputs=[[outputs.file]]
  files = ["stdout"]' --wait --timeout 5m >/dev/null 2>&1
has_stdout() { K -n "$NS" logs "deploy/$(fullname)-telegraf" | grep -q 'taba'; }
check "UC-09.6 configurable outputs (file/stdout)"   wait_for 120 has_stdout

summary
