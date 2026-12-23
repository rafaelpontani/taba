---
title: Transactions
summary: "Transactions in Taba: acknowledging and publishing all or nothing, in one call of the client API, in the handlers of the connectors, with the transactional producers of Kafka and with the tx mode of AMQP. The guarantees, how the outcome is found after a failure, the held messages, the stable end of a stream, the coordinator and its log, the limits and the configuration."
type: guide
status: stable
verified-on: 2026-12-23
sources: [crates/taba-node/src/engine/txn/mod.rs, crates/taba-node/src/engine/txn/log.rs, crates/taba-node/src/engine/txn/native.rs, crates/taba-node/src/engine/txn/open.rs, crates/taba-node/src/engine/txn/queues.rs, crates/taba-node/src/engine/txn/generations.rs, crates/taba-node/src/engine/txn/summary.rs, crates/taba-node/src/engine/messages/held.rs, crates/taba-node/src/engine/log/internal.rs, crates/taba-node/src/engine/log/transactional.rs, crates/taba-node/src/storage/log/producers.rs, crates/taba-node/src/http/transactions/mod.rs, crates/taba-node/src/gateway/kafka/apis/transactions.rs, crates/taba-node/src/gateway/amqp/connection/transaction.rs, crates/taba-node/tests/transactions.rs, crates/taba-node/tests/transactions_cluster.rs, connectors/contract/scenarios/core.scn]
---

# Transactions

> Read first: [12-delivery.md](12-delivery.md) and [16-client-api.md](16-client-api.md).

A **transaction** makes several operations take effect **all or none**: the acknowledgement of a message and the messages its processing published, for example. Without it, a program that stops between publishing and acknowledging leaves the output published and the input in the queue, and the next consumer publishes the output again.

Taba has one transaction engine and three ways into it:

