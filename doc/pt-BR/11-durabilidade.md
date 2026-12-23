---
título: Durabilidade
resumo: O que o Taba garante sobre mensagens confirmadas, em quais falhas elas sobrevivem, em quais se perdem, e como ajustar o equilíbrio entre latência e garantia.
tipo: explicação
status: estável
verificado-em: 2026-10-27 @ ada9ff1
fontes: [crates/taba-node/src/cluster/replication, crates/taba-node/src/cluster/recovery, crates/taba-node/src/cluster/restore, crates/taba-node/src/cluster/sync, crates/taba-node/src/cluster/drain, crates/taba-node/src/storage, crates/taba-node/src/engine/messages]
---

# Durabilidade

> Leia antes: [10-publicacao.md](10-publicacao.md) e [08-armazenamento.md](08-armazenamento.md).

Este documento responde: **"se eu recebi o `201` (ou o `204` do ack), em que situações a mensagem não se perde?"** A resposta curta: ela sobrevive à falha de **qualquer nó** (e a mais de um, conforme o fator de replicação). A durabilidade vem da **replicação em memória**: uma parada simultânea de todos os nós perde o que estava **só em memória**, e o que já estava em disco volta pela retomada do cluster ([07-cluster.md](07-cluster.md), seção 10). **Com o backup opcional em S3** ([33-backup-s3.md](33-backup-s3.md)) o cluster restaura o que estava no bucket, com a defasagem (RPO) de `backup.delay` para as mensagens e de `backup.meta.interval` para o estado.

## O modelo

| Pergunta | Resposta |
|---|---|
| Onde fica a mensagem confirmada? | Em memória (e no disco, se houve overflow) de pelo menos **`write.quorum`** nós responsáveis pelo bloco, o **primário incluso** |
| Quando o cliente recebe a confirmação? | Quando o **commit está confirmado no quórum** |
| O disco garante a mensagem? | **Não por si.** O disco só entra por overflow (memória cheia) e por drain. A durabilidade vem das **cópias** |
| Quantas cópias existem no fim? | `replication.factor` (padrão 3); as fora do quórum completam em segundo plano |
| O que o usuário ajusta? | `replication.factor` e `write.quorum`: mais cópias confirmadas, mais latência |

Isso é o princípio 3 de [01-visao-geral.md](01-visao-geral.md): **durabilidade configurável**.

## Cenários

Considere o padrão: 3 nós, `replication.factor=3`, `write.quorum=2`.

| Cenário | A mensagem confirmada sobrevive? | Por quê |
|---|---|---|
| Um nó cai (processo ou máquina) | **Sim** | Há ≥ 2 cópias confirmadas; sobra pelo menos 1 depois da queda. O cluster exclui o nó por votação e as cópias restantes seguem servindo |
| Um nó cai **logo depois** de confirmar, antes de a 3ª réplica completar | **Sim** | O quórum (2) já tinha a mensagem; a 2ª cópia sobrevive |
| Dois nós caem **ao mesmo tempo** | **Pode se perder** | Se os dois eram os do quórum, só a 3ª cópia (se completou) resta. Mensagens cuja 3ª réplica ainda estava pendente podem se perder |
| Um nó é **reiniciado** (processo reinicia) | **Sim**, as cópias dos **outros** nós | O nó volta como **nó novo** e sincroniza. O disco da vida anterior ainda devolve ao cluster o que só ele tinha |
| Um nó sai por **drain** | **Sim** | O nó grava tudo em disco e se desregistra; as cópias dele já existiam nos outros nós |
| Os três nós são reiniciados **um por vez** (`docker compose restart`) | **Sim** | Verificado: com 14 mensagens no tópico, reiniciar `taba-2`, `taba-3` e `taba-1` em sequência (cada um até ficar `healthy`) e consumir tudo devolveu **14 de 14** |
| **Todos os nós** param ao mesmo tempo (produção), **com o backup em S3** | **Sim, com defasagem:** definições e tokens voltam; as mensagens voltam **menos** as confirmadas e expiradas (diário) e **mais** as que estavam no bucket. Perde o que ainda esperava no `outbox` (até `backup.delay`) e o estado da última janela. *At-least-once*: o consumidor precisa ser idempotente | Parada **programada** (`POST /cluster/stop`): sem defasagem, o drain manda tudo ao S3. Queda: o último envio. Detalhes e cenários: [33-backup-s3.md](33-backup-s3.md) |
| **Todos os nós** param ao mesmo tempo (produção), **sem backup**, com os volumes mantidos | **Sim, o que estava em disco; não, o que estava só em memória** | Todo processo nasce com ID novo, mas o disco da vida anterior é posto numa pasta e restaurado: o nó de menor ID antigo parte sozinho e assume o disco (tópicos e tokens), os outros entram nele, e as mensagens voltam conferidas contra o log de mensagens excluídas, então as já consumidas não voltam (salvo a reentrega residual, [07-cluster.md](07-cluster.md), seção 10.10). Provado nos testes de cluster (`tests/cold_start.rs`, `restore_vote.rs`). Sem os volumes, ou só com a parte que estava em memória, perde-se tudo |
| Partição de rede | **Depende do lado** | Cada lado pode excluir o outro e seguir ([07-cluster.md](07-cluster.md), "Risco aceito"). Mensagens com cópia em ambos os lados sobrevivem; as escritas no lado minoritário falham por falta de quórum |
| Perfil de um nó (fator 1) | **Só com drain** | Sem réplicas: o drain grava tudo e a próxima partida restaura o disco antigo como nó novo. Queda sem drain perde o que só estava em memória |
| **Primário** de um bloco fora do ar | A mensagem **não é perdida**, mas as escritas do bloco **falham** | O secundário não coordena; quando o primário é excluído, o herdeiro assume |

