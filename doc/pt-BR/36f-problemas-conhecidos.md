---
título: "Problemas conhecidos: corrigidos"
resumo: "Os testes intermitentes e problemas conhecidos já corrigidos, guardados como histórico e para quando um voltar: cada um com causa, correção, verificação e o histórico de ocorrências e tentativas. Os abertos estão no 36a."
tipo: referência
status: parcial
verificado-em: 2026-12-25 @ d7dd5c6
fontes: [connectors/gateway-contract-broker/drivers/kafka/node/driver.js, crates/taba-node/tests/volatile_cluster.rs, connectors/gateway-contract-broker/drivers/amqp/rust/src/main.rs, connectors/gateway-contract/drivers/java/build-and-run.sh, connectors/terraform/scripts/verify-release.sh, connectors/gateway-contract/drivers/run.sh, crates/taba-node/src/cluster/recovery/mod.rs, crates/taba-node/src/cluster/recovery/restoration.rs, crates/taba-node/src/cluster/recovery/finish.rs, crates/taba-node/tests/restore_lives.rs, crates/taba-node/tests/regroup.rs, crates/taba-node/src/engine/messages/blocks.rs, connectors/gateway-contract/drivers/go/main.go, connectors/gateway-contract/scenarios/aws/sqs-standard.scn, connectors/gateway-contract/scenarios/taba/limits-sqs.scn, crates/taba-node/tests/partition.rs, crates/taba-node/tests/batch.rs, crates/taba-node/src/cluster/replication/definitions.rs, crates/taba-node/tests/cold_start.rs, crates/taba-node/src/cluster/channel/mod.rs, crates/taba-node/tests/channel.rs, crates/taba-node/tests/failures.rs, crates/taba-node/tests/replication.rs, crates/taba-node/tests/notify.rs, crates/taba-node/tests/common/cluster.rs, crates/taba-node/src/cluster/sync/mod.rs, crates/taba-node/src/cluster/service/mod.rs, .github/workflows/build-connector-java.yml, .github/workflows/contract-gateway.yml, connectors/omb/lib.sh]
---

# Problemas conhecidos: corrigidos

> Leia antes: [25-testes.md](25-testes.md).

Este arquivo guarda as seções dos problemas já **corrigidos**, como histórico e para quando um voltar; a tabela abaixo é o índice deles. Os abertos estão no [36a-problemas-conhecidos.md](36a-problemas-conhecidos.md), com o índice no [36-problemas-conhecidos.md](36-problemas-conhecidos.md), que também tem o padrão de uma seção e as regras para mudar uma de arquivo. Uma seção daqui nunca é apagada: se o problema voltar, ela volta para o [36a-problemas-conhecidos.md](36a-problemas-conhecidos.md) como `Reaberto`.

