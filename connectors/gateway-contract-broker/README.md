# Broker gateway contract tests (AMQP 0-9-1)

The native clients of a broker protocol, in each language and version of the suite, run the same scenario files against
one Taba node with the gateway of that protocol on, and against the real broker the protocol comes from. Today the
protocol is **AMQP 0-9-1** and the reference is **RabbitMQ**; the protocol is a parameter (`--protocol`), so a new one
(MQTT, with Mosquitto as its reference) adds a folder under `protocols/`, `scenarios/` and `drivers/` and changes
nothing here. The gateway itself is described in [doc/en-US/39-gateway.md](../../doc/en-US/39-gateway.md#amqp-0-9-1).
The SQS and SNS suite is a separate one: [../gateway-contract/README.md](../gateway-contract/README.md).

```
run.sh                        --protocol amqp | --expect-fail | --target reference | the normal run; languages and --variant filter
lib.sh                        Docker network, the node (gateway on, tokens) or the reference, the judgment of the logs
protocols/amqp/reference.sh   RabbitMQ 3.13 and 4.4, pinned by digest
scenarios/amqp/reference/     how RabbitMQ behaves: runs on Taba and on RabbitMQ, every version, no line skipped
scenarios/amqp/taba/          only Taba's (auth, limits of queues, routing and dead-letter, the native consumer)
drivers/amqp/<language>/      one driver per language, each with its variants and build-and-run.sh
```

## Drivers and versions

| Language | Client | Variants |
|---|---|---|
| C# | `RabbitMQ.Client` | `current` 7.x (asynchronous only), `old` 6.x (synchronous) |
| Java | `com.rabbitmq:amqp-client` | `current` 5.x, `old` 4.x |
| Rust | `lapin` | `current` |
| Go | `rabbitmq/amqp091-go`, `streadway/amqp` | `current`, `old` (abandoned, still in production) |
| Python | `pika` | `current`, `old` |
| Node.js | `amqplib` | `current`, `old` |

Every dependency is pinned (D226): images by digest, packages by lock file with hashes (`packages.lock.json`,
`Cargo.lock`, `go.sum`, `pip --require-hashes`, `npm ci`), Maven by checksum. Automatic reconnection of the clients
is off: a closed connection is reopened by the driver on the next line.

## The scenario language

One operation per line, `operation key=value ... => expected`. `{p}` is the prefix of the run, so runs never share
names. The operations (`declareQueue`, `declareExchange`, `bindQueue`, `publish`, `get`, `consume`, `ack`, `nack`,
`purgeQueue`, `deleteQueue`, `useCredentials`, ...) and the fields they compare (`body`, `redelivered`, `routingKey`,
`exchange`, `header_<name>`, `prop_<name>`, `returned`, `confirmed`, `messages`, `consumers`) are the same in every
driver. **A refusal compares the code and who closed:** `=> error=406 closed=channel`. A change to an operation goes
to the six drivers in the same change.

## Targets

- **Normal run** (`run.sh`): every line of `scenarios/amqp/reference/` and `scenarios/amqp/taba/` must pass on a Taba
  node built from this commit (`TABA_IMAGE`, default `taba:local`), in every language and variant; then each language
  publishes what the next one reads (`cross-*`), and a native Taba consumer reads what the clients published.
- **Reference** (`--target reference`): `scenarios/amqp/reference/` on the real RabbitMQ, every pinned version, no
  line skipped. A line that fails there is a wrong test. A difference of Taba goes to `scenarios/amqp/taba/limits-*.scn`,
  never loosens `reference/`.
- **Red run** (`--expect-fail`): every line of every driver must fail because nothing answers (`CONNECT`); a driver
  that does not build, aborts or skips a line fails the run. "The port does not open with the gateway off" is in
  `crates/taba-node/tests/gateway_amqp.rs`.

## Run it

Needs Docker (on Windows, Git Bash).

```
connectors/gateway-contract-broker/run.sh                          # everything on Taba
connectors/gateway-contract-broker/run.sh --target reference       # the reference, RabbitMQ 3.13 and 4.4
connectors/gateway-contract-broker/run.sh go node --variant old    # some languages, one variant
GW_FILES="reference/queues.scn taba/auth.scn" connectors/gateway-contract-broker/run.sh
```

The logs of each driver run are in `.out/<run>/`. In CI the job `gateway-contract-broker`
(`.github/workflows/contract-gateway-broker.yml`) runs the reference and the Taba targets on pull requests to `release`.
