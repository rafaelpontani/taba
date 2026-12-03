#!/usr/bin/env bash
# Shared pieces of the broker gateway contract tests (connectors/gateway-contract-broker/README.md): the targets (one Taba
# node with the gateway of a protocol on, or the reference broker of that protocol), the way to run a driver in the
# container of its language, and the rules that tell a good red run from a bad one. The generic part is a copy of
# connectors/gateway-contract/lib.sh, with the same function names and the same output, so that a reader of one suite can
# read the other.
#
# For `source`; it does nothing by itself.

GW_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$GW_DIR/../.." && pwd)"

# Git Bash on Windows converts paths such as /repo.
export MSYS_NO_PATHCONV=1

# The protocol of the run (only amqp today; the MQTT plan adds mqtt). protocols/<protocol>/reference.sh holds its reference.
GW_PROTOCOL="${GW_PROTOCOL:-amqp}"

gw_step() { printf '\n== %s\n' "$*"; }
gw_die() { echo "FAILED: $*" >&2; exit 1; }

# A path Docker accepts as the source of a bind mount (on Windows, C:/...).
gw_hostpath() { (cd "$1" && (pwd -W 2>/dev/null || pwd)); }

gw_require_docker() {
  command -v docker >/dev/null || gw_die "docker not found"
  docker info >/dev/null 2>&1 || gw_die "Docker is not running"
}

GW_NETWORK="${GW_NETWORK:-}"
GW_CONTAINERS=()
GW_TMP=""

gw_network_up() {
  GW_NETWORK="gb-net-$$"
  GW_TMP="$(mktemp -d)"
  docker network create "$GW_NETWORK" >/dev/null
}

gw_down() {
  local status="${1:-$?}"
  if [ "${GW_KEEP:-0}" = "1" ]; then
    echo "kept: containers ${GW_CONTAINERS[*]:-} and network $GW_NETWORK (docker rm -f ...; docker network rm $GW_NETWORK)"
  else
    [ ${#GW_CONTAINERS[@]} -eq 0 ] || docker rm -f "${GW_CONTAINERS[@]}" >/dev/null 2>&1 || true
    [ -z "$GW_NETWORK" ] || docker network rm "$GW_NETWORK" >/dev/null 2>&1 || true
    [ -z "$GW_TMP" ] || rm -rf "$GW_TMP"
  fi
  return "$status"
}

# docker run on the target's network with the repository mounted read-only at /repo.
#   gw_docker <image> [docker options...] -- <command...>
gw_docker() {
  local image="$1"; shift
  local opts=()
  while [ "$1" != "--" ]; do opts+=("$1"); shift; done
  shift
  # shellcheck disable=SC2086  # GW_DOCKER_ENV is a list of -e options on purpose
  docker run --rm --network "$GW_NETWORK" -v "$(gw_hostpath "$REPO_ROOT"):/repo:ro" \
    ${GW_DOCKER_ENV:-} ${opts[@]+"${opts[@]}"} "$image" "$@"
}

# The image of the small Node container that calls the Taba API (the same one the AWS suite uses).
GW_NODE_IMAGE="node:22-slim@sha256:be979e5523c76fa4d5ca4ebd3099078f220aa47ec39c48ad5b5df9314debd6eb"

# ---- the Taba target --------------------------------------------------------------------------------------------------

# A call to the Taba API with the development token, from a throwaway container: gw_taba_api METHOD PATH [JSON]
gw_taba_api() {
  docker run --rm --network "$GW_NETWORK" -e URL="http://$GW_NODE:8080" -e TOKEN="$GW_ADMIN_TOKEN" -e METHOD="$1" -e API_PATH="$2" -e BODY="${3:-}" "$GW_NODE_IMAGE" node -e '
    (async () => {
      const r = await fetch(process.env.URL + process.env.API_PATH, { method: process.env.METHOD,
        headers: { Authorization: "Bearer " + process.env.TOKEN, "Content-Type": "application/json" },
        body: process.env.BODY || undefined });
      process.stdout.write(r.status + " " + (await r.text()));
    })().catch((e) => { process.stdout.write("0 " + e.message); });'
}

GW_NODE=""
GW_ADMIN_TOKEN=""
GW_RUN_ID=""
GW_URI=""            # the URI the drivers connect with, as an application would have it in its configuration
GW_CREDS=()          # name=user:password for the drivers (--cred)

# Creates a Taba token and prints it (the secret shows up only once).
gw_make_token() { # gw_make_token <name> <permissions json> [prefixes json]
  local out
  out="$(gw_taba_api POST /tokens "{\"name\":\"$1\",\"permissions\":$2,\"topicPrefixes\":${3:-[]}}")"
  case "$out" in 20*|201*) ;; *) gw_die "could not create the token $1: $out" ;; esac
  printf '%s' "$out" | sed -n 's/.*"token":"\([^"]*\)".*/\1/p'
}

