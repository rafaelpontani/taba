#!/bin/sh
# Inside the container: restores Confluent.Kafka from packages.lock.json (locked mode: the versions and hashes there) and
# builds and runs the driver.
mkdir /app && cd /app && cp /repo/connectors/gateway-contract-broker/drivers/kafka/csharp/Program.cs /repo/connectors/gateway-contract-broker/drivers/kafka/csharp/gbdriver.csproj /repo/connectors/gateway-contract-broker/drivers/kafka/csharp/packages.lock.json .
dotnet restore --locked-mode -v q >/tmp/restore.log 2>&1 || { tail -15 /tmp/restore.log; exit 3; }
dotnet build --no-restore -c Release -o out -v q -nologo >/tmp/build.log 2>&1 || { grep -E ' error |Build FAILED' /tmp/build.log | sort -u | head -20; exit 3; }
exec dotnet out/gbdriver.dll "$@"
