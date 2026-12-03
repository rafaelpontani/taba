#!/usr/bin/env bash
# The programs of the tutorials (doc 47 to 51) against a real Taba: each language runs its five programs, in the
# container of its oldest supported runtime (the same as the contract tests), against a node of its own, and each
# output is checked. The tutorials show these files as they are (site/scripts/check-examples.mjs), so what a reader
# copies is what ran here.
#
#   connectors/examples/run.sh                     # all: curl node python ruby php go java csharp rust
#   connectors/examples/run.sh python curl         # only these
#   TABA_IMAGE=rafaelpontani/taba:latest connectors/examples/run.sh
#
# Needs Docker. The node is the one-node profile with no authentication (the tutorials' local install).
set -euo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/../contract/lib.sh"

TUTORIALS=(first-app work-queue pub-sub fifo batches)
ALL=(curl node python ruby php go java csharp rust)

LANGS=()
for arg in "$@"; do
  case "$arg" in
    -h|--help) sed -n '2,11p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    curl|node|python|ruby|php|go|java|csharp|rust) LANGS+=("$arg") ;;
    *) echo "unknown argument: $arg (see --help)" >&2; exit 2 ;;
  esac
done
[ ${#LANGS[@]} -gt 0 ] || LANGS=("${ALL[@]}")

# What each tutorial must print, in this order (the ids change from run to run, so they are not checked).
expected() {
  case "$1" in
    first-app) printf '%s\n' '9001' 'confirmed' ;;
    work-queue) printf '%s\n' 'job-2 failed, it will come back' 'done job-2 (delivery 2)' ;;
    pub-sub) printf '%s\n' 'copied to 2 queues' 'events-billing got' 'events-shipping got' ;;
    fifo) printf '%s\n' 'recognized as a duplicate' 'received debit 10' 'received credit 5' 'received debit 3' ;;
    batches) printf '%s\n' 'published 10 messages in one call' 'all 10 confirmed' ;;
  esac
}

# The file of a tutorial in each language: first-app → first-app.js, first_app.py, FirstApp.java...
file_of() { # file_of <lang> <tutorial>
  local snake="${2//-/_}" camel
  camel="$(echo "$2" | sed -E 's/(^|-)([a-z])/\U\2/g')"
  case "$1" in
    curl) echo "$2.sh" ;;
    node) echo "$2.js" ;;
    python) echo "$snake.py" ;;
    ruby) echo "$snake.rb" ;;
    php) echo "$2.php" ;;
    go) echo "$2" ;;
    java|csharp) echo "$camel" ;;
    rust) echo "$snake" ;;
  esac
}

NODE_NAME="taba-examples-$$"
NETWORK="taba-examples-net-$$"
export TABA_CONTRACT_NETWORK="$NETWORK"

node_down() { docker rm -f "$NODE_NAME" >/dev/null 2>&1 || true; }

# A clean node for each language: the tutorials use fixed names, and a FIFO queue keeps the deduplication ids.
node_up() {
  node_down
  docker run -d --name "$NODE_NAME" --network "$NETWORK" -e TABA_REPLICATION_FACTOR=1 -e TABA_OPERATIONS_PORT=9090 \
    "${TABA_IMAGE:-taba:local}" >/dev/null
  local deadline=$((SECONDS + 90))
  until docker exec "$NODE_NAME" wget -q -O /dev/null http://127.0.0.1:9090/health/ready 2>/dev/null; do
    [ "$SECONDS" -lt "$deadline" ] || { docker logs --tail 30 "$NODE_NAME" >&2; contract_die "the node did not become ready"; }
    sleep 1
  done
}

cleanup() {
  local status=$?
  node_down
  docker network rm "$NETWORK" >/dev/null 2>&1 || true
  return "$status"
}

