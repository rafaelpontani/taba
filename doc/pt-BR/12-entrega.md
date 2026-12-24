---
título: Entrega de mensagens
resumo: Como o Taba entrega, confirma e reentrega mensagens — invisibilidade, lista de prontos, dono da entrega, long polling, canal entre nós, ack, limite de entregas, dead-letter e entrega justa entre grupos.
tipo: explicação
status: estável
verificado-em: 2026-12-02 @ f13faa3
fontes: [crates/taba-node/src/engine/messages, crates/taba-node/src/engine/messages/index, crates/taba-node/src/cluster/replication/messages_api.rs, crates/taba-node/src/cluster/replication/signals.rs, crates/taba-node/src/cluster/channel, crates/taba-node/src/http/messages]
---

# Entrega de mensagens

> Leia antes: [06-anel-e-replicacao.md](06-anel-e-replicacao.md) e [10-publicacao.md](10-publicacao.md).

## O modelo: invisibilidade temporária

Como o *visibility timeout* do Amazon SQS: ao **entregar** uma mensagem, o Taba a torna **invisível** por um tempo. Se o consumidor a **confirma** (ack) nesse prazo, ela é removida; se não, o prazo vence e ela **volta a ficar disponível**. A semântica é **pelo menos uma vez** ([11-durabilidade.md](11-durabilidade.md)).

Do ponto de vista do **dono da entrega**, uma mensagem está sempre em um destes estados:

| Estado | Como se reconhece | O que a controla |
|---|---|---|
| **Pronta** | `invisibleUntil` ausente ou no passado | Lista de prontos |
| **Invisível** | `invisibleUntil` no futuro | Lista de invisíveis (ordenada por prazo) |
| **Removida** | Ack confirmado | Nada: mensagem e metadados apagados |

![Estados de uma mensagem no dono da entrega](../diagrams/img/pt-BR/message-states.svg)

## Metadados da mensagem entregue

| Campo | Significado |
|---|---|
| `deliveryCount` | Quantas vezes foi entregue (sobe a cada **entrega**; não muda na alteração da invisibilidade) |
| `invisibleUntil` | **Instante absoluto**, calculado pelo relógio do **dono** (`agora + visibilityTimeout`). As réplicas guardam o valor pronto e nunca recalculam |
| `receiptToken` | Token opaco gerado **a cada entrega**; exigido no ack e na alteração. Como o `ReceiptHandle` do SQS |

**Uso do `receiptToken`:** se o prazo venceu e a mensagem foi **reentregue a outro**, o token do primeiro consumidor ficou **obsoleto**: o ack dele responde `409 message.stale-receipt` e nada muda. Se o prazo venceu mas ela **ainda não foi reentregue**, o token continua válido e o ack vale. A alteração da invisibilidade mantém o mesmo token.

Os metadados ficam junto da mensagem, em memória ou no banco do tópico ([08-armazenamento.md](08-armazenamento.md)).

## Consumir (`GET`)

```bash
curl -s "localhost:8080/topics/pedidos/messages?visibilityTimeout=120&maxMessages=10&waitTime=20"
```

| Parâmetro | Padrão | Faixa | Efeito |
|---|---|---|---|
| `visibilityTimeout` | **120** s (`delivery.visibility-timeout.default`) | até `delivery.visibility-timeout.max` | Quanto a mensagem fica invisível |
| `maxMessages` | **10** (`delivery.max-messages.default`) | até `delivery.max-messages.max` | Máximo de mensagens na resposta |
| `waitTime` | **0** | 0 a **20** s | Long polling: espera mensagens em vez de responder vazio |
| `autoCreate`, `volatile`, `fifo`, `idleTimeout`, `tag.*` | — | — | Criação da fila pelo `GET` ([09-topicos.md](09-topicos.md)) |

A resposta traz **de 1 a `maxMessages`** mensagens: devolve o que está pronto, sem esperar completar a quantidade (com `waitTime > 0`, espera só a **primeira**). Se não há nada, `{"messages":[]}`.

### O que acontece por dentro

![Consumo: entrega e ack](../diagrams/img/pt-BR/consumption.svg)

