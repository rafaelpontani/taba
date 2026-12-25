---
title: Client API
summary: Route-by-route manual of the API that applications use — topics, messages (publish, consume, invisibility, ack, prune), tokens, who the token is, the nodes and the statistics, and the cluster and node operations for the root token — with parameters, DTOs, statuses and examples.
type: reference
status: stable
verified-on: 2026-12-25
sources: [crates/taba-node/src/http/topics, crates/taba-node/src/http/messages, crates/taba-node/src/http/tokens, crates/taba-node/src/http/auth, crates/taba-node/src/http/nodes, crates/taba-node/src/http/topic_stats, crates/taba-node/src/core/topic, crates/taba-node/src/core/validation, crates/taba-node/src/core/content]
---

# Client API

> Common conventions (format, headers, error, pagination, status): [15-api-overview.md](15-api-overview.md). Catalogue of errors and limits: [19-errors-and-limits.md](19-errors-and-limits.md). The behavior behind each route is in [09](09-topics.md), [10](10-publishing.md) and [12](12-delivery.md).

**Port:** `api.port` (8080). **Authentication:** optional token ([14-security.md](14-security.md)). The "Permission" column only applies with authentication on.

| Verb | Route | Permission | Rate limit | Success |
|---|---|---|---|---|
| `POST` | `/topics` | `create` | admin | `201` `Topic` |
| `GET` | `/topics` | valid token | admin | `200` `Page<Topic>` |
| `GET` | `/topics/{topic}` | valid token | admin | `200` `Topic` |
| `PATCH` | `/topics/{topic}` | `manage` | admin | `200` `Topic` |
| `DELETE` | `/topics/{topic}` | `manage` | admin | `204` |
| `POST` `DELETE` | `/topics/{topic}/targets` | `manage` | admin | `200` `Topic` |
| `POST` | `/topics/{topic}/messages` | `publish` | publishing | `201` / `200` |
| `GET` | `/topics/{topic}/messages` | `consume` | consumption | `200` |
| `PUT` | `/topics/{topic}/messages/{id}/visibility` | `consume` | consumption | `200` |
| `DELETE` | `/topics/{topic}/messages/{id}` | `consume` | consumption | `204` |
| `POST` | `/topics/{topic}/messages/batch` | `publish` | publishing | `200` `BatchResponse` |
| `POST` | `/topics/{topic}/messages/ack` | `consume` | consumption | `200` `BatchResponse` |
| `POST` | `/topics/{topic}/messages/visibility` | `consume` | consumption | `200` `BatchResponse` |
| `POST` | `/topics/{topic}/messages/dead-letter` | `consume` | consumption | `200` `BatchResponse` |
| `DELETE` | `/topics/{topic}/messages` | `manage` | admin | `200` `PruneResult` |
| `POST` | `/transactions` | `consume` and `publish`, by what it has | publishing | `200` / `202` `Transaction` |
| `GET` | `/transactions/{id}` | the token that sent it, or `admin` | consumption | `200` `Transaction` |
| `GET` | `/transactions` | `admin` | ops | `200` `TransactionList` |
| `POST` `GET` `PATCH` `DELETE` | `/tokens`, `/tokens/{id}` | `admin` (an `admin` token: root only) | admin | see below |
| `GET` | `/auth/me` | valid token | exempt | `200` `Me` |
| `GET` | `/nodes` | valid token | ops | `200` `Page<Node>` |
| `GET` | `/stats/topics`, `/stats/topics/{topic}`, `/stats/topics/{topic}/groups` | valid token, **within its prefixes** | ops | `200` |
| `GET` | `/cluster/status` | `admin` | ops | `200` `ClusterStatus` |
| `GET` | `/nodes/{nodeId}/metrics`, `/nodes/{nodeId}/backup` | `admin` | ops | `200` |
| `GET` | `/nodes/{nodeId}/gateways` | `admin` | ops | `200` `NodeGateways` |
| `GET` | `/cluster/backup` | `admin` | ops | `200` `ClusterBackup` |
| `GET` `POST` `DELETE` | `/nodes/{nodeId}/drain` | `admin` | admin | `200` / `202` `DrainStatus` |
| `POST` | `/nodes/{nodeId}/backup/flush`, `/cluster/backup/flush` | `admin` | admin | `200` |
| `POST` | `/cluster/stop` | root only | admin | `200` |
| `POST` | `/cluster/restore/force`, `/cluster/nodes/{nodeId}/exclude` | root only | admin | `200` |

The examples use `localhost:8080` without authentication (a node without a root token or `auth.dev-token`). With authentication, add `-H "Authorization: Bearer $TOKEN"`.

---

## The OpenAPI document

The contract of this API is an **OpenAPI 3.1** document, generated from the routes themselves (each route is registered together with its description, so they cannot drift apart) and served by every node:

| What | Where |
|---|---|
| The document | `GET /openapi/client.json` on `api.port` |
| An interface to read and try it | `/docs` (embedded in the binary: nothing is loaded from the internet) |
| A copy in the repository | `openapi/client.json` (a test fails if it is out of date) |
| Without starting a node | `taba openapi client` |

Both routes are **open**: they need no token, even with authentication on, and the interface lets you paste one (`Authorize`) to try the routes. The document lists **the routes this node has**: without authentication there are no `/tokens` routes, and with `telemetry.prometheus.enabled` off there is no `/metrics`. Each operation says in its description the **permission** it needs. The monitoring API has its own document on `operations.port` ([17-operations-api.md](17-operations-api.md)); the cluster API is internal and is not published.

What the document does **not** say: the rate-limit categories, the order in which the validations run and the exact set of error codes of each route (the status codes it lists are checked; the codes are in the descriptions and in [19-errors-and-limits.md](19-errors-and-limits.md)).

## Topics

### Rules for name, tags and ranges

