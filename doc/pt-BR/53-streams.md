---
título: Tópicos do tipo stream
resumo: "O tipo de tópico stream: um log particionado e replicado no estilo do Kafka, ao lado das filas e dos distribuidores. Partições e o particionador murmur2, o formato RecordBatch v2 em disco, a publicação (um registro, itens, bytes de lote) com acks e produtores idempotentes, a leitura por partição e offset, os grupos de consumidores com empréstimo de partição e ack cumulativo, a réplica por fetch, o quorum e o fim confirmado, a tomada de posse de um novo primário, o drain, os reinícios, a retenção, as métricas e o que ainda não foi feito."
tipo: guia
status: parcial
verificado-em: 2026-12-24
fontes: [crates/taba-node/src/storage/log/mod.rs, crates/taba-node/src/storage/log/batch.rs, crates/taba-node/src/storage/log/segment.rs, crates/taba-node/src/engine/log/mod.rs, crates/taba-node/src/engine/log/calls.rs, crates/taba-node/src/engine/log/consume.rs, crates/taba-node/src/engine/log/fetcher.rs, crates/taba-node/src/engine/log/takeover.rs, crates/taba-node/src/engine/log/groups.rs, crates/taba-node/src/storage/log/producers.rs, crates/taba-node/src/engine/log/internal.rs, crates/taba-node/src/engine/log/transactional.rs, crates/taba-node/src/engine/log/murmur.rs, crates/taba-node/src/engine/log/tier.rs, crates/taba-node/src/storage/log/compact.rs, crates/taba-node/src/cluster/backup/streams.rs, crates/taba-node/tests/backup.rs, crates/taba-node/src/cluster/streams/mod.rs, crates/taba-node/src/http/streams/mod.rs, crates/taba-node/src/http/streams/groups.rs, crates/taba-node/tests/stream_topic.rs, crates/taba-node/tests/stream_cluster.rs, crates/taba-node/src/http/topics/mod.rs, connectors/rust/client/src/client/stream/mod.rs, connectors/csharp/Taba.Client/TabaClient.Streams.cs, connectors/terraform/internal/provider/stream_resource.go]
---

# Tópicos do tipo stream

> Leia antes: [09-topicos.md](09-topicos.md) e [16-api-cliente.md](16-api-cliente.md).

Um **stream** é o terceiro tipo de tópico, ao lado da fila e do distribuidor: um log que só cresce, dividido em **partições**, em que um registro não é removido quando é lido. Cada leitor guarda a sua posição (um **offset**), então muitos leitores, e muitos **grupos de consumidores**, leem os mesmos registros de forma independente, de novo e a partir de qualquer ponto que a retenção ainda guarda. É o modelo do Kafka, dentro do Taba: a mesma API, os mesmos tokens e o mesmo cluster. Nada do que existe muda para filas e distribuidores (D287).

## Definição

```json
POST /topics
{ "name": "events", "type": "stream", "partitions": 6, "ttl": 604800, "maxBytes": 10737418240 }
```

