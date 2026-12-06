#!/bin/sh
# Inside the container: builds the driver with the modules of go.mod and go.sum (franz-go, checked by their hashes) and
# runs it.
mkdir /app && cd /app && cp /repo/connectors/gateway-contract-broker/drivers/kafka/go/main.go /repo/connectors/gateway-contract-broker/drivers/kafka/go/go.mod /repo/connectors/gateway-contract-broker/drivers/kafka/go/go.sum .
go build -mod=mod -o driver . >/tmp/build.log 2>&1 || { cat /tmp/build.log; exit 3; }
exec ./driver "$@"
