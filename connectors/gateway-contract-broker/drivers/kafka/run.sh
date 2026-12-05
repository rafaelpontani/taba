#!/usr/bin/env bash
# Runs the Kafka driver of one language in the container of its toolchain: run.sh <lang> <variant> <driver arguments...>
# (the variants of each language are in drivers/kafka/<lang>/variants). Needs from lib.sh: GW_NETWORK, GW_DOCKER_ENV, REPO_ROOT.
#
# The client versions are pinned here or in the lock files of each driver, and every toolchain image by digest (D226).
# Each driver prints its client version in the SUMMARY.
set -euo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/../../lib.sh"

lang="$1"; variant="$2"; shift 2
inside="/repo/connectors/gateway-contract-broker/drivers/kafka/$lang/build-and-run.sh"

PYTHON_IMAGE="python:3.12-slim@sha256:5b5fe805d367f8f5a359ded6ab2652b7f9a206453ee6ee789c0045ba6ec15016"
GO_IMAGE="golang:1.26@sha256:dd1390438221f8eeb6ac8d2c298a22a55a7212a09d2e66bee100f6103e036d62"
JAVA_IMAGE="maven:3.9-eclipse-temurin-17@sha256:1a352420f7aba21f5ad08df31bab55f74c013fb491f1ae8ab1dd7ff9ed698584"
DOTNET_IMAGE="mcr.microsoft.com/dotnet/sdk:8.0@sha256:1b955f179b02df4f0eb5fadedaa898cbe44d620a64aab52eec72c8e91d1355b5"
# Debian, not Alpine: rdkafka-sys builds librdkafka with its configure script and the GNU tools.
RUST_IMAGE="rust:1-bookworm@sha256:e8e9a26557403bec5a37ba8b0c3f57ec0992f984ade7dee820071ab418a86b85"
NODE_IMAGE="node:22-slim@sha256:be979e5523c76fa4d5ca4ebd3099078f220aa47ec39c48ad5b5df9314debd6eb"

case "$lang/$variant" in
  python/current) image=$PYTHON_IMAGE; env=(-e REQUIREMENTS=requirements-current.txt) ;;   # kafka-python 3.0.13
  node/current) image=$NODE_IMAGE; env=() ;;                                               # kafkajs (package-lock.json)
  go/current) image=$GO_IMAGE; env=() ;;                                                   # franz-go (go.sum)
  java/current) image=$JAVA_IMAGE; env=(-e CLIENT_VERSION=4.1.1) ;;
  java/old) image=$JAVA_IMAGE; env=(-e CLIENT_VERSION=3.9.1) ;;
  csharp/current) image=$DOTNET_IMAGE; env=() ;;                                           # Confluent.Kafka (packages.lock.json)
  rust/current) image=$RUST_IMAGE; env=() ;;                                               # rdkafka (Cargo.lock)
  *) gw_die "unknown driver: $lang/$variant" ;;
esac

volumes=()
case "$lang" in
  python) volumes=(-v gbpip:/root/.cache/pip) ;;
  node) volumes=(-v gbnpm:/root/.npm) ;;
  java) volumes=(-v "${TABA_M2_DIR:-gbm2}:/root/.m2/repository") ;;
  csharp) volumes=(-v /root/.nuget/packages -e DOTNET_CLI_TELEMETRY_OPTOUT=1 -e DOTNET_NOLOGO=1) ;;
  rust) volumes=(-v gbcargo:/usr/local/cargo/registry -v gbkrusttarget:/cache) ;;
  go) volumes=(-v gbgocache:/go/pkg/mod -v gbgobuild:/root/.cache/go-build) ;;
esac

gw_docker "$image" "${volumes[@]}" "${env[@]+"${env[@]}"}" -- sh "$inside" "$@"
