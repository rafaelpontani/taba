#!/usr/bin/env bash
# Common functions of the chart tests. `source lib.sh` (do not run it).
#
# Useful variables:
#   TABA_TEST_TAG       tag of the taba and taba-cli images (default: rc)
#   TABA_TEST_CONTEXT   uses this kubectl context instead of creating a kind cluster
#   TABA_TEST_CLUSTER   name of the kind cluster (default: taba-helm)
#   TABA_TEST_KEEP=1    does not delete the namespace/release at the end (to investigate)
#   TABA_TEST_LOAD      local images for `kind load docker-image` (separated by spaces)

HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# In Git Bash on Windows the native binaries (helm, kind) need C:/... instead of /c/...
CHART=$(cd "$HERE/../taba" && { pwd -W 2>/dev/null || pwd; })
CI="$CHART/ci"
TAG=${TABA_TEST_TAG:-rc}
CLI_TAG=${TABA_TEST_CLI_TAG:-$TAG}
CLUSTER=${TABA_TEST_CLUSTER:-taba-helm}
UC=${UC:-adhoc}
NS="taba-${UC}"
REL=taba
PASSED=0
FAILED=0
SKIPPED=0
export MSYS_NO_PATHCONV=1

log()  { printf '\033[36m[%s]\033[0m %s\n' "$UC" "$*" >&2; }
pass() { PASSED=$((PASSED + 1)); printf '\033[32m  PASS\033[0m %s\n' "$1"; }
fail() { FAILED=$((FAILED + 1)); printf '\033[31m  FAIL\033[0m %s%s\n' "$1" "${2:+ — $2}"; }
skip() { SKIPPED=$((SKIPPED + 1)); printf '\033[33m  SKIP\033[0m %s%s\n' "$1" "${2:+ — $2}"; }

# check "test name" command...      → PASS if the command exits with 0.
check() {
  local name=$1; shift
  local out
  if out=$("$@" 2>&1); then pass "$name"; else fail "$name" "$(printf '%s' "$out" | tail -n 3 | tr '\n' ' ')"; fi
}

# check_fails "name" command...     → PASS if the command FAILS (negative test).
check_fails() {
  local name=$1; shift
  if out=$("$@" 2>&1); then
    fail "$name" "should have failed and passed"
  elif printf '%s' "$out" | grep -Eq 'docker:|Unable to find image|Cannot connect'; then
    fail "$name" "infrastructure failure, not the chart's: $(printf '%s' "$out" | head -n 1)"
  else
    pass "$name"
  fi
}

# check_out "name" "regex" command... → PASS if the output matches the regex.
check_out() {
  local name=$1 re=$2; shift 2
  local out
  out=$("$@" 2>&1) || true
  if printf '%s' "$out" | grep -Eq -- "$re"; then pass "$name"; else fail "$name" "output does not match /$re/: $(printf '%s' "$out" | tail -n 2 | tr '\n' ' ')"; fi
}