# Runs every tutorial of a language in one container (one build), each under `timeout`, between marker lines.
#   in_container <lang>   (the program files follow as "tutorial=file" arguments)
in_container() {
  local lang="$1"; shift
  local loop='for pair in "$@"; do t="${pair%%=*}"; f="${pair#*=}"; echo "=== $t"; timeout 180 sh -c "$RUN" sh "$f" 2>&1 || echo "=== FAILED $t"; done'
  case "$lang" in
    curl)
      contract_docker alpine:3.20 connectors/examples/curl -e TABA_URL -e "RUN=bash \"\$1\"" -- \
        sh -c "apk add -q --no-cache bash curl jq >/dev/null && $loop" sh "$@" ;;
    node)
      contract_docker node:18-slim connectors/node -e TABA_URL -e "RUN=node \"examples/\$1\"" -- \
        sh -c "mkdir -p /tmp/nm && ln -s /repo/connectors/node /tmp/nm/taba-client && export NODE_PATH=/tmp/nm && $loop" sh "$@" ;;
    python)
      contract_docker python:3.9-slim connectors/python -e TABA_URL -e PYTHONPATH=/repo/connectors/python \
        -e PYTHONDONTWRITEBYTECODE=1 -e PYTHONIOENCODING=utf-8 -e "RUN=python \"examples/\$1\"" -- sh -c "$loop" sh "$@" ;;
    ruby)
      contract_docker ruby:2.1 connectors/ruby -e TABA_URL -e LANG=C.UTF-8 -e "RUN=ruby -I lib \"examples/\$1\"" -- \
        sh -c "$loop" sh "$@" ;;
    php)
      # The tutorials `require 'vendor/autoload.php'`, as in a Composer project: here it loads the connector's source.
      contract_docker php:5.6-cli connectors/php -e TABA_URL -e "RUN=cd /tmp/app && php \"/repo/connectors/php/examples/\$1\"" -- \
        sh -c "mkdir -p /tmp/app/vendor && echo '<?php require \"/repo/connectors/php/src/autoload.php\";' > /tmp/app/vendor/autoload.php && $loop" sh "$@" ;;
    go)
      # Go 1.7 has no modules: the repository is mounted where GOPATH expects the package.
      docker run --rm --network "$NETWORK" -e TABA_URL -e "RUN=go run \"examples/\$1/main.go\"" \
        -v "$(contract_hostpath "$REPO_ROOT"):/go/src/github.com/rafaelpontani/taba:ro" \
        -w /go/src/github.com/rafaelpontani/taba/connectors/go golang:1.7 sh -c "$loop" sh "$@" ;;
    java)
      contract_docker maven:3.9-eclipse-temurin-11 connectors/java -e TABA_URL \
        -e "RUN=javac -d /tmp/out -cp /tmp/lib \"examples/\$1.java\" && java -cp /tmp/out:/tmp/lib \"\$1\"" -- \
        sh -c "javac -d /tmp/lib \$(find src/main/java -name '*.java') && $loop" sh "$@" ;;
    csharp)
      contract_docker mcr.microsoft.com/dotnet/sdk:8.0 connectors/csharp -v taba-contract-nuget:/root/.nuget \
        -e TABA_URL -e DOTNET_CLI_TELEMETRY_OPTOUT=1 -e DOTNET_NOLOGO=1 \
        -e "RUN=dotnet build -c Release -v q -nologo -p:Example=\"\$1\" -o \"/tmp/out/\$1\" && dotnet \"/tmp/out/\$1/Taba.Client.Examples.dll\"" -- \
        sh -c "cp -r /repo/connectors/csharp /tmp/csharp && find /tmp/csharp -type d \\( -name bin -o -name obj \\) -prune -exec rm -rf {} + && cd /tmp/csharp/examples && $loop" sh "$@" ;;
    rust)
      contract_docker rust:1 connectors/rust -v taba-contract-cargo:/cargo-cache \
        -e CARGO_HOME=/cargo-cache/home -e CARGO_TARGET_DIR=/cargo-cache/target -e TABA_URL \
        -e "RUN=cargo run --release --quiet -p taba-client --example \"\$1\"" -- sh -c "$loop" sh "$@" ;;
  esac
}

# Every expected line, in this order, somewhere in the output.
check_output() { # check_output <tutorial> <output>
  local rest="$2" line
  while IFS= read -r line; do
    case "$rest" in
      *"$line"*) rest="${rest#*"$line"}" ;;
      *) echo "  missing (in this order): $line" >&2; return 1 ;;
    esac
  done < <(expected "$1")
}

trap cleanup EXIT
contract_require_docker
if ! docker image inspect "${TABA_IMAGE:-taba:local}" >/dev/null 2>&1; then
  contract_step "Building the node image (${TABA_IMAGE:-taba:local})"
  docker build -t "${TABA_IMAGE:-taba:local}" "$REPO_ROOT"
fi
docker network create "$NETWORK" >/dev/null
export TABA_URL="http://$NODE_NAME:8080"

FAILED=()
for lang in "${LANGS[@]}"; do
  contract_step "$lang"
  node_up
  pairs=()
  for t in "${TUTORIALS[@]}"; do pairs+=("$t=$(file_of "$lang" "$t")"); done
  output="$(in_container "$lang" "${pairs[@]}" 2>&1)" || true
  for t in "${TUTORIALS[@]}"; do
    # The part of the output between "=== <tutorial>" and the next marker.
    part="$(printf '%s\n' "$output" | awk -v t="$t" '/^=== /{on = ($0 == "=== " t)} on && !/^=== /')"
    if printf '%s\n' "$output" | grep -qx "=== FAILED $t" || ! check_output "$t" "$part"; then
      echo "  $t: FAILED"
      printf '%s\n' "$part" | sed 's/^/    | /'
      FAILED+=("$lang/$t")
    else
      echo "  $t: ok"
    fi
  done
done

contract_step "Result"
if [ ${#FAILED[@]} -gt 0 ]; then
  echo "FAILED: ${FAILED[*]}" >&2
  exit 1
fi
echo "every tutorial program printed what its tutorial says"
