---
título: Cluster
resumo: O ciclo de vida do cluster — como um nó entra, como a falha é detectada e votada, freezing, retorno, repasse de chamadas, sincronização, drain, perfil de um nó e a retomada do disco depois de uma queda total.
tipo: explicação
status: estável
verificado-em: 2026-12-25
fontes: [crates/taba-node/src/cluster/members, cluster/service, cluster/channel, cluster/vote, cluster/health, cluster/sync, cluster/recovery, cluster/drain, cluster/state, cluster/restore, cluster/upgrade, cluster/replication/definitions.rs, http/forward]
---

# Cluster

> Leia antes: [03-conceitos.md](03-conceitos.md) e [06-anel-e-replicacao.md](06-anel-e-replicacao.md).

Este documento descreve **como os nós se organizam sozinhos**: entrar, ser monitorado, sair (por falha ou por vontade), voltar e se sincronizar. Não há coordenador: todas as decisões saem de regras que todos os nós aplicam do mesmo jeito.

## Ideia central: um protocolo, dois usos

O **registro + commit** em duas fases serve a dois fins com a mesma mecânica e regras de decisão diferentes:

| Uso | Quem decide | Por quê |
|---|---|---|
| Mensagens ([10-publicacao.md](10-publicacao.md)) | O **quórum** (`write.quorum`, com o primário) | É o caminho crítico de latência |
| Mudança de membros (entrada, saída) | **Todos** os nós | São operações raras e pesadas: mudam o anel de todos |

Regra comum às duas: **antes** da decisão, a operação pode ser abortada (*rollback*); **depois** de decidida, nunca se desfaz, e o coordenador **insiste** (dentro de `write.commit.timeout`) até confirmar. Cada fase é idempotente pelo `operationId`.

## Estados do nó

O nó tem um **estado** (`taba.node.state`) e, separado, um **estado de drain**:

| Estado | Significa |
|---|---|
| `joining` | Pediu para entrar; ainda não está na tabela |
| `syncing` | Está na tabela, carregando tópicos e blocos; **não atende clientes** |
| `active` | Pronto; atende |
| `returning` | Foi excluído (ou saiu por drain) e está recuperando mensagens antes de reentrar |
| `failed` | Disco cheio ou banco corrompido: só reiniciar o processo resolve |

`drainState`: `active` → `draining` → `drained`.

![Estados de um nó](../diagrams/img/pt-BR/node-states.svg)

> O **freezing** não é um estado do nó: é uma propriedade de um membro excluído, exposta como a condição `node-frozen` ([13-observabilidade.md](13-observabilidade.md)).

## 1. Comunicação entre nós

- **Porta própria** (`cluster.port`, padrão 8081), separada da de cliente, com **TLS mútuo**: o nó só fala com quem apresenta o certificado do cluster ([14-seguranca.md](14-seguranca.md)).
- **Chamadas HTTP** (`/cluster/*`): registro, commit, tabela de membros, replicação, streams de sincronização ([18-api-cluster.md](18-api-cluster.md)).
- **Canal permanente** (`GET /cluster/channel`, WebSocket): **um por par de nós**, em malha completa, compartilhado por todos os tópicos. Carrega só **sinais pequenos** (nunca mensagens): o sinal de vida e os avisos de entrega ([12-entrega.md](12-entrega.md)).
- Quem chama é reconhecido pelo **IP de origem** da conexão (todos usam o mesmo certificado, e a tabela guarda os IPs).

## 2. Como um nó entra

![Ingresso de um nó](../diagrams/img/pt-BR/node-join.svg)

![Falha no registro de um novo nó](../diagrams/img/pt-BR/node-register-failure.svg)

1. **Descoberta.** O nó chama a listagem de nós (`GET /cluster/nodes`) pelo endereço do balanceador (`cluster.entry-address`, host e **porta do cluster**). Se a chave falta, o nó não sobe (exceto o primeiro nó e o perfil de um nó).
2. **Primeiro nó.** Só com `cluster.first-node=true`, e só se **ninguém responde pela rede** (conexão recusada ou tempo esgotado), o nó inicia o cluster sozinho como único membro. Um nó que responde sem a tabela de membros (`cluster.node-syncing`) ainda não pertence a nenhum cluster, mas uma resposta não basta, porque num cluster que roda a listagem pode cair num nó que ainda está entrando: depois de **três listagens seguidas** que só acharam nós sem a tabela, o primeiro nó também inicia o cluster (o balanceador que já resolveu o primeiro nó manda a listagem para o próprio nó, PRB-092). Quem responde com qualquer outra coisa, mesmo um erro, foi encontrado: o nó tenta de novo a cada `cluster.bootstrap.retry.interval` (padrão 5 s), até `cluster.bootstrap.retry.max-attempts` (padrão 0 = sem limite).
3. **Pedido de ingresso.** O nó escolhe um membro ao acaso e envia, numa única chamada síncrona, `POST /cluster/nodes/join` com os próprios IPs e a porta do cluster; esse membro passa a **coordenar** o ingresso.
4. **Teste de conexão.** O coordenador tenta chamar o nó novo de volta em cada IP informado. Se falhar, o ingresso é abortado.
5. **Fase 1 (registro)** a todos os nós. Um `409` (há outra mudança pendente) é repetido até `write.commit.timeout`.
6. **Fase 2 (commit)** a todos. Cada nó que efetiva enfileira o quadro `membership` para os pares, para o nó atrasado ou fora do ar acertar a tabela ao voltar. O quadro pode chegar a um par antes da chamada de commit: o par aplica a mudança ao recebê-lo e a conta na fase `channel` de `taba.cluster.membership.changes`, e o commit que chega depois só a confirma, sem contá-la de novo.
7. **Resposta** ao nó novo com a **tabela de membros**. A tabela de tópicos **não** vai na resposta (cresce com o número de tópicos): o nó a puxa depois.
8. O nó novo abre o canal permanente com cada nó da tabela. Quando um nó cai e reinicia, **é ele quem reabre** os canais.
9. **Sincronização** (seção 5) e só então o estado passa a `active` e `/health/ready` responde `200`.

