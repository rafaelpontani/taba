#!/bin/sh
# Inside the container: builds the driver against RabbitMQ.Client at CLIENT_VERSION and runs it.
mkdir /app && cd /app && cp /repo/connectors/gateway-contract-broker/drivers/amqp/csharp/*.cs /repo/connectors/gateway-contract-broker/drivers/amqp/csharp/*.csproj .
dotnet build -c Release -o out -p:ClientVersion="$CLIENT_VERSION" -v q -nologo >/tmp/build.log 2>&1 || { grep -E ' error |Build FAILED' /tmp/build.log | sort -u | head -20; exit 3; }
exec dotnet out/gbdriver.dll "$@"