1. O nó que atende escolhe IDs da **lista de prontos** do tópico, que só contém mensagens de que ele é o **dono da entrega**.
2. **Fila comum (D199):** o dono as marca invisíveis até `agora + visibilityTimeout`, com `deliveryCount + 1` e um novo `receiptToken`, **sozinho** e num passo só para o `GET` inteiro, e as devolve. Só então, em segundo plano, ele conta aos outros nós de cada bloco o que entregou (um grupo por nó, que cada nó aplica na hora, sem registro nem commit). Um nó que não recebe o aviso (está fora do ar, a chamada falhou) fica com a entrega de antes.
3. **Fila FIFO:** a entrega continua passando pelas duas fases. **Fase 1:** registra em todos os nós responsáveis que a mensagem fica invisível, com o novo contador e o novo token. **Fase 2:** quando o **quórum** confirma (**primário e secundário sempre inclusos**), decide o commit, e só então a mensagem é devolvida ao cliente.
4. **Falha antes do quórum (FIFO):** repete e, esgotado, **rollback** do pendente; o `GET` **segue imediatamente para o próximo ID** (o rollback termina em outra tarefa), até `delivery.get.max-attempts` falhas (padrão 3). Ao fim responde com o que capturou; se **nada** foi capturado e houve falhas, responde **`503` com `Retry-After`**, nunca vazio (o cliente leria como fila sem mensagens).

Nos dois tipos de fila só o dono entrega, então dois nós nunca entregam a mesma mensagem em paralelo enquanto o dono está vivo. O que a D199 cede está na **troca de dono**: se o dono cai antes de uma cópia saber de uma entrega, o novo dono vê a mensagem como ela era antes e pode entregá-la de novo **antes do prazo** que o primeiro consumidor recebeu. Nada se perde e a entrega continua pelo menos uma vez ([11-durabilidade.md](11-durabilidade.md)); a janela é o tempo que o aviso leva para chegar às cópias (milissegundos), mais o tempo em que uma cópia ficou inalcançável. Em troca, o `GET` da fila comum não espera outro nó, e uma entrega custa um passo no dono em vez de uma operação de duas fases em cada nó responsável.

## Dono da entrega

Cada mensagem tem **um único dono**: o **primário do bloco** dela ([06-anel-e-replicacao.md](06-anel-e-replicacao.md)). Se todas as réplicas entregassem, disputariam o commit de invisibilidade da mesma mensagem.

- O tópico **não pertence a nenhum nó**: as mensagens estão espalhadas por todo o anel, e o tópico completo é a **união das listas de prontos** dos nós.
- **Na FIFO, a partição por dono não é o que garante a correção.** O registro de invisibilidade continua **exclusivo**: um nó recusa o pedido se já há outro pendente ou se a mensagem já está invisível, e o `GET` tenta outro ID. Mesmo com tabelas de membros divergentes por instantes, **nenhuma mensagem é entregue em duplicidade**. Na fila comum o dono decide sozinho (D199): com tabelas de membros divergentes por instantes, dois nós que se acham donos podem entregar a mensagem uma vez cada um, o que a entrega pelo menos uma vez admite.
- **Novo primário ainda sincronizando:** as mensagens dos blocos dele **não são entregues por ninguém** até ele ficar pronto (o primário antigo as tira da lista no commit do registro). Dura só o tempo da sincronização.
- **Dono fora do ar** e ainda na tabela: as mensagens dele ficam sem entrega até a exclusão. Os demais nós do bloco são cópias de segurança e **não** assumem a entrega.
- **Ordem:** **nenhuma garantia** de ordem (nem por tópico, nem por `groupId` em filas comuns); a reentrega por invisibilidade também embaralha. Quem precisa de ordem usa uma **fila FIFO** ou ordena no consumo pelo `id` (GUID v7).

## Lista de prontos

Por tópico e por nó, a **lista de IDs prontos** de que o nó é dono.

- **Ordem: efeito sanfona.** Ordenada pelo GUID v7, a entrega consome **as duas pontas intercaladas** (mais antiga, mais nova, segunda mais antiga…), para as duas pontas estarem sempre disponíveis.
- **Na entrega justa** (grupos), a ordem é por **faixa** do grupo e, dentro da faixa, a sanfona (ver abaixo). **Na FIFO**, a lista tem **uma entrada por grupo livre** ([09-topicos.md](09-topicos.md)).
- O `GET` só **consulta o índice**: não varre memória e disco a cada chamada.
- **Quando falta lugar na memória**, quem sai primeiro é o que está em processamento e, depois, o **meio** da lista de prontos (o último que a sanfona alcançaria); as pontas ficam, por serem as próximas a entregar.
- O índice é **derivado** dos metadados: refeito quando o tópico é aberto (reinício ou novo dono).

