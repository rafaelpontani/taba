---
título: Armazenamento
resumo: Onde cada dado do nó mora — memória primeiro, overflow para o disco, um banco SQLite por tópico, o banco do nó, o banco de eventos — e o que acontece num reinício.
tipo: explicação
status: estável
verificado-em: 2026-11-07 @ d79a140
fontes: [crates/taba-node/src/storage, crates/taba-node/src/engine/messages/mod.rs, crates/taba-node/src/engine/messages/rates, crates/taba-node/src/engine/topics/mod.rs, crates/taba-node/src/engine/tokens/mod.rs]
---

# Armazenamento

> Leia antes: [03-conceitos.md](03-conceitos.md). Leia depois: [11-durabilidade.md](11-durabilidade.md).

## Regra geral

**As mensagens vivem em memória.** O disco entra por **overflow** (a memória encheu), pelo **drain** (o nó vai sair) e para guardar o que **precisa sobreviver**: as definições de tópico, os tokens e o estado do nó. A durabilidade de uma mensagem confirmada vem da **replicação em vários nós** ([10-publicacao.md](10-publicacao.md)), não do disco de um nó.

Cada mensagem está em **um só lugar** no nó (memória **ou** disco), e todas as operações (entrega, ack, invisibilidade, `ttl`, dead-letter) funcionam igual nos dois.

## Mapa do disco (`storage.dir`)

A última pasta do caminho **precisa se chamar `taba`** (validação de partida). Padrão: `/var/lib/taba`.

```
${storage.dir}/
  _node.db                 banco do nó (SQLite, WAL)
  _backup.db               banco do backup em S3 (só com `backup.s3.bucket`): fila de envio, referências, segmentos
  _sync/sync.db            banco de eventos; só existe durante a sincronização
  manifest.json            manifesto da vida em execução: ID, membros ativos com IPs, versão da tabela, `last_seen` (a cada 10 s), marca d'água dos IDs (o maior instante que o gerador usou, acima do qual a próxima vida começa), início do log de excluídos
  _lives/<ID antigo>/      uma pasta por vida anterior: os tópicos dela e o `manifest.json`; ficam até o fim da restauração
  _previous-life/          disco sem manifesto (versão anterior), posto de lado num reinício; apagado ao fim da recuperação
  <topico>/                uma pasta por tópico (maiúsculas viram "~" + minúscula: Pedidos → ~pedidos/)
    _topic.db              banco do tópico (SQLite, WAL), só com o que está em disco: linhas e corpos
  <stream>/<partição>/     uma pasta por partição de um tópico stream que este nó possui (sem `_topic.db`)
    partition.meta         formato, id do tópico, épocas de líder, ponto de recuperação
    <offset base>.log      segmento: RecordBatch v2 como recebido, com seus .index e .timeindex
    groups.json            offsets confirmados dos grupos de consumidores
```

