#!/bin/sh
# Inside the container: fetches the client module of the variant (GET, pinned version; TAGS picks the alias file of the
# old client), builds the driver with the version in its SUMMARY and runs it.
mkdir /app && cd /app && cp /repo/connectors/gateway-contract-broker/drivers/amqp/go/*.go .
go mod init gbdriver >/dev/null 2>&1
go get "$GET" >/tmp/get.log 2>&1 || { cat /tmp/get.log; exit 3; }
go build $TAGS -ldflags "-X main.clientVersion=$GET" -o driver . || exit 3
exec ./driver "$@"
