---
título: Gateways para os SDKs da AWS, para o AMQP 0-9-1 e para o Kafka
resumo: "Os gateways de SQS, SNS, AMQP 0-9-1 e Kafka dentro do nó: uma aplicação que usa o SDK da AWS aponta o endpoint para uma porta do Taba e mantém o código. O que é suportado (filas padrão e FIFO, protocolos JSON e Query, tópicos do SNS que publicam em filas, SigV4), como uma chamada vira chamada à API do cliente, como funcionam o arquivo de credenciais e as permissões, onde ficam os atributos da mensagem, como um tópico e uma assinatura são guardados e cada diferença do SQS e do SNS que a aplicação precisa conhecer; e o gateway AMQP 0-9-1 para clients de RabbitMQ: o token como senha, nomes, o envelope tabaAmqp, exchanges como distribuidores com alvos exatos, consumo empurrado pelo núcleo de stream, o que é recusado, dead-letter, ordem e check-amqp; e o gateway Kafka sobre os tópicos do tipo stream: um broker anunciado, SASL/PLAIN com o token, as APIs e versões atendidas, grupos de consumidores sobre os grupos do Taba, nomes com pontos, erros e as diferenças do Kafka."
tipo: guia
status: parcial
verificado-em: 2026-12-07
fontes: [crates/taba-node/src/gateway/mod.rs, crates/taba-node/src/gateway/stats/mod.rs, crates/taba-node/src/gateway/backend/mod.rs, crates/taba-node/src/gateway/aws/envelope/mod.rs, crates/taba-node/src/gateway/aws/naming/mod.rs, crates/taba-node/src/gateway/aws/sigv4/mod.rs, crates/taba-node/src/gateway/aws/credentials/mod.rs, crates/taba-node/src/gateway/aws/errors/mod.rs, crates/taba-node/src/gateway/sqs/mod.rs, crates/taba-node/src/gateway/sqs/queues/mod.rs, crates/taba-node/src/gateway/sqs/messages/mod.rs, crates/taba-node/src/gateway/dispatch/mod.rs, crates/taba-node/src/gateway/sns/mod.rs, crates/taba-node/src/gateway/sns/protocol/mod.rs, crates/taba-node/src/gateway/sns/topics/mod.rs, crates/taba-node/src/gateway/sns/publish/mod.rs, crates/taba-node/src/gateway/sns/subscriptions/mod.rs, crates/taba-node/src/gateway/aws/auth/mod.rs, crates/taba-node/src/gateway/connection/mod.rs, crates/taba-node/src/gateway/connection/auth/mod.rs, crates/taba-node/src/gateway/connection/session/mod.rs, crates/taba-node/src/gateway/routing/mod.rs, crates/taba-node/src/gateway/amqp/mod.rs, crates/taba-node/src/gateway/amqp/codec/mod.rs, crates/taba-node/src/gateway/amqp/connection/mod.rs, crates/taba-node/src/gateway/amqp/naming/mod.rs, crates/taba-node/src/gateway/amqp/message/mod.rs, crates/taba-node/src/gateway/amqp/resources/mod.rs, crates/taba-node/src/gateway/amqp/check/mod.rs, crates/taba-node/tests/gateway_sqs.rs, crates/taba-node/tests/gateway_sns.rs, crates/taba-node/tests/gateway_amqp.rs, crates/taba-node/src/gateway/kafka/mod.rs, crates/taba-node/src/gateway/kafka/codec/mod.rs, crates/taba-node/src/gateway/kafka/apis/mod.rs, crates/taba-node/src/gateway/kafka/groups.rs, crates/taba-node/src/gateway/kafka/connection.rs, crates/taba-node/tests/gateway_kafka.rs, connectors/gateway-contract/README.md, connectors/gateway-contract-broker/README.md]
---

# Gateways para os SDKs da AWS, para o AMQP 0-9-1 e para o Kafka

> Leia antes: [16-api-cliente.md](16-api-cliente.md) e [14-seguranca.md](14-seguranca.md).

