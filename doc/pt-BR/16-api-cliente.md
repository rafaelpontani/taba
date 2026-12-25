---
título: API de cliente
resumo: Manual rota a rota da API que as aplicações usam — tópicos, mensagens (publicar, consumir, invisibilidade, ack, prune), tokens, quem é o token, os nós e as estatísticas, e as operações de cluster e de nó para o token raiz — com parâmetros, DTOs, status e exemplos.
tipo: referência
status: estável
verificado-em: 2026-12-25
fontes: [crates/taba-node/src/http/topics, crates/taba-node/src/http/messages, crates/taba-node/src/http/tokens, crates/taba-node/src/http/auth, crates/taba-node/src/http/nodes, crates/taba-node/src/http/topic_stats, crates/taba-node/src/core/topic, crates/taba-node/src/core/validation, crates/taba-node/src/core/content]
---

# API de cliente

> Convenções comuns (formato, cabeçalhos, erro, paginação, status): [15-api-visao-geral.md](15-api-visao-geral.md). Catálogo de erros e limites: [19-erros-e-limites.md](19-erros-e-limites.md). O comportamento por trás de cada rota está em [09](09-topicos.md), [10](10-publicacao.md) e [12](12-entrega.md).

**Porta:** `api.port` (8080). **Autenticação:** token opcional ([14-seguranca.md](14-seguranca.md)). A coluna "Permissão" só vale com a autenticação ligada.

| Verbo | Rota | Permissão | Rate limit | Sucesso |
|---|---|---|---|---|
| `POST` | `/topics` | `create` | admin | `201` `Topic` |
| `GET` | `/topics` | token válido | admin | `200` `Page<Topic>` |
| `GET` | `/topics/{topic}` | token válido | admin | `200` `Topic` |
| `PATCH` | `/topics/{topic}` | `manage` | admin | `200` `Topic` |
| `DELETE` | `/topics/{topic}` | `manage` | admin | `204` |
| `POST` `DELETE` | `/topics/{topic}/targets` | `manage` | admin | `200` `Topic` |
| `POST` | `/topics/{topic}/messages` | `publish` | publicação | `201` / `200` |
| `GET` | `/topics/{topic}/messages` | `consume` | consumo | `200` |
| `PUT` | `/topics/{topic}/messages/{id}/visibility` | `consume` | consumo | `200` |
| `DELETE` | `/topics/{topic}/messages/{id}` | `consume` | consumo | `204` |
| `POST` | `/topics/{topic}/messages/batch` | `publish` | publicação | `200` `BatchResponse` |
| `POST` | `/topics/{topic}/messages/ack` | `consume` | consumo | `200` `BatchResponse` |
| `POST` | `/topics/{topic}/messages/visibility` | `consume` | consumo | `200` `BatchResponse` |
| `POST` | `/topics/{topic}/messages/dead-letter` | `consume` | consumo | `200` `BatchResponse` |
| `DELETE` | `/topics/{topic}/messages` | `manage` | admin | `200` `PruneResult` |
| `POST` | `/transactions` | `consume` e `publish`, conforme o que ela tem | publicação | `200` / `202` `Transaction` |
| `GET` | `/transactions/{id}` | o token que a mandou, ou `admin` | consumo | `200` `Transaction` |
| `GET` | `/transactions` | `admin` | ops | `200` `TransactionList` |
| `POST` `GET` `PATCH` `DELETE` | `/tokens`, `/tokens/{id}` | `admin` (token `admin`: só o raiz) | admin | ver abaixo |
| `GET` | `/auth/me` | token válido | isento | `200` `Me` |
| `GET` | `/nodes` | token válido | ops | `200` `Page<Node>` |
| `GET` | `/stats/topics`, `/stats/topics/{topic}`, `/stats/topics/{topic}/groups` | token válido, **dentro dos seus prefixos** | ops | `200` |
| `GET` | `/cluster/status` | `admin` | ops | `200` `ClusterStatus` |
| `GET` | `/nodes/{nodeId}/metrics`, `/nodes/{nodeId}/backup` | `admin` | ops | `200` |
| `GET` | `/nodes/{nodeId}/gateways` | `admin` | ops | `200` `NodeGateways` |
| `GET` | `/cluster/backup` | `admin` | ops | `200` `ClusterBackup` |
| `GET` `POST` `DELETE` | `/nodes/{nodeId}/drain` | `admin` | admin | `200` / `202` `DrainStatus` |
| `POST` | `/nodes/{nodeId}/backup/flush`, `/cluster/backup/flush` | `admin` | admin | `200` |
| `POST` | `/cluster/stop` | só o raiz | admin | `200` |
| `POST` | `/cluster/restore/force`, `/cluster/nodes/{nodeId}/exclude` | só o raiz | admin | `200` |

Os exemplos usam `localhost:8080` sem autenticação (nó sem token raiz nem `auth.dev-token`). Com autenticação, acrescente `-H "Authorization: Bearer $TOKEN"`.

---

## O documento OpenAPI

O contrato desta API é um documento **OpenAPI 3.1**, gerado das próprias rotas (cada rota é registrada junto com sua descrição, então elas não se afastam) e servido por todo nó:

| O quê | Onde |
|---|---|
| O documento | `GET /openapi/client.json` na `api.port` |
| Uma interface para ler e experimentar | `/docs` (embutida no binário: nada é carregado da internet) |
| Uma cópia no repositório | `openapi/client.json` (um teste falha se ela estiver desatualizada) |
| Sem subir um nó | `taba openapi client` |

As duas rotas são **abertas**: não pedem token, mesmo com a autenticação ligada, e a interface permite colar um (`Authorize`) para experimentar as rotas. O documento lista **as rotas que este nó tem**: sem autenticação não há rotas `/tokens`, e com `telemetry.prometheus.enabled` desligado não há `/metrics`. Cada operação diz na descrição a **permissão** de que precisa. A API de monitoramento tem documento próprio na `operations.port` ([17-api-operacao.md](17-api-operacao.md)); a API de cluster é interna e não é publicada.

O que o documento **não** diz: as categorias do rate limit, a ordem em que as validações rodam e o conjunto exato de códigos de erro de cada rota (os status que ele lista são conferidos; os códigos estão nas descrições e em [19-erros-e-limites.md](19-erros-e-limites.md)).

## Tópicos

### Regras de nome, tags e faixas

- **Nome:** `^[A-Za-z0-9_-]{1,100}$`, sensível a maiúsculas. Nome terminado em `-dead-letter` é **reservado** (`400 validation.reserved-name`); nome inválido, `400 validation.invalid-name`.
- **Tags:** até **20** por tópico; chave de 1 a 64 e valor de 0 a 128 caracteres `A-Za-z0-9_-.:`. Só para telemetria; não afetam o comportamento.