- **Name:** `^[A-Za-z0-9_-]{1,100}$`, case-sensitive. A name ending in `-dead-letter` is **reserved** (`400 validation.reserved-name`); an invalid name, `400 validation.invalid-name`.
- **Tags:** up to **20** per topic; key of 1 to 64 and value of 0 to 128 characters `A-Za-z0-9_-.:`. For telemetry only; they do not affect behavior.

| Field | Range |
|---|---|
| `idleTimeout` | 60 to 604,800 s (7 days) |
| `ttl` | 60 to 31,536,000 s (365 days) |
| `maxDeliveries` | 1 to 1000 |
| `maxMessageBytes` | 1 up to `message.hard-limit` |
| `prefixes` | up to 20 prefixes of 1 to 100 characters (`A-Za-z0-9_-`); an empty list is accepted (the distributor copies to no one) |

### `POST /topics`

Creates a topic. Generates the `id`, propagates the definition to **all nodes** (definition owner, [08-storage.md](08-storage.md)) and **only answers afterwards**. Every **queue** gets its `{name}-dead-letter` with it.

**Body `TopicCreateRequest`**

| Field | Type | Req. | Default | Description |
|---|---|---|---|---|
| `name` | text | yes | — | Name |
| `type` | text | yes | — | `queue` or `distributor` |
| `tags` | map text→text | no | `{}` | Telemetry tags |
| `prefixes` | list | `distributor` only | `[]` | Destination prefixes. Empty = the distributor copies to no one |
| `volatile` | boolean | `queue` only | `false` | Volatile queue |
| `idleTimeout` | integer (s) | volatile only | `600` | Time without a consumer until deletion |
| `fifo` | boolean | `queue` only | `false` | FIFO queue. Immutable. Requires `replication.factor` ≥ 2 |
| `maxMessageBytes` | integer | `queue` only | `null` (`message.max-bytes`, 5 MB) | Maximum per message; can exceed the general one, up to `message.hard-limit` |
| `ttl` | integer (s) | `queue` only | `null` (14 days) | Message lifetime |
| `maxDeliveries` | integer | `queue` only | `null` (10) | Deliveries without ack until the dead-letter |

A field that does not apply to the type (`prefixes` on a queue, `fifo` on a distributor): `400 validation.not-applicable`.

**Response: `201`** with `Location: /topics/{name}` and the `Topic`:

```bash
curl -s -X POST localhost:8080/topics -H 'Content-Type: application/json' \
  -d '{"name":"pedidos","type":"queue"}'
```
```json
{"createdAt":"2026-10-13T17:00:48.527Z","effective":{"maxDeliveries":10,"maxMessageBytes":5242880,"ttl":1209600},
 "fifo":false,"id":"01a13635-a80f-7985-9ffa-8d0be5eda84f","maxDeliveries":null,"maxMessageBytes":null,
 "name":"pedidos","tags":{},"ttl":null,"type":"queue","volatile":false}
```

| Status | Codes | When |
|---|---|---|
| `400` | `validation.failed`, `invalid-name`, `reserved-name`, `not-applicable`, `out-of-range`, `max-bytes-above-hard-limit`, `unknown-field` | Invalid body |
| `401`/`403` | `auth.unauthorized`, `auth.forbidden`, `auth.out-of-scope` | Without `create`, or name/`prefixes` outside the token's prefixes |
| `409` | `topic.already-exists` | Name already exists |
| `429` | `rate-limit.exceeded` | — |
| `503` | `cluster.registration-failed`, `cluster.commit-timeout`, `cluster.node-syncing` | Some node did not confirm (nothing was created), or the commit completes in the background |

### `GET /topics`

**Paginated** list, answered **locally** (the definition is replicated on every node). With authentication, only the topics within the token's prefixes. **Includes the dead-letter queues.**

| Parameter | Default | Description |
|---|---|---|
| `limit`, `cursor` | 100 / — | Pagination |
| `sort` | `name` | `name`, `id` or `createdAt`; `-` for descending |
| `name` | — | Topics whose name **contains** the text (case-sensitive) |

```bash
curl -s "localhost:8080/topics?name=pedidos&sort=-createdAt&limit=2"
# {"items":[{"id":"…","name":"pedidos","type":"queue",…},
#           {"id":"…","name":"pedidos-dead-letter","deadLetter":true,"source":"pedidos",…}],"nextCursor":"eyJr…"}
```

Errors: `400` (`out-of-range`, `invalid-cursor`, `failed`), `401`, `429`.

### `GET /topics/{topic}`

Returns the `Topic`. On the dead-letter, the values are those of the source queue, read-only, with `deadLetter: true` and `source`. Errors: `401`/`403 auth.out-of-scope`, `404 topic.not-found`, `429`.

### `PATCH /topics/{topic}`

**Partial update**: only what was sent changes. `tags` **replaces the whole map**. `null` in `maxMessageBytes`, `ttl` or `maxDeliveries` **goes back to the node default**. It also applies to already stored messages (the new `ttl` applies at the next sweep); `maxMessageBytes` only to following publications.

