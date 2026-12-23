---
título: Transações
resumo: "As transações do Taba: confirmar e publicar tudo ou nada, numa só chamada da API de clientes, nos handlers dos conectores, com os produtores transacionais do Kafka e com o modo tx do AMQP. As garantias, como se descobre o resultado depois de uma falha, as mensagens presas, o fim estável de um stream, o coordenador e o seu log, os limites e a configuração."
tipo: guia
status: estável
verificado-em: 2026-12-23
fontes: [crates/taba-node/src/engine/txn/mod.rs, crates/taba-node/src/engine/txn/log.rs, crates/taba-node/src/engine/txn/native.rs, crates/taba-node/src/engine/txn/open.rs, crates/taba-node/src/engine/txn/queues.rs, crates/taba-node/src/engine/txn/generations.rs, crates/taba-node/src/engine/txn/summary.rs, crates/taba-node/src/engine/messages/held.rs, crates/taba-node/src/engine/log/internal.rs, crates/taba-node/src/engine/log/transactional.rs, crates/taba-node/src/storage/log/producers.rs, crates/taba-node/src/http/transactions/mod.rs, crates/taba-node/src/gateway/kafka/apis/transactions.rs, crates/taba-node/src/gateway/amqp/connection/transaction.rs, crates/taba-node/tests/transactions.rs, crates/taba-node/tests/transactions_cluster.rs, connectors/contract/scenarios/core.scn]
---

# Transações

> Leia antes: [12-entrega.md](12-entrega.md) e [16-api-cliente.md](16-api-cliente.md).

Uma **transação** faz várias operações valerem **todas ou nenhuma**: o ack de uma mensagem e as mensagens que o seu processamento publicou, por exemplo. Sem ela, um programa que para entre publicar e confirmar deixa a saída publicada e a entrada na fila, e o próximo consumidor publica a saída de novo.

O Taba tem um só motor de transações e três portas para ele:

