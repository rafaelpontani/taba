---
título: Pendências
resumo: Tudo o que continua em aberto no projeto — dúvidas de design (D…), problemas de lógica, risco ou limite (PRB-…) e os limites conhecidos, cada um com a evidência.
tipo: referência
status: parcial
verificado-em: 2026-12-08
fontes: [crates/taba-node/src, connectors, doc/pt-BR/30-decisoes.md]
---

# Pendências

> **Dois tipos de item, dois códigos.** **`D…`** é uma **dúvida de design** (o documento não define, ou há duas saídas), sempre com uma proposta; **`PRB-…`** é um **problema** que a implementação descobriu (um comportamento incompleto, com risco ou com limite conhecido), com o **efeito** e a **proposta**. Os códigos **nunca são reaproveitados**; o que já foi decidido ou resolvido está em [30-decisoes.md](30-decisoes.md).
>
> **Legenda:** `[ ]` em aberto, sem decisão; `[~]` parcialmente resolvida (o texto traz **só as perguntas que faltam**, cada uma com seu sub-código); **Depende de** = a dúvida só se responde depois de outra.
>
> **Mantido à mão**, nas duas pastas de idioma, no commit da mudança que abre, altera ou fecha um item. Os próximos códigos livres seguem os mais altos já usados (hoje **D347** e **PRB-165**; D217 e PRB-108 estão tomados por planos ainda em desenvolvimento).

## Limites conhecidos

Achados conferindo o código e executando o cluster; cada um tem a evidência. Os que dizem respeito à operação também estão em [23-operacao.md](23-operacao.md).

| # | Tipo | O que se viu | Efeito | Proposta | Evidência |
|---|---|---|---|---|---|
| A | incompleto | **A agregação entre nós das métricas de tópico não existe.** `GET /metrics/topics*` com `scope=cluster` devolve a visão do nó que atende; `partial` é sempre `false`; a rota `GET /cluster/metrics/topics` não existe | `depth`/`published` do "cluster" são só os de um nó; num cluster de 3 nós com 12 mensagens, cada nó e o escopo `cluster` responderam 4 | Implementar a rota interna e o fan-out (com `stats.topics.cache-ttl`) ou documentar que só vale por nó | [13-observabilidade.md](13-observabilidade.md); `http/topic_stats/mod.rs`; execução num cluster de 3 nós |
| B | definição | **Quatro parâmetros são aceitos mas não têm efeito:** `cluster.sync.stream.max-line-bytes`, `cluster.sync.stream.idle-timeout`, `fifo.dedup.index.max-entries`, `stats.topics.cache-ttl` | Quem os ajusta acredita que mudou algo; um deles se liga a PRB-022 | Implementar, ou recusar a chave, ou tirá-los da tabela e de [22-configuracao.md](22-configuracao.md) | [22-configuracao.md](22-configuracao.md); script de uso dos campos de `Config` |
| C | risco | **Perder dois nós seguidos trava o cluster** (`quorum-lost`): sobra um nó, a exclusão do segundo não se efetiva, e os reiniciados não reentram (o registro exige todos da tabela). Não há exclusão forçada | Só se recupera parando tudo e subindo de novo; a retomada restaura o que estava em disco ([07-cluster.md](07-cluster.md), seção 10) | A "exclusão forçada" já prevista no doc 04 (evolução futura): rota manual de exclusão, ou tabela por época | [07-cluster.md](07-cluster.md), [23-operacao.md](23-operacao.md); execução com `docker compose kill` |
| E | processo | **Os catálogos de casos de uso ([26a](26a-casos-de-uso-implementados.md)/[26b](26b-casos-de-uso-planejados.md)), as decisões ([30-decisoes.md](30-decisoes.md)) e estas pendências são mantidos à mão.** O registro de onde eram gerados saiu do repositório; o `uc_coverage` lê os cartões `### UC-…` de 26a e 26b | O placar de 26a/26b só muda quando alguém o atualiza | Um gerador que leia os cartões e as linhas `/// UC:` e regenere os dois catálogos nas duas línguas | `crates/taba-node/tests/uc_coverage.rs`; [26-casos-de-uso.md](26-casos-de-uso.md) |
| F | documentação | **O `verificar.mjs` só conhece `doc/pt-BR/`** (chaves de metadados e nomes de arquivo em português); o `verificar-idiomas.mjs` confere a paridade de arquivos, metadados e links entre as pastas | Rotas, chaves e códigos citados só no texto en-US não são conferidos contra o código | Rodar o `verificar.mjs` por idioma e pôr os dois verificadores num job de PR | `doc/pt-BR/scripts/`; [27-ci-cd.md](27-ci-cd.md) |

## Conectores (problemas e limites novos)

Achados ao escrever os conectores Java, Python, Node.js, Go, PHP e Ruby ([21-conectores.md](21-conectores.md)).

