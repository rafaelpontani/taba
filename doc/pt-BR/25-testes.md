---
título: Testes
resumo: Como o Taba é testado — os níveis (unitário, um nó, cluster simulado, conectores, ponta a ponta), as ferramentas de teste (TestNode, TestCluster, rede em memória, relógio manual, coletor OTLP falso) e como escrever e rodar um teste.
tipo: guia
status: estável
verificado-em: 2026-12-23
fontes: [crates/taba-node/tests, crates/taba-node/tests/common, crates/taba-node/src/cluster/transport/memory, crates/taba-node/src/core/clock, connectors/rust, connectors/csharp/Taba.Client.Tests, connectors/contract, docker/validate.sh, docker/cluster.sh, docker/seed-demo.sh, docker/hang-hunt.sh]
---

# Testes

> Leia antes: [04-arquitetura.md](04-arquitetura.md) (por que o nó é testável) e [24-convencoes.md](24-convencoes.md).

## A ideia

Num sistema distribuído, o teste mais valioso **sobe vários nós no mesmo processo e injeta falhas**. O Taba foi desenhado para isso: o que toca o mundo fica atrás de um *trait* (`Transport` para a rede entre nós, `Clock` para o tempo), e a biblioteca `taba_node` expõe tudo o que o binário usa. Assim os testes sobem **nós de verdade** (HTTP real em portas livres, SQLite real numa pasta temporária) sem mock do que importa, e de forma **determinística**: o relógio e a rede são do teste.

## Os níveis

| Nível | Sigla | O que roda | Onde fica |
|---|---|---|---|
| **Unitário** | `U` | Uma peça isolada, sem rede nem disco reais: domínio, validação, anel, listas, quórum, leitor de JSON | `src/**/tests.rs`, **irmão do módulo** |
| **Um nó** | `I` | Um nó real no **perfil de um nó**, HTTP real, disco real (pasta temporária). O que o cliente enxerga | `crates/taba-node/tests/*.rs` com `TestNode` |
| **Cluster** | `C` | **Vários nós no mesmo processo**, rede em memória (perda, atraso, partição programáveis) e `Clock` manual. Quórum, rollback, falha, votação, sincronização, drain | `crates/taba-node/tests/*.rs` com `TestCluster` |
| **Conector** | `K` | O conector contra um transporte de mentira (unitário) e contra um Taba real (integração) | `connectors/rust/**/tests.rs`, `connectors/csharp/Taba.Client.Tests`; os testes de contrato: `connectors/contract` |
| **Ponta a ponta** | — | O Compose de 3 nós, de verdade | `docker/validate.sh`, `connectors/csharp/scripts/integration.sh`, `connectors/contract/run.sh` (um nó) |

Há mais **testes por TCP e TLS reais** (`tests/mtls.rs`, `tests/common/real.rs`: nós em `127.0.0.x`, `Transport` HTTP e TLS mútuo) e **testes de OTLP** (`tests/otlp.rs`, com um coletor falso).

![Os níveis de teste](../diagrams/img/pt-BR/test-pyramid.svg)

## Os arquivos de integração (`crates/taba-node/tests/`)

