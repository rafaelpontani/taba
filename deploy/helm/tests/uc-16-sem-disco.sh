#!/usr/bin/env bash
# UC-16 — No permanent disk: the nodes use emptyDir, no PVC is created for them; a pod that goes down comes back
# with an empty disk and the cluster recovers through the replicas; when ALL the pods go down, the messages come
# back from the S3 backup.
UC=uc-16-sem-disco
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
cluster_up; trap cleanup EXIT; ns_fresh
install "$CI/uc-16-sem-disco.yaml" || { fail "helm install"; summary; exit 1; }

wait_nodes 3 && wait_healthy 300 && pass "UC-16.1 three nodes ready and cluster healthy" || { fail "UC-16.1 cluster did not become healthy"; summary; exit 1; }
no_node_pvcs() { [ -z "$(K -n "$NS" get pvc -o name | grep "data-$(fullname)-[0-9]")" ]; }
check "UC-16.2 no PVC for the nodes"                 no_node_pvcs
check "UC-16.3 the pod's data volume is an emptyDir" test "$(K -n "$NS" get pod "$(pod0)" -o jsonpath='{.spec.volumes[?(@.name=="data")].emptyDir.sizeLimit}')" = 1Gi

tcli_up
topic_create uc16
check "UC-16.4 publishes 15 messages"                publish_n uc16 15

# --- a pod goes down: it comes back with an empty disk, the replicas keep the messages ----------------------
# The delete waits for the pod to be gone: until then the old pod could still count as ready.
K -n "$NS" delete pod "$(fullname)-1" >/dev/null
wait_nodes 3 600 && wait_healthy 600 && pass "UC-16.5 node 1 came back with an empty disk and the cluster is healthy" || fail "UC-16.5 node 1 did not rejoin"

# --- every pod goes down: every disk is lost and the backup restores ------------------------------------------------
api_post() { K -n "$NS" exec "$(pod0)" -- wget -qO- --post-data= --header "Authorization: Bearer $(root_token)" "http://127.0.0.1:9090$1"; }
check "UC-16.6 cluster flush (API, root token)"      api_post /cluster/backup/flush
check "UC-16.7 planned stop (cluster/stop)"          api_post /cluster/stop
log "scaling the StatefulSet to 0: the nodes' emptyDirs go with the pods"
K -n "$NS" scale sts "$(fullname)" --replicas=0 >/dev/null
no_node_pods() { [ -z "$(K -n "$NS" get pod -o name | grep "pod/$(fullname)-[0-9]")" ]; }
check "UC-16.8 every node pod left"                  wait_for 240 no_node_pods

K -n "$NS" scale sts "$(fullname)" --replicas=3 >/dev/null
check "UC-16.9 cluster comes back with 3 nodes"      wait_nodes 3 900
check "UC-16.10 cluster healthy after the restore"   wait_healthy 600
tcli_up
check "UC-16.11 the 15 messages came back from the bucket" test "$(consume_count uc16 15)" = 15

summary
