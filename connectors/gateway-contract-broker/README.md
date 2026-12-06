# Broker gateway contract tests (AMQP 0-9-1 and Kafka)

The native clients of a broker protocol, in each language and version of the suite, run the same scenario files against
one Taba node with the gateway of that protocol on, and against the real broker the protocol comes from. The protocols
are **AMQP 0-9-1**, with **RabbitMQ** as its reference, and **Kafka** (`--protocol kafka`), with **Apache Kafka** as its
reference; the protocol is a parameter, so a new one (MQTT, with Mosquitto as its reference) adds a folder under
`protocols/`, `scenarios/` and `drivers/` and changes nothing here. The gateway itself is described in [doc/en-US/39-gateway.md](../../doc/en-US/39-gateway.md#amqp-0-9-1).
The SQS and SNS suite is a separate one: [../gateway-contract/README.md](../gateway-contract/README.md).

```
run.sh                        --protocol amqp|kafka | --expect-fail | --target reference | the normal run; languages and --variant filter
lib.sh                        Docker network, the node (gateway on, tokens) or the reference, the judgment of the logs
protocols/<protocol>/reference.sh   the reference: RabbitMQ 3.13 and 4.4, Apache Kafka 3.9 and 4.1, pinned by digest
protocols/<protocol>/taba.sh  the node's settings for the protocol, the scenario files of each target, the native check
scenarios/amqp/reference/     how RabbitMQ behaves: runs on Taba and on RabbitMQ, every version, no line skipped
scenarios/amqp/taba/          only Taba's (auth, limits of queues, routing and dead-letter, the native consumer)
drivers/amqp/<language>/      one driver per language, each with its variants and build-and-run.sh
scenarios/kafka/reference/    how Kafka behaves: runs on Taba and on Kafka, every version, no line skipped
scenarios/kafka/taba/         only Taba's (a compressed batch is refused, the native consumer)
drivers/kafka/<language>/     one Kafka driver per language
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

### Kafka

| Language | Client | Variants |
|---|---|---|
| C# | `Confluent.Kafka` (librdkafka) | `current` |
| Java | `org.apache.kafka:kafka-clients` | `current` 4.x, `old` 3.x |
| Rust | `rdkafka` (librdkafka, built from source) | `current` |
| Go | `franz-go` | `current` |
| Python | `kafka-python` | `current` |
| Node.js | `kafkajs` | `current` |

The drivers always authenticate with SASL/PLAIN (on Taba the password is a token; the reference has one user) and
never compress (`compression.type=none`), except on the line that checks the refusal.

## The scenario language

One operation per line, `operation key=value ... => expected`. `{p}` is the prefix of the run, so runs never share
names. The operations (`declareQueue`, `declareExchange`, `bindQueue`, `publish`, `get`, `consume`, `ack`, `nack`,
`purgeQueue`, `deleteQueue`, `useCredentials`, ...) and the fields they compare (`body`, `redelivered`, `routingKey`,
`exchange`, `header_<name>`, `prop_<name>`, `returned`, `confirmed`, `messages`, `consumers`) are the same in every
driver. **A refusal compares the code and who closed:** `=> error=406 closed=channel`. A change to an operation goes
to the six drivers in the same change.

The Kafka scenarios use their own operations: `createTopic`, `describeTopic`, `createPartitions`, `deleteTopic`,
`produce` (`partition`, `key`, `value`, `headers=a:x,b:y`, `compression`), `fetch` (by partition and offset, no
group), `listOffset` (`at=earliest|latest`), `groupConsume` (subscribe, read `count` records, commit, leave; the
values compared sorted) and `committed`. A refusal is the Kafka error name: `=> error=TOPIC_ALREADY_EXISTS`; each
driver turns its client's error into that name. `describeTopic` is retried for up to 10 seconds, because Kafka spreads
metadata to its parts after a create or a delete.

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
connectors/gateway-contract-broker/run.sh --protocol kafka        # the Kafka drivers on Taba
connectors/gateway-contract-broker/run.sh --protocol kafka --target reference   # on Kafka 3.9 and 4.1
connectors/gateway-contract-broker/run.sh go node --variant old    # some languages, one variant
GW_FILES="reference/queues.scn taba/auth.scn" connectors/gateway-contract-broker/run.sh
```

The logs of each driver run are in `.out/<run>/`. In CI the job `gateway-contract-broker`
(`.github/workflows/contract-gateway-broker.yml`) runs the reference and the Taba targets of both protocols on pull requests to `release`.
