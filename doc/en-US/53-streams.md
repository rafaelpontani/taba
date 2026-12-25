---
title: Stream topics
summary: "The stream topic type: a partitioned, replicated log in the style of Kafka, next to queues and distributors. Partitions and the murmur2 partitioner, the RecordBatch v2 format on disk, publication (one record, items, batch bytes) with acks and idempotent producers, reading by partition and offset, consumer groups with partition leases and cumulative acks, replication by fetch, the quorum and the confirmed end, the takeover of a new primary, the drain, restarts, retention, metrics and what is not done yet."
type: guide
status: partial
verified-on: 2026-12-25
sources: [crates/taba-node/src/storage/log/mod.rs, crates/taba-node/src/storage/log/batch.rs, crates/taba-node/src/storage/log/segment.rs, crates/taba-node/src/engine/log/mod.rs, crates/taba-node/src/engine/log/calls.rs, crates/taba-node/src/engine/log/consume.rs, crates/taba-node/src/engine/log/fetcher.rs, crates/taba-node/src/engine/log/takeover.rs, crates/taba-node/src/engine/log/groups.rs, crates/taba-node/src/storage/log/producers.rs, crates/taba-node/src/engine/log/internal.rs, crates/taba-node/src/engine/log/transactional.rs, crates/taba-node/src/engine/log/murmur.rs, crates/taba-node/src/engine/log/tier.rs, crates/taba-node/src/storage/log/compact.rs, crates/taba-node/src/cluster/backup/streams.rs, crates/taba-node/tests/backup.rs, crates/taba-node/src/cluster/streams/mod.rs, crates/taba-node/src/http/streams/mod.rs, crates/taba-node/src/http/streams/groups.rs, crates/taba-node/tests/stream_topic.rs, crates/taba-node/tests/stream_cluster.rs, crates/taba-node/src/http/topics/mod.rs, connectors/rust/client/src/client/stream/mod.rs, connectors/csharp/Taba.Client/TabaClient.Streams.cs, connectors/terraform/internal/provider/stream_resource.go]
---

# Stream topics

> Read first: [09-topics.md](09-topics.md) and [16-client-api.md](16-client-api.md).

A **stream** is the third topic type, next to the queue and the distributor: an append-only log, split into **partitions**, where a record is not removed when it is read. Each reader keeps its own position (an **offset**), so many readers, and many **consumer groups**, read the same records independently, again and from any point the retention still keeps. It is the model of Kafka, inside Taba: the same API, the same tokens and the same cluster. Nothing that exists changes for queues and distributors (D287).

## Definition

```json
POST /topics
{ "name": "events", "type": "stream", "partitions": 6, "ttl": 604800, "maxBytes": 10737418240 }
```

