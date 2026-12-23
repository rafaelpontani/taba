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
scenarios/kafka/taba/         only Taba's (the native consumer)
drivers/kafka/<language>/     one Kafka driver per language
ecosystem.sh, ecosystem/      Kafka Connect, Schema Registry and Kafka Streams against Taba or Apache Kafka (below)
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
compress only on the lines that ask for it (`compression=gzip|snappy|lz4|zstd`; kafkajs gets its snappy, lz4 and zstd
codecs from the driver).

## The scenario language

One operation per line, `operation key=value ... => expected`. `{p}` is the prefix of the run, so runs never share
names. The operations (`declareQueue`, `declareExchange`, `bindQueue`, `publish`, `get`, `consume`, `ack`, `nack`,
`purgeQueue`, `deleteQueue`, `useCredentials`, ...) and the fields they compare (`body`, `redelivered`, `routingKey`,
`exchange`, `header_<name>`, `prop_<name>`, `returned`, `confirmed`, `messages`, `consumers`) are the same in every
driver. **A refusal compares the code and who closed:** `=> error=406 closed=channel`. `directReply queue= body=` is a
request and its answer with direct reply-to on one channel (`rpc.scn`): the driver consumes `amq.rabbitmq.reply-to`,
publishes the request with that `reply_to` and correlation id `rpc-1`, takes it from the queue as a server would,
answers `re:<body>` to the `reply_to` it carries and reads the answer (`replyTo`, `reply`, `correlation`). `txSelect`, `txCommit` and `txRollback` are the transactions of a channel
(`tx.scn`). A change to an operation goes to the six drivers in the same change.

The Kafka scenarios use their own operations: `createTopic`, `describeTopic`, `createPartitions`, `deleteTopic`,
`produce` (`partition`, `key`, `value`, `headers=a:x,b:y`, `compression`), `fetch` (by partition and offset, no
group), `listOffset` (`at=earliest|latest`), `groupConsume` (subscribe, read `count` records, commit, leave; the
values compared sorted), `committed`, and the administration of `admin.scn`: `describeConfig` and `alterConfig` (a
topic's configuration, with the admin client of each language), `listGroups` (`listed=yes` when the group is in the
list) and `describeGroup` (`state`, `members`). A refusal is the Kafka error name: `=> error=TOPIC_ALREADY_EXISTS`; each
driver turns its client's error into that name. The transactions (`transactions.scn`): `txnBegin name= id=` opens the
producer `name` with the `transactional.id` the first time and begins a transaction, `txnProduce`, `txnCommit` and
`txnAbort` go on with it, `txnTransform` consumes, produces and commits the offsets in one transaction, and `fetch` takes
`isolation=read_committed|read_uncommitted`. `committed ... stable=yes` waits for the
offset, because Kafka answers the end of a transaction before its control records are written. A producer that lost its `transactional.id` to another is `=> error=FENCED`. `describeTopic` is retried for up to 10 seconds, because Kafka spreads
metadata to its parts after a create or a delete.

## Targets

- **Normal run** (`run.sh`): every line of `scenarios/amqp/reference/` and `scenarios/amqp/taba/` must pass on a Taba
  node built from this commit (`TABA_IMAGE`, default `taba:local`), in every language and variant; then each language
  publishes what the next one reads (`cross-*`), and a native Taba consumer reads what the clients published.
- **Reference** (`--target reference`): `scenarios/amqp/reference/` on the real RabbitMQ, every pinned version, no
  line skipped. A line that fails there is a wrong test. A difference of Taba goes to `scenarios/amqp/taba/limits-*.scn`,
  never loosens `reference/`. `delayed.scn` needs the `rabbitmq_delayed_message_exchange` plugin: the reference
  downloads it (checked by its sha256) and runs the file only on the RabbitMQ versions that have a release of the plugin.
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

The logs of each driver run are in `.out/<run>/`.

## Kafka Connect, Schema Registry and Kafka Streams

`ecosystem.sh` does with the Kafka gateway what an operator does with Kafka Connect and a schema registry (D351, D367):
Apache Kafka's own Connect worker in distributed mode (the 4.1 image of the reference, with its file connectors) and the
Confluent Schema Registry, both pinned by digest, with the target as their only Kafka over SASL/PLAIN. `ecosystem/check.js`
checks, through their REST APIs and waiting for each state (never a fixed time): a schema registered, the same schema
with the same id, a compatible change as version 2, an incompatible one refused (`409`); a file source and a file sink
connector `RUNNING` and the sink's file equal to the source's; and, after the worker restarts, its connectors read back
from the compacted topics and running again.

`ecosystem/Streams.java` is a Kafka Streams application (the libraries of the same Kafka image) that counts words, with a
repartition topic and a changelog. It is killed (`SIGKILL`) in the middle of its work and started again, once with
`at_least_once` and once with `exactly_once_v2`: with the second, the output read with `read_committed` has the counts of
each word with none repeated and none missing. Every check must pass on both targets.

```
connectors/gateway-contract-broker/ecosystem.sh                       # against one Taba node (TABA_IMAGE, default taba:local)
connectors/gateway-contract-broker/ecosystem.sh --target reference    # against Apache Kafka 4.1: proves the checks right
connectors/gateway-contract-broker/ecosystem.sh --keep                # leave the containers running at the end
```

In CI the job `gateway-contract-broker`
(`.github/workflows/contract-gateway-broker.yml`) runs the reference and the Taba targets of both protocols on pull requests to `release`, and `ecosystem.sh` on both
Kafka targets.
