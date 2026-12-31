---
title: Implemented use cases
summary: The catalogue of Taba use cases that have at least one test citing them, by area, with the case, the level and the tests that prove it.
type: reference
status: stable
verified-on: 2026-12-31
sources: [crates/taba-node/tests, crates/taba-node/src, connectors/rust, connectors/csharp, connectors/terraform]
---

# Implemented use cases

> **Maintained by hand.** Each card carries the case, the level and the tests that cite it (the `/// UC: UC-XXX-NNN` lines of the code). Format of the codes and coverage rule: [26-use-cases.md](26-use-cases.md). The cases **without a test** are in [26b-planned-use-cases.md](26b-planned-use-cases.md). This file is the English rendering of `doc/pt-BR/26a-casos-de-uso-implementados.md`: codes, levels and test names (`file::function`) are the same; only the prose of each case is translated.

**Scoreboard (2026-10-15, commit 56121c9, plus 15 cases of the server work for the TUI):** **818** of **909** cases have at least one test (90.0%); **91** do not; **42** are retired (the code is not reused).

Level: **U** unit, **I** a real node, **C** simulated cluster, **K** connector. Each case is a block: the **code** in the heading; below, **Case** (the situation), **Then** (the expected result), **Level** and **Tests** (`file::function`, relative to `crates/taba-node`, or to the repository root for the connectors).

## Coverage by area

| Area | Subject | With test | Without test |
|---|---|---:|---:|
| `TOP` | Topics: create, list, read, change and remove | 46 | 3 |
| `MSG` | Publishing and the message body | 22 | 1 |
| `CNS` | Consumption (`GET`), long polling and `autoCreate` | 39 | 1 |
| `ACK` | Confirmation of consumption | 14 | 0 |
| `VIS` | Change of invisibility | 11 | 2 |
| `RET` | Expiration (`ttl`), delivery limit and dead-letter | 18 | 2 |
| `DST` | Distributor Topic | 17 | 1 |
| `VOL` | Volatile queue and managing node | 23 | 0 |
| `FIF` | FIFO queue | 54 | 0 |
| `GRP` | Message groups and fair delivery | 17 | 0 |
| `AUT` | Authentication and access tokens | 34 | 5 |
| `LIM` | Rate limit and client IP | 13 | 2 |
| `PAG` | Pagination | 8 | 1 |
| `CNV` | Common API conventions (format, headers, errors, status) | 14 | 3 |
| `CNT` | Connectors | 50 | 0 |
| `CLI` | `taba-cli`, the client command line | 58 | 0 |
| `ESC` | Write: register + commit, quorum, rollback, commit ceiling | 32 | 9 |
| `ANE` | Hash ring, blocks and roles | 8 | 4 |
| `DEF` | Topic and token definition replicated in the cluster | 26 | 8 |
| `ENT` | Delivery on the owner: ready list, `take`, long polling | 18 | 13 |
| `CAN` | Permanent channel between nodes and signal queues | 28 | 0 |
| `INV` | Invisibility on the owner and on the replicas | 26 | 6 |
| `ARM` | Storage: memory, overflow, SQLite, integrity | 24 | 5 |
| `ING` | Node join (bootstrap) | 33 | 4 |
| `FAL` | Failure detection, exclusion vote and exit by failure | 32 | 1 |
| `FRZ` | Freezing period | 14 | 1 |
| `CNC` | Concurrency between membership changes | 12 | 3 |
| `SIN` | Distributed synchronization of blocks | 31 | 1 |
| `STR` | NDJSON streams between nodes | 8 | 7 |
| `RTN` | Return of an excluded node and recovery of losses | 45 | 0 |
| `FWD` | Forwarding of client calls | 5 | 7 |
| `DRN` | Stop and drain mode | 19 | 2 |
| `DEV` | One-node profile (the former development mode) | 3 | 4 |
| `SEG` | Ports, mutual TLS and cluster certificates | 20 | 0 |
| `OPS` | Observability (OpenTelemetry), statistics, metrics and health | 44 | 7 |
| `CLR` | Contract of the cluster routes (DTOs and common rules) | 10 | 2 |
| `CFG` | Configuration and startup validations | 11 | 2 |
| `BKP` | Optional S3 backup | 46 | 0 |
| `CHS` | Chaos with a verified history | 5 | 0 |
| `BNC` | Local comparative benchmark (`bench/run.sh`) | 5 | 1 |
| `IAC` | Terraform, OpenTofu and Pulumi providers | 29 | 7 |
| `LOG` | Streams: partitioned log, offsets and consumer groups | 56 | 0 |
| `TRX` | Transactions | 24 | 0 |

## TOP: Topics: create, list, read, change and remove

### UC-TOP-001

**Case:** Create a queue (`type: queue`) with a valid name  
**Then:** `201`, `Location: /topics/{name}`, `Topic` body with a GUID v7 `id`, `createdAt`, `tags: {}`, `volatile: false`, `fifo: false` and `effective` with the cluster defaults.  
**Level:** I  
**Tests:**
  - `tests/topics.rs::creating_a_queue_returns_201_with_location_and_the_defaults`

---

### UC-TOP-002

**Case:** Create a distributor (`type: distributor`) with `prefixes`  
**Then:** `201`, and the `Topic` carries `prefixes` and does not carry the queue fields (`volatile`, `fifo`, `ttl`, `maxDeliveries`, `maxMessageBytes`, `effective`).  
**Level:** I  
**Tests:**
  - `tests/topics.rs::a_distributor_shows_prefixes_and_none_of_the_queue_fields`

---

### UC-TOP-003

**Case:** Create a volatile queue (`volatile: true`) without `idleTimeout`  
**Then:** the default of 600 s applies (`topics.volatile.idle-timeout.default`); with `idleTimeout` informed, the informed one applies.  
**Level:** I  
**Tests:**
  - `tests/topics.rs::volatile_fifo_and_own_limits_come_back_as_defined`

---

### UC-TOP-004

**Case:** Create a FIFO queue (`fifo: true`) with `replication.factor` of at least 2  
**Then:** `201` and `fifo: true` in the `Topic`.  
**Level:** I, C  
**Tests:**
  - `tests/topics.rs::volatile_fifo_and_own_limits_come_back_as_defined`

---

### UC-TOP-005

**Case:** Create a queue with its own `ttl`, `maxDeliveries` and `maxMessageBytes`  
**Then:** the `Topic` carries the defined values and `effective` the same; without them, the three are `null` and `effective` carries the defaults (14 days, 10, 5 MB).  
**Level:** I  
**Tests:**
  - `tests/topics.rs::volatile_fifo_and_own_limits_come_back_as_defined`

---

### UC-TOP-006

**Case:** Every queue created gets, together, the `{name}-dead-letter` queue, which appears in `GET /topics` with `deadLetter: true` and `source`.  
**Level:** I  
**Tests:**
  - `tests/topics.rs::every_queue_comes_with_a_read_only_dead_letter_in_the_listing`

---

### UC-TOP-007

**Case:** Create with valid tags (up to 20; key of 1 to 64 and value of 0 to 128 characters of `A-Za-z0-9_-.:`)  
**Then:** `201` and the tags come back in the `Topic`.  
**Level:** I  
**Tests:**
  - `src/engine/topics/tests.rs::tags_at_the_limits_are_accepted_and_come_back_in_the_topic`

---

### UC-TOP-008

**Case:** Create with invalid tags (more than 20; empty key or longer than 64; value longer than 128; character outside the set)  
**Then:** `400` `validation.failed`, with the field in `details`.  
**Level:** U, I  
**Tests:**
  - `src/core/validation/tests.rs::invalid_tags_fail_with_the_field_in_details`
  - `src/engine/topics/tests.rs::name_and_tags_are_validated_with_the_field_in_details`
  - `tests/topics.rs::invalid_names_and_tags_are_400_with_the_field_in_details`

---

### UC-TOP-009

**Case:** Name outside `^[A-Za-z0-9_-]{1,100}$` (empty, 101 characters, space, accent, `/`)  
**Then:** `400` `validation.invalid-name`.  
**Level:** U, I  
**Tests:**
  - `src/core/validation/tests.rs::topic_name_accepts_the_documented_charset_and_length`
  - `src/core/validation/tests.rs::topic_name_rejects_empty_long_and_foreign_characters`
  - `src/engine/topics/tests.rs::name_and_tags_are_validated_with_the_field_in_details`
  - `tests/topics.rs::invalid_names_and_tags_are_400_with_the_field_in_details`

---

### UC-TOP-010

**Case:** Name ending in `-dead-letter`  
**Then:** `400` `validation.reserved-name`.  
**Level:** U, I  
**Tests:**
  - `src/core/validation/tests.rs::topic_name_ending_in_the_dead_letter_suffix_is_reserved`
  - `src/engine/topics/tests.rs::name_and_tags_are_validated_with_the_field_in_details`
  - `tests/topics.rs::invalid_names_and_tags_are_400_with_the_field_in_details`

---

### UC-TOP-011

**Case:** The name is case-sensitive  
**Then:** `Pedidos` and `pedidos` coexist as distinct topics.  
**Level:** I  
**Tests:**
  - `tests/topics.rs::names_are_case_sensitive_duplicates_conflict_and_recreating_changes_the_id`

---

### UC-TOP-012

**Case:** Create with a name that already exists  
**Then:** `409` `topic.already-exists`.  
**Level:** I  
**Tests:**
  - `tests/topics.rs::names_are_case_sensitive_duplicates_conflict_and_recreating_changes_the_id`

---

### UC-TOP-013

**Case:** Field that does not apply to the type (`prefixes` on a queue, `fifo`, `volatile`, `ttl`, `maxDeliveries` or `maxMessageBytes` on a distributor)  
**Then:** `400` `validation.not-applicable`.  
**Level:** U, I  
**Tests:**
  - `src/engine/topics/tests.rs::fields_that_do_not_apply_to_the_type_are_refused`
  - `tests/topics.rs::fields_out_of_place_or_out_of_range_are_400`

---

### UC-TOP-014

**Case:** `idleTimeout` outside 60 to 604800, `ttl` outside 60 to 31536000 or `maxDeliveries` outside 1 to 1000  
**Then:** `400` `validation.out-of-range`. The exact limits (59 and 60, 604800 and 604801 etc.) are accepted and refused as defined.  
**Level:** U, I  
**Tests:**
  - `src/core/validation/tests.rs::ranges_are_inclusive_at_both_ends`
  - `src/engine/topics/tests.rs::idle_timeout_ttl_and_max_deliveries_have_exact_limits`
  - `tests/topics.rs::fields_out_of_place_or_out_of_range_are_400`

---

### UC-TOP-015

**Case:** `maxMessageBytes` above `message.hard-limit`  
**Then:** `400` `validation.max-bytes-above-hard-limit`. Above the general one (5 MB) and within the hard limit: accepted.  
**Level:** U, I  
**Tests:**
  - `src/engine/topics/tests.rs::max_message_bytes_may_exceed_the_default_but_not_the_hard_limit`
  - `tests/topics.rs::max_message_bytes_can_pass_the_default_but_not_the_hard_limit`

---

### UC-TOP-016

**Case:** Distributor with more than 20 prefixes, an empty prefix, one longer than 100 characters or with a character outside `A-Za-z0-9_-`  
**Then:** `400`.  
**Level:** U, I  
**Tests:**
  - `src/core/validation/tests.rs::distributor_prefixes_follow_the_documented_limits`
  - `src/engine/topics/tests.rs::distributor_prefixes_are_validated`
  - `tests/topics.rs::distributor_prefixes_follow_the_limits`

---

### UC-TOP-017

**Case:** Distributor with an empty `prefixes` is accepted  
**Then:** does not copy the publication to anyone.  
**Level:** I  
**Tests:**
  - `tests/topics.rs::a_distributor_shows_prefixes_and_none_of_the_queue_fields`

---

### UC-TOP-018

**Case:** Body with an unknown field  
**Then:** `400` `validation.unknown-field`. Without `name` or without `type`: `400` `validation.required`, with the field in `details`.  
**Level:** U, I  
**Tests:**
  - `tests/topics.rs::unknown_and_missing_fields_are_400_naming_the_field`

---

### UC-TOP-020

**Case:** Recreating a topic with the same name (after removing it) generates a different `id`.  
**Level:** I  
**Tests:**
  - `tests/topics.rs::names_are_case_sensitive_duplicates_conflict_and_recreating_changes_the_id`

---

### UC-TOP-021

**Case:** List without topics  
**Then:** `200` with `items: []` and no `nextCursor`.  
**Level:** I  
**Tests:**
  - `tests/topics.rs::listing_without_topics_is_an_empty_page`

---

### UC-TOP-022

**Case:** The listing comes ordered by name by default and includes the dead-letter queues.  
**Level:** I  
**Tests:**
  - `tests/topics.rs::every_queue_comes_with_a_read_only_dead_letter_in_the_listing`

---

### UC-TOP-023

**Case:** `sort` by `name`, `id`, `createdAt` and each with `-` (descending); unknown `sort`  
**Then:** `400` `validation.failed`.  
**Level:** I  
**Tests:**
  - `tests/topics.rs::listing_sorts_and_filters`

---

### UC-TOP-024

**Case:** The `name` filter returns the topics whose name **contains** the text, case-sensitive.  
**Level:** I  
**Tests:**
  - `tests/topics.rs::listing_sorts_and_filters`

---

### UC-TOP-026

**Case:** `GET /topics/{topic}` returns the definition; nonexistent topic  
**Then:** `404` `topic.not-found`.  
**Level:** I  
**Tests:**
  - `tests/topics.rs::reading_a_topic_returns_it_and_an_unknown_one_is_404`

---

### UC-TOP-027

**Case:** `GET` of the dead-letter returns `deadLetter: true`, `source` and the values of the source queue, read-only.  
**Level:** I  
**Tests:**
  - `tests/topics.rs::every_queue_comes_with_a_read_only_dead_letter_in_the_listing`

---

### UC-TOP-028

**Case:** Partial `PATCH`  
**Then:** only the fields sent change. `tags`, when sent, **replaces the whole map**.  
**Level:** I  
**Tests:**
  - `tests/topics.rs::patch_is_partial_tags_replace_and_null_goes_back_to_the_default`

---

### UC-TOP-029

**Case:** `null` in `ttl`, `maxDeliveries` or `maxMessageBytes` goes back to the cluster default (`effective` follows the default).  
**Level:** I  
**Tests:**
  - `tests/topics.rs::patch_is_partial_tags_replace_and_null_goes_back_to_the_default`

---

### UC-TOP-030

**Case:** A new `ttl` also applies to messages already stored, from the next sweep.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::a_new_ttl_applies_to_messages_already_stored`
  - `tests/messages.rs::a_shorter_ttl_expires_what_is_already_stored_even_in_flight`

---

### UC-TOP-031

**Case:** A new `maxMessageBytes` only applies to the following publications; messages already accepted are not rejected.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::size_counts_bytes_against_the_topic_limit_or_the_general_one`
  - `tests/messages.rs::the_size_limit_counts_bytes_and_a_topic_may_exceed_the_general_one`

---

### UC-TOP-032

**Case:** `PATCH` of `prefixes` on a distributor applies from the commit and only to later publications.  
**Level:** I  
**Tests:**
  - `tests/topics.rs::patching_distributor_prefixes_replaces_them`

---

### UC-TOP-034

**Case:** `PATCH` with an immutable field (`name`, `id`, `type`, `volatile`, `fifo`), **even with the current value**  
**Then:** `400` `validation.immutable-field`.  
**Level:** U, I  
**Tests:**
  - `src/engine/topics/tests.rs::patch_refuses_immutable_fields_even_with_the_current_value`
  - `tests/topics.rs::patch_refuses_immutable_misplaced_and_dead_letter_changes`

---

### UC-TOP-035

**Case:** `PATCH` with a field that does not apply to the type (`ttl` on a distributor)  
**Then:** `400` `validation.not-applicable`. Out of range or above the hard limit: `400`.  
**Level:** U, I  
**Tests:**
  - `src/engine/topics/tests.rs::patch_validates_applicability_and_ranges`
  - `tests/topics.rs::patch_refuses_immutable_misplaced_and_dead_letter_changes`

---

### UC-TOP-036

**Case:** `PATCH` on the dead-letter  
**Then:** `409` `topic.read-only`.  
**Level:** I  
**Tests:**
  - `tests/topics.rs::patch_refuses_immutable_misplaced_and_dead_letter_changes`

---

### UC-TOP-037

**Case:** `PATCH` on a nonexistent topic  
**Then:** `404` `topic.not-found`.  
**Level:** I  
**Tests:**
  - `tests/topics.rs::reading_a_topic_returns_it_and_an_unknown_one_is_404`

---

### UC-TOP-038

**Case:** Remove an empty topic  
**Then:** `204`; a later `GET` answers `404`.  
**Level:** I  
**Tests:**
  - `tests/topics.rs::delete_removes_the_topic_and_its_dead_letter`

---

### UC-TOP-039

**Case:** Remove a queue with ready messages, invisible ones (in processing) and without ack  
**Then:** `204`, always, with no check. All the messages disappear (memory, disk and metadata).  
**Level:** I, C  
**Tests:**
  - `src/engine/messages/tests.rs::deleting_a_queue_drops_its_messages_and_those_of_its_dead_letter`
  - `src/engine/messages/tests.rs::removing_a_topic_removes_its_folder_with_database_and_bodies`
  - `tests/messages.rs::deleting_a_queue_drops_its_ready_and_in_flight_messages`

---

### UC-TOP-040

**Case:** Removing a queue also removes its dead-letter, with its messages.  
**Level:** I  
**Tests:**
  - `tests/topics.rs::delete_removes_the_topic_and_its_dead_letter`

---

### UC-TOP-041

**Case:** `DELETE` on the dead-letter  
**Then:** `409` `topic.read-only`.  
**Level:** I  
**Tests:**
  - `tests/topics.rs::delete_removes_the_topic_and_its_dead_letter`

---

### UC-TOP-042

**Case:** `DELETE` of a nonexistent topic  
**Then:** `404` `topic.not-found` (including on the repetition after a `503` `cluster.commit-timeout`, which the client treats as success).  
**Level:** I, C  
**Tests:**
  - `tests/topics.rs::delete_removes_the_topic_and_its_dead_letter`

---

### UC-TOP-043

**Case:** Remove a distributor  
**Then:** `204`; the queues it copied to are not affected.  
**Level:** I  
**Tests:**
  - `tests/topics.rs::delete_removes_the_topic_and_its_dead_letter`

---

### UC-TOP-044

**Case:** Prune on one node: `Messages::prune` empties the queue (visible and invisible messages, owned or replica, in memory or on disk)  
**Then:** It returns how many messages the node **owned**; the topic stays; a message published afterwards is delivered normally.  
**Level:** U  
**Tests:**
  - `src/engine/messages/tests/prune.rs::pruning_removes_the_visible_and_the_invisible_messages_and_counts_them`

---

### UC-TOP-045

**Case:** The same `pruneId` arrives again at a node  
**Then:** It answers the first count and removes nothing new (a message published after the first prune stays); a new `pruneId` prunes again.  
**Level:** U  
**Tests:**
  - `src/engine/messages/tests/prune.rs::a_repeated_prune_id_answers_the_same_and_removes_nothing_new`

---

### UC-TOP-046

**Case:** Prune of a topic that does not exist, or of a distributor  
**Then:** `404 topic.not-found`; `409 topic.wrong-type`.  
**Level:** U  
**Tests:**
  - `src/engine/messages/tests/prune.rs::pruning_an_unknown_topic_is_404_and_a_distributor_is_a_wrong_type`

---

### UC-TOP-047

**Case:** `DELETE /topics/{topic}/messages` on a cluster with messages visible and invisible, received by any node  
**Then:** `200` `{pruneId, removed, nodes}`: every node was emptied (nothing is delivered from any), `removed` counts each message once and not once per copy, the receiver prunes itself without the network, and the queue still publishes and delivers.  
**Level:** C  
**Tests:**
  - `tests/nodes_api.rs::pruning_empties_the_queue_on_every_node_and_the_queue_keeps_working`

---

### UC-TOP-048

**Case:** Prune with a token without `manage`, or of a topic that does not exist  
**Then:** `403 auth.forbidden` (with `required: "manage"`); `404 topic.not-found`; with `manage` on the topic, `200`.  
**Level:** I  
**Tests:**
  - `tests/nodes_api.rs::pruning_an_unknown_topic_is_404_and_needs_the_manage_permission`

---

### UC-TOP-049

**Case:** A prune while a node does not answer  
**Then:** `503 cluster.prune-incomplete` naming that node (in the message and in `details`); the other nodes were emptied; repeating the call after the node returns empties it and answers `200`.  
**Level:** C  
**Tests:**
  - `tests/nodes_api.rs::a_prune_that_fails_on_a_node_names_it_and_repeating_it_is_safe`

---

### UC-TOP-050

**Case:** `PUT /topics/{topic}` of a topic that does not exist, then the same `PUT` again  
**Then:** `201` with `Location` and the topic; the second answers `200` with the same topic (same `id`, `createdAt` and version: nothing changed, nothing replicated). The body is validated like the `POST` (name from the path; the dead-letter name is `400 validation.reserved-name`).  
**Level:** U, I  
**Tests:**
  - `src/engine/topics/tests.rs::put_creates_and_an_equal_put_changes_nothing_and_keeps_the_id`
  - `src/engine/topics/tests.rs::put_validates_like_create_and_refuses_the_dead_letter_name`
  - `tests/topics.rs::put_creates_with_201_changes_with_200_and_an_equal_put_keeps_the_version`

---

### UC-TOP-051

**Case:** `PUT` of an existing topic with other mutable fields, leaving some out  
**Then:** `200`: the topic is as declared, what was left out goes back to the default (`ttl`, `maxDeliveries`, `maxMessageBytes` to `null`, `tags` to `{}`), `id` and `createdAt` stay (D215). A distributor's prefixes are replaced.  
**Level:** U, I  
**Tests:**
  - `src/engine/topics/tests.rs::put_replaces_the_mutable_fields_and_what_is_absent_goes_back_to_the_default`
  - `tests/topics.rs::put_creates_with_201_changes_with_200_and_an_equal_put_keeps_the_version`

---

### UC-TOP-052

**Case:** `PUT` with another `type`, `fifo` or `volatile`, without `recreate`; `name` in the body; `type` missing; `recreate` with another value  
**Then:** `409 topic.immutable-mismatch` with each field that differs in `details` (only `type` when the type differs) and nothing changes; `400 validation.unknown-field`; `400`; `400 validation.failed` on `query.recreate`.  
**Level:** U, I  
**Tests:**
  - `src/engine/topics/tests.rs::put_with_another_type_fifo_or_volatile_is_refused_naming_each_field`
  - `tests/topics.rs::put_refuses_another_type_fifo_or_volatile_and_bad_bodies`

---

### UC-TOP-053

**Case:** `PUT ?recreate=always` with another `type`, `fifo` or `volatile`  
**Then:** `201` with `Taba-Topic-Recreated: true` and `Location`: the topic was removed (with its messages and dead-letter) and created again with a new `id`, on every node. Without an immutable difference, `recreate` changes nothing. The owner refuses with `409 cluster.conflict` (`Retry-After: 1`) when the topic changed between the count and the decision.  
**Level:** U, I, C  
**Tests:**
  - `src/engine/topics/tests.rs::put_with_recreate_always_gives_a_new_id_with_the_new_shape`
  - `src/engine/topics/tests.rs::the_owner_refuses_a_recreation_of_a_topic_that_changed_in_the_meantime`
  - `src/engine/topics/tests.rs::needs_recreate_names_the_current_id_only_when_an_immutable_field_differs`
  - `tests/topics.rs::put_with_recreate_always_drops_the_messages_and_gives_a_new_id`
  - `tests/definitions.rs::a_recreation_reaches_every_node_and_drops_the_messages_everywhere`

---

### UC-TOP-054

**Case:** `PUT ?recreate=if-empty` with another immutable field, on a queue with messages (visible or in flight) or empty  
**Then:** With messages: `409 topic.not-empty` (`details` on `messages`) and nothing changes; empty: recreated as with `always`. The node that receives the call counts on every node and the owner only recreates the `id` that was counted.  
**Level:** U, I, C  
**Tests:**
  - `src/engine/topics/tests.rs::the_owner_refuses_a_recreation_of_a_topic_that_changed_in_the_meantime`
  - `src/engine/topics/tests.rs::needs_recreate_names_the_current_id_only_when_an_immutable_field_differs`
  - `tests/topics.rs::put_with_recreate_if_empty_refuses_while_there_are_messages`
  - `tests/definitions.rs::if_empty_counts_the_messages_of_every_node_and_a_silent_node_is_503`

---

### UC-TOP-055

**Case:** `DELETE /topics/{topic}?ifEmpty=true` on a queue with messages, on an empty one and on a distributor  
**Then:** With messages: `409 topic.not-empty`, the queue stays; empty or a distributor: `204`; `ifEmpty=false` is the plain `DELETE`; another value is `400 validation.failed`.  
**Level:** I, C  
**Tests:**
  - `tests/topics.rs::delete_if_empty_refuses_a_queue_with_messages`
  - `tests/definitions.rs::if_empty_counts_the_messages_of_every_node_and_a_silent_node_is_503`

---

### UC-TOP-056

**Case:** `PUT` with a `create` token, with a `manage` token and outside the token's prefixes  
**Then:** `create` alone: `403 auth.forbidden` with `required: "manage"`; `manage` (which includes `create`): `201` and `200`; another prefix: `403 auth.out-of-scope`.  
**Level:** I  
**Tests:**
  - `tests/auth.rs::put_needs_manage_on_the_topic_and_create_alone_is_refused`

---

### UC-TOP-057

**Case:** Two `PUT`s at the same time on different nodes: creating the same name, or changing a topic with different bodies  
**Then:** The owner decides one at a time: one topic is created (one `201`, one `200`, same `id`); with different bodies, every node ends on one of the two bodies, never a mix.  
**Level:** C  
**Tests:**
  - `tests/definitions.rs::two_puts_creating_the_same_name_at_once_create_one_topic`
  - `tests/definitions.rs::two_puts_changing_a_topic_at_once_leave_the_same_state_on_every_node`

---

### UC-TOP-058

**Case:** `PUT` on a cluster: received by a node that is not the owner, with a node that does not answer or with the owner unreachable  
**Then:** The recreation reaches every node and no node delivers the old messages; `if-empty` counts the messages held by any node; a node that does not answer the count gives `503` and the `ifEmpty` `DELETE` too, with nothing changed; the owner unreachable gives `503 cluster.quorum-unavailable` and nothing applied.  
**Level:** C  
**Tests:**
  - `tests/definitions.rs::a_recreation_reaches_every_node_and_drops_the_messages_everywhere`
  - `tests/definitions.rs::if_empty_counts_the_messages_of_every_node_and_a_silent_node_is_503`
  - `tests/definitions.rs::a_put_whose_owner_is_unreachable_fails_with_503`

---

### UC-TOP-059

**Case:** A topic named like a reserved Windows device (`con`, `nul`, `com1`...)  
**Then:** on Windows the folder gets the mark `~_` and the topic writes and reads like any other; on the other systems the folder does not change (D80)  
**Level:** U  
**Tests:**
  - `src/storage/messages/tests.rs::a_topic_named_like_a_reserved_windows_device_has_a_folder`

---


## MSG: Publishing and the message body

### UC-MSG-001

**Case:** Publish valid JSON, without `Content-Type`  
**Then:** `201`, `PublishResponse` with a GUID v7 `id`, and the message is left with `contentType: application/json`.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::publishing_returns_increasing_guid_v7_ids`
  - `tests/messages.rs::publishing_json_without_content_type_and_consuming_it_back`
  - `tests/messages.rs::the_json_body_comes_back_exactly_as_it_was_sent`

---

### UC-MSG-002

**Case:** Publish text (`text/plain; charset=utf-8`)  
**Then:** `201`, and the `contentType` keeps the `charset` parameter.  
**Level:** I  
**Tests:**
  - `tests/messages.rs::a_mixed_batch_keeps_each_content_type_and_the_exact_bytes`

---

### UC-MSG-003

**Case:** Publish binary (`image/png`)  
**Then:** `201`, and the bytes are stored exactly as they came, without reserializing or encoding.  
**Level:** I  
**Tests:**
  - `tests/messages.rs::a_mixed_batch_keeps_each_content_type_and_the_exact_bytes`

---

### UC-MSG-004

**Case:** `Content-Type` that is not a valid media type, or longer than 255 characters  
**Then:** `400` `validation.invalid-content-type`.  
**Level:** U, I  
**Tests:**
  - `src/core/content/tests.rs::rejects_what_is_not_a_media_type`
  - `src/engine/messages/tests.rs::publishing_validates_content_type_and_body`
  - `tests/messages.rs::invalid_content_type_and_invalid_bodies_are_400`

---

### UC-MSG-005

**Case:** `application/json` (or `*/*+json`) body that is not valid JSON  
**Then:** `400` `validation.invalid-body`.  
**Level:** U, I  
**Tests:**
  - `src/core/content/tests.rs::only_json_and_utf8_text_are_validated`
  - `src/engine/messages/tests.rs::publishing_validates_content_type_and_body`
  - `tests/messages.rs::invalid_content_type_and_invalid_bodies_are_400`

---

### UC-MSG-006

**Case:** `text/*` body that is not valid UTF-8  
**Then:** `400` `validation.invalid-body`.  
**Level:** U, I  
**Tests:**
  - `src/core/content/tests.rs::only_json_and_utf8_text_are_validated`
  - `src/engine/messages/tests.rs::publishing_validates_content_type_and_body`
  - `tests/messages.rs::invalid_content_type_and_invalid_bodies_are_400`

---

### UC-MSG-007

**Case:** A body of any other type is not validated (arbitrary bytes are accepted).  
**Level:** I  
**Tests:**
  - `src/core/content/tests.rs::only_json_and_utf8_text_are_validated`
  - `tests/messages.rs::a_mixed_batch_keeps_each_content_type_and_the_exact_bytes`

---

### UC-MSG-008

**Case:** The size counts the **bytes sent** (not the base64). A body of exactly `maxMessageBytes` is accepted; one byte more  
**Then:** `413` `message.too-large`.  
**Level:** U, I  
**Tests:**
  - `src/engine/messages/tests.rs::size_counts_bytes_against_the_topic_limit_or_the_general_one`
  - `tests/messages.rs::the_size_limit_counts_bytes_and_a_topic_may_exceed_the_general_one`

---

### UC-MSG-009

**Case:** Without `maxMessageBytes` on the topic, `message.max-bytes` (5 MB) applies; a topic with a `maxMessageBytes` larger than the general one accepts larger messages, up to the hard limit.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::size_counts_bytes_against_the_topic_limit_or_the_general_one`
  - `tests/messages.rs::the_size_limit_counts_bytes_and_a_topic_may_exceed_the_general_one`

---

### UC-MSG-010

**Case:** Publish to a nonexistent topic  
**Then:** `404` `topic.not-found`.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::unknown_topics_are_404`
  - `tests/messages.rs::unknown_topics_are_404_and_a_distributor_is_not_consumed`

---

### UC-MSG-011

**Case:** Valid `groupId` (1 to 128 characters of `A-Za-z0-9_-.:`) on an ordinary queue  
**Then:** accepted and returned on the `GET`. Invalid (empty, more than 128, character outside the set): `400`.  
**Level:** U, I  
**Tests:**
  - `src/core/validation/tests.rs::message_keys_accept_1_to_128_chars_of_the_tag_set`
  - `src/engine/messages/tests.rs::group_id_is_validated_and_deduplication_is_fifo_only`
  - `tests/messages.rs::group_and_deduplication_ids_are_validated`

---

### UC-MSG-012

**Case:** `deduplicationId` on a queue that is not FIFO  
**Then:** `400` `validation.not-applicable`.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::group_id_is_validated_and_deduplication_is_fifo_only`
  - `tests/messages.rs::group_and_deduplication_ids_are_validated`

---

### UC-MSG-013

**Case:** The `id` is generated by the coordinator node before the register, is a lowercase GUID v7 and sortable by time  
**Then:** two sequential publications have an increasing `id`.  
**Level:** U, I  
**Tests:**
  - `src/core/id/tests.rs::generator_is_strictly_increasing_even_within_the_same_millisecond`
  - `src/engine/messages/tests.rs::publishing_returns_increasing_guid_v7_ids`

---

### UC-MSG-014

**Case:** The response only goes out after the commit is confirmed on the quorum (the message is already deliverable at the instant the client receives the `id`).  
**Level:** C  
**Tests:**
  - `tests/replication.rs::the_answer_comes_only_after_the_quorum_committed_whichever_node_took_the_call`

---

### UC-MSG-015

**Case:** Publishing through any node of the cluster works  
**Then:** the node that receives is the coordinator, and the message ends up on the nodes responsible for the block.  
**Level:** C  
**Tests:**
  - `tests/replication.rs::the_answer_comes_only_after_the_quorum_committed_whichever_node_took_the_call`

---

### UC-MSG-016

**Case:** Without a quorum  
**Then:** `503` `cluster.quorum-unavailable` with `Retry-After`, and the message was **not** accepted (no `GET` sees it).  
**Level:** C  
**Tests:**
  - `tests/replication.rs::with_a_node_down_only_the_publications_it_owns_fail_and_the_replica_catches_up`

---

### UC-MSG-018

**Case:** `PublishResponse` on an ordinary queue does not carry `duplicate`; the field only exists on the FIFO queue.  
**Level:** I  
**Tests:**
  - `tests/messages.rs::publishing_json_without_content_type_and_consuming_it_back`

---

### UC-MSG-019

**Case:** Publish with `X-Request-Id`  
**Then:** the response returns the same value.  
**Level:** I  
**Tests:**
  - `tests/messages.rs::publishing_json_without_content_type_and_consuming_it_back`

---

### UC-MSG-020

**Case:** The published message preserves the `groupId` and the `contentType` throughout the whole cycle (publishing, delivery, redelivery and dead-letter).  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::each_message_keeps_its_content_type_and_group_in_a_mixed_batch`
  - `tests/messages.rs::a_mixed_batch_keeps_each_content_type_and_the_exact_bytes`

---


### UC-MSG-021

**Case:** Publish many messages in one request (`POST /topics/{topic}/messages/batch`), one of them invalid  
**Then:** `200` with one result per item in order: `201` and the `id` of each message published, the error (`400 validation.invalid-body`, `validation.invalid-content-type`) only in the bad items, which create nothing; the messages are consumed as if published one by one  
**Level:** I  
**Tests:**
  - `tests/messages_batch.rs::a_batch_publishes_one_message_per_item_and_a_bad_item_fails_alone`

---


### UC-MSG-022

**Case:** The body of an item of a batch comes in the form the `GET` delivers it: JSON, a string for `text/*`, base64 with `bodyEncoding`  
**Then:** the JSON is kept byte by byte; the text and the base64 become their bytes; a binary type without base64, a string that is not base64 or another `bodyEncoding` is `400 validation.invalid-body` in that item  
**Level:** U and I  
**Tests:**
  - `src/core/content/tests.rs::a_body_of_a_batch_comes_in_the_form_the_get_delivers`
  - `tests/messages_batch.rs::a_batch_publishes_one_message_per_item_and_a_bad_item_fails_alone`

---


### UC-MSG-023

**Case:** A batch with no items, with more than `api.batch.max-messages`, above `api.batch.max-bytes`, with an unknown or missing field, not JSON or to a topic that does not exist; an item above `maxMessageBytes`  
**Then:** the whole request is refused before any item (`400 validation.out-of-range`, `413 message.too-large`, `400 validation.unknown-field`, `400 validation.required`, `415 media.unsupported`, `404 topic.not-found`); the large item alone is `413 message.too-large` and the others are published  
**Level:** I  
**Tests:**
  - `tests/messages_batch.rs::a_batch_outside_the_limits_is_refused_whole_and_a_large_item_fails_alone`

---

### UC-MSG-024

**Case:** A node that is the only responsible node of its messages (`replication.factor=1`, `write.quorum=1`) publishes, delivers, acks and changes the invisibility, in batches and in single calls; a stale receipt among the acks of a batch; another operation already pending on a message  
**Then:** each operation is applied straight to the engine, with no register nor commit to itself (`taba.write.received` stays at zero, `taba.write.coordinated` counts every one), and the answers are the same as through the two phases: the batch is delivered whole, once and in order, the stale receipt alone is `409 message.stale-receipt`, visibility `0` delivers the message again with `deliveryCount` 2; the message held by the node alone refuses another register (`409 cluster.conflict`) until it is released, and a pending operation refuses the hold ([D191](30-decisions.md))  
**Level:** U, C  
**Tests:**
  - `tests/single_node.rs::alone_the_batches_publish_deliver_and_ack_without_the_two_phases`
  - `tests/single_node.rs::alone_the_single_calls_and_the_visibility_take_the_same_path`
  - `src/cluster/replication/replica/tests.rs::the_hold_of_the_node_alone_excludes_a_pending_operation_on_the_same_message`

---

### UC-MSG-025

**Case:** A message is published with `delaySeconds` (a plain queue, one node): other messages, one with `delaySeconds` 0, a delayed message that is acked before its first delivery, and a delay longer than the queue's `ttl`  
**Then:** the delayed message is not delivered until the delay passes, and the others are; at the deadline it is delivered with `deliveryCount` 1 (the delay is not a delivery); `0` or no field is ready at once; an ack with a made-up receipt before the first delivery is `409 message.stale-receipt` and changes nothing; a message delayed past its `ttl` expires without being delivered ([D200](30-decisions.md))  
**Level:** U  
**Tests:**
  - `src/engine/messages/tests.rs::a_delayed_message_is_invisible_until_the_delay_passes_and_then_is_a_first_delivery`
  - `src/engine/messages/tests.rs::a_delay_of_zero_or_none_is_ready_at_once_and_a_delayed_message_cannot_be_acked_before_delivery`
  - `src/engine/messages/tests.rs::a_message_delayed_longer_than_the_ttl_expires_without_being_delivered`

---

### UC-MSG-026

**Case:** `delaySeconds` on a FIFO queue, above `delivery.visibility-timeout.max`, negative or not a number, on a distributor with a plain and a FIFO queue, and in an item of a batch  
**Then:** a FIFO queue refuses it (`400 validation.not-applicable`), also through another node; a value above the ceiling is `400 validation.out-of-range` and the ceiling itself is accepted; a negative value is `400 validation.out-of-range` and text is `400 validation.failed`; on a distributor every copy is delayed and the copy to the FIFO queue fails alone; an item of the batch with a delay is published and delayed, the others are not, and an item of the wrong type refuses the request  
**Level:** U, C  
**Tests:**
  - `src/engine/messages/tests.rs::delay_seconds_is_refused_on_a_fifo_queue_and_above_the_visibility_ceiling`
  - `src/engine/messages/tests.rs::a_delayed_publication_to_a_distributor_delays_every_copy_and_a_fifo_copy_fails_alone`
  - `tests/replication.rs::delay_seconds_is_checked_on_the_api_before_anything_is_stored`

---

### UC-MSG-027

**Case:** A message is published with `delaySeconds=60` through one node of a three-node cluster, and consumed through each node before and after the delay  
**Then:** every responsible node stores the same `invisibleUntil` (the publication plus 60 s) with `deliveryCount` 0; no node delivers it before the deadline, even with long polling; after the deadline it is delivered with `deliveryCount` 1 ([D200](30-decisions.md))  
**Level:** C  
**Tests:**
  - `tests/replication.rs::a_delayed_message_is_invisible_on_every_copy_until_the_delay_passes`

---

### UC-MSG-028

**Case:** A node that is the only responsible node of its messages (`replication.factor=1`) receives a delayed publication in a single call and another in a batch, next to a batch item without delay  
**Then:** the engine applies them straight (no two phases) and keeps the deadline: only the item without delay is delivered; 29 s later still nothing; at 30 s both delayed messages are delivered ([D200](30-decisions.md), [D191](30-decisions.md))  
**Level:** C  
**Tests:**
  - `tests/single_node.rs::alone_a_delayed_publication_in_a_batch_and_in_a_single_call_waits_for_the_deadline`

---

### UC-MSG-029

**Case:** A consumer sends delivered messages to the queue's dead-letter now (`POST /topics/{topic}/messages/dead-letter`, the `reject` without requeue of AMQP), each with its `receiptToken`  
**Then:** each moves atomically, by the same path as `maxDeliveries`, with `deadLetterReason` `rejected` (or `max-deliveries` when asked); a stale receipt fails alone; an unknown `reason` is `400`; in a cluster any node accepts the call and forwards each item to the owner of the message ([12](12-delivery.md#dead-letter-on-request))  
**Level:** I, C  
**Tests:**
  - `tests/routing.rs::a_delivered_message_goes_to_the_dead_letter_on_request_with_its_reason`
  - `tests/routing.rs::the_dead_letter_route_reaches_the_owner_from_any_node`

---




## CNS: Consumption (`GET`), long polling and `autoCreate`

### UC-CNS-001

**Case:** `GET` on a queue with messages  
**Then:** `200`, `messages` with `id`, `body`, `contentType`, `receiptToken`, `deliveryCount: 1`, `publishedAt` and `invisibleUntil`.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::consuming_delivers_the_message_with_its_metadata`
  - `tests/messages.rs::publishing_json_without_content_type_and_consuming_it_back`

---

### UC-CNS-002

**Case:** `GET` without ready messages  
**Then:** `200` with `messages: []`, **never** `204`.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::consuming_delivers_the_message_with_its_metadata`
  - `tests/messages.rs::a_delivered_message_is_invisible_and_returns_with_a_new_receipt_after_the_timeout`

---

### UC-CNS-003

**Case:** `maxMessages` not informed is 10 (`delivery.max-messages.default`); informed, returns up to that number; outside 1 to `delivery.max-messages.max`  
**Then:** `400` `validation.out-of-range`.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::max_messages_defaults_to_10_and_must_be_in_range`
  - `tests/messages.rs::consume_parameters_are_checked`

---

### UC-CNS-004

**Case:** The `GET` returns what is ready, without waiting to fill `maxMessages` (with `waitTime` 0).  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::max_messages_defaults_to_10_and_must_be_in_range`
  - `src/engine/messages/tests.rs::consuming_returns_what_is_ready_without_waiting_to_fill_the_batch`
  - `tests/messages.rs::a_delivered_message_is_invisible_and_returns_with_a_new_receipt_after_the_timeout`

---

### UC-CNS-005

**Case:** `visibilityTimeout` not informed is 120 s; informed, the informed one applies; outside 0 to `delivery.visibility-timeout.max`  
**Then:** `400`. The returned `invisibleUntil` is `now + visibilityTimeout`.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::a_delivered_message_is_invisible_until_the_timeout_and_then_comes_back`
  - `src/engine/messages/tests.rs::visibility_timeout_zero_makes_the_message_deliverable_again_at_once`
  - `tests/messages.rs::consume_parameters_are_checked`

---

### UC-CNS-006

**Case:** A delivered message stays invisible  
**Then:** a second `GET` within the deadline does not return it.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::a_delivered_message_is_invisible_until_the_timeout_and_then_comes_back`
  - `tests/messages.rs::a_delivered_message_is_invisible_and_returns_with_a_new_receipt_after_the_timeout`

---

### UC-CNS-007

**Case:** Without an ack until the end of the deadline, the message is delivered again, with `deliveryCount` incremented and a **new** `receiptToken` (the previous one is no longer accepted).  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::a_delivered_message_is_invisible_until_the_timeout_and_then_comes_back`
  - `tests/messages.rs::a_delivered_message_is_invisible_and_returns_with_a_new_receipt_after_the_timeout`

---

### UC-CNS-008

**Case:** A JSON body comes out as **native JSON** (object, list, text, number, boolean, `null`), exactly as it was sent, without `bodyEncoding`.  
**Level:** I  
**Tests:**
  - `src/core/content/tests.rs::renders_json_text_and_base64`
  - `src/engine/messages/tests.rs::each_message_keeps_its_content_type_and_group_in_a_mixed_batch`
  - `tests/messages.rs::publishing_json_without_content_type_and_consuming_it_back`
  - `tests/messages.rs::the_json_body_comes_back_exactly_as_it_was_sent`

---

### UC-CNS-009

**Case:** A `text/*` body in UTF-8 (or without `charset`) comes out as a **string**, without `bodyEncoding`.  
**Level:** I  
**Tests:**
  - `src/core/content/tests.rs::renders_json_text_and_base64`
  - `src/engine/messages/tests.rs::each_message_keeps_its_content_type_and_group_in_a_mixed_batch`
  - `tests/messages.rs::a_mixed_batch_keeps_each_content_type_and_the_exact_bytes`

---

### UC-CNS-010

**Case:** A body of any other type, and `text/*` with another `charset`, comes out in **base64**, with `bodyEncoding: "base64"`.  
**Level:** I  
**Tests:**
  - `src/core/content/tests.rs::renders_json_text_and_base64`
  - `src/engine/messages/tests.rs::each_message_keeps_its_content_type_and_group_in_a_mixed_batch`
  - `tests/messages.rs::a_mixed_batch_keeps_each_content_type_and_the_exact_bytes`

---

### UC-CNS-011

**Case:** `*/*+json` (for example, `application/vnd.api+json`) is treated as JSON.  
**Level:** U, I  
**Tests:**
  - `src/core/content/tests.rs::json_kinds_include_plus_json_suffixes`
  - `tests/messages.rs::a_mixed_batch_keeps_each_content_type_and_the_exact_bytes`

---

### UC-CNS-012

**Case:** In a batch with JSON, text and binary, each message comes out in the form of its `contentType`.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::each_message_keeps_its_content_type_and_group_in_a_mixed_batch`
  - `tests/messages.rs::a_mixed_batch_keeps_each_content_type_and_the_exact_bytes`

---

### UC-CNS-013

**Case:** There is no order guarantee between the messages of an ordinary queue; the test cannot require delivery order. The two ends of the GUID v7 are consumed interleaved (accordion effect).  
**Level:** U  
**Tests:**
  - `src/engine/messages/index/tests.rs::inside_a_band_the_oldest_and_the_newest_alternate_like_an_accordion`

---

### UC-CNS-014

**Case:** The message only reaches the client after the invisibility is committed on the quorum.  
**Level:** C  
**Tests:**
  - `tests/replication.rs::a_get_on_any_node_delivers_what_the_other_nodes_own`

---

### UC-CNS-015

**Case:** A message expired by `ttl` (even before the sweep) is not delivered.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::a_message_past_its_ttl_is_not_delivered`
  - `tests/messages.rs::a_message_past_its_ttl_is_not_delivered`

---

### UC-CNS-016

**Case:** Consume from the dead-letter  
**Then:** ordinary `GET`, with `deadLetteredAt` and `deadLetterReason` on the messages.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::the_dead_letter_is_a_common_queue_for_publish_and_consume`
  - `tests/messages.rs::the_dead_letter_can_be_published_to_and_consumed`

---

### UC-CNS-017

**Case:** `GET` on a distributor  
**Then:** `409` `topic.wrong-type`.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::a_distributor_cannot_be_consumed`
  - `tests/messages.rs::unknown_topics_are_404_and_a_distributor_is_not_consumed`

---

### UC-CNS-018

**Case:** `GET` on a topic that does not exist, without `autoCreate`  
**Then:** `404` `topic.not-found`.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::unknown_topics_are_404`
  - `src/engine/messages/tests.rs::deleting_the_topic_ends_a_long_poll_with_not_found`
  - `tests/messages.rs::unknown_topics_are_404_and_a_distributor_is_not_consumed`

---

### UC-CNS-019

**Case:** The invisibility register of a message fails and there are others ready (FIFO queue; on a plain queue the owner delivers alone, D199)  
**Then:** the rollback continues in another thread, the `GET` moves to the next ID without waiting, and the message that failed **never** enters the response.  
**Level:** C  
**Tests:**
  - `tests/fifo_cluster.rs::a_get_whose_registrations_fail_answers_503_and_leaves_the_messages_ready`

---

### UC-CNS-020

**Case:** At least one message captured and others failed  
**Then:** `200` with those it got (fewer than `maxMessages`).  
**Level:** C  
**Tests:**
  - `tests/volatile_cluster.rs::a_get_tries_the_next_ids_after_a_failed_registration_up_to_the_attempt_limit`

---

### UC-CNS-021

**Case:** **No** message captured and there was a register failure  
**Then:** `200` with no messages, no error: the client repeats and gets the messages when the channel is back; a `GET` with `waitTime` becomes a listener and is not affected ([12](12-delivery.md#what-happens-inside), D247.1)  
**Level:** C  
**Tests:**
  - `tests/fifo_cluster.rs::a_get_whose_registrations_fail_answers_503_and_leaves_the_messages_ready`

---

### UC-CNS-022

**Case:** The number of failures tolerated per `GET` is limited by `delivery.get.max-attempts`; when exhausted, UC-CNS-020 or UC-CNS-021 applies. Only on a FIFO queue: on a plain queue the owner delivers alone (D199, UC-ENT-032) and no register can fail.  
**Level:** C  
**Tests:**
  - `tests/volatile_cluster.rs::a_get_tries_the_next_ids_after_a_failed_registration_up_to_the_attempt_limit`

---

### UC-CNS-023

**Case:** If the rollback does not reach a replica, the pending one expires by `write.pending.ttl` and the message stays ready as it was.  
**Level:** C  
**Tests:**
  - `tests/replication.rs::a_rollback_that_does_not_arrive_leaves_a_pending_that_expires_by_itself`
  - `src/cluster/replication/replica/tests.rs::only_the_pendings_past_the_ttl_expire_and_the_newer_ones_stay`

---

### UC-CNS-024

**Case:** `waitTime` from 0 to 20 is accepted (default 0, answers at once); outside the range  
**Then:** `400` `validation.out-of-range`.  
**Level:** U, I  
**Tests:**
  - `src/engine/messages/tests.rs::wait_time_is_limited_to_0_20`
  - `tests/messages.rs::consume_parameters_are_checked`

---

### UC-CNS-025

**Case:** With `waitTime > 0` and an empty queue, the `GET` waits; a message published during the wait is returned **without** waiting for the end of the time.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::long_polling_returns_as_soon_as_a_message_arrives`
  - `src/engine/messages/tests.rs::long_polling_notices_a_message_whose_invisibility_ends`
  - `tests/messages.rs::long_polling_returns_as_soon_as_a_message_is_published`

---

### UC-CNS-026

**Case:** With `waitTime > 0` and no message arriving, it answers `200` with `messages: []` at the end of the time.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::long_polling_ends_with_an_empty_list`
  - `tests/messages.rs::long_polling_ends_with_an_empty_list_when_nothing_arrives`

---

### UC-CNS-027

**Case:** With long polling, the `GET` returns the first message that arrives, without waiting to fill `maxMessages`.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::long_polling_returns_as_soon_as_a_message_arrives`
  - `tests/messages.rs::long_polling_returns_as_soon_as_a_message_is_published`

---

### UC-CNS-028

**Case:** The client disconnects during the wait  
**Then:** the listener is removed (no message is delivered to a dead connection, and the resource is released).  
**Level:** I  
**Tests:**
  - `tests/messages.rs::a_client_that_gives_up_does_not_swallow_the_next_message`

---

### UC-CNS-029

**Case:** Several `GET`s waiting on the same topic  
**Then:** each new message goes to the first in the listener queue, in order of arrival.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::waiting_gets_are_served_in_the_order_they_arrived`
  - `src/engine/messages/tests.rs::one_publish_with_several_messages_wakes_the_next_waiting_get_too`

---

### UC-CNS-030

**Case:** Long polling waiting on one node and a message published on another node of the cluster  
**Then:** the consumer receives the message (notice between nodes + `take`).  
**Level:** C  
**Tests:**
  - `tests/replication.rs::a_long_poll_on_one_node_is_woken_by_a_message_that_arrives_at_another`

---

### UC-CNS-031

**Case:** `autoCreate=true` on a name that does not exist creates a **volatile** queue by default (`volatile` default `true`), with `idleTimeout` 600 s, and already counts as a consumer.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::auto_create_makes_a_volatile_queue_with_the_default_idle_timeout`
  - `src/engine/messages/tests.rs::without_auto_create_a_missing_topic_is_404_and_a_bad_flag_is_400`
  - `tests/volatile.rs::auto_create_on_get_makes_a_volatile_queue_and_the_get_counts`

---

### UC-CNS-032

**Case:** `autoCreate` with `volatile=false`, `idleTimeout`, `fifo=true` and `tag.<key>=<value>` creates the queue with those attributes.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::auto_create_takes_the_creation_attributes_from_the_query`
  - `tests/volatile.rs::auto_create_takes_idle_timeout_fifo_volatile_and_tags_from_the_query`

---

### UC-CNS-033

**Case:** `autoCreate` on a topic that already exists and is a queue  
**Then:** the creation parameters are **ignored** and the `GET` is an ordinary consumption.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::auto_create_on_an_existing_queue_ignores_the_creation_parameters`
  - `tests/volatile.rs::auto_create_is_idempotent_never_makes_a_distributor_and_refuses_bad_names`

---

### UC-CNS-034

**Case:** `autoCreate` on a name that belongs to a distributor  
**Then:** `409` `topic.wrong-type`.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::auto_create_never_makes_a_distributor_and_refuses_bad_names`
  - `tests/volatile.rs::auto_create_is_idempotent_never_makes_a_distributor_and_refuses_bad_names`

---

### UC-CNS-035

**Case:** `autoCreate` with a name ending in `-dead-letter`  
**Then:** `400` `validation.reserved-name`. Invalid name: `400` `validation.invalid-name`.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::auto_create_never_makes_a_distributor_and_refuses_bad_names`
  - `tests/volatile.rs::auto_create_is_idempotent_never_makes_a_distributor_and_refuses_bad_names`

---

### UC-CNS-036

**Case:** `autoCreate` that hits `topics.volatile.max-count`  
**Then:** `422` `topic.volatile-limit`. Without the ceiling defined, there is no limit.  
**Level:** I, C  
**Tests:**
  - `src/engine/messages/tests.rs::auto_create_stops_at_the_volatile_ceiling_but_post_does_not`
  - `tests/volatile.rs::the_volatile_ceiling_refuses_auto_create_with_422`

---

### UC-CNS-037

**Case:** `autoCreate` of a FIFO queue with `replication.factor` 1 (the one-node profile)  
**Then:** the queue is created and takes messages: the FIFO quorum is `min(2, factor)` (`topic.fifo-needs-replication` is no longer returned).  
**Level:** C  
**Tests:**
  - `tests/fifo_cluster.rs::auto_create_accepts_fifo_with_any_replication_factor`

---

### UC-CNS-038

**Case:** Several consumers with `autoCreate` at the same time on the same name  
**Then:** one creates, the others treat it as "already exists" and continue as an ordinary consumption, with no `409` error.  
**Level:** C  
**Tests:**
  - `src/engine/messages/tests.rs::consumers_racing_to_auto_create_the_same_name_all_succeed`

---

### UC-CNS-040

**Case:** `autoCreate` requires the `consume` **and** `create` permissions (with authentication on).  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::creating_by_auto_create_needs_the_create_permission_but_consuming_does_not`
  - `tests/volatile.rs::auto_create_needs_consume_and_create_but_a_plain_consume_only_needs_consume`
  - `tests/volatile.rs::auto_create_stays_inside_the_token_prefixes`

---


## ACK: Confirmation of consumption

### UC-ACK-001

**Case:** Ack with the `receiptToken` of the last delivery  
**Then:** `204`, and the message disappears from the topic (no `GET` returns it, not even after the deadline).  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::ack_removes_the_message_and_a_second_ack_is_not_found`
  - `tests/messages.rs::ack_removes_the_message_for_good`

---

### UC-ACK-002

**Case:** Ack without `receiptToken` in the query  
**Then:** `400` `validation.required`.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::missing_fields_are_reported_together`
  - `tests/messages.rs::ack_validates_the_request_and_the_topic`

---

### UC-ACK-003

**Case:** A second ack of the same message  
**Then:** `404` `message.not-found`.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::ack_removes_the_message_and_a_second_ack_is_not_found`
  - `tests/messages.rs::ack_removes_the_message_for_good`

---

### UC-ACK-004

**Case:** Ack with a stale token (the message was redelivered to another consumer)  
**Then:** `409` `message.stale-receipt`, and **nothing changes** (the message remains with the second consumer).  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::only_the_last_delivery_token_acks_and_it_stays_valid_until_redelivery`
  - `tests/messages.rs::a_stale_token_is_409_and_changes_nothing`

---

### UC-ACK-005

**Case:** Ack after the deadline expired but **before** redelivery  
**Then:** the token is still valid and the ack counts.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::only_the_last_delivery_token_acks_and_it_stays_valid_until_redelivery`
  - `src/engine/messages/tests.rs::ack_after_the_deadline_but_before_redelivery_still_works`
  - `tests/messages.rs::a_stale_token_is_409_and_changes_nothing`
  - `tests/messages.rs::ack_after_the_deadline_but_before_redelivery_works`

---

### UC-ACK-006

**Case:** Ack of a message expired by `ttl`  
**Then:** `404` `message.not-found`, also on the cluster path and before the sweep deletes the message: the register of the ack and of the visibility checks the `ttl` by the sweep's rule (PRB-068).  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::a_message_past_its_ttl_is_not_found_for_ack_and_visibility`
  - `tests/messages.rs::a_message_past_its_ttl_cannot_be_acked_or_extended`
  - `src/engine/messages/tests/cluster.rs::the_registration_of_an_ack_or_a_visibility_refuses_a_message_past_its_ttl_before_the_sweep`

---

### UC-ACK-007

**Case:** Ack on a distributor  
**Then:** `409` `topic.wrong-type`. On a nonexistent topic: `404` `topic.not-found`.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::ack_checks_the_topic_first`
  - `tests/messages.rs::ack_validates_the_request_and_the_topic`

---

### UC-ACK-008

**Case:** Without a quorum, the ack is canceled (rollback)  
**Then:** `503` `cluster.quorum-unavailable` and the message **remains available** (returns at the end of the deadline).  
**Level:** C  
**Tests:**
  - `tests/replication.rs::an_ack_that_cannot_reach_the_primary_fails_and_the_message_stays`
  - `tests/replication.rs::a_rollback_that_does_not_arrive_leaves_a_pending_that_expires_by_itself`

---

### UC-ACK-009

**Case:** The ack is decided by quorum **with the primary**  
**Then:** with the primary outside the quorum the ack does not take effect.  
**Level:** C  
**Tests:**
  - `tests/replication.rs::an_ack_that_cannot_reach_the_primary_fails_and_the_message_stays`

---

### UC-ACK-010

**Case:** Failure on a replica outside the quorum, ack already decided  
**Then:** does not cancel; the coordinator insists until `write.commit.timeout` and, when exhausted, the block stays below the full factor (event, not a health failure).  
**Level:** C  
**Tests:**
  - `tests/replication.rs::an_ack_decided_by_the_quorum_is_not_undone_by_a_replica_that_is_down`

---

### UC-ACK-011

**Case:** On the ordinary queue the ack removes the message and the metadata without leaving a tombstone  
**Then:** the absence of the ID is enough.  
**Level:** I, C  
**Tests:**
  - `tests/messages.rs::ack_removes_the_message_for_good`

---

### UC-ACK-012

**Case:** Ack after the volatile queue was deleted  
**Then:** `404` `topic.not-found`.  
**Level:** I  
**Tests:**
  - `tests/messages.rs::ack_and_visibility_after_the_topic_is_removed_are_404`

---

### UC-ACK-013

**Case:** Ack of a message on disk (overflow) removes the database row and the `.body` file, in that order.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::a_message_on_disk_is_delivered_again_and_acked_like_any_other`
  - `tests/messages.rs::the_dead_letter_receives_the_body_file_of_a_message_on_disk`

---


### UC-ACK-014

**Case:** Ack many messages in one request (`POST /topics/{topic}/messages/ack`), with an old receipt, an unknown id, a repeated ack and an item without `receiptToken`  
**Then:** `200` with one result per item: `204` for each one acked, `409 message.stale-receipt`, `404 message.not-found` and `400 validation.required` only in those items; the message with the old receipt stays and its right receipt still acks it; a topic that does not exist refuses the whole request  
**Level:** I  
**Tests:**
  - `tests/messages_batch.rs::a_batch_of_acks_removes_each_message_and_a_stale_or_unknown_item_fails_alone`

### UC-ACK-015

**Case:** The commit of an ack reaches a copy and not the owner, and the node that coordinated it is lost; the message is acked again, or consumed by a transaction, with only those two nodes left  
**Then:** the copy that already consumed the message agrees, the quorum closes and the message leaves the owner ([12-delivery.md](12-delivery.md))  
**Level:** C  
**Tests:**
  - `tests/transactions_cluster.rs::an_ack_that_reached_one_copy_before_its_coordinator_was_lost_does_not_hold_the_message_forever`

---


## VIS: Change of invisibility

### UC-VIS-001

**Case:** `PUT` with a valid `receiptToken` and `visibilityTimeout` from 0 to `delivery.visibility-timeout.max`  
**Then:** `200` `VisibilityResponse` with `id` and the new `invisibleUntil`.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::visibility_replaces_the_deadline_without_touching_count_or_token`
  - `src/engine/messages/tests.rs::visibility_works_on_a_message_on_disk`
  - `tests/messages.rs::visibility_replaces_the_deadline_and_keeps_count_and_token`

---

### UC-VIS-002

**Case:** The new deadline is `now + visibilityTimeout`, **not** an addition to the current deadline (shortening also works).  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::visibility_replaces_the_deadline_without_touching_count_or_token`
  - `tests/messages.rs::visibility_replaces_the_deadline_and_keeps_count_and_token`

---

### UC-VIS-003

**Case:** `visibilityTimeout: 0` releases the message immediately  
**Then:** the returned `invisibleUntil` is the current instant and the next `GET` delivers it.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::visibility_zero_releases_the_message_at_once_and_wakes_a_long_poll`
  - `tests/messages.rs::visibility_zero_releases_the_message_for_the_next_get`

---

### UC-VIS-004

**Case:** The `PUT` does **not** increment `deliveryCount` and keeps the same `receiptToken` (only a new delivery generates another).  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::visibility_replaces_the_deadline_without_touching_count_or_token`
  - `tests/messages.rs::visibility_replaces_the_deadline_and_keeps_count_and_token`

---

### UC-VIS-005

**Case:** Without `receiptToken` (query) or without `visibilityTimeout` (body)  
**Then:** `400` `validation.required`. Time out of range: `400` `validation.out-of-range`. Unknown field in the body: `400` `validation.unknown-field`.  
**Level:** U, I  
**Tests:**
  - `src/engine/messages/tests.rs::missing_fields_are_reported_together`
  - `src/engine/messages/tests.rs::visibility_rejects_out_of_range_and_stale_tokens`
  - `tests/messages.rs::visibility_validates_query_and_body`

---

### UC-VIS-006

**Case:** `PUT` with a stale token (message redelivered)  
**Then:** `409` `message.stale-receipt`, nothing changes.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::visibility_rejects_out_of_range_and_stale_tokens`
  - `tests/messages.rs::a_stale_token_is_409_and_changes_nothing`

---

### UC-VIS-007

**Case:** `PUT` of a message already confirmed, expired by `ttl` or of a removed topic  
**Then:** `404` (`message.not-found` or `topic.not-found`).  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::a_message_past_its_ttl_is_not_found_for_ack_and_visibility`
  - `tests/messages.rs::a_message_past_its_ttl_cannot_be_acked_or_extended`
  - `tests/messages.rs::ack_and_visibility_after_the_topic_is_removed_are_404`
  - `src/engine/messages/tests/cluster.rs::the_registration_of_an_ack_or_a_visibility_refuses_a_message_past_its_ttl_before_the_sweep`

---

### UC-VIS-009

**Case:** Repeating the same `PUT` gives the same result (idempotent, because it replaces the value).  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::visibility_replaces_the_deadline_without_touching_count_or_token`
  - `tests/messages.rs::visibility_replaces_the_deadline_and_keeps_count_and_token`

---

### UC-VIS-010

**Case:** With the deadline extended, the message is **not** redelivered until the new deadline expires.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::visibility_replaces_the_deadline_without_touching_count_or_token`
  - `tests/messages.rs::visibility_replaces_the_deadline_and_keeps_count_and_token`

---

### UC-VIS-011

**Case:** `PUT` with `0` on a message that is already at `maxDeliveries`  
**Then:** goes to the dead-letter instead of returning to the ready list.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::visibility_zero_on_an_exhausted_message_sends_it_to_the_dead_letter`
  - `src/engine/messages/tests.rs::visibility_zero_below_the_limit_just_releases_the_message`
  - `tests/messages.rs::visibility_zero_on_the_last_delivery_sends_the_message_to_the_dead_letter`

---


### UC-VIS-013

**Case:** Change the invisibility of many delivered messages in one request (`POST /topics/{topic}/messages/visibility`), one with an old receipt and one out of range  
**Then:** `200` with one result per item: `200` with the `id` and the new `invisibleUntil`, `409 message.stale-receipt` and `400 validation.out-of-range` only in those items; the message released with `0` is delivered again and the others stay invisible  
**Level:** I  
**Tests:**
  - `tests/messages_batch.rs::a_batch_of_invisibility_changes_each_message_and_a_stale_item_fails_alone`

---


## RET: Expiration (`ttl`), delivery limit and dead-letter

### UC-RET-001

**Case:** A message with more than `ttl` since publication is discarded, delivered or not, and does **not** go to the dead-letter.  
**Level:** I  
**Tests:**
  - `src/engine/messages/index/tests.rs::the_index_only_says_when_a_ttl_check_is_worth_a_read`
  - `src/engine/messages/tests.rs::sweeping_drops_expired_messages_even_in_flight_and_not_to_the_dead_letter`
  - `src/engine/messages/tests.rs::ttl_and_the_dead_letter_work_on_messages_on_disk`
  - `tests/messages.rs::a_shorter_ttl_expires_what_is_already_stored_even_in_flight`
  - `src/engine/messages/tests/bounded.rs::the_ttl_removes_the_ready_messages_that_wait_outside_the_window`

---

### UC-RET-002

**Case:** The deadline is `ID instant + ttl` computed with the topic's **current** `ttl`  
**Then:** reducing the `ttl` by `PATCH` expires messages already stored.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::a_new_ttl_applies_to_messages_already_stored`
  - `tests/messages.rs::a_shorter_ttl_expires_what_is_already_stored_even_in_flight`

---

### UC-RET-003

**Case:** The `ttl` default (14 days) applies at the time of the check  
**Then:** changing `retention.ttl.default` affects queues without their own `ttl`, and not those that defined it.  
**Level:** U, I  
**Tests:**
  - `src/engine/topics/tests.rs::changing_the_default_ttl_affects_the_queues_without_their_own_ttl_only`
**Note:** Only the unit part (U) is proven; the full level is U, I.

---

### UC-RET-004

**Case:** Expiration also applies to an **invisible** message (in processing)  
**Then:** it disappears, and the following ack receives `404`.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::sweeping_drops_expired_messages_even_in_flight_and_not_to_the_dead_letter`
  - `tests/messages.rs::a_shorter_ttl_expires_what_is_already_stored_even_in_flight`

---

### UC-RET-005

**Case:** The owner does not deliver an expired message between two sweeps.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::the_background_sweeper_moves_messages_without_anyone_consuming`
  - `tests/messages.rs::the_background_sweeper_moves_it_even_if_nobody_touches_the_source_queue`

---

### UC-RET-006

**Case:** Each node's sweep (`retention.sweep.interval`) deletes the expired copies in memory and on disk, without propagating anything.  
**Level:** C  
**Tests:**
  - `src/engine/messages/tests.rs::lowering_max_deliveries_sends_the_ready_messages_over_the_new_limit_to_the_dead_letter`
  - `src/engine/messages/tests/cluster.rs::each_node_expires_its_own_replicas_by_ttl`
  - `tests/replication.rs::every_node_expires_its_own_copies_by_ttl_without_propagating`

---

### UC-RET-007

**Case:** Each expired message generates the `taba.message.expired` event and counts in `taba.retention.expired`.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests/stats_events.rs::an_expired_message_raises_the_event_and_the_counters`
  - `tests/metrics.rs::redeliveries_dead_letters_and_expirations_are_counted`

---

### UC-RET-008

**Case:** `maxDeliveries: N`  
**Then:** when the invisibility of the N-th delivery expires without an ack, the message goes to the dead-letter and the (N+1)-th delivery **never happens**.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::after_max_deliveries_the_message_goes_to_the_dead_letter_with_the_same_id`
  - `src/engine/messages/tests.rs::an_acked_message_never_reaches_the_dead_letter`
  - `src/engine/messages/tests.rs::the_limit_counts_only_when_the_invisibility_ends_without_ack`
  - `src/engine/messages/tests.rs::ack_after_the_last_delivery_expired_finds_the_message_already_moved`
  - `src/engine/messages/tests.rs::the_background_sweeper_moves_messages_without_anyone_consuming`
  - `src/engine/messages/tests.rs::ttl_and_the_dead_letter_work_on_messages_on_disk`
  - `tests/messages.rs::the_message_goes_to_the_dead_letter_after_max_deliveries_without_ack`
  - `tests/messages.rs::an_acked_message_does_not_reach_the_dead_letter`
  - `tests/messages.rs::the_background_sweeper_moves_it_even_if_nobody_touches_the_source_queue`
  - `tests/messages.rs::the_dead_letter_receives_the_body_file_of_a_message_on_disk`

---

### UC-RET-009

**Case:** In the dead-letter the message keeps the **same `id`**, with `deliveryCount: 0`, `invisibleUntil` cleared, `deadLetteredAt` and `deadLetterReason: max-deliveries`.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::after_max_deliveries_the_message_goes_to_the_dead_letter_with_the_same_id`
  - `tests/messages.rs::the_message_goes_to_the_dead_letter_after_max_deliveries_without_ack`

---

### UC-RET-010

**Case:** The message in the dead-letter falls on the same block and the same nodes as the original message (same `id`).  
**Level:** U, C  
**Tests:**
  - `src/core/ring/tests.rs::the_dead_letter_copy_falls_in_the_same_block_and_nodes_as_the_original`
**Note:** Only the unit part (U) is proven; the full level is U, C.

---

### UC-RET-011

**Case:** The move to the dead-letter is **one operation** of register + commit (creates in the dead-letter and removes from the source queue). Failure before the quorum  
**Then:** rollback, the message stays in the queue and the owner tries again on the next round.  
**Level:** C  
**Tests:**
  - `src/engine/messages/tests/cluster.rs::the_owner_queues_the_dead_letter_move_once_and_can_try_again_after_a_failure`

---

### UC-RET-012

**Case:** The dead-letter has no definition of its own  
**Then:** there is no row in the `topics` table and the settings are those of the source queue.  
**Level:** I  
**Tests:**
  - `src/engine/topics/tests.rs::the_dead_letter_is_derived_from_its_queue_and_never_stored`

---

### UC-RET-013

**Case:** The dead-letter has no dead-letter  
**Then:** the message there only leaves by ack or by `ttl` (counted from `deadLetteredAt`).  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::the_dead_letter_has_no_dead_letter_and_its_ttl_counts_from_deadlettering`
  - `tests/messages.rs::the_dead_letter_never_has_its_own_dead_letter`

---

### UC-RET-014

**Case:** The dead-letter is an ordinary topic for consumption, ack and publishing  
**Then:** a corrected message can be returned to the source queue.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::the_dead_letter_message_can_be_published_back_to_the_source`
  - `tests/messages.rs::a_corrected_message_can_be_published_back_and_the_dead_one_acked`

---

### UC-RET-015

**Case:** The dead-letter suffix is configurable (`topics.dead-letter.suffix`) and becomes the reserved name.  
**Level:** U, I  
**Tests:**
  - `src/engine/topics/tests.rs::the_dead_letter_suffix_is_configurable_and_becomes_the_reserved_name`
**Note:** Only the unit part (U) is proven; the full level is U, I.

---

### UC-RET-016

**Case:** The dead-letter is never a destination of a distributor, even if the name starts with the prefix.  
**Level:** I  
**Tests:**
  - `tests/messages.rs::a_distributor_never_copies_into_a_dead_letter`

---

### UC-RET-017

**Case:** The `GET` on the dead-letter does not count as a consumer of the source volatile queue.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::a_get_on_the_dead_letter_does_not_count_as_a_consumer`

---

### UC-RET-018

**Case:** Each message sent to the dead-letter generates the `taba.message.dead_lettered` event (queue, ID, `deliveryCount`) and counts in `taba.delivery.dead_lettered`.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests/stats_events.rs::a_dead_lettered_message_raises_the_event_and_the_counters`
  - `tests/metrics.rs::redeliveries_dead_letters_and_expirations_are_counted`

---


## DST: Distributor Topic

### UC-DST-001

**Case:** Publishing to a distributor copies the message to **each** queue whose name starts with one of the prefixes  
**Then:** `200` `DistributorPublishResponse` with `matched` and one entry in `deliveries` per queue, each copy with its own `id`.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::a_distributor_copies_the_message_to_every_matching_queue`
  - `tests/messages.rs::a_distributor_copies_to_matching_queues_and_reports_each_one`

---

### UC-DST-002

**Case:** Each copy is independent  
**Then:** the same content and `contentType`, different `id`, and consumption and ack of one do not affect the others.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::a_distributor_copies_the_message_to_every_matching_queue`
  - `tests/messages.rs::a_distributor_copies_to_matching_queues_and_reports_each_one`

---

### UC-DST-003

**Case:** No queue matches  
**Then:** `200` with `matched: 0` and `deliveries: []`, the message is discarded, and the `taba.distributor.no_target` event is recorded.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::a_distributor_copies_the_message_to_every_matching_queue`
  - `tests/messages.rs::a_distributor_copies_to_matching_queues_and_reports_each_one`

---

### UC-DST-004

**Case:** A queue that matches **two or more prefixes of the same** distributor receives **one** copy.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests/distributor.rs::a_queue_matching_two_prefixes_of_one_distributor_gets_one_copy`

---

### UC-DST-005

**Case:** A queue that matches prefixes of **different distributors** receives one copy of each publication on each.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests/distributor.rs::distributors_with_the_same_prefix_each_send_a_copy_and_never_to_a_distributor`

---

### UC-DST-006

**Case:** Only queues are destinations  
**Then:** a distributor never receives a copy (no loops).  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests/distributor.rs::distributors_with_the_same_prefix_each_send_a_copy_and_never_to_a_distributor`

---

### UC-DST-007

**Case:** The match is made at publish time  
**Then:** a queue created later only receives what is published afterwards.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests/distributor.rs::the_match_is_made_when_publishing_and_a_new_prefix_counts_from_then_on`

---

### UC-DST-009

**Case:** A copy without `groupId` to a FIFO queue fails only for that queue, with `validation.group-id-required` in the item; the other copies continue.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::a_distributor_copy_to_a_fifo_queue_without_group_fails_only_that_queue`
  - `tests/messages.rs::a_distributor_copies_to_matching_queues_and_reports_each_one`

---

### UC-DST-010

**Case:** The informed `groupId` and `deduplicationId` go to all the copies; without `deduplicationId`, each copy uses the body hash.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests/distributor.rs::the_group_and_the_deduplication_key_go_to_every_copy`

---

### UC-DST-011

**Case:** With `topics.distributor.max-targets` defined and the publication matching more queues  
**Then:** `422` `distributor.too-many-targets`, and **no** copy is made. Without the ceiling, there is no limit.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::a_distributor_over_max_targets_refuses_the_whole_publication`
  - `tests/messages.rs::a_distributor_copies_to_matching_queues_and_reports_each_one`
  - `tests/messages.rs::max_targets_refuses_the_whole_publication`

---

### UC-DST-012

**Case:** On a distributor the general `message.max-bytes` applies, and the copies are not checked again against each queue's `maxMessageBytes`.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests/distributor.rs::a_distributor_checks_the_general_size_and_not_that_of_each_queue`

---

### UC-DST-013

**Case:** The `PATCH` of `prefixes` applies from the commit, only to later publications.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests/distributor.rs::the_match_is_made_when_publishing_and_a_new_prefix_counts_from_then_on`

---

### UC-DST-014

**Case:** The distributor does not store messages  
**Then:** there is no message in memory or on disk for it, and no ready list.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests/distributor.rs::a_distributor_keeps_no_message_and_has_no_ack`

---

### UC-DST-015

**Case:** There is no order between the destination queues. The test cannot require order.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests/distributor.rs::a_queue_matching_two_prefixes_of_one_distributor_gets_one_copy`
  - `src/engine/messages/tests/distributor.rs::distributors_with_the_same_prefix_each_send_a_copy_and_never_to_a_distributor`

---

### UC-DST-016

**Case:** `GET` and ack on a distributor  
**Then:** `409` `topic.wrong-type`.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests/distributor.rs::a_distributor_keeps_no_message_and_has_no_ack`

---

### UC-DST-017

**Case:** The `publish` permission is checked only on the distributor; the destination queues are not checked again (nor the token's prefixes).  
**Level:** I  
**Tests:**
  - `tests/auth.rs::publishing_to_a_distributor_checks_only_the_distributor`

---

### UC-DST-018

**Case:** The distributor's metrics are only `received`, `copies` and `copyErrors` (the queue ones apply to the destination queues).  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests/stats_events.rs::a_distributor_raises_no_target_and_partial_and_counts_its_copies`
  - `tests/topic_stats.rs::a_distributor_only_shows_what_it_received_copied_and_failed_to_copy`

---

### UC-DST-019

**Case:** A distributor gets an exact target (`POST /topics/{topic}/targets`): a queue or another distributor and the rule (`all`, `exact`, `topic`, `headers`)  
**Then:** the target shows in the topic's `targets`; adding the same one again changes nothing; `DELETE` with the same body removes it; a bad field is `400` naming it, a destination that does not exist is `404`, a queue has no targets (`validation.not-applicable`); in a cluster the target reaches every node by the definitions ([09](09-topics.md#exact-targets-of-a-distributor))  
**Level:** U, I, C  
**Tests:**
  - `src/core/routing/tests.rs::a_target_round_trips_through_its_json_and_bad_fields_are_named`
  - `tests/routing.rs::a_target_is_added_once_listed_with_the_topic_and_removed`
  - `tests/routing.rs::a_bad_target_is_refused_naming_the_field`
  - `tests/routing.rs::a_target_added_on_one_node_routes_on_every_node`
  - `src/cluster/backup/tests.rs::the_exact_targets_of_a_distributor_go_to_the_backup_and_come_back`

---

### UC-DST-020

**Case:** A publication to a distributor carries `routingKey` and `routingHeaders`  
**Then:** it reaches the prefixes and the targets whose rule matches: `all` always, `exact` the same key, `topic` words separated by `.` with `*` one word and `#` zero or more, `headers` all or any of the target's headers; a key above 255 bytes is `400` ([10](10-publishing.md#routing-by-key))  
**Level:** U, I, C  
**Tests:**
  - `src/core/routing/tests.rs::star_is_one_word_and_hash_is_zero_or_more`
  - `src/core/routing/tests.rs::each_rule_reads_what_it_needs_from_the_publication`
  - `tests/routing.rs::a_publication_reaches_the_targets_its_routing_key_and_headers_match`
  - `tests/routing.rs::a_target_added_on_one_node_routes_on_every_node`

---

### UC-DST-021

**Case:** A target of a distributor is another distributor  
**Then:** the publication is routed again by the targets of the second, with the same key (up to 8 levels, each queue once); a target that would close a cycle is `400 validation.failed` ([09](09-topics.md#exact-targets-of-a-distributor))  
**Level:** I  
**Tests:**
  - `tests/routing.rs::a_chain_of_distributors_routes_again_and_a_cycle_is_refused`

---

### UC-DST-022

**Case:** A target is added while a member of the cluster runs an earlier version  
**Then:** `409 cluster.conflict` with `Retry-After: 5` and nothing changes, because the earlier member would drop the targets from its copy of the definition; a member whose version is not known yet is asked at that moment ([09](09-topics.md#exact-targets-of-a-distributor))  
**Level:** C  
**Tests:**
  - `tests/routing.rs::targets_wait_until_every_node_runs_the_version_that_knows_them`

---


## VOL: Volatile queue and managing node

### UC-VOL-001

**Case:** A volatile queue with no `GET` for `idleTimeout` seconds is deleted, with the messages and the dead-letter, and the `taba.volatile.deleted` event is recorded.  
**Level:** I, C  
**Tests:**
  - `src/engine/messages/tests.rs::an_idle_volatile_queue_is_deleted_with_its_messages_and_dead_letter`
  - `src/engine/messages/tests.rs::persistent_queues_and_distributors_are_never_deleted_for_idleness`
  - `tests/volatile.rs::a_queue_without_consumers_is_deleted_by_the_sweeper_and_a_get_postpones_it`
  - `tests/volatile.rs::an_ordinary_queue_never_expires`
  - `tests/volatile_cluster.rs::the_manager_asks_every_node_and_deletes_only_when_none_had_a_get`

---

### UC-VOL-002

**Case:** The clock starts at **creation**  
**Then:** the deadline is `max(createdAt, last GET on any node) + idleTimeout`.  
**Level:** U, I  
**Tests:**
  - `src/engine/messages/tests.rs::an_idle_volatile_queue_is_deleted_with_its_messages_and_dead_letter`
  - `src/engine/messages/tests.rs::the_clock_runs_from_the_creation_and_is_reset_by_each_get`
  - `src/engine/messages/tests.rs::a_recreated_queue_does_not_inherit_the_last_get_of_the_old_one`
  - `tests/volatile.rs::a_queue_without_consumers_is_deleted_by_the_sweeper_and_a_get_postpones_it`

---

### UC-VOL-003

**Case:** **Any** `GET` counts as a consumer (with or without a message, with or without long polling), and the instant is recorded at the **start** of the call.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::any_get_counts_with_or_without_messages_and_a_long_poll_counts_from_its_start`
  - `tests/volatile.rs::a_queue_without_consumers_is_deleted_by_the_sweeper_and_a_get_postpones_it`

---

### UC-VOL-004

**Case:** Publishing does **not** count as a consumer  
**Then:** a volatile queue with only producers is deleted, and the messages are lost.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::publishing_does_not_count_as_a_consumer`
  - `tests/volatile.rs::publishing_and_reading_the_dead_letter_do_not_keep_a_volatile_queue_alive`

---

### UC-VOL-005

**Case:** The `GET` on the volatile queue's dead-letter does not count as a consumer.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::a_get_on_the_dead_letter_does_not_count_as_a_consumer`
  - `tests/volatile.rs::publishing_and_reading_the_dead_letter_do_not_keep_a_volatile_queue_alive`

---

### UC-VOL-006

**Case:** The manager is the primary node of the hash of the topic `id` on the ring; any node reaches the same manager from the topic and member tables.  
**Level:** U, C  
**Tests:**
  - `tests/volatile_cluster.rs::the_manager_asks_every_node_and_deletes_only_when_none_had_a_get`
  - `tests/volatile_cluster.rs::many_queues_are_managed_by_different_nodes_and_all_expire`

---

### UC-VOL-007

**Case:** The list of managed topics is derived, not stored  
**Then:** each node computes it locally and it changes by itself with the member or topic table.  
**Level:** U, C  
**Tests:**
  - `tests/volatile_cluster.rs::the_managed_set_is_derived_from_the_table_and_a_new_node_manages_only_once_ready`

---

### UC-VOL-008

**Case:** At the deadline the manager asks **all the nodes** (`GET /cluster/topics/{id}/idle`) how long ago the last `GET` was; each node answers an elapsed duration, not an instant.  
**Level:** C  
**Tests:**
  - `tests/volatile_cluster.rs::the_manager_asks_every_node_and_deletes_only_when_none_had_a_get`

---

### UC-VOL-009

**Case:** If some node had a `GET` more recent than `idleTimeout`, the queue is **not** deleted  
**Then:** the manager reschedules for `idleTimeout` minus the smallest duration received.  
**Level:** C  
**Tests:**
  - `tests/volatile_cluster.rs::the_manager_asks_every_node_and_deletes_only_when_none_had_a_get`

---

### UC-VOL-010

**Case:** If some node does not answer, the manager **does not delete** and tries again after `topics.volatile.idle-check.retry-interval`; the `taba.volatile.check_blocked` event is recorded.  
**Level:** C  
**Tests:**
  - `tests/volatile_cluster.rs::a_node_that_does_not_answer_or_a_manager_that_is_down_keeps_the_queue_alive`

---

### UC-VOL-011

**Case:** A node with no `GET` record for the topic (just started or restarted) answers the time since it started, with `sinceStart: true`  
**Then:** a restart can only **postpone** the deletion.  
**Level:** C  
**Tests:**
  - `tests/volatile_cluster.rs::the_idle_route_answers_a_duration_and_says_when_it_counts_from_the_start`

---

### UC-VOL-012

**Case:** The deletion uses the register + commit of all nodes with the topic's `id` (`expectedId`)  
**Then:** a queue deleted and **recreated** along the way is not deleted by mistake.  
**Level:** C  
**Tests:**
  - `src/engine/messages/tests.rs::a_recreated_queue_is_not_deleted_by_the_old_deadline`

---

### UC-VOL-013

**Case:** Residual race  
**Then:** a `GET` after the final check and before the commit receives `404`, or recreates the queue (with `autoCreate`) with a new `id` and without the old messages.  
**Level:** C  
**Tests:**
  - `src/engine/messages/tests.rs::a_get_after_the_final_deletion_is_not_found_or_recreates_an_empty_queue_with_a_new_id`

---

### UC-VOL-014

**Case:** A consumer with an invisible message receives `404` when trying the ack after the deletion.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::an_ack_after_the_queue_was_deleted_is_not_found`

---

### UC-VOL-015

**Case:** Manager down and not yet deregistered  
**Then:** none of its queues is deleted; the queue keeps receiving messages and consumers. Once the node is deregistered, the new manager takes over.  
**Level:** C  
**Tests:**
  - `tests/volatile_cluster.rs::a_node_that_does_not_answer_or_a_manager_that_is_down_keeps_the_queue_alive`

---

### UC-VOL-016

**Case:** Node join  
**Then:** the new node only manages after becoming ready; until then no queue of that stretch of the ring is deleted. The existing nodes give up the queues whose position passed to the new one.  
**Level:** C  
**Tests:**
  - `tests/volatile_cluster.rs::the_managed_set_is_derived_from_the_table_and_a_new_node_manages_only_once_ready`

---

### UC-VOL-017

**Case:** Node leave (deregistration commit)  
**Then:** the new primary of the removed node's positions takes over its volatile queues, without transferring state.  
**Level:** C  
**Tests:**
  - `tests/volatile_cluster.rs::when_the_manager_leaves_the_new_primary_of_its_positions_takes_over`

---

### UC-VOL-018

**Case:** Node register failure and return of an excluded node  
**Then:** each node's set of managed queues goes back to the previous one. A topic created or deleted updates the set when applying the commit.  
**Level:** C  
**Tests:**
  - `tests/volatile_cluster.rs::the_managed_set_of_every_node_goes_back_when_the_excluded_node_returns`

---

### UC-VOL-019

**Case:** On taking over a queue, the new manager does the idleness query **immediately** and computes the real deadline; many queues changing manager spread the queries over time (`topics.volatile.takeover.jitter`).  
**Level:** C  
**Tests:**
  - `src/cluster/volatile/tests.rs::the_takeover_delay_is_stable_per_queue_and_spreads_the_queries_inside_the_window`

---

### UC-VOL-020

**Case:** Deletion in progress during the manager change  
**Then:** both attempts are harmless (the second is rejected without effect by the `id`).  
**Level:** C  
**Tests:**
  - `src/engine/messages/tests.rs::a_get_after_the_final_deletion_is_not_found_or_recreates_an_empty_queue_with_a_new_id`

---

### UC-VOL-021

**Case:** `PATCH` of `idleTimeout` applies at the next check; `volatile` and the type are immutable.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::patching_the_idle_timeout_applies_to_the_next_check`
  - `tests/volatile.rs::volatile_and_the_type_are_immutable_but_the_idle_timeout_can_change`

---

### UC-VOL-022

**Case:** A FIFO queue can be volatile, with the same rules.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::a_fifo_queue_can_be_volatile`

---

### UC-VOL-023

**Case:** Deletions of volatile queues and membership changes can run in parallel, with no wait between them.  
**Level:** C  
**Tests:**
  - `tests/volatile_cluster.rs::many_queues_are_managed_by_different_nodes_and_all_expire`

---


## FIF: FIFO queue

### UC-FIF-001

**Case:** `fifo` is immutable  
**Then:** `PATCH` with `fifo` answers `400` `validation.immutable-field`. A distributor cannot be FIFO (`400` `validation.not-applicable`).  
**Level:** I  
**Tests:**
  - `tests/fifo.rs::fifo_is_immutable_works_with_auto_create_on_a_single_node`

---

### UC-FIF-002

**Case:** Publish to a FIFO without `groupId`  
**Then:** `400` `validation.group-id-required`. Invalid `groupId`: `400`.  
**Level:** U, I  
**Tests:**
  - `src/engine/messages/tests.rs::a_fifo_queue_requires_the_group_id`
  - `src/engine/messages/tests.rs::a_fifo_publish_needs_a_group_and_says_whether_it_was_a_duplicate`
  - `tests/fifo.rs::publishing_needs_a_group_and_a_repeat_is_a_200_with_the_original_id`
  - `tests/fifo_cluster.rs::a_publication_from_any_node_is_coordinated_by_the_primary_of_the_group`
  - `tests/messages.rs::group_and_deduplication_ids_are_validated`

---

### UC-FIF-003

**Case:** Publish with a valid `groupId`  
**Then:** `201` `PublishResponse` with `id` and `duplicate: false`.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::a_fifo_publish_needs_a_group_and_says_whether_it_was_a_duplicate`
  - `tests/fifo.rs::publishing_needs_a_group_and_a_repeat_is_a_200_with_the_original_id`

---

### UC-FIF-004

**Case:** Duplicate publication (same group, same `deduplicationId`, within the window)  
**Then:** `200` (not `201`) with the **original's** `id` and `duplicate: true`, and no new message is created.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::a_repeated_publish_in_the_window_returns_the_original_and_creates_nothing`
  - `tests/fifo.rs::publishing_needs_a_group_and_a_repeat_is_a_200_with_the_original_id`

---

### UC-FIF-005

**Case:** Without `deduplicationId`, the SHA-256 of the body **bytes**, in hexadecimal, applies; the `contentType` does not enter the hash. Two identical messages in the same group become one.  
**Level:** U, I  
**Tests:**
  - `src/engine/messages/tests.rs::without_a_deduplication_id_the_sha256_of_the_body_is_the_key`
  - `tests/fifo.rs::the_body_hash_is_the_default_key_the_scope_is_the_group_and_the_window_ends`

---

### UC-FIF-006

**Case:** The `deduplicationId` is returned on the `GET` (the informed one or the hash).  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::a_repeated_publish_in_the_window_returns_the_original_and_creates_nothing`
  - `tests/fifo.rs::publishing_needs_a_group_and_a_repeat_is_a_200_with_the_original_id`

---

### UC-FIF-007

**Case:** After the window (`fifo.dedup.window`, default 300 s, counted from the original's ID instant), the same key creates a new message.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::the_window_ends_and_the_scope_is_the_group`
  - `tests/fifo.rs::the_body_hash_is_the_default_key_the_scope_is_the_group_and_the_window_ends`

---

### UC-FIF-008

**Case:** The scope is the group  
**Then:** the same `deduplicationId` in different groups is **not** a duplicate.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::the_window_ends_and_the_scope_is_the_group`
  - `tests/fifo.rs::the_body_hash_is_the_default_key_the_scope_is_the_group_and_the_window_ends`

---

### UC-FIF-009

**Case:** Two simultaneous publications with the same key are serialized by the primary  
**Then:** the second waits. If the first committed, it returns the same `id`; if it suffered a rollback, it proceeds as new.  
**Level:** C  
**Tests:**
  - `tests/fifo_cluster.rs::simultaneous_publications_with_the_same_key_create_one_message`

---

### UC-FIF-010

**Case:** Repeating a publication that gave `502` or `504` is safe  
**Then:** the primary deduplicates and the duplicate returns the original's `id`.  
**Level:** C  
**Tests:**
  - `tests/fifo_cluster.rs::a_publication_from_any_node_is_coordinated_by_the_primary_of_the_group`

---

### UC-FIF-011

**Case:** Deduplication still applies **after the ack** of the original, while the window has not passed (the row with `deleteAt` still exists).  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::an_ack_leaves_a_short_row_that_keeps_deduplicating_and_is_invisible_to_everything_else`
  - `tests/fifo.rs::deduplication_still_holds_after_the_ack`

---

### UC-FIF-012

**Case:** The next message of a group is only delivered after the **ack** of the previous one (or its exit by `ttl` or dead-letter).  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::the_next_message_of_a_group_waits_for_the_ack_of_the_previous_one`
  - `tests/fifo.rs::one_message_in_flight_per_group_in_order_and_groups_in_parallel`

---

### UC-FIF-013

**Case:** Different groups run in parallel  
**Then:** with two free groups, the `GET` delivers one message from each.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::different_groups_go_in_parallel_and_a_batch_never_has_two_of_the_same_group`
  - `tests/fifo.rs::one_message_in_flight_per_group_in_order_and_groups_in_parallel`

---

### UC-FIF-014

**Case:** Each message of the `GET` batch comes from a **different** group; never two of the same group in the same batch.  
**Level:** I  
**Tests:**
  - `src/engine/messages/index/tests.rs::with_a_zero_visibility_the_group_is_free_again_after_the_batch`
  - `src/engine/messages/tests.rs::different_groups_go_in_parallel_and_a_batch_never_has_two_of_the_same_group`
  - `tests/fifo.rs::one_message_in_flight_per_group_in_order_and_groups_in_parallel`

---

### UC-FIF-015

**Case:** Within the group the delivery order is the `id` order. A producer that publishes in sequence (waits for the response) has the order preserved; concurrent producers stay in the order in which they reach the primary.  
**Level:** I, C  
**Tests:**
  - `src/engine/messages/tests.rs::inside_a_group_the_order_is_the_id_and_among_free_groups_the_oldest_head_wins`
  - `tests/fifo.rs::one_message_in_flight_per_group_in_order_and_groups_in_parallel`
  - `tests/fifo_cluster.rs::a_publication_from_any_node_is_coordinated_by_the_primary_of_the_group`

---

### UC-FIF-016

**Case:** Redelivery  
**Then:** once the invisibility expires without an ack, the **same** message comes back as the head of the group (`deliveryCount` goes up) and the group becomes free again; the order is kept.  
**Level:** I  
**Tests:**
  - `src/engine/messages/index/tests.rs::a_group_is_freed_by_the_end_of_the_invisibility_the_ack_or_the_expiry_of_the_head`
  - `src/engine/messages/tests.rs::an_expired_or_released_head_comes_back_first_and_the_order_holds`

---

### UC-FIF-017

**Case:** `PUT .../visibility` with `0` on the head releases the group, like an expiry.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::an_expired_or_released_head_comes_back_first_and_the_order_holds`

---

### UC-FIF-018

**Case:** The ack of the head releases the group, and the next message enters the ready list.  
**Level:** I  
**Tests:**
  - `src/engine/messages/index/tests.rs::a_group_is_freed_by_the_end_of_the_invisibility_the_ack_or_the_expiry_of_the_head`
  - `src/engine/messages/tests.rs::the_next_message_of_a_group_waits_for_the_ack_of_the_previous_one`
  - `tests/fifo.rs::one_message_in_flight_per_group_in_order_and_groups_in_parallel`

---

### UC-FIF-019

**Case:** Between free groups the oldest head wins; fair delivery by bands does **not** apply on FIFO.  
**Level:** U, I  
**Tests:**
  - `src/engine/messages/index/tests.rs::the_fifo_list_has_one_entry_per_free_group_the_oldest_head_first`
  - `src/engine/messages/tests.rs::inside_a_group_the_order_is_the_id_and_among_free_groups_the_oldest_head_wins`

---

### UC-FIF-020

**Case:** The ready list has one entry per free group (the head), ordered by ID; a group with a message in flight is not in the list.  
**Level:** U  
**Tests:**
  - `src/engine/messages/index/tests.rs::the_fifo_list_has_one_entry_per_free_group_the_oldest_head_first`
  - `src/engine/messages/tests.rs::inside_a_group_the_order_is_the_id_and_among_free_groups_the_oldest_head_wins`

---

### UC-FIF-021

**Case:** `maxDeliveries` reached by the head  
**Then:** goes to the dead-letter and the group continues with the next one; the order of the rest is kept. The dead-letter of a FIFO is **not FIFO**.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::the_head_over_max_deliveries_goes_to_the_dead_letter_and_the_group_goes_on`
  - `src/engine/messages/tests.rs::a_message_that_went_to_the_dead_letter_still_deduplicates_in_the_window`
  - `tests/fifo.rs::the_dead_letter_of_a_fifo_is_a_common_queue`

---

### UC-FIF-022

**Case:** The head expired by `ttl` is discarded and the group is released for the next one.  
**Level:** I  
**Tests:**
  - `src/engine/messages/index/tests.rs::a_group_is_freed_by_the_end_of_the_invisibility_the_ack_or_the_expiry_of_the_head`
  - `src/engine/messages/tests.rs::a_head_past_its_ttl_is_dropped_and_the_group_is_freed`

---

### UC-FIF-023

**Case:** The position on the ring is `hash(topic id + ":" + groupId)`  
**Then:** all the messages of a group fall in the same block, with the same primary and the same replicas; different groups have different positions.  
**Level:** U  
**Tests:**
  - `src/core/ring/tests.rs::a_fifo_group_has_one_position_for_all_its_messages`

---

### UC-FIF-024

**Case:** Recreating the topic (another `id`) changes the position of the groups.  
**Level:** U  
**Tests:**
  - `src/core/ring/tests.rs::recreating_a_fifo_topic_moves_its_groups_in_the_ring`

---

### UC-FIF-025

**Case:** The dead-letter of a FIFO uses the source queue's `id` (and the `groupId`) for the position, so the move remains a single operation.  
**Level:** U, C  
**Tests:**
  - `tests/fifo_cluster.rs::the_dead_letter_of_a_fifo_stays_in_the_block_of_the_group`

---

### UC-FIF-026

**Case:** The node that receives the publication forwards it to the **group's primary**, which coordinates (generates the ID, checks deduplication, does the register + commit). If the node itself is the primary, there is no forwarding.  
**Level:** C  
**Tests:**
  - `src/cluster/protocol/tests.rs::every_request_survives_the_trip_to_http_and_back`
  - `tests/fifo_cluster.rs::a_publication_from_any_node_is_coordinated_by_the_primary_of_the_group`

---

### UC-FIF-027

**Case:** Monotonic ID per group  
**Then:** `max(now, last group ID + 1)`, using the counter bits of the GUID v7 in the same millisecond; with the primary's clock behind, the IDs still grow.  
**Level:** U  
**Tests:**
  - `src/engine/messages/tests/cluster.rs::the_id_of_a_group_keeps_growing_even_if_the_clock_of_the_new_primary_is_behind`

---

### UC-FIF-028

**Case:** The primary recomputes the group's owner on receiving the forwarded publication  
**Then:** if it is not it, it answers `421` `fifo.misdirected`; the forwarding node tries again (re-reads its own table), up to `fifo.forward.max-attempts`, and when exhausted the client receives `503` `fifo.primary-unavailable` with `Retry-After`.  
**Level:** C  
**Tests:**
  - `tests/fifo_cluster.rs::a_node_that_is_not_the_primary_of_the_group_answers_421`

---

### UC-FIF-029

**Case:** The group's primary still synchronizing (new node)  
**Then:** the group's publications answer `503` with `Retry-After`; the old primary does **not** coordinate.  
**Level:** C  
**Tests:**
  - `tests/fifo_cluster.rs::the_ack_line_lives_in_every_node_and_a_new_primary_only_coordinates_once_ready`

---

### UC-FIF-030

**Case:** Primary down and not yet deregistered  
**Then:** the group's publications answer `503` until the deregistration.  
**Level:** C  
**Tests:**
  - `tests/fifo_cluster.rs::a_primary_or_a_secondary_that_is_down_but_still_in_the_table_stops_the_group`

---

### UC-FIF-031

**Case:** The write, delivery and ack quorum **always includes the primary and the secondary**, and is never below 2; a `write.quorum` greater than 2 also includes them.  
**Level:** U, C  
**Tests:**
  - `tests/fifo_cluster.rs::a_primary_or_a_secondary_that_is_down_but_still_in_the_table_stops_the_group`

---

### UC-FIF-032

**Case:** Secondary down and not yet deregistered  
**Then:** the group's write, delivery and ack answer `503`, even with a healthy tertiary; it goes away when it is deregistered.  
**Level:** C  
**Tests:**
  - `tests/fifo_cluster.rs::a_primary_or_a_secondary_that_is_down_but_still_in_the_table_stops_the_group`

---

### UC-FIF-033

**Case:** Failover without reordering  
**Then:** the primary confirms `m1`, releases `m2`, and goes down; the new primary (the secondary) already has the ack of `m1`, and the consumer does **not** see `m1, m2, m1`.  
**Level:** C  
**Tests:**
  - `tests/fifo_cluster.rs::when_the_primary_leaves_the_secondary_takes_the_group_without_reordering_or_forgetting`

---

### UC-FIF-034

**Case:** The new primary inherits the deduplication without loss (the records exist on all nodes).  
**Level:** C  
**Tests:**
  - `tests/fifo_cluster.rs::when_the_primary_leaves_the_secondary_takes_the_group_without_reordering_or_forgetting`

---

### UC-FIF-035

**Case:** On taking over a block, the new primary rebuilds per group the head, the free or busy state (a group with an invisible message in the future enters busy) and the base of the monotonic ID.  
**Level:** C  
**Tests:**
  - `tests/fifo_cluster.rs::when_the_primary_leaves_the_secondary_takes_the_group_without_reordering_or_forgetting`

---

### UC-FIF-036

**Case:** The ack on FIFO **does not delete the row**  
**Then:** it writes `deleteAt` (= ID instant + `fifo.dedup.window`) and deletes the body (`.body` and the in-memory copy) and the delivery metadata; the short row keeps `id`, position, `group_id`, `deduplicationId` and `deleteAt`.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::an_ack_leaves_a_short_row_that_keeps_deduplicating_and_is_invisible_to_everything_else`
  - `src/storage/messages/tests.rs::a_tombstone_keeps_a_short_row_and_drops_the_body`
  - `src/storage/messages/tests.rs::a_tombstone_works_for_a_message_that_had_no_row`

---

### UC-FIF-037

**Case:** If `deleteAt` has already passed at the ack, the row is deleted at once, as on the ordinary queue. The same applies to the message that goes to the dead-letter.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::an_ack_after_the_window_deletes_the_row_at_once`

---

### UC-FIF-038

**Case:** The row with `deleteAt` exists on all nodes, replicated by the ack's register + commit, decided by quorum.  
**Level:** C  
**Tests:**
  - `tests/fifo_cluster.rs::the_ack_line_lives_in_every_node_and_a_new_primary_only_coordinates_once_ready`

---

### UC-FIF-039

**Case:** Each node's sweep deletes the rows expired by the `deleteAt` index every `retention.sweep.interval`, without propagating anything.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::the_sweep_deletes_the_rows_whose_delete_at_passed`
  - `src/storage/messages/tests.rs::sweeping_deletes_only_the_rows_whose_delete_at_passed`

---

### UC-FIF-040

**Case:** The row with `deleteAt` is ignored by the ready list, by the queue and group counters, by `depth`, by the `ttl`, by the `MIN(id)` of `oldestMessageAt`, by the `GET`, by `PUT .../visibility` and by a second ack (which answer as a nonexistent message). Only deduplication and the sweep see it.  
**Level:** U, I  
**Tests:**
  - `src/engine/messages/tests.rs::an_ack_leaves_a_short_row_that_keeps_deduplicating_and_is_invisible_to_everything_else`

---

### UC-FIF-041

**Case:** The ID listing and the block's message stream include the row with `deleteAt`, **without a body**, and the event database writes the `deleteAt` idempotently.  
**Level:** C  
**Tests:**
  - `src/cluster/protocol/tests.rs::the_short_line_of_a_confirmed_fifo_message_travels_without_a_body`
  - `src/storage/messages/tests.rs::the_short_fifo_row_is_listed_with_its_delete_at`
  - `tests/fifo_cluster.rs::the_ack_line_lives_in_every_node_and_a_new_primary_only_coordinates_once_ready`

---

### UC-FIF-042

**Case:** `autoCreate` accepts `fifo=true`, with any `replication.factor` (UC-CNS-037).  
**Level:** I, C  
**Tests:**
  - `tests/fifo.rs::fifo_is_immutable_works_with_auto_create_on_a_single_node`
  - `tests/fifo_cluster.rs::auto_create_accepts_fifo_with_any_replication_factor`

---

### UC-FIF-043

**Case:** A distributor with a FIFO among the destinations keeps the per-group order on each queue (each copy is coordinated by the primary of the destination queue's group).  
**Level:** C  
**Tests:**
  - `src/engine/messages/tests.rs::a_distributor_copy_without_a_group_fails_only_that_fifo_queue`
  - `tests/fifo_cluster.rs::a_distributor_keeps_the_order_by_group_in_a_fifo_target`

---

### UC-FIF-044

**Case:** FIFO metrics and conditions  
**Then:** `taba.fifo.deduplicated`, `taba.fifo.forward` (`ok`, `misdirected`, `error`), `taba.fifo.groups.busy`, event `taba.message.deduplicated`, and the `group-stalled` condition when the head goes past `stats.topics.group-stalled-deliveries` deliveries without an ack.  
**Level:** I, C  
**Tests:**
  - `src/engine/messages/tests/stats_events.rs::a_deduplicated_publication_raises_the_event_and_the_counters`
  - `tests/fifo_cluster.rs::a_publication_from_any_node_is_coordinated_by_the_primary_of_the_group`
  - `tests/topic_stats.rs::group_stalled_fires_when_a_fifo_head_is_delivered_too_often_without_ack`

---

### UC-FIF-045

**Case:** The `noisy-group` condition indicates the hot group of a FIFO.  
**Level:** I  
**Tests:**
  - `tests/topic_stats.rs::noisy_group_points_at_the_hot_group_of_a_fifo_queue`

---

### UC-FIF-048

**Case:** The FIFO queue **during the restoration**
**Then:** it receives messages and does not deliver them until the status is **restored from disk**; the plain queues are not held.
**Level:** C
**Tests:**
  - `src/engine/messages/tests/hold.rs::a_held_fifo_queue_receives_and_does_not_deliver_until_it_is_released`
  - `tests/restore_vote.rs::the_cluster_waits_for_the_expected_nodes_then_the_vote_restores_it_and_releases_the_fifo`

---

### UC-FIF-049

**Case:** The **generator of IDs** of the new life
**Then:** it starts above the **watermark** (the largest `id` of the old lives, in the manifest of each one and announced between the nodes): the new `id`s are greater than the old ones and no `id` already returned to a producer changes.
**Level:** C
**Tests:**
  - `src/core/id/tests.rs::a_generator_with_a_floor_never_goes_below_it_and_reports_its_watermark`
  - `src/engine/messages/tests/hold.rs::the_ids_of_the_new_life_start_above_the_watermark_of_the_old_ones`
  - `tests/restore_vote.rs::the_release_discards_what_the_fifo_accepted_that_repeats_a_restored_key_and_ids_start_above_the_watermark`

---

### UC-FIF-050

**Case:** New messages during the restoration
**Then:** they go into the **provisional list** of the group's primary, with a normal `id`, and **nothing is deduplicated**: every publication is accepted, including one that repeats a key.
**Level:** C
**Tests:**
  - `src/engine/messages/tests/hold.rs::while_held_nothing_is_deduplicated_and_the_duplicate_answer_never_comes`
  - `tests/restore_vote.rs::the_release_discards_what_the_fifo_accepted_that_repeats_a_restored_key_and_ids_start_above_the_watermark`

---

### UC-FIF-051

**Case:** The **release**
**Then:** the primary deduplicates the provisional list against the restored keys and inside the list, in `id` order; it discards the duplicates (an ack on the owners with no receipt) and only then releases the delivery.
**Level:** C
**Tests:**
  - `src/engine/messages/tests/hold.rs::the_release_lists_as_duplicates_what_repeats_a_restored_key_or_an_earlier_publication`
  - `tests/restore_vote.rs::the_release_discards_what_the_fifo_accepted_that_repeats_a_restored_key_and_ids_start_above_the_watermark`
  - `src/cluster/protocol/tests.rs::every_request_survives_the_trip_to_http_and_back`

---

### UC-FIF-052

**Case:** The producer of a message that is discarded as a duplicate at the release
**Then:** it had received `duplicate=false` (an accepted exception; PRB-063 for the limit of the window).
**Level:** C
**Tests:**
  - `tests/restore_vote.rs::the_release_discards_what_the_fifo_accepted_that_repeats_a_restored_key_and_ids_start_above_the_watermark`

---

### UC-FIF-053

**Case:** The restored FIFO messages
**Then:** they reach the group's primary by the path of the restoration and stay without delivery until the release; they keep the key before any provisional one.
**Level:** C
**Tests:**
  - `src/engine/messages/tests/hold.rs::the_release_lists_as_duplicates_what_repeats_a_restored_key_or_an_earlier_publication`
  - `tests/restore_vote.rs::the_release_discards_what_the_fifo_accepted_that_repeats_a_restored_key_and_ids_start_above_the_watermark`

---

### UC-FIF-047

**Case:** The `receiptToken` of a FIFO message carries the group position (`{position}-{guid}`)  
**Then:** the ack and the invisibility change, from any node, find the block without knowing the group; a malformed receipt is `409` `message.stale-receipt`.  
**Level:** C  
**Tests:**
  - `tests/fifo_cluster.rs::a_publication_from_any_node_is_coordinated_by_the_primary_of_the_group`

---

### UC-FIF-046

**Case:** On a single node (one-node profile, factor 1) the FIFO works the same  
**Then:** the node is the primary of all groups (no forwarding), the quorum is 1 and `replication.factor` 1 is accepted; on a restart, the key of a live message and that of one acknowledged inside the window still deduplicate (the restoration carries the short rows, PRB-067).  
**Level:** I  
**Tests:**
  - `tests/fifo.rs::fifo_is_immutable_works_with_auto_create_on_a_single_node`
  - `tests/fifo.rs::a_restart_keeps_the_busy_groups_and_the_rows_that_deduplicate`

---


### UC-FIF-054

**Case:** Publish in batch to a FIFO queue: two groups, a repeated item and an item without `groupId`  
**Then:** the items of a group are published in the order of the list (the ids grow and the group delivers them in that order); the repeated one answers `200` with `duplicate: true` and the `id` of the first; the one without a group is `400 validation.group-id-required` alone  
**Level:** I  
**Tests:**
  - `tests/messages_batch.rs::on_a_fifo_queue_a_batch_keeps_the_order_of_each_group_and_deduplicates`

---

### UC-FIF-055

**Case:** A FIFO queue with more deduplication keys in the window than `fifo.dedup.index.max-entries` (default 1,000,000 per topic)  
**Then:** the memory stops at the ceiling and the key left out still deduplicates, found among the topic's messages in memory or in the database (the short row of an acknowledged one) until its window passes; no publication is refused (D89)  
**Level:** U  
**Tests:**
  - `src/engine/messages/tests.rs::above_the_ceiling_the_deduplication_keys_are_looked_up_in_the_topic_and_none_is_lost`
  - `src/config/tests.rs::the_groups_and_the_deduplication_keys_have_a_ceiling_by_default`

---


## GRP: Message groups and fair delivery

### UC-GRP-001

**Case:** The `groupId` is optional; a message without a group belongs to an empty group. A topic where nobody uses `groupId` has a single group and behaves like the simple ready list.  
**Level:** U, I  
**Tests:**
  - `src/engine/messages/index/tests.rs::messages_without_a_group_are_one_group_of_the_empty_name`

---

### UC-GRP-002

**Case:** The `groupId` is immutable, stored with the message (memory or `group_id` column) and returned on the `GET`; in the dead-letter the message keeps the group.  
**Level:** I  
**Tests:**
  - `tests/messages.rs::a_noisy_producer_does_not_delay_a_small_one_over_http`

---

### UC-GRP-003

**Case:** On an ordinary queue the group does **not** order or serialize delivery  
**Then:** two messages of the same group can be in flight at the same time.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::a_small_group_is_delivered_before_the_big_one_is_exhausted`
  - `tests/messages.rs::a_noisy_producer_does_not_delay_a_small_one_over_http`

---

### UC-GRP-004

**Case:** Each owner keeps per group the counters of **ready** and **in processing**. Publishing  
**Then:** +1 ready. Delivery: ready becomes in processing. Invisibility expiry (and `PUT` with `0`): returns to ready. Ack, expiry by `ttl` and dead-letter deduct.  
**Level:** U  
**Tests:**
  - `src/engine/messages/index/tests.rs::the_counters_follow_publish_delivery_expiry_ack_and_dead_letter`

---

### UC-GRP-005

**Case:** `size = in processing + weight × ready` with the weight of `delivery.fair.ready-weight` (default 0.1). With weight `0` only what is in processing counts; with `1` the whole backlog counts.  
**Level:** U  
**Tests:**
  - `src/engine/messages/index/tests.rs::the_group_size_weighs_ready_messages_by_the_configured_weight`

---

### UC-GRP-006

**Case:** The band is `⌊log2(size)⌋`, and a size smaller than 1 counts as 1  
**Then:** size 1 is band 0, 2 and 3 band 1, 4 to 7 band 2.  
**Level:** U  
**Tests:**
  - `src/engine/messages/index/tests.rs::the_band_is_the_floor_of_log2_with_a_minimum_size_of_one`

---

### UC-GRP-007

**Case:** The refill of the ready list walks the groups from smallest to largest and takes **one** message from each group per round, until the list is full.  
**Level:** U  
**Tests:**
  - `src/engine/messages/index/tests.rs::the_small_group_is_served_before_the_big_one_is_exhausted`

---

### UC-GRP-008

**Case:** The list is ordered by band and, within it, by the accordion. A new message enters at the position of its group's band, ahead of those of larger groups.  
**Level:** U  
**Tests:**
  - `src/engine/messages/index/tests.rs::the_small_group_is_served_before_the_big_one_is_exhausted`

---

### UC-GRP-009

**Case:** On taking an ID, the `GET` checks the group's current band  
**Then:** if it changed since the ID entered the list, the ID is repositioned and the next one is considered.  
**Level:** U  
**Tests:**
  - `src/engine/messages/index/tests.rs::the_band_is_checked_again_at_every_pick`

---

### UC-GRP-010

**Case:** Observable effect  
**Then:** a group with 10 thousand messages and another with 5 messages published together: the 5 of the small group are delivered before the large one is exhausted.  
**Level:** I  
**Tests:**
  - `src/engine/messages/index/tests.rs::the_small_group_is_served_before_the_big_one_is_exhausted`
  - `src/engine/messages/tests.rs::a_small_group_is_delivered_before_the_big_one_is_exhausted`
  - `tests/messages.rs::a_noisy_producer_does_not_delay_a_small_one_over_http`

---

### UC-GRP-011

**Case:** Guaranteed progress  
**Then:** every `delivery.fair.normal-every` deliveries (default 10), one takes the oldest message of the list, of any group; the large group never waits without limit. With `0`, the guarantee is turned off.  
**Level:** U, I  
**Tests:**
  - `src/engine/messages/index/tests.rs::every_nth_delivery_takes_the_oldest_of_any_group`
  - `src/engine/messages/index/tests.rs::with_normal_every_zero_the_guarantee_is_off`
  - `src/engine/messages/tests.rs::every_nth_delivery_takes_the_oldest_message_so_the_big_group_never_starves`

---

### UC-GRP-012

**Case:** Above `delivery.fair.max-groups`, new groups share a single counter (treated as a single group), which appears in `GroupStats` with `overflow: true` and without `groupId`.  
**Level:** U  
**Tests:**
  - `src/engine/messages/index/tests.rs::groups_above_the_ceiling_share_one_counter`
  - `tests/topic_stats.rs::the_shared_counter_shows_as_overflow_and_an_empty_group_disappears`
  - `tests/fifo.rs::a_restart_keeps_the_busy_groups_and_the_rows_that_deduplicate`
  - `src/config/tests.rs::the_groups_and_the_deduplication_keys_have_a_ceiling_by_default`

---

### UC-GRP-013

**Case:** The per-group counts are derived  
**Then:** rebuilt from the metadata and the `group_id` column when the node takes over blocks or restarts.  
**Level:** C  
**Tests:**

---

### UC-GRP-014

**Case:** On a distributor, the `groupId` is passed on to all the copies.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests/distributor.rs::the_group_and_the_deduplication_key_go_to_every_copy`

---

### UC-GRP-015

**Case:** `GET /metrics/topics/{topic}/groups` returns messages, share, age and rates per `groupId`; `top=N` returns the `N` largest without pagination; `groupId=` returns only that one; a group with no messages and no activity disappears.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests/stats_events.rs::group_snapshots_show_counts_bands_and_the_oldest_of_each_group`
  - `tests/topic_stats.rs::the_groups_route_lists_pages_filters_and_tops_the_groups`
  - `tests/topic_stats.rs::the_shared_counter_shows_as_overflow_and_an_empty_group_disappears`

---

### UC-GRP-016

**Case:** The `noisy-group` condition fires when there are two or more groups and the largest occupies more than `stats.topics.noisy-group-share` of `depth`.  
**Level:** U, I  
**Tests:**
  - `src/engine/messages/stats/tests.rs::noisy_group_needs_two_groups_and_more_than_the_share`
  - `tests/topic_stats.rs::noisy_group_fires_with_two_groups_and_the_largest_over_the_share`

---

### UC-GRP-017

**Case:** The `taba.delivery.fair.wait` metric measures the wait per band  
**Then:** the low bands wait less than the high ones.  
**Level:** I  
**Tests:**
  - `src/engine/messages/stats/tests.rs::the_wait_is_kept_per_band_and_the_last_band_is_15_or_more`
  - `tests/metrics.rs::the_wait_is_measured_per_band_and_small_groups_wait_less`

---


## AUT: Authentication and access tokens

### UC-AUT-001

**Case:** Without a root token (no `root-token` in the secrets folder, no `auth.root-token-file` and no `auth.root-token`), no client route requires anything.  
**Level:** I  
**Tests:**
  - `src/http/auth/tests.rs::without_a_root_token_nothing_matches`
  - `tests/auth.rs::without_a_root_token_nothing_is_required_and_tokens_are_404`

---

### UC-AUT-002

**Case:** With a root token (through the secrets folder, the file or `auth.root-token`), authentication **turns on by itself** and the client routes require `Authorization: Bearer`.  
**Level:** I  
**Tests:**
  - `src/http/auth/tests.rs::an_inline_root_token_matches_only_itself`
  - `tests/auth.rs::with_a_root_token_every_client_route_asks_for_a_valid_one_and_the_401_never_says_why`
  - `tests/secrets.rs::a_node_mounting_the_folder_from_init_turns_authentication_on_by_itself`

---

### UC-AUT-003

**Case:** `auth.enabled=false` forces authentication off, even with the folder mounted.  
**Level:** I  
**Tests:**
  - `tests/auth.rs::auth_disabled_overrides_the_root_token`

---

### UC-AUT-004

**Case:** `auth.enabled=true` without a root token prevents the node from starting; so does a defined `auth.root-token-file` that does not exist.  
**Level:** I  
**Tests:**
  - `src/config/tests.rs::forcing_auth_without_a_root_token_stops_startup`
  - `src/config/tests.rs::a_named_root_token_file_that_does_not_exist_stops_startup`

---

### UC-AUT-005

**Case:** Root token with fewer than 32 characters  
**Then:** the node does not start.  
**Level:** I  
**Tests:**
  - `src/secrets/tests.rs::init_creates_the_certificate_in_tls_and_a_root_token_of_at_least_32_characters`
  - `src/secrets/tests.rs::generated_root_tokens_are_random_and_long_enough`

---

### UC-AUT-006

**Case:** `auth.root-token-file` accepts two lines (the current and the previous) and is re-read every `auth.reload-interval`  
**Then:** changing the secret does not restart the node, both are valid during the swap, and the tokens already created keep working.  
**Level:** I  
**Tests:**
  - `src/http/auth/tests.rs::the_root_token_file_takes_two_lines_and_is_reloaded`
  - `src/http/auth/tests.rs::a_failed_reload_keeps_the_previous_secret`
  - `tests/auth.rs::the_root_token_file_is_reloaded_without_restarting`

---

### UC-AUT-007

**Case:** Without a root token and without `auth.dev-token` authentication is not required.  
**Level:** I  
**Tests:**
  - `tests/auth.rs::without_a_root_token_nothing_is_required_and_tokens_are_404`

---

### UC-AUT-008

**Case:** Without a token, malformed, unknown, revoked or expired  
**Then:** `401` `auth.unauthorized` with `WWW-Authenticate: Bearer`; the response is the same in the five cases (it does not say which).  
**Level:** U, I  
**Tests:**
  - `src/core/token/tests.rs::malformed_tokens_do_not_parse`
  - `src/engine/tokens/tests.rs::every_invalid_token_is_just_none`
  - `src/engine/tokens/tests.rs::an_expired_token_is_refused_and_the_sweep_erases_it`
  - `tests/auth.rs::with_a_root_token_every_client_route_asks_for_a_valid_one_and_the_401_never_says_why`

---

### UC-AUT-009

**Case:** `publish` allows only `POST /topics/{topic}/messages`; `consume` allows `GET`, `PUT .../visibility` and `DELETE` of messages; `create` allows `POST /topics` and `autoCreate` (together with `consume`); `manage` allows `PATCH` and `DELETE` on `/topics/{topic}` **and includes `create`**; `admin` (the tokens and the cluster) includes `manage` and `create`. Each route outside the permission  
**Then:** `403` `auth.forbidden`.  
**Level:** U, I  
**Tests:**
  - `src/core/token/tests.rs::manage_includes_create_and_admin_includes_manage_and_nothing_else_does`
  - `src/http/auth/tests.rs::each_route_asks_for_its_own_permission`
  - `tests/auth.rs::permissions_gate_each_route`

---

### UC-AUT-010

**Case:** `create` only **creates**  
**Then:** changing and removing topics requires `manage` (or `admin`, which includes it).  
**Level:** I  
**Tests:**
  - `src/http/auth/tests.rs::each_route_asks_for_its_own_permission`
  - `tests/auth.rs::permissions_gate_each_route`

---

### UC-AUT-011

**Case:** Every valid token queries `GET /topics` and `GET /topics/{topic}` within its prefixes.  
**Level:** I  
**Tests:**
  - `src/http/auth/tests.rs::each_route_asks_for_its_own_permission`
  - `tests/auth.rs::permissions_gate_each_route`

---

### UC-AUT-012

**Case:** Topic prefixes  
**Then:** the token only reaches topics whose name **starts with** some prefix; a topic outside: `403` `auth.out-of-scope`. Without prefixes, it reaches all.  
**Level:** U, I  
**Tests:**
  - `src/core/token/tests.rs::prefixes_limit_the_topics_a_token_reaches`
  - `tests/auth.rs::prefixes_confine_a_token_to_its_topics_including_the_dead_letter`
  - `tests/volatile.rs::auto_create_stays_inside_the_token_prefixes`

---

### UC-AUT-013

**Case:** `GET /topics` with a prefix token returns only the topics within them.  
**Level:** I  
**Tests:**
  - `tests/auth.rs::prefixes_confine_a_token_to_its_topics_including_the_dead_letter`

---

### UC-AUT-014

**Case:** `POST /topics` with `create` only accepts a name within the prefixes; on a distributor, also each of its distribution `prefixes` (otherwise the token would inject messages into queues out of reach). The `PATCH` of `prefixes` follows the same rule.  
**Level:** I  
**Tests:**
  - `src/http/auth/tests.rs::a_distribution_prefix_must_sit_inside_the_token_prefixes`
  - `tests/auth.rs::a_token_only_creates_inside_its_prefixes_including_the_distribution_prefixes`

---

### UC-AUT-015

**Case:** The dead-letter is reached by the same prefix as the source queue.  
**Level:** I  
**Tests:**
  - `src/core/token/tests.rs::prefixes_limit_the_topics_a_token_reaches`
  - `tests/auth.rs::prefixes_confine_a_token_to_its_topics_including_the_dead_letter`

---

### UC-AUT-016

**Case:** On a distributor, the permission is checked only on it; the copies on the destination queues are not checked again.  
**Level:** I  
**Tests:**
  - `tests/auth.rs::publishing_to_a_distributor_checks_only_the_distributor`

---

### UC-AUT-017

**Case:** The root token has full access (all permissions, no prefixes) and is the only one that uses `/tokens`; in logs and traces it appears as `token.id=root`.  
**Level:** I  
**Tests:**
  - `src/http/auth/tests.rs::root_and_open_reach_everything_and_a_token_only_what_it_has`
  - `tests/auth.rs::creating_a_token_returns_the_secret_once_and_reading_never_does`
  - `tests/auth.rs::only_the_root_and_admin_tokens_manage_tokens`

---

### UC-AUT-018

**Case:** A token with an expired `expiresAt` is refused with `401`; each node ignores it and deletes it in the local sweep (`retention.sweep.interval`), without propagating.  
**Level:** C  
**Tests:**
  - `src/core/token/tests.rs::a_token_expires_at_the_given_instant`
  - `src/engine/tokens/tests.rs::an_expired_token_is_refused_and_the_sweep_erases_it`
  - `tests/auth.rs::an_expired_token_is_a_401`

---

### UC-AUT-020

**Case:** The token format is `tb_<id>.<secret>`, with a GUID v7 `id` and a secret of 256 random bits; the cluster stores only the salted hash of the secret (`SHA-256(salt ‖ secret)`, random salt per token).  
**Level:** U  
**Tests:**
  - `src/core/token/tests.rs::the_token_is_tb_id_dot_a_256_bit_secret`
  - `src/core/token/tests.rs::only_a_salted_hash_is_kept_and_it_verifies_the_secret`
  - `src/core/token/tests.rs::every_token_has_its_own_salt_so_equal_secrets_hash_differently`
  - `src/engine/tokens/tests.rs::creating_returns_the_full_token_once_and_it_authenticates`

---

### UC-AUT-021

**Case:** The complete token and the secret never go to logs or traces; only the `id` (`token.id`). The token `id` is never a metric attribute.  
**Level:** I  
**Tests:**
  - `tests/auth.rs::creating_a_token_returns_the_secret_once_and_reading_never_does`
  - `tests/metrics.rs::auth_requests_are_counted_by_outcome_and_the_token_id_is_never_a_label`

---

### UC-AUT-022

**Case:** `POST /tokens` with the root token  
**Then:** `201` `TokenCreated`, with `Location: /tokens/{id}` and the `token` field (the complete secret), which appears **only here**.  
**Level:** I  
**Tests:**
  - `src/engine/tokens/tests.rs::creating_returns_the_full_token_once_and_it_authenticates`
  - `tests/auth.rs::creating_a_token_returns_the_secret_once_and_reading_never_does`

---

### UC-AUT-023

**Case:** Invalid `POST /tokens` (`permissions` empty or unknown, `name` outside the pattern, invalid prefix or above 20, `expiresAt` in the past)  
**Then:** `400`.  
**Level:** U, I  
**Tests:**
  - `src/engine/tokens/tests.rs::invalid_requests_are_400_with_the_field`
  - `tests/auth.rs::an_invalid_token_request_is_400`

---

### UC-AUT-024

**Case:** `/tokens` with a token that is not the root  
**Then:** `403` `auth.forbidden`. Without a token: `401`.  
**Level:** I  
**Tests:**
  - `src/http/auth/tests.rs::each_route_asks_for_its_own_permission`
  - `tests/auth.rs::only_the_root_and_admin_tokens_manage_tokens`

---

### UC-AUT-025

**Case:** `/tokens` with authentication off  
**Then:** `404` `route.not-found`.  
**Level:** I  
**Tests:**
  - `tests/auth.rs::without_a_root_token_nothing_is_required_and_tokens_are_404`

---

### UC-AUT-026

**Case:** `GET /tokens` is paginated, never returns the secret, accepts `sort` by `id` and `createdAt` (not `name`, which is changeable  
**Then:** `400`) and the `name` filter by fragment.  
**Level:** I  
**Tests:**
  - `src/engine/tokens/tests.rs::listing_is_paginated_by_id_or_creation_and_filters_by_name`
  - `tests/auth.rs::creating_a_token_returns_the_secret_once_and_reading_never_does`
  - `tests/auth.rs::listing_tokens_is_paginated_filtered_and_refuses_sorting_by_name`

---

### UC-AUT-027

**Case:** `GET /tokens/{id}`  
**Then:** `200` `Token`, or `404` `token.not-found`.  
**Level:** I  
**Tests:**
  - `tests/auth.rs::creating_a_token_returns_the_secret_once_and_reading_never_does`
  - `tests/auth.rs::patching_and_revoking_tokens`

---

### UC-AUT-028

**Case:** `PATCH /tokens/{id}` changes only `name` and `expiresAt` (`null` removes the deadline); permissions and prefixes are immutable (`400` `validation.immutable-field`).  
**Level:** I  
**Tests:**
  - `src/engine/tokens/tests.rs::patch_changes_only_the_name_and_the_expiry`
  - `tests/auth.rs::patching_and_revoking_tokens`

---

### UC-AUT-029

**Case:** `DELETE /tokens/{id}`  
**Then:** `204`; the following calls with the token answer `401`, on **all** nodes, from the commit; a second `DELETE`: `404`.  
**Level:** I, C  
**Tests:**
  - `src/engine/tokens/tests.rs::revoking_makes_the_token_unknown_and_a_second_revoke_is_404`
  - `tests/auth.rs::patching_and_revoking_tokens`

---

### UC-AUT-032

**Case:** Each token is a row of the `tokens` table of `_node.db`, written at the commit on each node, with the salt and the hash of the secret (never the secret).  
**Level:** I, C  
**Tests:**
  - `src/engine/tokens/tests.rs::a_failed_write_leaves_no_visible_token`
  - `src/engine/tokens/tests.rs::the_store_keeps_the_tokens_that_were_created`
  - `src/storage/tokens/tests.rs::tokens_are_rows_of_the_node_db_with_the_hash_and_the_salt`
  - `src/storage/tokens/tests.rs::the_secret_is_never_in_the_database_file`

---

### UC-AUT-035

**Case:** The operations routes (on the operations port) and the cluster ones do not use the access token.  
**Level:** I  
**Tests:**
  - `tests/auth.rs::the_operations_routes_do_not_use_the_access_token`

---

### UC-AUT-036

**Case:** Events  
**Then:** token created, changed and revoked (`info`, with the `id`); call refused by `401`/`403` (`warn`, sampled at volume). `taba.auth.requests` counts by `outcome` (`ok`, `unauthorized`, `forbidden`) and `taba.auth.tokens` shows how many the node knows.  
**Level:** I  
**Tests:**
  - `tests/metrics.rs::auth_requests_are_counted_by_outcome_and_the_token_id_is_never_a_label`
  - `tests/metrics.rs::without_authentication_there_are_no_auth_series`

---

### UC-AUT-037

**Case:** A valid token calls a route it has no permission for  
**Then:** `403 auth.forbidden` carries `required`: `root` for the root-only routes, the name of the permission (`manage`, `admin`...) for the others; the other errors have no such field.  
**Level:** U, I  
**Tests:**
  - `src/core/error/tests.rs::a_forbidden_error_says_what_was_missing_and_other_errors_leave_the_field_out`
  - `tests/nodes_api.rs::a_forbidden_answer_says_what_the_token_lacked`

---

### UC-AUT-038

**Case:** `GET /auth/me`  
**Then:** Any valid token gets its `id`, `name`, `permissions`, `topicPrefixes`, `expiresAt` and `root: false`; the root token gets `root: true` and every permission; without a token, `401`.  
**Level:** I  
**Tests:**
  - `tests/nodes_api.rs::auth_me_says_who_the_token_is_and_what_it_can_do`

---

### UC-AUT-039

**Case:** What a token that is not the root may see: `GET /nodes`, `GET /stats/topics`, `/stats/topics/{topic}` and `/groups`  
**Then:** `GET /nodes` lists the nodes without addresses; the statistics list only has the topics within the token's prefixes and `/stats/topics/{topic}` outside them is `403 auth.out-of-scope`; the cluster and node routes ask for the root token.  
**Level:** U, I  
**Tests:**
  - `src/http/auth/tests.rs::the_monitoring_routes_split_between_any_token_and_the_root_token`
  - `tests/nodes_api.rs::any_valid_token_lists_the_nodes_and_sees_the_statistics_of_its_prefixes`

---


### UC-AUT-040

**Case:** On the client port the probes are open and `/metrics` takes any valid token  
**Then:** `GET /health/live` and `GET /health/ready` answer without a token; `GET /metrics` answers `401` without a token or with an invalid one and `200` with any valid token (no particular permission); the rest of the operations routes do not exist there (`404`). On the operations port `/metrics` needs no token.  
**Level:** I  
**Tests:**
  - `tests/auth.rs::on_the_client_port_the_probes_are_open_and_the_metrics_take_any_valid_token`
  - `tests/auth.rs::a_node_in_drain_still_shows_its_metrics_to_any_valid_token`

---

### UC-AUT-041

**Case:** Every route of the client document has its requirement decided in the authorization table
**Then:** a route is matched by the template it is registered with, and the documents register it with the template they show; every documented route, but the probes (open on purpose), has an entry in `need()`, so renaming a path parameter cannot make a route skip its permission.
**Level:** U
**Tests:**
  - `src/http/auth/tests.rs::every_route_of_the_client_document_has_its_requirement_decided`

---

## LIM: Rate limit and client IP

### UC-LIM-001

**Case:** Publishing, consumption or administrative limit exceeded  
**Then:** `429` `rate-limit.exceeded` with `Retry-After`.  
**Level:** I  
**Tests:**
  - `src/http/ratelimit/tests.rs::the_retry_after_is_the_wait_for_a_whole_token`
  - `src/http/ratelimit/tests.rs::a_category_without_a_rate_is_unlimited`
  - `tests/ratelimit.rs::exceeding_a_category_gives_429_with_retry_after_and_only_that_category`
  - `tests/ratelimit.rs::admin_and_consume_have_their_own_counters`
  - `tests/ratelimit.rs::without_configured_rates_nothing_is_limited`

---

### UC-LIM-002

**Case:** The categories are independent  
**Then:** publishing (`POST .../messages`), consumption (`GET`, `PUT .../visibility`, `DELETE` of a message) and administrative (`/topics`, `/tokens`). Exceeding one does not affect the others.  
**Level:** I  
**Tests:**
  - `src/http/ratelimit/tests.rs::categories_and_clients_count_separately`
  - `src/http/ratelimit/tests.rs::routes_are_classified_by_category_and_the_probes_are_exempt`
  - `tests/ratelimit.rs::exceeding_a_category_gives_429_with_retry_after_and_only_that_category`
  - `tests/ratelimit.rs::admin_and_consume_have_their_own_counters`

---

### UC-LIM-003

**Case:** The limit is rate plus burst (`ratelimit.burst`)  
**Then:** short peaks within the burst are not rejected.  
**Level:** U, I  
**Tests:**
  - `src/http/ratelimit/tests.rs::a_burst_is_absorbed_and_then_the_rate_applies`
  - `src/http/ratelimit/tests.rs::without_a_burst_the_capacity_is_one_second_of_the_rate`
  - `src/http/ratelimit/tests.rs::tokens_never_pile_up_past_the_burst`
  - `tests/ratelimit.rs::exceeding_a_category_gives_429_with_retry_after_and_only_that_category`

---

### UC-LIM-004

**Case:** With a valid token (including the root), the counter key is the token `id` in each category, even changing IP; a `403` also counts on the token.  
**Level:** I  
**Tests:**
  - `tests/auth.rs::the_rate_limit_counts_by_token_when_valid_and_by_ip_otherwise`

---

### UC-LIM-005

**Case:** Without a valid token (authentication off, `401`, operations routes), the key is the client IP. Trying to guess tokens is not left without a limit.  
**Level:** I  
**Tests:**
  - `src/http/ratelimit/tests.rs::idle_counters_are_dropped_when_the_map_grows`
  - `tests/auth.rs::the_rate_limit_counts_by_token_when_valid_and_by_ip_otherwise`
  - `tests/ratelimit.rs::without_a_token_the_counter_is_per_client_ip_from_the_headers`

---

### UC-LIM-006

**Case:** Authentication comes before the rate limit, and a token only becomes a key **after being validated** (nobody exhausts another's limit by citing its `id`).  
**Level:** U, I  
**Tests:**
  - `tests/auth.rs::the_rate_limit_counts_by_token_when_valid_and_by_ip_otherwise`

---

### UC-LIM-007

**Case:** All tokens have the same limit; there is no per-token limit.  
**Level:** I  
**Tests:**
  - `tests/auth.rs::the_rate_limit_counts_by_token_when_valid_and_by_ip_otherwise`

---

### UC-LIM-009

**Case:** `/health/live`, `/health/ready`, `/metrics` and `/health/cluster?scope=node` never answer `429`.  
**Level:** I  
**Tests:**
  - `src/http/ratelimit/tests.rs::routes_are_classified_by_category_and_the_probes_are_exempt`
  - `tests/ratelimit.rs::probes_are_exempt_and_the_cluster_query_has_its_own_category`

---

### UC-LIM-010

**Case:** `/health/cluster?scope=cluster` and `/metrics/topics` have their own category (`ratelimit.ops.rps`, per IP, with the same burst).  
**Level:** I  
**Tests:**
  - `src/http/ratelimit/tests.rs::routes_are_classified_by_category_and_the_probes_are_exempt`
  - `tests/ratelimit.rs::probes_are_exempt_and_the_cluster_query_has_its_own_category`

---

### UC-LIM-011

**Case:** The client IP comes from the first address of the first present header of `client-ip.headers` (default `X-Forwarded-For`), only if the connection comes from `client-ip.trusted-proxies` (empty  
**Then:** accepts from any origin). Absent or invalid header: the connection address applies.  
**Level:** U, I  
**Tests:**
  - `src/http/client_ip/tests.rs::the_first_address_of_the_first_present_header_wins`
  - `src/http/client_ip/tests.rs::a_missing_or_invalid_header_falls_back_to_the_connection`
  - `src/http/client_ip/tests.rs::addresses_with_a_port_and_ipv6_are_understood`
  - `src/http/client_ip/tests.rs::headers_are_only_trusted_from_the_trusted_proxies`
  - `tests/ratelimit.rs::without_a_token_the_counter_is_per_client_ip_from_the_headers`
  - `tests/ratelimit.rs::the_headers_only_count_from_the_trusted_proxies`

---

### UC-LIM-012

**Case:** With `client-ip.headers.enabled=false` the connection address always applies.  
**Level:** U, I  
**Tests:**
  - `src/http/client_ip/tests.rs::disabled_headers_always_use_the_connection`
  - `tests/ratelimit.rs::with_the_headers_disabled_a_forged_one_does_not_escape_the_limit`
  - `tests/ratelimit.rs::the_allowed_ips_trust_a_forwarded_ip_only_from_a_trusted_proxy`

---

### UC-LIM-013

**Case:** `operations.allowed-ips` checks the connection's address; the IP in a header only counts if the connection comes from a proxy of `client-ip.trusted-proxies`, never with the list empty (PRB-015).  
**Level:** I  
**Tests:**

---

### UC-LIM-015

**Case:** `taba.ratelimit.rejected` counts the rejections by `category` (`publish`, `consume`, `admin`, `ops`) and `key` (`token` or `ip`).  
**Level:** I  
**Tests:**
  - `tests/metrics.rs::rate_limit_rejections_are_counted_by_category_and_key_and_metrics_is_exempt`

---


## PAG: Pagination

### UC-PAG-001

**Case:** The response is `Page<T>`  
**Then:** `items` and, if there are more, `nextCursor`; **on the last page `nextCursor` does not exist**.  
**Level:** I  
**Tests:**
  - `tests/topics.rs::pages_carry_next_cursor_only_when_there_is_more_and_bad_params_are_400`

---

### UC-PAG-002

**Case:** `limit` out of range  
**Then:** `400` `validation.out-of-range`. Malformed `cursor`: `400` `validation.invalid-cursor`.  
**Level:** U, I  
**Tests:**
  - `src/core/pagination/tests.rs::malformed_cursor_is_invalid_cursor`
  - `src/core/pagination/tests.rs::limit_must_be_between_one_and_the_maximum`
  - `src/engine/topics/tests.rs::a_cursor_only_works_with_the_sort_and_filter_that_made_it`
  - `tests/topics.rs::pages_carry_next_cursor_only_when_there_is_more_and_bad_params_are_400`

---

### UC-PAG-003

**Case:** Walking all the pages returns every item that existed during the whole walk, **without repeating**.  
**Level:** I  
**Tests:**
  - `tests/topics.rs::walking_the_pages_returns_everything_once_and_cursors_are_stable_and_bound_to_the_query`

---

### UC-PAG-005

**Case:** Cursor used with a `sort` or filters different from those that generated it  
**Then:** `400` `validation.invalid-cursor`.  
**Level:** U, I  
**Tests:**
  - `src/engine/topics/tests.rs::a_cursor_only_works_with_the_sort_and_filter_that_made_it`
  - `tests/topics.rs::walking_the_pages_returns_everything_once_and_cursors_are_stable_and_bound_to_the_query`

---

### UC-PAG-006

**Case:** Repeating a cursor returns the same page while the data does not change, and the cursor does not expire.  
**Level:** I  
**Tests:**
  - `tests/topics.rs::walking_the_pages_returns_everything_once_and_cursors_are_stable_and_bound_to_the_query`

---

### UC-PAG-007

**Case:** The order is total and stable  
**Then:** every ordering ends in a unique, immutable field (name or `id`); `sort=-createdAt` means `(createdAt desc, id asc)`; items with the same `createdAt` are not lost between pages.  
**Level:** U, I  
**Tests:**
  - `src/engine/topics/tests.rs::walking_every_page_returns_each_item_once_even_with_equal_creation_times`

---

### UC-PAG-008

**Case:** There is no `page`, `offset` or `total`.  
**Level:** I  
**Tests:**
  - `tests/topics.rs::pages_carry_next_cursor_only_when_there_is_more_and_bad_params_are_400`

---

### UC-PAG-009

**Case:** `GET /metrics/topics` does not accept `sort` (`400`) and always paginates by name.  
**Level:** I  
**Tests:**
  - `tests/topic_stats.rs::pages_by_name_and_validates_the_parameters`

---

## CNV: Common API conventions (format, headers, errors, status)

### UC-CNV-001

**Case:** JSON in UTF-8, fields in `camelCase`, enumerations in lowercase with a hyphen, RFC 3339 dates in UTC with milliseconds (`2026-10-06T12:00:00.000Z`), durations in integer seconds, sizes in bytes, lowercase GUID v7 identifiers.  
**Level:** U, I  
**Tests:**
  - `src/core/id/tests.rs::generated_ids_are_lowercase_canonical_v7`
  - `src/core/time/tests.rs::formats_as_rfc3339_utc_with_milliseconds`

---

### UC-CNV-002

**Case:** Absent field = does not apply to the resource; `null` field = applies and has no value of its own (`ttl: null` uses the default).  
**Level:** I  
**Tests:**
  - `src/core/topic/tests.rs::queue_json_has_null_for_defaults_and_distributor_json_omits_queue_fields`

---

### UC-CNV-003

**Case:** Request with a JSON body and a `Content-Type` other than `application/json`  
**Then:** `415` `media.unsupported`. The exception is message publishing, which accepts any media type.  
**Level:** I  
**Tests:**
  - `tests/topics.rs::a_json_route_with_another_content_type_is_415`

---

### UC-CNV-004

**Case:** `X-Request-Id` of 1 to 128 characters of `A-Za-z0-9_-.:`  
**Then:** returned equal in the response. Without it, the node generates a GUID v7. It is **always** in the response and equal to the `requestId` of the error body.  
**Level:** I  
**Tests:**
  - `src/http/common/tests.rs::client_request_id_is_echoed_in_header_and_error_body`
  - `src/http/common/tests.rs::missing_or_invalid_request_id_is_replaced_by_a_guid_v7`
  - `src/http/common/tests.rs::unknown_route_is_a_404_error_response_with_matching_request_id`
  - `tests/listeners.rs::every_response_carries_the_request_id`

---

### UC-CNV-006

**Case:** Every error response (`4xx` and `5xx`) of a JSON route is `ErrorResponse`  
**Then:** `code` (format `group.reason`), `message`, `requestId` and, when there is more than one problem, `details` (`field`, `code`, `message`). The status goes only in the status line.  
**Level:** U, I  
**Tests:**
  - `src/core/error/tests.rs::codes_follow_group_dot_reason`
  - `src/core/error/tests.rs::error_response_has_no_status_nor_retry_after`
  - `src/core/error/tests.rs::details_carry_field_code_and_message`
  - `src/http/common/tests.rs::unknown_route_is_a_404_error_response_with_matching_request_id`

---

### UC-CNV-007

**Case:** `Retry-After` only in the header (never in the body), on `429`, `503` and `403` for freezing; `WWW-Authenticate: Bearer` on `401`; `Location` on `201`.  
**Level:** I  
**Tests:**
  - `src/http/common/tests.rs::retry_after_goes_only_in_the_header_and_401_asks_for_a_bearer_token`

---

### UC-CNV-008

**Case:** Each catalogue `code` has a fixed HTTP status; the whole catalogue is checked by a table test (code → status).  
**Level:** U  
**Tests:**
  - `src/core/error/tests.rs::every_code_has_the_documented_status`

---

### UC-CNV-009

**Case:** Unknown field in the request  
**Then:** `400` `validation.unknown-field`. Required field missing: `400` `validation.required`, with the field in `details`.  
**Level:** U, I  
**Tests:**
  - `tests/topics.rs::unknown_and_missing_fields_are_400_naming_the_field`

---

### UC-CNV-010

**Case:** `POST`, `PATCH` and `DELETE` that do not expect a body ignore whatever comes; `204` never has a body.  
**Level:** I  
**Tests:**
  - `tests/operations.rs::a_post_that_expects_no_body_ignores_the_one_it_gets`
  - `tests/topics.rs::a_delete_ignores_the_body_it_gets_and_the_204_has_none`

---

### UC-CNV-011

**Case:** The client port answers `404` `route.not-found` to `/cluster/*`; the cluster port answers `404` to anything that is not `/cluster/*`.  
**Level:** I, C  
**Tests:**
  - `tests/listeners.rs::client_port_hides_cluster_routes_and_cluster_port_serves_only_cluster_routes`

---

### UC-CNV-012

**Case:** Unexpected node failure  
**Then:** `500` `internal.error` with `ErrorResponse`.  
**Level:** U, I  
**Tests:**
  - `src/http/common/tests.rs::a_panic_in_a_handler_becomes_500_internal_error`

---


### UC-CNV-014

**Case:** An error inside a partial result (`200` of the distributor) carries `error` with `code` and `message`, **without status**  
**Then:** the item's status is that of the `code` in the catalogue.  
**Level:** I  
**Tests:**
  - `tests/messages.rs::a_distributor_copies_to_matching_queues_and_reports_each_one`

---

### UC-CNV-016

**Case:** `Accept: application/openmetrics-text` on `/metrics` asks for OpenMetrics; the default is Prometheus text.  
**Level:** I  
**Tests:**
  - `tests/metrics.rs::metrics_is_the_prometheus_text_of_this_node_only`

---

### UC-CNV-017

**Case:** The reused DTOs `Ack`, `StreamEnd` and `ConditionEntry` have the fields and types defined in 06d §8.3.7 (the `severity` of `ConditionEntry` only takes `info`, `warning` or `critical`).  
**Level:** U  
**Tests:**
  - `src/cluster/health/tests.rs::a_condition_entry_has_a_name_and_a_severity_of_the_document`
  - `src/cluster/protocol/dto_tests.rs::the_ack_and_the_stream_end_have_the_fields_and_types_of_the_document`
**Note:** `Severity` today only has `warning` and `critical`: no condition produces `info`.

---

### UC-CNV-018

**Case:** Each port serves the OpenAPI document of its API and an interface, without a token
**Then:** `GET /openapi/client.json` and `/docs` on `api.port`, `GET /openapi/monitoring.json` and `/docs` on `operations.port`, open even with authentication on; each port has only its own document (`404` for the other); the interface is embedded (nothing loaded from the internet); the document lists only the routes the node has (no `/tokens` without authentication, no `/metrics` with Prometheus off) and is the one `taba openapi` prints. Every operation has an `operationId`, a tag and responses, every error answer is an `ErrorResponse` (the probes, a `HealthResponse`), and the probes need no token where the rest does.
**Level:** I, U
**Tests:**
  - `tests/openapi.rs::each_port_serves_its_own_document_and_an_interface_without_a_token`
  - `tests/openapi.rs::the_document_only_lists_the_routes_the_node_has`
  - `tests/openapi.rs::every_operation_is_identified_described_and_has_its_security_decided`
  - `tests/openapi.rs::the_documentation_of_the_monitoring_port_follows_its_ip_filter`

---

### UC-CNV-019

**Case:** The answers a node really gives are the ones the documents describe
**Then:** for each route exercised (topics, messages with JSON, text and binary bodies and a distributor, tokens, who the caller is, the nodes, the cluster, the statistics, the probes and the monitoring routes) the status is listed in the document and the JSON body matches the schema documented for that status; the check itself refuses a body that does not match and a status that is not listed.
**Level:** I
**Tests:**
  - `tests/openapi.rs::the_answers_of_the_client_api_match_the_document`
  - `tests/openapi.rs::the_answers_of_the_tokens_routes_match_the_document`
  - `tests/openapi.rs::the_answers_of_the_monitoring_port_match_the_document`
  - `tests/openapi.rs::the_check_refuses_a_body_that_does_not_match_its_schema`
  - `tests/openapi.rs::the_check_refuses_a_status_the_document_does_not_list`

---

### UC-CNV-020

**Case:** The documents in `openapi/` are the ones the server generates
**Then:** `openapi/client.json` and `openapi/monitoring.json` equal what `taba openapi` prints (the `info.version` aside); otherwise the test fails and says how to generate them again.
**Level:** I
**Tests:**
  - `tests/openapi.rs::the_published_documents_are_the_ones_the_server_generates`

---

## CNT: Connectors

### UC-CNT-001

**Case:** The connector offers the nine operations (`createTopic`, `getTopic`, `listTopics`, `updateTopic`, `deleteTopic`, `publish`, `consume`, `ack`, `changeVisibility`), each building the verb, path, query, headers and body of the corresponding route.  
**Level:** K  
**Tests:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::the_nine_operations_build_the_expected_routes`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::create_topic_sends_only_what_was_filled`
  - `connectors/rust/client/src/client/tests.rs::topic_operations_build_the_expected_routes`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::theNineOperationsBuildTheExpectedRoutes`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::createTopicSendsOnlyWhatWasFilled`
  - `connectors/node/test/client.test.js::the nine operations build the expected routes`
  - `connectors/node/test/client.test.js::create topic sends only what was filled`
  - `connectors/python/tests/test_client.py::test_the_nine_operations_build_the_expected_routes`
  - `connectors/python/tests/test_client.py::test_create_topic_sends_only_what_was_filled`
  - `connectors/go/client_test.go::TestTheNineOperationsBuildTheExpectedRoutes`
  - `connectors/go/client_test.go::TestCreateTopicSendsOnlyWhatWasFilled`
  - `connectors/go/client_test.go::TestATopicReadsEveryFieldTheServerReturns`
  - `connectors/php/tests/ClientTest.php::testTheNineOperationsBuildTheExpectedRoutes`
  - `connectors/php/tests/ClientTest.php::testCreateTopicSendsOnlyWhatWasFilled`
  - `connectors/php/tests/RealHttpTest.php::testTheRequestGoesOnTheWireWithTheRightVerbHeadersAndBody`
  - `connectors/ruby/test/client_test.rb::test_the_nine_operations_build_the_expected_routes`
  - `connectors/ruby/test/client_test.rb::test_create_topic_sends_only_what_was_filled`

---

### UC-CNT-002

**Case:** `baseUrl` is required. The defaults are `connectTimeout` 5 s, `requestTimeout` 30 s, `maxAttempts` 3 and `userAgent` `taba-<language>/<version>`.  
**Level:** K  
**Tests:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::config_defaults_and_required_base_url`
  - `connectors/rust/client/src/client/tests.rs::config_defaults_and_required_base_url`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::configDefaultsAndRequiredBaseUrl`
  - `connectors/node/test/client.test.js::config defaults and required base url`
  - `connectors/python/tests/test_client.py::test_config_defaults_and_required_base_url`
  - `connectors/go/client_test.go::TestConfigDefaultsAndRequiredBaseURL`
  - `connectors/php/tests/ClientTest.php::testConfigDefaultsAndRequiredBaseUrl`
  - `connectors/php/tests/RealHttpTest.php::testAnInvalidAddressNeverReachesTheNetwork`
  - `connectors/ruby/test/client_test.rb::test_config_defaults_and_required_base_url`

---

### UC-CNT-003

**Case:** With `token`, all calls carry `Authorization: Bearer`; without it, none carries the header.  
**Level:** K  
**Tests:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::a_token_goes_in_every_call_and_without_it_no_call_carries_authorization`
  - `connectors/rust/client/src/client/tests.rs::headers_carry_the_token_the_agent_and_the_optional_ids`
  - `connectors/rust/client/src/client/tests.rs::without_a_token_no_call_carries_authorization`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::aTokenGoesInEveryCallAndWithoutItNoCallCarriesAuthorization`
  - `connectors/node/test/client.test.js::a token goes in every call and without it no call carries authorization`
  - `connectors/python/tests/test_client.py::test_a_token_goes_in_every_call_and_without_it_no_call_carries_authorization`
  - `connectors/go/client_test.go::TestATokenGoesInEveryCallAndWithoutItNoCallCarriesAuthorization`
  - `connectors/php/tests/ClientTest.php::testATokenGoesInEveryCallAndWithoutItNoCallCarriesAuthorization`
  - `connectors/php/tests/RealHttpTest.php::testTheRequestGoesOnTheWireWithTheRightVerbHeadersAndBody`
  - `connectors/ruby/test/client_test.rb::test_a_token_goes_in_every_call_and_without_it_no_call_carries_authorization`

---

### UC-CNT-004

**Case:** `publish` receives the bytes and the `Content-Type`; `publishRawJson` and `publishText` only choose the `Content-Type`; the options `groupId`, `deduplicationId`, `contentType` and `requestId` become the correct query and headers. The connector does not validate the body.  
**Level:** K  
**Tests:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::publish_sends_raw_bytes_with_content_type_and_query`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::a_distributor_answer_lists_each_copy_and_the_partial_failures`
  - `connectors/rust/client/src/client/tests.rs::publish_sends_raw_bytes_with_content_type_and_query`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::publishSendsRawBytesWithContentTypeAndQuery`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::aDistributorAnswerListsEachCopyAndThePartialFailures`
  - `connectors/node/test/client.test.js::publish sends raw bytes with content type and query`
  - `connectors/node/test/client.test.js::a distributor answer lists each copy and the partial failures`
  - `connectors/python/tests/test_client.py::test_publish_sends_raw_bytes_with_content_type_and_query`
  - `connectors/python/tests/test_client.py::test_a_distributor_answer_lists_each_copy_and_the_partial_failures`
  - `connectors/go/client_test.go::TestPublishSendsRawBytesWithContentTypeAndQuery`
  - `connectors/go/client_test.go::TestADistributorAnswerListsEachCopyAndThePartialFailures`
  - `connectors/php/tests/ClientTest.php::testPublishSendsRawBytesWithContentTypeAndQuery`
  - `connectors/php/tests/ClientTest.php::testADistributorAnswerListsEachCopyAndThePartialFailures`
  - `connectors/php/tests/RealHttpTest.php::testBinaryBodiesGoOutByteForByte`
  - `connectors/ruby/test/client_test.rb::test_publish_sends_raw_bytes_with_content_type_and_query`
  - `connectors/ruby/test/client_test.rb::test_a_distributor_answer_lists_each_copy_and_the_partial_failures`

---

### UC-CNT-005

**Case:** `consume` sends only the values the person informed (`maxMessages`, `visibilityTimeout`, `waitTime`, `autoCreate`, `volatile`, `idleTimeout`, `fifo`, `tags` as `tag.<key>`) and **applies no defaults of its own**.  
**Level:** K  
**Tests:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::consume_sends_only_what_was_given`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::auto_create_parameters_are_left_out_without_auto_create`
  - `connectors/rust/client/src/client/tests.rs::consume_sends_only_what_was_given_and_reads_for_wait_time_plus_ten`
  - `connectors/rust/client/src/client/tests.rs::auto_create_parameters_are_left_out_without_auto_create`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::consumeSendsOnlyWhatWasGiven`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::autoCreateParametersAreLeftOutWithoutAutoCreate`
  - `connectors/node/test/client.test.js::consume sends only what was given`
  - `connectors/node/test/client.test.js::auto create parameters are left out without auto create`
  - `connectors/python/tests/test_client.py::test_consume_sends_only_what_was_given`
  - `connectors/python/tests/test_client.py::test_auto_create_parameters_are_left_out_without_auto_create`
  - `connectors/go/client_test.go::TestConsumeSendsOnlyWhatWasGiven`
  - `connectors/go/client_test.go::TestAutoCreateParametersAreLeftOutWithoutAutoCreate`
  - `connectors/php/tests/ClientTest.php::testConsumeSendsOnlyWhatWasGiven`
  - `connectors/php/tests/ClientTest.php::testAutoCreateParametersAreLeftOutWithoutAutoCreate`
  - `connectors/ruby/test/client_test.rb::test_consume_sends_only_what_was_given`
  - `connectors/ruby/test/client_test.rb::test_auto_create_parameters_are_left_out_without_auto_create`

---

### UC-CNT-006

**Case:** `ack` and `changeVisibility` send the `receiptToken` in the query.  
**Level:** K  
**Tests:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::ack_and_visibility_put_the_receipt_token_in_the_query`
  - `connectors/rust/client/src/client/tests.rs::ack_and_visibility_put_the_receipt_token_in_the_query`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::ackAndVisibilityPutTheReceiptTokenInTheQuery`
  - `connectors/node/test/client.test.js::ack and visibility put the receipt token in the query`
  - `connectors/python/tests/test_client.py::test_ack_and_visibility_put_the_receipt_token_in_the_query`
  - `connectors/go/client_test.go::TestAckAndVisibilityPutTheReceiptTokenInTheQuery`
  - `connectors/php/tests/ClientTest.php::testAckAndVisibilityPutTheReceiptTokenInTheQuery`
  - `connectors/ruby/test/client_test.rb::test_ack_and_visibility_put_the_receipt_token_in_the_query`

---

### UC-CNT-007

**Case:** `listTopics` accepts `limit`, `cursor` and `name`, and offers an iterator over all the pages where the language allows.  
**Level:** K  
**Tests:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::list_all_topics_follows_next_cursor_until_the_last_page`
  - `connectors/rust/client/src/client/tests.rs::list_all_topics_follows_next_cursor_until_the_last_page`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::listAllTopicsFollowsNextCursorUntilTheLastPage`
  - `connectors/node/test/client.test.js::list all topics follows next cursor until the last page`
  - `connectors/python/tests/test_client.py::test_list_all_topics_follows_next_cursor_until_the_last_page`
  - `connectors/go/client_test.go::TestListAllTopicsFollowsNextCursorUntilTheLastPage`
  - `connectors/php/tests/ClientTest.php::testListAllTopicsFollowsNextCursorUntilTheLastPage`
  - `connectors/ruby/test/client_test.rb::test_list_all_topics_follows_next_cursor_until_the_last_page`

---

### UC-CNT-008

**Case:** The read timeout of `consume` is `waitTime + 10 s`, never the `requestTimeout`  
**Then:** a `waitTime` of 20 s with a `requestTimeout` of 30 s does not drop the call.  
**Level:** K  
**Tests:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::the_consume_read_timeout_is_wait_time_plus_ten_seconds_and_not_the_request_timeout`
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::long_polling_waits_on_an_empty_queue_and_returns_as_soon_as_a_message_arrives`
  - `connectors/rust/client/src/client/tests.rs::consume_sends_only_what_was_given_and_reads_for_wait_time_plus_ten`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::theConsumeReadTimeoutIsWaitTimePlusTenSecondsAndNotTheRequestTimeout`
  - `connectors/node/test/client.test.js::the consume read timeout is wait time plus ten seconds and not the request timeout`
  - `connectors/python/tests/test_client.py::test_the_consume_read_timeout_is_wait_time_plus_ten_seconds_and_not_the_request_timeout`
  - `connectors/go/client_test.go::TestTheConsumeReadTimeoutIsWaitTimePlusTenSecondsAndNotTheRequestTimeout`
  - `connectors/php/tests/ClientTest.php::testTheConsumeReadTimeoutIsWaitTimePlusTenSecondsAndNotTheRequestTimeout`
  - `connectors/ruby/test/client_test.rb::test_the_consume_read_timeout_is_wait_time_plus_ten_seconds_and_not_the_request_timeout`

---

### UC-CNT-009

**Case:** A timeout in `consume` is **not** repeated  
**Then:** the connector returns the timeout error (`client.timeout`).  
**Level:** K  
**Tests:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::a_timeout_is_not_repeated_and_is_a_client_side_error`
  - `connectors/rust/client/src/client/tests.rs::a_timeout_after_sending_is_not_repeated`
  - `connectors/rust/client/src/transport/tests.rs::a_silent_server_times_out_after_the_request_was_sent`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::aTimeoutIsNotRepeatedAndIsAClientSideError`
  - `connectors/node/test/client.test.js::a timeout is not repeated and is a client side error`
  - `connectors/python/tests/test_client.py::test_a_timeout_is_not_repeated_and_is_a_client_side_error`
  - `connectors/go/client_test.go::TestATimeoutIsNotRepeatedAndIsAClientSideError`
  - `connectors/php/tests/ClientTest.php::testATimeoutIsNotRepeatedAndIsAClientSideError`
  - `connectors/php/tests/RealHttpTest.php::testATimeoutOfTheRealTransportIsNotRepeated`
  - `connectors/ruby/test/client_test.rb::test_a_timeout_is_not_repeated_and_is_a_client_side_error`

---

### UC-CNT-010

**Case:** `429` and `503` are repeated up to `maxAttempts` waiting for the `Retry-After`; without it, they wait 1 s, 2 s, 4 s.  
**Level:** K  
**Tests:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::retries_429_and_503_waiting_for_retry_after_then_backoff`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::backoff_without_retry_after_is_one_two_four_seconds_up_to_max_attempts`
  - `connectors/rust/client/src/client/tests.rs::retries_429_and_503_waiting_for_retry_after_then_backoff`
  - `connectors/rust/client/src/client/tests.rs::backoff_without_retry_after_is_one_two_four_seconds_up_to_max_attempts`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::retries429And503WaitingForRetryAfterThenBackoff`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::backoffWithoutRetryAfterIsOneTwoFourSecondsUpToMaxAttempts`
  - `connectors/node/test/client.test.js::retries 429 and 503 waiting for retry after then backoff`
  - `connectors/node/test/client.test.js::backoff without retry after is one two four seconds up to max attempts`
  - `connectors/python/tests/test_client.py::test_retries_429_and_503_waiting_for_retry_after_then_backoff`
  - `connectors/python/tests/test_client.py::test_backoff_without_retry_after_is_one_two_four_seconds_up_to_max_attempts`
  - `connectors/go/client_test.go::TestRetries429And503WaitingForRetryAfterThenBackoff`
  - `connectors/go/client_test.go::TestBackoffWithoutRetryAfterIsOneTwoFourSecondsUpToMaxAttempts`
  - `connectors/go/client_test.go::TestRetryMaxWaitStopsBeforeAWaitThatWouldPassIt`
  - `connectors/php/tests/ClientTest.php::testRetries429And503WaitingForRetryAfterThenBackoff`
  - `connectors/php/tests/ClientTest.php::testBackoffWithoutRetryAfterIsOneTwoFourSecondsUpToMaxAttempts`
  - `connectors/php/tests/RealHttpTest.php::testAnErrorResponseBecomesATabaExceptionWithItsHeaders`
  - `connectors/ruby/test/client_test.rb::test_retries_429_and_503_waiting_for_retry_after_then_backoff`
  - `connectors/ruby/test/client_test.rb::test_backoff_without_retry_after_is_one_two_four_seconds_up_to_max_attempts`

---

### UC-CNT-011

**Case:** On a `503` of an operation that creates or deletes a topic, the `409` `topic.already-exists` and the `404` of the repetition count as success.  
**Level:** K  
**Tests:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::after_a_503_a_409_on_create_and_a_404_on_delete_count_as_success`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::without_a_previous_503_a_409_or_404_is_a_plain_error`
  - `connectors/rust/client/src/client/tests.rs::after_a_503_a_409_on_create_and_a_404_on_delete_count_as_success`
  - `connectors/rust/client/src/client/tests.rs::without_a_previous_503_a_409_or_404_is_a_plain_error`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::afterA503A409OnCreateAndA404OnDeleteCountAsSuccess`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::withoutAPrevious503A409OrA404IsAPlainError`
  - `connectors/node/test/client.test.js::after a 503 a 409 on create and a 404 on delete count as success`
  - `connectors/node/test/client.test.js::without a previous 503 a 409 or a 404 is a plain error`
  - `connectors/python/tests/test_client.py::test_after_a_503_a_409_on_create_and_a_404_on_delete_count_as_success`
  - `connectors/python/tests/test_client.py::test_without_a_previous_503_a_409_or_a_404_is_a_plain_error`
  - `connectors/go/client_test.go::TestAfterA503A409OnCreateAndA404OnDeleteCountAsSuccess`
  - `connectors/go/client_test.go::TestWithoutAPrevious503A409OrA404IsAPlainError`
  - `connectors/php/tests/ClientTest.php::testAfterA503A409OnCreateAndA404OnDeleteCountAsSuccess`
  - `connectors/php/tests/ClientTest.php::testWithoutAPrevious503A409OrA404IsAPlainError`
  - `connectors/ruby/test/client_test.rb::test_after_a_503_a_409_on_create_and_a_404_on_delete_count_as_success`
  - `connectors/ruby/test/client_test.rb::test_without_a_previous_503_a_409_or_a_404_is_a_plain_error`

---

### UC-CNT-012

**Case:** `502` and `504` are only repeated on publishing to a FIFO queue; outside it the error rises without repeating.  
**Level:** K  
**Tests:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::gateway_errors_are_only_repeated_when_publishing_to_a_fifo`
  - `connectors/rust/client/src/client/tests.rs::gateway_errors_are_only_repeated_when_publishing_to_a_fifo`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::gatewayErrorsAreOnlyRepeatedWhenPublishingToAFifo`
  - `connectors/node/test/client.test.js::gateway errors are only repeated when publishing to a fifo`
  - `connectors/python/tests/test_client.py::test_gateway_errors_are_only_repeated_when_publishing_to_a_fifo`
  - `connectors/go/client_test.go::TestGatewayErrorsAreOnlyRepeatedWhenPublishingToAFIFO`
  - `connectors/php/tests/ClientTest.php::testGatewayErrorsAreOnlyRepeatedWhenPublishingToAFifo`
  - `connectors/ruby/test/client_test.rb::test_gateway_errors_are_only_repeated_when_publishing_to_a_fifo`

---

### UC-CNT-013

**Case:** Network failure **before** sending the body (connection refused, DNS) is repeated like a `503`; **after** sending the body it is not repeated.  
**Level:** K  
**Tests:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::network_failure_before_sending_is_repeated_and_after_is_not`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::a_real_refused_connection_is_a_network_error_after_the_attempts`
  - `connectors/rust/client/src/client/tests.rs::network_failure_before_sending_is_repeated_and_after_is_not`
  - `connectors/rust/client/src/http/tests.rs::tells_apart_a_connection_closed_before_any_byte_and_after_some`
  - `connectors/rust/client/src/transport/tests.rs::a_refused_connection_is_a_failure_before_sending`
  - `connectors/rust/client/src/transport/tests.rs::a_silent_server_times_out_after_the_request_was_sent`
  - `connectors/rust/client/src/transport/tests.rs::a_connection_dropped_mid_response_is_an_io_failure`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::networkFailureAfterSendingIsNotRepeated`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::aRefusedConnectionIsRepeatedAndThenANetworkError`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::aRefusedConnectionSucceedsWhenTheNodeComesBack`
  - `connectors/node/test/client.test.js::network failure before sending is repeated and after is not`
  - `connectors/node/test/client.test.js::a refused connection is repeated and then succeeds when the node comes back`
  - `connectors/python/tests/test_client.py::test_network_failure_after_sending_is_not_repeated`
  - `connectors/python/tests/test_client.py::test_a_refused_connection_is_repeated_and_then_a_network_error`
  - `connectors/python/tests/test_client.py::test_a_refused_connection_succeeds_when_the_node_comes_back`
  - `connectors/go/client_test.go::TestANetworkFailureAfterSendingIsNotRepeated`
  - `connectors/go/client_test.go::TestARefusedConnectionIsRepeatedAndThenANetworkError`
  - `connectors/go/client_test.go::TestARefusedConnectionSucceedsWhenTheNodeComesBack`
  - `connectors/php/tests/ClientTest.php::testANetworkFailureAfterSendingIsNotRepeated`
  - `connectors/php/tests/ClientTest.php::testARefusedConnectionIsRepeatedAndThenANetworkError`
  - `connectors/php/tests/ClientTest.php::testARefusedConnectionSucceedsWhenTheNodeComesBack`
  - `connectors/php/tests/RealHttpTest.php::testARefusedConnectionIsARetriedNetworkErrorOfTheRealTransport`
  - `connectors/ruby/test/client_test.rb::test_a_network_failure_after_sending_is_not_repeated`
  - `connectors/ruby/test/client_test.rb::test_a_refused_connection_is_repeated_and_then_a_network_error`
  - `connectors/ruby/test/client_test.rb::test_a_refused_connection_succeeds_when_the_node_comes_back`

---

### UC-CNT-014

**Case:** Any `4xx` (except `429`) is never repeated.  
**Level:** K  
**Tests:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::without_a_previous_503_a_409_or_404_is_a_plain_error`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::a_4xx_other_than_429_is_never_repeated`
  - `connectors/rust/client/src/client/tests.rs::without_a_previous_503_a_409_or_404_is_a_plain_error`
  - `connectors/rust/client/src/client/tests.rs::a_4xx_other_than_429_is_never_repeated`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::withoutAPrevious503A409OrA404IsAPlainError`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::a4xxOtherThan429IsNeverRepeated`
  - `connectors/node/test/client.test.js::without a previous 503 a 409 or a 404 is a plain error`
  - `connectors/node/test/client.test.js::a 4xx other than 429 is never repeated`
  - `connectors/python/tests/test_client.py::test_without_a_previous_503_a_409_or_a_404_is_a_plain_error`
  - `connectors/python/tests/test_client.py::test_a_4xx_other_than_429_is_never_repeated`
  - `connectors/go/client_test.go::TestWithoutAPrevious503A409OrA404IsAPlainError`
  - `connectors/go/client_test.go::TestA4xxOtherThan429IsNeverRepeated`
  - `connectors/php/tests/ClientTest.php::testWithoutAPrevious503A409OrA404IsAPlainError`
  - `connectors/php/tests/ClientTest.php::testA4xxOtherThan429IsNeverRepeated`
  - `connectors/ruby/test/client_test.rb::test_without_a_previous_503_a_409_or_a_404_is_a_plain_error`
  - `connectors/ruby/test/client_test.rb::test_a_4xx_other_than_429_is_never_repeated`

---

### UC-CNT-015

**Case:** The message `body` comes out as **bytes**  
**Then:** JSON becomes the JSON text as it came; `text/*` in UTF-8 becomes the string in UTF-8; `bodyEncoding: base64` becomes the decoded bytes.  
**Level:** K  
**Tests:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::messages_come_back_as_bytes_for_json_text_and_base64`
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::text_json_and_binary_bodies_come_back_as_the_same_bytes`
  - `connectors/rust/client/src/client/tests.rs::messages_come_back_as_bytes_for_json_text_and_base64`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::messagesComeBackAsBytesForJsonTextAndBase64`
  - `connectors/node/test/client.test.js::messages come back as bytes for json text and base64`
  - `connectors/python/tests/test_client.py::test_messages_come_back_as_bytes_for_json_text_and_base64`
  - `connectors/go/client_test.go::TestMessagesComeBackAsBytesForJSONTextAndBase64`
  - `connectors/php/tests/ClientTest.php::testMessagesComeBackAsBytesForJsonTextAndBase64`
  - `connectors/ruby/test/client_test.rb::test_messages_come_back_as_bytes_for_json_text_and_base64`

---

### UC-CNT-016

**Case:** The `Message` carries `id`, `contentType`, `receiptToken`, `deliveryCount`, `publishedAt`, `invisibleUntil` and, when present, `groupId`, `deduplicationId`, `deadLetteredAt` and `deadLetterReason`; unknown fields in the response are ignored.  
**Level:** K  
**Tests:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::messages_come_back_as_bytes_for_json_text_and_base64`
  - `connectors/rust/client/src/client/tests.rs::messages_come_back_as_bytes_for_json_text_and_base64`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::messagesComeBackAsBytesForJsonTextAndBase64`
  - `connectors/node/test/client.test.js::messages come back as bytes for json text and base64`
  - `connectors/python/tests/test_client.py::test_messages_come_back_as_bytes_for_json_text_and_base64`
  - `connectors/go/client_test.go::TestMessagesComeBackAsBytesForJSONTextAndBase64`
  - `connectors/php/tests/ClientTest.php::testMessagesComeBackAsBytesForJsonTextAndBase64`
  - `connectors/ruby/test/client_test.rb::test_messages_come_back_as_bytes_for_json_text_and_base64`

---

### UC-CNT-017

**Case:** A single form of error per connector, with `status`, `code`, `message`, `requestId`, `retryAfter` and `details`; network and timeout errors have `status` zero and `code` `client.network` or `client.timeout`.  
**Level:** K  
**Tests:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::a_timeout_is_not_repeated_and_is_a_client_side_error`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::the_error_carries_the_error_response_fields_and_the_headers`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::a_non_json_error_still_reports_a_status_code`
  - `connectors/rust/client/src/client/tests.rs::a_timeout_after_sending_is_not_repeated`
  - `connectors/rust/client/src/client/tests.rs::the_error_carries_the_error_response_fields`
  - `connectors/rust/client/src/client/tests.rs::retry_after_and_request_id_come_from_the_headers_and_a_non_json_error_still_reports`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::aTimeoutIsNotRepeatedAndIsAClientSideError`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::theErrorCarriesTheErrorResponseFieldsAndTheHeaders`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::aNonJsonErrorStillReportsAStatusCode`
  - `connectors/node/test/client.test.js::a timeout is not repeated and is a client side error`
  - `connectors/node/test/client.test.js::the error carries the error response fields and the headers`
  - `connectors/node/test/client.test.js::a non json error still reports a status code`
  - `connectors/python/tests/test_client.py::test_a_timeout_is_not_repeated_and_is_a_client_side_error`
  - `connectors/python/tests/test_client.py::test_the_error_carries_the_error_response_fields_and_the_headers`
  - `connectors/python/tests/test_client.py::test_a_non_json_error_still_reports_a_status_code`
  - `connectors/go/client_test.go::TestATimeoutIsNotRepeatedAndIsAClientSideError`
  - `connectors/go/client_test.go::TestTheErrorCarriesTheErrorResponseFieldsAndTheHeaders`
  - `connectors/go/client_test.go::TestANonJSONErrorStillReportsAStatusCode`
  - `connectors/php/tests/ClientTest.php::testATimeoutIsNotRepeatedAndIsAClientSideError`
  - `connectors/php/tests/ClientTest.php::testTheErrorCarriesTheErrorResponseFieldsAndTheHeaders`
  - `connectors/php/tests/ClientTest.php::testANonJsonErrorStillReportsAStatusCode`
  - `connectors/php/tests/RealHttpTest.php::testAnErrorResponseBecomesATabaExceptionWithItsHeaders`
  - `connectors/ruby/test/client_test.rb::test_a_timeout_is_not_repeated_and_is_a_client_side_error`
  - `connectors/ruby/test/client_test.rb::test_the_error_carries_the_error_response_fields_and_the_headers`
  - `connectors/ruby/test/client_test.rb::test_a_non_json_error_still_reports_a_status_code`

---

### UC-CNT-018

**Case:** The connector sends `Accept: application/json`, `User-Agent` and, if informed, `X-Request-Id` and `traceparent`, and reads `Retry-After` and `X-Request-Id` from the response.  
**Level:** K  
**Tests:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::headers_carry_the_agent_and_the_optional_ids`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::the_error_carries_the_error_response_fields_and_the_headers`
  - `connectors/rust/client/src/client/tests.rs::headers_carry_the_token_the_agent_and_the_optional_ids`
  - `connectors/rust/client/src/client/tests.rs::retry_after_and_request_id_come_from_the_headers_and_a_non_json_error_still_reports`
  - `connectors/rust/client/src/client/tests.rs::the_reply_exposes_the_request_id_header`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::headersCarryTheAgentAndTheOptionalIds`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::theErrorCarriesTheErrorResponseFieldsAndTheHeaders`
  - `connectors/node/test/client.test.js::headers carry the agent and the optional ids`
  - `connectors/node/test/client.test.js::the error carries the error response fields and the headers`
  - `connectors/python/tests/test_client.py::test_headers_carry_the_agent_and_the_optional_ids`
  - `connectors/python/tests/test_client.py::test_the_error_carries_the_error_response_fields_and_the_headers`
  - `connectors/go/client_test.go::TestHeadersCarryTheAgentAndTheOptionalIDs`
  - `connectors/go/client_test.go::TestTheErrorCarriesTheErrorResponseFieldsAndTheHeaders`
  - `connectors/php/tests/ClientTest.php::testHeadersCarryTheAgentAndTheOptionalIds`
  - `connectors/php/tests/ClientTest.php::testTheErrorCarriesTheErrorResponseFieldsAndTheHeaders`
  - `connectors/ruby/test/client_test.rb::test_headers_carry_the_agent_and_the_optional_ids`
  - `connectors/ruby/test/client_test.rb::test_the_error_carries_the_error_response_fields_and_the_headers`

---

### UC-CNT-019

**Case:** HTTP/1.1 with a persistent connection when the HTTP library offers it at no cost; no HTTP/2.  
**Level:** K  
**Tests:**
  - `connectors/rust/client/src/transport/tests.rs::sends_http_1_1_over_a_plain_socket_and_reads_the_reply`

---

### UC-CNT-020

**Case:** Thread safety  
**Then:** the client is safe for concurrent use in Java, C#, Go, Rust and Node; in C, C++, Python, PHP and Ruby, one client per thread applies, and each folder's README says how.  
**Level:** K  
**Tests:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::many_threads_can_use_one_client_at_the_same_time`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::cancelling_the_token_cancels_the_call_without_a_client_error`
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::many_parallel_publishers_share_one_client`
  - `connectors/rust/client/src/client/tests.rs::the_client_is_safe_to_share_between_threads`
  - `connectors/rust/client/src/client/tests.rs::many_threads_can_use_one_client_at_the_same_time`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::manyThreadsCanUseOneClientAtTheSameTime`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::interruptingTheThreadCancelsTheCallWithoutAClientError`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::cancellingTheFutureInterruptsTheAsyncCall`
  - `connectors/node/test/client.test.js::many concurrent calls can use one client at the same time`
  - `connectors/node/test/client.test.js::aborting the signal cancels the call without a client error`
  - `connectors/python/tests/test_client.py::test_many_threads_can_use_one_client_at_the_same_time`
  - `connectors/python/tests/test_client.py::test_cancelling_the_token_cancels_the_call_without_a_client_error`
  - `connectors/python/tests/test_client.py::test_cancelling_the_task_cancels_the_call_in_flight`
  - `connectors/go/client_test.go::TestManyGoroutinesCanUseOneClientAtTheSameTime`
  - `connectors/go/client_test.go::TestCancellingTheContextCancelsTheCallWithoutAClientError`
  - `connectors/php/tests/RealHttpTest.php::testCancellingATokenEndsALongPollingWithoutAClientError`
  - `connectors/ruby/test/client_test.rb::test_many_threads_can_use_one_client_at_the_same_time`
  - `connectors/ruby/test/client_test.rb::test_cancelling_the_token_cancels_the_call_without_a_client_error`

---

### UC-CNT-021

**Case:** The minimal JSON reader passes the common set of documents in `contrato/fixtures/` (escapes, Unicode and surrogate pairs, large numbers, deep nesting, spaces and line breaks, empty values) and delivers the `body` as a text fragment without reserializing.  
**Level:** K  
**Tests:**
  - `connectors/csharp/Taba.Client.Tests/JsonTests.cs::skips_every_kind_of_value`
  - `connectors/csharp/Taba.Client.Tests/JsonTests.cs::rejects_malformed_documents`
  - `connectors/csharp/Taba.Client.Tests/JsonTests.cs::deep_nesting_is_bounded_not_a_stack_overflow`
  - `connectors/csharp/Taba.Client.Tests/JsonTests.cs::object_fields_give_the_raw_text_of_each_value`
  - `connectors/csharp/Taba.Client.Tests/JsonTests.cs::decodes_escapes_unicode_and_surrogate_pairs`
  - `connectors/csharp/Taba.Client.Tests/JsonTests.cs::quote_round_trips_through_decode`
  - `connectors/csharp/Taba.Client.Tests/JsonTests.cs::array_items_split_values_with_nested_commas`
  - `connectors/csharp/Taba.Client.Tests/JsonTests.cs::fields_look_up_typed_values_and_ignore_unknown_ones`
  - `connectors/rust/client/src/json/tests.rs::skips_every_kind_of_value`
  - `connectors/rust/client/src/json/tests.rs::rejects_malformed_documents`
  - `connectors/rust/client/src/json/tests.rs::deep_nesting_is_bounded_not_a_stack_overflow`
  - `connectors/rust/client/src/json/tests.rs::object_fields_give_the_raw_text_of_each_value`
  - `connectors/rust/client/src/json/tests.rs::decodes_escapes_unicode_and_surrogate_pairs`
  - `connectors/rust/client/src/json/tests.rs::quote_round_trips_through_decode`
  - `connectors/rust/client/src/json/tests.rs::array_items_split_values_with_nested_commas`

---

### UC-CNT-022

**Case:** The own base64 (C, C++, Rust) encodes and decodes like the standard one, including with padding (`=`) and arbitrary bytes.  
**Level:** K  
**Tests:**
  - `connectors/rust/client/src/base64/tests.rs::matches_the_rfc_4648_vectors`
  - `connectors/rust/client/src/base64/tests.rs::round_trips_arbitrary_bytes_and_the_png_header`
  - `connectors/rust/client/src/base64/tests.rs::accepts_missing_padding_and_rejects_garbage`

---

### UC-CNT-023

**Case:** No external dependencies beyond the language's standard library (in C, only `libcurl`); in C++ the single header wraps `libtaba`.  
**Level:** K  
**Tests:**
  - `connectors/csharp/Taba.Client.Tests/PackagingTests.cs::the_only_package_is_the_reference_assemblies_for_the_classic_target`
  - `connectors/rust/client/src/client/tests.rs::the_only_dependencies_are_rustls_and_its_root_certificates`

---

### UC-CNT-024

**Case:** The code builds and passes the tests **on the base version and the latest** of the language, without using a feature later than the base version.  
**Level:** K  
**Tests:**
  - `connectors/csharp/Taba.Client.Tests/PackagingTests.cs::the_library_targets_classic_and_modern_dotnet_in_csharp_7_3`

---

### UC-CNT-025

**Case:** Text goes back and forth always in UTF-8, explicitly, whatever the local *charset*.  
**Level:** K  
**Tests:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::publish_sends_raw_bytes_with_content_type_and_query`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::messages_come_back_as_bytes_for_json_text_and_base64`
  - `connectors/csharp/Taba.Client.Tests/JsonTests.cs::quote_round_trips_through_decode`
  - `connectors/rust/client/src/json/tests.rs::quote_round_trips_through_decode`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::publishSendsRawBytesWithContentTypeAndQuery`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::messagesComeBackAsBytesForJsonTextAndBase64`
  - `connectors/node/test/client.test.js::publish sends raw bytes with content type and query`
  - `connectors/node/test/client.test.js::messages come back as bytes for json text and base64`
  - `connectors/python/tests/test_client.py::test_publish_sends_raw_bytes_with_content_type_and_query`
  - `connectors/python/tests/test_client.py::test_messages_come_back_as_bytes_for_json_text_and_base64`
  - `connectors/go/client_test.go::TestPublishSendsRawBytesWithContentTypeAndQuery`
  - `connectors/go/client_test.go::TestMessagesComeBackAsBytesForJSONTextAndBase64`
  - `connectors/php/tests/ClientTest.php::testPublishSendsRawBytesWithContentTypeAndQuery`
  - `connectors/php/tests/ClientTest.php::testMessagesComeBackAsBytesForJsonTextAndBase64`
  - `connectors/ruby/test/client_test.rb::test_publish_sends_raw_bytes_with_content_type_and_query`
  - `connectors/ruby/test/client_test.rb::test_messages_come_back_as_bytes_for_json_text_and_base64`

---

### UC-CNT-026

**Case:** The fixtures of each route check the built request and the reading of a ready-made response  
**Then:** `ErrorResponse`, `Page<T>`, JSON body, text and base64, and the `Retry-After`.  
**Level:** K  
**Tests:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::messages_come_back_as_bytes_for_json_text_and_base64`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::an_invalid_answer_is_an_invalid_response_error_and_not_a_crash`
  - `connectors/rust/client/src/client/tests.rs::messages_come_back_as_bytes_for_json_text_and_base64`
  - `connectors/rust/client/src/http/tests.rs::encodes_a_request_with_host_length_and_close`
  - `connectors/rust/client/src/http/tests.rs::a_get_without_body_has_no_content_length_and_post_without_body_has_zero`
  - `connectors/rust/client/src/http/tests.rs::reads_a_response_with_content_length`
  - `connectors/rust/client/src/http/tests.rs::reads_a_chunked_response_with_extensions_and_trailers`
  - `connectors/rust/client/src/http/tests.rs::reads_until_close_when_there_is_no_length_and_skips_100_continue`
  - `connectors/rust/client/src/http/tests.rs::no_content_has_no_body`
  - `connectors/rust/client/src/http/tests.rs::rejects_malformed_responses`
  - `connectors/rust/client/src/http/tests.rs::builds_a_target_with_encoded_query`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::messagesComeBackAsBytesForJsonTextAndBase64`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::anInvalidAnswerIsAnInvalidResponseErrorAndNotACrash`
  - `connectors/node/test/client.test.js::messages come back as bytes for json text and base64`
  - `connectors/node/test/client.test.js::an invalid answer is an invalid response error and not a crash`
  - `connectors/python/tests/test_client.py::test_messages_come_back_as_bytes_for_json_text_and_base64`
  - `connectors/python/tests/test_client.py::test_an_invalid_answer_is_an_invalid_response_error_and_not_a_crash`
  - `connectors/go/client_test.go::TestMessagesComeBackAsBytesForJSONTextAndBase64`
  - `connectors/go/client_test.go::TestAnInvalidAnswerIsAnInvalidResponseErrorAndNotACrash`
  - `connectors/php/tests/ClientTest.php::testMessagesComeBackAsBytesForJsonTextAndBase64`
  - `connectors/php/tests/ClientTest.php::testAnInvalidAnswerIsAnInvalidResponseErrorAndNotACrash`
  - `connectors/ruby/test/client_test.rb::test_messages_come_back_as_bytes_for_json_text_and_base64`
  - `connectors/ruby/test/client_test.rb::test_an_invalid_answer_is_an_invalid_response_error_and_not_a_crash`

---

### UC-CNT-027

**Case:** The integration scenarios pass against a Taba in development mode  
**Then:** create topic, publish, consume with long polling, ack, invisibility, FIFO queue with a duplicate, distributor with partial failure and a token without permission.  
**Level:** K  
**Tests:**
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::a_topic_can_be_created_read_listed_updated_and_deleted`
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::a_message_is_published_consumed_and_acked_once`
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::text_json_and_binary_bodies_come_back_as_the_same_bytes`
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::the_server_refuses_a_body_that_is_not_the_declared_json`
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::long_polling_waits_on_an_empty_queue_and_returns_as_soon_as_a_message_arrives`
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::an_unacked_message_is_invisible_until_released_and_then_comes_back`
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::a_fifo_queue_reports_a_duplicate_and_keeps_the_order_inside_a_group`
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::a_distributor_copies_to_each_matching_queue_and_a_partial_failure_is_not_an_error`
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::the_shared_queue_created_by_the_script_works_with_the_application_token`
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::a_token_without_the_permission_or_outside_its_prefixes_is_refused`
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::subscribe_handles_and_acks_every_message_until_cancelled`
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::many_parallel_publishers_share_one_client`
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::auto_create_makes_the_queue_on_consume`

---

### UC-CNT-028

**Case:** Each connector declares the version of the API contract it implements, and ignores new fields that the server adds.  
**Level:** K  
**Tests:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::unknown_fields_in_responses_are_ignored_and_the_contract_version_is_declared`
  - `connectors/csharp/Taba.Client.Tests/JsonTests.cs::fields_look_up_typed_values_and_ignore_unknown_ones`
  - `connectors/rust/client/src/client/tests.rs::unknown_fields_in_responses_are_ignored`
  - `connectors/rust/client/src/json/tests.rs::fields_look_up_typed_values_and_ignore_unknown_ones`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::unknownFieldsInResponsesAreIgnoredAndTheContractVersionIsDeclared`
  - `connectors/node/test/client.test.js::unknown fields in responses are ignored and the contract version is declared`
  - `connectors/python/tests/test_client.py::test_unknown_fields_in_responses_are_ignored_and_the_contract_version_is_declared`
  - `connectors/go/client_test.go::TestUnknownFieldsInResponsesAreIgnoredAndTheContractVersionIsDeclared`
  - `connectors/php/tests/ClientTest.php::testUnknownFieldsInResponsesAreIgnoredAndTheContractVersionIsDeclared`
  - `connectors/ruby/test/client_test.rb::test_unknown_fields_in_responses_are_ignored_and_the_contract_version_is_declared`

---

### UC-CNT-029

**Case:** `updateTopic` goes out as a real `PATCH`, without `X-HTTP-Method-Override`, in each connector, and the connector makes no HTTP connection of its own for that verb.  
**Level:** K  
**Tests:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::the_nine_operations_build_the_expected_routes`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::update_topic_is_a_real_patch_without_a_method_override_header`
  - `connectors/csharp/Taba.Client.Tests/PackagingTests.cs::patch_uses_the_http_method_and_never_the_override_header`
  - `connectors/rust/client/src/client/tests.rs::topic_operations_build_the_expected_routes`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::theNineOperationsBuildTheExpectedRoutes`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::updateTopicIsARealPatchWithoutAMethodOverrideHeader`
  - `connectors/node/test/client.test.js::the nine operations build the expected routes`
  - `connectors/node/test/client.test.js::update topic is a real PATCH without a method override header`
  - `connectors/python/tests/test_client.py::test_the_nine_operations_build_the_expected_routes`
  - `connectors/python/tests/test_client.py::test_update_topic_is_a_real_patch_without_a_method_override_header`
  - `connectors/go/client_test.go::TestTheNineOperationsBuildTheExpectedRoutes`
  - `connectors/php/tests/ClientTest.php::testTheNineOperationsBuildTheExpectedRoutes`
  - `connectors/ruby/test/client_test.rb::test_the_nine_operations_build_the_expected_routes`

---

### UC-CNT-030

**Case:** The connector uses the platform's TLS, with no TLS stack of its own (in Rust, `rustls`), requires TLS 1.2 as a minimum (where the library allows configuring) and **never** turns off certificate verification.  
**Level:** K  
**Tests:**
  - `connectors/csharp/Taba.Client.Tests/PackagingTests.cs::tls_is_the_platforms_and_certificate_checks_are_never_turned_off`
  - `connectors/rust/client/src/transport/tests.rs::tls_config_accepts_a_pem_ca_and_rejects_files_without_certificates`

---

### UC-CNT-031

**Case:** The `subscribe(handler)` (long polling, handler call and automatic ack).  
**Level:** K  
**Tests:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::subscribe_acks_only_what_the_handler_accepted_and_stops_on_cancel`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::the_sync_subscribe_blocks_until_cancelled`
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::subscribe_handles_and_acks_every_message_until_cancelled`
  - `connectors/rust/client/src/client/tests.rs::subscribe_acks_only_what_the_handler_accepted_and_stops_on_demand`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::subscribeAcksOnlyWhatTheHandlerAcceptedAndStopsOnClose`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::subscribeEndsWithoutAnErrorWhenClosedDuringTheLongPolling`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::aServerErrorWhileSubscribingEndsTheLoopAndSurfacesInTheCompletion`
  - `connectors/node/test/client.test.js::subscribe acks only what the handler accepted and stops on abort`
  - `connectors/node/test/client.test.js::subscribe ends without an error when aborted during the long polling`
  - `connectors/python/tests/test_client.py::test_subscribe_acks_only_what_the_handler_accepted_and_stops_on_cancel`
  - `connectors/python/tests/test_client.py::test_subscribe_returns_without_an_error_when_cancelled_during_the_long_polling`
  - `connectors/python/tests/test_client.py::test_the_async_subscribe_acks_only_what_the_handler_accepted_and_stops_when_the_task_is_cancelled`
  - `connectors/go/client_test.go::TestSubscribeAcksOnlyWhatTheHandlerAcceptedAndStopsOnCancel`
  - `connectors/go/client_test.go::TestSubscribeReturnsWithoutAnErrorWhenCancelledDuringTheLongPolling`
  - `connectors/php/tests/ClientTest.php::testSubscribeAcksOnlyWhatTheHandlerAcceptedAndStopsOnCancel`
  - `connectors/php/tests/ClientTest.php::testSubscribeReturnsWithoutAnErrorWhenCancelledDuringTheLongPolling`
  - `connectors/ruby/test/client_test.rb::test_subscribe_acks_only_what_the_handler_accepted_and_stops_on_cancel`
  - `connectors/ruby/test/client_test.rb::test_subscribe_returns_without_an_error_when_cancelled_during_the_long_polling`

---

### UC-CNT-032

**Case:** In languages with an async model (C#, Java, Python 3.5+, Node.js, Go and Rust), the nine operations have the async form, with the same request building, the same call retry, the same `consume` timeout and the same errors as the synchronous one. C, C++, PHP and Ruby only have the synchronous one.  
**Level:** K  
**Tests:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::the_async_forms_do_the_same_as_the_sync_ones`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::every_operation_has_a_sync_and_an_async_form`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::theAsyncFormsDoTheSameAsTheSyncOnes`
  - `connectors/node/test/client.test.js::every operation is asynchronous and returns a promise`
  - `connectors/python/tests/test_client.py::test_the_async_forms_do_the_same_as_the_sync_ones`
  - `connectors/python/tests/test_client.py::test_errors_and_retries_are_the_same_in_the_async_client`

---

### UC-CNT-033

**Case:** In languages with platform serialization (C#, Java, Go, Node.js, Python...), `publishJson(topic, object)` serializes the object (default serializer or the one from the configuration) and publishes as `application/json`; ready JSON goes in `publishRawJson`.  
**Level:** K  
**Tests:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::publish_json_serializes_the_object_and_sends_it_as_json`
  - `connectors/rust/client/src/client/handlers/tests.rs::publish_object_serializes_and_sends_json`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::publishJsonSerializesTheObjectAndSendsItAsJson`
  - `connectors/node/test/client.test.js::publish json serializes the object and sends it as json`
  - `connectors/python/tests/test_client.py::test_publish_json_serializes_the_object_and_sends_it_as_json`
  - `connectors/go/client_test.go::TestPublishJSONSerializesTheObjectAndSendsItAsJSON`
  - `connectors/php/tests/ClientTest.php::testPublishJsonSerializesTheValueAndSendsItAsJson`
  - `connectors/ruby/test/client_test.rb::test_publish_json_serializes_the_value_and_sends_it_as_json`

---

### UC-CNT-034

**Case:** `consume(topic, options, handler)` (and `consume<T>`, with the body already deserialized; a body that is not a `T` gives `client.invalid-response` without deleting) delivers each message, with all the properties, to a context with `delete` (default `true`  
**Then:** deletes if the `handler` ends without an error; `false` leaves it in the queue; an error does not delete and rises) and `changeVisibility`; while the `handler` runs, a task renews the invisibility every third of it, and the value changed by the `handler` applies to the following renewals.  
**Level:** K  
**Tests:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::consume_with_a_handler_deletes_by_default_and_keeps_the_message_when_asked_or_when_it_fails`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::consume_with_a_handler_renews_the_visibility_while_it_runs_and_lets_it_change_it`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::consume_of_t_hands_over_the_deserialized_body_and_refuses_a_body_that_is_not_a_t`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::the_sync_consume_with_a_handler_works_like_the_async_one`
  - `connectors/rust/client/src/client/handlers/tests.rs::consume_with_deletes_by_default_keeps_on_request_and_never_after_an_error`
  - `connectors/rust/client/src/client/handlers/tests.rs::consume_with_renews_the_visibility_while_the_handler_runs_and_lets_it_change`
  - `connectors/rust/client/src/client/handlers/tests.rs::change_visibility_in_the_handler_becomes_the_renewal_value`
  - `connectors/rust/client/src/client/handlers/tests.rs::consume_typed_hands_over_the_deserialized_body_and_refuses_a_body_that_is_not_a_t`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::consumeWithAHandlerDeletesByDefaultAndKeepsTheMessageWhenAskedOrWhenItFails`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::consumeWithAHandlerRenewsTheVisibilityWhileItRunsAndLetsItChangeIt`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::aRefusedRenewalMarksTheLeaseAsLostAndTheDeleteIsTolerated`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::consumeOfTHandsOverTheDeserializedBodyAndRefusesABodyThatIsNotAT`
  - `connectors/node/test/client.test.js::consume with a handler deletes by default and keeps the message when asked or when it fails`
  - `connectors/node/test/client.test.js::consume with a handler renews the visibility while it runs and lets it change it`
  - `connectors/node/test/client.test.js::a refused renewal marks the lease as lost and the delete is tolerated`
  - `connectors/node/test/client.test.js::consume json hands over the parsed body and refuses a body that is not json`
  - `connectors/python/tests/test_client.py::test_consume_with_a_handler_deletes_by_default_and_keeps_the_message_when_asked_or_when_it_fails`
  - `connectors/python/tests/test_client.py::test_consume_with_a_handler_renews_the_visibility_while_it_runs_and_lets_it_change_it`
  - `connectors/python/tests/test_client.py::test_a_refused_renewal_marks_the_lease_as_lost_and_the_delete_is_tolerated`
  - `connectors/python/tests/test_client.py::test_consume_json_hands_over_the_parsed_body_and_refuses_a_body_that_is_not_json`
  - `connectors/python/tests/test_client.py::test_the_async_consume_with_renews_the_visibility_and_deletes_when_the_handler_returns`
  - `connectors/go/client_test.go::TestConsumeWithAHandlerDeletesByDefaultAndKeepsTheMessageWhenAskedOrWhenItFails`
  - `connectors/go/client_test.go::TestConsumeWithAHandlerRenewsTheVisibilityWhileItRunsAndLetsItChangeIt`
  - `connectors/go/client_test.go::TestARefusedRenewalMarksTheLeaseAsLostAndTheDeleteIsTolerated`
  - `connectors/php/tests/ClientTest.php::testConsumeWithAHandlerDeletesByDefaultAndKeepsTheMessageWhenAskedOrWhenItFails`
  - `connectors/php/tests/ClientTest.php::testTheHandlerCanChangeTheVisibilityAndATolerated404ofTheDelete`
  - `connectors/php/tests/ClientTest.php::testConsumeJsonHandsOverTheParsedBodyAndRefusesABodyThatIsNotJson`
  - `connectors/ruby/test/client_test.rb::test_consume_with_a_handler_deletes_by_default_and_keeps_the_message_when_asked_or_when_it_fails`
  - `connectors/ruby/test/client_test.rb::test_consume_with_a_handler_renews_the_visibility_while_it_runs_and_lets_it_change_it`
  - `connectors/ruby/test/client_test.rb::test_a_refused_renewal_marks_the_lease_as_lost_and_the_delete_is_tolerated`
  - `connectors/ruby/test/client_test.rb::test_consume_json_hands_over_the_parsed_body_and_refuses_a_body_that_is_not_json`

---

### UC-CNT-035

**Case:** In a language with a dependency injection and options container (C#  
**Then:** `AddTabaClient`), the client is registered as a *singleton* of the interface, with the configuration coming from the options mechanism (code, `appsettings.json` or `Configure`), the container's serializer applies when the configuration does not bring one, and an invalid address fails with `client.invalid-config` when resolving the client.  
**Level:** K  
**Tests:**
  - `connectors/csharp/Taba.Client.Tests/DependencyInjectionTests.cs::add_taba_client_registers_one_singleton_with_the_config_from_code`
  - `connectors/csharp/Taba.Client.Tests/DependencyInjectionTests.cs::add_taba_client_binds_a_configuration_section_and_uses_a_registered_serializer`
  - `connectors/csharp/Taba.Client.Tests/DependencyInjectionTests.cs::add_taba_client_with_a_section_path_reads_the_configuration_only_when_the_client_is_resolved`
  - `connectors/csharp/Taba.Client.Tests/DependencyInjectionTests.cs::an_invalid_base_url_fails_when_the_client_is_resolved_with_client_invalid_config`

---

### UC-CNT-036

**Case:** The OpenMessaging Benchmark driver (`connectors/omb`) creates an OMB topic as a Taba **distributor** named like the topic, with the prefix `<topic>-`, and each subscription as a **queue** `<topic>-<subscription>` created before the first publication; the driver's topic name prefix is `omb`  
**Then:** every subscription receives every message published to the topic, each copy with its own `id`; the driver deletes the queues and the distributor when it closes  
**Level:** K  
**Tests:**
  - `connectors/omb/src/test/java/io/github/rafaelpontani/taba/omb/DriverUnitTest.java::theTopicPrefixIsOmb`
  - `connectors/omb/src/test/java/io/github/rafaelpontani/taba/omb/DriverIntegrationTest.java::everySubscriptionReceivesEveryMessageAndTheTimestampComesBack`

---

### UC-CNT-037

**Case:** Several OMB consumers are created for the same subscription of the driver  
**Then:** they read the same queue and compete for its messages: each message goes to one of them, and none is lost  
**Level:** K  
**Tests:**
  - `connectors/omb/src/test/java/io/github/rafaelpontani/taba/omb/DriverIntegrationTest.java::consumersOfTheSameSubscriptionShareTheMessages`

---

### UC-CNT-038

**Case:** The OMB driver publishes with a message key (or without one) in the `ordering: none` and `ordering: per-key` modes  
**Then:** the key is the `groupId`; with `none` the queue is ordinary and a message without a key has no group; with `per-key` the queue is FIFO, each key is delivered in publication order, and a message without a key takes `p0`..`p<partitions-1>` in rotation. The OMB partition count creates nothing in Taba  
**Level:** K  
**Tests:**
  - `connectors/omb/src/test/java/io/github/rafaelpontani/taba/omb/DriverUnitTest.java::theKeyIsTheGroupWhenThereIsOne`
  - `connectors/omb/src/test/java/io/github/rafaelpontani/taba/omb/DriverUnitTest.java::withoutKeyThereIsNoGroupInAnOrdinaryQueue`
  - `connectors/omb/src/test/java/io/github/rafaelpontani/taba/omb/DriverUnitTest.java::withoutKeyPerKeyRotatesOverThePartitionsAsGroups`
  - `connectors/omb/src/test/java/io/github/rafaelpontani/taba/omb/DriverIntegrationTest.java::perKeyKeepsTheOrderOfEachKey`

---

### UC-CNT-039

**Case:** The OMB asks the driver for the publish time of each message and Taba keeps no attribute besides the body  
**Then:** the producer writes its clock (milliseconds, 8 bytes, big-endian) at the start of the body and the consumer takes it out before calling the OMB callback, which gets the original payload and that time; the body in the server is 8 bytes larger than the OMB payload  
**Level:** K  
**Tests:**
  - `connectors/omb/src/test/java/io/github/rafaelpontani/taba/omb/DriverUnitTest.java::theStampComesOutOfTheBodyWithThePayloadIntact`
  - `connectors/omb/src/test/java/io/github/rafaelpontani/taba/omb/DriverIntegrationTest.java::everySubscriptionReceivesEveryMessageAndTheTimestampComesBack`

---

### UC-CNT-040

**Case:** The OMB driver's YAML has an `ordering` other than `none` or `per-key`, a `consumer.waitTime` outside 0 to 20, or a `producer.inFlight` below 1  
**Then:** the driver refuses to start with an error naming the key  
**Level:** K  
**Tests:**
  - `connectors/omb/src/test/java/io/github/rafaelpontani/taba/omb/DriverUnitTest.java::theConfigurationIsValidated`

---


### UC-CNT-041

**Case:** A connector publishes, acks and changes the invisibility in batch (`publishBatch`, `ackBatch`, `changeVisibilityBatch`), and the OMB driver publishes and acks in batches  
**Then:** one JSON request with the bytes of each body in base64 and the options given; one result per item in order, an item that failed with its code and without an exception; the single calls do not change; the driver sends full batches and the rest after `lingerMs`, and every message arrives  
**Level:** K  
**Tests:**
  - `connectors/rust/client/src/client/tests.rs::the_batches_send_one_json_and_read_one_result_per_item`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::the_batches_send_one_json_and_read_one_result_per_item`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::publishBatchSendsEachBodyInBase64AndReadsOneResultPerItem`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::ackBatchAndChangeVisibilityBatchSendTheReceiptsOfTheMessages`
  - `connectors/node/test/client.test.js::the batches send one JSON and read one result per item`
  - `connectors/python/tests/test_client.py::test_the_batches_send_one_json_and_read_one_result_per_item`
  - `connectors/go/client_test.go::TestTheBatchesSendOneJSONAndReadOneResultPerItem`
  - `connectors/php/tests/ClientTest.php::testTheBatchesSendOneJsonAndReadOneResultPerItem`
  - `connectors/ruby/test/client_test.rb::test_the_batches_send_one_json_and_read_one_result_per_item`
  - `connectors/omb/src/test/java/io/github/rafaelpontani/taba/omb/DriverIntegrationTest.java::aProducerInBatchesDeliversEveryMessageTheFullBatchesAndTheRestByTheLinger`

---

### UC-CNT-042

**Case:** A connector declares a topic with `createOrUpdateTopic` (`create_or_update_topic`, `CreateOrUpdateTopicAsync`...), with or without `recreate` (`if-empty`, `always`)  
**Then:** `PUT /topics/{topic}` with the name in the encoded path and the body of `createTopic` without `name`; `recreate` in the query only when given (another value is `client.invalid-request`, nothing sent); the answer carries the topic and the outcome (`created` on `201`, `updated` on `200`, `recreated` on `201` with `Taba-Topic-Recreated: true`); `409 topic.immutable-mismatch` and `topic.not-empty` are errors with the code; after a `503` the `PUT` is repeated like the other calls, with no `recover` rule; `createTopic` does not change  
**Level:** K  
**Tests:**
  - `connectors/rust/client/src/client/tests.rs::create_or_update_topic_puts_the_body_without_the_name_and_reads_the_outcome`
  - `connectors/rust/client/src/client/tests.rs::create_or_update_topic_fails_with_the_code_and_repeats_after_a_503`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::create_or_update_topic_puts_the_body_without_the_name_and_reads_the_outcome`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::create_or_update_topic_fails_with_the_code_and_repeats_after_a_503`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::createOrUpdateTopicPutsTheBodyWithoutTheNameAndReadsTheOutcome`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::createOrUpdateTopicFailsWithTheCodeAndRepeatsAfterA503`
  - `connectors/node/test/client.test.js::create or update topic puts the body without the name and reads the outcome`
  - `connectors/node/test/client.test.js::create or update topic fails with the code and repeats after a 503`
  - `connectors/python/tests/test_client.py::test_create_or_update_topic_puts_the_body_without_the_name_and_reads_the_outcome`
  - `connectors/python/tests/test_client.py::test_create_or_update_topic_fails_with_the_code_and_repeats_after_a_503`
  - `connectors/python/tests/test_client.py::test_the_async_client_creates_or_updates_and_deletes_only_if_empty`
  - `connectors/go/client_test.go::TestCreateOrUpdateTopicPutsTheBodyWithoutTheNameAndReadsTheOutcome`
  - `connectors/go/client_test.go::TestCreateOrUpdateTopicFailsWithTheCodeAndRepeatsAfterA503`
  - `connectors/php/tests/ClientTest.php::testCreateOrUpdateTopicPutsTheBodyWithoutTheNameAndReadsTheOutcome`
  - `connectors/php/tests/ClientTest.php::testCreateOrUpdateTopicFailsWithTheCodeAndRepeatsAfterA503`
  - `connectors/ruby/test/client_test.rb::test_create_or_update_topic_puts_the_body_without_the_name_and_reads_the_outcome`
  - `connectors/ruby/test/client_test.rb::test_create_or_update_topic_fails_with_the_code_and_repeats_after_a_503`

---

### UC-CNT-043

**Case:** A connector removes a topic only if it is empty (`deleteTopic(name, {ifEmpty: true})`, `delete_topic(name, if_empty=True)`, `DeleteTopicIfEmpty`...)  
**Then:** `DELETE /topics/{topic}?ifEmpty=true`; a queue with messages is the error `409 topic.not-empty` and stays; the `deleteTopic` without the option does not change  
**Level:** K  
**Tests:**
  - `connectors/rust/client/src/client/tests.rs::delete_topic_if_empty_sends_if_empty_and_a_queue_with_messages_is_an_error`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::delete_topic_if_empty_sends_if_empty_and_a_queue_with_messages_is_an_error`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::deleteTopicIfEmptySendsIfEmptyAndAQueueWithMessagesIsAnError`
  - `connectors/node/test/client.test.js::delete topic if empty sends if empty and a queue with messages is an error`
  - `connectors/python/tests/test_client.py::test_the_async_client_creates_or_updates_and_deletes_only_if_empty`
  - `connectors/python/tests/test_client.py::test_delete_topic_if_empty_sends_if_empty_and_a_queue_with_messages_is_an_error`
  - `connectors/go/client_test.go::TestDeleteTopicIfEmptySendsIfEmptyAndAQueueWithMessagesIsAnError`
  - `connectors/php/tests/ClientTest.php::testDeleteTopicIfEmptySendsIfEmptyAndAQueueWithMessagesIsAnError`
  - `connectors/ruby/test/client_test.rb::test_delete_topic_if_empty_sends_if_empty_and_a_queue_with_messages_is_an_error`

### UC-CNT-044

**Case:** The Go connector administers the access tokens (`CreateToken`, `GetToken`, `ListTokens`/`ListAllTokens`, `UpdateToken`, `RevokeToken`), which the Terraform provider uses  
**Then:** `POST` and `GET /tokens` and `GET`, `PATCH` and `DELETE /tokens/{id}`, sending only what was filled in; the secret comes only in the creation answer; `UpdateToken` sends `expiresAt: null` to remove the deadline; a `503 cluster.quorum-unavailable` on the creation is returned without a new attempt (the owner may have created the token, and a second attempt could create another one), while the other `503`s are repeated; a `404` after a `503` on the revocation counts as revoked  
**Level:** K  
**Tests:**
  - `connectors/go/tokens_test.go::TestTheTokenCallsBuildTheExpectedRoutes`
  - `connectors/go/tokens_test.go::TestCreateTokenSendsOnlyWhatWasFilledAndReturnsTheSecret`
  - `connectors/go/tokens_test.go::TestCreateTokenDoesNotRepeatA503WhoseOwnerMayHaveCreatedIt`
  - `connectors/go/tokens_test.go::TestCreateTokenRepeatsA503ThatDidNotReachTheOwner`
  - `connectors/go/tokens_test.go::TestACreationAnswerWithoutTheSecretIsAnInvalidResponse`
  - `connectors/go/tokens_test.go::TestUpdateTokenSendsANullDeadlineAndADate`
  - `connectors/go/tokens_test.go::TestListAllTokensReadsEveryPage`
  - `connectors/go/tokens_test.go::TestAnExpiredOrRevokedTokenIsNotFoundAndARevokeAfterA503Succeeds`

---

### UC-CNT-045

**Case:** The Rust and C# connectors create a stream and publish records to it (`create_stream`/`CreateStreamAsync`, `publish_record`, `publish_records`) ([53-streams.md](53-streams.md))  
**Then:** `POST /topics` with `type: "stream"` and only what was filled in (`partitions`, `ttl`, `maxBytes`, `maxMessageBytes`); a record goes with its key (`groupId`), its headers, its partition and `acks` (`quorum`, `leader`, `none`) in the query; a JSON batch carries the headers and the partition of each item; the answer brings the partition and the offset  
**Level:** K  
**Tests:**
  - `connectors/rust/client/src/client/stream/tests.rs::create_stream_sends_the_type_and_only_what_was_filled_in`
  - `connectors/rust/client/src/client/stream/tests.rs::a_record_goes_with_its_key_headers_partition_and_acks_in_the_query`
  - `connectors/rust/client/src/client/stream/tests.rs::json_batch_items_carry_headers_and_partition`
  - `connectors/csharp/Taba.Client.Tests/StreamTests.cs::create_stream_and_publish_a_record_send_the_type_key_headers_partition_and_acks`

---

### UC-CNT-046

**Case:** The Rust and C# connectors encode Kafka's RecordBatch v2 themselves and have an idempotent producer  
**Then:** `murmur2` and the partition of a key match the Kafka Java client; the batch has the length, the magic, the count, the producer and the sequence where Kafka puts them and a valid CRC-32C; a content type other than JSON goes as the header `taba.content-type`; the idempotent producer asks `POST /topics/{topic}/producers` for its id and numbers its batches per partition, sent as `application/vnd.taba.batch`  
**Level:** K  
**Tests:**
  - `connectors/rust/client/src/client/stream/tests.rs::murmur2_and_the_partition_match_the_kafka_java_client`
  - `connectors/rust/client/src/client/stream/tests.rs::an_encoded_batch_is_a_record_batch_v2_with_a_valid_crc`
  - `connectors/rust/client/src/client/stream/tests.rs::an_idempotent_producer_numbers_its_batches_per_partition`
  - `connectors/csharp/Taba.Client.Tests/StreamTests.cs::murmur2_the_crc_and_the_batch_match_kafka`
  - `connectors/csharp/Taba.Client.Tests/StreamTests.cs::an_idempotent_producer_numbers_its_batches_per_partition`

---

### UC-CNT-047

**Case:** The Rust and C# connectors read a stream: a partition from an offset, or as a member of a consumer group; they commit, move the group, leave it and list the partitions  
**Then:** `partition`, `offset` or `from`, `maxMessages` and `waitTime` in the query of a plain read, which gives the next offset; a group read sends `consumerGroup`, `consumerId`, `autoOffsetReset` and `autoCommit` and gives the partitions the member holds; the commit is the `DELETE` of the record with its `receiptToken` (a record read without a group has nothing to commit); `PUT /topics/{topic}/offsets`, `DELETE /topics/{topic}/leases/{consumerId}` and `GET /topics/{topic}/partitions` (owners, offsets and each group's committed offset and lag)  
**Level:** K  
**Tests:**
  - `connectors/rust/client/src/client/stream/tests.rs::a_plain_read_names_the_partition_and_where_to_start`
  - `connectors/rust/client/src/client/stream/tests.rs::a_group_read_commits_through_the_ack_route_and_moves_the_group`
  - `connectors/rust/client/src/client/stream/tests.rs::the_partitions_list_the_owners_offsets_and_lag`
  - `connectors/csharp/Taba.Client.Tests/StreamTests.cs::reads_commit_reset_leave_and_partitions_use_the_stream_routes`

---

### UC-CNT-048

**Case:** The Go connector sends and reads the `partitions` and `maxBytes` of a stream topic (used by the Terraform provider)  
**Then:** `TopicRequest` and `TopicUpdate` send them only when set (`TopicUpdate.MaxBytes` can be cleared with `null`), and `Topic` reads them back  
**Level:** K  
**Tests:**
  - `connectors/go/client_test.go::TestAStreamTopicSendsAndReadsItsPartitionsAndMaxBytes`

### UC-CNT-049

**Case:** A transaction of a connector is an object put together in memory: one call with everything in it (the messages to settle, the messages to publish with the bytes in base64), born with a GUID v7 of its own; a commit that got `502`, `503`, `504` or no answer is sent again with the same id and the same content, a refusal is not, `committing` is not an error, and the outcome can be asked for by the id ([21-connectors.md](21-connectors.md#transactions))  
**Level:** K  
**Tests:**
  - `connectors/rust/client/src/client/transaction/tests.rs::a_transaction_is_one_call_with_everything_in_it`
  - `connectors/rust/client/src/client/transaction/tests.rs::the_id_is_a_guid_v7_of_now_and_no_two_are_the_same`
  - `connectors/rust/client/src/client/transaction/tests.rs::a_commit_with_no_answer_is_sent_again_with_the_same_id_and_content`
  - `connectors/csharp/Taba.Client.Tests/TransactionTests.cs::a_transaction_is_one_call_with_everything_in_it`
  - `connectors/csharp/Taba.Client.Tests/TransactionTests.cs::the_id_is_a_guid_v7_of_now_and_no_two_are_the_same`
  - `connectors/csharp/Taba.Client.Tests/TransactionTests.cs::a_commit_with_no_answer_is_sent_again_with_the_same_id_and_content`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TransactionTest.java::aTransactionIsOneCallWithEverythingInIt`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TransactionTest.java::theIdIsAGuidV7OfNowAndNoTwoAreTheSame`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TransactionTest.java::aCommitWithNoAnswerIsSentAgainWithTheSameIdAndContent`
  - `connectors/node/test/transaction.test.js::a transaction is one call with everything in it`
  - `connectors/node/test/transaction.test.js::the id of a transaction is a guid v7 of now and no two are the same`
  - `connectors/node/test/transaction.test.js::a commit with no answer is sent again with the same id and content`
  - `connectors/python/tests/test_transaction.py::test_a_transaction_is_one_call_with_everything_in_it`
  - `connectors/python/tests/test_transaction.py::test_the_id_is_a_guid_v7_of_now_and_no_two_are_the_same`
  - `connectors/python/tests/test_transaction.py::test_a_commit_with_no_answer_is_sent_again_with_the_same_id_and_content`
  - `connectors/go/transaction_test.go::TestATransactionIsOneCallWithEverythingInIt`
  - `connectors/go/transaction_test.go::TestTheIDOfATransactionIsAGuidV7OfNowAndNoTwoAreTheSame`
  - `connectors/go/transaction_test.go::TestACommitWithNoAnswerIsSentAgainWithTheSameIDAndContent`
  - `connectors/php/tests/TransactionTest.php::testATransactionIsOneCallWithEverythingInIt`
  - `connectors/php/tests/TransactionTest.php::testTheIdIsAGuidV7OfNowAndNoTwoAreTheSame`
  - `connectors/php/tests/TransactionTest.php::testACommitWithNoAnswerIsSentAgainWithTheSameIdAndContent`
  - `connectors/ruby/test/transaction_test.rb::test_a_transaction_is_one_call_with_everything_in_it`
  - `connectors/ruby/test/transaction_test.rb::test_the_id_is_a_guid_v7_of_now_and_no_two_are_the_same`
  - `connectors/ruby/test/transaction_test.rb::test_a_commit_with_no_answer_is_sent_again_with_the_same_id_and_content`
  - `connectors/ruby/test/transaction_test.rb::test_a_block_commits_at_its_end_and_sends_nothing_when_it_raises`

### UC-CNT-050

**Case:** A handler that uses the transaction of its context sends the acknowledgement of the message in it, with what it published, in one call; with `delete` off the publications go out without the acknowledgement, an error publishes nothing, a `409` reaches whoever called, and a handler that does not use it is acknowledged as always ([21-connectors.md](21-connectors.md#transactions))  
**Level:** K  
**Tests:**
  - `connectors/rust/client/src/client/transaction/tests.rs::a_handler_that_uses_the_transaction_acknowledges_in_it`
  - `connectors/csharp/Taba.Client.Tests/TransactionTests.cs::a_handler_that_uses_the_transaction_acknowledges_in_it`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TransactionTest.java::aHandlerThatUsesTheTransactionAcknowledgesInIt`
  - `connectors/node/test/transaction.test.js::a handler that uses the transaction acknowledges in it`
  - `connectors/python/tests/test_transaction.py::test_a_handler_that_uses_the_transaction_acknowledges_in_it`
  - `connectors/python/tests/test_transaction.py::test_the_asyncio_client_has_the_same_transaction`
  - `connectors/go/transaction_test.go::TestAHandlerThatUsesTheTransactionAcknowledgesInIt`
  - `connectors/php/tests/TransactionTest.php::testAHandlerThatUsesTheTransactionAcknowledgesInIt`
  - `connectors/ruby/test/transaction_test.rb::test_a_handler_that_uses_the_transaction_acknowledges_in_it`

---

## CLI: `taba-cli`, the client command line

### UC-CLI-001

**Case:** The connection comes from the profile; the API commands have no connection option (`--url`, `--token` etc.), only `--profile`, `-o`, `-q` and `--request-id`. The precedence of each field is `TABA_CLI_*` variable, profile and built-in value. There is no `ops-url`: the CLI only uses the client API.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/src/args/tests.rs::reads_values_flags_and_positionals_in_any_order`
  - `connectors/rust/cli/src/args/tests.rs::accepts_equals_attached_short_values_and_a_dash_value`
  - `connectors/rust/cli/src/args/tests.rs::repeated_options_keep_every_value_and_the_last_wins_for_single_reads`
  - `connectors/rust/cli/src/args/tests.rs::double_dash_ends_options_and_a_lone_dash_is_positional`
  - `connectors/rust/cli/tests/commands.rs::without_any_configuration_it_calls_localhost_8080_without_a_token`
  - `connectors/rust/cli/tests/commands.rs::the_default_profile_gives_the_url_and_the_token_from_its_file`

---

### UC-CLI-002

**Case:** The token goes in `Authorization: Bearer`, coming from the profile's `token-file` field (first line) or `token`, or from `TABA_CLI_TOKEN`; without a token, the call goes without the header. `config show` never prints the token.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/src/settings/tests.rs::the_token_comes_from_the_highest_level_and_the_file_wins_a_tie`
  - `connectors/rust/cli/tests/commands.rs::without_any_configuration_it_calls_localhost_8080_without_a_token`
  - `connectors/rust/cli/tests/commands.rs::the_default_profile_gives_the_url_and_the_token_from_its_file`
  - `connectors/rust/cli/tests/commands.rs::the_token_variable_works_without_any_profile`

---

### UC-CLI-003

**Case:** There is no option to turn off certificate verification; the profile's `ca-file` field adds a CA to trust.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/tests/commands.rs::there_is_no_option_to_turn_off_certificate_checks_and_a_missing_ca_file_exits_5`

---

### UC-CLI-004

**Case:** The `json` output is the server's response with no fields added; `table` and `raw` only change the form. `204`s print nothing, and `--quiet` prints nothing on success.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/src/output/tests.rs::json_is_the_servers_answer_indented_and_raw_is_left_alone`
  - `connectors/rust/cli/src/output/tests.rs::table_lists_the_items_of_a_page_with_a_column_per_field`
  - `connectors/rust/cli/src/output/tests.rs::table_of_one_object_is_field_and_value_and_an_empty_list_says_so`
  - `connectors/rust/cli/src/output/tests.rs::long_cells_are_cut`
  - `connectors/rust/cli/tests/commands.rs::json_is_the_server_answer_indented_table_and_raw_change_only_the_form`
  - `connectors/rust/cli/tests/commands.rs::the_output_format_comes_from_the_profile_and_the_flag_overrides_it`
  - `connectors/rust/cli/tests/commands.rs::a_204_prints_nothing_and_quiet_silences_success`
  - `connectors/rust/cli/tests/commands.rs::a_closed_output_pipe_ends_quietly_like_piping_into_head`
  - `connectors/rust/client/src/json/tests.rs::pretty_reindents_without_touching_scalars`

---

### UC-CLI-005

**Case:** The API error goes to standard error with `code`, message and `requestId` (and the `Retry-After` of `429` and `503`), and the exit code is `1`. Wrong usage exits with `2`, connection failure with `3`, timeout with `4` and unreadable file with `5`.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/src/args/tests.rs::rejects_unknown_options_missing_values_and_values_on_flags`
  - `connectors/rust/cli/src/args/tests.rs::numbers_are_checked_without_calling_the_server`
  - `connectors/rust/cli/src/output/tests.rs::api_errors_print_code_message_request_id_details_and_retry_after`
  - `connectors/rust/cli/src/output/tests.rs::with_json_the_error_response_is_printed_as_it_came`
  - `connectors/rust/cli/tests/commands.rs::there_is_no_option_to_turn_off_certificate_checks_and_a_missing_ca_file_exits_5`
  - `connectors/rust/cli/tests/commands.rs::an_unreadable_token_file_exits_5`
  - `connectors/rust/cli/tests/commands.rs::an_api_error_goes_to_stderr_with_code_message_and_request_id_and_exits_1`
  - `connectors/rust/cli/tests/commands.rs::with_json_the_error_response_is_printed_as_it_came_and_retry_after_gets_its_own_line`
  - `connectors/rust/cli/tests/commands.rs::exit_codes_cover_usage_connection_and_timeout`
  - `connectors/rust/cli/tests/commands.rs::the_request_id_flag_goes_in_the_header`

---

### UC-CLI-006

**Case:** `topic create` sends only the options given, with `--tag`, `--prefix` repeatable, and the server refuses what does not apply to the type.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/tests/commands.rs::topic_create_sends_only_the_options_given`
  - `connectors/rust/cli/tests/commands.rs::topic_create_needs_a_valid_type_and_well_formed_numbers_and_tags`
  - `connectors/rust/cli/tests/commands.rs::the_server_refusal_for_a_field_that_does_not_fit_the_type_is_shown`

---

### UC-CLI-007

**Case:** `topic list` passes on `name`, `sort`, `limit` and `cursor`; with `--all` it walks all the pages by `nextCursor` and prints all the items.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/tests/commands.rs::topic_list_passes_name_sort_limit_and_cursor`
  - `connectors/rust/cli/tests/commands.rs::topic_list_all_follows_every_page_and_prints_all_the_items`

---

### UC-CLI-008

**Case:** `topic get` and `topic update`  
**Then:** the `update` sends only what was given, `default` becomes `null` and `--clear-tags` sends the empty map; the immutable fields do not exist as an option.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/tests/commands.rs::topic_get_and_update_send_only_what_was_given`
  - `connectors/rust/cli/tests/commands.rs::immutable_fields_are_not_options_and_an_empty_update_is_a_usage_error`

---

### UC-CLI-009

**Case:** `topic delete` and `token revoke` ask for confirmation on a terminal and, off it, only proceed with `--yes` (without it they exit with `2`).  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/tests/commands.rs::delete_without_yes_refuses_outside_a_terminal`
  - `connectors/rust/cli/tests/commands.rs::in_a_terminal_delete_asks_and_only_yes_goes_on`
  - `connectors/rust/cli/tests/commands.rs::yes_skips_the_question`

---

### UC-CLI-010

**Case:** `publish` accepts the body by argument, by `--file` (raw bytes) or by `--stdin`, with `--content-type` (default `application/json`), `--json`, `--text`, `--group-id` and `--deduplication-id`. Does not validate the body, and `--id-only` prints only the `id`.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/tests/commands.rs::publish_takes_the_body_from_the_argument_the_file_or_stdin`
  - `connectors/rust/cli/tests/commands.rs::publish_wants_exactly_one_body_source_and_one_content_type_choice`
  - `connectors/rust/cli/tests/commands.rs::publish_id_only_and_count`
  - `connectors/rust/cli/tests/commands.rs::publish_does_not_validate_the_body_the_server_does`
  - `connectors/rust/cli/tests/commands.rs::a_distributor_answer_is_printed_whole_even_with_id_only`

---

### UC-CLI-011

**Case:** `publish` does not repeat the call by itself after `502` or `504` outside FIFO; on FIFO the repetition is safe.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/tests/commands.rs::after_a_502_outside_a_fifo_publish_is_not_repeated`
  - `connectors/rust/cli/tests/commands.rs::after_a_502_on_a_fifo_publish_is_repeated_because_the_primary_deduplicates`

---

### UC-CLI-012

**Case:** `consume` sends only the parameters informed (`maxMessages`, `visibilityTimeout`, `waitTime`, `autoCreate` and its parameters) and prints the whole message, with the `receiptToken`. `--exit-empty` exits with `6` when the list comes empty, and `--ack` confirms each delivered message.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/tests/commands.rs::consume_sends_only_the_given_parameters_and_prints_the_whole_message_with_the_receipt`
  - `connectors/rust/cli/tests/commands.rs::the_auto_create_options_need_auto_create`
  - `connectors/rust/cli/tests/commands.rs::consume_raw_prints_only_the_body_one_per_line_and_ack_confirms_each_message`
  - `connectors/rust/cli/tests/commands.rs::exit_empty_returns_6_only_when_nothing_came`
  - `connectors/rust/cli/tests/commands.rs::consume_binary_bodies_come_out_decoded_in_raw_mode`

---

### UC-CLI-013

**Case:** `subscribe` consumes in a loop with long polling; with `--exec`, it confirms only if the command exits with `0`, and without it, prints and confirms. `--limit` ends after `n` messages, and `Ctrl+C` ends without confirming the message in progress.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/tests/commands.rs::subscribe_prints_each_message_confirms_it_and_stops_at_the_limit`
  - `connectors/rust/cli/tests/commands.rs::subscribe_exec_runs_the_command_with_the_body_and_confirms_only_on_exit_zero`
  - `connectors/rust/cli/tests/commands.rs::subscribe_keeps_going_when_the_receipt_went_stale_during_processing`

---

### UC-CLI-014

**Case:** `ack` and `visibility` require `--receipt` (and `--seconds` on the second); a stale `receiptToken` returns `message.stale-receipt` (`409`) and exit code `1`.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/tests/commands.rs::ack_and_visibility_need_the_receipt_and_visibility_needs_seconds`
  - `connectors/rust/cli/tests/commands.rs::a_stale_receipt_is_a_409_error_with_exit_1`

---

### UC-CLI-015

**Case:** `token create` sends name, permissions, prefixes and `expiresAt`, and shows the secret only once (`--token-only` prints only it); `token list` and `token get` never show the secret; `token update` changes `name` and `expiresAt` (`none` removes the deadline). Without authentication, the `404 route.not-found` is shown as an error.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/tests/commands.rs::token_create_sends_name_permissions_prefixes_and_expiry`
  - `connectors/rust/cli/tests/commands.rs::token_create_validates_the_permissions_without_the_server`
  - `connectors/rust/cli/tests/commands.rs::token_list_get_and_update_use_the_token_routes`
  - `connectors/rust/cli/tests/commands.rs::without_authentication_the_tokens_routes_answer_404_and_the_cli_says_so`

---

### UC-CLI-016

**Case:** `cluster status` and `node list` use the client API with the profile's token; `cluster status` accepts `--scope`, and the `health` commands do not exist because the CLI never calls the monitoring API.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/src/output/tests.rs::the_cluster_status_table_has_one_row_per_node_and_per_condition`
  - `connectors/rust/cli/tests/commands.rs::cluster_status_goes_through_the_client_api_with_the_token`
  - `connectors/rust/cli/tests/commands.rs::cluster_status_validates_the_scope`
  - `connectors/rust/cli/tests/commands.rs::the_cli_has_no_health_commands_because_it_never_calls_the_monitoring_api`

---

### UC-CLI-017

**Case:** `metrics` (with `--openmetrics` and `--node`), `stats topics`, `stats topic` and `stats groups` go through the client API (`/metrics`, `/nodes/{id}/metrics`, `/stats/topics*`) and pass on `scope`, `tag`, `condition`, `fields`, `groupBy` and pagination.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/tests/commands.rs::metrics_prints_the_text_as_it_came_and_openmetrics_changes_the_accept_header`
  - `connectors/rust/cli/tests/commands.rs::stats_pass_scope_tags_condition_fields_group_by_and_pagination`

---

### UC-CLI-018

**Case:** `drain start`, `drain status` and `drain cancel` act on the node named by the required `--node` option, through `/nodes/{id}/drain` of the client API, and show the `DrainStatus`.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/tests/commands.rs::drain_acts_on_the_node_named_by_the_option_through_the_client_api`
  - `connectors/rust/cli/tests/commands.rs::drain_without_a_node_is_a_usage_error_that_calls_nothing`

---

### UC-CLI-019

**Case:** `version` shows the program version and the contract version; `help <command>` shows the help of each command.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/tests/commands.rs::version_shows_the_program_and_the_contract_version`
  - `connectors/rust/cli/tests/commands.rs::help_lists_the_commands_and_shows_each_one`

---

### UC-CLI-020

**Case:** The Docker image (Alpine) runs `taba-cli` as an unprivileged user, with the `ENTRYPOINT` on the program, and works against Compose.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/tests/packaging.rs::the_dockerfile_builds_a_static_binary_and_runs_it_as_an_unprivileged_user_on_alpine`
  - `connectors/rust/cli/tests/packaging.rs::the_docker_script_offers_the_two_linux_platforms`
  - `connectors/rust/cli/tests/packaging.rs::the_compose_file_has_the_init_container_three_nodes_haproxy_and_the_cli_tool`
  - `connectors/rust/cli/tests/packaging.rs::the_haproxy_example_balances_the_client_api_and_passes_the_cluster_port_through_in_tcp`
  - `connectors/rust/cli/tests/packaging.rs::the_node_image_runs_the_taba_binary_without_privileges`

---

### UC-CLI-021

**Case:** The scripts `build.sh` and `build.ps1` produce the platform binary, and with `--target` the targets of the table in 19b §18.11.8, with `SHA256SUMS`.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/tests/packaging.rs::the_unix_script_covers_the_four_unix_targets_with_checksums_and_a_locked_build`
  - `connectors/rust/cli/tests/packaging.rs::the_windows_script_covers_the_two_windows_targets_with_checksums_and_a_locked_build`
  - `connectors/rust/cli/tests/packaging.rs::the_scripts_do_not_try_to_cross_to_macos_from_another_system`
  - `connectors/rust/cli/tests/packaging.rs::the_windows_binary_does_not_need_the_visual_c_runtime`

---

### UC-CLI-022

**Case:** Without a configuration file and without a variable or profile, `taba-cli` uses `http://127.0.0.1:8080` and no token.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/src/settings/tests.rs::without_file_variables_or_profile_the_built_in_defaults_apply`
  - `connectors/rust/cli/tests/commands.rs::without_any_configuration_it_calls_localhost_8080_without_a_token`

---

### UC-CLI-023

**Case:** The profile file sits in the user's configuration folder (`%APPDATA%\taba\config.yml`, `~/.config/taba/config.yml` or `~/Library/Application Support/taba/config.yml`); `TABA_CLI_CONFIG` changes the path, and on Unix the file is born with permission `0600`. `profile path` prints it.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/src/profile/tests.rs::the_file_lives_in_the_user_config_folder_of_each_system`
  - `connectors/rust/cli/src/profile/tests.rs::taba_cli_config_overrides_the_path`
  - `connectors/rust/cli/tests/commands.rs::profile_path_prints_the_config_file_location`
  - `connectors/rust/cli/tests/commands.rs::the_default_location_follows_the_system_when_the_override_is_absent`

---

### UC-CLI-024

**Case:** `profile add` creates a profile (the first becomes the default; `--default` makes another the default) and refuses, with `2`, a name that already exists or is invalid; `profile set` changes and `--unset` deletes fields; `profile remove` asks for confirmation or `--yes`, and removing the default leaves the file without a default.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/src/profile/tests.rs::the_first_profile_becomes_the_default_and_names_are_validated`
  - `connectors/rust/cli/src/profile/tests.rs::fields_are_validated_when_set`
  - `connectors/rust/cli/src/profile/tests.rs::a_file_with_the_old_ops_url_field_still_loads_and_drops_it_when_written_again`
  - `connectors/rust/cli/src/profile/tests.rs::removing_the_default_leaves_the_file_without_one`
  - `connectors/rust/cli/tests/commands.rs::profile_add_creates_the_file_the_first_profile_is_the_default_and_a_duplicate_exits_2`
  - `connectors/rust/cli/tests/commands.rs::profile_set_changes_fields_and_unset_clears_them`
  - `connectors/rust/cli/tests/commands.rs::profile_remove_asks_outside_yes_and_removing_the_default_leaves_none`

---

### UC-CLI-025

**Case:** `profile default` shows, sets or (with `--none`) removes the default; `profile list` marks the default and the profile in use; `profile show` never prints the token.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/src/profile/tests.rs::removing_the_default_leaves_the_file_without_one`
  - `connectors/rust/cli/src/profile/tests.rs::set_default_needs_an_existing_profile`
  - `connectors/rust/cli/tests/commands.rs::profile_default_shows_sets_and_clears_and_list_marks_default_and_session`
  - `connectors/rust/cli/tests/commands.rs::profile_show_never_prints_the_token`

---

### UC-CLI-026

**Case:** The profile used is that of `--profile`, otherwise that of `TABA_CLI_PROFILE`, otherwise the file's `default`; a `TABA_CLI_*` variable overrides only the field it covers, and a nonexistent profile exits with `2`. `config show` says the origin of each value (variable, profile, default).  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/src/settings/tests.rs::the_profile_is_the_flag_then_the_variable_then_the_file_default`
  - `connectors/rust/cli/src/settings/tests.rs::an_unknown_profile_is_an_error_that_lists_the_known_ones`
  - `connectors/rust/cli/src/settings/tests.rs::a_variable_overrides_only_the_field_it_covers`
  - `connectors/rust/cli/src/settings/tests.rs::an_invalid_variable_value_is_reported_with_its_name`
  - `connectors/rust/cli/tests/commands.rs::the_default_profile_gives_the_url_and_the_token_from_its_file`
  - `connectors/rust/cli/tests/commands.rs::the_profile_flag_beats_the_variable_and_the_variable_overrides_only_its_field`
  - `connectors/rust/cli/tests/commands.rs::an_unknown_profile_is_a_usage_error`
  - `connectors/rust/cli/tests/commands.rs::config_show_tells_where_each_value_came_from`

---

### UC-CLI-027

**Case:** `profile session` writes nothing to disk  
**Then:** prints the lines for the terminal to apply (`TABA_CLI_PROFILE` with a name; the `TABA_CLI_*` variables with fields, which form the temporary profile; the undo with `--clear`), in the syntax of `--shell sh`, `powershell` or `cmd`, with the values escaped.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/src/commands/profile/tests.rs::session_lines_for_a_saved_profile_and_for_loose_fields`
  - `connectors/rust/cli/src/commands/profile/tests.rs::clearing_unsets_the_profile_and_every_field_variable`
  - `connectors/rust/cli/src/commands/profile/tests.rs::values_are_escaped_for_the_chosen_shell`
  - `connectors/rust/cli/src/commands/profile/tests.rs::shell_names_are_checked`
  - `connectors/rust/cli/tests/commands.rs::profile_session_prints_lines_and_writes_nothing`
  - `connectors/rust/cli/tests/commands.rs::profile_session_defaults_to_powershell_on_windows_and_checks_its_arguments`

---

### UC-CLI-028

**Case:** The profile file is read and rewritten whole, atomically (temporary file and rename); invalid YAML or an unreadable file exits with `5` and the error line, and an interrupted write does not leave the file half-written.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/src/profile/tests.rs::the_file_round_trips_in_order`
  - `connectors/rust/cli/src/profile/tests.rs::invalid_content_is_refused_with_a_reason`
  - `connectors/rust/cli/src/profile/tests.rs::a_missing_file_is_empty_and_saving_replaces_it_atomically`
  - `connectors/rust/cli/src/profile/tests.rs::the_saved_file_is_private_on_unix`
  - `connectors/rust/cli/src/yaml/tests.rs::reads_the_documented_example`
  - `connectors/rust/cli/src/yaml/tests.rs::handles_comments_blank_lines_bom_and_empty_documents`
  - `connectors/rust/cli/src/yaml/tests.rs::reads_quoted_scalars_and_keeps_hash_inside_quotes`
  - `connectors/rust/cli/src/yaml/tests.rs::reports_the_line_of_invalid_yaml`
  - `connectors/rust/cli/src/yaml/tests.rs::rendering_then_parsing_gives_the_same_values_for_awkward_text`
  - `connectors/rust/cli/src/yaml/tests.rs::renders_nested_maps_and_empty_maps`
  - `connectors/rust/cli/tests/commands.rs::an_invalid_config_file_exits_5_with_the_line`
  - `connectors/rust/cli/tests/commands.rs::a_hand_written_config_with_comments_and_quotes_is_read`

---

### UC-CLI-029

**Case:** `taba-cli profile` without a subcommand, on a terminal, opens the interactive screen  
**Then:** the profile list navigated with `↑`/`↓`, with the default marked (`●`) and the profile in use in the session; `Enter` opens the form, `n` creates, `d` sets the default, `q`/`Esc` exit.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/src/tui/form/tests.rs::a_short_terminal_scrolls_to_keep_the_focused_line_visible`
  - `connectors/rust/cli/src/tui/screen/tests.rs::the_list_shows_profiles_with_the_default_and_the_session_profile_and_never_the_token`
  - `connectors/rust/cli/src/tui/screen/tests.rs::up_and_down_move_the_selection_and_stay_inside_the_list`
  - `connectors/rust/cli/src/tui/screen/tests.rs::an_empty_list_says_so_and_offers_n`
  - `connectors/rust/cli/src/tui/screen/tests.rs::q_escape_and_ctrl_c_leave_the_screen`
  - `connectors/rust/cli/src/tui/screen/tests.rs::d_makes_the_selected_profile_the_default_and_saves`
  - `connectors/rust/cli/tests/commands.rs::the_interactive_screen_creates_a_profile_that_the_commands_then_use`
  - `connectors/rust/cli/tests/commands.rs::the_interactive_screen_removes_after_confirming_and_marks_the_default`

---

### UC-CLI-030

**Case:** The profile form is navigated with `↑`/`↓`/`Tab`; text fields are edited directly, `output` is a choice (`←`/`→`) and `Perfil padrão` is a box (`Space`); an empty field shows the value that will apply and deleting the text is equivalent to `--unset`; `Ctrl+S` or the Save button writes the same as `profile add`/`set`.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/src/tui/form/tests.rs::arrows_and_tab_move_between_fields_and_buttons_wrapping_around`
  - `connectors/rust/cli/src/tui/form/tests.rs::text_fields_are_edited_in_place_with_the_cursor_keys`
  - `connectors/rust/cli/src/tui/form/tests.rs::editing_handles_multibyte_characters`
  - `connectors/rust/cli/src/tui/form/tests.rs::output_is_a_choice_and_the_default_is_a_box`
  - `connectors/rust/cli/src/tui/form/tests.rs::empty_fields_show_the_value_that_will_apply`
  - `connectors/rust/cli/src/tui/form/tests.rs::an_empty_field_is_left_out_of_the_profile_like_unset`
  - `connectors/rust/cli/src/tui/form/tests.rs::ctrl_s_and_the_buttons_ask_to_save_test_and_cancel`
  - `connectors/rust/cli/src/tui/form/tests.rs::the_cursor_sits_after_the_typed_text_of_the_focused_field`
  - `connectors/rust/cli/src/tui/keys/tests.rs::decodes_arrows_in_csi_and_application_mode`
  - `connectors/rust/cli/src/tui/keys/tests.rs::decodes_editing_keys`
  - `connectors/rust/cli/src/tui/keys/tests.rs::a_lone_escape_is_the_escape_key_and_control_letters_are_named`
  - `connectors/rust/cli/src/tui/keys/tests.rs::decodes_typed_text_including_multibyte_and_pasted_runs`
  - `connectors/rust/cli/src/tui/keys/tests.rs::unknown_sequences_are_skipped_whole`
  - `connectors/rust/cli/src/tui/screen/tests.rs::a_new_profile_is_created_through_the_form_and_the_first_one_becomes_the_default`
  - `connectors/rust/cli/src/tui/screen/tests.rs::a_second_profile_does_not_take_the_default_unless_the_box_is_ticked`
  - `connectors/rust/cli/src/tui/screen/tests.rs::editing_an_existing_profile_changes_it_in_place_and_a_rename_keeps_the_default`
  - `connectors/rust/cli/src/tui/screen/tests.rs::unticking_the_box_of_the_default_profile_removes_the_default`
  - `connectors/rust/cli/tests/commands.rs::the_interactive_screen_creates_a_profile_that_the_commands_then_use`

---

### UC-CLI-031

**Case:** The form validates on the spot (URL, numbers, repeated name or with invalid characters)  
**Then:** the error appears in red under the field and Save does not write while there is an error.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/src/tui/form/tests.rs::invalid_values_get_a_message_under_the_field`
  - `connectors/rust/cli/src/tui/form/tests.rs::the_name_is_required_and_checked_but_an_edited_profile_may_keep_its_own_name`
  - `connectors/rust/cli/src/tui/screen/tests.rs::save_is_refused_while_a_field_is_invalid`

---

### UC-CLI-032

**Case:** The Test connection button does `GET /topics?limit=1` with the not-yet-saved values of the form and shows the result on one line; it only informs and does not prevent saving.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/src/tui/screen/tests.rs::test_connection_uses_the_unsaved_values_and_only_reports`
  - `connectors/rust/cli/src/tui/screen/tests.rs::testing_is_refused_while_the_form_has_errors`
  - `connectors/rust/cli/src/tui/tests.rs::the_connection_config_uses_builtin_values_where_the_profile_is_silent`
  - `connectors/rust/cli/src/tui/tests.rs::an_unreadable_token_file_or_ca_file_is_reported`
  - `connectors/rust/cli/tests/commands.rs::the_interactive_test_button_calls_the_client_api_with_the_unsaved_values`

---

### UC-CLI-033

**Case:** Remove (`Del` or `r`) asks for confirmation `[s/N]` before deleting; `Esc` on a changed form asks for confirmation; `Ctrl+C` on any screen exits and restores the terminal; what was confirmed is already written and the unsaved form is discarded.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/src/tui/form/tests.rs::escape_cancels_at_once_when_nothing_changed_and_asks_when_it_did`
  - `connectors/rust/cli/src/tui/form/tests.rs::ctrl_c_quits_from_anywhere`
  - `connectors/rust/cli/src/tui/keys/tests.rs::a_lone_escape_is_the_escape_key_and_control_letters_are_named`
  - `connectors/rust/cli/src/tui/screen/tests.rs::removing_asks_first_and_only_s_removes`
  - `connectors/rust/cli/src/tui/screen/tests.rs::removing_the_default_leaves_the_file_without_one`
  - `connectors/rust/cli/src/tui/screen/tests.rs::an_unsaved_form_is_discarded_on_a_second_escape`
  - `connectors/rust/cli/src/tui/screen/tests.rs::ctrl_c_quits_from_the_form_too`
  - `connectors/rust/cli/src/tui/screen/tests.rs::a_failed_write_keeps_the_previous_state_and_shows_the_error`
  - `connectors/rust/cli/tests/commands.rs::the_interactive_screen_removes_after_confirming_and_marks_the_default`

---

### UC-CLI-034

**Case:** `token` and `token-file` are shown and edited in view in the form (the token in `config.yml` is not encrypted); `profile show` and `config show` still do not show the token.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/src/tui/form/tests.rs::the_token_is_shown_in_plain_text`

---

### UC-CLI-035

**Case:** The screen uses the alternate screen, ANSI and raw-mode input (`stty` on Linux and macOS, `SetConsoleMode` on Windows) and restores the terminal on exit; `NO_COLOR` removes the colors; a terminal smaller than 60x16 shows a warning, and the screen redraws when the size changes.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/src/tui/screen/tests.rs::a_terminal_smaller_than_60_by_16_shows_a_warning_instead_of_a_broken_screen`
  - `connectors/rust/cli/src/tui/screen/tests.rs::colors_are_only_emitted_when_asked_for`

---

### UC-CLI-036

**Case:** Off a terminal (redirected input or output), `taba-cli profile` without a subcommand does not open the screen  
**Then:** prints the help of the profile commands and exits with `2`.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/tests/commands.rs::outside_a_terminal_the_profile_command_prints_help_and_exits_2`

---

### UC-CLI-037

**Case:** `topic create <name> --or-update` declares the topic with `PUT /topics/{topic}` (body without `name`), with `--recreate if-empty|always`  
**Then:** prints the topic like `create` and the outcome (`created`, `updated`, `recreated`) on the error output (nothing with `-q`); `--recreate` without `--or-update` or with another value is a usage error (`2`) with nothing sent; `--recreate always` asks for confirmation (off a terminal only with `--yes`); `409 topic.immutable-mismatch` is shown with the code.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/tests/commands.rs::topic_create_or_update_puts_the_body_without_the_name_and_says_the_outcome`
  - `connectors/rust/cli/tests/commands.rs::topic_create_or_update_checks_recreate_and_asks_before_always`

---

### UC-CLI-038

**Case:** `topic delete <name> --if-empty`  
**Then:** sends `DELETE /topics/{topic}?ifEmpty=true`; a queue with messages is `409 topic.not-empty` (exit `1`); the confirmation is still asked (off a terminal only with `--yes`).  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/tests/commands.rs::topic_delete_if_empty_sends_if_empty_and_a_queue_with_messages_is_an_error`

---

### UC-CLI-039

**Case:** `topic create --type stream --partitions N` and `message publish` to a stream  
**Then:** creates the stream with its partitions and `--max-bytes`; `--partitions` and `--max-bytes` on another type, and the queue options on a stream, are usage errors (exit `2`); `publish --partition P --header k=v --acks leader` sends them in the query of the record  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/tests/commands.rs::topic_create_makes_a_stream_with_partitions_and_refuses_options_of_another_type`
  - `connectors/rust/cli/tests/commands.rs::publish_sends_the_partition_headers_and_acks_of_a_stream_record`

---

### UC-CLI-040

**Case:** `message consume` of a stream, `topic partitions` and `topic reset-offsets`  
**Then:** `--partition` with `--offset` or `--from` reads one partition; `--consumer-group` and `--consumer-id` read as a member (with `--auto-offset-reset` and `--auto-commit`), and `--ack` commits the last record of each partition; `topic partitions` shows owners, offsets and each group's lag; `topic reset-offsets --consumer-group g --to earliest|latest|<instant>` or `--offset p=o` calls `PUT /topics/{topic}/offsets`  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/tests/commands.rs::consume_reads_a_partition_or_a_group_and_ack_commits_the_last_of_each_partition`
  - `connectors/rust/cli/tests/commands.rs::topic_partitions_and_reset_offsets_call_the_stream_routes`

---

### UC-CLI-041

**Case:** The Topics tab of the screen gets a stream from `GET /topics`  
**Then:** the list labels it `stream` and its summary shows `(stream, N partitions)` and the limits message · ttl · partition; the polling does not sample it as a queue; editing it locks the idle timeout and the maximum deliveries and leaves the ttl and the bytes editable.  
**Level:** U  
**Tests:**
  - `connectors/rust/cli/src/tui/screens/topics/tests.rs::a_stream_is_recognized_with_its_partitions_and_its_limits`
  - `connectors/rust/cli/src/tui/screens/topics/tests.rs::a_stream_has_no_queue_charts_and_is_not_received_like_a_queue`
  - `connectors/rust/cli/src/tui/screens/topics/tests.rs::editing_a_stream_locks_what_only_a_queue_has`
  - `connectors/rust/cli/src/tui/view/tests.rs::a_stream_in_the_list_shows_its_partitions_and_limits`

---

### UC-CLI-042

**Case:** Creating and editing a stream in the topic form of the screen  
**Then:** the type is an option of three (`queue`, `stream`, `distributor`) turned with the arrows or the space; changing it locks and empties the fields of the other types; a stream is sent with `type: "stream"`, `partitions` (1 to 1000) and the bytes per partition; on edit the partitions only grow (a smaller number is refused before sending) and `default` sends `maxBytes: null`.  
**Level:** U  
**Tests:**
  - `connectors/rust/cli/src/tui/editor/tests.rs::a_choice_turns_with_the_arrows_and_the_space_and_takes_no_text`
  - `connectors/rust/cli/src/tui/screens/topics/tests.rs::creating_a_stream_chooses_its_type_and_sends_its_partitions`
  - `connectors/rust/cli/src/tui/screens/topics/tests.rs::changing_the_type_locks_and_empties_what_does_not_apply`
  - `connectors/rust/cli/src/tui/screens/topics/tests.rs::the_partitions_of_a_new_stream_go_from_1_to_1000`
  - `connectors/rust/cli/src/tui/screens/topics/tests.rs::the_partitions_of_a_stream_only_grow_and_its_size_goes_back_to_the_default`

---

### UC-CLI-043

**Case:** Publishing a record to a stream from the Messages screen  
**Then:** the form has the key, the partition and the headers (one `name=value` per line); they go in the query of `POST /topics/{topic}/messages`, and none is sent when empty; an empty, reserved (`taba.`) or repeated header name, or a partition out of range, is refused in the form, which names the line and puts the cursor on it; the answer shows the partition and the offset.  
**Level:** U  
**Tests:**
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::publishing_to_a_stream_sends_the_key_the_partition_and_the_headers`
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::a_record_with_no_key_partition_or_headers_sends_none`
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::the_headers_and_the_partition_are_checked_in_the_form_and_point_at_the_wrong_line`
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::parse_headers_follows_the_rules_of_the_server`
  - `connectors/rust/cli/src/tui/view/tests.rs::the_publish_form_of_a_stream_and_a_read_of_a_partition`

---

### UC-CLI-044

**Case:** Going to an offset of a partition of a stream from the Messages screen (`/`)  
**Then:** the form asks for the partition, the start (`earliest`, `latest` or an offset) and how many (1 to 1000) and calls `GET /topics/{topic}/messages?partition=` with `from` or `offset`; the table shows the position, the key, the headers and the state `kept`; the next read is offered from the `nextOffset`; acknowledging, giving back and emptying are refused with the reason.  
**Level:** U  
**Tests:**
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::reading_a_stream_takes_a_partition_from_an_offset_and_goes_on_from_where_it_ended`
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::the_read_form_of_a_stream_checks_the_partition_the_start_and_the_number`
  - `connectors/rust/cli/src/tui/view/tests.rs::the_publish_form_of_a_stream_and_a_read_of_a_partition`

---

### UC-CLI-045

**Case:** The Partitions screen of a stream (`t` or the menu)  
**Then:** reads `GET /topics/{topic}/partitions` at every interval and shows, per partition, the primary, the replicas, the start, the end and the records, and per consumer group the total lag and the lag of the partition under the cursor; a partition whose primary did not answer is marked and the rest is kept; on a queue or a distributor the key is refused, and the menu of a stream has Partitions and nothing to empty.  
**Level:** U  
**Tests:**
  - `connectors/rust/cli/src/tui/screens/topics/monitor/tests.rs::t_opens_the_partitions_of_a_stream_and_reads_them_every_interval`
  - `connectors/rust/cli/src/tui/screens/topics/monitor/tests.rs::the_arrows_choose_a_partition_and_stay_inside_a_reading_that_shrank`
  - `connectors/rust/cli/src/tui/screens/topics/monitor/tests.rs::a_partition_whose_primary_did_not_answer_is_marked_and_the_rest_is_kept`
  - `connectors/rust/cli/src/tui/screens/topics/monitor/tests.rs::only_a_stream_has_partitions`
  - `connectors/rust/cli/src/tui/menu/tests.rs::the_menu_of_a_stream_opens_its_partitions_and_has_nothing_to_empty`
  - `connectors/rust/cli/src/tui/view/tests.rs::the_partitions_of_a_stream_and_the_lag_of_its_groups`

---

### UC-CLI-046

**Case:** The charts of a stream (`g` on a stream)  
**Then:** three charts fed by the reading of `/partitions`, never by `GET /topics/{topic}` statistics: the lag of the groups (the largest and up to three followed groups), the flow per second (between two readings, the records appended and those each group followed processed; an offset that went back counts 0) and the end of each partition; a partition that did not answer leaves a gap and marks the point partial; the arrows choose the chart and `e` exports the CSV.  
**Level:** U  
**Tests:**
  - `connectors/rust/cli/src/tui/screens/topics/monitor/tests.rs::g_opens_the_charts_of_a_stream_fed_by_its_partitions`
  - `connectors/rust/cli/src/tui/screens/topics/monitor/tests.rs::a_partition_that_did_not_answer_leaves_a_gap_and_the_reading_is_partial`
  - `connectors/rust/cli/src/tui/screens/topics/monitor/tests.rs::the_charts_of_a_stream_are_chosen_with_the_arrows_and_exported`
  - `connectors/rust/cli/src/tui/view/tests.rs::the_charts_of_a_stream_lag_growth_and_ends`

---

### UC-CLI-047

**Case:** Browsing the records of a stream in its Messages screen (`x`, the menu, or `Enter` on a partition)  
**Then:** the partitions are listed on the left and `←` `→` choose one; its last 100 records are read with the end given by `/partitions` and shown newest first; going down near the bottom reads the older page, until the first record kept, one page at a time; `Home` and `End` go to the newest and the oldest; the view opens still, and `Space` follows the newest: while live, each reading of the partitions that shows a larger end brings the appended records on top (the cursor follows the newest on the top row, and stays on its record lower down); `Space` again stops; `r` reads the partition again from the newest with no form, and `/` opens the form to go to an offset (refused on a queue); a page that fails is a line and the rows stay.  
**Level:** U  
**Tests:**
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::a_stream_opens_on_the_newest_records_of_a_partition_newest_first_and_does_not_follow_them`
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::going_down_reads_the_older_records_until_the_first_the_partition_keeps`
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::live_the_appended_records_come_in_on_top_and_space_pauses_and_resumes`
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::enter_on_a_partition_reads_its_records`
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::end_reads_the_oldest_records_and_a_page_that_failed_is_told`
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::r_in_a_stream_reads_the_partition_again_from_the_newest_and_slash_goes_to_an_offset`
  - `connectors/rust/cli/src/tui/menu/tests.rs::read_messages_in_the_menu_of_a_stream_opens_its_records_without_a_form`
  - `connectors/rust/cli/src/tui/view/tests.rs::the_publish_form_of_a_stream_and_a_read_of_a_partition`

---

### UC-CLI-050

**Case:** The **Gateways** tab of the screen lists one row per node and protocol (SQS, SNS, AMQP, Kafka), with the state, the port, the open connections, the requests and the errors, read from `GET /nodes/{nodeId}/gateways`; the cursor walks the rows and stops at the first and the last one.  
**Level:** U  
**Tests:**
  - `connectors/rust/cli/src/tui/screens/gateways/tests.rs::the_table_is_one_row_per_node_and_protocol`
  - `connectors/rust/cli/src/tui/screens/gateways/tests.rs::the_selection_moves_over_the_rows_and_stops_at_the_ends`

---

### UC-CLI-051

**Case:** A gateway that is **off** (`gateway.<protocol>.enabled` false) shows as off, with no port and with zeros, and is **not** a failed read: the node stays in the table and the read has no error.  
**Level:** U  
**Tests:**
  - `connectors/rust/cli/src/tui/screens/gateways/tests.rs::a_gateway_that_is_off_is_not_a_failed_read`

---

### UC-CLI-052

**Case:** `Enter` on a row opens the full numbers of that protocol on that node (open, accepted, closed and refused connections, requests and errors), which the table has no room for; `Esc` closes. A node row with no reading opens nothing.  
**Level:** U  
**Tests:**
  - `connectors/rust/cli/src/tui/screens/gateways/tests.rs::enter_opens_the_numbers_of_the_selected_protocol`
  - `connectors/rust/cli/src/tui/screens/gateways/tests.rs::a_row_with_nothing_to_show_opens_no_popup`
  - `connectors/rust/cli/src/tui/screens/gateways/view/tests.rs::the_popup_says_off_when_the_gateway_is_off`
  - `connectors/rust/cli/src/tui/screens/gateways/view/tests.rs::the_popup_says_the_same_thing_in_portuguese`

---

### UC-CLI-053

**Case:** A node that does not answer is **not read** and is named under the table, without holding back the reading of the others; a read that fails after having answered keeps the last numbers, marked as old.  
**Level:** U  
**Tests:**
  - `connectors/rust/cli/src/tui/screens/gateways/tests.rs::a_node_that_is_out_is_not_read_and_does_not_hold_the_table`
  - `connectors/rust/cli/src/tui/screens/gateways/tests.rs::a_read_that_fails_is_named_under_the_table`
  - `connectors/rust/cli/src/tui/screens/gateways/tests.rs::a_read_that_fails_after_answering_keeps_the_last_numbers`

---

### UC-CLI-054

**Case:** `g` on a row opens the **charts of the flow** of the node that row belongs to — the open connections, the requests and the errors per second, one line per protocol of that node — sampled from the reads of the tab at the interval of the history, with the rates from two consecutive readings and a gap where a counter went down; `Esc` goes back to the table, a node row with no reading says in the footer that there is nothing to chart, and the movement, the window, the freeze, the scale and the full screen are the ones of every chart.  
**Level:** U  
**Tests:**
  - `connectors/rust/cli/src/tui/screens/gateways/tests.rs::g_opens_the_charts_of_the_node_the_row_belongs_to`
  - `connectors/rust/cli/src/tui/screens/gateways/tests.rs::a_row_without_a_gateway_reading_has_nothing_to_chart`
  - `connectors/rust/cli/src/tui/screens/gateways/tests.rs::the_charts_sample_the_connections_and_both_rates`
  - `connectors/rust/cli/src/tui/screens/gateways/tests.rs::a_counter_that_goes_down_leaves_a_gap_not_a_negative_rate`
  - `connectors/rust/cli/src/tui/screens/gateways/tests.rs::the_charts_move_between_the_indicators_and_the_full_screen`
  - `connectors/rust/cli/src/tui/view/tests.rs::the_gateway_charts_in_both_sizes_and_languages`

---

### UC-CLI-055

**Case:** `e` on the charts of the gateways opens the export dialog and writes the visible lines of the chart on screen as CSV — the time in UTC and one column per protocol — to the file the person names.  
**Level:** U  
**Tests:**
  - `connectors/rust/cli/src/tui/screens/gateways/tests.rs::the_chart_on_screen_is_written_to_a_file`

---

### UC-CLI-056

**Case:** The time of a record of a stream and a consumer group shown as a reference (`c`)  
**Then:** each record shows the time it was published (`publishedAt`), not the time it was read; `c` takes the groups of the last reading of `/partitions` one after the other by name and then none, asking for nothing; with a group, the line above the table says its committed offset and lag in the partition, the list of partitions its lag in each one, and each record is `pending` (offset ≥ committed) or `processed`; a partition where the group has no offset says so; on a queue the key is refused with the reason.  
**Level:** U  
**Tests:**
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::a_record_shows_when_it_was_published_and_a_group_marks_what_it_has_not_processed`
  - `connectors/rust/cli/src/tui/view/tests.rs::a_stream_with_a_group_of_reference_a_search_and_the_move_of_the_group`

---

### UC-CLI-057

**Case:** Filtering the records of a stream by a text, or finding it in the messages read (`f`, `n`)  
**Then:** `f` asks for a text, looked for in any case in the key, the headers, the body, the id and the position. On a stream the rows become only the records that have it, the view stops following the end, and the older pages are read until 50 rows are below the cursor (up to 1000 records per round, `n` reads further back); the status line says how many were found in how many read; another text starts over on the newest records, `←` `→` take the filter to the other partition, and `Esc`, `Space` or an empty text end it (every record, live; the next `Esc` closes the screen). On a queue it goes to the next row with the text and `n` to the one after, without filtering; an empty text ends the search and `n` then says there is none.  
**Level:** U  
**Tests:**
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::f_filters_a_stream_to_the_records_with_the_text_and_reads_the_older_ones`
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::f_in_a_queue_goes_to_the_next_row_with_the_text`
  - `connectors/rust/cli/src/tui/view/tests.rs::a_stream_with_a_group_of_reference_a_search_and_the_move_of_the_group`

---

### UC-CLI-058

**Case:** Going to the partition of a key or to a moment of a stream (`/`)  
**Then:** the form has a key, which chooses the partition with murmur2 as the server does (over the partition typed), and **from** takes a moment (an RFC 3339 instant, a date, a time of today in UTC or a time ago: `15m`, `2h`, `1d`), sent as `from=<instant>`; the cursor goes to the newest record of the key, or to the record the read started at.  
**Level:** U  
**Tests:**
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::slash_goes_to_the_partition_of_a_key_and_to_a_moment`
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::a_moment_is_an_instant_a_date_a_time_of_today_or_a_time_ago`
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::the_read_form_of_a_stream_checks_the_partition_the_start_and_the_number`

---

### UC-CLI-059

**Case:** Moving a consumer group of a stream from the Messages screen (`R`)  
**Then:** the form offers the group of reference and the offset under the cursor; `earliest`, `latest` and a moment move the group in every partition, an offset only in the partition being browsed; a wrong target or an empty group is refused in the form; nothing is sent until the name of the group is typed in the confirmation; then `PUT /topics/{topic}/offsets` goes with `consumerGroup` and `to` or `offsets`, the result line says where the group is in each partition and the partitions are read again; without `manage`, and on a queue, the key is refused with the reason.  
**Level:** U  
**Tests:**
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::r_moves_a_group_after_its_name_is_typed`
  - `connectors/rust/cli/src/tui/view/tests.rs::a_stream_with_a_group_of_reference_a_search_and_the_move_of_the_group`

### UC-CLI-060

**Case:** `transaction commit` sends the acks, releases, dead-letters and publications of its options in one call and prints the answer; an option in another form, or no option, sends nothing; with an unknown outcome the message says how to ask for it with `transaction get <id>` ([20-cli.md](20-cli.md))  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/tests/commands.rs::a_transaction_is_one_call_with_the_acks_and_the_publications`
  - `connectors/rust/cli/tests/commands.rs::a_wrong_transaction_is_not_sent_and_one_with_no_known_outcome_says_how_to_ask`

### UC-CLI-061

**Case:** `T` in the TUI, on any tab, begins a transaction ([20b](20b-cli-ui.md#transactions))  
**Then:** nothing is called: it is put together in memory; the box says what a transaction is and the steps; an empty one is not committed; `Esc` keeps it open and `d` throws it away, asking first when it has something; a token with neither `publish` nor `consume` is refused with the reason; another profile starts without it.  
**Level:** U  
**Tests:**
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::t_begins_a_transaction_on_any_tab_and_nothing_is_sent`
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::a_transaction_with_something_asks_before_it_is_thrown_away`
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::a_token_that_neither_publishes_nor_consumes_cannot_begin_one`
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::another_profile_starts_without_the_transaction`

### UC-CLI-062

**Case:** The keys of the messages with a transaction open: `a`, `v`, `D` and `A`  
**Then:** nothing is sent: the message goes into the transaction to be acknowledged, given back or sent to the dead-letter; another key replaces the first, the same one takes it out; `A` takes the ones not decided yet; a reading holds for 120 s. With no transaction open the keys do what they always did, and `D` says how to begin one.  
**Level:** U  
**Tests:**
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::the_keys_of_the_messages_wait_in_the_transaction_and_the_same_key_takes_out`
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::without_a_transaction_the_keys_do_what_they_always_did`

### UC-CLI-063

**Case:** Publishing with a transaction open  
**Then:** the form has a ticked box "In the transaction": sent, the message waits in the transaction and nobody sees it; with the box cleared it is published at once.  
**Level:** U  
**Tests:**
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::a_publication_waits_in_the_transaction_unless_its_box_is_cleared`

### UC-CLI-064

**Case:** Committing the open transaction (`T`, `Enter`)  
**Then:** one `POST /transactions` with an `id` made here (GUID v7) and every item; nothing of it changes while it is on its way; committed, the messages of the screen show what became of them and a box says where each publication went, without taking away what the person opened meanwhile.  
**Level:** U  
**Tests:**
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::the_commit_is_one_call_and_then_the_messages_are_settled_and_its_result_is_shown`
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::an_answer_does_not_take_away_what_was_opened_meanwhile`
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::a_new_id_is_a_guid_v7_of_the_moment`

### UC-CLI-065

**Case:** The commit is `409 transaction.aborted`, or is refused  
**Then:** the transaction stays open with everything in it, the item the server names marked and under the cursor, and the next commit has another `id`; an aborted one is in the list of the session, a refused one is not.  
**Level:** U  
**Tests:**
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::an_aborted_one_stays_open_with_the_item_marked_to_be_fixed_and_sent_as_another`
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::a_refused_one_was_never_a_transaction`

### UC-CLI-066

**Case:** The commit gets no answer (or a `5xx`), or `202`  
**Then:** with no answer nothing of it can change, and `Enter` repeats it with the same `id` until an answer decides it, an error in between notwithstanding; with `202` it is asked about once a second until it ends.  
**Level:** U  
**Tests:**
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::with_no_answer_only_the_same_id_is_repeated_until_it_is_decided`
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::one_still_being_applied_is_asked_about_until_it_ends`

### UC-CLI-067

**Case:** `e` in the review of the transaction  
**Then:** every message of it is held for 120 s more, one call each; one whose hold could not be extended is shown as over.  
**Level:** U  
**Tests:**
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::e_holds_every_message_of_the_transaction_for_longer`

### UC-CLI-068

**Case:** The Transactions tab (`6`)  
**Then:** with `admin`, the totals and the rates of all the nodes and the last transactions of the cluster, what is in progress first, read only while the tab is open; `Enter` opens one, `f` opens one by its `id`; without `admin`, only the ones of this session.  
**Level:** U  
**Tests:**
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::the_tab_lists_the_transactions_of_the_cluster_and_opens_one`
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::f_opens_one_by_its_id`
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::without_admin_the_tab_has_the_ones_of_this_session`

### UC-CLI-069

**Case:** How the transactions are drawn  
**Then:** a line under the tabs, on every tab, while one is open; the box with the steps, the review, the hold that is over, the commit with no answer, the aborted and the committed; the tab with and without `admin`; in both languages and sizes.  
**Level:** U  
**Tests:**
  - `connectors/rust/cli/src/tui/view/tests.rs::a_transaction_being_put_together_its_review_and_its_end`
  - `connectors/rust/cli/src/tui/view/tests.rs::the_transactions_tab_in_both_sizes_and_languages`

### UC-CLI-070

**Case:** The TUI shows any condition of the cluster ([20b](20b-cli-ui.md#cluster))  
**Then:** each of the twelve conditions the server reports has, in both languages, its name, what it means and what to do.  
**Level:** U  
**Tests:**
  - `connectors/rust/cli/src/tui/i18n/tests.rs::every_condition_of_the_server_has_its_name_meaning_and_what_to_do`

### UC-CLI-071

**Case:** The cursor is on a stream in the list of the Topics tab ([20b](20b-cli-ui.md#charts-of-a-stream))  
**Then:** the strip under the list shows its lag, its flow and its ends, read from `/partitions` and never from the statistics of a queue; `g` goes on from what was sampled; a name created again as another type starts over; in the strip only values that fit whole are shown.  
**Level:** U  
**Tests:**
  - `connectors/rust/cli/src/tui/screens/topics/monitor/tests.rs::the_strip_under_the_list_shows_the_charts_of_a_stream_and_g_goes_on_from_them`
  - `connectors/rust/cli/src/tui/screens/topics/monitor/tests.rs::a_name_created_again_as_another_type_starts_its_strip_over`
  - `connectors/rust/cli/src/tui/view/tests.rs::the_strip_of_a_stream_has_its_lag_its_flow_and_its_ends`

### UC-CLI-072

**Case:** `Enter` on a transaction of the Transactions tab ([20b](20b-cli-ui.md#the-tab))  
**Then:** its messages received with what was done to each, the groups moved and the publications are listed, and the item that aborted it is marked; the arrows go through them; the bodies show only in the ones of this session.  
**Level:** U  
**Tests:**
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::an_opened_transaction_shows_its_items_and_marks_the_one_that_aborted_it`
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::one_of_this_session_also_shows_what_its_messages_say`

### UC-CLI-073

**Case:** The Transactions tab, or the messages of a stream, is opened while the cluster is busy  
**Then:** what is shown is that moment and stays still; `r` reads it again once, `Space` follows it live and `Space` again stops; coming back to the tab shows the ones of that moment.  
**Level:** U  
**Tests:**
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::the_list_stays_as_it_was_opened_until_live_is_asked_for`
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::a_stream_opens_on_the_newest_records_of_a_partition_newest_first_and_does_not_follow_them`

---

### UC-CLI-074

**Case:** `subscribe --exec` with quotes in the command, on every system  
**Then:** the shell of the system (`sh`; `cmd` on Windows) gets the command as it was typed, and its exit code comes back.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/tests/system.rs::exec_gives_the_command_to_the_shell_with_its_quotes_as_they_were_typed`
  - `connectors/rust/cli/tests/system.rs::exec_returns_the_exit_code_of_the_command`

### UC-CLI-075

**Case:** `taba-cli upgrade` ([20](20-cli.md#install-and-upgrade))  
**Then:** the program is replaced by the binary of the latest final release, or of the version given, for its system and architecture; `--check` only says if there is a newer one, and nothing is downloaded when it is up to date.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/tests/upgrade.rs::it_replaces_the_program_with_the_latest_release_of_each_system`
  - `connectors/rust/cli/tests/upgrade.rs::check_only_says_that_there_is_a_newer_one`
  - `connectors/rust/cli/tests/upgrade.rs::nothing_is_downloaded_when_it_is_up_to_date_or_newer`
  - `connectors/rust/cli/tests/upgrade.rs::a_version_can_be_chosen_and_must_exist`
  - `connectors/rust/cli/src/commands/upgrade/tests.rs::versions_compare_as_the_releases_do`
  - `connectors/rust/cli/src/commands/upgrade/tests.rs::each_system_gets_its_own_file`
  - `connectors/rust/cli/src/commands/upgrade/tests.rs::the_checksum_is_the_one_of_the_exact_name`
  - `connectors/rust/cli/tests/packaging.rs::the_release_has_the_files_that_upgrade_and_the_installers_ask_for`

### UC-CLI-076

**Case:** `upgrade` with a wrong SHA256, a binary that does not run, a release with no binary for the system, a redirect that is not HTTPS or no network  
**Then:** it ends with an error that says why, and the current program stays as it was, with nothing left in the folder.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/tests/upgrade.rs::a_binary_that_is_not_the_published_one_or_does_not_run_changes_nothing`
  - `connectors/rust/cli/tests/upgrade.rs::a_release_without_this_system_no_network_and_a_plain_http_redirect_are_errors`

### UC-CLI-077

**Case:** `upgrade` of a program installed by a system package, by cargo or by Docker  
**Then:** the `.deb`, `.rpm` or `.msi` of the release is checked and installed by the system, never the bare binary; for cargo and Docker it changes nothing, says how to update it there and exits with `2`, and `--check` still answers.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/tests/upgrade.rs::a_program_from_a_system_package_is_updated_by_the_package_of_the_release`
  - `connectors/rust/cli/tests/upgrade.rs::a_program_from_the_windows_installer_is_updated_by_the_msi_and_comes_back_if_it_fails`
  - `connectors/rust/cli/tests/upgrade.rs::a_program_that_cargo_or_docker_takes_care_of_is_left_to_them`
  - `connectors/rust/cli/tests/packaging.rs::both_images_say_that_docker_takes_care_of_the_program`

### UC-CLI-078

**Case:** The `.deb` and `.rpm` packages  
**Then:** they install the static binary in `/usr/bin`, are checked on Debian and Fedora by `package.sh --check` in CI, and go to the Release.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/tests/packaging.rs::the_linux_packages_install_the_static_binary_in_usr_bin_and_go_to_the_release`

### UC-CLI-079

**Case:** The Windows installer (`.msi`)  
**Then:** it installs for the current user with no administrator, adds the folder to the PATH, takes everything away when removed (`package.ps1 -Check` in CI), and goes to the Release.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/tests/packaging.rs::the_windows_installer_needs_no_administrator_and_goes_to_the_release`

### UC-CLI-080

**Case:** `/` and a text, on a list of the interface (D397)  
**Then:** each key already filters, with no `Enter`; the letters are text and not shortcuts, the arrows go through what is left, every word has to be in the item, and an empty text shows everything again.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/src/tui/filter/tests.rs::each_key_filters_and_an_empty_text_shows_everything_again`
  - `connectors/rust/cli/src/tui/filter/tests.rs::every_word_has_to_be_in_the_item`
  - `connectors/rust/cli/src/tui/filter/tests.rs::the_arrows_go_through_the_list_while_typing_and_delete_does_nothing`
  - `connectors/rust/cli/src/tui/view/tests.rs::the_filter_has_a_line_of_its_own_in_both_languages`

### UC-CLI-081

**Case:** Moving around with a list filtered (D397)  
**Then:** the filter stays on after opening an item and coming back and after going to another tab, which has its own; `Esc` on the list clears it with the cursor on the same item.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/src/tui/filter/tests.rs::the_filter_stays_on_while_the_person_goes_around`
  - `connectors/rust/cli/src/tui/view/tests.rs::the_filter_has_a_line_of_its_own_in_both_languages`

### UC-CLI-082

**Case:** The filter on every tab (D397)  
**Then:** nodes, topics, tokens, profiles, gateways and transactions are filtered in the same way, and the actions only act on an item that is shown.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/src/tui/filter/tests.rs::it_is_the_same_on_every_tab`
  - `connectors/rust/cli/src/tui/filter/tests.rs::the_profiles_are_filtered_by_name_and_address`

### UC-CLI-083

**Case:** A name longer than its column (D398)  
**Then:** it is cut in the middle, and the selected row shows it whole in as many lines as it needs, always inside the table.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/src/tui/view/tests.rs::a_long_topic_name_is_whole_on_the_selected_row_and_cut_on_the_others`
  - `connectors/rust/cli/src/tui/view/widgets/tests.rs::a_long_name_is_cut_in_the_middle_and_keeps_both_ends`
  - `connectors/rust/cli/src/tui/view/widgets/tests.rs::the_selected_row_stays_whole_in_the_window_of_the_table`

### UC-CLI-084

**Case:** An open message longer than its box (D399)  
**Then:** the arrows, the pages, `Home`, `End` and the wheel go through the whole body, in every way of showing it, and the box says which lines are on the screen.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/src/tui/screens/topics/messages/body/tests.rs::a_long_body_scrolls_to_its_last_line_and_back`
  - `connectors/rust/cli/src/tui/screens/topics/messages/body/tests.rs::a_single_long_line_and_the_formatted_view_scroll_too`
  - `connectors/rust/cli/src/tui/screens/topics/messages/body/tests.rs::the_lines_are_cut_after_a_space_and_the_matches_ignore_case`
  - `connectors/rust/cli/src/tui/view/tests.rs::a_long_message_says_where_it_is_and_highlights_the_search`

### UC-CLI-085

**Case:** `/` and a text in an open message (D399)  
**Then:** every match is highlighted, in any case, and the view goes to it; `n` and `N` go to the others; the letters typed never act on the message; one opened from a search in the list is already on the text.  
**Level:** K  
**Tests:**
  - `connectors/rust/cli/src/tui/screens/topics/messages/body/tests.rs::the_search_goes_to_each_match_and_wraps_round`
  - `connectors/rust/cli/src/tui/screens/topics/messages/body/tests.rs::while_searching_the_letters_are_text_and_never_act_on_the_message`
  - `connectors/rust/cli/src/tui/screens/topics/messages/body/tests.rs::a_message_found_in_the_list_opens_on_the_text`
  - `connectors/rust/cli/src/tui/screens/topics/messages/body/tests.rs::the_matches_are_highlighted_and_the_current_one_stands_out`
  - `connectors/rust/cli/src/tui/screens/topics/messages/body/tests.rs::the_lines_are_cut_after_a_space_and_the_matches_ignore_case`
  - `connectors/rust/cli/src/tui/view/tests.rs::a_long_message_says_where_it_is_and_highlights_the_search`

## ESC: Write: register + commit, quorum, rollback, commit ceiling

### UC-ESC-001

**Case:** The coordinator generates the GUID v7 **before** the register phase and computes, from the ID, the block and the responsible nodes (primary, secondary, tertiary).  
**Level:** U, C  
**Tests:**
  - `src/core/ring/tests.rs::the_id_alone_gives_the_block_and_the_primary_secondary_and_tertiary`
**Note:** Only the unit part (U) is proven; the full level is U, C.

---

### UC-ESC-002

**Case:** Phase 1 (register) goes to **all** `replication.factor` responsible nodes, not only to the quorum; each one writes the message as **pending** in memory and confirms.  
**Level:** C  
**Tests:**
  - `tests/replication.rs::a_publication_reaches_every_responsible_node_and_only_the_primary_owns_it`

---

### UC-ESC-003

**Case:** Once the register's quorum of confirmations is reached (primary included), the coordinator decides the commit, calls the commit on the quorum nodes and **continues** the register + commit on the other replicas in the background, without blocking the response.  
**Level:** C  
**Tests:**
  - `tests/replication.rs::a_publication_reaches_every_responsible_node_and_only_the_primary_owns_it`

---

### UC-ESC-004

**Case:** The response to the client with the ID goes out as soon as the **commit is confirmed on the quorum** (primary included); the replicas outside the quorum may still be pending at that instant.  
**Level:** C  
**Tests:**
  - `tests/replication.rs::a_publication_reaches_every_responsible_node_and_only_the_primary_owns_it`
  - `tests/replication.rs::the_answer_comes_only_after_the_quorum_committed_whichever_node_took_the_call`

---

### UC-ESC-005

**Case:** Full durability (commit confirmed on all `replication.factor` replicas) is reached afterwards, in the background.  
**Level:** C  
**Tests:**
  - `tests/replication.rs::a_publication_reaches_every_responsible_node_and_only_the_primary_owns_it`

---

### UC-ESC-006

**Case:** The coordinator may be one of the destination nodes (including the primary), with no network call to itself.  
**Level:** C  
**Tests:**
  - `tests/replication.rs::the_answer_comes_only_after_the_quorum_committed_whichever_node_took_the_call`

---

### UC-ESC-007

**Case:** The node that receives the request is the coordinator, whichever node it is.  
**Level:** C  
**Tests:**
  - `tests/replication.rs::the_answer_comes_only_after_the_quorum_committed_whichever_node_took_the_call`

---

### UC-ESC-008

**Case:** The default of `write.quorum` is `floor(rf / 2) + 1`  
**Then:** 2 with rf 3, 3 with rf 5, 1 with rf 1.  
**Level:** U  
**Tests:**
  - `src/config/tests.rs::write_quorum_defaults_to_floor_of_half_the_factor_plus_one`

---

### UC-ESC-009

**Case:** `write.quorum` is validated between 1 and `replication.factor`; outside that, the configuration is refused. Below the majority is accepted.  
**Level:** U  
**Tests:**
  - `src/config/tests.rs::write_quorum_must_be_between_one_and_the_factor_and_below_the_majority_is_accepted`

---

### UC-ESC-010

**Case:** The quorum **always includes the primary**  
**Then:** with the primary not answering and the secondary and tertiary confirming, the commit is **not** decided, even if the number of confirmations is that of the quorum.  
**Level:** U, C  
**Tests:**
  - `tests/replication.rs::with_a_node_down_only_the_publications_it_owns_fail_and_the_replica_catches_up`

---

### UC-ESC-011

**Case:** The quorum is the primary plus `write.quorum − 1` **any** other replicas.  
**Level:** U, C  
**Tests:**
  - `tests/replication.rs::the_answer_comes_only_after_the_quorum_committed_whichever_node_took_the_call`

---

### UC-ESC-012

**Case:** `write.quorum` is a **single** value for write, delivery (invisibility) and ack.  
**Level:** U, C  
**Tests:**
  - `src/cluster/service/tests.rs::write_quorum_is_a_single_value_for_write_delivery_and_ack`
  - `src/config/tests.rs::there_is_only_one_write_quorum_parameter`
**Note:** Only the unit part (U) is proven; the full level is U, C.

---

### UC-ESC-013

**Case:** Without enough nodes for the quorum, the operation fails **before** deciding (rollback of the register) and the API answers `503` `cluster.quorum-unavailable` with `Retry-After`.  
**Level:** C  
**Tests:**
  - `tests/replication.rs::with_a_node_down_only_the_publications_it_owns_fail_and_the_replica_catches_up`

---

### UC-ESC-014

**Case:** With rf 3 and quorum 2, the write keeps working with **one** responsible node down. With two down (the primary and one), the write fails with `503`.  
**Level:** C  
**Tests:**
  - `tests/replication.rs::with_a_node_down_only_the_publications_it_owns_fail_and_the_replica_catches_up`

---

### UC-ESC-015

**Case:** Register failure on a node before the quorum  
**Then:** the coordinator repeats the call to that node according to `write.retry.attempts` and `write.retry.backoff`.  
**Level:** C  
**Tests:**
  - `tests/replication.rs::a_lost_call_is_retried_before_the_quorum_gives_up`

---

### UC-ESC-016

**Case:** Retries exhausted **without a quorum**  
**Then:** error to the client and **rollback** to all the nodes that had already confirmed, to discard the pending register. No node made anything effective.  
**Level:** C  
**Tests:**
  - `tests/replication.rs::with_a_node_down_only_the_publications_it_owns_fail_and_the_replica_catches_up`

---

### UC-ESC-017

**Case:** A register without a commit or rollback is discarded by itself after `write.pending.ttl`; the rollback only speeds up the release.  
**Level:** C  
**Tests:**
  - `tests/replication.rs::a_rollback_that_does_not_arrive_leaves_a_pending_that_expires_by_itself`

---

### UC-ESC-019

**Case:** A message discarded by rollback never appears to a consumer, and the generated ID is not reused.  
**Level:** C  
**Tests:**
  - `tests/replication.rs::with_a_node_down_only_the_publications_it_owns_fail_and_the_replica_catches_up`

---

### UC-ESC-020

**Case:** Register or commit failure on a replica **outside the quorum**, after the decision  
**Then:** **there is never a rollback**; the coordinator insists, within `write.commit.timeout`.  
**Level:** C  
**Tests:**
  - `tests/replication.rs::with_a_node_down_only_the_publications_it_owns_fail_and_the_replica_catches_up`
  - `tests/replication.rs::an_ack_decided_by_the_quorum_is_not_undone_by_a_replica_that_is_down`

---

### UC-ESC-021

**Case:** The replica confirms within the ceiling  
**Then:** it starts to count as durable, with no new notice to the client (the response was already given).  
**Level:** C  
**Tests:**
  - `tests/replication.rs::an_ack_decided_by_the_quorum_is_not_undone_by_a_replica_that_is_down`

---

### UC-ESC-022

**Case:** The ceiling runs out without confirmation  
**Then:** the block stays below the full factor (never below the quorum), the `under-replicated` event (non-critical) is generated, `taba.write.commit_timeouts` goes up, the coordinator **keeps trying** in the background, and the node's health does not change.  
**Level:** C  
**Tests:**
  - `tests/replication.rs::with_a_node_down_only_the_publications_it_owns_fail_and_the_replica_catches_up`

---

### UC-ESC-023

**Case:** The commit is idempotent  
**Then:** repeating it on a replica that already applied it has no effect.  
**Level:** U, C  
**Tests:**
  - `src/engine/messages/tests/cluster.rs::applying_a_commit_twice_changes_nothing`

---

### UC-ESC-024

**Case:** When the late replica returns, the background commit reaches it and the block goes back to the full factor (the `under-replicated` condition goes away).  
**Level:** C  
**Tests:**
  - `tests/replication.rs::with_a_node_down_only_the_publications_it_owns_fail_and_the_replica_catches_up`
  - `tests/replication.rs::an_ack_decided_by_the_quorum_is_not_undone_by_a_replica_that_is_down`

---

### UC-ESC-025

**Case:** `POST /cluster/topics/{topic}/messages/{id}/register`, `commit` and `rollback` (phases 1, 2 and abort) answer `200` `Ack` with the `operationId` and `accepted: true`.  
**Level:** C  
**Tests:**
  - `src/cluster/protocol/tests.rs::every_request_survives_the_trip_to_http_and_back`

---

### UC-ESC-026

**Case:** All the phases are **idempotent by `operationId`**  
**Then:** repeating `register`, `commit` or `rollback` returns the same `Ack`, with no new effect.  
**Level:** U, C  
**Tests:**
  - `src/cluster/replication/replica/tests.rs::repeating_register_or_commit_returns_the_same_ack_without_a_new_effect`
  - `src/cluster/replication/replica/tests.rs::repeating_rollback_returns_the_same_ack_and_the_message_never_appears`
  - `src/cluster/replication/replica/tests.rs::the_memory_of_decided_operations_forgets_the_oldest_first_and_stays_bounded`
**Note:** Only the unit part (U) is proven; the full level is U, C.

---

### UC-ESC-029

**Case:** The `register` with `kind: "dead-letter"` creates the message in the dead-letter (with `deliveryCount: 0`, null `invisibleUntil`, `deadLetteredAt`, `deadLetterReason`) and removes the one from `sourceTopic` at the commit, in a single operation.  
**Level:** C  
**Tests:**
  - `tests/replication.rs::a_message_that_spent_its_deliveries_moves_to_the_dead_letter_on_every_node`

---

### UC-ESC-030

**Case:** Node, topic and token require the confirmation of **all** nodes, with no reduced quorum; a message decides by quorum.  
**Level:** C  
**Tests:**
  - `tests/replication.rs::tokens_reach_every_node_and_a_new_node_pulls_them`

---

### UC-ESC-037

**Case:** On the ack of a message, **every node that keeps a copy** (the primary and the replicas, in memory or on disk) writes the exclusion record (`id`, ring position and instant) to the topic's **log of excluded messages**, in the same transaction that deletes the message; on the FIFO queue the record goes with the short deduplication row  
**Then:** the id is recorded as dead on every node that had the copy; a message that was not acknowledged is not recorded. A message that was only in memory is recorded by its `id` and position, queued and written with the others in one transaction (256 of them, the sweep, a read of the log or the stop of the node; [D188](30-decisions.md)).  
**Level:** U and C  
**Tests:**
  - `tests/excluded_log.rs::an_ack_records_the_exclusion_on_every_node_that_keeps_a_copy`
  - `src/storage/messages/excluded/tests.rs::the_exclusions_of_messages_in_memory_wait_and_a_read_of_the_log_sees_them`
  - `src/storage/messages/excluded/tests.rs::a_full_batch_is_written_alone_and_the_sweep_and_the_stop_write_the_rest`
  - `src/storage/messages/excluded/tests.rs::the_writer_keeps_up_with_many_batches_and_a_dropped_topic_leaves_no_folder`
  - `src/storage/messages/excluded/tests.rs::an_exclusion_recorded_twice_in_a_batch_stays_one_row`
  - `src/engine/messages/tests/cost.rs::the_ack_of_a_message_in_memory_shows_in_the_log_of_excluded_messages`
  - `src/storage/messages/excluded/tests.rs::removing_with_exclusion_deletes_the_message_and_records_it_in_the_same_transaction`
  - `src/storage/messages/excluded/tests.rs::a_message_that_was_only_in_memory_is_recorded_by_its_id_and_position`
  - `src/storage/messages/excluded/tests.rs::the_fifo_ack_records_the_exclusion_together_with_the_short_row`
  - `src/storage/messages/excluded/tests.rs::rows_are_listed_by_the_ranges_of_a_block_in_id_order`

---

### UC-ESC-038

**Case:** On sending a message to the dead-letter (`maxDeliveries` used up), every node that keeps a copy records the exclusion in the **source queue's** log  
**Then:** the id is dead in the source queue and still alive in the dead-letter (the log is per topic).  
**Level:** U and C  
**Tests:**
  - `tests/excluded_log.rs::the_dead_letter_records_the_exclusion_in_the_source_queue_on_every_node`
  - `src/storage/messages/excluded/tests.rs::moving_to_the_dead_letter_records_the_exclusion_in_the_source_only`

---

### UC-ESC-039

**Case:** Message operations (`register`, `commit`, `rollback`) waiting for the same node travel in **fewer calls than operations**: they go in batches on `POST /cluster/batch`, and with `cluster.batch.max-items=1` each goes in a call of its own
**Then:** every publication is still `201`; the operation counts and the batch counts of the simulated network show it.
**Level:** C
**Tests:**
  - `tests/batch.rs::operations_waiting_for_the_same_node_travel_in_fewer_calls_than_operations`
  - `tests/batch.rs::with_max_items_1_every_operation_goes_in_a_call_of_its_own`
  - `tests/batch.rs::fifo_publications_forwarded_to_the_same_node_travel_in_fewer_calls_than_publications`
  - `tests/batch.rs::a_cluster_over_the_memory_limit_publishes_delivers_and_acks_everything_with_the_operations_batched`

---

### UC-ESC-040

**Case:** A batch closes when a send slot opens, with what is waiting, up to `cluster.batch.max-items` and the soft `cluster.batch.max-bytes`: one that reaches neither limit leaves as it is, the limits only cut the excess (which leaves in the next batch, in order), an item above the byte limit goes alone, and an operation whose caller gave up is not sent
**Level:** U
**Tests:**
  - `src/cluster/service/batch/tests.rs::a_batch_that_reaches_neither_limit_leaves_with_everything_that_was_waiting`
  - `src/cluster/service/batch/tests.rs::the_item_limit_cuts_the_batch_and_the_rest_waits_for_the_next_slot`
  - `src/cluster/service/batch/tests.rs::the_byte_limit_is_soft_an_item_above_it_goes_alone_and_never_stays_behind`
  - `src/cluster/service/batch/tests.rs::an_operation_whose_caller_gave_up_is_not_sent`

---


### UC-ESC-041

**Case:** A batch published on one node of a three-node cluster, then consumed on another and acked in one request on a third  
**Then:** every item reaches the owners of its message by the same register and commit as a single publication, and the operations to the other nodes travel in fewer calls than operations (the protobuf batch of the channel); every message is delivered once and every ack is `204`; the queue ends empty  
**Level:** C  
**Tests:**
  - `tests/messages_batch.rs::a_batch_on_one_node_reaches_the_owners_of_every_message_and_travels_in_few_calls`

---

### UC-ESC-042

**Case:** A batch of the client with another responsible node goes through the two phases as groups (D198): the operations with the same responsible nodes are registered, decided and committed together, and the batch between nodes answers a group once, in its order, even when its items leave in different batches  
**Then:** every publication of the batch is `201`, and the phases of a batch of 100 publications reach the other two nodes of a three-node cluster in at most 12 calls.  
**Level:** U, C  
**Tests:**
  - `tests/batch.rs::a_batch_of_publications_goes_through_each_phase_in_one_call_per_node_and_group`
  - `src/cluster/service/batch/tests.rs::a_group_is_answered_once_in_its_order_even_when_its_items_leave_in_different_batches`

---


## ANE: Hash ring, blocks and roles

### UC-ANE-001

**Case:** The message ID becomes a hash, which falls at a ring position, which belongs to a block with the responsible nodes in order (primary, secondary, tertiary).  
**Level:** U  
**Tests:**
  - `src/core/ring/tests.rs::a_message_id_becomes_a_position_that_belongs_to_a_block_with_ordered_owners`

---

### UC-ANE-002

**Case:** Any node reaches the same primary for the same ID, from the ID and the member table alone.  
**Level:** U  
**Tests:**
  - `src/core/ring/tests.rs::any_node_reaches_the_same_owners_from_the_ids_alone`

---

### UC-ANE-003

**Case:** The nodes responsible for a block are always **distinct physical nodes**  
**Then:** when walking the ring, virtual-node positions of an already chosen physical node are skipped.  
**Level:** U  
**Tests:**
  - `src/core/ring/tests.rs::owners_are_distinct_physical_nodes`

---

### UC-ANE-004

**Case:** Each physical node occupies `ring.virtual-nodes` positions; more virtual nodes distribute the blocks better (the variation in the number of blocks per node decreases).  
**Level:** U  
**Tests:**
  - `src/core/ring/tests.rs::more_virtual_nodes_spread_the_blocks_more_evenly`

---

### UC-ANE-005

**Case:** The GUID v7 hash distributes the messages uniformly (the timestamp in the high bits does not concentrate), both for the message and for the topic `id` (managing node).  
**Level:** U  
**Tests:**
  - `src/core/ring/tests.rs::the_hash_spreads_time_ordered_ids_over_the_whole_ring`

---

### UC-ANE-008

**Case:** The block's primary is the delivery owner of its messages.  
**Level:** C  
**Tests:**
  - `tests/replication.rs::a_publication_reaches_every_responsible_node_and_only_the_primary_owns_it`

---

### UC-ANE-009

**Case:** On a FIFO queue the position is the hash of `topic id + ":" + groupId`, not that of the message ID (UC-FIF-023).  
**Level:** U  
**Tests:**
  - `src/core/ring/tests.rs::a_fifo_group_has_one_position_for_all_its_messages`

---

### UC-ANE-010

**Case:** When the member table changes (join, leave, register failure), the ring is recomputed and the roles of each block change accordingly; without the node that failed, the ring goes back to the previous one.  
**Level:** U, C  
**Tests:**
  - `src/cluster/members/tests.rs::the_ring_follows_the_table`
  - `src/core/ring/tests.rs::the_ring_is_recalculated_from_the_members_and_goes_back_without_the_failed_node`
  - `tests/cluster.rs::nodes_join_through_the_balancer_and_end_with_the_same_table`
  - `tests/cluster.rs::a_member_that_does_not_confirm_aborts_the_join_and_the_node_tries_again`

---


## DEF: Topic and token definition replicated in the cluster

### UC-DEF-010

**Case:** The file stores **only the definition**  
**Then:** consumption data (depth, rates, histograms) never goes into it.  
**Level:** I  
**Tests:**
  - `tests/stored_definition.rs::the_file_keeps_only_the_definition_and_never_consumption_data`

---

### UC-DEF-011

**Case:** The dead-letter has no definition row in the `topics` table  
**Then:** it is derived from the source queue, created and deleted in the same operation.  
**Level:** I  
**Tests:**
  - `src/engine/topics/tests.rs::the_dead_letter_is_derived_from_its_queue_and_never_stored`

---

### UC-DEF-012

**Case:** Each token is a row of the `tokens` table of `_node.db` (with `id`, `name`, permissions, prefixes, dates, the salt and the salted hash of the secret, never the secret).  
**Level:** I  
**Tests:**
  - `tests/stored_definition.rs::each_token_is_a_row_with_the_salted_hash_and_never_the_secret`

---

### UC-DEF-025

**Case:** Each definition has an **owner** on the ring  
**Then:** the first active node at the hash position of `topic:<name>` (or `token:<id>`). The node that receives the client's call **proposes** the change to the owner (`definition-propose`), which decides; the API only answers when the change already also holds on the node that received the call.  
**Level:** C  
**Tests:**
  - `tests/definitions.rs::a_change_received_by_a_node_that_is_not_the_owner_is_decided_by_the_owner`
  - `tests/replication.rs::topic_definitions_reach_every_node_before_the_api_answers`

---

### UC-DEF-026

**Case:** The owner gives each change the next **version** (1, 2, 3...). Each node only applies a change of a version **greater than or equal to** the one it has  
**Then:** repeating is harmless and a late change (lower version) is ignored. All nodes end on the last version.  
**Level:** C  
**Tests:**
  - `tests/definitions.rs::a_late_change_does_not_bring_a_removed_topic_back`
  - `tests/definitions.rs::each_change_gets_the_next_version_and_every_node_ends_on_the_last`

---

### UC-DEF-027

**Case:** Removal leaves a **tombstone** with the version  
**Then:** a late creation or change, of a lower version, does not resurrect the topic (nor the revoked token).  
**Level:** C  
**Tests:**
  - `tests/definitions.rs::a_late_change_does_not_bring_a_removed_topic_back`

---

### UC-DEF-028

**Case:** Two creations of the same name at the same time, on different nodes, reach the same owner, which serializes them  
**Then:** one answers `201` and the other `409` `topic.already-exists`.  
**Level:** C  
**Tests:**
  - `tests/definitions.rs::two_nodes_creating_the_same_name_at_once_leave_one_topic_and_one_conflict`

---

### UC-DEF-029

**Case:** The owner checks the change against its own state before deciding  
**Then:** `create` of an existing name is `409` `topic.already-exists`; `update` or `delete` of an unknown topic is `404` `topic.not-found` (of a token, `token.not-found`); `delete` with an `expectedId` that does not match is `409` `cluster.conflict`. Nothing is applied on any node.  
**Level:** C  
**Tests:**
  - `tests/definitions.rs::two_nodes_creating_the_same_name_at_once_leave_one_topic_and_one_conflict`
  - `tests/definitions.rs::the_owner_refuses_a_change_that_does_not_fit_the_current_state`
  - `tests/replication.rs::topic_definitions_reach_every_node_before_the_api_answers`

---

### UC-DEF-030

**Case:** Before answering, the owner writes the change to an **heir**  
**Then:** the first other owner of the position that answers. If there are other owners and none answers, the change is refused with `503` `cluster.quorum-unavailable` and is not applied on any node.  
**Level:** C  
**Tests:**
  - `tests/definitions.rs::a_change_with_no_other_owner_reachable_fails_with_503`

---

### UC-DEF-031

**Case:** A node that does not answer does not prevent the change  
**Then:** the owner answers after the nodes that answer within `write.commit.timeout` and the owner and the heir queue the definition state for all peers in the channel's `definition` frame (D127); the node that did not answer receives it when the channel returns, or is excluded if the queue overflows. The node that returns starts to have the definition (or the revocation).  
**Level:** C  
**Tests:**
  - `tests/definitions.rs::a_topic_created_while_a_node_is_unreachable_reaches_it_when_it_returns`
  - `tests/definitions.rs::a_token_revoked_while_a_node_is_unreachable_stops_working_there_when_it_returns`

---

### UC-DEF-032

**Case:** Owner down and still in the table (until its exclusion)  
**Then:** the change fails with `503` `cluster.quorum-unavailable` and `Retry-After`, applying nothing, and the client repeats the call. If the owner is in failure, the code is `node.failed`. Reading stays local.  
**Level:** C  
**Tests:**
  - `tests/definitions.rs::a_change_whose_owner_is_unreachable_fails_with_503`

---

### UC-DEF-033

**Case:** `POST /cluster/definitions/propose` (`DefinitionProposal`  
**Then:** kind, operation, key, body and `expectedId`) and `POST /cluster/definitions/apply` (`DefinitionApply`: kind, key, version, `deleted` and body) answer with the decided `DefinitionApply`. The streams `GET /cluster/topics` and `/cluster/tokens` carry the `version` of each row. The token body carries only the `salt` and the `secretHash`, never the secret.  
**Level:** U, C  
**Tests:**
  - `src/cluster/protocol/tests.rs::every_request_survives_the_trip_to_http_and_back`
  - `src/cluster/protocol/tests.rs::the_routes_are_the_ones_of_the_document`
  - `tests/definitions.rs::a_change_received_by_a_node_that_is_not_the_owner_is_decided_by_the_owner`

---

### UC-DEF-034

**Case:** Tokens follow the same rule, with the token `id` as the key  
**Then:** creation, change and revocation go through the owner. Revocation takes effect at once on the nodes that answer and reaches the node that was down when it returns; `token.not-found` on revoking an unknown token.  
**Level:** C  
**Tests:**
  - `tests/definitions.rs::a_token_revoked_while_a_node_is_unreachable_stops_working_there_when_it_returns`
  - `tests/replication.rs::tokens_reach_every_node_and_a_new_node_pulls_them`

---

### UC-DEF-035

**Case:** Two copies of a definition with the **same version and different content** (the new attempt that reuses the version, or two nodes that thought they were owners) end up equal on every node, whatever the arrival order  
**Then:** the one with the **lowest fingerprint** wins (SHA-256 of the normalized body; removal has a single one). The tie is warned in the log and counted in `taba.cluster.definitions.conflicts`; repeating the equal copy is not a tie. It applies in `apply`, in the new node's load and in the reconciliation.  
**Level:** C  
**Tests:**
  - `tests/definitions.rs::two_copies_with_the_same_version_end_the_same_in_any_arrival_order`

---

### UC-DEF-036

**Case:** The node that synchronizes reads the source's **tombstones** (`GET /cluster/definitions/tombstones`  
**Then:** kind, key and the version of the removal, which the source still keeps) right after the topic and token streams. That way it knows the version already used by a removed definition: a late creation of a lower version does not resurrect it, and the recreation of the same name by it, if it becomes the owner, comes out with the next version and not with 1. A tombstone lower than the live version the node has is ignored; higher, it removes the definition.  
**Level:** U, C  
**Tests:**
  - `tests/definitions.rs::a_new_node_learns_the_tombstones_and_a_late_creation_does_not_bring_the_topic_back`

---

### UC-DEF-037

**Case:** The **heir** also takes the definition to the peers  
**Then:** the owner writes to it with `relay` and the heir queues the `definition` frame for all. If the owner does not reach a node (or goes down), the node receives the definition, and the removal (tombstone), through the heir.  
**Level:** C  
**Tests:**
  - `tests/definitions.rs::the_heir_carries_the_definition_to_a_node_the_owner_cannot_reach`

---

### UC-DEF-038

**Case:** A node that was down during several changes of the same definition receives only its **latest state** when the channel returns  
**Then:** the new frame replaces the old one in the peer's queue. There is no pending list on the owner.  
**Level:** C  
**Tests:**
  - `tests/definitions.rs::a_node_that_was_down_gets_the_latest_state_of_each_definition_from_the_queue`

---

### UC-DEF-039

**Case:** Each node writes to the `definition_versions` table of `_node.db` the **version** of every topic and token it applied and the **tombstone** of every removal, at the same point where it writes the definition  
**Then:** the rows survive a process restart and are read at start **together with the definitions** the node resumes from disk: a row stays only if its definition is there (a topic with the same `topicId`), and a tombstone stays until it expires (1 hour). Removing the definition, the new node's `wipe` and the join's final check delete the rows.  
**Level:** U and C  
**Tests:**
  - `storage/versions/tests.rs::versions_and_tombstones_with_the_topic_id_survive_reopening_the_database`
  - `storage/versions/tests.rs::saving_again_replaces_the_row_and_delete_tolerates_a_missing_one`
  - `storage/versions/tests.rs::old_tombstones_are_dropped_and_clear_empties_the_table`
  - `cluster/replication/definitions/tests.rs::the_stored_versions_of_the_definitions_that_were_loaded_come_back_with_their_topic_id`
  - `cluster/replication/definitions/tests.rs::a_tombstone_is_kept_until_it_expires`
  - `cluster/replication/definitions/tests.rs::a_live_row_without_its_definition_is_dropped`
  - `tests/definition_versions.rs::every_node_writes_the_version_and_the_tombstone_with_the_topic_id_to_its_database`
  - `tests/definition_versions.rs::a_new_node_stores_the_tombstones_it_learns_with_the_topic_id`

---

### UC-DEF-040

**Case:** A topic's tombstone and version keep the topic's **`topicId`** (a topic recreated with the same name has another `topicId`)  
**Then:** the old topic's tombstone neither erases nor describes the recreated topic: at start, a row with another `topicId` is discarded and the topic stays. The tombstone reaches the new node with the `topicId` in the `GET /cluster/definitions/tombstones` stream (optional `topicId` field: a source that does not send it is still understood).  
**Level:** U and C  
**Tests:**
  - `cluster/replication/definitions/tests.rs::a_row_of_another_life_of_the_topic_does_not_describe_the_recreated_one`
  - `tests/definition_versions.rs::every_node_writes_the_version_and_the_tombstone_with_the_topic_id_to_its_database`
  - `tests/definition_versions.rs::a_new_node_stores_the_tombstones_it_learns_with_the_topic_id`

---

### UC-DEF-041

**Case:** A node **takes over the disk** on a cold start
**Then:** it reads topics, tokens, versions and tombstones from `_node.db`, serves with them without waiting for the cluster, and the nodes that join receive them from it. The node's log of excluded messages goes on from the previous life's (the start date goes back to its own), or no life would be inside the window.
**Level:** C
**Tests:**
  - `tests/cold_start.rs::every_node_comes_back_at_once_and_the_one_with_the_lowest_old_id_starts_the_cluster`

---

### UC-DEF-042

**Case:** A node that **joins a cluster that is already up**
**Then:** it joins clean: the definitions of its disk are deleted before the synchronization and do not override the cluster's (a topic deleted while it was away does not come back).
**Level:** C
**Tests:**
  - `tests/cold_start.rs::a_node_that_joins_a_running_cluster_does_not_impose_the_definitions_of_its_disk`

---

### UC-DEF-009

**Case:** The topic definition is always persisted in the `topics` table of `${storage.dir}/_node.db` (one row per topic, no file per topic), written at the commit on each node, and updated or removed with the definition.  
**Level:** I, C  
**Tests:**
  - `src/storage/topics/tests.rs::saving_again_replaces_the_row`
  - `src/storage/topics/tests.rs::definitions_are_not_files_and_names_differing_in_case_are_different_topics`
  - `tests/topics.rs::definitions_are_saved_in_the_node_database_and_resumed_after_a_restart`

---

### UC-DEF-015

**Case:** The new node pulls the topic table through `GET /cluster/topics` (NDJSON stream ordered by `id`) from a node with the **lowest load** by the heartbeat; tied or without load data, a **random** node.  
**Level:** C  
**Tests:**
  - `tests/replication.rs::a_new_node_pulls_the_topic_table_after_it_joins`

---

### UC-DEF-016

**Case:** The topic table is **not** in the join response (only the node table).  
**Level:** C  
**Tests:**
  - `tests/replication.rs::a_new_node_pulls_the_topic_table_after_it_joins`

---

### UC-DEF-022

**Case:** The tokens are pulled through `GET /cluster/tokens` together with the topic table, from the same source and with the same rules (direct load, events in the database, final check).  
**Level:** C  
**Tests:**
  - `tests/replication.rs::tokens_reach_every_node_and_a_new_node_pulls_them`

---

### UC-DEF-024

**Case:** Each topic's definition is written to the `topics` table of `_node.db` in a transaction (never a half row), and names that differ only in uppercase (`Pedidos` and `pedidos`) are different topics, on any disk.  
**Level:** U, I  
**Tests:**
  - `src/engine/messages/tests.rs::topics_that_differ_only_in_case_keep_separate_folders`
  - `src/storage/messages/tests.rs::topic_folders_are_safe_for_case_insensitive_disks`
  - `src/storage/topics/tests.rs::definitions_are_not_files_and_names_differing_in_case_are_different_topics`
  - `tests/topics.rs::definitions_are_saved_in_the_node_database_and_resumed_after_a_restart`

---


## ENT: Delivery on the owner: ready list, `take`, long polling

### UC-ENT-001

**Case:** Each message has a single delivery owner  
**Then:** the block's primary. Only it puts it in its ready list; a replica does not enter the list.  
**Level:** U, C  
**Tests:**
  - `src/engine/messages/tests/cluster.rs::only_the_owner_puts_a_message_in_the_delivery_lists`
  - `tests/replication.rs::a_publication_reaches_every_responsible_node_and_only_the_primary_owns_it`

---

### UC-ENT-002

**Case:** With three nodes A, B and C, each is primary of part of the messages  
**Then:** each one's ready list has only its own, and the union of the lists is the complete topic.  
**Level:** C  
**Tests:**
  - `tests/replication.rs::a_get_on_any_node_delivers_what_the_other_nodes_own`

---

### UC-ENT-004

**Case:** When a block's primary changes (join, leave, rebalancing), the thread redoes the filter of the affected blocks. A block in synchronization does not deliver.  
**Level:** C  
**Tests:**
  - `src/engine/messages/tests/cluster.rs::when_the_ring_changes_the_owner_is_recomputed_from_the_metadata`

---

### UC-ENT-008

**Case:** The ready list is kept per topic on each node, in memory, with `delivery.ready-list.size` IDs (default 1000).  
**Level:** U  
**Tests:**
  - `src/engine/messages/index/bounded_tests.rs::the_ready_list_holds_at_most_the_configured_size_and_the_counters_stay_exact`
  - `src/engine/messages/tests/expiry.rs::a_small_ready_list_still_delivers_every_message_exactly_once`
  - `src/engine/messages/tests/bounded.rs::the_index_keeps_no_more_entries_than_the_window_and_the_list_hold`
  - `src/engine/messages/tests/bounded.rs::reopening_a_topic_rebuilds_the_counts_and_the_window_from_the_disk`
  - `src/engine/messages/tests/cluster.rs::the_owner_reserves_and_aborts_with_small_lists_as_with_large_ones`
  - `src/engine/messages/tests/bounded.rs::the_oldest_message_comes_from_the_age_order_of_memory_and_disk`

---

### UC-ENT-009

**Case:** A thread refills the list when the semaphore opens room (committed delivery, ID leaving), refilling the amount that opened, without querying for nothing.  
**Level:** U  
**Tests:**
  - `src/engine/messages/index/bounded_tests.rs::only_the_room_that_opened_is_refilled_and_a_full_list_costs_nothing`
  - `src/engine/messages/index/bounded_tests.rs::when_publications_empty_the_old_side_the_refill_brings_a_batch_from_the_old_end`
  - `src/engine/messages/tests/bounded.rs::ack_and_visibility_work_on_a_message_the_index_only_counts`

---

### UC-ENT-010

**Case:** The refill follows the accordion  
**Then:** two cursors over the node's messages (from the oldest forwards and from the newest backwards, by GUID v7, in memory and on disk), alternating the two ends.  
**Level:** U  
**Tests:**
  - `src/engine/messages/index/bounded_tests.rs::the_refill_walks_two_cursors_alternating_the_oldest_and_the_newest_end`

---

### UC-ENT-011

**Case:** Delivery consumes the two ends **interleaved**  
**Then:** the oldest, the newest, the second oldest, the second newest.  
**Level:** U  
**Tests:**
  - `src/engine/messages/index/tests.rs::delivery_interleaves_the_two_ends_oldest_newest_second_oldest_second_newest`

---

### UC-ENT-012

**Case:** A new message that arrives at the owner enters the list directly if there is room and the new-end cursor is at the end; otherwise it is found later by the thread.  
**Level:** U  
**Tests:**
  - `src/engine/messages/index/bounded_tests.rs::a_new_message_enters_the_list_if_there_is_room_and_nothing_waits_else_the_cursor_finds_it`

---

### UC-ENT-013

**Case:** On receiving the commit of a delivery, the node removes the ID from the list. The primary is always in the quorum, so the message stops being a candidate for a new delivery on the very node that delivered it at the same instant the client receives it.  
**Level:** C  
**Tests:**
  - `src/engine/messages/tests/cluster.rs::a_candidate_is_reserved_until_the_quorum_commits_or_aborts`
  - `src/engine/messages/tests/cluster.rs::the_owner_reserves_and_aborts_with_small_lists_as_with_large_ones`

---

### UC-ENT-014

**Case:** The message whose invisibility expires returns to the list by the GUID v7 position, **not** by the scan; if the list is full, the **middle** ID leaves to make room (the border of the side the new ID enters by: a message published now takes the place of the newest end and the oldest end stays whole, D194) and is refilled later (no message is lost).  
**Level:** U  
**Tests:**
  - `src/engine/messages/index/bounded_tests.rs::a_returning_message_enters_by_its_position_and_the_middle_id_leaves_when_full`
  - `src/engine/messages/index/bounded_tests.rs::a_new_message_in_a_full_window_takes_the_place_of_the_new_side_and_keeps_the_old_one`

---

### UC-ENT-015

**Case:** The `GET` only queries the list, without scanning memory and disk at each call.  
**Level:** U  
**Tests:**
  - `src/engine/messages/index/bounded_tests.rs::choosing_the_next_message_only_reads_the_list_and_scans_nothing`
  - `src/engine/messages/tests/expiry.rs::a_small_ready_list_still_delivers_every_message_exactly_once`
  - `src/engine/messages/tests/bounded.rs::small_lists_choose_the_same_messages_as_large_ones`
  - `src/storage/messages/tests.rs::the_end_of_a_group_is_read_by_an_index_in_id_order`

---

### UC-ENT-017

**Case:** Scenario 2  
**Then:** empty local list and another node has: the node queries the in-memory table, chooses a node that has ready messages, calls `POST /cluster/topics/{topic}/messages/take`; the owner does the register + commit and returns the message, which the node passes on to the client.  
**Level:** C  
**Tests:**
  - `tests/replication.rs::a_get_on_any_node_delivers_what_the_other_nodes_own`
  - `tests/replication.rs::a_get_right_after_the_channels_reopen_still_asks_the_other_owners`

---

### UC-ENT-019

**Case:** The peer is drawn with a **weight** proportional to the ready messages reported in the heartbeat; without quantity information, the draw is uniform.  
**Level:** U  
**Tests:**
  - `src/cluster/replication/signals/tests.rs::the_peer_is_drawn_with_a_weight_proportional_to_the_ready_ones_it_said`
  - `src/cluster/replication/signals/tests.rs::without_the_quantity_of_some_peer_the_draw_is_uniform`
  - `src/cluster/replication/signals/tests.rs::a_peer_that_said_zero_still_has_a_chance_and_every_peer_comes_once`

---

### UC-ENT-022

**Case:** `take` on a node in drain answers an empty list; on a node in synchronization, `503` `cluster.node-syncing`.  
**Level:** C  
**Tests:**
  - `tests/drain_cluster.rs::a_draining_node_answers_take_empty_and_the_peers_stop_asking`

---

### UC-ENT-023

**Case:** Scenario 3  
**Then:** no node has a message: the `GET` with `waitTime > 0` becomes a local listener, and the node tells the others, only once, "the topic has listeners here".  
**Level:** C  
**Tests:**
  - `tests/replication.rs::a_long_poll_on_one_node_is_woken_by_a_message_that_arrives_at_another`

---

### UC-ENT-024

**Case:** A new ready message on the **node itself** goes straight to the first local listener, with no traffic between nodes.  
**Level:** C  
**Tests:**
  - `tests/replication.rs::a_long_poll_on_one_node_is_woken_by_a_message_that_arrives_at_another`

---

### UC-ENT-025

**Case:** A new ready message on **another node** with a known listener  
**Then:** the owner sends the notice, the listener's node does the `take` only with that node and delivers to the listener. If the message was already taken by another, the listener goes back to waiting.  
**Level:** C  
**Tests:**
  - `tests/replication.rs::a_long_poll_on_one_node_is_woken_by_a_message_that_arrives_at_another`

---

### UC-ENT-031

**Case:** Delivery metrics  
**Then:** `taba.delivery.ready`, `taba.delivery.redeliveries`, `taba.delivery.longpoll.waiting`, `taba.delivery.longpoll.outcome` (`delivered`, `empty`, `disconnected`) and `taba.delivery.take` (`in` and `out`; `delivered`, `empty`, `error`).  
**Level:** C  
**Tests:**
  - `tests/metrics.rs::long_polling_is_counted_while_waiting_and_by_outcome`

---

### UC-ENT-032

**Case:** On a plain queue in a cluster, the owner delivers alone and the other responsible nodes learn of the delivery after it (D199)  
**Then:** the `GET` makes no `commit` of a delivery and does not wait for another node: it delivers even when no other node can be reached, and those nodes keep the delivery before; when they can be reached, every copy ends up with the `receiptToken` of the delivery; an ack that reaches the copies before the publication does waits for it and answers `204`.  
**Level:** C  
**Tests:**
  - `tests/batch.rs::on_a_plain_queue_the_owner_delivers_alone_and_the_other_nodes_learn_of_the_delivery_after`
  - `tests/replication.rs::on_a_plain_queue_a_get_delivers_even_when_no_other_node_learns_of_the_delivery`
  - `tests/replication.rs::an_ack_that_reaches_the_copies_before_the_publication_waits_for_them_instead_of_failing`

---

### UC-ENT-033

**Case:** A stream session holds several subscriptions (a queue, a visibility and a credit each) and waits for any of them; the long polling of `GET` is the session of one subscription with `maxMessages` as credit and `waitTime` as deadline  
**Then:** a subscription never receives more than its credit; a message in any queue of the session, a credit given or a subscription changed wakes it; a cancelled subscription takes nothing; a queue that disappears ends only its own subscription; a `GET` with ready messages answers without waiting and without registering interest in the cluster; every long polling, cluster and chaos test passes on top of it unchanged ([12](12-delivery.md#pushed-delivery-the-stream-core))  
**Level:** U, C  
**Tests:**
  - `src/engine/stream/tests.rs::a_subscription_never_gets_more_than_its_credit`
  - `src/engine/stream/tests.rs::one_session_wakes_for_a_message_in_any_of_its_queues`
  - `src/engine/stream/tests.rs::a_cancelled_subscription_takes_nothing_and_a_deleted_queue_ends_its_own`
  - `src/engine/stream/tests.rs::the_long_poll_is_one_subscription_with_a_deadline`
  - `tests/stream.rs::a_session_on_one_node_receives_from_many_queues_published_on_any_node`

---

### UC-ENT-034

**Case:** A `GET` without `waitTime` on a node that has no ready messages, while an owner the signals say has ready ones is behind a down or silent channel  
**Then:** `503` `delivery.unavailable` with `Retry-After`, never an empty `200`, which the client would read as an empty queue; a `GET` with `waitTime` becomes a listener and is not affected ([12](12-delivery.md#what-happens-inside), D247.1)  
**Level:** C  
**Tests:**
  - `tests/replication.rs::a_get_without_wait_answers_empty_while_the_owners_with_ready_messages_are_out_of_reach`

---


## CAN: Permanent channel between nodes and signal queues

### UC-CAN-001

**Case:** There is one WebSocket channel per pair of nodes (full mesh), shared by all topics  
**Then:** N nodes have N−1 channels each (`taba.cluster.channel.connections`).  
**Level:** C  
**Tests:**
  - `tests/channel.rs::every_node_has_one_channel_to_each_other_node_and_measures_it`

---

### UC-CAN-002

**Case:** The channel carries only small signals, never the content of the messages nor long lists.  
**Level:** C  
**Tests:**
  - `src/cluster/protocol/tests.rs::channel_frames_are_small_json_signals_with_a_type_and_never_carry_message_content`

---

### UC-CAN-003

**Case:** `GET /cluster/channel` upgrades to WebSocket (`101`) only for whoever is in the member table; whoever is not receives `403` `cluster.not-member` **before** the upgrade.  
**Level:** C  
**Tests:**
  - `tests/channel.rs::the_node_that_joins_calls_every_member_and_only_members_are_answered`

---

### UC-CAN-004

**Case:** The frames are JSON with the `type` field  
**Then:** `keepalive`, `listeners`, `ready`, `notify`, `node-state` and `confirm`, each with the defined fields.  
**Level:** U, C  
**Tests:**
  - `src/cluster/protocol/tests.rs::channel_frames_are_small_json_signals_with_a_type_and_never_carry_message_content`

---

### UC-CAN-005

**Case:** The `keepalive` is a message of its own (not the WebSocket ping/pong), sent every `cluster.channel.keepalive.interval`, with the node's date and time, the load, the monitoring summary and the ready messages per topic (only topics with ready ones, up to `cluster.channel.keepalive.max-topics`).  
**Level:** C  
**Tests:**
  - `tests/channel.rs::the_keepalive_carries_the_time_the_state_the_version_and_the_busiest_topics_up_to_the_limit`

---

### UC-CAN-006

**Case:** The `keepalive` **has no `seq`**, is neither confirmed nor resent  
**Then:** the next one replaces it.  
**Level:** U, C  
**Tests:**
  - `src/cluster/protocol/tests.rs::channel_messages_are_json_text_and_the_confirm_is_told_by_its_type`
  - `tests/channel.rs::frames_are_confirmed_after_processing_and_a_repeated_seq_is_ignored`

---

### UC-CAN-007

**Case:** The state signals are sent **only on changes** (listeners 0→1 and →0; ready empty→not empty and the reverse), not at each call.  
**Level:** C  
**Tests:**
  - `src/engine/messages/tests/cluster.rs::the_ready_signal_fires_only_when_the_state_changes`

---

### UC-CAN-008

**Case:** On opening the channel, each side first sends a snapshot (a `listeners` and a `ready` for each topic in which the state is true) and only then the changes. A node in synchronization only consumes it when it becomes ready.  
**Level:** C  
**Tests:**
  - `tests/channel.rs::a_channel_opens_with_a_snapshot_of_the_state_the_listeners_and_the_ready_topics`

---

### UC-CAN-009

**Case:** Every frame, except `keepalive` and `confirm`, carries an increasing `seq` per channel and per direction. The receiver returns the `confirm` (possibly grouping several `seqs`) **after processing**.  
**Level:** U, C  
**Tests:**
  - `src/cluster/channel/queue/tests.rs::frames_have_increasing_seq_and_leave_the_queue_only_when_confirmed`
  - `tests/channel.rs::frames_are_confirmed_after_processing_and_a_repeated_seq_is_ignored`

---

### UC-CAN-010

**Case:** The sender only removes the signal from the output queue on receiving the `confirm`; if the channel drops, it resends on reconnection what was left unconfirmed, and what was confirmed is never repeated.  
**Level:** C  
**Tests:**
  - `src/cluster/channel/queue/tests.rs::frames_have_increasing_seq_and_leave_the_queue_only_when_confirmed`
  - `tests/channel.rs::a_signal_without_confirm_waits_in_the_queue_and_goes_out_when_the_channel_returns`

---

### UC-CAN-011

**Case:** A `seq` already processed and resent (lost confirmation) is ignored by the receiver (it is enough to keep the highest processed `seq`).  
**Level:** U, C  
**Tests:**
  - `tests/channel.rs::frames_are_confirmed_after_processing_and_a_repeated_seq_is_ignored`

---

### UC-CAN-012

**Case:** The node that joins or returns actively connects to each node of the table it received as a response; the others only accept. A node only accepts a connection from whoever is in its table.  
**Level:** C  
**Tests:**
  - `tests/channel.rs::the_node_that_joins_calls_every_member_and_only_members_are_answered`

---

### UC-CAN-013

**Case:** Drop with both nodes alive  
**Then:** the node that detects it first reconnects. If both open a connection at the same time, the node with the **lowest ID hash** closes the one it opened and keeps the one opened by the other: always one channel per pair.  
**Level:** U, C  
**Tests:**
  - `src/cluster/channel/tests.rs::of_two_connections_the_one_opened_by_the_node_with_the_larger_hash_stays`
  - `src/cluster/channel/tests.rs::the_same_side_opening_again_replaces_the_dead_connection`
  - `src/cluster/channel/tests.rs::both_nodes_keep_the_same_connection_in_any_order_of_arrival`
  - `tests/channel.rs::two_connections_at_once_end_with_a_single_channel_per_pair`

---

### UC-CAN-014

**Case:** Process restart  
**Then:** the node loses memory (including the member table, which is not persisted) and returns as a new node, through the register; it is the one that opens the channels.  
**Level:** C  
**Tests:**
  - `tests/failures.rs::a_node_that_restarts_with_the_same_address_waits_for_the_vote_and_joins_as_a_new_node`
  - `tests/failures.rs::a_node_that_restarts_before_the_fall_is_detected_answers_wrong_node_and_is_replaced`

---

### UC-CAN-015

**Case:** On each owner node there is one responsible per topic (active only while there are listeners on some node and new messages to announce). The messages that become ready are accumulated for `cluster.notify.window` (default 100 ms) and become **one** notice, with the quantity.  
**Level:** U, C  
**Tests:**
  - `tests/notify.rs::the_ready_messages_of_a_window_become_one_notice_with_the_quantity`

---

### UC-CAN-016

**Case:** The notice goes to **one** node with a listener at a time, rotating among those that have one; the responsible waits `cluster.notify.wait` for the node to come fetch (`take`). If it does not come, it moves on to the next node with a listener and repeats the cycle, until the announced messages or the nodes with a listener run out.  
**Level:** C  
**Tests:**
  - `tests/notify.rs::the_notice_goes_to_one_listener_at_a_time_and_passes_on_when_nobody_comes`

---

### UC-CAN-017

**Case:** The notice is a hint  
**Then:** whoever receives it goes to fetch and may find nothing (`taba.cluster.channel.notifications` with `outcome` `fetched` or `empty`).  
**Level:** C  
**Tests:**
  - `tests/notify.rs::a_notice_is_a_hint_that_ends_fetched_or_empty`

---

### UC-CAN-018

**Case:** There is one output queue per destination node (a write thread empties it without blocking the producer) and one input queue per source node (processing separate from the socket read).  
**Level:** U, C  
**Tests:**
  - `tests/channel.rs::each_peer_has_an_out_queue_and_an_in_queue_that_drain`

---

### UC-CAN-019

**Case:** With the channel down, **state** signals of the same topic replace each other in the queue (only the last matters); old notices are discarded (`taba.cluster.channel.queue.dropped` with `coalesced` and `expired`).  
**Level:** U  
**Tests:**
  - `src/cluster/channel/queue/tests.rs::state_signals_of_the_same_topic_replace_each_other_and_notices_do_not`
  - `src/cluster/channel/queue/tests.rs::old_notices_are_dropped_and_old_states_are_kept`

---

### UC-CAN-020

**Case:** The output queue exceeds `cluster.channel.queue.max-size` or `cluster.channel.queue.max-age`  
**Then:** the node whose channel is down is treated as **failed** and the exclusion vote is opened, without waiting for the end of the reconnections (`dropped` with `overflow`).  
**Level:** C  
**Tests:**
  - `src/cluster/channel/queue/tests.rs::the_queue_overflows_by_size_or_by_age`
  - `tests/channel.rs::a_queue_that_waits_too_long_opens_the_vote_without_waiting_for_the_retries`

---

### UC-CAN-021

**Case:** Reconnection **before** the vote concludes  
**Then:** nothing changes, the nodes resume sending the pending signals from where they stopped.  
**Level:** C  
**Tests:**
  - `tests/channel.rs::a_channel_that_returns_before_the_retries_end_changes_nothing`

---

### UC-CAN-022

**Case:** Vote concluded  
**Then:** all nodes discard the queues (output and input) for the excluded node and stop accumulating. If the node returns, it redoes the bootstrap with new, empty queues.  
**Level:** C  
**Tests:**
  - `tests/failures.rs::once_the_exclusion_is_decided_the_nodes_drop_the_channel_and_the_return_starts_with_empty_queues`

---

### UC-CAN-023

**Case:** The `node-state` signal with `state: draining`  
**Then:** the peers stop asking `take` of that node and choosing it as a load source.  
**Level:** C  
**Tests:**
  - `tests/drain_cluster.rs::a_draining_node_answers_take_empty_and_the_peers_stop_asking`

---

### UC-CAN-024

**Case:** Channel metrics  
**Then:** `taba.cluster.channel.state` per peer, `rtt`, `reconnects`, `queue.out` and `queue.in` (the input queue per source node).  
**Level:** C  
**Tests:**
  - `tests/channel.rs::every_node_has_one_channel_to_each_other_node_and_measures_it`

---

### UC-CAN-025

**Case:** The channel call carries the destination's `nodeId` (`to`)  
**Then:** the new process that serves the same IP and port (another ID, for example a quick restart) answers `421` `cluster.wrong-node` before any other check, and the sender counts the channel as down. The vote opens, the old node leaves the table and the new one joins (D100).  
**Level:** C  
**Tests:**
  - `tests/failures.rs::a_node_that_restarts_before_the_fall_is_detected_answers_wrong_node_and_is_replaced`

---

### UC-CAN-026

**Case:** The channel call **without** `to` (empty) does not check the destination  
**Then:** whoever calls without knowing the ID of the node it looks for (the test route, a version that does not send it) is treated as before, without `421` (D100).  
**Level:** C  
**Tests:**
  - `tests/channel.rs::a_channel_call_without_the_destination_id_is_not_checked_against_it`

---

### UC-CAN-027

**Case:** The channel's `membership` frame **is neither replaced nor expires**  
**Then:** unlike `ready` (which the last replaces) and `notify` (which expires), a membership change stays in the output queue until the peer's `confirm`. A queue that grows too much already makes the peer a failed node.  
**Level:** U  
**Tests:**
  - `src/cluster/channel/queue/tests.rs::a_membership_change_is_never_replaced_and_never_expires`

---

### UC-CAN-028

**Case:** The channel's `definition` frame is **replaced** by the newest of the same definition (same kind and same key) in the output queue; another kind or another name does not replace it, and it does not expire.  
**Level:** U  
**Tests:**
  - `src/cluster/channel/queue/tests.rs::a_definition_frame_is_replaced_by_the_newer_of_the_same_definition_and_never_expires`

---

### UC-CAN-029

**Case:** A channel opened by a node the peers do **not know yet** is refused **without blocking the node**  
**Then:** `accept` looks the peer up, asks `sync_members` to adjust the channels to the table and looks again; whoever is still unknown is dropped. It never locks the peers a second time while it holds them (that deadlock stopped the node for good: doc 36f, "A channel accept that locked the peers twice").  
**Level:** C  
**Tests:**
  - `tests/channel.rs::a_channel_from_a_node_the_peers_do_not_know_yet_is_refused_without_blocking_the_node`

---

### UC-CAN-030

**Case:** After a fall both nodes open the channel, and the attempt of one **fails after the connection of the other was accepted**  
**Then:** the channel stays up on the connection that was accepted, and the node goes on asking the peer for its ready messages. The failed attempt does not count towards the vote.  
**Level:** C  
**Tests:**
  - `tests/channel.rs::an_attempt_that_fails_after_the_peer_opened_the_channel_does_not_take_it_down`

---


## INV: Invisibility on the owner and on the replicas

### UC-INV-001

**Case:** The metadata are `deliveryCount`, `invisibleUntil` (absolute date) and `receiptToken`, stored and replicated together  
**Then:** in the same register + commit, in memory or in the topic's local database.  
**Level:** U, C  
**Tests:**
  - `src/storage/messages/tests.rs::the_delivery_metadata_lives_in_the_message_row_and_survives_a_reopening`
**Note:** Only the unit part (U) is proven; the full level is U, C.

---

### UC-INV-003

**Case:** The `receiptToken` is generated by the owner at each delivery; the node compares it with that of the metadata on ack and on `PUT`, and answers `409` if different, changing nothing. The change keeps the same token.  
**Level:** U, C  
**Tests:**
  - `src/engine/messages/tests/cluster.rs::the_registration_of_a_visibility_is_checked_against_the_message`

---

### UC-INV-004

**Case:** Message in memory  
**Then:** metadata in memory. Message on disk: row in the topic database's `messages` table (`id`, position, `group_id`, `contentType`, `deliveryCount`, `invisibleUntil`, `receiptToken`), updated at the commit and removed with the message on ack. Changing the invisibility of a message on disk updates only the row, without touching the body.  
**Level:** I  
**Tests:**
  - `src/engine/messages/index/tests.rs::an_inserted_message_with_a_future_deadline_starts_in_processing`

---

### UC-INV-005

**Case:** The states of the message for the owner  
**Then:** **ready** (`invisibleUntil` absent or in the past), **invisible** (in the future) and **removed** (ack).  
**Level:** U  
**Tests:**
  - `src/engine/messages/index/tests.rs::a_message_is_ready_invisible_or_removed_by_its_deadline`

---

### UC-INV-006

**Case:** Delivery  
**Then:** propagates a new `invisibleUntil` and a new `receiptToken`, `deliveryCount` +1, removes the ID from the ready list and inserts ID and deadline in the owner's invisible list.  
**Level:** C  
**Tests:**
  - `src/engine/messages/tests/cluster.rs::a_candidate_is_reserved_until_the_quorum_commits_or_aborts`
  - `tests/replication.rs::a_get_on_any_node_delivers_what_the_other_nodes_own`

---

### UC-INV-007

**Case:** Change  
**Then:** propagates the new `invisibleUntil`, `deliveryCount` does not change, ready list does not change (with `0`, the owner inserts the ID, as on an expiry) and the invisible list replaces the deadline (with `0`, removes).  
**Level:** C  
**Tests:**
  - `tests/replication.rs::the_visibility_can_be_changed_and_an_expired_one_is_redelivered_without_propagation`

  - `src/engine/messages/tests/cluster.rs::a_replicated_delivery_older_than_a_change_of_deadline_does_not_bring_the_deadline_back`
---

### UC-INV-008

**Case:** Ack  
**Then:** removes the message and the metadata and removes the entry from the invisible list.  
**Level:** C  
**Tests:**
  - `src/engine/messages/tests/cluster.rs::the_ack_removes_the_copy_and_only_the_owner_counts_it`
  - `tests/replication.rs::an_ack_on_any_node_removes_the_message_everywhere_and_a_stale_token_is_refused`
  - `tests/replication.rs::an_ack_of_a_gone_message_answers_404_even_when_the_primary_answers_last`

---

### UC-INV-010

**Case:** The register is exclusive  
**Then:** the node rejects if there is already another pending for the message (`409` `cluster.conflict`) or, on a delivery, if it is already invisible. On change and ack, also if the `receiptToken` does not match (`409` `message.stale-receipt`). On a plain queue only the owner checks the deadline and the `receiptToken`; the other nodes only check that the message exists (UC-INV-033).  
**Level:** C  
**Tests:**
  - `src/engine/messages/tests/cluster.rs::the_registration_of_a_visibility_is_checked_against_the_message`
  - `tests/replication.rs::an_ack_on_any_node_removes_the_message_everywhere_and_a_stale_token_is_refused`
  - `tests/replication.rs::an_ack_of_a_gone_message_answers_404_even_when_the_primary_answers_last`
  - `src/cluster/replication/replica/tests.rs::a_register_holds_the_message_while_its_check_runs`
  - `src/cluster/replication/replica/tests.rs::a_register_whose_check_fails_releases_the_message`

---

### UC-INV-012

**Case:** Failure before the quorum  
**Then:** retry and, when exhausted, rollback of the pending one; the owner's lists are **not** touched and the message stays as it was. Failure on the replicas outside the quorum: no rollback, the owner insists up to the ceiling.  
**Level:** C  
**Tests:**
  - `tests/replication.rs::an_ack_that_cannot_reach_the_primary_fails_and_the_message_stays`
  - `tests/fifo_cluster.rs::a_get_whose_registrations_fail_answers_503_and_leaves_the_messages_ready`

---

### UC-INV-013

**Case:** `POST .../visibility/register` with `kind` `delivery` (carrying `deliveryCount`, new token) or `change` (the client's `receiptToken` must match the current one); `commit` and `rollback` with `OperationRef`; errors `404` `message.not-found`, `409` `cluster.conflict` and `409` `message.stale-receipt`.  
**Level:** C  
**Tests:**
  - `src/cluster/protocol/tests.rs::every_request_survives_the_trip_to_http_and_back`

---

### UC-INV-014

**Case:** The delivery's `commit` removes the ID from the node's ready list, and the primary **always receives** that call before the response to the client.  
**Level:** C  
**Tests:**
  - `tests/replication.rs::a_get_on_any_node_delivers_what_the_other_nodes_own`

---

### UC-INV-016

**Case:** The expiry **does not propagate**  
**Then:** nothing is written to the metadata nor sent to the replicas; `deliveryCount` only goes up at the next delivery.  
**Level:** C  
**Tests:**
  - `tests/replication.rs::the_visibility_can_be_changed_and_an_expired_one_is_redelivered_without_propagation`

---

### UC-INV-017

**Case:** The owner's thread looks at the head of the invisible list, sleeps until its deadline (with a short ceiling to react to changes and earlier entries) and, on expiry, removes the entry and **checks** the metadata  
**Then:** the message still exists, the node is still the owner and the deadline is still the entry's; otherwise it discards and moves on.  
**Level:** U  
**Tests:**
  - `src/engine/messages/index/bounded_tests.rs::the_head_is_taken_out_and_checked_and_a_pair_that_is_not_the_messages_is_dropped`
  - `src/engine/messages/tests/expiry.rs::pairs_over_the_ceiling_wait_in_the_expiry_table_and_come_back_on_time`
  - `src/engine/messages/tests/bounded.rs::reopening_a_topic_rebuilds_the_counts_and_the_window_from_the_disk`

---

### UC-INV-018

**Case:** After the check, the message enters the ready list by the GUID v7 position (near the old end); with the list full, the middle ID leaves.  
**Level:** U  
**Tests:**
  - `src/engine/messages/index/bounded_tests.rs::after_the_check_the_message_joins_the_ready_list_by_its_position_and_the_middle_leaves`

---

### UC-INV-019

**Case:** Once the check passes with `deliveryCount ≥ maxDeliveries`, the message does **not** return to the list  
**Then:** it goes to the dead-letter. A message expired by `ttl` is also discarded, without returning.  
**Level:** U, C  
**Tests:**
  - `src/engine/messages/tests/cluster.rs::the_owner_queues_the_dead_letter_move_once_and_can_try_again_after_a_failure`
  - `tests/replication.rs::a_message_that_spent_its_deliveries_moves_to_the_dead_letter_on_every_node`

---

### UC-INV-020

**Case:** On the FIFO queue, the message that comes back is the head of the group; the group stops being busy and enters the ready list by the ID position, without the middle-of-the-list rule.  
**Level:** U  
**Tests:**
  - `src/engine/messages/index/tests.rs::in_a_fifo_queue_the_returning_message_is_the_group_head_and_frees_the_group`
  - `src/engine/messages/index/bounded_tests.rs::on_a_fifo_queue_the_ready_list_has_no_ceiling_and_no_middle_rule`
  - `src/engine/messages/tests/bounded.rs::small_lists_choose_the_same_messages_as_large_ones`

---

### UC-INV-021

**Case:** If the invisible list empties and there are still rows in the expiry table, the thread does the reload before sleeping.  
**Level:** U  
**Tests:**
  - `src/engine/messages/index/bounded_tests.rs::when_the_list_empties_with_pairs_in_the_table_the_reload_is_asked_for_before_sleeping`

---

### UC-INV-022

**Case:** The invisible list is, per topic and only on the owner, a list of (ID, `invisibleUntil`) pairs ordered by deadline, with at most `delivery.invisible-list.size` entries; lookup by ID for change and ack.  
**Level:** U  
**Tests:**
  - `src/engine/messages/index/bounded_tests.rs::the_invisible_list_is_ordered_by_deadline_with_a_ceiling_and_found_by_id`
  - `src/engine/messages/tests/bounded.rs::the_index_keeps_no_more_entries_than_the_window_and_the_list_hold`

---

### UC-INV-023

**Case:** Inclusion rule with the list full  
**Then:** if the new deadline is **earlier** than the last one in the list, the new pair enters and the last goes to the table; otherwise the new pair goes straight to the table.  
**Level:** U  
**Tests:**
  - `src/engine/messages/index/bounded_tests.rs::with_a_full_list_an_earlier_deadline_enters_and_the_last_goes_to_the_table`

---

### UC-INV-024

**Case:** Invariant  
**Then:** everything in the list expires before everything in the table; the thread never queries the table while the list does not empty.  
**Level:** U  
**Tests:**
  - `src/engine/messages/index/bounded_tests.rs::the_list_always_expires_before_the_table_and_the_table_follows_every_change`

---

### UC-INV-025

**Case:** Reload  
**Then:** below `delivery.invisible.reload-threshold` (or empty), the thread reads from the table the pairs with the lowest `invisibleUntil` (an ordered query with a limit by the index), moves them to the list and deletes the rows read.  
**Level:** U, I  
**Tests:**
  - `src/engine/messages/index/bounded_tests.rs::the_list_always_expires_before_the_table_and_the_table_follows_every_change`
  - `src/engine/messages/index/bounded_tests.rs::the_reload_starts_below_the_threshold_reads_the_earliest_and_deletes_the_rows_read`
  - `src/engine/messages/tests/expiry.rs::pairs_over_the_ceiling_wait_in_the_expiry_table_and_come_back_on_time`
  - `src/engine/messages/tests/bounded.rs::ack_and_visibility_work_on_a_message_the_index_only_counts`

---

### UC-INV-026

**Case:** No old entries  
**Then:** ack, change and new delivery delete or update the table row in the same commit that updates the list. There is no lazy removal.  
**Level:** U, I  
**Tests:**
  - `src/engine/messages/index/bounded_tests.rs::the_list_always_expires_before_the_table_and_the_table_follows_every_change`
  - `src/engine/messages/tests/expiry.rs::pairs_over_the_ceiling_wait_in_the_expiry_table_and_come_back_on_time`
**Note:** A deadline change, the ack and a new delivery delete or update the row in the same step that updates the list; if the write fails, the pair stays queued and is retried on the next change (only the delivery undoes the operation, see UC-INV-027).

---

### UC-INV-027

**Case:** The write to the table is part of the commit on the owner  
**Then:** if it fails, the commit does not complete and the delivery is undone before the response to the client.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests/expiry.rs::a_failed_table_write_undoes_the_delivery_before_the_answer`
  - `src/engine/messages/tests/cluster.rs::a_failed_table_write_undoes_a_reservation_of_the_owner`
**Note:** Proven on the single-node path (`take`); the cluster path (`take_candidates`) applies the same rule but has no test yet.

---

### UC-INV-028

**Case:** With room in the list, no write beyond the metadata.  
**Level:** U  
**Tests:**
  - `src/engine/messages/index/bounded_tests.rs::with_room_in_the_list_nothing_is_written_beyond_the_metadata`

---

### UC-INV-029

**Case:** New owner of a block  
**Then:** when synchronization finishes, it walks through the metadata of the messages of which it is now primary: those with `invisibleUntil` in the future enter the invisible list (or the expiry table, by the inclusion rule) and the others become candidates of the ready list.  
**Level:** C  
**Tests:**
  - `src/engine/messages/tests/cluster.rs::when_the_ring_changes_the_owner_is_recomputed_from_the_metadata`

---

### UC-INV-030

**Case:** Whoever stops being the owner cleans nothing at once  
**Then:** the entries that remain fail the owner check and are discarded when read.  
**Level:** C  
**Tests:**
  - `src/engine/messages/tests/cluster.rs::when_the_ring_changes_the_owner_is_recomputed_from_the_metadata`

---

### UC-INV-033

**Case:** A copy of a plain-queue message that is not its owner (D199)  
**Then:** on the register of a delivery, a change or an ack it only checks that the message exists (a missing one is still `404`), and a delivery the owner already made, applied on it, never takes it back to an earlier `deliveryCount` (a late one changes nothing, and one for a message it no longer has is ignored).  
**Level:** U  
**Tests:**
  - `src/engine/messages/tests/cluster.rs::on_a_plain_queue_a_copy_that_is_not_the_owner_only_checks_that_the_message_exists`
  - `src/engine/messages/tests/cluster.rs::a_replicated_delivery_never_takes_the_copy_back_to_an_earlier_delivery`

  - `src/engine/messages/tests/cluster.rs::a_replicated_delivery_older_than_a_change_of_deadline_does_not_bring_the_deadline_back`
---


## ARM: Storage: memory, overflow, SQLite, integrity

### UC-ARM-001

**Case:** The message is written first to memory; on reaching `memory.limit`, the excess is persisted to disk.  
**Level:** U, I  
**Tests:**
  - `src/engine/messages/tests.rs::what_does_not_fit_in_memory_overflows_to_disk`
  - `tests/messages.rs::messages_over_the_memory_limit_overflow_to_disk_and_come_back_intact`
  - `tests/messages.rs::without_a_memory_limit_nothing_goes_to_disk_by_overflow`
  - `src/engine/messages/tests/cluster.rs::asking_whether_a_message_is_in_memory_does_not_hold_the_map_of_topics_while_it_waits_for_the_topic`
  - `tests/batch.rs::a_cluster_over_the_memory_limit_publishes_delivers_and_acks_everything_with_the_operations_batched`

---

### UC-ARM-002

**Case:** The body goes to the topic database with the **raw bytes**, without reserializing or encoding: in the row itself up to `storage.body.inline-max` (256 bytes), above that in the `bodies` table; the `contentType` stays in the metadata. A legacy `${id}.body` file is still read and deleted with its message, and nothing writes one
**Level:** U, I
**Tests:**
  - `src/engine/messages/tests.rs::what_does_not_fit_in_memory_overflows_to_disk`
  - `src/storage/messages/tests.rs::a_message_is_a_row_with_its_body_in_the_topic_database_and_no_file`
  - `src/storage/messages/tests.rs::a_body_above_the_inline_limit_goes_to_the_bodies_table_and_leaves_with_its_message`
  - `src/storage/messages/tests.rs::a_zero_inline_limit_puts_every_body_in_the_bodies_table`
  - `src/storage/messages/tests.rs::the_body_files_of_the_old_layout_are_still_read_and_leave_with_their_message`
  - `src/storage/messages/tests.rs::evicting_a_body_keeps_the_row_wherever_the_body_was`
  - `src/storage/messages/tests.rs::moving_a_message_takes_its_body_to_the_other_topic`
  - `src/storage/messages/tests.rs::the_position_index_of_the_excluded_log_is_created_when_a_block_is_read`
  - `tests/messages.rs::messages_over_the_memory_limit_overflow_to_disk_and_come_back_intact`
---

### UC-ARM-003

**Case:** When reading a message that is not in memory, it is fetched from disk by the same path.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::delivery_merges_memory_and_disk_in_id_order_with_the_exact_bytes`
  - `tests/messages.rs::messages_over_the_memory_limit_overflow_to_disk_and_come_back_intact`

---

### UC-ARM-004

**Case:** Memory is not divided in a fixed way among the topics  
**Then:** topics with a higher read rate keep more messages in memory; those with a lower rate go to disk first.  
**Level:** U  
**Tests:**
  - `src/engine/messages/tests.rs::a_new_topic_keeps_its_reserve_by_pushing_the_excess_of_a_low_rate_topic_to_disk`
  - `src/engine/messages/tests.rs::above_its_reserve_a_topic_only_takes_memory_from_topics_that_are_read_less`
  - `src/engine/messages/tests.rs::a_topic_that_is_read_more_is_never_demoted_by_one_that_is_read_less`

---

### UC-ARM-005

**Case:** The read rate is the moving average of messages consumed per second in the `memory.rate.window` window (5 minutes), the same as `publishRate` and `consumeRate`.  
**Level:** U  
**Tests:**
  - `src/engine/messages/rates/tests.rs::the_rate_is_the_moving_average_over_the_window`
  - `src/engine/messages/rates/tests.rs::what_left_the_window_stops_counting`
  - `src/engine/messages/rates/tests.rs::several_events_in_one_second_share_a_bucket`
  - `src/engine/messages/rates/tests.rs::publish_and_consume_are_counted_apart`
  - `src/engine/messages/tests.rs::above_its_reserve_a_topic_only_takes_memory_from_topics_that_are_read_less`
  - `src/engine/messages/tests.rs::publish_and_consume_rates_are_tracked_per_topic`
  - `src/storage/messages/tests.rs::the_rows_of_a_block_come_by_position_in_id_order_with_range_and_limit`
  - `src/storage/messages/tests.rs::the_end_of_a_group_is_read_by_an_index_in_id_order`

---

### UC-ARM-006

**Case:** Each topic has a memory reserve (`memory.topic.reserve`, 1000 messages), **independent of the rate**  
**Then:** a new topic, with no read history, does not start by throwing the first messages to disk. The division by rate only applies above the reserves.  
**Level:** U  
**Tests:**
  - `src/engine/messages/tests.rs::a_new_topic_keeps_its_reserve_by_pushing_the_excess_of_a_low_rate_topic_to_disk`

---

### UC-ARM-007

**Case:** What stays in memory are the messages of the ready list and the newly arrived; the rest is a candidate for disk, starting with the topic of the lowest rate. LRU/LFU is not used.  
**Level:** U  
**Tests:**
  - `src/engine/messages/tests.rs::demotion_takes_the_middle_of_the_ready_list_and_keeps_the_ends`
  - `src/engine/messages/tests.rs::messages_in_processing_are_demoted_before_the_ready_ones`

---

### UC-ARM-008

**Case:** The ready list and the messages in memory do not change because of the database  
**Then:** it only takes care of what is on disk.  
**Level:** U  
**Tests:**
  - `src/engine/messages/tests.rs::the_database_only_holds_what_is_on_disk_and_memory_messages_never_touch_it`

---

### UC-ARM-009

**Case:** `taba.storage.*`  
**Then:** memory used and limit, messages in memory and on disk, disk used and free, overflow, disk and memory reads, duration and disk errors.  
**Level:** I  
**Tests:**
  - `tests/metrics.rs::storage_metrics_count_overflow_and_reads_by_tier`
  - `tests/metrics.rs::free_disk_space_is_a_metric_and_below_the_minimum_is_storage_pressure`

---

### UC-ARM-010

**Case:** Each node keeps one database per topic, `${topic}/_topic.db`, strictly local  
**Then:** it is never copied, sent or synchronized with other nodes.  
**Level:** I  
**Tests:**
  - `src/storage/messages/tests.rs::a_message_is_a_body_file_plus_a_row_in_the_topic_database`
  - `tests/messages.rs::messages_over_the_memory_limit_overflow_to_disk_and_come_back_intact`

---

### UC-ARM-011

**Case:** The `messages` table has one row per message on disk (`id`, ring position, `group_id`, `contentType`, `deliveryCount`, `invisibleUntil`, `receiptToken`; on FIFO, `deduplicationId` and `deleteAt`) with indexes by `id`, `invisibleUntil`, position, `(group_id, id)`, `(group_id, deduplicationId)` and `deleteAt`.  
**Level:** I  
**Tests:**
  - `src/storage/messages/tests.rs::a_message_is_a_body_file_plus_a_row_in_the_topic_database`
  - `src/storage/messages/tests.rs::a_topic_database_from_before_the_fifo_columns_is_upgraded_in_place`

---

### UC-ARM-012

**Case:** The `expiry` table stores the pairs that did not fit in the invisible list, with an index by deadline.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests/expiry.rs::pairs_over_the_ceiling_wait_in_the_expiry_table_and_come_back_on_time`
  - `src/storage/messages/tests.rs::the_expiry_table_keeps_the_pairs_that_did_not_fit_ordered_by_deadline`

---

### UC-ARM-013

**Case:** Every **write** to a topic's database goes through a **single writer**: the frequent ones enter the topic's write queue, and the first caller that waits writes everything waiting in one transaction (group commit, D192); a batch of the engine puts its writes in the queue, releases the topic and then waits for the commit. Reads use read-only connections in WAL mode, see what is still in the queue and do not wait for the writer; the pages and the `expiry` lookups apply the queue over a pinned snapshot instead of waiting for it, and the commit of a delivery is waited for by a background thread (D193)
**Then:** each caller gets the result of its own write, a refused write fails only its caller, and nothing written is lost under concurrent writers.
**Level:** U, I
**Tests:**
  - `src/engine/messages/tests.rs::a_slow_topic_never_blocks_the_other_topics`
  - `src/storage/messages/tests.rs::a_deferred_batch_keeps_every_write_and_leaves_the_connection_usable`
  - `src/storage/messages/writer/tests.rs::a_queued_write_is_seen_by_every_read_before_its_commit`
  - `src/storage/messages/writer/tests.rs::concurrent_writers_share_commits_and_lose_nothing`
  - `src/storage/messages/writer/tests.rs::a_refused_write_fails_only_its_caller_and_the_rest_of_the_round_commits`
  - `src/storage/messages/writer/tests.rs::a_read_by_id_does_not_wait_for_the_writer`
  - `src/storage/messages/writer/tests.rs::a_page_merges_the_queue_without_waiting_for_the_writer`
  - `src/storage/messages/writer/tests.rs::a_page_over_a_queue_larger_than_the_page_matches_the_committed_one`
  - `src/storage/messages/writer/tests.rs::the_page_statement_is_not_prepared_again_on_each_run`
  - `src/storage/messages/writer/tests.rs::a_detached_write_reaches_the_database_without_anyone_waiting`
---

### UC-ARM-014

**Case:** Write order
**Then:** the row and its body are written and deleted in one transaction, so a crash leaves both or neither; a legacy body file is deleted after the row.
**Level:** U, I
**Tests:**
  - `src/engine/messages/tests.rs::a_message_on_disk_is_delivered_again_and_acked_like_any_other`
  - `src/storage/messages/tests.rs::a_body_above_the_inline_limit_goes_to_the_bodies_table_and_leaves_with_its_message`
  - `src/storage/messages/tests.rs::the_body_files_of_the_old_layout_are_still_read_and_leave_with_their_message`
  - `src/storage/messages/tests.rs::removing_deletes_the_row_and_then_the_file`
  - `tests/messages.rs::messages_over_the_memory_limit_overflow_to_disk_and_come_back_intact`
---

### UC-ARM-015

**Case:** The node that restarts after a crash comes back as new and rebuilds from the cluster.  
**Level:** C  
**Tests:**
  - `tests/sync.rs::a_new_node_loads_its_blocks_but_does_not_deliver_until_it_is_ready`

---

### UC-ARM-017

**Case:** `storage.db.synchronous` (default `NORMAL` with WAL) is applied when opening the database.  
**Level:** I  
**Tests:**
  - `src/storage/db/tests.rs::opens_in_wal_mode_with_the_configured_synchronous`
  - `tests/topics.rs::definitions_are_saved_in_the_node_database_and_resumed_after_a_restart`

---

### UC-ARM-021

**Case:** The node creates `storage.dir` (default `/var/lib/taba`, the last folder is named `taba`) at start; if it cannot create or write, it does not start.  
**Level:** I  
**Tests:**
  - `tests/startup.rs::a_storage_dir_that_cannot_be_created_stops_startup`
  - `tests/startup.rs::startup_creates_storage_dir_when_missing`

---

### UC-ARM-022

**Case:** A node that loses a block (ring change) **deletes nothing at once**  
**Then:** it keeps the block's messages and can serve as a synchronization source. It only deletes (memory, `.body` and database rows, by ring position range) when **the whole cluster is healthy**.  
**Level:** C  
**Tests:**
  - `src/engine/messages/tests/blocks.rs::copies_of_blocks_the_node_no_longer_serves_are_forgotten_and_the_rest_stay`
  - `tests/sync.rs::a_node_that_lost_a_block_keeps_its_messages_until_the_whole_cluster_is_ready`

---

### UC-ARM-023

**Case:** If the new node does not become healthy, the ring goes back to the previous one and the old node is responsible again, with the messages intact, nothing to redo. If the ring changes again before the cleanup, the node recomputes which blocks are still not its own.  
**Level:** C  
**Tests:**
  - `tests/sync.rs::a_node_that_lost_a_block_keeps_its_messages_until_the_whole_cluster_is_ready`

---

### UC-ARM-024

**Case:** A message received as a replica or published in drain mode goes straight to disk (effective memory limit zero).  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests.rs::drain_saves_everything_in_memory_to_disk`

---

### UC-ARM-026

**Case:** The log of excluded messages has an **age limit** (`storage.excluded.max-age`, 24 h) and a **size limit** (`storage.excluded.max-size`, 100 MB, adding all topics)  
**Then:** the oldest rows go first, from whichever topic, until the log fits; the trimming runs every 30 s, and a trim of hundreds of thousands of rows lets the writes of the topic go in between (chunks through the write queue, PRB-090).  
**Level:** U  
**Tests:**
  - `src/storage/messages/excluded/tests.rs::the_limits_drop_the_oldest_rows_first_and_move_the_start_forward`
  - `src/storage/messages/excluded/tests.rs::the_size_limit_counts_every_topic_and_drops_the_oldest_of_all`
  - `src/storage/messages/excluded/tests.rs::a_large_trim_lets_the_writes_of_the_topic_go_in_between`

---

### UC-ARM-027

**Case:** The log keeps the **start of the continuous recording**: it begins when the log is created (in `_node.db`, it survives a restart) and only moves forward when a row is discarded by a limit  
**Then:** it becomes the instant of the newest discarded row; without a discard, a cluster with no exclusions for days still covers those days.  
**Level:** U  
**Tests:**
  - `src/storage/messages/excluded/tests.rs::the_limits_drop_the_oldest_rows_first_and_move_the_start_forward`
  - `src/storage/messages/excluded/tests.rs::the_start_of_the_recording_does_not_move_without_a_discarded_row`
  - `src/storage/messages/excluded/tests.rs::the_start_of_the_recording_is_kept_in_the_node_database`

---

### UC-ARM-028

**Case:** The log of a **past life** is incorporated into the current one (`import_excluded`) and the start only goes back if the old interval and the current one meet, with no hole  
**Then:** the rows add up (the oldest instant of an `id` stays); with a hole, the start stays where it is.  
**Level:** U  
**Tests:**
  - `src/storage/messages/excluded/tests.rs::a_past_life_adds_its_rows_and_moves_the_start_back_only_if_there_is_no_hole`

---

### UC-ARM-029

**Case:** The record is written in the **same transaction** that deletes the message, with `storage.db.synchronous` as configured (`NORMAL` by default): no extra fsync on the ack. A topic database from an earlier version gets the `excluded` table when it opens  
**Then:** the message goes and the record exists, or neither does; no synchronization beyond the configured one.  
**Level:** U  
**Tests:**
  - `src/storage/messages/excluded/tests.rs::removing_with_exclusion_deletes_the_message_and_records_it_in_the_same_transaction`
  - `src/storage/messages/excluded/tests.rs::recording_adds_no_synchronization_beyond_the_configured_one`
  - `src/storage/messages/excluded/tests.rs::a_topic_database_from_before_the_log_gets_the_table`

---

### UC-ARM-030

**Case:** A topic database from an earlier version, with the indexes `messages_group_dedup` and `messages_delete_at` covering every row, is opened
**Then:** both become partial (only the rows with `deduplication_id`, only the short rows with `delete_at`), and the sweep of the short rows of the FIFO ack still finds them.
**Level:** U
**Tests:**
  - `src/storage/messages/writer/tests.rs::the_indexes_of_fifo_columns_become_partial_when_an_old_database_opens`

---


## ING: Node join (bootstrap)

### UC-ING-001

**Case:** With `replication.factor` above 1, without `cluster.entry-address` the node **does not start** (with factor 1 the node starts alone).  
**Level:** I  
**Tests:**
  - `src/config/tests.rs::the_entry_address_must_be_host_and_port`
  - `tests/startup.rs::a_cluster_without_the_entry_address_does_not_start`

---

### UC-ING-002

**Case:** On starting, the node calls `GET /cluster/nodes` at the load balancer address (cluster port) and receives the `MemberTable` (`version` and `members` with `nodeId`, `addresses`, `port`, `state`). Any node answers; a caller that is not yet a member is accepted.  
**Level:** C  
**Tests:**
  - `tests/cluster.rs::the_first_node_starts_the_cluster_alone`
  - `tests/cluster.rs::the_first_node_starts_the_cluster_even_when_the_balancer_sends_the_listing_to_itself`
  - `tests/cluster.rs::nodes_join_through_the_balancer_and_end_with_the_same_table`
  - `tests/cluster.rs::only_members_call_the_phase_routes_but_anyone_lists_and_asks_to_join`
  - `tests/cluster_api.rs::the_cluster_port_serves_only_cluster_routes_and_the_client_port_none`

---

### UC-ING-003

**Case:** The node chooses a member **at random** from the list and sends `POST /cluster/nodes/join` (`JoinRequest`  
**Then:** `nodeId`, `addresses`, `port`, `version`), in a single synchronous request; that member coordinates the register. If the member does not answer, it tries another from the list.  
**Level:** C  
**Tests:**
  - `src/cluster/protocol/tests.rs::the_join_request_has_the_documented_fields`
  - `tests/cluster.rs::nodes_join_through_the_balancer_and_end_with_the_same_table`
  - `tests/cluster_api.rs::the_join_route_registers_the_node_and_answers_with_the_table`

---

### UC-ING-004

**Case:** If the listing fails, the node tries again every `cluster.bootstrap.retry.interval`.  
**Level:** C  
**Tests:**
  - `tests/cluster.rs::without_the_first_node_flag_the_node_keeps_trying_and_stays_out_of_rotation`

---

### UC-ING-005

**Case:** Only the **first node** of a new cluster (`cluster.first-node=true`), when the listing finds no one, starts the cluster by itself as the only member. Without the flag, a listing with no answer is an error and the node tries again.  
**Level:** C  
**Tests:**
  - `tests/cluster.rs::the_first_node_starts_the_cluster_alone`
  - `tests/cluster.rs::without_the_first_node_flag_the_node_keeps_trying_and_stays_out_of_rotation`

---

### UC-ING-006

**Case:** `GET /cluster/nodes` on a node that does not yet have the table (synchronizing)  
**Then:** `503` `cluster.node-syncing`.  
**Level:** C  
**Tests:**
  - `tests/cluster.rs::a_node_that_has_no_table_yet_answers_503`
  - `tests/cluster_api.rs::a_node_without_the_table_answers_503_with_retry_after`

---

### UC-ING-007

**Case:** The node names itself with a **GUID v7** at each process start, only in memory, and identifies itself by it, including in the join request.  
**Level:** U, C  
**Tests:**
  - `src/cluster/protocol/dto_tests.rs::the_node_names_itself_with_a_new_guid_v7_at_each_start_and_the_join_request_carries_it`
**Note:** Only the unit part (U) is proven; the full level is U, C.

---

### UC-ING-008

**Case:** The member table stores the IP and the **cluster port** of each node, and every call between nodes goes straight to them, without a load balancer (only the initial `GET /cluster/nodes` goes through it).  
**Level:** C  
**Tests:**
  - `src/cluster/members/tests.rs::callers_are_recognized_by_the_addresses_in_the_table`
  - `tests/cluster.rs::nodes_join_through_the_balancer_and_end_with_the_same_table`

---

### UC-ING-009

**Case:** The member that receives the `join` **tests the informed IPs**, connecting back to the cluster port. Failure  
**Then:** `422` `cluster.join-unreachable`, the node is excluded and repeats the bootstrap.  
**Level:** C  
**Tests:**
  - `tests/cluster.rs::a_new_node_the_member_cannot_connect_back_to_is_refused`

---

### UC-ING-010

**Case:** Successful connection  
**Then:** the member sends **all nodes** the register request (`POST /cluster/nodes/register`, phase 1); with all confirming, it sends the commit (`POST /cluster/nodes/commit`, phase 2), and only then answers the new node with the table, already in effect across the cluster.  
**Level:** C  
**Tests:**
  - `src/cluster/members/tests.rs::register_leaves_the_change_pending_and_commit_makes_it_effective`
  - `tests/cluster.rs::nodes_join_through_the_balancer_and_end_with_the_same_table`
  - `tests/cluster_api.rs::the_join_route_registers_the_node_and_answers_with_the_table`

---

### UC-ING-011

**Case:** The new node receives only the node table; the topic table (and the token one) it pulls afterwards by stream from a node of the cluster.  
**Level:** C  
**Tests:**
  - `tests/cluster.rs::nodes_join_through_the_balancer_and_end_with_the_same_table`

---

### UC-ING-013

**Case:** Confirmation of **all** nodes, with no reduced quorum  
**Then:** with a node not confirming the register, the join does not take effect.  
**Level:** C  
**Tests:**
  - `tests/cluster.rs::a_member_that_does_not_confirm_aborts_the_join_and_the_node_tries_again`

---

### UC-ING-014

**Case:** `POST /cluster/nodes/register` with another operation pending  
**Then:** `409` `cluster.conflict`; `commit` of an unknown operation: `404` `cluster.operation-unknown`.  
**Level:** C  
**Tests:**
  - `src/cluster/members/tests.rs::all_three_phases_are_idempotent_by_operation_id`
  - `src/cluster/members/tests.rs::a_second_change_while_one_is_pending_is_a_conflict`
  - `src/cluster/members/tests.rs::commit_and_rollback_of_an_unknown_operation_are_unknown`
  - `tests/cluster.rs::a_second_pending_registration_conflicts_and_unknown_operations_are_refused`
  - `tests/cluster_api.rs::the_bodies_of_the_cluster_routes_are_validated`

---

### UC-ING-015

**Case:** Failure **before the commit** (connection test, or register phase without confirmation from all)  
**Then:** rollback of the pending register, the node is excluded (does not reach the table), and the `join` answers `503` `cluster.registration-failed`.  
**Level:** C  
**Tests:**
  - `tests/cluster.rs::a_member_that_does_not_confirm_aborts_the_join_and_the_node_tries_again`

---

### UC-ING-016

**Case:** The blocks the node would take over are rebalanced among the others  
**Then:** the ring is recomputed without that node.  
**Level:** C  
**Tests:**
  - `tests/cluster.rs::a_member_that_does_not_confirm_aborts_the_join_and_the_node_tries_again`

---

### UC-ING-017

**Case:** New attempt  
**Then:** the node repeats the bootstrap from the start every `cluster.bootstrap.retry.interval` up to `cluster.bootstrap.retry.max-attempts` (`0` = no limit); when exhausted, the node exits with an error. The same interval applies to failure in listing, join and synchronization.  
**Level:** C  
**Tests:**
  - `tests/cluster.rs::the_node_gives_up_after_the_maximum_attempts`
  - `tests/cluster.rs::a_member_that_does_not_confirm_aborts_the_join_and_the_node_tries_again`

---

### UC-ING-018

**Case:** Failure **at the commit** (register already confirmed by all)  
**Then:** it is not undone; the member insists up to `write.commit.timeout`, does not abort the new node, and the `join` answers `503` `cluster.commit-timeout` (the node was accepted). Before repeating, the node queries `GET /cluster/nodes`.  
**Level:** C  
**Tests:**
  - `tests/cluster.rs::a_commit_that_does_not_arrive_does_not_undo_the_join`

---

### UC-ING-020

**Case:** `taba.cluster.bootstrap.failures` counts failures by `reason` (connection test, phase 1, phase 2); a bootstrap failure generates an `error` log.  
**Level:** C  
**Tests:**
  - `tests/cluster.rs::a_member_that_does_not_confirm_aborts_the_join_and_the_node_tries_again`

---

### UC-ING-021

**Case:** On taking its position on the ring, the node becomes responsible for blocks as primary, secondary, tertiary etc., and starts synchronization (`SIN` cases).  
**Level:** C  
**Tests:**
  - `tests/sync.rs::a_new_node_loads_its_blocks_but_does_not_deliver_until_it_is_ready`

---

### UC-ING-022

**Case:** Readiness  
**Then:** the node only becomes ready (`/health/ready` `200`) when it finishes the whole synchronization. Until then it is in the table and confirms registers by writing them to the event database, but **does not serve clients, does not coordinate and does not deliver**.  
**Level:** C  
**Tests:**
  - `tests/sync.rs::a_new_node_loads_its_blocks_but_does_not_deliver_until_it_is_ready`
  - `tests/sync.rs::events_that_arrive_during_the_sync_are_logged_and_replayed_over_the_load`

---

### UC-ING-023

**Case:** Once ready, the node also becomes the managing node of the volatile queues whose `id` falls in its range of the ring.  
**Level:** C  
**Tests:**
  - `tests/volatile_cluster.rs::the_managed_set_is_derived_from_the_table_and_a_new_node_manages_only_once_ready`

---

### UC-ING-024

**Case:** The node state goes through `joining` and `syncing` until `active` (`taba.node.state`); `/health/ready` reports `bootstrapping` and `syncing` as the reason.  
**Level:** C  
**Tests:**
  - `tests/sync.rs::a_new_node_loads_its_blocks_but_does_not_deliver_until_it_is_ready`

---

### UC-ING-027

**Case:** A different version (epoch) of the member table between nodes indicates incomplete propagation (condition `membership-divergent`, `taba.cluster.members.version`).  
**Level:** C  
**Tests:**
  - `tests/cluster.rs::nodes_join_through_the_balancer_and_end_with_the_same_table`

---

### UC-ING-028

**Case:** Each member listing through `cluster.entry-address` opens a **new connection** (`Connection: close`), without reusing that of a previous attempt  
**Then:** the load balancer decides the node per connection, and a reused connection would trap the bootstrap of the node that restarts on the node itself (which does not yet have the table and answers `cluster.node-syncing`).  
**Level:** C  
**Tests:**
  - `src/cluster/transport/http/tests.rs::every_node_listing_opens_a_new_connection_so_the_balancer_can_pick_another_node`

---

### UC-ING-029

**Case:** A node of a **newer** version joins a cluster that has nodes of an earlier version  
**Then:** it **retires them, one at a time**, through the drain that already exists (each member's version comes from the `version` of its `NodeStatus`). The next drain only starts after the previous one left the table; at most one member is in `draining` at a time. The oldest goes first (a member that publishes no version counts as the oldest), and versions are not made compatible with each other: the new one retires the earlier ones.  
**Level:** C  
**Tests:**
  - `tests/upgrade.rs::nodes_of_the_new_version_retire_the_old_ones_one_at_a_time`
  - `src/cluster/upgrade/tests.rs::the_newest_version_drains_the_oldest_member_first`
  - `src/cluster/upgrade/tests.rs::a_cluster_of_one_version_has_nothing_to_retire`
  - `src/cluster/upgrade/tests.rs::the_next_drain_waits_for_the_previous_one_to_leave`

---

### UC-ING-030

**Case:** The upgrade's drain cannot start yet  
**Then:** it **waits** if the cluster would be left with fewer than **3 active nodes** after the drain, if the acting node is not yet `active` (or is draining), if some member is `syncing`, or if some member did not answer the version query (the round decides nothing).  
**Level:** C  
**Tests:**
  - `tests/upgrade.rs::the_upgrade_does_not_drain_if_fewer_than_three_would_stay_active`
  - `src/cluster/upgrade/tests.rs::the_drain_does_not_start_if_it_would_leave_fewer_than_three_active`
  - `src/cluster/upgrade/tests.rs::the_drain_does_not_start_while_the_node_is_not_ready_or_a_member_is_syncing`
  - `src/cluster/upgrade/tests.rs::a_member_that_did_not_answer_makes_the_round_decide_nothing`

---

### UC-ING-031

**Case:** A node does not finish the drain the upgrade asked for within the deadline (`drain.timeout` plus 30 s)  
**Then:** the upgrade **stops on that node** (it does not ask another to drain) and the `upgrade-stalled` condition (warning) shows up in `/health/cluster`; the operator decides whether to cancel the node's drain or stop it. When the node leaves the table the condition goes away.  
**Level:** U  
**Tests:**
  - `src/cluster/upgrade/tests.rs::a_drain_that_does_not_finish_in_time_stops_the_upgrade_on_that_member`
  - `src/cluster/health/tests.rs::a_stalled_upgrade_raises_its_condition_as_a_warning`

---

### UC-ING-032

**Case:** The node decides whether to send a peer something only a newer version understands  
**Then:** it only sends to whoever **announced** an equal or greater version; whoever announced no version, did not answer or has not been seen yet counts as an earlier version. The node itself always understands what its own version brought.  
**Level:** C  
**Tests:**
  - `tests/upgrade.rs::a_node_is_only_sent_what_its_version_announced_support_for`
  - `src/cluster/upgrade/tests.rs::a_member_supports_what_a_version_brought_only_if_it_announced_that_version`

---

### UC-ING-033

**Case:** A node of an **earlier** version joins a cluster of a newer version  
**Then:** it **does not drain** the newer ones: the new nodes retire it, and the three remain active.  
**Level:** C  
**Tests:**
  - `tests/upgrade.rs::an_older_node_that_joins_is_retired_and_does_not_drain_the_newer_ones`
  - `src/cluster/upgrade/tests.rs::an_earlier_version_does_not_drain_the_newer_ones`

---

### UC-ING-034

**Case:** Several nodes of the newest version see earlier members at the same time  
**Then:** only **one acts**: the lowest `nodeId` among those of the newest version; the others wait. So two nodes do not ask for different drains at once.  
**Level:** U  
**Tests:**
  - `src/cluster/upgrade/tests.rs::only_the_lowest_id_among_the_newest_acts`

---

### UC-ING-035

**Case:** The node compares two program versions  
**Then:** semver precedence applies: `0.1.9` comes before `0.1.10`, a candidate (`-rc.N`) comes before its final, the `v` prefix and the `+build` suffix do not count, and text that is not a version is neither earlier nor later (it is never drained by mistake).  
**Level:** U  
**Tests:**
  - `src/cluster/upgrade/tests.rs::versions_compare_by_precedence_and_a_candidate_comes_before_its_final`

---

### UC-ING-036

**Case:** A disk from an **earlier version** (no manifest) is not migrated: it is not a life
**Then:** the new node follows today's path: it puts the disk in `_previous-life`, returns only the listed losses and deletes the folder at the end.
**Level:** U
**Tests:**
  - `src/storage/messages/tests.rs::the_old_disk_is_set_aside_and_the_node_goes_on_with_an_empty_one`

---

### UC-ING-037

**Case:** While a member **does not tell** since when it records the log of excluded messages (a node of an earlier version, or one that does not answer), **no life is restorable**
**Then:** the cluster cut-off date is undefined and the lives are outside the window (they follow the path of the loss list); when everybody tells, the life is restored again.
**Level:** C
**Tests:**
  - `tests/restore_lives.rs::no_life_is_restorable_while_a_member_does_not_tell_when_its_log_started`

---

### UC-ING-038

**Case:** A member change is registered and not committed yet, and the wall clock jumps past `write.pending.ttl` (an NTP correction, a virtual machine that resumes)  
**Then:** the change stays pending and the commit applies it: the deadline is counted on the monotonic clock, like the one of the registers of messages ([D245](30-decisions.md), PRB-114); only time that really passed expires it  
**Level:** U, C  
**Tests:**
  - `src/cluster/members/tests.rs::a_pending_change_expires_after_the_pending_ttl`
  - `tests/cluster.rs::a_pending_member_change_does_not_expire_when_the_wall_clock_jumps`

---


## FAL: Failure detection, exclusion vote and exit by failure

### UC-FAL-001

**Case:** Control of who is online is done by the permanent mesh channel, with no coordinator; **there is no separate ping**.  
**Level:** C  
**Tests:**
  - `tests/channel.rs::there_is_no_ping_apart_from_the_channel_between_the_nodes`

---

### UC-FAL-002

**Case:** Channel that drops or is left without a heartbeat  
**Then:** the node that detected it **tries to reconnect** (`cluster.channel.reconnect.retries` and `backoff`) before acting. A hung node with the connection open is detected by the lack of `keepalive`.  
**Level:** C  
**Tests:**
  - `tests/failures.rs::a_node_that_stops_answering_with_the_connection_open_is_detected_and_excluded`
  - `tests/failures.rs::a_connection_the_mute_node_opens_does_not_make_it_reachable_to_the_vote`

---

### UC-FAL-003

**Case:** Reconnection before the attempts run out  
**Then:** nothing changes (no vote is opened).  
**Level:** C  
**Tests:**
  - `tests/channel.rs::a_channel_that_returns_before_the_retries_end_changes_nothing`

---

### UC-FAL-004

**Case:** Channel still down after the attempts  
**Then:** the exclusion vote is opened among the nodes of the cluster.  
**Level:** C  
**Tests:**
  - `tests/failures.rs::a_node_that_stays_down_is_excluded_by_two_of_three_and_every_table_changes`

---

### UC-FAL-005

**Case:** The vote is also opened when the channel's output queue exceeds the limit (`reason: queue-overflow`) and when the node goes into failure (`reason: node-failed`); the normal reason is `channel-down`.  
**Level:** C  
**Tests:**
  - `tests/failures.rs::a_node_that_announces_its_failure_is_excluded_while_its_channel_is_still_up`
  - `tests/failures.rs::a_queue_that_overflows_opens_the_vote_that_excludes_the_unreachable_node`

---

### UC-FAL-006

**Case:** While the vote does not conclude, the signals to the node accumulate in memory; on reconnecting before, sending is resumed.  
**Level:** C  
**Tests:**
  - `tests/channel.rs::a_signal_without_confirm_waits_in_the_queue_and_goes_out_when_the_channel_returns`

---

### UC-FAL-007

**Case:** The exclusion requires `ceil(S × 51%)` votes of S healthy nodes (`cluster.vote.quorum-percent`)  
**Then:** 2 of 3, 3 of 4, 3 of 5.  
**Level:** U  
**Tests:**
  - `src/cluster/vote/tests.rs::the_quorum_is_the_ceiling_of_the_percentage_of_the_healthy_nodes`

---

### UC-FAL-008

**Case:** A **healthy** node is one that whoever opens the vote sees with the channel active and that answers the vote request. The suspects (down) **do not vote and do not enter the base**.  
**Level:** C  
**Tests:**
  - `tests/failures.rs::when_several_nodes_fall_together_the_vote_goes_on_among_the_healthy_ones_one_at_a_time`

---

### UC-FAL-009

**Case:** If several nodes go down at the same time (for example, a zone), the vote continues only among the healthy ones.  
**Level:** C  
**Tests:**
  - `tests/failures.rs::when_several_nodes_fall_together_the_vote_goes_on_among_the_healthy_ones_one_at_a_time`

---

### UC-FAL-010

**Case:** With fewer healthy nodes than `cluster.vote.min-voters` (default 2), no exclusion takes effect and the `quorum-lost` condition appears; the minimum prevents an isolated node from excluding all the others.  
**Level:** C  
**Tests:**
  - `tests/conditions.rs::with_two_of_three_nodes_out_the_quorum_is_at_risk_and_the_writes_can_fail`
  - `tests/conditions.rs::the_quorum_is_lost_only_for_who_sees_fewer_healthy_nodes_than_the_minimum`
  - `tests/failures.rs::a_node_that_stays_down_is_excluded_by_two_of_three_and_every_table_changes`
  - `tests/failures.rs::with_only_two_nodes_a_cut_excludes_nobody`

---

### UC-FAL-011

**Case:** `POST /cluster/vote-remove` (`VoteRequest`  
**Then:** `voteId`, `candidateNodeId`, `openedBy`, `reason`) answers `VoteResponse` with `vote` `yes` or `no`, according to what the voter sees of the candidate (for example, `no` if it sees the channel active). Whoever does not answer does not enter the base.  
**Level:** C  
**Tests:**
  - `tests/failures.rs::vote_remove_answers_no_to_who_still_reaches_the_candidate_and_yes_to_who_does_not`

---

### UC-FAL-012

**Case:** With several pending exclusions, they are voted one at a time, each over the healthy nodes of the moment.  
**Level:** C  
**Tests:**
  - `tests/failures.rs::when_several_nodes_fall_together_the_vote_goes_on_among_the_healthy_ones_one_at_a_time`

---

### UC-FAL-013

**Case:** Accepted risk  
**Then:** in a network partition where both sides have enough healthy nodes, each side may exclude the other; the excluded side, on returning, redoes the bootstrap from scratch (and, if **both** excluded, the reunion is UC-FAL-026).  
**Level:** C  
**Tests:**
  - `tests/freezing.rs::an_excluded_node_that_stays_the_same_process_is_refused_until_the_freezing_ends`

---

### UC-FAL-014

**Case:** 3-node cluster with one down  
**Then:** the 2 healthy ones vote and the quorum of 2 is reached.  
**Level:** C  
**Tests:**
  - `tests/failures.rs::a_node_that_stays_down_is_excluded_by_two_of_three_and_every_table_changes`

---

### UC-FAL-015

**Case:** Vote and result are recorded (`taba.cluster.vote` by `role` and `outcome`; `warn` and `info` logs).  
**Level:** C  
**Tests:**
  - `tests/failures.rs::a_node_that_stays_down_is_excluded_by_two_of_three_and_every_table_changes`

---

### UC-FAL-016

**Case:** Once the quorum is reached, the deregistration follows the two-phase protocol  
**Then:** `POST /cluster/nodes/unregister` (`reason: vote`) to all nodes and `POST /cluster/nodes/commit`, which removes the node from the table across the cluster.  
**Level:** C  
**Tests:**
  - `tests/failures.rs::a_node_that_stays_down_is_excluded_by_two_of_three_and_every_table_changes`

---

### UC-FAL-017

**Case:** Failure before the commit  
**Then:** rollback. After it is decided: no rollback, the coordinator insists within `write.commit.timeout` until the removal is confirmed on all.  
**Level:** C  
**Tests:**
  - `tests/failures.rs::an_exclusion_that_fails_before_the_commit_rolls_back_and_the_vote_is_held_again`
  - `tests/failures.rs::once_the_exclusion_is_decided_the_commit_is_insisted_until_every_node_confirms`

---

### UC-FAL-018

**Case:** At the commit, the ring is recomputed and the removed node's blocks are **rebalanced** among the others; the new primaries of its positions take over the volatile queues it managed, without transferring state.  
**Level:** C  
**Tests:**
  - `tests/volatile_cluster.rs::when_the_manager_leaves_the_new_primary_of_its_positions_takes_over`

---

### UC-FAL-019

**Case:** `taba.cluster.membership.changes` counts by `operation`, `reason` (`vote`, `drain`), `phase` and `outcome`.  
**Level:** C  
**Tests:**
  - `tests/failures.rs::a_node_that_stays_down_is_excluded_by_two_of_three_and_every_table_changes`
  - `tests/failures.rs::a_commit_that_arrives_after_the_membership_frame_is_not_counted_again_as_a_join`

---

### UC-FAL-020

**Case:** Once the exclusion is complete, all nodes discard the signal queues for that node.  
**Level:** C  
**Tests:**
  - `tests/failures.rs::a_node_that_stays_down_is_excluded_by_two_of_three_and_every_table_changes`

---

### UC-FAL-021

**Case:** Between the drop and the deregistration, the messages of which the node was the owner stay undelivered; after the deregistration, the new primary (the block's heir) delivers them.  
**Level:** C  
**Tests:**
  - `tests/failures.rs::the_messages_of_the_excluded_node_wait_and_are_delivered_by_the_new_primary`

---

### UC-FAL-022

**Case:** After the exclusion, each message of the removed node remains on at least `replication.factor − 1` nodes.  
**Level:** C  
**Tests:**
  - `tests/failures.rs::the_messages_of_the_excluded_node_wait_and_are_delivered_by_the_new_primary`

---

### UC-FAL-023

**Case:** A node in **failure** (full disk, corrupted database, event database above `cluster.sync.log.max-bytes`, or without a load source until `cluster.sync.timeout`) signals this to the cluster, and the others are free to vote its deregistration.  
**Level:** C  
**Tests:**
  - `tests/failures.rs::a_node_that_announces_its_failure_is_excluded_while_its_channel_is_still_up`
  - `tests/failures.rs::a_syncing_node_that_fails_is_excluded_by_the_others`
  - `tests/operations.rs::a_corrupt_topic_database_fails_the_node`

---

### UC-FAL-024

**Case:** The cluster conditions (a list, not a single state), each with a severity  
**Then:** `member-unreachable`, `node-frozen`, `syncing`, `under-replicated`, `write-quorum-at-risk` (healthy replicas below `write.quorum`), `quorum-lost`, `membership-divergent`, `storage-pressure`; `ok` when none.  
**Level:** C  
**Tests:**
  - `src/cluster/health/tests.rs::merging_nodes_unions_the_conditions_and_flags_divergent_tables`
  - `tests/conditions.rs::every_node_answers_its_status_and_a_healthy_cluster_reports_ok`
  - `tests/conditions.rs::a_node_that_does_not_answer_is_unreachable_and_the_blocks_it_leads_are_at_risk`
  - `tests/conditions.rs::a_node_that_syncs_shows_as_syncing_and_under_replicated_but_not_at_risk`

---

### UC-FAL-025

**Case:** `under-replicated` (replicas below `replication.factor`, but **at or above** the quorum) is a transient warning  
**Then:** writes keep answering (except those of blocks whose primary is down, until the exclusion, which the `write-quorum-at-risk` condition announces: D107). `write-quorum-at-risk` is critical: writes may fail for not closing the quorum, and it also appears when the **primary** of some block is down (the quorum always includes it): D107.  
**Level:** C  
**Tests:**
  - `tests/conditions.rs::a_node_that_does_not_answer_is_unreachable_and_the_blocks_it_leads_are_at_risk`
  - `tests/conditions.rs::with_two_of_three_nodes_out_the_quorum_is_at_risk_and_the_writes_can_fail`
  - `tests/conditions.rs::a_node_that_syncs_shows_as_syncing_and_under_replicated_but_not_at_risk`

---

### UC-FAL-026

**Case:** The reunion after a partition in which **both sides** excluded each other (the tables have the same version and no channel links one side to the other)  
**Then:** from time to time (`cluster.channel.keepalive.interval` × 10) each node queries the table of whoever it saw being excluded; if it is from another cluster (without this node and with no member in common) and this side loses (has fewer members; on a tie, the one with the lowest `nodeId`), the node regroups like the loser of the probe of the old IPs (UC-RTN-040): it moves its memory to the disk, the disk becomes the folder of a life, and it joins again with a new ID, so what it accepted while apart is restored in the merged cluster (D181). The vote mark of a node that left the table is forgotten on leaving (D101). A node that is still **synchronizing** when the sources move to a newer table without it (the join it was finishing was undone by this reunion) does not wait for `cluster.sync.timeout` to enter failure: it forgets the table and redoes the join.  
**Level:** C  
**Tests:**
  - `tests/failures.rs::after_a_partition_where_each_side_excluded_the_other_the_losing_side_joins_again`
  - `tests/partition.rs::the_half_that_loses_the_reunion_keeps_what_it_accepted_while_apart`
  - `tests/failures.rs::a_syncing_node_that_the_sources_excluded_redoes_the_join_instead_of_failing`

---

### UC-FAL-027

**Case:** The node in `failed` does not serve client calls  
**Then:** in a cluster it forwards the call to a healthy node (like the node in drain, UC-FWD); without another node, and on a single node, it answers `503` `node.failed` with `Retry-After`. The operations routes continue (it is through them that the failure is seen). The node keeps answering node-to-node calls until it is excluded (D78.2).  
**Level:** C  
**Tests:**
  - `tests/failures.rs::a_failed_node_forwards_the_client_calls_to_a_healthy_one_until_it_leaves`
  - `tests/failures.rs::a_failed_single_node_refuses_the_client_calls_with_503`

---

### UC-FAL-028

**Case:** A fatal disk error (full or corrupted) in `_node.db` (topic definitions, tokens, state, losses) also puts the node in `failed`, as in the message databases  
**Then:** the node cannot store what the cluster already confirmed. The other errors only apply to the operation. The node only leaves `failed` by restarting the process (in a cluster, after being excluded, it joins as a new node; D78.1, D78.3).  
**Level:** C  
**Tests:**
  - `src/storage/db/tests.rs::a_full_disk_in_the_node_database_fails_the_node_from_any_of_its_tables`
  - `src/storage/db/tests.rs::an_error_that_is_not_fatal_in_the_node_database_does_not_fail_the_node`

---

### UC-FAL-029

**Case:** When a node goes down, the healthy ones open the vote (each when it sees the channel fall; one that sees it after the exclusion finds the node out of the table and does not open it), but only the one with the **lowest `nodeId`** among those that voted coordinates the deregistration (phase 1 and commit); the others wait their turn (`k × write.commit.timeout`) and, finding the node already out of the table, register nothing (D98). The test uses a turn of 5 s, larger than the difference between the moments the nodes see the fall under load (KI-013).  
**Level:** C  
**Tests:**
  - `tests/failures.rs::only_the_lowest_node_id_among_the_healthy_coordinates_the_exclusion`

---

### UC-FAL-031

**Case:** The reunion rule after the symmetric partition chooses **a single** loser  
**Then:** the side with fewer members; on a tie, the side whose lowest `nodeId` is the lowest. Both sides, comparing the same two tables, reach the same conclusion: one redoes the join and the other does not (D101).  
**Level:** U  
**Tests:**
  - `src/cluster/service/tests.rs::the_reunion_has_exactly_one_losing_side_the_smaller_and_in_a_tie_the_one_of_the_lowest_id`
  - `tests/failures.rs::after_a_partition_where_each_side_excluded_the_other_the_losing_side_joins_again`

---

### UC-FAL-032

**Case:** The nodes excluded by vote that the node keeps for the reunion (D101) stay only in memory, at most 64 (the oldest leave first) and stop being queried when they return to the table.  
**Level:** U  
**Tests:**
  - `src/cluster/members/tests.rs::the_excluded_nodes_kept_for_the_reunion_are_the_last_64_and_leave_when_back_in_the_table`

---

### UC-FAL-033

**Case:** The reunion and recovery parameters apply as decided (D101, D110)  
**Then:** `cluster.reunion.interval` is ten times `cluster.channel.keepalive.interval` (at least 1 s), `cluster.message-loss.ttl` is 14 days and `cluster.recovery.timeout` is 5 minutes, and each can be changed by the configuration.  
**Level:** U  
**Tests:**
  - `src/cluster/service/tests.rs::the_reunion_and_recovery_parameters_default_to_what_was_decided_and_can_be_changed`

---

### UC-FAL-034

**Case:** The forced exclusion of a node that does not answer (D363)  
**Then:** `POST /cluster/nodes/{nodeId}/exclude` takes out of the table, without a vote, a node the called node does not reach: on a two-node cluster where one fell and the other was left in `quorum-lost`, the dead node leaves (`tableVersion` goes up by one) and a new node joins the one that remained; while the node is still reached, or for the node itself, the answer is `409 cluster.conflict`, and an unknown node is `404 node.not-found`; the exclusion is counted in `taba.cluster.vote` with `taba.role="forced"`; on the client API, only the root token.  
**Level:** U, C  
**Tests:**
  - `tests/failures.rs::the_forced_exclusion_releases_a_node_left_without_voters_and_a_new_node_joins_it`
  - `src/http/auth/tests.rs::the_monitoring_routes_split_between_any_token_and_the_root_token`

---


## FRZ: Freezing period

### UC-FRZ-001

**Case:** A node deregistered for failure that **remains the same process** (same ID, same memory) and tries to register again during `cluster.freezing.duration`  
**Then:** the join request is rejected with `403` `cluster.node-frozen` and `Retry-After` with the remaining time.  
**Level:** C  
**Tests:**
  - `tests/freezing.rs::an_excluded_node_that_stays_the_same_process_is_refused_until_the_freezing_ends`

---

### UC-FRZ-002

**Case:** The cluster stores the ID and the deregistration instant of each node in freezing.  
**Level:** C  
**Tests:**
  - `tests/freezing.rs::an_excluded_node_that_stays_the_same_process_is_refused_until_the_freezing_ends`

---

### UC-FRZ-003

**Case:** Once freezing has passed, the node joins normally  
**Then:** it tries again after the `Retry-After`, within the bootstrap's retry loop.  
**Level:** C  
**Tests:**
  - `tests/freezing.rs::an_excluded_node_that_stays_the_same_process_is_refused_until_the_freezing_ends`

---

### UC-FRZ-004

**Case:** There is no waiting list  
**Then:** the cluster does not store the rejected request. The rejection is recorded in the log ("rejected (freezing)").  
**Level:** C  
**Tests:**
  - `tests/freezing.rs::an_excluded_node_that_stays_the_same_process_is_refused_until_the_freezing_ends`

---

### UC-FRZ-005

**Case:** A process **restart** generates a new ID  
**Then:** the node joins as a new node, **without freezing**.  
**Level:** C  
**Tests:**
  - `tests/failures.rs::a_node_that_restarts_with_the_same_address_waits_for_the_vote_and_joins_as_a_new_node`

---

### UC-FRZ-006

**Case:** Leaving by **drain** does not generate freezing (it is voluntary and the return is with a new ID).  
**Level:** C  
**Tests:**
  - `tests/drain_cluster.rs::a_draining_node_forwards_client_calls_and_leaves_the_cluster_without_a_vote`
  - `tests/drain_cluster.rs::after_leaving_the_node_returns_as_a_new_node_with_a_new_id`

---

### UC-FRZ-007

**Case:** `taba.cluster.freezing` and the `node-frozen` condition reflect the nodes in freezing.  
**Level:** C  
**Tests:**
  - `tests/freezing.rs::the_nodes_in_freezing_show_in_the_metric_and_in_the_node_frozen_condition`

---

### UC-FRZ-009

**Case:** Freezing survives whoever coordinates  
**Then:** the response of `join` and `GET /cluster/nodes` carry `frozen` (`nodeId`, `frozenAt` in ms) with the excluded ones still in freezing; the node that joins after the exclusion installs it (without raising the `version`, and the stored table does not have it), and the `join` of the excluded one that falls on it is refused with `cluster.node-frozen` (D106).  
**Level:** C  
**Tests:**
  - `tests/freezing.rs::a_node_that_joins_after_the_exclusion_inherits_the_freezing_of_the_excluded`

---

### UC-FRZ-010

**Case:** After the commit of the exclusion by vote, each node that made it effective queues the `frozen` frame (`nodeId`, `frozenAt` in ms) for **all** peers. Whoever did not yet know that freezing stores it — even with the excluded one still in its table — and passes it on to the other peers (D106).  
**Level:** C  
**Tests:**
  - `tests/freezing.rs::a_member_that_missed_the_exclusion_commit_learns_the_freezing_from_the_channel`

---

### UC-FRZ-011

**Case:** The member that was down at the exclusion commit receives the `frozen` when the channel returns (the accumulated queue or the snapshot) and starts to refuse the excluded one's `join` with `cluster.node-frozen`, before any table reconciliation.  
**Level:** C  
**Tests:**
  - `tests/freezing.rs::a_member_that_missed_the_exclusion_commit_learns_the_freezing_from_the_channel`

---

### UC-FRZ-012

**Case:** The `frozen` that the node already knows is an echo  
**Then:** it does not pass it on and does not change the stored instant (the first one counts).  
**Level:** U  
**Tests:**
  - `src/cluster/members/tests.rs::a_freezing_learned_twice_keeps_the_first_instant_and_only_the_first_is_news`

---

### UC-FRZ-013

**Case:** A `frozen` whose deadline (`frozenAt` + `cluster.freezing.duration`) has already passed is ignored. In the output queue the `frozen` neither expires nor is merged with another node's  
**Then:** only a `frozen` of the same `nodeId` replaces it.  
**Level:** U  
**Tests:**
  - `src/cluster/channel/queue/tests.rs::the_frozen_signal_never_expires_and_only_the_same_node_replaces_it`
  - `src/cluster/members/tests.rs::a_freezing_that_already_ended_is_not_learned`

---

### UC-FRZ-014

**Case:** The snapshot sent on opening the channel carries a `frozen` for each node still in freezing (covers the queue lost by a restart of whoever had it).  
**Level:** U, C  
**Tests:**
  - `src/cluster/members/tests.rs::the_frozen_list_has_only_the_nodes_still_in_freezing`
  - `tests/freezing.rs::the_channel_snapshot_carries_the_nodes_still_in_freezing`

---

### UC-FRZ-015

**Case:** A node excluded while it was still synchronizing (`syncing` in the table) is not frozen: it joins again at once, with the same ID (PRB-111).  
**Level:** U, C  
**Tests:**
  - `src/cluster/members/tests.rs::a_node_excluded_while_it_synchronizes_is_not_frozen_and_an_active_one_is`
  - `tests/failures.rs::a_node_excluded_while_it_synchronizes_is_not_frozen_and_joins_again`

---


## CNC: Concurrency between membership changes

### UC-CNC-001

**Case:** After a node joins (register commit), no other join, leave or rebalance takes effect until it is **ready**; bootstrap requests and exclusion votes that arrive in that interval **wait**. There is only one membership change at a time.  
**Level:** C  
**Tests:**
  - `tests/sync.rs::no_other_membership_change_takes_effect_until_the_syncing_node_is_ready`

---

### UC-CNC-002

**Case:** While an exclusion vote is in progress (from opening to the deregistration commit), a new bootstrap request waits; it is only processed when the vote ends, with or without an exclusion in effect.  
**Level:** C  
**Tests:**
  - `tests/failures.rs::a_node_that_restarts_with_the_same_address_waits_for_the_vote_and_joins_as_a_new_node`
  - `tests/sync.rs::no_other_membership_change_takes_effect_until_the_syncing_node_is_ready`

---

### UC-CNC-003

**Case:** The voluntary deregistration (drain) counts as a member leaving  
**Then:** it waits for another change in progress and, while it runs, blocks new bootstrap requests.  
**Level:** C  
**Tests:**
  - `tests/drain_cluster.rs::two_nodes_draining_at_once_leave_one_after_the_other`
  - `tests/sync.rs::no_other_membership_change_takes_effect_until_the_syncing_node_is_ready`

---

### UC-CNC-004

**Case:** Exception  
**Then:** the **node that is synchronizing itself**: if it goes into failure, the vote for its deregistration is released.  
**Level:** C  
**Tests:**
  - `tests/failures.rs::a_syncing_node_that_fails_is_excluded_by_the_others`

---

### UC-CNC-005

**Case:** A node that goes down during another's synchronization is only deregistered after that one finishes or fails.  
**Level:** C  
**Tests:**
  - `tests/failures.rs::a_node_that_falls_while_another_syncs_is_excluded_only_when_the_sync_ends`

---

### UC-CNC-006

**Case:** The blocks of a node in synchronization do not change in the middle of the load (the cluster accepts no other join, leave or rebalance), and the event database does not bring member table changes.  
**Level:** C  
**Tests:**
  - `tests/sync.rs::no_other_membership_change_takes_effect_until_the_syncing_node_is_ready`

---

### UC-CNC-007

**Case:** A node that restarts without memory (same IP and port) before the vote concludes  
**Then:** the bootstrap request enters the queue and waits; once the vote concludes (the old node removed), it is processed as an ordinary new-node register, with no special treatment for the repeated address.  
**Level:** C  
**Tests:**
  - `tests/failures.rs::a_node_that_restarts_with_the_same_address_waits_for_the_vote_and_joins_as_a_new_node`
  - `tests/failures.rs::a_node_that_restarts_before_the_fall_is_detected_answers_wrong_node_and_is_replaced`

---

### UC-CNC-009

**Case:** Two membership changes coordinated by different members at the same time always have a winner  
**Then:** the one with the lowest `operationId` (the oldest) wins; whoever coordinates a change and receives the register of an older one discards its own and accepts the other; the displaced coordinator undoes what it registered, waits a random time and restarts (the join, without giving up before 60 s, the join deadline); the winner repeats the peers' `409` up to `write.commit.timeout`. A register held by a participant is never displaced (D94).  
**Level:** U, C  
**Tests:**
  - `src/cluster/members/tests.rs::a_coordinator_yields_to_an_older_registration_and_never_to_a_newer_one`
  - `src/cluster/members/tests.rs::a_registration_held_for_another_coordinator_is_never_displaced`
  - `tests/sync.rs::two_joins_coordinated_by_different_members_have_a_winner_and_neither_fails`

---

### UC-CNC-010

**Case:** The crossing rule (the oldest wins; whoever coordinates yields to an older one and never to a newer one) applies to any pair of membership changes, not only two joins  
**Then:** an exclusion that crosses a join follows the same rule in both directions (D94).  
**Level:** C  
**Tests:**
  - `src/cluster/members/tests.rs::an_exclusion_and_an_entry_that_cross_follow_the_same_rule_in_both_directions`

---

### UC-CNC-013

**Case:** The member that **missed the commit of a leave** (the exclusion by vote or the drain) applies the change when the channel delivers it  
**Then:** the `membership` frame carries the change and the table version, and the receiver applies it without depending on the pending one. Its table becomes equal to the others', the node leaves the ring and enters freezing (if it was an exclusion). The pending register of the same operation disappears, and the late commit is harmless.  
**Level:** U, C  
**Tests:**
  - `src/cluster/members/tests.rs::a_change_told_by_the_channel_is_applied_without_the_pending_one_and_the_late_commit_is_harmless`
  - `src/cluster/members/tests.rs::a_change_told_by_the_channel_clears_the_pending_one_it_stands_for`
  - `src/cluster/members/tests.rs::a_change_already_applied_or_older_is_ignored`
  - `src/cluster/members/tests.rs::the_freezing_of_a_node_learned_by_the_membership_frame_counts_from_the_instant_it_was_learned`
  - `tests/freezing.rs::a_member_that_missed_the_exclusion_commit_learns_the_freezing_from_the_channel`

---

### UC-CNC-014

**Case:** The member that **missed the commit of a join** also receives it through the channel  
**Then:** the join is not undone and the other member does not fall behind the table even with the lost commit.  
**Level:** C  
**Tests:**
  - `src/cluster/members/tests.rs::a_change_told_by_the_channel_is_applied_without_the_pending_one_and_the_late_commit_is_harmless`
  - `tests/cluster.rs::a_commit_that_does_not_arrive_does_not_undo_the_join`
  - `tests/conditions.rs::a_delayed_commit_does_not_leave_the_tables_divergent_because_the_channel_carries_the_change`

---

### UC-CNC-015

**Case:** Each node applies only the version **next** to its table's  
**Then:** an equal or lower version is ignored, one ahead is kept (up to 64, the nearest) until the previous ones arrive, and a change that does not fit the table (removing someone who is not a member) is discarded. Arriving from queues of different nodes, out of order, does not change the result.  
**Level:** U  
**Tests:**
  - `src/cluster/members/tests.rs::a_change_ahead_of_the_next_version_waits_for_the_ones_before_it`
  - `src/cluster/members/tests.rs::a_change_that_does_not_fit_the_table_is_dropped_and_the_held_ones_are_bounded`
  - `tests/channel.rs::membership_changes_from_two_peers_arriving_out_of_order_apply_in_version_order`
  - `tests/channel.rs::a_membership_frame_that_removes_the_receiving_node_is_ignored`

---

### UC-CNC-016

**Case:** A participant that missed a member change commits the next one over its old table: the same version, other members  
**Then:** the frame of a change at a version the table already has that the node never applied, or of a change that does not fit the table, shows the divergence (`taba.members.diverged`); the node asks the members for the table and installs the one with the highest version that has at least the frame's (`taba.members.repaired`). The frames of the changes before the table the node received whole (at the join) are not a divergence ([D244](30-decisions.md))  
**Level:** U, C  
**Tests:**
  - `src/cluster/members/tests.rs::a_participant_that_missed_a_change_commits_the_next_over_its_old_table_and_the_frames_reveal_it`
  - `src/cluster/members/tests.rs::the_frames_of_changes_older_than_the_installed_table_are_not_a_divergence`
  - `tests/channel.rs::a_node_whose_table_diverged_takes_the_peers_table_when_a_frame_shows_it`

---


## SIN: Distributed synchronization of blocks

### UC-SIN-001

**Case:** Synchronization is **scoped to the affected blocks**  
**Then:** the rest of the cluster continues operating, without a global block.  
**Level:** C  
**Tests:**
  - `src/core/ring/tests.rs::the_ranges_of_the_blocks_cover_every_position_exactly_once`
  - `src/core/ring/tests.rs::a_node_syncs_only_the_blocks_it_is_responsible_for`
  - `tests/sync.rs::a_new_node_loads_its_blocks_but_does_not_deliver_until_it_is_ready`

---

### UC-SIN-002

**Case:** The new node asks **all the nodes responsible** for the block for the ID list (`GET /cluster/blocks/{id}/ids`, NDJSON ordered by ID).  
**Level:** C  
**Tests:**
  - `src/engine/messages/tests/blocks.rs::the_ids_of_a_block_come_from_memory_and_disk_in_order`
  - `src/storage/messages/tests.rs::the_rows_of_a_block_come_by_position_in_id_order_with_range_and_limit`
  - `tests/sync.rs::a_new_node_loads_its_blocks_but_does_not_deliver_until_it_is_ready`
  - `tests/sync.rs::the_block_routes_list_ids_in_order_and_serve_ranges_and_single_messages`

---

### UC-SIN-003

**Case:** A message already confirmed (ack) before the listing does not appear in any list and is **not a special case**  
**Then:** there is no permanent tombstone.  
**Level:** C  
**Tests:**
  - `tests/sync.rs::the_block_routes_list_ids_in_order_and_serve_ranges_and_single_messages`

---

### UC-SIN-004

**Case:** Consolidates the lists by the **union** (not the intersection  
**Then:** a replica may have received a message that another did not), by ordered *merge* of the streams, without materializing all the lists in memory.  
**Level:** U, C  
**Tests:**
  - `tests/sync.rs::the_block_routes_list_ids_in_order_and_serve_ranges_and_single_messages`
  - `tests/sync.rs::the_load_is_the_union_of_the_lists_of_the_sources_not_their_intersection`

---

### UC-SIN-005

**Case:** Splits the merged list into ranges and **balances** the `GET /cluster/blocks/{id}/messages?from=&to=` calls across the source nodes (without concentrating the load on one); what is missing in a range is fetched from another node; the single-ID route is the last resort; a cut stream is resumed from the last ID read.  
**Level:** C  
**Tests:**
  - `src/engine/messages/tests/blocks.rs::block_messages_carry_the_body_and_stop_at_the_item_and_byte_ceilings`
  - `tests/sync.rs::a_new_node_loads_its_blocks_but_does_not_deliver_until_it_is_ready`
  - `tests/sync.rs::the_load_is_the_union_of_the_lists_of_the_sources_not_their_intersection`

---

### UC-SIN-006

**Case:** The stream lines (topics and messages) are applied **straight to the node's final storage**, in batches, without writing twice (the load does not go through the event database).  
**Level:** C  
**Tests:**
  - `src/engine/messages/tests/blocks.rs::the_ids_of_a_block_come_from_memory_and_disk_in_order`
  - `tests/sync.rs::a_new_node_loads_its_blocks_but_does_not_deliver_until_it_is_ready`

---

### UC-SIN-007

**Case:** Synchronization applies the message with the file and the row in the topic database, and a message of a still unknown topic waits for the topics (the topic load comes first).  
**Level:** C  
**Tests:**
  - `src/engine/messages/tests/blocks.rs::the_ids_of_a_block_come_from_memory_and_disk_in_order`
  - `src/engine/messages/tests/blocks.rs::loading_skips_what_expired_and_what_the_node_already_has_and_notes_unknown_topics`
  - `tests/sync.rs::events_that_arrive_during_the_sync_are_logged_and_replayed_over_the_load`
  - `tests/sync.rs::a_message_of_a_topic_created_after_the_topic_load_waits_for_the_definition`

---

### UC-SIN-008

**Case:** A message already expired by `ttl` is discarded in synchronization, instead of copied.  
**Level:** C  
**Tests:**
  - `src/engine/messages/tests/blocks.rs::loading_skips_what_expired_and_what_the_node_already_has_and_notes_unknown_topics`

---

### UC-SIN-009

**Case:** `GET /cluster/blocks/{id}/messages/{messageId}`  
**Then:** `200` `MessageRecord`, or `404` `message.not-found`.  
**Level:** C  
**Tests:**
  - `src/engine/messages/tests/blocks.rs::block_messages_carry_the_body_and_stop_at_the_item_and_byte_ceilings`
  - `tests/sync.rs::the_block_routes_list_ids_in_order_and_serve_ranges_and_single_messages`

---

### UC-SIN-010

**Case:** During synchronization the node is already in the table and keeps receiving the normal protocol, but **does not process** the events  
**Then:** it writes each one to the local SQLite database `${storage.dir}/_sync/sync.db` (table `events`, increasing sequence number) in order of arrival. The events are register, commit and rollback of topics, tokens, messages, invisibility and acks.  
**Level:** C  
**Tests:**
  - `src/storage/synclog/tests.rs::events_are_kept_in_arrival_order_and_read_oldest_first`
  - `src/storage/synclog/tests.rs::the_database_lives_in_the_sync_folder_and_goes_away_with_discard`
  - `tests/sync.rs::events_that_arrive_during_the_sync_are_logged_and_replayed_over_the_load`

---

### UC-SIN-011

**Case:** The node **confirms the register after writing the event** to the database (and so counts toward the quorum normally). The write goes through a single thread.  
**Level:** C  
**Tests:**
  - `tests/sync.rs::events_that_arrive_during_the_sync_are_logged_and_replayed_over_the_load`

---

### UC-SIN-012

**Case:** Sequential processing  
**Then:** topic and token load, block load, event database processing, final check and switch to normal mode.  
**Level:** C  
**Tests:**
  - `tests/sync.rs::a_new_node_loads_its_blocks_but_does_not_deliver_until_it_is_ready`
  - `tests/sync.rs::a_message_of_a_topic_created_after_the_topic_load_waits_for_the_definition`

---

### UC-SIN-013

**Case:** Processing of the event database **on top of** the load  
**Then:** always reads the oldest row, applies the event and **deletes the row**, until it is empty; there is no stored position.  
**Level:** U, C  
**Tests:**
  - `src/storage/synclog/tests.rs::events_are_kept_in_arrival_order_and_read_oldest_first`
  - `tests/sync.rs::events_that_arrive_during_the_sync_are_logged_and_replayed_over_the_load`

---

### UC-SIN-014

**Case:** The processing is idempotent and the event wins over the load  
**Then:** creating what exists by `id`, writing the same `invisibleUntil`, deleting what does not exist changes nothing; an ack or removal in the database deletes what the load brought old.  
**Level:** U, C  
**Tests:**
  - `src/engine/messages/tests/blocks.rs::loading_skips_what_expired_and_what_the_node_already_has_and_notes_unknown_topics`
  - `tests/sync.rs::events_that_arrive_during_the_sync_are_logged_and_replayed_over_the_load`

---

### UC-SIN-015

**Case:** New events keep arriving at the database while it is processed.  
**Level:** C  
**Tests:**
  - `tests/sync.rs::events_that_arrive_during_the_sync_are_logged_and_replayed_over_the_load`

---

### UC-SIN-016

**Case:** **Final check:** with the event table almost empty, the node repeats the listings only for what it intends to keep and discards what no longer appears on any source node (covers an ack whose request never reached the node).  
**Level:** C  
**Tests:**
  - `src/storage/synclog/tests.rs::the_ids_of_the_load_are_kept_by_block`
  - `tests/sync.rs::the_final_check_drops_what_the_load_brought_and_no_source_lists_anymore`

---

### UC-SIN-017

**Case:** **Switch to normal mode (*cutover*):** when the `events` table becomes empty, under the same control that the reception uses to decide the destination of each event (no event falls between the two modes), the node starts to process in real time and nothing more is written to the database; `sync.db` is discarded and the node becomes healthy.  
**Level:** C  
**Tests:**
  - `tests/sync.rs::events_that_arrive_during_the_sync_are_logged_and_replayed_over_the_load`

---

### UC-SIN-018

**Case:** An ack that arrives during synchronization does not "resurrect" the message  
**Then:** the event is applied on top of the load and the message disappears.  
**Level:** C  
**Tests:**
  - `tests/sync.rs::events_that_arrive_during_the_sync_are_logged_and_replayed_over_the_load`

---

### UC-SIN-019

**Case:** Ready  
**Then:** loads applied, event database processed and discarded, final check done. The node rebuilds the ready and invisible lists of the blocks of which it is primary, receives the channel snapshot, takes over the volatile queues and `/health/ready` answers `200`. Until then it neither coordinates nor delivers, and client calls are forwarded.  
**Level:** C  
**Tests:**
  - `tests/sync.rs::a_new_node_loads_its_blocks_but_does_not_deliver_until_it_is_ready`

---

### UC-SIN-020

**Case:** **Synchronization failure:** full or failing disk, event database above `cluster.sync.log.max-bytes`, or corrupted local database  
**Then:** the node goes into failure and signals the cluster. Without a source node for a load, it tries again and, when `cluster.sync.timeout` is exhausted, falls on the same path.  
**Level:** C  
**Tests:**
  - `tests/failures.rs::a_syncing_node_that_fails_is_excluded_by_the_others`
  - `tests/sync.rs::a_node_with_no_source_for_a_load_fails_after_the_timeout`
  - `tests/sync.rs::a_node_whose_join_commit_reaches_the_sources_late_waits_for_them_and_stays_in`

---

### UC-SIN-021

**Case:** Cleanup of the nodes that lost the block  
**Then:** see UC-ARM-022 and UC-ARM-023.  
**Level:** C  
**Tests:**
  - `src/engine/messages/tests/blocks.rs::copies_of_blocks_the_node_no_longer_serves_are_forgotten_and_the_rest_stay`
  - `tests/sync.rs::a_node_that_lost_a_block_keeps_its_messages_until_the_whole_cluster_is_ready`

---

### UC-SIN-022

**Case:** On FIFO, the publications of a group whose primary is synchronizing answer `503` (UC-FIF-029); synchronization carries the rows with `deleteAt` with no new route.  
**Level:** C  
**Tests:**
  - `tests/fifo_cluster.rs::the_ack_line_lives_in_every_node_and_a_new_primary_only_coordinates_once_ready`

---

### UC-SIN-023

**Case:** Metrics  
**Then:** `taba.sync.blocks.active`, `duration`, `ids.listed`, `messages.pulled` by `peer`, `bytes`, `log.events`, `log.bytes`, `phase` (`topics`, `blocks`, `replay`, `verification`, `ready`) and `failures` by `reason`. Logs of the start and end of block synchronization (`info`).  
**Level:** C  
**Tests:**
  - `tests/sync.rs::a_node_with_no_source_for_a_load_fails_after_the_timeout`

---

### UC-SIN-025

**Case:** A listed message that cannot be obtained is **not declared lost at once** (it may have been confirmed and deleted while the node synchronized)  
**Then:** it tries (1) the range on another node, (2) the single-ID route, (3) re-lists the IDs of only those that failed.  
**Level:** C  
**Tests:**
  - `tests/sync.rs::a_message_that_is_listed_but_has_no_content_anywhere_is_a_loss_and_the_sync_goes_on`

---

### UC-SIN-026

**Case:** If the ID no longer appears on any node, it was an ack  
**Then:** the case is **silently discarded** (no log, no record).  
**Level:** C  
**Tests:**
  - `tests/sync.rs::a_message_that_is_listed_but_has_no_content_anywhere_is_a_loss_and_the_sync_goes_on`

---

### UC-SIN-027

**Case:** Only what remains listed and without content on any node is a **loss**  
**Then:** an `error` log line with the topic name, the ID, the block and the nodes queried, and a record in the `losses` table of the node and of the nodes responsible for the block (idempotent by the key).  
**Level:** C  
**Tests:**
  - `tests/sync.rs::a_message_that_is_listed_but_has_no_content_anywhere_is_a_loss_and_the_sync_goes_on`

---

### UC-SIN-028

**Case:** The loss does **not compromise the health** of the node nor interrupt the synchronization, which continues with the other messages. There is no metric or health condition.  
**Level:** C  
**Tests:**
  - `tests/sync.rs::a_message_that_is_listed_but_has_no_content_anywhere_is_a_loss_and_the_sync_goes_on`

---

### UC-SIN-029

**Case:** The residual window (an ack whose request never reached the node or the event database, having been computed before it took its position on the ring) is treated as the same kind of rare exception  
**Then:** observable event, not a health failure.  
**Level:** C  
**Tests:**
  - `tests/sync.rs::the_final_check_drops_what_the_load_brought_and_no_source_lists_anymore`

---

### UC-SIN-030

**Case:** The node that the sources do not yet know (they answer `cluster.not-member` until the join commit arrives) waits `write.retry.backoff` and lists the block again, until `cluster.sync.timeout`; if some source serves, synchronization continues with it. When the deadline is exhausted with no source, synchronization fails with `no-source` and the node goes to `failed` (D105).  
**Level:** C  
**Tests:**
  - `tests/sync.rs::a_node_with_no_source_for_a_load_fails_after_the_timeout`
  - `tests/sync.rs::a_node_whose_join_commit_reaches_the_sources_late_waits_for_them_and_stays_in`

---

### UC-SIN-031

**Case:** A node that joins copies, block by block, each source's log of excluded messages (`GET /cluster/blocks/{id}/excluded`) and records **from when the sources record** (the most recent of their start dates, read in the `NodeStatus`), not from the instant it joined  
**Then:** the `id` that is dead on the sources is dead in the new node's log too, and its start date is the sources'; if a source does not send the log or the date (earlier version, failure), the node keeps its own date, which is the conservative one. Only the first synchronization of a disk inherits; after that the date only moves forward.  
**Level:** C and U  
**Tests:**
  - `tests/excluded_log.rs::a_new_node_copies_the_log_of_its_sources_and_inherits_their_start`
  - `src/cluster/protocol/tests.rs::every_request_survives_the_trip_to_http_and_back`

---

### UC-SIN-032

**Case:** The cluster has a **cut-off date for the log of excluded messages**: the most recent of the start dates among the active members  
**Then:** the date appears in `summary.excludedCutoff` of `GET /health/cluster`; before it, some member's log may lack the exclusion, and the restart must not treat it as guaranteed.  
**Level:** C  
**Tests:**
  - `tests/excluded_log.rs::the_cluster_cut_off_is_the_latest_start_among_the_active_members`

---

### UC-SIN-033

**Case:** A prune (`DELETE /topics/{topic}/messages`) reaches a node that is synchronizing  
**Then:** the node accepts and empties what it has, keeps the topic and the `pruneId`, and at the end of the synchronization removes again the messages from a millisecond before the prune's, which the applied blocks and events would have brought back; the prune answers `200` and what was published after it stays (event `taba.sync.prune_applied`, PRB-058)  
**Level:** C  
**Tests:**
  - `tests/failures.rs::a_prune_during_a_synchronization_succeeds_and_nothing_from_before_it_comes_back`

---


## STR: NDJSON streams between nodes

### UC-STR-001

**Case:** `Content-Type: application/x-ndjson`, one JSON object per line; sender and receiver work with one buffer per line, without building the whole response in memory.  
**Level:** U, C  
**Tests:**
  - `src/cluster/protocol/tests.rs::a_stream_ends_with_the_end_line_and_without_it_the_chunk_is_a_failure`

---

### UC-STR-002

**Case:** The order is by **ascending ID** (GUID v7 compared as text in canonical lowercase form).  
**Level:** U  
**Tests:**
  - `src/cluster/replication/definitions/tests.rs::the_definition_streams_list_by_ascending_id_and_not_by_name`
  - `src/engine/messages/tests/blocks.rs::the_block_streams_come_in_ascending_id_order_whatever_the_order_of_arrival`

---

### UC-STR-003

**Case:** `from` and `to` (both inclusive and optional) delimit the range; optional `limit` lowers the item ceiling.  
**Level:** U, C  
**Tests:**
  - `src/cluster/protocol/dto_tests.rs::the_stream_query_carries_from_to_and_limit_and_all_three_are_optional`
  - `src/cluster/replication/definitions/tests.rs::from_is_inclusive_and_limit_lowers_the_ceiling_of_the_definition_streams`
  - `src/engine/messages/tests/blocks.rs::from_and_to_are_inclusive_and_limit_lowers_the_ceiling_of_the_block_streams`
**Note:** Only the unit part (U) is proven; the full level is U, C.

---

### UC-STR-004

**Case:** The stream ends with the `StreamEnd` line (`end: true`, `count`, `last`, `hasMore`); without that line the chunk is considered **failed**, even if the connection closed cleanly.  
**Level:** U, C  
**Tests:**
  - `src/cluster/protocol/tests.rs::a_stream_ends_with_the_end_line_and_without_it_the_chunk_is_a_failure`

---

### UC-STR-006

**Case:** Resume after a cut or `hasMore`  
**Then:** the receiver repeats with `from=<last ID read>`; the sender returns that line again and the receiver **ignores** it (idempotent application by ID). No token or state on the server.  
**Level:** U, C  
**Tests:**
  - `src/cluster/protocol/dto_tests.rs::a_stretch_names_the_last_id_to_resume_from_and_the_resumption_asks_for_it_again`
  - `src/engine/messages/tests/blocks.rs::resuming_from_the_last_id_repeats_that_line_and_the_receiver_ignores_it`
**Note:** Only the unit part (U) is proven; the full level is U, C.

---

### UC-STR-011

**Case:** Lines of each route  
**Then:** `TopicDefinition`, `TokenRecord`, `{id, kind, key, version}` (tombstones), `{id, topic}` (and `deleteAt` on the FIFO) for the block's IDs, `{id, topic, position, atMs}` for the excluded, `{id, topic}` for the losses and `MessageRecord` (without `body` and with `deleteAt` on the FIFO with logical deletion).  
**Level:** U  
**Tests:**
  - `src/cluster/replication/definitions/tests.rs::the_topic_and_token_lines_are_the_record_plus_the_version_this_node_applied`
**Note:** Only the definition and token lines are covered; the tombstone, block ID, excluded and loss lines have no unit test yet.

---

### UC-STR-012

**Case:** The `MessageRecord` between nodes only has two forms of `body`  
**Then:** native JSON (`application/json`, `*/*+json`) or base64 with `bodyEncoding: "base64"` (text also goes in base64).  
**Level:** U  
**Tests:**
  - `src/cluster/protocol/tests.rs::a_json_body_goes_native_and_the_rest_goes_in_base64`

---


## RTN: Return of an excluded node and recovery of losses

### UC-RTN-001

**Case:** A node deregistered for channel failure that returns queries **all** the nodes it can reach (`GET /cluster/message-loss`, NDJSON) and merges the responses (each node answers with its `losses` table). These routes accept calls from a node that is not yet a member.  
**Level:** C  
**Tests:**
  - `src/cluster/protocol/tests.rs::every_request_survives_the_trip_to_http_and_back`
  - `tests/recovery.rs::an_excluded_node_sends_back_the_lost_messages_it_still_has_and_then_rejoins`
  - `tests/recovery.rs::a_node_that_left_by_drain_recovers_the_lost_messages_before_it_returns_as_a_new_node`
  - `tests/recovery.rs::the_loss_routes_take_a_caller_that_is_not_a_member_for_the_list_and_the_recovery_only`

---

### UC-RTN-002

**Case:** For each (topic, ID) pair, the node looks for the message locally  
**Then:** on disk (`${topic}/${id}.body` and the topic database) and, if the process is the same one that was out (no restart), also in memory. On a restart, only the disk counts, and the restart **goes through** this procedure: the new process sets aside the disk of the previous life and joins; after becoming active, in the background, it queries the loss list of the members that the entry listing brought and returns to the responsible node what that disk has of them (D111).  
**Level:** C  
**Tests:**
  - `tests/recovery.rs::an_excluded_node_sends_back_the_lost_messages_it_still_has_and_then_rejoins`
  - `tests/recovery.rs::a_process_that_restarts_hands_back_the_lost_messages_its_old_disk_has`

---

### UC-RTN-003

**Case:** For each message found, the node sends it to the block's responsible node through `POST /cluster/messages/recover`; whoever receives writes **directly to the responsible nodes**, idempotent by ID, without the two phases (neither pending register nor rollback), and confirms the row when `write.quorum` nodes wrote.  
**Level:** C  
**Tests:**
  - `src/cluster/protocol/tests.rs::every_request_survives_the_trip_to_http_and_back`
  - `src/cluster/protocol/tests.rs::the_recover_body_is_a_stream_with_a_mandatory_last_line`
  - `tests/recovery.rs::an_excluded_node_sends_back_the_lost_messages_it_still_has_and_then_rejoins`
  - `tests/recovery.rs::a_node_that_left_by_drain_recovers_the_lost_messages_before_it_returns_as_a_new_node`
  - `tests/recovery.rs::resending_a_recover_batch_ignores_what_was_already_applied`

---

### UC-RTN-004

**Case:** The body and the `deliveryCount` go; the invisibility is **cleared** and the message becomes ready for delivery again.  
**Level:** C  
**Tests:**
  - `tests/recovery.rs::an_excluded_node_sends_back_the_lost_messages_it_still_has_and_then_rejoins`

---

### UC-RTN-005

**Case:** Clearing the record  
**Then:** the node that accepts the message deletes the pair from its `losses` table and notifies the others (best effort), so a second node that returns with the same message does not resend it after it was already delivered and confirmed.  
**Level:** C  
**Tests:**
  - `src/storage/losses/tests.rs::a_loss_is_removed_by_the_recovery_and_expires_by_age`
  - `tests/recovery.rs::an_excluded_node_sends_back_the_lost_messages_it_still_has_and_then_rejoins`

---

### UC-RTN-006

**Case:** Quarantine  
**Then:** while recovery does not finish, the node **does not delete** the old data. If some node did not answer the query, it tries again every `cluster.bootstrap.retry.interval`, until `cluster.recovery.timeout`; only then does it proceed.  
**Level:** C  
**Tests:**
  - `tests/recovery.rs::the_node_keeps_its_old_data_while_a_node_does_not_answer_the_loss_query`
  - `tests/recovery.rs::when_the_recovery_timeout_runs_out_the_node_goes_on_with_the_lists_it_has`

---

### UC-RTN-007

**Case:** Once recovery is complete (or the deadline exhausted), the node clears its local state and starts a **new register from scratch**, the full bootstrap, as a new node and with a new position on the ring. Freezing only delays this step.  
**Level:** C  
**Tests:**
  - `tests/recovery.rs::an_excluded_node_sends_back_the_lost_messages_it_still_has_and_then_rejoins`
  - `tests/recovery.rs::when_the_recovery_timeout_runs_out_the_node_goes_on_with_the_lists_it_has`

---

### UC-RTN-008

**Case:** `losses` table  
**Then:** key (`topic`, `id`), fields `block` and `detected_at`; the node that detects it writes and also sends to the nodes responsible for the block (the information survives the detector's failure); the records expire after `cluster.message-loss.ttl`.  
**Level:** U, C  
**Tests:**
  - `src/storage/losses/tests.rs::a_loss_is_keyed_by_topic_and_id_and_listed_by_id`
  - `src/storage/losses/tests.rs::a_loss_is_removed_by_the_recovery_and_expires_by_age`
  - `tests/recovery.rs::the_loss_routes_take_a_caller_that_is_not_a_member_for_the_list_and_the_recovery_only`

---

### UC-RTN-009

**Case:** Messages already applied in a resend of the `recover` are ignored (`taba.recover.messages` with `outcome` `sent`, `applied`, `skipped`).  
**Level:** C  
**Tests:**
  - `src/cluster/protocol/tests.rs::the_recover_body_is_a_stream_with_a_mandatory_last_line`
  - `tests/recovery.rs::an_excluded_node_sends_back_the_lost_messages_it_still_has_and_then_rejoins`
  - `tests/recovery.rs::resending_a_recover_batch_ignores_what_was_already_applied`

---

### UC-RTN-010

**Case:** The node state during the return is `returning` (`taba.node.state`, `/health/ready` with `reason: returning`); log of the recovered messages (`info`).  
**Level:** C  
**Tests:**
  - `tests/recovery.rs::an_excluded_node_sends_back_the_lost_messages_it_still_has_and_then_rejoins`
  - `tests/recovery.rs::the_node_keeps_its_old_data_while_a_node_does_not_answer_the_loss_query`

---

### UC-RTN-012

**Case:** `GET /cluster/message-loss` and `POST /cluster/messages/recover` accept whoever is not yet a member; `POST /cluster/message-loss` (register) and `DELETE /cluster/message-loss/{topic}/{id}` (clear) only accept members (`403 cluster.not-member`). Register and clear are idempotent (`changed`), and the record expires after `cluster.message-loss.ttl`.  
**Level:** C  
**Tests:**
  - `tests/recovery.rs::the_loss_routes_take_a_caller_that_is_not_a_member_for_the_list_and_the_recovery_only`

---

### UC-RTN-013

**Case:** The node that left the table (drain) does not clean up the blocks it lost  
**Then:** the replicas it keeps stay for the recovery to look for when it returns.  
**Level:** C  
**Tests:**
  - `tests/recovery.rs::a_node_that_left_by_drain_recovers_the_lost_messages_before_it_returns_as_a_new_node`

---

### UC-RTN-014

**Case:** The process restart **does not wait** for recovery to join  
**Then:** the node sets aside the disk of the previous life (`${storage.dir}/_lives/<old ID>`), joins with an empty disk and becomes `active` as soon as synchronization finishes, even if a member of the listing does not answer (PRB-048).  
**Level:** C  
**Tests:**
  - `src/storage/messages/tests.rs::the_old_disk_is_set_aside_and_the_node_goes_on_with_an_empty_one`
  - `tests/recovery.rs::a_restarted_process_joins_without_waiting_and_recovers_its_old_disk_afterwards`

---

### UC-RTN-015

**Case:** After becoming active, the node that restarted recovers in the background  
**Then:** queries the loss list, returns to the responsible node what the disk of the previous life has of them and **keeps** the folder of the life (it is only deleted when the restoration ends, [07-cluster.md](07-cluster.md), section 10.8; the `_previous-life` folder, of a disk with no manifest, is deleted). The member that was mute is called again every `cluster.bootstrap.retry.interval`, until `cluster.recovery.timeout` (5 min, D110); when exhausted, the node proceeds with the lists it has.  
**Level:** C  
**Tests:**
  - `tests/recovery.rs::a_restarted_process_joins_without_waiting_and_recovers_its_old_disk_afterwards`
  - `tests/recovery.rs::the_recovery_of_a_restarted_process_ends_at_the_timeout_even_if_a_node_stays_mute`

---

### UC-RTN-026

**Case:** A life **inside the window** of the log (its `last_seen` is after the cluster cut-off date plus the slack) has **all** its messages sent to the **new primary** of the block, with the original ID, without any node having declared a loss; what the primary already has (`Existing`) is skipped
**Then:** the primary activates through the path of `recover` (it writes and replicates with the quorum); the `deliveryCount` stays, the invisibility and the receipt are zeroed; what the primary confirms leaves the folder of the life, and a new pass sends nothing again. The life's log of excluded messages is added to the node's, and the start of the log goes back when the intervals meet with no hole. A life outside the window follows the path of the loss list (UC-RTN-018).
**Level:** C
**Tests:**
  - `tests/restore_lives.rs::a_life_inside_the_window_is_sent_whole_to_the_new_primary_with_its_original_id`
  - `src/engine/messages/tests/lives.rs::the_log_of_a_life_is_added_to_the_nodes_and_the_start_goes_back_only_if_they_meet`
  - `src/cluster/protocol/tests.rs::every_request_survives_the_trip_to_http_and_back`
  - `src/cluster/protocol/tests.rs::the_restore_and_dead_routes_refuse_a_wrong_media_type_and_an_unknown_parameter`

---

### UC-RTN-027

**Case:** A message of a topic that was **deleted**, or **recreated with another `topicId`** (the life's one is recorded with the topic, in the folder)
**Then:** the primary discards it without asking the dead; what was discarded counts as resolved, and leaves the folder of the life. A folder from before the record does not prove the recreation, and the topic counts as the same.
**Level:** C
**Tests:**
  - `tests/restore_lives.rs::messages_of_a_deleted_or_recreated_topic_are_discarded_without_asking_the_dead`
  - `src/engine/messages/tests/lives.rs::the_topic_of_a_message_of_a_life_is_the_same_gone_or_recreated`
  - `src/storage/messages/tests.rs::the_folder_of_a_topic_records_the_topic_id_it_was_created_for_and_keeps_it`

---

### UC-RTN-028

**Case:** The `id` is in the primary's **log of excluded messages**, or in the one of **any other present node** (the query goes in a batch, per topic, to all the present nodes, not only to the block's owners)
**Then:** the message is discarded; the other nodes' log answers through `POST /cluster/topics/{topic}/messages/dead`. Each owner reads its own log again under the same hold of the topic as the store, so a copy acknowledged after the check (another life's copy of the same message) is not stored again (`Dead`). The logs of the lives are in the node's log before it sends the first message of any of them and before it tells the others `logsReady`: a newer life may hold the ack of a message an older life keeps.
**Level:** C
**Tests:**
  - `tests/restore_lives.rs::the_new_primary_discards_what_its_own_log_or_the_log_of_any_present_node_says_is_dead`
  - `tests/restore_lives.rs::the_log_of_a_newer_life_is_in_before_the_messages_of_an_older_one_are_sent`
  - `tests/restore_lives.rs::a_node_tells_its_lives_logs_are_in_only_when_its_answer_to_the_dead_has_them`
  - `src/engine/messages/tests/lives.rs::the_node_tells_which_ids_its_log_of_excluded_messages_has`
  - `src/engine/messages/tests/lives.rs::a_copy_of_a_message_acknowledged_after_the_check_of_the_dead_is_not_stored_again`
  - `src/cluster/protocol/tests.rs::every_request_survives_the_trip_to_http_and_back`
  - `src/cluster/protocol/tests.rs::the_restore_and_dead_routes_refuse_a_wrong_media_type_and_an_unknown_parameter`

---

### UC-RTN-029

**Case:** With the S3 backup, the topic's **journal** registers the removal of the `id`; or S3 is unreachable
**Then:** the removal in the journal discards the message (the journal is read once per topic, with a short cache); an unreachable S3 is absent evidence: the primary decides with its own log and the other nodes' and records a warning.
**Level:** C
**Tests:**
  - `tests/restore_lives.rs::the_journal_in_s3_discards_what_it_removed_and_a_silent_s3_only_leaves_a_warning`

---

### UC-RTN-030

**Case:** **Durable receipt**: the primary writes the restored message **to disk**, on every owner, and only confirms with the quorum
**Then:** only what the primary confirmed is marked as sent (it leaves the folder of the life); what it did not confirm stays in the folder and is sent again until the `cluster.recovery.timeout` deadline; once confirmed, nothing is sent again.
**Level:** C
**Tests:**
  - `tests/restore_lives.rs::a_restored_message_is_on_the_disk_of_every_owner_even_with_memory_to_spare`
  - `tests/restore_lives.rs::a_batch_the_primary_did_not_confirm_stays_in_the_life_and_is_sent_again`

---

### UC-RTN-031

**Case:** **Vote** to end the restoration: when **every present node** announced that it finished sending its lives, the coordinator (the node with the lowest ID) closes the vote
**Then:** the cluster status becomes **restored from disk**; only then are the FIFO queues released and the folders of the lives deleted (a folder whose messages the primaries did not all confirm stays for the next start).
**Level:** C
**Tests:**
  - `tests/restore_vote.rs::the_cluster_waits_for_the_expected_nodes_then_the_vote_restores_it_and_releases_the_fifo`
  - `src/cluster/restore/tests.rs::the_coordinator_is_the_lowest_id_and_the_vote_needs_every_present_node`
  - `src/cluster/restore/tests.rs::the_status_goes_from_unknown_to_restoring_to_restored_and_remembers_force_and_missing`
  - `src/cluster/protocol/tests.rs::every_request_survives_the_trip_to_http_and_back`

---

### UC-RTN-032

**Case:** The restoration of the old messages **waits for the expected nodes** (the members of the biggest old table) and, after `G`, goes on with a warning and the nodes that are present; in **strict mode** it stays held until the operator forces it
**Then:** while the vote does not close the FIFO stays without delivery and the cluster shows `previous-life-pending`; the nodes the restoration still waits for are in the state of the node.
**Level:** C
**Tests:**
  - `tests/restore_vote.rs::the_cluster_waits_for_the_expected_nodes_then_the_vote_restores_it_and_releases_the_fifo`
  - `tests/restore_vote.rs::in_strict_mode_the_restoration_stays_held_after_g_until_the_operator_forces_it`

---

### UC-RTN-033

**Case:** A node that comes back **after the release**
**Then:** it enters clean: the status is already **restored from disk**, so its lives are restored on their own, with no vote and no hold, and its FIFO messages are activated in `id` order (their order in relation to newer messages of the group is not guaranteed); the folders are deleted when the primaries confirmed everything.
**Level:** C
**Tests:**
  - `tests/restore_vote.rs::a_node_that_comes_back_after_the_release_restores_its_lives_on_its_own_and_holds_nothing`

---

### UC-RTN-034

**Case:** The **plain queues** during the restoration
**Then:** they receive and deliver as soon as the definitions are distributed; the old messages come in later, when the restoration starts.
**Level:** C
**Tests:**
  - `tests/restore_vote.rs::the_cluster_waits_for_the_expected_nodes_then_the_vote_restores_it_and_releases_the_fifo`

---

### UC-RTN-035

**Case:** The operator **forces** the restoration (`POST /cluster/restore/force`, spread to every node)
**Then:** the status changes to restored from disk on every present node, the held FIFO is released and a restoration held by the strict mode goes on with the nodes that are present; it also serves a cluster stuck by the loss of two nodes.
**Level:** C
**Tests:**
  - `tests/restore_vote.rs::in_strict_mode_the_restoration_stays_held_after_g_until_the_operator_forces_it`
  - `src/cluster/protocol/tests.rs::every_request_survives_the_trip_to_http_and_back`

---

### UC-RTN-036

**Case:** Every node of a cluster that fell **comes back together**, with its disks, and **no one answers** the entry address (none is the `cluster.first-node`)
**Then:** each node tries the nodes of the previous life's table (by the IPs in the manifest); after `cluster.restore.cold-start.wait`, the one with the **lowest old ID** among those alive starts alone and **takes over the disk**, and the others join it. The messages of the lives are restored, the status becomes restored from disk on all of them and the folders of the lives are deleted.
**Level:** C
**Tests:**
  - `tests/cold_start.rs::every_node_comes_back_at_once_and_the_one_with_the_lowest_old_id_starts_the_cluster`

---

### UC-RTN-037

**Case:** The entry address does not answer, but there are nodes up
**Then:** the node that comes back finds the cluster through the **previous life's table of IPs** (from the manifest): the one that answers with a table is the cluster it joins.
**Level:** C
**Tests:**
  - `tests/cold_start.rs::a_restarted_node_finds_the_cluster_through_the_old_table_when_the_entry_address_is_dead`
  - `tests/cold_start.rs::every_node_comes_back_at_once_and_the_one_with_the_lowest_old_id_starts_the_cluster`

---

### UC-RTN-038

**Case:** A node **with no previous life** and no `cluster.first-node`
**Then:** never starts alone: a listing with no answer is still an error and it tries again. Only `cluster.first-node` creates a cluster that never existed.
**Level:** C
**Tests:**
  - `tests/cold_start.rs::a_node_with_no_previous_life_never_starts_alone_without_first_node`

---

### UC-RTN-039

**Case:** A node that **joins** a running cluster has on its disk a definition (topic, token or tombstone) with a **higher version** than the cluster's, or one the cluster does not know
**Then:** before deleting the disk the node keeps the definitions and, once active, **offers** each one to the cluster: the highest version wins (tombstone included) and what wins is spread to the others. A disk older than the cluster imposes nothing.
**Level:** C
**Tests:**
  - `tests/cold_start.rs::a_node_that_joins_offers_the_definitions_of_its_disk_and_the_highest_version_wins`

---

### UC-RTN-040

**Case:** Two groups of nodes came up without talking to each other (each took over the disk) and meet again
**Then:** the **smaller** group (tie: the one of the lowest `nodeId`, D101) loses, **wiping nothing**: its disk becomes the folder of a life (`_lives/<ID>`), its definitions are offered to the winning group and the node redoes the join **with a new ID**. What the losing group accepted while it was apart is restored and checked against the dead, and the queue (a definition) stays in the cluster.
**Level:** C
**Tests:**
  - `tests/regroup.rs::the_smaller_group_that_meets_the_other_one_moves_its_disk_to_a_life_and_joins_with_a_new_id`

---

### UC-RTN-041

**Case:** The cluster has fewer active members than the table of the previous life
**Then:** each node probes, every `cluster.restore.probe.interval`, the old IPs that are not in the table; the probe **ends** when the table completes, and nothing is shown.
**Level:** C
**Tests:**
  - `tests/regroup.rs::the_probe_ends_when_the_table_completes_and_raises_no_condition`

---

### UC-RTN-042

**Case:** The probe time (`cluster.restore.probe.timeout`) ends with nodes of the old table missing
**Then:** the log warns and `GET /health/cluster` shows `members-missing` (warning) while the table is incomplete; the node that is missing enters later through the normal join.
**Level:** C
**Tests:**
  - `tests/regroup.rs::when_the_probe_time_ends_with_nodes_missing_the_members_missing_condition_shows`

---


### UC-RTN-043

**Case:** A node with `replication.factor=1`, without `cluster.tls.enabled` and without `cluster.entry-address` (the one-node profile)
**Then:** starts alone as a cluster of one, becomes `active`, serves the plain and the FIFO queue (the FIFO quorum is `min(2, factor)`), and `GET /health/cluster` shows the `reduced-profile` condition; with `health.single-node-condition=false` it does not show.
**Level:** C
**Tests:**
  - `tests/single_node.rs::a_node_with_factor_one_starts_alone_and_serves_the_plain_and_the_fifo_queue`
  - `tests/single_node.rs::the_reduced_profile_condition_can_be_hidden`
  - `tests/fifo_cluster.rs::auto_create_accepts_fifo_with_any_replication_factor`

---

### UC-RTN-044

**Case:** `auth.dev-token` with a secret of at least 32 characters, in the one-node profile
**Then:** the start creates the work token `dev` with `admin`, `publish` and `consume` (only the hash is stored) and turns authentication on: no token gets `401`, with `tb_dev.<secret>` the routes answer, and the secret does not show in `GET /tokens`.
**Level:** C
**Tests:**
  - `tests/single_node.rs::the_dev_token_is_an_admin_work_token_created_at_the_start_and_turns_authentication_on`

---

### UC-RTN-045

**Case:** A message the node already keeps (`Existing`) also arrives in the restoration of a life, with a greater `deliveryCount`
**Then:** the node keeps the **greater** of the two counters (it never decreases) and does not create the message again; invisibility and receipt do not change. Each owner does it with its own copy (PRB-062).
**Level:** U, C
**Tests:**
  - `src/engine/messages/tests/blocks.rs::of_two_copies_the_greater_delivery_count_prevails_and_never_decreases`
  - `tests/restore_lives.rs::a_message_the_primary_already_has_takes_the_greater_delivery_count_of_the_two_copies`

---

### UC-RTN-046

**Case:** The whole cluster falls, and a message was **only in memory** on every node
**Then:** it is lost: no disk had it and no node hands it back after the resumption; what writes memory is the drain (UC-DRN-010).
**Level:** C
**Tests:**
  - `tests/cold_start.rs::what_was_only_in_memory_on_every_node_is_lost_when_the_whole_cluster_falls`

---

### UC-RTN-047

**Case:** A fall makes the log of excluded messages lose its last entries (and the deletion of the message they went with)
**Then:** the message the consumer had already acknowledged comes back ready and is delivered again; it is accepted, because the consumer is idempotent (*at-least-once*, [07-cluster.md](07-cluster.md), section 10.10).
**Level:** C
**Tests:**
  - `tests/cold_start.rs::a_fall_that_loses_the_last_entries_of_the_log_delivers_the_acknowledged_message_again`

---

### UC-RTN-048

**Case:** The folders of the previous lives grow (several lives, with many large messages)
**Then:** they have no cap of their own: everything is restored and nothing is refused or discarded for its size; a full disk follows the usual rule (a fatal error, the node goes to `failed`, UC-FAL-028).
**Level:** I
**Tests:**
  - `tests/messages.rs::the_folders_of_the_previous_lives_have_no_cap_of_their_own`
  - `src/storage/db/tests.rs::a_full_disk_in_the_node_database_fails_the_node_from_any_of_its_tables`

---
### UC-RTN-049

**Case:** A life whose `last_seen` is earlier than the cluster cutoff date (with the margin) reaches a node that keeps it
**Then:** it is **not** restored: nothing of it is sent, no node receives the message, and it follows today's path (only the listed losses come back); at the end of the pass, which is complete because there was nothing to send, the folder of the life is deleted.
**Level:** C
**Tests:**
  - `tests/restore_lives.rs::a_life_outside_the_window_is_not_restored_and_its_folder_goes_with_the_end_of_the_pass`

  - `tests/restore_lives.rs::the_folder_of_a_restored_life_is_deleted_even_if_a_file_in_it_is_held_for_a_moment`
---

### UC-RTN-050

**Case:** The new primary already has the message the life sends (`Existing`)
**Then:** it is **skipped**: it is not activated again, so the invisibility and the receipt of the consumer holding it stay as they were and the `deliveryCount` does not decrease; the row leaves the folder of the life as sent.
**Level:** C
**Tests:**
  - `tests/restore_lives.rs::a_message_the_primary_already_has_is_skipped_and_keeps_its_invisibility_and_receipt`

---

### UC-RTN-051

**Case:** A node that comes back after the release brings FIFO messages of one group in the folder of its life, out of order
**Then:** they are activated in `id` order: consuming (one per group at a time) delivers them in order; their order relative to the newer messages of the group is not guaranteed.
**Level:** C
**Tests:**
  - `tests/restore_vote.rs::the_fifo_messages_of_a_node_that_comes_back_are_activated_in_id_order`

---

### UC-RTN-052

**Case:** The cluster is **stuck by the loss of two nodes** (the old table had five, strict mode is on and `G` passed)
**Then:** the restoration and the FIFO stay held until the operator **forces** (`POST /cluster/restore/force`, on any node): the status changes on every present node, what was held goes on, and forcing again changes nothing (`wasRestoring=false`).
**Level:** C
**Tests:**
  - `tests/restore_vote.rs::a_cluster_stuck_by_the_loss_of_two_nodes_is_released_by_force_and_forcing_again_changes_nothing`

---

### UC-RTN-053

**Case:** **Property on the simulated cluster:** three rounds in which the cluster publishes, confirms (ack) part of the messages and falls whole, and every node comes back
**Then:** no message confirmed before the fall is delivered again after the return, and the cluster delivers what was left (the property is not vacuous). It is the cluster counterpart of the model in UC-RTN-021.
**Level:** C
**Tests:**
  - `tests/cold_start.rs::with_every_node_back_no_message_that_was_confirmed_is_delivered_again_whatever_the_falls`

---
### UC-RTN-054

**Case:** A message already consumed whose exclusion record was only on a node that did not come back, and the same message with every expected node present
**Then:** with the node absent, nothing is delivered again before `G`; once `G` passes, the restoration goes on with the nodes that are present and the message comes back (the residual redelivery of section 10.10 of 07-cluster.md, which the idempotent consumer accepts). With every expected node present, the restoration does not wait for `G` and the message that the log of one of them marks as consumed does not come back.
**Level:** C
**Tests:**
  - `tests/restore_vote.rs::a_message_already_consumed_whose_log_is_on_a_node_that_never_came_back_returns_only_after_g`
  - `tests/restore_vote.rs::with_every_expected_node_present_a_message_already_consumed_does_not_wait_for_g_and_does_not_return`

---
### UC-RTN-055

**Case:** Several nodes connect in the cold start, and the coordinator (the one with the lowest old ID) has the oldest disk
**Then:** the highest version of each definition wins on every node, the definition that only one node had reaches the cluster and the ones everyone had are still there.
**Level:** C
**Tests:**
  - `tests/cold_start.rs::when_several_nodes_connect_the_highest_version_of_each_definition_wins_even_over_the_disk_of_the_coordinator`

---
### UC-RTN-056

**Case:** A late node starts alone, because no other answers, and then another node arrives with a higher version of a definition
**Then:** the node that started alone serves the definitions it has; when the other node answers, the window ends and the higher version wins on both.
**Level:** C
**Tests:**
  - `tests/cold_start.rs::a_late_node_that_starts_alone_serves_what_it_has_and_the_higher_version_wins_when_another_answers`

---
### UC-RTN-057

**Case:** The probe of the old IPs ends with a node missing, and the node that was missing arrives later
**Then:** the `members-missing` condition shows in `/health/cluster`; the node that was missing enters through the normal join, the table completes and the condition goes away.
**Level:** C
**Tests:**
  - `tests/cold_start.rs::the_node_that_was_missing_when_the_probe_ended_joins_later_by_the_normal_join_and_the_condition_goes_away`

---
### UC-RTN-058

**Case:** A definition offered by a node that joined reaches **every member of the table**, not only the peers the channel knows at that instant
**Then:** besides the frame of the channel, the node sends a `definition-apply` to each member (a change decided by an owner does the same), so a node that registered a few milliseconds later and is still synchronizing records it with the events and applies it; when the wait for the answers ends the table is read again, and a member that came in meanwhile gets it too; the key's lock is released before the spread (doc 36f, "A definition offered to a node that was still joining").
**Level:** C
**Tests:**
  - `tests/cold_start.rs::an_offered_definition_goes_to_every_member_of_the_table_and_not_only_to_the_peers_the_channel_knows`
  - `tests/cold_start.rs::a_node_that_registers_while_an_offer_is_spreading_also_receives_it`

---
### UC-RTN-016

**Case:** What the disk of the previous life has and the loss list does not ask for does not go back to anyone, and the new disk never resurrects an old message  
**Then:** after recovery only the copies that synchronization brought remain on the node.  
**Level:** C  
**Tests:**
  - `src/storage/messages/tests.rs::the_old_disk_is_set_aside_and_the_node_goes_on_with_an_empty_one`
  - `tests/recovery.rs::a_process_that_restarts_hands_back_the_lost_messages_its_old_disk_has`
  - `tests/recovery.rs::a_restarted_process_joins_without_waiting_and_recovers_its_old_disk_afterwards`

---

### UC-RTN-017

**Case:** The **first node** of a new cluster (`cluster.first-node=true`, listing with no one) has no one to recover from  
**Then:** a disk with **no manifest** (earlier version) is deleted at start, by the usual path, and the `_previous-life` folder does not stay (D111); a disk **with a manifest** becomes the folder of the life (UC-RTN-023) and is restored by the cold start (UC-RTN-036; [07-cluster.md](07-cluster.md), section 10.5).  
**Level:** C  
**Tests:**
  - `tests/recovery.rs::the_first_node_of_a_new_cluster_wipes_the_old_disk_and_keeps_no_previous_life`

---

### UC-RTN-018

**Case:** A **life** (the disk of an earlier run) is restored only if its `last_seen` is **later than the cluster cut-off date plus the clock slack** (`cluster.restore.clock-slack`); with no known cut-off date, no life is restorable  
**Then:** a life outside the window follows the path of the listed losses (new identity, disk discarded); the slack leans to the safe side (a life too close to the date is not restored).  
**Level:** U  
**Tests:**
  - `src/cluster/restore/tests.rs::a_life_is_restorable_only_if_seen_after_the_cutoff_plus_the_clock_slack`

---

### UC-RTN-019

**Case:** The life's **manifest** (`manifest.json` in its folder) keeps the node ID, the active members of the table with their IPs and port, the table version, the `last_seen` and the watermark of the largest `id`; it is written by atomic replacement  
**Then:** it reads back the same, a new write (the periodic `last_seen`) replaces the previous one leaving no temporary file, and a folder without a readable manifest (a life of an earlier version) is not a restorable life.  
**Level:** U  
**Tests:**
  - `src/cluster/restore/tests.rs::the_manifest_is_written_atomically_and_read_back`
  - `src/cluster/restore/tests.rs::a_folder_without_a_readable_manifest_is_not_a_life`

---

### UC-RTN-020

**Case:** The restoration of the old messages waits for the **expected nodes** (the active members of the **biggest** old table, by the manifests announced): with all of them present it starts at once; with one missing it waits for the grace period `G` (`cluster.restore.grace`, 5 min)  
**Then:** after `G` it goes on with a warning and the nodes that are present; with `cluster.restore.strict=true` it stays held until the force operation, and forcing releases it even before `G`.  
**Level:** U  
**Tests:**
  - `src/cluster/restore/tests.rs::the_expected_nodes_are_the_members_of_the_biggest_old_table`
  - `src/cluster/restore/tests.rs::the_restoration_waits_for_the_expected_nodes_until_the_grace_period`
  - `src/cluster/restore/tests.rs::in_strict_mode_the_restoration_stays_held_after_the_grace_period_until_forced`

---

### UC-RTN-021

**Case:** **Property** (model of a cluster that stops as a whole): with **every expected node present** and the rule of the window, no message already acknowledged (ack) is delivered again, whatever the nodes' stops and the log trims  
**Then:** the test sweeps 2000 random histories and fails on the first redelivery; the same model **without** the window rule does produce redeliveries (the test proves the property has teeth).  
**Level:** U (model; the simulated-cluster test is UC-RTN-053)  
**Tests:**
  - `src/cluster/restore/tests.rs::with_every_expected_node_present_no_consumed_message_comes_back`
  - `src/cluster/restore/tests.rs::the_property_has_teeth_without_the_rule_of_the_window_a_consumed_message_comes_back`

---

### UC-RTN-022

**Case:** **Property** (the same model, with absent nodes): a message already acknowledged only comes back if **no present node** logged its ack; and, while an expected node is missing and `G` has not passed, the restoration does not start (not even in strict mode)  
**Then:** the residual redelivery of section 10.10 of 07-cluster.md only happens when whoever logged the exclusion is absent, and only after `G` (or after forcing).  
**Level:** U (model; the simulated-cluster test comes with the restoration)  
**Tests:**
  - `src/cluster/restore/tests.rs::with_a_node_missing_only_what_every_logger_of_it_missed_can_come_back`
  - `src/cluster/restore/tests.rs::nothing_starts_before_the_grace_period_while_an_expected_node_is_missing`

---

### UC-RTN-023

**Case:** The disk of the previous life **always** becomes a folder with the **old ID** in its name (`${storage.dir}/_lives/<old ID>`, with the topics and the manifest), whether the node found the cluster or not; several lives coexist (a second restart does not erase the first)
**Then:** the first node of a new cluster also sets a disk with a manifest aside instead of wiping it; a life with no messages keeps the manifest, because it counts for the expected nodes; the ID of the life has to be a folder name.
**Level:** C
**Tests:**
  - `src/storage/messages/tests.rs::a_disk_with_a_manifest_becomes_the_folder_of_its_life_and_the_lives_coexist`
  - `tests/recovery.rs::a_restarted_process_joins_without_waiting_and_recovers_its_old_disk_afterwards`
  - `tests/recovery.rs::the_first_node_does_not_wipe_a_disk_that_has_a_manifest_it_keeps_it_as_a_life`

---

### UC-RTN-024

**Case:** The running life keeps the **manifest** in the root of the disk: the ID, the **active members** of the table with the IPs, the table version, `last_seen` and the watermark
**Then:** it is written when the node becomes active and at every change of the table, `last_seen` moves every 10 s and on a clean stop, and the write is atomic (temporary file and swap). The watermark is the largest instant the ID generator used or was told to stay above ([07-cluster.md](07-cluster.md), section 10.9); it is empty until the node generates an ID.
**Level:** C
**Tests:**
  - `tests/recovery.rs::the_running_life_keeps_its_manifest_and_moves_last_seen_on_a_clean_stop`
  - `src/cluster/restore/tests.rs::the_manifest_is_written_atomically_and_read_back`
  - `src/cluster/restore/tests.rs::a_folder_without_a_readable_manifest_is_not_a_life`

---

### UC-RTN-025

**Case:** The **quarantine is not deleted** by today's recovery: the folder of each life stays until the restoration ends (vote, [07-cluster.md](07-cluster.md), section 10.8)
**Then:** the loss recovery returns what the list asks for, and the folder of the life keeps its topics and manifest, even when the `cluster.recovery.timeout` deadline runs out. Only the rows a primary confirmed in the restoration (UC-RTN-026) leave it.
**Level:** C
**Tests:**
  - `tests/recovery.rs::a_restarted_process_joins_without_waiting_and_recovers_its_old_disk_afterwards`
  - `tests/recovery.rs::the_recovery_of_a_restarted_process_ends_at_the_timeout_even_if_a_node_stays_mute`

---


## FWD: Forwarding of client calls

### UC-FWD-001

**Case:** A node that is not yet healthy (synchronizing) **forwards** the client call to another node instead of returning an error. It only applies to client routes; `/health/*`, `/metrics`, `/metrics/topics/*`, `/node/drain` and the node-to-node communication ones are not forwarded.  
**Level:** C  
**Tests:**
  - `tests/drain_cluster.rs::a_draining_node_forwards_client_calls_and_leaves_the_cluster_without_a_vote`

---

### UC-FWD-003

**Case:** Destination in drain  
**Then:** the **freest node** (lowest load by the heartbeat, plus the calls already forwarded and in progress to that destination), with a tie drawn at random; only ready nodes outside drain enter; the choice is made **at each call**. After the channel closes, the last indicator and the last known table apply.  
**Level:** U, C  
**Tests:**
  - `src/cluster/replication/forward/tests.rs::the_freest_destination_is_the_one_with_the_lowest_load`
  - `src/cluster/replication/forward/tests.rs::a_tie_leaves_every_tied_destination_to_be_drawn_and_no_candidate_leaves_none`
  - `tests/drain_cluster.rs::a_draining_node_forwards_each_call_to_the_node_with_the_lowest_load_of_the_last_heartbeat`

---

### UC-FWD-004

**Case:** **Transparent** forwarding  
**Then:** method, path, query, body and headers go as they came, and the response comes back as the destination gave it (including `409`, `413`, `429`); it applies to all client routes, also the `GET` with long polling and `autoCreate`.  
**Level:** C  
**Tests:**
  - `src/cluster/protocol/tests.rs::a_forwarded_reply_comes_back_as_the_destination_gave_it`
  - `tests/drain_cluster.rs::a_draining_node_forwards_client_calls_and_leaves_the_cluster_without_a_vote`

---

### UC-FWD-009

**Case:** Rate limit  
**Then:** applied once, on the node that received, per client IP (the node does not validate the token); the destination does not count again, and the cluster port has no rate limit. The already resolved client IP goes in an internal header.  
**Level:** C  
**Tests:**
  - `tests/drain_cluster.rs::a_draining_node_forwards_client_calls_and_leaves_the_cluster_without_a_vote`

---

### UC-FWD-011

**Case:** Publishing to a FIFO queue  
**Then:** even with the node ready, it is forwarded to the **group's primary** (the destination is the owner, not the freest node), through `POST /cluster/topics/{topic}/fifo/publish`; the primary checks (`421` if it is not the owner) and repetition after the body is safe.  
**Level:** C  
**Tests:**
  - `tests/fifo_cluster.rs::a_publication_from_any_node_is_coordinated_by_the_primary_of_the_group`

---


## DRN: Stop and drain mode (includes drain as save)

### UC-DRN-001

**Case:** The states are `active` → `draining` → `drained` (`drainState`).  
**Level:** U  
**Tests:**
  - `src/cluster/drain/tests.rs::the_api_drain_moves_memory_to_disk_and_ends_drained`
  - `tests/operations.rs::the_api_drain_takes_the_node_out_of_rotation_and_saves_the_memory`

---

### UC-DRN-002

**Case:** `SIGTERM` or `SIGINT` with `drain.on-stop` on (default)  
**Then:** the node enters drain by itself and, when the drain ends, **exits with code 0**. A second signal during the drain exits at once, without finishing.  
**Level:** C  
**Tests:**
  - `src/cluster/drain/tests.rs::the_signal_drain_waits_for_the_save_and_marks_the_trigger`
  - `src/cluster/drain/tests.rs::the_signal_waits_for_a_drain_the_api_already_started`

---

### UC-DRN-003

**Case:** With `drain.on-stop=false` the signal ends the process at once, like a crash.  
**Level:** C  
**Tests:**
  - `tests/messages.rs::without_drain_on_stop_what_was_only_in_memory_is_lost`

---

### UC-DRN-004

**Case:** `POST /node/drain`  
**Then:** `202` `DrainStatus` with `trigger: "api"`, **without exiting** the process; the node stays `drained`, out of the cluster and the rotation. Already in drain (`draining` or `drained`): `200` with no effect.  
**Level:** C  
**Tests:**
  - `src/cluster/drain/tests.rs::the_api_drain_moves_memory_to_disk_and_ends_drained`
  - `src/cluster/drain/tests.rs::starting_a_drain_twice_changes_nothing`
  - `tests/operations.rs::the_api_drain_takes_the_node_out_of_rotation_and_saves_the_memory`

---

### UC-DRN-005

**Case:** `GET /node/drain` returns `DrainStatus` (`drainState`, `trigger` `signal` or `api` or `null`, `startedAt`, `pendingMessages`, which reaches 0 when `drained`).  
**Level:** C  
**Tests:**
  - `src/cluster/drain/tests.rs::the_api_drain_moves_memory_to_disk_and_ends_drained`
  - `tests/operations.rs::the_api_drain_takes_the_node_out_of_rotation_and_saves_the_memory`

---

### UC-DRN-006

**Case:** The drain routes apply only to the node that receives the call; an IP outside `operations.allowed-ips`  
**Then:** `403` `ops.ip-not-allowed`.  
**Level:** I  
**Tests:**
  - `tests/operations.rs::the_operations_routes_only_accept_the_allowed_ips`

---

### UC-DRN-007

**Case:** Step 1  
**Then:** `/health/ready` becomes `503` at once and `/health/live` stays `200`. The node keeps receiving client calls but **serves none**: forwards all to the freest node until the process exits. Long pollings in progress are answered empty; new ones, forwarded.  
**Level:** C  
**Tests:**
  - `src/cluster/drain/tests.rs::a_long_poll_waiting_when_the_drain_starts_answers_empty`
  - `tests/drain_cluster.rs::a_draining_node_forwards_client_calls_and_leaves_the_cluster_without_a_vote`
  - `tests/operations.rs::the_api_drain_takes_the_node_out_of_rotation_and_saves_the_memory`

---

### UC-DRN-008

**Case:** Step 2  
**Then:** notifies the other nodes through the channel with the "in drain" state signal (idempotent): the peers stop asking it for `take` and stop choosing it as a load source; a `take` that still arrives is answered empty.  
**Level:** C  
**Tests:**
  - `tests/drain_cluster.rs::a_draining_node_forwards_client_calls_and_leaves_the_cluster_without_a_vote`
  - `tests/drain_cluster.rs::a_draining_node_answers_take_empty_and_the_peers_stop_asking`

---

### UC-DRN-009

**Case:** Step 3  
**Then:** the effective memory limit drops to **zero**: every new message, published or received as a replica, goes straight to disk (file and then the row). The peers **keep** sending registers and commits to the node until it leaves.  
**Level:** C  
**Tests:**
  - `tests/drain_cluster.rs::while_it_drains_the_node_writes_every_new_replica_straight_to_disk`

---

### UC-DRN-010

**Case:** Step 4  
**Then:** a thread moves to disk the messages in memory **with the metadata** (`deliveryCount`, `invisibleUntil`, `receiptToken`), through each topic's write threads, in parallel across topics, in the overflow order (topics with the lowest read rate first). The ready and invisible lists are derived and rebuilt afterwards.  
**Level:** C  
**Tests:**
  - `src/cluster/drain/tests.rs::the_api_drain_moves_memory_to_disk_and_ends_drained`
  - `src/engine/messages/tests.rs::drain_saves_everything_in_memory_to_disk`
  - `tests/drain_cluster.rs::while_it_drains_the_node_writes_every_new_replica_straight_to_disk`
  - `tests/messages.rs::stopping_saves_memory_to_disk_and_the_next_start_resumes_it`

---

### UC-DRN-011

**Case:** Step 5  
**Then:** with memory empty, the node coordinates its **own deregistration** through the two-phase protocol (`POST /cluster/nodes/unregister` with `reason: drain` and `commit`), with the same failure rule, **without a vote or a voting quorum**. The commit takes the node out of the table, recomputes the ring and rebalances the blocks; the new primaries take over its volatile queues.  
**Level:** C  
**Tests:**
  - `tests/drain_cluster.rs::a_draining_node_forwards_client_calls_and_leaves_the_cluster_without_a_vote`

---

### UC-DRN-012

**Case:** Step 6  
**Then:** closes the channel with the peers (already with the node outside the table: nobody reconnects or opens a vote) and the state becomes `drained`. By signal, the process waits for the forwarded calls in progress (within `drain.timeout`) and exits; through the API, it keeps forwarding the calls it receives.  
**Level:** C  
**Tests:**
  - `src/cluster/drain/tests.rs::the_signal_drain_waits_for_the_save_and_marks_the_trigger`
  - `tests/drain_cluster.rs::a_draining_node_forwards_client_calls_and_leaves_the_cluster_without_a_vote`

---

### UC-DRN-013

**Case:** The voluntary deregistration follows the one-change-at-a-time rule  
**Then:** if there is another join, leave or vote in progress, the request waits its turn, within `drain.timeout`. There is no freezing.  
**Level:** C  
**Tests:**
  - `tests/drain_cluster.rs::two_nodes_draining_at_once_leave_one_after_the_other`

---

### UC-DRN-014

**Case:** Deadline exceeded or failure  
**Then:** the `drain.timeout` covers the whole drain (steps 1 to 6); when exceeded, the node records what is left in memory and the step where it stopped (`error`) and exits anyway (if by signal); requested through the API, it goes back to `active` by itself (D75), falling back to the usual detection and vote. An I/O error or full disk in step 4 does not interrupt: the node continues, counts the error and includes it in the result.  
**Level:** C  
**Tests:**
  - `src/cluster/drain/tests.rs::an_expired_timeout_leaves_the_node_draining`
  - `src/cluster/drain/tests.rs::an_api_drain_that_runs_out_of_time_goes_back_to_active`

---

### UC-DRN-016

**Case:** Before leaving (`draining` until the start of step 5)  
**Then:** cancels the drain, the node goes back to `active`, to writing in memory, remains a member; `200` `DrainStatus`.  
**Level:** C  
**Tests:**
  - `src/cluster/drain/tests.rs::canceling_while_draining_stops_the_move`
  - `tests/drain_cluster.rs::canceling_before_the_node_left_keeps_it_in_the_cluster`
  - `tests/operations.rs::deleting_the_drain_brings_the_node_back_with_its_messages`

---

### UC-DRN-017

**Case:** During deregistration (step 5 in progress)  
**Then:** `409` `drain.conflict`; try again when it is `drained`. With the process already stopping by signal: `409` `drain.conflict`.  
**Level:** C  
**Tests:**
  - `src/cluster/drain/tests.rs::with_the_process_stopping_by_signal_cancel_is_a_conflict`
  - `tests/drain_cluster.rs::canceling_a_drain_that_is_leaving_is_a_conflict`

---

### UC-DRN-018

**Case:** After leaving (`drained`)  
**Then:** the node joins as a **new node**, with a **new ID**, full bootstrap and a new position on the ring; answers `202`, `drainState` goes back to `active`, and the node state goes through `joining` and `syncing`. Before clearing the local state it does the recovery of lost messages (UC-RTN-001 to UC-RTN-006). No freezing.  
**Level:** C  
**Tests:**
  - `src/cluster/drain/tests.rs::leaving_the_drained_state_returns_as_a_new_node`
  - `tests/drain_cluster.rs::after_leaving_the_node_returns_as_a_new_node_with_a_new_id`
  - `tests/recovery.rs::a_node_that_left_by_drain_recovers_the_lost_messages_before_it_returns_as_a_new_node`

---

### UC-DRN-019

**Case:** `DELETE /node/drain` on `active`  
**Then:** `200`, nothing to cancel.  
**Level:** C  
**Tests:**
  - `src/cluster/drain/tests.rs::canceling_without_a_drain_has_nothing_to_cancel`
  - `tests/operations.rs::deleting_the_drain_brings_the_node_back_with_its_messages`

---

### UC-DRN-020

**Case:** Drain metrics and logs  
**Then:** `taba.node.drain.state`, `taba.node.drain.pending`; `info` log (started by signal or API, completed, canceled, returns as new) and `error` (`drain.timeout` exceeded with what was left, I/O error).  
**Level:** C  
**Tests:**
  - `tests/operations.rs::the_api_drain_takes_the_node_out_of_rotation_and_saves_the_memory`

---

### UC-DRN-029

**Case:** A consumer acknowledges or extends a message it got from a node that went into drain, with no other node to forward to  
**Then:** `503 cluster.node-draining` with `Retry-After`: the node that left is no longer in its own table and the receipt does not survive the end of the drain; when the node comes back, the message is delivered again with a new `receiptToken` (PRB-005)  
**Level:** I  
**Tests:**
  - `tests/operations.rs::a_drained_node_refuses_the_ack_and_the_message_comes_back_when_it_returns`

---


## DEV: One-node profile (the former development mode)

### UC-DEV-002

**Case:** With `replication.factor=1` and no `cluster.entry-address` the node starts alone, with no bootstrap; the cluster port is opened and serves only `/cluster/*`, and the client port answers `404` to those routes.  
**Level:** I  
**Tests:**
  - `tests/listeners.rs::a_node_with_factor_one_starts_alone_and_keeps_the_cluster_routes_off_the_client_port`

---

### UC-DEV-011

**Case:** `GET /health/cluster` returns the same with `scope=cluster` and `scope=node`, in the format of a one-node cluster; Prometheus reads the node, with a single series.  
**Level:** I  
**Tests:**
  - `tests/metrics.rs::metrics_is_the_prometheus_text_of_this_node_only`

---

### UC-DEV-012

**Case:** The topic definition is written to the node's own `_node.db`, with no bootstrap or topic load from another node, and it comes back after a restart (the restoration of the disk).  
**Level:** I  
**Tests:**
  - `tests/topics.rs::definitions_are_saved_in_the_node_database_and_resumed_after_a_restart`

---


## SEG: Ports, mutual TLS and cluster certificates

### UC-SEG-001

**Case:** The node serves on three separate listeners  
**Then:** client (`api.port`), cluster (`cluster.port`) and operations (`operations.port`, optional). The three ports must be different; repeated values or a port in use prevent the node from starting.  
**Level:** I  
**Tests:**
  - `tests/listeners.rs::client_port_hides_cluster_routes_and_cluster_port_serves_only_cluster_routes`
  - `tests/startup.rs::an_occupied_api_port_stops_startup_naming_the_port`
  - `tests/startup.rs::an_occupied_cluster_port_stops_startup_in_production`

---

### UC-SEG-002

**Case:** The client port answers `404` to `/cluster/*`; the cluster port answers `404` to anything that is not `/cluster/*`.  
**Level:** I, C  
**Tests:**
  - `tests/cluster_api.rs::the_cluster_port_serves_only_cluster_routes_and_the_client_port_none`
  - `tests/listeners.rs::client_port_hides_cluster_routes_and_cluster_port_serves_only_cluster_routes`

---

### UC-SEG-003

**Case:** The operations routes live only on `operations.port` (always open, default 9090); on `api.port` only `/health/live` and `/health/ready` (no token) and `/metrics` (any valid token) exist, and the rest answers `404`.  
**Level:** I  
**Tests:**
  - `tests/listeners.rs::the_operations_routes_live_on_their_own_port_and_the_client_port_only_has_the_probes`

---

### UC-SEG-004

**Case:** The cluster port has no rate limit nor client IP reading  
**Then:** the `client-ip.headers` headers are ignored on it.  
**Level:** C  
**Tests:**
  - `tests/mtls.rs::only_members_use_the_cluster_routes_and_the_caller_is_the_connection_ip_not_a_header`

---

### UC-SEG-006

**Case:** The operations routes have no authentication; protection is by network (own port and `operations.allowed-ips`).  
**Level:** I  
**Tests:**
  - `tests/mtls.rs::the_operations_routes_have_no_authentication`

---

### UC-SEG-007

**Case:** With the certificate folder (`cluster.tls.dir`, default `<secrets.dir>/tls`) existing, mutual TLS turns on **by itself** and the cluster port starts to require TLS; without the folder (default does not exist and `cluster.tls.dir` not defined), it serves plain HTTP with a warning (`warn`) in the log.  
**Level:** C  
**Tests:**
  - `tests/mtls.rs::three_real_nodes_form_a_cluster_over_mutual_tls_and_replicate`
  - `tests/mtls.rs::without_the_certificates_folder_the_cluster_port_is_plain_http`
  - `src/config/tests.rs::the_calls_go_out_from_the_advertised_ip_unless_turned_off`
  - `tests/secrets.rs::a_node_mounting_the_folder_from_init_turns_authentication_on_by_itself`

---

### UC-SEG-008

**Case:** Existing folder without at least one valid pair (`.crt` + `.key`)  
**Then:** the node **does not start**. Defined `cluster.tls.dir` that does not exist: the node does not start.  
**Level:** I  
**Tests:**
  - `src/cluster/tls/tests.rs::a_folder_without_a_valid_pair_does_not_open`
  - `tests/mtls.rs::a_folder_whose_pair_is_not_valid_stops_the_node_from_starting`
  - `tests/mtls.rs::a_certificates_folder_that_does_not_exist_is_a_start_error`

---

### UC-SEG-009

**Case:** The node **accepts** whoever presents a certificate equal to one in the folder, or issued by one of them, as long as it has not expired (`notAfter`); the start date does not count for trust.  
**Level:** U, C  
**Tests:**
  - `src/cluster/tls/tests.rs::it_trusts_an_equal_certificate_and_ignores_the_start_date`
  - `src/cluster/tls/tests.rs::an_expired_certificate_is_neither_trusted_nor_presented`
  - `tests/mtls.rs::the_handshake_refuses_who_does_not_present_a_certificate_the_node_accepts`
  - `tests/mtls.rs::an_expired_certificate_is_not_accepted_and_is_not_presented`

---

### UC-SEG-010

**Case:** The node **presents** the pair with the most recent start that is already valid (`notBefore` ≤ now) and not yet expired, when receiving and when opening a connection (HTTP and WebSocket `/cluster/channel`).  
**Level:** U, C  
**Tests:**
  - `src/cluster/tls/tests.rs::it_presents_the_newest_pair_that_has_already_started`
  - `tests/mtls.rs::rotation_needs_no_restart_the_new_pair_is_trusted_first_and_presented_when_it_starts`

---

### UC-SEG-011

**Case:** Each side requires the other to present an accepted certificate; without it the handshake fails **before** any HTTP response and no route is reached. The host name is not verified (the nodes connect by IP).  
**Level:** C  
**Tests:**
  - `tests/mtls.rs::three_real_nodes_form_a_cluster_over_mutual_tls_and_replicate`
  - `tests/mtls.rs::the_handshake_refuses_who_does_not_present_a_certificate_the_node_accepts`

---

### UC-SEG-012

**Case:** A `.crt` without a `.key` only serves to trust; a pair is `<name>.crt` plus `<name>.key` of the same name. The folder can have several pairs at the same time.  
**Level:** U  
**Tests:**
  - `src/cluster/tls/tests.rs::a_crt_without_key_only_serves_to_trust_and_a_key_without_crt_is_incomplete`

---

### UC-SEG-013

**Case:** The folder is reloaded by itself every `cluster.tls.reload-interval` (default 60 s), without restarting. Reload with an unreadable file, incomplete pair or invalid certificate  
**Then:** the node **keeps the previous set** and logs `error`; the set only changes when the whole folder is valid.  
**Level:** C  
**Tests:**
  - `src/cluster/tls/tests.rs::a_reload_with_an_invalid_folder_keeps_the_previous_set_and_a_valid_one_replaces_it`
  - `tests/mtls.rs::rotation_needs_no_restart_the_new_pair_is_trusted_first_and_presented_when_it_starts`

---

### UC-SEG-014

**Case:** Rotation without restarting  
**Then:** (1) generate the certificate with a start in the future (`--starts-in`), (2) add it to the folder: each node notices it within `reload-interval` and starts to **trust** it, but keeps presenting the old one, (3) when the start date arrives, all start presenting the new one by themselves, (4) the old one stops being accepted when it expires.  
**Level:** C  
**Tests:**
  - `tests/mtls.rs::rotation_needs_no_restart_the_new_pair_is_trusted_first_and_presented_when_it_starts`

---

### UC-SEG-015

**Case:** Connections already open (like the WebSocket channel) continue with the old certificate until they drop, which is harmless because it remains accepted until it expires.  
**Level:** C  
**Tests:**
  - `tests/mtls.rs::rotation_needs_no_restart_the_new_pair_is_trusted_first_and_presented_when_it_starts`

---

### UC-SEG-016

**Case:** An expired certificate stops being accepted and presented. From `cluster.tls.expiry-warning` (30 days) before the `notAfter` of the certificate in use, the node logs `warn` and exposes `taba.cluster.tls.expires_in`.  
**Level:** C  
**Tests:**
  - `src/cluster/tls/tests.rs::an_expired_certificate_is_neither_trusted_nor_presented`
  - `tests/mtls.rs::an_expired_certificate_is_not_accepted_and_is_not_presented`

---

### UC-SEG-017

**Case:** A CA in the folder (a CA `.crt` to trust plus the node's own pair to present)  
**Then:** the certificates issued by it are accepted.  
**Level:** C  
**Tests:**
  - `src/cluster/tls/tests.rs::a_ca_in_the_folder_makes_the_certificates_it_issued_accepted`
  - `tests/mtls.rs::a_ca_in_the_folder_makes_the_certificates_it_issued_accepted`

---

### UC-SEG-018

**Case:** A caller that is not in the member table receives `403` `cluster.not-member` on any `/cluster/*` route, **except** those that accept whoever is not yet a member (`GET /cluster/nodes`, `POST /cluster/nodes/join`, `GET /cluster/message-loss`, `POST /cluster/messages/recover`); the forwarding also accepts the nodes that left by drain.  
**Level:** C  
**Tests:**
  - `tests/cluster.rs::only_members_call_the_phase_routes_but_anyone_lists_and_asks_to_join`
  - `tests/cluster_api.rs::a_caller_that_is_not_a_member_is_refused_on_the_phase_routes`
  - `tests/mtls.rs::only_members_use_the_cluster_routes_and_the_caller_is_the_connection_ip_not_a_header`

---

### UC-SEG-019

**Case:** `taba init --out <folder>` creates at once the first certificate in `tls/` and the root token in `root-token` (minimum 32 characters).  
**Level:** I  
**Tests:**
  - `src/cli/tests.rs::init_needs_the_out_folder_and_defaults_to_five_years`
  - `src/secrets/tests.rs::init_creates_the_certificate_in_tls_and_a_root_token_of_at_least_32_characters`
  - `tests/secrets.rs::init_creates_the_certificate_and_the_root_token_and_refuses_to_run_twice`

---

### UC-SEG-020

**Case:** `taba cert generate --days <n> [--starts-in <duration>] --out <folder>` creates a pair `cluster-<start date>.crt` and `.key` (successive generations do not overwrite each other), self-signed and valid for server and client; `--starts-in` sets the `notBefore` in the future (default  
**Then:** now, with a margin of a few minutes).  
**Level:** I  
**Tests:**
  - `src/cli/tests.rs::cert_generate_takes_days_out_and_an_optional_start_delay`
  - `src/secrets/tests.rs::a_certificate_is_self_signed_and_valid_for_server_and_client`
  - `src/secrets/tests.rs::the_name_carries_the_start_date_and_the_key_is_a_pem_private_key`
  - `src/secrets/tests.rs::without_starts_in_it_starts_a_few_minutes_ago`
  - `src/secrets/tests.rs::nothing_is_overwritten_and_no_half_pair_is_left`
  - `src/secrets/tests.rs::init_never_overwrites_an_existing_root_token`
  - `tests/secrets.rs::cert_generate_adds_a_pair_named_after_its_start_date`

---

### UC-SEG-021

**Case:** `taba token generate` prints a standalone random 256-bit secret.  
**Level:** I  
**Tests:**
  - `src/cli/tests.rs::token_generate_takes_nothing_else`
  - `tests/secrets.rs::token_generate_prints_a_fresh_secret_each_time`

---

### UC-SEG-022

**Case:** The node's advertised IP (`cluster.advertise-addresses` or the discovered one) is an IP of this machine, with `cluster.outgoing.bind-advertised` at its default (`true`)  
**Then:** the calls to the peers go out from that IP, so the peer recognizes it as a member even on a machine with several interfaces or on loopback, instead of answering `403 cluster.not-member` (PRB-051); an advertised IP that is not local (behind NAT), or the key set to `false`, leaves the choice to the system  
**Level:** C  
**Tests:**
  - `tests/mtls.rs::three_real_nodes_form_a_cluster_over_mutual_tls_and_replicate`
  - `tests/mtls.rs::without_the_certificates_folder_the_cluster_port_is_plain_http`

---


## OPS: Observability (OpenTelemetry), statistics, metrics and health

### UC-OPS-001

**Case:** `GET /health/live`  
**Then:** `200` `HealthResponse` with `health: "live"` while the process answers.  
**Level:** I  
**Tests:**
  - `tests/listeners.rs::a_single_node_is_live_and_ready`

---

### UC-OPS-002

**Case:** `GET /health/ready`  
**Then:** `200` with `health: "ready"` when the node is registered (commit confirmed) and with **all synchronization finished**; `503` with `health: "not-ready"` and `reason` (`bootstrapping`, `syncing`, `returning`, `draining`, `drained` or `failed`) otherwise.  
**Level:** C  
**Tests:**
  - `src/cluster/state/tests.rs::a_failed_node_is_not_ready`
  - `tests/listeners.rs::a_single_node_is_live_and_ready`
  - `tests/listeners.rs::production_node_without_cluster_protocol_is_live_but_not_ready`
  - `tests/operations.rs::a_corrupt_topic_database_fails_the_node`

---

### UC-OPS-003

**Case:** `/health/live` and `/health/ready` do **not** return `ErrorResponse`  
**Then:** the body is always `HealthResponse`. These two routes do not query other nodes.  
**Level:** I  
**Tests:**
  - `tests/listeners.rs::production_node_without_cluster_protocol_is_live_but_not_ready`

---

### UC-OPS-004

**Case:** In drain (`draining` or `drained`) `/health/ready` answers `503` and `/health/live` stays `200`.  
**Level:** C  
**Tests:**
  - `tests/operations.rs::the_api_drain_takes_the_node_out_of_rotation_and_saves_the_memory`

---

### UC-OPS-005

**Case:** `/health/live`, `/health/ready`, `/metrics` and `/health/cluster?scope=node` never answer `429`.  
**Level:** I  
**Tests:**
  - `tests/topic_stats.rs::the_json_routes_count_in_the_ops_category_and_metrics_does_not`

---

### UC-OPS-006

**Case:** `GET /metrics` returns Prometheus text (`text/plain; version=0.0.4`; OpenMetrics with `Accept: application/openmetrics-text`) **only with this node's metrics** and accepts no parameters; the node does not query other nodes to answer.  
**Level:** I  
**Tests:**
  - `src/telemetry/prometheus/tests.rs::open_metrics_drops_total_from_the_family_and_ends_with_eof`
  - `tests/metrics.rs::metrics_is_the_prometheus_text_of_this_node_only`

---

### UC-OPS-007

**Case:** `/metrics` with `telemetry.prometheus.enabled` off  
**Then:** `404` `route.not-found`; IP outside `operations.allowed-ips`: `403` `ops.ip-not-allowed`.  
**Level:** I  
**Tests:**
  - `tests/metrics.rs::metrics_is_404_when_off_and_403_for_an_ip_outside_the_list`

---

### UC-OPS-011

**Case:** OTel → Prometheus name mapping  
**Then:** dots become `_`, the unit becomes a suffix (`_seconds`, `_bytes`; `_ratio` only on unit `1`, for real ratios), units annotated in braces (`{message}`, `{flag}`) generate no suffix, counters gain `_total`, histograms become `_bucket`/`_sum`/`_count`, attributes become labels; `service.namespace/service.name` becomes `job`, `service.instance.id` becomes `instance`, and `target_info` carries the other resource attributes.  
**Level:** U  
**Tests:**
  - `src/telemetry/prometheus/tests.rs::names_map_from_opentelemetry_to_prometheus`
  - `src/telemetry/prometheus/tests.rs::counters_get_total_and_the_unit_is_not_repeated`
  - `src/telemetry/prometheus/tests.rs::histograms_become_bucket_sum_and_count_with_attributes_as_labels`
  - `src/telemetry/prometheus/tests.rs::the_resource_becomes_target_info`

---

### UC-OPS-012

**Case:** Node metrics  
**Then:** bounded cardinality; they **never** carry tags or the topic name; `http.route` is always the **template** (`/topics/{topic}/messages`), never the real path; the message ID is never a label.  
**Level:** U, I  
**Tests:**
  - `src/telemetry/metrics/tests.rs::counters_add_up_per_series`
  - `tests/metrics.rs::requests_are_measured_by_route_template_never_by_topic_or_path`

---

### UC-OPS-013

**Case:** OTLP and `/metrics` are fed by the same instruments  
**Then:** the metrics are the same on both outputs; OTLP *pushes* the node's own metrics, with no fan-out and no target list.  
**Level:** I  
**Tests:**
  - `src/telemetry/otlp/metrics/tests.rs::each_instrument_kind_becomes_the_matching_otlp_aggregation`
  - `src/telemetry/otlp/metrics/tests.rs::the_request_carries_the_resource_the_scope_and_skips_families_without_series`
  - `tests/otlp.rs::otlp_over_http_protobuf_sends_metrics_traces_and_logs_with_the_headers`

---

### UC-OPS-014

**Case:** Topic metrics exported by `telemetry.topics.mode`  
**Then:** `off` (default: none), `by-tags` (aggregated by the tags of `telemetry.topics.group-by-tags`, in the attribute `taba.topic.tag.<key>`) and `per-topic` (one series per topic, in `messaging.destination.name`, up to `telemetry.topics.max-topics`, the excess aggregated in `messaging.destination.name="_other"`). `taba.topic.oldest_timestamp` has no series on a node without messages of the topic.  
**Level:** U, I  
**Tests:**
  - `tests/metrics.rs::topic_metrics_are_off_by_default`
  - `tests/metrics.rs::per_topic_mode_has_one_series_per_topic_and_no_oldest_without_messages`
  - `tests/metrics.rs::per_topic_mode_folds_the_topics_above_the_ceiling_into_other`
  - `tests/metrics.rs::by_tags_mode_sums_by_tag_value_and_never_names_a_topic`

---

### UC-OPS-016

**Case:** Process and host metrics, with the standard names  
**Then:** `process.uptime`, `process.cpu.utilization`, `process.memory.usage`, `process.thread.count` (OS threads, without tokio tasks), `process.open_file_descriptor.count`, and `taba.node.connections`.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests/stats_events.rs::publish_errors_are_counted_per_topic_and_not_for_missing_topics`
  - `src/telemetry/process/tests.rs::status_gives_the_resident_memory_and_the_threads`
  - `src/telemetry/process/tests.rs::stat_cpu_counts_from_the_last_parenthesis`
  - `src/telemetry/process/tests.rs::utilization_is_measured_between_two_readings`
  - `tests/metrics.rs::metrics_is_the_prometheus_text_of_this_node_only`
  - `tests/metrics.rs::on_linux_the_process_metrics_have_memory_threads_and_files`

---

### UC-OPS-017

**Case:** `GET /health/cluster?scope=node`  
**Then:** local read, `200` `ClusterStatus` with a single item in `nodes`, whose `status` is the `NodeStatus` (`nodeId`, `version`, `state`, `drainState`, `startedAt`, `collectedAt`, `storage`, `signals`), **without** the metrics.  
**Level:** I  
**Tests:**
  - `tests/operations.rs::cluster_health_describes_the_single_node`

---

### UC-OPS-018

**Case:** `GET /health/cluster` (`scope=cluster`, the default)  
**Then:** queries all the nodes (`GET /cluster/status`) and returns `ClusterStatus` (`scope`, `collectedAt`, `partial`, `worstCondition`, `conditions`, `summary` with `members` by state, `membersVersion`, `quorumAvailable`, `syncingBlocks`, and `nodes`). A node that does not answer appears with `reachable: false` and `status: null`, without failing the call; unknown `scope`: `400`.  
**Level:** C  
**Tests:**
  - `tests/conditions.rs::every_node_answers_its_status_and_a_healthy_cluster_reports_ok`
  - `tests/conditions.rs::a_node_that_does_not_answer_is_unreachable_and_the_blocks_it_leads_are_at_risk`
  - `tests/metrics.rs::free_disk_space_is_a_metric_and_below_the_minimum_is_storage_pressure`
  - `tests/operations.rs::cluster_health_describes_the_single_node`

---

### UC-OPS-019

**Case:** `GET /metrics/topics`  
**Then:** `Page<TopicStats>` paginated **always by name**, with `scope` (`cluster` or `node`), `tag.<key>`, `condition`, `fields` (`name` and `id` always come) and `groupBy` (one row per tag value, `TopicStatsGroup`, with the quantities added and the dates by the smallest value).  
**Level:** I, C  
**Tests:**
  - `tests/topic_stats.rs::lists_the_topics_by_name_with_their_numbers_and_the_dead_letter_too`
  - `tests/topic_stats.rs::pages_by_name_and_validates_the_parameters`
  - `tests/topic_stats.rs::group_by_a_tag_gives_one_row_per_value_with_the_sums`
  - `tests/topic_stats.rs::the_json_routes_count_in_the_ops_category_and_metrics_does_not`

---

### UC-OPS-021

**Case:** `GET /metrics/topics/{topic}`  
**Then:** `TopicStatsDetail` (`TopicStats` plus `topGroups`, up to `stats.topics.top-groups`); `404` `topic.not-found`; on a distributor it returns only `distributor`.  
**Level:** I  
**Tests:**
  - `tests/topic_stats.rs::the_detail_adds_the_largest_groups_and_404s_for_unknown_topics`

---

### UC-OPS-022

**Case:** `GET /metrics/topics/{topic}/groups`  
**Then:** `Page<GroupStats>` by `groupId` (UC-GRP-015); `top` and `cursor` together: `400` `validation.failed`.  
**Level:** I  
**Tests:**
  - `tests/topic_stats.rs::the_groups_route_lists_pages_filters_and_tops_the_groups`

---

### UC-OPS-023

**Case:** Node view × cluster view in `/stats/topics` (`scope=node` or the default, the cluster)  
**Then:** **only the primary counts** (otherwise the sum would be multiplied by the replication factor); the cluster adds `visibleMessages`, `invisibleMessages` and `depth`, and `oldestMessageAt` is the **earliest** date among the nodes; `oldestAge = now − oldestMessageAt`.  
**Level:** U, C  
**Tests:**
  - `src/engine/messages/tests/blocks.rs::only_the_owner_counts_a_message_in_the_visible_invisible_and_oldest_numbers`
  - `src/http/topic_stats/raw/tests.rs::the_cluster_view_adds_what_each_primary_counts_and_takes_the_oldest_date`
**Note:** Only the unit part (U) is proven; the full level is U, C.

---

### UC-OPS-024

**Case:** A node without messages of the topic has `oldestMessageAt` **absent**, never zero (a zero would win the "oldest").  
**Level:** U, C  
**Tests:**
  - `src/engine/messages/tests/stats_events.rs::the_counters_follow_each_transition_of_a_message`
  - `tests/topic_stats.rs::lists_the_topics_by_name_with_their_numbers_and_the_dead_letter_too`

---

### UC-OPS-026

**Case:** Each node keeps local counters per topic, updated on the **transitions** (publishing +1 visible; delivery −1 visible +1 invisible; expiry −1 invisible +1 visible; ack −1 in the state it was in), without scanning messages at each query.  
**Level:** U  
**Tests:**
  - `src/engine/messages/tests/stats_events.rs::the_counters_follow_each_transition_of_a_message`

---

### UC-OPS-028

**Case:** Topic conditions  
**Then:** `idle` (no publishing or consumption for `stats.topics.idle-after`), `backlog` (`depth` or `oldestAge` above the limit), `stalled` (there are messages but no consumption for `stats.topics.stalled-after`), `noisy-group`, `group-stalled` (FIFO only), `memory-pressure` (most on disk); `worstCondition` is the one of highest severity.  
**Level:** U, I  
**Tests:**
  - `src/engine/messages/stats/tests.rs::a_limit_that_was_not_set_turns_its_condition_off`
  - `src/engine/messages/stats/tests.rs::backlog_fires_on_depth_or_on_age`
  - `src/engine/messages/stats/tests.rs::stalled_needs_messages_and_no_consumption_for_the_whole_period`
  - `src/engine/messages/stats/tests.rs::idle_counts_from_the_last_publish_or_consume_or_the_baseline`
  - `src/engine/messages/stats/tests.rs::noisy_group_needs_two_groups_and_more_than_the_share`
  - `src/engine/messages/stats/tests.rs::memory_pressure_is_most_of_the_topic_on_disk`
  - `src/engine/messages/stats/tests.rs::group_stalled_follows_what_the_index_found`
  - `src/engine/messages/stats/tests.rs::warnings_come_before_infos`
  - `tests/topic_stats.rs::noisy_group_fires_with_two_groups_and_the_largest_over_the_share`
  - `tests/topic_stats.rs::backlog_stalled_and_idle_follow_the_configured_limits_and_the_clock`
  - `tests/topic_stats.rs::memory_pressure_means_most_of_the_topic_is_on_disk`
  - `tests/topic_stats.rs::group_stalled_fires_when_a_fifo_head_is_delivered_too_often_without_ack`
  - `tests/topic_stats.rs::with_the_defaults_a_fifo_group_stuck_on_its_head_is_reported`

---

### UC-OPS-029

**Case:** The dead-letter appears in `/metrics/topics` and in `/topics`, with `deadLetter: true`, `source` and the source queue's `tags`.  
**Level:** I  
**Tests:**
  - `tests/topic_stats.rs::lists_the_topics_by_name_with_their_numbers_and_the_dead_letter_too`

---

### UC-OPS-031

**Case:** Traces  
**Then:** one per client operation (publishing, consumption, ack), per synchronized block (one span per batch, with the source node), per node register and deregister and vote (one span per node queried); attributes: topic tags, message ID, block, nodes, attempt number. The message ID goes in trace and log, never in a metric.  
**Level:** C  
**Tests:**
  - `tests/otlp.rs::a_cluster_write_is_one_trace_with_a_register_and_a_commit_span_per_node`
  - `tests/otlp.rs::a_synced_block_is_one_trace_with_a_span_per_batch_naming_the_source_node`
  - `tests/otlp.rs::an_exclusion_vote_is_one_trace_with_a_span_per_voter`
  - `tests/otlp.rs::the_trace_context_travels_to_the_other_nodes_of_a_real_cluster`

---

### UC-OPS-032

**Case:** Structured logs (JSON or OTLP) with `trace_id` and `span_id` and the topic tags; the level is `telemetry.logs.level`, with the OpenTelemetry severity; per-message logs on the hot path stay at `debug`; `telemetry.logs.events` adds the diagnostic events (`taba::event`) whatever the level.  
**Level:** I  
**Tests:**
  - `src/config/tests.rs::the_log_format_defaults_to_text_and_comes_from_yaml_or_env`
  - `src/config/tests.rs::the_diagnostic_events_are_off_by_default_and_turned_on_by_their_own_key`
  - `tests/otlp.rs::logs_carry_trace_id_span_id_severity_and_the_event_name`
  - `tests/otlp.rs::the_otlp_log_level_follows_telemetry_logs_level`
  - `tests/otlp.rs::telemetry_logs_events_exports_the_diagnostic_events_above_the_level_of_the_logs`

---

### UC-OPS-033

**Case:** Point-in-time events (not health conditions), as *log records* with `event.name`  
**Then:** `taba.distributor.no_target`, `taba.distributor.partial`, `taba.volatile.deleted`, `taba.volatile.check_blocked`, `taba.message.dead_lettered`, `taba.message.deduplicated`, `taba.message.expired` and `taba.message.lost`; the topic goes in `messaging.destination.name`.  
**Level:** I, C  
**Tests:**
  - `src/engine/messages/tests/stats_events.rs::a_dead_lettered_message_raises_the_event_and_the_counters`
  - `src/engine/messages/tests/stats_events.rs::an_expired_message_raises_the_event_and_the_counters`
  - `src/engine/messages/tests/stats_events.rs::a_deduplicated_publication_raises_the_event_and_the_counters`
  - `src/engine/messages/tests/stats_events.rs::a_distributor_raises_no_target_and_partial_and_counts_its_copies`

---

### UC-OPS-034

**Case:** Overflow to disk  
**Then:** `info` log with a **periodic summary**, not per message; I/O error: `error`.  
**Level:** I  
**Tests:**
  - `src/engine/messages/tests/stats_events.rs::the_overflow_goes_to_the_log_as_one_periodic_summary_and_not_per_message`

---

### UC-OPS-035

**Case:** Access to the operations routes  
**Then:** the operations port answers whoever reaches it; with `operations.allowed-ips`, only the IPs/CIDR in the list access (the others: `403`), while `api.port` and its probes stay open.  
**Level:** I  
**Tests:**
  - `tests/operations.rs::the_operations_routes_only_accept_the_allowed_ips`

---

### UC-OPS-036

**Case:** The node does not start if `operations.port` is in use or if `operations.allowed-ips` has an invalid entry.  
**Level:** I  
**Tests:**
  - `src/config/tests.rs::allowed_ips_must_be_valid_addresses_or_cidr`
  - `tests/startup.rs::an_occupied_operations_port_stops_startup`

---

### UC-OPS-038

**Case:** Message loss generates no metric or condition (only log and the `losses` table)  
**Then:** see UC-SIN-027 and UC-SIN-028.  
**Level:** C  
**Tests:**
  - `tests/sync.rs::a_message_that_is_listed_but_has_no_content_anywhere_is_a_loss_and_the_sync_goes_on`

---

### UC-OPS-039

**Case:** OTLP export is configured by the SDK's standard variables, without a `TABA_` prefix  
**Then:** without `OTEL_EXPORTER_OTLP_ENDPOINT` OTLP stays off; with it, the node sends metrics, traces and logs; `OTEL_EXPORTER_OTLP_PROTOCOL` chooses `grpc` (default) or `http/protobuf`; `OTEL_EXPORTER_OTLP_HEADERS` and the certificate apply.  
**Level:** I  
**Tests:**
  - `src/config/tests.rs::without_otel_exporter_otlp_endpoint_the_otlp_is_off`
  - `src/config/tests.rs::the_otlp_protocol_defaults_to_grpc_and_accepts_http_protobuf`
  - `src/config/tests.rs::an_invalid_otlp_setting_stops_the_start_with_every_problem_listed`
  - `tests/otlp.rs::otlp_over_http_protobuf_sends_metrics_traces_and_logs_with_the_headers`
  - `tests/otlp.rs::otlp_defaults_to_grpc_and_sends_the_three_signals`
  - `tests/otlp.rs::otlp_over_grpc_trusts_the_certificate_in_otel_exporter_otlp_certificate`

---

### UC-OPS-040

**Case:** Resource attributes on all telemetry  
**Then:** `service.name=taba`, `service.namespace` and `deployment.environment.name` coming from `OTEL_RESOURCE_ATTRIBUTES`, `service.instance.id` equal to the node ID (new at each start) and `service.version`.  
**Level:** U, I  
**Tests:**
  - `src/config/tests.rs::the_otel_variables_give_the_resource_attributes_and_the_service_name_wins`
  - `src/telemetry/otlp/metrics/tests.rs::the_request_carries_the_resource_the_scope_and_skips_families_without_series`
  - `src/telemetry/prometheus/tests.rs::the_resource_becomes_target_info`
  - `tests/metrics.rs::the_resource_attributes_come_from_the_otel_variables_and_the_node`
  - `tests/otlp.rs::otlp_over_http_protobuf_sends_metrics_traces_and_logs_with_the_headers`

---

### UC-OPS-041

**Case:** Names according to OpenTelemetry  
**Then:** no `msg.*` metric or attribute; HTTP in `http.server.request.duration`, `http.server.active_requests` and the body sizes (without a separate request counter), with `http.request.method`, `http.route`, `http.response.status_code`, `error.type`, `url.scheme` and `server.port` (which distinguishes the three ports); node-to-node calls in `http.client.request.duration`; unit with no suffix in the name, and `1` only on ratios.  
**Level:** U, I  
**Tests:**
  - `src/telemetry/metrics/tests.rs::counters_add_up_per_series`
  - `src/telemetry/metrics/tests.rs::names_follow_the_opentelemetry_vocabulary`
  - `src/telemetry/prometheus/tests.rs::histograms_become_bucket_sum_and_count_with_attributes_as_labels`
  - `tests/metrics.rs::requests_are_measured_by_route_template_never_by_topic_or_path`

---

### UC-OPS-043

**Case:** Messaging spans carry `messaging.system=taba`, `messaging.destination.name`, `messaging.operation.type` and `messaging.message.id`; the topic tags go as `taba.topic.tag.<key>`; failure and durability-event spans carry `taba.durability_event=true`, so the Collector keeps them in tail sampling.  
**Level:** C  
**Tests:**
  - `tests/otlp.rs::messaging_spans_carry_the_semantic_attributes_and_the_topic_tags`
  - `tests/otlp.rs::a_failed_operation_span_carries_the_durability_event_mark`
  - `tests/otlp.rs::a_cluster_write_is_one_trace_with_a_register_and_a_commit_span_per_node`

---

### UC-OPS-044

**Case:** The SDK sampling follows `OTEL_TRACES_SAMPLER` and `OTEL_TRACES_SAMPLER_ARG` (default `parentbased_traceidratio`); a received `traceparent` with the decision to sample is respected.  
**Level:** I  
**Tests:**
  - `src/config/tests.rs::the_sampler_follows_otel_traces_sampler_and_defaults_to_parentbased_traceidratio`
  - `tests/otlp.rs::a_sampled_traceparent_is_respected_and_the_ratio_sampler_drops_the_rest`
  - `tests/otlp.rs::always_off_exports_no_spans`

---

### UC-OPS-045

**Case:** The node's `GET /metrics` and the OTLP work on a single node (one-node profile).  
**Level:** I  
**Tests:**
  - `tests/metrics.rs::metrics_is_the_prometheus_text_of_this_node_only`

---

### UC-OPS-046

**Case:** `GET /cluster/status` and `/nodes/{nodeId}/metrics`, `/drain`, `/backup`, `/stats/topics` with a token that is not the root, and with an unknown `nodeId`  
**Then:** `403 auth.forbidden` with `required: "root"`; with the root token, the cluster status, the node's Prometheus text and the drain status; an unknown `nodeId` is `404 node.not-found`.  
**Level:** I  
**Tests:**
  - `tests/nodes_api.rs::the_cluster_and_node_routes_need_the_admin_permission_and_an_unknown_node_is_404`

---

### UC-OPS-047

**Case:** `/nodes/{nodeId}/…` received by a node that is, or is not, the `nodeId`  
**Then:** The node that is it answers from its own data and nothing crosses the cluster port; otherwise it calls the target **once** (`node-call`) and returns the answer as it came; starting the drain of another node through any node drains that one; a drained node stays in `GET /nodes` as `drained` and stays addressable; an unknown `nodeId` calls no one.  
**Level:** C  
**Tests:**
  - `tests/nodes_api.rs::a_node_answers_for_itself_or_calls_the_node_that_has_the_data_once`

---

### UC-OPS-048

**Case:** `/nodes/{nodeId}/…` for a node that does not answer  
**Then:** `502 forward.bad-gateway` naming the node, after a single attempt (no retry).  
**Level:** C  
**Tests:**
  - `tests/nodes_api.rs::a_node_that_does_not_answer_is_a_failure_that_names_it_with_no_retry`

---

### UC-OPS-049

**Case:** `GET /stats/topics`, `/stats/topics/{topic}` and `/stats/topics/{topic}/groups` through any node of a cluster  
**Then:** The cluster's numbers, complete (12 messages published on three nodes show 12 through every node), with `partial: false` and `missingNodes: []`; `?scope=node` is that node alone and the three nodes add up to the cluster; each group shows once with the messages of every node.  
**Level:** I, C  
**Tests:**
  - `tests/nodes_api.rs::the_statistics_are_the_clusters_not_one_nodes`

---

### UC-OPS-050

**Case:** A node does not answer a consolidated read (`/stats/topics…`, `/nodes`, `/cluster/status`)  
**Then:** `200` with `partial: true` and `missingNodes: [{ nodeId, reason }]` (`timeout` or `unreachable`) naming that node; the numbers are those of the others; when the node returns, `partial` is `false` and the numbers are complete.  
**Level:** C  
**Tests:**
  - `tests/nodes_api.rs::a_node_that_does_not_answer_makes_the_consolidated_reads_partial_and_says_which`

---

### UC-OPS-051

**Case:** `GET /cluster/status` and `GET /cluster/backup` with the root token  
**Then:** Each node's `NodeStatus` carries `runtime` (`activeRequests`, `rateLimitRejected`, `channelRttP95Seconds`) beside memory and disk; `/cluster/backup` lists the S3 backup state of every node with `nodeId`; without a backup, `422 backup.not-configured`.  
**Level:** C  
**Tests:**
  - `tests/nodes_api.rs::the_cluster_status_carries_the_load_of_each_node_and_the_backup_is_consolidated`
  - `tests/nodes_api.rs::without_a_backup_the_cluster_backup_route_says_so`

---

### UC-OPS-052

**Case:** `GET /health/cluster` with the root token  
**Then:** each node's `NodeStatus` carries `excludedSince` (since when it records the log of excluded messages) and `summary` carries `excludedCutoff` (the cluster's cut-off date, the most recent among the active ones), so the operator knows how far the restart trusts the log.  
**Level:** C  
**Tests:**
  - `tests/excluded_log.rs::the_cluster_cut_off_is_the_latest_start_among_the_active_members`

---

### UC-OPS-053

**Case:** The restoration of the previous lives has not ended
**Then:** `GET /health/cluster` shows the `previous-life-pending` condition (warning) until the vote closes or the operator forces; the log has the warning of a restoration with absent nodes.
**Level:** C
**Tests:**
  - `src/cluster/health/tests.rs::a_restoration_in_progress_raises_previous_life_pending_as_a_warning`
  - `tests/restore_vote.rs::the_cluster_waits_for_the_expected_nodes_then_the_vote_restores_it_and_releases_the_fifo`
  - `tests/restore_vote.rs::in_strict_mode_the_restoration_stays_held_after_g_until_the_operator_forces_it`

---


## CLR: Contract of the cluster routes (DTOs and common rules)

### UC-CLR-002

**Case:** Every `register`, `commit` and `rollback` carries the `operationId` (GUID v7 of the coordinator) and is idempotent by it. A register with no commit or rollback expires after `write.pending.ttl`.  
**Level:** U, C  
**Tests:**
  - `src/cluster/members/tests.rs::a_registration_without_commit_or_rollback_expires_and_each_phase_repeats_by_its_operation_id`
  - `src/cluster/protocol/dto_tests.rs::every_phase_of_every_two_phase_call_carries_the_operation_id`
**Note:** Only the unit part (U) is proven; the full level is U, C. Expiry by `write.pending.ttl` is proven only for node registrations; it is missing for message operations.

---

### UC-CLR-004

**Case:** Invalid body on the cluster routes  
**Then:** `400` `validation.failed`, `validation.required` or `validation.unknown-field`.  
**Level:** U, C  
**Tests:**
  - `src/cluster/protocol/dto_tests.rs::an_invalid_body_on_a_cluster_route_is_a_400_with_a_validation_code`
**Note:** Only the unit part (U) is proven; the full level is U, C.

---

### UC-CLR-005

**Case:** The cluster DTOs (`Member`, `MemberTable`, `JoinRequest`, `NodeRegisterRequest`, `NodeUnregisterRequest`, `OperationRef`, `VoteRequest`, `VoteResponse`, `DefinitionProposal`, `DefinitionApply`, `TopicDefinition`, `TokenRecord`, `MessageRegisterRequest`, `VisibilityRegisterRequest`, `AckRegisterRequest`, `TakeRequest`, `TakeResponse`, `MessageRecord`, `IdleResponse`, `LossRecord`, `LossAck`, `RecoverResult`, `StreamEnd`) serialize and deserialize with the documented fields and types, and the `null` values of `ttl`, `maxDeliveries` and `maxMessageBytes` of the `TopicDefinition` are sent as `null`.  
**Level:** U  
**Tests:**
  - `src/cluster/protocol/dto_tests.rs::the_cluster_dtos_have_the_documented_fields_and_types`

---

### UC-CLR-006

**Case:** The `TopicDefinition` DTO equals the JSON stored in the `topics` table  
**Then:** the `Topic` fields without `effective`, `deadLetter` and `source`.  
**Level:** U  
**Tests:**
  - `src/engine/topics/tests.rs::the_cluster_definition_is_the_topic_json_without_effective_dead_letter_and_source`

---

### UC-CLR-010

**Case:** Cluster-only codes  
**Then:** `cluster.not-member`, `cluster.node-frozen`, `cluster.join-unreachable`, `cluster.conflict`, `cluster.wrong-node`, `fifo.misdirected` and `cluster.operation-unknown`.  
**Level:** U, C  
**Tests:**
  - `src/core/error/tests.rs::the_codes_only_the_cluster_uses_are_in_the_catalog_with_their_statuses`
**Note:** Only the unit part (U) is proven; the full level is U, C.

---

### UC-OPS-054

**Case:** The probe of the old IPs ended with nodes missing
**Then:** `GET /health/cluster` shows the `members-missing` condition (warning) while the table has fewer active members than the previous life's.
**Level:** C
**Tests:**
  - `src/cluster/health/tests.rs::a_probe_that_ended_with_nodes_missing_raises_members_missing_as_a_warning`
  - `tests/regroup.rs::when_the_probe_time_ends_with_nodes_missing_the_members_missing_condition_shows`

---


### UC-OPS-055

**Case:** The node runs the one-node profile with something relaxed (factor 1, TLS off or `auth.dev-token`)
**Then:** `GET /health/cluster` shows the `reduced-profile` condition (warning, informative); `health.single-node-condition=false` hides it.
**Level:** U
**Tests:**
  - `src/cluster/health/tests.rs::the_reduced_profile_is_an_informative_warning`

---

### UC-OPS-056

**Case:** `GET /nodes/{nodeId}/gateways` — and its twin `GET /node/gateways` on the monitoring port — says what the gateways of one node are and what they served ([39-gateway.md](39-gateway.md#monitoring)): one entry per protocol, in the order `sqs`, `sns`, `amqp`, `kafka`, with `enabled` and `port` from the configuration and the counters `connections`, `connectionsTotal`, `connectionsClosed`, `connectionsRefused`, `requests` and `errors`  
**Then:** a gateway that is off answers `enabled: false` with `port: null` and its counters at zero; an unknown `nodeId` is `404 node.not-found`.  
**Level:** U, I  
**Tests:**
  - `src/gateway/stats/tests.rs::the_configuration_says_which_gateways_are_on_and_on_which_port`
  - `tests/gateway_sqs.rs::the_gateways_status_says_which_are_on_and_what_they_served`

---

### UC-OPS-057

**Case:** `operations.allowed-ips` does not include the IP of the orchestrator or of the load balancer that calls the probes  
**Then:** `/health/live` and `/health/ready` of the operations port answer anyway; the other routes of the port get `403 ops.ip-not-allowed` (D76)  
**Level:** I  
**Tests:**
  - `tests/operations.rs::the_operations_routes_only_accept_the_allowed_ips`

---

### UC-OPS-058

**Case:** The topic and disk conditions with no configuration  
**Then:** they come on with defaults (`backlog` 10000 messages or 15 min, `stalled` 5 min, `idle` 1 h, `group-stalled` 5 deliveries, `storage-pressure` 1 GB free), and `0` turns each off (D90)  
**Level:** U, I  
**Tests:**
  - `src/config/tests.rs::the_conditions_have_thresholds_by_default_and_zero_turns_one_off`
  - `tests/topic_stats.rs::with_the_defaults_a_fifo_group_stuck_on_its_head_is_reported`

---
### UC-OPS-059

**Case:** The cluster's latency percentiles (D364)  
**Then:** they come from the sum of the nodes' histograms (each node sends its buckets): a slow node with few messages does not set the p50 of the whole topic; an answer without the buckets (a node of an older version) still reads, and then the percentile is the maximum of the nodes'.  
**Level:** U  
**Tests:**
  - `src/http/topic_stats/raw/tests.rs::the_cluster_percentiles_come_from_the_sum_of_the_nodes_histograms`

---
### UC-OPS-060

**Case:** The operations port's `/metrics/topics*` in the cluster view (D364)  
**Then:** through any node, the 12 messages published on three nodes show as 12, with `partial: false`; `scope=node` is that node alone and the three add up to the cluster; the topic's detail joins the group lists of every node, so `groups` (3) and `noisyShare` (4/12) are exact; `/metrics/topics/{topic}/groups` shows each group once.  
**Level:** C  
**Tests:**
  - `tests/nodes_api.rs::the_monitoring_routes_consolidate_the_cluster_and_the_detail_counts_the_groups_exactly`

---
### UC-OPS-061

**Case:** A consume call answered without a message (D396)  
**Then:** `emptyReceives` and its rate grow, with or without `waitTime`; a call that delivered or was refused does not count.  
**Level:** U, I  
**Tests:**
  - `src/engine/messages/tests/stats_events.rs::a_consume_call_without_a_message_is_an_empty_receive_and_a_delivery_is_not`
  - `tests/metrics.rs::the_topic_metrics_say_how_many_workers_listen_and_how_many_calls_came_back_empty`

---
### UC-OPS-062

**Case:** Consumers in long polling (D396)  
**Then:** `waitingConsumers` is how many wait on the queue right now; one that is served or goes away stops counting.  
**Level:** U, I  
**Tests:**
  - `src/engine/messages/tests/stats_events.rs::the_waiting_consumers_are_those_in_long_polling_right_now`
  - `tests/metrics.rs::the_topic_metrics_say_how_many_workers_listen_and_how_many_calls_came_back_empty`

---
### UC-OPS-063

**Case:** The empty receives and the waiting consumers of the cluster (D396)  
**Then:** any node answers the sum of all of them; what a node of an older version sends, without the fields, counts as zero.  
**Level:** U, C  
**Tests:**
  - `src/http/topic_stats/raw/tests.rs::the_empty_receives_and_the_waiting_consumers_add_up_and_an_older_node_has_none`
  - `tests/replication.rs::any_node_answers_the_empty_receives_and_the_waiting_consumers_of_the_whole_cluster`

---
### UC-CLR-001

**Case:** Every `/cluster/*` route only accepts whoever is in the member table (`403` `cluster.not-member`), except the four exceptions (UC-SEG-018).  
**Level:** C  
**Tests:**
  - `tests/mtls.rs::only_members_use_the_cluster_routes_and_the_caller_is_the_connection_ip_not_a_header`

---

### UC-CLR-007

**Case:** `GET /cluster/topics/{id}/idle` answers `IdleResponse` (`topicId`, `idleSeconds`, `sinceStart`); unknown topic  
**Then:** `404` `topic.not-found`.  
**Level:** C  
**Tests:**
  - `tests/volatile_cluster.rs::the_idle_route_answers_a_duration_and_says_when_it_counts_from_the_start`

---

### UC-CLR-009

**Case:** `GET /cluster/status` returns the `NodeStatus`; there is no `GET /cluster/metrics` (each node exposes its own metrics).  
**Level:** C  
**Tests:**
  - `tests/conditions.rs::every_node_answers_its_status_and_a_healthy_cluster_reports_ok`

---

### UC-CLR-011

**Case:** The batch of message operations (`BatchRequest`/`BatchReply`, protobuf) comes back as it went for every kind of operation and phase, with the body of each message byte for byte (all 256 values and line breaks), the trace context of each item, and a field a later version adds ignored; a body that is not a batch, or a reply that is not a batch reply, is refused, and an item of an unknown kind is an error of that item only; the body of a decoded message does not keep the batch buffer alive
**Level:** U
**Tests:**
  - `src/cluster/protocol/wire/tests.rs::every_operation_of_a_batch_comes_back_as_it_went`
  - `src/cluster/protocol/wire/tests.rs::a_body_with_every_byte_value_and_line_breaks_is_kept_byte_for_byte`
  - `src/cluster/protocol/wire/tests.rs::a_decoded_body_does_not_keep_the_batch_alive`
  - `src/cluster/protocol/wire/tests.rs::an_empty_batch_is_valid_and_has_no_items`
  - `src/cluster/protocol/wire/tests.rs::a_body_that_is_not_a_batch_is_an_error_of_the_whole_call`
  - `src/cluster/protocol/wire/tests.rs::an_item_of_an_unknown_kind_is_an_error_of_that_item_only`
  - `src/cluster/protocol/wire/tests.rs::a_field_a_later_version_adds_is_ignored`
  - `src/cluster/protocol/wire/tests.rs::the_trace_context_of_each_item_travels_with_it`
  - `src/cluster/protocol/wire/tests.rs::the_results_come_back_in_order_with_the_error_of_each_item`
  - `src/cluster/protocol/wire/tests.rs::a_reply_that_is_not_a_batch_reply_is_refused`
  - `src/cluster/protocol/wire/tests.rs::a_request_that_is_not_a_message_operation_goes_out_as_an_unspecified_item`
  - `src/cluster/protocol/wire/tests.rs::the_bytes_of_a_batch_are_the_golden_vector`

---

### UC-CLR-012

**Case:** `POST /cluster/batch` on a real node answers one result per item in order (the error of an item does not touch the others, and an unreadable item is its own error), accepts an empty batch, refuses `application/json` (`415`), a body that is not a batch (`400`) and a batch above `cluster.batch.max-items` (`413`), and the routes of one operation (including `take` and the FIFO forward) answer `404 route.not-found`; a `take` and a FIFO forward are items with a result of their own
**Level:** I
**Tests:**
  - `tests/batch.rs::the_batch_route_answers_one_result_per_item_and_an_error_in_one_does_not_touch_the_others`
  - `tests/batch.rs::the_batch_route_refuses_what_is_not_protobuf_and_what_is_not_a_batch`
  - `tests/batch.rs::a_batch_with_more_items_than_the_limit_is_refused_whole`
  - `tests/batch.rs::a_take_and_a_fifo_publication_are_items_of_the_batch_with_a_result_of_their_own`

---


## CFG: Configuration and startup validations

### UC-CFG-001

**Case:** Every parameter can be set by an environment variable with the `TABA_` prefix and the key in uppercase with `.` and `-` replaced by `_` (`topics.distributor.max-targets` → `TABA_TOPICS_DISTRIBUTOR_MAX_TARGETS`).  
**Level:** U  
**Tests:**
  - `src/config/params/tests.rs::env_name_follows_the_documented_rule`

---

### UC-CFG-002

**Case:** The documented default values apply when the parameter is not defined (for example `replication.factor` 3, `write.quorum` 2 at rf 3, `delivery.visibility-timeout.default` 120, `delivery.max-messages.default` 10, `retention.ttl.default` 14 days, `retention.max-deliveries.default` 10, `fifo.dedup.window` 300 s, `cluster.vote.quorum-percent` 51, `cluster.vote.min-voters` 2).  
**Level:** U  
**Tests:**
  - `src/config/tests.rs::documented_defaults_apply_when_nothing_is_set`
  - `src/config/tests.rs::quorum_defaults_to_the_majority_of_the_replication_factor`

---

### UC-CFG-003

**Case:** **No limit** means that the ceiling does not exist while the variable is not defined (`topics.distributor.max-targets`, `topics.volatile.max-count`).  
**Level:** U, I  
**Tests:**
  - `src/config/tests.rs::without_limit_means_the_ceiling_does_not_exist_until_set`

---

### UC-CFG-004

**Case:** The node does not start, with an explicit message, in each of these cases  
**Then:** repeated or occupied ports; `cluster.entry-address` absent in production; `auth.enabled=true` without a root token, or a short root token; a defined `auth.root-token-file` or `cluster.tls.dir` that does not exist; certificate folder without a valid pair; `operations.port` in use or invalid `operations.allowed-ips`; `write.quorum` outside 1 to `replication.factor` (refused in validation); `storage.dir` that cannot be created or written.  
**Level:** I  
**Tests:**
  - `tests/startup.rs::an_occupied_api_port_stops_startup_naming_the_port`
  - `tests/startup.rs::an_occupied_cluster_port_stops_startup_in_production`
  - `tests/startup.rs::a_storage_dir_that_cannot_be_created_stops_startup`

---

### UC-CFG-005

**Case:** `message.max-bytes` cannot exceed `message.hard-limit`.  
**Level:** U  
**Tests:**
  - `src/config/tests.rs::default_message_size_cannot_pass_the_hard_limit`

---

### UC-CFG-008

**Case:** A configuration value with an invalid type (text where a number is expected, for example) prevents the start with a message that names the parameter.  
**Level:** U  
**Tests:**
  - `src/config/source/tests.rs::invalid_value_names_the_parameter_and_its_variable`
  - `src/config/tests.rs::wrong_type_stops_startup_naming_the_parameter`

---

### UC-CFG-009

**Case:** The precedence is  
**Then:** environment variable, then the `.yml` file, then the table default. An empty variable counts as not defined.  
**Level:** U  
**Tests:**
  - `src/config/source/tests.rs::environment_wins_over_file_and_file_over_default`
  - `src/config/source/tests.rs::empty_environment_value_counts_as_unset`

---

### UC-CFG-010

**Case:** A given file path (`--config` or `TABA_CONFIG_FILE`) that does not exist prevents the start, with the path in the message; the absent default path (`/etc/taba/taba.yml`) does not.  
**Level:** U  
**Tests:**
  - `src/config/tests.rs::an_explicit_config_file_that_does_not_exist_stops_startup`

---

### UC-CFG-011

**Case:** An unknown key in the `.yml` file prevents the start, with the key name in the message; an unknown `TABA_*` variable only generates a warning in the log.  
**Level:** U  
**Tests:**
  - `src/config/source/tests.rs::unknown_yaml_key_is_rejected_by_name`
  - `src/config/source/tests.rs::unknown_taba_variable_becomes_a_warning`

---

### UC-CFG-012

**Case:** A duration without a unit is refused (`60`); with `ms`, `s`, `m`, `h` or `d` it applies. A size uses binary units (`5MB` is 5,242,880 bytes) and accepts a number alone as bytes.  
**Level:** U  
**Tests:**
  - `src/config/source/tests.rs::durations_need_a_unit`
  - `src/config/source/tests.rs::sizes_are_binary_and_accept_plain_bytes`

---

### UC-CFG-013

**Case:** The `cluster.restore.*` parameters (`grace` 5m, `strict` false, `clock-slack` 5s, `probe.timeout` 2h, `probe.interval` 10s) and the limits of the excluded log (`storage.excluded.max-size` 100MB and `storage.excluded.max-age` 24h) have defaults; a zero `grace` or `probe.interval`, a `probe.timeout` shorter than `probe.interval` and a zero limit of the log are validation problems; a value of the wrong type is refused when read  
**Then:** the node does not start with invalid values and shows the key.  
**Level:** U  
**Tests:**
  - `src/config/tests.rs::the_restore_parameters_have_defaults_and_invalid_values_stop_the_start`
  - `src/config/tests.rs::the_limits_of_the_excluded_log_have_defaults_and_invalid_values_stop_the_start`

---


### UC-CFG-014

**Case:** `cluster.tls.enabled=false` and `auth.dev-token` are only accepted with `replication.factor=1`; `auth.dev-token` shorter than 32 characters is refused; with factor 1 `cluster.entry-address` is no longer required
**Then:** the node does not start with the refused value and shows the key; the default stays the production one (TLS on, entry address required).
**Level:** U
**Tests:**
  - `src/config/tests.rs::the_one_node_profile_needs_no_entry_address_and_relaxes_only_with_factor_one`

---

### UC-CFG-015

**Case:** A configuration still sets a removed key (`mode`, `development.resume-on-start`, or one of the three that never had an effect: `cluster.sync.stream.max-line-bytes`, `cluster.sync.stream.idle-timeout`, `stats.topics.cache-ttl`)  
**Then:** the node starts, with a warning in the log that names the keys  
**Level:** U  
**Tests:**
  - `src/config/tests.rs::the_removed_development_parameters_only_warn`
  - `src/config/tests.rs::the_keys_that_never_had_an_effect_are_ignored_with_a_warning`

---

## BKP: Optional S3 backup

### UC-BKP-001

**Case:** Without `backup.s3.bucket` the feature **does not exist**  
**Then:** the node is the usual one and `GET /node/backup`, `POST /node/backup/flush` and `POST /cluster/backup/flush` answer `422` `backup.not-configured`. With the bucket configured but **S3 down at start**, the node **starts with a warning** and the cluster works as without the backup (the feature turns on by itself when S3 returns).  
**Level:** I, C  
**Tests:**
  - `src/engine/messages/tests/backup.rs::without_a_backup_nothing_is_told_and_a_missing_body_is_still_a_loss`
  - `tests/backup.rs::with_s3_down_at_start_the_nodes_start_with_a_warning_and_the_cluster_works`
  - `tests/backup.rs::without_a_bucket_the_backup_does_not_exist_and_its_routes_say_so`
  - `tests/s3_store.rs::an_unreachable_s3_is_an_error_the_caller_can_swallow_not_a_panic`

---

### UC-BKP-002

**Case:** The `backup.*` configuration has the documented defaults (`delay` 60 s, `meta.interval` 60 s, segment of 8 MB, 5000 messages or 60 s, heartbeat 15 s, `dead-after` 60 s, `drain.timeout` 30 s, eviction 85/70/90); the credentials are **optional** (without them the default AWS chain applies); `endpoint` turns on `path-style`; the secret never appears in `Debug`; contradictory values prevent the start.  
**Level:** U  
**Tests:**
  - `src/cluster/backup/tests.rs::the_backup_rules_come_from_the_configuration_with_the_documented_defaults`
  - `src/cluster/backup/tests.rs::the_example_configuration_files_are_valid`
  - `src/cluster/backup/tests.rs::the_s3_settings_follow_the_endpoint_and_the_credentials_are_optional`

---

### UC-BKP-003

**Case:** The object store (`ObjectStore`) does `put`, `get`, `get_range`, `get_suffix`, `list` and `delete`, and conditional write (`If-None-Match`, `If-Match`), both on the in-memory fake and on the S3 client (against an S3 over HTTP); a `404` is "does not exist", a `412` is "the condition failed", and an unreachable S3 is an error the caller swallows. **S3 never enters the publishing path:** with it down, publishing and consumption continue, and the `outbox` keeps the IDs until it returns.  
**Level:** U, C  
**Tests:**
  - `src/storage/backup/store/tests.rs::a_store_without_conditional_writes_says_so_and_one_that_is_down_fails`
  - `src/storage/backup/store/tests.rs::conditional_writes_create_once_and_replace_only_the_known_version`
  - `src/storage/backup/store/tests.rs::the_memory_store_does_what_the_object_store_trait_promises`
  - `tests/backup.rs::when_the_primary_dies_the_new_primary_sends_what_was_still_pending`
  - `tests/s3_store.rs::the_s3_client_does_what_the_object_store_contract_says_against_an_s3_server`

---

### UC-BKP-004

**Case:** The base prefix (`backup.s3.prefix`) goes in front of **all** the keys and stays out of the listings; empty, nothing changes.  
**Level:** U, C  
**Tests:**
  - `src/storage/backup/store/tests.rs::the_base_prefix_goes_in_front_of_every_key_and_out_of_the_listing`
  - `tests/s3_store.rs::the_base_prefix_is_a_folder_in_the_bucket`

---

### UC-BKP-005

**Case:** The object names follow the design  
**Then:** `topics/<topic>.json`, `tokens/<id>.json`, `nodes/<id>.json`, `messages/<topic>/<topicId>/<firstId>_<writer>_<seq>.seg`, `journal/…/<instant>_<writer>_<seq>.jrn`; the `topicId` in the path prevents a recreated topic from resurrecting messages of the old one.  
**Level:** U  
**Tests:**
  - `src/storage/backup/keys/tests.rs::segments_of_a_recreated_topic_do_not_share_a_prefix_with_the_old_one`
  - `src/storage/backup/keys/tests.rs::the_key_layout_follows_the_documented_one`

---

### UC-BKP-006

**Case:** The **segment** ends in an index footer (id, offset, size)  
**Then:** the footer can be read from the end of the object without downloading it (asking for more if the footer is larger than the guess) and a single message by `Range`; garbage is refused.  
**Level:** U  
**Tests:**
  - `src/storage/backup/segment/tests.rs::a_segment_round_trips_with_its_footer_index`
  - `src/storage/backup/segment/tests.rs::a_short_tail_asks_for_the_whole_footer_and_garbage_is_refused`
  - `src/storage/backup/segment/tests.rs::metadata_survives_the_conversion_both_ways`
  - `src/storage/backup/segment/tests.rs::one_message_is_read_by_range_without_downloading_the_segment`

---

### UC-BKP-007

**Case:** The **journal** stores the last state of each changed message (counter, deadline, receipt, dead-letter) or the removal; the journal's state overrides that of the segment copy; an unreadable journal is an error, not a panic.  
**Level:** U  
**Tests:**
  - `src/storage/backup/journal/tests.rs::a_broken_journal_is_an_error_not_a_panic`
  - `src/storage/backup/journal/tests.rs::a_journal_round_trips_states_and_removals`
  - `src/storage/backup/journal/tests.rs::a_state_record_overwrites_the_delivery_fields_of_the_segment_copy`

---

### UC-BKP-008

**Case:** `_backup.db` stores the `outbox` (only IDs, from oldest to newest, without repeating), the references of the saved messages, the segments the node wrote with how many live messages, and the sequence counter (which survives a restart).  
**Level:** U  
**Tests:**
  - `src/storage/backup/db/tests.rs::a_segment_is_reported_dead_only_when_its_last_message_dies`
  - `src/storage/backup/db/tests.rs::committing_a_segment_records_the_references_and_empties_the_outbox`
  - `src/storage/backup/db/tests.rs::sequence_numbers_never_repeat_and_a_topic_can_be_forgotten`
  - `src/storage/backup/db/tests.rs::the_outbox_keeps_only_ids_and_hands_them_out_oldest_first`

---

### UC-BKP-009

**Case:** The **commit** of a message only inserts a row in the `outbox`  
**Then:** the engine only notifies the backup (`stored`) and **never waits for S3**.  
**Level:** U, C  
**Tests:**
  - `src/engine/messages/tests/backup.rs::publishing_only_tells_the_backup_and_never_waits_for_it`
  - `src/storage/backup/db/tests.rs::the_outbox_keeps_only_ids_and_hands_them_out_oldest_first`
  - `tests/backup.rs::a_message_consumed_before_the_delay_never_reaches_s3_and_the_rest_does`
  - `tests/backup.rs::publishing_never_waits_for_s3_and_the_outbox_keeps_the_ids_while_it_is_down`

---

### UC-BKP-010

**Case:** A message confirmed and consumed **before `backup.delay`** never goes to S3 (leaves the `outbox` without generating an upload); those that pass the window are uploaded.  
**Level:** C  
**Tests:**
  - `tests/backup.rs::a_message_consumed_before_the_delay_never_reaches_s3_and_the_rest_does`

---

### UC-BKP-011

**Case:** The segment closes at whichever comes first  
**Then:** size, **number of messages** or age (`backup.segment.*`).  
**Level:** C  
**Tests:**
  - `tests/backup.rs::a_message_consumed_before_the_delay_never_reaches_s3_and_the_rest_does`
  - `tests/backup.rs::a_segment_closes_by_message_count_before_it_gets_old`

---

### UC-BKP-012

**Case:** Only **after the PUT confirms** do the batch rows leave the `outbox` and gain a reference; an S3 that fails leaves everything as it is, and the upload tries again when it returns.  
**Level:** U, C  
**Tests:**
  - `src/storage/backup/db/tests.rs::committing_a_segment_records_the_references_and_empties_the_outbox`
  - `tests/backup.rs::a_message_consumed_before_the_delay_never_reaches_s3_and_the_rest_does`
  - `tests/backup.rs::publishing_never_waits_for_s3_and_the_outbox_keeps_the_ids_while_it_is_down`

---

### UC-BKP-013

**Case:** The mutable state goes in a **journal** every `backup.meta.interval`, only the last state of each message; a delivery is a state change and an **ack is a removal** (a loose message is never deleted from the bucket). Only already saved messages enter the journal, and one that dies **during the upload** of its segment enters as a removal.  
**Level:** U, C  
**Tests:**
  - `src/engine/messages/tests/backup.rs::a_delivery_is_a_state_change_and_an_ack_is_a_removal`
  - `src/storage/backup/db/tests.rs::a_message_that_died_during_the_upload_is_not_alive_and_is_journaled_as_removed`
  - `src/storage/backup/db/tests.rs::only_saved_messages_enter_the_journal_and_a_death_is_a_removal`
  - `tests/backup.rs::the_journal_keeps_the_last_state_and_an_ack_is_a_removal_that_empties_the_segment`

---

### UC-BKP-014

**Case:** The primary deletes a segment from the bucket **only when all its messages have died** (ack, `ttl`, dead-letter); partially dead, it stays.  
**Level:** U, C  
**Tests:**
  - `src/storage/backup/db/tests.rs::a_message_that_died_during_the_upload_is_not_alive_and_is_journaled_as_removed`
  - `src/storage/backup/db/tests.rs::a_segment_is_reported_dead_only_when_its_last_message_dies`
  - `tests/backup.rs::the_journal_keeps_the_last_state_and_an_ack_is_a_removal_that_empties_the_segment`

---

### UC-BKP-015

**Case:** **All** queues enter the backup  
**Then:** volatile and dead-letter ones too.  
**Level:** C  
**Tests:**
  - `src/engine/messages/tests/backup.rs::a_message_that_goes_to_the_dead_letter_is_removed_from_the_queue_and_stored_in_the_other`
  - `tests/backup.rs::volatile_queues_and_dead_letters_are_backed_up_too`

---

### UC-BKP-016

**Case:** The topic definition is written by the **managing node** in `topics/<name>.json`; with S3 down the change **still holds** (is never refused) and is rewritten when it returns.  
**Level:** C  
**Tests:**
  - `tests/backup.rs::definitions_and_tokens_go_to_the_bucket_and_a_failure_never_refuses_the_change`

---

### UC-BKP-017

**Case:** Topic removal writes a **tombstone** in the definition and deletes, in the background, the segments and journals of the `topicId`.  
**Level:** C  
**Tests:**
  - `tests/backup.rs::removing_a_topic_leaves_a_tombstone_and_clears_its_messages_from_the_bucket`

---

### UC-BKP-018

**Case:** Each token goes in a `tokens/<id>.json` with the salted hash (**never the secret**); revocation deletes the object.  
**Level:** C  
**Tests:**
  - `tests/backup.rs::definitions_and_tokens_go_to_the_bucket_and_a_failure_never_refuses_the_change`
  - `tests/backup.rs::tokens_go_to_the_bucket_one_file_each_and_a_revoked_token_disappears`

---

### UC-BKP-019

**Case:** Each node writes `nodes/<id>.json` with id, ips, port, state and a `seq` that grows at each heartbeat; on leaving cleanly (drain) it removes its own file and stops beating.  
**Level:** U, C  
**Tests:**
  - `src/cluster/backup/tests.rs::the_node_writes_its_own_heartbeat_with_a_growing_sequence`
  - `tests/backup.rs::every_node_beats_in_the_bucket_with_a_growing_sequence_and_leaves_on_drain`

---

### UC-BKP-020

**Case:** Whoever observes **does not compare times**  
**Then:** it keeps the ETag of each heartbeat and the (monotonic) instant when it changed; the node is **dead** when the ETag does not change for `backup.dead-after`, and a file seen for the first time counts as fresh; without a file, the node is dead; with S3 unreadable the result is **unknown** (the behavior without the backup applies).  
**Level:** U  
**Tests:**
  - `src/cluster/backup/tests.rs::a_heartbeat_is_fresh_while_its_etag_changes_and_dead_when_it_stops`
  - `src/cluster/backup/tests.rs::a_node_without_a_file_is_dead_and_an_unreadable_bucket_says_nothing`
  - `tests/backup.rs::an_unreachable_node_with_a_fresh_heartbeat_is_not_excluded_until_the_heartbeat_expires`

---

### UC-BKP-021

**Case:** A node **unreachable with a fresh heartbeat** is alive in another partition  
**Then:** the vote **does not exclude it** until the heartbeat expires; on expiring, it is excluded.  
**Level:** C  
**Tests:**
  - `tests/backup.rs::an_unreachable_node_with_a_fresh_heartbeat_is_not_excluded_until_the_heartbeat_expires`

---

### UC-BKP-022

**Case:** **Three of five** nodes go down at the same time  
**Then:** the two survivors exclude the dead after the heartbeat expires, and the messages that only existed on the dead are **fetched from S3** (it only becomes a loss if S3 does not have them either).  
**Level:** C  
**Tests:**
  - `tests/backup.rs::after_a_crash_the_survivor_waits_for_the_heartbeats_to_expire_and_restores`
  - `tests/backup.rs::three_of_five_nodes_fall_and_the_survivors_find_the_missing_messages_in_s3`

---

### UC-BKP-023

**Case:** The node that starts and **finds no one** beating (all expired) is the **single survivor**  
**Then:** it starts a one-node cluster and restores. A **running** survivor excludes the dead by itself, even below `cluster.vote.min-voters`.  
**Level:** U, C  
**Tests:**
  - `src/cluster/backup/tests.rs::a_node_with_no_cluster_in_the_bucket_only_starts_alone_if_it_is_the_first_or_the_stop_list_says_so`
  - `src/cluster/backup/tests.rs::the_verdict_tells_a_live_cluster_from_a_dead_one_from_an_empty_bucket`
  - `tests/backup.rs::a_planned_stop_flushes_everything_and_the_next_start_restores_the_cluster`
  - `tests/backup.rs::a_single_survivor_excludes_the_dead_even_below_the_minimum_of_voters`
  - `tests/backup.rs::after_a_crash_the_survivor_waits_for_the_heartbeats_to_expire_and_restores`

---

### UC-BKP-024

**Case:** If some `member` node beats in the bucket, the node that starts **is not alone** and proceeds by the normal path; a node that is also starting (`joining`) does not prove that the cluster exists; without a trace of a cluster, only `first-node` (or the stop list) authorizes starting alone.  
**Level:** U  
**Tests:**
  - `src/cluster/backup/tests.rs::a_node_with_no_cluster_in_the_bucket_only_starts_alone_if_it_is_the_first_or_the_stop_list_says_so`
  - `src/cluster/backup/tests.rs::only_one_survivor_gets_the_restore_lock_and_the_other_waits_as_a_normal_node`
  - `src/cluster/backup/tests.rs::the_verdict_tells_a_live_cluster_from_a_dead_one_from_an_empty_bucket`

---

### UC-BKP-025

**Case:** Two restorers at the same time  
**Then:** the `restore/lock.json` **lock** (created with `If-None-Match`) gives the win to one; the other waits and joins as a normal node; the lock expires by `backup.restore.lock-ttl` if the holder disappears. On an S3 **without conditional write** the node warns that the lock is not safe and continues.  
**Level:** U  
**Tests:**
  - `src/cluster/backup/tests.rs::only_one_survivor_gets_the_restore_lock_and_the_other_waits_as_a_normal_node`
  - `src/cluster/backup/tests.rs::without_conditional_writes_the_lock_is_unsafe_but_the_node_still_starts`
  - `src/storage/backup/store/tests.rs::a_store_without_conditional_writes_says_so_and_one_that_is_down_fails`
  - `tests/s3_store.rs::conditional_writes_use_if_none_match_and_if_match_and_a_412_is_not_an_error`

---

### UC-BKP-026

**Case:** The restore returns definitions, tokens (minus the expired) and messages  
**Then:** segments plus the last state of the journal; the messages the journal removed are discarded.  
**Level:** U, C  
**Tests:**
  - `src/cluster/backup/restore.rs::the_last_journal_state_wins_and_removals_drop_the_message`
  - `tests/backup.rs::a_planned_stop_flushes_everything_and_the_next_start_restores_the_cluster`
  - `tests/backup.rs::after_a_crash_the_survivor_waits_for_the_heartbeats_to_expire_and_restores`

---

### UC-BKP-027

**Case:** The cleanup of `nodes/` only deletes the files of ids that **are not members** and whose heartbeat **expired**; a fresh file is never deleted (it may be a live node in another partition).  
**Level:** U  
**Tests:**
  - `src/cluster/backup/tests.rs::cleaning_nodes_removes_only_dead_files_of_nodes_that_are_not_in_the_cluster`

---

### UC-BKP-028

**Case:** With the disk above 85% the node deletes the `.body` of messages that already have a reference in the bucket, down to 70%; the row in `_topic.db` stays.  
**Level:** C  
**Tests:**
  - `tests/backup.rs::a_full_disk_evicts_the_bodies_already_in_s3_and_reading_one_goes_back_to_the_bucket`

---

### UC-BKP-029

**Case:** Reading a message whose body was evicted fetches the body from the segment by `Range`; without the backup, the vanished body remains a loss.  
**Level:** U, C  
**Tests:**
  - `src/engine/messages/tests/backup.rs::a_body_the_eviction_removed_from_disk_comes_back_from_the_backup`
  - `tests/backup.rs::a_full_disk_evicts_the_bodies_already_in_s3_and_reading_one_goes_back_to_the_bucket`

---

### UC-BKP-030

**Case:** During flush and drain, on reaching 90% the move from memory to disk **pauses** until eviction frees space (at most `backup.drain.timeout`).  
**Level:** U, C  
**Tests:**
  - `src/engine/messages/tests/backup.rs::the_drain_asks_the_backup_before_each_memory_to_disk_write`
  - `tests/backup.rs::at_ninety_percent_the_memory_to_disk_pass_pauses_until_the_disk_has_room`

---

### UC-BKP-031

**Case:** The **drain** sends to S3, with priority, everything on disk and the `outbox` **before** the node leaves the cluster; the node only reaches `drained` after the upload (or the deadline) and removes its own heartbeat.  
**Level:** C  
**Tests:**
  - `tests/backup.rs::a_planned_stop_flushes_everything_and_the_next_start_restores_the_cluster`

---

### UC-BKP-032

**Case:** `POST /node/backup/flush` does memory → disk, disk → S3 and `outbox` → S3, **without deregistering or stopping the node**, and answers a report (`complete`).  
**Level:** C  
**Tests:**
  - `tests/backup.rs::the_node_flush_sends_everything_without_stopping_the_node`

---

### UC-BKP-033

**Case:** `POST /cluster/backup/flush` forwards to all nodes and gathers the responses; a slow node appears as pending.  
**Level:** C  
**Tests:**
  - `tests/backup.rs::the_cluster_flush_asks_every_node_and_a_slow_one_shows_up_as_pending`

---

### UC-BKP-034

**Case:** `POST /cluster/stop` does the drain on **all** nodes and the coordinator writes `cluster/stop.json` with the live nodes and the order in which they stopped; with S3 unavailable it still does the disk drain and answers with a **warning** that the backup was not sent.  
**Level:** C  
**Tests:**
  - `tests/backup.rs::a_planned_stop_flushes_everything_and_the_next_start_restores_the_cluster`
  - `tests/backup.rs::with_s3_down_the_stop_still_drains_every_node_and_warns_that_the_backup_was_not_sent`

---

### UC-BKP-035

**Case:** **Starting the cluster** is starting the processes  
**Then:** the restore happens by itself, the first node uses the stop list to avoid waiting for the death deadline, the lock and the list are released at the end. A crash (no list) waits for the `backup.dead-after` deadline.  
**Level:** C  
**Tests:**
  - `tests/backup.rs::a_planned_stop_flushes_everything_and_the_next_start_restores_the_cluster`

---

### UC-BKP-036

**Case:** The primary tells the replicas, in a batch, which messages are already in the bucket; the replica only stores the reference of what it has; a message that dies on a replica forgets the reference without touching the journal or the segment count (those belong to the owner).  
**Level:** U, C  
**Tests:**
  - `src/storage/backup/db/tests.rs::a_replica_keeps_the_reference_but_never_the_journal_or_the_segment_count`
  - `tests/backup.rs::the_primary_tells_the_replicas_which_messages_are_already_in_the_bucket`

---

### UC-BKP-037

**Case:** When the primary dies or stops being the owner, the **heir adopts** what is not yet in the bucket and sends it after `backup.delay`; the old owner forgets.  
**Level:** U, C  
**Tests:**
  - `src/engine/messages/tests/backup.rs::a_replica_becomes_the_owner_and_adopts_and_the_old_owner_releases`
  - `tests/backup.rs::when_the_primary_dies_the_new_primary_sends_what_was_still_pending`

---

### UC-BKP-038

**Case:** `GET /node/backup` shows the backup state (S3 up, send queue, segments, what is still missing  
**Then:** `pending`).  
**Level:** C  
**Tests:**
  - `tests/backup.rs::the_cluster_flush_asks_every_node_and_a_slow_one_shows_up_as_pending`

---

### UC-BKP-039

**Case:** With S3 down at stop, the upload **does not block forever**  
**Then:** after `backup.drain.timeout` the node finishes the drain anyway.  
**Level:** C  
**Tests:**
  - `tests/backup.rs::with_s3_down_the_stop_still_drains_every_node_and_warns_that_the_backup_was_not_sent`

---

### UC-BKP-040

**Case:** A single node (one-node profile) owns everything and also does the backup.  
**Level:** I  
**Tests:**
  - `tests/backup.rs::a_single_node_owns_everything_and_backs_up_too`

---

### UC-BKP-041

**Case:** A node finishes restoring its lives and S3 holds live messages of the blocks it is **primary** of that nobody has
**Then:** the scan brings them back through the path of the restoration (topic, dead, quorum) and leaves them available; what the node already has is skipped, and a second pass adds nothing.
**Level:** C
**Tests:**
  - `tests/scan_s3.rs::the_scan_brings_back_the_messages_of_the_bucket_that_no_node_has`

---

### UC-BKP-042

**Case:** S3 holds a message that the journal already records as removed, or one with no removal in the journal that the node's log of excluded messages says is dead
**Then:** the scan discards it in both cases: S3 is not proof of life and does not widen the window of the log.
**Level:** C
**Tests:**
  - `tests/scan_s3.rs::the_scan_discards_what_the_journal_removed_and_what_the_log_says_is_dead`

---

### UC-BKP-043

**Case:** S3 does not answer at the start
**Then:** the scan is skipped with a warning and the node goes on with its disk only, serving normally.
**Level:** C
**Tests:**
  - `tests/scan_s3.rs::with_s3_down_the_scan_is_skipped_and_the_node_goes_on_with_its_disk`

---

### UC-BKP-044

**Case:** The scan consults the journal of a topic
**Then:** it reads the journal **once per topic** and keeps it for the next pass (the query tells "removed" from "not found" because only what the journal removes leaves the set).
**Level:** C
**Tests:**
  - `tests/scan_s3.rs::the_scan_reads_the_journal_of_a_topic_once_and_keeps_it_for_the_next_pass`

---

### UC-BKP-045

**Case:** The S3 bucket answers slowly during the scan at the start
**Then:** only the **FIFO** queues wait (the pass that holds them includes the scan, and the "I am done" notice only goes out at its end); the rest of the cluster is available, the plain queue publishes and delivers, and when the bucket answers the scan ends, the cluster is restored and the FIFO is released.
**Level:** C
**Tests:**
  - `tests/cold_start.rs::a_slow_bucket_holds_only_the_fifo_queues_the_rest_of_the_cluster_is_available`

---

### UC-BKP-046

**Case:** A member leaves and a node looks in the bucket for what it should hold, right after a message of a segment was acknowledged and before the journal reaches the bucket
**Then:** the message **does not come back**: the node's log of excluded messages says it is dead, so it is not delivered again and the next acks are not refused for lack of quorum.
**Level:** C
**Tests:**
  - `tests/backup.rs::a_message_acked_before_the_journal_reaches_the_bucket_does_not_come_back_from_s3`

---

## CHS: Chaos with a verified history

### UC-CHS-001

**Case:** A three-node cluster is hit by a seeded sequence of faults (a node isolated, a pair cut in both directions or in one, replies lost, 40% loss on a link, 15 ms of delay, a mute node, the wall clock jumping 8 s, one at a time) while clients publish to a plain queue and to a FIFO queue with three groups, consume and ack
**Then:** after the faults are healed and the queues drained, the recorded history has no violation of I1 (no loss), I2 (no phantom), I3 (definitive ack), I4 (FIFO order and a single storage) or I6 (every loss declared) ([37-guarantees.md](37-guarantees.md)); the run also proves it did something (confirmed and delivered messages), and the faults go on past their number (12) until a publication is confirmed. The same seed draws the same faults; `TABA_CHAOS_SEEDS=from..to` sweeps a range of seeds (the nightly run)
**Level:** C
**Tests:**
  - `tests/chaos.rs::seed_1_keeps_the_guarantees`
  - `tests/chaos.rs::seed_2_keeps_the_guarantees`
  - `tests/chaos.rs::seed_3_keeps_the_guarantees`
  - `tests/chaos.rs::seed_4_keeps_the_guarantees`
  - `tests/chaos.rs::a_range_of_seeds_keeps_the_guarantees`

---

### UC-CHS-002

**Case:** The history checker is given a history that breaks one guarantee (a confirmed publication never delivered and not declared, a delivery nobody published, a delivery after a `204` ack, a FIFO group out of order or stored twice)
**Then:** it reports the violation with the code of the guarantee (`I1/I6`, `I2`, `I3`, `I4`); a clean history, a loss that was declared and an indeterminate publication that was delivered are not violations; the nemesis draws the same faults from the same seed
**Level:** U
**Tests:**
  - `tests/chaos.rs::a_clean_history_has_no_violation`
  - `tests/chaos.rs::a_confirmed_publication_never_delivered_is_a_loss_unless_declared`
  - `tests/chaos.rs::a_delivery_without_a_publication_is_a_phantom`
  - `tests/chaos.rs::a_message_delivered_after_its_ack_is_a_violation`
  - `tests/chaos.rs::a_group_delivered_out_of_order_or_stored_twice_is_a_violation`
  - `tests/chaos.rs::the_same_seed_draws_the_same_faults`

---

### UC-CHS-003

**Case:** A test programs a network fault: a cut in one direction only, replies that are lost after the call ran, loss on a link drawn from a seed, or the healing of everything at once
**Then:** only the programmed direction fails (the other still reaches); a call with a lost reply runs on the destination and fails the caller as a network error; the same seed loses the same calls and another seed loses others; `heal_all` removes every programmed fault
**Level:** U
**Tests:**
  - `src/cluster/transport/memory/tests.rs::a_one_way_cut_stops_one_direction_only_and_heals`
  - `src/cluster/transport/memory/tests.rs::a_lost_reply_runs_the_call_and_fails_the_caller`
  - `src/cluster/transport/memory/tests.rs::the_loss_of_a_link_repeats_from_the_seed`
  - `src/cluster/transport/memory/tests.rs::heal_all_removes_every_programmed_failure`

---

### UC-CHS-004

**Case:** A queue with `maxDeliveries: 2` and its dead-letter queue run inside the chaos run, with a consumer that never acks the poison messages (`seq % 3 == 0`)
**Then:** every confirmed poison message ends in the dead-letter queue and is not delivered again from its queue afterwards; a message acked on its queue never reaches the dead-letter; the checker also demands at most `maxDeliveries` deliveries from that queue. A delivery commit that reaches the owner after its own invisibility ended does not put a message that used up its deliveries back in the ready list: the next choice hides it for an instant and the next release sends it to the dead-letter ([D180](30-decisions.md))
**Level:** C, U
**Tests:**
  - `src/engine/messages/tests/cluster.rs::a_commit_that_arrives_after_its_invisibility_does_not_deliver_past_the_limit`
  - `tests/chaos.rs::a_poison_message_that_reaches_the_dead_letter_after_its_deliveries_is_clean`
  - `tests/chaos.rs::a_poison_message_that_never_reaches_the_dead_letter_is_a_violation`
  - `tests/chaos.rs::a_message_delivered_over_its_limit_is_a_violation`
  - `tests/chaos.rs::a_message_in_both_places_is_a_violation`
  - `tests/chaos.rs::seed_1_keeps_the_guarantees`
  - `tests/chaos.rs::seed_2_keeps_the_guarantees`
  - `tests/chaos.rs::seed_3_keeps_the_guarantees`
  - `tests/chaos.rs::seed_4_keeps_the_guarantees`
  - `tests/chaos.rs::a_range_of_seeds_keeps_the_guarantees`

---

### UC-CHS-005

**Case:** The coordinator has decided to commit an ack, a node lost the register (it expired while the node was cut off) and the coordinator registers it again before the commit, when the receipt of the delivery has expired
**Then:** the register sent again does not check the receipt (an ack goes as a `discard`), so the owner applies the ack the other nodes already applied; the message does not stay only on the owner, and its FIFO group is not blocked ([D180](30-decisions.md)). The chaos run checks it end to end (I1: every confirmed message is delivered)
**Level:** U, C
**Tests:**
  - `src/cluster/protocol/tests.rs::the_register_repeated_after_the_decision_checks_no_receipt`
  - `tests/chaos.rs::seed_1_keeps_the_guarantees`
  - `tests/chaos.rs::seed_2_keeps_the_guarantees`
  - `tests/chaos.rs::seed_3_keeps_the_guarantees`
  - `tests/chaos.rs::seed_4_keeps_the_guarantees`

---

### UC-CHS-006

**Case:** The wall clock jumps forward past `write.pending.ttl` (an NTP correction, a virtual machine that resumes) while an ack is between its register and its commit, and the message has used up its deliveries
**Then:** the pending register does not expire, because it is measured on the monotonic clock; the move to the dead-letter that the end of the invisibility starts gets `409 cluster.conflict` and waits, the ack is committed and confirmed with `204`, and the message does not reach the dead-letter (I5 of [37-guarantees.md](37-guarantees.md), [D245](30-decisions.md)). On the test clock a `jump` moves only the wall clock and an `advance` moves both
**Level:** U, C
**Tests:**
  - `src/core/clock/tests.rs::a_jump_moves_the_wall_clock_and_leaves_the_monotonic_one`
  - `src/core/clock/tests.rs::the_manual_monotonic_clock_also_follows_real_time`
  - `src/core/clock/tests.rs::the_system_monotonic_clock_never_goes_back`
  - `tests/replication.rs::a_wall_clock_jump_does_not_expire_an_ack_waiting_for_its_commit`
  - `tests/chaos.rs::seed_1_keeps_the_guarantees`
  - `tests/chaos.rs::a_range_of_seeds_keeps_the_guarantees`

---

### UC-CHS-007

**Case:** The register of an ack really expires on the owner (a pause longer than `write.pending.ttl` between the register and the commit: a long partition, a stopped process), and the owner moves the message to the dead-letter in the gap  
**Then:** the late commit of the ack registers again without checking the receipt (the decision is final, PRB-075), but the register is refused with `message.not-found` because the message is in the dead-letter; the client does not get `204` for a message that is in the dead-letter (I5 of [37-guarantees.md](37-guarantees.md), PRB-085)  
**Level:** C  
**Tests:**
  - `tests/replication.rs::an_ack_whose_register_expired_is_not_confirmed_when_the_message_went_to_the_dead_letter`

---

## BNC: Local comparative benchmark (`bench/run.sh`)

### UC-BNC-001

**Case:** `bench/run.sh --dry-run` is run with a profile, some systems and a durability level; or with a system, a profile, a workload or a durability that does not exist
**Then:** it prints the plan (systems, workloads, durability, the limits of each server, the same for all, the share of the OMB runner, the estimated time and the order of the systems in each round, rotated) and starts nothing; the unknown name is refused with a message and a non-zero status. `--cpus` and `--memory` replace the limit of each server ([38-benchmarks.md](38-benchmarks.md))
**Level:** U
**Tests:**
  - `bench/run.test.mjs::o dry-run imprime o plano, a estimativa e a ordem em rodízio, sem tocar no Docker`
  - `bench/run.test.mjs::o servidor recebe o mesmo limite para todos os sistemas e o executor fica com o resto`
  - `bench/run.test.mjs::um sistema, um perfil, um workload ou uma durabilidade desconhecidos são recusados`
  - `bench/run.test.mjs::com --nodes 1,3 o plano traz o cluster, e um sistema sem compose-cluster.yml fica só com um nó`

---

### UC-BNC-002

**Case:** A system is added as a folder in `bench/systems/`; the workloads and the profiles are files of `bench/`
**Then:** every folder has a `compose.yml` (a service called `server`, a healthcheck, the `BENCH_CPUS` and `BENCH_MEMORY` limits, a pinned image), the `env-` and `driver-` files of the two durability levels and a README; `--systems <name>` finds it without any change in `run.sh`; each workload takes the duration and the warm-up of the profile, and the `standard` profile runs the six
**Level:** U
**Tests:**
  - `bench/run.test.mjs::cada pasta de bench/systems é um sistema completo, com imagem fixada e os dois níveis de durabilidade`
  - `bench/run.test.mjs::um sistema novo é encontrado pela pasta, sem mudar o run.sh`
  - `bench/run.test.mjs::os seis workloads usam a duração e o aquecimento do perfil`

---

### UC-BNC-003

**Case:** `bench/report.mjs` reads the folder of a run (the OMB JSON of each round, `machine.json`, `failed.txt`)
**Then:** `results.md` opens with the "local, not representative" banner, shows per workload and durability the median of the rounds with the minimum and the maximum (no interval for one round), lists the cells that failed, ends with the known differences of each system and names no winner; the latency and throughput charts are written as SVG
**Level:** U
**Tests:**
  - `bench/report.test.mjs::a mediana e os nomes dos arquivos`
  - `bench/report.test.mjs::o relatório abre com a faixa de máquina local`
  - `bench/report.test.mjs::a tabela traz a mediana e o intervalo das rodadas`
  - `bench/report.test.mjs::os gráficos SVG saem e a lista das falhas aparece`
  - `bench/report.test.mjs::o relatório não elege vencedor e anota o RabbitMQ`

---

### UC-BNC-005

**Case:** The `consume` profile (or any `backlog-*` workload) is reported
**Then:** each `backlog-*` workload accumulates 1 GB with the consumer stopped and releases it (`backlog-1kb`: 1 consumer; `backlog-100b`: 100 bytes; `backlog-1kb-4c`: 4 partitions and 4 consumers); the report shows the **backlog drain rate** (the mean consumption after the peak of the backlog, while there is backlog left) in place of the end-to-end latency, which there is only the time spent in the queue, and says that Taba, RabbitMQ and NATS ack each message while Kafka and Redpanda commit an offset in batches; Kafka and Redpanda keep `enable.auto.commit=false`. `bench/cluster-trend.sh` with `MODE=consume` measures the same drain for Taba with one node and with three
**Level:** U
**Tests:**
  - `bench/report.test.mjs::a drenagem do backlog é a média do consumo desde o pico, sem o consumidor parado`
  - `bench/report.test.mjs::o workload de backlog mostra a drenagem no lugar da latência e avisa que a confirmação não é igual`
  - `bench/run.test.mjs::o perfil consume roda só os workloads de backlog e todos os sistemas leem o backlog com confirmação manual`

---

### UC-BNC-006

**Case:** The cost of a message is measured inside the test process, with no container: the heap per waiting message, the heap calls and the time of publishing, taking and acking
**Then:** a test binary with a counting allocator on top of mimalloc publishes 5 000 messages of 1 KB through the HTTP API of a real node and prints the live heap per message (asked for and reserved, by block size), what stays after the ack and the heap calls per message of the node (the client's are left out); two more tests print the requests per second of publish, take and ack with 16 clients; the engine test prints the time per message of each operation and checks that the queue ends empty; a message is "in memory" until it is acked or goes to disk
**Level:** I and U
**Tests:**
  - `tests/memory_cost.rs::heap_cost_of_a_message`
  - `tests/memory_cost.rs::throughput_of_publish_take_and_ack`
  - `tests/memory_cost.rs::throughput_of_take_and_of_ack_apart`
  - `tests/memory_cost.rs::throughput_by_concurrency`
  - `tests/memory_cost.rs::throughput_in_batches`
  - `tests/memory_cost.rs::cost_of_the_cluster_path`
  - `src/engine/messages/tests/cost.rs::publishing_taking_and_acking_a_deep_backlog_one_by_one`
  - `src/engine/messages/tests/cost.rs::a_message_is_in_memory_until_it_is_acked_or_demoted`

---

### UC-BNC-007

**Case:** A system cannot complete `max-rate-1kb` (NATS JetStream with `sync_interval: always` makes one fsync per message; its publications run past the client timeout and the OMB rate controller drops the rate to zero), and its folder has a `max-rate-sweep` file with fixed rates
**Then:** `bench/run.sh` replaces `max-rate-1kb` of that system by one `rate-<n>-1kb` cell per rate (`simple-1kb` with that rate), the plan says so, and the other systems keep the maximum rate; `generate-bench.mjs` shows for that system the highest rate it sustained (consumed at least 95 % of it) and says so in the note of the chart; a system that sustained none stays out of the bars, and a second line of the note says how far it got (its highest 10-second rate) and why ([38-benchmarks.md](38-benchmarks.md#results))
**Level:** U
**Tests:**
  - `bench/run.test.mjs::um sistema com max-rate-sweep troca a taxa máxima por taxas fixas e os outros seguem com a taxa máxima`

---

### UC-BNC-008

**Case:** The benchmark runs on another machine: `bench/run.sh --target ssh --host user@ip` (or `BENCH_HOST` in `bench/remote.env`), a Linux host with Docker reached by an SSH key
**Then:** `bench/remote.sh` copies to the host only what the run needs, with LF line endings, and starts `bench/run.sh` there in its own session; the log is followed and `Ctrl+C` only stops following; at the end the folder of the run, its log and its exit code come back to `bench/results/`; `status` says which run is going or how it ended; a missing host, a remote option without `--target ssh`, an unknown target and a run the host does not have are refused ([38-benchmarks.md](38-benchmarks.md#on-another-machine-over-ssh))
**Level:** U
**Tests:**
  - `bench/remote.test.mjs::--target ssh copies the code to the host with LF line endings and runs the plan there`
  - `bench/remote.test.mjs::a remote run is started in the background, followed, and its log and exit code come back`
  - `bench/remote.test.mjs::the remote run refuses a missing host, a remote flag without --target ssh and a missing run`

---

## GTW: Gateway for the AWS SDKs

### UC-GTW-001

**Case:** The credentials file of the gateway maps each access key to a secret and to a Taba token; it is read again while the node runs, an invalid new content keeps the previous keys, and a file that cannot be read when the node starts stops the start ([39-gateway.md](39-gateway.md))  
**Level:** U  
**Tests:**
  - `src/gateway/aws/credentials/tests.rs::a_valid_file_gives_the_secret_and_the_token_of_each_key`
  - `src/gateway/aws/credentials/tests.rs::an_entry_without_a_secret_or_a_token_is_refused`
  - `src/gateway/aws/credentials/tests.rs::the_file_is_read_again_and_an_invalid_one_keeps_the_previous_keys`
  - `src/gateway/aws/credentials/tests.rs::an_unreadable_file_at_the_start_is_an_error`
  - `src/gateway/tests.rs::the_credentials_file_is_optional_but_an_invalid_one_stops_the_start`

---

### UC-GTW-002

**Case:** A request signed with SigV4 is accepted when the signature, the date (15 minutes either way) and the body agree (the vector of the AWS test suite included); a wrong secret, a changed path or body, a declared payload hash that is not the body, or an old date is refused  
**Level:** U  
**Tests:**
  - `src/gateway/aws/sigv4/tests.rs::hmac_matches_the_rfc_4231_vector`
  - `src/gateway/aws/sigv4/tests.rs::the_signature_of_the_aws_test_suite_is_accepted`
  - `src/gateway/aws/sigv4/tests.rs::a_wrong_secret_or_a_changed_request_does_not_match`
  - `src/gateway/aws/sigv4/tests.rs::a_signature_far_from_the_clock_is_expired`
  - `src/gateway/aws/sigv4/tests.rs::what_sign_produces_verify_accepts_with_a_body_and_a_query`
  - `src/gateway/aws/sigv4/tests.rs::a_declared_payload_hash_that_is_not_the_body_is_refused`
  - `src/gateway/aws/sigv4/tests.rs::a_missing_or_malformed_authorization_header_is_reported`
  - `src/gateway/aws/sigv4/tests.rs::the_amz_date_is_read_in_utc`

---

### UC-GTW-003

**Case:** An error of the client API becomes the AWS error the SDK expects: a topic that does not exist is `QueueDoesNotExist`, a permission error `AccessDenied`, an overload `ThrottlingException` / `RequestThrottled` and a cluster or drain error `ServiceUnavailable` (a receiver fault, with `Retry-After`)  
**Level:** U  
**Tests:**
  - `src/gateway/aws/errors/tests.rs::a_topic_that_does_not_exist_is_a_queue_that_does_not_exist`
  - `src/gateway/aws/errors/tests.rs::permission_errors_are_access_denied`
  - `src/gateway/aws/errors/tests.rs::overload_and_cluster_errors_tell_the_client_to_retry`
  - `src/gateway/aws/errors/tests.rs::a_validation_error_is_an_invalid_parameter_and_an_unknown_one_is_internal`

---

### UC-GTW-004

**Case:** The XML of the Query protocol escapes the reserved characters, drops the characters XML 1.0 cannot carry and keeps accented text  
**Level:** U  
**Tests:**
  - `src/gateway/aws/xml/tests.rs::the_reserved_characters_are_escaped`
  - `src/gateway/aws/xml/tests.rs::control_characters_xml_cannot_carry_are_dropped_and_text_is_kept`
  - `src/gateway/aws/xml/tests.rs::elements_are_written_in_order`

---

### UC-GTW-005

**Case:** The form of the Query protocol is decoded into the shape of the JSON protocol (numbered lists in order, lists of objects), and a repeated or conflicting name, too many pairs, a position too large, a path too deep or text that is not UTF-8 is refused  
**Level:** U  
**Tests:**
  - `src/gateway/aws/form/tests.rs::plain_pairs_are_decoded_with_plus_as_space`
  - `src/gateway/aws/form/tests.rs::numbered_segments_become_lists_in_numeric_order`
  - `src/gateway/aws/form/tests.rs::lists_of_objects_keep_their_fields`
  - `src/gateway/aws/form/tests.rs::a_repeated_or_conflicting_name_is_refused`
  - `src/gateway/aws/form/tests.rs::limits_bound_what_a_form_can_ask_for`
  - `src/gateway/aws/form/tests.rs::text_that_is_not_utf8_is_refused`

---

### UC-GTW-006

**Case:** The gateway calls the client API in the process with the token of the access key, the connection address of the caller and the client-IP headers of the proxy, never forwards the AWS signature, and turns an error of the API into the AWS error with its `Retry-After`  
**Level:** U  
**Tests:**
  - `src/gateway/backend/tests.rs::the_call_carries_the_token_the_peer_and_the_proxy_headers`
  - `src/gateway/backend/tests.rs::the_aws_signature_never_reaches_the_client_api`
  - `src/gateway/backend/tests.rs::a_body_goes_with_its_content_type`
  - `src/gateway/backend/tests.rs::an_error_of_the_api_becomes_an_aws_error_with_the_retry_after`

---

### UC-GTW-007

**Case:** A message without attributes is stored as its plain text; with attributes it is stored as an envelope that comes back whole; `MD5OfMessageBody` and `MD5OfMessageAttributes` follow the AWS encoding; the attributes of a request are checked (type, value, name, up to 10)  
**Level:** U  
**Tests:**
  - `src/gateway/envelope/tests.rs::a_message_without_attributes_is_stored_as_its_plain_text`
  - `src/gateway/envelope/tests.rs::a_message_with_attributes_is_an_envelope_that_comes_back_whole`
  - `src/gateway/envelope/tests.rs::a_message_that_was_not_published_through_the_gateway_is_read_as_text`
  - `src/gateway/envelope/tests.rs::the_md5_of_the_body_is_the_md5_of_its_bytes`
  - `src/gateway/envelope/tests.rs::the_md5_of_the_attributes_follows_the_aws_encoding`
  - `src/gateway/envelope/tests.rs::the_names_are_sorted_before_the_md5`
  - `src/gateway/envelope/tests.rs::the_attributes_of_a_request_are_checked`

---

### UC-GTW-008

**Case:** A standard SQS queue name is the Taba topic name, the URL and the ARN carry it and come back, and names SQS refuses and `-dead-letter` names are refused; a `.fifo` name is the FIFO topic of the name without the suffix  
**Level:** U  
**Tests:**
  - `src/gateway/naming/tests.rs::a_valid_sqs_name_is_the_topic_name`
  - `src/gateway/naming/tests.rs::names_sqs_refuses_are_refused`
  - `src/gateway/naming/tests.rs::the_dead_letter_names_are_refused_and_a_fifo_name_is_the_topic_without_the_suffix`
  - `src/gateway/naming/tests.rs::the_url_and_the_arn_carry_the_name_and_come_back`
  - `src/gateway/naming/tests.rs::a_url_without_an_account_and_a_name_is_a_queue_that_does_not_exist`

---

### UC-GTW-009

**Case:** The `ReceiptHandle` carries the message `id` and the `receiptToken` (URL-safe, no state), and a text that is not a handle is `ReceiptHandleIsInvalid`  
**Level:** U  
**Tests:**
  - `src/gateway/sqs/receipt/tests.rs::a_handle_gives_back_the_id_and_the_receipt_token`
  - `src/gateway/sqs/receipt/tests.rs::a_handle_is_safe_in_a_url_and_in_a_form`
  - `src/gateway/sqs/receipt/tests.rs::a_text_that_is_not_a_handle_is_invalid`

---

### UC-GTW-010

**Case:** The JSON protocol is chosen by `X-Amz-Target`, names the action, decodes an object body and writes an error with `__type` and the `x-amzn-query-error` header  
**Level:** U  
**Tests:**
  - `src/gateway/sqs/protocol_json/tests.rs::the_target_header_chooses_the_protocol_and_names_the_action`
  - `src/gateway/sqs/protocol_json/tests.rs::a_target_that_is_not_sqs_is_an_invalid_action`
  - `src/gateway/sqs/protocol_json/tests.rs::the_body_is_an_object_and_an_empty_body_is_no_parameters`
  - `src/gateway/sqs/protocol_json/tests.rs::an_error_carries_both_names_of_the_code`
  - `src/gateway/sqs/protocol_json/tests.rs::a_result_without_content_is_an_empty_object`

---

### UC-GTW-011

**Case:** The Query protocol reads the action and the parameters from the body and the query, gives its lists the shape of the JSON protocol (attributes, tags, names, batch entries) and writes results and errors as the XML of the protocol (flat lists, `Name`/`Value` pairs)  
**Level:** U  
**Tests:**
  - `src/gateway/sqs/protocol_query/tests.rs::the_action_and_the_parameters_come_from_the_body_and_the_query`
  - `src/gateway/sqs/protocol_query/tests.rs::a_request_without_an_action_is_refused`
  - `src/gateway/sqs/protocol_query/tests.rs::the_query_lists_take_the_shape_of_the_json_protocol`
  - `src/gateway/sqs/protocol_query/tests.rs::batch_entries_and_their_message_attributes_take_the_shape_of_the_json_protocol`
  - `src/gateway/sqs/protocol_query/tests.rs::a_result_is_written_as_the_xml_of_the_protocol`
  - `src/gateway/sqs/protocol_query/tests.rs::lists_are_flat_repeated_elements_and_the_batch_entries_are_named_by_the_action`
  - `src/gateway/sqs/protocol_query/tests.rs::an_action_without_data_answers_only_the_metadata`
  - `src/gateway/sqs/protocol_query/tests.rs::an_error_is_written_with_its_query_code`
  - `src/gateway/sqs/protocol_query/tests.rs::the_lists_may_be_named_in_the_plural_as_the_java_sdks_do`

---

### UC-GTW-012

**Case:** The gateway keys are off by default, have the documented ports, are read from the environment, and a gateway port that repeats another port of the node or a public URL without a scheme is refused  
**Level:** U  
**Tests:**
  - `src/gateway/tests.rs::the_gateway_is_off_by_default_and_has_the_documented_ports`
  - `src/gateway/tests.rs::the_keys_of_the_gateway_are_read_from_the_environment`
  - `src/gateway/tests.rs::the_port_of_the_gateway_cannot_repeat_another_port_of_the_node`
  - `src/gateway/tests.rs::a_public_url_without_a_scheme_is_refused`

---

### UC-GTW-013

**Case:** The SQS port serves both protocols against a fake client API: a send publishes plain text (or the envelope with attributes) with the delay and the queue taken from the path, a receive gives the handle, the count and the sent time, and errors and unknown actions are answered in the protocol of the client  
**Level:** U  
**Tests:**
  - `src/gateway/sqs/tests.rs::a_send_over_the_json_protocol_publishes_plain_text_and_answers_the_md5`
  - `src/gateway/sqs/tests.rs::a_send_over_the_query_protocol_answers_xml`
  - `src/gateway/sqs/tests.rs::a_message_with_attributes_is_published_as_the_envelope`
  - `src/gateway/sqs/tests.rs::a_receive_gives_the_handle_the_count_and_the_sent_time`
  - `src/gateway/sqs/tests.rs::an_error_of_the_queue_is_answered_in_the_protocol_of_the_client`
  - `src/gateway/sqs/tests.rs::an_unknown_action_is_refused`
  - `src/gateway/sqs/tests.rs::the_parameters_are_read_as_numbers_or_texts`

---

### UC-GTW-014

**Case:** With the Taba authentication on, a signed call runs with the token of its key; a wrong secret, an unknown key, no signature or a body changed after signing is refused and nothing reaches the client API  
**Level:** U  
**Tests:**
  - `src/gateway/sqs/tests.rs::with_authentication_on_a_signed_call_runs_with_the_token_of_the_key`
  - `src/gateway/sqs/tests.rs::with_authentication_on_a_wrong_secret_an_unknown_key_or_no_signature_is_refused`
  - `src/gateway/sqs/tests.rs::a_body_changed_after_signing_is_refused`

---

### UC-GTW-015

**Case:** The attributes of a queue map to the fields of the Taba queue or to the tags of the gateway, are checked (range, name, `RedrivePolicy`), the queue `Policy` is accepted and ignored, the defaults of SQS apply to what the queue does not set, tags must fit a Taba tag, and the list token comes back to where the page stopped  
**Level:** U  
**Tests:**
  - `src/gateway/sqs/queues/tests.rs::the_attributes_that_have_a_field_in_taba_use_it_and_the_others_go_to_tags`
  - `src/gateway/sqs/queues/tests.rs::values_out_of_range_and_unknown_names_are_refused`
  - `src/gateway/sqs/queues/tests.rs::the_queue_policy_that_sns_needs_is_accepted_and_has_no_effect`
  - `src/gateway/sqs/queues/tests.rs::a_queue_says_its_defaults_and_the_gateway_tags_stay_hidden`
  - `src/gateway/sqs/queues/tests.rs::a_queue_without_settings_has_the_defaults_of_sqs`
  - `src/gateway/sqs/queues/tests.rs::tags_the_application_chooses_must_fit_a_taba_tag`
  - `src/gateway/sqs/queues/tests.rs::the_queue_comes_from_the_url`
  - `src/gateway/sqs/queues/tests.rs::the_list_token_comes_back_to_where_the_page_stopped`

---

### UC-GTW-016

**Case:** Message actions check what SQS checks: allowed characters, size, delay (the queue's applies unless the message says), batches of 1 to 10 entries with distinct valid ids, attributes asked for by name, `All` or prefix; the items of a batch answer become successes or AWS errors, and deleting what is already gone is not an error  
**Level:** U  
**Tests:**
  - `src/gateway/sqs/messages/tests.rs::only_the_characters_sqs_allows_are_accepted_in_a_body`
  - `src/gateway/sqs/messages/tests.rs::a_message_is_prepared_with_its_delay_md5_and_size_limit`
  - `src/gateway/sqs/messages/tests.rs::a_batch_has_one_to_ten_entries_with_distinct_valid_ids`
  - `src/gateway/sqs/messages/tests.rs::the_attributes_a_receive_asks_for_are_matched_by_name_all_or_prefix`
  - `src/gateway/sqs/messages/tests.rs::the_items_of_a_batch_answer_become_successes_or_aws_errors`
  - `src/gateway/sqs/messages/tests.rs::deleting_what_is_already_gone_is_not_an_error`
  - `src/gateway/sqs/messages/tests.rs::a_failed_entry_says_who_is_to_blame_and_the_code`

---

### UC-GTW-017

**Case:** On a real node, the SQS port only opens with its key on; the JSON and Query protocols share the same queues and a native Taba client reads what SQS sent and the other way round; a message with attributes is an envelope for a native consumer and without them plain text; the attributes and counts of a queue follow its messages  
**Level:** I  
**Tests:**
  - `tests/gateway_sqs.rs::with_the_key_off_the_gateway_does_not_open_a_port`
  - `tests/gateway_sqs.rs::without_authentication_both_protocols_share_the_queues_and_a_native_client_reads_them`
  - `tests/gateway_sqs.rs::a_message_with_attributes_is_an_envelope_for_a_native_consumer_and_plain_text_without_them`
  - `tests/gateway_sqs.rs::the_attributes_of_a_queue_come_back_and_the_counts_follow_the_messages`

---

### UC-GTW-018

**Case:** On a real node with authentication, the access key decides what the gateway may do: the permissions and the prefixes of its token apply, a wrong secret, an unknown key and no signature are refused with the AWS codes, and `ListQueues` shows only what the token reaches  
**Level:** I  
**Tests:**
  - `tests/gateway_sqs.rs::with_authentication_the_key_decides_what_the_gateway_may_do`

---

### UC-GTW-019

**Case:** A node in drain with no other node answers the SQS call with `ServiceUnavailable`, a receiver fault with `Retry-After`, so the SDK tries again  
**Level:** I  
**Tests:**
  - `tests/gateway_sqs.rs::a_draining_node_tells_the_sdk_to_try_again`

---

### UC-GTW-020

**Case:** A group or deduplication id that Taba does not accept (SQS allows more punctuation) goes as a stable hash and the original travels in the envelope, even without attributes, and comes back on receipt; an id Taba accepts goes as it is  
**Level:** U  
**Tests:**
  - `src/gateway/envelope/tests.rs::the_original_ids_of_a_fifo_message_travel_in_an_envelope_even_without_attributes`
  - `src/gateway/envelope/tests.rs::the_sha256_is_hexadecimal`
  - `src/gateway/naming/tests.rs::a_group_id_taba_accepts_goes_as_it_is_and_another_becomes_a_hash_that_keeps_the_original`
  - `src/gateway/naming/tests.rs::an_sqs_id_has_up_to_128_letters_digits_and_punctuation`
  - `src/gateway/sqs/messages/tests.rs::ids_taba_does_not_accept_go_as_hashes_and_the_original_travels_in_the_envelope`
  - `tests/gateway_sqs.rs::a_group_id_with_punctuation_taba_does_not_accept_comes_back_as_it_was_sent`

---

### UC-GTW-021

**Case:** The attributes of a FIFO queue (`FifoQueue`, `ContentBasedDeduplication`, `DeduplicationScope`, `FifoThroughputLimit`) are read and checked, the name and `FifoQueue` must agree, `ContentBasedDeduplication` only exists on a FIFO queue, and a FIFO queue cannot have a delay  
**Level:** U  
**Tests:**
  - `src/gateway/sqs/queues/tests.rs::the_fifo_attributes_are_read_and_the_content_based_deduplication_is_a_tag`
  - `src/gateway/sqs/queues/tests.rs::the_name_and_the_attributes_must_agree_on_the_kind_of_queue`
  - `src/gateway/sqs/queues/tests.rs::a_fifo_queue_cannot_have_a_delay`

---

### UC-GTW-022

**Case:** A send to a FIFO queue needs a `MessageGroupId` and a deduplication id (or content-based deduplication, where the id is the SHA-256 of the body), refuses a delay above 0 (accepts `DelaySeconds=0`, as AWS does), and answers a `SequenceNumber` that grows with the message id  
**Level:** U  
**Tests:**
  - `src/gateway/sqs/messages/tests.rs::a_fifo_message_needs_a_group_and_a_deduplication_id`
  - `src/gateway/sqs/messages/tests.rs::with_content_based_deduplication_the_id_is_the_hash_of_the_body`
  - `src/gateway/sqs/messages/tests.rs::a_fifo_message_has_no_delay`
  - `src/gateway/sqs/messages/tests.rs::the_sequence_number_grows_with_the_message_id_inside_a_group`

---

### UC-GTW-023

**Case:** The `RedrivePolicy` names the dead-letter queue (the count and the ARN are read and checked) and a queue knows the dead-letter queue it named and the source it is the dead-letter queue of  
**Level:** U  
**Tests:**
  - `src/gateway/sqs/queues/tests.rs::the_redrive_policy_names_the_dead_letter_queue_and_the_count`
  - `src/gateway/sqs/queues/tests.rs::a_queue_knows_its_dead_letter_queue_and_the_source_it_is_the_dead_letter_of`
  - `tests/gateway_sqs.rs::the_queue_named_as_the_dead_letter_queue_shows_what_the_source_dead_letters`

---

### UC-GTW-024

**Case:** On a real node, a FIFO queue is the Taba FIFO topic without the suffix (a standard queue of the same name does not exist beside it), a group is delivered in order and one message at a time, a repeated deduplication id is one message, the send checks the group, the id and the delay (`DelaySeconds=0` goes through, in a single send, in a batch and in both protocols), and the queue named as the dead-letter queue shows what the source dead-letters and is freed when the source is deleted  
**Level:** I  
**Tests:**
  - `tests/gateway_sqs.rs::a_fifo_queue_is_the_fifo_topic_of_the_name_without_the_suffix`
  - `tests/gateway_sqs.rs::a_fifo_send_checks_the_group_the_deduplication_and_the_delay_as_sqs_does`

---

### UC-GTW-025

**Case:** The signature of a call to an AWS port is checked for the service of that port (`sqs` or `sns`, same credentials file): a call signed for the other service, with a wrong secret, an unknown key or no signature is refused, the token of the key applies, and with the authentication off nobody is checked; the parameters and the HTTP answer are read and written the same way for both services  
**Level:** U  
**Tests:**
  - `src/gateway/aws/auth/tests.rs::a_call_signed_for_the_service_of_the_port_gets_the_token_of_its_key`
  - `src/gateway/aws/auth/tests.rs::a_call_signed_for_another_service_is_refused`
  - `src/gateway/aws/auth/tests.rs::a_wrong_secret_an_unknown_key_and_a_missing_signature_are_refused`
  - `src/gateway/aws/auth/tests.rs::with_the_authentication_off_nobody_is_checked_and_the_region_is_the_signed_one_or_the_default`
  - `src/gateway/aws/reply/tests.rs::the_answer_carries_the_status_the_content_type_the_request_id_and_the_extra_headers`
  - `src/gateway/aws/params/tests.rs::a_number_comes_as_a_json_number_or_as_text_and_an_empty_text_is_absent`
  - `src/gateway/aws/params/tests.rs::texts_lists_and_maps_are_read_from_the_shape_both_protocols_give`
  - `src/gateway/aws/params/tests.rs::a_path_segment_is_escaped_for_the_client_api`
  - `src/gateway/sns/tests.rs::with_authentication_the_call_is_signed_for_sns_and_carries_the_token_of_the_key`

---

### UC-GTW-026

**Case:** An SNS topic is a Taba distributor of the same name: the Query form and the XML (members and entries), the ARNs, `CreateTopic` (idempotent, tags, refusal of a queue name, a FIFO or reserved name and the attributes the distributor cannot honor), `ListTopics` (only distributors, paged), the attributes, `DeleteTopic` (idempotent, never deletes a queue) and the tags; the SNS error codes  
**Level:** U  
**Tests:**
  - `src/gateway/sns/protocol/tests.rs::the_member_and_entry_levels_of_the_form_disappear`
  - `src/gateway/sns/protocol/tests.rs::a_list_of_texts_and_the_query_string_of_a_get_are_read`
  - `src/gateway/sns/protocol/tests.rs::a_request_without_an_action_or_with_a_broken_form_is_refused`
  - `src/gateway/sns/protocol/tests.rs::a_result_is_written_with_members_and_entries`
  - `src/gateway/sns/protocol/tests.rs::an_action_without_data_answers_only_the_metadata_and_text_is_escaped`
  - `src/gateway/sns/protocol/tests.rs::an_error_names_the_sns_code_and_who_is_to_blame`
  - `src/gateway/sns/tests.rs::an_unknown_action_is_invalid_and_an_unsupported_one_says_so`
  - `src/gateway/sns/tests.rs::an_answer_is_xml_with_the_request_id_in_the_body_and_in_the_header`
  - `src/gateway/sns/tests.rs::a_body_over_the_limit_is_refused`
  - `src/gateway/sns/topics/tests.rs::a_topic_is_a_distributor_with_the_same_name_and_creating_it_again_answers_the_same_arn`
  - `src/gateway/sns/topics/tests.rs::a_name_that_is_a_queue_a_fifo_topic_or_a_bad_name_is_refused`
  - `src/gateway/sns/topics/tests.rs::the_display_name_and_the_policy_are_accepted`
  - `src/gateway/sns/topics/tests.rs::the_list_has_only_the_topics_and_goes_on_with_the_token_through_pages_full_of_queues`
  - `src/gateway/sns/topics/tests.rs::the_attributes_of_a_topic_count_its_subscriptions`
  - `src/gateway/sns/topics/tests.rs::deleting_a_topic_removes_it_and_deleting_what_is_not_a_topic_changes_nothing`
  - `src/gateway/sns/topics/tests.rs::the_tags_of_a_topic_are_added_replaced_removed_and_listed`
  - `src/gateway/naming/tests.rs::a_topic_name_is_a_distributor_name_and_the_fifo_and_dead_letter_names_are_refused`
  - `src/gateway/naming/tests.rs::the_topic_arn_and_the_subscription_arn_carry_their_names_and_come_back`
  - `src/gateway/aws/errors/tests.rs::for_sns_a_topic_that_does_not_exist_is_not_found_and_a_refused_request_is_an_invalid_parameter`
  - `src/gateway/aws/errors/tests.rs::for_sns_permission_throttling_and_cluster_errors_keep_their_meaning`

---

### UC-GTW-027

**Case:** A subscription of a queue is an exact target (`match: all`) of the distributor (a prefix while the cluster is being upgraded, and the prefixes of earlier versions still count, are listed and removed): `Subscribe` (idempotent, the queue must exist and be of the kind its ARN says, FIFO by the `.fifo` name, at most 20), `Unsubscribe` (idempotent), the lists, the attributes of a subscription (never raw, never pending); what the distributor cannot do (raw delivery, filter policy, other protocols, other attributes) is refused with a message that names it and changes nothing  
**Level:** U  
**Tests:**
  - `src/gateway/sns/subscriptions/tests.rs::subscribing_a_queue_adds_it_as_an_exact_target_and_the_arn_says_topic_and_queue`
  - `src/gateway/sns/subscriptions/tests.rs::a_fifo_queue_is_subscribed_by_its_topic_name_and_listed_with_its_fifo_name`
  - `src/gateway/sns/subscriptions/tests.rs::what_the_distributor_cannot_do_is_refused_with_a_clear_message`
  - `src/gateway/sns/subscriptions/tests.rs::a_topic_that_does_not_exist_or_a_dead_letter_queue_cannot_be_subscribed`
  - `src/gateway/sns/subscriptions/tests.rs::the_twenty_first_subscription_is_refused_and_the_first_twenty_stay`
  - `src/gateway/sns/subscriptions/tests.rs::unsubscribing_removes_the_target_and_doing_it_twice_is_not_an_error`
  - `src/gateway/sns/subscriptions/tests.rs::the_subscriptions_of_a_topic_and_of_all_the_topics_are_listed`
  - `src/gateway/sns/subscriptions/tests.rs::the_attributes_of_a_subscription_say_it_is_confirmed_and_never_raw`
  - `src/gateway/sns/subscriptions/tests.rs::while_the_cluster_is_upgraded_a_subscription_is_a_prefix_and_both_kinds_are_listed_and_removed`

---

### UC-GTW-028

**Case:** A publication is one notification (SNS envelope without signature, `Subject`, `MessageAttributes`, `MessageStructure=json`) published once to the distributor with the `MessageId` the publisher gets; what a topic of this gateway cannot take is refused before anything is published; a missing topic or a queue name is `NotFound`; a failed copy fails the call; a batch publishes each entry, fails an entry alone and fails as a whole on a bad shape  
**Level:** U  
**Tests:**
  - `src/gateway/sns/protocol/tests.rs::the_message_attributes_and_the_batch_entries_have_the_shape_the_actions_read`
  - `src/gateway/sns/publish/tests.rs::a_publication_is_one_notification_to_the_distributor_with_the_id_the_application_gets`
  - `src/gateway/sns/publish/tests.rs::the_subject_and_the_message_attributes_go_inside_the_notification`
  - `src/gateway/sns/publish/tests.rs::text_that_needs_escaping_survives_the_notification`
  - `src/gateway/sns/publish/tests.rs::a_message_for_each_protocol_gives_the_queue_the_sqs_text_or_the_default`
  - `src/gateway/sns/publish/tests.rs::what_a_topic_of_this_gateway_cannot_take_is_refused_before_anything_is_published`
  - `src/gateway/sns/publish/tests.rs::publishing_to_a_topic_that_does_not_exist_or_to_a_queue_is_not_found_and_publishes_nothing`
  - `src/gateway/sns/publish/tests.rs::a_topic_with_no_subscription_accepts_the_publication`
  - `src/gateway/sns/publish/tests.rs::when_a_copy_fails_the_call_fails_so_the_application_publishes_again`
  - `src/gateway/sns/publish/tests.rs::a_batch_publishes_each_entry_and_answers_an_id_for_each`
  - `src/gateway/sns/publish/tests.rs::an_entry_that_is_wrong_fails_alone_and_the_others_go`
  - `src/gateway/sns/publish/tests.rs::a_batch_with_a_bad_shape_or_a_missing_topic_fails_as_a_whole`
  - `src/gateway/sns/publish/tests.rs::the_notification_has_the_fields_of_sns_and_none_of_the_signature`

---

### UC-GTW-029

**Case:** The SNS gateway is off by default and turns on by itself (independent of SQS); on a real node a publication reaches the queues subscribed and only those, in the notification with the id the publisher got, the native API sees the distributor and its targets, a queue whose name only starts like the subscribed one gets nothing, subscriptions made at the same instant are all kept (and a prefix set natively is a subscription), topics and queues stay apart, the permissions and prefixes of the token and the service of the signature apply, and a draining node tells the SDK to try again  
**Level:** I  
**Tests:**
  - `src/gateway/tests.rs::the_sns_gateway_is_off_by_default_and_its_keys_are_read_from_the_environment`
  - `tests/gateway_sns.rs::a_publication_reaches_the_queues_subscribed_and_only_those_and_the_native_api_sees_the_same`
  - `tests/gateway_sns.rs::a_publication_from_the_native_api_and_one_from_sns_are_the_same_to_the_queue`
  - `tests/gateway_sns.rs::a_subscription_reaches_only_its_queue_and_subscriptions_at_the_same_time_are_all_kept`
  - `tests/gateway_sns.rs::with_authentication_the_key_and_the_service_of_the_signature_decide_what_sns_may_do`
  - `tests/gateway_sns.rs::a_draining_node_tells_the_sdk_to_try_again`

---

### UC-GTW-030

**Case:** SQS and SNS are served on one port: the port of the gateway cannot repeat another port of the node for either protocol and opens when SQS or SNS is on; a request goes to the protocol of the service in the credential scope of its signature, of the SQS JSON `X-Amz-Target`, or, unsigned, of the `Action` of its form, with the body kept; a call for a protocol that is off answers `404` with the key that turns it on
**Level:** I
**Tests:**
  - `src/gateway/tests.rs::the_one_port_of_the_gateway_cannot_repeat_another_port_of_the_node_for_either_protocol`
  - `src/gateway/dispatch/tests.rs::a_signed_call_goes_to_the_service_of_its_credential_scope`
  - `src/gateway/dispatch/tests.rs::the_json_protocol_of_sqs_is_known_by_its_target_header`
  - `src/gateway/dispatch/tests.rs::an_unsigned_form_goes_to_the_service_of_its_action_and_its_body_is_kept`
  - `src/gateway/dispatch/tests.rs::an_unsigned_call_for_a_service_that_is_off_is_told_so`
  - `src/gateway/dispatch/tests.rs::a_service_that_is_off_answers_with_the_key_that_turns_it_on`
  - `src/gateway/dispatch/tests.rs::a_body_over_the_limit_is_left_to_the_sqs_handler`
  - `src/gateway/dispatch/tests.rs::every_action_of_sns_the_port_knows_is_a_distinct_name`
  - `tests/gateway_sns.rs::one_port_serves_both_protocols_and_a_protocol_that_is_off_says_which_key_turns_it_on`

---

## IAC: Terraform, OpenTofu and Pulumi providers

### UC-IAC-001

**Case:** The provider configuration comes from the attributes or, when left out, from `TABA_URL`, `TABA_TOKEN`, `TABA_CA_CERT` and `TABA_CREATE_OR_UPDATE` ([40-terraform.md](40-terraform.md))  
**Then:** The defaults are applied (`request_timeout` 30s, `retry_max_wait` 3m; `0s` turns the new attempts off); a missing endpoint, an invalid duration or certificate, or a negative wait is a configuration error; the private CA comes from the PEM, the file or the environment  
**Level:** K  
**Tests:**
  - `connectors/terraform/internal/provider/provider_test.go::TestTheSchemasAreValid`
  - `connectors/terraform/internal/provider/provider_test.go::TestTheConfigurationFallsBackToTheEnvironmentAndAppliesTheDefaults`
  - `connectors/terraform/internal/provider/provider_test.go::TestAnInvalidConfigurationIsRefused`
  - `connectors/terraform/internal/provider/provider_test.go::TestTheCertificateAuthorityComesFromThePEMTheFileOrTheEnvironment`

---

### UC-IAC-002

**Case:** `taba_queue` creates a queue with only what was declared ([40-terraform.md](40-terraform.md))  
**Then:** The `POST /topics` body leaves out what was not declared (the node default applies); the state is filled from the answer (`id`, `created_at`, `dead_letter_name`, `effective_*`), and the plan right after the `apply` is empty  
**Level:** K  
**Tests:**
  - `connectors/terraform/internal/provider/acceptance_test.go::TestAccQueue`
  - `connectors/terraform/internal/provider/topics_test.go::TestTheQueueBodyCarriesOnlyWhatWasDeclared`
  - `connectors/terraform/internal/provider/topics_test.go::TestCreatingAQueueFillsTheStateFromTheServer`

---

### UC-IAC-003

**Case:** The topic configuration is checked at `plan`, before reaching the node ([40-terraform.md](40-terraform.md))  
**Then:** Name rules (characters, length, no `-dead-letter` suffix), ranges and tags are refused at plan; `idle_timeout` needs `volatile = true`; the `effective_*` are planned from the field they follow, with no false difference; `idle_timeout` not declared is 600 on a volatile queue and `null` on the others  
**Level:** K  
**Tests:**
  - `connectors/terraform/internal/provider/provider_test.go::TestTheTopicNameRulesAreCheckedAtPlan`
  - `connectors/terraform/internal/provider/provider_test.go::TestIdleTimeoutNeedsAVolatileQueue`
  - `connectors/terraform/internal/provider/provider_test.go::TestTheEffectiveValuesArePlannedFromTheFieldTheyFollow`
  - `connectors/terraform/internal/provider/provider_test.go::TestIdleTimeoutNotDeclaredIsTheServerDefaultOnlyOnAVolatileQueue`

---

### UC-IAC-004

**Case:** A change of a mutable field of a queue (`tags`, `ttl`, `max_deliveries`, `max_message_bytes`, `idle_timeout`) is applied in place ([40-terraform.md](40-terraform.md))  
**Then:** The update sends the whole declared state by `PUT /topics/{topic}` (no `recreate`), so a field taken out of the configuration goes back to the node default; a `201` (someone removed the queue between the read and the `apply`) gives a warning that it was created again  
**Level:** K  
**Tests:**
  - `connectors/terraform/internal/provider/acceptance_test.go::TestAccQueue`
  - `connectors/terraform/internal/provider/topics_test.go::TestUpdatingAQueueSendsTheWholeDeclaredStateByPut`
  - `connectors/terraform/internal/provider/topics_test.go::TestUpdatingAQueueSomeoneRemovedWarnsThatItWasCreatedAgain`

---

### UC-IAC-005

**Case:** A change of an immutable field of a queue (`name`, `fifo`, `volatile`) or of the name of a distributor ([40-terraform.md](40-terraform.md))  
**Then:** The plan shows a replacement (`-/+`): the topic is removed (with the protection of `force_destroy`) and created again  
**Level:** K  
**Tests:**
  - `connectors/terraform/internal/provider/acceptance_test.go::TestAccQueue`

---

### UC-IAC-006

**Case:** A queue changed or removed outside Terraform (drift) ([40-terraform.md](40-terraform.md))  
**Then:** The read brings the node state, so the next plan shows the difference to put back; a queue that is gone (`404`) leaves the state and the plan proposes creating it  
**Level:** K  
**Tests:**
  - `connectors/terraform/internal/provider/acceptance_test.go::TestAccQueueDrift`
  - `connectors/terraform/internal/provider/topics_test.go::TestReadingAQueueThatIsGoneRemovesItFromTheState`

---

### UC-IAC-007

**Case:** Import of a topic by name (`terraform import` or the `import {}` block) ([40-terraform.md](40-terraform.md))  
**Then:** The imported state gives an empty plan with the same configuration, and `force_destroy` starts as `false`; importing a distributor as `taba_queue` (or the opposite) or a dead-letter queue is an error, not a replacement  
**Level:** K  
**Tests:**
  - `connectors/terraform/internal/provider/acceptance_test.go::TestAccQueue`
  - `connectors/terraform/internal/provider/acceptance_test.go::TestAccImportWrongType`
  - `connectors/terraform/internal/provider/topics_test.go::TestReadingADistributorOrADeadLetterAsAQueueIsAnError`
  - `connectors/terraform/internal/provider/topics_test.go::TestReadingAQueueKeepsForceDestroyAndAnImportStartsWithFalse`

---

### UC-IAC-008

**Case:** Removing or replacing a queue that still holds messages, with `force_destroy` ([40-terraform.md](40-terraform.md))  
**Then:** Without `force_destroy` (the default) the removal uses `DELETE /topics/{topic}?ifEmpty=true`, and a queue or dead-letter with messages is an error that says how many and the two ways out (empty it, or apply `force_destroy = true` first); with `true`, a plain `DELETE`; a topic already gone counts as removed  
**Level:** K  
**Tests:**
  - `connectors/terraform/internal/provider/acceptance_test.go::TestAccQueueForceDestroy`
  - `connectors/terraform/internal/provider/topics_test.go::TestRemovingAQueueOnlyIfEmptyUnlessForced`
  - `connectors/terraform/internal/provider/topics_test.go::TestAQueueWithMessagesIsNotRemovedAndTheErrorSaysHowToProceed`
  - `connectors/terraform/internal/provider/topics_test.go::TestRemovingATopicThatIsAlreadyGoneSucceeds`

---

### UC-IAC-009

**Case:** Creating a topic that already exists, with `create_or_update` off ([40-terraform.md](40-terraform.md))  
**Then:** The `409 topic.already-exists` is an error that names both ways out: `import`, or `create_or_update = true`  
**Level:** K  
**Tests:**
  - `connectors/terraform/internal/provider/create_or_update_test.go::TestWithoutCreateOrUpdateAnExistingTopicIsAnErrorThatNamesBothWays`
  - `connectors/terraform/internal/provider/topics_test.go::TestAQueueThatAlreadyExistsIsAnErrorThatPointsToImport`

---

### UC-IAC-010

**Case:** A creation whose answer was a `503 cluster.commit-timeout` and whose new attempt gets `409 topic.already-exists` ([40-terraform.md](40-terraform.md))  
**Then:** The provider reads the topic and takes it as its own creation only if it is what was declared (same type and fields); otherwise the `409` is the error  
**Level:** K  
**Tests:**
  - `connectors/terraform/internal/provider/topics_test.go::TestACreationInterruptedByA503IsOursOnlyIfTheTopicIsWhatWasDeclared`

---

### UC-IAC-011

**Case:** `taba_distributor` creates and changes a distributor ([40-terraform.md](40-terraform.md))  
**Then:** The `prefixes` and `tags` change in place, the prefixes kept in the declared order; the plan after each `apply` is empty, and the import gives no difference  
**Level:** K  
**Tests:**
  - `connectors/terraform/internal/provider/acceptance_test.go::TestAccDistributor`
  - `connectors/terraform/internal/provider/topics_test.go::TestADistributorIsCreatedAndUpdatedWithItsPrefixesInOrder`

---

### UC-IAC-012

**Case:** The data sources `taba_topic`, `taba_topics`, `taba_token` and `taba_tokens` read what another configuration manages ([40-terraform.md](40-terraform.md))  
**Then:** `taba_topics` filters by name fragment, type, tags and with or without the dead-letter queues; `taba_tokens` lists by name fragment, oldest first, and never a secret  
**Level:** K  
**Tests:**
  - `connectors/terraform/internal/provider/acceptance_test.go::TestAccDataSources`
  - `connectors/terraform/internal/provider/tokens_test.go::TestTheTokensAreListedOldestFirst`
  - `connectors/terraform/internal/provider/topics_test.go::TestListingTopicsFiltersByTypeTagsAndDeadLetter`

---

### UC-IAC-013

**Case:** `taba_token` creates an access token ([40-terraform.md](40-terraform.md))  
**Then:** The body carries only what was declared (no deadline and no prefixes are left out); the secret (`token`, sensitive) comes only in the creation answer and is kept in the state by the reads; the declared date text is kept while it is the same instant  
**Level:** K  
**Tests:**
  - `connectors/terraform/internal/provider/acceptance_test.go::TestAccToken`
  - `connectors/terraform/internal/provider/tokens_test.go::TestCreatingATokenSendsTheDeclaredTokenAndKeepsTheSecret`
  - `connectors/terraform/internal/provider/tokens_test.go::TestATokenWithoutDeadlineOrPrefixesLeavesThemOut`
  - `connectors/terraform/internal/provider/tokens_test.go::TestReadingATokenKeepsTheSecretAndTheDeclaredDate`

---

### UC-IAC-014

**Case:** Changing or losing a token managed by Terraform ([40-terraform.md](40-terraform.md))  
**Then:** `name` and `expires_at` change in place by `PATCH` (only what changed; `null` removes the deadline) and the secret is kept; other `permissions` or `topic_prefixes` replace the token; a token revoked outside leaves the state and is created again; revoking a token already gone succeeds  
**Level:** K  
**Tests:**
  - `connectors/terraform/internal/provider/acceptance_test.go::TestAccToken`
  - `connectors/terraform/internal/provider/tokens_test.go::TestReadingATokenThatIsGoneRemovesItButAuthenticationOffIsAnError`
  - `connectors/terraform/internal/provider/tokens_test.go::TestUpdatingATokenPatchesOnlyWhatChanged`
  - `connectors/terraform/internal/provider/tokens_test.go::TestRevokingATokenAlreadyGoneSucceeds`

---

### UC-IAC-015

**Case:** The token configuration is checked at `plan` ([40-terraform.md](40-terraform.md))  
**Then:** An `expires_at` in the past (including a token that expired) and `admin` with `topic_prefixes` are refused at plan, before anything changes; the same instant written another way (`…00Z` and `…00.000Z`) is not a change  
**Level:** K  
**Tests:**
  - `connectors/terraform/internal/provider/acceptance_test.go::TestAccTokenPastDeadlineIsRefusedAtPlan`
  - `connectors/terraform/internal/provider/tokens_test.go::TestTheTokenConfigurationIsCheckedAtPlan`
  - `connectors/terraform/internal/provider/tokens_test.go::TestTheSameInstantWrittenAnotherWayIsNotAChange`

---

### UC-IAC-016

**Case:** Tokens on a node with authentication off, or with a provider token that cannot administer tokens ([40-terraform.md](40-terraform.md))  
**Then:** `404 route.not-found`, `401` and `403 auth.forbidden` become errors with a hint (turn authentication on, use the root token); a read with authentication off is an error and does not take the token out of the state  
**Level:** K  
**Tests:**
  - `connectors/terraform/internal/provider/tokens_test.go::TestTokensWithAuthenticationOffOrAWeakTokenGiveAHint`
  - `connectors/terraform/internal/provider/tokens_test.go::TestReadingATokenThatIsGoneRemovesItButAuthenticationOffIsAnError`

---

### UC-IAC-017

**Case:** The creation of a token gets `503 cluster.quorum-unavailable` (the owner of the definition may have created it and the answer was lost) ([40-terraform.md](40-terraform.md))  
**Then:** The provider lists the tokens with the name before the `POST`; after the `503` it revokes the one equal token (name, permissions, prefixes) that was not on that list and tries again, within `retry_max_wait` (the `Retry-After` of the node, otherwise 1, 2, 4… s); two or more candidates: error with the ids, nothing revoked; the budget spent: error after revoking (PRB-107)  
**Level:** K  
**Tests:**
  - `connectors/terraform/internal/provider/tokens_test.go::TestALostCreationAnswerRevokesTheOrphanAndCreatesAgain`
  - `connectors/terraform/internal/provider/tokens_test.go::TestALostCreationAnswerWithTwoCandidatesRevokesNothing`
  - `connectors/terraform/internal/provider/tokens_test.go::TestLostCreationAnswersAreRepeatedWithinRetryMaxWaitAndStopAfterRevoking`
  - `connectors/terraform/internal/provider/tokens_test.go::TestALostCreationAnswerThenTheNodeIsBackCreatesTheToken`

---

### UC-IAC-018

**Case:** `create_or_update` is set on the provider (attribute or `TABA_CREATE_OR_UPDATE`) and on each resource ([40-terraform.md](40-terraform.md))  
**Then:** The resource value wins over the provider one, which wins over the environment; off by default; another text in the variable is a configuration error  
**Level:** K  
**Tests:**
  - `connectors/terraform/internal/provider/create_or_update_test.go::TestCreateOrUpdateComesFromTheProviderOrTheEnvironmentAndTheResourceWins`

---

### UC-IAC-019

**Case:** With `create_or_update`, a queue or distributor is created or taken over by `PUT /topics/{topic}?recreate=if-empty` ([40-terraform.md](40-terraform.md))  
**Then:** Missing: created with no warning. Existing: brought to the declared state (what was not declared goes back to the node default) with a "Took over" warning. A `503` says nothing was changed; a `409 cluster.conflict` is repeated  
**Level:** K  
**Tests:**
  - `connectors/terraform/internal/provider/acceptance_test.go::TestAccCreateOrUpdateTopics`
  - `connectors/terraform/internal/provider/create_or_update_test.go::TestWithCreateOrUpdateAnExistingQueueIsTakenOverWithAPut`
  - `connectors/terraform/internal/provider/create_or_update_test.go::TestWithCreateOrUpdateAMissingQueueIsCreatedWithoutAWarning`
  - `connectors/terraform/internal/provider/create_or_update_test.go::TestWithCreateOrUpdateAPutRefusedForAMissingCountSaysNothingChanged`
  - `connectors/terraform/internal/provider/create_or_update_test.go::TestWithCreateOrUpdateAConflictIsRepeated`
  - `connectors/terraform/internal/provider/create_or_update_test.go::TestWithCreateOrUpdateAnExistingDistributorIsTakenOverWithAPut`

---

### UC-IAC-020

**Case:** With `create_or_update`, the existing topic has another type, `fifo` or `volatile` ([40-terraform.md](40-terraform.md))  
**Then:** Empty (queue and dead-letter): recreated as declared, with a "Recreated" warning. With messages: `409 topic.not-empty` becomes an error with the counts and the hint of `import` + `force_destroy`, and the topic is not touched (adoption never uses `recreate=always`)  
**Level:** K  
**Tests:**
  - `connectors/terraform/internal/provider/acceptance_test.go::TestAccCreateOrUpdateTopics`
  - `connectors/terraform/internal/provider/create_or_update_test.go::TestWithCreateOrUpdateAnEmptyTopicOfAnotherKindIsRecreatedWithAWarning`
  - `connectors/terraform/internal/provider/create_or_update_test.go::TestWithCreateOrUpdateATopicOfAnotherKindWithMessagesIsNotTouched`

---

### UC-IAC-021

**Case:** With `create_or_update`, a token is created or taken over by its exact name ([40-terraform.md](40-terraform.md))  
**Then:** No token with exactly that name: created. One with the same permissions and prefixes: taken over, its deadline patched only when it is another instant, `token` null and a warning that the secret cannot be recovered (`-replace`). A token that disappears before the `PATCH`: error asking for a new `apply`  
**Level:** K  
**Tests:**
  - `connectors/terraform/internal/provider/acceptance_test.go::TestAccCreateOrUpdateToken`
  - `connectors/terraform/internal/provider/create_or_update_test.go::TestWithCreateOrUpdateATokenWithoutTheExactNameIsCreated`
  - `connectors/terraform/internal/provider/create_or_update_test.go::TestWithCreateOrUpdateTheOnlyTokenWithTheNameIsTakenOverWithoutTheSecret`
  - `connectors/terraform/internal/provider/create_or_update_test.go::TestATokenTakenOverGetsTheDeclaredDeadline`
  - `connectors/terraform/internal/provider/create_or_update_test.go::TestATokenThatDisappearsWhileTakenOverIsAnError`

---

### UC-IAC-022

**Case:** With `create_or_update`, the token name is ambiguous ([40-terraform.md](40-terraform.md))  
**Then:** Several tokens with the name, or one with other permissions or prefixes: error listing the ids (and both versions), nothing changed (PRB-106 is the race of two `apply`)  
**Level:** K  
**Tests:**
  - `connectors/terraform/internal/provider/create_or_update_test.go::TestSeveralTokensWithTheNameAreNotTakenOver`
  - `connectors/terraform/internal/provider/create_or_update_test.go::TestATokenWithOtherPermissionsOrPrefixesIsNotTakenOver`

---

### UC-IAC-023

**Case:** An error answer of the node with `details` ([40-terraform.md](40-terraform.md))  
**Then:** Each detail becomes a `- field: message` line of the diagnostic  
**Level:** K  
**Tests:**
  - `connectors/terraform/internal/provider/topics_test.go::TestTheErrorDetailsAreShownAsLines`

---

### UC-IAC-024

**Case:** Every resource and data source of the Terraform provider has a Pulumi token and is in the schema ([41-pulumi.md](41-pulumi.md#resources-and-functions))
**Then:** A resource or data source that only the Terraform provider gained fails the test as missing from the Pulumi schema
**Level:** K
**Tests:**
  - `connectors/pulumi/provider/resources_test.go::TestEveryTerraformResourceAndDataSourceIsMapped`

---

### UC-IAC-027

**Case:** Nothing has automatic names in Pulumi ([41-pulumi.md](41-pulumi.md#no-automatic-names), D222)
**Then:** `name` is required in `Queue`, `Distributor` and `Token` and no resource declares autonaming, so `createOrUpdate` finds what exists by its exact name
**Level:** K
**Tests:**
  - `connectors/pulumi/provider/resources_test.go::TestNoResourceHasAutonaming`

---

### UC-IAC-028

**Case:** What the Terraform provider marks as sensitive is a Pulumi secret ([41-pulumi.md](41-pulumi.md#resources-and-functions))
**Then:** The secret of a token and the token of the provider configuration are `secret` in the schema (`caCertPem` is a public certificate and is not)
**Level:** K
**Tests:**
  - `connectors/pulumi/provider/resources_test.go::TestSensitiveFieldsAreSecrets`

---

### UC-IAC-029

**Case:** The order of a replacement in Pulumi ([41-pulumi.md](41-pulumi.md#replacement-and-rotation))
**Then:** A queue and a distributor are replaced by deleting first (the name is the id; creating first would fail with `topic.already-exists`); a token is created first
**Level:** K
**Tests:**
  - `connectors/pulumi/provider/resources_test.go::TestReplacementOrder`

---

### UC-IAC-035

**Case:** The Terraform docs are adapted to Pulumi before the examples are converted ([41-pulumi.md](41-pulumi.md#replacement-and-rotation), KI-038)
**Then:** The `lifecycle` block of the token example and the sentence about `terraform apply -replace` are rewritten with the docs checked out with LF or with CRLF (a Windows clone with `core.autocrlf`), so the converter keeps the example of `Token`
**Level:** K
**Tests:**
  - `connectors/pulumi/provider/resources_test.go::TestDocsEditsRemoveTheLifecycleBlockWithAnyLineEnd`

---

### UC-IAC-036

**Case:** The `taba_stream` resource of the Terraform provider (and of Pulumi, `taba.Stream`) ([40-terraform.md](40-terraform.md))  
**Then:** creates the stream with its `partitions`, `ttl`, `max_bytes`, `max_message_bytes` and tags and updates it with `PUT /topics/{topic}`; the plan refuses fewer partitions (they only grow); reading a topic of another type is an error; `force_destroy = false` deletes with `ifEmpty=true`, so a stream that still has records is kept (`409 topic.not-empty`)  
**Level:** K  
**Tests:**
  - `connectors/terraform/internal/provider/stream_test.go::TestAStreamIsCreatedWithItsPartitionsAndUpdatedByPut`
  - `connectors/terraform/internal/provider/stream_test.go::TestTheStreamPartitionsOnlyGrowInThePlan`
  - `connectors/terraform/internal/provider/stream_test.go::TestReadingAQueueAsAStreamIsAnErrorAndAStreamWithRecordsIsKept`
  - `connectors/terraform/internal/provider/acceptance_test.go::TestAccStream`

---

## LOG: Streams: partitioned log, offsets and consumer groups

### UC-LOG-001

**Case:** A stream batch is Kafka's RecordBatch v2 byte for byte (CRC-32C, zigzag varints, null key and value, headers, idempotent producer); the primary writes the base offset and the leader epoch into the header without computing the CRC again, and consecutive batches get consecutive offsets ([53-streams.md](53-streams.md#storage))  
**Level:** U  
**Tests:**
  - `src/storage/log/tests.rs::an_encoded_batch_decodes_back_with_its_records_headers_and_producer`
  - `src/storage/log/tests.rs::the_bytes_match_a_record_batch_v2_written_by_kafka`
  - `src/storage/log/tests.rs::appended_batches_get_consecutive_offsets_and_the_epoch_without_a_new_crc`

### UC-LOG-002

**Case:** A batch that is truncated, has extra bytes, a wrong magic or CRC, a record count that does not match, a compression codec Kafka does not have or the transactional or control flag (D295) is refused with the reason; the decoder never panics on any input (fuzz target `stream_batch`)  
**Level:** U  
**Tests:**
  - `src/storage/log/tests.rs::malformed_batches_are_refused_with_the_reason`
  - `src/storage/log/tests.rs::compressed_and_transactional_batches_are_refused`
  - `src/storage/log/tests.rs::a_record_count_that_does_not_match_the_records_is_refused`
  - `src/storage/log/tests.rs::the_decoder_never_panics_on_arbitrary_bytes`
  - `src/engine/log/tests.rs::a_compressed_batch_is_stored_written_out_and_an_unknown_codec_is_refused`

### UC-LOG-003

**Case:** A read by offset returns whole batches as they are on disk, starting at the batch that holds the offset, up to the byte limit (at least one batch) and never a batch at or after the confirmed end; the end itself is an empty read and an offset outside the log is out of range  
**Level:** U  
**Tests:**
  - `src/storage/log/tests.rs::appended_batches_get_consecutive_offsets_and_the_epoch_without_a_new_crc`
  - `src/storage/log/tests.rs::a_read_returns_whole_batches_up_to_max_bytes_and_never_past_the_confirmed_end`

### UC-LOG-004

**Case:** The active segment rolls by size (`stream.segment.max-bytes`) and by age (`stream.segment.max-age`); each segment has its `.index` and `.timeindex`, and after a restart a closed segment is read through its index, loaded on the first read  
**Level:** U  
**Tests:**
  - `src/storage/log/tests.rs::segments_roll_by_size_and_a_closed_segment_is_read_through_its_index_after_a_restart`
  - `src/storage/log/tests.rs::a_segment_rolls_by_age`

### UC-LOG-005

**Case:** The offset for an instant is the first record whose timestamp is at or after it, found through the time index; after every record there is none  
**Level:** U  
**Tests:**
  - `src/storage/log/tests.rs::the_offset_for_a_time_is_the_first_record_at_or_after_it`

### UC-LOG-006

**Case:** When the log opens, the batches after the recovery point (`partition.meta`) have their CRC checked: an incomplete or bad batch there is cut and the log goes on from it; a bad batch before the recovery point is corruption and the open fails  
**Level:** U  
**Tests:**
  - `src/storage/log/tests.rs::an_incomplete_batch_at_the_end_is_cut_when_the_log_opens`
  - `src/storage/log/tests.rs::a_bad_batch_after_the_recovery_point_cuts_the_log_and_before_it_fails_the_open`

### UC-LOG-007

**Case:** Retention removes whole closed segments, oldest first, by age (`ttl`) and by size (`maxBytes`, keeping at least that much); the active segment always stays and an offset before the new start is out of range  
**Level:** U  
**Tests:**
  - `src/storage/log/tests.rs::retention_removes_closed_segments_by_age_and_by_size_never_the_active_one`
  - `src/engine/log/tests.rs::removing_the_topic_deletes_its_partition_folders`

### UC-LOG-008

**Case:** The epoch history in `partition.meta` says where an epoch ends (the start of the next one, or the log end); a truncation cuts back to a batch boundary (the batch that holds the offset goes whole), forgets the epochs after it and survives a restart  
**Level:** U  
**Tests:**
  - `src/storage/log/tests.rs::the_epoch_history_says_where_an_epoch_ends_and_a_truncation_cuts_back_to_a_batch`

### UC-LOG-009

**Case:** A replica appends the bytes fetched from the primary only where its own log ends, with the offsets and epochs the primary gave; a gap or a bad CRC writes nothing  
**Level:** U  
**Tests:**
  - `src/storage/log/tests.rs::a_replica_appends_the_primary_bytes_only_where_its_log_ends`

### UC-LOG-010

**Case:** A record's `id` is not stored: it is a GUID v7 built from the timestamp (the instant), the partition (`rand_a`) and the offset (`rand_b`), the same every time, and the partition and offset come back from it  
**Level:** U  
**Tests:**
  - `src/storage/log/tests.rs::a_record_id_is_a_guid_v7_that_carries_its_time_partition_and_offset`

### UC-LOG-011

**Case:** The partition of a record is the one the request names, else `murmur2` of its key as the Java Kafka client computes it, else the next one in turn  
**Level:** U  
**Tests:**
  - `src/engine/log/tests.rs::murmur2_matches_the_kafka_java_client`
  - `src/engine/log/tests.rs::the_partition_is_the_explicit_one_the_key_s_or_the_next_in_turn`

### UC-LOG-012

**Case:** A publication on a stream gets consecutive offsets, and a read returns the records with their key, headers and media type (a type other than JSON travels in the reserved header `taba.content-type`)  
**Level:** U  
**Tests:**
  - `src/engine/log/tests.rs::a_publication_gets_offsets_and_a_read_returns_the_records_with_their_headers`
  - `src/engine/log/tests.rs::a_content_type_other_than_json_travels_in_a_reserved_header`

### UC-LOG-013

**Case:** A read from an offset outside the log is `416 stream.offset-out-of-range` with the partition's limits, and a read at the end waits (long polling) for the next confirmed record  
**Level:** U  
**Tests:**
  - `src/engine/log/tests.rs::an_offset_outside_the_log_is_out_of_range_with_its_limits`
  - `src/engine/log/tests.rs::a_read_at_the_end_waits_for_the_next_record`

### UC-LOG-014

**Case:** An idempotent producer's batch sent again is written once and answered with the same offsets; a batch that skips a sequence is `409 stream.out-of-order-sequence`  
**Level:** U  
**Tests:**
  - `src/engine/log/tests.rs::an_idempotent_producer_writes_a_repeated_batch_once_and_refuses_a_gap`

### UC-LOG-015

**Case:** With `acks=none` the publication is answered without offsets  
**Level:** U  
**Tests:**
  - `src/engine/log/tests.rs::acks_none_answers_without_offsets`

### UC-LOG-016

**Case:** A stream is created through `POST /topics` with its partitions, which only grow; `partitions` is refused on a queue  
**Level:** I  
**Tests:**
  - `tests/stream_topic.rs::a_stream_is_created_with_its_partitions_which_only_grow`

### UC-LOG-017

**Case:** One record is published with `POST /topics/{topic}/messages` (`201` with `id`, `partition` and `offset`) and read again by partition and offset, as often as wanted; queue parameters that make no sense on a stream are refused  
**Level:** I  
**Tests:**
  - `tests/stream_topic.rs::a_record_is_published_and_read_back_by_partition_and_offset`

### UC-LOG-018

**Case:** The records of one `groupId` always land on the same partition, and a stream with several partitions is read with `partition`  
**Level:** I  
**Tests:**
  - `tests/stream_topic.rs::the_same_group_id_always_lands_on_the_same_partition`

### UC-LOG-019

**Case:** `acks=none` answers `202`, `acks=leader` `201`, and an unknown `acks` is `400`  
**Level:** I  
**Tests:**
  - `tests/stream_topic.rs::acks_none_answers_202_and_an_unknown_acks_is_refused`

### UC-LOG-020

**Case:** `POST /topics/{topic}/messages/batch` on a stream publishes the items of each partition in one batch, with a result per item  
**Level:** I  
**Tests:**
  - `tests/stream_topic.rs::a_batch_of_items_is_published_with_one_result_per_item`

### UC-LOG-021

**Case:** RecordBatch v2 bytes (`application/vnd.taba.batch`) are published and read back as they are; bytes that are not a batch are refused whole  
**Level:** I  
**Tests:**
  - `tests/stream_topic.rs::record_batch_bytes_are_published_and_read_as_they_are`

### UC-LOG-022

**Case:** A consumer group reads with a lease, continues from its cursor, and its ack moves the committed offset past that record and the ones before it; a member that left loses its lease and its old receipt is `409`  
**Level:** I  
**Tests:**
  - `tests/stream_topic.rs::a_consumer_group_reads_and_its_ack_moves_the_committed_offset`

### UC-LOG-023

**Case:** `PUT /topics/{topic}/offsets` moves a group to an offset per partition or to `earliest`, and its members read from there  
**Level:** I  
**Tests:**
  - `tests/stream_topic.rs::a_group_is_moved_to_earliest_or_to_an_offset`

### UC-LOG-024

**Case:** A distributor with a stream as an exact target puts one record in it, next to the copies in its queues, in a single publication and in a batch (in order); a batch also reaches the exact targets of a distributor that has one queue by prefix  
**Level:** I  
**Tests:**
  - `tests/stream_topic.rs::a_distributor_puts_a_copy_in_a_stream_target`
  - `tests/stream_topic.rs::a_batch_on_a_distributor_puts_its_copies_in_a_stream_target_in_order`
  - `tests/stream_topic.rs::a_batch_on_a_distributor_reaches_the_targets_besides_its_only_prefix_queue`

### UC-LOG-025

**Case:** An idempotent producer from `POST /topics/{topic}/producers` sends a batch twice and the second is a `200` duplicate with the same offsets  
**Level:** I  
**Tests:**
  - `tests/stream_topic.rs::an_idempotent_producer_s_repeated_batch_is_a_duplicate`

### UC-LOG-026

**Case:** A read outside the log is `416` with `stream.offset-out-of-range`, and the stream routes answer `409` on a queue  
**Level:** I  
**Tests:**
  - `tests/stream_topic.rs::an_offset_outside_the_log_is_416_with_its_limits`

### UC-LOG-027

**Case:** A stream call between nodes that cannot be read is refused, and a long-polling read waits longer than a plain call  
**Level:** U  
**Tests:**
  - `src/cluster/streams/tests.rs::a_stream_call_that_cannot_be_read_is_refused`
  - `src/cluster/streams/tests.rs::a_long_polling_read_waits_longer_than_a_plain_call`

### UC-LOG-028

**Case:** A publication on any node reaches the partition's primary and every replica copies it by fetch; any node reads every partition  
**Level:** C  
**Tests:**
  - `tests/stream_cluster.rs::a_publication_on_any_node_reaches_the_primary_and_every_replica`

### UC-LOG-029

**Case:** A quorum publication is answered only when `write.quorum` owners have the record, and the primary's confirmed end covers every answered record  
**Level:** C  
**Tests:**
  - `tests/stream_cluster.rs::a_quorum_publication_answers_only_when_the_quorum_has_the_record`

### UC-LOG-030

**Case:** A stream is created only when every node runs a version that knows the type (`409 cluster.conflict` with `Retry-After`); a queue is not held back  
**Level:** C  
**Tests:**
  - `tests/stream_cluster.rs::a_stream_waits_until_every_node_runs_the_version_that_knows_it`

### UC-LOG-031

**Case:** The members of a consumer group asking through different nodes divide the partitions among themselves  
**Level:** C  
**Tests:**
  - `tests/stream_cluster.rs::a_consumer_group_on_any_node_shares_the_partitions`

### UC-LOG-032

**Case:** A node that joins copies a partition from the node furthest ahead before leading it, and writes after what it copied  
**Level:** C  
**Tests:**
  - `tests/stream_cluster.rs::a_node_that_joins_copies_a_partition_before_leading_it`

### UC-LOG-033

**Case:** A drained primary waits for its replicas and leaves; every partition reads whole from the nodes that stay  
**Level:** C  
**Tests:**
  - `tests/stream_cluster.rs::a_drained_primary_hands_its_partitions_to_the_replicas`

### UC-LOG-034

**Case:** When a primary is excluded, a replica takes over with every confirmed record and writing goes on  
**Level:** U, C  
**Tests:**
  - `tests/stream_cluster.rs::when_a_primary_is_excluded_a_replica_takes_over_with_every_confirmed_record`
  - `src/cluster/streams/tests.rs::a_node_that_was_just_excluded_tells_its_clients_to_try_again`

### UC-LOG-035

**Case:** A node started on the same disk finds its partitions where they were and goes on after them; a node that does not lead a partition serves a new primary's catch-up read  
**Level:** U  
**Tests:**
  - `src/engine/log/tests.rs::a_node_started_on_the_same_disk_finds_its_partitions_where_they_were`
  - `src/engine/log/tests.rs::a_catch_up_read_is_served_by_a_node_that_does_not_lead`

### UC-LOG-036

**Case:** The metrics show, on the primary, each partition's end and confirmed end and each consumer group's lag  
**Level:** I  
**Tests:**
  - `tests/stream_topic.rs::the_metrics_show_the_partition_ends_and_each_group_s_lag`

### UC-LOG-037

**Case:** `DELETE /topics/{topic}?ifEmpty=true` of a stream, or `PUT ?recreate=if-empty` with another immutable field, also while the quorum has not confirmed its records (as right after the primary restarts)  
**Then:** a stream that still retains records (the log of any partition holds one, confirmed or not) is `409 topic.not-empty` and stays; an empty one is deleted or recreated  
**Level:** I, C  
**Tests:**
  - `tests/stream_topic.rs::delete_if_empty_keeps_a_stream_that_retains_records`
  - `tests/stream_topic.rs::put_with_recreate_if_empty_keeps_a_stream_that_retains_records`
  - `tests/stream_cluster.rs::delete_if_empty_keeps_a_stream_whose_records_the_quorum_has_not_confirmed`

### UC-LOG-038

**Case:** A compaction pass over a partition with several records of the same keys
**Then:** only the newest record of each key stays, offsets and batches keep their places, a pass stops at the confirmed end and a log with many keys is compacted in several passes
**Level:** U
**Tests:**
  - `src/storage/log/tests.rs::compaction_keeps_the_newest_record_of_each_key_without_moving_offsets`
  - `src/storage/log/tests.rs::compaction_waits_for_the_confirmed_end_and_takes_several_passes_with_few_keys`

### UC-LOG-039

**Case:** A tombstone in a compacted partition
**Then:** it removes the older records of its key and goes itself in a later pass, after the tombstone retention
**Level:** U
**Tests:**
  - `src/storage/log/tests.rs::a_tombstone_removes_its_key_and_goes_later_itself`

### UC-LOG-040

**Case:** The name of a stream segment in the bucket
**Then:** it says the first and last offsets, the newest timestamp and the epoch, under the topic, its id and the partition
**Level:** U
**Tests:**
  - `src/storage/backup/keys/tests.rs::a_stream_segment_name_says_what_it_covers`

### UC-LOG-041

**Case:** A planned stop of a cluster with streams and a consumer group, and a start on empty disks
**Then:** the records and the group's committed offset come back from the bucket, and the partitions take new records after them
**Level:** C
**Tests:**
  - `tests/backup.rs::a_planned_stop_sends_the_streams_and_the_next_start_restores_them`

### UC-LOG-042

**Case:** A tiered stream whose old segments left the disk
**Then:** its records are read from the bucket; with S3 down that read is `503 stream.remote-unavailable` while the records on disk are read
**Level:** I
**Tests:**
  - `tests/backup.rs::a_tiered_stream_reads_from_the_bucket_what_left_the_disk`

### UC-LOG-043

**Case:** A stream with `maxBytes` saved in the bucket, then deleted
**Then:** the old objects leave the bucket and the newest stays; deleting the topic removes them all
**Level:** I
**Tests:**
  - `tests/backup.rs::the_bucket_applies_the_stream_s_retention_and_keeps_the_newest_object`

### UC-LOG-044

**Case:** A full disk on a cluster with streams already in the bucket
**Then:** every node drops its old segments and the records are still read
**Level:** C
**Tests:**
  - `tests/backup.rs::a_full_disk_drops_the_stream_segments_the_bucket_has`

### UC-LOG-045

**Case:** The groups' offsets on a replica and after a restore
**Then:** a group the primary reports is not forgotten, a restored one counts as moved now, and an old copy does not undo a reset
**Level:** U
**Tests:**
  - `src/engine/log/tests.rs::a_replica_keeps_the_groups_its_primary_reports_and_a_restore_counts_them_as_moved`

### UC-LOG-046

**Case:** A compacted stream written with keys and a tombstone
**Then:** a record without a key is refused, compaction leaves the newest of each key at its offset, and a consumer group reads past what went
**Level:** I
**Tests:**
  - `tests/stream_topic.rs::a_compacted_stream_keeps_the_last_record_of_each_key`

### UC-LOG-047

**Case:** `cleanupPolicy`, `localTtl` and `localMaxBytes` at the creation and change of a stream
**Then:** invalid combinations, tiered storage without the backup and a change of the policy are refused
**Level:** I
**Tests:**
  - `src/engine/topics/tests.rs::the_fields_of_a_compacted_and_of_a_tiered_stream_are_checked_together`
  - `tests/stream_topic.rs::the_cleanup_policy_and_the_tiered_fields_are_checked`

### UC-LOG-048

**Case:** A disk above `backup.disk.evict-above` that falls back to the target after some stream segments leave
**Then:** the eviction stops there, the other segments stay on disk and every record is read
**Level:** I
**Tests:**
  - `tests/backup.rs::the_eviction_of_stream_segments_stops_at_the_target`

### UC-LOG-049

**Case:** A batch compressed with gzip, snappy (xerial framing or one raw block), lz4 or zstd is checked by its CRC and stored as the same batch with its records written out (attributes without a codec, new length and CRC, the same offsets and producer); records that do not decompress are refused, and a batch that inflates past the limit stops at the limit (D349, [53-streams.md](53-streams.md#storage))  
**Level:** U  
**Tests:**
  - `src/storage/log/tests.rs::a_compressed_batch_becomes_the_same_batch_with_its_records_written_out`
  - `src/storage/log/tests.rs::a_compressed_batch_that_does_not_decompress_or_inflates_past_the_limit_is_refused`
  - `src/engine/log/tests.rs::a_compressed_batch_is_stored_written_out_and_an_unknown_codec_is_refused`

### UC-LOG-050

**Case:** The committed offset of a group is answered with the quorum and survives the loss of the primary of its partition, forward and also when a reset moved it back (D380) ([53-streams.md](53-streams.md#consumer-groups))  
**Level:** C  
**Tests:**
  - `tests/stream_cluster.rs::a_groups_offset_is_answered_with_the_quorum_and_survives_its_primary_in_both_directions`

### UC-LOG-051

**Case:** Each move of a group has a version (epoch, sequence): a new primary keeps the latest one it finds, a copy follows its primary even backwards, and the offsets file of an earlier version is read (D380) ([53-streams.md](53-streams.md#consumer-groups))  
**Level:** U  
**Tests:**
  - `src/engine/log/tests.rs::a_new_primary_keeps_the_latest_move_of_each_group_and_a_copy_follows_its_primary`
  - `src/engine/log/tests.rs::the_offsets_file_reads_back_with_its_versions_and_without_them`

### UC-LOG-052

**Case:** A replica that has records of an epoch the primary never had cuts them and catches up ([53-streams.md](53-streams.md))  
**Level:** U  
**Tests:**
  - `src/engine/log/tests.rs::a_replica_with_an_epoch_the_primary_never_had_cuts_it_and_catches_up`

### UC-LOG-053

**Case:** An open transaction holds the stable end of the partition until its marker is confirmed; an aborted one is left out of the committed reads and listed for the Kafka clients ([55-transactions.md](55-transactions.md#in-a-stream))  
**Level:** U  
**Tests:**
  - `src/storage/log/tests.rs::an_open_transaction_holds_the_stable_end_until_its_marker_is_confirmed`
  - `src/storage/log/tests.rs::an_aborted_transaction_is_left_out_and_listed`

### UC-LOG-054

**Case:** The producers and the transactions of a partition are what its log says: they come back when it opens again, from the last snapshot, and a cut of the log takes back the end of a transaction ([55-transactions.md](55-transactions.md#in-a-stream))  
**Level:** U  
**Tests:**
  - `src/storage/log/tests.rs::the_producers_and_the_transactions_come_back_when_the_log_opens_again`
  - `src/storage/log/tests.rs::a_cut_takes_back_the_end_of_a_transaction`

### UC-LOG-055

**Case:** Compaction drops the records of an aborted transaction and keeps the markers ([53-streams.md](53-streams.md#compaction))  
**Level:** U  
**Tests:**
  - `src/storage/log/tests.rs::compaction_drops_what_was_aborted_and_keeps_the_markers`

### UC-LOG-056

**Case:** The batch a native transaction already wrote is found again in the log, even after its producer left the memory, so applying it twice writes it once ([55-transactions.md](55-transactions.md#how-it-works))  
**Level:** U  
**Tests:**
  - `src/storage/log/tests.rs::the_batch_of_a_one_batch_producer_is_found_in_the_log`
  - `src/engine/log/tests.rs::the_producers_of_the_transactions_of_one_millisecond_do_not_repeat`

## TRX: Transactions

### UC-TRX-001

**Case:** What a coordinator remembers is what its log says after a restart ([55-transactions.md](55-transactions.md#how-it-works))  
**Level:** U  
**Tests:**
  - `src/engine/txn/tests.rs::the_state_is_what_the_log_says_after_a_restart`

### UC-TRX-002

**Case:** The generation of a consumer group only goes up: a member that left and came back is in a later one, in the groups Taba divides and in the ones led by a member (D381) ([55-transactions.md](55-transactions.md))  
**Level:** U  
**Tests:**
  - `src/engine/txn/tests.rs::a_member_that_left_and_came_back_is_in_a_later_generation`
  - `src/engine/txn/tests.rs::a_group_led_by_a_member_has_increasing_generations_too`

### UC-TRX-003

**Case:** The generations go on from where they were when their coordinator is lost (D381) ([55-transactions.md](55-transactions.md))  
**Level:** C  
**Tests:**
  - `tests/transactions_cluster.rs::the_generations_go_on_from_where_they_were_when_their_coordinator_is_lost`

### UC-TRX-004

**Case:** A transaction consumes from a queue and publishes to a queue, a FIFO queue, a distributor and a stream; repeated with the same id it answers the same and nothing is published twice; with another content it is `409 transaction.id-conflict` ([55-transactions.md](55-transactions.md))  
**Level:** I  
**Tests:**
  - `tests/transactions.rs::a_transaction_consumes_from_a_queue_and_publishes_to_every_kind_of_topic_once`

### UC-TRX-005

**Case:** An item that is not valid refuses the whole transaction, with its place in `details`, and nothing happens ([55-transactions.md](55-transactions.md))  
**Level:** I  
**Tests:**
  - `tests/transactions.rs::an_item_that_is_refused_refuses_the_whole_transaction`

### UC-TRX-006

**Case:** A message that is no longer the consumer's aborts the transaction (`409 transaction.aborted`): nothing is published and the other messages go on with their receipts ([55-transactions.md](55-transactions.md))  
**Level:** I  
**Tests:**
  - `tests/transactions.rs::a_message_that_is_no_longer_the_consumers_aborts_and_the_others_go_back`

### UC-TRX-007

**Case:** `release` gives the message back, ready at once, and `deadLetter` moves it to the dead-letter of the queue, with the rest of the transaction ([55-transactions.md](55-transactions.md))  
**Level:** I  
**Tests:**
  - `tests/transactions.rs::a_message_can_be_given_back_or_sent_to_the_dead_letter`

### UC-TRX-008

**Case:** A held message whose deadline passed is delivered to nobody until the outcome of its transaction is known (D374, D378) ([55-transactions.md](55-transactions.md))  
**Level:** I  
**Tests:**
  - `tests/transactions.rs::a_held_message_is_nobodys_until_its_transaction_is_known`

### UC-TRX-009

**Case:** After `transactions.retention` a transaction is forgotten and its id is refused (`400 transaction.expired`), not executed again ([55-transactions.md](55-transactions.md))  
**Level:** I  
**Tests:**
  - `tests/transactions.rs::a_transaction_is_forgotten_after_its_retention`

### UC-TRX-010

**Case:** The permissions and prefixes of the token are checked on every topic of the transaction, and only the token that sent it, or an `admin` one, sees its outcome ([55-transactions.md](55-transactions.md))  
**Level:** I  
**Tests:**
  - `tests/transactions.rs::the_permissions_are_the_ones_of_each_topic_and_only_the_sender_sees_the_outcome`

### UC-TRX-011

**Case:** A transaction sent to any node, and its outcome asked of any other, are the same ([55-transactions.md](55-transactions.md))  
**Level:** C  
**Tests:**
  - `tests/transactions_cluster.rs::a_transaction_is_the_same_from_every_node`

### UC-TRX-012

**Case:** A transaction decided by a coordinator that went down before applying it is applied by the next one ([55-transactions.md](55-transactions.md))  
**Level:** C  
**Tests:**
  - `tests/transactions_cluster.rs::a_decided_transaction_is_applied_by_the_next_coordinator`
  - `tests/transactions_cluster.rs::an_ack_that_reached_one_copy_before_its_coordinator_was_lost_does_not_hold_the_message_forever`

### UC-TRX-013

**Case:** A transaction whose coordinator was lost before deciding did not commit: its messages go back, and the same call can be sent again ([55-transactions.md](55-transactions.md))  
**Level:** C  
**Tests:**
  - `tests/transactions_cluster.rs::a_transaction_whose_coordinator_was_lost_before_deciding_can_be_sent_again`

### UC-TRX-014

**Case:** A process that restarts with its disk joins the cluster while the transactions are in use, and takes part in them ([55-transactions.md](55-transactions.md))  
**Level:** C  
**Tests:**
  - `tests/transactions_cluster.rs::a_process_that_restarts_with_its_disk_joins_while_the_transactions_are_in_use`

### UC-TRX-015

**Case:** A transaction that stays open between calls (Kafka) shows in every partition or in none ([55-transactions.md](55-transactions.md))  
**Level:** U  
**Tests:**
  - `src/engine/txn/open_tests.rs::a_transaction_shows_in_every_partition_or_in_none`

### UC-TRX-016

**Case:** A transactional batch in a partition that was not added to the open transaction is refused ([55-transactions.md](55-transactions.md))  
**Level:** U  
**Tests:**
  - `src/engine/txn/open_tests.rs::a_batch_outside_the_open_transaction_is_refused`

### UC-TRX-017

**Case:** Whoever starts again with the same `transactional.id` fences the last instance and aborts what it had open ([55-transactions.md](55-transactions.md))  
**Level:** U  
**Tests:**
  - `src/engine/txn/open_tests.rs::whoever_starts_again_fences_the_last_instance_and_aborts_what_it_had_open`

### UC-TRX-018

**Case:** A transaction open for longer than its timeout is aborted and its producer fenced ([55-transactions.md](55-transactions.md))  
**Level:** U  
**Tests:**
  - `src/engine/txn/open_tests.rs::a_transaction_open_for_longer_than_its_timeout_is_aborted`

### UC-TRX-019

**Case:** The offsets sent in a transaction move with its commit, and are pending until then for whoever reads them ([55-transactions.md](55-transactions.md))  
**Level:** U  
**Tests:**
  - `src/engine/txn/open_tests.rs::the_offsets_move_with_the_commit_and_are_pending_until_then`

### UC-TRX-020

**Case:** A transaction of a producer decided by a coordinator that went down is finished by the next one, in every partition ([55-transactions.md](55-transactions.md))  
**Level:** C  
**Tests:**
  - `src/engine/txn/open_tests.rs::a_decided_transaction_is_applied_by_the_next_coordinator`
  - `tests/transactions_cluster.rs::an_open_transaction_survives_the_loss_of_its_coordinator_and_of_the_partitions_it_led`

### UC-TRX-021

**Case:** A transaction open in a partition that no coordinator knows is aborted there, so it does not hold the readers for ever ([55-transactions.md](55-transactions.md))  
**Level:** U  
**Tests:**
  - `src/engine/txn/open_tests.rs::an_open_transaction_no_coordinator_knows_is_aborted_in_the_partition`

### UC-TRX-022

**Case:** A transaction moves the offset of a consumer group in a stream with what it publishes; a lease that is over aborts it ([55-transactions.md](55-transactions.md))  
**Level:** I  
**Tests:**
  - `tests/transactions.rs::a_transaction_moves_the_offsets_of_a_group_with_what_it_publishes`

### UC-TRX-023

**Case:** An open transaction survives the loss of its coordinator and of the partitions that node led: it can still be committed, and the readers see all of it ([55-transactions.md](55-transactions.md))  
**Level:** C  
**Tests:**
  - `tests/transactions_cluster.rs::an_open_transaction_survives_the_loss_of_its_coordinator_and_of_the_partitions_it_led`

### UC-TRX-024

**Case:** Under a seeded sequence of faults (isolation, partitions, lost replies, lossy links, a mute node), clients that move messages from a queue to a queue and to a stream in transactions leave exactly one output in each place for each confirmed input ([37-guarantees.md](37-guarantees.md#transactions-under-chaos))  
**Level:** C  
**Tests:**
  - `tests/chaos_transactions.rs::seed_1_applies_every_transaction_once_and_whole`
  - `tests/chaos_transactions.rs::seed_2_applies_every_transaction_once_and_whole`
  - `tests/chaos_transactions.rs::seed_3_applies_every_transaction_once_and_whole`
  - `tests/chaos_transactions.rs::a_range_of_seeds_applies_every_transaction_once_and_whole`

### UC-TRX-025

**Case:** `GET /transactions` lists the last transactions of the cluster, of every origin (native, RabbitMQ and Kafka): what is in progress, never cut by the limit, and the ones that ended, the newest first, each with its state, its topics and the reason of an aborted one; only an `admin` token lists ([55](55-transactions.md#the-list))  
**Level:** N  
**Tests:**
  - `tests/transactions.rs::the_last_transactions_are_listed_the_newest_first_with_how_each_one_ended`
  - `tests/transactions.rs::only_an_admin_lists_the_transactions_of_everybody`
  - `src/engine/txn/summary_tests.rs::what_is_in_progress_is_never_cut_by_what_ended`
  - `tests/transactions_cluster.rs::a_transaction_is_the_same_from_every_node`
  - `tests/transactions_cluster.rs::a_decided_transaction_is_applied_by_the_next_coordinator`
  - `tests/gateway_kafka.rs::an_open_transaction_is_listed_and_described_with_its_partitions_and_producer`
  - `tests/gateway_amqp.rs::a_channel_with_tx_select_publishes_and_acknowledges_at_the_commit`

### UC-TRX-026

**Case:** `GET /transactions/{id}` says what is in a transaction, in the order of the request and without the contents: the messages received and their action, the offsets moved and, of an aborted one, also the publications that did not happen ([55](55-transactions.md#one-call))  
**Level:** N, C  
**Tests:**
  - `tests/transactions.rs::a_transaction_consumes_from_a_queue_and_publishes_to_every_kind_of_topic_once`
  - `tests/transactions.rs::a_message_that_is_no_longer_the_consumers_aborts_and_the_others_go_back`
  - `tests/transactions.rs::a_transaction_moves_the_offsets_of_a_group_with_what_it_publishes`
  - `tests/transactions_cluster.rs::a_transaction_is_the_same_from_every_node`

## Sources and evidence

- The cases came from `doc/20a`, `20b` and `20c` (the historical catalogue, removed in commit `efeb47a`); the tests, from the `/// UC:` lines of the code. The test `crates/taba-node/tests/uc_coverage.rs` checks the codes.
- The `UC-BKP` cases (S3 backup) do not come from the historical catalogue: they were written by hand in this file, in the same format, and the test list of each one is checked by `uc_coverage`.
- The `UC-BNC` cases (local benchmark) were written by hand in this file; their tests are Node.js files in `bench/`, which `uc_coverage` also reads.
- The `UC-IAC` cases (Terraform, OpenTofu and Pulumi providers) were written by hand in this file; their tests are Go files in `connectors/terraform/internal/provider/` and `connectors/pulumi/provider/` (the units with a fake server and the acceptance tests, which run against a real node only with `TF_ACC=1`), which `uc_coverage` also reads.
- Maintained by hand: a new test that cites a case goes into its card ([26-use-cases.md](26-use-cases.md)).
### UC-GTW-031

**Case:** The AMQP 0-9-1 codec reads and writes frames, methods, field tables of every type (bits packed in one octet, nested tables up to depth 16) and content headers; a frame waits for its bytes, and truncated or malformed input is an error and never a panic; on the port, bytes that are not AMQP close the connection with `501 frame-error` ([39-gateway.md](39-gateway.md#amqp-0-9-1))  
**Level:** U, I  
**Tests:**
  - `src/gateway/amqp/codec/tests.rs::a_field_table_of_every_type_round_trips_with_its_types`
  - `src/gateway/amqp/codec/tests.rs::bits_share_an_octet_and_a_field_after_them_starts_a_new_one`
  - `src/gateway/amqp/codec/tests.rs::a_frame_waits_for_its_bytes_and_a_bad_one_is_an_error`
  - `src/gateway/amqp/codec/tests.rs::a_content_header_keeps_every_property`
  - `src/gateway/amqp/codec/tests.rs::truncated_or_malformed_input_is_an_error_and_never_a_panic`
  - `tests/gateway_amqp.rs::a_frame_that_is_not_amqp_closes_the_connection_with_an_error`

### UC-GTW-032

**Case:** The AMQP password (PLAIN or AMQPLAIN) is a Taba token and the user name is ignored; a bad token answers `403 access-refused`; the only virtual host is `/` and another answers `530 not-allowed`; the identity reads the permissions and topic prefixes of `/auth/me`, and an identity revoked while connected closes the connection with `320` at the next revalidation ([39-gateway.md](39-gateway.md#amqp-0-9-1))  
**Level:** U, I  
**Tests:**
  - `src/gateway/amqp/connection/tests.rs::the_password_is_read_from_plain_and_amqplain`
  - `src/gateway/connection/auth/tests.rs::the_identity_reads_permissions_and_prefixes_like_the_client_api`
  - `tests/gateway_amqp.rs::the_password_is_a_taba_token_and_only_the_vhost_slash_exists`

### UC-GTW-033

**Case:** Deliveries of a channel are numbered by delivery tag and settled in batches of the client API (ack, release, visibility renewal, dead-letter); `multiple` takes every tag up to the one given; a channel or connection that closes gives back, at once, every message it did not acknowledge, marked as redelivered ([39-gateway.md](39-gateway.md#amqp-0-9-1))  
**Level:** U, I  
**Tests:**
  - `src/gateway/connection/session/tests.rs::deliveries_are_numbered_and_taken_one_up_to_or_all`
  - `src/gateway/connection/session/tests.rs::each_settlement_is_one_batch_call_of_the_client_api`
  - `tests/gateway_amqp.rs::a_closed_channel_gives_back_what_it_did_not_acknowledge`
  - `tests/gateway_amqp.rs::a_server_named_queue_is_gone_when_close_ok_arrives`

### UC-GTW-034

**Case:** The connection layer shared by the AMQP gateway (and the future MQTT one) refuses connections above `max-connections` and bursts above `accept-rate`, logs `taba.gateway.connection.*`, and when the node drains closes every connection with `connection.close 320` ([39-gateway.md](39-gateway.md#amqp-0-9-1))  
**Level:** U, I  
**Tests:**
  - `src/gateway/connection/tests.rs::above_the_limit_a_connection_is_refused_and_the_drain_says_goodbye_to_the_others`
  - `src/gateway/connection/tests.rs::the_accept_rate_refuses_a_burst`
  - `tests/gateway_amqp.rs::a_draining_node_closes_its_connections_with_320`

### UC-GTW-035

**Case:** A queue name that is a valid topic stays as it is, dots become underscores, and any other is derived (`naming` with a hash); an exchange `E` becomes the distributor `E-exchange`; the original name is kept in the `amqp.name` tag, or as `h:`+hash when it does not fit a tag; server-named queues are `amq.gen-…` ([39-gateway.md](39-gateway.md#amqp-0-9-1))  
**Level:** U  
**Tests:**
  - `src/gateway/amqp/naming/tests.rs::a_valid_name_stays_dots_become_underscores_and_the_rest_is_derived`
  - `src/gateway/amqp/naming/tests.rs::the_original_name_fits_a_tag_or_becomes_its_hash`

### UC-GTW-036

**Case:** A message without `content_type` published to the default exchange is stored as it is (body exact, `amqp=none` in the content type) and read the same by the native API; any other goes in the `tabaAmqp` envelope that brings back properties, typed headers, exchange and routing key exactly; `x-death` is rebuilt from the dead-letter reason ([39-gateway.md](39-gateway.md#amqp-0-9-1))  
**Level:** U, I  
**Tests:**
  - `src/gateway/amqp/message/tests.rs::a_plain_message_of_the_default_exchange_is_stored_as_it_is`
  - `src/gateway/amqp/message/tests.rs::properties_headers_exchange_and_key_come_back_exactly`
  - `tests/gateway_amqp.rs::a_message_published_by_amqp_is_read_by_amqp_and_by_the_native_api`

### UC-GTW-037

**Case:** Queue arguments translate to topic settings (`x-message-ttl`, `x-expires`, `x-delivery-limit` N as `maxDeliveries` N+1, `x-dead-letter-exchange` to an existing queue) or are refused with `406` naming the argument; exchange types `direct`, `fanout`, `topic` and `headers` and their bindings become targets of the distributor; each failure of the client API becomes the reply code RabbitMQ would send ([39-gateway.md](39-gateway.md#amqp-0-9-1))  
**Level:** U  
**Tests:**
  - `src/gateway/amqp/resources/tests.rs::the_queue_arguments_translate_or_are_refused_naming_the_argument`
  - `src/gateway/amqp/resources/tests.rs::exchange_types_and_bindings_become_targets`
  - `src/gateway/amqp/tests.rs::a_failure_of_the_client_api_becomes_the_reply_code_rabbitmq_would_send`

### UC-GTW-038

**Case:** The AMQP port only opens with `gateway.amqp.enabled` on; a message published by AMQP is read by AMQP and by the native API ([39-gateway.md](39-gateway.md#amqp-0-9-1))  
**Level:** I  
**Tests:**
  - `tests/gateway_amqp.rs::the_amqp_port_only_opens_with_the_key_on`
  - `tests/gateway_amqp.rs::a_message_published_by_amqp_is_read_by_amqp_and_by_the_native_api`

### UC-GTW-039

**Case:** `taba gateway check-amqp <file>` reads the definitions a RabbitMQ exported and, with the same rules as the gateway, lists as errors what it would refuse (queue arguments, exchange types, bindings to unknown exchanges, a dead-letter queue that is not declared, two queues stored as the same topic, a virtual host other than `/`) and as warnings what works differently (no `x-delivery-limit`, `x-message-ttl` without dead-letter, policies, order); it exits with 1 when there is an error and 2 when the file is not a definitions file ([39-gateway.md](39-gateway.md#before-migrating-check-amqp))  
**Level:** U  
**Tests:**
  - `src/cli/tests.rs::gateway_check_amqp_takes_one_file`
  - `src/gateway/amqp/check/tests.rs::definitions_the_gateway_accepts_have_no_error`
  - `src/gateway/amqp/check/tests.rs::what_the_gateway_refuses_is_an_error_naming_the_resource`
  - `src/gateway/amqp/check/tests.rs::a_file_that_is_not_definitions_is_an_error_of_its_own`

### UC-GTW-040

**Case:** The publications of an AMQP connection that arrive together for one target go in one batch call of the client API, with several batches in flight (up to 1000 messages per connection): each gets its confirm in the order it was published; a method after them (a `basic.get`) sees every publication before it; a publication to a missing exchange closes the channel with `404` after the ones before it are confirmed ([39-gateway.md](39-gateway.md#amqp-0-9-1))  
**Level:** I  
**Tests:**
  - `tests/gateway_amqp.rs::the_publications_of_a_channel_are_in_flight_together_and_answered_in_order`

### UC-GTW-041

**Case:** The Kafka wire format is read and written: every primitive in the classic and the compact encoding, tagged fields skipped, the request header with the client id (and the tags only on a flexible version), a frame that waits for its size; a truncated or malformed input is an error, never a panic, and nothing is allocated before its length is checked ([39-gateway.md](39-gateway.md#kafka))  
**Level:** U  
**Tests:**
  - `src/gateway/kafka/codec/tests.rs::every_primitive_round_trips_in_both_encodings`
  - `src/gateway/kafka/codec/tests.rs::tagged_fields_are_skipped`
  - `src/gateway/kafka/codec/tests.rs::the_request_header_has_the_client_id_and_the_tags_only_when_flexible`
  - `src/gateway/kafka/codec/tests.rs::a_frame_waits_for_its_size_and_a_bad_size_is_an_error`
  - `src/gateway/kafka/codec/tests.rs::truncated_or_malformed_input_is_an_error_and_never_a_panic`

### UC-GTW-042

**Case:** The Kafka port opens only with `gateway.kafka.enabled`; `ApiVersions` lists every API with the versions the gateway serves (an unknown version is answered in v0 with `UNSUPPORTED_VERSION`, as Kafka does); `Metadata` shows the streams the token reaches, and only them, with one broker (id 0) at the advertised address, which is the leader of every partition ([39-gateway.md](39-gateway.md#kafka))  
**Level:** I  
**Tests:**
  - `src/gateway/kafka/tests.rs::an_advertised_address_is_host_and_port`
  - `src/gateway/kafka/apis/tests.rs::api_versions_lists_every_api_and_answers_an_unknown_version_in_v0`
  - `src/gateway/kafka/apis/tests.rs::the_supported_versions_are_before_the_flexible_encoding`
  - `tests/gateway_kafka.rs::the_kafka_port_only_opens_with_the_gateway_on`
  - `tests/gateway_kafka.rs::the_metadata_shows_the_streams_with_one_broker`

### UC-GTW-043

**Case:** A `Produce` writes each RecordBatch v2 as it came (the base offset and the leader epoch set by the primary) and answers the base offset; `acks=0` gets no answer; an idempotent producer (`InitProducerId`) that sends a batch again writes it once; the errors of Taba become the Kafka codes (`UNKNOWN_TOPIC_OR_PARTITION`, `OUT_OF_ORDER_SEQUENCE_NUMBER`, `UNSUPPORTED_COMPRESSION_TYPE`, `NOT_LEADER_OR_FOLLOWER`...) ([39-gateway.md](39-gateway.md#kafka))  
**Level:** I  
**Tests:**
  - `src/gateway/kafka/tests.rs::taba_errors_become_kafka_codes`
  - `tests/gateway_kafka.rs::a_batch_produced_is_fetched_back_as_written_and_listed_by_offset`
  - `tests/gateway_kafka.rs::an_idempotent_producer_writes_a_repeated_batch_once`

### UC-GTW-044

**Case:** A `Fetch` returns the batches of a partition from an offset as they are on disk, with the high watermark and the start of the log, and waits up to `max_wait_ms` when there is nothing; `ListOffsets` gives the start (`-2`), the end (`-1`) or the first record at or after a time ([39-gateway.md](39-gateway.md#kafka))  
**Level:** I  
**Tests:**
  - `src/gateway/kafka/apis/tests.rs::list_offsets_by_time_finds_the_first_record_at_or_after_it`
  - `src/gateway/kafka/apis/tests.rs::a_timestamp_that_overflows_in_a_batch_does_not_panic_the_scan`
  - `tests/gateway_kafka.rs::a_batch_produced_is_fetched_back_as_written_and_listed_by_offset`

### UC-GTW-045

**Case:** Kafka consumers share a group: `FindCoordinator` answers the one broker, `JoinGroup` makes every member the leader of a generation computed from the members and the partitions, `SyncGroup` gives each member the share of the Taba group (the same as a native member), a heartbeat after a change is `REBALANCE_IN_PROGRESS`, and `LeaveGroup` takes the member out ([39-gateway.md](39-gateway.md#kafka))  
**Level:** I  
**Tests:**
  - `src/gateway/kafka/tests.rs::the_generation_follows_the_members_and_the_partitions`
  - `src/gateway/kafka/tests.rs::a_subscription_gives_its_topics_and_the_assignment_is_the_taba_share`
  - `src/gateway/kafka/tests.rs::the_members_known_here_are_kept_per_group`
  - `tests/gateway_kafka.rs::kafka_members_share_a_group_and_commit_its_offsets`

### UC-GTW-046

**Case:** `OffsetCommit` writes the committed offset of the Taba group (the one `GET /topics/{topic}/partitions` shows) and `OffsetFetch` reads it back, for the partitions asked or, with a null list, for every partition where the group has an offset ([39-gateway.md](39-gateway.md#kafka))  
**Level:** I  
**Tests:**
  - `tests/gateway_kafka.rs::kafka_members_share_a_group_and_commit_its_offsets`

### UC-GTW-047

**Case:** With the authentication on, only `ApiVersions` and SASL are answered before `SaslAuthenticate`; SASL/PLAIN takes the Taba token as the password (the user is ignored); a bad token is `SASL_AUTHENTICATION_FAILED`, another mechanism `UNSUPPORTED_SASL_MECHANISM`, and anything else first closes the connection ([39-gateway.md](39-gateway.md#kafka))  
**Level:** I  
**Tests:**
  - `src/gateway/kafka/apis/tests.rs::sasl_plain_takes_the_token_as_the_password`
  - `tests/gateway_kafka.rs::with_authentication_sasl_plain_carries_the_token`

### UC-GTW-048

**Case:** `CreateTopics` creates a stream (`retention.ms`, `retention.bytes` and `max.message.bytes` become `ttl`, `maxBytes` and `maxMessageBytes`; a name with dots becomes the topic with `_` and keeps its name in the tag `kafka.name`), `CreatePartitions` only grows it and `DeleteTopics` removes a stream (never a queue or a distributor) ([39-gateway.md](39-gateway.md#kafka))  
**Level:** I  
**Tests:**
  - `src/gateway/kafka/apis/tests.rs::a_kafka_topic_becomes_a_stream_with_the_configurations_taba_has`
  - `tests/gateway_kafka.rs::topics_are_created_grown_and_deleted_as_streams`

### UC-GTW-049

**Case:** A queue declared with `x-queue-type: stream` is a stream of one partition (`x-max-age` and `x-max-length-bytes` become `ttl` and `maxBytes`; a non-durable or auto-delete one, or another argument, is `406`); its records stay after being consumed and acked, and `basic.get` is refused ([39-gateway.md](39-gateway.md#stream-queues))  
**Level:** I  
**Tests:**
  - `src/gateway/amqp/resources/tests.rs::a_stream_queue_takes_the_retention_arguments_and_refuses_the_others`
  - `tests/gateway_amqp.rs::a_stream_queue_is_read_by_offset_with_the_prefetch_as_credit`

### UC-GTW-050

**Case:** A consumer of a stream queue starts where `x-stream-offset` says (`first`, `last`, `next`, an offset, a timestamp or an interval), receives at most the prefetch without ack, each delivery with its `x-stream-offset`, and an ack gives the credit back ([39-gateway.md](39-gateway.md#stream-queues))  
**Level:** I  
**Tests:**
  - `src/gateway/amqp/connection/tests.rs::the_stream_offset_argument_says_where_a_consumer_starts`
  - `tests/gateway_amqp.rs::a_stream_queue_is_read_by_offset_with_the_prefetch_as_credit`

### UC-GTW-051

**Case:** The gateway counts, per protocol, the connections it opens, closes and refuses and the calls it makes to the client API, exposed as `taba.gateway.*` ([13-observability.md](13-observability.md#gateways))  
**Level:** U  
**Tests:**
  - `src/gateway/stats/tests.rs::each_protocol_has_its_own_counters`
  - `src/gateway/stats/tests.rs::a_protocol_is_found_by_name`
  - `src/gateway/backend/tests.rs::a_call_is_counted_and_a_failure_is_counted_as_an_error`
  - `src/gateway/connection/tests.rs::the_connection_counters_follow_the_connections`
  - `tests/gateway_sqs.rs::the_metrics_count_the_requests_of_the_gateway_by_protocol`


### UC-GTW-052

**Case:** An `x-delayed-message` exchange routes as its `x-delayed-type` (without it, `406`) and holds each publication for its `x-delay` header, in milliseconds rounded up to seconds, as the `delaySeconds` of the publication; without `x-delay` the publication is routed at once; `check-amqp` accepts the exchange and checks its bindings by the routing type ([39-gateway.md](39-gateway.md#exchanges-and-bindings))  
**Level:** I  
**Tests:**
  - `src/gateway/amqp/resources/tests.rs::a_delayed_exchange_routes_as_its_delayed_type_and_needs_one`
  - `src/gateway/amqp/resources/tests.rs::x_delay_becomes_whole_seconds_rounded_up_and_anything_else_is_no_delay`
  - `src/gateway/amqp/resources/tests.rs::a_delayed_publication_carries_its_delay_seconds_in_the_batch_item`
  - `src/gateway/amqp/check/tests.rs::a_delayed_exchange_with_its_type_passes_and_its_bindings_route_as_that_type`
  - `tests/gateway_amqp.rs::a_delayed_exchange_holds_each_publication_for_its_x_delay`

### UC-GTW-053

**Case:** A Kafka client produces a compressed batch (any codec of Kafka) and a fetch, a native reader of the stream and every client read the records; the batch on disk has no codec ([39-gateway.md](39-gateway.md#records-and-errors))  
**Level:** I  
**Tests:**
  - `tests/gateway_kafka.rs::a_compressed_batch_is_produced_and_fetched_back_without_compression`

### UC-GTW-054

**Case:** `ListGroups` lists the groups with a committed offset or a live member, and `DescribeGroups` describes one as `Stable` with its members and the share of each (the one `SyncGroup` gives), `Empty` once they left and `Dead` when no partition knows it ([39-gateway.md](39-gateway.md#consumer-groups))  
**Level:** U, I  
**Tests:**
  - `src/gateway/kafka/apis/tests.rs::the_groups_are_the_committed_and_the_live_ones_and_a_member_gets_its_share`
  - `src/gateway/kafka/apis/tests.rs::the_client_id_of_a_generated_member_id_is_what_comes_before_its_uuid`
  - `src/engine/log/tests.rs::the_live_members_of_each_group_are_the_ones_whose_lease_has_not_run_out`
  - `tests/gateway_kafka.rs::the_groups_are_listed_and_described_with_their_members_and_shares`

### UC-GTW-055

**Case:** `DescribeConfigs` describes the six configurations of a topic from the stream's fields (the defaults where unset), and `AlterConfigs` and `IncrementalAlterConfigs` change them with a `PATCH` of the stream; another `cleanup.policy` is `INVALID_CONFIG` ([39-gateway.md](39-gateway.md#topic-configurations))  
**Level:** U, I  
**Tests:**
  - `src/gateway/kafka/apis/tests.rs::a_streams_fields_are_its_topic_configs_with_the_defaults_where_unset`
  - `src/gateway/kafka/apis/tests.rs::a_config_change_is_a_patch_of_the_stream_and_the_cleanup_policy_does_not_change`
  - `tests/gateway_kafka.rs::the_topic_configs_are_the_streams_fields_and_change_them`

### UC-GTW-056

**Case:** `OffsetForLeaderEpoch` answers the leader epoch `0` and the confirmed end of each partition, and `UNKNOWN_TOPIC_OR_PARTITION` for a topic that does not exist ([39-gateway.md](39-gateway.md#what-the-kafka-gateway-supports))  
**Level:** I  
**Tests:**
  - `tests/gateway_kafka.rs::the_end_of_the_leader_epoch_is_the_end_of_the_partition`

### UC-GTW-057

**Case:** A Kafka group whose protocol type is not `consumer` (Kafka Connect's `connect`, Schema Registry's `sr`) is led by its first member: the leader gets every member with its metadata, the followers get the assignment the leader sent in its `SyncGroup` (waiting for it), a new member or changed metadata is a new generation, and a member of an older generation joins again ([39-gateway.md](39-gateway.md#consumer-groups))  
**Level:** U, I  
**Tests:**
  - `src/engine/log/tests.rs::coordinated_groups::the_first_member_leads_sees_every_members_metadata_and_a_new_member_is_a_new_generation`
  - `src/engine/log/tests.rs::coordinated_groups::the_followers_get_the_part_the_leader_gave_them_and_an_old_generation_joins_again`
  - `src/engine/log/tests.rs::coordinated_groups::a_follower_waits_for_the_leaders_sync`
  - `src/engine/log/tests.rs::coordinated_groups::a_member_of_another_protocol_type_or_with_no_common_protocol_is_refused`
  - `tests/gateway_kafka.rs::a_group_of_another_protocol_type_is_led_by_a_member_that_assigns_the_others`

### UC-GTW-058

**Case:** Direct reply-to over AMQP: a consumer of `amq.rabbitmq.reply-to` with automatic acknowledgement gets a queue of the connection, a request published with that `reply_to` carries `amq.rabbitmq.reply-to.<queue>`, the answer published on the default exchange to that name reaches the requester with its correlation id, a manual-acknowledgement reply consumer or a request with no reply consumer is `406`, and an answer after the requester left is dropped ([39-gateway.md](39-gateway.md#direct-reply-to))  
**Level:** I  
**Tests:**
  - `tests/gateway_amqp.rs::a_direct_reply_reaches_the_channel_that_asked_and_one_without_a_requester_is_dropped`

### UC-GTW-059

**Case:** An exchange redeclared over AMQP with other arguments (another `x-delayed-type`, for one) is the same exchange and keeps the first ones, as RabbitMQ, which compares only the type and the flags of an exchange; redeclared with another flag it is `406` ([39-gateway.md](39-gateway.md#declarations))  
**Level:** I  
**Tests:**
  - `tests/gateway_amqp.rs::an_exchange_redeclared_with_other_arguments_is_the_same_one_and_another_flag_is_refused`

### UC-GTW-060

**Case:** Kafka: an offset commit of a generation that is over is refused (`ILLEGAL_GENERATION`), also when a member left and came back and the members are the same as before (D381) ([39-gateway.md](39-gateway.md#consumer-groups))  
**Level:** I  
**Tests:**
  - `tests/gateway_kafka.rs::a_commit_of_a_generation_that_is_over_is_refused_even_when_the_members_are_the_same_again`

### UC-GTW-061

**Case:** Kafka: a group whose assignor is its own (Kafka Streams) is led by a member: each member gets what its leader assigned, not the Taba share ([39-gateway.md](39-gateway.md#consumer-groups))  
**Level:** I  
**Tests:**
  - `tests/gateway_kafka.rs::a_consumer_with_an_assignor_of_its_own_gets_what_its_leader_assigned`

### UC-GTW-062

**Case:** Kafka: `InitProducerId` with a `transactional.id` needs a timeout above zero and up to `transactions.timeout.max` (`INVALID_TRANSACTION_TIMEOUT`) ([39-gateway.md](39-gateway.md#kafka-transactions))  
**Level:** I  
**Tests:**
  - `tests/gateway_kafka.rs::a_transactional_producer_needs_a_timeout_within_the_limit`

### UC-GTW-063

**Case:** AMQP: on a channel with `tx.select`, what it publishes and acknowledges takes effect at `tx.commit`, all of it; `tx.rollback` discards it and the deliveries can be acknowledged again; an unrouted mandatory message returns before `commit-ok`; the ack of a message whose queue was deleted does not fail the commit ([39-gateway.md](39-gateway.md#amqp-transactions))  
**Level:** I  
**Tests:**
  - `tests/gateway_amqp.rs::a_channel_with_tx_select_publishes_and_acknowledges_at_the_commit`
  - `tests/gateway_amqp.rs::an_acknowledged_message_whose_queue_was_deleted_does_not_fail_the_commit`

### UC-GTW-064

**Case:** AMQP: a transaction above `transactions.max-operations` or `transactions.max-bytes` closes its channel with `406` at the operation that passed; a channel is transactional or has confirms, never both, and `tx.commit` without `tx.select` is `406` ([39-gateway.md](39-gateway.md#amqp-transactions))  
**Level:** I  
**Tests:**
  - `tests/gateway_amqp.rs::a_transaction_over_the_limits_closes_its_channel_at_the_operation_that_passed`
  - `tests/gateway_amqp.rs::a_channel_is_transactional_or_has_confirms`

### UC-GTW-065

**Case:** Kafka: `ListTransactions` and `DescribeTransactions` show each `transactional.id` the token reaches with its state, producer, timeout and partitions, and `DescribeProducers` the producers a partition remembers and where the open transaction of each begins ([39-gateway.md](39-gateway.md#kafka-transactions))  
**Level:** I  
**Tests:**
  - `tests/gateway_kafka.rs::an_open_transaction_is_listed_and_described_with_its_partitions_and_producer`
  - `tests/gateway_kafka.rs::the_producers_of_a_partition_are_described_with_where_they_are`
