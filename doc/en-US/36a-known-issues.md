---
title: "Known issues: open"
summary: "The intermittent tests and known issues still open (or reopened): each with its status, dates, cause found so far, next step and the history of occurrences and attempts. The fixed ones are in 36f."
type: reference
status: partial
verified-on: 2026-12-24 @ 9a59c78
sources: [.github/workflows/release.yml, .github/workflows/codeql.yml, crates/taba-node/tests/backup.rs, connectors/pulumi/scripts/generate.sh, crates/taba-node/src/cluster/recovery/mod.rs, crates/taba-node/src/cluster/recovery/restoration.rs, crates/taba-node/src/cluster/recovery/finish.rs, crates/taba-node/tests/restore_lives.rs, crates/taba-node/tests/regroup.rs, crates/taba-node/src/engine/messages/blocks.rs, connectors/gateway-contract/drivers/go/main.go, connectors/gateway-contract/scenarios/aws/sqs-standard.scn, connectors/gateway-contract/scenarios/taba/limits-sqs.scn, crates/taba-node/tests/partition.rs, crates/taba-node/tests/batch.rs, crates/taba-node/src/cluster/replication/definitions.rs, crates/taba-node/tests/cold_start.rs, crates/taba-node/src/cluster/channel/mod.rs, crates/taba-node/tests/channel.rs, crates/taba-node/tests/failures.rs, crates/taba-node/tests/replication.rs, crates/taba-node/tests/notify.rs, crates/taba-node/tests/common/cluster.rs, crates/taba-node/src/cluster/sync/mod.rs, crates/taba-node/src/cluster/service/mod.rs]
---

# Known issues: open

> Read first: [25-testing.md](25-testing.md).

This file holds the sections of the issues that are **open** (`Open` or `Reopened`). Their index, where each file is and the pattern of a section are in [36-known-issues.md](36-known-issues.md); the fixed ones are in [36f-known-issues.md](36f-known-issues.md).

## KI-056: A stream with records removed by ifEmpty right after its primary restarted

**Status:** Open · **Found on:** 2026-12-24 · **Fixed on:** —

