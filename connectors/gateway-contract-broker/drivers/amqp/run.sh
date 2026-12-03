#!/usr/bin/env bash
# Runs the AMQP driver of one language in the container of its toolchain: run.sh <lang> <variant> <driver arguments...>
# (the variants of each language are in drivers/amqp/<lang>/variants). Needs from lib.sh: GW_NETWORK, GW_DOCKER_ENV, REPO_ROOT.
#
# The client versions are pinned here or in the lock files of each driver, and every toolchain image by digest (D226).
# Each driver prints its client version in the SUMMARY.
set -euo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/../../lib.sh"

lang="$1"; variant="$2"; shift 2
inside="/repo/connectors/gateway-contract-broker/drivers/amqp/$lang/build-and-run.sh"

PYTHON_IMAGE="python:3.12-slim@sha256:5b5fe805d367f8f5a359ded6ab2652b7f9a206453ee6ee789c0045ba6ec15016"
GO_IMAGE="golang:1.25@sha256:699337d620559a59b4a2bb298ad59611e535d2ee755a34cf2d2a98f37578dc80"
JAVA_IMAGE="maven:3.9-eclipse-temurin-17@sha256:1a352420f7aba21f5ad08df31bab55f74c013fb491f1ae8ab1dd7ff9ed698584"
DOTNET_IMAGE="mcr.microsoft.com/dotnet/sdk:8.0@sha256:1b955f179b02df4f0eb5fadedaa898cbe44d620a64aab52eec72c8e91d1355b5"
RUST_IMAGE="rust:1-alpine@sha256:8d0e82abfdf9a38071e07cabc5afba4ddbe077631a80e4e742a760c38beadc33"
NODE_IMAGE="node:22-slim@sha256:be979e5523c76fa4d5ca4ebd3099078f220aa47ec39c48ad5b5df9314debd6eb"

case "$lang/$variant" in
  python/current) image=$PYTHON_IMAGE; env=(-e REQUIREMENTS=requirements-current.txt) ;;   # pika 1.5.1
  python/old) image=$PYTHON_IMAGE; env=(-e REQUIREMENTS=requirements-old.txt) ;;           # pika 1.3.2
  node/current) image=$NODE_IMAGE; env=(-e CLIENT_DIR=client-current) ;;                    # amqplib 2.4.3
  node/old) image=$NODE_IMAGE; env=(-e CLIENT_DIR=client-old) ;;                            # amqplib 0.10.9
  go/current) image=$GO_IMAGE; env=(-e GET=github.com/rabbitmq/amqp091-go@v1.17.0 -e TAGS=) ;;
  go/old) image=$GO_IMAGE; env=(-e GET=github.com/streadway/amqp@v1.1.0 -e "TAGS=-tags streadway") ;;
  java/current) image=$JAVA_IMAGE; env=(-e CLIENT_VERSION=5.25.0) ;;
  java/old) image=$JAVA_IMAGE; env=(-e CLIENT_VERSION=4.12.0) ;;
  csharp/current) image=$DOTNET_IMAGE; env=(-e CLIENT_VERSION=7.3.0) ;;
  csharp/old) image=$DOTNET_IMAGE; env=(-e CLIENT_VERSION=6.8.1) ;;
  rust/current) image=$RUST_IMAGE; env=() ;;                                               # lapin 4.13.0 (Cargo.lock)
  *) gw_die "unknown driver: $lang/$variant" ;;
esac

volumes=()
case "$lang" in
  python) volumes=(-v gbpip:/root/.cache/pip) ;;
  node) volumes=(-v gbnpm:/root/.npm) ;;
  # Maven: only the repository in the volume (or TABA_M2_DIR, the folder the CI caches: KI-040), as in the AWS suite.
  java) volumes=(-v "${TABA_M2_DIR:-gbm2}:/root/.m2/repository") ;;
  # NuGet: a cache per container (anonymous volume), as in the AWS suite: drivers in parallel broke a shared restore.
  csharp) volumes=(-v /root/.nuget/packages -e DOTNET_CLI_TELEMETRY_OPTOUT=1 -e DOTNET_NOLOGO=1) ;;
  rust) volumes=(-v gbcargo:/usr/local/cargo/registry -v gbrusttarget:/cache) ;;
  go) volumes=(-v gbgocache:/go/pkg/mod -v gbgobuild:/root/.cache/go-build) ;;
esac

gw_docker "$image" "${volumes[@]}" "${env[@]+"${env[@]}"}" -- sh "$inside" "$@"
