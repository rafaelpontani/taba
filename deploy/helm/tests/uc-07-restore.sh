#!/usr/bin/env bash
# UC-07 — Restore: with backup to SeaweedFS, stops the whole cluster (planned stop), deletes the nodes' volumes,
# starts again and checks that the messages came back from the bucket.
UC=uc-07-restore
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
cluster_up; trap cleanup EXIT; ns_fresh
install "$CI/uc-05-backup-seaweedfs.yaml" || { fail "helm install"; summary; exit 1; }

wait_nodes 3 && wait_healthy 300 && pass "UC-07.1 three nodes ready and cluster healthy" || { fail "UC-07.1 cluster did not become healthy"; summary; exit 1; }
tcli_up
topic_create uc07
check "UC-07.2 publishes 15 messages"                publish_n uc07 15
api_post() { K -n "$NS" exec "$(pod0)" -- wget -qO- --post-data= --header "Authorization: Bearer $(root_token)" "http://127.0.0.1:9090$1"; }
check "UC-07.3 cluster flush (API, root token)"    api_post /cluster/backup/flush
check "UC-07.4 planned stop (cluster/stop)"     api_post /cluster/stop

no_node_pvcs() { [ -z "$(K -n "$NS" get pvc -o name | grep "data-$(fullname)-[0-9]")" ]; }
log "scaling the StatefulSet to 0 (whenScaled=Delete deletes the nodes' volumes)"
K -n "$NS" scale sts "$(fullname)" --replicas=0 >/dev/null
check "UC-07.5 the nodes' volumes were deleted when scaling to 0" wait_for 240 no_node_pvcs

K -n "$NS" scale sts "$(fullname)" --replicas=3 >/dev/null
check "UC-07.6 cluster comes back with 3 nodes"      wait_nodes 3 900
check "UC-07.7 cluster healthy after the restore"    wait_healthy 600
tcli_up
check "UC-07.8 the 15 messages came back from the bucket" test "$(consume_count uc07 15)" = 15

summary