| Código | Problema | Status | Achado em | Corrigido em |
|---|---|---|---|---|
| KI-057 | [Um nó conectado cujas mensagens prontas ninguém pede](#ki-057-um-nó-conectado-cujas-mensagens-prontas-ninguém-pede) | Corrigido | 2026-12-25 | 2026-12-25 |
| KI-056 | [Um stream com registros apagado pelo ifEmpty logo depois de o primário reiniciar](#ki-056-um-stream-com-registros-apagado-pelo-ifempty-logo-depois-de-o-primário-reiniciar) | Corrigido | 2026-12-24 | 2026-12-25 |
| KI-055 | [O fim confirmado de um stream lido antes de um primário reiniciado o saber](#ki-055-o-fim-confirmado-de-um-stream-lido-antes-de-um-primário-reiniciado-o-saber) | Corrigido | 2026-12-24 | 2026-12-24 |
| KI-053 | [Testes de transação que falhavam sob carga, e um ack que nunca fechava o quórum](#ki-053-testes-de-transação-que-falhavam-sob-carga-e-um-ack-que-nunca-fechava-o-quórum) | Corrigido | 2026-12-23 | 2026-12-23 |
| KI-052 | [Testes de stream que falhavam quando a máquina parava por meio segundo](#ki-052-testes-de-stream-que-falhavam-quando-a-máquina-parava-por-meio-segundo) | Corrigido | 2026-12-23 | 2026-12-23 |
| KI-051 | [Uma criação de tópico do driver Node que falha antes de o broker ter o metadado](#ki-051-uma-criação-de-tópico-do-driver-node-que-falha-antes-de-o-broker-ter-o-metadado) | Corrigido | 2026-12-22 | 2026-12-22 |
| KI-049 | [Um teste que contava com o anel dando uma fila ao nó novo](#ki-049-um-teste-que-contava-com-o-anel-dando-uma-fila-ao-nó-novo) | Corrigido | 2026-12-08 | 2026-12-09 |
| KI-046 | [Testes que ainda dependiam de tempo](#ki-046-testes-que-ainda-dependiam-de-tempo) | Corrigido | 2026-12-05 | 2026-12-05 |
| KI-045 | [Uma fila dada por vazia depois de um segundo sem resposta](#ki-045-uma-fila-dada-por-vazia-depois-de-um-segundo-sem-resposta) | Corrigido | 2026-12-05 | 2026-12-05 |
| KI-044 | [Uma exclusão medida a partir do fim de uma parada que levou segundos](#ki-044-uma-exclusão-medida-a-partir-do-fim-de-uma-parada-que-levou-segundos) | Corrigido | 2026-12-05 | 2026-12-05 |
| KI-043 | [Uma tag de entrega desconhecida que o driver Rust viu como aceita](#ki-043-uma-tag-de-entrega-desconhecida-que-o-driver-rust-viu-como-aceita) | Corrigido | 2026-12-03 | 2026-12-08 |
| KI-041 | [Uma rodada de caos que não fez nada porque toda primeira publicação esperou um nó mudo](#ki-041-uma-rodada-de-caos-que-não-fez-nada-porque-toda-primeira-publicação-esperou-um-nó-mudo) | Corrigido | 2026-11-28 | 2026-11-28 |
| KI-040 | [Os drivers Java do contrato do gateway que não acham o plugin de dependências do Maven](#ki-040-os-drivers-java-do-contrato-do-gateway-que-não-acham-o-plugin-de-dependências-do-maven) | Corrigido | 2026-11-26 | 2026-12-09 |
| KI-039 | [Um nó drenado conferido pela mensagem antiga depois que a sincronização a trouxe de volta](#ki-039-um-nó-drenado-conferido-pela-mensagem-antiga-depois-que-a-sincronização-a-trouxe-de-volta) | Corrigido | 2026-11-26 | 2026-11-26 |
| KI-037 | [Dois testes do backup que consomem menos mensagens do que o bucket devolveu](#ki-037-dois-testes-do-backup-que-consomem-menos-mensagens-do-que-o-bucket-devolveu) | Corrigido | 2026-11-17 | 2026-12-01 |
| KI-036 | [Um grep -q no fim de um pipe que reprova uma conferência que passou](#ki-036-um-grep--q-no-fim-de-um-pipe-que-reprova-uma-conferência-que-passou) | Corrigido | 2026-11-17 | 2026-11-17 |
| KI-035 | [Drivers Java do contrato do gateway que dividem a pasta inteira do Maven](#ki-035-drivers-java-do-contrato-do-gateway-que-dividem-a-pasta-inteira-do-maven) | Corrigido | 2026-11-17 | 2026-11-17 |
| KI-033 | [Um register pendente na secundária conferido antes de chegar](#ki-033-um-register-pendente-na-secundária-conferido-antes-de-chegar) | Corrigido | 2026-11-10 | 2026-11-10 |
| KI-032 | [Uma entrega conferida nas cópias antes de elas saberem dela](#ki-032-uma-entrega-conferida-nas-cópias-antes-de-elas-saberem-dela) | Corrigido | 2026-11-10 | 2026-11-10 |
| KI-031 | [Uma exclusão cujas duas fases não são contadas nos dois nós](#ki-031-uma-exclusão-cujas-duas-fases-não-são-contadas-nos-dois-nós) | Corrigido | 2026-11-10 | 2026-11-10 |
| KI-030 | [Um nó reiniciado no mesmo endereço que entra fora da janela da votação](#ki-030-um-nó-reiniciado-no-mesmo-endereço-que-entra-fora-da-janela-da-votação) | Corrigido | 2026-11-10 | 2026-11-10 |
| KI-029 | [Um aviso de falha que conta reconexões do canal sob carga](#ki-029-um-aviso-de-falha-que-conta-reconexões-do-canal-sob-carga) | Corrigido | 2026-11-10 | 2026-11-10 |
| KI-028 | [Um novo prazo que não chega a todas as cópias em 30 s no arm64](#ki-028-um-novo-prazo-que-não-chega-a-todas-as-cópias-em-30-s-no-arm64) | Corrigido | 2026-11-09 | 2026-12-07 |
| KI-027 | [Um teste de token que achou um pedaço do segredo no sal](#ki-027-um-teste-de-token-que-achou-um-pedaço-do-segredo-no-sal) | Corrigido | 2026-11-09 | 2026-11-09 |
| KI-026 | [Uma mensagem confirmada trazida de volta por uma vida mais antiga](#ki-026-uma-mensagem-confirmada-trazida-de-volta-por-uma-vida-mais-antiga) | Corrigido | 2026-11-09 | 2026-11-09 |
| KI-025 | [Uma votação da partida a frio que não fecha em 30 s](#ki-025-uma-votação-da-partida-a-frio-que-não-fecha-em-30-s) | Corrigido | 2026-11-09 | 2026-11-09 |
| KI-024 | [Uma sondagem que não termina com o nó faltando em 30 s](#ki-024-uma-sondagem-que-não-termina-com-o-nó-faltando-em-30-s) | Corrigido | 2026-11-09 | 2026-11-09 |
| KI-023 | [Um nó excluído enquanto sincroniza que não consegue voltar](#ki-023-um-nó-excluído-enquanto-sincroniza-que-não-consegue-voltar) | Corrigido | 2026-11-09 | 2026-11-10 |
| KI-022 | [Um ReceiveMessage grande do SDK Go antigo que perde a conexão sob carga](#ki-022-um-receivemessage-grande-do-sdk-go-antigo-que-perde-a-conexão-sob-carga) | Corrigido | 2026-11-08 | 2026-11-09 |
| KI-021 | [Uma contagem de um emulador logo depois de um receive](#ki-021-uma-contagem-de-um-emulador-logo-depois-de-um-receive) | Corrigido | 2026-11-08 | 2026-11-09 |
| KI-020 | [Uma mensagem entregue duas vezes depois da reunião de uma partição](#ki-020-uma-mensagem-entregue-duas-vezes-depois-da-reunião-de-uma-partição) | Corrigido | 2026-11-07 | 2026-11-09 |
| KI-019 | [Um teste de lote que contou as chamadas antes do commit em segundo plano](#ki-019-um-teste-de-lote-que-contou-as-chamadas-antes-do-commit-em-segundo-plano) | Corrigido | 2026-11-07 | 2026-11-07 |
| KI-018 | [Um segundo canal que não é fechado primeiro](#ki-018-um-segundo-canal-que-não-é-fechado-primeiro) | Corrigido | 2026-11-05 | 2026-11-05 |
| KI-017 | [Um nó que para de responder e não é excluído em 30 s](#ki-017-um-nó-que-para-de-responder-e-não-é-excluído-em-30-s) | Corrigido | 2026-11-04 | 2026-11-10 |
| KI-016 | [Um teste de replicação cujas 14 publicações não caíram no nó isolado](#ki-016-um-teste-de-replicação-cujas-14-publicações-não-caíram-no-nó-isolado) | Corrigido | 2026-11-03 | 2026-11-03 |
| KI-015 | [Um teste de sincronização cuja segunda store achou o banco travado no arm64](#ki-015-um-teste-de-sincronização-cuja-segunda-store-achou-o-banco-travado-no-arm64) | Corrigido | 2026-11-03 | 2026-11-03 |
| KI-014 | [Um consume com ack que falha uma vez no docker/validate.sh depois de um drain](#ki-014-um-consume-com-ack-que-falha-uma-vez-no-dockervalidatesh-depois-de-um-drain) | Corrigido | 2026-11-03 | 2026-11-04 |
| KI-013 | [Uma votação de exclusão que falha uma vez na suíte completa](#ki-013-uma-votação-de-exclusão-que-falha-uma-vez-na-suíte-completa) | Corrigido | 2026-10-29 | 2026-11-10 |
| KI-011 | [Um sinal de pronto perdido que a caça não corrige a tempo](#ki-011-um-sinal-de-pronto-perdido-que-a-caça-não-corrige-a-tempo) | Corrigido | 2026-10-29 | 2026-11-10 |
| KI-010 | [Um register que verificou a mensagem antes de tomá-la](#ki-010-um-register-que-verificou-a-mensagem-antes-de-tomá-la) | Corrigido | 2026-10-27 | 2026-11-28 |
| KI-012 | [Uma rajada do canal que não chega ao outro nó na caça](#ki-012-uma-rajada-do-canal-que-não-chega-ao-outro-nó-na-caça) | Corrigido | 2026-10-29 | 2026-11-05 |
| KI-009 | [A rodada de caos: uma entrega além do limite e um ack que o dono nunca aplicou](#ki-009-a-rodada-de-caos-uma-entrega-além-do-limite-e-um-ack-que-o-dono-nunca-aplicou) | Corrigido | 2026-10-27 | 2026-10-27 |
| KI-008 | [Um nó de teste reiniciado que perde a porta para outro teste](#ki-008-um-nó-de-teste-reiniciado-que-perde-a-porta-para-outro-teste) | Corrigido | 2026-10-26 | 2026-11-09 |
| KI-007 | [Uma definição oferecida a um nó que ainda estava entrando](#ki-007-uma-definição-oferecida-a-um-nó-que-ainda-estava-entrando) | Corrigido | 2026-10-26 | 2026-11-09 |
| KI-006 | [Um accept de canal que travou os peers duas vezes](#ki-006-um-accept-de-canal-que-travou-os-peers-duas-vezes) | Corrigido | 2026-10-26 | 2026-10-26 |
| KI-004 | [Teste de aviso que espera 30 s uma vez na suíte completa](#ki-004-teste-de-aviso-que-espera-30-s-uma-vez-na-suíte-completa) | Corrigido | 2026-10-20 | 2026-11-08 |
| KI-003 | [Reingresso depois de uma partição simétrica](#ki-003-reingresso-depois-de-uma-partição-simétrica) | Corrigido | 2026-10-19 | 2026-10-20 |
| KI-002 | [Canal saudável que não volta](#ki-002-canal-saudável-que-não-volta) | Corrigido | 2026-10-18 | 2026-10-19 |
| KI-001 | [Inversão de ordem de travas ao escolher réplicas](#ki-001-inversão-de-ordem-de-travas-ao-escolher-réplicas) | Corrigido | 2026-10-18 | 2026-10-18 |

## KI-057: Um nó conectado cujas mensagens prontas ninguém pede

**Status:** Corrigido · **Achado em:** 2026-12-25 · **Corrigido em:** 2026-12-25

- **Teste:** `tests/chaos_transactions.rs::a_range_of_seeds_applies_every_transaction_once_and_whole` (`chaos.yml` noturno, seed 359008; UC-TRX-024).
- **Sintoma:** `input 7: 0 in the queue, 1 in the stream`, e o mesmo para cerca de um terço das entradas: 180 saídas na fila para 273 registros no stream. As transações estavam inteiras; a fila era lida só pelo nó 1, que nunca trazia as mensagens de um dos outros nós.
- **Causa:** o servidor. Depois de uma queda os dois nós abrem o canal. Quando a conexão do peer era aceita com a tentativa deste nó ainda a caminho, e essa tentativa depois falhava, o `Channels::failed` marcava o canal como caído com a conexão do peer viva. Nada o marca de novo como de pé enquanto essa conexão vive, então o `is_reachable` respondia que não e o `Signals::ready_peers` deixava o peer fora de todo `GET`, embora os heartbeats dele continuassem dizendo quantas mensagens prontas havia.
- **Como foi achado:** a seed sozinha falhou em 11 de 18 execuções locais, 6 processos por vez. Com linhas de log temporárias, o nó 1 sabia de 46 mensagens prontas no nó 2 e nunca as pedia, e o nó 2 entregou as 46 a um `GET` feito nele. Nas execuções com o log do nó ligado, cada uma das 4 que falharam tinha um "channel with the node down" a mais que "reestablished", e as 2 que passaram tinham tantos de um quanto do outro.
- **Correção (2026-12-25, no servidor):** uma tentativa que falha com outra conexão no lugar não derruba o canal nem conta para a votação.
- **Teste da correção:** `tests/channel.rs::an_attempt_that_fails_after_the_peer_opened_the_channel_does_not_take_it_down` (UC-CAN-030) segura a tentativa deste nó na rede em memória até a conexão do peer ser aceita, e então a faz falhar. Falha sem a correção.
- **Verificação:** a seed, 18 execuções com a correção sob a mesma carga: nenhuma falha (11 de 18 antes). O teste novo, 20 execuções, 5 por vez: nenhuma falha.

**Histórico**

| Data | Evento |
|---|---|
| 2026-12-25 | Achado no `chaos.yml` noturno (execução 51772379883, seeds 359000 a 359200) na seed 359008; causa achada e corrigida no mesmo dia. |

## KI-056: Um stream com registros apagado pelo ifEmpty logo depois de o primário reiniciar

**Status:** Corrigido · **Achado em:** 2026-12-24 · **Corrigido em:** 2026-12-25

- **Onde:** `ensure_stream_empty` e `put` (`crates/taba-node/src/http/topics/mod.rs`), a verificação do `DELETE /topics/{topic}?ifEmpty=true` e do `PUT /topics/{topic}?recreate=if-empty` num stream.
- **Sintoma:** `204` (ou `201` no `PUT`), e o stream é apagado com os registros, onde se espera `409 topic.not-empty`.
- **Causa:** duas. (1) O `DELETE` dava por vazia uma partição cujo `endOffset` não passa do `startOffset`, e o `endOffset` é o fim confirmado, que um primário recém-reiniciado conta a partir de 0 até uma réplica fazer fetch nele ([KI-055](#ki-055-o-fim-confirmado-de-um-stream-lido-antes-de-um-primário-reiniciado-o-saber)). (2) O `PUT` contava só as mensagens de filas, que um stream não tem: ele recriava qualquer stream quando um campo imutável mudava (o `cleanupPolicy`, por exemplo), sem precisar de reinício.
- **Correção (2026-12-25, D395):** os dois perguntam ao primário de cada partição o fim do log, não o fim confirmado: um registro ainda não confirmado também é um registro.
- **Verificação:** `delete_if_empty_keeps_a_stream_whose_records_the_quorum_has_not_confirmed` retém os fetches das réplicas e apaga um stream com um registro no log do primário e `endOffset` 0 (o estado do primário que reiniciou, sem o reinício, cujo resultado depende de quem lidera nesse meio-tempo), e `put_with_recreate_if_empty_keeps_a_stream_that_retains_records` muda o `cleanupPolicy` de um stream com um registro: os dois falham sem a correção.

**Histórico**

| Data | Evento |
|---|---|
| 2026-12-24 | Achado ao ler quem mais usa o `endOffset` do KI-055, e reproduzido com uma mudança temporária do teste dele: as 3 execuções em que o nó reiniciado liderava a partição e respondeu `endOffset` 0 apagaram o stream; as outras 9 responderam `409`. |
| 2026-12-25 | O `PUT` achado ao corrigir o `DELETE`; os dois corrigidos como acima. |

## KI-055: O fim confirmado de um stream lido antes de um primário reiniciado o saber

**Status:** Corrigido · **Achado em:** 2026-12-24 · **Corrigido em:** 2026-12-24

- **Teste:** `transactions_cluster.rs` › `a_process_that_restarts_with_its_disk_joins_while_the_transactions_are_in_use` (UC-TRX-012).
- **Sintoma:** `one record`, `left: Number(0)`, `right: 1`: o `endOffset` do stream era 0 depois que a transação que gravou o registro dele tinha respondido `committed`.
- **Causa:** um log aberto de novo só conta como confirmado quando o quórum volta a dizer isso, então um nó que reinicia e lidera a partição responde `endOffset` 0 até uma réplica fazer fetch nele. O registro está no log dele e não se perde. O teste lia `GET /topics/{topic}/partitions` uma vez só e ficava com o primeiro `200`.
- **Correção (2026-12-24, no teste):** `applied_once` espera até haver algo confirmado e então confere que é um registro só. O comportamento do servidor fica como está e foi escrito nos [limites dos streams](53-streams.md#limites-e-o-que-ainda-não-foi-feito).
- **Verificação:** com os fetches para o nó reiniciado retidos por 3 s (uma mudança temporária do teste), a leitura de antes falha com a mesma mensagem em 5 das 6 execuções em que esse nó liderava a partição, e em nenhuma das 14 em que era outro; a leitura nova passa nas 20 execuções, 11 delas com esse nó liderando. Sem a retenção, 24 execuções do arquivo inteiro, 4 por vez: nenhuma falha.

**Histórico**

| Data | Evento |
|---|---|
| 2026-12-24 | Falhou uma vez no job `Server (build and tests, arm64)` do pull request #245 (`cf6c174`); o mesmo commit passou no mesmo job da candidata v0.3.36-rc.1 e quando repetido. Causa achada no código, reproduzida e corrigida como acima. |

## KI-053: Testes de transação que falhavam sob carga, e um ack que nunca fechava o quórum

**Status:** Corrigido · **Achado em:** 2026-12-23 · **Corrigido em:** 2026-12-23

- **Teste:** `transactions_cluster.rs` › `a_decided_transaction_is_applied_by_the_next_coordinator` (UC-TRX-012), `an_open_transaction_survives_the_loss_of_its_coordinator_and_of_the_partitions_it_led` (UC-TRX-020).
- **Sintoma:** cinco: `503 cluster.quorum-unavailable` onde o teste esperava `202`; `waited 60 s for the event taba.transaction.applied`; `the node also leads partitions of the stream`; `ClusterNotMember` numa publicação; e um teste que nunca acabava, com um núcleo ocupado e sem que nem o limite de 60 s disparasse.
- **Causa:** (1) a mesma do [KI-052](#ki-052-testes-de-stream-que-falhavam-quando-a-máquina-parava-por-meio-segundo): `write.commit.timeout` em 400 ms, e uma chamada enviada uma vez só. (2) **Um defeito do servidor:** o commit do ack chegou a uma cópia e se perdeu com o coordenador antes de chegar ao dono; daí em diante essa cópia respondia `message.not-found` a todo ack, e só com dois nós de pé o quórum nunca fechava. (3) O teste dava como certo que o coordenador também liderava uma partição do stream, o que depende dos ids dos nós. (4) Um nó que acabara de ser excluído repassava ao seu cliente o `403 cluster.not-member` de outro nó. (5) O teste procurava um id coordenado por um nó escolhido numa busca sem fim e sem `await`: qual nó lidera o quê vem dos ids dos nós, e em cerca de 0,3% das execuções esse nó não lidera nenhuma das 16 partições internas.
- **Correção (2026-12-23):** (1) o arquivo sobe o cluster com 5 s, e as chamadas que podem ser repetidas se repetem com o mesmo `id`; (2) uma cópia que já consumiu a mensagem concorda com o ack (D390); (3) o teste escolhe um coordenador que lidera uma partição; (4) o cliente recebe `503 stream.primary-unavailable`, que ele repete; (5) o teste escolhe o id e o coordenador juntos, numa busca com limite.
- **Verificação:** `an_ack_that_reached_one_copy_before_its_coordinator_was_lost_does_not_hold_the_message_forever` retém os commits do ack para o dono, perde o coordenador e manda o ack de novo: falha sem a correção. 48 execuções do arquivo inteiro, 6 por vez: nenhuma falha e nenhum travamento.

**Histórico**

| Data | Evento |
|---|---|
| 2026-12-23 | Falhou no job `Server (build and tests, arm64)` da candidata da v0.3.34, que não foi publicada; a caça que se seguiu, com os logs ligados, mostrou as outras. A busca sem fim travou 1 de 328 execuções do seu teste; o anel refeito com os ids dos nós daquele log dava 9, 7 e 0 partições aos três nós. Corrigido e verificado como acima. |
| 2026-12-24 | Voltou uma vez no mesmo job, na primeira tentativa da candidata da v0.3.35 (não publicada), no teste criado na véspera: `waited 60 s for: the copy consumed the messages`. Um defeito do teste: a rede em memória retém um lote inteiro, e quando o registro do segundo ack saía no mesmo lote que o commit do primeiro, ficava retido também, em todas as tentativas; o dono nunca respondia, o ack terminava com `503 cluster.quorum-unavailable` e ninguém o reenviava. Forçar essa ordem reproduz a falha todas as vezes. Os acks agora vão um por vez, o próximo quando o commit do anterior está a caminho. Com a ordem forçada o teste passa, e sem a correção (2) ele continua falhando. |

## KI-052: Testes de stream que falhavam quando a máquina parava por meio segundo

**Status:** Corrigido · **Achado em:** 2026-12-23 · **Corrigido em:** 2026-12-23

- **Teste:** `stream_cluster.rs` › `when_a_primary_is_excluded_a_replica_takes_over_with_every_confirmed_record` (UC-LOG-034) e `a_publication_on_any_node_reaches_the_primary_and_every_replica`.
- **Sintoma:** uma publicação respondeu `503 cluster.quorum-unavailable` ("The replicas of the partition did not confirm the records in time.") onde o teste espera `201`.
- **Causa:** os testes rodam com `write.commit.timeout` em 400 ms, e uma pausa da máquina maior que isso encerra a espera. Em 24 execuções, 4 por vez, as 3 que falharam eram 3 processos separados cujas respostas têm um `requestId` do **mesmo milissegundo**: a máquina inteira tinha parado. A resposta está certa, e uma publicação não pode ser repetida nesses testes, porque as leituras contam os registros.
- **Correção (2026-12-23):** nenhum teste deste arquivo é sobre um commit cujo tempo acaba, então todos sobem o cluster com 5 s.
- **Verificação:** 48 execuções do binário, 6 por vez, com o disco da máquina ocupado: nenhuma falha.

**Histórico**

| Data | Evento |
|---|---|
| 2026-12-23 | Falhou uma vez numa execução completa no Windows com o disco quase cheio, e em 3 de 24 execuções seguidas; corrigido e verificado como acima. |

## KI-051: Uma criação de tópico do driver Node que falha antes de o broker ter o metadado

**Status:** Corrigido · **Achado em:** 2026-12-22 · **Corrigido em:** 2026-12-22

- **Teste:** `connectors/gateway-contract-broker/run.sh --protocol kafka --target reference node` (contrato do gateway Kafka, alvo de referência: Apache Kafka, sem o Taba), variantes `node-current-3.9` e `node-current-4.1` (kafkajs).
- **Sintoma:** 60 de 61 linhas passaram em cada versão: `produce-fetch.scn:2` (3.9) e `admin.scn:3` (4.1), as duas um `createTopic`, falharam com `UNKNOWN_TOPIC_OR_PARTITION`, no job `Kafka scenarios on Apache Kafka` do pull request #225 (execução [51201336441](https://github.com/rafaelpontani/taba/actions/runs/51201336441)).
- **Causa:** depois do `createTopics`, o kafkajs pede o metadado do tópico novo e só espera enquanto a resposta é `LEADER_NOT_AVAILABLE`; um broker que ainda não tem o metadado responde `UNKNOWN_TOPIC_OR_PARTITION`, e o kafkajs falha a criação com esse erro.
- **Correção (2026-12-22):** o driver cria com `waitForLeaders: false` e pede o metadado até toda partição ter líder, tratando as duas respostas como ainda não pronto; o timeout usual do driver é a rede de segurança.
- **Verificação:** 3 execuções seguidas do driver Node no alvo de referência, 61/61 no Kafka 3.9 e no 4.1 em cada uma; no alvo Taba, 64/64.

**Histórico**

| Data | Evento |
|---|---|
| 2026-12-22 | Falhou uma vez no pull request #225; o driver passou a esperar os líderes; verificado como acima. |

## KI-049: Um teste que contava com o anel dando uma fila ao nó novo

**Status:** Corrigido · **Encontrado em:** 2026-12-08 · **Corrigido em:** 2026-12-09

- **Teste:** `tests/volatile_cluster.rs::the_managed_set_is_derived_from_the_table_and_a_new_node_manages_only_once_ready`.
- **Sintoma:** `panicked at crates/taba-node/tests/volatile_cluster.rs:460:5: the ring gave queues to the new node`, no job `Server (build and tests, amd64)` do pull request #192 em 2026-12-08 (um pull request que só mudava documentação); os outros 7 testes do binário passaram.
- **Causa:** o teste cria 24 filas voláteis, sobe o nó 4 e espera que ao menos uma caia no trecho dele no anel. Os IDs das filas e dos nós são sorteados a cada execução, e o nó 4 fica com cerca de um quarto do anel (`ring.virtual-nodes` = 128), então nenhuma das 24 caía nele cerca de uma vez em mil execuções ((3/4)^24). Nenhum defeito do nó: o teste dependia de um sorteio.
- **Correção (2026-12-09):** quando os três nós já têm o nó 4 na tabela, o anel com o nó 4 é conhecido, então o teste cria mais filas até uma cair no trecho do nó 4 (até 200, um limite que só protege contra um anel quebrado); o resultado não depende mais do sorteio.
- **Verificação:** o caminho das filas extras forçado (começando sem nenhuma fila) passou em 5 de 5 execuções; o binário `volatile_cluster` passou em 40 de 40 execuções, 4 processos ao mesmo tempo, no Windows.

**Histórico**

| Data | Evento |
|---|---|
| 2026-12-08 | Falha no pull request #192 (job `Server (build and tests, amd64)`). |
| 2026-12-09 | O teste cria filas até uma cair no nó 4; verificado como acima. |

## KI-046: Testes que ainda dependiam de tempo

**Status:** Corrigido · **Encontrado em:** 2026-12-05 · **Corrigido em:** 2026-12-05

- **Teste:** vários, no servidor, nos conectores e nos drivers do contrato do Kafka: a maioria é anterior à regra "esperar um sinal, não um tempo" (D246) ou escapou da conversão.
- **Sintoma:** nenhum ainda na maior parte; cada um podia falhar num runner lento ou carregado sem defeito. O [KI-045](#ki-045-uma-fila-dada-por-vazia-depois-de-um-segundo-sem-resposta) era um deles falhando.
- **Causa:** o resultado dependia de quanto algo demorava: laços com número fixo de tentativas e uma pausa (40 × 25 ms é um prazo de um segundo); asserções sobre uma duração medida; redes de segurança de 2 a 20 s; uma porta segurada por 400 ms; o corte do log julgado pela razão entre duas durações; falhas da rodada de caos que duravam um tempo sorteado; testes unitários do backup e da rede em memória no relógio real; duas esperas sem prazo nenhum (`cold_start`).
- **Correção (2026-12-05):** as esperas perguntam por um estado até ele valer, com a rede de segurança comum (`eventually_some`, `eventually_collect`, `eventually_async`); "o `GET` foi acordado" é lido de uma contagem dos long pollings que terminaram pelo prazo, no lugar de um tempo medido; o envio confirmado do canal responde se todos os pares confirmaram; o corte do log de excluídas chama o teste entre dois blocos; cada falha da rodada de caos dura até os clientes avançarem; os testes unitários do backup e da rede em memória pausam o relógio (o lock da restauração lê o relógio que o teste pausa); a porta é liberada quando a volta do nó a encontra ocupada; os testes de cancelamento dos conectores confiam no tipo do erro, não na duração.
- **Verificação:** a suíte completa do servidor (1609 passaram, 0 falharam, 1 ignorado); 104 execuções dos 26 binários de teste com esperas convertidas, 5 processos ao mesmo tempo: nenhuma falha; os conectores Rust (498 passaram; os 3 testes de empacotamento, que precisam de fim de linha LF, passam com ele) e os testes unitários do C# (62 passaram por alvo), no Windows. Os testes de Go, Java, Python, Ruby e PHP e os drivers dos contratos ainda não foram rodados: rodam em Docker.
- **O que continua ligado ao tempo, de propósito:** [25-testes.md](25-testes.md#esperar-um-sinal-não-um-tempo). Um caso continua aberto: [PRB-154](32-roadmap.md).

**Histórico**

| Data | Evento |
|---|---|
| 2026-12-05 | Auditoria de todo teste que espera, pedida depois do KI-045; testes convertidos. |

## KI-045: Uma fila dada por vazia depois de um segundo sem resposta

**Status:** Corrigido · **Achado em:** 2026-12-05 · **Corrigido em:** 2026-12-05

- **Teste:** `tests/stream.rs::a_session_on_one_node_receives_from_many_queues_published_on_any_node` (UC-ENT-033).
- **Sintoma:** a contagem final, `left: 14, right: 18` (vistos de 13 a 16): uma vez numa rodada completa dos testes do servidor, e 5 de 24 rodadas do binário sob carga, no Windows.
- **Causa (confirmada):** no teste. Depois de vencida a visibilidade, ele lia cada fila até uma leitura com `waitTime=1` voltar vazia, tomando aquele segundo sem resposta como o fim; sob carga as mensagens voltavam a ficar visíveis depois disso.
- **Correção (2026-12-05):** o teste lê cada fila até as seis mensagens dela voltarem, com long polling; o prazo de 30 s é só a rede de segurança.
- **Verificação:** 144 rodadas do binário `stream`, 24 processos ao mesmo tempo com os binários `backup` e `stream_cluster` ao lado: nenhuma falha.

**Histórico**

| Data | Evento |
|---|---|
| 2026-12-05 | Achado numa rodada completa; reproduzido sob carga (5 de 24); teste corrigido; 144 rodadas sem falha. |

## KI-044: Uma exclusão medida a partir do fim de uma parada que levou segundos

**Status:** Corrigido · **Achado em:** 2026-12-05 · **Corrigido em:** 2026-12-05

- **Teste:** `tests/backup.rs::an_unreachable_node_with_a_fresh_heartbeat_is_not_excluded_until_the_heartbeat_expires` (UC-BKP-020, UC-BKP-021).
- **Sintoma:** `the exclusion waited for the heartbeat to expire (82.252ms)`: 4 falhas em 20 rodadas do binário `backup` inteiro, 4 processos ao mesmo tempo, no Windows.
- **Causa (confirmada):** no teste. Ele contava os 900 ms a partir do retorno do `shutdown()`, mas o heartbeat do nó para durante a parada, que na máquina carregada levou até 2,7 s (cerca de 10 ms sem carga): quando ela retornava, o heartbeat muitas vezes já tinha vencido. Medido com saída temporária: contando de antes da parada, a exclusão sempre levou pelo menos 1,47 s (`backup.dead-after` é 1,5 s no teste).
- **Correção (2026-12-05):** o teste não mede tempo: o nó emite `taba.backup.exclusion_released` quando uma exclusão retida segue, e o teste espera por ele com `liveness=dead`. A primeira correção do mesmo dia (contar o tempo de antes da parada) ainda dependia do relógio e foi substituída.
- **Verificação:** com o sinal, 20 rodadas do binário `backup`, 4 processos ao mesmo tempo: nenhuma falha.

**Histórico**

| Data | Evento |
|---|---|
| 2026-12-05 | Achado ao repetir os testes de backup sob carga; causa medida; teste corrigido; 20 rodadas sem falha. |
| 2026-12-05 | O tempo medido trocado pelo evento `taba.backup.exclusion_released`; 20 rodadas sem falha. |

## KI-043: Uma tag de entrega desconhecida que o driver Rust viu como aceita

**Status:** Corrigido · **Achado em:** 2026-12-03 · **Corrigido em:** 2026-12-08

- **Teste:** os testes de contrato do gateway de broker, job "Scenarios on RabbitMQ" (`contract-gateway-broker.yml`), driver `rust-current` no RabbitMQ 4.4 (e, em 2026-12-08, `java-current` no 3.13), linha `consume.scn:33` (`ack tag=9999 => error=406 closed=channel`).
- **Sintoma:** `FAIL consume.scn:33 ack :: expected error 406 but the call worked` (288 de 289 linhas passaram), no pull request #168, que não mudou código.
- **Causa:** o driver. `basic.ack` não tem resposta; o broker fecha o canal com `406` depois. Depois de uma chamada assíncrona o driver faz uma síncrona (`barrier`, um `exchange.declare` passivo) para o fechamento aparecer na mesma linha, mas `barrier` pedia o canal por `channel()`, que abre um novo quando o atual não está mais aberto. Quando o `channel.close` do broker chegava antes dessa linha, o declare rodava num canal novo, funcionava, e o `406` se perdia. Nada de errado no Taba nem no RabbitMQ.
- **Correção:** `barrier` usa o canal da chamada e nunca abre outro. Se o canal não está mais aberto (ou o declare o encontra fechando), o motivo vem dos eventos da conexão (`Connection::events_listener`, onde o lapin também informa um canal que o broker fechou); os eventos já recebidos são descartados quando um canal é aberto. Em 2026-12-08 a mesma correção foi para os drivers que tinham o mesmo `barrier` (Java, Python, Node.js e C#): o motivo do canal fechado vem de `Channel.getCloseReason()` (Java), do `_closing_reason` que o pika guarda no canal (Python: uma chamada num canal fechado só levanta "Channel is closed."), dos eventos `close`/`error` do amqplib (Node.js) e de `CloseReason` do canal (C#, nas duas versões do cliente). O driver Go já usava o canal da chamada e lia o motivo de `NotifyClose`.
- **Verificação:** `connectors/gateway-contract-broker/run.sh --target reference rust` (289/289 linhas no RabbitMQ 3.13 e no 4.4) e `run.sh rust` (350/350 linhas num nó do Taba), localmente em 2026-12-03, e o CI do pull request #168. Em 2026-12-08: `run.sh --target reference java python node csharp` (336/336 linhas em cada uma das 16 rodadas: as duas variantes, RabbitMQ 3.13 e 4.4) e `run.sh java python node csharp` (397/397 linhas em cada variante num nó da v0.3.28).

**Histórico**

| Data | Evento |
|---|---|
| 2026-12-03 | Falhou uma vez no pull request #168 (run 47212686078, RabbitMQ 4.4); a mesma linha passou no 3.13 no mesmo run. Corrigido no driver no mesmo dia. |
| 2026-12-08 | Reaberto: a mesma linha falhou com `java-current` no RabbitMQ 3.13 no pull request #189, que não mudou driver nenhum (run 48026085966, 335 de 336 linhas). Os drivers Java, Python, Node.js e C# tinham o mesmo `barrier` do Rust antes da correção. |
| 2026-12-08 | Corrigido de novo: os quatro drivers usam o canal da chamada e leem o motivo do seu fechamento; verificado com as rodadas de referência e no Taba acima. |

## KI-041: Uma rodada de caos que não fez nada porque toda primeira publicação esperou um nó mudo

**Status:** Corrigido · **Achado em:** 2026-11-28 · **Corrigido em:** 2026-11-28

- **Teste:** `tests/chaos.rs::a_range_of_seeds_keeps_the_guarantees` (`chaos.yml` noturno, semente 332081; UC-CHS-001).
- **Sintoma:** `seed 332081: the run did nothing: Summary { published_ok: 0, published_fail: 0, published_indeterminate: 6, ... }`. Cada um dos seis publicadores fez uma só publicação, e as seis terminaram indeterminadas.
- **Causa:** o teste. A primeira falha da semente deixa o nó 2 mudo no começo; uma publicação cujo primário é o nó mudo, ou que entra por ele, espera os 3 s do cliente (`CALL_TIMEOUT`), e as falhas duravam só 2,5 s (`CHAOS`), então cada publicador parou depois da primeira chamada. Nenhuma garantia foi quebrada; a rodada só não tinha nada para conferir. As sementes 332052 (3 confirmadas) e 332043 (18) tiveram o mesmo começo e passaram por pouco.
- **Correção:** as falhas seguem além de `CHAOS` até uma publicação ser confirmada (até 8 × `CHAOS`). Cada falha prejudica um nó no máximo, então as seguintes deixam uma publicação passar. A conferência "the run did nothing" continua.
- **Verificação:** a semente 332081 confirmou 68 publicações na rodada local; a caça da rodada de caos abaixo (KI-010) usou o mesmo código.

**Histórico**

| Data | Evento |
|---|---|
| 2026-11-28 | Falhou no `chaos.yml` noturno (run 46142166605, sementes 332000 a 332200) na semente 332081; corrigido no teste no mesmo dia. |

## KI-040: Os drivers Java do contrato do gateway que não acham o plugin de dependências do Maven

**Status:** Corrigido · **Achado em:** 2026-11-26 · **Corrigido em:** 2026-12-09

- **Onde:** job `gateway-contract` (`contract-gateway.yml`), os drivers Java (`java-v2`, `java-v2old` e os outros), passo `connectors/gateway-contract/drivers/java/build-and-run.sh`.
- **Sintoma:** todos os drivers Java terminaram com `the driver did not finish (no SUMMARY)` e, no log, `[ERROR] No plugin found for prefix 'dependency' in the current project and in the plugin groups [org.apache.maven.plugins, org.codehaus.mojo] available from the repositories [local (/root/.m2/repository), central (https://repo.maven.apache.org/maven2)]`. Visto no pull request #133 em 2026-11-26; os drivers das outras linguagens passaram na mesma execução, e o job passou ao ser executado de novo. No #140, na mesma noite, já com o plugin chamado pelas coordenadas completas, o job nos emuladores falhou com `Could not transfer artifact org.apache.maven.plugins:maven-dependency-plugin:pom:3.11.0 from/to central`, e o job do conector Java (`build-connector-java.yml`, JDK 21) com `Could not transfer artifact org.apache.maven.plugins:maven-source-plugin:pom:3.3.1 from/to central (https://repo.maven.apache.org/maven2): status code: 429, reason phrase: Too Many Requests (429)`. Em 2026-12-08 o job `Kafka scenarios on a Taba node` (`contract-gateway-broker.yml`) do back-merge #191 falhou do mesmo jeito (`Cache not found`, depois `maven-dependency-plugin:pom:3.11.0` com `429`).
- **Causa:** **o Maven Central limita a taxa dos runners do GitHub** (`429 Too Many Requests`). Nenhum job do CI com Maven guardava o seu repositório local, então cada execução baixava de novo todos os plugins e SDKs, e os drivers Java começam juntos; o Maven 3.9 já repete três vezes um pedido respondido com 429, e o limite durou mais que isso. Um goal por prefixo lê antes os metadados dos grupos de plugins, e por isso a primeira falha disse `No plugin found for prefix`: uma leitura respondida com 429.
- **Correção (2026-11-26):** o repositório local do Maven fica em cache entre as execuções (`actions/cache` de `${{ runner.temp }}/m2`, chave do hash dos `pom*.xml`) em todo job de pull request que roda o Maven: `build-connector-java.yml`, `build-connector-omb.yml`, os passos do OMB de `contract-connectors.yml` e os dois jobs de `contract-gateway.yml`; a variável `TABA_M2_DIR` faz `connectors/gateway-contract/drivers/run.sh` e `connectors/omb/lib.sh` montarem essa pasta ([27-ci-cd.md](27-ci-cd.md#os-workflows-githubworkflows)). Os drivers Java em paralelo a dividem com as travas por arquivo do resolver (`aether.syncContext.named.factory=file-lock`): sem elas, dois drivers baixando o mesmo artefato numa pasta falhavam com `java.io.IOException: No such file or directory`. A chamada pelas coordenadas completas fica (um pedido a menos). Um pull request só restaura os caches da sua branch, da sua base e da `main`, então o `.github/workflows/maven-cache.yml` os enche na `main` (toda semana, num push que muda as dependências, e à mão). Ao reproduzir no Windows, o `build-and-run.sh` saiu com CRLF e o `sh` quebrou no container: o `.gitattributes` agora faz o checkout de todo `*.sh` com LF ([PRB-113](30-decisoes.md#problemas-resolvidos-prb)).
- **Verificação:** no pull request da correção (#141) a primeira execução gravou um cache por job e a segunda o restaurou nos seis (`Cache restored from key: m2-…` no conector Java JDK 11 e 21, no build do OMB, no job de contrato e nos dois jobs do gateway), todos verdes. Se voltar com o cache restaurado, a causa é outra: reabrir esta seção.
- **Não fazer:** executar o job de novo em laço sem ler o log.

**Histórico**

| Data | Evento |
|---|---|
| 2026-11-26 | Todos os drivers Java falharam no pull request #133 com `No plugin found for prefix 'dependency'`; passaram ao executar de novo. Não reproduzido em 48 execuções locais. O driver agora chama o plugin pelas coordenadas completas. |
| 2026-11-26 | No #140 o job nos emuladores e o conector Java (JDK 21) falharam com `Could not transfer artifact` do Central, um deles com `429 Too Many Requests`: a causa é o limite de taxa do Central. Repositório do Maven em cache no CI, travas por arquivo para os drivers em paralelo, `*.sh` com LF. Localmente: os três drivers Java em paralelo sobre um volume do Docker vazio passam 290/290 linhas cada. |
| 2026-11-26 | Corrigido: no #141 a segunda execução restaurou o cache do Maven nos seis jobs e passou. Na mesma noite o build do OMB do #142 (ainda sem o cache) falhou mais uma vez com `Could not transfer artifact` do Central. |
| 2026-11-26 | Voltou no back-merge #144 (`Cache not found`, depois `Could not transfer artifact` do Central): os caches do #141 foram gravados em `refs/pull/141/merge`, que nenhum outro pull request lê, e os jobs do Maven só rodam em pull requests. O `maven-cache.yml` enche os caches na `main`. |
| 2026-12-02 | Voltou no job `Connector packages` do `release.yml` (v0.3.24 no #156 e v0.3.25-rc.1: `Could not transfer artifact org.apache.maven.plugins:maven-source-plugin:pom:3.3.1` com `429`), o único job do Maven sem cache, de propósito. Passou ao reexecutar. Correção: o empacotamento da release (e o mesmo job do `ci.yml`) baixa do espelho do Maven Central do Google ([D248](30-decisoes.md#builds-de-release-baixam-o-maven-de-um-espelho-do-maven-central-d248)); localmente os 394 downloads do build do conector Java foram ao espelho. |
| 2026-12-09 | Voltou no #191 (2026-12-08), no job `Kafka scenarios on a Taba node`: `Cache not found`, depois `429`. O `actions/cache` só grava quando o job passa, então uma primeira execução com uma chave nova que falha com 429 não grava nada e a seguinte começa do zero de novo; e o `maven-cache.yml` não enchia os caches do `contract-gateway-broker.yml`. Correção: todo job do Maven restaura com `actions/cache/restore` e grava com `actions/cache/save` e `if: always()` (uma execução que falhou numa chave `-partial-` que a próxima completa), e o `maven-cache.yml` também chama o `contract-gateway-broker.yml`. actionlint, zizmor e `pinned-deps.sh` limpos; a nova execução do #191 e as execuções do pull request confirmam. |

## KI-039: Um nó drenado conferido pela mensagem antiga depois que a sincronização a trouxe de volta

**Status:** Corrigido · **Achado em:** 2026-11-26 · **Corrigido em:** 2026-11-26

- **Teste:** `tests/recovery.rs::a_node_that_left_by_drain_recovers_the_lost_messages_before_it_returns_as_a_new_node` (UC-DRN-018, UC-RTN-001, UC-RTN-003, UC-RTN-013).
- **Sintoma:** `assertion failed: !messages_of(node3).holds(TOPIC, &lost.id)`, no job `Server (build and tests, amd64)` do pull request #134 (uma mudança só de `.gitattributes` e documentação); os outros 11 testes do arquivo passaram.
- **Causa (confirmada):** no teste, não no servidor. O `rejoin_as_new` apaga o estado local e refaz o bootstrap com um ID novo; com `replication.factor=3` em três nós o nó novo é dono de todos os blocos, então a sincronização dele traz de volta a mensagem recuperada, como deve. O teste conferia que o nó 3 não tinha mais a mensagem assim que ele aparecia na tabela, uma corrida com essa sincronização: só passava quando olhava antes de a cópia chegar. Com a conferência movida para depois do `wait_joined` (o nó ativo), falhou 1 vez em 1.
- **Correção (2026-11-26, no teste):** a limpeza é mostrada por uma segunda mensagem que só o nó 3 tem e que ninguém declarou perdida (`only_here`): nenhum dono pode devolvê-la, então ela precisa ter sumido depois da volta. Depois o teste espera o nó ficar ativo e confere que ele recebeu a `lost` de volta dos donos.
- **Verificação:** o teste sozinho 30 vezes e o binário `recovery` inteiro 30 vezes (6 processos ao mesmo tempo, 5 rodadas) no Windows: nenhuma falha.

**Histórico**

| Data | Evento |
|---|---|
| 2026-11-26 | Falhou uma vez no CI do pull request #134; causa lida no `rejoin_as_new` e confirmada conferindo depois de o nó estar ativo (falha sempre); o teste confere uma mensagem que só o nó tinha; 60 execuções sem falha. |

## KI-037: Dois testes do backup que consomem menos mensagens do que o bucket devolveu

**Status:** Corrigido · **Achado em:** 2026-11-17 · **Corrigido em:** 2026-12-01

- **Teste:** `tests/backup.rs::a_full_disk_evicts_the_bodies_already_in_s3_and_reading_one_goes_back_to_the_bucket` (UC-BKP-028, UC-BKP-029) e `tests/backup.rs::after_a_crash_the_survivor_waits_for_the_heartbeats_to_expire_and_restores` (UC-BKP-022, UC-BKP-023, UC-BKP-026), os dois na mesma execução; a caça pegou também `a_message_acked_before_the_journal_reaches_the_bucket_does_not_come_back_from_s3` (UC-BKP-046), com a mesma causa.
- **Sintoma:** o primeiro termina com `assertion left == right failed, left: 1, right: 6` no `consume` depois da expulsão (uma mensagem de seis); o segundo com `waited 30 s for: the 6 messages to come back`; o terceiro com um `consume` vazio (`index out of bounds: the len is 0`). Visto no job `Server (build and tests, amd64)` do `release.yml` da v0.3.19-rc.1 (run 44198194183), e 3 vezes em 144 execuções do binário `backup` no `docker/hang-hunt.sh` (8 processos ao mesmo tempo).
- **Causa:** um `GET` sem `waitTime` pede `take` só aos donos cujo canal está vivo (`Signals::ready_peers`). Sob carga os canais do cluster do teste caíram e reabriram (todos os sentidos em 4 ms) 20 a 30 ms antes do `GET`: os pares ainda não tinham falado nos links novos, então o `GET` pulou os dois donos e respondeu com o que o próprio nó tinha (nada, no log guardado: `local=0 peers=[]` com 6 mensagens nos outros dois nós). Os corpos que voltam do S3 não tinham parte nisso. Os testes esperavam que um `GET` trouxesse todas as mensagens; o segundo escondia cada lote parcial por 300 s, então nunca mais contava 6.
- **Correção (2026-12-01, nos testes):** `consume_until` soma os lotes até chegarem todas as mensagens (um estado, não um número de tentativas), nos três testes e nos outros cinco do `backup.rs` que esperavam todas as mensagens de um `GET` só (`publishing_never_waits_for_s3…`, `the_journal_keeps_the_last_state…`, que a caça de verificação pegou duas vezes, `a_message_consumed_before_the_delay…`, `a_planned_stop_flushes_everything…` e `volatile_queues_and_dead_letters_are_backed_up_too`). O comportamento do servidor está documentado em [12-entrega.md](12-entrega.md#os-três-cenários), e o servidor também foi corrigido: um `GET` agora consulta o dono cujo canal acabou de reabrir ([D247](30-decisoes.md#um-get-consulta-o-dono-cujo-canal-acabou-de-reabrir-d247), teste `tests/replication.rs::a_get_right_after_the_channels_reopen_still_asks_the_other_owners`, que falhou 3 de 3 sem a correção e passou 20 de 20 com ela, 4 processos ao mesmo tempo). O que um `GET` responde enquanto o canal está caído é a [D247.1](30-decisoes.md).
- **Verificação:** a caça do binário `backup` inteiro (25 rodadas de 8 processos, com a suíte completa rodando na mesma máquina nas rodadas 5 a 7) não teve falha dos testes deste problema; as duas falhas de `the_journal_keeps_the_last_state…` que ela pegou eram o mesmo `consume` único, corrigido. Depois dessa correção, mais 15 rodadas de 8 processos (120 execuções) passaram sem falha.

**Histórico**

| Data | Evento |
|---|---|
| 2026-11-17 | Os dois falharam juntos na candidata v0.3.19-rc.1 (amd64); o job que falhou foi executado de novo. |
| 2026-12-01 | O `docker/hang-hunt.sh backup` falhou 2 vezes em 18 rodadas (e um terceiro teste com a mesma forma); com linhas `HUNT` temporárias no `consume`, no `take_remote` e no `take_for_peer`, a caça seguinte falhou na rodada 1 e o log mostrou os donos pulados logo depois de os canais reabrirem. Testes passam a somar os lotes; D247 aberta. |

## KI-036: Um grep -q no fim de um pipe que reprova uma conferência que passou

**Status:** Corrigido · **Achado em:** 2026-11-17 · **Corrigido em:** 2026-11-17

- **Teste:** o job `Terraform provider (mirror)` do `release.yml` (`connectors/terraform/scripts/verify-release.sh`), passo `tofu: install <versão> from the files`.
- **Sintoma:** `write /dev/stdout: broken pipe` e depois `FAILED: tofu did not install rafaelpontani/taba 0.3.18-rc.3`, logo depois de o mesmo passo passar com o `terraform`; o provider estava instalado.
- **Causa (confirmada):** `run version -json | grep -q ...` com `set -o pipefail`. O `grep -q` sai no primeiro acerto e fecha o pipe; quando a CLI ainda está escrevendo, ela termina com `broken pipe` e um código diferente de zero, e o `pipefail` faz a linha inteira falhar embora o acerto tenha sido achado. Falhar ou não depende de qual lado termina primeiro.
- **Correção:** a saída é lida inteira numa variável e o `grep -q` lê a variável (`grep -q ... <<<"$out"`). A mesma mudança nos outros scripts do caminho da release que rodam com `pipefail`: `connectors/pulumi/examples/scenarios.sh` (`stack output`) e `docker/validate.sh` (`cluster status`, `topic list`). Os testes do Helm rodam as conferências em `bash -c` sem `pipefail`, e a espera do `gateway-contract/lib.sh` está dentro de um `until`, que só espera de novo.
- **Verificação:** `set -o pipefail; seq 1 200000 | grep -q '^1$'` falhou 50 vezes em 50; com a saída numa variável, 0 em 50.

**Histórico**

| Data | Evento |
|---|---|
| 2026-11-17 | Reprovou o job `Terraform provider (mirror)` da v0.3.18-rc.3 com o provider instalado; reproduzido com `seq` e corrigido nos três scripts. |

## KI-035: Drivers Java do contrato do gateway que dividem a pasta inteira do Maven

**Status:** Corrigido · **Achado em:** 2026-11-17 · **Corrigido em:** 2026-11-17

- **Teste:** os testes de contrato do gateway (`connectors/gateway-contract/run.sh`) num nó Taba, driver `java-v2` (os três drivers Java começam em paralelo).
- **Sintoma:** `the driver did not finish (no SUMMARY)`, e o log dele termina com `cp: cannot create regular file '/root/.m2/./settings-docker.xml': File exists`; os outros drivers passam todas as linhas.
- **Causa (confirmada):** os três drivers Java montavam o mesmo volume do Docker (`gwm2`) sobre o `/root/.m2` inteiro. O entrypoint da imagem `maven` copia o `settings-docker.xml` para o `/root/.m2` toda vez que um contêiner começa; quando dois começam no mesmo instante, o segundo `cp` acha o arquivo que o primeiro está criando e falha, e o contêiner para antes de o driver rodar.
- **Correção:** só o repositório vai no volume dividido (`-v gwm2:/root/.m2/repository` no `drivers/run.sh`): cada contêiner tem o seu `/root/.m2`, onde o entrypoint escreve, e as dependências baixadas continuam divididas.
- **Verificação:** três contêineres `maven` iniciados juntos, 15 rodadas com um volume novo em cada: com o volume no `/root/.m2`, 2 de 45 falharam com `File exists`; com ele no `/root/.m2/repository`, nenhum de 45.

**Histórico**

| Data | Evento |
|---|---|
| 2026-11-17 | Falhou no CI do pull request da espera do npm (contrato do gateway num nó Taba, `java-v2`); reproduzido com contêineres `maven` em paralelo e corrigido no script dos drivers. |

## KI-033: Um register pendente na secundária conferido antes de chegar

**Status:** Corrigido · **Achado em:** 2026-11-10 · **Corrigido em:** 2026-11-10

- **Teste:** `tests/replication.rs::a_rollback_that_does_not_arrive_leaves_a_pending_that_expires_by_itself` (UC-CNS-023, UC-ESC-017, UC-ACK-008).
- **Sintoma:** `the register stayed pending on the secondary` (`left: 0, right: 1`), uma vez em 64 execuções de `ROUNDS=8 KEEP_GOING=1 docker/hang-hunt.sh replication`, na execução depois das correções do KI-011 e do KI-028.
- **Causa:** o teste. Quando o register no primário falha, o coordenador decide o rollback e responde `503` na hora, sem esperar os outros nós; o register da secundária ainda pode estar a caminho, e chega depois da resposta. O teste lia o `replica.pending()` logo depois da resposta.
- **Correção (2026-11-10, no teste):** ele espera (`eventually`) o register ficar pendente na secundária.
- **Verificação:** `ROUNDS=8 KEEP_GOING=1 docker/hang-hunt.sh replication`: em 64 execuções depois da correção este teste não falhou.

**Histórico**

| Data | Evento |
|---|---|
| 2026-11-10 | Achado e corrigido no teste no mesmo dia: 1 falha em 64 execuções; nenhuma na caça seguinte. |

## KI-032: Uma entrega conferida nas cópias antes de elas saberem dela

**Status:** Corrigido · **Achado em:** 2026-11-10 · **Corrigido em:** 2026-11-10

- **Teste:** `tests/replication.rs::a_get_on_any_node_delivers_what_the_other_nodes_own` (UC-CNS-001 e outros do arquivo).
- **Sintoma:** `<id>: only 1 copies with the token`, em 11 das 64 execuções de `ROUNDS=8 KEEP_GOING=1 docker/hang-hunt.sh replication` em 2026-11-10.
- **Causa:** o teste. Ele conferia, logo depois de o `GET` responder, que o dono e uma cópia já tinham o `receiptToken` da entrega; isso valia quando a entrega passava pelas duas fases, mas desde o D199 (2026-11-02) o dono entrega sozinho e as cópias sabem da entrega depois, em segundo plano. Sob carga a cópia ainda não sabia.
- **Correção (2026-11-10, no teste):** ele espera (`eventually`) o dono e uma cópia terem o token.
- **Verificação:** `ROUNDS=8 KEEP_GOING=1 docker/hang-hunt.sh replication` duas vezes depois da correção: em 128 execuções este teste não falhou nenhuma vez.

**Histórico**

| Data | Evento |
|---|---|
| 2026-11-10 | Achado e corrigido no teste no mesmo dia: 11 falhas em 64 execuções antes, nenhuma em 128 depois. |

## KI-031: Uma exclusão cujas duas fases não são contadas nos dois nós

**Status:** Corrigido · **Achado em:** 2026-11-10 · **Corrigido em:** 2026-11-10

- **Teste:** `tests/failures.rs::a_node_that_stays_down_is_excluded_by_two_of_three_and_every_table_changes` (UC-FAL-004, UC-FAL-010, UC-FAL-014, UC-FAL-015, UC-FAL-016, UC-FAL-019, UC-FAL-020).
- **Sintoma:** `waited 30 s for: the unregistration phase by vote counted`: as tabelas já concordavam sem o nó 3, mas a soma de `taba_cluster_membership_changes_total{taba_operation="unregister",taba_outcome="ok",taba_phase=...,taba_reason="vote"}` nos nós 1 e 2 não chegou a 2 em uma das fases. Uma vez em 448 execuções das caças que validaram o KI-017 e o KI-029; nunca nas 504 execuções anteriores.
- **Causa:** no servidor, na contagem; a exclusão em si estava certa. O coordenador enfileira o quadro `membership` para os pares (D126) **antes** de chamar o commit deles. Quando o quadro chega primeiro, o participante aplica a mudança ao recebê-lo (`learn_membership`) e a conta na fase `channel`; o `Commit` que chega depois não acha mudança pendente, dá certo (a operação já está efetivada) e era contado sem mudança, que o `count_change` rotula `taba_operation="register"` sem `taba_reason`: um commit de entrada que nunca houve. A soma da fase `commit` por voto ficava em 1. Lido no código (`ClusterService::handle`, `Membership::apply_held`) e reproduzido de propósito retendo as chamadas de commit.
- **Correção (2026-11-10):** no servidor, um `Commit` sem mudança pendente que dá certo não é contado de novo (foi contado na fase `channel`); um que falha é contado como antes. No teste, a segunda fase do participante é `commit` **ou** `channel`. O transporte de teste ganhou `MemoryNetwork::hold_kind`/`release_kind` (um tipo de chamada retido até o teste soltá-lo). Teste novo `tests/failures.rs::a_commit_that_arrives_after_the_membership_frame_is_not_counted_again_as_a_join` (UC-FAL-019): com as chamadas de commit retidas, o participante aprende a exclusão pelo canal, e o commit solto depois não soma um `register`; sem a correção falhou na primeira execução (3 contra 2).
- **Verificação:** `ROUNDS=30 KEEP_GOING=1 docker/hang-hunt.sh failures`: em 240 execuções nenhum dos dois testes falhou.

**Histórico**

| Data | Evento |
|---|---|
| 2026-11-10 | Uma falha em 448 execuções de `ROUNDS=30 KEEP_GOING=1 docker/hang-hunt.sh failures` (rodada 26, execução 7). |
| 2026-11-10 | Causa achada (um commit que chegou depois do quadro `membership` contava como entrada); corrigido no servidor e no teste; 240 execuções na caça sem falha. |

## KI-030: Um nó reiniciado no mesmo endereço que entra fora da janela da votação

**Status:** Corrigido · **Achado em:** 2026-11-10 · **Corrigido em:** 2026-11-10

- **Teste:** `tests/failures.rs::a_node_that_restarts_with_the_same_address_waits_for_the_vote_and_joins_as_a_new_node` (UC-CNC-002, UC-CNC-007, UC-FRZ-005, UC-CAN-014).
- **Sintoma:** `failures.rs:723`, `the join request arrived in the middle of the vote`: o teste espera que o primeiro `join` que chega a um membro venha depois do primeiro `vote` e antes do primeiro `commit`. Nas caças de 2026-11-10 falhou 4 vezes em 448 execuções com a correção do KI-017 e uma vez em 240 execuções sem ela, então não vem dessa correção.
- **Causa:** o teste, não o servidor. Nos três logs guardados a tabela nunca teve o nó velho e o novo juntos e o nó novo entrou: só a ordem das chamadas falhou. A votação ficava aberta por 1,5 s fixos (um atraso no `unregister`), e o reinício do nó (`respawn_node`, que também espera enquanto a porta ainda está ocupada, `AddrInUse`, e a partida de um nó numa thread dividida com o cluster inteiro) sob a carga de 8 processos levou mais que isso: o `join` chegou a um membro depois do `commit` da exclusão, quando não havia mais votação para esperar. O servidor só precisa fazer um `join` esperar enquanto há votação aberta (`refuse_while_busy`, `wait_for_sync_turn`), e fez.
- **Correção (2026-11-10, no teste):** o `unregister` fica retido (`MemoryNetwork::hold_kind`) até o `join` do nó novo chegar a um membro, e só então é solto: a votação fica aberta o tempo que o reinício levar (o prazo do coordenador, de 5 s por chamada, com as novas tentativas, vai muito além). A mensagem da asserção agora mostra as posições do `vote`, do `join` e do `commit`.
- **Verificação:** `ROUNDS=30 KEEP_GOING=1 docker/hang-hunt.sh failures`: em 240 execuções este teste não falhou nenhuma vez.

**Histórico**

| Data | Evento |
|---|---|
| 2026-11-10 | 4 falhas em 448 execuções das caças com a correção do KI-017, 1 em 240 execuções da mesma caça sem ela. |
| 2026-11-10 | Causa achada (o reinício levou mais que a janela fixa da votação); corrigido no teste (o `unregister` retido até o `join`); 240 execuções na caça sem falha. |
| 2026-11-10 | Uma falha de outra asserção deste teste (o nó antigo e o novo juntos numa tabela) numa caça sobrecarregada pela suíte completa rodando ao mesmo tempo; registrada como [KI-034](36a-problemas-conhecidos.md#ki-034-um-nó-reiniciado-na-tabela-junto-com-o-antigo-numa-caça-sobrecarregada). |

## KI-029: Um aviso de falha que conta reconexões do canal sob carga

**Status:** Corrigido · **Achado em:** 2026-11-10 · **Corrigido em:** 2026-11-10

- **Teste:** `tests/failures.rs::a_node_that_announces_its_failure_is_excluded_while_its_channel_is_still_up` (UC-FAL-005, UC-FAL-023).
- **Sintoma:** `failures.rs:274`, `left: 2.0, right: 0.0`: a soma de `taba_cluster_channel_reconnects_total` nos dois nós saudáveis, que o teste espera ser zero (a votação foi aberta pelo aviso do nó, não pela conexão). Na caça que validou o KI-013 (`ROUNDS=30 KEEP_GOING=1 docker/hang-hunt.sh failures`, 8 processos do binário inteiro com os logs detalhados ligados) falhou em 86 das 240 execuções; não foi visto nas execuções normais.
- **Causa:** a asserção, não o servidor. O teste somava todas as séries do contador desde a partida do cluster, e o que queria dizer era "o canal com o nó 3 não caiu depois do aviso". Os três nós de um teste de cluster dividem uma thread, e sob a carga de 8 processos a entrada do nó 3 (a sincronização) levou de 9 a 11 s; nesse meio o canal **entre os nós 1 e 2** passou uma vez do prazo de silêncio (500 ms) e reconectou, uma conta em cada lado (o 2.0). Achado imprimindo as séries de cada nó logo depois do `settled` e depois da exclusão (linhas `HUNT` temporárias): a conta já estava lá antes do `set_failed`, não mudou com a exclusão e era sempre do par 1↔2, nunca do nó 3.
- **Correção (2026-11-10, no teste):** o teste lê só as séries com `taba.peer` = nó 3, e compara o valor depois da exclusão com o tirado logo depois do `settled`.
- **Verificação:** `ROUNDS=30 KEEP_GOING=1 docker/hang-hunt.sh failures` duas vezes: em 448 execuções este teste não falhou nenhuma vez.

**Histórico**

| Data | Evento |
|---|---|
| 2026-11-10 | Achado na caça que validou o KI-013: 86 falhas em 240 execuções sob essa carga. |
| 2026-11-10 | Causa achada (reconexões 1↔2 durante a entrada do nó 3, antes do aviso); corrigido no teste; 448 execuções na caça sem falha deste teste. |

## KI-028: Um novo prazo que não chega a todas as cópias em 30 s no arm64

**Status:** Corrigido · **Achado em:** 2026-11-09 · **Corrigido em:** 2026-12-07

- **Teste:** `tests/replication.rs::the_visibility_can_be_changed_and_an_expired_one_is_redelivered_without_propagation` (UC-INV-007, UC-INV-016).
- **Sintoma:** `waited 30 s for: the new deadline on all the copies` (`common/cluster.rs:89`), no job do servidor em arm64 do `release.yml` final da `v0.3.11` (execução 42725624609, commit `197d008`). O mesmo commit tinha passado nas duas arquiteturas no pull request e no candidato `v0.3.11-rc.3`; rodar de novo o job que falhou passou.
- **Causa:** no servidor. Na fila comum o dono entrega sozinho e conta a entrega às cópias depois, em segundo plano (D199); uma troca de prazo (`PUT .../visibility`) passa pelas duas fases logo depois do `GET`. Numa cópia a troca podia chegar **antes** da entrega a que se refere: gravava o prazo novo (600 s) e deixava o contador em 0, e então a entrega chegava e, como o `Messages::apply_deliveries` aceita qualquer entrega com contador não menor que o da cópia, punha de volta o prazo da entrega (60 s). A cópia terminava com o prazo de uma operação mais antiga. Reproduzido por `ROUNDS=8 KEEP_GOING=1 docker/hang-hunt.sh replication` (3 falhas em 64 execuções) e lido no código.
- **Correção (2026-11-10, no servidor):** o commit de uma troca de prazo grava em cada nó o `receiptToken` da entrega a que ela se refere (`Messages::apply_change`); uma entrega replicada com esse mesmo token é mais antiga que a troca, então traz só o seu `deliveryCount` e nunca o seu prazo. Uma entrega mais nova (outro token) é aplicada como antes. A doc [12](12-entrega.md) diz isso. Teste unitário `src/engine/messages/tests/cluster.rs::a_replicated_delivery_older_than_a_change_of_deadline_does_not_bring_the_deadline_back` (UC-INV-007, UC-INV-033), que falha sem a correção.
- **Verificação:** `ROUNDS=8 KEEP_GOING=1 docker/hang-hunt.sh replication` duas vezes depois da correção: em 128 execuções este teste não falhou nenhuma vez.
- **Reaberto e corrigido de novo (2026-12-07):** `waited 60 s for: the new deadline on all the copies` (`common/cluster.rs:93`) no job do servidor em arm64 do pull request #185 (execução 47949933051). Causa, no teste: ele esperava o novo prazo **e** `deliveryCount == 1` nas três cópias, o que o nó não promete. Na fila comum o dono conta a entrega às cópias depois, uma vez, e uma cópia a que a publicação chegou depois de o dono entregar nunca fica sabendo dela (D199, [12-entrega.md](12-entrega.md)); a troca de prazo é prometida ao quórum. Correção: o teste espera o novo prazo no dono (com `deliveryCount` 1) e em pelo menos duas cópias, confere que nenhuma cópia com ele tem contador maior e que nenhum nó entrega a mensagem depois do primeiro prazo (61 s) e antes do novo; depois, aos 601 s, a reentrega com `deliveryCount` 2, como antes. Verificação: o teste passou localmente; a suíte do pull request o roda nas duas arquiteturas.

**Histórico**

| Data | Evento |
|---|---|
| 2026-11-09 | Uma falha no arm64 na release final da `v0.3.11`; o job rodou de novo e passou. |
| 2026-11-10 | Reproduzido pela caça (3 em 64); causa achada (uma entrega replicada mais antiga que uma troca trazia o prazo de volta); corrigido no servidor; 128 execuções sem falha. |
| 2026-12-07 | Uma falha no arm64 no pull request #185 (a espera agora é de 60 s); reaberto. O commit seguinte do pull request rodou a suíte de novo. |
| 2026-12-07 | Corrigido no teste: ele esperava na terceira cópia um estado que a D199 não promete; agora confere o dono, o quórum e o que um cliente vê. |

## KI-027: Um teste de token que achou um pedaço do segredo no sal

**Status:** Corrigido · **Achado em:** 2026-11-09 · **Corrigido em:** 2026-11-09

- **Teste:** `tests/stored_definition.rs::each_token_is_a_row_with_the_salted_hash_and_never_the_secret`.
- **Sintoma:** `the secret is not in the row` (`stored_definition.rs:153`), no `cargo test` completo de 2026-11-09; 1 em 30 execuções do teste sozinho.
- **Causa (no teste):** o token é `tb_<id>.<secret>`, e o teste tomava como segredo o que vem depois do último `_` (`full.rsplit('_')`). O segredo é base64url e pode ter um `_`; aí o "segredo" era um pedaço de poucos caracteres, que aparecia por acaso dentro do sal ou do hash (também base64url) da linha.
- **Correção:** o segredo é o que vem depois do `.` (`split_once('.')`), 43 caracteres.
- **Verificação:** 40 execuções do teste sozinho, nenhuma falha; o `cargo test` completo passa.

**Histórico**

| Data | Evento |
|---|---|
| 2026-11-09 | Visto na suíte completa ao atualizar o `rusqlite` (sem relação com ele: a causa acima está no teste); corrigido no teste. |

## KI-026: Uma mensagem confirmada trazida de volta por uma vida mais antiga

**Status:** Corrigido · **Achado em:** 2026-11-09 · **Corrigido em:** 2026-11-09

- **Teste:** `tests/cold_start.rs::with_every_node_back_no_message_that_was_confirmed_is_delivered_again_whatever_the_falls` (UC-RTN-053).
- **Sintoma:** `round 1: <id> came back` em `cold_start.rs:696`: uma mensagem restaurada e confirmada na rodada 0 foi entregue de novo depois das quedas da rodada 1. Vista uma vez em 1800 execuções de processo de `KEEP_GOING=1 ROUNDS=180 PAR=10 docker/hang-hunt.sh cold_start`; não vista no CI.
- **Causa (confirmada, no servidor):** a ordem da restauração. Um nó que cai duas vezes guarda duas vidas: a mais antiga ainda tem a mensagem (uma cópia cuja remoção não chegou a ela antes da queda), e a mais nova registrou o ack no log de excluídos dela. A restauração pegava as vidas da mais antiga para a mais nova e **incorporava o log de cada vida logo antes de enviar as mensagens dela**, então a mensagem da vida antiga ia ao primário antes de o log da vida nova, que diz que ela morreu, estar no log do nó: a conferência dos mortos (o próprio log, os outros nós, o S3) não a achava, e a mensagem era ativada. A mesma brecha existia entre nós: a barreira da restauração contava as vidas que um nó anunciou, não se os logs delas já estavam no log dele, então um primário podia perguntar a um nó que ainda não os tinha incorporado. No log: a restauração da rodada 1 com `lives=3` enviou o `id` que a rodada 0 tinha restaurado, entregado e confirmado.
- **Correção:** o nó incorpora as linhas dos logs de **todas** as vidas quando a restauração dele começa, e só então diz aos outros `logsReady` em `GET /cluster/restore`; a barreira só conta as vidas de um nó depois disso (um nó de uma versão anterior não informa e conta como pronto). Dentro da passada, os logs de todas as vidas restauráveis (com o início da gravação) entram antes de a primeira mensagem de qualquer uma delas ser enviada ([07-cluster.md](07-cluster.md), seções 10.3 e 10.7).
- **Testes da correção:** `tests/restore_lives.rs::the_log_of_a_newer_life_is_in_before_the_messages_of_an_older_one_are_sent` (falha sem a correção: `node 1: an acknowledged message came back`) e `tests/restore_lives.rs::a_node_tells_its_lives_logs_are_in_only_when_its_answer_to_the_dead_has_them`.
- **Verificação:** `KEEP_GOING=1 ROUNDS=180 PAR=10 docker/hang-hunt.sh cold_start` com todas as correções de 2026-11-09: 1800 execuções de processo e **nenhum** `came back` (as únicas 2 falhas foram a corrida de "Uma definição oferecida a um nó que ainda estava entrando", corrigida depois). O `tests/restore_lives.rs` (12 testes) passa.

**Histórico**

| Data | Evento |
|---|---|
| 2026-11-09 | Achada pela caça que conferiu o `PortHold` (rodada 17 de 180); o log mostrou o `id` restaurado de novo por uma vida da rodada 0. Corrigida na ordem da restauração, com os dois testes acima. |
| 2026-11-09 | Verificada: 1800 execuções de processo da mesma caça com a correção, nenhum `came back`. |

## KI-025: Uma votação da partida a frio que não fecha em 30 s

**Status:** Corrigido · **Achado em:** 2026-11-09 · **Corrigido em:** 2026-11-09

- **Teste:** `tests/cold_start.rs::with_every_node_back_no_message_that_was_confirmed_is_delivered_again_whatever_the_falls` (UC-RTN-053), em `come_back_all`.
- **Sintoma:** `waited 30 s for: the vote closed on every node` (`common/cluster.rs:89`). Visto duas vezes em 1800 execuções de processo de `KEEP_GOING=1 ROUNDS=180 PAR=10 docker/hang-hunt.sh cold_start` (rodadas 3 e 16); não visto no CI.
- **Causa (no teste):** a mesma da seção abaixo. Os nós caíam um depois do outro, e sob carga os que ainda estavam de pé tinham tempo de votar a exclusão do primeiro que caiu e reescrever o manifesto da vida deles com uma tabela de dois. Na volta os discos discordavam da tabela: um nó começava sozinho com o grupo antigo de um, os outros formavam outro grupo, e só a sondagem dos IPs antigos (a cada 10 s) os juntava pelo reagrupamento (doc 07, seção 10.11), depois dos 30 s da espera. Os dois logs que falharam têm a linha `this side is the smaller and regroups` e um nó a mais que `starts alone` com `alive=1` do que os logs das outras falhas.
- **Correção:** o `fall_all` de `tests/cold_start.rs` corta a rede entre os nós (`isolate`) antes da primeira queda e a devolve (`restore`) depois da última: sem quórum ninguém é excluído, e todo disco fica com a tabela de três. Todos os testes do arquivo que derrubam o cluster inteiro o usam, e o `regroup.rs::two_groups` faz o mesmo.
- **Verificação:** `KEEP_GOING=1 ROUNDS=180 PAR=10 docker/hang-hunt.sh cold_start` com o `fall_all`: 1800 execuções de processo, **nenhum** `the vote closed on every node` e nenhum `the probe ended with a node missing` (antes: 2 + 2 em 1800); `KEEP_GOING=1 ROUNDS=60 PAR=10 docker/hang-hunt.sh regroup`: 600 execuções, nenhuma falha.

**Histórico**

| Data | Evento |
|---|---|
| 2026-11-09 | Visto duas vezes na caça que conferiu o `PortHold`; registrado com a causa em aberto. |
| 2026-11-09 | Causa achada nos logs (um manifesto com tabela de dois) e corrigida no teste (`fall_all`); verificado em 1800 execuções do `cold_start` e 600 do `regroup` sem nenhuma falha. |

## KI-024: Uma sondagem que não termina com o nó faltando em 30 s

**Status:** Corrigido · **Achado em:** 2026-11-09 · **Corrigido em:** 2026-11-09

- **Teste:** `tests/cold_start.rs::the_node_that_was_missing_when_the_probe_ended_joins_later_by_the_normal_join_and_the_condition_goes_away` (UC-RTN-057).
- **Sintoma:** `waited 30 s for: the probe ended with a node missing` (`common/cluster.rs:89`). Visto duas vezes em 1800 execuções de processo de `KEEP_GOING=1 ROUNDS=180 PAR=10 docker/hang-hunt.sh cold_start` (rodadas 28 e 161); não visto no CI.
- **Causa (no teste):** nos dois logs que falharam a sondagem **terminou** nos dois nós, com `expected=2`: a tabela da vida anterior tinha dois membros, não três, então dois membros ativos não "faltam" ninguém e o `members_missing` fica `false`. Os nós caíam um depois do outro (`while … fall`), e sob carga os dois que ainda estavam de pé votaram a exclusão do primeiro que caiu e gravaram o manifesto com a tabela de dois antes de caírem também.
- **Correção:** as quedas com a rede cortada, no `fall_all` (seção acima).
- **Verificação:** `KEEP_GOING=1 ROUNDS=180 PAR=10 docker/hang-hunt.sh cold_start` com o `fall_all`: 1800 execuções de processo, **nenhum** `the vote closed on every node` e nenhum `the probe ended with a node missing` (antes: 2 + 2 em 1800); `KEEP_GOING=1 ROUNDS=60 PAR=10 docker/hang-hunt.sh regroup`: 600 execuções, nenhuma falha.

**Histórico**

| Data | Evento |
|---|---|
| 2026-11-09 | Visto duas vezes na caça que conferiu o `PortHold`; registrado com a causa em aberto. |
| 2026-11-09 | Causa achada nos logs (um manifesto com tabela de dois) e corrigida no teste (`fall_all`); verificado em 1800 execuções do `cold_start` e 600 do `regroup` sem nenhuma falha. |

## KI-023: Um nó excluído enquanto sincroniza que não consegue voltar

**Status:** Corrigido · **Achado em:** 2026-11-09 · **Corrigido em:** 2026-11-10

- **Teste:** `tests/cold_start.rs::an_offered_definition_goes_to_every_member_of_the_table_and_not_only_to_the_peers_the_channel_knows` (UC-RTN-058), no `TestCluster::start_with(3, …)`, antes de o teste fazer qualquer coisa.
- **Sintoma:** `waited 30 s for: the node to join the cluster` (`common/cluster.rs:89`). Visto uma vez em 300 execuções de processo de `KEEP_GOING=1 ROUNDS=30 PAR=10 docker/hang-hunt.sh cold_start`; não visto no CI.
- **Causa (achada no log):** o terceiro nó se registrou (`new node registered` em 09.78) e estava sincronizando; sob carga o canal dele com os outros caiu e voltou três vezes (`reestablished` em 14.96, 15.07, 16.00), e em 16.57 os outros dois abriram a votação com `reason="channel-down"` e o excluíram (`yes=2 healthy=2`). O nó percebeu (`the sources excluded this node while it synchronized: redoing the join`), mas o ID dele estava congelado (D106: um nó excluído não volta por `left_secs=300`), e toda nova entrada foi recusada com `ingresso rejeitado (freezing)` (332 vezes) até o teste desistir. O keepalive dos testes (`200ms`, `FAST`) torna a queda mais provável, mas o caminho existe em produção: um nó excluído no meio da sincronização fica fora do cluster por 5 minutos ([PRB-111](30-decisoes.md#problemas-resolvidos-prb)).
- **Correção (2026-11-10, no servidor):** PRB-111 resolvido ([30-decisoes.md](30-decisoes.md#problemas-resolvidos-prb)): a exclusão de um nó que ainda está `syncing` na tabela não o congela (ele nunca serviu; a exclusão só limpa a tabela), então ele entra de novo na hora, com o mesmo ID; quem o via ativo o congela, e o quadro `frozen` chega aos outros. A doc [07](07-cluster.md#4-freezing-e-retorno-do-nó-excluído) diz isso. Testes `src/cluster/members/tests.rs::a_node_excluded_while_it_synchronizes_is_not_frozen_and_an_active_one_is` e `tests/failures.rs::a_node_excluded_while_it_synchronizes_is_not_frozen_and_joins_again` (UC-FRZ-015): os canais de um nó parado no meio da sincronização caem, os outros dois o excluem, e ele entra de novo; sem a correção falhou na primeira execução.
- **Verificação:** o teste novo falha sem a correção e passa com ela; `ROUNDS=10 KEEP_GOING=1 docker/hang-hunt.sh failures`: em 80 execuções nenhuma falha dele. A caça do `cold_start` em que foi visto (1 em 300) não foi repetida.

**Histórico**

| Data | Evento |
|---|---|
| 2026-11-09 | Visto uma vez na caça que conferiu a segunda solução da seção abaixo; causa lida no log e registrada com o PRB-111. |
| 2026-11-10 | PRB-111 resolvido: um nó excluído enquanto sincroniza não fica em freezing; teste que derruba os canais de um nó sincronizando; 80 execuções da caça do `failures` sem falha. |

## KI-022: Um ReceiveMessage grande do SDK Go antigo que perde a conexão sob carga

**Status:** Corrigido · **Achado em:** 2026-11-08 · **Corrigido em:** 2026-11-09

- **Teste:** os testes de contrato do gateway (`connectors/gateway-contract/run.sh`) num nó Taba, driver `go-old` (aws-sdk-go-v2 com `service/sqs` v1.26.0 e smithy-go v1.16.0): o `receive` de uma mensagem grande (200 KB).
- **Sintoma:** `operation error SQS: ReceiveMessage, https response error StatusCode: 200 … deserialization failed, failed to decode response body, read tcp …: use of closed network connection`, e a linha seguinte falha por não ter o receipt handle. Na máquina local, com a CPU carregada, cerca de 1 execução em 8; nunca nos emuladores.
- **Causa (confirmada, no cliente):** o net/http escreve o corpo da requisição direto no socket, o nó responde na hora e o `Do` retorna com os cabeçalhos. O smithy-go então fecha o corpo da requisição (`transport/http/client.go`). Depois de escrever o corpo, o net/http lê o corpo mais uma vez para conferir que não sobrou nada (`transferWriter.writeBody`, `doBodyCopy(io.Discard, body)`); essa leitura passa pelo `WriteTo` do `safeWriteToReadCloser` do smithy-go, que depois do fechamento responde `io.EOF` em vez de `(0, nil)`. Com a máquina carregada e essa leitura vindo depois do fechamento, o `persistConn.writeLoop` toma o `EOF` como erro de escrita e fecha a conexão no meio da resposta. O mesmo código está no smithy-go v1.28.8, mas o SDK atual não falhou nas nossas execuções. O nó responde certo: `Content-Length` correto, sem `Connection: close`, sem FIN nem RST do lado dele.
- **Correção:** só no teste. O driver Go entrega ao net/http o corpo da requisição sem o `WriteTo` (`plainBodyTransport` em `drivers/go/main.go`): um `Read` comum depois do fechamento é `(0, io.EOF)`, que o `io.Copy` toma como o fim do corpo.
- **Como foi achado:** um `tcpdump` no namespace de rede do nó (`-i eth0`, iniciado depois do `docker restart` do `gw_target_taba_up`; com `-i any` não capturou nada) mostrou o RST saindo do cliente no meio de uma resposta bem formada. Um invólucro de `net.Conn` no driver mostrou o `persistConn.writeLoop` fechando a conexão, e o `httptrace.WroteRequest` deu o erro: `EOF`. Desligar o keep-alive não resolveu (2 falhas em 19 execuções); esconder o `WriteTo` resolveu.
- **Verificação:** com a correção, 40 de 40 execuções do cenário de 200 KB passaram sob a mesma carga (12 containers usando a CPU); antes dela, entre 1 em 20 e 7 em 20 falhavam. O SDK atual e o antigo passam todos os cenários.

**Histórico**

| Data | Evento |
|---|---|
| 2026-11-08 | Falhou no CI da cadeia de release da v0.3.10 (testes de contrato do gateway num nó Taba); passou quando o job rodou de novo. |
| 2026-11-09 | Reproduzido localmente com uma mensagem de 200 KB e 10 a 12 containers usando a CPU (entre 1 em 20 e 7 em 20 execuções); causa achada com uma captura e os rastros do cliente, corrigida no driver. |

## KI-021: Uma contagem de um emulador logo depois de um receive

**Status:** Corrigido · **Achado em:** 2026-11-08 · **Corrigido em:** 2026-11-09

- **Teste:** os testes de contrato do gateway nos emuladores (`run.sh --target emulator`, o job "Scenarios on the emulators"), driver `rust-current`, linha 115 de `aws/sqs-standard.scn`.
- **Sintoma:** `getQueueAttributes :: attr_ApproximateNumberOfMessages=2 but was '0'` depois de um `sendBatch` de três mensagens e um `receive` de uma, no ElasticMQ. A mesma linha passou no nó Taba na mesma execução.
- **Causa:** a linha pedia uma contagem exata logo depois de um receive, mas o SQS chama essas contagens de aproximadas (podem demorar a se acertar), e o `sendBatch` antes dela não conferia que as três entradas foram aceitas. Qual das duas coisas o emulador fez não se sabe (uma ocorrência, não reproduzida). Não é o nó: o Taba responde as contagens a partir do índice da fila naquele instante (`topic_snapshot`).
- **Correção:** só no teste. `aws/sqs-standard.scn` confere `sendBatch … => ok=3 failed=0` e só que as duas contagens estão lá (`>=0`); as contagens exatas foram para `taba/limits-sqs.scn`, que só roda no Taba.
- **Verificação:** o contrato inteiro passou no nó Taba (as 12 variantes de SDK, 286 de 286 linhas cada, o consumidor nativo e os testes cruzados) e nos emuladores (173 de 173 linhas SQS e 50 de 50 SNS em cada variante).

**Histórico**

| Data | Evento |
|---|---|
| 2026-11-08 | Falhou uma vez no CI do pull request do provider Pulumi, nos emuladores; passou quando o job rodou de novo. |
| 2026-11-09 | Não reproduzido localmente. O log do job que falhou mostra que o alvo era o ElasticMQ, não o nó; a linha foi dividida como acima. |

## KI-020: Uma mensagem entregue duas vezes depois da reunião de uma partição

**Status:** Corrigido · **Achado em:** 2026-11-07 · **Corrigido em:** 2026-11-09

- **Teste:** `tests/partition.rs::the_half_that_loses_the_reunion_keeps_what_it_accepted_while_apart` (UC-FAL-026, a medição de R1 em [37-garantias.md](37-garantias.md)).
- **Sintoma:** no job do servidor em arm64 do `release.yml` do merge do #63 (run 42409549368), o teste terminou com `delivered twice: [(18, 2)]` em `partition.rs:147`: nenhuma mensagem perdida, mas a de `seq` 18 (publicada no nó 3, da metade que fica com 3 e 4) foi entregue duas vezes. O mesmo commit passou no amd64, no CI do pull request e na `v0.3.8-rc.1`, que tem o mesmo código do servidor.
- **Causa (confirmada, no servidor):** uma conferência dos mortos separada da gravação. Os dois nós da metade perdedora guardam uma cópia de cada mensagem que aceitaram (o fator de replicação), então os dois restauram a sua vida e mandam a mesma mensagem, com o mesmo `id`, ao novo primário. O primário confere os mortos de cada lote (`accept_restore`: o próprio log, o log dos outros nós, o S3) e só depois ativa. Os dois lotes passaram pela conferência enquanto a mensagem ainda estava viva; a cópia do primeiro foi ativada, entregue e confirmada (o `id` foi para o log de excluídos); então o lote do segundo chegou à gravação, que só perguntava se o nó tinha a mensagem (`holds`), e a gravou de novo. No log de uma execução que falhou: duas linhas `lost message recovered` para o mesmo `id` com 19 ms de diferença, e as duas entregas com `deliveryCount=1` em dois nós diferentes, cada ack respondido com `204`. Não era o *pelo menos uma vez* de um ack que falhou, que teria voltado com `deliveryCount=2`.
- **Correção:** a gravação de uma mensagem recuperada ou restaurada lê de novo o log de excluídos **sob a mesma trava do tópico** (`Messages::apply_recovered`, usado por `Recovery::apply_local`; uma resposta nova, `Loaded::Dead`, que conta como resolvida). Um ack tira a mensagem e grava a exclusão sob essa mesma trava, então, quando a mensagem não está lá, o log já diz se ela morreu.
- **Teste da correção:** `src/engine/messages/tests/lives.rs::a_copy_of_a_message_acknowledged_after_the_check_of_the_dead_is_not_stored_again` (falha sem a correção: `left: Stored, right: Dead`).
- **Como foi achado:** o `docker/hang-hunt.sh partition` (8 processos, 40 rodadas) reproduziu em 4 de 320 processos; uma linha `HUNT` temporária no `drain` do teste (nó, `seq`, `id`, `deliveryCount`, status do ack) mostrou o mesmo `id` entregue por dois nós e os dois acks aceitos.
- **Verificação:** com a correção, a mesma caça rodou 120 rodadas de 8 processos (960 execuções) sem problema; antes dela, 4 de 320 falharam.

**Histórico**

| Data | Evento |
|---|---|
| 2026-11-07 | Uma falha em arm64 no `release.yml` do merge do #63, que só mudou conectores e documentação; os jobs que falharam rodaram de novo. |
| 2026-11-07 | O `docker/hang-hunt.sh partition` (8 processos ao mesmo tempo) reproduziu na rodada 12: `delivered twice: [(17, 2)]`. O log ficou em `target/hang-hunt/run_12_2.log`, ainda não lido. |
| 2026-11-09 | A caça (40 rodadas de 8 processos) falhou em 4 processos com a mesma assinatura; a causa foi achada no log com uma linha temporária no teste e corrigida na gravação da restauração. |

## KI-019: Um teste de lote que contou as chamadas antes do commit em segundo plano

**Status:** Corrigido · **Achado em:** 2026-11-07 · **Corrigido em:** 2026-11-07

- **Teste:** `tests/batch.rs::a_batch_of_publications_goes_through_each_phase_in_one_call_per_node_and_group` (e, com o mesmo padrão, `operations_waiting_for_the_same_node_travel_in_fewer_calls_than_operations` e `with_max_items_1_every_operation_goes_in_a_call_of_its_own`).
- **Sintoma:** no job do servidor em arm64 do pull request #62, `batch.rs:436` falhou com `362`: o teste esperava pelo menos 400 chamadas de registro e commit entre os nós para 100 publicações. Os outros 9 testes do arquivo passaram.
- **Causa:** o teste, não o lote. O coordenador responde quando o quórum confirma o commit (o primário e mais um nó); o terceiro nó recebe o commit em segundo plano ([doc 10](10-publicacao.md)). O teste contava as chamadas da rede em memória logo depois da resposta, então num runner lento parte dos commits ainda não tinha saído.
- **Correção:** os três testes esperam (`eventually`, até 30 s) que o número esperado de chamadas tenha passado antes de compará-lo com o número de lotes. O que eles provam continua igual. O código do servidor não mudou.

**Histórico**

| Data | Evento |
|---|---|
| 2026-11-07 | Uma falha em arm64 no #62. Testes corrigidos; 0 falhas em 40 execuções do arquivo inteiro (10 rodadas de 4 processos) no Windows. |

## KI-018: Um segundo canal que não é fechado primeiro

**Status:** Corrigido · **Achado em:** 2026-11-05 · **Corrigido em:** 2026-11-05

- **Teste:** `tests/channel.rs::two_connections_at_once_end_with_a_single_channel_per_pair`.
- **Sintoma:** no job do servidor em arm64 do pull request "Release v0.3.6" (#52), `channel.rs:599` falhou com `assertion failed: closed.is_none()`: a primeira coisa que o teste leu da conexão extra foi uma mensagem, não o fechamento. Os outros 15 testes do arquivo passaram.
- **Causa:** o teste, não o canal. `Channels::install` só recusa a conexão extra quando o nó tem, naquele instante, um link aberto por ele mesmo; com um link aberto pelo outro lado, ou sem link, ele fica com a nova e conversa nela até o nó 1 reabrir a sua, e aí a conexão extra fecha. Esse é o comportamento projetado (o mesmo lado reabrindo substitui o link antigo), mas o teste exigia que a primeira coisa lida fosse o fechamento. O log da falha capturada mostra o link do par caindo 3 ms antes da asserção, o que não acontece no caminho que o teste supunha. Qual link o nó 2 tinha não vai para o log, então esse detalhe vem do código.
- **Correção:** o teste lê até a conexão fechar, com limite de 30 s. O que ele prova continua igual: a conexão do menor hash fecha e sobra um canal. O código do servidor não mudou.

**Histórico**

| Data | Evento |
|---|---|
| 2026-11-05 | Uma falha em arm64 no #52. Não reproduzida na caça: 0 falhas em 480 execuções do teste sozinho (60 rodadas de 8 processos) e 0 em 320 execuções do arquivo inteiro (40 rodadas de 8 processos). |
| 2026-11-05 | Reproduzida uma vez em outras 320 execuções do arquivo inteiro, com o log guardado. Teste corrigido; a mesma caça depois: 0 falhas em 320 execuções. |

## KI-017: Um nó que para de responder e não é excluído em 30 s

**Status:** Corrigido · **Achado em:** 2026-11-04 · **Corrigido em:** 2026-11-10

- **Teste:** `tests/failures.rs::a_node_that_stops_answering_with_the_connection_open_is_detected_and_excluded`.
- **Sintoma:** no job do servidor em amd64 do back-merge `main → release` depois da `v0.3.5` (#50), o teste terminou com `waited 30 s`. Rodar o job de novo passou.
- **Causa:** no servidor. O nó mudo (`set_silent`: recebe e não responde nada) continua **abrindo** conexões com os outros, e não diz nada nelas; cada uma punha o canal "de pé" pelos 500 ms de carência antes de o silêncio fechá-la, a cada uns 660 ms. `Channels::is_live`, o que o votante confere antes de responder, contava a conexão como viva desde a abertura (`heard` começa na abertura), então na maior parte do tempo cada nó saudável "alcançava" o nó mudo. Nas execuções que falharam os dois saudáveis abriram a votação juntos (`channel-down`), cada um respondeu `no` à do outro, as duas terminaram em `the vote did not reach the quorum ... yes=1 healthy=2`, e `vote_opened` só volta a `false` quando o par fala: nenhuma votação nova veio nos 22 s que sobravam. Achado em 17 logs guardados da caça do KI-013 (o teste é o último a rodar, então o fim do log é só o cluster dele).
- **Correção (2026-11-10, no servidor):** cada conexão tem `spoke`, ligado pela primeira mensagem do par nela; `is_live` exige isso além do prazo de silêncio, e a carência da conexão nova antes de o silêncio fechá-la é a mesma. A doc [07](07-cluster.md) diz o que é "alcançar". Teste novo `tests/failures.rs::a_connection_the_mute_node_opens_does_not_make_it_reachable_to_the_vote` (UC-FAL-002): com o nó 3 mudo, toda vez que o nó 1 vê o canal de pé de novo, `is_live` é falso; sem a correção falhou na primeira execução (191 conferências "vivo" em 4 s).
- **Verificação:** `ROUNDS=30 KEEP_GOING=1 docker/hang-hunt.sh failures` duas vezes: em 448 execuções este teste não falhou nenhuma vez; a mesma caça com o servidor como era (240 execuções) o fez falhar 18 vezes, e o teste novo 234 vezes.

**Histórico**

| Data | Evento |
|---|---|
| 2026-11-04 | Uma falha em amd64 no #50; rodar o job de novo passou. |
| 2026-11-10 | 17 falhas nas 240 execuções da caça que validou o KI-013. |
| 2026-11-10 | Causa achada (uma conexão aberta pelo nó mudo contava como alcançá-lo); corrigido no servidor; 448 execuções na caça sem falha deste teste. |

## KI-016: Um teste de replicação cujas 14 publicações não caíram no nó isolado

**Status:** Corrigido · **Achado em:** 2026-11-03 · **Corrigido em:** 2026-11-03

- **Teste:** `tests/replication.rs::with_a_node_down_only_the_publications_it_owns_fail_and_the_replica_catches_up`.
- **Sintoma:** nos checks do merge de volta `main → release` depois da `v0.3.3` (#43), o job do servidor no amd64 falhou em `replication.rs:393` com `ok 14 failed 0`: nenhuma das 14 publicações foi recusada.
- **Causa:** o teste isola o nó 3 e espera que algumas publicações falhem, as que têm o nó 3 como primário; o primário vem do hash do `id` aleatório de cada mensagem, então com 14 publicações fixas nenhuma cai no nó 3 com probabilidade (2/3)^14, cerca de uma vez em 300 execuções. Não tem relação com uma mudança de código.
- **Correção:** o teste publica até ter visto os dois resultados (pelo menos uma aceita e uma recusada), no mínimo 14 e no máximo 60 vezes; a chance de não cair no nó 3 em 60 é de cerca de 10^-11.
- **Verificação:** o teste passou 5 de 5 e o arquivo de 21 testes passou.

**Histórico**

| Data | Evento |
|---|---|
| 2026-11-03 | Falhou uma vez no amd64 no #43 (`ok 14 failed 0`); o teste publica até ver os dois resultados. |

## KI-015: Um teste de sincronização cuja segunda store achou o banco travado no arm64

**Status:** Corrigido · **Achado em:** 2026-11-03 · **Corrigido em:** 2026-11-03

- **Teste:** `tests/sync.rs::a_message_that_is_listed_but_has_no_content_anywhere_is_a_loss_and_the_sync_goes_on` (UC-SIN-025 a 028).
- **Sintoma:** na rodada do `release.yml` em `main` para a `v0.3.3` (merge do #38), o job do servidor no arm64 falhou em `sync.rs:322`: `evict_body(...).unwrap()` sobre `SqliteFailure(DatabaseBusy, "database is locked")`; o release parou antes de publicar. O mesmo código passou no amd64, na rodada da candidata e nos checks do pull request.
- **Causa:** o teste abre uma segunda `MessageStore` sobre o banco de um nó que está rodando para apagar um corpo, e o nó pode estar escrevendo no mesmo banco (a escritora, a limpeza do log de mensagens excluídas): a escrita do teste recebe `SQLITE_BUSY`. Um nó tem uma store só por banco, então o produto não é afetado; o runner arm64, mais lento, aumentou a janela.
- **Correção:** o teste tenta apagar de novo enquanto o banco está travado (`eventually`), e falha em qualquer outro erro.
- **Verificação:** o teste passou 5 de 5 sozinho e o arquivo de 12 testes 3 de 3.

**Histórico**

| Data | Evento |
|---|---|
| 2026-11-03 | Falhou uma vez no arm64 no release de `main`; o teste tenta de novo enquanto o banco está travado. |

## KI-014: Um consume com ack que falha uma vez no docker/validate.sh depois de um drain

**Status:** Corrigido · **Achado em:** 2026-11-03 · **Corrigido em:** 2026-11-04

- **Teste:** `docker/validate.sh`, etapa "No acknowledged message was lost": `drain_topic validation-crash` chama `taba-cli consume --max 10 --wait 3 --ack` em laço logo depois de o `taba-1` sair por drain e voltar.
- **Sintoma:** um `taba-cli consume` saiu com código 1 e o script parou (`Failed (code 1)`) sem dizer por quê: o `taba_cli` jogava fora o stderr do `docker compose run`, e o erro do `taba-cli` junto. Foi a primeira rodada depois de a máquina reiniciar, com o Docker Desktop recém-iniciado: o cluster levou 402 s para ficar saudável (24 s na rodada seguinte). A rodada seguinte, no mesmo código, passou em todas as etapas (50 mensagens publicadas, todas recebidas e confirmadas).
- **Causa:** uma mensagem já confirmada voltava à vida a partir do backup em S3. Quando um membro sai do cluster, cada nó roda o `recover_missing` na rodada seguinte de heartbeat e busca no bucket o que deveria guardar e não tem. Para saber o que está morto ele lia só o journal no bucket, que chega atrasado (`backup.meta.interval`), e não o log de excluídas do próprio nó. Uma mensagem que já estava num segmento (o drain do nó que saiu envia tudo) e foi confirmada nos segundos antes dessa rodada voltava, só naquele nó. Ela era entregue de novo, e o ack dela não conseguia mais fechar o quórum: o primário aceitava e os outros dois nós, que não a tinham mais, respondiam `message.not-found`, e o cliente recebia `503 cluster.quorum-unavailable`. Nenhuma mensagem se perdeu; mensagens confirmadas foram entregues de novo. Só clusters com `backup.s3.bucket` são afetados. O defeito é do nó, não da máquina: a primeira falha pareceu ligada a uma partida lenta só porque o tempo da rodada de heartbeat decide se os acks vêm antes.
- **Como foi achado:** com o cluster mantido de pé depois de uma falha (`TABA_KEEP=1`), o log da rodada que falhou tem `messages that only existed on dead nodes came back from S3 recovered=5` menos de um segundo depois dos acks; o `memoryMessages` dos três nós era `1 6 1`, onde um tópico saudável tem o mesmo número em todos; e 5 das mensagens ainda entregues estavam na tabela `excluded` dos três nós.
- **Correção:** o `recover_missing` também pula o que o log de excluídas do nó tem (`src/cluster/backup/restore.rs`). O ack grava a exclusão antes de tirar a mensagem do índice, sob a mesma trava, então uma mensagem que o nó não guarda mais já está no log. Teste: `tests/backup.rs::a_message_acked_before_the_journal_reaches_the_bucket_does_not_come_back_from_s3`, que falha sem a correção (a recuperação devolve 1). UC-BKP-046.
- **Verificação:** o `docker/validate.sh` falhou 4 de 4 rodadas nesta máquina antes da correção (uma delas em `a3bdab9`, antes do gateway SQS e SNS) e passou 3 de 3 com ela.

**Histórico**

| Data | Evento |
|---|---|
| 2026-11-03 | Uma falha na primeira rodada depois de reiniciar a máquina (cluster saudável em 402 s); a rodada seguinte passou. O `taba_cli` agora mostra o erro. |
| 2026-11-04 | Quatro falhas seguidas com `cluster.quorum-unavailable` na mesma etapa, inclusive no commit anterior ao gateway; a `v0.3.5` foi promovida com a falha registrada no pull request dela. |
| 2026-11-04 | Causa achada e corrigida: o `recover_missing` ignorava o log de excluídas. Teste novo; o `docker/validate.sh` passou 3 de 3. |

## KI-013: Uma votação de exclusão que falha uma vez na suíte completa

**Status:** Corrigido · **Achado em:** 2026-10-29 · **Corrigido em:** 2026-11-10

- **Teste:** `tests/failures.rs::only_the_lowest_node_id_among_the_healthy_coordinates_the_exclusion` (UC-FAL da exclusão), a asserção sobre os coordenadores das chamadas `unregister` (linha 1087).
- **Sintoma:** falhou uma vez num `cargo test` completo num contêiner Linux (22 testes do arquivo em paralelo com a carga dos outros binários); sozinho passou 3 de 3, e uma segunda execução completa passou.
- **Causa:** não identificada. Não toca o register de uma mensagem (achado ao validar [um register que verificou a mensagem antes de tomá-la](#ki-010-um-register-que-verificou-a-mensagem-antes-de-tomá-la)). A leitura a conferir é um segundo nó saudável que também registra a saída antes de ver a primeira terminada.
- **Hipótese (2026-11-09, não confirmada):** o teste exige algo que o servidor não garante sob carga, então o defeito estaria no teste. No `exclude()` (`cluster/vote/mod.rs`) cada nó que fecha o quórum ordena os eleitores que responderam a ele e espera `rank × write.commit.timeout` antes de coordenar; nos testes esse prazo é de 400 ms (`FAST` em `common/cluster.rs`). No `unregister_node_traced` um nó só envia `unregister` aos outros se a fase 1 do de menor ID ainda não chegou a ele (senão o registro local falha com `cluster.conflict` antes de qualquer chamada). Então um segundo coordenador aparece quando o de menor ID começa a exclusão mais de 400 ms depois do segundo: sob carga cada nó vê o canal do candidato cair num instante diferente, e a votação espera a resposta de todos os eleitores, de modo que um eleitor lento atrasa o quórum de um nó e não o de outro. O segundo nó então recebe `cluster.conflict`, espera, encontra o nó fora da tabela e termina com `excluded`: a exclusão está certa, mas o teste vê dois remetentes de `unregister` e falha.
- **A outra asserção (2026-11-10):** no CI o teste também falhou em `all the healthy ones voted` (`network.count("vote") >= 4`), o caso oposto: o de menor ID excluiu o candidato tão rápido que os outros o encontraram já fora da tabela e não abriram a votação deles (o `open` retorna quando o candidato não é membro), então houve menos de quatro chamadas `vote`. As duas asserções dependem do tempo entre os nós; o teste precisa conferir o que o servidor garante (uma exclusão, nenhuma falha) e não quantos nós chegaram a votar ou a coordenar.
- **Como confirmar:** a caça abaixo, e no log os instantes em que cada nó abriu a votação e fechou o quórum, e quem foi o coordenador a mais. Se os ranks diferirem entre os nós (um eleitor que não respondeu a um deles), a causa pode estar no servidor.
- **Correção, se confirmada (no teste):** um `TABA_WRITE_COMMIT_TIMEOUT` maior para este teste (5 s, por exemplo), para o escalonamento absorver a variação sob carga; ou a asserção trocada por "o primeiro `unregister` veio do de menor ID e a exclusão não falhou".
- **Correção (2026-11-10, no teste):** o teste roda com `TABA_WRITE_COMMIT_TIMEOUT=5s`, de modo que a vez do segundo nó (5 s) é maior que a diferença entre os instantes em que os nós veem a queda sob carga; e a contagem de todos os `vote` foi trocada por "o coordenador pediu o voto a cada um dos outros três saudáveis", que vale sempre que ele fechou o quórum. O servidor não mudou: o que ele garante (uma exclusão, nenhuma falha) já era conferido.
- **Verificação:** `ROUNDS=30 KEEP_GOING=1 docker/hang-hunt.sh failures` (8 processos do binário inteiro ao mesmo tempo, logs detalhados ligados): nas 30 rodadas (240 execuções) este teste não falhou nenhuma vez. As outras falhas dessa caça são o [KI-029](#ki-029-um-aviso-de-falha-que-conta-reconexões-do-canal-sob-carga) e o [KI-017](#ki-017-um-nó-que-para-de-responder-e-não-é-excluído-em-30-s).

**Histórico**

| Data | Evento |
|---|---|
| 2026-10-29 | Uma falha na suíte completa, 3 passagens sozinho, 1 passagem completa depois. |
| 2026-11-09 | Hipótese registrada a partir da leitura do código (o escalonamento de 400 ms dos testes curto demais sob carga); ainda não confirmada por uma caça. |
| 2026-11-10 | Falhou no job do servidor em amd64 do pull request "Release v0.3.12" (#82) na outra asserção, `all the healthy ones voted`; o job rodou de novo. |
| 2026-11-10 | Corrigido no teste (vez de 5 s, o voto conferido no coordenador); 240 execuções na caça sem falha deste teste. |

## KI-011: Um sinal de pronto perdido que a caça não corrige a tempo

**Status:** Corrigido · **Achado em:** 2026-10-29 · **Corrigido em:** 2026-11-10

- **Onde:** `tests/replication.rs::a_lost_ready_signal_is_corrected_by_the_periodic_repeat`.
- **Sintoma:** em `docker/hang-hunt.sh replication` (8 processos ao mesmo tempo, 15 threads cada) falha em cerca de 3 de 5 processos de cada rodada, de três jeitos: o nó 2 consome só parte das mensagens nos 10 s da espera (`left: 4, right: 9`), ou uma publicação responde `503 cluster.commit-timeout` ou `403 cluster.not-member` (`replication.rs:40`). Passa sozinho e na execução normal da suíte.
- **Causa:** o teste, não o servidor. O `MemoryNetwork::lose_kind(host, "channel", …)` não perde só os quadros: um quadro perdido derruba o canal, e cada reabertura do canal é uma chamada `channel` que também se perde. Então o teste mantinha os três canais derrubados enquanto publicava; sob carga as 9 publicações levavam mais que as tentativas de reconexão do `FAST`, os nós abriam a votação de exclusão uns contra os outros e excluíam nós no meio do teste, o que dava o `403 cluster.not-member`, o `404 topic.not-found`, o `503` e as mensagens que nunca voltavam ao nó 2 (a tabela tinha mudado). Reproduzido por `ROUNDS=8 KEEP_GOING=1 docker/hang-hunt.sh replication` (44 falhas do arquivo em 64 execuções, a maioria deste teste).
- **Correção (2026-11-10, no teste):** o teste parte com `NO_VOTE` (como os outros testes do arquivo que cortam a rede): os canais ficam derrubados enquanto ele publica, ninguém é excluído, e a repetição do estado corrige a tabela como o teste quer mostrar.
- **Verificação:** `ROUNDS=8 KEEP_GOING=1 docker/hang-hunt.sh replication` duas vezes depois da correção: em 128 execuções este teste não falhou nenhuma vez.

**Histórico**

| Data | Evento |
|---|---|
| 2026-10-29 | Encontrado na caça que validou o `take` e o repasse da FIFO no lote. A mesma caça nos dois commits anteriores deu a mesma taxa, então já estava lá. |
| 2026-11-10 | Causa achada (o corte dos canais durava mais que as tentativas de reconexão e os nós se excluíam); corrigido no teste com `NO_VOTE`; 128 execuções sem falha. |

## KI-010: Um register que verificou a mensagem antes de tomá-la

**Status:** Corrigido · **Achado em:** 2026-10-27 · **Corrigido em:** 2026-11-28

- **Onde:** `src/cluster/replication/replica.rs` (`Replica::register`, `reserve`). Achado pelo `tests/chaos.rs` ([37-garantias.md](37-garantias.md)), sementes 2, 3 e 4, [PRB-077](30-decisoes.md#problemas-resolvidos-prb).
- **Sintoma:** em cerca de 8 % dos processos da caça (`docker/hang-hunt.sh chaos`, 8 de cada vez; 13 em 160), "I5: seq N was acked on its queue and also reached the dead-letter" e, em alguns, "I3: seq N was acked (204) and delivered again".
- **Como foi achado:** o relatório de falha da rodada de caos agora tem um dump da mensagem que quebrou o I3 ou o I5 (onde ela está, em cada nó e em cada fila: `diagnosis`), e a caça foi rodada com uma linha em cada register, commit, rollback e expiração da réplica e no começo e no fim de cada ack e ida para a dead-letter (tiradas depois). A primeira leitura (um register expirado) estava errada: **nenhum register expirou** em nenhuma das rodadas que falharam. No log de uma, a ida para a dead-letter registrou e deu commit nos três nós (+80 ms), e só depois o register do ack chegou a eles, 120 ms depois de enviado, e foi aceito.
- **Causa:** `ack_step`, `register_write` e `visibility_step` verificavam a mensagem (`check_visibility`, `check_publish`...) numa thread bloqueante e depois chamavam o `register`. A verificação e a reserva da mensagem eram dois passos sem trava entre eles, e sob carga (8 processos ao mesmo tempo) uma operação inteira cabia no intervalo: o ack verificava uma mensagem que estava na fila, a ida para a dead-letter registrava e dava commit, e o ack registrava, dava commit (aplica-se a uma mensagem que já saiu, sem erro) e era confirmado ao cliente com `204`.
- **Correção:** o `register` reserva a mensagem primeiro (`by_message`, `409 cluster.conflict` para quem chega nesse meio-tempo) e roda a verificação com a reserva mantida; uma verificação que falha, ou uma chamada abandonada no meio dela, solta a reserva (`Reservation`, no `Drop`). O register repetido depois da decisão e o replay de eventos não verificam nada e não são afetados.
- **Teste:** `replica::tests::a_register_holds_the_message_while_its_check_runs` (uma verificação lenta; a segunda operação deve receber o conflito) e `a_register_whose_check_fails_releases_the_message`. Verificação: a mesma caça, 20 rodadas de 8 processos: **0 falhas em 160** (antes da correção, 13 em 160); suíte completa, clippy e fmt.
- **Não fazer:** aumentar o `write.pending.ttl` ou as esperas da rodada: nada expirou.
- **Voltou (2026-11-06 a 2026-11-28), com uma segunda causa:** o `chaos.yml` noturno (200 sementes) falhou em 8 noites com as mesmas violações (sementes 310069, 312136, 313055, 316014, 318193, 320099, 324157, 326102). A caça (`docker/hang-hunt.sh chaos seed_`) reproduziu na rodada 11 (1 processo em 88, semente 2): o ack da segunda entrega voltou `204` **depois** de a mensagem chegar à dead-letter. Desta vez **registers expiraram**: o log tinha 17 "pending register expired" em 4 ms (16:00:51.336) e, 10 ms depois, a ida para a dead-letter que recebia `409 cluster.conflict` havia 0,9 s passou; o commit atrasado do ack achou então o register sumido, registrou de novo com `Request::decided` (sem verificação) e foi confirmado. Os registers expiraram porque o `write.pending.ttl` era medido no relógio de parede (`Clock::now`), que a rodada salta 8 s (a falha "clock +8 s", e a cada 300 ms enquanto acomoda): um commit a caminho de um nó que esteve mudo espera os 5 s da chamada, nos quais o relógio do teste andou mais de 100 s. Em produção o mesmo acontece com um salto do relógio de parede de `write.pending.ttl` ou mais (NTP, uma máquina virtual que volta) enquanto há commits a caminho. É a forma do [PRB-085](30-decisoes.md#problemas-resolvidos-prb) que a pendência achava que a rodada não exercitava.
- **Correção (2026-11-28):** o `write.pending.ttl` é medido no relógio monotônico (`Clock::elapsed`; [D245](30-decisoes.md)). No relógio dos testes, o `advance` move os dois relógios e o `jump` só o de parede, e o monotônico também segue o tempo real; a rodada salta (`jump`) e dá aos nós um `write.pending.ttl` de 10 s, o dobro dos 5 s de uma chamada a um nó mudo.
- **Teste (2026-11-28):** `tests/replication.rs::a_wall_clock_jump_does_not_expire_an_ack_waiting_for_its_commit` (UC-CHS-006): os commits de um ack levam 1,5 s, o relógio de parede salta 31 s, o dono tenta a ida para a dead-letter. No código de antes da correção falha com "the ack was confirmed (204 No Content) and the message is also in the dead-letter on nodes [1, 3]"; com ela, passa. Unitários em `src/core/clock/tests.rs`.
- **Verificação (2026-11-28):** a mesma caça com a correção (`ROUNDS=40 PAR=8 KEEP_GOING=1 docker/hang-hunt.sh chaos seed_`, com os logs detalhados ligados): **0 falhas em 320 processos** (1 280 execuções das sementes 1 a 4; antes da correção, 1 em 88 processos). As 9 sementes que falharam na rodada noturna (310069 a 332081) passaram uma a uma; suíte completa, clippy e fmt.

**Histórico**

| Data | Evento |
|---|---|
| 2026-10-27 | Visto com saltos de relógio de 35 s (3 rodadas em 400): achou-se que era um register expirado (a primeira forma do PRB-077). |
| 2026-10-29 | Visto sem saltos de relógio na caça (3/96, 5/96, 3/96 no código antes dos lotes e com eles): os lotes não mudaram a taxa. |
| 2026-10-29 | O dump e as linhas em cada register mostraram que nenhum register expirou: a verificação rodava antes da reserva. Corrigido reservando primeiro. 0 falhas em 160 processos. |
| 2026-11-06 a 2026-11-22 | O `chaos.yml` noturno falhou em 8 noites com I5 (e I3 em metade delas), uma semente em cerca de 200 de cada vez. |
| 2026-11-28 | Reproduzido na caça (1 em 88 processos) com os logs detalhados: registers expiraram por um salto do relógio do teste enquanto o commit estava a caminho. Corrigido medindo o `write.pending.ttl` no relógio monotônico (D245); verificação na seção. |

## KI-012: Uma rajada do canal que não chega ao outro nó na caça

**Status:** Corrigido · **Achado em:** 2026-10-29 · **Corrigido em:** 2026-11-05

- **Onde:** `tests/channel.rs::each_peer_has_an_out_queue_and_an_in_queue_that_drain` (e, uma vez cada, `every_node_has_one_channel_to_each_other_node_and_measures_it` e `two_connections_at_once_end_with_a_single_channel_per_pair`).
- **Sintoma:** em `docker/hang-hunt.sh channel` (8 processos ao mesmo tempo) termina com `waited 30 s for: the burst to reach node 2`, em cerca de 1 processo em 14.
- **Causa:** o teste, não o canal. A rajada sinaliza `ready` de tópicos inventados (`t0` a `t299`). O heartbeat seguinte (200 ms nos testes) lista os tópicos prontos de verdade, e o `Signals::apply_keepalive` tira corretamente os outros da tabela do nó 2, então o `t299` só fica lá até esse heartbeat. Num runner carregado, a checagem, a cada 10 ms, pode perder essa janela, e aí espera 30 s por um estado que não volta. Não era consequência dos lotes: a mesma caça falhava na mesma taxa no código anterior a eles.
- **Correção:** o teste parte com `QUIET` (heartbeat de 30 s). Em `every_node_has_one_channel_to_each_other_node_and_measures_it`, uma causa à parte: o `queue_out` era lido uma vez e podia pegar um sinal a caminho (`left: 1`); agora espera a fila esvaziar. O outro teste citado aqui é o de [Um segundo canal que não é fechado primeiro](#ki-018-um-segundo-canal-que-não-é-fechado-primeiro).
- **Verificação:** ver o histórico. O código do servidor não mudou.

**Histórico**

| Data | Evento |
|---|---|
| 2026-10-29 | Encontrado na caça que validou o `take` e o repasse da FIFO no lote; a mesma taxa no commit anterior. |
| 2026-11-05 | A caça do arquivo inteiro (40 rodadas de 8 processos, em `4892068`) teve problema em 15 rodadas: 18 falhas de `each_peer_has_an_out_queue_and_an_in_queue_that_drain` e 1 de `every_node_has_one_channel_to_each_other_node_and_measures_it`. |
| 2026-11-05 | `each_peer_has_an_out_queue_and_an_in_queue_that_drain` falhou em arm64 no #52, a primeira vez no CI. Com `QUIET`, a mesma caça teve 0 falhas dele em 320 execuções (eram 18) e 2 de `every_node_has_one_channel_to_each_other_node_and_measures_it`, corrigido em seguida. Com as duas correções, ver [Um segundo canal que não é fechado primeiro](#ki-018-um-segundo-canal-que-não-é-fechado-primeiro). |

## KI-009: A rodada de caos: uma entrega além do limite e um ack que o dono nunca aplicou

**Status:** Corrigido · **Achado em:** 2026-10-27 · **Corrigido em:** 2026-10-27

- **Onde:** `src/engine/messages/mod.rs` (`take`, `take_candidates`), `src/cluster/replication/coordinator.rs` (`commit_until_done`) e `src/cluster/protocol/mod.rs` (`Request::decided`). Achado pelo `tests/chaos.rs` ([37-garantias.md](37-garantias.md)).
- **Sintoma 1 (I5):** com `maxDeliveries: 2` uma mensagem foi entregue com `deliveryCount: 3`, na maioria das rodadas da semente 3. Causa: um commit de entrega que chegou ao dono depois de a própria invisibilidade acabar pôs a mensagem na lista de prontas sem a liberação que confere o limite. Correção: o `take_candidates` não entrega a mensagem que gastou as entregas: esconde-a por um instante e a próxima liberação a manda para a dead-letter (a primeira forma da correção, uma ida imediata, quebrou o `a_shorter_ttl_expires_what_is_already_stored_even_in_flight`, que espera que o `ttl` vença, e foi trocada). Teste: `a_commit_that_arrives_after_its_invisibility_does_not_deliver_past_the_limit` (falha sem a correção).
- **Sintoma 2 (I1):** em cerca de 1 rodada em 100 uma mensagem confirmada nunca foi entregue: ficava só no dono (as réplicas tinham aplicado o ack dela), a entrega dela precisa das réplicas, e então o grupo FIFO ficava travado para sempre. Causa: o commit do ack ao dono chegou depois de o register do dono expirar; o coordenador o registrou de novo e desistiu na primeira recusa, ou porque o recibo tinha expirado ou porque outra operação segurava a mensagem (`cluster.conflict`). Correção: o register enviado de novo depois da decisão não confere recibo (`Request::decided`) e, num conflito, continua tentando até a outra operação acabar. Testes: `the_register_repeated_after_the_decision_checks_no_receipt` e `an_ack_the_replicas_applied_reaches_the_owner_even_if_another_operation_took_the_message` (falha sem a correção).
- **Como foi achado:** a primeira suspeita foi o próprio verificador: a trilha de uma mensagem (`History::trail`) mostrou que o `maxDeliveries: 2` de uma fila tinha sido aplicado às outras (um falso positivo, corrigido no verificador). Depois o relatório de falha ganhou onde a mensagem está em cada nó, e mostrou o dono com uma mensagem que as réplicas já não tinham. A linha de base sem a correção da entrega também falhou (1 rodada em 120), então a segunda causa era independente.
- **Não corrigido:** um ack e uma ida para a dead-letter, os dois decididos, quando um register expira ([PRB-085](30-decisoes.md#problemas-resolvidos-prb), não visto); as falhas que lhe foram atribuídas eram [um register que verificou a mensagem antes de tomá-la](#ki-010-um-register-que-verificou-a-mensagem-antes-de-tomá-la).
- **Não fazer:** subir os 30 s do `eventually` ou deixar a rodada parar na primeira entrega: o grupo travado para sempre é exatamente o que a espera existe para mostrar.

**Histórico**

| Data | Evento |
|---|---|
| 2026-10-27 | A rodada (com o I5 acrescentado) falhou na semente 3 com `delivered 3 times, over maxDeliveries 2`; a primeira causa foi o verificador, que aplicava o limite às filas que não o têm. |
| 2026-10-27 | Com o verificador corrigido, 1 rodada em 5 ainda falhava (uma entrega real além do limite); o teste de cluster do commit tardio a reproduziu e a checagem no `take` a corrigiu. |
| 2026-10-27 | Uma segunda falha, I1 (mensagem nunca entregue), 1 rodada em 100; a mesma taxa sem a primeira correção, então independente. Um grupo travado por uma mensagem só no dono. |
| 2026-10-27 | Correção do register enviado de novo (sem conferir recibo): ainda 5 falhas em 300 rodadas das quatro sementes. O teste de cluster com um commit atrasado e outra operação sobre a mensagem reproduziu o resto (conflito no novo register); o coordenador agora continua tentando. |
| 2026-10-27 | Com as duas correções e saltos de relógio de 35 s: nenhum I1 em 400 rodadas, 3 falhas de outro formato (I3 e I5, [PRB-077](30-decisoes.md#problemas-resolvidos-prb)). Com saltos de 8 s (abaixo do `write.pending.ttl`): **0 falhas em 400 rodadas das quatro sementes (1600 execuções)**; antes das correções, cerca de 1 em 100 falhava. |
| 2026-10-27 | A checagem no `take` fez o `a_shorter_ttl_expires_what_is_already_stored_even_in_flight` falhar (o `ttl` precisa vencer a dead-letter); a forma final esconde a mensagem e deixa a ida para a liberação. Código final: a suíte inteira passa (47 binários) e **0 falhas em 250 rodadas das quatro sementes (1000 execuções)**. |

## KI-008: Um nó de teste reiniciado que perde a porta para outro teste

**Status:** Corrigido · **Achado em:** 2026-10-26 · **Corrigido em:** 2026-11-09

- **Onde:** `tests/common/cluster.rs` (`respawn_node`) e os testes que trazem um nó de volta no endereço do que caiu (`tests/cold_start.rs`: `fall`, `come_back`).
- **Sintoma:** `the process restarts: Bind { name: "do cluster", addr: 127.0.0.1:<porta>, source: … AddrInUse … }` depois dos 30 s do `respawn_node`. Visto 3 vezes em cerca de 1800 execuções de processo do `docker/hang-hunt.sh cold_start …` (10 processos ao mesmo tempo), em `when_several_nodes_connect_the_highest_version…` e em `a_node_that_joins_offers_the_definitions_of_its_disk…`; ainda não visto no CI.
- **Causa (conferida no log da execução que falhou):** o `fall()` desliga o nó e libera a porta de cluster dele; o teste inicia o nó de novo na mesma porta mais tarde. No intervalo, o sistema entrega a porta liberada (efêmera) a outro listener: no log, a porta era a de cluster do nó caído e, dois segundos depois, a porta de **cliente** de um nó de **outro teste do mesmo processo**. O `respawn_node` tenta por 30 s, mas esse nó guarda a porta até o fim do próprio teste, então a nova tentativa não consegue ganhar. Os testes de um binário rodam em threads paralelas, então o mesmo pode acontecer no CI.
- **Correção:** `PortHold` em `tests/common/cluster.rs`: um listener de reserva aberto logo depois do desligamento (em `fall` de `cold_start.rs` e `regroup.rs`) e solto um instante antes do novo bind (`come_back`).
- **Verificação:** `KEEP_GOING=1 ROUNDS=180 PAR=10 docker/hang-hunt.sh cold_start` (1800 execuções de processo) e `KEEP_GOING=1 ROUNDS=150 PAR=10 docker/hang-hunt.sh regroup` (1500): **nenhum** `AddrInUse`, contra 3 em cerca de 1800 antes. A caça recebe um arquivo de teste por vez (os argumentos seguintes filtram nomes de testes). As outras 7 falhas da caça do `cold_start` são outros problemas, nas seções deles.
- **Não fazer:** aumentar os 30 s do `respawn_node`; a porta não volta enquanto o outro teste vive.

**Histórico**

| Data | Evento |
|---|---|
| 2026-10-26 | Visto uma vez na caçada que validou a correção da oferta perdida (rodada 29, 10 processos ao mesmo tempo). O log mostra a porta reusada por outro nó do mesmo processo. Não corrigido: não tem relação com aquela mudança. |
| 2026-10-26 | Mais duas na validação de 1500 execuções (rodadas 19 e 141), uma delas em `a_node_that_joins_offers…`: o mesmo `AddrInUse`. |
| 2026-10-28 | **Primeira vez no CI**: a execução do `Release` no push para `main` (merge do PR #34, amd64) falhou em `with_every_node_back_no_message_that_was_confirmed_is_delivered_again_whatever_the_falls` (`cold_start.rs`, `AddrInUse` na porta do cluster). `PortHold` incluído; `cold_start` (13) e `regroup` (3) passam localmente. |
| 2026-11-09 | Conferido: 1800 execuções do `cold_start` e 1500 do `regroup` sob carga sem `AddrInUse`. `Corrigido`. |

## KI-007: Uma definição oferecida a um nó que ainda estava entrando

**Status:** Corrigido · **Achado em:** 2026-10-26 · **Corrigido em:** 2026-11-09

- **Onde:** `src/cluster/replication/definitions.rs` (`Definitions::offer`), testado em `tests/cold_start.rs`.
- **Sintoma:** no CI, `cold_start` › `when_several_nodes_connect_the_highest_version_of_each_definition_wins_even_over_the_disk_of_the_coordinator` falhou com `waited 30 s for: the highest version in every node` (na execução do PR de 2026-10-26), e `a_node_that_joins_offers_the_definitions_of_its_disk_and_the_highest_version_wins` falhou com `waited 30 s for: the offered queue in the cluster` (arm64, o push na `release`, no mesmo dia). Os dois só sob carga. Localmente: 2 falhas em cerca de 290 execuções dos dois testes, com 10 processos ao mesmo tempo.
- **Causa:** um nó que entra oferece o que o disco tinha (`offer`). O vencedor era aplicado no nó e enviado só como um quadro do canal (`relay`), e um quadro só alcança os peers que esse nó conhece naquele instante. Na execução capturada, o terceiro nó ficou ativo e ofereceu `only-3` em 46.965; o segundo nó foi registrado na tabela em 46.972, sete milissegundos depois, e ainda não era peer, então o quadro não foi para ele. A sincronização dele tinha listado as definições antes de a origem aplicar `only-3` (em 46.986), e o quadro do canal nunca foi enviado a ele: ficou ativo com `shared` mas sem `only-3`, para sempre. Uma mudança decidida por um dono não tem a brecha: o `coordinate` também envia um `definition-apply` a todo membro da tabela (`spread`), e um nó que sincroniza grava esse pedido com os eventos e o aplica no fim. O `offer` era o único caminho que entregava uma definição nova só pelo canal.
- **Como foi achado:** o `docker/hang-hunt.sh cold_start …` reproduziu no container; o log não tinha nenhuma linha sobre a oferta, então linhas temporárias (`HUNT`, já removidas) foram postas no `offer`, `learn`, `relay` e `broadcast` e a execução que falha foi capturada de novo. Comparar, nó a nó, o que foi oferecido, a quem foi enviado e o que cada nó aprendeu mostrou o `broadcast` com um peer, sete milissegundos antes de o segundo nó aparecer.
- **Correção:** depois de aplicar o que vence, o `offer` solta o lock da chave e envia um `definition-apply` a todo membro da tabela (`spread`, todas as definições ao mesmo tempo), além do `relay`. O lock é solto antes: com ele preso, dois nós oferecendo a mesma definição esperariam um pelo outro até o `write.commit.timeout`.
- **Teste:** `tests/cold_start.rs::an_offered_definition_goes_to_every_member_of_the_table_and_not_only_to_the_peers_the_channel_knows` (UC-RTN-058) oferece uma definição a partir do nó 2 e exige um `definition-apply` para os nós 1 e 3; sem a correção ele falha.
- **Segunda causa (2026-11-09):** o `spread` lia a tabela **uma vez**, antes de enviar. Um nó cujo registro foi confirmado alguns milissegundos depois dessa leitura não estava na lista, e a sincronização dele puxava as definições de um membro que ainda aplicava a mudança (o `definition-apply` do spread não tinha terminado lá): o nó ficava ativo sem a definição, e o quadro do `relay` também não chegava a ele. Na execução capturada do `when_several_nodes_connect…` o terceiro nó espalhou `shared` (versão 6) e `only-3` só para o nó 1 em 46.077–46.089; o nó 2 foi registrado em 46.112 e carregou `shared` na versão 1 da listagem do nó 1, que só terminou de aplicar em 46.22; em 52.24 o nó 2 ofereceu a versão 4 dele, os outros a recusaram, e o nó 2 ficou com ela, sem `only-3`. A execução do `a_node_that_joins_offers…` (a falha do arm64 de 2026-10-26, não reproduzida na época) era a mesma: o spread de `offered` foi para um membro, e o terceiro nó se registrou 60 ms depois.
- **Segunda solução:** quando a espera do `spread` termina, a tabela é lida de novo e os membros que entraram nesse meio-tempo também recebem o `definition-apply`. Nesse ponto todo membro da primeira leitura respondeu (já aplicou), e um nó que ainda não está na tabela não terminou o registro, então só puxa as definições depois, de membros que já têm a mudança. O `coordinate` do dono usa o mesmo `spread` e tem a mesma correção.
- **Teste da segunda solução:** `tests/cold_start.rs::a_node_that_registers_while_an_offer_is_spreading_also_receives_it` (UC-RTN-058): o `definition-apply` para o nó 1 é segurado (a chamada desiste em 5 s), um nó novo que estava cortado da rede se registra enquanto o nó 2 espera e para antes de puxar as definições (`pause_sync` em `topics`), e o nó 2 tem de enviar a mudança também a ele; sem a correção ele falha (`node 2 tells the new node, which came in during the spread`). Sob carga só o registro pode levar mais que esses 5 s; então a tentativa não testa nada, o teste espera esse nó terminar a entrada (um nó sincroniza por vez) e tenta de novo com outro nó, até 5 vezes.
- **Verificação da segunda solução:** `KEEP_GOING=1 ROUNDS=120 PAR=10 docker/hang-hunt.sh cold_start`: 1200 execuções de processo **sem** nenhuma falha do `when_several_nodes_connect…` nem do `a_node_that_joins_offers…` (antes: 2 em 1800). A versão final do teste novo, em `KEEP_GOING=1 ROUNDS=30 PAR=10 docker/hang-hunt.sh cold_start`: 300 execuções, nenhuma falha dele.

**Histórico**

| Data | Evento |
|---|---|
| 2026-10-26 | Primeira falha no CI do PR (`when_several_nodes_connect…`); passou localmente em 3 + 40 + 9 execuções. |
| 2026-10-26 | Segunda falha, no push na `release` em arm64 (`a_node_that_joins_offers…`), outro teste do mesmo binário e da mesma área. |
| 2026-10-26 | `docker/hang-hunt.sh cold_start` (10 processos ao mesmo tempo): falha na rodada 13 e na rodada 16 de outra execução, as duas em `when_several_nodes_connect…`. Com o log temporário, a causa acima. |
| 2026-10-26 | Correção aplicada e teste adicionado (falha sem a correção). A mesma caçada com a correção, 1500 execuções de processo: veja a linha seguinte. |
| 2026-10-26 | Verificação: `KEEP_GOING=1 docker/hang-hunt.sh cold_start …`, 150 rodadas de 10 processos ao mesmo tempo (1500 execuções dos testes da oferta): **nenhum** `waited 30 s` por uma definição, contra 2 em cerca de 290 execuções antes da correção. Os únicos 2 problemas foram `AddrInUse` ao reiniciar um nó (veja "Um nó de teste reiniciado que perde a porta para outro teste"), sem relação. |
| 2026-11-09 | **Reaberto**: `waited 30 s for: the highest version in every node` em `when_several_nodes_connect…`, duas vezes em 1800 execuções de processo de `KEEP_GOING=1 ROUNDS=180 PAR=10 docker/hang-hunt.sh cold_start` (rodadas 45 e 54). O log no nível padrão não diz qual nó não tem qual definição; o próximo passo é a caça só deste teste com linhas temporárias em `offer`, `learn` e `spread`. |
| 2026-11-09 | A mesma caça com linhas temporárias `HUNT` em `offer`, `apply_with` e `spread` (já removidas): 2 falhas em 1800 execuções, uma de cada teste da área (rodadas 15 e 148), as duas a segunda causa acima. Corrigido no `spread` com o teste acima. |
| 2026-11-09 | Verificado: 1200 execuções sem nenhuma falha dos dois testes da área. A primeira versão do teste novo dependia de a entrada inteira caber nos 5 s da chamada e falhava no container sob carga; reescrito (a pausa em `topics` e a nova tentativa) e rodado 300 vezes sem falha. A única falha dessas 300 foi outra: [um nó excluído enquanto sincroniza que não consegue voltar](#ki-023-um-nó-excluído-enquanto-sincroniza-que-não-consegue-voltar). |

## KI-006: Um accept de canal que travou os peers duas vezes

**Status:** Corrigido · **Achado em:** 2026-10-26 · **Corrigido em:** 2026-10-26

- **Onde:** `src/cluster/channel/mod.rs` (`Channels::accept`).
- **Sintoma:** na execução de CI do servidor em amd64, o último teste do binário `nodes_api` ficou em "has been running for over 60 seconds", sem saída e sem mensagem de falha. Foi `a_node_that_does_not_answer_makes_the_consolidated_reads_partial_and_says_which` numa execução e `a_prune_that_fails_on_a_node_names_it_and_repeating_it_is_safe` em outra: os dois isolam o nó 3 e o trazem de volta. Não reproduz sozinho: 3 travamentos em 120 execuções do binário, todos sob carga (vários processos ao mesmo tempo).
- **Causa:** o `accept` procurava o peer com `match self.lock().get(from).cloned() { … None => { self.sync_members(); … } }`. O guard de `lock()` é um temporário no escrutínio, e um temporário no escrutínio de um `match` vive até o fim do `match` inteiro. `sync_members` (e `drop_all`, que ele chama) travam o mesmo `std::sync::Mutex` de novo, que não é reentrante: a thread bloqueia em si mesma para sempre. Só acontece quando um peer abre um canal que o nó ainda não conhece (corrida depois que a rede volta ou enquanto um nó faz drain). No runtime de produção, uma thread de trabalho se perde e a trava dos peers fica presa para sempre, então toda outra tarefa que mexe nos canais trava: o nó continua vivo e deixa de responder ao cluster. Nos testes (runtime `current_thread`) nada mais anda, **nem os timeouts**, e por isso o log ficou mudo.
- **Como foi achado:** com `TABA_TEST_LOG=taba_node=trace`, o log da execução travada terminava num `drain started` que nunca acabou, e nem o `drain.timeout` (25 s, que registra quando estoura) apareceu: o runtime inteiro estava parado, não esperando. A pilha de todas as threads, tirada com `gdb` num container Linux (receita em [25-testes.md](25-testes.md#investigando-um-teste-que-trava-ou-falha-só-às-vezes)), mostrou `accept → sync_members → drop_all → Channels::lock` bloqueado.
- **Correção:** a consulta virou uma instrução própria (`let known = self.lock().get(from).cloned();`) e o guard some antes de `sync_members` rodar; o `receive` já fazia assim. O mesmo formato foi tirado de três `if let` que seguravam um guard no escrutínio (`allow_new_vote`, `Backup::usage`, `Sync::abandon`) e o `clippy::significant_drop_in_scrutinee` agora está ligado no workspace (D179).
- **Teste:** `tests/channel.rs::a_channel_from_a_node_the_peers_do_not_know_yet_is_refused_without_blocking_the_node` (UC-CAN-029) chama o `accept` de um peer desconhecido numa thread própria e falha em 10 s se ele não voltar. Sem a correção ele falha.

**Histórico**

| Data | Evento |
|---|---|
| 2026-10-26 | Visto no CI como um teste "running for over 60 seconds" (a segunda ocorrência, noutro teste do mesmo binário). Não reproduziu sozinho nem em 40 execuções em sequência; reproduziu com 6 processos concorrentes (1 travamento em 48 execuções). |
| 2026-10-26 | Com o log ligado: 1 travamento em 16 execuções dos dois testes; a última linha era um drain que nunca terminou. Num container Linux com `gdb`: 1 travamento em 56 execuções, e a pilha deu a causa acima. |
| 2026-10-26 | Correção aplicada, teste adicionado (falha sem a correção). `cargo clippy --all-targets -- -D warnings` limpo com o novo lint. Os dois testes, repetidos no mesmo container com 8 processos ao mesmo tempo: veja a linha seguinte. |
| 2026-10-26 | Verificação: 100 rodadas de 8 processos ao mesmo tempo (800 execuções dos dois testes) no container que travava antes, nenhuma travou; antes da correção travava uma vez a cada 16 a 56 execuções. O binário `channel` passou (16 testes). |

## KI-004: Teste de aviso que espera 30 s uma vez na suíte completa

**Status:** Corrigido · **Achado em:** 2026-10-20 · **Corrigido em:** 2026-11-08

- **Teste:** `notify.rs` › `a_notice_is_a_hint_that_ends_fetched_or_empty` (e, sob carga, os outros dois testes do arquivo).
- **Sintoma:** pânico `waited 30 s` do `eventually_async` (`tests/common/cluster.rs`) em uma execução de `cargo test -p taba-node`, logo depois da compilação. Sozinho passou 3 vezes seguidas, com e sem a mudança em teste, e uma segunda execução completa ficou verde.
- **Causa:** o teste fabrica o estado de um nó (um sinal `Ready` do nó 1) e espera o `GET` do nó 2 pedir um `take` ao nó 1. Mas o heartbeat de um par é o estado **completo** dele (`apply_heartbeat`): o heartbeat real do nó 1, sem mensagens prontas, apagou a entrada injetada, `ready_peers` voltou vazio, nenhum `take` foi feito e o aviso "vazio" nunca foi contado. Sob carga (a suíte completa, um runner lento) o heartbeat caiu entre a injeção e o `take`. Os outros dois testes do arquivo tinham pouca margem de tempo: no segundo o aviso passou ao próximo ouvinte (`sent` 2 em vez de 1) quando a espera de 700 ms foi estourada por um `sleep(250)` sem CPU, e no primeiro a janela de 1500 ms fechou antes de as 24 publicações terminarem. O servidor estava certo nos três.
- **Correção:** só nos testes. O primeiro injeta a dica velha de novo até o aviso ser contado (continua sendo a mesma dica velha); o segundo espera 2500 ms por um ouvinte; o terceiro tem uma janela de 4000 ms e espera um aviso com mais de uma mensagem em vez de ler só a última quantidade.
- **Como foi achado:** `docker/hang-hunt.sh notify` com os três testes juntos (12 processos ao mesmo tempo, `KEEP_GOING=1`) reproduziu: 20 de 30 rodadas falharam (o teste sozinho não falhou em 320 execuções). Linhas temporárias `HUNT` em `receive`, `ready_peers` e `take_remote` mostraram `ready-received … has_ready=true` e, 4 ms depois, `ready_peers raw n=0`.
- **Verificação:** depois da correção, 480 execuções (40 rodadas de 12 processos) sem problema.

**Histórico**

| Data | Evento |
|---|---|
| 2026-10-20 | Falhou uma vez numa execução completa local; passou sozinho (3 execuções) e na execução completa seguinte. |
| 2026-10-22 | Falhou de novo numa execução completa local (`waited 30 s for: the old notice counted as empty`); passou 6 de 6 sozinho logo depois. A mudança em teste não toca os avisos. Causa ainda não identificada. |
| 2026-11-08 | Falhou no CI do pull request do provider Pulumi (`Server (build and tests, amd64)`). Reproduzido com a caça (20 de 30 rodadas), causa achada no log e corrigida nos testes; 480 execuções sem problema. |

## KI-003: Reingresso depois de uma partição simétrica

**Status:** Corrigido · **Achado em:** 2026-10-19 · **Corrigido em:** 2026-10-20

- **Teste:** `failures.rs` › `after_a_partition_where_each_side_excluded_the_other_the_losing_side_joins_again`.
- **Sintoma no CI:** "waited 30 s for: the four nodes in a single table".
- **Causa (confirmada):** quando as duas metades se reencontraram, os dois nós do lado perdedor refizeram o ingresso ao mesmo tempo. Um deles (o nó 3 na captura) foi aceito por intermédio do outro enquanto este ainda era reiniciado, recebeu uma tabela só com os dois e começou a sincronizar tendo-o como fonte; essa fonte então entrou no lado vencedor e deixou de ter o nó na tabela. As fontes respondiam `cluster.not-member` e o nó, em `syncing`, continuava pedindo por 60 s (`cluster.sync.timeout`) antes de entrar em `failed`: o `handle_exclusion` só age sobre um nó `active`, então um nó sincronizando nunca descobria que fora excluído. Em produção a mesma sequência terminaria com um nó em `failed` depois de um minuto.
- **Correção:** enquanto a sincronização espera uma fonte (`NoSource`), ela consulta os membros da tabela recebida; se algum tiver uma tabela mais nova sem o nó, a sincronização termina com `SyncError::Excluded` e o `finish_join` esquece a tabela, zera o estado local e o bootstrap refaz o ingresso (`ClusterService::excluded_while_syncing`).
- **Teste da correção:** `failures.rs` › `a_syncing_node_that_the_sources_excluded_redoes_the_join_instead_of_failing` (falha sem a correção, `waited 30 s for: the node to redo the join`).

**Histórico**

| Data | Evento |
|---|---|
| 2026-10-19 | Falhou nas duas execuções do CI do PR #3 no runner amd64; passou no arm64 e no push da `release` com o mesmo código (o PR só mudava o `release.yml`). Teste marcado com `#[ignore]`. |
| 2026-10-19 | Investigação: não é o `NO_VOTE` (o teste não o usa) nem a inversão de travas. Não reproduziu localmente: passou em 12 e em 30 execuções simultâneas do mesmo binário. |
| 2026-10-20 | Reproduzido localmente com 40 a 60 execuções simultâneas do binário (1 falha em cada um de dois lotes). Um despejo temporário do estado e das tabelas de cada nó no estouro mostrou o nó preso em `syncing` com uma tabela antiga; a causa acima. |
| 2026-10-20 | Correção aplicada e `#[ignore]` removido. Verificação: 180 execuções simultâneas (3 lotes de 60) do teste, todas passaram; o teste novo falha sem a correção; a suíte inteira do `taba-node` passou (uma falha isolada e não relacionada, registrada acima). |

## KI-002: Canal saudável que não volta

**Status:** Corrigido · **Achado em:** 2026-10-18 · **Corrigido em:** 2026-10-19

- **Testes:** `failures.rs` › `the_messages_of_the_excluded_node_wait_and_are_delivered_by_the_new_primary` e `replication.rs` › `with_a_node_down_only_the_publications_it_owns_fail_and_the_replica_catches_up`.
- **Sintoma no CI:** o consumo pelo nó 1 para no meio (ex.: 16 de 28 mensagens), "waited 30 s for: the node to join the cluster", ou publicações de nós saudáveis falhando enquanto um nó está fora.
- **Causa (confirmada):** o `NO_VOTE` de `tests/common/cluster.rs` impedia a votação de exclusão subindo o backoff de reconexão de **todos** os canais para 600 s. Num runner lento, um canal saudável caía ao ficar 500 ms sem keepalive e só voltaria 10 minutos depois; o `take` e as signals entre dois nós saudáveis paravam. Uma queda simulada de 100 ms reproduzia a falha localmente.
- **Correção:** o `NO_VOTE` desliga a votação com `TABA_CLUSTER_CHANNEL_RECONNECT_RETRIES=100000` e `TABA_CLUSTER_CHANNEL_QUEUE_MAX_AGE=600s`, sem mexer no backoff.

**Histórico**

| Data | Evento |
|---|---|
| 2026-10-18 | Falhas vistas no CI; os dois testes marcados com `#[ignore]`. Causa reproduzida localmente com uma queda simulada de 100 ms entre os nós 1 e 2. |
| 2026-10-19 | Correção aplicada em `NO_VOTE` e `#[ignore]` removido dos dois testes. Verificação: os seis arquivos de teste que usam `NO_VOTE` passaram 6 vezes seguidas com seis processos em paralelo (36 execuções). O travamento raro no `cluster.shutdown()` (≈ 1 em 25), visto numa tentativa anterior, não apareceu. |

## KI-001: Inversão de ordem de travas ao escolher réplicas

**Status:** Corrigido · **Achado em:** 2026-10-18 · **Corrigido em:** 2026-10-18

- **Onde:** `src/cluster/channel/mod.rs` (`build_batch`) e `src/cluster/replication/signals.rs` (`ready_peers`).
- **Risco:** `build_batch` segura a trava do peer e chama as signals; `ready_peers` segurava a trava das tabelas e chamava `is_live`, que pega a do peer. No runtime de várias threads de produção isso podia travar.
- **Correção:** coletar os candidatos sob a trava das tabelas, soltá-la e só então filtrar com `is_live` (commit `a9ecf01`).

**Histórico**

| Data | Evento |
|---|---|
| 2026-10-18 | Achado na análise do `NO_VOTE`. Corrigido no mesmo dia (`a9ecf01`). |

As lições aprendidas com todos os problemas estão no [36a-problemas-conhecidos.md](36a-problemas-conhecidos.md#lições-aprendidas).

## Fontes e provas

- KI-046: `crates/taba-node/tests/common/cluster.rs` (`eventually_some`, `eventually_collect`), `crates/taba-node/tests/chaos.rs`, `crates/taba-node/src/engine/messages/stats/mod.rs` (`longpoll_expired`), `crates/taba-node/src/storage/messages/excluded/tests.rs`.
- KI-045: `crates/taba-node/tests/stream.rs` (as últimas leituras do teste da sessão).
- KI-044: `crates/taba-node/tests/backup.rs` (o teste da exclusão).
- KI-043: `connectors/gateway-contract-broker/drivers/amqp/rust/src/main.rs` (`barrier`, `closed_reason`), `connectors/gateway-contract-broker/drivers/amqp/{java/src/Main.java,python/driver.py,node/driver.js,csharp/Program.cs,csharp/Client.cs}` (`barrier`), `connectors/gateway-contract-broker/scenarios/amqp/reference/consume.scn`; o log do run 47212686078.
- KI-040: `connectors/gateway-contract/drivers/java/build-and-run.sh` (a chamada do Maven), o cache do Maven dos workflows; o log do job `gateway-contract` no pull request #133.
- Os testes citados e `tests/common/cluster.rs` (`NO_VOTE`, `FAST`, `WAIT`, `TABA_TEST_LOG`).
- `src/cluster/channel/mod.rs` (`accept`, `receive`, `sync_members`, `drop_all`, `allow_new_vote`), `src/cluster/backup/evict.rs`, `src/cluster/sync/mod.rs` e `tests/channel.rs` (UC-CAN-029).
- `src/cluster/replication/definitions.rs` (`offer`, `spread`, `relay`, `coordinate`), `src/cluster/service/mod.rs` (`recover_previous_life`, `finish_join`, `activate`) e `tests/cold_start.rs` (UC-RTN-058); a linha do tempo da oferta perdida está no log guardado da caçada de 2026-10-26.
- O travamento de 2026-10-26 foi reproduzido localmente e num container Linux; a pilha, os logs e as contagens de execuções são os da tabela de histórico.
- As falhas foram vistas nos logs do CI do repositório; as datas de "achado" vêm do histórico do git e dos logs.
