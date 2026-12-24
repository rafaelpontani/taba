---
título: "Problemas conhecidos: abertos"
resumo: "Os testes intermitentes e problemas conhecidos ainda abertos (ou reabertos): cada um com status, datas, a causa achada até agora, o próximo passo e o histórico de ocorrências e tentativas. Os corrigidos estão no 36f."
tipo: referência
status: parcial
verificado-em: 2026-12-24 @ 9a59c78
fontes: [.github/workflows/release.yml, .github/workflows/codeql.yml, crates/taba-node/tests/backup.rs, connectors/pulumi/scripts/generate.sh, crates/taba-node/src/cluster/recovery/mod.rs, crates/taba-node/src/cluster/recovery/restoration.rs, crates/taba-node/src/cluster/recovery/finish.rs, crates/taba-node/tests/restore_lives.rs, crates/taba-node/tests/regroup.rs, crates/taba-node/src/engine/messages/blocks.rs, connectors/gateway-contract/drivers/go/main.go, connectors/gateway-contract/scenarios/aws/sqs-standard.scn, connectors/gateway-contract/scenarios/taba/limits-sqs.scn, crates/taba-node/tests/partition.rs, crates/taba-node/tests/batch.rs, crates/taba-node/src/cluster/replication/definitions.rs, crates/taba-node/tests/cold_start.rs, crates/taba-node/src/cluster/channel/mod.rs, crates/taba-node/tests/channel.rs, crates/taba-node/tests/failures.rs, crates/taba-node/tests/replication.rs, crates/taba-node/tests/notify.rs, crates/taba-node/tests/common/cluster.rs, crates/taba-node/src/cluster/sync/mod.rs, crates/taba-node/src/cluster/service/mod.rs]
---

# Problemas conhecidos: abertos

> Leia antes: [25-testes.md](25-testes.md).

Este arquivo guarda as seções dos problemas **abertos** (`Aberto` ou `Reaberto`). O índice deles, onde fica cada arquivo e o padrão de uma seção estão no [36-problemas-conhecidos.md](36-problemas-conhecidos.md); os corrigidos estão no [36f-problemas-conhecidos.md](36f-problemas-conhecidos.md).

## KI-056: Um stream com registros apagado pelo ifEmpty logo depois de o primário reiniciar

**Status:** Aberto · **Achado em:** 2026-12-24 · **Corrigido em:** —

