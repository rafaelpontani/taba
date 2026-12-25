---
title: "Known issues: fixed"
summary: "The intermittent tests and known issues already fixed, kept as history and for when one comes back: each with its cause, fix, verification and the history of occurrences and attempts. The open ones are in 36a."
type: reference
status: partial
verified-on: 2026-12-25 @ d7dd5c6
sources: [connectors/gateway-contract-broker/drivers/kafka/node/driver.js, crates/taba-node/tests/volatile_cluster.rs, connectors/gateway-contract-broker/drivers/amqp/rust/src/main.rs, connectors/gateway-contract/drivers/java/build-and-run.sh, connectors/terraform/scripts/verify-release.sh, connectors/gateway-contract/drivers/run.sh, crates/taba-node/src/cluster/recovery/mod.rs, crates/taba-node/src/cluster/recovery/restoration.rs, crates/taba-node/src/cluster/recovery/finish.rs, crates/taba-node/tests/restore_lives.rs, crates/taba-node/tests/regroup.rs, crates/taba-node/src/engine/messages/blocks.rs, connectors/gateway-contract/drivers/go/main.go, connectors/gateway-contract/scenarios/aws/sqs-standard.scn, connectors/gateway-contract/scenarios/taba/limits-sqs.scn, crates/taba-node/tests/partition.rs, crates/taba-node/tests/batch.rs, crates/taba-node/src/cluster/replication/definitions.rs, crates/taba-node/tests/cold_start.rs, crates/taba-node/src/cluster/channel/mod.rs, crates/taba-node/tests/channel.rs, crates/taba-node/tests/failures.rs, crates/taba-node/tests/replication.rs, crates/taba-node/tests/notify.rs, crates/taba-node/tests/common/cluster.rs, crates/taba-node/src/cluster/sync/mod.rs, crates/taba-node/src/cluster/service/mod.rs, .github/workflows/build-connector-java.yml, .github/workflows/contract-gateway.yml, connectors/omb/lib.sh]
---

# Known issues: fixed

> Read first: [25-testing.md](25-testing.md).

This file holds the sections of the issues already **fixed**, as history and for when one comes back; the table below is their index. The open ones are in [36a-known-issues.md](36a-known-issues.md), with their index in [36-known-issues.md](36-known-issues.md), which also has the pattern of a section and the rules for moving one between the files. A section here is never deleted: if the issue comes back, it moves back to [36a-known-issues.md](36a-known-issues.md) as `Reopened`.