| Quem usa | Como |
|---|---|
| A API de clientes e os conectores | Uma chamada, `POST /transactions` ([abaixo](#uma-só-chamada)) |
| Clientes Kafka | O produtor transacional (`transactional.id`), Kafka Streams `exactly_once_v2` ([39](39-gateway.md#transações-do-kafka)) |
| Clientes RabbitMQ | `tx.select`, `tx.commit`, `tx.rollback` ([39](39-gateway.md#transações-do-amqp)) |

Uma transação da API de clientes pode **consumir de uma fila e publicar num stream**, numa fila FIFO e num distribuidor ao mesmo tempo.

## Com um conector

A forma recomendada é o handler: o que ele publica com a transação do seu contexto sai **junto com o ack da mensagem**.

```csharp
await client.ConsumeAsync<Pedido>("pedidos", options, async ctx =>
{
    ctx.Transaction.PublishJson("faturas", await FaturarAsync(ctx.Body));
});   // uma exceção: nada é publicado e a mensagem volta à fila
```

Um handler que não toca na transação tem o ack de sempre, e com `Delete = false` as publicações saem sem o ack. Fora de um handler, a transação é um objeto montado em memória:

```csharp
ITabaTransaction tx = client.CreateTransaction();     // só memória; já nasce com o id
tx.Ack("pedidos", message);
tx.PublishJson("faturas", fatura);
TransactionResult result = await tx.CommitAsync();    // Committed ou Committing
```

Todos os conectores a têm, com os nomes da sua linguagem ([21-conectores.md](21-conectores.md#transações)); os de Rust e C# também publicam registros num stream e confirmam nele o offset de um grupo de consumidores. O conector repete um commit que ficou sem resposta com o mesmo `id` e o mesmo conteúdo, e chamar o commit de novo no mesmo objeto é seguro.

**O banco de dados da aplicação fica de fora**: a transação cobre o que está no Taba. Deixe a gravação no banco idempotente pelo `id` da mensagem, que não muda entre as entregas.

## Uma só chamada

```http
POST /transactions
{
  "id": "01a2a35e-a375-7b40-a5df-7aae5805e5af",
  "settle": [
    { "topic": "pedidos", "id": "…", "receiptToken": "…", "action": "ack" }
  ],
  "publish": [
    { "topic": "faturas", "body": {"total": 10} },
    { "topic": "eventos", "groupId": "cliente-7", "body": {"tipo": "faturado"} }
  ],
  "offsets": [
    { "topic": "entrada", "partition": 0, "consumerGroup": "faturamento", "receiptToken": "…", "offset": 1201 }
  ]
}
```

- **`settle`**: mensagens que este consumidor recebeu, com o `receiptToken` da entrega. `action` é `ack` (o padrão), `release` (de volta à fila, pronta na hora) ou `deadLetter` (não vale numa fila FIFO nem numa dead-letter).
- **`publish`**: cada item é o que a publicação naquele tópico seria, com os campos de [um item de um lote](16-api-cliente.md#mensagens-em-lote-post-messagesbatch-ack-e-visibility): uma fila, uma fila FIFO, um distribuidor ou um stream.
- **`offsets`**: de onde um grupo de consumidores segue numa partição de um stream, com o `receiptToken` do último registro lido e o **próximo** offset a ler.
- **`id`**: um GUID v7 escolhido por quem chama. Opcional, mas só uma chamada com `id` pode ser repetida com segurança.

Não existe `begin` (D370): nada fica aberto no servidor entre duas chamadas, então um cliente que para antes do commit não deixa nada para limpar.

| Resposta | Quando |
|---|---|
| `200`, `"status": "committed"` | Confirmada e aplicada; `results` traz para onde foi cada publicação |
| `202`, `"status": "committing"` | Confirmada; a aplicação está demorando mais que `write.commit.timeout` e segue sozinha. **Não é erro** |
| `409 transaction.aborted` | Uma mensagem ou uma posse já não era deste consumidor. Nada foi aplicado; `details` diz qual item |
| `409 transaction.id-conflict` | O mesmo `id` com outro conteúdo |
| `400 transaction.expired` | O `id` é mais velho que `transactions.retention` |
| Outro `4xx` | Um item inválido (um tópico que não existe, um corpo grande demais, uma permissão): nada aconteceu |
| `5xx`, ou sem resposta | **Não se sabe.** Repita com o mesmo `id` e o mesmo conteúdo |

`GET /transactions/{id}` responde o que aconteceu com ela, por `transactions.retention` (1 h): ao token que a mandou e a um token `admin`; a qualquer outro é `404 transaction.not-found`. O token precisa de `consume` nos tópicos de `settle` e `offsets` e de `publish` nos de `publish`.

A resposta traz o que aconteceu (`status`, `results`, `reason`, como no commit) e também **o que há nela** (D389), sem o conteúdo das mensagens:

| Campo | O que é |
|---|---|
| `settle` | As mensagens recebidas: `topic`, `id` e `action` |
| `offsets` | Os grupos de consumidores movidos: `topic`, `partition`, `consumerGroup` e o próximo `offset` |
| `publish` | Só de uma abortada: o `topic` de cada publicação que não aconteceu. As outras estão em `results` |

Os itens vêm na ordem do pedido, então o `settle[1]` de um `reason` é o segundo de `settle`. Uma que acabou antes de o nó ser atualizado não tem os seus offsets, nem o que pediu, se foi abortada.

### A lista

`GET /transactions?limit=50` (de 1 a 200) mostra a um token `admin` as últimas transações do cluster, de quem quer que as tenha mandado: nativas, do RabbitMQ e do Kafka (D388). O que está em andamento vem primeiro, a mais antiga no alto, e nunca é cortado pelo `limit`; depois as que acabaram, a mais nova no alto.

| Campo | O que é |
|---|---|
| `id` | O `id`, ou o `transactional.id` de um produtor Kafka |
| `origin` | `native`, `amqp` ou `kafka` |
| `status` | `open` (só Kafka: o produtor ainda não a terminou), `committing`, `aborting`, `committed` ou `aborted` |
| `startedAt`, `expiresAt` | Quando começou, e quando uma aberta é abortada sozinha |
| `topics`, `settled`, `published` | O que ela toca, ou teria tocado se foi abortada: os tópicos, as mensagens recebidas e as publicações (os números não são conhecidos no Kafka) |
| `reason` | O código do erro do item que a abortou |

Cada coordenador responde da sua memória, então a lista não custa disco e vai até onde vai `transactions.retention`. A [aba Transações](20b-cli-ui.md#transações) do `taba-cli` a mostra.

## O que é garantido

1. **Tudo ou nada.** Uma vez confirmada, toda operação é aplicada, caia o nó que cair, desde que o cluster volte com o seu quórum. Recusada ou abortada, nenhuma é.
2. **Um só resultado.** O mesmo `id` nunca tem dois resultados, e nada dele é aplicado duas vezes (com o limite do FIFO [abaixo](#limites)).
3. **Uma mensagem numa transação não é entregue a mais ninguém** entre a decisão e o ack, mesmo que a invisibilidade dela acabe nesse meio-tempo.
4. **Um leitor de um stream só vê o que foi confirmado**, na ordem dos offsets, a menos que peça mais.

Ela é atômica, não simultânea: as operações são aplicadas com um instante de diferença entre si, e quem lê duas filas pode ver uma antes da outra.

## Como funciona

![O caminho de uma transação](../diagrams/img/pt-BR/transaction.svg)

1. **Conferir.** O nó valida cada item. As filas que um distribuidor alcança são resolvidas aqui e não mudam depois.
2. **Prender.** Cada mensagem de `settle` é **presa** (D378): o recibo dela passa a ser `txn:<transação>:<recibo>`, por quórum, então ninguém mais a recebe. Um recibo que já não vale para a transação aqui. As posses das partições de `offsets` são renovadas.
3. **Decidir.** O coordenador grava um registro com tudo o que há para fazer. **Com esse registro no quórum, a transação está confirmada** (D376).
4. **Aplicar.** Publicações, acks e offsets, quantas vezes for preciso: cada um é idempotente.

**O coordenador** de uma transação é o nó que lidera a partição do seu `id` no stream interno `taba.transactions` (16 partições, compactado, replicado como qualquer stream). O stream é criado no primeiro uso, quando todos os nós o conhecem, e nunca aparece numa lista, numa métrica ou no bucket do S3. Quando um coordenador cai, o próximo pergunta a **todos** os membros até onde vai o log de cada um antes de liderar (D384), então uma decisão nunca se perde; ele relê as decisões e as conclui.

**Uma mensagem presa cujo prazo vence não é entregue**: o dono dela pergunta ao coordenador. Confirmada, ela recebe o ack; desconhecida, um aborto é **gravado primeiro** (D377) e só então a mensagem volta à fila com o recibo original. Se o coordenador não puder ser alcançado, a mensagem espera: preferimos o atraso à duplicata (D374).

### Num stream

Os registros de uma transação vão para o log com um **marcador** depois deles (`COMMIT` ou `ABORT`), o lote de controle do Kafka (D379). O **fim estável** de uma partição é o offset do primeiro registro da transação aberta mais antiga.

| Leitor | O que recebe |
|---|---|
| API de clientes, grupos de consumidores, AMQP | Até o fim estável, sem registros abortados nem marcadores |
| API de clientes com `isolation=uncommitted` | Até o fim confirmado, com os abortados e sem marcadores |
| Kafka `read_committed` | Até o fim estável, com a lista das transações abortadas |
| Kafka `read_uncommitted` | Até o fim confirmado, com os lotes como estão no disco |

Um marcador ocupa um offset, então **os offsets têm saltos** num stream com transações: use o `nextOffset` da resposta, nunca "o último mais um". Um stream em que ninguém escreve dentro de transação não muda.

## Configuração

| Chave | Padrão | O que é |
|---|---|---|
| `transactions.max-operations` | 1000 | Operações de uma transação; um distribuidor conta uma por fila e stream que alcança |
| `transactions.max-bytes` | 5 MB | Os corpos de uma transação somados |
| `transactions.timeout.default` | 60 s | Quanto um commit do AMQP espera pelo seu resultado |
| `transactions.timeout.max` | 15 min | O maior `transaction.timeout.ms` que um produtor Kafka pode pedir |
| `transactions.retention` | 1 h | Por quanto tempo o resultado de um `id` é lembrado |
| `transactions.producer-id.expiration` | 24 h | Um produtor parado há esse tempo é esquecido por uma partição |
| `transactions.transactional-id.expiration` | 7 d | Um `transactional.id` parado é esquecido |

Detalhes em [22-configuracao.md](22-configuracao.md#transações). A métrica `taba.transactions` conta as decididas por resultado, e os eventos `taba.transaction.*` estão no log ([13-observabilidade.md](13-observabilidade.md)).

## Limites

- **As filas FIFO deduplicam por `fifo.dedup.window`** (300 s). Se a aplicação de uma transação confirmada parar por mais que isso (um quórum perdido por minutos), uma publicação FIFO pode se repetir.
- **Uma mensagem presa espera pelo seu coordenador.** Com a partição do coordenador sem primário, as mensagens presas pelas transações dele não são entregues até ela ter um.
- O `ttl` de uma mensagem presa continua contando: ela pode expirar, e o ack dela fica então sem efeito.
- **Enquanto houver no cluster um nó de uma versão sem transações**, `POST /transactions` é `409 cluster.conflict` com `Retry-After`. Termine a atualização antes.
- **S3**: o bucket recebe só o que foi confirmado, como registros comuns. Depois de um restore não há transação aberta, e um cliente Kafka com `read_uncommitted` que lê do bucket não recebe os registros abortados. As filas e os streams não são restaurados para o mesmo instante (PRB-179).
- Uma transação aberta segura todos os leitores das partições que toca, até terminar ou o seu tempo acabar.
- As filas voláteis participam, com a durabilidade que têm: o que está em memória vai embora com o nó.

## Fontes e provas

- `crates/taba-node/src/engine/txn/` (o coordenador), `crates/taba-node/src/engine/messages/held.rs` (mensagens presas), `crates/taba-node/src/engine/log/transactional.rs` e `crates/taba-node/src/storage/log/producers.rs` (streams), `crates/taba-node/src/http/transactions/mod.rs` (as rotas).
- Casos de uso `UC-TRX-001` a `UC-TRX-026`, `UC-GTW-060` a `UC-GTW-065`, `UC-CNT-049`, `UC-CNT-050` e `UC-CLI-060` a `UC-CLI-073` em [26a](26a-casos-de-uso-implementados.md); testes em `crates/taba-node/tests/transactions.rs`, `crates/taba-node/tests/transactions_cluster.rs`, `crates/taba-node/tests/gateway_kafka.rs` e `crates/taba-node/tests/gateway_amqp.rs`, as linhas `transaction` de `connectors/contract/scenarios/core.scn` nos oito conectores, e `reference/transactions.scn` e `reference/tx.scn` de `connectors/gateway-contract-broker/` com os clientes nativos.
