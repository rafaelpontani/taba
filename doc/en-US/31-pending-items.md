---
title: Pending items
summary: Everything that remains open in the project — design questions (D…), problems of logic, risk or limit (PRB-…) and the known limits, each with its evidence.
type: reference
status: partial
verified-on: 2026-12-08
sources: [crates/taba-node/src, connectors, doc/en-US/30-decisions.md]
---

# Pending items

> **Two kinds of item, two codes.** **`D…`** is a **design question** (the document does not define it, or there are two ways out), always with a proposal; **`PRB-…`** is a **problem** that the implementation found (a behavior that is incomplete, risky or has a known limit), with the **effect** and the **proposal**. The codes are **never reused**; what has already been decided or resolved is in [30-decisions.md](30-decisions.md).
>
> **Legend:** `[ ]` open, undecided; `[~]` partially resolved (the text carries **only the questions still missing**, each with its sub-code); **Depends on** = the question can only be answered after another.
>
> **Maintained by hand**, in every language folder, in the commit of the change that opens, changes or closes an item. The next free codes follow the highest already used (today **D347** and **PRB-165**; D217 and PRB-108 are taken by plans still in development).

## Known limits

Found by checking the code and running the cluster; each one has its evidence. Those that concern operation are also in [23-operations.md](23-operations.md).

| # | Type | What was seen | Effect | Proposal | Evidence |
|---|---|---|---|---|---|
| A | incomplete | **Aggregation of topic metrics across nodes does not exist.** `GET /metrics/topics*` with `scope=cluster` returns the view of the node that serves; `partial` is always `false`; the route `GET /cluster/metrics/topics` does not exist | `depth`/`published` of the "cluster" are only those of one node; on a 3-node cluster with 12 messages, each node and the `cluster` scope answered 4 | Implement the internal route and the fan-out (with `stats.topics.cache-ttl`) or document that it only holds per node | [13-observability.md](13-observability.md); `http/topic_stats/mod.rs`; run on a 3-node cluster |
| B | definition | **Four parameters are accepted but have no effect:** `cluster.sync.stream.max-line-bytes`, `cluster.sync.stream.idle-timeout`, `fifo.dedup.index.max-entries`, `stats.topics.cache-ttl` | Whoever adjusts them believes something changed; one of them links to PRB-022 | Implement, or refuse the key, or take them out of the table and of [22-configuration.md](22-configuration.md) | [22-configuration.md](22-configuration.md); script that checks the use of the `Config` fields |
| C | risk | **Losing two nodes in a row locks the cluster** (`quorum-lost`): one node is left, the exclusion of the second does not take effect, and the restarted ones do not rejoin (the register requires all in the table). There is no forced exclusion | Only recoverable by stopping everything and starting again; the resume restores what was on disk ([07-cluster.md](07-cluster.md), section 10) | The "forced exclusion" already foreseen in doc 04 (future evolution): a manual exclusion route, or a table per epoch | [07-cluster.md](07-cluster.md), [23-operations.md](23-operations.md); run with `docker compose kill` |
| E | process | **The use-case catalogues ([26a](26a-implemented-use-cases.md)/[26b](26b-planned-use-cases.md)), the decisions ([30-decisions.md](30-decisions.md)) and these pending items are maintained by hand.** The register they were generated from left the repository; `uc_coverage` reads the `### UC-…` cards of 26a and 26b | The 26a/26b scoreboard only changes when someone updates it | A generator that reads the cards and the `/// UC:` lines and regenerates both catalogues in both languages | `crates/taba-node/tests/uc_coverage.rs`; [26-use-cases.md](26-use-cases.md) |
| F | documentation | **`verificar.mjs` only knows `doc/pt-BR/`** (Portuguese metadata keys and file names); `verificar-idiomas.mjs` checks the parity of files, metadata and links between the folders | Routes, keys and codes cited only in the en-US text are not checked against the code | Run `verificar.mjs` per language and put both checkers in a PR job | `doc/pt-BR/scripts/`; [27-ci-cd.md](27-ci-cd.md) |

## Connectors (new problems and limits)

Found while writing the Java, Python, Node.js, Go, PHP and Ruby connectors ([21-connectors.md](21-connectors.md)).