- **Onde:** `ensure_stream_empty` (`crates/taba-node/src/http/topics/mod.rs`), a verificação do `DELETE /topics/{topic}?ifEmpty=true` num stream.
- **Sintoma:** `204`, e o stream é apagado com os registros, onde se espera `409 topic.not-empty`.
- **Causa:** a verificação dá por vazia uma partição cujo `endOffset` não passa do `startOffset`, e o `endOffset` é o fim confirmado, que um primário recém-reiniciado conta a partir de 0 até uma réplica fazer fetch nele ([KI-055](36f-problemas-conhecidos.md#ki-055-o-fim-confirmado-de-um-stream-lido-antes-de-um-primário-reiniciado-o-saber)). Reproduzido com os fetches para o nó reiniciado retidos (uma mudança temporária do teste do KI-055): as 3 execuções em que ele liderava a partição e respondeu `endOffset` 0 apagaram o stream com o registro; as outras 9 responderam `409`.
- **Risco:** só no momento entre o reinício do primário e o primeiro fetch de uma réplica, e por mais tempo se nenhuma réplica o alcançar. O `DELETE` sem `ifEmpty` apaga os registros de propósito e não é afetado.
- **Próximo passo:** decidir pelo fim do log do primário, não pelo fim confirmado (um registro ainda não confirmado também é um registro), com um teste que retém os fetches e espera `409`.

**Histórico**

| Data | Evento |
|---|---|
| 2026-12-24 | Achado ao ler quem mais usa o `endOffset` do KI-055, e reproduzido como acima. |

## KI-054: Uma exclusão que não termina numa caça sobrecarregada

**Status:** Aberto · **Achado em:** 2026-12-24 · **Corrigido em:** —

- **Teste:** `transactions_cluster.rs` › `an_open_transaction_survives_the_loss_of_its_coordinator_and_of_the_partitions_it_led` (UC-TRX-020).
- **Sintoma:** `waited 60 s for: the coordinator was excluded`; um nó fica tentando entrar e é recusado com `cluster.node-frozen` (mais de 1.000 tentativas).
- **Causa:** não identificada. No log, canais entre nós que não estavam isolados também caíram, sob carga, logo antes das votações.
- **Próximo passo:** rodar `PAR=10 docker/hang-hunt.sh transactions_cluster` de novo e seguir, pelo id do nó, quem votou em quem e qual nó ficou congelado.

**Histórico**

| Data | Evento |
|---|---|
| 2026-12-24 | Falhou uma vez em 250 execuções do arquivo, 10 por vez, na caça do [KI-053](36f-problemas-conhecidos.md#ki-053-testes-de-transação-que-falhavam-sob-carga-e-um-ack-que-nunca-fechava-o-quórum). |

## KI-050: Um teste de cluster que escolhe uma porta e a perde para outro teste

**Status:** Aberto · **Achado em:** 2026-12-15 · **Corrigido em:** —

- **Teste:** `cluster.rs` › `the_first_node_starts_the_cluster_even_when_the_balancer_sends_the_listing_to_itself` (UC-ING-005).
- **Sintoma:** `Bind { name: "of the cluster", addr: 127.0.0.1:39961, source: AddrInUse }` em `cluster.rs:84`, no runner amd64; o mesmo código tinha passado no pull request anterior, e 6 execuções seguidas numa máquina de desenvolvimento passaram.
- **Causa:** o teste pede ao sistema uma porta livre com `bind("127.0.0.1:0")` e **solta** o listener antes de o nó abri-la; outro teste do mesmo binário, que também abre a porta 0, pode receber essa porta nesse intervalo.
- **Próximo passo:** deixar o nó abrir a porta 0 e ler a porta que recebeu (como os outros testes), ou tentar de novo com outra porta quando o bind falhar com `AddrInUse`.

**Histórico**

| Data | Evento |
|---|---|
| 2026-12-15 | Falhou uma vez no job `Server (build and tests, amd64)` do pull request "Release v0.3.32"; passou quando o job rodou de novo. |

## KI-048: Uma cópia que não fica sabendo de uma entrega numa fila comum

**Status:** Aberto · **Achado em:** 2026-12-05 · **Corrigido em:** —

- **Teste:** `batch.rs` › `on_a_plain_queue_the_owner_delivers_alone_and_the_other_nodes_learn_of_the_delivery_after` (UC-ENT-032).
- **Sintoma:** `waited 60 s for: every copy knows the delivery`; os três nós seguem vivos, com as varreduras no log.
- **Causa:** não identificada. A leitura que encaixa, sem confirmação: o aviso de entrega que o dono manda depois (D199) chega a uma réplica antes do commit da publicação (o quórum é de 2 em 3), é descartado e nada o reenvia. Se for isso, a réplica que assumisse a mensagem a entregaria de novo (o que "ao menos uma vez" permite).
- **Próximo passo:** rodar `docker/hang-hunt.sh batch on_a_plain_queue` e registrar, em cada nó, a chegada do commit e do aviso de entrega.

**Histórico**

| Data | Evento |
|---|---|
| 2026-12-05 | Falhou numa execução completa de `cargo test -p taba-node` no Windows e em 1 de 5 execuções seguidas do arquivo `batch` (nas outras 4, os 10 testes passaram em 3 s). |
| 2026-12-23 | Um efeito que essa leitura explicaria, uma vez numa caça sobrecarregada de `transactions_cluster.rs` › `a_transaction_whose_coordinator_was_lost_before_deciding_can_be_sent_again`: perdido o dono, a transação abortou com `message.stale-receipt` (nada aplicado, a mensagem é entregue de novo). Não apareceu mais nas execuções seguintes; a causa não foi identificada. |
| 2026-12-24 | O mesmo efeito no mesmo teste, uma vez em 250 execuções de `transactions_cluster.rs`, 10 por vez. |

## KI-047: A primeira produção do driver Go no Kafka 3.9 logo depois de criar um tópico

**Status:** Aberto · **Achado em:** 2026-12-05 · **Corrigido em:** —

- **Teste:** `connectors/gateway-contract-broker/run.sh --protocol kafka --target reference --version 3.9 go` (contrato do gateway Kafka, alvo de referência: o Apache Kafka, sem o Taba), variante `go-current` (franz-go 1.20.5).
- **Sintoma:** 31 de 41 linhas passaram. `produce-fetch.scn:3` e `groups.scn:4`, a primeira produção depois de um `createTopic`, falharam com `record failed after being retried too many times`; as outras 8 falhas são consequência (o registro perdido desloca offsets e valores). O mesmo driver no Kafka 4.1, na mesma execução, passou nas 41.
- **Causa:** não identificada. A leitura que encaixa, sem confirmação: o broker ainda não publicou o líder da partição nova, e as 10 novas tentativas (`RecordRetries(10)`) se esgotam antes.
- **Próximo passo:** na próxima falha, ligar o log do franz-go no driver para ver o erro de cada tentativa; se for o líder ainda não publicado, o `createTopic` do driver passa a esperar os metadados mostrarem o líder de cada partição.

**Histórico**

| Data | Evento |
|---|---|
| 2026-12-05 | Falhou numa execução local completa do alvo de referência; 3 execuções seguidas só do driver Go no Kafka 3.9 passaram (41/41). |

## KI-042: A verificação de um release e o CodeQL parados pelo limite de API do repositório

**Status:** Aberto · **Achado em:** 2026-12-03 · **Corrigido em:** —

- **Onde:** o job `Verify alignment` do `release.yml` (job `verify`) e os jobs `CodeQL` (`codeql.yml`, envio dos resultados), na candidata `v0.3.26-rc.1` e no pull request "Release v0.3.26" (#163).
- **Sintoma:** `##[error]attestation \`terraform-provider-taba_…zip\`` em 9 arquivos do provider Terraform na primeira tentativa; na segunda, toda verificação do job falhou (`git \`v0.3.26-rc.1\``, as imagens, o Release, `SHA256SUMS`), cada uma com `API rate limit exceeded for installation` (`403`). Na mesma hora os jobs do CodeQL (`rust`, `actions`, `csharp`) falharam no envio com a mesma mensagem. Os mesmos arquivos conferidos localmente com `gh attestation verify` passaram.
- **Causa:** o `GITHUB_TOKEN` dos workflows divide uma cota por hora do repositório (a instalação do GitHub Actions). Em cerca de uma hora essa cota foi para: o release da candidata (46 arquivos), o `verify` dele, que chama a API uma vez por arquivo (`gh attestation verify`) e por tag, imagem e chart, o CI, o CodeQL e o Fuzzing de dois pull requests e os builds de um merge em `release`, além de cada nova tentativa. Os providers Terraform e Pulumi aumentaram o número de arquivos de um Release, e com ele o número de chamadas do `verify`.
- **Próximo passo:** deixar o `verify` mais barato: conferir as atestações dos arquivos do Release com uma chamada onde o `gh` permitir (ou uma amostra mais o `SHA256SUMS`, cuja atestação cobre o resto), e parar no primeiro `API rate limit exceeded` com uma mensagem que diga isso, em vez de marcar cada verificação seguinte como falha. Evitar disparar um run novo enquanto um release é verificado (um merge em `release` logo depois de uma candidata).
- **Não fazer:** tratar um `Verify alignment` vermelho como release quebrado sem ler a mensagem: um `403` de limite não diz nada sobre os arquivos publicados. Não repetir num laço: cada tentativa gasta mais da mesma cota.
- **Contorno:** esperar a cota da hora renovar e executar de novo o job que falhou (`gh run rerun <run> --failed`).

**Histórico**

| Data | Evento |
|---|---|
| 2026-12-03 | Achado na `v0.3.26-rc.1`: o `Verify alignment` falhou duas vezes (atestações do provider Terraform, depois toda verificação com `API rate limit exceeded for installation`), e o CodeQL falhou no envio no #163 e no merge do #164. Passou depois que a cota renovou, executado de novo às 18h08 (Brasília): o `verify` da candidata (terceira tentativa) e o CodeQL. A final `v0.3.26`, publicada às 18h28 sem outro run ao mesmo tempo, passou no `verify` na primeira tentativa. |

## KI-038: A verificação dos SDKs do Pulumi que para sem mensagem no CI

**Status:** Aberto · **Achado em:** 2026-11-26 · **Corrigido em:** —

- **Onde:** job `Pulumi provider (unit tests and generated SDKs)` do `ci.yml`, passo `connectors/pulumi/scripts/test.sh sdks` (que roda o `connectors/pulumi/scripts/generate.sh`).
- **Sintoma:** o passo termina com `Process completed with exit code 1` uns 70 s depois de `[converter plugin terraform-1.4.0] installing`, sem nenhuma outra linha: nem o `schema.json or an SDK changed` da verificação, nem um erro do `tfgen`. Visto uma vez, no pull request #131 do Dependabot (rusqlite 0.42 → 0.43, que não mexe no provider Pulumi), em 2026-11-23; o mesmo job passou no #130 e no #132 no mesmo dia, e no #131 quando executado de novo em 2026-11-26.
- **Causa:** não identificada. Os passos do `generate.sh` que baixam módulos Go (`go get` do SDK do Pulumi e dos pisos, `go mod tidy`) mandavam a saída e os erros para `/dev/null`, então uma falha ali (um proxy de módulos que não respondeu, por exemplo) termina o script sem mensagem; é a leitura mais provável, não confirmada.
- **Próximo passo:** esses passos agora gravam a saída num arquivo que é mostrado quando falham. Na próxima ocorrência, o log do job mostra o erro do `go get` ou do `go mod tidy`.
- **No Windows (outra causa, corrigida):** a mesma verificação falhava sempre num clone do Windows com `core.autocrlf`, com `unable to convert HCL example for Pulumi entity '#/resources/taba:index/token:Token'` e o exemplo do `Token` sumindo do schema e dos quatro SDKs. A documentação do provider Terraform sai com CRLF ali, e a expressão regular do `connectors/pulumi/provider/docs_edits.go` que tira o bloco `lifecycle` do exemplo do token só conhecia `
`, então o bloco ficava e o conversor descartava o exemplo. A expressão agora aceita `
`; teste `connectors/pulumi/provider/resources_test.go::TestDocsEditsRemoveTheLifecycleBlockWithAnyLineEnd` (UC-IAC-035), e o `test.sh sdks` passou no Windows depois dela. Não explica a falha no CI, cujo checkout é LF. A raiz da falha no Windows, o CRLF no checkout, também saiu: o `.gitattributes` faz as fontes Go e a documentação e os exemplos do provider Terraform saírem com LF ([PRB-113](30-decisoes.md#problemas-resolvidos-prb)).
- **Não fazer:** repetir o passo num laço sem saber o que falhou.

**Histórico**

| Data | Evento |
|---|---|
| 2026-11-23 | Falhou no pull request #131 sem mensagem; passou no #130 e no #132 no mesmo dia. |
| 2026-11-26 | Passou ao executar de novo no #131. Os passos de download do `generate.sh` agora mostram seus erros. No Windows a verificação falhou duas vezes seguidas com o exemplo do token descartado (CRLF na documentação); a edição da documentação agora aceita CRLF e a verificação passou. |

## KI-034: Um nó reiniciado na tabela junto com o antigo numa caça sobrecarregada

**Status:** Aberto · **Achado em:** 2026-11-10 · **Corrigido em:** —

- **Teste:** `tests/failures.rs::a_node_that_restarts_with_the_same_address_waits_for_the_vote_and_joins_as_a_new_node` (UC-CNC-002, UC-CNC-007, UC-FRZ-005, UC-CAN-014).
- **Sintoma:** `the new node's request waited for the end of the vote`: uma tabela teve o nó antigo e o novo juntos por um instante. Uma vez em 80 execuções de `ROUNDS=10 KEEP_GOING=1 docker/hang-hunt.sh failures`, numa rodada em que a suíte completa (`cargo test`) também rodava na mesma máquina (a mesma rodada teve outras falhas e travamentos de sobrecarga). A mesma caça repetida com a máquina livre (80 execuções) não falhou.
- **Causa:** não confirmada. Leitura do log guardado (2026-11-26, `target/hunt-failures-loaded/run_7_1.log`; o cluster deste teste é o do nó antigo `…72b8…`, reiniciado como `…7352…` na mesma porta do cluster): o voto alcançou o quórum às 36.635, um nó tirou o antigo da tabela às 38.308 (`node out of the cluster reason=Vote`, depois do `unregister` retido), e 3 ms depois o outro abriu **um voto novo contra o mesmo nó antigo** (`yes=1 healthy=2`): para ele o nó antigo ainda era membro. O nó novo se registrou na versão 5 e, 160 ms depois, um nó descartou uma versão 5 com `member change that does not fit the table: ignored`. É a assinatura de uma tabela que aceitou o ingresso como a sua versão 4 com o nó antigo ainda nela, e depois descartou a exclusão (versão 4, não está à frente) e o ingresso (versão 5, o nó já membro). A fase 1 de uma mudança de membros não confere a versão da tabela do participante: [D244](30-decisoes.md). O log não diz qual nó escreve cada linha, então o caminho que deixou o participante atrás não foi confirmado.
- **Próximo passo:** repetir a caça com a [D244](30-decisoes.md) implementada (o nó com a tabela divergente agora toma a dos pares) e, sem nova falha, mover para os corrigidos. O aviso de `cluster/members` agora nomeia seu nó e o teste falha com a versão da tabela que tinha os dois nós (`taba.members.changed`): a próxima caça que falhar confirma o caminho.
- **Não fazer:** aumentar o prazo da chamada retida.

**Histórico**

| Data | Evento |
|---|---|
| 2026-11-10 | Uma falha numa caça sobrecarregada (a suíte completa rodando ao mesmo tempo); nenhuma na repetição limpa de 80 execuções. |
| 2026-11-26 | Leitura do log guardado: uma tabela que aceitou o ingresso antes da exclusão e depois descartou os dois quadros (`does not fit the table ... version=5`). Registrado como D244 (fase 1 sem a versão da tabela); o servidor não mudou. |
| 2026-12-01 | O teste não amostra mais as tabelas a cada 5 ms: cada versão de tabela que os nós 1 e 2 aplicam é um evento `taba.members.changed` com seus membros, e o teste confere todas (um estado mais curto que 5 ms podia passar entre duas amostras). O aviso `member change that does not fit the table` agora leva o `node` que o escreve e a mudança, que é o próximo passo acima. |
| 2026-12-10 | D244 implementada: um quadro `membership` de uma mudança que o nó nunca aplicou, ou que não cabe na tabela, mostra a divergência, e o nó toma a tabela de versão mais alta dos membros (`tests/channel.rs::a_node_whose_table_diverged_takes_the_peers_table_when_a_frame_shows_it`). A caça ainda não foi repetida. |

## KI-005: Teste de reinício da FIFO que espera 30 s numa execução combinada

**Status:** Aberto · **Achado em:** 2026-10-22 · **Corrigido em:** —

- **Teste:** `fifo.rs` › `a_restart_keeps_the_busy_groups_and_the_rows_that_deduplicate` e, com o mesmo sintoma, `messages.rs` › `stopping_saves_memory_to_disk_and_the_next_start_resumes_it` (os dois reiniciam um nó sobre o disco da vida anterior).
- **Sintoma:** `waited 30 s for: the folders of the previous lives to be restored` (o `TestNode` espera a restauração do disco que assume antes de devolver). Visto em 2 de 4 execuções combinadas (os binários `fifo`, `messages`, `volatile`, `operations`, `topics` e `auth` um depois do outro, e a suíte completa); sozinho passou 8 vezes seguidas, e 12 execuções do binário `fifo` inteiro e mais 5 combinadas com os logs ligados não falharam.
- **Causa:** não confirmada. A leitura que encaixa (achada em 2026-11-10, sem uma execução que falhasse): o `Recovery::drop_lives` tentava **uma vez** apagar a pasta de cada vida restaurada. No Windows um arquivo que outro handle segura sem permitir a exclusão não pode ser apagado: o SQLite abre seus arquivos assim, e também pode um antivírus ou o indexador lendo um arquivo novo. Um handle ainda aberto por um instante (uma conexão ao banco da vida sendo fechada, uma varredura) fazia o `remove_dir_all` falhar, a pasta ficava, e a espera do `TestNode` pelas pastas sumirem se esgotava. Bate com o que foi visto (só no Windows, só em execuções combinadas, que gravam e varrem mais arquivos, e nunca sozinho), mas nenhuma execução que falhou foi guardada para mostrar o aviso `could not delete the folder of a restored life`.
- **Correção (2026-11-10, no servidor, ainda não confirmada como a deste problema):** o `drop_lives` tenta de novo (mais 5 vezes, uns 3 s ao todo) enquanto a pasta ainda está lá, e diz quantas tentativas levou. Teste de Windows `tests/restore_lives.rs::the_folder_of_a_restored_life_is_deleted_even_if_a_file_in_it_is_held_for_a_moment` (UC-RTN-049): um arquivo seguro como o SQLite o segura faz a primeira remoção falhar, e a pasta some quando o handle fecha; com uma tentativa só, falha.
- **Próximo passo:** a falha agora traz o evento `taba.restore.lives_dropped` do nó (`kept` ou `failed`, com seus campos). Antes disso, nas próximas execuções combinadas no Windows, procurar `could not delete the folder of a restored life` ou `deleted after a retry` no log; se a falha voltar sem nenhum dos dois, a causa é outra (a restauração não terminou: `the folders of the previous lives stay`). Fica aberto até lá.

**Histórico**

| Data | Evento |
|---|---|
| 2026-10-22 | Achado ao mover os testes de integração para o perfil de um nó: falhou em duas execuções combinadas, passou sozinho e com os logs ligados nas seguintes. |
| 2026-10-22 | Falhou em duas execuções completas seguidas (`cargo test --no-fail-fast`, `waited 30 s`, em `common/cluster.rs`); o binário `fifo` sozinho passou 4 vezes e uma terceira execução completa não falhou. A causa continua sem identificação. |
| 2026-10-22 | Três execuções completas (`cargo test -p taba-node --no-fail-fast`) falharam com o mesmo `waited 30 s` e uma, sem o teste novo de `messages.rs`, passou. Falhou em `messages.rs` › `stopping_saves_memory_to_disk_and_the_next_start_resumes_it` (duas vezes) e em `fifo.rs` › `a_restart_keeps_the_busy_groups_and_the_rows_that_deduplicate`; o binário `messages` sozinho passou 3 vezes seguidas e o teste sozinho, 3. A causa segue sem identificação (não é um teste só). |
| 2026-10-23 | O `messages.rs` › `stopping_saves_memory_to_disk_and_the_next_start_resumes_it` falhou com o mesmo `waited 30 s for: the folders of the previous lives to be restored` em 2 de 6 execuções completas (`cargo test -p taba-node --no-fail-fast`, o binário `messages` levando 34 s em vez de 2 s), enquanto um cluster Docker com os dados de teste rodava na mesma máquina; o binário `messages` sozinho passou 5 vezes seguidas. Apareceu enquanto as mudanças de OpenAPI e de portas eram testadas, mas o sintoma, o teste e a espera são os das entradas de 2026-10-22, e nada da restauração do disco foi tocado. A causa continua não identificada. |
| 2026-11-10 | Leitura do código: uma tentativa só de apagar a pasta de uma vida restaurada, que um handle sem permitir a exclusão faz falhar no Windows; a remoção agora tenta de novo (teste de Windows). Não confirmada como a causa: nenhuma execução que falhou foi guardada. |
| 2026-12-01 | A espera do `TestNode` pelas pastas das vidas anteriores agora espera o evento `taba.restore.lives_dropped` do nó e falha na hora com o seu `outcome`: `kept` (com `sent`, `resolved`, `done`, `restoring`) ou `failed` (uma pasta não pôde ser apagada). A próxima falha diz qual caminho deixou as pastas, sem esperar 30 s. O `messages.rs` perdeu seu laço de polling de 25 ms: o início volta quando a vida está resolvida. |
| 2026-12-01 | `the_folder_of_a_restored_life_is_deleted_even_if_a_file_in_it_is_held_for_a_moment` fechava o handle depois de 250 ms fixos, em outra thread: numa máquina lenta o handle podia fechar antes da primeira remoção, e o teste passava sem exercitar a nova tentativa. A remoção agora emite `taba.restore.life_removal_retry` antes de cada nova tentativa, e o teste só fecha o handle quando ele chega. 80 execuções locais de 8 processos ao mesmo tempo (40 do arquivo `restore_lives` inteiro), todas passaram. |

## Lições aprendidas

O que os problemas acima ensinaram, para o próximo ser achado mais rápido (a lista de passos para um agente está no [AGENTS.md](../../AGENTS.md)):

- **Um teste que fica mudo não é um teste lento.** "Has been running for over 60 seconds" **sem nenhum log depois de certo ponto**, nem de um timeout que deveria registrar, quer dizer que o runtime está parado, não esperando. Procure uma trava tomada duas vezes ou uma inversão de ordem de travas, não um timeout para aumentar.
- **Um `std::sync::Mutex` não é reentrante, e um guard vive mais do que parece.** Um temporário no escrutínio de um `match`, `if let`, `while let` ou `for` vive até o fim do bloco inteiro, `else` e braços incluídos (na edição 2024 um `if let` o solta antes do `else`, mas um `match` continua não soltando). Tire o valor numa instrução `let` própria e use-o depois.
- **Um relógio de teste que move tudo de uma vez comprime o tempo.** Um `advance` do relógio manual movia juntos os prazos das mensagens e os prazos do protocolo, então saltos de 8 s a cada 300 ms expiravam registers cujo commit esperava, com razão, uma chamada de 5 s: a rodada quebrava o I5 sem nenhuma parada real ([KI-010](36f-problemas-conhecidos.md#ki-010-um-register-que-verificou-a-mensagem-antes-de-tomá-la)). Um prazo entre nós é medido no relógio monotônico (`Clock::elapsed`), e um teste que só quer dizer "o relógio de parede andou" usa `jump`.
- **Só aparece sob carga.** Essas corridas passam sozinhas e em sequência. Reproduza com vários processos do binário de teste ao mesmo tempo e guarde o log só das execuções que travam.
- **No runtime `current_thread` do `#[tokio::test]` uma trava bloqueada congela tudo**, inclusive os temporizadores, então o teste nunca falha sozinho: o código que chama a função suspeita num teste a roda numa thread própria e espera com `recv_timeout`, para o teste falhar em vez de travar.
- **Tire a pilha, não adivinhe.** O `docker/hang-hunt.sh <arquivo-de-teste> [filtro...]` faz a caçada inteira (carga, logs detalhados só ali, pilha de todas as threads de um processo travado). O `TABA_TEST_LOG` reduz o lugar; a pilha de todas as threads (`gdb -p <pid>`, `thread apply all bt`) dá a linha exata. É mais barato do que mais um dia lendo logs.
- **Procure a família inteira.** O mesmo erro estava no `accept`, e o mesmo formato (um guard no escrutínio) estava em mais três lugares; a inversão de ordem de travas de 2026-10-18 é uma prima. Depois de uma correção, rode `cargo clippy -- -W clippy::significant_drop_in_scrutinee` e as verificações listadas no [AGENTS.md](../../AGENTS.md).
- **Um `waited 30 s` por um estado que nunca chega é uma entrega perdida, não uma lenta.** Pergunte quem deveria enviar, a quem, e quem estava na lista de destinatários naquele instante. Um `broadcast` (ou um quadro do canal) alcança só os peers que existem **agora**: um nó que se registra milissegundos depois, e ainda sincroniza, nunca o recebe, a menos que outro caminho (um `definition-apply` com `spread`, o heartbeat, a própria sincronização) o cubra. Uma nova forma de entregar estado ao cluster precisa desse segundo caminho, ou de uma razão para não precisar.
- **Quando o log não tem nenhuma linha do caminho suspeito, ponha uma, rode de novo e tire.** A execução que falhou na oferta não tinha nenhuma linha sobre a oferta. Linhas temporárias em cada passo (o que foi oferecido, a quem foi enviado, o que cada nó aprendeu), marcadas com uma palavra que se possa buscar (`HUNT`), e a mesma caçada, deram a ordem dos eventos em milissegundos; as linhas foram removidas com `git checkout` antes da correção. Guarde o log capturado (`target/`).
- **Um teste que fabrica o estado de um nó compete com o nó real.** O heartbeat de um par é o estado completo dele e sobrescreve o que o teste injetou; injete de novo até ver o efeito, ou espere o estado real. Uma margem de tempo de poucas centenas de milissegundos não se sustenta num runner carregado: a caça com todos os testes do binário ao mesmo tempo acha (um teste sozinho não falhou em 320 execuções).
- **Veja qual alvo falhou antes de ler o servidor.** A contagem do gateway foi lida no código do nó por um tempo; o job que falhou era o dos emuladores.
- **Um erro do cliente se prova no fio.** Uma captura no namespace de rede do servidor diz quem fecha e se a resposta está bem formada; depois, um invólucro da conexão do cliente e o `httptrace` dizem por quê. A captura tem de começar depois do último restart do container, ou ela vê um namespace antigo.
- **Uma janela mantida aberta por um atraso fixo é um palpite sobre quanto o outro lado demora.** Sob carga o outro lado demorou mais (KI-030), ou um quadro ultrapassou uma chamada (KI-031). Retenha a chamada até o evento que o teste espera (`MemoryNetwork::hold_kind`), e a ordem deixa de depender da máquina.
- **Uma correção não está pronta sem um teste que falha sem ela** (aqui, um que falha por timeout e não travando) e sem repetir a execução que travava.
- **Olhe o que aconteceu antes de teorizar sobre o que poderia.** O item pendente culpava um register expirado; o dump da mensagem que falhou e uma linha de log em cada register mostraram que nada expirou e que uma verificação e uma reserva eram dois passos. Um relatório de falha deve dizer onde a coisa está agora, em cada nó (`diagnosis` no `tests/chaos.rs`).
- **Uma nova tentativa que continua falhando é um estado a inspecionar, não um tempo a esperar.** A primeira nota aqui propunha que o `drain_topic` tentasse de novo; a causa real teria ficado escondida. Manter o cluster de pé depois da falha e comparar a mesma mensagem em cada nó (`memoryMessages`, a tabela `excluded`) achou a causa em uma rodada.

## Fontes e provas

- Os testes citados e `tests/common/cluster.rs` (`NO_VOTE`, `FAST`, `WAIT`, `TABA_TEST_LOG`).
- `src/cluster/channel/mod.rs` (`accept`, `receive`, `sync_members`, `drop_all`, `allow_new_vote`), `src/cluster/backup/evict.rs`, `src/cluster/sync/mod.rs` e `tests/channel.rs` (UC-CAN-029).
- `src/cluster/replication/definitions.rs` (`offer`, `spread`, `relay`, `coordinate`), `src/cluster/service/mod.rs` (`recover_previous_life`, `finish_join`, `activate`) e `tests/cold_start.rs` (UC-RTN-058); a linha do tempo da oferta perdida está no log guardado da caçada de 2026-10-26.
- O travamento de 2026-10-26 foi reproduzido localmente e num container Linux; a pilha, os logs e as contagens de execuções são os da tabela de histórico.
- As falhas foram vistas nos logs do CI do repositório; as datas de "achado" vêm do histórico do git e dos logs.
- KI-042: `.github/workflows/release.yml` (job `verify`) e `.github/workflows/codeql.yml`; os runs da `v0.3.26-rc.1` e do pull request #163.
- KI-038: `connectors/pulumi/scripts/generate.sh` (os passos de download) e `connectors/pulumi/scripts/test.sh` (`sdks`); o log do job no pull request #131.
