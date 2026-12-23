# Connector contract tests

The same scenario, run against a real Taba by **every connector** (C#, Java, Node.js, Python, Rust, Go, PHP and Ruby), through a small *driver* written in the connector's own language. The scenario is data, not code, so the contract is written once and each connector proves it.

```
connectors/contract/run.sh                # all eight, then the eight talking to each other
connectors/contract/run.sh node python    # only these (no cross-language step)
connectors/rust/contract/run.sh stream    # one connector, the stream scenario
connectors/node/contract/run.sh           # one connector alone (starts its own node)
```

Needs Docker. `run.sh` starts **one Taba node** from the image `taba:local` (built from the root `Dockerfile` if it does not exist; `TABA_IMAGE=rafaelpontani/taba:latest` uses a published one) in the one-node profile (`replication.factor=1`, no TLS, a development token), on its own Docker network. Each driver then runs **in the container of the oldest runtime the connector supports** (Node 18, Python 3.9, JDK 11, .NET 8 SDK, current Rust, Go 1.7, PHP 5.6, Ruby 2.1), reaching the node by name. Everything is removed at the end (`--keep` leaves the node).

## What it checks

| Scenario | What |
|---|---|
| `scenarios/core.scn` (every connector) | topics (create, get, list, update, delete, the `404`/`409`/`400` errors); create or update with `PUT` (the outcome, what is left out going back to the default, `topic.immutable-mismatch`, `recreate` `if-empty` and `always`) and the `DELETE` with `ifEmpty`; publish, consume, `changeVisibility`, `ack`; the same in batch (one result per item, a bad item or an old receipt failing alone, the order of a FIFO group); text with accents, JSON and bytes coming back byte for byte; FIFO (duplicate reported, order inside a group); distributor; consuming with a handler (deleted, failed, kept, **invisibility renewed** while a slow handler holds the message); `subscribe` (acknowledges what the handler accepted, gives back what it refused); a **long polling cancelled** from outside; a wrong token and a refused connection (`client.network`) |
| `scenarios/stream.scn` (the connectors that have streams: Rust and C# so far, D294) | stream topics (doc 53): create with partitions and the `400`s; one record with key, headers, partition and `acks` (`leader`, `none`); a JSON batch with a partition per item; the partition of a key computed by the connector (murmur2) is the one the server chose; reading by partition and offset, `from=earliest`, `416 stream.offset-out-of-range` and the `partition` a stream of several needs; the idempotent producer (RecordBatch bytes numbered by the connector, the same batch sent again answered `200` with `duplicate` and the same offsets, a gap `409 stream.out-of-order-sequence`); a consumer group (the member's partitions, a commit through the ack route, `PUT /offsets` back to the start, the receipt of an ended lease `409 message.stale-receipt`, `autoCommit`, leaving the group) and each partition's committed offset |
| `scenarios/cross-*.scn` (all eight together) | `setup` creates one queue per connector and a distributor over them; every connector **publishes** a text with accents, a JSON and bytes to the distributor; every connector **drains its own queue** and finds what each of the eight published, exactly |

A line the connector cannot do is printed as `SKIP`, never silently ignored (today: `cancelConsume` in Rust, whose client is synchronous and has no cancellation, and the `slow` mode of `handle` in PHP, which runs one thread and cannot renew the invisibility while a handler runs; the PHP driver takes the message out of the queue before printing the `SKIP`, so the next lines still hold).

Not covered, because one node cannot show it: `503` and the retries with a node going down, and the cluster behaviour. That is `docker/validate.sh` with `taba-cli` and the chaos run (`docker/cluster.sh` has `taba_kill`), and the retry rules have their unit tests in each connector.

## The scenario language

One operation per line; `#` starts a comment.

```
op key=value key=value ... [as=name] [=> expectation expectation ...]
```

- **Values** have no spaces: `%20` is a space and any `%XX` run is a UTF-8 byte sequence (`caf%C3%A9`). The decoding applies to what is written in the file, never to what a variable brings.
- **Variables:** `{p}` is the prefix of the run (it makes topic names unique), `{lang}` is the connector, and `$name.field` is a field of the result of an earlier line stored with `as=name`.
- **Expectations** after ` => `: `key=value` (equal), `key=*` (not empty), `key~value` (contains). `error=<code> status=<n>` expects the call to fail with that API error; a line that fails when it should not, or succeeds when an error was expected, fails.
- **Any operation** accepts `url=`, `token=` and `attempts=` to use another client (another address, another token, another number of attempts).

| Operation | Parameters | Result fields |
|---|---|---|
| `createTopic` | `name type fifo prefixes tags ttl maxDeliveries maxMessageBytes idleTimeout volatile` (lists: `a,b`; tags: `k:v,k:v`) | `id name type fifo volatile raw` |
| `getTopic` | `name` | same |
| `listTopics` | `name` (prefix) | `count names` (sorted) |
| `updateTopic` | `name prefixes tags idleTimeout ttl maxDeliveries maxMessageBytes` (`null` = back to the server default) | same as `createTopic` |
| `createOrUpdateTopic` | the parameters of `createTopic` and `recreate` (`if-empty` or `always`) | the fields of `createTopic` and `outcome` (`created`, `updated` or `recreated`) |
| `deleteTopic` | `name [ifEmpty=true]` | |
| `publishText` / `publishJson` / `publishBytes` | `topic body` / `topic body` (raw JSON) / `topic base64 [contentType]`; all: `groupId deduplicationId fifo` | `id duplicate matched` |
| `consume` | `topic max wait visibility` | `count bodies` and, of the first message, `id receiptToken deliveryCount contentType body` |
| `ack` | `topic id receipt` | |
| `changeVisibility` | `topic id receipt seconds` | `id invisibleUntil` |
| `publishBatch` | `topic texts` (one text per item) `[groupId] [bad=true]` (`bad` adds an item with an invalid content type) | `count statuses` (the `status` of each item, in order) |
| `settleBatch` | `topic max wait visibility action` (`ack` or `visibility` with `seconds`) `[stale=true]`: consumes, then acks or changes the invisibility of what came in one batch; `stale` gives the first one back and takes it again first, so its receipt is old | `count statuses` |
| `transaction` | `[to texts]` (one text per message published to `to`) `[topic max wait visibility action]` (`ack`, `release` or `deadLetter`: consumes from `topic` and settles what came) `[stale=true]` (as in `settleBatch`) `[twice=true]` (commits it again, with the same id) | `id status count` (publications) `known` (the status asked for by the id afterwards) |
| `handle` | `topic mode max wait visibility [hold] [publishTo]`; mode `ok`, `fail`, `keep` or `slow`; `publishTo`: the handler publishes the message's text there, in its transaction | `handled failed bodies leaseLost` |
| `subscribe` | `topic count timeout visibility [failFirst=true]` | `count bodies` |
| `cancelConsume` | `topic after` | `cancelled fast` |
| `drain` | `topic count timeout` | `count bodies` (sorted) |
| `createStream` | `name partitions ttl maxBytes` | the fields of `createTopic` and `partitions` |
| `partitionOf` | `key partitions` (computed by the connector, no call) | `partition` |
| `publishRecord` | `topic body` (raw JSON) `[groupId] [partition] [headers=k:v,...] [acks]` | `status partition offset id` |
| `publishRecords` | `topic texts [groupId] [partition] [headers] [acks]` (a JSON batch) | `count statuses` |
| `produce` | `topic texts [groupId] [partition]`: a new idempotent producer sends them | `batches` and, of the first batch, `status partition base last duplicate` |
| `newProducer` | `topic` | `id` |
| `produceRaw` | `topic partition producer sequence texts`: one RecordBatch with that producer and sequence | `status partition base last duplicate` |
| `readPartition` | `topic [partition] [offset | from] [max] [wait]` | `count bodies nextOffset` and, of the first record, `id offset partition receiptToken header.<name>` |
| `consumeGroup` | `topic group member [reset] [autoCommit] [max] [wait]` | the fields of `readPartition` (no `nextOffset`) and `partitions` |
| `resetOffsets` | `topic group to` | `offsets` (`partition:offset,...`) |
| `leaveGroup` | `topic group member` | |
| `partitions` | `topic group` | `count committed` (`partition:offset` of each partition where `group` committed) |

`bodies` is the text of each message separated by `,`; a message whose content type is `application/octet-stream` shows as `b64:<base64>`. `handle` is consuming **with a handler** (`consume_with`, `consumeWith`, `consume(topic, handler)`...), so `slow` only works if the connector renews the invisibility by itself.

A step never sleeps: it waits for a signal. A message that comes back after its invisibility is a `consume` with a longer `wait` (the node answers the long polling the instant the invisibility ends); what must arrive in the end is `drain` with its `timeout`.

## A driver

`connectors/<language>/contract/` holds the driver (`driver.js`, `driver.py`, `ContractDriver.java`, `Program.cs`, `src/main.rs`, `main.go`, `driver.php`, `driver.rb`) and `run.sh`. The driver takes `--url --token --prefix --lang --scenario FILE...`, runs the lines in order and prints `PASS`, `FAIL` (with what differed) or `SKIP` for each one, then `<lang>: N passed, N failed, N skipped`; the exit code is not zero if any line failed. It uses **only the connector's public API**, in the language's own style (a `Promise` and an `AbortSignal` in Node, a `CancelToken` in Python, Ruby and PHP, a `Subscription` in Java, a `CancellationToken` in C#, a `context.Context` in Go). It is not published with the package.

To add an operation: describe it in the table above, add it to every driver (or let a connector `SKIP` it on purpose) and use it in a scenario. To add a connector: a folder `connectors/<language>/contract/` with a driver and a `run.sh` like the others (they all end in `contract_main <language> "$@"` from `lib.sh`), and its name in `run.sh` and in `scenarios/cross-*.scn`.
