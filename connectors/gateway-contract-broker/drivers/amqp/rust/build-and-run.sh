#!/bin/sh
# Inside the container: builds the driver with the versions of Cargo.lock (the target directory is a volume, so later
# runs are incremental) and runs it with the lapin version in its SUMMARY.
apk add -q musl-dev >/dev/null 2>&1
mkdir -p /app && cd /app && cp -r /repo/connectors/gateway-contract-broker/drivers/amqp/rust/src /repo/connectors/gateway-contract-broker/drivers/amqp/rust/Cargo.toml /repo/connectors/gateway-contract-broker/drivers/amqp/rust/Cargo.lock .
export CARGO_TARGET_DIR=/cache/target
cargo build --release --locked 2>/tmp/build.log || { grep -E '^error|-->|^\s+\|' /tmp/build.log | head -60; exit 3; }
version=$(grep -A1 'name = "lapin"' Cargo.lock | tail -1 | cut -d'"' -f2)
exec /cache/target/release/gbdriver --client "lapin-$version" "$@"
