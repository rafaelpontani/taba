---
título: "Tutorial: vindo do SQS, SNS e RabbitMQ"
resumo: Rodar no Taba uma aplicação escrita para o AWS SDK (SQS e SNS) ou para um cliente RabbitMQ (AMQP 0-9-1) trocando só o endereço, e ler as mensagens dela pela API nativa.
tipo: tutorial
status: estável
verificado-em: 2026-12-07 @ feed895
fontes: [crates/taba-node/src/gateway, connectors/gateway-contract/README.md, connectors/gateway-contract-broker/README.md]
---

# Tutorial: vindo do SQS, SNS e RabbitMQ

**O que você vai fazer:** apontar para o Taba uma aplicação que já usa Amazon SQS e SNS, ou RabbitMQ, **sem mudar o código dela**, e ver que as filas dela são filas comuns do Taba.

O nó tem **gateways** que falam os protocolos do SQS e do SNS (porta 9324) e do AMQP 0-9-1 (porta 5672). Cada chamada vira uma chamada à API de cliente, então uma mensagem enviada pelo AWS SDK ou por um cliente RabbitMQ é lida pelo `taba-cli` e pelos conectores, e o contrário também ([39-gateway.md](39-gateway.md)).

> **Clientes Kafka** se conectam do mesmo jeito, a [tópicos stream](53-streams.md): ligue `gateway.kafka.enabled` (porta 9092) e aponte `bootstrap.servers` para o nó, com SASL/PLAIN e um token do Taba. Este tutorial trata de SQS, SNS e RabbitMQ; as configurações do Kafka estão em [39-gateway.md](39-gateway.md#kafka).

## 1. Subir um nó com os gateways ligados

```bash
docker run -d --name taba-dev -p 8080:8080 -p 9324:9324 -p 5672:5672 -e TABA_REPLICATION_FACTOR=1   -e TABA_GATEWAY_SQS_ENABLED=true -e TABA_GATEWAY_SNS_ENABLED=true -e TABA_GATEWAY_AMQP_ENABLED=true   rafaelpontani/taba
```

Sem autenticação (desenvolvimento), qualquer chave de acesso e qualquer usuário AMQP são aceitos. Num cluster, cada aplicação recebe uma chave de acesso (SQS/SNS) ou um token como senha AMQP, com as suas permissões ([39-gateway.md](39-gateway.md#as-chaves-de-acesso)).

## 2. Apontar a aplicação para ele

**SQS e SNS.** Os AWS SDKs atuais leem o endereço do ambiente, então o código não muda nada:

```bash
export AWS_ENDPOINT_URL_SQS=http://localhost:9324 AWS_ENDPOINT_URL_SNS=http://localhost:9324
export AWS_ACCESS_KEY_ID=test AWS_SECRET_ACCESS_KEY=test AWS_REGION=us-east-1
```

**RabbitMQ.** Só a URI de conexão muda:

```bash
export AMQP_URL="amqp://guest:guest@localhost:5672/"
```

## 3. A aplicação, como ela já é

Estes são programas comuns de cada SDK; as versões mais antigas dos SDKs, que não leem a variável de endereço, recebem o endereço no código, como aqui.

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
sns.subscribe(TopicArn=topic, Protocol="sqs", Endpoint=queue_arn)   # a fila "orders" recebe cada publicação
sns.publish(TopicArn=topic, Message="hello", Subject="greeting")
```

#### RabbitMQ (Python, pika)

```python
import os, pika

conn = pika.BlockingConnection(pika.URLParameters(os.environ["AMQP_URL"]))
ch = conn.channel()
ch.confirm_delivery()                    # o publish volta quando o cluster guardou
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

## 4. A mesma fila, pelo Taba

A fila SQS (ou a fila AMQP) `orders` é a fila `orders` do Taba:

```bash
taba-cli topic get orders
echo '{"order": 9002}' | taba-cli publish orders --stdin    # a aplicação do SDK recebe esta
```

## O que aconteceu

- O gateway **faz parte de todo nó**: nenhum serviço a mais, nenhum estado próprio, e qualquer nó atende qualquer chamada. Uma fila SQS é uma fila do Taba; um tópico SNS e uma exchange AMQP são distribuidores; uma assinatura e um binding são alvos desse distribuidor.
- Filas padrão e FIFO, atraso, dead-letter, atributos, long polling, publisher confirms, exchanges `direct`/`fanout`/`topic`/`headers` e os códigos de erro de cada protocolo são suportados. O que não é suportado é recusado com um erro explícito, nunca ignorado: veja as diferenças do [SQS](39-gateway.md#diferenças-do-sqs) e do [RabbitMQ](39-gateway.md#diferenças-do-rabbitmq).
- **Uma fila do Taba não mantém a ordem de uma fila do RabbitMQ.** Uma aplicação que depende dela (um consumidor com `prefetch 1` é o sinal comum) processa em outra ordem sem erro nenhum.

## Agora tente

- Antes de migrar um RabbitMQ, confira o que ele tem: `rabbitmqctl export_definitions /tmp/definitions.json`, depois `docker run --rm -v /tmp/definitions.json:/definitions.json rafaelpontani/taba gateway check-amqp /definitions.json` lista o que o Taba recusaria.
- Consuma com um conector do Taba o que o SDK publicou ([sua primeira aplicação](47-tutorial-primeira-aplicacao.md)).
- Aponte um produtor e um consumidor Kafka para um tópico stream ([o gateway Kafka](39-gateway.md#kafka)).

## Fontes e provas

- Os gateways: `crates/taba-node/src/gateway` ([39-gateway.md](39-gateway.md)).
- Os trechos são os do README; as mesmas operações rodam com o SDK nativo de seis linguagens em `connectors/gateway-contract/` (SQS e SNS, também contra o ElasticMQ e o moto) e com os clientes RabbitMQ nativos em `connectors/gateway-contract-broker/` (também contra o RabbitMQ 3.13 e 4.4).
