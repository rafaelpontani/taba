#!/usr/bin/env bash
# UC-15 — Failures and safeguards: NetworkPolicy closes cluster/operations, PDB, and the cluster recovers when
# pods die (one, the first node, and two at once) without losing messages.
# NetworkPolicy only works if the cluster's CNI applies policies (TABA_TEST_NO_NETPOL=1 skips those tests).
UC=uc-15-falhas
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
cluster_up; trap cleanup EXIT; ns_fresh
install "$CI/uc-15-falhas.yaml" || { fail "helm install"; summary; exit 1; }

check "UC-15.1 three nodes ready and healthy"        wait_nodes 3
wait_healthy 300 >/dev/null 2>&1
check "UC-15.2 PDB: 1 unavailable allowed"           test "$(K -n "$NS" get pdb "$(fullname)" -o jsonpath='{.status.disruptionsAllowed}')" = 1
tcli_up
topic_create uc15
publish_n uc15 14

# --- NetworkPolicy ----------------------------------------------------------------------------------------
if [ "${TABA_TEST_NO_NETPOL:-0}" = 1 ]; then
  skip "UC-15.3/4 NetworkPolicy" "TABA_TEST_NO_NETPOL=1 (CNI without support)"
else
  K -n "$NS" run outsider --restart=Never --image=busybox:1.37 --labels=app=outsider -- sleep 3600 >/dev/null
  K -n "$NS" wait --for=condition=Ready pod/outsider --timeout=120s >/dev/null
  PODIP=$(K -n "$NS" get pod "$(pod0)" -o jsonpath='{.status.podIP}')
  check "UC-15.3 an outside pod does NOT reach the operations port (9090)" bash -c "! kubectl ${KCTX:+--context $KCTX} -n $NS exec outsider -- wget -qO- -T 5 http://$PODIP:9090/health/live"
  check "UC-15.4 an outside pod does NOT reach the cluster port (8081)" bash -c "! kubectl ${KCTX:+--context $KCTX} -n $NS exec outsider -- nc -z -w 5 $PODIP 8081"
  check "UC-15.5 an outside pod reaches the API (8080)"               bash -c "kubectl ${KCTX:+--context $KCTX} -n $NS exec outsider -- wget -S -q -O /dev/null -T 5 http://$(fullname):8080/topics 2>&1 | grep -q 'HTTP/'"
fi

# --- any node goes down -------------------------------------------------------------------------------------
# The delete waits for the pod to be gone: until then the old pod could still count as ready.
K -n "$NS" delete pod "$(fullname)-1" >/dev/null
wait_nodes 3 600 && wait_healthy 600 && pass "UC-15.6b node 1 rejoined (3 ready, no conditions)" || fail "UC-15.6b node 1 did not rejoin"

# --- the first node (ordinal 0) goes down: it comes back as a plain node (the others are up) -------------------
K -n "$NS" delete pod "$(pod0)" >/dev/null
wait_nodes 3 600 && wait_healthy 600 && pass "UC-15.7 node 0 (first-node) rejoined without forming a new cluster" || fail "UC-15.7 node 0 did not rejoin"

# --- two nodes go down at once: no quorum for a moment, then it recovers -----------------------------------------------
K -n "$NS" delete pod "$(fullname)-1" "$(fullname)-2" >/dev/null
wait_nodes 3 900 && wait_healthy 900 && pass "UC-15.8 two nodes went down together and the cluster recovered" || fail "UC-15.8 cluster did not recover"

tcli_up
check "UC-15.9 the 14 messages are still there"      test "$(consume_count uc15 14)" = 14

summary
