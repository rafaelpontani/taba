---
title: Gateways for the AWS SDKs, AMQP 0-9-1 and Kafka
summary: "The SQS, SNS, AMQP 0-9-1 and Kafka gateways inside the node: an application that uses the AWS SDK points its endpoint at a Taba port and keeps its code. What is supported (standard and FIFO queues, JSON and Query protocols, SNS topics that publish to queues, SigV4), how a call becomes a call to the client API, how the credentials file and the permissions work, where the message attributes live, how a topic and a subscription are stored, and every difference from SQS and SNS that the application must know; and the AMQP 0-9-1 gateway for RabbitMQ clients: the token as password, names, the tabaAmqp envelope, exchanges as distributors with exact targets, pushed consumption by the stream core, what is refused, dead-letter, order and check-amqp; and the Kafka gateway over the stream topics: one advertised broker, SASL/PLAIN with the token, the APIs and versions served, consumer groups on the Taba groups, names with dots, errors and the differences from Kafka."
type: guide
status: partial
verified-on: 2026-12-23
sources: [crates/taba-node/src/gateway/mod.rs, crates/taba-node/src/gateway/stats/mod.rs, crates/taba-node/src/gateway/backend/mod.rs, crates/taba-node/src/gateway/aws/envelope/mod.rs, crates/taba-node/src/gateway/aws/naming/mod.rs, crates/taba-node/src/gateway/aws/sigv4/mod.rs, crates/taba-node/src/gateway/aws/credentials/mod.rs, crates/taba-node/src/gateway/aws/errors/mod.rs, crates/taba-node/src/gateway/sqs/mod.rs, crates/taba-node/src/gateway/sqs/queues/mod.rs, crates/taba-node/src/gateway/sqs/messages/mod.rs, crates/taba-node/src/gateway/dispatch/mod.rs, crates/taba-node/src/gateway/sns/mod.rs, crates/taba-node/src/gateway/sns/protocol/mod.rs, crates/taba-node/src/gateway/sns/topics/mod.rs, crates/taba-node/src/gateway/sns/publish/mod.rs, crates/taba-node/src/gateway/sns/subscriptions/mod.rs, crates/taba-node/src/gateway/aws/auth/mod.rs, crates/taba-node/src/gateway/connection/mod.rs, crates/taba-node/src/gateway/connection/auth/mod.rs, crates/taba-node/src/gateway/connection/session/mod.rs, crates/taba-node/src/gateway/routing/mod.rs, crates/taba-node/src/gateway/amqp/mod.rs, crates/taba-node/src/gateway/amqp/codec/mod.rs, crates/taba-node/src/gateway/amqp/connection/mod.rs, crates/taba-node/src/gateway/amqp/naming/mod.rs, crates/taba-node/src/gateway/amqp/message/mod.rs, crates/taba-node/src/gateway/amqp/resources/mod.rs, crates/taba-node/src/gateway/amqp/check/mod.rs, crates/taba-node/tests/gateway_sqs.rs, crates/taba-node/tests/gateway_sns.rs, crates/taba-node/tests/gateway_amqp.rs, crates/taba-node/src/gateway/kafka/mod.rs, crates/taba-node/src/gateway/kafka/codec/mod.rs, crates/taba-node/src/gateway/kafka/apis/mod.rs, crates/taba-node/src/gateway/kafka/apis/configs.rs, crates/taba-node/src/gateway/kafka/apis/describe.rs, crates/taba-node/src/gateway/kafka/apis/coordinated.rs, crates/taba-node/src/engine/log/coordinated.rs, crates/taba-node/src/gateway/kafka/groups.rs, crates/taba-node/src/gateway/kafka/connection.rs, crates/taba-node/tests/gateway_kafka.rs, connectors/gateway-contract/README.md, connectors/gateway-contract-broker/README.md]
---

# Gateways for the AWS SDKs, AMQP 0-9-1 and Kafka

> Read first: [16-client-api.md](16-client-api.md) and [14-security.md](14-security.md).

