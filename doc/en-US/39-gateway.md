---
title: Gateways for the AWS SDKs and AMQP 0-9-1
summary: "The SQS, SNS and AMQP 0-9-1 gateways inside the node: an application that uses the AWS SDK points its endpoint at a Taba port and keeps its code. What is supported (standard and FIFO queues, JSON and Query protocols, SNS topics that publish to queues, SigV4), how a call becomes a call to the client API, how the credentials file and the permissions work, where the message attributes live, how a topic and a subscription are stored, and every difference from SQS and SNS that the application must know; and the AMQP 0-9-1 gateway for RabbitMQ clients: the token as password, names, the tabaAmqp envelope, exchanges as distributors with exact targets, pushed consumption by the stream core, what is refused, dead-letter, order and check-amqp."
type: guide
status: partial
verified-on: 2026-12-02 @ f13faa3
sources: [crates/taba-node/src/gateway/mod.rs, crates/taba-node/src/gateway/backend/mod.rs, crates/taba-node/src/gateway/aws/envelope/mod.rs, crates/taba-node/src/gateway/aws/naming/mod.rs, crates/taba-node/src/gateway/aws/sigv4/mod.rs, crates/taba-node/src/gateway/aws/credentials/mod.rs, crates/taba-node/src/gateway/aws/errors/mod.rs, crates/taba-node/src/gateway/sqs/mod.rs, crates/taba-node/src/gateway/sqs/queues/mod.rs, crates/taba-node/src/gateway/sqs/messages/mod.rs, crates/taba-node/src/gateway/dispatch/mod.rs, crates/taba-node/src/gateway/sns/mod.rs, crates/taba-node/src/gateway/sns/protocol/mod.rs, crates/taba-node/src/gateway/sns/topics/mod.rs, crates/taba-node/src/gateway/sns/publish/mod.rs, crates/taba-node/src/gateway/sns/subscriptions/mod.rs, crates/taba-node/src/gateway/aws/auth/mod.rs, crates/taba-node/src/gateway/connection/mod.rs, crates/taba-node/src/gateway/connection/auth/mod.rs, crates/taba-node/src/gateway/connection/session/mod.rs, crates/taba-node/src/gateway/routing/mod.rs, crates/taba-node/src/gateway/amqp/mod.rs, crates/taba-node/src/gateway/amqp/codec/mod.rs, crates/taba-node/src/gateway/amqp/connection/mod.rs, crates/taba-node/src/gateway/amqp/naming/mod.rs, crates/taba-node/src/gateway/amqp/message/mod.rs, crates/taba-node/src/gateway/amqp/resources/mod.rs, crates/taba-node/src/gateway/amqp/check/mod.rs, crates/taba-node/tests/gateway_sqs.rs, crates/taba-node/tests/gateway_sns.rs, crates/taba-node/tests/gateway_amqp.rs, connectors/gateway-contract/README.md, connectors/gateway-contract-broker/README.md]
---

# Gateways for the AWS SDKs and AMQP 0-9-1

> Read first: [16-client-api.md](16-client-api.md) and [14-security.md](14-security.md).

