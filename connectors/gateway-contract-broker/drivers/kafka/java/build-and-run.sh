#!/bin/sh
# Inside the container: resolves kafka-clients at CLIENT_VERSION with Maven, compiles the driver with javac and runs it.
# The plugin goes by its full coordinates and version (KI-040), and the drivers in parallel lock each artifact of the shared
# local repository with a file, as in the AWS suite.
mkdir /app && cd /app && cp -r /repo/connectors/gateway-contract-broker/drivers/kafka/java/src /repo/connectors/gateway-contract-broker/drivers/kafka/java/pom.xml .
mvn -q -B -Dclient.version="$CLIENT_VERSION" \
  -Daether.syncContext.named.factory=file-lock -Daether.syncContext.named.nameMapper=file-gav \
  org.apache.maven.plugins:maven-dependency-plugin:3.11.0:build-classpath -Dmdep.outputFile=cp.txt >/tmp/mvn.log 2>&1 || { tail -15 /tmp/mvn.log; exit 3; }
mkdir out
javac -nowarn -cp "$(cat cp.txt)" -d out src/*.java 2>&1 | grep -v '^Note' | head -30
exec java -cp "out:$(cat cp.txt)" Main "$@"