need() {  # need tool...  → exits with SKIP (code 77) if any is missing
  local t missing=()
  for t in "$@"; do command -v "$t" >/dev/null 2>&1 || missing+=("$t"); done
  if [ ${#missing[@]} -gt 0 ]; then
    skip "$UC" "missing tools: ${missing[*]}"
    exit 77
  fi
}

# Local helm or, without it, the alpine/helm image (only good for the static tests: it does not see the cluster).
helm_static() {
  if command -v helm >/dev/null 2>&1; then helm "$@"; return; fi
  local base
  base=$(cd "$HERE/.." && { pwd -W 2>/dev/null || pwd; })
  docker run --rm -v "$base:/c" alpine/helm:3.19.0 "$@"
}

# Path of the chart as helm_static sees it (inside the container when there is no local helm).
chart_path() { if command -v helm >/dev/null 2>&1; then echo "$CHART"; else echo /c/taba; fi; }
ci_path()    { if command -v helm >/dev/null 2>&1; then echo "$CI/$1"; else echo "/c/taba/ci/$1"; fi; }

# ---- cluster -------------------------------------------------------------------------------------

K() { kubectl ${KCTX:+--context "$KCTX"} "$@"; }
H() { helm ${KCTX:+--kube-context "$KCTX"} "$@"; }

cluster_up() {
  need kubectl helm
  if [ -n "${TABA_TEST_CONTEXT:-}" ]; then KCTX=$TABA_TEST_CONTEXT; return; fi
  need kind docker
  if ! kind get clusters 2>/dev/null | grep -qx "$CLUSTER"; then
    log "creating kind cluster $CLUSTER"
    kind create cluster --name "$CLUSTER" --wait 120s >&2 || { fail "kind create cluster"; exit 1; }
  fi
  KCTX="kind-$CLUSTER"
  local img
  for img in ${TABA_TEST_LOAD:-}; do kind load docker-image "$img" --name "$CLUSTER" >&2; done
}

ns_fresh() {
  K delete ns "$NS" --ignore-not-found --wait=true >/dev/null 2>&1
  K create ns "$NS" >/dev/null
}

cleanup() {
  [ "${TABA_TEST_KEEP:-0}" = 1 ] && return
  [ -n "${KCTX:-}" ] || return
  H uninstall "$REL" -n "$NS" --wait >/dev/null 2>&1 || true
  K delete ns "$NS" --ignore-not-found --wait=false >/dev/null 2>&1 || true
}

# install values.yaml [helm args...]
install() {
  local values=$1; shift
  log "helm install ($(basename "$values"))"
  H upgrade --install "$REL" "$CHART" -n "$NS" -f "$values" --set "image.tag=$TAG" "$@" --wait --timeout "${TABA_TEST_TIMEOUT:-10m}" >&2
}

# Release "taba" + chart "taba" → the name is not repeated (helper taba.fullname).
fullname() { echo "$REL"; }
pod0()     { echo "$(fullname)-0"; }

# wait_nodes N  → waits for the StatefulSet to have N ready pods
wait_nodes() {
  local n=$1 t=${2:-600} i
  for ((i = 0; i < t; i += 5)); do
    local ready
    ready=$(K -n "$NS" get sts "$(fullname)" -o jsonpath='{.status.readyReplicas}' 2>/dev/null)
    if [ "${ready:-0}" = "$n" ] && [ "$(K -n "$NS" get sts "$(fullname)" -o jsonpath='{.status.replicas}')" = "$n" ]; then return 0; fi
    sleep 5
  done
  return 1
}

# ops POD PATH  → GET on the pod's operations port (from inside it)
ops() { K -n "$NS" exec "$1" -- wget -qO- "http://127.0.0.1:9090$2"; }

# cluster_healthy → no conditions in /health/cluster?scope=cluster
cluster_healthy() {
  local out
  out=$(ops "$(pod0)" "/health/cluster?scope=cluster") || return 1
  printf '%s' "$out" | grep -Eq '"conditions" *: *\[ *\]'
}

wait_healthy() {
  local t=${1:-300} i
  for ((i = 0; i < t; i += 5)); do cluster_healthy && return 0; sleep 5; done
  return 1
}

secrets_name() { echo "${TABA_SECRETS_NAME:-$(fullname)-secrets}"; }
root_token()   { K -n "$NS" get secret "$(secrets_name)" -o jsonpath='{.data.root-token}' | base64 -d; }

# tcli_up  → starts the "tcli" pod (taba-cli image) pointed at the Service, with the root token
tcli_up() {
  # The root-token file ends with a line break; in the environment variable it breaks the header.
  local tok tokenenv=""
  tok=$(root_token 2>/dev/null | tr -d '\n')
  [ -n "$tok" ] && tokenenv="        - { name: TABA_CLI_TOKEN, value: \"$tok\" }"
  K -n "$NS" delete pod tcli --ignore-not-found --wait=true >/dev/null 2>&1
  K -n "$NS" apply -f - >/dev/null <<YAML
apiVersion: v1
kind: Pod
metadata: { name: tcli }
spec:
  restartPolicy: Never
  enableServiceLinks: false
  terminationGracePeriodSeconds: 1
  containers:
    - name: tcli
      image: rafaelpontani/taba-cli:${CLI_TAG}
      command: ["sleep", "7200"]
      env:
        - { name: TABA_CLI_URL, value: "http://$(fullname):8080" }
${tokenenv}
YAML
  K -n "$NS" wait --for=condition=Ready pod/tcli --timeout=180s >/dev/null
}

# No -i: with stdin open taba-cli reads the body from stdin. To publish through stdin use tcli_in.
tcli() { K -n "$NS" exec tcli -- taba-cli "$@"; }
tcli_in() { K -n "$NS" exec -i tcli -- taba-cli "$@"; }

# publish_n TOPIC N  → publishes N messages {"n":i}
publish_n() {
  local topic=$1 n=$2 i
  for ((i = 1; i <= n; i++)); do
    tcli publish "$topic" "{\"n\":$i}" >/dev/null || return 1
  done
}

# consume_count TOPIC N  → consumes (with ack) up to N messages and prints how many came
consume_count() {
  local topic=$1 want=$2 got=0 out tries=0
  while [ "$got" -lt "$want" ] && [ "$tries" -lt 30 ]; do
    out=$(tcli consume "$topic" --max "$((want - got))" --wait 2 --ack -o raw 2>/dev/null | grep -c '"n"')
    got=$((got + ${out:-0}))
    tries=$((tries + 1))
  done
  echo "$got"
}

summary() {
  printf '\n%s: %d ok, %d failures, %d skipped\n' "$UC" "$PASSED" "$FAILED" "$SKIPPED"
  [ "$FAILED" -eq 0 ]
}

# ---- extra helpers -------------------------------------------------------------------------------

topic_create() { tcli topic create "$1" --type queue >/dev/null 2>&1 || true; }

# winpath DIR → the path Docker understands (Windows/Git Bash) or the path itself (Linux/macOS)
winpath() { cygpath -m "$1" 2>/dev/null || echo "$1"; }

# in_pod POD COMMAND... → runs in the namespace's pod
in_pod() { local p=$1; shift; K -n "$NS" exec "$p" -- "$@"; }

# http_code POD URL [extra wget...] → the HTTP code seen from inside the pod (busybox wget)
http_code() {
  local pod=$1 url=$2; shift 2
  K -n "$NS" exec "$pod" -- wget -S -q -O /dev/null "$@" "$url" 2>&1 | grep -o 'HTTP/[0-9.]* [0-9]*' | tail -n1 | awk '{print $2}'
}

# wait_for SECONDS command... → repeats the command every 5 s until it passes
wait_for() {
  local t=$1 i; shift
  for ((i = 0; i < t; i += 5)); do "$@" >/dev/null 2>&1 && return 0; sleep 5; done
  return 1
}

# watch_sts FIELD FILE → writes each value of the StatefulSet's .status.FIELD to FILE as it changes: a watch, which
# sees every change, not samples that can miss one. Run it with &, then kill $! (exec: $! is kubectl itself).
watch_sts() {
  exec kubectl ${KCTX:+--context "$KCTX"} -n "$NS" get sts "$(fullname)" -w -o "jsonpath={.status.$1}{\"\\n\"}" >"$2" 2>/dev/null
}

# ready_is N → the StatefulSet has exactly N ready pods
ready_is() { [ "$(K -n "$NS" get sts "$(fullname)" -o jsonpath='{.status.readyReplicas}')" = "$1" ]; }

# s3_ls ENDPOINT ACCESS SECRET PATH → lists s3://PATH recursively with the aws-cli (ephemeral pod in the namespace)
s3_ls() {
  K -n "$NS" run "s3ls-$RANDOM" --rm -i --restart=Never --quiet --image amazon/aws-cli:2.27.50     --env "AWS_ACCESS_KEY_ID=$2" --env "AWS_SECRET_ACCESS_KEY=$3" --env AWS_DEFAULT_REGION=us-east-1     --command -- aws --endpoint-url "$1" s3 ls --recursive "s3://$4"
}
