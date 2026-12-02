#!/usr/bin/env bash
# UC-13 — Rolling upgrade: `helm upgrade` changes the configuration of every node, one at a time, without losing
# messages and without ever having fewer than 2 nodes ready.
UC=uc-13-upgrade
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
cluster_up; trap cleanup EXIT; ns_fresh
install "$CI/uc-13-upgrade.yaml" || { fail "helm install"; summary; exit 1; }

check "UC-13.1 three nodes ready"                    wait_nodes 3
check "UC-13.2 cluster healthy"                      wait_healthy 300
tcli_up
topic_create uc13
check "UC-13.3 publishes 14 messages"                publish_n uc13 14

SECRET_RV=$(K -n "$NS" get secret "$(secrets_name)" -o jsonpath='{.metadata.resourceVersion}')
OLD_REV=$(K -n "$NS" get sts "$(fullname)" -o jsonpath='{.status.currentRevision}')
# Every ready count the StatefulSet goes through, from a watch (samples could miss a brief drop).
SEEN="${TMPDIR:-/tmp}/uc13-ready.$$"
watch_sts readyReplicas "$SEEN" &
WATCH=$!
log "helm upgrade: changes message.max-bytes (the config checksum changes → rollout)"
H upgrade "$REL" "$CHART" -n "$NS" -f "$CI/uc-13-upgrade.yaml" --set "image.tag=$TAG" --set config.message.max-bytes=2MB --wait --timeout 15m >&2
UP=$?
kill "$WATCH" 2>/dev/null; wait "$WATCH" 2>/dev/null
# No readyReplicas (an empty line) is zero ready.
MIN_READY=$(sed 's/^$/0/' "$SEEN" | sort -n | head -n1); rm -f "$SEEN"

check "UC-13.4 helm upgrade finished"                test "$UP" = 0
check "UC-13.5 the StatefulSet changed revision"     test "$(K -n "$NS" get sts "$(fullname)" -o jsonpath='{.status.currentRevision}')" != "$OLD_REV"
check "UC-13.6 never fewer than 2 nodes ready (maxUnavailable=1)" test "${MIN_READY:-0}" -ge 2
check "UC-13.7 three nodes ready afterwards"         wait_nodes 3
check "UC-13.8 cluster healthy afterwards"           wait_healthy 600
check "UC-13.9 new config applied on every node"     bash -c "for i in 0 1 2; do kubectl ${KCTX:+--context $KCTX} -n $NS exec $(fullname)-\$i -- grep -q 'max-bytes: 2MB' /etc/taba/taba.yml || exit 1; done"
tcli_up
check "UC-13.10 the 14 messages are there (14/14)"   test "$(consume_count uc13 14)" = 14
check "UC-13.11 the cluster Secret was not regenerated" test "$(K -n "$NS" get secret "$(secrets_name)" -o jsonpath='{.metadata.resourceVersion}')" = "$SECRET_RV"

summary