| Who uses it | How |
|---|---|
| The client API and the connectors | One call, `POST /transactions` ([below](#one-call)) |
| Kafka clients | The transactional producer (`transactional.id`), Kafka Streams `exactly_once_v2` ([39](39-gateway.md#kafka-transactions)) |
| RabbitMQ clients | `tx.select`, `tx.commit`, `tx.rollback` ([39](39-gateway.md#amqp-transactions)) |

A transaction of the client API can **consume from a queue and publish to a stream**, a FIFO queue and a distributor at the same time.

## With a connector

The recommended form is the handler: what it publishes with the transaction of its context goes out **with the acknowledgement of the message**.

```csharp
await client.ConsumeAsync<Order>("orders", options, async ctx =>
{
    ctx.Transaction.PublishJson("invoices", await InvoiceAsync(ctx.Body));
});   // an exception: nothing is published and the message goes back to the queue
```

A handler that does not touch the transaction is acknowledged as always, and with `Delete = false` the publications go out without the acknowledgement. Outside a handler, the transaction is an object put together in memory:

```csharp
ITabaTransaction tx = client.CreateTransaction();     // memory only; it is born with its id
tx.Ack("orders", message);
tx.PublishJson("invoices", invoice);
TransactionResult result = await tx.CommitAsync();    // Committed or Committing
```

Every connector has it, with the names of its language ([21-connectors.md](21-connectors.md#transactions)); the Rust and C# ones also publish records to a stream and commit the offset of a consumer group in it. The connector repeats a commit that got no answer with the same `id` and the same content, and calling the commit again on the same object is safe.

**The database of the application is outside**: a transaction covers what is in Taba. Make the write to the database idempotent by the message `id`, which does not change between deliveries.

## One call

```http
POST /transactions
{
  "id": "01a2a35e-a375-7b40-a5df-7aae5805e5af",
  "settle": [
    { "topic": "orders", "id": "…", "receiptToken": "…", "action": "ack" }
  ],
  "publish": [
    { "topic": "invoices", "body": {"total": 10} },
    { "topic": "events", "groupId": "customer-7", "body": {"kind": "invoiced"} }
  ],
  "offsets": [
    { "topic": "input", "partition": 0, "consumerGroup": "billing", "receiptToken": "…", "offset": 1201 }
  ]
}
```

- **`settle`**: messages this consumer received, with the `receiptToken` of the delivery. `action` is `ack` (the default), `release` (back to the queue, ready at once) or `deadLetter` (not on a FIFO queue nor on a dead-letter).
- **`publish`**: each item is what the publication on that topic would be, with the fields of [an item of a batch](16-client-api.md#messages-in-batch-post-messagesbatch-ack-and-visibility): a queue, a FIFO queue, a distributor or a stream.
- **`offsets`**: where a consumer group goes on in a partition of a stream, with the `receiptToken` of the last record read and the **next** offset to read.
- **`id`**: a GUID v7 chosen by the caller. Optional, but only a call with an `id` can be repeated safely.

There is no `begin` (D370): nothing stays open on the server between two calls, so a client that stops before the commit leaves nothing to clean up.

| Answer | When |
|---|---|
| `200`, `"status": "committed"` | Committed and applied; `results` has where each publication went |
| `202`, `"status": "committing"` | Committed; the application is taking longer than `write.commit.timeout` and goes on by itself. **Not an error** |
| `409 transaction.aborted` | A message or a lease was no longer this consumer's. Nothing was applied; `details` says which item |
| `409 transaction.id-conflict` | The same `id` with another content |
| `400 transaction.expired` | The `id` is older than `transactions.retention` |
| Another `4xx` | An item is not valid (a topic that does not exist, a body too large, a permission): nothing happened |
| `5xx`, or no answer | **Not known.** Repeat with the same `id` and the same content |

`GET /transactions/{id}` answers what became of it, for `transactions.retention` (1 h): to the token that sent it and to an `admin` token; to any other it is `404 transaction.not-found`. The token needs `consume` on the topics of `settle` and `offsets` and `publish` on the ones of `publish`.

The answer has what became of it (`status`, `results`, `reason`, as in the commit) and also **what is in it** (D389), without the contents of the messages:

| Field | What it is |
|---|---|
| `settle` | The messages received: `topic`, `id` and `action` |
| `offsets` | The consumer groups moved: `topic`, `partition`, `consumerGroup` and the next `offset` |
| `publish` | Only of an aborted one: the `topic` of each publication that did not happen. The others are in `results` |

The items come in the order of the request, so the `settle[1]` of a `reason` is the second one of `settle`. One that ended before the node was updated does not have its offsets, nor what it asked for if it was aborted.

### The list

`GET /transactions?limit=50` (1 to 200) shows an `admin` token the last transactions of the cluster, whoever sent them: native, RabbitMQ and Kafka (D388). What is in progress comes first, the oldest on top, and is never cut by `limit`; then what ended, the newest on top.

| Field | What it is |
|---|---|
| `id` | The `id`, or the `transactional.id` of a Kafka producer |
| `origin` | `native`, `amqp` or `kafka` |
| `status` | `open` (Kafka only: the producer has not ended it), `committing`, `aborting`, `committed` or `aborted` |
| `startedAt`, `expiresAt` | When it began, and when an open one is aborted by itself |
| `topics`, `settled`, `published` | What it touches, or would have touched if it was aborted: the topics, the messages received and the publications (the numbers are not known for Kafka) |
| `reason` | The error code of the item that aborted it |

Each coordinator answers from its memory, so the list costs no disk and goes back as far as `transactions.retention`. The [Transactions tab](20b-cli-ui.md#transactions) of `taba-cli` shows it.

## What is guaranteed

1. **All or none.** Once committed, every operation is applied, whatever node goes down, as long as the cluster comes back with its quorum. Refused or aborted, none is.
2. **One outcome.** The same `id` never has two outcomes, and nothing of it is applied twice (with the limits of FIFO [below](#limits)).
3. **A message in a transaction is delivered to nobody else** between the decision and its acknowledgement, even if its invisibility ends in the meantime.
4. **A reader of a stream only sees what was committed**, in the order of the offsets, unless it asks for more.

It is atomic, not simultaneous: the operations are applied within a moment of each other, and a reader of two queues may see one before the other.

## How it works

![The path of a transaction](../diagrams/img/en-US/transaction.svg)

1. **Check.** The node validates every item. The queues a distributor reaches are resolved here and do not change afterwards.
2. **Hold.** Each message of `settle` is **held** (D378): its receipt becomes `txn:<transaction>:<receipt>`, by quorum, so nobody else receives it. A receipt that is no longer valid stops the transaction here. The leases of the partitions in `offsets` are renewed.
3. **Decide.** The coordinator writes one record with everything to do. **With that record in the quorum, the transaction is committed** (D376).
4. **Apply.** Publications, acknowledgements and offsets, as many times as it takes: each one is idempotent.

**The coordinator** of a transaction is the node that leads the partition of its `id` in the internal stream `taba.transactions` (16 partitions, compacted, replicated like any stream). The stream is created at the first use, when every node knows it, and never appears in a list, a metric or the S3 bucket. When a coordinator goes down, the next one asks **every** member how far its log goes before it leads (D384), so a decision is never lost; it reads the decisions back and finishes them.

**A held message whose deadline passes is not delivered**: its owner asks the coordinator. Committed, it is acknowledged; unknown, an abort is **written first** (D377) and then the message goes back to the queue with its original receipt. If the coordinator cannot be reached, the message waits: a delay is preferred to a duplicate (D374).

### In a stream

The records of a transaction go to the log with a **marker** after them (`COMMIT` or `ABORT`), the control batch of Kafka (D379). The **stable end** of a partition is the offset of the first record of the oldest transaction still open.

| Reader | What it gets |
|---|---|
| Client API, consumer groups, AMQP | Up to the stable end, with no aborted record and no marker |
| Client API with `isolation=uncommitted` | Up to the confirmed end, aborted records included, with no marker |
| Kafka `read_committed` | Up to the stable end, with the list of the aborted transactions |
| Kafka `read_uncommitted` | Up to the confirmed end, the batches as they are on disk |

A marker takes an offset, so **offsets have gaps** in a stream with transactions: use the `nextOffset` of the answer, never "the last plus one". A stream nobody writes to in a transaction does not change.

## Configuration

| Key | Default | What it is |
|---|---|---|
| `transactions.max-operations` | 1000 | Operations of a transaction; a distributor counts one per queue and stream it reaches |
| `transactions.max-bytes` | 5 MB | The bodies of a transaction together |
| `transactions.timeout.default` | 60 s | How long an AMQP commit waits for its outcome |
| `transactions.timeout.max` | 15 min | The largest `transaction.timeout.ms` a Kafka producer may ask for |
| `transactions.retention` | 1 h | How long the outcome of an `id` is remembered |
| `transactions.producer-id.expiration` | 24 h | A producer idle for this long is forgotten by a partition |
| `transactions.transactional-id.expiration` | 7 d | An idle `transactional.id` is forgotten |

Details in [22-configuration.md](22-configuration.md#transactions). The metric `taba.transactions` counts the decided ones by outcome, and the events `taba.transaction.*` are in the log ([13-observability.md](13-observability.md)).

## Limits

- **FIFO queues deduplicate for `fifo.dedup.window`** (300 s). If the application of a committed transaction stops for longer than that (a quorum lost for minutes), a FIFO publication may be repeated.
- **A held message waits for its coordinator.** With the coordinator's partition without a primary, the messages held by its transactions are not delivered until it has one.
- The `ttl` of a held message still counts: it can expire, and its acknowledgement then has no effect.
- **While a node of a version without transactions is in the cluster**, `POST /transactions` is `409 cluster.conflict` with `Retry-After`. Finish the update first.
- **S3**: the bucket gets only what was committed, as plain records. After a restore there is no open transaction, and a Kafka client with `read_uncommitted` that reads from the bucket does not get the aborted records. The queues and the streams are not restored to the same instant (PRB-179).
- An open transaction holds back every reader of the partitions it touches, until it ends or its time is up.
- Volatile queues take part, with the durability they have: what is in memory goes with the node.

## Sources and evidence

- `crates/taba-node/src/engine/txn/` (the coordinator), `crates/taba-node/src/engine/messages/held.rs` (held messages), `crates/taba-node/src/engine/log/transactional.rs` and `crates/taba-node/src/storage/log/producers.rs` (streams), `crates/taba-node/src/http/transactions/mod.rs` (the routes).
- Use cases `UC-TRX-001` to `UC-TRX-026`, `UC-GTW-060` to `UC-GTW-065`, `UC-CNT-049`, `UC-CNT-050` and `UC-CLI-060` to `UC-CLI-073` in [26a](26a-implemented-use-cases.md); tests in `crates/taba-node/tests/transactions.rs`, `crates/taba-node/tests/transactions_cluster.rs`, `crates/taba-node/tests/gateway_kafka.rs` and `crates/taba-node/tests/gateway_amqp.rs`, the `transaction` lines of `connectors/contract/scenarios/core.scn` in the eight connectors, and `reference/transactions.scn` and `reference/tx.scn` of `connectors/gateway-contract-broker/` with the native clients.