| Field | Applies to |
|---|---|
| `tags` | all |
| `prefixes` | `distributor` (applies from the commit, only to later publications) |
| `idleTimeout` | volatile queue (applies at the manager's next check) |
| `maxMessageBytes`, `ttl`, `maxDeliveries` | queue |

**Immutable:** `name`, `id`, `type`, `volatile`, `fifo`: sending them, **even with the current value**, is `400 validation.immutable-field`. Errors: `404`, `409 topic.read-only` (the dead-letter follows the source queue), `503`.

### Create or update a topic (`PUT /topics/{topic}`)

Takes the topic to the **declared state**: creates it if it does not exist, otherwise applies the body as its whole state. It is the route for whatever declares the topics (Terraform, Pulumi, a deploy script), and repeating it is harmless. The **definition owner** decides, from its own table and under the lock of the name ([08-storage.md](08-storage.md#topic-and-token-definitions-who-decides)), whether to create, change, recreate or leave the topic as it is: two `PUT`s at the same time end in the state of one of them on every node, and two creations at the same time create **one** topic (a `201` and a `200`).

**Body:** the `TopicCreateRequest` of `POST /topics` **without `name`** (the name is the path's; `name` in the body is `400 validation.unknown-field`), with the same validation, the same reserved names (a dead-letter name is `400 validation.reserved-name`) and the same check of the token's prefixes. **Permission:** `manage` (which includes `create`), whatever the outcome; whoever only wants the queue to exist, with a `create` token, uses `POST` and treats the `409`.

**Full replacement** ([D215](30-decisions.md#declaring-a-topic-d210-d214-to-d216)). What is left out goes back to the default: `ttl`, `maxDeliveries` and `maxMessageBytes` to `null`, `tags` to `{}`, `prefixes` to `[]`, `idleTimeout` to 600 on a volatile queue; `fifo` and `volatile` count as `false`. That is the difference from the other two routes:

| | `POST /topics` | `PATCH /topics/{topic}` | `PUT /topics/{topic}` |
|---|---|---|---|
| The topic does not exist | Creates (`201`) | `404 topic.not-found` | Creates (`201`) |
| The topic exists | `409 topic.already-exists` | Changes only what was sent | Applies the whole body; what is left out goes back to the default (`200`) |
| Nothing to change | — | A new version anyway | `200`, no new version |
| Another `type`, `fifo` or `volatile` | — | `400 validation.immutable-field` | `409 topic.immutable-mismatch`, or recreates with `recreate` |
| Permission | `create` | `manage` | `manage` |

```bash
curl -s -X PUT localhost:8080/topics/pedidos -H 'Content-Type: application/json' \
  -d '{"type":"queue","ttl":86400,"tags":{"time":"financeiro"}}'
# 201 the first time; 200 afterwards, and the ttl goes back to null if a later PUT leaves it out
```

**Response:**

| Status | When |
|---|---|
| `201` with `Location: /topics/{name}` and the `Topic` | Created |
| `201` with `Taba-Topic-Recreated: true` and the `Topic` | Recreated (a new `id`) |
| `200` with the `Topic` | It already existed and is now as declared, **also when nothing changed**: the answer does not tell "changed" from "unchanged" |

**Changing what is immutable** ([D216](30-decisions.md#declaring-a-topic-d210-d214-to-d216)). The type, `fifo` and `volatile` do not change in place (the stored messages would be lost or read with another meaning). With another value, the query parameter `recreate` decides:

| `recreate` | Result |
|---|---|
| absent | `409 topic.immutable-mismatch`, with each field, its current value and the asked one in `details`. Nothing changes |
| `if-empty` | Recreates only if the queue and its dead-letter hold no message on **every** node; otherwise `409 topic.not-empty` (with the count). A node that does not answer the count is `503 cluster.quorum-unavailable`: it never recreates blindly. A [stream](53-streams.md#deleting-a-stream) is recreated only if no partition holds a record |
| `always` | Removes the topic, its messages and its dead-letter and creates it again, like `DELETE` + `POST` |

Without a difference in the immutable fields, `recreate` is ignored; another value is `400 validation.failed`. The count is made by the node that received the call (the same collection as the topic statistics), which tells the owner the `id` it counted; the owner only recreates that `id`, and a topic that changed in the meantime is `409 cluster.conflict` with `Retry-After: 1` (repeat the `PUT`). On a volatile queue, a `PUT` does not count as activity (only consumption does).

| Status | Codes | When |
|---|---|---|
| `400` | `validation.failed`, `required`, `invalid-name`, `reserved-name`, `not-applicable`, `out-of-range`, `max-bytes-above-hard-limit`, `unknown-field` | Invalid body or `recreate` |
| `401`/`403` | `auth.unauthorized`, `auth.forbidden`, `auth.out-of-scope` | Without `manage`, or name/`prefixes` outside the token's prefixes |
| `409` | `topic.immutable-mismatch`, `topic.not-empty`, `cluster.conflict` | Above |
| `429` | `rate-limit.exceeded` | — |
| `503` | `cluster.registration-failed`, `cluster.commit-timeout`, `cluster.node-syncing`, `cluster.quorum-unavailable` | As on `POST`. The route is idempotent: the connectors repeat the `PUT` after a `503`, with no special rule |

**Limits** ([PRB-103, PRB-104, PRB-105](30-decisions.md#resolved-problems-prb)):

- The emptiness of `recreate=if-empty` (and of `DELETE ?ifEmpty=true`) is checked on a best-effort basis: a publication that arrives between the count and the removal is lost with the topic.
- Between the removal and the creation of a recreation, a publication or a consumption may get `404 topic.not-found`, and the `id` changes. If the creation fails after the removal, the topic stays removed: repeating the `PUT` creates it.
- The `200` does not say whether something changed.
- The cluster runs one Taba version (D214): during a rolling upgrade, a `PUT` that reaches an updated node whose definition owner is still on the old version fails (the old node does not know the operation). Repeat it once every node is updated.

**Changing the type without losing messages.** Nothing in the server does it for you: create a queue with another name and the new type (or `fifo`), point the producers to it, let the consumers empty the old one, and remove it with `DELETE /topics/{old}?ifEmpty=true`, which refuses while a message is left.

### `DELETE /topics/{topic}`

Removes the topic and **all its messages, even the pending ones**: without `ifEmpty`, it **always works**, with no check. It also removes the dead-letter. A failure at the register cancels (rollback); a failure at the commit, already decided, does not cancel: the coordinator insists. There is never a partial removal visible. `204`. On `503 cluster.commit-timeout` the removal **will complete** (a later `GET` will give `404`). `409 topic.read-only` on the dead-letter.

**`?ifEmpty=true`** ([D216](30-decisions.md#declaring-a-topic-d210-d214-to-d216)) only removes a queue that holds no message, counting the queue and its dead-letter on every node: `409 topic.not-empty` otherwise (nothing is removed), and `503 cluster.quorum-unavailable` if a node does not answer the count. It only removes the `id` it counted, so a topic recreated in the meantime stays. On a distributor it changes nothing (a distributor holds no message). On a [stream](53-streams.md#deleting-a-stream) it asks the primary of each partition whether its log holds a record, confirmed or not: a stream that retains any record is `409 topic.not-empty`, and a primary that cannot answer gives its own error (nothing is removed). A value other than `true` or `false` is `400 validation.failed`. The same best-effort limit as `recreate=if-empty` ([above](#create-or-update-a-topic-put-topicstopic)).

---

### Exact targets: `POST` and `DELETE /topics/{topic}/targets`

Adds (`POST`) or removes (`DELETE`) **one** exact target of a distributor; the body is the target, and the answer is the distributor with its `targets`. Rules and matching: [09-topics.md](09-topics.md#exact-targets-of-a-distributor).

```bash
curl -s -X POST localhost:8080/topics/events/targets -H 'Content-Type: application/json'   -d '{"queue":"orders","match":"topic","pattern":"order.*.created"}'
# {"name":"events","type":"distributor","prefixes":[],"targets":[{"queue":"orders","match":"topic","pattern":"order.*.created"}],…}
curl -s -X POST 'localhost:8080/topics/events/messages?routingKey=order.eu.created' -H 'Content-Type: text/plain' -d 'hi'
```

- The same target twice is one; removing one that is not there answers `200` with the distributor as it is.
- `400 validation.failed` names the field (an unknown `match`, a `pattern` over 255 bytes, a cycle of distributors), `validation.unknown-field` an unknown field, `validation.not-applicable` a topic that is a queue; `404 topic.not-found` the distributor or the destination; `409 cluster.conflict` (with `Retry-After`) while a node still runs an earlier version.
- The destination must be within the prefixes of the token too: a target outside them would let the token put messages where it cannot publish.

## Messages

### The message body

The body can have **any format** (JSON, text, binary). The body of the publish request is the **bytes**; the `Content-Type` says what they are. Taba stores the **bytes as they came** and the `Content-Type` as the immutable `contentType` metadata.

- **Without `Content-Type`**, `application/json` applies. Invalid value: `400 validation.invalid-content-type` (media type of 1 to 255 characters; parameters such as `charset` are stored).
- **Validation on publishing:** `application/json` must be valid JSON and `text/*` must be UTF-8, otherwise `400 validation.invalid-body`. For the other types there is no validation.
- **How the `body` appears on delivery** (only there; on disk the raw bytes stay):

| `contentType` | `body` in the response | `bodyEncoding` |
|---|---|---|
| `application/json` or `*/*+json` | The **native JSON**, exactly as sent | absent |
| `text/*` in UTF-8 (or without `charset`) | A **string** with the text | absent |
| Any other (includes `text/*` with another `charset`) | The bytes in **base64** | `base64` |

- **Size:** what counts are the **bytes sent** (not the base64), limited by the topic's `maxMessageBytes` (or `message.max-bytes`, 5 MB); above that, `413 message.too-large`. Base64 in the response takes about 33% more.

### `POST /topics/{topic}/messages`: publish

The node that receives is the **coordinator**: it generates the `id`, does the register + commit and answers when the **quorum** confirms ([10-publishing.md](10-publishing.md)). In **FIFO**, it forwards to the group's primary.

| Query | Req. | Description |
|---|---|---|
| `groupId` | FIFO only | Group (1 to 128, `A-Za-z0-9_-.:`). Outside FIFO, guides fair delivery |
| `deduplicationId` | no, **FIFO only** | Deduplication key in the group; without it, the SHA-256 of the body. Outside FIFO: `400 validation.not-applicable` |
| `delaySeconds` | no, **not on FIFO** | Seconds the message stays invisible from the publication, 0 to `delivery.visibility-timeout.max`. The message is born invisible (`invisibleUntil` is the publication plus the delay) and the first delivery comes after that; `deliveryCount` stays 0 until then. On a FIFO queue: `400 validation.not-applicable`. On a distributor it applies to every copy ([12-delivery.md](12-delivery.md#delayed-publication)) |
| `routingKey`, `routingHeaders` | no | On a distributor: the routing key (up to 255 bytes) and a JSON object of text headers its exact targets read ([10-publishing.md](10-publishing.md#routing-by-key)). Not stored with the message; ignored on a queue |

**Response on a queue — `PublishResponse`:**

| Field | Description |
|---|---|
| `id` | The message `id` (on a duplicate, that of the **original**) |
| `duplicate` | **FIFO only.** `true` if it repeated a publication within the deduplication window (nothing was created) |

Status: **`201`** created, **`200`** duplicate.

```bash
curl -s -i -X POST localhost:8080/topics/pedidos/messages -H 'Content-Type: application/json' -d '{"pedido":9001}'
# HTTP/1.1 201 Created
# {"id":"01a13635-a913-71b2-9b55-85517752ddbc"}

curl -s -X POST "localhost:8080/topics/ordens/messages?groupId=g1&deduplicationId=d1" -d '{"n":1}'
# {"duplicate":false,"id":"01a1363a-5434-…"}   (the repetition: {"duplicate":true,"id":"01a1363a-5434-…"} with 200)
```

**Response on a distributor — `200 DistributorPublishResponse`:** `matched` (queues that matched; zero is not an error) and `deliveries`, one item per queue with `topic` and **one** of `id` (copy created) or `error` (`{code, message}`, no status):

```json
{"deliveries":[{"id":"01a1363a-4e96-…","topic":"pedidos-eu"},
               {"error":{"code":"cluster.quorum-unavailable","message":"…"},"topic":"pedidos-us"}],"matched":2}
```

| Status | Codes | When |
|---|---|---|
| `400` | `validation.group-id-required`, `invalid-body`, `invalid-content-type`, `not-applicable`, `out-of-range`, `failed` | `groupId` missing in FIFO, body that does not match the `Content-Type`, `deduplicationId` or `delaySeconds` outside the cases they apply to, `delaySeconds` negative or above the ceiling |
| `401`/`403` | `auth.*` | Requires `publish`. On a distributor only it is checked, not the destination queues |
| `404` | `topic.not-found` | — |
| `413` | `message.too-large` | Above the topic's limit |
| `422` | `distributor.too-many-targets` | More destinations than `topics.distributor.max-targets`: refused **entirely** |
| `429` | `rate-limit.exceeded` | — |
| `502`/`504` | `forward.bad-gateway`, `forward.timeout` | Forwarding failed **after** the body was sent. **Outside FIFO it is not repeated** (it would duplicate); in FIFO it is safe to repeat |
| `503` | `cluster.quorum-unavailable`, `fifo.primary-unavailable`, `cluster.node-syncing`, `cluster.node-draining` | The message was **not accepted** |

### `GET /topics/{topic}/messages`: consume

Delivers up to `maxMessages` **ready** messages, each **invisible** for `visibilityTimeout`. Returns what is ready, **without waiting to fill** `maxMessages` (with `waitTime > 0`, it waits only for the first). **Any** `GET` counts as a consumer for the idleness of a volatile queue. No order guarantee (except in FIFO, per group). Details in [12-delivery.md](12-delivery.md).

| Query | Default | Description |
|---|---|---|
| `maxMessages` | `10` | 1 to `delivery.max-messages.max` |
| `visibilityTimeout` | `120` | 0 to `delivery.visibility-timeout.max` (s) |
| `waitTime` | `0` | **Long polling**: 0 to **20** s |
| `autoCreate` | `false` | Creates the **queue** if it does not exist; the parameters below only apply at creation (if it exists, they are ignored) |
| `volatile` | `true` | Only with `autoCreate` |
| `idleTimeout` | `600` | Only with `autoCreate` |
| `fifo` | `false` | Only with `autoCreate` |
| `tag.<key>` | — | Only with `autoCreate` |

**Response: `200 ConsumeResponse`** `{ "messages": [ Message… ] }`. **Empty list** when nothing is ready: always `200`, **never `204`**.

`Message`:

| Field | Description |
|---|---|
| `id` | GUID v7 |
| `body` | According to the `contentType` (table above) |
| `bodyEncoding` | `base64`, if applicable |
| `contentType` | The one from publishing |
| `groupId`, `deduplicationId` | If it has them |
| `receiptToken` | **Keep it:** it is required on ack and on changing the invisibility |
| `deliveryCount` | Deliveries so far (this one included) |
| `publishedAt` | Instant of publication |
| `invisibleUntil` | End of the invisibility of this delivery |
| `deadLetteredAt`, `deadLetterReason` | Only on the dead-letter |

```bash
curl -s "localhost:8080/topics/pedidos/messages?waitTime=1"
# {"messages":[{"id":"01a13635-a913-…","body":{"pedido":9001},"contentType":"application/json",
#   "receiptToken":"01a13635-aa19-…","deliveryCount":1,"publishedAt":"2026-10-13T17:00:48.787Z",
#   "invisibleUntil":"2026-10-13T17:02:49.049Z"}]}
```

Example with text and binary (verified):

```json
{"messages":[
 {"id":"…","body":"Pedido 9001 aprovado","contentType":"text/plain; charset=utf-8","receiptToken":"…",…},
 {"id":"…","body":"iVBORw0KGgo=","contentType":"image/png","bodyEncoding":"base64","receiptToken":"…",…}]}
```

| Status | Codes | When |
|---|---|---|
| `400` | `validation.out-of-range`, `reserved-name`, `invalid-name` | Parameter out of range; `autoCreate` with a name ending in `-dead-letter` |
| `401`/`403` | `auth.*` | Requires `consume`, and `create` if `autoCreate` is going to create |
| `404` | `topic.not-found` | Does not exist and no `autoCreate` |
| `409` | `topic.wrong-type` | The topic is a distributor |
| `422` | `topic.volatile-limit` | `autoCreate` limit |
| `429` | `rate-limit.exceeded` | — |
| `503` | `delivery.unavailable`, `cluster.quorum-unavailable`, `cluster.node-syncing` | **No** message captured and there was a register failure: never answers empty in that case. If at least one was captured, `200` with the ones it got |

### `PUT /topics/{topic}/messages/{id}/visibility`

Sets the invisibility deadline of a message **already delivered** (e.g. more processing time). `PUT` because the value **replaces** and repeating gives the same result. **Without** incrementing `deliveryCount`. The value is the new time **from now**, not an increment. **`0` releases the message immediately.**

| Query | Req. | Description |
|---|---|---|
| `receiptToken` | yes | The token of the **last delivery** |

Body `VisibilityRequest`: `{ "visibilityTimeout": <s> }` (0 to `delivery.visibility-timeout.max`). **`200 VisibilityResponse`:** `{ "id", "invisibleUntil" }` (with `0`, the current instant).

```bash
curl -s -X PUT "localhost:8080/topics/dl/messages/<id>/visibility?receiptToken=<token>" \
  -H 'Content-Type: application/json' -d '{"visibilityTimeout":30}'
# {"id":"01a1363d-c5cb-…","invisibleUntil":"2026-10-13T17:10:13.601Z"}
```

Errors: `400` (`required`, `out-of-range`), `404` (`topic.not-found`, `message.not-found`: already confirmed, expired by `ttl` or the topic is gone), `409 message.stale-receipt`, `429`, `503`.

### `DELETE /topics/{topic}/messages/{id}`: confirm (ack)

`?receiptToken=<token>` (required). **`204`**. Removes the message with a decision by **quorum**; a failure before the quorum **cancels** the ack and the message remains available. If the deadline expired but the message was **not yet redelivered**, the token is still valid and the ack counts.

Errors: `400 validation.required` (without `receiptToken`), `404` (nonexistent, **including a second ack** or a message expired by `ttl`), `409` (`message.stale-receipt`: it was redelivered to another; `topic.wrong-type`: distributor), `429`, `503 cluster.quorum-unavailable` (the ack was canceled).

### Messages in batch: `POST …/messages/batch`, `/ack` and `/visibility`

Three routes do the operations above for **many messages in one request**: publish, ack and change the invisibility. They are **optional**: the single routes stay the same and a client can use one or the other. Each item goes through the same path as its single call (the same checks, the same quorum, the same answer), so a batch is **not atomic**: one item that fails does not undo nor block the others. The answer is **`200 BatchResponse`** `{ "results": [ … ] }`, one result per item **in the order of the request**, each with the `status` the single call would have answered and its body (`id`, `duplicate`, `matched`/`deliveries`, `invisibleUntil`) or its `error` (`code`, `message`, `details`). Between nodes, the items of a batch travel together in the protobuf batch of the channel ([07](07-cluster.md)).

| Route | Permission | Item | Result of an item |
|---|---|---|---|
| `POST /topics/{topic}/messages/batch` | `publish` | `{ body, contentType?, bodyEncoding?, groupId?, deduplicationId?, delaySeconds?, routingKey?, routingHeaders? }` | `201` with `id`; `200` with `duplicate: true` (FIFO) or with `matched` and `deliveries` (distributor); or the error |
| `POST /topics/{topic}/messages/ack` | `consume` | `{ id, receiptToken }` | `204` with `id`; or the error (`404 message.not-found`, `409 message.stale-receipt`, `400 validation.required`) |
| `POST /topics/{topic}/messages/visibility` | `consume` | `{ id, receiptToken, visibilityTimeout }` | `200` with `id` and `invisibleUntil`; or the error |

- **The body of a publication** comes in the form the `GET` delivers it: for `application/json` (or `*/*+json`), the JSON itself, kept byte by byte; for `text/*` in UTF-8, a string; for any other type, a string in base64 with `bodyEncoding: "base64"` (which also works for JSON and text). Without `contentType`, `application/json`. What does not fit is `400 validation.invalid-body` **in that item**; a body above the topic's `maxMessageBytes` is `413 message.too-large` in that item.
- **FIFO queue:** the items of a group are published **in the order of the list**, one after the other; groups and items of other queues go at the same time. Deduplication is per item, so a repeated item answers `200` with `duplicate: true` and the `id` of the first one.
- **Delay:** `delaySeconds` is per item, as in the single call. A value above the ceiling, or on a FIFO queue, is the error of **that item** (`400`); a value that is not a non-negative integer refuses the whole request.
- **Limits:** 1 to `api.batch.max-messages` items (default **1000**; outside, `400 validation.out-of-range`) and `api.batch.max-bytes` of request (default **16 MB**; above, `413 message.too-large`, without reading the rest). The whole request is refused, before any item is applied, for a topic that does not exist (`404`), a distributor on `/ack` and `/visibility` (`409 topic.wrong-type`), a body that is not `application/json` (`415`) or a field that does not exist (`400 validation.unknown-field`).
- **Rate limit:** a batch counts as **one** call of its category, like a `GET` that delivers many messages ([14](14-security.md#rate-limit)).

```bash
curl -s localhost:8080/topics/orders/messages/batch -H 'Content-Type: application/json' \
  -d '{"messages":[{"body":{"n":1}},{"body":"hello","contentType":"text/plain"},{"body":"AAE=","bodyEncoding":"base64","contentType":"image/png"}]}'
# {"results":[{"status":201,"id":"…"},{"status":201,"id":"…"},{"status":201,"id":"…"}]}
curl -s localhost:8080/topics/orders/messages/ack -H 'Content-Type: application/json' \
  -d '{"messages":[{"id":"<id>","receiptToken":"<token>"},{"id":"<id2>","receiptToken":"old"}]}'
# {"results":[{"status":204,"id":"<id>"},{"status":409,"error":{"code":"message.stale-receipt","message":"…"}}]}
```

### Dead-letter on request: `POST …/messages/dead-letter`

Moves up to `api.batch.max-messages` delivered messages to the queue's dead-letter now ([12-delivery.md](12-delivery.md#dead-letter-on-request)). Body: `{"messages":[{"id":"…","receiptToken":"…"}],"reason":"rejected"}` (`reason` `rejected`, the default, or `max-deliveries`). One result per item, in order: `204` (moved), `404 message.not-found`, `409 message.stale-receipt` or `400 validation.required`; the items are independent. A FIFO queue or a dead-letter is `400 validation.not-applicable`, a distributor `409 topic.wrong-type`.

### `DELETE /topics/{topic}/messages`: prune (empty the queue)

Removes **every message** of the queue — visible and invisible, and the copies the replicas keep — in the **whole cluster**. Permission `manage` on the topic. The topic, its definition and its counters stay. Queues only (a distributor is `409 topic.wrong-type`).

The node that receives the call asks **every member** (itself included) to empty its own copy, all at once, under one `pruneId` (the id makes the call idempotent on each node), and waits for all of them. **It answers success only if all succeeded.** It is a rare act, so there is no retry or rollback.

```bash
curl -s -X DELETE localhost:8080/topics/orders/messages
```

**`PruneResult`**: `pruneId`, `removed` (messages removed, each counted **once**: the node that owns a message counts it, the replicas do not) and `nodes` (`nodeId` and `removed` of each).

If any node fails: `503 cluster.prune-incomplete`, naming the nodes in the message and in `details`. The queue may then be empty on some nodes only; **repeating the call is safe**. A message published while the prune runs may survive it. A node that is still synchronizing accepts its part and, at the end of the synchronization, removes again the messages from before the prune that the applied blocks and events brought back (PRB-058); what was published after the prune stays.

Errors: `403` (`auth.forbidden` with `required: "manage"`, `auth.out-of-scope`), `404 topic.not-found`, `409 topic.wrong-type`, `429`, `503`.

---

## Transactions

`POST /transactions` acknowledges messages, publishes to queues, FIFO queues, distributors and streams and commits offsets of consumer groups, **all or none**, in one call; `GET /transactions/{id}` answers what became of it for `transactions.retention`, and `GET /transactions` lists the last ones of the cluster ([55](55-transactions.md#the-list)). The body, the answers and what is guaranteed are in [55-transactions.md](55-transactions.md#one-call).

The reads of a stream take `isolation`: `committed` (the default) shows only what was committed, `uncommitted` also the records of the transactions that are open or were aborted ([55](55-transactions.md#in-a-stream)).

## Tokens

They only exist with **authentication on** and only accept the **root token**. Without authentication: `404 route.not-found`. Model and permissions in [14-security.md](14-security.md).

| Route | Does | Success |
|---|---|---|
| `POST /tokens` | Creates. Body `{name, permissions, topicPrefixes?, expiresAt?}`. The response carries the secret in **`token`** (`tb_<id>.<secret>`), **only here** | `201`, `Location: /tokens/{id}` |
| `GET /tokens` | Lists, paginated. `sort`: `id` or `createdAt` (not `name`); `name` filters by fragment. **Never returns the secret** | `200` |
| `GET /tokens/{id}` | Reads | `200` / `404 token.not-found` |
| `PATCH /tokens/{id}` | Only `name` and `expiresAt` (`null` removes the deadline). Permissions and prefixes are immutable | `200` |
| `DELETE /tokens/{id}` | Revokes (takes effect on all nodes at the commit) | `204` |

`Token`: `id`, `name`, `permissions`, `topicPrefixes`, `createdAt`, `expiresAt` (`TokenCreated` = `Token` + `token`).

Errors: `400` (`validation.*`: unknown permission, empty list, invalid prefix, `expiresAt` in the past), `401`/`403` (root only), `404`, `503` (register not confirmed). A `503 cluster.quorum-unavailable` on `POST /tokens` may come **after** the owner of the definition created the token, when its answer was lost: a plain new attempt could leave two tokens, the first one with a secret nobody has. Before trying again, look for it with `GET /tokens?name=` (a token with the same name, permissions and prefixes that was not there before the call) and revoke it, as the Terraform provider does ([40-terraform.md](40-terraform.md#tokens), PRB-107). The other routes can simply be repeated.

## Who the token is, the nodes and the statistics

Routes for **any valid token** (with authentication off, everyone). They show what a plain token may see within its scope, without being an administrator.

| Route | Answers |
|---|---|
| `GET /auth/me` | `Me`: `authEnabled`, `root`, `id` (`null` for the root token), `name`, `permissions`, `topicPrefixes`, `expiresAt`. With authentication off the caller is `open`, with every permission. A client uses it to enable or disable what it shows **before** calling |
| `GET /nodes` | `collectedAt`, `membersVersion`, `partial`, `missingNodes` and `items`: one `Node` per member — `nodeId`, `self` (it is the node that answered), `reachable`, `state` (`active`, `syncing`, `drained`...), `drainState`, `version`, `memberState`. **No addresses.** A node that left by drain shows `state: "drained"`, **in the answer of any node**: each node only remembers the departures it saw, and one that returns from a drain starts with an empty memory, so the list unites what every member knows. A drained node that came back has a new id and is no longer listed under the old one |
| `GET /stats/topics`, `/stats/topics/{topic}`, `/stats/topics/{topic}/groups` | The same DTOs and parameters as `/metrics/topics*` of the operations API ([17-operations-api.md](17-operations-api.md)), but **of the whole cluster**, with `partial` and `missingNodes`. The list only has the topics **within the token's prefixes** (as `GET /topics` does); `/stats/topics/{topic}` outside them is `403 auth.out-of-scope`. `?scope=node` gives the view of the node that answers alone |

### Probes and metrics on this port

| Route | Token | Answers |
|---|---|---|
| `GET /health/live`, `GET /health/ready` | **none** | The same `HealthResponse` as on the operations port ([17-operations-api.md](17-operations-api.md)). They need no token because the probe of an orchestrator cannot send one |
| `GET /metrics` | **any valid token** (no particular permission; `401` without one) | The Prometheus text of **the node that answers** (`Accept: application/openmetrics-text` asks for OpenMetrics), as `GET /nodes/{nodeId}/metrics` gives for a chosen node. `404 route.not-found` with `telemetry.prometheus.enabled` off |

> **Metrics and authentication, by port.** `/metrics` has no authentication on the **operations port** (default 9090), which is the door for the collectors **inside** the infrastructure: Prometheus and Telegraf scrape `:9090/metrics` with no credentials. On the **client port** (default 8080, or the value of `api.port`) the same route asks for a token, because that port is reachable from outside. Point a collector that lives outside to the client port and give it a token (`Authorization: Bearer …`); point the ones inside to the operations port. In drain the route still takes any valid token the node knows, because it describes the node itself and is never forwarded (PRB-069).

### Consolidated reads (`partial` and `missingNodes`)

`GET /nodes`, `GET /cluster/status`, `GET /cluster/backup` and `GET /stats/topics…` answer for the **whole cluster**. Each node says what **it** sees, on the cluster API ([18-cluster-api.md](18-cluster-api.md)); the node that receives the call asks every member at once (itself without the network) and joins the answers. Each call has a deadline of 5 s (fixed). A node that does not answer in time does **not** fail the read: the response is `200` and says it is incomplete.

```json
{ "partial": true, "missingNodes": [{ "nodeId": "01a1…", "reason": "timeout" }] }
```

`reason` is `timeout`, `unreachable` (no answer at all) or `error` (the node answered with an error). The numbers are then those of the nodes that **did** answer, and a client should show them with a warning and keep asking. A **write** that fails on some node is different: it is a `503` naming the nodes (the prune).

**How the topic statistics join** (a message is counted by the node that owns it, so the counts add up):

| Field | Join |
|---|---|
| counts and rates (`published`, `consumed`, `acked`, `visibleMessages`, `invisibleMessages`, `depth`, `bytes`, memory and disk...) | sum |
| `oldestMessageAt` | the oldest |
| `publishLatency`, `consumeLatency` (p50, p95, p99) | read from the **sum of the nodes' histograms** (each node sends its buckets; a node of an older version sends only its percentiles, and then the **maximum** of the nodes' applies, the cautious side) |
| `groups`, `noisyShare` | in the **list**, `groups` and the largest group are the maximum of the nodes' (a group can have messages on several nodes, so adding would count it twice): a **lower bound**; in the **detail** of one topic, exact, counted on the group lists of every node joined |
| `conditions`, `worstCondition` | evaluated again on the joined numbers |
| `memoryShare` | the topic's memory over the memory of the nodes that answered |
| `/stats/topics/{topic}/groups` | each group once, with its messages from every node |

## Cluster and nodes (`admin` permission)

The operations API ([17-operations-api.md](17-operations-api.md)) has no token and is for continuous monitoring. These routes are its copies in the client API, for a client that has one URL and one token, and they need the **`admin` permission** (or the root token): the `manage` permission is per topic, and these routes show the topology and the inside of the nodes. A token without it gets `403 auth.forbidden` with `"required": "admin"` in the body, so that the client can say what is missing. Only `POST /cluster/stop`, `POST /cluster/restore/force` and `POST /cluster/nodes/{nodeId}/exclude` ask for the root token itself (`"required": "root"`).

**The node rule** (the same as for a message). The node that receives `/nodes/{nodeId}/…` compares the `nodeId` with its own. If it **is** that node, it answers from its own data; if it is **not**, it calls the node that has the data **once**, on the cluster port (`/cluster/node-call/{path}`, members only, [18-cluster-api.md](18-cluster-api.md)), and returns the answer as it came. It never forwards a call that was already forwarded. An unknown `nodeId` is `404 node.not-found`; a node that does not answer is `502 forward.bad-gateway` (or `504 forward.timeout`) naming it, with no retry. A node that left by drain is still addressable, to return it.

| Route | Does |
|---|---|
| `GET /cluster/status` | What `GET /health/cluster` answers: the conditions and the `NodeStatus` of every node (which now carries `runtime`: `activeRequests`, `rateLimitRejected`, `channelRttP95Seconds`), with `partial` and `missingNodes`. Accepts `scope=node`. `summary` also says whether the cluster is stopped: `servingNodes` (nodes active and out of drain), `stopped` (every node that answered is in drain), and, when `stopped`, `plannedStop` and `stoppedAt` (the S3 stop list of `POST /cluster/stop`). A node in drain answers this route (and `/nodes`) itself when no other node can take the call. |
| `GET /cluster/backup` | The S3 backup state of **every** node, each as `GET /nodes/{nodeId}/backup` gives it, with `partial` and `missingNodes` (`422 backup.not-configured` without it) |
| `GET /nodes/{nodeId}/metrics` | The node's Prometheus text (what `GET /metrics` gives) |
| `GET /nodes/{nodeId}/gateways` | What the gateways of that node are and what they served (what `/node/gateways` gives): `nodeId`, `collectedAt` and `gateways`, one entry per protocol (in the order `sqs`, `sns`, `amqp`, `kafka`) with `enabled`, `port` (`null` while it is off) and the counters `connections`, `connectionsTotal`, `connectionsClosed`, `connectionsRefused`, `requests` and `errors`. `enabled` comes from the configuration of that node, so a gateway that is on and was never used answers with its counters at zero; `port` is the one the node is **listening on** (a configured `0` asks for any free port, and the answer carries the one it got). The limits of AMQP and Kafka (`max-connections`, `accept-rate`) count as `connectionsRefused` |
| `GET`, `POST`, `DELETE /nodes/{nodeId}/drain` | Status, start and return from the drain of that node: what `/node/drain` does |
| `GET /nodes/{nodeId}/backup`, `POST /nodes/{nodeId}/backup/flush` | The S3 backup of that node (`422 backup.not-configured` without it) |
| `POST /cluster/backup/flush`, `POST /cluster/stop` | The whole cluster: the same as the operations API's, here behind a token (`POST /cluster/restore/force` and `POST /cluster/stop` ask for the root token) |
| `POST /cluster/nodes/{nodeId}/exclude` | The **forced exclusion** of a node that does not answer, without a vote: what releases a cluster that lost two nodes in a row ([17-operations-api.md](17-operations-api.md#post-clusternodesnodeidexclude-forced-exclusion-of-a-node)). Root token only |

Starting or killing **processes** is not offered: it is the orchestrator's job (`drain` stops the node from receiving, and the return brings it back as a new node).

## Sources and evidence

- `http/nodes`, `http/topic_stats` (`client_routes`), `http/messages/prune.rs`, `http/topics`, `http/messages`, `http/tokens`, `http/auth`, `core/topic` (definition), `core/validation` (ranges), `core/content` (body form), `engine/topics`, `engine/messages`.
- All the examples above were run against a real node; the responses are copies.
- Use cases: UC-TOP (prune: 044 to 048; `PUT` and `ifEmpty`: 050 to 058), UC-MSG (publishing and body), UC-CNS (consumption), UC-ACK, UC-VIS, UC-AUT (tokens; 037 to 039: `required`, `auth/me`, who sees what), UC-OPS (046 to 051: the nodes and the consolidated reads; 056: the gateways of a node), UC-PAG; see [26a](26a-implemented-use-cases.md). Tests: `tests/topics.rs`, `messages.rs`, `auth.rs`, `definitions.rs`, `nodes_api.rs`, `gateway_sqs.rs`, `transactions.rs` (UC-TRX).
- History: `06a-api-cliente.md`.