| Código | Efeito | Proposta |
|---|---|---|
| **PRB-079** | **O conector PHP não está publicado no seu registro, e o job de publicação dele não existe.** Automatizados hoje: **C#** no nuget.org, **Rust** no crates.io, **Node.js** no npm, **Python** no PyPI, **Ruby** no RubyGems, **Java** no Maven Central e **Go** no proxy de módulos (`release.yml`, D229, D230, D231, D232, D242). Não automatizados, com o registro que a D70 previu: **PHP** no Packagist (precisa de um repositório espelho com o `composer.json` na raiz, D70.2); **C** e **C++** nas Releases do GitHub, adiados junto com os conectores (D68.4). O driver do OMB não é publicado num registro, porque o `driver-api` do OMB não está no Maven Central; o jar dele vai anexado a cada Release (D243). Enquanto isso os arquivos do Node.js, Python, Ruby, Java e PHP vão anexados a cada Release (D70.3). (A parte de integração deste problema está resolvida: os testes de contrato, D183) | O job do Packagist, depois que a D70.2 for decidida para o PHP; criar o repositório espelho e o pacote é do dono |
| **PRB-080** | **O cliente `asyncio` do Python roda o transporte síncrono em threads de trabalho** (`asyncio.to_thread`), porque a biblioteca-padrão não tem cliente HTTP assíncrono e o conector não tem dependências. Uma tarefa cancelada fecha a conexão em andamento, mas cada chamada concorrente ainda ocupa uma thread | Medir com muitos long pollings concorrentes; se importar, um HTTP/1.1 próprio sobre os *streams* do `asyncio`, como o conector Rust tem sobre o `TcpStream` |
| **PRB-081** | **Node.js e Python repetem uma chamada que falhou numa conexão do pool que o servidor tinha fechado (`ECONNRESET` antes de qualquer byte da resposta), como uma conexão recusada.** Se o nó já tivesse aplicado a chamada e fechado a conexão antes de responder, uma publicação não-FIFO poderia ser entregue duas vezes. Os clientes HTTP do .NET e do Java fazem o mesmo dentro da biblioteca | Medir a frequência; se importar, enviar `Connection: close` nas publicações sem `deduplicationId`, ou repetir só verbos idempotentes |
| **PRB-101** | **O conector PHP não renova a invisibilidade enquanto um handler roda.** O PHP roda numa thread só, então `consumeWith` toma a mensagem por `visibilityTimeout` (120 s por padrão) e um handler que demora mais devolve a mensagem à fila, para ser entregue duas vezes. Os outros conectores a renovam a cada um terço do tempo, numa segunda thread. A linha de contrato do handler `slow` é `SKIP` no PHP | Hoje: dimensionar o `visibilityTimeout` ou chamar `$context->changeVisibility()` dentro do handler (documentado no README do PHP). Se importar: uma renovação opcional movida por `pcntl_alarm` com `pcntl_async_signals` (PHP 7.1+, não no Windows) |
| **PRB-102** | **O `request_timeout` do Ruby limita cada espera pela resposta, não a chamada inteira** (o `Net::HTTP` tem um timeout por leitura e, antes do Ruby 2.6, nenhum de escrita), então um servidor que responde um byte por vez pode segurar uma chamada por mais que o `request_timeout`. Uma chamada cancelada volta na hora, mas a thread auxiliar dela só termina quando o socket fecha ou a leitura estoura | HTTP/1.1 próprio sobre `TCPSocket`, como o conector Rust tem sobre `TcpStream`, se importar |
| **PRB-082** | **Na primeira rodada smoke do driver do OMB (`bench/run.sh`, um nó com 4 núcleos, `simple-1kb` a 10 000 msg/s por 1 minuto) o Taba publicou cerca de 2 700 msg/s e consumiu cerca de 110 msg/s, e o acúmulo cresceu.** Causa, medida no nó com um cliente que não usa o driver: **o nó, não o driver.** (1) Parte era custo removível: a réplica varria a memória de operações decididas (4096 entradas) e todas as operações pendentes a cada escrita; corrigido, junto com um alocador por thread (a imagem estática musl gastava cerca de um quinto da CPU em locks do `malloc`): o mesmo nó passou de cerca de 3 200 para 5 400 publicações/s com 4 núcleos, e a rodada smoke publicou 9 200 msg/s. (2) O que sobra é de projeto: cada mensagem custa três requisições HTTP/1.1 (publicação, lote de `consume`, **um `ack` por mensagem**) de cerca de 0,7 ms de CPU, e o nó enfileira o trabalho de 1 000 requisições simultâneas por ordem de chegada, então um `consume` ou um `ack` espera atrás das publicações (cerca de 350 ms) e o consumo cai para cerca de 100 msg/s enquanto o acúmulo cresce. A 10 000 msg/s o nó precisaria de cerca de 20 000 requisições/s. (3) O caminho da publicação ficou mais barato (2026-10-28, sem mudar contrato): com um único nó responsável, registro e commit na própria tarefa e, só em memória, sem thread bloqueante; tópico sem banco lembrado (sem `stat` por publicação); ids sem lock e sem `getrandom`; métricas com atômicos; spans só com OTLP; estado da aplicação num único `Arc`; definição do tópico compartilhada. Medido com `wrk` na rede do Docker (4 núcleos, 1 KB, 128 conexões, não representativo): de cerca de 9 400 para 26 600 publicações/s, p50 de 13 para 4,6 ms, e de cerca de 32 para 2 chamadas ao sistema por publicação. O cliente em Node.js da medição anterior não satura mais o nó. (4) Com três nós e fator 3 (3 núcleos por nó, mTLS, `wrk` espalhado pelos nós) o cluster publica cerca de 7 500 msg/s (antes da mudança, 4 500), contra 26 000 de um nó com fator 1 nos mesmos 3 núcleos (antes, 8 300), com os três nós saturados: cerca de 1,1 ms de CPU somada por mensagem, contra 0,1 ms. Cada publicação faz quatro chamadas HTTP entre nós (registro e commit em cada uma das duas réplicas), com o corpo em base64 dentro de JSON (5) As chamadas entre nós viraram lotes em protobuf (D186, 2026-10-28; mesma configuração e mesma execução que a (4), `bench/cluster-trend.sh 3 64`): o cluster com fator 3 foi de cerca de 8 300 para 19 500 msg/s na primeira rodada (p50 de 22 para 9,6 ms) e de 7 600 para 15 000 na média de três rodadas; as rodadas seguintes caem (13 600, 11 800) conforme o acúmulo cresce, porque ninguém consome, e a memória de cada nó dobra (0,5 para 1 GB) com o dobro de mensagens guardadas. Um nó com fator 1 não mudou além do ruído (23 100 para 26 200) | Decidir, com uma medição por opção: um `ack` de várias mensagens numa só requisição (aditivo, compatível), publicação em lote, e dar precedência ao `consume`/`ack` sobre as publicações quando o nó satura. Reproduzir com `bench/run.sh --systems taba --workloads simple-1kb` |
| **PRB-083** | **As chamadas entre nós que não são operações sobre mensagens ainda são JSON.** A D186 passou o `register`, o `commit` e o `rollback` das escritas, invisibilidades e acks, o consumo entre nós (`take`) e o repasse da FIFO para lotes em protobuf. Ainda são JSON: o repasse de chamadas do cliente, as listas de sincronização, recuperação e restauração (NDJSON com os corpos em base64), as rotas de controle (entrada, membros, votos, definições, status, backup) e os quadros do canal permanente (WebSocket). As respostas de erro da porta do cluster também são o `ErrorResponse` JSON da camada HTTP. Efeito: essas chamadas mantêm o custo do texto, e as listas de sincronização levam corpos em base64 | Passá-las ao mesmo esquema (decidido: entre nós, só protobuf), primeiro as que levam corpo (as listas), as rotas de controle e o canal por último; o plano é `doc/plans/cluster-batch-protobuf.md` (fases 2 e 4) |
| **PRB-114** | **Uma mudança de membership pendente (entrada, remoção, exclusão) ainda expira pelo relógio de parede.** O `Membership` recebe dos chamadores o `now` do relógio de parede e descarta a mudança pendente quando `now − registered_at ≥ write.pending.ttl`, então um salto do relógio de parede desse tamanho a descarta de uma vez, a mesma forma que o D245 fechou para os registers de mensagens. Não visto: uma mudança de membership leva milissegundos e a rodada de caos não muda o membership | Dar ao `Membership` a leitura monotônica (`Clock::elapsed`) para a idade da mudança pendente, como o `Replica` tem, com um teste que salta o relógio de parede durante uma mudança em duas fases |
| **PRB-085** | **Um ack e uma ida para a dead-letter da mesma mensagem poderiam ser decididos os dois se o register de um deles expirasse no dono (`write.pending.ttl`, 30 s) antes de o commit chegar.** Não visto: as falhas que lhe foram atribuídas eram o [PRB-077](30-decisoes.md#problemas-resolvidos-prb), outra corrida. A leitura é que o register expirado libera a mensagem, a outra operação a toma e dá commit, e o commit da primeira registra de novo com `Request::decided` (sem verificação) e é confirmado. A outra forma dele, um salto do relógio de parede além do `write.pending.ttl`, foi vista na rodada noturna de caos e fechada medindo o prazo no relógio monotônico ([D245](30-decisoes.md), [KI-010](36f-problemas-conhecidos.md#ki-010-um-register-que-verificou-a-mensagem-antes-de-tomá-la)); o que resta exige uma parada real de mais que o `write.pending.ttl` no meio de uma operação, por exemplo uma partição longa, que a rodada de caos não faz. Provado: `tests/replication.rs::a_wall_clock_jump_does_not_expire_an_ack_waiting_for_its_commit` falha no código de antes do D245 com a mesma violação | Provar com um teste que expira o register entre as duas operações (como o `tests/replication.rs` faz só para o ack, PRB-076); depois decidir como distinguir um register expirado de um decidido (manter a operação no dono até o commit ou o rollback, ou checar no commit que a mensagem ainda é a que foi registrada) |
| **PRB-086** | **Um backlog de cerca de um milhão de mensagens de 1 KB leva o nó à memória do contêiner, e o consumo cai para dezenas ou centenas de mensagens por segundo.** Achado pelo perfil `consume` do benchmark (`backlog-1kb`, servidor de 3 GB, `replication.factor=1`, 2026-10-29): quando o OMB libera o consumidor (1,07 milhão de mensagens, que ele conta como 1 GB) o processo guarda cerca de **3,1 GB de memória anônima** (cerca de 2,4 KB por mensagem de 1 KB), o cgroup bate no limite centenas de vezes (`memory.events: max 306`), cada ack leva cerca de 156 ms e cada leitura de 100 mensagens cerca de 520 ms em média, e o consumo fica em 30 a 150 msg/s enquanto o backlog continua crescendo. O mesmo nó drena 1 100 a 3 700 msg/s com o `wrk` num backlog de até 1,4 milhão, com uma conexão e sem publicação ao mesmo tempo, então o custo não é só o tamanho do backlog, e sim a pressão de memória junto com a publicação que continua durante a drenagem. Ligar `TABA_MEMORY_LIMIT=1536MB` não baixou os 3,1 GB, então o que o limite conta parece não incluir tudo o que uma mensagem custa. Sem o limite, o nó foi morto pelo limite de memória do contêiner quando o backlog passou de 2 milhões de mensagens. Medido depois sem Docker ([25-testes.md](25-testes.md#medir-o-custo-de-uma-mensagem-sem-docker), `tests/memory_cost.rs`, um alocador contador no nó inteiro com 5 000 mensagens de 1 KB pela API): **1 938 bytes pedidos e 2 088 reservados por mensagem para um corpo de 1 024**, ou seja, de 900 a 1 060 bytes além do corpo. Os blocos vivos são o corpo (1), o id como uma `String` de 36 caracteres (5 cópias: a memória por id, a memória por idade, o `MessageMeta`, e as duas do índice, que só guarda `delivery.ready-list.size`, 1 000 por padrão, então um backlog fundo tem 3), o tipo de conteúdo (2 cópias de uma `String`) e os nós dos dois mapas ordenados, o maior sendo a folha da memória por id (2 744 bytes para cerca de 7 mensagens, 384 bytes por mensagem, porque cada `Stored` tem 250 bytes e as folhas ficam 65 % cheias). A primeira estimativa de "770 bytes fora do motor" estava errada: veio de comparar bytes vivos com a memória do cgroup, e a diferença são as páginas do alocador, não blocos que o nó guarda. **O limite conta só `body.len()`** (`put_in_memory`, `reserve_memory`), então nunca limita o resto. A lentidão do consumo tem outra causa, achada pelo mesmo método e corrigida na [D188](30-decisoes.md): o ack custava 105 µs no motor por causa de uma escrita no log de mensagens excluídas a cada ack; com isso corrigido o ack custa 16 µs. Ainda não medido de novo: o perfil `consume` do benchmark com essa correção | Cortar a sobra do motor: uma só cópia do id compartilhada pelos mapas (um `Arc<str>` ou os 16 bytes do GUID), o tipo de conteúdo internado, os campos pouco usados do `MessageMeta` fora do registro quente, um mapa que não deixe as folhas 35 % vazias; fazer o `memory.limit` contar o custo inteiro de uma mensagem, e não só o corpo; se o transbordo para o disco é a saída para um backlog fundo, conferir que ele mantém a taxa de consumo; rodar o perfil `consume` de novo (com `--memory` suficiente para o backlog) para ver o que a correção do ack mudou. |
| **PRB-087** | **Em três nós o Taba ainda não chega ao dobro da vazão dos brokers da mesma classe (a meta da [D195](30-decisoes.md)); em um nó chega.** Última medida ([38-benchmarks.md](38-benchmarks.md#resultados), 2026-11-03, `fsync`, os mesmos limites para todos): na taxa máxima o Taba consome 29,2 mil mensagens de 1 KB por segundo em um nó (4 núcleos) contra 14,8 mil do RabbitMQ (fila de quórum), **2 vezes**, e 10 mil em três nós (2 núcleos cada, mediana de três rodadas) contra 5,6 mil, **1,8 vez**. A 10 mil por segundo fixas a latência fica muito abaixo (p50 2 ms contra 517 ms em um nó, 232 ms contra 1,2 s em três, onde o RabbitMQ não acompanha). O NATS JetStream com `sync_interval: always` não sustenta nem 500 por segundo naquela máquina. O que se sabe da distância em três nós: os nós usam os 6 núcleos que têm, então o limite é a CPU por mensagem (1.800 mensagens por núcleo e por segundo, o mesmo que o RabbitMQ); para onde ela vai em um nó (perf, 2026-10-30): a entrega de um `GET` (escolher, reabastecer a janela, aplicar, cerca de 25 %), o gravador do log de mensagens excluídas (cerca de 20 %), o JSON e o base64 dos corpos (cerca de 10 %) e o HTTP de cada requisição; em três nós, além disso, o trabalho entre nós por mensagem, já cortado pela D198 e pela D199. | Três nós: a CPU que cada nó gasta por mensagem entre nós (perf num nó de um cluster); baratear a entrega (escolher, aplicar e contar um `GET` numa só tomada do tópico; o log de mensagens excluídas sem índice aleatório por linha). Depois os workloads `backlog-1kb` e `failover-1kb` contra o RabbitMQ, e o NATS numa máquina cujo disco faça um fsync barato. |
| **PRB-091** | **Num notebook, três nós do Taba na taxa máxima levam a máquina inteira ao limite, e mais ou menos uma rodada em cinco a máquina virtual do Docker para por um segundo.** Medido em 2026-11-03 (`bench/run.sh`, Intel i7-10750H com 6 núcleos físicos e 12 threads, Docker Desktop com 12 núcleos): o plano de três nós distribui os 12 (6 para os nós, 5 para o executor do OMB, 1 para o HAProxy); na taxa máxima os nós do Taba usam 5,3 a 5,9 dos 6 núcleos e a CPU do Windows fica em cerca de 90 %, com amostras de 98 a 100 %. Então, às vezes, os três contêineres mostram CPU zero na mesma amostra, os canais entre os nós caem juntos e a taxa cai por 10 a 20 s (uma vez a 0,2 mil por segundo nos últimos 10 s de uma rodada). Não é o disco: cada nó grava cerca de 2 MB por segundo (12 escritas por segundo, `io.stat` do cgroup), com uma rajada de 18 MB por segundo por volta de 140 s; nem a memória (1,1 a 2 GB nos três nós); nem a limpeza do log de mensagens excluídas depois do [PRB-090](30-decisoes.md) (rodadas sem a limpeza param igual). O RabbitMQ usa cerca de 3 núcleos nas mesmas células e nunca leva a máquina até lá. | Deixar núcleos para o host no plano do `bench/run.sh` (distribuir no máximo os núcleos físicos menos um, ou avisar quando os contêineres pegam todos os núcleos lógicos) e rodar de novo as células de três nós; achar a rajada de escritas por volta de 140 s (o checkpoint do WAL do banco do tópico é o suspeito). Numa máquina com um núcleo por contêiner isso não deveria acontecer. |

## Backup em S3 (problemas e limites novos)

Achados ao implementar o plano do backup ([33-backup-s3.md](33-backup-s3.md)). Cada um tem o **efeito** e a **proposta**.

| Código | Efeito | Proposta |
|---|---|---|
| **PRB-053** | **O diário não é compactado.** Cada `backup.meta.interval` grava um diário por tópico e o bucket só os apaga junto com o tópico: a restauração lê todos, e a leitura cresce com o tempo | Um *snapshot* periódico por tópico (o estado de todas as mensagens vivas) que substitui os diários anteriores; a restauração lê o último snapshot e os diários depois dele |
| **PRB-054** | **Um segmento de um primário que deixou de sê-lo só é reaproveitado pelo `ttl`.** O herdeiro não tem a contagem de vivas do antigo, e as referências avisadas às réplicas não a trazem. O gestor apaga um segmento quando **todas** as mensagens passaram do `ttl` (padrão 14 dias); até lá o bucket guarda bytes mortos | Fazer o gestor calcular a vida do segmento pelos rodapés e pelos diários (nunca pela memória), com um cache dos rodapés |
| **PRB-055** | **A restauração lê cada segmento inteiro** (e todos os diários do tópico), em série: num bucket grande a partida do sobrevivente demora. A busca de mensagens perdidas (`recover_missing`) lê só rodapés e `Range`, mas também lista todo o bucket do tópico | Restaurar por tópico em paralelo e filtrar pelo anel já na leitura; restaurar só as mensagens de que o nó é responsável |
| **PRB-056** | **Uma definição removida enquanto o gestor estava fora do ar pode ressuscitar na restauração:** a lápide e a revogação saem da fila em memória do gestor se ele cai antes de gravá-las. A reconciliação periódica **só grava**, nunca apaga do bucket o que a memória não tem (apagar daria perda geral num nó que subiu vazio) | Gravar a lápide e a revogação num `outbox` durável no `_backup.db` |
| **PRB-057** | **A busca no bucket depois de uma exclusão por morte custa o tamanho do bucket do tópico** (listagem, diários inteiros, um rodapé por segmento) e roda em cada sobrevivente | Um índice leve de ids por segmento mantido pelo gestor |

Também ficam registrados como **limites aceitos** (cenários 2, 7, 8 e 10 de [33-backup-s3.md](33-backup-s3.md)): S3 fora só para um nó vivo, mensagem confirmada e consumida antes de `backup.delay` quando **todos** os nós caem, estado defasado pela janela do diário (consumidor idempotente), e S3 sem escrita condicional (a trava de restauração não é segura). A votação de exclusão **rejeitada** não é repetida sozinha (herdado do protocolo de votação; no backup o atraso até o batimento vencer deixa isso raro).

## Trabalho de servidor da TUI (problemas e limites novos)

Achados ao implementar D152 a D155 ([30-decisoes.md](30-decisoes.md)). Cada um tem o **efeito** e a **proposta**.

| Código | Efeito | Proposta |
|---|---|---|
| **PRB-058** | **Um prune não cobre um nó que está sincronizando, nem uma mensagem publicada enquanto ele corre.** Um nó sincronizando esvazia o que tem, mas os blocos que copia depois, ou os eventos que gravou, podem trazer mensagens de volta; uma mensagem publicada durante o prune pode sobreviver. Não foi exercitado em teste se o backup em S3 restaura uma mensagem esvaziada depois de um reinício | Fazer o nó sincronizando responder o prune com `503 cluster.node-syncing` (a pessoa repete quando ele estiver pronto), ou gravar o prune como evento do log de sincronização; acrescentar um caso de prune com o backup em S3 |
| **PRB-059** | **As estatísticas consolidadas são aproximações em dois campos, e o `/metrics/topics*` da API de operação continua a visão de um nó só** (achado A, em parte resolvido pela D156: o `/stats/topics…` da API de cliente junta o cluster). Os percentis de latência são o **máximo** dos nós (o percentil real do cluster exige os histogramas), e `groups` e o maior grupo são o máximo (um limite inferior; a condição de grupo ruidoso pode não ver um grupo espalhado entre nós); quem lê o percentil do cluster recebe um limite superior | Mandar os histogramas de latência e as listas de grupos entre os nós; ou fazer o `/metrics/topics*` da API de operação consolidar também |
| **PRB-061** | **Um nó que saiu por drain só é listado e endereçável enquanto o nó que recebe se lembra dele** (até 64, em memória): depois que o receptor reinicia, `GET /nodes` já não o mostra e `/nodes/{nodeId}/drain` responde `404`, então ele não pode ser devolvido pela API | Guardar os nós que saíram no banco do nó, ou derivá-los da lista de parada e dos batimentos do S3 |
| **PRB-063** | **A deduplicação da FIFO na liberação tem os limites da janela e do primário** ([07-cluster.md](07-cluster.md), seção 10.9): (a) usa as chaves de deduplicação que o primário ainda lembra, que vivem `fifo.dedup.window` (300 s) a partir do `id`; com `cluster.restore.grace` igual à janela, uma mensagem restaurada depois de `G` pode não achar mais a chave da publicação que ela repete; (b) a lista provisória está na memória do primário do grupo: se o primário muda durante a restauração, as publicações aceitas pelo antigo deixam de constar na lista e não são deduplicadas; (c) o gerador fica acima das marcas d'água que o nó viu, e uma publicação aceita antes dos manifestos serem anunciados pode receber um `id` abaixo da marca d'água de uma vida ainda não anunciada | (a) ampliar `fifo.dedup.window` enquanto o cluster restaura, ou restaurar as vidas antes do fim da janela; (b) reconstruir a lista a partir das mensagens com `id` acima da marca d'água quando um novo primário assume o grupo; (c) reter as publicações FIFO até a primeira consulta responder |
| **PRB-064** | **A partida a frio tem três limites** ([07-cluster.md](07-cluster.md), seção 10.5): (a) a eleição do que parte sozinho usa quem responde no momento; se dois nós se veem de modo assimétrico (um alcança o outro e não o contrário) ou o menor ID antigo responde tarde, dois partem sozinhos e formam clusters separados, que só o reencontro de grupos junta; (b) o nó que parte sozinho recua a data de início do log de excluídos à da vida anterior sem provar que nenhum nó da tabela antiga ficou de pé gravando no buraco (um nó que continuou de pé em outra partição pode ter exclusões que este cluster não vê, e a reentrega residual da seção 10.10 as cobre); (c) a oferta das definições do disco de um nó que **entra** vale pela versão, e a lápide só protege enquanto não expira (`TOMBSTONE_TTL`): uma definição que o cluster apagou há mais tempo que isso e que ainda está viva num disco volta ao cluster | (a) o desempate do reencontro de grupos; (b) conferir o `last_seen` das vidas dos nós presentes (se todos estavam parados no buraco, a data pode recuar); (c) aceitar o risco ou guardar as lápides por mais tempo que a ausência esperada de um nó |
| **PRB-065** | **A varredura do S3 tem dois limites** ([33-backup-s3.md](33-backup-s3.md), seção "Varredura na partida"): (a) o diário só registra a remoção depois do atraso do backup; uma mensagem confirmada nesse intervalo, cujo log se perdeu ou foi aparado (nó novo, log mais novo que a mensagem), volta da varredura: é *at-least-once*, e o consumidor precisa ser idempotente; (b) a varredura lê o rodapé de **todos** os segmentos de cada fila a cada partida com backup, e o custo cresce com o balde (proposta: indexar por faixa de `id` dos blocos do nó, ou limitar pelo `ttl`). |
| **PRB-066** | **A sondagem dos IPs antigos tem limites** ([07-cluster.md](07-cluster.md), seção 10.11): (a) passado o tempo (`cluster.restore.probe.timeout`), dois grupos que se encontrem depois **não** se juntam sozinhos: o operador reinicia o menor, que entra pelo join normal (proposta: continuar sondando num intervalo maior depois do tempo); (b) a completude é por **contagem** de membros ativos, então um cluster que o operador reduziu de propósito mostra `members-missing` até o tempo acabar; (c) o nó perdedor fica fora de serviço (entrando) durante o reencontro, e as chamadas de clientes a ele falham até ele voltar; (d) só o que o grupo perdedor já tinha em disco é restaurado: o que estava só em memória se perde, como em toda partida ([07-cluster.md](07-cluster.md), seção 10). |
| **PRB-067** | **Um reinício completo não leva as linhas de deduplicação das mensagens FIFO confirmadas** (achado quando os testes foram para o perfil de um nó): a restauração de uma vida só envia as mensagens que estavam vivas, então a linha curta que o ack deixa para a janela de deduplicação se perde, e o mesmo `deduplicationId` publicado depois do reinício é aceito de novo (`201` em vez de `200`). A chave de uma mensagem que estava viva continua deduplicando (proposta: enviar junto com a vida as linhas curtas que não expiraram, como faz a sincronização). |
| **PRB-068** | **No caminho do cluster, uma mensagem além do `ttl` ainda pode ser confirmada ou ter a invisibilidade alterada até o varredor removê-la** (ele roda a cada segundo, no máximo): `ack` e `visibility` conferem a mensagem no dono sem acertar a fila antes, ao contrário do caminho de um nó que havia antes. Achado quando os testes foram para o perfil de um nó; o teste agora espera o varredor (proposta: acertar a fila antes do passo de registro de `ack` e `visibility`). |
| **PRB-069** | **Enquanto um nó está em drain, um token comum não lê `GET /metrics` na porta de cliente.** Um nó em drain só valida o token raiz (os outros tokens são dados, e o nó conta por IP e repassa), e `/metrics` pede um token válido mas fica fora da recusa do drain, então só o token raiz lê ali as métricas de um nó em drain. A porta de operação (sem token) e o histórico que os coletores guardam não são afetados | Manter, já que a porta de operação é a porta dos coletores (D177), e documentar; alternativa: deixar `/metrics` aceitar qualquer token que o nó ainda lembre enquanto drena |
| **PRB-071** | **A permissão que uma rota exige só está na descrição.** Os documentos OpenAPI dizem `Permissão: admin` no texto, mas não num campo que um gerador ou um gateway leia (não há `x-required-permission`, e o esquema de segurança não tem escopos) | Acrescentar a extensão em cada operação, com um teste que a confira com o `need()` de `http/auth`, para os dois não diferirem |
| **PRB-072** | **Algumas respostas estão documentadas como objeto livre.** Os relatórios do backup em S3 (`/nodes/{nodeId}/backup`, `/cluster/backup`, as rotas de flush) e os `signals` do status de um nó são `object` sem campos, porque o servidor os monta com `json!`; um cliente gerado recebe um mapa sem tipo ali | Dar a cada um uma `struct` (ou um gêmeo de documentação conferido pelo `tests/openapi.rs`), como foi feito com os outros DTOs |
| **PRB-073** | **O `cargo audit` ignora o `RUSTSEC-2026-0387` (`crypto-bigint` 0.5.5, variação de tempo).** O crate vem do `aws-sigv4` 1.6.3 (o mais recente), que o backup em S3 usa, e nenhuma versão publicada evita o `crypto-bigint` antigo. Só o assinador SigV4a (ECDSA) alcança as operações afetadas, e o backup assina com SigV4 (HMAC), então o nó não está exposto; a exceção está em `.cargo/audit.toml` | Quando o `aws-sigv4` depender de `crypto-bigint` >= 0.7.6 (`cargo update -p aws-sigv4`), apagar a linha de `.cargo/audit.toml` e este item |

## Rodada de caos (problemas e limites novos)

Achados pela rodada de caos ([37-garantias.md](37-garantias.md)).

| Código | Efeito | Proposta |
|---|---|---|

**Padrão de `cluster.vote.min-voters` em clusters de 4 nós ou mais (D182).** O padrão (2) deixa cada metade de um cluster de 4 nós excluir a outra numa partição 2 + 2; as duas metades aceitam escritas e o perdedor se reagrupa quando elas se encontram (D181, nenhuma mensagem se perde). Uma maioria da tabela como padrão evitaria a divisão, ao custo de nenhuma escrita numa partição 2 + 2 (nenhuma metade tem maioria). Proposta: manter 2 (disponibilidade) e documentar a maioria para quem prefere consistência; a alternativa é uma maioria por padrão.

## Publicação com atraso (problemas e limites novos)

Achados ao acrescentar o `delaySeconds` ([12-entrega.md](12-entrega.md#publicação-com-atraso), D200).

| Código | Efeito | Proposta |
|---|---|---|
| **PRB-093** | **Uma mensagem atrasada é contada como *em processamento* até ser liberada.** O índice de entrega dá a uma mensagem com prazo no futuro o mesmo estado de uma entregue (`counts` a devolve como em processamento). Então as estatísticas do tópico (`invisibleMessages`) e os contadores por grupo do dono a incluem: um grupo que publica muitas mensagens atrasadas pesa mais na entrega justa (uma mensagem em processamento pesa 1, uma pronta `delivery.fair.ready-weight`, 0,1), e um consumidor que escala por `visibleMessages` vê menos mensagens do que haverá. O SQS tem um contador próprio para elas (`ApproximateNumberOfMessagesDelayed`) | Contar à parte, no índice e nas estatísticas, as mensagens com `deliveryCount` 0 e prazo no futuro, e deixá-las fora do tamanho do grupo. Só vale a pena se uma carga real publicar muitas mensagens atrasadas |

## Gateway para os SDKs da AWS (problemas e limites novos)

Achados ao acrescentar o gateway de SQS ([39-gateway.md](39-gateway.md), D201 a D206).

| Código | Efeito | Proposta |
|---|---|---|
| **PRB-094** | **Os padrões de uma fila (visibilidade, atraso, espera) são lidos da fila e ficam na memória por 2 segundos.** Uma mudança feita pela API nativa ou em outro nó é vista pelo gateway de um nó até 2 s depois: um `ReceiveMessage` sem `VisibilityTimeout` pode usar o padrão antigo, e um envio o atraso antigo da fila, nessa janela. Os 2 s existem porque ler a fila antes de todo envio e recebimento dobraria as chamadas | Manter enquanto ninguém reclamar. Se uma carga mudar esses atributos com frequência, invalidar a memória quando a definição mudar (o nó já enxerga as definições replicadas) |
| **PRB-095** | **`SetQueueAttributes`, `TagQueue` e `UntagQueue` leem as tags, alteram e gravam o mapa inteiro de volta** (o `PATCH /topics/{topic}` substitui `tags`). Duas dessas chamadas na mesma fila ao mesmo tempo podem perder uma das mudanças | Uma atualização condicional (uma versão da definição) ou uma junção de tags no `PATCH`. Só vale se uma aplicação marcar a mesma fila de vários lugares ao mesmo tempo |
| **PRB-096** | **Uma fila padrão do SQS e uma FIFO do mesmo nome-base não podem existir juntas, e uma fila de dead-letter serve uma origem só.** `orders` e `orders.fifo` são o tópico `orders` (D205), e o Taba tem uma fila de dead-letter por origem (D206). Uma aplicação que mantém uma fila padrão e uma FIFO com o mesmo nome-base, ou manda as dead letters de várias filas para uma só, recebe `QueueNameExists` ou `UnsupportedOperation` ao criá-las | Renomear uma delas. Uma demanda real pelo segundo caso exigiria que a fila de dead-letter fosse uma fila para a qual o Taba move as mensagens (uma mudança no Taba), não um alias |
| **PRB-097** | **A deduplicação de uma fila FIFO é por grupo e um grupo entrega uma mensagem por vez.** O SQS deduplica na fila toda por padrão, então o mesmo `MessageDeduplicationId` enviado a dois grupos é uma mensagem lá e duas no Taba; e o SQS entrega várias mensagens de um grupo num recebimento, o Taba uma. A ordem de uma fila FIFO também se perde na dead-letter dela, que não é FIFO no Taba | Documentado (doc 39). Deduplicação na fila toda seria uma mudança na fila FIFO do Taba; só vale se uma aplicação depender disso |
| **PRB-098** | **Um tópico e uma fila dividem o espaço de nomes.** Um tópico é um tópico do Taba, então um tópico `orders` do SNS e uma fila `orders` do SQS não podem existir juntos (`CreateTopic` ou `CreateQueue` num nome ocupado é recusado). A outra metade deste problema (uma assinatura alcançar toda fila cujo nome começa com ela) foi resolvida pela D257: uma assinatura agora é um alvo exato | Documentado (doc 39): nomear os tópicos à parte das filas. Fica enquanto tópicos e filas forem um espaço de nomes só |
| **PRB-100** | **Tópicos FIFO do SNS são recusados.** O distribuidor não é FIFO: copia cada publicação para as filas sem grupo e sem ordem, então um tópico `.fifo` (e `FifoTopic`, `MessageGroupId`, `MessageDeduplicationId` num tópico) daria à aplicação uma ordem e uma deduplicação que ela não teria | Recusado com um erro claro (doc 39). Um distribuidor FIFO seria uma mudança no Taba (copiar com o grupo e o id de deduplicação para filas FIFO); só vale com demanda real |

## Gateway AMQP 0-9-1 (problemas e limites novos)

Encontrados ao fazer o gateway AMQP 0-9-1 ([39-gateway.md](39-gateway.md#amqp-0-9-1), D249 a D264).

| Código | Efeito | Proposta |
|---|---|---|
| **PRB-115** | **As entregas empurradas (`basic.consume`) não contam no limite de taxa do consumo.** Declarações, publicações e `basic.get` são chamadas à API do cliente e passam pelo `ratelimit.*`; as entregas de um consumidor vêm do núcleo de stream (D262) e são limitadas só pelo prefetch e por `gateway.amqp.max-inflight` | Contar cada entrega do núcleo de stream no balde do token, com o crédito esperando fichas em vez de recusar |
| **PRB-116** | **Um token revogado mantém a conexão AMQP por até 30 segundos.** O token é conferido com `/auth/me` quando a conexão abre e de novo a cada 30 s (D251); nesse intervalo os canais abertos continuam publicando e consumindo | Documentado (doc 39). Um aviso de revogação que chegue aos gateways de todos os nós fecharia a conexão na hora |
| **PRB-117** | **O certificado do AMQPS é lido uma vez, na partida.** Um certificado renovado em `gateway.amqp.tls.cert-file` só é usado depois de reiniciar o nó (um rolling restart no Kubernetes) | Observar os arquivos e trocar o acceptor; enquanto isso, o TLS no balanceador (a recomendação da D251) não precisa de reinício |
| **PRB-119** | **Uma fila de dead-letter nomeada por `x-dead-letter-routing-key` precisa ser declarada antes da origem, e serve uma origem só.** O alias é resolvido quando a origem é declarada; declarar na outra ordem é `404` | Documentado (doc 39); o `check-amqp` avisa da ordem. Resolver o alias na primeira dead-letter tiraria a ordem |
| **PRB-120** | **As entregas de um consumidor não contam como uso de uma fila volátil.** O tempo ocioso de uma fila declarada com `x-expires` ou `auto-delete` (pelo menos 60 s) é contado pelas chamadas à API do cliente; uma fila só consumida por `basic.consume` por mais tempo que o ocioso pode ser apagada sob o consumidor | O núcleo de stream tocar a fila a cada retirada; até lá, declarar essas filas sem `x-expires` |
| **PRB-121** | **Os tetos de `gateway.amqp.*` são valores iniciais, não medidos** (`max-connections` 10000, `accept-rate` 200, `prefetch-max` 1000, `max-inflight` 10000, D252) | Medir com o sistema `taba-amqp` do benchmark ([38-benchmarks.md](38-benchmarks.md)) na máquina de referência e ajustar os padrões |
| **PRB-122** | **O envelope de mensagem e a nomeação do gateway da AWS não foram tornados comuns aos gateways.** `gateway/aws/envelope` e `gateway/aws/naming` servem SQS e SNS, e o gateway AMQP tem os seus (`tabaAmqp`, `amqp.name`); uma mensagem publicada pelo SQS e lida pelo AMQP chega com o envelope do SQS como corpo | Documentado (doc 39). Um envelope comum (atributos e headers) é uma decisão do gateway MQTT, que vai precisar dele também |
| **PRB-123** | **Os frameworks sobre os clients AMQP (Spring AMQP, MassTransit, Celery) não estão na suíte de contrato de broker.** A suíte roda os próprios clients; o que um framework declara por conta própria (argumentos, exchanges, bindings, headers por mensagem) não foi registrado, então um framework pode declarar algo que o gateway recusa | Acrescentar `frameworks/amqp/` ao `connectors/gateway-contract-broker` com um teste curto por framework, no RabbitMQ e no Taba; enquanto isso, o `check-amqp` nas definições que a aplicação criou no RabbitMQ mostra isso |

## Declarar um tópico (problemas e limites novos)

Achados ao implementar o `PUT /topics/{topic}` e o `DELETE ?ifEmpty=true` ([16-api-cliente.md](16-api-cliente.md#criar-ou-atualizar-um-tópico-put-topicstopic), D210, D214 a D216).

| Código | Efeito | Proposta |
|---|---|---|
| **PRB-103** | **O vazio do `recreate=if-empty` e do `DELETE ?ifEmpty=true` é de melhor esforço, e uma recriação não é contínua.** O nó que recebe a chamada conta as mensagens de todos os nós e só depois pede a remoção ao dono; uma publicação que chega nesse meio-tempo se perde com o tópico. Entre a remoção e a criação de uma recriação, uma publicação ou um consumo pode receber `404 topic.not-found`, e o `id` muda. Se a criação falhar depois da remoção, o tópico fica removido até o `PUT` ser repetido | Documentado, com a receita da fila nova para uma troca sem perda. Segurar as publicações do tópico durante a contagem exigiria um bloqueio que o cluster não tem hoje; só vale com um caso real |
| **PRB-104** | **Durante uma atualização gradual, um `PUT` pode falhar.** O cluster roda uma versão só do Taba (D214); um `PUT` que chega a um nó já atualizado cujo dono da definição ainda roda a versão anterior é recusado pelo dono, que não conhece a operação `upsert` | Repetir quando todos os nós estiverem atualizados (as ferramentas de IaC repetem sozinhas na execução seguinte). Se as atualizações precisarem, cair para `create`/`update` quando o dono recusar o `upsert` |
| **PRB-105** | **O `200` do `PUT` não diz se algo mudou** ("alterado" e "igual" são a mesma resposta), então um conector informa `updated` nos dois casos e o `taba-cli` não consegue imprimir `unchanged`. O dono sabe (o `outcome` da resposta entre nós e o log `info` dizem `unchanged`) | Um cabeçalho de resposta (`Taba-Topic-Outcome`) se uma ferramenta de IaC precisar mostrar a diferença |

## Provider Terraform e OpenTofu (problemas e limites novos)

Achados ao implementar o provider ([40-terraform.md](40-terraform.md), D211, D218 a D221).

| Código | Efeito | Proposta |
|---|---|---|
| **PRB-106** | **A adoção de um token pelo `create_or_update` não é atômica.** É uma lista por nome e depois um `PATCH` do lado do cliente, então dois `apply` ao mesmo tempo, com o token ausente, criam os dois: dois tokens com o mesmo nome, e o `apply` seguinte acusa a ambiguidade. Os tópicos não têm isso (o `PUT` é decidido pelo dono) | Aceito para IaC (um estado por recurso). Um upsert de tokens no servidor exigiria nome único, que a API não tem |
| **PRB-107** | **Depois de uma resposta de criação perdida, o provider pode revogar um token que outra pessoa criou.** Num `503 cluster.quorum-unavailable` do `POST /tokens`, o órfão é o token igual (nome, permissões, prefixos) que não estava na lista feita antes da chamada; um token igual criado por outro cliente entre essa lista e o `503` seria revogado no lugar dele. Com dois candidatos ou mais nada é revogado | Documentado ([16-api-cliente.md](16-api-cliente.md#tokens)). Um id de requisição que o servidor guardasse com o token (uma chave de idempotência no `POST /tokens`) tiraria a adivinhação |
| **PRB-109** | **Só o conector Go administra tokens**, então o cenário de contrato dos conectores (`connectors/contract/scenarios/`) não cobre `/tokens`, e os outros sete conectores não criam um token | Quando um segundo conector precisar (o provider Pulumi usa o do Terraform), pôr as cinco chamadas em todos os conectores e um cenário de contrato com a autenticação ligada |

## Provider Pulumi (problemas e limites novos)

Achados ao implementar o provider ([41-pulumi.md](41-pulumi.md), D212, D213, D222).

| Código | Efeito | Proposta |
|---|---|---|
| **PRB-110** | **Parte do provider Pulumi não é provada por um programa.** Os SDKs .NET e Go são só compilados (`test.sh acc`), e nenhum programa nessas linguagens roda `up` e `preview`; e o job `verify` final do `release.yml` não instala nenhum dos pacotes publicados (o do npm é conferido pelo `pulumi-npm`, os do PyPI e do NuGet não são). Os casos `UC-IAC-025`, `026` e `030` a `034` são cobertos por scripts de shell, que o `uc_coverage` não lê | Um programa mínimo em cada linguagem em `examples/` e um passo no `verify` que instala os três pacotes publicados e roda `pulumi preview`. Levar os cenários para um executor de testes que o `uc_coverage` leia tiraria os casos do [26b](26b-casos-de-uso-planejados.md) |

## Chart Helm sem disco permanente (problemas e limites novos)

Achados ao acrescentar o `emptyDir` ao chart ([34-chart-helm.md](34-chart-helm.md#sem-disco-permanente), D225).

| Código | Efeito | Proposta |
|---|---|---|
| **PRB-112** | **Com `emptyDir`, o nó mede o disco da máquina, não o limite do volume.** O uso do disco (`backup.disk.*`, `stats.disk.free-min`, `taba_storage_disk_free_bytes`) vem do sistema de arquivos de `storage.dir`, que num `emptyDir` é o disco da máquina, compartilhado com outros pods. Com `persistence.emptyDir.sizeLimit`, o kubelet despeja o pod que passa do limite antes de a evicção do backup agir; sem ele, o nó pode encher o disco da máquina | Uma chave do nó com a capacidade do volume (por exemplo `storage.capacity`), que o chart preencheria com o `sizeLimit` e que substituiria o sistema de arquivos no cálculo do uso. Até lá: `memory.limit` para manter o backlog em memória, `sizeLimit` com folga e alerta de disco na máquina |

## Site da documentação (problemas e limites novos)

Achados ao montar o site ([24-convencoes.md](24-convencoes.md#site-da-documentação), D266 a D274).

| Código | Efeito | Proposta |
|---|---|---|
| **PRB-124** | **Os tutoriais não têm cartões de caso de uso.** Os programas dos tutoriais 47 a 51 rodam contra um nó (`connectors/examples/run.sh`) e as páginas são conferidas contra eles, mas nenhum cartão `UC-…` os descreve e nenhum teste cita um, então o placar do `uc_coverage` não os conta. Uma linha `# UC:` em cada programa também apareceria no tutorial que o leitor copia | Um cartão por tutorial, numa área nova de casos de uso, citado por uma linha do `run.sh`, com o `uc_coverage` lendo também os `.sh` de `connectors/examples/` |
| **PRB-125** | **O site roda o VitePress 1.6.4 sobre um Vite com que ele não foi lançado.** O VitePress 1.x pede o Vite 5, cuja última versão tem avisos abertos (`esbuild` e `vite`, todos do servidor de desenvolvimento); o `site/package.json` força o Vite 6.4.6 por `overrides`, que não tem nenhum. O build, o `npm run dev`, a troca de idioma e as abas de código foram conferidos com ele, mas uma atualização do VitePress pode não aceitá-lo | Tirar o `overrides` quando sair um VitePress 2 final (o `next` é `2.0.0-alpha`, sobre o Vite 8), e conferir então no navegador o build, a troca de idioma e as abas de código |

## Tópicos do tipo stream (problemas e limites novos)

Achados ao planejar e construir as cinco primeiras fases do tipo stream ([53-streams.md](53-streams.md), D287 a D309). O que ainda falta construir está no [roadmap](32-roadmap.md).

| Código | Efeito | Proposta |
|---|---|---|
| **PRB-130** | **Log grande e reinício.** Um nó que volta com o mesmo disco mantém suas partições e copia só o que falta, mas um nó que volta com o disco vazio copia de novo cada partição que possui, dos primários, todas ao mesmo tempo | Um teste medido com um log de 1 GB do que trafega entre os nós; os limites da PRB-131 para a cópia |
| **PRB-131** | **Cada nó que entra move cerca de 1/N das partições**, e a cópia disputa disco e rede com os clientes: a tomada de liderança e o fetch não têm limite de taxa | Um limite de cópia (`stream.replica.catch-up.*`), medido com o benchmark |
| **PRB-132** | **Uma chave muito usada concentra a carga numa partição e num nó** | Igual ao Kafka; uma taxa por partição entre as métricas |
| **PRB-133** | **O cache de páginas do sistema operacional fica fora do `memory.limit`**: os segmentos são lidos por ele | Dimensionamento escrito na documentação do chart e da configuração |
| **PRB-134** | **Com `acks=leader` ou `none`, um registro respondido some se o primário cair antes de uma réplica buscá-lo** | Escolha do produtor; os docs 11 e 37 devem dizer que um consumidor nunca o leu (só registros confirmados são lidos) |
| **PRB-135** | **Primários pelo hash do anel: com poucas partições, um nó pode liderar mais que os outros** (3 partições em 3 nós: uma em cada em só 22 % dos anéis) | Medido no benchmark; a documentação recomenda mais partições que nós; revisto se o benchmark mostrar o gargalo |
| **PRB-136** | **Um primário novo copia antes de liderar, então as escritas nas suas partições esperam durante a cópia (D290 não seguida).** O plano (D290) mantinha o dono anterior liderando até o novo alcançar como réplica atrasada. A implementação copia do nó mais adiantado antes da primeira escrita (`engine/log/takeover.rs`); uma escrita que espera mais que `write.commit-timeout` é `503 stream.primary-unavailable` com `Retry-After`. Com partições grandes, uma entrada segura as escritas pelo tempo da cópia | **A D290 continua aberta**: manter o dono anterior liderando (o anel precisaria de um passo "líder até ficar pronto" por partição), ou manter a cópia e torná-la rápida (PRB-130, PRB-131). Decidir com o benchmark de uma entrada sob carga |
| **PRB-137** | **O fetch entre nós trafega como JSON com base64** (`POST /cluster/streams/fetch`): um terço a mais de bytes e uma codificação por lote | Um corpo binário (os lotes como estão em disco, com um cabeçalho pequeno), medido com o benchmark |
| **PRB-138** | **As estatísticas e as métricas de tópico tratam um stream como distribuidor.** `GET /stats/topics` e as métricas de tópico contam um tópico sem fila como distribuidor, sem contadores; `GET /topics/{topic}/groups` responde que um distribuidor não tem grupos. O stream tem métricas próprias (`taba.stream.*`) e `GET /topics/{topic}/partitions` | Os contadores do stream (fim, confirmado, atraso dos grupos) em `/stats/topics` e uma resposta própria na rota de grupos |
| **PRB-139** | **As pastas de um stream apagado enquanto um nó estava fora ficam no disco desse nó**, e não há teste de partida a frio do cluster inteiro com streams | Limpar, na partida do nó, as pastas cujo id de tópico não está nas definições; um teste de partida a frio em `tests/stream_cluster.rs` |
| **PRB-149** | **O bucket de um stream compactado guarda todas as versões.** A compactação só roda nos discos: o que o bucket recebeu fica lá (um stream só `compact` nunca apaga um objeto), então o bucket cresce a cada escrita, e uma restauração traz as versões antigas de volta até a próxima passagem local | Compactar também no bucket: o primário reescreve os objetos antigos a partir dos segmentos compactados e apaga os que eles substituem |
| **PRB-150** | **Os campos novos do stream só estão na API e no gateway Kafka.** Os conectores, o `taba-cli`, o conector Go, o Terraform e o Pulumi não definem `cleanupPolicy`, `localTtl` nem `localMaxBytes`, nem publicam um tombstone pelo nome | Incluir junto com as operações de stream dos outros conectores (fase 10), gerando de novo a documentação do provider e os SDKs do Pulumi |
| **PRB-155** | **Seis conectores não têm as operações de stream.** Java, Node.js, Python, Go (registros), PHP e Ruby não leem por offset nem usam grupos de um stream; o driver OMB do Taba não mede o stream pela API nativa (o stream é medido pelo gateway Kafka) | Escrever as operações sobre o cenário `connectors/contract/scenarios/stream.scn`, um conector por vez, com os campos da PRB-150; depois o modo stream do driver em `connectors/omb` |
| **PRB-156** | **A latência de um stream em três nós é alta pelo gateway Kafka.** A 10.000 msg/s de 1 KB o p50 / p99 foi de 121 / 586 ms contra 10 / 99 ms do Kafka, e no fan-out 84 / 330 ms contra 24 / 91 ms; numa execução de 1 minuto sem aquecimento, no mesmo dia, o p50 tinha sido 3 ms e o p99 325 ms ([38-benchmarks.md](38-benchmarks.md#pelo-gateway-kafka)). Causa não identificada; candidatas: o fetch entre nós (PRB-137), os primários desiguais (PRB-135), o salto pelo HAProxy | Medir com `bench/profile.sh` num cluster a 10.000 msg/s e repetir com 3 rodadas, antes de mudar algo |
| **PRB-157** | **O benchmark às vezes não registra o início da fase medida** (`raw/<célula>.t0` vazio, em 3 das 5 células de três nós do `taba-kafka`), e o relatório mostra a CPU e a memória como `n/d` | Ver em `bench_wait_measure_start` (`bench/lib.sh`) por que o marcador do log não é achado |
| **PRB-151** | **Uma leitura do bucket baixa o objeto inteiro** (até `backup.segment.max-bytes`), e o nó guarda só os quatro últimos: muitos leitores em offsets antigos diferentes baixam os mesmos objetos várias vezes | Leitura por `Range` com um índice pequeno por objeto, ou um cache com tamanho na configuração, medido no benchmark |
| **PRB-152** | **Uma partição escrita de novo com o S3 fora, depois de perdidas todas as cópias.** Sem uma restauração, um nó a lidera com o que o cluster tem (nada) quando o S3 está sabidamente fora; quando o S3 volta, o bucket tem registros mais velhos nos mesmos offsets, e os novos abaixo do fim dele nunca são enviados | Restaurar com o S3 no ar (o que a restauração automática faz). Uma proposta: guardar o fim do bucket no cluster e recusar liderar abaixo dele enquanto o S3 não responder |

## Gateway Kafka (problemas e limites novos)

Encontrados ao construir o gateway Kafka ([39-gateway.md](39-gateway.md#kafka), D321 a D325).

| Código | Efeito | Proposta |
|---|---|---|
| **PRB-143** | **Sem sessões de fetch e sem versões flexíveis** (KIP-227, KIP-482). Todo `Fetch` nomeia todas as partições e recebe todas de volta, e as versões são as anteriores à codificação flexível: um consumidor de muitas partições manda mais bytes por pedido do que com o Kafka | Sessões de fetch e as versões flexíveis de Produce e Fetch, medidas com o OMB (fase 10) |
| **PRB-144** | **Um heartbeat por outro nó é um rebalanceamento.** Os membros de um grupo Kafka são conhecidos no nó que recebeu o `JoinGroup`; um client cuja conexão com o coordenador reabre pelo balanceador em outro nó recebe `UNKNOWN_MEMBER_ID` e entra de novo. Nada se perde, mas um balanceador que muda as conexões com frequência faz os grupos rebalancearem com frequência | Guardar os membros Kafka no grupo do motor de streams (no primário da partição 0, como os membros nativos), para qualquer nó responder um heartbeat |
| **PRB-145** | **As APIs de administração e de monitoramento não são atendidas**: `DescribeGroups`, `ListGroups`, `DescribeConfigs`, `AlterConfigs`, `DeleteRecords`, `OffsetForLeaderEpoch`, `DescribeCluster`, as APIs de ACL e de cota. O `kafka-consumer-groups.sh`, o `kafka-configs.sh` e os consoles que as usam não funcionam; o `taba-cli topic partitions` mostra os grupos | Primeiro as APIs de grupos (a partir de `partition_info`), depois o `DescribeConfigs` a partir dos campos do stream |
| **PRB-146** | **Um commit de um membro Kafka encerra as concessões dos membros nativos do mesmo grupo** naquela partição: o `OffsetCommit` grava o offset pelo reset do grupo. Um grupo dividido entre consumidores Kafka e HTTP vê o membro HTTP ler de novo a partir do offset confirmado | Uma rota de commit do motor que move o offset confirmado sem encerrar as concessões |
| **PRB-147** | **Um client Kafka não produz num distribuidor** (D303): o `Metadata` mostra só streams, então um distribuidor que alcança vários streams não é um tópico do Kafka | Mostrar um distribuidor cujos alvos são todos streams como um tópico com as partições de um alvo, e mandar o lote para cada alvo |
| **PRB-148** | **Cada consumidor AMQP de uma fila stream é um leitor próprio** que consulta a API de cliente: cada leitura conta no limite de taxa do token, `x-stream-offset: last` começa no último registro (no RabbitMQ, no último bloco) e o `queue.declare-ok` responde zero mensagens | Dar ao motor de stream uma sessão com entrega empurrada, como a das filas, e contar os registros |

## Monitoramento dos gateways (problemas e limites novos)

Encontrados ao dar aos gateways um status próprio ([39-gateway.md](39-gateway.md#monitoramento)): eles agora contam, por protocolo, as conexões (AMQP e Kafka) e as chamadas que fazem à API do cliente.

| Código | Efeito | Proposta |
|---|---|---|
| **PRB-162** | **O gateway não conta mensagens.** O que um protocolo tem são as conexões, as chamadas à API do cliente e as falhas; uma chamada que entrega uma mensagem e uma que entrega cem contam igual, então o status não consegue dizer quanto tráfego cada gateway carrega. Contar mensagens pede um gancho em cada protocolo (`basic.publish`/`basic.deliver` do AMQP, `Produce`/`Fetch` do Kafka, a publicação do SQS e do SNS) | Contá-las onde o gancho for barato e acrescentar `messagesIn`/`messagesOut` ao `GET /nodes/{nodeId}/gateways`; hoje o campo fica de fora em vez de responder um zero que não é verdade |

## Streams na TUI (problemas e limites novos)

Encontrados ao ensinar o stream à interface em tela cheia ([20b-cli-ui.md](20b-cli-ui.md#mensagens-de-um-stream), D332 a D337, D343 a D347).

| Código | Efeito | Proposta |
|---|---|---|
| **PRB-159** | **Um valor de cabeçalho com quebra de linha não pode ser digitado.** Os cabeçalhos de um registro são editados numa área de um `nome=valor` por linha (D337), então um valor com quebra de linha não cabe; a API o aceita | Raro; use `taba-cli publish --header`, ou ponha o valor no corpo. Se for preciso, um escape (`\n`) na área |
| **PRB-160** | **A TUI só faz leituras simples de um stream** (D333): partição e offset, sem mover nada. Ler como grupo de consumidores (membros, empréstimos, geração, commit cumulativo) não está na interface | O `taba-cli consume --consumer-group` faz isso. Para inspecionar, a tela mostra um grupo como referência e o move (D345, D347); uma leitura como membro, com o commit do que foi lido, tomaria partições dos consumidores de verdade do grupo, então, se vier, deve ser um grupo próprio, nunca o de uma aplicação |

## 1. Sem bloqueio

Podem ser respondidas **agora**, em qualquer ordem: não dependem de outra pergunta nem de etapa.

### D68

- **Estado:** `[~]` parcial · **Tipo:** dúvida de design

**Versões-base dos conectores (as demais linguagens): confirmar a tabela.** As do **C#** (.NET Framework 4.6.1 e .NET 5) e do **Java 11, Python 3.9 e Node.js 18** estão decididas (D68.1, D68.2), e também Go 1.7, PHP 5.6 e Ruby 2.1 (D68.3). A "versão-base" é a versão mais antiga de cada linguagem que o conector aceita rodar. Em vez de escolher cada uma no olho, a proposta é uma regra só, derivada do que já foi decidido: a base é a **mais antiga** que (1) fala TLS 1.2 ou superior (D69), (2) tem cliente HTTP com `PATCH` (D72) e, onde a linguagem tem assíncrono, o usa (D71). A tabela que sai da regra está em [21-conectores.md](21-conectores.md), seção 18.10.1: **C89 com `libcurl` 7.34, C++03 e Rust 1.70** para as linguagens ainda por fazer (PHP 5.6, Ruby 2.1 e Go 1.7 estão feitos, D68.3) (a regra dava Python 2.7.9/3.4.3 e Node 0.12, e o Java 11 deixa o **Java 8** de fora só por causa do `PATCH`; a D68.2 subiu o Python e o Node.js). A pergunta é: **a regra e a tabela estão certas para as linguagens ainda por fazer?** A mesma dúvida do Python e do Node.js vale para o C89 e o C++03: uma base antiga proíbe os idiomas que as pessoas daquela linguagem esperam. O Rust 1.70 é uma estimativa a fechar no protótipo.

### D70

- **Estado:** `[~]` parcial · **Tipo:** dúvida de design

**Publicação dos conectores.** Já decidido: o lugar de cada um (a regra "mais popular e gratuito"). Falta:
  - **D70.1.** O **nome da organização** e os identificadores de pacote em cada registro: Maven *groupId* (que exige um domínio ou uma organização verificada), NuGet, PyPI, Packagist, RubyGems, npm, crates.io e o caminho do módulo Go (que é o do repositório). (Decidido para o Maven: `io.github.rafaelpontani`, verificado pela conta do GitHub, D242.)
  - **D70.2.** O **PHP** (Packagist exige o `composer.json` na raiz) sai de um **espelho somente leitura** por `git subtree split`? E as versões dos conectores são **independentes** da do servidor, como proposto (SemVer próprio, declarando a versão do contrato)? (Decidido para os conectores que estão num registro: C#, Rust, Node.js, Python, Ruby, Java e Go levam a versão da release, D229, D230, D231, D232, D242.)

### D75

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**Drain pedido pela API que estoura `drain.timeout`.** Hoje o nó fica em `draining` (log `error`, sem a marca do save) até alguém chamar `DELETE /node/drain`; o texto de [07-cluster.md](07-cluster.md) (seção 6.10) só diz o que acontece com o drain por sinal (encerra mesmo assim). A proposta é manter assim e dizer isso em 6.10; a alternativa é o nó voltar sozinho a `active`. Origem: o drain pedido pela API não estava no texto de 6.10. Problema ligado, **PRB-004** (lógica, `cluster/drain`): O drain pedido pela API que estoura o prazo (ou tem erro de disco) fica em `draining` sem terminar nem voltar. Efeito: O nó fica fora da rotação sem a marca do save, esperando um `DELETE` do operador.

### D76

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**`operations.allowed-ips` e os health checks.** O [22-configuracao.md](22-configuracao.md) manda filtrar `/health/*` junto com o resto, mas o `kubelet` e o balanceador chamam `/health/live` e `/health/ready` de IPs que o operador raramente lista. Perguntas: **D76.1** `/health/live` e `/health/ready` ficam **fora** do filtro (proposta, pois só dizem "vivo" e "pronto")? **D76.2** Se ficarem dentro, o `403` é `ErrorResponse` (como hoje) ou `HealthResponse`, já que [06b](17-api-operacao.md) diz que essas duas rotas nunca devolvem `ErrorResponse`? Problema ligado, **PRB-006** (definição, `http/operations`): O `allowed-ips` filtra também `/health/live` e `/health/ready`, e o `403` sai como `ErrorResponse`, contra o que o 06b diz dessas rotas. Efeito: O orquestrador pode ler `403` como nó doente.

### D77

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**`Retry-After` do `503` do drain.** Hoje fixo em 5 s. Proposta: manter fixo (o cliente só precisa esperar o balanceador tirar o nó); a alternativa é um parâmetro.

### D80

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**Nome de tópico e nomes reservados do Windows.** O nome do tópico vira nome de pasta ([06a](16-api-cliente.md)), e `con`, `nul`, `aux`, `com1`... não podem ser pasta no Windows. Proposta: a pasta ganha o prefixo `_` quando o nome (sem maiúsculas) é reservado; a alternativa é proibir esses nomes de tópico. Problema ligado, **PRB-008** (limite, `storage/messages`): Nome de tópico igual a um nome reservado do Windows (`con`, `nul`...) não vira pasta. Efeito: Publicar nesse tópico no Windows dá erro de disco (`500`).

### D84

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**Padrões do rate limit.** O [22-configuracao.md](22-configuracao.md) deixa `ratelimit.publish.rps`, `consume.rps`, `admin.rps` e `burst` como "A definir" (só `ops.rps` tem sugestão, 2). Sem valor, o nó hoje **não limita** a categoria. Proposta: manter sem limite por padrão (quem instala escolhe), e só sugerir valores na documentação; a alternativa é um padrão generoso (por exemplo 1000 rps de publicação e consumo, 20 de administração).

### D87

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**O teto `topics.volatile.max-count` vale para o `POST /topics`?** Hoje só o `autoCreate` é barrado (é o que o [22-configuracao.md](22-configuracao.md) diz), mas uma fila volátil criada por `POST /topics` já entra na conta, então o `autoCreate` pode ser recusado por causa delas. Proposta: manter só o `autoCreate` barrado (quem usa `POST` é o operador, que sabe o que faz).

### D89

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**Teto do mapa de deduplicação da FIFO.** `fifo.dedup.index.max-entries` está "A definir" em [22-configuracao.md](22-configuracao.md). Pergunta: qual o padrão e o que fazer ao atingir? A proposta é um teto por tópico (por exemplo 1.000.000 de chaves) e, atingido, **recusar a publicação nova** com `503` e `Retry-After` (em vez de esquecer chaves da janela e duplicar em silêncio); a alternativa é descartar as mais antigas e registrar `warn`. Problema ligado, **PRB-022** (limite, `engine/messages`): O mapa de deduplicação da FIFO guarda uma entrada por publicação da janela e não tem teto (`fifo.dedup.index.max-entries` está "A definir"). Efeito: Com chaves únicas por mensagem, a memória cresce com a vazão × 300 s; uma rajada de milhões enche o mapa.

### D90

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**Padrões dos limiares das condições.** [22-configuracao.md](22-configuracao.md) deixa "A definir" `stats.topics.backlog.depth`, `backlog.age`, `stalled-after`, `idle-after`, `group-stalled-deliveries`, `stats.disk.free-min` e `stats.topics.cache-ttl`. Hoje, sem valor, a condição **não dispara** (e o cache não existe). Pergunta: quais os padrões, e a condição deve vir ligada? A proposta: `backlog.depth` 10000, `backlog.age` 15 min, `stalled-after` 5 min, `idle-after` 1 h, `group-stalled-deliveries` 5 (a sugestão do doc), `stats.disk.free-min` 1 GiB e `cache-ttl` 5 s. Junto: `memory-pressure` hoje é `diskMessages > memoryMessages` (o doc 11 diz ">>"); aceitar essa definição ou usar uma razão (por exemplo, o dobro)? Problema ligado, **PRB-023** (risco, `engine/messages`): Um grupo FIFO preso numa mensagem que ninguém confirma (consumidor que cai a cada tentativa) só sai pelo `maxDeliveries` ou pelo `ttl`; sem eles, o grupo para para sempre. A condição `group-stalled` existe desde a etapa 12, mas só dispara com `stats.topics.group-stalled-deliveries`, que está sem valor. Efeito: O backlog do grupo cresce sem aviso enquanto o limite não for definido.

### D91

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**Métricas de tópico em `/metrics`.** (a) `telemetry.topics.max-topics` está "A definir"; hoje vale 1000 no modo `per-topic`. (b) No `per-topic` as séries levam só as tags de `telemetry.topics.group-by-tags` (o doc diz "mais as tags", sem dizer quais): conferir. (c) `taba.topic.condition` só sai no `per-topic`; no `by-tags` a proposta é não emitir. Pergunta: confirma esses três?

### D93

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**Posição, bloco e primeiro nó.** O [doc 05](06-anel-e-replicacao.md) (seção 7.1) não dizia como se calcula a posição no anel nem o que é o `{id}` de um bloco. A implementação usou: posição = os 8 primeiros bytes do SHA-256 da chave; nó virtual `<nodeId>#<i>`; bloco = o arco que termina num nó virtual, com `{id}` = a posição dele em 16 dígitos hexadecimais; réplicas = os nós físicos seguintes no anel. E o nó com `cluster.first-node` começa sozinho só quando a listagem não tem **nenhuma resposta de rede**. Pergunta: confirma? A alternativa para o bloco é um número fixo de faixas iguais do espaço de hash (por exemplo 4096), independente dos nós, o que daria blocos estáveis quando o cluster muda (a sincronização trabalharia por faixa fixa, não por arco que se parte).

### D96

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**Quem fixa o prazo do `PUT visibility` e do ack, e o prazo do repasse.** **D96.1** O [doc 06c](18-api-cluster.md) diz que o coordenador da invisibilidade é sempre o dono da entrega, para o relógio que fixa `invisibleUntil` ser o dele. No `GET` e no `take` isso vale; no `PUT` e no ack quem coordena é o nó que recebeu a chamada, com o relógio dele (o dono não sabe quem recebeu). Proposta: aceitar (a diferença de relógio entre nós já é aceita no at-least-once, doc 14, seção 13.3); a alternativa é repassar o `PUT` ao primário. **D96.2** O repasse tem prazo fixo de 60 s no código. Proposta: um parâmetro `cluster.forward.timeout` com esse padrão. Problema ligado, **PRB-034** (limite, `cluster/replication/forward`): O prazo do repasse é fixo (60 s) e o `502`/`504` depois de enviado o corpo (UC-MSG-017) não tem teste. Efeito: Sem como ajustar o prazo nem provar o comportamento de um destino mudo.

### D99

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**O voto quando o candidato avisou que entrou em falha.** O `vote-remove` responde `yes` a quem não alcança o candidato; mas um nó em `failed` está vivo e o canal com ele segue de pé, então todo votante respondia `no` e o [doc 05](07-cluster.md) (seção 7.3) não se cumpria ("os demais ficam liberados para votar o desregistro dele"). Implementado: com `reason: node-failed`, o votante responde `yes` se o canal dele recebeu o `node-state failed` do candidato; senão confere se o alcança. Pergunta: o aviso deve ser conferido assim, ou o `VoteRequest` deve levar a prova (o estado que o abridor viu)?

### D102

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**`quorumAvailable` e `quorum-lost`.** O [doc 11](13-observabilidade.md) diz "menos nós saudáveis que o mínimo de votantes" e não diz de quem é o ponto de vista nem o que acontece com um cluster de um nó. Implementado (provisório): cada nó conta a si mesmo e os pares com o canal conectado, e o mínimo vale `min(cluster.vote.min-voters, membros)`, para o primeiro nó de um cluster novo não sair em `quorum-lost`. Em `scope=cluster` o `quorumAvailable` do resumo é o E dos nós que responderam. Pergunta: aceita? Alternativa: contar também os nós que não responderam à consulta do `/health/cluster`.

### D109

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**Constantes do canal que não são parâmetros.** Fixas no código: o aviso expira na fila de saída em 10 s (`NOTIFY_TTL`); 3 respostas `not-member` seguidas bastam para conferir se o nó foi excluído (`EXCLUDED_AFTER`); a chamada do canal tem prazo de `2 × cluster.channel.keepalive.interval` (mínimo de 500 ms), que é também o "tempo sem sinal" que derruba o canal. Pergunta: viram parâmetros (`cluster.channel.notify-ttl` etc.) ou ficam fixos e documentados?

### D113

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**O recibo da FIFO carrega a posição do grupo.** O ack e a alteração da invisibilidade chegam a qualquer nó, que só tem o `id` e o `receiptToken`, mas o bloco de uma mensagem FIFO vem do grupo (que o doc 17 não diz como achar). Implementado (provisório): `receiptToken = {posição}-{guid}` só na FIFO. Pergunta: aceita? Alternativa: pôr o `groupId` como parâmetro do ack e da alteração (muda a API de cliente).

### D114

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**O que `delivery.get.max-attempts` conta e o padrão.** O [doc 13](12-entrega.md) (seção 12.2) diz que o número de falhas toleradas por `GET` é limitado por ele, sem valor. Implementado (provisório): conta cada mensagem cujo registro de invisibilidade não fechou (já depois das repetições de `write.retry.*`); o `GET` segue para o próximo ID da lista, sem esperar, até **3** falhas; vale em cada nó que entrega, então o `GET` que também pede mensagens a outros nós (`take`) pode somar até 3 falhas por nó. Esgotado, vale UC-CNS-020 (devolve o que capturou) ou UC-CNS-021 (`503`). Pergunta: o padrão é 3? O teto deveria ser do `GET` inteiro, e não por nó?

### D115

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**Padrões do gestor das voláteis e a consulta de ociosidade.** O [doc 10](22-configuracao.md) deixava `topics.volatile.idle-check.retry-interval` (sugestão 30 s) e `topics.volatile.takeover.jitter` sem valor. Implementado (provisório): 30 s e 2 s. O espalhamento é um atraso estável por fila (o hash do `id` módulo a janela), não sorteado, e a primeira consulta de uma fila que o nó passa a gerenciar acontece nesse atraso depois de ela aparecer no conjunto dele. `idleSeconds` é um inteiro (segundos cheios, arredondado para baixo, o que só pode adiar a exclusão), e o gestor também limita a ociosidade pela idade da fila (`agora − createdAt`), porque um nó sem registro de `GET` responde o tempo desde que subiu. Pergunta: aceita?

### PRB-005

- **Estado:** problema · **Tipo:** definição

(definição, `http (drain)`): No drain o nó recusa **toda** chamada de cliente, inclusive o ack e o `PUT visibility`. Sem outro nó para repassar, o consumidor não confirma o que já recebeu. Efeito: A mensagem entregue volta a ficar pronta quando a invisibilidade vence (duplicata) se o nó seguir em drain por mais que o `visibilityTimeout`. O `receiptToken` só volta a valer depois do `DELETE` ou do reinício. Proposta: durante o drain, no modo desenvolvimento, o ack e o `PUT visibility` passam (só a entrega e a publicação são recusadas). Alternativa: manter recusando tudo.

### PRB-015

- **Estado:** problema · **Tipo:** risco

(risco, `http/ratelimit, http/client_ip`): Com `client-ip.trusted-proxies` vazia (o padrão), qualquer cliente forja `X-Forwarded-For` e escolhe o próprio IP. Efeito: Escapa do rate limit (cada pedido com um IP novo) e faz o nó guardar um contador por IP inventado, até a poda dos contadores já cheios (acima de 4096). O doc 12 aceita o risco só para o nó atrás de balanceador. Proposta: o padrão sem balanceador é `client-ip.headers.enabled=false`. Alternativa: manter e documentar o risco.

### PRB-017

- **Estado:** problema · **Tipo:** risco

(risco, `engine/tokens`): A validação de um token com `id` desconhecido responde mais rápido que a de um `id` existente com segredo errado (não calcula o hash). Efeito: Em tese permite descobrir, por tempo de resposta, quais `id` existem. O `id` não é segredo (aparece em logs) e o segredo de 256 bits não se adivinha, então o dano é baixo. Proposta: aceitar (dano baixo). Alternativa: calcular um hash de enchimento para o `id` desconhecido.

### PRB-019

- **Estado:** problema · **Tipo:** limite

(limite, `engine/messages`): Achar a mensagem do meio para rebaixar (`nth(len/2)`) e conferir as prontas já entregues quando o `maxDeliveries` muda varrem a memória do tópico (a conferência do `maxDeliveries` e as consultas sob demanda leem as mensagens em páginas; a mensagem mais antiga sai da ordem por idade). Efeito: O rebaixamento custa O(n) por mensagem num tópico grande, com a trava do tópico presa. Proposta: trocar por uma estrutura ordenada com posição quando medir. Sem pergunta de design.

### PRB-025

- **Estado:** problema · **Tipo:** limite

(limite, `engine/messages, http/metrics`): `diskBytes` (e `bytes`) soma os tamanhos dos corpos do tópico (nas linhas e na tabela `bodies`, D192) com uma consulta por tópico, que lê todas as linhas do tópico, a cada leitura de `/metrics/topics*` e, nos modos `by-tags` e `per-topic`, a cada raspagem de `/metrics`. Desde que os corpos foram para o banco não há mais uma chamada ao sistema de arquivos por mensagem, mas a leitura continua proporcional às mensagens em disco. `taba.storage.disk.usage` e `.duration` ficaram de fora pelo mesmo motivo. Cada leitura também mede todos os tópicos listados. Efeito: Com muitas mensagens em disco ou muitos tópicos, a leitura fica lenta e custa disco. Proposta: manter a soma dos tamanhos em memória por tópico (somada na escrita, subtraída na remoção, lida uma vez quando o tópico abre) e medir só o que mudou.

### PRB-026

- **Estado:** problema · **Tipo:** incompleto

(incompleto, `telemetry/process`): `process.memory.usage`, `process.thread.count`, `process.open_file_descriptor.count` e `process.cpu.utilization` só existem no Linux (leem `/proc`); no Windows e no macOS só há `process.uptime`. Efeito: O painel do nó fica sem memória, threads, arquivos e CPU fora do Linux. Proposta: chamadas do sistema por plataforma (precisam de `unsafe` ou de uma dependência), ou aceitar que só o Linux tem essas métricas.

### PRB-039

- **Estado:** problema · **Tipo:** limite

(limite, `engine/messages/blocks`): A listagem de IDs de um bloco lê as linhas do banco por faixa de posição (índice) mas varre o mapa em memória do tópico inteiro a cada trecho, e ordena as linhas de todos os tópicos juntas. Efeito: O custo cresce com as mensagens em memória × blocos × origens; aceitável enquanto a memória é limitada por `memory.limit`. Proposta: medir; um índice por posição em memória resolveria.

### D117

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**Fração padrão da amostragem de traces.** O [doc 10](22-configuracao.md) deixava a fração de `parentbased_traceidratio` "a definir". Implementado (provisório, etapa 12b): **0,1** (10 % dos traces sem pai); `OTEL_TRACES_SAMPLER_ARG` troca. Pergunta: aceita 0,1? Alternativa: 1,0 (tudo), como o padrão do SDK, deixando a redução para o Collector.

### D118

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**Intervalo do resumo do overflow.** Implementado (provisório, etapa 12b): um log `info` (`taba.storage.overflow`) a cada 60 s, só se houve overflow, com a quantidade de mensagens da janela (UC-OPS-034). O intervalo é constante. Pergunta: aceita 60 s? Vira parâmetro?

### PRB-050

- **Estado:** problema · **Tipo:** limite

(limite, `telemetry/otlp`): a exportação OTLP lê só o essencial das variáveis `OTEL_*`: o prazo de cada envio é fixo (10 s), as variáveis por sinal (`OTEL_EXPORTER_OTLP_METRICS_ENDPOINT` etc.) não valem para as métricas (nos traces e nos logs o SDK as lê), não há compressão, `OTEL_BSP_*` e `OTEL_BLRP_*` são as que o SDK lê do ambiente do processo, e o log em JSON no `stdout` não leva `trace_id` nem `span_id`. Efeito: um coletor que exige outro prazo, compressão ou endpoint por sinal só serve com o SDK. Proposta: ler `OTEL_EXPORTER_OTLP_TIMEOUT` e `OTEL_EXPORTER_OTLP_COMPRESSION` no `config/otlp` e pôr os ids do trace no JSON quando o span estiver amostrado.

### D95

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**O IP do próprio nó.** O `join` leva os `addresses` do nó, e o nó precisa saber os seus. Implementado (provisório, etapa 16): `cluster.advertise-addresses` (lista de IPs) e, sem ele, o endereço local de um soquete UDP "conectado" ao `cluster.entry-address` (nada é enviado); se a descoberta falha, o nó não sobe e manda definir o parâmetro. Pergunta: aceita? Alternativa: exigir sempre o parâmetro.

### D119

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**O contexto do trace entre nós.** Implementado (provisório, etapa 16): o `Transport` HTTP leva o `traceparent` do span corrente e a porta do cluster abre um span filho quando a chamada o traz (só então: o sinal de vida e as tarefas de fundo não geram trace). A rede em memória dos testes não leva o cabeçalho. Pergunta: aceita? Falta decidir se o `tracestate` também viaja e se o span recebido deve existir sempre, mesmo sem `traceparent` (mais ruído, amostrado).

### D120

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**Prazos e constantes do transporte HTTP.** Fixos no código (provisório, etapa 16): abrir a conexão 5 s, handshake TLS recebido 10 s, parada graciosa da porta do cluster 10 s, conexão ociosa guardada 60 s, aviso de expiração do certificado repetido de hora em hora, certificados intermediários seguidos até 4. A chamada inteira segue o prazo de quem chama (`cluster.channel.keepalive.interval × 2`, `write.commit.timeout`...). Pergunta: ficam fixos e documentados, ou viram parâmetros?

### PRB-051

- **Estado:** problema · **Tipo:** risco

(risco, `cluster/transport/http`, `cluster/service`): o cluster reconhece quem chama pelo IP de origem da conexão, e o `Transport` HTTP não fixa o IP de saída. Num nó com várias interfaces (ou NAT), o sistema pode escolher um IP diferente do informado em `cluster.advertise-addresses`, e o par responde `403` `cluster.not-member` a um membro. Efeito: nó que não se comunica com os pares, sem erro claro. Proposta: com `cluster.advertise-addresses` explícito e local, fixar o IP de saída (`HttpTransport::bound_to` já existe, só os testes o usam); ou identificar o membro pelo certificado/`nodeId` em vez do IP.

### PRB-154

- **Estado:** problema · **Tipo:** limite

**Os drivers de contrato AMQP fazem uma pausa depois de um erro do broker.** Os drivers Go e C# de `connectors/gateway-contract-broker/drivers/amqp` dormem 50 ms antes de perguntar à biblioteca cliente se o erro fechou o canal ou a conexão inteira: numa máquina carregada a biblioteca pode ainda não ter marcado, e a linha falha com o nível errado. **Proposta:** esperar o aviso de fechamento da biblioteca em cada driver, verificado com as suítes de broker contra o RabbitMQ e o Taba ([KI-046](36f-problemas-conhecidos.md#ki-046-testes-que-ainda-dependiam-de-tempo)).

### D121

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**A espera pelo `take` do aviso (`cluster.notify.wait`).** Implementado (provisório, etapa 17a): o responsável pelos avisos do tópico acumula as prontas por `cluster.notify.window` (100 ms), manda **um** aviso com a quantidade a **um** nó com ouvinte (revezando), espera `cluster.notify.wait` que ele venha buscar e, se não veio (ou veio e ainda sobrou), passa ao próximo nó com ouvinte, até acabarem as mensagens ou os nós; o padrão do tempo de espera ficou em 50 ms. O nó avisado conta `fetched` ou `empty` conforme o `take` que o aviso provocou. Pergunta: 50 ms serve (a espera é a de um `take` na mesma rede)? Alternativa: um valor maior, ou proporcional ao RTT do canal com o nó.

### D103

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**Blocos íntegros e `under-replicated`.** O doc 11 fala em "réplicas íntegras" sem dizer o que é íntegra nem o esperado. Implementado (provisório): íntegra é o dono do bloco `active` na tabela com o canal de pé (o próprio nó conta); o esperado é o número de donos que o anel dá (`min(replication.factor, membros)`, então dois nós com fator 3 não ficam `under-replicated` para sempre); `blocksBelowReplication` inclui os blocos abaixo do quórum, e `under-replicated` aparece quando há mais blocos abaixo da replicação que abaixo do quórum; `syncingBlocks` conta os blocos com algum dono `syncing`. Pergunta: o esperado deve ser sempre `replication.factor`? Um nó em `draining` deve contar como íntegro?

### D112

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design · **Depende de:** D107 (a saída (b), o secundário coordena).

**O repasse da publicação FIFO e `fifo.forward.max-attempts`.** O [doc 17](09-topicos.md) (seção 16.4) manda repassar pelo mecanismo da seção 6.9 e, no `421`, reler a tabela. Implementado (provisório): uma chamada própria entre nós (`POST /cluster/topics/{topic}/fifo/publish`), porque o distribuidor também publica em FIFO e não tem requisição de cliente a repassar; o token do cliente não é conferido de novo no primário (quem recebeu a chamada já o conferiu); no `421` o nó espera `write.retry.backoff` e relê **a própria** tabela, sem buscar a do primário; `fifo.forward.max-attempts` vale 3. Pergunta: aceita? Alternativa: o primário devolver a própria tabela no `421`. **Depende de:** D107 (a saída (b), o secundário coordena).

### D128

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**A rodada por grupo dentro da faixa.** A entrega justa escolhe a faixa do grupo pelo tamanho (potência de 2); no empate de faixa o código escolhe a mensagem mais antiga entre os grupos da faixa (e a mais nova na vez seguinte), então dois grupos pequenos de tamanho próximo se alternam por idade, e não por rodada (UC-GRP-007). O texto de [12-entrega.md](12-entrega.md) (seção 12.11) fala em rodada. Pergunta: a rodada por grupo deve valer dentro da faixa? A proposta é manter por idade, que é justa entre grupos de tamanho parecido, e dizer isso em 12.11.

### D223

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**O SDK Java do provider Pulumi.** O bridge o gera. A conta no Central Portal, o namespace verificado (`io.github.rafaelpontani`) e uma chave de assinatura já existem, porque o conector Java é publicado lá (D242). Pergunta: vale fazer o Java antes de alguém pedir? A proposta é esperar o primeiro pedido e então acrescentar `java` ao `generate.sh` e ao `package.sh`, um job de publicação com a variável dele e a configuração em [27-ci-cd.md](27-ci-cd.md#provider-pulumi).

### D224

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**A listagem no Pulumi Registry.** O registry lista um provider por um pull request para o `pulumi/registry` (`community-packages/package-list.json`, com o repositório `rafaelpontani/pulumi-taba` e o schema `provider/cmd/pulumi-resource-taba/schema.json`, que o espelho já tem) e lê as Releases dele; a Pulumi revisa, como o time do OpenTofu fez com o provider Terraform. Ele também pede `docs/_index.md` e `docs/installation-configuration.md` no repositório. Pergunta: quando? A proposta é depois de a primeira versão final ser publicada e conferida, com os dois documentos acrescentados ao espelho então.

### D244

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**Um participante aceita a fase 1 de uma mudança de membros em qualquer versão da sua tabela.** O `register` e o `unregister` levam só a operação e a mudança: o participante confere que a mudança cabe na sua tabela (`Membership::register_as`), não que a sua tabela é a que o coordenador tem. Um participante uma mudança atrás (ficou fora da mudança anterior, ou perdeu o commit dela, e o quadro `membership` dessa mudança ainda não chegou) faz o commit da mudança seguinte sobre a tabela antiga: o mesmo número de versão, outros membros. Quando chega o quadro da mudança que ele perdeu, a versão não está à frente da tabela e o `Membership::learn` o descarta; o quadro da mudança seguinte "não cabe na tabela" e também é descartado. A tabela fica diferente da dos outros até algo a substituir. Um caminho que deixa um participante atrás: a exclusão por voto (`ClusterService::unregister_node`) deixa fora da fase 1 os pares cujo canal o coordenador vê caído, mesmo um que acabou de responder o voto, enquanto o ingresso que vem depois manda a fase 1 a todos os membros por chamada. É a leitura do [KI-034](36a-problemas-conhecidos.md#ki-034-um-nó-reiniciado-na-tabela-junto-com-o-antigo-numa-caça-sobrecarregada), não uma confirmada. Proposta: a fase 1 leva a versão da tabela do coordenador e um participante em outra versão a recusa com `cluster.conflict`, então o coordenador desfaz e tenta de novo depois que o participante alcançou pelo quadro (que espera na fila de saída até o `confirm`). O ponto aberto é a compatibilidade: as estruturas do protocolo do cluster têm `deny_unknown_fields`, então durante uma atualização gradual um nó de uma versão anterior recusa um `register` com o campo novo; o campo só iria aos membros que anunciaram uma versão que o entende (`ClusterService::peer_supports`), e essas versões só são conhecidas depois de uma rodada do upgrade. Alternativas: (a) esse campo, mandado só a quem o entende; (b) sem campo: um participante que descarta um quadro cujo `operationId` nunca aplicou pede a tabela inteira a um par (`list-nodes`) e substitui a sua; (c) a exclusão por voto conta como caídos só os membros que não responderam o voto, o que fecha o caminho acima mas não o caso geral.

### D247

- **Estado:** `[~]` parcialmente resolvida (a parte decidida está na [D247 das decisões](30-decisoes.md#um-get-consulta-o-dono-cujo-canal-acabou-de-reabrir-d247)) · **Tipo:** dúvida de design

**D247.1: um `GET` sem `waitTime` responde vazio enquanto um dono com mensagens prontas está com o canal caído.** Um `GET` pede `take` só aos donos cujo canal está de pé e não silencioso (`Signals::ready_peers`, `Channels::is_reachable`). Enquanto o canal de um dono que a tabela diz ter mensagens prontas está caído (uma oscilação da rede, o dono caído antes da exclusão), um `GET` sem `waitTime` neste nó responde com o que tem localmente, talvez nada, e o cliente lê uma resposta vazia como fila vazia: o motivo por que um `GET` com falhas responde `503`, nunca vazio ([12-entrega.md](12-entrega.md#o-que-acontece-por-dentro)). Um `GET` com `waitTime` não é afetado: vira ouvinte. Proposta: quando nada foi entregue e um dono com prontas foi pulado por causa do canal, responder `503` com `Retry-After`, como faz um `GET` com falhas. Contra: um nó que caiu deixa suas mensagens fora de alcance até a exclusão, e todo `GET` curto nos outros com a lista local vazia responderia `503` nesse tempo em vez de vazio.

### D349

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**Compressão dos lotes do Kafka** (marco 8, item 2; reabre a D307). A maioria dos produtores Kafka comprime (o `franz-go` e vários frameworks por padrão), e o gateway recusa um lote comprimido com `UNSUPPORTED_COMPRESSION_TYPE`. Saídas: (a) descomprimir no `Produce` e gravar os registros sem compressão, mantendo o formato em disco (D291) e gastando CPU e disco; (b) guardar o lote comprimido como veio, como o Kafka faz, e descomprimir só para a API JSON, a compactação e a chave de cada registro. Proposta: (a) primeiro, com `flate2`, `snap`, `lz4_flex` e um decodificador de zstd, medido com o OMB; (b) depois, se o disco pesar mais que a CPU.

### D354

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**Retry atrasado com TTL e dead-letter no gateway AMQP** (marco 8, item 4). O padrão de retry mais comum do RabbitMQ é uma fila de espera com `x-message-ttl` curto cujas mensagens expiradas voltam por `x-dead-letter-exchange`. O Taba recusa um TTL abaixo de 60 s e apaga uma mensagem expirada. Proposta: um TTL a partir de 1 s, o `expiration` por mensagem, e uma mensagem expirada movida para a fila de dead-letter quando a fila tem uma (um `deadLetterOnExpiry` novo do tópico, ligado por padrão só nas filas declaradas pelo AMQP). Em aberto: o custo da varredura de expiração com TTLs curtos.

### D355

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**A exchange `x-delayed-message`** (marco 8, item 1). O plugin é comum, e o Taba já atrasa uma publicação (`delaySeconds`, D200). Proposta: a exchange é um distribuidor com o roteamento de `x-delayed-type`, e o header `x-delay` (milissegundos) vira o `delaySeconds` de cada cópia, arredondado para cima; um destino FIFO o recusa (como o `delaySeconds` recusa). Em aberto: o plugin atrasa o roteamento e o Taba atrasa a entrega, então um binding feito durante a espera não é alcançado.

### D356

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**Prioridade das mensagens** (marco 8, item 13). O RabbitMQ 4.2 ligou as prioridades nas quorum queues e o 4.3 tem 32 níveis; o gateway recusa `x-max-priority` e ignora a propriedade `priority`. Proposta: um `maxPriority` da fila (até 32), o índice de entrega de cada dono ordenado por prioridade e depois por idade, e a API nativa com um campo `priority`. Em aberto: um nó entrega primeiro a sua mais alta, não a do cluster (a mesma aproximação da ordem de uma fila).

### D357

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**Direct reply-to** (marco 8, item 6). O padrão de RPC do MassTransit, do NServiceBus e do Celery publica com `reply_to: amq.rabbitmq.reply-to` e consome a resposta sem declarar uma fila. Proposta: uma fila volátil por conexão, criada no primeiro `basic.consume` nesse nome, com um nome que codifica o nó e a conexão, para que uma resposta publicada em qualquer nó chegue nela; removida quando a conexão fecha, e uma resposta a ela então descartada.

### D358

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**Consumidor ativo único** (marco 8, item 11). `x-single-active-consumer` dá um consumidor por vez, com os outros de reserva: a forma de manter a ordem com um substituto pronto. Proposta: uma concessão da fila mantida por um consumidor no cluster (a mesma ideia das concessões de partição dos grupos de stream, D293), renovada pelas suas entregas e liberada quando a conexão fecha. Em aberto: como isso combina com a entrega de uma fila espalhada por vários donos.

### D359

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**Limite de tamanho da fila** (marco 8, item 8). `x-max-length`, `x-max-length-bytes` e `x-overflow` (`drop-head`, `reject-publish`, `reject-publish-dlx`) são recusados. Proposta: a contagem da fila conferida na publicação (`reject-publish` responde `basic.nack`, `drop-head` remove a mais antiga), sendo a contagem de um cluster aproximada (o `queue.declare-ok` já é); uma tolerância escrita na documentação.

### D360

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**Vários virtual hosts no gateway AMQP** (marco 8, item 7). Hoje só `/` é atendido. Proposta: um vhost vira um prefixo dos nomes dos tópicos (com a regra dos nomes AMQP), e os prefixos do token decidem quais vhosts ele alcança; `/` continua sem prefixo, então nada do que existe muda.

### D352

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design

**Mais mecanismos SASL no gateway Kafka** (marco 8, item 9). Só `PLAIN` com um token é atendido; os serviços gerenciados de Kafka usam SCRAM, OAUTHBEARER ou mTLS. Proposta: SCRAM-SHA-256/512 com chaves derivadas do token quando ele é criado (então só tokens novos), e mTLS ligando um certificado de cliente a um token; OAUTHBEARER espera o OIDC (autenticação avançada, fora do escopo).

## 2. Bloqueadas por outra decisão ou etapa

Respondem-se **depois** do que está em **Depende de** (ou junto).

### D97

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design · **Depende de:** D104 (a mesma versão da tabela).

**O estado do membro na tabela e a época.** O `Member.state` (`syncing`, `active`...) é um campo da tabela de membros, mas a mudança de `syncing` para `active` não é uma mudança de membros em duas fases: o nó que ficou pronto anuncia o estado por sinal (`node-state` `active`, a todos, com tentativas, e repetido a cada `cluster.channel.keepalive.interval`), e cada nó troca o campo na própria tabela **sem subir a `version`**. Pergunta: a época deve subir, ou o estado deve sair da tabela e viver só no sinal de vida? Proposta: manter assim (a época continua contando só entradas e saídas, e `membership-divergent` não dispara por causa do estado); se o canal chegar, o sinal de vida passa a carregar o estado. **Depende de:** D104 (a mesma versão da tabela).

### D104

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design · **Depende de:** D97 (se a época passar a contar o estado, a condição muda).

**`membership-divergent` só entre nós.** O sinal de vida leva a versão da tabela, mas chega com até `cluster.channel.keepalive.interval` de atraso, e derivar a condição dele a faria piscar a cada mudança de membros. Implementado: a condição só existe em `scope=cluster` (versões diferentes entre os nós que responderam); `scope=node` e `taba.cluster.condition` não a mostram. Pergunta: aceita, ou o nó deve compará-la com a versão que os pares dizem ter, aceitando o pisca? **Depende de:** D97 (se a época passar a contar o estado, a condição muda).

### D88

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design · **Depende de:** D92 (o teto de grupos e a janela por grupo).

**Tetos de memória do índice.** Na fila justa a memória do índice já tem teto: a lista de prontas (`delivery.ready-list.size`), a de invisíveis (`delivery.invisible-list.size`, com a tabela `expiry`) e os contadores por grupo; as demais mensagens só são contadas e o motor lê os metadados quando precisa delas. Falta: (1) `delivery.fair.max-groups` precisa de um padrão (hoje sem teto; a sugestão do doc 10 é 100000); (2) a fila FIFO guarda uma entrada por mensagem, porque a lista de cada grupo é completa por desenho; (3) a tabela de réplicas do cluster guarda o ID e a idade de cada réplica. Pergunta: fixar o padrão de `max-groups` e aceitar os itens 2 e 3 como estão, ou limitá-los também (a fila FIFO com a lista de cada grupo no banco, as réplicas sem tabela em memória)? Problema ligado, **PRB-020** (definição, `engine/messages/index`): `delivery.fair.max-groups` não tem padrão (o doc 10 sugere 100000). Sem ele, um produtor que inventa um `groupId` por mensagem cria um grupo por mensagem. Efeito: Memória e tempo da escolha crescem com o número de grupos na faixa mais baixa. **Depende de:** D92 (o teto de grupos e a janela por grupo).

### D92

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design · **Depende de:** D88 (`delivery.

**Taxas por grupo.** `GroupStats` promete `publishRate`, `consumeRate` e `ackRate` por grupo, e os grupos não têm teto. Pergunta: como medir sem uma janela por grupo? A proposta: manter a janela só para os `stats.topics.top-groups` maiores grupos de cada tópico (recalculados na leitura de `/groups?top=N`), e deixar as taxas ausentes nos demais; a alternativa é uma janela compacta por grupo (contagem por 10 s, 30 baldes) com o teto de `delivery.fair.max-groups`. Problema ligado, **PRB-024** (incompleto, `http/topic_stats`): `GroupStats` não traz `publishRate`, `consumeRate` e `ackRate`: uma janela de taxa por grupo custaria memória proporcional ao número de grupos, que não tem teto. Efeito: O produtor barulhento só se acha pelo tamanho do grupo, não pela vazão dele. **Depende de:** D88 (`delivery.fair.max-groups`). A etapa 12b não a implementou: espera esta decisão.

### D85

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design · **Depende de:** D84 (o estouro só existe com `rps`).

**Estouro (`ratelimit.burst`) sem valor.** Hoje vale a taxa arredondada para cima, no mínimo 1 (um segundo de folga). Proposta: manter e escrever isso em [19-erros-e-limites.md](19-erros-e-limites.md); a alternativa é um `ratelimit.burst` obrigatório quando houver `rps`. **Depende de:** D84 (o estouro só existe com `rps`).

### D351

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design · **Depende de:** PRB-145 (as APIs de administração).

**Kafka Connect e um schema registry sobre o Taba** (marco 8, item 5). São o motivo de muitas empresas ficarem no Kafka. Nenhum dos dois foi testado contra o gateway; o Connect lê a configuração dos seus tópicos internos (`DescribeConfigs`), que não é atendida. Proposta: um teste de contrato em `connectors/gateway-contract-broker` que roda o Kafka Connect em modo distribuído com um conector de arquivo, e um schema registry (Confluent, Karapace ou Apicurio), e corrige o que falhar.

### D353

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design · **Depende de:** PRB-143 (as APIs de share só existem em versões flexíveis).

**Share groups (KIP-932, Kafka 4.2)** (marco 8, item 12). Semântica de fila num tópico Kafka: os consumidores dividem as partições, cada registro é confirmado, liberado ou rejeitado, com uma contagem de tentativas. Proposta: uma trava de aquisição por offset numa partição de stream, mantida pelo primário e replicada com os grupos, com as APIs de share no gateway.

### D350

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design · **Depende de:** D349 (produtores transacionais costumam comprimir).

**Transações e exactly-once do Kafka** (marco 8, item 15; reabre a D295). O `exactly_once_v2` do Kafka Streams, os sinks transacionais do Flink e o Debezium/Connect com exactly-once precisam delas. Proposta: um coordenador de transações por `transactional.id` no anel, os lotes de controle no log, o last stable offset e as leituras `read_committed`, e o commit de offset transacional. É o maior item do marco: um plano só para ele.

### D361

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design · **Depende de:** multi-região (fora do escopo, [32-roadmap.md](32-roadmap.md#fora-do-escopo-por-enquanto)).

**Shovel e federation** (marco 8, item 16). O RabbitMQ move mensagens entre brokers e regiões com eles. Proposta: decidir junto com a multi-região; até lá, um consumidor que republica em outro cluster faz o mesmo.

### D362

- **Estado:** `[ ]` aberta · **Tipo:** dúvida de design · **Depende de:** D250 (a base dos protocolos de conexão longa).

**O gateway MQTT** (marco 8, item 14). O RabbitMQ atende MQTT 5 nativamente. Proposta: MQTT 3.1.1 e 5.0 sobre a base do gateway AMQP, com sessões, QoS 0 e 1, mensagens retidas e curingas sobre distribuidores; o desenho é um plano próprio.

## Fontes e provas

- Cada item cita a evidência: o módulo do código, o teste ou a execução descrita em [23-operacao.md](23-operacao.md) e [13-observabilidade.md](13-observabilidade.md).
- O roadmap que fecha estas pendências está em [32-roadmap.md](32-roadmap.md).