| Code | Issue | Status | Found on | Fixed on |
|---|---|---|---|---|
| KI-057 | [A connected node whose ready messages nobody asks for](#ki-057-a-connected-node-whose-ready-messages-nobody-asks-for) | Fixed | 2026-12-25 | 2026-12-25 |
| KI-056 | [A stream with records removed by ifEmpty right after its primary restarted](#ki-056-a-stream-with-records-removed-by-ifempty-right-after-its-primary-restarted) | Fixed | 2026-12-24 | 2026-12-25 |
| KI-055 | [The confirmed end of a stream read before a restarted primary knew it](#ki-055-the-confirmed-end-of-a-stream-read-before-a-restarted-primary-knew-it) | Fixed | 2026-12-24 | 2026-12-24 |
| KI-053 | [Transaction tests that failed under load, and an ack that never closed the quorum](#ki-053-transaction-tests-that-failed-under-load-and-an-ack-that-never-closed-the-quorum) | Fixed | 2026-12-23 | 2026-12-23 |
| KI-052 | [Stream tests that failed when the machine stopped for half a second](#ki-052-stream-tests-that-failed-when-the-machine-stopped-for-half-a-second) | Fixed | 2026-12-23 | 2026-12-23 |
| KI-051 | [A topic creation of the Node driver that fails before the broker has the metadata](#ki-051-a-topic-creation-of-the-node-driver-that-fails-before-the-broker-has-the-metadata) | Fixed | 2026-12-22 | 2026-12-22 |
| KI-049 | [A test that counted on the ring giving a queue to the new node](#ki-049-a-test-that-counted-on-the-ring-giving-a-queue-to-the-new-node) | Fixed | 2026-12-08 | 2026-12-09 |
| KI-046 | [Tests that still depended on time](#ki-046-tests-that-still-depended-on-time) | Fixed | 2026-12-05 | 2026-12-05 |
| KI-045 | [A queue taken as empty after one second without an answer](#ki-045-a-queue-taken-as-empty-after-one-second-without-an-answer) | Fixed | 2026-12-05 | 2026-12-05 |
| KI-044 | [An exclusion measured from after a shutdown that took seconds](#ki-044-an-exclusion-measured-from-after-a-shutdown-that-took-seconds) | Fixed | 2026-12-05 | 2026-12-05 |
| KI-043 | [An unknown delivery tag that the Rust driver saw as accepted](#ki-043-an-unknown-delivery-tag-that-the-rust-driver-saw-as-accepted) | Fixed | 2026-12-03 | 2026-12-08 |
| KI-041 | [A chaos run that did nothing because every first publication waited for a mute node](#ki-041-a-chaos-run-that-did-nothing-because-every-first-publication-waited-for-a-mute-node) | Fixed | 2026-11-28 | 2026-11-28 |
| KI-040 | [The Java drivers of the gateway contract that do not find the Maven dependency plugin](#ki-040-the-java-drivers-of-the-gateway-contract-that-do-not-find-the-maven-dependency-plugin) | Fixed | 2026-11-26 | 2026-12-09 |
| KI-039 | [A drained node checked for the old message after the synchronization had brought it back](#ki-039-a-drained-node-checked-for-the-old-message-after-the-synchronization-had-brought-it-back) | Fixed | 2026-11-26 | 2026-11-26 |
| KI-037 | [Two backup tests that consume fewer messages than the bucket gave back](#ki-037-two-backup-tests-that-consume-fewer-messages-than-the-bucket-gave-back) | Fixed | 2026-11-17 | 2026-12-01 |
| KI-036 | [A grep -q at the end of a pipe that fails a check that passed](#ki-036-a-grep--q-at-the-end-of-a-pipe-that-fails-a-check-that-passed) | Fixed | 2026-11-17 | 2026-11-17 |
| KI-035 | [Java drivers of the gateway contract that share the whole Maven folder](#ki-035-java-drivers-of-the-gateway-contract-that-share-the-whole-maven-folder) | Fixed | 2026-11-17 | 2026-11-17 |
| KI-033 | [A pending register on the secondary checked before it arrived](#ki-033-a-pending-register-on-the-secondary-checked-before-it-arrived) | Fixed | 2026-11-10 | 2026-11-10 |
| KI-032 | [A delivery checked on the copies before they learned of it](#ki-032-a-delivery-checked-on-the-copies-before-they-learned-of-it) | Fixed | 2026-11-10 | 2026-11-10 |
| KI-031 | [An exclusion whose two phases are not counted on both nodes](#ki-031-an-exclusion-whose-two-phases-are-not-counted-on-both-nodes) | Fixed | 2026-11-10 | 2026-11-10 |
| KI-030 | [A node restarted at the same address that joins outside the window of the vote](#ki-030-a-node-restarted-at-the-same-address-that-joins-outside-the-window-of-the-vote) | Fixed | 2026-11-10 | 2026-11-10 |
| KI-029 | [A failure notice that counts reconnections of the channel under load](#ki-029-a-failure-notice-that-counts-reconnections-of-the-channel-under-load) | Fixed | 2026-11-10 | 2026-11-10 |
| KI-028 | [A new deadline that does not reach every copy in 30 s on arm64](#ki-028-a-new-deadline-that-does-not-reach-every-copy-in-30-s-on-arm64) | Fixed | 2026-11-09 | 2026-12-07 |
| KI-027 | [A token test that found a piece of the secret in the salt](#ki-027-a-token-test-that-found-a-piece-of-the-secret-in-the-salt) | Fixed | 2026-11-09 | 2026-11-09 |
| KI-026 | [An acknowledged message brought back by an older life](#ki-026-an-acknowledged-message-brought-back-by-an-older-life) | Fixed | 2026-11-09 | 2026-11-09 |
| KI-025 | [A cold-start vote that does not close in 30 s](#ki-025-a-cold-start-vote-that-does-not-close-in-30-s) | Fixed | 2026-11-09 | 2026-11-09 |
| KI-024 | [A probe that does not end with the node missing in 30 s](#ki-024-a-probe-that-does-not-end-with-the-node-missing-in-30-s) | Fixed | 2026-11-09 | 2026-11-09 |
| KI-023 | [A node excluded while it synchronizes that cannot come back](#ki-023-a-node-excluded-while-it-synchronizes-that-cannot-come-back) | Fixed | 2026-11-09 | 2026-11-10 |
| KI-022 | [A large ReceiveMessage of the older Go SDK that loses its connection under load](#ki-022-a-large-receivemessage-of-the-older-go-sdk-that-loses-its-connection-under-load) | Fixed | 2026-11-08 | 2026-11-09 |
| KI-021 | [A count of an emulator right after a receive](#ki-021-a-count-of-an-emulator-right-after-a-receive) | Fixed | 2026-11-08 | 2026-11-09 |
| KI-020 | [A message delivered twice after the reunion of a partition](#ki-020-a-message-delivered-twice-after-the-reunion-of-a-partition) | Fixed | 2026-11-07 | 2026-11-09 |
| KI-019 | [A batch test that counted the calls before the background commit](#ki-019-a-batch-test-that-counted-the-calls-before-the-background-commit) | Fixed | 2026-11-07 | 2026-11-07 |
| KI-018 | [A second channel that is not closed first](#ki-018-a-second-channel-that-is-not-closed-first) | Fixed | 2026-11-05 | 2026-11-05 |
| KI-017 | [A node that stops answering and is not excluded in 30 s](#ki-017-a-node-that-stops-answering-and-is-not-excluded-in-30-s) | Fixed | 2026-11-04 | 2026-11-10 |
| KI-016 | [A replication test whose 14 publications missed the isolated node](#ki-016-a-replication-test-whose-14-publications-missed-the-isolated-node) | Fixed | 2026-11-03 | 2026-11-03 |
| KI-015 | [A sync test whose second store found the database locked on arm64](#ki-015-a-sync-test-whose-second-store-found-the-database-locked-on-arm64) | Fixed | 2026-11-03 | 2026-11-03 |
| KI-014 | [A consume with ack that fails once in docker/validate.sh after a drain](#ki-014-a-consume-with-ack-that-fails-once-in-dockervalidatesh-after-a-drain) | Fixed | 2026-11-03 | 2026-11-04 |
| KI-013 | [An exclusion vote that fails once in the full suite](#ki-013-an-exclusion-vote-that-fails-once-in-the-full-suite) | Fixed | 2026-10-29 | 2026-11-10 |
| KI-011 | [A lost ready signal that the hunt does not correct in time](#ki-011-a-lost-ready-signal-that-the-hunt-does-not-correct-in-time) | Fixed | 2026-10-29 | 2026-11-10 |
| KI-010 | [A register that checked the message before taking it](#ki-010-a-register-that-checked-the-message-before-taking-it) | Fixed | 2026-10-27 | 2026-11-28 |
| KI-012 | [A channel burst that does not reach the other node in the hunt](#ki-012-a-channel-burst-that-does-not-reach-the-other-node-in-the-hunt) | Fixed | 2026-10-29 | 2026-11-05 |
| KI-009 | [The chaos run: a delivery past the limit and an ack the owner never applied](#ki-009-the-chaos-run-a-delivery-past-the-limit-and-an-ack-the-owner-never-applied) | Fixed | 2026-10-27 | 2026-10-27 |
| KI-008 | [A restarted test node that loses its port to another test](#ki-008-a-restarted-test-node-that-loses-its-port-to-another-test) | Fixed | 2026-10-26 | 2026-11-09 |
| KI-007 | [A definition offered to a node that was still joining](#ki-007-a-definition-offered-to-a-node-that-was-still-joining) | Fixed | 2026-10-26 | 2026-11-09 |
| KI-006 | [A channel accept that locked the peers twice](#ki-006-a-channel-accept-that-locked-the-peers-twice) | Fixed | 2026-10-26 | 2026-10-26 |
| KI-004 | [A notice test that waits 30 s once in the full suite](#ki-004-a-notice-test-that-waits-30-s-once-in-the-full-suite) | Fixed | 2026-10-20 | 2026-11-08 |
| KI-003 | [Rejoining after a symmetric partition](#ki-003-rejoining-after-a-symmetric-partition) | Fixed | 2026-10-19 | 2026-10-20 |
| KI-002 | [A healthy channel that does not come back](#ki-002-a-healthy-channel-that-does-not-come-back) | Fixed | 2026-10-18 | 2026-10-19 |
| KI-001 | [Lock-order inversion when choosing replicas](#ki-001-lock-order-inversion-when-choosing-replicas) | Fixed | 2026-10-18 | 2026-10-18 |

## KI-057: A connected node whose ready messages nobody asks for

**Status:** Fixed · **Found on:** 2026-12-25 · **Fixed on:** 2026-12-25

- **Test:** `tests/chaos_transactions.rs::a_range_of_seeds_applies_every_transaction_once_and_whole` (nightly `chaos.yml`, seed 359008; UC-TRX-024).
- **Symptom:** `input 7: 0 in the queue, 1 in the stream`, and the same for about a third of the inputs: 180 outputs in the queue for 273 records in the stream. The transactions were whole; the queue was read only through node 1, which never brought the messages owned by one of the other nodes.
- **Cause:** the server. After a fall both nodes open the channel. When the peer's connection was accepted while this node's own attempt was still on its way, and that attempt then failed, `Channels::failed` marked the channel as down with the peer's connection alive. Nothing marks it as up again while that connection lives, so `is_reachable` answered no and `Signals::ready_peers` left the peer out of every `GET`, although its heartbeats kept saying how many ready messages it had.
- **How it was found:** the seed alone failed in 11 of 18 local runs, 6 processes at a time. With temporary log lines, node 1 knew of 46 ready messages on node 2 and never asked for them, and node 2 delivered the 46 to a `GET` made on it. In the runs with the log of the node on, each of the 4 that failed had one "channel with the node down" more than "reestablished", and the 2 that passed had as many of one as of the other.
- **Fix (2026-12-25, in the server):** an attempt that fails with another connection in place does not take the channel down nor count towards the vote.
- **Test of the fix:** `tests/channel.rs::an_attempt_that_fails_after_the_peer_opened_the_channel_does_not_take_it_down` (UC-CAN-030) holds this node's attempt in the in-memory network until the peer's connection is accepted, and then makes it fail. It fails without the fix.
- **Verification:** the seed, 18 runs with the fix under the same load: no failure (11 of 18 before). The new test, 20 runs, 5 at a time: no failure.

**History**

| Date | Event |
|---|---|
| 2026-12-25 | Found in the nightly `chaos.yml` (run 51772379883, seeds 359000 to 359200) at seed 359008; cause found and fixed the same day. |

## KI-056: A stream with records removed by ifEmpty right after its primary restarted

**Status:** Fixed · **Found on:** 2026-12-24 · **Fixed on:** 2026-12-25

- **Where:** `ensure_stream_empty` and `put` (`crates/taba-node/src/http/topics/mod.rs`), the check of `DELETE /topics/{topic}?ifEmpty=true` and of `PUT /topics/{topic}?recreate=if-empty` on a stream.
- **Symptom:** `204` (or `201` in the `PUT`), and the stream is removed with its records, where `409 topic.not-empty` is expected.
- **Cause:** two. (1) The `DELETE` took as empty a partition whose `endOffset` is not above its `startOffset`, and the `endOffset` is the confirmed end, which a primary that has just restarted counts from 0 until a replica fetches from it ([KI-055](#ki-055-the-confirmed-end-of-a-stream-read-before-a-restarted-primary-knew-it)). (2) The `PUT` counted only the messages of queues, which a stream does not have: it recreated any stream when an immutable field changed (`cleanupPolicy`, for example), with no restart needed.
- **Fix (2026-12-25, D395):** both ask the primary of each partition for the end of its log, not for the confirmed end: a record that is not confirmed yet is also a record.
- **Verification:** `delete_if_empty_keeps_a_stream_whose_records_the_quorum_has_not_confirmed` holds the fetches of the replicas and deletes a stream with a record in the log of its primary and `endOffset` 0 (the state of the primary that restarted, without the restart, whose result depends on who leads in the meantime), and `put_with_recreate_if_empty_keeps_a_stream_that_retains_records` changes the `cleanupPolicy` of a stream with a record: both fail without the fix.

**History**

| Date | Event |
|---|---|
| 2026-12-24 | Found by reading who else uses the `endOffset` of KI-055, and reproduced with a temporary change of its test: the 3 runs in which the restarted node led the partition and answered `endOffset` 0 removed the stream; the other 9 answered `409`. |
| 2026-12-25 | The `PUT` found when fixing the `DELETE`; both fixed as above. |

## KI-055: The confirmed end of a stream read before a restarted primary knew it

**Status:** Fixed · **Found on:** 2026-12-24 · **Fixed on:** 2026-12-24

- **Test:** `transactions_cluster.rs` › `a_process_that_restarts_with_its_disk_joins_while_the_transactions_are_in_use` (UC-TRX-012).
- **Symptom:** `one record`, `left: Number(0)`, `right: 1`: the `endOffset` of the stream was 0 after the transaction that wrote its record had answered `committed`.
- **Cause:** a log that is opened again only counts as confirmed once the quorum says so, so a node that restarts and leads the partition answers `endOffset` 0 until a replica fetches from it. The record is in its log and is not lost. The test read `GET /topics/{topic}/partitions` once and took the first `200`.
- **Fix (2026-12-24, in the test):** `applied_once` waits until something is confirmed and then checks that it is one record. The behaviour of the server stays as it is and is written in the [limits of the streams](53-streams.md#limits-and-what-is-not-done-yet).
- **Verification:** with the fetches to the restarted node held for 3 s (a temporary change of the test), the reading of before fails with the same message in 5 of the 6 runs in which that node led the partition, and in none of the 14 in which another one did; the new reading passes in the 20 runs, 11 of them with that node leading. Without the hold, 24 runs of the whole file, 4 at a time: no failure.

**History**

| Date | Event |
|---|---|
| 2026-12-24 | Failed once in the `Server (build and tests, arm64)` job of the pull request #245 (`cf6c174`); the same commit passed in the same job of the candidate v0.3.36-rc.1 and when repeated. Cause found in the code, reproduced and fixed as above. |

## KI-053: Transaction tests that failed under load, and an ack that never closed the quorum

**Status:** Fixed · **Found on:** 2026-12-23 · **Fixed on:** 2026-12-23

- **Test:** `transactions_cluster.rs` › `a_decided_transaction_is_applied_by_the_next_coordinator` (UC-TRX-012), `an_open_transaction_survives_the_loss_of_its_coordinator_and_of_the_partitions_it_led` (UC-TRX-020).
- **Symptom:** five: `503 cluster.quorum-unavailable` where the test expected `202`; `waited 60 s for the event taba.transaction.applied`; `the node also leads partitions of the stream`; `ClusterNotMember` in a publication; and a test that never ended, with one core busy and not even the 60 s limit going off.
- **Cause:** (1) the same as [KI-052](#ki-052-stream-tests-that-failed-when-the-machine-stopped-for-half-a-second): `write.commit.timeout` at 400 ms, and a call sent only once. (2) **A defect of the server:** the commit of the ack reached one copy and was lost with the coordinator before it reached the owner; from then on that copy answered `message.not-found` to every ack, and with only two nodes left the quorum never closed. (3) The test took for granted that the coordinator also led a partition of the stream, which depends on the ids of the nodes. (4) A node that had just been excluded passed the `403 cluster.not-member` of another node on to its client. (5) The test looked for an id coordinated by a chosen node in a search with no end and no `await`: which node leads what comes from the ids of the nodes, and in about 0.3% of the runs that node leads none of the 16 internal partitions.
- **Fix (2026-12-23):** (1) the file starts the cluster with 5 s and the calls that can be repeated are repeated with the same `id`; (2) a copy that already consumed the message agrees with the ack (D390); (3) the test chooses a coordinator that leads a partition; (4) the client gets `503 stream.primary-unavailable`, which it repeats; (5) the test chooses the id and the coordinator together, in a search with a limit.
- **Verification:** `an_ack_that_reached_one_copy_before_its_coordinator_was_lost_does_not_hold_the_message_forever` holds the commits of the ack to the owner, loses the coordinator and acks again: it fails without the fix. 48 runs of the whole file, 6 at a time: no failure and no hang.

**History**

| Date | Event |
|---|---|
| 2026-12-23 | Failed in the `Server (build and tests, arm64)` job of the candidate of v0.3.34, which was not published; the hunt that followed, with the logs on, showed the others. The search with no end hung 1 of 328 runs of its test; the ring rebuilt from the node ids of that log gave 9, 7 and 0 partitions to the three nodes. Fixed and verified as above. |
| 2026-12-24 | Came back once in the same job, in the first attempt of the candidate of v0.3.35 (not published), in the test added the day before: `waited 60 s for: the copy consumed the messages`. A defect of the test: the in-memory network holds a whole batch, and when the register of the second ack left in the same batch as the commit of the first, it was held too, in every attempt; the owner never answered, the ack ended with `503 cluster.quorum-unavailable` and nobody sent it again. Forcing that order reproduces it every time. The acks now go one at a time, the next one when the commit before is on the way. With the order forced the test passes, and without the fix (2) it still fails. |

## KI-052: Stream tests that failed when the machine stopped for half a second

**Status:** Fixed · **Found on:** 2026-12-23 · **Fixed on:** 2026-12-23

- **Test:** `stream_cluster.rs` › `when_a_primary_is_excluded_a_replica_takes_over_with_every_confirmed_record` (UC-LOG-034) and `a_publication_on_any_node_reaches_the_primary_and_every_replica`.
- **Symptom:** a publication answered `503 cluster.quorum-unavailable` ("The replicas of the partition did not confirm the records in time.") where the test expects `201`.
- **Cause:** the tests run with `write.commit.timeout` at 400 ms, and a pause of the machine longer than that ends the wait. In 24 runs, 4 at a time, the 3 that failed were 3 separate processes whose answers have a `requestId` of the **same millisecond**: the whole machine had stopped. The answer is right, and a publication cannot be repeated in these tests, because the reads count the records.
- **Fix (2026-12-23):** no test of this file is about a commit that runs out of time, so all of them start the cluster with 5 s.
- **Verification:** 48 runs of the binary, 6 at a time, with the disk of the machine busy: no failure.

**History**

| Date | Event |
|---|---|
| 2026-12-23 | Failed once in a full run on Windows with the disk almost full, and in 3 of 24 runs in a row; fixed and verified as above. |

## KI-051: A topic creation of the Node driver that fails before the broker has the metadata

**Status:** Fixed · **Found on:** 2026-12-22 · **Fixed on:** 2026-12-22

- **Test:** `connectors/gateway-contract-broker/run.sh --protocol kafka --target reference node` (Kafka gateway contract, reference target: Apache Kafka, without Taba), variants `node-current-3.9` and `node-current-4.1` (kafkajs).
- **Symptom:** 60 of 61 lines passed on each version: `produce-fetch.scn:2` (3.9) and `admin.scn:3` (4.1), both a `createTopic`, failed with `UNKNOWN_TOPIC_OR_PARTITION`, in the job `Kafka scenarios on Apache Kafka` of pull request #225 (run [51201336441](https://github.com/rafaelpontani/taba/actions/runs/51201336441)).
- **Cause:** after `createTopics`, kafkajs asks for the metadata of the new topic and waits only while the answer is `LEADER_NOT_AVAILABLE`; a broker that does not have the metadata yet answers `UNKNOWN_TOPIC_OR_PARTITION`, and kafkajs fails the creation with it.
- **Fix (2026-12-22):** the driver creates with `waitForLeaders: false` and asks for the metadata until every partition has a leader, taking both answers as not ready yet; the usual timeout of the driver is the safety net.
- **Verification:** 3 runs in a row of the Node driver on the reference target, 61/61 on Kafka 3.9 and on 4.1 in each; on the Taba target, 64/64.

**History**

| Date | Event |
|---|---|
| 2026-12-22 | Failed once on pull request #225; the driver waits for the leaders; verified as above. |

## KI-049: A test that counted on the ring giving a queue to the new node

**Status:** Fixed · **Found on:** 2026-12-08 · **Fixed on:** 2026-12-09

- **Test:** `tests/volatile_cluster.rs::the_managed_set_is_derived_from_the_table_and_a_new_node_manages_only_once_ready`.
- **Symptom:** `panicked at crates/taba-node/tests/volatile_cluster.rs:460:5: the ring gave queues to the new node`, in the job `Server (build and tests, amd64)` of pull request #192 on 2026-12-08 (a pull request that only changed documentation); the other 7 tests of the binary passed.
- **Cause:** the test creates 24 volatile queues, starts node 4 and expects at least one of them to fall on its stretch of the ring. The IDs of the queues and of the nodes are drawn on every run, and node 4 takes about a quarter of the ring (`ring.virtual-nodes` = 128), so none of the 24 fell on it about once in a thousand runs ((3/4)^24). No defect of the node: the test depended on a draw.
- **Fix (2026-12-09):** once the three nodes have node 4 in the table, the ring with node 4 is known, so the test creates more queues until one falls on node 4's stretch (up to 200, a bound that only guards against a broken ring); the result no longer depends on the draw.
- **Verification:** the path of the extra queues forced (starting with no queue) passed 5 of 5 runs; the binary `volatile_cluster` passed 40 of 40 runs, 4 processes at once, on Windows.

**History**

| Date | Event |
|---|---|
| 2026-12-08 | Failure on pull request #192 (job `Server (build and tests, amd64)`). |
| 2026-12-09 | The test creates queues until one falls on node 4; verified as above. |

## KI-046: Tests that still depended on time

**Status:** Fixed · **Found on:** 2026-12-05 · **Fixed on:** 2026-12-05

- **Test:** many, in the server, the connectors and the Kafka contract drivers: most were written before the rule "wait for a signal, not for a time" (D246) or escaped its conversion.
- **Symptom:** none yet in most of them; each could fail on a slow or loaded runner with no defect. [KI-045](#ki-045-a-queue-taken-as-empty-after-one-second-without-an-answer) was one of them failing.
- **Cause:** the result depended on how long something took: loops with a fixed number of attempts and a pause (40 × 25 ms is a deadline of one second); assertions on a measured duration; safety nets of 2 to 20 s; a port held for 400 ms; a log trim judged by the ratio between two durations; faults of the chaos run lasting a drawn time; unit tests of the backup and of the in-memory network on the real clock; two waits with no deadline at all (`cold_start`).
- **Fix (2026-12-05):** the waits ask for a state until it holds, with the common safety net (`eventually_some`, `eventually_collect`, `eventually_async`); "the `GET` was woken" is read from a count of the long polls that ended by their deadline, instead of a measured time; the confirmed broadcast of the channel answers whether every peer confirmed; the trim of the excluded log calls the test between two chunks; each fault of the chaos run lasts until the clients went on; the unit tests of the backup and of the in-memory network pause the clock (the restore lock reads the clock a test can pause); the port is released when the restart finds it taken; the cancellation tests of the connectors trust the type of the error, not the duration.
- **Verification:** the full server suite (1609 passed, 0 failed, 1 ignored); 104 runs of the 26 test binaries with converted waits, 5 processes at once: no failure; the Rust connectors (498 passed; the 3 packaging tests, which need LF line endings, pass with them) and the C# unit tests (62 passed per target), on Windows. The Go, Java, Python, Ruby and PHP tests and the contract drivers were not run yet: they run in Docker.
- **What stays tied to time, on purpose:** [25-testing.md](25-testing.md#waiting-for-a-signal-not-for-a-time). One case is still open: [PRB-154](32-roadmap.md).

**History**

| Date | Event |
|---|---|
| 2026-12-05 | Audit of every test that waits, asked after KI-045; the tests converted. |

## KI-045: A queue taken as empty after one second without an answer

**Status:** Fixed · **Found on:** 2026-12-05 · **Fixed on:** 2026-12-05

- **Test:** `tests/stream.rs::a_session_on_one_node_receives_from_many_queues_published_on_any_node` (UC-ENT-033).
- **Symptom:** the last count, `left: 14, right: 18` (13 to 16 seen): once in a full run of the server tests, and 5 of 24 runs of the binary under load, on Windows.
- **Cause (confirmed):** in the test. After the visibility expired it read each queue until a read with `waitTime=1` came back empty, taking that second without an answer as the end; under load the messages became visible again later than that.
- **Fix (2026-12-05):** the test reads each queue until its six messages came back, with long polling; the 30 s deadline is only the safety net.
- **Verification:** 144 runs of the `stream` binary, 24 processes at once with the `backup` and `stream_cluster` binaries beside them: no failure.

**History**

| Date | Event |
|---|---|
| 2026-12-05 | Found in a full run; reproduced under load (5 of 24); the test fixed; 144 runs with no failure. |

## KI-044: An exclusion measured from after a shutdown that took seconds

**Status:** Fixed · **Found on:** 2026-12-05 · **Fixed on:** 2026-12-05

- **Test:** `tests/backup.rs::an_unreachable_node_with_a_fresh_heartbeat_is_not_excluded_until_the_heartbeat_expires` (UC-BKP-020, UC-BKP-021).
- **Symptom:** `the exclusion waited for the heartbeat to expire (82.252ms)`: 4 failures in 20 runs of the whole `backup` binary, 4 processes at once, on Windows.
- **Cause (confirmed):** in the test. It counted the 900 ms from after `shutdown()` returned, but the heartbeat of the node stops during the shutdown, which on the loaded machine took up to 2.7 s (about 10 ms with no load): by the time it returned, the heartbeat had often expired already. Measured with temporary output: from before the shutdown the exclusion always took at least 1.47 s (`backup.dead-after` is 1.5 s in the test).
- **Fix (2026-12-05):** the test measures no time: the node emits `taba.backup.exclusion_released` when a held exclusion goes on, and the test waits for it with `liveness=dead`. The first fix of the same day (counting the time from before the shutdown) still depended on the clock and was replaced.
- **Verification:** with the signal, 20 runs of the `backup` binary, 4 processes at once: no failure.

**History**

| Date | Event |
|---|---|
| 2026-12-05 | Found while repeating the backup tests under load; cause measured; the test fixed; 20 runs with no failure. |
| 2026-12-05 | The measured time replaced by the event `taba.backup.exclusion_released`; 20 runs with no failure. |

## KI-043: An unknown delivery tag that the Rust driver saw as accepted

**Status:** Fixed · **Found on:** 2026-12-03 · **Fixed on:** 2026-12-08

- **Test:** the broker gateway contract tests, job "Scenarios on RabbitMQ" (`contract-gateway-broker.yml`), driver `rust-current` on RabbitMQ 4.4 (and, on 2026-12-08, `java-current` on 3.13), line `consume.scn:33` (`ack tag=9999 => error=406 closed=channel`).
- **Symptom:** `FAIL consume.scn:33 ack :: expected error 406 but the call worked` (288 of 289 lines passed), on pull request #168, which changed no code.
- **Cause:** the driver. `basic.ack` has no answer; the broker closes the channel with `406` later. After an asynchronous call the driver makes a synchronous one (`barrier`, a passive `exchange.declare`) so that the close shows up on the same line, but `barrier` asked for the channel through `channel()`, which opens a new one when the current one is no longer open. When the broker's `channel.close` arrived before that line, the declare ran on a new channel, worked, and the `406` was lost. Nothing wrong in Taba or in RabbitMQ.
- **Fix:** `barrier` uses the channel of the call and never opens another. If the channel is no longer open (or the declare finds it closing), the reason comes from the connection's events (`Connection::events_listener`, where lapin also reports a channel the broker closed); the events already received are dropped when a channel is opened. On 2026-12-08 the same fix went to the drivers that had the same `barrier` (Java, Python, Node.js and C#): the reason of the closed channel comes from `Channel.getCloseReason()` (Java), the `_closing_reason` that pika keeps in the channel (Python: a call on a closed channel only raises "Channel is closed."), the `close`/`error` events of amqplib (Node.js) and `CloseReason` of the channel (C#, both client versions). The Go driver already used the channel of the call and read the reason from `NotifyClose`.
- **Verification:** `connectors/gateway-contract-broker/run.sh --target reference rust` (289/289 lines on RabbitMQ 3.13 and on 4.4) and `run.sh rust` (350/350 lines on a Taba node), locally on 2026-12-03, and the CI of pull request #168. On 2026-12-08: `run.sh --target reference java python node csharp` (336/336 lines in each of the 16 runs: both variants, RabbitMQ 3.13 and 4.4) and `run.sh java python node csharp` (397/397 lines in each variant on a node of v0.3.28).

**History**

| Date | Event |
|---|---|
| 2026-12-03 | Failed once on pull request #168 (run 47212686078, RabbitMQ 4.4); the same line passed on 3.13 in the same run. Fixed in the driver the same day. |
| 2026-12-08 | Reopened: the same line failed with `java-current` on RabbitMQ 3.13 on pull request #189, which changed no driver (run 48026085966, 335 of 336 lines). The Java, Python, Node.js and C# drivers had the same `barrier` as the Rust one before the fix. |
| 2026-12-08 | Fixed again: the four drivers use the channel of the call and read the reason of its close; verified with the reference and the Taba runs above. |

## KI-041: A chaos run that did nothing because every first publication waited for a mute node

**Status:** Fixed · **Found on:** 2026-11-28 · **Fixed on:** 2026-11-28

- **Test:** `tests/chaos.rs::a_range_of_seeds_keeps_the_guarantees` (nightly `chaos.yml`, seed 332081; UC-CHS-001).
- **Symptom:** `seed 332081: the run did nothing: Summary { published_ok: 0, published_fail: 0, published_indeterminate: 6, ... }`. Each of the six publishers made a single publication, and all six ended indeterminate.
- **Cause:** the test. The first fault of the seed mutes node 2 at the start; a publication whose primary is the mute node, or that enters through it, waits for the client's 3 s (`CALL_TIMEOUT`), and the faults ran for only 2.5 s (`CHAOS`), so each publisher stopped after its first call. No guarantee was broken; the run simply had nothing to check. Seeds 332052 (3 confirmed) and 332043 (18) had the same start and passed by little.
- **Fix:** the faults go on past `CHAOS` until a publication is confirmed (up to 8 × `CHAOS`). Each fault impairs one node at most, so the next ones let a publication through. The check "the run did nothing" stays.
- **Verification:** seed 332081 confirmed 68 publications in the local run; the hunt of the chaos run below (KI-010) used the same code.

**History**

| Date | Event |
|---|---|
| 2026-11-28 | Failed in the nightly `chaos.yml` (run 46142166605, seeds 332000 to 332200) at seed 332081; fixed in the test the same day. |

## KI-040: The Java drivers of the gateway contract that do not find the Maven dependency plugin

**Status:** Fixed · **Found on:** 2026-11-26 · **Fixed on:** 2026-12-09

- **Where:** job `gateway-contract` (`contract-gateway.yml`), the Java drivers (`java-v2`, `java-v2old` and the others), step `connectors/gateway-contract/drivers/java/build-and-run.sh`.
- **Symptom:** every Java driver ended with `the driver did not finish (no SUMMARY)` and, in its log, `[ERROR] No plugin found for prefix 'dependency' in the current project and in the plugin groups [org.apache.maven.plugins, org.codehaus.mojo] available from the repositories [local (/root/.m2/repository), central (https://repo.maven.apache.org/maven2)]`. Seen on pull request #133 on 2026-11-26; the drivers of the other languages passed in the same run, and the job passed when re-run. On #140 the same evening, with the plugin already called by its full coordinates, the job on the emulators failed with `Could not transfer artifact org.apache.maven.plugins:maven-dependency-plugin:pom:3.11.0 from/to central`, and the job of the Java connector (`build-connector-java.yml`, JDK 21) with `Could not transfer artifact org.apache.maven.plugins:maven-source-plugin:pom:3.3.1 from/to central (https://repo.maven.apache.org/maven2): status code: 429, reason phrase: Too Many Requests (429)`. On 2026-12-08 the job `Kafka scenarios on a Taba node` (`contract-gateway-broker.yml`) of the back-merge #191 failed the same way (`Cache not found`, then `maven-dependency-plugin:pom:3.11.0` with `429`).
- **Cause:** **Maven Central limits the rate of the GitHub runners** (`429 Too Many Requests`). No Maven job of the CI kept its local repository, so every run downloaded every plugin and SDK again, and the Java drivers start together; Maven 3.9 already repeats a request answered with 429 three times, and the limit lasted longer than that. A goal by prefix first reads the metadata of the plugin groups, which is why the first failure said `No plugin found for prefix`: a read answered with 429.
- **Fix (2026-11-26):** the Maven local repository is cached between runs (`actions/cache` of `${{ runner.temp }}/m2`, key from the hash of the `pom*.xml` files) in every pull-request job that runs Maven: `build-connector-java.yml`, `build-connector-omb.yml`, the OMB steps of `contract-connectors.yml` and both jobs of `contract-gateway.yml`; the variable `TABA_M2_DIR` makes `connectors/gateway-contract/drivers/run.sh` and `connectors/omb/lib.sh` mount that folder ([27-ci-cd.md](27-ci-cd.md#the-workflows-githubworkflows)). The parallel Java drivers share it with the file locks of the resolver (`aether.syncContext.named.factory=file-lock`): without them, two drivers downloading the same artifact into one folder failed with `java.io.IOException: No such file or directory`. The call by full coordinates stays (one request less). A pull request only restores the caches of its branch, of its base and of `main`, so `.github/workflows/maven-cache.yml` fills them on `main` (every week, on a push that changes the dependencies, and by hand). While reproducing it on Windows, `build-and-run.sh` came out with CRLF and `sh` broke in the container: `.gitattributes` now checks every `*.sh` out with LF ([PRB-113](30-decisions.md#resolved-problems-prb)).
- **Verification:** on the pull request of the fix (#141) the first run saved one cache per job and the second run restored it in all six (`Cache restored from key: m2-…` in the Java connector JDK 11 and 21, the OMB build, the contract job and both gateway jobs), all green. If it comes back with the cache restored, the cause is another one: reopen this section.
- **Do not:** re-run the job in a loop without reading the log.

**History**

| Date | Event |
|---|---|
| 2026-11-26 | Every Java driver failed on pull request #133 with `No plugin found for prefix 'dependency'`; passed when re-run. Not reproduced in 48 local runs. The driver now calls the plugin by its full coordinates. |
| 2026-11-26 | On #140 the job on the emulators and the Java connector (JDK 21) failed with `Could not transfer artifact` from Central, one of them with `429 Too Many Requests`: the cause is the rate limit of Central. Maven repository cached in the CI, file locks for the parallel drivers, `*.sh` with LF. Locally: the three Java drivers in parallel over an empty Docker volume pass 290/290 lines each. |
| 2026-11-26 | Fixed: on #141 the second run restored the Maven cache in all six jobs and passed. The same evening the OMB build of #142 (without the cache yet) failed once more with `Could not transfer artifact` from Central. |
| 2026-11-26 | It came back on the back-merge #144 (`Cache not found`, then `Could not transfer artifact` from Central): the caches of #141 were saved on `refs/pull/141/merge`, which no other pull request reads, and the Maven jobs only run on pull requests. `maven-cache.yml` fills the caches on `main`. |
| 2026-12-02 | It came back in the `Connector packages` job of `release.yml` (v0.3.24 on #156 and v0.3.25-rc.1: `Could not transfer artifact org.apache.maven.plugins:maven-source-plugin:pom:3.3.1` with `429`), the one Maven job without a cache, on purpose. Re-run passed. Fix: the release packaging (and the same job of `ci.yml`) downloads from Google's mirror of Maven Central ([D248](30-decisions.md#release-builds-download-maven-from-a-mirror-of-maven-central-d248)); locally all 394 downloads of the Java connector build went to the mirror. |
| 2026-12-09 | It came back on #191 (2026-12-08) in the `Kafka scenarios on a Taba node` job: `Cache not found`, then `429`. `actions/cache` only saves when the job passes, so a first run with a new key that fails with 429 saves nothing and the next one starts from nothing again; and `maven-cache.yml` did not fill the caches of `contract-gateway-broker.yml`. Fix: every Maven job restores with `actions/cache/restore` and saves with `actions/cache/save` and `if: always()` (a failed run under a `-partial-` key that the next one completes), and `maven-cache.yml` also calls `contract-gateway-broker.yml`. actionlint, zizmor and `pinned-deps.sh` clean; the re-run of #191 and the runs of the pull request confirm it. |

## KI-039: A drained node checked for the old message after the synchronization had brought it back

**Status:** Fixed · **Found on:** 2026-11-26 · **Fixed on:** 2026-11-26

- **Test:** `tests/recovery.rs::a_node_that_left_by_drain_recovers_the_lost_messages_before_it_returns_as_a_new_node` (UC-DRN-018, UC-RTN-001, UC-RTN-003, UC-RTN-013).
- **Symptom:** `assertion failed: !messages_of(node3).holds(TOPIC, &lost.id)`, in the job `Server (build and tests, amd64)` of pull request #134 (a change of `.gitattributes` and docs only); the other 11 tests of the file passed.
- **Cause (confirmed):** in the test, not in the server. `rejoin_as_new` clears the local state and redoes the bootstrap with a new ID; with `replication.factor=3` on three nodes the new node owns every block, so its synchronization brings the recovered message back, as it should. The test checked that node 3 no longer held the message as soon as it was in the table, a race with that synchronization: it passed only when it looked before the copy arrived. With the check moved after `wait_joined` (the node active), it failed 1 time in 1.
- **Fix (2026-11-26, in the test):** the clearing is shown by a second message that only node 3 holds and nobody declared lost (`only_here`): no owner can give it back, so it must be gone after the return. The test then waits for the node to be active and checks that it got `lost` back from its owners.
- **Verification:** the test alone 30 times and the whole `recovery` binary 30 times (6 processes at once, 5 rounds) on Windows: no failure.

**History**

| Date | Event |
|---|---|
| 2026-11-26 | Failed once in the CI of pull request #134; cause read from `rejoin_as_new` and confirmed by checking after the node is active (fails every time); the test checks a message only the node had; 60 runs with no failure. |

## KI-037: Two backup tests that consume fewer messages than the bucket gave back

**Status:** Fixed · **Found on:** 2026-11-17 · **Fixed on:** 2026-12-01

- **Test:** `tests/backup.rs::a_full_disk_evicts_the_bodies_already_in_s3_and_reading_one_goes_back_to_the_bucket` (UC-BKP-028, UC-BKP-029) and `tests/backup.rs::after_a_crash_the_survivor_waits_for_the_heartbeats_to_expire_and_restores` (UC-BKP-022, UC-BKP-023, UC-BKP-026), both in the same run; the hunt also caught `a_message_acked_before_the_journal_reaches_the_bucket_does_not_come_back_from_s3` (UC-BKP-046) with the same cause.
- **Symptom:** the first ends with `assertion left == right failed, left: 1, right: 6` on the `consume` after the eviction (one message of six); the second with `waited 30 s for: the 6 messages to come back`; the third with an empty `consume` (`index out of bounds: the len is 0`). Seen in the `Server (build and tests, amd64)` job of the `release.yml` of v0.3.19-rc.1 (run 44198194183), and 3 times in 144 runs of the `backup` binary under `docker/hang-hunt.sh` (8 processes at once).
- **Cause:** a `GET` without `waitTime` asks for a `take` only the owners whose channel is live (`Signals::ready_peers`). Under load the channels of the test's cluster dropped and reopened (every direction within 4 ms) 20 to 30 ms before the `GET`: the peers had not spoken on the new links yet, so the `GET` skipped both owners and answered with what the node had itself (nothing, in the kept log: `local=0 peers=[]` with 6 messages on the other two nodes). The bodies coming back from S3 were not involved. The tests expected one `GET` to bring every message; the second hid each partial batch for 300 s, so it could never count 6 again.
- **Fix (2026-12-01, in the tests):** `consume_until` adds the batches up until every message came (a state, not a number of tries), in the three tests and in the five others of `backup.rs` that expected every message from one `GET` (`publishing_never_waits_for_s3…`, `the_journal_keeps_the_last_state…`, which the verification hunt caught twice, `a_message_consumed_before_the_delay…`, `a_planned_stop_flushes_everything…` and `volatile_queues_and_dead_letters_are_backed_up_too`). The behavior of the server is documented in [12-delivery.md](12-delivery.md#the-three-scenarios), and the server was fixed too: a `GET` now asks an owner whose channel has just reopened ([D247](30-decisions.md#a-get-asks-the-owner-whose-channel-has-just-reopened-d247), test `tests/replication.rs::a_get_right_after_the_channels_reopen_still_asks_the_other_owners`, which failed 3 times in 3 without the fix and passed 20 in 20 with it, 4 processes at once). What a `GET` answers while the channel is down is [D247.1](30-decisions.md).
- **Verification:** the hunt of the whole `backup` binary (25 rounds of 8 processes, with the full suite running on the same machine in rounds 5 to 7) had no failure of the tests of this issue; the two failures of `the_journal_keeps_the_last_state…` it caught were the same single `consume`, fixed. After that fix, 15 more rounds of 8 processes (120 runs) passed with no failure.

**History**

| Date | Event |
|---|---|
| 2026-11-17 | Both failed together in the candidate v0.3.19-rc.1 (amd64); the failed job was run again. |
| 2026-12-01 | `docker/hang-hunt.sh backup` failed 2 times in 18 rounds (and a third test with the same shape); with temporary `HUNT` lines in `consume`, `take_remote` and `take_for_peer`, the next hunt failed in round 1 and the log showed the skipped owners right after the channels reopened. Tests changed to add the batches up; D247 opened. |

## KI-036: A grep -q at the end of a pipe that fails a check that passed

**Status:** Fixed · **Found on:** 2026-11-17 · **Fixed on:** 2026-11-17

- **Test:** the `Terraform provider (mirror)` job of `release.yml` (`connectors/terraform/scripts/verify-release.sh`), step `tofu: install <version> from the files`.
- **Symptom:** `write /dev/stdout: broken pipe` and then `FAILED: tofu did not install rafaelpontani/taba 0.3.18-rc.3`, right after the same step passed with `terraform`; the provider was installed.
- **Cause (confirmed):** `run version -json | grep -q ...` under `set -o pipefail`. `grep -q` exits at the first match and closes the pipe; when the CLI is still writing, it ends with `broken pipe` and a non-zero code, and `pipefail` makes the whole line fail although the match was found. Whether it fails depends on which side finishes first.
- **Fix:** the output is read whole into a variable and `grep -q` reads the variable (`grep -q ... <<<"$out"`). Same change in the other scripts of the release path that run with `pipefail`: `connectors/pulumi/examples/scenarios.sh` (`stack output`) and `docker/validate.sh` (`cluster status`, `topic list`). The Helm tests run their checks in `bash -c` without `pipefail`, and the wait of `gateway-contract/lib.sh` is inside an `until`, which only waits again.
- **Verification:** `set -o pipefail; seq 1 200000 | grep -q '^1$'` failed 50 times in 50; with the output in a variable, 0 in 50.

**History**

| Date | Event |
|---|---|
| 2026-11-17 | Failed the `Terraform provider (mirror)` job of v0.3.18-rc.3 with the provider installed; reproduced with `seq` and fixed in the three scripts. |

## KI-035: Java drivers of the gateway contract that share the whole Maven folder

**Status:** Fixed · **Found on:** 2026-11-17 · **Fixed on:** 2026-11-17

- **Test:** the gateway contract tests (`connectors/gateway-contract/run.sh`) on a Taba node, driver `java-v2` (the three Java drivers start in parallel).
- **Symptom:** `the driver did not finish (no SUMMARY)`, and its log ends with `cp: cannot create regular file '/root/.m2/./settings-docker.xml': File exists`; the other drivers pass every line.
- **Cause (confirmed):** the three Java drivers mounted the same Docker volume (`gwm2`) over the whole `/root/.m2`. The entrypoint of the `maven` image copies `settings-docker.xml` into `/root/.m2` every time a container starts; when two containers start at the same moment, the second `cp` finds the file the first one is creating and fails, and the container stops before the driver runs.
- **Fix:** only the repository goes in the shared volume (`-v gwm2:/root/.m2/repository` in `drivers/run.sh`): each container has its own `/root/.m2`, where the entrypoint writes, and the downloaded dependencies are still shared.
- **Verification:** three `maven` containers started together, 15 rounds with a new volume each: with the volume on `/root/.m2`, 2 of 45 failed with `File exists`; with it on `/root/.m2/repository`, none of 45.

**History**

| Date | Event |
|---|---|
| 2026-11-17 | Failed in the CI of the pull request of the npm wait (gateway contract on a Taba node, `java-v2`); reproduced with parallel `maven` containers and fixed in the driver script. |

## KI-033: A pending register on the secondary checked before it arrived

**Status:** Fixed · **Found on:** 2026-11-10 · **Fixed on:** 2026-11-10

- **Test:** `tests/replication.rs::a_rollback_that_does_not_arrive_leaves_a_pending_that_expires_by_itself` (UC-CNS-023, UC-ESC-017, UC-ACK-008).
- **Symptom:** `the register stayed pending on the secondary` (`left: 0, right: 1`), once in 64 runs of `ROUNDS=8 KEEP_GOING=1 docker/hang-hunt.sh replication`, in the run after the fixes of KI-011 and KI-028.
- **Cause:** the test. When the register on the primary fails, the coordinator decides the rollback and answers `503` at once, without waiting for the other nodes; the register of the secondary may still be on the way, and arrives after the answer. The test read `replica.pending()` right after the answer.
- **Fix (2026-11-10, in the test):** it waits (`eventually`) for the register to be pending on the secondary.
- **Verification:** `ROUNDS=8 KEEP_GOING=1 docker/hang-hunt.sh replication`: in 64 runs after the fix this test did not fail.

**History**

| Date | Event |
|---|---|
| 2026-11-10 | Found and fixed in the test the same day: 1 failure in 64 runs; none in the next hunt. |

## KI-032: A delivery checked on the copies before they learned of it

**Status:** Fixed · **Found on:** 2026-11-10 · **Fixed on:** 2026-11-10

- **Test:** `tests/replication.rs::a_get_on_any_node_delivers_what_the_other_nodes_own` (UC-CNS-001 and others of the file).
- **Symptom:** `<id>: only 1 copies with the token`, in 11 of the 64 runs of `ROUNDS=8 KEEP_GOING=1 docker/hang-hunt.sh replication` on 2026-11-10.
- **Cause:** the test. It checked, right after the `GET` answered, that the owner and a copy already had the `receiptToken` of the delivery; that was true when the delivery went through the two phases, but since D199 (2026-11-02) the owner delivers alone and the copies learn of the delivery afterwards, in the background. Under load the copy had not learned of it yet.
- **Fix (2026-11-10, in the test):** it waits (`eventually`) for the owner and a copy to have the token.
- **Verification:** `ROUNDS=8 KEEP_GOING=1 docker/hang-hunt.sh replication` twice after the fix: in 128 runs this test did not fail once.

**History**

| Date | Event |
|---|---|
| 2026-11-10 | Found and fixed in the test the same day: 11 failures in 64 runs before, none in 128 after. |

## KI-031: An exclusion whose two phases are not counted on both nodes

**Status:** Fixed · **Found on:** 2026-11-10 · **Fixed on:** 2026-11-10

- **Test:** `tests/failures.rs::a_node_that_stays_down_is_excluded_by_two_of_three_and_every_table_changes` (UC-FAL-004, UC-FAL-010, UC-FAL-014, UC-FAL-015, UC-FAL-016, UC-FAL-019, UC-FAL-020).
- **Symptom:** `waited 30 s for: the unregistration phase by vote counted`: the tables already agreed without node 3, but the sum of `taba_cluster_membership_changes_total{taba_operation="unregister",taba_outcome="ok",taba_phase=...,taba_reason="vote"}` on nodes 1 and 2 did not reach 2 for one of the phases. Once in 448 runs of the hunts that validated KI-017 and KI-029; never in the 504 runs before.
- **Cause:** in the server, in the count; the exclusion itself was right. The coordinator queues the `membership` frame for its peers (D126) **before** it calls their commit. When the frame arrives first, the participant applies the change on receipt (`learn_membership`) and counts it in the phase `channel`; the `Commit` that arrives afterwards finds no pending change, succeeds (the operation is already committed) and was counted with no change, which `count_change` labels `taba_operation="register"` with no `taba_reason`: a join commit that never happened. The sum of the `commit` phase by vote stayed at 1. Read in the code (`ClusterService::handle`, `Membership::apply_held`), and reproduced on purpose by holding the commit calls.
- **Fix (2026-11-10):** in the server, a `Commit` with no pending change that succeeds is not counted again (it was counted in the phase `channel`); a failing one is counted as before. In the test, the second phase of the participant is `commit` **or** `channel`. The test transport gained `MemoryNetwork::hold_kind`/`release_kind` (a kind of call held until the test releases it). New test `tests/failures.rs::a_commit_that_arrives_after_the_membership_frame_is_not_counted_again_as_a_join` (UC-FAL-019): with the commit calls held, the participant learns the exclusion through the channel, and the commit released afterwards does not add a `register`; without the fix it failed on the first run (3 against 2).
- **Verification:** `ROUNDS=30 KEEP_GOING=1 docker/hang-hunt.sh failures`: in 240 runs neither test failed.

**History**

| Date | Event |
|---|---|
| 2026-11-10 | One failure in 448 runs of `ROUNDS=30 KEEP_GOING=1 docker/hang-hunt.sh failures` (round 26, run 7). |
| 2026-11-10 | Cause found (a commit that arrived after the `membership` frame counted as a join); fixed in the server and in the test; 240 runs under the hunt with no failure. |

## KI-030: A node restarted at the same address that joins outside the window of the vote

**Status:** Fixed · **Found on:** 2026-11-10 · **Fixed on:** 2026-11-10

- **Test:** `tests/failures.rs::a_node_that_restarts_with_the_same_address_waits_for_the_vote_and_joins_as_a_new_node` (UC-CNC-002, UC-CNC-007, UC-FRZ-005, UC-CAN-014).
- **Symptom:** `failures.rs:723`, `the join request arrived in the middle of the vote`: the test expects the first `join` that reaches a member to come after the first `vote` and before the first `commit`. In the hunts of 2026-11-10 it failed 4 times in 448 runs with the fix of KI-017 and once in 240 runs without it, so it does not come from that fix.
- **Cause:** the test, not the server. In the three kept logs the table never had the old and the new node together and the new node joined: only the order of the calls failed. The vote stayed open for a fixed 1.5 s (a delay on `unregister`), and the restart of the node (`respawn_node`, which also waits while the port is still taken, `AddrInUse`, and the start of a node on a thread shared by the whole cluster) under the load of 8 processes took longer than that: the `join` reached a member after the exclusion `commit`, when there was no vote left to wait for. The server only has to make a `join` wait while a vote is open (`refuse_while_busy`, `wait_for_sync_turn`), and it did.
- **Fix (2026-11-10, in the test):** the `unregister` is held (`MemoryNetwork::hold_kind`) until the new node's `join` reaches a member, and only then released: the vote stays open however long the restart takes (the coordinator's deadline of 5 s per call, with its retries, is far beyond it). The message of the assertion now shows the positions of the `vote`, the `join` and the `commit`.
- **Verification:** `ROUNDS=30 KEEP_GOING=1 docker/hang-hunt.sh failures`: in 240 runs this test did not fail once.

**History**

| Date | Event |
|---|---|
| 2026-11-10 | 4 failures in 448 runs of the hunts with the fix of KI-017, 1 in 240 runs of the same hunt without it. |
| 2026-11-10 | Cause found (the restart took longer than the fixed window of the vote); fixed in the test (the `unregister` held until the `join`); 240 runs under the hunt with no failure. |
| 2026-11-10 | One failure of another assertion of this test (the old and the new node together in a table) in a hunt overloaded by the full suite running at the same time; recorded as [KI-034](36a-known-issues.md#ki-034-a-restarted-node-in-the-table-together-with-the-old-one-in-an-overloaded-hunt). |

## KI-029: A failure notice that counts reconnections of the channel under load

**Status:** Fixed · **Found on:** 2026-11-10 · **Fixed on:** 2026-11-10

- **Test:** `tests/failures.rs::a_node_that_announces_its_failure_is_excluded_while_its_channel_is_still_up` (UC-FAL-005, UC-FAL-023).
- **Symptom:** `failures.rs:274`, `left: 2.0, right: 0.0`: the sum of `taba_cluster_channel_reconnects_total` on the two healthy nodes, which the test expects to be zero (the vote was opened by the notice of the node, not by the connection). In the hunt that validated KI-013 (`ROUNDS=30 KEEP_GOING=1 docker/hang-hunt.sh failures`, 8 processes of the whole binary with the detailed logs on) it failed in 86 of the 240 runs; it was not seen in the normal runs.
- **Cause:** the assertion, not the server. The test summed every series of the counter since the cluster started, and what it wanted to say was "the channel with node 3 did not fall after the notice". The three nodes of a cluster test share one thread, and under the load of 8 processes the join of node 3 (its synchronization) took 9 to 11 s; in the meantime the channel **between nodes 1 and 2** missed the silence deadline (500 ms) once and reconnected, one count on each side (the 2.0). Found by printing the series of each node right after `settled` and after the exclusion (temporary `HUNT` lines): the count was already there before `set_failed`, did not change with the exclusion and was always of the peer 1↔2, never of node 3.
- **Fix (2026-11-10, in the test):** the test reads only the series with `taba.peer` = node 3, and compares the value after the exclusion with the one taken right after `settled`.
- **Verification:** `ROUNDS=30 KEEP_GOING=1 docker/hang-hunt.sh failures` twice: in 448 runs this test did not fail once.

**History**

| Date | Event |
|---|---|
| 2026-11-10 | Found in the hunt that validated KI-013: 86 failures in 240 runs under that load. |
| 2026-11-10 | Cause found (reconnections 1↔2 during the join of node 3, before the notice); fixed in the test; 448 runs under the hunt with no failure of this test. |

## KI-028: A new deadline that does not reach every copy in 30 s on arm64

**Status:** Fixed · **Found on:** 2026-11-09 · **Fixed on:** 2026-12-07

- **Test:** `tests/replication.rs::the_visibility_can_be_changed_and_an_expired_one_is_redelivered_without_propagation` (UC-INV-007, UC-INV-016).
- **Symptom:** `waited 30 s for: the new deadline on all the copies` (`common/cluster.rs:89`), in the arm64 server job of the final `release.yml` of `v0.3.11` (run 42725624609, commit `197d008`). The same commit had passed on both architectures in the pull request and in the candidate `v0.3.11-rc.3`; running the failed job again passed.
- **Cause:** in the server. On a plain queue the owner delivers alone and tells the copies about the delivery afterwards, in the background (D199); a change of deadline (`PUT .../visibility`) goes through the two phases right after the `GET`. On a copy the change could arrive **before** the delivery it refers to: it set the new deadline (600 s) and left the counter at 0, and then the delivery arrived and, since `Messages::apply_deliveries` accepts any delivery with a counter not smaller than the copy's, put back the deadline of the delivery (60 s). The copy ended with the deadline of an older operation. Reproduced by `ROUNDS=8 KEEP_GOING=1 docker/hang-hunt.sh replication` (3 failures in 64 runs) and read in the code.
- **Fix (2026-11-10, in the server):** the commit of a change of deadline records on each node the `receiptToken` of the delivery it refers to (`Messages::apply_change`); a replicated delivery with that same token is older than the change, so it brings only its `deliveryCount` and never its deadline. A newer delivery (another token) is applied as before. Doc [12](12-delivery.md) says it. Unit test `src/engine/messages/tests/cluster.rs::a_replicated_delivery_older_than_a_change_of_deadline_does_not_bring_the_deadline_back` (UC-INV-007, UC-INV-033), which fails without the fix.
- **Verification:** `ROUNDS=8 KEEP_GOING=1 docker/hang-hunt.sh replication` twice after the fix: in 128 runs this test did not fail once.
- **Reopened and fixed again (2026-12-07):** `waited 60 s for: the new deadline on all the copies` (`common/cluster.rs:93`) in the arm64 server job of pull request #185 (run 47949933051). Cause, in the test: it waited for the new deadline **and** `deliveryCount == 1` on all three copies, which the node does not promise. On a plain queue the owner tells the copies of a delivery afterwards, once, and a copy the publication reached after the owner delivered never learns of it (D199, [12-delivery.md](12-delivery.md)); the change of deadline is promised to the quorum. Fix: the test waits for the new deadline on the owner (with `deliveryCount` 1) and on at least two copies, checks that no copy with it has a higher counter, and that no node delivers the message past the first deadline (61 s) before the new one; then, after 601 s, the redelivery with `deliveryCount` 2, as before. Verification: the test passed locally; the pull request suite runs it on both architectures.

**History**

| Date | Event |
|---|---|
| 2026-11-09 | One failure on arm64 in the final release of `v0.3.11`; the job ran again and passed. |
| 2026-11-10 | Reproduced by the hunt (3 in 64); cause found (a replicated delivery older than a change brought the deadline back); fixed in the server; 128 runs with no failure. |
| 2026-12-07 | One failure on arm64 in pull request #185 (the wait is now 60 s); reopened. The next commit of the pull request ran the suite again. |
| 2026-12-07 | Fixed in the test: it waited for a state on the third copy that D199 does not promise; it now checks the owner, the quorum and what a client sees. |

## KI-027: A token test that found a piece of the secret in the salt

**Status:** Fixed · **Found on:** 2026-11-09 · **Fixed on:** 2026-11-09

- **Test:** `tests/stored_definition.rs::each_token_is_a_row_with_the_salted_hash_and_never_the_secret`.
- **Symptom:** `the secret is not in the row` (`stored_definition.rs:153`), in the full `cargo test` of 2026-11-09; 1 in 30 runs of the test alone.
- **Cause (in the test):** the token is `tb_<id>.<secret>`, and the test took the secret as what follows the last `_` (`full.rsplit('_')`). The secret is base64url and may hold a `_`; then the "secret" was a piece of a few characters, which showed up by chance inside the salt or the hash (also base64url) of the row.
- **Fix:** the secret is what follows the `.` (`split_once('.')`), 43 characters.
- **Verification:** 40 runs of the test alone, no failure; the full `cargo test` passes.

**History**

| Date | Event |
|---|---|
| 2026-11-09 | Seen in the full suite while updating `rusqlite` (unrelated to it: the cause above is in the test); fixed in the test. |

## KI-026: An acknowledged message brought back by an older life

**Status:** Fixed · **Found on:** 2026-11-09 · **Fixed on:** 2026-11-09

- **Test:** `tests/cold_start.rs::with_every_node_back_no_message_that_was_confirmed_is_delivered_again_whatever_the_falls` (UC-RTN-053).
- **Symptom:** `round 1: <id> came back` at `cold_start.rs:696`: a message that was restored and confirmed in round 0 was delivered again after the falls of round 1. Seen once in 1800 process runs of `KEEP_GOING=1 ROUNDS=180 PAR=10 docker/hang-hunt.sh cold_start`; not seen in CI.
- **Cause (confirmed, in the server):** the order of the restoration. A node that falls twice keeps two lives: the older one still holds the message (a copy whose removal did not reach it before the fall), and the newer one recorded its ack in its log of excluded messages. The restoration took the lives oldest first and **incorporated the log of each life just before sending its messages**, so the message of the older life went to the primary before the log of the newer life, which says it is dead, was in the node's log: the check of the dead (own log, the other nodes, S3) did not find it, and the message was activated. The same gap existed between nodes: the barrier of the restoration counted the lives a node announced, not whether their logs were already in its log, so a primary could ask a node that had not incorporated them yet. In the log: the restoration of round 1 with `lives=3` sent the `id` that round 0 had restored, delivered and confirmed.
- **Fix:** the node incorporates the rows of the logs of **every** life when its restoration starts, and only then tells the others `logsReady` in `GET /cluster/restore`; the barrier counts the lives of a node only after that (a node of an earlier version does not tell and counts as ready). Inside the pass, the logs of all the restorable lives (with the start of the recording) come in before the first message of any of them is sent ([07-cluster.md](07-cluster.md), sections 10.3 and 10.7).
- **Tests of the fix:** `tests/restore_lives.rs::the_log_of_a_newer_life_is_in_before_the_messages_of_an_older_one_are_sent` (fails without the fix: `node 1: an acknowledged message came back`) and `tests/restore_lives.rs::a_node_tells_its_lives_logs_are_in_only_when_its_answer_to_the_dead_has_them`.
- **Verification:** `KEEP_GOING=1 ROUNDS=180 PAR=10 docker/hang-hunt.sh cold_start` with every fix of 2026-11-09: 1800 process runs and **no** `came back` (the only 2 failures were the race of "A definition offered to a node that was still joining", fixed after it). `tests/restore_lives.rs` (12 tests) passes.

**History**

| Date | Event |
|---|---|
| 2026-11-09 | Found by the hunt that verified `PortHold` (round 17 of 180); the log showed the `id` restored again by a life of round 0. Fixed in the order of the restoration, with the two tests above. |
| 2026-11-09 | Verified: 1800 process runs of the same hunt with the fix, no `came back`. |

## KI-025: A cold-start vote that does not close in 30 s

**Status:** Fixed · **Found on:** 2026-11-09 · **Fixed on:** 2026-11-09

- **Test:** `tests/cold_start.rs::with_every_node_back_no_message_that_was_confirmed_is_delivered_again_whatever_the_falls` (UC-RTN-053), in `come_back_all`.
- **Symptom:** `waited 30 s for: the vote closed on every node` (`common/cluster.rs:89`). Seen twice in 1800 process runs of `KEEP_GOING=1 ROUNDS=180 PAR=10 docker/hang-hunt.sh cold_start` (rounds 3 and 16); not seen in CI.
- **Cause (in the test):** the same as the section below. The nodes fell one after the other, and under load the ones still up had time to vote the first fallen out and rewrite the manifest of their life with a table of two. On the return the disks disagreed on the table: one node started alone with its old group of one, the others formed another group, and only the probe of the old IPs (every 10 s) brought them together through the regroup (doc 07, section 10.11), later than the 30 s of the wait. Both failing logs have the line `this side is the smaller and regroups` and one more node that `starts alone` with `alive=1` than the logs of the other failures.
- **Fix:** `fall_all` of `tests/cold_start.rs` cuts the network between the nodes (`isolate`) before the first fall and gives it back (`restore`) after the last one: with no quorum nobody is voted out, and every disk keeps the table of three. Every test of the file that drops the whole cluster uses it, and `regroup.rs::two_groups` does the same.
- **Verification:** `KEEP_GOING=1 ROUNDS=180 PAR=10 docker/hang-hunt.sh cold_start` with `fall_all`: 1800 process runs, **no** `the vote closed on every node` and no `the probe ended with a node missing` (before: 2 + 2 in 1800); `KEEP_GOING=1 ROUNDS=60 PAR=10 docker/hang-hunt.sh regroup`: 600 runs, no failure.

**History**

| Date | Event |
|---|---|
| 2026-11-09 | Seen twice in the hunt that verified `PortHold`; recorded with the cause open. |
| 2026-11-09 | Cause found in the logs (a manifest with a table of two) and fixed in the test (`fall_all`); verified in 1800 runs of `cold_start` and 600 of `regroup` with no failure. |

## KI-024: A probe that does not end with the node missing in 30 s

**Status:** Fixed · **Found on:** 2026-11-09 · **Fixed on:** 2026-11-09

- **Test:** `tests/cold_start.rs::the_node_that_was_missing_when_the_probe_ended_joins_later_by_the_normal_join_and_the_condition_goes_away` (UC-RTN-057).
- **Symptom:** `waited 30 s for: the probe ended with a node missing` (`common/cluster.rs:89`). Seen twice in 1800 process runs of `KEEP_GOING=1 ROUNDS=180 PAR=10 docker/hang-hunt.sh cold_start` (rounds 28 and 161); not seen in CI.
- **Cause (in the test):** in both failing logs the probe **did** end on both nodes, with `expected=2`: the table of the previous life had two members, not three, so two active members are not "missing" anyone and `members_missing` stays `false`. The nodes fell one after the other (`while … fall`), and under load the two still up voted the first fallen out and wrote the manifest with the table of two before they fell themselves.
- **Fix:** the falls with the network cut, in `fall_all` (section above).
- **Verification:** `KEEP_GOING=1 ROUNDS=180 PAR=10 docker/hang-hunt.sh cold_start` with `fall_all`: 1800 process runs, **no** `the vote closed on every node` and no `the probe ended with a node missing` (before: 2 + 2 in 1800); `KEEP_GOING=1 ROUNDS=60 PAR=10 docker/hang-hunt.sh regroup`: 600 runs, no failure.

**History**

| Date | Event |
|---|---|
| 2026-11-09 | Seen twice in the hunt that verified `PortHold`; recorded with the cause open. |
| 2026-11-09 | Cause found in the logs (a manifest with a table of two) and fixed in the test (`fall_all`); verified in 1800 runs of `cold_start` and 600 of `regroup` with no failure. |

## KI-023: A node excluded while it synchronizes that cannot come back

**Status:** Fixed · **Found on:** 2026-11-09 · **Fixed on:** 2026-11-10

- **Test:** `tests/cold_start.rs::an_offered_definition_goes_to_every_member_of_the_table_and_not_only_to_the_peers_the_channel_knows` (UC-RTN-058), in `TestCluster::start_with(3, …)`, before the test does anything.
- **Symptom:** `waited 30 s for: the node to join the cluster` (`common/cluster.rs:89`). Seen once in 300 process runs of `KEEP_GOING=1 ROUNDS=30 PAR=10 docker/hang-hunt.sh cold_start`; not seen in CI.
- **Cause (found in the log):** the third node registered (`new node registered` at 09.78) and was synchronizing; under load its channel with the others dropped and came back three times (`reestablished` at 14.96, 15.07, 16.00), and at 16.57 the other two opened the vote with `reason="channel-down"` and excluded it (`yes=2 healthy=2`). The node saw it (`the sources excluded this node while it synchronized: redoing the join`), but its ID was now frozen (D106: an excluded node does not come back for `left_secs=300`), and every new join was refused with `ingresso rejeitado (freezing)` (332 times) until the test gave up. The tests' keepalive (`200ms`, `FAST`) makes the drop more likely, but the path exists in production: a node excluded in the middle of its synchronization is out of the cluster for 5 minutes ([PRB-111](30-decisions.md#resolved-problems-prb)).
- **Fix (2026-11-10, in the server):** PRB-111 resolved ([30-decisions.md](30-decisions.md#resolved-problems-prb)): the exclusion of a node that is still `syncing` in the table does not freeze it (it never served; the exclusion only cleans the table), so it joins again at once with the same ID; whoever saw it active freezes it, and the `frozen` frame reaches the others. Doc [07](07-cluster.md#4-freezing-and-return-of-the-excluded-node) says it. Tests `src/cluster/members/tests.rs::a_node_excluded_while_it_synchronizes_is_not_frozen_and_an_active_one_is` and `tests/failures.rs::a_node_excluded_while_it_synchronizes_is_not_frozen_and_joins_again` (UC-FRZ-015): the channels of a node paused in the middle of its synchronization fall, the other two exclude it, and it joins again; without the fix it failed on the first run.
- **Verification:** the new test fails without the fix and passes with it; `ROUNDS=10 KEEP_GOING=1 docker/hang-hunt.sh failures`: in 80 runs no failure of it. The hunt of `cold_start` where it was seen (1 in 300) was not repeated.

**History**

| Date | Event |
|---|---|
| 2026-11-09 | Seen once in the hunt that verified the second fix of the section below; cause read in the log and recorded with PRB-111. |
| 2026-11-10 | PRB-111 resolved: a node excluded while it synchronizes is not frozen; test that drops the channels of a synchronizing node; 80 runs of the hunt of `failures` with no failure. |

## KI-022: A large ReceiveMessage of the older Go SDK that loses its connection under load

**Status:** Fixed · **Found on:** 2026-11-08 · **Fixed on:** 2026-11-09

- **Test:** the gateway contract tests (`connectors/gateway-contract/run.sh`) on a Taba node, driver `go-old` (aws-sdk-go-v2 with `service/sqs` v1.26.0 and smithy-go v1.16.0): the `receive` of a large message (200 KB).
- **Symptom:** `operation error SQS: ReceiveMessage, https response error StatusCode: 200 … deserialization failed, failed to decode response body, read tcp …: use of closed network connection`, and the next line fails because it has no receipt handle. Locally, under CPU load, about 1 run in 8; never on the emulators.
- **Cause (confirmed, in the client):** net/http writes the request body straight to the socket, the node answers at once and `Do` returns with the headers. smithy-go then closes the request body (`transport/http/client.go`). After writing the body, net/http reads it once more to check that nothing is left (`transferWriter.writeBody`, `doBodyCopy(io.Discard, body)`); that read goes through the `WriteTo` of smithy-go's `safeWriteToReadCloser`, which answers `io.EOF` after the close instead of `(0, nil)`. When the machine is loaded and that read comes after the close, `persistConn.writeLoop` takes the `EOF` as a write error and closes the connection in the middle of the response. The same code is in smithy-go v1.28.8, but the current SDK did not fail in our runs. The node answers correctly: `Content-Length` right, no `Connection: close`, no FIN or RST from its side.
- **Fix:** test only. The Go driver gives net/http the request body without its `WriteTo` (`plainBodyTransport` in `drivers/go/main.go`): a plain `Read` after the close is `(0, io.EOF)`, which `io.Copy` takes as the end of the body.
- **How it was found:** a `tcpdump` in the node's network namespace (`-i eth0`, started after the `docker restart` of `gw_target_taba_up`; `-i any` captured nothing) showed the RST coming from the client in the middle of a well-framed response. A `net.Conn` wrapper in the driver showed `persistConn.writeLoop` closing the connection, and `httptrace.WroteRequest` gave the error: `EOF`. Turning keep-alive off did not help (2 failures in 19 runs); hiding `WriteTo` did.
- **Verification:** with the fix, 40 of 40 runs of the 200 KB scenario passed under the same load (12 containers using the CPU); before it, between 1 in 20 and 7 in 20 failed. The current and the older SDK pass every scenario.

**History**

| Date | Event |
|---|---|
| 2026-11-08 | Failed in the CI of the release chain of v0.3.10 (gateway contract tests on a Taba node); passed when the job ran again. |
| 2026-11-09 | Reproduced locally with a 200 KB message and 10 to 12 containers using the CPU (between 1 in 20 and 7 in 20 runs); cause found with a capture and the client's traces, fixed in the driver. |

## KI-021: A count of an emulator right after a receive

**Status:** Fixed · **Found on:** 2026-11-08 · **Fixed on:** 2026-11-09

- **Test:** the gateway contract tests on the emulators (`run.sh --target emulator`, the job "Scenarios on the emulators"), driver `rust-current`, `aws/sqs-standard.scn` line 115.
- **Symptom:** `getQueueAttributes :: attr_ApproximateNumberOfMessages=2 but was '0'` after a `sendBatch` of three messages and a `receive` of one, on ElasticMQ. The same line passed on the Taba node in the same run.
- **Cause:** the line asked for an exact count right after a receive, but SQS calls these counts approximate (they can take a while to settle), and the `sendBatch` before it did not check that the three entries were accepted. Which of the two the emulator did is not known (one occurrence, not reproduced). It is not the node: Taba answers the counts from the index of the queue at that instant (`topic_snapshot`).
- **Fix:** test only. `aws/sqs-standard.scn` checks `sendBatch … => ok=3 failed=0` and only that the two counts are there (`>=0`); the exact counts went to `taba/limits-sqs.scn`, which only runs on Taba.
- **Verification:** the whole contract passed on the Taba node (the 12 SDK variants, 286 of 286 lines each, the native consumer and the cross tests) and on the emulators (173 of 173 SQS lines and 50 of 50 SNS lines for each variant).

**History**

| Date | Event |
|---|---|
| 2026-11-08 | Failed once in the CI of the pull request of the Pulumi provider, on the emulators; passed when the job ran again. |
| 2026-11-09 | Not reproduced locally. The log of the failed job shows that the target was ElasticMQ, not the node; the line was split as above. |

## KI-020: A message delivered twice after the reunion of a partition

**Status:** Fixed · **Found on:** 2026-11-07 · **Fixed on:** 2026-11-09

- **Test:** `tests/partition.rs::the_half_that_loses_the_reunion_keeps_what_it_accepted_while_apart` (UC-FAL-026, the measurement of R1 in [37-guarantees.md](37-guarantees.md)).
- **Symptom:** in the arm64 server job of the `release.yml` run of the #63 merge (run 42409549368), the test ended with `delivered twice: [(18, 2)]` at `partition.rs:147`: no message lost, but the one with `seq` 18 (published on node 3, in the half with 3 and 4) was delivered twice. The same commit passed on amd64, in the pull request CI and in `v0.3.8-rc.1`, which has the same server code.
- **Cause (confirmed, in the server):** a check of the dead apart from the store. Both nodes of the losing half keep a copy of each message they accepted (the replication factor), so both restore their life and send the same message, with the same `id`, to the new primary. The primary checks the dead of each batch (`accept_restore`: its own log, the log of the other nodes, S3) and only then activates it. Both batches passed the check while the message was still alive; the copy of the first was activated, delivered and acknowledged (the `id` went to the log of excluded messages); then the batch of the second reached the store, which only asked whether the node had the message (`holds`), and stored it again. In the log of a failing run: two `lost message recovered` lines for the same `id` 19 ms apart, and the two deliveries with `deliveryCount=1` on two different nodes, each ack answered `204`. It was not the *at-least-once* of a failed ack, which would have come back with `deliveryCount=2`.
- **Fix:** the store of a recovered or restored message reads the log of excluded messages again **under the same hold of the topic** (`Messages::apply_recovered`, used by `Recovery::apply_local`; a new answer, `Loaded::Dead`, which counts as resolved). An ack takes the message out and records its exclusion under that same hold, so once the message is not there the log already says whether it died.
- **Test of the fix:** `src/engine/messages/tests/lives.rs::a_copy_of_a_message_acknowledged_after_the_check_of_the_dead_is_not_stored_again` (fails without the fix: `left: Stored, right: Dead`).
- **How it was found:** `docker/hang-hunt.sh partition` (8 processes, 40 rounds) reproduced it in 4 of 320 processes; a temporary `HUNT` line in the test's `drain` (node, `seq`, `id`, `deliveryCount`, status of the ack) showed the same `id` delivered by two nodes and both acks accepted.
- **Verification:** with the fix, the same hunt ran 120 rounds of 8 processes (960 runs) without a problem; before it, 4 of 320 failed.

**History**

| Date | Event |
|---|---|
| 2026-11-07 | One failure on arm64 in the `release.yml` run of the #63 merge, which only changed connectors and documentation; the failed jobs were run again. |
| 2026-11-07 | `docker/hang-hunt.sh partition` (8 processes at once) reproduced it in round 12: `delivered twice: [(17, 2)]`. The log is kept in `target/hang-hunt/run_12_2.log`, not read yet. |
| 2026-11-09 | The hunt (40 rounds of 8 processes) failed in 4 processes with the same signature; the cause was found in the log with a temporary line in the test and fixed in the store of the restoration. |

## KI-019: A batch test that counted the calls before the background commit

**Status:** Fixed · **Found on:** 2026-11-07 · **Fixed on:** 2026-11-07

- **Test:** `tests/batch.rs::a_batch_of_publications_goes_through_each_phase_in_one_call_per_node_and_group` (and, with the same pattern, `operations_waiting_for_the_same_node_travel_in_fewer_calls_than_operations` and `with_max_items_1_every_operation_goes_in_a_call_of_its_own`).
- **Symptom:** in the arm64 server job of pull request #62, `batch.rs:436` failed with `362`: the test expected at least 400 register and commit calls between nodes for 100 publications. The other 9 tests of the file passed.
- **Cause:** the test, not the batch. The coordinator answers when the quorum confirms the commit (the primary and one more node); the third node gets its commit in the background ([doc 10](10-publishing.md)). The test counted the calls of the in-memory network right after the answer, so on a slow runner some commits had not been sent yet.
- **Fix:** the three tests wait (`eventually`, up to 30 s) until the expected number of calls has gone through before comparing it with the number of batches. What they prove stays the same. The server code did not change.

**History**

| Date | Event |
|---|---|
| 2026-11-07 | One failure on arm64 in #62. Tests fixed; 0 failures in 40 runs of the whole file (10 rounds of 4 processes) on Windows. |

## KI-018: A second channel that is not closed first

**Status:** Fixed · **Found on:** 2026-11-05 · **Fixed on:** 2026-11-05

- **Test:** `tests/channel.rs::two_connections_at_once_end_with_a_single_channel_per_pair`.
- **Symptom:** in the arm64 server job of the pull request "Release v0.3.6" (#52), `channel.rs:599` failed with `assertion failed: closed.is_none()`: the first thing the test read from the extra connection was a message, not the close. The other 15 tests of the file passed.
- **Cause:** the test, not the channel. `Channels::install` only refuses the extra connection when the node has, at that instant, a link opened by itself; with a link opened by the other side, or with no link, it keeps the new one and talks on it until node 1 reopens its own, and then the extra connection closes. That is the designed behaviour (the same side reopening replaces the old link), but the test demanded that the first thing read was the close. The log of the captured failure shows the link of the pair going down 3 ms before the assertion, which does not happen in the path the test assumed. Which link node 2 held is not logged, so that detail comes from the code.
- **Fix:** the test reads until the connection closes, with a limit of 30 s. What it proves stays the same: the connection of the lowest hash closes and one channel remains. The server code did not change.

**History**

| Date | Event |
|---|---|
| 2026-11-05 | One failure on arm64 in #52. Not reproduced in the hunt: 0 failures in 480 runs of the test alone (60 rounds of 8 processes) and 0 in 320 runs of the whole file (40 rounds of 8 processes). |
| 2026-11-05 | Reproduced once in another 320 runs of the whole file, with the log kept. Test fixed; the same hunt then: 0 failures in 320 runs. |

## KI-017: A node that stops answering and is not excluded in 30 s

**Status:** Fixed · **Found on:** 2026-11-04 · **Fixed on:** 2026-11-10

- **Test:** `tests/failures.rs::a_node_that_stops_answering_with_the_connection_open_is_detected_and_excluded`.
- **Symptom:** in the amd64 server job of the back-merge `main → release` after `v0.3.5` (#50), the test ended with `waited 30 s`. Running the job again passed.
- **Cause:** in the server. The mute node (`set_silent`: it receives and answers nothing) keeps **opening** connections to the others, and says nothing on them; each one brought the channel "up" for the 500 ms of grace before the silence closed it, about every 660 ms. `Channels::is_live`, what the voter checks before answering, counted a connection as alive from the moment it opened (`heard` starts at the opening), so for most of the time each healthy node "reached" the mute node. In the failing runs the two healthy ones opened the vote together (`channel-down`), each answered `no` to the other's, both ended in `the vote did not reach the quorum ... yes=1 healthy=2`, and `vote_opened` only goes back to `false` when the peer speaks: no new vote came in the 22 s that were left. Found in 17 kept logs of the hunt of KI-013 (the test is the last one running, so the end of the log is only its cluster).
- **Fix (2026-11-10, in the server):** each connection has `spoke`, set by the first message of the peer on it; `is_live` requires it as well as the silence deadline, and the grace of the new connection before the silence closes it is the same. Doc [07](07-cluster.md) says what "reaches" is. New test `tests/failures.rs::a_connection_the_mute_node_opens_does_not_make_it_reachable_to_the_vote` (UC-FAL-002): with node 3 mute, every time node 1 sees the channel up again, `is_live` is false; without the fix it failed on the first run (191 checks "alive" in 4 s).
- **Verification:** `ROUNDS=30 KEEP_GOING=1 docker/hang-hunt.sh failures` twice: in 448 runs this test did not fail once; the same hunt with the server as it was (240 runs) failed it 18 times, and the new test 234 times.

**History**

| Date | Event |
|---|---|
| 2026-11-04 | One failure on amd64 in #50; running the job again passed. |
| 2026-11-10 | 17 failures in the 240 runs of the hunt that validated KI-013. |
| 2026-11-10 | Cause found (a connection opened by the mute node counted as reaching it); fixed in the server; 448 runs under the hunt with no failure of this test. |

## KI-016: A replication test whose 14 publications missed the isolated node

**Status:** Fixed · **Found on:** 2026-11-03 · **Fixed on:** 2026-11-03

- **Test:** `tests/replication.rs::with_a_node_down_only_the_publications_it_owns_fail_and_the_replica_catches_up`.
- **Symptom:** in the checks of the back-merge `main → release` after `v0.3.3` (#43), the amd64 server job failed at `replication.rs:393` with `ok 14 failed 0`: none of the 14 publications was refused.
- **Cause:** the test isolates node 3 and expects some publications to fail, the ones whose primary is node 3; the primary comes from the hash of the random `id` of each message, so with 14 fixed publications none falls on node 3 with probability (2/3)^14, about once in 300 runs. Not related to a change of code.
- **Fix:** the test publishes until it has seen both outcomes (at least one accepted and one refused), at least 14 and at most 60 times; the chance of missing node 3 in 60 is about 10^-11.
- **Verification:** the test passed 5 of 5 and the file of 21 tests passed.

**History**

| Date | Event |
|---|---|
| 2026-11-03 | Failed once on amd64 in #43 (`ok 14 failed 0`); the test publishes until it sees both outcomes. |

## KI-015: A sync test whose second store found the database locked on arm64

**Status:** Fixed · **Found on:** 2026-11-03 · **Fixed on:** 2026-11-03

- **Test:** `tests/sync.rs::a_message_that_is_listed_but_has_no_content_anywhere_is_a_loss_and_the_sync_goes_on` (UC-SIN-025 to 028).
- **Symptom:** in the `release.yml` run on `main` for `v0.3.3` (merge of #38), the arm64 server job failed at `sync.rs:322`: `evict_body(...).unwrap()` on `SqliteFailure(DatabaseBusy, "database is locked")`; the release stopped before publishing. The same code passed on amd64, in the candidate run and in the checks of the pull request.
- **Cause:** the test opens a second `MessageStore` over the database of a running node to delete a body, and the node may be writing the same database (its writer, the trim of the log of excluded messages): the write of the test gets `SQLITE_BUSY`. A node has only one store per database, so the product is not affected; the slower arm64 runner made the window larger.
- **Fix:** the test tries the delete again while the database is locked (`eventually`), and fails on any other error.
- **Verification:** the test passed 5 of 5 alone and the file of 12 tests 3 of 3.

**History**

| Date | Event |
|---|---|
| 2026-11-03 | Failed once on arm64 in the release of `main`; the test retries while the database is locked. |

## KI-014: A consume with ack that fails once in docker/validate.sh after a drain

**Status:** Fixed · **Found on:** 2026-11-03 · **Fixed on:** 2026-11-04

- **Test:** `docker/validate.sh`, step "No acknowledged message was lost": `drain_topic validation-crash` calls `taba-cli consume --max 10 --wait 3 --ack` in a loop right after `taba-1` left by drain and came back.
- **Symptom:** one `taba-cli consume` exited with code 1 and the script stopped (`Failed (code 1)`) without saying why: `taba_cli` threw away the stderr of `docker compose run`, and the error of `taba-cli` with it. It was the first run after the machine restarted, with Docker Desktop just started: the cluster took 402 s to become healthy (24 s in the next run). The next run, on the same code, passed every step (50 messages published, all received and acknowledged).
- **Cause:** a message already acknowledged came back to life from the S3 backup. When a member leaves the cluster, each node runs `recover_missing` on its next heartbeat round and fetches from the bucket what it should hold and does not. To know what is dead it read only the journal in the bucket, which arrives late (`backup.meta.interval`), and not the node's own log of excluded messages. A message that had reached a segment (the drain of the node that left sends everything) and was acknowledged in the seconds before that round came back, on that node only. It was delivered again, and its ack could no longer close the quorum: the primary accepted and the two other nodes, which no longer had it, answered `message.not-found`, so the client got `503 cluster.quorum-unavailable`. No message was lost; acknowledged messages were delivered again. Only clusters with `backup.s3.bucket` are affected. The fault is in the node, not in the host: the first failure looked related to a slow start only because the timing of the heartbeat round decides whether the acks come first.
- **How it was found:** with the cluster kept up after a failure (`TABA_KEEP=1`), the log of the failing run has `messages that only existed on dead nodes came back from S3 recovered=5` less than a second after the acks; `memoryMessages` of the three nodes was `1 6 1` where a healthy topic has the same number on all; and 5 of the messages still delivered were in the `excluded` table of all three nodes.
- **Fix:** `recover_missing` also skips what the node's log of excluded messages has (`src/cluster/backup/restore.rs`). The ack records the exclusion before it takes the message out of the index, under the same lock, so a message the node no longer holds is already in the log. Test: `tests/backup.rs::a_message_acked_before_the_journal_reaches_the_bucket_does_not_come_back_from_s3`, which fails without the fix (the recovery returns 1). UC-BKP-046.
- **Verification:** `docker/validate.sh` failed 4 of 4 runs on this host before the fix (one of them on `a3bdab9`, before the SQS and SNS gateway) and passed 3 of 3 with it.

**History**

| Date | Event |
|---|---|
| 2026-11-03 | One failure in the first run after a restart of the machine (cluster healthy in 402 s); the next run passed. `taba_cli` now shows the error. |
| 2026-11-04 | Four failures in a row with `cluster.quorum-unavailable` in the same step, including on the commit before the gateway; `v0.3.5` was promoted with the failure recorded in its pull request. |
| 2026-11-04 | Cause found and fixed: `recover_missing` ignored the log of excluded messages. New test; `docker/validate.sh` passed 3 of 3. |

## KI-013: An exclusion vote that fails once in the full suite

**Status:** Fixed · **Found on:** 2026-10-29 · **Fixed on:** 2026-11-10

- **Test:** `tests/failures.rs::only_the_lowest_node_id_among_the_healthy_coordinates_the_exclusion` (UC-FAL on the exclusion), the assertion on the coordinators of the `unregister` calls (line 1087).
- **Symptom:** it failed once in a full `cargo test` in a Linux container (22 tests of the file in parallel with the other binaries' load); alone it passed 3 of 3, and a second full run passed.
- **Cause:** not identified. It does not touch the register of a message (found while validating [a register that checked the message before taking it](#ki-010-a-register-that-checked-the-message-before-taking-it)). The reading to check is a second healthy node that also registers the unregistration before it sees the first one finished.
- **Hypothesis (2026-11-09, not confirmed):** the test asks for something the server does not guarantee under load, so the defect would be in the test. In `exclude()` (`cluster/vote/mod.rs`) each node that closes the quorum sorts the voters that answered it and waits `rank × write.commit.timeout` before it coordinates; in the tests that timeout is 400 ms (`FAST` in `common/cluster.rs`). In `unregister_node_traced` a node only sends `unregister` to the others if phase 1 of the lowest has not reached it yet (otherwise its own register fails with `cluster.conflict` before any call). So a second coordinator shows up when the lowest starts its exclusion more than 400 ms after the second one: under load each node sees the channel of the candidate fall at a different moment, and the vote waits for the answer of every voter, so a slow voter delays the quorum of one node and not of another. The second node then gets `cluster.conflict`, waits, finds the node out of the table and ends with `excluded`: the exclusion is right, but the test sees two senders of `unregister` and fails.
- **The other assertion (2026-11-10):** in CI the test also failed at `all the healthy ones voted` (`network.count("vote") >= 4`), the opposite case: the lowest excluded the candidate so fast that the others found it already out of the table and did not open their vote (`open` returns when the candidate is not a member), so there were fewer than four `vote` calls. Both assertions depend on the timing between the nodes; the test needs to check what the server guarantees (one exclusion, no failure) and not how many nodes got to vote or coordinate.
- **How to confirm:** the hunt below, and in the log the instants when each node opened the vote and closed the quorum, and who was the extra coordinator. If the ranks differ between the nodes (a voter that did not answer one of them), the cause may be in the server instead.
- **Fix, if confirmed (in the test):** a larger `TABA_WRITE_COMMIT_TIMEOUT` for this test (5 s, for example), so the stagger absorbs the variation under load; or the assertion changed to "the first `unregister` came from the lowest and the exclusion did not fail".
- **Fix (2026-11-10, in the test):** the test runs with `TABA_WRITE_COMMIT_TIMEOUT=5s`, so the turn of the second node (5 s) is larger than the difference between the moments the nodes see the fall under load; and the count of every `vote` was replaced by "the coordinator asked each of the other three healthy ones for its vote", which holds whenever it closed the quorum. The server did not change: what it guarantees (one exclusion, no failure) was already checked.
- **Verification:** `ROUNDS=30 KEEP_GOING=1 docker/hang-hunt.sh failures` (8 processes of the whole binary at once, detailed logs on): in the 30 rounds (240 runs) this test did not fail once. The other failures of that hunt are [KI-029](#ki-029-a-failure-notice-that-counts-reconnections-of-the-channel-under-load) and [KI-017](#ki-017-a-node-that-stops-answering-and-is-not-excluded-in-30-s).

**History**

| Date | Event |
|---|---|
| 2026-10-29 | One failure in the full suite, 3 passes alone, 1 full pass after. |
| 2026-11-09 | Hypothesis recorded from the reading of the code (the stagger of 400 ms of the tests too short under load); not confirmed by a hunt yet. |
| 2026-11-10 | Failed in the amd64 server job of the pull request "Release v0.3.12" (#82) at the other assertion, `all the healthy ones voted`; the job ran again. |
| 2026-11-10 | Fixed in the test (turn of 5 s, the vote checked on the coordinator); 240 runs under the hunt with no failure of this test. |

## KI-011: A lost ready signal that the hunt does not correct in time

**Status:** Fixed · **Found on:** 2026-10-29 · **Fixed on:** 2026-11-10

- **Where:** `tests/replication.rs::a_lost_ready_signal_is_corrected_by_the_periodic_repeat`.
- **Symptom:** in `docker/hang-hunt.sh replication` (8 processes at once, 15 threads each) it fails in about 3 of 5 processes of each round, in three ways: the node 2 consumes only part of the messages in the 10 s of the wait (`left: 4, right: 9`), or a publication is answered `503 cluster.commit-timeout` or `403 cluster.not-member` (`replication.rs:40`). It passes alone and in the normal run of the suite.
- **Cause:** the test, not the server. `MemoryNetwork::lose_kind(host, "channel", …)` does not only lose the frames: a lost frame brings the channel down, and every reopening of the channel is a `channel` call that is lost too. So the test kept the three channels down while it published; under load the 9 publications took longer than the reconnect attempts of `FAST`, the nodes opened the exclusion vote against each other and excluded nodes in the middle of the test, which gave the `403 cluster.not-member`, the `404 topic.not-found`, the `503` and the messages that never came back to node 2 (the table had changed). Reproduced by `ROUNDS=8 KEEP_GOING=1 docker/hang-hunt.sh replication` (44 failures of the file in 64 runs, most of them this test).
- **Fix (2026-11-10, in the test):** the test starts with `NO_VOTE` (the same as the other tests of the file that cut the network): the channels stay down while it publishes, nobody is excluded, and the repeat of the state corrects the table as the test wants to show.
- **Verification:** `ROUNDS=8 KEEP_GOING=1 docker/hang-hunt.sh replication` twice after the fix: in 128 runs this test did not fail once.

**History**

| Date | Event |
|---|---|
| 2026-10-29 | Found in the hunt that validated the `take` and the FIFO forward in the batch. The same hunt on the two earlier commits gave the same rate, so it was already there. |
| 2026-11-10 | Cause found (the cut of the channels outlasted the reconnect attempts and the nodes excluded each other); fixed in the test with `NO_VOTE`; 128 runs with no failure. |

## KI-010: A register that checked the message before taking it

**Status:** Fixed · **Found on:** 2026-10-27 · **Fixed on:** 2026-11-28

- **Where:** `src/cluster/replication/replica.rs` (`Replica::register`, `reserve`). Found by `tests/chaos.rs` ([37-guarantees.md](37-guarantees.md)), seeds 2, 3 and 4, [PRB-077](30-decisions.md#resolved-problems-prb).
- **Symptom:** in about 8 % of the processes of the hunt (`docker/hang-hunt.sh chaos`, 8 at once; 13 in 160), "I5: seq N was acked on its queue and also reached the dead-letter" and, in some, "I3: seq N was acked (204) and delivered again".
- **How it was found:** the failure report of the chaos run now has a dump of the message that broke I3 or I5 (where it is, on each node and in each queue: `diagnosis`), and the hunt was run with a line at each register, commit, rollback and expiry of the replica and at the start and end of each ack and move to the dead-letter (taken out afterwards). The first reading (an expired register) was wrong: **no register expired** in any of the failing runs. In the log of one, the move to the dead-letter registered and committed on the three nodes (+80 ms), and only after that the register of the ack arrived on them, 120 ms after it had been sent, and was accepted.
- **Cause:** `ack_step`, `register_write` and `visibility_step` checked the message (`check_visibility`, `check_publish`...) in a blocking thread and then called `register`. The check and the reservation of the message were two steps with no lock between them, and under load (8 processes at once) a whole operation fitted in the gap: the ack checked a message that was in the queue, the move to the dead-letter registered and committed, and the ack registered, committed (it applies to a message that is gone, with no error) and was confirmed to the client with `204`.
- **Fix:** `register` reserves the message first (`by_message`, `409 cluster.conflict` for whoever arrives in the meantime) and runs the check with the reservation held; a failed check, or a call dropped in the middle of it, releases the reservation (`Reservation`, on `Drop`). The register repeated after the decision and the replay of events check nothing and are not affected.
- **Test:** `replica::tests::a_register_holds_the_message_while_its_check_runs` (a slow check; the second operation must get the conflict) and `a_register_whose_check_fails_releases_the_message`. Verification: the same hunt, 20 rounds of 8 processes: **0 failures in 160** (before the fix, 13 in 160); full suite, clippy and fmt.
- **Do not:** raise `write.pending.ttl` or the waits of the run: nothing expired.
- **It came back (2026-11-06 to 2026-11-28), with a second cause:** the nightly `chaos.yml` (200 seeds) failed on 8 nights with the same violations (seeds 310069, 312136, 313055, 316014, 318193, 320099, 324157, 326102). The hunt (`docker/hang-hunt.sh chaos seed_`) reproduced it in round 11 (1 process in 88, seed 2): the ack of the second delivery came back `204` **after** the message had reached the dead-letter. This time **registers did expire**: the log had 17 "pending register expired" in 4 ms (16:00:51.336) and, 10 ms later, the move to the dead-letter that had been getting `409 cluster.conflict` for 0.9 s went through; the late commit of the ack then found its register gone, registered again with `Request::decided` (no check) and was confirmed. The registers expired because `write.pending.ttl` was measured on the wall clock (`Clock::now`), which the run jumps by 8 s (the "clock +8 s" fault, and every 300 ms while it settles): a commit on its way to a node that had been mute waits for the call's 5 s, in which the test clock moved more than 100 s. In production the same happens with a jump of the wall clock of `write.pending.ttl` or more (NTP, a virtual machine that resumes) while commits are on the way. It is the form of [PRB-085](30-decisions.md#resolved-problems-prb) that the pending item thought the run did not exercise.
- **Fix (2026-11-28):** `write.pending.ttl` is measured on the monotonic clock (`Clock::elapsed`; [D245](30-decisions.md)). On the test clock, `advance` moves both clocks and `jump` only the wall one, and the monotonic one also follows real time; the run jumps (`jump`) and gives its nodes a `write.pending.ttl` of 10 s, twice the 5 s of a call to a mute node.
- **Test (2026-11-28):** `tests/replication.rs::a_wall_clock_jump_does_not_expire_an_ack_waiting_for_its_commit` (UC-CHS-006): the commits of an ack take 1.5 s, the wall clock jumps 31 s, the owner tries the move to the dead-letter. On the code before the fix it fails with "the ack was confirmed (204 No Content) and the message is also in the dead-letter on nodes [1, 3]"; with it, it passes. Units in `src/core/clock/tests.rs`.
- **Verification (2026-11-28):** the same hunt with the fix (`ROUNDS=40 PAR=8 KEEP_GOING=1 docker/hang-hunt.sh chaos seed_`, with the detailed logs on): **0 failures in 320 processes** (1 280 runs of seeds 1 to 4; before the fix, 1 in 88 processes). The 9 seeds that failed in the nightly run (310069 to 332081) passed one by one; full suite, clippy and fmt.

**History**

| Date | Event |
|---|---|
| 2026-10-27 | Seen with clock jumps of 35 s (3 runs in 400): thought to be an expired register (the first form of PRB-077). |
| 2026-10-29 | Seen without clock jumps in the hunt (3/96, 5/96, 3/96 on the code before the batches and with them): the batches did not change the rate. |
| 2026-10-29 | The dump and the lines at each register showed that no register expired: the check ran before the reservation. Fixed by reserving first. 0 failures in 160 processes. |
| 2026-11-06 to 2026-11-22 | The nightly `chaos.yml` failed on 8 nights with I5 (and I3 on half of them), one seed in about 200 each time. |
| 2026-11-28 | Reproduced in the hunt (1 in 88 processes) with the detailed logs: registers expired by a jump of the test clock while the commit was on the way. Fixed by measuring `write.pending.ttl` on the monotonic clock (D245); verification in the section. |

## KI-012: A channel burst that does not reach the other node in the hunt

**Status:** Fixed · **Found on:** 2026-10-29 · **Fixed on:** 2026-11-05

- **Where:** `tests/channel.rs::each_peer_has_an_out_queue_and_an_in_queue_that_drain` (and, once each, `every_node_has_one_channel_to_each_other_node_and_measures_it` and `two_connections_at_once_end_with_a_single_channel_per_pair`).
- **Symptom:** in `docker/hang-hunt.sh channel` (8 processes at once) it ends with `waited 30 s for: the burst to reach node 2`, in about 1 process in 14.
- **Cause:** the test, not the channel. The burst signals `ready` for invented topics (`t0` to `t299`). The next heartbeat (200 ms in the tests) lists the topics that are really ready, and `Signals::apply_keepalive` rightly removes the others from the table of node 2, so `t299` is there only until that heartbeat. On a loaded runner the check, every 10 ms, can miss that window, and then it waits 30 s for a state that will not come back. It was not a consequence of the batches: the same hunt failed at the same rate on the code before them.
- **Fix:** the test starts with `QUIET` (heartbeat of 30 s). In `every_node_has_one_channel_to_each_other_node_and_measures_it`, a separate cause: `queue_out` was read once and could catch a signal on its way (`left: 1`); it now waits for the queue to empty. The other test once named here is [A second channel that is not closed first](#ki-018-a-second-channel-that-is-not-closed-first).
- **Verification:** see the history. The server code did not change.

**History**

| Date | Event |
|---|---|
| 2026-10-29 | Found in the hunt that validated the `take` and the FIFO forward in the batch; the same rate on the earlier commit. |
| 2026-11-05 | The hunt of the whole file (40 rounds of 8 processes, on `4892068`) had a problem in 15 rounds: 18 failures of `each_peer_has_an_out_queue_and_an_in_queue_that_drain` and 1 of `every_node_has_one_channel_to_each_other_node_and_measures_it`. |
| 2026-11-05 | `each_peer_has_an_out_queue_and_an_in_queue_that_drain` failed on arm64 in #52, the first time in CI. With `QUIET`, the same hunt had 0 failures of it in 320 runs (it had 18) and 2 of `every_node_has_one_channel_to_each_other_node_and_measures_it`, fixed next. With both fixes, see [A second channel that is not closed first](#ki-018-a-second-channel-that-is-not-closed-first). |

## KI-009: The chaos run: a delivery past the limit and an ack the owner never applied

**Status:** Fixed · **Found on:** 2026-10-27 · **Fixed on:** 2026-10-27

- **Where:** `src/engine/messages/mod.rs` (`take`, `take_candidates`), `src/cluster/replication/coordinator.rs` (`commit_until_done`) and `src/cluster/protocol/mod.rs` (`Request::decided`). Found by `tests/chaos.rs` ([37-guarantees.md](37-guarantees.md)).
- **Symptom 1 (I5):** with `maxDeliveries: 2` a message was delivered with `deliveryCount: 3`, in most runs of seed 3. Cause: a delivery commit that reached the owner after its own invisibility had ended put the message in the ready list without the release that checks the limit. Fix: `take_candidates` does not deliver a message that used up its deliveries: it hides it for an instant and the next release sends it to the dead-letter (the first form of the fix, an immediate move, broke `a_shorter_ttl_expires_what_is_already_stored_even_in_flight`, which expects the `ttl` to win, and was changed). Test: `a_commit_that_arrives_after_its_invisibility_does_not_deliver_past_the_limit` (fails without the fix).
- **Symptom 2 (I1):** in about 1 run in 100 a confirmed message was never delivered: it was left only on its owner (the replicas had applied its ack), its delivery needs the replicas, and so its FIFO group stayed blocked for good. Cause: the commit of the ack to the owner arrived after the owner's register had expired; the coordinator registered it again and gave up on the first refusal, either because the receipt had expired or because another operation held the message (`cluster.conflict`). Fix: the register sent again after the decision checks no receipt (`Request::decided`) and, on a conflict, keeps trying until the other operation ends. Tests: `the_register_repeated_after_the_decision_checks_no_receipt` and `an_ack_the_replicas_applied_reaches_the_owner_even_if_another_operation_took_the_message` (fails without the fix).
- **How it was found:** the first suspect was the checker itself: the trail of a message (`History::trail`) showed that the `maxDeliveries: 2` of one queue had been applied to the others (a false positive, fixed in the checker). Then the failure report was extended with where the message is on each node, and it showed the owner holding a message the replicas no longer had. The baseline without the delivery fix also failed (1 run in 120), so the second cause was independent.
- **Not fixed:** an ack and a move to the dead-letter both decided when a register expires ([PRB-085](30-decisions.md#resolved-problems-prb), not seen); the failures once attributed to it were [a register that checked the message before taking it](#ki-010-a-register-that-checked-the-message-before-taking-it).
- **Do not:** raise the 30 s of `eventually` or let the run stop at the first delivery: the group blocked for good is exactly what the wait is there to show.

**History**

| Date | Event |
|---|---|
| 2026-10-27 | The run (I5 added) failed on seed 3 with `delivered 3 times, over maxDeliveries 2`; the first cause was the checker, which applied the limit to the queues without it. |
| 2026-10-27 | After the checker was fixed, 1 run in 5 still failed (a real delivery past the limit); the cluster test of the late commit reproduced it and the check at `take` fixed it. |
| 2026-10-27 | A second failure, I1 (a message never delivered), 1 run in 100; the same rate without the first fix, so independent. A group blocked by a message only on its owner. |
| 2026-10-27 | Fix of the register sent again (no receipt check): still 5 failures in 300 runs of the four seeds. The cluster test with a delayed commit and another operation on the message reproduced the rest (conflict at the new register); the coordinator now keeps trying. |
| 2026-10-27 | With both fixes and 35 s clock jumps: no I1 in 400 runs, 3 failures of another shape (I3 and I5, [PRB-077](30-decisions.md#resolved-problems-prb)). With 8 s jumps (below `write.pending.ttl`): **0 failures in 400 runs of the four seeds (1600 runs)**; before the fixes, about 1 in 100 failed. |
| 2026-10-27 | The check at `take` made `a_shorter_ttl_expires_what_is_already_stored_even_in_flight` fail (the `ttl` must win over the dead-letter); the final form hides the message and leaves the move to the release. Final code: the whole suite passes (47 binaries) and **0 failures in 250 runs of the four seeds (1000 runs)**. |

## KI-008: A restarted test node that loses its port to another test

**Status:** Fixed · **Found on:** 2026-10-26 · **Fixed on:** 2026-11-09

- **Where:** `tests/common/cluster.rs` (`respawn_node`) and the tests that bring a node back at the address of the one that fell (`tests/cold_start.rs`: `fall`, `come_back`).
- **Symptom:** `the process restarts: Bind { name: "do cluster", addr: 127.0.0.1:<port>, source: … AddrInUse … }` after the 30 s of `respawn_node`. Seen 3 times in about 1800 process runs of `docker/hang-hunt.sh cold_start …` (10 processes at once), in `when_several_nodes_connect_the_highest_version…` and in `a_node_that_joins_offers_the_definitions_of_its_disk…`; not seen in CI so far.
- **Cause (checked in the log of the failing run):** `fall()` shuts the node down and frees its cluster port; the test starts the node again on the same port later. In between, the system hands the freed (ephemeral) port to another listener: in the log the port was the cluster port of the fallen node and, two seconds later, the **client** port of a node of **another test of the same process**. `respawn_node` retries for 30 s, but that node keeps the port until its own test ends, so the retry cannot win. The tests of a binary run in parallel threads, so the same can happen in CI.
- **Fix:** `PortHold` in `tests/common/cluster.rs`: a placeholder listener bound right after the shutdown (in `fall` of `cold_start.rs` and `regroup.rs`) and dropped just before the new bind (`come_back`).
- **Verification:** `KEEP_GOING=1 ROUNDS=180 PAR=10 docker/hang-hunt.sh cold_start` (1800 process runs) and `KEEP_GOING=1 ROUNDS=150 PAR=10 docker/hang-hunt.sh regroup` (1500): **no** `AddrInUse`, against 3 in about 1800 before. The hunt takes one test file at a time (the next arguments filter test names). The 7 other failures of the `cold_start` hunt are other issues, in their own sections.
- **Do not:** raise the 30 s of `respawn_node`; the port does not come back while the other test lives.

**History**

| Date | Event |
|---|---|
| 2026-10-26 | Seen once in the hunt that validated the fix of the lost offer (round 29, 10 processes at once). The log shows the port reused by another node of the same process. Not fixed: unrelated to that change. |
| 2026-10-26 | Two more in the 1500-run validation (rounds 19 and 141), one of them in `a_node_that_joins_offers…`: the same `AddrInUse`. |
| 2026-10-28 | **First time in CI**: the `Release` run of the push to `main` (merge of PR #34, amd64) failed in `with_every_node_back_no_message_that_was_confirmed_is_delivered_again_whatever_the_falls` (`cold_start.rs`, `AddrInUse` on the cluster port). `PortHold` added; `cold_start` (13) and `regroup` (3) pass locally. |
| 2026-11-09 | Verified: 1800 runs of `cold_start` and 1500 of `regroup` under load without `AddrInUse`. `Fixed`. |

## KI-007: A definition offered to a node that was still joining

**Status:** Fixed · **Found on:** 2026-10-26 · **Fixed on:** 2026-11-09

- **Where:** `src/cluster/replication/definitions.rs` (`Definitions::offer`), tested in `tests/cold_start.rs`.
- **Symptom:** in CI, `cold_start` › `when_several_nodes_connect_the_highest_version_of_each_definition_wins_even_over_the_disk_of_the_coordinator` failed with `waited 30 s for: the highest version in every node` (on the PR run of 2026-10-26), and `a_node_that_joins_offers_the_definitions_of_its_disk_and_the_highest_version_wins` failed with `waited 30 s for: the offered queue in the cluster` (arm64, the push to `release`, the same day). Both only under load. Locally: 2 failures in about 290 runs of the two tests, with 10 processes at once.
- **Cause:** a node that joins offers what its disk held (`offer`). The winner was applied on the node and sent only as a frame of the channel (`relay`), and a frame only reaches the peers that this node knows at that instant. In the captured run the third node became active and offered `only-3` at 46.965; the second node was registered in the table at 46.972, seven milliseconds later, and was not a peer yet, so the frame did not go to it. Its synchronization had listed the definitions before the source applied `only-3` (at 46.986), and the channel frame was never sent to it: it ended up active with `shared` but without `only-3`, for good. A change decided by an owner does not have the gap: `coordinate` also sends a `definition-apply` to every member of the table (`spread`), and a synchronizing node records that request with the events and applies it at the end. `offer` was the only path that delivered a new definition only through the channel.
- **How it was found:** `docker/hang-hunt.sh cold_start …` reproduced it in the container; the log had no line about the offer, so temporary lines (`HUNT`, since removed) were added at the `offer`, `learn`, `relay` and `broadcast` and the failing run was captured again. Comparing, node by node, what was offered, to whom it was sent and what each node learned showed the `broadcast` with one peer, seven milliseconds before the second node appeared.
- **Fix:** after applying what wins, `offer` releases the key's lock and sends a `definition-apply` to every member of the table (`spread`, all the definitions at once), besides the `relay`. The lock is released first: with it held, two nodes offering the same definition would wait for each other until `write.commit.timeout`.
- **Test:** `tests/cold_start.rs::an_offered_definition_goes_to_every_member_of_the_table_and_not_only_to_the_peers_the_channel_knows` (UC-RTN-058) offers a definition from node 2 and requires a `definition-apply` to nodes 1 and 3; it fails without the fix.
- **Second cause (2026-11-09):** `spread` read the table **once**, before sending. A node whose register committed a few milliseconds after that reading was not in the list, and its synchronization pulled the definitions from a member that was still applying the change (the `definition-apply` of the spread had not finished there): the node ended up active without the definition, and the frame of `relay` did not reach it either. In the captured run of `when_several_nodes_connect…` the third node spread `shared` (version 6) and `only-3` to node 1 alone at 46.077–46.089; node 2 was registered at 46.112 and loaded `shared` at version 1 from the listing of node 1, which only finished applying at 46.22; at 52.24 node 2 offered its version 4, the others refused it, and node 2 kept it, without `only-3`. The run of `a_node_that_joins_offers…` (the arm64 failure of 2026-10-26, not reproduced then) was the same: the spread of `offered` went to one member, and the third node registered 60 ms later.
- **Second fix:** when the wait of `spread` ends, the table is read again and the members that came in meanwhile also get the `definition-apply`. At that point every member of the first reading answered (it already applied), and a node that is not in the table yet has not finished its register, so it pulls the definitions only later, from members that already have the change. The owner's `coordinate` uses the same `spread` and has the same correction.
- **Test of the second fix:** `tests/cold_start.rs::a_node_that_registers_while_an_offer_is_spreading_also_receives_it` (UC-RTN-058): the `definition-apply` to node 1 is held back (the call gives up after 5 s), a new node that was cut from the network registers while node 2 waits and stops before it pulls the definitions (`pause_sync` in `topics`), and node 2 must send the change to it too; it fails without the fix (`node 2 tells the new node, which came in during the spread`). Under load the register alone may take more than those 5 s; then the attempt tests nothing, the test waits for that node to finish its join (one node synchronizes at a time) and tries again with another node, up to 5 times.
- **Verification of the second fix:** `KEEP_GOING=1 ROUNDS=120 PAR=10 docker/hang-hunt.sh cold_start`: 1200 process runs with **no** failure of `when_several_nodes_connect…` or of `a_node_that_joins_offers…` (before: 2 in 1800). The final version of the new test, in `KEEP_GOING=1 ROUNDS=30 PAR=10 docker/hang-hunt.sh cold_start`: 300 runs, no failure of it.

**History**

| Date | Event |
|---|---|
| 2026-10-26 | First failure in the CI of the PR (`when_several_nodes_connect…`); passed locally in 3 + 40 + 9 runs. |
| 2026-10-26 | Second failure, in the push to `release` on arm64 (`a_node_that_joins_offers…`), another test of the same binary and the same area. |
| 2026-10-26 | `docker/hang-hunt.sh cold_start` (10 processes at once): failure in round 13 and in round 16 of another run, both in `when_several_nodes_connect…`. With the temporary log, the cause above. |
| 2026-10-26 | Fix applied and test added (fails without the fix). The same hunt with the fix, 1500 process runs: see the next row. |
| 2026-10-26 | Verification: `KEEP_GOING=1 docker/hang-hunt.sh cold_start …`, 150 rounds of 10 processes at once (1500 runs of the offer tests): **no** `waited 30 s` for a definition, against 2 in about 290 runs before the fix. The only 2 problems were `AddrInUse` when restarting a node (see "A restarted test node that loses its port to another test"), unrelated. |
| 2026-11-09 | **Reopened**: `waited 30 s for: the highest version in every node` in `when_several_nodes_connect…`, twice in 1800 process runs of `KEEP_GOING=1 ROUNDS=180 PAR=10 docker/hang-hunt.sh cold_start` (rounds 45 and 54). The log at the default level does not say which node misses which definition; the next step is the hunt of this test alone with temporary lines at `offer`, `learn` and `spread`. |
| 2026-11-09 | The same hunt with temporary `HUNT` lines at `offer`, `apply_with` and `spread` (since removed): 2 failures in 1800 runs, one of each test of the area (rounds 15 and 148), both the second cause above. Fixed in `spread` with the test above. |
| 2026-11-09 | Verified: 1200 runs with no failure of the two tests of the area. The first version of the new test depended on the whole join fitting in the 5 s of the call and failed in the container under load; rewritten (the pause in `topics` and the new attempt) and run 300 times with no failure. The only failure of those 300 was another one: [a node excluded while it synchronizes that cannot come back](#ki-023-a-node-excluded-while-it-synchronizes-that-cannot-come-back). |

## KI-006: A channel accept that locked the peers twice

**Status:** Fixed · **Found on:** 2026-10-26 · **Fixed on:** 2026-10-26

- **Where:** `src/cluster/channel/mod.rs` (`Channels::accept`).
- **Symptom:** in the CI run of the server on amd64 the last test of the `nodes_api` binary stayed at "has been running for over 60 seconds", with no output and no failure message. It was `a_node_that_does_not_answer_makes_the_consolidated_reads_partial_and_says_which` in one run and `a_prune_that_fails_on_a_node_names_it_and_repeating_it_is_safe` in another: both isolate node 3 and bring it back. It does not reproduce alone: 3 hangs in 120 runs of the binary, every one under load (several processes at once).
- **Cause:** `accept` looked the peer up with `match self.lock().get(from).cloned() { … None => { self.sync_members(); … } }`. The guard of `lock()` is a temporary in the scrutinee, and a temporary in the scrutinee of a `match` lives until the end of the whole `match`. `sync_members` (and `drop_all`, which it calls) lock the same `std::sync::Mutex` again, which is not reentrant: the thread blocks on itself forever. It only happens when a peer opens a channel that the node does not know yet (a race after the network comes back or while a node drains). On the production runtime a worker thread is lost and the lock of the peers is held for good, so every other task that touches the channels hangs: the node stays alive and stops answering the cluster. In the tests (`current_thread` runtime) nothing moves any more, **not even the timeouts**, which is why the log went silent.
- **How it was found:** with `TABA_TEST_LOG=taba_node=trace` the log of the hung run ended in a `drain started` that never finished, and not even the `drain.timeout` (25 s, which logs when it runs out) showed up: the whole runtime was stuck, not waiting. The stack of every thread, taken with `gdb` in a Linux container (recipe in [25-testing.md](25-testing.md#investigating-a-test-that-hangs-or-fails-only-sometimes)), showed `accept → sync_members → drop_all → Channels::lock` blocked.
- **Fix:** the lookup is its own statement (`let known = self.lock().get(from).cloned();`) and the guard is gone before `sync_members` runs; `receive` already did it this way. The same shape was removed from three `if let` that held a guard in the scrutinee (`allow_new_vote`, `Backup::usage`, `Sync::abandon`) and `clippy::significant_drop_in_scrutinee` is now on for the workspace (D179).
- **Test:** `tests/channel.rs::a_channel_from_a_node_the_peers_do_not_know_yet_is_refused_without_blocking_the_node` (UC-CAN-029) calls `accept` for an unknown peer on its own thread and fails after 10 s if it does not return. It fails without the fix.

**History**

| Date | Event |
|---|---|
| 2026-10-26 | Seen in CI as a test "running for over 60 seconds" (the second occurrence in another test of the same binary). Not reproduced alone or in 40 sequential runs; reproduced with 6 concurrent processes (1 hang in 48 runs). |
| 2026-10-26 | Logs on: 1 hang in 16 runs of the two tests; the last line was a drain that never ended. In a Linux container with `gdb`: 1 hang in 56 runs, and the stack gave the cause above. |
| 2026-10-26 | Fix applied, test added (fails without the fix). `cargo clippy --all-targets -- -D warnings` clean with the new lint. The two tests, repeated in the same container with 8 processes at once: see the next row. |
| 2026-10-26 | Verification: 100 rounds of 8 processes at once (800 runs of the two tests) in the container that hung before, none hung; before the fix it hung once in every 16 to 56 runs. The `channel` binary passed (16 tests). |

## KI-004: A notice test that waits 30 s once in the full suite

**Status:** Fixed · **Found on:** 2026-10-20 · **Fixed on:** 2026-11-08

- **Test:** `notify.rs` › `a_notice_is_a_hint_that_ends_fetched_or_empty` (and, under load, the two other tests of the file).
- **Symptom:** a `waited 30 s` panic from `eventually_async` (`tests/common/cluster.rs`) in one run of `cargo test -p taba-node`, right after the build. Alone it passed 3 times in a row with and without the change under test, and a second full run was green.
- **Cause:** the test fabricates a node's state (a `Ready` signal of node 1) and then waits for the `GET` of node 2 to ask node 1 for a `take`. But a peer's heartbeat is the **complete** state of that peer (`apply_heartbeat`): the real heartbeat of node 1, with no ready messages, erased the injected entry, `ready_peers` came back empty, no `take` was made and the "empty" notice was never counted. Under load (the full suite, a slow runner) the heartbeat landed between the injection and the `take`. The two other tests of the file were short on time margin: in the second the notice passed to the next listener (`sent` 2 instead of 1) when its wait of 700 ms was overrun by a starved `sleep(250)`, and in the first the window of 1500 ms closed before the 24 publications ended. The server was right in all three.
- **Fix:** tests only. The first injects the old hint again until the notice is counted (it is still the same old hint); the second waits 2500 ms for a listener; the third has a window of 4000 ms and waits for a notice with more than one message instead of reading only the last quantity.
- **How it was found:** `docker/hang-hunt.sh notify` with the three tests together (12 processes at once, `KEEP_GOING=1`) reproduced it: 20 of 30 rounds failed (the test alone did not fail in 320 runs). Temporary `HUNT` lines in `receive`, `ready_peers` and `take_remote` showed `ready-received … has_ready=true` and, 4 ms later, `ready_peers raw n=0`.
- **Verification:** after the fix, 480 runs (40 rounds of 12 processes) without a problem.

**History**

| Date | Event |
|---|---|
| 2026-10-20 | Failed once in a full local run; passed alone (3 runs) and in the next full run. |
| 2026-10-22 | Failed again in a full local run (`waited 30 s for: the old notice counted as empty`); passed 6 of 6 alone right after. The change under test does not touch the notices. Cause still not identified. |
| 2026-11-08 | Failed in the CI of the pull request of the Pulumi provider (`Server (build and tests, amd64)`). Reproduced with the hunt (20 of 30 rounds), cause found in the log and fixed in the tests; 480 runs without a problem. |

## KI-003: Rejoining after a symmetric partition

**Status:** Fixed · **Found on:** 2026-10-19 · **Fixed on:** 2026-10-20

- **Test:** `failures.rs` › `after_a_partition_where_each_side_excluded_the_other_the_losing_side_joins_again`.
- **Symptom in CI:** "waited 30 s for: the four nodes in a single table".
- **Cause (confirmed):** when the two halves met, both nodes of the losing side redid the join at the same time. One of them (node 3 in the capture) was accepted through the other while the other was still being reset, received a table with just the two of them and started to synchronize with it as source; that source then joined the winning side and no longer had the node in its table. The sources answered `cluster.not-member` and the node, in `syncing`, kept asking for 60 s (`cluster.sync.timeout`) before entering `failed`: `handle_exclusion` only acts on an `active` node, so a syncing node never found out it had been excluded. In production the same sequence would end in a node in `failed` after a minute.
- **Fix:** while the synchronization waits for a source (`NoSource`), it asks the members of the table it received; if one of them has a newer table without the node, the synchronization ends with `SyncError::Excluded` and `finish_join` forgets the table, resets the local state and the bootstrap redoes the join (`ClusterService::excluded_while_syncing`).
- **Test of the fix:** `failures.rs` › `a_syncing_node_that_the_sources_excluded_redoes_the_join_instead_of_failing` (fails without the fix, `waited 30 s for: the node to redo the join`).

**History**

| Date | Event |
|---|---|
| 2026-10-19 | Failed in both CI runs of PR #3 on the amd64 runner; passed on arm64 and on the `release` push with the same code (the PR only changed `release.yml`). Test marked `#[ignore]`. |
| 2026-10-19 | Investigation: it is not `NO_VOTE` (the test does not use it) nor the lock-order inversion. Did not reproduce locally: passed in 12 and in 30 simultaneous runs of the same binary. |
| 2026-10-20 | Reproduced locally with 40 to 60 simultaneous runs of the binary (1 failure in each of two batches). A temporary dump of each node's state and tables at the timeout showed the node stuck in `syncing` with an old table; the cause above. |
| 2026-10-20 | Fix applied and `#[ignore]` removed. Verification: 180 simultaneous runs (3 batches of 60) of the test, all passed; the new test fails without the fix; the whole `taba-node` suite passed (one unrelated one-off failure, recorded above). |

## KI-002: A healthy channel that does not come back

**Status:** Fixed · **Found on:** 2026-10-18 · **Fixed on:** 2026-10-19

- **Tests:** `failures.rs` › `the_messages_of_the_excluded_node_wait_and_are_delivered_by_the_new_primary` and `replication.rs` › `with_a_node_down_only_the_publications_it_owns_fail_and_the_replica_catches_up`.
- **Symptom in CI:** consuming through node 1 stops halfway (e.g. 16 of 28 messages), "waited 30 s for: the node to join the cluster", or publications owned by healthy nodes failing while one node is down.
- **Cause (confirmed):** `NO_VOTE` in `tests/common/cluster.rs` prevented the exclusion vote by raising the reconnection backoff of **every** channel to 600 s. On a slow runner a healthy channel dropped after 500 ms without a keepalive and would only come back 10 minutes later; `take` and the signals between two healthy nodes stopped. A simulated 100 ms drop reproduced the failure locally.
- **Fix:** `NO_VOTE` turns the vote off with `TABA_CLUSTER_CHANNEL_RECONNECT_RETRIES=100000` and `TABA_CLUSTER_CHANNEL_QUEUE_MAX_AGE=600s`, without touching the backoff.

**History**

| Date | Event |
|---|---|
| 2026-10-18 | Failures seen in CI; both tests marked `#[ignore]`. Cause reproduced locally with a simulated 100 ms drop between nodes 1 and 2. |
| 2026-10-19 | Fix applied to `NO_VOTE` and `#[ignore]` removed from both tests. Verification: the six test files that use `NO_VOTE` passed 6 times in a row with six processes in parallel (36 runs). The rare hang in `cluster.shutdown()` (≈ 1 in 25), seen in an earlier attempt, did not appear. |

## KI-001: Lock-order inversion when choosing replicas

**Status:** Fixed · **Found on:** 2026-10-18 · **Fixed on:** 2026-10-18

- **Where:** `src/cluster/channel/mod.rs` (`build_batch`) and `src/cluster/replication/signals.rs` (`ready_peers`).
- **Risk:** `build_batch` holds the peer lock and calls the signals; `ready_peers` held the tables lock and called `is_live`, which takes the peer lock. On the production multi-thread runtime this could deadlock.
- **Fix:** collect the candidates under the tables lock, release it, and only then filter with `is_live` (commit `a9ecf01`).

**History**

| Date | Event |
|---|---|
| 2026-10-18 | Found while analysing `NO_VOTE`. Fixed the same day (`a9ecf01`). |

The lessons learned from all the issues are in [36a-known-issues.md](36a-known-issues.md#lessons-learned).

## Sources and evidence

- KI-046: `crates/taba-node/tests/common/cluster.rs` (`eventually_some`, `eventually_collect`), `crates/taba-node/tests/chaos.rs`, `crates/taba-node/src/engine/messages/stats/mod.rs` (`longpoll_expired`), `crates/taba-node/src/storage/messages/excluded/tests.rs`.
- KI-045: `crates/taba-node/tests/stream.rs` (the last reads of the session test).
- KI-044: `crates/taba-node/tests/backup.rs` (the exclusion test).
- KI-043: `connectors/gateway-contract-broker/drivers/amqp/rust/src/main.rs` (`barrier`, `closed_reason`), `connectors/gateway-contract-broker/drivers/amqp/{java/src/Main.java,python/driver.py,node/driver.js,csharp/Program.cs,csharp/Client.cs}` (`barrier`), `connectors/gateway-contract-broker/scenarios/amqp/reference/consume.scn`; the log of run 47212686078.
- KI-040: `connectors/gateway-contract/drivers/java/build-and-run.sh` (the Maven call), the Maven cache of the workflows; the log of the job `gateway-contract` on pull request #133.
- The tests cited and `tests/common/cluster.rs` (`NO_VOTE`, `FAST`, `WAIT`, `TABA_TEST_LOG`).
- `src/cluster/channel/mod.rs` (`accept`, `receive`, `sync_members`, `drop_all`, `allow_new_vote`), `src/cluster/backup/evict.rs`, `src/cluster/sync/mod.rs` and `tests/channel.rs` (UC-CAN-029).
- `src/cluster/replication/definitions.rs` (`offer`, `spread`, `relay`, `coordinate`), `src/cluster/service/mod.rs` (`recover_previous_life`, `finish_join`, `activate`) and `tests/cold_start.rs` (UC-RTN-058); the timeline of the lost offer is in the log kept from the hunt of 2026-10-26.
- The hang of 2026-10-26 was reproduced locally and in a Linux container; the stack, the logs and the run counts are the ones in the history table.
- The failures were seen in the repository's CI logs; the "found" dates come from the git history and the logs.