> **Dois nós ao mesmo tempo** depende também de `replication.factor`: com 5 cópias e quórum 3, sobrevive a duas falhas simultâneas. Como regra: o cluster tolera `write.quorum − 1` perdas simultâneas de nós **sem perder o que foi confirmado**.

**Em resumo** (3 nós, `replication.factor=3`, `write.quorum=2`):

| Nós perdidos ao mesmo tempo | A mensagem confirmada | Por quê |
|:-:|---|---|
| 0 | ✅ sobrevive | Há três cópias, ou ao menos duas confirmadas |
| 1 | ✅ sobrevive | Sobra ao menos uma das cópias do quórum |
| 2 | ⚠️ pode se perder | Se os dois eram os do quórum, só resta a terceira cópia, e só se ela já completou |
| 3 (parada total) | ⚠️ perde o que estava só em memória | O que já estava em disco volta pela retomada ([07-cluster.md](07-cluster.md), seção 10) |

## O que *nunca* se perde sem aviso: perdas na sincronização

Quando um nó novo sincroniza um bloco e uma mensagem **listada** não vem de nenhuma origem, o nó **não finge que ela não existia**:

1. Tenta outra origem, a rota por ID único e relista; se o ID sumiu das listas, foi um **ack** (descartado em silêncio).
2. Se continua **listada e sem conteúdo**, vira uma **perda declarada**: log `error` (tópico, ID, bloco, nós consultados) e registro na tabela `losses` dos nós responsáveis.
3. Quando um nó excluído **volta**, consulta essas listas e **devolve** as mensagens que ainda tem, idempotentes pelo ID ([07-cluster.md](07-cluster.md)).

Uma perda **não** compromete a saúde do nó nem para a sincronização.

## Garantias de entrega

- **Pelo menos uma vez** (*at-least-once*): uma mensagem pode ser entregue mais de uma vez (ack que não chega, prazo vencido), mas **não se perde por falta de ack**. Quem consome deve ser **idempotente**.
- **Processamento com um só efeito dentro do Taba:** confirmar a entrada e publicar a saída vão numa [transação](55-transacoes.md), tudo ou nada, com um só resultado por `id`.
- **Sem ordem global:** não há ordem por tópico. A **fila FIFO** dá ordem **por grupo** ([09-topicos.md](09-topicos.md)).
- **Sem duplicata de publicação:** só na fila FIFO, dentro da janela de deduplicação. Nas demais, repetir uma publicação que falhou pode duplicar.
- **Uma mensagem fica, no máximo, `ttl`:** 14 dias por padrão; vencida, é descartada (e **não** vai para a dead-letter).

### Trade-off aceito na invisibilidade

Se o primário cair **exatamente** entre o commit local e a replicação às réplicas fora do quórum, e for excluído antes de terminar, o novo primário herda o `invisibleUntil` de quem sobreviveu, que pode estar desatualizado: a mensagem pode voltar a ser entregável **antes** do prazo prometido ao primeiro consumidor. Não quebra o *at-least-once*; só encurta, nesse caso raro, o tempo mínimo de processamento.

Na **fila comum** a janela é maior, por decisão ([D199](30-decisoes.md)): o dono entrega sozinho e conta aos outros nós responsáveis depois, em segundo plano, então as cópias ficam alguns milissegundos atrás de cada entrega (e mais atrás enquanto uma estiver inalcançável). Se o dono cair nessa janela, o novo dono pode entregar de novo antes do prazo, e essa entrega não foi contada para o `maxDeliveries` na cópia (a mensagem pode ser entregue uma vez além do limite antes da dead-letter). O ack com o primeiro `receiptToken` é recusado como velho pelo novo dono. Na fila FIFO a entrega continua esperando o quórum.

### Trade-off aceito na entrega do nó sozinho