> **Como o código é.** O índice (`engine/messages/index`) guarda os **contadores exatos** (prontas, em processamento, por grupo) e duas listas **limitadas**. A **lista de prontas** é uma janela de `delivery.ready-list.size` IDs, reposta por dois cursores (do mais antigo para a frente e do mais novo para trás, por GUID v7, alternando as pontas) só quando abre lugar (o motor lê os metadados quando um quarto da janela abriu, ou quando a ponta mais antiga ficou sem ID, para não ler a cada entrega; quando a ponta mais antiga fica sem ID, a janela antes cede a borda da ponta mais nova até ficar com um quarto livre, e esse reabastecimento lê só a ponta mais antiga, para que as publicações que tomam cada vaga aberta não a façam reabastecer um ID por entrega, D194); a mensagem que volta à lista entra pela posição do GUID v7 e, com a janela cheia, o ID do meio sai (a borda do lado por onde o novo ID entra: uma mensagem publicada agora toma o lugar da ponta nova, e a ponta velha, a próxima a ser entregue, fica inteira, D194) e é reencontrado pelo cursor. A **lista de invisíveis** guarda até `delivery.invisible-list.size` pares (ID, prazo) por prazo; o que não cabe vai para a tabela `expiry` do banco do tópico, e a lista é recarregada dela abaixo de `delivery.invisible.reload-threshold`. O índice **não guarda uma entrada por mensagem**: só a de quem está na janela ou na lista de invisíveis (na fila FIFO e no grupo de transbordo, todas). Das demais ele só tem a contagem. Antes de agir sobre uma delas (ack, remoção, novo prazo, `ttl`), o motor lê o grupo, a idade e as entregas dos metadados (a memória do tópico ou o banco) e os entrega ao índice; a reposição da janela e a escolha do fim de um grupo também leem os metadados, em páginas (o fim de um grupo, pelo índice do grupo no banco, em ordem de `id`). O índice continua sem I/O: o que ele não tem, o motor traz. Assim a memória do índice na fila justa é a janela, a lista e os contadores por grupo, e não cresce com o backlog.

## Alterar a invisibilidade

```bash
curl -s -X PUT "localhost:8080/topics/pedidos/messages/<id>/visibility?receiptToken=<token>" \
  -H 'Content-Type: application/json' -d '{"visibilityTimeout": 300}'
# 200 {"id":"…","invisibleUntil":"2026-10-13T17:10:13.601Z"}
```

- Usa um **registro + commit por quórum** (primário incluso), **sem** incrementar `deliveryCount` e sem mexer na lista de prontos.
- O valor é o **novo tempo a partir de agora** (`agora + visibilityTimeout`), **não** um acréscimo; respeita `delivery.visibility-timeout.max`.
- **`0` libera a mensagem na hora**: o dono a recoloca na lista de prontos como num vencimento. Se `deliveryCount ≥ maxDeliveries`, ela vai para a dead-letter.
- `409 message.stale-receipt` se o token está obsoleto.

## Publicação com atraso

`POST /topics/{topic}/messages?delaySeconds=N` (ou `delaySeconds` num item do lote) publica uma mensagem que **nasce invisível**: `invisibleUntil` é o instante da publicação mais `N` segundos, como se uma entrega o tivesse definido, mas **sem entrega** (D200).