| Campo | Padrão | O que é |
|---|---|---|
| `partitions` | `stream.partitions.default` (1) | De 1 a 1000. Só aumenta (`PATCH` com um número menor é `400`): menos partições moveriam as chaves (D308). |
| `ttl` | `retention.ttl.default` | Segundos que um registro é guardado; um segmento inteiro sai quando o registro mais novo dele é mais velho. |
| `maxBytes` | nenhum | O tamanho guardado por partição; acima dele saem os segmentos mais velhos. |
| `maxMessageBytes` | `message.max-bytes` | O maior registro da API JSON. |
| `cleanupPolicy` | `delete` | `delete`, `compact` ou `compact,delete` ([compactação](#compactação)). Não muda depois de criado. |
| `localTtl` | nenhum | Armazenamento em camadas: segundos guardados no disco; os registros mais velhos são lidos do bucket ([abaixo](#backup-em-s3-e-armazenamento-em-camadas)). |
| `localMaxBytes` | nenhum | Armazenamento em camadas: bytes guardados no disco por partição. |

`partitions`, `maxBytes`, `cleanupPolicy`, `localTtl` e `localMaxBytes` são recusados numa fila e num distribuidor. Num cluster, um stream só é criado (ou mudado) quando todos os membros rodam uma versão que conhece o tipo; senão, `409 cluster.conflict` com `Retry-After: 5`, como os alvos de um distribuidor (D258).

## Partições e chaves

Um registro vai para a partição que o pedido diz (`partition`); senão, para a partição da chave dele, `murmur2(chave) & 0x7fffffff % partições` (o cálculo do cliente Java do Kafka, D288); senão, para a próxima partição da vez. A chave da API JSON é o `groupId`. Os registros de uma chave mantêm a ordem dentro da partição deles.

## Armazenamento

Cada partição é uma pasta `${storage.dir}/<tópico>/<partição>/` com segmentos (`<offset base:020>.log`, `.index`, `.timeindex`) e o `partition.meta` (formato, id do tópico, as épocas de líder e o ponto de recuperação). Um `.log` guarda o **RecordBatch v2** do Kafka byte a byte (D291): um lote recebido de um cliente é conferido (CRC-32C, tamanhos, produtor) e escrito como veio (um comprimido é antes escrito por extenso, sem compressão, com o mesmo cabeçalho, D349), só com o offset base e a época de líder preenchidos. Na partida, o que está depois do ponto de recuperação é lido de novo e um lote cortado no meio é descartado; um lote ruim antes do ponto de recuperação para a partição (`failed`). O segmento fecha em `stream.segment.max-bytes` ou `stream.segment.max-age`; os índices ganham uma entrada a cada `stream.index.interval-bytes`. O `fsync` só acontece quando um segmento fecha, no drain e, com `stream.flush.interval`, periodicamente: a durabilidade vem das réplicas, como no Kafka.

O **id do registro** devolvido e entregue é um GUID v7 montado com o timestamp, a partição e o offset, então um registro é achado de novo pelo id sem tabela nenhuma (D291).

## Publicação

A mesma rota de uma fila, `POST /topics/{topic}/messages`:

- **Um registro**: o corpo, como numa fila; `groupId` é a chave; `headers` (um objeto JSON de valores de texto na query) são os cabeçalhos do registro, que só o stream tem (D292). Nomes que começam com `taba.` são reservados (`taba.content-type` guarda um tipo de mídia que não seja JSON). A resposta é `201 {"id", "partition", "offset"}`.
- **Itens**: `POST /topics/{topic}/messages/batch`, com `headers` e `partition` por item. Os itens de cada partição viram um lote, enviado aos primários das partições ao mesmo tempo; cada item tem o seu resultado.
- **Bytes de lote**: `Content-Type: application/vnd.taba.batch` com bytes de RecordBatch v2, o caminho rápido dos conectores. A resposta é `201 {"partition", "offsets": [{"base", "last"}]}`.

`acks` escolhe quanto a resposta espera (D299): `quorum` (padrão: `write.quorum` donos têm o lote), `leader` (o primário escreveu) ou `none` (`202` antes de escrever; sem offsets). `deduplicationId` e `delaySeconds` são `400 validation.not-applicable`.

**Produtores idempotentes** (D298): `POST /topics/{topic}/producers` dá um `producerId`; o conector numera os lotes por partição (`baseSequence` no cabeçalho do lote). Um lote enviado de novo é escrito uma vez só e respondido `200` com `"duplicate": true` e os mesmos offsets; um buraco é `409 stream.out-of-order-sequence`. Precisa de `acks=quorum`. Os últimos cinco lotes de cada produtor ficam guardados por partição, tirados do próprio log conforme ele é escrito ou copiado, então o nó que toma posse da partição os conhece; um retrato (`<offset>.producers`) evita ler o log inteiro na partida. Um produtor que não escreve nada por `transactions.producer-id.expiration` é esquecido.

Um **distribuidor** chega aos streams pelos prefixos e pelos alvos exatos que nomeiam um stream (D301): cada stream que casa ganha um registro, na partição do `groupId`, com `acks=quorum`. Os streams contam em `topics.distributor.max-targets`. Numa publicação em lote, os registros de cada partição vão num lote só, na ordem das mensagens.

## Leitura por partição

`GET /topics/{topic}/messages?partition=0&offset=120&maxMessages=100&waitTime=5`

`offset` ou `from` (`earliest`, `latest` ou um instante RFC 3339) escolhe por onde começar; uma partição é obrigatória quando o stream tem mais de uma. Só os registros **confirmados** são lidos (abaixo). A resposta tem `messages` (cada um com `id`, `partition`, `offset`, `groupId`, `headers`, `publishedAt`), `nextOffset` e os cabeçalhos `taba-partition`, `taba-next-offset`, `taba-start-offset` e `taba-end-offset`. Com `Accept: application/vnd.taba.batch`, o corpo são os lotes como estão no disco. Um offset fora do log é `416 stream.offset-out-of-range`, com os limites nos detalhes. Uma leitura simples nunca move nada.

Os registros de uma [transação](55-transacoes.md#num-stream) só são lidos depois que ela é confirmada, e os de uma transação abortada, nunca; `isolation=uncommitted` lê tudo o que o quórum tem. O fim de uma transação ocupa um offset do log, então pode haver **buracos**: siga a partir de `nextOffset`, não do último offset mais um.

## Grupos de consumidores

`GET /topics/{topic}/messages?consumerGroup=billing&consumerId=worker-1&autoOffsetReset=earliest`

- **Membros**: cada pedido registra o membro no primário da partição 0 do stream; um membro que não pede há `stream.lease.timeout` saiu. Os membros vivos, em ordem, dividem as partições pela posição: o membro `i` de `n` lê toda partição `p` com `p % n == i`.
- **Empréstimos** (D293): o membro pede a cada primário das partições dele; o primário empresta a partição até `stream.lease.timeout`, com uma **geração** que vai no `receiptToken` de cada registro entregue. Uma partição que saiu da parte do membro é devolvida no pedido seguinte. Não há coordenador central.
- **Posição**: o primário guarda um cursor por empréstimo (o que já foi entregue) e o **offset confirmado** por grupo. Um empréstimo novo começa do offset confirmado; senão, de `autoOffsetReset` (`earliest`, ou `latest`, o padrão).
- **Commit** (D297, D309): as rotas de ack da fila, `DELETE /topics/{topic}/messages/{id}?receiptToken=…` e `POST /topics/{topic}/messages/ack`, movem o grupo para depois daquele registro **e de todos os anteriores** na partição dele. Um ack com o token de um empréstimo que acabou é `409 message.stale-receipt`. `autoCommit=true` confirma, a cada leitura, o que as leituras anteriores do membro entregaram (ao menos uma vez, como no Kafka): o que a última leitura entregou fica por confirmar até a leitura seguinte com `autoCommit`.
- `PUT /topics/{topic}/offsets` (`manage`) move um grupo para `earliest`, `latest`, um instante ou um offset por partição, também para trás, e acaba os empréstimos dele. `DELETE /topics/{topic}/leases/{consumerId}?consumerGroup=…` faz um membro sair na hora.

Um commit pedido (um ack, `PUT …/offsets`, um commit de um client Kafka, uma transação) é respondido quando `write.quorum` nós o têm (D380), então a queda de um nó não faz um grupo voltar; o que o `autoCommit` move não espera. Os offsets confirmados são escritos em `groups.json` na pasta da partição a cada `stream.commit.interval` e vão para as réplicas em cada fetch. Um grupo sem empréstimo e sem commit há `stream.group.retention` é esquecido; a réplica mantém os grupos que o primário ainda informa, então um primário novo começa uma retenção inteira para eles.

`GET /topics/{topic}/partitions` lista o primário, as réplicas, o primeiro offset e o fim de cada partição, e o offset confirmado e o atraso de cada grupo.

## Compactação

Um stream com `cleanupPolicy: compact` (ou `compact,delete`) guarda o **último registro de cada chave** (D327), como um tópico compactado do Kafka: para tabelas de estado atual (perfis, configurações, a posição de um trabalho). Todo registro precisa de chave (`groupId`), senão `400 validation.required`. Um registro com chave e **sem valor** é um **tombstone**: ele remove a chave. Na API JSON é `?tombstone=true` com o corpo vazio (só num stream compactado), e ele é lido com `"tombstone": true`; no RecordBatch v2 (conectores, Kafka) é um valor nulo.

A cada `stream.compaction.interval`, cada nó compacta **a própria cópia** de cada partição que tem, até o fim confirmado: pega as chaves dos segmentos fechados (o segmento ativo fica como está) e reescreve os segmentos que têm um registro cuja chave aparece de novo depois. Offsets e limites de lote não mudam: o leitor vê buracos, nunca um registro fora do lugar, e um lote sem nada fica só com o cabeçalho, que as leituras pulam. Um tombstone sai numa passagem posterior à que o aplicou, quando for mais velho que `stream.compaction.tombstone-retention`, então um leitor atrasado vê a remoção antes. Uma passagem lembra até 1.000.000 de chaves; o resto fica para as seguintes.

`compact,delete` também aplica `ttl` e `maxBytes`; `compact` sozinho os recusa (`400 validation.not-applicable`), e nenhum dos dois aceita `localTtl` nem `localMaxBytes`. O `cleanupPolicy` não muda depois de criado: um `PATCH` é `400 validation.immutable-field`, e um `PUT` com outro é `409 topic.immutable-mismatch`, a não ser que peça para recriar.

## Backup em S3 e armazenamento em camadas

Com o [backup em S3](33-backup-s3.md) ligado (`backup.s3.bucket`), todo stream vai para o bucket; não há nada a configurar por stream. Ele nunca fica no caminho da publicação.

- **Quem envia** (D328): o primário de cada partição. Ele envia pedaços do próprio log, como estão no disco, de onde o bucket termina até o **fim confirmado**, fechados por `backup.segment.max-bytes` ou `backup.segment.max-age` (o máximo que uma perda total leva). O nome do objeto diz o que ele cobre, `streams/<tópico>/<topicId>/<partição>/<primeiro offset>_<último>_<timestamp mais novo>_<época>.seg`, então um nó sabe o que o bucket tem por uma listagem. Os offsets confirmados dos grupos vão para `streams/<tópico>/<topicId>/<partição>/offsets.json` a cada `backup.meta.interval`. Um flush (`POST /node/backup/flush`), o drain e uma parada planejada enviam o que falta; o `GET /node/backup` mostra isso em `streamPending`.
- **Retenção**: o primário apaga do bucket os objetos mais velhos que passaram do `ttl` ou do `maxBytes` (a cada `backup.reconcile.interval`); o objeto mais novo sempre fica, porque é ele que diz onde o bucket termina. Um stream só compactado mantém todos os objetos (PRB-149). Apagar o tópico apaga os objetos dele.
- **Restauração** (D329): antes de um nó liderar uma partição, depois da cópia dos outros membros, ele olha o bucket. Quando o bucket vai além de todos os nós, ele baixa a diferença (um stream em camadas só o que o disco dele guardaria) e os offsets dos grupos; senão, só pega os offsets dos grupos que não conhece. Com o S3 sabidamente fora, a partição é liderada com o que o cluster tem, menos numa restauração, em que o bucket é tudo o que existe e o nó tenta de novo (`503 stream.primary-unavailable`).
- **Disco cheio**: acima de `backup.disk.evict-above`, saem do disco os segmentos fechados mais antigos cujos registros o bucket tem. Um stream compactado mantém o disco. Para em `backup.disk.evict-to`, lendo o uso depois de cada segmento de todas as partições. Nada é enviado por o disco estar cheio: o que o bucket ainda não tem fica.
- **Armazenamento em camadas** (D330): com `localTtl` e/ou `localMaxBytes`, o disco guarda só os registros recentes; os segmentos fechados mais velhos saem dele **depois que o bucket os tem**, e os offsets deles são lidos do bucket (o objeto inteiro é baixado, e os quatro últimos lidos ficam na memória). Os dois precisam do backup (`422 backup.not-configured`) e ficam abaixo do `ttl` (ou do `retention.ttl.default`) e do `maxBytes`. Com o S3 fora, a leitura desses offsets é `503 stream.remote-unavailable` com `Retry-After`; os registros que ainda estão no disco são lidos como sempre.

O primeiro offset de uma partição (`startOffset`, `from=earliest`, `taba-start-offset`) é o mais antigo que o bucket ou o disco tem.

## Réplica e fim confirmado

As partições são posicionadas pelo hash do anel, como os blocos das filas (D306): os donos da posição de `<id do tópico>:p:<partição>` são o primário e as réplicas da partição (`replication.factor`). Uma publicação ou uma leitura em qualquer nó vai ao primário pela porta do cluster; os nós de dados nunca são expostos aos clientes (D305).

As réplicas fazem **fetch** (D289): cada nó mantém uma chamada de long polling com cada primário que acompanha, pedindo o que as partições dele têm depois do fim que ela já tem. O primário responde na hora quando há algo novo, ou depois de `stream.fetch.wait`. O offset de onde a réplica pede diz o que ela já tem: com ele o primário move o **fim confirmado** da partição (o *high watermark*) para o `write.quorum`-ésimo maior fim entre o primário e as réplicas ouvidas dentro de `stream.replica.lag-max`. Só registros antes do fim confirmado são lidos, e `acks=quorum` responde quando o lote está antes dele. Cada resposta também leva o fim confirmado e os offsets confirmados dos grupos.

Cada primário escreve com uma **época de líder** (a versão da tabela de membros quando começou a liderar). Uma réplica que tem registros de uma época que o primário terminou antes corta o log ali primeiro (como o Kafka); uma réplica atrás da retenção do primário recomeça no primeiro offset do primário.

## Liderança, entrada, drain e reinícios

- **Tomada de posse**: um nó que vira primário de uma partição (um nó que entrou, ou uma réplica depois que o primário saiu) primeiro pergunta a todos os membros onde a partição está (época e fim) e copia do mais adiantado, então nunca lidera com menos do que o cluster tem. Até terminar, uma publicação naquela partição espera e, depois de `write.commit-timeout`, é `503 stream.primary-unavailable` com `Retry-After`. Isso difere do plano (D290: o dono anterior continuaria liderando até o novo alcançar); ver PRB-136.
- **Drain**: antes de sair do anel, o drain espera até as réplicas de toda partição que o nó lidera terem o log inteiro (dentro de `drain.timeout`) e escreve tudo no disco; os novos primários tomam posse a partir delas.
- **Reinício**: as pastas de um stream não são separadas como uma vida (não têm `_topic.db`): um nó que volta no mesmo disco acha as partições onde estavam e copia só o que falta. Uma partição que o nó não possui mais é apagada quando o primário dela tem pelo menos o que ela tem.

## Métricas

No nó que lidera cada partição: `taba.stream.partition.end`, `taba.stream.partition.committed` e `taba.stream.group.lag` (por grupo), com os rótulos `messaging.destination.name`, `messaging.destination.partition.id` e `messaging.consumer.group.name` ([13-observabilidade.md](13-observabilidade.md#streams)).

## Apagar um stream

`DELETE /topics/{topic}` remove um stream e todas as partições, também do bucket S3. Com `?ifEmpty=true`, um stream que ainda retém registros (alguma partição com `endOffset` acima de `startOffset`) é `409 topic.not-empty` e fica: registros só saem de um stream pelo `ttl` e pelo `maxBytes`, então é isso que os providers Terraform e Pulumi usam enquanto o `force_destroy` está desligado.

## Conectores e ferramentas

- **Rust** (`taba_client::stream`) e **C#** (`ITabaStreamClient`): criar, aumentar partições, publicar registros (JSON ou RecordBatch v2 codificado pelo conector, com o particionamento `murmur2` igual ao do cliente Java do Kafka), produtor idempotente, leituras simples, grupos de consumidores (confirmar, reposicionar, sair) e as partições ([21-conectores.md](21-conectores.md)). O cenário de contrato `connectors/contract/scenarios/stream.scn` roda pelos dois.
- **`taba-cli`**: `topic create --type stream --partitions`, `publish --partition --header --acks`, `consume --partition --offset|--from` ou `--consumer-group`, `topic partitions` e `topic reset-offsets` ([20-cli.md](20-cli.md)). A interface em tela cheia cria e edita um stream, publica registros com chave, partição e cabeçalhos, navega por uma partição a partir de um offset, de uma chave ou de um momento (com a hora em que cada registro foi publicado), busca um texto nos registros, mostra um grupo de consumidores como referência (o que ele ainda não processou) e o move, e mostra as partições, o atraso de cada grupo e os gráficos de atraso, crescimento e fim de cada partição ([20b-cli-ui.md](20b-cli-ui.md#partições-de-um-stream)).
- **Terraform e Pulumi**: o recurso `taba_stream` / `Stream` ([40-terraform.md](40-terraform.md)); o conector Go leva `Partitions` e `MaxBytes` para ele.
- **Clients Kafka**: o gateway Kafka serve os streams aos clients nativos do Kafka, com SASL/PLAIN e o token como senha ([39-gateway.md](39-gateway.md#kafka)); um registro produzido por ele é lido por um consumidor nativo, e o contrário também.
- **Clientes RabbitMQ**: uma fila declarada com `x-queue-type: stream` pelo gateway AMQP é um stream de uma partição, lido a partir de `x-stream-offset` ([39-gateway.md](39-gateway.md#filas-do-tipo-stream)).
- **`docker/validate.sh`** publica num stream de três partições antes, durante e depois de um nó ser derrubado e drenado, e confere que cada registro está no log exatamente uma vez e que um grupo de consumidores lê todos.

## Limites e o que ainda não foi feito

- Um lote comprimido é guardado sem compressão (D349): o disco guarda os registros como são, não o lote menor que o cliente mandou. Numa [transação](55-transacoes.md), uma aberta segura todos os leitores das suas partições até terminar ou o prazo dela vencer.
- No bucket, um stream compactado guarda todas as versões de todas as chaves (PRB-149), e os objetos lidos de volta vêm inteiros (PRB-151). Se todas as cópias de uma partição se perderem com o S3 fora e a partição for escrita de novo antes de uma restauração, o bucket e o log discordam nesses offsets (PRB-152).
- Os conectores, o `taba-cli`, o Terraform e o Pulumi ainda não criam um stream com `cleanupPolicy`, `localTtl` nem `localMaxBytes` (PRB-150): use a API ou o gateway Kafka.
- Um client Kafka ainda não produz num distribuidor (D303, PRB-147).
- `GET /stats/topics` e as métricas de tópico ainda veem um stream como um distribuidor sem contadores (PRB-138).
- O fetch entre os nós viaja em JSON com base64 (PRB-137).
- Os conectores Java, Node.js, Python, Go (registros), PHP e Ruby ainda não têm as operações de stream.
- A TUI só faz leituras simples de um stream, nunca como grupo de consumidores: ela mostra um grupo só como referência (D345, PRB-160).
- Uma chave muito usada concentra a carga numa partição e num nó, como no Kafka.
- Um nó que reinicia e volta a liderar uma partição responde `endOffset` 0 em `GET /topics/{topic}/partitions` até uma réplica fazer fetch nele: os registros estão no log dele, mas ele só os conta como confirmados quando o quórum volta a dizer isso. Leia de novo antes de dar um stream por vazio logo depois de um reinício. Nesse momento, o `DELETE` com `?ifEmpty=true` pode apagar um stream que tem registros ([KI-056](36a-problemas-conhecidos.md#ki-056-um-stream-com-registros-apagado-pelo-ifempty-logo-depois-de-o-primário-reiniciar)).
- Com `acks=leader` ou `none`, um registro já respondido some se o primário cair antes de uma réplica buscá-lo; nenhum consumidor o leu, porque só registros confirmados são lidos.
- O cache de páginas do sistema operacional, por onde os segmentos são lidos, fica fora do `memory.limit` ([38-benchmarks.md](38-benchmarks.md)).
- As tarefas abertas (PRB-130 a PRB-139, PRB-149 a PRB-152, PRB-155 a PRB-157) estão no [roadmap](32-roadmap.md).

## Fontes e provas

- `crates/taba-node/src/storage/log/` (segmentos, lotes, recuperação), `crates/taba-node/src/engine/log/` (publicação, leitura, grupos, fetch, tomada de posse), `crates/taba-node/src/cluster/streams/` (posicionamento e chamadas entre os nós), `crates/taba-node/src/cluster/backup/streams.rs` (o bucket), `crates/taba-node/src/http/streams/` (as rotas).
- Casos de uso `UC-LOG-001` a `UC-LOG-056`, `UC-CNT-045` a `UC-CNT-048`, `UC-CLI-039` a `UC-CLI-047` e `UC-IAC-036` em [26a](26a-casos-de-uso-implementados.md); testes em `crates/taba-node/src/storage/log/tests.rs`, `crates/taba-node/src/engine/log/tests.rs`, `crates/taba-node/src/cluster/streams/tests.rs`, `crates/taba-node/tests/stream_topic.rs`, `crates/taba-node/tests/stream_cluster.rs` e `crates/taba-node/tests/backup.rs`.