gw_random() { LC_ALL=C tr -dc 'A-Za-z0-9' </dev/urandom | head -c "$1"; }

# Starts one Taba node with the gateway of the protocol on. The password of the protocol is a Taba token (RMQ-06): the
# drivers get the tokens of scenarios/<protocol>/taba/auth.scn as credentials.
gw_target_taba_up() {
  local image="${TABA_IMAGE:-taba:local}"
  docker image inspect "$image" >/dev/null 2>&1 || { gw_step "Building the node image ($image)"; docker build -t "$image" "$REPO_ROOT"; }
  GW_NODE="gb-taba-$$"
  GW_CONTAINERS+=("$GW_NODE")
  GW_ADMIN_TOKEN="tb_dev.gatewaycontractdevsecret0123456789abcdef"
  gw_step "Starting one Taba node ($image) with gateway.$GW_PROTOCOL on"
  docker run -d --name "$GW_NODE" --network "$GW_NETWORK" \
    -e TABA_REPLICATION_FACTOR=1 -e TABA_CLUSTER_TLS_ENABLED=false \
    -e TABA_AUTH_DEV_TOKEN="${GW_ADMIN_TOKEN#tb_dev.}" -e TABA_OPERATIONS_PORT=9090 \
    -e TABA_GATEWAY_AMQP_ENABLED=true -e TABA_GATEWAY_AMQP_PORT=5672 \
    "$image" >/dev/null
  gw_wait_ready
  GW_RUN_ID="$(date +%m%d%H%M%S)"
  local ok consume prefixed
  ok="$(gw_make_token gb-ok '["publish","consume","create","manage"]')"
  consume="$(gw_make_token gb-consume '["consume"]')"
  prefixed="$(gw_make_token gb-prefixed '["publish","consume","create","manage"]' "[\"gb$GW_RUN_ID\"]")"
  # The user is ignored by the gateway: the name of the token is what the documentation recommends.
  GW_URI="amqp://gb-ok:$ok@$GW_NODE:5672"
  GW_CREDS=("ok=gb-ok:$ok" "anyuser=$(gw_random 8):$ok" "badtoken=gb-ok:tb_$(gw_random 22).$(gw_random 43)"
            "consumeonly=gb-consume:$consume" "prefixed=gb-prefixed:$prefixed")
}

gw_wait_ready() {
  local deadline=$((SECONDS + 90))
  until docker exec "$GW_NODE" wget -q -O /dev/null http://127.0.0.1:9090/health/ready 2>/dev/null; do
    [ "$SECONDS" -lt "$deadline" ] || { docker logs --tail 30 "$GW_NODE" >&2; gw_die "the node did not become ready"; }
    sleep 1
  done
}

# Reads the queue of scenarios/<protocol>/taba/native.scn with the Taba API, the way a native consumer does, and prints "ok"
# if both messages are there, "missing" if the topic does not exist, or what went wrong.
gw_native_check() { # gw_native_check <topic> <lang>
  local out
  out="$(gw_taba_api GET "/topics/$1/messages?maxMessages=10&waitTime=2&visibilityTimeout=30")"
  case "$out" in
    404*) echo missing ;;
    200*) if printf '%s' "$out" | grep -q "native-from-$2" && printf '%s' "$out" | grep -q "caf.*-native-$2"; then echo ok; else echo "unexpected messages: ${out:0:200}"; fi ;;
    *) echo "unexpected answer: ${out:0:200}" ;;
  esac
}

# ---- the reference target -----------------------------------------------------------------------------------------------

# protocols/<protocol>/reference.sh defines gw_reference_versions and gw_target_reference_up <version>.
# shellcheck source=protocols/amqp/reference.sh
source "$GW_DIR/protocols/$GW_PROTOCOL/reference.sh"

