#!/bin/sh
# Inside the container: builds the driver with the crates of Cargo.lock (--locked; rdkafka-sys builds librdkafka from
# source) and runs it. The target folder is a volume, so the next runs do not build librdkafka again.
mkdir /app && cd /app && cp -r /repo/connectors/gateway-contract-broker/drivers/kafka/rust/src /repo/connectors/gateway-contract-broker/drivers/kafka/rust/Cargo.toml /repo/connectors/gateway-contract-broker/drivers/kafka/rust/Cargo.lock .
CARGO_TARGET_DIR=/cache cargo build --release --locked -q >/tmp/build.log 2>&1 || { grep -E '^(error|warning)' -A8 /tmp/build.log | head -60; tail -20 /tmp/build.log; exit 3; }
exec /cache/release/gbdriver "$@"