Com `replication.factor` 1 (o nó sozinho, D191), a entrega de uma mensagem em disco responde antes de a sua escrita chegar ao banco (D193): uma thread de fundo faz o commit alguns milissegundos depois. Se o **processo** morrer nessa janela, a mensagem volta com o contador e o prazo de antes da entrega: é entregue de novo sem esperar a invisibilidade prometida ao primeiro consumidor, o ack com o primeiro `receiptToken` é recusado como velho, e essa entrega não conta para o `maxDeliveries` (a mensagem pode ser entregue uma vez além do limite antes da dead-letter). Não quebra o *at-least-once*. Uma mensagem só em memória se perde com o processo de qualquer forma; com mais de um nó responsável as cópias guardam a entrega (D199, acima).

### Uma réplica não espera o seu disco

Com mais de um nó responsável, o commit de uma operação numa réplica (uma publicação, uma entrega, um ack) põe o que vai para o disco na fila de escrita do tópico e responde sem esperar o banco (D196): a escrita já é visível para as leituras, e uma thread de fundo faz o commit. É a garantia da tabela acima (a durabilidade vem das cópias, não do disco); uma réplica que morre nessa janela perde o que estava na sua fila como perde o que estava só na sua memória, e as outras cópias guardam a mensagem. Quando a fila de um tópico passa de 8 192 escritas, o commit espera por ela, então um disco mais lento que a carga segura as réplicas em vez de encher a memória.

## Retenção

| Regra | Padrão | Efeito |
|---|---|---|
| `ttl` | 14 dias (`retention.ttl.default`; faixa 60 s a 365 d por fila) | A mensagem mais velha que o `ttl` é descartada onde estiver, **também** se estiver invisível |
| `maxDeliveries` | 10 (`retention.max-deliveries.default`; faixa 1 a 1000) | Ao atingi-lo sem ack, vai para a dead-letter |
| Dead-letter | `{fila}-dead-letter` | Guarda o que falhou no consumo, também sujeita a `ttl` |

A idade vem **do próprio `id`** (GUID v7 carrega o instante da publicação; na dead-letter, o instante de entrada nela). A conferência é **local e determinística**, sem rodada de registro + commit: cada nó apaga as próprias cópias a cada `retention.sweep.interval` (padrão 60 s).

## Como ajustar

| Quero… | Faça |
|---|---|
| Tolerar mais falhas simultâneas | Aumente `replication.factor` e `write.quorum` (a latência de publicação sobe) |
| Menos latência de publicação | Reduza `write.quorum` (a garantia cai); ele precisa ser ≥ 1 e ≤ `replication.factor` |
| Não perder nada numa parada **programada** de um nó | Deixe `drain.on-stop` ligado (padrão) e `stop_grace_period` maior que `drain.timeout` |
| Sobreviver a uma queda do cluster inteiro | Mantenha o `storage.dir` (os volumes) entre as vidas: a retomada restaura do disco. O que estava só em memória se perde; para cobrir também o disco perdido, ligue o backup em S3 ([33-backup-s3.md](33-backup-s3.md)) |
| Menos memória | Defina `memory.limit`: o excedente vai para o disco |

## Limites conhecidos

> As garantias acima, escritas como regras que uma máquina consegue checar, e a rodada de caos que as verifica contra um histórico gravado estão em [37-garantias.md](37-garantias.md).

- **Parada total** em produção perde o que estava só em memória (acima); o que estava em disco volta pela retomada ([07-cluster.md](07-cluster.md), seção 10), com a reentrega residual da seção 10.10. Com o backup em S3 ligado ([33-backup-s3.md](33-backup-s3.md)) perde só a janela ainda não enviada, e o disco perdido também volta.
- **D75.1:** durante o drain, sem outro nó para repassar, o nó recusa o ack; a mensagem é entregue de novo quando ele volta.
- **D116 (decidido):** a redundância das mensagens de um nó que sai fica em `replication.factor − 1` até entrar um nó novo.
- **D114 (decidido):** `delivery.get.max-attempts` (3) conta, em cada nó que entrega, as mensagens cujo registro de invisibilidade não fechou; um `GET` que também pede a outros nós pode somar até 3 falhas por nó.

## Fontes e provas

- `cluster/replication/coordinator.rs` (quórum, rollback, insistência), `cluster/recovery` (perdas e devolução), `cluster/sync` (perda declarada), `cluster/drain`, `storage/*`, `engine/messages` (`ttl`, dead-letter).
- Casos de uso: UC-ESC, UC-FAL, UC-RTN (retorno e recuperação), UC-SIN, UC-DRN, UC-RET (`ttl`, entregas, dead-letter); veja [26a](26a-casos-de-uso-implementados.md). Testes: `tests/failures.rs`, `recovery.rs`, `drain_cluster.rs`, `sync.rs`, `replication.rs`, `cold_start.rs`, `restore_lives.rs`, `restore_vote.rs`; `docker/validate.sh` confere a ausência de perda na queda e na volta de um nó.
- Histórico: `05-particionamento-replicacao.md` (7.2, 7.3), `13-entrega-de-mensagens.md` (12.10).