| Arquivo | Cobre |
|---|---|
| `topics.rs`, `messages.rs` | API de cliente: tópicos, publicação, consumo, ack, invisibilidade (`I`) |
| `auth.rs`, `ratelimit.rs`, `secrets.rs` | Tokens, rate limit, `taba init` |
| `fifo.rs`, `volatile.rs` | Fila FIFO e fila volátil num nó |
| `operations.rs`, `metrics.rs`, `topic_stats.rs`, `conditions.rs`, `otlp.rs` | Saúde, métricas, condições, exportação OTLP |
| `startup.rs`, `listeners.rs` | Subida do nó, ouvintes (long polling) |
| `cluster.rs`, `cluster_api.rs`, `channel.rs`, `notify.rs`, `replication.rs`, `definitions.rs` | Cluster simulado: ingresso, rotas, canal, quórum, definições (`C`) |
| `failures.rs`, `freezing.rs`, `sync.rs`, `recovery.rs`, `drain_cluster.rs` | Falha, votação, freezing, sincronização, retorno, drain |
| `fifo_cluster.rs`, `volatile_cluster.rs` | FIFO e voláteis no cluster |
| `transactions.rs`, `transactions_cluster.rs` | Transações num nó e no cluster: o coordenador perdido no meio, as mensagens presas, um só resultado por `id` ([55-transacoes.md](55-transacoes.md)) |
| `mtls.rs` | Segurança do cluster por TCP real e TLS mútuo |
| `chaos_transactions.rs` | As mesmas falhas enquanto clientes movem mensagens em transações: cada entrada tem exatamente uma saída ([37-garantias.md](37-garantias.md#transações-sob-caos)) |
| `chaos.rs` | Falhas sorteadas de uma semente enquanto clientes publicam, consomem e dão ack; um verificador compara o histórico gravado com as garantias ([37-garantias.md](37-garantias.md)) |
| `uc_coverage.rs` | **Confere** os casos de uso (ver [26-casos-de-uso.md](26-casos-de-uso.md)) |

Em números: ~330 testes nesses arquivos mais os unitários dos módulos; o cluster tem **702 de 885** casos de uso com teste ([26a](26a-casos-de-uso-implementados.md)).

## As ferramentas (`tests/common/`)

| Ferramenta | O que dá |
|---|---|
| **`TestNode`** (`mod.rs`) | Sobe **um nó real** em portas livres, disco numa pasta temporária. `TestNode::single()` (um nó no perfil de um nó, já ativo e com a restauração concluída) e `::production()`; `builder()` (o perfil de um nó por padrão) com `.env(nome, valor)`, `.in_network(&rede, host)`, `.clock(relógio)`, `.real(ip, entry)`, `.single_node()`, `.production()`. Métodos: `client_url()`, `operations_url()`, `cluster_url()`, `client_get()`, `metrics()`, `stats()`, `storage_dir()`, `shutdown()`. Auxiliares: `series()` (lê uma série de `/metrics`), `error_code()` (confere status e devolve o `code`) |
| **`TestCluster`** (`cluster.rs`) | **Vários nós no mesmo processo** (nó `n` = `10.0.0.n`), ligados pela **`MemoryNetwork`** e por **um `Clock` manual compartilhado**; o balanceador (`balancer:8081`) reparte as chamadas. `start(n)`, `start_with(n, env)`, `add_node()`, `spawn_node()`, `respawn_node()`, `node(n)`, `table(n)`, `member_ids(n)`. Auxiliares: `eventually(…)` (espera uma condição), `settled()` (cluster estável), `create_queue()`, `name_owned_by()` (acha um nome de tópico cujo dono é o nó n), `pause_sync()`/`wait_phase()` (para no meio de uma fase da sincronização), `replication_of()`, `channels_of()`, `signals_of()` |
| **`MemoryNetwork`** (`src/cluster/transport/memory`) | O `Transport` de teste: **partição** entre dois nós (ou em um sentido só) ou isolamento de um, **respostas perdidas** (a chamada roda, quem chamou nunca fica sabendo), **perda** por enlace sorteada de uma semente, **cura** de tudo de uma vez, **perda** das próximas chamadas a um nó (ou de um tipo), **atraso** em todas as chamadas (ou de um tipo), um tipo de chamada **retido** até o teste soltá-lo (`hold_kind`/`release_kind`, ou só as chamadas a um nó com `hold_host_kind`/`release_host_kind`: para manter uma fase aberta até outra coisa acontecer, em vez de adivinhar quanto ela demora), nó **mudo** (aceita e não responde), nó que **cai** (some da rede) e **balanceador** |
| **`ManualClock`** (`src/core/clock`) | O relógio do teste: o teste o avança (invisibilidade, `ttl`, freezing, votação, `idleTimeout`). `advance` é o tempo passando (o relógio de parede e o monotônico); `jump` é o relógio de parede saltando sozinho (NTP, uma máquina virtual que volta), que não expira o `write.pending.ttl`. O relógio monotônico dele também segue o tempo real, como em produção ([D245](30-decisoes.md)) |
| **`RealCluster`** (`real.rs`) | Nós por **TCP real em `127.0.0.x`**, com o `Transport` HTTP e **TLS mútuo**; geração e rotação de certificados (`cert_dir`, `new_pair`, `add_named_pair`), conexão com ou sem certificado (`connect`, `anonymous_client`) |
| **`EventLog`** (`events.rs`) | O **coletor de eventos** do processo (os registros com `event.name` e os [eventos de diagnóstico](13-observabilidade.md#eventos-de-diagnóstico)), instalado pelo `TestNode` e pelo `TestCluster`: `events().cursor()`, `wait_after(cursor, nome, campos)`, `after(cursor)`. Sempre captura; o `TABA_TEST_LOG` só decide o que é impresso. Veja [Esperar um sinal](#esperar-um-sinal-não-um-tempo) |
| **Coletor OTLP falso** (`otlp.rs`) | `Collector::http()` e `::grpc(tls)`, com `metrics()`, `spans()`, `log_records()`. Os testes de OTLP **andam um de cada vez**, porque o assinante do `tracing` é do processo |

## Como escrever um teste

**Regra de ouro:** teste **comportamento observável** (status, corpo, estado do disco, métrica, log, o que o outro nó enxerga), no **menor nível que o prova**.

```rust
/// UC: UC-TOP-001
#[tokio::test]
async fn creating_a_queue_returns_201_with_location_and_the_defaults() {
    let node = TestNode::single().await;
    // … POST /topics, confere status, Location e corpo …
    node.shutdown().await;
}
```

1. **Cite o caso de uso** numa linha `/// UC: UC-XXX-NNN[, UC-YYY-NNN]` **logo acima** do `#[test]` (ou `#[tokio::test]`); pode haver atributos entre a linha e a função. O código precisa existir no catálogo ([26-casos-de-uso.md](26-casos-de-uso.md)).
2. **Nome em inglês e descritivo** (a frase diz o resultado esperado).
3. **Unitário:** em `tests.rs` ao lado do módulo. **Integração:** em `tests/`, usando `TestNode` ou `TestCluster`. Não crie teste de integração novo se um arquivo existente da área serve.
4. **Cluster:** use o `Clock` manual (**avance o tempo**, não durma) e a `MemoryNetwork` (programe a falha). **Nunca espere um tempo fixo**: espere um estado com `eventually(…)` ou um evento com `wait_after` ([abaixo](#esperar-um-sinal-não-um-tempo)).
5. **Idioma:** identificadores, nomes de teste, comentários e texto de log em inglês.
6. **Rode e atualize o catálogo:** `cargo test --test uc_coverage` confere os códigos citados; acrescente o teste ao cartão do caso em [26a](26a-casos-de-uso-implementados.md) (um caso que ganha o primeiro teste passa de [26b](26b-casos-de-uso-planejados.md) para 26a), nas duas línguas.

### Esperar um sinal, não um tempo

Um `sleep` num teste é um palpite de quanto o nó demora. Num runner sobrecarregado o palpite fica curto e o teste falha sem defeito; quando falha por um defeito, a mensagem (`waited 30 s`, uma asserção logo depois do sleep) não diz o que faltou. Por isso um passo espera um **sinal**:

- **Um estado** que o teste consegue ler (uma resposta da API, uma métrica, a tabela do cluster): `eventually("o quê", || condição)`.
- **Ordenar ações concorrentes** também é esperar um estado. Um `GET` que precisa estar esperando antes da publicação espera `node.until_long_polls(n)` (a métrica `taba_delivery_longpoll_waiting`, que só conta o `GET` depois que ele entrou na fila de quem espera o tópico); nos testes unitários, o mesmo contador em `observe_node().longpoll_waiting`.
- **Um número fixo de tentativas também é um tempo**: `for _ in 0..40` com pausa de 25 ms falha depois de um segundo num runner carregado. Pergunte até a resposta vir, só com a rede de segurança: `eventually_some` (o primeiro valor), `eventually_collect` (tantos itens) e `eventually_async` (uma condição).
- **Provar que um `GET` foi acordado** não é cronometrá-lo: `node.long_polls_expired()` (nos testes unitários, `observe_node().longpoll_expired`) conta os long pollings que terminaram porque o `waitTime` acabou.
- **O que continua ligado ao tempo, de propósito** (nada ali espera algo acontecer dentro de um tempo): as medições (`tests/memory_cost.rs` e o teste ignorado de latência do backup, que não afirmam duração nenhuma); os testes cujo assunto é um relógio ou um limite de tempo de um cliente (os próprios relógios; o prazo de leitura do Go e do Ruby, em que o servidor roteirizado responde depois do prazo comum; o `requestTimeout` e o `cancelAfter` do PHP, de uma thread só); as pausas entre as chamadas dos clientes do caos, que dosam a carga; os campos `hold` e `after` dos cenários dos conectores, que são o comportamento de um handler lento. Falta converter: [PRB-154](32-roadmap.md).
- **Um evento** que o nó emite quando decide ou termina algo, quando nenhum estado diz isso (a varredura terminou, a votação fechou com "não", o nó pediu para sair do cluster). Marque um cursor **antes** de agir e espere o evento depois dele, nomeando seus campos (o `node` de um evento de diagnóstico, o tópico):

```rust
let log = events();
let mark = log.cursor();
cluster.clock.advance(Duration::from_secs(61));
log.wait_after(mark, "taba.volatile.deleted", &[("messaging.destination.name", "orders")]).await;
```

- **Provar que algo não aconteceu** é esperar o evento da decisão (a votação fechou, a varredura terminou sem apagar) e então conferir que nada mudou, nunca dormir e olhar.
- O prazo do `wait_after` e do `eventually` (60 s) é só uma rede de segurança. Uma espera que termina nele falha com o que esperava e os últimos eventos (do nó, no `wait_after`; de todos, no `eventually`).
- **O relógio real** (`Instant`, um prazo como `backup.dead-after`): num teste unitário, o código lê o `tokio::time::Instant` e o teste pausa o relógio (`#[tokio::test(start_paused = true)]`), de modo que cada `sleep` o avança exatamente aquilo. O relógio manual do cluster (`cluster.clock`) só avança quando o que se espera depende dele: avançá-lo num laço enquanto o nó trabalha em tempo real vence prazos que o teste não queria vencer (a visibilidade de uma mensagem que ainda está sendo confirmada).
- **Fora do processo** (Compose, Helm, os contratos), o sinal é o mesmo, lido de fora: o estado pela API de cada nó (`taba_wait_topic`, que pergunta a cada nó e não ao balanceador), um `kubectl get -w` que vê cada mudança do StatefulSet (amostras podem perder uma queda breve), a linha de log da decisão (`kubectl logs --since-time`) e, num cenário, o próprio long polling: um `consume` com `wait` maior volta no instante em que a invisibilidade ou o atraso de uma mensagem vence, por isso os cenários não têm passo `sleep`.
- **Nos testes dos conectores**, o cancelamento de uma chamada em andamento parte do servidor de teste quando o pedido chega (a resposta roteirizada cancela o token e não responde), nunca de um temporizador: um temporizador pode cancelar antes de o pedido sair, e o teste que conta os pedidos falha.
- Compare só campos (`event.name`, `node`, `messaging.destination.name`…), nunca o texto da mensagem.
- Um evento novo só é criado quando um teste precisa dele: um registro `debug` no target `taba::event` com `node`, uma linha no [catálogo](13-observabilidade.md#eventos-de-diagnóstico) e o teste na mesma mudança. O `tests/events.rs` falha se um teste espera um nome que o nó não emite ou que o doc 13 não lista (o prefixo `taba.test.` é reservado aos testes desse arquivo).
- Com `TABA_TEST_LOG=debug` (ou `taba_node=debug,taba::event=debug`) os eventos são impressos junto com o resto do log.

## Como rodar

```bash
cargo test                                          # tudo (servidor)
cargo test --test messages                          # um arquivo de integração
cargo test --test uc_coverage -- --nocapture        # placar: "casos de uso com ao menos um teste: 702 de 885"
cargo clippy --all-targets -- -D warnings
cargo fmt --all --check

cd connectors/rust && cargo test --workspace --all-features
cd connectors/csharp && dotnet test Taba.Client.Tests          # unitários; os de integração exigem TABA_URL
connectors/csharp/scripts/integration.sh                       # sobe o Compose, cria tokens e filas, roda tudo
connectors/contract/run.sh                                     # os oito conectores contra um nó real, e depois entre si
connectors/terraform/scripts/test.sh                           # provider Terraform: unitários, golangci-lint, docs/ em dia, aceitação com Terraform e OpenTofu contra um nó
connectors/terraform/scripts/cluster.sh                        # o provider contra o Compose de 3 nós com um nó morto durante um apply (≈ 5 min)
docker/validate.sh                                             # ponta a ponta (≈ 5 min)
docker/hang-hunt.sh nodes_api <test name>                         # a test that hangs only under load: logs + thread stacks
```

**O `uc_coverage` em detalhe.** Falha quando: (1) um teste cita um código que **não existe** ou está `(retirado)`; (2) um código aparece **duas vezes** na documentação. Uma terceira regra, "todo caso documentado tem teste", **só falha com `TABA_UC_STRICT=1`**: com 183 casos sem teste, ela imprime o placar em vez de falhar. O `uc_coverage` lê os cartões `### UC-…` de [26a](26a-casos-de-uso-implementados.md) e [26b](26b-casos-de-uso-planejados.md).

### Medir o custo de uma mensagem sem Docker

Rodar um contêiner ou tirar um dump de heap é o jeito lento de saber o que uma mensagem custa. Dois testes medem isso dentro do processo de teste, com um número que não depende da máquina (chamadas ao heap e bytes) ou que se lê num build `--release` (tempo):

```bash
# bytes de heap por mensagem esperando, o que sobra depois do ack, chamadas ao heap por mensagem
cargo test -p taba-node --test memory_cost heap_cost -- --nocapture
# o mesmo, com as pilhas de chamadas amostradas: que funções do nó pedem o heap (leva minutos)
TABA_ALLOC_PROFILE=1 cargo test -p taba-node --test memory_cost heap_cost -- --nocapture
# requisições por segundo de publicar, tomar e confirmar com 16 clientes, com 1 a 64 ao mesmo tempo, e em lotes de 100 (build release)
cargo test --release -p taba-node --test memory_cost throughput -- --nocapture
# tempo por mensagem do caminho do cluster sem HTTP, contra o motor sozinho (build release)
cargo test --release -p taba-node --test memory_cost cost_of_the_cluster_path -- --nocapture
# só o motor, tempo por mensagem de publicar, tomar e confirmar (build release)
cargo test --release -p taba-node --lib engine::messages::tests::cost -- --nocapture
```

`tests/memory_cost.rs` é um binário próprio porque tem um alocador global que conta por cima do mimalloc, o alocador do binário `taba`: os bytes vivos pedidos e os que o alocador realmente reserva (as classes de tamanho arredondam para cima), por tamanho exato, então um bloco que cresce com o backlog aparece pelo tamanho. O cliente roda em outro runtime cujas threads são marcadas, então suas alocações não entram na conta. O teste do motor tira a camada HTTP e a do cluster: se um tempo cresce lá e não aqui, o custo está fora do motor. O método achou que o ack custava 30 vezes uma publicação no motor ([D188](30-decisoes.md)).

### Investigando um teste que trava ou falha só às vezes

**Num comando:** `docker/hang-hunt.sh <arquivo-de-teste> [filtro de nome de teste...]` (por exemplo `docker/hang-hunt.sh nodes_api a_prune_that_fails a_node_that_does_not_answer_makes`). Num container Linux ele compila esse binário de teste, inicia-o em `PAR` processos ao mesmo tempo (8), rodada após rodada (`ROUNDS`, 60), com os logs detalhados dos nós ligados, e para no primeiro problema: um processo que **falha** guarda o log; um processo ainda rodando depois de `HANG_AFTER` segundos (70) é um **travamento**, e a pilha de todas as threads é tirada com o `gdb` antes de ele ser morto. Com `KEEP_GOING=1` ele não para no primeiro problema: percorre todas as rodadas guardando todo log ruim, que é como se valida uma correção (conte os logs guardados e leia a mensagem de cada um: uma falha diferente, como uma porta tomada por outro teste, não é a que se caça). Logs e pilhas vão para `target/hang-hunt/` (`run_<rodada>_<n>.log`, `stack_<rodada>_<n>.txt`, `progress.txt`); o código de saída é 1 quando ele capturou algo. Os logs detalhados ficam ligados **só neste script** e nas execuções em que você mesmo define o `TABA_TEST_LOG`: as execuções normais e o CI continuam quietos. A primeira execução compila por uns 6 minutos; os volumes de compilação ficam guardados para as seguintes. O cabeçalho do script lista as outras variáveis (`TEST_THREADS`, `TABA_TEST_LOG`, `OUT`, `PACKAGE`, `IMAGE`). O que ele faz, passo a passo, está abaixo, para quando for preciso fazer à mão.

1. **Ligue os logs.** `TABA_TEST_LOG=<filtro>` faz o log dos testes (`tests/common/events.rs`, o mesmo para `TestNode` e `TestCluster`) imprimir os logs dos nós com esse filtro (a sintaxe do `RUST_LOG`: `debug`, ou `taba_node=trace,taba::event=debug,hyper=warn,hyper_util=warn`; os eventos de diagnóstico do doc 13 têm alvo próprio, `taba::event`, que o `taba_node=trace` não inclui); acrescente `-- --nocapture`, ou o harness de testes os esconde.
   ```bash
   TABA_TEST_LOG='taba_node=trace,taba::event=debug,hyper=warn,hyper_util=warn' \
     cargo test -p taba-node --test nodes_api <nome do teste> -- --nocapture
   ```
2. **Reproduza sob carga, não sozinho.** Compile o binário uma vez (`cargo test --no-run`) e inicie-o em 6 a 8 processos ao mesmo tempo, rodada após rodada, cada um com um `timeout` de uns 75 s e seu próprio arquivo de log; apague o log das execuções que passam e guarde as que travam. Uma corrida que custa 1 execução em 50 aparece em poucos minutos assim e nunca numa sequência.
3. **Um travamento sem saída é um runtime parado: tire a pilha.** Num container Linux (o binário do Windows não tem `gdb`): monte o repositório somente para leitura, compile com `CARGO_TARGET_DIR` num volume, `apt-get install gdb`, rode o binário em segundo plano e, quando ele não terminar em 70 s, rode `gdb -p <pid> -batch -ex "set pagination off" -ex "thread apply all bt 40"`. Inicie o container com `--cap-add=SYS_PTRACE`. O perfil `dev` mantém as tabelas de linhas, então os quadros trazem `arquivo:linha`.
4. **Leia a pilha.** Um quadro de função do próprio crate sob `Mutex::lock` (ou `RwLock::read`/`write`) sem outra thread segurando essa trava é uma trava tomada duas vezes pela mesma thread; duas threads, cada uma dentro de uma trava que a outra segura, é uma inversão. Com o runtime `current_thread` do `#[tokio::test]` há uma única thread para olhar.
5. **Faça o teste falhar em vez de travar.** Quando a chamada testada pode bloquear para sempre, rode-a numa `std::thread` própria (entrando no runtime com `Handle::enter` se ela cria tarefas) e espere com `mpsc::Receiver::recv_timeout`; veja `tests/channel.rs::a_channel_from_a_node_the_peers_do_not_know_yet_is_refused_without_blocking_the_node`.

O caso que ensinou isso está em [36f-problemas-conhecidos.md](36f-problemas-conhecidos.md#ki-006-um-accept-de-canal-que-travou-os-peers-duas-vezes).

## Os testes de contrato dos conectores: `connectors/contract/run.sh`

Um cenário, escrito como dado (`scenarios/core.scn`), executado por um driver pequeno de **cada conector** na sua própria linguagem contra **um nó Taba** no Docker (o perfil de um nó), cada um no contêiner da menor versão que suporta; depois os oito conectores publicam em um distribuidor e cada um lê o que os outros enviaram (`scenarios/cross-*.scn`). A linguagem do cenário, as operações e como acrescentar um conector estão em [connectors/contract/README.md](https://github.com/rafaelpontani/taba/blob/main/connectors/contract/README.md); o resumo está em [21-conectores.md](21-conectores.md#os-testes-de-contrato). O job `connector-contract` do `ci.yml` roda nos pull requests para `release`. Ele não derruba nós: o comportamento do cluster é o `docker/validate.sh`.

## `docker/validate.sh` e `docker/cluster.sh`

- **`cluster.sh`** (biblioteca para `source`, ou comando): `taba_up`, `taba_down`, `taba_kill` (queda brusca), `taba_stop` (saída ordenada, com drain), `taba_start`, `taba_restart`, `taba_wait_healthy`, `taba_wait_members N`, `taba_wait_stable`, `taba_wait_topic <nome>` (cada nó já conhece o tópico), `taba_create_token`, `taba_ensure_topic`, `taba_cli …`, `taba_status`. Os testes dos conectores devem **reaproveitá-lo**.
- **`validate.sh`** (≈ 5 minutos): sobe o Compose do zero e confere (1) o cluster formou (`taba-cli cluster status` sem condições); (2) `taba-cli`: criar tópico, publicar, consumir; (3) queda brusca do `taba-2` (`kill`; o `docker/cluster.sh` mapeia `taba-N`, N ≥ 1, para a réplica N do serviço `taba`); (4) saída ordenada do `taba-1` (`stop`, com drain); (5) **nenhuma mensagem confirmada se perdeu**; (6) estado final. **Rode antes de fechar mudanças que afetem cluster, canal, Compose ou conectores.** O `release.yml` também o roda (job `validate`) com as imagens de cada versão, antes da tag ([27-ci-cd.md](27-ci-cd.md#o-release-releaseyml)).

## Dados de demonstração: `docker/seed-demo.sh`

Para testes manuais, testes de carga e demonstrações (a TUI, os gráficos, a condição `noisy-group`), o `docker/seed-demo.sh` sobe um cluster já populado em poucos minutos:

```bash
docker/seed-demo.sh                    # do zero; deixa o cluster no ar no fim
docker/seed-demo.sh --no-build         # reaproveita as imagens já construídas
docker/seed-demo.sh --messages 10000   # outra quantidade por distribuidor (padrão 100000; mínimo 1000)
docker/seed-demo.sh --no-profile         # não mexe no perfil do taba-cli
PARALLEL=16 docker/seed-demo.sh        # mais contêineres publicando ao mesmo tempo (padrão 8)
```

O que ele faz, nesta ordem:

1. **Apaga tudo:** `docker compose down -v` (volumes, segredos, dados dos nós e o bucket do backup) e sobe o cluster de três nós construindo as imagens deste repositório (o mesmo `taba_up` do `validate.sh`). O que estava nesse Compose se perde. Precisa da porta 8080 livre.
2. **Cria um token admin local.** O **token raiz** (acesso total, do volume `secrets` do Compose) só serve para começar: é o único que pode criar um token `admin`, e o script o usa para isso (pelo `taba-cli` do Compose) e em nenhum outro lugar da sua máquina. O script cria o token **`local-admin`** com a permissão `admin` (gerencia tokens e opera o cluster) e grava o segredo, que só aparece na resposta da criação, em **`docker/.local/admin-token`**, sem quebra de linha no fim e com modo `0600` onde o sistema permite. Depois chama `GET /auth/me` para conferir que a API o aceita como `admin` (`"root": false`). Esse é o jeito certo de usar o Taba: um token com nome e revogável, não o raiz ([14-seguranca.md](14-seguranca.md)). O arquivo fica só na sua máquina: `docker/.local/` e todo arquivo chamado `admin-token` estão no `.gitignore`. Cada execução **recria** o volume, então o token é **novo** e o arquivo é sobrescrito (`ADMIN_NAME=` muda o nome do token). Ele aparece na aba Tokens do `taba-cli tui` e em `GET /tokens`; o raiz não, porque não vem da tabela. Use assim:

   ```bash
   curl -H "Authorization: Bearer $(cat docker/.local/admin-token)" http://localhost:8080/topics
   ```

   Para outro caminho: `TOKEN_FILE=/caminho/token docker/seed-demo.sh`. O `taba-cli` do Compose não precisa do arquivo (ele lê o token do próprio volume).
3. **Configura o perfil do `taba-cli`.** Se há um `taba-cli` instalado na máquina (`TABA_CLI_BIN`, o `PATH`, ou o build deste repositório em `connectors/rust/target/release`), o script aponta o perfil **`local_admin`** (`PROFILE=` muda o nome) para `http://localhost:8080` e para o novo token: se o perfil existe, só o `url` e o `token` mudam (o token vira `token-file`, apontando para `docker/.local/admin-token`); se não existe, ele é criado e vira o **padrão**. Depois, `taba-cli topic list` funciona sem opções. `--no-profile` pula o passo; sem `taba-cli` ele é pulado, com o comando para rodar à mão. O arquivo de perfis é o de [20-cli.md](20-cli.md#perfis) (`TABA_CLI_CONFIG` muda o caminho).
4. **Cria os tópicos** (as filas primeiro, porque o distribuidor só copia para as filas que existem na hora em que publica) e **publica** as mensagens com `taba-cli publish --count`, em contêineres paralelos.

| Tópico | Tipo | Conteúdo |
|---|---|---|
| `demo-orders-billing` | fila | 100.000 mensagens (cópias de `demo-orders`) |
| `demo-orders-stock` | fila | 100.000 mensagens (cópias de `demo-orders`) |
| `demo-events-audit` | fila | 100.000 mensagens (cópias de `demo-events`): **a fila barulhenta** |
| `demo-orders` | distribuidor, prefixo `demo-orders-` | recebe 100.000 publicações; não guarda nada |
| `demo-events` | distribuidor, prefixo `demo-events-` | recebe 100.000 publicações; não guarda nada |
| `demo-payments-fifo` | fila FIFO | 10.000 mensagens (10% da quantidade), publicadas direto: 20 contas (`account-01` … `account-20`) × 500, numeradas com `seq` 1…500 |

Assim as três filas terminam com 100.000 mensagens cada (mais as filas `-dead-letter`, vazias; a fila FIFO tem as 10.000 acima), e os dois distribuidores é que recebem as 200.000 publicações. O que muda são os grupos ([12-entrega.md](12-entrega.md)):

- **`demo-payments-fifo` (FIFO):** cada conta é um grupo (`groupId`) e a fila mantém a ordem *dentro* do grupo: consumir devolve `seq` 1, 2, 3… de cada conta (`taba-cli consume demo-payments-fifo --max 10`). Toda mensagem tem `deduplicationId` (`account-NN-seq`), porque a FIFO descarta corpo repetido no mesmo grupo.
- **`demo-orders-*` (equilibradas):** 100 grupos (`customer-001` … `customer-100`) com 1.000 mensagens cada.
- **`demo-events-audit` (barulhenta):** 95% das mensagens (95.000) são de um único grupo, `noisy-integration`, e os outros 5% se espalham em 50 grupos (`service-01` … `service-50`, 100 cada). É o exemplo do vizinho barulhento: a entrega prefere os grupos com menos mensagens, então quem consome esta fila recebe primeiro as mensagens `service-NN`. Para ver: `taba-cli stats groups demo-events-audit` (ou `/stats/topics/demo-events-audit/groups`) mostra `noisy-integration` com `share` 0,95, e `/stats/topics/demo-events-audit?scope=node` mostra `noisyShare` ≈ 0,95 e a condição `noisy-group` ([13-observabilidade.md](13-observabilidade.md)). O detalhe do tópico na visão do cluster (sem `scope=node`) junta as listas de grupos de todos os nós e também dá `noisyShare` ≈ 0,95 com a condição; a **lista** (`/stats/topics`) dá um **limite inferior** (≈ 0,33 com três nós, porque cada nó guarda um terço das mensagens) e **não** levanta a condição.

No fim o script imprime a profundidade de cada fila e deixa o cluster no ar: explore (`docker compose run --rm taba-cli tui`, `stats topics`, `consume`) e apague tudo com `docker/cluster.sh down`. Com `--messages N`, as quantidades escalam (N por distribuidor, 95% barulhentas); os 100.000 acima são o padrão.

> O tempo de publicação depende da máquina (cada publicação espera o quórum, passando pelo HAProxy); o script imprime quanto levou. A falha de qualquer publicador interrompe o script com erro.

## Estratégia: o que cada nível protege

| Risco | Onde se pega |
|---|---|
| Regra pura errada (quórum, anel, faixa de ID) | `U` |
| Contrato HTTP quebrado (status, corpo, erro) | `I` |
| Perda de mensagem, quórum, split, votação, freezing, sincronização | `C` (determinístico, com falha injetada) |
| Segurança de TLS e rotação de certificados | `RealCluster` (TCP real) |
| Integração real (imagem, Compose, HAProxy, `SIGTERM`) | `validate.sh` |
| Conector divergente do contrato | `K` |

⬜ **Faltam:** testes de **desempenho e carga** (as metas de velocidade e custo não têm benchmark), de **Kubernetes** e a **fixtures da suíte de conformidade** entre conectores (pares requisição/resposta; os cenários e os drivers existem, [32-roadmap.md](32-roadmap.md)). `docker/test-cpu.sh` é um roteiro de medição de CPU.

## Problemas conhecidos

O teste desligado com `#[ignore]` por falhar de forma intermitente no CI, com o que se sabe da causa e o próximo passo, está em [36-problemas-conhecidos.md](36-problemas-conhecidos.md).

## Fontes e provas

- `crates/taba-node/tests/*.rs` e `tests/common/{mod,cluster,real,otlp}.rs`, `src/cluster/transport/memory`, `src/core/clock`, `tests/uc_coverage.rs`, `docker/{cluster,validate,seed-demo}.sh`, `connectors/rust/**/tests.rs`, `connectors/csharp/Taba.Client.Tests`, `connectors/contract`.
- O placar "702 de 885" e a falha da coluna "Testes" foram **executados** em 2026-10-13 (`cargo test --test uc_coverage -- --nocapture`). Também **executados e verdes** nessa data: `cargo test --lib` (**509 testes unitários**, 2,25 s) e os arquivos `topics` (21), `messages` (41), `failures` (21), `freezing` (5) e `drain_cluster` (7). **O restante da suíte não foi executado** nesta verificação: a máquina ficou sem espaço em disco no *link* (`LNK1201`), o problema do `target/` descrito em [24-convencoes.md](24-convencoes.md).
- Casos de uso: todos (cada teste cita os seus); veja [26a](26a-casos-de-uso-implementados.md).
- Histórico: `doc/20-casos-de-uso.md` (19.4, 19.5), `18-estrutura-codigo.md` (17.5).
