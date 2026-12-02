#!/usr/bin/env bash
# UC-03 — Existing secrets: the chart uses a Secret created by the operator (root-token, tls.crt, tls.key),
# generates nothing and takes the rotation of the root token without restarting.
UC=uc-03-segredos-existentes
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
need docker
cluster_up; trap cleanup EXIT; ns_fresh
export TABA_SECRETS_NAME=taba-meus-segredos

TMP=$(mktemp -d)
WT=$(winpath "$TMP")   # the native Windows kubectl/docker do not read the Git Bash /tmp
docker run --rm --user 0 -v "$WT:/out" "rafaelpontani/taba:$TAG" init --out /out/s >/dev/null 2>&1 \
  && chmod -R a+r "$TMP/s"
CRT=$(ls "$TMP"/s/tls/*.crt 2>/dev/null | head -n1)
[ -n "$CRT" ] || { fail "UC-03.0 taba init generated the certificate"; summary; exit 1; }
K -n "$NS" create secret generic "$TABA_SECRETS_NAME" \
  --from-file=root-token="$WT/s/root-token" --from-file=tls.crt="$(winpath "$CRT")" --from-file=tls.key="$(winpath "${CRT%.crt}.key")" >/dev/null
TOKEN_A=$(tr -d '\n' <"$TMP/s/root-token")

install "$CI/uc-03-segredos-existentes.yaml" || { fail "helm install"; summary; exit 1; }
check "UC-03.1 three pods ready"                     wait_nodes 3
check "UC-03.2 cluster healthy"                      wait_healthy 300
check "UC-03.3 the chart created no Job and no Secret of its own" bash -c "! kubectl ${KCTX:+--context $KCTX} -n $NS get secret $(fullname)-secrets 2>/dev/null"

restarts0() { K -n "$NS" get pods -l app.kubernetes.io/component=node -o jsonpath='{.items[*].status.containerStatuses[0].restartCount}' | tr ' ' '
' | awk '{s+=$1} END{print s+0}'; }
RESTARTS0=$(restarts0)
tcli_up
topic_create uc03
check "UC-03.4 the operator's token is accepted"     publish_n uc03 3
check "UC-03.5 a wrong token is refused"             bash -c "! kubectl ${KCTX:+--context $KCTX} -n $NS exec tcli -- env TABA_CLI_TOKEN=wrong-token-wrong-token-wrong-token-12345 taba-cli topic list >/dev/null 2>&1"

# Rotation: two lines (new, previous) — the node reloads the file every auth.reload-interval (60 s) and the
# kubelet updates the mounted Secret within ~1 min.
TOKEN_B=$(docker run --rm "rafaelpontani/taba:$TAG" token generate | tr -d '\n')
printf '%s\n%s\n' "$TOKEN_B" "$TOKEN_A" >"$TMP/rot"
K -n "$NS" create secret generic "$TABA_SECRETS_NAME" --dry-run=client -o yaml \
  --from-file=root-token="$WT/rot" --from-file=tls.crt="$(winpath "$CRT")" --from-file=tls.key="$(winpath "${CRT%.crt}.key")" | K -n "$NS" apply -f - >/dev/null
tok_b_works() { K -n "$NS" exec tcli -- env "TABA_CLI_TOKEN=$TOKEN_B" taba-cli topic list; }
check "UC-03.6 the new token works without a restart (up to 4 min)" wait_for 240 tok_b_works
check "UC-03.7 the previous token still works during the rotation" bash -c "kubectl ${KCTX:+--context $KCTX} -n $NS exec tcli -- env TABA_CLI_TOKEN=$TOKEN_A taba-cli topic list >/dev/null"
restarts() { restarts0; }
check "UC-03.8 no pod restarted after the first start"        test "$(restarts)" -le "$RESTARTS0"

rm -rf "$TMP"
summary