| Field | Default | What it is |
|---|---|---|
| `partitions` | `stream.partitions.default` (1) | 1 to 1000. Only grows (`PATCH` with a smaller number is `400`): fewer partitions would move the keys (D308). |
| `ttl` | `retention.ttl.default` | Seconds a record is kept; a whole segment goes when its newest record is older. |
| `maxBytes` | none | The size kept per partition; the oldest segments go above it. |
| `maxMessageBytes` | `message.max-bytes` | The largest record of the JSON API. |
| `cleanupPolicy` | `delete` | `delete`, `compact` or `compact,delete` ([compaction](#compaction)). Does not change after creation. |
| `localTtl` | none | Tiered storage: seconds kept on disk; older records are read from the bucket ([below](#s3-backup-and-tiered-storage)). |
| `localMaxBytes` | none | Tiered storage: bytes kept on disk per partition. |

`partitions`, `maxBytes`, `cleanupPolicy`, `localTtl` and `localMaxBytes` are refused on a queue and on a distributor. In a cluster, a stream is created (or changed) only when every member runs a version that knows the type; otherwise `409 cluster.conflict` with `Retry-After: 5`, as the targets of a distributor (D258).

## Partitions and keys

A record goes to the partition the request names (`partition`), else to the partition of its key, `murmur2(key) & 0x7fffffff % partitions` (the calculation of the Java Kafka client, D288), else to the next partition in turn. The key of the JSON API is the `groupId`. Records of one key keep their order inside their partition.

## Storage

Each partition is a folder `${storage.dir}/<topic>/<partition>/` with segments (`<base offset:020>.log`, `.index`, `.timeindex`) and `partition.meta` (format, topic id, the leader epochs and the recovery point). A `.log` holds Kafka **RecordBatch v2** byte for byte (D291): a batch received from a client is checked (CRC-32C, sizes, producer) and written as it came (a compressed one is first written out without compression, keeping its header, D349), with only its base offset and leader epoch set. On start, what is after the recovery point is read again and a batch cut in the middle is dropped; a bad batch before the recovery point stops the partition (`failed`). The segment closes at `stream.segment.max-bytes` or `stream.segment.max-age`; the indexes get an entry every `stream.index.interval-bytes`. `fsync` only happens when a segment closes, on the drain and, with `stream.flush.interval`, periodically: durability comes from the replicas, as in Kafka.

The **record id** returned and delivered is a GUID v7 built from the timestamp, the partition and the offset, so a record is found again by its id without any table (D291).

## Publication

The same route as a queue, `POST /topics/{topic}/messages`:

- **One record**: the body, as on a queue; `groupId` is the key; `headers` (a JSON object of text values in the query) are the record headers, which only a stream has (D292). Names starting with `taba.` are reserved (`taba.content-type` keeps a media type other than JSON). The answer is `201 {"id", "partition", "offset"}`.
- **Items**: `POST /topics/{topic}/messages/batch`, with `headers` and `partition` per item. The items of each partition become one batch, sent to the partitions' primaries at the same time; each item has its own result.
- **Batch bytes**: `Content-Type: application/vnd.taba.batch` with RecordBatch v2 bytes, the fast path of the connectors. The answer is `201 {"partition", "offsets": [{"base", "last"}]}`.

`acks` chooses how long the answer waits (D299): `quorum` (default: `write.quorum` owners have the batch), `leader` (the primary wrote it) or `none` (`202` before writing; no offsets). `deduplicationId` and `delaySeconds` are `400 validation.not-applicable`.

**Idempotent producers** (D298): `POST /topics/{topic}/producers` gives a `producerId`; the connector numbers its batches per partition (`baseSequence` in the batch header). A batch sent again is written once and answered `200` with `"duplicate": true` and the same offsets; a gap is `409 stream.out-of-order-sequence`. It needs `acks=quorum`. The last five batches of each producer are kept per partition, taken from the log itself as it is written or copied, so a node that takes the partition over knows them; a snapshot (`<offset>.producers`) saves reading the whole log on start. A producer that writes nothing for `transactions.producer-id.expiration` is forgotten.

A **distributor** reaches streams by its prefixes and by exact targets that name a stream (D301): each matching stream gets one record, in the partition of the `groupId`, with `acks=quorum`. The streams count in `topics.distributor.max-targets`. In a batch publication, the records of each partition go in one batch, in the order of the messages.

## Reading by partition

`GET /topics/{topic}/messages?partition=0&offset=120&maxMessages=100&waitTime=5`

`offset` or `from` (`earliest`, `latest` or an RFC 3339 instant) chooses where to start; one partition is required when the stream has more than one. Only the **confirmed** records are read (see below). The answer has `messages` (each with `id`, `partition`, `offset`, `groupId`, `headers`, `publishedAt`), `nextOffset`, and the headers `taba-partition`, `taba-next-offset`, `taba-start-offset` and `taba-end-offset`. With `Accept: application/vnd.taba.batch` the body is the batches as they are on disk. An offset outside the log is `416 stream.offset-out-of-range`, with the limits in the details. A plain read never moves anything.

The records of a [transaction](55-transactions.md#in-a-stream) are read only after it is committed, and the ones of an aborted transaction never; `isolation=uncommitted` reads everything the quorum has. The end of a transaction takes an offset in the log, so there may be **gaps**: go on from `nextOffset`, not from the last offset plus one.

## Consumer groups

`GET /topics/{topic}/messages?consumerGroup=billing&consumerId=worker-1&autoOffsetReset=earliest`

- **Members**: every request registers the member on the primary of partition 0 of the stream; a member that has not asked for `stream.lease.timeout` is gone. The live members, sorted, divide the partitions by position: member `i` of `n` reads every partition `p` with `p % n == i`.
- **Leases** (D293): the member asks each of its partitions' primaries; the primary lends the partition to it until `stream.lease.timeout`, with a **generation** that goes into the `receiptToken` of every record delivered. A partition that left the member's share is given back at its next request. There is no central coordinator.
- **Position**: the primary keeps a cursor per lease (what was delivered) and the **committed offset** per group. A new lease starts from the committed offset, else from `autoOffsetReset` (`earliest`, `latest` by default).
- **Commit** (D297, D309): the ack routes of the queue, `DELETE /topics/{topic}/messages/{id}?receiptToken=…` and `POST /topics/{topic}/messages/ack`, move the group past that record **and every one before it** in its partition. An ack with the token of a lease that ended is `409 message.stale-receipt`. `autoCommit=true` commits, on each read, what the member's previous reads delivered (at least once, as in Kafka): what the last read delivered stays uncommitted until the next read with `autoCommit`.
- `PUT /topics/{topic}/offsets` (`manage`) moves a group to `earliest`, `latest`, an instant or an offset per partition, also backwards, and ends its leases. `DELETE /topics/{topic}/leases/{consumerId}?consumerGroup=…` makes a member leave at once.

A commit asked for (an ack, `PUT …/offsets`, a commit of a Kafka client, a transaction) is answered once `write.quorum` nodes have it (D380), so a node that goes down does not take a group back; what `autoCommit` moves does not wait. The committed offsets are written to `groups.json` in the partition folder every `stream.commit.interval` and go to the replicas with each fetch. A group with no lease and no commit for `stream.group.retention` is forgotten; a replica keeps the groups its primary still reports, so a new primary starts a whole retention for them.

`GET /topics/{topic}/partitions` lists each partition's primary, replicas, first and end offsets and each group's committed offset and lag.

## Compaction

A stream with `cleanupPolicy: compact` (or `compact,delete`) keeps the **last record of each key** (D327), as a compacted Kafka topic: for tables of current state (profiles, settings, the position of a job). Every record needs a key (`groupId`), else `400 validation.required`. A record with a key and **no value** is a **tombstone**: it removes the key. In the JSON API it is `?tombstone=true` with an empty body (only on a compacted stream), and it is read with `"tombstone": true`; in RecordBatch v2 (connectors, Kafka) it is a null value.

Every `stream.compaction.interval`, each node compacts **its own copy** of each partition it holds, up to the confirmed end: it takes the keys of the closed segments (the active segment is left alone) and rewrites the segments that have a record whose key appears again later. Offsets and batch boundaries do not change: a reader sees gaps, never a moved record, and a batch with nothing left stays as a bare header, which reads skip. A tombstone goes in a later pass than the one that applied it, once it is older than `stream.compaction.tombstone-retention`, so a reader that is behind sees the deletion first. One pass remembers up to 1,000,000 keys; the rest goes in the next ones.

`compact,delete` also applies `ttl` and `maxBytes`; `compact` alone refuses them (`400 validation.not-applicable`), and neither takes `localTtl` or `localMaxBytes`. `cleanupPolicy` does not change after creation: a `PATCH` is `400 validation.immutable-field`, and a `PUT` with another one is `409 topic.immutable-mismatch` unless it asks to recreate.

## S3 backup and tiered storage

With the [S3 backup](33-s3-backup.md) on (`backup.s3.bucket`), every stream goes to the bucket; nothing is configured per stream. It is never on the publication path.

- **Who sends** (D328): the primary of each partition. It sends pieces of its log, as on disk, from where the bucket ends to the **confirmed end**, closed by `backup.segment.max-bytes` or `backup.segment.max-age` (the most a total loss takes). The object name says what it covers, `streams/<topic>/<topicId>/<partition>/<first offset>_<last>_<newest timestamp>_<epoch>.seg`, so a node learns what the bucket has from a listing. The groups' committed offsets go to `streams/<topic>/<topicId>/<partition>/offsets.json` every `backup.meta.interval`. A flush (`POST /node/backup/flush`), the drain and a planned stop send what is missing; `GET /node/backup` shows it as `streamPending`.
- **Retention**: the primary deletes from the bucket the oldest objects past `ttl` or `maxBytes` (every `backup.reconcile.interval`); the newest object always stays, because it says where the bucket ends. A stream that is only compacted keeps every object (PRB-149). Deleting the topic deletes its objects.
- **Restore** (D329): before a node leads a partition, after the copy from the other members, it looks at the bucket. When the bucket goes further than every node, it downloads the difference (a tiered stream only what its disk would keep) and the groups' offsets; otherwise it only takes the offsets of the groups it does not know. With S3 known to be down the partition is led with what the cluster has, except during a restore, where the bucket is all there is and the node tries again (`503 stream.primary-unavailable`).
- **Full disk**: above `backup.disk.evict-above`, the oldest closed segments whose records the bucket has leave the disk. A compacted stream keeps its disk. It stops at `backup.disk.evict-to`, reading the usage after each segment of every partition. Nothing is uploaded because the disk is full: what the bucket does not have yet stays.
- **Tiered storage** (D330): with `localTtl` and/or `localMaxBytes`, the disk keeps only the recent records; older closed segments leave it **once the bucket has them**, and their offsets are read from the bucket (the whole object is downloaded, and the last four read stay in memory). Both need the backup (`422 backup.not-configured`) and must be below `ttl` (or `retention.ttl.default`) and `maxBytes`. With S3 down, a read of those offsets is `503 stream.remote-unavailable` with `Retry-After`; the records still on disk are read as always.

The first offset of a partition (`startOffset`, `from=earliest`, `taba-start-offset`) is the oldest the bucket or the disk has.

## Replication and the confirmed end

The partitions are placed by the ring hash, like the blocks of the queues (D306): the owners of the position of `<topic id>:p:<partition>` are the partition's primary and replicas (`replication.factor`). A publication or a read on any node goes to the primary through the cluster port; the data nodes are never exposed to the clients (D305).

The replicas **fetch** (D289): each node keeps one long-polling call to each primary it follows, asking for what its partitions have after their ends. The primary answers at once when something is new, or after `stream.fetch.wait`. The offset a replica asks from says what it already has: with it the primary moves the partition's **confirmed end** (the *high watermark*) to the `write.quorum`-th largest end among the primary and the replicas heard within `stream.replica.lag-max`. Only records before the confirmed end are read, and `acks=quorum` answers when its batch is before it. Each answer also carries the confirmed end and the groups' committed offsets.

Each primary writes with a **leader epoch** (the version of the member table when it began to lead). A replica that has records of an epoch the primary ended earlier cuts its log there first (as Kafka does); a replica behind the primary's retention starts again at the primary's first offset.

## Leadership, joins, drain and restarts

- **Takeover**: a node that becomes a partition's primary (a node that joined, or a replica after the primary left) first asks every member where the partition is (its epoch and end) and copies from the one furthest ahead, so it never leads with less than the cluster has. Until it finishes, a publication on that partition waits, and after `write.commit-timeout` it is `503 stream.primary-unavailable` with `Retry-After`. This differs from the plan (D290: the previous owner would keep leading until the new one caught up), see PRB-136.
- **Drain**: before leaving the ring, the drain waits until the replicas of every partition the node leads have the whole log (within `drain.timeout`) and writes everything to disk; the new primaries take over from them.
- **Restart**: the folders of a stream are not set aside as a life (they have no `_topic.db`): a node that comes back on the same disk finds its partitions where they were and copies only what is missing. A partition the node no longer owns is deleted once its primary has at least what it has.

## Metrics

On the node that leads each partition: `taba.stream.partition.end`, `taba.stream.partition.committed` and `taba.stream.group.lag` (per group), labelled by `messaging.destination.name`, `messaging.destination.partition.id` and `messaging.consumer.group.name` ([13-observability.md](13-observability.md#streams)).

## Deleting a stream

`DELETE /topics/{topic}` removes a stream and every partition, also from the S3 bucket. With `?ifEmpty=true` a stream that still retains records (the log of any partition, on its primary, holds one, confirmed or not) is `409 topic.not-empty` and stays, and `PUT` with `?recreate=if-empty` refuses it in the same way (D395): records leave a stream only through `ttl` and `maxBytes`, so this is what the Terraform and Pulumi providers use while `force_destroy` is off.

## Connectors and tools

- **Rust** (`taba_client::stream`) and **C#** (`ITabaStreamClient`): create, add partitions, publish records (JSON or RecordBatch v2 encoded by the connector, with `murmur2` partitioning equal to the Kafka Java client), idempotent producer, plain reads, consumer groups (commit, reset, leave) and the partitions ([21-connectors.md](21-connectors.md)). The contract scenario `connectors/contract/scenarios/stream.scn` runs through both.
- **`taba-cli`**: `topic create --type stream --partitions`, `publish --partition --header --acks`, `consume --partition --offset|--from` or `--consumer-group`, `topic partitions` and `topic reset-offsets` ([20-cli.md](20-cli.md)). The full-screen interface creates and edits a stream, publishes records with key, partition and headers, browses a partition from an offset, a key or a moment (with the time each record was published), finds a text in the records, shows a consumer group as a reference (what it has not processed yet) and moves it, and shows the partitions, the lag of each group and the charts of lag, growth and the end of each partition ([20b-cli-ui.md](20b-cli-ui.md#partitions-of-a-stream)).
- **Terraform and Pulumi**: the resource `taba_stream` / `Stream` ([40-terraform.md](40-terraform.md)); the Go connector carries `Partitions` and `MaxBytes` for it.
- **Kafka clients**: the Kafka gateway serves the streams to the native Kafka clients, with SASL/PLAIN and the token as the password ([39-gateway.md](39-gateway.md#kafka)); a record produced through it is read by a native consumer, and the other way round.
- **RabbitMQ clients**: a queue declared with `x-queue-type: stream` through the AMQP gateway is a stream of one partition, read from `x-stream-offset` ([39-gateway.md](39-gateway.md#stream-queues)).
- **`docker/validate.sh`** publishes to a stream of three partitions before, during and after a node is killed and drained, and checks that every record is in the log exactly once and that a consumer group reads them all.

## Limits and what is not done yet

- A compressed batch is stored uncompressed (D349): the disk holds the records as they are, not the smaller batch the client sent. In a [transaction](55-transactions.md), an open one holds back every reader of its partitions until it ends or its time is up.
- In the bucket a compacted stream keeps every version of every key (PRB-149), and the objects read back are whole (PRB-151). If every copy of a partition is lost while S3 is down and the partition is written again before a restore, the bucket and the log disagree about those offsets (PRB-152).
- The connectors, `taba-cli`, Terraform and Pulumi do not create a stream with `cleanupPolicy`, `localTtl` or `localMaxBytes` yet (PRB-150): use the API or the Kafka gateway.
- A Kafka client cannot produce to a distributor yet (D303, PRB-147).
- `GET /stats/topics` and the topic metrics still see a stream as a distributor with no counters (PRB-138).
- The fetch between nodes travels as JSON with base64 (PRB-137).
- The Java, Node.js, Python, Go (records), PHP and Ruby connectors have no stream operations yet.
- The TUI reads a stream only with plain reads, never as a consumer group: it shows a group only as a reference (D345, PRB-160).
- A heavily used key concentrates the load on one partition and one node, as in Kafka.
- A node that restarts and leads a partition again answers `endOffset` 0 in `GET /topics/{topic}/partitions` until a replica fetches from it: the records are in its log, but it only counts them as confirmed when the quorum says so again. Read it again before taking a stream as empty right after a restart. `DELETE` with `?ifEmpty=true` and `PUT` with `?recreate=if-empty` do not use this number: they look at the log itself (D395).
- With `acks=leader` or `none`, a record already answered is lost if the primary goes down before a replica fetches it; no consumer has read it, because only committed records are read.
- The operating system's page cache, through which the segments are read, is outside `memory.limit` ([38-benchmarks.md](38-benchmarks.md)).
- The open tasks (PRB-130 to PRB-139, PRB-149 to PRB-152, PRB-155 to PRB-157) are in the [roadmap](32-roadmap.md).

## Sources and evidence

- `crates/taba-node/src/storage/log/` (segments, batches, recovery), `crates/taba-node/src/engine/log/` (publication, reading, groups, fetch, takeover), `crates/taba-node/src/cluster/streams/` (placement and calls between nodes), `crates/taba-node/src/cluster/backup/streams.rs` (the bucket), `crates/taba-node/src/http/streams/` (the routes).
- Use cases `UC-LOG-001` to `UC-LOG-056`, `UC-CNT-045` to `UC-CNT-048`, `UC-CLI-039` to `UC-CLI-047` and `UC-IAC-036` in [26a](26a-implemented-use-cases.md); tests in `crates/taba-node/src/storage/log/tests.rs`, `crates/taba-node/src/engine/log/tests.rs`, `crates/taba-node/src/cluster/streams/tests.rs`, `crates/taba-node/tests/stream_topic.rs`, `crates/taba-node/tests/stream_cluster.rs` and `crates/taba-node/tests/backup.rs`.