| Code | Effect | Proposal |
|---|---|---|
| **PRB-079** | **The PHP connector is not published in its registry, and its publishing job does not exist.** Automated today: **C#** at nuget.org, **Rust** at crates.io, **Node.js** at npm, **Python** at PyPI, **Ruby** at RubyGems, **Java** at Maven Central and **Go** at the module proxy (`release.yml`, D229, D230, D231, D232, D242). Not automated, with the registry D70 planned: **PHP** at Packagist (it needs a mirror repository with the `composer.json` at the root, D70.2); **C** and **C++** at the GitHub Releases, deferred with the connectors (D68.4). The OMB driver is not published in a registry, because the OMB `driver-api` is not on Maven Central; its jar is attached to every Release (D243). Meanwhile the files of Node.js, Python, Ruby, Java and PHP are attached to every Release (D70.3). (The integration part of this problem is solved: the contract tests, D183) | The Packagist job once D70.2 is decided for PHP; the mirror repository and the package are the owner's to create |
| **PRB-080** | **The Python `asyncio` client runs the synchronous transport in worker threads** (`asyncio.to_thread`), because the standard library has no asynchronous HTTP client and the connector has no dependencies. A cancelled task closes the connection in flight, but each concurrent call still takes a thread | Measure with many concurrent long pollings; if it matters, an own HTTP/1.1 over `asyncio` streams, as the Rust connector has over `TcpStream` |
| **PRB-081** | **Node.js and Python repeat a call that failed on a pooled connection the server had closed (`ECONNRESET` before any byte of the answer), like a refused connection.** If the node had already applied the call and closed the connection before answering, a non-FIFO publication could be delivered twice. The .NET and Java HTTP clients do the same inside the library | Measure how often it happens; if it matters, send `Connection: close` on publications that carry no `deduplicationId`, or repeat only idempotent verbs |
| **PRB-101** | **The PHP connector cannot renew the invisibility while a handler runs.** PHP runs one thread, so `consumeWith` takes the message for `visibilityTimeout` (120 s by default) and a handler that runs longer gives it back to the queue, to be delivered twice. The other connectors renew it every third of the time on a second thread. The contract line of the `slow` handler is a `SKIP` for PHP | Today: size the `visibilityTimeout` or call `$context->changeVisibility()` from the handler (documented in the PHP README). If it matters: an optional renewal driven by `pcntl_alarm` with `pcntl_async_signals` (PHP 7.1+, not on Windows) |
| **PRB-102** | **The Ruby `request_timeout` limits each wait for the response, not the whole call** (`Net::HTTP` has a read timeout per read and, before Ruby 2.6, no write timeout), so a server that answers one byte at a time can hold a call longer than `request_timeout`. A cancelled call returns at once, but its helper thread ends only when the socket closes or the read times out | Own HTTP/1.1 over `TCPSocket`, as the Rust connector has over `TcpStream`, if it matters |
| **PRB-082** | **In the first smoke run of the OMB driver (`bench/run.sh`, one node with 4 cores, `simple-1kb` at 10 000 msg/s for 1 minute) Taba published about 2 700 msg/s and consumed about 110 msg/s, and the backlog grew.** Cause, measured on the node with a client that does not use the driver: **the node, not the driver.** (1) Part was removable cost: the replica scanned its memory of decided operations (4096 entries) and every pending operation on each write; fixed, together with a per-thread allocator (the static musl image spent about a fifth of the CPU in `malloc` locks): the same node went from about 3 200 to 5 400 publications/s with 4 cores, and the smoke run published 9 200 msg/s. (2) What is left is by design: each message costs three HTTP/1.1 requests (publish, `consume` batch, **one `ack` per message**) of about 0.7 ms of CPU, and the node queues the work of 1 000 simultaneous requests in arrival order, so a `consume` or an `ack` waits behind the publications (about 350 ms) and consumption falls to about 100 msg/s while the backlog grows. At 10 000 msg/s the node would need about 20 000 requests/s. (3) The publish path got cheaper (2026-10-28, no contract change): with a single responsible node, register and commit on the request's own task and, in memory only, without a blocking thread; a topic with no database is remembered (no `stat` per publication); IDs without a lock or `getrandom`; metrics with atomics; spans only with OTLP; the application state in a single `Arc`; the topic definition shared. Measured with `wrk` on the Docker network (4 cores, 1 KB, 128 connections, not representative): from about 9 400 to 26 600 publications/s, p50 from 13 to 4.6 ms, and from about 32 to 2 system calls per publication. The Node.js client of the earlier measurement no longer saturates the node. (4) With three nodes and factor 3 (3 cores per node, mTLS, `wrk` spread across the nodes) the cluster publishes about 7 500 msg/s (4 500 before the change), against 26 000 for one node with factor 1 on the same 3 cores (8 300 before), with the three nodes saturated: about 1.1 ms of CPU summed per message, against 0.1 ms. Each publication makes four HTTP calls between nodes (register and commit on each of the two replicas), with the body in base64 inside JSON (5) The calls between nodes became batches in protobuf (D186, 2026-10-28; same setup and same run as (4), `bench/cluster-trend.sh 3 64`): the cluster with factor 3 went from about 8 300 to 19 500 msg/s in the first round (p50 from 22 to 9.6 ms) and from 7 600 to 15 000 on the average of three rounds; the later rounds fall (13 600, 11 800) as the backlog grows, because nobody consumes, and the memory of each node doubles (0.5 to 1 GB) with twice the messages stored. One node with factor 1 did not change beyond the noise (23 100 to 26 200) | Decide, with a measurement per option: an `ack` of many messages in one request (additive, compatible), batch publishing, and giving `consume`/`ack` precedence over publications when the node is saturated. Reproduce with `bench/run.sh --systems taba --workloads simple-1kb` |
| **PRB-083** | **The calls between nodes that are not operations on messages are still JSON.** D186 moved the `register`, `commit` and `rollback` of writes, invisibilities and acks, the consumption between nodes (`take`) and the FIFO forward to protobuf batches. Still JSON: the forward of client calls, the lists of synchronization, recovery and restoration (NDJSON with the bodies in base64), the control routes (join, members, votes, definitions, status, backup) and the frames of the permanent channel (WebSocket). The error replies of the cluster port are also the JSON `ErrorResponse` of the HTTP layer. Effect: those calls keep the cost of the text, and the synchronization lists carry bodies in base64 | Move them to the same schema (decided: between nodes, only protobuf), first the ones that carry a body (the lists), the control routes and the channel last; the plan is `doc/plans/cluster-batch-protobuf.md` (phases 2 and 4) |
| **PRB-114** | **A pending membership change (join, removal, exclusion) still expires on the wall clock.** `Membership` takes the `now` of the wall clock from its callers and drops the pending change when `now − registered_at ≥ write.pending.ttl`, so a forward jump of the wall clock of that size drops it at once, the same form that D245 closed for the registers of messages. Not seen: a membership change takes milliseconds and the chaos run does not change the membership | Give `Membership` the monotonic reading (`Clock::elapsed`) for the age of the pending change, as `Replica` has, with a test that jumps the wall clock during a two-phase change |
| **PRB-085** | **An ack and a move to the dead-letter of the same message could both be decided if the register of one of them expired on the owner (`write.pending.ttl`, 30 s) before its commit arrived.** Not seen: the failures once attributed to it were [PRB-077](30-decisions.md#resolved-problems-prb), a different race. The reading is that the expired register frees the message, the other operation takes it and commits, and the commit of the first one registers again with `Request::decided` (no check) and is confirmed. Its other form, a jump of the wall clock past `write.pending.ttl`, was seen in the nightly chaos run and closed by measuring the deadline on the monotonic clock ([D245](30-decisions.md), [KI-010](36f-known-issues.md#ki-010-a-register-that-checked-the-message-before-taking-it)); what is left needs a real stall of more than `write.pending.ttl` in the middle of an operation, for example a long partition, which the chaos run does not do. Proven: `tests/replication.rs::a_wall_clock_jump_does_not_expire_an_ack_waiting_for_its_commit` fails on the code before D245 with the same violation | Prove it with a test that expires the register between the two operations (as `tests/replication.rs` does for the ack alone, PRB-076); then decide how an expired register is told apart from a decided one (keep the operation on the owner until it is committed or rolled back, or check on commit that the message is still the one that was registered) |
| **PRB-086** | **A backlog of about one million messages of 1 KB takes the node to the memory of its container, and consumption falls to tens or hundreds of messages per second.** Found by the `consume` profile of the benchmark (`backlog-1kb`, 3 GB server, `replication.factor=1`, 2026-10-29): when the OMB releases the consumer (1.07 million messages, which it counts as 1 GB) the process holds about **3.1 GB of anonymous memory** (about 2.4 KB per message of 1 KB), the cgroup reaches its limit hundreds of times (`memory.events: max 306`), each ack takes about 156 ms and each read of 100 messages about 520 ms on average, and the consumption stays at 30 to 150 msg/s while the backlog keeps growing. The same node drains 1 100 to 3 700 msg/s with `wrk` at a backlog of up to 1.4 million, with one connection and no concurrent publishing, so the cost is not the size of the backlog alone but the memory pressure together with the publishing that goes on during the drain. Setting `TABA_MEMORY_LIMIT=1536MB` did not lower the 3.1 GB, so what the limit counts does not seem to include everything a message costs. Without the limit the node was killed by the memory limit of the container once the backlog passed 2 million messages. Measured afterwards without Docker ([25-testing.md](25-testing.md#measuring-the-cost-of-a-message-without-docker), `tests/memory_cost.rs`, a counting allocator on the whole node with 5 000 messages of 1 KB through the API): **1 938 bytes asked and 2 088 reserved per message for a body of 1 024**, that is 900 to 1 060 bytes beyond the body. The live blocks are the body (1), the id as a 36-character `String` (5 copies: the memory by id, the memory by age, `MessageMeta`, and the two of the index, which only keeps `delivery.ready-list.size`, 1 000 by default, so a deep backlog has 3), the content type (2 copies of a `String`) and the nodes of the two ordered maps, the biggest being the leaf of the memory by id (2 744 bytes for about 7 messages, 384 bytes per message, because each `Stored` is 250 bytes and the leaves are 65 % full). The first estimate of "770 bytes outside the engine" was wrong: it came from comparing live bytes with the memory of the cgroup, and the difference is the pages of the allocator, not blocks that the node holds. **The limit counts only `body.len()`** (`put_in_memory`, `reserve_memory`), so it never bounds the rest. The slowness of consumption has another cause, found by the same method and fixed in [D188](30-decisions.md): the ack cost 105 µs in the engine because of a write in the log of excluded messages for each ack; with it fixed the ack costs 16 µs. Not measured yet again: the `consume` profile of the benchmark with this fix | Cut the overhead of the engine: one copy of the id shared by the maps (an `Arc<str>` or the 16 bytes of the GUID), the content type interned, the rarely used fields of `MessageMeta` out of the hot record, a map that does not leave the leaves 35 % empty; make `memory.limit` count the whole cost of a message, not only the body; if the overflow to disk is the way out for a deep backlog, check that it keeps the consumption rate; run the `consume` profile again (with `--memory` enough for the backlog) to see what the fix of the ack changed. |
| **PRB-087** | **On three nodes Taba does not reach twice the throughput of the brokers of the same class yet (the goal of [D195](30-decisions.md)); on one node it does.** Last measurement ([38-benchmarks.md](38-benchmarks.md#results), 2026-11-03, `fsync`, the same limits for every system): at the maximum rate Taba consumes 29.2 thousand messages of 1 KB per second on one node (4 cores) against 14.8 thousand of RabbitMQ (quorum queue), **2 times**, and 10 thousand on three nodes (2 cores each, median of three rounds) against 5.6 thousand, **1.8 times**. At a fixed 10 thousand per second the latency is far below (p50 2 ms against 517 ms on one node, 232 ms against 1.2 s on three, where RabbitMQ does not keep up). NATS JetStream with `sync_interval: always` does not sustain even 500 per second on that machine. What is known about the gap on three nodes: the nodes use the 6 cores they have, so the CPU per message is the limit (1,800 messages per core and second, the same as RabbitMQ); where it goes on one node (perf, 2026-10-30): the delivery of a `GET` (choosing, the window refill, the application, about 25 %), the writer of the log of excluded messages (about 20 %), the JSON and base64 of the bodies (about 10 %) and the HTTP of each request; on three nodes, besides, the work between nodes per message, already cut by D198 and D199. | Three nodes: the CPU each node spends per message between nodes (perf on a node of a cluster); make delivery cheaper (choose, apply and count a `GET` in one hold of the topic; the log of excluded messages without a random index per row). Then the `backlog-1kb` and `failover-1kb` workloads against RabbitMQ, and NATS on a machine whose disk takes a cheap fsync. |
| **PRB-091** | **On a laptop, three nodes of Taba at the maximum rate take the whole machine to its limit, and about one round in five the virtual machine of Docker stalls for a second.** Measured on 2026-11-03 (`bench/run.sh`, Intel i7-10750H with 6 physical cores and 12 threads, Docker Desktop with 12 cores): the plan of three nodes hands out all 12 (6 to the nodes, 5 to the OMB runner, 1 to HAProxy); at the maximum rate the Taba nodes use 5.3 to 5.9 of their 6 cores and the CPU of Windows stays at about 90 %, with samples at 98 to 100 %. Then, sometimes, the three containers show zero CPU in the same sample, the channels between the nodes go down together and the rate falls for 10 to 20 s (once to 0.2 thousand per second in the last 10 s of a round). It is not the disk: each node writes about 2 MB per second (12 writes per second, `io.stat` of the cgroup), with one burst of 18 MB per second at about 140 s; nor memory (1.1 to 2 GB for the three nodes); nor the trim of the log of excluded messages after [PRB-090](30-decisions.md) (rounds without the trim stall the same). RabbitMQ uses about 3 cores in the same cells and never takes the machine there. | Leave cores for the host in the plan of `bench/run.sh` (hand out at most the physical cores minus one, or warn when the containers take every logical core), and run the three-node cells again; find the burst of writes at about 140 s (the WAL checkpoint of the topic database is the suspect). On a machine with a core per container this should not happen. |

## S3 backup (new problems and limits)

Found while implementing the backup plan ([33-s3-backup.md](33-s3-backup.md)). Each has the **effect** and the **proposal**.

| Code | Effect | Proposal |
|---|---|---|
| **PRB-053** | **The journal is not compacted.** Every `backup.meta.interval` writes one journal per topic and the bucket only deletes them together with the topic: the restore reads all of them, and the read grows with time | A periodic *snapshot* per topic (the state of all live messages) that replaces the previous journals; the restore reads the last snapshot and the journals after it |
| **PRB-054** | **A segment of a primary that stopped being one is only reclaimed by the `ttl`.** The heir does not have the old one's live count, and the references notified to the replicas do not carry it. The manager deletes a segment when **all** the messages have passed the `ttl` (default 14 days); until then the bucket keeps dead bytes | Make the manager compute the segment's life from the footers and the journals (never from memory), with a cache of the footers |
| **PRB-055** | **The restore reads each whole segment** (and all the topic's journals), in series: on a large bucket the survivor's start takes long. The search for lost messages (`recover_missing`) reads only footers and `Range`, but also lists the whole topic bucket | Restore per topic in parallel and filter by the ring already at read; restore only the messages the node is responsible for |
| **PRB-056** | **A definition removed while the manager was down may resurrect on restore:** the tombstone and the revocation leave the manager's in-memory queue if it goes down before writing them. The periodic reconciliation **only writes**, never deletes from the bucket what memory does not have (deleting would cause a general loss on a node that started empty) | Write the tombstone and the revocation to a durable `outbox` in `_backup.db` |
| **PRB-057** | **The search in the bucket after an exclusion by death costs the size of the topic's bucket** (listing, whole journals, one footer per segment) and runs on each survivor | A light index of ids per segment kept by the manager |

Also recorded as **accepted limits** (scenarios 2, 7, 8 and 10 of [33-s3-backup.md](33-s3-backup.md)): S3 down only for one live node, a message confirmed and consumed before `backup.delay` when **all** nodes go down, state lagging by the journal window (idempotent consumer), and S3 without conditional write (the restore lock is not safe). A **rejected** exclusion vote is not repeated by itself (inherited from the voting protocol; in the backup the delay until the heartbeat expires makes this rare).

## TUI server work (new problems and limits)

Found while implementing D152 to D155 ([30-decisions.md](30-decisions.md)). Each has the **effect** and the **proposal**.

| Code | Effect | Proposal |
|---|---|---|
| **PRB-058** | **A prune does not cover a node that is synchronizing, nor a message published while it runs.** A node that is syncing prunes what it has, but the blocks it copies afterwards, or the events it recorded, can bring messages back; a message published during the prune may survive. Whether the S3 backup restores a pruned message after a restart was not exercised in a test | Make a syncing node answer the prune with `503 cluster.node-syncing` (the person repeats after it is ready), or record the prune as an event of the sync log; add a prune case with the S3 backup |
| **PRB-059** | **The consolidated statistics are approximations in two fields, and the operations API's `/metrics/topics*` are still the view of one node** (finding A, in part resolved by D156: the client API's `/stats/topics…` joins the cluster). The latency percentiles are the **maximum** of the nodes' (the real percentile of the cluster needs the histograms), and `groups` and the largest group are the maximum (a lower bound; the noisy-group condition can miss a group spread over nodes); a client that reads the percentile of the cluster gets an upper bound | Send the latency histograms and the group lists between nodes; or make `/metrics/topics*` of the operations API consolidate too |
| **PRB-061** | **A node that left by drain is listed and addressable only while the receiving node remembers it** (up to 64, in memory): after the receiver restarts, `GET /nodes` no longer shows it and `/nodes/{nodeId}/drain` answers `404`, so it cannot be returned through the API | Keep the nodes that left in the node database, or derive them from the S3 stop list and heartbeats |
| **PRB-063** | **The deduplication of the FIFO at the release has the limits of the window and of the primary** ([07-cluster.md](07-cluster.md), section 10.9): (a) it uses the deduplication keys the primary still remembers, which live for `fifo.dedup.window` (300 s) from the `id`; with `cluster.restore.grace` equal to the window, a message restored after `G` may no longer find the key of the publication it repeats; (b) the provisional list is in the memory of the group's primary: if the primary changes during the restoration, the publications accepted by the old one are no longer listed and are not deduplicated; (c) the generator stays above the watermarks the node has seen, and a publication accepted before the manifests are announced may get an `id` below the watermark of a life that was not yet announced | (a) widen `fifo.dedup.window` while the cluster restores, or restore the lives before the window ends; (b) rebuild the list from the messages whose `id` is above the watermark when a new primary takes the group; (c) hold FIFO publications until the first poll answers |
| **PRB-064** | **The cold start has three limits** ([07-cluster.md](07-cluster.md), section 10.5): (a) the election of the node that starts alone uses who answers at the moment; if two nodes see each other asymmetrically (one reaches the other and not the opposite) or the lowest old ID answers late, two start alone and form separate clusters, which only the regroup of groups joins; (b) the node that starts alone moves the start date of the log of excluded messages back to the previous life's without proving that no node of the old table stayed up recording in the hole (a node that stayed up in another partition may have exclusions this cluster does not see, and the residual redelivery of section 10.10 covers them); (c) the offer of the definitions on the disk of a node that **joins** counts by version, and a tombstone only protects while it does not expire (`TOMBSTONE_TTL`): a definition the cluster deleted longer ago than that and that is still alive on a disk goes back to the cluster | (a) the tie-break of the regroup of groups; (b) check the `last_seen` of the lives of the present nodes (if all were stopped in the hole, the date may go back); (c) accept the risk, or keep the tombstones for longer than the expected absence of a node |
| **PRB-065** | **The scan of S3 has two limits** ([33-s3-backup.md](33-s3-backup.md), section "Scan at start"): (a) the journal only records the removal after the backup delay; a message acknowledged in that interval whose log was lost or trimmed (new node, log newer than the message) comes back from the scan: it is *at-least-once*, and the consumer must be idempotent; (b) the scan reads the footer of **every** segment of each queue at every start with backup, and the cost grows with the bucket (proposal: index by `id` range of the node's blocks, or bound it by the `ttl`). |
| **PRB-066** | **The probe of the old IPs has limits** ([07-cluster.md](07-cluster.md), section 10.11): (a) after the time (`cluster.restore.probe.timeout`) ends, two groups that meet later do **not** join by themselves: the operator restarts the smaller one, which enters through the normal join (proposal: keep probing at a longer interval after the time); (b) completeness is by **count** of active members, so a cluster the operator reduced on purpose shows `members-missing` until the time ends; (c) the losing node is out of service (joining) during the reunion, and client calls to it fail until it is back; (d) only what the losing group already had on disk is restored: what was only in memory is lost, as in every start ([07-cluster.md](07-cluster.md), section 10). |
| **PRB-067** | **A full restart does not carry the deduplication rows of acknowledged FIFO messages** (found when the tests moved to the one-node profile): the restoration of a life sends only the messages that were alive, so the short row that an ack leaves for the deduplication window is lost, and the same `deduplicationId` published after the restart is accepted again (`201` instead of `200`). The key of a message that was alive still deduplicates (proposal: send the short rows that have not expired together with the life, as the synchronization does). |
| **PRB-068** | **In the cluster path, a message past its `ttl` can still be acknowledged or have its invisibility changed until the sweeper removes it** (it runs every second at most): `ack` and `visibility` check the message on the owner without settling the queue first, unlike the single-node path of before. Found when the tests moved to the one-node profile; the test now waits for the sweeper (proposal: settle the queue before the register step of `ack` and `visibility`). |
| **PRB-069** | **While a node drains, a plain token cannot read `GET /metrics` on the client port.** A node in drain only validates the root token (the other tokens are data, and the node counts by IP and forwards), and `/metrics` asks for a valid token but stays out of the drain refusal, so only the root token reads the metrics of a draining node there. The operations port (no token) and the history the collectors keep are not affected | Keep it, since the operations port is the door of the collectors (D177), and document it; alternative: let `/metrics` accept any token the node still remembers while it drains |
| **PRB-071** | **The permission a route needs is only in its description.** The OpenAPI documents say `Permission: admin` in the text, but not in a field a generator or a gateway can read (no `x-required-permission`, and the security scheme has no scopes) | Add the vendor extension on each operation, with a test that checks it against `need()` in `http/auth`, so the two cannot differ |
| **PRB-072** | **Some answers are documented as a free-form object.** The S3 backup reports (`/nodes/{nodeId}/backup`, `/cluster/backup`, the flush routes) and the `signals` of a node status are `object` without fields, because the server builds them with `json!`; a generated client gets an untyped map there | Give each one a `struct` (or a documentation twin checked by `tests/openapi.rs`), as was done for the other DTOs |
| **PRB-073** | **`cargo audit` ignores `RUSTSEC-2026-0387` (`crypto-bigint` 0.5.5, timing variability).** The crate comes from `aws-sigv4` 1.6.3 (the latest), which the S3 backup uses, and no released version avoids the old `crypto-bigint`. Only the SigV4a (ECDSA) signer reaches the affected operations, and the backup signs with SigV4 (HMAC), so the node is not exposed; the exception is in `.cargo/audit.toml` | When `aws-sigv4` depends on `crypto-bigint` >= 0.7.6 (`cargo update -p aws-sigv4`), delete the line from `.cargo/audit.toml` and this item |

## Chaos run (new problems and limits)

Found by the chaos run ([37-guarantees.md](37-guarantees.md)).

| Code | Effect | Proposal |
|---|---|---|

**Default of `cluster.vote.min-voters` in clusters of 4 nodes or more (D182).** The default (2) lets each half of a 4-node cluster exclude the other in a 2 + 2 partition; both halves accept writes and the loser regroups when they meet (D181, no message is lost). A majority of the table as the default would avoid the split, at the price of no writes at all on a 2 + 2 partition (neither half has a majority). Proposal: keep 2 (availability) and document the majority for whoever prefers consistency; the alternative is a majority by default.

## Delayed publication (new problems and limits)

Found while adding `delaySeconds` ([12-delivery.md](12-delivery.md#delayed-publication), D200).

| Code | Effect | Proposal |
|---|---|---|
| **PRB-093** | **A delayed message is counted as *in processing* until it is released.** The delivery index gives a message with a future deadline the same state as a delivered one (`counts` returns it as in processing). So the statistics of the topic (`invisibleMessages`) and the owner's per-group counters include it: a group that publishes many delayed messages weighs more in the fair delivery (an in-processing message weighs 1, a ready one `delivery.fair.ready-weight`, 0.1), and a consumer that scales by `visibleMessages` sees fewer messages than will be there. SQS has its own counter for them (`ApproximateNumberOfMessagesDelayed`) | Count the messages whose `deliveryCount` is 0 and whose deadline is in the future apart, in the index and in the statistics, and leave them out of the group size. Only worth doing if a real workload publishes many delayed messages |

## Gateway for the AWS SDKs (new problems and limits)

Found while adding the SQS gateway ([39-gateway.md](39-gateway.md), D201 to D206).

| Code | Effect | Proposal |
|---|---|---|
| **PRB-094** | **The defaults of a queue (visibility, delay, wait) are read from the queue and remembered for 2 seconds.** A change made through the native API or on another node is seen by the gateway of a node up to 2 s later: a `ReceiveMessage` without `VisibilityTimeout` can use the old default, and a send the old queue delay, in that window. The 2 s exist because reading the queue before every send and receive would double the calls | Keep it while no one reports it. If a workload changes these attributes often, invalidate the memory when the definition changes (the node already sees the replicated definitions) |
| **PRB-095** | **`SetQueueAttributes`, `TagQueue` and `UntagQueue` read the tags, change them and write the whole map back** (`PATCH /topics/{topic}` replaces `tags`). Two of these calls on the same queue at the same time can lose one of the changes | A conditional update (a version of the definition) or a merge of tags in the `PATCH`. Only worth doing if an application tags the same queue from several places at once |
| **PRB-096** | **A standard SQS queue and a FIFO one of the same base name cannot exist together, and a dead-letter queue serves one source only.** `orders` and `orders.fifo` are the topic `orders` (D205), and Taba has one dead-letter queue per source (D206). An application that keeps both a standard and a FIFO queue with the same base name, or sends the dead letters of several queues to one queue, gets `QueueNameExists` or `UnsupportedOperation` when it creates them | Rename one of them. A real demand for the second case would need the dead-letter queue to be a queue that Taba moves the messages to (a Taba change), not an alias |
| **PRB-097** | **The deduplication of a FIFO queue is by group and a group delivers one message at a time.** SQS deduplicates in the whole queue by default, so the same `MessageDeduplicationId` sent to two groups is one message there and two in Taba; and SQS gives several messages of one group in a receive, Taba one. The order of a FIFO queue is also lost in its dead-letter queue, which is not FIFO in Taba | Documented (doc 39). Queue-wide deduplication would be a change in the Taba FIFO queue; only worth it if an application depends on it |
| **PRB-098** | **A topic and a queue share the name space.** A topic is a Taba topic, so an SNS topic `orders` and an SQS queue `orders` cannot exist together (`CreateTopic` or `CreateQueue` on a taken name is refused). The other half of this problem (a subscription reaching every queue whose name starts with it) was resolved by D257: a subscription is now an exact target | Documented (doc 39): name the topics apart from the queues. It stays as long as topics and queues are one name space |
| **PRB-100** | **SNS FIFO topics are refused.** The distributor is not FIFO: it copies each publication to the queues with no group and no order, so a `.fifo` topic (and `FifoTopic`, `MessageGroupId`, `MessageDeduplicationId` on a topic) would give the application an order and a deduplication that it would not have | Refused with a clear error (doc 39). A FIFO distributor would be a Taba change (copy with the group and the deduplication id to FIFO queues); only worth it with a real demand |

## AMQP 0-9-1 gateway (new problems and limits)

Found while adding the AMQP 0-9-1 gateway ([39-gateway.md](39-gateway.md#amqp-0-9-1), D249 to D264).

| Code | Effect | Proposal |
|---|---|---|
| **PRB-115** | **Pushed deliveries (`basic.consume`) do not count for the rate limit of consumption.** Declarations, publications and `basic.get` are calls to the client API and go through `ratelimit.*`; the deliveries of a consumer come from the stream core (D262) and are limited only by the prefetch and `gateway.amqp.max-inflight` | Count each delivery of the stream core in the bucket of the token, with the credit waiting for tokens instead of refusing |
| **PRB-116** | **A revoked token keeps its AMQP connection for up to 30 seconds.** The token is checked with `/auth/me` when the connection opens and again every 30 s (D251); in between, the open channels keep publishing and consuming | Documented (doc 39). A revocation notice that reaches the gateways of every node would close the connection at once |
| **PRB-117** | **The AMQPS certificate is read once, at start-up.** A renewed certificate on `gateway.amqp.tls.cert-file` is only used after a restart of the node (a rolling restart in Kubernetes) | Watch the files and swap the acceptor, as the cluster certificate could do; meanwhile TLS at the load balancer (the recommendation of D251) has no restart |
| **PRB-119** | **A dead-letter queue named by `x-dead-letter-routing-key` must be declared before its source, and serves one source only.** The alias is resolved when the source is declared; declaring in the other order is `404` | Documented (doc 39); `check-amqp` warns about the order. Resolving the alias at the first dead-letter would remove the order |
| **PRB-120** | **The deliveries of a consumer do not count as use of a volatile queue.** The idle time of a queue declared with `x-expires` or `auto-delete` (at least 60 s) is counted by the calls of the client API; a queue only consumed by `basic.consume` for longer than its idle time can be deleted under its consumer | The stream core touches the queue at each take; until then, declare such queues without `x-expires` |
| **PRB-121** | **The ceilings of `gateway.amqp.*` are first values, not measured** (`max-connections` 10000, `accept-rate` 200, `prefetch-max` 1000, `max-inflight` 10000, D252) | Measure them with the `taba-amqp` system of the benchmark ([38-benchmarks.md](38-benchmarks.md)) on the reference machine and adjust the defaults |
| **PRB-122** | **The message envelope and the naming of the AWS gateway were not made common to the gateways.** `gateway/aws/envelope` and `gateway/aws/naming` serve SQS and SNS, and the AMQP gateway has its own (`tabaAmqp`, `amqp.name`); a message published through SQS and read through AMQP comes with the SQS envelope as its body | Documented (doc 39). A common envelope (attributes and headers) is a decision of the MQTT gateway, which will need it too |
| **PRB-123** | **The frameworks on top of the AMQP clients (Spring AMQP, MassTransit, Celery) are not in the broker contract suite.** The suite runs the clients themselves; what a framework declares on its own (arguments, exchanges, bindings, headers per message) was not recorded, so a framework may declare something the gateway refuses | Add `frameworks/amqp/` to `connectors/gateway-contract-broker` with a short test per framework, on RabbitMQ and on Taba; meanwhile `check-amqp` on the definitions the application created in RabbitMQ shows it |

## Declaring a topic (new problems and limits)

Found while implementing `PUT /topics/{topic}` and `DELETE ?ifEmpty=true` ([16-client-api.md](16-client-api.md#create-or-update-a-topic-put-topicstopic), D210, D214 to D216).

| Code | Effect | Proposal |
|---|---|---|
| **PRB-103** | **The emptiness of `recreate=if-empty` and of `DELETE ?ifEmpty=true` is best-effort, and a recreation is not seamless.** The node that receives the call counts the messages of every node and only then asks the owner to remove; a publication that arrives in between is lost with the topic. Between the removal and the creation of a recreation, a publication or a consumption may get `404 topic.not-found`, and the `id` changes. If the creation fails after the removal, the topic stays removed until the `PUT` is repeated | Documented, with the recipe of a new queue for a change without loss. Holding the publications of the topic during the count would need a lock that the cluster does not have today; only worth it with a real case |
| **PRB-104** | **During a rolling upgrade, a `PUT` can fail.** The cluster runs one Taba version (D214); a `PUT` that reaches an updated node whose definition owner still runs the previous version is refused by the owner, which does not know the `upsert` operation | Repeat once every node is updated (the IaC tools repeat by themselves on the next run). If upgrades need it, a fallback to `create`/`update` when the owner refuses `upsert` |
| **PRB-105** | **The `200` of the `PUT` does not say whether something changed** ("updated" and "unchanged" are the same answer), so a connector reports `updated` in both cases and `taba-cli` cannot print `unchanged`. The owner knows it (the `outcome` of the answer between nodes and the `info` log say `unchanged`) | A response header (`Taba-Topic-Outcome`) if an IaC tool needs to show the difference |

## Terraform and OpenTofu provider (new problems and limits)

Found while implementing the provider ([40-terraform.md](40-terraform.md), D211, D218 to D221).

| Code | Effect | Proposal |
|---|---|---|
| **PRB-106** | **The adoption of a token by `create_or_update` is not atomic.** It is a list by name and then a `PATCH` on the client side, so two `apply` at the same time, with the token missing, both create it: two tokens with the same name, and the next `apply` reports the ambiguity. Topics do not have it (the `PUT` is decided by the owner) | Accepted for IaC (one state per resource). An upsert of tokens on the server would need a unique name, which the API does not have |
| **PRB-107** | **After a lost creation answer, the provider could revoke a token someone else created.** On a `503 cluster.quorum-unavailable` of `POST /tokens`, the orphan is the equal token (name, permissions, prefixes) that was not in the list made before the call; an equal token created by another client between that list and the `503` would be revoked in its place. With two or more candidates nothing is revoked | Documented ([16-client-api.md](16-client-api.md#tokens)). A request id the server keeps with the token (an idempotency key on `POST /tokens`) would remove the guess |
| **PRB-109** | **Only the Go connector administers tokens**, so the contract scenario of the connectors (`connectors/contract/scenarios/`) does not cover `/tokens`, and the other seven connectors cannot create a token | When a second connector needs it (the Pulumi provider uses the Terraform one), add the five calls to every connector and a contract scenario with authentication on |

## Pulumi provider (new problems and limits)

Found while implementing the provider ([41-pulumi.md](41-pulumi.md), D212, D213, D222).

| Code | Effect | Proposal |
|---|---|---|
| **PRB-110** | **Part of the Pulumi provider is not proved by a program.** The .NET and Go SDKs are only compiled (`test.sh acc`), and no program in those languages runs `up` and `preview`; and the final `verify` job of `release.yml` installs none of the published packages (the npm one is checked by `pulumi-npm`, the PyPI and NuGet ones not at all). The cases `UC-IAC-025`, `026` and `030` to `034` are covered by shell scripts, which `uc_coverage` does not read | A minimal program in each language in `examples/`, and a step in `verify` that installs the three published packages and runs `pulumi preview`. Moving the scenarios to a test runner that `uc_coverage` reads would let the cases leave [26b](26b-planned-use-cases.md) |

## Helm chart without a permanent disk (new problems and limits)

Found while adding `emptyDir` to the chart ([34-helm-chart.md](34-helm-chart.md#no-permanent-disk), D225).

| Code | Effect | Proposal |
|---|---|---|
| **PRB-112** | **With `emptyDir`, the node measures the machine's disk, not the volume's limit.** Disk usage (`backup.disk.*`, `stats.disk.free-min`, `taba_storage_disk_free_bytes`) comes from the file system of `storage.dir`, which in an `emptyDir` is the machine's disk, shared with other pods. With `persistence.emptyDir.sizeLimit`, the kubelet evicts the pod that goes over the limit before the backup's eviction acts; without it, the node can fill the machine's disk | A node key with the volume's capacity (for example `storage.capacity`), which the chart would fill with the `sizeLimit` and which would replace the file system in the usage calculation. Until then: `memory.limit` to keep the backlog in memory, a `sizeLimit` with headroom and a disk alert on the machine |

## Documentation site (new problems and limits)

Found while building the site ([24-conventions.md](24-conventions.md#documentation-site), D266 to D274).

| Code | Effect | Proposal |
|---|---|---|
| **PRB-124** | **The tutorials have no use-case cards.** The programs of tutorials 47 to 51 run against a node (`connectors/examples/run.sh`) and the pages are checked against them, but no `UC-…` card describes them and no test cites one, so the scoreboard of `uc_coverage` does not count them. A `# UC:` line in each program would also show up in the tutorial the reader copies | A card per tutorial, in a new use-case area, cited by a line of `run.sh`, with `uc_coverage` also reading the `.sh` files of `connectors/examples/` |
| **PRB-125** | **The site runs VitePress 1.6.4 on a Vite it was not released with.** VitePress 1.x asks for Vite 5, whose last version has open advisories (`esbuild` and `vite`, all about the development server); `site/package.json` forces Vite 6.4.6 by `overrides`, which has none. The build, `npm run dev`, the language switcher and the code tabs were checked with it, but a VitePress update may not accept it | Remove the `overrides` when a final VitePress 2 comes out (`next` is `2.0.0-alpha`, on Vite 8), and check the build, the language switcher and the code tabs in a browser then |

## Stream topics (new problems and limits)

Found while planning and building the first five phases of the stream type ([53-streams.md](53-streams.md), D287 to D309). What is still to be built is in the [roadmap](32-roadmap.md).

| Code | Effect | Proposal |
|---|---|---|
| **PRB-130** | **A large log and a restart.** A node that comes back on the same disk keeps its partitions and copies only what is missing, but a node that comes back on an empty disk copies every partition it owns again, from the primaries, all at once | A measured test with a 1 GB log of what travels between nodes; the limits of PRB-131 for the copy |
| **PRB-131** | **Every node that joins moves about 1/N of the partitions**, and the copy competes with the clients for disk and network: the takeover and the fetch have no rate limit | A copy limit (`stream.replica.catch-up.*`), measured with the benchmark |
| **PRB-132** | **A very busy key concentrates the load on one partition and one node** | The same as in Kafka; a rate per partition among the metrics |
| **PRB-133** | **The operating system's page cache is outside `memory.limit`**: the segments are read through it | Sizing written in the documentation of the chart and of the configuration |
| **PRB-134** | **With `acks=leader` or `none`, an answered record is lost if the primary fails before a replica fetched it** | The producer's choice; docs 11 and 37 should say that a consumer never read it (only confirmed records are read) |
| **PRB-135** | **Primaries by the ring hash: with few partitions a node may lead more than the others** (3 partitions on 3 nodes: one on each in only 22% of the rings) | Measured in the benchmark; the documentation recommends more partitions than nodes; reviewed if the benchmark shows the bottleneck |
| **PRB-136** | **A new primary copies before leading, so writes to its partitions wait during the copy (D290 not followed).** The plan (D290) had the previous owner keep leading until the new one caught up as a late replica. The implementation copies from the node furthest ahead before the first write (`engine/log/takeover.rs`); a write that waits longer than `write.commit-timeout` is `503 stream.primary-unavailable` with `Retry-After`. With large partitions a join holds back writes for the length of the copy | **D290 stays open**: keep the previous owner leading (the ring would need a "leader until ready" step per partition), or keep the copy and make it fast (PRB-130, PRB-131). Decide with the benchmark of a join under load |
| **PRB-137** | **The fetch between nodes travels as JSON with base64** (`POST /cluster/streams/fetch`): a third more bytes and an encoding per batch | A binary body (the batches as they are on disk, with a small header), measured with the benchmark |
| **PRB-138** | **The statistics and the topic metrics treat a stream as a distributor.** `GET /stats/topics` and the topic metrics count a topic with no queue as a distributor, with no counters; `GET /topics/{topic}/groups` answers that a distributor has no groups. The stream has its own metrics (`taba.stream.*`) and `GET /topics/{topic}/partitions` | The stream's counters (end, confirmed, groups' lag) in `/stats/topics` and an answer of its own in the groups route |
| **PRB-139** | **The folders of a stream deleted while a node was down stay on that node's disk**, and there is no test of a cold start of the whole cluster with streams | Clean the folders whose topic id is not in the definitions when the node starts; a cold-start test in `tests/stream_cluster.rs` |
| **PRB-149** | **The bucket of a compacted stream keeps every version.** Compaction runs on the disks only: what the bucket received stays there (a pure `compact` stream never deletes an object), so the bucket grows with every write, and a restore brings the old versions back until the next local pass | Compact in the bucket too: the primary rewrites old objects from its compacted segments and deletes the ones they replace |
| **PRB-150** | **The new stream fields are only in the API and in the Kafka gateway.** The connectors, `taba-cli`, the Go connector, Terraform and Pulumi do not set `cleanupPolicy`, `localTtl` or `localMaxBytes`, nor publish a tombstone by name | Add them with the stream operations of the other connectors (phase 10), regenerating the provider documentation and the Pulumi SDKs |
| **PRB-155** | **Six connectors lack the stream operations.** Java, Node.js, Python, Go (records), PHP and Ruby neither read by offset nor use the groups of a stream; the Taba OMB driver does not measure a stream through the native API (the stream is measured through the Kafka gateway) | Write the operations over the scenario `connectors/contract/scenarios/stream.scn`, one connector at a time, with the fields of PRB-150; then the stream mode of the driver in `connectors/omb` |
| **PRB-156** | **The latency of a stream on three nodes is high through the Kafka gateway.** At 10,000 msg/s of 1 KB the p50 / p99 was 121 / 586 ms against Kafka's 10 / 99 ms, and in the fan-out 84 / 330 ms against 24 / 91 ms; in a 1-minute run with no warm-up on the same day the p50 had been 3 ms and the p99 325 ms ([38-benchmarks.md](38-benchmarks.md#through-the-kafka-gateway)). Cause not identified; candidates: the fetch between nodes (PRB-137), uneven primaries (PRB-135), the hop through HAProxy | Measure with `bench/profile.sh` on a cluster at 10,000 msg/s and repeat with 3 rounds, before changing anything |
| **PRB-157** | **The benchmark sometimes does not record the start of the measured phase** (`raw/<cell>.t0` empty, in 3 of the 5 three-node cells of `taba-kafka`), and the report shows CPU and memory as `n/d` | Find in `bench_wait_measure_start` (`bench/lib.sh`) why the log marker is not found |
| **PRB-151** | **A read from the bucket downloads a whole object** (up to `backup.segment.max-bytes`), and a node keeps only the last four: many readers at different old offsets download the same objects again and again | A `Range` read with a small index per object, or a cache with a size in the configuration, measured in the benchmark |
| **PRB-152** | **A partition written again while S3 is down, after every copy was lost.** Without a restore, a node leads it with what the cluster has (nothing) when S3 is known to be down; when S3 returns, the bucket has older records at the same offsets, and the new ones below its end are never sent | Restore with S3 up (what the automatic restore does). A proposal: keep the bucket's end in the cluster, and refuse to lead below it while S3 does not answer |

## Kafka gateway (new problems and limits)

Found while building the Kafka gateway ([39-gateway.md](39-gateway.md#kafka), D321 to D325).

| Code | Effect | Proposal |
|---|---|---|
| **PRB-143** | **No fetch sessions and no flexible versions** (KIP-227, KIP-482). Every `Fetch` names all its partitions and gets all of them back, and the versions are the ones before the flexible encoding: a consumer of many partitions sends more bytes per request than with Kafka | Fetch sessions and the flexible versions of Produce and Fetch, measured with the OMB (phase 10) |
| **PRB-144** | **A heartbeat through another node is a rebalance.** The members of a Kafka group are known on the node that received the `JoinGroup`; a client whose coordinator connection reopens through the balancer on another node gets `UNKNOWN_MEMBER_ID` and joins again. Nothing is lost, but a balancer that moves connections often makes groups rebalance often | Keep the Kafka members in the stream engine's group (on the primary of partition 0, like the native members), so any node answers a heartbeat |
| **PRB-145** | **The administration and monitoring APIs are not served**: `DescribeGroups`, `ListGroups`, `DescribeConfigs`, `AlterConfigs`, `DeleteRecords`, `OffsetForLeaderEpoch`, `DescribeCluster`, the ACL and quota APIs. `kafka-consumer-groups.sh`, `kafka-configs.sh` and the consoles that use them do not work; `taba-cli topic partitions` shows the groups | The group APIs first (from `partition_info`), then `DescribeConfigs` from the stream's fields |
| **PRB-146** | **A commit from a Kafka member ends the leases of the native members of the same group** on that partition: `OffsetCommit` writes the offset through the reset of the group. A group shared by Kafka and HTTP consumers sees the HTTP member read again from the committed offset | A commit route of the engine that moves the committed offset without ending the leases |
| **PRB-147** | **A Kafka client cannot produce to a distributor** (D303): `Metadata` shows only streams, so a distributor that reaches several streams is not a Kafka topic | Show a distributor whose targets are all streams as a topic with the partitions of a target, and send the batch to each target |
| **PRB-148** | **Each AMQP consumer of a stream queue is a reader of its own** that polls the client API: every read counts for the rate limit of the token, `x-stream-offset: last` starts at the last record (RabbitMQ: the last chunk) and `queue.declare-ok` answers zero messages | Give the stream engine a pushed session, as the queues have, and count the records |

## Gateway monitoring (new problems and limits)

Found while giving the gateways a status of their own ([39-gateway.md](39-gateway.md#monitoring)): they now count, per protocol, the connections (AMQP and Kafka) and the calls they make to the client API.

| Code | Effect | Proposal |
|---|---|---|
| **PRB-162** | **The gateway counts no messages.** What a protocol has is the connections, the calls to the client API and the failures; a call that delivers one message and a call that delivers a hundred count the same, so the status cannot say how much traffic each gateway carries. Counting messages needs a hook in each protocol (AMQP `basic.publish`/`basic.deliver`, Kafka `Produce`/`Fetch`, the publish of SQS and SNS) | Count them where the hook is cheap and add `messagesIn`/`messagesOut` to `GET /nodes/{nodeId}/gateways`; the field is left out today rather than answering a zero that is not true |

## Streams in the TUI (new problems and limits)

Found while teaching the full-screen interface about streams ([20b-cli-ui.md](20b-cli-ui.md#messages-of-a-stream), D332 to D337, D343 to D347).

| Code | Effect | Proposal |
|---|---|---|
| **PRB-159** | **A header value with a line break cannot be typed.** The headers of a record are edited in an area of one `name=value` per line (D337), so a value that has a line break does not fit; the API accepts it | Rare; use `taba-cli publish --header`, or put the value in the body. If it is needed, an escape (`\n`) in the area |
| **PRB-160** | **The TUI reads a stream only with plain reads** (D333): partition and offset, moving nothing. Reading as a consumer group (members, leases, generation, cumulative commit) is not in the interface | `taba-cli consume --consumer-group` does it. For inspecting, the screen shows a group as a reference and moves it (D345, D347); a read as a member, with the commit of what was read, would take partitions from the group's real consumers, so if it comes it should be a group of its own, never the one of an application |

## 1. Unblocked

Can be answered **now**, in any order: they do not depend on another question or step.

### D68

- **State:** `[~]` partial · **Type:** design question

**Base versions of the connectors (the other languages): confirm the table.** The ones for **C#** (.NET Framework 4.6.1 and .NET 5) and for **Java 11, Python 3.9 and Node.js 18** are decided (D68.1, D68.2), and so are Go 1.7, PHP 5.6 and Ruby 2.1 (D68.3). The "base version" is the oldest version of each language that the connector agrees to run on. Instead of choosing each by eye, the proposal is a single rule, derived from what has already been decided: the base is the **oldest** that (1) speaks TLS 1.2 or higher (D69), (2) has an HTTP client with `PATCH` (D72) and, where the language has async, uses it (D71). The table that comes out of the rule is in [21-connectors.md](21-connectors.md), section 18.10.1: **C89 with `libcurl` 7.34, C++03 and Rust 1.70** for the languages still to do (PHP 5.6, Ruby 2.1 and Go 1.7 are done, D68.3) (the rule gave Python 2.7.9/3.4.3 and Node 0.12, and Java 11 leaves **Java 8** out only because of `PATCH`; D68.2 raised Python and Node.js). The question is: **are the rule and the table right for the languages still to do?** The same doubt as in Python and Node.js applies to C89 and C++03: an old base forbids the idioms the people of that language expect. Rust 1.70 is an estimate to close in the prototype.

### D70

- **State:** `[~]` partial · **Type:** design question

**Publishing the connectors.** Already decided: the place of each one (the rule "most popular and free"). Missing:
  - **D70.1.** The **organization name** and the package identifiers in each registry: Maven *groupId* (which requires a domain or a verified organization), NuGet, PyPI, Packagist, RubyGems, npm, crates.io and the Go module path (which is the repository's). (Decided for Maven: `io.github.rafaelpontani`, verified by the GitHub account, D242.)
  - **D70.2.** Does **PHP** (Packagist requires `composer.json` at the root) come from a **read-only mirror** by `git subtree split`? And are the connector versions **independent** of the server's, as proposed (own SemVer, declaring the contract version)? (Decided for the connectors in a registry: C#, Rust, Node.js, Python, Ruby, Java and Go take the release version, D229, D230, D231, D232, D242.)

### D75

- **State:** `[ ]` open · **Type:** design question

**Drain requested through the API that exceeds `drain.timeout`.** Today the node stays in `draining` (`error` log, without the save mark) until someone calls `DELETE /node/drain`; the text of [07-cluster.md](07-cluster.md) (section 6.10) only says what happens with the drain by signal (exits anyway). The proposal is to keep it so and say so in 6.10; the alternative is for the node to go back to `active` by itself. Origin: the drain requested through the API was not in the text of 6.10. Linked problem, **PRB-004** (logic, `cluster/drain`): A drain requested through the API that exceeds the deadline (or has a disk error) stays in `draining` without finishing or returning. Effect: The node stays out of rotation without the save mark, waiting for an operator `DELETE`.

### D76

- **State:** `[ ]` open · **Type:** design question

**`operations.allowed-ips` and the health checks.** [22-configuration.md](22-configuration.md) says to filter `/health/*` along with the rest, but `kubelet` and the load balancer call `/health/live` and `/health/ready` from IPs that the operator rarely lists. Questions: **D76.1** Do `/health/live` and `/health/ready` stay **outside** the filter (proposal, since they only say "alive" and "ready")? **D76.2** If they stay inside, is the `403` an `ErrorResponse` (as today) or a `HealthResponse`, given that [06b](17-operations-api.md) says these two routes never return `ErrorResponse`? Linked problem, **PRB-006** (definition, `http/operations`): `allowed-ips` also filters `/health/live` and `/health/ready`, and the `403` comes out as `ErrorResponse`, against what 06b says of these routes. Effect: The orchestrator may read `403` as a sick node.

### D77

- **State:** `[ ]` open · **Type:** design question

**`Retry-After` of the drain `503`.** Today fixed at 5 s. Proposal: keep it fixed (the client only needs to wait for the load balancer to remove the node); the alternative is a parameter.

### D80

- **State:** `[ ]` open · **Type:** design question

**Topic name and Windows reserved names.** The topic name becomes a folder name ([06a](16-client-api.md)), and `con`, `nul`, `aux`, `com1`... cannot be a folder on Windows. Proposal: the folder gets the `_` prefix when the name (without uppercase) is reserved; the alternative is to forbid those topic names. Linked problem, **PRB-008** (limit, `storage/messages`): A topic name equal to a Windows reserved name (`con`, `nul`...) does not become a folder. Effect: Publishing to that topic on Windows gives a disk error (`500`).

### D84

- **State:** `[ ]` open · **Type:** design question

**Rate limit defaults.** [22-configuration.md](22-configuration.md) leaves `ratelimit.publish.rps`, `consume.rps`, `admin.rps` and `burst` as "To be defined" (only `ops.rps` has a suggestion, 2). Without a value, the node today **does not limit** the category. Proposal: keep no limit by default (whoever installs chooses), and only suggest values in the documentation; the alternative is a generous default (for example 1000 rps for publishing and consumption, 20 for administration).

### D87

- **State:** `[ ]` open · **Type:** design question

**Does the `topics.volatile.max-count` ceiling apply to `POST /topics`?** Today only `autoCreate` is blocked (it is what [22-configuration.md](22-configuration.md) says), but a volatile queue created by `POST /topics` already enters the count, so `autoCreate` may be refused because of them. Proposal: keep only `autoCreate` blocked (whoever uses `POST` is the operator, who knows what they are doing).

### D89

- **State:** `[ ]` open · **Type:** design question

**Ceiling of the FIFO deduplication map.** `fifo.dedup.index.max-entries` is "To be defined" in [22-configuration.md](22-configuration.md). Question: what is the default and what to do on reaching it? The proposal is a per-topic ceiling (for example 1,000,000 keys) and, once reached, **refuse the new publication** with `503` and `Retry-After` (instead of forgetting window keys and silently duplicating); the alternative is to discard the oldest and log `warn`. Linked problem, **PRB-022** (limit, `engine/messages`): The FIFO deduplication map keeps one entry per publication of the window and has no ceiling (`fifo.dedup.index.max-entries` is "To be defined"). Effect: With unique keys per message, memory grows with throughput × 300 s; a burst of millions fills the map.

### D90

- **State:** `[ ]` open · **Type:** design question

**Defaults of the condition thresholds.** [22-configuration.md](22-configuration.md) leaves "To be defined" `stats.topics.backlog.depth`, `backlog.age`, `stalled-after`, `idle-after`, `group-stalled-deliveries`, `stats.disk.free-min` and `stats.topics.cache-ttl`. Today, without a value, the condition **does not fire** (and the cache does not exist). Question: what are the defaults, and should the condition come on? The proposal: `backlog.depth` 10000, `backlog.age` 15 min, `stalled-after` 5 min, `idle-after` 1 h, `group-stalled-deliveries` 5 (the doc's suggestion), `stats.disk.free-min` 1 GiB and `cache-ttl` 5 s. Together: `memory-pressure` today is `diskMessages > memoryMessages` (doc 11 says ">>"); accept that definition or use a ratio (for example, double)? Linked problem, **PRB-023** (risk, `engine/messages`): A FIFO group stuck on a message that nobody confirms (a consumer that goes down at each attempt) only leaves by `maxDeliveries` or by `ttl`; without them, the group stops forever. The `group-stalled` condition exists since step 12, but only fires with `stats.topics.group-stalled-deliveries`, which has no value. Effect: The group's backlog grows without warning while the limit is not defined.

### D91

- **State:** `[ ]` open · **Type:** design question

**Topic metrics in `/metrics`.** (a) `telemetry.topics.max-topics` is "To be defined"; today it is 1000 in `per-topic` mode. (b) In `per-topic` the series carry only the tags of `telemetry.topics.group-by-tags` (the doc says "plus the tags", without saying which): check. (c) `taba.topic.condition` only comes out in `per-topic`; in `by-tags` the proposal is not to emit. Question: do you confirm these three?

### D93

- **State:** `[ ]` open · **Type:** design question

**Position, block and first node.** [Doc 05](06-ring-and-replication.md) (section 7.1) did not say how the position on the ring is computed nor what the `{id}` of a block is. The implementation used: position = the first 8 bytes of the SHA-256 of the key; virtual node `<nodeId>#<i>`; block = the arc that ends at a virtual node, with `{id}` = its position in 16 hexadecimal digits; replicas = the next physical nodes on the ring. And the node with `cluster.first-node` starts alone only when the listing has **no network response**. Question: do you confirm? The alternative for the block is a fixed number of equal ranges of the hash space (for example 4096), independent of the nodes, which would give stable blocks when the cluster changes (synchronization would work by fixed range, not by an arc that splits).

### D96

- **State:** `[ ]` open · **Type:** design question

**Who sets the deadline of `PUT visibility` and of the ack, and the forwarding deadline.** **D96.1** [Doc 06c](18-cluster-api.md) says the invisibility coordinator is always the delivery owner, so the clock that sets `invisibleUntil` is its own. On `GET` and on `take` that holds; on `PUT` and on ack, whoever coordinates is the node that received the call, with its own clock (the owner does not know who received it). Proposal: accept (the clock difference between nodes is already accepted in at-least-once, doc 14, section 13.3); the alternative is to forward the `PUT` to the primary. **D96.2** The forwarding has a fixed deadline of 60 s in the code. Proposal: a `cluster.forward.timeout` parameter with that default. Linked problem, **PRB-034** (limit, `cluster/replication/forward`): The forwarding deadline is fixed (60 s) and the `502`/`504` after the body is sent (UC-MSG-017) has no test. Effect: No way to adjust the deadline nor to prove the behavior of a mute destination.

### D99

- **State:** `[ ]` open · **Type:** design question

**The vote when the candidate announced it went into failure.** `vote-remove` answers `yes` to whoever cannot reach the candidate; but a node in `failed` is alive and the channel with it stays up, so every voter answered `no` and [doc 05](07-cluster.md) (section 7.3) was not met ("the others are free to vote its deregistration"). Implemented: with `reason: node-failed`, the voter answers `yes` if its channel received the candidate's `node-state failed`; otherwise it checks whether it can reach it. Question: should the notice be checked this way, or should the `VoteRequest` carry the proof (the state the opener saw)?

### D102

- **State:** `[ ]` open · **Type:** design question

**`quorumAvailable` and `quorum-lost`.** [Doc 11](13-observability.md) says "fewer healthy nodes than the minimum of voters" and does not say whose point of view it is nor what happens with a one-node cluster. Implemented (provisional): each node counts itself and the peers with a connected channel, and the minimum is `min(cluster.vote.min-voters, members)`, so the first node of a new cluster does not come out in `quorum-lost`. In `scope=cluster` the summary's `quorumAvailable` is the AND of the nodes that answered. Question: do you accept? Alternative: also count the nodes that did not answer the `/health/cluster` query.

### D109

- **State:** `[ ]` open · **Type:** design question

**Channel constants that are not parameters.** Fixed in the code: the notice expires in the output queue in 10 s (`NOTIFY_TTL`); 3 consecutive `not-member` answers are enough to check whether the node was excluded (`EXCLUDED_AFTER`); the channel call has a deadline of `2 × cluster.channel.keepalive.interval` (minimum 500 ms), which is also the "time without a signal" that drops the channel. Question: do they become parameters (`cluster.channel.notify-ttl` etc.) or stay fixed and documented?

### D113

- **State:** `[ ]` open · **Type:** design question

**The FIFO receipt carries the group position.** The ack and the invisibility change reach any node, which only has the `id` and the `receiptToken`, but the block of a FIFO message comes from the group (which doc 17 does not say how to find). Implemented (provisional): `receiptToken = {position}-{guid}` only on FIFO. Question: do you accept? Alternative: put the `groupId` as a parameter of the ack and of the change (changes the client API).

### D114

- **State:** `[ ]` open · **Type:** design question

**What `delivery.get.max-attempts` counts and the default.** [Doc 13](12-delivery.md) (section 12.2) says the number of failures tolerated per `GET` is limited by it, with no value. Implemented (provisional): it counts each message whose invisibility register did not close (already after the `write.retry.*` retries); the `GET` moves to the next ID of the list, without waiting, up to **3** failures; it applies on each node that delivers, so a `GET` that also asks other nodes for messages (`take`) may add up to 3 failures per node. When exhausted, UC-CNS-020 (returns what it captured) or UC-CNS-021 (`503`) applies. Question: is the default 3? Should the ceiling be for the whole `GET`, and not per node?

### D115

- **State:** `[ ]` open · **Type:** design question

**Defaults of the volatile manager and the idleness query.** [Doc 10](22-configuration.md) left `topics.volatile.idle-check.retry-interval` (suggestion 30 s) and `topics.volatile.takeover.jitter` without a value. Implemented (provisional): 30 s and 2 s. The spread is a stable delay per queue (the hash of the `id` modulo the window), not drawn at random, and the first query of a queue that the node starts to manage happens at that delay after it appears in its set. `idleSeconds` is an integer (whole seconds, rounded down, which can only postpone the deletion), and the manager also bounds the idleness by the age of the queue (`now − createdAt`), because a node with no `GET` record answers the time since it started. Question: do you accept?

### PRB-005

- **State:** problem · **Type:** definition

(definition, `http (drain)`): In drain the node refuses **every** client call, including the ack and `PUT visibility`. With no other node to forward to, the consumer cannot confirm what it already received. Effect: The delivered message becomes ready again when the invisibility expires (duplicate) if the node stays in drain for longer than the `visibilityTimeout`. The `receiptToken` only becomes valid again after the `DELETE` or the restart. Proposal: during drain, in development mode, the ack and `PUT visibility` pass (only delivery and publishing are refused). Alternative: keep refusing everything.

### PRB-015

- **State:** problem · **Type:** risk

(risk, `http/ratelimit, http/client_ip`): With `client-ip.trusted-proxies` empty (the default), any client forges `X-Forwarded-For` and chooses its own IP. Effect: Escapes the rate limit (each request with a new IP) and makes the node keep a counter per invented IP, until the pruning of the counters already full (above 4096). Doc 12 accepts the risk only for the node behind a load balancer. Proposal: the default without a load balancer is `client-ip.headers.enabled=false`. Alternative: keep and document the risk.

### PRB-017

- **State:** problem · **Type:** risk

(risk, `engine/tokens`): Validating a token with an unknown `id` answers faster than an existing `id` with a wrong secret (it does not compute the hash). Effect: In theory it allows discovering, by response time, which `id`s exist. The `id` is not a secret (it appears in logs) and the 256-bit secret cannot be guessed, so the damage is low. Proposal: accept (low damage). Alternative: compute a padding hash for the unknown `id`.

### PRB-019

- **State:** problem · **Type:** limit

(limit, `engine/messages`): Finding the middle message to demote (`nth(len/2)`) and checking the ready ones already delivered when `maxDeliveries` changes scan the topic's memory (the `maxDeliveries` check and the on-demand queries read the messages in pages; the oldest message comes from the age order). Effect: Demotion costs O(n) per message on a large topic, holding the topic lock. Proposal: swap for an ordered structure with position when measured. No design question.

### PRB-025

- **State:** problem · **Type:** limit

(limit, `engine/messages, http/metrics`): `diskBytes` (and `bytes`) sums the lengths of the topic's bodies (in the rows and in the `bodies` table, D192) with one query per topic, which reads every row of the topic, at each read of `/metrics/topics*` and, in the `by-tags` and `per-topic` modes, at each scrape of `/metrics`. Since the bodies went into the database there is no longer one file system call per message, but the read is still proportional to the messages on disk. `taba.storage.disk.usage` and `.duration` were left out for the same reason. Each read also measures all the topics listed. Effect: With many messages on disk or many topics, the read gets slow and costs disk. Proposal: keep the sum of the sizes in memory per topic (added on write, subtracted on removal, read once when the topic opens) and measure only what changed.

### PRB-026

- **State:** problem · **Type:** incomplete

(incomplete, `telemetry/process`): `process.memory.usage`, `process.thread.count`, `process.open_file_descriptor.count` and `process.cpu.utilization` only exist on Linux (they read `/proc`); on Windows and macOS there is only `process.uptime`. Effect: The node dashboard lacks memory, threads, files and CPU outside Linux. Proposal: per-platform system calls (they need `unsafe` or a dependency), or accept that only Linux has these metrics.

### PRB-039

- **State:** problem · **Type:** limit

(limit, `engine/messages/blocks`): Listing the IDs of a block reads the database rows by position range (index) but scans the in-memory map of the whole topic at each chunk, and sorts the rows of all topics together. Effect: The cost grows with the messages in memory × blocks × sources; acceptable while memory is bounded by `memory.limit`. Proposal: measure; an in-memory index by position would solve it.

### D117

- **State:** `[ ]` open · **Type:** design question

**Default fraction of trace sampling.** [Doc 10](22-configuration.md) left the `parentbased_traceidratio` fraction "to be defined". Implemented (provisional, step 12b): **0.1** (10% of the parentless traces); `OTEL_TRACES_SAMPLER_ARG` changes it. Question: do you accept 0.1? Alternative: 1.0 (everything), like the SDK default, leaving the reduction to the Collector.

### D118

- **State:** `[ ]` open · **Type:** design question

**Interval of the overflow summary.** Implemented (provisional, step 12b): an `info` log (`taba.storage.overflow`) every 60 s, only if there was overflow, with the number of messages in the window (UC-OPS-034). The interval is a constant. Question: do you accept 60 s? Does it become a parameter?

### PRB-050

- **State:** problem · **Type:** limit

(limit, `telemetry/otlp`): the OTLP export reads only the essentials of the `OTEL_*` variables: the deadline of each send is fixed (10 s), the per-signal variables (`OTEL_EXPORTER_OTLP_METRICS_ENDPOINT` etc.) do not apply to metrics (for traces and logs the SDK reads them), there is no compression, `OTEL_BSP_*` and `OTEL_BLRP_*` are the ones the SDK reads from the process environment, and the JSON log on `stdout` carries neither `trace_id` nor `span_id`. Effect: a collector that requires another deadline, compression or per-signal endpoint only works with the SDK. Proposal: read `OTEL_EXPORTER_OTLP_TIMEOUT` and `OTEL_EXPORTER_OTLP_COMPRESSION` in `config/otlp` and put the trace ids in the JSON when the span is sampled.

### D95

- **State:** `[ ]` open · **Type:** design question

**The node's own IP.** The `join` carries the node's `addresses`, and the node needs to know its own. Implemented (provisional, step 16): `cluster.advertise-addresses` (list of IPs) and, without it, the local address of a UDP socket "connected" to `cluster.entry-address` (nothing is sent); if the discovery fails, the node does not start and tells you to define the parameter. Question: do you accept? Alternative: always require the parameter.

### D119

- **State:** `[ ]` open · **Type:** design question

**The trace context between nodes.** Implemented (provisional, step 16): the HTTP `Transport` carries the `traceparent` of the current span and the cluster port opens a child span when the call carries it (only then: the heartbeat and background tasks generate no trace). The in-memory network of the tests does not carry the header. Question: do you accept? Still to decide whether `tracestate` also travels and whether the received span should always exist, even without `traceparent` (more noise, sampled).

### D120

- **State:** `[ ]` open · **Type:** design question

**HTTP transport deadlines and constants.** Fixed in the code (provisional, step 16): open the connection 5 s, received TLS handshake 10 s, graceful stop of the cluster port 10 s, idle connection kept 60 s, certificate expiry warning repeated hourly, intermediate certificates followed up to 4. The whole call follows the caller's deadline (`cluster.channel.keepalive.interval × 2`, `write.commit.timeout`...). Question: do they stay fixed and documented, or become parameters?

### PRB-051

- **State:** problem · **Type:** risk

(risk, `cluster/transport/http`, `cluster/service`): the cluster recognizes the caller by the connection's source IP, and the HTTP `Transport` does not pin the outgoing IP. On a node with several interfaces (or NAT), the system may choose an IP different from the one informed in `cluster.advertise-addresses`, and the peer answers `403` `cluster.not-member` to a member. Effect: a node that does not communicate with its peers, without a clear error. Proposal: with an explicit, local `cluster.advertise-addresses`, pin the outgoing IP (`HttpTransport::bound_to` already exists, only the tests use it); or identify the member by the certificate/`nodeId` instead of the IP.

### PRB-154

- **State:** problem · **Type:** limit

**The AMQP contract drivers pause after an error of the broker.** The Go and C# drivers of `connectors/gateway-contract-broker/drivers/amqp` sleep 50 ms before asking the client library whether the error closed the channel or the whole connection: on a loaded machine the library may not have marked it yet, and the line fails with the wrong level. **Proposal:** wait for the close notification of the library in each driver, verified with the broker suites against RabbitMQ and Taba ([KI-046](36f-known-issues.md#ki-046-tests-that-still-depended-on-time)).

### D121

- **State:** `[ ]` open · **Type:** design question

**The wait for the notice's `take` (`cluster.notify.wait`).** Implemented (provisional, step 17a): the topic's notice owner accumulates the ready ones for `cluster.notify.window` (100 ms), sends **one** notice with the quantity to **one** node with a listener (rotating), waits `cluster.notify.wait` for it to come fetch and, if it did not (or came and some were still left), moves on to the next node with a listener, until the messages or the nodes run out; the default wait time ended at 50 ms. The notified node counts `fetched` or `empty` according to the `take` the notice provoked. Question: does 50 ms do (the wait is that of a `take` on the same network)? Alternative: a larger value, or proportional to the channel RTT with the node.

### D103

- **State:** `[ ]` open · **Type:** design question

**Healthy blocks and `under-replicated`.** Doc 11 talks of "healthy replicas" without saying what healthy is nor the expected. Implemented (provisional): healthy is the block owner `active` in the table with the channel up (the node itself counts); the expected is the number of owners the ring gives (`min(replication.factor, members)`, so two nodes with factor 3 do not stay `under-replicated` forever); `blocksBelowReplication` includes the blocks below the quorum, and `under-replicated` appears when there are more blocks below replication than below the quorum; `syncingBlocks` counts the blocks with some `syncing` owner. Question: should the expected always be `replication.factor`? Should a node in `draining` count as healthy?

### D112

- **State:** `[ ]` open · **Type:** design question · **Depends on:** D107 (exit (b), the secondary coordinates).

**Forwarding the FIFO publication and `fifo.forward.max-attempts`.** [Doc 17](09-topics.md) (section 16.4) says to forward through the mechanism of section 6.9 and, on `421`, re-read the table. Implemented (provisional): a call of its own between nodes (`POST /cluster/topics/{topic}/fifo/publish`), because the distributor also publishes to FIFO and has no client request to forward; the client token is not checked again on the primary (whoever received the call already checked it); on `421` the node waits `write.retry.backoff` and re-reads **its own** table, without fetching the primary's; `fifo.forward.max-attempts` is 3. Question: do you accept? Alternative: the primary returns its own table on the `421`. **Depends on:** D107 (exit (b), the secondary coordinates).

### D128

- **State:** `[ ]` open · **Type:** design question

**The per-group round within the band.** Fair delivery chooses the group's band by size (power of 2); on a band tie the code chooses the oldest message among the groups of the band (and the newest on the next turn), so two small groups of similar size alternate by age, not by round (UC-GRP-007). The text of [12-delivery.md](12-delivery.md) (section 12.11) speaks of a round. Question: should the per-group round apply within the band? The proposal is to keep by age, which is fair between groups of similar size, and say so in 12.11.

### D223

- **State:** `[ ]` open · **Type:** design question

**The Java SDK of the Pulumi provider.** The bridge generates it. The Central Portal account, the verified namespace (`io.github.rafaelpontani`) and a signing key already exist, because the Java connector is published there (D242). Question: is Java worth it before someone asks for it? The proposal is to wait for the first request, then add `java` to `generate.sh` and `package.sh`, a publishing job with its variable and the setup in [27-ci-cd.md](27-ci-cd.md#pulumi-provider).

### D224

- **State:** `[ ]` open · **Type:** design question

**The listing in the Pulumi Registry.** The registry lists a provider by a pull request to `pulumi/registry` (`community-packages/package-list.json`, with the repository `rafaelpontani/pulumi-taba` and the schema `provider/cmd/pulumi-resource-taba/schema.json`, which the mirror already has) and reads its Releases; Pulumi reviews it, as the OpenTofu team did for the Terraform provider. It also asks for `docs/_index.md` and `docs/installation-configuration.md` in the repository. Question: when? The proposal is after the first final version is published and checked, with the two documents added to the mirror then.

### D244

- **State:** `[ ]` open · **Type:** design question

**A participant accepts phase 1 of a member change at any version of its table.** `register` and `unregister` carry only the operation and the change: the participant checks that the change fits its table (`Membership::register_as`), not that its table is the one the coordinator has. A participant one change behind (it was left out of the previous change, or lost its commit, and the `membership` frame of that change has not arrived yet) commits the next change on top of the old table: the same version number, other members. When the frame of the change it missed arrives, its version is not ahead of the table's and `Membership::learn` drops it; the frame of the next change "does not fit the table" and is dropped too. The table stays different from the others' until something replaces it. A path that leaves a participant behind: the exclusion by vote (`ClusterService::unregister_node`) leaves out of its phase 1 the peers whose channel the coordinator sees as down, even one that has just answered the vote, while the join that follows sends its phase 1 to every member by call. It is the reading of [KI-034](36a-known-issues.md#ki-034-a-restarted-node-in-the-table-together-with-the-old-one-in-an-overloaded-hunt), not a confirmed one. Proposal: phase 1 carries the coordinator's table version and a participant at another version refuses it with `cluster.conflict`, so the coordinator rolls back and tries again once the participant has caught up through the frame (which waits in the outgoing queue until the `confirm`). The open point is compatibility: the structures of the cluster protocol have `deny_unknown_fields`, so during a rolling update a node of an earlier release refuses a `register` with the new field; the field would only go to the members that announced a version that understands it (`ClusterService::peer_supports`), and those versions are only known after a round of the upgrade. Alternatives: (a) that field, sent only to who supports it; (b) no field: a participant that drops a frame whose `operationId` it never applied asks a peer for the whole table (`list-nodes`) and replaces its own; (c) the exclusion by vote counts as down only the members that did not answer the vote, which closes the path above but not the general case.

### D247

- **State:** `[~]` partially resolved (the part decided is [D247 in the decisions](30-decisions.md#a-get-asks-the-owner-whose-channel-has-just-reopened-d247)) · **Type:** design question

**D247.1: a `GET` without `waitTime` answers empty while an owner with ready messages has its channel down.** A `GET` asks for a `take` only the owners whose channel is up and not silent (`Signals::ready_peers`, `Channels::is_reachable`). While the channel of an owner that the table says has ready messages is down (a network blip, the owner falling before its exclusion), a `GET` without `waitTime` on this node answers with what it has locally, maybe nothing, and the client reads an empty answer as an empty queue: the reason why a `GET` with failures answers `503`, never empty ([12-delivery.md](12-delivery.md#what-happens-inside)). A `GET` with `waitTime` is not affected: it becomes a listener. Proposal: when nothing was delivered and an owner with ready messages was skipped because of its channel, answer `503` with `Retry-After`, as a `GET` with failures does. Against it: a node that fell keeps its messages out of reach until the exclusion, and every short `GET` on the others with an empty local list would answer `503` meanwhile instead of empty.

### D349

- **State:** `[ ]` open · **Type:** design question

**Kafka batch compression** (milestone 8, item 2; reopens D307). Most Kafka producers compress (`franz-go` and several frameworks by default), and the gateway refuses a compressed batch with `UNSUPPORTED_COMPRESSION_TYPE`. Options: (a) decompress on `Produce` and store the records uncompressed, keeping the format on disk (D291) and costing CPU and disk; (b) keep the compressed batch as it came, as Kafka does, and decompress only for the JSON API, the compaction and the key of each record. Proposal: (a) first, with `flate2`, `snap`, `lz4_flex` and a zstd decoder, measured with the OMB; (b) later, if the disk matters more than the CPU.

### D354

- **State:** `[ ]` open · **Type:** design question

**Delayed retry with TTL and dead-letter in the AMQP gateway** (milestone 8, item 4). The most common retry pattern of RabbitMQ is a wait queue with a short `x-message-ttl` whose expired messages go back by `x-dead-letter-exchange`. Taba refuses a TTL below 60 s and deletes an expired message. Proposal: a TTL from 1 s, the per-message `expiration`, and an expired message moved to the dead-letter queue when the queue has one (a new `deadLetterOnExpiry` of the topic, on by default only for queues declared by AMQP). Open: the cost of the expiry scan with short TTLs.

### D355

- **State:** `[ ]` open · **Type:** design question

**The `x-delayed-message` exchange** (milestone 8, item 1). The plugin is common, and Taba already delays a publication (`delaySeconds`, D200). Proposal: the exchange is a distributor with the routing of `x-delayed-type`, and the header `x-delay` (milliseconds) becomes the `delaySeconds` of each copy, rounded up; a FIFO target refuses it (as `delaySeconds` does). Open: the plugin delays the routing, Taba delays the delivery, so a binding made during the wait is not reached.

### D356

- **State:** `[ ]` open · **Type:** design question

**Message priorities** (milestone 8, item 13). RabbitMQ 4.2 turned priorities on in quorum queues and 4.3 has 32 levels; the gateway refuses `x-max-priority` and ignores the `priority` property. Proposal: a `maxPriority` of the queue (up to 32), the delivery index of each owner ordered by priority and then by age, and the native API with a `priority` field. Open: a node delivers its own highest first, not the cluster's (the same approximation as the order of a queue).

### D357

- **State:** `[ ]` open · **Type:** design question

**Direct reply-to** (milestone 8, item 6). The RPC pattern of MassTransit, NServiceBus and Celery publishes with `reply_to: amq.rabbitmq.reply-to` and consumes the reply without declaring a queue. Proposal: a volatile queue per connection, created at the first `basic.consume` on that name, with a name that encodes the node and the connection, so a reply published on any node reaches it; removed when the connection closes, and a reply to it then dropped.

### D358

- **State:** `[ ]` open · **Type:** design question

**Single active consumer** (milestone 8, item 11). `x-single-active-consumer` gives one consumer at a time with the others in reserve, the way to keep order with a standby. Proposal: a lease of the queue held by one consumer in the cluster (the same idea as the partition leases of the stream groups, D293), renewed by its deliveries and released when the connection closes. Open: how it combines with the delivery of a queue spread over several owners.

### D359

- **State:** `[ ]` open · **Type:** design question

**Queue length limit** (milestone 8, item 8). `x-max-length`, `x-max-length-bytes` and `x-overflow` (`drop-head`, `reject-publish`, `reject-publish-dlx`) are refused. Proposal: the count of the queue checked at publication (`reject-publish` answers `basic.nack`, `drop-head` removes the oldest), with the count of a cluster being approximate (`queue.declare-ok` already is); a tolerance written in the documentation.

### D360

- **State:** `[ ]` open · **Type:** design question

**Several virtual hosts in the AMQP gateway** (milestone 8, item 7). Only `/` is served today. Proposal: a vhost becomes a prefix of the topic names (with the rule of the AMQP names), and the prefixes of the token decide which vhosts it reaches; `/` keeps no prefix, so nothing that exists changes.

### D352

- **State:** `[ ]` open · **Type:** design question

**More SASL mechanisms in the Kafka gateway** (milestone 8, item 9). Only `PLAIN` with a token is served; managed Kafka services use SCRAM, OAUTHBEARER or mTLS. Proposal: SCRAM-SHA-256/512 with keys derived from the token when it is created (so only new tokens), and mTLS mapping a client certificate to a token; OAUTHBEARER waits for OIDC (advanced authentication, out of scope).

## 2. Blocked by another decision or step

They are answered **after** what is in **Depends on** (or together).

### D97

- **State:** `[ ]` open · **Type:** design question · **Depends on:** D104 (the same table version).

**The member's state in the table and the epoch.** `Member.state` (`syncing`, `active`...) is a field of the member table, but the change from `syncing` to `active` is not a two-phase membership change: the node that became ready announces the state by signal (`node-state` `active`, to all, with retries, and repeated every `cluster.channel.keepalive.interval`), and each node changes the field in its own table **without raising the `version`**. Question: should the epoch go up, or should the state leave the table and live only in the heartbeat? Proposal: keep it so (the epoch keeps counting only joins and leaves, and `membership-divergent` does not fire because of the state); if the channel arrives, the heartbeat starts to carry the state. **Depends on:** D104 (the same table version).

### D104

- **State:** `[ ]` open · **Type:** design question · **Depends on:** D97 (if the epoch starts to count the state, the condition changes).

**`membership-divergent` only between nodes.** The heartbeat carries the table version, but arrives with up to `cluster.channel.keepalive.interval` of delay, and deriving the condition from it would make it blink at every membership change. Implemented: the condition only exists in `scope=cluster` (different versions among the nodes that answered); `scope=node` and `taba.cluster.condition` do not show it. Question: do you accept, or should the node compare it with the version the peers say they have, accepting the blinking? **Depends on:** D97 (if the epoch starts to count the state, the condition changes).

### D88

- **State:** `[ ]` open · **Type:** design question · **Depends on:** D92 (the group ceiling and the per-group window).

**Memory ceilings of the index.** On the fair queue the index's memory already has a ceiling: the ready list (`delivery.ready-list.size`), the invisible list (`delivery.invisible-list.size`, with the `expiry` table) and the per-group counters; the other messages are only counted, and the engine reads the metadata when it needs them. What is left: (1) `delivery.fair.max-groups` needs a default (today no ceiling; the doc 10 suggestion is 100000); (2) the FIFO queue keeps one entry per message, because each group's list is complete by design; (3) the cluster's replica table keeps the ID and age of each replica. Question: set the `max-groups` default and accept items 2 and 3 as they are, or bound them too (the FIFO queue with each group's list in the database, the replicas without an in-memory table)? Linked problem, **PRB-020** (definition, `engine/messages/index`): `delivery.fair.max-groups` has no default (doc 10 suggests 100000). Without it, a producer that invents a `groupId` per message creates a group per message. Effect: Memory and choice time grow with the number of groups in the lowest band. **Depends on:** D92 (the group ceiling and the per-group window).

### D92

- **State:** `[ ]` open · **Type:** design question · **Depends on:** D88 (`delivery.fair.max-groups`).

**Per-group rates.** `GroupStats` promises `publishRate`, `consumeRate` and `ackRate` per group, and the groups have no ceiling. Question: how to measure without a per-group window? The proposal: keep the window only for the `stats.topics.top-groups` largest groups of each topic (recomputed on reading `/groups?top=N`), and leave the rates absent on the others; the alternative is a compact per-group window (count per 10 s, 30 buckets) with the `delivery.fair.max-groups` ceiling. Linked problem, **PRB-024** (incomplete, `http/topic_stats`): `GroupStats` does not carry `publishRate`, `consumeRate` and `ackRate`: a rate window per group would cost memory proportional to the number of groups, which has no ceiling. Effect: The noisy producer can only be found by the size of the group, not by its throughput. **Depends on:** D88 (`delivery.fair.max-groups`). Step 12b did not implement it: it waits for this decision.

### D85

- **State:** `[ ]` open · **Type:** design question · **Depends on:** D84 (the burst only exists with `rps`).

**Burst (`ratelimit.burst`) without a value.** Today the rate rounded up applies, at least 1 (one second of room). Proposal: keep it and write that in [19-errors-and-limits.md](19-errors-and-limits.md); the alternative is a mandatory `ratelimit.burst` when there is `rps`. **Depends on:** D84 (the burst only exists with `rps`).

### D351

- **State:** `[ ]` open · **Type:** design question · **Depends on:** PRB-145 (the administration APIs).

**Kafka Connect and a schema registry on Taba** (milestone 8, item 5). They are why many companies stay on Kafka. Neither is tested against the gateway; Connect reads the configuration of its internal topics (`DescribeConfigs`), which is not served. Proposal: a contract test in `connectors/gateway-contract-broker` that runs Kafka Connect in distributed mode with a file connector, and a schema registry (Confluent, Karapace or Apicurio), and fixes what fails.

### D353

- **State:** `[ ]` open · **Type:** design question · **Depends on:** PRB-143 (the share APIs only exist in flexible versions).

**Share groups (KIP-932, Kafka 4.2)** (milestone 8, item 12). Queue semantics on a Kafka topic: consumers share partitions, each record is acknowledged, released or rejected, with a count of attempts. Proposal: an acquisition lock per offset on a stream partition, kept by the primary and replicated with the groups, with the share APIs in the gateway.

### D350

- **State:** `[ ]` open · **Type:** design question · **Depends on:** D349 (transactional producers usually compress).

**Kafka transactions and exactly-once** (milestone 8, item 15; reopens D295). Kafka Streams `exactly_once_v2`, Flink transactional sinks and Debezium/Connect with exactly-once need them. Proposal: a transaction coordinator per `transactional.id` on the ring, the control batches in the log, the last stable offset and `read_committed` reads, and the transactional offset commit. It is the largest item of the milestone: a plan of its own.

### D361

- **State:** `[ ]` open · **Type:** design question · **Depends on:** multi-region (out of scope, [32-roadmap.md](32-roadmap.md#out-of-scope-for-now)).

**Shovel and federation** (milestone 8, item 16). RabbitMQ moves messages between brokers and regions with them. Proposal: decide with multi-region; until then, a consumer that republishes to another cluster does the same.

### D362

- **State:** `[ ]` open · **Type:** design question · **Depends on:** D250 (the base of the long-lived protocols).

**The MQTT gateway** (milestone 8, item 14). RabbitMQ serves MQTT 5 natively. Proposal: MQTT 3.1.1 and 5.0 on the base of the AMQP gateway, with sessions, QoS 0 and 1, retained messages and wildcards over distributors; the design is a plan of its own.

## Sources and evidence

- Each item cites its evidence: the code module, the test or the run described in [23-operations.md](23-operations.md) and [13-observability.md](13-observability.md).
- The roadmap that closes these pending items is in [32-roadmap.md](32-roadmap.md).