- **O prazo é um instante absoluto.** O nó que coordena a publicação o calcula e todo nó responsável guarda o mesmo valor; o dono o compara com o próprio relógio, como em qualquer outra invisibilidade ([Vencimento da invisibilidade](#vencimento-da-invisibilidade)).
- **Quando passa**, a mensagem é liberada como uma invisibilidade vencida: entra na lista de prontos e um consumidor em long polling é atendido como de costume. A primeira entrega faz o `deliveryCount` valer 1.
- **Sem `receiptToken` antes disso.** Um ack ou uma troca de invisibilidade numa mensagem ainda não entregue responde `409 message.stale-receipt`.
- **O `ttl` conta da publicação**, então um atraso maior que o `ttl` faz a mensagem expirar sem nunca ser entregue (e sem ir para a dead-letter).
- **Faixa:** 0 (sem atraso) a `delivery.visibility-timeout.max` (sem teto por padrão). **Não numa fila FIFO** (`400 validation.not-applicable`): uma mensagem esperando na cabeça seguraria o grupo inteiro. Num distribuidor o atraso vale para todas as cópias, e a cópia para uma fila FIFO falha sozinha.
- **Reinício e troca de dono.** Nada de especial: o novo dono lê `invisibleUntil` dos metadados, e uma mensagem com prazo no futuro entra como invisível.
- **Limite conhecido:** até ser liberada, o dono conta a mensagem como *em processamento*, não como pronta ([PRB-093](32-roadmap.md)).

## Confirmar (ack)

```bash
curl -s -i -X DELETE "localhost:8080/topics/pedidos/messages/<id>?receiptToken=<token>"
# HTTP/1.1 204 No Content
```

- Exige o `receiptToken` da última entrega. Token que não confere → `409`, nada muda.
- Protocolo de registro + commit: o quórum (primário incluso) confirma e o commit **remove a mensagem e seus metadados**, **sem tombstone** (a ausência do ID basta; a verificação final da sincronização cobre a janela residual). As réplicas fora do quórum removem em segundo plano.
- **Quem confere o token.** Na fila comum só o **dono** confere o `receiptToken` (e, numa alteração, o mesmo); os outros nós só conferem que a mensagem existe, porque a entrega chega a eles depois dela (D199) e um ack enviado logo após o `GET` pode chegar antes. O dono está sempre no quórum, então a conferência dele decide. O dono também pode entregar uma mensagem antes de o commit da publicação dela chegar aos outros nós; um nó que não é o primário e responde ao registro de um ack ou de uma alteração com "mensagem inexistente" ou "outra operação pendente" é consultado de novo algumas vezes, por cerca de 1 s, antes de a resposta dele contar. Na FIFO todo nó do quórum confere. Uma cópia pode receber a troca de prazo antes da entrega a que ela se refere: a troca grava o `receiptToken` dessa entrega, e a entrega com esse token que chega depois traz só o seu `deliveryCount`, nunca o prazo mais antigo (KI-028).
- **Uma cópia que já consumiu a mensagem concorda** com o ack (D390). O commit de um ack pode chegar a uma cópia e se perder, junto com o nó que o coordenava, antes de chegar ao dono. Essa cópia tem a mensagem no seu [log de mensagens excluídas](07-cluster.md#103-o-log-de-mensagens-excluídas) e não tem mais nada a fazer; se respondesse "não encontrada", nenhum ack posterior fecharia o quórum enquanto só ela e o dono estivessem de pé. O mesmo vale quando uma [transação](55-transacoes.md) retém, confirma ou devolve a mensagem. O dono continua respondendo `404` para uma mensagem que já não tem, e uma mensagem que foi para a dead-letter não está consumida.
- **Lote** (`POST /topics/{topic}/messages/ack`): os acks das mensagens com os mesmos nós responsáveis passam pelas duas fases como **um grupo** (D198), com o mesmo resultado por mensagem da chamada avulsa.
- **Junto com uma publicação, tudo ou nada:** o ack vai numa [transação](55-transacoes.md), que prende a mensagem até o resultado.
- **Fila FIFO:** o ack grava `deleteAt` e apaga só o corpo, para a deduplicação ([09-topicos.md](09-topicos.md)). É a única exceção ao "sem tombstone".
- **Falha antes do quórum:** o ack é **cancelado** e a mensagem continua disponível (o cliente repete). Nunca há ack parcial visível.

## Vencimento da invisibilidade

Uma tarefa do dono olha a **cabeça** da lista de invisíveis (a próxima a vencer) e dorme até o prazo (com um teto curto, para reagir a mudanças). Ao vencer:

1. Remove a entrada e **confere** nos metadados: a mensagem ainda existe, o nó ainda é o dono e o prazo ainda é o da entrada; senão descarta.
2. **Limite de entregas:** se `deliveryCount ≥ maxDeliveries`, **não** volta à lista de prontos: o dono a manda à dead-letter. Mensagem já vencida por `ttl` também é descartada.
3. Senão, **insere o ID na lista de prontos** pela posição do GUID v7 (uma mensagem que volta é antiga e tende a ficar perto da ponta antiga).
4. Se a lista **estava vazia**, avisa os outros nós; se há ouvinte local, a mensagem vai **direto a ele**.
5. **Nada é escrito nos metadados nem enviado às réplicas:** o vencimento **não se propaga**. `invisibleUntil` já é um instante absoluto: "no passado" **significa** "visível", em qualquer nó. `deliveryCount` só sobe na **próxima entrega**.

**Relógio.** O prazo é decidido e conferido pelo relógio do **dono**. Uma diferença de relógio entre nós, na troca de dono, encurta ou alonga o prazo pelo tamanho da diferença: aceito no *at-least-once*, e razão para manter os relógios sincronizados (NTP).

**Mudança de dono e reinício.** O novo dono, ao terminar a sincronização, percorre os metadados das mensagens de que passou a ser primário: as com `invisibleUntil` no futuro entram como invisíveis; as demais, como candidatas a prontas. Quem **deixa** de ser dono não limpa nada: o que restar falha na conferência de dono e é descartado.

## Long polling e canal entre nós

Com `waitTime > 0` e nada pronto, a chamada **espera** novas mensagens (até 20 s). Como o tópico está espalhado, o nó precisa saber **onde há mensagens** sem varrer o cluster.

### Os três cenários

Cluster de 3 nós (A, B, C), tópico `pedidos` com 6 mensagens, cada nó primário de duas:

| Cenário | O que acontece |
|---|---|
| **1. Lista local com mensagem** | O `GET` chega a A; A é o dono de m1: a entrega (sozinho na fila comum, por quórum na FIFO) e devolve. Nenhum outro nó é consultado. É o caso comum com fila cheia |
| **2. Lista local vazia, outro nó tem** | A esvaziou e avisou "sem prontas em `pedidos`"; B e C têm a tabela `{A: não, B: sim, C: sim}` em memória. A sorteia um (com peso pela quantidade informada), chama `take` em B (`POST /cluster/topics/{topic}/messages/take`); B, o dono, faz o registro + commit e devolve a mensagem a A, que a repassa. Se B já esvaziou, A tenta C, até `delivery.take.max-attempts` (padrão 3). Só é consultado um dono cujo canal está **de pé e não silencioso**; um canal recém-reaberto conta antes de o par falar nele (D247). Um com o canal caído é pulado, e por isso, enquanto ele está caído, um `GET` sem `waitTime` pode responder com menos mensagens, ou nenhuma (`200` vazio, sem erro): o cliente só repete a chamada e as recebe quando o canal volta (D247.1). Um `GET` com `waitTime` vira ouvinte |
| **3. Nenhum nó tem** | A vira **ouvinte local** e avisa os demais, **uma vez**, "`pedidos` tem ouvintes em A". Quando chega mensagem pronta em B, B vê o ouvinte em A e manda "há mensagens novas aqui"; A chama `take` em B e entrega ao ouvinte. Sem mensagem até `waitTime`, responde vazio |

![Cenário 1: lista local](../diagrams/img/pt-BR/consumption-scenario1-local-list.svg)

![Cenário 2: completa com outro nó](../diagrams/img/pt-BR/consumption-scenario2-other-node.svg)

![Cenário 3: espera](../diagrams/img/pt-BR/consumption-scenario3-waiting.svg)

O custo de saber onde há mensagens é pago só nas **transições** (de "tem" para "não tem"), com sinais pequenos:

| Alternativa | Custo por `GET` com lista local vazia |
|---|---|
| Ler o monitoramento de todos os nós | Consulta a N nós, estado velho ao chegar |
| `GET` em todos, um por um | Até N chamadas por `GET`; C consumidores geram C × N |
| **Sinais nas transições (adotada)** | Consulta local em memória + até `delivery.take.max-attempts` chamadas |

### O canal permanente

Um **WebSocket por par de nós**, compartilhado por **todos** os tópicos (nunca um por chamada de long polling). Só **sinais**, **nunca** o conteúdo das mensagens (esse vai pelas rotas internas, com registro e commit). Enviado só **quando o estado muda**:

| Sinal | Quando |
|---|---|
| **Tópicos com ouvintes** | O tópico ganha o primeiro ouvinte neste nó, ou perde o último |
| **Tópicos com mensagens prontas** | O nó passa a ter prontas para o tópico, ou esvazia |
| **Aviso de mensagem nova** | Chegou mensagem nova pronta no dono, **sem ouvinte local**, e outro nó informou ter ouvinte |

- O aviso é uma **dica**, não garantia: quem recebe vai buscar e pode não achar nada. Um aviso perdido só custa espera até o fim do `waitTime`.
- **Quem envia os avisos:** um responsável por tópico, ativo só enquanto há ouvintes e mensagens novas. **Agrupa** as que ficam prontas numa janela curta (`cluster.notify.window`, padrão 100 ms) em **um aviso** com a quantidade; avisa **um nó por vez**, revezando, e espera `cluster.notify.wait` (padrão 50 ms) para ver se ele vem buscar; se não vem, passa ao próximo.
- **Sem fan-out por chamada:** N ouvintes esperando o mesmo tópico num nó geram **uma** informação de interesse.
- **Sinal de vida:** mensagem própria (não o ping do WebSocket, para detectar nó travado com a conexão aberta), a cada `cluster.channel.keepalive.interval` (padrão 2 s), com data e hora, um resumo de monitoramento (carga do nó), as **quantidades de mensagens prontas por tópico** (até `cluster.channel.keepalive.max-topics`, padrão 1000) e o **estado** do nó. **Não é confirmado nem reenviado**; o seguinte o substitui. Por levar o estado, corrige um `node-state` perdido.
- **Confirmação:** todo sinal **exceto** o de vida leva um número crescente por canal e sentido; o receptor devolve a confirmação depois de **processar**; o emissor só tira da fila de saída ao receber; na reconexão, **reenvia o que ficou sem confirmação**. Um reenvio já processado é reconhecido pelo número e ignorado.
- **Quem abre a conexão:** o nó que **entra ou volta** abre ativamente com todos; um nó só aceita quem consta na sua tabela. Se dois abrirem ao mesmo tempo, **fica a conexão do nó de maior hash do ID**.
- **Estado inicial:** ao abrir o canal, cada lado envia primeiro um **instantâneo** (tópicos com ouvintes, com prontas e os nós em freezing) e só depois as mudanças. Um nó sincronizando só o consome ao ficar pronto.
- **Fila de saída limitada:** sinais de **estado** do mesmo tópico se **substituem** (só o último importa); **avisos** velhos (mais de 10 s) são **descartados**; o `frozen` **não expira**. Passando de `cluster.channel.queue.max-size`/`max-age`, o nó do outro lado é tratado como **falho** e a votação abre ([07-cluster.md](07-cluster.md)).

Num **nó só** (fator 1) não há outro nó para o `take`: o long polling só espera mensagens chegarem no próprio nó. **Em drain**, o nó responde `take` vazio e os pares deixam de pedir a ele.

## Expiração (`ttl`), limite de entregas e dead-letter

Três regras de retenção valem para toda fila; cada uma tem **padrão do nó** e pode ser definida **por fila** (`POST /topics`, `PATCH`).

| Regra | Campo | Padrão | Faixa | Efeito |
|---|---|---|---|---|
| Expiração | `ttl` (s) | 14 dias | 60 s a 365 d | A mensagem mais velha que `ttl` desde a publicação é **descartada**, entregue ou não |
| Limite de entregas | `maxDeliveries` | 10 | 1 a 1000 | Ao atingir `maxDeliveries` entregas sem ack, vai à **dead-letter** |
| Dead-letter | derivada da fila | `-dead-letter` | — | Recebe as que estouraram `maxDeliveries` |

O padrão vale **na hora da conferência**: quem não definiu o campo acompanha mudanças do padrão; quem definiu mantém o seu.

- **`ttl`:** a idade vem do próprio ID; o prazo usa o `ttl` **atual** da fila (um `PATCH` vale para mensagens já guardadas). Vale **mesmo para mensagem invisível**. A conferência é **local e determinística**, sem propagação: o dono não entrega vencida, e uma tarefa de cada nó apaga as próprias cópias a cada `retention.sweep.interval` (padrão 60 s; a tarefa roda no menor entre ele e 1 s), e também antes de cada `GET`, ack e `PUT`. Vencida, é **excluída, não vai à dead-letter** (métrica `taba.retention.expired`).
- **`maxDeliveries`:** `maxDeliveries: 10` significa **no máximo 10 entregas**; a décima primeira nunca acontece. O limite é checado quando a invisibilidade é liberada **e** quando a mensagem é escolhida para entrega: a que já o gastou não é entregue, e vai para a dead-letter na próxima liberação mesmo que tenha chegado à lista de prontas por outro caminho (D180).
- **Dead-letter:** nasce com a fila (na mesma operação), é excluída com ela, **sem definição própria** (somente leitura, `deadLetter: true`, `source`). `PATCH` e `DELETE` nela dão `409`. **Não há dead-letter da dead-letter.** O **movimento** é **uma operação de registro + commit**: cria a mensagem na dead-letter e a remove da origem, com o **mesmo ID** (logo, mesmo bloco e mesmos nós). `deliveryCount` volta a 0, `invisibleUntil` é zerado, e ganha `deadLetteredAt` e `deadLetterReason` (`max-deliveries`). Falha antes do quórum: rollback, e o dono tenta de novo na próxima volta do vencimento.
- **Nome reservado:** não se cria tópico com nome terminado no sufixo (`400`). O nome da dead-letter pode passar de 100 (até 112 com o sufixo padrão).

Exemplo real (fila com `maxDeliveries: 2`, a mensagem entregue duas vezes sem ack e devolvida com `visibilityTimeout: 0`):

```text
GET dl/messages  →  deliveryCount 1
GET dl/messages  →  deliveryCount 2     (depois de o prazo vencer)
PUT .../visibility {"visibilityTimeout":0}   →  200
GET dl/messages  →  {"messages":[]}
GET dl-dead-letter/messages → {"messages":[{… "deadLetteredAt":"…","deadLetterReason":"max-deliveries"}]}
```

## Dead-letter a pedido

Um consumidor pode mandar mensagens entregues para a dead-letter **agora**, sem esperar o `maxDeliveries`: `POST /topics/{topic}/messages/dead-letter` com o `id` e o `receiptToken` de cada entrega ([16-api-cliente.md](16-api-cliente.md#dead-letter-a-pedido-post-messagesdead-letter)). É o `reject` sem requeue do AMQP. O movimento é **o mesmo que o dono faz** no limite (um registro + commit, por quórum, o mesmo `id`), então é atômico, e a mensagem ganha `deadLetterReason` `rejected` (ou `max-deliveries`, quando o pedido diz). Um recibo que não vale mais é `409 message.stale-receipt` naquele item; não vale em fila FIFO nem numa dead-letter (`400 validation.not-applicable`). Permissão `consume`.

## Entrega empurrada: o núcleo de stream

O long polling responde um pedido; uma conexão longa (o gateway AMQP e, depois, o MQTT) precisa das entregas **empurradas** à medida que ficam prontas, de muitas filas ao mesmo tempo, nunca além do que o consumidor aguenta. Isso é o **núcleo de stream** (`engine/stream`), que a API do cliente também usa:

- Uma **sessão** tem **assinaturas**, cada uma com uma fila, uma visibilidade e um **crédito** (quantas entregas ainda pode receber). Ela espera qualquer uma com um só despertar: mensagem nova em qualquer fila dela (os mesmos avisos dos donos que o long polling usa), crédito devolvido, assinatura alterada.
- Cada rodada pega o que está pronto de cada assinatura com crédito, com o mesmo take do `GET` (num nó ou no cluster), e entrega; uma fila que desaparece encerra só a própria assinatura. As mensagens sem confirmação voltam quando a visibilidade acaba, como sempre: a sessão não guarda nada que a queda de um nó possa perder.
- O interesse numa fila só é registrado quando a sessão vai esperar, então uma sessão que sempre encontra mensagens não custa ouvinte.
- **O `GET` da API do cliente é uma sessão de uma assinatura**, com `maxMessages` como crédito e `waitTime` como prazo: o long polling acima é construído sobre ela e se comporta como antes. Durante o drain a sessão ainda pega o que está pronto, mas não espera.

## Grupos e entrega justa

O **vizinho barulhento**: um produtor que despeja milhares de mensagens faz as de quem manda poucas esperarem atrás. A mensagem pode levar um **`groupId`** (1 a 128 caracteres, `A-Za-z0-9_-.:`, imutável) e a entrega dá **preferência aos grupos que têm menos mensagens**. Sem `groupId`, a mensagem pertence ao grupo "vazio" e um tópico sem grupos se comporta como a lista de prontos simples. Numa fila **comum** o grupo **não ordena** nada: serve só de chave para a justiça.

**Contagem.** Cada **dono** mantém, por tópico, dois contadores por grupo: **prontas** e **em processamento** (invisíveis). O **tamanho** do grupo é:

```
tamanho = em processamento + peso × prontas        (peso = delivery.fair.ready-weight, padrão 0,1)
```

O peso fica entre o SQS (`0`: só o que está em processamento, que reage tarde a uma rajada) e o backlog inteiro (`1`: penaliza um grupo grande e inofensivo de consumidor lento). A contagem é **local** (sem troca entre nós): como o ID decide o bloco, as mensagens de um grupo se espalham pelos donos de forma proporcional, então cada nó vê uma amostra fiel e a justiça é **aproximada no cluster** e **exata num nó só**. O número de grupos acompanhados tem teto (`delivery.fair.max-groups`); acima dele, os grupos novos **compartilham um contador**.

**Preferência.** O tamanho vira uma **faixa** `⌊log2(tamanho)⌋` (tamanho < 1 conta como 1): 1 → faixa 0, 2–3 → 1, 4–7 → 2… Faixas por potência de 2 evitam reordenar a lista a cada mensagem.

1. A **reposição** percorre os grupos **do menor para o maior** e toma de cada um as prontas mais antigas, **uma por grupo por rodada**.
2. A lista fica ordenada pela **faixa** e, dentro dela, pela sanfona. Uma mensagem nova entra na posição da faixa do seu grupo.
3. A **entrega** tira da menor faixa com prontas; se a faixa do grupo mudou desde que o ID entrou, o ID é reposicionado.
4. **Progresso garantido:** a cada `delivery.fair.normal-every` entregas (padrão **10**), uma pega a **mais antiga de qualquer grupo**, ignorando a faixa. Grupos grandes nunca esperam sem limite.

O `take` e o sorteio com peso entre nós **não mudam**: a justiça é aplicada por cada dono, na hora de escolher o ID. **Na fila FIFO** nada disso vale (a cabeça mais antiga vence). Métricas por grupo: [13-observabilidade.md](13-observabilidade.md).

## Parâmetros

| Chave | Padrão |
|---|---|
| `delivery.visibility-timeout.default` / `.max` | 120 s / sem teto |
| `delivery.max-messages.default` / `.max` | 10 / sem teto |
| `delivery.get.max-attempts` | 3 |
| `delivery.take.max-attempts` | 3 |
| `delivery.fair.ready-weight` / `max-groups` / `normal-every` | 0,1 / 100000 / 10 |
| `retention.ttl.default` / `retention.max-deliveries.default` | 14 d / 10 |
| `retention.sweep.interval` | 60 s |
| `topics.dead-letter.suffix` | `-dead-letter` |
| `cluster.notify.window` / `cluster.notify.wait` | 100 ms / 50 ms |

## Limites conhecidos

- **PRB-019:** achar a mensagem do meio para rebaixar e conferir as prontas quando `maxDeliveries` muda varrem a memória do tópico; a conferência do `maxDeliveries` e as consultas sob demanda (grupos, grupo parado) leem as mensagens em páginas, e a mensagem mais antiga sai da ordem por idade da memória do tópico e da do banco.
- **D96 (decidido):** o `PUT visibility` e o ack são coordenados pelo nó que recebeu a chamada, com o relógio dele (a diferença entre relógios já é aceita no at-least-once); o repasse a outro nó tem prazo fixo de 60 s.
- **D109 (decidido):** as constantes do canal (10 s de validade do aviso, 3 `not-member` seguidos) são fixas ([07-cluster.md](07-cluster.md)).
- **D113 (decidido):** o recibo da FIFO carrega a posição do grupo (`receiptToken = {posição}-{guid}`).
- **D128 (decidido):** dentro de uma faixa, a entrega justa alterna os grupos por idade (a mensagem mais antiga entre os grupos da faixa, depois a mais nova), e não por rodada: dois grupos pequenos de tamanho próximo se alternam por idade.
- A fila FIFO guarda uma entrada por mensagem (a lista de cada grupo é completa por desenho) e a tabela de réplicas do cluster guarda o ID e a idade de cada réplica: a memória delas cresce com as mensagens guardadas (D88). Os grupos da fila justa têm teto, `delivery.fair.max-groups` (padrão 100000).
- A gravação na tabela `expiry` desfaz a entrega se falhar (caminho de um nó); nas mudanças de prazo e no ack a gravação é tentada no mesmo passo e, se falhar, o par fica na fila e é repetido na próxima mudança.

## Fontes e provas

- `engine/messages/mod.rs` (publicar, consumir, ack, vencimento), `engine/messages/index/mod.rs` (listas, faixas, sanfona), `cluster/replication/messages_api.rs` e `signals.rs` (`take`, sinais), `cluster/channel` (canal e fila de saída), `http/messages`.
- Respostas dos exemplos copiadas de um nó real.
- Casos de uso: UC-CNS (consumo), UC-ACK, UC-VIS, UC-RET (`ttl`, entregas e dead-letter), UC-GRP (grupos), UC-ENT (entrega no dono), UC-CAN (canal), UC-INV; veja [26a](26a-casos-de-uso-implementados.md). Testes: `tests/messages.rs`, `listeners.rs`, `channel.rs`, `notify.rs`.
- Histórico: `13-entrega-de-mensagens.md`, `14-invisibilidade.md`.