Uma aplicação que já envia e lê do Amazon SQS, ou publica em tópicos do Amazon SNS que alimentam filas SQS, pode usar o Taba **sem mudar o código**: ela aponta o endpoint do SDK (`AWS_ENDPOINT_URL_SQS` e `AWS_ENDPOINT_URL_SNS`, ou o parâmetro de endpoint do client) para o gateway de um nó do Taba. O gateway faz parte do nó e da imagem dele; vem **desligado** e o SQS e o SNS são atendidos em **uma porta só** (`gateway.aws.port`, 9324), cada um ligado pela sua chave ([22-configuracao.md](22-configuracao.md#gateway-para-os-sdks-da-aws)).

**Situação.** Hoje o gateway atende as **filas padrão e FIFO do SQS**, os **tópicos do SNS que publicam em filas SQS**, o protocolo **AMQP 0-9-1** dos clients de RabbitMQ, numa porta própria ([abaixo](#amqp-0-9-1)), e o protocolo **Kafka** sobre os tópicos do tipo stream, em outra ([abaixo](#kafka)).

## Como uma chamada é atendida

```
SDK da AWS (SQS) ──JSON ou Query──┐
SDK da AWS (SNS) ──Query───────────────┴▶ gateway.aws.port ──▶ gateway/dispatch ──▶ gateway/sqs ┐
                                                                                    └─▶ gateway/sns ┴─▶ API do cliente (em processo) ──▶ motor do nó
```

1. A porta entrega o pedido ao SQS ou ao SNS pelo **serviço no escopo da credencial** da assinatura (`.../us-east-1/sns/aws4_request`), ou pelo cabeçalho `X-Amz-Target: AmazonSQS.<Ação>`, ou, numa chamada sem assinatura (só com a autenticação do Taba desligada), pela `Action` do formulário. Um protocolo desligado responde `404` com a chave que o liga. Depois o protocolo lê o pedido, confere a assinatura (abaixo) e o decodifica. No SQS, o protocolo **JSON** (`X-Amz-Target: AmazonSQS.<Ação>`, SDKs atuais) e o **Query** (um formulário, respostas em XML, SDKs mais antigos) são atendidos. O SNS só tem o protocolo Query.
2. Cada ação do SQS vira uma ou poucas chamadas à API do cliente, feitas **em processo** no mesmo roteador da `api.port`, com o token da chave de acesso. Assim, autenticação, permissões e prefixos do token, rate limit, drain (um nó em drain encaminha a chamada a outro nó, ou responde `ServiceUnavailable`), métricas e replicação são os de qualquer outro cliente. O rate limit continua contando pelo IP real do cliente (o endereço da conexão e o `X-Forwarded-For` do proxy são repassados).
3. A resposta sai no protocolo que o client usou, com os códigos de erro da AWS.

O gateway **não guarda estado**: todos os nós enxergam as mesmas filas e os mesmos tópicos, porque são filas e distribuidores do Taba.

## O que é suportado

| Área | Suportado |
|---|---|
| Filas | `CreateQueue`, `DeleteQueue`, `GetQueueUrl`, `ListQueues` (prefixo, `MaxResults`, `NextToken`), `PurgeQueue` |
| Atributos e tags | `GetQueueAttributes`, `SetQueueAttributes`, `TagQueue`, `UntagQueue`, `ListQueueTags` |
| Mensagens | `SendMessage`, `SendMessageBatch`, `ReceiveMessage` (long polling, até 10), `DeleteMessage`, `DeleteMessageBatch`, `ChangeMessageVisibility`, `ChangeMessageVisibilityBatch` |
| Recursos da mensagem | `MessageAttributes` (String, Number, Binary) com `MD5OfMessageAttributes`, `MD5OfMessageBody`, `DelaySeconds` por mensagem e por fila (filas padrão), `ApproximateReceiveCount`, `SentTimestamp`, `SenderId` |
| Filas FIFO | Nomes `.fifo` com `FifoQueue=true`, `MessageGroupId`, `MessageDeduplicationId`, `ContentBasedDeduplication`, `SequenceNumber`, `MessageGroupId` e `MessageDeduplicationId` de volta no recebimento, fila de dead-letter nomeada na `RedrivePolicy` |
| Não suportado (erro claro) | `AddPermission`, `RemovePermission`, as tarefas de mover mensagens, `DelaySeconds` maior que 0 em fila FIFO, uma fila de dead-letter compartilhada por várias filas de origem |
| Tópicos do SNS | `CreateTopic` (de novo com o mesmo nome responde o mesmo ARN), `DeleteTopic`, `ListTopics`, `GetTopicAttributes`, `SetTopicAttributes`, `TagResource`, `UntagResource`, `ListTagsForResource` |
| Assinaturas do SNS | `Subscribe` com o protocolo `sqs`, `Unsubscribe`, `ListSubscriptions`, `ListSubscriptionsByTopic`, `GetSubscriptionAttributes`, `SetSubscriptionAttributes` |
| Publicação no SNS | `Publish`, `PublishBatch` (até 10), `Subject`, `MessageAttributes` (String, Number, Binary), `MessageStructure=json` |
| SNS não suportado (erro claro) | `RawMessageDelivery=true`, `FilterPolicy` e `FilterPolicyScope`, `DeliveryPolicy` e a `RedrivePolicy` de uma assinatura, tópicos FIFO (`.fifo`, `FifoTopic`), os protocolos `http`, `https`, `email`, `email-json`, `sms`, `lambda`, `application` e `firehose`, SMS e push móvel (`PhoneNumber`, `TargetArn`, aplicações de plataforma), `ConfirmSubscription`, `AddPermission`, `RemovePermission`, as políticas de proteção de dados |
| Aceito e ignorado | A `Policy` da fila (uma assinatura do SNS sempre a grava), `SqsManagedSseEnabled`, `KmsMasterKeyId`, `KmsDataKeyReusePeriodSeconds`, `DeduplicationScope`, `FifoThroughputLimit`, `ReceiveRequestAttemptId`; `ListDeadLetterSourceQueues` responde uma lista vazia; o `DisplayName` e a `Policy` de um tópico do SNS |

## As chaves de acesso

O SigV4 nunca envia o segredo, então o nó não consegue conferir uma assinatura com o hash que o token do Taba guarda. O gateway lê um **arquivo de credenciais** (`gateway.aws.credentials-file`) que liga cada `accessKeyId` ao seu `secret` e ao `token` do Taba cujas permissões e prefixos valem:

```json
{ "AKIAEXEMPLO": { "secret": "wJalrXUtnFEMI...", "token": "tb_1a2b3c.xxxxxxxxxxxx" } }
```

- O arquivo é montado como segredo em cada nó e lido de novo a cada `auth.reload-interval`. Um arquivo inválido na partida impede o nó de subir; um que fica inválido depois é ignorado e as chaves anteriores continuam valendo.
- A assinatura precisa ser recente (15 minutos para cada lado), cobrir o corpo e nomear o serviço a que se destina (`sqs` ou `sns`, que é também o que a encaminha; o mesmo arquivo serve aos dois). Segredo errado é `SignatureDoesNotMatch`, chave desconhecida `InvalidClientTokenId`, assinatura ausente `MissingAuthenticationToken`, antiga `RequestExpired`.
- As permissões do token decidem o que a chave pode (`create` para criar filas, `publish` para enviar, `consume` para receber, apagar e esconder, `manage` para apagar e esvaziar); uma recusa é `AccessDenied` (`AuthorizationError` no SNS). Um token com prefixos de tópico confina a chave a essas filas, e o `ListQueues` mostra só elas. No SNS valem as mesmas permissões sobre o tópico: `create` para criá-lo, `manage` para apagá-lo, assinar e cancelar a assinatura, `publish` para publicar; uma assinatura também exige que o prefixo da fila esteja dentro dos prefixos do token, e o `ListTopics` mostra só os tópicos que o token alcança.
- **Com a autenticação do Taba desligada** não precisa de arquivo, qualquer credencial é aceita e nenhuma assinatura é conferida (o nó avisa na partida).
- **Com a autenticação ligada e sem chaves** toda chamada é recusada (o nó avisa na partida).
- Credenciais temporárias de uma IAM role não podem ser conferidas sem a AWS: a aplicação precisa de chaves estáticas.

**O exemplo do Compose.** O `docker compose up -d` sobe o cluster com os dois gateways **ligados** (porta `9324` no HAProxy, para o SQS e o SNS) e uma chave de acesso de demonstração: o serviço `init` grava o `aws-credentials.json` no volume `secrets` com a chave `taba` / segredo `taba-secret`, que age com o **token raiz**. Serve só para experimentar o Taba; para qualquer uso real troque o arquivo pelas chaves das suas aplicações, cada uma ligada a um token próprio. `TABA_GATEWAY_SQS_ENABLED=false` e `TABA_GATEWAY_SNS_ENABLED=false` desligam. O padrão do nó não muda: desligado.

## Como uma fila é guardada

Uma fila é uma fila do Taba com o **mesmo nome**, então um client nativo alcança as mesmas mensagens pelo mesmo nome. Uma fila **FIFO** é a fila FIFO do Taba (`fifo: true`) do nome **sem** `.fifo`: `orders.fifo` é o tópico `orders`, porque um nome de tópico não aceita ponto. O nome diz o tipo, então uma fila padrão `orders` e uma FIFO `orders.fifo` não podem existir juntas (o segundo `CreateQueue` é `QueueNameExists`) e cada nome só encontra a fila do próprio tipo.

| SQS | No Taba |
|---|---|
| `MessageRetentionPeriod` | `ttl` da fila |
| `MaximumMessageSize` | `maxMessageBytes` |
| `RedrivePolicy` (`maxReceiveCount`) | `maxDeliveries`; as dead letters ficam no Taba em `<tópico>-dead-letter`, e a fila nomeada em `deadLetterTargetArn` é um alias dela (abaixo) |
| `FifoQueue` | `fifo` da fila, vindo do nome `.fifo`; não pode ser mudado |
| `ContentBasedDeduplication` | A tag `sqs.cbd` |
| `VisibilityTimeout`, `DelaySeconds`, `ReceiveMessageWaitTimeSeconds` | Tags `sqs.vt`, `sqs.delay`, `sqs.wait`, que as ações de tag nunca mostram |
| Tags da fila | Tags da fila (limites abaixo) |
| `ApproximateNumberOfMessages*` | `GET /stats/topics/{fila}` |
| `MessageGroupId`, `MessageDeduplicationId` | `groupId`, `deduplicationId` da mensagem |
| `SequenceNumber` | O `id` da mensagem (um UUID que cresce dentro de cada grupo) como número decimal |
| `QueueUrl` | `<gateway.sqs.public-url ou Host>/000000000000/<nome>` |
| `QueueArn` | `arn:aws:sqs:<região da assinatura>:000000000000:<nome>` |

**A fila de dead-letter.** O Taba guarda as dead letters de `orders` em `orders-dead-letter`, uma por fila de origem, mas uma aplicação do SQS cria a própria fila de dead-letter e a nomeia na `RedrivePolicy`. O gateway faz dessa fila um **alias**: marca-a (tag `sqs.dlqof`) como a fila de dead-letter de `orders`, e toda ação sobre ela (receber, apagar, contagens, esvaziar) vai para `orders-dead-letter`; `orders` guarda o nome na tag `sqs.dlq` para mostrá-lo de volta na `RedrivePolicy`. A fila precisa existir, ser do mesmo tipo da origem (FIFO com FIFO) e não ser a fila de dead-letter de outra origem (`UnsupportedOperation`). Apagar a origem a libera. As mensagens da fila alias não são FIFO no Taba, então a ordem de uma fila FIFO se perde na dead-letter dela.

**O grupo e o id de deduplicação.** O SQS aceita mais pontuação que o Taba em `MessageGroupId` e `MessageDeduplicationId`. Um feito de `A-Za-z0-9_-.:` vai como está; outro vai como `h.` e 40 dígitos hexadecimais do seu SHA-256, e a mensagem é guardada num envelope que mantém o original, que o recebimento devolve. Com `ContentBasedDeduplication` e sem `MessageDeduplicationId`, o id de deduplicação é o SHA-256 do corpo.

Os padrões de uma fila (visibilidade, atraso, espera) ficam na memória do gateway por 2 segundos: uma mudança pelo gateway é vista na hora, uma pela API nativa ou por outro nó, dentro desse tempo. `SetQueueAttributes`, `TagQueue` e `UntagQueue` leem as tags, alteram e gravam o mapa inteiro de volta (o `PATCH /topics/{topic}` substitui `tags`), então duas dessas chamadas na mesma fila ao mesmo tempo podem perder uma das mudanças.

**A mensagem.** O corpo de uma mensagem enviada sem atributos é guardado **como veio**, como `text/plain`: um consumidor nativo lê exatamente o que a aplicação enviou, e o que um client nativo publica é recebido pelo SQS. Com atributos, a mensagem é guardada como JSON, `{"tabaSqs":1,"body":"...","attributes":{"nome":{"type":"String","value":"..."}}}`, que um consumidor nativo consegue ler e reconhecer por `tabaSqs`. O servidor e os formatos em disco não mudam. O `ReceiptHandle` é `base64url("<id>:<receiptToken>")`, então apagar ou esconder uma mensagem não exige estado.

## SNS: tópicos e assinaturas

O SNS entrega uma publicação a todas as filas assinadas no tópico. O Taba já tem isso: o **distribuidor**, um tópico que não guarda mensagens e copia cada publicação para os seus **alvos exatos** ([09-topicos.md](09-topicos.md#alvos-exatos-de-um-distribuidor)) e para as filas cujo nome começa com um dos seus prefixos, em todos os nós. Assim, o gateway não faz fan-out e não guarda estado:

| SNS | No Taba |
|---|---|
| Tópico | Um distribuidor com o mesmo nome, criado pelo `CreateTopic`. O nome é um nome de tópico do Taba: letras, dígitos, `-` e `_`, até 100 caracteres, sem terminar em `-dead-letter` |
| `TopicArn` | `arn:aws:sns:<região da assinatura>:000000000000:<nome>` |
| Assinatura de uma fila | Um alvo exato do distribuidor, `match: all`, com o nome da fila (sem `.fifo`): alcança essa fila e nenhuma outra. Enquanto um nó de versão anterior está no cluster (o alvo é recusado com `409`), e nas assinaturas feitas por versões anteriores, é um prefixo com o nome da fila; os dois tipos são listados, contados e removidos |
| `SubscriptionArn` | O `TopicArn` e o nome da fila: `arn:aws:sns:<região>:000000000000:<tópico>:<fila>`. É feito dos dois nomes, então não precisa de estado, e é sempre confirmada (nunca pendente) |
| `Endpoint` da assinatura | O ARN da fila (`arn:aws:sqs:...:<fila>`). A fila precisa existir, ser uma fila SQS deste gateway e, no `.fifo`, ser FIFO |
| Tags do tópico | Tags do distribuidor (mesmos limites das tags da fila) |
| `Publish` | Uma publicação no distribuidor; o nó faz as cópias |
| `GetTopicAttributes` | `TopicArn`, `Owner`, `DisplayName`, `SubscriptionsConfirmed` (o número de assinaturas), `SubscriptionsPending` e `SubscriptionsDeleted` (0) |

O `Subscribe` é idempotente (a mesma fila dá o mesmo ARN), uma assinatura vale só para as publicações **depois** dela (o distribuidor aplica a mudança a partir do commit), um tópico guarda até **20** assinaturas (`SubscriptionLimitExceeded`); cada `Subscribe` e `Unsubscribe` é uma mudança dos alvos, aplicada pelo dono da definição, então dois no mesmo instante nunca perdem um ao outro, e o `DeleteTopic` e o `Unsubscribe` são idempotentes. Um tópico também é um distribuidor para a API nativa: um prefixo posto com `PATCH /topics/{tópico}` é uma assinatura para o SNS, e o que um client nativo publica nele chega às filas sem o envelope do SNS.

**A notificação.** A fila recebe o que o SNS entrega quando o `RawMessageDelivery` está desligado, como o texto de um documento JSON guardado como `text/plain`:

```json
{"Type":"Notification","MessageId":"...","TopicArn":"arn:aws:sns:us-east-1:000000000000:orders","Subject":"...","Message":"...","Timestamp":"2026-11-04T10:00:00.000Z","MessageAttributes":{"color":{"Type":"String","Value":"blue"}}}
```

`Subject` e `MessageAttributes` só aparecem quando a publicação os tem. O `MessageId` é feito pelo gateway antes da publicação, porque as cópias são mensagens diferentes do Taba e quem publica precisa do id único que está em todas. Os campos da assinatura (`Signature`, `SigningCertURL`, `UnsubscribeURL`) **não** estão lá: não há certificado da AWS para assinar, então uma aplicação que verifica a assinatura da notificação falha. O `MessageStructure=json` é lido: a fila recebe o texto `sqs` da mensagem, ou o `default` (a chave `default` é obrigatória, como no SNS).

**O que é recusado, nunca aceito e ignorado.** O distribuidor copia e não faz mais nada, então o que exigiria mais é um erro que o nomeia: `RawMessageDelivery=true` (a fila sempre recebe a notificação, com a mensagem no campo `Message`; uma aplicação que lê o corpo cru precisa ler esse campo para migrar), `FilterPolicy` (aceitá-la entregaria tudo), qualquer protocolo que não seja `sqs`, tópicos FIFO (o distribuidor não é FIFO), `MessageGroupId` e `MessageDeduplicationId` numa publicação, e os atributos de tópico ou assinatura que não estão na lista acima. O `DisplayName` e a `Policy` de um tópico são aceitos e não têm efeito (não há entrega por SMS nem e-mail, e o Taba não aplica política; o lado do SQS faz o mesmo com a política de uma fila).

**Uma cópia que falha.** Se o nó recusa a publicação (mais destinos que `topics.distributor.max-targets`), nada é copiado e a chamada falha. Se só algumas cópias falham, a chamada responde `InternalError` (falha do lado do servidor, então o SDK repete) e as filas que tinham a cópia recebem uma duplicata, o que o "ao menos uma vez" permite. O `PublishBatch` publica cada entrada por conta própria (até 10, uma publicação cada) e responde quais falharam.

## Diferenças do SQS

| Tema | SQS | Gateway do Taba |
|---|---|---|
| Nomes de fila | Até 80 caracteres, `.fifo` para FIFO | Os mesmos; um nome terminado em `-dead-letter` (antes do `.fifo`) é recusado (pertence ao Taba); `orders` e `orders.fifo` são o mesmo tópico, então só um deles existe |
| Tags | Chaves e valores livres | Chaves de 1 a 64 e valores de até 128 caracteres de `A-Za-z0-9_-.:`; até 20 tags por fila, três delas usadas pelo gateway quando a fila define os três atributos acima; o prefixo `sqs.` é reservado |
| Mensagens atrasadas nas contagens | `ApproximateNumberOfMessagesDelayed` | Contam como não visíveis (PRB-093); `Delayed` é sempre 0 |
| Padrão de `MessageRetentionPeriod` | 4 dias | O padrão do nó (14 dias) enquanto a fila não define |
| Sem `RedrivePolicy` | Sem limite de recebimentos | `maxDeliveries` do nó (10 por padrão); depois disso a mensagem vai para `<nome>-dead-letter` |
| `ReceiveMessage` da mesma mensagem | `ApproximateFirstReceiveTimestamp` | Não devolvido |
| `ReceiveRequestAttemptId`, `MessageGroupId` e `MessageDeduplicationId` em fila padrão | Usados na FIFO | Ignorados |
| Deduplicação em fila FIFO | O id vale na fila toda (por padrão) por 5 minutos | O id vale **dentro do grupo** por `fifo.dedup.window` (5 minutos por padrão): o mesmo id em dois grupos são duas mensagens |
| Recebimento de fila FIFO | Várias mensagens do mesmo grupo numa chamada | Uma mensagem por grupo em andamento: a próxima de um grupo é entregue depois do delete da anterior. `MaxNumberOfMessages` traz mensagens de grupos diferentes |
| `DelaySeconds` em fila FIFO | Permitido na fila; numa mensagem, só 0 | O Taba não tem atraso em fila FIFO: uma mensagem com `DelaySeconds` maior que 0 é `InvalidParameterValue` e o atributo da fila precisa ser 0 (`UnsupportedOperation`). `DelaySeconds=0` numa mensagem, no envio avulso ou no lote, é aceito como na AWS: SDKs como o .NET mandam o campo sempre que a aplicação o define, mesmo com 0 |
| Envio FIFO sem id de deduplicação | `InvalidParameterValue`, salvo `ContentBasedDeduplication` | O mesmo; sem `MessageGroupId`, `MissingParameter` |
| Fila de dead-letter | Qualquer fila do mesmo tipo, compartilhada por várias origens | Uma por fila de origem, criada por você e aliasada (acima) |
| Erros | `QueueDoesNotExist` com `AWS.SimpleQueueService.NonExistentQueue` | Os dois nomes, como a AWS: o protocolo JSON manda o primeiro em `__type` e o segundo em `x-amzn-query-error`; o Query manda o segundo |
| Rate limit | Por conta | Os `ratelimit.*` do nó, por chave; `ThrottlingException` / `RequestThrottled` |
| Nó em drain | n/a | A chamada é encaminhada a outro nó; sem nenhum, `ServiceUnavailable` com `Retry-After` (falha do lado do servidor, então o SDK tenta de novo) |

### Diferenças do SNS

| Tema | SNS | Gateway do Taba |
|---|---|---|
| Nomes | Um tópico e uma fila podem ter o mesmo nome | Dividem o espaço de nomes do Taba: um tópico `orders` e uma fila `orders` não existem juntos (PRB-098); `CreateTopic` num nome de fila é `InvalidParameter` |
| Assinaturas por tópico | Milhões | 20 (`SubscriptionLimitExceeded`) |
| Assinantes | HTTP, e-mail, SMS, Lambda, SQS, ... | Só filas SQS deste gateway, que precisam existir ao assinar |
| Entrega a uma fila | A notificação, ou a mensagem crua com `RawMessageDelivery` | Sempre a notificação (`RawMessageDelivery=true` é recusado) |
| Assinatura da notificação | Assinada pela AWS | Sem assinatura |
| `FilterPolicy` | Filtra por assinatura | Recusada |
| Tópicos FIFO | `.fifo` | Recusados (PRB-100) |
| `PublishBatch` | Um pedido | Uma publicação por entrada, então cada entrada conta para o rate limit |
| Tamanho da mensagem | 256 KiB | O mesmo; a soma de um lote também |
| Erros | `NotFound`, `InvalidParameter`, `AuthorizationError`, `Throttled` | Os mesmos códigos, no XML do protocolo Query |

## AMQP 0-9-1

Uma aplicação escrita para um client de RabbitMQ (AMQP 0-9-1: `RabbitMQ.Client`, `amqp-client`, `pika`, `amqplib`, `amqp091-go`, `lapin` e os frameworks sobre eles) pode usar o Taba **sem mudar o código**: ela aponta a URI de conexão para a porta AMQP de um nó do Taba. O gateway faz parte do nó, vem **desligado** (`gateway.amqp.enabled`, porta `gateway.amqp.port`, 5672; chaves em [22-configuracao.md](22-configuracao.md#gateway-amqp-0-9-1)). Não é uma instância separada: o mesmo processo atende a API do cliente, o gateway da AWS e a porta AMQP.

```
amqp://qualquer-usuario:<token do Taba>@taba.example.com:5672/
```

**O perfil atendido:** filas de trabalho (o exchange padrão), `fanout`, roteamento por chave (`direct`, `topic`, `headers`, `exchange.bind`), dead-letter e TTL, com publisher confirms, `basic.qos`, `basic.get` e `basic.consume`. As filas stream do RabbitMQ são tópicos do tipo stream do Taba ([abaixo](#filas-do-tipo-stream)). O que não tem tradução fiel (ordem estrita, prioridades, direct reply-to, transações) é **recusado na declaração**, com mensagem que nomeia o argumento: falhar ao iniciar é melhor do que degradar em produção.

### Como uma conexão é atendida

```
client de RabbitMQ ──AMQP 0-9-1──▶ gateway.amqp.port ──▶ gateway/connection (listener, limites, TLS, drain)
                                                          └─▶ gateway/amqp (codec, canais, tradução)
                                                                ├─▶ API do cliente (no processo): declarações, publicações, acks
                                                                └─▶ núcleo de stream (engine/stream): entregas empurradas
```

- **A senha é um token do Taba**, lido do `PLAIN` ou do `AMQPLAIN`; o usuário é ignorado e não há arquivo de credenciais. O token é conferido com `GET /auth/me` quando a conexão abre (um inválido é `403 ACCESS_REFUSED`), e as permissões e os prefixos de tópico dele valem para tudo o que a conexão faz: `create` para declarar, `publish` para publicar, `consume` para ler e confirmar, `manage` para apagar, esvaziar e fazer bind. Uma recusa fecha o canal com `403`.
- **O único virtual host é `/`.** Outro responde `530 NOT_ALLOWED` e fecha a conexão.
- **Um token revogado fecha a conexão.** A identidade é conferida de novo a cada 30 segundos; quando o token foi removido ou não autentica mais, a conexão fecha com `320 CONNECTION_FORCED`.
- **TLS:** como nas outras portas, o lugar recomendado é o balanceador, porque o token vai no handshake do AMQP. O nó também pode atender AMQPS na `gateway.amqp.tls-port` (5671), que só abre com `gateway.amqp.tls.cert-file` e `gateway.amqp.tls.key-file`; o certificado é lido quando o nó inicia.
- **Declarações e publicações são chamadas à API do cliente, feitas no processo** com o token da conexão, como no gateway da AWS; então o rate limit, o encaminhamento no drain e as métricas são os de qualquer client. **As entregas empurradas não passam pelo roteador:** cada conexão tem uma sessão do núcleo de stream ([12-entrega.md](12-entrega.md#entrega-empurrada-o-núcleo-de-stream)), e o gateway confere a permissão e o prefixo quando o consumidor assina.
- **As publicações vão em lotes (D265).** As publicações que chegam juntas para um destino são um `POST …/messages/batch` (até 100), com até 8 lotes em voo por conexão, cada um numa task própria; os confirms e os `basic.return` saem na ordem da publicação, e qualquer outro método espera as publicações anteriores (um `basic.get` logo depois de um `basic.publish` acha a mensagem). Os acks que chegam juntos também são uma chamada de lote. Uma conexão publicando com confirms chega a cerca de 21.000 msg/s num nó de 4 núcleos ([38-benchmarks.md](38-benchmarks.md#resultados)).
- **Limites por nó:** `gateway.amqp.max-connections` (10000) e `gateway.amqp.accept-rate` (200 conexões novas por segundo); acima deles a conexão é recusada (`taba.gateway.connection.refused`). O `gateway.amqp.heartbeat` (60 s) é proposto no `connection.tune`; uma conexão calada por dois heartbeats é fechada.
- **Drain:** um nó que drena fecha toda conexão AMQP com `connection.close 320`; o que não foi confirmado volta para a fila na hora, e o client reconecta em outro nó (pelo balanceador). Os eventos `taba.gateway.connection.opened`, `.closed` e `.refused` estão no [13-observabilidade.md](13-observabilidade.md).

### Nomes

| AMQP | No Taba |
|---|---|
| Fila cujo nome é um nome de tópico válido | Uma fila com o mesmo nome |
| Fila com pontos (`orders.created`) | `orders_created` |
| Qualquer outro nome (mais de 100 caracteres, outros símbolos) | Um nome derivado, parte legível mais um hash |
| Exchange `E` | O distribuidor `E-exchange` (pontos viram sublinhados, depois a mesma regra) |
| Fila nomeada pelo servidor (`queue.declare` com nome vazio) | `amq.gen-…`: volátil, da conexão e apagada quando ela fecha |

O nome original fica na tag `amqp.name` (ou `h:` mais um hash, quando não cabe numa tag); os argumentos da declaração em `amqp.args`; um exchange tem `amqp.exchange` e `amqp.type`. As tags `amqp.*` são reservadas, como as `sqs.*`. Dois nomes AMQP que viram o mesmo tópico: a segunda declaração é recusada com `406 PRECONDITION_FAILED`, nunca são juntadas. Uma fila do Taba criada pela API nativa é vista pelo AMQP com o próprio nome; uma fila FIFO aparece como fila comum (não se declara fila FIFO pelo AMQP).

### Mensagens

Uma mensagem do Taba tem corpo, `contentType` e, numa fila FIFO, grupo e id de deduplicação ([10-publicacao.md](10-publicacao.md)); o AMQP tem propriedades e headers. Então:

- **Uma mensagem sem `content_type`, sem headers e sem outra propriedade, publicada no exchange padrão,** é guardada **como está**: o corpo exato, `contentType` `text/plain; amqp=none` (corpo UTF-8) ou `application/octet-stream; amqp=none`. Um consumidor nativo lê exatamente o que foi publicado, e o `amqp=none` diz ao gateway para não devolver `content_type`.
- **Qualquer outra mensagem** vai no **envelope `tabaAmqp`**, um corpo JSON (`application/json`) com o corpo (texto, ou base64 quando não é UTF-8), as propriedades (`content_type`, `content_encoding`, `correlation_id`, `reply_to`, `expiration`, `message_id`, `timestamp`, `type`, `app_id`), os headers com o tipo de cada campo (inteiros de cada tamanho, floats, decimais, timestamps, tabelas e arrays aninhados) e o exchange e a routing key da publicação. O AMQP recebe tudo de volta exatamente; um consumidor nativo lê o envelope. Quase todo framework põe headers, então na prática a maioria das mensagens tem envelope.
- **Ignorados:** `delivery_mode` (o Taba sempre grava e replica), `priority`, `user_id`.
- **`expiration` por mensagem:** fica no envelope; uma mensagem vencida antes de ser entregue é confirmada pelo gateway em vez de entregue.
- `redelivered` é `deliveryCount > 1`.

### Exchanges e bindings

| Exchange | No Taba |
|---|---|
| Padrão (`""`), a routing key é a fila | Publicação direto no tópico da fila. Fila que não existe: a mensagem é descartada e confirmada; com `mandatory`, volta com `basic.return 312 NO_ROUTE` |
| `amq.direct`, `amq.fanout`, `amq.topic`, `amq.headers`, `amq.match` | Existem desde o início (criados no primeiro uso); `amq.*` não pode ser declarado |
| `fanout`, `direct`, `topic`, `headers` | Um distribuidor; `queue.bind` inclui um **alvo exato** com `match` `all`, `exact`, `topic` ou `headers` ([09-topicos.md](09-topicos.md#alvos-exatos-de-um-distribuidor)); `queue.unbind` o remove |
| `exchange.bind` | Um alvo que é outro distribuidor (ciclos recusados, no máximo 8 níveis) |
| Tipos de plugin (`x-delayed-message`, `x-consistent-hash`, ...), `alternate-exchange` | Recusados, `406` |

A publicação num distribuidor leva a routing key (e os headers, para `match: headers`), que só escolhem os alvos e não são gravados ([10-publicacao.md](10-publicacao.md#roteamento-por-chave)). Uma publicação que não casa com nenhuma fila é descartada e confirmada, ou devolvida com `mandatory`, como no RabbitMQ. Os alvos precisam de todos os nós nesta versão ([09-topicos.md](09-topicos.md#alvos-exatos-de-um-distribuidor)): durante um upgrade gradual, um `queue.bind` num exchange que não é o padrão é recusado.

### Consumo e confirmação

| AMQP | No Taba |
|---|---|
| `basic.get` | Um `GET …/messages` com `maxMessages=1`, `waitTime=0`; vazio é `get-empty` |
| `basic.consume` | Uma assinatura da sessão de stream da conexão; cada entrega vira `basic.deliver` |
| `basic.qos` (por consumidor ou `global`) | O crédito da assinatura; `0` é `gateway.amqp.prefetch-max` (1000). Em voo por conexão: no máximo `gateway.amqp.max-inflight` (10000) |
| `basic.ack` (`multiple`) | Acks em lote |
| `basic.nack` / `basic.reject` com requeue | Visibilidade `0` em lote: a mensagem fica pronta na hora |
| `basic.nack` / `basic.reject` sem requeue | Para a dead-letter (abaixo), ou descartada quando a fila não tem |
| Mensagem sem confirmação | A visibilidade (30 s) é renovada enquanto o consumidor a segura, até o `gateway.amqp.consumer-timeout` (30 min); depois o canal fecha com `406 PRECONDITION_FAILED`, como o `consumer_timeout` do RabbitMQ |
| `basic.cancel`, canal ou conexão fechados | Tudo o que não foi confirmado volta na hora, como reentregue |
| `channel.flow` | Pausa as entregas do canal |
| `basic.recover` | Devolve o que o canal não confirmou |
| Publisher confirms (`confirm.select`) | `basic.ack` quando o nó gravou a mensagem, `basic.nack` quando falhou |

### Declarações

| Argumento ou flag | Taba |
|---|---|
| `durable`, `x-queue-type: classic` ou `quorum` | Aceitos: uma fila do Taba é sempre gravada e replicada |
| `x-queue-type: stream` | Um stream do Taba de uma partição ([abaixo](#filas-do-tipo-stream)) |
| `x-delivery-limit` N | `maxDeliveries` N+1, até 999. **Sem ele, 1000** (as filas quorum do RabbitMQ 4 têm 20) |
| `x-message-ttl` | O `ttl` da fila, arredondado para cima em segundos, de 60 s a 365 dias; abaixo de 60 s é recusado |
| `x-expires`, `auto-delete` | Fila volátil, ociosidade de no mínimo 60 s |
| `exclusive` com nome gerado pelo servidor | Fila volátil da conexão, apagada quando ela fecha |
| `exclusive` com nome | Recusado (`406`) |
| `x-dead-letter-exchange` `""` com `x-dead-letter-routing-key` nomeando uma fila | O alias de dead-letter (abaixo) |
| Qualquer outro `x-dead-letter-exchange` | Recusado (`406`) |
| `x-max-priority`, `x-max-length`, `x-max-length-bytes`, `x-overflow`, `x-single-active-consumer`, `x-dead-letter-strategy` | Recusados (`406`) |
| Redeclaração com outras flags ou argumentos | `406 PRECONDITION_FAILED`, como no RabbitMQ |
| `tx.select`, `amq.rabbitmq.reply-to` | `540 NOT_IMPLEMENTED`, fecha a conexão; uma fila nomeada pelo servidor atende o RPC clássico |

As contagens do `queue.declare-ok` são aproximadas: as mensagens vêm das estatísticas da fila, os consumidores são os do nó da conexão.

### Filas do tipo stream

Uma fila declarada com `x-queue-type: stream` é um **tópico do tipo stream do Taba com uma partição** ([53-streams.md](53-streams.md), D326): publicar nela (direto ou por um binding de exchange) acrescenta um registro, e ler nunca remove. O mesmo stream é lido pela API de cliente e, com a sua única partição, pelo Kafka.

| AMQP | No Taba |
|---|---|
| `queue.declare` | `durable`, sem `auto-delete` nem `exclusive`; o resto é `406` |
| `x-max-age` (`Y`, `M`, `D`, `h`, `m`, `s`) | O `ttl` do stream, de 60 s a 365 dias |
| `x-max-length-bytes` | O `maxBytes` do stream |
| `x-stream-max-segment-size-bytes`, `x-stream-filter-size-bytes`, `x-initial-cluster-size`, `x-queue-leader-locator` | Aceitos e ignorados |
| Qualquer outro argumento | `406`, nomeando o argumento |
| `basic.consume` com `x-stream-offset` | `first`, `last` (o último registro), `next` (o padrão), um offset, um instante ou um intervalo antes de agora (`1h`, `30m`). Um offset fora do log começa na ponta mais próxima |
| `basic.qos` | **Obrigatório** (prefetch acima de 0): é o único controle de fluxo |
| `basic.ack`, `basic.nack`, `basic.reject` | Só devolvem o crédito; a posição é da aplicação |
| Toda entrega | Leva o cabeçalho `x-stream-offset` |
| `no-ack`, `basic.get` | `540`, fecha a conexão |
| `queue.purge`, `x-stream-filter` | `406`: registros saem de um stream pela retenção |
| Um stream de mais de uma partição (criado pela API ou pelo Kafka) | Publicado pelo AMQP, não consumido (`406`) |
| `queue.delete` | Remove o stream |

Não há grupo de consumo: cada consumidor AMQP lê da sua própria posição, como no RabbitMQ.

### Dead-letter

O Taba manda uma mensagem para `{fila}-dead-letter` quando ela passa de `maxDeliveries` e, agora, também quando o consumidor pede ([12-entrega.md](12-entrega.md#dead-letter-a-pedido)). Uma fila declarada com `x-dead-letter-exchange: ""` e `x-dead-letter-routing-key: Q` faz de `Q` um **alias** da dead-letter dela: as rejeitadas (`reject`/`nack` sem requeue, motivo `rejected`) e as que passaram do limite (motivo `delivery_limit`) são lidas em `Q`, com o header `x-death` e os `x-first-death-*` montados a partir de onde e por que foram. `Q` **precisa ser declarada antes** da fila de origem; uma origem por fila de dead-letter. Uma mensagem vencida (`x-message-ttl`) é apagada, nunca vai para a dead-letter.

### Ordem

**Uma fila do Taba não mantém a ordem de uma fila do RabbitMQ.** As mensagens se espalham pelo anel e a entrega alterna de propósito ([12-entrega.md](12-entrega.md)); uma aplicação que depende de ordem processa na ordem errada, sem nenhum erro. Uma fila FIFO mantém a ordem por grupo, mas tem uma mensagem em voo por grupo, então um consumidor que espera N mensagens para dar `ack multiple` esperaria para sempre. Uma aplicação com um consumidor e `prefetch 1` é um sinal comum de dependência de ordem: confira antes de migrar.

### Diferenças do RabbitMQ

| | RabbitMQ | Taba |
|---|---|---|
| Usuários e virtual hosts | Usuários com senha, vários vhosts | A senha é um token; só `/` |
| Ordem de uma fila | Mantida, salvo requeue e consumidores concorrentes | Não mantida (acima) |
| Limite de entregas padrão | 20 (quorum, 4.x) | 1000 |
| Dead-letter | Qualquer exchange, ao rejeitar, vencer e transbordar | Uma fila, ao rejeitar e ao passar do limite; vencer apaga |
| Policies | Aplicam argumentos às filas por padrão de nome | Não são lidas: declare os argumentos |
| Prioridades, limites de tamanho de uma fila, transações, direct reply-to | Suportados | Recusados |
| Filas do tipo stream | Protocolo próprio (porta 5552) e AMQP | Só AMQP ([acima](#filas-do-tipo-stream)) |
| Contagens do `queue.declare-ok` | Exatas | Aproximadas |

### Limites conhecidos do gateway AMQP

Os que têm tarefa estão no [roadmap](32-roadmap.md#gateways); os outros são limites aceitos ([30-decisoes.md](30-decisoes.md#problemas-resolvidos-prb)):

- As entregas de um consumidor não contam no limite de taxa (PRB-115), nem como uso de uma fila volátil (PRB-120): declare sem `x-expires` uma fila consumida por muito tempo.
- Um token revogado mantém a conexão por até 30 segundos (PRB-116); um certificado AMQPS renovado precisa reiniciar o nó (PRB-117).
- Uma fila de dead-letter é declarada antes da origem e serve uma origem (PRB-119).
- Os tetos de `gateway.amqp.*` são valores iniciais (PRB-121), e uma mensagem publicada pelo SQS é lida pelo AMQP com o envelope do SQS como corpo (PRB-122).

### Antes de migrar: check-amqp

`taba gateway check-amqp <definitions.json>` lê as definições que um RabbitMQ exportou (`rabbitmqctl export_definitions`, ou a interface de gerenciamento) e aplica a elas as regras do gateway: mostra como **erro** o que o gateway recusaria (argumentos de fila, tipos de exchange, bindings, fila de dead-letter ausente do arquivo, duas filas guardadas como o mesmo tópico, virtual host diferente de `/`) e como **aviso** o que funciona diferente (sem `x-delivery-limit`, `x-message-ttl`, policies, ordem). Sai com `1` quando há erro e `2` quando o arquivo não pode ser lido. Não precisa de nó; `TABA_TOPICS_DEAD_LETTER_SUFFIX` dá o sufixo do cluster quando não é o padrão.

### O exemplo do Compose e o Kubernetes

`docker compose up -d` sobe o cluster com o AMQP **ligado**, porta `5672` no HAProxy (um `frontend` `mode tcp` com timeouts acima do heartbeat): `amqp://qualquer-usuario:<token raiz>@localhost:5672/`, com o token raiz no volume `secrets`. É só para experimentar o Taba. No chart Helm, `gateway.amqp.enabled` abre a porta nos pods e cria o Service `<release>-amqp`, com tipo, anotações e origens liberadas próprios (TCP não passa pelo Ingress), e `gateway.amqp.tls.secretName` liga o AMQPS no nó ([34-chart-helm.md](34-chart-helm.md)).

## Kafka

Uma aplicação escrita para o Kafka (o `kafka-clients` de Java, a librdkafka e o que é feito sobre ela — `confluent-kafka-python`, `Confluent.Kafka`, `rdkafka` —, `franz-go`, `kafkajs`, `kafka-python`, e os frameworks em cima deles) pode usar os **tópicos do tipo stream** do Taba ([53-streams.md](53-streams.md)) sem mudar o código: ela aponta o `bootstrap.servers` para a porta Kafka de um nó do Taba. O gateway faz parte do nó, vem **desligado** (`gateway.kafka.enabled`, porta `gateway.kafka.port`, 9092; chaves em [22-configuracao.md](22-configuracao.md#gateway-kafka)).

```
bootstrap.servers=taba.example.com:9092
security.protocol=SASL_PLAINTEXT          # SASL_SSL atrás de um balanceador com TLS
sasl.mechanism=PLAIN
sasl.jaas.config=... username="qualquer" password="<token do Taba>";
compression.type=none
```

**Um tópico do Kafka é um stream do Taba**, e só um stream: as filas e os distribuidores não aparecem por esta porta. Um registro produzido por um client Kafka é lido por um consumidor nativo do stream, e o contrário também, porque o stream guarda o RecordBatch v2 do Kafka byte a byte (D291).

### Como uma conexão Kafka é atendida

```
client Kafka ──protocolo Kafka──▶ gateway.kafka.port ──▶ gateway/connection (listener, limites, TLS, drain)
                                                          └─▶ gateway/kafka (codec, pedidos em ordem)
                                                                ├─▶ API do cliente (no processo): produce, fetch, offsets, metadata, tópicos
                                                                └─▶ motor de streams: grupos de consumidores
```

- **Um broker.** Todo nó responde o `Metadata` com **um broker, id 0, em `gateway.kafka.advertised-address`**, líder de todas as partições (D321). O endereço é o do balanceador na frente dos nós: toda conexão do client vai para lá e qualquer nó a atende, entregando cada partição ao primário dela pela porta do cluster, como para qualquer client da API (D305). Um client nunca precisa alcançar um nó em particular, então os nós ficam atrás do balanceador e um nó que sai não muda nada para o client.
- **Produce, Fetch, ListOffsets, Metadata e a administração de tópicos são chamadas à API do cliente, feitas no processo** com o token da conexão, no formato binário de lotes (`application/vnd.taba.batch`). Assim as permissões e os prefixos do token, o limite de taxa, o encaminhamento do drain e as métricas são os de todo client, e um lote viaja como os bytes que o client escreveu. **Os grupos de consumidores vão ao motor de streams** (D322, abaixo), depois que o gateway confere a permissão `consume`.
- **O SASL/PLAIN leva o token como senha** (D324); o nome do usuário é ignorado. Com a autenticação ligada, só `ApiVersions`, `SaslHandshake` e `SaslAuthenticate` são respondidos antes dele; qualquer outra coisa fecha a conexão, como o Kafka faz. Um token ruim é `SASL_AUTHENTICATION_FAILED`; outro mecanismo é `UNSUPPORTED_SASL_MECHANISM`. Com a autenticação desligada (o perfil de um nó), não precisa de SASL.
- **Pedidos em sequência (pipelining):** os pedidos de uma conexão são atendidos até `gateway.kafka.max-inflight` (16) ao mesmo tempo e respondidos na ordem deles; um `Produce` com `acks=0` não recebe resposta, como no Kafka. Um pedido maior que `gateway.kafka.max-request-bytes` (100 MB) fecha a conexão.
- **TLS:** o lugar recomendado é o balanceador. O nó também pode atender TLS ele mesmo em `gateway.kafka.tls-port` (9093), com o endereço anunciado dele, que só abre com `gateway.kafka.tls.cert-file` e `gateway.kafka.tls.key-file`.
- **Limites por nó:** `gateway.kafka.max-connections` (10000) e `gateway.kafka.accept-rate` (200 conexões novas por segundo); acima deles uma conexão é fechada, porque o Kafka não tem como recusar uma. **Drain:** um nó em drain fecha as conexões Kafka depois de responder o que já tinha lido; o client reconecta pelo balanceador.

### O que o gateway Kafka suporta

| API | Versões | O que faz no Taba |
|---|---|---|
| `ApiVersions` | 0 a 3 | A lista abaixo |
| `SaslHandshake`, `SaslAuthenticate` | 1; 0 a 1 | `PLAIN` com o token como senha |
| `Metadata` | 0 a 8 | Os streams que o token alcança, um broker; um tópico que não existe só é criado com `gateway.kafka.auto-create-topics` |
| `Produce` | 3 a 8 | `POST /topics/{topic}/messages?partition=` com o lote; `acks` 0, 1 e -1 viram `none`, `leader` e `quorum` |
| `Fetch` | 4 a 11 | `GET …/messages?partition=&offset=` com os lotes como estão no disco; espera até `max_wait_ms` (no máximo 20 s) |
| `ListOffsets` | 1 a 5 | Início (`-2`), fim (`-1`, o fim confirmado) ou o primeiro registro no instante pedido ou depois dele |
| `InitProducerId` | 0 a 1 | Um produtor idempotente novo (D298); um `transactional.id` é recusado (`TRANSACTIONAL_ID_AUTHORIZATION_FAILED`, D295) |
| `FindCoordinator` | 0 a 2 | O único broker |
| `JoinGroup`, `SyncGroup`, `Heartbeat`, `LeaveGroup` | 0 a 5; 0 a 3; 0 a 3; 0 a 3 | Os grupos do motor de streams (abaixo) |
| `OffsetCommit`, `OffsetFetch` | 2 a 7; 1 a 5 | O offset confirmado do grupo do Taba |
| `CreateTopics`, `DeleteTopics`, `CreatePartitions` | 0 a 4; 0 a 3; 0 a 1 | Um stream: criado, removido (nunca uma fila ou um distribuidor), aumentado |

**Só as versões anteriores à codificação flexível** (KIP-482) são atendidas, mais o `ApiVersions` v3 (D323). Todo client da suíte as negocia: o client usa, para cada API, a maior versão que os dois lados conhecem. Não há sessões de fetch (KIP-227): todo `Fetch` é completo, o que os clients aceitam.

Um `CreateTopics` transforma as configurações que o Taba tem nos campos do stream: `cleanup.policy` vira `cleanupPolicy` ([compactação](53-streams.md#compactação)), `retention.ms` vira `ttl` (segundos, arredondados para cima), `retention.bytes` vira `maxBytes`, `max.message.bytes` vira `maxMessageBytes`, e `local.retention.ms` e `local.retention.bytes` viram `localTtl` e `localMaxBytes` ([armazenamento em camadas](53-streams.md#backup-em-s3-e-armazenamento-em-camadas); valores negativos são ignorados). Um tópico só compactado ignora os `retention.*`; os outros (`segment.*`...) são aceitos e não têm efeito. Um valor que não é número, uma política que o Taba não conhece ou camadas sem o backup em S3 é `INVALID_CONFIG`; um registro sem chave num tópico compactado é `INVALID_RECORD`. O fator de replicação e a distribuição das réplicas são ignorados: vale o `write.quorum` do cluster.

### Grupos de consumidores

Um grupo de consumidores do Kafka é o grupo de consumidores do Taba de cada tópico que ele assina, com a mesma regra de dividir as partições de um membro HTTP (D293): um membro Kafka e um membro nativo do mesmo grupo dividem as partições. O protocolo do Kafka tem um membro líder que calcula a distribuição; o gateway mantém o protocolo, mas não a escolha (D322):

- **O `JoinGroup` responde a todo membro como o líder**, com os membros do grupo, e a geração é calculada dos membros e das partições dos tópicos assinados, de modo que todo nó e todo membro veem o mesmo número.
- **O `SyncGroup` dá a cada membro a parte do grupo do Taba** (a partição `p` para o membro `p % n`, membros em ordem), qualquer que seja a distribuição que o client calculou. O assignor do client (`range`, `cooperative-sticky`...) não escolhe.
- **Uma mudança dos membros ou das partições** é respondida com `REBALANCE_IN_PROGRESS` no heartbeat seguinte, e os membros entram de novo.
- **Os membros são conhecidos no nó que recebeu o `JoinGroup`.** Um heartbeat que chega a outro nó (uma conexão nova pelo balanceador) é `UNKNOWN_MEMBER_ID`, e o membro entra de novo: um rebalanceamento, nunca uma perda (PRB-144).
- **`OffsetCommit` e `OffsetFetch` são o offset confirmado do grupo** em cada partição (`GET /topics/{topic}/partitions` o mostra). O `OffsetFetch` com uma lista nula responde cada partição em que o grupo tem um offset.

### Nomes do Kafka

Um nome de tópico do Kafka pode ter pontos, e um nome de tópico do Taba não pode. O gateway usa a regra das filas do AMQP ([acima](#nomes)): um nome válido fica, `orders.created` vira `orders_created`, outro vira um nome derivado; um tópico criado pelo gateway guarda o nome do Kafka na tag `kafka.name`, e o `Metadata` mostra esse nome (D325). Um pedido nomeia o tópico que o client conhece; a resposta leva o mesmo nome. `orders.created` e `orders_created` são o mesmo stream; no Kafka eles colidem (o Kafka recusa o segundo com `INVALID_TOPIC_EXCEPTION`, o Taba com `TOPIC_ALREADY_EXISTS`).

### Registros e erros

O lote que o client escreveu é conferido (CRC-32C, tamanhos) e guardado como chegou. **Um lote comprimido é recusado** (`UNSUPPORTED_COMPRESSION_TYPE`, D307): use `compression.type=none` (o `franz-go` e alguns frameworks comprimem por padrão). Os erros do Taba viram os códigos do Kafka:

| Taba | Kafka |
|---|---|
| `topic.not-found`, um tópico que não é stream, uma partição fora do intervalo | `UNKNOWN_TOPIC_OR_PARTITION` |
| `stream.offset-out-of-range` | `OFFSET_OUT_OF_RANGE` |
| `stream.out-of-order-sequence` | `OUT_OF_ORDER_SEQUENCE_NUMBER` |
| `stream.primary-unavailable`, `cluster.node-draining` | `NOT_LEADER_OR_FOLLOWER`, `REQUEST_TIMED_OUT` (o client tenta de novo) |
| `cluster.quorum-unavailable` | `NOT_ENOUGH_REPLICAS` |
| `message.too-large` | `MESSAGE_TOO_LARGE` |
| `auth.out-of-scope`, uma permissão que falta | `TOPIC_AUTHORIZATION_FAILED` |
| `rate-limit.exceeded` | `THROTTLING_QUOTA_EXCEEDED` |
| `topic.already-exists`, `validation.invalid-name` | `TOPIC_ALREADY_EXISTS`, `INVALID_TOPIC_EXCEPTION` |

### Diferenças do Kafka

| | Kafka | Taba |
|---|---|---|
| Brokers | Cada um no `Metadata`, o client conecta no líder | Um broker no endereço anunciado; o nó entrega a partição ao primário dela |
| Autenticação | SASL (PLAIN, SCRAM, OAUTHBEARER), mTLS, ACLs | SASL/PLAIN com um token; as permissões e os prefixos do token |
| Compressão | gzip, snappy, lz4, zstd | Recusada (`compression.type=none`) |
| Transações, exactly-once | Suportadas | Recusadas (só o produtor idempotente) |
| Distribuição de um grupo | Escolhida pelo assignor do membro líder | A parte do Taba (`p % n`) |
| Criação automática de tópicos | Ligada por padrão | Desligada por padrão (`gateway.kafka.auto-create-topics`) |
| `DescribeGroups`, `ListGroups`, `DescribeConfigs`, `DeleteRecords`, APIs de ACL e de cota | Suportadas | Não atendidas: `kafka-consumer-groups.sh` e ferramentas parecidas não funcionam (PRB-145) |
| Compactação (`cleanup.policy=compact`) | Suportada | Suportada ([53](53-streams.md#compactação)) |

### Limites conhecidos do gateway Kafka

Os que têm tarefa estão no [roadmap](32-roadmap.md#gateways); os outros estão no marco 8 do roadmap:

- Um heartbeat por outro nó é um rebalanceamento (PRB-144), e um commit de um membro Kafka encerra as concessões dos membros nativos do mesmo grupo naquela partição (PRB-146).
- As APIs de administração e de monitoramento dos grupos e das configurações não são atendidas (PRB-145), e não há sessões de fetch nem versões flexíveis (PRB-143).
- Um client Kafka ainda não produz num distribuidor (D303, PRB-147).

### O exemplo do Compose e o Kubernetes no Kafka

`docker compose up -d` sobe o cluster com o gateway Kafka **ligado**, porta `9092` no HAProxy (`mode tcp`), e todo nó anuncia `localhost:9092`: um client na mesma máquina usa `bootstrap.servers=localhost:9092` com SASL/PLAIN e o token raiz. No chart Helm, `gateway.kafka.enabled` abre a porta nos pods e cria o Service `<release>-kafka`; os nós anunciam esse Service (`<release>-kafka.<namespace>.svc:9092`), a não ser que `gateway.kafka.advertisedAddress` dê o endereço externo de um `LoadBalancer`, e `gateway.kafka.tls.secretName` liga o TLS no nó ([34-chart-helm.md](34-chart-helm.md)).

## Monitoramento

Todo gateway **conta** o que atende, por protocolo (`sqs`, `sns`, `amqp`, `kafka`): as conexões que abre, fecha e recusa (as longas, AMQP e Kafka) e as chamadas que faz à API do cliente, uma chamada que termina em falha contando como erro. Os contadores do nó saem como as métricas `taba.gateway.*` ([13-observabilidade.md](13-observabilidade.md#gateways)); a contagem fica nos dois pontos que todo protocolo já atravessa (`gateway/connection` para as conexões e `gateway/backend`, a única porta à API do cliente, para as chamadas), então custa um `fetch_add` atômico e nenhum código próprio. As mensagens por protocolo ainda faltam (PRB-162).

Os mesmos números são lidos em JSON, por nó, em `GET /nodes/{nodeId}/gateways` ([16-api-cliente.md](16-api-cliente.md#cluster-e-nós-permissão-admin)): uma entrada por protocolo, na ordem `sqs`, `sns`, `amqp`, `kafka`, com `enabled` e `port` — que vêm da configuração, não dos contadores, porque um gateway ligado e nunca usado não tem contador nenhum — e com `connections` (abertas agora), `connectionsTotal`, `connectionsClosed`, `connectionsRefused`, `requests` e `errors`. A porta de operação responde o mesmo para o nó que recebe a chamada, em `GET /node/gateways` ([17-api-operacao.md](17-api-operacao.md)), e é para lá que um nó encaminha quando não é o nó endereçado.

## Testes

Os SDKs nativos da AWS de seis linguagens (C#, Java v1 e v2, Rust, Go, Python, Node.js; uma versão atual e uma mais antiga, do protocolo Query, de cada) rodam os mesmos arquivos de cenário contra o gateway, e contra emuladores para provar que os cenários estão certos: [connectors/gateway-contract/README.md](../../connectors/gateway-contract/README.md). Os clients AMQP 0-9-1 nativos de seis linguagens (C#, Java, Rust, Go, Python, Node.js; uma versão atual e uma mais antiga onde as duas estão em uso) rodam os mesmos cenários AMQP contra o gateway e contra o RabbitMQ real (3.13 e 4.x), o que prova que os cenários estão certos: [connectors/gateway-contract-broker/README.md](../../connectors/gateway-contract-broker/README.md). A mesma suíte roda os clients Kafka nativos de seis linguagens (o `kafka-clients` de Java 4.x e 3.x, a librdkafka pelo `Confluent.Kafka` e pelo `rdkafka`, `franz-go`, `kafka-python`, `kafkajs`) contra o gateway e contra o Apache Kafka 3.9 e 4.1 (`--protocol kafka`). Os testes do próprio nó estão em `crates/taba-node/src/gateway/**/tests.rs` (unidade) e `crates/taba-node/tests/gateway_sqs.rs` e `crates/taba-node/tests/gateway_sns.rs` e `crates/taba-node/tests/gateway_amqp.rs` e `crates/taba-node/tests/gateway_kafka.rs` (um nó real, pedidos escritos à mão).

## Fontes e provas

- `crates/taba-node/src/gateway/` (o mapa de módulos está em [04-arquitetura.md](04-arquitetura.md)), `config/params/mod.rs` (as chaves).
- Casos de uso `UC-GTW-001` a `UC-GTW-051` em [26a](26a-casos-de-uso-implementados.md); testes em `crates/taba-node/src/gateway/**/tests.rs`, `crates/taba-node/tests/gateway_sqs.rs`, `crates/taba-node/tests/gateway_sns.rs`, `crates/taba-node/tests/gateway_amqp.rs` e `crates/taba-node/tests/gateway_kafka.rs`.
- A suíte de contrato dos SDKs nativos: `connectors/gateway-contract/`; dos clients AMQP e Kafka nativos, contra o Taba e o RabbitMQ e o Kafka reais: `connectors/gateway-contract-broker/`.