Tudo é **estritamente local**: nenhum desses arquivos é copiado entre nós. O que trafega são as mensagens e os metadados pelo protocolo de registro + commit e, num stream, os lotes que as réplicas buscam no primário e gravam nos próprios segmentos ([53-streams.md](53-streams.md#armazenamento)). As pastas de um stream não são postas de lado num reinício: não têm `_topic.db`, e o nó encontra suas partições onde estavam.

![Mapa do disco de um nó](../diagrams/img/pt-BR/disk-storage.svg)

## Memória e overflow

- **Limite:** `memory.limit` (sem padrão). **Sem ele, nada vai para o disco por overflow.**
- Ao atingir o limite, as mensagens excedentes são gravadas em disco: a **linha e o corpo** vão para o banco do tópico numa transação. Ao ler uma mensagem que não está em memória, ela é buscada no disco.
- **Divisão entre tópicos.** A memória não é dividida igualmente. Cada tópico tem uma **taxa de leitura** (média móvel das mensagens consumidas por segundo na janela `memory.rate.window`, padrão **5 min**; a mesma janela calcula `publishRate` e `consumeRate`). Cada tópico tem direito a uma **reserva** (`memory.topic.reserve`, padrão **1000** mensagens) independente da taxa, para um tópico novo não começar jogando mensagens em disco. Acima das reservas, quem tem menor taxa de leitura perde a memória primeiro.
- **O que fica na memória:** a lista de prontos (as próximas a entregar) e as recém-chegadas. Não se usa LRU/LFU: cada mensagem é lida **uma vez** e apagada pelo ack, então histórico de acesso não prediz nada.
- **Resumo do overflow:** um log `info` (`taba.storage.overflow`) a cada 60 s, só se houve overflow.
- **Drain:** o limite efetivo cai a **zero** e tudo vai para o disco ([07-cluster.md](07-cluster.md)).

## O banco do nó (`_node.db`)

SQLite local, **uma conexão atrás de um `Mutex`** (escritor único). Tabelas:

| Tabela | Chave | Guarda |
|---|---|---|
| `topics` | `name` | A **definição** de cada tópico (JSON). Uma linha por tópico, gravada no commit, numa transação |
| `tokens` | `id` | Os tokens de acesso: nome, permissões, prefixos, datas, **sal** (128 bits) e **hash salgado** do segredo. **Nunca o segredo** |
| `state` | `key` | Estado do nó; hoje a marca `save_completed` (o fim do drain) |
| `losses` | `(topic, id)` | As mensagens declaradas perdidas numa sincronização, consultadas por quem volta de uma exclusão. Expiram em `cluster.message-loss.ttl` (padrão 14 d) |
| `definition_versions` | `(kind, key)` | A **versão** de cada tópico e de cada token que o nó aplicou e a **lápide** de cada remoção, com o `topicId` do tópico e o instante em que foi aplicada. Uma linha por definição, escrita junto com a definição; a lápide sai depois de 1 hora ([07-cluster.md](07-cluster.md), seção 10) |

A versão do esquema é gravada no banco (`SCHEMA_VERSION`); um banco de versão **mais nova** que a do nó não é tocado.

## O banco do tópico (`<topico>/_topic.db`)

Tabela `messages`, **uma linha por mensagem em disco**: `id`, `content_type`, `group_id`, `published_at`, `delivery_count`, `invisible_until`, `receipt_token`, `age_base` (de onde o `ttl` conta: a publicação, ou a entrada na dead-letter), `dead_lettered_at`, `dead_letter_reason`, `position` (a posição no anel) e, na FIFO, `deduplication_id` e `delete_at`. Índices por `invisible_until`, `age_base`, `group_id` (o fim de um grupo sai dele, em ordem de `id`), `position`, e os parciais `(group_id, deduplication_id)` (só as linhas com `deduplication_id`) e `delete_at` (só a linha curta do ack FIFO), para as outras linhas não pagarem entrada neles. Um banco de versão anterior tem esses dois inteiros: viram parciais quando ele abre (D192).

**Corpo.** O corpo são os bytes como vieram. Até `storage.body.inline-max` (padrão 256 bytes) ele fica na própria linha (coluna `body`); um maior vai para a tabela `bodies` (`id`, `body`), para as atualizações de estado da linha (entrega, prazo) não o regravarem. A linha e o corpo são gravados e apagados **na mesma transação**. Uma pasta de tópico de versão anterior pode ainda ter arquivos `<id>.body`: são lidos quando a linha não tem corpo e apagados com a mensagem, mas nada grava arquivo.

Ele responde: a mensagem mais antiga, as próximas a vencer, as mensagens de um bloco (faixa pela posição, para os streams de sincronização e a limpeza) e as contagens.

**`topic_meta`.** Cada banco de tópico guarda o `topicId` para o qual a pasta foi criada (chave `topic_id`); a restauração de uma vida anterior descarta as mensagens de um tópico recriado com outro `topicId` ([07-cluster.md](07-cluster.md), seção 10.6). Uma pasta de antes do registro não o tem, e o tópico conta como o mesmo.

**Log de excluídos.** A tabela `excluded` (`id`, `position`, `at_ms`) guarda o `id` de toda mensagem que **saiu do tópico morta** (ack, `prune`, envio à dead-letter; o `ttl` não entra), com a posição no anel (o bloco é achado por ela). O registro é gravado **na mesma transação** que apaga a mensagem, sem fsync extra (`storage.db.synchronous` segue como configurado). O log tem limite de idade (`storage.excluded.max-age`, 24 h) e de tamanho (`storage.excluded.max-size`, 100 MB, somando todos os tópicos); os registros mais antigos saem primeiro, e a **data de início da gravação contínua** (chave `excluded_since` da tabela `state` do `_node.db`) avança até o instante do registro mais novo descartado ([07-cluster.md](07-cluster.md), seção 10).

**Escritor único, commit em grupo (D192).** Cada banco de tópico tem **uma conexão de escrita**. As escritas frequentes (publicar, entregar, confirmar, os pares da `expiry`) entram na **fila de escrita** do tópico; a primeira chamada que espera vira a **líder**: leva tudo o que está na fila, grava numa **transação só** e acorda as outras. Quem chega enquanto ela grava entra na rodada seguinte, com o que se juntou nesse meio-tempo. Nas rotas de lote ([10-publicacao.md](10-publicacao.md)) o motor põe as escritas na fila segurando o tópico, **solta o tópico** e só então espera o commit: as outras chamadas do tópico entram no mesmo commit, e a resposta ao cliente continua só depois dele. As escritas raras (linha curta da FIFO, dead-letter, evicção, limpezas) pegam a conexão de escrita depois de a fila esvaziar.

**Leituras.** As leituras usam **conexões só de leitura** (modo WAL), em paralelo com a escrita. Uma leitura por `id` (metadados, corpo, o par da mensagem na `expiry`) vê o que ainda está na fila. As páginas de mensagens e os pares mais próximos da `expiry` (o que a janela de prontas e a lista de invisíveis leem segurando o tópico) **não esperam a fila** (D193): com a fila parada por um instante, a leitura fixa o seu instantâneo do banco e copia o que está pendente na sua faixa, e depois aplica a cópia por cima das linhas (a mensagem removida sai, a alterada é filtrada pelos valores novos, a nova entra); a página continua voltando cheia só quando pode haver mais depois dela. A cópia é só do que a página pode devolver (D194): os primeiros `limit` IDs da fila no sentido da página; quando a fila tem mais além deles, a página para no último copiado e continua dali com outra leitura, e o seu custo acompanha a página, não o tamanho da fila. As outras leituras por faixa (contagens, idades, listagens de bloco) esperam a fila esvaziar antes.

**Entrega sem esperar o commit (D193).** Nas rotas de lote do nó sozinho (D191) a entrega põe a sua escrita (contador, prazo, `receiptToken`) na fila e responde sem esperar o commit; uma thread de fundo (`taba-flush`) espera a gravação e registra uma falha. A publicação e o ack continuam respondendo só depois do commit. As escritas da tabela `expiry` feitas ao escolher o que entregar, e as do reabastecimento da janela depois de um lote, entram no mesmo escopo adiado e são esperadas depois de soltar o tópico.

**Checkpoint.** A cópia do WAL para o arquivo do banco roda em **segundo plano** (`PASSIVE`, com conexão própria), pedida pela escrita a cada 32 MB gravados; o checkpoint do próprio SQLite na escrita fica só como rede de segurança, perto de 400 MB de WAL.

**Ordem de gravação** (para a queda não corromper): a linha e o corpo entram e saem **numa transação**, então uma queda deixa os dois ou nenhum. Com um arquivo `<id>.body` antigo, o arquivo é apagado depois da linha. O nó que reinicia volta como nó novo e refaz do cluster.

**Durabilidade do SQLite:** `storage.db.synchronous` (padrão `NORMAL`, com WAL): como a durabilidade vem da replicação, não se paga o `fsync` de cada gravação.

**Banco corrompido ou disco cheio:** o nó entra em `failed` ([07-cluster.md](07-cluster.md)). **Não há tentativa de reparo.**

## Definições de tópico e tokens: quem decide

Uma definição de tópico ou de token é um dado **pequeno, raro de mudar e do interesse do cluster inteiro**. **Todo nó conhece todas**; não são particionadas pelo anel.

- **Dono da definição.** Cada definição tem um **dono** no anel: o primeiro nó ativo na posição do hash de `topic:<nome>` (ou `token:<id>`). Criação, alteração e remoção são **propostas ao dono** (`POST /cluster/definitions/propose`). Ele confere com o próprio estado (nome já existe, `expectedId`), dá a **próxima versão**, grava num **herdeiro** (o próximo dono da posição que responde; se há outros donos e nenhum responde, a mudança é **recusada com `503`**) e aplica em si. Em seguida manda a mudança decidida a todos os outros (`POST /cluster/definitions/apply`) e responde ao cliente depois dos que respondem dentro de `write.commit.timeout`; os demais a recebem pelo quadro `definition` do canal.
- **Criar ou atualizar (`PUT /topics/{topic}`):** a proposta (`upsert`) leva a definição declarada e o dono decide, com a tabela dele e sob o bloqueio do nome, se cria, altera, recria ou não faz nada, de modo que a escolha e a mudança são um passo só. Nada a mudar não gera versão nova ([16-api-cliente.md](16-api-cliente.md#criar-ou-atualizar-um-tópico-put-topicstopic)).
- **Versão:** um nó só aplica uma versão **maior ou igual** à que já tem.
- **Falha:** nunca há alteração parcial visível; um nó só serve a nova definição **no commit**.
- **Remoção:** `DELETE /topics/{topic}` **sempre funciona**, mesmo com mensagens pendentes: cada nó apaga todas as mensagens do tópico que tem (memória, disco e metadados). Com `?ifEmpty=true`, só remove uma fila sem nenhuma mensagem em nenhum nó, e só o `id` que contou.
- **Dead-letter:** não tem definição própria; é derivada da fila de origem, criada e excluída com ela, e não gera linha em `topics`.
- **Tokens:** o segredo **nunca trafega entre nós**: só o sal e o hash. A validação é uma consulta **local em memória**. O nó **não confia** nos tokens que acha no disco (podem estar desatualizados); eles vêm do cluster.
- **Dados de consumo** (profundidade, taxas, histogramas) **nunca vão ao disco**: ficam em memória, por nó.

## O que se refaz na partida

A **lista de prontos**, a **lista de invisíveis**, as **contagens por grupo** e as **taxas** são **derivadas** dos metadados e reconstruídas quando o tópico é aberto (reinício ou novo dono). Não se guardam. A lista de invisíveis tem teto (`delivery.invisible-list.size`); os pares que não cabem ficam na tabela **`expiry`** do banco do tópico (`invisible_until`, `id`, chave pelo prazo, com índice por `id` para achar o par de uma mensagem), que também é derivada: é esvaziada e refeita dos metadados quando o tópico é aberto.

## Banco de eventos (`_sync/sync.db`)

Existe só durante a sincronização de um nó que entra: tabela `events` (número de sequência crescente, método, caminho, cabeçalhos, corpo — a chamada como chegou) e `loaded` (os IDs que a carga trouxe, para a verificação final). É descartado quando a tabela esvazia ([07-cluster.md](07-cluster.md), seção 5). Limite: `cluster.sync.log.max-bytes`.

## Reinício

| Situação | O que acontece |
|---|---|
| **Produção** | Todo reinício é de **nó novo** (ID novo). O disco antigo é posto de lado em `_lives/<ID antigo>` (sem manifesto, em `_previous-life`) e usado, em segundo plano, para devolver ao cluster mensagens que só ele tinha |
| **Um nó só** (fator 1) | Igual: o nó restaura a vida anterior para si, e os tópicos e tokens voltam com ela. Para começar limpo, apague o volume ou o diretório |

## O banco do backup (`_backup.db`)

Só existe com o **backup opcional em S3** ([33-backup-s3.md](33-backup-s3.md)). É local como os outros, e **nunca** entra no caminho da publicação: o commit de uma mensagem só **insere uma linha** nele.

| Tabela | Guarda |
|---|---|
| `outbox` | Os `id` das mensagens que o nó (dono) ainda não mandou ao S3. Só o `id`: o corpo e os metadados vêm de onde a mensagem está. Sem teto: se o disco enche, o nó entra em `failed`, como com qualquer falta de espaço |
| `saved` | Onde cada mensagem salva está no bucket (segmento, deslocamento, tamanho): é o que deixa o nó **apagar o corpo do disco** e ler de volta por `Range`. A réplica recebe a referência por aviso do primário |
| `segments` | Para cada segmento que **este nó** gravou: quantas mensagens ainda vivem. Quando chega a zero o primário apaga o segmento do bucket, sem consultar o S3 |
| `journal` | As mensagens com estado alterado (ou removidas) desde o último diário |

Numa partida em produção o banco é **zerado**: o nó é novo, e o que o anterior guardava (fila, referências) não vale para a identidade nova (o que o disco da vida anterior devolve entra de novo pela publicação normal, e o novo dono o enfileira).

**Evicção.** Com o disco acima de `backup.disk.evict-above` (85%), o nó apaga só o **corpo** (a coluna `body` da linha, a linha de `bodies` ou o arquivo `<id>.body` antigo) das mensagens que já têm referência no bucket, até `backup.disk.evict-to` (70%). A linha em `_topic.db` fica. Na leitura, o corpo ausente vira um `Range` no segmento. Detalhes e a pausa durante o drain: [33-backup-s3.md](33-backup-s3.md).

## Limites conhecidos

- **PRB-025:** `diskBytes` e `bytes` somam os tamanhos dos corpos do tópico com uma consulta por tópico, que lê todas as linhas dele, a cada leitura de `/metrics/topics*`.
- **PRB-019:** achar a mensagem do meio para rebaixar e conferir as prontas quando `maxDeliveries` muda varrem a memória do tópico; a conferência do `maxDeliveries` e as consultas sob demanda leem as mensagens em páginas.
- **Nomes reservados do Windows:** no Windows, o tópico cujo nome é um dispositivo reservado (`con`, `prn`, `aux`, `nul`, `com0`–`com9`, `lpt0`–`lpt9`) tem a pasta com a marca `~_` (`nul` → `~_nul/`), que nenhum nome de tópico produz. Nos outros sistemas a pasta continua como sempre foi (D80).

## Fontes e provas

- `storage/backup` (o depósito de objetos, o segmento, o diário, os nomes e o `_backup.db`); `storage/db` (`_node.db`, esquema), `storage/messages` (corpo, banco do tópico, ordem de gravação, nome da pasta), `storage/messages/writer` (fila de escrita, commit em grupo, conexões de leitura, checkpoint), `storage/synclog`, `storage/state`, `storage/losses`, `storage/tokens`, `storage/versions`; `engine/messages` (overflow, `rates`, `reserve_memory`); `engine/topics`, `engine/tokens`.
- Casos de uso: UC-ARM (armazenamento), UC-DEF (definições replicadas), UC-DRN (drain como save); veja [26a](26a-casos-de-uso-implementados.md).
- Histórico: `02-arquitetura.md` (3.2 a 3.4).