| Campo | Faixa |
|---|---|
| `idleTimeout` | 60 a 604 800 s (7 dias) |
| `ttl` | 60 a 31 536 000 s (365 dias) |
| `maxDeliveries` | 1 a 1000 |
| `maxMessageBytes` | 1 até `message.hard-limit` |
| `prefixes` | até 20 prefixos de 1 a 100 caracteres (`A-Za-z0-9_-`); lista vazia é aceita (o distribuidor não copia para ninguém) |

### `POST /topics`

Cria um tópico. Gera o `id`, propaga a definição a **todos os nós** (dono da definição, [08-armazenamento.md](08-armazenamento.md)) e **só responde depois**. Toda **fila** ganha junto sua `{nome}-dead-letter`.

**Corpo `TopicCreateRequest`**

| Campo | Tipo | Obrig. | Padrão | Descrição |
|---|---|---|---|---|
| `name` | texto | sim | — | Nome |
| `type` | texto | sim | — | `queue` ou `distributor` |
| `tags` | mapa texto→texto | não | `{}` | Tags de telemetria |
| `prefixes` | lista | só `distributor` | `[]` | Prefixos de destino. Vazia = o distribuidor não copia para ninguém |
| `volatile` | booleano | só `queue` | `false` | Fila volátil |
| `idleTimeout` | inteiro (s) | só volátil | `600` | Tempo sem consumidor até a exclusão |
| `fifo` | booleano | só `queue` | `false` | Fila FIFO. Imutável. Exige `replication.factor` ≥ 2 |
| `maxMessageBytes` | inteiro | só `queue` | `null` (`message.max-bytes`, 5 MB) | Máximo por mensagem; pode passar do geral, até `message.hard-limit` |
| `ttl` | inteiro (s) | só `queue` | `null` (14 dias) | Vida da mensagem |
| `maxDeliveries` | inteiro | só `queue` | `null` (10) | Entregas sem ack até a dead-letter |

Campo que não vale para o tipo (`prefixes` numa fila, `fifo` num distribuidor): `400 validation.not-applicable`.

**Resposta: `201`** com `Location: /topics/{name}` e o `Topic`:

```bash
curl -s -X POST localhost:8080/topics -H 'Content-Type: application/json' \
  -d '{"name":"pedidos","type":"queue"}'
```
```json
{"createdAt":"2026-10-13T17:00:48.527Z","effective":{"maxDeliveries":10,"maxMessageBytes":5242880,"ttl":1209600},
 "fifo":false,"id":"01a13635-a80f-7985-9ffa-8d0be5eda84f","maxDeliveries":null,"maxMessageBytes":null,
 "name":"pedidos","tags":{},"ttl":null,"type":"queue","volatile":false}
```

| Status | Códigos | Quando |
|---|---|---|
| `400` | `validation.failed`, `invalid-name`, `reserved-name`, `not-applicable`, `out-of-range`, `max-bytes-above-hard-limit`, `unknown-field` | Corpo inválido |
| `401`/`403` | `auth.unauthorized`, `auth.forbidden`, `auth.out-of-scope` | Sem `create`, ou nome/`prefixes` fora dos prefixos do token |
| `409` | `topic.already-exists` | Nome já existe |
| `429` | `rate-limit.exceeded` | — |
| `503` | `cluster.registration-failed`, `cluster.commit-timeout`, `cluster.node-syncing` | Algum nó não confirmou (nada foi criado), ou o commit se completa em segundo plano |

### `GET /topics`

Lista **paginada**, respondida **localmente** (a definição é replicada em todo nó). Com autenticação, só os tópicos dentro dos prefixos do token. **Inclui as filas de dead-letter.**

| Parâmetro | Padrão | Descrição |
|---|---|---|
| `limit`, `cursor` | 100 / — | Paginação |
| `sort` | `name` | `name`, `id` ou `createdAt`; `-` para decrescente |
| `name` | — | Tópicos cujo nome **contém** o texto (sensível a maiúsculas) |

```bash
curl -s "localhost:8080/topics?name=pedidos&sort=-createdAt&limit=2"
# {"items":[{"id":"…","name":"pedidos","type":"queue",…},
#           {"id":"…","name":"pedidos-dead-letter","deadLetter":true,"source":"pedidos",…}],"nextCursor":"eyJr…"}
```

Erros: `400` (`out-of-range`, `invalid-cursor`, `failed`), `401`, `429`.

### `GET /topics/{topic}`

Devolve o `Topic`. Na dead-letter, os valores são os da fila de origem, somente leitura, com `deadLetter: true` e `source`. Erros: `401`/`403 auth.out-of-scope`, `404 topic.not-found`, `429`.

### `PATCH /topics/{topic}`

**Atualização parcial**: só o que foi enviado muda. `tags` **substitui o mapa inteiro**. `null` em `maxMessageBytes`, `ttl` ou `maxDeliveries` **volta ao padrão do nó**. Vale também para mensagens já guardadas (o `ttl` novo vale na próxima varredura); `maxMessageBytes` só para publicações seguintes.

| Campo | Aplica-se a |
|---|---|
| `tags` | todos |
| `prefixes` | `distributor` (vale a partir do commit, só para publicações posteriores) |
| `idleTimeout` | fila volátil (vale na próxima verificação do gestor) |
| `maxMessageBytes`, `ttl`, `maxDeliveries` | fila |

**Imutáveis:** `name`, `id`, `type`, `volatile`, `fifo`: enviá-los, **mesmo com o valor atual**, é `400 validation.immutable-field`. Erros: `404`, `409 topic.read-only` (a dead-letter segue a fila de origem), `503`.

### Criar ou atualizar um tópico (`PUT /topics/{topic}`)

