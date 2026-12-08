---
title: "Tutorial: from SQS, SNS and RabbitMQ"
summary: Run an application written for the AWS SDK (SQS and SNS) or for a RabbitMQ client (AMQP 0-9-1) on Taba by changing only the endpoint, and read its messages from the native API.
type: tutorial
status: stable
verified-on: 2026-12-07 @ feed895
sources: [crates/taba-node/src/gateway, connectors/gateway-contract/README.md, connectors/gateway-contract-broker/README.md]
---

# Tutorial: from SQS, SNS and RabbitMQ

**What you will do:** point an application that already uses Amazon SQS and SNS, or RabbitMQ, at Taba, **without changing its code**, and see that its queues are ordinary Taba queues.

The node has **gateways** that speak the wire protocols of SQS and SNS (port 9324) and of AMQP 0-9-1 (port 5672). Each call becomes a call to the client API, so a message sent through the AWS SDK or a RabbitMQ client is read by `taba-cli` and the connectors, and the other way around ([39-gateway.md](39-gateway.md)).

> **Kafka clients** connect the same way, to [stream topics](53-streams.md): turn on `gateway.kafka.enabled` (port 9092) and point `bootstrap.servers` at the node, with SASL/PLAIN and a Taba token. This tutorial covers SQS, SNS and RabbitMQ; the Kafka settings are in [39-gateway.md](39-gateway.md#kafka).

## 1. Start a node with the gateways on

```bash
docker run -d --name taba-dev -p 8080:8080 -p 9324:9324 -p 5672:5672 -e TABA_REPLICATION_FACTOR=1 \
  -e TABA_GATEWAY_SQS_ENABLED=true -e TABA_GATEWAY_SNS_ENABLED=true -e TABA_GATEWAY_AMQP_ENABLED=true \
  rafaelpontani/taba
```

With no authentication (development), any access key and any AMQP user are accepted. In a cluster, each application gets an access key (SQS/SNS) or a token as its AMQP password, with its own permissions ([39-gateway.md](39-gateway.md#the-access-keys)).

## 2. Point the application at it

**SQS and SNS.** Current AWS SDKs read the endpoint from the environment, so the code does not change at all:

```bash
export AWS_ENDPOINT_URL_SQS=http://localhost:9324 AWS_ENDPOINT_URL_SNS=http://localhost:9324
export AWS_ACCESS_KEY_ID=test AWS_SECRET_ACCESS_KEY=test AWS_REGION=us-east-1
```

**RabbitMQ.** Only the connection URI changes:

```bash
export AMQP_URL="amqp://guest:guest@localhost:5672/"
```

## 3. The application, as it already is

These are ordinary programs for each SDK; older SDK versions, which do not read the endpoint variable, take it in the code, as here.

<!-- tabs -->

#### SQS (Python, boto3)

```python
import boto3

sqs = boto3.client("sqs", region_name="us-east-1", endpoint_url="http://localhost:9324")
url = sqs.create_queue(QueueName="orders")["QueueUrl"]
sqs.send_message(QueueUrl=url, MessageBody='{"order": 9001}')
for m in sqs.receive_message(QueueUrl=url, WaitTimeSeconds=5).get("Messages", []):
    print(m["Body"])
    sqs.delete_message(QueueUrl=url, ReceiptHandle=m["ReceiptHandle"])
```

#### SQS (Node.js, AWS SDK v3)

```js
import { SQSClient, CreateQueueCommand, SendMessageCommand, ReceiveMessageCommand } from "@aws-sdk/client-sqs";

const sqs = new SQSClient({ region: "us-east-1", endpoint: "http://localhost:9324" });
const { QueueUrl } = await sqs.send(new CreateQueueCommand({ QueueName: "orders" }));
await sqs.send(new SendMessageCommand({ QueueUrl, MessageBody: "hello" }));
const { Messages } = await sqs.send(new ReceiveMessageCommand({ QueueUrl, WaitTimeSeconds: 5 }));
```

#### SNS to SQS (Python, boto3)

```python
import boto3

sqs = boto3.client("sqs", region_name="us-east-1", endpoint_url="http://localhost:9324")
sns = boto3.client("sns", region_name="us-east-1", endpoint_url="http://localhost:9324")
url = sqs.create_queue(QueueName="orders")["QueueUrl"]
topic = sns.create_topic(Name="events")["TopicArn"]
queue_arn = sqs.get_queue_attributes(QueueUrl=url, AttributeNames=["QueueArn"])["Attributes"]["QueueArn"]
sns.subscribe(TopicArn=topic, Protocol="sqs", Endpoint=queue_arn)   # the queue "orders" gets every publication
sns.publish(TopicArn=topic, Message="hello", Subject="greeting")
```

#### RabbitMQ (Python, pika)

```python
import os, pika

conn = pika.BlockingConnection(pika.URLParameters(os.environ["AMQP_URL"]))
ch = conn.channel()
ch.confirm_delivery()                    # the publish returns once the cluster stored it
ch.queue_declare(queue="orders", durable=True)
ch.basic_publish(exchange="", routing_key="orders", body=b'{"order": 9001}')
method, props, body = ch.basic_get(queue="orders")
ch.basic_ack(method.delivery_tag)
```

#### RabbitMQ (Node.js, amqplib)

```js
import amqp from "amqplib";

const conn = await amqp.connect(process.env.AMQP_URL);
const ch = await conn.createConfirmChannel();
await ch.assertQueue("orders", { durable: true });
ch.sendToQueue("orders", Buffer.from("hello"));
await ch.waitForConfirms();
await ch.consume("orders", (m) => { console.log(m.content.toString()); ch.ack(m); });
```

<!-- /tabs -->

## 4. The same queue, from Taba

The SQS queue (or the AMQP queue) `orders` is the Taba queue `orders`:

```bash
taba-cli topic get orders
echo '{"order": 9002}' | taba-cli publish orders --stdin    # the SDK application receives this one
```

## What happened

- The gateway is **part of every node**: no extra service, no state of its own, and any node serves any call. An SQS queue is a Taba queue; an SNS topic and an AMQP exchange are distributors; a subscription and a binding are targets of that distributor.
- Standard and FIFO queues, delay, dead-letter, attributes, long polling, publisher confirms, `direct`/`fanout`/`topic`/`headers` exchanges and the error codes of each protocol are supported. What is not is refused with an explicit error, never ignored: see the differences from [SQS](39-gateway.md#differences-from-sqs) and from [RabbitMQ](39-gateway.md#differences-from-rabbitmq).
- **A Taba queue does not keep the order of a RabbitMQ queue.** An application that depends on it (one consumer with `prefetch 1` is the usual sign) processes in another order without any error.

## Now try

- Before moving a RabbitMQ, check what it has: `rabbitmqctl export_definitions /tmp/definitions.json`, then `docker run --rm -v /tmp/definitions.json:/definitions.json rafaelpontani/taba gateway check-amqp /definitions.json` lists what Taba would refuse.
- Consume with a Taba connector what the SDK published ([your first application](47-tutorial-first-app.md)).
- Point a Kafka producer and consumer at a stream topic ([the Kafka gateway](39-gateway.md#kafka)).

## Sources and evidence

- The gateways: `crates/taba-node/src/gateway` ([39-gateway.md](39-gateway.md)).
- The snippets are the README's; the same operations run with the native SDK of six languages in `connectors/gateway-contract/` (SQS and SNS, also against ElasticMQ and moto) and with the native RabbitMQ clients in `connectors/gateway-contract-broker/` (also against RabbitMQ 3.13 and 4.4).