An application that already sends to and reads from Amazon SQS, or publishes to Amazon SNS topics that feed SQS queues, can use Taba **without changing its code**: it points the endpoint of the SDK (`AWS_ENDPOINT_URL_SQS` and `AWS_ENDPOINT_URL_SNS`, or the endpoint parameter of the client) at the gateway of a Taba node. The gateway is part of the node and of its image; it is **off by default** and SQS and SNS are served on **one port** (`gateway.aws.port`, 9324), each turned on by its own key ([22-configuration.md](22-configuration.md#gateway-for-the-aws-sdks)).

**Status.** Today the gateway serves **standard and FIFO SQS queues**, **SNS topics that publish to SQS queues** and the **AMQP 0-9-1** protocol of RabbitMQ clients, on its own port ([below](#amqp-0-9-1)).

## How a call is served

```
AWS SDK (SQS) ──JSON or Query──┐
AWS SDK (SNS) ──Query───────────┴▶ gateway.aws.port ──▶ gateway/dispatch ──▶ gateway/sqs ┐
                                                                                   └─▶ gateway/sns ┴─▶ client API (in the process) ──▶ node engine
```

1. The port hands the request to SQS or to SNS by the **service in the credential scope** of the signature (`.../us-east-1/sns/aws4_request`), or by the `X-Amz-Target: AmazonSQS.<Action>` header, or, for an unsigned call (only with the Taba authentication off), by the `Action` of the form. A protocol that is off answers `404` with the key that turns it on. Then the protocol reads the request, checks the signature (below) and decodes it. In SQS the **JSON** protocol (`X-Amz-Target: AmazonSQS.<Action>`, current SDKs) and the **Query** protocol (a form, XML answers, older SDKs) are both served. SNS only has the Query protocol.
2. Each SQS action becomes one or a few calls to the client API, made **in the process** against the same router of `api.port`, with the token of the access key. So authentication, permissions and prefixes of the token, rate limit, drain (a draining node forwards the call to another node, or answers `ServiceUnavailable`), metrics and replication are the ones of every other client. The rate limit still counts by the real client IP (the connection address and the `X-Forwarded-For` of the proxy are passed on).
3. The answer is written in the protocol the client used, with the error codes of AWS.

The gateway keeps **no state**: every node sees the same queues and topics, because they are Taba queues and distributors.

## What is supported

| Area | Supported |
|---|---|
| Queues | `CreateQueue`, `DeleteQueue`, `GetQueueUrl`, `ListQueues` (prefix, `MaxResults`, `NextToken`), `PurgeQueue` |
| Attributes and tags | `GetQueueAttributes`, `SetQueueAttributes`, `TagQueue`, `UntagQueue`, `ListQueueTags` |
| Messages | `SendMessage`, `SendMessageBatch`, `ReceiveMessage` (long polling, up to 10), `DeleteMessage`, `DeleteMessageBatch`, `ChangeMessageVisibility`, `ChangeMessageVisibilityBatch` |
| Message features | `MessageAttributes` (String, Number, Binary) with `MD5OfMessageAttributes`, `MD5OfMessageBody`, `DelaySeconds` per message and per queue (standard queues), `ApproximateReceiveCount`, `SentTimestamp`, `SenderId` |
| FIFO queues | `.fifo` names with `FifoQueue=true`, `MessageGroupId`, `MessageDeduplicationId`, `ContentBasedDeduplication`, `SequenceNumber`, `MessageGroupId` and `MessageDeduplicationId` back on receive, a dead-letter queue named in the `RedrivePolicy` |
| Not supported (clear error) | `AddPermission`, `RemovePermission`, the message move tasks, `DelaySeconds` above 0 on a FIFO queue, a dead-letter queue shared by several source queues |
| SNS topics | `CreateTopic` (again with the same name answers the same ARN), `DeleteTopic`, `ListTopics`, `GetTopicAttributes`, `SetTopicAttributes`, `TagResource`, `UntagResource`, `ListTagsForResource` |
| SNS subscriptions | `Subscribe` with protocol `sqs`, `Unsubscribe`, `ListSubscriptions`, `ListSubscriptionsByTopic`, `GetSubscriptionAttributes`, `SetSubscriptionAttributes` |
| SNS publishing | `Publish`, `PublishBatch` (up to 10), `Subject`, `MessageAttributes` (String, Number, Binary), `MessageStructure=json` |
| SNS not supported (clear error) | `RawMessageDelivery=true`, `FilterPolicy` and `FilterPolicyScope`, `DeliveryPolicy` and the `RedrivePolicy` of a subscription, FIFO topics (`.fifo`, `FifoTopic`), the protocols `http`, `https`, `email`, `email-json`, `sms`, `lambda`, `application` and `firehose`, SMS and mobile push (`PhoneNumber`, `TargetArn`, platform applications), `ConfirmSubscription`, `AddPermission`, `RemovePermission`, the data protection policies |
| Accepted and ignored | The queue `Policy` (an SNS subscription always writes it), `SqsManagedSseEnabled`, `KmsMasterKeyId`, `KmsDataKeyReusePeriodSeconds`, `DeduplicationScope`, `FifoThroughputLimit`, `ReceiveRequestAttemptId`; `ListDeadLetterSourceQueues` answers an empty list; the `DisplayName` and the `Policy` of an SNS topic |

## The access keys

SigV4 never sends the secret, so the node cannot check a signature with the hash that a Taba token keeps. The gateway reads a **credentials file** (`gateway.aws.credentials-file`) that maps each `accessKeyId` to its `secret` and to the Taba `token` whose permissions and prefixes apply:

```json
{ "AKIAEXAMPLE": { "secret": "wJalrXUtnFEMI...", "token": "tb_1a2b3c.xxxxxxxxxxxx" } }
```

- The file is mounted as a secret on every node and read again every `auth.reload-interval`. A file that is invalid when the node starts stops the start; one that becomes invalid later is ignored and the previous keys keep applying.
- The signature must be fresh (15 minutes either way), must cover the body, and must name the service it is for (`sqs` or `sns`, which is also what routes it; the same file serves both). A wrong secret is `SignatureDoesNotMatch`, an unknown key `InvalidClientTokenId`, a missing signature `MissingAuthenticationToken`, an old one `RequestExpired`.
- The permissions of the token decide what the key may do (`create` to create queues, `publish` to send, `consume` to receive, delete and hide, `manage` to delete and purge); a refusal is `AccessDenied` (`AuthorizationError` in SNS). A token with topic prefixes confines the key to those queues, and `ListQueues` shows only them. In SNS the same permissions apply to the topic: `create` to create it, `manage` to delete it, subscribe and unsubscribe, `publish` to publish; a subscription also needs the prefix of the queue to be inside the prefixes of the token, and `ListTopics` shows only the topics the token reaches.
- **With the Taba authentication off** no file is needed, any credential is accepted and no signature is checked (the node warns at the start).
- **With the authentication on and no keys** every call is refused (the node warns at the start).
- Temporary credentials of an IAM role cannot be checked without AWS: the application needs static keys.

**The Compose example.** `docker compose up -d` starts the cluster with both gateways **on** (port `9324` on HAProxy, for SQS and SNS) and a demo access key: the `init` service writes `aws-credentials.json` to the `secrets` volume with the key `taba` / secret `taba-secret`, which acts with the **root token**. It is only for trying Taba; for anything real replace the file with the keys of your applications, each mapped to a token of its own. `TABA_GATEWAY_SQS_ENABLED=false` and `TABA_GATEWAY_SNS_ENABLED=false` turn them off. The node default does not change: off.

## How a queue is stored

A queue is a Taba queue with the **same name**, so a native client reaches the same messages by the same name. A **FIFO** queue is the Taba FIFO queue (`fifo: true`) of the name **without** `.fifo`: `orders.fifo` is the topic `orders`, because a topic name cannot hold a dot. The name says the kind, so a standard `orders` and a FIFO `orders.fifo` cannot exist together (the second `CreateQueue` is `QueueNameExists`) and each name only finds the queue of its own kind.

| SQS | In Taba |
|---|---|
| `MessageRetentionPeriod` | `ttl` of the queue |
| `MaximumMessageSize` | `maxMessageBytes` |
| `RedrivePolicy` (`maxReceiveCount`) | `maxDeliveries`; the dead letters are kept by Taba in `<topic>-dead-letter`, and the queue named in `deadLetterTargetArn` is an alias of it (below) |
| `FifoQueue` | `fifo` of the queue, from the `.fifo` name; it cannot be changed |
| `ContentBasedDeduplication` | The tag `sqs.cbd` |
| `VisibilityTimeout`, `DelaySeconds`, `ReceiveMessageWaitTimeSeconds` | Tags `sqs.vt`, `sqs.delay`, `sqs.wait`, which the tag actions never show |
| Queue tags | Tags of the queue (see the limits below) |
| `ApproximateNumberOfMessages*` | `GET /stats/topics/{queue}` |
| `MessageGroupId`, `MessageDeduplicationId` | `groupId`, `deduplicationId` of the message |
| `SequenceNumber` | The message `id` (a UUID that grows inside each group) as a decimal number |
| `QueueUrl` | `<gateway.sqs.public-url or Host>/000000000000/<name>` |
| `QueueArn` | `arn:aws:sqs:<region of the signature>:000000000000:<name>` |

**The dead-letter queue.** Taba keeps the dead letters of `orders` in `orders-dead-letter`, one per source queue, but an SQS application creates its own dead-letter queue and names it in the `RedrivePolicy`. The gateway makes that queue an **alias**: it marks it (tag `sqs.dlqof`) as the dead-letter queue of `orders`, and every action on it (receive, delete, counts, purge) goes to `orders-dead-letter`; `orders` keeps the name in the tag `sqs.dlq` to show it back in its `RedrivePolicy`. The queue must exist, be of the same kind as the source (FIFO with FIFO) and not be the dead-letter queue of another source (`UnsupportedOperation`). Deleting the source frees it. The messages of the alias queue are not FIFO in Taba, so the order of a FIFO queue is lost in its dead-letter queue.

**The group and the deduplication id.** SQS accepts more punctuation than Taba in `MessageGroupId` and `MessageDeduplicationId`. One made of `A-Za-z0-9_-.:` goes as it is; another goes as `h.` and 40 hexadecimal digits of its SHA-256, and the message is stored as an envelope that keeps the original, which the receive gives back. With `ContentBasedDeduplication` and no `MessageDeduplicationId`, the deduplication id is the SHA-256 of the body.

The defaults of a queue (visibility, delay, wait) are remembered by the gateway for 2 seconds: a change through the gateway is seen at once, one through the native API or another node within that time.

**The message.** The body of a message sent without attributes is stored **as it is**, as `text/plain`: a native consumer reads exactly what the application sent, and what a native client publishes is received through SQS. With attributes the message is stored as JSON, `{"tabaSqs":1,"body":"...","attributes":{"name":{"type":"String","value":"..."}}}`, which a native consumer can read and recognise by `tabaSqs`. The server and the formats on disk do not change. The `ReceiptHandle` is `base64url("<id>:<receiptToken>")`, so deleting or hiding a message needs no state.

## SNS: topics and subscriptions

SNS delivers a publication to every queue subscribed to the topic. Taba already has that: the **distributor**, a topic that holds no messages and copies each publication to its **exact targets** ([09-topics.md](09-topics.md#exact-targets-of-a-distributor)) and to the queues whose name starts with one of its prefixes, on every node. So the gateway does no fan-out and keeps no state:

| SNS | In Taba |
|---|---|
| Topic | A distributor with the same name, made by `CreateTopic`. The name is a Taba topic name: letters, digits, `-` and `_`, up to 100 characters, not ending in `-dead-letter` |
| `TopicArn` | `arn:aws:sns:<region of the signature>:000000000000:<name>` |
| Subscription of a queue | An exact target of the distributor, `match: all`, with the name of the queue (without `.fifo`): it reaches that queue and no other. While a node of an earlier version is in the cluster (the target is refused with `409`), and for subscriptions made by earlier versions, it is a prefix with the name of the queue; both kinds are listed, counted and removed |
| `SubscriptionArn` | The `TopicArn` and the name of the queue: `arn:aws:sns:<region>:000000000000:<topic>:<queue>`. It is made from the two names, so it needs no state, and it is always confirmed (never pending) |
| `Endpoint` of the subscription | The ARN of the queue (`arn:aws:sqs:...:<queue>`). The queue must exist, be an SQS queue of this gateway and, for `.fifo`, be FIFO |
| Topic tags | Tags of the distributor (same limits as the queue tags) |
| `Publish` | One publication to the distributor; the node makes the copies |
| `GetTopicAttributes` | `TopicArn`, `Owner`, `DisplayName`, `SubscriptionsConfirmed` (the number of subscriptions), `SubscriptionsPending` and `SubscriptionsDeleted` (0) |

`Subscribe` is idempotent (the same queue gives the same ARN), a subscription counts only for the publications **after** it (the distributor applies a change from its commit), a topic holds up to **20** subscriptions (`SubscriptionLimitExceeded`); each `Subscribe` and `Unsubscribe` is one change of the targets, applied by the owner of the definition, so two at the same instant never lose one another, and `DeleteTopic` and `Unsubscribe` are idempotent. A topic is also a distributor for the native API: a prefix added with `PATCH /topics/{topic}` is a subscription for SNS, and what a native client publishes to it reaches the queues without the SNS envelope.

**The notification.** The queue receives what SNS delivers when `RawMessageDelivery` is off, as the text of a JSON document stored as `text/plain`:

```json
{"Type":"Notification","MessageId":"...","TopicArn":"arn:aws:sns:us-east-1:000000000000:orders","Subject":"...","Message":"...","Timestamp":"2026-11-04T10:00:00.000Z","MessageAttributes":{"color":{"Type":"String","Value":"blue"}}}
```

`Subject` and `MessageAttributes` appear only when the publication has them. The `MessageId` is made by the gateway before the publication, because the copies are different Taba messages and the publisher needs the one id that is in all of them. The fields of the signature (`Signature`, `SigningCertURL`, `UnsubscribeURL`) are **not** there: there is no certificate of AWS to sign with, so an application that verifies the signature of a notification fails. `MessageStructure=json` is read: the queue gets the `sqs` text of the message, or the `default` (the key `default` is required, as in SNS).

**What is refused, never accepted and ignored.** The distributor copies and does nothing else, so what would need more is an error that names it: `RawMessageDelivery=true` (the queue always gets the notification, with the message in its `Message` field; an application that reads the raw body has to read that field to migrate), `FilterPolicy` (accepting it would deliver everything), any protocol but `sqs`, FIFO topics (the distributor is not FIFO), `MessageGroupId` and `MessageDeduplicationId` on a publication, and the attributes of a topic or subscription not listed above. `DisplayName` and `Policy` of a topic are accepted and have no effect (SMS and e-mail are not delivered, and Taba applies no policy; the SQS side does the same with the policy of a queue).

**A failed copy.** If the node refuses the publication (more destinations than `topics.distributor.max-targets`) nothing is copied and the call fails. If only some copies fail the call answers `InternalError` (a receiver fault, so the SDK repeats it) and the queues that had the copy get a duplicate, which "at least once" allows. `PublishBatch` publishes each entry on its own (up to 10, one publication each) and answers which ones failed.

## Differences from SQS

| Subject | SQS | Taba gateway |
|---|---|---|
| Queue names | Up to 80 characters, `.fifo` for FIFO | The same; a name ending in `-dead-letter` (before `.fifo`) is refused (it belongs to Taba); `orders` and `orders.fifo` are the same topic, so only one of them exists |
| Tags | Free keys and values | Keys of 1 to 64 and values of up to 128 characters of `A-Za-z0-9_-.:`; up to 20 tags per queue, three of them used by the gateway when the queue sets the three attributes above; the prefix `sqs.` is reserved |
| Delayed messages in the counts | `ApproximateNumberOfMessagesDelayed` | They count as not visible (PRB-093); `Delayed` is always 0 |
| `MessageRetentionPeriod` default | 4 days | The node default (14 days) while the queue does not set it |
| Without a `RedrivePolicy` | No limit of receives | `maxDeliveries` of the node (10 by default); after it the message goes to `<name>-dead-letter` |
| `ReceiveMessage` of the same message | `ApproximateFirstReceiveTimestamp` | Not returned |
| `ReceiveRequestAttemptId`, `MessageGroupId` and `MessageDeduplicationId` on a standard queue | Used on FIFO | Ignored |
| Deduplication on a FIFO queue | The id counts in the whole queue (by default) for 5 minutes | The id counts **inside the group** for `fifo.dedup.window` (5 minutes by default): the same id in two groups is two messages |
| Receiving from a FIFO queue | Several messages of the same group in one call | One message per group in flight: the next of a group is delivered after the delete of the previous. `MaxNumberOfMessages` gives messages of different groups |
| `DelaySeconds` on a FIFO queue | Allowed on the queue; on a message, only 0 | Taba has no delay on a FIFO queue: a message with `DelaySeconds` above 0 is `InvalidParameterValue` and the queue attribute must be 0 (`UnsupportedOperation`). `DelaySeconds=0` on a message, in a single send or in a batch, is accepted as on AWS: SDKs such as the .NET one send the field whenever the application sets it, even to 0 |
| A FIFO send without a deduplication id | `InvalidParameterValue` unless the queue has `ContentBasedDeduplication` | The same; without a `MessageGroupId`, `MissingParameter` |
| Dead-letter queue | Any queue of the same kind, shared by many sources | One per source queue, created by you and aliased (above) |
| Errors | `QueueDoesNotExist` with `AWS.SimpleQueueService.NonExistentQueue` | Both names, as AWS: the JSON protocol sends the first in `__type` and the second in `x-amzn-query-error`; the Query protocol sends the second |
| Rate limit | Per account | The `ratelimit.*` of the node, per key; `ThrottlingException` / `RequestThrottled` |
| Node in drain | n/a | The call is forwarded to another node; with none, `ServiceUnavailable` with `Retry-After` (a receiver fault, so the SDK retries) |

### Differences from SNS

| Subject | SNS | Taba gateway |
|---|---|---|
| Names | A topic and a queue may share a name | They share the Taba name space: a topic `orders` and a queue `orders` cannot both exist (PRB-098); `CreateTopic` on a queue name is `InvalidParameter` |
| Subscriptions per topic | Millions | 20 (`SubscriptionLimitExceeded`) |
| Subscribers | HTTP, e-mail, SMS, Lambda, SQS, ... | Only SQS queues of this gateway, which must exist when subscribing |
| Delivery to a queue | The notification, or the raw message with `RawMessageDelivery` | Always the notification (`RawMessageDelivery=true` is refused) |
| Signature of the notification | Signed by AWS | Not signed |
| `FilterPolicy` | Filters by subscription | Refused |
| FIFO topics | `.fifo` | Refused (PRB-100) |
| `PublishBatch` | One request | One publication per entry, so each entry counts for the rate limit |
| Message size | 256 KiB | The same; the sum of a batch too |
| Errors | `NotFound`, `InvalidParameter`, `AuthorizationError`, `Throttled` | The same codes, in the XML of the Query protocol |

## AMQP 0-9-1

An application written for a RabbitMQ client (AMQP 0-9-1: `RabbitMQ.Client`, `amqp-client`, `pika`, `amqplib`, `amqp091-go`, `lapin`, and the frameworks on top of them) can use Taba **without changing its code**: it points its connection URI at the AMQP port of a Taba node. The gateway is part of the node, **off by default** (`gateway.amqp.enabled`, port `gateway.amqp.port`, 5672; keys in [22-configuration.md](22-configuration.md#amqp-0-9-1-gateway)). It is not a separate instance: the same process serves the client API, the AWS gateway and the AMQP port.

```
amqp://any-user:<Taba token>@taba.example.com:5672/
```

**The profile it serves:** work queues (the default exchange), `fanout`, routing by key (`direct`, `topic`, `headers`, `exchange.bind`), dead-letter and TTL, with publisher confirms, `basic.qos`, `basic.get` and `basic.consume`. What has no faithful translation (strict order, priorities, streams, direct reply-to, transactions) is **refused when it is declared**, with a message that names the argument: failing at start is better than degrading in production.

### How a connection is served

```
RabbitMQ client ──AMQP 0-9-1──▶ gateway.amqp.port ──▶ gateway/connection (listener, limits, TLS, drain)
                                                        └─▶ gateway/amqp (codec, channels, translation)
                                                              ├─▶ client API (in the process): declarations, publications, acks
                                                              └─▶ stream core (engine/stream): pushed deliveries
```

- **The password is a Taba token**, read from `PLAIN` or `AMQPLAIN`; the user name is ignored and there is no credentials file. The token is checked with `GET /auth/me` when the connection opens (a bad one is `403 ACCESS_REFUSED`), and its permissions and topic prefixes apply to everything the connection does: `create` to declare, `publish` to publish, `consume` to read and acknowledge, `manage` to delete, purge and bind. A refusal closes the channel with `403`.
- **The only virtual host is `/`.** Another answers `530 NOT_ALLOWED` and closes the connection.
- **A revoked token closes the connection.** The identity is checked again every 30 seconds; when the token was removed or no longer authenticates, the connection closes with `320 CONNECTION_FORCED`.
- **TLS:** as with the other ports, the recommended place is the load balancer, because the token travels in the AMQP handshake. The node can also serve AMQPS itself on `gateway.amqp.tls-port` (5671), which opens only when `gateway.amqp.tls.cert-file` and `gateway.amqp.tls.key-file` are set; the certificate is read when the node starts.
- **Declarations and publications are calls to the client API, made in the process** with the token of the connection, like the AWS gateway; so the rate limit, the drain forwarding and the metrics are the ones of every client. **Pushed deliveries do not go through the router:** each connection has a session of the stream core ([12-delivery.md](12-delivery.md#pushed-delivery-the-stream-core)), and the gateway checks the permission and the prefix when the consumer subscribes.
- **Publications go in batches (D265).** The publications that arrive together for one target are one `POST …/messages/batch` (up to 100), with up to 8 batches in flight per connection, each in a task of its own; the confirms and the `basic.return`s go out in the order of publication, and any other method waits for the publications before it (a `basic.get` right after a `basic.publish` finds the message). Acknowledgements that arrive together are one batch call too. One connection publishing with confirms reaches about 21,000 msg/s on one 4-core node ([38-benchmarks.md](38-benchmarks.md#results)).
- **Limits per node:** `gateway.amqp.max-connections` (10000) and `gateway.amqp.accept-rate` (200 new connections per second); above them a connection is refused (`taba.gateway.connection.refused`). `gateway.amqp.heartbeat` (60 s) is proposed in `connection.tune`; a connection silent for two heartbeats is closed.
- **Drain:** a node that drains closes every AMQP connection with `connection.close 320`; what was not acknowledged goes back to the queue at once, and the client reconnects to another node (through the load balancer). The events `taba.gateway.connection.opened`, `.closed` and `.refused` are in [13-observability.md](13-observability.md).

### Names

| AMQP | In Taba |
|---|---|
| Queue whose name is a valid topic name | A queue with the same name |
| Queue with dots (`orders.created`) | `orders_created` |
| Any other name (over 100 characters, other symbols) | A derived name, readable part plus a hash |
| Exchange `E` | The distributor `E-exchange` (dots become underscores, the same rule after that) |
| Server-named queue (`queue.declare` with an empty name) | `amq.gen-…`: volatile, owned by the connection and deleted when it closes |

The original name stays in the tag `amqp.name` (or `h:` plus a hash, when it does not fit a tag); the arguments of the declaration in `amqp.args`; an exchange has `amqp.exchange` and `amqp.type`. The `amqp.*` tags are reserved, like `sqs.*`. Two AMQP names that become the same topic: the second declaration is refused with `406 PRECONDITION_FAILED`, they are never merged. A Taba queue created by the native API is seen by AMQP with its own name; a FIFO queue looks like an ordinary one (a FIFO queue cannot be declared by AMQP).

### Messages

A Taba message has a body, a `contentType` and, on a FIFO queue, a group and a deduplication id ([10-publishing.md](10-publishing.md)); AMQP has properties and headers. So:

- **A message with no `content_type`, no headers and no other property, published to the default exchange,** is stored **as it is**: the body exact, `contentType` `text/plain; amqp=none` (a UTF-8 body) or `application/octet-stream; amqp=none`. A native consumer reads exactly what was published, and the `amqp=none` tells the gateway to give back no `content_type`.
- **Any other message** goes in the **`tabaAmqp` envelope**, a JSON body (`application/json`) with the body (text, or base64 when it is not UTF-8), the properties (`content_type`, `content_encoding`, `correlation_id`, `reply_to`, `expiration`, `message_id`, `timestamp`, `type`, `app_id`), the headers with the type of every field (integers of each size, floats, decimals, timestamps, nested tables and arrays) and the exchange and routing key of the publication. AMQP gets everything back exactly; a native consumer reads the envelope. Almost every framework sets headers, so in practice most messages have the envelope.
- **Ignored:** `delivery_mode` (Taba always stores and replicates), `priority`, `user_id`.
- **`expiration` per message:** kept in the envelope; a message that expired before it is delivered is acknowledged by the gateway instead of delivered.
- `redelivered` is `deliveryCount > 1`.

### Exchanges and bindings

| Exchange | In Taba |
|---|---|
| Default (`""`), the routing key is the queue | A publication straight to the queue's topic. A queue that does not exist: the message is dropped and confirmed; with `mandatory`, it comes back with `basic.return 312 NO_ROUTE` |
| `amq.direct`, `amq.fanout`, `amq.topic`, `amq.headers`, `amq.match` | Exist from the start (created on first use); `amq.*` cannot be declared |
| `fanout`, `direct`, `topic`, `headers` | A distributor; `queue.bind` adds an **exact target** with `match` `all`, `exact`, `topic` or `headers` ([09-topics.md](09-topics.md#exact-targets-of-a-distributor)); `queue.unbind` removes it |
| `exchange.bind` | A target that is another distributor (cycles refused, at most 8 levels) |
| Plugin types (`x-delayed-message`, `x-consistent-hash`, ...), `alternate-exchange` | Refused, `406` |

The publication to a distributor carries the routing key (and the headers, for `match: headers`), which only choose the targets and are not stored ([10-publishing.md](10-publishing.md#routing-by-key)). A publication that matches no queue is dropped and confirmed, or returned with `mandatory`, as RabbitMQ. Targets need every node on this version ([09-topics.md](09-topics.md#exact-targets-of-a-distributor)): during a rolling upgrade, a `queue.bind` to an exchange other than the default is refused.

### Consuming and acknowledging

| AMQP | In Taba |
|---|---|
| `basic.get` | One `GET …/messages` with `maxMessages=1`, `waitTime=0`; empty is `get-empty` |
| `basic.consume` | A subscription of the connection's stream session; each delivery becomes `basic.deliver` |
| `basic.qos` (per consumer or `global`) | The credit of the subscription; `0` means `gateway.amqp.prefetch-max` (1000). In flight per connection: at most `gateway.amqp.max-inflight` (10000) |
| `basic.ack` (`multiple`) | Acks in batch |
| `basic.nack` / `basic.reject` with requeue | Visibility `0` in batch: the message is ready again at once |
| `basic.nack` / `basic.reject` without requeue | To the dead-letter (below), or dropped when the queue has none |
| A message not acknowledged | Its visibility (30 s) is renewed while the consumer holds it, up to `gateway.amqp.consumer-timeout` (30 min); then the channel closes with `406 PRECONDITION_FAILED`, as RabbitMQ's `consumer_timeout` |
| `basic.cancel`, a channel or the connection closed | Everything not acknowledged goes back at once, as redelivered |
| `channel.flow` | Pauses the deliveries of the channel |
| `basic.recover` | Gives back what the channel did not acknowledge |
| Publisher confirms (`confirm.select`) | `basic.ack` when the node stored the message, `basic.nack` when it failed |

### Declarations

| Argument or flag | Taba |
|---|---|
| `durable`, `x-queue-type: classic` or `quorum` | Accepted: a Taba queue is always stored and replicated |
| `x-queue-type: stream` | Refused (`406`): Taba does not read history again |
| `x-delivery-limit` N | `maxDeliveries` N+1, up to 999. **Without it, 1000** (RabbitMQ 4 quorum queues have 20) |
| `x-message-ttl` | The queue's `ttl`, rounded up to seconds, from 60 s to 365 days; below 60 s it is refused |
| `x-expires`, `auto-delete` | A volatile queue, idle time at least 60 s |
| `exclusive` with a server-generated name | A volatile queue of the connection, deleted when it closes |
| `exclusive` with a name | Refused (`406`) |
| `x-dead-letter-exchange` `""` with `x-dead-letter-routing-key` naming a queue | The dead-letter alias (below) |
| Any other `x-dead-letter-exchange` | Refused (`406`) |
| `x-max-priority`, `x-max-length`, `x-max-length-bytes`, `x-overflow`, `x-single-active-consumer`, `x-dead-letter-strategy` | Refused (`406`) |
| Redeclared with other flags or arguments | `406 PRECONDITION_FAILED`, as RabbitMQ |
| `tx.select`, `amq.rabbitmq.reply-to` | `540 NOT_IMPLEMENTED`, closes the connection; a server-named queue serves the classic RPC |

The counts of `queue.declare-ok` are approximate: the messages come from the queue's statistics, the consumers are the ones on the node of the connection.

### Dead-letter

Taba sends a message to `{queue}-dead-letter` when it passes `maxDeliveries`, and now also when the consumer asks ([12-delivery.md](12-delivery.md#dead-letter-on-request)). A queue declared with `x-dead-letter-exchange: ""` and `x-dead-letter-routing-key: Q` makes `Q` an **alias** of its dead-letter: the rejected messages (`reject`/`nack` without requeue, reason `rejected`) and the ones over the limit (reason `delivery_limit`) are read from `Q`, with the `x-death` header and `x-first-death-*` built from where and why they went. `Q` **must be declared before** the source queue; one source per dead-letter queue. An expired message (`x-message-ttl`) is deleted, never dead-lettered.

### Order

**A Taba queue does not keep the order of a RabbitMQ queue.** The messages are spread over the ring and the delivery alternates on purpose ([12-delivery.md](12-delivery.md)); an application that depends on order processes in the wrong order, without any error. A FIFO queue keeps the order per group but has one message in flight per group, so a consumer that waits for N messages to `ack multiple` would wait for ever. An application with one consumer and `prefetch 1` is a common sign of depending on order: check it before migrating.

### Differences from RabbitMQ

| | RabbitMQ | Taba |
|---|---|---|
| Users and virtual hosts | Users with passwords, many vhosts | The password is a token; only `/` |
| Order of a queue | Kept, except requeue and concurrent consumers | Not kept (above) |
| Default delivery limit | 20 (quorum, 4.x) | 1000 |
| Dead-letter | Any exchange, on reject, expiry and overflow | One queue, on reject and over the limit; expiry deletes |
| Policies | Apply arguments to queues by pattern | Not read: declare the arguments |
| Priorities, streams, length limits, transactions, direct reply-to | Supported | Refused |
| `queue.declare-ok` counts | Exact | Approximate |

### Known limits of the AMQP gateway

Each one is open in the pending items ([31-pending-items.md](31-pending-items.md#amqp-0-9-1-gateway-new-problems-and-limits)):

- The deliveries of a consumer do not count for the rate limit (PRB-115), nor as use of a volatile queue (PRB-120): declare a queue consumed for a long time without `x-expires`.
- A revoked token keeps its connection for up to 30 seconds (PRB-116); a renewed AMQPS certificate needs a restart of the node (PRB-117).
- A dead-letter queue is declared before its source and serves one source (PRB-119).
- The ceilings of `gateway.amqp.*` are first values (PRB-121), and a message published through SQS is read through AMQP with the SQS envelope as its body (PRB-122).

### Before migrating: check-amqp

`taba gateway check-amqp <definitions.json>` reads the definitions a RabbitMQ exported (`rabbitmqctl export_definitions`, or the management UI) and applies the rules of the gateway to them: it prints as **errors** what the gateway would refuse (queue arguments, exchange types, bindings, a dead-letter queue missing from the file, two queues stored as the same topic, a virtual host other than `/`) and as **warnings** what works differently (no `x-delivery-limit`, `x-message-ttl`, policies, order). It exits with `1` when there is an error and `2` when the file cannot be read. It needs no node; `TABA_TOPICS_DEAD_LETTER_SUFFIX` gives the suffix of the cluster when it is not the default.

### The Compose example and Kubernetes

`docker compose up -d` starts the cluster with AMQP **on**, port `5672` on HAProxy (a `mode tcp` frontend whose timeouts are above the heartbeat): `amqp://any-user:<root token>@localhost:5672/`, the root token being in the `secrets` volume. It is only for trying Taba. In the Helm chart, `gateway.amqp.enabled` opens the port on the pods and creates the Service `<release>-amqp`, with its own type, annotations and source ranges (TCP does not go through the Ingress), and `gateway.amqp.tls.secretName` turns on AMQPS on the node ([34-helm-chart.md](34-helm-chart.md)).

## Tests

The native AWS SDKs of six languages (C#, Java v1 and v2, Rust, Go, Python, Node.js; a current and an older Query-protocol version of each) run the same scenario files against the gateway, and against emulators to prove the scenarios right: [connectors/gateway-contract/README.md](../../connectors/gateway-contract/README.md). The native AMQP 0-9-1 clients of six languages (C#, Java, Rust, Go, Python, Node.js; a current and an older version where both are in use) run the same AMQP scenarios against the gateway and against the real RabbitMQ (3.13 and 4.x), which proves the scenarios right: [connectors/gateway-contract-broker/README.md](../../connectors/gateway-contract-broker/README.md). The node's own tests are in `crates/taba-node/src/gateway/**/tests.rs` (units) and `crates/taba-node/tests/gateway_sqs.rs` and `crates/taba-node/tests/gateway_sns.rs` and `crates/taba-node/tests/gateway_amqp.rs` (a real node, requests written by hand).

## Sources and evidence

- `crates/taba-node/src/gateway/` (the module map is in [04-architecture.md](04-architecture.md)), `config/params/mod.rs` (the keys).
- Use cases `UC-GTW-001` to `UC-GTW-040` in [26a](26a-implemented-use-cases.md); tests in `crates/taba-node/src/gateway/**/tests.rs`, `crates/taba-node/tests/gateway_sqs.rs`, `crates/taba-node/tests/gateway_sns.rs` and `crates/taba-node/tests/gateway_amqp.rs`.
- The contract suite of the native SDKs: `connectors/gateway-contract/`; of the native AMQP clients, against Taba and the real RabbitMQ: `connectors/gateway-contract-broker/`.