Leva o tópico ao **estado declarado**: cria se não existe; se existe, aplica o corpo como o estado inteiro. É a rota de quem declara os tópicos (Terraform, Pulumi, um script de implantação), e repeti-la não faz mal. Quem decide é o **dono da definição**, com a tabela dele e sob o bloqueio do nome ([08-armazenamento.md](08-armazenamento.md#definições-de-tópico-e-tokens-quem-decide)): criar, alterar, recriar ou deixar como está. Dois `PUT` ao mesmo tempo terminam no estado de um deles em todos os nós, e duas criações ao mesmo tempo criam **um** tópico (um `201` e um `200`).

**Corpo:** o `TopicCreateRequest` do `POST /topics` **sem `name`** (o nome é o do caminho; `name` no corpo é `400 validation.unknown-field`), com a mesma validação, os mesmos nomes reservados (nome de dead-letter é `400 validation.reserved-name`) e a mesma conferência dos prefixos do token. **Permissão:** `manage` (que inclui `create`), qualquer que seja o desfecho; quem só quer que a fila exista, com um token de `create`, usa o `POST` e trata o `409`.

**Substituição completa** ([D215](30-decisoes.md#declarar-um-tópico-d210-d214-a-d216)). O que fica de fora volta ao padrão: `ttl`, `maxDeliveries` e `maxMessageBytes` para `null`, `tags` para `{}`, `prefixes` para `[]`, `idleTimeout` para 600 numa fila volátil; `fifo` e `volatile` contam como `false`. É a diferença para as outras duas rotas:

| | `POST /topics` | `PATCH /topics/{topic}` | `PUT /topics/{topic}` |
|---|---|---|---|
| O tópico não existe | Cria (`201`) | `404 topic.not-found` | Cria (`201`) |
| O tópico existe | `409 topic.already-exists` | Muda só o que foi enviado | Aplica o corpo inteiro; o que ficou de fora volta ao padrão (`200`) |
| Nada a mudar | — | Versão nova mesmo assim | `200`, sem versão nova |
| Outro `type`, `fifo` ou `volatile` | — | `400 validation.immutable-field` | `409 topic.immutable-mismatch`, ou recria com `recreate` |
| Permissão | `create` | `manage` | `manage` |

```bash
curl -s -X PUT localhost:8080/topics/pedidos -H 'Content-Type: application/json' \
  -d '{"type":"queue","ttl":86400,"tags":{"time":"financeiro"}}'
# 201 na primeira vez; 200 depois, e o ttl volta a null se um PUT seguinte o deixar de fora
```

**Resposta:**

| Status | Quando |
|---|---|
| `201` com `Location: /topics/{nome}` e o `Topic` | Criado |
| `201` com `Taba-Topic-Recreated: true` e o `Topic` | Recriado (`id` novo) |
| `200` com o `Topic` | Já existia e agora está como declarado, **também quando nada mudou**: a resposta não separa "alterado" de "igual" |

**Mudar o que é imutável** ([D216](30-decisoes.md#declarar-um-tópico-d210-d214-a-d216)). O tipo, `fifo` e `volatile` não mudam no lugar (as mensagens guardadas se perderiam ou seriam lidas com outro sentido). Com outro valor, o parâmetro `recreate` da query decide:

| `recreate` | Resultado |
|---|---|
| ausente | `409 topic.immutable-mismatch`, com cada campo, o valor atual e o pedido em `details`. Nada muda |
| `if-empty` | Recria só se a fila e a dead-letter não tiverem nenhuma mensagem em **todos** os nós; senão `409 topic.not-empty` (com a contagem). Um nó que não responde à contagem é `503 cluster.quorum-unavailable`: nunca recria às cegas. Um [stream](53-streams.md#apagar-um-stream) só é recriado se nenhuma partição guardar um registro |
| `always` | Remove o tópico, as mensagens e a dead-letter e cria de novo, como `DELETE` + `POST` |

Sem diferença nos imutáveis, `recreate` é ignorado; outro valor é `400 validation.failed`. Quem conta é o nó que recebeu a chamada (a mesma coleta das estatísticas de tópico), que diz ao dono o `id` contado; o dono só recria esse `id`, e um tópico que mudou nesse meio-tempo é `409 cluster.conflict` com `Retry-After: 1` (repita o `PUT`). Numa fila volátil, o `PUT` não conta como atividade (só o consumo conta).

| Status | Códigos | Quando |
|---|---|---|
| `400` | `validation.failed`, `required`, `invalid-name`, `reserved-name`, `not-applicable`, `out-of-range`, `max-bytes-above-hard-limit`, `unknown-field` | Corpo ou `recreate` inválido |
| `401`/`403` | `auth.unauthorized`, `auth.forbidden`, `auth.out-of-scope` | Sem `manage`, ou nome/`prefixes` fora dos prefixos do token |
| `409` | `topic.immutable-mismatch`, `topic.not-empty`, `cluster.conflict` | Acima |
| `429` | `rate-limit.exceeded` | — |
| `503` | `cluster.registration-failed`, `cluster.commit-timeout`, `cluster.node-syncing`, `cluster.quorum-unavailable` | Como no `POST`. A rota é idempotente: os conectores repetem o `PUT` depois de um `503`, sem regra especial |

**Limites** ([PRB-103, PRB-104, PRB-105](30-decisoes.md#problemas-resolvidos-prb)):

- O vazio do `recreate=if-empty` (e do `DELETE ?ifEmpty=true`) é conferido no melhor esforço: uma publicação que chega entre a contagem e a remoção se perde com o tópico.
- Entre a remoção e a criação de uma recriação, uma publicação ou um consumo pode receber `404 topic.not-found`, e o `id` muda. Se a criação falhar depois da remoção, o tópico fica removido: repetir o `PUT` o cria.
- O `200` não diz se algo mudou.
- O cluster roda uma versão só do Taba (D214): durante uma atualização gradual, um `PUT` que chega a um nó já atualizado cujo dono da definição ainda está na versão antiga falha (o nó antigo não conhece a operação). Repita quando todos os nós estiverem atualizados.

**Trocar o tipo sem perder mensagens.** O servidor não faz isso por você: crie uma fila com outro nome e o tipo novo (ou `fifo`), aponte os produtores para ela, deixe os consumidores esvaziarem a antiga e remova-a com `DELETE /topics/{antiga}?ifEmpty=true`, que recusa enquanto sobrar mensagem.

### `DELETE /topics/{topic}`

Remove o tópico e **todas as suas mensagens, mesmo as pendentes**: sem `ifEmpty`, **sempre funciona**, sem checagem. Remove também a dead-letter. Falha no registro cancela (rollback); falha no commit, já decidido, não cancela: o coordenador insiste. Nunca há remoção parcial visível. `204`. Em `503 cluster.commit-timeout` a remoção **vai se completar** (um `GET` depois dará `404`). `409 topic.read-only` na dead-letter.

**`?ifEmpty=true`** ([D216](30-decisoes.md#declarar-um-tópico-d210-d214-a-d216)) só remove uma fila sem nenhuma mensagem, contando a fila e a dead-letter em todos os nós: senão `409 topic.not-empty` (nada é removido), e `503 cluster.quorum-unavailable` se algum nó não responder à contagem. Só remove o `id` que contou, então um tópico recriado nesse meio-tempo fica. Num distribuidor não muda nada (distribuidor não guarda mensagem). Num [stream](53-streams.md#apagar-um-stream), pergunta ao primário de cada partição se o log dela guarda um registro, confirmado ou não: um stream que retém algum registro é `409 topic.not-empty`, e um primário que não responde dá o próprio erro (nada é removido). Valor diferente de `true` ou `false` é `400 validation.failed`. O mesmo limite de melhor esforço do `recreate=if-empty` ([acima](#criar-ou-atualizar-um-tópico-put-topicstopic)).

---

### Alvos exatos: `POST` e `DELETE /topics/{topic}/targets`

Inclui (`POST`) ou remove (`DELETE`) **um** alvo exato de um distribuidor; o corpo é o alvo, e a resposta é o distribuidor com os `targets` dele. Regras e casamento: [09-topicos.md](09-topicos.md#alvos-exatos-de-um-distribuidor).

```bash
curl -s -X POST localhost:8080/topics/events/targets -H 'Content-Type: application/json'   -d '{"queue":"orders","match":"topic","pattern":"order.*.created"}'
# {"name":"events","type":"distributor","prefixes":[],"targets":[{"queue":"orders","match":"topic","pattern":"order.*.created"}],…}
curl -s -X POST 'localhost:8080/topics/events/messages?routingKey=order.eu.created' -H 'Content-Type: text/plain' -d 'oi'
```

- O mesmo alvo duas vezes é um; remover um que não existe responde `200` com o distribuidor como está.
- `400 validation.failed` nomeia o campo (um `match` desconhecido, um `pattern` com mais de 255 bytes, um ciclo de distribuidores), `validation.unknown-field` um campo desconhecido, `validation.not-applicable` um tópico que é fila; `404 topic.not-found` o distribuidor ou o destino; `409 cluster.conflict` (com `Retry-After`) enquanto um nó ainda roda uma versão anterior.
- O destino também precisa estar dentro dos prefixos do token: um alvo fora deles deixaria o token pôr mensagens onde não pode publicar.

## Mensagens

### O corpo da mensagem

O corpo pode ter **qualquer formato** (JSON, texto, binário). O corpo da requisição de publicação são os **bytes**; o `Content-Type` diz o que são. O Taba guarda os **bytes como vieram** e o `Content-Type` como o metadado imutável `contentType`.

- **Sem `Content-Type`**, vale `application/json`. Valor inválido: `400 validation.invalid-content-type` (media type de 1 a 255 caracteres; parâmetros como `charset` são guardados).
- **Validação na publicação:** `application/json` precisa ser JSON válido e `text/*` precisa ser UTF-8, senão `400 validation.invalid-body`. Para os demais tipos não há validação.
- **Como o `body` aparece na entrega** (só aí; no disco ficam os bytes crus):

| `contentType` | `body` na resposta | `bodyEncoding` |
|---|---|---|
| `application/json` ou `*/*+json` | O **JSON nativo**, exatamente como enviado | ausente |
| `text/*` em UTF-8 (ou sem `charset`) | Uma **string** com o texto | ausente |
| Qualquer outro (inclui `text/*` com outro `charset`) | Os bytes em **base64** | `base64` |

- **Tamanho:** o que conta são os **bytes enviados** (não o base64), limitados por `maxMessageBytes` do tópico (ou `message.max-bytes`, 5 MB); acima disso, `413 message.too-large`. O base64 na resposta ocupa cerca de 33% a mais.

### `POST /topics/{topic}/messages`: publicar

O nó que recebe é o **coordenador**: gera o `id`, faz o registro + commit e responde quando o **quórum** confirma ([10-publicacao.md](10-publicacao.md)). Na **FIFO**, repassa ao primário do grupo.

| Query | Obrig. | Descrição |
|---|---|---|
| `groupId` | só na FIFO | Grupo (1 a 128, `A-Za-z0-9_-.:`). Fora da FIFO, orienta a entrega justa |
| `deduplicationId` | não, **só na FIFO** | Chave de deduplicação no grupo; sem ela, o SHA-256 do corpo. Fora da FIFO: `400 validation.not-applicable` |
| `delaySeconds` | não, **não na FIFO** | Segundos em que a mensagem fica invisível a partir da publicação, de 0 a `delivery.visibility-timeout.max`. A mensagem nasce invisível (`invisibleUntil` é a publicação mais o atraso) e a primeira entrega vem depois disso; o `deliveryCount` fica em 0 até lá. Na FIFO: `400 validation.not-applicable`. Num distribuidor vale para todas as cópias ([12-entrega.md](12-entrega.md#publicação-com-atraso)) |
| `routingKey`, `routingHeaders` | não | Num distribuidor: a routing key (até 255 bytes) e um objeto JSON de headers de texto que os alvos exatos dele leem ([10-publicacao.md](10-publicacao.md#roteamento-por-chave)). Não é gravado com a mensagem; ignorado numa fila |

**Resposta numa fila — `PublishResponse`:**

| Campo | Descrição |
|---|---|
| `id` | O `id` da mensagem (numa duplicata, o da **original**) |
| `duplicate` | **Só na FIFO.** `true` se repetiu uma publicação da janela de deduplicação (nada foi criado) |

Status: **`201`** criada, **`200`** duplicata.

```bash
curl -s -i -X POST localhost:8080/topics/pedidos/messages -H 'Content-Type: application/json' -d '{"pedido":9001}'
# HTTP/1.1 201 Created
# {"id":"01a13635-a913-71b2-9b55-85517752ddbc"}

curl -s -X POST "localhost:8080/topics/ordens/messages?groupId=g1&deduplicationId=d1" -d '{"n":1}'
# {"duplicate":false,"id":"01a1363a-5434-…"}   (a repetição: {"duplicate":true,"id":"01a1363a-5434-…"} com 200)
```

**Resposta num distribuidor — `200 DistributorPublishResponse`:** `matched` (filas que casaram; zero não é erro) e `deliveries`, um item por fila com `topic` e **um** de `id` (cópia criada) ou `error` (`{code, message}`, sem status):

```json
{"deliveries":[{"id":"01a1363a-4e96-…","topic":"pedidos-eu"},
               {"error":{"code":"cluster.quorum-unavailable","message":"…"},"topic":"pedidos-us"}],"matched":2}
```

| Status | Códigos | Quando |
|---|---|---|
| `400` | `validation.group-id-required`, `invalid-body`, `invalid-content-type`, `not-applicable`, `out-of-range`, `failed` | `groupId` ausente na FIFO, corpo que não confere com o `Content-Type`, `deduplicationId` ou `delaySeconds` fora dos casos em que valem, `delaySeconds` negativo ou acima do teto |
| `401`/`403` | `auth.*` | Exige `publish`. Num distribuidor só ele é conferido, não as filas destino |
| `404` | `topic.not-found` | — |
| `413` | `message.too-large` | Acima do limite do tópico |
| `422` | `distributor.too-many-targets` | Mais destinos que `topics.distributor.max-targets`: recusada **inteira** |
| `429` | `rate-limit.exceeded` | — |
| `502`/`504` | `forward.bad-gateway`, `forward.timeout` | Repasse falhou **depois** de enviado o corpo. **Fora da FIFO não é repetido** (duplicaria); na FIFO é seguro repetir |
| `503` | `cluster.quorum-unavailable`, `fifo.primary-unavailable`, `cluster.node-syncing`, `cluster.node-draining` | A mensagem **não foi aceita** |

### `GET /topics/{topic}/messages`: consumir

Entrega até `maxMessages` mensagens **prontas**, cada uma **invisível** por `visibilityTimeout`. Devolve o que estiver pronto, **sem esperar completar** `maxMessages` (com `waitTime > 0`, espera só a primeira). **Qualquer** `GET` conta como consumidor para a ociosidade de uma fila volátil. Sem garantia de ordem (exceto na FIFO, por grupo). Detalhes em [12-entrega.md](12-entrega.md).

| Query | Padrão | Descrição |
|---|---|---|
| `maxMessages` | `10` | 1 a `delivery.max-messages.max` |
| `visibilityTimeout` | `120` | 0 a `delivery.visibility-timeout.max` (s) |
| `waitTime` | `0` | **Long polling**: 0 a **20** s |
| `autoCreate` | `false` | Cria a **fila** se não existir; os parâmetros abaixo só valem na criação (se existe, são ignorados) |
| `volatile` | `true` | Só com `autoCreate` |
| `idleTimeout` | `600` | Só com `autoCreate` |
| `fifo` | `false` | Só com `autoCreate` |
| `tag.<chave>` | — | Só com `autoCreate` |

**Resposta: `200 ConsumeResponse`** `{ "messages": [ Message… ] }`. **Lista vazia** quando não há nada pronto: sempre `200`, **nunca `204`**.

`Message`:

| Campo | Descrição |
|---|---|
| `id` | GUID v7 |
| `body` | Conforme o `contentType` (tabela acima) |
| `bodyEncoding` | `base64`, se for o caso |
| `contentType` | O da publicação |
| `groupId`, `deduplicationId` | Se tem |
| `receiptToken` | **Guarde-o:** é exigido no ack e na alteração da invisibilidade |
| `deliveryCount` | Entregas até agora (esta inclusa) |
| `publishedAt` | Instante da publicação |
| `invisibleUntil` | Fim da invisibilidade desta entrega |
| `deadLetteredAt`, `deadLetterReason` | Só na dead-letter |

```bash
curl -s "localhost:8080/topics/pedidos/messages?waitTime=1"
# {"messages":[{"id":"01a13635-a913-…","body":{"pedido":9001},"contentType":"application/json",
#   "receiptToken":"01a13635-aa19-…","deliveryCount":1,"publishedAt":"2026-10-13T17:00:48.787Z",
#   "invisibleUntil":"2026-10-13T17:02:49.049Z"}]}
```

Exemplo com texto e binário (verificado):

```json
{"messages":[
 {"id":"…","body":"Pedido 9001 aprovado","contentType":"text/plain; charset=utf-8","receiptToken":"…",…},
 {"id":"…","body":"iVBORw0KGgo=","contentType":"image/png","bodyEncoding":"base64","receiptToken":"…",…}]}
```

| Status | Códigos | Quando |
|---|---|---|
| `400` | `validation.out-of-range`, `reserved-name`, `invalid-name` | Parâmetro fora da faixa; `autoCreate` com nome terminado em `-dead-letter` |
| `401`/`403` | `auth.*` | Exige `consume`, e `create` se o `autoCreate` for criar |
| `404` | `topic.not-found` | Não existe e sem `autoCreate` |
| `409` | `topic.wrong-type` | O tópico é um distribuidor |
| `422` | `topic.volatile-limit` | Limite do `autoCreate` |
| `429` | `rate-limit.exceeded` | — |
| `503` | `delivery.unavailable`, `cluster.quorum-unavailable`, `cluster.node-syncing` | **Nenhuma** mensagem capturada e houve falha de registro: nunca responde vazio nesse caso. Se ao menos uma foi capturada, `200` com as que conseguiu |

### `PUT /topics/{topic}/messages/{id}/visibility`

Define o prazo de invisibilidade de uma mensagem **já entregue** (ex.: mais tempo de processamento). `PUT` porque o valor **substitui** e repetir dá o mesmo resultado. **Sem** incrementar `deliveryCount`. O valor é o novo tempo **a partir de agora**, não um acréscimo. **`0` libera a mensagem na hora.**

| Query | Obrig. | Descrição |
|---|---|---|
| `receiptToken` | sim | O token da **última entrega** |

Corpo `VisibilityRequest`: `{ "visibilityTimeout": <s> }` (0 a `delivery.visibility-timeout.max`). **`200 VisibilityResponse`:** `{ "id", "invisibleUntil" }` (com `0`, o instante atual).

```bash
curl -s -X PUT "localhost:8080/topics/dl/messages/<id>/visibility?receiptToken=<token>" \
  -H 'Content-Type: application/json' -d '{"visibilityTimeout":30}'
# {"id":"01a1363d-c5cb-…","invisibleUntil":"2026-10-13T17:10:13.601Z"}
```

Erros: `400` (`required`, `out-of-range`), `404` (`topic.not-found`, `message.not-found`: já confirmada, venceu por `ttl` ou o tópico sumiu), `409 message.stale-receipt`, `429`, `503`.

### `DELETE /topics/{topic}/messages/{id}`: confirmar (ack)

`?receiptToken=<token>` (obrigatório). **`204`**. Remove a mensagem com decisão por **quórum**; falha antes do quórum **cancela** o ack e a mensagem continua disponível. Se o prazo venceu mas a mensagem **ainda não foi reentregue**, o token continua válido e o ack vale.

Erros: `400 validation.required` (sem `receiptToken`), `404` (inexistente, **inclusive um segundo ack** ou mensagem vencida por `ttl`), `409` (`message.stale-receipt`: foi reentregue a outro; `topic.wrong-type`: distribuidor), `429`, `503 cluster.quorum-unavailable` (o ack foi cancelado).

### Mensagens em lote: `POST …/messages/batch`, `/ack` e `/visibility`

Três rotas fazem as operações acima para **muitas mensagens numa requisição**: publicar, confirmar e mudar a invisibilidade. São **opcionais**: as rotas de uma mensagem continuam iguais e o cliente usa uma ou outra. Cada item passa pelo mesmo caminho da chamada individual (as mesmas verificações, o mesmo quórum, a mesma resposta), então um lote **não é atômico**: um item que falha não desfaz nem trava os outros. A resposta é **`200 BatchResponse`** `{ "results": [ … ] }`, um resultado por item **na ordem da requisição**, cada um com o `status` que a chamada individual teria respondido e o corpo dela (`id`, `duplicate`, `matched`/`deliveries`, `invisibleUntil`) ou o `error` (`code`, `message`, `details`). Entre os nós, os itens de um lote viajam juntos no lote protobuf do canal ([07](07-cluster.md)).

| Rota | Permissão | Item | Resultado de um item |
|---|---|---|---|
| `POST /topics/{topic}/messages/batch` | `publish` | `{ body, contentType?, bodyEncoding?, groupId?, deduplicationId?, delaySeconds?, routingKey?, routingHeaders? }` | `201` com `id`; `200` com `duplicate: true` (FIFO) ou com `matched` e `deliveries` (distribuidor); ou o erro |
| `POST /topics/{topic}/messages/ack` | `consume` | `{ id, receiptToken }` | `204` com `id`; ou o erro (`404 message.not-found`, `409 message.stale-receipt`, `400 validation.required`) |
| `POST /topics/{topic}/messages/visibility` | `consume` | `{ id, receiptToken, visibilityTimeout }` | `200` com `id` e `invisibleUntil`; ou o erro |

- **O corpo de uma publicação** vem na forma em que o `GET` o entrega: para `application/json` (ou `*/*+json`), o próprio JSON, guardado byte a byte; para `text/*` em UTF-8, uma string; para qualquer outro tipo, uma string em base64 com `bodyEncoding: "base64"` (que também serve para JSON e texto). Sem `contentType`, `application/json`. O que não se encaixa é `400 validation.invalid-body` **naquele item**; um corpo acima do `maxMessageBytes` do tópico é `413 message.too-large` naquele item.
- **Fila FIFO:** os itens de um grupo são publicados **na ordem da lista**, um depois do outro; grupos e itens de outras filas vão ao mesmo tempo. A deduplicação vale por item, então um item repetido responde `200` com `duplicate: true` e o `id` do primeiro.
- **Atraso:** `delaySeconds` é por item, como na chamada avulsa. Um valor acima do teto, ou numa fila FIFO, é o erro **daquele item** (`400`); um valor que não é um inteiro não negativo recusa a requisição inteira.
- **Limites:** de 1 a `api.batch.max-messages` itens (padrão **1000**; fora disso, `400 validation.out-of-range`) e `api.batch.max-bytes` de requisição (padrão **16 MB**; acima, `413 message.too-large`, sem ler o resto). A requisição inteira é recusada, antes de aplicar qualquer item, para um tópico que não existe (`404`), um distribuidor em `/ack` e `/visibility` (`409 topic.wrong-type`), um corpo que não é `application/json` (`415`) ou um campo que não existe (`400 validation.unknown-field`).
- **Limite de taxa:** um lote conta como **uma** chamada da categoria dele, como um `GET` que entrega várias mensagens ([14](14-seguranca.md#rate-limit)).

```bash
curl -s localhost:8080/topics/orders/messages/batch -H 'Content-Type: application/json' \
  -d '{"messages":[{"body":{"n":1}},{"body":"olá","contentType":"text/plain"},{"body":"AAE=","bodyEncoding":"base64","contentType":"image/png"}]}'
# {"results":[{"status":201,"id":"…"},{"status":201,"id":"…"},{"status":201,"id":"…"}]}
curl -s localhost:8080/topics/orders/messages/ack -H 'Content-Type: application/json' \
  -d '{"messages":[{"id":"<id>","receiptToken":"<token>"},{"id":"<id2>","receiptToken":"velho"}]}'
# {"results":[{"status":204,"id":"<id>"},{"status":409,"error":{"code":"message.stale-receipt","message":"…"}}]}
```

### Dead-letter a pedido: `POST …/messages/dead-letter`

Move até `api.batch.max-messages` mensagens entregues para a dead-letter da fila agora ([12-entrega.md](12-entrega.md#dead-letter-a-pedido)). Corpo: `{"messages":[{"id":"…","receiptToken":"…"}],"reason":"rejected"}` (`reason` `rejected`, o padrão, ou `max-deliveries`). Um resultado por item, na ordem: `204` (movida), `404 message.not-found`, `409 message.stale-receipt` ou `400 validation.required`; os itens são independentes. Fila FIFO ou dead-letter é `400 validation.not-applicable`, distribuidor `409 topic.wrong-type`.

### `DELETE /topics/{topic}/messages`: prune (esvaziar a fila)

Remove **todas as mensagens** da fila — visíveis e invisíveis, e as cópias que as réplicas guardam — em **todo o cluster**. Permissão `manage` sobre o tópico. O tópico, sua definição e seus contadores ficam. Só filas (um distribuidor dá `409 topic.wrong-type`).

O nó que recebe a chamada pede a **cada membro** (ele inclusive) que esvazie a própria cópia, todos ao mesmo tempo, sob um `pruneId` (o id torna a chamada idempotente em cada nó), e espera todos. **Só responde sucesso se todos tiverem conseguido.** É um ato raro, por isso não há nova tentativa nem desfazer.

```bash
curl -s -X DELETE localhost:8080/topics/orders/messages
```

**`PruneResult`**: `pruneId`, `removed` (mensagens removidas, cada uma contada **uma vez**: quem é dono da mensagem a conta, as réplicas não) e `nodes` (`nodeId` e `removed` de cada um).

Se algum nó falhar: `503 cluster.prune-incomplete`, com os nós na mensagem e em `details`. A fila pode ter ficado vazia só em alguns nós; **repetir a chamada é seguro**. Uma mensagem publicada enquanto o prune corre pode sobreviver a ele. Um nó que ainda está sincronizando aceita a sua parte e, ao fim da sincronização, remove de novo as mensagens anteriores ao prune que os blocos e os eventos aplicados trouxeram de volta (PRB-058); o que foi publicado depois do prune fica.

Erros: `403` (`auth.forbidden` com `required: "manage"`, `auth.out-of-scope`), `404 topic.not-found`, `409 topic.wrong-type`, `429`, `503`.

---

## Transações

`POST /transactions` confirma mensagens, publica em filas, filas FIFO, distribuidores e streams e confirma offsets de grupos de consumidores, **tudo ou nada**, numa chamada; `GET /transactions/{id}` responde o que foi feito dela por `transactions.retention`, e `GET /transactions` lista as últimas do cluster ([55](55-transacoes.md#a-lista)). O corpo, as respostas e o que é garantido estão em [55-transacoes.md](55-transacoes.md#uma-só-chamada).

As leituras de um stream aceitam `isolation`: `committed` (o padrão) mostra só o que foi confirmado, `uncommitted` também os registros das transações que estão abertas ou foram abortadas ([55](55-transacoes.md#num-stream)).

## Tokens

Só existem com a **autenticação ligada** e só aceitam o **token raiz**. Sem autenticação: `404 route.not-found`. Modelo e permissões em [14-seguranca.md](14-seguranca.md).

| Rota | Faz | Sucesso |
|---|---|---|
| `POST /tokens` | Cria. Corpo `{name, permissions, topicPrefixes?, expiresAt?}`. A resposta traz o segredo em **`token`** (`tb_<id>.<segredo>`), **só aqui** | `201`, `Location: /tokens/{id}` |
| `GET /tokens` | Lista, paginada. `sort`: `id` ou `createdAt` (não `name`); `name` filtra por trecho. **Nunca devolve o segredo** | `200` |
| `GET /tokens/{id}` | Lê | `200` / `404 token.not-found` |
| `PATCH /tokens/{id}` | Só `name` e `expiresAt` (`null` remove o prazo). Permissões e prefixos são imutáveis | `200` |
| `DELETE /tokens/{id}` | Revoga (vale em todos os nós no commit) | `204` |

`Token`: `id`, `name`, `permissions`, `topicPrefixes`, `createdAt`, `expiresAt` (`TokenCreated` = `Token` + `token`).

Erros: `400` (`validation.*`: permissão desconhecida, lista vazia, prefixo inválido, `expiresAt` no passado), `401`/`403` (só o raiz), `404`, `503` (registro não confirmado). Um `503 cluster.quorum-unavailable` no `POST /tokens` pode vir **depois** de o dono da definição criar o token, quando a resposta dele se perdeu: uma nova tentativa simples pode deixar dois tokens, o primeiro com um segredo que ninguém tem. Antes de tentar de novo, procure-o com `GET /tokens?name=` (um token com o mesmo nome, permissões e prefixos que não existia antes da chamada) e revogue-o, como faz o provider Terraform ([40-terraform.md](40-terraform.md#tokens), PRB-107). As outras rotas podem ser simplesmente repetidas.

## Quem é o token, os nós e as estatísticas

Rotas para **qualquer token válido** (com a autenticação desligada, para todos). Mostram o que um token simples pode ver dentro do seu escopo, sem ser administrador.

| Rota | Responde |
|---|---|
| `GET /auth/me` | `Me`: `authEnabled`, `root`, `id` (`null` para o token raiz), `name`, `permissions`, `topicPrefixes`, `expiresAt`. Com a autenticação desligada o chamador é `open`, com todas as permissões. Um cliente a usa para habilitar ou desabilitar o que mostra **antes** de chamar |
| `GET /nodes` | `collectedAt`, `membersVersion`, `partial`, `missingNodes` e `items`: um `Node` por membro — `nodeId`, `self` (é o nó que respondeu), `reachable`, `state` (`active`, `syncing`, `drained`...), `drainState`, `version`, `memberState`. **Sem endereços.** Um nó que saiu por drain aparece com `state: "drained"` **na resposta de qualquer nó**: cada nó só lembra das saídas que viu, e um que volta de um drain começa com a memória vazia, então a lista une o que todos os membros sabem. Um nó drenado que voltou tem um id novo e deixa de aparecer com o id antigo |
| `GET /stats/topics`, `/stats/topics/{topic}`, `/stats/topics/{topic}/groups` | Os mesmos DTOs e parâmetros de `/metrics/topics*` da API de operação ([17-api-operacao.md](17-api-operacao.md)), mas **do cluster inteiro**, com `partial` e `missingNodes`. A lista só traz os tópicos **dentro dos prefixos do token** (como o `GET /topics`); `/stats/topics/{topic}` fora deles é `403 auth.out-of-scope`. `?scope=node` dá a visão só do nó que responde |

### Sondas e métricas nesta porta

| Rota | Token | Responde |
|---|---|---|
| `GET /health/live`, `GET /health/ready` | **nenhum** | O mesmo `HealthResponse` da porta de operação ([17-api-operacao.md](17-api-operacao.md)). Não pedem token porque a sonda de um orquestrador não consegue enviá-lo |
| `GET /metrics` | **qualquer token válido** (sem permissão específica; `401` sem ele) | O texto Prometheus **do nó que responde** (`Accept: application/openmetrics-text` pede OpenMetrics), como `GET /nodes/{nodeId}/metrics` dá para um nó escolhido. `404 route.not-found` com `telemetry.prometheus.enabled` desligado |

> **Métricas e autenticação, por porta.** `/metrics` não tem autenticação na **porta de operação** (padrão 9090), que é a porta dos coletores **dentro** da infraestrutura: Prometheus e Telegraf raspam `:9090/metrics` sem credenciais. Na **porta de cliente** (padrão 8080, ou o valor de `api.port`) a mesma rota pede token, porque essa porta é alcançável de fora. Aponte para a porta de cliente um coletor que vive fora e dê a ele um token (`Authorization: Bearer …`); aponte para a de operação os que vivem dentro. Em drain a rota continua aceitando qualquer token válido que o nó conhece, porque descreve o próprio nó e nunca é repassada (PRB-069).

### Leituras consolidadas (`partial` e `missingNodes`)

`GET /nodes`, `GET /cluster/status`, `GET /cluster/backup` e `GET /stats/topics…` respondem pelo **cluster inteiro**. Cada nó diz o que **ele** vê, na API do cluster ([18-api-cluster.md](18-api-cluster.md)); o nó que recebe a chamada pergunta a todos os membros ao mesmo tempo (ele mesmo sem rede) e junta as respostas. Cada chamada tem prazo de 5 s (fixo). Um nó que não responde no prazo **não** derruba a leitura: a resposta é `200` e diz que está incompleta.

```json
{ "partial": true, "missingNodes": [{ "nodeId": "01a1…", "reason": "timeout" }] }
```

`reason` é `timeout`, `unreachable` (nenhuma resposta) ou `error` (o nó respondeu com um erro). Os números são então os dos nós que **responderam**, e o cliente deve mostrá-los com um aviso e continuar perguntando. Uma **escrita** que falha em algum nó é diferente: é um `503` que nomeia os nós (o prune).

**Como as estatísticas de tópico se juntam** (uma mensagem é contada pelo nó que é dono dela, então as contagens somam):

| Campo | Junção |
|---|---|
| contagens e taxas (`published`, `consumed`, `acked`, `visibleMessages`, `invisibleMessages`, `depth`, `bytes`, memória e disco...) | soma |
| `oldestMessageAt` | a mais antiga |
| `publishLatency`, `consumeLatency` (p50, p95, p99) | lidos da **soma dos histogramas** dos nós (cada nó manda os baldes; um nó de versão anterior manda só os percentis, e então vale o **máximo** dos nós, o lado cauteloso) |
| `groups`, `noisyShare` | na **lista**, `groups` e o maior grupo são o máximo dos nós (um grupo pode ter mensagens em vários nós, então somar o contaria duas vezes): um **limite inferior**; no **detalhe** de um tópico, exatos, contados sobre as listas de grupos de todos os nós juntas |
| `conditions`, `worstCondition` | avaliadas de novo sobre os números juntos |
| `memoryShare` | a memória do tópico sobre a memória dos nós que responderam |
| `/stats/topics/{topic}/groups` | cada grupo uma vez, com suas mensagens de todos os nós |

## Cluster e nós (permissão `admin`)

A API de operação ([17-api-operacao.md](17-api-operacao.md)) não tem token e serve ao monitoramento contínuo. Estas rotas são as cópias dela na API de cliente, para um cliente que tem uma URL e um token, e exigem a **permissão `admin`** (ou o token raiz): a permissão `manage` é por tópico, e estas rotas mostram a topologia e o interior dos nós. Um token sem ela recebe `403 auth.forbidden` com `"required": "admin"` no corpo, para o cliente poder dizer o que falta. Só `POST /cluster/stop`, `POST /cluster/restore/force` e `POST /cluster/nodes/{nodeId}/exclude` pedem o próprio token raiz (`"required": "root"`).

**A regra do nó** (a mesma de uma mensagem). O nó que recebe `/nodes/{nodeId}/…` compara o `nodeId` com o seu. Se **é** esse nó, responde com os próprios dados; se **não é**, chama **uma vez** o nó que tem o dado, pela porta do cluster (`/cluster/node-call/{caminho}`, só membros, [18-api-cluster.md](18-api-cluster.md)), e devolve a resposta como veio. Nunca repassa uma chamada que já foi repassada. Um `nodeId` desconhecido é `404 node.not-found`; um nó que não responde é `502 forward.bad-gateway` (ou `504 forward.timeout`) que o nomeia, sem nova tentativa. Um nó que saiu por drain continua endereçável, para devolvê-lo.

| Rota | Faz |
|---|---|
| `GET /cluster/status` | O que o `GET /health/cluster` responde: as condições e o `NodeStatus` de cada nó (que agora traz `runtime`: `activeRequests`, `rateLimitRejected`, `channelRttP95Seconds`), com `partial` e `missingNodes`. Aceita `scope=node`. O `summary` diz também se o cluster está parado: `servingNodes` (nós ativos e fora de drain), `stopped` (todo nó que respondeu está em drain) e, com `stopped`, `plannedStop` e `stoppedAt` (a lista de parada em S3 do `POST /cluster/stop`). Um nó em drain responde esta rota (e `/nodes`) ele mesmo quando nenhum outro nó pode atender a chamada. |
| `GET /cluster/backup` | O estado do backup em S3 de **cada** nó, cada um como o `GET /nodes/{nodeId}/backup` o dá, com `partial` e `missingNodes` (`422 backup.not-configured` sem ele) |
| `GET /nodes/{nodeId}/metrics` | O texto Prometheus do nó (o que o `GET /metrics` dá) |
| `GET /nodes/{nodeId}/gateways` | O que são os gateways daquele nó e o que atenderam (o que o `/node/gateways` dá): `nodeId`, `collectedAt` e `gateways`, uma entrada por protocolo (na ordem `sqs`, `sns`, `amqp`, `kafka`) com `enabled`, `port` (`null` enquanto está desligado) e os contadores `connections`, `connectionsTotal`, `connectionsClosed`, `connectionsRefused`, `requests` e `errors`. O `enabled` vem da configuração daquele nó, então um gateway ligado e nunca usado responde com os contadores em zero; a `port` é a que o nó está **escutando** (um `0` na configuração pede qualquer porta livre, e a resposta traz a que ele conseguiu). Os limites do AMQP e do Kafka (`max-connections`, `accept-rate`) entram em `connectionsRefused` |
| `GET`, `POST`, `DELETE /nodes/{nodeId}/drain` | Estado, início e retorno do drain daquele nó: o que o `/node/drain` faz |
| `GET /nodes/{nodeId}/backup`, `POST /nodes/{nodeId}/backup/flush` | O backup em S3 daquele nó (`422 backup.not-configured` sem ele) |
| `POST /cluster/backup/flush`, `POST /cluster/stop` | O cluster inteiro: o mesmo da API de operação, aqui atrás de token (`POST /cluster/restore/force` e `POST /cluster/stop` pedem o token raiz) |
| `POST /cluster/nodes/{nodeId}/exclude` | A **exclusão forçada** de um nó que não responde, sem votação: o que destrava um cluster que perdeu dois nós seguidos ([17-api-operacao.md](17-api-operacao.md#post-clusternodesnodeidexclude-exclusão-forçada-de-um-nó)). Só o token raiz |

Ligar ou matar **processos** não é oferecido: é tarefa do orquestrador (o `drain` faz o nó parar de receber, e o retorno o traz de volta como um nó novo).

## Fontes e provas

- `http/nodes`, `http/topic_stats` (`client_routes`), `http/messages/prune.rs`, `http/topics`, `http/messages`, `http/tokens`, `http/auth`, `core/topic` (definição), `core/validation` (faixas), `core/content` (forma do corpo), `engine/topics`, `engine/messages`.
- Todos os exemplos acima foram executados contra um nó real; as respostas são cópias.
- Casos de uso: UC-TOP (prune: 044 a 048; `PUT` e `ifEmpty`: 050 a 058), UC-MSG (publicação e corpo), UC-CNS (consumo), UC-ACK, UC-VIS, UC-AUT (tokens; 037 a 039: `required`, `auth/me`, quem vê o quê), UC-OPS (046 a 051: os nós e as leituras consolidadas; 056: os gateways de um nó), UC-PAG; veja [26a](26a-casos-de-uso-implementados.md). Testes: `tests/topics.rs`, `messages.rs`, `auth.rs`, `definitions.rs`, `nodes_api.rs`, `gateway_sqs.rs`, `transactions.rs` (UC-TRX).
- Histórico: `06a-api-cliente.md`.
