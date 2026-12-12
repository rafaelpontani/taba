#!/bin/sh
# Inside the container: installs kafkajs and the codecs it lacks (kafkajs-snappy, lz4js) with `npm ci`, which takes
# exactly the versions and the hashes of client/package-lock.json, and runs the driver.
mkdir /app && cd /app && cp /repo/connectors/gateway-contract-broker/drivers/kafka/node/driver.js .
cp /repo/connectors/gateway-contract-broker/drivers/kafka/node/client/package.json /repo/connectors/gateway-contract-broker/drivers/kafka/node/client/package-lock.json .
npm ci --silent --no-audit --no-fund >/tmp/npm.log 2>&1 || { tail -5 /tmp/npm.log; exit 3; }
exec node driver.js "$@"