**Falha antes do commit:** rollback nos que já confirmaram e o nó **não entra**; ele refaz o bootstrap do começo no intervalo de nova tentativa. **Falha no commit** (registro já confirmado por todos): não se desfaz; o coordenador insiste até confirmar.

### Uma mudança de membros por vez

Depois que um nó entra, nenhuma outra **entrada, saída ou rebalanceamento** é efetivada até ele ficar **pronto**. Também enquanto uma votação de exclusão está aberta, um pedido de entrada **espera**. A exceção é o próprio nó em sincronização: se ele entra em falha, a votação do desregistro dele é liberada.

Se duas mudanças são coordenadas ao mesmo tempo por membros diferentes, vence a de menor `operationId` (o GUID v7 mais antigo): o outro coordenador **cede**, desfaz o que registrou e tenta de novo depois de uma espera sorteada de 100 a 200 ms.

## 3. Como a falha é detectada

![Remoção de um nó por falha](../diagrams/img/pt-BR/node-removal.svg)

1. O canal permanente carrega um **sinal de vida** (*keepalive*) a cada `cluster.channel.keepalive.interval` (padrão **2 s**). **Não há ping separado.**
2. O canal com um par **cai** quando uma chamada falha, ou nada chega por `2 × keepalive.interval` (no mínimo 500 ms). As chamadas seguintes, a cada `cluster.channel.reconnect.backoff` (padrão 1 s), são as tentativas; esgotadas `cluster.channel.reconnect.retries` (padrão **3**), abre-se a **votação**. Os dois nós tentam reabrir o canal; uma tentativa que falha depois de o outro nó já o ter aberto não muda nada: o canal está de pé.
3. Enquanto isso, os sinais para o nó se acumulam numa **fila de saída** em memória. Se ela passar de `cluster.channel.queue.max-size` (padrão 10 000) ou `max-age` (padrão 60 s), o nó do outro lado é tratado como **falho** e a votação abre sem esperar o fim das tentativas.
4. **Votação de exclusão.** Cada voto é `yes` se o votante também não alcança o candidato. O votante o alcança quando o seu canal com ele está de pé **e** o candidato disse algo nessa conexão dentro do prazo de silêncio (`2 × cluster.channel.keepalive.interval`, no mínimo 500 ms); uma conexão que o candidato acabou de abrir e na qual não disse nada não conta, senão um nó que só abre conexões e fica mudo pareceria alcançável a cada reabertura. Exige-se `ceil(S × cluster.vote.quorum-percent)` votos de **S nós saudáveis** (padrão 51%), com pelo menos `cluster.vote.min-voters` votantes (padrão 2). Nó **saudável** é o que o nó que abre a votação enxerga com o canal ativo e que responde ao pedido; os nós fora do ar **não votam e não entram na base**. Sem saudáveis suficientes, nenhuma exclusão se efetiva (condição `quorum-lost`).
5. **Quem coordena a exclusão:** o de **menor ID entre os que votaram**. O de ordem `k` espera `k × write.commit.timeout` antes de tentar, se o nó ainda consta da tabela.
6. Atingido o quórum, o **desregistro** segue o mesmo protocolo de duas fases. O coordenador insiste até confirmar em todos os nós que sobram, **menos os que ele vê caídos** (esperar um nó fora do ar impediria a exclusão de outro; quem fica com a tabela velha aparece como `membership-divergent`).
7. No commit, quem passa a ser primário das posições do nó removido assume as **filas voláteis** que ele gerenciava, e o anel é recalculado.

### Nó em falha

O nó em `failed` (**disco cheio** ou **banco corrompido**, tanto nos bancos de tópico quanto no `_node.db`) deixa de atender **chamadas de cliente**: num cluster as repassa a um nó são; sem outro nó, responde `503 node.failed`. As rotas de operação e as chamadas entre nós continuam até ele ser excluído. **Só reiniciar o processo** o tira de `failed`: não há reavaliação em execução, para o nó não oscilar entre `failed` e ativo.

### Perder dois nós seguidos (verificado)

