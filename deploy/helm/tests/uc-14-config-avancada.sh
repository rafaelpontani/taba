#!/usr/bin/env bash
# UC-14 — Advanced configuration: several config.* keys, extraEnv and limits. The node REFUSES an unknown key,
# so starting ready already proves the values keys exist in the node; the other tests prove the effect.
UC=uc-14-config-avancada
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
cluster_up; trap cleanup EXIT; ns_fresh
install "$CI/uc-14-config-avancada.yaml" || { fail "helm install"; summary; exit 1; }

check "UC-14.1 nodes accepted every key and became ready"       wait_nodes 3
check "UC-14.2 cluster healthy"                      wait_healthy 300
cfg() { K -n "$NS" exec "$(pod0)" -- cat /etc/taba/taba.yml; }
check_out "UC-14.3 ConfigMap mounted with the keys"  'max-bytes: 1MB' cfg
check_out "UC-14.4 allowed-ips in the config"        '192\.168\.0\.0/16' cfg
check_out "UC-14.5 extraEnv reached the process"     'TABA_API_PAGINATION_MAX_LIMIT=500' in_pod "$(pod0)" env
check_out "UC-14.6 JSON logs at debug level"         '^\{' bash -c "kubectl ${KCTX:+--context $KCTX} -n $NS logs $(pod0) --tail=3"

tcli_up
topic_create uc14
big() { head -c "$1" /dev/zero | tr '\0' a | sed 's/.*/{"x":"&"}/'; }
small_ok() { big 500000 | tcli_in publish uc14 --stdin >/dev/null; }
check "UC-14.7 a message within the limit passes" small_ok
big_over() { big 1500000 | tcli_in publish uc14 --stdin >/dev/null 2>&1; }
check_fails "UC-14.8 a message above message.max-bytes (1MB) is refused"   big_over
check "UC-14.9 ops reachable from the 'tcli' pod (CIDR allowed)" bash -c "test \"\$(kubectl ${KCTX:+--context $KCTX} -n $NS exec tcli -- wget -qO- --timeout=5 http://$(pod0).$(fullname)-headless:9090/health/live | grep -c live)\" -ge 1"

# Overriding on the command line must work and restart the nodes (config checksum).
H upgrade "$REL" "$CHART" -n "$NS" -f "$CI/uc-14-config-avancada.yaml" --set "image.tag=$TAG" --set config.message.max-bytes=3MB --wait --timeout 15m >/dev/null 2>&1
check "UC-14.10 helm upgrade --set changes the config on the nodes" wait_for 300 bash -c "kubectl ${KCTX:+--context $KCTX} -n $NS exec $(pod0) -- grep -q 'max-bytes: 3MB' /etc/taba/taba.yml"
check "UC-14.11 cluster healthy again"               wait_healthy 600

summary