# ---- running a driver ------------------------------------------------------------------------------------------------------

# The variants of a language: drivers/<protocol>/<lang>/variants has one name per line.
gw_variants() { grep -v '^#' "$GW_DIR/drivers/$GW_PROTOCOL/$1/variants" | awk 'NF {print $1}'; }

# gw_run_driver <lang> <variant> <prefix> <extra driver args...> -- <scenario files (relative to scenarios/<protocol>/)...>
# Prints the driver output (RESULT lines and SUMMARY).
gw_run_driver() {
  local lang="$1" variant="$2" prefix="$3"; shift 3
  local extra=()
  while [ "$1" != "--" ]; do extra+=("$1"); shift; done
  shift
  local args=(--uri "$GW_URI" --prefix "$prefix" --lang "$lang" --variant "$variant")
  local c f
  for c in ${GW_CREDS[@]+"${GW_CREDS[@]}"}; do args+=(--cred "$c"); done
  for f in "$@"; do args+=(--scenario "/repo/connectors/gateway-contract-broker/scenarios/$GW_PROTOCOL/$f"); done
  GW_DOCKER_ENV=""
  export GW_DOCKER_ENV GW_NETWORK REPO_ROOT GW_PROTOCOL
  "$GW_DIR/drivers/$GW_PROTOCOL/run.sh" "$lang" "$variant" "${args[@]}" ${extra[@]+"${extra[@]}"}
}

# ---- reading the result of a driver --------------------------------------------------------------------------------------------

# The lines of a scenario file that are operations (not blank, not comments).
gw_scenario_lines() {
  local f total=0 n
  for f in "$@"; do
    n="$(grep -cvE '^[[:space:]]*(#|$)' "$GW_DIR/scenarios/$GW_PROTOCOL/$f" || true)"
    total=$((total + n))
  done
  echo "$total"
}

# gw_judge <log> <expected line count> <want: pass|connect> <name>
# pass:    every RESULT line is PASS.
# connect: every RESULT line is CONNECT (the red run: nothing answers), except the control line `useCredentials`,
#          which never talks to the gateway and so is PASS. A line that passes, fails for any other
#          reason, or is missing, makes the run bad, and so does a driver that did not print its SUMMARY.
# Prints a short verdict; returns 0 when the run is as wanted.
GW_CONTROL_OPS='(useCredentials)'
gw_judge() {
  local log="$1" expected="$2" want="$3" name="$4"
  local results pass fail connect control
  results="$(grep -c '^RESULT ' "$log" || true)"
  pass="$(grep -c '^RESULT PASS ' "$log" || true)"
  fail="$(grep -c '^RESULT FAIL ' "$log" || true)"
  connect="$(grep -c '^RESULT CONNECT ' "$log" || true)"
  control="$(grep -cE "^RESULT PASS [^ ]+ $GW_CONTROL_OPS( |\$)" "$log" || true)"
  if ! grep -q '^SUMMARY ' "$log"; then
    echo "  BAD  $name: the driver did not finish (no SUMMARY); the last lines of its log:"
    tail -n 8 "$log" | sed 's/^/        /'
    return 1
  fi
  if [ "$results" -ne "$expected" ]; then
    echo "  BAD  $name: $results lines answered, $expected expected (a line was skipped or repeated)"
    return 1
  fi
  if [ "$want" = pass ]; then
    if [ "$pass" -eq "$expected" ]; then echo "  ok   $name: $pass/$expected lines pass"; return 0; fi
    echo "  BAD  $name: $pass/$expected pass ($fail failed, $connect unreachable)"
    grep -E '^RESULT (FAIL|CONNECT) ' "$log" | head -n 12 | sed 's/^RESULT /        /'
    return 1
  fi
  if [ "$pass" -eq "$control" ] && [ "$connect" -eq $((expected - control)) ]; then
    echo "  red  $name: $connect/$((expected - control)) lines fail because nothing answers ($control control lines do not call the gateway)"
    return 0
  fi
  echo "  BAD  $name: not all red: $((pass - control)) pass, $fail failed for another reason, $connect unreachable"
  grep -E '^RESULT (PASS|FAIL) ' "$log" | grep -vE " $GW_CONTROL_OPS( |\$)" | head -n 12 | sed 's/^RESULT /        /'
  return 1
}