Com 3 nós, `docker compose kill taba-2` leva em ~8 s à exclusão do nó (tabela na versão seguinte, condição `node-frozen`). Se **antes de ele voltar** um segundo nó cai, sobra **um** nó, menos que `cluster.vote.min-voters` (2): a condição `quorum-lost` aparece e a exclusão **não se efetiva**. Os dois nós reiniciados **não conseguem reentrar**: o ingresso exige o registro em **todos** os nós da tabela, e a tabela ainda lista o nó morto (`cluster.registration-failed` e `cluster.node-syncing` em laço no log). Sem o backup em S3 não há recuperação automática; a saída é a **exclusão forçada** (D363): `POST /cluster/nodes/{nodeId}/exclude` no nó que sobrou, uma vez para cada nó morto, tira-o da tabela sem votação, pelo mesmo desregistro de duas fases de uma exclusão por voto, e os reiniciados entram como nós novos ([17-api-operacao.md](17-api-operacao.md#post-clusternodesnodeidexclude-exclusão-forçada-de-um-nó)). Ela é recusada enquanto o nó que a recebe ainda alcança o candidato e, com o backup em S3, enquanto o batimento dele está fresco. Por isso: reinicie e atualize **um nó por vez**, esperando `healthy` entre eles.

### Com o backup em S3: vivo não é alcançável

Com `backup.s3.bucket`, "inalcançável" deixa de bastar: cada nó grava um **batimento** no bucket, e a votação de exclusão **só abre depois de o batimento do candidato vencer** (`backup.dead-after`). Um nó inalcançável **com batimento fresco** está vivo em outra partição, e os outros **não assumem** os blocos dele. Quando sobra **um só nó** e todos os outros estão mortos para o bucket, ele exclui os mortos sozinho, mesmo abaixo de `cluster.vote.min-voters` (sem isso o cluster ficaria em `quorum-lost` sem saída). E quando os membros mortos saem da tabela, os sobreviventes buscam no S3 as mensagens que só existiam neles. A partida de um nó que não acha ninguém também consulta o bucket (o sobrevivente único restaura). Tudo em [33-backup-s3.md](33-backup-s3.md); sem o S3, ou com ele fora do ar, vale o que está aqui.

### Risco aceito: partições

A base de votantes é só quem o votante enxerga. Numa **partição de rede** em que os dois lados têm saudáveis suficientes, cada lado pode excluir o outro. O `cluster.vote.min-voters` impede só que um nó **isolado** exclua todos os demais; quem opera muitos nós pode aumentá-lo para uma maioria do cluster. Quando os dois lados se excluíram, cada nó guarda os endereços dos excluídos e, a cada `keepalive.interval × 10`, consulta a tabela deles: se for de **outro cluster** e este lado **perder** (menos membros; no empate, o do menor `nodeId`), o nó se reagrupa como o perdedor da sondagem dos IPs antigos ([seção 10.11](#1011-sondagem-dos-ips-antigos-e-reencontro-dos-grupos)): passa o que tem em memória para o disco, o disco vira a pasta de uma vida e ele entra no outro cluster com ID novo. O que aceitou enquanto esteve separado é restaurado e conferido no cluster unido (D181).

## 4. Freezing e retorno do nó excluído

![Retorno de um nó excluído](../diagrams/img/pt-BR/excluded-node-return.svg)

![Reinício do processo](../diagrams/img/pt-BR/process-restart.svg)

**Freezing.** Um nó excluído por **falha** que **continua o mesmo processo** (mesmo ID) fica impedido de reentrar por `cluster.freezing.duration` (padrão **5 min**), para não entrar e sair em laço. Durante o freezing o pedido de ingresso é **rejeitado** com `Retry-After`; o nó segue tentando no laço normal do bootstrap. Quem executou o commit da exclusão guarda `(ID, instante)` e o repassa aos pares pelo canal (quadro `frozen`), então um membro que estava fora do ar também recusa o `join` do excluído. O **drain** e o **reinício** do processo **não** geram freezing (são voluntários, ou o ID é novo). Nem a exclusão de um nó que ainda **sincronizava** (`syncing` na tabela): ele nunca serviu, então a exclusão só limpa a tabela e ele entra de novo na hora, com o mesmo ID (PRB-111). Quem já o via ativo o congela, e o quadro `frozen` dele chega aos outros.

**Como o nó descobre que foi excluído.** Se três chamadas seguidas do canal a um par voltam `403 cluster.not-member` **e** a tabela do par é mais nova e não o tem, o nó se sabe excluído.

**Recuperação antes de reentrar** (estado `returning`):

1. Consulta **todos os nós que alcança** (`GET /cluster/message-loss`, stream NDJSON) e une as **listas de perdas**: os pares (tópico, ID) que alguma sincronização declarou perdidos.
2. Procura cada ID **no disco** (e na memória, se o processo for o mesmo).
3. Envia as encontradas ao nó responsável pelo bloco (`POST /cluster/messages/recover`). Quem aceita grava direto nos responsáveis, **idempotente pelo ID**, e dá a baixa da perda.
4. Tenta de novo a cada `cluster.bootstrap.retry.interval` até `cluster.recovery.timeout` (padrão 5 min); só então **limpa o estado local** e refaz o ingresso do zero, **como nó novo**.

**Reinício do processo.** Um processo que reinicia nasce como **nó novo (ID novo)**, mas o disco da vida anterior **não é apagado na partida**: é posto de lado numa **pasta com o ID antigo** (`${storage.dir}/_lives/<ID antigo>`, com o manifesto da vida; um disco sem manifesto, de versão anterior, vai para `_previous-life`), o nó entra com disco vazio e, **depois de ativo e em segundo plano**, devolve ao cluster o que esse disco tem das perdas. A recuperação não atrasa o ingresso e **não apaga** a pasta da vida ([07-cluster.md](07-cluster.md), seção 10.4).

## 5. Sincronização de um nó que entra

![Fases da sincronização](../diagrams/img/pt-BR/sync-phases.svg)

O nó novo já consta na tabela e **recebe** o protocolo normal, mas **não pode processar** os eventos até terminar. A sincronização é **escopada aos blocos que ele assumiu**; o resto do cluster segue normal.

1. **Carga de tópicos e tokens** de um membro (`GET /cluster/topics`, `GET /cluster/tokens`, streams NDJSON ordenados por `id`); a origem é o nó de menor carga, ou um sorteado.
2. **Carga de blocos.** Para cada bloco, pede aos nós responsáveis a **lista de IDs** (`GET /cluster/blocks/{id}/ids`), faz a **união** (não a interseção) por *merge* ordenado, divide em **faixas** e as busca (`GET /cluster/blocks/{id}/messages?from=&to=`) **balanceando entre as origens**. O que faltar é buscado em outra origem; a rota por ID único é o último recurso. Um stream cortado é retomado pelo último ID lido.
3. **Banco de eventos** (`${storage.dir}/_sync/sync.db`). Tudo o que chega por registro/commit nesse intervalo é guardado **na ordem de chegada**; o nó confirma o registro **depois de gravar**, então conta para o quórum.
4. **Replay.** Processa o banco **por cima da carga**: lê sempre a linha mais antiga, aplica (idempotente; o evento vence a carga) e apaga, até esvaziar.
5. **Verificação final.** Repete as listagens e descarta o que já não aparece em nenhuma origem (cobre um ack que nunca chegou).
6. **Troca para o modo normal.** Com o banco vazio, passa a processar em tempo real; o `sync.db` é descartado; o nó fica `active` e **pronto**.

**Uma mensagem que não vem.** Antes de declarar perda, o nó tenta: outra origem, a rota de ID único e uma relistagem. Se o ID **sumiu** das listas, foi um ack e o caso é descartado em silêncio. Só o que continua **listado e sem conteúdo** em todas as origens é uma **perda**: gera um log `error` com tópico, ID e bloco, e um registro na tabela `losses`; **não** compromete a saúde do nó.

**Falhas da sincronização.** Disco cheio, `cluster.sync.log.max-bytes` (padrão 1 GiB) estourado ou banco corrompido levam o nó a `failed`. Sem origem para uma carga, o nó espera e tenta de novo até `cluster.sync.timeout` (padrão 60 s); esgotado, cai em `failed`. Se, durante a espera, um membro da tabela que recebeu responder com uma tabela mais nova que já não tem o nó (o ingresso dele foi desfeito, por exemplo pelo reencontro depois de uma partição simétrica), o nó não espera: esquece a tabela e refaz o ingresso do zero.

Enquanto sincroniza, o nó **repassa** as chamadas de cliente a outro nó (seção 6), e a **limpeza** dos blocos que ele deixou de ter só ocorre com o cluster íntegro ([06-anel-e-replicacao.md](06-anel-e-replicacao.md)).

## 6. Repasse de chamadas de cliente

Um nó que ainda não está íntegro (sincronizando, em drain ou em falha) pode receber chamadas de cliente. Em vez de erro, ele **repassa** a chamada:

- **Destino:** na sincronização, um membro com canal ativo, ao acaso; no **drain**, o nó **mais livre** (menor carga pelo sinal de vida, empate sorteado), escolhido **a cada chamada**.
- **Transparente:** método, caminho, consulta, corpo e cabeçalhos seguem como vieram, e a resposta volta como o destino a deu (inclusive `409`, `413`, `429`).
- **Pela porta do cluster** (`/cluster/forward/{caminho}`): assim a API de cliente não precisa aceitar nenhum marcador interno que um cliente pudesse forjar. Aceita só de membros da tabela e de nós que saíram por drain; quem recebe **nunca repassa de novo**.
- **Autenticação:** o `Authorization` vai como veio; **o destino confere** o token.
- **Falha do destino:** antes de enviar o corpo (conexão recusada), tenta outro, até um teto pequeno. **Depois de enviado, não repete**: um `POST` repetido duplicaria a mensagem. Responde `502`/`504`.
- **Rate limit:** contado uma vez, no nó que recebeu, **por IP**.
- **Sem destino:** `503` com `Retry-After`.
- **FIFO:** a publicação numa fila FIFO vai ao **primário do grupo** por uma chamada própria (`POST /cluster/topics/{topic}/fifo/publish`), não pelo repasse genérico.

## 7. Drain: sair sem perder o que está em memória

**Para que serve.** Manutenção, atualização ou realocação de contêiner. Sem drain, uma parada perde o que estava só em memória, o canal cai e o cluster só tira o nó depois das reconexões e da votação.

**Como entra:**

- **Sinal** `SIGTERM` ou `SIGINT` (o que Docker e Kubernetes enviam), com `drain.on-stop` ligado (padrão). Ao terminar, o processo encerra com código 0. Um **segundo sinal** encerra na hora.
- **API** `POST /node/drain`: faz o mesmo **sem encerrar**; o nó fica `drained` até alguém parar o processo ou chamar `DELETE /node/drain`. Vale só para o nó que recebe a chamada: use a **porta de operação** direto, não o balanceador.

**O que o nó faz, em ordem:**

1. **Sai da rotação:** `/health/ready` passa a `503`; continua a receber chamadas de cliente mas **repassa todas** ao nó mais livre; os long pollings em andamento respondem vazios.
2. **Avisa os pares** pelo canal ("em drain"): eles deixam de pedir `take` a ele e de escolhê-lo como origem de carga.
3. **Grava tudo em disco:** o limite de memória efetivo cai a **zero**; toda mensagem nova (publicada ou réplica) vai direto para o disco.
4. **Esvazia a memória:** move para o disco as mensagens em memória **com os metadados** (`deliveryCount`, `invisibleUntil`, `receiptToken`), primeiro os tópicos de menor taxa de leitura.
5. **Com o backup em S3, antes de sair:** manda ao S3 tudo o que está em disco, o `outbox`, o diário e as definições pendentes, dentro de `backup.drain.timeout` ([33-backup-s3.md](33-backup-s3.md)). Com o S3 fora do ar o nó não espera para sempre.
6. **Sai do cluster:** coordena o **desregistro de si mesmo** pelo protocolo de duas fases (`POST /cluster/nodes/unregister` e `commit`), **sem votação**. Rebalanceia, e os novos primários assumem as filas voláteis dele.
7. **Fecha o canal.** Estado `drained`. Se foi por sinal, espera as chamadas repassadas terminarem (dentro de `drain.timeout`) e encerra.

`drain.timeout` (padrão **25 s**) cobre tudo (menos o envio ao S3, que tem o prazo próprio `backup.drain.timeout`, 30 s) e precisa ser **menor** que o prazo de parada do orquestrador (`stop_grace_period` no Compose, `terminationGracePeriodSeconds` no Kubernetes, 30 s por padrão). Estourado, o nó registra o que sobrou em memória e a etapa em que parou e encerra mesmo assim (se por sinal): cai-se no comportamento sem drain. Erro de I/O no passo 4 **não interrompe** o drain.

**Voltar do drain** (`DELETE /node/drain`):

| Quando | Resultado |
|---|---|
| Antes da saída (`draining`) | Cancela: o nó volta a `active` e a gravar em memória. `200` |
| Durante o desregistro | `409`; tente de novo quando for `drained` |
| Depois da saída (`drained`) | O nó **entra como nó novo** (ID novo), refaz o bootstrap, faz antes a **recuperação de perdas**. `202` |

Sair por drain **não** gera freezing. Um drain **pedido pela API** que estoura o `drain.timeout` (memória não esvaziada, ou a saída não decidida a tempo) **volta sozinho a `active`**, com um log de erro e o que sobrou ainda em memória: o nó não fica fora da rotação sem progresso esperando um `DELETE` (D75). Uma saída que um par **recusa** deixa o nó em `draining`, com o erro no log, para o operador cancelar (`DELETE /node/drain`) ou pedir de novo. O drain por sinal encerra o processo mesmo assim.

Em `draining` e `drained` o nó recusa também o ack e o `PUT visibility` quando não há outro nó para repassar (`503 cluster.node-draining`). Não há como atendê-los: o nó que saiu já não está na própria tabela, e os recibos que ele deu não sobrevivem ao fim do drain. Quando o nó volta (reinício ou `DELETE /node/drain`), a restauração da vida devolve a mensagem pronta, com um `receiptToken` novo, e ela é entregue de novo (PRB-005).

## 8. Tamanho do cluster e o perfil de um nó

| Ambiente | Nós mínimos | Por quê |
|---|---|---|
| Teste e desenvolvimento | **1** (o perfil de um nó: `replication.factor=1`) | Rodar localmente sem o peso do cluster |
| Produção | **3** | Permite votação com um nó fora do ar (2 votantes saudáveis) e evita decisão por um único nó |

No **perfil de um nó** (`replication.factor=1`, sem `cluster.entry-address`) o nó é um cluster de um só: parte sozinho, é o primário de todos os blocos e o quórum vale 1, mas o caminho é o de produção (cluster vazio, porta do cluster, registro e commit). O que o perfil relaxa (`cluster.tls.enabled=false`, `auth.dev-token`) só vale com fator 1 ([22-configuracao.md](22-configuracao.md)); o log lista o que está relaxado na partida e o `/health` mostra a condição `reduced-profile`. **Não é para produção:** perder o nó ou o disco é perder as mensagens.

**Reinício.** Todo reinício é de nó novo: o disco antigo é posto de lado em `_lives/<ID antigo>` e o nó o restaura para si, como mensagens novas, prontas, com o mesmo `deliveryCount` e um `receiptToken` novo (seção 10). Não existe mais o modo `development` nem `development.resume-on-start`: para começar limpo, apague o volume ou o diretório.

## 9. As condições do cluster

`GET /health/cluster` devolve uma **lista** de condições (não um estado único), derivada dos sinais que cada nó colhe:

| Condição | Severidade | Significa |
|---|---|---|
| `write-quorum-at-risk` | crítica | Algum bloco não consegue formar o quórum de escrita |
| `quorum-lost` | crítica | Há menos nós saudáveis que `cluster.vote.min-voters`: nenhuma exclusão se efetiva |
| `membership-divergent` | crítica | Nós com versões diferentes da tabela de membros |
| `member-unreachable` | aviso | Um membro está inalcançável |
| `node-frozen` | aviso | Há nós em freezing |
| `syncing` | aviso | Há nó(s) sincronizando |
| `under-replicated` | aviso | Algum bloco está abaixo do fator de replicação pleno |
| `storage-pressure` | aviso | Espaço livre em disco abaixo de `stats.disk.free-min` (sem valor, nunca dispara) |
| `upgrade-stalled` | aviso | A retirada de versões anteriores parou num nó que não terminou o drain (D165) |
| `members-missing` | aviso | A sondagem dos IPs antigos terminou e faltam nós da tabela da vida anterior (seção 10.11) |
| `reduced-profile` | aviso | O nó roda o perfil de um nó com algo relaxado: fator 1, TLS desligado ou `auth.dev-token`. Informativa |
| `previous-life-pending` | aviso | A restauração das vidas anteriores não terminou: as filas FIFO recebem e não entregam (seção 10.8) |

O que fazer em cada uma está em [23-operacao.md](23-operacao.md).

## 10. Retomada após uma queda total

Quando **todos** os nós caem e voltam, o cluster retoma do disco: as definições, as mensagens que estavam em disco e a ordem das filas FIFO. O que estava **só em memória** em todos os nós se perde ([11-durabilidade.md](11-durabilidade.md)). Quando só **alguns** nós caem nada disso é usado: as réplicas têm a mensagem e o nó novo sincroniza (seções 4 e 5).

**Ideia central: disponibilidade primeiro, verdade depois.** O cluster sobe e atende as mensagens **novas** de imediato. As **antigas** ficam em quarentena no disco e só voltam a ser entregues depois que o novo primário do bloco confere que não estão mortas.

Uma **vida** é a execução de um processo, com o ID que ele teve. O disco de uma vida anterior vira uma pasta (`_lives/<ID antigo>`) e é restaurado pelas regras abaixo.

### 10.1 Por que o ID continua novo, e o que persiste

Todo processo nasce com ID novo. É uma defesa: um nó que ficou fora do ar e dessincronizou não pode trazer de volta um dado já excluído ou desatualizado. Em vez de reaproveitar o ID, o nó restaura a vida anterior pelo caminho comum, conferindo cada mensagem. O preço é que todo reinício ressincroniza os blocos do nó (o ID novo muda a posição no anel).

| Dado | Persiste entre vidas? | Onde |
|---|---|---|
| Tópicos e tokens, com versão e lápide | **Sim**; lidos na partida só quando o nó parte sozinho (10.2) | `definition_versions` no `_node.db` ([08-armazenamento.md](08-armazenamento.md)) |
| Mensagens | **Sim**, na pasta da vida em que foram gravadas, em quarentena | `_lives/<ID antigo>` |
| Log de mensagens excluídas | **Sim** | tabela `excluded` do banco de cada tópico (10.3) |
| Tabela de membros da vida, `last_seen`, marca d'água | **Sim** | `manifest.json` na pasta da vida (10.4) |

### 10.2 Definições

- Cada definição tem **versão** e uma dona no anel, com desempate por impressão digital. Na junção de dois estados vence a **maior versão** por definição, e a lápide de versão maior vence a definição. O `topicId` vai na lápide, então a remoção de um tópico não apaga o que foi recriado com o mesmo nome.
- O nó **lê** as definições do disco só quando **parte sozinho** (10.5). Se entra num cluster que já está de pé, guarda o que o disco tinha, apaga-o, recebe as definições do cluster e então as **oferece**: a maior versão de cada uma vence, lápide incluída, e um disco mais velho que o cluster não impõe nada. O que vence vai a **todo membro da tabela** com um `definition-apply`, como uma mudança decidida por um dono, além do quadro do canal (que só alcança os peers que o nó conhece naquele instante): um nó que se registrou milissegundos depois e ainda sincroniza a grava com os eventos e a aplica no fim. Quando a espera das respostas termina, a tabela é lida de novo e os membros que entraram nesse meio-tempo também a recebem: a sincronização deles pode ter lido as definições de um membro que ainda a aplicava.
- A lápide expira em 1 hora. Uma definição que o cluster apagou há mais tempo e que ainda está viva num disco que entra volta ao cluster (PRB-064).

### 10.3 O log de mensagens excluídas

- Todo nó que guarda uma cópia de um bloco, primário ou não, registra o `id` de cada mensagem excluída dali (ack, `prune`, envio à dead-letter) na tabela `excluded` do banco do tópico, **na mesma transação** que apaga a mensagem. A expiração por `ttl` não entra: uma cópia que volta expira de novo pela mesma regra. O ack não ganha `fsync` extra (`storage.db.synchronous` segue `NORMAL`). O registro de uma mensagem que estava **só na memória** (não há linha para apagar) entra numa fila e é escrito junto com os outros do tópico em **uma transação**: por uma thread própria quando 8 192 registros esperam (ela leva todos os que esperam, então sob carga as transações crescem; [D190](30-decisoes.md), [D191](30-decisoes.md)), a cada passada da varredura (1 s no máximo), antes de qualquer leitura do log (a sincronização, a votação) e quando o nó para ([D188](30-decisoes.md)). O ack nunca espera essa transação; só se 65 536 registros se acumularem (a thread ficou para trás ou as escritas dela falham) o próprio ack os escreve. Uma queda perde no máximo o último segundo dos registros de mensagens que estavam só na memória, que os outros donos do bloco também registraram.
- O log tem limite de tamanho e de idade: `storage.excluded.max-size` (100 MB, somando os tópicos) e `storage.excluded.max-age` (24 h), os dois maiores que zero, aplicados a cada 30 s com o registro mais antigo saindo primeiro. A limpeza mede o log pelas conexões de leitura de cada tópico, numa passada pelo índice por instante, e apaga em pedaços de 4 096 linhas que passam pela fila de escrita do tópico, cada um na sua vez entre as publicações, com uma pausa de 100 ms depois de cada um e ao lado da varredura, não dentro dela: sob carga o log fica no limite e todos os donos de um bloco limpam centenas de milhares de linhas ao mesmo tempo ([PRB-090](30-decisoes.md)).
- Cada nó guarda a **data de início da gravação contínua** (`state.excluded_since`, no `_node.db`): o instante a partir do qual o log garante ter as exclusões. Começa com o log e só avança quando um registro é descartado pelo limite. Um nó novo copia o log de cada origem junto com cada bloco (`GET /cluster/blocks/{id}/excluded`) e **herda** a data mais recente das origens.
- A **data de corte do cluster** é a mais **recente** dessas datas entre os membros ativos (o elo mais fraco): toda exclusão posterior a ela está registrada em todos os donos que a registraram. Fica visível em `summary.excludedCutoff` do `GET /health/cluster` (cada nó informa a sua em `excludedSince` no `NodeStatus`). Um nó que apaga cedo por causa do tamanho encurta a janela do cluster inteiro: dimensione o limite para isso.
- Os logs de vidas passadas são incorporados ao atual, e a data de início só recua se o intervalo da vida e o das fontes se encontram, sem buraco. As linhas de **todas** as vidas entram quando o nó fica ativo, antes de ele dizer aos outros que está pronto (`logsReady`, 10.7), e as das vidas restauráveis (com a data de início) antes de a primeira mensagem de qualquer uma delas ser enviada: uma vida mais nova pode ter registrado o ack de uma mensagem que uma vida mais antiga ainda guarda.
- Uma vida só é restaurável se o `last_seen` dela é posterior à data de corte mais a folga `cluster.restore.clock-slack` (5 s). Sem data de corte, ou fora da janela, a vida segue o caminho comum: identidade nova, só as perdas que os pares listam. Se o desvio real dos relógios for maior que a folga o risco é aceito: a consequência é a reentrega residual (10.10).
- O S3 é só **prova de morte**, nunca de vida: o diário tem defasagem de até `backup.meta.interval`, então ele não alarga a janela ([33-backup-s3.md](33-backup-s3.md)).

### 10.4 Uma pasta por vida

- O disco da vida anterior vira **sempre** uma pasta `_lives/<ID antigo>`, tenha o nó achado o cluster ou não, e várias vidas convivem (um segundo reinício não apaga a primeira). Um disco **sem manifesto** (versão anterior do programa) não é migrado: segue o caminho de antes (`_previous-life`, só as perdas listadas, pasta apagada).
- O **manifesto** (`manifest.json`) leva o ID, os membros ativos com IPs e porta, a versão da tabela, o `last_seen`, a marca d'água do maior `id` e o início do log de excluídos. É gravado por substituição atômica quando o nó fica ativo, a cada mudança da tabela, a cada 10 s e na parada limpa. Uma pasta sem manifesto legível não é vida restaurável.
- A recuperação das perdas **não** apaga a pasta da vida: só o fim da restauração (10.8) a apaga, e só se tudo o que ela guarda foi confirmado.
- Não há teto de espaço próprio para as pastas: se o disco encher vale o comportamento de sempre (o nó entra em `failed`).

### 10.5 A partida

| # | Passo | Como é |
|---|---|---|
| 1 | Identidade | ID novo a cada processo; o antigo vira o nome da pasta da vida |
| 2 | `_node.db` | Abre e lê as definições para a memória, mas só as usa se o nó parte sozinho |
| 3 | Mensagens em disco | O disco vira a pasta da vida (10.4); nada é apagado antes do fim da restauração |
| 4 | `_backup.db` | Zerado em toda partida |
| 5 | Descoberta | Listagem no `cluster.entry-address`. Um nó **com vida anterior** tenta também os IPs da tabela do manifesto: quem responde com uma tabela é o cluster em que ele entra; quem responde `cluster.node-syncing` está vivo e também procura |
| 6 | Partir sozinho | Passado `cluster.restore.cold-start.wait` (15 s), parte sozinho o nó cujo **ID antigo** é o menor entre os vivos e ele mesmo. Assume o disco: carrega tópicos, tokens, versões e lápides, continua o log de excluídos (a data de início volta à do manifesto) e começa a restauração. Sem vida anterior só `cluster.first-node` parte sozinho (com S3, a decisão do bucket continua valendo) |
| 7 | Join e sincronização | Os outros nós seguem tentando e entram no que partiu, pelo join normal, como nós novos e limpos (10.2 para as definições deles) |
| 8 | Restauração | Em segundo plano, cada nó envia as vidas que guarda ao novo primário de cada bloco (10.6) |
| 9 | Filas | As filas **comuns** recebem e entregam já com as definições distribuídas; a **FIFO** só recebe até o fim da restauração (10.9) |
| 10 | Fim | Votação dos nós presentes, status **restaurado do disco** e pastas apagadas (10.8) |
| 11 | Em segundo plano | A sondagem dos IPs antigos (10.11) e a gravação do `last_seen` |

**Janela de risco aceita.** Um nó atrasado que sobe sozinho serve com as definições que tem, e um token revogado enquanto ele estava fora seria aceito. A janela termina assim que algum nó responde (a versão maior vence) e é limitada pela expiração dos tokens.

### 10.6 Restauração das mensagens

- Cada nó lê as pastas `_lives/<ID>` cujo `last_seen` está dentro da janela (10.3), tópico a tópico, e **envia** as mensagens ao primário do bloco no anel atual, **com o ID original** (`POST /cluster/topics/{topic}/messages/restore`, NDJSON). O nó que envia não decide nada.
- O primário confere cada mensagem e a **descarta** se: o tópico foi excluído ou recriado com outro `topicId` (gravado em `topic_meta`); o `id` consta no seu log local; consta no log de **qualquer** nó presente (`POST …/messages/dead`, em lote por bloco, a **todos**, não só aos donos, porque os logs ficam nos nós e não no anel); ou o diário do S3 registra a remoção. S3 inacessível é evidência ausente: decide com as outras fontes e avisa. Cada dono lê o próprio log de novo **sob a mesma trava do tópico em que grava** (`Messages::apply_recovered`, resposta `Dead`): duas vidas guardam cópias da mesma mensagem, e a cópia de uma pode ser ativada, entregue e confirmada enquanto o lote da outra está entre a conferência e a gravação.
- O resto é **ativado**: replicado aos donos atuais com o quórum, **em disco**, e fica disponível. Uma mensagem que está só na vida, dentro da janela e sem registro de exclusão, é ativada: era uma mensagem confirmada ou uma publicação que não alcançou o quórum, e entregá-la é aceitável em *at-least-once*. Se o primário já a tem (`Existing`), pula; o maior `deliveryCount` entre as cópias fica nos donos.
- As **linhas curtas** da FIFO (o ack de uma mensagem confirmada, sem corpo) vão junto: não são conferidas contra os mortos (uma mensagem confirmada está morta por definição) e o primário as grava nos donos só para a deduplicação; a que já passou do `deleteAt` é descartada.
- Invisibilidade e recibo são zerados (a mensagem volta pronta, com um `receiptToken` novo). Exclusão é um estado absorvente: se qualquer cópia diz morta, vale a morta.
- O primário só confirma depois de gravar em disco e replicar com o quórum. Só então o nó de origem marca a mensagem como **enviada**, apagando a linha da pasta da vida; o que não foi confirmado é reenviado até `cluster.recovery.timeout`. Assim uma segunda queda não perde uma mensagem que estava salva.
- Com o backup em S3 a passada tem um **último passo**, a varredura do bucket ([33-backup-s3.md](33-backup-s3.md)); o "terminei" do nó (10.8) a inclui.

### 10.7 Nós que não voltam

- A restauração das mensagens só **começa** quando todos os **nós esperados** (os membros ativos da maior tabela entre os manifestos anunciados) anunciaram as vidas deles com os logs delas já incorporados ao próprio (`logsReady` em `GET /cluster/restore`; um nó de uma versão anterior não informa e conta como pronto), ou passado `G` (`cluster.restore.grace`, 5 min). Assim a consulta dos mortos (10.6) de qualquer primário já encontra o que as vidas de todos os nós esperados registraram. Isso não atrasa as definições nem as filas comuns. Espera-se por **todos**, e não por uma maioria, porque o voto de exclusão usa os nós saudáveis como base e um par saudável pode excluir a maioria da tabela.
- Passado `G`, no modo padrão ela **segue com um aviso** e usa os nós presentes. No **modo estrito** (`cluster.restore.strict`) fica retida até alguém forçar.
- **Forçar** é `POST /cluster/restore/force` (token root na API de clientes, sem token na porta de operações): muda o status, libera o que está retido, e é espalhado a todos os nós. O risco é declarado: podem reaparecer mensagens já consumidas (10.10). É o que libera a restauração quando um nó de um cluster que ficou travado por perda de dois nós não volta ([23-operacao.md](23-operacao.md)).
- A condição `previous-life-pending` do `/health/cluster` fica visível enquanto a restauração não terminou, e `GET /cluster/restore` diz quais nós antigos ainda são esperados.

### 10.8 Fim da restauração

- Cada nó tem um status: `unknown`, `restoring` ou `restored` (`GET /cluster/restore`). O nó que entra pergunta aos outros: se algum está `restoring`, entra na restauração; senão restaura as próprias vidas sem votação.
- Em `restoring` os nós se consultam a cada 500 ms (manifestos, `finished`, `forced`). Cada nó anuncia `finished` quando tudo o que enviou foi confirmado. O **coordenador** (o nó de menor ID entre os ativos) chama `POST /cluster/restore/decided` em todos quando **todos** os membros ativos terminaram. A decisão exige todos os presentes, porque cada um tem disco a enviar.
- Quem decide libera a FIFO (10.9), marca o cluster **restaurado do disco** (um nome que não se confunde com a restauração do S3) e apaga as pastas das vidas, se tudo foi confirmado.
- Se a votação não fecha (no modo estrito, enquanto falta um nó esperado), a FIFO segue sem entrega e `previous-life-pending` fica visível até a operação de forçar.
- Um nó que volta **depois** da liberação entra como nó novo e limpo, e as vidas dele seguem o caminho de 10.6. As mensagens FIFO dele são ativadas em ordem de `id`, e a ordem delas em relação às mais novas do grupo, já entregues, não é garantida. É a exceção.

### 10.9 Filas FIFO durante a restauração

- A FIFO **recebe e não entrega** até o status mudar para restaurado do disco, porque só então tudo o que estava em disco está no seu primário. O `take` não entrega nada.
- As publicações novas ficam numa **lista provisória** no primário do grupo, sem posição efetiva na fila, e nenhuma deduplicação acontece: todas são aceitas. O gerador de IDs fica acima da **marca d'água** (o maior `id` das vidas anteriores, anunciada entre os nós), então os IDs novos são sempre maiores que os antigos e nenhum `id` já devolvido ao produtor muda depois.
- As mensagens restauradas chegam ao primário do grupo por 10.6 e também ficam sem entrega.
- Na liberação, o primário deduplica a lista provisória contra as chaves restauradas e dentro dela, em ordem de `id`, descarta as duplicatas por um ack sem recibo (`discard`) e só então libera a entrega. O produtor de uma mensagem depois descartada como duplicata recebeu `duplicate=false`: é a exceção.
- Limites (PRB-063): a deduplicação vale na janela `fifo.dedup.window`, e a lista provisória está na memória do primário do grupo.

### 10.10 Garantias e limites

- A restauração mantém o *at-least-once*: as mensagens que estavam em disco voltam, e as já consumidas **não** voltam, salvo em dois casos: (a) um nó que tem registros de exclusão não está presente (passado `G`, ou só voltaram nós que se confirmam entre si); (b) uma queda do sistema fez o log perder as últimas entradas. É a **reentrega residual**, e o consumidor precisa ser idempotente, como já se exige na restauração do S3.
- Com **todos os nós esperados presentes** a reentrega por (a) não acontece. É a propriedade que os testes provam ([25-testes.md](25-testes.md)).
- O que estava só em memória em todos os nós se perde.
- Enquanto há um nó de versão anterior no cluster ele não grava o log de excluídos; pela regra da data de corte (10.3), nenhuma vida é restaurável até ele sair ([23-operacao.md](23-operacao.md)).

### 10.11 Sondagem dos IPs antigos e reencontro dos grupos

Dois grupos de nós que subiram sem se alcançar assumem, cada um, o disco que tem. Para se encontrarem:

- Todo nó lê a tabela da vida anterior (o manifesto) ao começar e, **enquanto o cluster tem menos membros ativos que ela**, tenta a cada `cluster.restore.probe.interval` (10 s), até `cluster.restore.probe.timeout` (2 h), os IPs dela que faltam.
- A sondagem termina quando a tabela completa. Se o tempo acaba com nós faltando, o log avisa e a condição `members-missing` fica visível enquanto a tabela estiver incompleta; o nó que falta entra depois pelo join normal.
- Quando um grupo alcança outro, vale o desempate do reencontro de partições: **perde o lado com menos membros** e, no empate, o de menor `nodeId`. O perdedor **não apaga nada**: grava o manifesto, move o disco para `_lives/<ID>`, guarda as definições para oferecê-las ao vencedor, troca o ID e refaz o join. O que ele aceitou enquanto esteve separado vive na pasta da vida e é restaurado e conferido contra os mortos (10.6).
- Limites (PRB-066): passado o tempo, dois grupos que se encontrem depois não se juntam sozinhos; a completude é por contagem, então um cluster reduzido de propósito mostra `members-missing` até o tempo acabar; o perdedor fica fora de serviço durante o reencontro.

## Limites conhecidos

- **Voto de um candidato em falha (D99):** com `reason: node-failed`, o votante responde `yes` se o canal dele recebeu o `node-state failed` do candidato; senão confere se o alcança.
- **`quorumAvailable` (D102):** é do ponto de vista de cada nó (ele e os pares com o canal conectado, contra `min(cluster.vote.min-voters, membros)`).
- **Constantes fixas (D109, D120):** o aviso expira na fila de saída em 10 s; 3 respostas `not-member` seguidas levam o nó a conferir se foi excluído; a chamada do canal tem prazo de `2 × cluster.channel.keepalive.interval` (mínimo 500 ms); o transporte HTTP abre a conexão em 5 s, espera o handshake TLS por 10 s, para a porta do cluster em 10 s, guarda a conexão ociosa por 60 s, avisa da expiração do certificado de hora em hora e segue até 4 certificados intermediários. Não são parâmetros.
- **Duas metades de um cluster de 4 nós (D182):** com `cluster.vote.min-voters` no padrão (2), cada metade de uma partição 2 + 2 pode excluir a outra; as duas aceitam escritas e o perdedor se reagrupa no reencontro (D181). Quem prefere consistência a disponibilidade põe ali a maioria da tabela (nenhuma metade escreve numa partição 2 + 2).
- **Drain sem outro nó (D75.1):** o nó recusa o ack e o `PUT visibility`; a mensagem volta pronta, com um recibo novo, quando o nó volta (acima).
- **IP de saída:** o cluster reconhece quem chama pelo IP de origem da conexão. Com `cluster.outgoing.bind-advertised` (padrão `true`), as chamadas saem do primeiro IP anunciado (`cluster.advertise-addresses` ou o descoberto) quando ele é desta máquina; um IP anunciado que não é local (atrás de NAT), ou a chave em `false`, deixa a escolha ao sistema, e o par pode responder `403 cluster.not-member` se a saída for por outro IP.
- **Tabela divergente:** um participante que perdeu uma mudança de membros e fez o commit da seguinte sobre a tabela antiga percebe a divergência quando chega o quadro `membership` de uma mudança que ele nunca aplicou, e toma a tabela de versão mais alta dos membros (D244).

As tarefas abertas do cluster estão no [roadmap](32-roadmap.md#cluster-e-entrega).

## Fontes e provas

- `cluster/members` (registro em duas fases e tabela), `cluster/service` (bootstrap, ingresso, repasse), `cluster/channel` (canal e fila de saída), `cluster/vote` (votação), `cluster/health` (condições), `cluster/sync` (fases), `cluster/recovery` (perdas), `cluster/drain`, `cluster/state`, `http/forward`.
- Casos de uso: UC-ING, UC-FAL, UC-FRZ, UC-CNC, UC-SIN, UC-STR, UC-RTN, UC-FWD, UC-DRN, UC-DEV; veja [26a](26a-casos-de-uso-implementados.md). Testes: `tests/cluster.rs`, `failures.rs`, `freezing.rs`, `sync.rs`, `recovery.rs`, `drain_cluster.rs`.
- Histórico: `04-cluster.md`, `05-particionamento-replicacao.md` (7.3).