An application that already sends to and reads from Amazon SQS, or publishes to Amazon SNS topics that feed SQS queues, can use Taba **without changing its code**: it points the endpoint of the SDK (`AWS_ENDPOINT_URL_SQS` and `AWS_ENDPOINT_URL_SNS`, or the endpoint parameter of the client) at the gateway of a Taba node. The gateway is part of the node and of its image; it is **off by default** and SQS and SNS are served on **one port** (`gateway.aws.port`, 9324), each turned on by its own key ([22-configuration.md](22-configuration.md#gateway-for-the-aws-sdks)).

**Status.** Today the gateway serves **standard and FIFO SQS queues**, **SNS topics that publish to SQS queues**, the **AMQP 0-9-1** protocol of RabbitMQ clients, on its own port ([below](#amqp-0-9-1)), and the **Kafka** protocol over the stream topics, on another ([below](#kafka)).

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

The defaults of a queue (visibility, delay, wait) are remembered by the gateway for 2 seconds: a change through the gateway is seen at once, one through the native API or another node within that time. `SetQueueAttributes`, `TagQueue` and `UntagQueue` read the tags, change them and write the whole map back (`PATCH /topics/{topic}` replaces `tags`), so two of these calls on the same queue at the same time may lose one of the changes.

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

**The profile it serves:** work queues (the default exchange), `fanout`, routing by key (`direct`, `topic`, `headers`, `exchange.bind`), dead-letter and TTL, with publisher confirms, `basic.qos`, `basic.get` and `basic.consume`. RabbitMQ stream queues are Taba stream topics ([below](#stream-queues)). Request and reply with direct reply-to are served ([below](#direct-reply-to)), and so are the transactions of a channel ([below](#amqp-transactions)). What has no faithful translation (strict order, priorities) is **refused when it is declared**, with a message that names the argument: failing at start is better than degrading in production.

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
| `x-delayed-message` (the delayed-message plugin) with `x-delayed-type` | A distributor that routes as its `x-delayed-type` (without it, `406`); the `x-delay` header of each publication becomes the [`delaySeconds`](12-delivery.md#delayed-publication) of the publication, in milliseconds **rounded up to whole seconds**: it is stored and routed at once and stays invisible in every queue until the delay passes (D355). Without `x-delay` (or with zero or a negative value) it is delivered at once |
| Other plugin types (`x-consistent-hash`, `x-modulus-hash`, `x-random`, ...), `alternate-exchange` | Refused, `406` |

The publication to a distributor carries the routing key (and the headers, for `match: headers`), which only choose the targets and are not stored ([10-publishing.md](10-publishing.md#routing-by-key)). A publication that matches no queue is dropped and confirmed, or returned with `mandatory`, as RabbitMQ. Targets need every node on this version ([09-topics.md](09-topics.md#exact-targets-of-a-distributor)): during a rolling upgrade, a `queue.bind` to an exchange other than the default is refused.

**A delayed exchange routes when the message is published, not when the delay ends** (the plugin routes when it ends): a binding added or removed during the wait does not change where the message goes. A FIFO queue refuses a delay ([12-delivery.md](12-delivery.md#delayed-publication)), so its copy fails on its own. The plugin keeps the waiting messages on one RabbitMQ node; Taba stores them replicated like any other message.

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
| `x-queue-type: stream` | A Taba stream of one partition ([below](#stream-queues)) |
| `x-delivery-limit` N | `maxDeliveries` N+1, up to 999. **Without it, 1000** (RabbitMQ 4 quorum queues have 20) |
| `x-message-ttl` | The queue's `ttl`, rounded up to seconds, from 60 s to 365 days; below 60 s it is refused |
| `x-expires`, `auto-delete` | A volatile queue, idle time at least 60 s |
| `exclusive` with a server-generated name | A volatile queue of the connection, deleted when it closes |
| `exclusive` with a name | Refused (`406`) |
| `x-dead-letter-exchange` `""` with `x-dead-letter-routing-key` naming a queue | The dead-letter alias (below) |
| Any other `x-dead-letter-exchange` | Refused (`406`) |
| `x-max-priority`, `x-max-length`, `x-max-length-bytes`, `x-overflow`, `x-single-active-consumer`, `x-dead-letter-strategy` | Refused (`406`) |
| A queue redeclared with other flags or arguments, an exchange with another type or other flags | `406 PRECONDITION_FAILED`, as RabbitMQ |
| An exchange redeclared with other arguments (`x-delayed-type` included) | The same exchange, which keeps the first ones: RabbitMQ compares only the type and the flags of an exchange |
| `tx.select`, `tx.commit`, `tx.rollback` | The transactions of the channel ([below](#amqp-transactions)) |
| `amq.rabbitmq.reply-to` | Direct reply-to ([below](#direct-reply-to)); a passive `queue.declare` of the name answers `declare-ok` |

The counts of `queue.declare-ok` are approximate: the messages come from the queue's statistics, the consumers are the ones on the node of the connection.

### AMQP transactions

`tx.select`, `tx.commit` and `tx.rollback` make the publications and the acknowledgements of a channel take effect together (D383). The channel keeps them, and `tx.commit` runs them as **one transaction of Taba** ([55-transactions.md](55-transactions.md)): it goes further than RabbitMQ, which promises atomicity only for one queue.

- **Before the commit** nothing leaves the channel: a publication is in no queue and an acknowledged message stays delivered to this channel, its invisibility renewed. A connection that closes drops everything, and the messages go back to their queues.
- **`tx.rollback`** forgets the publications and the acknowledgements. The messages stay with the channel, with the same delivery tags, and can be acknowledged again.
- **An unroutable `mandatory` message** comes back with `basic.return` before the `commit-ok`; the others are committed.
- **A commit without an answer is repeated by the gateway**, with the same transaction, until `transactions.timeout.default`. If the outcome is still not known, the connection closes with `541`: the application does not know whether it was committed, as when RabbitMQ goes down in the middle of a commit.
- **An acknowledged message that is no longer this channel's** (its queue was deleted) is left out, as in RabbitMQ. If another consumer already has it, the whole transaction is refused with `406`.
- **Limits:** `transactions.max-operations` and `transactions.max-bytes`; the operation that passes one closes the channel with `406`, and nothing is committed.
- `tx.select` and `confirm.select` exclude each other on a channel (`406`), and `tx.commit` or `tx.rollback` without `tx.select` is `406`. An acknowledgement on a stream queue only gives the credit back, at once.

### Direct reply-to

The RPC pattern of RabbitMQ without a queue declared by the requester (D357), the one MassTransit, NServiceBus, Celery and Spring AMQP use for a request and its answer:

1. The requester consumes `amq.rabbitmq.reply-to` with **automatic acknowledgement** on a channel. The gateway creates a server-named volatile queue owned by the connection (as `queue.declare` with an empty name) and the consumer reads it. Manual acknowledgement, or a second reply consumer on the same channel, is `406 PRECONDITION_FAILED` and closes the channel, as in RabbitMQ.
2. The requester publishes the request with `reply_to: amq.rabbitmq.reply-to` on that channel. The gateway rewrites it to `amq.rabbitmq.reply-to.<queue>`, the name the server sees. A request with that `reply_to` on a channel with no reply consumer is `406` and closes the channel.
3. The server publishes the answer on the default exchange with that name as the routing key. The gateway strips the prefix and stores the answer in the requester's queue, **from any node**: it is a queue of the cluster, so the server's connection can be on another node than the requester's. The requester receives it with the routing key the server used.

When the requester's connection closes, the queue is deleted with it and an answer that comes later is dropped (confirmed, not returned), as in RabbitMQ.

### Stream queues

A queue declared with `x-queue-type: stream` is a Taba **stream topic of one partition** ([53-streams.md](53-streams.md), D326): publishing to it (directly or through an exchange binding) appends a record, and reading never removes one. The same stream is read by the client API and, with its single partition, by Kafka.

| AMQP | In Taba |
|---|---|
| `queue.declare` | `durable`, not `auto-delete` nor `exclusive`; anything else is `406` |
| `x-max-age` (`Y`, `M`, `D`, `h`, `m`, `s`) | The stream's `ttl`, from 60 s to 365 days |
| `x-max-length-bytes` | The stream's `maxBytes` |
| `x-stream-max-segment-size-bytes`, `x-stream-filter-size-bytes`, `x-initial-cluster-size`, `x-queue-leader-locator` | Accepted and ignored |
| Any other argument | `406`, naming it |
| `basic.consume` with `x-stream-offset` | `first`, `last` (the last record), `next` (the default), an offset, a timestamp or an interval back from now (`1h`, `30m`). An offset outside the log starts at its nearest end |
| `basic.qos` | **Required** (a prefetch above 0): it is the only flow control |
| `basic.ack`, `basic.nack`, `basic.reject` | Only give the credit back; the position belongs to the application |
| Every delivery | Carries the header `x-stream-offset` |
| `no-ack`, `basic.get` | `540`, closes the connection |
| `queue.purge`, `x-stream-filter` | `406`: records leave a stream by retention |
| A stream of more than one partition (created by the API or by Kafka) | Published by AMQP, not consumed (`406`) |
| `queue.delete` | Removes the stream |

No consumer group is involved: each AMQP consumer reads from its own position, as in RabbitMQ.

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
| Priorities, length limits of a queue | Supported | Refused |
| Transactions (`tx`) | Atomic for one queue | Atomic for all of them; limits in operations and bytes ([above](#amqp-transactions)) |
| Direct reply-to | A pseudo-queue of the channel; an answer to a requester that cancelled its consumer is dropped | A volatile queue of the connection; an answer that comes after the consumer was cancelled, while the connection is open, stays in that queue until the connection closes (D357) |
| Stream queues | Their own protocol (port 5552) and AMQP | AMQP only ([above](#stream-queues)) |
| `queue.declare-ok` counts | Exact | Approximate |

### Known limits of the AMQP gateway

The ones with a task are in the [roadmap](32-roadmap.md#gateways); the others are accepted limits ([30-decisions.md](30-decisions.md#resolved-problems-prb)):

- The deliveries of a consumer do not count for the rate limit (PRB-115), nor as use of a volatile queue (PRB-120): declare a queue consumed for a long time without `x-expires`.
- A revoked token keeps its connection for up to 30 seconds (PRB-116); a renewed AMQPS certificate needs a restart of the node (PRB-117).
- A dead-letter queue is declared before its source and serves one source (PRB-119).
- The ceilings of `gateway.amqp.*` are first values (PRB-121), and a message published through SQS is read through AMQP with the SQS envelope as its body (PRB-122).
- The queue of a direct reply-to lives until the connection closes, not until its consumer is cancelled: a connection that opens many channels, each with a reply consumer, keeps one queue per channel until it closes (D357).

### Before migrating: check-amqp

`taba gateway check-amqp <definitions.json>` reads the definitions a RabbitMQ exported (`rabbitmqctl export_definitions`, or the management UI) and applies the rules of the gateway to them: it prints as **errors** what the gateway would refuse (queue arguments, exchange types, bindings, a dead-letter queue missing from the file, two queues stored as the same topic, a virtual host other than `/`) and as **warnings** what works differently (no `x-delivery-limit`, `x-message-ttl`, policies, order). It exits with `1` when there is an error and `2` when the file cannot be read. It needs no node; `TABA_TOPICS_DEAD_LETTER_SUFFIX` gives the suffix of the cluster when it is not the default.

### The Compose example and Kubernetes

`docker compose up -d` starts the cluster with AMQP **on**, port `5672` on HAProxy (a `mode tcp` frontend whose timeouts are above the heartbeat): `amqp://any-user:<root token>@localhost:5672/`, the root token being in the `secrets` volume. It is only for trying Taba. In the Helm chart, `gateway.amqp.enabled` opens the port on the pods and creates the Service `<release>-amqp`, with its own type, annotations and source ranges (TCP does not go through the Ingress), and `gateway.amqp.tls.secretName` turns on AMQPS on the node ([34-helm-chart.md](34-helm-chart.md)).

## Kafka

An application written for Kafka (the Java `kafka-clients`, librdkafka and what is built on it — `confluent-kafka-python`, `Confluent.Kafka`, `rdkafka` —, `franz-go`, `kafkajs`, `kafka-python`, and the frameworks on top of them) can use Taba's **stream topics** ([53-streams.md](53-streams.md)) without changing its code: it points `bootstrap.servers` at the Kafka port of a Taba node. The gateway is part of the node, **off by default** (`gateway.kafka.enabled`, port `gateway.kafka.port`, 9092; keys in [22-configuration.md](22-configuration.md#kafka-gateway)).

```
bootstrap.servers=taba.example.com:9092
security.protocol=SASL_PLAINTEXT          # SASL_SSL through a balancer with TLS
sasl.mechanism=PLAIN
sasl.jaas.config=... username="any" password="<Taba token>";
```

**A Kafka topic is a Taba stream**, and only a stream: the queues and the distributors are not seen through this port. A record produced by a Kafka client is read by a native consumer of the stream, and the other way round, because the stream keeps Kafka's RecordBatch v2 byte for byte (D291).

### How a Kafka connection is served

```
Kafka client ──Kafka protocol──▶ gateway.kafka.port ──▶ gateway/connection (listener, limits, TLS, drain)
                                                          └─▶ gateway/kafka (codec, requests in order)
                                                                ├─▶ client API (in the process): produce, fetch, offsets, metadata, topics
                                                                └─▶ stream engine: consumer groups
```

- **One broker.** Every node answers `Metadata` with **one broker, id 0, at `gateway.kafka.advertised-address`**, leader of every partition (D321). The address is the load balancer in front of the nodes: every connection of the client goes there and any node serves it, handing each partition to its primary through the cluster port, as for any client of the API (D305). A client never needs to reach a particular node, so the nodes stay behind the balancer and a node that leaves changes nothing for the client.
- **Produce, Fetch, ListOffsets, Metadata and the topic administration are calls to the client API, made in the process** with the token of the connection, with the binary batch format (`application/vnd.taba.batch`). So the permissions and the prefixes of the token, the rate limit, the drain forwarding and the metrics are the ones of every client, and a batch travels as the bytes the client wrote. **The consumer groups go to the stream engine** (D322, below), after the gateway checks the `consume` permission.
- **SASL/PLAIN carries the token as the password** (D324); the user name is ignored. With the authentication on, only `ApiVersions`, `SaslHandshake` and `SaslAuthenticate` are answered before it; anything else closes the connection, as Kafka does. A bad token is `SASL_AUTHENTICATION_FAILED`; another mechanism is `UNSUPPORTED_SASL_MECHANISM`. With the authentication off (the one-node profile), no SASL is needed.
- **Pipelining:** the requests of one connection are handled up to `gateway.kafka.max-inflight` (16) at the same time and answered in their order; a `Produce` with `acks=0` gets no answer, as in Kafka. A request larger than `gateway.kafka.max-request-bytes` (100 MB) closes the connection.
- **TLS:** the recommended place is the load balancer. The node can also serve TLS itself on `gateway.kafka.tls-port` (9093), with its own advertised address, which opens only with `gateway.kafka.tls.cert-file` and `gateway.kafka.tls.key-file`.
- **Limits per node:** `gateway.kafka.max-connections` (10000) and `gateway.kafka.accept-rate` (200 new connections per second); above them a connection is closed, because Kafka has no way to refuse one. **Drain:** a node that drains closes its Kafka connections after answering what it already read; the client reconnects through the balancer.

### What the Kafka gateway supports

| API | Versions | What it does in Taba |
|---|---|---|
| `ApiVersions` | 0 to 3 | The list below |
| `SaslHandshake`, `SaslAuthenticate` | 1; 0 to 1 | `PLAIN` with the token as the password |
| `Metadata` | 0 to 8 | The streams the token reaches, one broker; a missing topic is created only with `gateway.kafka.auto-create-topics` |
| `Produce` | 3 to 8 | `POST /topics/{topic}/messages?partition=` with the batch; `acks` 0, 1 and -1 become `none`, `leader` and `quorum` |
| `Fetch` | 4 to 11 | `GET …/messages?partition=&offset=` with the batches as on disk; waits up to `max_wait_ms` (at most 20 s) |
| `ListOffsets` | 1 to 5 | Start (`-2`), end (`-1`, the confirmed end) or the first record at or after a time |
| `InitProducerId` | 0 to 4 | A new idempotent producer (D298), or the producer of a `transactional.id` ([below](#kafka-transactions)) |
| `AddPartitionsToTxn`, `AddOffsetsToTxn`, `EndTxn`, `TxnOffsetCommit` | 0 to 3 | The transactions ([below](#kafka-transactions)) |
| `FindCoordinator` | 0 to 2 | The one broker |
| `JoinGroup`, `SyncGroup`, `Heartbeat`, `LeaveGroup` | 0 to 5; 0 to 3; 0 to 3; 0 to 3 | The stream engine's groups (below) |
| `OffsetCommit`, `OffsetFetch` | 2 to 7; 1 to 7 | The committed offset of the Taba group, answered once the quorum has it (D380) |
| `CreateTopics`, `DeleteTopics`, `CreatePartitions` | 0 to 4; 0 to 3; 0 to 1 | A stream: created, removed (never a queue or a distributor), grown |
| `ListGroups`, `DescribeGroups` | 0 to 2; 0 to 4 | The groups the partitions know, with their live members and shares ([below](#consumer-groups)) |
| `DescribeConfigs`, `AlterConfigs`, `IncrementalAlterConfigs` | 0 to 3; 0 to 1; 0 | The configurations of a topic are the stream's fields ([below](#topic-configurations)) |
| `ListTransactions`, `DescribeTransactions`, `DescribeProducers` | 0 | Diagnosis of the transactions, as `kafka-transactions.sh` uses it ([below](#kafka-transactions)) |
| `OffsetForLeaderEpoch` | 0 to 3 | The confirmed end of the partition: every partition has the leader epoch `0` |

**Only the versions before the flexible encoding** (KIP-482) are served, plus `ApiVersions` v3 (D323) and the APIs of the transactions, whose clients need them (D382). Every client of the suite negotiates them: the client takes, for each API, the highest version both sides know. There are no fetch sessions (KIP-227): every `Fetch` is a full one, which the clients accept.

A `CreateTopics` turns the configurations Taba has into the stream's fields: `cleanup.policy` becomes `cleanupPolicy` ([compaction](53-streams.md#compaction)), `retention.ms` becomes `ttl` (seconds, rounded up), `retention.bytes` becomes `maxBytes`, `max.message.bytes` becomes `maxMessageBytes`, and `local.retention.ms` and `local.retention.bytes` become `localTtl` and `localMaxBytes` ([tiered storage](53-streams.md#s3-backup-and-tiered-storage); negative values are ignored). A topic that is only compacted ignores the `retention.*` ones; the others (`segment.*`...) are accepted and have no effect. A value that is not a number, a policy Taba does not know, or tiered storage without the S3 backup is `INVALID_CONFIG`; a record without a key in a compacted topic is `INVALID_RECORD`. The replication factor and the assignment of replicas are ignored: the cluster's `write.quorum` applies.

### Consumer groups

A Kafka consumer group is the Taba consumer group of each topic it subscribes to, with the same rule to divide the partitions as an HTTP member (D293): a Kafka member and a native member of the same group share the partitions. Kafka's protocol has a leader member that computes the assignment; the gateway keeps that protocol but not the choice (D322):

- **`JoinGroup` answers every member as the leader**, with the members of the group, and the generation is a number the cluster keeps and only raises, when the members or the partitions of the subscribed topics change (D381), so every node and every member see the same one, and a commit of an old generation is refused.
- **`SyncGroup` gives each member the share of the Taba group** (partition `p` to member `p % n`, members in order), whatever assignment the client computed. The client's assignor (`range`, `cooperative-sticky`...) does not choose.
- **A change of the members or of the partitions** is answered with `REBALANCE_IN_PROGRESS` at the next heartbeat, and the members join again.
- **The members are known on the node that received the `JoinGroup`.** A heartbeat that reaches another node (a new connection through the balancer) is `UNKNOWN_MEMBER_ID`, and the member joins again: a rebalance, never a loss (PRB-144).
- **A group of another protocol type is led by a member** (D367). The protocol `consumer` is the Taba group above; any other (`connect` of Kafka Connect, `sr` of Schema Registry, a client's own) is a group the gateway only coordinates, as Kafka does: `JoinGroup` makes the first member, by id, the leader, gives it the members with their metadata and the first of its protocols that every member supports, and `SyncGroup` hands each member the assignment the leader sent (the followers wait for it, up to 10 s, then `REBALANCE_IN_PROGRESS`). A member that joins or leaves, or a heartbeat of an older generation, is a rebalance. The group is kept in memory by the primary of partition 0 of the anchor `coordinated:<group>`, so every node reaches the same one; the `consume` permission is needed. These groups commit no offsets in Taba (Connect and Schema Registry keep theirs in their own topics).
- **`OffsetCommit` and `OffsetFetch` are the group's committed offset** of each partition (`GET /topics/{topic}/partitions` shows it). `OffsetFetch` with a null list answers every partition where the group has an offset.
- **`ListGroups` and `DescribeGroups` read the partitions of every stream the token reaches** (D366): a group exists where it has a committed offset or a live member (the list partition 0's primary keeps). `DescribeGroups` answers `Stable` with live members, `Empty` with only committed offsets and `Dead` when no partition knows it; each member with its client id (what comes before the UUID of an id the gateway generated), a subscription to the topics where it is a member and its share of each as the assignment, the one a `SyncGroup` gives. So `kafka-consumer-groups.sh --list` and `--describe` (with the lag from `OffsetFetch` and `ListOffsets`) work. The token needs the `consume` permission; without it the list is empty.

### Topic configurations

`DescribeConfigs` describes six configurations of a topic, the fields `CreateTopics` translates (D366): `cleanup.policy`, `retention.ms`, `retention.bytes`, `max.message.bytes`, `local.retention.ms` and `local.retention.bytes`. A field without a value is described with the value that applies and the source `DEFAULT_CONFIG`: `retention.ttl.default` for `retention.ms`, `message.max-bytes` for `max.message.bytes`, `-1` (no limit) for `retention.bytes` and `-2` (as the retention) for the local ones. The broker (resource type 4) is described with no configuration; any other resource type is `INVALID_REQUEST`.

`IncrementalAlterConfigs` sets (`SET`) or clears (`DELETE`) one configuration at a time, and `AlterConfigs` replaces the set (what it leaves out returns to its default, but `cleanup.policy`): both are a `PATCH /topics/{topic}` of the stream, with the token's permissions. `cleanup.policy` is chosen when the stream is created: another value is `INVALID_CONFIG`. `APPEND` and `SUBTRACT` are `INVALID_CONFIG`; the other configurations are accepted and ignored, as on creation.

### Kafka transactions

A producer with a `transactional.id` writes to several partitions and commits the offsets of a consumer group **all or none**, and a consumer with `isolation.level=read_committed` sees only what was committed. The coordinator is Taba's own ([55-transactions.md](55-transactions.md)), and the log keeps Kafka's control batches (D379).

- **`InitProducerId` with a `transactional.id`** raises the epoch and aborts what the previous instance left open: the older one gets `PRODUCER_FENCED` (or `INVALID_PRODUCER_EPOCH`) at its next call. A token with prefixes only uses the ids they reach (D372).
- **`AddPartitionsToTxn`, `AddOffsetsToTxn`, `TxnOffsetCommit` and `EndTxn`** follow Kafka's protocol. The commit is one record in the quorum; the markers are written after it, by whichever node leads the coordinator.
- **A transaction open for longer than its `transaction.timeout.ms`** is aborted. The most a client may ask for is `transactions.timeout.max` (15 minutes), else `INVALID_TRANSACTION_TIMEOUT`.
- **`Fetch`** with `read_committed` stops at the last stable offset and carries the aborted transactions. `OffsetFetch` with `require.stable` answers `UNSTABLE_OFFSET_COMMIT` while a commit is on its way, and the client asks again.
- **To find a transaction that holds a partition back**, `kafka-transactions.sh` works (`list`, `describe`, `describe-producers`), for the ids and the streams the token reaches.
- **The coordinator changes node** with no action of the client: it gets `COORDINATOR_NOT_AVAILABLE` or `CONCURRENT_TRANSACTIONS` and repeats, as in Kafka.

### Kafka Connect, Schema Registry and Kafka Streams

Kafka Connect in distributed mode and a schema registry need only what the gateway serves (D351): compacted topics created with `cleanup.policy=compact` (the configurations, the offsets and the status of Connect; the schemas of the registry), `DescribeConfigs` to check that policy, the idempotent producer, and a group of their own protocol type to divide the work or elect the leader ([above](#consumer-groups)). `connectors/gateway-contract-broker/ecosystem.sh` proves it: it starts Apache Kafka's own Connect worker (4.1) and the Confluent Schema Registry (8.1) with the gateway as their only Kafka, over SASL/PLAIN with a token, registers schemas (the same schema is the same id, a compatible change is a new version, an incompatible one is `409`), runs a file source and a file sink connector that copy a file through a topic, and restarts the worker to check that it reads its connectors back from the compacted topics. It also kills a Kafka Streams application that counts words (`SIGKILL`) and starts it again, with `at_least_once` and with `exactly_once_v2` ([Kafka transactions](#kafka-transactions)): with the second, no count is repeated or missing in the output. The same script runs against Apache Kafka 4.1 (`--target reference`), which proves the checks right.

### Kafka names

A Kafka topic name can have dots, which a Taba topic name cannot. The gateway uses the rule of the AMQP queues ([above](#names)): a valid name stays, `orders.created` becomes `orders_created`, another becomes a derived name; a topic created through the gateway keeps its Kafka name in the tag `kafka.name`, and `Metadata` shows that name (D325). A request names the topic the client knows; the answer carries the same name. `orders.created` and `orders_created` are the same stream, as in Kafka they collide (Kafka refuses the second with `INVALID_TOPIC_EXCEPTION`, Taba with `TOPIC_ALREADY_EXISTS`).

### Records and errors

The batch the client wrote is checked (CRC-32C, sizes) and stored as it came. **A compressed batch** (gzip, snappy, lz4 or zstd, D349) is checked by its CRC, decompressed and stored **without compression**: the same header, offsets, producer and sequence, with the records written out, so the disk, the reads by offset, the native consumers and the compaction never see a codec. The client sets `compression.type` as it likes; a fetch returns the batch uncompressed, which every client reads. The node spends CPU to decompress and disk to keep the records as they are (Kafka keeps the compressed batch); a batch larger than `api.batch.max-bytes` once decompressed is `MESSAGE_TOO_LARGE`, and a codec Kafka does not have is `UNSUPPORTED_COMPRESSION_TYPE`. The errors of Taba become the Kafka codes:

| Taba | Kafka |
|---|---|
| `topic.not-found`, a topic that is not a stream, a partition out of range | `UNKNOWN_TOPIC_OR_PARTITION` |
| `stream.offset-out-of-range` | `OFFSET_OUT_OF_RANGE` |
| `stream.out-of-order-sequence` | `OUT_OF_ORDER_SEQUENCE_NUMBER` |
| `stream.producer-fenced` | `PRODUCER_FENCED`, `INVALID_PRODUCER_EPOCH` |
| `transaction.in-progress` | `CONCURRENT_TRANSACTIONS` |
| `transaction.invalid-state` | `INVALID_TXN_STATE` |
| `transaction.not-found` | `INVALID_PRODUCER_ID_MAPPING` |
| `stream.primary-unavailable`, `cluster.node-draining` | `NOT_LEADER_OR_FOLLOWER`, `REQUEST_TIMED_OUT` (the client retries) |
| `cluster.quorum-unavailable` | `NOT_ENOUGH_REPLICAS` |
| `message.too-large` | `MESSAGE_TOO_LARGE` |
| `auth.out-of-scope`, a missing permission | `TOPIC_AUTHORIZATION_FAILED` |
| `rate-limit.exceeded` | `THROTTLING_QUOTA_EXCEEDED` |
| `topic.already-exists`, `validation.invalid-name` | `TOPIC_ALREADY_EXISTS`, `INVALID_TOPIC_EXCEPTION` |

### Differences from Kafka

| | Kafka | Taba |
|---|---|---|
| Brokers | Each one in `Metadata`, the client connects to the leader | One broker at the advertised address; the node hands the partition to its primary |
| Authentication | SASL (PLAIN, SCRAM, OAUTHBEARER), mTLS, ACLs | SASL/PLAIN with a token; the token's permissions and prefixes |
| Compression | gzip, snappy, lz4, zstd, kept compressed on disk | The same codecs, decompressed when produced and kept uncompressed (D349) |
| Transactions, exactly-once | Supported | Supported ([above](#kafka-transactions)); not the transactions v2 of KIP-890 (PRB-180) |
| Assignment of a group | Chosen by the leader member's assignor | The Taba share (`p % n`) for the protocol `consumer`; the leader member's for any other (D367) |
| Automatic topic creation | On by default | Off by default (`gateway.kafka.auto-create-topics`) |
| `ListGroups`, `DescribeGroups`, `DescribeConfigs`, `AlterConfigs` | Supported | Supported over the stream's groups and fields; six configurations of a topic (D366) |
| `DescribeCluster`, `DeleteRecords`, ACL and quota APIs | Supported | Not served (PRB-145): the Java admin client falls back to `Metadata` to describe the cluster |
| Compaction (`cleanup.policy=compact`) | Supported | Supported ([53](53-streams.md#compaction)) |

### Known limits of the Kafka gateway

The ones with a task (a code) are in the [roadmap](32-roadmap.md#gateways); the others are accepted limits:

- A heartbeat through another node is a rebalance (PRB-144), and a commit from a Kafka member ends the leases of the native members of the same group on that partition (PRB-146).
- `DescribeCluster` and `DeleteRecords` are not served (PRB-145), and there are no fetch sessions or flexible versions outside the transactions (PRB-143).
- `ListGroups` and `DescribeGroups` ask every partition of every stream the token reaches, one call to each primary: with thousands of partitions a listing takes a while. A member of a group is only seen on partition 0 of its topics, the same list that divides them.
- A Kafka client cannot produce to a distributor yet (D303, PRB-147).
- A group of another protocol type (Connect, Schema Registry) lives in the memory of one node: when that node leaves, its members get `UNKNOWN_MEMBER_ID` and join again, a rebalance with no loss. `ListGroups` and `DescribeGroups` do not show these groups (D367).

### The Compose example and Kubernetes for Kafka

`docker compose up -d` starts the cluster with the Kafka gateway **on**, port `9092` on HAProxy (`mode tcp`), and every node advertises `localhost:9092`: a client on the same machine uses `bootstrap.servers=localhost:9092` with SASL/PLAIN and the root token. In the Helm chart, `gateway.kafka.enabled` opens the port on the pods and creates the Service `<release>-kafka`; the nodes advertise that Service (`<release>-kafka.<namespace>.svc:9092`) unless `gateway.kafka.advertisedAddress` gives the external address of a `LoadBalancer`, and `gateway.kafka.tls.secretName` turns on TLS on the node ([34-helm-chart.md](34-helm-chart.md)).

## Migrating an application that uses transactions

Only the address and the credentials change (D386): the code of the application stays as it is.

| Protocol | Tested clients | Same scenarios on |
|---|---|---|
| RabbitMQ (`tx`) | `RabbitMQ.Client` 7.3.0, 6.8.1; `amqp-client` 5.25.0, 4.12.0; `lapin` 4.13.0; `amqp091-go`, `streadway/amqp`; `pika` 1.5.1, 1.3.2; `amqplib` 2.4.3, 0.10.9 | RabbitMQ 3.13, 4.4 |
| Kafka | `kafka-clients` 4.1.1, 3.9.1; `Confluent.Kafka` 2.16.0; `rdkafka` 0.38; `franz-go` 1.20.5; `kafka-python` 3.0.13; `kafkajs` 2.2.4 | Apache Kafka 3.9, 4.1 |

The `amqplib` package of Node.js has no `tx` operations, so its driver sends the methods itself.

What to check before moving:

| Coming from | Check |
|---|---|
| RabbitMQ | One transaction has at most `transactions.max-operations` (1000) operations: raise it if the application commits larger batches |
| RabbitMQ | A commit is slower than a publisher confirm, there and here: use confirms where atomicity is not needed |
| Kafka | `transaction.timeout.ms` above 15 minutes needs `transactions.timeout.max` |
| Kafka | The token needs `publish`, `consume` for the offsets, and prefixes that reach the `transactional.id` |
| Kafka | The transactions v2 of Kafka 4 (KIP-890) are not announced: the clients use the protocol before it (PRB-180) |

## Monitoring

Every gateway **counts** what it serves, per protocol (`sqs`, `sns`, `amqp`, `kafka`): the connections it opens, closes and refuses (the long ones, AMQP and Kafka) and the calls it makes to the client API, a call that ends in a failure counting as an error. The counters of the node come out as the metrics `taba.gateway.*` ([13-observability.md](13-observability.md#gateways)); the counting is at the two points every protocol already crosses (`gateway/connection` for the connections and `gateway/backend`, the single door to the client API, for the calls), so it costs an atomic add and no code of its own. Messages per protocol are still to come (PRB-162).

The same numbers are read as JSON, per node, at `GET /nodes/{nodeId}/gateways` ([16-client-api.md](16-client-api.md#cluster-and-nodes-admin-permission)): one entry per protocol, in the order `sqs`, `sns`, `amqp`, `kafka`, with `enabled` and `port` — which come from the configuration, not from the counters, because a gateway that is on and was never used has no counter at all — and with `connections` (open right now), `connectionsTotal`, `connectionsClosed`, `connectionsRefused`, `requests` and `errors`. The operations port answers the same for the node that receives the call, at `GET /node/gateways` ([17-operations-api.md](17-operations-api.md)), and that is what a node forwards to when it is not the one addressed.

## Tests

The native AWS SDKs of six languages (C#, Java v1 and v2, Rust, Go, Python, Node.js; a current and an older Query-protocol version of each) run the same scenario files against the gateway, and against emulators to prove the scenarios right: [connectors/gateway-contract/README.md](../../connectors/gateway-contract/README.md). The native AMQP 0-9-1 clients of six languages (C#, Java, Rust, Go, Python, Node.js; a current and an older version where both are in use) run the same AMQP scenarios against the gateway and against the real RabbitMQ (3.13 and 4.x), which proves the scenarios right: [connectors/gateway-contract-broker/README.md](../../connectors/gateway-contract-broker/README.md). The same suite runs the native Kafka clients of six languages (Java `kafka-clients` 4.x and 3.x, librdkafka through `Confluent.Kafka` and `rdkafka`, `franz-go`, `kafka-python`, `kafkajs`) against the gateway and against Apache Kafka 3.9 and 4.1 (`--protocol kafka`), and `ecosystem.sh` runs Kafka Connect and Schema Registry against both ([above](#kafka-connect-schema-registry-and-kafka-streams)). The node's own tests are in `crates/taba-node/src/gateway/**/tests.rs` (units) and `crates/taba-node/tests/gateway_sqs.rs` and `crates/taba-node/tests/gateway_sns.rs` and `crates/taba-node/tests/gateway_amqp.rs` and `crates/taba-node/tests/gateway_kafka.rs` (a real node, requests written by hand).

## Sources and evidence

- `crates/taba-node/src/gateway/` (the module map is in [04-architecture.md](04-architecture.md)), `config/params/mod.rs` (the keys).
- Use cases `UC-GTW-001` to `UC-GTW-051` and `UC-GTW-060` to `UC-GTW-065` in [26a](26a-implemented-use-cases.md); tests in `crates/taba-node/src/gateway/**/tests.rs`, `crates/taba-node/tests/gateway_sqs.rs`, `crates/taba-node/tests/gateway_sns.rs`, `crates/taba-node/tests/gateway_amqp.rs` and `crates/taba-node/tests/gateway_kafka.rs`.
- The contract suite of the native SDKs: `connectors/gateway-contract/`; of the native AMQP and Kafka clients, against Taba and the real RabbitMQ and Kafka: `connectors/gateway-contract-broker/`.
