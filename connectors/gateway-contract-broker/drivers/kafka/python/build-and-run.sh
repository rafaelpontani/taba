#!/bin/sh
# Inside the container: installs the kafka-python of the variant (REQUIREMENTS) with --require-hashes, so pip takes
# exactly the version and the file listed there, and runs the driver.
pip install -q --disable-pip-version-check --require-hashes -r "/repo/connectors/gateway-contract-broker/drivers/kafka/python/$REQUIREMENTS" >/dev/null 2>&1 || { echo "pip install failed: $REQUIREMENTS" >&2; exit 3; }
exec python /repo/connectors/gateway-contract-broker/drivers/kafka/python/driver.py "$@"