- **Where:** `ensure_stream_empty` (`crates/taba-node/src/http/topics/mod.rs`), the check of `DELETE /topics/{topic}?ifEmpty=true` on a stream.
- **Symptom:** `204`, and the stream is removed with its records, where `409 topic.not-empty` is expected.
- **Cause:** the check takes as empty a partition whose `endOffset` is not above its `startOffset`, and the `endOffset` is the confirmed end, which a primary that has just restarted counts from 0 until a replica fetches from it ([KI-055](36f-known-issues.md#ki-055-the-confirmed-end-of-a-stream-read-before-a-restarted-primary-knew-it)). Reproduced with the fetches to the restarted node held (a temporary change of the test of KI-055): the 3 runs in which it led the partition and answered `endOffset` 0 removed the stream with its record; the other 9 answered `409`.
- **Risk:** only in the moment between the restart of the primary and the first fetch of a replica, and longer if no replica reaches it. `DELETE` without `ifEmpty` removes the records by design and is not affected.
- **Next step:** decide by the end of the log of the primary, not by the confirmed end (a record not confirmed yet is also a record), with a test that holds the fetches and expects `409`.

**History**

| Date | Event |
|---|---|
| 2026-12-24 | Found by reading who else uses the `endOffset` of KI-055, and reproduced as above. |

## KI-054: An exclusion that does not end in an overloaded hunt

**Status:** Open · **Found on:** 2026-12-24 · **Fixed on:** —

- **Test:** `transactions_cluster.rs` › `an_open_transaction_survives_the_loss_of_its_coordinator_and_of_the_partitions_it_led` (UC-TRX-020).
- **Symptom:** `waited 60 s for: the coordinator was excluded`; one node keeps trying to join and is refused with `cluster.node-frozen` (more than 1,000 attempts).
- **Cause:** not identified. In the log, channels between nodes that were not isolated also went down, under load, right before the votes.
- **Next step:** run `PAR=10 docker/hang-hunt.sh transactions_cluster` again and follow, by node id, who voted for whom and which node was frozen.

**History**

| Date | Event |
|---|---|
| 2026-12-24 | Failed once in 250 runs of the file, 10 at a time, in the hunt of [KI-053](36f-known-issues.md#ki-053-transaction-tests-that-failed-under-load-and-an-ack-that-never-closed-the-quorum). |

## KI-050: A cluster test that picks a port and loses it to another test

**Status:** Open · **Found on:** 2026-12-15 · **Fixed on:** —

- **Test:** `cluster.rs` › `the_first_node_starts_the_cluster_even_when_the_balancer_sends_the_listing_to_itself` (UC-ING-005).
- **Symptom:** `Bind { name: "of the cluster", addr: 127.0.0.1:39961, source: AddrInUse }` at `cluster.rs:84`, on the amd64 runner; the same code had passed in the pull request before, and 6 runs in a row on a developer machine passed.
- **Cause:** the test asks the system for a free port with `bind("127.0.0.1:0")` and **drops** the listener before the node binds it; another test of the same binary, which also binds on port 0, can get that port in between.
- **Next step:** let the node bind port 0 and read the port it got (as the other tests do), or retry with a new port when the bind fails with `AddrInUse`.

**History**

| Date | Event |
|---|---|
| 2026-12-15 | Failed once in the `Server (build and tests, amd64)` job of the "Release v0.3.32" pull request; passed when the job ran again. |

## KI-048: A copy that does not learn of a delivery on a plain queue

**Status:** Open · **Found on:** 2026-12-05 · **Fixed on:** —

- **Test:** `batch.rs` › `on_a_plain_queue_the_owner_delivers_alone_and_the_other_nodes_learn_of_the_delivery_after` (UC-ENT-032).
- **Symptom:** `waited 60 s for: every copy knows the delivery`; the three nodes stay alive, with the sweeps in the log.
- **Cause:** not identified. The reading that fits, not confirmed: the delivery notice the owner sends afterwards (D199) reaches a replica before the commit of the publication (the quorum is 2 of 3), is dropped and nothing sends it again. If so, a replica that took the message over would deliver it again (which "at least once" allows).
- **Next step:** run `docker/hang-hunt.sh batch on_a_plain_queue` and log, on each node, the arrival of the commit and of the delivery notice.

**History**

| Date | Event |
|---|---|
| 2026-12-05 | Failed in a full run of `cargo test -p taba-node` on Windows and in 1 of 5 runs in a row of the `batch` file (in the other 4 the 10 tests passed in 3 s). |
| 2026-12-23 | An effect this reading would explain, once in an overloaded hunt of `transactions_cluster.rs` › `a_transaction_whose_coordinator_was_lost_before_deciding_can_be_sent_again`: after the owner was lost, the transaction aborted with `message.stale-receipt` (nothing applied, the message is delivered again). Not seen again in the runs that followed; the cause is not identified. |
| 2026-12-24 | The same effect in the same test, once in 250 runs of `transactions_cluster.rs`, 10 at a time. |

## KI-047: The first produce of the Go driver on Kafka 3.9 right after creating a topic

**Status:** Open · **Found on:** 2026-12-05 · **Fixed on:** —

- **Test:** `connectors/gateway-contract-broker/run.sh --protocol kafka --target reference --version 3.9 go` (Kafka gateway contract, reference target: Apache Kafka, without Taba), variant `go-current` (franz-go 1.20.5).
- **Symptom:** 31 of 41 lines passed. `produce-fetch.scn:3` and `groups.scn:4`, the first produce after a `createTopic`, failed with `record failed after being retried too many times`; the other 8 failures follow from it (the lost record shifts offsets and values). The same driver on Kafka 4.1, in the same run, passed all 41.
- **Cause:** not identified. The reading that fits, not confirmed: the broker has not published the leader of the new partition yet, and the 10 retries (`RecordRetries(10)`) run out before it does.
- **Next step:** on the next failure, turn the franz-go log on in the driver to see the error of each attempt; if it is the leader not published yet, the driver's `createTopic` will wait for the metadata to show the leader of every partition.

**History**

| Date | Event |
|---|---|
| 2026-12-05 | Failed in a full local run of the reference target; 3 runs in a row of only the Go driver on Kafka 3.9 passed (41/41). |

## KI-042: The verification of a release and CodeQL stopped by the API rate limit of the repository

**Status:** Open · **Found on:** 2026-12-03 · **Fixed on:** —

- **Where:** the `Verify alignment` job of `release.yml` (the `verify` job) and the `CodeQL` jobs (`codeql.yml`, upload of the results), on the candidate `v0.3.26-rc.1` and on the pull request "Release v0.3.26" (#163).
- **Symptom:** `##[error]attestation \`terraform-provider-taba_…zip\`` on 9 files of the Terraform provider in the first attempt; in the second, every check of the job failed (`git \`v0.3.26-rc.1\``, the images, the Release, `SHA256SUMS`), each with `API rate limit exceeded for installation` (`403`). In the same hour the CodeQL jobs (`rust`, `actions`, `csharp`) failed at the upload with the same message. The same files checked locally with `gh attestation verify` passed.
- **Cause:** the `GITHUB_TOKEN` of the workflows shares one hourly quota of the repository (the installation of GitHub Actions). In about an hour that quota went to: the release of the candidate (46 assets), its `verify`, which calls the API once per asset (`gh attestation verify`) and per tag, image and chart, the CI, CodeQL and Fuzzing of two pull requests and the builds of a merge into `release`, plus each attempt again. The Terraform and Pulumi providers raised the number of assets of a Release, and so the number of calls of the `verify`.
- **Next step:** make the `verify` cheaper: check the attestations of the files of the Release with one call where `gh` allows it (or a sample plus the `SHA256SUMS`, whose own attestation covers the rest), and stop on the first `API rate limit exceeded` with a message that says so, instead of marking each later check as failed. Avoid triggering a new run while a release is being verified (a merge into `release` right after a candidate).
- **Do not:** treat a red `Verify alignment` as a broken release without reading the message: a `403` of rate limit says nothing about the published files. Do not retry in a loop: each attempt spends more of the same quota.
- **Workaround:** wait for the hourly quota to reset and run the failed job again (`gh run rerun <run> --failed`).

**History**

| Date | Event |
|---|---|
| 2026-12-03 | Found on `v0.3.26-rc.1`: `Verify alignment` failed twice (attestations of the Terraform provider, then every check with `API rate limit exceeded for installation`), and CodeQL failed at the upload on #163 and on the merge of #164. Passed after the quota reset, run again at 18:08 (BRT): the `verify` of the candidate (third attempt) and CodeQL. The final `v0.3.26`, released at 18:28 with no other run at the same time, passed its `verify` at the first attempt. |

## KI-038: The check of the Pulumi SDKs that stops with no message in CI

**Status:** Open · **Found on:** 2026-11-26 · **Fixed on:** —

- **Where:** job `Pulumi provider (unit tests and generated SDKs)` of `ci.yml`, step `connectors/pulumi/scripts/test.sh sdks` (it runs `connectors/pulumi/scripts/generate.sh`).
- **Symptom:** the step ends with `Process completed with exit code 1` about 70 s after `[converter plugin terraform-1.4.0] installing`, with no other line: not the `schema.json or an SDK changed` of the check, not an error of `tfgen`. Seen once, on the Dependabot pull request #131 (rusqlite 0.42 → 0.43, which does not touch the Pulumi provider), on 2026-11-23; the same job passed on #130 and #132 the same day, and on #131 when re-run on 2026-11-26.
- **Cause:** not identified. The steps of `generate.sh` that download Go modules (`go get` of the Pulumi SDK and of the floors, `go mod tidy`) sent their output and their errors to `/dev/null`, so a failure there (a module proxy that did not answer, for example) ends the script with no message; that is the likeliest reading, not a confirmed one.
- **Next step:** those steps now write their output to a file that is printed when they fail. At the next occurrence, the log of the job shows the error of `go get` or `go mod tidy`.
- **On Windows (a separate cause, fixed):** the same check failed every time on a Windows clone with `core.autocrlf`, with `unable to convert HCL example for Pulumi entity '#/resources/taba:index/token:Token'` and the example of `Token` gone from the schema and the four SDKs. The docs of the Terraform provider come out with CRLF there, and the regular expression of `connectors/pulumi/provider/docs_edits.go` that removes the `lifecycle` block of the token example only knew `
`, so the block stayed and the converter dropped the example. The expression now accepts `
`; test `connectors/pulumi/provider/resources_test.go::TestDocsEditsRemoveTheLifecycleBlockWithAnyLineEnd` (UC-IAC-035), and `test.sh sdks` passed on Windows after it. It does not explain the failure in CI, whose checkout is LF. The root of the Windows failure, CRLF in the checkout, is also gone: `.gitattributes` checks the Go sources and the docs and examples of the Terraform provider out with LF ([PRB-113](30-decisions.md#resolved-problems-prb)).
- **Do not:** retry the step in a loop without knowing what failed.

**History**

| Date | Event |
|---|---|
| 2026-11-23 | Failed on pull request #131 with no message; passed on #130 and #132 the same day. |
| 2026-11-26 | Passed when re-run on #131. The download steps of `generate.sh` now print their errors. On Windows the check failed twice in a row with the token example dropped (CRLF in the docs); the edit of the docs now accepts CRLF and the check passed. |

## KI-034: A restarted node in the table together with the old one in an overloaded hunt

**Status:** Open · **Found on:** 2026-11-10 · **Fixed on:** —

- **Test:** `tests/failures.rs::a_node_that_restarts_with_the_same_address_waits_for_the_vote_and_joins_as_a_new_node` (UC-CNC-002, UC-CNC-007, UC-FRZ-005, UC-CAN-014).
- **Symptom:** `the new node's request waited for the end of the vote`: a table had the old node and the new one together for a moment. Once in 80 runs of `ROUNDS=10 KEEP_GOING=1 docker/hang-hunt.sh failures`, in a round in which the full suite (`cargo test`) was also running on the same machine (the same round had other failures and hangs of overload). The same hunt repeated with the machine free (80 runs) did not fail.
- **Cause:** not confirmed. Reading of the kept log (2026-11-26, `target/hunt-failures-loaded/run_7_1.log`; the cluster of this test is the one of the old node `…72b8…`, restarted as `…7352…` at the same cluster port): the vote reached the quorum at 36.635, one node took the old one out of the table at 38.308 (`node out of the cluster reason=Vote`, after the held `unregister`), and 3 ms later the other one opened **a new vote against the same old node** (`yes=1 healthy=2`): for it the old node was still a member. The new node registered at version 5 and, 160 ms later, a node dropped a version 5 with `member change that does not fit the table: ignored`. That is the signature of a table that took the join as its version 4 with the old node still in it, then dropped the exclusion (version 4, not ahead) and the join (version 5, the node already a member). Phase 1 of a member change does not check the version of the participant's table: [D244](30-decisions.md). The log does not say which node writes each line, so which path left the participant behind was not confirmed.
- **Next step:** repeat the hunt with [D244](30-decisions.md) implemented (the node with the diverged table now takes the peers' one) and, without a new failure, move it to the fixed ones. The warning of `cluster/members` now names its node and the test fails with the table version that had both nodes (`taba.members.changed`): the next failing hunt confirms the path.
- **Do not:** raise the deadline of the held call.

**History**

| Date | Event |
|---|---|
| 2026-11-10 | One failure in an overloaded hunt (the full suite running at the same time); none in the clean repeat of 80 runs. |
| 2026-11-26 | Reading of the kept log: a table that took the join before the exclusion and then dropped both frames (`does not fit the table ... version=5`). Recorded as D244 (phase 1 without the version of the table); the server was not changed. |
| 2026-12-01 | The test no longer samples the tables every 5 ms: every table version nodes 1 and 2 apply is a `taba.members.changed` event with its members, and the test checks all of them (a state shorter than 5 ms could slip between two samples). The warning `member change that does not fit the table` now carries the `node` that writes it and the change, which is the next step above. |
| 2026-12-10 | D244 implemented: a `membership` frame of a change the node never applied, or that does not fit the table, shows the divergence, and the node takes the members' table with the highest version (`tests/channel.rs::a_node_whose_table_diverged_takes_the_peers_table_when_a_frame_shows_it`). The hunt was not repeated yet. |

## KI-005: A FIFO restart test that waits 30 s in a combined run

**Status:** Open · **Found on:** 2026-10-22 · **Fixed on:** —

- **Test:** `fifo.rs` › `a_restart_keeps_the_busy_groups_and_the_rows_that_deduplicate` and, with the same symptom, `messages.rs` › `stopping_saves_memory_to_disk_and_the_next_start_resumes_it` (both restart a node over the disk of the previous life).
- **Symptom:** `waited 30 s for: the folders of the previous lives to be restored` (`TestNode` waits for the restoration of the disk it takes over before it returns). Seen in 2 of 4 combined runs (the `fifo`, `messages`, `volatile`, `operations`, `topics` and `auth` binaries one after the other, and the full suite); alone it passed 8 times in a row, and 12 runs of the whole `fifo` binary and 5 more combined runs with the logs on did not fail.
- **Cause:** not confirmed. The reading that fits (found on 2026-11-10, without a failing run): `Recovery::drop_lives` tried **once** to delete the folder of each restored life. On Windows a file that another handle holds without delete sharing cannot be deleted: SQLite opens its files that way, and so may an antivirus or the indexer reading a new file. A handle still open for a moment (a connection to the life's database being closed, a scan) made `remove_dir_all` fail, the folder stayed, and the wait of `TestNode` for the folders to go ran out. It matches what was seen (only on Windows, only in combined runs, which write and scan more files, and never alone), but no failing run was kept to show the warning `could not delete the folder of a restored life`.
- **Fix (2026-11-10, in the server, not yet confirmed as the fix of this issue):** `drop_lives` tries again (5 more times, about 3 s in all) while the folder is still there, and says how many attempts it took. Windows test `tests/restore_lives.rs::the_folder_of_a_restored_life_is_deleted_even_if_a_file_in_it_is_held_for_a_moment` (UC-RTN-049): a file held as SQLite holds it makes the first removal fail, and the folder goes once the handle closes; with a single attempt it fails.
- **Next step:** the failure now carries the node's `taba.restore.lives_dropped` event (`kept` or `failed`, with its fields). Before that, on the next combined runs on Windows, look for `could not delete the folder of a restored life` or `deleted after a retry` in the log; if the failure comes back without either, the cause is another one (the restoration did not finish: `the folders of the previous lives stay`). It stays open until then.

**History**

| Date | Event |
|---|---|
| 2026-10-22 | Found while moving the integration tests to the one-node profile: failed in two combined runs, passed alone and with the logs on in later runs. |
| 2026-10-22 | Failed in two full runs in a row (`cargo test --no-fail-fast`, `waited 30 s`, in `common/cluster.rs`); the `fifo` binary alone passed 4 times and a third full run did not fail. The cause is still not identified. |
| 2026-10-22 | Three full runs (`cargo test -p taba-node --no-fail-fast`) failed with the same `waited 30 s` and one, without the new test in `messages.rs`, passed. It failed in `messages.rs` › `stopping_saves_memory_to_disk_and_the_next_start_resumes_it` (twice) and in `fifo.rs` › `a_restart_keeps_the_busy_groups_and_the_rows_that_deduplicate`; the `messages` binary alone passed 3 times in a row and the test alone, 3. The cause is still not identified (it is not a single test). |
| 2026-10-23 | `messages.rs` › `stopping_saves_memory_to_disk_and_the_next_start_resumes_it` failed with the same `waited 30 s for: the folders of the previous lives to be restored` in 2 of 6 full runs (`cargo test -p taba-node --no-fail-fast`, the `messages` binary taking 34 s instead of 2 s), while a Docker cluster with the test data was running on the same machine; the `messages` binary alone passed 5 times in a row. It appeared while the OpenAPI and port changes were being tested, but the symptom, the test and the wait are those of the 2026-10-22 entries, and nothing of the restoration of the disk was touched. The cause is still not identified. |
| 2026-11-10 | Reading of the code: a single attempt to delete the folder of a restored life, which a handle without delete sharing makes fail on Windows; the removal now tries again (Windows test). Not confirmed as the cause: no failing run was kept. |
| 2026-12-01 | The wait of `TestNode` for the folders of the previous lives now waits for the node's `taba.restore.lives_dropped` event and fails at once with its `outcome`: `kept` (with `sent`, `resolved`, `done`, `restoring`) or `failed` (a folder could not be deleted). The next failure says which path left the folders, without waiting 30 s. `messages.rs` lost its 25 ms polling loop: the start returns once the life is resolved. |
| 2026-12-01 | `the_folder_of_a_restored_life_is_deleted_even_if_a_file_in_it_is_held_for_a_moment` closed the handle after a fixed 250 ms on another thread: on a slow machine the handle could close before the first removal, and the test passed without exercising the retry. The removal now emits `taba.restore.life_removal_retry` before each new attempt, and the test closes the handle only when it arrives. 80 local runs of 8 processes at once (40 of the whole `restore_lives` file), all passed. |

## Lessons learned

What the issues above taught, so the next one is found faster (the checklist for an agent is in [AGENTS.md](../../AGENTS.md)):

- **A test that goes silent is not a slow test.** "Has been running for over 60 seconds" with **no log after some point**, not even a timeout that should have logged, means the runtime is stuck, not waiting. Look for a lock taken twice or a lock-order inversion, not for a timeout to raise.
- **A `std::sync::Mutex` is not reentrant, and a guard lives longer than it looks.** A temporary in the scrutinee of a `match`, `if let`, `while let` or `for` lives until the end of the whole block, `else` and arms included (in the 2024 edition an `if let` drops it before the `else`, but a `match` still does not). Take the value out in its own `let` statement and use it afterwards.
- **A test clock that moves everything at once compresses time.** One `advance` of the manual clock used to move the deadlines of the messages and the deadlines of the protocol together, so 8 s jumps every 300 ms expired registers whose commit was legitimately waiting for a 5 s call: the run broke I5 with no real stall ([KI-010](36f-known-issues.md#ki-010-a-register-that-checked-the-message-before-taking-it)). A deadline between nodes is measured on the monotonic clock (`Clock::elapsed`), and a test that only means "the wall clock moved" uses `jump`.
- **It shows only under load.** These races pass alone and in sequence. Reproduce with several processes of the test binary at once, and keep the logs only of the runs that hang.
- **On the `current_thread` runtime of `#[tokio::test]` a blocked lock freezes everything**, timers included, so the test never fails by itself: the code that calls the suspect function in a test runs it on its own thread and waits with `recv_timeout`, so the test fails instead of hanging.
- **Take the stack, do not guess.** `docker/hang-hunt.sh <test-file> [filter...]` does the whole hunt (load, detailed logs only there, stack of every thread of a hung process). `TABA_TEST_LOG` narrows the place; the stack of every thread (`gdb -p <pid>`, `thread apply all bt`) names the exact line. It is cheaper than another day of reading logs.
- **Search for the whole family.** The same mistake was in `accept`, and the same shape (a guard in a scrutinee) was in three more places; the lock-order inversion of 2026-10-18 is a cousin. After a fix, run `cargo clippy -- -W clippy::significant_drop_in_scrutinee` and the checks listed in [AGENTS.md](../../AGENTS.md).
- **A `waited 30 s` for a state that never arrives is a lost delivery, not a slow one.** Ask who was supposed to send it, to whom, and who was in the list of recipients at that instant. A `broadcast` (or a frame of the channel) reaches only the peers that exist **now**: a node that registers a few milliseconds later, and is still synchronizing, never gets it unless some other path (a `definition-apply` with `spread`, the heartbeat, the synchronization itself) covers it. A new way of delivering state to the cluster needs that second path, or a reason why it is not needed.
- **When the log has no line about the suspect path, add it, run again and take it out.** The failing run of the offer had no line about the offer. Temporary lines at each step (what was offered, to whom it was sent, what each node learned), marked with a word you can search (`HUNT`), and the same hunt, gave the order of the events in milliseconds; the lines were removed with `git checkout` before the fix. Keep the captured log (`target/`).
- **A test that fabricates the state of a node competes with the real node.** The heartbeat of a peer is its complete state and overwrites what the test injected; inject again until the effect is seen, or wait for the real state. A time margin of a few hundred milliseconds does not hold on a loaded runner: the hunt with all the tests of the binary at once finds it (a single test alone did not fail in 320 runs).
- **Look at which target failed before reading the server.** The count of the gateway was read in the node's code for a while; the failed job was the one of the emulators.
- **A client error is proved on the wire.** A capture in the server's network namespace says who closes and whether the response is well framed; then a wrapper of the client's connection and `httptrace` say why. A capture must start after the last restart of the container, or it sees an old namespace.
- **A window held open by a fixed delay is a guess about how long the other side takes.** Under load the other side took longer (KI-030), or a frame overtook a call (KI-031). Hold the call until the event the test is waiting for (`MemoryNetwork::hold_kind`), and the order stops depending on the machine.
- **A fix is not done without a test that fails without it** (here, one that fails by timeout and not by hanging) and without repeating the run that used to hang.
- **Look at what happened before theorizing about what could.** The pending item blamed an expired register for two years of reasoning; the dump of the failing message and a log line at each register showed that nothing had expired and that a check and a reservation were two steps. A report of a failure should say where the thing is now, on each node (`diagnosis` in `tests/chaos.rs`).
- **A retry that keeps failing is a state to inspect, not a timing to wait out.** The first note here proposed that `drain_topic` try again; the real cause would have stayed hidden. Keeping the cluster up after the failure and comparing the same message on every node (`memoryMessages`, the `excluded` table) found it in one run.

## Sources and evidence

- The tests cited and `tests/common/cluster.rs` (`NO_VOTE`, `FAST`, `WAIT`, `TABA_TEST_LOG`).
- `src/cluster/channel/mod.rs` (`accept`, `receive`, `sync_members`, `drop_all`, `allow_new_vote`), `src/cluster/backup/evict.rs`, `src/cluster/sync/mod.rs` and `tests/channel.rs` (UC-CAN-029).
- `src/cluster/replication/definitions.rs` (`offer`, `spread`, `relay`, `coordinate`), `src/cluster/service/mod.rs` (`recover_previous_life`, `finish_join`, `activate`) and `tests/cold_start.rs` (UC-RTN-058); the timeline of the lost offer is in the log kept from the hunt of 2026-10-26.
- The hang of 2026-10-26 was reproduced locally and in a Linux container; the stack, the logs and the run counts are the ones in the history table.
- The failures were seen in the repository's CI logs; the "found" dates come from the git history and the logs.
- KI-042: `.github/workflows/release.yml` (job `verify`) and `.github/workflows/codeql.yml`; the runs of `v0.3.26-rc.1` and of pull request #163.
- KI-038: `connectors/pulumi/scripts/generate.sh` (the download steps) and `connectors/pulumi/scripts/test.sh` (`sdks`); the log of the job on pull request #131.
